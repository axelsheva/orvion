//! Ведущий: одна очередь для A, B, D и K. Шаг роли — docs/d4/a19-verification.md#roles.
//! Ответ ставят в очередь только после принятой записи.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::ops::ControlFlow;

use ledger::decision;
use ledger::intake::{self, Settings};
use ledger::message::{FromDecider, Step as Transition, ToDecider};
use ledger::participant;
use ledger::record::Content;
use ledger::state::{self, Decider, Ledger, Participant, Phase, Reply, Stop};
use types::{
    Amount, Answer, Code, FormError, Height, Intent, IntentFields, Kind, Label, MAX, Number, OpId,
    Priority, RecordKind, Request, Tick, Version,
};

use crate::clock::{Past, Queue, Slot, Start, in_step_order};
use crate::event::{Event, Halt, Message, Sent, Source, Step};
use crate::fates::{Fates, Mode, NoSeed};
use crate::input::{Ask, ExtraRequest, Fault, Heights, Input};
use crate::medium::{self, Journal, Medium, Point};
use crate::model::{Operation, Party, Role};
use crate::sender::{self, Sender, State};

/// Числа Y1: docs/d4/a19-verification.md#y1.
const RETRY: u64 = 25;
const HEIGHT_PERIOD: u64 = 10;

/// Прогон не начат.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Эту часть входа ведущий ещё не исполняет.
    Unsupported(&'static str),
    NoSeed,
    Form(FormError),
    Ledger(Stop),
}

impl From<NoSeed> for Refusal {
    fn from(_: NoSeed) -> Self {
        Self::NoSeed
    }
}

impl From<FormError> for Refusal {
    fn from(error: FormError) -> Self {
        Self::Form(error)
    }
}

impl From<Stop> for Refusal {
    fn from(stop: Stop) -> Self {
        Self::Ledger(stop)
    }
}

/// Прогон сломан: верить ему нельзя.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broken {
    /// Граница ведущего.
    Leader(medium::Error),
    Past,
}

impl From<medium::Error> for Broken {
    fn from(error: medium::Error) -> Self {
        Self::Leader(error)
    }
}

impl From<Past> for Broken {
    fn from(_: Past) -> Self {
        Self::Past
    }
}

/// Почему прогон кончился. Если причин несколько, действует верхняя.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    /// Наблюдатель ответил «стоп». Этот шаг законченным не отмечен.
    Observer,
    /// В очереди нет ничего, кроме событий высоты.
    Rest,
    /// Предел шагов или тактов.
    Limit,
}

/// Принятые записи, которые видит наблюдатель.
#[derive(Clone, Copy, Debug)]
pub struct Journals<'a> {
    pub a: &'a Journal,
    pub b: &'a Journal,
    pub d: &'a Journal,
}

#[derive(Clone, Debug)]
struct Queued {
    cause: Option<u64>,
    event: Event,
}

/// Граница ведущего после законченного шага: docs/d4/a19-verification.md#leader.
#[derive(Clone, Debug)]
struct Boundary {
    /// Последний законченный шаг.
    step: u64,
    queue: Queue<Queued>,
    fates: Fates,
    /// Только поданные X.
    senders: BTreeMap<OpId, Sender>,
    sender_halted: bool,
}

/// Память роли с журналом.
#[derive(Clone, Debug)]
struct Memory {
    ledger: Ledger,
    halted: bool,
}

/// Строка `request`, готовая к отправке.
#[derive(Clone, Debug)]
struct Row {
    request: Request,
    fee: Amount,
    fee_base: Amount,
}

/// Что шаг ставит в очередь. Судьбу и номер дают после упорядочивания.
enum Planned {
    Send { to: Party, message: Message },
    Put(Tick, Event),
}

type Plan = Vec<(Slot, Planned)>;

#[derive(Clone, Debug)]
pub struct Leader {
    ops: Vec<Operation>,
    /// K по каждой X до подачи.
    ready: BTreeMap<OpId, Sender>,
    rows: Vec<Row>,
    settings: Settings,
    y1: bool,
    max_steps: u64,
    max_ticks: u64,
    medium: Medium<Boundary>,
    a: Memory,
    b: Memory,
    d: Memory,
    /// Память D: кто ответил о применении.
    applied: BTreeMap<OpId, BTreeSet<Label>>,
}

