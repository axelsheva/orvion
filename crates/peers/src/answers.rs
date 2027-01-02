//! Ответы пиров и журналы без сокетов и потоков: docs/d3/a07-network.md#checked-answers.

use crate::Error;
use crate::files::Files;
use chain::{Answer, Caller, Checked, Fault, Lack, State};
use format::block::{Header, Quorum, Source};
use format::net::{Head, HeadSource, History, HistoryRequest, LastHeight, Message, Method};
use format::node::Decided;
use format::proof::{block_id, quorum};
use format::record::{Hash, Nothing, Positive};
use format::registry::{Committee as Members, Genesis, OfCommittee};
use format::{Num, Valid, write};
use node::{
    Action, Admission, Basis, Clock, Committee, Conflict, Event, HeadReply, Kept, Node, Order,
    PartReply, State as Phase, Trust, is_awake,
};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use store::Dir;
use time::Reading;
use types::Label;

mod sources;

use sources::{OWN, Sources};

/// Предел работы над блоком. Его спрашивают из потока проверки: docs/d3/a08-consensus.md#block.
pub type Limit = Arc<dyn Fn() -> Result<(), Lack> + Send + Sync>;

/// Метка второго вопроса: блок своей высоты у того, чья часть её не продолжает.
const SECOND: u64 = 1 << 63;
/// Вопросов одному пиру помнят не больше, чем `net`.
const QUESTIONS: usize = 64;

/// Что сделать с сеансами и потоками.
pub(crate) enum Out {
    Send {
        peer: u64,
        method: Method,
        reply_to: Option<Positive>,
        mark: u64,
    },
    /// Проверить блок в другом потоке.
    Check(Box<Job>),
    /// Закрыть сеанс. За нарушение пиру не звонят и его не принимают до конца паузы.
    Close { peer: u64, is_violation: bool },
    /// Исключить адрес.
    Exclude { peer: u64 },
}

enum Asked {
    Head(Label),
    Part {
        committee: Label,
        from: u64,
    },
    /// Второй вопрос и номер вопроса о части, из-за которой его задали.
    Own {
        committee: Label,
        height: u64,
        question: u64,
    },
}

/// Часть, которую проверяют.
struct Part {
    peer: u64,
    question: u64,
    committee: Label,
}

/// Подтверждение и состав.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Proof {
    Good,
    /// Состав этой эпохи узлу неизвестен.
    Later,
    Bad,
}

/// Свой блок и чужое подтверждение той же высоты.
enum Compared {
    /// Своего блока на этой высоте нет.
    Nothing,
    /// Блоки разные, но без основания спор не судят.
    NoBasis,
    Found(Conflict),
}

type Composition = Arc<BTreeMap<Label, Members>>;

pub(crate) struct Core {
    node: Node,
    /// Пусто только внутри вызова, который пишет: его ошибка завершает процесс.
    trust: Option<Trust<Dir>>,
    chains: BTreeMap<Label, chain::Node<Dir>>,
    members: Composition,
    clock: Clock,
    now: Reading,
    /// О какой нехватке узел уже знает.
    lack: Option<node::Lack>,
    asked: BTreeMap<u64, BTreeMap<u64, Asked>>,
    /// Последний запрос части каждого комитета. Ответ на прежний опоздал.
    wanted: BTreeMap<Label, u64>,
    /// Последняя проверка каждого комитета. Новая отменяет прежнюю.
    jobs: BTreeMap<Label, Arc<AtomicBool>>,
    /// Проверенный блок, пока узел решает, сохранить ли его.
    ready: Option<(Label, Checked, Quorum)>,
    sources: Sources,
    /// Каждый раз новые 32 случайных байта.
    pub random: Box<dyn FnMut() -> Hash>,
    pub out: Vec<Out>,
    /// Что показать оператору.
    pub told: Vec<String>,
}

