//! Узел в работе: опрос голов, догнанные комитеты и запрос частей. docs/d3/a07-network.md#poll, #fetch.
//!
//! Состояние меняет только таблица [`step`]. Точку, спор, голову и часть проверяет вызывающий.

use crate::clock::is_awake;
use crate::{Change, Deed, Impossible, Order, REPLY, State, step};
use format::record::Hash;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use time::Reading;
use types::Label;

/// Период опроса N1: docs/d3/a07-network.md#n1.
pub const PERIOD: Duration = Duration::from_secs(10);
/// Порог «голова не растёт».
pub const STALL: Duration = Duration::from_secs(60);
/// Первая и наибольшая пауза между кругами запроса одной части.
pub const PAUSE: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(60)];
/// Порог готовности, высоты.
pub const NEAR: u64 = 5;
/// Порог отставания, высоты.
pub const FAR: u64 = 100;
/// Столько пропусков подряд об одном комитете закрывают сеанс.
const MISSES: u8 = 3;

/// Реестр — тоже комитет, но от него зависит состояние узла.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Committee {
    Registry,
    Other(Label),
}

/// Проверенный ответ пира о голове.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeadReply {
    /// Высота, подтверждение которой верно.
    Proven(u64),
    Start,
    NotFollowed,
    Overloaded,
    /// Высота без верного подтверждения.
    Unproven,
    /// Состав этой высоты узлу неизвестен, он просит переходы эпох. Вопрос остаётся открытым.
    Waits,
}

/// Проверенный ответ пира на запрос части.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartReply {
    /// Часть верна и продолжает историю до этой высоты.
    Valid(u64),
    Wrong,
    /// Такой части у пира нет.
    Missing,
    Overloaded,
}

/// `peer` — номер сеанса: у нового сеанса он новый.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// Прошло время.
    Tick,
    /// Оператор подтвердил genesis ID и адреса.
    Network(Hash),
    Session {
        peer: u64,
    },
    /// Пир назвал другую сеть.
    Foreign {
        peer: u64,
    },
    NoVersion {
        peer: u64,
    },
    /// Сеанс закрыт.
    Gone {
        peer: u64,
    },
    /// Сменился собственный адрес.
    Address,
    /// Точки достаточно. Высота точки genesis — 0.
    Enough {
        height: u64,
    },
    Lacking,
    SourcesDisagree,
    /// Внешняя точка или сверка с ней противоречит сохранённой истории.
    Diverged,
    /// Верное восстановление реестра отменяет проверенную высоту.
    Restored,
    /// Своя точка старше окна доверия.
    Stale,
    /// Комитет нужен роли. `own` — своя голова. `named` — реестр уже назвал его высоту больше 0.
    Needed {
        committee: Label,
        own: u64,
        named: bool,
    },
    /// Комитет больше не нужен ни одной роли.
    Released(Label),
    /// Реестр назвал высоту этого комитета больше 0.
    Named(Label),
    /// Своя голова выросла без запрошенной части.
    Grown {
        committee: Committee,
        height: u64,
    },
    Head {
        peer: u64,
        question: u64,
        reply: HeadReply,
    },
    /// Новый верный переход эпохи, от любого пира.
    Transition,
    Part {
        peer: u64,
        question: u64,
        reply: PartReply,
    },
    /// Новое противоречие.
    Conflict,
    /// Подтверждение спорит с историей, но противоречие не новое.
    OldConflict {
        peer: u64,
    },
    UnknownVersion,
    /// Оператор устранил причину остановки.
    Resumed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Do(Order),
    Close {
        peer: u64,
    },
    /// Исключить адрес.
    Exclude {
        peer: u64,
    },
    AskHead {
        peer: u64,
        question: u64,
        committee: Committee,
    },
    /// Часть истории с высоты `from`.
    AskPart {
        peer: u64,
        question: u64,
        committee: Committee,
        from: u64,
    },
}

/// Что ещё нужно валидатору: docs/d3/a07-network.md#roles.
#[derive(Clone, Copy, Debug)]
pub struct Voter {
    pub assigned: bool,
    /// Свои голоса и блокировки сохранены.
    pub history: bool,
    pub snapshot: bool,
    /// Шард не Strict или допуск в него есть.
    pub admitted: bool,
}

