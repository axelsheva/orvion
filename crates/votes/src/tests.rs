//! Приёмка orvion-x09.86: образец журнала, правило подписи, перебор сбоев на модели диска и размеры.

use crate::json::Json;
use crate::model::{Extra, Model, State as Disks, explore};
use crate::{BLOCK, Error, GROUP, LOST, NUMBER, State, VoteLog, size};
use format::block::{
    BLOCK_MAX, Block, Body, Index, Place, Proposal, ProposalKind, ProposalMessage, Quorum,
    Signed as Share, Source, Vote, VoteKind, VoteMessage,
};
use format::node::Decided;
use format::proof::stop_id;
use format::record::{Algorithm, Hash, Signature, Version};
use format::votes::{
    AlienMessage, Exit, ExitGround, History, Message, Point, Ready, ReadyMessage, Replay, Stop,
    Summary, TimeoutElapsed, Timer, VoteData, VoteFrame,
};
use format::{List, Num, Valid, read, write};
use std::cell::Cell;
use std::sync::LazyLock;
use store::Journal;

type Log = VoteLog<Model, Model>;

/// Первой группе новой части нужно до четырёх блоков, подписи — один.
const SIZE: usize = 7 * BLOCK;
const ID: Hash = [7; 32];

/// Файл большой, а перебор берёт из него поля тысячи раз.
fn samples() -> &'static Json {
    static FILE: LazyLock<Json> =
        LazyLock::new(|| Json::read(include_str!("../../../docs/d2/format-votes-samples.json")));
    &FILE
}

/// Данные записи образца: по имени или по его началу — номеру.
fn sample(name: &str) -> VoteData {
    let file = samples();
    let found = file.at("образцы").map().iter().find(|(full, _)| {
        full == name
            || full
                .split_once(' ')
                .is_some_and(|(number, _)| number == name)
    });
    let (_, sample) = found.unwrap_or_else(|| panic!("нет образца {name}"));
    read::<VoteFrame>(&sample.at("hex").hex()).unwrap().data
}

fn summary() -> Summary {
    match sample("1") {
        VoteData::Summary(summary) => *summary,
        _ => panic!("первая запись — не сводка"),
    }
}

fn place(height: u64) -> Place {
    let VoteData::Signed(signed) = sample("5") else {
        panic!("не подпись")
    };
    Place {
        height: Num::new(height).unwrap(),
        ..crate::state::place(&signed.message).clone()
    }
}

/// Предголос (0) или голос (1). `target` 0 — пустой.
fn vote(height: u64, round: u64, kind: u64, target: u8) -> Message {
    Message::Vote(VoteMessage {
        kind: [VoteKind::Prevote, VoteKind::Precommit][kind as usize],
        algorithm: Algorithm,
        place: place(height),
        round: Num::new(round).unwrap(),
        target: (target > 0).then_some([target; 32]),
    })
}

fn proposal(height: u64, round: u64, block: u8) -> Message {
    Message::Proposal(ProposalMessage {
        kind: ProposalKind::Proposal,
        algorithm: Algorithm,
        place: place(height),
        round: Num::new(round).unwrap(),
        block: [block; 32],
        valid_round: None,
    })
}

fn ready(plan: u64, block: u8) -> ReadyMessage {
    let VoteData::Ready(ready) = sample("20") else {
        panic!("не готовность")
    };
    ReadyMessage {
        plan: Num::new(plan).unwrap(),
        block: [block; 32],
        ..ready.message
    }
}

fn signature(tag: u8) -> Signature {
    vec![tag; 3309].try_into().unwrap()
}

/// Голос за блок сам себе блокировка.
fn lock(message: &Message) -> Option<Point> {
    match message {
        Message::Vote(vote) if vote.kind == VoteKind::Precommit => vote.target.map(|block| Point {
            round: vote.round,
            block,
        }),
        _ => None,
    }
}

/// Подписать с меткой `tag`. Ответ — метка выданной подписи.
fn sign(log: &mut Log, message: Message, tag: u8) -> Result<Option<u8>, Error> {
    let locked = lock(&message);
    let answer = log.sign(true, message, locked, None, |_| Some(signature(tag)))?;
    Ok(answer.map(|signature| signature[0]))
}

fn sign_ready(log: &mut Log, message: ReadyMessage, tag: u8) -> Result<Option<u8>, Error> {
    let answer = log.sign_ready(true, message, |_| Some(signature(tag)))?;
    Ok(answer.map(|signature| signature[0]))
}

fn begin(model: &Model) -> Result<Log, Error> {
    let disk = model.clone();
    VoteLog::begin(model.other("keys"), ID, summary(), || {
        Journal::create_sized(disk, ID, SIZE)
    })
}

fn open(model: &Model) -> Result<Log, Error> {
    let disk = model.clone();
    VoteLog::resume(model.other("keys"), |number, each| {
        Journal::open_sized(disk, Some(number), SIZE, each)
    })
}

/// Новый журнал и диск под ним.
fn new_log() -> (Model, Log) {
    let model = Model::new(Disks::default(), "");
    let log = begin(&model).unwrap();
    (model, log)
}

/// Другая сеть, другая цепь и другой комитет.
fn foreign_places() -> [Place; 3] {
    let [mut genesis, mut chain, mut committee] = [place(61), place(61), place(61)];
    genesis.genesis_id = [9; 32];
    chain.chain_id = chain.committee.clone();
    committee.committee = committee.chain_id.clone();
    [genesis, chain, committee]
}

fn timer(height: u64, round: u64) -> VoteData {
    VoteData::TimerInput(TimeoutElapsed {
        height: Num::new(height).unwrap(),
        round: Num::new(round).unwrap(),
        timer: Timer::Prevote,
    })
}

fn stops() -> Vec<Stop> {
    let names = [
        "остановка: чужое предложение",
        "остановка: противоречие",
        "34",
        "остановка: вторая подпись",
        "остановка: вторая готовность",
        "остановка: повтор не сошёлся",
    ];
    let mut stops: Vec<Stop> = (names.iter())
        .map(|name| match sample(name) {
            VoteData::Stop(stop) => stop,
            _ => panic!("{name}: не остановка"),
        })
        .collect();
    // Свидетельство причины 3 в образцах не стоит отдельно: берут принятый блок.
    let VoteData::Decided(decided) = sample("25") else {
        panic!("не принятый блок")
    };
    stops[2] = Stop::InvalidDecided(decided);
    stops
}