/// Проверка блока: исполняют её вне цикла, чтобы большой блок его не держал.
pub(crate) struct Job {
    part: Part,
    // shortcut: копия состояния на каждый блок. Общее состояние нужно, когда копия превысит 100 мс.
    state: State,
    decided: Box<Valid<Decided>>,
    members: Composition,
    is_over: Arc<AtomicBool>,
}

pub(crate) struct Done {
    part: Part,
    certificate: Quorum,
    answer: Answer,
}

impl Done {
    pub fn peer(&self) -> u64 {
        self.part.peer
    }
}

impl Job {
    pub fn peer(&self) -> u64 {
        self.part.peer
    }

    pub fn run(self, limit: &Limit) -> Done {
        let is_later = Cell::new(false);
        let certified = |source: &Source| {
            let found = proof(&self.members, &source.header, &source.certificate);
            is_later.set(is_later.get() || found == Proof::Later);
            found == Proof::Good
        };
        let mut proceed = || {
            if self.is_over.load(Ordering::Relaxed) {
                return Err(Lack::Time);
            }
            limit()
        };
        let mut caller = Caller {
            certified: Some(&certified),
            proceed: &mut proceed,
        };
        let answer = self.state.check(&write(&self.decided.block), &mut caller);
        Done {
            part: self.part,
            certificate: self.decided.certificate.clone(),
            answer: if is_later.get() {
                Answer::Invalid(Fault::Later("источник из другой эпохи"))
            } else {
                answer
            },
        }
    }
}

/// Тот ли это блок и подписал ли его состав genesis. Сеть и комитет сверяет вызывающий.
fn proof(members: &BTreeMap<Label, Members>, header: &Header, certificate: &Quorum) -> Proof {
    if certificate.block != block_id(header) || certificate.place != header.place {
        return Proof::Bad;
    }
    // Переходов эпох в P1 ещё нет.
    if header.place.epoch.get() > 0 {
        return Proof::Later;
    }
    match members.get(&header.place.committee) {
        Some(members) if quorum(members, certificate) => Proof::Good,
        _ => Proof::Bad,
    }
}

fn source(decided: &Decided) -> Result<Valid<Source>, Error> {
    let source = Source {
        header: decided.block.header.clone(),
        certificate: decided.certificate.clone(),
    };
    Valid::new(source).map_err(|_| Error::Setup("сертификат принятого блока не сертификат высоты"))
}

impl Core {
    /// `follow` — комитет денег, за которым следят вместе с реестром.
    pub fn new(
        files: Files,
        genesis: &Genesis,
        follow: Label,
        clock: Clock,
        now: Reading,
        sources: Vec<node::Source>,
        random: Box<dyn FnMut() -> Hash>,
    ) -> Self {
        let Files { trust, chains } = files;
        let trusted = trust.network().trusted();
        let is_stopped = matches!(trust.basis(None), Basis::Stopped(_));
        let own = |committee: &Label| chains[committee].state().height();
        let genesis_id = Some(trusted.genesis_id);
        let node = Node::new(now, genesis_id, is_stopped, own(&trusted.committee));
        let needed = Event::Needed {
            own: own(&follow),
            committee: follow,
            // Чужих высот реестр P1 ещё не называет.
            named: false,
        };
        let members = genesis.committees.as_slice().iter();
        let members = members.map(|named| (named.committee.clone(), named.members.clone()));
        let mut core = Self {
            node,
            trust: Some(trust),
            chains,
            members: Arc::new(members.collect()),
            clock,
            now,
            lack: None,
            asked: BTreeMap::new(),
            wanted: BTreeMap::new(),
            jobs: BTreeMap::new(),
            ready: None,
            sources: Sources::new(sources),
            random,
            out: Vec::new(),
            told: Vec::new(),
        };
        // Комитет понадобиться может в любом состоянии, действий до первого пира нет.
        let (_, possible) = core.node.handle(now, needed);
        possible.expect("комитет добавляют в любом состоянии");
        core
    }

    pub fn phase(&self) -> Phase {
        self.node.state()
    }

