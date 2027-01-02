//! Сверка с образцами docs/d2/format-samples.json, docs/d2/format-votes-samples.json и с правками к ним.
//! Ожидаемые ответы в них дала программа автора описания, а не этот код.

use crate::block::{
    BLOCK_MAX, Block, Body, Confirmation, Entry, Header, Index, Proposal, Quorum, RoundCertificate,
    Signed, Vote,
};
use crate::json::Json;
use crate::move_samples::{SHUFFLED, move_refusals, move_samples};
use crate::moves::{Element, SnapshotHead};
use crate::net::{Agree, Class, Hello, Message};
use crate::net_samples::net_samples;
use crate::node::{Boundary, NodeFrame};
use crate::record::{self, Binding, Intent, Members, OpId, Permit, Record, RequestId, RequestKey};
use crate::registry::Genesis;
use crate::root::{End, Key, KeyProof, Roots, Tail};
use crate::trust::TrustFrame;
use crate::trust_samples::trust_samples;
use crate::votes::{self, VoteData, VoteFrame};
use crate::wire::{self, Wire};
use crate::{Kind, List, Num, Refusal, Valid, hash, read, write};
use types::Label;

pub type Reading = Result<(Json, Vec<u8>), Refusal>;
/// Байты верной записи и её чтение.
pub type Good = (Vec<u8>, fn(&[u8]) -> Reading);

fn attempt<T: Kind>(bytes: &[u8]) -> Reading {
    read::<T>(bytes).map(|value| (value.show(), write(&value)))
}

fn message(class: Class, bytes: &[u8]) -> Reading {
    Message::read(class, bytes).map(|message| (message.show(), message.write()))
}

pub fn reader(kind: &str) -> fn(&[u8]) -> Reading {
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
        "запись журнала узла" => attempt::<NodeFrame>,
        "граница" => attempt::<Boundary>,
        "запись журнала" => attempt::<VoteFrame>,
        "запись журнала основания" => attempt::<TrustFrame>,
        "genesis" => attempt::<Valid<Genesis>>,
        "элемент снимка" => attempt::<Valid<Element>>,
        "голова снимка" => attempt::<Valid<SnapshotHead>>,
        "вход готовности" | "вход" => {
            |bytes| wire::read::<Entry>(bytes).map(|value| (value.show(), wire::write(&value)))
        }
        "приветствие" => attempt::<Hello>,
        "подтверждение пары" => attempt::<Agree>,
        "сообщение К1" => |bytes| message(Class::Consensus, bytes),
        "сообщение К2" => |bytes| message(Class::Settlement, bytes),
        "сообщение К3" => |bytes| message(Class::Client, bytes),
        "сообщение К4" => |bytes| message(Class::History, bytes),
        "сообщение К5" => |bytes| message(Class::Bulk, bytes),
        "сообщение К6" => |bytes| message(Class::Address, bytes),
        _ => panic!("неизвестный вид: {kind}"),
    }
}

pub fn samples() -> Json {
    Json::read(include_str!("../../../docs/d2/format-samples.json"))
}

pub fn sample<T: Kind>(name: &str) -> T {
    read(&samples().at("образцы").at(name).at("hex").hex()).unwrap()
}

pub fn vote_samples() -> Json {
    Json::read(include_str!("../../../docs/d2/format-votes-samples.json"))
}

pub fn answer<T>(reading: &Result<T, Refusal>) -> &'static str {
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
    for (file, count) in [
        (samples(), 59),
        (vote_samples(), 49),
        (net_samples(), 78),
        (move_samples(), 103),
        (trust_samples(), 7),
    ] {
        let samples = file.at("образцы").map();
        assert_eq!(samples.len(), count);
        for (name, sample) in samples {
            let bytes = sample.at("hex").hex();
            assert_eq!(bytes.len(), sample.at("длина").number(), "{name}");
            let (fields, again) = reader(sample.at("вид").text())(&bytes).expect(name);
            if name == "К6 запись адреса" || SHUFFLED.contains(&name.as_str()) {
                // «адреса» в файле показаны последними, а в байтах стоят сразу после ключа. Так же и поля намерений переноса.
                assert_eq!(fields.sorted(), sample.at("поля").sorted());
            } else {
                assert_eq!(&fields, sample.at("поля"), "{name}");
            }
            assert_eq!(again, bytes, "{name}");
        }
    }
}