/// Чем доказали голову в опросе. Верное подтверждение сильнее слова «начало».
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Proof {
    Start,
    Head,
}

#[derive(Clone, Debug)]
struct Head {
    own: u64,
    /// Самая высокая голова, которую доказали пиры.
    best: Option<u64>,
    /// Чем доказали голову в последнем завершённом опросе.
    last: Option<Proof>,
    /// Известно, что у комитета есть подтверждённая высота: «начало» больше не доказательство.
    started: bool,
    caught_up: bool,
    /// Последний рост, начало работы или прежнее напоминание.
    grown: Duration,
    part: Option<Part>,
    /// Кого уже спросили о части с высоты `own + 1`.
    tried: BTreeSet<u64>,
    /// Кто доказал высшую голову или дал последнюю верную часть.
    giver: Option<u64>,
    pause: Duration,
    /// Когда начать новый круг.
    again: Option<Duration>,
}

#[derive(Clone, Copy, Debug)]
struct Part {
    peer: u64,
    question: u64,
    from: u64,
    until: Duration,
}

#[derive(Clone, Copy, Debug, Default)]
struct Pair {
    question: Option<Question>,
    missed: u8,
}

#[derive(Clone, Copy, Debug)]
struct Question {
    number: u64,
    until: Duration,
    /// Ждёт переходов эпох.
    waits: bool,
}

#[derive(Clone, Debug)]
struct Poll {
    /// Обо всех комитетах, а не об одном новом.
    common: bool,
    committees: BTreeSet<Committee>,
    open: BTreeSet<u64>,
    proofs: BTreeMap<Committee, Proof>,
}

enum About<'a> {
    Nothing,
    Peer(u64),
    Committee(&'a Committee),
}

#[derive(Clone, Debug)]
pub struct Node {
    genesis: Option<Hash>,
    state: State,
    /// Показания после запуска или последнего сна.
    awake: Reading,
    now: Duration,
    peers: BTreeMap<u64, BTreeMap<Committee, Pair>>,
    heads: BTreeMap<Committee, Head>,
    polls: Vec<Poll>,
    /// Когда начать общий опрос.
    due: Option<Duration>,
    questions: u64,
    actions: Vec<Action>,
}

impl Head {
    fn new(own: u64, started: bool, now: Duration) -> Self {
        Self {
            own,
            best: None,
            last: None,
            started,
            caught_up: false,
            grown: now,
            part: None,
            tried: BTreeSet::new(),
            giver: None,
            pause: PAUSE[0],
            again: None,
        }
    }

    /// Доказанная голова, если она доказана и в последнем опросе.
    fn proven(&self) -> Option<u64> {
        match self.last? {
            Proof::Head => self.best,
            Proof::Start => (self.own == 0 && !self.started).then_some(0),
        }
    }

    fn grow(&mut self, height: u64, now: Duration) {
        if height > self.own {
            self.own = height;
            self.grown = now;
            self.tried.clear();
            self.again = None;
        }
    }

    fn forget(&mut self) {
        self.best = None;
        self.last = None;
        self.caught_up = false;
    }
}

impl Node {
    /// Узел после запуска процесса. `own` — своя голова реестра, `stopped` — причина остановки сохранена.
    pub fn new(now: Reading, genesis: Option<Hash>, stopped: bool, own: u64) -> Self {
        let state = match genesis {
            None => State::Unset,
            Some(_) if stopped => State::Stopped,
            Some(_) => State::Seeking,
        };
        Self {
            genesis,
            state,
            awake: now,
            now: now.count,
            peers: BTreeMap::new(),
            heads: BTreeMap::from([(Committee::Registry, Head::new(own, false, now.count))]),
            polls: Vec::new(),
            due: None,
            questions: 0,
            actions: Vec::new(),
        }
    }

    pub fn state(&self) -> State {
        self.state
    }

    /// Своя голова комитета, за которым узел следит.
    pub fn own(&self, committee: &Committee) -> Option<u64> {
        self.heads.get(committee).map(|head| head.own)
    }

