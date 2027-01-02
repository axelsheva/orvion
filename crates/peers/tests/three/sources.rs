//! Источники точки и времени — отдельные процессы. Решение ответственного за безопасность:
//! records/reports/2027-01-02-orvion-x09.98.md#security. Номера N — из docs/d3/a07-examples.md, эпоха — час.

use super::*;
use format::net::{AskSource, CheckpointAnswer, CheckpointFound, CheckpointProof, SourceQuestion};
use node::Source;

type Point = Valid<CheckpointProof>;

/// Что говорит источник: `часы последняя ветка стоит`. Прочерк — ответа нет.
/// `ветка` — с какой точки ряд чужой; 200 — ряд честный, как у пиров теста.
fn say(genesis: &Valid<Genesis>, line: &str) -> Say {
    let words: Vec<_> = line.split_whitespace().collect();
    let [time, last, from, halted] = words[..] else {
        panic!("слова источника: {line}")
    };
    let mut say = Say::new("", time.parse().unwrap());
    if let Ok(last) = last.parse() {
        // Источников и перемен слов в процессе единицы.
        let row = Row::new(genesis, last, from.parse().unwrap(), 1);
        say = say.knows(Box::leak(Box::new(row)), last);
    }
    match halted.parse() {
        Ok(hour) => say.halted(hour),
        Err(_) => say,
    }
}

/// Процесс источника. Первая строка stdin — ключ ответов и слова, следующие меняют слова.
pub fn process(genesis: &Valid<Genesis>, session: u8) {
    let mut lines = std::io::stdin().lines().map_while(Result::ok);
    let first = lines.next().unwrap();
    let (answers, words) = first.split_once(' ').unwrap();
    let answers: u8 = answers.parse().unwrap();
    let word = Arc::new(Mutex::new(say(genesis, words)));
    let (said, known, begun) = (word.clone(), genesis.clone(), Instant::now());
    let actor = Actor::new(genesis, session, move |asked| {
        let asked = match asked {
            Method::AskSource(asked) => asked,
            // Точки даёт пир. Молчание держало бы узел до срока ответа.
            _ => return Some(Method::Checkpoint(CheckpointAnswer::Absent(Nothing {}))),
        };
        let now = begun.elapsed().as_millis() as u64;
        let answer = said.lock().unwrap().answer(LAUNCH, &asked.question, now);
        Some(match answer {
            Some(answer) => signed(&known, answers, asked, answer),
            None => Method::Overload(Nothing {}),
        })
    });
    println!("\nпорт {}", actor.port);
    for line in lines {
        *word.lock().unwrap() = say(genesis, &line);
    }
    std::process::exit(0);
}

fn signed(
    genesis: &Valid<Genesis>,
    seed: u8,
    asked: &AskSource,
    answer: format::net::SourceAnswer,
) -> Method {
    let answer = reply(genesis, seed, asked.nonce, asked.question.clone(), answer);
    Method::SourceAnswer(Box::new(answer))
}

/// Список источников узла: оператор и открытые ключи из файла, порты из строки stdin `место=порт`.
pub fn read(file: &Path, line: &str) -> Vec<SourceAt> {
    let Ok(text) = std::fs::read_to_string(file) else {
        return Vec::new();
    };
    let ports: BTreeMap<usize, u16> = line
        .split_whitespace()
        .filter_map(|word| word.split_once('='))
        .map(|(who, port)| (who.parse().unwrap(), port.parse().unwrap()))
        .collect();
    let key = |hex: &str| -> PublicKey {
        let bytes = (0..hex.len()).step_by(2);
        let bytes: Vec<_> = bytes
            .map(|at| u8::from_str_radix(&hex[at..at + 2], 16).unwrap())
            .collect();
        bytes.try_into().unwrap()
    };
    let sources = text.lines().enumerate().map(|(who, line)| {
        let words: Vec<_> = line.split('\t').collect();
        let at = home(ports[&who]);
        assert_eq!(at.ip(), HOME);
        SourceAt {
            source: Source {
                operator: words[0].into(),
                key: key(words[1]),
            },
            at,
            session: key(words[2]),
        }
    });
    sources.collect()
}

