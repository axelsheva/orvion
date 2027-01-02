//! Блок комитета: сборка, проверка и принятие: docs/d3/a08-consensus.md#block.
//!
//! [`State::check`] не меняет состояния. Новое состояние появляется у [`Node`] только после ответа журнала.

mod convert;
mod genesis;
mod run;

#[cfg(test)]
#[allow(dead_code)]
#[path = "../../format/src/json.rs"]
mod json;
#[cfg(test)]
mod tests;

#[cfg(test)]
use format::hash;

pub use convert::Bytes;
pub use genesis::{Wrong, read_genesis, starts};

use convert::{PROFILE, height, number, position, version};
use format::block::{BLOCK_MAX, Block, Body, Confirm, Entry, Header, Place, Quorum, Source, Time};
use format::node::{Decided, NodeData};
use format::proof::{self, Leaf};
use format::record::{Hash, Number, Version};
use format::registry::MapRows;
use format::root::{BalanceKey, BalanceName, Key, KeyProof, Roots, Row, SpentKey, Value};
use format::{List, Refusal, Valid, write};
use ledger::intake::Settings;
use ledger::state::{self, Ledger, Role, Stop};
use run::{Aborted, Halt, Run};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use store::{Disk, Journal, Place as Stored};
use types::Label;

/// Служебные пары и отдельно пары прав.
type Pairs = (Vec<(Key, Value)>, Vec<(Hash, Key, Value)>);

/// Чего не хватило проверке. Блок от этого не стал неверным.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lack {
    Memory,
    Time,
    Image,
}

/// Почему блок неверен.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// Байты не читаются: вид отказа docs/d2/format.md#refusals.
    Form(Refusal),
    /// Номер условия docs/d3/a08-consensus.md#block и что именно не так.
    Rule(u8, &'static str),
    /// P1 такого ещё не исполняет, хотя блок может быть верен.
    Later(&'static str),
}

/// Ответ проверки: docs/d3/a08-consensus.md#block.
#[derive(Clone, Debug)]
pub enum Answer {
    Valid(Box<Checked>),
    Invalid(Fault),
    Unchecked(Lack),
}

/// Проверка сертификата источника: подписи и вес.
pub type Certified<'a> = &'a dyn Fn(&Source) -> bool;

/// Что даёт вызывающий.
pub struct Caller<'a> {
    /// Без неё вход 3 отвергают.
    pub certified: Option<Certified<'a>>,
    /// Предел работы. Спрашивают перед каждой подписью, источником, входом и перед корнем.
    pub proceed: &'a mut dyn FnMut() -> Result<(), Lack>,
}

impl Caller<'_> {
    fn proceed(&mut self) -> Result<(), Lack> {
        (self.proceed)()
    }

    fn certifies(&mut self, source: &Source) -> Result<(), Halt> {
        self.proceed()?;
        match self.certified {
            Some(certified) if certified(source) => Ok(()),
            _ => Err(Halt::Fault(Fault::Rule(
                2,
                "сертификат источника не проверен",
            ))),
        }
    }
}

/// Вход, который ведущий хочет включить.
#[derive(Clone, Debug)]
pub enum Candidate {
    /// Подача или статус. Вход 3 сюда не кладут: у него есть источник.
    Client(Entry),
    Confirm(Box<format::block::Confirmation>),
}

/// Собранный блок и входы, которые в него не вошли.
#[derive(Debug)]
pub struct Built {
    pub checked: Box<Checked>,
    /// Место в списке и причина. `None` — не хватило места, вход ждёт следующего блока.
    pub left: BTreeMap<usize, Option<Fault>>,
}

/// Проверенный блок и состояние после него.
#[derive(Clone, Debug)]
pub struct Checked {
    block: Valid<Block>,
    next: State,
}

impl Checked {
    pub fn block(&self) -> &Valid<Block> {
        &self.block
    }

    pub fn id(&self) -> Hash {
        self.next.parent
    }