    /// Можно ли роли начать в комитете новое. Прежние обязательства ответ «нет» не отменяет.
    pub fn may_work(&self, committee: &Committee) -> bool {
        self.state == State::Ready && self.heads.get(committee).is_some_and(|head| head.caught_up)
    }

    /// Можно ли валидатору дать новый голос.
    pub fn may_vote(&self, committee: &Committee, voter: Voter) -> bool {
        self.may_work(committee)
            && voter.assigned
            && voter.history
            && voter.snapshot
            && voter.admitted
    }

    /// Одно событие. Сначала проходит время: поздний ответ уже не ответ.
    /// Отказ отменяет только событие. Сон и сроки остаются, поэтому действия бывают и при отказе.
    pub fn handle(&mut self, now: Reading, event: Event) -> (Vec<Action>, Result<(), Impossible>) {
        self.now = now.count;
        let passed = self.pass(now);
        let mut next = self.clone();
        let result = passed
            .and_then(|()| next.take(event))
            .and_then(|()| next.finish_polls());
        if result.is_ok() {
            *self = next;
        }
        self.ask_parts();
        (std::mem::take(&mut self.actions), result)
    }

    fn is_working(&self) -> bool {
        matches!(self.state, State::CatchingUp | State::Ready)
    }

    fn pass(&mut self, now: Reading) -> Result<(), Impossible> {
        if !is_awake(self.awake, now) {
            self.awake = now;
            self.change(Change::Restarted, About::Nothing)?;
        }
        let now = self.now;
        let late = |pair: &Pair| pair.question.is_some_and(|question| question.until <= now);
        let silent: Vec<(u64, Committee)> = self
            .peers
            .iter()
            .flat_map(|(peer, pairs)| {
                pairs
                    .iter()
                    .map(move |(committee, pair)| (peer, committee, pair))
            })
            .filter(|(_, _, pair)| late(pair))
            .map(|(peer, committee, _)| (*peer, committee.clone()))
            .collect();
        for (peer, committee) in silent {
            self.miss(peer, &committee)?;
        }
        for committee in self.committees() {
            if self.heads[&committee]
                .part
                .is_some_and(|part| part.until <= now)
            {
                self.part_failed(&committee);
                self.change(Change::Silent, About::Nothing)?;
            }
        }
        if self.is_working() {
            let mut stalled = false;
            for head in self.heads.values_mut() {
                if now.saturating_sub(head.grown) > STALL {
                    head.grown = now;
                    stalled = true;
                }
            }
            if stalled {
                self.change(Change::Stalled, About::Nothing)?;
            }
        }
        if self.due.is_some_and(|due| due <= now) {
            self.change(Change::PollDue, About::Nothing)?;
        }
        Ok(())
    }

    fn take(&mut self, event: Event) -> Result<(), Impossible> {
        let change = match event {
            Event::Tick => return Ok(()),
            Event::Network(genesis) => {
                if *self.genesis.get_or_insert(genesis) == genesis {
                    Change::SameNetwork
                } else {
                    Change::OtherNetwork
                }
            }
            Event::Session { peer } => {
                if self.peers.contains_key(&peer) {
                    return Ok(());
                }
                self.peers.insert(peer, BTreeMap::new());
                return self.change(Change::Session, About::Peer(peer));
            }
            Event::Foreign { peer } => return self.change(Change::Foreign, About::Peer(peer)),
            Event::NoVersion { peer } => return self.change(Change::NoVersion, About::Peer(peer)),
            Event::Gone { peer } => return self.gone(peer),
            Event::OldConflict { peer } => {
                return self.change(Change::OldConflict, About::Peer(peer));
            }
            Event::Address => Change::Address,
            Event::Enough { height } => {
                self.change(Change::Enough, About::Nothing)?;
                return self.grow(&Committee::Registry, height);
            }
            Event::Lacking => Change::Lacking,
            Event::SourcesDisagree => Change::SourcesDisagree,
            Event::Diverged => Change::Diverged,
            Event::Restored => Change::Restored,
            Event::Stale => Change::Stale,
            Event::Needed {
                committee,
                own,
                named,
            } => {
                let committee = Committee::Other(committee);
                if self.heads.contains_key(&committee) {
                    return Ok(());
                }
                let head = Head::new(own, named, self.now);
                self.heads.insert(committee.clone(), head);
                return self.change(Change::Needed, About::Committee(&committee));
            }
            Event::Released(committee) => {
                let committee = Committee::Other(committee);
                self.heads.remove(&committee);
                for poll in &mut self.polls {
                    poll.committees.remove(&committee);
                    poll.proofs.remove(&committee);
                }
                for pairs in self.peers.values_mut() {
                    if let Some(Pair {
                        question: Some(question),
                        ..
                    }) = pairs.remove(&committee)
                    {
                        close_question(&mut self.polls, question.number);
                    }
                }
                return Ok(());
            }
            Event::Named(committee) => {
                if let Some(head) = self.heads.get_mut(&Committee::Other(committee)) {
                    head.started = true;
                }
                return Ok(());
            }
            Event::Grown { committee, height } => return self.grow(&committee, height),
            Event::Head {
                peer,
                question,
                reply,
            } => return self.head(peer, question, reply),
            Event::Transition => {
                let until = self.now + REPLY;
                let pairs = self.peers.values_mut().flat_map(BTreeMap::values_mut);
                for question in pairs.filter_map(|pair| pair.question.as_mut()) {
                    if question.waits {
                        question.until = until;
                    }
                }
                return Ok(());
            }
            Event::Part {
                peer,
                question,
                reply,
            } => return self.part(peer, question, reply),
            Event::Conflict => Change::Conflict,
            Event::UnknownVersion => Change::UnknownVersion,
            Event::Resumed => Change::Resumed,
        };
        self.change(change, About::Nothing)
    }

