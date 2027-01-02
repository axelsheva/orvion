//! Один журнал комитета с байтовыми правами против отдельных ролей P0 с метками:
//! docs/adr/0009-ledger-identity.md#committee.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use types::{
    Answer, Code, Expiry, Height, Ids, Intent, IntentFields, Kind, Label, MAX, Marks, Mode, Number,
    OpId, Outcome, Priority, Profile, Reason, Request, Version,
};

use crate::decision;
use crate::intake::{self, Settings};
use crate::message::{FromDecider, Step, ToDecider, ToParticipant};
use crate::participant;
use crate::record::{Balances, Basis, Content, Hold, Record, Verdict};
use crate::state::{Key, Ledger, Participant, Role, Stop};

/// Права сценария: имя, комитет в P1, свободный остаток, принимает ли зачисления.
/// Права `Z` в комитете нет совсем: в P0 это роль с нулём.
const RIGHTS: [(&str, &str, Option<u64>, bool); 6] = [
    ("A1", "KA", Some(10_000), true),
    ("A2", "KA", Some(3_000), true),
    ("B1", "KB", Some(700), true),
    ("B2", "KB", Some(0), true),
    ("B3", "KB", Some(MAX - 10), true),
    ("C", "KB", Some(5), false),
];
const ABSENT: (&str, &str) = ("Z", "KB");

/// Имена сценария в типах набора.
pub(crate) trait Names: Ids {
    fn right(name: &str) -> Self::Right;
    fn op(name: &str) -> Self::Op;
    fn replay(name: &str) -> Self::ReplayKey;
    fn request(name: &str) -> Self::RequestId;
    fn homes() -> Self::Homes;
}

impl Names for Marks {
    fn right(name: &str) -> Label {
        label(name)
    }
    fn op(name: &str) -> OpId {
        OpId(label(name))
    }
    fn replay(name: &str) -> Label {
        label(name)
    }
    fn request(name: &str) -> Label {
        label(name)
    }
    fn homes() {}
}

/// Байты P1 без `format`: массивы 32 и 65 байт.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Bytes;

impl Ids for Bytes {
    type Right = [u8; 32];
    type Op = [u8; 65];
    type ReplayKey = [u8; 32];
    type RequestId = [u8; 65];
    type Homes = BTreeMap<[u8; 32], Label>;

    fn home(homes: &Self::Homes, right: &[u8; 32]) -> Label {
        homes[right].clone()
    }
}

/// Порядок байтов обратен порядку имён: ответы от порядка не зависят.
pub(crate) fn bytes<const N: usize>(name: &str) -> [u8; N] {
    let mut bytes = [0xff; N];
    for (byte, letter) in bytes.iter_mut().zip(name.bytes()) {
        *byte = !letter;
    }
    bytes
}

impl Names for Bytes {
    fn right(name: &str) -> [u8; 32] {
        bytes(name)
    }
    fn op(name: &str) -> [u8; 65] {
        bytes(name)
    }
    fn replay(name: &str) -> [u8; 32] {
        bytes(name)
    }
    fn request(name: &str) -> [u8; 65] {
        bytes(name)
    }
    fn homes() -> Self::Homes {
        RIGHTS
            .iter()
            .map(|&(right, home, ..)| (right, home))
            .chain([ABSENT])
            .map(|(right, home)| (bytes(right), label(home)))
            .collect()
    }
}

pub(crate) fn label(name: &str) -> Label {
    Label::new(name).unwrap()
}

pub(crate) fn number(value: u64) -> Number {
    Number::new(value).unwrap()
}

pub(crate) fn height(value: u64) -> Height {
    Height(number(value))
}

pub(crate) fn amount(units: u64) -> types::Amount {
    types::Amount::new(Profile::M3, units).unwrap()
}

pub(crate) fn settings<I: Names>() -> Settings<I> {
    Settings {
        chain_id: label("N"),
        intent_v: Version::new(1).unwrap(),
        protection_v: Version::new(1).unwrap(),
        map: number(5),
        rules_v: Version::new(1).unwrap(),
        epoch: number(2),
        homes: I::homes(),
    }
}

