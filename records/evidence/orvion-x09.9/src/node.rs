//! Слой между ядром Malachite и журналом голосов: порядок и перезапуск из docs/adr/0002-bft-votes.md#journal.

use crate::core::*;
use crate::tap::{Kind, Spot, Tap};
use arc_malachitebft_core_consensus as bft;
use arc_malachitebft_core_types as ct;
use bft::{
    Effect, LivenessMsg, LocallyProposedValue, Resumable, Resume, SignedConsensusMsg, process,
};
use ct::{NilOrVal, Round, Timeout, TimeoutKind, VoteType};
use format::block::{Block, Proposal, Quorum, RoundCertificate, Vote, VoteKind};
use format::node::{Decided, Frame};
use format::record::{Hash, Signature};
use format::votes::{AlienMessage, Message, Point, Polka, Summary, Validity, VoteData};
use format::{Valid, write};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashSet, VecDeque};
use std::rc::Rc;
use store::{Disk, Error, Journal};
use votes::VoteLog;

/// Намеренная ошибка слоя.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Bug {
    #[default]
    None,
    /// Сообщение уходит раньше границы.
    SendEarly,
    /// Повтор пропускает отказы в подписи.
    NoAbstained,
    /// Повтор пропускает таймеры.
    NoTimers,
    /// После повтора собирают новый блок вместо сохранённого.
    NewBlock,
    /// Во время повтора сообщения уходят.
    SendInReplay,
    /// Контроль: подпись выходит без записи и без границы, прежних подписей не помнят.
    NoRule,
    /// Граница перед подписью есть, но в журнале одни входы ядра, как у движка Malachite.
    InputsOnly,
    /// Повтор своего блока, как в движке Malachite (#1625), без нашего обхода.
    EngineReplay,
    /// Тело берут и без подписанного предложения, как движок собирает его из частей.
    LooseBodies,
    /// Обе прошлые: условия дефекта #1625.
    Issue1625,
    /// Условия #1625 и журнал из одних входов.
    Issue1625InputsOnly,
    /// При наблюдении свои прежние сообщения не сверяют с журналом.
    LateCheck,
    /// Предголоса раунда `vr` не запрашивают.
    NoPolkaRequest,
    /// После остановки историю блоков не откатывают к её точке: ошибка модели, а не узла.
    KeepHistory,
    /// Ошибка пакета `store`: запуск не удаляет старую заготовку части.
    KeepSpare,
    /// Ошибка пакета `store`: имя новой части не фиксируют в каталоге.
    NoPartSync,
}

impl Bug {
    fn replays_like_engine(self) -> bool {
        matches!(
            self,
            Self::EngineReplay | Self::Issue1625 | Self::Issue1625InputsOnly
        )
    }

    fn takes_loose_bodies(self) -> bool {
        matches!(
            self,
            Self::LooseBodies | Self::Issue1625 | Self::Issue1625InputsOnly
        )
    }

    /// Подписи в журнал не пишут.
    fn forgets(self) -> bool {
        matches!(
            self,
            Self::NoRule | Self::InputsOnly | Self::Issue1625InputsOnly
        )
    }
}

/// Допуск пропадает, когда просят подписать этот вид в этом раунде высоты 1, и возвращается через `time`.
#[derive(Clone, Copy, Debug)]
pub struct Deny {
    pub kind: Kind,
    pub round: u64,
    pub time: u64,
}

pub struct Config {
    pub size: usize,
    pub bug: Bug,
    pub deny: Option<Deny>,
}

/// Что переживает остановку узла и не лежит в его журнале: история блоков, допуск реестра и наблюдения проверяющего.
#[derive(Default)]
pub struct Outside {
    pub history: BTreeMap<u64, Valid<Decided>>,
    /// Когда блок попал в историю: высота и точка события. Остановка раньше этой точки его убирает.
    pub added: BTreeMap<u64, usize>,
    pub deny_until: Option<u64>,
    /// В какой точке этого события пропал допуск.
    pub denied: Option<usize>,
    /// Сообщения, которые слой попытался отправить во время повтора.
    pub sent_in_replay: usize,
    /// Подписи, которые узел получил от модуля подписи.
    pub signed: usize,
    /// Журнал не открылся, и узла больше нет.
    pub halt: Option<Halt>,
}

#[derive(Clone, Debug)]
pub enum Msg {
    Vote(Vote),
    Proposal(Proposal),
    Body(Valid<Block>),
    Polka(Quorum),
    Round(Valid<RoundCertificate>),
    Decided(Box<Valid<Decided>>),
    NeedBody(Hash),
    /// Предголоса раунда `vr` за блок: высота, раунд, ID. Строка 7 расхождений ADR 0002.
    NeedPolka(u64, u64, Hash),
    NeedHeight(u64),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Clock {
    Propose(u64),
    Prevote(u64),
    Precommit(u64),
    Rebroadcast(u64),
}

pub enum Out {
    Send { to: Option<u8>, msg: Rc<Msg> },
    Timer { clock: Clock, number: u64 },
}

/// Почему узел больше не работает.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Halt {
    /// Правильный отказ: журнал утрачен или найдено чужое сообщение.
    Stopped(String),
    /// Ошибка ядра, журнала или нашего слоя.
    Fault(String),
}

enum Todo {
    Input(Input),
    Start(u64),
    Propose(u64, u64),
}

type Log = VoteLog<Tap, Tap>;
pub const JOURNAL_NUMBER: Hash = [9; 32];

struct Layer {
    me: u8,
    tap: Tap,
    config: Rc<Config>,
    outside: Rc<RefCell<Outside>>,
    log: Option<Log>,
    halt: Option<Halt>,
    now: u64,
    height: u64,
    parent: Hash,
    replaying: bool,
    /// Записи этой высоты, которые уже в журнале.
    recorded: HashSet<Vec<u8>>,
    out: Vec<(usize, Out)>,
    todo: VecDeque<Todo>,
    deferred: Option<(u64, u64)>,
    bodies: BTreeMap<Hash, Valid<Block>>,
    prevotes: BTreeMap<(u64, Hash), BTreeMap<u8, Signature>>,
    polkas: BTreeMap<(u64, Hash), Quorum>,
    polkas_sent: BTreeSet<(u64, Hash)>,
    round_certificate: Option<Valid<RoundCertificate>>,
    /// Свои записанные сообщения высоты по порядку.
    own: Vec<(Message, Signature)>,
    /// Блок, который узел сам собрал для раунда.
    built: BTreeMap<u64, Hash>,
    /// Предложения высоты: блок, раунд, vr и ведущий.
    wanted: BTreeSet<(Hash, u64, Option<u64>, u8)>,
    answered: BTreeSet<(Hash, u64)>,
    timers: BTreeMap<Clock, u64>,
    timer_number: u64,
    locked: Option<Point>,
    candidate: Option<Point>,
    seen_old: HashSet<Vec<u8>>,
}