    /// Состояние после блока. Принятым его делает [`Node::accept`].
    pub fn state(&self) -> &State {
        &self.next
    }
}

/// Состояние комитета после принятого блока.
#[derive(Clone, Debug)]
pub struct State {
    genesis_id: Hash,
    settings: Settings<Bytes>,
    /// ID прежнего блока или начало комитета.
    parent: Hash,
    time: Time,
    journal: Hash,
    ledger: Ledger<Bytes>,
    /// Ключи реестра. У других комитетов их нет.
    registry: Vec<(Key, Value)>,
}

/// Откуда начинают: genesis или, в тесте образцов, место посреди истории.
#[derive(Clone, Debug)]
pub struct Origin {
    pub genesis_id: Hash,
    pub chain_id: Label,
    pub committee: Label,
    pub epoch: Number,
    pub map: Number,
    pub rows: MapRows,
    /// Последняя принятая высота, ID её блока или начало комитета, его время.
    pub height: Number,
    pub parent: Hash,
    pub time: Time,
    /// Хеш журнала и номер его последней записи.
    pub journal: Hash,
    pub position: Number,
    /// Право и его `free`. Остальные остатки нулевые.
    pub grants: Vec<(Hash, u64)>,
    pub registry: Vec<(Key, Value)>,
}

impl State {
    pub fn new(origin: Origin) -> Result<Self, Stop> {
        let rows: Arc<[_]> = origin.rows.as_slice().into();
        let mut grants = Vec::new();
        for (right, free) in origin.grants {
            grants.push((right, convert::amount(free)?, true));
        }
        let ledger = Ledger::committee(
            origin.committee,
            number(origin.position.get())?,
            height(origin.height.get())?,
            PROFILE,
            rows.clone(),
            grants,
        )?;
        Ok(Self {
            genesis_id: origin.genesis_id,
            settings: Settings {
                chain_id: origin.chain_id,
                intent_v: version()?,
                protection_v: version()?,
                map: number(origin.map.get())?,
                rules_v: version()?,
                epoch: number(origin.epoch.get())?,
                homes: rows,
            },
            parent: origin.parent,
            time: origin.time,
            journal: origin.journal,
            ledger,
            registry: origin.registry,
        })
    }

    pub fn committee(&self) -> &Label {
        self.ledger.owner()
    }

    /// ID последнего принятого блока, до первого — начало комитета.
    pub fn parent(&self) -> &Hash {
        &self.parent
    }

    pub fn journal(&self) -> &Hash {
        &self.journal
    }

    pub fn ledger(&self) -> &Ledger<Bytes> {
        &self.ledger
    }

    /// Права, которые ведёт комитет, и их остатки.
    pub fn accounts(&self) -> &BTreeMap<Hash, state::Account> {
        &self.parts().0.accounts
    }

    /// Последняя принятая высота, до первого блока 0.
    pub fn height(&self) -> u64 {
        self.parts().1.height.0.get()
    }

    fn parts(&self) -> (&state::Participant<Bytes>, &state::Decider<Bytes>) {
        match self.ledger.role() {
            Role::Committee(rights, decider) => (rights, decider),
            _ => unreachable!("журнал комитета создаёт только Ledger::committee"),
        }
    }

    /// Пары состояния: docs/d2/records.md#root.
    fn pairs(&self) -> Pairs {
        let (rights, _) = self.parts();
        let sum = |units: u64| Value::Sum(convert::out(units));
        let mut burned = 0;
        let mut pairs = Vec::new();
        for (right, account) in &rights.accounts {
            let balances = &account.balances;
            burned += balances.burned.units();
            if !account.exists {
                continue;
            }
            for (name, units) in [
                (BalanceName::Free, balances.free.units()),
                (BalanceName::Reserved, balances.reserved.units()),
                // Правил для заказа и залога в `ledger` ещё нет.
                (BalanceName::OrderReserved, 0),
                (BalanceName::Pledged, 0),
                (BalanceName::AccruedFee, balances.accrued_fee.units()),
            ] {
                let position = position(*right);
                let key = Key::Balance(BalanceKey { position, name });
                pairs.push((*right, key, sum(units)));
            }
        }
        for ((right, replay_key), key) in &rights.keys {
            if let state::Key::Spent(op_id) = key {
                let spent = SpentKey {
                    position: position(*right),
                    replay_key: *replay_key,
                };
                let op_id = Value::Spent(convert::op_out(op_id));
                pairs.push((*right, Key::Spent(spent), op_id));
            }
        }
        let mut service = self.registry.clone();
        service.push((Key::Burned(format::record::Nothing {}), sum(burned)));
        (service, pairs)
    }

