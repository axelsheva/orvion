//! Два комитета, восстановление и видимость приватного перевода: orvion-6yc.51, ADR 0005. Синтетические данные, не допуск GATE-02.
//!   two run <seed>              серии двух комитетов, просмотра и полей, ответы в stdout, время в stderr
//!   two restore <seed> <всего>  восстановление кошелька на истории без доказательств
#[cfg(panic = "abort")]
compile_error!("panic = abort запрещён: библиотека перехватывает панику проверки, ADR 0005");

mod history;
mod ledger;
#[allow(dead_code)]
#[path = "../../code/prototype/src/node.rs"]
mod node;
#[path = "../../code/prototype/src/tree.rs"]
mod tree;
#[allow(dead_code)]
#[path = "../../code/prototype/src/wallet.rs"]
mod wallet;

use krypton_crypto::field::{Digest, digest_from_uniform, digest_to_bytes};
use krypton_crypto::hash::tagged_parts;
use krypton_crypto::rescue::note_commitment;
use krypton_zk::ZkError;
use ledger::{BASE, Context, DEPOSIT_EDGE, Fault, Program, ROOTS, Rec, Role, STEP, World, X};
use node::{Answer, Kind, MAX_PROOF, Raw};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::time::Instant;
use wallet::{Note, Plan, Right, Rng, build};

impl Rng {
    /// Сумма меньше 2^40.
    pub fn next_value(&mut self) -> u64 {
        self.next(1 << 40) as u64
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let number = |i: usize| args[i].parse::<u64>().expect("число");
    match args.first().map(String::as_str) {
        Some("run") if args.len() == 2 => run(number(1)),
        Some("restore") if args.len() == 3 => {
            history::restore(&mut Rng(number(1), 1 << 32), number(2) as usize)
        }
        _ => panic!("two run <seed> | two restore <seed> <всего>"),
    }
}

/// Кошелёк собирает X: новый ключ запроса, общие класс и лимит, срок на общей ступени.
struct Wallet {
    genesis: Raw,
    /// На сколько ступеней дальше последней поставить срок.
    steps: u64,
}

impl Wallet {
    fn make(&self, rng: &mut Rng, w: &World, t: u8, plan: Plan) -> Result<(X, Vec<Note>), ZkError> {
        let context = Context {
            genesis: self.genesis,
            class: 1,
            limit: 1_000,
            authority: rng.array(),
        };
        let deadline = (w.height / STEP + self.steps) * STEP;
        let fields = plan.fields;
        let plan = Plan {
            genesis: Some(context.hash()),
            fields: &|op| {
                op.deadline = deadline;
                fields(op)
            },
            ..plan
        };
        let (op, notes) = build(rng, &w.wallet, t, plan)?;
        Ok((X { op, context }, notes))
    }
}

/// Где операция останавливается.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Point {
    Commit,
    /// Оба ответа учтены, срок прошёл до записи итога.
    CommitAfterDeadline,
    ARefuses,
    BSilent,
    BRefuses,
    /// B готов, но ответ пришёл после срока.
    BLate,
}
use Point::*;

const ABORTS: [Point; 4] = [ARefuses, BSilent, BRefuses, BLate];