pub struct Node {
    core: bft::State<Ctx>,
    layer: Layer,
    /// Допуск ещё не дан: узел только сверяет чужие сообщения со своим журналом.
    pub observing: bool,
    /// Прочитанное до `VoteLog::open`: тела и кворумы он отдаёт только ID.
    records: Vec<VoteData>,
}

pub fn bytes(data: &VoteData) -> Vec<u8> {
    write(&Frame {
        number: num(1),
        data: data.clone(),
        hash: [0; 32],
    })
}

fn summary(me: u8) -> Summary {
    let place = place(1);
    Summary {
        genesis_id: place.genesis_id,
        chain_id: place.chain_id,
        committee: place.committee,
        key: public_key(me),
        first: num(1),
    }
}

/// Прочитать все записи журнала вторым проходом.
pub fn read_journal(tap: &Tap, size: usize) -> Result<Vec<(u64, VoteData)>, Error> {
    let number = tap
        .keys()
        .read("vote-journal")
        .map_err(|_| Error::Lost("нет номера журнала у ключа"))?;
    let number = number
        .try_into()
        .map_err(|_| Error::Lost("номер журнала испорчен"))?;
    let mut records = Vec::new();
    Journal::<VoteData, _>::open_sized(tap.clone(), Some(number), size, |part, data| {
        records.push((part, data));
    })?;
    Ok(records)
}

/// Новый журнал ключа.
pub fn create_journal(tap: &Tap, me: u8, size: usize) {
    let log = VoteLog::create_sized(tap.clone(), tap.keys(), JOURNAL_NUMBER, summary(me), size);
    log.expect("новый журнал");
}

fn round_of(round: Round) -> Option<u64> {
    round.as_u32().map(u64::from)
}

fn point(value: Option<&bft_round_value::RoundValue>) -> Option<Point> {
    value.map(|value| Point {
        round: num(number(value.round)),
        block: value.value.0,
    })
}

/// Ядро не отдаёт этот тип по имени, поэтому копируем два его поля.
mod bft_round_value {
    use super::*;
    pub struct RoundValue {
        pub value: Id,
        pub round: Round,
    }
}

/// h, r и вид: на это место у ключа одно сообщение.
pub type Slot = (u64, u64, u8);

pub fn slot(message: &Message) -> Slot {
    match message {
        Message::Proposal(m) => (m.place.height.get(), m.round.get(), 0),
        Message::Vote(m) => {
            let kind = if m.kind == VoteKind::Prevote { 1 } else { 2 };
            (m.place.height.get(), m.round.get(), kind)
        }
    }
}

fn message_kind(message: &Message) -> Kind {
    [Kind::Proposal, Kind::Prevote, Kind::Precommit][slot(message).2 as usize]
}

/// Высота сообщения и все подписанные сообщения внутри него.
pub fn contents(msg: &Msg) -> (Option<u64>, Vec<AlienMessage>) {
    let votes = |votes: Vec<Vote>| votes.into_iter().map(|v| AlienMessage::Vote(Box::new(v)));
    match msg {
        Msg::Vote(vote) => (
            Some(vote.message.place.height.get()),
            votes(vec![vote.clone()]).collect(),
        ),
        Msg::Proposal(proposal) => (
            Some(proposal.message.place.height.get()),
            vec![AlienMessage::Proposal(Box::new(proposal.clone()))],
        ),
        Msg::Polka(quorum) => (
            Some(quorum.place.height.get()),
            votes(quorum_votes(quorum)).collect(),
        ),
        Msg::Round(certificate) => (
            Some(certificate.place.height.get()),
            votes(certificate_votes(certificate)).collect(),
        ),
        Msg::Decided(decided) => (
            Some(decided.certificate.place.height.get()),
            votes(quorum_votes(&decided.certificate)).collect(),
        ),
        Msg::Body(block) => (Some(block.header.place.height.get()), vec![]),
        Msg::NeedBody(_) | Msg::NeedPolka(..) | Msg::NeedHeight(_) => (None, vec![]),
    }
}

pub fn is_signed(message: &AlienMessage) -> bool {
    match message {
        AlienMessage::Vote(vote) => is_signed_vote(vote),
        AlienMessage::Proposal(proposal) => is_signed_proposal(proposal),
        AlienMessage::Ready(_) => false,
    }
}

pub fn author(message: &AlienMessage) -> Option<u8> {
    match message {
        AlienMessage::Vote(vote) => Some(vote.index.get() as u8),
        AlienMessage::Proposal(proposal) => Some(proposal.index.get() as u8),
        AlienMessage::Ready(_) => None,
    }
}

fn is_quorum(quorum: &Quorum) -> bool {
    quorum.signatures.as_slice().len() >= QUORUM && quorum_votes(quorum).iter().all(is_signed_vote)
}

impl Layer {
    fn fault(&mut self, why: impl Into<String>) {
        if self.halt.is_none() {
            self.halt = Some(Halt::Fault(why.into()));
        }
    }

    fn put(&mut self, out: Out) {
        let at = self.tap.points();
        self.out.push((at, out));
    }

    fn send_to(&mut self, to: Option<u8>, msg: Msg) {
        if self.halt.is_some() {
            return;
        }
        if self.replaying {
            if self.config.bug != Bug::SendInReplay {
                return;
            }
            self.outside.borrow_mut().sent_in_replay += 1;
        }
        self.put(Out::Send {
            to,
            msg: Rc::new(msg),
        });
        self.tap.mark(Spot::Sent);
    }

    fn send(&mut self, msg: Msg) {
        self.send_to(None, msg);
    }

    /// Добавить запись, если её в журнале ещё нет.
    fn add(&mut self, data: VoteData, kind: Kind) {
        if self.halt.is_some() || !self.recorded.insert(bytes(&data)) {
            return;
        }
        self.tap.shared.borrow_mut().kinds.insert(kind);
        let result = self.log.as_mut().map(|log| log.add(data));
        if let Some(Err(error)) = result {
            self.fault(format!("журнал: {error:?}"));
        }
    }

    fn commit(&mut self) {
        if self.halt.is_some() {
            return;
        }
        let result = self.log.as_mut().map(|log| log.commit());
        match result {
            Some(Err(error)) => self.fault(format!("журнал: {error:?}")),
            _ => self.accepted(),
        }
    }

    fn accepted(&mut self) {
        self.tap.mark(Spot::Accepted);
        self.tap.shared.borrow_mut().kinds.clear();
    }

