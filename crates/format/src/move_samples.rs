//! Сверка с docs/d2/format-move-samples.json и с порчами docs/d2/format-move-refusals.json: элементы снимков, подписи, коды.
//! Длину, поля, байты и правки одного образца сверяет `samples`. Ожидаемые ответы дала программа автора описания.

use crate::block::{Entry, Header};
use crate::json::Json;
use crate::moves::*;
use crate::net::{Class, Message, Method};
use crate::net_samples::{Signed, compare_lists, compare_signatures, net_samples};
use crate::proof::Purpose;
use crate::record::{Content, Ground, Nothing, Own, Position, Record};
use crate::root::Value;
use crate::samples::{Good, answer, codes, compare_edits_of, named, reader, samples};
use crate::wire::{self, Input, Wire};
use crate::{Kind, Num, Refusal, Valid, read, write};
use types::Label;

/// Поля намерения в этих записях показаны не в порядке байтов.
pub const SHUFFLED: [&str; 8] = [
    "запись KA 2 BIND",
    "запись KA 3 PREPARE",
    "запись KA 7 BIND",
    "запись KA 8 PREPARE",
    "запись KA 9 PREPARE",
    "запись KA 17 LINK",
    "запись KA 18 DENY",
    "запись KB 2 PREPARE",
];

pub fn move_samples() -> Json {
    Json::read(include_str!("../../../docs/d2/format-move-samples.json"))
}

pub fn move_refusals() -> Json {
    Json::read(include_str!("../../../docs/d2/format-move-refusals.json"))
}

pub fn bytes_of(name: &str) -> Vec<u8> {
    move_samples().at("образцы").at(name).at("hex").hex()
}

fn sample<T: Kind>(name: &str) -> T {
    read(&bytes_of(name)).unwrap()
}

fn content(name: &str) -> Content {
    sample::<Record>(name).content
}

fn method(class: Class, name: &str) -> Method {
    let message = Message::read(class, &bytes_of(name)).unwrap();
    message.method().clone()
}

fn label(text: &str) -> Label {
    Label::new(text).unwrap()
}

fn n<const WIDTH: usize, const LOW: u64, const HIGH: u64>(value: u64) -> Num<WIDTH, LOW, HIGH> {
    Num::new(value).unwrap()
}

/// Образец или «<снимок>, элемент с байта <место>»: байты и чтение. Длину элемента даёт набор порч.
fn named_bytes(file: &Json, refusals: &Json, name: &str) -> Good {
    let Some((snapshot, at)) = name.split_once(", элемент с байта ") else {
        let sample = file.at("образцы").at(name);
        return (sample.at("hex").hex(), reader(sample.at("вид").text()));
    };
    let is_same = |row: &&Json| row.list()[0].text() == name;
    let row = refusals.at("элементы").list().iter().find(is_same).unwrap();
    let (at, length) = (at.parse::<usize>().unwrap(), row.list()[1].number());
    let snapshots = file.at("общее").at("снимки");
    let bytes = snapshots.at(snapshot).at("части").hex();
    (bytes[at..at + length].to_vec(), reader("элемент снимка"))
}

/// Каждый элемент каждого снимка: поля, байты и место, где он кончился.
#[test]
fn every_snapshot_element_has_its_fields_and_bytes() {
    let file = move_samples();
    let snapshots = file.at("общее").at("снимки").map();
    assert_eq!(snapshots.len(), 7);
    let mut count = 0;
    for (name, snapshot) in snapshots {
        let bytes = snapshot.at("части").hex();
        let expected = snapshot.at("элементы").list();
        let head: Valid<SnapshotHead> = sample(&format!("голова {name}"));
        assert_eq!(head.elements.get(), expected.len() as u64, "{name}");
        assert_eq!(head.bytes.get(), bytes.len() as u64, "{name}");
        let mut input = Input::new(&bytes);
        for fields in expected {
            let before = input.rest();
            let element = Valid::<Element>::get(&mut input).unwrap();
            let own = &before[..before.len() - input.rest().len()];
            // Поля элемента «служебная» в файле показаны не в порядке байтов.
            assert_eq!(element.show().sorted(), fields.sorted(), "{name}");
            assert_eq!(write(&element), own, "{name}");
            assert_eq!(read::<Valid<Element>>(own).as_ref(), Ok(&element));
            count += 1;
        }
        assert!(input.rest().is_empty(), "{name}");
    }
    assert_eq!(count, 90);
}

