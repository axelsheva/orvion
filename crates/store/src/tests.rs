//! Приёмка ADR 0003: перебор сбоев на модели, порча каждого байта и настоящие файлы.

use crate::disk::pause;
use crate::model::{Extra, Model, State, explore};
use crate::{
    BLOCK, BOUNDARY, COPIES, Dir, Disk, Error, FRAME, Journal, Place, SPARE, TEMPORARY, part_name,
};
use format::node::{Boundary, NodeData, Snapshot};
use format::record::{Hash, Version};
use format::votes::{ProposedValue, TimeoutElapsed, Timer, Validity, VoteData};
use format::{Num, read, write};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use std::{env, fs, io, process, thread};

/// Часть из четырёх блоков: иначе перебор не дойдёт до новой части.
const SIZE: usize = 4 * BLOCK;
const NUMBER: [u8; 32] = [7; 32];
/// С этого номера идут высоты снимков.
const SNAPSHOT: u64 = 1_000_000;

fn node(height: u64) -> NodeData {
    NodeData::Snapshot(Snapshot {
        version: Version,
        height: Num::new(height).unwrap(),
        snapshot: [1; 32],
        root: [2; 32],
    })
}

fn node_height(data: &NodeData) -> u64 {
    match data {
        NodeData::Snapshot(snapshot) => snapshot.height.get(),
        NodeData::Block(_) => panic!("блока в опыте нет"),
    }
}

fn vote(height: u64) -> VoteData {
    VoteData::TimerInput(TimeoutElapsed {
        height: Num::new(height).unwrap(),
        round: Num::new(0).unwrap(),
        timer: Timer::Propose,
    })
}

fn vote_height(data: &VoteData) -> u64 {
    match data {
        VoteData::TimerInput(timer) => timer.height.get(),
        _ => panic!("в опыте только таймеры"),
    }
}

/// Журнал и записи, которые он показал: номер части и высота.
struct Opened<D> {
    journal: Journal<D, Model>,
    seen: Vec<(u64, u64)>,
}

/// Открыть журнал и сверить его с тем, что обещано. `read` — высота записи.
macro_rules! open {
    ($model:expr, $height:expr) => {{
        let model: &Model = $model;
        let (mut seen, mut last) = (Vec::new(), None);
        let journal = Journal::open_sized(model.clone(), Some(NUMBER), SIZE, |place, data| {
            seen.push((place.part, $height(&data)));
            last = Some((place, data));
        })?;
        check(model, &seen);
        assert_eq!(journal.last(), last.as_ref().map(|(place, _)| *place));
        if let Some((place, data)) = last {
            assert_eq!(journal.read(&place)?, data);
        }
        Opened { journal, seen }
    }};
}

/// Видно всё, на что ушёл ответ, и целые группы последнего вызова. Другого нет.
fn check(model: &Model, seen: &[(u64, u64)]) {
    let heights: Vec<u64> = seen.iter().map(|(_, height)| *height).collect();
    model.log(|log| {
        let extra = (0..=log.trying.len()).find(|extra| {
            let all: Vec<_> = log.sent.iter().chain(&log.trying[..*extra]).collect();
            (0..=log.dropped).any(|from| {
                let want: Vec<u64> = all[from..].iter().copied().flatten().copied().collect();
                want == heights
            })
        });
        let Some(extra) = extra else {
            panic!(
                "принятое потеряно: видно {heights:?}, обещано {:?}, шло {:?}",
                log.sent, log.trying
            )
        };
        // После запуска ответ на эти группы повторяют.
        log.sent.extend(log.trying.drain(..).take(extra));
    });
}

/// Записать группу высот. Журнал возвращается вместе с ответом.
macro_rules! commit {
    ($model:expr, $opened:expr, $make:expr, $group:expr, $opening:expr) => {{
        let (model, group, opening): (&Model, Vec<u64>, Vec<u64>) = ($model, $group, $opening);
        let Opened { journal, mut seen } = $opened;
        let before = journal.part();
        model.log(|log| log.trying = vec![group.clone()]);
        let data = group.iter().map(|height| $make(*height)).collect();
        let journal = journal.commit(data, || {
            if !opening.is_empty() {
                model.log(|log| log.trying.insert(0, opening.clone()));
            }
            opening.iter().map(|height| $make(*height)).collect()
        })?;
        model.log(|log| log.sent.append(&mut log.trying));
        let last = journal.read(&journal.last().unwrap())?;
        assert_eq!(last, $make(*group.last().unwrap()));
        let part = journal.part();
        if part != before {
            seen.extend(opening.iter().map(|height| (part, *height)));
        }
        seen.extend(group.iter().map(|height| (part, *height)));
        Opened { journal, seen }
    }};
}

