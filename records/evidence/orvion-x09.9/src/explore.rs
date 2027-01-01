//! Перебор остановок: каждое событие узла, каждая точка, каждый диск, который может остаться.

use crate::model::State as Disk;
use crate::node::{bytes, read_journal};
use crate::tap::{Kind, Point, SPARE, Spot, Tap};
use crate::world::{Outcome, Scenario, Stop, Trace, World};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasherDefault, Hash, Hasher};
use store::Disk as _;
use votes::VoteLog;

/// Без случайного начала: повтор команды обязан дать те же числа.
type Fixed = BuildHasherDefault<DefaultHasher>;
type HashSet<T> = std::collections::HashSet<T, Fixed>;

/// Клетка матрицы: вид записи, точка, шёл ли повтор, была ли эта остановка второй, трое ли в комитете.
pub type Cell = (Option<Kind>, Spot, bool, bool, bool);

#[derive(Default)]
pub struct Report {
    pub cells: BTreeMap<Cell, usize>,
    /// Прогоны до решения высот.
    pub runs: usize,
    /// Диски, с которых открывали журнал.
    pub disks: usize,
    /// Из них с заготовкой части: её пишут рядом с группой прежней части и она готова.
    pub spares: [usize; 2],
    pub faults: Vec<String>,
    pub doubles: usize,
    /// Прогоны, где после остановки всех три журнала держали голоса за один блок.
    pub locked: usize,
    pub events: u64,
    pub round: u64,
}

impl Report {
    pub fn merge(&mut self, other: Self) {
        for (cell, count) in other.cells {
            *self.cells.entry(cell).or_default() += count;
        }
        self.runs += other.runs;
        self.disks += other.disks;
        for (sum, count) in self.spares.iter_mut().zip(other.spares) {
            *sum += count;
        }
        self.faults.extend(other.faults);
        self.doubles += other.doubles;
        self.locked += other.locked;
        self.events = self.events.max(other.events);
        self.round = self.round.max(other.round);
    }
}

/// Что восстановит узел с этого диска. Равным записям соответствует равное состояние `VoteLog`.
fn content(disk: &Disk, size: usize) -> Result<u64, String> {
    let tap = Tap::new(disk.clone());
    let records = read_journal(&tap, size).map_err(|error| format!("{error:?}"))?;
    VoteLog::open_sized(tap.clone(), tap.keys(), size).map_err(|error| format!("{error:?}"))?;
    let mut hasher = DefaultHasher::new();
    for (part, data) in records {
        (part, bytes(&data)).hash(&mut hasher);
    }
    Ok(hasher.finish())
}

pub struct Explorer {
    pub scenario: Scenario,
    pub report: Report,
    /// Прежние ответы: событие, сколько вышло наружу, прочитанное с диска.
    seen: HashSet<(u64, u64, usize, u64)>,
    contents: HashMap<Disk, Result<u64, String>, Fixed>,
}

impl Explorer {
    pub fn new(scenario: Scenario) -> Self {
        Self {
            scenario,
            report: Report::default(),
            seen: HashSet::default(),
            contents: HashMap::default(),
        }
    }

    fn note(&mut self, outcome: &Outcome, place: &str) {
        self.report.runs += 1;
        self.report.events = self.report.events.max(outcome.events);
        self.report.round = self.report.round.max(outcome.round);
        self.report.doubles += usize::from(outcome.double);
        self.report.locked += usize::from(outcome.was_locked);
        if let Some(fault) = &outcome.fault {
            self.report
                .faults
                .push(format!("{}; {place}: {fault}", self.scenario.name()));
        }
    }