#[test]
fn every_damaged_element_gets_the_expected_answer() {
    let (file, refusals) = (move_samples(), move_refusals());
    let rows = refusals.at("элементы").list();
    let count: usize = rows
        .iter()
        .map(|row| {
            let [name, _, edits] = row.list() else {
                panic!("три поля у элемента")
            };
            let (good, read) = named_bytes(&file, &refusals, name.text());
            compare_edits_of(name.text(), &good, read, edits)
        })
        .sum();
    assert_eq!((rows.len(), count), (14, 439));
}

/// Обрыв элемента в любом месте — отказ. Порча любого байта — отказ или другое значение с теми же байтами.
#[test]
fn no_byte_of_an_element_is_ignored() {
    let (file, refusals) = (move_samples(), move_refusals());
    for row in refusals.at("элементы").list() {
        let name = row.list()[0].text();
        let (good, read) = named_bytes(&file, &refusals, name);
        let (fields, _) = read(&good).unwrap();
        let step = if good.len() < 1_200 { 1 } else { 17 };
        for at in (0..good.len()).step_by(step) {
            assert!(read(&good[..at]).is_err(), "{name}: обрыв {at}");
            let mut bad = good.clone();
            bad[at] ^= 1;
            if let Ok((other, again)) = read(&bad) {
                assert_eq!(again, bad, "{name}: байт {at}");
                assert_ne!(other, fields, "{name}: байт {at}");
            }
        }
    }
}

/// Списки и часть снимка на краю предела и за ним. Все элементы верны.
#[test]
fn every_move_list_ends_at_its_limits() {
    let (file, refusals) = (move_samples(), move_refusals());
    let rows = refusals.at("списки").list();
    assert_eq!(rows.len(), 39);
    compare_lists(rows, |name| named_bytes(&file, &refusals, name));
}

/// Запись каждого вида внутри элементов 33–35 и метода 80.
#[test]
fn only_the_listed_records_stand_inside() {
    let (file, refusals) = (move_samples(), move_refusals());
    let others = [
        ("ядро", samples()),
        ("сеть", net_samples()),
        ("перенос", file.clone()),
    ];
    let rows = refusals.at("записи").list();
    let mut accepted = 0;
    for row in rows {
        let [name, at, cut, first, source, other, length, expected] = row.list() else {
            panic!("восемь полей у записи")
        };
        let (mut bad, read) = named_bytes(&file, &refusals, name.text());
        let source = &others
            .iter()
            .find(|(name, _)| *name == source.text())
            .unwrap()
            .1;
        let record = source.at("образцы").at(other.text()).at("hex").hex();
        let put = [first.hex(), record].concat();
        bad.splice(at.number()..at.number() + cut.number(), put);
        assert_eq!(bad.len(), length.number());
        let reading = read(&bad);
        let place = format!("{}: {}", name.text(), other.text());
        assert_eq!(answer(&reading), expected.text(), "{place}");
        if let Ok((_, again)) = reading {
            assert_eq!(again, bad, "{place}");
            accepted += 1;
        }
    }
    assert_eq!((rows.len(), accepted), (116, 30));
}

/// Длину части сверяют раньше, чем читают данные, а собрать неверную часть нельзя.
#[test]
fn a_part_ends_at_its_limit() {
    for (length, expected) in [
        (0, Refusal::Limit),
        (1, Refusal::Cut),
        (PART as u32, Refusal::Cut),
        (PART as u32 + 1, Refusal::Limit),
        (u32::MAX, Refusal::Limit),
    ] {
        let got = wire::read::<PartData>(&length.to_be_bytes());
        assert_eq!(got, Err(expected), "{length}");
    }
    for (length, is_right) in [(0, false), (1, true), (PART, true), (PART + 1, false)] {
        let got = PartData::new(vec![7; length]);
        assert_eq!(got.is_ok(), is_right, "{length}");
        assert!(is_right || got == Err(Refusal::Limit));
    }
    assert_eq!(PartData::new(vec![1, 2]).unwrap().as_slice(), [1, 2]);
}