    fn save_body(&mut self, id: &Hash) {
        match self.bodies.get(id).cloned() {
            Some(block) => self.add(VoteData::Block(Box::new(block)), Kind::Data),
            None => self.fault(format!("нет тела блока {}", Id(*id))),
        }
    }

    /// Тело и кворум предголосов раунда обязаны стоять в журнале раньше подписи, которая на них опирается.
    fn save_polka(&mut self, round: u64, id: Hash) {
        self.collect(round, id);
        match self.polkas.get(&(round, id)).cloned() {
            Some(quorum) => match Valid::new(Polka { quorum }) {
                Ok(polka) => self.add(VoteData::Polka(Box::new(polka)), Kind::Data),
                Err(_) => self.fault("кворум не из предголосов"),
            },
            None => self.fault(format!("нет кворума предголосов {round} {}", Id(id))),
        }
    }

    /// Собрать кворум из принятых предголосов и разослать его один раз.
    fn collect(&mut self, round: u64, id: Hash) {
        if let Some(votes) = self.prevotes.get(&(round, id))
            && votes.len() >= QUORUM
            && !self.polkas.contains_key(&(round, id))
        {
            let votes = votes.iter().map(|(i, s)| (*i, s.clone())).collect();
            let quorum = quorum(VoteKind::Prevote, self.height, round, id, votes);
            self.polkas.insert((round, id), quorum);
        }
    }

    fn announce_polkas(&mut self) {
        if self.replaying {
            return;
        }
        let ready: Vec<_> = (self.prevotes.keys().chain(self.polkas.keys()))
            .filter(|key| !self.polkas_sent.contains(key))
            .copied()
            .collect();
        for (round, id) in ready {
            self.collect(round, id);
            if let Some(quorum) = self.polkas.get(&(round, id)).cloned()
                && self.polkas_sent.insert((round, id))
            {
                self.send(Msg::Polka(quorum));
            }
        }
    }

    fn is_admitted(&mut self, message: &Message) -> bool {
        let outside = &mut *self.outside.borrow_mut();
        if let Some(deny) = self.config.deny
            && outside.deny_until.is_none()
            && slot(message).0 == 1
            && slot(message).1 == deny.round
            && message_kind(message) == deny.kind
        {
            outside.deny_until = Some(self.now + deny.time);
            outside.denied = Some(self.tap.points());
        }
        outside.deny_until.is_none_or(|until| self.now >= until)
    }

    fn sign(&mut self, message: Message, valid_round: Option<u64>) -> Option<Signature> {
        if self.halt.is_some() {
            return None;
        }
        let (_, round, _) = slot(&message);
        let voted = match &message {
            Message::Vote(vote) if vote.kind == VoteKind::Precommit => vote.target,
            _ => None,
        };
        let voted = voted.map(|block| Point {
            round: num(round),
            block,
        });
        let locked = voted.clone().or(self.locked.clone());
        let candidate = voted.or(self.candidate.clone());
        let admitted = self.is_admitted(&message);
        if admitted {
            if let Message::Proposal(proposal) = &message {
                self.save_body(&proposal.block);
            }
            for point in locked.iter().chain(&candidate) {
                self.save_body(&point.block);
                self.save_polka(point.round.get(), point.block);
            }
            if let (Some(valid_round), Some(block)) = (valid_round, target(&message)) {
                self.save_polka(valid_round, block);
            }
        }
        let signature = sign(
            self.me,
            &match &message {
                Message::Proposal(message) => write(message),
                Message::Vote(message) => write(message),
            },
        );
        if self.config.bug == Bug::SendEarly && admitted {
            self.send_signed(&message, &signature);
        }
        if self.config.bug.forgets() {
            if self.config.bug != Bug::NoRule {
                self.commit();
            }
            self.own.push((message, signature.clone()));
            return admitted.then_some(signature);
        }
        let is_new = !self.own.iter().any(|(old, _)| *old == message);
        let kind = message_kind(&message);
        if is_new && admitted {
            self.tap.shared.borrow_mut().kinds.insert(kind);
        }
        let log = self.log.as_mut()?;
        let answer = log.sign(admitted, message.clone(), locked, candidate, |_| {
            Some(signature)
        });
        match answer {
            Ok(Some(signature)) => {
                self.accepted();
                self.outside.borrow_mut().signed += 1;
                if is_new {
                    self.own.push((message, signature.clone()));
                }
                Some(signature)
            }
            Ok(None) => {
                if admitted {
                    let stops = self.log.as_ref().map(|log| log.state().stops().len());
                    self.halt = Some(Halt::Fault(format!(
                        "честный узел остановлен: просят вторую подпись {:?}, остановок {stops:?}",
                        slot(&message)
                    )));
                }
                None
            }
            Err(error) => {
                self.fault(format!("подпись: {error:?}"));
                None
            }
        }
    }

    fn send_signed(&mut self, message: &Message, signature: &Signature) {
        let index = num(u64::from(self.me));
        match message {
            Message::Proposal(message) => {
                self.send(Msg::Proposal(Proposal {
                    message: message.clone(),
                    index,
                    signature: signature.clone(),
                }));
                if let Some(body) = self.bodies.get(&message.block).cloned() {
                    self.send(Msg::Body(body));
                }
            }
            Message::Vote(message) => self.send(Msg::Vote(Vote {
                message: message.clone(),
                index,
                signature: signature.clone(),
            })),
        }
    }

    /// Повторить свои записанные сообщения высоты, кворум предголосов наибольшего раунда, сертификат раунда и запросы.
    fn repeat(&mut self) {
        for (message, signature) in self.own.clone() {
            self.send_signed(&message, &signature);
        }
        if let Some(quorum) = self.polkas.values().next_back().cloned() {
            self.send(Msg::Polka(quorum));
        }
        if let Some(certificate) = self.round_certificate.clone() {
            self.send(Msg::Round(certificate));
        }
        self.ask_bodies();
    }

    fn ask_bodies(&mut self) {
        let known = self.wanted.iter().map(|(id, ..)| *id);
        let ids: BTreeSet<Hash> = known.chain(self.polkas.keys().map(|(_, id)| *id)).collect();
        for id in ids {
            if !self.bodies.contains_key(&id) {
                self.send(Msg::NeedBody(id));
            }
        }
        for (id, _, valid_round, _) in self.wanted.clone() {
            self.ask_polka(None, valid_round, id);
        }
    }

    /// Запросить предголоса раунда `vr`, на который ссылается повторное предложение.
    fn ask_polka(&mut self, to: Option<u8>, valid_round: Option<u64>, id: Hash) {
        let Some(round) = valid_round else { return };
        self.collect(round, id);
        if !self.polkas.contains_key(&(round, id)) && self.config.bug != Bug::NoPolkaRequest {
            self.send_to(to, Msg::NeedPolka(self.height, round, id));
        }
    }

