use std::collections::BTreeSet;

use ledger::record::{Basis, Posting, Record};
use types::Outcome;

use super::*;
use crate::random::{SplitMix64, draw_fate, draw_run};

const X1: &str =
    "op X=X1 from=A to=B m=25 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n";
/// Вторым итог применяет B: docs/d4/a19-verification.md#trace.
const B_LATER: &str = "decision key=COMMIT:D:B:X1:1 lost=0 delay=2 copy=-\n";
const SILENT: &str = "control silent=K\n";
const DOC: &str = include_str!("../../../../docs/d4/a19-verification.md");

struct Case {
    head: &'static str,
    start: &'static str,
    height: &'static str,
    /// Строки от `op` до `control`.
    body: String,
    limit: &'static str,
}

/// T02 без своих строк: M1, A = 100, B = 7, высота 40.
fn case(body: &[&str]) -> Case {
    Case {
        head: "profile=M1 queue=Y1 seed=-",
        start: "A=100 B=7 h=40 nocredit=-",
        height: "none",
        body: body.concat(),
        limit: "steps=5000 ticks=5000",
    }
}

impl Case {
    fn input(&self) -> Input {
        let Self {
            head,
            start,
            height,
            body,
            limit,
        } = self;
        let text = format!(
            "trace_v=1 scenario=T {head}\nstart {start}\nheight {height}\n{body}expect closed=ALL\nlimit {limit}\n"
        );
        Input::read(&text).unwrap()
    }

    fn leader(&self) -> Leader {
        Leader::new(&self.input(), Mode::Replay).unwrap()
    }

    /// Прогон до конца с проверкой очереди после каждого шага.
    fn run(&self) -> (Leader, Vec<Step>, End) {
        let mut leader = self.leader();
        let mut steps = Vec::new();
        let end = loop {
            if let Some(end) = leader.end().unwrap() {
                break end;
            }
            steps.push(advance(&mut leader));
        };
        (leader, steps, end)
    }
}

/// Один законченный шаг. В очереди не больше одного повтора на роль и X, а в Y1 — одна высота.
fn advance(leader: &mut Leader) -> Step {
    let (step, next) = leader.perform().unwrap();
    let mut timers = BTreeSet::new();
    let mut heights = 0;
    for (_, queued) in next.queue.events() {
        match &queued.event {
            Event::Timer(party, x) => assert!(timers.insert((*party, x.clone())), "{step:?}"),
            Event::Height(_) => heights += 1,
            _ => {}
        }
    }
    if leader.y1 {
        assert_eq!(heights, 1);
    }
    leader.medium.leader.replace(next).unwrap();
    step
}

fn number(value: u64) -> Number {
    Number::new(value).unwrap()
}

fn x(name: &str) -> OpId {
    OpId(Label::new(name).unwrap())
}

fn tick(step: &Step) -> u64 {
    step.tick.0.get()
}

fn journal(journal: &Journal) -> &[Record] {
    journal.accepted().unwrap()
}

fn positions(leader: &Leader) -> [usize; 3] {
    let journals = leader.journals();
    [journals.a, journals.b, journals.d].map(|j| journal(j).len())
}

fn free(leader: &Leader) -> [u64; 2] {
    [Role::A, Role::B].map(|role| leader.participant(role).balances.free.units())
}

/// Такт и вид каждой записи.
fn records(steps: &[Step]) -> Vec<(u64, RecordKind)> {
    let record = |step: &Step| step.record.map(|kind| (tick(step), kind));
    steps.iter().filter_map(record).collect()
}

fn name(key: &crate::model::MessageKey) -> String {
    let (kind, x) = (key.kind.as_str(), key.x.0.as_str());
    let (from, to) = (key.from.code(), key.to.code());
    format!("{kind}:{from}:{to}:{x}:{}", key.number)
}

/// Отправки шага в форме трассы.
fn sent(step: &Step) -> Vec<String> {
    let at = |sent: &Sent| match sent.first {
        Some(tick) => format!("{}@{}", name(&sent.key), tick.0.get()),
        None => format!("{}@lost", name(&sent.key)),
    };
    step.sent.iter().map(at).collect()
}

fn all_sent(steps: &[Step]) -> Vec<String> {
    steps.iter().flat_map(sent).collect()
}

/// Шаг, в котором событие с этим именем вышло у этой роли.
fn at<'a>(steps: &'a [Step], party: Party, event: &str) -> &'a Step {
    let found = |step: &&Step| step.event.target() == party && step.event.name() == event;
    steps.iter().find(found).expect(event)
}

fn state(leader: &Leader, name: &str) -> State {
    leader.medium.leader.read().unwrap().senders[&x(name)]
        .state()
        .clone()
}

/// Кладёт событие в очередь мимо входа.
fn put(leader: &mut Leader, event: Event) {
    let mut boundary = leader.medium.leader.read().unwrap().clone();
    let now = boundary.queue.now();
    boundary
        .queue
        .push(now, Queued { cause: None, event })
        .unwrap();
    leader.medium.leader.replace(boundary).unwrap();
}

fn message(from: Party, to: Party, message: Message) -> Event {
    let key = crate::model::MessageKey {
        kind: Label::new(message.kind()).unwrap(),
        from,
        to,
        x: message.x().clone(),
        number: 1,
    };
    Event::Message(key, message)
}

