//! Сверка с docs/d2/format-net-samples.json и с порчами docs/d2/format-net-refusals.json: куски, конверт, подписи, ключи.
//! Длину, поля, байты и правки одного образца сверяет `samples`. Ожидаемые ответы дала программа автора описания.

use crate::block::{Entry, Header, Index, Place, Proposal, Vote};
use crate::json::Json;
use crate::move_samples::{move_refusals, move_samples};
use crate::moves::PlanRecord;
use crate::net::*;
use crate::proof::{KeyFault, Purpose, block_id, check_key, context};
use crate::record::{Content, Ground, Hash, Own, Record, Version};
use crate::registry::*;
use crate::root::{BalanceKey, BalanceName, End, Key, KeyProof, ProofHead, Tail};
use crate::samples::{Good, answer, codes, named, reader, samples};
use crate::wire::{self, Wire};
use crate::{Kind, List, Num, Refusal, Valid, hash, read, write};
use aws_lc_rs::signature::{ML_DSA_65, ParsedPublicKey, PqdsaVerifier};
use types::Label;

const CLASSES: [Class; 7] = [
    Class::Hello,
    Class::Consensus,
    Class::Settlement,
    Class::Client,
    Class::History,
    Class::Bulk,
    Class::Address,
];

pub fn net_samples() -> Json {
    Json::read(include_str!("../../../docs/d2/format-net-samples.json"))
}

fn refusals() -> Json {
    Json::read(include_str!("../../../docs/d2/format-net-refusals.json"))
}

fn bytes_of(name: &str) -> Vec<u8> {
    net_samples().at("образцы").at(name).at("hex").hex()
}

fn sample<T: Kind>(name: &str) -> T {
    read(&bytes_of(name)).unwrap()
}

/// Сообщение по имени образца: класс стоит в начале имени.
fn method(name: &str) -> Method {
    let class = usize::from(name.as_bytes()["К".len()] - b'0');
    let message = Message::read(CLASSES[class], &bytes_of(name)).unwrap();
    message.method().clone()
}

macro_rules! body {
    ($name:literal, $case:pat => $value:expr) => {{
        let $case = method($name) else { panic!($name) };
        $value
    }};
}

fn fact(name: &str) -> Vec<u8> {
    net_samples().at("общее").at(name).hex()
}

fn label(text: &str) -> Label {
    Label::new(text).unwrap()
}

fn n<const WIDTH: usize, const LOW: u64, const HIGH: u64>(value: u64) -> Num<WIDTH, LOW, HIGH> {
    Num::new(value).unwrap()
}

type Messages = Vec<(Class, Vec<u8>)>;

/// Законченный поток. Байты приходят порциями по `step`, остаток ждёт следующей порции.
fn flow(stream: &[u8], step: usize) -> Result<Messages, Refusal> {
    let (mut joiner, mut waiting, mut out) = (Joiner::default(), Vec::new(), Vec::new());
    for part in stream.chunks(step) {
        waiting.extend_from_slice(part);
        let mut rest = &waiting[..];
        while let Some(message) = joiner.next(&mut rest)? {
            out.push(message);
        }
        assert!(rest.len() < PIECE + 8, "целый кусок остался непрочитанным");
        waiting = rest.to_vec();
    }
    joiner.finish(&waiting).map(|()| out)
}

fn cut(class: Class, message: &[u8]) -> Vec<Vec<u8>> {
    pieces(class, message).unwrap().collect()
}

#[test]
fn the_stream_gives_the_stored_messages() {
    let file = net_samples();
    let stream = file.at("общее").at("поток кусков");
    let bytes = stream.at("hex").hex();
    let messages = flow(&bytes, bytes.len()).unwrap();
    let expected = stream.at("сообщения").list();
    assert_eq!(messages.len(), expected.len());
    for ((class, message), row) in messages.iter().zip(expected) {
        let [number, length, digest] = row.list() else {
            panic!("три поля у сообщения")
        };
        assert_eq!(*class as usize, number.number());
        assert_eq!(message.len(), length.number());
        assert_eq!(hash(message[0], &message[1..])[..], digest.hex());
    }
    // Порции любой длины дают то же.
    for step in [1, 7, PIECE, PIECE + 8] {
        assert_eq!(flow(&bytes, step).as_ref(), Ok(&messages), "{step}");
    }
    let (vote, relayed) = (
        cut(messages[0].0, &messages[0].1),
        cut(messages[1].0, &messages[1].1),
    );
    assert_eq!([&relayed[0][..], &vote[0], &relayed[1]].concat(), bytes);
}

#[test]
fn every_damaged_stream_gets_the_expected_answer() {
    let file = refusals();
    let good = fact_stream();
    let edits = file.at("куски").at("правки").list();
    let streams = file.at("куски").at("потоки").list();
    assert_eq!((edits.len(), streams.len()), (75, 34));
    let edited = edits.iter().map(|edit| {
        let [field, at, cut, put, length, expected] = edit.list() else {
            panic!("шесть полей у правки")
        };
        let mut bad = good.clone();
        bad.splice(at.number()..at.number() + cut.number(), put.hex());
        assert_eq!(bad.len(), length.number());
        let place = format!("{} {} {}", field.text(), at.number(), put.text());
        (place, bad, expected.text())
    });
    let whole = streams.iter().map(|row| {
        let [name, stream, expected] = row.list() else {
            panic!("три поля у потока")
        };
        (name.text().to_owned(), stream.hex(), expected.text())
    });
    for (place, stream, expected) in edited.chain(whole) {
        for step in [1_000, usize::MAX] {
            assert_eq!(answer(&flow(&stream, step)), expected, "{place}");
        }
    }
}

fn fact_stream() -> Vec<u8> {
    net_samples().at("общее").at("поток кусков").at("hex").hex()
}