/// SHA-256 данных записи без кода вида, как в образце.
fn digest(data: VoteData) -> String {
    let frame = VoteFrame {
        number: Num::new(1).unwrap(),
        data,
        hash: [0; 32],
    };
    let bytes = write(&frame);
    let data = &bytes[13..bytes.len() - 32];
    let hash = format::hash(data[0], &data[1..]);
    hash.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn text(value: String) -> Json {
    Json::Text(value)
}

fn hex(hash: &Hash) -> Json {
    text(hash.iter().map(|byte| format!("{byte:02x}")).collect())
}

fn point(point: Option<&Point>) -> Json {
    point.map_or(Json::Null, |point| {
        Json::record([
            ("r", Json::Number(point.round.get())),
            ("блок", hex(&point.block)),
        ])
    })
}

/// Состояние теми же словами, что в образце.
fn show(state: &State) -> Json {
    let told = |data: Option<VoteData>| data.map_or(Json::Null, |data| text(digest(data)));
    let polka = state.polka().map(|quorum| {
        let quorum = quorum.clone();
        VoteData::Polka(Box::new(
            Valid::new(format::votes::Polka { quorum }).unwrap(),
        ))
    });
    let certificate = state.certificate().cloned().map(Box::new);
    let inputs = state.inputs().iter().map(|input| {
        let name = match input {
            VoteData::VoteInput(_) => "вход «голос»",
            VoteData::ProposalInput(_) => "вход «предложение»",
            VoteData::PolkaInput(_) => "вход «кворум»",
            VoteData::TimerInput(_) => "вход «таймер»",
            VoteData::AbstainedInput(_) => "вход «отказ»",
            VoteData::ValueInput(_) => "вход «значение»",
            other => panic!("не вход: {other:?}"),
        };
        Json::List(vec![text(name.into()), text(digest(input.clone()))])
    });
    Json::record([
        ("первая", Json::Number(state.summary().first.get())),
        (
            "последняя подпись",
            told(state.last().cloned().map(Box::new).map(VoteData::Signed)),
        ),
        (
            "готовность",
            told(state.ready().cloned().map(Box::new).map(VoteData::Ready)),
        ),
        (
            "остановки",
            Json::List(
                state
                    .stops()
                    .iter()
                    .map(|stop| hex(&stop_id(stop)))
                    .collect(),
            ),
        ),
        ("высота", Json::Number(state.height())),
        ("раунд", Json::Number(state.round())),
        ("блокировка", point(state.locked())),
        ("возможное решение", point(state.candidate())),
        (
            "сертификат раунда",
            told(certificate.map(VoteData::RoundCertificate)),
        ),
        ("кворум", told(polka)),
        ("тела", Json::List(state.blocks().iter().map(hex).collect())),
        ("входы", Json::List(inputs.collect())),
    ])
}

/// Свернуть записи: номер части и данные.
fn fold(records: Vec<(u64, VoteData)>) -> Result<State, &'static str> {
    let mut records = records.into_iter();
    let Some((part, VoteData::Summary(summary))) = records.next() else {
        panic!("первая запись — не сводка")
    };
    let mut state = State::new(part, *summary);
    for (part, data) in records {
        state.apply(part, data)?;
    }
    Ok(state)
}

/// Записи образца с номером части каждой.
fn journal() -> Vec<(u64, VoteData)> {
    let starts = [1, 26, 35];
    (1..=38)
        .map(|n| {
            let part = starts.iter().filter(|start| **start <= n).count() as u64;
            (part, sample(&n.to_string()))
        })
        .collect()
}

#[test]
fn state_after_every_sample_record_is_the_same() {
    let file = samples();
    let expected = file.at("общее").at("журнал");
    let records = journal();
    for n in 1..=38 {
        let state = fold(records[..n].to_vec()).unwrap();
        let want = expected.at("состояние после записи").at(&n.to_string());
        assert_eq!(&show(&state), want, "после записи {n}");
    }
    for start in [26, 35] {
        let state = fold(records[start - 1..].to_vec()).unwrap();
        let want = expected.at("состояние частей с").at(&start.to_string());
        assert_eq!(&show(&state), want, "с записи {start}");
        // Удаление прежних частей даёт то же состояние, что и новый запуск.
        let mut whole = fold(records.clone()).unwrap();
        whole.drop_before(records[start - 1].0);
        assert!(whole == state, "удаление до записи {start}");
    }
}

/// Сдвинуть подпись образца или заменить в ней поле.
fn signed(message: Message, tag: u8) -> VoteData {
    let locked = lock(&message);
    VoteData::Signed(Box::new(
        Valid::new(format::votes::Signed {
            message,
            signature: signature(tag),
            locked,
            candidate: None,
        })
        .unwrap(),
    ))
}

fn ready_record(plan: u64, block: u8) -> VoteData {
    VoteData::Ready(Box::new(Ready {
        message: ready(plan, block),
        signature: signature(1),
    }))
}

fn exit_record(stop: &Stop, ground: ExitGround) -> VoteData {
    VoteData::Exit(Exit {
        stop: stop_id(stop),
        ground,
    })
}