    /// Единственное место, где меняется состояние.
    fn change(&mut self, change: Change, about: About) -> Result<(), Impossible> {
        let (state, deeds) = step(self.state, change)?;
        let before = std::mem::replace(&mut self.state, state);
        if state != before {
            self.enter(before);
        }
        for deed in deeds {
            match (deed, &about) {
                (Deed::Tell(order), _) => self.actions.push(Action::Do(*order)),
                (Deed::Close, About::Peer(peer)) => self.close(*peer)?,
                (Deed::Exclude, About::Peer(peer)) => {
                    self.actions.push(Action::Exclude { peer: *peer });
                }
                (Deed::AskHeads, About::Peer(peer)) => {
                    for committee in self.committees() {
                        self.ask_head(*peer, &committee);
                    }
                }
                (Deed::StartPoll, About::Committee(committee)) => {
                    self.start_poll(Some(committee));
                }
                (Deed::StartPoll, _) => self.start_poll(None),
                // Части просит `ask_parts` после каждого события.
                _ => {}
            }
        }
        Ok(())
    }

    fn enter(&mut self, before: State) {
        match self.state {
            State::Unset | State::Ready => {}
            State::CatchingUp => {
                for head in self.heads.values_mut() {
                    head.last = None;
                    if before == State::Checking {
                        head.grown = self.now;
                    }
                }
            }
            State::Checking | State::Seeking | State::Stopped => {
                self.polls.clear();
                self.due = None;
                self.heads.values_mut().for_each(Head::forget);
                if self.state != State::Checking {
                    for peer in std::mem::take(&mut self.peers).into_keys() {
                        self.actions.push(Action::Close { peer });
                    }
                    for head in self.heads.values_mut() {
                        head.part = None;
                        head.giver = None;
                        head.tried.clear();
                    }
                }
            }
        }
    }

    fn committees(&self) -> Vec<Committee> {
        self.heads.keys().cloned().collect()
    }

    fn close(&mut self, peer: u64) -> Result<(), Impossible> {
        self.actions.push(Action::Close { peer });
        self.gone(peer)
    }

    fn gone(&mut self, peer: u64) -> Result<(), Impossible> {
        let Some(pairs) = self.peers.remove(&peer) else {
            return Ok(());
        };
        for question in pairs.values().filter_map(|pair| pair.question) {
            close_question(&mut self.polls, question.number);
        }
        for head in self.heads.values_mut() {
            head.tried.remove(&peer);
            head.part = head.part.filter(|part| part.peer != peer);
            head.giver = head.giver.filter(|giver| *giver != peer);
        }
        if self.peers.is_empty() {
            return self.change(Change::LastPeerLost, About::Nothing);
        }
        Ok(())
    }