    pub fn trust(&self) -> &Trust<Dir> {
        self.trust.as_ref().expect("журнал основания открыт")
    }

    pub fn chain(&self, committee: &Label) -> Option<&State> {
        self.chains.get(committee).map(chain::Node::state)
    }

    fn is_working(&self) -> bool {
        matches!(self.phase(), Phase::CatchingUp | Phase::Ready)
    }

    /// Отдать событие узлу и исполнить действия. `false` — в этом состоянии такого не бывает.
    fn event(&mut self, event: Event) -> Result<bool, Error> {
        let (actions, possible) = self.node.handle(self.now, event);
        for action in actions {
            match action {
                Action::Do(Order::SavePart) => self.save()?,
                Action::Do(order) => self.told.push(format!("поручение {order:?}")),
                Action::Close { peer } => {
                    self.sources.left(peer);
                    self.close(peer, false);
                }
                Action::Exclude { peer } => self.out.push(Out::Exclude { peer }),
                Action::AskHead {
                    peer,
                    question,
                    committee,
                } => {
                    let committee = self.label(committee);
                    let method = Method::AskHead(OfCommittee {
                        committee: committee.clone(),
                    });
                    self.ask(peer, question, method, Asked::Head(committee));
                }
                Action::AskPart {
                    peer,
                    question,
                    committee,
                    from,
                } => {
                    let committee = self.label(committee);
                    self.wanted.insert(committee.clone(), question);
                    let asked = Asked::Part {
                        committee: committee.clone(),
                        from,
                    };
                    self.ask_block(peer, question, committee, from, asked);
                }
            }
        }
        if self.phase() == Phase::Stopped {
            self.close_sources();
        }
        Ok(possible.is_ok())
    }

    fn label(&self, committee: Committee) -> Label {
        match committee {
            Committee::Registry => self.trust().network().trusted().committee.clone(),
            Committee::Other(label) => label,
        }
    }

    fn close(&mut self, peer: u64, is_violation: bool) {
        self.asked.remove(&peer);
        self.out.push(Out::Close { peer, is_violation });
    }

    fn ask(&mut self, peer: u64, mark: u64, method: Method, asked: Asked) {
        let known = self.asked.entry(peer).or_default();
        known.insert(mark, asked);
        if known.len() > QUESTIONS {
            known.pop_first();
        }
        self.out.push(Out::Send {
            peer,
            method,
            reply_to: None,
            mark,
        });
    }

    fn ask_block(&mut self, peer: u64, mark: u64, committee: Label, height: u64, asked: Asked) {
        // Высоту больше предела формата никто не подтвердит.
        if let Ok(height) = Num::new(height) {
            let method = Method::AskHistory(HistoryRequest { committee, height });
            self.ask(peer, mark, method, asked);
        }
    }

    /// Записать блок, который узел велел сохранить. Ошибка записи завершает процесс.
    fn save(&mut self) -> Result<(), Error> {
        let Some((committee, checked, certificate)) = self.ready.take() else {
            return Ok(());
        };
        if let Some(chain) = self.chains.remove(&committee) {
            let chain = chain.accept(checked, certificate)?;
            self.chains.insert(committee, chain);
        }
        Ok(())
    }

    /// Прошло время: сроки узла и возраст основания.
    pub fn tick(&mut self, now: Reading) -> Result<(), Error> {
        if !is_awake(self.now, now) {
            self.close_sources();
        }
        self.now = now;
        self.event(Event::Tick)?;
        let phase = self.phase();
        if phase != Phase::Checking {
            self.lack = None;
        }
        let event = match (phase, self.trust().basis(self.clock.time(now))) {
            (Phase::Checking, Basis::Enough { .. }) => return self.enter(),
            (Phase::Checking, Basis::Lack(lack)) if self.lack != Some(lack) => {
                self.lack = Some(lack);
                self.told.push(format!("основания нет: {lack:?}"));
                Event::Lacking
            }
            (Phase::CatchingUp | Phase::Ready, Basis::Lack(lack)) => {
                self.told.push(format!("основание устарело: {lack:?}"));
                Event::Stale
            }
            _ => return self.ask_sources(),
        };
        self.event(event)?;
        self.ask_sources()
    }

