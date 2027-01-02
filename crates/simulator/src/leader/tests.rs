use std::collections::BTreeSet;

use ledger::record::{Balances, Basis, Posting, Record};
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

    fn run(&self) -> (Leader, Vec<Step>, End) {
        finish(self.leader())
    }

    /// Прогон с остановками процесса в шагах `numbers`.
    fn stopped(&self, numbers: &[u64]) -> (Leader, Vec<Step>, End) {
        finish(Leader::new(&with_process(self.input(), numbers), Mode::Replay).unwrap())
    }
}

fn with_process(mut input: Input, numbers: &[u64]) -> Input {
    let stops = numbers.iter().map(|&number| Fault::Process(number));
    input.faults.extend(stops);
    input
}

/// Прогон до конца с проверкой очереди после каждого шага.
fn finish(mut leader: Leader) -> (Leader, Vec<Step>, End) {
    let mut steps = Vec::new();
    let end = loop {
        if let Some(end) = leader.end().unwrap() {
            break end;
        }
        steps.push(advance(&mut leader));
    };
    (leader, steps, end)
}

/// Новый ведущий с тем же носителем: состояния ролей свёрнуты из журналов.
fn rebuilt(input: &Input, mode: Mode, old: &Leader) -> Leader {
    let mut new = Leader::new(input, mode).unwrap();
    new.medium = old.medium.clone();
    for role in [Role::A, Role::B, Role::D] {
        let (journal, memory) = new.own(role);
        memory.ledger = journal.recover(memory.start.clone()).unwrap();
    }
    new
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

/// Остатки стороны P0: её право равно метке роли.
fn balances(leader: &Leader, role: Role) -> Balances {
    let right = Label::new(role.code()).unwrap();
    leader.participant(role).balances(&right)
}

fn free(leader: &Leader) -> [u64; 2] {
    [Role::A, Role::B].map(|role| balances(leader, role).free.units())
}

/// Такт и вид каждой записи.
fn records(steps: &[Step]) -> Vec<(u64, RecordKind)> {
    let record = |step: &Step| step.record.map(|kind| (tick(step), kind));
    steps.iter().filter_map(record).collect()
}

fn name(key: &MessageKey) -> String {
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

/// Участник попал в клетку «Остановка» раньше.
fn halt(leader: &mut Leader, party: Party) {
    let mut boundary = leader.medium.leader.read().unwrap().clone();
    boundary.halted.insert(party);
    leader.medium.leader.replace(boundary).unwrap();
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
    let key = MessageKey {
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
    halt(&mut leader, Party::D);
    let steps: Vec<_> = (0..6).map(|_| advance(&mut leader)).collect();
    assert_eq!(heights(&steps), [(10, 51), (11, 51), (12, 51), (13, 51)]);

    explicit.height = "Y1";
    let mut leader = explicit.leader();
    halt(&mut leader, Party::D);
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
    let balances = balances(&case.run().0, Role::A);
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
    let balances = balances(&leader, Role::A);
    let rest = [balances.free, balances.accrued_fee, balances.burned];
    assert_eq!(rest.map(|amount| amount.units()), [61, 9, 5]);
}

#[test]
fn parts_of_later_tasks_are_refused() {
    let line = "inject tick=0 to=A body=Z\n";
    let refused = Leader::new(&case(&[X1, line]).input(), Mode::Replay);
    assert_eq!(refused.err(), Some(Refusal::Inject(1)));
    let mut long = case(&[X1]);
    long.limit = "steps=10000 ticks=1";
    let refused = Leader::new(&long.input(), Mode::Replay).err();
    assert_eq!(refused, Some(Refusal::Unsupported("limit")));
    let no_seed = Leader::new(&case(&[X1]).input(), Mode::Draw);
    assert_eq!(no_seed.err(), Some(Refusal::NoSeed));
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
    let constant: BTreeSet<_> = crate::event::MESSAGES.map(str::to_owned).into();
    assert_eq!(constant, listed);
    let row = format!(
        "| Внутренние события | {} |",
        crate::event::INTERNAL.join(", ")
    );
    assert!(DOC.lines().any(|line| line == row));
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
    faults: Vec<Fault>,
    fired: BTreeSet<usize>,
    taken: BTreeMap<Party, u64>,
    /// Длины журналов до шага.
    lengths: [usize; 3],
    standing: BTreeSet<Party>,
    losses: usize,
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
            faults: input.faults.clone(),
            fired: BTreeSet::new(),
            taken: BTreeMap::new(),
            lengths: [0; 3],
            standing: BTreeSet::new(),
            losses: 0,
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
        for fault in &input.faults {
            if let Fault::Quorum(loss) = fault {
                for (tick, name) in [(loss.from, "QUORUM_DOWN"), (loss.until, "QUORUM_UP")] {
                    mirror.put(Some(tick.0.get()), (None, name, Party::D, None, None));
                }
            }
        }
        mirror
    }

    fn works(&self, party: Party) -> bool {
        !self.standing.contains(&party) && (party != Party::D || self.losses == 0)
    }

    /// Остановка, которую обязан дать этот шаг. Строки входа считают либо события, либо записи.
    fn stop(&mut self, step: &Step, party: Party) -> Option<RoleStop> {
        let place = match party {
            Party::A => 0,
            Party::B => 1,
            Party::D => 2,
            Party::K => return None,
        };
        let taken = self.taken.entry(party).or_default();
        *taken += 1;
        // Запись до точки 4 видна только по самой остановке.
        let writes = step.record.is_some() || step.stop.is_some();
        let found = self.faults.iter().enumerate().find_map(|(row, fault)| {
            let Fault::Stop(stop) = fault else {
                return None;
            };
            let here = match stop.at {
                StopAt::Event(n) => n == *taken,
                StopAt::Record(n) => writes && n == self.lengths[place] as u64 + 1,
            };
            let own = stop.role.code() == party.code() && !self.fired.contains(&row);
            (own && here && tick(step) < 400).then_some((row, *stop))
        });
        let (row, stop) = found?;
        self.fired.insert(row);
        Some(stop)
    }

    fn closed(&self, key: &MessageKey, now: u64) -> bool {
        self.faults.iter().any(|fault| match fault {
            Fault::Channel {
                from,
                to,
                since,
                until,
            } => {
                (*from, *to) == (key.from, key.to) && (since.0.get()..until.0.get()).contains(&now)
            }
            _ => false,
        })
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
        let mut stop = None;
        let mut restart = false;
        match name {
            "QUORUM_DOWN" => self.losses += 1,
            "QUORUM_UP" => {
                self.losses -= 1;
                restart = self.works(party);
            }
            "RESTART" => {
                self.standing.remove(&party);
                restart = self.works(party);
            }
            _ if self.works(party) => stop = self.stop(step, party),
            _ => assert!(step.record.is_none(), "{step:?}"),
        }
        assert_eq!(step.stop, stop.map(|stop| point(stop.point)), "{step:?}");
        if let Some(stop) = stop {
            assert!(step.sent.len() <= usize::from(stop.point == 5), "{step:?}");
            assert!(stop.point > 3 || step.record.is_none(), "{step:?}");
            self.standing.insert(party);
            if party == Party::D {
                self.applied.clear();
            }
            self.events
                .retain(|_, e| e.2 != party || !["TIMER", "CHECK"].contains(&e.1));
        } else if !self.works(party) {
            assert!(step.sent.is_empty(), "{step:?}");
        }
        if restart {
            let sends = step.sent.iter();
            let sends: Vec<_> = sends
                .map(|s| (name_of(&s.key), s.key.to, s.key.x.clone()))
                .collect();
            assert_eq!(sends, restart_sends(party, leader), "{step:?}");
        }
        for sent in &step.sent {
            let open = !self.closed(&sent.key, now);
            let first = (open && !sent.fate.lost).then_some(now + sent.fate.delay);
            let second = sent.fate.copy.filter(|_| open).map(|delay| now + delay);
            assert_eq!(sent.first.map(|tick| tick.0.get()), first, "{step:?}");
            assert_eq!(sent.second.map(|tick| tick.0.get()), second, "{step:?}");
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
        if step.record == Some(RecordKind::Evidence) && stop.is_none() {
            checks.extend(step.event.x().cloned());
        }
        if step.record == Some(RecordKind::Height) && stop.is_none() || restart && party == Party::D
        {
            let decided = d.iter().filter_map(|record| match &record.content {
                Content::Result { op_id, .. } => Some(op_id),
                _ => None,
            });
            let decided: BTreeSet<_> = decided.collect();
            for record in d {
                if let Content::Bind { binding, .. } = &record.content
                    && (restart || binding.intent.fields().expiry.height().0.get() < recorded)
                    && !decided.contains(&binding.op_id)
                {
                    checks.push(binding.op_id.clone());
                }
            }
        }
        for x in checks {
            self.put(Some(now), (cause, "CHECK", Party::D, Some(x), None));
        }
        if let Some(stop) = stop {
            let back = (cause, "RESTART", party, None, None);
            self.put(Some(now + stop.duration), back);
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
            && self.works(party)
        {
            self.applied.insert((op_id.clone(), key.from));
        }
        self.lengths = positions(leader);
        if !self.works(party) {
            return;
        }
        for op in &leader.ops {
            if restart || step.event.x() == Some(&op.x) {
                self.retry(&op.x, step, leader);
            }
        }
    }

    /// Повтор, если X у роли шага открыта, а повтора нет.
    fn retry(&mut self, x: &OpId, step: &Step, leader: &Leader) {
        let (now, party, cause) = (tick(step), step.event.target(), Some(step.number));
        let journals = leader.journals();
        let d = journal(journals.d);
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

/// Строка «Перезапуск» по принятым записям: docs/d3/a10-ledger.md#participant и #decider.
fn restart_sends(party: Party, leader: &Leader) -> Vec<(&'static str, Party, OpId)> {
    let journals = leader.journals();
    let mut sends = Vec::new();
    if party == Party::D {
        let d = journal(journals.d);
        for record in d {
            let Content::Bind { binding, .. } = &record.content else {
                continue;
            };
            let x = &binding.op_id;
            let result = d.iter().find_map(|record| match &record.content {
                Content::Result { op_id, basis, .. } if op_id == x => Some(basis.outcome()),
                _ => None,
            });
            for side in [Party::A, Party::B] {
                let counted = d.iter().any(|record| {
                    matches!(&record.content, Content::Evidence { op_id, participant, .. }
                        if op_id == x && participant.as_str() == side.code())
                });
                match result {
                    Some(outcome) => sends.push((outcome.code(), side, x.clone())),
                    None if !counted => sends.push(("PREPARE", side, x.clone())),
                    None => {}
                }
            }
        }
        return sends;
    }
    let own = journal(if party == Party::A {
        journals.a
    } else {
        journals.b
    });
    // Место X — по первой записи, сообщение — по последней.
    for record in own {
        let (x, name) = match &record.content {
            Content::Prepare { binding, .. } => (&binding.op_id, "QUERY"),
            Content::Refuse { binding, .. } => (&binding.op_id, "REFUSED"),
            Content::Apply { op_id, .. } => (op_id, "APPLIED"),
            _ => unreachable!("запись участника"),
        };
        match sends.iter_mut().find(|(.., seen)| seen == x) {
            Some(send) => send.0 = name,
            None => sends.push((name, Party::D, x.clone())),
        }
    }
    sends
}

/// Имя сообщения с постоянным сроком жизни, как у [`Event::name`].
fn name_of(key: &MessageKey) -> &'static str {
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

/// Тот же вход с остановками, потерями кворума и закрытыми каналами.
fn random_faults(seed: u64) -> Input {
    let mut input = random_input(seed);
    let mut random = SplitMix64::new(seed ^ 0xFA17);
    let mut pick = |n: u64| random.answer() % n;
    let by_event = pick(2) == 0;
    for _ in 0..pick(4) {
        input.faults.push(Fault::Stop(RoleStop {
            role: [Role::A, Role::B, Role::D][pick(3) as usize],
            at: if by_event {
                StopAt::Event(pick(12) + 1)
            } else {
                StopAt::Record(pick(6) + 1)
            },
            point: pick(5) as u8 + 1,
            duration: pick(40) + 1,
        }));
    }
    let mut interval = || {
        let from = pick(100);
        (at_tick(from), at_tick(from + pick(100) + 1), pick(4))
    };
    for _ in 0..2 {
        let (from, until, kind) = interval();
        if kind < 2 {
            let loss = crate::model::QuorumLoss { from, until };
            input.faults.push(Fault::Quorum(loss));
        }
        let (since, until, kind) = interval();
        let (from, to) = [
            (Party::A, Party::D),
            (Party::D, Party::B),
            (Party::K, Party::D),
            (Party::B, Party::K),
        ][kind as usize];
        input.faults.push(Fault::Channel {
            from,
            to,
            since,
            until,
        });
    }
    input
}

fn at_tick(value: u64) -> Tick {
    Tick(number(value))
}

/// Потери, вторые копии и задержки берёт розыгрыш: ожидания строят без кода ведущего.
#[test]
fn random_runs_agree_with_a_queue_rebuilt_from_steps() {
    agree_with_the_mirror(random_input);
}

/// AC-12.
#[test]
fn random_runs_with_faults_close_every_operation_once() {
    let fired = agree_with_the_mirror(random_faults);
    // Каждая точка сработала не один раз.
    assert!(
        fired.len() == 5 && fired.values().all(|n| *n > 10),
        "{fired:?}"
    );
}

/// Конец случайного прогона: покой, всё закрыто один раз, деньги целы. Отдаёт итоги.
fn closed_once(leader: &Leader, input: &Input, seed: u64) -> Vec<Outcome> {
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
    // Итог есть у каждой привязанной X, и только у неё.
    let bound: BTreeSet<_> = leader.decider().bindings.keys().collect();
    assert!(decided.keys().eq(bound), "seed {seed}");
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
    let money: u64 = [Role::A, Role::B]
        .map(|role| balances(leader, role))
        .iter()
        .flat_map(|b| [b.free, b.reserved, b.accrued_fee, b.burned].map(Amount::units))
        .sum();
    assert_eq!(money, input.a.units() + input.b.units(), "seed {seed}");
    decided.into_values().collect()
}

/// 300 прогонов до покоя. Возвращает, сколько раз сработала каждая точка.
fn agree_with_the_mirror(input: fn(u64) -> Input) -> BTreeMap<Point, u64> {
    let mut outcomes = BTreeMap::new();
    let mut fired = BTreeMap::new();
    for seed in 0..300 {
        let input = input(seed);
        let mut leader = Leader::new(&input, Mode::Draw).unwrap();
        let mut mirror = Mirror::new(&input);
        while leader.end().unwrap().is_none() {
            let step = advance(&mut leader);
            mirror.follow(&step, &leader);
            if let Some(point) = step.stop {
                *fired.entry(point).or_insert(0) += 1;
            }
        }
        let decided = closed_once(&leader, &input, seed);
        for outcome in decided {
            *outcomes.entry(outcome.code()).or_insert(0) += 1;
        }
    }
    // Обе ветви встретились не один раз.
    assert!(
        outcomes["COMMIT"] > 50 && outcomes["ABORT"] > 50,
        "{outcomes:?}"
    );
    fired
}

/// Плановые остановки прогона: такт, роль и точка.
fn stops(steps: &[Step]) -> Vec<(u64, Party, Point)> {
    let stop = |step: &Step| Some((tick(step), step.event.target(), step.stop?));
    steps.iter().filter_map(stop).collect()
}

/// Такт и отправки каждого события с этим именем.
fn named(steps: &[Step], event: &str) -> Vec<(u64, Vec<String>)> {
    let named = steps.iter().filter(|step| step.event.name() == event);
    named.map(|step| (tick(step), sent(step))).collect()
}

fn outcome(leader: &Leader) -> (Outcome, [u64; 2], [usize; 3]) {
    let (basis, _) = &leader.decider().results[&x("X1")];
    (basis.outcome(), free(leader), positions(leader))
}

/// Ветвь ABORT по сроку из Z05: D получает высоту 51 на такте 40.
fn deadline(faults: &[&str]) -> Case {
    let mut case = case(&[X1, &faults.concat(), SILENT]);
    case.height = "40:51";
    case
}

/// AC-1: B останавливается на подготовке в каждой точке.
#[test]
fn each_point_keeps_what_had_happened() {
    let points = [
        Point::Nothing,
        Point::TornBody,
        Point::WholeBody,
        Point::Committed,
        Point::Sent,
    ];
    for (number, point) in (1..).zip(points) {
        let line = format!("fault stop=B event=1 point={number} for=3\n");
        let (leader, steps, end) = case(&[X1, &line, SILENT]).run();
        let step = at(&steps, Party::B, "PREPARE");
        assert_eq!((step.stop, step.halt.clone()), (Some(point), None));
        let accepted = number >= 4;
        assert_eq!(step.record, accepted.then_some(RecordKind::Prepare));
        let message = (number == 5).then(|| "PREPARED:B:D:X1:1@3".to_owned());
        assert_eq!(sent(step), Vec::from_iter(message));
        // Готовая роль спрашивает итог, роль без записи молчит.
        let query = accepted.then(|| "QUERY:B:D:X1:1@6".to_owned());
        assert_eq!(named(&steps, "RESTART"), [(5, Vec::from_iter(query))]);
        assert_eq!(end, End::Rest);
        assert_eq!(outcome(&leader), (Outcome::Commit, [75, 32], [2, 2, 4]));
    }
}

/// Шаги без поля остановки.
fn without_stop(steps: &[Step]) -> Vec<String> {
    let clean = |step: &Step| Step {
        stop: None,
        ..step.clone()
    };
    steps
        .iter()
        .map(|step| format!("{:?}", clean(step)))
        .collect()
}

/// AC-1: второй запрос подготовки записи не даёт. AC-3, Z15 · в: учёт не шлёт сообщений.
#[test]
fn points_without_a_record_or_a_message_are_equal() {
    let copy = "decision key=PREPARE:D:B:X1:1 lost=0 delay=1 copy=2\n";
    let run = |line: &str| case(&[X1, copy, line, SILENT]).run().1;
    let second = |point| run(&format!("fault stop=B event=2 point={point} for=3\n"));
    let first = second(1);
    assert_eq!(stops(&first), [(3, Party::B, Point::Nothing)]);
    for point in 2..=4 {
        assert_eq!(without_stop(&second(point)), without_stop(&first));
    }
    let last = second(5);
    let step = last.iter().find(|step| step.stop.is_some()).unwrap();
    assert_eq!(sent(step), ["PREPARED:B:D:X1:2@4"]);

    let evidence = |point| run(&format!("fault stop=D record=3 point={point} for=3\n"));
    assert_eq!(stops(&evidence(5)), [(3, Party::D, Point::Sent)]);
    assert_eq!(without_stop(&evidence(5)), without_stop(&evidence(4)));

    // Ответ без записи уходит в точке 5 и при пустом журнале.
    let late = X1.replace("tick=0", "tick=9");
    let stale = "request tick=0 method=REQUEST key=Q1 X=X1 m=25 map=4 auth=1 fee=0 fee_base=0\n";
    let line = "fault stop=D event=1 point=5 for=3\n";
    let steps = case(&[&late, stale, line, SILENT]).run().1;
    let step = steps.iter().find(|step| step.stop.is_some()).unwrap();
    assert_eq!((step.record, sent(step).len()), (None, 1));
}

/// AC-1, R-2: принятую в точке 4 высоту среда больше не подаёт.
#[test]
fn a_height_recorded_at_the_stop_is_not_repeated() {
    let line = |point| format!("fault stop=D record=3 point={point} for=3\n");
    let closed = "fault channel=B:D from=0 to=60\n";
    let (leader, steps, _) = deadline(&[&line(4), closed]).run();
    assert_eq!(heights(&steps), [(40, 51)]);
    assert_eq!(outcome(&leader).0, Outcome::Abort);

    // В Y1 к такту 10 у D четыре записи, высота — пятая.
    for (point, second) in [(3, 41), (4, 42)] {
        let line = format!("fault stop=D record=5 point={point} for=3\n");
        let mut case = case(&[X1, &line, SILENT]);
        case.height = "Y1";
        assert_eq!(heights(&case.run().1)[..2], [(10, 41), (20, second)]);
    }
}

/// AC-2.
#[test]
fn a_standing_role_loses_its_messages_and_its_queue() {
    let line = "fault stop=D event=2 point=1 for=9\n";
    let mut case = case(&[X1, line, SILENT]);
    case.height = "Y1";
    let mut leader = case.leader();
    while advance(&mut leader).stop.is_none() {}
    let names = |leader: &Leader| -> Vec<_> {
        let now = leader.medium.leader.read().unwrap();
        let own = |event: &Event| event.target() == Party::D;
        let own = now.queue.events().filter(|(_, q)| own(&q.event));
        own.map(|(tick, q)| (tick.0.get(), q.event.name()))
            .collect()
    };
    // Осталось второе PREPARED, повтор с такта 26 удалён.
    let expected = [(3, "PREPARED"), (10, "HEIGHT"), (12, "RESTART")];
    assert_eq!(names(&leader), expected);
    let step = advance(&mut leader);
    assert_eq!((tick(&step), step.event.name()), (3, "PREPARED"));
    assert!(step.record.is_none() && step.sent.is_empty());
    assert!(step.stop.is_none() && step.halt.is_none());
    assert_eq!(positions(&leader), [1, 1, 1]);
}

/// AC-2: проверка итога стоит в очереди, когда D останавливается на втором учёте того же такта.
#[test]
fn a_stop_removes_the_checks_of_the_decider_only() {
    let mut leader = case(&[X1, "fault stop=D event=3 point=1 for=9\n", SILENT]).leader();
    while advance(&mut leader).stop.is_none() {}
    let now = leader.medium.leader.read().unwrap();
    let names: Vec<_> = now.queue.events().map(|(_, q)| q.event.name()).collect();
    assert_eq!(names, ["RESTART", "TIMER", "TIMER", "TIMER"]);
}

/// AC-3, Z15 · а.
#[test]
fn a_height_stopped_before_the_boundary_comes_every_tick() {
    let faults = [
        "fault stop=D record=3 point=2 for=3\n",
        "fault channel=B:D from=0 to=60\n",
    ];
    let (leader, steps, end) = deadline(&faults).run();
    assert_eq!(heights(&steps), [(40, 51), (41, 51), (42, 51), (43, 51)]);
    assert_eq!(end, End::Rest);
    // A и B: подготовка и применение. D: привязка, учёт A, высота, итог.
    assert_eq!(outcome(&leader), (Outcome::Abort, [100, 7], [2, 2, 4]));
}

/// AC-3, Z15 · б.
#[test]
fn a_returned_decider_checks_the_outcome_on_the_same_tick() {
    let line = "fault stop=D record=3 point=4 for=6\n";
    let (leader, steps, _) = case(&[X1, line, SILENT]).run();
    let result = steps
        .iter()
        .find(|step| step.record == Some(RecordKind::Result))
        .unwrap();
    assert_eq!((tick(result), result.event.name()), (9, "CHECK"));
    assert_eq!(result.cause, Some(at(&steps, Party::D, "RESTART").number));
    assert_eq!(outcome(&leader), (Outcome::Commit, [75, 32], [2, 2, 4]));
}

/// AC-3, Z15 · г: оба запроса приходят на такт возврата 11, первый отправлен до остановки.
#[test]
fn on_the_return_tick_the_smaller_number_is_lost() {
    let row = |tick, n| {
        format!(
            "request tick={tick} method=STATUS key=S{n} X=X1 m=- map=5 auth=1 fee=- fee_base=-\n"
        )
    };
    let late = |n, delay| format!("decision key=STATUS:K:D:X1:{n} lost=0 delay={delay} copy=-\n");
    let line = "fault stop=D event=1 point=1 for=10\n";
    let rows = [row(0, 1), row(5, 2), late(1, 11), late(2, 6)].concat();
    let (_, steps, _) = case(&[X1, &rows, line, SILENT]).run();
    let stop = steps.iter().find(|step| step.stop.is_some()).unwrap();
    let on_return: Vec<_> = steps
        .iter()
        .filter(|step| tick(step) == 11)
        .map(|step| (step.event.name(), step.record))
        .collect();
    let read = Some(RecordKind::Read);
    let expected = [("STATUS", None), ("RESTART", None), ("STATUS", read)];
    assert_eq!(on_return, expected);
    let back = at(&steps, Party::D, "RESTART");
    assert_eq!(back.cause, Some(stop.number));
    // До остановки поставлены пять событий: op, две строки, первый запрос статуса и REQUEST.
    // У K есть повтор — шестой номер.
    assert_eq!(back.order, 7);
}

/// AC-4, Z05 · а, б и в.
#[test]
fn a_closed_channel_loses_what_is_sent_before_its_end() {
    let abort = (Outcome::Abort, [100, 7]);
    let commit = (Outcome::Commit, [75, 32]);
    for (since, until, expected) in [
        (0, 60, abort),
        (0, 27, commit),
        (0, 28, abort),
        // Первая отправка — на такте 2.
        (2, 28, abort),
        (3, 28, commit),
    ] {
        let line = format!("fault channel=B:D from={since} to={until}\n");
        let (leader, steps, end) = deadline(&[&line]).run();
        let (outcome, free, _) = outcome(&leader);
        assert_eq!((outcome, free), expected, "{since}..{until}");
        assert_eq!(end, End::Rest);
        let abort = expected.0 == Outcome::Abort;
        assert_eq!(all_sent(&steps).iter().any(|s| s.contains("ABORT")), abort);
    }
}

/// AC-4: судьба взята, но ни первой, ни второй копии нет. Обратный канал открыт.
#[test]
fn a_closed_channel_loses_both_copies() {
    let copy = "decision key=PREPARED:B:D:X1:1 lost=0 delay=1 copy=3\n";
    let line = "fault channel=B:D from=2 to=3\n";
    let (_, steps, _) = case(&[X1, copy, line, SILENT]).run();
    let sent = &at(&steps, Party::B, "PREPARE").sent[0];
    assert_eq!((sent.first, sent.second), (None, None));
    assert_eq!((sent.fate.lost, sent.fate.copy), (false, Some(3)));
    let arrived = steps.iter().filter(|step| step.event.name() == "PREPARED");
    assert!(
        arrived
            .clone()
            .all(|step| tick(step) == 3 || tick(step) > 26)
    );
    assert_eq!(at(&steps, Party::B, "PREPARE").event.x(), Some(&x("X1")));
}

/// AC-5: оба PREPARED пришли, пока кворума нет.
#[test]
fn without_a_quorum_the_decider_writes_nothing() {
    let line = "fault quorum=D from=3 to=10\n";
    let (leader, steps, end) = case(&[X1, line, SILENT]).run();
    let d = |step: &&Step| step.event.target() == Party::D && (3..10).contains(&tick(step));
    let lost: Vec<_> = steps
        .iter()
        .filter(d)
        .map(|s| (s.event.name(), s.record))
        .collect();
    let expected = [
        ("QUORUM_DOWN", None),
        ("PREPARED", None),
        ("PREPARED", None),
    ];
    assert_eq!(lost, expected);
    let again = ["PREPARE:D:A:X1:2@11", "PREPARE:D:B:X1:2@11"];
    assert_eq!(
        named(&steps, "QUORUM_UP"),
        [(10, again.map(str::to_owned).to_vec())]
    );
    assert_eq!(end, End::Rest);
    assert_eq!(outcome(&leader), (Outcome::Commit, [75, 32], [2, 2, 4]));
}

/// AC-5: возврат внутри потери, конец потери внутри остановки и две пересекающиеся потери.
#[test]
fn the_restart_waits_for_both_the_role_and_the_quorum() {
    let quorum = |from, to| format!("fault quorum=D from={from} to={to}\n");
    let stop = |event, point, duration| {
        format!("fault stop=D event={event} point={point} for={duration}\n")
    };
    let sends = |steps: &[Step], event| -> Vec<_> {
        let all = named(steps, event).into_iter();
        all.map(|(tick, sent)| (tick, sent.len())).collect()
    };
    let run = |a: String, b: String| case(&[X1, &a, &b, SILENT]).run();

    // Остановка на такте 3, возврат на такте 7.
    let (_, steps, _) = run(stop(2, 1, 4), quorum(5, 20));
    assert_eq!(sends(&steps, "RESTART"), [(7, 0)]);
    assert_eq!(sends(&steps, "QUORUM_UP"), [(20, 2)]);

    // Остановка на такте 1, возврат на такте 11.
    let (_, steps, _) = run(stop(1, 4, 10), quorum(2, 6));
    assert_eq!(sends(&steps, "QUORUM_UP"), [(6, 0)]);
    assert_eq!(sends(&steps, "RESTART"), [(11, 2)]);

    for (a, b) in [((3, 10), (5, 20)), ((3, 20), (5, 10))] {
        let (leader, steps, _) = run(quorum(a.0, a.1), quorum(b.0, b.1));
        assert_eq!(sends(&steps, "QUORUM_UP"), [(10, 0), (20, 2)]);
        assert_eq!(outcome(&leader), (Outcome::Commit, [75, 32], [2, 2, 4]));
    }
}

/// AC-6, Z15 · и: запрос подготовки приходит к A через два такта после подачи.
#[test]
fn roles_do_not_stop_from_tick_400() {
    for height in ["none", "Y1"] {
        for at in ["event=1", "record=1"] {
            for (arrives, expected) in [(399, 1), (400, 0), (410, 0)] {
                let op = X1.replace("tick=0", &format!("tick={}", arrives - 2));
                let op = op.replace("T=50", "T=99");
                let line = format!("fault stop=A {at} point=1 for=1\n");
                let mut case = case(&[&op, &line, SILENT]);
                case.height = height;
                let (_, steps, _) = case.run();
                assert_eq!(tick(self::at(&steps, Party::A, "PREPARE")), arrives);
                assert_eq!(stops(&steps).len(), expected, "{height} {at} {arrives}");
            }
        }
    }
}

/// AC-7: сообщение, повтор, проверка и вопрос K у роли с неизвестной границей.
#[test]
fn a_role_with_an_unknown_boundary_is_silent() {
    let unknown = Some(Halt::Medium(medium::Error::Unknown));
    let silent = |leader: &mut Leader, party, expected: &[&str]| {
        let mut steps = Vec::new();
        while leader.end().unwrap().is_none() && steps.len() < 200 {
            steps.push(advance(leader));
        }
        let own: Vec<_> = steps.iter().filter(|s| s.event.target() == party).collect();
        assert_eq!(own[0].halt, unknown);
        assert!(own[1..].iter().all(|step| step.halt.is_none()));
        assert!(
            own.iter()
                .all(|s| s.record.is_none() && s.sent.is_empty() && s.stop.is_none())
        );
        let names: BTreeSet<_> = own.iter().map(|step| step.event.name()).collect();
        assert!(
            expected.iter().all(|name| names.contains(name)),
            "{names:?}"
        );
    };
    // Остановка по входу у такой роли тоже не действует.
    let line = "fault stop=A event=2 point=4 for=1\n";
    let mut leader = case(&[X1, line, SILENT]).leader();
    while advance(&mut leader).event.target() != Party::A {}
    leader.medium.a.lose_boundary();
    put(
        &mut leader,
        message(Party::K, Party::A, Message::Ask(x("X1"))),
    );
    silent(&mut leader, Party::A, &["ASK", "COMMIT", "TIMER"]);

    let status = "request tick=9 method=STATUS key=S1 X=X1 m=- map=5 auth=1 fee=- fee_base=-\n";
    let mut leader = case(&[X1, status, SILENT]).leader();
    while advance(&mut leader).record != Some(RecordKind::Evidence) {}
    leader.medium.d.lose_boundary();
    silent(
        &mut leader,
        Party::D,
        &["PREPARED", "CHECK", "STATUS", "TIMER"],
    );
}

/// AC-7: роль потеряла границу, пока стояла или была без кворума.
#[test]
fn there_is_no_restart_without_a_boundary() {
    for (line, event) in [
        ("fault stop=D event=2 point=1 for=5\n", "RESTART"),
        ("fault quorum=D from=3 to=8\n", "QUORUM_UP"),
    ] {
        let mut leader = case(&[X1, line, SILENT]).leader();
        while tick(&advance(&mut leader)) < 3 {}
        leader.medium.d.lose_boundary();
        let step = loop {
            let step = advance(&mut leader);
            if step.event.name() == event {
                break step;
            }
        };
        assert_eq!(step.halt, Some(Halt::Medium(medium::Error::Unknown)));
        assert!(step.sent.is_empty());
        let now = leader.medium.leader.read().unwrap();
        let mut put = now.queue.events();
        assert!(put.all(|(_, queued)| queued.cause != Some(step.number)));
    }
}

/// AC-8: PREPARED от B пропало, «Перезапуск» не считают: третье событие D — проверка на такте 7.
#[test]
fn lost_events_and_restarts_are_not_counted() {
    let lines = [
        "fault stop=D event=2 point=1 for=4\n",
        "fault stop=D event=3 point=1 for=1\n",
    ];
    let (leader, steps, _) = case(&[X1, lines[0], lines[1], SILENT]).run();
    let expected = [(3, Party::D, Point::Nothing), (7, Party::D, Point::Nothing)];
    assert_eq!(stops(&steps), expected);
    let second = steps.iter().filter(|s| s.stop.is_some()).nth(1).unwrap();
    assert_eq!(second.event.name(), "CHECK");
    assert_eq!(outcome(&leader).0, Outcome::Commit);
}

/// AC-8.
#[test]
fn a_stop_row_fires_once() {
    let line = "fault stop=D record=2 point=1 for=4\n";
    let (leader, steps, _) = case(&[X1, line, SILENT]).run();
    assert_eq!(stops(&steps), [(3, Party::D, Point::Nothing)]);
    assert_eq!(outcome(&leader), (Outcome::Commit, [75, 32], [2, 2, 4]));
}

/// AC-8: PREPARED от A — второе событие D и его вторая запись.
#[test]
fn the_first_of_two_rows_on_one_event_wins() {
    let by_event = "fault stop=D event=2 point=1 for=4\n";
    let other = "fault stop=D event=2 point=4 for=9\n";
    let by_record = "fault stop=D record=2 point=4 for=9\n";
    for (first, second, point, back) in [
        (by_event, other, Point::Nothing, 7),
        (other, by_event, Point::Committed, 12),
        (by_record, by_event, Point::Committed, 12),
    ] {
        let (_, steps, _) = case(&[X1, first, second, SILENT]).run();
        assert_eq!(stops(&steps), [(3, Party::D, point)]);
        assert_eq!(tick(at(&steps, Party::D, "RESTART")), back);
    }
}

/// AC-9: итог D — четвёртая запись на такте 3.
#[test]
fn point_five_sends_the_named_message_or_the_first() {
    let line = "fault stop=D record=4 point=5 for=5\n";
    for (named_key, sends, after) in [
        (
            "COMMIT:D:B:X1:1",
            "COMMIT:D:B:X1:1@4",
            ["COMMIT:D:A:X1:1@9", "COMMIT:D:B:X1:2@9"],
        ),
        (
            "COMMIT:D:B:X1:2",
            "COMMIT:D:A:X1:1@4",
            ["COMMIT:D:A:X1:2@9", "COMMIT:D:B:X1:1@9"],
        ),
        (
            "COMMIT:D:B:X2:1",
            "COMMIT:D:A:X1:1@4",
            ["COMMIT:D:A:X1:2@9", "COMMIT:D:B:X1:1@9"],
        ),
    ] {
        let control = format!("control silent=K point5={named_key}\n");
        let (leader, steps, _) = case(&[X1, line, &control]).run();
        let stop = steps.iter().find(|step| step.stop.is_some()).unwrap();
        assert_eq!(stop.record, Some(RecordKind::Result));
        assert_eq!(sent(stop), [sends]);
        assert_eq!(
            named(&steps, "RESTART"),
            [(8, after.map(str::to_owned).to_vec())]
        );
        assert_eq!(outcome(&leader), (Outcome::Commit, [75, 32], [2, 2, 4]));
    }
}

/// AC-9: шаг привязки шлёт три сообщения, уходит одно, генератор даёт четыре ответа.
#[test]
fn an_unsent_message_takes_nothing_from_the_generator() {
    for (point, answers) in [(4, 0), (5, 4)] {
        let line = format!("fault stop=D event=1 point={point} for=5\n");
        let mut case = case(&[X1, &line, SILENT]);
        case.head = "profile=M1 queue=Y1 seed=1";
        let mut leader = Leader::new(&case.input(), Mode::Draw).unwrap();
        let count = |leader: &Leader| leader.medium.leader.read().unwrap().fates.answers();
        let (before, step) = loop {
            let before = count(&leader);
            let step = advance(&mut leader);
            if step.stop.is_some() {
                break (before, step);
            }
        };
        assert_eq!(count(&leader) - before, answers);
        assert_eq!(step.sent.len() as u64, answers / 4);
    }
}

/// AC-10: X2 привязана на такте 1, X1 — на такте 2, D стоит до такта 7.
#[test]
fn a_returned_decider_goes_by_binding_order() {
    let ops = [
        "op X=X1 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=1\n",
        "op X=X2 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=0\n",
    ];
    // После возврата все четыре запроса подготовки потеряны.
    let lost = ["A:X1:1", "A:X2:2", "B:X1:1", "B:X2:2"]
        .map(|key| format!("decision key=PREPARE:D:{key} lost=1 delay=1 copy=-\n"));
    let line = "fault stop=D event=2 point=4 for=5\n";
    let case = case(&[ops[0], ops[1], &lost.concat(), line, SILENT]);
    let mut leader = case.leader();
    let step = loop {
        let step = advance(&mut leader);
        if step.event.name() == "RESTART" {
            break step;
        }
    };
    assert_eq!(tick(&step), 7);
    let expected =
        ["A:X2:2", "B:X2:2", "A:X1:1", "B:X1:1"].map(|key| format!("PREPARE:D:{key}@lost"));
    assert_eq!(sent(&step), expected);
    let put: Vec<_> = leader
        .medium
        .leader
        .read()
        .unwrap()
        .queue
        .events()
        .filter(|(_, queued)| queued.cause == Some(step.number))
        .map(|(tick, q)| (tick.0.get(), q.event.name(), q.event.x().unwrap().clone()))
        .collect();
    let expected = [
        (7, "CHECK", x("X2")),
        (7, "CHECK", x("X1")),
        (32, "TIMER", x("X1")),
        (32, "TIMER", x("X2")),
    ];
    assert_eq!(put, expected);
    let mut steps = Vec::new();
    while leader.end().unwrap().is_none() {
        steps.push(advance(&mut leader));
    }
    let timers = steps
        .iter()
        .filter(|s| s.event.name() == "TIMER" && s.event.target() == Party::D && tick(s) == 32);
    assert!(timers.clone().all(|step| step.sent.len() == 2));
    assert_eq!(timers.count(), 2);
    assert_eq!(leader.end().unwrap(), Some(End::Rest));
    assert_eq!((leader.open().unwrap(), free(&leader)), (vec![], [90, 17]));
}

/// AC-11: у X2 только отказ приёма, у X3 — только чтение.
#[test]
fn a_returned_decider_skips_operations_without_a_binding() {
    let rows = [
        "op X=X2 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=39 replay_key=K2 tick=0\n",
        "op X=X3 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K3 tick=90\n",
        "request tick=0 method=STATUS key=S1 X=X3 m=- map=5 auth=1 fee=- fee_base=-\n",
        "fault stop=D event=4 point=1 for=4\n",
        SILENT,
    ];
    let (leader, steps, end) = case(&[&[X1], &rows[..]].concat()).run();
    let kinds: Vec<_> = records(&steps).into_iter().map(|(_, kind)| kind).collect();
    use RecordKind::*;
    assert_eq!(kinds[..3], [Bind, Deny, Read]);
    assert!(steps.iter().all(|step| step.halt.is_none()));
    let back = at(&steps, Party::D, "RESTART");
    assert_eq!(sent(back), ["PREPARE:D:A:X1:2@8", "PREPARE:D:B:X1:2@8"]);
    assert_eq!((end, leader.open().unwrap()), (End::Rest, vec![]));
}

/// AC-11: A ответила о применении на такте 5, ответы B теряются.
#[test]
fn the_restart_sends_the_outcome_to_both_sides() {
    let lost = |side, n| format!("decision key=APPLIED:{side}:D:X1:{n} lost=1 delay=1 copy=-\n");
    let both = |tick| {
        vec![
            format!("COMMIT:D:A:X1:2@{tick}"),
            format!("COMMIT:D:B:X1:2@{tick}"),
        ]
    };
    let d_timers = |steps: &[Step]| -> Vec<_> {
        let own = |s: &&Step| s.event.target() == Party::D && s.event.name() == "TIMER";
        let own = steps.iter().filter(own);
        own.map(|step| (tick(step), sent(step))).collect()
    };

    // Память цела: следующий повтор только для B.
    let quorum = "fault quorum=D from=10 to=12\n";
    let answers = [lost("B", 1), lost("B", 2)].concat();
    let (_, steps, _) = case(&[X1, &answers, quorum, SILENT]).run();
    assert_eq!(named(&steps, "QUORUM_UP"), [(12, both(13))]);
    let only_b = vec!["COMMIT:D:B:X1:3@27".to_owned()];
    assert_eq!(d_timers(&steps)[0], (26, only_b));

    // Обе ответили: X закрыта, нового повтора нет.
    let (leader, steps, _) = case(&[X1, quorum, SILENT]).run();
    assert_eq!(named(&steps, "QUORUM_UP"), [(12, both(13))]);
    assert_eq!(d_timers(&steps), [(26, vec![])]);
    assert_eq!(leader.open().unwrap(), []);

    // D остановился на повторе такта 26 и забыл ответ A.
    // До него: запрос, два учёта, две проверки итога и ответ A.
    let stop = "fault stop=D event=7 point=1 for=2\n";
    let answers = [lost("A", 2), lost("B", 1), lost("B", 2)].concat();
    let (_, steps, _) = case(&[X1, &answers, stop, SILENT]).run();
    assert_eq!(named(&steps, "RESTART"), [(28, both(29))]);
    let again = vec![
        "COMMIT:D:A:X1:3@54".to_owned(),
        "COMMIT:D:B:X1:3@54".to_owned(),
    ];
    assert_eq!(d_timers(&steps)[1], (53, again));
}

/// AC-13: новый ведущий получает журналы и ячейку, память ролей собирает сам.
/// До первого ответа о применении набор ответивших пуст, поэтому шаги обязаны совпасть все.
#[test]
fn the_boundary_carries_the_faults() {
    let lines = [
        "fault stop=D event=2 point=1 for=9\n",
        "fault stop=A record=2 point=5 for=4\n",
        // Вторая попытка той же записи: сработавшую строку помнит только граница.
        "fault stop=B record=1 point=3 for=2\n",
        "fault stop=D event=2 point=1 for=9\n",
        "fault quorum=D from=14 to=30\n",
        "fault quorum=D from=20 to=40\n",
    ];
    let case = case(&[&[X1], &lines[..], &[SILENT]].concat());
    let (_, whole, _) = case.run();
    let text = |steps: &[Step]| -> Vec<_> { steps.iter().map(|s| format!("{s:?}")).collect() };
    let answered = whole.iter().position(|s| s.event.name() == "APPLIED");
    let cuts = answered.unwrap();
    assert!(whole[..cuts].iter().any(|s| s.event.name() == "QUORUM_UP"));
    assert_eq!(stops(&whole).len(), 3);
    for cut in 0..=cuts {
        let mut old = case.leader();
        for _ in 0..cut {
            advance(&mut old);
        }
        let (_, rest, _) = finish(rebuilt(&case.input(), Mode::Replay, &old));
        assert_eq!(text(&rest), text(&whole[cut..]), "cut {cut}");
    }
}

/// Нарушение видно и тогда, когда на это событие назначена остановка.
#[test]
fn a_cell_wins_over_a_planned_stop() {
    let line = "fault stop=A event=1 point=1 for=3\n";
    let mut leader = case(&[X1, line, SILENT]).leader();
    put(&mut leader, stray_commit(Party::A));
    advance(&mut leader);
    let step = advance(&mut leader);
    assert_eq!(step.event.name(), "COMMIT");
    assert_eq!(step.halt, Some(Halt::Ledger(Stop::Contradiction)));
    assert_eq!(step.stop, None);
    let mut later = (0..40).map(|_| advance(&mut leader));
    assert!(later.all(|step| step.event.name() != "RESTART"));
}

/// R-4: всё, что роль знает после возврата, взято из журнала.
#[test]
fn a_returned_role_takes_its_state_from_the_journal() {
    let case = case(&[X1, "fault stop=D record=3 point=4 for=6\n", SILENT]);
    let mut leader = case.leader();
    while advance(&mut leader).stop.is_none() {}
    leader.d.ledger = leader.d.start.clone();
    let mut steps = Vec::new();
    while leader.end().unwrap().is_none() {
        steps.push(advance(&mut leader));
    }
    assert!(steps.iter().all(|step| step.halt.is_none()));
    assert_eq!(outcome(&leader), (Outcome::Commit, [75, 32], [2, 2, 4]));
}

/// R-8: возврат называет дефект принятого префикса, а не потерянную из-за него границу.
#[test]
fn a_defect_of_the_accepted_records_is_named_on_return() {
    let mut leader = case(&[X1, "fault stop=D record=3 point=4 for=6\n", SILENT]).leader();
    while advance(&mut leader).stop.is_none() {}
    let again = journal(&leader.medium.d)[0].clone();
    let journal = &mut leader.medium.d;
    journal.write_until(again, Point::Committed).unwrap();
    let step = loop {
        let step = advance(&mut leader);
        if step.event.name() == "RESTART" {
            break step;
        }
    };
    let halt = step.halt.unwrap();
    assert!(
        matches!(halt, Halt::Medium(medium::Error::Stop(_))),
        "{halt:?}"
    );
}

/// R-4: ABORT без подготовки — единственная запись A, после возврата она повторяет ответ.
#[test]
fn a_side_with_only_an_abort_repeats_its_answer() {
    let lost = "decision key=PREPARE:D:A:X1:1 lost=1 delay=1 copy=-\n";
    let mut case = case(&[X1, lost, "fault stop=A event=1 point=4 for=3\n", SILENT]);
    case.start = "A=100 B=7 h=40 nocredit=B";
    let (leader, steps, _) = case.run();
    // Отказ B учтён на такте 3, ABORT приходит на такте 4.
    assert_eq!(stops(&steps), [(4, Party::A, Point::Committed)]);
    let answer = vec!["APPLIED:A:D:X1:1@8".to_owned()];
    assert_eq!(named(&steps, "RESTART"), [(7, answer)]);
    assert_eq!(outcome(&leader), (Outcome::Abort, [100, 7], [1, 2, 3]));
}

/// AC-9: без имени в `control` первой идёт сторона A, куда бы ни шли деньги.
#[test]
fn the_first_message_of_point_five_goes_by_step_order() {
    let back = "op X=X1 from=B to=A m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n";
    let line = "fault stop=D record=4 point=5 for=5\n";
    for op in [back, X1] {
        let (_, steps, _) = case(&[op, line, SILENT]).run();
        let stop = steps.iter().find(|step| step.stop.is_some()).unwrap();
        assert_eq!(sent(stop), ["COMMIT:D:A:X1:1@4"]);
    }
}

/// AC-1: в точке 1 хвоста нет, в точке 2 он оборван, в точке 3 цел.
#[test]
fn points_one_to_three_leave_their_own_tail() {
    let whole = case(&[X1, SILENT]).run().0;
    let record = journal(&whole.medium.b)[0].clone();
    let whole = medium::Body::Whole(Box::new(record));
    let bodies = [None, Some(medium::Body::Torn), Some(whole)];
    for (point, body) in (1..).zip(bodies) {
        let line = format!("fault stop=B record=1 point={point} for=3\n");
        let mut leader = case(&[X1, &line, SILENT]).leader();
        while advance(&mut leader).stop.is_none() {}
        let mut expected = Journal::default();
        if let Some(body) = body {
            expected.write(body).unwrap();
        }
        assert_eq!(format!("{:?}", leader.medium.b), format!("{expected:?}"));
    }
}

/// R-3: после клетки «Остановка» проверка и повтор D выходят пустыми шагами.
/// Ответ о применении без итога приходит между учётом A и его проверкой.
#[test]
fn a_cell_leaves_the_queue_as_it_is() {
    let late = "decision key=PREPARED:B:D:X1:1 lost=0 delay=9 copy=-\n";
    let mut leader = case(&[X1, late, SILENT]).leader();
    while advance(&mut leader).event.target() != Party::A {}
    let applied = ToDecider::Applied {
        op_id: x("X1"),
        participant: Label::new("A").unwrap(),
        outcome: Outcome::Commit,
    };
    let event = message(Party::A, Party::D, Message::ToDecider(applied));
    let mut boundary = leader.medium.leader.read().unwrap().clone();
    let queued = Queued { cause: None, event };
    boundary.queue.push(at_tick(3), queued).unwrap();
    leader.medium.leader.replace(boundary).unwrap();
    let steps: Vec<_> = (0..12).map(|_| advance(&mut leader)).collect();
    let own = steps.iter().filter(|s| s.event.target() == Party::D);
    let own: Vec<_> = own
        .map(|s| (tick(s), s.event.name(), s.halt.is_some()))
        .collect();
    let expected = [
        (3, "PREPARED", false),
        (3, "APPLIED", true),
        (3, "CHECK", false),
        (11, "PREPARED", false),
        (26, "TIMER", false),
    ];
    assert_eq!(own[..5], expected);
    assert_eq!(positions(&leader)[2], 2);
}

/// Ветви T02 с одной очерёдностью: COMMIT, отказ B и срок.
fn branches() -> [Case; 3] {
    let mut refusal = case(&[X1, SILENT]);
    refusal.start = "A=100 B=7 h=40 nocredit=B";
    let closed = "fault channel=B:D from=0 to=60\n";
    [case(&[X1, B_LATER, SILENT]), refusal, deadline(&[closed])]
}

/// Остановки ролей во всех видах точек и две потери кворума.
const FAULTS: [&str; 5] = [
    "fault stop=D event=2 point=1 for=9\n",
    "fault stop=A record=2 point=5 for=4\n",
    "fault stop=B record=1 point=3 for=2\n",
    "fault quorum=D from=14 to=30\n",
    "fault quorum=D from=20 to=40\n",
];

fn text(value: &impl std::fmt::Debug) -> String {
    format!("{value:?}")
}

/// Номер первого шага, для которого `wanted` верно.
fn first(steps: &[Step], wanted: impl Fn(&Step) -> bool) -> u64 {
    steps.iter().find(|step| wanted(step)).unwrap().number
}

/// Роли, которым шаг на месте `place`, от 1, дал «Перезапуск» после возврата процесса.
fn restarted(steps: &[Step], place: u64) -> Vec<Party> {
    let (done, later) = steps.split_at(place as usize);
    let number = done.last().unwrap().number;
    later
        .iter()
        .take_while(|step| step.event.name() == "RESTART" && step.cause == Some(number))
        .map(|step| step.event.target())
        .collect()
}

const ALL: [Party; 3] = [Party::A, Party::B, Party::D];

/// AC-1: возврат границу не меняет, а кроме носителя ничего не пережило.
#[test]
fn the_return_keeps_the_boundary_and_nothing_else() {
    let mut inputs = vec![(
        case(&[&[X1], &FAULTS[..], &[SILENT]].concat()).input(),
        Mode::Replay,
    )];
    inputs.extend((0..5).map(|seed| (random_faults(seed), Mode::Draw)));
    for (input, mode) in inputs {
        let mut leader = Leader::new(&input, mode).unwrap();
        while leader.end().unwrap().is_none() {
            let before = text(&leader.medium.leader);
            let mut stopped = leader.clone();
            stopped.attempt().unwrap();
            // Память пропала: верной её делает только журнал.
            for role in [Role::A, Role::B, Role::D] {
                let (_, memory) = stopped.own(role);
                memory.ledger = memory.start.clone();
            }
            stopped.return_process();
            assert_eq!(text(&stopped.medium.leader), before);
            assert_eq!(text(&stopped), text(&rebuilt(&input, mode, &stopped)));
            advance(&mut leader);
        }
    }
}

/// AC-2. Исключение — шаг D по X, о применении которой ему уже отвечали.
#[test]
fn the_repeated_step_is_the_same_step() {
    let mut inputs = branches().map(|case| (case.input(), Mode::Replay)).to_vec();
    inputs.extend((0..5).map(|seed| (random_faults(seed), Mode::Draw)));
    let mut without_record = 0;
    for (input, mode) in inputs {
        let (_, whole, _) = finish(Leader::new(&input, mode).unwrap());
        let mut answered = BTreeSet::new();
        for step in &whole {
            let stopped = with_process(input.clone(), &[step.number]);
            let mut leader = Leader::new(&stopped, mode).unwrap();
            let again = (0..step.number)
                .map(|_| advance(&mut leader))
                .last()
                .unwrap();
            let same = |s: &Step| (s.number, s.tick, s.order, s.cause, text(&s.event));
            assert_eq!(same(&again), same(step));
            let x = step.event.x().cloned();
            let decider = step.event.target() == Party::D;
            if step.record.is_none() && !(decider && answered.contains(&x)) {
                assert_eq!(text(&again), text(step));
                without_record += 1;
            }
            if step.event.name() == "APPLIED" {
                answered.insert(x);
            }
        }
    }
    assert!(without_record > 100, "{without_record}");
}

/// AC-2: набор ответивших пропал, а номера ключей — нет.
#[test]
fn the_decider_forgets_who_answered_and_keys_go_on() {
    let case = &branches()[0];
    let (_, whole, _) = case.run();
    let timer = |s: &Step| s.event.name() == "TIMER" && s.event.target() == Party::D;
    let number = first(&whole, timer);
    let step = &whole[number as usize - 1];
    assert_eq!((tick(step), sent(step)), (26, vec![]));
    let (_, steps, _) = case.stopped(&[number]);
    let again = sent(&steps[number as usize - 1]);
    assert_eq!(again, ["COMMIT:D:A:X1:2@27", "COMMIT:D:B:X1:2@27"]);

    let bound = first(&whole, |s| s.record == Some(RecordKind::Bind));
    let (_, steps, _) = case.stopped(&[bound]);
    let restart = sent(&steps[bound as usize + 2]);
    assert_eq!(restart, ["PREPARE:D:A:X1:1@2", "PREPARE:D:B:X1:1@2"]);
}

/// AC-3.
#[test]
fn the_restarts_go_before_the_queue() {
    let case = &branches()[0];
    let (_, whole, _) = case.run();
    let mut overtaken = 0;
    for number in 1..=whole.len() as u64 {
        let input = with_process(case.input(), &[number]);
        let mut leader = Leader::new(&input, Mode::Replay).unwrap();
        let mut steps: Vec<_> = (0..number).map(|_| advance(&mut leader)).collect();
        for _ in ALL {
            let boundary = leader.medium.leader.read().unwrap();
            let free = boundary.queue.clone().skip();
            let same_tick = boundary.queue.events().next();
            overtaken += usize::from(same_tick.is_some_and(|(at, _)| at == boundary.queue.now()));
            let step = advance(&mut leader);
            assert!(steps.iter().all(|earlier| earlier.order < step.order));
            assert_eq!(
                (step.order, step.tick),
                (free, steps[number as usize - 1].tick)
            );
            steps.push(step);
        }
        assert_eq!(restarted(&steps, number), ALL);
        steps.extend(finish(leader).1);
        assert!((1..).zip(&steps).all(|(n, step)| step.number == n));
    }
    assert!(overtaken > 0);
}

/// AC-4, Z05 · д: высота записана до остановки, повтор записи не даёт.
#[test]
fn an_accepted_height_is_not_written_again() {
    let case = &branches()[2];
    let (whole, steps, _) = case.run();
    let number = first(&steps, |s| s.record == Some(RecordKind::Height));
    let (leader, steps, _) = case.stopped(&[number]);
    let height = |record: &&Record| matches!(record.content, Content::Height { .. });
    assert_eq!(
        journal(leader.journals().d).iter().filter(height).count(),
        1
    );
    assert_eq!(heights(&steps), [(40, 51)]);
    assert_eq!(steps[number as usize - 1].record, None);
    assert_eq!(outcome(&leader), outcome(&whole));
}

/// AC-4: каждый вид записи.
#[test]
fn an_accepted_record_of_each_kind_is_not_written_again() {
    use RecordKind::*;
    let rows = [
        X1,
        "op X=X2 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=39 replay_key=K2 tick=0\n",
        "request tick=8 method=REQUEST key=Q1 X=X1 m=25 map=5 auth=1 fee=0 fee_base=0\n",
        "request tick=9 method=STATUS key=S1 X=X1 m=- map=5 auth=1 fee=- fee_base=-\n",
        SILENT,
    ];
    let mut kinds = BTreeSet::new();
    for case in branches().into_iter().chain([case(&rows)]) {
        let (whole, steps, _) = case.run();
        for step in steps.iter().filter(|step| step.record.is_some()) {
            let (leader, again, _) = case.stopped(&[step.number]);
            assert_eq!(positions(&leader), positions(&whole), "{step:?}");
            assert_eq!(again[step.number as usize - 1].record, None);
            kinds.insert(step.record.unwrap().code());
        }
    }
    let every = [
        Bind, Link, Deny, Read, Evidence, Height, Result, Prepare, Refuse, Apply,
    ];
    assert_eq!(kinds, every.iter().map(|kind| kind.code()).collect());
}

/// AC-5, основа Z07 · з.
#[test]
fn an_unknown_leader_boundary_ends_the_run() {
    let mut leader = branches()[0].leader();
    advance(&mut leader);
    leader.attempt().unwrap();
    leader.medium.leader.lose_boundary();
    leader.return_process();
    let unknown = Broken::Leader(medium::Error::Unknown);
    assert_eq!(leader.attempt().err(), Some(unknown));
    let end = leader.run(|step, _| panic!("{step:?}"));
    assert_eq!(end, Err(unknown));
}

/// AC-7: возврат процесса не будит роль раньше срока.
#[test]
fn a_waiting_role_gets_no_restart_from_the_return() {
    let stand = "fault stop=A event=1 point=4 for=20\n";
    let quorum = "fault quorum=D from=4 to=30\n";
    for (line, party, back, others) in [
        (stand, Party::A, 22, [Party::B, Party::D]),
        (quorum, Party::D, 30, [Party::A, Party::B]),
    ] {
        let case = case(&[X1, line, SILENT]);
        let (_, whole, _) = case.run();
        let gone = |s: &Step| s.stop.is_some() || s.event.name() == "QUORUM_DOWN";
        let from = first(&whole, gone);
        // Шаг самой остановки и следующий за ним.
        for number in [from, from + 1] {
            let (leader, steps, end) = case.stopped(&[number]);
            assert_eq!(restarted(&steps, number), others);
            let returned = steps.iter().find(|s| {
                s.event.target() == party && ["RESTART", "QUORUM_UP"].contains(&s.event.name())
            });
            assert_eq!(returned.map(tick), Some(back));
            assert_eq!((outcome(&leader).0, end), (Outcome::Commit, End::Rest));
        }
    }
}

/// AC-7, R-10: клетку «Остановка» помнит граница ведущего, но только с законченного шага.
#[test]
fn a_role_in_a_cell_stays_silent_after_the_return() {
    // Шаг 2 приводит A в клетку, шаг 4 — после неё.
    for number in [2, 4] {
        let input = with_process(case(&[X1, SILENT]).input(), &[number]);
        let mut leader = Leader::new(&input, Mode::Replay).unwrap();
        put(&mut leader, stray_commit(Party::A));
        let steps: Vec<_> = (0..40).map(|_| advance(&mut leader)).collect();
        let cell = Some(Halt::Ledger(Stop::Contradiction));
        assert_eq!(steps[1].halt, cell);
        assert_eq!(restarted(&steps, number), [Party::B, Party::D]);
        let own = steps[2..].iter().filter(|s| s.event.target() == Party::A);
        assert!(own.clone().any(|s| s.event.name() == "PREPARE"));
        assert!(
            own.clone()
                .all(|s| s.record.is_none() && s.sent.is_empty() && s.halt.is_none())
        );
        assert_eq!(positions(&leader)[0], 0);
    }
}

/// AC-8.
#[test]
fn a_process_stop_fires_once_and_may_hit_a_restart() {
    let case = &branches()[0];
    let (_, whole, _) = case.run();
    let (_, once, _) = case.stopped(&[3]);
    let restarts = once.iter().filter(|s| s.event.name() == "RESTART");
    assert_eq!(restarts.count(), 3);
    assert_eq!(text(&case.stopped(&[3, 3]).1), text(&once));
    assert_eq!(
        text(&case.stopped(&[whole.len() as u64 + 1]).1),
        text(&whole)
    );

    // Шаг 5 — «Перезапуск» B после остановки в шаге 3.
    let (leader, steps, _) = case.stopped(&[3, 5]);
    let targets: Vec<_> = steps[3..9]
        .iter()
        .map(|s| (s.event.name(), s.event.target()))
        .collect();
    let again = [Party::A, Party::B, Party::A, Party::B, Party::D];
    assert_eq!(targets[..5], again.map(|party| ("RESTART", party)));
    assert_ne!(targets[5].0, "RESTART");
    assert_eq!(restarted(&steps, 5), ALL);
    assert_eq!(outcome(&leader), (Outcome::Commit, [75, 32], [2, 2, 4]));
}

/// AC-9: розыгрыш, отказы ролей и две остановки процесса.
#[test]
fn random_runs_with_process_stops_close_every_operation_once() {
    let mut outcomes = BTreeSet::new();
    for seed in 0..300 {
        let mut random = SplitMix64::new(seed ^ 0xDEAD);
        let numbers = [random.answer() % 4 + 1, random.answer() % 60 + 1];
        let input = with_process(random_faults(seed), &numbers);
        let (leader, steps, _) = finish(Leader::new(&input, Mode::Draw).unwrap());
        assert!(!restarted(&steps, numbers[0]).is_empty(), "seed {seed}");
        assert!(steps.iter().all(|step| step.halt.is_none()));
        let decided = closed_once(&leader, &input, seed);
        outcomes.extend(decided.iter().map(|outcome| outcome.code()));
    }
    assert_eq!(outcomes.len(), 2);
}

/// AC-10: отметки о прерванной остановке роли нет, а принятая запись есть.
#[test]
fn a_role_stop_on_the_interrupted_step_fires_again() {
    let both = |at, point| format!("fault stop=A {at}=1 point={point} for=3\n");
    let stop = |lines: &str| {
        let case = case(&[X1, lines, SILENT]);
        let number = first(&case.run().1, |s| s.stop.is_some());
        let (leader, steps, _) = case.stopped(&[number]);
        assert_eq!(outcome(&leader), (Outcome::Commit, [75, 32], [2, 2, 4]));
        steps[number as usize - 1].stop
    };
    for number in 1..=5 {
        assert_eq!(stop(&both("event", number)), Some(point(number)));
        let kept = (number < 4).then_some(point(number));
        assert_eq!(stop(&both("record", number)), kept);
    }
    let rows = both("record", 4) + &both("event", 1);
    assert_eq!(stop(&rows), Some(Point::Nothing));
}

/// AC-12.
#[test]
fn the_restarts_come_before_the_end_of_the_run() {
    let mut case = case(&[X1, B_LATER, SILENT]);
    let (_, whole, _) = case.run();
    let last = whole.len() as u64;
    let (_, steps, end) = case.stopped(&[last]);
    assert_eq!((restarted(&steps, last), end), (ALL.to_vec(), End::Rest));

    // На такте 2 выходят обе подготовки, следующие события — на такте 3.
    let number = whole.iter().filter(|step| tick(step) <= 2).count() as u64;
    case.limit = "steps=5000 ticks=2";
    let (_, steps, end) = case.stopped(&[number]);
    // Проверку итога «Перезапуск» D ставит на тот же такт: она ещё выходит.
    let last = steps.last().unwrap();
    assert_eq!((last.number, last.event.name()), (number + 4, "CHECK"));
    assert_eq!((restarted(&steps, number), end), (ALL.to_vec(), End::Limit));

    case.limit = "steps=4 ticks=5000";
    let (_, steps, end) = case.stopped(&[4]);
    assert_eq!((steps.len(), end), (4, End::Limit));
}

/// AC-13: чужой журнал прогон не ломает. Память роли пропала, а высоты Y1 назад не идут.
#[test]
fn an_unknown_journal_at_the_return_stops_only_its_role() {
    let mut case = case(&[X1, "fault channel=B:D from=0 to=90\n", SILENT]);
    case.height = "Y1";
    let (_, whole, _) = case.run();
    let number = first(&whole, |s| s.event.name() == "HEIGHT" && tick(s) == 40);
    let input = with_process(case.input(), &[number]);
    for role in [Role::A, Role::B, Role::D] {
        let mut leader = Leader::new(&input, Mode::Replay).unwrap();
        (1..number).for_each(|_| drop(advance(&mut leader)));
        let (journal, memory) = leader.own(role);
        assert_ne!(text(&memory.ledger), text(&memory.start));
        journal.lose_boundary();
        let mut steps = vec![advance(&mut leader)];
        let memory = leader.memory(role);
        assert_eq!(text(&memory.ledger), text(&memory.start));
        steps.extend((0..60).map(|_| advance(&mut leader)));

        let party = Event::Restart(role).target();
        let own: Vec<_> = steps.iter().filter(|s| s.event.target() == party).collect();
        assert_eq!(own[0].halt, Some(Halt::Medium(medium::Error::Unknown)));
        assert!(own.len() > 1 && own[1..].iter().all(|s| s.halt.is_none()));
        assert!(own.iter().all(|s| s.record.is_none() && s.sent.is_empty()));
        // D назвал ошибку в самом повторном шаге, A и B — на «Перезапуске» после него.
        let others: Vec<_> = ALL.into_iter().filter(|p| *p != party).collect();
        let back = restarted(&steps, 1);
        assert_eq!(
            back,
            if role == Role::D {
                others
            } else {
                ALL.to_vec()
            }
        );
        assert_eq!(leader.decider().results.is_empty(), role == Role::D);
        let heights: Vec<_> = heights(&steps).into_iter().map(|(_, h)| h).collect();
        assert!(heights.len() > 2 && heights.is_sorted(), "{heights:?}");
    }
}
