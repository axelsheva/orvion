//! Сверка хешей, путей и доказательств с docs/d2/format-proofs.json.
//! Ожидаемые ответы дала программа records/evidence/orvion-x09.81/author.py, а не этот код.

use crate::block::{Body, Confirmation, Header, Quorum, RoundCertificate};
use crate::json::Json;
use crate::proof::*;
use crate::record::{Content, Hash, Intent, OpId, Record, RequestKey};
use crate::root::{Key, KeyProof, Roots};
use crate::samples::{sample, samples, vote_samples};
use crate::votes::{VoteData, VoteFrame};
use crate::{Num, Valid, read, write};
use types::Label;

fn proofs() -> Json {
    Json::read(include_str!("../../../docs/d2/format-proofs.json"))
}

fn hash_of(value: &Json) -> Hash {
    value.hex().try_into().unwrap()
}

/// Хеш из раздела «общее» образцов ядра.
fn fact(name: &str) -> Hash {
    hash_of(samples().at("общее").at(name))
}

fn height_record(seq: u64) -> Record {
    Record {
        seq: Num::new(seq).unwrap(),
        ..sample("запись KA 101 HEIGHT")
    }
}

#[test]
fn hashes_match_the_samples() {
    let file = samples();
    for (key, name) in [("ключ права A", "право A"), ("ключ права B", "право B")]
    {
        let key = Box::new(file.at("общее").at(key).hex().try_into().unwrap());
        assert_eq!(right(&key), fact(name));
    }
    let intent: Intent = sample("намерение C1");
    assert_eq!(op_id(&fact("genesis ID"), &intent), sample("X"));
    for place in ["KA 40", "KB 7", "KA 41", "KB 8"] {
        let header: Header = sample(&format!("заголовок {place}"));
        let body: Body = sample(&format!("тело {place}"));
        assert_eq!(body_hash(&body), header.body, "{place}");
    }
    let header: Header = sample("заголовок KA 41");
    assert_eq!(block_id(&header), fact("ID блока KA 41"));
    assert_eq!(header.parent, block_id(&sample("заголовок KA 40")));
    assert_eq!(committee_root(&sample::<Roots>("корни KA 41")), header.root);
    let (before, body) = (
        sample::<Header>("заголовок KA 40").journal,
        sample::<Body>("тело KA 41"),
    );
    let leaves: Vec<_> = body.records.as_slice().iter().map(record_leaf).collect();
    let count = leaves.len() as u32;
    assert_eq!(
        journal_hash(&before, count, &record_root(&leaves)),
        header.journal
    );
    for row in proofs().at("хеш журнала").list() {
        let [before, count, root, expected] = row.list() else {
            panic!("четыре поля у хеша журнала")
        };
        let count = count.number() as u32;
        let got = journal_hash(&hash_of(before), count, &hash_of(root));
        assert_eq!(got, hash_of(expected), "{count}");
    }
}

#[test]
fn vote_journal_hashes_match_the_samples() {
    let file = vote_samples();
    let mut before = hash_of(file.at("общее").at("номер журнала"));
    let frames = &file.at("образцы").map()[..38];
    for (name, sample) in frames {
        let frame: VoteFrame = read(&sample.at("hex").hex()).unwrap();
        assert_eq!(frame.expected_hash(&before), frame.hash, "{name}");
        before = frame.hash;
    }
    for (name, id) in proofs().at("ID остановок").map() {
        let frame: VoteFrame = read(&file.at("образцы").at(name).at("hex").hex()).unwrap();
        let VoteData::Stop(stop) = frame.data else {
            panic!("не остановка")
        };
        assert_eq!(stop_id(&stop), hash_of(id), "{name}");
    }
}

#[test]
fn signed_bytes_match_the_samples() {
    let file = proofs();
    let contexts = file.at("ctx");
    for (name, purpose) in [
        ("предложение", Purpose::Proposal),
        ("предголос", Purpose::Prevote),
        ("голос", Purpose::Precommit),
        ("готовность", Purpose::Ready),
        ("действие", Purpose::Action),
        ("обращение", Purpose::Appeal),
    ] {
        assert_eq!(context(purpose)[..], contexts.at(name).hex(), "{name}");
    }

    let (genesis, intent) = (fact("genesis ID"), sample::<Intent>("намерение C1"));
    let (request, x): (RequestKey, OpId) = (sample("ключ подачи R"), sample("X"));
    let mut got = vec![
        ("действие".to_owned(), action(&genesis, &intent)),
        (
            "обращение".to_owned(),
            appeal(&genesis, &request, &x, intent.expiry),
        ),
    ];
    for name in ["кворум предголосов KA 41", "сертификат высоты KA 41"]
    {
        got.push((name.to_owned(), write(&sample::<Quorum>(name).message())));
    }
    for name in ["сертификат раунда, пропуск", "сертификат раунда, голоса"]
    {
        let certificate: Valid<RoundCertificate> = sample(name);
        for (i, vote) in certificate.votes.as_slice().iter().enumerate() {
            got.push((format!("{name}, {i}"), write(&certificate.message(vote))));
        }
    }
    let expected = file.at("подписанные байты").map();
    let expected: Vec<_> = expected.iter().map(|(n, v)| (n.clone(), v.hex())).collect();
    assert_eq!(got, expected);
}

