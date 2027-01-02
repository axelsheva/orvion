//! Каждая строка таблицы docs/d3/a07-network.md#checked-answers и каталог узла. Без сокетов и потоков.

use crate::answers::{Core, Job, Limit, Out};
use crate::files;
use crate::world::*;
use crate::{Error, answers::Done};
use chain::{Caller, Lack, State};
use format::block::{Block, Entry, Signed};
use format::net::{
    Class, Envelope, Head, HeadSource, History, HistoryRequest, LastHeight, Message, Method,
    NamedCheckpoint, SignedAnswer, SourceAnswer, SourceQuestion,
};
use format::node::Decided;
use format::proof;
use format::record::{Algorithm, Hash, Nothing};
use format::registry::{Genesis, OfCommittee, ReadyEntry, ReadyRecord, genesis_id};
use format::trust::Cause;
use format::{List, Valid, write};
use node::{Accepted, Basis, Closing, Conflict, Judgement, Poll, State as Phase};
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};
use std::time::Duration;
use time::Reading;

mod sources;

const LAUNCH: u64 = 1_800_000_000_000;
const HOUR: u64 = 3_600_000;

fn reading(milliseconds: u64) -> Reading {
    Reading {
        count: Duration::from_millis(1_000_000 + milliseconds),
        slept: Duration::ZERO,
        system: Duration::ZERO,
    }
}

/// Подтверждённое время: в миг `reading(0)` прошёл час от запуска.
fn hour() -> node::Clock {
    let answer = time::Answer {
        zero: Duration::from_millis(LAUNCH + HOUR - 1_000_000),
        error: Duration::ZERO,
    };
    let mut clock = node::Clock::default();
    clock
        .check(reading(0), &[("А", answer), ("Б", answer)])
        .unwrap();
    clock
}

/// Учебная сеть: своя история и ветка, которая отошла после высоты 1.
struct World {
    genesis: Valid<Genesis>,
    registry: Line,
    money: Line,
    fork: Line,
}

impl World {
    /// Одна на все тесты: подписи случайны, и у второй сети были бы другие ID блоков.
    fn new() -> &'static Self {
        static WORLD: OnceLock<World> = OnceLock::new();
        WORLD.get_or_init(Self::build)
    }

    fn build() -> Self {
        let genesis = genesis(LAUNCH);
        let money = Line::new(&genesis, MONEY, 4);
        Self {
            registry: Line::new(&genesis, REGISTRY, 2),
            fork: money.fork(&genesis, 1, 3),
            money,
            genesis,
        }
    }

    fn files(&self, folder: &Folder) -> files::Files {
        self.try_files(folder).unwrap()
    }

    fn try_files(&self, folder: &Folder) -> Result<files::Files, Error> {
        let starts = states(&self.genesis).into_values().collect();
        let network = network(&self.genesis);
        files::open(&folder.0.join("node"), network, starts, &mut counter())
    }
}

/// Узел, у которого есть `registry` и `money` первых блоков. Два пира, оба опрошены.
struct Stand {
    world: &'static World,
    core: Core,
    _folder: Folder,
    now: u64,
    /// Вопросы без ответа: пир, метка, метод.
    asked: Vec<(u64, u64, Method)>,
    /// Закрытые сеансы и было ли нарушение.
    closed: BTreeMap<u64, bool>,
    jobs: Vec<Job>,
    replies: Vec<Method>,
    told: String,
}

fn fill(files: &mut files::Files, committee: &str, blocks: &[Valid<Decided>]) {
    for decided in blocks {
        let chain = files.chains.remove(&label(committee)).unwrap();
        let mut caller = Caller {
            certified: None,
            proceed: &mut || Ok(()),
        };
        let chain::Answer::Valid(checked) =
            chain.state().check(&write(&decided.block), &mut caller)
        else {
            panic!("свой блок неверен")
        };
        let chain = chain.accept(*checked, decided.certificate.clone()).unwrap();
        files.chains.insert(label(committee), chain);
    }
}

impl Stand {
    fn new(registry: usize, money: usize) -> Self {
        Self::with(
            registry,
            |world| world.money.blocks[..money].to_vec(),
            |trust, _| trust,
        )
    }

    fn with(
        registry: usize,
        money: impl FnOnce(&World) -> Vec<Valid<Decided>>,
        prepare: impl FnOnce(node::Trust<store::Dir>, &World) -> node::Trust<store::Dir>,
    ) -> Self {
        let (world, folder) = (World::new(), Folder::new());
        let mut files = world.files(&folder);
        fill(&mut files, REGISTRY, &world.registry.blocks[..registry]);
        fill(&mut files, MONEY, &money(world));
        files.trust = prepare(files.trust, world);
        let mut stand = Self::alone(files, folder, hour(), Vec::new());
        for peer in [1, 2] {
            assert!(stand.core.opened(peer).unwrap());
        }
        stand.pass(0);
        stand
    }

    /// Узел без пиров.
    fn alone(
        files: files::Files,
        folder: Folder,
        clock: node::Clock,
        sources: Vec<node::Source>,
    ) -> Self {
        let world = World::new();
        let (genesis, follow) = (&world.genesis, label(MONEY));
        let core = Core::new(
            files,
            genesis,
            follow,
            clock,
            reading(0),
            sources,
            counter(),
        );
        Self {
            world,
            core,
            _folder: folder,
            now: 0,
            asked: Vec::new(),
            closed: BTreeMap::new(),
            jobs: Vec::new(),
            replies: Vec::new(),
            told: String::new(),
        }
    }