#[test]
fn every_forbidden_record_loses_the_journal() {
    let head = |change: &dyn Fn(&mut Summary)| {
        let mut summary = summary();
        change(&mut summary);
        VoteData::Summary(Box::new(summary))
    };
    let start = head(&|_| {});
    let stop = |n: usize| stops()[n].clone();
    let foreign = |data: VoteData| {
        // Журнал другой сети: чужой становится любая запись образца.
        let other = head(&|summary| summary.genesis_id = [9; 32]);
        vec![other, data]
    };
    let vote_of = |h, r, kind, target| signed(vote(h, r, kind, target), 1);
    let mut lost = vec![
        vec![start.clone(), head(&|s| s.genesis_id = [9; 32])],
        vec![start.clone(), head(&|s| s.key[0] ^= 1)],
        vec![start.clone(), head(&|s| s.committee = s.chain_id.clone())],
        vec![start.clone(), head(&|s| s.chain_id = s.committee.clone())],
        vec![start.clone(), head(&|s| s.first = Num::new(59).unwrap())],
        vec![start.clone(), vote_of(60, 0, 1, 1), vote_of(60, 0, 0, 1)],
        vec![start.clone(), vote_of(60, 0, 0, 1), vote_of(60, 0, 0, 2)],
        vec![
            start.clone(),
            vote_of(60, 0, 0, 1),
            signed(vote(60, 0, 0, 1), 2),
        ],
        vec![start.clone(), vote_of(61, 0, 0, 1), vote_of(60, 1, 0, 1)],
        vec![start.clone(), ready_record(5, 1), ready_record(5, 2)],
        vec![start.clone(), ready_record(5, 1), ready_record(4, 1)],
        vec![start.clone(), VoteData::Stop(stop(3)), vote_of(60, 0, 0, 1)],
        vec![start.clone(), VoteData::Stop(stop(3)), ready_record(5, 1)],
        vec![start.clone(), exit_record(&stop(3), ExitGround::Recovered)],
        vec![
            start.clone(),
            VoteData::Stop(stop(3)),
            exit_record(&stop(3), ExitGround::BlockValid),
        ],
        vec![
            start.clone(),
            VoteData::Stop(stop(3)),
            exit_record(&stop(4), ExitGround::Recovered),
        ],
    ];
    // Не меньше, чем в предыдущей сводке, а не только в первой.
    lost.push(vec![
        start.clone(),
        head(&|s| s.first = Num::new(100).unwrap()),
        head(&|s| s.first = Num::new(70).unwrap()),
    ]);
    // Комитет сертификата сверяют отдельно от комитета блока.
    let VoteData::Decided(decided) = sample("25") else {
        panic!("не принятый блок")
    };
    let mut certificate = decided.certificate.clone();
    certificate.place.committee = certificate.place.chain_id.clone();
    let block = decided.block.clone();
    let decided = Valid::new(Decided { block, certificate }).unwrap();
    lost.push(vec![start.clone(), VoteData::Decided(Box::new(decided))]);
    // Чужая сеть у каждого вида записи, у которого она есть.
    for name in ["2", "3", "5", "6", "8", "9", "13", "20", "25"] {
        lost.push(foreign(sample(name)));
    }
    for (n, records) in lost.into_iter().enumerate() {
        let records = records.into_iter().map(|data| (1, data)).collect();
        assert!(fold(records).is_err(), "случай {n}");
    }
    let next_part = vec![(1, start.clone()), (2, vote_of(60, 0, 0, 1))];
    assert!(fold(next_part).is_err(), "часть без сводки");

    // Свидетельство может говорить о другой сети, а повтор прежней записи законен и после остановки.
    for stop in stops() {
        let other = foreign(VoteData::Stop(stop));
        assert!(fold(other.into_iter().map(|data| (1, data)).collect()).is_ok());
    }
    let repeated = [
        start,
        vote_of(60, 0, 0, 1),
        ready_record(5, 1),
        VoteData::Stop(stop(3)),
        vote_of(60, 0, 0, 1),
        ready_record(5, 1),
        VoteData::Stop(stop(3)),
    ];
    let state = fold(repeated.into_iter().map(|data| (1, data)).collect()).unwrap();
    assert_eq!(state.stops().len(), 1);
}

/// Каждая строка таблицы просьб: docs/d2/format-votes.md#fold.
#[test]
fn requests_follow_the_table() {
    let (model, mut log) = new_log();
    // Без допуска — отказ, и подписывать не просят. Допуск вернулся — подпись есть.
    let untouched = |_: &[u8]| panic!("подпись не нужна");
    assert!(
        log.sign(false, vote(60, 0, 0, 1), None, None, untouched)
            .unwrap()
            .is_none()
    );
    assert!(
        log.sign_ready(false, ready(5, 1), untouched)
            .unwrap()
            .is_none()
    );
    assert_eq!(sign(&mut log, vote(60, 0, 0, 1), 1).unwrap(), Some(1));
    assert_eq!(sign_ready(&mut log, ready(5, 1), 2).unwrap(), Some(2));

    // Подписывают ровно байты сообщения.
    let bytes = Cell::new(Vec::new());
    let next = vote(60, 0, 1, 0);
    log.sign(true, next.clone(), None, None, |given| {
        bytes.set(given.to_vec());
        Some(signature(3))
    })
    .unwrap();
    let Message::Vote(message) = &next else {
        panic!("не голос")
    };
    assert_eq!(bytes.take(), write(message));

    // Те же байты — прежняя подпись, также у не последней записи и после запуска.
    for mut log in [log, open(&model).unwrap()] {
        assert_eq!(sign(&mut log, vote(60, 0, 0, 1), 9).unwrap(), Some(1));
        assert_eq!(sign(&mut log, vote(60, 0, 1, 0), 9).unwrap(), Some(3));
        assert_eq!(sign_ready(&mut log, ready(5, 1), 9).unwrap(), Some(2));
        // Нет допуска — нет и повтора.
        assert!(
            log.sign(false, vote(60, 0, 0, 1), None, None, untouched)
                .unwrap()
                .is_none()
        );

        // Другой комитет: отказ без записи и остановки. Модуль подписи может отказать сам.
        let before = log.state().clone();
        for place in foreign_places() {
            let Message::Vote(mut other) = vote(61, 0, 0, 1) else {
                panic!("не голос")
            };
            other.place = place.clone();
            assert_eq!(sign(&mut log, Message::Vote(other), 9).unwrap(), None);
            let mut other = ready(6, 1);
            other.place = place;
            assert_eq!(sign_ready(&mut log, other, 9).unwrap(), None);
        }
        assert!(
            log.sign(true, vote(61, 0, 0, 1), None, None, |_| None)
                .unwrap()
                .is_none()
        );
        assert!(
            log.sign_ready(true, ready(6, 1), |_| None)
                .unwrap()
                .is_none()
        );
        assert!(*log.state() == before);
    }

    // Не позже последней, а байты другие: отказ и остановка. Дальше отказ на всё, и на повтор тоже.
    type Ask = fn(&mut Log) -> Option<u8>;
    let conflicts: [(usize, Ask); 5] = [
        (3, |log| sign(log, vote(60, 0, 1, 1), 9).unwrap()),
        (3, |log| sign(log, vote(60, 0, 0, 2), 9).unwrap()),
        (3, |log| sign(log, proposal(60, 0, 1), 9).unwrap()),
        (4, |log| sign_ready(log, ready(5, 2), 9).unwrap()),
        (4, |log| sign_ready(log, ready(4, 1), 9).unwrap()),
    ];
    for (reason, ask) in conflicts {
        let state = model.run.borrow().state.clone();
        let model = Model::new(state, "");
        let mut log = open(&model).unwrap();
        assert_eq!(ask(&mut log), None);
        for mut log in [log, open(&model).unwrap()] {
            let kept = log.state().stops();
            assert_eq!(kept.len(), 1);
            let same = std::mem::discriminant(&kept[0]) == std::mem::discriminant(&stops()[reason]);
            assert!(same);
            assert_eq!(sign(&mut log, vote(60, 0, 1, 0), 9).unwrap(), None);
            assert_eq!(sign(&mut log, vote(61, 0, 0, 1), 9).unwrap(), None);
            assert_eq!(sign_ready(&mut log, ready(5, 1), 9).unwrap(), None);
            assert_eq!(sign_ready(&mut log, ready(6, 1), 9).unwrap(), None);
        }
    }
}

