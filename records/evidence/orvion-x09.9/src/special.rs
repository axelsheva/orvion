//! Утрата, порча, старая копия и сжатие журнала: по прогону с ядром на случай.

use crate::BLOCK;
use crate::core::{num, place};
use crate::model::State as Disk;
use crate::node::{Bug, Halt, read_journal, slot};
use crate::tap::Tap;
use crate::world::{History, Scenario, Stop, World};
use format::block::{VoteKind, VoteMessage};
use format::record::Algorithm;
use format::votes::Message;
use store::Disk as _;
use votes::VoteLog;

const VICTIM: u8 = 0;
const PART: &str = "part-000000000001";

fn scenario(history: History, size: usize) -> Scenario {
    Scenario {
        history,
        victim: VICTIM,
        three: false,
        all: false,
        size: size * BLOCK,
        seed: 1,
        bug: Bug::None,
    }
}

/// Изменить диск и зафиксировать каталоги.
fn changed(disk: &Disk, change: impl FnOnce(&mut Tap, &mut Tap)) -> Disk {
    let mut journal = Tap::new(disk.clone());
    let mut keys = journal.keys();
    change(&mut journal, &mut keys);
    journal.sync_dir().expect("каталог журнала");
    keys.sync_dir().expect("каталог ключа");
    journal.state()
}

/// Узел вернулся с диском `disk`. Он обязан остановиться без единой подписи, также после ещё одного запуска.
fn stays_stopped(world: &mut World, disk: Disk) -> Result<String, String> {
    let signed = world.signed(VICTIM);
    let mut first = None;
    let mut disk = disk;
    for start in 1..=2 {
        world.replace(VICTIM, disk);
        world.walk(400);
        match world.halt(VICTIM) {
            Some(Halt::Stopped(why)) => first = first.or(Some(why)),
            other => return Err(format!("запуск {start}: не остановлен: {other:?}")),
        }
        if world.signed(VICTIM) != signed {
            return Err(format!("запуск {start}: ключ подписал после утраты"));
        }
        disk = world.disk(VICTIM);
    }
    if world.has_double() || world.decided(1) < 3 {
        return Err("комитет без него не решил высоты".into());
    }
    Ok(first.unwrap_or_default())
}

pub fn losses() -> bool {
    let mut is_right = true;
    let mut show = |name: &str, result: Result<String, String>| {
        is_right &= result.is_ok();
        println!(
            "{name}: {}",
            result.map_or_else(|e| format!("СБОЙ: {e}"), |why| format!("остановлен: {why}"))
        );
    };
    type Change = fn(&mut Tap, &mut Tap);
    let cases: [(&str, Change); 5] = [
        (
            "нет номера журнала у ключа",
            |_, keys| keys.remove("vote-journal").expect("файл"),
        ),
        ("нет части журнала", |journal, _| {
            journal.remove(PART).expect("файл")
        }),
        (
            "нет обеих копий границы",
            |journal, _| {
                journal.remove("boundary-a").expect("файл");
                journal.remove("boundary-b").expect("файл");
            },
        ),
        (
            "испорчен байт принятой записи",
            |journal, _| journal.model().poke(PART, 100, 1),
        ),
        (
            "испорчен байт последней принятой записи",
            |journal, _| {
                let bytes = journal.read(PART).expect("файл");
                let last = bytes
                    .iter()
                    .rposition(|byte| *byte != 0)
                    .expect("есть записи");
                journal.model().poke(PART, last, 1);
            },
        ),
    ];
    for (name, change) in cases {
        let mut world = World::new(scenario(History::Simple, 32)).prepare();
        world.walk(60);
        let disk = changed(&world.disk(VICTIM), change);
        show(name, stays_stopped(&mut world, disk));
    }
    is_right
}

/// Старая копия журнала с верным номером. Если до допуска пришло прежнее сообщение, которого в копии нет,
/// узел обязан остановиться без подписи. Что пришло, считает модель сети, а не узел.
pub fn old_copies(bug: Bug) -> bool {
    let (mut known, mut late, mut same, mut double, mut faults) = (0, 0, 0, 0, 0);
    // Из тех, к кому прежнее сообщение до допуска не пришло: остановлены позже, из них без единой новой подписи.
    let (mut stopped, mut silent, mut stopped_double) = (0, 0, 0);
    for history in [
        History::Simple,
        History::AllLocked,
        History::Late,
        History::Locked(0),
    ] {
        for old in (5..80).step_by(5) {
            for now in (old + 5..160).step_by(5) {
                let mut world = World::new(Scenario {
                    bug,
                    ..scenario(history, 32)
                })
                .prepare();
                world.walk(old);
                let copy = world.disk(VICTIM);
                world.walk(now - old);
                let signed = world.signed(VICTIM);
                let is_same = records(&copy) == records(&world.disk(VICTIM));
                world.replace_with_old(VICTIM, copy);
                world.walk(600);
                let halted = world.halt(VICTIM);
                let is_known = matches!(&halted, Some(Halt::Stopped(_)));
                if is_same {
                    same += 1;
                    faults += usize::from(halted.is_some() || world.has_double());
                    faults += usize::from(world.strangers() > 0);
                } else if world.strangers() > 0 {
                    known += 1;
                    if !is_known || world.signed(VICTIM) != signed {
                        faults += 1;
                        continue;
                    }
                    // Остановка записана: следующий запуск её помнит.
                    let disk = world.disk(VICTIM);
                    faults += usize::from(stays_stopped(&mut world, disk).is_err());
                } else {
                    late += 1;
                    double += usize::from(world.has_double());
                    if is_known {
                        stopped += 1;
                        silent += usize::from(world.signed(VICTIM) == signed);
                        stopped_double += usize::from(world.has_double());
                    }
                }
            }
        }
    }
    println!(
        "старая копия, {bug:?}: прежнее сообщение пришло до допуска {known}, не пришло {late}, из них остановлены позже {stopped}, без новой подписи {silent}, два разных сообщения {double}, и потом остановлены {stopped_double}; копия равна журналу {same}; сбоев {faults}"
    );
    known > 0 && late > 0 && (faults == 0) == (bug == Bug::None)
}

