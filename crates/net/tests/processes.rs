//! Два процесса на одной машине. Адрес только 127.0.0.1, ключи TEST: решение ответственного за безопасность
//! в records/reports/2026-12-31-orvion-x09.22.md#first-contact.

use aws_lc_rs::signature::{ML_DSA_65_SIGNING, PqdsaKeyPair};
use net::{Closed, Node, Session};
use std::io::{BufRead, BufReader, Read};
use std::net::{SocketAddr, TcpListener};
use std::process::{Child, Command, Stdio};
use types::Label;

const ROLE: &str = "ORVION_NET_TEST_CHAIN";
const CHAIN: &str = "ORVION_TEST";

fn node(chain: &str, seed: u8) -> Node {
    let pair = PqdsaKeyPair::from_seed(&ML_DSA_65_SIGNING, &[seed; 32]).unwrap();
    let key = pair.to_pkcs8v1().unwrap();
    Node::new([7; 32], Label::new(chain).unwrap(), key.as_ref()).unwrap()
}

/// Второй процесс: слушает, называет порт, отвечает на сообщения до обрыва и печатает, чем кончил.
#[test]
fn peer_process() {
    let Ok(chain) = std::env::var(ROLE) else {
        return;
    };
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    println!("\nпорт {}", listener.local_addr().unwrap().port());
    let serve = || -> Result<(), Closed> {
        let mut session = node(&chain, 2).accept(listener.accept().unwrap().0)?;
        loop {
            let (class, message) = session.receive()?;
            session.send(class, &message)?;
        }
    };
    println!("\nконец: {}", serve().unwrap_err());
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
        let port = loop {
            let mut line = String::new();
            assert_ne!(output.read_line(&mut line).unwrap(), 0, "порта нет");
            if let Some(port) = line.trim().strip_prefix("порт ") {
                break port.parse().unwrap();
            }
        };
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

fn echo(session: &mut Session, text: &[u8]) {
    let class = format::net::Class::Consensus;
    session.send(class, text).unwrap();
    assert_eq!(session.receive().unwrap(), (class, text.to_vec()));
}

#[test]
fn two_processes_open_one_network_only() {
    let own = node(CHAIN, 1);
    let friend = Peer::start(CHAIN);
    let mut known = None;
    let mut session = own.connect(friend.address, &mut known).unwrap();
    assert_ne!(friend.child.id(), std::process::id());
    assert_eq!(known, Some(node(CHAIN, 2).key()));
    echo(&mut session, b"before");

    let foreign = Peer::start("ANOTHER_TEST");
    let mut stranger = None;
    let refused = own.connect(foreign.address, &mut stranger).err();
    assert_eq!((refused, stranger), (Some(Closed::OtherNetwork), None));
    assert_eq!(foreign.end(), "другая сеть");

    echo(&mut session, &vec![9; 100_000]);
    drop(session);
    assert_eq!(friend.end(), "обрыв");
}
