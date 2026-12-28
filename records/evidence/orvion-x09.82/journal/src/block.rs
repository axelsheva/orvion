//! Блок наибольшего размера: 983 040 байт в заголовке и теле и сертификат из 67 подписей. Подписи условные.

use format::block::{BLOCK_MAX, Block, Body, Header, Place, Quorum, Signed, Source, VoteKind};
use format::node::{Decided, NodeData};
use format::record::{Algorithm, Content, Height, Record, Version};
use format::{List, Num, Valid, write};
use types::Label;

fn place() -> Place {
    Place {
        genesis_id: [1; 32],
        chain_id: label(6),
        committee: label(2),
        epoch: Num::new(1).unwrap(),
        rules_v: Version,
        height: Num::new(1).unwrap(),
    }
}

fn label(length: usize) -> Label {
    Label::new(&"K".repeat(length)).unwrap()
}

/// Байты, которые диск не сожмёт.
fn signature(seed: u8, index: u64) -> Box<[u8; 3_309]> {
    let mut bytes = Box::new([0; 3_309]);
    for (i, chunk) in bytes.chunks_mut(32).enumerate() {
        let digest = format::hash(seed, &[index, i as u64].map(u64::to_be_bytes).concat());
        chunk.copy_from_slice(&digest[..chunk.len()]);
    }
    bytes
}

fn quorum(seed: u8) -> Quorum {
    let signatures = (0..67)
        .map(|i| Signed {
            index: Num::new(i).unwrap(),
            signature: signature(seed, i),
        })
        .collect();
    Quorum {
        version: Version,
        kind: VoteKind::Precommit,
        algorithm: Algorithm,
        place: place(),
        round: Num::new(0).unwrap(),
        block: [seed; 32],
        signatures: Valid::new(List::new(signatures).unwrap()).unwrap(),
    }
}

fn header(records: usize) -> Header {
    Header {
        version: Version,
        place: place(),
        parent: [2; 32],
        time: Num::new(1).unwrap(),
        root: [3; 32],
        journal: [4; 32],
        records: Num::new(records as u64).unwrap(),
        body: [5; 32],
    }
}

fn block(lengths: &[usize]) -> Block {
    let sources = (0..4).map(|seed| {
        let source = Source {
            header: header(1),
            certificate: quorum(seed),
        };
        Valid::new(source).unwrap()
    });
    let records = lengths.iter().enumerate().map(|(i, length)| Record {
        store_v: Version,
        owner: label(*length),
        seq: Num::new(i as u64 + 1).unwrap(),
        content: Content::Height(Height {
            before: Num::new(0).unwrap(),
            after: Num::new(1).unwrap(),
            epoch: Num::new(1).unwrap(),
        }),
    });
    Block {
        header: header(lengths.len()),
        body: Body {
            version: Version,
            sources: List::new(sources.collect()).unwrap(),
            entries: List::new(Vec::new()).unwrap(),
            records: List::new(records.collect()).unwrap(),
        },
    }
}

/// Записи короткие, поэтому точный размер набирают длиной их владельца.
pub fn decided() -> NodeData {
    let length = |lengths: &[usize]| write(&Valid::new(block(lengths)).unwrap()).len();
    let one = length(&[1]);
    let short = length(&[1, 1]) - one;
    let rest = BLOCK_MAX - one;
    let count = rest.div_ceil(short + 31);
    let spare = rest - count * short;
    let mut lengths = vec![1; count + 1];
    for (i, length) in lengths.iter_mut().skip(1).enumerate() {
        *length += spare / count + usize::from(i < spare % count);
    }
    let block = Valid::new(block(&lengths)).unwrap();
    assert_eq!(write(&block).len(), BLOCK_MAX);
    let decided = Decided {
        block,
        certificate: quorum(9),
    };
    NodeData::Block(Box::new(Valid::new(decided).unwrap()))
}
