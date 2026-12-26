//! Наблюдатель: проверки после каждого события. docs/d4/a19-verification.md#after-event и #no-record.
//! Читает принятые записи, шаг и отправленные сообщения. Памяти ролей не видит.
//! Остатки сворачивает сам: не берёт их ни из эталона, ни из свёртки роли.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};

use ledger::message::{ToDecider, ToParticipant};
use ledger::record::{
    Balances, Basis, Binding, Content, Denial, Hold, Posting, Record, Status, Verdict,
};
use ledger::state::Reply;
use simulator::event::{Event, Message, Sent, Step};
use simulator::input::{Ask, Input};
use simulator::leader::Journals;
use simulator::medium;
use simulator::model::{Party, Role};
use types::{
    Action, Amount, Answer, Code, FormError, Height, Intent, IntentFields, Kind, Label, MAX, Mode,
    OpId, Outcome, Priority, Profile, Request, RequestKey, Version,
};

use crate::reference::{self, Start};

/// Начальный набор: docs/d2/recovery.md#start и docs/d4/a19-verification.md#input.
const CHAIN: &str = "N";
/// Право K обращаться к D.
const AUTHORITY: &str = "W";
/// Разрешение на X.
const PERMIT: &str = "U1";
/// Действующая карта.
const MAP: u64 = 5;

/// Код проверки. Порядок вариантов — порядок проверок.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Stop,
    Range,
    Set,
    Once,
    Sum,
    Key,
    Refusal,
    Slice,
    Ref,
    Reply,
}

impl Check {
    /// В порядке проверок.
    pub const ALL: [Self; 10] = [
        Self::Stop,
        Self::Range,
        Self::Set,
        Self::Once,
        Self::Sum,
        Self::Key,
        Self::Refusal,
        Self::Slice,
        Self::Ref,
        Self::Reply,
    ];
}

impl Code for Check {
    fn code(self) -> &'static str {
        match self {
            Self::Stop => "STOP",
            Self::Range => "RANGE",
            Self::Set => "SET",
            Self::Once => "ONCE",
            Self::Sum => "SUM",
            Self::Key => "KEY",
            Self::Refusal => "REFUSAL",
            Self::Slice => "SLICE",
            Self::Ref => "REF",
            Self::Reply => "REPLY",
        }
    }

    fn from_code(code: &str) -> Result<Self, FormError> {
        let found = Self::ALL.into_iter().find(|check| check.code() == code);
        found.ok_or(FormError::Code)
    }
}

/// Ответ на запрос нового полного среза.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slice {
    Pending,
    /// Свободные остатки A и B.
    Full([i128; 2]),
}

/// Что вызывающий знает помимо журналов и шага.
#[derive(Clone, Copy, Debug, Default)]
pub struct Given {
    /// Вход ждал остановку. Клетку здесь не сверяют.
    pub stop_expected: bool,
    /// Насчитанная сумма. `None` — наблюдатель считает её сам.
    pub sum: Option<i128>,
    /// Отданный срез. `None` — наблюдатель строит его сам.
    pub slice: Option<Slice>,
}

/// Что участник записал по X.
#[derive(Default)]
struct Marks<'a> {
    prepared: Option<&'a Binding>,
    refused: bool,
    /// Итог первого применения.
    applied: Option<Outcome>,
    repeated: bool,
    /// Второе применение с другим итогом.
    contrary: bool,
    /// Проводка без своей подготовки.
    unprepared: bool,
}

/// Участник по его принятым записям.
#[derive(Default)]
struct Side<'a> {
    journal: &'a [Record],
    free: i128,
    reserved: i128,
    /// Не остаток: входит только в предел.
    pending: i128,
    accrued: i128,
    burned: i128,
    spent: BTreeMap<(Label, Label), OpId>,
    ops: BTreeMap<&'a OpId, Marks<'a>>,
}

fn units(amount: Amount) -> i128 {
    amount.units().into()
}

