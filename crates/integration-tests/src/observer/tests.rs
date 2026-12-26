//! Ожидаемые коды и числа взяты из документов: docs/d4/a19-verification.md#after-event и #no-record,
//! docs/d4/a19-verification-examples.md (Z06), docs/d3/a10-ledger.md#check, docs/d3/a10-examples.md (E17).

use std::ops::ControlFlow;

use ledger::record::{
    Balances, Basis, Binding, Content, Denial, Hold, Posting, Record, Status, Verdict,
};
use ledger::state::{Reply, Stop};
use simulator::event::{Event, Halt, Message, Sent, Source, Step};
use simulator::fates::Mode;
use simulator::input::{Fault, Heights, Input};
use simulator::leader::{End, Journals, Leader};
use simulator::medium::{self, Journal, Point};
use simulator::model::{Fate, MessageKey, Party, Role};
use simulator::random::{SplitMix64, draw_run};
use simulator::sender;
use types::{
    Amount, Answer, Code, Expiry, Height, Intent, IntentFields, Kind, Label, List, MAX, Number,
    OpId, Outcome, Priority, Profile, Reason, Request, RequestKey, Seq, Tick, Version,
};

use ledger::message::{ToDecider, ToParticipant};
use simulator::event::{Message::ToDecider as ToD, Message::ToParticipant as ToP};

use super::{Check, Given, Observer, Slice};
use crate::reference;

const X1: &str =
    "op X=X1 from=A to=B m=25 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n";
/// X1 профиля M3: m = 25 ORV, f = 14, база 11.
const PAID: &str =
    "op X=X1 from=A to=B m=2500 fee=14 fee_base=11 fee_limit=14 T=50 replay_key=K1 tick=0\n";
const C1: &str = "start A=100 B=7 h=40 nocredit=-\n";
const M3: &str = "start A=10000 B=700 h=40 nocredit=-\n";

fn input(profile: &str, start: &str, height: &str, body: &[&str]) -> Input {
    let body = body.concat();
    let text = format!(
        "trace_v=1 scenario=T profile={profile} queue=Y1 seed=-\n{start}height {height}\n{body}expect closed=ALL\nlimit steps=5000 ticks=5000\n"
    );
    Input::read(&text).unwrap()
}

fn c1() -> Input {
    input("M1", C1, "none", &[X1])
}

fn label(text: &str) -> Label {
    Label::new(text).unwrap()
}

fn x(name: &str) -> OpId {
    OpId(label(name))
}

fn number(value: u64) -> Number {
    Number::new(value).unwrap()
}

fn height(value: u64) -> Height {
    Height(number(value))
}

fn units(of: &Input, value: u64) -> Amount {
    Amount::new(of.profile, value).unwrap()
}

fn intent(source: &str, recipient: &str, amount: Amount, fee_limit: Amount, key: &str) -> Intent {
    Intent::new(IntentFields {
        chain_id: label("N"),
        intent_v: Version::new(1).unwrap(),
        kind: Kind::Transfer,
        source: label(source),
        recipient: label(recipient),
        amount,
        expiry: Expiry::new(height(50)).unwrap(),
        replay_key: label(key),
        fee_limit,
        priority: Priority::Standard,
        mode: types::Mode::Model,
        protection_v: Version::new(1).unwrap(),
    })
    .unwrap()
}

/// Привязка X по её строке `op`.
fn binding(input: &Input, name: &str) -> Binding {
    let op = input.ops.iter().find(|op| op.x == x(name)).unwrap();
    Binding {
        op_id: op.x.clone(),
        intent: intent(
            op.from.code(),
            op.to.code(),
            op.amount,
            op.fee_limit,
            op.replay_key.as_str(),
        ),
        rules_v: Version::new(1).unwrap(),
        epoch: number(2),
        bound_map: number(5),
        members: List::new(vec![label(op.from.code()), label(op.to.code())]).unwrap(),
        decider: label("D"),
        fee: op.fee,
        fee_base: op.fee_base,
    }
}

fn key(request_id: &str) -> RequestKey {
    RequestKey {
        chain_id: label("N"),
        authority: label("W"),
        method: types::Method::Submit,
        request_id: label(request_id),
    }
}

fn bind(binding: &Binding) -> Content {
    Content::Bind {
        key: key(&format!("R{}", binding.op_id.0.as_str())),
        binding: binding.clone(),
    }
}

fn evidence(name: &str, who: &str, verdict: Verdict, at: u64) -> Content {
    Content::Evidence {
        op_id: x(name),
        participant: label(who),
        verdict,
        height: height(at),
    }
}

fn result(name: &str, basis: Basis, at: u64) -> Content {
    Content::Result {
        op_id: x(name),
        basis,
        height: height(at),
    }
}

/// D записал COMMIT по X: привязка, два PREPARED, итог.
fn committed(binding: &Binding) -> Vec<Content> {
    let name = binding.op_id.0.as_str();
    vec![
        bind(binding),
        evidence(name, "A", Verdict::Prepared, 40),
        evidence(name, "B", Verdict::Prepared, 40),
        result(name, Basis::Complete, 40),
    ]
}

/// D записал ABORT по сроку без свидетельств.
fn expired(binding: &Binding) -> Vec<Content> {
    let name = binding.op_id.0.as_str();
    vec![bind(binding), result(name, Basis::Deadline, 51)]
}

/// Подготовка стороны `who` с верным числом.
fn prepare(binding: &Binding, who: &str) -> Content {
    let fields = binding.intent.fields();
    let hold = if fields.source.as_str() == who {
        Hold::Reserve(fields.amount.checked_add(binding.fee).unwrap())
    } else {
        Hold::Credit(fields.amount)
    };
    Content::Prepare {
        binding: binding.clone(),
        hold,
    }
}

fn refuse(binding: &Binding, reason: Reason) -> Content {
    let none = Amount::new(binding.fee.profile(), 0).unwrap();
    Content::Refuse {
        binding: binding.clone(),
        reason,
        balances: Balances {
            free: none,
            reserved: none,
            pending_credit: none,
            accrued_fee: none,
            burned: none,
        },
    }
}

fn apply(name: &str, posting: Posting) -> Content {
    Content::Apply {
        op_id: x(name),
        posting,
    }
}

fn m1(value: u64) -> Amount {
    Amount::new(Profile::M1, value).unwrap()
}

/// COMMIT у отправителя в M1: комиссии и сжигания нет.
fn debit(released: u64) -> Posting {
    Posting::Debit {
        released: m1(released),
        accrued: m1(0),
        burned: m1(0),
    }
}

fn credit(value: u64) -> Posting {
    Posting::Credit(m1(value))
}

fn back(value: u64) -> Posting {
    Posting::Return(m1(value))
}

fn journal(owner: &str, contents: &[Content]) -> Journal {
    let mut journal = Journal::default();
    for (n, content) in (1..).zip(contents) {
        let seq = Seq::new(number(n)).unwrap();
        let record = Record {
            owner: label(owner),
            seq,
            prev: seq.prev(),
            content: content.clone(),
        };
        journal.write_until(record, Point::Committed).unwrap();
    }
    journal
}

/// Принятые записи A, B и D.
struct World([Journal; 3]);

/// Перед записью D с новой высотой встаёт запись этой высоты.
fn world(a: &[Content], b: &[Content], d: &[Content]) -> World {
    let mut now = height(40);
    let mut log = Vec::new();
    for content in d {
        if let Content::Evidence { height: at, .. } | Content::Result { height: at, .. } = content
            && *at > now
        {
            log.push(raised(now, *at));
            now = *at;
        }
        log.push(content.clone());
    }
    World([journal("A", a), journal("B", b), journal("D", &log)])
}

fn raised(previous: Height, new: Height) -> Content {
    Content::Height {
        previous,
        new,
        epoch: number(2),
    }
}

