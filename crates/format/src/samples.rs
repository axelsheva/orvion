//! Сверка с образцами docs/d2/format-samples.json и docs/d2/format-refusals.json.
//! Ожидаемые ответы в них дала программа автора описания, а не этот код.

use crate::block::{
    BLOCK_MAX, Block, Body, Confirmation, Header, Index, Proposal, Quorum, RoundCertificate,
    Signed, Vote,
};
use crate::json::Json;
use crate::node::{Boundary, Frame};
use crate::record::{Binding, Intent, Members, OpId, Permit, Record, RequestId, RequestKey};
use crate::root::{End, Key, KeyProof, Roots, SumEnd};
use crate::{List, Num, Refusal, Valid, Wire, hash, read, write};
use types::Label;

type Reading = Result<(Json, Vec<u8>), Refusal>;

fn attempt<T: Wire>(bytes: &[u8]) -> Reading {
    read::<T>(bytes).map(|value| (value.show(), write(&value)))
}

fn reader(kind: &str) -> fn(&[u8]) -> Reading {
    match kind {
        "намерение" => attempt::<Intent>,
        "op_id" => attempt::<OpId>,
        "request_id" => attempt::<RequestId>,
        "ключ запроса" => attempt::<RequestKey>,
        "привязка" => attempt::<Binding>,
        "разрешение" => attempt::<Permit>,
        "запись роли" => attempt::<Record>,
        "предложение" => attempt::<Proposal>,
        "голос" => attempt::<Vote>,
        "набор подписей" => attempt::<Quorum>,
        "сертификат раунда" => attempt::<Valid<RoundCertificate>>,
        "заголовок блока" => attempt::<Header>,
        "тело блока" => attempt::<Body>,
        "подтверждение по X" => attempt::<Confirmation>,
        "ключ корня" => attempt::<Key>,
        "корни комитета" => attempt::<Roots>,
        "доказательство ключа" => attempt::<KeyProof>,
        "запись журнала узла" => attempt::<Frame>,
        "граница" => attempt::<Boundary>,
        _ => panic!("неизвестный вид: {kind}"),
    }
}

fn samples() -> Json {
    Json::read(include_str!("../../../docs/d2/format-samples.json"))
}

fn sample<T: Wire>(name: &str) -> T {
    read(&samples().at("образцы").at(name).at("hex").hex()).unwrap()
}

fn answer(reading: &Reading) -> &'static str {
    match reading {
        Ok(_) => "принято",
        Err(Refusal::Cut) => "обрыв",
        Err(Refusal::Extra) => "лишнее",
        Err(Refusal::Limit) => "предел",
        Err(Refusal::Code) => "код",
        Err(Refusal::Label) => "метка",
        Err(Refusal::Version) => "версия",
        Err(Refusal::Order) => "порядок",
        Err(Refusal::Link) => "связь",
    }
}

#[test]
fn every_sample_has_its_length_fields_and_bytes() {
    let file = samples();
    let samples = file.at("образцы").map();
    assert_eq!(samples.len(), 59);
    for (name, sample) in samples {
        let bytes = sample.at("hex").hex();
        assert_eq!(bytes.len(), sample.at("длина").number(), "{name}");
        let (fields, again) = reader(sample.at("вид").text())(&bytes).expect(name);
        assert_eq!(&fields, sample.at("поля"), "{name}");
        assert_eq!(again, bytes, "{name}");
    }
}

#[test]
fn every_damaged_sample_gets_the_expected_answer() {
    let (file, samples) = (
        Json::read(include_str!("../../../docs/d2/format-refusals.json")),
        samples(),
    );
    assert_eq!(file.at("редакция"), &Json::Number(1));
    let mut count = 0;
    for (name, edits) in file.at("правки").map() {
        let sample = samples.at("образцы").at(name);
        let (good, read) = (sample.at("hex").hex(), reader(sample.at("вид").text()));
        for edit in edits.list() {
            let [field, at, cut, put, length, expected] = edit.list() else {
                panic!("{name}: шесть полей у правки")
            };
            let (at, mut bad) = (at.number(), good.clone());
            bad.splice(at..at + cut.number(), put.hex());
            assert_eq!(bad.len(), length.number(), "{name}");
            let reading = read(&bad);
            let place = format!("{name}: {} {at} {}", field.text(), put.text());
            assert_eq!(answer(&reading), expected.text(), "{place}");
            if let Ok((_, again)) = reading {
                assert_eq!(again, bad, "{place}");
            }
            count += 1;
        }
    }
    assert_eq!(count, 2_257);
}

/// Обрыв в любом месте — отказ. Порча любого байта — отказ или другое значение с теми же байтами.
#[test]
fn no_byte_is_ignored_and_no_value_has_a_second_form() {
    for (name, sample) in samples().at("образцы").map() {
        let (good, read) = (sample.at("hex").hex(), reader(sample.at("вид").text()));
        // Внутри ключей и подписей разбора нет: у длинных записей берут каждый 17-й байт.
        let step = if good.len() < 1_000 { 1 } else { 17 };
        for at in (0..good.len()).step_by(step) {
            assert!(read(&good[..at]).is_err(), "{name}: обрыв {at}");
            let mut bad = good.clone();
            bad[at] ^= 1;
            if let Ok((fields, again)) = read(&bad) {
                assert_eq!(again, bad, "{name}: байт {at}");
                assert_ne!(&fields, sample.at("поля"), "{name}: байт {at}");
            }
        }
    }
}