    /// Своей точки достаточно.
    fn enter(&mut self) -> Result<(), Error> {
        let height = self.trust().own().height;
        self.event(Event::Enough { height })?;
        Ok(())
    }

    /// Открыт сеанс. `false` — узлу он не нужен, его закрывают.
    pub fn opened(&mut self, peer: u64) -> Result<bool, Error> {
        let is_needed = self.event(Event::Session { peer })?;
        if is_needed {
            self.sources.joined(peer);
            self.ask_sources()?;
        }
        Ok(is_needed)
    }

    pub fn gone(&mut self, peer: u64) -> Result<(), Error> {
        self.asked.remove(&peer);
        self.sources.left(peer);
        // Сеанс с источником узлу не называли, и его уход узел пропустит.
        self.event(Event::Gone { peer })?;
        Ok(())
    }

    /// По адресу ответила другая сеть или узел без общей версии.
    pub fn refused(&mut self, peer: u64, is_foreign: bool) -> Result<(), Error> {
        self.event(if is_foreign {
            Event::Foreign { peer }
        } else {
            Event::NoVersion { peer }
        })?;
        Ok(())
    }

    /// Сообщение пира. `mark` — метка вопроса, на который это ответ.
    pub fn received(
        &mut self,
        peer: u64,
        message: &Message,
        mark: Option<u64>,
        now: Reading,
    ) -> Result<(), Error> {
        // Раньше ответа: после сна он уже не годится, а круг начался до сна.
        if !is_awake(self.now, now) {
            self.tick(now)?;
        }
        let number = message.envelope().number;
        match message.method() {
            Method::AskHistory(asked) => {
                let answer = self.history(asked).map(Method::History);
                self.reply(peer, number, answer)?;
            }
            Method::AskHead(asked) => {
                let answer = self.head(&asked.committee).map(Method::Head);
                self.reply(peer, number, answer)?;
            }
            Method::AskCheckpoint(asked) => {
                let answer = Method::Checkpoint(self.checkpoint(asked));
                self.reply(peer, number, Ok(answer))?;
            }
            // Ключа ответов у узла нет: источник — отдельная роль.
            Method::AskSource(_) => self.reply(peer, number, Ok(Method::Overload(Nothing {})))?,
            answer if let Some(mark) = mark.filter(|mark| (OWN..SECOND).contains(mark)) => {
                self.source_answered(peer, mark, answer)?;
            }
            answer => {
                let asked = mark.and_then(|mark| {
                    let asked = self.asked.get_mut(&peer)?.remove(&mark)?;
                    Some((mark, asked))
                });
                if let Some((mark, asked)) = asked {
                    self.answered(peer, mark, asked, answer)?;
                }
            }
        }
        Ok(())
    }

    fn reply(
        &mut self,
        peer: u64,
        question: Positive,
        answer: Result<Method, Error>,
    ) -> Result<(), Error> {
        let method = match answer {
            // Принятое цело. Вопрос пира не повод завершать процесс.
            Err(Error::Store(store::Error::Unread(why))) => {
                self.told.push(format!("блок для пира не прочитан: {why}"));
                Method::Overload(Nothing {})
            }
            answer => answer?,
        };
        self.out.push(Out::Send {
            peer,
            method,
            reply_to: Some(question),
            mark: 0,
        });
        Ok(())
    }

    fn history(&self, asked: &HistoryRequest) -> Result<History, Error> {
        let Some(chain) = self.chains.get(&asked.committee) else {
            return Ok(History::Absent(last(0)));
        };
        Ok(match chain.block(asked.height.get())? {
            Some(decided) => History::Block(Box::new(decided)),
            None => History::Absent(last(chain.state().height())),
        })
    }

