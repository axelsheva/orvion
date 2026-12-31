//! Работник опыта orvion-6yc.3: строит настоящие приватные операции и отдаёт только их длины.
//! Строка входа: вид, число настоящих входов, сумма одного входа, занятых мест до входа, seed владельца.
//! Строка ответа: байты доказательства, байты остальных полей X. Синтетические данные, не допуск GATE-02.
#[cfg(panic = "abort")]
compile_error!("panic = abort запрещён: библиотека перехватывает панику проверки, ADR 0005");

#[allow(dead_code)]
#[path = "../../two/src/ledger.rs"]
mod ledger;
#[allow(dead_code)]
#[path = "../../code/prototype/src/node.rs"]
mod node;
#[path = "../../code/prototype/src/tree.rs"]
mod tree;
#[allow(dead_code)]
#[path = "../../code/prototype/src/wallet.rs"]
mod wallet;

use krypton_crypto::field::digest_to_bytes;
use ledger::{Context, X};
use node::{Committee, Kind, State};
use std::collections::BTreeMap;
use std::io::Write;
use wallet::{Key, Note, Plan, Right, Rng, build};

const FEE: u64 = 10;

/// Комитет с деревом, где занято `filled` чужих мест.
fn filled(filled: u64) -> Committee {
    let mut state = State::default();
    state.open(1, 1);
    let rng = &mut Rng(filled, 1 << 40);
    let tree = &mut state.subtrees.get_mut(&1).unwrap().tree;
    for _ in 0..filled {
        tree.append(rng.digest());
    }
    Committee {
        id: 0,
        map: 0,
        genesis: [7; 32],
        state,
        journal: vec![],
        off: None,
        up: true,
    }
}

fn main() {
    let mut trees: BTreeMap<u64, Committee> = BTreeMap::new();
    let source = Right::new(&mut Rng(1, 1 << 41));
    for line in std::io::stdin().lines() {
        let line = line.expect("вход");
        let parts: Vec<&str> = line.split(' ').collect();
        let [kind, inputs, value, places, owner] = parts[..] else {
            panic!("нужно пять полей: {line}");
        };
        let number = |s: &str| s.parse::<u64>().expect("число");
        let (inputs, value) = (number(inputs), number(value));
        let base = trees
            .entry(number(places))
            .or_insert_with_key(|n| filled(*n));
        let mut c = base.clone();
        let rng = &mut Rng(number(owner), 0);
        let me = Key::new(rng);
        let notes: Vec<Note> = (0..inputs)
            .map(|_| Note {
                key: me.clone(),
                value,
                rcm: rng.digest(),
                lock: false,
            })
            .collect();
        let s = c.state.subtrees.get_mut(&1).unwrap();
        for n in &notes {
            s.tree.append(n.commitment());
        }
        s.roots = [(10, digest_to_bytes(&s.tree.root()))].into();
        let (total, other) = (inputs * value, Key::new(rng));
        let mut plan = Plan {
            inputs: notes.iter().collect(),
            commission: FEE,
            ..Plan::default()
        };
        // Половина уходит другому, остаток — сдача.
        let mut rest = total - FEE;
        match kind {
            "transfer" => {}
            "withdraw" => {
                plan.kind = Kind::Withdraw { to: [9; 32] };
                plan.withdrawal = rest / 2;
                rest -= rest / 2;
            }
            "call" => plan.kind = Kind::Call { body: vec![0; 256] },
            "deposit" => {
                plan.kind = Kind::Deposit {
                    source: source.public,
                    signature: vec![],
                };
                (plan.inputs, plan.deposit) = (vec![], total);
                plan.signer = Some(&source);
                rest = total;
            }
            _ => panic!("вид {kind}"),
        }
        plan.outputs = vec![(&other, rest / 2), (&me, rest - rest / 2)];
        let context = Context {
            genesis: c.genesis,
            class: 1,
            limit: 1_000,
            authority: rng.array(),
        };
        plan.genesis = Some(context.hash());
        let (op, _) = build(rng, &c, 1, plan).expect("доказательство");
        let proof = op.proof.len();
        println!("{proof} {}", X { op, context }.open_bytes());
        std::io::stdout().flush().unwrap();
    }
}