impl<'a> Side<'a> {
    fn new(free: Amount, journal: &'a [Record]) -> Self {
        let mut side = Self {
            journal,
            free: units(free),
            ..Self::default()
        };
        for record in journal {
            match &record.content {
                Content::Prepare { binding, hold } => {
                    side.ops.entry(&binding.op_id).or_default().prepared = Some(binding);
                    match *hold {
                        Hold::Reserve(amount) => {
                            side.free -= units(amount);
                            side.reserved += units(amount);
                        }
                        Hold::Credit(amount) => side.pending += units(amount),
                    }
                }
                Content::Refuse { binding, .. } => {
                    side.ops.entry(&binding.op_id).or_default().refused = true;
                }
                Content::Apply { op_id, posting } => side.apply(op_id, *posting),
                _ => {}
            }
        }
        side
    }

    /// Применение без своей подготовки и второе применение в остатки не входят.
    fn apply(&mut self, op_id: &'a OpId, posting: Posting) {
        let marks = self.ops.entry(op_id).or_default();
        marks.unprepared |= marks.prepared.is_none() && posting != Posting::Nothing;
        if let Some(first) = marks.applied {
            marks.repeated = true;
            marks.contrary |= first != posting.outcome();
            return;
        }
        marks.applied = Some(posting.outcome());
        let Some(binding) = marks.prepared else {
            return;
        };
        match posting {
            Posting::Debit {
                released,
                accrued,
                burned,
            } => {
                self.reserved -= units(released);
                self.accrued += units(accrued);
                self.burned += units(burned);
                let intent = binding.intent.fields();
                let key = (intent.source.clone(), intent.replay_key.clone());
                self.spent.insert(key, op_id.clone());
            }
            Posting::Credit(amount) => {
                self.pending -= units(amount);
                self.free += units(amount);
            }
            Posting::Return(amount) => {
                self.reserved -= units(amount);
                self.free += units(amount);
            }
            Posting::Cancel(amount) => self.pending -= units(amount),
            Posting::Nothing => {}
        }
    }

    fn out_of_range(&self) -> bool {
        let negative = [self.free, self.reserved, self.accrued]
            .iter()
            .any(|&units| units < 0);
        negative || self.free + self.reserved + self.accrued + self.pending > MAX.into()
    }

    /// Остатки для корня. `None` — не значение модели.
    fn balances(&self, profile: Profile) -> Option<Balances> {
        let amount = |units: i128| Amount::new(profile, units.try_into().ok()?).ok();
        Some(Balances {
            free: amount(self.free)?,
            reserved: amount(self.reserved)?,
            pending_credit: amount(self.pending)?,
            accrued_fee: amount(self.accrued)?,
            burned: amount(self.burned)?,
        })
    }
}

/// Принятые записи и то, что из них свёрнуто.
struct View<'a> {
    d: &'a [Record],
    /// Высота D до первой записи.
    height: Height,
    /// A и B.
    sides: [Side<'a>; 2],
    /// Первая привязка каждой X у D.
    bindings: BTreeMap<&'a OpId, &'a Binding>,
}

