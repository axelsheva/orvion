//! Ответы записаны до первого прогона. Права и карта — из [`crate::committee`]: комитет KB на высоте 40
//! ведёт B1 с 700, B2 с 0, B3 с MAX − 10, C без зачислений и Z без записей. Комиссия 10, база 7.

use types::{Outcome, Reason, Request};

use super::{Due, Side};
use crate::committee::{
    Bytes, Names, amount, bytes, committee, height, intent, label, number, rights, settings,
};
use crate::intake;
use crate::message::ToParticipant;
use crate::participant::{self, Event};
use crate::record::{Basis, Binding, Content, Denial, Hold, Posting, Record, Status, Verdict};
use crate::state::{Ledger, Stop};
use Side::{Recipient, Sender};

type Journal = Ledger<Bytes>;
type Entry = Content<Bytes>;

/// R, X и `replay_key` берут из имён, срок 40.
fn submit(r: &str, x: &str, from: &str, to: &str, units: u64, key: &str) -> Request<Bytes> {
    by(40, r, x, from, to, units, key)
}

fn by(
    expiry: u64,
    r: &str,
    x: &str,
    from: &str,
    to: &str,
    units: u64,
    key: &str,
) -> Request<Bytes> {
    let (chain_id, map) = (label("N"), number(5));
    let intent = intent(from, to, units, key, expiry);
    let from = bytes(from);
    let (r, x) = (Bytes::request(r), Bytes::op(x));
    Request::submit(chain_id, from, r, x, intent, Some(from), map).unwrap()
}

fn first(ledger: &Journal, request: &Request<Bytes>) -> Entry {
    let step = intake::receive(ledger, &settings(), request, amount(10), amount(7)).unwrap();
    step.record.unwrap()
}

fn accept(ledger: Journal, content: Entry) -> Result<Journal, Stop> {
    let record = ledger.propose(content)?;
    Ok(ledger.accept(record)?.0)
}

/// Кому, сколько, `replay_key`.
type Ask = (&'static str, u64, &'static str);
type Done = (Journal, Vec<Record<Bytes>>, Vec<Due<Bytes>>);

/// Подача целиком: состояние после неё и все её записи.
fn run(ledger: Journal, request: &Request<Bytes>) -> Done {
    let mut next = Some((Sender, first(&ledger, request)));
    let (mut ledger, mut records, mut chain) = (ledger, Vec::new(), Vec::new());
    while let Some((side, content)) = next {
        let record = ledger.propose(content.clone()).unwrap();
        records.push(record.clone());
        ledger = ledger.accept(record).unwrap().0;
        chain.push((side, content));
        next = ledger.due().cloned();
    }
    chain.remove(0);
    (ledger, records, chain)
}

fn bound(ledger: &Journal, request: &Request<Bytes>) -> Binding<Bytes> {
    match first(ledger, request) {
        Content::Bind { binding, .. } => binding,
        other => panic!("{other:?}"),
    }
}

/// Свободно, связано, ожидают, начислено, сожжено.
fn sums(ledger: &Journal, right: &str) -> [u64; 5] {
    let all = rights(ledger).balances(&bytes(right));
    let (free, tied) = (all.free, all.reserved);
    [free, tied, all.pending_credit, all.accrued_fee, all.burned].map(|sum| sum.units())
}

fn result(x: &str, basis: Basis) -> Entry {
    let (op_id, height) = (Bytes::op(x), height(40));
    Content::Result {
        op_id,
        basis,
        height,
    }
}

fn apply(x: &str, posting: Posting) -> Entry {
    let op_id = Bytes::op(x);
    Content::Apply { op_id, posting }
}

fn debit(released: u64) -> Posting {
    Posting::Debit {
        released: amount(released),
        accrued: amount(7),
        burned: amount(3),
    }
}

fn prepare(binding: &Binding<Bytes>, hold: Hold) -> Entry {
    let binding = binding.clone();
    Content::Prepare { binding, hold }
}

#[test]
fn a_transfer_ends_in_one_chain() {
    let start = committee("KB");
    let request = submit("R", "X", "B1", "Z", 25, "K");
    let binding = bound(&start, &request);
    assert_eq!(binding.members.as_slice(), [label("KB")]);
    let step = intake::receive(&start, &settings(), &request, amount(10), amount(7)).unwrap();
    assert_eq!(step.send, []);
    let (ledger, _, chain) = run(start, &request);
    let expected = [
        (Sender, prepare(&binding, Hold::Reserve(amount(35)))),
        (Recipient, prepare(&binding, Hold::Credit(amount(25)))),
        (Sender, result("X", Basis::Complete)),
        (Sender, apply("X", debit(35))),
        (Recipient, apply("X", Posting::Credit(amount(25)))),
    ];
    assert_eq!(chain, expected);
    assert_eq!(sums(&ledger, "B1"), [665, 0, 0, 7, 3]);
    assert_eq!(sums(&ledger, "Z"), [25, 0, 0, 0, 0]);
    assert!(rights(&ledger).accounts[&bytes("Z")].exists);
    // Ровно до предела получателя — тоже COMMIT.
    let (ledger, ..) = run(committee("KB"), &submit("R", "X", "B1", "B3", 10, "K"));
    assert_eq!(sums(&ledger, "B3"), [types::MAX, 0, 0, 0, 0]);
}