/// Списки на краю предела и за ним. Все элементы верны, поэтому отказ даёт только число или длина блока.
#[test]
fn every_list_ends_at_its_limits() {
    let (file, good) = (refusals(), net_samples());
    let rows = file.at("списки").list();
    assert_eq!(rows.len(), 56);
    compare_lists(rows, |name| {
        let sample = good.at("образцы").at(name);
        (sample.at("hex").hex(), reader(sample.at("вид").text()))
    });
}

pub fn compare_lists(rows: &[Json], good: impl Fn(&str) -> Good) {
    for row in rows {
        let [
            name,
            field,
            at,
            number,
            place,
            cut,
            times,
            width,
            parts,
            length,
            expected,
            more @ ..,
        ] = row.list()
        else {
            panic!("одиннадцать полей у списка")
        };
        let (mut bad, read) = good(name.text());
        let parts: Vec<_> = parts.list().iter().map(Json::hex).collect();
        let element = |n: usize| {
            let count = match width.number() {
                0 => format!("{n:05}").into_bytes(),
                width => n.to_be_bytes()[size_of::<usize>() - width..].to_vec(),
            };
            parts.join(&count[..])
        };
        let added: Vec<u8> = (0..times.number()).flat_map(element).collect();
        bad.splice(place.number()..place.number() + cut.number(), added);
        let number = number.number() as u32;
        bad.splice(at.number()..at.number() + 4, number.to_be_bytes());
        // Ещё одно поле, которое обязано сойтись с числом элементов.
        if let [at, put] = more {
            let put = put.hex();
            bad.splice(at.number()..at.number() + put.len(), put);
        }
        assert_eq!(bad.len(), length.number());
        let reading = read(&bad);
        let place = format!("{}: {} {number}", name.text(), field.text());
        assert_eq!(answer(&reading), expected.text(), "{place}");
        if let Ok((_, again)) = reading {
            assert!(again == bad, "{place}");
        }
    }
}

/// Класс и место называют сразу: ждать остальных байтов куска незачем.
#[test]
fn a_piece_is_refused_at_its_first_wrong_byte() {
    for (stream, expected) in [
        (&[7][..], Err(Refusal::Code)),
        (&[1, 3], Err(Refusal::Code)),
        (&[1, 2], Err(Refusal::Order)),
        (&[6], Ok(None)),
        (&[1, 1], Ok(None)),
    ] {
        assert_eq!(Joiner::default().next(&mut &stream[..]), expected);
    }
}

/// Предел класса сверяют по заголовку куска, а память берут только под пришедшие данные.
#[test]
fn a_length_costs_no_memory() {
    for class in CLASSES {
        let header = |total: u32| [&[class as u8, 1][..], &total.to_be_bytes()].concat();
        let limit = class.limit() as u32;
        for total in [0, limit + 1, u32::MAX] {
            let mut joiner = Joiner::default();
            assert_eq!(joiner.next(&mut &header(total)[..]), Err(Refusal::Limit));
            assert_eq!(joiner.memory(), 0, "{class:?} {total}");
        }
        let mut joiner = Joiner::default();
        assert_eq!(joiner.next(&mut &header(limit)[..]), Ok(None));
        assert_eq!(joiner.memory(), 0, "{class:?}");

        let message = vec![7; class.limit()];
        let parts = cut(class, &message);
        let mut joiner = Joiner::default();
        assert_eq!(joiner.next(&mut &parts[0][..]), Ok(None));
        assert!((PIECE..=2 * PIECE).contains(&joiner.memory()), "{class:?}");
        for (at, part) in parts.iter().enumerate().skip(1) {
            let ready = joiner.next(&mut &part[..]).unwrap();
            assert_eq!(ready.is_some(), at + 1 == parts.len(), "{class:?}");
            assert!(joiner.memory() <= 2 * PIECE * (at + 1), "{class:?} {at}");
        }
        let got = flow(&parts.concat(), usize::MAX);
        assert_eq!(got, Ok(vec![(class, message)]), "{class:?}");
        for length in [0, class.limit() + 1] {
            let refused = pieces(class, &vec![7; length]).err();
            assert_eq!(refused, Some(Refusal::Limit), "{class:?} {length}");
        }
    }
}

/// Семь сообщений идут вперемешку, каждое собирается само.
#[test]
fn classes_do_not_mix() {
    let message = |class: Class| vec![class as u8; 2 * PIECE + 1 + class as usize];
    let parts = CLASSES.map(|class| cut(class, &message(class)));
    let stream: Vec<u8> = (0..3)
        .flat_map(|at| parts.iter().map(move |part| part[at].clone()))
        .flatten()
        .collect();
    let expected: Messages = CLASSES.map(|class| (class, message(class))).into();
    assert_eq!(flow(&stream, usize::MAX), Ok(expected.clone()));
    assert_eq!(flow(&stream, 100), Ok(expected));
}

/// Порядок дают начала. К1 начато первым и длиннее всех, К5 начато последним и кончается первым.
#[test]
fn a_message_keeps_the_order_of_its_first_piece() {
    let parts: Vec<_> = (1..=5)
        .map(|class| cut(CLASSES[class], &vec![7; (6 - class) * PIECE]))
        .collect();
    let mut joiner = Joiner::default();
    let mut ends = Vec::new();
    for at in 0..5 {
        for part in parts.iter().filter_map(|part| part.get(at)) {
            if let Some((class, _)) = joiner.next(&mut &part[..]).unwrap() {
                let unfinished: Vec<u64> = joiner.unfinished().collect();
                ends.push((class as u64, joiner.order(), unfinished));
            }
        }
    }
    let expected = [5, 4, 3, 2, 1].map(|class| (class, class, (1..class).collect()));
    assert_eq!(ends, expected);
    let next = &cut(Class::Client, b"next")[0];
    joiner.next(&mut &next[..]).unwrap().unwrap();
    assert_eq!((joiner.order(), joiner.unfinished().count()), (6, 0));
}

