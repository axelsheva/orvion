//! Независимые источники точки: вопросы, ответы и достаточность. docs/d3/a07-network.md#checkpoint.

use crate::clock::is_awake;
use crate::{Answer, Lack, Network, Point, age, independent};
use format::net::{AskSource, SignedAnswer, SourceAnswer, SourceQuestion};
use format::proof::{Purpose, signed};
use format::record::{Hash, PublicKey};
use format::write;
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;
use time::Reading;

/// Срок ответа N1.
pub const REPLY: Duration = Duration::from_secs(30);

/// Источник, который ввёл оператор узла. Два ключа одного оператора — один источник.
#[derive(Clone, Debug)]
pub struct Source {
    pub operator: String,
    pub key: PublicKey,
}

/// Почему ответ отброшен.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unheard {
    /// Такого числа не спрашивали у этого источника, или на него уже ответили.
    Nonce,
    /// Срок прошёл или устройство спало.
    Late,
    Question,
    Network,
    Signature,
    /// Ответ не подходит вопросу.
    Unfit,
}

/// Один опрос. Ответы прежних опросов в него не входят.
#[derive(Debug)]
pub struct Poll {
    sources: Vec<Source>,
    asked: BTreeMap<Hash, (usize, SourceQuestion, Reading)>,
    /// Кто какую точку назвал.
    named: BTreeSet<(usize, u64, Hash)>,
    latest: BTreeMap<usize, u64>,
    /// Кто про какой номер ответил «нет такой точки».
    absent: BTreeSet<(usize, u64)>,
    /// Кто заявил, что сеть стоит: точка и время заявления.
    halted: BTreeMap<usize, (u64, Hash, u64)>,
    times: BTreeMap<usize, time::Answer>,
}

/// Внешняя точка, которой достаточно. `point` пуст у genesis.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct External {
    pub(crate) point: Option<Box<Point>>,
    pub(crate) since: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Judgement {
    Enough(External),
    Lack(Lack),
    /// Две верные точки с одним номером: узел останавливается.
    Conflict(Box<Point>, Box<Point>),
    /// Эту точку назвали два оператора, её версии узел не знает.
    Newer {
        number: u64,
        id: Hash,
    },
}

/// Подходит ли ответ вопросу: docs/d2/format-net.md#source-fit.
pub fn fits(question: &SourceQuestion, answer: &SourceAnswer) -> bool {
    match (question, answer) {
        // На вопрос «сеть стоит» точкой отвечают, когда оператор этого не заявлял.
        (SourceQuestion::Latest(_) | SourceQuestion::Halted(_), SourceAnswer::Checkpoint(_))
        | (SourceQuestion::Time(_), SourceAnswer::Time(_))
        | (SourceQuestion::Halted(_), SourceAnswer::Halted(_)) => true,
        (SourceQuestion::Checkpoint(asked), SourceAnswer::Checkpoint(named)) => {
            asked.number == named.number
        }
        (SourceQuestion::Checkpoint(asked), SourceAnswer::Missing(missing)) => {
            missing.last < asked.number
        }
        _ => false,
    }
}

impl Poll {
    pub fn new(sources: Vec<Source>) -> Self {
        Self {
            sources,
            asked: BTreeMap::new(),
            named: BTreeSet::new(),
            latest: BTreeMap::new(),
            absent: BTreeSet::new(),
            halted: BTreeMap::new(),
            times: BTreeMap::new(),
        }
    }

    /// Вопрос источнику с номером `who`. `nonce` — 32 новых случайных байта, `now` — счётчик.
    /// `None` — такого источника нет или число уже занято.
    pub fn ask(
        &mut self,
        who: usize,
        question: SourceQuestion,
        nonce: Hash,
        now: Reading,
    ) -> Option<AskSource> {
        if who >= self.sources.len() || self.asked.contains_key(&nonce) {
            return None;
        }
        self.asked.insert(nonce, (who, question.clone(), now));
        Some(AskSource { nonce, question })
    }

    /// Ответ источника `who`. Число тратит только верный ответ: чужой не мешает дождаться своего.
    pub fn hear(
        &mut self,
        who: usize,
        reply: &SignedAnswer,
        network: &Network,
        now: Reading,
    ) -> Result<(), Unheard> {
        let message = &reply.message;
        let (asked_who, question, sent) = self.asked.get(&message.nonce).ok_or(Unheard::Nonce)?;
        let sent = *sent;
        if *asked_who != who {
            return Err(Unheard::Nonce);
        }
        if now.count.saturating_sub(sent.count) >= REPLY || !is_awake(sent, now) {
            return Err(Unheard::Late);
        }
        if message.question != *question {
            return Err(Unheard::Question);
        }
        if message.genesis_id != network.trusted().genesis_id {
            return Err(Unheard::Network);
        }
        let key = &self.sources[who].key;
        if !signed(Purpose::Source, key, &write(message), &reply.signature) {
            return Err(Unheard::Signature);
        }
        if !fits(question, &message.answer) {
            return Err(Unheard::Unfit);
        }
        let asked_number = match question {
            SourceQuestion::Checkpoint(asked) => Some(asked.number.get()),
            _ => None,
        };
        self.asked.remove(&message.nonce);
        let point = match &message.answer {
            SourceAnswer::Checkpoint(named) => (named.number.get(), named.block),
            SourceAnswer::Halted(halted) => {
                let named = (halted.number.get(), halted.block);
                self.halted
                    .insert(who, (named.0, named.1, halted.time.get()));
                named
            }
            SourceAnswer::Time(answer) => {
                // Миг вопроса раньше ответа, поэтому время выходит не меньше настоящего.
                let zero = Duration::from_millis(answer.time.get()).saturating_sub(sent.count);
                let error = Duration::ZERO;
                self.times.insert(who, time::Answer { zero, error });
                return Ok(());
            }
            SourceAnswer::Missing(_) => {
                self.absent.extend(asked_number.map(|number| (who, number)));
                return Ok(());
            }
        };
        self.named.insert((who, point.0, point.1));
        if asked_number.is_none() {
            self.latest.insert(who, point.0);
        }
        Ok(())
    }