/// Метки и числа начального набора: docs/d2/recovery.md#start и docs/d4/a19-verification.md#input.
fn settings() -> Result<Settings, FormError> {
    Ok(Settings {
        chain_id: Label::new("N")?,
        intent_v: Version::new(1)?,
        protection_v: Version::new(1)?,
        map: Number::new(5)?,
        rules_v: Version::new(1)?,
        epoch: Number::new(2)?,
    })
}

/// Право K обращаться к D.
fn authority() -> Result<Label, FormError> {
    Label::new("W")
}

/// Разрешение на X.
fn authorization() -> Result<Label, FormError> {
    Label::new("U1")
}

fn intent(settings: &Settings, op: &Operation, amount: Amount) -> Result<Intent, FormError> {
    Intent::new(IntentFields {
        chain_id: settings.chain_id.clone(),
        intent_v: settings.intent_v,
        kind: Kind::Transfer,
        source: Label::new(op.from.code())?,
        recipient: Label::new(op.to.code())?,
        amount,
        expiry: op.expiry,
        replay_key: op.replay_key.clone(),
        fee_limit: op.fee_limit,
        priority: Priority::Standard,
        mode: types::Mode::Model,
        protection_v: settings.protection_v,
    })
}

fn row(settings: &Settings, op: &Operation, line: &ExtraRequest) -> Result<Row, FormError> {
    let chain_id = settings.chain_id.clone();
    let (key, x) = (line.key.clone(), line.x.clone());
    let permit = line.authorized.then(authorization).transpose()?;
    Ok(match line.ask {
        Ask::Request {
            amount,
            fee,
            fee_base,
        } => {
            let intent = intent(settings, op, amount)?;
            Row {
                request: Request::submit(chain_id, authority()?, key, x, intent, permit, line.map)?,
                fee,
                fee_base,
            }
        }
        Ask::Status => Row {
            request: Request::status(chain_id, authority()?, key, x, op.expiry, permit, line.map),
            fee: op.fee,
            fee_base: op.fee_base,
        },
    })
}

/// Число не выше MAX: дальше него нет ни тактов, ни высот.
fn plus(value: Number, more: u64) -> Number {
    Number::new(value.get().saturating_add(more).min(MAX)).expect("не больше MAX")
}

fn after(tick: Tick, delay: u64) -> Tick {
    Tick(plus(tick.0, delay))
}

fn next_height(height: Height) -> Height {
    Height(plus(height.0, 1))
}

/// Сторона по метке участника. Других меток в привязке нет: их даёт [`intent`].
fn side(label: &Label) -> Party {
    Party::from_code(label.as_str()).expect("метка участника — код роли")
}

/// Место сообщения в шаге: к A, к B или ответ отправителю.
fn slot(to: Party) -> Slot {
    match to {
        Party::A => Slot::A(0),
        Party::B => Slot::B(0),
        // Сообщения к D и K в одном шаге не встречаются, поэтому место у них одно.
        Party::D | Party::K => Slot::Reply(0),
    }
}

fn send(plan: &mut Plan, to: Party, message: Message) {
    plan.push((slot(to), Planned::Send { to, message }));
}

