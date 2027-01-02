//! Ответы N и Q — из docs/d3/a07-examples.md и docs/d3/a08-examples.md. Ключи TEST из открытых затравок.
//!
//! Ответ пакета и состояние узла: хватает — «Догоняет» (или прежнее «Готов»), не хватает — «Проверяет основание».

mod edges;
mod points;
mod sources;
mod states;
mod story;

use crate::{Answer, Basis, Closing, Known, Network, Point, Trust, check};
use format::block::{Confirmation, Header, Place, Quorum, RecordPath, Signed, Source, VoteKind};
use format::net::CheckpointProof;
use format::proof::{Purpose, block_id, journal_hash, permit, record_leaf, record_root};
use format::record::{Algorithm, Content, Hash, PublicKey, Record, Version};
use format::registry::{
    Checkpoint, Committee, Genesis, MapRow, NamedCommittee, Validator, genesis_id,
};
use format::{List, Num, Valid, write};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use store::Dir;
use types::Label;

const HOUR: u64 = 3_600_000;
const START: u64 = 1_800_000_000_000;
/// Высот в эпохе учебной сети.
const LONG: u64 = 10;

/// Учебные часы.
fn at(hours: u64) -> u64 {
    START + hours * HOUR
}

fn label(text: &str) -> Label {
    Label::new(text).unwrap()
}

fn n<const W: usize, const L: u64, const H: u64>(value: u64) -> Num<W, L, H> {
    Num::new(value).unwrap()
}

/// Ключ считают один раз: блоков в тестах тысячи.
fn key(seed: u8) -> PublicKey {
    static KEYS: [OnceLock<PublicKey>; 256] = [const { OnceLock::new() }; 256];
    KEYS[usize::from(seed)]
        .get_or_init(|| permit(Purpose::Source, &[seed; 32], b"").unwrap().key)
        .clone()
}

fn id() -> Hash {
    static ID: OnceLock<Hash> = OnceLock::new();
    *ID.get_or_init(|| genesis_id(&genesis(START)))
}

/// Четыре валидатора с весом 1. Затравки — от `first`.
fn committee(first: u8) -> Committee {
    let member = |seed: u8| Validator {
        operator: label(&format!("OP{seed}")),
        algorithm: Algorithm,
        vote_key: key(seed),
        node_keys: List::new(vec![key(seed + 100)]).unwrap(),
        weight: n(1),
    };
    Valid::new(List::new((first..first + 4).map(member).collect()).unwrap()).unwrap()
}

fn genesis(launch: u64) -> Valid<Genesis> {
    let named = |name: &str, first| NamedCommittee {
        committee: label(name),
        members: committee(first),
    };
    let rows = vec![
        Valid::new(MapRow {
            start: [0; 33],
            end: [0xff; 33],
            committee: label("KA"),
        })
        .unwrap(),
    ];
    Valid::new(Genesis {
        version: Version,
        chain_id: label("TESTNET"),
        time: n(launch),
        rules_v: Version,
        registry: label("REG"),
        committees: Valid::new(List::new(vec![named("KA", 30), named("REG", 1)]).unwrap()).unwrap(),
        map: Valid::new(List::new(rows).unwrap()).unwrap(),
        grants: Valid::new(List::new(Vec::new()).unwrap()).unwrap(),
        plans: Valid::new(List::new(Vec::new()).unwrap()).unwrap(),
    })
    .unwrap()
}

fn network() -> Network {
    let genesis = genesis(START);
    Network::new(genesis_id(&genesis), &["МАНИФЕСТ", "САЙТ"], &genesis).unwrap()
}

/// Блок комитета из одной или нескольких записей.
#[derive(Clone)]
struct Draft {
    committee: &'static str,
    epoch: u64,
    height: u64,
    time: u64,
    parent: Hash,
    records: Vec<Content>,
    /// Отличает блоки одной высоты.
    salt: u8,
}

impl Draft {
    fn header(&self) -> (Header, Vec<Record>) {
        let first = self.height * 10;
        let records: Vec<_> = (first..)
            .zip(&self.records)
            .map(|(seq, content)| Record {
                store_v: Version,
                owner: label(self.committee),
                seq: n(seq),
                content: content.clone(),
            })
            .collect();
        let leaves: Vec<_> = records.iter().map(record_leaf).collect();
        let count = records.len() as u32;
        let header = Header {
            version: Version,
            place: Place {
                genesis_id: id(),
                chain_id: label("TESTNET"),
                committee: label(self.committee),
                epoch: n(self.epoch),
                rules_v: Version,
                height: n(self.height),
            },
            parent: self.parent,
            time: n(self.time),
            root: [self.salt; 32],
            journal: journal_hash(&[9; 32], count, &record_root(&leaves)),
            records: n(u64::from(count)),
            body: [0; 32],
        };
        (header, records)
    }

    fn id(&self) -> Hash {
        block_id(&self.header().0)
    }

