//! Опыт orvion-x09.9: восстановление журнала голосов с ядром Malachite 0.9.0.

mod core;
mod explore;
#[allow(dead_code)]
#[path = "../../../../crates/store/src/model.rs"]
mod model;
mod node;
mod special;
mod tap;
mod world;

use store::{Disk, Error};

/// Это имя ждёт модель диска.
const BLOCK: usize = 4_096;

use explore::{Explorer, Report};
use node::Bug;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use tap::{Kind, Spot};
use world::{History, Scenario};

const HISTORIES: [History; 14] = [
    History::Simple,
    History::SilentLeader,
    History::Locked(2),
    History::Locked(0),
    History::Asked(2),
    History::AllLocked,
    History::Late,
    History::Denied(Kind::Proposal),
    History::Denied(Kind::Prevote),
    History::Denied(Kind::Precommit),
    History::Rounds,
    History::Behind,
    History::Byzantine,
    History::LooseBodies,
];

/// Кого останавливают: ведущего раунда 0 или раунда 1 высоты 1 и того, кто не ведёт ни один из них.
fn victims(history: History) -> Vec<u8> {
    match history {
        History::SilentLeader | History::Byzantine | History::LooseBodies => vec![0, 2],
        History::Denied(Kind::Proposal) => vec![1],
        _ => vec![0, 1, 2],
    }
}

fn scenarios(size: usize, seed: u64, bug: Bug) -> Vec<Scenario> {
    let mut out = Vec::new();
    for history in HISTORIES {
        for victim in victims(history) {
            for three in [false, true] {
                out.push(Scenario {
                    history,
                    victim,
                    three,
                    all: false,
                    size: size * BLOCK,
                    seed,
                    bug,
                });
            }
        }
    }
    out
}

/// Разделить сценарии между потоками. У каждой части свой поток: модель диска держит блоки в памяти потока.
fn explore(scenarios: &[Scenario], shards: usize, threads: usize, second: bool) -> Vec<Report> {
    let next = AtomicUsize::new(0);
    let reports: Mutex<Vec<Report>> =
        Mutex::new((0..scenarios.len()).map(|_| Report::default()).collect());
    std::thread::scope(|scope| {
        for _ in 0..threads {
            scope.spawn(|| {
                loop {
                    let unit = next.fetch_add(1, Ordering::Relaxed);
                    let Some(scenario) = scenarios.get(unit / shards).copied() else {
                        break;
                    };
                    let part = std::thread::spawn(move || {
                        let mut explorer = Explorer::new(scenario);
                        explorer.explore(unit % shards, shards, second);
                        explorer.report
                    });
                    let report = part.join().unwrap_or_else(|_| Report {
                        faults: vec![format!("{}: паника", scenario.name())],
                        ..Report::default()
                    });
                    reports.lock().expect("отчёты")[unit / shards].merge(report);
                }
            });
        }
    });
    reports.into_inner().expect("отчёты")
}

/// Намеренная ошибка, история, где её обязаны поймать, и признак.
const BUGS: [(Bug, History, &str); 8] = [
    (
        Bug::SendEarly,
        History::Simple,
        "чужая подпись своим ключом",
    ),
    (
        Bug::NoAbstained,
        History::Denied(Kind::Proposal),
        "просят вторую подпись",
    ),
    (Bug::NoTimers, History::SilentLeader, "повтор не сошёлся"),
    (Bug::NewBlock, History::Simple, "просят вторую подпись"),
    (
        Bug::SendInReplay,
        History::Simple,
        "отправка во время повтора",
    ),
    (Bug::KeepHistory, History::Simple, "на диске его нет"),
    (Bug::KeepSpare, History::Simple, "AlreadyExists"),
    (Bug::NoPartSync, History::Simple, "нет части журнала"),
];

/// Контроли и условия дефекта #1625: что обязано получиться.
const CONTROLS: [(Bug, &str); 6] = [
    (Bug::NoRule, "два разных сообщения"),
    (Bug::InputsOnly, ""),
    (Bug::EngineReplay, ""),
    (Bug::LooseBodies, "высоты не решены"),
    (Bug::Issue1625, "повтор не сошёлся"),
    (Bug::Issue1625InputsOnly, ""),
];

struct Runner {
    threads: usize,
    is_right: bool,
}