    /// Деревья диапазонов этого комитета по порядку карты и служебное дерево.
    // shortcut: полный пересчёт. Пересчёт путей нужен, когда замер ADR 0003 превысит 100 мс.
    fn trees(&self) -> (Vec<Vec<Leaf>>, Vec<Leaf>) {
        let (service, pairs) = self.pairs();
        let mut trees = vec![Vec::new(); self.rows().count()];
        for (right, key, value) in &pairs {
            let at = convert::position_bytes(right);
            let tree = self.rows().position(|row| row.start <= at && at < row.end);
            // Чужих прав в журнале комитета нет: это проверил `ledger`.
            trees[tree.expect("право вне диапазонов комитета")].push(Leaf::new(key, value));
        }
        let service = service.iter().map(|(key, value)| Leaf::new(key, value));
        (trees, service.collect())
    }

    fn rows(&self) -> impl Iterator<Item = &format::registry::MapRow> {
        let me = self.committee();
        let rows = self.settings.homes.iter().map(|row| &**row);
        rows.filter(move |row| row.committee == *me)
    }

    fn roots(&self, trees: Vec<Vec<Leaf>>, service: Vec<Leaf>) -> Roots {
        let row = |(row, leaves): (&format::registry::MapRow, _)| {
            Valid::new(Row {
                start: row.start,
                end: row.end,
                root: proof::state_root(leaves),
            })
        };
        let rows: Result<_, _> = self.rows().zip(trees).map(row).collect();
        let rows = rows.and_then(List::new).and_then(Valid::new);
        Roots {
            rows: rows.expect("строки карты уже проверены"),
            service: proof::state_root(service),
        }
    }

    /// Корень комитета: docs/adr/0003-node-journal-root.md#root.
    pub fn root(&self) -> Hash {
        let (trees, service) = self.trees();
        proof::committee_root(&self.roots(trees, service))
    }

    /// Доказать ключ корня или его отсутствие. `None` — ключ не из диапазонов этого комитета.
    pub fn prove(&self, key: Key) -> Option<KeyProof> {
        let (trees, service) = self.trees();
        let right = match &key {
            Key::Balance(key) => Some(key.position.right),
            Key::Spent(key) => Some(key.position.right),
            _ => None,
        };
        let leaves = match right {
            Some(right) => {
                let at = convert::position_bytes(&right);
                let tree = self
                    .rows()
                    .position(|row| row.start <= at && at < row.end)?;
                trees[tree].clone()
            }
            None => service.clone(),
        };
        let (own, pairs) = self.pairs();
        let pairs = own
            .into_iter()
            .chain(pairs.into_iter().map(|(_, k, v)| (k, v)));
        let value = pairs.into_iter().find(|(k, _)| *k == key).map(|(_, v)| v);
        proof::prove(leaves, key, value, self.roots(trees, service)).ok()
    }

    /// Верен ли блок. Порядок проверок: байты, условие 1, условие 3, затем исполнение. Отвечает первая.
    pub fn check(&self, bytes: &[u8], caller: &mut Caller<'_>) -> Answer {
        match self.checked(bytes, caller) {
            Ok(checked) => Answer::Valid(Box::new(checked)),
            Err(Halt::Fault(fault)) => Answer::Invalid(fault),
            Err(Halt::Lack(lack)) => Answer::Unchecked(lack),
        }
    }