impl Leader {
    pub fn new(input: &Input, mode: Mode) -> Result<Self, Refusal> {
        if let Some(fault) = input.faults.first() {
            return Err(Refusal::Unsupported(match fault {
                Fault::Stop(_) => "stop",
                Fault::Channel { .. } => "channel",
                Fault::Quorum(_) => "quorum",
                Fault::Process(_) => "process",
            }));
        }
        if !input.injects.is_empty() {
            return Err(Refusal::Unsupported("inject"));
        }
        let control = input.control.as_ref();
        if control.is_some_and(|control| control.point5.is_some()) {
            return Err(Refusal::Unsupported("point5"));
        }
        if input.max_steps > sender::LAST {
            return Err(Refusal::Unsupported("limit"));
        }
        let silent = control.is_some_and(|control| control.silent_k);
        let settings = settings()?;
        let mut start = Vec::new();
        let mut put = |kind, tick, event| start.push((kind, tick, Queued { cause: None, event }));
        let mut ready = BTreeMap::new();
        for op in &input.ops {
            let sender = Sender::new(
                intent(&settings, op, op.amount)?,
                op.x.clone(),
                authority()?,
                Label::new(&format!("R{}", op.x.0.as_str()))?,
                Some(authorization()?),
                settings.map,
                silent,
            )?;
            ready.insert(op.x.clone(), sender);
            put(Start::Operation, op.tick, Event::Submit(op.x.clone()));
        }
        let mut rows = Vec::new();
        for (number, line) in (1..).zip(&input.requests) {
            let op = input.ops.iter().find(|op| op.x == line.x);
            let op = op.ok_or(Refusal::Unsupported("request"))?;
            rows.push(row(&settings, op, line)?);
            put(
                Start::Request,
                line.tick,
                Event::Row(number, line.x.clone()),
            );
        }
        match &input.heights {
            Heights::Y1 => put(
                Start::Height,
                Tick(Number::new(HEIGHT_PERIOD)?),
                Event::Height(next_height(input.height)),
            ),
            Heights::None => {}
            Heights::Pairs(pairs) => {
                for &(tick, height) in pairs {
                    put(Start::Height, tick, Event::Height(height));
                }
            }
        }
        let participant = |role: Role, free| -> Result<Memory, Refusal> {
            let accepts = !input.no_credit.contains(&role);
            let ledger = Ledger::participant(Label::new(role.code())?, free, accepts)?;
            Ok(Memory {
                ledger,
                halted: false,
            })
        };
        Ok(Self {
            a: participant(Role::A, input.a)?,
            b: participant(Role::B, input.b)?,
            d: Memory {
                ledger: Ledger::decider(Label::new(Role::D.code())?, input.height)?,
                halted: false,
            },
            applied: BTreeMap::new(),
            medium: Medium::new(Boundary {
                step: 0,
                queue: Queue::start(start),
                fates: Fates::new(mode, input.seed, &input.decisions)?,
                senders: BTreeMap::new(),
                sender_halted: false,
            }),
            ops: input.ops.clone(),
            ready,
            rows,
            settings,
            y1: input.heights == Heights::Y1,
            max_steps: input.max_steps,
            max_ticks: input.max_ticks,
        })
    }

    /// Проводит шаги, пока прогон не кончится. Наблюдатель отвечает на каждый.
    pub fn run(
        &mut self,
        mut observe: impl FnMut(&Step, Journals<'_>) -> ControlFlow<()>,
    ) -> Result<End, Broken> {
        loop {
            if let Some(end) = self.end()? {
                return Ok(end);
            }
            let (step, next) = self.perform()?;
            if observe(&step, self.journals()).is_break() {
                return Ok(End::Observer);
            }
            self.medium.leader.replace(next)?;
        }
    }

    pub fn journals(&self) -> Journals<'_> {
        Journals {
            a: &self.medium.a,
            b: &self.medium.b,
            d: &self.medium.d,
        }
    }

    /// Роли и X, которые ещё не закрыты: K и D раньше A и B, X — в порядке операций.
    pub fn open(&self) -> Result<Vec<(Party, OpId)>, Broken> {
        let now = self.medium.leader.read()?;
        let parties = [Party::K, Party::D, Party::A, Party::B];
        Ok(parties
            .into_iter()
            .flat_map(|party| self.ops.iter().map(move |op| (party, op.x.clone())))
            .filter(|(party, x)| self.is_open(now, *party, x))
            .collect())
    }

    /// Причина закончить до следующего шага.
    fn end(&self) -> Result<Option<End>, Broken> {
        let now = self.medium.leader.read()?;
        if now
            .queue
            .events()
            .all(|(_, queued)| matches!(queued.event, Event::Height(_)))
        {
            return Ok(Some(End::Rest));
        }
        // Такт, равный пределу, ещё выполняют.
        let late = now
            .queue
            .events()
            .next()
            .is_some_and(|(tick, _)| tick.0.get() > self.max_ticks);
        Ok((now.step >= self.max_steps || late).then_some(End::Limit))
    }