/// READ называет позицию журнала перед собой: docs/adr/0009-ledger-identity.md#committee.
#[test]
fn every_read_names_the_position_before_it() {
    fn walk(json: &Json, found: &mut Vec<(usize, usize)>) {
        match json {
            Json::Map(fields) => {
                let content = fields.iter().find(|(name, _)| name == "содержание");
                if let Some((_, Json::List(content))) = content
                    && matches!(&content[0], Json::Text(kind) if kind == "READ")
                {
                    found.push((json.at("seq").number(), content[1].at("position").number()));
                }
                fields.iter().for_each(|(_, field)| walk(field, found));
            }
            Json::List(items) => items.iter().for_each(|item| walk(item, found)),
            _ => {}
        }
    }
    let mut found = Vec::new();
    for file in [samples(), net_samples(), move_samples()] {
        walk(&file, &mut found);
    }
    assert_eq!(
        found,
        [
            (110, 109),
            (110, 109),
            (75, 74),
            (19, 18),
            (19, 18),
            (19, 18)
        ]
    );
}

/// Правки к образцам: вид отказа или «принято» с теми же байтами при записи.
fn compare_edits(samples: &Json, file: &Json, expected_count: usize) {
    assert_eq!(file.at("редакция"), &Json::Number(1));
    let mut count = 0;
    for (name, edits) in file.at("правки").map() {
        let sample = samples.at("образцы").at(name);
        let (good, read) = (sample.at("hex").hex(), reader(sample.at("вид").text()));
        count += compare_edits_of(name, &good, read, edits);
    }
    assert_eq!(count, expected_count);
}

/// Правки одной записи. Возвращает их число.
pub fn compare_edits_of(
    name: &str,
    good: &[u8],
    read: fn(&[u8]) -> Reading,
    edits: &Json,
) -> usize {
    for edit in edits.list() {
        let [field, at, cut, put, length, expected] = edit.list() else {
            panic!("{name}: шесть полей у правки")
        };
        let (at, mut bad) = (at.number(), good.to_vec());
        bad.splice(at..at + cut.number(), put.hex());
        assert_eq!(bad.len(), length.number(), "{name}");
        let reading = read(&bad);
        let place = format!("{name}: {} {at} {}", field.text(), put.text());
        assert_eq!(answer(&reading), expected.text(), "{place}");
        if let Ok((_, again)) = reading {
            assert_eq!(again, bad, "{place}");
        }
    }
    edits.list().len()
}

#[test]
fn every_damaged_sample_gets_the_expected_answer() {
    let core = Json::read(include_str!("../../../docs/d2/format-refusals.json"));
    compare_edits(&samples(), &core, 2_257);
    let votes = Json::read(include_str!("../../../docs/d2/format-votes-refusals.json"));
    compare_edits(&vote_samples(), &votes, 1_546);
    let net = Json::read(include_str!("../../../docs/d2/format-net-refusals.json"));
    compare_edits(&net_samples(), &net, 3_271);
    compare_edits(&move_samples(), &move_refusals(), 1_662);
}

