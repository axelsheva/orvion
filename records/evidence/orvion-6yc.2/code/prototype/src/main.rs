//! Прототип приватного перевода вне сети: orvion-6yc.2, ADR 0005. Синтетические данные, не допуск GATE-02.
//!   prototype run <seed>            таблица случаев и серии, ответы в stdout, время и размеры в stderr
//!   prototype alias <поток> <всего>  подбор ключа, у метки которого часть меньше 2^32 − 1 (случай строки 3)
#[cfg(panic = "abort")]
compile_error!("panic = abort запрещён: библиотека перехватывает панику проверки, ADR 0005");

mod node;
mod tree;
mod wallet;

use krypton_crypto::field::{ZERO_DIGEST, digest_to_bytes};
use krypton_crypto::rescue::{domain, hash2, nullifier, scalar};
use krypton_zk::{AssetWitness, verify};
use node::{Answer, Answer::*, Committee, Kind, Op, ROOTS, Raw, State, alias};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;
use wallet::{Key, Note, Plan, Right, Rng, build};

/// Ключ и место найдены режимом alias: часть этой метки в поддереве 3 меньше 2^32 − 1.
const ALIAS_KEY: u64 = 145_300_911;
const ALIAS_PLACE: usize = 1;
const ALIAS_TREE: u8 = 3;

fn alias_key(i: u64) -> [krypton_crypto::Felt; 4] {
    scalar(i)
}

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
        Some("alias") if args.len() == 3 => {
            let (step, mut i) = (number(2), number(1));
            loop {
                let nk = hash2(domain::NULLIFIER_KEY, &alias_key(i), &ZERO_DIGEST);
                for place in 0..2 {
                    if alias(&mut digest_to_bytes(&nullifier(
                        &nk,
                        u64::from(ALIAS_TREE) << tree::LOCAL | place,
                    ))) {
                        return println!("ключ {i}, место {place}");
                    }
                }
                i += step;
            }
        }
        _ => panic!("prototype run <seed> | prototype alias <поток> <всего>"),
    }
}

/// Отказ с названной строкой, прежнее состояние и тот же случай без этой строки.
fn refused(name: &str, line: u8, c: &Committee, op: &Op, without: Answer) -> Committee {
    let real = verify(&op.statement(&c.genesis), &op.proof).is_ok();
    // У случаев строк 2, 4, 5, 7–10 доказательство само верно: отказывает именно правило.
    assert!(
        real || matches!(line, 1 | 11),
        "{name}: доказательство неверно"
    );
    let mut on = c.clone();
    assert_eq!(on.submit(op), Refused(line), "{name}");
    assert_eq!(on.state, c.state, "{name}: отказ изменил состояние");
    let mut off = Committee {
        off: Some(line),
        ..c.clone()
    };
    let answer = off.submit(op);
    assert_eq!(answer, without, "{name}: без строки {line}");
    println!(
        "строка {line:2} | {name} | ответ {:?} | доказательство верно: {real} | без строки: {answer:?}",
        Refused(line)
    );
    off
}

fn accepted(name: &str, c: &mut Committee, op: &Op) {
    let (total, transitions) = (c.state.total(), c.state.transitions);
    assert_eq!(c.submit(op), Accepted, "{name}");
    assert_eq!(c.state.total(), total, "{name}: сумма изменилась");
    assert_eq!(c.state.transitions, transitions + 1, "{name}");
    println!("верно     | {name} | ответ Accepted | сумма прежняя");
}

fn has(bytes: &[u8], part: &[u8]) -> bool {
    bytes.windows(part.len()).any(|w| w == part)
}

/// Все открытые байты операции.
fn public_bytes(op: &Op) -> Vec<u8> {
    format!(
        "{:?}",
        (
            &op.kind,
            op.commission,
            op.deposit,
            op.withdrawal,
            op.deadline,
            op.height
        )
    )
    .into_bytes()
    .into_iter()
    .chain(
        [
            &op.root,
            &op.nullifiers[0],
            &op.nullifiers[1],
            &op.commitments[0],
            &op.commitments[1],
        ]
        .into_iter()
        .flatten()
        .copied(),
    )
    .chain(op.ciphertexts.iter().flatten().copied())
    .chain(op.proof.iter().copied())
    .collect()
}