    /// Работа роли по следующему событию. Прежняя граница остаётся в ячейке ведущего,
    /// новую записывают после ответа наблюдателя.
    fn perform(&mut self) -> Result<(Step, Boundary), Broken> {
        let mut next = self.medium.leader.read()?.clone();
        let (tick, order, queued) = next.queue.pop().expect("пустую очередь видит end");
        let Queued { cause, event } = queued;
        next.step += 1;

        let party = event.target();
        let mut plan = Plan::new();
        let result = if self.is_halted(&next, party) {
            Ok(None)
        } else {
            self.handle(&mut next, tick, &event, &mut plan)
        };
        let (record, halt) = match result {
            Ok(record) => (record, None),
            Err(halt) => {
                match party {
                    Party::A => self.a.halted = true,
                    Party::B => self.b.halted = true,
                    Party::D => self.d.halted = true,
                    Party::K => next.sender_halted = true,
                }
                (None, Some(halt))
            }
        };
        if let Event::Height(height) = event {
            let recorded = self.decider().height;
            let again = if self.y1 {
                Some((HEIGHT_PERIOD, next_height(recorded)))
            } else {
                (recorded < height).then_some((1, height))
            };
            if let Some((delay, height)) = again {
                let event = Event::Height(height);
                plan.push((Slot::Height, Planned::Put(after(tick, delay), event)));
            }
        }
        if let Some(x) = event.x()
            && !self.is_halted(&next, party)
            && self.is_open(&next, party, x)
            && !next.queue.events().any(
                |(_, queued)| matches!(&queued.event, Event::Timer(p, y) if *p == party && y == x),
            )
        {
            let place = self.ops.iter().position(|op| op.x == *x);
            let place = place.expect("X взята из op");
            let timer = Event::Timer(party, x.clone());
            plan.push((Slot::Retry(place), Planned::Put(after(tick, RETRY), timer)));
        }

        let cause_here = Some(next.step);
        let mut sent = Vec::new();
        for planned in in_step_order(plan) {
            match planned {
                Planned::Put(at, event) => {
                    next.queue.push(
                        at,
                        Queued {
                            cause: cause_here,
                            event,
                        },
                    )?;
                }
                Planned::Send { to, message } => {
                    let kind = Label::new(message.kind()).expect("вид сообщения — метка");
                    let x = message.x().clone();
                    let (key, fate) = next.fates.send(kind, party, to, x, tick);
                    let arrival = |delay| after(tick, delay);
                    let first = (!fate.lost).then(|| arrival(fate.delay));
                    let second = fate.copy.map(arrival);
                    let event = Event::Message(key.clone(), message.clone());
                    next.queue.send(
                        Queued {
                            cause: cause_here,
                            event,
                        },
                        first,
                        second,
                        false,
                    )?;
                    sent.push(Sent {
                        key,
                        message,
                        fate,
                        first,
                        second,
                    });
                }
            }
        }
        let step = Step {
            number: next.step,
            tick,
            order,
            cause,
            event,
            record,
            stop: None,
            halt,
            sent,
        };
        Ok((step, next))
    }