    fn checked(&self, bytes: &[u8], caller: &mut Caller<'_>) -> Result<Checked, Halt> {
        if bytes.len() > BLOCK_MAX {
            return Err(Fault::Rule(4, "блок больше предела").into());
        }
        let block: Valid<Block> = format::read(bytes).map_err(|refusal| {
            if refusal == Refusal::Version && names_other_rules(bytes) {
                Fault::Rule(4, "версия правил не активна")
            } else {
                Fault::Form(refusal)
            }
        })?;
        self.fits(&block.header)?;
        let body = &block.body;
        let halt = |why| Halt::Fault(Fault::Rule(2, why));
        let confirms: Vec<_> = body
            .entries
            .as_slice()
            .iter()
            .filter_map(|entry| match entry {
                Entry::Confirm(confirm) => Some(confirm),
                _ => None,
            })
            .collect();
        let sources = body.sources.as_slice();
        let mut named = 0;
        for confirm in &confirms {
            let place = confirm.source.get() as usize;
            if place > named {
                return Err(halt("источники не по порядку"));
            }
            named = named.max(place + 1);
        }
        if named < sources.len() {
            return Err(halt("источник без входа"));
        }
        for (place, source) in sources.iter().enumerate() {
            if sources[..place].iter().any(|s| s.header == source.header) {
                return Err(halt("источник повторён"));
            }
            caller.certifies(source)?;
        }
        for confirm in &confirms {
            let source = sources.get(confirm.source.get() as usize);
            run::proven(
                self,
                source.ok_or_else(|| halt("нет такого источника"))?,
                confirm,
            )?;
        }
        let entries = body.entries.as_slice().iter().map(|entry| {
            let source = match entry {
                Entry::Confirm(confirm) => sources.get(confirm.source.get() as usize),
                _ => None,
            };
            (entry, source.map(|source| &**source))
        });
        let mut run = Run::start(self, block.header.place.height)?;
        let aborted = run.aborted(entries.clone())?;
        for (entry, source) in entries {
            caller.proceed()?;
            run.entry(entry, source, &aborted, caller)?;
        }
        let expected = self.close(
            run,
            block.header.time,
            body.sources.clone(),
            body.entries.clone(),
            caller,
        )?;
        let (given, own) = (&block.header, &expected.block.header);
        for (holds, why) in [
            (body.records == expected.block.body.records, "другие записи"),
            (given.records == own.records, "другое число записей"),
            (given.root == own.root, "другой корень"),
            (given.journal == own.journal, "другой хеш журнала"),
            (given.body == own.body, "другой хеш тела"),
        ] {
            if !holds {
                return Err(halt(why));
            }
        }
        Ok(expected)
    }

    /// Условия 1 и 3: блок продолжает принятый.
    fn fits(&self, header: &Header) -> Result<(), Fault> {
        let place = &header.place;
        for (holds, rule, why) in [
            (place.genesis_id == self.genesis_id, 1, "другой genesis"),
            (place.chain_id == self.settings.chain_id, 1, "другая сеть"),
            (place.committee == *self.committee(), 1, "другой комитет"),
            (
                place.height.get() == self.height() + 1,
                1,
                "высота не следующая",
            ),
            (
                header.parent == self.parent,
                1,
                "ссылка не на принятый блок",
            ),
            (header.time > self.time, 3, "время не больше прежнего"),
        ] {
            if !holds {
                return Err(Fault::Rule(rule, why));
            }
        }
        // Переходов эпох ещё нет: какой эпохи ждать, состояние не знает.
        if place.epoch.get() != self.settings.epoch.get() {
            return Err(Fault::Later("другая эпоха"));
        }
        Ok(())
    }