#[test]
fn t02_commit_writes_on_the_ticks_of_z03() {
    let (leader, steps, end) = case(&[X1, B_LATER, SILENT]).run();
    use RecordKind::*;
    let expected = [
        (1, Bind),
        (2, Prepare),
        (2, Prepare),
        (3, Evidence),
        (3, Evidence),
        (3, Result),
        (4, Apply),
        (5, Apply),
    ];
    assert_eq!(records(&steps), expected);
    assert_eq!((steps.len(), end), (17, End::Rest));
    assert_eq!(positions(&leader), [2, 2, 4]);
    assert_eq!(free(&leader), [75, 32]);
    assert_eq!(leader.open().unwrap(), []);
    let journals = leader.journals();
    let debits = |record: &&Record| {
        let Content::Apply { posting, .. } = &record.content else {
            return false;
        };
        matches!(posting, Posting::Debit { .. })
    };
    let both = journal(journals.a).iter().chain(journal(journals.b));
    assert_eq!(both.filter(debits).count(), 1);
}

#[test]
fn after_a_applies_the_journals_are_two_one_four() {
    let mut leader = case(&[X1, B_LATER, SILENT]).leader();
    let mut seen = Vec::new();
    let end = leader.run(|step, journals| {
        if step.record == Some(RecordKind::Apply) {
            seen.push([journals.a, journals.b, journals.d].map(|j| journal(j).len()));
        }
        ControlFlow::Continue(())
    });
    assert_eq!(end, Ok(End::Rest));
    assert_eq!(seen, [[2, 1, 4], [2, 2, 4]]);
}

#[test]
fn t02_refusal_aborts_in_seventeen_steps() {
    let later = "decision key=ABORT:D:B:X1:1 lost=0 delay=2 copy=-\n";
    let mut case = case(&[X1, later, SILENT]);
    case.start = "A=100 B=7 h=40 nocredit=B";
    let (leader, steps, end) = case.run();
    assert_eq!((steps.len(), end), (17, End::Rest));
    assert_eq!(positions(&leader), [2, 2, 4]);
    assert_eq!(free(&leader), [100, 7]);
    let last = &journal(leader.journals().d)[3].content;
    let basis = Basis::Refusal(Label::new("B").unwrap());
    assert!(matches!(last, Content::Result { basis: b, .. } if *b == basis));
}

#[test]
fn the_first_refusal_aborts_without_the_second_evidence() {
    let late = "decision key=PREPARED:A:D:X1:1 lost=0 delay=9 copy=-\n";
    let mut case = case(&[X1, late, SILENT]);
    case.start = "A=100 B=7 h=40 nocredit=B";
    let (leader, steps, _) = case.run();
    use RecordKind::*;
    let d = [Bind, Evidence, Result];
    let kinds = journal(leader.journals().d)
        .iter()
        .map(|r| r.content.kind());
    assert!(kinds.eq(d));
    // Учёт и итог — два шага одного такта.
    let (evidence, result) = (3, 4);
    assert_eq!(
        records(&steps)[evidence..=result],
        [(3, Evidence), (3, Result)]
    );
    assert_eq!(free(&leader), [100, 7]);
}

#[test]
fn a_passed_deadline_is_checked_in_binding_order() {
    let body = [
        "op X=X2 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=0\n",
        "op X=X1 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=1\n",
        "decision key=PREPARED:A:D:X1:1 lost=0 delay=15 copy=-\n",
        "decision key=PREPARED:A:D:X2:1 lost=0 delay=15 copy=-\n",
        SILENT,
    ];
    let mut case = case(&body);
    case.height = "10:50,11:51";
    let (leader, steps, _) = case.run();
    // На высоте T срок ещё не прошёл: проверок нет.
    let mut early = steps.iter().filter(|step| tick(step) == 10);
    assert!(early.all(|step| step.event.name() != "CHECK"));
    let place = steps.iter().position(|step| tick(step) == 11).unwrap();
    let seen: Vec<_> = steps[place..place + 3]
        .iter()
        .map(|step| (step.event.name(), step.event.x().cloned(), step.record))
        .collect();
    let result = Some(RecordKind::Result);
    let expected = [
        ("HEIGHT", None, Some(RecordKind::Height)),
        ("CHECK", Some(x("X2")), result),
        ("CHECK", Some(x("X1")), result),
    ];
    assert_eq!(seen, expected);
    assert!(
        leader
            .decider()
            .results
            .values()
            .all(|(basis, _)| *basis == Basis::Deadline)
    );
}

#[test]
fn a_lost_message_is_repeated_after_twenty_five_ticks() {
    let lost = "decision key=PREPARED:A:D:X1:1 lost=1 delay=1 copy=-\n";
    let (leader, steps, end) = case(&[X1, lost, SILENT]).run();
    let timers: Vec<_> = steps
        .iter()
        .filter(|step| step.event.name() == "TIMER" && step.event.target() == Party::D)
        .map(|step| (tick(step), sent(step)))
        .collect();
    // Привязка на такте 1. Свидетельство B на такте 3 срок повтора не сдвинуло.
    let again = vec!["PREPARE:D:A:X1:2@27".to_owned()];
    assert_eq!(timers, [(26, again), (51, vec![])]);
    assert_eq!(end, End::Rest);
    assert_eq!(free(&leader), [75, 32]);
}

#[test]
fn the_retry_of_a_closed_operation_does_nothing() {
    let (_, steps, _) = case(&[X1, B_LATER, SILENT]).run();
    let timers: Vec<_> = steps[13..]
        .iter()
        .map(|step| (tick(step), step.event.target(), step.event.name()))
        .collect();
    let timer = |tick, party| (tick, party, "TIMER");
    use Party::*;
    assert_eq!(
        timers,
        [timer(25, K), timer(26, D), timer(27, A), timer(27, B)]
    );
    assert!(
        steps[13..]
            .iter()
            .all(|s| s.record.is_none() && s.sent.is_empty())
    );
}