/// Ответы из таблицы docs/d2/format-net.md#replies: вопрос, как он там назван, и коды.
fn replies() -> Vec<(String, Vec<u8>)> {
    let text = include_str!("../../../docs/d2/format-net.md");
    let (_, table) = text
        .split_once("| Вопрос | Подходят |\n|---|---|\n")
        .unwrap();
    let code = |cell: &str| {
        cell.trim()
            .split_once(' ')
            .unwrap()
            .0
            .parse::<u8>()
            .unwrap()
    };
    let mut rows = Vec::new();
    for row in table.lines().take_while(|row| row.starts_with('|')) {
        let (left, right) = row.trim_matches('|').split_once('|').unwrap();
        let mut answers: Vec<u8> = right.split(',').map(code).collect();
        answers.sort_unstable();
        // «15 запрос недостающего, «тело»» — один вопрос, «50 подача, 51 статус» — два.
        for question in left.replace(", «", " «").split(',') {
            rows.push((question.trim().to_string(), answers.clone()));
        }
    }
    rows
}

/// Код и таблица говорят одно. Ответ стоит в классе вопроса и называет номер, а каждый ответ образцов кому-то
/// подходит.
#[test]
fn every_answer_fits_its_question() {
    let mut messages = Vec::new();
    for (file, bytes) in [
        (net_samples(), bytes_of as fn(&str) -> Vec<u8>),
        (move_samples(), crate::move_samples::bytes_of),
    ] {
        for (name, _) in file.at("образцы").map() {
            if let Some(rest) = name.strip_prefix('К') {
                let class = CLASSES[usize::from(rest.as_bytes()[0] - b'0')];
                messages.push(Message::read(class, &bytes(name)).unwrap());
            }
        }
    }
    let rows = replies();
    assert_eq!(rows.len(), 18);
    let mut answers = vec![1];
    for question in &messages {
        let method = question.method();
        let start = match method {
            Method::Request(Request { what, .. }) => match what {
                Wanted::Body(_) => "15 запрос недостающего «тело»".into(),
                Wanted::Prevotes(_) => "15 запрос недостающего «предголоса»".into(),
            },
            _ => format!("{} ", method.code()),
        };
        let row = rows.iter().find(|row| row.0.starts_with(&start));
        let expected = row.map_or(&[][..], |row| &row.1);
        assert_eq!(method.answers(), expected, "{start}");
        for code in expected {
            let reply = messages
                .iter()
                .find(|reply| (reply.class(), reply.method().code()) == (question.class(), *code))
                .unwrap_or_else(|| panic!("нет образца ответа {code} на {start}"));
            let method = reply.method().clone();
            assert!(Message::new(question.class(), envelope(true), method).is_ok());
        }
        answers.extend(expected);
    }
    for reply in messages
        .iter()
        .filter(|reply| reply.envelope().reply_to.is_some())
    {
        assert!(answers.contains(&reply.method().code()));
    }
}

fn envelope(reply_to: bool) -> Envelope {
    Envelope {
        chain_id: label("T"),
        number: n(1),
        reply_to: reply_to.then(|| n(1)),
    }
}

/// Все коды во всех классах, с ответом и без. Тела нет: у верной пары класса и кода дальше обрыв.
#[test]
fn every_method_has_its_classes_and_reply() {
    let (net, moves) = (refusals(), move_refusals());
    let (net, moves) = (net.at("конверты").list(), moves.at("конверты").list());
    assert_eq!((net.len(), moves.len()), (444, 108));
    let rows = [net, moves].concat();
    let expected = |class: Class, code: u8, reply: bool| {
        let same = |row: &&Json| {
            let [c, k, r, _] = row.list() else {
                panic!("четыре поля у конверта")
            };
            (c.number(), k.number(), r.number())
                == (class as usize, code.into(), usize::from(reply))
        };
        rows.iter()
            .find(same)
            .map_or("код", |row| row.list()[3].text())
    };
    for class in &CLASSES[1..] {
        for code in 0..=255 {
            for reply in [false, true] {
                let mut bytes = vec![0, 1, 1, b'T', code, 0, 0, 0, 0, 0, 0, 0, 1];
                bytes.extend(if reply {
                    vec![1, 0, 0, 0, 0, 0, 0, 0, 1]
                } else {
                    vec![0]
                });
                let got = Message::read(*class, &bytes);
                let place = format!("{class:?} {code} {reply}");
                assert_eq!(answer(&got), expected(*class, code, reply), "{place}");
            }
        }
    }
}

#[test]
fn a_wrong_message_cannot_be_built() {
    let data = |length| Data::new(vec![7; length]);
    let relayed = |length| {
        Method::Relayed(Relayed {
            relay: n(1),
            data: data(length).unwrap(),
        })
    };
    let new = |class, reply, method| Message::new(class, envelope(reply), method);
    // Конверт с меткой в одну букву — 14 байт, номер пересылки и длина данных — 12.
    let limit = Class::Bulk.limit();
    let full = new(Class::Bulk, false, relayed(limit - 26)).unwrap();
    assert_eq!(full.write().len(), limit);
    assert_eq!(Message::read(Class::Bulk, &full.write()), Ok(full));
    let over = new(Class::Bulk, false, relayed(limit - 25));
    assert_eq!(over, Err(Refusal::Limit));
    assert_eq!(
        new(Class::History, false, relayed(1)),
        Err(Refusal::Link),
        "чужой класс"
    );
    assert_eq!(
        new(Class::Bulk, true, relayed(1)),
        Err(Refusal::Link),
        "лишний ответ"
    );
    let reject = Method::Reject(Rejection::Form);
    assert_eq!(new(Class::Client, false, reject), Err(Refusal::Link));
    assert_eq!(
        (data(0), data(limit + 1)),
        (Err(Refusal::Limit), Err(Refusal::Limit))
    );
    for class in CLASSES {
        let read = |length| Message::read(class, &vec![0; length]);
        assert_eq!(read(class.limit() + 1), Err(Refusal::Limit), "{class:?}");
        assert_eq!(read(class.limit()), Err(Refusal::Version), "{class:?}");
    }
}