    /// Разные продолжения после остановки в этой точке.
    fn disks(&mut self, point: &Point, second: bool, place: &str) -> Vec<(u64, Disk)> {
        let mut disks: HashSet<Disk> = point.disk.power().into_iter().collect();
        disks.insert(point.disk.clone());
        self.report.disks += disks.len();
        // У смены части недописанный файл был бы и без другого потока, поэтому там его не считают.
        let is_switch = point.kinds.contains(&Kind::NewPart);
        if let Some(is_ready) = point.spare.filter(|is_ready| *is_ready == is_switch) {
            let is_there = |disk: &&Disk| {
                let names = Tap::new((*disk).clone()).list();
                names.is_ok_and(|names| names.iter().any(|name| name == SPARE))
            };
            self.report.spares[usize::from(is_ready)] += disks.iter().filter(is_there).count();
        }
        let kinds: Vec<Option<Kind>> = if point.kinds.is_empty() {
            vec![None]
        } else {
            point.kinds.iter().copied().map(Some).collect()
        };
        for kind in kinds {
            let cell = (kind, point.spot, point.replay, second, self.scenario.three);
            *self.report.cells.entry(cell).or_default() += disks.len();
        }
        let mut found = BTreeMap::new();
        for disk in disks {
            let size = self.scenario.size;
            let content = (self.contents.entry(disk.clone()))
                .or_insert_with_key(|disk| content(disk, size))
                .clone();
            match content {
                Ok(content) => {
                    found.entry(content).or_insert(disk);
                }
                Err(error) => {
                    let text = format!(
                        "{}; {place}: журнал не открылся: {error}",
                        self.scenario.name()
                    );
                    self.report.faults.push(text);
                }
            }
        }
        found.into_iter().collect()
    }

    /// Пройти точки с номерами `shard`, `shard + shards`, … и, если просят, вторую остановку после каждой.
    pub fn explore(&mut self, shard: usize, shards: usize, second: bool) {
        let mut traces = Vec::new();
        let world = World::new(self.scenario).prepare();
        let outcome = world.run(vec![], Some(&mut traces));
        if shard == 0 {
            self.note(&outcome, "без остановок");
        }
        let mut number = 0;
        for trace in &traces {
            for (i, point) in trace.points.iter().enumerate() {
                number += 1;
                if number % shards != shard {
                    continue;
                }
                let place = place(trace, i, point);
                for (content, disk) in self.disks(point, false, &place) {
                    if !self.seen.insert((0, trace.event, trace.out[i], content)) {
                        continue;
                    }
                    let stop = Stop {
                        event: trace.event,
                        point: i,
                        disk: disk.clone(),
                    };
                    let mut after = Vec::new();
                    let world = World::new(self.scenario).prepare();
                    let outcome = world.run(vec![stop], second.then_some(&mut after));
                    self.note(&outcome, &place);
                    if second {
                        self.second(trace.event, i, &disk, &after, &place, content);
                    }
                }
                self.contents.clear();
            }
        }
    }

    fn second(
        &mut self,
        event: u64,
        at: usize,
        disk: &Disk,
        after: &[Trace],
        first: &str,
        key: u64,
    ) {
        // Одна и та же первая остановка отличается событием, а вторая — всем остальным.
        let first_key = {
            let mut hasher = DefaultHasher::new();
            (event, at, key).hash(&mut hasher);
            hasher.finish()
        };
        for trace in after {
            for (i, point) in trace.points.iter().enumerate() {
                let place = format!("{first}, затем {}", place(trace, i, point));
                for (content, next) in self.disks(point, true, &place) {
                    if !self
                        .seen
                        .insert((first_key, trace.event, trace.out[i], content))
                    {
                        continue;
                    }
                    let stops = vec![
                        Stop {
                            event,
                            point: at,
                            disk: disk.clone(),
                        },
                        Stop {
                            event: trace.event,
                            point: i,
                            disk: next,
                        },
                    ];
                    let outcome = World::new(self.scenario).prepare().run(stops, None);
                    self.note(&outcome, &place);
                }
            }
        }
    }
}

fn place(trace: &Trace, at: usize, point: &Point) -> String {
    let replay = if point.replay {
        " в повторе"
    } else {
        ""
    };
    format!(
        "событие {} точка {at} {:?} {:?}{replay}",
        trace.event, point.spot, point.kinds
    )
}
