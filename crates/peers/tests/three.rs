//! Три процесса узла на одной машине и пиры, которых играет сам тест. Адрес только 127.0.0.1, ключи TEST,
//! данные учебные: решение ответственного за безопасность в
//! records/reports/2027-01-02-orvion-x09.97.md#security. Для процессов-источников решение своё:
//! records/reports/2027-01-02-orvion-x09.98.md#security. Оба теряют силу 31 января 2027 года.

#[path = "three/sources.rs"]
mod sources;
mod world;

use format::Valid;
use format::block::Header;
use format::net::{Class, Head, HeadSource, History, LastHeight, Method};
use format::proof::block_id;
use format::record::{Nothing, PublicKey};
use format::registry::{Genesis, genesis_id};
use format::trust::Cause;
use net::{Outgoing, Running};
use node::State as Phase;
use peers::{Config, Machine, SourceAt};
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use world::*;

/// Других адресов в тесте нет.
const HOME: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
const LAUNCH: u64 = 1_800_000_000_000;
const HOUR: u64 = 3_600_000;
/// Общий срок теста и процесса.
const TERM: Duration = Duration::from_secs(240);
/// Ключей узлов восемь, поэтому опыты идут по одному: два процесса с одним ключом сразу не работают.
static ONE: Mutex<()> = Mutex::new(());
thread_local! {
    /// Когда кончается срок опыта в этом потоке. Его ставит [`Sea::new`].
    static END: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Конец ожидания: свой срок, но не позже общего.
fn deadline(own: Duration) -> Instant {
    END.get().unwrap().min(Instant::now() + own)
}
const ROLE: &str = "ORVION_PEERS_TEST_ROLE";
const FOLDER: &str = "ORVION_PEERS_TEST_FOLDER";
const SEED: &str = "ORVION_PEERS_TEST_SEED";
const PORT: &str = "ORVION_PEERS_TEST_PORT";
/// Подтверждённое время, миллисекунды от запуска сети.
const TIME: &str = "ORVION_PEERS_TEST_TIME";
/// Сколько миллисекунд длится проверка каждого блока.
const SLOW: &str = "ORVION_PEERS_TEST_SLOW";

/// Узлы — процессы.
const NODES: [u8; 3] = [101, 102, 103];
/// Пиры, которых играет тест.
const ACTORS: [u8; 3] = [105, 106, 107];

fn home(port: u16) -> SocketAddr {
    SocketAddr::from((HOME, port))
}

fn listen(port: u16) -> (TcpListener, u16) {
    let listener = TcpListener::bind(home(port)).unwrap();
    let address = listener.local_addr().unwrap();
    assert_eq!(address.ip(), HOME);
    (listener, address.port())
}

/// Ключ узла берут из genesis, а не у пира.
fn expected(genesis: &Genesis, seed: u8) -> PublicKey {
    let committees = genesis.committees.as_slice().iter();
    let mut keys = committees
        .flat_map(|named| named.members.as_slice())
        .flat_map(|member| member.node_keys.as_slice());
    keys.find(|key| **key == public(seed)).unwrap().clone()
}

/// Процесс узла. Первая строка stdin — кому звонить. Конец stdin — конец процесса.
#[test]
fn node_process() {
    let Ok(role) = std::env::var(ROLE) else {
        return;
    };
    let get = |name: &str| std::env::var(name).unwrap();
    let number = |name: &str| get(name).parse::<u64>().unwrap();
    let folder = PathBuf::from(get(FOLDER));
    let text = std::fs::read_to_string(folder.with_file_name("experiment.txt")).unwrap();
    let genesis = chain::read_genesis(&text).unwrap();
    if role == "источник" {
        end_with_the_test();
        return sources::process(&genesis, number(SEED) as u8);
    }
    let (listener, port) = listen(number(PORT) as u16);
    println!("\nпорт {port}");
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).unwrap();
    let known = sources::read(&folder.with_file_name("sources.txt"), &line);
    let peers = line.split_whitespace().filter(|peer| !peer.contains('='));
    let peers = peers.map(|peer| {
        let (port, seed) = peer.split_once(':').unwrap();
        let address = home(port.parse().unwrap());
        assert_eq!(address.ip(), HOME);
        (address, expected(&genesis, seed.parse().unwrap()))
    });
    let peers = peers.collect();
    thread::spawn(|| {
        let _ = std::io::stdin().read_to_string(&mut String::new());
        std::process::exit(0);
    });
    end_with_the_test();
    let slow = Duration::from_millis(number(SLOW));
    let worked = AtomicU64::new(0);
    let seed = number(SEED) as u8;
    let config = Config {
        network: network(&genesis),
        follow: label(MONEY),
        key: private(seed),
        listener,
        peers,
        // Со списком источников время дают только они.
        clock: match &known[..] {
            [] => clock(LAUNCH + number(TIME)),
            _ => node::Clock::default(),
        },
        sources: known,
        random: counter(),
        // За блок с одной подачей предел спрашивают четыре раза: вход, две подписи и корень.
        limit: Arc::new(move || {
            if worked.fetch_add(1, Ordering::Relaxed).is_multiple_of(4) {
                thread::sleep(slow);
            }
            Ok(())
        }),
        genesis,
    };
    let mut machine = match Machine::open(&folder, config) {
        Ok(machine) => machine,
        Err(error) => {
            println!("\nотказ {error:?}");
            std::process::exit(3);
        }
    };
    if role == "продолжить" {
        let code = match machine.resume() {
            Ok(()) => 0,
            Err(why) => {
                println!("\nотказ {why}");
                2
            }
        };
        std::process::exit(code);
    }
    let (mut shown, mut longest) = (String::new(), Duration::ZERO);
    let mut point = 0;
    loop {
        if machine.point().number != point {
            point = machine.point().number;
            println!("\nточка {point} {}", hex(&machine.point().id));
        }
        let now = status(&machine);
        if now != shown {
            println!("\n{now}");
            shown = now;
        }
        let begun = Instant::now();
        for told in machine.turn().unwrap() {
            println!("\nсказано {told}");
        }
        // Время узел узнаёт в начале круга.
        if begun.elapsed() > longest {
            longest = begun.elapsed();
            println!("\nкруг {}", longest.as_millis());
        }
    }
}