/// Приветствие и подтверждение идут без конверта, но предел класса 0 действует и на них.
#[test]
fn a_greeting_ends_at_its_limit() {
    let limit = Class::Hello.limit();
    for (length, expected) in [(limit, Refusal::Extra), (limit + 1, Refusal::Limit)] {
        let long = |name| {
            let mut bytes = bytes_of(name);
            bytes.resize(length, 0);
            bytes
        };
        assert_eq!(read::<Hello>(&long("приветствие P1")), Err(expected));
        assert_eq!(read::<Agree>(&long("подтверждение пары")), Err(expected));
    }
}

/// Нарушение — только одно место и два разных сообщения. Иначе честного обвинили бы ложно.
#[test]
fn an_honest_validator_is_not_accused() {
    let votes = body!("К1 нарушение, голоса", Method::Offence(Offence::Votes(two)) => two);
    let proposals =
        body!("К1 нарушение, предложения", Method::Offence(Offence::Proposals(two)) => two);
    let vote_pair = |first: &Vote, second: &Vote| {
        let (first, second) = (first.clone(), second.clone());
        Valid::new(TwoVotes { first, second }).map(drop)
    };
    let proposal_pair = |first: &Proposal, second: &Proposal| {
        let (first, second) = (first.clone(), second.clone());
        Valid::new(TwoProposals { first, second }).map(drop)
    };
    assert_eq!(vote_pair(&votes.first, &votes.second), Ok(()));
    assert_eq!(proposal_pair(&proposals.first, &proposals.second), Ok(()));

    let changes: [fn(&mut Place); 5] = [
        |place| place.genesis_id[0] ^= 1,
        |place| place.chain_id = label("Z"),
        |place| place.committee = label("Z"),
        |place| place.epoch = n(place.epoch.get() + 1),
        |place| place.height = n(place.height.get() + 1),
    ];
    for (at, change) in changes.iter().enumerate() {
        let (mut vote, mut proposal) = (votes.second.clone(), proposals.second.clone());
        change(&mut vote.message.place);
        change(&mut proposal.message.place);
        // В обоих порядках: отказ даёт место, а не порядок байтов.
        for pair in [
            vote_pair(&votes.first, &vote),
            vote_pair(&vote, &votes.first),
            proposal_pair(&proposals.first, &proposal),
            proposal_pair(&proposal, &proposals.first),
        ] {
            assert_eq!(pair, Err(Refusal::Link), "{at}");
        }
    }
    // Одно сообщение с двумя верными подписями: ML-DSA подписывает со случайным числом.
    let (mut vote, mut proposal) = (votes.first.clone(), proposals.first.clone());
    vote.signature[0] ^= 1;
    proposal.signature[0] ^= 1;
    for pair in [
        vote_pair(&votes.first, &vote),
        vote_pair(&vote, &votes.first),
        proposal_pair(&proposals.first, &proposal),
        proposal_pair(&proposal, &proposals.first),
    ] {
        assert_eq!(pair, Err(Refusal::Link), "одно сообщение");
    }
}

/// Таблицы методов описания: какие записи может нести подтверждение.
#[test]
fn every_proof_carries_its_records() {
    let prepared = body!("К2 подготовка", Method::Prepare(prepared) => prepared);
    let mut codes = Vec::new();
    for file in [samples(), net_samples(), move_samples()] {
        for (name, sample) in file.at("образцы").map() {
            if sample.at("вид").text() != "запись роли" {
                continue;
            }
            let record: Record = read(&sample.at("hex").hex()).unwrap();
            let code = wire::write(&record.content)[0];
            let mut confirmation = prepared.proof.confirmation.clone();
            confirmation.path.record = record;
            macro_rules! carries {
                ($($proof:ident $allowed:pat,)*) => {$(
                    let proof = $proof { confirmation: confirmation.clone() };
                    let expected = if matches!(code, $allowed) { Ok(()) } else { Err(Refusal::Link) };
                    assert_eq!(Valid::new(proof).map(drop), expected, "{} {name}", stringify!($proof));
                )*};
            }
            // Коды: 1 BIND, 2 LINK, 3 DENY, 4 READ, 5 PREPARE, 6 REFUSE, 9 RESULT, 10 APPLY, 17 POINT,
            // 13 PLAN любого вида, 20 MAP, 21 MOVE_CANCEL, 26 BORDER, 27 MOVED, 29 WINDOW_END.
            carries! {
                BindProof 1,
                TestimonyProof 5 | 6,
                OutcomeProof 9,
                ApplyProof 10,
                AnswerProof 1..=4,
                CheckpointProof 17,
                MoveProof 13 | 20 | 21 | 26 | 27 | 29,
            }
            codes.push(code);
        }
    }
    codes.sort_unstable();
    codes.dedup();
    let every: Vec<u8> = (1..=10).chain(13..=30).collect();
    assert_eq!(codes, every, "образец есть у каждой записи");
}