fn created() -> State {
    let model = Model::new(State::default(), "");
    Journal::<NodeData, _>::create_sized(model.clone(), NUMBER, SIZE).unwrap();
    Journal::<VoteData, _>::create_sized(model.other("votes"), NUMBER, SIZE).unwrap();
    model.run.take().state
}

/// Высоты группы. Число записей зависит от запуска: новая группа длиннее или короче забытой.
fn heights(life: u64, group: u64, plan: &[u64]) -> Vec<u64> {
    let count = plan[((group + life) % plan.len() as u64) as usize];
    (0..count)
        .map(|i| life * 10_000 + group * 1_000 + i + 1)
        .collect()
}

/// Узел: группы разной длины, новая часть с первой группой, снимок и удаление.
fn long_life(model: &Model, groups: u64) -> Result<(), Error> {
    let life = model.run.borrow().state.life;
    let mut opened = open!(model, node_height);
    loop {
        let snapshot = opened
            .seen
            .iter()
            .rev()
            .find(|(_, height)| *height >= SNAPSHOT)
            .copied();
        if let Some((part, height)) = snapshot {
            let bytes = opened.journal.snapshot(height)?;
            // Байты снимка сверяет вызывающий. Без порчи перебор такую утрату не простит.
            if bytes != height.to_be_bytes() {
                return Err(Error::Lost("снимок не тот"));
            }
            if opened.seen[0].0 < part {
                let first = opened
                    .seen
                    .iter()
                    .find(|(other, _)| *other == part)
                    .unwrap()
                    .1;
                model.log(|log| {
                    log.dropped = log.sent.iter().position(|group| group[0] == first).unwrap();
                });
                opened.journal = opened.journal.drop_before(part)?;
                opened.seen.retain(|(other, _)| *other >= part);
            }
            opened.journal = opened.journal.keep_snapshot(height)?;
        }
        let done = model.log(|log| log.sent.len() as u64);
        if done >= groups {
            return Ok(());
        }
        let opening = vec![life * 10_000 + done * 1_000 + 999];
        let mut group = heights(life, done, &[1, 80, 40]);
        if opened.journal.part() == 2 && snapshot.is_none() {
            let height = SNAPSHOT + life;
            opened.journal = opened
                .journal
                .save_snapshot(height, &height.to_be_bytes())?;
            group = vec![height];
        }
        opened = commit!(model, opened, node, group, opening);
    }
}

fn short_life(model: &Model, groups: u64) -> Result<(), Error> {
    let life = model.run.borrow().state.life;
    let mut opened = open!(model, node_height);
    for group in model.log(|log| log.sent.len() as u64)..groups {
        opened = commit!(model, opened, node, heights(life, group, &[1, 40]), vec![]);
    }
    Ok(())
}

/// Сколько сбоев подряд перебирать. Полный перебор запускают отдельно, его число в отчёте задачи.
fn faults(usual: usize) -> usize {
    env::var("STORE_FAULTS").map_or(usual, |count| count.parse().unwrap())
}

const SETS: [(&str, Extra); 4] = [
    (
        "процесс и питание",
        Extra {
            error: false,
            corrupt: false,
        },
    ),
    (
        "то же и порча",
        Extra {
            error: false,
            corrupt: true,
        },
    ),
    (
        "то же и ошибки",
        Extra {
            error: true,
            corrupt: false,
        },
    ),
    (
        "всё вместе",
        Extra {
            error: true,
            corrupt: true,
        },
    ),
];

fn all_sets(name: &str, faults: usize, life: impl Fn(&Model) -> Result<(), Error>) {
    for (kinds, extra) in SETS {
        let count = explore(&life, created(), faults, extra);
        println!(
            "{name}, {kinds}, сбоев {faults}: запусков {}, утрат {}",
            count.starts, count.lost
        );
        assert!(count.starts > 50);
    }
}

#[test]
fn answered_groups_survive_repeated_faults() {
    all_sets("две группы", faults(2), |model| {
        short_life(model, 2)
    });
}

#[test]
fn new_part_snapshot_and_removal_survive_faults() {
    all_sets("части и снимок", faults(1), |model| {
        long_life(model, 7)
    });
}