/// Нарушение правила нельзя и собрать.
#[test]
fn a_broken_move_rule_cannot_be_built() {
    let Content::Open(open) = content("запись KC 2 OPEN") else {
        panic!("не OPEN")
    };
    let same = Open {
        start: open.end,
        ..Open::clone(&open)
    };
    assert_eq!(Valid::new(same), Err(Refusal::Link));
    let key = crate::root::Key::Burned(Nothing {});
    let good = Element::Root(key.clone(), Value::Sum(n(1)));
    assert_eq!(Valid::new(good).map(drop), Ok(()));
    let alien = Value::Spent(OperationKey::get(&mut Input::new(&spent())).unwrap().op_id);
    let bad = Element::Root(key, alien);
    assert_eq!(
        Valid::new(bad),
        Err(Refusal::Link),
        "значение другого ключа"
    );
}

/// Байты любого op_id.
fn spent() -> Vec<u8> {
    [&[1][..], &[7; 64]].concat()
}

/// Заголовок блока, в котором стоит вход: «вход KA 5 …» — KA, высота 5.
fn header_of(name: &str) -> Header {
    let mut words = name.split(' ').skip(1);
    let (committee, height) = (words.next().unwrap(), words.next().unwrap());
    let height = Json::Number(height.parse().unwrap());
    let file = move_samples();
    let blocks = file.at("общее").at("ход").at(committee).list();
    let has_height = |block: &&Json| block.map()[0] == ("h".to_owned(), height.clone());
    read(
        &blocks
            .iter()
            .find(has_height)
            .unwrap()
            .at("заголовок")
            .hex(),
    )
    .unwrap()
}

#[test]
fn signed_move_bytes_have_valid_signatures() {
    let file = move_samples();
    let voter = |committee: &Label, epoch: u64, index: u64| {
        let team = format!("{} {epoch}", committee.as_str());
        let keys = file.at("общее").at("валидаторы").at(&team);
        keys.list()[index as usize].hex()
    };
    let mut signed: Vec<Signed> = Vec::new();
    let entries = file.at("образцы").map().iter();
    let entries: Vec<_> = entries
        .filter(|(_, sample)| sample.at("вид").text() == "вход")
        .collect();
    assert_eq!(entries.len(), 7);
    for (name, sample) in entries {
        let header = header_of(name);
        match wire::read::<Entry>(&sample.at("hex").hex()).unwrap() {
            Entry::Checked(entry) => {
                let message = write(&entry.message(&header));
                for one in entry.signatures.as_slice() {
                    let key = voter(&entry.committee, entry.epoch.get(), one.index.get());
                    let signature = one.signature.to_vec();
                    signed.push((Purpose::Checked, key, message.clone(), signature));
                }
            }
            Entry::Moving(entry) => {
                let message = write(&entry.message(&header));
                for one in entry.signatures.as_slice() {
                    let key = voter(&entry.committee, entry.epoch.get(), one.index.get());
                    let signature = one.signature.to_vec();
                    signed.push((Purpose::Moving, key, message.clone(), signature));
                }
            }
            Entry::Copies(entry) => {
                for one in entry.signatures.as_slice() {
                    let message = write(&entry.message(&header, one));
                    let key = voter(&one.committee, one.epoch.get(), one.index.get());
                    signed.push((Purpose::Copy, key, message, one.signature.to_vec()));
                }
            }
            _ => panic!("{name}"),
        }
    }
    assert_eq!(signed.len(), 19);
    macro_rules! message {
        ($name:literal, $case:ident, $purpose:ident) => {{
            let Method::$case(body) = method(Class::Consensus, $name) else {
                panic!($name)
            };
            let home = &body.message.home;
            let key = voter(&home.committee, home.epoch.get(), body.index.get());
            let message = write(&body.message);
            // Валидатор подписал то же, что собрано из входа блока. Сам он мог туда не попасть.
            let is_same = |one: &Signed| one.2 == message;
            assert!(signed.iter().any(is_same), $name);
            signed.push((Purpose::$purpose, key, message, body.signature.to_vec()));
        }};
    }
    message!("К1 снимок сверен", Checked, Checked);
    message!("К1 готовность к переносу", Moving, Moving);
    message!("К1 копия проверена", Copy, Copy);
    compare_signatures(&signed);
}