/// Отложенные записи проходят границу вместе с подписью, и с прежней тоже.
#[test]
fn pending_records_pass_the_boundary_before_a_signature() {
    let (model, mut log) = new_log();
    let inputs = |model: &Model| open(model).unwrap().state().inputs().len();
    log.add(timer(60, 0)).unwrap();
    assert_eq!(inputs(&model), 0);
    sign(&mut log, vote(60, 0, 0, 1), 1).unwrap();
    assert_eq!(inputs(&model), 1);
    log.add(timer(60, 1)).unwrap();
    assert_eq!(sign(&mut log, vote(60, 0, 0, 1), 9).unwrap(), Some(1));
    assert_eq!(inputs(&model), 2);
    sign_ready(&mut log, ready(5, 1), 1).unwrap();
    log.add(timer(60, 2)).unwrap();
    assert_eq!(sign_ready(&mut log, ready(5, 1), 9).unwrap(), Some(1));
    assert_eq!(inputs(&model), 3);

    let mut other = ready(6, 1);
    other.place.genesis_id = [9; 32];
    let other = VoteData::VoteInput(Box::new(Vote {
        message: VoteMessage {
            place: other.place,
            ..match vote(60, 0, 0, 1) {
                Message::Vote(vote) => vote,
                Message::Proposal(_) => panic!("не голос"),
            }
        },
        index: Num::new(0).unwrap(),
        signature: signature(1),
    }));
    for wrong in [
        other,
        sample("1"),
        sample("5"),
        sample("20"),
        sample("22"),
        sample("23"),
    ] {
        assert!(matches!(log.add(wrong), Err(Error::Refused(_))));
    }
}

#[test]
fn stops_and_exits_survive_a_restart_at_once() {
    for stop in stops() {
        let (model, mut log) = new_log();
        log.stop(stop.clone()).unwrap();
        // Вторая остановка той же причины места не занимает.
        log.stop(stop.clone()).unwrap();
        let mut log = open(&model).unwrap();
        assert_eq!(log.state().stops(), std::slice::from_ref(&stop));
        assert_eq!(sign(&mut log, vote(60, 0, 0, 1), 1).unwrap(), None);

        let ground = if matches!(stop, Stop::InvalidDecided(_)) {
            ExitGround::BlockValid
        } else {
            let wrong = Exit {
                stop: stop_id(&stop),
                ground: ExitGround::BlockValid,
            };
            assert!(matches!(log.exit(wrong), Err(Error::Refused(_))));
            ExitGround::Recovered
        };
        let exit = Exit {
            stop: stop_id(&stop),
            ground,
        };
        log.exit(exit.clone()).unwrap();
        assert!(matches!(log.exit(exit), Err(Error::Refused(_))));
        let mut log = open(&model).unwrap();
        assert!(!log.state().is_stopped());
        assert_eq!(sign(&mut log, vote(60, 0, 0, 1), 1).unwrap(), Some(1));
    }
    // Другое свидетельство той же причины не пишут: иначе повторы однажды не поместятся в новую часть.
    let (model, mut log) = new_log();
    let mismatch = |round| {
        Stop::ReplayMismatch(Replay {
            height: Num::new(60).unwrap(),
            round: Num::new(round).unwrap(),
        })
    };
    log.stop(mismatch(1)).unwrap();
    log.stop(mismatch(2)).unwrap();
    assert_eq!(open(&model).unwrap().state().stops(), [mismatch(1)]);
    // Снята одна из двух: узел ещё стоит.
    let (model, mut log) = new_log();
    let [first, second] = [stops()[3].clone(), stops()[5].clone()];
    log.stop(first.clone()).unwrap();
    log.stop(second.clone()).unwrap();
    log.exit(Exit {
        stop: stop_id(&first),
        ground: ExitGround::Recovered,
    })
    .unwrap();
    assert_eq!(open(&model).unwrap().state().stops(), [second]);
}

#[test]
fn new_parts_and_compaction_keep_what_forbids_a_second_vote() {
    let (model, mut log) = new_log();
    sign_ready(&mut log, ready(4, 1), 4).unwrap();
    sign_ready(&mut log, ready(5, 1), 5).unwrap();
    for height in 60..80 {
        log.add(timer(height, 0)).unwrap();
        for kind in [0, 1] {
            let tag = height as u8 + kind as u8;
            assert_eq!(
                sign(&mut log, vote(height, 0, kind, 1), tag).unwrap(),
                Some(tag)
            );
        }
        assert!(
            *open(&model).unwrap().state() == *log.state(),
            "высота {height}"
        );
        log.compact(height - 1).unwrap();
        assert!(
            *open(&model).unwrap().state() == *log.state(),
            "сжатие до {height}"
        );
        // Решённая высота и всё позже на месте.
        if height > 60 {
            assert_eq!(
                sign(&mut log, vote(height - 1, 0, 1, 1), 9).unwrap(),
                Some(height as u8)
            );
        }
        assert_eq!(log.state().inputs().len(), 1);
    }
    let first = log.state().summary().first.get();
    assert!((70..=79).contains(&first), "части не удалены: {first}");
    assert!(sign_ready(&mut log, ready(5, 1), 9).unwrap() == Some(5));

    // Узел пропустил высоты: решённую называет вызывающий, а последняя подпись остаётся.
    log.compact(1_000).unwrap();
    log.stop(stops()[5].clone()).unwrap();
    log.exit(Exit {
        stop: stop_id(&stops()[5]),
        ground: ExitGround::Recovered,
    })
    .unwrap();
    for mut log in [log, open(&model).unwrap()] {
        assert_eq!(sign(&mut log, vote(79, 0, 1, 1), 9).unwrap(), Some(80));
    }
    for old in [vote(79, 0, 1, 2), vote(79, 0, 0, 2), vote(60, 0, 0, 2)] {
        let state = model.run.borrow().state.clone();
        let mut log = open(&Model::new(state, "")).unwrap();
        assert_eq!(sign(&mut log, old, 9).unwrap(), None);
        assert!(log.state().is_stopped());
    }

    // Неснятая остановка переходит из части в часть.
    let mut log = open(&model).unwrap();
    log.stop(stops()[3].clone()).unwrap();
    let start = log.journal.as_ref().unwrap().part();
    while log.journal.as_ref().unwrap().part() < start + 2 {
        log.add(sample("9")).unwrap();
        log.commit().unwrap();
    }
    log.compact(1_000).unwrap();
    assert_eq!(open(&model).unwrap().state().stops(), [stops()[3].clone()]);
    assert_eq!(log.state().stops().len(), 1);
    // Часть, где последняя подпись появилась, удалена. Запрет держит только повтор.
    log.exit(Exit {
        stop: stop_id(&stops()[3]),
        ground: ExitGround::Recovered,
    })
    .unwrap();
    for mut log in [log, open(&model).unwrap()] {
        let last = log.state().last().map(|last| last.message.clone());
        assert_eq!(last, Some(vote(79, 0, 1, 1)));
        assert_eq!(sign(&mut log, vote(79, 0, 1, 1), 9).unwrap(), Some(80));
    }
    let mut log = open(&model).unwrap();
    assert_eq!(sign(&mut log, vote(79, 0, 1, 2), 9).unwrap(), None);
    assert!(log.state().is_stopped());
}