/// Ведёт X до конца. После каждого события `World` сверяет сумму.
fn drive(mut w: World, x: &X, point: Point, first: Role) -> Result<World, String> {
    let before: BTreeMap<_, _> = w.groups.iter().flat_map(|g| g.trees.clone()).collect();
    let mut accounts = w.groups[0].accounts.clone();
    let past = x.op.deadline + 1;
    let bound = w.bind(x)?;
    let want = point != ARefuses;
    if (bound == Answer::Held) != want {
        return Err(format!("A ответил {bound:?}"));
    }
    if want && point != BSilent {
        w.request(x)?;
        if point == BLate {
            w.tick(past);
        }
        if point == CommitAfterDeadline {
            // T — последняя высота, на которой ответ ещё учитывают.
            w.tick(x.op.deadline);
        }
        w.count(x)?;
    }
    if matches!(point, BSilent | CommitAfterDeadline) {
        // У CommitAfterDeadline итог уже предрешён, но его запись D откладывает за срок.
        if point == BSilent && w.decide(x)?.is_some() {
            return Err("итог раньше срока".into());
        }
        w.tick(past);
    }
    let commit = matches!(point, Commit | CommitAfterDeadline);
    if w.decide(x)? != Some(commit) {
        return Err("неверный итог".into());
    }
    let second = if first == Role::A { Role::B } else { Role::A };
    for role in [first, second] {
        w.apply(x, role)?;
    }
    // Повторы и поздний запрос подготовки записей не добавляют.
    let journals = |w: &World| w.groups.iter().map(|g| g.journal.len()).sum::<usize>();
    let records = journals(&w);
    w.bind(x)?;
    w.request(x)?;
    w.count(x)?;
    for role in [Role::A, Role::B] {
        w.apply(x, role)?;
    }
    if journals(&w) != records {
        return Err("повтор добавил запись".into());
    }
    if !commit {
        let after = w.groups.iter().flat_map(|g| &g.trees);
        if !after.into_iter().all(|(t, b)| b.same(&before[t])) {
            return Err("ABORT изменил поддерево".into());
        }
    } else {
        let used = &w.groups[w.owner(x.op.tree)].trees[&x.op.tree].used;
        if !x.op.nullifiers.iter().all(|n| used.get(n) == Some(&true)) {
            return Err("COMMIT не израсходовал метку".into());
        }
    }
    // Остаток каждого права, а не только сумма всех.
    let fee = i128::from(if commit { x.op.commission } else { BASE });
    match &x.op.kind {
        Kind::Deposit { source, .. } if want => {
            let gone = if commit { i128::from(x.op.deposit) } else { 0 };
            *accounts.get_mut(source).unwrap() -= gone + fee;
        }
        Kind::Withdraw { to } if commit => {
            *accounts.get_mut(to).unwrap() += i128::from(x.op.withdrawal)
        }
        _ => {}
    }
    if w.groups[0].accounts != accounts {
        return Err("остаток права не тот".into());
    }
    Ok(w)
}

fn taken(w: &World) -> i128 {
    w.groups.iter().map(|g| g.taken).sum()
}

/// Отказ до привязки: записей нет, состояние прежнее.
fn no_record(w: &World, x: &X, line: u8) {
    let mut after = w.clone();
    assert_eq!(after.bind(x), Ok(Answer::Refused(line)));
    for (a, b) in after.groups.iter().zip(&w.groups) {
        assert!(a.trees == b.trees && a.accounts == b.accounts && a.journal == b.journal);
    }
}