/// Высоту h + 1 начинают после границы журнала комитета с высотой h.
#[test]
fn two_journals_of_one_node_survive_faults() {
    all_sets("два журнала", faults(1), |model| {
        let life = model.run.borrow().state.life;
        let votes_model = model.other("votes");
        let mut votes = open!(&votes_model, vote_height);
        let mut node_ = open!(model, node_height);
        for height in 0..2 {
            let count = |model: &Model| model.log(|log| log.sent.len() as u64);
            assert!(
                count(&votes_model) >= count(model),
                "блок принят раньше голоса"
            );
            if count(&votes_model) == height {
                let group = heights(life, height, &[1, 80]);
                votes = commit!(&votes_model, votes, vote, group, vec![]);
            }
            if count(model) == height {
                node_ = commit!(model, node_, node, heights(life, height, &[1]), vec![]);
            }
        }
        Ok(())
    });
}

type Opening = Result<(Journal<NodeData, Model>, Vec<u64>), Error>;

fn open_node(model: &Model) -> Opening {
    let mut seen = Vec::new();
    let journal = Journal::open_sized(model.clone(), Some(NUMBER), SIZE, |_, data| {
        seen.push(node_height(&data));
    })?;
    Ok((journal, seen))
}

/// Журнал с группами такой длины. Высоты идут подряд с единицы.
fn with_groups(groups: &[u64]) -> Model {
    let model = Model::new(created(), "");
    let mut journal = open_node(&model).unwrap().0;
    let mut next = 1;
    for count in groups {
        let group = (next..next + count).map(node).collect();
        journal = journal.commit(group, Vec::new).unwrap();
        next += count;
    }
    model
}

fn lost(opening: Opening) -> &'static str {
    match opening {
        Err(Error::Lost(reason)) => reason,
        Err(other) => panic!("не утрата, а {other:?}"),
        Ok((_, seen)) => panic!("порча не замечена, видно {seen:?}"),
    }
}

/// Начать группу и остановить процесс раньше границы: в журнале остаётся её хвост.
fn forget(model: &Model, group: Vec<NodeData>) {
    let journal = open_node(model).unwrap().0;
    let layout = journal.lay(&group).unwrap();
    let at = journal.free() as u64;
    model
        .clone()
        .write(&part_name(journal.part()), at, &layout.bytes)
        .unwrap();
}

/// Хвост в три блока, затем новая группа в один. Без нулей после неё остались бы чужие записи,
/// а следующая часть началась бы с номера, который они уже заняли.
#[test]
fn forgotten_tail_is_not_read_after_a_shorter_group() {
    let model = with_groups(&[1]);
    forget(&model, (100..180).map(node).collect());
    let (journal, seen) = open_node(&model).unwrap();
    assert_eq!(seen, [1]);
    let journal = journal.commit(vec![node(2)], Vec::new).unwrap();
    let journal = journal
        .commit((3..83).map(node).collect(), Vec::new)
        .unwrap();
    assert_eq!(journal.part(), 2);
    assert_eq!(open_node(&model).unwrap().1, (1..83).collect::<Vec<_>>());
}

/// Хвост продолжает цепочку принятых записей, а новая группа ушла в следующую часть.
#[test]
fn forgotten_tail_is_not_read_before_a_new_part() {
    let model = with_groups(&[40]);
    forget(&model, vec![node(100)]);
    let journal = open_node(&model).unwrap().0;
    let journal = journal
        .commit((41..121).map(node).collect(), Vec::new)
        .unwrap();
    assert_eq!(journal.part(), 2);
    assert_eq!(open_node(&model).unwrap().1, (1..121).collect::<Vec<_>>());
}

/// Случай ADR: убить между шагами 5 и 6, запустить, ответить, начать новую группу, потерять питание.
#[test]
fn kill_before_the_last_sync_then_power_loss() {
    let model = with_groups(&[1]);
    let journal = open_node(&model).unwrap().0;
    model.run.borrow_mut().keep_trace = true;
    journal.commit(vec![node(2)], Vec::new).unwrap();
    // Последняя остановка записи — перед фиксацией копии B.
    let killed = model.run.borrow_mut().trace.pop().unwrap();
    assert!(killed.power().len() > 1, "копия B уже на диске");
    let model = Model::new(killed, "");
    let (journal, seen) = open_node(&model).unwrap();
    assert_eq!(seen, [1, 2]);
    model.run.borrow_mut().keep_trace = true;
    journal.commit(vec![node(3)], Vec::new).unwrap();
    let trace = model.run.take().trace;
    let disks: Vec<State> = trace.iter().flat_map(State::power).collect();
    assert!(disks.len() > 20);
    for disk in disks {
        let seen = open_node(&Model::new(disk, "")).unwrap().1;
        assert!(
            seen == [1, 2] || seen == [1, 2, 3],
            "ответ потерян: {seen:?}"
        );
    }
}