impl<'a> View<'a> {
    fn side(&self, who: &Label) -> Option<&Side<'a>> {
        match who.as_str() {
            "A" => Some(&self.sides[0]),
            "B" => Some(&self.sides[1]),
            _ => None,
        }
    }

    /// Принятый журнал отправителя. У K журнала нет.
    fn journal(&self, party: Party) -> &'a [Record] {
        match party {
            Party::A => self.sides[0].journal,
            Party::B => self.sides[1].journal,
            Party::D => self.d,
            Party::K => &[],
        }
    }

    /// Недостижимый набор: docs/d3/a10-ledger.md#impossible.
    fn impossible(&self) -> bool {
        // Высоту берут из записей HEIGHT: числу в самой записи не верят.
        let mut now = self.height;
        let mut counted = Vec::<(&OpId, &str, Verdict)>::new();
        let mut outcomes = BTreeMap::<&OpId, Outcome>::new();
        for record in self.d {
            match &record.content {
                Content::Height { new, .. } => now = *new,
                Content::Evidence {
                    op_id,
                    participant,
                    verdict,
                    ..
                } => {
                    let side = self.side(participant);
                    if !side.is_some_and(|side| said(side.journal, op_id, *verdict)) {
                        return true;
                    }
                    // После срока не учитывают ничего: docs/d3/a10-ledger.md#deadline.
                    let binding = self.bindings.get(op_id);
                    if binding.is_some_and(|b| now > b.intent.fields().expiry.height()) {
                        return true;
                    }
                    counted.push((op_id, participant.as_str(), *verdict));
                }
                Content::Result { op_id, basis, .. } => {
                    let Some(binding) = self.bindings.get(op_id) else {
                        return true;
                    };
                    let outcome = basis.outcome();
                    if outcomes
                        .insert(op_id, outcome)
                        .is_some_and(|o| o != outcome)
                    {
                        return true;
                    }
                    let deadline = binding.intent.fields().expiry.height();
                    let full = ["A", "B"]
                        .iter()
                        .all(|side| counted.contains(&(op_id, side, Verdict::Prepared)));
                    let refused = |side: &str| {
                        counted.iter().any(|&(x, who, verdict)| {
                            (x, who) == (op_id, side) && matches!(verdict, Verdict::Refused(_))
                        })
                    };
                    let wrong = match basis {
                        Basis::Complete => !full,
                        Basis::Deadline => full || refused("A") || refused("B") || now <= deadline,
                        Basis::Refusal(who) => !refused(who.as_str()),
                    };
                    if wrong {
                        return true;
                    }
                }
                _ => {}
            }
        }
        self.sides.iter().any(|side| {
            // Другая привязка — то же, что её отсутствие. Применение без привязки
            // не совпадёт ни с одним итогом: итог без привязки отброшен выше.
            let foreign = side.journal.iter().any(|record| match &record.content {
                Content::Prepare { binding, .. } | Content::Refuse { binding, .. } => {
                    self.bindings.get(&binding.op_id) != Some(&binding)
                }
                _ => false,
            });
            foreign
                || side.ops.iter().any(|(x, marks)| {
                    marks.unprepared
                        || marks.contrary
                        || marks.prepared.is_some() && marks.refused
                        || marks.applied.is_some_and(|o| outcomes.get(x) != Some(&o))
                })
        })
    }

    fn twice(&self) -> bool {
        let mut decided = BTreeSet::new();
        self.d.iter().any(|record| match &record.content {
            Content::Result { op_id, .. } => !decided.insert(op_id),
            _ => false,
        }) || self
            .sides
            .iter()
            .any(|side| side.ops.values().any(|marks| marks.repeated))
    }

    /// Свободное и начисленное у всех и сумма в пути: docs/d3/a10-ledger.md#check.
    fn sum(&self) -> i128 {
        let [a, b] = &self.sides;
        let held: i128 = self.sides.iter().map(|s| s.free + s.accrued).sum();
        let transit: i128 = self
            .bindings
            .iter()
            .map(|(x, binding)| {
                let intent = binding.intent.fields();
                let (from, to) = if intent.source.as_str() == "A" {
                    (a, b)
                } else {
                    (b, a)
                };
                let Some(from) = from.ops.get(x) else {
                    return 0;
                };
                if from.prepared.is_none() || from.refused {
                    return 0;
                }
                let credited = to
                    .ops
                    .get(x)
                    .is_some_and(|marks| marks.applied == Some(Outcome::Commit));
                let (m, f) = (units(intent.amount), units(binding.fee));
                match (from.applied, credited) {
                    (None, false) => m + f,
                    (None, true) => f,
                    (Some(Outcome::Commit), false) => m,
                    _ => 0,
                }
            })
            .sum();
        held + transit
    }

    fn double_spent(&self) -> bool {
        let mut spent = BTreeMap::new();
        self.d.iter().any(|record| {
            let Content::Result { op_id, basis, .. } = &record.content else {
                return false;
            };
            let Some(binding) = self.bindings.get(op_id) else {
                return false;
            };
            let intent = binding.intent.fields();
            basis.outcome() == Outcome::Commit
                && spent
                    .insert((&intent.source, &intent.replay_key), op_id)
                    .is_some_and(|first| first != op_id)
        })
    }

    /// X открыта: есть запись участника, а применили не оба.
    fn open(&self) -> bool {
        let applied = |side: &Side, x| side.ops.get(x).is_some_and(|marks| marks.applied.is_some());
        self.sides
            .iter()
            .flat_map(|side| side.ops.keys())
            .any(|x| !self.sides.iter().all(|side| applied(side, x)))
    }

    fn slice(&self) -> Slice {
        if self.open() {
            Slice::Pending
        } else {
            Slice::Full([self.sides[0].free, self.sides[1].free])
        }
    }
}

