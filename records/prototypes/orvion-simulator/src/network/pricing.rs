//! Mock JOB-02. A quote and an actual assignment use the same ordering.
use super::model::*;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Strategy {
    Queue,
    Price,
    Value,
    Adaptive,
    Entry,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Terms {
    pub strategy: Strategy,
    pub check: u64,
    pub panel: u64,
    pub fee: u64,
    /// Time penalty for ranking only. It is never debited.
    pub delay: u64,
}

impl Terms {
    pub fn free() -> Self {
        Self {
            strategy: Strategy::Value,
            check: 0,
            panel: 0,
            fee: 0,
            delay: 0,
        }
    }
    pub fn validate(self) -> Checked<()> {
        if [self.check, self.panel, self.fee, self.delay]
            .iter()
            .any(|&v| v > UNIT)
        {
            return Err("Каждый дополнительный расход должен быть в пределах 1 ORV.");
        }
        Ok(())
    }
    pub fn overhead(self) -> u64 {
        self.check + self.panel + self.fee
    }
    pub fn score(self, rate: u64, ok: u32, failures: u32) -> Score {
        let den = u64::from(ok) + 1;
        let num = (rate + self.check) * den
            + (self.check + self.panel + self.delay) * (u64::from(failures) + 1);
        Score { num, den }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub struct Score {
    pub num: u64,
    pub den: u64,
}
impl Score {
    pub(super) fn compare(self, other: Self) -> Ordering {
        (u128::from(self.num) * u128::from(other.den))
            .cmp(&(u128::from(other.num) * u128::from(self.den)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Market {
    pub terms: Terms,
    pub novices: u32,
    pub unstable: u32,
    pub invalid: u32,
    /// Share of high-memory GPUs. None preserves the original fleet.
    pub high: Option<u32>,
}
impl Market {
    pub fn plain() -> Self {
        Self {
            terms: Terms::free(),
            novices: 0,
            unstable: 0,
            invalid: 0,
            high: None,
        }
    }
    pub fn demo() -> Self {
        Self {
            terms: Terms {
                strategy: Strategy::Value,
                check: 2_000,
                panel: 5_000,
                fee: 1_000,
                delay: 20_000,
            },
            novices: 20,
            unstable: 10,
            invalid: 5,
            high: None,
        }
    }
    pub fn validate(self) -> Checked<()> {
        self.terms.validate()?;
        if self.novices > 100
            || self.high.is_some_and(|n| n > 100)
            || self.unstable > 100
            || self.invalid > 100
            || self.invalid + self.unstable > 100
        {
            return Err(
                "Проверьте доли оборудования и нод. Сумма нестабильных и ошибочных не должна превышать 100 %.",
            );
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Appeal {
    #[default]
    None,
    Pending,
    Accepted,
    Denied,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct History {
    pub ok: u32,
    pub failures: u32,
    pub invalid: u32,
    pub restricted: bool,
    pub appeal: Appeal,
    pub revision: u32,
    pub offered_at: u32,
    pub checked: u32,
    pub active_seconds: u64,
}
impl History {
    pub fn level(&self) -> usize {
        let level: usize = match self.ok {
            0..=9 => 0,
            10..=99 => 1,
            100..=999 => 2,
            _ => 3,
        };
        if self.restricted || self.invalid > 0 {
            0
        } else {
            level.saturating_sub(usize::from(self.failures * 20 > self.failures + self.ok))
        }
    }
    pub fn sample_pct(&self) -> u32 {
        [100, 50, 20, 10][self.level()]
    }
    pub fn novice(&self) -> bool {
        self.ok < 10
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Reason {
    Offline,
    Banned,
    Mode,
    Resource,
    Term,
    Price,
    History,
    Excluded,
    Busy,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Bid {
    pub node: u32,
    pub rate: u64,
    pub score: Score,
    pub adaptive: Score,
    pub starter: bool,
    pub seconds: u32,
    pub reason: Option<Reason>,
    pub tie: u32,
    pub ok: u32,
    pub failures: u32,
    pub vram: u32,
    pub revision: u32,
    pub sample_pct: u32,
}

impl Node {
    pub fn duration(&self, d: &Draft) -> u32 {
        self.machine.seconds
            * d.resolution.div_ceil(1080)
            * if self.machine.profile == Profile::Slow {
                3
            } else {
                1
            }
    }
    /// All executable jobs are Public. The mode flag also supports the MK03 compatibility probe.
    pub fn rejection(
        &self,
        d: &Draft,
        ceiling: u64,
        excluded: &[u32],
        novice_blocked: bool,
        incompatible: bool,
    ) -> Option<Reason> {
        let m = &self.machine;
        let h = &self.history;
        if !self.online {
            return Some(Reason::Offline);
        }
        if h.restricted {
            return Some(Reason::Banned);
        }
        if incompatible || m.kind != Kind::Compute {
            return Some(Reason::Mode);
        }
        if m.vram < d.vram {
            return Some(Reason::Resource);
        }
        if self.duration(d) > d.lease {
            return Some(Reason::Term);
        }
        if m.rate > ceiling {
            return Some(Reason::Price);
        }
        if h.novice() && d.limit > UNIT {
            return Some(Reason::History);
        }
        if excluded.contains(&self.id) || h.novice() && novice_blocked {
            return Some(Reason::Excluded);
        }
        if self.active.is_some() || self.reviewing {
            return Some(Reason::Busy);
        }
        None
    }
    pub(super) fn bid(&self, lot: &Lot) -> Bid {
        let h = &self.history;
        let mut reason = self.rejection(
            lot.draft,
            lot.ceiling,
            lot.excluded,
            lot.novice_blocked,
            false,
        );
        if lot.classic {
            // Keep the original rules. In a mixed run a market restriction also blocks a classic lease.
            reason = if !self.online {
                Some(Reason::Offline)
            } else if h.restricted {
                Some(Reason::Banned)
            } else if self.machine.kind != Kind::Compute {
                Some(Reason::Mode)
            } else if self.machine.vram < lot.draft.vram {
                Some(Reason::Resource)
            } else if self.machine.rate > lot.ceiling {
                Some(Reason::Price)
            } else if self.machine.profile == Profile::Invalid && lot.last == self.id {
                Some(Reason::Excluded)
            } else if self.active.is_some() || self.reviewing {
                Some(Reason::Busy)
            } else {
                None
            };
        } else if reason.is_none() && h.novice() && lot.novice_full {
            reason = Some(Reason::Busy)
        }
        Bid {
            node: self.id,
            rate: self.machine.rate,
            score: lot.terms.score(self.machine.rate, h.ok, h.failures),
            adaptive: lot
                .terms
                .score(self.machine.rate, h.ok + lot.prior, h.failures),
            starter: lot.opening && h.novice() && lot.draft.limit <= UNIT,
            seconds: self.duration(lot.draft),
            reason,
            tie: sample(
                lot.seed ^ lot.job.wrapping_mul(11) ^ h.revision.rotate_left(13),
                self.id,
            ),
            ok: h.ok,
            failures: h.failures,
            vram: self.machine.vram,
            revision: h.revision,
            sample_pct: if lot.classic {
                lot.draft.review_pct
            } else {
                h.sample_pct().max(lot.draft.review_pct)
            },
        }
    }
}

impl Order {
    pub(super) fn novice_slots(&self) -> u32 {
        (self.draft.count * self.rules.novice_pct / 100).max(1)
    }
    pub(super) fn novice_full(&self) -> bool {
        self.terms.is_some() && self.novices >= self.novice_slots()
    }
}

pub(super) struct Lot<'a> {
    pub prior: u32,
    pub opening: bool,
    pub seed: u32,
    pub job: u32,
    pub draft: &'a Draft,
    pub terms: Terms,
    pub ceiling: u64,
    pub excluded: &'a [u32],
    pub novice_blocked: bool,
    pub novice_full: bool,
    pub last: u32,
    pub classic: bool,
}
impl<'a> Lot<'a> {
    pub fn new(seed: u32, order: &'a Order, frame: &'a Frame) -> Self {
        Self {
            prior: order.rules.prior,
            opening: frame.attempt == 0 && (frame.number - 1).is_multiple_of(order.rules.stride),
            seed,
            job: order.id,
            draft: &order.draft,
            terms: order.terms.unwrap_or(Terms {
                strategy: Strategy::Queue,
                ..Terms::free()
            }),
            ceiling: frame.ceiling,
            excluded: &frame.excluded,
            novice_blocked: frame.novice_failed,
            novice_full: order.novice_full(),
            last: frame.node,
            classic: order.terms.is_none(),
        }
    }
}

impl Bid {
    pub(super) fn compare(&self, other: &Self, strategy: Strategy) -> Ordering {
        match strategy {
            Strategy::Queue => self.node.cmp(&other.node),
            Strategy::Price => self.rate.cmp(&other.rate),
            Strategy::Value => self.score.compare(other.score),
            Strategy::Adaptive => self.adaptive.compare(other.adaptive),
            Strategy::Entry => other
                .starter
                .cmp(&self.starter)
                .then_with(|| {
                    if self.starter && other.starter {
                        self.ok.cmp(&other.ok)
                    } else {
                        Ordering::Equal
                    }
                })
                .then_with(|| self.score.compare(other.score)),
        }
        .then(self.tie.cmp(&other.tie))
        .then(self.node.cmp(&other.node))
    }
}
pub fn winner(bids: &[Bid], strategy: Strategy) -> Option<u32> {
    bids.iter()
        .filter(|b| b.reason.is_none())
        .min_by(|a, b| a.compare(b, strategy))
        .map(|b| b.node)
}

#[derive(Clone, Debug, Serialize)]
pub struct Auction {
    pub job: u32,
    pub frame: u32,
    pub attempt: u32,
    pub time: u32,
    pub terms: Terms,
    pub ceiling: u64,
    pub bids: Vec<Bid>,
    pub winner: Option<u32>,
    pub classic: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Point {
    pub deals: u32,
    pub average: u64,
    pub time: u32,
    pub min: u64,
    pub median: u64,
    pub max: u64,
    pub supply: u32,
    pub demand: u32,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Costs {
    #[serde(default, skip_serializing_if = "free")]
    pub readiness: u64,
    #[serde(default, skip_serializing_if = "free")]
    pub retries: u64,
    pub checks: u64,
    pub panels: u64,
    pub fees: u64,
}
fn free(n: &u64) -> bool {
    *n == 0
}
impl Costs {
    pub fn total(self) -> u64 {
        self.checks + self.panels + self.fees + self.readiness + self.retries
    }
}