    /// Блок и состояние после исполненных входов.
    fn close(
        &self,
        run: Run<'_>,
        time: Time,
        sources: List<Valid<Source>, 0, 65_535>,
        entries: List<Entry, 0, 65_535>,
        caller: &mut Caller<'_>,
    ) -> Result<Checked, Halt> {
        let (ledger, records) = run.finish()?;
        caller.proceed()?;
        let count = records.len();
        let leaves: Vec<_> = records.iter().map(proof::record_leaf).collect();
        let journal =
            proof::journal_hash(&self.journal, count as u32, &proof::record_root(&leaves));
        let limit = |_| Halt::Fault(Fault::Rule(4, "блок больше предела"));
        let body = Body {
            version: Version,
            sources,
            entries,
            records: List::new(records).map_err(limit)?,
        };
        let mut next = Self {
            ledger,
            time,
            journal,
            ..self.clone()
        };
        let header = Header {
            version: Version,
            place: Place {
                genesis_id: self.genesis_id,
                chain_id: self.settings.chain_id.clone(),
                committee: self.committee().clone(),
                epoch: convert::out(self.settings.epoch.get()),
                rules_v: Version,
                height: convert::out(next.height()),
            },
            parent: self.parent,
            time,
            root: next.root(),
            journal,
            records: run::count(count)?,
            body: proof::body_hash(&body),
        };
        next.parent = proof::block_id(&header);
        let block = Valid::new(Block { header, body }).map_err(limit)?;
        Ok(Checked { block, next })
    }

    /// Собрать следующий блок. Неверные входы пропускают, лишние ждут. Длину очереди ограничивает вызывающий:
    /// сертификат каждого источника проверяют и тогда, когда вход в блок не поместится.
    pub fn build(
        &self,
        time: Time,
        candidates: &[Candidate],
        caller: &mut Caller<'_>,
    ) -> Result<Built, Answer> {
        let answer = |halt| match halt {
            Halt::Fault(fault) => Answer::Invalid(fault),
            Halt::Lack(lack) => Answer::Unchecked(lack),
        };
        if time <= self.time {
            return Err(Answer::Invalid(Fault::Rule(3, "время не больше прежнего")));
        }
        let mut left = BTreeMap::new();
        let ready = self.ready(candidates, &mut left, caller).map_err(answer)?;
        loop {
            if let Some(checked) = self
                .attempt(time, &ready, &mut left, caller)
                .map_err(answer)?
            {
                let checked = Box::new(checked);
                return Ok(Built { checked, left });
            }
        }
    }

    /// Проверить у подтверждений сертификат, путь и повтор. Это делают один раз и до разбора пар
    /// «привязка, ABORT»: иначе подделка заставила бы начинать сборку заново.
    fn ready(
        &self,
        candidates: &[Candidate],
        left: &mut BTreeMap<usize, Option<Fault>>,
        caller: &mut Caller<'_>,
    ) -> Result<Ready, Halt> {
        let (mut entries, mut sources) = (Vec::new(), Vec::<Valid<Source>>::new());
        let mut seen = BTreeSet::new();
        for (place, candidate) in candidates.iter().enumerate() {
            let confirmation = match candidate {
                Candidate::Client(entry) => {
                    entries.push((place, entry.clone(), None));
                    continue;
                }
                Candidate::Confirm(confirmation) => confirmation,
            };
            let source = &confirmation.source;
            let known = sources.iter().position(|k| k.header == source.header);
            let at = known.unwrap_or(sources.len());
            let confirm = Confirm {
                source: run::count(at)?,
                path: confirmation.path.clone(),
            };
            let entry = Entry::Confirm(Box::new(confirm.clone()));
            let done = if known.is_none() {
                caller.certifies(source)
            } else {
                Ok(())
            }
            .and_then(|()| run::proven(self, source, &confirm))
            .and_then(|()| run::once(seen.insert((at, confirm.path.place))));
            match done {
                Ok(()) if known.is_none() => sources.push(source.clone()),
                Ok(()) => {}
                Err(Halt::Lack(lack)) => return Err(lack.into()),
                Err(Halt::Fault(fault)) => {
                    left.insert(place, Some(fault));
                    continue;
                }
            }
            entries.push((place, entry, Some(at)));
        }
        Ok(Ready { entries, sources })
    }