/// Каждый байт обеих частей и копий границы, по одному.
#[test]
fn every_damaged_byte_is_noticed_or_harmless() {
    let whole = with_groups(&[1, 80, 40]);
    let state = whole.run.borrow().state.clone();
    let boundary = copy_of(&whole, COPIES[0]);
    let accepted = (boundary.end_place.get() as usize).next_multiple_of(BLOCK);
    assert_eq!((boundary.end_file.get(), accepted), (2, 2 * BLOCK));
    let all: Vec<u64> = (1..122).collect();
    for part in [1, 2] {
        for at in 0..SIZE {
            let model = Model::new(state.clone(), "");
            model.poke(&part_name(part), at, 1 << (at % 8));
            if part == 1 || at < accepted {
                lost(open_node(&model));
            } else {
                assert_eq!(
                    open_node(&model).unwrap().1,
                    all,
                    "байт {at} после принятого"
                );
            }
        }
    }
    for at in 0..BOUNDARY {
        for name in COPIES {
            let model = Model::new(state.clone(), "");
            model.poke(name, at, 1 << (at % 8));
            assert_eq!(open_node(&model).unwrap().1, all, "байт {at} копии {name}");
            for name in COPIES {
                assert_eq!(
                    copy_of(&model, name),
                    boundary,
                    "копия {name} не восстановлена"
                );
            }
        }
        let model = Model::new(state.clone(), "");
        for name in COPIES {
            model.poke(name, at, 1);
        }
        assert_eq!(lost(open_node(&model)), "обе копии границы не читаются");
    }
}

fn copy_of(model: &Model, name: &str) -> Boundary {
    read(&model.read(name).unwrap()).unwrap()
}

fn replace(model: &Model, name: &str, bytes: &[u8]) {
    let mut disk = model.clone();
    disk.remove(name).unwrap();
    disk.create(name, bytes).unwrap();
}

/// Таблица запуска ADR 0003: разность номеров, другое содержимое, другой журнал.
#[test]
fn copies_follow_the_start_table() {
    // Первое число — какая копия новее, второе — насколько.
    for (newer, ahead, fits) in [(0, 1, true), (0, 2, false), (1, 1, false), (0, 0, false)] {
        let model = with_groups(&[1, 1, 1]);
        let mut old = copy_of(&model, COPIES[0]);
        if ahead == 0 {
            old.end_place = Num::new(1).unwrap();
        } else {
            old = copy_of(&with_groups(&[1; 2][..3 - ahead]), COPIES[0]);
        }
        old.hash = old.expected_hash();
        replace(&model, COPIES[1 - newer], &write(&old));
        if fits {
            assert_eq!(open_node(&model).unwrap().1, [1, 2, 3]);
            assert_eq!(copy_of(&model, COPIES[0]), copy_of(&model, COPIES[1]));
        } else {
            assert_eq!(
                lost(open_node(&model)),
                "копии границы противоречат друг другу"
            );
        }
    }
    let model = with_groups(&[1]);
    let other: Option<Hash> = Some([8; 32]);
    let opened = Journal::<NodeData, _>::open_sized(model.clone(), other, SIZE, |_, _| {});
    assert!(matches!(opened, Err(Error::Lost("номер журнала не тот"))));
    let mut alien = copy_of(&model, COPIES[1]);
    alien.journal = [8; 32];
    alien.group = Num::new(0).unwrap();
    alien.hash = alien.expected_hash();
    replace(&model, COPIES[1], &write(&alien));
    assert_eq!(
        lost(open_node(&model)),
        "копии границы противоречат друг другу"
    );
}

/// Граница и записи по отдельности верны, но друг другу не подходят. Так диск выдаёт старые данные за новые.
#[test]
fn records_must_match_the_boundary() {
    let good = with_groups(&[1, 1]);
    // Другая вторая группа той же длины.
    let model = with_groups(&[1]);
    drop(open_node(&model).unwrap().0.commit(vec![node(9)], Vec::new));
    replace(&model, &part_name(1), &good.read(&part_name(1)).unwrap());
    assert_eq!(lost(open_node(&model)), "последняя запись не та");

    let forged = |change: fn(&mut Boundary)| {
        let model = with_groups(&[1, 1]);
        let mut boundary = copy_of(&model, COPIES[0]);
        change(&mut boundary);
        boundary.hash = boundary.expected_hash();
        for name in COPIES {
            replace(&model, name, &write(&boundary));
        }
        lost(open_node(&model))
    };
    let number = forged(|boundary| boundary.last = Num::new(3).unwrap());
    assert_eq!(number, "последняя запись не та");
    let place = forged(|boundary| boundary.end_place = Num::new(3 * BLOCK as u64 - 9).unwrap());
    assert_eq!(place, "место конца не то");

    // Хеш верен, но запись 2 названа третьей.
    let model = with_groups(&[1]);
    let mut journal = open_node(&model).unwrap().0;
    journal.boundary.last = Num::new(2).unwrap();
    drop(journal.commit(vec![node(9)], Vec::new).unwrap());
    assert_eq!(lost(open_node(&model)), "цепочка записей не сошлась");
}