/// Общий срок процесса.
fn end_with_the_test() {
    thread::spawn(|| {
        thread::sleep(TERM);
        std::process::exit(9);
    });
}

/// Состояние, комитет, высота, ID последнего блока и корень, а у остановленного — пара ID.
fn status(machine: &Machine) -> String {
    let one = |committee: &str| {
        let state = machine.chain(&label(committee)).unwrap();
        let (height, id) = (state.height(), hex(state.parent()));
        format!("{committee} {height} {id} {}", hex(&state.root()))
    };
    let pair = machine.stopped().map(|cause| {
        let id = |header: &Header| hex(&block_id(header));
        match cause {
            Cause::Heights(pair) => {
                format!(" {} {}", id(&pair.ours.header), id(&pair.theirs.header))
            }
            Cause::Points(pair) => format!(" {} {}", hex(&pair.ours), hex(&pair.theirs)),
            Cause::Version(_) => panic!("другая причина"),
        }
    });
    format!(
        "узел {:?} {} {}{}",
        machine.phase(),
        one(REGISTRY),
        one(MONEY),
        pair.unwrap_or_default()
    )
}

/// Одна история на весь опыт: её блоки и подписи готовы заранее.
struct Sea {
    folder: Folder,
    genesis: Valid<Genesis>,
    _one: MutexGuard<'static, ()>,
}

impl Sea {
    fn new() -> Self {
        let one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        END.set(Some(Instant::now() + TERM));
        let folder = Folder::new();
        std::fs::write(folder.0.join("experiment.txt"), experiment(LAUNCH)).unwrap();
        Self {
            folder,
            genesis: genesis(LAUNCH),
            _one: one,
        }
    }

    fn book(&self, registry: u64, money: u64) -> Book {
        Book {
            registry: Line::new(&self.genesis, REGISTRY, registry),
            money: Line::new(&self.genesis, MONEY, money),
        }
    }

    fn setup(&self, seed: u8) -> Setup {
        let number = NODES.iter().position(|own| *own == seed).unwrap();
        Setup {
            folder: self.folder.0.join(format!("node-{number}")),
            role: "узел",
            seed,
            port: 0,
            time: HOUR,
            slow: 0,
        }
    }
}

#[derive(Clone)]
struct Setup {
    folder: PathBuf,
    role: &'static str,
    seed: u8,
    port: u16,
    time: u64,
    slow: u64,
}

/// Процесс узла глазами теста. Конец значения убивает процесс и ждёт его.
struct Process {
    child: Child,
    lines: Receiver<String>,
    setup: Setup,
    /// Всё, что он напечатал.
    text: String,
}

impl Setup {
    /// Запустить и узнать порт. Кому звонить, процесс ещё не знает.
    fn start(&self) -> Process {
        self.start_with("")
    }

    /// `words` процесс прочтёт раньше, чем назовёт порт.
    fn start_with(&self, words: &str) -> Process {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "node_process", "--nocapture"])
            .env(ROLE, self.role)
            .env(FOLDER, &self.folder)
            .env(SEED, self.seed.to_string())
            .env(PORT, self.port.to_string())
            .env(TIME, self.time.to_string())
            .env(SLOW, self.slow.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let output = BufReader::new(child.stdout.take().unwrap());
        let (sender, lines) = channel();
        thread::spawn(move || {
            for line in output.lines().map_while(Result::ok) {
                if sender.send(line).is_err() {
                    return;
                }
            }
        });
        let mut process = Process {
            child,
            lines,
            setup: self.clone(),
            text: String::new(),
        };
        process.write(words);
        let port = process.wait("порт", |line| {
            line.strip_prefix("порт ").map(|port| port.parse().unwrap())
        });
        process.setup.port = port;
        process
    }

    fn run(&self, peers: &[(u16, u8)]) -> Process {
        let mut process = self.start();
        process.call(peers);
        process
    }
}

