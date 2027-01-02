//! Ожидаемые клетки, причины и числа — из docs/d3/a10-ledger.md (#limits, #participant, #fee), а не из кода правил.

use types::{
    Amount, Expiry, Height, Intent, IntentFields, Kind, Label, List, MAX, Mode, Number, OpId,
    Outcome, Priority, Profile, Reason, Version,
};

use super::*;
use crate::record::{Balances, Binding, Content, Hold, Posting, Verdict};
use crate::state::{Participant, Role};

fn label(text: &str) -> Label {
    Label::new(text).unwrap()
}

fn op(name: &str) -> OpId {
    OpId(label(name))
}

fn number(value: u64) -> Number {
    Number::new(value).unwrap()
}

fn m1(units: u64) -> Amount {
    Amount::new(Profile::M1, units).unwrap()
}

fn m3(units: u64) -> Amount {
    Amount::new(Profile::M3, units).unwrap()
}

/// Привязка перевода `from` → `to` с комиссией `fee` и базой `base`.
fn binding(
    name: &str,
    from: &str,
    to: &str,
    key: &str,
    amount: Amount,
    fee: u64,
    base: u64,
) -> Binding {
    let sum = |units| Amount::new(amount.profile(), units).unwrap();
    let intent = Intent::new(IntentFields {
        chain_id: label("N"),
        intent_v: Version::new(1).unwrap(),
        kind: Kind::Transfer,
        source: label(from),
        recipient: label(to),
        amount,
        expiry: Expiry::new(Height(number(50))).unwrap(),
        replay_key: label(key),
        fee_limit: sum(fee),
        priority: Priority::Standard,
        mode: Mode::Model,
        protection_v: Version::new(1).unwrap(),
    })
    .unwrap();
    Binding {
        op_id: op(name),
        intent,
        rules_v: Version::new(1).unwrap(),
        epoch: number(2),
        bound_map: number(5),
        members: List::new(vec![label(from), label(to)]).unwrap(),
        decider: label("D"),
        fee: sum(fee),
        fee_base: sum(base),
    }
}

/// X из C1: A переводит B 25 без комиссии.
fn x() -> Binding {
    binding("X", "A", "B", "K1", m1(25), 0, 0)
}

fn prepare(binding: Binding) -> Event {
    Event::Message(ToParticipant::Prepare(Box::new(binding)))
}

fn decision(name: &str, outcome: Outcome) -> Event {
    Event::Message(ToParticipant::Decision {
        op_id: op(name),
        outcome,
    })
}

fn commit(name: &str) -> Event {
    decision(name, Outcome::Commit)
}

fn abort(name: &str) -> Event {
    decision(name, Outcome::Abort)
}

fn evidence(name: &str, who: &str, verdict: Verdict) -> ToDecider {
    ToDecider::Evidence {
        op_id: op(name),
        participant: label(who),
        verdict,
    }
}

fn prepared(name: &str, who: &str) -> ToDecider {
    evidence(name, who, Verdict::Prepared)
}

fn refused(name: &str, who: &str, reason: Reason) -> ToDecider {
    evidence(name, who, Verdict::Refused(reason))
}

fn applied(name: &str, who: &str, outcome: Outcome) -> ToDecider {
    ToDecider::Applied {
        op_id: op(name),
        participant: label(who),
        outcome,
    }
}

fn ask(name: &str, who: &str) -> ToDecider {
    ToDecider::AskOutcome {
        op_id: op(name),
        participant: label(who),
    }
}

fn account(owner: &str, free: Amount) -> Ledger {
    Ledger::participant(label(owner), free, true).unwrap()
}

/// AC-7: шаг, как у ведущего: каждую предложенную запись принимает `Ledger::accept`,
/// остатки дальше берутся только из свёртки.
fn run(ledger: Ledger, event: Event) -> (Ledger, Step<ToDecider>) {
    let done = step(&ledger, event).unwrap();
    let ledger = match done.record.clone() {
        Some(content) => {
            let record = ledger.propose(content).unwrap();
            ledger.accept(record).unwrap().0
        }
        None => ledger,
    };
    (ledger, done)
}