#[derive(Clone, Copy)]
enum Input {
    /// R, X, от кого, кому, сколько, `replay_key`, срок.
    Submit(
        &'static str,
        &'static str,
        &'static str,
        &'static str,
        u64,
        &'static str,
        u64,
    ),
    /// R, X.
    Status(&'static str, &'static str),
    Height(u64),
    /// Итоги не проверяют: X остаются открытыми.
    Pause,
    Flow,
    /// Получатель X не получает запрос подготовки.
    Lose(&'static str),
    /// Истекло местное время по X у обеих сторон.
    Timeout(&'static str),
    /// Перезапуск: X повторяют обе стороны и D.
    Restart(&'static str),
}

use Input::{Flow, Height as At, Lose, Pause, Restart, Status, Submit, Timeout};

const SCRIPT: &[Input] = &[
    Submit("R1", "X1", "A1", "B1", 2500, "K1", 50),
    Status("S1", "X1"),
    Status("S2", "X2"),
    // Тот же `replay_key` у другого права не занят.
    Submit("R2", "X2", "A2", "B2", 1000, "K1", 50),
    // У того же права занят.
    Submit("R3", "X3", "A1", "B2", 10, "K1", 50),
    // Свободного у A1 не хватает, а вместе с A2 хватило бы: права не складывают.
    Submit("R4", "X4", "A1", "B1", 9000, "K4", 50),
    // Отправитель в KB, получатель в комитете D.
    Submit("R5", "X5", "B1", "A2", 100, "K1", 50),
    // Права Z нет: списать нечего, а зачисление его создаёт.
    Submit("R6", "X6", "Z", "A1", 1, "K6", 50),
    // Отмена зачисления праву без записей его не создаёт.
    Submit("R14", "X14", "A2", "Z", 50_000, "K14", 50),
    Submit("R7", "X7", "A2", "Z", 40, "K7", 50),
    Submit("R8", "X8", "Z", "A1", 12, "K8", 50),
    // Получатель не принимает зачисления и получатель на пределе.
    Submit("R9", "X9", "A1", "C", 1, "K9", 50),
    Submit("R10", "X10", "A1", "B3", 11, "K10", 50),
    // Несколько открытых X сразу: ожидания одного получателя и резервы одного отправителя.
    Pause,
    Submit("R17", "X17", "A2", "B1", 1500, "K17", 50),
    // Ожидание у B1 не занимает предел B3: первая проходит, вторая уже нет.
    Submit("R15", "X15", "A1", "B3", 6, "K15", 50),
    Submit("R16", "X16", "A2", "B3", 6, "K16", 50),
    Submit("R18", "X18", "A2", "B1", 600, "K18", 50),
    // Резервы A2 не делают отказ A1 конфликтом.
    Submit("R20", "X20", "A1", "B1", 8000, "K20", 50),
    Timeout("X17"),
    Restart("X17"),
    // Получатель молчит, и срок проходит.
    Lose("X19"),
    Submit("R19", "X19", "A1", "B1", 5, "K19", 41),
    At(42),
    Timeout("X19"),
    Restart("X19"),
    Flow,
    // Повтор R с тем же и с другим содержанием, второй R той же X.
    Submit("R1", "X1", "A1", "B1", 2500, "K1", 50),
    Submit("R1", "X1", "A1", "B1", 2501, "K1", 50),
    Submit("R11", "X1", "A1", "B1", 2500, "K1", 50),
    At(45),
    Submit("R12", "X12", "A1", "B1", 5, "K12", 44),
    Status("S3", "X12"),
    Status("S4", "X1"),
    Status("S6", "X4"),
    At(60),
    Submit("R13", "X13", "A2", "B1", 7, "K13", 61),
    Status("S5", "X13"),
];

/// Имя по значению: X в ответах обеих схем называют одинаково.
fn named<I: Names>(op: &I::Op) -> &'static str {
    submitted().find(|x| I::op(x) == *op).unwrap()
}

/// X сценария в порядке подачи. Порядок ключей у наборов разный, поэтому по нему не идут.
fn submitted() -> impl Iterator<Item = &'static str> {
    SCRIPT.iter().filter_map(|input| match *input {
        Submit(_, x, ..) => Some(x),
        _ => None,
    })
}

/// То, что видно снаружи: ответы клиенту, ответы участников и итоги. Без позиций журналов:
/// в комитете `seq` общий, поэтому позиция другая.
#[derive(Debug, Default, PartialEq)]
struct Seen {
    client: Vec<(Answer, Option<Height>)>,
    /// X, сторона, ответ.
    participants: Vec<(&'static str, &'static str, Said)>,
    results: BTreeMap<&'static str, (Outcome, Option<&'static str>, Height)>,
    rights: BTreeMap<&'static str, (Balances, BTreeSet<&'static str>)>,
}

