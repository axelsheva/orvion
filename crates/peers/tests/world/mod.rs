//! Учебная сеть: реестр, комитет денег, их блоки и подписи. Ключи TEST из открытых затравок, суммы учебные.

#![allow(dead_code)]

use chain::{Caller, Candidate, State, read_genesis, starts};
use format::block::{Entry, Quorum, Signed, Source, Submit, VoteKind};
use format::node::Decided;
use format::proof::{self, Purpose, block_id, permit};
use format::record::{
    Algorithm, Funds, Hash, Intent, Kind, Method, Mode, Position, Priority, PublicKey, RequestId,
    RequestKey, Version,
};
use format::registry::{Genesis, genesis_id};
use format::{List, Num, Valid, write};
use node::{Clock, Network};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use types::Label;

pub const REGISTRY: &str = "REG";
pub const MONEY: &str = "KA";
/// Затравки голосов: реестр с 1, комитет денег с 11.
pub const VOTES: [(&str, u8); 2] = [(MONEY, 11), (REGISTRY, 1)];
/// Затравки ключей узлов: сначала реестр, за ним комитет денег.
pub const NODES: u8 = 101;
/// Затравки клиентов.
pub const CLIENTS: [u8; 2] = [61, 62];

pub fn label(text: &str) -> Label {
    Label::new(text).unwrap()
}

pub fn n<const W: usize, const L: u64, const H: u64>(value: u64) -> Num<W, L, H> {
    Num::new(value).unwrap()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut out, byte| {
        write!(out, "{byte:02x}").unwrap();
        out
    })
}

pub fn public(seed: u8) -> PublicKey {
    static KEYS: [OnceLock<PublicKey>; 256] = [const { OnceLock::new() }; 256];
    KEYS[usize::from(seed)]
        .get_or_init(|| permit(Purpose::Source, &[seed; 32], b"").unwrap().key)
        .clone()
}

/// Закрытый ключ узла в PKCS#8: затравка в обёртке RFC 9881.
pub fn private(seed: u8) -> Vec<u8> {
    let mut key = vec![
        0x30, 0x34, 2, 1, 0, 0x30, 0x0b, 6, 9, 0x60, 0x86, 0x48, 1, 0x65, 3, 4, 3, 0x12, 4, 0x22,
        0x80, 0x20,
    ];
    key.extend([seed; 32]);
    key
}

/// Файл опыта: два комитета по четыре валидатора с весом 1, вся карта у комитета денег.
/// Его читает процесс узла, поэтому номеров затравок в нём нет: операторов называют буквами.
pub fn experiment(launch: u64) -> String {
    let mut out = format!("[genesis]\nсеть TESTNET\nвремя {launch}\nреестр {REGISTRY}\n");
    let (mut node, mut names) = (NODES + 4, 'A'..='H');
    for (committee, first) in VOTES {
        writeln!(out, "комитет {committee}").unwrap();
        for seed in first..first + 4 {
            let (vote, own) = (hex(&public(seed)[..]), hex(&public(node)[..]));
            let name = names.next().unwrap();
            writeln!(out, "валидатор TEST 1 OP{name} {vote} {own}").unwrap();
            node += 1;
        }
        node = NODES;
    }
    let (low, high) = ("00".repeat(33), "ff".repeat(33));
    writeln!(out, "карта {low} {high} {MONEY}").unwrap();
    let mut rights = CLIENTS.map(|client| proof::right(&public(client)));
    rights.sort();
    for right in rights {
        writeln!(out, "остаток TEST {} 100000", hex(&right)).unwrap();
    }
    out
}

pub fn genesis(launch: u64) -> Valid<Genesis> {
    read_genesis(&experiment(launch)).unwrap()
}

pub fn network(genesis: &Valid<Genesis>) -> Network {
    Network::new(genesis_id(genesis), &["А", "Б"], genesis).unwrap()
}

/// Подтверждённое время: сейчас `time` миллисекунд от 1970 года.
pub fn clock(time: u64) -> Clock {
    let now = time::machine::read();
    let answer = time::Answer {
        zero: Duration::from_millis(time) - now.count,
        error: Duration::ZERO,
    };
    let mut clock = Clock::default();
    clock.check(now, &[("А", answer), ("Б", answer)]).unwrap();
    clock
}

/// Подписи первых трёх валидаторов: больше 2/3 веса.
pub fn certificate(decided: &format::block::Block) -> Quorum {
    certificate_at(decided, decided.header.place.clone())
}

/// Настоящие голоса за этот блок, но, может быть, на другом месте.
pub fn certificate_at(decided: &format::block::Block, place: format::block::Place) -> Quorum {
    let named = |(name, _): &&(&str, u8)| *name == place.committee.as_str();
    let (_, first) = *VOTES.iter().find(named).unwrap();
    let mut quorum = Quorum {
        version: Version,
        kind: VoteKind::Precommit,
        algorithm: Algorithm,
        place,
        round: n(0),
        block: block_id(&decided.header),
        signatures: Valid::new(List::new(vec![signed(0, [0; 3_309])]).unwrap()).unwrap(),
    };
    let message = write(&quorum.message());
    let sign = |at: u8| {
        let permit = permit(Purpose::Precommit, &[first + at; 32], &message).unwrap();
        signed(at, *permit.signature)
    };
    quorum.signatures = Valid::new(List::new((0..3).map(sign).collect()).unwrap()).unwrap();
    quorum
}