    fn act(&mut self) {
        for out in std::mem::take(&mut self.core.out) {
            match out {
                Out::Send {
                    peer,
                    method,
                    reply_to: None,
                    mark,
                } => self.asked.push((peer, mark, method)),
                Out::Send { method, .. } => self.replies.push(method),
                Out::Check(job) => self.jobs.push(*job),
                // Первая причина главная: сеанс закрывают один раз.
                Out::Close { peer, is_violation } => {
                    self.closed.entry(peer).or_insert(is_violation);
                }
                Out::Exclude { .. } => panic!("исключать некого"),
            }
        }
        self.told.extend(self.core.told.drain(..));
    }

    /// Прошло столько миллисекунд.
    fn pass(&mut self, milliseconds: u64) {
        self.now += milliseconds;
        self.core.tick(reading(self.now)).unwrap();
        self.act();
    }

    fn hear(&mut self, peer: u64, mark: Option<u64>, method: Method) {
        let message = message(mark, method);
        let now = reading(self.now);
        self.core.received(peer, &message, mark, now).unwrap();
        self.act();
    }

    /// Метка вопроса этому пиру, который подошёл. Вопрос снимают.
    fn take(&mut self, peer: u64, fits: impl Fn(&Method) -> bool) -> Option<u64> {
        let is_it = |(to, _, method): &(u64, u64, Method)| *to == peer && fits(method);
        let at = self.asked.iter().position(is_it)?;
        Some(self.asked.remove(at).1)
    }

    fn answer_head(&mut self, peer: u64, committee: &str, head: Head) {
        let asked = Method::AskHead(OfCommittee {
            committee: label(committee),
        });
        let mark = self
            .take(peer, |method| *method == asked)
            .expect("вопрос о голове");
        self.hear(peer, Some(mark), Method::Head(head));
    }

    /// Просит ли узел блок денег этой высоты у этого пира.
    fn asked_block(&mut self, peer: u64, height: u64) -> Option<u64> {
        self.take(peer, |method| {
            matches!(method, Method::AskHistory(asked)
                if asked.height.get() == height && asked.committee == label(MONEY))
        })
    }

    fn give(&mut self, peer: u64, mark: u64, decided: &Valid<Decided>) {
        let found = History::Block(Box::new(decided.clone()));
        self.hear(peer, Some(mark), Method::History(found));
    }

    fn run(&mut self, limit: Limit) {
        for job in std::mem::take(&mut self.jobs) {
            let done: Done = job.run(&limit);
            self.core.checked(done).unwrap();
        }
        self.act();
    }

    fn height(&self) -> u64 {
        self.core.chain(&label(MONEY)).unwrap().height()
    }

    /// Первый пир доказал голову денег этой высоты. Метка запроса следующей части.
    fn prove(&mut self, decided: &Valid<Decided>) -> u64 {
        self.answer_head(1, MONEY, found(decided));
        let next = self.height() + 1;
        self.asked_block(1, next).expect("запрос части")
    }

    /// Сеансы целы, узел работает, ту же часть он просит у второго.
    fn asks_the_other(&mut self, height: u64, why: &str) {
        assert!(self.closed.is_empty(), "{:?}", self.closed);
        assert!(self.told.contains(why), "{}", self.told);
        assert_eq!(self.height(), height - 1);
        assert!(self.asked_block(2, height).is_some(), "второго не спросили");
    }

    /// За нарушение закрыт только первый, ту же часть узел просит у второго.
    fn drops_the_first(&mut self, height: u64, why: &str) {
        assert_eq!(self.closed, BTreeMap::from([(1, true)]), "{}", self.told);
        assert!(self.told.contains(why), "{}", self.told);
        assert_eq!(self.height(), height - 1);
        assert!(self.asked_block(2, height).is_some(), "второго не спросили");
    }

    fn is_stopped_by(&mut self, ours: &Decided, theirs: &Decided) {
        assert_eq!(self.core.phase(), Phase::Stopped, "{}", self.told);
        assert_eq!(self.closed, BTreeMap::from([(1, false), (2, false)]));
        let Basis::Stopped(Cause::Heights(pair)) = self.core.trust().basis(None) else {
            panic!("причины нет")
        };
        assert_eq!(pair.ours.header, ours.block.header);
        assert_eq!(pair.theirs.header, theirs.block.header);
    }
}

fn message(mark: Option<u64>, method: Method) -> Message {
    let envelope = Envelope {
        chain_id: label("TESTNET"),
        number: n(1),
        reply_to: mark.map(|_| n(1)),
    };
    Message::new(Class::History, envelope, method).unwrap()
}

fn free() -> Limit {
    Arc::new(|| Ok(()))
}

fn found(decided: &Decided) -> Head {
    Head::Head(Box::new(HeadSource {
        source: source(decided),
    }))
}

fn absent(head: u64) -> Method {
    Method::History(History::Absent(LastHeight { head: n(head) }))
}