#[derive(Debug, PartialEq)]
enum Said {
    Verdict(Verdict),
    Applied(Outcome),
    Asked,
}

struct Net<I: Names> {
    journals: BTreeMap<Label, Ledger<I>>,
    records: BTreeMap<Label, Vec<Record<I>>>,
    decider: Label,
    /// Журнал, который ведёт право.
    holder: fn(&str) -> Label,
    held: bool,
    lost: BTreeSet<&'static str>,
    seen: Seen,
}

enum Message<I: Ids> {
    To(Label, ToParticipant<I>),
    Back(ToDecider<I>),
}

fn side(members: &[Label], member: &Label) -> &'static str {
    if members[0] == *member {
        "отправитель"
    } else {
        "получатель"
    }
}

impl<I: Names> Net<I> {
    fn accept(&mut self, owner: &Label, content: Content<I>) {
        let ledger = self.journals.remove(owner).unwrap();
        let record = ledger.propose(content).unwrap();
        self.records
            .entry(owner.clone())
            .or_default()
            .push(record.clone());
        let (ledger, reply) = ledger.accept(record).unwrap();
        // Ответы участников видны в сообщениях, здесь только ответы D клиенту.
        if let Some(reply) = reply.filter(|reply| {
            !matches!(
                reply.answer,
                Answer::Prepared | Answer::Refused(_) | Answer::Applied(_)
            )
        }) {
            let read = reply.read.map(|(_, height)| height);
            self.seen.client.push((reply.answer, read));
        }
        self.journals.insert(owner.clone(), ledger);
    }

    fn decided(&mut self, step: Step<FromDecider<I>, I>, queue: &mut VecDeque<Message<I>>) {
        if let Some(content) = step.record {
            let decider = self.decider.clone();
            self.accept(&decider, content);
        }
        for message in step.send {
            match message {
                FromDecider::Participant { to, message } => {
                    queue.push_back(Message::To(to, message));
                }
                FromDecider::Reply(reply) => {
                    let read = reply.read.map(|(_, height)| height);
                    self.seen.client.push((reply.answer, read));
                }
                FromDecider::StaleMap { .. } => panic!("карта не менялась"),
            }
        }
    }

    fn deliver(&mut self, mut queue: VecDeque<Message<I>>) {
        let settings = settings::<I>();
        while let Some(message) = queue.pop_front() {
            match message {
                Message::To(to, message) => {
                    if let ToParticipant::Prepare(binding) = &message
                        && self.lost.contains(named::<I>(&binding.op_id))
                        && side(binding.members.as_slice(), &to) == "получатель"
                    {
                        continue;
                    }
                    let event = participant::Event::Message(message);
                    let step = participant::step(&self.journals[&to], event).unwrap();
                    if let Some(content) = step.record {
                        self.accept(&to, content);
                    }
                    queue.extend(step.send.into_iter().map(Message::Back));
                }
                Message::Back(message) => {
                    let (op_id, participant, said) = match &message {
                        ToDecider::Evidence {
                            op_id,
                            participant,
                            verdict,
                        } => (op_id, participant, Said::Verdict(*verdict)),
                        ToDecider::Applied {
                            op_id,
                            participant,
                            outcome,
                        } => (op_id, participant, Said::Applied(*outcome)),
                        ToDecider::AskOutcome { op_id, participant } => {
                            (op_id, participant, Said::Asked)
                        }
                    };
                    let decider = intake::decider(&self.journals[&self.decider]).unwrap();
                    let members = decider.bindings[op_id].members.as_slice();
                    let side = side(members, participant);
                    self.seen.participants.push((named::<I>(op_id), side, said));
                    let event = decision::Event::Message(message);
                    let step = decision::step(&self.journals[&self.decider], &settings, event);
                    self.decided(step.unwrap(), &mut queue);
                }
            }
        }
    }