/// Чужое сообщение под своим ключом: docs/adr/0002-bft-votes.md#loss.
#[test]
fn own_messages_are_checked_against_the_journal() {
    let alien = |message: Message| match message {
        Message::Vote(message) => AlienMessage::Vote(Box::new(Vote {
            message,
            index: Num::new(0).unwrap(),
            signature: signature(1),
        })),
        Message::Proposal(message) => AlienMessage::Proposal(Box::new(Proposal {
            message,
            index: Num::new(0).unwrap(),
            signature: signature(1),
        })),
    };
    let alien_ready = |plan, block| {
        AlienMessage::Ready(Box::new(Ready {
            message: ready(plan, block),
            signature: signature(1),
        }))
    };
    let (model, mut log) = new_log();
    for height in 60..70 {
        sign(&mut log, vote(height, 0, 0, 1), 1).unwrap();
        sign(&mut log, vote(height, 0, 1, 1), 1).unwrap();
    }
    sign_ready(&mut log, ready(4, 1), 1).unwrap();
    sign_ready(&mut log, ready(5, 1), 1).unwrap();
    log.compact(69).unwrap();
    let first = log.state().summary().first.get();
    assert!(first > 61);
    let old = vote(first - 1, 0, 0, 2);
    let old = if log.state().is_later(&old) {
        vote(60, 0, 0, 2)
    } else {
        old
    };
    for own in [
        alien(vote(69, 0, 0, 1)),
        alien(vote(69, 0, 1, 1)),
        // Записей этой высоты уже нет, сверять не с чем.
        alien(old),
        alien_ready(5, 1),
        alien_ready(4, 1),
        alien_ready(3, 9),
    ] {
        assert!(log.check_own(own).unwrap());
    }
    let mut other = ready(9, 1);
    other.place.committee = other.place.chain_id.clone();
    let other = AlienMessage::Ready(Box::new(Ready {
        message: other,
        signature: signature(1),
    }));
    assert!(matches!(log.check_own(other), Err(Error::Refused(_))));
    for place in foreign_places() {
        let Message::Vote(mut other) = vote(61, 0, 0, 1) else {
            panic!("не голос")
        };
        other.place = place;
        let result = log.check_own(alien(Message::Vote(other)));
        assert!(matches!(result, Err(Error::Refused(_))));
    }
    assert!(!log.state().is_stopped());
    for strange in [
        alien(vote(69, 0, 0, 2)),
        alien(vote(69, 1, 0, 1)),
        alien(proposal(69, 0, 1)),
        alien(vote(100, 0, 0, 1)),
        alien_ready(5, 2),
        alien_ready(6, 1),
    ] {
        let state = model.run.borrow().state.clone();
        let model = Model::new(state, "");
        assert!(!open(&model).unwrap().check_own(strange.clone()).unwrap());
        assert_eq!(
            open(&model).unwrap().state().stops(),
            [Stop::AlienSignature(strange)]
        );
    }
    // Самая первая сохранённая высота сверяется.
    let (_, mut log) = new_log();
    sign(&mut log, vote(60, 0, 0, 1), 1).unwrap();
    assert_eq!(log.state().summary().first.get(), 60);
    assert!(!log.check_own(alien(vote(60, 0, 0, 2))).unwrap());
    // Высоту 100 уже не хранят, но позже последней подписи узел ничего не подписывал.
    let (_, mut log) = new_log();
    sign(&mut log, vote(60, 0, 0, 1), 1).unwrap();
    for _ in 0..10 {
        log.add(timer(200, 0)).unwrap();
        // Высота части — наибольшая из её записей, а не последняя.
        log.add(timer(150, 0)).unwrap();
        log.commit().unwrap();
        log.compact(1_000).unwrap();
    }
    assert_eq!(log.state().summary().first.get(), 201);
    assert!(log.check_own(alien(vote(60, 0, 0, 1))).unwrap());
    assert!(!log.check_own(alien(vote(100, 0, 0, 1))).unwrap());
}

fn is_lost<T>(result: Result<T, Error>) -> bool {
    matches!(result, Err(Error::Lost(_)))
}