impl Process {
    fn call(&mut self, peers: &[(u16, u8)]) {
        let peers = peers.iter().map(|(port, seed)| format!("{port}:{seed} "));
        let line: String = peers.chain(["\n".into()]).collect();
        self.write(&line);
    }

    fn write(&mut self, text: &str) {
        let input = self.child.stdin.as_mut().unwrap();
        input.write_all(text.as_bytes()).unwrap();
    }

    fn address(&self) -> (u16, u8) {
        (self.setup.port, self.setup.seed)
    }

    /// Первая строка, которая подошла.
    fn wait<T>(&mut self, what: &str, mut fits: impl FnMut(&str) -> Option<T>) -> T {
        let end = deadline(TERM / 4);
        loop {
            let left = end.saturating_duration_since(Instant::now());
            match self.lines.recv_timeout(left) {
                Ok(line) => {
                    self.text += &line;
                    self.text += "\n";
                    if let Some(found) = fits(&line) {
                        return found;
                    }
                }
                Err(RecvTimeoutError::Timeout) => panic!("не дождались: {what}\n{}", self.text),
                Err(RecvTimeoutError::Disconnected) => panic!("кончился: {what}\n{}", self.text),
            }
        }
    }

    /// Строка состояния, в которой узел уже в `phase` и на этих высотах.
    fn wait_state(&mut self, phase: Phase, registry: u64, money: u64) -> Told {
        let what = format!("{phase:?} {registry} {money}");
        self.wait(&what, |line| {
            let told = Told::read(line)?;
            let is_it = told.phase == format!("{phase:?}")
                && (told.registry.0, told.money.0) == (registry, money);
            is_it.then_some(told)
        })
    }

    /// SIGKILL своему процессу. Новый запуск — только после `wait`.
    fn kill(mut self) -> Setup {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
        self.setup.clone()
    }