fn overload() -> Method {
    Method::Overload(Nothing {})
}

/// Поменять блок и подписать его заново настоящими голосами.
fn forged(decided: &Decided, spoil: impl FnOnce(&mut Block)) -> Valid<Decided> {
    let mut block = (*decided.block).clone();
    spoil(&mut block);
    block.header.body = proof::body_hash(&block.body);
    decide(&Valid::new(block).unwrap())
}

/// Тот же блок с испорченным подтверждением.
fn badly(decided: &Decided, spoil: impl FnOnce(&mut format::block::Quorum)) -> Valid<Decided> {
    let mut decided = decided.clone();
    spoil(&mut decided.certificate);
    Valid::new(decided).unwrap()
}

/// Чем бывает плохо подтверждение.
fn bad_proofs(world: &World, decided: &Decided) -> Vec<Valid<Decided>> {
    let other = forged(decided, |block| block.header.time = n(LAUNCH + 77_777));
    let signatures = |signed: Vec<Signed>| Valid::new(List::new(signed).unwrap()).unwrap();
    vec![
        // Подпись испорчена, веса не хватает, блок другой, голоса верны, но за другое место.
        badly(decided, |quorum| {
            let mut all = quorum.signatures.as_slice().to_vec();
            all[0].signature[5] ^= 1;
            quorum.signatures = signatures(all);
        }),
        badly(decided, |quorum| {
            let all = quorum.signatures.as_slice()[..2].to_vec();
            quorum.signatures = signatures(all);
        }),
        badly(decided, |quorum| *quorum = other.certificate.clone()),
        badly(decided, |quorum| {
            let mut place = quorum.place.clone();
            place.height = n(9);
            *quorum = certificate_at(&decided.block, place);
        }),
        // Верное подтверждение, но другая сеть, другой genesis, другой комитет.
        forged(decided, |block| {
            block.header.place.chain_id = label("OTHER")
        }),
        forged(decided, |block| block.header.place.genesis_id = [7; 32]),
        world.registry.blocks[1].clone(),
    ]
}

#[test]
fn a_part_is_checked_saved_and_followed_by_the_next() {
    let mut stand = Stand::new(1, 1);
    let blocks = stand.world.money.blocks.clone();
    assert_eq!(stand.core.phase(), Phase::CatchingUp);
    let registry = stand.world.registry.blocks[0].clone();
    let mut mark = stand.prove(&blocks[3]);
    for height in 2..=4_usize {
        stand.give(1, mark, &blocks[height - 1]);
        assert_eq!((stand.height(), stand.jobs.len()), (height as u64 - 1, 1));
        stand.run(free());
        let (state, expected) = (
            stand.core.chain(&label(MONEY)).unwrap(),
            &stand.world.money.states[height],
        );
        assert_eq!(state.parent(), expected.parent());
        assert_eq!(state.root(), expected.root());
        if height < 4 {
            mark = stand.asked_block(1, height as u64 + 1).unwrap();
        }
    }
    assert!(stand.asked_block(1, 5).is_none());
    // Реестр догнан — узел «Готов», когда ответили оба о каждом.
    stand.answer_head(1, REGISTRY, found(&registry));
    stand.answer_head(2, REGISTRY, Head::Start(Nothing {}));
    assert_eq!(stand.core.phase(), Phase::CatchingUp);
    stand.answer_head(2, MONEY, Head::Unfollowed(Nothing {}));
    assert_eq!(stand.core.phase(), Phase::Ready);
    assert!(stand.closed.is_empty());
}

#[test]
fn a_bad_proof_closes_the_session() {
    for case in 0..7 {
        // Голова.
        let mut stand = Stand::new(1, 1);
        let bad = bad_proofs(stand.world, &stand.world.money.blocks[2])[case].clone();
        stand.answer_head(1, MONEY, found(&bad));
        assert_eq!(stand.closed, BTreeMap::from([(1, true)]), "{case}");
        // Часть.
        let mut stand = Stand::new(1, 1);
        let last = stand.world.money.blocks[3].clone();
        let mark = stand.prove(&last);
        // Второй пир тоже есть: часть берут у него.
        let bad = bad_proofs(stand.world, &stand.world.money.blocks[1])[case].clone();
        stand.give(1, mark, &bad);
        assert!(stand.jobs.is_empty());
        stand.drops_the_first(2, "неверное подтверждение части");
        let mark = Some(mark);
        // Закрытого пира больше не слушают.
        stand.hear(1, mark, absent(0));
    }
}

#[test]
fn a_part_of_another_height_closes_the_session() {
    let mut stand = Stand::new(1, 1);
    let blocks = stand.world.money.blocks.clone();
    let mark = stand.prove(&blocks[3]);
    stand.give(1, mark, &blocks[2]);
    stand.drops_the_first(2, "другой высоты");
}