/// Оператор, место затравок и порт источника.
type Known = (&'static str, u8, u16);

/// Файл со списком для узлов, которых запустят после него.
fn list(sea: &Sea, sources: &[Known]) {
    let lines = sources.iter().map(|(operator, seed, _)| {
        let (answers, session) = (public(ANSWERS + seed), public(SESSIONS + seed));
        format!("{operator}\t{}\t{}\n", hex(&answers[..]), hex(&session[..]))
    });
    std::fs::write(sea.folder.0.join("sources.txt"), lines.collect::<String>()).unwrap();
}

/// Запустить источники с этими словами и записать их в список.
fn sources(sea: &Sea, all: &[(&'static str, &str)]) -> Vec<(Process, Known)> {
    let start = |(at, (operator, words)): (usize, &(&'static str, &str))| {
        let seed = at as u8;
        let setup = Setup {
            folder: sea.folder.0.join(format!("source-{seed}")),
            role: "источник",
            seed: SESSIONS + seed,
            port: 0,
            time: 0,
            slow: 0,
        };
        let process = setup.start_with(&format!("{} {words}\n", ANSWERS + seed));
        let port = process.setup.port;
        (process, (*operator, seed, port))
    };
    let all: Vec<_> = all.iter().enumerate().map(start).collect();
    let known: Vec<_> = all.iter().map(|(_, known)| *known).collect();
    list(sea, &known);
    all
}

impl Setup {
    fn run_with(&self, peers: &[(u16, u8)], sources: &[Known]) -> Process {
        let mut process = self.start();
        let peers = peers.iter().map(|(port, seed)| format!("{port}:{seed} "));
        let sources = sources.iter().enumerate();
        let sources = sources.map(|(who, (.., port))| format!("{who}={port} "));
        let line: String = peers.chain(sources).collect();
        process.write(&format!("{line}\n"));
        process
    }
}

fn ports(sources: &[(Process, Known)]) -> Vec<Known> {
    sources.iter().map(|(_, known)| *known).collect()
}

/// Пир без истории: говорит «начало» и даёт эти точки по номеру.
fn giver(sea: &Sea, seed: u8, points: Vec<(u64, Point)>) -> Actor {
    let empty = sea.book(0, 0);
    Actor::new(&sea.genesis, seed, move |asked| match asked {
        Method::AskCheckpoint(asked) => {
            let point = points
                .iter()
                .find(|(number, _)| *number == asked.number.get());
            Some(Method::Checkpoint(match point {
                Some((_, proof)) => CheckpointAnswer::Found(Box::new(CheckpointFound {
                    proof: proof.clone(),
                })),
                None => CheckpointAnswer::Absent(Nothing {}),
            }))
        }
        _ => empty.answer(asked),
    })
}

fn points(row: &Row, numbers: impl IntoIterator<Item = u64>) -> Vec<(u64, Point)> {
    numbers
        .into_iter()
        .map(|number| (number, row.point(number)))
        .collect()
}

fn asked_points(actor: &Actor) -> Vec<u64> {
    let heard = actor.heard.lock().unwrap();
    let points = heard.iter().filter(|(_, what, _)| what == "POINT");
    points.map(|(.., number)| *number).collect()
}

impl Process {
    fn wait_told(&mut self, what: &str) {
        self.wait(what, |line| {
            (line.starts_with("сказано ") && line.contains(what)).then_some(())
        });
    }

    /// Точку процесс печатает раньше состояния.
    fn wait_point(&mut self, row: &Row, number: u64) {
        let point = format!("точка {number} {}", hex(&row.ids[number as usize]));
        self.wait(&point, |line| (line == point).then_some(()));
    }
}

/// N02 · а, б и в.
#[test]
fn two_source_processes_let_a_new_node_in() {
    let sea = Sea::new();
    let (own, other) = (
        Row::new(&sea.genesis, 199, 200, 1),
        Row::new(&sea.genesis, 199, 199, 1),
    );
    let first = giver(&sea, ACTORS[0], points(&own, [199]));
    let second = giver(&sea, ACTORS[1], points(&other, [199]));
    let peers = [first.address(), second.address()];

    let one = sources(&sea, &[("А", "200 199 200 -"), ("Б", "200 - 0 -")]);
    let mut process = sea.setup(NODES[0]).run_with(&peers, &ports(&one));
    process.wait_told("точки недостаточно, FewSources");
    drop((process, one));

    let two = sources(&sea, &[("А", "200 199 200 -"), ("Б", "200 199 200 -")]);
    let mut process = sea.setup(NODES[1]).run_with(&peers, &ports(&two));
    process.wait_point(&own, 199);
    process.wait_state(Phase::CatchingUp, 0, 0);
    drop((process, two));

    let words = ["200 199 200 -", "200 199 200 -", "200 199 199 -"];
    let three = sources(&sea, &[("А", words[0]), ("Б", words[1]), ("В", words[2])]);
    let mut process = sea.setup(NODES[2]).run_with(&peers, &ports(&three));
    let told = process.wait_state(Phase::Stopped, 0, 0);
    let mut both = [hex(&own.ids[199]), hex(&other.ids[199])];
    both.sort();
    let mut pair = told.pair;
    pair.sort();
    assert_eq!(pair, both);
}

/// N04 · а, б и к: свою точку узел получил прошлым запуском.
#[test]
fn a_node_returns_with_the_point_it_saved() {
    let sea = Sea::new();
    let (own, other) = (
        Row::new(&sea.genesis, 110, 200, 1),
        Row::new(&sea.genesis, 110, 100, 1),
    );
    let friend = giver(&sea, ACTORS[0], points(&own, [100]));
    let mut setup = sea.setup(NODES[0]);
    let run = |setup: &Setup, peer: &Actor, words: &str| {
        let both = sources(&sea, &[("А", words), ("Б", words)]);
        let process = setup.run_with(&[peer.address()], &ports(&both));
        (process, both)
    };
    let (mut process, both) = run(&setup, &friend, "100.5 100 200 -");
    process.wait_state(Phase::CatchingUp, 0, 0);
    setup = process.kill();
    // Тем же ключом ответят новые источники.
    drop(both);
    setup.port = 0;
    assert_eq!(asked_points(&friend), [100]);

    let (mut process, both) = run(&setup, &friend, "109 100 200 -");
    process.wait_point(&own, 100);
    process.wait_state(Phase::CatchingUp, 0, 0);
    assert_eq!(asked_points(&friend), [100], "своей точки хватило");
    setup = process.kill();
    drop(both);
    setup.port = 0;

    let (mut process, both) = run(&setup, &friend, "111 - 0 -");
    process.wait_told("точки недостаточно, FewSources");
    setup = process.kill();
    drop(both);
    setup.port = 0;

    // Своя точка P@100 есть, а источники и пир ведут от Q@110 к другой.
    let liar = giver(&sea, ACTORS[1], points(&other, 101..=110));
    let (mut process, _both) = run(&setup, &liar, "111 110 100 -");
    let told = process.wait_state(Phase::Stopped, 0, 0);
    assert_eq!(told.pair, [&own, &other].map(|row| hex(&row.ids[100])));
}

/// N06 · а–в одним процессом узла. Пир без истории есть всё время.
#[test]
fn a_halted_network_waits_for_two_operators() {
    let sea = Sea::new();
    let peer = giver(&sea, ACTORS[0], Vec::new());
    // Окно — 10 часов, источники называют время за 30 с до его конца.
    let words = "9.991667 0 1 -";
    let mut both = sources(&sea, &[("А", words), ("Б", words)]);
    let mut process = sea
        .setup(NODES[0])
        .run_with(&[peer.address()], &ports(&both));
    process.wait_state(Phase::Ready, 0, 0);
    process.wait_state(Phase::Checking, 0, 0);
    process.wait_told("точки недостаточно, Stale");
    for (source, _) in &mut both {
        source.write("10.1 0 1 10\n");
    }
    process.wait_state(Phase::Ready, 0, 0);
    assert!(asked_points(&peer).is_empty(), "байтов genesis не просят");
}

/// N06 · а, N20 · 4 и 5.
#[test]
fn a_young_network_depends_on_its_age_and_point() {
    let sea = Sea::new();
    let row = Row::new(&sea.genesis, 12, 200, 1);
    let peer = giver(&sea, ACTORS[0], points(&row, [12]));
    let peers = [peer.address()];
    let run = |seed: u8, words: &str| {
        let both = sources(&sea, &[("А", words), ("Б", words)]);
        (sea.setup(seed).run_with(&peers, &ports(&both)), both)
    };
    // N06 · а: возраст 5.
    let (mut process, both) = run(NODES[0], "5 0 1 -");
    process.wait_state(Phase::Ready, 0, 0);
    drop((process, both));
    // N20 · 5: возраст genesis 11, о стоящей сети не заявляли.
    let (mut process, both) = run(NODES[1], "11 0 1 -");
    process.wait_told("точки недостаточно, Stale");
    drop((process, both));
    // N20 · 4: точка называет высоту реестра, поэтому «начало» голову не доказывает.
    let (mut process, _both) = run(NODES[2], "13 12 20 -");
    process.wait_state(Phase::CatchingUp, 0, 0);
    process.wait_told("SeekPeers");
    assert!(!process.text.contains("узел Ready"), "{}", process.text);
}

/// Один оператор с двумя ключами и пиры основания не дают. Неверный список запуск останавливает.
#[test]
fn sources_are_independent_operators() {
    let sea = Sea::new();
    let row = Row::new(&sea.genesis, 199, 200, 1);
    let peer = giver(&sea, ACTORS[0], points(&row, [199]));
    let peers = [peer.address()];
    let words = "200 199 200 -";
    let same = sources(&sea, &[("А", words), ("А", words), ("Б", "200 - 0 -")]);
    let mut process = sea.setup(NODES[0]).run_with(&peers, &ports(&same));
    process.wait_told("точки недостаточно, FewSources");
    drop(process);

    // Источников точки нет, есть только пир и точка у него.
    list(&sea, &ports(&same)[2..]);
    let mut process = sea.setup(NODES[1]).run_with(&peers, &ports(&same)[2..]);
    process.wait_told("время не подтверждено, FewSources");
    drop(process);

    let (a, b) = (ports(&same)[0], ports(&same)[2]);
    let asked = peer.opened.load(Ordering::Relaxed);
    for bad in [vec![a, ("Б", a.1, b.2)], vec![a, (" ", b.1, b.2)]] {
        list(&sea, &bad);
        let setup = sea.setup(NODES[2]);
        let mut process = setup.run_with(&peers, &bad);
        process.wait("отказ", |line| {
            line.starts_with("отказ Setup").then_some(())
        });
        assert_eq!(process.child.wait().unwrap().code(), Some(3));
        assert!(!setup.folder.exists(), "каталог создан");
    }
    assert_eq!(peer.opened.load(Ordering::Relaxed), asked);
}

/// Третий источник и первый пир враждебны: их ответы отброшены, узел работает.
#[test]
fn a_hostile_source_and_a_hostile_peer_change_nothing() {
    let sea = Sea::new();
    let (own, other) = (
        Row::new(&sea.genesis, 199, 200, 1),
        Row::new(&sea.genesis, 199, 199, 1),
    );
    let words = "200 199 200 -";
    for (case, seed) in NODES.into_iter().enumerate() {
        let known = sea.genesis.clone();
        let liar = Actor::new(&sea.genesis, SESSIONS + 2, move |asked| {
            let Method::AskSource(asked) = asked else {
                return Some(Method::Checkpoint(CheckpointAnswer::Absent(Nothing {})));
            };
            let mut asked = asked.clone();
            let say = Say::new("", 300.0);
            let time = SourceQuestion::Time(Nothing {});
            let answer = say.answer(LAUNCH, &time, 0).unwrap();
            let mut seed = ANSWERS + 2;
            match case {
                0 => asked.nonce = [7; 32],
                1 => seed = ANSWERS,
                _ => asked.question = SourceQuestion::Latest(Nothing {}),
            }
            Some(signed(&known, seed, &asked, answer))
        });
        // На номер 199 — точка чужой ветки, точка с другим номером или верная, но без двух подписей.
        let bad = match case {
            0 => other.point(199),
            1 => own.point(198),
            _ => {
                let mut proof = (*own.point(199)).clone();
                let source = &proof.confirmation.source;
                let mut source = (**source).clone();
                let one = source.certificate.signatures.as_slice()[0].clone();
                let one = format::List::new(vec![one]).unwrap();
                source.certificate.signatures = Valid::new(one).unwrap();
                proof.confirmation.source = Valid::new(source).unwrap();
                Valid::new(proof).unwrap()
            }
        };
        let hostile = giver(&sea, ACTORS[0], vec![(199, bad)]);
        let friend = giver(&sea, ACTORS[1], points(&own, [199]));
        let honest = sources(&sea, &[("А", words), ("Б", words)]);
        let mut all = ports(&honest);
        all.push(("В", 2, liar.port));
        list(&sea, &all);
        let peers = [hostile.address(), friend.address()];
        let mut process = sea.setup(seed).run_with(&peers, &all);
        process.wait_told("ответ источника неверен");
        process.wait_point(&own, 199);
        process.wait_state(Phase::CatchingUp, 0, 0);
        // Пауза повтора — 1 с, пауза после нарушения — 10 мин.
        thread::sleep(Duration::from_secs(3));
        let count = |count: &AtomicU64| count.load(Ordering::Relaxed);
        assert_eq!((count(&liar.opened), count(&liar.gone)), (1, 1));
        for peer in [&hostile, &friend] {
            assert_eq!((count(&peer.opened), count(&peer.gone)), (1, 0));
        }
    }
}

/// Ряд из трёх точек: негодное звено заменил другой пир, а узел посреди ряда убили.
#[test]
fn the_way_back_goes_on_after_a_kill() {
    let sea = Sea::new();
    let (own, other) = (
        Row::new(&sea.genesis, 101, 200, 1),
        Row::new(&sea.genesis, 101, 98, 1),
    );
    let start = giver(&sea, ACTORS[0], points(&own, [97]));
    let both = sources(&sea, &[("А", "97.5 97 200 -"), ("Б", "97.5 97 200 -")]);
    let mut process = sea
        .setup(NODES[0])
        .run_with(&[start.address()], &ports(&both));
    process.wait_point(&own, 97);
    let mut setup = process.kill();
    setup.port = 0;
    drop((start, both));

    // Своя точка 97 вышла из окна доверия, точка 101 — ещё нет.
    let words = "107.5 101 200 -";
    let both = sources(&sea, &[("А", words), ("Б", words)]);
    let liar = giver(&sea, ACTORS[0], points(&other, [100]));
    let friend = giver(&sea, ACTORS[1], points(&own, [101, 100, 99]));
    let peers = [liar.address(), friend.address()];
    let mut process = setup.run_with(&peers, &ports(&both));
    process.wait_told("не проверена");
    process.wait_told("звено 100 негодно");
    until("до точки 98 не дошли", || {
        asked_points(&friend).contains(&98).then_some(())
    });
    let mut setup = process.kill();
    setup.port = 0;
    drop(friend);

    let friend = giver(&sea, ACTORS[2], points(&own, 98..=101));
    let mut process = setup.run_with(&[friend.address()], &ports(&both));
    process.wait_told("связь со своей историей проверена");
    assert_eq!(asked_points(&friend), [100, 99, 98]);
}