#[test]
fn key_without_its_journal_number_never_signs() {
    let (model, mut log) = new_log();
    sign(&mut log, vote(60, 0, 0, 1), 1).unwrap();
    drop(log);
    let state = model.run.borrow().state.clone();
    let fresh = || Model::new(state.clone(), "");

    use store::Disk;
    // Нет файла номера.
    let model = fresh();
    model.other("keys").remove(NUMBER).unwrap();
    assert!(is_lost(open(&model)));
    // Чужой номер и обрывок.
    for number in [vec![8; 32], vec![7; 31], vec![]] {
        let model = fresh();
        model.other("keys").remove(NUMBER).unwrap();
        model.other("keys").create(NUMBER, &number).unwrap();
        assert!(is_lost(open(&model)));
    }
    let model = Model::new(Disks::default(), "");
    VoteLog::create(model.clone(), model.other("keys"), ID, summary()).unwrap();
    assert!(VoteLog::open(model.clone(), model.other("keys")).is_ok());
    model.other("keys").remove(NUMBER).unwrap();
    model.other("keys").create(NUMBER, &[8; 32]).unwrap();
    assert!(is_lost(VoteLog::open(model.clone(), model.other("keys"))));
    // Нет журнала или испорчена принятая запись.
    let model = fresh();
    for name in model.list().unwrap() {
        model.clone().remove(&name).unwrap();
    }
    assert!(is_lost(open(&model)));
    let model = fresh();
    model.poke("part-000000000001", BLOCK + 100, 1);
    assert!(is_lost(open(&model)));
    assert!(is_lost(open(&model)));
    // Журнал без записей: сводка не прошла границу.
    let model = Model::new(Disks::default(), "");
    Journal::<VoteData, _>::create_sized(model.clone(), ID, SIZE).unwrap();
    model.other("keys").create(NUMBER, &ID).unwrap();
    assert!(is_lost(open(&model)));

    // Первая запись — не сводка, хотя сводка есть дальше.
    let model = Model::new(Disks::default(), "");
    let group = vec![timer(60, 0), VoteData::Summary(Box::new(summary()))];
    let journal = Journal::create_sized(model.clone(), ID, SIZE).unwrap();
    journal.commit(group, Vec::new).unwrap();
    model.other("keys").create(NUMBER, &ID).unwrap();
    assert!(is_lost(open(&model)));

    // Второй журнал тому же ключу не создают: ни при живом номере, ни при отнятом.
    let again = |model: &Model| {
        let disk = model.other("second");
        VoteLog::begin(model.other("keys"), ID, summary(), || {
            Journal::create_sized(disk, ID, SIZE)
        })
    };
    let model = fresh();
    assert!(matches!(again(&model), Err(Error::Refused(_))));
    model.other("keys").rename(NUMBER, LOST).unwrap();
    assert!(matches!(again(&model), Err(Error::Refused(_))));
    assert!(is_lost(open(&model)));

    // Ошибка чтения — не утрата: следующий запуск работает.
    let model = fresh();
    for name in [NUMBER, "part-000000000001"] {
        model.run.borrow_mut().unreadable = vec![name];
        assert!(matches!(open(&model), Err(Error::Unread(_))));
    }
    model.run.borrow_mut().unreadable.clear();
    for calls in 0.. {
        model.run.borrow_mut().unlisted = Some(calls);
        let result = open(&model);
        model.run.borrow_mut().unlisted = None;
        assert!(open(&model).is_ok(), "чтение каталога {calls}");
        if result.is_ok() {
            assert!(calls > 2, "каталог читали {calls} раз");
            break;
        }
        assert!(matches!(result, Err(Error::Unread(_))));
    }
}

/// Прогнать `act` на журнале, который почти заполнил часть, с ошибкой `fail` на каждом шаге.
fn with_every_error(
    full: bool,
    act: impl Fn(&mut Log) -> Result<(), Error>,
    check: impl Fn(&Model, &Error),
) {
    let (model, mut log) = new_log();
    for height in 60..64 {
        sign(&mut log, vote(height, 0, 0, 1), 1).unwrap();
    }
    drop(log);
    let start = model.run.borrow().state.clone();
    let mut errors = 0;
    for step in 0.. {
        let model = Model::new(start.clone(), "");
        let mut log = open(&model).unwrap();
        {
            let mut run = model.run.borrow_mut();
            run.fail = Some((run.step + step, 0));
            run.full = full;
        }
        match act(&mut log) {
            Ok(()) => break,
            Err(error) => {
                errors += 1;
                // Журнал закрыт: подписи нет и без нового запуска.
                assert!(matches!(
                    sign(&mut log, vote(90, 0, 0, 1), 9),
                    Err(Error::Refused(_))
                ));
                assert!(matches!(log.add(timer(90, 0)), Err(Error::Refused(_))));
                drop(log);
                let state = model.run.borrow().state.clone();
                check(&Model::new(state, ""), &error);
            }
        }
    }
    assert!(errors > 6, "до новой части не дошли: {errors}");
}

#[test]
fn write_errors_take_the_number_and_a_full_disk_does_not() {
    let vote_twice = |log: &mut Log| {
        for height in 70..73 {
            sign(log, vote(height, 0, 0, 1), 1)?;
        }
        log.compact(72)
    };
    let dead = |model: &Model| {
        // Номер отнят и после потери питания сразу за ошибкой.
        for state in model.run.borrow().state.power() {
            assert!(is_lost(open(&Model::new(state, ""))));
        }
        assert!(is_lost(open(model)));
        assert!(matches!(begin(model), Err(Error::Refused(_))));
    };
    with_every_error(false, vote_twice, |model, error| {
        assert!(matches!(error, Error::Disk(_)), "{error:?}");
        dead(model);
    });
    // Нехватка места бывает при создании части. Принятое цело, номер на месте.
    let kept = Cell::new(0);
    with_every_error(true, vote_twice, |model, error| match error {
        Error::Full(_) => {
            kept.set(kept.get() + 1);
            let mut log = open(model).unwrap();
            assert_eq!(sign(&mut log, vote(63, 0, 0, 1), 9).unwrap(), Some(1));
            assert!(sign(&mut log, vote(80, 0, 0, 1), 9).unwrap() == Some(9));
        }
        Error::Disk(_) => dead(model),
        other => panic!("{other:?}"),
    });
    assert!(kept.get() > 0);
    // Починка при запуске тоже пишет: после её ошибки номера нет.
    let start = {
        let (model, mut log) = new_log();
        sign(&mut log, vote(60, 0, 0, 1), 1).unwrap();
        model.run.borrow().state.clone()
    };
    for step in 0.. {
        let model = Model::new(start.clone(), "");
        model.run.borrow_mut().fail = Some((step, 0));
        if step == 0 {
            // Каталог ключа фиксируют до журнала. Журнал цел, номер на месте.
            assert!(matches!(open(&model), Err(Error::Disk(_))));
            let state = model.run.borrow().state.clone();
            assert!(open(&Model::new(state, "")).is_ok());
            continue;
        }
        match open(&model) {
            Ok(_) => {
                assert!(step > 3, "починка не писала: {step}");
                break;
            }
            Err(error) => assert!(matches!(error, Error::Disk(_)), "{error:?}"),
        }
        let state = model.run.borrow().state.clone();
        dead(&Model::new(state, ""));
    }
    // Остановку, которую не записали, помнит только отнятый номер.
    let stop = |log: &mut Log| {
        // Три маленьких остановки по группе и одна большая: в испытательную часть шесть сразу не поместятся.
        for n in [3, 4, 5, 0] {
            log.stop(stops()[n].clone())?;
        }
        Ok(())
    };
    with_every_error(true, stop, |model, error| {
        assert!(matches!(error, Error::Disk(_)), "{error:?}");
        dead(model);
    });
}