    fn head(&self, committee: &Label) -> Result<Head, Error> {
        let Some(chain) = self.chains.get(committee) else {
            return Ok(Head::Unfollowed(Nothing {}));
        };
        Ok(match chain.block(chain.state().height())? {
            Some(decided) => Head::Head(Box::new(HeadSource {
                source: source(&decided)?,
            })),
            None => Head::Start(Nothing {}),
        })
    }

    fn answered(
        &mut self,
        peer: u64,
        mark: u64,
        asked: Asked,
        answer: &Method,
    ) -> Result<(), Error> {
        match (asked, answer) {
            (Asked::Head(committee), Method::Head(head)) => {
                self.judge_head(peer, mark, &committee, head)
            }
            (Asked::Head(_), _) => self.head_event(peer, mark, HeadReply::Overloaded),
            (Asked::Part { committee, from }, Method::History(History::Block(decided))) => {
                let part = Part {
                    peer,
                    question: mark,
                    committee,
                };
                self.judge_part(part, from, decided)
            }
            (Asked::Part { .. }, Method::History(History::Absent(_))) => {
                self.part_event(peer, mark, PartReply::Missing)
            }
            (Asked::Part { .. }, _) => self.part_event(peer, mark, PartReply::Overloaded),
            (
                Asked::Own {
                    committee,
                    height,
                    question,
                },
                Method::History(answer),
            ) => {
                let part = Part {
                    peer,
                    question,
                    committee,
                };
                self.judge_own(part, height, answer)
            }
            (Asked::Own { question, .. }, _) => self.part_event(peer, question, PartReply::Missing),
        }
    }

    fn head_event(&mut self, peer: u64, question: u64, reply: HeadReply) -> Result<(), Error> {
        self.event(Event::Head {
            peer,
            question,
            reply,
        })?;
        Ok(())
    }

    fn part_event(&mut self, peer: u64, question: u64, reply: PartReply) -> Result<(), Error> {
        self.event(Event::Part {
            peer,
            question,
            reply,
        })?;
        Ok(())
    }

    /// Нарушение: сеанс закрывают, даже если узел этого ответа уже не ждал. Строку «часть неверна» узлу не
    /// называют: она закрыла бы сеанс без паузы, а часть у другого просит и потеря пира.
    fn violated(&mut self, peer: u64, why: &str) -> Result<(), Error> {
        self.told.push(format!("пир {peer}: {why}"));
        self.close(peer, true);
        self.gone(peer)
    }

    fn missing(&mut self, part: &Part, why: &str) -> Result<(), Error> {
        self.told
            .push(format!("пир {}: часть не взята, {why}", part.peer));
        self.part_event(part.peer, part.question, PartReply::Missing)
    }

    /// Подтверждение блока этого комитета и этой сети.
    fn proof(&self, committee: &Label, header: &Header, certificate: &Quorum) -> Proof {
        let (place, trusted) = (&header.place, self.trust().network().trusted());
        if place.committee != *committee
            || place.genesis_id != trusted.genesis_id
            || place.chain_id != trusted.chain_id
        {
            return Proof::Bad;
        }
        proof(&self.members, header, certificate)
    }