impl World {
    fn journals(&self) -> Journals<'_> {
        let [a, b, d] = &self.0;
        Journals { a, b, d }
    }

    fn check(&self, input: &Input, step: &Step, given: Given) -> Option<Check> {
        let observer = Observer::new(input);
        observer.check(step, self.journals(), given).unwrap()
    }

    /// Ответ по одним журналам: шаг без отправок, аргументы по умолчанию.
    fn code(&self, input: &Input) -> Option<Check> {
        self.check(input, &quiet(), Given::default())
    }

    fn sum(&self, input: &Input) -> i128 {
        Observer::new(input).sum(self.journals()).unwrap()
    }

    fn slice(&self, input: &Input) -> Slice {
        Observer::new(input).slice(self.journals()).unwrap()
    }
}

fn step(event: Event, sent: Vec<Sent>) -> Step {
    Step {
        number: 1,
        tick: Tick(number(1)),
        order: 1,
        cause: None,
        event,
        record: None,
        stop: None,
        halt: None,
        sent,
    }
}

fn quiet() -> Step {
    step(Event::Check(x("X1")), Vec::new())
}

fn message_key(from: Party, to: Party, message: &Message) -> MessageKey {
    MessageKey {
        kind: label(message.kind()),
        from,
        to,
        x: message.x().clone(),
        number: 1,
    }
}

fn sent(from: Party, to: Party, message: Message) -> Sent {
    Sent {
        key: message_key(from, to, &message),
        message,
        fate: Fate {
            lost: false,
            delay: 1,
            copy: None,
        },
        first: Some(Tick(number(2))),
        second: None,
    }
}

fn evidence_message(who: &str, verdict: Verdict) -> Message {
    ToD(ToDecider::Evidence {
        op_id: x("X1"),
        participant: label(who),
        verdict,
    })
}

fn applied_message(who: &str, outcome: Outcome) -> Message {
    ToD(ToDecider::Applied {
        op_id: x("X1"),
        participant: label(who),
        outcome,
    })
}

#[test]
fn the_observer_reads_role_state_only_for_the_reply_type() {
    let source = include_str!("../observer.rs");
    let lines: Vec<_> = source
        .lines()
        .filter(|line| !line.trim_start().starts_with("//") && line.contains("state"))
        .collect();
    assert_eq!(lines, ["use ledger::state::Reply;"]);
}

/// Z06 а–и: docs/d4/a19-verification-examples.md#answers.
#[test]
fn each_z06_input_gets_its_code() {
    let input = c1();
    let x1 = binding(&input, "X1");
    let done = committed(&x1);
    let (held_a, held_b) = (prepare(&x1, "A"), prepare(&x1, "B"));
    let paid_a = apply("X1", debit(25));
    let paid_b = apply("X1", credit(25));

    // а) COMMIT применила только A. Наблюдатель насчитал 82.
    let only_a = world(
        &[held_a.clone(), paid_a.clone()],
        std::slice::from_ref(&held_b),
        &done,
    );
    assert_eq!((only_a.sum(&input), only_a.code(&input)), (107, None));
    let given = Given {
        sum: Some(82),
        ..Given::default()
    };
    assert_eq!(only_a.check(&input, &quiet(), given), Some(Check::Sum));

    // б) COMMIT применил только B. 107 и PENDING — верно.
    let only_b = world(
        std::slice::from_ref(&held_a),
        &[held_b.clone(), paid_b.clone()],
        &done,
    );
    assert_eq!(
        (only_b.sum(&input), only_b.slice(&input)),
        (107, Slice::Pending)
    );
    let given = Given {
        sum: Some(107),
        slice: Some(Slice::Pending),
        ..Given::default()
    };
    assert_eq!(only_b.check(&input, &quiet(), given), None);

    // в) A применила ABORT, у D итога нет. Сумма 107.
    let early = world(
        &[held_a.clone(), apply("X1", back(25))],
        std::slice::from_ref(&held_b),
        &[bind(&x1)],
    );
    assert_eq!(early.code(&input), Some(Check::Set));

    // г) У B две записи применения COMMIT, остаток B 57.
    let twice = world(
        &[held_a.clone(), paid_a.clone()],
        &[held_b.clone(), paid_b.clone(), paid_b.clone()],
        &done,
    );
    assert_eq!(twice.code(&input), Some(Check::Once));

    // д) ABORT применила только A. Наблюдатель отдал срез 100 и 7.
    let aborted = world(
        &[held_a.clone(), apply("X1", back(25))],
        std::slice::from_ref(&held_b),
        &expired(&x1),
    );
    let given = Given {
        slice: Some(Slice::Full([100, 7])),
        ..Given::default()
    };
    assert_eq!(aborted.check(&input, &quiet(), given), Some(Check::Slice));

    // ж) A отправила PREPARED, а граница её журнала осталась прежней.
    let early = world(&[], &[], &[bind(&x1)]);
    let prepared = sent(Party::A, Party::D, evidence_message("A", Verdict::Prepared));
    let shot = step(Event::Check(x("X1")), vec![prepared]);
    assert_eq!(
        early.check(&input, &shot, Given::default()),
        Some(Check::Reply)
    );

    // з) A записала отказ CONFLICT при свободных 100.
    let wrong = world(&[refuse(&x1, Reason::Conflict)], &[], &[bind(&x1)]);
    assert_eq!(wrong.code(&input), Some(Check::Refusal));
}

#[test]
fn two_commits_of_one_replay_key_are_key() {
    let second =
        "op X=X2 from=A to=B m=10 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n";
    let input = input("M1", C1, "none", &[X1, second]);
    let (x1, x2) = (binding(&input, "X1"), binding(&input, "X2"));
    let side = |who: &str, post: fn(u64) -> Posting| {
        [
            prepare(&x1, who),
            apply("X1", post(25)),
            prepare(&x2, who),
            apply("X2", post(10)),
        ]
    };
    let d = [committed(&x1), committed(&x2)].concat();
    let journals = world(&side("A", debit), &side("B", credit), &d);
    assert_eq!(journals.sum(&input), 107);
    assert_eq!(journals.code(&input), Some(Check::Key));
}

#[test]
fn a_recipient_over_the_limit_is_range() {
    let big = "op X=X1 from=A to=B m=3 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n";
    let start = format!("start A=100 B={MAX} h=40 nocredit=-\n");
    let input = input("M1", &start, "none", &[big]);
    let x1 = binding(&input, "X1");
    let journals = world(
        &[prepare(&x1, "A"), apply("X1", debit(3))],
        &[prepare(&x1, "B"), apply("X1", credit(3))],
        &committed(&x1),
    );
    assert_eq!(journals.code(&input), Some(Check::Range));
    // Ожидаемое зачисление входит в предел ещё до применения.
    let prepared = world(&[], &[prepare(&x1, "B")], &[bind(&x1)]);
    assert_eq!(prepared.code(&input), Some(Check::Range));
}

#[test]
fn a_negative_balance_is_range() {
    let input = c1();
    let x1 = binding(&input, "X1");
    let hold = Content::Prepare {
        binding: x1.clone(),
        hold: Hold::Reserve(m1(101)),
    };
    let journals = world(&[hold], &[], &[bind(&x1)]);
    assert_eq!(journals.code(&input), Some(Check::Range));
}

#[test]
fn a_second_commit_at_the_sender_is_once() {
    let input = c1();
    let x1 = binding(&input, "X1");
    let paid = apply("X1", debit(25));
    let journals = world(
        &[prepare(&x1, "A"), paid.clone(), paid],
        &[prepare(&x1, "B")],
        &committed(&x1),
    );
    // Второе применение в остатки не входит: иначе это был бы RANGE.
    assert_eq!(journals.code(&input), Some(Check::Once));
}

#[test]
fn a_second_equal_result_is_once() {
    let input = c1();
    let x1 = binding(&input, "X1");
    let mut d = committed(&x1);
    d.push(result("X1", Basis::Complete, 40));
    let journals = world(&[prepare(&x1, "A")], &[prepare(&x1, "B")], &d);
    assert_eq!(journals.code(&input), Some(Check::Once));
}