fn after(ledger: Ledger, events: impl IntoIterator<Item = Event>) -> Ledger {
    events
        .into_iter()
        .fold(ledger, |ledger, event| run(ledger, event).0)
}

fn state(ledger: &Ledger) -> &Participant {
    match ledger.role() {
        Role::Participant(p) => p,
        Role::Decider(_) | Role::Committee(..) => panic!("ожидался участник"),
    }
}

fn balances(free: u64, reserved: u64, pending: u64, accrued: u64, burned: u64) -> Balances {
    Balances {
        free: m1(free),
        reserved: m1(reserved),
        pending_credit: m1(pending),
        accrued_fee: m1(accrued),
        burned: m1(burned),
    }
}

/// Причина отказа на запрос подготовки. `None` — PREPARED.
fn answer_to(ledger: Ledger, binding: Binding) -> Option<Reason> {
    let (name, who) = (binding.op_id.clone(), ledger.owner().clone());
    let (_, done) = run(ledger, prepare(binding));
    assert!(done.record.is_some());
    match done.send.as_slice() {
        [
            ToDecider::Evidence {
                op_id,
                participant,
                verdict,
            },
        ] if *op_id == name && *participant == who => match verdict {
            Verdict::Prepared => None,
            Verdict::Refused(reason) => Some(*reason),
        },
        other => panic!("ожидалось одно свидетельство: {other:?}"),
    }
}

#[test]
fn ac1_each_reason_is_given() {
    let one = |from, to, name, key, m| binding(name, from, to, key, m1(m), 0, 0);
    // REPLAY: ключ занят подготовленной Y.
    let busy = after(
        account("A", m1(100)),
        [prepare(one("A", "B", "Y", "K1", 1))],
    );
    assert_eq!(answer_to(busy, x()), Some(Reason::Replay));
    // CONFLICT: 25 есть только вместе с суммой, связанной по Y.
    let tied = after(
        account("A", m1(30)),
        [prepare(one("A", "B", "Y", "K2", 10))],
    );
    assert_eq!(answer_to(tied, x()), Some(Reason::Conflict));
    assert_eq!(
        answer_to(account("A", m1(24)), x()),
        Some(Reason::Insufficient)
    );
    let closed = Ledger::participant(label("B"), m1(7), false).unwrap();
    assert_eq!(answer_to(closed, x()), Some(Reason::Recipient));
    assert_eq!(answer_to(account("B", m1(MAX)), x()), Some(Reason::Limit));
}

#[test]
fn ac1_the_first_broken_line_gives_the_reason() {
    // Ключ занят и денег нет: строка REPLAY стоит выше строки m + f ≤ свободно.
    let y = binding("Y", "A", "B", "K1", m1(10), 0, 0);
    let busy = after(account("A", m1(10)), [prepare(y)]);
    assert_eq!(answer_to(busy, x()), Some(Reason::Replay));
    // Право не принимает зачисления и предел превышен: RECIPIENT выше LIMIT.
    let closed = Ledger::participant(label("B"), m1(MAX), false).unwrap();
    assert_eq!(answer_to(closed, x()), Some(Reason::Recipient));
}

#[test]
fn ac1_refusal_records_the_unchanged_balances() {
    let (ledger, done) = run(account("A", m1(24)), prepare(x()));
    assert_eq!(
        done.record,
        Some(Content::Refuse {
            binding: x(),
            reason: Reason::Insufficient,
            balances: balances(24, 0, 0, 0, 0),
        })
    );
    assert_eq!(
        state(&ledger).balances(ledger.owner()),
        balances(24, 0, 0, 0, 0)
    );
}

#[test]
fn ac2_expected_credits_count_towards_the_limit() {
    let half = m1(600_000_000_000);
    let first = binding("X1", "A", "B", "K1", half, 0, 0);
    let second = binding("X2", "A", "B", "K2", half, 0, 0);
    let (ledger, done) = run(account("B", m1(0)), prepare(first));
    assert_eq!(done.send, [prepared("X1", "B")]);
    assert_eq!(state(&ledger).balances(ledger.owner()).free, m1(0));
    assert_eq!(answer_to(ledger, second), Some(Reason::Limit));
}