fn run(seed: u64) {
    let start = Instant::now();
    let rng = &mut Rng(seed, 0);
    let me = Wallet {
        genesis: rng.array(),
        steps: 2,
    };
    let (alice, carol) = (Right::new(rng), rng.array::<32>());
    let ((ann, view), (ben, _)) = (history::generation(rng), history::generation(rng));
    let funds = 1_000_000;
    let mut w = World::new(&[(alice.public, funds), (carol, 0)], &[1, 2]);
    let deposit = |v: u64, outputs| Plan {
        kind: Kind::Deposit {
            source: alice.public,
            signature: vec![],
        },
        signer: Some(&alice),
        deposit: v,
        outputs,
        ..Plan::default()
    };
    let mut notes = vec![];
    // Выходы 0–3 и 6–7 у Ann, 4–5 у Ben.
    for (t, key) in [(1, &ann), (1, &ann), (1, &ben), (2, &ann)] {
        let plan = deposit(2_000, vec![(key, 1_000), (key, 1_000)]);
        let (x, n) = me.make(rng, &w, t, plan).unwrap();
        w = drive(w, &x, Commit, Role::A).unwrap();
        notes.extend(n);
    }
    w.tick(STEP);
    let base = w;

    println!("== Перевод");
    // Дальний срок: эту операцию опыт подаёт и после ABORT другой.
    let patient = Wallet { steps: 20, ..me };
    let spend = |rng: &mut Rng, w: &World, t: u8, n: &Note| {
        let plan = Plan {
            inputs: vec![n],
            outputs: vec![(&ben, n.value - 10)],
            ..Plan::default()
        };
        patient.make(rng, w, t, plan).unwrap().0
    };
    let rival = spend(rng, &base, 1, &notes[0]);
    let again = spend(rng, &base, 1, &notes[0]);
    let mut w = base.clone();
    assert_eq!(w.bind(&rival), Ok(Answer::Accepted));
    assert_eq!(taken(&w) - taken(&base), 10);
    println!("COMMIT в одном блоке: сумма прежняя, взято 10");
    no_record(&w, &again, 9);
    println!("отказ вместо ABORT: строка 9, записи нет");
    let spent = w;

    println!("== Ввод, вывод, вызов");
    let enter = me
        .make(rng, &base, 1, deposit(500, vec![(&ann, 500)]))
        .unwrap()
        .0;
    let leave = Plan {
        kind: Kind::Withdraw { to: carol },
        inputs: vec![&notes[0]],
        outputs: vec![(&ann, 690)],
        withdrawal: 300,
        ..Plan::default()
    };
    let leave = me.make(rng, &base, 1, leave).unwrap().0;
    let call = Plan {
        kind: Kind::Call {
            body: b"opaque".to_vec(),
        },
        inputs: vec![&notes[0]],
        outputs: vec![(&ann, 990)],
        ..Plan::default()
    };
    let call = me.make(rng, &base, 1, call).unwrap().0;
    let mut free = BTreeMap::new();
    for (name, x) in [("ввод", &enter), ("вывод", &leave), ("вызов", &call)] {
        let entry = matches!(x.op.kind, Kind::Deposit { .. });
        // Условие отказа готовит сам опыт, сумма всей сети при этом прежняя.
        let ready = |point: Point| {
            let mut w = base.clone();
            match (point, &x.op.kind) {
                (ARefuses, Kind::Deposit { source, .. }) => {
                    let moved = w.groups[0].accounts.insert(*source, 100).unwrap() - 100;
                    *w.groups[0].accounts.get_mut(&carol).unwrap() += moved;
                }
                (ARefuses, _) => assert_eq!(w.bind(&rival), Ok(Answer::Accepted)),
                (BRefuses, Kind::Deposit { .. }) => {
                    let sub = &mut w.branch(1).sub;
                    sub.given_places = DEPOSIT_EDGE - 1 - sub.tree.len();
                }
                (BRefuses, Kind::Withdraw { to }) => {
                    w.groups[0].closed.insert(*to);
                }
                (BRefuses, _) => w.program = Program::Refuses,
                _ => {}
            }
            w
        };
        for point in [Commit, CommitAfterDeadline].into_iter().chain(ABORTS) {
            let from = ready(point);
            let commit = matches!(point, Commit | CommitAfterDeadline);
            let fee = match (commit, entry && point != ARefuses) {
                (true, _) => 10,
                (false, true) => i128::from(BASE),
                (false, false) => 0,
            };
            for first in [Role::A, Role::B] {
                let mut w = drive(from.clone(), x, point, first)
                    .unwrap_or_else(|e| panic!("{name} {point:?} {first:?}: {e}"));
                assert_eq!(taken(&w) - taken(&from), fee, "{name} {point:?}");
                assert_eq!(w.status(x) == Answer::Accepted, commit);
                if commit {
                    let paid = w.groups[0].accounts[&carol];
                    assert_eq!(paid, i128::from(x.op.withdrawal), "{name}: зачисление");
                    assert_eq!(w.groups[0].section.len(), usize::from(name == "вызов"));
                } else if !entry {
                    let id = x.id();
                    let after: usize = w
                        .groups
                        .iter()
                        .flat_map(|g| &g.journal)
                        .filter(|(i, r)| *i == id && *r != Rec::Bind)
                        .map(|(_, r)| r.bytes(x.open_bytes()))
                        .sum();
                    // У вызова записи B другого вида, их байты здесь не считают.
                    if name == "вывод" {
                        free.insert(
                            (name, format!("{point:?}")),
                            (Rec::Bind.bytes(x.open_bytes()), after),
                        );
                    }
                    // Вход свободен: другая операция с ним проходит.
                    if point != ARefuses {
                        assert_eq!(w.bind(&rival), Ok(Answer::Accepted), "{name} {point:?}");
                    }
                }
            }
            println!("{name} | {point:?} | A первым и B первым | сумма прежняя | взято {fee}");
        }
        let mut bad = x.clone();
        let middle = bad.op.proof.len() / 2;
        bad.op.proof[middle] ^= 1;
        no_record(&base, &bad, 11);
        // Срок уже наступил, срок не на ступени, срок на ступени, но короче её.
        let mut later = base.clone();
        later.tick(STEP + 1);
        for (w, deadline) in [(&base, STEP), (&base, 2 * STEP + 5), (&later, 2 * STEP)] {
            let mut short = x.clone();
            short.op.deadline = deadline;
            no_record(w, &short, 0);
        }
        println!(
            "{name} | неверное доказательство: строка 11, короткий срок: отказ формы | записей нет"
        );
    }
    // Доказательство в id не входит. Если к B пришло испорченное, B отказывает сам.
    let (mut w, mut bad) = (base.clone(), enter.clone());
    bad.op.proof[1_000] ^= 1;
    assert_eq!(bad.id(), enter.id());
    assert_eq!(w.bind(&enter), Ok(Answer::Held));
    w.request(&bad).unwrap();
    assert_eq!(
        w.groups[1].journal.last().unwrap().1,
        Rec::Refuse(Role::B, 11)
    );
    w.count(&enter).unwrap();
    assert_eq!(w.decide(&enter), Ok(Some(false)));
    println!("ввод | к B пришло испорченное доказательство: отказ B, строка 11, ABORT");
    let mut from = base.clone();
    from.program = Program::Fails;
    for first in [Role::A, Role::B] {
        let w = drive(from.clone(), &call, Commit, first).unwrap();
        assert!(w.groups[0].section.is_empty());
        assert_eq!(taken(&w) - taken(&from), 10);
        assert_eq!(
            w.groups[1].trees[&1].list.len(),
            base.groups[1].trees[&1].list.len() + 2
        );
    }
    println!(
        "вызов | отказ программы, строки 4–7 A13 | COMMIT, взято 10, выходы созданы, записей раздела 0"
    );

    println!("== Намеренные ошибки");
    let with = |fault| {
        let mut w = base.clone();
        w.fault = fault;
        w
    };
    for (what, fault, x, point) in [
        (
            "ABORT вывода не вернул занятое",
            Fault::KeepsHeld,
            &leave,
            BSilent,
        ),
        (
            "ABORT ввода не вернул сумму",
            Fault::KeepsDeposit,
            &enter,
            BSilent,
        ),
        (
            "B зачислил вывод дважды",
            Fault::CreditsTwice,
            &leave,
            Commit,
        ),
        (
            "ABORT оставил метки и места",
            Fault::KeepsMarks,
            &leave,
            BSilent,
        ),
    ] {
        let caught = drive(with(fault), x, point, Role::A).err().expect(what);
        println!("{what}: поймано, {caught}");
    }
    let mut w = with(Fault::LosesMark);
    assert_eq!(w.bind(&rival), Ok(Answer::Accepted));
    assert_eq!(w.bind(&again), Ok(Answer::Accepted), "ошибка не проявилась");
    println!(
        "перевод потерял метку: сумма прежняя, поймано повтором, ответ Accepted вместо строки 9"
    );

    println!("== Перенос поддерева");
    let mut w = spent.clone();
    let open = Plan {
        kind: Kind::Withdraw { to: carol },
        inputs: vec![&notes[1]],
        outputs: vec![(&ann, 690)],
        withdrawal: 300,
        ..Plan::default()
    };
    let open = me.make(rng, &base, 1, open).unwrap().0;
    assert_eq!(w.bind(&open), Ok(Answer::Held));
    w.request(&open).unwrap();
    for (what, spoil) in [
        (
            "выход пропал",
            (|p| drop(p.list.pop())) as fn(&mut ledger::Package),
        ),
        ("шифртекст изменён", |p| p.list[0].1[0] ^= 1),
        ("два выхода переставлены", |p| {
            p.list.swap(0, 1)
        }),
        ("метки пропали", |p| p.used.clear()),
        ("занятое обнулено", |p| p.sub.held = 0),
        ("записи пропали", |p| p.journal.clear()),
    ] {
        let mut bad = w.clone();
        let error = bad.migrate(1, 2, spoil).unwrap_err();
        assert_eq!(bad.owner(1), 1);
        println!("{what}: {error}, владелец прежний");
    }
    let state = w.groups[1].trees[&1].clone();
    w.migrate(1, 2, |_| ()).unwrap();
    assert!(w.owner(1) == 2 && w.owner(2) == 1 && w.groups[2].trees[&1] == state);
    println!("поддерево 1 у нового комитета, поддерево 2 у прежнего, сумма прежняя");
    no_record(&w, &again, 9);
    let busy = spend(rng, &base, 1, &notes[1]);
    no_record(&w, &busy, 9);
    println!("повтор прежнего расхода: строка 9. Вход открытого вывода занят: строка 9");
    assert_eq!(w.bind(&rival), Ok(Answer::Accepted));
    let fresh = spend(rng, &base, 1, &notes[2]);
    assert_eq!(w.bind(&fresh), Ok(Answer::Accepted));
    println!("повтор той же X: прежний ответ. Новый расход принят");
    let mut late = w.clone();
    w.count(&open).unwrap();
    assert_eq!(w.decide(&open), Ok(Some(true)));
    late.tick(open.op.deadline + 1);
    assert_eq!(late.decide(&open), Ok(Some(false)));
    for w in [&mut w, &mut late] {
        w.apply(&open, Role::A).unwrap();
        w.apply(&open, Role::B).unwrap();
    }
    assert_eq!(
        (
            w.groups[0].accounts[&carol],
            late.groups[0].accounts[&carol]
        ),
        (300, 0)
    );
    println!("открытый вывод закончил новый комитет: COMMIT и, при другом ходе, ABORT");

    println!("== Хранимые корни");
    let plan = Plan {
        inputs: vec![&notes[0]],
        outputs: vec![(&ben, 990)],
        ..Plan::default()
    };
    let old = patient.make(rng, &base, 1, plan).unwrap().0;
    let mut w = base.clone();
    w.tick(old.op.height + ROOTS as u64 * STEP - 1);
    assert_eq!(w.branch(1).sub.roots[0].0, old.op.height);
    assert_eq!(w.clone().bind(&old), Ok(Answer::Accepted));
    w.tick(w.height + 1);
    no_record(&w, &old, 8);
    println!(
        "корню {} высот: принят. {} высот: строка 8",
        ROOTS as u64 * STEP - 1,
        ROOTS as u64 * STEP
    );

    println!("== Ключ просмотра");
    let b = &spent.groups[1].trees[&1];
    let used: HashSet<Raw> = b.used.keys().copied().collect();
    let found = view.scan(1, &b.list, &used);
    let seen: Vec<_> = found
        .iter()
        .map(|f| (f.place as u32, f.value, f.spent))
        .collect();
    assert_eq!(
        seen,
        [
            (0, 1_000, true),
            (1, 1_000, false),
            (2, 1_000, false),
            (3, 1_000, false)
        ]
    );
    println!(
        "входящих видно {}, израсходован один, суммы верны",
        seen.len()
    );
    let try_key = |rng: &mut Rng, sk: Option<Digest>| {
        let plan = Plan {
            inputs: vec![&notes[1]],
            outputs: vec![(&ben, 990)],
            witness: &|w| {
                if let Some(sk) = sk {
                    w.inputs[0].sk = sk
                }
            },
            ..Plan::default()
        };
        me.make(rng, &base, 1, plan).map(|_| ())
    };
    let mixed = digest_from_uniform(&tagged_parts(
        "orvion-6yc.51/view",
        &[
            &view.seed,
            &digest_to_bytes(&view.owner),
            &digest_to_bytes(&view.nk),
        ],
    ));
    let secret = digest_from_uniform(view.seed.first_chunk().unwrap());
    for (what, sk) in [
        ("nk", view.nk),
        ("owner", view.owner),
        ("секрет шифрования", secret),
        ("хеш всех трёх", mixed),
    ] {
        println!(
            "{what} вместо sk: {}",
            try_key(rng, Some(sk)).expect_err(what)
        );
    }
    try_key(rng, None).unwrap();
    println!("тот же вход с sk: доказательство есть");

    println!("== Служебные поля");
    fields([2, 3, 4, 5].map(|i| spend(rng, &base, 1, &notes[i])));
    assert_eq!(leave.op.nullifiers[0], rival.op.nullifiers[0]);
    println!("замена после ABORT: первая метка прежняя, две операции связаны");

    println!("== Расчёт комитета");
    // Комитет сам строит выход из открытых данных: сумма, право получателя, номер заказа.
    let (job, amount) = (rng.array::<32>(), 777);
    let rcm = digest_from_uniform(&tagged_parts("orvion-6yc.51/job", &[&job]));
    let plan = Plan {
        witness: &|w| w.outputs[0].rcm = rcm,
        ..deposit(amount, vec![(&ben, amount)])
    };
    let pay = me.make(rng, &base, 1, plan).unwrap().0;
    drive(base.clone(), &pay, Commit, Role::A).unwrap();
    let who = |x: &X| {
        let guess = |owner: &Digest| {
            digest_to_bytes(&note_commitment(owner, x.op.deposit, &rcm)) == x.op.commitments[0]
        };
        [ann.spend.owner, ben.spend.owner].map(|o| guess(&o))
    };
    assert_eq!(who(&pay), [false, true]);
    assert_eq!(who(&enter), [false, false]);
    println!(
        "выплата: сумма {} открыта, получателя посторонний нашёл перебором прав",
        pay.op.deposit
    );
    println!(
        "обычный ввод: сумма {} открыта, получателя перебор не нашёл",
        enter.op.deposit
    );

    println!("== Числа R-5");
    println!(
        "ступень корня и срока {STEP}, хранимых корней {ROOTS}, вместе {} высот",
        STEP * ROOTS as u64
    );
    let marks: usize = spent.groups[1].trees.values().map(|b| b.used.len()).sum();
    assert_eq!(marks, 2 * 5, "пять X, по две метки");
    // Ключ состояния: код, поддерево, метка. Значение: занята или израсходована и op_id.
    let entry = (1 + 1 + 32) + (1 + 33 + 32);
    let full = (1u64 << 32) / 3 / 2;
    println!(
        "метки: 2 на X, {} байт на X, с ключом и op_id {}. До трети мест {full} X: {:.1} и {:.1} ГБ",
        2 * 32,
        2 * entry,
        (full * 64) as f64 / 1e9,
        (full * 2 * entry) as f64 / 1e9
    );
    for ((name, point), (open, after)) in &free {
        // A14 #unpaid: отказ A виден до записи блока, и вместо доказательства пишут хеш и размер.
        let proof = if point == "ARefuses" {
            32 + 8
        } else {
            MAX_PROOF
        };
        println!(
            "бесплатный ABORT | {name} {point} | привязка {open} байт и доказательство до {proof} | записи после неё {after}"
        );
    }
    println!("ВСЁ СОВПАЛО");
    let proofs = [&rival, &enter, &leave, &call].map(|x| x.op.proof.len());
    eprintln!(
        "доказательства {proofs:?} байт, секунд {:.1}",
        start.elapsed().as_secs_f32()
    );
}