    fn start_timer(&mut self, timeout: Timeout) {
        let Some(clock) = clock(timeout) else {
            return self.fault("неизвестный таймер");
        };
        self.timer_number += 1;
        self.timers.insert(clock, self.timer_number);
        let number = self.timer_number;
        self.put(Out::Timer { clock, number });
    }

    fn decide(&mut self, certificate: &ct::CommitCertificate<Ctx>) {
        let quorum = commit_quorum(certificate);
        let id = quorum.block;
        let Some(block) = self.bodies.get(&id).cloned() else {
            return self.fault("решён блок без тела");
        };
        if !is_right(&block, self.height, &self.parent) {
            return self.fault("решён неверный блок");
        }
        let Ok(decided) = Valid::new(Decided {
            block,
            certificate: quorum,
        }) else {
            return self.fault("сертификат не из голосов");
        };
        self.add(VoteData::Decided(Box::new(decided.clone())), Kind::Decided);
        self.commit();
        if self.halt.is_none() {
            let at = self.tap.points();
            let mut outside = self.outside.borrow_mut();
            outside.history.insert(self.height, decided);
            outside.added.insert(self.height, at);
            drop(outside);
            self.parent = id;
        }
    }

    fn check_votes(&self, votes: Vec<ct::SignedVote<Ctx>>, needed: usize) -> bool {
        let votes: Vec<Vote> = votes.iter().map(vote).collect();
        let authors: BTreeSet<_> = votes.iter().map(|vote| vote.index).collect();
        authors.len() >= needed && votes.iter().all(is_signed_vote)
    }

    fn handle(&mut self, effect: Effect<Ctx>) -> Result<Resume<Ctx>, String> {
        let bad = || Err(ct::CertificateError::VerificationError(None));
        Ok(match effect {
            Effect::CancelAllTimeouts(r) => {
                self.timers.clear();
                r.resume_with(())
            }
            Effect::CancelTimeout(timeout, r) => {
                if let Some(clock) = clock(timeout) {
                    self.timers.remove(&clock);
                }
                r.resume_with(())
            }
            Effect::ScheduleTimeout(timeout, r) => {
                self.start_timer(timeout);
                r.resume_with(())
            }
            Effect::StartRound(.., r) => r.resume_with(()),
            Effect::PublishConsensusMsg(message, r) => {
                match message {
                    SignedConsensusMsg::Vote(signed) => self.send(Msg::Vote(vote(&signed))),
                    SignedConsensusMsg::Proposal(signed) => {
                        self.send(Msg::Proposal(proposal(&signed)));
                        if let Some(body) = self.bodies.get(&signed.message.value.0).cloned() {
                            self.send(Msg::Body(body));
                        }
                    }
                }
                r.resume_with(())
            }
            Effect::PublishLivenessMsg(message, r) => {
                match message {
                    LivenessMsg::Vote(signed) => self.send(Msg::Vote(vote(&signed))),
                    LivenessMsg::PolkaCertificate(polka) => {
                        self.send(Msg::Polka(polka_quorum(&polka)));
                    }
                    LivenessMsg::SkipRoundCertificate(certificate) => {
                        // Его записывают до первого своего сообщения нового раунда.
                        let certificate = round_certificate(&certificate);
                        let data = VoteData::RoundCertificate(Box::new(certificate.clone()));
                        self.add(data, Kind::Data);
                        self.round_certificate = Some(certificate.clone());
                        self.send(Msg::Round(certificate));
                    }
                }
                r.resume_with(())
            }
            Effect::RepublishVote(signed, r) => {
                self.send(Msg::Vote(vote(&signed)));
                r.resume_with(())
            }
            Effect::RepublishRoundCertificate(certificate, r) => {
                self.send(Msg::Round(round_certificate(&certificate)));
                r.resume_with(())
            }
            Effect::GetValue(height, round, _, r) => {
                if self.replaying {
                    self.deferred = Some((height.0, number(round)));
                } else {
                    self.todo.push_back(Todo::Propose(height.0, number(round)));
                }
                r.resume_with(())
            }
            Effect::RestreamProposal(_, _, _, _, id, r) => {
                if let Some(body) = self.bodies.get(&id.0).cloned() {
                    self.send(Msg::Body(body));
                }
                r.resume_with(())
            }
            Effect::CertVerifiedSyncValue(value, proposer, r) => {
                let id = value.certificate.value_id;
                let is_valid = (self.bodies.get(&id.0))
                    .is_some_and(|body| is_right(body, self.height, &self.parent));
                if is_valid {
                    self.save_body(&id.0);
                    self.todo.push_back(Todo::Input(Input::ProposedValue(
                        bft::ProposedValue {
                            height: value.certificate.height,
                            round: value.certificate.round,
                            valid_round: Round::Nil,
                            proposer,
                            value: id,
                            validity: ct::Validity::Valid,
                        },
                        ct::ValueOrigin::Sync,
                    )));
                } else {
                    self.fault("решённый блок неверен");
                }
                r.resume_with(())
            }
            Effect::CertRejectedSyncValue(_, _, error, r) => {
                self.fault(format!("сертификат высоты отвергнут: {error}"));
                r.resume_with(())
            }
            Effect::Decide(certificate, _, r) => {
                self.decide(&certificate);
                r.resume_with(())
            }
            Effect::SignVote(message, r) => {
                let valid_round = match (&message.kind, &message.value) {
                    (VoteType::Prevote, NilOrVal::Val(id)) => {
                        self.valid_round_of(id.0, number(message.round))
                    }
                    _ => None,
                };
                let signature = self.sign(Message::Vote(vote_message(&message)), valid_round);
                r.resume_with(signature.map(|s| ct::SignedMessage::new(message, s)))
            }
            Effect::SignProposal(message, r) => {
                let valid_round = round_of(message.valid_round);
                let signed = Message::Proposal(proposal_message(&message));
                let signature = self.sign(signed, valid_round);
                r.resume_with(signature.map(|s| ct::SignedMessage::new(message, s)))
            }
            Effect::VerifySignature(signed, key, r) => {
                let is_valid = match &signed.message {
                    bft::ConsensusMsg::Vote(message) => {
                        message.address == key
                            && signed.signature == sign(key.0, &write(&vote_message(message)))
                    }
                    bft::ConsensusMsg::Proposal(message) => {
                        message.address == key
                            && signed.signature == sign(key.0, &write(&proposal_message(message)))
                    }
                };
                r.resume_with(is_valid)
            }
            Effect::VerifyCommitCertificate(certificate, _, _, r) => {
                let is_valid = self.check_votes(certificate.votes(&Ctx).collect(), QUORUM);
                r.resume_with(if is_valid { Ok(()) } else { bad() })
            }
            Effect::VerifyExtendedCommitCertificate(certificate, _, _, _, r) => {
                let votes = certificate.trim_vote_extensions().votes(&Ctx).collect();
                let is_valid = self.check_votes(votes, QUORUM);
                r.resume_with(if is_valid { Ok(()) } else { bad() })
            }
            Effect::VerifyPolkaCertificate(certificate, _, _, r) => {
                let is_valid = self.check_votes(certificate.votes(&Ctx).collect(), QUORUM);
                r.resume_with(if is_valid { Ok(()) } else { bad() })
            }
            Effect::VerifyRoundCertificate(certificate, _, _, r) => {
                let needed = match certificate.cert_type {
                    ct::RoundCertificateType::Skip => 2,
                    ct::RoundCertificateType::Precommit => QUORUM,
                };
                let is_valid = self.check_votes(certificate.votes(&Ctx).collect(), needed);
                r.resume_with(if is_valid { Ok(()) } else { bad() })
            }
            Effect::WalAppend(height, input, r) => {
                self.record(height.0, &input);
                r.resume_with(())
            }
            Effect::ExtendVote(.., r) => {
                self.fault("расширение голоса не заказывали");
                r.resume_with(None)
            }
            Effect::VerifyVoteExtension(.., r) => r.resume_with(Ok(())),
            Effect::Finalize(certificate, _, _, r) => {
                self.todo.push_back(Todo::Start(certificate.height.0 + 1));
                r.resume_with(())
            }
        })
    }