/// Метка из плана переноса ещё не комитет: ни реестром, ни в карте её назвать нельзя.
#[test]
fn a_planned_committee_is_not_there_yet() {
    let mut genesis = Genesis::clone(&sample::<Valid<Genesis>>("genesis"));
    let mut plan = genesis.plans.as_slice()[0].clone();
    (plan.kind, plan.committee) = (PlanKind::Move, label("KC"));
    genesis.plans = Valid::new(List::new(vec![plan]).unwrap()).unwrap();
    assert_eq!(Valid::new(genesis.clone()).map(drop), Ok(()));

    let registry = Genesis {
        registry: label("KC"),
        ..genesis.clone()
    };
    assert_eq!(Valid::new(registry), Err(Refusal::Link));
    let row = MapRow {
        start: [0; 33],
        end: [0xff; 33],
        committee: label("KC"),
    };
    let rows = List::new(vec![Valid::new(row).unwrap()]).unwrap();
    genesis.map = Valid::new(rows).unwrap();
    assert_eq!(Valid::new(genesis), Err(Refusal::Link));
}

/// Файл genesis с планами на весь предел и на байт больше.
#[test]
fn a_genesis_ends_at_its_limit() {
    assert_eq!(
        read::<Valid<Genesis>>(&vec![0; GENESIS_MAX]),
        Err(Refusal::Version)
    );
    assert_eq!(
        read::<Valid<Genesis>>(&vec![0; GENESIS_MAX + 1]),
        Err(Refusal::Limit)
    );

    let genesis: Valid<Genesis> = sample("genesis");
    let members = genesis.plans.as_slice()[0].members.as_slice();
    // Пятый валидатор: свои ключи и метка оператора, которой добирают длину.
    let mut fifth = members[0].clone();
    fifth.vote_key[0] ^= 1;
    let mut node_key = fifth.node_keys.as_slice()[0].clone();
    node_key[0] ^= 1;
    fifth.node_keys = List::new(vec![node_key]).unwrap();
    let plan = |number: usize, extra: usize| {
        let operator = label(&"O".repeat(1 + extra));
        let fifth = Validator {
            operator,
            ..fifth.clone()
        };
        let team = [members, &[fifth]].concat();
        GenesisPlan {
            kind: PlanKind::Change,
            committee: label("KA"),
            number: n(number as u64 + 1),
            members: Valid::new(List::new(team).unwrap()).unwrap(),
        }
    };
    let empty = Genesis {
        plans: Valid::new(List::new(vec![]).unwrap()).unwrap(),
        ..Genesis::clone(&genesis)
    };
    let (base, size) = (wire::write(&empty).len(), wire::write(&plan(0, 0)).len());
    let count = (GENESIS_MAX - base) / size;
    let build = |total: usize| {
        let mut left = total - base - count * size;
        let plans: Vec<_> = (0..count)
            .map(|at| {
                let extra = left.min(31);
                left -= extra;
                plan(at, extra)
            })
            .collect();
        assert_eq!(left, 0);
        Genesis {
            plans: Valid::new(List::new(plans).unwrap()).unwrap(),
            ..empty.clone()
        }
    };
    let over = build(GENESIS_MAX + 1);
    assert_eq!(Valid::new(over), Err(Refusal::Limit));
    let full = Valid::new(build(GENESIS_MAX)).unwrap();
    let bytes = write(&full);
    assert_eq!(bytes.len(), GENESIS_MAX);
    assert_eq!(read(&bytes), Ok(full));
}

#[test]
fn identifiers_match_the_samples() {
    assert_eq!(genesis_id(&sample("genesis"))[..], fact("genesis ID"));
    let key = Box::new(fact("ключ узла KA 0").try_into().unwrap());
    assert_eq!(node_id(&key)[..], fact("ID узла KA 0"));
    let checkpoint = body!("К4 точка", Method::Checkpoint(CheckpointAnswer::Found(found)) => found);
    let header = &checkpoint.proof.confirmation.source.header;
    assert_eq!(block_id(header)[..], fact("ID точки 1"));
}

/// Заголовок блока реестра на высоте 9.
fn registry_header() -> Header {
    let stale = body!("К2 STALE_MAP", Method::StaleMap(stale) => stale);
    stale.source.header.clone()
}

/// Назначение, ключ, сообщение и подпись.
pub type Signed = (Purpose, Vec<u8>, Vec<u8>, Vec<u8>);

/// Подпись сходится только на собранных байтах и только со своим назначением.
#[test]
fn signed_bytes_have_valid_signatures() {
    let team = net_samples()
        .at("общее")
        .at("валидаторы")
        .at("KA 1")
        .clone();
    let voter = |index: Index| team.list()[index.get() as usize].hex();
    let mut signed: Vec<Signed> = Vec::new();

    let ready = body!("К1 готовность", Method::Ready(ready) => ready);
    let message = write(&ready.message);
    signed.push((
        Purpose::Ready,
        voter(ready.index),
        message.clone(),
        ready.signature.to_vec(),
    ));
    let Entry::Ready(entry) = wire::read(&bytes_of("вход «готовность»")).unwrap()
    else {
        panic!("не готовность")
    };
    let built = write(&entry.message(&registry_header()));
    assert_eq!(built, message, "то же, что подписал валидатор");
    // В образце эпоха и номер плана равны, поэтому перестановку видно только здесь.
    let mut other = ReadyEntry::clone(&entry);
    (other.ready.epoch, other.ready.number) = (n(5), n(6));
    let other = other.message(&registry_header());
    assert_eq!((other.place.epoch, other.plan), (n(5), n(6)));
    for one in entry.signatures.as_slice() {
        signed.push((
            Purpose::Ready,
            voter(one.index),
            built.clone(),
            one.signature.to_vec(),
        ));
    }
    let address = body!("К6 запись адреса", Method::Address(address) => address);
    signed.push((
        Purpose::Address,
        address.message.key.to_vec(),
        write(&address.message),
        address.signature.to_vec(),
    ));
    for name in [
        "К4 ответ: точка",
        "К4 ответ: сеть стоит",
        "К4 ответ: время",
        "К4 ответ: нет такой точки",
    ] {
        let Method::SourceAnswer(answer) = method(name) else {
            panic!("{name}")
        };
        signed.push((
            Purpose::Source,
            fact("ключ источника"),
            write(&answer.message),
            answer.signature.to_vec(),
        ));
    }
    for name in ["К3 чтение среза, новый", "К3 чтение среза, одна сторона"]
    {
        let Method::ReadSlice(slice) = method(name) else {
            panic!("{name}")
        };
        signed.push((
            Purpose::Slice,
            slice.permit.key.to_vec(),
            write(&slice.question),
            slice.permit.signature.to_vec(),
        ));
    }
    assert_eq!(signed.len(), 11);
    compare_signatures(&signed);
}