/// ABORT по отказу B, A вернула `returned` вместо 25.
fn refused_abort(returned: u64) -> (Input, World) {
    let start = "start A=100 B=7 h=40 nocredit=B\n";
    let input = input("M1", start, "none", &[X1]);
    let x1 = binding(&input, "X1");
    let verdict = Verdict::Refused(Reason::Recipient);
    let d = [
        bind(&x1),
        evidence("X1", "B", verdict, 40),
        result("X1", Basis::Refusal(label("B")), 40),
    ];
    let b = [
        refuse(&x1, Reason::Recipient),
        apply("X1", Posting::Nothing),
    ];
    let a = [prepare(&x1, "A"), apply("X1", back(returned))];
    let journals = world(&a, &b, &d);
    (input, journals)
}

#[test]
fn a_short_return_at_the_sender_is_sum_without_a_substituted_sum() {
    let (input, good) = refused_abort(25);
    assert_eq!((good.sum(&input), good.code(&input)), (107, None));
    let (input, short) = refused_abort(24);
    assert_eq!(
        (short.sum(&input), short.code(&input)),
        (106, Some(Check::Sum))
    );
}

/// Связанное по X в формулу не входит, поэтому недосписанное видит только эталон.
#[test]
fn a_short_debit_on_a_closed_slice_is_ref() {
    let input = c1();
    let x1 = binding(&input, "X1");
    let journals = world(
        &[prepare(&x1, "A"), apply("X1", debit(24))],
        &[prepare(&x1, "B"), apply("X1", credit(25))],
        &committed(&x1),
    );
    assert_eq!(journals.sum(&input), 107);
    assert_eq!(journals.code(&input), Some(Check::Ref));
}

#[test]
fn an_unexpected_halt_is_stop_and_a_planned_stop_is_not() {
    let input = c1();
    let empty = world(&[], &[], &[]);
    let halts = [
        Halt::Ledger(Stop::Contradiction),
        Halt::Sender(sender::State::Closed),
    ];
    for halt in halts {
        let mut halted = quiet();
        halted.halt = Some(halt);
        let code = empty.check(&input, &halted, Given::default());
        assert_eq!(code, Some(Check::Stop));
        let expected = Given {
            stop_expected: true,
            ..Given::default()
        };
        assert_eq!(empty.check(&input, &halted, expected), None);
    }
    let mut planned = quiet();
    planned.stop = Some(Point::Committed);
    assert_eq!(empty.check(&input, &planned, Given::default()), None);
}

/// Прогон ведущего: на каждом шаге ответ «верно». Отдаёт сумму и признак,
/// применил ли уже отправитель, после каждого шага.
fn watched(input: &Input, mode: Mode, sender: Role) -> (Leader, Vec<(i128, bool)>) {
    let observer = Observer::new(input);
    let mut leader = Leader::new(input, mode).unwrap();
    let mut seen = Vec::new();
    let end = leader
        .run(|step, journals| {
            let code = observer.check(step, journals, Given::default());
            assert_eq!(code, Ok(None), "seed {:?}: {step:?}", input.seed);
            let own = if sender == Role::A {
                journals.a
            } else {
                journals.b
            };
            let applied = own
                .accepted()
                .unwrap()
                .iter()
                .any(|r| matches!(r.content, Content::Apply { .. }));
            seen.push((observer.sum(journals).unwrap(), applied));
            ControlFlow::Continue(())
        })
        .unwrap();
    assert_eq!(end, End::Rest);
    (leader, seen)
}

fn bases(journals: Journals<'_>) -> Vec<Basis> {
    let records = journals.d.accepted().unwrap().iter();
    records
        .filter_map(|r| match &r.content {
            Content::Result { basis, .. } => Some(basis.clone()),
            _ => None,
        })
        .collect()
}

/// Три ветви T02 и обе очередности применения: docs/d4/a19-verification.md#t02.
#[test]
fn the_sum_is_107_after_every_event_of_t02() {
    for (from, to, amount) in [("A", "B", 25), ("B", "A", 7)] {
        let op = format!(
            "op X=X1 from={from} to={to} m={amount} fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n"
        );
        let sender = Role::from_code(from).unwrap();
        for later in ["A", "B"] {
            let second =
                |kind| format!("decision key={kind}:D:{later}:X1:1 lost=0 delay=2 copy=-\n");
            let lost: String = (1..=3)
                .map(|n| format!("decision key=PREPARED:B:D:X1:{n} lost=1 delay=1 copy=-\n"))
                .collect();
            let refusing = format!("start A=100 B=7 h=40 nocredit={to}\n");
            let branches = [
                (C1, "none", second("COMMIT"), Basis::Complete),
                (
                    refusing.as_str(),
                    "none",
                    second("ABORT"),
                    Basis::Refusal(label(to)),
                ),
                (C1, "40:51", lost + &second("ABORT"), Basis::Deadline),
            ];
            for (start, heights, decisions, basis) in branches {
                let body = [op.as_str(), &decisions, "control silent=K\n"];
                let input = input("M1", start, heights, &body);
                let (leader, seen) = watched(&input, Mode::Replay, sender);
                assert_eq!(bases(leader.journals()), [basis], "{from} {later}");
                assert!(seen.iter().any(|(_, applied)| *applied));
                assert!(seen.iter().all(|(sum, _)| *sum == 107), "{seen:?}");
            }
        }
    }
}

/// E17 и E18: docs/d3/a10-examples.md.
#[test]
fn the_paid_sum_drops_by_the_burned_half_when_the_sender_applies() {
    for later in ["A", "B"] {
        let second = format!("decision key=COMMIT:D:{later}:X1:1 lost=0 delay=2 copy=-\n");
        let input = input("M3", M3, "none", &[PAID, &second, "control silent=K\n"]);
        let (leader, seen) = watched(&input, Mode::Replay, Role::A);
        for (sum, applied) in &seen {
            assert_eq!(*sum, if *applied { 10_695 } else { 10_700 }, "{later}");
        }
        assert!(seen.iter().any(|(_, applied)| *applied));
        let observer = Observer::new(&input);
        let slice = observer.slice(leader.journals()).unwrap();
        assert_eq!(slice, Slice::Full([7_486, 3_200]));
    }
}

#[test]
fn an_abort_at_the_sender_only_keeps_the_sum_but_the_slice_is_pending() {
    let input = c1();
    let x1 = binding(&input, "X1");
    let a = [prepare(&x1, "A"), apply("X1", back(25))];
    let half = world(&a, &[prepare(&x1, "B")], &expired(&x1));
    assert_eq!((half.sum(&input), half.code(&input)), (107, None));
    assert_eq!(half.slice(&input), Slice::Pending);
    let full = Given {
        slice: Some(Slice::Full([100, 7])),
        ..Given::default()
    };
    assert_eq!(half.check(&input, &quiet(), full), Some(Check::Slice));
    let b = [prepare(&x1, "B"), apply("X1", Posting::Cancel(m1(25)))];
    let closed = world(&a, &b, &expired(&x1));
    assert_eq!(closed.slice(&input), Slice::Full([100, 7]));
    assert_eq!(closed.check(&input, &quiet(), full), None);
}

/// Запрос K по X1 с ключом `request_id`.
fn submit(request_id: &str, intent: Intent, permit: Option<&str>, map: u64) -> Request {
    Request::submit(
        label("N"),
        label("W"),
        label(request_id),
        x("X1"),
        intent,
        permit.map(label),
        number(map),
    )
    .unwrap()
}

fn requested(request: &Request) -> Event {
    let message = Message::Request {
        request: Box::new(request.clone()),
        fee: m1(0),
        fee_base: m1(0),
        source: Source::Sender,
    };
    Event::Message(message_key(Party::K, Party::D, &message), message)
}

/// Код шага D, который ответил на `request`.
fn answered(journals: &World, request: &Request, reply: Reply, record: bool) -> Option<Check> {
    let message = Message::Reply {
        op_id: x("X1"),
        reply,
        map: number(5),
        source: Source::Sender,
    };
    let mut shot = step(requested(request), vec![sent(Party::D, Party::K, message)]);
    shot.record = record.then_some(types::RecordKind::Bind);
    journals.check(&c1(), &shot, Given::default())
}

fn plain(answer: Answer) -> Reply {
    Reply { answer, read: None }
}