/// B со связанной суммой по своему исходящему переводу Y.
fn b_with_reserve(free: u64) -> Ledger {
    let y = binding("Y", "B", "A", "K2", m1(10), 0, 0);
    after(account("B", m1(free)), [prepare(y)])
}

#[test]
fn ac9_bound_money_alone_reaches_the_limit() {
    // свободно + связано + m = MAX − 25 + 25.
    assert_eq!(answer_to(b_with_reserve(MAX - 25), x()), None);
    assert_eq!(
        answer_to(b_with_reserve(MAX - 24), x()),
        Some(Reason::Limit)
    );
}

#[test]
fn ac9_accrued_fee_alone_reaches_the_limit() {
    // После COMMIT Y у B: свободно = F − 114, начислено 9, сожжено 5. С суммой m = 1000:
    // F − 105 + 1000 = MAX при F = MAX − 895. Без начисленной комиссии было бы на 9 меньше.
    let incoming = binding("X", "A", "B", "K1", m3(1000), 14, 11);
    let b = |free| {
        let y = binding("Y", "B", "A", "K2", m3(100), 14, 11);
        after(account("B", m3(free)), [prepare(y), commit("Y")])
    };
    assert_eq!(answer_to(b(MAX - 895), incoming.clone()), None);
    assert_eq!(answer_to(b(MAX - 894), incoming), Some(Reason::Limit));
}

#[test]
fn ac8_free_money_must_cover_the_sum_and_the_fee() {
    let paid = binding("X", "A", "B", "K1", m3(1000), 14, 11);
    assert_eq!(answer_to(account("A", m3(1014)), paid.clone()), None);
    assert_eq!(
        answer_to(account("A", m3(1013)), paid),
        Some(Reason::Insufficient)
    );
}

#[test]
fn ac8_conflict_ends_where_free_plus_reserved_ends() {
    // Свободно 60, связано по Y 40.
    let a = || {
        let y = binding("Y", "A", "B", "K2", m1(40), 0, 0);
        after(account("A", m1(100)), [prepare(y)])
    };
    let want = |m| binding("X", "A", "B", "K1", m1(m), 0, 0);
    assert_eq!(answer_to(a(), want(100)), Some(Reason::Conflict));
    assert_eq!(answer_to(a(), want(101)), Some(Reason::Insufficient));
}

/// AC-8: ожидаемое зачисление не связано по X: свободно 100, ожидают 40, нужно 101.
#[test]
fn ac8_expected_credit_is_not_bound_money() {
    let incoming = binding("Y", "B", "A", "K2", m1(40), 0, 0);
    let a = after(account("A", m1(100)), [prepare(incoming)]);
    let want = binding("X", "A", "B", "K1", m1(101), 0, 0);
    assert_eq!(answer_to(a, want), Some(Reason::Insufficient));
}

/// AC-8: начисленная комиссия не связана по X. После COMMIT Y свободно 3986, начислено 9.
#[test]
fn ac8_accrued_fee_is_not_bound_money() {
    let y = binding("Y", "A", "B", "K2", m3(1000), 14, 11);
    let a = after(account("A", m3(5000)), [prepare(y), commit("Y")]);
    let want = binding("X", "A", "B", "K1", m3(3987), 0, 0);
    assert_eq!(answer_to(a, want), Some(Reason::Insufficient));
}

/// AC-1: отметка «не принимает зачисления» не мешает списывать: docs/d3/a10-ledger.md#no-credit.
#[test]
fn ac1_a_right_without_credits_can_still_pay() {
    let a = Ledger::participant(label("A"), m1(100), false).unwrap();
    assert_eq!(answer_to(a, x()), None);
}

/// Клетка: запись и сообщение или остановка.
type Cell = Result<(Option<Content>, Option<ToDecider>), Stop>;

fn cell(ledger: &Ledger, event: Event) -> Cell {
    step(ledger, event).map(|done| {
        assert!(done.send.len() <= 1);
        // AC-7: предложенную запись принимает свёртка.
        if let Some(content) = done.record.clone() {
            let record = ledger.propose(content).unwrap();
            ledger.clone().accept(record).unwrap();
        }
        (done.record, done.send.into_iter().next())
    })
}