/// Подпись сходится только на своих байтах и только со своим назначением.
pub fn compare_signatures(signed: &[Signed]) {
    for (at, (purpose, key, message, signature)) in signed.iter().enumerate() {
        let key = ParsedPublicKey::new(&ML_DSA_65, key).unwrap();
        let verifier = PqdsaVerifier::new(&key).unwrap();
        let holds = |purpose: Purpose, message: &[u8]| {
            let context = context(purpose);
            verifier
                .verify_with_context(message, &context, signature)
                .is_ok()
        };
        assert!(holds(*purpose, message), "{at}");
        assert_eq!(message[0], *purpose as u8, "{at}");
        for other in [
            Purpose::Ready,
            Purpose::Address,
            Purpose::Source,
            Purpose::Slice,
            Purpose::Checked,
            Purpose::Moving,
            Purpose::Copy,
            Purpose::Precommit,
        ] {
            let is_own = other as u8 == *purpose as u8;
            assert_eq!(holds(other, message), is_own, "{at} {}", other as u8);
        }
        let mut bad = message.clone();
        *bad.last_mut().unwrap() ^= 1;
        assert!(!holds(*purpose, &bad), "{at}");
    }
}

/// Доказательство сходится с корнем заголовка. Порча байта, спрос о другом ключе и чужой корень — нет.
fn proves(name: &str, proof: &KeyProof, wanted: &Key, root: &Hash) {
    assert_eq!(check_key(proof, wanted, root), Ok(()), "{name}");
    let sibling = proof.head().siblings.as_slice()[0];
    assert_eq!(check_key(proof, wanted, &sibling), Err(KeyFault::Root));
    let good = write(proof);
    let (tail, siblings) = (
        wire_tail(proof),
        proof.head().siblings.as_slice().len() * 32,
    );
    let start = good.len() - tail - siblings;
    let step = if good.len() < 1_000 { 1 } else { 17 };
    for at in (start..start + siblings).chain((good.len() - tail..good.len()).step_by(step)) {
        let mut bad = good.clone();
        bad[at] ^= 1;
        if let Ok(bad) = read::<KeyProof>(&bad) {
            assert!(check_key(&bad, wanted, root).is_err(), "{name}: байт {at}");
        }
    }
}

/// Длина конца доказательства: код и значение.
fn wire_tail(proof: &KeyProof) -> usize {
    match proof.end().bytes() {
        Tail::Value(value) => 1 + value.len(),
        _ => panic!("ключ без значения"),
    }
}

#[test]
fn registry_keys_prove_their_values() {
    use crate::record::Nothing;
    let root = registry_header().root;
    let committee = |name| OfCommittee {
        committee: label(name),
    };
    for (name, wanted) in [
        ("карта", Key::Map(Nothing {})),
        ("реестр", Key::Registry(Nothing {})),
        ("комитет KA", Key::Committee(committee("KA"))),
        ("комитет KB", Key::Committee(committee("KB"))),
        ("комитет REG", Key::Committee(committee("REG"))),
        ("план KA", Key::Plan(committee("KA"))),
    ] {
        let name = format!("доказательство: {name}");
        let proof: KeyProof = sample(&name);
        proves(&name, &proof, &wanted, &root);
        let other = Key::Plan(committee("KB"));
        assert_eq!(check_key(&proof, &other, &root), Err(KeyFault::Path));
    }
    let stale = body!("К2 STALE_MAP", Method::StaleMap(stale) => stale);
    proves(
        "К2 STALE_MAP",
        &stale.proof.proof,
        &Key::Map(Nothing {}),
        &root,
    );
    let found = body!("К4 ключ", Method::Key(KeyAnswer::Found(found)) => found);
    let question = body!("К4 запрос ключа", Method::AskKey(question) => question);
    let own_root = &found.source.header.root;
    proves("К4 ключ", &found.proof, &question.key, own_root);
}

/// Пять остатков среза лежат в порядке имён и сходятся с корнем источника.
#[test]
fn a_slice_proves_five_balances() {
    use BalanceName::*;
    let slice = body!("К3 срез", Method::Slice(slice) => slice);
    let names = [Free, Reserved, OrderReserved, Pledged, AccruedFee];
    for (name, branch) in names.into_iter().zip(&slice.balances.0) {
        let key = Key::Balance(BalanceKey {
            position: slice.position.clone(),
            name,
        });
        let head = ProofHead {
            version: Version,
            key: key.clone(),
            roots: slice.roots.clone(),
            siblings: branch.siblings.clone(),
        };
        let proof = KeyProof::new(head, End::Sum(branch.end.clone())).unwrap();
        let root = &slice.source.header.root;
        assert_eq!(check_key(&proof, &key, root), Ok(()), "{name:?}");
    }
}