/// Фиксация копии A не удалась: в кэше новая граница, на диске обрывок. Опора — только копия B,
/// поэтому починка обязана начать с A.
#[test]
fn repair_starts_with_the_copy_that_can_be_torn() {
    let before = with_groups(&[1]);
    drop(open_node(&before).unwrap());
    let state = before.run.borrow().state.clone();
    let mut torn = 0;
    for (step, outcome) in (0..8).flat_map(|step| (0..8).map(move |outcome| (step, outcome))) {
        let model = Model::new(state.clone(), "");
        let journal = open_node(&model).unwrap().0;
        let step = step + model.run.borrow().step;
        model.run.borrow_mut().fail = Some((step, outcome));
        let failed = journal.commit(vec![node(2)], Vec::new).is_err();
        let failed_state = model.run.borrow().state.clone();
        if !failed || model.run.borrow().exhausted {
            continue;
        }
        let model = Model::new(failed_state, "");
        model.run.borrow_mut().keep_trace = true;
        let (_, seen) = open_node(&model).unwrap();
        if seen != [1, 2] {
            continue;
        }
        torn += 1;
        let records_on_disk = |state: &&State| state.is_synced(&part_name(1));
        let trace = model.run.take().trace;
        for disk in trace.iter().filter(records_on_disk).flat_map(State::power) {
            open_node(&Model::new(disk, "")).unwrap();
        }
    }
    assert!(torn > 0);
}

/// Копии нет, она короче или длиннее. Лишние файлы убирают, недостающая часть — утрата.
#[test]
fn missing_and_extra_files() {
    for name in COPIES {
        for bytes in [None, Some(vec![1; 5]), Some(vec![1; 200])] {
            let model = with_groups(&[1]);
            let good = model.read(name).unwrap();
            match bytes {
                None => model.clone().remove(name).unwrap(),
                Some(bytes) => replace(&model, name, &bytes),
            }
            assert_eq!(open_node(&model).unwrap().1, [1]);
            assert_eq!(model.read(name).unwrap(), good);
        }
    }
    let model = with_groups(&[1]);
    let before = model.list().unwrap();
    for name in [part_name(2), TEMPORARY.into()] {
        model.clone().create(&name, &[1; 9]).unwrap();
    }
    // Заготовку прошлого запуска удаляют и начинают новую.
    model.clone().remove(SPARE).unwrap();
    model.clone().create(SPARE, &[1; 9]).unwrap();
    open_node(&model).unwrap();
    assert_eq!(model.list().unwrap(), before);
    let journal = open_node(&model).unwrap().0;
    let journal = journal.commit((2..122).map(node).collect(), Vec::new);
    assert_eq!(journal.unwrap().part(), 2);
    let model = with_groups(&[1]);
    for size in [SIZE - BLOCK, SIZE + BLOCK] {
        replace(&model, &part_name(1), &vec![0; size]);
        assert_eq!(lost(open_node(&model)), "длина части не та");
    }
    model.clone().remove(&part_name(1)).unwrap();
    assert_eq!(lost(open_node(&model)), "нет части журнала");
}

/// Копия пропала, испорчена или оборвана. Вторую не потеряют и после двух сбоев посреди починки.
#[test]
fn one_lost_copy_is_restored_through_faults() {
    for name in COPIES {
        for bytes in [None, Some([1; 5].as_slice()), Some(&[1; BOUNDARY])] {
            let model = with_groups(&[1, 1]);
            match bytes {
                None => model.clone().remove(name).unwrap(),
                Some(bytes) => replace(&model, name, bytes),
            }
            model.clone().sync_dir().unwrap();
            model.log(|log| log.sent = vec![vec![1], vec![2]]);
            let state = model.run.borrow().state.clone();
            let life = |model: &Model| short_life(model, 3);
            assert_eq!(explore(life, state, 2, Extra::default()).lost, 0);
        }
    }
}

