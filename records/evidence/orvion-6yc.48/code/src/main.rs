//! Закрытая ставка с настоящим доказательством и приватной оплатой: orvion-6yc.48, ADR 0006. Синтетические данные, не допуск GATE-02.
//!   bid run <seed>             серия, случаи и отношения, ответы в stdout, время в stderr
//!   bid bits <seed> <сколько>  порченые биты доказательства, 283936 — все
#[cfg(panic = "abort")]
compile_error!("panic = abort запрещён: библиотеки перехватывают панику проверки, ADR 0005");

mod bid;
#[allow(dead_code)]
#[path = "../../two/src/ledger.rs"]
mod ledger;
#[allow(dead_code)]
#[path = "../../code/prototype/src/node.rs"]
mod node;
mod proof;
#[path = "../../code/prototype/src/tree.rs"]
mod tree;
#[allow(dead_code)]
#[path = "../../code/prototype/src/wallet.rs"]
mod wallet;

use bid::{
    CONFLICT, Call, Cond, MAX_PROOF, PROGRAM, PROOF_INVALID, RESOURCE, RUN, Record, Relation,
    Section, Statement, VERIFY, VERSION, Verify, commitment, context, place,
};
use ledger::{Context, Role, STEP, World, X};
use node::{Answer, Kind, Raw};
use proof::{Group, guarded, prove, prove_false, size, verify, verify_without};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;
use wallet::{Key, Note, Plan, Right, Rng, build};

static PANICS: AtomicUsize = AtomicUsize::new(0);

fn main() {
    std::panic::set_hook(Box::new(|info| {
        PANICS.fetch_add(1, Relaxed);
        eprintln!("паника: {info}");
    }));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| args[i].parse::<u64>().expect("число");
    match args.first().map(String::as_str) {
        Some("run") if args.len() == 2 => run(number(1)),
        Some("bits") if args.len() == 3 => bits(number(1), number(2) as usize),
        _ => panic!("bid run <seed> | bid bits <seed> <сколько>"),
    }
}

/// Приметная цена: её байты и запись цифрами случайно не встретятся.
const PRICE: u64 = 0x1b7e_52c9_a4d3_0f86;
const MOST: u64 = 0x7000_0000_0000_0000;
const FEE: i128 = 10;

/// Что клиент кладёт на место доказательства функции. Вход — контекст этой X.
type Proving<'a> = &'a dyn Fn(&Raw) -> Vec<u8>;

/// Оплачивает вызов приватным выходом. Доказательство функции готово раньше доказательства перевода.
fn pay(rng: &mut Rng, w: &World, genesis: Raw, note: &Note, call: &Call, proving: Proving) -> X {
    let context = Context {
        genesis,
        class: 1,
        limit: 1_000,
        authority: rng.array(),
    };
    let change = Key::new(rng);
    let plan = Plan {
        inputs: vec![note],
        outputs: vec![(&change, note.value - FEE as u64)],
        genesis: Some(context.hash()),
        fields: &|op| {
            op.deadline = (w.height / STEP + 2) * STEP;
            let mut call = call.clone();
            op.kind = Kind::Call { body: call.bytes() };
            // Обе стороны считают контекст одной функцией: её ошибку ловит копия в другую X.
            call.proof = proving(&bid::context(&X {
                op: op.clone(),
                context: context.clone(),
            }));
            op.kind = Kind::Call { body: call.bytes() };
        },
        ..Plan::default()
    };
    let (op, _) = build(rng, &w.wallet, 1, plan).expect("доказательство перевода");
    X { op, context }
}

#[derive(Clone, Debug, PartialEq)]
enum Got {
    /// Отказ формы у D до блока.
    Form,
    /// Отказ A до блока: номер строки ADR 0005 #checks.
    Payer(u8),
    /// Узел не голосовал, срок дал ABORT.
    Silent,
    Record(Record),
}

