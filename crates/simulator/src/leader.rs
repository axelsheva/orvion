//! Ведущий: одна очередь для A, B, D и K. Шаг роли — docs/d4/a19-verification.md#roles.
//! Ответ ставят в очередь только после принятой записи.

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, VecDeque};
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
use crate::inject;
use crate::input::{Ask, ExtraRequest, Fault, Heights, Input};
use crate::medium::{self, Journal, Medium, Point};
use crate::model::{MessageKey, Operation, Party, Role, RoleStop, StopAt};
use crate::sender::{self, Sender, State};

/// Числа Y1: docs/d4/a19-verification.md#y1.
const RETRY: u64 = 25;
const HEIGHT_PERIOD: u64 = 10;
/// Такт F: с него роли не останавливаются.
const FAULTS_END: u64 = 400;

/// Прогон не начат.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Эту часть входа ведущий ещё не исполняет.
    Unsupported(&'static str),
    NoSeed,
    /// Строка `inject` с этим номером, от 1.
    Inject(usize),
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
    /// Сколько событий приняла каждая роль, пока работала.
    taken: BTreeMap<Role, u64>,
    /// Строки `fault stop`, которые уже сработали: место среди отказов входа.
    fired: BTreeSet<usize>,
    /// Роли, которые стоят до события «Перезапуск».
    standing: BTreeSet<Role>,
    /// Сколько потерь кворума D идёт сейчас.
    losses: usize,
    /// Участники, которых остановила клетка «Остановка» или ошибка носителя. Они не возвращаются.
    halted: BTreeSet<Party>,
    /// «Перезапуск» после возврата процесса: идёт раньше очереди, номер постановки берёт при выходе.
    restarts: VecDeque<Queued>,
}