    /// Один проход. `None` — отложенный вход успел повлиять на другие, начинают заново.
    fn attempt(
        &self,
        time: Time,
        ready: &Ready,
        left: &mut BTreeMap<usize, Option<Fault>>,
        caller: &mut Caller<'_>,
    ) -> Result<Option<Checked>, Halt> {
        // Длины тела без входов и записей, заголовка и записей, которые даст один вход.
        const AROUND: usize = 1_024;
        const YIELD: usize = 4_096;
        let mut entries: Vec<Entry> = Vec::new();
        // Места взятых источников в `ready.sources`.
        let mut taken: Vec<usize> = Vec::new();
        let chosen: Vec<_> = ready
            .entries
            .iter()
            .filter(|(place, ..)| !left.contains_key(place))
            .map(|(place, entry, at)| (*place, entry, at.map(|at| (at, &ready.sources[at]))))
            .collect();
        let mut run = Run::start(self, convert::out(self.height() + 1))?;
        let aborted: Aborted = run.aborted(
            chosen
                .iter()
                .map(|(_, entry, source)| (*entry, source.map(|(_, source)| &**source))),
        )?;
        let mut used = AROUND + run::size(&run.records);
        let mut chosen = chosen.into_iter();
        while let Some((place, entry, source)) = chosen.next() {
            caller.proceed()?;
            let fresh = source.filter(|(at, _)| !taken.contains(at));
            let more = length(entry, fresh.map(|(_, source)| source));
            if used + more + YIELD > BLOCK_MAX {
                left.insert(place, None);
                // Без парного входа привязка или ABORT значили бы другое. Ждут и все следующие подтверждения:
                // по одному на проход работа росла бы как квадрат очереди.
                if source.is_some() && !aborted.is_empty() {
                    let rest = chosen.filter(|(_, _, source)| source.is_some());
                    left.extend(rest.map(|(place, ..)| (place, None)));
                    return Ok(None);
                }
                continue;
            }
            let before = run.records.len();
            match run.entry(entry, source.map(|(_, source)| &**source), &aborted, caller) {
                Ok(()) => {}
                Err(Halt::Lack(lack)) => return Err(lack.into()),
                Err(Halt::Fault(fault)) => {
                    left.insert(place, Some(fault));
                    if run.records.len() > before || run::is_paired(entry, &aborted) {
                        return Ok(None);
                    }
                    continue;
                }
            }
            used += more + run::size(&run.records[before..]);
            entries.push(match (entry, source) {
                (Entry::Confirm(confirm), Some((at, _))) => {
                    let known = taken.iter().position(|k| *k == at);
                    let source = run::count(known.unwrap_or(taken.len()))?;
                    if known.is_none() {
                        taken.push(at);
                    }
                    let path = confirm.path.clone();
                    Entry::Confirm(Box::new(Confirm { source, path }))
                }
                _ => entry.clone(),
            });
        }
        let limit = |_| Halt::Fault(Fault::Rule(4, "блок больше предела"));
        let sources = taken.iter().map(|at| ready.sources[*at].clone()).collect();
        let sources = List::new(sources).map_err(limit)?;
        let entries = List::new(entries).map_err(limit)?;
        self.close(run, time, sources, entries, caller).map(Some)
    }
}

/// Входы, из которых собирают блок: место в списке вызывающего, вход, место источника.
struct Ready {
    entries: Vec<(usize, Entry, Option<usize>)>,
    /// Каждый блок один раз, с проверенным сертификатом.
    sources: Vec<Valid<Source>>,
}

/// Сколько байт добавят телу вход и его новый источник.
fn length(entry: &Entry, source: Option<&Valid<Source>>) -> usize {
    write(entry).len() + source.map_or(0, |source| write(source).len())
}

