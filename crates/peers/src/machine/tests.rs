//! То, чего враждебный пир открытыми функциями `net` не покажет. Соединений здесь нет.

use super::*;
use crate::world::*;

const LAUNCH: u64 = 1_800_000_000_000;
const HERE: &str = "127.0.0.1:0";

/// Сообщение до конца открытия: строка 1 docs/d3/a07-network.md#receive.
#[test]
fn a_violation_while_opening_bans_the_key() {
    let folder = Folder::new();
    let genesis = genesis(LAUNCH);
    let keys = [1, 2].map(|at| {
        let key = public(NODES + at);
        let members = genesis.committees.as_slice().iter();
        let mut known = members
            .flat_map(|named| named.members.as_slice())
            .flat_map(|member| member.node_keys.as_slice());
        known.find(|known| ***known == *key).unwrap().clone()
    });
    let listener = TcpListener::bind(HERE).unwrap();
    let nowhere = listener.local_addr().unwrap();
    let config = Config {
        network: network(&genesis),
        follow: label(MONEY),
        key: private(NODES),
        listener,
        peers: keys.clone().map(|key| (nowhere, key)).to_vec(),
        sources: Vec::new(),
        clock: clock(LAUNCH),
        random: counter(),
        limit: Arc::new(|| Ok(())),
        genesis,
    };
    let mut machine = Machine::open(&folder.0.join("node"), config).unwrap();
    for (at, why) in [Closed::Early, Closed::Cut].into_iter().enumerate() {
        machine.addresses[at].dial = Dial::Busy(at as u64);
        machine.opened(at as u64, Err(why)).unwrap();
        assert!(matches!(machine.addresses[at].dial, Dial::Wait(_)));
    }
    // Обрыв — не нарушение.
    assert_eq!(machine.banned.keys().collect::<Vec<_>>(), [&keys[0]]);
}

fn source(operator: &str, answers: u8, session: u8, at: SocketAddr) -> SourceAt {
    SourceAt {
        source: Source {
            operator: operator.into(),
            key: public(ANSWERS + answers),
        },
        at,
        session: public(SESSIONS + session),
    }
}

/// Восемь исходящих: место источника пиры не займут, даже пока его сеанса нет.
#[test]
fn a_source_keeps_its_place() {
    let (folder, genesis) = (Folder::new(), genesis(LAUNCH));
    let listener = TcpListener::bind(HERE).unwrap();
    let at = listener.local_addr().unwrap();
    let config = Config {
        network: network(&genesis),
        follow: label(MONEY),
        key: private(NODES + 3),
        listener,
        peers: vec![(at, public(NODES + 1)); 9],
        sources: vec![source("А", 0, 0, at), source("Б", 1, 1, at)],
        clock: clock(LAUNCH),
        random: counter(),
        limit: Arc::new(|| Ok(())),
        genesis,
    };
    let mut machine = Machine::open(&folder.0.join("node"), config).unwrap();
    for peer in 2..8 {
        assert!(machine.has_place(peer), "{peer}");
        machine.addresses[peer].dial = Dial::Busy(peer as u64);
    }
    assert!(!machine.has_place(8));
    assert!(machine.has_place(0) && machine.has_place(1));
}

/// Неверный список источников: docs/d3/a07-network.md#source-session.
#[test]
fn a_wrong_list_of_sources_is_refused() {
    let at = TcpListener::bind(HERE).unwrap();
    let at = at.local_addr().unwrap();
    let all = |count: u8| {
        (0..count)
            .map(|who| source("А", who, who, at))
            .collect::<Vec<_>>()
    };
    // Один оператор с разными ключами — верный список.
    for count in [0, 1, 6] {
        assert!(check_sources(&all(count)).is_ok());
    }
    let two = |second| vec![source("А", 0, 0, at), second];
    for (wrong, why) in [
        (
            all(6).into_iter().chain([source("Б", 5, 5, at)]).collect(),
            "больше шести",
        ),
        (two(source("", 1, 1, at)), "пусто"),
        (two(source("А ", 1, 1, at)), "пробелом"),
        (two(source("Б", 0, 1, at)), "дважды"),
        (two(source("Б", 1, 0, at)), "дважды"),
    ] {
        let Err(Error::Setup(said)) = check_sources(&wrong) else {
            panic!("список принят: {why}")
        };
        assert!(said.contains(why), "{said}");
    }
}