impl Runner {
    fn check(&mut self, holds: bool, text: String) {
        self.is_right &= holds;
        println!(
            "{}: {text}",
            if holds {
                "совпало"
            } else {
                "РАСХОЖДЕНИЕ"
            }
        );
    }

    /// Перебор без сбоев. Возвращает сумму по историям.
    fn clean(&mut self, title: &str, list: &[Scenario], second: bool, detail: bool) -> Report {
        let start = std::time::Instant::now();
        let shards = if second { 16 } else { 4 };
        let mut all = Report::default();
        for (scenario, report) in list.iter().zip(explore(list, shards, self.threads, second)) {
            if detail {
                println!(
                    "  {}: дисков {}, прогонов {}, событий до {}, раунд до {}",
                    scenario.name(),
                    report.disks,
                    report.runs,
                    report.events,
                    report.round
                );
            }
            for fault in report.faults.iter().take(3) {
                println!("  СБОЙ {fault}");
            }
            all.merge(report);
        }
        let text = format!(
            "{title}: историй {}, дисков {}, прогонов {}, событий до {} из {}, раунд до {}, сбоев {}",
            list.len(),
            all.disks,
            all.runs,
            all.events,
            world::EVENTS,
            all.round,
            all.faults.len()
        );
        self.check(all.faults.is_empty() && all.runs > list.len(), text);
        eprintln!("{title}: {:?}", start.elapsed());
        all
    }

    fn bugs(&mut self) {
        for (bug, history, sign) in BUGS {
            let mut list = scenarios(32, 1, bug);
            list.retain(|scenario| scenario.history == history);
            let mut all = Report::default();
            explore(&list, 4, self.threads, false)
                .into_iter()
                .for_each(|report| all.merge(report));
            let caught = all
                .faults
                .iter()
                .filter(|fault| fault.contains(sign))
                .count();
            let text = format!(
                "ошибка {bug:?}, история {history:?}: прогонов {}, признак «{sign}» — {caught}",
                all.runs
            );
            self.check(caught > 0, text);
            if bug == Bug::NoPartSync {
                let is_near = |fault: &&String| fault.contains("NewPart");
                let whole = all
                    .faults
                    .iter()
                    .filter(|f| f.contains("без остановок"))
                    .count();
                let text = format!(
                    "  у новой части — {} из {}, в прогонах без остановок сбоев {whole}",
                    all.faults.iter().filter(is_near).count(),
                    all.faults.len()
                );
                self.check(whole == 0 && all.faults.iter().any(|f| is_near(&f)), text);
            }
        }
        for (bug, sign) in CONTROLS {
            let list = scenarios(32, 1, bug);
            let mut all = Report::default();
            explore(&list, 4, self.threads, false)
                .into_iter()
                .for_each(|report| all.merge(report));
            let caught = all
                .faults
                .iter()
                .filter(|fault| fault.contains(sign))
                .count();
            let text = format!(
                "контроль {bug:?}: прогонов {}, сбоев {}, двух разных сообщений {}{}",
                all.runs,
                all.faults.len(),
                all.doubles,
                if sign.is_empty() {
                    String::new()
                } else {
                    format!(", признак «{sign}» — {caught}")
                }
            );
            if sign.is_empty() {
                println!("наблюдение, не проверка: {text}");
            } else {
                self.check(caught > 0, text);
            }
        }
    }

    fn special(&mut self) {
        let results = [
            special::losses(),
            special::old_copies(Bug::None),
            special::old_copies(Bug::LateCheck),
            special::requests(),
            special::compaction(),
            special::full_size(),
        ];
        let text = "утрата, старая копия, запрос предголосов, сжатие, часть 16 МиБ";
        self.check(results == [true; 6], text.into());
    }

    /// Весь комитет останавливают сразу.
    fn whole(&mut self) {
        for seed in 1..=2 {
            let mut list = scenarios(32, seed, Bug::None);
            // Нарушитель журнала не ведёт, а отрезанный узел не останавливают вместе со всеми.
            list.retain(|s| {
                !matches!(
                    s.history,
                    History::Byzantine | History::LooseBodies | History::Rounds | History::Behind
                )
            });
            for scenario in &mut list {
                scenario.all = true;
            }
            let all = self.clean(
                &format!("остановка всего комитета, seed {seed}"),
                &list,
                false,
                false,
            );
            let text = format!(
                "  голоса за один блок стояли в трёх журналах {} раз, решён каждый раз он",
                all.locked
            );
            self.check(all.locked > 0, text);
        }
    }
}