/// Все клетки таблицы участников для одной стороны. Окно W в P0 не пишут.
fn table(
    who: &str,
    start: Ledger,
    refusing: Ledger,
    reason: Reason,
    hold: Hold,
    posted: [Posting; 2],
) {
    let [on_commit, on_abort] = posted;
    // Отличие не в деньгах: сравнивают всю привязку.
    let other = Binding {
        epoch: number(3),
        ..x()
    };
    let none = start.clone();
    let ready = after(start.clone(), [prepare(x())]);
    let no = after(refusing, [prepare(x())]);
    let done = after(start.clone(), [prepare(x()), commit("X")]);
    let undone = after(start, [prepare(x()), abort("X")]);

    let stop: Cell = Err(Stop::Contradiction);
    let quiet: Cell = Ok((None, None));
    let say = |message: &ToDecider| -> Cell { Ok((None, Some(message.clone()))) };
    let apply = |posting: Posting| -> Cell {
        let content = Content::Apply {
            op_id: op("X"),
            posting,
        };
        Ok((Some(content), Some(applied("X", who, posting.outcome()))))
    };
    let fresh = |binding: Binding| -> Cell {
        Ok((
            Some(Content::Prepare { binding, hold }),
            Some(prepared("X", who)),
        ))
    };
    let yes = prepared("X", who);
    let deny = refused("X", who, reason);
    let committed = applied("X", who, Outcome::Commit);
    let aborted = applied("X", who, Outcome::Abort);
    let question = ask("X", who);
    let pending = Event::Message(ToParticipant::Pending { op_id: op("X") });

    // Колонки: нет записей, готов, отказал, применил COMMIT, применил ABORT.
    let rows: [(Event, [Cell; 5]); 7] = [
        (
            prepare(x()),
            [
                fresh(x()),
                say(&yes),
                say(&deny),
                say(&committed),
                say(&aborted),
            ],
        ),
        (
            prepare(other.clone()),
            [
                fresh(other),
                stop.clone(),
                stop.clone(),
                stop.clone(),
                stop.clone(),
            ],
        ),
        (
            commit("X"),
            [
                stop.clone(),
                apply(on_commit),
                stop.clone(),
                say(&committed),
                stop.clone(),
            ],
        ),
        (
            abort("X"),
            [
                apply(Posting::Nothing),
                apply(on_abort),
                apply(Posting::Nothing),
                stop.clone(),
                say(&aborted),
            ],
        ),
        (
            Event::Timeout(op("X")),
            [
                quiet.clone(),
                say(&question),
                say(&deny),
                quiet.clone(),
                quiet.clone(),
            ],
        ),
        (
            Event::Restart(op("X")),
            [
                quiet.clone(),
                say(&question),
                say(&deny),
                say(&committed),
                say(&aborted),
            ],
        ),
        (
            pending,
            [
                quiet.clone(),
                quiet.clone(),
                quiet.clone(),
                quiet.clone(),
                quiet.clone(),
            ],
        ),
    ];
    let columns = [none, ready, no, done, undone];
    for (event, expected) in rows {
        for (i, (ledger, want)) in columns.iter().zip(expected).enumerate() {
            assert_eq!(
                cell(ledger, event.clone()),
                want,
                "{who}, колонка {i}: {event:?}"
            );
        }
    }
}

/// AC-3, а строка PENDING — AC-12.
#[test]
fn ac3_ac12_every_cell_for_the_sender() {
    table(
        "A",
        account("A", m1(100)),
        account("A", m1(10)),
        Reason::Insufficient,
        Hold::Reserve(m1(25)),
        [
            Posting::Debit {
                released: m1(25),
                accrued: m1(0),
                burned: m1(0),
            },
            Posting::Return(m1(25)),
        ],
    );
}

/// AC-3, а строка PENDING — AC-12.
#[test]
fn ac3_ac12_every_cell_for_the_recipient() {
    table(
        "B",
        account("B", m1(7)),
        Ledger::participant(label("B"), m1(7), false).unwrap(),
        Reason::Recipient,
        Hold::Credit(m1(25)),
        [Posting::Credit(m1(25)), Posting::Cancel(m1(25))],
    );
}