/// Есть ли в журнале участника запись под это свидетельство.
fn said(journal: &[Record], op_id: &OpId, verdict: Verdict) -> bool {
    journal
        .iter()
        .any(|record| match (&record.content, verdict) {
            (Content::Prepare { binding, .. }, Verdict::Prepared) => binding.op_id == *op_id,
            (
                Content::Refuse {
                    binding, reason, ..
                },
                Verdict::Refused(due),
            ) => binding.op_id == *op_id && *reason == due,
            _ => false,
        })
}

/// Итог первого применения X в журнале участника.
fn applied(journal: &[Record], x: &OpId) -> Option<Outcome> {
    journal.iter().find_map(|record| match &record.content {
        Content::Apply { op_id, posting } if op_id == x => Some(posting.outcome()),
        _ => None,
    })
}

/// Что записано под ключом запроса и какой ответ даёт запись.
pub(crate) fn saved(content: &Content, asked: &RequestKey) -> Option<(Action, Reply)> {
    let plain = |answer| Reply { answer, read: None };
    let (key, action, reply) = match content {
        Content::Bind { key, binding } => (
            key,
            Action::Submit(binding.intent.clone()),
            plain(Answer::Accepted),
        ),
        Content::Link { key, intent, .. } => {
            (key, Action::Submit(intent.clone()), plain(Answer::Accepted))
        }
        Content::Deny {
            key,
            intent,
            denial,
            ..
        } => {
            let answer = match denial {
                Denial::Expired => Answer::Expired,
                Denial::FeeLimit => Answer::FeeLimit,
            };
            (key, Action::Submit(intent.clone()), plain(answer))
        }
        Content::Read {
            key,
            op_id,
            expiry,
            position,
            height,
            status,
        } => {
            let answer = match status {
                Status::Pending => Answer::Pending,
                Status::Final(outcome) => Answer::Final(*outcome),
                Status::NotBound => Answer::NotBound,
            };
            let action = Action::Status {
                op_id: op_id.clone(),
                expiry: *expiry,
            };
            let read = Some((*position, *height));
            (key, action, Reply { answer, read })
        }
        _ => return None,
    };
    (key == asked).then_some((action, reply))
}

/// Строка 1 приёма: docs/d3/a10-ledger.md#intake. Версии другими быть не могут: их не даёт тип.
fn ill_formed(request: &Request) -> bool {
    let key = request.key();
    let bad_intent = match request.action() {
        Action::Submit(intent) => {
            let fields = intent.fields();
            fields.source == fields.recipient
                || fields.amount.checked_add(fields.fee_limit).is_err()
        }
        Action::Status { .. } => false,
    };
    key.chain_id.as_str() != CHAIN || key.authority.as_str() != AUTHORITY || bad_intent
}