    /// vr повторного предложения этого раунда.
    fn valid_round_of(&self, id: Hash, round: u64) -> Option<u64> {
        let own = self.own.iter().filter_map(|(message, _)| match message {
            Message::Proposal(p) if p.block == id && p.round.get() == round => {
                p.valid_round.map(|r| r.get())
            }
            _ => None,
        });
        let wanted = (self.wanted.iter())
            .filter(|(other, at, ..)| *other == id && *at == round)
            .filter_map(|(_, _, valid_round, _)| *valid_round);
        own.chain(wanted).next()
    }

    fn record(&mut self, height: u64, input: &Input) {
        match input {
            Input::Vote(signed) if signed.message.kind == VoteType::Prevote => {
                if let NilOrVal::Val(id) = signed.message.value {
                    let key = (number(signed.message.round), id.0);
                    let votes = self.prevotes.entry(key).or_default();
                    votes.insert(signed.message.address.0, signed.signature.clone());
                }
            }
            Input::PolkaCertificate(polka) => {
                let quorum = polka_quorum(polka);
                self.polkas
                    .insert((quorum.round.get(), quorum.block), quorum);
            }
            _ => {}
        }
        if height != self.height {
            return self.fault("вход чужой высоты");
        }
        match to_record(height, input) {
            Some(data) => self.add(data, Kind::Input),
            None => self.fault("вход без записи"),
        }
    }
}

fn target(message: &Message) -> Option<Hash> {
    match message {
        Message::Proposal(message) => Some(message.block),
        Message::Vote(message) => message.target,
    }
}

fn clock(timeout: Timeout) -> Option<Clock> {
    let round = round_of(timeout.round)?;
    Some(match timeout.kind {
        TimeoutKind::Propose => Clock::Propose(round),
        TimeoutKind::Prevote => Clock::Prevote(round),
        TimeoutKind::Precommit => Clock::Precommit(round),
        TimeoutKind::Rebroadcast => Clock::Rebroadcast(round),
        TimeoutKind::FinalizeHeight(_) => return None,
    })
}

fn timeout(clock: Clock) -> Timeout {
    let round = |round: u64| Round::new(round as u32);
    match clock {
        Clock::Propose(r) => Timeout::propose(round(r)),
        Clock::Prevote(r) => Timeout::prevote(round(r)),
        Clock::Precommit(r) => Timeout::precommit(round(r)),
        Clock::Rebroadcast(r) => Timeout::rebroadcast(round(r)),
    }
}

fn core_state(me: u8, height: u64) -> bft::State<Ctx> {
    let params = bft::Params {
        address: Addr(me),
        threshold_params: ct::ThresholdParams::default(),
        value_payload: ct::ValuePayload::ProposalAndParts,
        enabled: true,
    };
    bft::State::new(Ctx, H(height), members(), params, 100, 1_000)
}

impl Node {
    /// Открыть журнал после запуска. Подписей и сообщений до [`Node::admit`] нет.
    pub fn open(
        me: u8,
        tap: Tap,
        config: Rc<Config>,
        outside: Rc<RefCell<Outside>>,
        now: u64,
    ) -> Result<Self, Halt> {
        tap.set_open(false);
        // До конца пятого шага перезапуска все точки относятся к нему.
        tap.shared.borrow_mut().replay = true;
        tap.shared.borrow_mut().bug = config.bug;
        let lost = |error: Error| match error {
            Error::Lost(why) => Halt::Stopped(why.into()),
            other => Halt::Fault(format!("журнал не открыт: {other:?}")),
        };
        let records = read_journal(&tap, config.size).map_err(lost)?;
        let log = VoteLog::open_sized(tap.clone(), tap.keys(), config.size).map_err(lost)?;
        tap.set_open(true);
        if log.state().is_stopped() {
            return Err(Halt::Stopped("остановка записана в журнале".into()));
        }
        let height = log.state().height();
        let records: Vec<_> = records.into_iter().map(|(_, data)| data).collect();
        let mut parent = [0; 32];
        for record in &records {
            if let VoteData::Decided(decided) = record {
                let at = decided.block.header.place.height.get();
                // Остановка между записью в журнал и записью в историю: историю дополняют из журнала.
                let outside = &mut *outside.borrow_mut();
                outside.history.entry(at).or_insert_with(|| {
                    outside.added.insert(at, tap.points());
                    (**decided).clone()
                });
                if at + 1 == height {
                    parent = id(&decided.block);
                }
            }
        }
        Ok(Self {
            core: core_state(me, height),
            layer: Layer {
                me,
                tap,
                config,
                outside,
                log: Some(log),
                halt: None,
                now,
                height,
                parent,
                replaying: false,
                recorded: HashSet::new(),
                out: Vec::new(),
                todo: VecDeque::new(),
                deferred: None,
                bodies: BTreeMap::new(),
                prevotes: BTreeMap::new(),
                polkas: BTreeMap::new(),
                polkas_sent: BTreeSet::new(),
                round_certificate: None,
                own: Vec::new(),
                built: BTreeMap::new(),
                wanted: BTreeSet::new(),
                answered: BTreeSet::new(),
                timers: BTreeMap::new(),
                timer_number: 0,
                locked: None,
                candidate: None,
                seen_old: HashSet::new(),
            },
            observing: true,
            records,
        })
    }