#[test]
fn heads_that_prove_nothing_keep_the_session() {
    let mut stand = Stand::new(1, 1);
    let later = forged(&stand.world.money.blocks[2], |block| {
        block.header.place.epoch = n(1)
    });
    stand.answer_head(1, MONEY, found(&later));
    assert!(stand.told.contains("другой эпохи"));
    stand.answer_head(1, REGISTRY, Head::Start(Nothing {}));
    stand.answer_head(2, MONEY, Head::Unfollowed(Nothing {}));
    let asked = |method: &Method| matches!(method, Method::AskHead(_));
    let mark = stand.take(2, asked);
    stand.hear(2, mark, overload());
    assert!(stand.closed.is_empty());
    assert!(stand.asked.is_empty());
    // «Ждёт» держит опрос до срока ответа, потом это пропуск: один сеанса не закрывает.
    stand.pass(29_999);
    assert!(stand.asked.is_empty());
    stand.pass(1);
    stand.pass(10_000);
    assert!(stand.closed.is_empty());
    assert_eq!(stand.asked.len(), 4);
}

#[test]
fn a_part_that_is_not_wrong_keeps_the_session() {
    // Нет такой части, перегрузка, чужая эпоха.
    let later = |block: &mut Block| block.header.place.epoch = n(1);
    for case in 0..3 {
        let mut stand = Stand::new(1, 1);
        let blocks = stand.world.money.blocks.clone();
        let mark = stand.prove(&blocks[3]);
        match case {
            0 => stand.hear(1, Some(mark), absent(1)),
            1 => stand.hear(1, Some(mark), overload()),
            _ => stand.give(1, mark, &forged(&blocks[1], later)),
        }
        stand.asks_the_other(2, ["", "", "эпоха другая"][case]);
    }
}

/// Вход «готовность»: P1 его не исполняет.
fn ready() -> Entry {
    let signed = Signed {
        index: n(0),
        signature: Box::new([0; 3_309]),
    };
    Entry::Ready(Box::new(ReadyEntry {
        ready: ReadyRecord {
            committee: label(MONEY),
            epoch: n(1),
            number: n(1),
            height: n(1),
            block: [0; 32],
            snapshot: [0; 32],
        },
        algorithm: Algorithm,
        signatures: Valid::new(List::new(vec![signed]).unwrap()).unwrap(),
    }))
}

#[test]
fn a_check_that_cannot_finish_keeps_the_session() {
    for (case, why) in [
        "не хватило: Memory",
        "P1 не исполняет",
        "источник из другой эпохи",
    ]
    .into_iter()
    .enumerate()
    {
        let mut stand = Stand::new(1, 1);
        let blocks = stand.world.money.blocks.clone();
        let mark = stand.prove(&blocks[3]);
        let block = match case {
            0 => blocks[1].clone(),
            1 => forged(&blocks[1], |block| {
                let mut all = block.body.entries.as_slice().to_vec();
                all.push(ready());
                block.body.entries = List::new(all).unwrap();
            }),
            _ => with_source(stand.world, 1),
        };
        stand.give(1, mark, &block);
        let limit: Limit = match case {
            0 => Arc::new(|| Err(Lack::Memory)),
            _ => free(),
        };
        stand.run(limit);
        stand.asks_the_other(2, why);
    }
}

/// Блок высоты 2 с подтверждением из блока реестра этой эпохи.
fn with_source(world: &World, epoch: u64) -> Valid<Decided> {
    let registry = forged(&world.registry.blocks[0], |block| {
        block.header.place.epoch = n(epoch)
    });
    forged(&world.money.blocks[1], |block| {
        let record = registry.block.body.records.as_slice()[0].clone();
        let confirm = format::block::Confirm {
            source: n(0),
            path: format::block::RecordPath {
                before: [0; 32],
                place: n(0),
                siblings: List::new(Vec::new()).unwrap(),
                record,
            },
        };
        let mut all = block.body.entries.as_slice().to_vec();
        all.push(Entry::Confirm(Box::new(confirm)));
        block.body.entries = List::new(all).unwrap();
        block.body.sources = List::new(vec![source(&registry)]).unwrap();
    })
}

#[test]
fn a_certified_block_that_does_not_run_closes_the_session() {
    for case in 0..3 {
        let mut stand = Stand::new(1, 1);
        let blocks = stand.world.money.blocks.clone();
        let mark = stand.prove(&blocks[3]);
        let block = match case {
            0 => forged(&blocks[1], |block| block.header.root = [7; 32]),
            1 => with_source(stand.world, 0),
            // Состава источника нет, хотя эпоха та же.
            _ => {
                let mut block = with_source(stand.world, 0);
                let mut inner = (*block.block).clone();
                let mut foreign = (*inner.body.sources.as_slice()[0]).clone();
                foreign.certificate.signatures = block.certificate.signatures.clone();
                inner.body.sources = List::new(vec![Valid::new(foreign).unwrap()]).unwrap();
                inner.header.body = proof::body_hash(&inner.body);
                block = decide(&Valid::new(inner).unwrap());
                block
            }
        };
        stand.give(1, mark, &block);
        stand.run(free());
        let why = [
            "другой корень",
            "блок с подтверждением неверен",
            "сертификат источника",
        ];
        stand.drops_the_first(2, why[case]);
    }
}

#[test]
fn a_first_block_not_from_genesis_closes_the_session() {
    let mut stand = Stand::new(1, 0);
    let blocks = stand.world.money.blocks.clone();
    let mark = stand.prove(&blocks[3]);
    let other = forged(&blocks[0], |block| block.header.parent = [7; 32]);
    stand.give(1, mark, &other);
    stand.drops_the_first(1, "не от genesis");
}