/// Рассылка кворума раунда 0 пропала. С запросом предголосов высоту решает раунд 1, без запроса — нет.
pub fn requests() -> bool {
    let round = |bug| {
        let mut world = World::new(Scenario {
            bug,
            ..scenario(History::Asked(2), 32)
        })
        .prepare();
        let mut events = 0;
        while world.decided(VICTIM) < 1 && events < crate::world::EVENTS {
            world.walk(1);
            events += 1;
        }
        (world.decided_round(VICTIM, 1), world.halt(VICTIM))
    };
    let (asked, silent) = (round(Bug::None), round(Bug::NoPolkaRequest));
    println!("запрос предголосов: раунд решения высоты 1 {asked:?}, без запроса {silent:?}");
    asked == (Some(1), None) && silent.0.is_some_and(|round| round > 1) && silent.1.is_none()
}

fn records(disk: &Disk) -> usize {
    read_journal(&Tap::new(disk.clone()), 32 * BLOCK).map_or(0, |records| records.len())
}

/// После сжатия узел продолжает работу, а другой голос за старые h, r и вид подписать нельзя.
pub fn compaction() -> bool {
    let size = 24;
    let mut is_right = true;
    for history in [History::Simple, History::SilentLeader, History::Locked(2)] {
        let mut world = World::new(scenario(history, size)).prepare();
        while world.decided(VICTIM) < 5 {
            world.walk(1);
        }
        let read = |disk: Disk| read_journal(&Tap::new(disk), size * BLOCK).expect("журнал цел");
        let before = read(world.disk(VICTIM));
        let node = world.node(VICTIM).expect("узел работает");
        node.log().compact(5).expect("сжатие");
        let last = node.log().state().last().cloned();
        let after = read(world.disk(VICTIM));
        // Перезапуск на сжатом журнале и ещё две высоты.
        let disk = world.disk(VICTIM);
        world.replace(VICTIM, disk);
        let height = world.decided(VICTIM) + 2;
        let mut events = 0;
        while world.decided(VICTIM) < height && events < 3_000 {
            world.walk(1);
            events += 1;
        }
        let lives =
            world.decided(VICTIM) >= height && world.halt(VICTIM).is_none() && !world.has_double();
        let first = after.first().map(|(part, _)| *part);
        let disk = world.disk(VICTIM);
        let mut refused = Vec::new();
        for (height, kind) in [
            (1, VoteKind::Prevote),
            (1, VoteKind::Precommit),
            (2, VoteKind::Prevote),
        ] {
            let message = Message::Vote(VoteMessage {
                kind,
                algorithm: Algorithm,
                place: place(height),
                round: num(0),
                target: None,
            });
            // У каждого отказа свой журнал: после первого узел уже остановлен.
            let tap = Tap::new(disk.clone());
            let mut log =
                VoteLog::open_sized(tap.clone(), tap.keys(), size * BLOCK).expect("журнал цел");
            let was_stopped = log.state().is_stopped();
            let answer = log.sign(true, message.clone(), None, None, |_| {
                panic!("подпись дана")
            });
            let is_refused = !was_stopped && matches!(answer, Ok(None)) && log.state().is_stopped();
            refused.push((slot(&message), is_refused));
        }
        let works = lives
            && after.len() < before.len()
            && last.is_some()
            && refused.iter().all(|(_, r)| *r);
        is_right &= works;
        println!(
            "сжатие, {history:?}: записей {} → {}, первая часть {first:?}, после перезапуска решает: {lives}, отказы {refused:?}",
            before.len(),
            after.len()
        );
    }
    is_right
}

/// Настоящая длина части: 16 МиБ. Процесс убивают у каждой третьей точки, диск остаётся как в кэше.
pub fn full_size() -> bool {
    let scenario = scenario(History::SilentLeader, 4_096);
    let mut traces = Vec::new();
    let outcome = World::new(scenario)
        .prepare()
        .run(vec![], Some(&mut traces));
    let mut faults = usize::from(outcome.fault.is_some());
    let mut runs = 1;
    let mut number = 0;
    for trace in &traces {
        for (point, state) in trace.points.iter().enumerate() {
            number += 1;
            if number % 3 != 0 {
                continue;
            }
            let stop = Stop {
                event: trace.event,
                point,
                disk: state.disk.clone(),
            };
            let outcome = World::new(scenario).prepare().run(vec![stop], None);
            runs += 1;
            faults += usize::from(outcome.fault.is_some());
        }
    }
    println!("часть 16 МиБ: точек {number}, прогонов {runs}, сбоев {faults}");
    faults == 0 && runs > 5
}