    fn run(mut self) -> Self {
        let settings = settings::<I>();
        let chain = label("N");
        for &input in SCRIPT {
            let mut queue = VecDeque::new();
            let ledger = &self.journals[&self.decider];
            let step = match input {
                Submit(r, x, from, to, m, key, expiry) => {
                    let intent = intent::<I>(from, to, m, key, expiry);
                    let request = Request::<I>::submit(
                        chain.clone(),
                        I::right("W"),
                        I::request(r),
                        I::op(x),
                        intent,
                        Some(I::right("U")),
                        number(5),
                    )
                    .unwrap();
                    intake::receive(ledger, &settings, &request, amount(14), amount(11))
                }
                Status(r, x) => {
                    let request = Request::<I>::status(
                        chain.clone(),
                        I::right("W"),
                        I::request(r),
                        I::op(x),
                        Expiry::new(height(90)).unwrap(),
                        Some(I::right("U")),
                        number(5),
                    );
                    intake::receive(ledger, &settings, &request, amount(14), amount(11))
                }
                At(new) => decision::step(ledger, &settings, decision::Event::Height(height(new))),
                Pause | Flow => {
                    self.held = matches!(input, Pause);
                    self.check();
                    continue;
                }
                Lose(x) => {
                    self.lost.insert(x);
                    continue;
                }
                Timeout(x) => {
                    let op_id = I::op(x);
                    self.remind(x, participant::Event::Timeout(op_id), &mut queue);
                    self.deliver(queue);
                    continue;
                }
                Restart(x) => {
                    let op_id = I::op(x);
                    self.remind(x, participant::Event::Restart(op_id.clone()), &mut queue);
                    let ledger = &self.journals[&self.decider];
                    decision::step(ledger, &settings, decision::Event::Restart(op_id))
                }
            };
            self.decided(step.unwrap(), &mut queue);
            self.deliver(queue);
            self.check();
        }
        self.sum_up();
        self
    }

    /// Событие обеим сторонам X: отправителю, затем получателю.
    fn remind(&mut self, x: &str, event: participant::Event<I>, queue: &mut VecDeque<Message<I>>) {
        let decider = intake::decider(&self.journals[&self.decider]).unwrap();
        for member in decider.bindings[&I::op(x)].members.as_slice() {
            // Получатель, который X не видел, молчит.
            let step = participant::step(&self.journals[member], event.clone()).unwrap();
            assert_eq!(step.record, None);
            queue.extend(step.send.into_iter().map(Message::Back));
        }
    }

    /// Итог проверяют после доставки, как ведущий.
    fn check(&mut self) {
        if self.held {
            return;
        }
        let settings = settings::<I>();
        for x in submitted() {
            let ledger = &self.journals[&self.decider];
            let op_id = I::op(x);
            if !intake::decider(ledger)
                .unwrap()
                .bindings
                .contains_key(&op_id)
            {
                continue;
            }
            let step = decision::step(ledger, &settings, decision::Event::Check(op_id));
            let mut queue = VecDeque::new();
            self.decided(step.unwrap(), &mut queue);
            self.deliver(queue);
        }
    }

    fn sum_up(&mut self) {
        let decider = intake::decider(&self.journals[&self.decider]).unwrap();
        for (op_id, (basis, at)) in &decider.results {
            let refused = match basis {
                Basis::Refusal(member) => {
                    Some(side(decider.bindings[op_id].members.as_slice(), member))
                }
                Basis::Complete | Basis::Deadline => None,
            };
            let result = (basis.outcome(), refused, *at);
            self.seen.results.insert(named::<I>(op_id), result);
        }
        let names = RIGHTS.iter().map(|&(name, ..)| name).chain([ABSENT.0]);
        for name in names {
            let state = rights(&self.journals[&(self.holder)(name)]);
            let right = I::right(name);
            let spent = state
                .keys
                .iter()
                .filter(|((of, _), _)| *of == right)
                .map(|(_, key)| match key {
                    Key::Spent(op_id) => named::<I>(op_id),
                    Key::Busy(op_id) => panic!("занят после конца: {}", named::<I>(op_id)),
                })
                .collect();
            self.seen
                .rights
                .insert(name, (state.balances(&right), spent));
        }
    }
}