    fn start_poll(&mut self, about: Option<&Committee>) {
        let committees = match about {
            Some(committee) => vec![committee.clone()],
            None if self.polls.iter().any(|poll| poll.common) => return,
            None => {
                self.due = None;
                self.committees()
            }
        };
        let peers: Vec<u64> = self.peers.keys().copied().collect();
        let mut open = BTreeSet::new();
        for peer in peers {
            for committee in &committees {
                open.insert(self.ask_head(peer, committee));
            }
        }
        self.polls.push(Poll {
            common: about.is_none(),
            committees: committees.into_iter().collect(),
            open,
            proofs: BTreeMap::new(),
        });
    }

    /// Номер вопроса. Прежний вопрос ещё открыт — ждут его.
    fn ask_head(&mut self, peer: u64, committee: &Committee) -> u64 {
        let pairs = self.peers.entry(peer).or_default();
        let pair = pairs.entry(committee.clone()).or_default();
        if let Some(question) = pair.question {
            return question.number;
        }
        self.questions += 1;
        pair.question = Some(Question {
            number: self.questions,
            until: self.now + REPLY,
            waits: false,
        });
        self.actions.push(Action::AskHead {
            peer,
            question: self.questions,
            committee: committee.clone(),
        });
        self.questions
    }

    fn head(&mut self, peer: u64, number: u64, reply: HeadReply) -> Result<(), Impossible> {
        let asked = |pair: &Pair| {
            pair.question
                .is_some_and(|question| question.number == number)
        };
        let Some((committee, pair)) = self
            .peers
            .get_mut(&peer)
            .and_then(|pairs| pairs.iter_mut().find(|(_, pair)| asked(pair)))
        else {
            return Ok(());
        };
        let committee = committee.clone();
        let proof = match reply {
            HeadReply::Waits => {
                if let Some(question) = &mut pair.question {
                    question.waits = true;
                }
                return Ok(());
            }
            HeadReply::Overloaded | HeadReply::Unproven => return self.miss(peer, &committee),
            HeadReply::Proven(_) => Some(Proof::Head),
            HeadReply::Start => Some(Proof::Start),
            HeadReply::NotFollowed => None,
        };
        *pair = Pair::default();
        close_question(&mut self.polls, number);
        if let Some(proof) = proof {
            for poll in self
                .polls
                .iter_mut()
                .filter(|poll| poll.committees.contains(&committee))
            {
                let best = poll.proofs.entry(committee.clone()).or_insert(proof);
                *best = proof.max(*best);
            }
        }
        // Основания ещё нет: вопрос закрыт, но голову не учитывают.
        if !self.is_working() {
            return Ok(());
        }
        let (HeadReply::Proven(height), Some(head)) = (reply, self.heads.get_mut(&committee))
        else {
            return Ok(());
        };
        head.started = true;
        if head.best.is_none_or(|best| height > best) {
            head.best = Some(height);
            head.giver = Some(peer);
        }
        if height <= head.own {
            return Ok(());
        }
        let change = if height - head.own <= FAR {
            Change::HeadNear
        } else {
            head.caught_up = false;
            match committee {
                Committee::Registry => Change::RegistryFar,
                Committee::Other(_) => Change::OtherFar,
            }
        };
        self.change(change, About::Nothing)
    }

    /// Пропуск: сначала строка «не ответил», за ней закрытый сеанс и конец опроса.
    fn miss(&mut self, peer: u64, committee: &Committee) -> Result<(), Impossible> {
        let Some(pair) = self
            .peers
            .get_mut(&peer)
            .and_then(|pairs| pairs.get_mut(committee))
        else {
            return Ok(());
        };
        let Some(question) = pair.question.take() else {
            return Ok(());
        };
        pair.missed += 1;
        let is_last = pair.missed >= MISSES;
        close_question(&mut self.polls, question.number);
        self.change(Change::Silent, About::Nothing)?;
        if is_last {
            self.close(peer)?;
        }
        self.finish_polls()
    }