    /// Самый долгий круг, миллисекунды.
    fn longest(&self) -> u64 {
        let rounds = self
            .text
            .lines()
            .filter_map(|line| line.strip_prefix("круг "));
        rounds.map(|ms| ms.parse().unwrap()).max().unwrap()
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Строка «узел»: состояние и последние блоки обоих комитетов.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Told {
    phase: String,
    registry: (u64, String, String),
    money: (u64, String, String),
    pair: Vec<String>,
}

impl Told {
    fn read(line: &str) -> Option<Self> {
        let words: Vec<_> = line.strip_prefix("узел ")?.split(' ').collect();
        let one = |at: usize| {
            let (height, id, root) = (words[at], words[at + 1], words[at + 2]);
            (height.parse().unwrap(), id.to_owned(), root.to_owned())
        };
        assert_eq!((words[1], words[5]), (REGISTRY, MONEY));
        Some(Self {
            phase: words[0].into(),
            registry: one(2),
            money: one(6),
            pair: words[9..].iter().map(|word| (*word).into()).collect(),
        })
    }

    fn is_at(&self, book: &Book) {
        for (told, line) in [(&self.registry, &book.registry), (&self.money, &book.money)] {
            let state = line.last();
            let (id, root) = (hex(state.parent()), hex(&state.root()));
            assert_eq!(*told, (state.height(), id, root));
        }
    }
}

/// Блоки, которые даёт честный пир.
#[derive(Clone)]
struct Book {
    registry: Line,
    money: Line,
}

impl Book {
    fn line(&self, committee: &str) -> &Line {
        match committee {
            REGISTRY => &self.registry,
            _ => &self.money,
        }
    }

    fn answer(&self, question: &Method) -> Option<Method> {
        match question {
            Method::AskHead(asked) => {
                let last = self.line(asked.committee.as_str()).blocks.last();
                Some(Method::Head(last.map_or(Head::Start(Nothing {}), found)))
            }
            Method::AskHistory(asked) => {
                let blocks = &self.line(asked.committee.as_str()).blocks;
                let block = blocks.get(asked.height.get() as usize - 1);
                Some(Method::History(match block {
                    Some(block) => History::Block(Box::new(block.clone())),
                    None => History::Absent(LastHeight {
                        head: n(blocks.len() as u64),
                    }),
                }))
            }
            _ => None,
        }
    }
}

fn found(decided: &Valid<format::node::Decided>) -> Head {
    Head::Head(Box::new(HeadSource {
        source: source(decided),
    }))
}

/// Вопрос узла: когда пришёл, комитет и высота. У вопроса о голове высота 0.
type Heard = Arc<Mutex<Vec<(Instant, String, u64)>>>;

/// Пир, которого играет тест: верный сеанс открытыми функциями `net`, ответы — какие велят.
struct Actor {
    seed: u8,
    port: u16,
    heard: Heard,
    /// Сколько сеансов открыли и сколько из них закрыл узел.
    opened: Arc<AtomicU64>,
    gone: Arc<AtomicU64>,
    /// Велено бросить все сеансы.
    hangs_up: Arc<AtomicBool>,
    is_over: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl Actor {
    fn new(
        genesis: &Valid<Genesis>,
        seed: u8,
        answer: impl Fn(&Method) -> Option<Method> + Send + 'static,
    ) -> Self {
        let (listener, port) = listen(0);
        listener.set_nonblocking(true).unwrap();
        let net = net::Node::new(genesis_id(genesis), label("TESTNET"), &private(seed)).unwrap();
        let (heard, is_over) = (Heard::default(), Arc::new(AtomicBool::new(false)));
        let (opened, gone) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
        let hangs_up = Arc::new(AtomicBool::new(false));
        let (log, over, hangs) = (heard.clone(), is_over.clone(), hangs_up.clone());
        let counts = (opened.clone(), gone.clone());
        let run = move || {
            let mut sessions: Vec<Running> = Vec::new();
            while !over.load(Ordering::Relaxed) {
                if hangs.swap(false, Ordering::Relaxed) {
                    sessions.clear();
                }
                if let Ok((socket, from)) = listener.accept() {
                    assert_eq!(from.ip(), HOME);
                    if let Ok(session) = net.accept(socket) {
                        sessions.push(session.start().unwrap());
                        counts.0.fetch_add(1, Ordering::Relaxed);
                    }
                }
                sessions.retain(|session| {
                    let is_open = serve(session, &answer, &log);
                    if !is_open {
                        counts.1.fetch_add(1, Ordering::Relaxed);
                    }
                    is_open
                });
                thread::sleep(Duration::from_millis(1));
            }
        };
        Self {
            seed,
            port,
            heard,
            opened,
            gone,
            hangs_up,
            is_over,
            thread: Some(thread::spawn(run)),
        }
    }

    fn address(&self) -> (u16, u8) {
        (self.port, self.seed)
    }

    /// Когда узел первый раз спросил блок денег этой высоты.
    fn asked(&self, height: u64) -> Option<Instant> {
        let heard = self.heard.lock().unwrap();
        let is_it =
            |(_, committee, h): &&(Instant, String, u64)| committee == MONEY && *h == height;
        heard.iter().find(is_it).map(|(at, ..)| *at)
    }
}

impl Drop for Actor {
    fn drop(&mut self) {
        self.is_over.store(true, Ordering::Relaxed);
        let ended = self.thread.take().unwrap().join();
        assert!(ended.is_ok() || thread::panicking(), "пир упал");
    }
}

/// Ответить на всё, что пришло. `false` — сеанс закрыт.
fn serve(session: &Running, answer: &dyn Fn(&Method) -> Option<Method>, log: &Heard) -> bool {
    loop {
        let received = match session.receive(Duration::ZERO) {
            Ok(Some(received)) => received,
            Ok(None) => return true,
            Err(_) => return false,
        };
        let question = received.message.method();
        let (committee, height) = match question {
            Method::AskHead(asked) => (&asked.committee, 0),
            Method::AskHistory(asked) => (&asked.committee, asked.height.get()),
            Method::AskCheckpoint(asked) => (&label("POINT"), asked.number.get()),
            Method::AskSource(_) => (&label("SOURCE"), 0),
            _ => continue,
        };
        let heard = (Instant::now(), committee.as_str().to_owned(), height);
        log.lock().unwrap().push(heard);
        if let Some(method) = answer(question) {
            let outgoing = Outgoing {
                class: Class::History,
                method,
                reply_to: Some(received.message.envelope().number),
                mark: 0,
                is_own_vote: false,
            };
            session.put(outgoing).unwrap();
        }
    }
}

/// Запуск сети: три процесса, ни у кого нет высот. Потом у всех кончается окно доверия.
#[test]
fn three_processes_are_ready_at_zero() {
    let sea = Sea::new();
    let mut all = NODES.map(|seed| {
        let mut setup = sea.setup(seed);
        setup.time = 10 * HOUR - 30_000;
        setup.start()
    });
    let addresses = all.each_ref().map(Process::address);
    let others = |seed: u8| -> Vec<_> {
        let all = addresses.iter().filter(|(_, other)| *other != seed);
        all.copied().collect()
    };
    for process in &mut all {
        process.call(&others(process.setup.seed));
    }
    let (empty, mut pids) = (sea.book(0, 0), BTreeSet::from([std::process::id()]));
    for process in &mut all {
        process.wait_state(Phase::Ready, 0, 0).is_at(&empty);
        assert!(pids.insert(process.child.id()));
    }
    // Окно доверия кончилось: основания нет ни у кого.
    for process in &mut all {
        process.wait_state(Phase::Checking, 0, 0);
    }
}

/// Двое берут историю у теста и остаются одни. Третий приходит позже, его убивают посреди догрузки.
#[test]
fn a_late_node_catches_up_after_a_kill() {
    let sea = Sea::new();
    let book = sea.book(7, 24);
    let honest = book.clone();
    let actor = Actor::new(&sea.genesis, ACTORS[0], move |asked| honest.answer(asked));
    let [mut one, mut two, _] = NODES.map(|seed| sea.setup(seed).start());
    let (first, second) = (one.address(), two.address());
    one.call(&[actor.address(), second]);
    two.call(&[actor.address(), first]);
    for process in [&mut one, &mut two] {
        process.wait_state(Phase::Ready, 7, 24).is_at(&book);
    }
    drop(actor);

    let mut setup = sea.setup(NODES[2]);
    setup.slow = 50;
    let mut three = setup.run(&[first, second]);
    let height = three.wait("половина истории", |line| {
        Told::read(line)
            .map(|told| told.money.0)
            .filter(|height| *height >= 6)
    });
    assert!(height < 24);
    let mut setup = three.kill();
    setup.slow = 0;
    let mut three = setup.run(&[first, second]);
    let begun = three.wait("запуск", Told::read);
    assert!((height..24).contains(&begun.money.0), "{begun:?}");
    let told = three.wait_state(Phase::Ready, 7, 24);
    told.is_at(&book);
    // Переводы прошли: деньги не только в блоках, но и в состоянии.
    let accounts = book.money.last().accounts().values();
    let mut free: Vec<_> = accounts
        .map(|account| account.balances.free.units())
        .collect();
    free.sort();
    assert_eq!(free, [100_000 - 24, 100_000 + 24]);
}

/// Молчащий пир назвал высшую голову, но не дал ни части, ни головы реестра. Проверка блока длится 5 с.
#[test]
fn a_silent_peer_and_a_slow_block_hold_nobody() {
    let sea = Sea::new();
    let (book, more) = (sea.book(0, 2), sea.book(0, 0));
    let mut long = book.clone();
    // Голова на одну выше: первым спросят того, кто её назвал.
    long.money = book.money.extended(&sea.genesis, 1);
    let silent = Actor::new(&sea.genesis, ACTORS[0], move |asked| match asked {
        Method::AskHead(of) if of.committee == label(MONEY) => long.answer(asked),
        _ => None,
    });
    let honest = book.clone();
    let friend = Actor::new(&sea.genesis, ACTORS[1], move |asked| {
        // Второй отвечает о голове позже молчащего.
        thread::sleep(Duration::from_millis(500));
        honest.answer(asked)
    });
    let mut setup = sea.setup(NODES[0]);
    setup.slow = 5_000;
    let mut process = setup.run(&[silent.address(), friend.address()]);
    let told = process.wait_state(Phase::Ready, 0, 0);
    let ready = Instant::now();
    told.is_at(&more);
    process.wait("обе части", |line| {
        Told::read(line).filter(|told| told.money.0 == 2)
    });
    let (asked, again) = (silent.asked(1).unwrap(), friend.asked(1).unwrap());
    let waited = again - asked;
    let (least, most) = (Duration::from_secs(29), Duration::from_secs(31));
    assert!((least..most).contains(&waited), "{waited:?}");
    // Опрос начали до запроса части, кончился он за тот же срок.
    assert!(ready - asked < most, "{:?}", ready - asked);
    assert_eq!(silent.gone.load(Ordering::Relaxed), 0);
    assert!(process.longest() < 900, "{}", process.longest());
}

/// Ждать не дольше 15 с: у каждого ожидания теста есть срок.
fn until<T>(what: &str, mut found: impl FnMut() -> Option<T>) -> T {
    let end = deadline(Duration::from_secs(15));
    loop {
        if let Some(found) = found() {
            return found;
        }
        assert!(Instant::now() < end, "{what}");
        thread::sleep(Duration::from_millis(5));
    }
}

/// Пир не дал часть и бросил сеанс: её сразу просят у другого, а ему звонят ещё раз.
#[test]
fn a_lost_peer_is_called_again() {
    let sea = Sea::new();
    let book = sea.book(1, 2);
    let mut long = book.clone();
    // Голова на одну выше: первым спросят того, кто её назвал.
    long.money = book.money.extended(&sea.genesis, 1);
    let lost = Actor::new(&sea.genesis, ACTORS[0], move |asked| match asked {
        Method::AskHead(_) => long.answer(asked),
        _ => None,
    });
    let honest = book.clone();
    let friend = Actor::new(&sea.genesis, ACTORS[1], move |asked| {
        thread::sleep(Duration::from_millis(500));
        honest.answer(asked)
    });
    let _process = sea.setup(NODES[0]).run(&[lost.address(), friend.address()]);
    // Без потери сеанса другого спросили бы через 30 с.
    until("часть не просят", || lost.asked(1));
    assert!(friend.asked(1).is_none());
    lost.hangs_up.store(true, Ordering::Relaxed);
    until("другого не спросили", || friend.asked(1));
    until("не позвонили", || {
        (lost.opened.load(Ordering::Relaxed) == 2).then_some(())
    });
}

/// Гости молчат до рукопожатия или держат много сеансов: свои звонки узла проходят, лишних он не берёт.
#[test]
fn guests_leave_room() {
    let sea = Sea::new();
    let honest = sea.book(0, 0);
    let friend = Actor::new(&sea.genesis, ACTORS[0], move |asked| honest.answer(asked));
    let mut process = sea.setup(NODES[0]).start();
    let to = home(process.setup.port);
    // Узел ещё не принимает, поэтому все они придут раньше его звонка.
    let silent = [(); 24].map(|()| TcpStream::connect(to).unwrap());
    process.call(&[friend.address()]);
    let called = Instant::now();
    process.wait_state(Phase::Ready, 0, 0);
    // Срок открытия 10 с: раньше места сами не освободились бы.
    assert!(called.elapsed() < Duration::from_secs(8));
    drop(silent);
    drop(process);

    let process = sea.setup(NODES[1]).run(&[]);
    let net = net::Node::new(
        genesis_id(&sea.genesis),
        label("TESTNET"),
        &private(ACTORS[1]),
    );
    let net = net.unwrap();
    let key = expected(&sea.genesis, process.setup.seed);
    let call = || net.connect(home(process.setup.port), &mut Some(key.clone()));
    let mut guests: Vec<_> = (0..24).map(|_| call().unwrap()).collect();
    assert!(call().is_err(), "лишний сеанс открыт");
    // Место ушедшего свободно.
    drop(guests.pop());
    until("место не освободилось", || call().ok());
}

/// Неверная часть и неверное подтверждение: пир закрыт, часть дал другой. Закрытому не звонят.
/// Второй держит два сеанса одним ключом, третий уходит раньше, чем его часть проверили.
#[test]
fn a_lying_peer_is_closed() {
    let sea = Sea::new();
    let book = sea.book(1, 3);
    for (case, seed) in NODES.into_iter().enumerate() {
        let mut long = book.clone();
        long.money = book.money.extended(&sea.genesis, 1);
        // Неверные блоки готовы заранее.
        let bad = long.money.blocks.iter().map(|decided| {
            let mut decided = (**decided).clone();
            if case != 1 {
                // Подтверждение верно, а блок не исполняется.
                let mut block = (*decided.block).clone();
                block.header.root = [7; 32];
                return decide(&Valid::new(block).unwrap());
            }
            let signed = decided.certificate.signatures.as_slice()[0].clone();
            let signatures = format::List::new(vec![signed]).unwrap();
            decided.certificate.signatures = Valid::new(signatures).unwrap();
            Valid::new(decided).unwrap()
        });
        let bad: Vec<_> = bad.collect();
        let lies = AtomicU64::new(0);
        let liar = Actor::new(&sea.genesis, ACTORS[0], move |asked| match asked {
            Method::AskHistory(of) if of.committee == label(MONEY) => {
                // Второй сеанс сам ничего не нарушает: он только молчит.
                if lies.fetch_add(1, Ordering::Relaxed) > 0 {
                    return None;
                }
                thread::sleep(Duration::from_millis(100));
                let decided = Box::new(bad[of.height.get() as usize - 1].clone());
                Some(Method::History(History::Block(decided)))
            }
            _ => long.answer(asked),
        });
        let honest = book.clone();
        let friend = Actor::new(&sea.genesis, ACTORS[1], move |asked| {
            let is_part = matches!(asked, Method::AskHistory(_));
            // Часть от него не отменит проверку части лжеца.
            let wait = if case == 2 && is_part { 1_500 } else { 100 };
            thread::sleep(Duration::from_millis(wait));
            honest.answer(asked)
        });
        let mut setup = sea.setup(seed);
        setup.slow = if case == 2 { 500 } else { 0 };
        let mut peers = vec![liar.address(), friend.address()];
        if case == 1 {
            peers.insert(0, liar.address());
        }
        let mut process = setup.run(&peers);
        if case == 2 {
            process.wait("часть лжеца", |line| {
                Told::read(line).filter(|told| told.registry.0 == 0)
            });
            until("часть не просят", || liar.asked(1));
            thread::sleep(Duration::from_millis(300));
            liar.hangs_up.store(true, Ordering::Relaxed);
        }
        process.wait_state(Phase::Ready, 1, 3).is_at(&book);
        assert!(liar.asked(1).is_some(), "лжеца не спросили");
        // Пауза повтора — 1 с, пауза после нарушения — 10 мин.
        thread::sleep(Duration::from_secs(3));
        let count = |count: &AtomicU64| count.load(Ordering::Relaxed);
        let (opened, gone) = [(1, 1), (2, 2), (1, 0)][case];
        assert_eq!((count(&liar.opened), count(&liar.gone)), (opened, gone));
        assert_eq!((count(&friend.opened), count(&friend.gone)), (1, 0));
    }
}

/// Другой подтверждённый блок проверенной высоты: пир назвал его головой или дал более длинную ветку.
#[test]
fn a_conflict_stops_the_node_for_good() {
    let sea = Sea::new();
    let book = sea.book(1, 3);
    for (case, longer) in [0, 2].into_iter().enumerate() {
        let honest = book.clone();
        let friend = Actor::new(&sea.genesis, ACTORS[0], move |asked| honest.answer(asked));
        let mut foreign = book.clone();
        foreign.money = book.money.fork(&sea.genesis, 1, 2 + longer);
        let theirs = foreign.money.blocks[2].clone();
        let liar = Actor::new(&sea.genesis, ACTORS[1], move |asked| foreign.answer(asked));
        let mut setup = sea.setup(NODES[case]);
        setup.folder = sea.folder.0.join(format!("conflict-{case}"));
        // Сначала своя история, потом чужая.
        let mut process = setup.run(&[friend.address()]);
        process.wait_state(Phase::Ready, 1, 3);
        let setup = process.kill();
        let both = [friend.address(), liar.address()];
        // Третий начнёт рукопожатие, когда узел уже остановлен.
        let (late, port) = listen(0);
        let mut process = setup.run(&[both[0], both[1], (port, ACTORS[2])]);
        late.set_nonblocking(true).unwrap();
        let (socket, from) = until("третьему не позвонили", || {
            late.accept().ok()
        });
        assert_eq!(from.ip(), HOME);
        let told = process.wait_state(Phase::Stopped, 1, 3);
        let net = net::Node::new(
            genesis_id(&sea.genesis),
            label("TESTNET"),
            &private(ACTORS[2]),
        );
        // Открыть сеанс узел успел, но не оставил.
        let session = net.unwrap().accept(socket).unwrap().start().unwrap();
        let end = deadline(Duration::from_secs(5));
        while let Ok(None) = session.receive(Duration::from_millis(50)) {
            assert!(Instant::now() < end, "остановленный узел держит сеанс");
        }
        told.is_at(&book);
        let pair = [&book.money.blocks[2], &theirs].map(|decided| hex(&id(decided)));
        assert_eq!(told.pair, pair);
        let setup = process.kill();

        // Тот же каталог после SIGKILL: остановлен, причина та же, сеансов нет.
        let opened = || friend.opened.load(Ordering::Relaxed) + liar.opened.load(Ordering::Relaxed);
        let before = opened();
        let mut process = setup.run(&both);
        assert_eq!(process.wait("запуск", Told::read), told);
        let own = net::Node::new(
            genesis_id(&sea.genesis),
            label("TESTNET"),
            &private(ACTORS[0]),
        );
        let to = home(process.setup.port);
        let mut known = Some(expected(&sea.genesis, process.setup.seed));
        assert!(own.unwrap().connect(to, &mut known).is_err());
        thread::sleep(Duration::from_secs(2));
        assert_eq!(opened(), before);
        let mut setup = process.kill();

        // «Продолжить» отклонено, журналы не изменились.
        let before = journals(&setup.folder);
        setup.role = "продолжить";
        let mut process = setup.run(&[]);
        let why = process.wait("отказ", |line| {
            line.strip_prefix("отказ ").map(str::to_owned)
        });
        assert!(why.contains("остановлен противоречием"), "{why}");
        assert_eq!(process.child.wait().unwrap().code(), Some(2));
        assert_eq!(journals(&setup.folder), before);
    }
}

/// Байты всех файлов каталога, кроме заготовок следующей части.
fn journals(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut all = BTreeMap::new();
    for journal in std::fs::read_dir(folder).unwrap() {
        for file in std::fs::read_dir(journal.unwrap().path()).unwrap() {
            let path = file.unwrap().path();
            if !path.ends_with("part.tmp") {
                all.insert(path.clone(), std::fs::read(path).unwrap());
            }
        }
    }
    assert!(all.len() > 6);
    all
}

/// Процесс убит, пока создавал журналы. Следующий запуск начинает заново и работает.
#[test]
fn a_kill_during_the_first_start_leaves_no_trap() {
    let sea = Sea::new();
    let book = sea.book(1, 2);
    let honest = book.clone();
    let actor = Actor::new(&sea.genesis, ACTORS[0], move |asked| honest.answer(asked));
    for attempt in 0..50 {
        let mut setup = sea.setup(NODES[0]);
        setup.folder = sea.folder.0.join(format!("born-{attempt}"));
        let rest = sea.folder.0.join(format!("born-{attempt}.new"));
        let process = setup.run(&[actor.address()]);
        let end = deadline(TERM / 4);
        while !rest.join("trust").exists() && !setup.folder.exists() {
            assert!(Instant::now() < end, "каталог не появился");
        }
        let setup = process.kill();
        // Успел переименовать — пробуют ещё раз.
        if setup.folder.exists() {
            continue;
        }
        assert!(rest.exists());
        let mut process = setup.run(&[actor.address()]);
        process.wait_state(Phase::Ready, 1, 2).is_at(&book);
        assert!(!rest.exists());
        return;
    }
    panic!("убить посреди создания не вышло");
}

/// Затравки узлов, голосов и клиентов не пересекаются, а в коде пакета нет ключей и чужих адресов.
#[test]
fn the_security_conditions_hold() {
    let votes = VOTES.iter().flat_map(|(_, first)| *first..first + 4);
    let nodes = world::NODES..world::NODES + 8;
    let mut seeds = BTreeSet::new();
    assert!(
        votes
            .chain(nodes.clone())
            .chain(CLIENTS)
            .chain(SESSIONS..SESSIONS + 6)
            .chain(ANSWERS..ANSWERS + 6)
            .all(|seed| seeds.insert(seed))
    );
    assert!(NODES.iter().chain(&ACTORS).all(|seed| nodes.contains(seed)));
    // Какие файлы есть в `src`: новый сверяют и вносят сюда.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let (mut found, mut folders) = (BTreeSet::new(), vec![root.join("src")]);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let name = path.strip_prefix(root).unwrap().to_str().unwrap();
                found.insert(name.to_owned());
            }
        }
    }
    let node = ["lib", "answers", "answers/sources", "files", "machine"];
    let node = node.map(|name| format!("src/{name}.rs"));
    let tests = [
        "src/tests.rs",
        "src/tests/sources.rs",
        "src/machine/tests.rs",
    ];
    let tests = tests.map(str::to_owned);
    assert_eq!(found, node.iter().chain(&tests).cloned().collect());