#[test]
fn a_block_ends_at_its_limit() {
    let header: Header = sample("заголовок KA 41");
    let tick: Record = sample("запись KA 105 HEIGHT");
    let block = |size: usize| {
        // 38 байт — запись HEIGHT с меткой из двух букв, длина метки добирает остаток.
        let (mut left, mut records) = (size - 203 - 14, Vec::new());
        while left > 0 {
            let part = if left >= 38 + 69 { 38 } else { left.min(68) };
            let part = if left - part > 0 && left - part < 37 {
                left - 37
            } else {
                part
            };
            let owner = Label::new(&"K".repeat(part - 36)).unwrap();
            records.push(Record {
                owner,
                ..tick.clone()
            });
            left -= part;
        }
        let body = Body {
            version: crate::record::Version,
            sources: List::new(vec![]).unwrap(),
            entries: List::new(vec![]).unwrap(),
            records: List::new(records).unwrap(),
        };
        Block {
            header: header.clone(),
            body,
        }
    };
    let (fit, over) = (block(BLOCK_MAX), block(BLOCK_MAX + 1));
    assert_eq!(write(&fit).len(), BLOCK_MAX);
    assert_eq!(write(&over).len(), BLOCK_MAX + 1);
    assert_eq!(read::<Valid<Block>>(&write(&fit)).as_deref(), Ok(&fit));
    assert_eq!(read::<Valid<Block>>(&write(&over)), Err(Refusal::Limit));
    assert_eq!(Valid::new(over), Err(Refusal::Limit));
}

#[test]
fn a_certificate_holds_at_most_one_hundred_signatures() {
    let quorum: Quorum = sample("сертификат высоты KA 41");
    let signature = &quorum.signatures.as_slice()[0].signature;
    let signed = |count: u64| -> Vec<Signed> {
        let one = |n: u64| Signed {
            index: Index::new(n % 100).unwrap(),
            signature: signature.clone(),
        };
        (0..count).map(one).collect()
    };
    let full = Quorum {
        signatures: Valid::new(List::new(signed(100)).unwrap()).unwrap(),
        ..quorum.clone()
    };
    assert_eq!(read::<Quorum>(&write(&full)), Ok(full));
    assert_eq!(
        List::<Signed, 1, 100>::new(signed(101)),
        Err(Refusal::Limit)
    );
    assert_eq!(List::<Signed, 1, 100>::new(vec![]), Err(Refusal::Limit));
}

/// Нарушение правила нельзя и собрать, поэтому записать его нечем.
#[test]
fn a_broken_rule_cannot_be_built() {
    let label = |text| Label::new(text).unwrap();
    let members = Members::new(vec![label("KA"), label("KA")]).unwrap();
    assert_eq!(Valid::new(members), Err(Refusal::Order));
    assert_eq!(Num::<2, 0, 99>::new(100), Err(Refusal::Limit));

    let quorum: Quorum = sample("сертификат высоты KA 41");
    let mut signed = quorum.signatures.as_slice().to_vec();
    signed.reverse();
    assert_eq!(Valid::new(List::new(signed).unwrap()), Err(Refusal::Order));
    let source = crate::block::Source {
        header: sample("заголовок KA 41"),
        certificate: sample("кворум предголосов KA 41"),
    };
    assert_eq!(Valid::new(source), Err(Refusal::Link));

    let spent: KeyProof = sample("доказательство: израсходован K1");
    let sum = End::Sum(SumEnd::Value(Num::new(1).unwrap()));
    assert_eq!(KeyProof::new(spent.head().clone(), sum), Err(Refusal::Link));
    assert!(KeyProof::new(spent.head().clone(), spent.end().clone()).is_ok());
}

/// Коды других описаний этот читатель не принимает: журнал голосов, реестр, перенос.
#[test]
fn codes_of_other_formats_are_refused() {
    let mut frame = write(&sample::<Frame>("запись журнала: снимок"));
    for kind in 3..=255 {
        frame[12] = kind;
        assert_eq!(read::<Frame>(&frame), Err(Refusal::Code), "рамка {kind}");
    }
    let mut record = write(&sample::<Record>("запись KA 101 HEIGHT"));
    for kind in 11..=255 {
        record[13] = kind;
        assert_eq!(read::<Record>(&record), Err(Refusal::Code), "запись {kind}");
    }
}

#[test]
fn journal_hashes_match_the_samples() {
    let first: Frame = sample("запись журнала: блок");
    let second: Frame = sample("запись журнала: снимок");
    let boundary: Boundary = sample("граница");
    assert_eq!(first.expected_hash(&boundary.journal), first.hash);
    assert_eq!(second.expected_hash(&first.hash), second.hash);
    assert_eq!(boundary.last_hash, second.hash);
    assert_eq!(boundary.expected_hash(), boundary.hash);
    // Чужой журнал, другой номер и другая прежняя запись дают другой хеш.
    assert_ne!(first.expected_hash(&second.hash), first.hash);
    let moved = Frame {
        number: second.number,
        ..first.clone()
    };
    assert_ne!(moved.expected_hash(&boundary.journal), first.hash);
}

/// Стандартный пример SHA-256 для «abc»: назначение — первая буква.
#[test]
fn known_hash() {
    let expected = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    assert_eq!(hash(b'a', b"bc").show(), Json::Text(expected.into()));
}