/// Открытый перевод B1 на 600 другому комитету: связано 610, ключ занят.
fn with_open() -> Journal {
    let ledger = committee("KB");
    let bind = first(&ledger, &submit("R0", "Y", "B1", "A1", 600, "BUSY"));
    let Content::Bind { binding, .. } = &bind else {
        panic!()
    };
    let binding = Box::new(binding.clone());
    let ledger = accept(ledger, bind).unwrap();
    assert_eq!(ledger.due(), None);
    let message = Event::Message(ToParticipant::Prepare(binding));
    let step = participant::step(&ledger, message).unwrap();
    accept(ledger, step.record.unwrap()).unwrap()
}

#[test]
fn every_refusal_keeps_the_money() {
    let spent = || run(committee("KB"), &submit("R0", "Y", "B1", "B2", 1, "SPENT")).0;
    let (clean, open) = (|| committee("KB"), with_open);
    let cases: [(Journal, Ask, Side, Reason); 8] = [
        (clean(), ("B2", 691, "K"), Sender, Reason::Insufficient),
        // Отказали бы оба: получателя уже не спрашивают.
        (clean(), ("C", 691, "K"), Sender, Reason::Insufficient),
        (open(), ("B2", 81, "K"), Sender, Reason::Conflict),
        (open(), ("B2", 691, "K"), Sender, Reason::Insufficient),
        (open(), ("B2", 1, "BUSY"), Sender, Reason::Replay),
        (spent(), ("B2", 1, "SPENT"), Sender, Reason::Replay),
        (clean(), ("C", 25, "K"), Recipient, Reason::Recipient),
        (clean(), ("B3", 11, "K"), Recipient, Reason::Limit),
    ];
    for (start, (to, units, key), side, reason) in cases {
        let request = submit("R", "X", "B1", to, units, key);
        let binding = bound(&start, &request);
        let who = if side == Sender { "B1" } else { to };
        let refuse = Content::Refuse {
            binding: binding.clone(),
            reason,
            balances: rights(&start).balances(&bytes(who)),
        };
        let held = amount(units + 10);
        let mut expected = Vec::new();
        let mut back = Posting::Nothing;
        if side == Recipient {
            expected.push((Sender, prepare(&binding, Hold::Reserve(held))));
            back = Posting::Return(held);
        }
        expected.extend([
            (side, refuse),
            (side, result("X", Basis::Refusal(label("KB")))),
            (Sender, apply("X", back)),
            (Recipient, apply("X", Posting::Nothing)),
        ]);
        let before = ["B1", to].map(|right| sums(&start, right));
        let accounts = rights(&start).accounts.clone();
        let keys = rights(&start).keys.clone();
        let (ledger, _, chain) = run(start, &request);
        assert_eq!(chain, expected);
        assert_eq!(["B1", to].map(|right| sums(&ledger, right)), before);
        assert_eq!(rights(&ledger).accounts, accounts);
        assert_eq!(rights(&ledger).keys, keys);
    }
}

#[test]
fn an_expired_transfer_is_not_bound() {
    let start = committee("KB");
    let content = first(&start, &by(39, "R", "X", "B1", "B2", 25, "K"));
    let denial = Denial::Expired;
    assert!(matches!(&content, Content::Deny { denial: found, .. } if *found == denial));
    let before = rights(&start).clone();
    let ledger = accept(start, content).unwrap();
    assert_eq!((ledger.due(), rights(&ledger)), (None, &before));
}

/// Второй R той же X цепочку не повторяет, статус даёт итог.
#[test]
fn a_finished_transfer_is_linked() {
    for (units, outcome) in [(25, Outcome::Commit), (691, Outcome::Abort)] {
        let (ledger, ..) = run(committee("KB"), &submit("R", "X", "B1", "B2", units, "K"));
        let before = rights(&ledger).clone();
        let again = submit("R2", "X", "B1", "B2", units, "K");
        let (ledger, records, _) = run(ledger, &again);
        assert!(matches!(
            records[..],
            [Record {
                content: Content::Link { .. },
                ..
            }]
        ));
        assert_eq!(rights(&ledger), &before);
        let (from, expiry) = (bytes("B1"), types::Expiry::new(height(40)).unwrap());
        let (s, x) = (Bytes::request("S"), Bytes::op("X"));
        let status = Request::status(label("N"), from, s, x, expiry, Some(from), number(5));
        let Content::Read { status, .. } = first(&ledger, &status) else {
            panic!()
        };
        assert_eq!(status, Status::Final(outcome));
    }
}