/// Диск не ответил на чтение. Это не утрата, и файлы не тронуты.
#[test]
fn read_errors_are_not_a_loss() {
    let part: &'static str = part_name(1).leak();
    for (unreadable, damaged, opens) in [
        (vec![COPIES[0]], false, true),
        (vec![COPIES[1]], false, true),
        (vec![COPIES[0]], true, false),
        (COPIES.to_vec(), false, false),
        (vec![part], false, false),
    ] {
        let model = with_groups(&[1]);
        // Одной копии диск не отдал, другая испорчена.
        if damaged {
            model.poke(COPIES[1], 0, 1);
        }
        model.run.borrow_mut().unreadable = unreadable;
        let before = model.run.borrow().state.clone();
        match open_node(&model) {
            Ok((_, seen)) => assert!(opens && seen == [1]),
            Err(error) => {
                assert!(!opens && matches!(error, Error::Unread(_)));
                assert!(model.run.borrow().state == before);
            }
        }
    }
}

#[test]
fn wrong_calls_write_nothing() {
    let model = with_groups(&[1]);
    let state = || model.run.borrow().state.clone().compact();
    let before = state();
    // Починка пишет то же самое и начинает такую же заготовку, поэтому сравнивают после неё.
    let open = || open_node(&model).unwrap().0;
    open();
    assert!(Journal::<NodeData, _>::create_sized(model.clone(), NUMBER, SIZE).is_err());
    let refused =
        |result: Result<Journal<NodeData, Model>, Error>| matches!(result, Err(Error::Refused(_)));
    assert!(refused(open().commit(vec![], Vec::new)));
    assert!(refused(
        open().commit((1..200).map(node).collect(), Vec::new)
    ));
    assert!(refused(open().drop_before(2)));
    assert!(state() == before);
    // Первая группа новой части и сама группа вместе больше части.
    let big = || (2..82).map(node).collect::<Vec<_>>();
    let journal = open().commit(big(), Vec::new).unwrap();
    let before = state();
    assert!(refused(journal.commit(big(), big)));
    assert!(state() == before);
}

/// До конца блока осталось меньше четырёх байт: запись начинают со следующего блока.
#[test]
fn record_does_not_start_where_its_length_does_not_fit() {
    let value = |valid_round| {
        VoteData::ValueInput(ProposedValue {
            height: Num::new(1).unwrap(),
            round: Num::new(1).unwrap(),
            valid_round,
            proposer: Num::new(0).unwrap(),
            block: [3; 32],
            validity: Validity::Valid,
        })
    };
    let (timer, short, long) = (FRAME + 13, FRAME + 48, FRAME + 52);
    for rest in 0..6 {
        let (timers, shorts, longs) = (0..44 * 3)
            .flat_map(|pair| (1..80).map(move |timers| (timers, pair % 44, pair / 44)))
            .find(|(a, b, c)| a * timer + b * short + c * long == BLOCK - rest)
            .unwrap();
        let mut group: Vec<VoteData> = (0..timers as u64).map(|i| vote(i + 1)).collect();
        group.extend((0..shorts).map(|_| value(None)));
        group.extend((0..longs).map(|_| value(Some(Num::new(0).unwrap()))));
        group.push(vote(1_000));
        let model = Model::new(created(), "votes");
        let open = |seen: &mut Vec<VoteData>| {
            Journal::open_sized(model.clone(), None, SIZE, |_, data| seen.push(data)).unwrap()
        };
        let journal = open(&mut Vec::new())
            .commit(group.clone(), Vec::new)
            .unwrap();
        let start = if rest < 4 { BLOCK } else { BLOCK - rest };
        assert_eq!(journal.boundary.end_place.get() as usize, start + timer);
        let mut seen = Vec::new();
        open(&mut seen);
        assert_eq!(seen, group, "осталось {rest}");
    }
}

fn folder(name: &str) -> PathBuf {
    let path = env::temp_dir().join(format!("orvion-store-{}-{name}", process::id()));
    let _ = fs::remove_dir_all(&path);
    path
}