/// Вариант назван в коде так же, как в описании.
#[test]
fn every_move_sample_has_the_variant_of_the_description() {
    macro_rules! records {
        ($($name:literal $case:pat,)*) => { $(assert!(matches!(content($name), $case), $name);)* };
    }
    records! {
        "запись REG 11 MAP" Content::Map(_),
        "запись REG 319 MOVE_CANCEL" Content::MoveCancel(_),
        "запись REG 2 WINDOW" Content::Window(_),
        "запись REG 324 NOPLAN" Content::NoPlan(_),
        "запись REG 13 COPIES" Content::Copies(_),
        "запись KA 23 SHUT" Content::Shut(_),
        "запись KA 29 BORDER" Content::Border(_),
        "запись KA 31 MOVED" Content::Moved(_),
        "запись KA 40 REOPEN" Content::Reopen(_),
        "запись KA 6 WINDOW_END" Content::WindowEnd(_),
        "запись KC 2 OPEN" Content::Open(_),
    }
    let plan = |name| match content(name) {
        Content::Plan(plan) => *plan,
        _ => panic!("{name}"),
    };
    assert!(matches!(plan("запись REG 8 PLAN"), PlanRecord::Move(_)));
    assert!(matches!(plan("запись REG 328 PLAN"), PlanRecord::Change(_)));
    let why = |name| match content(name) {
        Content::NoPlan(record) => record.reason,
        _ => panic!("{name}"),
    };
    assert!(matches!(why("запись REG 324 NOPLAN"), Why::HotKey(_)));
    assert!(matches!(
        why("запись NOPLAN, нет диапазона"),
        Why::NoRange(_)
    ));
    assert!(matches!(why("запись NOPLAN, отложено"), Why::Delayed(_)));
    assert!(matches!(
        why("запись NOPLAN, причины больше нет"),
        Why::Over(_)
    ));

    macro_rules! messages {
        ($($class:ident $name:literal $case:pat,)*) => {
            $(assert!(matches!(method(Class::$class, $name), $case), $name);)*
        };
    }
    messages! {
        Consensus "К1 снимок сверен" Method::Checked(_),
        Consensus "К1 готовность к переносу" Method::Moving(_),
        Consensus "К1 копия проверена" Method::Copy(_),
        History "К4 запись переноса, MAP" Method::Move(_),
        History "К4 отчёт о нагрузке" Method::Load(_),
        Bulk "К5 запрос снимка по хешу" Method::AskSnapshot(AskSnapshot::Hash(_)),
        Bulk "К5 запрос снимка по месту" Method::AskSnapshot(AskSnapshot::Place(SnapshotPlace { scope: Scope::Range(_), .. })),
        Bulk "К5 запрос полного снимка" Method::AskSnapshot(AskSnapshot::Place(SnapshotPlace { scope: Scope::Committee(_), .. })),
        Bulk "К5 снимок" Method::Snapshot(SnapshotAnswer::Head(_)),
        Bulk "К5 снимка нет" Method::Snapshot(SnapshotAnswer::Absent(_)),
        Bulk "К5 запрос части" Method::AskPart(_),
        Bulk "К5 часть" Method::Part(PartAnswer::Part(_)),
        Bulk "К5 части нет" Method::Part(PartAnswer::Absent(_)),
    }
    codes! {
        MoveKind: 2 Move;
        Action: 1 Split 3 Join;
        Resource: 1 Bytes 2 Units;
        Contract: 0 Absent;
        CheckedKind: 0x89 Checked;
        MovingKind: 0x8a Moving;
        CopyKind: 0x8b Copy;
    }
    assert_eq!(wire::write(&Shift::Plus(n(1)))[0], 1);
    assert_eq!(wire::write(&Shift::Minus(n(1)))[0], 2);
}