#[test]
fn another_certified_head_stops_the_node() {
    for height in [2, 3] {
        let mut stand = Stand::new(1, 3);
        let (own, other) = (
            stand.world.money.blocks[height - 1].clone(),
            stand.world.fork.blocks[height - 1].clone(),
        );
        // Тот же блок — не спор.
        stand.answer_head(2, MONEY, found(&own));
        assert_eq!(stand.core.phase(), Phase::CatchingUp);
        stand.answer_head(1, MONEY, found(&other));
        stand.is_stopped_by(&own, &other);
        assert!(!stand.core.opened(3).unwrap());
    }
}

/// Противоречие доказывает и ответ, которого узел уже не ждал или ждал о другой высоте.
#[test]
fn a_conflict_is_seen_in_any_part() {
    for case in 0..3 {
        let mut stand = Stand::new(1, [1, 3, 3][case]);
        let (money, fork) = (
            stand.world.money.blocks.clone(),
            stand.world.fork.blocks.clone(),
        );
        let height = match case {
            0 => {
                // Пир промолчал срок, ту же часть дал другой.
                let late = stand.prove(&money[3]);
                stand.pass(30_000);
                let mark = stand.asked_block(2, 2).unwrap();
                stand.give(2, mark, &money[1]);
                stand.run(free());
                assert_eq!(stand.height(), 2);
                stand.give(1, late, &fork[1]);
                2
            }
            1 => {
                let mark = stand.prove(&money[3]);
                stand.give(1, mark, &fork[2]);
                3
            }
            _ => {
                let mark = stand.prove(&fork[3]);
                stand.give(1, mark, &fork[3]);
                let second = stand.asked_block(1, 3).unwrap();
                stand.give(1, second, &fork[1]);
                2
            }
        };
        stand.is_stopped_by(&money[height - 1], &fork[height - 1]);
    }
}

/// Диск не дал прочитать свой блок: пиру «перегрузка», его голова и часть — не спор и не нарушение.
/// Принятого блока на диске нет — журнал утрачен, и процесс завершают.
#[test]
fn an_unread_block_does_not_end_the_node() {
    let mut stand = Stand::new(1, 3);
    let (own, other) = (
        stand.world.money.blocks[2].clone(),
        stand.world.fork.blocks[2].clone(),
    );
    let next = stand.world.money.blocks[3].clone();
    let mark = stand.prove(&next);
    let part = stand._folder.0.join("node/chain-KA/part-000000000001");
    let hidden = stand._folder.0.join("hidden");
    std::fs::rename(&part, &hidden).unwrap();
    // Открыть можно, прочитать нельзя.
    std::fs::create_dir(&part).unwrap();
    let committee = label(MONEY);
    let questions = [
        Method::AskHead(OfCommittee {
            committee: committee.clone(),
        }),
        Method::AskHistory(HistoryRequest {
            committee,
            height: n(1),
        }),
    ];
    for question in &questions {
        stand.hear(1, None, question.clone());
    }
    assert_eq!(stand.replies, [overload(), overload()]);
    assert!(stand.told.contains("блок для пира не прочитан"));
    stand.answer_head(2, MONEY, found(&other));
    assert!(stand.told.contains("свой блок не прочитан"));
    stand.give(1, mark, &other);
    assert!(stand.told.contains("часть не взята, спор не решён"));
    assert_eq!(stand.core.phase(), Phase::CatchingUp);
    assert!(stand.closed.is_empty());
    // Диск вернулся.
    std::fs::remove_dir(&part).unwrap();
    std::fs::rename(&hidden, &part).unwrap();
    stand.hear(1, None, questions[0].clone());
    assert_eq!(stand.replies[2], Method::Head(found(&own)));
    let mark = stand.asked_block(2, 4).unwrap();
    stand.give(2, mark, &other);
    stand.is_stopped_by(&own, &other);
    std::fs::remove_file(&part).unwrap();
    let answer = stand
        .core
        .received(1, &message(None, questions[0].clone()), None, reading(0));
    let error = answer.unwrap_err();
    assert!(
        matches!(error, Error::Store(store::Error::Lost(_))),
        "{error:?}"
    );
}

#[test]
fn nobody_stops_a_node_without_a_basis() {
    let mut stand = Stand::new(1, 3);
    let other = stand.world.fork.blocks[2].clone();
    // Основание устарело, а чужой блок ещё нет: ответ на прежний вопрос остановить узел не может.
    stand.pass(9 * HOUR + 1_000);
    assert_eq!(stand.core.phase(), Phase::Checking);
    assert!(stand.told.contains("основание устарело"));
    stand.pass(0);
    assert!(stand.told.contains("основания нет"));
    let told = stand.told.len();
    stand.pass(1_000);
    assert_eq!(stand.told.len(), told, "о той же нехватке говорят один раз");
    assert!(stand.core.opened(3).unwrap());
    stand.answer_head(1, MONEY, found(&other));
    assert_eq!(stand.core.phase(), Phase::Checking);
    // В журнале основания остановки тоже нет.
    let basis = stand.core.trust().basis(None);
    assert!(!matches!(basis, Basis::Stopped(_)), "{basis:?}");

    // Часть с другим блоком своей высоты без основания — «нет», хотя спрашивали о другой.
    let mut stand = Stand::new(1, 3);
    let (next, other) = (
        stand.world.money.blocks[3].clone(),
        stand.world.fork.blocks[1].clone(),
    );
    let mark = stand.prove(&next);
    stand.pass(9 * HOUR + 1_000);
    stand.give(1, mark, &other);
    assert!(stand.told.contains("часть не взята, основания нет"));
    assert!(stand.closed.is_empty(), "{:?}", stand.closed);
}