    /// Переход работающей роли. При остановке записи и отправок нет.
    fn handle(
        &mut self,
        next: &mut Boundary,
        tick: Tick,
        event: &Event,
        plan: &mut Plan,
    ) -> Result<Option<RecordKind>, Halt> {
        match event {
            Event::Submit(x) => {
                let sender = self.ready[x].clone();
                let request = Box::new(sender.submit_request());
                next.senders.insert(x.clone(), sender);
                self.ask_decider(plan, request);
                Ok(None)
            }
            Event::Row(number, _) => {
                let row = self.rows[number - 1].clone();
                let message = Message::Request {
                    request: Box::new(row.request),
                    fee: row.fee,
                    fee_base: row.fee_base,
                    source: Source::Row(*number),
                };
                send(plan, Party::D, message);
                Ok(None)
            }
            // Эти события ставят отказы, которым `new` пока отказывает.
            Event::Restart(_) | Event::QuorumDown | Event::QuorumUp => Ok(None),
            Event::Check(x) => self.decide(tick, decision::Event::Check(x.clone()), plan),
            Event::Height(height) => self.decide(tick, decision::Event::Height(*height), plan),
            Event::Timer(party, x) => {
                // По закрытой X переходы сами ничего не дают.
                let op_id = x.clone();
                match party {
                    Party::A => self.participate(Role::A, participant::Event::Timeout(op_id), plan),
                    Party::B => self.participate(Role::B, participant::Event::Timeout(op_id), plan),
                    Party::D => {
                        let applied = self.applied.get(x).cloned().unwrap_or_default();
                        self.decide(tick, decision::Event::Timeout { op_id, applied }, plan)
                    }
                    Party::K => self.step_sender(next, x, sender::Input::Timeout, plan),
                }
            }
            Event::Message(key, message) => match message {
                Message::Request {
                    request,
                    fee,
                    fee_base,
                    source,
                } => {
                    let step =
                        intake::receive(&self.d.ledger, &self.settings, request, *fee, *fee_base)?;
                    self.finish_decider(tick, step, Some((request.op_id(), *source)), plan)
                }
                Message::ToDecider(message) => {
                    let event = decision::Event::Message(message.clone());
                    let record = self.decide(tick, event, plan)?;
                    if let ToDecider::Applied {
                        op_id, participant, ..
                    } = message
                    {
                        let answered = self.applied.entry(op_id.clone()).or_default();
                        answered.insert(participant.clone());
                    }
                    Ok(record)
                }
                Message::ToParticipant(message) => {
                    let role = if key.to == Party::A { Role::A } else { Role::B };
                    self.participate(role, participant::Event::Message(message.clone()), plan)
                }
                Message::Ask(op_id) => {
                    let side = if key.to == Party::A { Role::A } else { Role::B };
                    let state = self.participant(side);
                    let applied = match state.operations.get(op_id).map(|o| &o.phase) {
                        Some(Phase::Applied(outcome)) => Some(*outcome),
                        _ => None,
                    };
                    let op_id = op_id.clone();
                    let message = Message::State {
                        op_id,
                        side,
                        applied,
                    };
                    send(plan, Party::K, message);
                    Ok(None)
                }
                Message::Reply {
                    source: Source::Row(_),
                    ..
                } => Ok(None),
                Message::Reply {
                    op_id, reply, map, ..
                } => {
                    let input = sender::Input::Decider {
                        answer: reply.answer,
                        // Высоту K читает только у «X не привязана», а у статуса она есть всегда.
                        height: reply
                            .read
                            .map_or(self.decider().height, |(_, height)| height),
                        map: *map,
                    };
                    self.step_sender(next, op_id, input, plan)
                }
                Message::State {
                    op_id,
                    side,
                    applied,
                } => {
                    let side = Label::new(side.code()).expect("код роли — метка");
                    let applied = *applied;
                    self.step_sender(next, op_id, sender::Input::Side { side, applied }, plan)
                }
            },
        }
    }

    /// Запрос самой K. Комиссия — из операции.
    fn ask_decider(&self, plan: &mut Plan, request: Box<Request>) {
        let op = self.ops.iter().find(|op| op.x == *request.op_id());
        let op = op.expect("X взята из op");
        let message = Message::Request {
            fee: op.fee,
            fee_base: op.fee_base,
            source: Source::Sender,
            request,
        };
        send(plan, Party::D, message);
    }

    fn step_sender(
        &self,
        next: &mut Boundary,
        x: &OpId,
        input: sender::Input,
        plan: &mut Plan,
    ) -> Result<Option<RecordKind>, Halt> {
        let sender = next
            .senders
            .get_mut(x)
            .expect("K получает только ответы на свои запросы");
        match sender.step(input) {
            sender::Output::Request(request) => self.ask_decider(plan, request),
            sender::Output::Ask(sides) => {
                for label in &sides {
                    send(plan, side(label), Message::Ask(x.clone()));
                }
            }
            sender::Output::Wait => {}
            sender::Output::Stop => return Err(Halt::Sender(sender.state().clone())),
        }
        Ok(None)
    }

    fn participate(
        &mut self,
        role: Role,
        event: participant::Event,
        plan: &mut Plan,
    ) -> Result<Option<RecordKind>, Halt> {
        let step = participant::step(&self.memory(role).ledger, event)?;
        let record = step.record.as_ref().map(Content::kind);
        // Ответ из записи участника переход уже положил в `send`.
        self.accept(role, step.record)?;
        for message in step.send {
            send(plan, Party::D, Message::ToDecider(message));
        }
        Ok(record)
    }

    /// Событие D, кроме запроса клиента.
    fn decide(
        &mut self,
        tick: Tick,
        event: decision::Event,
        plan: &mut Plan,
    ) -> Result<Option<RecordKind>, Halt> {
        let step = decision::step(&self.d.ledger, &self.settings, event)?;
        self.finish_decider(tick, step, None, plan)
    }