    fn finish_polls(&mut self) -> Result<(), Impossible> {
        while let Some(i) = self.polls.iter().position(|poll| poll.open.is_empty()) {
            let poll = self.polls.remove(i);
            if poll.common {
                self.due = Some(self.now + PERIOD);
            }
            let mut is_proven = true;
            for committee in &poll.committees {
                let Some(head) = self.heads.get_mut(committee) else {
                    continue;
                };
                head.last = poll.proofs.get(committee).copied();
                is_proven &= head.proven().is_some();
                self.check(committee)?;
            }
            if !is_proven {
                self.change(Change::Unproven, About::Nothing)?;
            }
        }
        Ok(())
    }

    /// Догнан ли комитет. Догнанным он остаётся, пока не отстанет больше чем на [`FAR`].
    fn check(&mut self, committee: &Committee) -> Result<(), Impossible> {
        let is_working = self.is_working();
        let Some(head) = self.heads.get_mut(committee) else {
            return Ok(());
        };
        let is_near = head
            .proven()
            .is_some_and(|proven| proven <= head.own.saturating_add(NEAR));
        if head.caught_up || !is_working || !is_near {
            return Ok(());
        }
        head.caught_up = true;
        let change = match committee {
            Committee::Registry => Change::RegistryCaughtUp,
            Committee::Other(_) => Change::OtherCaughtUp,
        };
        self.change(change, About::Nothing)
    }

    fn grow(&mut self, committee: &Committee, height: u64) -> Result<(), Impossible> {
        if let Some(head) = self.heads.get_mut(committee) {
            head.grow(height, self.now);
        }
        self.check(committee)
    }

    fn part(&mut self, peer: u64, number: u64, reply: PartReply) -> Result<(), Impossible> {
        let asked = |part: &Part| part.peer == peer && part.question == number;
        let Some((committee, head)) = self.heads.iter_mut().find_map(|(committee, head)| {
            head.part.filter(asked)?;
            Some((committee.clone(), head))
        }) else {
            return Ok(());
        };
        match reply {
            PartReply::Valid(height) if height > head.own => {
                head.part = None;
                self.change(Change::PartValid, About::Nothing)?;
                if !self.is_working() {
                    return Ok(());
                }
                if let Some(head) = self.heads.get_mut(&committee) {
                    head.giver = Some(peer);
                    head.pause = PAUSE[0];
                }
                self.grow(&committee, height)
            }
            PartReply::Wrong => {
                head.part = None;
                self.change(Change::PartWrong, About::Peer(peer))
            }
            PartReply::Overloaded => {
                self.part_failed(&committee);
                self.change(Change::Silent, About::Nothing)
            }
            // Часть не выше своей головы ничего не продолжает: это тоже «нет».
            PartReply::Missing | PartReply::Valid(_) => {
                self.part_failed(&committee);
                Ok(())
            }
        }
    }

    fn part_failed(&mut self, committee: &Committee) {
        if let Some(head) = self.heads.get_mut(committee)
            && let Some(part) = head.part.take()
            && part.from == head.own + 1
        {
            head.tried.insert(part.peer);
        }
    }

    /// На каждый комитет — один запрос первой недостающей части.
    fn ask_parts(&mut self) {
        if !self.is_working() {
            return;
        }
        for (committee, head) in &mut self.heads {
            if head.part.is_some() || head.best.is_none_or(|best| best <= head.own) {
                continue;
            }
            if head.again.is_some_and(|again| again <= self.now) {
                head.again = None;
                head.tried.clear();
            }
            let is_new = |peer: &u64| !head.tried.contains(peer);
            let peer = head.giver.filter(is_new);
            let Some(peer) = peer.or_else(|| self.peers.keys().copied().find(is_new)) else {
                if head.again.is_none() {
                    head.again = Some(self.now + head.pause);
                    head.pause = (head.pause * 2).min(PAUSE[1]);
                }
                continue;
            };
            self.questions += 1;
            head.again = None;
            head.part = Some(Part {
                peer,
                question: self.questions,
                from: head.own + 1,
                until: self.now + REPLY,
            });
            self.actions.push(Action::AskPart {
                peer,
                question: self.questions,
                committee: committee.clone(),
                from: head.own + 1,
            });
        }
    }
}

fn close_question(polls: &mut [Poll], number: u64) {
    for poll in polls {
        poll.open.remove(&number);
    }
}