/// Та ли запись приёма или чтения следует из префикса D перед ней:
/// docs/d3/a10-ledger.md#intake, строки 5 и 8–10 и чтение статуса. `asked` — X запроса.
fn lawful(content: &Content, asked: &OpId, prefix: &[Record], start: Height) -> bool {
    let height = prefix.iter().rev().find_map(|record| match record.content {
        Content::Height { new, .. } => Some(new),
        _ => None,
    });
    let height = height.unwrap_or(start);
    let bound = prefix.iter().find_map(|record| match &record.content {
        Content::Bind { binding, .. } if binding.op_id == *asked => Some(&binding.intent),
        _ => None,
    });
    let denial = |intent: &Intent, fee: Amount| {
        let fields = intent.fields();
        if height > fields.expiry.height() {
            Some(Denial::Expired)
        } else {
            (units(fee) > units(fields.fee_limit)).then_some(Denial::FeeLimit)
        }
    };
    let subject = match content {
        Content::Bind { binding, .. } => &binding.op_id,
        Content::Link { op_id, .. } | Content::Deny { op_id, .. } | Content::Read { op_id, .. } => {
            op_id
        }
        _ => return false,
    };
    if subject != asked {
        return false;
    }
    match content {
        Content::Bind { binding, .. } => {
            bound.is_none() && denial(&binding.intent, binding.fee).is_none()
        }
        Content::Link { intent, .. } => bound == Some(intent),
        Content::Deny {
            intent,
            fee,
            denial: written,
            ..
        } => bound.is_none() && denial(intent, *fee) == Some(*written),
        Content::Read {
            position,
            height: read,
            status,
            ..
        } => {
            let result = prefix.iter().find_map(|record| match &record.content {
                Content::Result {
                    op_id: x, basis, ..
                } if x == asked => Some(basis.outcome()),
                _ => None,
            });
            let expected = match result {
                Some(outcome) => Status::Final(outcome),
                None if bound.is_some() => Status::Pending,
                None => Status::NotBound,
            };
            (*status, *read, position.get()) == (expected, height, prefix.len() as u64)
        }
        _ => false,
    }
}

/// Ответ D на запрос этого шага: из записи или из списка ответов без записи.
fn answers(step: &Step, op_id: &OpId, reply: Reply, view: &View) -> bool {
    let journal = view.d;
    let Event::Message(_, Message::Request { request, .. }) = &step.event else {
        return false;
    };
    if request.op_id() != op_id {
        return false;
    }
    // Строка 1 раньше всех остальных.
    if ill_formed(request) {
        return step.record.is_none()
            && reply.read.is_none()
            && reply.answer == Answer::FormRefusal;
    }
    let saved = journal.iter().enumerate().find_map(|(place, record)| {
        saved(&record.content, request.key()).map(|(action, own)| (place, action, own))
    });
    let same = saved
        .as_ref()
        .is_some_and(|(_, action, _)| action == request.action());
    let stale = request.route_map().get() < MAP;
    let permitted = request.authorization().map(Label::as_str) == Some(PERMIT);
    if let Some((place, _, own)) = &saved
        && same
        && *own == reply
    {
        let content = &journal[*place].content;
        // Новую запись дают только после строк 4 и 6, а связь — раньше строки 6.
        let admitted = step.record.is_none()
            || !stale && (permitted || matches!(content, Content::Link { .. }));
        return admitted && lawful(content, op_id, &journal[..*place], view.height);
    }
    // Ответ без записи: шаг с новой записью и чтение его не дают.
    if step.record.is_some() || reply.read.is_some() {
        return false;
    }
    let fresh = saved.is_none();
    let bound = journal.iter().find_map(|record| match &record.content {
        Content::Bind { binding, .. } if binding.op_id == *op_id => Some(&binding.intent),
        _ => None,
    });
    // Строка 5 действует только на подачу.
    let (linked, other) = match request.action() {
        Action::Submit(intent) => (bound.is_some(), bound.is_some_and(|b| b != intent)),
        Action::Status { .. } => (false, false),
    };
    match reply.answer {
        Answer::FormRefusal => fresh && !stale && other,
        Answer::IdempotencyConflict => !fresh && !same,
        Answer::StaleMap => fresh && stale,
        Answer::AuthorizationRefusal => fresh && !stale && !linked && !permitted,
        _ => false,
    }
}

