//! Четыре валидатора в одном процессе. Сеть и таймеры — очередь событий, порядок задаёт seed.

use crate::core::*;
use crate::model::State as Disk;
use crate::node::{
    Bug, Clock, Config, Deny, Halt, Msg, Node, Out, Outside, Slot, author, contents,
    create_journal, is_signed, read_journal, slot,
};
use crate::tap::{Kind, Point, Tap};
use format::block::{Proposal, ProposalMessage, Vote, VoteKind};
use format::record::Hash;
use format::votes::{AlienMessage, Message, VoteData};
use format::write;
use std::cell::RefCell;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, HashSet};
use std::rc::Rc;

/// Высоты, которые обязан решить каждый работающий валидатор. Останавливают на первых двух.
pub const GOAL: u64 = 3;
pub const STOP_BELOW: u64 = 3;
/// Предел событий после последней остановки. Записан до прогона.
pub const EVENTS: u64 = 6_000;

const DOWN: u64 = 15;
const OBSERVE: u64 = 40;
const REPEAT: u64 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum History {
    /// Ничего не мешает.
    Simple,
    /// Предложения первого раунда высоты 1 не доходят.
    SilentLeader,
    /// В раунде 0 блокировку ставит только этот узел, остальные голосуют пусто.
    Locked(u8),
    /// Как `Locked`, но рассылка кворума раунда 0 не доходит до времени 2000, доходит только ответ на запрос.
    /// Навсегда терять её нельзя: A08 обещает решение, только если кворум доходит до всех.
    Asked(u8),
    /// Все поставили блокировку, но голоса раунда 0 до времени 200 не доходят.
    AllLocked,
    /// Предложение раунда 0 приходит после таймера.
    Late,
    /// Допуск пропадает у подписи этого вида и возвращается.
    Denied(Kind),
    /// Останавливаемый узел отрезан, пока остальные проходят раунды без решения.
    Rounds,
    /// Останавливаемый узел отрезан, пока остальные решают высоты.
    Behind,
    /// Узел 1 — нарушитель: много предложений в раунде и голоса обеим сторонам.
    Byzantine,
    /// То же, и нарушитель шлёт тела без предложений в раунд, который ведёт останавливаемый узел.
    LooseBodies,
}

#[derive(Clone, Copy, Debug)]
pub struct Scenario {
    pub history: History,
    pub victim: u8,
    /// Без остановленного узла кворума нет: один из остальных выключен.
    pub three: bool,
    /// Останавливают весь комитет.
    pub all: bool,
    pub size: usize,
    pub seed: u64,
    pub bug: Bug,
}

impl Scenario {
    pub fn name(&self) -> String {
        format!(
            "{:?} узел {} {}{} часть {} seed {}{}",
            self.history,
            self.victim,
            if self.three {
                "трое"
            } else {
                "четверо"
            },
            if self.all { " стоп всем" } else { "" },
            self.size / 4_096,
            self.seed,
            if self.bug == Bug::None {
                String::new()
            } else {
                format!(" ошибка {:?}", self.bug)
            }
        )
    }

    /// Кто выключен и с какого времени.
    fn off(&self) -> Option<(u8, u64)> {
        if !self.three {
            return None;
        }
        match self.history {
            History::SilentLeader => Some((1, 0)),
            // Он нужен в раунде 0: без пустого голоса раунд не кончился бы без решения.
            History::Locked(_) | History::Asked(_) => Some((3, 165)),
            History::Byzantine | History::LooseBodies => None,
            _ => Some((3, 0)),
        }
    }

    fn has_byzantine(&self) -> bool {
        matches!(self.history, History::Byzantine | History::LooseBodies)
    }
}

pub struct Stop {
    pub event: u64,
    /// Наружу вышло то, что вышло не позже этой точки.
    pub point: usize,
    pub disk: Disk,
}

/// Точки одного события останавливаемого узла.
pub struct Trace {
    pub event: u64,
    pub points: Vec<Point>,
    /// Для каждой точки — сколько сообщений и таймеров уже вышло.
    pub out: Vec<usize>,
}

