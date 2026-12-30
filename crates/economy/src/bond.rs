//! Залог валидатора и проверяющего: docs/d3/a14-t07-format.md#bond,
//! правила — docs/d3/a14-economy.md#stake, #exit-request, #verifier-stake и #violation.

use std::collections::BTreeSet;

use crate::input::Profile;
use crate::{Code, Refusal, within};

/// Часы получают за блок не больше этого: правило A14.
const STEP: u128 = 60;

pub struct Bond<'a> {
    pub verifier: bool,
    /// Срок ответственности, секунды часов реестра.
    pub term: u128,
    pub lines: Vec<(usize, Line<'a>)>,
}

#[derive(Clone, Copy)]
pub enum Line<'a> {
    /// Сколько блоков, шаг в секундах, заморожен ли реестр.
    Blocks(u128, u128, bool),
    Prepare(u128),
    Commit(u128),
    Assign(&'a str),
    Unassign(&'a str),
    Request(u128),
    /// m и `fee_limit`.
    Exit(u128, u128),
    Done(u128),
    Abort(u128),
    Violation(Option<&'a str>),
    Accusation,
    Answered,
    Expired,
    Silent,
    Released,
    Verdict,
}

impl Line<'_> {
    fn word(&self) -> &'static str {
        match self {
            Line::Blocks(_, _, false) => "blocks",
            Line::Blocks(_, _, true) => "frozen",
            Line::Prepare(_) => "prepare",
            Line::Commit(_) => "commit",
            Line::Assign(_) => "assign",
            Line::Unassign(_) => "unassign",
            Line::Request(_) => "request",
            Line::Exit(..) => "exit",
            Line::Done(_) => "done",
            Line::Abort(_) => "abort",
            Line::Violation(_) => "violation",
            Line::Accusation => "accusation",
            Line::Answered => "answered",
            Line::Expired => "expired",
            Line::Silent => "silent",
            Line::Released => "released",
            Line::Verdict => "verdict",
        }
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Phase {
    #[default]
    None,
    Candidate,
    Assigned,
    Leaving,
    Waiting,
    Seized,
}

impl Phase {
    fn name(self) -> &'static str {
        match self {
            Phase::None => "none",
            Phase::Candidate => "candidate",
            Phase::Assigned => "assigned",
            Phase::Leaving => "leaving",
            Phase::Waiting => "waiting",
            Phase::Seized => "seized",
        }
    }
}

#[derive(Default)]
struct Right<'a> {
    phase: Phase,
    stake: u128,
    free: u128,
    seized: u128,
    clock: u128,
    /// Часы пущены.
    running: bool,
    /// Комитеты, где план называет ключ.
    assigned: BTreeSet<&'a str>,
    was_assigned: bool,
    /// Сколько запросов вывода записано.
    requests: u128,
    open: bool,
    accused: bool,
    /// Подготовленные внесения.
    prepared: Vec<u128>,
    /// `fee_limit` подготовленного вывода.
    exit: Option<u128>,
    block: u128,
    request_block: u128,
    /// Состояние и залог до нынешнего блока: их берёт план.
    before: (Phase, u128),
}

pub fn run(profile: &Profile, bond: &Bond) -> Result<String, Refusal> {
    let mut right = Right::default();
    let mut out = right.line("ok");
    for (line, record) in &bond.lines {
        let answer = right
            .record(profile, bond, *record)
            .and_then(|answer| within(right.seized, profile.max).map(|_| answer))
            .map_err(|code| Refusal {
                line: *line,
                code,
                word: record.word(),
            })?;
        out += &right.line(&answer);
    }
    Ok(out)
}

impl<'a> Right<'a> {
    fn line(&self, answer: &str) -> String {
        format!(
            "bond {} {} {} {} {} {answer}\n",
            self.phase.name(),
            self.stake,
            self.free,
            self.seized,
            self.clock,
        )
    }

    /// Часы прошли: доказательства больше не записывают.
    fn passed(&self, term: u128) -> bool {
        self.running && self.clock >= term
    }

    fn seize(&mut self) {
        self.seized += self.stake;
        self.stake = 0;
        self.phase = Phase::Seized;
        self.exit = None;
    }

    /// Комитеты, где голос ключа ещё считают.
    fn votes(&self) -> String {
        if self.assigned.is_empty() {
            "-".into()
        } else {
            self.assigned.iter().copied().collect::<Vec<_>>().join(",")
        }
    }

    fn start_clock(&mut self) {
        (self.clock, self.running) = (0, true);
    }