#[test]
fn every_answer_without_a_record_is_checked_against_the_request_and_the_journal() {
    let input = c1();
    let x1 = binding(&input, "X1");
    let c1_intent = x1.intent.clone();
    let thirty = intent("A", "B", m1(30), m1(0), "K1");
    let good = submit("RX1", c1_intent.clone(), Some("U1"), 5);
    let new_key = |permit, map| submit("Q1", c1_intent.clone(), permit, map);
    let same_right = submit("Q1", intent("A", "A", m1(25), m1(0), "K1"), Some("U1"), 5);
    let too_big = submit("Q1", intent("A", "B", m1(MAX), m1(1), "K1"), Some("U1"), 5);
    let empty = world(&[], &[], &[]);
    let bound = world(&[], &[], &[bind(&x1)]);

    use Answer::{AuthorizationRefusal as Auth, FormRefusal as Form};
    use Answer::{IdempotencyConflict as Conflict, StaleMap};
    let other = submit("RX1", thirty.clone(), Some("U1"), 5);
    let cases = [
        // Строка 1: права разные, m + fee_limit не выше MAX.
        ("same right", &empty, &same_right, Form, true),
        ("too big", &empty, &too_big, Form, true),
        (
            "same right, another answer",
            &empty,
            &same_right,
            Auth,
            false,
        ),
        (
            "bound to another intent",
            &bound,
            &submit("Q1", thirty.clone(), Some("U1"), 5),
            Form,
            true,
        ),
        ("good form", &empty, &good, Form, false),
        // Строка 6.
        ("no permit", &empty, &new_key(None, 5), Auth, true),
        ("permit", &empty, &new_key(Some("U1"), 5), Auth, false),
        (
            "no permit but bound",
            &bound,
            &new_key(None, 5),
            Auth,
            false,
        ),
        (
            "no permit but stale",
            &empty,
            &new_key(None, 4),
            Auth,
            false,
        ),
        // Строка 4.
        ("old map", &empty, &new_key(Some("U1"), 4), StaleMap, true),
        (
            "current map",
            &empty,
            &new_key(Some("U1"), 5),
            StaleMap,
            false,
        ),
        (
            "old map but recorded",
            &bound,
            &submit("RX1", c1_intent.clone(), Some("U1"), 4),
            StaleMap,
            false,
        ),
        // Строка 3.
        ("other content", &bound, &other, Conflict, true),
        ("same content", &bound, &good, Conflict, false),
        ("new key", &empty, &other, Conflict, false),
    ];
    for (name, journals, request, answer, right) in cases {
        let code = answered(journals, request, plain(answer), false);
        assert_eq!(code, (!right).then_some(Check::Reply), "{name}");
    }
    // Шаг с новой записью ответа без записи не даёт.
    for (request, answer) in [(&same_right, Form), (&new_key(None, 5), Auth)] {
        let code = answered(&empty, request, plain(answer), true);
        assert_eq!(code, Some(Check::Reply), "{answer:?}");
    }
    // Отказ формы ничего не читал.
    let reply = Reply {
        answer: Form,
        read: Some((number(0), height(40))),
    };
    let code = answered(&empty, &same_right, reply, false);
    assert_eq!(code, Some(Check::Reply));
}

#[test]
fn a_pending_to_a_participant_needs_a_binding_without_a_result() {
    let input = c1();
    let x1 = binding(&input, "X1");
    let asked = ToD(ToDecider::AskOutcome {
        op_id: x("X1"),
        participant: label("A"),
    });
    let event = Event::Message(message_key(Party::A, Party::D, &asked), asked);
    let pending = ToP(ToParticipant::Pending { op_id: x("X1") });
    let shot = step(event, vec![sent(Party::D, Party::A, pending)]);
    let cases = [
        ("waiting", vec![bind(&x1)], None),
        ("decided", expired(&x1), Some(Check::Reply)),
        ("unknown", Vec::new(), Some(Check::Reply)),
    ];
    for (name, d, code) in cases {
        let journals = world(&[], &[], &d);
        assert_eq!(
            journals.check(&input, &shot, Given::default()),
            code,
            "{name}"
        );
    }
    // Без вопроса об итоге PENDING участнику не шлют.
    let unasked = step(Event::Check(x("X1")), shot.sent.clone());
    let journals = world(&[], &[], &[bind(&x1)]);
    let code = journals.check(&input, &unasked, Given::default());
    assert_eq!(code, Some(Check::Reply));
}

#[test]
fn not_applied_is_true_only_without_an_apply_record() {
    let input = c1();
    let x1 = binding(&input, "X1");
    let state = |applied| {
        let message = Message::State {
            op_id: x("X1"),
            side: Role::B,
            applied,
        };
        step(
            Event::Check(x("X1")),
            vec![sent(Party::B, Party::K, message)],
        )
    };
    let waiting = world(&[prepare(&x1, "A")], &[prepare(&x1, "B")], &committed(&x1));
    let done = world(
        &[prepare(&x1, "A"), apply("X1", debit(25))],
        &[prepare(&x1, "B"), apply("X1", credit(25))],
        &committed(&x1),
    );
    let cases = [
        (&waiting, None, None),
        (&done, None, Some(Check::Reply)),
        (&done, Some(Outcome::Commit), None),
        (&done, Some(Outcome::Abort), Some(Check::Reply)),
        (&waiting, Some(Outcome::Commit), Some(Check::Reply)),
    ];
    for (journals, applied, code) in cases {
        let got = journals.check(&input, &state(applied), Given::default());
        assert_eq!(got, code, "{applied:?}");
    }
}

#[test]
fn an_answer_from_a_record_needs_that_record() {
    let input = c1();
    let x1 = binding(&input, "X1");
    let good = submit("RX1", x1.intent.clone(), Some("U1"), 5);
    let empty = world(&[], &[], &[]);
    let bound = world(&[], &[], &[bind(&x1)]);
    let accepted = plain(Answer::Accepted);
    assert_eq!(answered(&bound, &good, accepted, true), None);
    // Повтор прежнего ответа без новой записи.
    assert_eq!(answered(&bound, &good, accepted, false), None);
    assert_eq!(answered(&empty, &good, accepted, false), Some(Check::Reply));

    let status = Request::status(
        label("N"),
        label("W"),
        label("S1"),
        x("X1"),
        Expiry::new(height(50)).unwrap(),
        Some(label("U1")),
        number(5),
    );
    let read = Content::Read {
        key: status.key().clone(),
        op_id: x("X1"),
        expiry: Expiry::new(height(50)).unwrap(),
        position: number(1),
        height: height(40),
        status: Status::Pending,
    };
    let journals = world(&[], &[], &[bind(&x1), read]);
    let pending = |position| Reply {
        answer: Answer::Pending,
        read: Some((number(position), height(40))),
    };
    assert_eq!(answered(&journals, &status, pending(1), true), None);
    let code = answered(&journals, &status, pending(2), true);
    assert_eq!(code, Some(Check::Reply));
}

#[test]
fn answers_of_a_timer_and_a_restart_come_from_records() {
    let input = c1();
    let x1 = binding(&input, "X1");
    let journals = world(
        &[prepare(&x1, "A"), apply("X1", debit(25))],
        &[prepare(&x1, "B")],
        &committed(&x1),
    );
    let code = |event, from, to, message| {
        let shot = step(event, vec![sent(from, to, message)]);
        journals.check(&input, &shot, Given::default())
    };
    let timer = |party| Event::Timer(party, x("X1"));
    let commit = |outcome| {
        ToP(ToParticipant::Decision {
            op_id: x("X1"),
            outcome,
        })
    };
    let prepared = evidence_message("B", Verdict::Prepared);
    assert_eq!(code(timer(Party::B), Party::B, Party::D, prepared), None);
    let again = commit(Outcome::Commit);
    assert_eq!(code(timer(Party::D), Party::D, Party::B, again), None);
    let wrong = commit(Outcome::Abort);
    let got = code(timer(Party::D), Party::D, Party::B, wrong);
    assert_eq!(got, Some(Check::Reply));
    let restart = Event::Restart(Role::A);
    let applied = applied_message("A", Outcome::Commit);
    assert_eq!(code(restart, Party::A, Party::D, applied), None);
    let cases = [
        (Role::A, Party::A, applied_message("A", Outcome::Abort)),
        (Role::B, Party::B, applied_message("B", Outcome::Commit)),
        // Чужое имя участника.
        (Role::A, Party::A, applied_message("B", Outcome::Commit)),
        (
            Role::B,
            Party::B,
            evidence_message("B", Verdict::Refused(Reason::Limit)),
        ),
    ];
    for (role, party, message) in cases {
        let got = code(Event::Restart(role), party, Party::D, message);
        assert_eq!(got, Some(Check::Reply), "{party:?}");
    }
}