    /// Запись D, её ответы и проверки итога. `asked` — X и источник запроса, на который отвечают.
    fn finish_decider(
        &mut self,
        tick: Tick,
        step: Transition<FromDecider>,
        asked: Option<(&OpId, Source)>,
        plan: &mut Plan,
    ) -> Result<Option<RecordKind>, Halt> {
        let record = step.record.as_ref().map(Content::kind);
        let counted = match &step.record {
            Some(Content::Evidence { op_id, .. }) => Some(op_id.clone()),
            _ => None,
        };
        let map = self.settings.map;
        let answer = |plan: &mut Plan, reply, map| {
            let (op_id, source) = asked.expect("ответ клиенту даёт только запрос");
            let op_id = op_id.clone();
            let message = Message::Reply {
                op_id,
                reply,
                map,
                source,
            };
            send(plan, Party::K, message);
        };
        if let Some(reply) = self.accept(Role::D, step.record)? {
            answer(plan, reply, map);
        }
        for message in step.send {
            match message {
                FromDecider::Participant { to, message } => {
                    send(plan, side(&to), Message::ToParticipant(message));
                }
                FromDecider::Reply(reply) => answer(plan, reply, map),
                FromDecider::StaleMap { map } => {
                    let reply = Reply {
                        answer: Answer::StaleMap,
                        read: None,
                    };
                    answer(plan, reply, map);
                }
            }
        }
        let checks = match record {
            Some(RecordKind::Height) => self.expired()?,
            _ => counted.into_iter().collect(),
        };
        for (place, x) in checks.into_iter().enumerate() {
            plan.push((Slot::Check(place), Planned::Put(tick, Event::Check(x))));
        }
        Ok(record)
    }

    /// X без итога, у которых срок прошёл, в порядке привязки.
    fn expired(&self) -> Result<Vec<OpId>, Halt> {
        let decider = self.decider();
        Ok(self
            .medium
            .d
            .accepted()?
            .iter()
            .filter_map(|record| match &record.content {
                Content::Bind { binding, .. } => Some(binding),
                _ => None,
            })
            .filter(|binding| decider.height > binding.intent.fields().expiry.height())
            .map(|binding| binding.op_id.clone())
            .filter(|x| !decider.results.contains_key(x))
            .collect())
    }

    /// Запись по порядку docs/d2/a11-data.md#a11-2. Память меняют последней.
    fn accept(&mut self, role: Role, content: Option<Content>) -> Result<Option<Reply>, Halt> {
        let Some(content) = content else {
            return Ok(None);
        };
        let (journal, memory) = match role {
            Role::A => (&mut self.medium.a, &mut self.a),
            Role::B => (&mut self.medium.b, &mut self.b),
            Role::D => (&mut self.medium.d, &mut self.d),
        };
        let record = memory.ledger.propose(content)?;
        // Свёртка раньше записи: негодную запись роль не примет.
        let (ledger, reply) = memory.ledger.clone().accept(record.clone())?;
        journal.write_until(record, Point::Committed)?;
        memory.ledger = ledger;
        Ok(reply)
    }

    fn memory(&self, role: Role) -> &Memory {
        match role {
            Role::A => &self.a,
            Role::B => &self.b,
            Role::D => &self.d,
        }
    }

    fn participant(&self, role: Role) -> &Participant {
        match self.memory(role).ledger.role() {
            state::Role::Participant(participant) => participant,
            state::Role::Decider(_) => unreachable!("A и B — участники"),
        }
    }

    fn decider(&self) -> &Decider {
        match self.d.ledger.role() {
            state::Role::Decider(decider) => decider,
            state::Role::Participant(_) => unreachable!("D ведёт журнал решений"),
        }
    }

    fn is_halted(&self, now: &Boundary, party: Party) -> bool {
        match party {
            Party::A => self.a.halted,
            Party::B => self.b.halted,
            Party::D => self.d.halted,
            Party::K => now.sender_halted,
        }
    }

    /// Открыта ли X у роли: таблица docs/d4/a19-verification.md#roles.
    fn is_open(&self, now: &Boundary, party: Party, x: &OpId) -> bool {
        let prepared = |role| {
            let operation = self.participant(role).operations.get(x);
            operation.is_some_and(|o| !matches!(o.phase, Phase::Applied(_)))
        };
        match party {
            Party::A => prepared(Role::A),
            Party::B => prepared(Role::B),
            Party::D => self.decider().bindings.get(x).is_some_and(|binding| {
                let answered = self.applied.get(x).map_or(0, BTreeSet::len);
                answered < binding.members.as_slice().len()
            }),
            Party::K => now
                .senders
                .get(x)
                .is_some_and(|sender| !matches!(sender.state(), State::Done(_) | State::Closed)),
        }
    }
}