    fn record(&mut self, profile: &Profile, bond: &Bond, record: Line<'a>) -> Result<String, Code> {
        use Phase::*;
        let answer = match record {
            Line::Blocks(count, gap, frozen) => {
                if self.running && !frozen {
                    self.clock = within(self.clock + count * gap.min(STEP), profile.max)?;
                }
                self.block += count;
                self.before = (self.phase, self.stake);
                "ok"
            }
            Line::Prepare(amount) => {
                if matches!(self.phase, None | Candidate | Assigned) {
                    self.prepared.push(amount);
                    "prepared"
                } else {
                    "RECIPIENT"
                }
            }
            Line::Commit(amount) => match self.prepared.iter().position(|own| *own == amount) {
                Option::None => "impossible",
                Some(at) => {
                    self.prepared.remove(at);
                    if self.phase == Seized {
                        self.free = within(self.free + amount, profile.max)?;
                        "free"
                    } else {
                        self.stake = within(self.stake + amount, profile.max)?;
                        if self.phase == None {
                            self.phase = Candidate;
                        }
                        "committed"
                    }
                }
            },
            Line::Assign(committee) => {
                let (phase, stake) = self.before;
                if bond.verifier {
                    "impossible"
                } else if !matches!(phase, Candidate | Assigned)
                    || stake < profile.minimum * profile.unit
                {
                    "invalid"
                } else {
                    self.assigned.insert(committee);
                    self.was_assigned = true;
                    (self.clock, self.running) = (0, false);
                    if self.phase != Seized {
                        self.phase = if self.open { Leaving } else { Assigned };
                    }
                    return Ok(format!(
                        "planned {}",
                        stake / (profile.weight * profile.unit)
                    ));
                }
            }
            Line::Unassign(committee) => {
                if !self.assigned.remove(committee) {
                    "impossible"
                } else {
                    if self.assigned.is_empty() && self.phase != Seized {
                        self.start_clock();
                        self.phase = if self.phase == Leaving {
                            Waiting
                        } else {
                            Candidate
                        };
                    }
                    "ok"
                }
            }
            Line::Request(number) => {
                if number <= self.requests {
                    "previous"
                } else if matches!(self.phase, None | Seized) {
                    "refused"
                } else if self.open {
                    "EXIT_OPEN"
                } else if number != self.requests + 1 {
                    "refused"
                } else {
                    (self.requests, self.open, self.request_block) = (number, true, self.block);
                    self.phase = if bond.verifier || self.phase == Assigned {
                        Leaving
                    } else {
                        Waiting
                    };
                    "recorded"
                }
            }
            Line::Exit(amount, limit) => {
                let served = self.passed(bond.term) || (!bond.verifier && !self.was_assigned);
                let ready = self.phase == Waiting
                    && self.block > self.request_block
                    && self.prepared.is_empty()
                    && !self.accused
                    && self.exit.is_none()
                    && served
                    && amount + limit == self.stake;
                if ready {
                    self.exit = Some(limit);
                    "prepared"
                } else {
                    "NOT_READY"
                }
            }
            Line::Done(fee) => match self.exit {
                Some(limit) if fee <= limit && !self.accused => {
                    self.free = within(self.free + limit - fee, profile.max)?;
                    (self.stake, self.open, self.exit) = (0, false, Option::None);
                    self.phase = None;
                    "paid"
                }
                _ => "impossible",
            },
            Line::Abort(base) => match self.exit {
                Some(limit) if base <= limit => {
                    self.stake -= base;
                    self.exit = Option::None;
                    "aborted"
                }
                _ => "impossible",
            },
            Line::Violation(committee) => {
                if self.passed(bond.term) {
                    "late"
                } else if self.phase == None {
                    "impossible"
                } else {
                    // Комитет, который исключил нарушителя записью восстановления, голос не считает.
                    if let Some(committee) = committee {
                        self.assigned.remove(committee);
                    }
                    let word = if self.phase == Seized {
                        "repeat"
                    } else {
                        self.seize();
                        "seized"
                    };
                    return Ok(format!("{word} {}", self.votes()));
                }
            }
            Line::Accusation => {
                if self.passed(bond.term) {
                    "late"
                } else if self.phase == None {
                    "impossible"
                } else if self.phase == Seized {
                    "refused"
                } else {
                    self.accused = true;
                    "recorded"
                }
            }
            Line::Answered => {
                if self.accused {
                    self.accused = false;
                    "answered"
                } else {
                    "impossible"
                }
            }
            Line::Expired => {
                if self.accused {
                    self.accused = false;
                    let word = if self.phase == Seized {
                        "repeat"
                    } else {
                        self.seize();
                        "seized"
                    };
                    return Ok(format!("{word} {}", self.votes()));
                }
                "impossible"
            }
            Line::Silent => "ok",
            Line::Released => {
                if bond.verifier && self.phase == Leaving {
                    self.phase = Waiting;
                    self.start_clock();
                    "released"
                } else {
                    "impossible"
                }
            }
            Line::Verdict => {
                if bond.verifier && self.passed(bond.term) {
                    "late"
                } else if bond.verifier && self.stake > 0 {
                    let part = self.stake / 10;
                    self.stake -= part;
                    self.seized += part;
                    "seized"
                } else {
                    "impossible"
                }
            }
        };
        Ok(answer.into())
    }
}