/// Ведёт X до конца и сверяет плату: открытые права прежние, COMMIT берёт всю комиссию, ABORT — ничего.
fn play(mut w: World, s: &mut Section, x: &X, verify: Verify) -> (World, Got) {
    let journals = |w: &World| w.groups.iter().map(|g| g.journal.len()).sum::<usize>();
    let taken = |w: &World| w.groups.iter().map(|g| g.taken).sum::<i128>();
    let before = (w.groups[0].accounts.clone(), taken(&w), journals(&w));
    let writes = w.groups[0].section.len();
    if Call::of(x).is_none_or(|c| c.proof.len() > MAX_PROOF) {
        return (w, Got::Form);
    }
    if let Answer::Refused(line) = w.bind(x).unwrap() {
        assert_eq!(journals(&w), before.2, "отказ до блока оставил запись");
        return (w, Got::Payer(line));
    }
    let answer = s.prepare(w.height, x, verify);
    if let Some((program, _)) = &answer {
        w.program = *program;
        w.request(x).unwrap();
        w.count(x).unwrap();
    } else {
        w.tick(x.op.deadline + 1);
    }
    let commit = w.decide(x).unwrap().expect("итог");
    w.apply(x, Role::A).unwrap();
    w.apply(x, Role::B).unwrap();
    s.finish(x, commit);
    let ready = matches!(answer, Some((_, Record::Ready { .. })));
    // Плату задаёт таблица ADR 0006 по причине, а не ответ раздела: иначе проверка сверяла бы ответ сам с собой.
    let paid = match &answer {
        Some((_, Record::Refused { reason, .. })) => [PROGRAM, PROOF_INVALID].contains(reason),
        _ => answer.is_some(),
    };
    assert_eq!(commit, paid, "итог не тот");
    assert_eq!(
        w.groups[0].accounts, before.0,
        "плату взяли с открытого права"
    );
    assert_eq!(taken(&w) - before.1, if commit { FEE } else { 0 }, "плата");
    assert_eq!(w.groups[0].section.len() - writes, usize::from(ready));
    let used = &w.groups[1].trees[&1].used;
    let spent = x.op.nullifiers.iter().all(|n| used.get(n) == Some(&true));
    assert_eq!(spent, commit, "метки");
    (w, answer.map_or(Got::Silent, |a| Got::Record(a.1)))
}

fn refused(reason: u8, code: u8, spent: u32) -> Got {
    Got::Record(Record::Refused {
        reason,
        code,
        spent,
    })
}

