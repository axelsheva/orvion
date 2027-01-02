//! Два процесса на одной машине. Адрес только 127.0.0.1, ключи TEST: решение ответственного за безопасность
//! в records/reports/2026-12-31-orvion-x09.22.md#first-contact.

#[allow(dead_code)]
#[path = "../../format/src/json.rs"]
mod json;

use aws_lc_rs::signature::{ML_DSA_65_SIGNING, PqdsaKeyPair};
use format::hash;
use format::net::{Class, Data, Message, Method};
use json::Json;
use net::{Closed, Node, Outgoing, Running};
use std::io::{BufRead, BufReader, Read};
use std::net::{SocketAddr, TcpListener};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use types::Label;

const ROLE: &str = "ORVION_NET_TEST_CHAIN";
const CHAIN: &str = "ORVION_TEST";
/// Сколько голосов мерить. Помеху и обе роли ставит records/evidence/orvion-x09.95/voice.sh.
const VOICES: &str = "ORVION_NET_TEST_VOICES";

fn node(chain: &str, seed: u8) -> Node {
    let pair = PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, &[seed; 32]).unwrap();
    let key = pair.to_pkcs8v1().unwrap();
    Node::new([7; 32], Label::new(chain).unwrap(), key.as_ref()).unwrap()
}

/// По сообщению каждого класса из образцов. Ни одно не отвечает на вопрос.
fn messages() -> Vec<Message> {
    let file = Json::read(include_str!("../../../docs/d2/format-net-samples.json"));
    [
        (Class::Consensus, "К1 голос"),
        (Class::Settlement, "К2 подготовка"),
        (Class::Client, "К3 статус"),
        (Class::History, "К4 запрос истории"),
        (Class::Bulk, "К5 пересылаемые данные"),
        (Class::Address, "К6 запись адреса"),
    ]
    .map(|(class, name)| {
        Message::read(class, &file.at("образцы").at(name).at("hex").hex()).unwrap()
    })
    .into()
}

fn outgoing(method: Method, class: Class) -> Outgoing {
    Outgoing {
        class,
        method,
        reply_to: None,
        mark: 0,
        is_own_vote: false,
    }
}

/// Сколько сообщений каждого класса ждут от пира.
const ENOUGH: usize = 100;

/// Держать все очереди полными и брать всё, что пришло. `is_over` спрашивают после каждого круга.
fn talk(session: &Running, mut is_over: impl FnMut(&[usize; 6]) -> bool) -> Result<(), Closed> {
    let messages = messages();
    let mut got = [0; 6];
    while !is_over(&got) {
        for message in &messages {
            // У К1 место есть всегда: новый голос вытесняет старый.
            for _ in 0..64 {
                if !session
                    .put(outgoing(message.method().clone(), message.class()))
                    .unwrap()
                {
                    break;
                }
            }
        }
        while let Some(received) = session.receive(Duration::ZERO)? {
            got[received.message.class() as usize - 1] += 1;
        }
    }
    Ok(())
}

fn is_enough(got: &[usize; 6]) -> bool {
    got.iter().all(|count| *count >= ENOUGH)
}

/// Второй процесс: слушает, называет порт, обменивается до обрыва и печатает, чем кончил.
#[test]
fn peer_process() {
    let Ok(chain) = std::env::var(ROLE) else {
        return;
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    println!("\nпорт {}", listener.local_addr().unwrap().port());
    let serve = || -> Result<(), Closed> {
        let session = node(&chain, 2).accept(listener.accept().unwrap().0)?;
        let mut is_told = false;
        talk(&session.start()?, |got| {
            if !is_told && is_enough(got) {
                is_told = true;
                println!("\nхватит");
            }
            false
        })
    };
    println!("\nконец: {}", serve().unwrap_err());
}

/// Остаток первой строки с таким началом.
fn wait_line(output: &mut impl BufRead, start: &str) -> String {
    loop {
        let mut line = String::new();
        assert_ne!(output.read_line(&mut line).unwrap(), 0, "нет: {start}");
        if let Some(rest) = line.trim().strip_prefix(start) {
            return rest.to_owned();
        }
    }
}

struct Peer {
    child: Child,
    output: BufReader<std::process::ChildStdout>,
    address: SocketAddr,
}

impl Peer {
    fn start(chain: &str) -> Self {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "peer_process", "--nocapture"])
            .env(ROLE, chain)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut output = BufReader::new(child.stdout.take().unwrap());
        let port = wait_line(&mut output, "порт ").parse().unwrap();
        let address = SocketAddr::from(([127, 0, 0, 1], port));
        Self {
            child,
            output,
            address,
        }
    }

    /// Чем кончил второй процесс.
    fn end(mut self) -> String {
        let mut text = String::new();
        self.output.read_to_string(&mut text).unwrap();
        assert!(self.child.wait().unwrap().success(), "{text}");
        let end = text.lines().find_map(|line| line.strip_prefix("конец: "));
        end.expect("итог").to_owned()
    }
}