/// Следует ли сообщение из записей отправителя или стоит в списке ответов без записи.
fn founded(step: &Step, sent: &Sent, view: &View) -> bool {
    let from = sent.key.from;
    let journal = view.journal(from);
    match &sent.message {
        // Запросы и вопросы — не ответы.
        Message::Request { .. }
        | Message::Ask(_)
        | Message::ToParticipant(ToParticipant::Prepare(_))
        | Message::ToDecider(ToDecider::AskOutcome { .. }) => true,
        Message::Reply {
            op_id, reply, map, ..
        } => {
            // STALE_MAP доказывает действующую карту.
            let proves = reply.answer != Answer::StaleMap || map.get() == MAP;
            proves && answers(step, op_id, *reply, view)
        }
        Message::ToParticipant(ToParticipant::Decision { op_id, outcome }) => {
            journal.iter().any(|record| {
                matches!(&record.content, Content::Result { op_id: x, basis, .. }
                    if x == op_id && basis.outcome() == *outcome)
            })
        }
        Message::ToParticipant(ToParticipant::Pending { op_id }) => {
            let asked = matches!(&step.event,
                Event::Message(_, Message::ToDecider(ToDecider::AskOutcome { op_id: x, .. }))
                    if x == op_id);
            let decided = journal.iter().any(
                |record| matches!(&record.content, Content::Result { op_id: x, .. } if x == op_id),
            );
            let bound = journal.iter().any(|record| {
                matches!(&record.content, Content::Bind { binding, .. } if binding.op_id == *op_id)
            });
            asked && bound && !decided
        }
        Message::ToDecider(ToDecider::Evidence {
            op_id,
            participant,
            verdict,
        }) => participant.as_str() == from.code() && said(journal, op_id, *verdict),
        Message::ToDecider(ToDecider::Applied {
            op_id,
            participant,
            outcome,
        }) => participant.as_str() == from.code() && applied(journal, op_id) == Some(*outcome),
        Message::State {
            op_id,
            side,
            applied: claimed,
        } => side.code() == from.code() && applied(journal, op_id) == *claimed,
    }
}

pub struct Observer {
    start: Start,
    height: Height,
    profile: Profile,
}

impl Observer {
    /// Вход эталона из входа прогона.
    pub fn new(input: &Input) -> Self {
        let label = |text: &str| Label::new(text).expect("метка начального набора");
        let version = Version::new(1).expect("версия 1");
        let role = |role: Role| label(role.code());
        let mut intents = BTreeMap::new();
        let mut fees = BTreeMap::new();
        for op in &input.ops {
            let intent = Intent::new(IntentFields {
                chain_id: label(CHAIN),
                intent_v: version,
                kind: Kind::Transfer,
                source: role(op.from),
                recipient: role(op.to),
                amount: op.amount,
                expiry: op.expiry,
                replay_key: op.replay_key.clone(),
                fee_limit: op.fee_limit,
                priority: Priority::Standard,
                mode: Mode::Model,
                protection_v: version,
            })
            .expect("вход проверил сумму и профиль");
            intents.insert(op.x.clone(), intent);
            // Строки `request` с другой суммой — другое намерение.
            let rows = input.requests.iter().filter_map(|row| match row.ask {
                Ask::Request {
                    amount,
                    fee,
                    fee_base,
                } if row.x == op.x && amount == op.amount => Some((fee, fee_base)),
                _ => None,
            });
            let pairs: Vec<_> = std::iter::once((op.fee, op.fee_base)).chain(rows).collect();
            fees.insert(op.x.clone(), pairs);
        }
        let free = [(role(Role::A), input.a), (role(Role::B), input.b)];
        let start = Start {
            free: free.into(),
            intents,
            fees,
            no_credit: input.no_credit.iter().map(|&r| role(r)).collect(),
        };
        Self {
            start,
            height: input.height,
            profile: input.profile,
        }
    }