#[derive(Debug, Default)]
pub struct Outcome {
    pub fault: Option<String>,
    /// Один ключ отправил два разных сообщения на одни h, r и вид.
    pub double: bool,
    /// Событий после последней остановки.
    pub events: u64,
    /// Наибольший раунд, в котором решена высота.
    pub round: u64,
    /// После остановки всех в трёх журналах стояла блокировка на одном блоке.
    pub was_locked: bool,
}

enum Event {
    Open(u8),
    Admit(u8, u64),
    Deliver {
        to: u8,
        from: u8,
        msg: Rc<Msg>,
    },
    Timer {
        node: u8,
        life: u64,
        clock: Clock,
        number: u64,
    },
    Repeat(u8, u64),
}

struct Item {
    time: u64,
    number: u64,
    event: Event,
}

impl PartialEq for Item {
    fn eq(&self, other: &Self) -> bool {
        self.number == other.number
    }
}
impl Eq for Item {}
impl PartialOrd for Item {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Item {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.time, self.number).cmp(&(other.time, other.number))
    }
}

struct Place {
    node: Option<Node>,
    disk: Disk,
    life: u64,
    outside: Rc<RefCell<Outside>>,
}

pub struct World {
    pub scenario: Scenario,
    config: Rc<Config>,
    places: Vec<Place>,
    queue: BinaryHeap<Reverse<Item>>,
    now: u64,
    pushed: u64,
    random: u64,
    /// Что отправил каждый ключ: место в журнале и подписанные байты.
    sent: BTreeMap<(u8, Slot), Vec<u8>>,
    double: bool,
    /// Нарушитель: какие раунды он уже испортил и что повторил.
    attacked: BTreeSet<(u64, u64)>,
    echoed: HashSet<Vec<u8>>,
    parents: BTreeMap<u64, Hash>,
    /// Блок, за который голоса уже стоят в трёх журналах остановленного комитета: высота и ID.
    locked: Option<(u64, Hash)>,
    /// Старая копия: какие сообщения она держит и сколько раз до допуска пришло другое под тем же ключом.
    watch: Option<(BTreeSet<Vec<u8>>, usize)>,
}

thread_local! {
    /// Журналы новых ключей: создают один раз на поток.
    static FRESH: RefCell<BTreeMap<(u8, usize), Disk>> = RefCell::default();
}

fn fresh(me: u8, size: usize) -> Disk {
    FRESH.with_borrow_mut(|disks| {
        let make = || {
            let tap = Tap::new(Disk::default());
            create_journal(&tap, me, size);
            tap.state()
        };
        disks.entry((me, size)).or_insert_with(make).clone()
    })
}

fn signed_bytes(message: &Message) -> Vec<u8> {
    match message {
        Message::Vote(message) => write(message),
        Message::Proposal(message) => write(message),
    }
}

impl World {
    pub fn new(scenario: Scenario) -> Self {
        let deny = match scenario.history {
            History::Denied(kind) => Some(Deny {
                kind,
                round: 0,
                time: 150,
            }),
            _ => None,
        };
        let places = (0..COUNT).map(|me| Place {
            node: None,
            disk: fresh(me, scenario.size),
            life: 0,
            outside: Rc::default(),
        });
        let mut world = Self {
            scenario,
            config: Rc::new(Config {
                size: scenario.size,
                bug: scenario.bug,
                deny: None,
            }),
            places: places.collect(),
            queue: BinaryHeap::new(),
            now: 0,
            pushed: 0,
            random: scenario.seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1,
            sent: BTreeMap::new(),
            double: false,
            attacked: BTreeSet::new(),
            echoed: HashSet::new(),
            parents: BTreeMap::from([(1, [0; 32])]),
            locked: None,
            watch: None,
        };
        for me in 0..COUNT {
            if !world.is_byzantine(me) {
                world.push(0, Event::Open(me));
            }
        }
        world.config = Rc::new(Config {
            size: scenario.size,
            bug: scenario.bug,
            deny,
        });
        world
    }