    /// Сертификат с подписями мест `signers` состава, затравки которого идут от `first`.
    /// Без подписей место 0 подписано нулями: звену сверки этого хватает.
    fn source(&self, first: u8, signers: &[u8]) -> Valid<Source> {
        let (header, _) = self.header();
        let mut certificate = Quorum {
            version: Version,
            kind: VoteKind::Precommit,
            algorithm: Algorithm,
            place: header.place.clone(),
            round: n(0),
            block: block_id(&header),
            signatures: signatures(vec![Signed {
                index: n(0),
                signature: Box::new([0; 3_309]),
            }]),
        };
        if !signers.is_empty() {
            let message = write(&certificate.message());
            let sign = |index: &u8| Signed {
                index: n(u64::from(*index)),
                signature: permit(Purpose::Precommit, &[first + index; 32], &message)
                    .unwrap()
                    .signature,
            };
            certificate.signatures = signatures(signers.iter().map(sign).collect());
        }
        Valid::new(Source {
            header,
            certificate,
        })
        .unwrap()
    }

    /// Подтверждение записи с номером `place` в блоке из одной или двух записей.
    fn confirm(&self, place: usize, first: u8, signers: &[u8]) -> Confirmation {
        let (_, records) = self.header();
        let others = records.iter().enumerate().filter(|(at, _)| *at != place);
        let siblings = others.map(|(_, record)| record_leaf(record)).collect();
        assert!(records.len() <= 2);
        Confirmation {
            version: Version,
            source: self.source(first, signers),
            path: RecordPath {
                before: [9; 32],
                place: n(place as u64),
                siblings: List::new(siblings).unwrap(),
                record: records[place].clone(),
            },
        }
    }
}

fn signatures(signed: Vec<Signed>) -> Valid<List<Signed, 1, 100>> {
    Valid::new(List::new(signed).unwrap()).unwrap()
}

/// Запись точки с составом, затравки которого идут от `first`.
fn mark(number: u64, before: Hash, first: u8) -> Content {
    Content::Checkpoint(Box::new(Checkpoint {
        number: n(number),
        before,
        map: n(0),
        members: committee(first),
        rules_v: Version,
        wire_v: Version,
        protection_v: Version,
    }))
}

fn proof(confirmation: Confirmation) -> Valid<CheckpointProof> {
    Valid::new(CheckpointProof { confirmation }).unwrap()
}

/// Ряд точек: P@k — точка номер k эпохи k на высоте 10k + 1, состав один на все эпохи.
/// `salt` меняется с номера `from`: так расходятся две истории.
#[derive(Clone)]
struct Line {
    drafts: BTreeMap<u64, Draft>,
}

const QUORUM: [u8; 3] = [0, 1, 2];

impl Line {
    fn new(last: u64, from: u64, salt: u8) -> Self {
        let mut drafts = BTreeMap::new();
        let mut before = id();
        for number in 1..=last {
            let draft = Draft {
                committee: "REG",
                epoch: number,
                height: number * LONG + 1,
                time: at(number),
                parent: [0; 32],
                records: vec![mark(number, before, 1)],
                salt: if number >= from { salt } else { 0 },
            };
            before = draft.id();
            drafts.insert(number, draft);
        }
        Self { drafts }
    }

    fn id(&self, number: u64) -> Hash {
        if number == 0 {
            return id();
        }
        self.drafts[&number].id()
    }

    fn bytes(&self, number: u64, signers: &[u8]) -> Vec<u8> {
        write(&self.drafts[&number].confirm(0, 1, signers))
    }

    fn point(&self, number: u64) -> Point {
        let answer = check(&self.bytes(number, &QUORUM), &network(), None, None);
        let Answer::Valid(point) = answer else {
            panic!("{answer:?}")
        };
        *point
    }
}

/// Каталог журнала. Его удаляют в конце теста.
struct Folder(PathBuf);

impl Folder {
    fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let name = format!("orvion-node-{}-{number}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }

    fn create(&self) -> Trust<Dir> {
        Trust::create(Dir::create(&self.0).unwrap(), [7; 32], network()).unwrap()
    }

    fn open(&self) -> Trust<Dir> {
        Trust::open(Dir::open(&self.0).unwrap(), Some([7; 32]), network()).unwrap()
    }

    fn restart(&self, trust: Trust<Dir>) -> Trust<Dir> {
        drop(trust);
        self.open()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Без споров закрывать нечего.
const NO_CLOSING: Closing<'_> = Closing {
    recorded: &|_, _| None,
    choices: &[],
};

fn state(trust: &Trust<Dir>, now: Option<u64>) -> &'static str {
    match trust.basis(now) {
        Basis::Enough { .. } => "Догоняет",
        Basis::Lack(_) => "Проверяет основание",
        Basis::Stopped(_) => "Остановлен",
    }
}

fn epoch<'a>(known: Known<'a>, epoch: u64) -> Known<'a> {
    Known { epoch, ..known }
}