#[test]
fn y1_heights_come_every_ten_ticks() {
    let mut case = case(&[X1]);
    case.height = "Y1";
    let (leader, steps, end) = case.run();
    let heights: Vec<_> = records(&steps)
        .into_iter()
        .filter(|(_, kind)| *kind == RecordKind::Height)
        .map(|(tick, _)| tick)
        .collect();
    assert_eq!(heights[..3], [10, 20, 30]);
    let recorded = 40 + heights.len() as u64;
    assert_eq!(leader.decider().height, Height(number(recorded)));
    // K спросила о статусе на такте 25, её последний повтор пуст.
    assert_eq!(end, End::Rest);
    assert_eq!(tick(steps.last().unwrap()), 50);
}

/// Такт и число каждого события высоты.
fn heights(steps: &[Step]) -> Vec<(u64, u64)> {
    steps
        .iter()
        .filter_map(|step| match step.event {
            Event::Height(height) => Some((tick(step), height.0.get())),
            _ => None,
        })
        .collect()
}

#[test]
fn an_unrecorded_height_comes_again() {
    let mut explicit = case(&[X1]);
    explicit.height = "10:51";
    let mut leader = explicit.leader();
    leader.d.halted = true;
    let steps: Vec<_> = (0..6).map(|_| advance(&mut leader)).collect();
    assert_eq!(heights(&steps), [(10, 51), (11, 51), (12, 51), (13, 51)]);

    explicit.height = "Y1";
    let mut leader = explicit.leader();
    leader.d.halted = true;
    let steps: Vec<_> = (0..7).map(|_| advance(&mut leader)).collect();
    assert_eq!(heights(&steps), [(10, 41), (20, 41), (30, 41)]);
}

#[test]
fn a_height_below_the_recorded_one_does_not_come_again() {
    let mut case = case(&[X1]);
    case.height = "10:45,20:42,21:45";
    let (_, steps, _) = case.run();
    assert_eq!(heights(&steps), [(10, 45), (20, 42), (21, 45)]);
    let kinds = records(&steps);
    let recorded = kinds.iter().filter(|(_, k)| *k == RecordKind::Height);
    assert_eq!(recorded.count(), 1);
}

#[test]
fn the_step_is_finished_only_after_the_observer() {
    let mut leader = case(&[X1, SILENT]).leader();
    advance(&mut leader);
    let (step, next) = leader.perform().unwrap();
    assert_eq!((step.number, step.record), (2, Some(RecordKind::Bind)));
    assert_eq!(step.sent.len(), 3);
    assert_eq!(positions(&leader), [0, 0, 1]);
    assert_eq!(leader.medium.leader.read().unwrap().step, 1);
    leader.medium.leader.replace(next).unwrap();
    assert_eq!(leader.medium.leader.read().unwrap().step, 2);
}