/// Чтение отвергло версию. Это `rules_v` заголовка, если всё до неё прочиталось: docs/d2/format.md#block.
fn names_other_rules(bytes: &[u8]) -> bool {
    let label = |at: usize| Some(at + 1 + usize::from(*bytes.get(at)?));
    let place = || {
        // Версия заголовка, genesis ID, сеть, комитет, эпоха.
        let at = label(label(2 + 32)?)? + 8;
        Some((bytes.get(..2)?, bytes.get(at..at + 2)?))
    };
    place().is_some_and(|(own, rules)| own == [0, 1] && rules != [0, 1])
}

/// Комитет с журналом на диске: docs/adr/0003-node-journal-root.md#boundary.
pub struct Node<S> {
    journal: Journal<NodeData, S>,
    state: State,
    /// Высота перед первым блоком журнала и места блоков подряд.
    // shortcut: 56 байт памяти на блок. Индекс на диске нужен, когда высот станет больше десятков миллионов.
    before: u64,
    blocks: Vec<Stored>,
}

impl<S: Disk> Node<S> {
    /// Новый журнал. `number` — 32 случайных байта, `state` — начальное состояние.
    pub fn create(disk: S, number: Hash, state: State) -> Result<Self, store::Error> {
        let journal = Journal::create(disk, number)?;
        Ok(Self {
            journal,
            before: state.height(),
            state,
            blocks: Vec::new(),
        })
    }

    /// Состояние строят заново из начального и принятых блоков.
    pub fn open(disk: S, number: Option<Hash>, state: State) -> Result<Self, store::Error> {
        let before = state.height();
        let mut state = Ok(state);
        let mut blocks = Vec::new();
        let journal = Journal::open(disk, number, |place, data| {
            if let Ok(before) = &state {
                state = before.replay(data);
                blocks.push(place);
            }
        })?;
        let state = state?;
        Ok(Self {
            journal,
            state,
            before,
            blocks,
        })
    }

    /// Принятый блок этой высоты с сертификатом, с диска. `None` — в журнале его нет.
    pub fn block(&self, height: u64) -> Result<Option<Valid<Decided>>, store::Error> {
        let at = height.checked_sub(self.before + 1);
        let Some(place) = at.and_then(|at| self.blocks.get(at as usize)) else {
            return Ok(None);
        };
        match self.journal.read(place)? {
            NodeData::Block(decided) => Ok(Some(*decided)),
            _ => Err(store::Error::Lost("снимков chain не пишет")),
        }
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// Принять решённый блок. Верен ли сертификат, проверил вызывающий.
    /// Состояние меняется, только когда группа прошла границу. После ошибки журнал открывают заново.
    pub fn accept(self, checked: Checked, certificate: Quorum) -> Result<Self, store::Error> {
        let Checked { block, next } = checked;
        if block.header.parent != self.state.parent {
            return Err(store::Error::Refused("блок не продолжает принятый"));
        }
        if certificate.block != next.parent || certificate.place != block.header.place {
            return Err(store::Error::Refused("сертификат другого блока"));
        }
        let decided = Valid::new(Decided { block, certificate })?;
        let group = vec![NodeData::Block(Box::new(decided))];
        let journal = self.journal.commit(group, Vec::new)?;
        let mut blocks = self.blocks;
        blocks.extend(journal.last());
        Ok(Self {
            journal,
            state: next,
            before: self.before,
            blocks,
        })
    }
}

impl State {
    /// Принятый блок исполняют ещё раз. Подписи и сертификаты проверили до принятия, целость — дело журнала.
    fn replay(&self, data: NodeData) -> Result<Self, store::Error> {
        let NodeData::Block(decided) = data else {
            return Err(store::Error::Lost("снимков chain не пишет"));
        };
        let mut caller = Caller {
            certified: Some(&|_| true),
            proceed: &mut || Ok(()),
        };
        match self.check(&write(&decided.block), &mut caller) {
            Answer::Valid(checked) => Ok(checked.next),
            _ => Err(store::Error::Lost("принятый блок не исполняется")),
        }
    }
}