/// Поля таблицы #payer, кроме длины доказательства: её меряет orvion-6yc.3.
fn visible(x: &X) -> [(&'static str, Vec<u8>); 8] {
    let (op, c) = (&x.op, &x.context);
    [
        ("комиссия", op.commission.to_le_bytes().to_vec()),
        ("класс", vec![c.class]),
        ("лимит", c.limit.to_le_bytes().to_vec()),
        ("позиция: номер поддерева", vec![op.tree]),
        ("позиция: первая метка", op.nullifiers[0].to_vec()),
        ("ключ запроса", c.authority.to_vec()),
        (
            "корень и его высота",
            [&op.root[..], &op.height.to_le_bytes()].concat(),
        ),
        ("срок", op.deadline.to_le_bytes().to_vec()),
    ]
}

/// Чем поле помогает постороннему: первые две операции одного владельца, вторые две — другого.
fn links(ops: &[X; 4]) -> Vec<(&'static str, &'static str)> {
    let seen = ops.each_ref().map(visible);
    let tell = |i: usize| {
        let [a, b, c, d] = seen.each_ref().map(|s| &s[i].1);
        let all: BTreeSet<_> = [a, b, c, d].into();
        match all.len() {
            1 => "одно у всех",
            4 => "новое у каждой",
            2 if a == b && c == d => "СВЯЗЫВАЕТ операции владельца",
            _ => "другое",
        }
    };
    (0..8).map(|i| (seen[0][i].0, tell(i))).collect()
}

fn fields(ops: [X; 4]) {
    for (name, answer) in links(&ops) {
        assert!(matches!(answer, "одно у всех" | "новое у каждой"), "{name}");
        println!("по правилам #payer | {name} | {answer}");
    }
    // Тот же наблюдатель, но каждый владелец нарушает одно правило.
    for (what, at, change) in [
        (
            "своя комиссия",
            0,
            (|x, who| x.op.commission += who) as fn(&mut X, u64),
        ),
        ("свой класс", 1, |x, who| {
            x.context.class += who as u8
        }),
        ("свой лимит", 2, |x, who| x.context.limit += who),
        ("своё поддерево", 3, |x, who| {
            x.op.tree += who as u8
        }),
        (
            "постоянный ключ запроса",
            5,
            |x, who| x.context.authority = [who as u8; 32],
        ),
        ("корень без общей ступени", 6, |x, who| x.op.height += who),
        ("срок без общей ступени", 7, |x, who| {
            x.op.deadline += who
        }),
    ] {
        let mut bad = ops.clone();
        for (i, x) in bad.iter_mut().enumerate() {
            change(x, i as u64 / 2);
        }
        let (name, answer) = links(&bad)[at];
        assert!(answer.starts_with("СВЯЗЫВАЕТ"), "{what}");
        println!("правило нарушено: {what} | {name} | {answer}");
    }
}