/// «Перегрузка» — ответ: опрос не ждёт срока.
#[test]
fn an_overloaded_peer_does_not_hold_the_poll() {
    let mut stand = Stand::new(1, 1);
    let registry = stand.world.registry.blocks[0].clone();
    for peer in [1, 2] {
        stand.answer_head(peer, MONEY, Head::Unfollowed(Nothing {}));
    }
    stand.answer_head(1, REGISTRY, found(&registry));
    assert_eq!(stand.core.phase(), Phase::CatchingUp);
    let mark = stand.take(2, |method| matches!(method, Method::AskHead(_)));
    stand.hear(2, mark, overload());
    assert_eq!(stand.core.phase(), Phase::Ready);
    assert!(stand.closed.is_empty());
}

/// Дать часть другой ветки. Метка второго вопроса: блок своей высоты.
fn longer(stand: &mut Stand) -> u64 {
    let fork = stand.world.fork.blocks.clone();
    let mark = stand.prove(&fork[3]);
    stand.give(1, mark, &fork[2]);
    assert!(stand.jobs.is_empty() && stand.closed.is_empty());
    let own = stand.height();
    stand.asked_block(1, own).expect("второй вопрос")
}

#[test]
fn a_longer_foreign_branch_stops_the_node() {
    let mut stand = Stand::new(1, 2);
    let mark = longer(&mut stand);
    // Пока ждут, ту же часть у второго не просят.
    assert!(stand.asked_block(2, 3).is_none());
    let (own, other) = (
        stand.world.money.blocks[1].clone(),
        stand.world.fork.blocks[1].clone(),
    );
    stand.give(1, mark, &other);
    stand.is_stopped_by(&own, &other);
}

#[test]
fn a_part_that_follows_nothing_closes_the_session() {
    for case in 0..4 {
        let mut stand = Stand::new(1, 2);
        let mark = longer(&mut stand);
        let (money, fork) = (
            stand.world.money.blocks.clone(),
            stand.world.fork.blocks.clone(),
        );
        match case {
            0 => stand.give(1, mark, &money[1]),
            1 => stand.hear(1, Some(mark), absent(4)),
            2 => {
                let bad = bad_proofs(stand.world, &fork[1])[0].clone();
                stand.give(1, mark, &bad);
            }
            _ => stand.give(1, mark, &fork[2]),
        }
        let why = [
            "не продолжает его же блок",
            "не дал",
            "неверное подтверждение",
            "другой высоты",
        ];
        stand.drops_the_first(3, why[case]);
    }
}

#[test]
fn silence_about_the_second_question_keeps_the_session() {
    for case in 0..3 {
        let mut stand = Stand::new(1, 2);
        let mark = longer(&mut stand);
        let fork = stand.world.fork.blocks.clone();
        match case {
            0 => stand.hear(1, Some(mark), overload()),
            1 => {
                let later = forged(&fork[1], |block| block.header.place.epoch = n(1));
                stand.give(1, mark, &later);
            }
            // Срок ответа — от запроса части, на второй вопрос отдельного нет.
            _ => {
                stand.pass(29_999);
                assert!(stand.asked_block(2, 3).is_none());
                stand.pass(1);
            }
        }
        stand.asks_the_other(3, "");
    }
}

#[test]
fn a_late_part_is_not_a_fault() {
    let mut stand = Stand::new(1, 1);
    let blocks = stand.world.money.blocks.clone();
    let late = stand.prove(&blocks[3]);
    stand.pass(30_000);
    let mark = stand.asked_block(2, 2).expect("спросили второго");
    // Проверка первого ещё идёт, когда отвечает второй: её отменяют. Опоздавший ответ её не начинает.
    stand.give(2, mark, &blocks[1]);
    stand.give(1, late, &blocks[1]);
    assert_eq!(stand.jobs.len(), 1);
    assert!(stand.told.contains("ответ опоздал"));
    stand.run(free());
    assert_eq!(stand.height(), 2);
    assert!(stand.closed.is_empty());

    let mut stand = Stand::new(1, 1);
    let mark = stand.prove(&blocks[3]);
    stand.give(1, mark, &blocks[1]);
    let first = stand.jobs.pop().unwrap();
    stand.pass(30_000);
    let mark = stand.asked_block(2, 2).unwrap();
    stand.give(2, mark, &blocks[1]);
    let second = stand.jobs.pop().unwrap();
    stand.jobs.push(first);
    stand.run(free());
    assert!(stand.told.contains("не хватило: Time"), "{}", stand.told);
    assert_eq!(stand.height(), 1);
    stand.jobs.push(second);
    stand.run(free());
    assert_eq!(stand.height(), 2);
    assert!(stand.closed.is_empty());

    // Часть высоты, которая уже есть.
    let mut stand = Stand::new(1, 1);
    let late = stand.prove(&blocks[3]);
    stand.pass(30_000);
    let mark = stand.asked_block(2, 2).unwrap();
    stand.give(2, mark, &blocks[1]);
    stand.run(free());
    stand.give(1, late, &blocks[1]);
    assert!(stand.jobs.is_empty() && stand.closed.is_empty());
    assert_eq!(stand.height(), 2);
}