    fn judge_head(
        &mut self,
        peer: u64,
        question: u64,
        committee: &Label,
        head: &Head,
    ) -> Result<(), Error> {
        let found = match head {
            Head::Start(_) => return self.head_event(peer, question, HeadReply::Start),
            Head::Unfollowed(_) => {
                return self.head_event(peer, question, HeadReply::NotFollowed);
            }
            Head::Head(found) => &found.source,
        };
        match self.proof(committee, &found.header, &found.certificate) {
            Proof::Bad => return self.violated(peer, "неверное подтверждение головы"),
            Proof::Later => {
                self.told.push(format!("пир {peer}: голова другой эпохи"));
                return self.head_event(peer, question, HeadReply::Waits);
            }
            Proof::Good => {}
        }
        let height = found.header.place.height.get();
        match self.compare(committee, found)? {
            Compared::Nothing | Compared::NoBasis | Compared::Found(Conflict::Same) => {
                self.head_event(peer, question, HeadReply::Proven(height))
            }
            Compared::Found(Conflict::Stopped) => self.conflict(),
            Compared::Found(Conflict::Old) => self.old(peer),
            Compared::Found(Conflict::Bad) => self.violated(peer, "неверное подтверждение головы"),
            Compared::Found(why @ (Conflict::Headers | Conflict::OwnHistory)) => {
                self.told
                    .push(format!("пир {peer}: спор не решён, {why:?}"));
                self.head_event(peer, question, HeadReply::Unproven)
            }
        }
    }

    /// Сверить верное подтверждение со своим блоком той же высоты.
    fn compare(&mut self, committee: &Label, theirs: &Valid<Source>) -> Result<Compared, Error> {
        let (Some(chain), Some(members)) =
            (self.chains.get(committee), self.members.get(committee))
        else {
            return Ok(Compared::Nothing);
        };
        let ours = match chain.block(theirs.header.place.height.get()) {
            Ok(Some(ours)) => ours,
            Ok(None) => return Ok(Compared::Nothing),
            Err(store::Error::Unread(why)) => {
                self.told.push(format!("свой блок не прочитан: {why}"));
                return Ok(Compared::Found(Conflict::OwnHistory));
            }
            Err(error) => return Err(error.into()),
        };
        if block_id(&ours.block.header) == block_id(&theirs.header) {
            return Ok(Compared::Found(Conflict::Same));
        }
        // Основания нет — нет и права остановиться. Голову спросят ещё раз.
        let (true, Some(now)) = (self.is_working(), self.clock.time(self.now)) else {
            return Ok(Compared::NoBasis);
        };
        // Ошибка чтения своего блока — тоже ошибка журнала. Её замечают после вызова.
        let broken = Cell::new(None);
        let kept = |height, id: &_| match chain.block(height) {
            Ok(own) => own
                .is_some_and(|own| block_id(&own.block.header) == *id)
                .then_some(Kept::Own),
            Err(error) => {
                broken.set(Some(error));
                None
            }
        };
        let trust = self.trust.take().expect("журнал основания открыт");
        // shortcut: заголовки чужой ветки вниз не просят. Разобранных споров нет до orvion-x09.99.
        let (trust, conflict) =
            trust.conflict(members, &source(&ours)?, theirs, &[], &kept, now)?;
        if let Some(error) = broken.take() {
            return Err(error.into());
        }
        self.trust = Some(trust);
        Ok(Compared::Found(conflict))
    }

    fn conflict(&mut self) -> Result<(), Error> {
        self.told
            .push("два подтверждённых блока одной высоты".into());
        self.event(Event::Conflict)?;
        Ok(())
    }

    fn old(&mut self, peer: u64) -> Result<(), Error> {
        self.told.push(format!("пир {peer}: старое подтверждение"));
        self.event(Event::OldConflict { peer })?;
        Ok(())
    }