pub(crate) fn intent<I: Names>(
    from: &str,
    to: &str,
    units: u64,
    key: &str,
    expiry: u64,
) -> Intent<I> {
    Intent::new(IntentFields::<I> {
        chain_id: label("N"),
        intent_v: Version::new(1).unwrap(),
        kind: Kind::Transfer,
        source: I::right(from),
        recipient: I::right(to),
        amount: amount(units),
        expiry: Expiry::new(height(expiry)).unwrap(),
        replay_key: I::replay(key),
        fee_limit: amount(14),
        priority: Priority::Standard,
        mode: Mode::Model,
        protection_v: Version::new(1).unwrap(),
    })
    .unwrap()
}

pub(crate) fn rights<I: Ids>(ledger: &Ledger<I>) -> &Participant<I> {
    match ledger.role() {
        Role::Participant(state) | Role::Committee(state, _) => state,
        Role::Decider(_) => panic!("журнал без прав"),
    }
}

/// P0: у каждого права свой журнал, D отдельно.
fn roles() -> Net<Marks> {
    let mut journals: BTreeMap<Label, Ledger> = RIGHTS
        .iter()
        .map(|&(name, _, free, accepts)| (name, free.unwrap(), accepts))
        .chain([(ABSENT.0, 0, true)])
        .map(|(name, free, accepts)| {
            let ledger = Ledger::participant(label(name), amount(free), accepts).unwrap();
            (label(name), ledger)
        })
        .collect();
    let decider = Ledger::decider(label("D"), height(40)).unwrap();
    journals.insert(label("D"), decider);
    Net {
        journals,
        records: BTreeMap::new(),
        decider: label("D"),
        holder: label,
        held: false,
        lost: BTreeSet::new(),
        seen: Seen::default(),
    }
}

/// P1: два комитета, KA ведёт и D.
pub(crate) fn committee(name: &str) -> Ledger<Bytes> {
    let rights = RIGHTS
        .iter()
        .filter(|(_, home, ..)| *home == name)
        .map(|&(right, _, free, accepts)| (bytes(right), amount(free.unwrap()), accepts));
    let (owner, homes) = (label(name), Bytes::homes());
    Ledger::committee(owner, number(0), height(40), Profile::M3, homes, rights).unwrap()
}

fn committees() -> Net<Bytes> {
    Net {
        journals: ["KA", "KB"]
            .map(|name| (label(name), committee(name)))
            .into(),
        records: BTreeMap::new(),
        decider: label("KA"),
        holder: |right| Bytes::home(&Bytes::homes(), &bytes(right)),
        held: false,
        lost: BTreeSet::new(),
        seen: Seen::default(),
    }
}

#[test]
fn one_committee_journal_answers_as_separate_roles_do() {
    let (roles, committees) = (roles().run(), committees().run());
    assert_eq!(committees.seen, roles.seen);

    // Сценарий задевает всё, что различают права: без этого равенство мало что говорит.
    let answers: Vec<_> = roles.seen.participants.iter().map(|(_, _, s)| s).collect();
    for reason in [
        Reason::Replay,
        Reason::Conflict,
        Reason::Insufficient,
        Reason::Recipient,
        Reason::Limit,
    ] {
        assert!(
            answers.contains(&&Said::Verdict(Verdict::Refused(reason))),
            "{reason:?}"
        );
    }
    for answer in [
        Answer::Accepted,
        Answer::Expired,
        Answer::IdempotencyConflict,
        Answer::Final(Outcome::Commit),
        Answer::Final(Outcome::Abort),
        Answer::NotBound,
    ] {
        assert!(
            roles.seen.client.iter().any(|(seen, _)| *seen == answer),
            "{answer:?}"
        );
    }
    assert!(answers.contains(&&Said::Asked));
    // Итог по сроку: без отказа и без набора.
    assert_eq!(
        roles.seen.results["X19"],
        (Outcome::Abort, None, height(42))
    );
    let money = |name| {
        let (balances, _) = &committees.seen.rights[name];
        [balances.free, balances.accrued_fee, balances.burned].map(types::Amount::units)
    };
    assert_eq!(money("A1"), [7478, 18, 10]);
    assert_eq!(money("Z"), [14, 9, 5]);
}

