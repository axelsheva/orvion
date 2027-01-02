//! То, чего враждебный пир открытыми функциями `net` не покажет. Соединений здесь нет.

use super::*;
use crate::world::*;

const LAUNCH: u64 = 1_800_000_000_000;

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
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let nowhere = listener.local_addr().unwrap();
    let config = Config {
        network: network(&genesis),
        follow: label(MONEY),
        key: private(NODES),
        listener,
        peers: keys.clone().map(|key| (nowhere, key)).to_vec(),
        clock: clock(LAUNCH),
        random: counter(1),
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