/// Обрыв в любом месте — отказ. Порча любого байта — отказ или другое значение с теми же байтами.
#[test]
fn no_byte_is_ignored_and_no_value_has_a_second_form() {
    let files = [
        samples(),
        vote_samples(),
        net_samples(),
        move_samples(),
        trust_samples(),
    ];
    for (name, sample) in files.iter().flat_map(|file| file.at("образцы").map()) {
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
            version: record::Version,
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
    let (long, longer) = (wire::write(&fit), wire::write(&over));
    assert_eq!((long.len(), longer.len()), (BLOCK_MAX, BLOCK_MAX + 1));
    assert_eq!(read::<Valid<Block>>(&long).as_deref(), Ok(&fit));
    assert_eq!(read::<Valid<Block>>(&longer), Err(Refusal::Limit));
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
    let sum = End::Sum(Tail::Value(Num::new(1).unwrap()));
    assert_eq!(KeyProof::new(spent.head().clone(), sum), Err(Refusal::Link));
    assert!(KeyProof::new(spent.head().clone(), spent.end().clone()).is_ok());
}

fn vote(name: &str) -> VoteData {
    let bytes = vote_samples().at("образцы").at(name).at("hex").hex();
    read::<VoteFrame>(&bytes).unwrap().data
}

/// Вид записи журнала голосов назван в коде так же, как в описании.
#[test]
fn every_vote_record_has_the_variant_of_the_description() {
    use VoteData::*;
    use votes::{AlienMessage, Stop as Why};
    macro_rules! variants {
        ($($name:literal $case:pat,)*) => { $(assert!(matches!(vote($name), $case), $name);)* };
    }
    variants! {
        "5 подпись" Signed(_),
        "20 готовность" Ready(_),
        "22 остановка" Stop(Why::InvalidDecided(_)),
        "34 остановка" Stop(Why::AlienSignature(AlienMessage::Vote(_))),
        "остановка: чужое предложение" Stop(Why::AlienSignature(AlienMessage::Proposal(_))),
        "остановка: чужая готовность" Stop(Why::AlienSignature(AlienMessage::Ready(_))),
        "остановка: противоречие" Stop(Why::SplitHistory(_)),
        "остановка: вторая подпись" Stop(Why::SecondMessage(_)),
        "остановка: вторая готовность" Stop(Why::SecondReady(_)),
        "остановка: повтор не сошёлся" Stop(Why::ReplayMismatch(_)),
        "23 выход" Exit(_),
        "1 сводка" Summary(_),
        "3 тело блока" Block(_),
        "9 кворум предголосов" Polka(_),
        "13 сертификат раунда" RoundCertificate(_),
        "25 принятый блок" Decided(_),
        "6 вход «голос»" VoteInput(_),
        "2 вход «предложение»" ProposalInput(_),
        "8 вход «кворум»" PolkaInput(_),
        "12 вход «таймер»" TimerInput(_),
        "17 вход «отказ»" AbstainedInput(_),
        "4 вход «значение»" ValueInput(_),
    }
}

/// Поля одного типа легко перепутать, а образцы видят только имя из описания.
/// Здесь имя в коде сверено с именем в описании, значения полей различны.
macro_rules! named {
    ($value:expr; $($field:ident $label:literal,)*) => {{
        let value = $value;
        let shown = value.show();
        let fields = [$(value.$field.show()),*];
        for (i, one) in fields.iter().enumerate() {
            assert!(!fields[..i].contains(one), "равные значения");
        }
        $(assert_eq!(shown.at($label), &value.$field.show(), $label);)*
    }};
}

#[test]
fn every_field_has_the_name_of_the_description() {
    fn n<const LOW: u64>(value: u64) -> Num<8, LOW, { types::MAX }> {
        Num::new(value).unwrap()
    }
    let tag = |byte: u8| [byte; 32];
    let intent = Intent {
        source: tag(1),
        recipient: tag(2),
        amount: n(3),
        expiry: n(4),
        fee_limit: n(5),
        ..sample("намерение C1")
    };
    named!(intent; source "source", recipient "recipient", amount "amount", expiry "expiry", fee_limit "fee_limit",);
    let binding = Binding {
        epoch: n(1),
        bound_map: n(2),
        fee: n(3),
        fee_base: n(4),
        ..sample("привязка X")
    };
    named!(binding; epoch "epoch", bound_map "bound_map", fee "fee", fee_base "fee_base",);
    named!(record::Balances {
        free: n(1),
        reserved: n(2),
        order_reserved: n(3),
        pledged: n(4),
        accrued_fee: n(5),
        pending_credit: n(6),
    }; free "free", reserved "reserved", order_reserved "order_reserved", pledged "pledged",
        accrued_fee "accrued_fee", pending_credit "pending_credit",);
    named!(record::Debit { released: n(1), accrued: n(2), burned: n(3) };
        released "released", accrued "accrued", burned "burned",);
    named!(record::Height { before: n(1), after: n(2), epoch: n(3) };
        before "прежняя", after "новая", epoch "epoch",);
    let Record {
        content: record::Content::Read(read),
        ..
    } = sample("запись READ")
    else {
        panic!("не READ")
    };
    named!(record::Read { expiry: n(1), position: n(2), height: n(3), ..*read };
        expiry "expiry", position "position", height "height",);
    let Record {
        content: record::Content::Deny(deny),
        ..
    } = sample("запись DENY")
    else {
        panic!("не DENY")
    };
    named!(record::Deny { height: n(1), fee: n(2), ..*deny }; height "height", fee "fee",);
    named!(Header { parent: tag(1), root: tag(2), journal: tag(3), body: tag(4), ..sample("заголовок KA 41") };
        parent "прежний", root "корень", journal "хеш журнала", body "хеш тела",);
    let place = sample::<Header>("заголовок KA 41").place;
    named!(crate::block::Place { epoch: n(1), height: n(2), chain_id: Label::new("A").unwrap(), committee: Label::new("B").unwrap(), ..place };
        epoch "epoch", height "h", chain_id "chain_id", committee "комитет",);
    named!(crate::root::Row { start: [1; 33], end: [2; 33], root: tag(3) };
        start "начало", end "конец", root "корень",);
    named!(crate::root::OtherLeaf { path: tag(1), value: tag(2) }; path "путь", value "хеш значения",);
    named!(crate::node::Snapshot { version: record::Version, height: n(1), snapshot: tag(1), root: tag(2) };
        height "h", snapshot "хеш снимка", root "корень",);
    named!(Boundary {
        journal: tag(1),
        group: n(1),
        last: n(2),
        last_hash: tag(2),
        end_file: n(3),
        end_place: Num::new(4).unwrap(),
        first_file: n(5),
        before_first: tag(3),
        hash: tag(4),
        ..sample("граница")
    }; journal "номер журнала", group "группа", last "последняя запись", last_hash "хеш последней записи",
        end_file "файл конца", end_place "место конца", first_file "первый нужный файл",
        before_first "хеш перед ним", hash "хеш границы",);
    let body: Body = sample("тело KA 40");
    let [crate::block::Entry::Submit(submit)] = body.entries.as_slice() else {
        panic!("не подача")
    };
    named!(submit.as_ref(); permit "разрешение", appeal "обращение",);
    let point = |round, block| {
        Some(votes::Point {
            round: Num::new(round).unwrap(),
            block: tag(block),
        })
    };
    let VoteData::Signed(signed) = vote("5 подпись") else {
        panic!("не подпись")
    };
    named!(votes::Signed { locked: point(1, 1), candidate: point(2, 2), ..(**signed).clone() };
        locked "блокировка", candidate "возможное решение",);
    let VoteData::Ready(ready) = vote("20 готовность") else {
        panic!("не готовность")
    };
    named!(ready.message; block "блок", snapshot "снимок",);
    let VoteData::Stop(votes::Stop::SplitHistory(history)) = vote("остановка: противоречие")
    else {
        panic!("не противоречие")
    };
    named!(history.as_ref(); first "первый", second "второй",);
    let VoteData::Summary(summary) = vote("1 сводка") else {
        panic!("не сводка")
    };
    named!(summary.as_ref(); chain_id "chain_id", committee "комитет", genesis_id "genesis_id",);
}

macro_rules! codes {
    ($($name:ident: $($byte:literal $case:ident)*;)*) => {
        $($(assert_eq!(wire::write(&$name::$case), [$byte], stringify!($name $case));)*)*
    };
}
pub(crate) use {codes, named};

/// Коды выписаны из таблиц описания. Перепутанный вариант иначе виден только в `ledger`.
#[test]
fn every_code_has_the_byte_of_the_description() {
    use crate::block::{ProposalKind, RoundKind, VoteKind};
    use crate::record::*;
    use crate::root::BalanceName;
    use crate::votes::{ExitGround, MessageKind, ReadyKind, Timer, Validity};
    codes! {
        Priority: 1 Economy 2 Standard 3 Priority;
        Method: 1 Submit 2 Status;
        Side: 1 Sender 2 Recipient;
        Reason: 1 Replay 2 Conflict 3 Insufficient 4 Recipient 5 Limit;
        Verdict: 0 Prepared 1 Replay 2 Conflict 3 Insufficient 4 Recipient 5 Limit;
        DenyAnswer: 1 Expired 2 FeeLimit;
        ReadAnswer: 1 Pending 2 Commit 3 Abort 4 Unbound;
        Basis: 1 Complete 2 SenderRefused 3 RecipientRefused 4 Expired;
        VoteKind: 0x81 Prevote 0x82 Precommit;
        ProposalKind: 0x80 Proposal;
        RoundKind: 1 Skip 2 Precommits;
        ReadyKind: 0x83 Ready;
        MessageKind: 0x80 Proposal 0x81 Prevote 0x82 Precommit;
        ExitGround: 1 Recovered 2 BlockValid;
        Timer: 1 Propose 2 Prevote 3 Precommit;
        Validity: 1 Valid 2 Invalid;
        BalanceName: 1 Free 2 Reserved 3 OrderReserved 4 Pledged 5 AccruedFee;
    }
    let moved = || Moved {
        amount: Num::new(1).unwrap(),
    };
    let first = |posting: Posting| wire::write(&posting)[0];
    assert_eq!(first(Posting::Credit(moved())), 2);
    assert_eq!(first(Posting::Return(moved())), 3);
    assert_eq!(first(Posting::Cancel(moved())), 4);
}

/// Коды без описания байтов этот читатель не принимает. Записи 11 и 12 заняты, но байтов у них нет.
#[test]
fn codes_of_other_formats_are_refused() {
    let mut frame = write(&sample::<NodeFrame>("запись журнала: снимок"));
    for kind in 3..=255 {
        frame[12] = kind;
        assert_eq!(
            read::<NodeFrame>(&frame),
            Err(Refusal::Code),
            "рамка {kind}"
        );
    }
    let votes = vote_samples();
    let summary = votes.at("образцы").at("1 сводка").at("hex").hex();
    for kind in (0..=255).filter(|kind| !matches!(kind, 16..=24 | 32..=37)) {
        let mut frame = summary.clone();
        frame[12] = kind;
        assert_eq!(
            read::<VoteFrame>(&frame),
            Err(Refusal::Code),
            "журнал голосов {kind}"
        );
    }
    let mut record = write(&sample::<Record>("запись KA 101 HEIGHT"));
    for kind in (0..=255).filter(|kind| !matches!(kind, 1..=10 | 13..=30)) {
        record[13] = kind;
        assert_eq!(read::<Record>(&record), Err(Refusal::Code), "запись {kind}");
    }
    for kind in (0..=255).filter(|kind| !matches!(kind, 1..=3 | 16..=19)) {
        assert_eq!(
            wire::read::<Entry>(&[kind]),
            Err(Refusal::Code),
            "вход {kind}"
        );
    }
    for kind in (0..=255).filter(|kind| !matches!(kind, 1..=3 | 16..=19)) {
        assert_eq!(read::<Key>(&[kind]), Err(Refusal::Code), "ключ {kind}");
    }
}

#[test]
fn journal_hashes_match_the_samples() {
    let first: NodeFrame = sample("запись журнала: блок");
    let second: NodeFrame = sample("запись журнала: снимок");
    let boundary: Boundary = sample("граница");
    assert_eq!(first.expected_hash(&boundary.journal), first.hash);
    assert_eq!(second.expected_hash(&first.hash), second.hash);
    assert_eq!(boundary.last_hash, second.hash);
    assert_eq!(boundary.expected_hash(), boundary.hash);
    // Чужой журнал, другой номер и другая прежняя запись дают другой хеш.
    assert_ne!(first.expected_hash(&second.hash), first.hash);
    let moved = NodeFrame {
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