    pub fn height(&self) -> u64 {
        self.layer.height
    }

    /// Состояние одной строкой, для разбора сбоя.
    pub fn describe(&self) -> String {
        let layer = &self.layer;
        format!(
            "h {} r {:?} шаг {:?} pending {:?} свои {:?} таймеры {:?} предголоса {:?} предложения {:?}",
            layer.height,
            round_of(self.core.round()),
            self.core.driver.step(),
            self.core
                .pending_vote
                .as_ref()
                .map(|v| (v.kind, v.round, v.value)),
            layer
                .own
                .iter()
                .map(|(m, _)| (slot(m), target(m).map(Id)))
                .collect::<Vec<_>>(),
            layer.timers.keys().collect::<Vec<_>>(),
            layer
                .prevotes
                .iter()
                .map(|((r, id), v)| (r, Id(*id), v.len()))
                .collect::<Vec<_>>(),
            layer
                .wanted
                .iter()
                .map(|(id, r, vr, by)| (Id(*id), r, vr, by))
                .collect::<Vec<_>>(),
        )
    }

    pub fn halt(&self) -> Option<&Halt> {
        self.layer.halt.as_ref()
    }

    pub fn log(&mut self) -> &mut Log {
        self.layer.log.as_mut().expect("журнал открыт")
    }

    /// Что вышло наружу и сколько точек остановки было до этого.
    pub fn take_out(&mut self) -> Vec<(usize, Out)> {
        std::mem::take(&mut self.layer.out)
    }

    pub fn out_marks(&self) -> Vec<usize> {
        self.layer.out.iter().map(|(at, _)| *at).collect()
    }

    /// Допуск дан: повторить входы, сверить состояние и продолжить высоту.
    pub fn admit(&mut self, now: u64) {
        self.observing = false;
        self.layer.now = now;
        let height = self.layer.height;
        let records = std::mem::take(&mut self.records);
        let mut inputs = Vec::new();
        for data in records {
            let place = match &data {
                VoteData::Block(block) => block.header.place.height.get(),
                VoteData::Polka(polka) => polka.quorum.place.height.get(),
                VoteData::RoundCertificate(certificate) => certificate.place.height.get(),
                VoteData::Signed(signed) => slot(&signed.message).0,
                VoteData::VoteInput(vote) => vote.message.place.height.get(),
                VoteData::ProposalInput(proposal) => proposal.message.place.height.get(),
                VoteData::PolkaInput(polka) => polka.quorum.place.height.get(),
                VoteData::TimerInput(timer) => timer.height.get(),
                VoteData::AbstainedInput(abstained) => abstained.height.get(),
                VoteData::ValueInput(value) => value.height.get(),
                _ => continue,
            };
            if place != height {
                continue;
            }
            self.layer.recorded.insert(bytes(&data));
            self.restore(&data, &mut inputs);
        }
        self.replay(inputs);
        self.drain();
        if self.layer.halt.is_none() && !self.is_decided() {
            self.layer.repeat();
        }
        self.layer.tap.shared.borrow_mut().replay = false;
    }

    /// Взять запись в память слоя, а вход ядра — в список повтора.
    fn restore(&mut self, data: &VoteData, inputs: &mut Vec<Input>) {
        let layer = &mut self.layer;
        match data {
            VoteData::Block(block) => {
                layer.bodies.insert(id(block), (**block).clone());
            }
            VoteData::Polka(polka) => {
                let quorum = &polka.quorum;
                (layer.polkas).insert((quorum.round.get(), quorum.block), quorum.clone());
            }
            VoteData::RoundCertificate(certificate) => {
                layer.round_certificate = Some((**certificate).clone());
            }
            VoteData::Signed(signed) => {
                let pair = (signed.message.clone(), signed.signature.clone());
                // Новая часть повторяет последнюю подпись.
                if !layer.own.contains(&pair) {
                    layer.own.push(pair);
                }
            }
            VoteData::ProposalInput(proposal) => {
                let message = &proposal.message;
                layer.wanted.insert((
                    message.block,
                    message.round.get(),
                    message.valid_round.map(|r| r.get()),
                    proposal.index.get() as u8,
                ));
            }
            VoteData::ValueInput(value) => {
                layer.answered.insert((value.block, value.round.get()));
                if value.validity == Validity::Valid && !layer.bodies.contains_key(&value.block) {
                    layer.fault("ответ «верен» есть, а тела в журнале нет");
                }
                if value.proposer.get() == u64::from(layer.me) {
                    layer.built.insert(value.round.get(), value.block);
                }
            }
            _ => {}
        }
        let bug = layer.config.bug;
        let is_skipped = match data {
            VoteData::AbstainedInput(_) => bug == Bug::NoAbstained,
            VoteData::TimerInput(_) => bug == Bug::NoTimers,
            _ => false,
        };
        if is_skipped {
            return;
        }
        // Свой блок ядро в работе принимает как `Propose`, а записывает как значение. При повторе значение
        // проходит предел раунда и может пропасть: дефект #1625. Поэтому подаём его так же, как в работе.
        if let VoteData::ValueInput(value) = data
            && value.proposer.get() == u64::from(layer.me)
            && !bug.replays_like_engine()
        {
            if bug == Bug::NewBlock {
                layer.built.clear();
                return;
            }
            return inputs.push(Input::Propose(LocallyProposedValue::new(
                H(value.height.get()),
                Round::new(value.round.get() as u32),
                Id(value.block),
            )));
        }
        inputs.extend(to_input(data));
    }

    fn replay(&mut self, inputs: Vec<Input>) {
        self.layer.replaying = true;
        self.core.index_wal_entries(&inputs);
        self.start(self.layer.height);
        for input in inputs {
            self.feed(input);
        }
        self.core.reset_entries_index();
        self.compare();
        self.layer.replaying = false;
        if let Some(certificate) = self.layer.round_certificate.clone() {
            self.feed(Input::RoundCertificate(core_round_certificate(
                &certificate,
            )));
        }
        if let Some((height, round)) = self.layer.deferred.take() {
            self.layer.todo.push_back(Todo::Propose(height, round));
        }
    }