/// Верная часть не записана, если узел её уже не ждёт.
#[test]
fn a_part_checked_too_late_is_not_saved() {
    let mut stand = Stand::new(1, 1);
    let blocks = stand.world.money.blocks.clone();
    let mark = stand.prove(&blocks[3]);
    stand.give(1, mark, &blocks[1]);
    stand.pass(30_000);
    stand.run(free());
    assert_eq!(stand.height(), 1);
    assert!(stand.closed.is_empty());
}

/// Ответ источника из затравки `seed`: последняя точка — genesis.
fn said(genesis: &Valid<Genesis>, seed: u8, nonce: Hash) -> SignedAnswer {
    let answer = SourceAnswer::Checkpoint(NamedCheckpoint {
        number: n(0),
        block: genesis_id(genesis),
    });
    let question = SourceQuestion::Latest(Nothing {});
    reply(genesis, seed, nonce, question, answer)
}

/// Разобранный спор двух блоков. `truth` — какой из них выбрали операторы, `None` — верный не известен.
fn disputed(
    trust: node::Trust<store::Dir>,
    world: &World,
    (first, second): (&Decided, &Decided),
    truth: Option<Hash>,
) -> node::Trust<store::Dir> {
    let members = world.genesis.committees.as_slice().iter();
    let members = members
        .filter(|named| named.committee == label(MONEY))
        .map(|named| named.members.clone())
        .next()
        .unwrap();
    let now = LAUNCH + HOUR;
    let (first, second) = (source(first), source(second));
    let (trust, conflict) = trust
        .conflict(&members, &first, &second, &[], &|_, _| None, now)
        .unwrap();
    assert_eq!(conflict, Conflict::Stopped);
    let trust = trust.resume().unwrap();
    assert_eq!(trust.basis(Some(now)), Basis::Lack(node::Lack::Dispute));
    let keys = [("А", 201), ("Б", 202)].map(|(operator, seed)| node::Source {
        operator: operator.into(),
        key: public(seed),
    });
    let mut poll = Poll::new(keys.to_vec());
    for who in 0..2 {
        let (nonce, seed) = ([who as u8; 32], 201 + who as u8);
        poll.ask(who, SourceQuestion::Latest(Nothing {}), nonce, reading(0));
        let answer = said(&world.genesis, seed, nonce);
        poll.hear(who, &answer, trust.network(), reading(0))
            .unwrap();
    }
    let judged = poll.judge(
        &BTreeMap::new(),
        &|_, _, _| false,
        trust.network(),
        Some(now),
    );
    let Judgement::Enough(external) = judged else {
        panic!("{judged:?}")
    };
    let choices: Vec<_> = truth
        .iter()
        .flat_map(|id| [("А", *id), ("Б", *id)])
        .collect();
    let recorded = |_: &_, _| truth.is_none().then_some(9);
    let closing = Closing {
        recorded: &recorded,
        choices: &choices,
    };
    let (trust, accepted) = trust.accept(external, &|_| None, closing).unwrap();
    assert_eq!(accepted, Accepted::Checked);
    trust
}

#[test]
fn a_block_the_basis_does_not_admit_is_not_saved() {
    for is_known in [true, false] {
        let mut stand = Stand::with(
            1,
            |world| world.money.blocks[..1].to_vec(),
            |trust, world| {
                let (own, other) = (&world.money.blocks[1], &world.fork.blocks[1]);
                disputed(trust, world, (own, other), is_known.then(|| id(own)))
            },
        );
        let (own, other) = (
            stand.world.money.blocks[1].clone(),
            stand.world.fork.blocks[1].clone(),
        );
        let last = stand.world.money.blocks[3].clone();
        let mark = stand.prove(&last);
        stand.give(1, mark, if is_known { &other } else { &own });
        stand.run(free());
        let why = if is_known { "No" } else { "Unknown" };
        assert!(
            stand.told.contains(&format!("не пускает: {why}")),
            "{}",
            stand.told
        );
        assert_eq!(stand.height(), 1);
        assert!(stand.closed.is_empty());
        let mark = stand.asked_block(2, 2).expect("спросили второго");
        // Верный блок берут.
        stand.give(2, mark, &own);
        stand.run(free());
        assert_eq!(stand.height(), if is_known { 2 } else { 1 });
    }
}