    fn judge_part(&mut self, part: Part, from: u64, decided: &Valid<Decided>) -> Result<(), Error> {
        let header = &decided.block.header;
        match self.proof(&part.committee, header, &decided.certificate) {
            Proof::Bad => return self.violated(part.peer, "неверное подтверждение части"),
            Proof::Later => return self.missing(&part, "эпоха другая"),
            Proof::Good => {}
        }
        // Раньше высоты и срока: опоздавшее противоречие — тоже противоречие.
        if self.is_disputed(&part, &source(decided)?)? {
            return Ok(());
        }
        if header.place.height.get() != from {
            return self.violated(part.peer, "часть другой высоты");
        }
        let Some(state) = self.chain(&part.committee) else {
            return Ok(());
        };
        let own = state.height();
        // Эту высоту уже просят у другого или она есть. Опоздать — не нарушение.
        if self.wanted.get(&part.committee) != Some(&part.question) || from != own + 1 {
            return self.missing(&part, "ответ опоздал");
        }
        if header.parent != *state.parent() {
            if own == 0 {
                return self.violated(part.peer, "первый блок не от genesis");
            }
            let asked = Asked::Own {
                committee: part.committee.clone(),
                height: own,
                question: part.question,
            };
            self.ask_block(
                part.peer,
                part.question | SECOND,
                part.committee,
                own,
                asked,
            );
            return Ok(());
        }
        let state = state.clone();
        let is_over = Arc::new(AtomicBool::new(false));
        if let Some(before) = self.jobs.insert(part.committee.clone(), is_over.clone()) {
            before.store(true, Ordering::Relaxed);
        }
        self.out.push(Out::Check(Box::new(Job {
            part,
            state,
            decided: Box::new(decided.clone()),
            members: self.members.clone(),
            is_over,
        })));
        Ok(())
    }

    /// Блок своей высоты от пира, часть которого её не продолжает.
    fn judge_own(&mut self, part: Part, height: u64, answer: &History) -> Result<(), Error> {
        let History::Block(decided) = answer else {
            return self.violated(part.peer, "блока под своей частью не дал");
        };
        let header = &decided.block.header;
        match self.proof(&part.committee, header, &decided.certificate) {
            Proof::Bad => return self.violated(part.peer, "неверное подтверждение"),
            Proof::Later => return self.missing(&part, "эпоха другая"),
            Proof::Good => {}
        }
        if self.is_disputed(&part, &source(decided)?)? {
            return Ok(());
        }
        if header.place.height.get() != height {
            return self.violated(part.peer, "блок другой высоты");
        }
        self.violated(part.peer, "часть не продолжает его же блок")
    }

    /// Спор о блоке от пира: события по таблице спора. `false` — спора нет.
    fn is_disputed(&mut self, part: &Part, source: &Valid<Source>) -> Result<bool, Error> {
        match self.compare(&part.committee, source)? {
            Compared::Nothing | Compared::Found(Conflict::Same | Conflict::Bad) => {
                return Ok(false);
            }
            Compared::NoBasis => self.missing(part, "основания нет")?,
            Compared::Found(Conflict::Stopped) => self.conflict()?,
            Compared::Found(Conflict::Old) => self.old(part.peer)?,
            Compared::Found(Conflict::Headers | Conflict::OwnHistory) => {
                self.missing(part, "спор не решён")?;
            }
        }
        Ok(true)
    }

    /// Ответ проверки блока.
    pub fn checked(&mut self, done: Done) -> Result<(), Error> {
        let Done {
            part,
            certificate,
            answer,
        } = done;
        let checked = match answer {
            Answer::Valid(checked) => *checked,
            Answer::Unchecked(lack) => {
                return self.missing(&part, &format!("проверке не хватило: {lack:?}"));
            }
            Answer::Invalid(Fault::Later(why)) => return self.missing(&part, why),
            Answer::Invalid(fault) => {
                return self.violated(
                    part.peer,
                    &format!("блок с подтверждением неверен: {fault:?}"),
                );
            }
        };
        let height = checked.block().header.place.height.get();
        // Точек в блоках P1 ещё нет, поэтому `admits_point` не спрашивают: orvion-x09.30.
        match self.trust().admits(&part.committee, height, &checked.id()) {
            Admission::Yes => {}
            other => return self.missing(&part, &format!("основание её не пускает: {other:?}")),
        }
        self.ready = Some((part.committee.clone(), checked, certificate));
        self.part_event(part.peer, part.question, PartReply::Valid(height))?;
        // Узел этой части уже не ждал.
        self.ready = None;
        Ok(())
    }
}

fn last(height: u64) -> LastHeight {
    LastHeight {
        head: Num::new(height).expect("своя высота в пределе"),
    }
}