const STOPPED: [u64; 1] = [0];

/// Что проверяющий помнит о подписи: место, раунд, вид, блок и метка.
fn told(message: &Message, tag: u8) -> Vec<u64> {
    match message {
        Message::Vote(vote) => {
            let kind = u64::from(vote.kind == VoteKind::Precommit);
            let target = vote.target.map_or(0, |target| target[0]);
            vec![
                vote.place.height.get(),
                vote.round.get(),
                kind,
                target.into(),
                tag.into(),
            ]
        }
        Message::Proposal(_) => panic!("в опыте только голоса"),
    }
}

/// Одна жизнь валидатора: сверить журнал с тем, что вышло наружу, и подписать дальше.
fn life(model: &Model, votes: u64) -> Result<(), Error> {
    let life = model.run.borrow().state.life;
    let tag = life as u8 + 1;
    let mut log = open(model)?;

    // Всё, что вышло наружу, в журнале. Другое сообщение для тех же h, r и вида не подпишут.
    let sent = model.log(|log| log.sent.clone());
    let mut stopped = false;
    for one in &sent {
        if let [height, round, kind, target, tag] = one[..] {
            let message = vote(height, round, kind, target as u8);
            let kept = log
                .state()
                .signature(&message)
                .map(|signature| signature[0]);
            let dropped = !log.state().is_kept(Num::new(height).unwrap())
                && log
                    .state()
                    .last()
                    .is_some_and(|last| last.message != message);
            assert!(
                kept == Some(tag as u8) || kept.is_none() && dropped,
                "подпись потеряна: {one:?}"
            );
            assert!(
                !log.state().is_later(&vote(height, round, kind, 9)),
                "вторая подпись: {one:?}"
            );
            stopped = false;
        } else {
            stopped = true;
        }
    }
    let exiting = model.log(|log| !log.trying.is_empty());
    assert!(
        !stopped || exiting || log.state().is_stopped(),
        "остановка потеряна"
    );

    if let Some(stop) = log.state().stops().first().cloned() {
        assert_eq!(sign(&mut log, vote(1_000, 0, 0, 1), tag)?, None);
        // Выход мог пройти границу, хотя вызов не ответил.
        model.log(|log| log.trying = vec![vec![1]]);
        log.exit(Exit {
            stop: stop_id(&stop),
            ground: ExitGround::Recovered,
        })?;
    }
    let next = log.state().last().map_or(120, |last| match &last.message {
        Message::Vote(vote) => {
            vote.place.height.get() * 2 + u64::from(vote.kind == VoteKind::Precommit) + 1
        }
        Message::Proposal(_) => panic!("в опыте только голоса"),
    });
    let mut last = None;
    for at in next..next + votes {
        let (height, kind) = (at / 2, at % 2);
        let message = vote(height, 0, kind, (life % 2) as u8 + 1);
        log.add(timer(height, 0))?;
        assert_eq!(sign(&mut log, message.clone(), tag)?, Some(tag));
        model.log(|log| {
            log.trying.clear();
            log.sent.push(told(&message, tag));
        });
        assert_eq!(sign(&mut log, message.clone(), 99)?, Some(tag));
        if kind == 0 {
            log.compact(height - 1)?;
        }
        last = Some((height, kind));
    }
    if let Some((height, kind)) = last {
        assert_eq!(sign(&mut log, vote(height, 0, kind, 9), tag)?, None);
        model.log(|log| log.sent.push(STOPPED.to_vec()));
    }
    Ok(())
}

/// Журнал с одной подписью: перебор начинают с него.
fn started() -> Disks {
    let (model, mut log) = new_log();
    sign(&mut log, vote(60, 0, 0, 1), 1).unwrap();
    model.log(|log| log.sent.push(told(&vote(60, 0, 0, 1), 1)));
    model.run.take().state
}

#[test]
fn released_signatures_survive_every_fault() {
    let errors = Extra {
        error: true,
        corrupt: false,
    };
    let damage = Extra {
        error: false,
        corrupt: true,
    };
    for (name, faults, votes, extra) in [
        ("питание", 2, 3, Extra::default()),
        ("ошибка диска", 1, 6, errors),
        ("порча", 1, 6, damage),
    ] {
        let count = explore(|model| life(model, votes), started(), faults, extra);
        println!("{name}: запусков {}, утрат {}", count.starts, count.lost);
        assert!(count.starts > 100);
        assert_eq!(count.lost > 0, extra.error || extra.corrupt, "{name}");
    }
}

/// То же для готовности: на номер плана одна готовность после любого сбоя.
#[test]
fn released_readiness_survives_every_fault() {
    let life = |model: &Model| {
        let life = model.run.borrow().state.life;
        let mut log = open(model)?;
        for one in model.log(|log| log.sent.clone()) {
            let message = ready(one[0], one[1] as u8);
            let kept = log.state().ready_signature(&message).map(|sign| sign[0]);
            assert_eq!(kept, Some(one[2] as u8), "готовность потеряна: {one:?}");
            assert!(!log.state().is_later_ready(&ready(one[0], 9)));
        }
        let next = log
            .state()
            .ready()
            .map_or(1, |last| last.message.plan.get() + 1);
        for plan in next..next + 2 {
            let (block, tag) = ((life % 2) as u8 + 1, life as u8 + 1);
            assert_eq!(sign_ready(&mut log, ready(plan, block), tag)?, Some(tag));
            let told = vec![plan, block.into(), tag.into()];
            model.log(|log| log.sent.push(told));
        }
        Ok(())
    };
    let errors = Extra {
        error: true,
        corrupt: false,
    };
    let start = new_log().0.run.take().state;
    let count = explore(life, start, 1, errors);
    assert!(count.starts > 100, "{count:?}");
}