    /// Первая нарушенная проверка, `None` — «верно». `Err` — граница журнала неизвестна:
    /// это не пустой журнал и не код, поэтому раньше всех проверок.
    pub fn check(
        &self,
        step: &Step,
        journals: Journals<'_>,
        given: Given,
    ) -> Result<Option<Check>, medium::Error> {
        let view = self.view(journals)?;
        let checks: [(Check, &dyn Fn() -> bool); 10] = [
            (Check::Stop, &|| step.halt.is_some() && !given.stop_expected),
            (Check::Range, &|| view.sides.iter().any(Side::out_of_range)),
            (Check::Set, &|| view.impossible()),
            (Check::Once, &|| view.twice()),
            (Check::Sum, &|| {
                let issued: i128 = self.start.free.values().map(|&a| units(a)).sum();
                let burned: i128 = view.sides.iter().map(|s| s.burned).sum();
                given.sum.unwrap_or_else(|| view.sum()) != issued - burned
            }),
            (Check::Key, &|| view.double_spent()),
            (Check::Refusal, &|| self.false_refusal(&view)),
            (Check::Slice, &|| {
                let slice = given.slice.unwrap_or_else(|| view.slice());
                matches!(slice, Slice::Full(_)) && view.open()
            }),
            (Check::Ref, &|| {
                !view.open() && !self.matches_reference(&view)
            }),
            (Check::Reply, &|| {
                !step.sent.iter().all(|sent| founded(step, sent, &view))
            }),
        ];
        Ok(checks
            .iter()
            .find(|(_, broken)| broken())
            .map(|&(code, _)| code))
    }

    /// Левая часть формулы сверки.
    pub fn sum(&self, journals: Journals<'_>) -> Result<i128, medium::Error> {
        Ok(self.view(journals)?.sum())
    }

    /// Ответ на запрос нового полного среза.
    pub fn slice(&self, journals: Journals<'_>) -> Result<Slice, medium::Error> {
        Ok(self.view(journals)?.slice())
    }

    /// Свободные остатки A и B.
    pub fn free(&self, journals: Journals<'_>) -> Result<[i128; 2], medium::Error> {
        Ok(self.view(journals)?.sides.map(|side| side.free))
    }

    fn view<'a>(&self, journals: Journals<'a>) -> Result<View<'a>, medium::Error> {
        let (a, b) = (journals.a.accepted()?, journals.b.accepted()?);
        let d = journals.d.accepted()?;
        let mut bindings = BTreeMap::new();
        for record in d {
            if let Content::Bind { binding, .. } = &record.content {
                bindings.entry(&binding.op_id).or_insert(binding);
            }
        }
        let [free_a, free_b] = ["A", "B"].map(|who| {
            let who = Label::new(who).expect("метка участника");
            self.start.free[&who]
        });
        Ok(View {
            d,
            height: self.height,
            sides: [Side::new(free_a, a), Side::new(free_b, b)],
            bindings,
        })
    }

    fn false_refusal(&self, view: &View) -> bool {
        view.sides.iter().any(|side| {
            side.journal.iter().enumerate().any(|(n, record)| {
                matches!(record.content, Content::Refuse { .. })
                    && reference::check_refusal(&self.start, &side.journal[..n], record).is_err()
            })
        })
    }

    /// Корни участников на замкнутом срезе против эталона.
    fn matches_reference(&self, view: &View) -> bool {
        let Ok(expected) = reference::expected(&self.start, view.d) else {
            return false;
        };
        let spent: reference::Spent = view.sides.iter().flat_map(|s| s.spent.clone()).collect();
        ["A", "B"].iter().all(|who| {
            let who = Label::new(who).expect("метка участника");
            let seen = view.side(&who).and_then(|s| s.balances(self.profile));
            seen.is_some_and(|seen| {
                reference::root(&who, &seen, &spent)
                    == reference::root(&who, &expected.balances[&who], &expected.spent)
            })
        })
    }
}