#[test]
fn a_participant_with_another_fee_pair_of_the_input_is_set() {
    let row = "request tick=0 method=REQUEST key=Q1 X=X1 m=2500 map=5 auth=1 fee=13 fee_base=10\n";
    let input = input("M3", M3, "none", &[PAID, row]);
    let x1 = binding(&input, "X1");
    let other = Binding {
        fee: units(&input, 13),
        fee_base: units(&input, 10),
        ..x1.clone()
    };
    let d = [bind(&x1)];
    let same = world(&[prepare(&x1, "A")], &[prepare(&x1, "B")], &d);
    assert_eq!(same.code(&input), None);
    let epoch = Binding {
        epoch: number(3),
        ..x1.clone()
    };
    let amount = units(&input, 2_600);
    let more = Binding {
        intent: intent("A", "B", amount, units(&input, 14), "K1"),
        ..x1.clone()
    };
    let cases = [
        world(&[prepare(&epoch, "A")], &[prepare(&x1, "B")], &d),
        world(&[prepare(&x1, "A")], &[prepare(&more, "B")], &d),
        world(&[prepare(&other, "A")], &[prepare(&x1, "B")], &d),
        world(&[prepare(&x1, "A")], &[prepare(&other, "B")], &d),
        world(&[], &[refuse(&other, Reason::Limit)], &d),
    ];
    for journals in cases {
        assert_eq!(journals.code(&input), Some(Check::Set));
    }
}

#[test]
fn an_unknown_boundary_is_not_an_empty_journal() {
    let input = c1();
    let mut halted = quiet();
    halted.halt = Some(Halt::Ledger(Stop::Contradiction));
    for lost in 0..3 {
        let mut journals = world(&[], &[], &[]);
        journals.0[lost].lose_boundary();
        let observer = Observer::new(&input);
        let got = observer.check(&halted, journals.journals(), Given::default());
        assert_eq!(got, Err(medium::Error::Unknown), "{lost}");
    }
}

type Log = Vec<Content>;

/// Девять наборов: docs/d3/a10-ledger.md#impossible. В каждом примере нарушен один.
#[test]
fn each_of_the_nine_impossible_sets_is_set() {
    let input = c1();
    let x1 = binding(&input, "X1");
    let (a, b) = (prepare(&x1, "A"), prepare(&x1, "B"));
    let both = [a.clone()];
    let prepared = |who, at| evidence("X1", who, Verdict::Prepared, at);
    let refused = Verdict::Refused(Reason::Limit);
    let refused_b = || Basis::Refusal(label("B"));
    let paid = apply("X1", debit(25));
    let cases: Vec<(&str, Log, Log, Log)> = vec![
        (
            "1: applied without the same result",
            vec![a.clone(), paid.clone()],
            vec![b.clone()],
            vec![bind(&x1), prepared("A", 40), prepared("B", 40)],
        ),
        (
            "1: applied against the result",
            vec![a.clone(), paid.clone()],
            vec![b.clone()],
            expired(&x1),
        ),
        (
            "1: second apply with another outcome",
            vec![a.clone(), paid.clone(), apply("X1", back(25))],
            vec![b.clone()],
            committed(&x1),
        ),
        (
            "2: two different results",
            both.to_vec(),
            vec![b.clone()],
            [committed(&x1), vec![result("X1", Basis::Deadline, 51)]].concat(),
        ),
        (
            "3: record without a binding",
            vec![],
            vec![b.clone()],
            vec![],
        ),
        (
            "3: apply without a binding",
            vec![apply("X1", Posting::Nothing)],
            vec![],
            vec![],
        ),
        (
            "4: commit with one PREPARED",
            both.to_vec(),
            vec![b.clone()],
            vec![
                bind(&x1),
                prepared("A", 40),
                result("X1", Basis::Complete, 40),
            ],
        ),
        (
            "4: PREPARED after the deadline",
            both.to_vec(),
            vec![b.clone()],
            vec![
                bind(&x1),
                prepared("A", 40),
                prepared("B", 51),
                result("X1", Basis::Complete, 51),
            ],
        ),
        (
            "4: heights inside the records are not trusted",
            both.to_vec(),
            vec![b.clone()],
            [vec![raised(height(40), height(51))], committed(&x1)].concat(),
        ),
        (
            "5: a late PREPARED does not hide the full set",
            both.to_vec(),
            vec![b.clone()],
            vec![
                bind(&x1),
                prepared("A", 40),
                prepared("B", 40),
                prepared("A", 51),
                result("X1", Basis::Deadline, 51),
            ],
        ),
        (
            "5: deadline with a full set",
            both.to_vec(),
            vec![b.clone()],
            vec![
                bind(&x1),
                prepared("A", 40),
                prepared("B", 40),
                result("X1", Basis::Deadline, 51),
            ],
        ),
        (
            "5: deadline with a refusal",
            vec![],
            vec![refuse(&x1, Reason::Limit)],
            vec![
                bind(&x1),
                evidence("X1", "B", refused, 40),
                result("X1", Basis::Deadline, 51),
            ],
        ),
        (
            "5: deadline with a refusal of A",
            vec![refuse(&x1, Reason::Limit)],
            vec![],
            vec![
                bind(&x1),
                evidence("X1", "A", refused, 40),
                result("X1", Basis::Deadline, 51),
            ],
        ),
        (
            "5: deadline not passed",
            vec![],
            vec![],
            vec![bind(&x1), result("X1", Basis::Deadline, 50)],
        ),
        (
            "6: refusal not counted",
            vec![],
            vec![],
            vec![bind(&x1), result("X1", refused_b(), 40)],
        ),
        (
            "5: deadline with a late refusal",
            vec![],
            vec![refuse(&x1, Reason::Limit)],
            vec![
                bind(&x1),
                evidence("X1", "B", refused, 51),
                result("X1", Basis::Deadline, 51),
            ],
        ),
        (
            "6: a refusal after the deadline is not counted",
            vec![],
            vec![refuse(&x1, Reason::Limit)],
            vec![
                bind(&x1),
                evidence("X1", "B", refused, 51),
                result("X1", refused_b(), 51),
            ],
        ),
        (
            "a late refusal beside a timely one",
            vec![refuse(&x1, Reason::Limit)],
            vec![refuse(&x1, Reason::Limit)],
            vec![
                bind(&x1),
                evidence("X1", "A", refused, 40),
                evidence("X1", "B", refused, 51),
                result("X1", Basis::Refusal(label("A")), 51),
            ],
        ),
        (
            "a late PREPARED before any result",
            both.to_vec(),
            vec![],
            vec![bind(&x1), prepared("A", 51)],
        ),
        (
            "7: PREPARED without a record",
            vec![],
            vec![],
            vec![bind(&x1), prepared("B", 40)],
        ),
        (
            "7: refusal of a prepared participant",
            vec![],
            vec![b.clone()],
            vec![bind(&x1), evidence("X1", "B", refused, 40)],
        ),
        (
            "8: commit at the sender without prepare",
            vec![paid.clone()],
            vec![b.clone(), apply("X1", credit(25))],
            committed(&x1),
        ),
        (
            "8: return without prepare",
            vec![apply("X1", back(25))],
            vec![],
            expired(&x1),
        ),
        (
            "9: prepared and refused",
            vec![a.clone(), refuse(&x1, Reason::Replay)],
            vec![],
            vec![bind(&x1)],
        ),
    ];
    for (name, a, b, d) in cases {
        assert_eq!(world(&a, &b, &d).code(&input), Some(Check::Set), "{name}");
    }
    // 5: итог называет высоту 51, а D её не записал.
    let d = journal("D", &expired(&x1));
    let journals = World([journal("A", &[]), journal("B", &[]), d]);
    assert_eq!(journals.code(&input), Some(Check::Set));
    // 4: PREPARED нужны от обеих сторон, что бы ни стояло в `members`.
    let alone = Binding {
        members: List::new(vec![label("A")]).unwrap(),
        ..x1.clone()
    };
    let d = [
        bind(&alone),
        prepared("A", 40),
        result("X1", Basis::Complete, 40),
    ];
    let journals = world(&[prepare(&alone, "A")], &[], &d);
    assert_eq!(journals.code(&input), Some(Check::Set));
}

