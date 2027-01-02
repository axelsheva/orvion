//! Опрос источников и ряд точек назад: docs/d3/a07-network.md#source-poll, #link.

use super::{Core, Out};
use crate::Error;
use format::net::{
    CheckpointAnswer, CheckpointFound, CheckpointNumber, CheckpointRequest, Method, SourceQuestion,
};
use format::record::{Hash, Nothing};
use format::{Num, write};
use net::Pause;
use node::{
    Accepted, Basis, Closing, Event, External, Judgement, Lack, Linked, NotAccepted, Poll, REPLY,
    Source, State as Phase, Unheard,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::time::Duration;
use time::Reading;

/// Метка вопросов этого файла: `node` считает свои с единицы.
pub(super) const OWN: u64 = 1 << 62;

/// Точку с одним номером просят у одного пира за раз.
///
/// Кого спрашивать, решают в начале: гость, который меняет сеанс за сеансом, круга не продлит.
#[derive(Default)]
struct Hunt {
    left: VecDeque<u64>,
    /// Сеанс, метка вопроса и когда его задали.
    asked: Option<(u64, u64, Duration)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Time,
    Latest,
    /// Точки, которые назвали другие.
    Older,
    Bodies,
    Halted,
}

/// Один опрос.
struct Round {
    poll: Poll,
    begun: Reading,
    step: Step,
    since: Duration,
    /// Вопросы шага, для которых нет сеанса.
    left: Vec<(usize, SourceQuestion)>,
    /// Метка вопроса без ответа, сеанс и сам вопрос.
    waits: BTreeMap<u64, (u64, usize, SourceQuestion)>,
    /// Верные точки, которые назвали источники.
    bodies: BTreeMap<Hash, node::Answer>,
    hunts: BTreeMap<u64, Hunt>,
    is_halt_asked: bool,
}

pub(super) struct Sources {
    list: Vec<Source>,
    /// Сеансы с источниками и место источника в списке.
    open: BTreeMap<u64, usize>,
    /// Сеансы пиров. Точку даёт любой из тех и других.
    peers: BTreeSet<u64>,
    round: Option<Round>,
    /// Раньше этого показания счётчика новый опрос не начинают.
    again: Duration,
    pause: Pause,
    /// Номер и поиск звена ряда назад.
    back: (u64, Hunt),
    /// Кто пришёл после начала круга: его спрашивают после остальных.
    back_new: VecDeque<u64>,
    /// Когда начать новый круг. Пусто, пока прежний не кончен.
    back_again: Option<Duration>,
    back_pause: Pause,
    mark: u64,
    /// Последняя причина неудачи: оператору её говорят один раз.
    told: String,
}

impl Round {
    fn new(list: &[Source], now: Reading) -> Self {
        let mut round = Self {
            poll: Poll::new(list.to_vec()),
            begun: now,
            step: Step::Time,
            since: now.count,
            left: Vec::new(),
            waits: BTreeMap::new(),
            bodies: BTreeMap::new(),
            hunts: BTreeMap::new(),
            is_halt_asked: false,
        };
        round.ask_all(
            Step::Time,
            list.len(),
            SourceQuestion::Time(Nothing {}),
            now,
        );
        round
    }

    fn go(&mut self, step: Step, left: Vec<(usize, SourceQuestion)>, now: Reading) {
        // Ответ, который опоздал на свой шаг, в опрос уже не войдёт.
        self.waits.clear();
        (self.step, self.left, self.since) = (step, left, now.count);
    }

    fn ask_all(&mut self, step: Step, count: usize, question: SourceQuestion, now: Reading) {
        let left = (0..count).map(|who| (who, question.clone()));
        self.go(step, left.collect(), now);
    }

    /// Названные точки с этим номером, байтов которых ещё нет.
    fn wanted(&self, number: u64) -> BTreeSet<Hash> {
        let named = self.poll.named().into_iter();
        named
            .filter(|(own, id)| *own == number && !self.bodies.contains_key(id))
            .map(|(_, id)| id)
            .collect()
    }
}

impl Sources {
    pub fn new(list: Vec<Source>) -> Self {
        Self {
            list,
            open: BTreeMap::new(),
            peers: BTreeSet::new(),
            round: None,
            again: Duration::ZERO,
            pause: Pause::default(),
            back: (0, Hunt::default()),
            back_new: VecDeque::new(),
            back_again: None,
            back_pause: Pause::default(),
            mark: OWN,
            told: String::new(),
        }
    }

    pub fn joined(&mut self, peer: u64) {
        self.peers.insert(peer);
        self.back_new.push_back(peer);
    }

    /// Все, у кого есть точки: сначала источники, их выбрал оператор.
    fn givers(&self) -> Hunt {
        Hunt {
            left: self.open.keys().chain(&self.peers).copied().collect(),
            asked: None,
        }
    }

    /// Сеанса больше нет. `true` — он был с источником, узел о нём не знает.
    pub fn left(&mut self, peer: u64) -> bool {
        self.peers.remove(&peer);
        self.back_new.retain(|new| *new != peer);
        // Вопрос зададут снова, если источник вернётся до конца шага.
        if let Some(round) = &mut self.round {
            round.waits.retain(|_, (to, who, question)| {
                if *to == peer {
                    round.left.push((*who, question.clone()));
                }
                *to != peer
            });
        }
        self.open.remove(&peer).is_some()
    }
}

impl Core {
    /// Сколько точек держит опрос.
    #[cfg(test)]
    pub fn kept(&self) -> usize {
        self.sources
            .round
            .as_ref()
            .map_or(0, |round| round.bodies.len())
    }

    /// Открыт сеанс с источником `who`. `false` — он не нужен.
    pub fn source_opened(&mut self, peer: u64, who: usize) -> Result<bool, Error> {
        if self.phase() == Phase::Stopped {
            return Ok(false);
        }
        self.sources.open.insert(peer, who);
        self.sources.back_new.push_back(peer);
        self.ask_sources()?;
        Ok(true)
    }

    /// После сна и при остановке: docs/d3/a07-network.md#source-session.
    pub(super) fn close_sources(&mut self) {
        self.drop_round();
        for peer in self.sources.open.keys().copied().collect::<Vec<_>>() {
            self.sources.left(peer);
            self.close(peer, false);
        }
    }

    fn drop_round(&mut self) {
        if self.sources.round.take().is_some() {
            let pause = self.sources.pause.next(chance(&mut self.random));
            self.sources.again = self.now.count + pause;
        }
    }

    /// Опрос не удался.
    fn fail(&mut self, why: String) {
        self.drop_round();
        if self.sources.told != why {
            self.told.push(format!("источники: {why}"));
            self.sources.told = why;
        }
    }

    fn succeed(&mut self) {
        self.sources.round = None;
        self.sources.pause = Pause::default();
        self.sources.told.clear();
    }

    /// Довести до конца всё, что уже можно: вопросы, опрос и ряд назад.
    pub(super) fn ask_sources(&mut self) -> Result<(), Error> {
        while self.advance()? {}
        self.walk_back()
    }

    /// Один шаг опроса. `true` — шаг сделан, возможен следующий.
    fn advance(&mut self) -> Result<bool, Error> {
        let (phase, now) = (self.phase(), self.now);
        let givers = self.sources.givers().left;
        let is_checking = phase == Phase::Checking;
        let is_time = |round: &Round| round.step == Step::Time;
        let is_needed = match phase {
            Phase::Checking => true,
            Phase::CatchingUp | Phase::Ready => {
                self.clock.is_due(now) && self.sources.round.as_ref().is_none_or(is_time)
            }
            _ => false,
        };
        if !is_needed || self.sources.list.is_empty() {
            self.drop_round();
            return Ok(false);
        }
        if self.sources.round.is_none() {
            if now.count < self.sources.again {
                return Ok(false);
            }
            self.sources.round = Some(Round::new(&self.sources.list, now));
        }
        self.send();
        let count = self.sources.list.len();
        let Some(round) = &mut self.sources.round else {
            return Ok(false);
        };
        let is_over = (round.left.is_empty() && round.waits.is_empty())
            || now.count.saturating_sub(round.since) >= REPLY;
        if round.step != Step::Bodies && !is_over {
            return Ok(false);
        }
        match round.step {
            Step::Time => {
                let doubt = self.clock.check(round.begun, &round.poll.times()).err();
                // Прежнее время неудача не отменяет, и точку искать можно.
                if let Some(doubt) = doubt
                    && (!is_checking || self.clock.time(now).is_none())
                {
                    self.fail(format!("время не подтверждено, {doubt:?}"));
                    return Ok(false);
                } else if !is_checking {
                    self.succeed();
                    return Ok(false);
                }
                if let Basis::Enough { .. } = self.trust().basis(self.clock.time(now)) {
                    self.succeed();
                    self.enter()?;
                    return Ok(false);
                }
                if let Some(round) = &mut self.sources.round {
                    let question = SourceQuestion::Latest(Nothing {});
                    round.ask_all(Step::Latest, count, question, now);
                }
            }
            Step::Latest | Step::Halted => {
                let missing = round.poll.missing().into_iter();
                let left = missing.filter_map(|(who, number)| {
                    let number = Num::new(number).ok()?;
                    Some((who, SourceQuestion::Checkpoint(CheckpointNumber { number })))
                });
                let left = left.collect();
                round.go(Step::Older, left, now);
            }
            Step::Older => {
                // Genesis — точка 0, её байты узел знает.
                // На один номер источники могли назвать две точки, а поиск у него один.
                let named = round.poll.named().into_iter().map(|(number, _)| number);
                let named: BTreeSet<u64> = named.collect();
                let (at, back) = &mut self.sources.back;
                round.hunts = named
                    .into_iter()
                    .filter(|number| *number > 0 && !round.wanted(*number).is_empty())
                    .map(|number| {
                        // Ряд назад уже просит этот номер: второй запрос не нужен.
                        let asked = back.asked.take_if(|_| *at == number);
                        let left = givers.clone();
                        (number, Hunt { left, asked })
                    })
                    .collect();
                round.go(Step::Bodies, Vec::new(), now);
            }
            Step::Bodies => return self.find_bodies(),
        }
        Ok(true)
    }

    /// Задать вопросы шага тем, с кем есть сеанс.
    fn send(&mut self) {
        let Some(round) = &mut self.sources.round else {
            return;
        };
        for (who, question) in std::mem::take(&mut round.left) {
            let mut sessions = self.sources.open.iter();
            let Some((peer, _)) = sessions.find(|(_, own)| **own == who) else {
                round.left.push((who, question));
                continue;
            };
            let asked = round
                .poll
                .ask(who, question.clone(), (self.random)(), self.now);
            let Some(asked) = asked else {
                round.left.push((who, question));
                continue;
            };
            self.sources.mark += 1;
            let mark = self.sources.mark;
            round.waits.insert(mark, (*peer, who, question));
            self.out.push(Out::Send {
                peer: *peer,
                method: Method::AskSource(asked),
                reply_to: None,
                mark,
            });
        }
    }

    /// Спросить точку у следующего. `true` — спрашивать больше некого.
    fn hunt(&mut self, number: u64, hunt: &mut Hunt) -> bool {
        let sources = &mut self.sources;
        let is_open = |peer: &u64| sources.peers.contains(peer) || sources.open.contains_key(peer);
        if let Some((peer, _, since)) = hunt.asked {
            // Круг начали заново, а этого уже спросили.
            hunt.left.retain(|left| *left != peer);
            if is_open(&peer) && self.now.count.saturating_sub(since) < REPLY {
                return false;
            }
        }
        hunt.asked = None;
        let Ok(asked) = Num::new(number) else {
            return true;
        };
        let Some(peer) = hunt.left.iter().position(is_open).and_then(|at| {
            hunt.left.drain(..at);
            hunt.left.pop_front()
        }) else {
            return true;
        };
        sources.mark += 1;
        hunt.asked = Some((peer, sources.mark, self.now.count));
        self.out.push(Out::Send {
            peer,
            method: Method::AskCheckpoint(CheckpointRequest { number: asked }),
            reply_to: None,
            mark: sources.mark,
        });
        false
    }

    fn find_bodies(&mut self) -> Result<bool, Error> {
        let Some(mut round) = self.sources.round.take() else {
            return Ok(false);
        };
        let mut hunts = std::mem::take(&mut round.hunts);
        hunts.retain(|number, hunt| !round.wanted(*number).is_empty() && !self.hunt(*number, hunt));
        round.hunts = hunts;
        if !round.hunts.is_empty() {
            self.sources.round = Some(round);
            return Ok(false);
        }
        let trust = self.trust();
        let settled = |number, first: &_, second: &_| trust.is_settled(number, first, second);
        let time = self.clock.time(self.now);
        let judged = round
            .poll
            .judge(&round.bodies, &settled, trust.network(), time);
        let is_halt_asked = std::mem::replace(&mut round.is_halt_asked, true);
        let (count, now) = (self.sources.list.len(), self.now);
        let question = SourceQuestion::Halted(Nothing {});
        round.ask_all(Step::Halted, count, question, now);
        self.sources.round = Some(round);
        match judged {
            Judgement::Lack(Lack::Stale) if !is_halt_asked => return Ok(true),
            Judgement::Lack(lack) => self.fail(format!("точки недостаточно, {lack:?}")),
            // Остановка по чужой версии — orvion-x09.101.
            Judgement::Newer { number, .. } => {
                self.fail(format!("версии точки {number} узел не знает"));
            }
            Judgement::Conflict(first, second) => {
                self.told
                    .push("источники назвали две верные точки с одним номером".into());
                let trust = self.trust.take().expect("журнал основания открыт");
                self.trust = Some(trust.stop_sources(&first, &second)?);
                self.event(Event::SourcesDisagree)?;
            }
            Judgement::Enough(external) => self.accept(external)?,
        }
        Ok(false)
    }

    fn accept(&mut self, external: External) -> Result<(), Error> {
        // shortcut: прежних своих точек узел не хранит, а споров не разбирает: orvion-x09.102, orvion-x09.99.
        let closing = Closing {
            recorded: &|_, _| None,
            choices: &[],
        };
        let trust = self.trust.take().expect("журнал основания открыт");
        let (trust, accepted) = trust.accept(external, &|_| None, closing)?;
        self.trust = Some(trust);
        match accepted {
            Accepted::Checked | Accepted::Unchecked => {
                self.succeed();
                self.enter()?;
            }
            Accepted::Stopped => self.diverged()?,
            Accepted::Not(NotAccepted::TooMany) => self.fail(
                "внешняя точка не взята, незаконченных сверок слишком много: \
                 ждите старых точек или начните журнал основания заново"
                    .into(),
            ),
            Accepted::Not(why) => self.fail(format!("внешняя точка не взята, {why:?}")),
        }
        if accepted == Accepted::Unchecked {
            self.told
                .push("связь со своей историей не проверена".into());
        }
        Ok(())
    }

    fn diverged(&mut self) -> Result<(), Error> {
        self.told
            .push("внешняя точка противоречит своей истории".into());
        self.event(Event::Diverged)?;
        Ok(())
    }

    /// Какое звено ряда назад нужно. В остальных состояниях расхождение ряда узел принять не может.
    fn link_wanted(&self) -> Option<u64> {
        let is_on = matches!(
            self.phase(),
            Phase::Checking | Phase::CatchingUp | Phase::Ready
        );
        self.trust().wanted().filter(|_| is_on)
    }

    /// Просить точки назад, пока сверка не закончена.
    fn walk_back(&mut self) -> Result<(), Error> {
        let Some(number) = self.link_wanted() else {
            return Ok(());
        };
        // Один запрос на номер: опрос уже просит эту точку.
        let round = self.sources.round.as_ref();
        if round.is_some_and(|round| round.hunts.contains_key(&number)) {
            return Ok(());
        }
        let (at, mut hunt) = std::mem::take(&mut self.sources.back);
        let is_again = self.sources.back_again;
        if at != number {
            self.sources.back_pause = Pause::default();
        }
        if at != number || is_again.is_some_and(|again| self.now.count >= again) {
            // Тот же номер ещё в пути — второй запрос не нужен.
            let asked = hunt.asked.filter(|_| at == number);
            hunt = Hunt {
                asked,
                ..self.sources.givers()
            };
            self.sources.back_new.clear();
            self.sources.back_again = None;
        }
        if self.hunt(number, &mut hunt) {
            if self.sources.back_again.is_none() {
                let pause = self.sources.back_pause.next(chance(&mut self.random));
                self.sources.back_again = Some(self.now.count + pause);
            }
            // Новый пир паузы не ждёт: о нём ещё не спрашивали.
            hunt.left.append(&mut self.sources.back_new);
            self.hunt(number, &mut hunt);
        }
        self.sources.back = (number, hunt);
        Ok(())
    }

    /// Ответ на вопрос этого файла.
    pub(super) fn source_answered(
        &mut self,
        peer: u64,
        mark: u64,
        answer: &Method,
    ) -> Result<(), Error> {
        let round = self.sources.round.as_mut();
        if let Some((_, who, _)) = round.and_then(|round| round.waits.remove(&mark)) {
            self.heard(peer, who, answer)?;
        } else if let Method::Checkpoint(answer) = answer {
            self.found(mark, answer)?;
        } else {
            self.found(mark, &CheckpointAnswer::Absent(Nothing {}))?;
        }
        self.ask_sources()
    }

    fn heard(&mut self, peer: u64, who: usize, answer: &Method) -> Result<(), Error> {
        let (Method::SourceAnswer(reply), Some(round)) = (answer, &mut self.sources.round) else {
            self.told
                .push(format!("источник {peer}: ответа нет, «перегрузка»"));
            return Ok(());
        };
        let trust = self.trust.as_ref().expect("журнал основания открыт");
        match round.poll.hear(who, reply, trust.network(), self.now) {
            Ok(()) => {}
            Err(Unheard::Late) => self.told.push(format!("источник {peer}: ответ опоздал")),
            Err(why) => self.violated(peer, &format!("ответ источника неверен, {why:?}"))?,
        }
        Ok(())
    }

    /// Точка на запрос по номеру. Чужая точка сеанса не закрывает.
    fn found(&mut self, mark: u64, answer: &CheckpointAnswer) -> Result<(), Error> {
        let is_it = |hunt: &Hunt| hunt.asked.is_some_and(|(_, own, _)| own == mark);
        let bytes = match answer {
            CheckpointAnswer::Found(found) => Some(write(&found.proof.confirmation)),
            CheckpointAnswer::Absent(_) => None,
        };
        if let Some(round) = &mut self.sources.round
            && let Some((number, hunt)) = round.hunts.iter_mut().find(|(_, hunt)| is_it(hunt))
        {
            hunt.asked = None;
            let number = *number;
            let wanted = round.wanted(number);
            let trust = self.trust.as_ref().expect("журнал основания открыт");
            let (network, own) = (trust.network(), trust.own());
            let checked = bytes.map(|bytes| node::check(&bytes, network, Some(&own), None));
            let id = match &checked {
                Some(node::Answer::Valid(point)) => point.known().id,
                Some(node::Answer::Newer { id, .. }) => *id,
                _ => return Ok(()),
            };
            if let Some(checked) = checked.filter(|_| wanted.contains(&id)) {
                round.bodies.insert(id, checked);
            }
            return Ok(());
        }
        let (number, hunt) = &mut self.sources.back;
        if !is_it(hunt) {
            return Ok(());
        }
        hunt.asked = None;
        let number = *number;
        let Some(bytes) = bytes.filter(|_| self.link_wanted() == Some(number)) else {
            return Ok(());
        };
        let trust = self.trust.take().expect("журнал основания открыт");
        let (trust, linked) = trust.link(&bytes)?;
        self.trust = Some(trust);
        match linked {
            Linked::Bad => self.told.push(format!("звено {number} негодно")),
            Linked::More => {}
            Linked::Checked => self.told.push("связь со своей историей проверена".into()),
            Linked::Stopped => self.diverged()?,
        }
        Ok(())
    }

    /// Своя последняя точка. Прежних узел не хранит.
    pub(super) fn checkpoint(&self, asked: &CheckpointRequest) -> CheckpointAnswer {
        let own = self.trust().point();
        match own.filter(|own| own.known().number == asked.number.get()) {
            Some(own) => CheckpointAnswer::Found(Box::new(CheckpointFound {
                proof: own.proof().clone(),
            })),
            None => CheckpointAnswer::Absent(Nothing {}),
        }
    }
}

fn chance(random: &mut dyn FnMut() -> Hash) -> u64 {
    let [chance, ..] = random();
    chance.into()
}
