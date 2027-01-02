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
use crate::record::{Balances, Basis, Record, Verdict};
use crate::state::{Key, Ledger, Participant, Role, Stop};

/// Права сценария: имя, комитет в P1, свободный остаток, принимает ли зачисления.
/// Права `Z` в комитете нет совсем: в P0 это роль с нулём.
const RIGHTS: [(&str, &str, Option<u64>, bool); 6] = [
    ("A1", "KA", Some(10_000), true),
    ("A2", "KA", Some(3_000), true),
    ("B1", "KB", Some(700), true),
    ("B2", "KB", Some(0), true),
    ("B3", "KB", Some(MAX), true),
    ("C", "KB", Some(5), false),
];
const ABSENT: (&str, &str) = ("Z", "KB");

/// Имена сценария в типах набора.
trait Names: Ids {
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
struct Bytes;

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
fn bytes<const N: usize>(name: &str) -> [u8; N] {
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

fn label(name: &str) -> Label {
    Label::new(name).unwrap()
}

fn number(value: u64) -> Number {
    Number::new(value).unwrap()
}

fn height(value: u64) -> Height {
    Height(number(value))
}

fn amount(units: u64) -> types::Amount {
    types::Amount::new(Profile::M3, units).unwrap()
}

fn settings<I: Names>() -> Settings<I> {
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
}

use Input::{Height as At, Status, Submit};

const SCRIPT: [Input; 23] = [
    Submit("R1", "X1", "A1", "B1", 2500, "K1", 50),
    Status("S1", "X1"),
    Status("S2", "X2"),
    // Тот же `replay_key` у другого права не занят.
    Submit("R2", "X2", "A2", "B2", 1000, "K1", 50),
    // У того же права занят.
    Submit("R3", "X3", "A1", "B2", 10, "K1", 50),
    // Свободного у A1 не хватает, даже вместе с A2.
    Submit("R4", "X4", "A1", "B1", 9000, "K4", 50),
    // Отправитель в KB, получатель в комитете D.
    Submit("R5", "X5", "B1", "A2", 100, "K1", 50),
    // Права Z нет: списать нечего, а зачисление его создаёт.
    Submit("R6", "X6", "Z", "A1", 1, "K6", 50),
    Submit("R7", "X7", "A2", "Z", 40, "K7", 50),
    Submit("R8", "X8", "Z", "A1", 12, "K8", 50),
    // Получатель не принимает зачисления и получатель на пределе.
    Submit("R9", "X9", "A1", "C", 1, "K9", 50),
    Submit("R10", "X10", "A1", "B3", 1, "K10", 50),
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
    SCRIPT
        .iter()
        .find_map(|input| match *input {
            Submit(_, x, ..) if I::op(x) == *op => Some(x),
            _ => None,
        })
        .unwrap()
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
    fn accept(&mut self, owner: &Label, content: crate::record::Content<I>) {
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
        for input in SCRIPT {
            let mut queue = VecDeque::new();
            let ledger = &self.journals[&self.decider];
            let step = match input {
                Submit(r, x, from, to, m, key, expiry) => {
                    let intent = Intent::new(IntentFields::<I> {
                        chain_id: chain.clone(),
                        intent_v: Version::new(1).unwrap(),
                        kind: Kind::Transfer,
                        source: I::right(from),
                        recipient: I::right(to),
                        amount: amount(m),
                        expiry: Expiry::new(height(expiry)).unwrap(),
                        replay_key: I::replay(key),
                        fee_limit: amount(14),
                        priority: Priority::Standard,
                        mode: Mode::Model,
                        protection_v: Version::new(1).unwrap(),
                    })
                    .unwrap();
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
            };
            self.decided(step.unwrap(), &mut queue);
            self.deliver(queue);
            // Итог проверяют после доставки, как ведущий.
            let bound = intake::decider(&self.journals[&self.decider]).unwrap();
            for op_id in bound.bindings.keys().cloned().collect::<Vec<_>>() {
                let ledger = &self.journals[&self.decider];
                let step = decision::step(ledger, &settings, decision::Event::Check(op_id));
                let mut queue = VecDeque::new();
                self.decided(step.unwrap(), &mut queue);
                self.deliver(queue);
            }
        }
        self.sum_up();
        self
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

fn rights<I: Ids>(ledger: &Ledger<I>) -> &Participant<I> {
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
        seen: Seen::default(),
    }
}

/// P1: два комитета, KA ведёт и D.
fn committee(name: &str) -> Ledger<Bytes> {
    let rights = RIGHTS
        .iter()
        .filter(|(_, home, ..)| *home == name)
        .map(|&(right, _, free, accepts)| (bytes(right), amount(free.unwrap()), accepts));
    Ledger::committee(label(name), number(0), height(40), Profile::M3, rights).unwrap()
}

fn committees() -> Net<Bytes> {
    Net {
        journals: ["KA", "KB"]
            .map(|name| (label(name), committee(name)))
            .into(),
        records: BTreeMap::new(),
        decider: label("KA"),
        holder: |right| Bytes::home(&Bytes::homes(), &bytes(right)),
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
    let money = |name| {
        let (balances, _) = &committees.seen.rights[name];
        [balances.free, balances.accrued_fee, balances.burned].map(types::Amount::units)
    };
    assert_eq!(money("A1"), [7498, 9, 5]);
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
    // Отказ X6 записи о праве не оставил. Подготовка X7 даёт только ожидание, COMMIT — право.
    assert_eq!(seen, [(false, 40), (true, 0)]);
}