#[test]
fn of_two_violations_the_upper_code_is_named() {
    let input = c1();
    let x1 = binding(&input, "X1");
    let (a, b) = (prepare(&x1, "A"), prepare(&x1, "B"));

    // SET и SUM: A вернула 24 без итога у D.
    let short = [a.clone(), apply("X1", back(24))];
    let both = world(&short, std::slice::from_ref(&b), &[bind(&x1)]);
    assert_eq!(
        (both.sum(&input), both.code(&input)),
        (106, Some(Check::Set))
    );
    let sum_only = world(&short, std::slice::from_ref(&b), &expired(&x1));
    assert_eq!(sum_only.code(&input), Some(Check::Sum));

    // ONCE и SUM: два списания у A, B зачислил 24.
    let paid = apply("X1", debit(25));
    let got = [b.clone(), apply("X1", credit(24))];
    let twice = [a.clone(), paid.clone(), paid.clone()];
    let both = world(&twice, &got, &committed(&x1));
    assert_eq!(
        (both.sum(&input), both.code(&input)),
        (106, Some(Check::Once))
    );
    let sum_only = world(&[a, paid], &got, &committed(&x1));
    assert_eq!(sum_only.code(&input), Some(Check::Sum));

    // SUM и REF: тот же недовозврат на замкнутом срезе.
    let (input, short) = refused_abort(24);
    assert_eq!(short.code(&input), Some(Check::Sum));
    let right_sum = Given {
        sum: Some(107),
        ..Given::default()
    };
    assert_eq!(short.check(&input, &quiet(), right_sum), Some(Check::Ref));
}

/// X привязана по паре строки `request` с той же суммой: запрос операции потерян.
#[test]
fn a_binding_with_the_fee_pair_of_a_request_row_passes_ref() {
    let row = "request tick=0 method=REQUEST key=Q1 X=X1 m=2500 map=5 auth=1 fee=13 fee_base=10\n";
    let lost = "decision key=REQUEST:K:D:X1:1 lost=1 delay=1 copy=-\n";
    let input = input("M3", M3, "none", &[PAID, row, lost]);
    let (leader, _) = watched(&input, Mode::Replay, Role::A);
    let observer = Observer::new(&input);
    // 10 000 − 2 500 − 13.
    let slice = observer.slice(leader.journals()).unwrap();
    assert_eq!(slice, Slice::Full([7_487, 3_200]));
}

#[test]
fn a_fee_pair_of_a_row_with_another_amount_is_ref() {
    let row = "request tick=0 method=REQUEST key=Q1 X=X1 m=2600 map=5 auth=1 fee=13 fee_base=10\n";
    let input = input("M3", M3, "none", &[PAID, row]);
    let x1 = Binding {
        fee: units(&input, 13),
        fee_base: units(&input, 10),
        ..binding(&input, "X1")
    };
    let paid = Posting::Debit {
        released: units(&input, 2_513),
        accrued: units(&input, 8),
        burned: units(&input, 5),
    };
    let got = Posting::Credit(units(&input, 2_500));
    let journals = world(
        &[prepare(&x1, "A"), apply("X1", paid)],
        &[prepare(&x1, "B"), apply("X1", got)],
        &committed(&x1),
    );
    assert_eq!(journals.code(&input), Some(Check::Ref));
}

/// Операции ORV-02 без остановок и потери кворума: docs/d4/a19-verification.md#orv02.
#[test]
fn three_hundred_runs_without_faults_are_clean_after_every_step() {
    three_hundred_runs(false, false);
}

/// Те же прогоны с остановками и потерей кворума своего seed.
#[test]
fn three_hundred_runs_with_faults_are_clean_after_every_step() {
    three_hundred_runs(true, false);
}

/// orvion-kls.21, AC-9.
#[test]
fn three_hundred_runs_with_process_stops_are_clean_after_every_step() {
    three_hundred_runs(true, true);
}

fn three_hundred_runs(faults: bool, process: bool) {
    let (mut commits, mut refusals) = (0, 0);
    for seed in 1..=300 {
        let mut input = c1();
        input.seed = Some(seed);
        input.heights = Heights::Y1;
        let run = draw_run(&mut SplitMix64::new(seed));
        input.ops = run.ops.to_vec();
        if faults {
            let stops = run.stops.into_iter().map(Fault::Stop);
            input.faults = stops.chain(run.quorum.map(Fault::Quorum)).collect();
        }
        if process {
            let closed = |from: Party, to: Party| Fault::Channel {
                from,
                to,
                since: Tick(number(seed % 60)),
                until: Tick(number(seed % 60 + 25)),
            };
            input.faults.extend([
                closed(Party::B, Party::D),
                closed(Party::D, Party::A),
                Fault::Process(seed % 12 + 1),
                Fault::Process(seed % 50 + 13),
            ]);
        }
        let (leader, seen) = watched(&input, Mode::Draw, Role::A);
        assert!(seen.len() as u64 > seed % 12 + 1);
        assert_eq!(leader.open().unwrap(), []);
        let journals = leader.journals();
        commits += bases(journals)
            .iter()
            .filter(|b| **b == Basis::Complete)
            .count();
        let records = [journals.a, journals.b].map(|j| j.accepted().unwrap());
        refusals += records
            .concat()
            .iter()
            .filter(|r| matches!(r.content, Content::Refuse { .. }))
            .count();
    }
    // Прогоны не пустые: есть и переводы, и отказы участников.
    assert!(commits > 0 && refusals > 0, "{commits} {refusals}");
}