#[test]
fn record_trees_match_the_samples() {
    let file = proofs();
    let trees = file.at("деревья записей").list();
    assert_eq!(trees.len(), 9);
    for (tree, count) in trees.iter().zip(1..) {
        let leaves: Vec<_> = (1..=count as u64)
            .map(|seq| record_leaf(&height_record(seq)))
            .collect();
        let root = hash_of(tree.at("корень"));
        assert_eq!(record_root(&leaves), root, "{count}");
        for (place, siblings) in tree.at("соседи").list().iter().enumerate() {
            let siblings: Vec<_> = siblings.list().iter().map(hash_of).collect();
            assert_eq!(
                climb(leaves[place], place, count, &siblings),
                Some(root),
                "{place} из {count}"
            );
            let more = [&siblings[..], &[[0; 32]]].concat();
            assert_eq!(climb(leaves[place], place, count, &more), None);
            if let Some((_, fewer)) = siblings.split_last() {
                assert_eq!(climb(leaves[place], place, count, fewer), None);
            }
        }
    }
}

fn check(confirmation: &Confirmation, trusted: &Trusted, x: &OpId) -> usize {
    let wanted =
        |content: &Content| matches!(content, Content::Outcome(outcome) if outcome.op_id == *x);
    check_path(&confirmation.source, &confirmation.path, trusted, wanted)
        .map_or_else(|fault| fault as usize, |()| 0)
}

#[test]
fn every_path_gets_the_expected_step() {
    let (file, core) = (proofs(), samples());
    let good = core
        .at("образцы")
        .at("подтверждение COMMIT по X")
        .at("hex")
        .hex();
    let rows = file.at("путь").list();
    assert_eq!(rows.len(), 27);
    for row in rows {
        let [name, at, cut, put, genesis, chain, committee, x, step] = row.list() else {
            panic!("девять полей у проверки")
        };
        let mut bytes = good.clone();
        bytes.splice(at.number()..at.number() + cut.number(), put.hex());
        let trusted = Trusted {
            genesis_id: hash_of(genesis),
            chain_id: Label::new(chain.text()).unwrap(),
            committee: Label::new(committee.text()).unwrap(),
        };
        let got = check(&read(&bytes).unwrap(), &trusted, &read(&x.hex()).unwrap());
        assert_eq!(got, step.number(), "{}", name.text());
    }
}

/// Каждый байт пути, и записи в нём, держит проверку.
#[test]
fn every_byte_of_a_path_matters() {
    let confirmation: Confirmation = sample("подтверждение COMMIT по X");
    let place = &confirmation.source.header.place;
    let trusted = Trusted {
        genesis_id: place.genesis_id,
        chain_id: place.chain_id.clone(),
        committee: place.committee.clone(),
    };
    let x: OpId = sample("X");
    assert_eq!(check(&confirmation, &trusted, &x), 0);
    let good = write(&confirmation);
    let start = 2
        + write(&confirmation.source.header).len()
        + write(&confirmation.source.certificate).len();
    for at in start..good.len() {
        for flip in [1, 0x80] {
            let mut bad = good.clone();
            bad[at] ^= flip;
            if let Ok(bad) = read(&bad) {
                assert_ne!(check(&bad, &trusted, &x), 0, "байт {at}");
            }
        }
    }
}

#[test]
fn every_key_proof_gets_the_expected_step() {
    let file = proofs();
    let rows = file.at("ключ").list();
    assert_eq!(rows.len(), 37);
    for row in rows {
        let [name, bytes, wanted, root, step] = row.list() else {
            panic!("пять полей у проверки")
        };
        let (bytes, root) = (bytes.hex(), hash_of(root));
        let (proof, wanted): (KeyProof, Key) =
            (read(&bytes).unwrap(), read(&wanted.hex()).unwrap());
        let got = check_key(&proof, &wanted, &root).map_or_else(|fault| fault as usize, |()| 0);
        assert_eq!(got, step.number(), "{}", name.text());
        if got != 0 {
            continue;
        }
        // Каждый байт верного доказательства держит проверку.
        for at in 0..bytes.len() {
            let mut bad = bytes.clone();
            bad[at] ^= 1;
            if let Ok(bad) = read::<KeyProof>(&bad) {
                let name = name.text();
                assert!(
                    check_key(&bad, &wanted, &root).is_err(),
                    "{name}: байт {at}"
                );
            }
        }
    }
}