#[test]
fn two_processes_open_one_network_only() {
    let own = node(CHAIN, 1);
    let mut friend = Peer::start(CHAIN);
    let mut known = None;
    let session = own.connect(friend.address, &mut known).unwrap();
    assert_ne!(friend.child.id(), std::process::id());
    assert_eq!(known, Some(node(CHAIN, 2).key()));
    let session = session.start().unwrap();

    let foreign = Peer::start("ANOTHER_TEST");
    let mut stranger = None;
    let refused = own.connect(foreign.address, &mut stranger).err();
    assert_eq!((refused, stranger), (Some(Closed::OtherNetwork), None));
    assert_eq!(foreign.end(), "другая сеть");

    // Обе стороны держат очереди полными, пока каждая не получит своё.
    std::thread::scope(|threads| {
        let friend = threads.spawn(|| wait_line(&mut friend.output, "хватит"));
        let end = Instant::now() + Duration::from_secs(60);
        let is_over = |got: &[usize; 6]| {
            assert!(Instant::now() < end, "зависло: {got:?}");
            is_enough(got) && friend.is_finished()
        };
        talk(&session, is_over).unwrap();
        friend.join().unwrap();
    });
    drop(session);
    assert_eq!(friend.end(), "обрыв");
}

/// Сколько голос идёт от `put` до `receive` у пира. Голоса по одному, каждые 100 мс. Оба конца в одном
/// процессе: у них одни часы.
#[test]
fn voice_wait() {
    let Ok(count) = std::env::var(VOICES) else {
        return;
    };
    let count: usize = count.parse().unwrap();
    let mut messages = messages();
    let bulk = messages.swap_remove(4);
    let voice = messages.swap_remove(0);
    let Method::Relayed(mut bulk) = bulk.method().clone() else {
        panic!("К5: {bulk:?}");
    };
    bulk.data = Data::new(vec![7; 1_000_000]).unwrap();
    for is_full in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let accepted = std::thread::spawn(move || {
            let session = node(CHAIN, 2).accept(listener.accept().unwrap().0);
            session.unwrap().start().unwrap()
        });
        let own = node(CHAIN, 1).connect(address, &mut None).unwrap();
        let own = own.start().unwrap();
        let peer = accepted.join().unwrap();

        let start = Instant::now();
        let (mut sent, mut got, mut bulks) = (Vec::new(), Vec::new(), 0);
        while got.len() < count {
            while is_full
                && own
                    .put(outgoing(Method::Relayed(bulk.clone()), Class::Bulk))
                    .unwrap()
            {}
            // Первые 3 с связь разгоняется.
            let next = Duration::from_millis(3_000 + 100 * sent.len() as u64);
            if sent.len() < count && start.elapsed() >= next {
                sent.push(Instant::now());
                assert!(
                    own.put(outgoing(voice.method().clone(), Class::Consensus))
                        .unwrap()
                );
            }
            if let Some(received) = peer.receive(Duration::from_millis(10)).unwrap() {
                match received.message.class() {
                    Class::Consensus => got.push(Instant::now()),
                    _ => bulks += 1,
                }
            }
        }
        let mut waits: Vec<_> = got
            .iter()
            .zip(&sent)
            .map(|(got, sent)| *got - *sent)
            .collect();
        waits.sort();
        let at = |share: usize| waits[(count * share).div_ceil(1_000) - 1].as_millis();
        let late = waits
            .iter()
            .filter(|wait| **wait > Duration::from_millis(500));
        println!(
            "К5 {}: голосов {count}, p50 {} мс, p99 {} мс, наибольшее {} мс, дольше 0,5 с: {}, К5 {bulks} МБ за {} с",
            if is_full { "полна" } else { "пуста" },
            at(500),
            at(990),
            at(1_000),
            late.count(),
            start.elapsed().as_secs(),
        );
    }
}