fn signed(at: u8, signature: [u8; 3_309]) -> Signed {
    Signed {
        index: n(at.into()),
        signature: Box::new(signature),
    }
}

pub fn decide(block: &Valid<format::block::Block>) -> Valid<Decided> {
    Valid::new(Decided {
        block: block.clone(),
        certificate: certificate(block),
    })
    .unwrap()
}

pub fn source(decided: &Decided) -> Valid<Source> {
    Valid::new(Source {
        header: decided.block.header.clone(),
        certificate: decided.certificate.clone(),
    })
    .unwrap()
}

pub fn id(decided: &Decided) -> Hash {
    block_id(&decided.block.header)
}

/// Начальные состояния реестра и комитета денег.
pub fn states(genesis: &Valid<Genesis>) -> BTreeMap<String, State> {
    let states = starts(genesis).into_iter().map(|origin| {
        let name = origin.committee.as_str().to_owned();
        (name, State::new(origin).unwrap())
    });
    states.collect()
}

/// История одного комитета. `branch` меняет время блоков, поэтому и все ID.
#[derive(Clone)]
pub struct Line {
    pub blocks: Vec<Valid<Decided>>,
    /// Состояние до каждого блока и после последнего.
    pub states: Vec<State>,
}

impl Line {
    pub fn new(genesis: &Valid<Genesis>, committee: &str, count: u64) -> Self {
        let state = states(genesis).remove(committee).unwrap();
        let mut line = Self {
            blocks: Vec::new(),
            states: vec![state],
        };
        line.grow(genesis, count, 0);
        line
    }

    /// Та же история до высоты `common`, дальше — другая ветка той же длины.
    pub fn fork(&self, genesis: &Valid<Genesis>, common: usize, count: u64) -> Self {
        let mut line = Self {
            blocks: self.blocks[..common].to_vec(),
            states: self.states[..=common].to_vec(),
        };
        line.grow(genesis, count, 1);
        line
    }

    /// Та же история и ещё `count` блоков.
    pub fn extended(&self, genesis: &Valid<Genesis>, count: u64) -> Self {
        let mut line = self.clone();
        line.grow(genesis, count, 0);
        line
    }

    fn grow(&mut self, genesis: &Valid<Genesis>, count: u64, branch: u64) {
        for _ in 0..count {
            let state = self.states.last().unwrap();
            let height = state.height() + 1;
            let is_money = state.committee().as_str() == MONEY;
            let candidates = is_money.then(|| transfer(genesis, height));
            let time = genesis.time.get() + 1_000 * height + branch;
            let mut caller = Caller {
                certified: None,
                proceed: &mut || Ok(()),
            };
            let candidates: Vec<_> = candidates.into_iter().collect();
            let built = state.build(n(time), &candidates, &mut caller).unwrap();
            assert!(built.left.is_empty(), "{:?}", built.left);
            self.blocks.push(decide(built.checked.block()));
            let next = built.checked.state().clone();
            self.states.push(next);
        }
    }

    pub fn last(&self) -> &State {
        self.states.last().unwrap()
    }
}

/// Перевод одного клиента другому на каждой высоте.
fn transfer(genesis: &Valid<Genesis>, height: u64) -> Candidate {
    let id = genesis_id(genesis);
    let [from, to] = CLIENTS.map(|client| proof::right(&public(client)));
    let mut nonce = [0; 16];
    nonce[8..].copy_from_slice(&height.to_be_bytes());
    let intent = Intent {
        chain_id: label("TESTNET"),
        intent_v: Version,
        kind: Kind::Transfer,
        source: from,
        recipient: to,
        amount: n(1),
        expiry: n(height + 10),
        replay_key: nonce,
        fee_limit: n(0),
        priority: Priority::Standard,
        mode: Mode::Model,
        protection_v: Version,
    };
    let request = RequestKey {
        chain_id: label("TESTNET"),
        authority: from,
        method: Method::Submit,
        request_id: RequestId {
            position: Position {
                code: Funds,
                right: from,
            },
            nonce,
        },
    };
    let seed = [CLIENTS[0]; 32];
    let op_id = proof::op_id(&id, &intent);
    let appeal = proof::appeal(&id, &request, &op_id, intent.expiry);
    Candidate::Client(Entry::Submit(Box::new(Submit {
        permit: permit(Purpose::Action, &seed, &proof::action(&id, &intent)).unwrap(),
        appeal: permit(Purpose::Appeal, &seed, &appeal).unwrap(),
        request,
        intent,
    })))
}

/// Свой временный каталог. Его удаляет конец значения.
pub struct Folder(pub PathBuf);

impl Folder {
    pub fn new() -> Self {
        static COUNT: AtomicU32 = AtomicU32::new(0);
        let count = COUNT.fetch_add(1, Ordering::Relaxed);
        let name = format!("orvion-peers-{}-{count}", std::process::id());
        let path = std::env::temp_dir().join(name);
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Разные числа на каждый вызов: в тесте случайность не нужна.
/// Числа идут в журналы, поэтому затравок ключей в них нет: 0 — не затравка.
pub fn counter() -> Box<dyn FnMut() -> Hash> {
    let mut count = 0_u64;
    Box::new(move || {
        count += 1;
        let mut out = [0; 32];
        out[..8].copy_from_slice(&count.to_be_bytes());
        out
    })
}