/// Поля одного типа: имя в коде сверено с именем в описании.
#[test]
fn every_move_field_has_the_name_of_the_description() {
    let tag = |byte: u8| [byte; 32];
    let ground = |seq| Ground::Own(Own { seq: n(seq) });
    let Content::Plan(plan) = content("запись REG 17 PLAN") else {
        panic!("не PLAN")
    };
    let PlanRecord::Move(plan) = *plan else {
        panic!("не перенос")
    };
    named!(MovePlan { number: n(1), map: n(2), height: n(3), ..MovePlan::clone(&plan) };
        committee "комитет", number "номер", before "прежний", start "начало", end "конец", map "карта", height "h",);
    named!(Map { number: n(1), map: n(2), border: ground(1), scale: n(3), snapshot: tag(1) };
        number "номер", map "карта", scale "G",);
    named!(Copies { number: n(1), snapshot: tag(1), moved: ground(1) }; number "номер", snapshot "снимок", moved "переход",);
    named!(Shut { number: n(1), plan: ground(1), start: [1; 33], end: [2; 33] };
        number "номер", start "начало", end "конец",);
    named!(Border { number: n(1), shut: ground(1), scale: n(2), snapshot: tag(1) }; number "номер", scale "G",);
    named!(Moved { number: n(1), map: n(2), map_record: ground(1), border: ground(2), scale: n(3) };
        number "номер", map "карта", map_record "запись карты", border "граница", scale "G",);
    let Content::Open(open) = content("запись KC 2 OPEN") else {
        panic!("не OPEN")
    };
    named!(Open { number: n(1), map: n(2), ..Open::clone(&open) };
        number "номер", map "карта", start "начало", end "конец",);
    let Content::Window(window) = content("запись REG 2 WINDOW") else {
        panic!("не WINDOW")
    };
    let totals = Totals::clone(&window.totals);
    named!(Totals { window: n(1), used: n(2), available: n(3), ..totals.clone() };
        window "окно", used "занято", available "доступно",);
    named!(Cut::clone(totals.cut.as_ref().unwrap()); start "начало", end "конец",);
    let position = Position {
        code: crate::record::Funds,
        right: tag(1),
    };
    named!(HotKey { position, weight: n(1), used: n(2) }; weight "вес", used "занято",);
    named!(Range { start: [1; 33], end: [2; 33] }; start "начало", end "конец",);

    let home = Home {
        genesis_id: tag(9),
        chain_id: label("A"),
        committee: label("B"),
        epoch: n(9),
        rules_v: crate::record::Version,
    };
    named!(home.clone(); chain_id "chain_id", committee "комитет",);
    let algorithm = crate::record::Algorithm;
    named!(CheckedMessage { kind: CheckedKind::Checked, algorithm, home: home.clone(), plan: n(1), height: n(2), snapshot: tag(1) };
        plan "план", height "h",);
    named!(MovingMessage { kind: MovingKind::Moving, algorithm, home, plan: n(1), height: n(2), block: tag(1), snapshot: tag(2) };
        plan "план", height "h", block "блок", snapshot "снимок",);
    named!(Load { committee: label("A"), epoch: n(1), window: n(2), queue: n(3), p95: n(4), cpu: n(5), memory: n(6), traffic: n(7) };
        epoch "epoch", window "окно", queue "очередь", p95 "p95", cpu "CPU", memory "память", traffic "трафик",);
    let head: Valid<SnapshotHead> = sample("голова KA 13");
    named!(SnapshotHead { through: n(1), map: n(2), elements: n(3), bytes: n(4), ..SnapshotHead::clone(&head) };
        through "through", map "карта", elements "элементов", bytes "байт",);
    let bytes = bytes_of("вход KA 5 снимок сверен");
    let Entry::Checked(entry) = wire::read(&bytes).unwrap() else {
        panic!("не вход 17")
    };
    named!(CheckedEntry { epoch: n(1), number: n(2), height: n(3), ..CheckedEntry::clone(&entry) };
        epoch "epoch", number "номер", height "h",);
    let bytes = bytes_of("вход REG 6 готовность к переносу");
    let Entry::Moving(entry) = wire::read(&bytes).unwrap() else {
        panic!("не вход 18")
    };
    named!(MovingEntry { epoch: n(1), number: n(2), height: n(3), block: tag(1), snapshot: tag(2), ..MovingEntry::clone(&entry) };
        epoch "epoch", number "номер", height "h", block "блок", snapshot "снимок",);
}