    /// Состояние ядра не раньше последней записи о подписи: таблица ADR 0002.
    fn compare(&mut self) {
        if self.layer.halt.is_some() || self.layer.config.bug.forgets() {
            return;
        }
        let Some(log) = &self.layer.log else { return };
        let state = log.state();
        let Some(last) = state
            .last()
            .filter(|last| slot(&last.message).0 == self.layer.height)
        else {
            return;
        };
        let (locked, candidate) = self.points();
        let is_kept = |now: &Option<Point>, then: &Option<Point>| match (now, then) {
            (_, None) => true,
            (None, Some(_)) => false,
            (Some(now), Some(then)) => now.round > then.round || now == then,
        };
        let round = round_of(self.core.round());
        let is_right = round.is_some_and(|round| round >= slot(&last.message).1)
            && is_kept(&locked, &last.locked)
            && is_kept(&candidate, &last.candidate);
        if !is_right {
            let text = format!(
                "повтор не сошёлся: раунд {round:?}, блокировка {locked:?}, возможное {candidate:?}, запись {:?}",
                slot(&last.message)
            );
            self.layer.fault(text);
        }
    }

    fn points(&self) -> (Option<Point>, Option<Point>) {
        let state = self.core.driver.round_state();
        let copy = |value: Id, round: Round| bft_round_value::RoundValue { value, round };
        let locked = state.locked.as_ref().map(|v| copy(v.value, v.round));
        let valid = state.valid.as_ref().map(|v| copy(v.value, v.round));
        (point(locked.as_ref()), point(valid.as_ref()))
    }

    fn is_decided(&self) -> bool {
        self.core.driver.step_is_commit()
    }

    fn start(&mut self, height: u64) {
        let layer = &mut self.layer;
        if layer.height != height {
            layer.height = height;
            layer.recorded.clear();
            layer.prevotes.clear();
            layer.polkas.clear();
            layer.polkas_sent.clear();
            layer.round_certificate = None;
            layer.own.clear();
            layer.built.clear();
            layer.wanted.clear();
            layer.answered.clear();
        }
        self.feed(Input::StartHeight(
            H(height),
            members(),
            None,
            ct::VoteExtensionPolicy::Disabled,
        ));
    }

    fn feed(&mut self, input: Input) {
        if self.layer.halt.is_some() {
            return;
        }
        (self.layer.locked, self.layer.candidate) = self.points();
        let layer = &mut self.layer;
        let result: Result<(), bft::Error<Ctx>> = process!(
            input: input,
            state: &mut self.core,
            metrics: &(),
            with: effect => layer.handle(effect)
        );
        if let Err(error) = result {
            self.layer.fault(format!("ядро: {error}"));
        }
    }

    /// Выполнить всё, что ядро отложило, и ответить на предложения, чьи тела уже есть.
    fn drain(&mut self) {
        while self.layer.halt.is_none() {
            if let Some(todo) = self.layer.todo.pop_front() {
                match todo {
                    Todo::Input(input) => self.feed(input),
                    Todo::Start(height) => self.start(height),
                    Todo::Propose(height, round) => self.propose(height, round),
                }
            } else if let Some(input) = self.next_value().or_else(|| self.lost_proposal()) {
                self.feed(input);
            } else {
                break;
            }
        }
        self.layer.announce_polkas();
    }

    fn propose(&mut self, height: u64, round: u64) {
        let is_now = height == self.layer.height && round_of(self.core.round()) == Some(round);
        // Сохранённый блок ядро уже получило при повторе.
        if !is_now || self.is_decided() {
            return;
        }
        let engine = self.layer.config.bug.replays_like_engine();
        let block = match self.layer.built.get(&round) {
            Some(_) if !engine => return,
            Some(id) => *id,
            None => {
                let time = 1_000_000 + self.layer.now * 10 + u64::from(self.layer.me);
                let block = block(height, self.layer.parent, time);
                let hash = id(&block);
                self.layer.bodies.insert(hash, block);
                hash
            }
        };
        self.layer.built.insert(round, block);
        self.layer.answered.insert((block, round));
        self.layer.save_body(&block);
        self.feed(Input::Propose(LocallyProposedValue::new(
            H(height),
            Round::new(round as u32),
            Id(block),
        )));
    }

    /// Предложение, тело которого пришло, а ответа ядру ещё не было.
    fn next_value(&mut self) -> Option<Input> {
        let height = self.layer.height;
        let (id, round, valid_round, by) = (self.layer.wanted.iter())
            .find(|(id, round, ..)| {
                self.layer.bodies.contains_key(id) && !self.layer.answered.contains(&(*id, *round))
            })
            .copied()?;
        let at = Round::new(round as u32);
        // Предел раунда ядра: лишнее значение оно всё равно отбросит, поэтому тело не записывают.
        if !self.layer.config.bug.takes_loose_bodies()
            && !self.core.value_admission().admit(H(height), at, &Id(id))
        {
            self.layer.wanted.remove(&(id, round, valid_round, by));
            return self.next_value();
        }
        self.layer.answered.insert((id, round));
        let is_valid = is_right(&self.layer.bodies[&id], height, &self.layer.parent);
        if is_valid {
            self.layer.save_body(&id);
        }
        Some(Input::ProposedValue(
            bft::ProposedValue {
                height: H(height),
                round: at,
                valid_round: valid_round.map_or(Round::Nil, |r| Round::new(r as u32)),
                proposer: Addr(by),
                value: Id(id),
                validity: ct::Validity::from_bool(is_valid),
            },
            ct::ValueOrigin::Consensus,
        ))
    }

    /// Новое предложение не подписано: ядро таймера не пустит, поэтому подаём истёкший. Строка 20 расхождений.
    fn lost_proposal(&self) -> Option<Input> {
        let round = round_of(self.core.round())?;
        let layer = &self.layer;
        let is_lost = !layer.replaying
            && self.core.driver.step_is_propose()
            && leader(layer.height, round) == layer.me
            && layer.built.contains_key(&round)
            && !layer.timers.contains_key(&Clock::Propose(round))
            // Спрашивают само ядро: подпись может стоять в журнале, а ядро при повторе без допуска получило отказ.
            && (self.core)
                .full_proposal_at_round_and_proposer(
                    &H(layer.height),
                    Round::new(round as u32),
                    &Addr(layer.me),
                )
                .is_none();
        is_lost.then(|| Input::TimeoutElapsed(Timeout::propose(Round::new(round as u32))))
    }

    pub fn on_timer(&mut self, now: u64, clock: Clock, number: u64) {
        self.layer.now = now;
        if self.layer.timers.get(&clock) == Some(&number) {
            self.layer.timers.remove(&clock);
            self.feed(Input::TimeoutElapsed(timeout(clock)));
            self.drain();
        }
    }

    /// Пауза повтора.
    pub fn on_repeat(&mut self, now: u64) {
        self.layer.now = now;
        if !self.observing && !self.is_decided() {
            self.layer.repeat();
        }
    }