fn say(what: &str, got: &Got) {
    let text = match got {
        Got::Form => "отказ формы у D, записей нет, платы нет".into(),
        Got::Payer(line) => format!("A отказал до блока, строка {line}, записей нет, платы нет"),
        Got::Silent => "узел не голосовал, ABORT по сроку, платы нет".into(),
        Got::Record(Record::Ready { bid, spent, .. }) => format!(
            "COMMIT, высота {}, цена {}, расход {spent}, плата {FEE}",
            bid.height,
            if bid.price.is_some() {
                "открыта"
            } else {
                "закрыта"
            }
        ),
        Got::Record(Record::Refused {
            reason,
            code,
            spent,
        }) => {
            let (name, paid) = match *reason {
                CONFLICT => ("CONFLICT", false),
                VERSION => ("VERSION", false),
                RESOURCE => ("RESOURCE", false),
                PROGRAM => ("PROGRAM", true),
                PROOF_INVALID => ("PROOF_INVALID", true),
                _ => unreachable!(),
            };
            let end = if paid {
                format!("COMMIT платы {FEE}")
            } else {
                "ABORT, платы нет".into()
            };
            format!("{name}, код {code}, расход {spent}, {end}, записей раздела нет")
        }
    };
    println!("{what}: {text}");
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn found(hay: &[u8], needle: &[u8]) -> bool {
    hay.windows(needle.len()).any(|w| w == needle)
}

/// Есть ли цена или добавка в байтах: старшим и младшим байтом вперёд, цифрами и шестнадцатеричной записью.
fn leaks(hay: &[u8], price: u64, salt: &Raw) -> bool {
    let lower: Vec<u8> = hay.to_ascii_lowercase();
    found(hay, &price.to_be_bytes())
        || found(hay, &price.to_le_bytes())
        || salt.windows(8).any(|part| found(hay, part))
        || [price.to_string(), format!("{price:x}"), hex(&salt[..8])]
            .iter()
            .any(|t| found(&lower, t.as_bytes()))
}

/// Все байты X, которые видит сеть.
fn visible(x: &X) -> Vec<u8> {
    let (op, call) = (&x.op, Call::of(x).expect("вызов").bytes());
    let small = [op.version, op.tree, x.context.class];
    let numbers = [
        x.context.limit,
        op.height,
        op.commission,
        op.deposit,
        op.withdrawal,
        op.deadline,
    ];
    let numbers: Vec<u8> = numbers.iter().flat_map(|n| n.to_be_bytes()).collect();
    [
        &call[..],
        &op.nullifiers.concat(),
        &op.commitments.concat(),
        &op.ciphertexts.concat(),
        &numbers,
        &small,
        &op.root,
        &op.proof,
        &x.context.genesis,
        &x.context.authority,
        &x.id(),
    ]
    .concat()
}

/// Случайность доказательства: своя у каждого контекста.
fn fresh(secret: &Raw, context: &Raw) -> Raw {
    Sha256::digest([&secret[..], context].concat()).into()
}

/// Что победитель пишет в журнал заказа, без доказательств и подписи: A15 #sealed.
#[derive(Clone)]
struct Winner {
    job: Raw,
    key: Raw,
    tau: u64,
    payout: Raw,
    permit: Raw,
    payer: Raw,
}

impl Winner {
    fn context(&self) -> Raw {
        let fields = [
            &self.job,
            &self.key,
            &self.payout,
            &self.permit,
            &self.payer,
        ];
        let mut h = Sha256::new();
        fields.iter().for_each(|f| h.update(f));
        h.update(self.tau.to_be_bytes());
        h.finalize().into()
    }
}

fn check(st: &Statement, context: &Raw, proof: &[u8]) -> Option<bool> {
    Some(guarded(|| verify(st, context, proof)))
}

fn run(seed: u64) {
    let rng = &mut Rng(seed, 0);
    vectors();
    relations(rng);
    series(rng);
    let panics = PANICS.load(Relaxed);
    assert_eq!(panics, 1, "паника вне случая с паникой");
    println!("паник: {panics}, её вызвал опыт");
}

/// Место и C посчитаны вне этой программы: Python, hashlib. Клиент и узел зовут одну функцию и её ошибку не увидят.
fn vectors() {
    let here = place(&[1; 32], &[2; 32], b"auction-1\0\0\0\0\0\0\0");
    let c = commitment(&here, PRICE, &[3; 32]);
    assert_eq!(
        hex(&here),
        "3e12060fd999bcce59356c2b6705af612ef0aa325ac8651916df3837b67f8f3d"
    );
    assert_eq!(
        hex(&c),
        "bfec19d97812c0e38a51c140a6b7e40e1c54017b1712206c22c48c3df4dc078a"
    );
    println!("образец: место {}, C {}", hex(&here), hex(&c));
}

/// Каждое поле X, кроме доказательств, меняет контекст доказательства функции.
fn fields(x: &X) {
    let changed = |change: &dyn Fn(&mut X)| {
        let mut y = x.clone();
        change(&mut y);
        assert!(y != *x, "правка ничего не изменила");
        context(&y) != context(x)
    };
    let of_x: [&dyn Fn(&mut X); 18] = [
        &|x| x.context.genesis[0] ^= 1,
        &|x| x.context.class ^= 1,
        &|x| x.context.limit += 1,
        &|x| x.context.authority[0] ^= 1,
        &|x| x.op.version += 1,
        &|x| x.op.tree += 1,
        &|x| x.op.root[0] ^= 1,
        &|x| x.op.height += 1,
        &|x| x.op.nullifiers[0][0] ^= 1,
        &|x| x.op.nullifiers[1][0] ^= 1,
        &|x| x.op.commitments[0][0] ^= 1,
        &|x| x.op.commitments[1][0] ^= 1,
        &|x| x.op.ciphertexts[0][0] ^= 1,
        &|x| x.op.ciphertexts[1][0] ^= 1,
        &|x| x.op.commission += 1,
        &|x| x.op.deposit += 1,
        &|x| x.op.withdrawal += 1,
        &|x| x.op.deadline += 1,
    ];
    let of_call: [&dyn Fn(&mut Call); 8] = [
        &|c| c.contract[0] ^= 1,
        &|c| c.section[0] ^= 1,
        &|c| c.program[0] ^= 1,
        &|c| c.source = Some([0; 32]),
        &|c| c.function = "bie".into(),
        &|c| c.limit += 1,
        &|c| c.commitment[0] ^= 1,
        &|c| c.value += 1,
    ];
    let call = |change: &dyn Fn(&mut Call), x: &mut X| {
        let mut c = Call::of(x).expect("вызов");
        change(&mut c);
        x.op.kind = Kind::Call { body: c.bytes() };
    };
    assert!(of_x.iter().all(|change| changed(change)));
    assert!(of_call.iter().all(|change| changed(&|x| call(change, x))));
    // Доказательства в контекст не входят: их ещё нет, когда его считают.
    assert!(!changed(&|x| x.op.proof[0] ^= 1));
    assert!(!changed(&|x| call(&|c| c.proof[0] ^= 1, x)));
    println!(
        "контекст: каждое из {} полей его меняет, доказательства — нет",
        of_x.len() + of_call.len()
    );
}

/// Отношения без раздела и оплаты: границы, вторая запись, группы условий.
fn relations(rng: &mut Rng) {
    let (here, salt, ctx, secret): (Raw, Raw, Raw, Raw) =
        (rng.array(), rng.array(), rng.array(), rng.array());
    let bid = |price, most| Statement {
        relation: Relation::Bid,
        commitment: commitment(&here, price, &salt),
        place: here,
        value: most,
    };
    let reveal = |price, value| Statement {
        relation: Relation::Reveal,
        ..bid(price, value)
    };
    for (what, st) in [
        ("ставка", bid(PRICE, MOST)),
        ("раскрытие", reveal(PRICE, PRICE)),
    ] {
        let start = Instant::now();
        let proof = prove(&st, PRICE, &salt, &ctx, rng.array()).expect("верный вход");
        let made = start.elapsed();
        let start = Instant::now();
        assert!(verify(&st, &ctx, &proof));
        eprintln!("{what}: создание {made:?}, проверка {:?}", start.elapsed());
        let other = prove(&st, PRICE, &salt, &ctx, rng.array()).expect("верный вход");
        assert!(other != proof && verify(&st, &ctx, &other));
        let (bits, bytes) = size(&st);
        assert_eq!(proof.len(), bytes);
        println!(
            "{what}: скрытых бит {bits}, доказательство {bytes} байт, SHA-256 {}",
            hex(&Sha256::digest(&proof))
        );
        // Каждое открытое поле и контекст входят в доказательство.
        let mut far = here;
        far[31] ^= 1;
        let mut other_c = st.commitment;
        other_c[31] ^= 0x80;
        let relation =
            [Relation::Reveal, Relation::Bid][usize::from(st.relation == Relation::Reveal)];
        for wrong in [
            Statement {
                relation,
                ..st.clone()
            },
            Statement {
                commitment: other_c,
                ..st.clone()
            },
            Statement {
                place: far,
                ..st.clone()
            },
            Statement {
                value: st.value + 1,
                ..st.clone()
            },
        ] {
            assert_eq!(check(&wrong, &ctx, &proof), Some(false));
        }
        assert_eq!(check(&st, &far, &proof), Some(false));
        for length in [0, 1, bytes - 1] {
            assert_eq!(check(&st, &ctx, &proof[..length]), Some(false));
        }
        assert_eq!(check(&st, &ctx, &[&proof[..], &[0]].concat()), Some(false));
        // Условие, которое зависит от поля, выключено: поле держит только write_public.
        let loose = |without, wrong: Statement| {
            let honest = prove_false(&st, (PRICE, &salt, None), &ctx, salt, Some(without));
            assert!(verify_without(&st, &ctx, &honest, Some(without)));
            assert!(
                !verify_without(&wrong, &ctx, &honest, Some(without)),
                "{wrong:?}"
            );
        };
        loose(
            Group::Hash,
            Statement {
                commitment: other_c,
                ..st.clone()
            },
        );
        loose(
            Group::Hash,
            Statement {
                place: far,
                ..st.clone()
            },
        );
        let of_value =
            [Group::MostSteps, Group::Hash][usize::from(st.relation == Relation::Reveal)];
        loose(
            of_value,
            Statement {
                value: st.value + 1,
                ..st.clone()
            },
        );
        println!("{what}: другое отношение, C, место, число, контекст и длина отклонены");
    }

    // Ответ библиотеки равен второй записи условий обычным кодом.
    let (mut yes, mut no) = (0, 0);
    let mut same = |st: &Statement, price: u64| {
        let want = st.holds(price, &salt);
        let made = prove(st, price, &salt, &ctx, fresh(&secret, &st.commitment));
        assert_eq!(made.is_ok(), want, "{st:?}, цена {price}");
        match made {
            Ok(proof) => {
                assert!(verify(st, &ctx, &proof));
                yes += 1;
            }
            Err(_) => {
                let bad = prove_false(st, (price, &salt, None), &ctx, secret, None);
                assert!(!verify(st, &ctx, &bad), "{st:?}, цена {price}");
                no += 1;
            }
        }
    };
    let edges = [0, 1, 2, 255, 256, 1 << 32, 1 << 63, u64::MAX - 1, u64::MAX];
    for most in edges {
        for price in edges {
            same(&bid(price, most), price);
        }
        for near in [most.wrapping_sub(1), most, most.wrapping_add(1)] {
            same(&bid(near, most), near);
        }
        same(&reveal(most, most), most);
        same(&reveal(most, most ^ 1 << 63), most);
    }
    for _ in 0..64 {
        // Числа разной длины: иначе старший бит решал бы почти всё.
        let [price, most] = [(); 2].map(|()| u64::from_be_bytes(rng.array()) >> rng.next(64));
        same(&bid(price, most), price);
        same(&bid(price, price ^ 1 << rng.next(64)), price);
        same(&reveal(price, price), price);
        same(&reveal(price, price ^ 1 << rng.next(64)), price);
    }
    assert!(yes > 100 && no > 100, "верных {yes}, ложных {no}");
    println!("вторая запись условий: на {} входов ответы равны", yes + no);

    // Ложный вход отклонён, а без одной группы условий принят.
    let wrong = |st: Statement| Statement {
        commitment: commitment(&here, PRICE, &secret),
        ..st
    };
    let mut alone = 0;
    for (group, st, price, lie) in [
        (Group::Hash, wrong(bid(PRICE, MOST)), PRICE, None),
        (Group::Hash, wrong(reveal(PRICE, PRICE)), PRICE, None),
        (
            Group::MostSteps,
            bid(MOST + 1, MOST),
            MOST + 1,
            Some([0, 0]),
        ),
        (Group::MostLast, bid(MOST + 1, MOST), MOST + 1, None),
        (Group::OneSteps, bid(0, MOST), 0, Some([0, 0])),
        (Group::OneLast, bid(0, MOST), 0, None),
    ] {
        assert!(!st.holds(price, &salt));
        let make = |without| prove_false(&st, (price, &salt, lie), &ctx, secret, without);
        assert!(!verify(&st, &ctx, &make(None)), "{group:?}");
        let less = make(Some(group));
        assert!(!verify(&st, &ctx, &less), "{group:?}");
        assert!(verify_without(&st, &ctx, &less, Some(group)), "{group:?}");
        println!(
            "{:?}, группа {group:?}: ложный вход отклонён, без группы принят",
            st.relation
        );
    }

    // Свой ложный вход у каждого шага заёма и каждого бита C: нарушено только одно условие.
    let mut single = |st: &Statement, price, lie| {
        let bad = prove_false(st, (price, &salt, lie), &ctx, secret, None);
        assert!(
            !verify(st, &ctx, &bad),
            "{st:?}, цена {price}, заёмы {lie:x?}"
        );
        alone += 1;
    };
    for i in 0..64 {
        // M = 0, p = 2^i: заём M − p появляется на шаге i. Ложь: его там нет.
        single(&bid(1 << i, 0), 1 << i, Some([0, (1 << i) - 1]));
        // p = 0: заём p − 1 есть на каждом шаге. Ложь: с шага i его нет.
        single(&bid(0, 0), 0, Some([0, (1 << i) - 1]));
    }
    for i in 0..256 {
        for mut st in [bid(PRICE, MOST), reveal(PRICE, PRICE)] {
            st.commitment[i / 8] ^= 1 << (i % 8);
            single(&st, PRICE, None);
        }
    }
    println!("одно нарушенное условие: ложных входов {alone}, принято 0");

    // Отказ клиента одинаков при любой причине и не содержит цены.
    let refusals: Vec<String> = [
        (bid(0, MOST), 0),
        (bid(MOST + 1, MOST), MOST + 1),
        (bid(PRICE, PRICE - 1), PRICE),
        (wrong(bid(PRICE, MOST)), PRICE),
        (wrong(reveal(PRICE, PRICE)), PRICE),
    ]
    .iter()
    .map(|(st, price)| format!("{:?}", prove(st, *price, &salt, &ctx, secret).unwrap_err()))
    .collect();
    assert!(refusals.iter().all(|r| *r == refusals[0]));
    assert!(!leaks(refusals.concat().as_bytes(), PRICE, &salt));
    println!("клиент: на 5 ложных входов один ответ, причины в нём нет");

    // Запись победителя скопировал соперник и вписал своё право выплаты.
    let mine = Winner {
        job: rng.array(),
        key: rng.array(),
        tau: 130,
        payout: rng.array(),
        permit: rng.array(),
        payer: rng.array(),
    };
    let st = reveal(PRICE, PRICE);
    let proof = prove(&st, PRICE, &salt, &mine.context(), rng.array()).expect("верный вход");
    let copy = Winner {
        payout: rng.array(),
        ..mine.clone()
    };
    assert_eq!(check(&st, &mine.context(), &proof), Some(true));
    assert_eq!(check(&st, &copy.context(), &proof), Some(false));
    println!("запись победителя: своя принята, копия с другим правом выплаты — PROOF_INVALID");
}

/// Серия «Закрытая ставка» и случаи ADR 0006: приватная оплата, раздел, настоящее доказательство.
fn series(rng: &mut Rng) {
    let (genesis, contract, program): (Raw, Raw, Raw) = (rng.array(), rng.array(), rng.array());
    let (name, other) = (*b"auction-1\0\0\0\0\0\0\0", *b"auction-2\0\0\0\0\0\0\0");
    let alice = Right::new(rng);
    let mut w = World::new(&[(alice.public, 1_000_000)], &[1]);
    let me = Key::new(rng);
    let context_of = Context {
        genesis,
        class: 1,
        limit: 1_000,
        authority: rng.array(),
    };
    let plan = Plan {
        kind: Kind::Deposit {
            source: alice.public,
            signature: vec![],
        },
        signer: Some(&alice),
        deposit: 2_000,
        outputs: vec![(&me, 1_000), (&me, 1_000)],
        genesis: Some(context_of.hash()),
        fields: &|op| op.deadline = 20,
        ..Plan::default()
    };
    let (op, notes) = build(rng, &w.wallet, 1, plan).expect("ввод");
    let x = X {
        op,
        context: context_of,
    };
    w.bind(&x).unwrap();
    w.request(&x).unwrap();
    w.count(&x).unwrap();
    w.decide(&x).unwrap();
    w.apply(&x, Role::A).unwrap();
    w.apply(&x, Role::B).unwrap();
    // H₁ = 100, H₂ = 120.
    w.tick(90);
    let cond = Cond {
        most: MOST,
        h1: 100,
        h2: 120,
    };
    let new = || Section::new(genesis, contract, name, program, cond.clone());
    let here = place(&genesis, &contract, &name);
    let secret: Raw = rng.array();
    let salt: Raw = rng.array();
    let c = commitment(&here, PRICE, &salt);
    let call = |f: &str, commitment, value| Call {
        contract,
        section: name,
        program,
        source: None,
        function: f.into(),
        limit: 300_000,
        commitment,
        value,
        proof: vec![],
    };
    let of = |relation, commitment, value| Statement {
        relation,
        commitment,
        place: here,
        value,
    };
    let honest = |st: Statement, price: u64, salt: Raw| {
        move |ctx: &Raw| prove(&st, price, &salt, ctx, fresh(&secret, ctx)).expect("верный вход")
    };
    let forged = |st: Statement, price: u64, salt: Raw, lie: Option<[u64; 2]>| {
        move |ctx: &Raw| prove_false(&st, (price, &salt, lie), ctx, fresh(&secret, ctx), None)
    };
    let bid = honest(of(Relation::Bid, c, MOST), PRICE, salt);
    let open = honest(of(Relation::Reveal, c, PRICE), PRICE, salt);
    let bid_call = call("bid", c, MOST);
    let open_call = call("reveal", c, PRICE);
    assert_eq!(Call::read(&bid_call.bytes()), Some(bid_call.clone()));

    // Две ставки: цена и добавка разные, открытый ответ один.
    let mut s = new();
    let first = pay(rng, &w, genesis, &notes[0], &bid_call, &bid);
    let (w1, got) = play(w.clone(), &mut s, &first, &check);
    say("первая ставка", &got);
    let (price2, salt2): (u64, Raw) = (PRICE / 3, rng.array());
    let c2 = commitment(&here, price2, &salt2);
    let bid2 = honest(of(Relation::Bid, c2, MOST), price2, salt2);
    let second = pay(rng, &w1, genesis, &notes[1], &call("bid", c2, MOST), &bid2);
    let (_, got2) = play(w1, &mut s, &second, &check);
    say("вторая ставка", &got2);
    let public = |got: &Got| match got {
        Got::Record(Record::Ready { bid, spent, .. }) => (bid.clone(), *spent),
        _ => panic!("{got:?}"),
    };
    assert_eq!(public(&got), public(&got2));
    assert_eq!(first.open_bytes(), second.open_bytes());
    println!(
        "две ставки: ответы равны вне обязательства, байты X равны: {}",
        first.open_bytes()
    );
    fields(&first);
    let answer = |s: &Section, x: &X| s.records[&x.id()].1.bytes();
    for (x, price, salt) in [(&first, PRICE, &salt), (&second, price2, &salt2)] {
        assert!(!leaks(&visible(x), price, salt) && !leaks(&answer(&s, x), price, salt));
        assert!(leaks(&bid::preimage(&here, price, salt), price, &secret));
        assert!(leaks(&bid::preimage(&here, 0, salt), price, salt));
    }
    println!("цены и добавки в X и в ответе нет, контроль поиска их находит");

    let ran = VERIFY + RUN;
    let x = pay(rng, &w, genesis, &notes[1], &bid_call, &bid);
    let (_, got) = play(w.clone(), &mut s, &x, &check);
    say("то же обязательство второй раз", &got);
    assert_eq!(got, refused(PROGRAM, 2, ran));
    let x = pay(rng, &w, genesis, &notes[1], &open_call, &open);
    let (_, got) = play(w.clone(), &mut s, &x, &check);
    say("раскрытие до H₁", &got);
    assert_eq!(got, refused(PROGRAM, 1, ran));

    let mut later = w.clone();
    later.tick(105);
    let x = pay(
        rng,
        &later,
        genesis,
        &notes[1],
        &call("reveal", c, PRICE - 1),
        &forged(of(Relation::Reveal, c, PRICE - 1), PRICE, salt, None),
    );
    let (_, got) = play(later.clone(), &mut s, &x, &check);
    say("раскрыта другая цена", &got);
    assert_eq!(got, refused(PROOF_INVALID, 0, VERIFY));
    let x = pay(rng, &later, genesis, &notes[1], &open_call, &open);
    let (_, got) = play(later.clone(), &mut s, &x, &check);
    say("раскрытие", &got);
    assert!(
        matches!(&got, Got::Record(Record::Ready { bid, .. }) if bid.price == Some(PRICE) && bid.height == 90)
    );
    assert!(
        leaks(&visible(&x), PRICE, &secret),
        "цена раскрытия открыта"
    );
    assert!(
        !leaks(&visible(&x), 0x1122_3344_5566_7788, &salt),
        "добавка раскрытия"
    );
    println!("раскрытие: цена открыта, добавки в X нет");
    let x = pay(rng, &later, genesis, &notes[1], &open_call, &open);
    let (_, got) = play(later.clone(), &mut s, &x, &check);
    say("раскрытие второй раз", &got);
    assert_eq!(got, refused(PROGRAM, 6, ran));
    let (_, got) = play(later.clone(), &mut new(), &x, &check);
    say("такой ставки нет", &got);
    assert_eq!(got, refused(PROGRAM, 4, ran));
    let x = pay(rng, &later, genesis, &notes[1], &bid_call, &bid);
    let (_, got) = play(later, &mut new(), &x, &check);
    say("ставка после H₁", &got);
    assert_eq!(got, refused(PROGRAM, 1, ran));
    // Границы сроков: ставка до H₁ включительно, раскрытие — после H₁ и до H₂ включительно.
    let given = || {
        let mut s = new();
        s.bids.insert(
            c,
            bid::Bid {
                height: 90,
                price: None,
            },
        );
        s
    };
    for (height, call, proving, ready) in [
        (100, &bid_call, &bid as Proving, true),
        (101, &bid_call, &bid, false),
        (100, &open_call, &open, false),
        (101, &open_call, &open, true),
        (120, &open_call, &open, true),
        (121, &open_call, &open, false),
    ] {
        let mut then = w.clone();
        then.tick(height);
        let mut s = if call.function == "bid" {
            new()
        } else {
            given()
        };
        let x = pay(rng, &then, genesis, &notes[1], call, proving);
        let (_, got) = play(then, &mut s, &x, &check);
        say(&format!("{} на высоте {height}", call.function), &got);
        match ready {
            true => assert!(matches!(got, Got::Record(Record::Ready { .. }))),
            false => assert_eq!(got, refused(PROGRAM, 1, ran)),
        }
    }
    // Готовый ответ, но итог ABORT: записи нет, ключ свободен.
    let mut s = new();
    let x = pay(rng, &w, genesis, &notes[1], &bid_call, &bid);
    assert!(matches!(
        s.prepare(90, &x, &check),
        Some((_, Record::Ready { .. }))
    ));
    s.finish(&x, false);
    assert!(s.bids.is_empty());
    let (_, got) = play(w.clone(), &mut s, &first, &check);
    say("та же ставка после ABORT готового ответа", &got);
    assert!(matches!(got, Got::Record(Record::Ready { .. })));

    // Дальше каждый случай меняет одну причину и начинает с пустого раздела.
    let there = place(&genesis, &contract, &other);
    let c_there = commitment(&there, PRICE, &salt);
    let foreign = Statement {
        place: there,
        ..of(Relation::Bid, c_there, MOST)
    };
    let c_zero = commitment(&here, 0, &salt);
    let c_more = commitment(&here, MOST + 1, &salt);
    let copied = Call::of(&first).expect("вызов").proof;
    let flipped = |ctx: &Raw| {
        let mut proof = bid(ctx);
        proof[20_000] ^= 4;
        proof
    };
    let invalid = refused(PROOF_INVALID, 0, VERIFY);
    let version = refused(VERSION, 0, 0);
    let source = Some(alice.public);
    let less = honest(of(Relation::Bid, c, MOST - 1), PRICE, salt);
    let cases: Vec<(&str, Call, Box<dyn Fn(&Raw) -> Vec<u8> + '_>, Got)> = vec![
        (
            "копия доказательства в другую X",
            bid_call.clone(),
            Box::new(|_| copied.clone()),
            invalid.clone(),
        ),
        (
            "бит доказательства изменил клиент",
            bid_call.clone(),
            Box::new(&flipped),
            invalid.clone(),
        ),
        (
            "p = 0",
            call("bid", c_zero, MOST),
            Box::new(forged(of(Relation::Bid, c_zero, MOST), 0, salt, None)),
            invalid.clone(),
        ),
        (
            "p = 0, заёмы нулевые",
            call("bid", c_zero, MOST),
            Box::new(forged(
                of(Relation::Bid, c_zero, MOST),
                0,
                salt,
                Some([0, 0]),
            )),
            invalid.clone(),
        ),
        (
            "p = M + 1",
            call("bid", c_more, MOST),
            Box::new(forged(
                of(Relation::Bid, c_more, MOST),
                MOST + 1,
                salt,
                None,
            )),
            invalid.clone(),
        ),
        (
            "p = M + 1, заёмы нулевые",
            call("bid", c_more, MOST),
            Box::new(forged(
                of(Relation::Bid, c_more, MOST),
                MOST + 1,
                salt,
                Some([0, 0]),
            )),
            invalid.clone(),
        ),
        (
            "обязательство неверно",
            call("bid", c2, MOST),
            Box::new(forged(of(Relation::Bid, c2, MOST), PRICE, salt, None)),
            invalid.clone(),
        ),
        (
            "C и доказательство из другого раздела",
            call("bid", c_there, MOST),
            Box::new(honest(foreign, PRICE, salt)),
            invalid.clone(),
        ),
        (
            "доказательство раскрытия у ставки",
            bid_call.clone(),
            Box::new(&open),
            invalid.clone(),
        ),
        (
            "доказательство 65 536 байт",
            bid_call.clone(),
            Box::new(|_| vec![7; MAX_PROOF]),
            invalid,
        ),
        (
            "доказательство 65 537 байт",
            bid_call.clone(),
            Box::new(|_| vec![7; MAX_PROOF + 1]),
            Got::Form,
        ),
        (
            "M входа не равна cond",
            call("bid", c, MOST - 1),
            Box::new(&less),
            refused(PROGRAM, 5, ran),
        ),
        (
            "функция вне списка",
            call("minimum", c, MOST),
            Box::new(&bid),
            version.clone(),
        ),
        (
            "другая версия программы",
            Call {
                program: genesis,
                ..bid_call.clone()
            },
            Box::new(&bid),
            version.clone(),
        ),
        (
            "другой контракт",
            Call {
                contract: genesis,
                ..bid_call.clone()
            },
            Box::new(&bid),
            version.clone(),
        ),
        (
            "другой раздел",
            Call {
                section: other,
                ..bid_call.clone()
            },
            Box::new(&bid),
            version.clone(),
        ),
        (
            "источник открыт",
            Call {
                source,
                ..bid_call.clone()
            },
            Box::new(&bid),
            version.clone(),
        ),
        (
            "доказательства нет",
            bid_call.clone(),
            Box::new(|_| vec![]),
            version,
        ),
        (
            "предел меньше на единицу",
            Call {
                limit: ran - 1,
                ..bid_call.clone()
            },
            Box::new(&bid),
            refused(RESOURCE, 0, ran - 1),
        ),
    ];
    let mut records = vec![];
    for (what, call, proving, want) in &cases {
        let x = pay(rng, &w, genesis, &notes[0], call, proving.as_ref());
        let mut s = new();
        let (_, got) = play(w.clone(), &mut s, &x, &check);
        say(what, &got);
        assert_eq!(got, *want, "{what}");
        assert!(s.bids.is_empty(), "{what}");
        if want == &refused(PROOF_INVALID, 0, VERIFY) {
            records.push(answer(&s, &x));
        }
    }
    assert!(records.len() == 10 && records.iter().all(|r| *r == records[0]));
    println!("записи PROOF_INVALID побайтно равны: {}", records.len());
    let x = pay(
        rng,
        &w,
        genesis,
        &notes[0],
        &Call {
            limit: ran,
            ..bid_call.clone()
        },
        &bid,
    );
    let (_, got) = play(w.clone(), &mut new(), &x, &check);
    say("предел ровно по расходу", &got);
    assert!(matches!(got, Got::Record(Record::Ready { .. })));

    let x = &first;
    let mut none = new();
    none.cond = None;
    let (_, got) = play(w.clone(), &mut none, x, &check);
    say("нет cond", &got);
    assert_eq!(got, refused(PROGRAM, 3, ran));
    // Ключ держит другая X, готовая и ещё не применённая.
    let mut busy = new();
    let holder = pay(rng, &w, genesis, &notes[1], &bid_call, &bid);
    assert!(matches!(
        busy.prepare(90, &holder, &check),
        Some((_, Record::Ready { .. }))
    ));
    let (_, got) = play(w.clone(), &mut busy, x, &check);
    say("ключ занят открытой X", &got);
    assert_eq!(got, refused(CONFLICT, 0, 0));
    let (_, got) = play(w.clone(), &mut new(), x, &|_, _, _| None);
    say("проверка недоступна", &got);
    assert_eq!(got, Got::Silent);
    let mut after = new();
    let panic: Verify = &|_, _, _| Some(guarded(|| panic!("её вызвал опыт")));
    let (_, got) = play(w.clone(), &mut after, x, panic);
    say("паника проверяющего", &got);
    assert_eq!(got, refused(PROOF_INVALID, 0, VERIFY));
    let next = pay(rng, &w, genesis, &notes[1], &bid_call, &bid);
    let (_, got) = play(w.clone(), &mut after, &next, &check);
    say("следующий вызов после паники", &got);
    assert!(matches!(got, Got::Record(Record::Ready { .. })));
    // Бит изменил посредник: контекст функции прежний, `связь` другая.
    let mut bad = first.clone();
    let mut changed = Call::of(&bad).expect("вызов");
    changed.proof[20_000] ^= 4;
    bad.op.kind = Kind::Call {
        body: changed.bytes(),
    };
    assert_eq!(context(&bad), context(&first));
    let (_, got) = play(w, &mut new(), &bad, &check);
    say("бит доказательства изменил посредник", &got);
    assert_eq!(got, Got::Payer(11));
}

/// Порченые биты настоящего доказательства: каждый обязан дать отказ без паники.
fn bits(seed: u64, count: usize) {
    let rng = &mut Rng(seed, 1);
    let (here, salt, ctx): (Raw, Raw, Raw) = (rng.array(), rng.array(), rng.array());
    for (relation, value) in [(Relation::Bid, MOST), (Relation::Reveal, PRICE)] {
        let st = Statement {
            relation,
            commitment: commitment(&here, PRICE, &salt),
            place: here,
            value,
        };
        let mut proof = prove(&st, PRICE, &salt, &ctx, rng.array()).expect("верный вход");
        // Один случайный бит в каждом из равных кусков: покрыто всё доказательство.
        let total = 8 * proof.len();
        let count = count.min(total);
        for i in 0..count {
            let (from, to) = (total * i / count, total * (i + 1) / count);
            let bit = from + rng.next(to - from);
            proof[bit / 8] ^= 1 << (bit % 8);
            assert_eq!(check(&st, &ctx, &proof), Some(false), "принят бит {bit}");
            proof[bit / 8] ^= 1 << (bit % 8);
        }
        assert_eq!(check(&st, &ctx, &proof), Some(true));
        println!("{relation:?}: порчено бит {count} из {total}, принято 0");
    }
    assert_eq!(PANICS.load(Relaxed), 0);
    println!("паник: 0");
}