/// Вариант назван в коде так же, как в описании.
#[test]
fn every_message_has_the_variant_of_the_description() {
    macro_rules! variants {
        ($($name:literal $case:pat,)*) => { $(assert!(matches!(method($name), $case), $name);)* };
    }
    variants! {
        "К2 перегрузка" Method::Overload(_),
        "К1 предложение" Method::Proposal(_),
        "К1 голос" Method::Vote(_),
        "К1 кворум предголосов" Method::Prevotes(_),
        "К1 сертификат раунда" Method::RoundCertificate(_),
        "К1 сертификат высоты" Method::Decision(_),
        "К1 запрос тела" Method::Request(Request { what: Wanted::Body(_), .. }),
        "К1 запрос предголосов" Method::Request(Request { what: Wanted::Prevotes(_), .. }),
        "К1 тело блока" Method::Block(_),
        "К1 готовность" Method::Ready(_),
        "К1 нарушение, предложения" Method::Offence(Offence::Proposals(_)),
        "К1 нарушение, голоса" Method::Offence(Offence::Votes(_)),
        "К2 подготовка" Method::Prepare(_),
        "К2 свидетельство" Method::Testify(_),
        "К2 запрос итога" Method::AskOutcome(_),
        "К2 итог" Method::Outcome(_),
        "К2 применение" Method::Applied(_),
        "К2 PENDING" Method::Pending(Pending::Operation(_)),
        "К3 PENDING, срез" Method::Pending(Pending::Slice(_)),
        "К2 STALE_MAP" Method::StaleMap(_),
        "К3 подача" Method::Submit(_),
        "К3 статус" Method::Status(_),
        "К3 ответ записью" Method::Answer(_),
        "К3 срез" Method::Slice(_),
        "К3 отказ" Method::Reject(_),
        "К4 запрос истории" Method::AskHistory(_),
        "К4 история" Method::History(History::Block(_)),
        "К4 истории нет" Method::History(History::Absent(_)),
        "К4 запрос головы" Method::AskHead(_),
        "К4 голова, начало" Method::Head(Head::Start(_)),
        "К4 голова" Method::Head(Head::Head(_)),
        "К4 голова, не слежу" Method::Head(Head::Unfollowed(_)),
        "К4 вопрос: последняя точка" Method::AskSource(AskSource { question: SourceQuestion::Latest(_), .. }),
        "К4 вопрос: точка" Method::AskSource(AskSource { question: SourceQuestion::Checkpoint(_), .. }),
        "К4 вопрос: время" Method::AskSource(AskSource { question: SourceQuestion::Time(_), .. }),
        "К4 вопрос: сеть стоит" Method::AskSource(AskSource { question: SourceQuestion::Halted(_), .. }),
        "К4 запрос точки назад" Method::AskCheckpoint(_),
        "К4 точка" Method::Checkpoint(CheckpointAnswer::Found(_)),
        "К4 точки нет" Method::Checkpoint(CheckpointAnswer::Absent(_)),
        "К4 запрос ключа" Method::AskKey(_),
        "К4 ключ" Method::Key(KeyAnswer::Found(_)),
        "К4 ключа нет" Method::Key(KeyAnswer::Absent(_)),
        "К5 пересылаемые данные" Method::Relayed(_),
        "К6 запись адреса" Method::Address(_),
        "К6 запрос пересылки" Method::AskRelay(_),
        "К6 ответ о пересылке" Method::RelayAnswer(_),
    }
    let slice = |name| match method(name) {
        Method::ReadSlice(read) => read.question.slice,
        _ => panic!("{name}"),
    };
    assert!(matches!(
        slice("К3 чтение среза, новый"),
        SliceChoice::New(_)
    ));
    let one = slice("К3 чтение среза, одна сторона");
    assert!(matches!(one, SliceChoice::OneSide(_)));
    let answer = |name| match method(name) {
        Method::SourceAnswer(answer) => answer.message.answer,
        _ => panic!("{name}"),
    };
    assert!(matches!(
        answer("К4 ответ: точка"),
        SourceAnswer::Checkpoint(_)
    ));
    assert!(matches!(
        answer("К4 ответ: сеть стоит"),
        SourceAnswer::Halted(_)
    ));
    assert!(matches!(answer("К4 ответ: время"), SourceAnswer::Time(_)));
    assert!(matches!(
        answer("К4 ответ: нет такой точки"),
        SourceAnswer::Missing(_)
    ));
    let address = body!("К6 запись адреса", Method::Address(address) => address);
    use Address::{Relay, V4, V6};
    let all = address.message.addresses.as_slice();
    assert!(matches!(all, [V4(_), V6(_), Relay(_)]));

    let content = |name| sample::<Record>(name).content;
    assert!(matches!(content("запись PLAN"), Content::Plan(_)));
    assert!(matches!(content("запись CLOSE"), Content::Close(_)));
    assert!(matches!(content("запись READY"), Content::Ready(_)));
    assert!(matches!(content("запись HANDOVER"), Content::Handover(_)));
    assert!(matches!(content("запись POINT"), Content::Checkpoint(_)));
    assert!(matches!(content("запись FREEZE"), Content::Freeze(_)));
    assert!(matches!(content("запись CANCEL"), Content::Cancel(_)));
}

/// Коды выписаны из таблиц описания.
#[test]
fn every_network_code_has_the_byte_of_the_description() {
    codes! {
        Class: 0 Hello 1 Consensus 2 Settlement 3 Client 4 History 5 Bulk 6 Address;
        HelloKind: 1 Hello;
        AgreeKind: 2 Agree;
        AddressKind: 0x86 Address;
        SourceKind: 0x87 Source;
        SliceKind: 0x88 Slice;
        Rejection: 1 IdempotencyConflict 2 Form 3 Permission;
        RelaySide: 1 To 2 From;
        RelayAnswer: 1 Agreed 2 Refused;
        ChangeKind: 1 Change;
        PlanKind: 1 Change 2 Move;
        PlanState: 1 Planned 2 Ready 3 Passed 4 Cancelled;
    }
    let limits = CLASSES.map(Class::limit);
    let (small, client, big) = (65_536, 262_144, 1_048_576);
    assert_eq!(limits, [small, big, big, client, big, big, small]);
}