/// Память роли с журналом.
#[derive(Clone, Debug)]
struct Memory {
    /// Состояние до первой записи: от него сворачивают журнал.
    start: Ledger,
    ledger: Ledger,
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

/// Такт шага и точка, до которой дойдёт его запись. Без остановки это [`Point::Committed`].
#[derive(Clone, Copy)]
struct Turn {
    tick: Tick,
    until: Point,
}

#[derive(Clone, Debug)]
pub struct Leader {
    ops: Vec<Operation>,
    faults: Vec<Fault>,
    point5: Option<MessageKey>,
    /// K по каждой X до подачи.
    ready: BTreeMap<OpId, Sender>,
    rows: Vec<Row>,
    settings: Settings,
    y1: bool,
    max_steps: u64,
    max_ticks: u64,
    medium: Medium<Boundary>,
    /// Наибольшая очередь прогона. На прогон не влияет, её берут замеры.
    longest: usize,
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
        homes: (),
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

/// Роль с журналом. У K его нет.
fn role(party: Party) -> Option<Role> {
    match party {
        Party::A => Some(Role::A),
        Party::B => Some(Role::B),
        Party::D => Some(Role::D),
        Party::K => None,
    }
}

/// Точка остановки по номеру из входа. Числа вне 1–5 вход не принимает.
fn point(number: u8) -> Point {
    match number {
        1 => Point::Nothing,
        2 => Point::TornBody,
        3 => Point::WholeBody,
        4 => Point::Committed,
        _ => Point::Sent,
    }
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
        let control = input.control.as_ref();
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
        for fault in &input.faults {
            if let Fault::Quorum(loss) = fault {
                put(Start::Quorum, loss.from, Event::QuorumDown);
                put(Start::Quorum, loss.until, Event::QuorumUp);
            }
        }
        for (number, line) in (1..).zip(&input.injects) {
            let binding = |x: &OpId, amount| {
                let op = input.ops.iter().find(|op| op.x == *x)?;
                let intent = intent(&settings, op, amount).ok()?;
                let decider = Label::new(Role::D.code()).ok()?;
                let (fee, base) = (op.fee, op.fee_base);
                intake::binding(&settings, decider, x.clone(), intent, fee, base).ok()
            };
            let event = inject::read(line, input.profile, settings.map, binding)
                .map_err(|_| Refusal::Inject(number))?;
            // До подачи X состояния K по ней нет.
            let submitted = |x: &OpId| {
                input
                    .ops
                    .iter()
                    .any(|op| op.x == *x && op.tick <= line.tick)
            };
            if line.to == Party::K && !event.x().is_some_and(submitted) {
                return Err(Refusal::Inject(number));
            }
            put(Start::Inject, line.tick, event);
        }
        let memory = |ledger: Ledger| Memory {
            start: ledger.clone(),
            ledger,
        };
        let participant = |role: Role, free| -> Result<Memory, Refusal> {
            let accepts = !input.no_credit.contains(&role);
            let ledger = Ledger::participant(Label::new(role.code())?, free, accepts)?;
            Ok(memory(ledger))
        };
        let queue = Queue::start(start);
        Ok(Self {
            longest: queue.waiting(),
            a: participant(Role::A, input.a)?,
            b: participant(Role::B, input.b)?,
            d: memory(Ledger::decider(Label::new(Role::D.code())?, input.height)?),
            applied: BTreeMap::new(),
            medium: Medium::new(Boundary {
                step: 0,
                queue,
                fates: Fates::new(mode, input.seed, &input.decisions)?,
                senders: BTreeMap::new(),
                taken: BTreeMap::new(),
                fired: BTreeSet::new(),
                standing: BTreeSet::new(),
                losses: 0,
                halted: BTreeSet::new(),
                restarts: VecDeque::new(),
            }),
            ops: input.ops.clone(),
            faults: input.faults.clone(),
            point5: control.and_then(|control| control.point5.clone()),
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
            self.longest = self.longest.max(next.queue.waiting());
            self.medium.leader.replace(next)?;
        }
    }

    /// Сколько событий ждали одновременно, самое большее: до первого шага и после каждого.
    pub fn longest_queue(&self) -> usize {
        self.longest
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

    /// Решения входа, которые прогон не использовал, по порядку ключей.
    pub fn unused(&self) -> Result<Vec<MessageKey>, Broken> {
        let now = self.medium.leader.read()?;
        Ok(now.fates.unused().cloned().collect())
    }

    /// Причина закончить до следующего шага.
    fn end(&self) -> Result<Option<End>, Broken> {
        let now = self.medium.leader.read()?;
        // Такт «Перезапусков» — такт шага, который уже выполнен: проверяют только число шагов.
        if !now.restarts.is_empty() {
            return Ok((now.step >= self.max_steps).then_some(End::Limit));
        }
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

    /// Шаг до ответа наблюдателя. `fault process` останавливает процесс после работы роли
    /// и до отметки ведущего: docs/d4/a19-verification.md#leader.
    fn perform(&mut self) -> Result<(Step, Boundary), Broken> {
        let (step, next) = self.attempt()?;
        if !self.faults.contains(&Fault::Process(step.number)) {
            return Ok((step, next));
        }
        self.return_process();
        let (step, mut next) = self.attempt()?;
        next.restarts = [Role::A, Role::B, Role::D]
            .map(Event::Restart)
            .into_iter()
            .filter(|event| self.works(&next, event.target()))
            .map(|event| Queued {
                cause: Some(step.number),
                event,
            })
            .collect();
        Ok((step, next))
    }

    /// Возврат процесса: память ролей собирают из журналов, граница ведущего прежняя.
    fn return_process(&mut self) {
        self.applied.clear();
        for role in [Role::A, Role::B, Role::D] {
            let (journal, memory) = self.own(role);
            // Ошибку носителя назовёт первое событие роли.
            let ledger = journal.recover(memory.start.clone());
            memory.ledger = ledger.unwrap_or_else(|_| memory.start.clone());
        }
    }

    /// Работа роли по следующему событию. Прежняя граница остаётся в ячейке ведущего,
    /// новую записывают после ответа наблюдателя.
    fn attempt(&mut self) -> Result<(Step, Boundary), Broken> {
        let mut next = self.medium.leader.read()?.clone();
        let (tick, order, queued) = match next.restarts.pop_front() {
            Some(queued) => (next.queue.now(), next.queue.skip(), queued),
            None => next.queue.pop().expect("пустую очередь видит end"),
        };
        let Queued { cause, event } = queued;
        next.step += 1;

        let party = event.target();
        let mut plan = Plan::new();
        let (record, stop, halt) = match self.take(&mut next, tick, &event, &mut plan) {
            Ok((record, stop)) => (record, stop, None),
            Err(halt) => {
                next.halted.insert(party);
                (None, None, Some(halt))
            }
        };
        if let Some(stop) = stop {
            self.stop(&mut next, tick, stop, &mut plan);
        }
        if let Event::Height(height) = event {
            let recorded = self.decider().height;
            let again = if self.y1 {
                // Незаписанная высота выходит снова, даже если журнал D прочитать нельзя.
                let unrecorded = recorded < height;
                let next = if unrecorded {
                    height
                } else {
                    next_height(recorded)
                };
                Some((HEIGHT_PERIOD, next))
            } else {
                (recorded < height).then_some((1, height))
            };
            if let Some((delay, height)) = again {
                let event = Event::Height(height);
                plan.push((Slot::Height, Planned::Put(after(tick, delay), event)));
            }
        }
        // «Перезапуск» касается всех X роли, другое событие — своей.
        let all = matches!(event, Event::Restart(_) | Event::QuorumUp);
        for (place, x) in self.ops.iter().map(|op| &op.x).enumerate() {
            if (all || event.x() == Some(x))
                && self.works(&next, party)
                && self.is_open(&next, party, x)
                && !next.queue.events().any(
                    |(_, queued)| matches!(&queued.event, Event::Timer(p, y) if *p == party && y == x),
                )
            {
                let timer = Event::Timer(party, x.clone());
                plan.push((Slot::Retry(place), Planned::Put(after(tick, RETRY), timer)));
            }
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
                    let closed = self.is_closed(party, to, tick);
                    let arrival = |delay| after(tick, delay);
                    let first = (!fate.lost && !closed).then(|| arrival(fate.delay));
                    let second = fate.copy.filter(|_| !closed).map(arrival);
                    let event = Event::Message(key.clone(), message.clone());
                    next.queue.send(
                        Queued {
                            cause: cause_here,
                            event,
                        },
                        first,
                        second,
                        closed,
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
            stop: stop.map(|stop| point(stop.point)),
            halt,
            sent,
        };
        Ok((step, next))
    }

    /// Отдаёт событие роли и называет её запись и плановую остановку.
    /// Событие, которое пропало у роли, — пустой шаг.
    fn take(
        &mut self,
        next: &mut Boundary,
        tick: Tick,
        event: &Event,
        plan: &mut Plan,
    ) -> Result<(Option<RecordKind>, Option<RoleStop>), Halt> {
        let party = event.target();
        match event {
            Event::Restart(role) => {
                next.standing.remove(role);
                let (journal, memory) = self.own(*role);
                memory.ledger = journal.recover(memory.start.clone())?;
            }
            Event::QuorumDown => next.losses += 1,
            Event::QuorumUp => next.losses -= 1,
            Event::Spoil(..) => return Ok((None, None)),
            _ => {}
        }
        if !self.works(next, party) {
            return Ok((None, None));
        }
        let mut turn = Turn {
            tick,
            until: Point::Committed,
        };
        let Some(role) = role(party) else {
            return Ok((self.handle(next, turn, event, plan)?, None));
        };
        let records = self.own(role).0.accepted()?.len() as u64;
        if matches!(event, Event::Restart(_) | Event::QuorumUp) {
            self.restart(role, turn, plan)?;
            return Ok((None, None));
        }
        let taken = next.taken.entry(role).or_default();
        *taken += 1;
        let taken = *taken;
        // Из двух строк на одном событии действует первая.
        let due = |now: &[StopAt]| {
            let mut rows = self.faults.iter().enumerate();
            rows.find_map(|(row, fault)| match fault {
                Fault::Stop(stop)
                    if stop.role == role
                        && now.contains(&stop.at)
                        && !next.fired.contains(&row)
                        && tick.0.get() < FAULTS_END =>
                {
                    Some((row, *stop))
                }
                _ => None,
            })
        };
        let on_event = due(&[StopAt::Event(taken)]);
        let on_record = due(&[StopAt::Event(taken), StopAt::Record(records + 1)]);
        if let Some((_, stop)) = on_record {
            turn.until = point(stop.point);
        }
        let record = self.handle(next, turn, event, plan)?;
        let stop = if record.is_some() {
            on_record
        } else {
            on_event
        };
        let Some((row, stop)) = stop else {
            return Ok((record, None));
        };
        next.fired.insert(row);
        let record = record.filter(|_| turn.until >= Point::Committed);
        Ok((record, Some(stop)))
    }

    /// Плановая остановка в конце шага: память и своё в очереди пропали, возврат поставлен.
    /// В точке 5 из сообщений остаётся одно, раньше неё — ни одного.
    fn stop(&mut self, next: &mut Boundary, tick: Tick, stop: RoleStop, plan: &mut Plan) {
        let role = stop.role;
        let sends = plan
            .iter()
            .enumerate()
            .filter_map(|(place, (slot, planned))| match planned {
                Planned::Send { to, message } => Some((*slot, (place, *to, message))),
                Planned::Put(..) => None,
            });
        let sends = in_step_order(sends.collect());
        let from = Event::Restart(role).target();
        let named = sends.iter().find(|(_, to, message)| {
            let kind = Label::new(message.kind()).expect("вид сообщения — метка");
            let key = next.fates.next_key(kind, from, *to, message.x().clone());
            self.point5.as_ref() == Some(&key)
        });
        let sent = named.or(sends.first()).map(|&(place, ..)| place);
        let sent = sent.filter(|_| point(stop.point) == Point::Sent);
        let mut place = 0..;
        plan.retain(|_| place.next() == sent);

        if role == Role::D {
            self.applied.clear();
        }
        next.standing.insert(role);
        next.queue.retain(|queued| match &queued.event {
            Event::Timer(party, _) => *party != from,
            Event::Check(_) => role != Role::D,
            _ => true,
        });
        let back = Planned::Put(after(tick, stop.duration), Event::Restart(role));
        plan.push((Slot::Return, back));
    }

    /// Строка «Перезапуск» для каждой X роли по первой записи, у D — по привязке.
    fn restart(&mut self, role: Role, turn: Turn, plan: &mut Plan) -> Result<(), Halt> {
        let mut known: Vec<OpId> = Vec::new();
        for record in self.own(role).0.accepted()? {
            let x = match &record.content {
                Content::Bind { binding, .. }
                | Content::Prepare { binding, .. }
                | Content::Refuse { binding, .. } => &binding.op_id,
                Content::Apply { op_id, .. } => op_id,
                _ => continue,
            };
            if !known.contains(x) {
                known.push(x.clone());
            }
        }
        for (place, x) in known.into_iter().enumerate() {
            let mut own = Plan::new();
            if role == Role::D {
                self.decide(turn, decision::Event::Restart(x.clone()), &mut own)?;
                if !self.decider().results.contains_key(&x) {
                    own.push((Slot::Check(0), Planned::Put(turn.tick, Event::Check(x))));
                }
            } else {
                self.participate(role, turn, participant::Event::Restart(x), &mut own)?;
            }
            plan.extend(
                own.into_iter()
                    .map(|(slot, planned)| (slot.of(place), planned)),
            );
        }
        Ok(())
    }

    /// Переход работающей роли. При остановке записи и отправок нет.
    fn handle(
        &mut self,
        next: &mut Boundary,
        turn: Turn,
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
            Event::Restart(_) | Event::QuorumDown | Event::QuorumUp | Event::Spoil(..) => {
                unreachable!("события отказов и правку разбирает take")
            }
            Event::Check(x) => self.decide(turn, decision::Event::Check(x.clone()), plan),
            Event::Height(height) => self.decide(turn, decision::Event::Height(*height), plan),
            Event::Timer(party, x) => {
                // По закрытой X переходы сами ничего не дают.
                let op_id = x.clone();
                match party {
                    Party::A => {
                        self.participate(Role::A, turn, participant::Event::Timeout(op_id), plan)
                    }
                    Party::B => {
                        self.participate(Role::B, turn, participant::Event::Timeout(op_id), plan)
                    }
                    Party::D => {
                        let applied = self.applied.get(x).cloned().unwrap_or_default();
                        self.decide(turn, decision::Event::Timeout { op_id, applied }, plan)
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
                    self.finish_decider(turn, step, Some((request.op_id(), *source)), plan)
                }
                Message::ToDecider(message) => {
                    let event = decision::Event::Message(message.clone());
                    let record = self.decide(turn, event, plan)?;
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
                    self.participate(
                        role,
                        turn,
                        participant::Event::Message(message.clone()),
                        plan,
                    )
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
        turn: Turn,
        event: participant::Event,
        plan: &mut Plan,
    ) -> Result<Option<RecordKind>, Halt> {
        let step = participant::step(&self.memory(role).ledger, event)?;
        let record = step.record.as_ref().map(Content::kind);
        // Ответ из записи участника переход уже положил в `send`.
        self.accept(role, step.record, turn.until)?;
        for message in step.send {
            send(plan, Party::D, Message::ToDecider(message));
        }
        Ok(record)
    }

    /// Событие D, кроме запроса клиента.
    fn decide(
        &mut self,
        turn: Turn,
        event: decision::Event,
        plan: &mut Plan,
    ) -> Result<Option<RecordKind>, Halt> {
        let step = decision::step(&self.d.ledger, &self.settings, event)?;
        self.finish_decider(turn, step, None, plan)
    }

    /// Запись D, её ответы и проверки итога. `asked` — X и источник запроса, на который отвечают.
    fn finish_decider(
        &mut self,
        turn: Turn,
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
        if let Some(reply) = self.accept(Role::D, step.record, turn.until)? {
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
            plan.push((Slot::Check(place), Planned::Put(turn.tick, Event::Check(x))));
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

    /// Журнал и память роли.
    fn own(&mut self, role: Role) -> (&mut Journal, &mut Memory) {
        match role {
            Role::A => (&mut self.medium.a, &mut self.a),
            Role::B => (&mut self.medium.b, &mut self.b),
            Role::D => (&mut self.medium.d, &mut self.d),
        }
    }

    /// Запись по порядку docs/d2/a11-data.md#a11-2 до точки `until`. Память меняют последней:
    /// она всегда равна свёртке принятых записей, и у стоящей роли тоже.
    fn accept(
        &mut self,
        role: Role,
        content: Option<Content>,
        until: Point,
    ) -> Result<Option<Reply>, Halt> {
        let Some(content) = content else {
            return Ok(None);
        };
        let (journal, memory) = self.own(role);
        let record = memory.ledger.propose(content)?;
        // Свёртка раньше записи: негодную запись роль не примет.
        let (ledger, reply) = memory.ledger.clone().accept(record.clone())?;
        journal.write_until(record, until)?;
        if until < Point::Committed {
            return Ok(None);
        }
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
            state::Role::Decider(_) | state::Role::Committee(..) => {
                unreachable!("A и B — участники")
            }
        }
    }

    fn decider(&self) -> &Decider {
        match self.d.ledger.role() {
            state::Role::Decider(decider) => decider,
            state::Role::Participant(_) | state::Role::Committee(..) => {
                unreachable!("D ведёт журнал решений")
            }
        }
    }

    /// Принимает ли участник события: не остановлен, не стоит, а у D есть кворум.
    fn works(&self, now: &Boundary, party: Party) -> bool {
        let stands = role(party).is_some_and(|role| now.standing.contains(&role));
        !now.halted.contains(&party) && !stands && !(party == Party::D && now.losses > 0)
    }

    /// Закрыт ли канал для отправки на этом такте.
    fn is_closed(&self, sender: Party, receiver: Party, tick: Tick) -> bool {
        self.faults.iter().any(|fault| {
            matches!(*fault, Fault::Channel { from, to, since, until }
                if (from, to) == (sender, receiver) && since <= tick && tick < until)
        })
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