/// Настоящие файлы дают те же байты, что модель. Второй писатель получает отказ.
#[test]
fn real_files_match_the_model() {
    let path = folder("files");
    let scenario = |journal: Journal<NodeData, Dir>| {
        let journal = journal.commit((1..81).map(node).collect(), Vec::new)?;
        let journal = journal
            .save_snapshot(7, b"old")?
            .save_snapshot(9, b"draft")?
            .save_snapshot(9, b"new")?;
        let journal = journal.commit((81..121).map(node).collect(), || vec![node(500)])?;
        journal.drop_before(2)?.keep_snapshot(9)
    };
    let journal = Journal::create_sized(Dir::create(&path).unwrap(), NUMBER, SIZE).unwrap();
    assert_eq!(
        Dir::create(&path).err().unwrap().kind(),
        io::ErrorKind::AlreadyExists
    );
    assert_eq!(
        Dir::open(&path).err().unwrap().kind(),
        io::ErrorKind::WouldBlock
    );
    drop(scenario(journal).unwrap());

    let model = Model::new(State::default(), "");
    let journal = Journal::create_sized(model.clone(), NUMBER, SIZE).unwrap();
    let journal = journal
        .commit((1..81).map(node).collect(), Vec::new)
        .unwrap();
    let journal = journal
        .commit((81..121).map(node).collect(), || vec![node(500)])
        .unwrap();
    journal
        .drop_before(2)
        .unwrap()
        .save_snapshot(9, b"new")
        .unwrap();

    let (mut seen, mut places) = (Vec::new(), Vec::new());
    let journal = Journal::open_sized(
        Dir::open(&path).unwrap(),
        Some(NUMBER),
        SIZE,
        |place, data| {
            seen.push((place.part, node_height(&data)));
            places.push(place);
        },
    )
    .unwrap();
    assert_eq!(journal.snapshot(9).unwrap(), b"new");
    for (place, (_, height)) in places.iter().zip(&seen) {
        assert_eq!(node_height(&journal.read(place).unwrap()), *height);
    }
    // Часть удалили, место не от этой записи, место за концом файла.
    let place = places[3];
    for (wrong, is_lost) in [
        (Place { part: 1, ..place }, false),
        (
            Place {
                before: places[4].before,
                ..place
            },
            true,
        ),
        (Place { at: SIZE, ..place }, false),
    ] {
        match journal.read(&wrong).unwrap_err() {
            Error::Lost(_) => assert!(is_lost),
            Error::Unread(_) => assert!(!is_lost),
            other => panic!("{other:?}"),
        }
    }
    let want: Vec<_> = [500]
        .into_iter()
        .chain(81..121)
        .map(|height| (2, height))
        .collect();
    assert_eq!(seen, want);
    let mut names = journal.disk.list().unwrap();
    // Поток мог ещё не создать заготовку. Байты её до смены части никто не читает.
    names.retain(|name| name != SPARE);
    names.sort();
    let mut want = model.list().unwrap();
    want.retain(|name| name != SPARE);
    assert_eq!(names, want);
    assert_eq!(
        names,
        [
            "boundary-a",
            "boundary-b",
            "part-000000000002",
            "snapshot-000000000009"
        ]
    );
    for name in names {
        assert!(
            journal.disk.read(&name).unwrap() == model.read(&name).unwrap(),
            "{name}"
        );
    }
    // Группа легла посреди части: её место считают от начала файла.
    let journal = journal.commit(vec![node(121)], Vec::new).unwrap();
    let last = journal.last().unwrap();
    assert!(last.at > places[40].at);
    assert_eq!(node_height(&journal.read(&last).unwrap()), 121);
    drop(journal);
    fs::remove_dir_all(&path).unwrap();
}

/// Части обычной длины, 16 МиБ.
#[test]
fn full_size_part_on_real_files() {
    let path = folder("part");
    let journal = Journal::create(Dir::create(&path).unwrap(), NUMBER).unwrap();
    drop(journal.commit(vec![vote(1)], Vec::new).unwrap());
    let length = fs::metadata(path.join(part_name(1))).unwrap().len();
    assert_eq!(length, 16_777_216);
    let mut seen = Vec::new();
    let opened = Journal::open(
        Dir::open(&path).unwrap(),
        Some(NUMBER),
        |_, data: VoteData| seen.push(data),
    );
    drop(opened.unwrap());
    assert_eq!(seen, [vote(1)]);
    fs::remove_dir_all(&path).unwrap();
}