    /// Время от источников, для [`crate::Clock::check`].
    pub fn times(&self) -> Vec<(&str, time::Answer)> {
        let operator = |who: &usize| self.sources[*who].operator.as_str();
        let times = self.times.iter();
        times
            .map(|(who, answer)| (operator(who), *answer))
            .collect()
    }

    /// Про какие точки ещё спросить: каждую названную последней — у каждого, кто дошёл до неё.
    pub fn missing(&self) -> Vec<(usize, u64)> {
        let numbers: BTreeSet<u64> = self.latest.values().copied().collect();
        let mut wanted = Vec::new();
        for (who, last) in &self.latest {
            for number in numbers.range(..=*last) {
                if !self.absent.contains(&(*who, *number))
                    && !self.named.iter().any(|(by, n, _)| by == who && n == number)
                {
                    wanted.push((*who, *number));
                }
            }
        }
        wanted
    }

    /// Какие точки названы. Их байты берут у любого пира и проверяют [`crate::check`].
    pub fn named(&self) -> BTreeSet<(u64, Hash)> {
        self.named
            .iter()
            .map(|(_, number, id)| (*number, *id))
            .collect()
    }

    /// Строки таблицы достаточности о внешней точке. `bodies` — ответы проверки по ID точки,
    /// `settled` — разобрана ли пара, `now` — подтверждённое время.
    pub fn judge(
        &self,
        bodies: &BTreeMap<Hash, Answer>,
        settled: &dyn Fn(u64, &Hash, &Hash) -> bool,
        network: &Network,
        now: Option<u64>,
    ) -> Judgement {
        let named = self.named();
        let valid = |number: u64, id: &Hash| match bodies.get(id) {
            Some(Answer::Valid(point)) if point.known().id == *id => {
                (point.known().number == number).then_some(point)
            }
            _ => None,
        };
        let operators = |number: u64, id: &Hash| {
            let by = self
                .named
                .iter()
                .filter(|(_, n, i)| *n == number && i == id);
            by.map(|(who, ..)| self.sources[*who].operator.as_str())
                .collect::<BTreeSet<_>>()
        };
        for (number, first) in &named {
            for (_, second) in named
                .range((*number, *first)..=(*number, [0xff; 32]))
                .skip(1)
            {
                // Обе точки выдумал бы и один источник, поэтому назвать их обязаны разные операторы.
                let (by_first, by_second) = (operators(*number, first), operators(*number, second));
                if let (Some(one), Some(two)) = (valid(*number, first), valid(*number, second))
                    && independent(by_first.union(&by_second).copied())
                    && !settled(*number, first, second)
                {
                    return Judgement::Conflict(one.clone(), two.clone());
                }
            }
        }
        let common = |(number, id): &&(u64, Hash)| operators(*number, id).len() >= 2;
        let Some((number, id)) = named.iter().rfind(common) else {
            return Judgement::Lack(Lack::FewSources);
        };
        let (number, id) = (*number, *id);
        if named.iter().any(|(n, other)| *n == number && *other != id) {
            return Judgement::Lack(Lack::Other { number });
        }
        let genesis = network.genesis();
        let point = if number == 0 && id == genesis.id {
            None
        } else if let Some(point) = valid(number, &id) {
            Some(point.clone())
        } else if bodies.get(&id) == Some(&Answer::Newer { number, id }) {
            return Judgement::Newer { number, id };
        } else {
            return Judgement::Lack(Lack::NoBody { number });
        };
        let Some(now) = now else {
            return Judgement::Lack(Lack::NoTime);
        };
        let height_time = point
            .as_ref()
            .map_or(genesis.time, |point| point.known().time);
        let mut since = height_time;
        if age(since, now) == Err(Lack::Stale)
            && named.iter().all(|(n, _)| *n <= number)
            && let Some(stood) = self.stood(number, &id)
        {
            since = since.max(stood);
        }
        match age(since, now) {
            Ok(_) => Judgement::Enough(External { point, since }),
            Err(lack) => Judgement::Lack(lack),
        }
    }

    /// Второе по величине время среди операторов, которые назвали эту точку последней у стоящей сети:
    /// к этому мигу так говорят не меньше двух.
    fn stood(&self, number: u64, id: &Hash) -> Option<u64> {
        let mut by_operator = BTreeMap::new();
        for (who, (n, block, time)) in &self.halted {
            if *n == number && block == id {
                let latest = by_operator
                    .entry(&self.sources[*who].operator)
                    .or_insert(*time);
                *latest = (*latest).max(*time);
            }
        }
        let mut times: Vec<u64> = by_operator.into_values().collect();
        times.sort_unstable();
        times.iter().rev().nth(1).copied()
    }
}