/// Создание журнала можно оборвать где угодно. Если номер у ключа есть, журнал открывается.
#[test]
fn creation_survives_every_fault() {
    let life = |model: &Model| {
        use store::Disk;
        if model.other("keys").list()?.is_empty() {
            // Каталог после прерванного создания бросают.
            let life = model.run.borrow().state.life;
            let name = ["", "first", "second", "third"][life as usize % 4];
            let disk = model.other(name);
            if !disk.list()?.is_empty() {
                return Ok(());
            }
            model.log(|log| log.trying = vec![vec![life % 4]]);
            VoteLog::begin(model.other("keys"), ID, summary(), || {
                Journal::create_sized(disk, ID, SIZE)
            })?;
            model.log(|log| log.sent = vec![vec![life % 4]]);
        } else {
            let (made, sent) = model.log(|log| (log.trying[0].clone(), log.sent.clone()));
            let disk = model.other(["", "first", "second", "third"][made[0] as usize]);
            let log = VoteLog::resume(model.other("keys"), |number, each| {
                Journal::open_sized(disk, Some(number), SIZE, each)
            });
            // Обрыв мог испортить сам файл номера. Такой ключ бросают, он ещё не голосовал.
            let torn = matches!(
                log,
                Err(Error::Lost(
                    "номер журнала испорчен" | "номер журнала не тот"
                ))
            );
            if torn && sent.is_empty() {
                return Ok(());
            }
            assert!(*log?.state() == State::new(1, summary()));
        }
        Ok(())
    };
    let count = explore(life, Disks::default(), 2, Extra::default());
    assert!(count.starts > 100 && count.lost == 0, "{count:?}");
}

/// Сто подписей — наибольший состав.
fn largest_quorum(kind: VoteKind, block: u8) -> Quorum {
    let shares = (0..100).map(|index| Share {
        index: Index::new(index).unwrap(),
        signature: signature(index as u8),
    });
    Quorum {
        version: Version,
        kind,
        algorithm: Algorithm,
        place: place(60),
        round: Num::new(0).unwrap(),
        block: [block; 32],
        signatures: Valid::new(List::new(shares.collect()).unwrap()).unwrap(),
    }
}

/// Блок, к которому нельзя добавить ни одной записи.
fn largest_decided() -> Box<Valid<Decided>> {
    let VoteData::Block(small) = sample("3") else {
        panic!("не тело блока")
    };
    let record = small.body.records.as_slice()[0].clone();
    let with = |count: usize| {
        Valid::new(Block {
            header: small.header.clone(),
            body: Body {
                records: List::new(vec![record.clone(); count]).unwrap(),
                ..small.body.clone()
            },
        })
    };
    let one = write(&with(2).unwrap()).len() - write(&with(1).unwrap()).len();
    let count = (BLOCK_MAX - write(&with(1).unwrap()).len()) / one + 1;
    assert!(with(count + 1).is_err());
    Box::new(
        Valid::new(Decided {
            block: with(count).unwrap(),
            certificate: largest_quorum(VoteKind::Precommit, 1),
        })
        .unwrap(),
    )
}

/// Шесть остановок с наибольшими свидетельствами и наибольшая группа помещаются в часть 16 МиБ.
#[test]
fn largest_group_fits_a_new_part_with_all_stops() {
    let model = Model::new(Disks::default(), "");
    let mut log = VoteLog::create(model.clone(), model.other("keys"), ID, summary()).unwrap();
    sign(&mut log, proposal(60, 0, 1), 1).unwrap();
    sign_ready(&mut log, ready(5, 1), 1).unwrap();
    let decided = largest_decided();
    let VoteData::Stop(Stop::SplitHistory(history)) = sample("остановка: противоречие")
    else {
        panic!("не противоречие")
    };
    let source = |source: &Source| {
        Valid::new(Source {
            header: source.header.clone(),
            certificate: largest_quorum(VoteKind::Precommit, 1),
        })
        .unwrap()
    };
    let history = Valid::new(History {
        first: source(&history.first),
        second: source(&history.second),
    })
    .unwrap();
    let Message::Proposal(message) = proposal(61, 0, 2) else {
        panic!("не предложение")
    };
    let evidence = [
        Stop::AlienSignature(AlienMessage::Proposal(Box::new(Proposal {
            message: message.clone(),
            index: Num::new(0).unwrap(),
            signature: signature(1),
        }))),
        Stop::SplitHistory(Box::new(history)),
        Stop::InvalidDecided(decided.clone()),
        Stop::SecondMessage(Box::new(Message::Proposal(message))),
        Stop::SecondReady(Box::new(ready(5, 2))),
        Stop::ReplayMismatch(Replay {
            height: Num::new(60).unwrap(),
            round: Num::new(0).unwrap(),
        }),
    ];
    let mut group = 0;
    // Группа растёт до предела и берёт с собой ещё одну наибольшую запись. Остановки добавляют к ней по одной.
    let record = VoteData::Decided(decided);
    let one = size(&record).unwrap();
    for stop in evidence.iter().rev() {
        while log.pending_size + one < GROUP {
            log.add(record.clone()).unwrap();
        }
        group = group.max(log.pending_size + size(&VoteData::Stop(stop.clone())).unwrap());
        log.stop(stop.clone()).unwrap();
    }
    assert!(group > GROUP, "группа не наибольшая: {group}");
    assert_eq!(log.state().stops().len(), 6);
    let part = |log: &Log| log.journal.as_ref().unwrap().part();
    let start = part(&log);
    for _ in 0..40 {
        log.add(record.clone()).unwrap();
    }
    assert!(part(&log) >= start + 2);
    let opening: usize = log
        .state()
        .opening()
        .iter()
        .map(|data| size(data).unwrap())
        .sum();
    println!("первая группа части: {opening} байт, наибольшая группа: {group} байт");
    // Эти пределы называет ADR 0003.
    assert!((1_900_000..2_000_000).contains(&opening));
    assert!(group < 6_000_000);
    let mut log = VoteLog::open(model.clone(), model.other("keys")).unwrap();
    assert_eq!(log.state().stops().len(), 6);

    // Предел проводит группу внутри `add`, и ошибка диска доходит до вызывающего.
    while log.pending_size + one < GROUP {
        log.add(record.clone()).unwrap();
    }
    let step = model.run.borrow().step;
    model.run.borrow_mut().fail = Some((step, 0));
    assert!(matches!(log.add(record), Err(Error::Disk(_))));
}