/// Каждая запись D ниже найдена по ключу запроса, но верна не каждая: #intake.
#[test]
fn an_answer_needs_a_record_that_follows_from_the_prefix() {
    let x1 = binding(&c1(), "X1");
    let asked = submit("Q1", x1.intent.clone(), Some("U1"), 5);
    let own = || asked.key().clone();
    let status = Request::status(
        label("N"),
        label("W"),
        label("Q1"),
        x("X1"),
        Expiry::new(height(50)).unwrap(),
        Some(label("U1")),
        number(5),
    );
    let read = |position, at, status_now| Content::Read {
        key: status.key().clone(),
        op_id: x("X1"),
        expiry: Expiry::new(height(50)).unwrap(),
        position: number(position),
        height: height(at),
        status: status_now,
    };
    let told = |position, at, answer| Reply {
        answer,
        read: Some((number(position), height(at))),
    };
    let link = Content::Link {
        key: own(),
        op_id: x("X1"),
        intent: x1.intent.clone(),
    };
    let deny = |denial| Content::Deny {
        key: own(),
        op_id: x("X1"),
        intent: x1.intent.clone(),
        height: height(51),
        fee: m1(0),
        denial,
    };
    let late = || raised(height(40), height(51));
    let bound = Content::Bind {
        key: own(),
        binding: x1.clone(),
    };
    let accepted = plain(Answer::Accepted);
    let expired = plain(Answer::Expired);
    let commit = Answer::Final(Outcome::Commit);
    let done = |last| [committed(&x1), vec![last]].concat();
    let final_commit = Status::Final(Outcome::Commit);
    let other = intent("A", "B", m1(30), m1(0), "K1");
    let larger = submit("Q1", other.clone(), Some("U1"), 5);
    let no_permit = submit("Q1", x1.intent.clone(), None, 5);
    let false_permit = submit("Q1", x1.intent.clone(), Some("U2"), 5);
    let old_map = submit("Q1", x1.intent.clone(), Some("U1"), 4);
    let closed_status = Request::status(
        label("N"),
        label("W"),
        label("Q1"),
        x("X1"),
        Expiry::new(height(50)).unwrap(),
        None,
        number(5),
    );
    let foreign = Content::Deny {
        key: own(),
        op_id: x("X2"),
        intent: x1.intent.clone(),
        height: height(51),
        fee: m1(0),
        denial: Denial::Expired,
    };
    let repeated = world(&[], &[], std::slice::from_ref(&bound));
    let cases = [
        (
            "link",
            &asked,
            vec![bind(&x1), link.clone()],
            accepted,
            true,
        ),
        (
            "link without a binding",
            &asked,
            vec![link.clone()],
            accepted,
            false,
        ),
        ("bind", &asked, vec![bound.clone()], accepted, true),
        (
            "second binding",
            &asked,
            vec![bind(&x1), bound.clone()],
            accepted,
            false,
        ),
        (
            "late binding",
            &asked,
            vec![late(), bound.clone()],
            accepted,
            false,
        ),
        (
            "expired",
            &asked,
            vec![late(), deny(Denial::Expired)],
            expired,
            true,
        ),
        (
            "expired too early",
            &asked,
            vec![deny(Denial::Expired)],
            expired,
            false,
        ),
        (
            "expired but bound",
            &asked,
            vec![bind(&x1), late(), deny(Denial::Expired)],
            expired,
            false,
        ),
        (
            "fee within the limit",
            &asked,
            vec![deny(Denial::FeeLimit)],
            plain(Answer::FeeLimit),
            false,
        ),
        (
            "commit is read",
            &status,
            done(read(4, 40, final_commit)),
            told(4, 40, commit),
            true,
        ),
        (
            "commit without a result",
            &status,
            vec![bind(&x1), read(1, 40, final_commit)],
            told(1, 40, commit),
            false,
        ),
        (
            "unbound after a result",
            &status,
            done(read(4, 40, Status::NotBound)),
            told(4, 40, Answer::NotBound),
            false,
        ),
        (
            "another position",
            &status,
            vec![bind(&x1), read(0, 40, Status::Pending)],
            told(0, 40, Answer::Pending),
            false,
        ),
        (
            "another height",
            &status,
            vec![bind(&x1), read(1, 41, Status::Pending)],
            told(1, 41, Answer::Pending),
            false,
        ),
        // Намерение не то, что у привязки: отказ формы, #ids.
        (
            "link of another intent",
            &larger,
            vec![
                bind(&x1),
                Content::Link {
                    key: own(),
                    op_id: x("X1"),
                    intent: other,
                },
            ],
            accepted,
            false,
        ),
        (
            "refusal of another X",
            &asked,
            vec![late(), foreign],
            expired,
            false,
        ),
        // Строка 5 раньше строки 6, строка 4 раньше обеих.
        (
            "link without a permit",
            &no_permit,
            vec![bind(&x1), link.clone()],
            accepted,
            true,
        ),
        (
            "binding without a permit",
            &no_permit,
            vec![bound.clone()],
            accepted,
            false,
        ),
        (
            "binding by a false permit",
            &false_permit,
            vec![bound.clone()],
            accepted,
            false,
        ),
        (
            "binding by an old map",
            &old_map,
            vec![bound.clone()],
            accepted,
            false,
        ),
        (
            "link by an old map",
            &old_map,
            vec![bind(&x1), link],
            accepted,
            false,
        ),
        (
            "read without a permit",
            &closed_status,
            vec![bind(&x1), read(1, 40, Status::Pending)],
            told(1, 40, Answer::Pending),
            false,
        ),
    ];
    let sides = ["A", "B"].map(|who| prepare(&x1, who));
    for (name, request, d, reply, right) in cases {
        // Подготовка нужна только там, где D учёл её.
        let counted = d.iter().any(|c| matches!(c, Content::Evidence { .. }));
        let [a, b] = if counted {
            [&sides[..1], &sides[1..]]
        } else {
            [&[][..], &[][..]]
        };
        let code = answered(&world(a, b, &d), request, reply, true);
        assert_eq!(code, (!right).then_some(Check::Reply), "{name}");
    }
    // Повтор, строка 2, отвечает раньше строк 4 и 6.
    for request in [&no_permit, &old_map] {
        assert_eq!(answered(&repeated, request, accepted, false), None);
    }
    // Строка 1 раньше всех: чужое право обращения записи не даёт.
    let foreign = Request::submit(
        label("N"),
        label("V"),
        label("Q1"),
        x("X1"),
        x1.intent.clone(),
        Some(label("U1")),
        number(5),
    )
    .unwrap();
    let bound = Content::Bind {
        key: foreign.key().clone(),
        binding: x1,
    };
    let code = answered(&world(&[], &[], &[bound]), &foreign, accepted, true);
    assert_eq!(code, Some(Check::Reply));
}

/// Строка 1 смотрит сеть и право обращения, STALE_MAP называет действующую карту.
#[test]
fn a_foreign_request_is_refused_and_a_stale_map_is_proved() {
    let x1 = binding(&c1(), "X1");
    let empty = world(&[], &[], &[]);
    for (chain, authority) in [("M", "W"), ("N", "V")] {
        let fields = IntentFields {
            chain_id: label(chain),
            ..x1.intent.fields().clone()
        };
        let request = Request::submit(
            label(chain),
            label(authority),
            label("Q1"),
            x("X1"),
            Intent::new(fields).unwrap(),
            Some(label("U1")),
            number(5),
        )
        .unwrap();
        let code = answered(&empty, &request, plain(Answer::FormRefusal), false);
        assert_eq!(code, None, "{chain} {authority}");
    }
    let old = submit("Q1", x1.intent, Some("U1"), 4);
    for (map, code) in [(5, None), (4, Some(Check::Reply))] {
        let message = Message::Reply {
            op_id: x("X1"),
            reply: plain(Answer::StaleMap),
            map: number(map),
            source: Source::Sender,
        };
        let shot = step(requested(&old), vec![sent(Party::D, Party::K, message)]);
        assert_eq!(empty.check(&c1(), &shot, Given::default()), code, "{map}");
    }
}

/// Записи по X2 и X3 не дают ответов по X1.
#[test]
fn an_answer_needs_a_record_of_its_own_operation() {
    let op = |n| {
        format!(
            "op X=X{n} from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K{n} tick=0\n"
        )
    };
    let start = "start A=100 B=7 h=40 nocredit=B\n";
    let input = input("M1", start, "none", &[&op(1), &op(2), &op(3)]);
    let [x1, x2, x3] = ["X1", "X2", "X3"].map(|name| binding(&input, name));
    let reason = Reason::Recipient;
    let journals = world(
        &[prepare(&x2, "A"), apply("X2", debit(5)), prepare(&x1, "A")],
        &[prepare(&x2, "B"), refuse(&x3, reason)],
        &[vec![bind(&x1), bind(&x3)], committed(&x2)].concat(),
    );
    let evidence = |name, who, verdict| {
        ToD(ToDecider::Evidence {
            op_id: x(name),
            participant: label(who),
            verdict,
        })
    };
    let applied = |name| {
        ToD(ToDecider::Applied {
            op_id: x(name),
            participant: label("A"),
            outcome: Outcome::Commit,
        })
    };
    let commit = |name| {
        ToP(ToParticipant::Decision {
            op_id: x(name),
            outcome: Outcome::Commit,
        })
    };
    let refused = Verdict::Refused;
    let (a, b, d) = (Party::A, Party::B, Party::D);
    let cases = [
        (b, d, evidence("X2", "B", Verdict::Prepared), true),
        (b, d, evidence("X1", "B", Verdict::Prepared), false),
        // Запись есть у обеих сторон, но B говорит от имени A.
        (b, d, evidence("X2", "A", Verdict::Prepared), false),
        (b, d, evidence("X3", "B", refused(reason)), true),
        (b, d, evidence("X1", "B", refused(reason)), false),
        (b, d, evidence("X3", "B", refused(Reason::Limit)), false),
        (a, d, applied("X2"), true),
        (a, d, applied("X1"), false),
        (d, a, commit("X2"), true),
        (d, a, commit("X1"), false),
    ];
    for (from, to, message, right) in cases {
        let name = format!("{message:?}");
        let shot = step(Event::Check(x("X1")), vec![sent(from, to, message)]);
        let code = journals.check(&input, &shot, Given::default());
        assert_eq!(code, (!right).then_some(Check::Reply), "{name}");
    }
    // Ответ по X2 на запрос по X1.
    let request = submit("RX2", x2.intent.clone(), Some("U1"), 5);
    let message = Message::Reply {
        op_id: x("X2"),
        reply: plain(Answer::Accepted),
        map: number(5),
        source: Source::Sender,
    };
    let shot = step(requested(&request), vec![sent(d, Party::K, message)]);
    let code = journals.check(&input, &shot, Given::default());
    assert_eq!(code, Some(Check::Reply));
}