fn run(seed: u64) {
    let start = Instant::now();
    let rng = &mut Rng(seed, 0);
    let genesis: Raw = rng.array();
    let (alice, bob, carol) = (Right::new(rng), Right::new(rng), rng.array::<32>());
    let (ann, ben) = (Key::new(rng), Key::new(rng));
    let mut c = Committee {
        id: 1,
        map: 1,
        genesis,
        state: State::default(),
        journal: vec![],
        off: None,
        up: true,
    };
    for t in [1, 2, ALIAS_TREE] {
        c.state.open(t, 1);
    }
    c.state.accounts.insert(alice.public, 1_000_000_000);
    c.state.accounts.insert(bob.public, 1_000_000_000);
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

    println!("== Ввод");
    type Out<'a> = (&'a Rc<Key>, u64);
    let fund = |rng: &mut Rng, c: &mut Committee, name: &str, t: u8, a, b| {
        let (a, b): (Out, Out) = (a, b);
        let (op, notes) = build(rng, c, t, deposit(a.1 + b.1, vec![a, b])).unwrap();
        assert_eq!((op.fee(), op.statement(&genesis).mint), (0, a.1 + b.1));
        accepted(name, c, &op);
        eprintln!("доказательство {} байт", op.proof.len());
        (op, notes)
    };
    let (_, n) = fund(
        rng,
        &mut c,
        "первый ввод в пустое поддерево: mint больше 0, fee = 0",
        1,
        (&ann, 1_000),
        (&ann, 1_000),
    );
    let (_, small) = fund(
        rng,
        &mut c,
        "ввод двух выходов по 80",
        1,
        (&ann, 80),
        (&ann, 80),
    );
    let secret_amount = 7_340_021;
    let (_, big) = fund(
        rng,
        &mut c,
        "ввод двух выходов по 7340031",
        1,
        (&ann, secret_amount + 10),
        (&ann, secret_amount + 10),
    );
    let (_, twin) = fund(
        rng,
        &mut c,
        "ввод в поддерево 2",
        2,
        (&ann, 1_000),
        (&ann, 1_000),
    );
    let odd = Key::with(alias_key(ALIAS_KEY), &mut Rng(seed, 1 << 40));
    let (_, odd) = fund(
        rng,
        &mut c,
        "ввод в поддерево 3 на ключ с малой частью метки",
        ALIAS_TREE,
        (&odd, 1_000),
        (&odd, 1_000),
    );
    let mut locked = None;
    let (op, notes) = build(
        rng,
        &c,
        2,
        Plan {
            witness: &|w| {
                w.outputs[0].owner = Note {
                    lock: true,
                    key: ann.clone(),
                    value: 0,
                    rcm: w.outputs[0].rcm,
                }
                .owner()
            },
            ..deposit(1_000, vec![(&ann, 1_000)])
        },
    )
    .unwrap();
    accepted("ввод на выход с замком Genoryn", &mut c, &op);
    locked.replace(Note {
        lock: true,
        ..notes[0].clone()
    });
    let (locked, base) = (locked.unwrap(), c);

    println!("== Дерево");
    let place = |t: u8, n: &Note| base.state.subtrees[&t].tree.find(&n.commitment()).unwrap();
    let (p, q) = (place(1, &n[0]), place(2, &twin[0]));
    assert_eq!(p as u32, q as u32);
    assert_ne!(nullifier(&ann.spend.nk, p), nullifier(&ann.spend.nk, q));
    println!(
        "один владелец, место {} в поддеревьях 1 и 2: метки различны",
        p as u32
    );
    let wrong = base.state.subtrees[&1].roots.back().unwrap().1;
    let foreign = build(
        rng,
        &base,
        2,
        Plan {
            inputs: vec![&twin[0]],
            outputs: vec![(&ben, 990)],
            witness: &|w| w.root = krypton_crypto::field::digest_from_bytes(&wrong).unwrap(),
            ..Plan::default()
        },
    );
    println!(
        "выход поддерева 2 под корнем поддерева 1: {}",
        foreign.err().expect("доказательство не должно создаваться")
    );

    println!("== Перевод, вывод, оплата вызова");
    let mut c = base.clone();
    let record = c.open_transfer(alice.public, bob.public, secret_amount, 10);
    assert!(has(&record, &secret_amount.to_le_bytes()) && has(&record, &bob.public));
    println!("открытый перевод той же суммы: сумма и получатель видны в записи");
    let single = Plan {
        inputs: vec![&big[0]],
        outputs: vec![(&ben, secret_amount)],
        ..Plan::default()
    };
    let (one, _) = build(rng, &c, 1, single).unwrap();
    accepted("перевод с одним настоящим входом", &mut c, &one);
    for (what, bytes) in [
        ("операция", public_bytes(&one)),
        ("журнал", c.journal.join("\n").into_bytes()),
    ] {
        let secrets = [
            &digest_to_bytes(&ben.spend.owner)[..],
            &ben.kem.public().to_bytes()[..32],
            &secret_amount.to_le_bytes(),
            &secret_amount.to_be_bytes(),
            secret_amount.to_string().as_bytes(),
        ]
        .map(|s| has(&bytes, s));
        assert_eq!(secrets, [false; 5], "{what}");
    }
    println!("приватный перевод: суммы и получателя нет ни в операции, ни в журнале");
    let got = ben.read(&one, 0).expect("получатель читает свой выход");
    assert!(got.value == secret_amount && ann.read(&one, 0).is_none());
    println!("получатель прочитал выход, чужой ключ — нет");
    let (two, _) = build(
        rng,
        &c,
        1,
        Plan {
            inputs: vec![&n[0], &n[1]],
            outputs: vec![(&ben, 1_500), (&ann, 490)],
            ..Plan::default()
        },
    )
    .unwrap();
    accepted("перевод с двумя настоящими входами", &mut c, &two);
    let withdraw = |to: Raw, v: u64| Plan {
        kind: Kind::Withdraw { to },
        withdrawal: v,
        ..Plan::default()
    };
    let (out, _) = build(
        rng,
        &c,
        1,
        Plan {
            inputs: vec![&got],
            outputs: vec![(&ben, secret_amount - 510)],
            ..withdraw(carol, 500)
        },
    )
    .unwrap();
    accepted("вывод полученного выхода со сдачей", &mut c, &out);
    assert_eq!(c.state.accounts[&carol], 500);
    let call = |body: &[u8]| Plan {
        kind: Kind::Call {
            body: body.to_vec(),
        },
        ..Plan::default()
    };
    let (paid, _) = build(
        rng,
        &c,
        1,
        Plan {
            inputs: vec![&small[0]],
            outputs: vec![(&ann, 70)],
            ..call(b"opaque")
        },
    )
    .unwrap();
    accepted("оплата вызова, ответ B «готов» задан опытом", &mut c, &paid);

    println!("== Повтор, смена карты, отказы без ответа");
    let spent = c;
    let again = |rng: &mut Rng, at: &Committee, note: &Note| {
        // Прежний вход лежит в дереве, поэтому доказательство верно и после расхода.
        build(
            rng,
            at,
            1,
            Plan {
                inputs: vec![note],
                outputs: vec![(&ann, note.value - 10)],
                ..Plan::default()
            },
        )
        .unwrap()
        .0
    };
    let replay = again(rng, &spent, &big[0]);
    refused(
        "новая операция с израсходованным входом, прежняя карта",
        9,
        &spent,
        &replay,
        Accepted,
    );
    refused(
        "та же операция, новая карта и другой комитет",
        9,
        &spent.next_map(),
        &replay,
        Accepted,
    );
    let mut moved = spent.next_map();
    let other = again(rng, &moved, &big[1]);
    accepted("другой вход той же суммы, новая карта", &mut moved, &other);
    let before = moved.state.clone();
    assert_eq!(moved.submit(&one), Accepted);
    assert_eq!(moved.state, before);
    println!(
        "повтор той же операции после смены карты: прежний ответ Accepted, второго перехода нет"
    );
    let mut c = base.clone();
    let lost = again(rng, &c, &n[0]);
    let _ = c.submit(&lost); // Ответ потерян: кошелёк знает только Unknown.
    let after = c.state.clone();
    assert_eq!(
        (c.submit(&lost), c.state == after, after.transitions),
        (Accepted, true, base.state.transitions + 1)
    );
    println!("потеря ответа: кошелёк {Unknown:?}, повторный запрос Accepted, переход один");
    let mut c = Committee {
        up: false,
        ..base.clone()
    };
    assert_eq!((c.submit(&lost), c.state == base.state), (Unknown, true));
    c.up = true;
    println!("проверка недоступна: ответ Unknown, состояние прежнее");
    accepted("та же операция после возврата проверки", &mut c, &lost);

    println!("== Таблица #checks");
    let ann_990 = || vec![(&ann, 990)];
    let good = again(rng, &base, &n[0]);
    for (name, change, without) in [
        (
            "лишний байт в конце доказательства",
            (|op: &mut Op| op.proof.push(0)) as fn(&mut Op),
            Accepted,
        ),
        (
            "доказательство длиннее 153600 байт",
            |op| op.proof.resize(node::MAX_PROOF + 1, 0),
            Accepted,
        ),
        (
            "доказательство обрезано на байт",
            |op| {
                op.proof.pop();
            },
            Refused(11),
        ),
    ] {
        let mut op = good.clone();
        change(&mut op);
        refused(name, 1, &base, &op, without);
    }
    let plain = |rng: &mut Rng, plan: Plan| {
        build(
            rng,
            &base,
            1,
            Plan {
                inputs: vec![&n[0]],
                ..plan
            },
        )
        .unwrap()
        .0
    };
    let op = plain(
        rng,
        Plan {
            outputs: ann_990(),
            fields: &|op| {
                op.ciphertexts[0].pop();
            },
            ..Plan::default()
        },
    );
    refused("шифртекст короче на байт", 1, &base, &op, Accepted);
    let op = plain(
        rng,
        Plan {
            outputs: ann_990(),
            fields: &|op| op.version = 9,
            ..Plan::default()
        },
    );
    refused("неизвестная версия схемы", 2, &base, &op, Accepted);

    let mut c = base.clone();
    let spend_odd = |rng: &mut Rng, c: &Committee, fields: &dyn Fn(&mut Op)| {
        build(
            rng,
            c,
            ALIAS_TREE,
            Plan {
                inputs: vec![&odd[ALIAS_PLACE]],
                outputs: vec![(&ann, 990)],
                fields,
                ..Plan::default()
            },
        )
        .unwrap()
        .0
    };
    let op = spend_odd(rng, &c, &|_| ());
    accepted("первый расход выхода с малой частью метки", &mut c, &op);
    let op = spend_odd(rng, &c, &|op| {
        assert!(alias(&mut op.nullifiers[0]), "у метки нет малой части")
    });
    refused(
        "второй расход: к части метки прибавлен модуль",
        3,
        &c,
        &op,
        Accepted,
    );

    let op = build(
        rng,
        &base,
        1,
        Plan {
            inputs: vec![&n[0], &n[0]],
            outputs: vec![(&ann, 1_990)],
            ..Plan::default()
        },
    )
    .unwrap()
    .0;
    refused("один вход занят в обоих местах", 4, &base, &op, Accepted);
    let op = plain(
        rng,
        Plan {
            outputs: vec![(&ann, 495), (&ann, 495)],
            witness: &|w| w.outputs[1] = w.outputs[0].clone(),
            ..Plan::default()
        },
    );
    refused("два одинаковых обязательства", 4, &base, &op, Accepted);
    let op = plain(
        rng,
        Plan {
            outputs: vec![(&ann, 991)],
            deposit: 1,
            ..Plan::default()
        },
    );
    refused("перевод с mint = 1", 5, &base, &op, Accepted);
    let op = plain(
        rng,
        Plan {
            outputs: vec![(&ann, 989)],
            withdrawal: 1,
            ..Plan::default()
        },
    );
    refused("перевод с выводом 1", 5, &base, &op, Accepted);
    let op = build(
        rng,
        &base,
        1,
        Plan {
            kind: Kind::Deposit {
                source: bob.public,
                signature: vec![],
            },
            ..deposit(1_000, vec![(&ann, 1_000)])
        },
    )
    .unwrap()
    .0;
    refused("ввод с чужого права", 5, &base, &op, Accepted);
    let op = plain(
        rng,
        Plan {
            outputs: vec![(&ann, 999)],
            commission: 2,
            ..withdraw(carol, u64::MAX)
        },
    );
    let off = refused("вывод 2^64 - 1 с комиссией 2", 6, &base, &op, Accepted);
    assert_eq!(off.state.accounts[&carol], i128::from(u64::MAX));
    let op = build(
        rng,
        &base,
        1,
        Plan {
            commission: 0,
            ..Plan::default()
        },
    )
    .unwrap()
    .0;
    refused("два пустых входа и комиссия 0", 6, &base, &op, Accepted);
    let op = plain(
        rng,
        Plan {
            outputs: ann_990(),
            witness: &|w| {
                w.asset = Some(AssetWitness {
                    id: [0; 3],
                    burn: 0,
                    reveal: false,
                })
            },
            ..Plan::default()
        },
    );
    refused("утверждение версии 2, монета", 7, &base, &op, Accepted);
    let op = build(
        rng,
        &base,
        2,
        Plan {
            inputs: vec![&locked],
            outputs: ann_990(),
            ..Plan::default()
        },
    )
    .unwrap()
    .0;
    refused("утверждение с замком", 7, &base, &op, Accepted);
    let op = build(
        rng,
        &base,
        2,
        Plan {
            inputs: vec![&twin[0]],
            outputs: ann_990(),
            fields: &|op| op.tree = 1,
            ..Plan::default()
        },
    )
    .unwrap()
    .0;
    refused(
        "корень и выход поддерева 2, назван номер 1",
        8,
        &base,
        &op,
        Accepted,
    );
    let mut c = base.clone();
    let old = again(rng, &c, &n[0]);
    for _ in 0..ROOTS {
        let op = build(rng, &c, 1, deposit(2, vec![(&ann, 2)])).unwrap().0;
        assert_eq!(c.submit(&op), Accepted);
    }
    refused("слишком старый корень", 8, &c, &old, Accepted);

    let mut c = base.clone();
    let pair = |rng: &mut Rng, c: &Committee, a, b| {
        build(
            rng,
            c,
            1,
            Plan {
                inputs: vec![a, b],
                outputs: ann_990(),
                commission: 90,
                ..Plan::default()
            },
        )
    };
    let (first, second) = (
        pair(rng, &c, &n[0], &small[1]).unwrap().0,
        pair(rng, &c, &n[1], &small[1]).unwrap().0,
    );
    accepted("операция с двумя входами", &mut c, &first);
    refused(
        "вторая операция с той же второй меткой",
        9,
        &c,
        &second,
        Accepted,
    );
    let mut c = base.clone();
    let op = build(
        rng,
        &c,
        1,
        Plan {
            inputs: vec![&n[0]],
            outputs: vec![(&ann, 490)],
            ..withdraw(carol, 500)
        },
    )
    .unwrap()
    .0;
    assert_eq!(c.prepare(&op), Held);
    let next = again(rng, &c, &n[0]);
    refused("вход занят другой операцией", 9, &c, &next, Accepted);
    assert_eq!(c.finish(&op.link(&genesis), false), Aborted);
    accepted("тот же вход после ABORT", &mut c, &next);

    // Подделать доказательство нельзя, поэтому ущерб от подделки имитируют: приватный остаток ниже выданных выходов.
    let short = |balance| {
        let mut c = base.clone();
        c.state.subtrees.get_mut(&1).unwrap().balance = balance;
        c
    };
    let op = plain(rng, withdraw(carol, 990));
    refused(
        "имитация подделки: вывод с комиссией на 1 больше остатка",
        10,
        &short(999),
        &op,
        Accepted,
    );
    let mut c = short(100);
    let eighty = |rng: &mut Rng, n| {
        build(
            rng,
            &base,
            1,
            Plan {
                inputs: vec![n],
                commission: 2,
                ..withdraw(carol, 78)
            },
        )
        .unwrap()
        .0
    };
    let (first, second) = (eighty(rng, &small[0]), eighty(rng, &small[1]));
    assert_eq!(c.prepare(&first), Held);
    refused(
        "имитация подделки: второй вывод 80 при остатке 100",
        10,
        &c,
        &second,
        Accepted,
    );
    // Счётчик мест задан: миллиард настоящих выходов опыт не создаёт.
    let full = |edge: u64| {
        let mut c = base.clone();
        let s = c.state.subtrees.get_mut(&1).unwrap();
        s.given_places = edge - 1 - s.tree.len();
        c
    };
    refused(
        "заданный счётчик мест: перевод за третью мест",
        10,
        &full((1 << 32) / 3),
        &good,
        Accepted,
    );
    let op = build(rng, &base, 1, deposit(2, vec![(&ann, 2)])).unwrap().0;
    refused(
        "заданный счётчик мест: ввод за четвертью мест",
        10,
        &full((1 << 32) / 4),
        &op,
        Accepted,
    );
    let op = plain(rng, withdraw(carol, 990));
    accepted(
        "заданный счётчик мест: вывод за третью мест",
        &mut full((1 << 32) / 3),
        &op,
    );

    for (name, change) in [
        (
            "та же запись с другим получателем вывода",
            (|op: &mut Op| op.kind = Kind::Withdraw { to: [7; 32] }) as fn(&mut Op),
        ),
        ("та же запись с другим сроком", |op| {
            op.deadline += 1
        }),
        (
            "тот же вывод, комиссия и сумма переставлены",
            |op| (op.commission, op.withdrawal) = (op.commission + 1, op.withdrawal - 1),
        ),
    ] {
        let mut op = op.clone();
        change(&mut op);
        refused(name, 11, &base, &op, Accepted);
    }
    let body = plain(
        rng,
        Plan {
            outputs: ann_990(),
            ..call(b"one")
        },
    );
    refused(
        "та же запись с другим телом CALL",
        11,
        &base,
        &Op {
            kind: Kind::Call {
                body: b"two".to_vec(),
            },
            ..body
        },
        Accepted,
    );
    let op = plain(
        rng,
        Plan {
            outputs: ann_990(),
            genesis: Some([1; 32]),
            ..Plan::default()
        },
    );
    refused("та же запись с другим genesis ID", 11, &base, &op, Accepted);
    let mut op = build(
        rng,
        &base,
        2,
        Plan {
            inputs: vec![&twin[0]],
            outputs: ann_990(),
            ..Plan::default()
        },
    )
    .unwrap()
    .0;
    let (height, root) = *base.state.subtrees[&1].roots.back().unwrap();
    (op.tree, op.root, op.height) = (1, root, height);
    refused(
        "выход поддерева 2 под корнем поддерева 1",
        11,
        &base,
        &op,
        Accepted,
    );

    println!("== Испорченные доказательства");
    let (mut lines, mut c) = ([0; 12], base.clone());
    for _ in 0..500 {
        let mut op = good.clone();
        let at = rng.next(op.proof.len());
        op.proof[at] ^= 1 << rng.next(8);
        match c.submit(&op) {
            Refused(line @ (1 | 11)) => lines[line as usize] += 1,
            other => panic!("испорченное доказательство: {other:?}"),
        }
        // Проверка библиотеки отказывает и без строки 1.
        assert!(verify(&op.statement(&genesis), &op.proof).is_err());
    }
    assert_eq!(c.state, base.state);
    println!("500 испорченных бит: все отклонены строками 1 и 11, состояние прежнее");
    eprintln!(
        "испорченные биты: строка 1 — {}, строка 11 — {}",
        lines[1], lines[11]
    );

    let journal = spent
        .journal
        .iter()
        .chain(&c.journal)
        .cloned()
        .collect::<String>();
    for key in [&ann, &ben] {
        for secret in [key.spend.sk, key.spend.nk, key.spend.ak, key.spend.owner] {
            let secret = digest_to_bytes(&secret);
            let hex: String = secret.iter().map(|b| format!("{b:02x}")).collect();
            for op in [&one, &two, &out, &paid] {
                assert!(!has(&public_bytes(op), &secret));
            }
            assert!(!journal.contains(&hex[..16]));
        }
    }
    println!("ключей кошельков нет ни в операциях, ни в журнале");
    println!("ВСЁ СОВПАЛО");
    eprintln!(
        "паник в проверке: {}, секунд {:.1}",
        PANICS.load(Relaxed),
        start.elapsed().as_secs_f32()
    );
}