/// Один `seq` на права и D, и свёртка тех же записей даёт то же состояние.
#[test]
fn rights_and_decider_share_one_seq() {
    let net = committees().run();
    let records = &net.records[&label("KA")];
    let seqs: Vec<_> = records.iter().map(|r| r.seq.number().get()).collect();
    assert_eq!(seqs, (1..=records.len() as u64).collect::<Vec<_>>());
    let kinds: BTreeSet<_> = records.iter().map(|r| r.content.kind().code()).collect();
    for kind in ["BIND", "PREPARE", "REFUSE", "EVIDENCE", "RESULT", "APPLY"] {
        assert!(kinds.contains(kind), "{kind}");
    }
    let replayed = committee("KA").recover(records.clone()).unwrap();
    assert_eq!(replayed, net.journals[&label("KA")]);

    // Пропуск номера останавливает и на записи права, и на записи D.
    for kind in ["PREPARE", "BIND"] {
        let at = records.iter().position(|r| r.content.kind().code() == kind);
        let mut skipped = records[at.unwrap()].clone();
        let before = committee("KA")
            .recover(records[..at.unwrap()].to_vec())
            .unwrap();
        skipped.seq = types::Seq::new(number(skipped.seq.number().get() + 1)).unwrap();
        assert_eq!(before.accept(skipped), Err(Stop::Seq), "{kind}");
    }
}

/// Право без записей: подготовка и отказ его не создают, зачисление создаёт.
#[test]
fn a_right_without_records_appears_with_its_first_credit() {
    let net = committees().run();
    let records = &net.records[&label("KB")];
    let z = Bytes::right(ABSENT.0);
    let mut ledger = committee("KB");
    let mut seen = Vec::new();
    for record in records {
        ledger = ledger.accept(record.clone()).unwrap().0;
        let state = rights(&ledger);
        if let Some(account) = state.accounts.get(&z) {
            let balances = account.balances;
            let seen_now = (account.exists, balances.pending_credit.units());
            if seen.last() != Some(&seen_now) {
                seen.push(seen_now);
            }
        }
    }
    // Отказ X6 записи о праве не оставил. X14 отменена, право не появилось. X7 его создаёт.
    assert_eq!(seen, [(false, 50_000), (false, 0), (false, 40), (true, 0)]);
}

/// Право чужого комитета не принимают ни в начале, ни по привязке, которая называет этот комитет.
#[test]
fn a_committee_does_not_take_a_foreign_right() {
    let (homes, foreign) = (Bytes::homes(), [(Bytes::right("B1"), amount(1), true)]);
    let start = Ledger::<Bytes>::committee(
        label("KA"),
        number(0),
        height(40),
        Profile::M3,
        homes.clone(),
        foreign,
    );
    assert_eq!(start, Err(Stop::Contradiction));

    let transfer = intent::<Bytes>("A1", "B1", 1, "K1", 50);
    let mut binding = intake::binding(
        &settings(),
        label("KA"),
        Bytes::op("X1"),
        transfer,
        amount(14),
        amount(11),
    )
    .unwrap();
    // Свёртка тоже не примет подготовку чужого права: ни списания, ни ожидания.
    let ka = committee("KA");
    for hold in [Hold::Reserve(amount(15)), Hold::Credit(amount(1))] {
        let mut binding = binding.clone();
        if matches!(hold, Hold::Reserve(_)) {
            binding.intent = intent::<Bytes>("B1", "A1", 1, "K1", 50);
        }
        let record = ka.propose(Content::Prepare { binding, hold }).unwrap();
        assert_eq!(ka.clone().accept(record), Err(Stop::Contradiction));
    }

    binding.members = types::List::new(vec![label("KA"), label("KC")]).unwrap();
    let kc = Ledger::<Bytes>::committee(label("KC"), number(0), height(40), Profile::M3, homes, [])
        .unwrap();
    let prepare = ToParticipant::Prepare(Box::new(binding));
    let step = participant::step(&kc, participant::Event::Message(prepare));
    assert_eq!(step, Err(Stop::Contradiction));
}
