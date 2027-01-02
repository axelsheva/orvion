//! Своя точка, сверка с внешней, остановка и разбор спора: docs/d3/a07-network.md#link, #conflict, #after-conflict.
//!
//! Действие, которое меняет состояние, забирает [`Trust`] и возвращает его после границы журнала.

use crate::point::{bound, content};
use crate::{External, Known, Lack, Network, Point, WINDOW, age, independent};
use format::block::{Header, Source, Time};
use format::net::{CheckpointProof, Data};
use format::proof::{PointBytes, block_id, quorum, read_point};
use format::record::{Hash, Number, Positive, Version};
use format::registry::Committee;
use format::trust::{
    Cause, Heights, Newer, OfHeight, OfPoint, Pair, PairPlace, Points, State, Target, TrustData,
};
use format::{List, Refusal, Valid};
use store::{Disk, Journal};
use types::Label;

/// Столько разобранных пар помнят. Самую старую забывают.
const PAIRS: usize = 256;

/// После ошибки журнал открывают заново.
#[derive(Debug)]
pub enum Error {
    Store(store::Error),
    /// В журнале другая сеть.
    OtherNetwork,
    /// Вызов не подходит состоянию. На диск ничего не писали.
    Refused(&'static str),
}

impl From<store::Error> for Error {
    fn from(error: store::Error) -> Self {
        Self::Store(error)
    }
}

impl From<Refusal> for Error {
    fn from(_: Refusal) -> Self {
        Self::Refused("значение вне предела формата")
    }
}

pub struct Trust<S> {
    journal: Journal<TrustData, S>,
    network: Network,
    state: State,
    own: Option<Point>,
    /// Номер и ID, которые обязано иметь следующее звено сверки. После запуска ряд ведут от своей точки.
    next: Option<(u64, Hash)>,
}

/// Можно ли продолжать от своей точки.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Basis<'a> {
    Enough { age: u64 },
    Lack(Lack),
    Stopped(&'a Cause),
}

/// Чем закрывают открытые споры вместе с внешней точкой. Без споров их не читают.
#[derive(Clone, Copy)]
pub struct Closing<'a> {
    /// Наибольшая высота комитета, подтверждение которой назвала история реестра до точки с этим номером:
    /// внешней или своей, если своя остаётся. Для самого реестра не спрашивают.
    pub recorded: &'a dyn Fn(&Label, u64) -> Option<u64>,
    /// Выбор веток: оператор источника и блок, который он считает верным.
    pub choices: &'a [(&'a str, Hash)],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAccepted {
    /// Точка или выбор не закрывают спор.
    Open,
    /// Своей точки с этим номером вызывающий не дал.
    NoOwn { number: u64 },
    /// Незаконченных сверок уже предел: ждать старых точек или начать журнал заново.
    TooMany,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Accepted {
    /// Своя голова остаётся, или сверять нечего.
    Checked,
    /// Голова — высота этой точки. Показывать «связь со своей историей не проверена».
    Unchecked,
    Stopped,
    Not(NotAccepted),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Linked {
    /// Звено негодно: спросить другого.
    Bad,
    /// Нужно следующее.
    More,
    /// Пометку снять. Нужен ли ряд дальше, говорит [`Trust::wanted`].
    Checked,
    Stopped,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Conflict {
    /// Тот же блок.
    Same,
    /// Подтверждение неверно.
    Bad,
    /// Старая подпись или разобранная ветка: отбросить, сохранить как свидетельство.
    Old,
    /// Заголовки кончились раньше своего или отвергнутого блока: спросить ещё.
    Headers,
    /// Верный блок разобранной высоты не известен: спросить недостающую свою историю.
    OwnHistory,
    /// Остановлен, сохранены оба.
    Stopped,
}

/// Где у вызывающего лежит блок.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    /// В своей проверенной истории.
    Own,
    /// В архиве ветки, которую разбор отверг. Пока верный блок не известен, это ещё не она.
    Lost,
}

/// Может ли блок войти в свою историю.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admission {
    Yes,
    /// Отвергнутая ветка.
    No,
    /// Верный блок спорной высоты не известен: сначала [`Trust::settle`].
    Unknown,
}

fn points(
    number: u64,
    ours: Hash,
    theirs: Hash,
    proofs: Vec<Valid<CheckpointProof>>,
) -> Result<Cause, Refusal> {
    let points = Points {
        number: Number::new(number)?,
        ours,
        theirs,
        proofs: List::new(proofs)?,
    };
    Ok(Cause::Points(Box::new(Valid::new(points)?)))
}

/// Назвать верным блоком спора то, что доказывает точка своей ветки: её саму и прежнюю перед ней.
/// Принятая точка сильнее всего, что знали раньше. `true` — что-то изменилось.
fn learn(state: &mut State, registry: &Label, point: &Point) -> Result<bool, Error> {
    let (known, before) = (point.known(), next(point));
    let mut pairs = state.closed.as_slice().to_vec();
    let mut is_new = false;
    for pair in &mut pairs {
        let truth = match &pair.place {
            PairPlace::Point(at) if at.number.get() == known.number => known.id,
            PairPlace::Point(at) if at.number.get() == before.0 => before.1,
            PairPlace::Height(at)
                if at.committee == *registry && at.height.get() == known.height =>
            {
                known.id
            }
            _ => continue,
        };
        is_new |= pair.truth != Some(truth);
        *pair = with_truth(pair, Some(truth))?;
    }
    state.closed = List::new(pairs)?;
    Ok(is_new)
}

/// Забыть верные блоки этих мест: их узнают заново.
fn forget(state: &mut State, is_there: impl Fn(&PairPlace) -> bool) -> Result<(), Error> {
    let pairs = state.closed.as_slice().iter();
    let pairs = pairs.map(|pair| with_truth(pair, pair.truth.filter(|_| !is_there(&pair.place))));
    state.closed = List::new(pairs.collect::<Result<_, _>>()?)?;
    Ok(())
}

/// Дошёл ли ряд до ближайшей прежней своей точки. `last` — последняя пройденная: она называет блок следующей.
fn arrive(state: &mut State, last: &Point) -> Result<Linked, Error> {
    let mut link = state.link.as_slice().to_vec();
    let Some(target) = link.pop() else {
        return Ok(Linked::Checked);
    };
    let (number, id) = next(last);
    if number > target.number.get() {
        return Ok(Linked::More);
    }
    state.link = List::new(link)?;
    if id == target.block {
        return Ok(match state.link.as_slice() {
            [] => Linked::Checked,
            _ => Linked::More,
        });
    }
    let proofs = vec![last.proof().clone()];
    state.halt = Some(points(number, target.block, id, proofs)?);
    // Чья ветка верна, ещё не решили, а верные блоки прежних споров взяты с обеих.
    forget(state, |_| true)?;
    Ok(Linked::Stopped)
}

impl<S: Disk> Trust<S> {
    /// Новый журнал. `number` — 32 случайных байта. Начинают от genesis.
    pub fn create(disk: S, number: Hash, network: Network) -> Result<Self, Error> {
        let state = State {
            version: Version,
            genesis_id: network.trusted().genesis_id,
            point: None,
            since: Time::new(network.genesis().time)?,
            link: List::new(Vec::new())?,
            halt: None,
            open: List::new(Vec::new())?,
            closed: List::new(Vec::new())?,
        };
        let trust = Self {
            journal: Journal::create(disk, number)?,
            network,
            state: state.clone(),
            own: None,
            next: None,
        };
        trust.commit(state)
    }

    pub fn open(disk: S, number: Option<Hash>, network: Network) -> Result<Self, Error> {
        let mut last = None;
        let journal = Journal::open(disk, number, |_, TrustData::State(state)| {
            last = Some(state)
        })?;
        // Остановка до первой записи: журнал начинают заново.
        let state = *last.ok_or(store::Error::Lost("в журнале основания нет записи"))?;
        if state.genesis_id != network.trusted().genesis_id {
            return Err(Error::OtherNetwork);
        }
        let own = state.point.clone().map(Point::new);
        let next = own.as_ref().map(next);
        Ok(Self {
            journal,
            network,
            state,
            own,
            next,
        })
    }

    /// Каждая запись несёт всё состояние, поэтому прежние части журнала не нужны.
    /// Предел рамки ей не мешает: docs/d2/format-trust.md#size.
    fn commit(mut self, state: State) -> Result<Self, Error> {
        let data = TrustData::State(Box::new(state.clone()));
        let before = self.journal.part();
        self.journal = self.journal.commit(vec![data], Vec::new)?;
        let part = self.journal.part();
        if part > before {
            self.journal = self.journal.drop_before(part)?;
        }
        self.state = state;
        Ok(self)
    }

    pub fn network(&self) -> &Network {
        &self.network
    }

    /// Своя точка или genesis.
    pub fn own(&self) -> Known<'_> {
        match &self.own {
            Some(point) => point.known(),
            None => self.network.genesis(),
        }
    }

    /// Своя точка, если она не genesis.
    pub fn point(&self) -> Option<&Point> {
        self.own.as_ref()
    }

    pub fn basis(&self, now: Option<u64>) -> Basis<'_> {
        if let Some(cause) = &self.state.halt {
            return Basis::Stopped(cause);
        }
        if !self.state.open.as_slice().is_empty() {
            return Basis::Lack(Lack::Dispute);
        }
        match now.ok_or(Lack::NoTime) {
            Ok(now) => age(self.state.since.get(), now)
                .map_or_else(Basis::Lack, |age| Basis::Enough { age }),
            Err(lack) => Basis::Lack(lack),
        }
    }

    /// Принять внешнюю точку. `saved` — ID своей точки по номеру.
    pub fn accept(
        self,
        external: External,
        saved: &dyn Fn(u64) -> Option<Hash>,
        closing: Closing<'_>,
    ) -> Result<(Self, Accepted), Error> {
        self.running()?;
        let External { point, since } = external;
        let mut state = self.state.clone();
        let (number, height, id) = {
            let genesis = self.network.genesis();
            let found = point.as_ref().map_or(genesis, |point| point.known());
            (found.number, found.height, found.id)
        };
        let registry = &self.network.trusted().committee;
        let mut own = Some(self.own()).filter(|own| own.number > 0);
        let had_own = own.is_some();
        let mut ended = Vec::new();
        let mut link = state.link.as_slice().to_vec();
        for pair in state.open.as_slice() {
            let Some(pair) = self.close(pair, number, height, closing)? else {
                return Ok((self, Accepted::Not(NotAccepted::Open)));
            };
            // Верна внешняя точка. Своё не ниже спора уходит в архив, с тем, что ниже, её сверяют.
            let is_lost = |number: u64, height: u64| match &pair.place {
                PairPlace::Point(at) => number >= at.number.get(),
                PairPlace::Height(at) => at.committee == *registry && height >= at.height.get(),
            };
            // Внешняя и есть своя — своё выиграло.
            let is_won = self.own().id == id;
            own = own.filter(|own| is_won || !is_lost(own.number, own.height));
            link.retain(|link| is_won || !is_lost(link.number.get(), link.height.get()));
            ended.push(pair);
        }
        let last = own.map(|own| (own.number, own.id));
        let last = last.or(link.last().map(|link| (link.number.get(), link.block)));
        if let Some((last, last_id)) = last
            && number <= last
        {
            let mine = if number == last {
                Some(last_id)
            } else {
                saved(number)
            };
            let Some(mine) = mine else {
                return Ok((self, Accepted::Not(NotAccepted::NoOwn { number })));
            };
            if mine != id {
                let theirs = point.ok_or(Error::Refused("своя точка 0 — не genesis"))?;
                state.halt = Some(points(number, mine, id, vec![theirs.proof().clone()])?);
                state.link = List::new(link)?;
                return Ok((self.commit(state)?, Accepted::Stopped));
            }
            if own.is_some() {
                let accepted = match link.as_slice() {
                    [] => Accepted::Checked,
                    _ => Accepted::Unchecked,
                };
                state.link = List::new(link)?;
                state.since = Time::new(since.max(state.since.get()))?;
                let has_ended = !ended.is_empty();
                self.end(
                    &mut state,
                    ended,
                    (self.own().number, self.own().height),
                    closing,
                    point.as_deref(),
                )?;
                let mut trust = self.commit(state)?;
                if has_ended {
                    // Спорный номер бывает выше места, где ряд стоит сейчас.
                    trust.next = trust.own.as_ref().map(next);
                }
                return Ok((trust, accepted));
            }
            // Своей точки уже нет, а прежняя с внешней сошлась.
            link.retain(|link| link.number.get() < number);
        }
        if had_own && own.is_none() {
            // Верные блоки прежних споров узнали от проигравшей точки.
            forget(&mut state, |_| true)?;
        }
        // До этих мест раньше доходил только выбор операторов. Теперь верный блок даёт принятая точка.
        let old = self.own();
        forget(&mut state, |place| match place {
            PairPlace::Point(at) => (old.number + 1..=number).contains(&at.number.get()),
            PairPlace::Height(at) => {
                at.committee == *registry && (old.height + 1..=height).contains(&at.height.get())
            }
        })?;
        if let Some(own) = own {
            link.push(Target {
                number: Number::new(own.number)?,
                height: Number::new(own.height)?,
                block: own.id,
            });
        }
        let Ok(link) = List::new(link) else {
            return Ok((self, Accepted::Not(NotAccepted::TooMany)));
        };
        state.link = link;
        state.since = Time::new(since)?;
        state.point = point.as_ref().map(|point| point.proof().clone());
        let accepted = match point.as_deref().map(|point| arrive(&mut state, point)) {
            Some(result) => match result? {
                Linked::More => Accepted::Unchecked,
                Linked::Stopped => Accepted::Stopped,
                Linked::Bad | Linked::Checked => Accepted::Checked,
            },
            None => Accepted::Checked,
        };
        // Точка, которая сама оказалась спорной, прежних споров не закрывает.
        if accepted != Accepted::Stopped {
            self.end(
                &mut state,
                ended,
                (number, height),
                closing,
                point.as_deref(),
            )?;
        }
        let mut trust = self.commit(state)?;
        trust.next = point.as_deref().map(next);
        trust.own = point.map(|point| *point);
        Ok((trust, accepted))
    }

    /// Положить закрытые споры в разобранные и узнать верные блоки. Лишние самые старые споры забывают.
    /// Выбор веток годится и прежнему спору, до места которого точка не дошла: операторы могут его исправить.
    fn end(
        &self,
        state: &mut State,
        ended: Vec<Valid<Pair>>,
        (number, height): (u64, u64),
        closing: Closing<'_>,
        point: Option<&Point>,
    ) -> Result<(), Error> {
        let mut closed = state.closed.as_slice().to_vec();
        for pair in ended {
            // Спор закрыл выбор, но своя точка бывает выше внешней и до этого места уже дошла.
            closed.push(with_truth(&pair, None)?);
        }
        // На одном месте бывает несколько споров. Верный блок у них один.
        for at in 0..closed.len() {
            let chosen = self.close(&closed[at], number, height, closing)?;
            let Some(truth) = chosen.and_then(|pair| pair.truth) else {
                continue;
            };
            let place = closed[at].place.clone();
            for pair in closed.iter_mut().filter(|pair| pair.place == place) {
                *pair = with_truth(pair, Some(truth))?;
            }
        }
        closed.drain(..closed.len().saturating_sub(PAIRS));
        state.closed = List::new(closed)?;
        state.open = List::new(Vec::new())?;
        if let Some(point) = point {
            learn(state, &self.network.trusted().committee, point)?;
        }
        Ok(())
    }

    /// Закрывает ли спор внешняя точка с этим номером и высотой. Верный блок здесь даёт только выбор.
    fn close(
        &self,
        pair: &Valid<Pair>,
        number: u64,
        height: u64,
        closing: Closing<'_>,
    ) -> Result<Option<Valid<Pair>>, Error> {
        let registry = &self.network.trusted().committee;
        let (reached, wanted) = match &pair.place {
            PairPlace::Point(at) => (Some(number), at.number.get()),
            PairPlace::Height(at) if at.committee == *registry => (Some(height), at.height.get()),
            PairPlace::Height(at) => ((closing.recorded)(&at.committee, number), at.height.get()),
        };
        let truth = if reached.is_some_and(|reached| reached >= wanted) {
            None
        } else {
            let sides = [pair.first, pair.second];
            let choices = closing.choices.iter();
            let choices: Vec<_> = choices.filter(|(_, block)| sides.contains(block)).collect();
            let Some((_, branch)) = choices.first() else {
                return Ok(None);
            };
            if !independent(choices.iter().map(|(operator, _)| *operator))
                || choices.iter().any(|(_, other)| other != branch)
            {
                return Ok(None);
            }
            Some(*branch)
        };
        Ok(Some(with_truth(pair, truth)?))
    }

    /// Номер точки, которую просят для ряда назад. Ряд ведут до прежней своей точки и до каждого
    /// разобранного номера, верная точка которого ещё не известна.
    pub fn wanted(&self) -> Option<u64> {
        let (number, _) = self.next?;
        let is_unknown = |pair: &Valid<Pair>| {
            matches!(&pair.place, PairPlace::Point(at) if at.number.get() <= number)
                && pair.truth.is_none()
        };
        let closed = self.state.closed.as_slice();
        (!self.state.link.as_slice().is_empty() || closed.iter().any(is_unknown)).then_some(number)
    }

    /// Звено сверки. Его доказывает ID из следующей точки, поэтому подписи не читают.
    pub fn link(mut self, bytes: &[u8]) -> Result<(Self, Linked), Error> {
        self.running()?;
        let (Some(_), Some((number, id))) = (self.wanted(), self.next) else {
            return Err(Error::Refused("сверка не начата"));
        };
        let Ok(PointBytes::Known(proof)) = read_point(bytes) else {
            return Ok((self, Linked::Bad));
        };
        let is_it = block_id(&proof.confirmation.source.header) == id
            && content(&proof).0 == number
            && bound(&proof, &self.network).is_ok();
        if !is_it {
            return Ok((self, Linked::Bad));
        }
        let point = Point::new(*proof);
        let mut state = self.state.clone();
        let is_new = learn(&mut state, &self.network.trusted().committee, &point)?;
        let linked = arrive(&mut state, &point)?;
        self.next = Some(next(&point));
        // Пройденные звенья не хранят: после перезапуска ряд ведут заново.
        if linked != Linked::More || is_new || state.link != self.state.link {
            self = self.commit(state)?;
        }
        Ok((self, linked))
    }

    /// Следующая точка своей проверенной истории.
    pub fn advance(self, point: Point) -> Result<Self, Error> {
        let (known, own) = (point.known(), self.own());
        self.undisputed()?;
        if known.number != own.number + 1 || point.before() != own.id || known.height <= own.height
        {
            return Err(Error::Refused("точка не продолжает свою"));
        }
        if self.admits_point(&point) != Admission::Yes {
            return Err(Error::Refused(
                "место точки спорное, верна другая или ещё не известна",
            ));
        }
        let mut state = self.state.clone();
        // Отсчёт стоявшей сети наследуют, пока время высоты его не обгонит.
        state.since = Time::new(known.time.max(state.since.get()))?;
        state.point = Some(point.proof().clone());
        let mut trust = self.commit(state)?;
        // Начатый ряд назад идёт дальше с того же места.
        trust.next = trust.next.or(Some(next(&point)));
        trust.own = Some(point);
        Ok(trust)
    }

    fn stop(self, cause: Cause) -> Result<Self, Error> {
        self.running()?;
        let mut state = self.state.clone();
        state.halt = Some(cause);
        self.commit(state)
    }

    fn running(&self) -> Result<(), Error> {
        match self.state.halt {
            Some(_) => Err(Error::Refused("узел остановлен")),
            None => Ok(()),
        }
    }

    fn undisputed(&self) -> Result<(), Error> {
        self.running()?;
        if self.state.open.as_slice().is_empty() {
            Ok(())
        } else {
            Err(Error::Refused("спор открыт: основания нет"))
        }
    }

    /// Источники назвали две верные точки с одним номером: [`crate::Judgement::Conflict`].
    pub fn stop_sources(self, first: &Point, second: &Point) -> Result<Self, Error> {
        let (one, two) = (first.known(), second.known());
        if one.number != two.number {
            return Err(Error::Refused("у точек разные номера"));
        }
        let proofs = vec![first.proof().clone(), second.proof().clone()];
        self.stop(points(one.number, one.id, two.id, proofs)?)
    }

    /// Версии не знает узел: её требует точка двух источников, тогда даны её байты, или своя история.
    pub fn stop_version(self, point: Option<&[u8]>) -> Result<Self, Error> {
        let point = point.map(|bytes| Data::new(bytes.to_vec())).transpose()?;
        self.stop(Cause::Version(Newer { point }))
    }

    /// Оператор устранил причину. После спора своей точки мало, после смены версии она годится.
    /// Свидетельства в записи больше не лежат: до вызова их берут из [`Trust::basis`] и кладут в архив.
    pub fn resume(self) -> Result<Self, Error> {
        let mut state = self.state.clone();
        let pair = match state.halt.take() {
            None => return Err(Error::Refused("узел не остановлен")),
            Some(Cause::Version(_)) => None,
            Some(Cause::Heights(pair)) => {
                let at = &pair.ours.header.place;
                let place = OfHeight {
                    committee: at.committee.clone(),
                    height: at.height,
                };
                let (first, second) = (block_id(&pair.ours.header), block_id(&pair.theirs.header));
                Some((PairPlace::Height(place), first, second))
            }
            Some(Cause::Points(pair)) => {
                let number = pair.number;
                Some((PairPlace::Point(OfPoint { number }), pair.ours, pair.theirs))
            }
        };
        if let Some((place, first, second)) = pair {
            let mut open = state.open.as_slice().to_vec();
            let pair = Valid::new(Pair {
                place,
                first,
                second,
                truth: None,
            })?;
            if !open.contains(&pair) {
                open.push(pair);
            }
            state.open = List::new(open).map_err(|_| {
                Error::Refused("открытых споров слишком много: журнал начинают заново")
            })?;
        }
        self.commit(state)
    }

    /// Чужое подтверждение высоты, которую узел уже проверил.
    ///
    /// `members` — состав, который назначила на неё своя история. `headers` — заголовки чужой ветки вниз
    /// от прежнего блока, `kept` — где у вызывающего лежит блок этой высоты с этим ID.
    pub fn conflict(
        self,
        members: &Committee,
        ours: &Valid<Source>,
        theirs: &Valid<Source>,
        headers: &[Header],
        kept: &dyn Fn(u64, &Hash) -> Option<Kept>,
        now: u64,
    ) -> Result<(Self, Conflict), Error> {
        self.undisputed()?;
        let (id, place) = (block_id(&theirs.header), &theirs.header.place);
        if id == block_id(&ours.header) {
            return Ok((self, Conflict::Same));
        }
        let certified = |source: &Source| {
            source.certificate.block == block_id(&source.header)
                && source.certificate.place == source.header.place
                && quorum(members, &source.certificate)
        };
        if !certified(ours) {
            return Err(Error::Refused("своё подтверждение неверно"));
        }
        // Другая эпоха — другой состав: своя история его на эту высоту не назначала.
        if *place != ours.header.place {
            return Ok((self, Conflict::Old));
        }
        if !certified(theirs) {
            return Ok((self, Conflict::Bad));
        }
        // Время чужого блока написали те, кого проверяют.
        if now.saturating_sub(ours.header.time.get()) > WINDOW {
            return Ok((self, Conflict::Old));
        }
        let own = block_id(&ours.header);
        // ID закрывает и место, поэтому его отдельно не сверяют.
        let closed = self.state.closed.as_slice();
        if closed
            .iter()
            .any(|pair| is_of(pair, &own) && is_of(pair, &id))
        {
            return Ok((self, Conflict::Old));
        }
        let answer = self.branch(&theirs.header, id, headers, kept);
        if answer != Conflict::Stopped {
            return Ok((self, answer));
        }
        let pair = Heights {
            ours: ours.clone(),
            theirs: theirs.clone(),
        };
        let trust = self.stop(Cause::Heights(Box::new(Valid::new(pair)?)))?;
        Ok((trust, Conflict::Stopped))
    }

    /// Идёт ли блок от разобранной ветки: docs/d3/a07-network.md#old-branch.
    fn branch(
        &self,
        header: &Header,
        id: Hash,
        headers: &[Header],
        kept: &dyn Fn(u64, &Hash) -> Option<Kept>,
    ) -> Conflict {
        let committee = &header.place.committee;
        let is_registry = *committee == self.network.trusted().committee;
        let pairs = || self.pairs(self.state.closed.as_slice(), committee);
        // Высоты разобранных точек не хранят, поэтому ветку реестра с ними проходят до своего блока.
        let goes_on = |height| {
            pairs().any(|pair| match &pair.place {
                PairPlace::Height(at) => at.height.get() <= height,
                PairPlace::Point(_) => true,
            })
        };
        let own = self.own();
        let top = header.place.height.get();
        let (mut height, mut id, mut before) = (top, id, header.parent);
        let mut rest = headers.iter();
        loop {
            for pair in pairs().filter(|pair| is_of(pair, &id)) {
                match pair.truth {
                    Some(truth) if truth == id => {}
                    Some(_) => return Conflict::Old,
                    None => return Conflict::OwnHistory,
                }
            }
            let place = kept(height, &id);
            if place == Some(Kept::Lost) {
                return Conflict::Old;
            }
            let is_point = is_registry && own.id == id;
            if height == 0 || is_point || place == Some(Kept::Own) || !goes_on(height) {
                return Conflict::Stopped;
            }
            if height < top {
                match rest.next() {
                    Some(header)
                        if block_id(header) == id && header.place.height.get() == height =>
                    {
                        before = header.parent;
                    }
                    _ => return Conflict::Headers,
                }
            }
            (height, id) = (height - 1, before);
        }
    }

    /// Споры о блоках комитета. Споры о точках — споры реестра.
    fn pairs<'a>(
        &'a self,
        pairs: &'a [Valid<Pair>],
        committee: &'a Label,
    ) -> impl Iterator<Item = &'a Valid<Pair>> {
        let is_registry = *committee == self.network.trusted().committee;
        pairs.iter().filter(move |pair| match &pair.place {
            PairPlace::Height(at) => at.committee == *committee,
            PairPlace::Point(_) => is_registry,
        })
    }

    /// Знает ли оператор о споре двух точек с одним номером. Для [`crate::Poll::judge`].
    /// Открытый спор тоже разобран: он ждёт внешнюю точку, а не второй остановки.
    pub fn is_settled(&self, number: u64, first: &Hash, second: &Hash) -> bool {
        let pairs = self.state.open.as_slice().iter();
        pairs.chain(self.state.closed.as_slice()).any(|pair| {
            matches!(&pair.place, PairPlace::Point(at) if at.number.get() == number)
                && is_of(pair, first)
                && is_of(pair, second)
        })
    }

    /// [`Trust::admits`] для блока реестра с точкой: её номер тоже бывает спорным, а верной — третья точка.
    pub fn admits_point(&self, point: &Point) -> Admission {
        let known = point.known();
        let pairs = self.state.open.as_slice().iter();
        let pairs = pairs.chain(self.state.closed.as_slice());
        let mut truths = pairs.filter_map(|pair| match &pair.place {
            PairPlace::Point(at) if at.number.get() == known.number => Some(pair.truth),
            _ => None,
        });
        if truths.clone().flatten().any(|truth| truth != known.id) {
            return Admission::No;
        }
        if truths.any(|truth| truth.is_none()) {
            return Admission::Unknown;
        }
        self.admits(&self.network.trusted().committee, known.height, &known.id)
    }

    /// Можно ли взять блок в свою историю. Сертификат и продолжение проверяет вызывающий.
    /// Блок с точкой спрашивают у [`Trust::admits_point`].
    pub fn admits(&self, committee: &Label, height: u64, id: &Hash) -> Admission {
        let mut answer = Admission::Yes;
        let open = self.pairs(self.state.open.as_slice(), committee);
        for pair in open.chain(self.pairs(self.state.closed.as_slice(), committee)) {
            // Спор высоты закрывает и всё, что выше неё, спор точек — только сами точки.
            let (is_here, is_above) = match &pair.place {
                PairPlace::Height(at) => (at.height.get() == height, at.height.get() <= height),
                PairPlace::Point(_) => (is_of(pair, id), is_of(pair, id)),
            };
            match pair.truth {
                Some(truth) if is_here && truth != *id => return Admission::No,
                None if is_above => answer = Admission::Unknown,
                _ => {}
            }
        }
        answer
    }

    /// Найти верный блок разобранной высоты по ссылкам назад. `anchor` — блок, которому узел верит:
    /// в реестре это своя точка, в другом комитете — блок, который назвал реестр. `headers` идут от него вниз
    /// до спорной высоты. `false` — ряд не сошёлся, спросить другого. Ряд от принятого блока сильнее прежнего
    /// выбора. Верную точку спора точек даёт не он, а [`Trust::link`].
    pub fn settle(
        self,
        committee: &Label,
        height: Positive,
        anchor: Option<Hash>,
        headers: &[Header],
    ) -> Result<(Self, bool), Error> {
        self.undisputed()?;
        let is_registry = *committee == self.network.trusted().committee;
        let mut wanted = match anchor {
            Some(anchor) if !is_registry => anchor,
            None if is_registry => self.own().id,
            _ => return Err(Error::Refused("опору реестра даёт своя точка")),
        };
        let mut found = None;
        for header in headers {
            let place = &header.place;
            if block_id(header) != wanted || place.committee != *committee || found.is_some() {
                return Ok((self, false));
            }
            if place.height == height {
                found = Some(wanted);
            }
            wanted = header.parent;
        }
        let Some(found) = found else {
            return Ok((self, false));
        };
        let mut state = self.state.clone();
        let mut pairs = state.closed.as_slice().to_vec();
        for pair in &mut pairs {
            let is_it = matches!(&pair.place, PairPlace::Height(at)
                if at.committee == *committee && at.height == height);
            if is_it {
                *pair = with_truth(pair, Some(found))?;
            }
        }
        state.closed = List::new(pairs)?;
        Ok((self.commit(state)?, true))
    }
}

fn with_truth(pair: &Pair, truth: Option<Hash>) -> Result<Valid<Pair>, Refusal> {
    Valid::new(Pair {
        truth,
        ..pair.clone()
    })
}

/// Один ли это из двух блоков спора.
fn is_of(pair: &Pair, id: &Hash) -> bool {
    [pair.first, pair.second].contains(id)
}

/// Что обязано стоять перед точкой.
fn next(point: &Point) -> (u64, Hash) {
    (point.known().number - 1, point.before())
}