/// Задержку заготовки прерывают и смена части, и закрытие каталога. Файл после этого целый.
#[test]
fn hurried_spare_is_whole() {
    let path = folder("hurry");
    let mut dir = Dir::create(&path).unwrap();
    let began = Instant::now();
    for size in [SIZE, 16 << 20] {
        dir.prepare_after(Duration::from_secs(60), SPARE, size);
        thread::sleep(Duration::from_millis(200));
        assert!(!path.join(SPARE).exists()); // задержка идёт
        dir.prepared(SPARE, size).unwrap();
        assert_eq!(fs::read(path.join(SPARE)).unwrap(), vec![0; size]);
        dir.remove(SPARE).unwrap();
    }
    assert!(began.elapsed() < Duration::from_secs(30));

    let began = Instant::now();
    dir.prepare_after(Duration::from_secs(60), SPARE, SIZE);
    drop(dir);
    assert!(began.elapsed() < Duration::from_secs(30));
    assert_eq!(fs::read(path.join(SPARE)).unwrap(), vec![0; SIZE]);
    fs::remove_dir_all(&path).unwrap();
}

/// Задержка разная и меньше половины времени прошлой части. После простоя она не растёт.
#[test]
fn spare_pause_is_spread() {
    for (filled, limit) in [(6_000, 3_000), (100, 50), (3_600_000, 10_000)] {
        let limit = Duration::from_millis(limit);
        let pauses: Vec<_> = (0..100)
            .map(|_| pause(Duration::from_millis(filled)))
            .collect();
        assert!(pauses.iter().all(|pause| *pause < limit));
        assert!(pauses.iter().any(|pause| *pause < limit / 2));
        assert!(pauses.iter().any(|pause| *pause > limit / 2));
    }
    assert_eq!(pause(Duration::ZERO), Duration::ZERO);

    let path = folder("delay");
    let mut dir = Dir::create(&path).unwrap();
    let mut now = Instant::now();
    assert_eq!(dir.delay(now), Duration::ZERO);
    for _ in 0..3 {
        now += Duration::from_secs(6);
        let delay = dir.delay(now);
        assert!(Duration::ZERO < delay && delay < Duration::from_secs(3));
    }
    // `prepare` эту задержку выполняет. Она случайна и бывает почти нулевой, поэтому попыток пять.
    let waits = (0..5).any(|_| {
        dir.delay(Instant::now() - Duration::from_secs(20));
        dir.prepare(SPARE, SIZE);
        thread::sleep(Duration::from_millis(100));
        let waits = !path.join(SPARE).exists();
        dir.prepared(SPARE, SIZE).unwrap();
        dir.remove(SPARE).unwrap();
        waits
    });
    assert!(waits);
    drop(dir);
    fs::remove_dir_all(&path).unwrap();
}

/// Поток заготовки на настоящих файлах: блокировку снимают после него, а его ошибка видна при смене части.
#[test]
fn spare_part_of_real_files() {
    let path = folder("spare");
    let open = || {
        let dir = Dir::open(&path).unwrap();
        Journal::<NodeData, _>::open_sized(dir, Some(NUMBER), SIZE, |_, _| {})
    };
    let big = |from: u64| (from..from + 80).map(node).collect::<Vec<_>>();
    let journal = Journal::create_sized(Dir::create(&path).unwrap(), NUMBER, SIZE).unwrap();
    let journal = journal.commit(big(1), Vec::new).unwrap();
    // Удаление старых частей идёт рядом с живой заготовкой, готовой и нет.
    let mut journal = journal.commit(big(81), Vec::new).unwrap();
    for part in 2..12 {
        assert_eq!(journal.part(), part);
        journal = journal.drop_before(part).unwrap();
        journal = journal.commit(big(part * 80 + 1), Vec::new).unwrap();
    }
    drop(journal);
    // Поток закончен: заготовка целая, и после закрытия её никто не пишет.
    assert_eq!(fs::read(path.join(SPARE)).unwrap(), vec![0; SIZE]);

    // На месте заготовки каталог: создать её нельзя. Запуск его не удалит, и это ошибка диска.
    fs::remove_file(path.join(SPARE)).unwrap();
    fs::create_dir(path.join(SPARE)).unwrap();
    assert!(matches!(open(), Err(Error::Disk(_))));
    fs::remove_dir(path.join(SPARE)).unwrap();

    // Файл с тем же именем появился раньше потока: принятое цело, смена части возвращает ошибку.
    let mut dir = Dir::open(&path).unwrap();
    fs::write(path.join(SPARE), [1]).unwrap();
    dir.prepare(SPARE, SIZE);
    assert_eq!(
        dir.prepared(SPARE, SIZE).unwrap_err().kind(),
        io::ErrorKind::AlreadyExists
    );
    assert_eq!(fs::read(path.join(SPARE)).unwrap(), [1]);
    drop(dir);
    let journal = open().unwrap();
    assert_eq!(journal.part(), 12);
    drop(journal);
    fs::remove_dir_all(&path).unwrap();
}