    let read = |name: &str| std::fs::read_to_string(root.join(name)).unwrap();
    let has_none = |name: &str, words: &[&str]| {
        for word in words {
            assert!(!read(name).contains(word), "{name}: {word}");
        }
    };
    let count = |word: &str| -> usize {
        let counts = node.iter().map(|name| read(name).matches(word).count());
        counts.sum()
    };
    // Тестовых модулей три и один счётчик для теста, в программу узла они не входят.
    let world = "#[cfg(test)]\n#[path = \"../tests/world/mod.rs\"]\nmod world;";
    assert!(read("src/lib.rs").contains(world));
    for name in ["src/lib.rs", "src/machine.rs"] {
        assert!(read(name).contains("#[cfg(test)]\nmod tests;"), "{name}");
    }
    assert_eq!((count("cfg(test)"), count("#[path")), (4, 1));
    for name in &node {
        has_none(
            name,
            &[
                "from_seed",
                "permit",
                "0.0.0.0",
                "[::]",
                "127.",
                "ToSocketAddrs",
                "votes",
                "include",
                "cfg_attr",
                "UdpSocket",
                "UNSPECIFIED",
                "Ipv4Addr",
                "localhost",
            ],
        );
    }
    for name in tests
        .iter()
        .map(String::as_str)
        .chain(["tests/world/mod.rs"])
    {
        has_none(
            name,
            &[
                "TcpStream",
                "connect(",
                "turn(",
                "dial(",
                "greet(",
                "start(",
                "::turn",
                "::dial",
                "::greet",
                "::start",
                "UdpSocket",
                "UNSPECIFIED",
                "Ipv4Addr",
                "localhost",
                "cfg_attr",
                "Command",
                "0.0.0.0",
                "[::]",
                "include",
                "#[path",
            ],
        );
        let is_here = name == "src/machine/tests.rs";
        assert_eq!(read(name).matches("127.").count(), is_here.into(), "{name}");
    }
    has_none(
        "tests/three/sources.rs",
        &[
            "TcpStream",
            "connect(",
            "UdpSocket",
            "UNSPECIFIED",
            "Ipv4Addr",
            "localhost",
            "cfg_attr",
            "Command",
            "127.",
            "0.0.0.0",
            "[::]",
            "include",
            "#[path",
            "permit",
            "from_seed",
            "VOTES",
            "certificate(",
            "decide(",
        ],
    );
}