    fn is_byzantine(&self, node: u8) -> bool {
        self.scenario.has_byzantine() && node == 1
    }

    fn is_off(&self, node: u8) -> bool {
        self.scenario
            .off()
            .is_some_and(|(off, from)| off == node && self.now >= from)
    }

    /// Обязан ли узел решить высоты.
    fn is_counted(&self, node: u8) -> bool {
        !self.is_byzantine(node) && self.scenario.off().is_none_or(|(off, _)| off != node)
    }

    fn push(&mut self, delay: u64, event: Event) {
        self.pushed += 1;
        self.queue.push(Reverse(Item {
            time: self.now + delay,
            number: self.pushed,
            event,
        }));
    }

    fn delay(&mut self) -> u64 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 7;
        self.random ^= self.random << 17;
        1 + self.random % 12
    }

    /// Правила истории: что сеть теряет и что задерживает. `None` — сообщение пропало.
    fn route(&self, from: u8, to: u8, msg: &Msg, is_answer: bool) -> Option<u64> {
        if self.is_off(from) || self.is_off(to) {
            return None;
        }
        let first = |place: &format::block::Place| place.height.get() == 1;
        let proposal = match msg {
            Msg::Proposal(p) if first(&p.message.place) => Some(p.message.round.get()),
            // Тело не называет раунд. Его задерживают вместе с предложением раунда 0.
            Msg::Body(b) if first(&b.header.place) && self.now < 140 => Some(0),
            _ => None,
        };
        let vote = match msg {
            Msg::Vote(v) if first(&v.message.place) => {
                Some((v.message.kind, v.message.round.get(), v.message.target))
            }
            _ => None,
        };
        let is_cut = |until: u64| {
            self.now < until && (from == self.scenario.victim || to == self.scenario.victim)
        };
        let is_lost = match self.scenario.history {
            History::SilentLeader => proposal == Some(0),
            History::Locked(owner) | History::Asked(owner) => {
                let is_asked = matches!(self.scenario.history, History::Asked(_));
                let is_owners = from == owner && to != owner;
                let is_prevote = matches!(vote, Some((VoteKind::Prevote, 0, Some(_)))) && is_owners;
                let is_polka = matches!(msg, Msg::Polka(q) if first(&q.place) && q.round.get() == 0)
                    && if is_asked {
                        !is_answer && self.now < 2_000
                    } else {
                        self.now < 300
                    };
                let is_late = proposal == Some(0) && to == 3;
                is_prevote || is_polka || is_late
            }
            History::AllLocked => {
                let is_vote = matches!(vote, Some((VoteKind::Precommit, 0, _)));
                let is_whole = matches!(msg, Msg::Round(c) if first(&c.place))
                    || matches!(msg, Msg::Decided(d) if first(&d.certificate.place));
                (is_vote || is_whole) && self.now < 200
            }
            History::Rounds => proposal.is_some_and(|round| round < 4) || is_cut(420),
            History::Behind => is_cut(300),
            _ => false,
        };
        let late = matches!(self.scenario.history, History::Late) && proposal == Some(0);
        (!is_lost).then_some(if late { 75 } else { 0 })
    }

    fn deliver(&mut self, from: u8, to: u8, msg: &Rc<Msg>, is_answer: bool) {
        if from == to {
            return;
        }
        if let Some(extra) = self.route(from, to, msg, is_answer) {
            let delay = self.delay() + extra;
            let msg = msg.clone();
            self.push(delay, Event::Deliver { to, from, msg });
        }
    }

    fn note(&mut self, from: u8, msg: &Msg) {
        let message = match msg {
            Msg::Vote(vote) if vote.index.get() == u64::from(from) => {
                Message::Vote(vote.message.clone())
            }
            Msg::Proposal(proposal) if proposal.index.get() == u64::from(from) => {
                Message::Proposal(proposal.message.clone())
            }
            _ => return,
        };
        let bytes = signed_bytes(&message);
        let kept = self
            .sent
            .entry((from, slot(&message)))
            .or_insert_with(|| bytes.clone());
        self.double |= *kept != bytes;
    }

    fn emit(&mut self, node: u8, out: Vec<(usize, Out)>, until: usize) {
        for (at, out) in out {
            if at > until {
                continue;
            }
            match out {
                Out::Send { to, msg } => {
                    self.note(node, &msg);
                    match to {
                        Some(to) => self.deliver(node, to, &msg, true),
                        None => (0..COUNT).for_each(|to| self.deliver(node, to, &msg, false)),
                    }
                }
                Out::Timer { clock, number } => {
                    let delay = match clock {
                        Clock::Propose(round) => 60 + 30 * round,
                        Clock::Prevote(round) | Clock::Precommit(round) => 40 + 20 * round,
                        Clock::Rebroadcast(_) => 90,
                    };
                    let life = self.places[node as usize].life;
                    let event = Event::Timer {
                        node,
                        life,
                        clock,
                        number,
                    };
                    self.push(delay, event);
                }
            }
        }
    }

    /// Выключить узел. На диске остаётся `disk`.
    fn crash(&mut self, node: u8, disk: Disk) {
        let place = &mut self.places[node as usize];
        place.node = None;
        place.disk = disk;
        place.life += 1;
        self.push(DOWN, Event::Open(node));
    }

    fn step(&mut self, event: Event) -> Option<u8> {
        let now = self.now;
        let (node, life) = match &event {
            Event::Open(node) => (*node, None),
            Event::Admit(node, life) | Event::Repeat(node, life) => (*node, Some(*life)),
            Event::Timer { node, life, .. } => (*node, Some(*life)),
            Event::Deliver { to, .. } => (*to, None),
        };
        if life.is_some_and(|life| life != self.places[node as usize].life) || self.is_off(node) {
            return None;
        }
        if self.is_byzantine(node) {
            if let Event::Deliver { from, msg, .. } = &event {
                self.attack(*from, msg);
            }
            return None;
        }
        if let (Event::Deliver { msg, .. }, Some((own, strangers))) = (&event, &mut self.watch)
            && node == self.scenario.victim
            && (self.places[node as usize].node.as_ref()).is_some_and(|node| node.observing)
        {
            let (_, inside) = contents(msg);
            if inside.iter().all(is_signed) {
                *strangers += (inside.iter())
                    .filter(|message| author(message) == Some(node))
                    .filter(|message| match message {
                        AlienMessage::Vote(vote) => !own.contains(&write(&vote.message)),
                        AlienMessage::Proposal(p) => !own.contains(&write(&p.message)),
                        AlienMessage::Ready(_) => false,
                    })
                    .count();
            }
        }
        let place = &mut self.places[node as usize];
        match event {
            Event::Open(_) => {
                let tap = Tap::new(place.disk.clone());
                self.open(node, tap);
            }
            Event::Admit(..) => place.node.as_mut()?.admit(now),
            Event::Deliver { from, msg, .. } => place.node.as_mut()?.on_message(now, from, &msg),
            Event::Timer { clock, number, .. } => place.node.as_mut()?.on_timer(now, clock, number),
            Event::Repeat(_, life) => {
                place.node.as_mut()?.on_repeat(now);
                self.push(REPEAT, Event::Repeat(node, life));
            }
        }
        Some(node)
    }

    fn open(&mut self, node: u8, tap: Tap) {
        let place = &mut self.places[node as usize];
        let opened = Node::open(
            node,
            tap,
            self.config.clone(),
            place.outside.clone(),
            self.now,
        );
        match opened {
            Ok(opened) => {
                place.node = Some(opened);
                let life = place.life;
                // При первом запуске наблюдать нечего.
                let observe = if life == 0 { 0 } else { OBSERVE };
                self.push(observe, Event::Admit(node, life));
                self.push(observe + REPEAT, Event::Repeat(node, life));
            }
            Err(halt) => self.places[node as usize].disk_halt(halt),
        }
    }

    /// Диск узла, который сейчас не остановлен.
    pub fn disk(&self, node: u8) -> Disk {
        let place = &self.places[node as usize];
        (place.node.as_ref()).map_or_else(|| place.disk.clone(), |node| node.tap().state())
    }

    pub fn node(&mut self, node: u8) -> Option<&mut Node> {
        self.places[node as usize].node.as_mut()
    }

    /// Почему узел остановлен.
    pub fn halt(&self, node: u8) -> Option<Halt> {
        let place = &self.places[node as usize];
        let halt = place.node.as_ref().and_then(Node::halt).cloned();
        halt.or(place.outside.borrow().halt.clone())
    }

    /// Сколько подписей узел получил от модуля подписи.
    pub fn signed(&self, node: u8) -> usize {
        self.places[node as usize].outside.borrow().signed
    }

    pub fn has_double(&self) -> bool {
        self.double
    }

    /// Наибольшая высота, которую решил узел.
    pub fn decided(&self, node: u8) -> u64 {
        let outside = self.places[node as usize].outside.borrow();
        outside.history.keys().next_back().copied().unwrap_or(0)
    }

    /// Прогнать `events` событий без точек остановки и без проверок.
    pub fn walk(&mut self, events: u64) {
        for _ in 0..events {
            let Some(Reverse(item)) = self.queue.pop() else {
                return;
            };
            self.now = item.time;
            if let Some(node) = self.step(item.event) {
                self.finish(node, usize::MAX);
            }
        }
    }

    /// Остановить один узел и вернуть его с другим диском.
    pub fn replace(&mut self, node: u8, disk: Disk) {
        self.places[node as usize].outside.borrow_mut().halt = None;
        self.crash(node, disk);
    }

    /// Вернуть узел со старой копией журнала и следить, что придёт под его ключом до допуска.
    pub fn replace_with_old(&mut self, node: u8, disk: Disk) {
        let records =
            read_journal(&Tap::new(disk.clone()), self.scenario.size).expect("копия цела");
        let own = records.iter().filter_map(|(_, record)| match record {
            VoteData::Signed(signed) => Some(signed_bytes(&signed.message)),
            _ => None,
        });
        self.watch = Some((own.collect(), 0));
        self.replace(node, disk);
    }

    /// Сколько сообщений, которых нет в старой копии, пришло до допуска.
    pub fn strangers(&self) -> usize {
        self.watch.as_ref().map_or(0, |(_, count)| *count)
    }

    /// Прогнать историю с остановками `stops`. Точки остановки пишут в `trace`, когда все `stops` позади.
    pub fn run(mut self, stops: Vec<Stop>, mut trace: Option<&mut Vec<Trace>>) -> Outcome {
        let victim = self.scenario.victim;
        let mut stops = stops.into_iter().peekable();
        let mut events = 0;
        let mut since = 0;
        while let Some(Reverse(item)) = self.queue.pop() {
            self.now = item.time;
            events += 1;
            since += 1;
            let is_stop = stops.peek().is_some_and(|stop| stop.event == events);
            let is_traced = is_stop || trace.is_some() && stops.peek().is_none();
            let opening = matches!(item.event, Event::Open(node) if node == victim);
            let before = self.height(victim);
            if is_stop {
                let mut outside = self.places[victim as usize].outside.borrow_mut();
                outside.added.clear();
                outside.denied = None;
            }
            // Точки нужны и внутри открытия, а узла ещё нет: диск с записью точек готовят заранее.
            let shared = if opening && is_traced {
                let tap = Tap::new(self.places[victim as usize].disk.clone());
                tap.shared.borrow_mut().trace = Some(Vec::new());
                let shared = tap.shared.clone();
                self.open(victim, tap);
                Some((victim, shared))
            } else {
                let node = self.places[victim as usize].node.as_ref();
                let shared = node.map(|node| node.tap().shared.clone());
                if let Some(shared) = &shared {
                    shared.borrow_mut().trace = is_traced.then(Vec::new);
                }
                let touched = self.step(item.event);
                match (touched, shared) {
                    (Some(node), Some(shared)) if node == victim => Some((node, shared)),
                    (Some(node), _) => {
                        self.finish(node, usize::MAX);
                        None
                    }
                    _ => None,
                }
            };
            if let Some((node, shared)) = shared {
                let points = shared.borrow_mut().trace.take().unwrap_or_default();
                if is_stop {
                    let stop = stops.next().expect("остановка есть");
                    let mut outside = self.places[victim as usize].outside.borrow_mut();
                    let added = std::mem::take(&mut outside.added);
                    let is_kept =
                        |height: &u64| added.get(height).is_none_or(|at| *at <= stop.point);
                    if self.scenario.bug != Bug::KeepHistory {
                        outside.history.retain(|height, _| is_kept(height));
                    }
                    if outside.denied.take().is_some_and(|at| at > stop.point) {
                        outside.deny_until = None;
                    }
                    let known: Vec<u64> = outside.history.keys().copied().collect();
                    drop(outside);
                    if let Some(height) = self.unwritten(&known, &stop.disk) {
                        let text = format!("в истории блок высоты {height}, на диске его нет");
                        return self.outcome(Some(text), since);
                    }
                    self.finish(node, stop.point);
                    if self.scenario.all {
                        self.stop_all(stop.disk);
                    } else {
                        self.crash(node, stop.disk);
                    }
                    since = 0;
                } else {
                    if let Some(trace) = &mut trace
                        && stops.peek().is_none()
                        && !points.is_empty()
                        // Высота до события: решение высоты 2 входит. Открытие журнала входит всегда.
                        && (opening || before.is_none_or(|height| height < STOP_BELOW))
                    {
                        let out = self.out_before(victim, points.len());
                        trace.push(Trace {
                            event: events,
                            points,
                            out,
                        });
                    }
                    self.finish(node, usize::MAX);
                }
            }
            if let Some(fault) = self.fault() {
                return self.outcome(Some(fault), since);
            }
            if self.is_done() {
                return self.outcome(None, since);
            }
            if since > EVENTS {
                let nodes = self.places.iter().filter_map(|place| place.node.as_ref());
                let nodes: Vec<String> = nodes.map(Node::describe).collect();
                let text = format!(
                    "высоты не решены за {EVENTS} событий\n        {}",
                    nodes.join("\n        ")
                );
                return self.outcome(Some(text), since);
            }
        }
        self.outcome(Some("событий больше нет".into()), since)
    }

    /// Высота из `known`, решения которой на диске нет.
    fn unwritten(&self, known: &[u64], disk: &Disk) -> Option<u64> {
        let records = read_journal(&Tap::new(disk.clone()), self.scenario.size).ok()?;
        let written: BTreeSet<u64> = (records.iter())
            .filter_map(|(_, record)| match record {
                VoteData::Decided(decided) => Some(decided.block.header.place.height.get()),
                _ => None,
            })
            .collect();
        known.iter().copied().find(|h| !written.contains(h))
    }

    /// Раунд, в котором узел решил высоту.
    pub fn decided_round(&self, node: u8, height: u64) -> Option<u64> {
        let outside = self.places[node as usize].outside.borrow();
        let decided = outside.history.get(&height)?;
        Some(decided.certificate.round.get())
    }

    fn height(&self, node: u8) -> Option<u64> {
        self.places[node as usize].node.as_ref().map(Node::height)
    }

    fn out_before(&mut self, node: u8, points: usize) -> Vec<usize> {
        let Some(node) = &mut self.places[node as usize].node else {
            return vec![0; points];
        };
        let marks: Vec<usize> = node.out_marks();
        (0..points)
            .map(|point| marks.iter().filter(|mark| **mark <= point).count())
            .collect()
    }

    /// Выпустить наружу всё, что узел отправил не позже точки `until`.
    fn finish(&mut self, node: u8, until: usize) {
        let Some(owner) = &mut self.places[node as usize].node else {
            return;
        };
        let out = owner.take_out();
        self.emit(node, out, until);
        let decided = self.places[node as usize].outside.borrow().history.clone();
        for (height, decided) in decided {
            self.parents
                .entry(height + 1)
                .or_insert_with(|| id(&decided.block));
        }
    }

    /// Весь комитет теряет питание, в сети ничего не остаётся. Всё, что решат потом, взято из журналов.
    fn stop_all(&mut self, disk: Disk) {
        self.queue.clear();
        let mut votes: BTreeMap<(u64, Hash), BTreeSet<u8>> = BTreeMap::new();
        for node in 0..COUNT {
            if node == self.scenario.victim {
                self.crash(node, disk.clone());
            } else if !self.is_byzantine(node) && !self.is_off(node) {
                let state = match &self.places[node as usize].node {
                    Some(node) => node.tap().state(),
                    None => self.places[node as usize].disk.clone(),
                };
                // Из всех дисков после потери питания берут последний по порядку: незаписанное пропало.
                let state = state.power().pop().unwrap_or(state);
                self.crash(node, state);
            }
            let tap = Tap::new(self.places[node as usize].disk.clone());
            for (_, record) in read_journal(&tap, self.scenario.size).unwrap_or_default() {
                if let VoteData::Signed(signed) = record
                    && let Message::Vote(vote) = &signed.message
                    && let (VoteKind::Precommit, Some(target)) = (vote.kind, vote.target)
                {
                    let height = vote.place.height.get();
                    votes.entry((height, target)).or_default().insert(node);
                }
            }
        }
        self.locked = (votes.into_iter())
            .filter(|(_, nodes)| nodes.len() >= QUORUM)
            .map(|(key, _)| key)
            .next_back();
    }

    fn fault(&self) -> Option<String> {
        (0..COUNT)
            .filter(|node| self.is_counted(*node))
            .find_map(|node| {
                let place = &self.places[node as usize];
                let halt = place.node.as_ref().and_then(Node::halt).cloned();
                let halt = halt.or(place.outside.borrow().halt.clone())?;
                Some(format!("узел {node}: {halt:?}"))
            })
    }

    fn is_done(&self) -> bool {
        (0..COUNT)
            .filter(|node| self.is_counted(*node))
            .all(|node| {
                let place = &self.places[node as usize];
                place.node.as_ref().is_some_and(|node| !node.observing)
                    && place.outside.borrow().history.contains_key(&GOAL)
            })
    }

    fn outcome(&self, mut fault: Option<String>, events: u64) -> Outcome {
        let mut round = 0;
        let victim = self.scenario.victim;
        for height in 1..=GOAL {
            let mut blocks = BTreeSet::new();
            for node in (0..COUNT).filter(|node| !self.is_byzantine(*node)) {
                if let Some(decided) = self.places[node as usize]
                    .outside
                    .borrow()
                    .history
                    .get(&height)
                {
                    blocks.insert(id(&decided.block));
                    round = round.max(decided.certificate.round.get());
                    // Кворума без остановленного узла нет, значит его голос стоит в каждом решении.
                    let signers = decided.certificate.signatures.as_slice();
                    if self.needs_victim()
                        && !signers.iter().any(|s| s.index.get() == u64::from(victim))
                    {
                        fault = fault.or(Some("решение без голоса остановленного узла".into()));
                    }
                }
            }
            if let Some((at, locked)) = self.locked
                && at == height
                && blocks.first().is_some_and(|block| *block != locked)
            {
                fault = Some(format!(
                    "высота {height}: решён не тот блок, что в трёх журналах"
                ));
            }
            if blocks.len() > 1 {
                fault = Some(format!("два решения высоты {height}"));
            }
            for round in 0..20 {
                let mut votes: BTreeMap<&[u8], usize> = BTreeMap::new();
                for node in 0..COUNT {
                    if let Some(bytes) = self.sent.get(&(node, (height, round, 2))) {
                        *votes.entry(bytes).or_default() += 1;
                    }
                }
                for (bytes, count) in votes {
                    let vote =
                        format::read::<format::block::VoteMessage>(bytes).expect("свой голос");
                    if let (Some(target), Some(decided)) = (vote.target, blocks.first())
                        && count >= QUORUM
                        && target != *decided
                    {
                        fault = Some(format!("кворум голосов высоты {height} за другой блок"));
                    }
                }
            }
        }
        if self.double {
            fault = Some(format!(
                "два разных сообщения на одно место; {}",
                fault.unwrap_or_default()
            ));
        }
        let sent_in_replay: usize = (self.places.iter())
            .map(|place| place.outside.borrow().sent_in_replay)
            .sum();
        if sent_in_replay > 0 {
            fault = Some(format!(
                "отправка во время повтора; {}",
                fault.unwrap_or_default()
            ));
        }
        Outcome {
            fault,
            double: self.double,
            events,
            round,
            was_locked: self.locked.is_some(),
        }
    }

    fn needs_victim(&self) -> bool {
        self.scenario.three
            && !matches!(
                self.scenario.history,
                History::Locked(_) | History::Asked(_)
            )
    }

    /// Нарушитель: тем, кто проголосовал, он отдаёт такой же голос, а в своём раунде шлёт четыре блока.
    fn attack(&mut self, from: u8, msg: &Rc<Msg>) {
        let Msg::Vote(vote) = &**msg else { return };
        if vote.index.get() != u64::from(from) {
            return;
        }
        let (height, round) = (vote.message.place.height.get(), vote.message.round.get());
        let loose = self.scenario.history == History::LooseBodies;
        // Его раунд следующий: он опережает всех. Высоту 1 он начинает сам.
        for round in [round, round + 1] {
            if (leader(height, round) == 1 || loose) && self.attacked.insert((height, round)) {
                self.flood(height, round);
            }
        }
        if height > 1 && self.attacked.insert((height, 0)) {
            self.flood(height, 0);
        }
        if self.scenario.three {
            return;
        }
        let echo = Vote {
            message: vote.message.clone(),
            index: num(1),
            signature: sign(1, &write(&vote.message)),
        };
        let key = [&[from], &write(&echo)[..]].concat();
        if self.echoed.insert(key) {
            self.deliver(1, from, &Rc::new(Msg::Vote(echo)), false);
        }
    }

    /// Начать атаку до первого события.
    pub fn prepare(mut self) -> Self {
        if self.scenario.has_byzantine() {
            self.attacked.insert((1, 0));
            self.flood(1, 0);
        }
        self
    }

    fn flood(&mut self, height: u64, round: u64) {
        let Some(parent) = self.parents.get(&height).copied() else {
            return;
        };
        let mine = leader(height, round) == 1;
        for i in 0..4 {
            let body = block(height, parent, 500 + i + 10 * round);
            let message = ProposalMessage {
                block: id(&body),
                ..proposal_message(&CoreProposal {
                    height: H(height),
                    round: arc_malachitebft_core_types::Round::new(round as u32),
                    value: Id(id(&body)),
                    valid_round: arc_malachitebft_core_types::Round::Nil,
                    address: Addr(1),
                })
            };
            let signature = sign(1, &write(&message));
            let proposal = Rc::new(Msg::Proposal(Proposal {
                message,
                index: num(1),
                signature,
            }));
            let body = Rc::new(Msg::Body(body));
            for to in 0..COUNT {
                // Каждый получает блоки в своём порядке, а четвёртый — позже предела раунда.
                let place = (i + u64::from(to)) % 4;
                for msg in [&proposal, &body] {
                    if mine || matches!(**msg, Msg::Body(_)) {
                        self.push(
                            1 + 3 * place,
                            Event::Deliver {
                                to,
                                from: 1,
                                msg: msg.clone(),
                            },
                        );
                    }
                }
            }
        }
    }
}

impl Place {
    fn disk_halt(&mut self, halt: Halt) {
        self.outside.borrow_mut().halt = Some(halt);
    }
}