fn matrix(runner: &mut Runner, report: &Report) {
    use Spot::*;
    const KINDS: [(Kind, &str); 7] = [
        (Kind::Proposal, "предложение"),
        (Kind::Prevote, "предголос"),
        (Kind::Precommit, "голос"),
        (Kind::Input, "вход"),
        (Kind::Data, "данные высоты"),
        (Kind::Decided, "принятая высота"),
        (Kind::NewPart, "новая часть"),
    ];
    const SPOTS: [(Spot, &str); 6] = [
        (Before, "до записи"),
        (Half, "посреди записи"),
        (Written, "записано"),
        (Synced, "зафиксировано"),
        (Boundary, "граница"),
        (Accepted, "до отправки"),
    ];
    println!(
        "\nМатрица: сколько дисков проверено. «трое» — без остановленного узла кворума нет.\n"
    );
    println!(
        "| Запись | Когда | Комитет | {} |",
        SPOTS.map(|(_, name)| name).join(" | ")
    );
    println!("|---|---|---|{}", "---:|".repeat(SPOTS.len()));
    let mut empty = Vec::new();
    for (kind, name) in KINDS {
        for (replay, when) in [(false, "работа"), (true, "перезапуск")] {
            for (three, who) in [(false, "четверо"), (true, "трое")] {
                let cells = SPOTS.map(|(spot, title)| {
                    let count: usize = [false, true]
                        .iter()
                        .filter_map(|second| {
                            report
                                .cells
                                .get(&(Some(kind), spot, replay, *second, three))
                        })
                        .sum();
                    if count == 0 {
                        empty.push(format!("{name}, {when}, {who}, {title}"));
                    }
                    count.to_string()
                });
                println!("| {name} | {when} | {who} | {} |", cells.join(" | "));
            }
        }
    }
    println!();
    runner.check(
        empty.is_empty(),
        format!("пустых клеток {}: {empty:?}", empty.len()),
    );
    let [unready, ready] = report.spares;
    runner.check(
        unready > 0 && ready > 0,
        format!(
            "дисков с заготовкой части: недописанной у группы прежней части {unready}, готовой {ready}"
        ),
    );
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let threads = arguments
        .first()
        .map_or(4, |a| a.parse().expect("число потоков"));
    let mut runner = Runner {
        threads,
        is_right: true,
    };
    println!(
        "Предел событий после последней остановки: {}",
        world::EVENTS
    );
    if arguments.get(1).is_some_and(|word| word == "особые") {
        return runner.special();
    }
    if arguments.get(1).is_some_and(|word| word == "ошибки") {
        return runner.bugs();
    }
    // Любое другое второе слово — фильтр истории: для разбора одного случая.
    if let Some(filter) = arguments.get(1) {
        let mut list = scenarios(32, 1, Bug::None);
        list.retain(|scenario| scenario.name().contains(filter.as_str()));
        let report = runner.clean(filter, &list, true, true);
        matrix(&mut runner, &report);
        return;
    }
    let mut all = Report::default();
    for (size, seed) in [
        (28, 1),
        (36, 1),
        (40, 1),
        (32, 2),
        (32, 3),
        (32, 4),
        (32, 5),
        (32, 6),
    ] {
        let list = scenarios(size, seed, Bug::None);
        all.merge(runner.clean(
            &format!("одна остановка, часть {size}, seed {seed}"),
            &list,
            false,
            false,
        ));
    }
    runner.whole();
    runner.bugs();
    runner.special();
    let mut list = scenarios(32, 1, Bug::None);
    // При seed 1 в этих клетках пусто: предложение с кворумом и решение прямо в повторе, когда комитет — трое.
    for (history, victim, seed) in [
        (History::Locked(0), 2, 2),
        (History::Simple, 1, 2),
        (History::Locked(0), 0, 6),
    ] {
        let mut some = scenarios(32, seed, Bug::None);
        some.retain(|s| s.history == history && s.victim == victim && s.three);
        list.extend(some);
    }
    all.merge(runner.clean("две остановки, часть 32", &list, true, true));
    matrix(&mut runner, &all);
    println!(
        "{}",
        if runner.is_right {
            "ВСЁ СОВПАЛО"
        } else {
            "ЕСТЬ РАСХОЖДЕНИЯ"
        }
    );
    std::process::exit(i32::from(!runner.is_right));
}