#[test]
fn ac4_postings_move_money_once() {
    let (a, b) = (account("A", m1(100)), account("B", m1(7)));
    let table = [
        (a.clone(), Outcome::Commit, balances(75, 0, 0, 0, 0)),
        (a.clone(), Outcome::Abort, balances(100, 0, 0, 0, 0)),
        (b.clone(), Outcome::Commit, balances(32, 0, 0, 0, 0)),
        (b.clone(), Outcome::Abort, balances(7, 0, 0, 0, 0)),
    ];
    for (start, outcome, want) in table {
        let once = after(start, [prepare(x()), decision("X", outcome)]);
        assert_eq!(state(&once).balances(once.owner()), want, "{outcome:?}");
        let (twice, again) = run(once.clone(), decision("X", outcome));
        assert_eq!(again.record, None);
        assert_eq!(twice, once);
    }
    // ABORT без подготовки: записывают, но не проводят.
    for start in [a, b] {
        let before = state(&start).balances(start.owner());
        let once = after(start, [abort("X")]);
        let twice = after(once.clone(), [abort("X")]);
        assert_eq!(state(&once).balances(once.owner()), before);
        assert_eq!(twice, once);
    }
}

#[test]
fn ac5_replay_key_is_free_after_abort_and_spent_after_commit() {
    let other = || binding("X2", "A", "B", "K1", m1(30), 0, 0);
    let a = || after(account("A", m1(100)), [prepare(x())]);
    assert_eq!(answer_to(a(), other()), Some(Reason::Replay));
    assert_eq!(answer_to(after(a(), [abort("X")]), other()), None);
    assert_eq!(
        answer_to(after(a(), [commit("X")]), other()),
        Some(Reason::Replay)
    );
}

#[test]
fn ac6_commit_burns_half_of_the_base_rounded_down() {
    let paid = binding("X", "A", "B", "K1", m3(1000), 14, 11);
    let ready = after(account("A", m3(5000)), [prepare(paid)]);
    assert_eq!(state(&ready).balances(ready.owner()).reserved, m3(1014));
    let (ledger, done) = run(ready, commit("X"));
    assert_eq!(
        done.record,
        Some(Content::Apply {
            op_id: op("X"),
            posting: Posting::Debit {
                released: m3(1014),
                accrued: m3(9),
                burned: m3(5),
            },
        })
    );
    let balances = state(&ledger).balances(ledger.owner());
    assert_eq!(balances.free, m3(3986));
    assert_eq!(balances.reserved, m3(0));
    assert_eq!(balances.accrued_fee, m3(9));
    assert_eq!(balances.burned, m3(5));
}

#[test]
fn ac10_after_abort_without_prepare_any_binding_gets_the_abort() {
    let aborted = after(account("A", m1(100)), [abort("X")]);
    let other = binding("X", "A", "B", "K9", m1(99), 0, 0);
    for asked in [x(), other] {
        let (ledger, done) = run(aborted.clone(), prepare(asked));
        assert_eq!(done.record, None);
        assert_eq!(done.send, [applied("X", "A", Outcome::Abort)]);
        assert_eq!(ledger.position(), number(1));
    }
}

#[test]
fn ac11_a_request_for_another_side_stops() {
    let c = account("C", m1(100));
    assert_eq!(step(&c, prepare(x())), Err(Stop::Contradiction));
}

#[test]
fn restart_answers_for_the_named_operation_only() {
    let y = binding("Y", "A", "B", "K2", m1(10), 0, 0);
    let ledger = after(
        account("A", m1(100)),
        [prepare(y), abort("W"), prepare(x())],
    );
    let restart = |name| cell(&ledger, Event::Restart(op(name)));
    assert_eq!(restart("Y"), Ok((None, Some(ask("Y", "A")))));
    assert_eq!(
        restart("W"),
        Ok((None, Some(applied("W", "A", Outcome::Abort))))
    );
}

#[test]
fn the_decider_has_no_participant_rules() {
    let d = Ledger::decider(label("D"), Height(number(40))).unwrap();
    assert_eq!(step(&d, Event::Restart(op("X"))), Err(Stop::Role));
}