    pub fn on_message(&mut self, now: u64, from: u8, msg: &Msg) {
        self.layer.now = now;
        let (height, inside) = contents(msg);
        if !inside.iter().all(is_signed) {
            return;
        }
        // Копия ключа: каждое сообщение под своим ключом сверяют с журналом, пока ядро его не видело.
        for message in &inside {
            let bug = self.layer.config.bug;
            let is_skipped = bug.forgets() || self.observing && bug == Bug::LateCheck;
            if author(message) != Some(self.layer.me) || is_skipped {
                continue;
            }
            let log = self.layer.log.as_mut().expect("журнал открыт");
            match log.check_own(message.clone()) {
                Ok(true) => {}
                Ok(false) => {
                    self.layer.halt = Some(Halt::Stopped("чужая подпись своим ключом".into()));
                    return;
                }
                Err(error) => return self.layer.fault(format!("сверка: {error:?}")),
            }
        }
        if self.observing {
            return;
        }
        if let Some(height) = height
            && height < self.layer.height
        {
            return self.answer_old(from, height, msg, &inside);
        }
        if let Some(height) = height
            && height > self.layer.height
        {
            let mine = self.layer.height;
            return self.layer.send_to(Some(from), Msg::NeedHeight(mine));
        }
        let is_mine = inside.len() == 1 && author(&inside[0]) == Some(self.layer.me);
        match msg {
            Msg::Vote(_) | Msg::Proposal(_) if is_mine => return,
            Msg::Vote(vote) => self.feed(Input::Vote(core_vote(vote))),
            Msg::Proposal(proposal) => self.on_proposal(from, proposal),
            Msg::Body(block) => self.on_body(from, block),
            Msg::Polka(quorum) => {
                if is_quorum(quorum) && quorum.kind == VoteKind::Prevote {
                    self.feed(Input::PolkaCertificate(core_polka(quorum)));
                    if !self.layer.bodies.contains_key(&quorum.block) {
                        self.layer.send_to(Some(from), Msg::NeedBody(quorum.block));
                    }
                }
            }
            Msg::Round(certificate) => {
                let certificate = core_round_certificate(certificate);
                self.feed(Input::RoundCertificate(certificate));
            }
            Msg::Decided(decided) => self.on_decided(decided),
            Msg::NeedBody(id) => {
                let old = self
                    .layer
                    .outside
                    .borrow()
                    .history
                    .values()
                    .find_map(|decided| {
                        let block = &decided.block;
                        (crate::core::id(block) == *id).then(|| block.clone())
                    });
                if let Some(body) = self.layer.bodies.get(id).cloned().or(old) {
                    self.layer.send_to(Some(from), Msg::Body(body));
                }
            }
            Msg::NeedPolka(height, round, id) if *height == self.layer.height => {
                self.layer.collect(*round, *id);
                if let Some(quorum) = self.layer.polkas.get(&(*round, *id)).cloned() {
                    self.layer.send_to(Some(from), Msg::Polka(quorum));
                }
            }
            Msg::NeedPolka(..) => {}
            Msg::NeedHeight(height) => self.send_history(from, *height),
        }
        self.drain();
    }

    fn send_history(&mut self, to: u8, height: u64) {
        let decided = self.layer.outside.borrow().history.get(&height).cloned();
        if let Some(decided) = decided {
            (self.layer).send_to(Some(to), Msg::Decided(Box::new(decided)));
        }
    }

    /// Повторное сообщение решённой высоты: автор отстал.
    fn answer_old(&mut self, from: u8, height: u64, msg: &Msg, inside: &[AlienMessage]) {
        if !matches!(msg, Msg::Vote(_) | Msg::Proposal(_)) || author(&inside[0]) != Some(from) {
            return;
        }
        let key = match msg {
            Msg::Vote(vote) => write(vote),
            Msg::Proposal(proposal) => write(proposal),
            _ => return,
        };
        if !self.layer.seen_old.insert(key) {
            self.send_history(from, height);
        }
    }

    fn on_proposal(&mut self, from: u8, proposal: &Proposal) {
        let message = &proposal.message;
        let (round, by) = (message.round.get(), proposal.index.get() as u8);
        if leader(self.layer.height, round) != by {
            return;
        }
        let height = H(self.layer.height);
        let at = Round::new(round as u32);
        // Лишнее предложение раунда ядро не хранит, и тело ему не нужно.
        if !self
            .core
            .value_admission()
            .admit(height, at, &Id(message.block))
        {
            return;
        }
        let valid_round = message.valid_round.map(|r| r.get());
        (self.layer.wanted).insert((message.block, round, valid_round, by));
        self.feed(Input::Proposal(core_proposal(proposal)));
        if !self.layer.bodies.contains_key(&message.block) {
            self.layer.send_to(Some(from), Msg::NeedBody(message.block));
        }
        self.layer.ask_polka(Some(from), valid_round, message.block);
    }

    fn on_body(&mut self, from: u8, block: &Valid<Block>) {
        let hash = id(block);
        self.layer
            .bodies
            .entry(hash)
            .or_insert_with(|| block.clone());
        // Движок верит раунду, который назвал отправитель частей. Нарушитель называет раунд, который ведёт сам узел.
        // Наш слой ждёт подписанного предложения.
        if self.layer.config.bug.takes_loose_bodies()
            && let Some(round) = round_of(self.core.round())
            && let Some(mine) = (round + 1..=round + 4)
                .find(|round| leader(self.layer.height, *round) == self.layer.me)
            && !self.layer.wanted.iter().any(|(id, ..)| *id == hash)
        {
            self.layer.wanted.insert((hash, mine, None, from));
        }
    }

    fn on_decided(&mut self, decided: &Valid<Decided>) {
        let certificate = &decided.certificate;
        if !is_quorum(certificate) || id(&decided.block) != certificate.block || self.is_decided() {
            return;
        }
        (self.layer.bodies).insert(certificate.block, decided.block.clone());
        // Голоса сертификата ядро не записывает, а как сертификат раунда — записывает.
        let commit = core_commit(certificate);
        let votes = commit.trim_vote_extensions();
        let round = ct::EnterRoundCertificate::from_commit_certificate(
            &votes,
            ct::RoundCertificateType::Precommit,
            votes.round,
        );
        self.feed(Input::RoundCertificate(round.certificate));
        self.drain();
        if self.layer.height == certificate.place.height.get() && !self.is_decided() {
            let peer = bft::PeerId::from_bytes(&[0, 1, 1]).expect("номер пира");
            self.feed(Input::SyncValueResponse(ct::ValueResponse::new(
                peer,
                Vec::new().into(),
                commit,
            )));
        }
    }

    /// Диск этого узла.
    pub fn tap(&self) -> &Tap {
        &self.layer.tap
    }
}