#[test]
fn a_false_refusal_of_the_recipient_is_refusal() {
    let input = c1();
    let x1 = binding(&input, "X1");
    let journals = world(&[], &[refuse(&x1, Reason::Limit)], &[bind(&x1)]);
    assert_eq!(journals.code(&input), Some(Check::Refusal));
}

/// Связанное меньше нуля, а в предел MAX входят связанное и начисленное.
#[test]
fn range_counts_the_reserve_and_the_accrued_fee() {
    let of = c1();
    let x1 = binding(&of, "X1");
    let over = [prepare(&x1, "A"), apply("X1", debit(26))];
    let journals = world(&over, &[prepare(&x1, "B")], &committed(&x1));
    assert_eq!(journals.code(&of), Some(Check::Range));

    let back_op = |m| {
        format!(
            "op X=X2 from=B to=A m={m} fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=0\n"
        )
    };
    // MAX − 10 у A: 25 связано, 20 ожидается.
    let start = format!("start A={} B=70 h=40 nocredit=-\n", MAX - 10);
    let of = input("M1", &start, "none", &[X1, &back_op(20)]);
    let (x1, x2) = (binding(&of, "X1"), binding(&of, "X2"));
    let a = [prepare(&x1, "A"), prepare(&x2, "A")];
    let journals = world(&a, &[], &[bind(&x1), bind(&x2)]);
    assert_eq!(journals.code(&of), Some(Check::Range));

    // MAX у A: списано 2 514, начислено 9, ожидается 2 510.
    let start = format!("start A={MAX} B=7000 h=40 nocredit=-\n");
    let of = input("M3", &start, "none", &[PAID, &back_op(2_510)]);
    let (x1, x2) = (binding(&of, "X1"), binding(&of, "X2"));
    let paid = Posting::Debit {
        released: units(&of, 2_514),
        accrued: units(&of, 9),
        burned: units(&of, 5),
    };
    let a = [prepare(&x1, "A"), apply("X1", paid), prepare(&x2, "A")];
    let d = [committed(&x1), vec![bind(&x2)]].concat();
    let journals = world(&a, &[prepare(&x1, "B")], &d);
    assert_eq!(journals.code(&of), Some(Check::Range));
}

/// Верный прогон со всеми ответами приёма: один `replay_key` у двух прав, связь запроса,
/// повтор ключа, EXPIRED, FEE_LIMIT и статус без разрешения.
#[test]
fn a_clean_run_with_request_rows_has_no_violation() {
    let op = |n, from, to, rest| {
        format!("op X=X{n} from={from} to={to} m=250 fee=14 fee_base=11 {rest} tick={n}\n")
    };
    let row = |tick, key, rest| {
        format!("request tick={tick} method=REQUEST key={key} X=X1 m={rest} fee=14 fee_base=11\n")
    };
    let status = |tick, key, auth| {
        format!(
            "request tick={tick} method=STATUS key={key} X=X1 m=- map=5 auth={auth} fee=- fee_base=-\n"
        )
    };
    let body = [
        op(1, "A", "B", "fee_limit=20 T=50 replay_key=K1"),
        op(2, "B", "A", "fee_limit=20 T=50 replay_key=K1"),
        op(3, "A", "B", "fee_limit=20 T=39 replay_key=K3"),
        op(4, "A", "B", "fee_limit=13 T=50 replay_key=K4"),
        row(30, "Q1", "250 map=5 auth=1"),
        row(35, "Q1", "250 map=5 auth=1"),
        row(36, "Q1", "251 map=5 auth=1"),
        row(37, "Q2", "251 map=5 auth=1"),
        row(38, "Q2", "250 map=4 auth=1"),
        status(0, "S1", 1),
        status(3, "S2", 1),
        status(40, "S3", 0),
        status(41, "S3", 1),
    ];
    let input = input("M3", M3, "Y1", &[&body.concat()]);
    let (leader, _) = watched(&input, Mode::Replay, Role::A);
    let mut answers = Vec::new();
    let mut again = Leader::new(&input, Mode::Replay).unwrap();
    again
        .run(|step, _| {
            let replies = step.sent.iter().filter(|s| s.key.from == Party::D);
            let replies = replies.filter(|s| s.key.to == Party::K);
            answers.extend(replies.map(|s| s.key.kind.as_str().to_owned()));
            ControlFlow::Continue(())
        })
        .unwrap();
    for name in [
        "ACCEPTED",
        "EXPIRED",
        "FEE_LIMIT",
        "IDEMPOTENCY_CONFLICT",
        "FORM",
        "STALE_MAP",
        "UNBOUND",
        "PENDING",
        "AUTH",
        "COMMIT",
    ] {
        assert!(answers.iter().any(|a| a == name), "{name}: {answers:?}");
    }
    assert_eq!(bases(leader.journals()), [Basis::Complete, Basis::Complete]);
}

/// Итоги, корни A и B и число записей применения.
fn compared(input: &Input, leader: &Leader) -> (Vec<Basis>, [reference::Root; 2], [usize; 2]) {
    let observer = Observer::new(input);
    let journals = leader.journals();
    let view = observer.view(journals).unwrap();
    let spent: reference::Spent = view.sides.iter().flat_map(|s| s.spent.clone()).collect();
    let root = |n: usize, who| {
        let balances = view.sides[n].balances(input.profile).unwrap();
        reference::root(&label(who), &balances, &spent)
    };
    let applied = [journals.a, journals.b].map(|journal| {
        let records = journal.accepted().unwrap().iter();
        records
            .filter(|r| matches!(r.content, Content::Apply { .. }))
            .count()
    });
    (bases(journals), [root(0, "A"), root(1, "B")], applied)
}

/// orvion-kls.21, AC-6: остановка процесса на каждом шаге трёх ветвей T02 в обеих очередностях.
#[test]
fn a_process_stop_on_any_step_of_t02_keeps_the_result() {
    let closed = "fault channel=B:D from=0 to=60\n";
    let refusing = "start A=100 B=7 h=40 nocredit=B\n";
    let orders = ["A", "B"].into_iter().flat_map(|later| {
        [
            (C1, "none", "COMMIT", "", later),
            (refusing, "none", "ABORT", "", later),
            (C1, "40:51", "ABORT", closed, later),
        ]
    });
    for (start, heights, kind, fault, later) in orders {
        let second = format!("decision key={kind}:D:{later}:X1:1 lost=0 delay=2 copy=-\n");
        let body = [X1, &second, fault, "control silent=K\n"];
        let mut whole = input("M1", start, heights, &body);
        let (leader, seen) = watched(&whole, Mode::Replay, Role::A);
        let expected = compared(&whole, &leader);
        assert_eq!(expected.2, [1, 1]);
        for number in 1..=seen.len() as u64 {
            whole.faults.push(Fault::Process(number));
            let (leader, longer) = watched(&whole, Mode::Replay, Role::A);
            // Не меньше трёх «Перезапусков» сверх целого прогона.
            assert!(longer.len() >= seen.len() + 3, "{number}");
            assert_eq!(compared(&whole, &leader), expected, "{number}");
            whole.faults.pop();
        }
    }
}