/// На каждом месте каждой из трёх цепочек верна одна запись, после цепочки — ни одной из них.
#[test]
fn any_other_record_stops_the_journal() {
    let other = bound(&committee("KB"), &submit("R", "W", "B1", "B2", 1, "W"));
    let evidence = Content::Evidence {
        op_id: Bytes::op("X"),
        participant: label("KB"),
        verdict: Verdict::Prepared,
        height: height(40),
    };
    let rise = Content::Height {
        previous: height(40),
        new: height(41),
        epoch: number(2),
    };
    for (to, units, length) in [("B2", 25, 5), ("B2", 691, 4), ("C", 25, 5)] {
        let request = submit("R", "X", "B1", to, units, "K");
        let start = committee("KB");
        let binding = bound(&start, &request);
        let refuse = |right, reason| Content::Refuse {
            binding: binding.clone(),
            reason,
            balances: rights(&start).balances(&bytes(right)),
        };
        let held = amount(units + 10);
        let wrong = [
            ("подготовка A", prepare(&binding, Hold::Reserve(held))),
            (
                "подготовка B",
                prepare(&binding, Hold::Credit(amount(units))),
            ),
            ("отказ A", refuse("B1", Reason::Insufficient)),
            ("отказ B", refuse(to, Reason::Recipient)),
            ("итог «набор полон»", result("X", Basis::Complete)),
            ("итог «отказ»", result("X", Basis::Refusal(label("KB")))),
            ("итог «срок»", result("X", Basis::Deadline)),
            ("списание", apply("X", debit(units + 10))),
            ("зачисление", apply("X", Posting::Credit(amount(units)))),
            ("возврат", apply("X", Posting::Return(held))),
            ("отмена", apply("X", Posting::Cancel(amount(units)))),
            ("применение без проводки", apply("X", Posting::Nothing)),
            ("учёт свидетельства", evidence.clone()),
            (
                "подготовка другой X",
                prepare(&other, Hold::Reserve(amount(11))),
            ),
            ("высота", rise.clone()),
        ];
        let (_, records, chain) = run(start.clone(), &request);
        assert_eq!(chain.len(), length);
        for (name, content) in &wrong[..4] {
            let found = accept(start.clone(), content.clone()).map(|_| ());
            assert_eq!(found, Err(Stop::Contradiction), "до привязки, {name}");
        }
        let mut ledger = start;
        for (place, record) in records.iter().enumerate() {
            ledger = ledger.accept(record.clone()).unwrap().0;
            let due = ledger.due().map(|(_, content)| content.clone());
            for (name, content) in &wrong {
                // После цепочки высота верна.
                if due.as_ref() == Some(content) || due.is_none() && *name == "высота" {
                    continue;
                }
                let found = accept(ledger.clone(), content.clone()).map(|_| ());
                let at = format!("{to} {units}, после записи {place}, {name}");
                assert_eq!(found, Err(Stop::Contradiction), "{at}");
            }
        }
        assert_eq!(ledger.due(), None);
    }
}

/// Привязка с одним участником, которая спорит с картой: право, участник или D — не этот журнал.
#[test]
fn a_local_binding_must_fit_the_map() {
    let start = committee("KB");
    let bind = |to, spoil: fn(&mut Binding<Bytes>)| {
        let request = submit("R", "X", "B1", to, 25, "K");
        let Content::Bind { key, mut binding } = first(&start, &request) else {
            panic!()
        };
        binding.members = types::List::new(vec![label("KB")]).unwrap();
        spoil(&mut binding);
        accept(start.clone(), Content::Bind { key, binding }).map(|_| ())
    };
    assert_eq!(bind("B2", |_| ()), Ok(()));
    let stop = Err(Stop::Contradiction);
    assert_eq!(bind("A1", |_| ()), stop);
    assert_eq!(bind("B2", |b| b.decider = label("KA")), stop);
    let other = |b: &mut Binding<Bytes>| b.members = types::List::new(vec![label("KA")]).unwrap();
    assert_eq!(bind("B2", other), stop);
}

/// Обрыв на любом месте: состояние то же, что при исполнении, и продолжает его та же запись.
#[test]
fn a_recovered_chain_continues() {
    for (to, units) in [("Z", 25), ("B2", 691), ("B3", 11)] {
        let (end, records, _) = run(committee("KB"), &submit("R", "X", "B1", to, units, "K"));
        for cut in 0..=records.len() {
            let (done, rest) = records.split_at(cut);
            let ledger = committee("KB").recover(done.to_vec()).unwrap();
            let due = ledger.due().map(|(_, content)| content);
            if cut > 0 {
                assert_eq!(due, rest.first().map(|record| &record.content));
            }
            assert_eq!(ledger.recover(rest.to_vec()).unwrap(), end);
        }
    }
}