/// Поля одного типа: имя в коде сверено с именем в описании.
#[test]
fn every_network_field_has_the_name_of_the_description() {
    let tag = |byte: u8| [byte; 32];
    named!(Pair { wire_v: n(1), protection_v: n(2) }; wire_v "wire_v", protection_v "protection_v",);
    let hello: Hello = sample("приветствие P1");
    named!(Limits { consensus: n(1), settlement: n(2), client: n(3), history: n(4), bulk: n(5), address: n(6) };
        consensus "К1", settlement "К2", client "К3", history "К4", bulk "К5", address "К6",);
    let pairs = |wire_v| {
        let pair = Pair {
            wire_v: n(wire_v),
            protection_v: n(1),
        };
        Valid::new(List::new(vec![pair]).unwrap()).unwrap()
    };
    named!(Agree { sent: pairs(1), received: pairs(2), ..sample("подтверждение пары") }; sent "свои", received "чужие",);
    named!(hello; genesis_id "genesis_id", pairs "пары", limits "пределы",);
    let request = body!("К1 запрос тела", Method::Request(request) => request);
    named!(Request { epoch: n(1), height: n(2), round: n(3), ..request }; epoch "epoch", height "h", round "r",);
    let two = body!("К1 нарушение, предложения", Method::Offence(Offence::Proposals(two)) => two);
    named!(TwoProposals::clone(&two); first "первое", second "второе",);
    let two = body!("К1 нарушение, голоса", Method::Offence(Offence::Votes(two)) => two);
    named!(TwoVotes::clone(&two); first "первое", second "второе",);
    let slice = body!("К3 чтение среза, новый", Method::ReadSlice(slice) => slice);
    named!(SliceQuestion { genesis_id: tag(1), node: tag(2), ..slice.question }; genesis_id "genesis_id", node "кому",);
    named!(NamedCheckpoint { number: n(1), block: tag(1) }; number "номер", block "блок",);
    named!(Halted { number: n(1), block: tag(1), time: n(2) }; number "номер", block "блок", time "время",);
    let answer = body!("К4 ответ: точка", Method::SourceAnswer(answer) => answer);
    named!(SourceMessage { genesis_id: tag(1), nonce: tag(2), ..answer.message.clone() };
        genesis_id "genesis_id", nonce "число", question "вопрос", answer "ответ",);
    let address = body!("К6 запись адреса", Method::Address(address) => address);
    named!(AddressMessage { number: n(1), expiry: n(2), ..address.message.clone() }; number "номер", expiry "срок",);
    let outcome = body!("К2 итог", Method::Outcome(outcome) => outcome);
    named!(OutcomeMessage::clone(&outcome); map "карта", outcome "итог", binding "привязка",);
    let relay = body!("К6 запрос пересылки", Method::AskRelay(relay) => relay);
    named!(relay; side "сторона", node "узел", relay "пересылка",);

    let genesis: Valid<Genesis> = sample("genesis");
    named!(Genesis::clone(&genesis); chain_id "chain_id", registry "реестр",);
    let validator = genesis.committees.as_slice()[0].members.as_slice()[0].clone();
    named!(validator; operator "оператор", vote_key "ключ голоса", weight "вес",);
    named!(MapRow { start: [1; 33], end: [2; 33], committee: label("A") }; start "начало", end "конец", committee "комитет",);
    let Content::Plan(plan) = sample::<Record>("запись PLAN").content else {
        panic!("не PLAN")
    };
    let PlanRecord::Change(plan) = *plan else {
        panic!("не смена состава")
    };
    named!(Plan { epoch: n(1), number: n(2), ..plan }; epoch "epoch", number "номер",);
    let ground = |seq| Ground::Own(Own { seq: n(seq) });
    named!(Handover { committee: label("A"), plan: ground(1), closing: ground(2), ready: ground(3), height: n(1), snapshot: tag(1) };
        plan "план", closing "закрытие", ready "готовность", height "h", snapshot "снимок",);
    named!(Close { plan: ground(1), number: n(1), snapshot: tag(1) }; plan "план", number "номер", snapshot "снимок",);
    named!(ReadyRecord { committee: label("A"), epoch: n(1), number: n(2), height: n(3), block: tag(1), snapshot: tag(2) };
        epoch "epoch", number "номер", height "h", block "блок", snapshot "снимок",);
    let Content::Checkpoint(point) = sample::<Record>("запись POINT").content else {
        panic!("не POINT")
    };
    named!(Checkpoint { number: n(1), map: n(2), ..*point }; number "номер", before "прежняя", map "карта",);
    named!(Freeze { number: n(1), snapshot: tag(1) }; number "номер", snapshot "снимок",);
    named!(Cancel { number: n(1), freeze: n(2) }; number "номер", freeze "заморозка",);
    named!(SnapshotMark { height: n(1), hash: tag(1) }; height "h", hash "хеш",);
    let proof: KeyProof = sample("доказательство: комитет KA");
    let End::Committee(Tail::Value(value)) = proof.end() else {
        panic!("не комитет")
    };
    named!(CommitteeValue { epoch: n(1), time: n(2), first: n(3), ..value.clone() };
        epoch "epoch", start "начало", time "время", first "первая",);
    named!(PlanValue { kind: PlanKind::Change, number: n(1), state: PlanState::Planned, height: n(2) };
        kind "вид", number "номер", state "состояние", height "высота",);
    named!(RegistryValue { checkpoint: n(1), height: n(2), rules_v: Version, freeze: Some(n(3)) };
        checkpoint "точка", height "высота", freeze "заморозка",);
}