#[test]
fn a_settled_dispute_does_not_stop_the_node() {
    // Повтор разобранной пары — старое подтверждение.
    let settled = |is_known: bool| {
        move |trust: node::Trust<store::Dir>, world: &World| {
            let (own, other) = (&world.money.blocks[1], &world.fork.blocks[1]);
            disputed(trust, world, (own, other), is_known.then(|| id(own)))
        }
    };
    let own = |world: &World| world.money.blocks[..3].to_vec();
    let mut stand = Stand::with(1, own, settled(true));
    let fork = stand.world.fork.blocks.clone();
    stand.answer_head(1, MONEY, found(&fork[1]));
    assert_eq!(stand.closed, BTreeMap::from([(1, false)]));
    assert!(stand.told.contains("старое подтверждение"));
    assert_eq!(stand.core.phase(), Phase::CatchingUp);

    // Блок на два выше спора: без заголовков не видно, чья это ветка. Сеанс цел.
    let whole = |world: &World| world.money.blocks.clone();
    let mut stand = Stand::with(1, whole, settled(true));
    stand.answer_head(1, MONEY, found(&fork[3]));
    assert!(stand.told.contains("Headers"), "{}", stand.told);
    assert!(stand.closed.is_empty());
    assert_eq!(stand.core.phase(), Phase::CatchingUp);

    // То же на втором вопросе: старое — сеанс закрыт без нарушения, нерешённое — спросить другого.
    let own = |world: &World| world.money.blocks[..2].to_vec();
    let mut stand = Stand::with(1, own, settled(true));
    let mark = longer(&mut stand);
    stand.give(1, mark, &fork[1]);
    assert_eq!(stand.closed, BTreeMap::from([(1, false)]), "{}", stand.told);
    assert!(stand.asked_block(2, 3).is_some());

    // Своя третья ветка, а верный блок разобранной высоты не известен.
    let third = |world: &World| {
        let mut third = world.money.blocks[..1].to_vec();
        let time = |block: &mut Block| block.header.time = n(LAUNCH + 2_500);
        third.push(forged(&world.money.blocks[1], time));
        third
    };
    let mut stand = Stand::with(1, third, settled(false));
    stand.answer_head(2, MONEY, found(&fork[1]));
    assert!(stand.told.contains("OwnHistory"), "{}", stand.told);
    let mark = longer(&mut stand);
    stand.give(1, mark, &fork[1]);
    stand.asks_the_other(3, "спор не решён");
}

#[test]
fn questions_are_answered_in_every_state() {
    let mut stand = Stand::new(0, 2);
    let blocks = stand.world.money.blocks.clone();
    for is_checking in [false, true] {
        if is_checking {
            stand.pass(10 * HOUR);
            assert_eq!(stand.core.phase(), Phase::Checking);
        }
        let ask = |committee: &str, height| {
            Method::AskHistory(format::net::HistoryRequest {
                committee: label(committee),
                height: n(height),
            })
        };
        let head = |committee: &str| {
            Method::AskHead(OfCommittee {
                committee: label(committee),
            })
        };
        for (question, answer) in [
            (
                ask(MONEY, 1),
                Method::History(History::Block(Box::new(blocks[0].clone()))),
            ),
            (ask(MONEY, 3), absent(2)),
            (ask(REGISTRY, 1), absent(0)),
            (ask("KB", 1), absent(0)),
            (head(MONEY), Method::Head(found(&blocks[1]))),
            (head(REGISTRY), Method::Head(Head::Start(Nothing {}))),
            (head("KB"), Method::Head(Head::Unfollowed(Nothing {}))),
        ] {
            stand.hear(1, None, question);
            assert_eq!(stand.replies.pop(), Some(answer));
            assert!(stand.replies.is_empty());
        }
    }
}

/// Запуск сети: ни у кого нет высот, «начало» от обоих — и узел готов с головой 0.
#[test]
fn a_new_network_is_ready_at_zero() {
    let mut stand = Stand::new(0, 0);
    for peer in [1, 2] {
        for committee in [REGISTRY, MONEY] {
            assert_eq!(stand.core.phase(), Phase::CatchingUp);
            stand.answer_head(peer, committee, Head::Start(Nothing {}));
        }
    }
    assert_eq!(stand.core.phase(), Phase::Ready);
}

#[test]
fn the_folder_appears_whole_or_is_refused() {
    let (world, folder) = (World::new(), Folder::new());
    let (node, rest) = (folder.0.join("node"), folder.0.join("node.new"));
    // Остаток запуска, убитого посреди создания.
    std::fs::create_dir_all(rest.join("trust")).unwrap();
    std::fs::write(rest.join("trust/part-000000000001"), b"half").unwrap();
    let mut files = world.files(&folder);
    assert!(!rest.exists());
    fill(&mut files, MONEY, &world.money.blocks[..2]);
    // Второй узел в том же каталоге не откроется.
    assert!(matches!(world.try_files(&folder), Err(Error::Io(_))));
    drop(files);
    let files = world.files(&folder);
    let state: &State = files.chains[&label(MONEY)].state();
    assert_eq!(state.parent(), world.money.states[2].parent());
    drop(files);
    // Нет одного журнала — нового не создают и остальных не трогают.
    for name in ["trust", "chain-KA", "chain-REG"] {
        let (here, away) = (node.join(name), folder.0.join("away"));
        std::fs::rename(&here, &away).unwrap();
        match world.try_files(&folder) {
            Err(Error::NoJournal(missing)) => assert_eq!(missing, name),
            _ => panic!("каталог без {name} открылся"),
        }
        assert!(!here.exists());
        std::fs::rename(&away, &here).unwrap();
    }
    assert_eq!(
        world.files(&folder).chains[&label(MONEY)].state().height(),
        2
    );
}