#[test]
fn the_observer_stops_the_run() {
    let mut leader = case(&[X1, SILENT]).leader();
    let mut seen = 0;
    let end = leader.run(|step, _| {
        seen = step.number;
        if step.number == 4 {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });
    assert_eq!((end, seen), (Ok(End::Observer), 4));
    assert_eq!(leader.medium.leader.read().unwrap().step, 3);
}

#[test]
fn without_a_record_nothing_is_sent() {
    let mut leader = case(&[X1, SILENT]).leader();
    leader.medium.d.lose_boundary();
    advance(&mut leader);
    let step = advance(&mut leader);
    assert_eq!(step.event.name(), "REQUEST");
    assert_eq!(step.halt, Some(Halt::Medium(medium::Error::Unknown)));
    assert_eq!(step.record, None);
    assert!(step.sent.is_empty());
    assert!(leader.decider().bindings.is_empty());
}

/// COMMIT стороне, которой D ничего не отправлял.
fn stray_commit(to: Party) -> Event {
    let decision = ledger::message::ToParticipant::Decision {
        op_id: x("X1"),
        outcome: Outcome::Commit,
    };
    message(Party::D, to, Message::ToParticipant(decision))
}

#[test]
fn a_halted_participant_neither_writes_nor_answers() {
    for (party, place) in [(Party::A, 0), (Party::B, 1)] {
        let mut leader = case(&[X1, SILENT]).leader();
        put(&mut leader, stray_commit(party));
        advance(&mut leader);
        let step = advance(&mut leader);
        assert_eq!(step.halt, Some(Halt::Ledger(Stop::Contradiction)));
        put(&mut leader, message(Party::K, party, Message::Ask(x("X1"))));
        let steps: Vec<_> = (0..40).map(|_| advance(&mut leader)).collect();
        let own = steps.iter().filter(|s| s.event.target() == party);
        let names: BTreeSet<_> = own.clone().map(|s| s.event.name()).collect();
        assert!(names.contains("PREPARE") && names.contains("ASK"));
        assert!(!names.contains("TIMER"));
        assert!(own.clone().all(|s| s.record.is_none() && s.sent.is_empty()));
        assert!(own.clone().all(|s| s.halt.is_none()));
        assert_eq!(positions(&leader)[place], 0);
    }
}

#[test]
fn a_halted_decider_takes_no_request() {
    let mut leader = case(&[X1, SILENT]).leader();
    let applied = ToDecider::Applied {
        op_id: x("X1"),
        participant: Label::new("A").unwrap(),
        outcome: Outcome::Commit,
    };
    put(
        &mut leader,
        message(Party::A, Party::D, Message::ToDecider(applied)),
    );
    advance(&mut leader);
    let halt = advance(&mut leader).halt;
    assert_eq!(halt, Some(Halt::Ledger(Stop::Contradiction)));
    let step = advance(&mut leader);
    assert_eq!((step.event.name(), step.record), ("REQUEST", None));
    assert!(step.sent.is_empty() && step.halt.is_none());
    assert_eq!(positions(&leader), [0, 0, 0]);
}

#[test]
fn a_halted_sender_names_its_state_and_goes_silent() {
    let mut leader = case(&[
        X1,
        "op X=X2 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=9\n",
        "request tick=9 method=STATUS key=S1 X=X1 m=- map=5 auth=1 fee=- fee_base=-\n",
    ])
    .leader();
    advance(&mut leader);
    let reply = Message::Reply {
        op_id: x("X1"),
        reply: Reply {
            answer: Answer::IdempotencyConflict,
            read: None,
        },
        map: number(5),
        source: Source::Sender,
    };
    put(&mut leader, message(Party::D, Party::K, reply));
    let step = advance(&mut leader);
    assert_eq!(step.halt, Some(Halt::Sender(State::Saved)));
    let mut steps = Vec::new();
    while leader.end().unwrap().is_none() {
        steps.push(advance(&mut leader));
    }
    let of_k = steps.iter().filter(|s| s.event.target() == Party::K);
    let names: Vec<_> = of_k.clone().map(|s| s.event.name()).collect();
    assert_eq!(names, ["ACCEPTED", "SUBMIT", "SUBMIT", "TIMER"]);
    assert!(of_k.clone().all(|s| s.sent.is_empty() && s.halt.is_none()));
    assert_eq!(leader.open().unwrap(), [(Party::K, x("X1"))]);
}

#[test]
fn k_asks_until_both_sides_applied() {
    // B узнаёт итог только на такте 60.
    let late = "decision key=COMMIT:D:B:X1:1 lost=0 delay=57 copy=-\n";
    let more = "decision key=COMMIT:D:B:X1:2 lost=1 delay=1 copy=-\n";
    let again = "decision key=COMMIT:D:B:X1:3 lost=1 delay=1 copy=-\n";
    let quiet = "decision key=COMMIT:D:B:X1:4 lost=1 delay=1 copy=-\n";
    let query = "decision key=QUERY:B:D:X1:1 lost=1 delay=1 copy=-\n";
    let query2 = "decision key=QUERY:B:D:X1:2 lost=1 delay=1 copy=-\n";
    let (leader, steps, end) = case(&[X1, late, more, again, quiet, query, query2]).run();
    let states: Vec<_> = steps
        .iter()
        .filter_map(|step| match &step.event {
            Event::Message(_, Message::State { side, applied, .. }) => Some((*side, *applied)),
            _ => None,
        })
        .collect();
    let commit = Some(Outcome::Commit);
    // Повторы на тактах 50 и 75 спрашивают только B.
    assert_eq!(
        states,
        [
            (Role::A, commit),
            (Role::B, None),
            (Role::B, None),
            (Role::B, commit)
        ]
    );
    let asks = |s: &&Step| s.event.name() == "ASK";
    assert!(steps.iter().filter(asks).all(|s| s.record.is_none()));
    assert_eq!(state(&leader, "X1"), State::Done(Outcome::Commit));
    assert_eq!((end, leader.open().unwrap()), (End::Rest, vec![]));
}

#[test]
fn a_refused_side_has_not_applied_yet() {
    let lost = |n| format!("decision key=ABORT:D:A:X1:{n} lost=1 delay=1 copy=-\n");
    let mut case = case(&[X1, &lost(1), &lost(2), &lost(3)]);
    case.start = "A=10 B=7 h=40 nocredit=-";
    let (leader, steps, _) = case.run();
    let states: Vec<_> = steps
        .iter()
        .filter_map(|step| match &step.event {
            Event::Message(_, Message::State { side, applied, .. }) => Some((*side, *applied)),
            _ => None,
        })
        .collect();
    let abort = Some(Outcome::Abort);
    assert_eq!(states, [(Role::A, None), (Role::A, None), (Role::A, abort)]);
    assert_eq!(state(&leader, "X1"), State::Done(Outcome::Abort));
}

#[test]
fn a_request_row_binds_its_own_fee_base() {
    let mut case = case(&[
        "op X=X1 from=A to=B m=25 fee=14 fee_base=11 fee_limit=20 T=50 replay_key=K1 tick=9\n",
        "request tick=0 method=REQUEST key=Q1 X=X1 m=25 map=5 auth=1 fee=14 fee_base=4\n",
    ]);
    case.head = "profile=M3 queue=Y1 seed=-";
    let balances = case.run().0.participant(Role::A).balances;
    assert_eq!(
        [balances.accrued_fee, balances.burned].map(Amount::units),
        [12, 2]
    );
}

#[test]
fn numbers_stop_at_the_maximum() {
    let far = "decision key=REQUEST:K:D:X1:1 lost=0 delay=999999999999 copy=-\n";
    let later = X1.replace("tick=0", "tick=1");
    let run = case(&[&later, far]).run();
    assert_eq!(run.2, End::Limit);
    let mut high = case(&[X1]);
    high.start = "A=100 B=7 h=999999999998 nocredit=-";
    high.height = "Y1";
    let (leader, _, end) = high.run();
    assert_eq!(end, End::Rest);
    assert_eq!(leader.decider().height, Height(number(MAX)));
}

#[test]
fn after_an_abort_k_asks_only_the_source() {
    let mut case = case(&[X1]);
    case.start = "A=100 B=7 h=40 nocredit=B";
    let (leader, steps, _) = case.run();
    let asks: Vec<_> = all_sent(&steps)
        .into_iter()
        .filter(|name| name.starts_with("ASK") || name.starts_with("STATE"))
        .collect();
    assert_eq!(asks, ["ASK:K:A:X1:1@28", "STATE:A:K:X1:1@29"]);
    assert_eq!(state(&leader, "X1"), State::Done(Outcome::Abort));
}

#[test]
fn a_goes_before_b_when_the_money_goes_back() {
    let back = "op X=X1 from=B to=A m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n";
    let mut case = case(&[back]);
    let order =
        |steps: &[Step], kind| [Party::A, Party::B].map(|party| at(steps, party, kind).order);
    let (leader, steps, _) = case.run();
    for kind in ["PREPARE", "COMMIT", "ASK"] {
        let [a, b] = order(&steps, kind);
        assert!(a < b, "{kind}");
    }
    assert_eq!(free(&leader), [105, 2]);
    case.start = "A=100 B=7 h=40 nocredit=A";
    let [a, b] = order(&case.run().1, "ABORT");
    assert!(a < b);
}

#[test]
fn fates_are_drawn_in_the_order_of_numbers() {
    let mut case = case(&[
        "op X=X1 from=B to=A m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n",
        "op X=X2 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=3\n",
    ]);
    case.head = "profile=M1 queue=Y1 seed=1";
    case.height = "Y1";
    let mut leader = Leader::new(&case.input(), Mode::Draw).unwrap();
    let mut random = SplitMix64::new(1);
    draw_run(&mut random);
    let mut count = 0;
    let end = leader.run(|step, _| {
        let to: Vec<_> = step.sent.iter().map(|sent| sent.key.to).collect();
        if to.contains(&Party::A) && to.contains(&Party::B) {
            let place = |party| to.iter().position(|p| *p == party);
            assert!(place(Party::A) < place(Party::B));
        }
        for sent in &step.sent {
            let fate = draw_fate(&mut random, step.tick);
            let first = (!fate.lost).then(|| tick(step) + fate.delay);
            let second = fate.copy.map(|delay| tick(step) + delay);
            assert_eq!(sent.first.map(|t| t.0.get()), first);
            assert_eq!(sent.second.map(|t| t.0.get()), second);
            count += 1;
        }
        ControlFlow::Continue(())
    });
    assert_eq!(end, Ok(End::Rest));
    assert_eq!(leader.open().unwrap(), []);
    assert!(count > 20);
}

#[test]
fn rest_wins_over_the_limit() {
    let mut case = case(&[X1, B_LATER, SILENT]);
    for (limit, steps, end) in [
        ("steps=3 ticks=5000", 3, End::Limit),
        ("steps=16 ticks=5000", 16, End::Limit),
        ("steps=17 ticks=5000", 17, End::Rest),
        // Такты 0, 1 и 2: подача, запрос, ответ K и две подготовки.
        ("steps=5000 ticks=2", 5, End::Limit),
    ] {
        case.limit = limit;
        let run = case.run();
        assert_eq!((run.1.len(), run.2), (steps, end), "{limit}");
    }
}

#[test]
fn the_answer_to_a_request_row_does_not_reach_k() {
    let row = "request tick=5 method=REQUEST key=RX1 X=X1 m=30 map=5 auth=1 fee=0 fee_base=0\n";
    let (leader, steps, _) = case(&[X1, row]).run();
    let conflict = at(&steps, Party::K, "IDEMPOTENCY_CONFLICT");
    let Event::Message(_, Message::Reply { source, .. }) = &conflict.event else {
        panic!("{conflict:?}");
    };
    assert_eq!(*source, Source::Row(1));
    assert!(steps.iter().all(|step| step.halt.is_none()));
    assert_eq!(state(&leader, "X1"), State::Done(Outcome::Commit));
}

#[test]
fn a_request_row_brings_its_own_fee_and_does_not_open_k() {
    let mut case = case(&[
        "op X=X1 from=A to=B m=25 fee=14 fee_base=11 fee_limit=20 T=50 replay_key=K1 tick=9\n",
        "request tick=0 method=REQUEST key=Q1 X=X1 m=25 map=5 auth=1 fee=21 fee_base=11\n",
    ]);
    case.head = "profile=M3 queue=Y1 seed=-";
    let (leader, steps, _) = case.run();
    assert_eq!(at(&steps, Party::K, "FEE_LIMIT").event.x(), Some(&x("X1")));
    let requests: Vec<_> = all_sent(&steps)
        .into_iter()
        .filter(|name| name.starts_with("REQUEST"))
        .collect();
    assert_eq!(requests, ["REQUEST:K:D:X1:1@1", "REQUEST:K:D:X1:2@10"]);
    // Первый повтор K отсчитан от подачи, а не от строки.
    let first = at(&steps, Party::K, "TIMER");
    assert_eq!(tick(first), 9 + RETRY);
    // Списано m + 14, начислено 9, сожжено 5.
    let balances = leader.participant(Role::A).balances;
    let rest = [balances.free, balances.accrued_fee, balances.burned];
    assert_eq!(rest.map(|amount| amount.units()), [61, 9, 5]);
}

#[test]
fn parts_of_later_tasks_are_refused() {
    for (line, part) in [
        ("fault stop=A event=1 point=1 for=1\n", "stop"),
        ("fault channel=B:D from=0 to=1\n", "channel"),
        ("fault quorum=D from=0 to=1\n", "quorum"),
        ("fault process=1\n", "process"),
        ("inject tick=0 to=A body=Z\n", "inject"),
        ("control point5=COMMIT:D:A:X1:1\n", "point5"),
    ] {
        let refused = Leader::new(&case(&[X1, line]).input(), Mode::Replay);
        assert_eq!(refused.err(), Some(Refusal::Unsupported(part)));
    }
    let mut long = case(&[X1]);
    long.limit = "steps=10000 ticks=1";
    let refused = Leader::new(&long.input(), Mode::Replay).err();
    assert_eq!(refused, Some(Refusal::Unsupported("limit")));
    let no_seed = Leader::new(&case(&[X1]).input(), Mode::Draw);
    assert_eq!(no_seed.err(), Some(Refusal::NoSeed));
}

/// Ход из примера #trace. Поле `code` добавляет проверяющий.
#[test]
fn the_first_two_steps_match_the_document() {
    let (_, steps, _) = case(&[X1, B_LATER, SILENT]).run();
    let line = |step: &Step| {
        let target = match step.event.target() {
            Party::K => "ENV",
            party => party.code(),
        };
        format!(
            "step={} tick={} order={} target={target} event={} X={} cause_ref={} stop=- record={} pos=0/0/{} sent={} code=OK",
            step.number,
            tick(step),
            step.order,
            step.event.name(),
            step.event.x().unwrap().0.as_str(),
            step.cause
                .map_or("input".to_owned(), |cause| cause.to_string()),
            step.record.map_or("-", Code::code),
            u8::from(step.record.is_some()),
            sent(step).join(","),
        )
    };
    for step in &steps[..2] {
        assert!(
            DOC.contains(&format!("    {}\n", line(step))),
            "{}",
            line(step)
        );
    }
}

#[test]
fn every_message_name_is_in_the_document() {
    let rows = case(&[
        X1,
        "op X=X2 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=39 replay_key=K2 tick=0\n",
        "op X=X3 from=B to=A m=9 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K3 tick=0\n",
        "op X=X4 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K4 tick=90\n",
        "request tick=5 method=REQUEST key=Q1 X=X1 m=30 map=5 auth=1 fee=0 fee_base=0\n",
        "request tick=5 method=REQUEST key=Q2 X=X4 m=5 map=5 auth=0 fee=0 fee_base=0\n",
        "request tick=5 method=REQUEST key=Q3 X=X4 m=5 map=4 auth=1 fee=0 fee_base=0\n",
        "request tick=5 method=REQUEST key=RX1 X=X1 m=30 map=5 auth=1 fee=0 fee_base=0\n",
        "request tick=5 method=STATUS key=S1 X=X4 m=- map=5 auth=1 fee=- fee_base=-\n",
        "request tick=1 method=STATUS key=S2 X=X1 m=- map=5 auth=1 fee=- fee_base=-\n",
        "request tick=5 method=STATUS key=S3 X=X4 m=- map=5 auth=0 fee=- fee_base=-\n",
        "request tick=5 method=STATUS key=S4 X=X4 m=- map=4 auth=1 fee=- fee_base=-\n",
        "decision key=COMMIT:D:A:X1:1 lost=1 delay=1 copy=-\n",
        "decision key=PREPARED:A:D:X1:1 lost=0 delay=30 copy=-\n",
    ]);
    let (_, steps, _) = rows.run();
    let reply = |number| {
        let found = steps.iter().find(|step| {
            matches!(&step.event, Event::Message(_, Message::Reply { source, .. })
                if *source == Source::Row(number))
        });
        found.unwrap().event.name()
    };
    let replies = (1..=8).map(reply);
    assert!(replies.eq([
        "FORM",
        "AUTH",
        "STALE_MAP",
        "IDEMPOTENCY_CONFLICT",
        "UNBOUND",
        "PENDING",
        "AUTH",
        "STALE_MAP"
    ]));

    let mut fee = case(&[
        "op X=X1 from=A to=B m=25 fee=14 fee_base=11 fee_limit=2 T=50 replay_key=K1 tick=0\n",
    ]);
    fee.head = "profile=M3 queue=Y1 seed=-";
    let names: BTreeSet<_> = steps
        .iter()
        .chain(&fee.run().1)
        .flat_map(|step| &step.sent)
        .map(|sent| sent.key.kind.as_str().to_owned())
        .collect();
    let listed: BTreeSet<_> = ["K", "D", "A и B"]
        .iter()
        .flat_map(|party| {
            let row = format!("| Сообщения {party} | ");
            let row = DOC
                .lines()
                .find_map(|line| line.strip_prefix(&row))
                .unwrap();
            row.split(|c: char| !(c.is_ascii_uppercase() || c == '_'))
                .filter(|word| word.len() > 1)
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(names, listed);
}

#[test]
fn the_same_input_gives_the_same_steps() {
    let mut case = case(&[X1]);
    case.head = "profile=M1 queue=Y1 seed=7";
    case.height = "Y1";
    let run = || {
        let mut leader = Leader::new(&case.input(), Mode::Draw).unwrap();
        let mut steps = String::new();
        let end = leader.run(|step, _| {
            steps += &format!("{step:?}\n");
            ControlFlow::Continue(())
        });
        (steps, end)
    };
    assert_eq!(run(), run());
}

#[test]
fn a_lost_applied_repeats_the_outcome_to_that_side_only() {
    let lost = "decision key=APPLIED:A:D:X1:1 lost=1 delay=1 copy=-\n";
    let (leader, steps, end) = case(&[X1, lost, SILENT]).run();
    let timer = at(&steps, Party::D, "TIMER");
    assert_eq!(
        (tick(timer), sent(timer)),
        (26, vec!["COMMIT:D:A:X1:2@27".to_owned()])
    );
    assert_eq!(positions(&leader), [2, 2, 4]);
    assert_eq!((end, leader.open().unwrap()), (End::Rest, vec![]));
}

#[test]
fn the_labels_match_the_document() {
    let settings = settings().unwrap();
    assert_eq!(settings.chain_id.as_str(), "N");
    assert_eq!((settings.map, settings.epoch), (number(5), number(2)));
    let one = Version::new(1).unwrap();
    assert_eq!(
        [settings.intent_v, settings.protection_v, settings.rules_v],
        [one; 3]
    );
    let labels = [authority().unwrap(), authorization().unwrap()];
    let text = labels.map(|label| format!("`{}`", label.as_str()));
    let line = DOC
        .lines()
        .find(|line| line.starts_with("**Метки K.**"))
        .unwrap();
    assert!(text.iter().all(|label| line.contains(label)));
}

/// Очередь, которую наблюдатель строит только из шагов и журналов: такт и номер → остальное.
struct Mirror {
    issued: u64,
    events: BTreeMap<(u64, u64), Expected>,
    applied: BTreeSet<(OpId, Party)>,
}

/// Причина, имя, роль, X и высота события.
type Expected = (Option<u64>, &'static str, Party, Option<OpId>, Option<u64>);

impl Mirror {
    /// Начальные события: операции, строки `request`, высоты.
    fn new(input: &Input) -> Self {
        let mut mirror = Self {
            issued: 0,
            events: BTreeMap::new(),
            applied: BTreeSet::new(),
        };
        let submit = |x: &OpId| (None, "SUBMIT", Party::K, Some(x.clone()), None);
        for op in &input.ops {
            mirror.put(Some(op.tick.0.get()), submit(&op.x));
        }
        for row in &input.requests {
            mirror.put(Some(row.tick.0.get()), submit(&row.x));
        }
        let height = |h: u64| (None, "HEIGHT", Party::D, None, Some(h));
        match &input.heights {
            Heights::Y1 => mirror.put(Some(10), height(input.height.0.get() + 1)),
            Heights::None => {}
            Heights::Pairs(pairs) => {
                for (tick, h) in pairs {
                    mirror.put(Some(tick.0.get()), height(h.0.get()));
                }
            }
        }
        mirror
    }

    /// Номер уходит и на потерянное сообщение.
    fn put(&mut self, tick: Option<u64>, event: Expected) {
        self.issued += 1;
        if let Some(tick) = tick {
            self.events.insert((tick, self.issued), event);
        }
    }

    fn follow(&mut self, step: &Step, leader: &Leader) {
        let (now, name, party) = (tick(step), step.event.name(), step.event.target());
        let height = match step.event {
            Event::Height(height) => Some(height.0.get()),
            _ => None,
        };
        let seen = (step.cause, name, party, step.event.x().cloned(), height);
        let expected = self.events.pop_first();
        assert_eq!(expected, Some(((now, step.order), seen)), "{step:?}");
        assert_eq!(step.halt, None, "{step:?}");

        let cause = Some(step.number);
        for sent in &step.sent {
            let event = (
                cause,
                name_of(&sent.key),
                sent.key.to,
                Some(sent.key.x.clone()),
                None,
            );
            self.put(sent.first.map(|tick| tick.0.get()), event.clone());
            if let Some(second) = sent.second {
                self.put(Some(second.0.get()), event);
            }
        }
        let journals = leader.journals();
        let d = journal(journals.d);
        let recorded = d.iter().rev().find_map(|record| match record.content {
            Content::Height { new, .. } => Some(new.0.get()),
            _ => None,
        });
        let recorded = recorded.unwrap_or(40);
        let mut checks = Vec::new();
        if step.record == Some(RecordKind::Evidence) {
            checks.extend(step.event.x().cloned());
        }
        if step.record == Some(RecordKind::Height) {
            let decided = d.iter().filter_map(|record| match &record.content {
                Content::Result { op_id, .. } => Some(op_id),
                _ => None,
            });
            let decided: BTreeSet<_> = decided.collect();
            for record in d {
                if let Content::Bind { binding, .. } = &record.content
                    && binding.intent.fields().expiry.height().0.get() < recorded
                    && !decided.contains(&binding.op_id)
                {
                    checks.push(binding.op_id.clone());
                }
            }
        }
        for x in checks {
            self.put(Some(now), (cause, "CHECK", Party::D, Some(x), None));
        }
        if let Some(height) = height {
            let event = |h| (cause, "HEIGHT", Party::D, None, Some(h));
            if leader.y1 {
                self.put(Some(now + 10), event(recorded + 1));
            } else if recorded < height {
                self.put(Some(now + 1), event(height));
            }
        }
        if let Event::Message(key, Message::ToDecider(ToDecider::Applied { op_id, .. })) =
            &step.event
        {
            self.applied.insert((op_id.clone(), key.from));
        }
        let Some(x) = step.event.x() else { return };
        let of_x = |journal: &[Record], kinds: &[RecordKind]| {
            journal.iter().any(|record| {
                let op_id = match &record.content {
                    Content::Bind { binding, .. }
                    | Content::Prepare { binding, .. }
                    | Content::Refuse { binding, .. } => &binding.op_id,
                    Content::Apply { op_id, .. } => op_id,
                    _ => return false,
                };
                op_id == x && kinds.contains(&record.content.kind())
            })
        };
        let side = |journal| {
            of_x(journal, &[RecordKind::Prepare, RecordKind::Refuse])
                && !of_x(journal, &[RecordKind::Apply])
        };
        let open = match party {
            Party::A => side(journal(journals.a)),
            Party::B => side(journal(journals.b)),
            Party::D => {
                let answered = [Party::A, Party::B]
                    .iter()
                    .filter(|side| self.applied.contains(&(x.clone(), **side)));
                of_x(d, &[RecordKind::Bind]) && answered.count() < 2
            }
            Party::K => {
                let boundary = leader.medium.leader.read().unwrap();
                let sender = boundary.senders.get(x);
                sender.is_some_and(|k| !matches!(k.state(), State::Done(_) | State::Closed))
            }
        };
        let timer = |e: &Expected| e.1 == "TIMER" && e.2 == party && e.3.as_ref() == Some(x);
        if open && !self.events.values().any(timer) {
            self.put(
                Some(now + RETRY),
                (cause, "TIMER", party, Some(x.clone()), None),
            );
        }
    }
}

/// Имя сообщения с постоянным сроком жизни, как у [`Event::name`].
fn name_of(key: &crate::model::MessageKey) -> &'static str {
    let names = [
        "REQUEST",
        "STATUS",
        "ASK",
        "ACCEPTED",
        "FORM",
        "AUTH",
        "STALE_MAP",
        "EXPIRED",
        "FEE_LIMIT",
        "IDEMPOTENCY_CONFLICT",
        "UNBOUND",
        "PENDING",
        "PREPARE",
        "COMMIT",
        "ABORT",
        "PREPARED",
        "REFUSED",
        "QUERY",
        "APPLIED",
        "STATE",
    ];
    names
        .into_iter()
        .find(|name| *name == key.kind.as_str())
        .unwrap()
}

/// Случайный вход: 1–4 операции, до 3 строк `request`, оба профиля, все виды высот.
/// Ключ самой K строки не берут: до неё его занимать нельзя, docs/d4/a19-verification.md#request-rule.
fn random_input(seed: u64) -> Input {
    let mut random = SplitMix64::new(seed ^ 0x5EED);
    let mut pick = |n: u64| random.answer() % n;
    let m3 = pick(2) == 1;
    let ops = pick(4) + 1;
    let mut text = format!(
        "trace_v=1 scenario=T profile={} queue=Y1 seed={seed}\nstart A={} B={} h=40 nocredit={}\n",
        if m3 { "M3" } else { "M1" },
        pick(100) + 40,
        pick(100),
        ["-", "-", "A", "B"][pick(4) as usize],
    );
    text += ["height Y1\n", "height none\n", "height 9:45,30:60,31:50\n"][pick(3) as usize];
    let fees = |random: &mut dyn FnMut(u64) -> u64| {
        let fee = if m3 { random(15) } else { 0 };
        (fee, random(fee + 1))
    };
    for n in 1..=ops {
        let (from, to) = [("A", "B"), ("B", "A")][pick(2) as usize];
        let (fee, base) = fees(&mut pick);
        text += &format!(
            "op X=X{n} from={from} to={to} m={} fee={fee} fee_base={base} fee_limit={} T={} replay_key=K{} tick={}\n",
            pick(60) + 1,
            if m3 { 12 } else { 0 },
            pick(14) + 38,
            pick(ops) + 1,
            pick(30),
        );
    }
    for n in 1..=pick(4) {
        let x = pick(ops) + 1;
        let (tick, map, auth) = (pick(60), 4 + pick(4).min(1), pick(4).min(1));
        if pick(2) == 0 {
            text += &format!(
                "request tick={tick} method=STATUS key=S{n} X=X{x} m=- map={map} auth={auth} fee=- fee_base=-\n"
            );
        } else {
            let (fee, base) = fees(&mut pick);
            let key = ["Q1", "Q2"][pick(2) as usize];
            text += &format!(
                "request tick={tick} method=REQUEST key={key} X=X{x} m={} map={map} auth={auth} fee={fee} fee_base={base}\n",
                pick(60) + 1,
            );
        }
    }
    if pick(3) == 0 {
        text += SILENT;
    }
    Input::read(&(text + "expect closed=ALL\nlimit steps=5000 ticks=5000\n")).unwrap()
}

/// Потери, вторые копии и задержки берёт розыгрыш: ожидания строят без кода ведущего.
#[test]
fn random_runs_agree_with_a_queue_rebuilt_from_steps() {
    let mut outcomes = BTreeMap::new();
    for seed in 0..300 {
        let input = random_input(seed);
        let mut leader = Leader::new(&input, Mode::Draw).unwrap();
        let mut mirror = Mirror::new(&input);
        while leader.end().unwrap().is_none() {
            let step = advance(&mut leader);
            mirror.follow(&step, &leader);
        }
        assert_eq!(leader.end().unwrap(), Some(End::Rest), "seed {seed}");
        assert_eq!(leader.open().unwrap(), [], "seed {seed}");
        let journals = leader.journals();
        let results = journal(journals.d)
            .iter()
            .filter_map(|record| match &record.content {
                Content::Result { op_id, basis, .. } => Some((op_id.clone(), basis.outcome())),
                _ => None,
            });
        let results: Vec<_> = results.collect();
        let decided: BTreeMap<_, _> = results.iter().cloned().collect();
        assert_eq!(results.len(), decided.len());
        for side in [journals.a, journals.b] {
            let applied = journal(side)
                .iter()
                .filter_map(|record| match &record.content {
                    Content::Apply { op_id, posting } => Some((op_id.clone(), posting.outcome())),
                    _ => None,
                });
            let applied: Vec<_> = applied.collect();
            assert_eq!(applied.len(), decided.len());
            assert_eq!(applied.into_iter().collect::<BTreeMap<_, _>>(), decided);
        }
        for outcome in decided.values() {
            *outcomes.entry(outcome.code()).or_insert(0) += 1;
        }
        let money: u64 = [Role::A, Role::B]
            .map(|role| leader.participant(role).balances)
            .iter()
            .flat_map(|b| [b.free, b.accrued_fee, b.burned].map(Amount::units))
            .sum();
        assert_eq!(money, input.a.units() + input.b.units(), "seed {seed}");
    }
    // Обе ветви встретились не один раз.
    assert!(
        outcomes["COMMIT"] > 50 && outcomes["ABORT"] > 50,
        "{outcomes:?}"
    );
}
