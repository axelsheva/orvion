//! Participation is derived from the same lots and settlement events as the
//! ledger. Keep bounded summaries, not one snapshot per node and frame.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TrustRules {
    pub prior: u32,
    pub stride: u32,
    pub novice_pct: u32,
    pub initial_ok: u32,
    pub initial_failures: u32,
    pub strikes: u32,
    pub recovery: u32,
    pub per_operator: u32,
}

impl Default for TrustRules {
    fn default() -> Self {
        Self {
            prior: 4,
            stride: 10,
            novice_pct: 10,
            initial_ok: 0,
            initial_failures: 0,
            strikes: 3,
            recovery: 0,
            per_operator: 1,
        }
    }
}

impl TrustRules {
    pub fn validate(&self) -> Checked<()> {
        if self.prior > 100
            || !(1..=100).contains(&self.stride)
            || !(1..=100).contains(&self.novice_pct)
            || self.initial_ok >= 10
            || self.initial_failures > 100
            || !(1..=20).contains(&self.strikes)
            || self.recovery > 86400
            || !(1..=1000).contains(&self.per_operator)
        {
            return Err("Проверьте параметры доверия, размеры групп и срок восстановления.");
        }
        Ok(())
    }
}

#[derive(Debug, Default, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct PointInTime {
    pub time: u32,
    pub job: u32,
    pub frame: u32,
    pub attempt: u32,
    pub amount: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Decision {
    pub point: PointInTime,
    pub strategy: Strategy,
    pub bid: Bid,
    pub winner: Bid,
}

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Participation {
    pub operator: u32,
    pub joined: u32,
    pub initial_ok: u32,
    pub initial_failures: u32,
    pub eligible: u32,
    pub lost: u32,
    pub leases: u32,
    pub reasons: BTreeMap<Reason, u32>,
    pub last_loss: Option<Box<Decision>>,
    pub last_rejection: Option<Box<Decision>>,
    pub eligible_at: Option<PointInTime>,
    pub first_lease: Option<PointInTime>,
    pub first_check: Option<PointInTime>,
    pub first_paid: Option<PointInTime>,
    pub tenth_paid: Option<PointInTime>,
    pub restricted_at: Option<u32>,
    pub recovered_at: Option<u32>,
    pub paid_after_recovery: u32,
}

impl Participation {
    pub(super) fn new(id: u32, now: u32) -> Self {
        Self {
            operator: id,
            joined: now,
            ..Self::default()
        }
    }

    pub(super) fn observe(&mut self, kind: Change, point: PointInTime, paid: u32) {
        if kind == Change::Payment && self.recovered_at.is_some() {
            self.paid_after_recovery += 1;
        }
        match kind {
            Change::Lease => {
                self.leases += 1;
                self.first_lease.get_or_insert(point);
            }
            Change::Review | Change::Dispute => {
                self.first_check.get_or_insert(point);
            }
            Change::Payment if paid == 1 => self.first_paid = Some(point),
            Change::Payment if paid == 10 => self.tenth_paid = Some(point),
            Change::Restricted => self.restricted_at = Some(point.time),
            Change::Reinstated => self.recovered_at = Some(point.time),
            _ => {}
        }
    }
}

impl Experiment {
    pub(super) fn init_access(&mut self) {
        for n in &mut self.nodes {
            n.access.initial_ok = n.history.ok;
            n.access.initial_failures = n.history.failures;
            n.access.operator = (n.id - 1) / self.trust.per_operator + 1;
        }
    }

    // Count a decision only when a frame is actually issued. Repeated calls
    // to assign() with an unchanged, blocked queue must not inflate this count.
    pub(super) fn observe_bids(&mut self, winner: usize, j: usize, frame: u32) {
        let order = &self.orders[j];
        let f = &order.frames[frame as usize - 1];
        let lot = Lot::new(self.plan.seed, order, f);
        let best = self.nodes[winner].bid(&lot);
        let strategy = lot.terms.strategy;
        let point = PointInTime {
            time: self.time,
            job: order.id,
            frame,
            attempt: f.attempt + 1,
            amount: best.rate,
        };
        for n in self
            .nodes
            .iter_mut()
            .filter(|n| n.machine.kind == Kind::Compute)
        {
            let bid = n.bid(&lot);
            let a = &mut n.access;
            let slot = if let Some(reason) = bid.reason {
                *a.reasons.entry(reason).or_default() += 1;
                &mut a.last_rejection
            } else {
                a.eligible += 1;
                a.eligible_at.get_or_insert(point);
                if n.id == best.node {
                    continue;
                }
                a.lost += 1;
                &mut a.last_loss
            };
            let decision = Decision {
                point,
                strategy,
                bid,
                winner: best.clone(),
            };
            if let Some(last) = slot.as_deref_mut() {
                *last = decision;
            } else {
                *slot = Some(Box::new(decision));
            }
        }
    }
}

/// A small live order with enough established GPUs to exclude the new one
/// under expected cost. A manual run starts before connection and consent.
pub fn first_job_plan() -> Plan {
    let mut market = Market::demo();
    market.novices = 0;
    market.unstable = 0;
    market.invalid = 0;
    Plan {
        nodes: 104,
        support: 0,
        customers: 1,
        orders: 0,
        frames: 100,
        min_rate: 110_000,
        max_rate: 118_000,
        market: Some(Box::new(market)),
        ..Plan::preset(Scenario::Normal)
    }
}
pub fn first_gpu() -> Machine {
    let mut m = equipment(&first_job_plan(), 105, Kind::Compute, 2);
    m.name = "Aurora 01".into();
    m.rate = 100_000;
    m
}

impl Record {
    pub(super) fn first_job(id: u64, example: bool) -> Checked<Self> {
        let plan = first_job_plan();
        let mut edits = vec![];
        let time = 0;
        if example {
            let draft = Draft {
                title: "Лунный мост".into(),
                customer: 1,
                count: plan.frames,
                resolution: 1080,
                vram: 8,
                limit: plan.limit,
                budget: plan.per_frame() * u64::from(plan.frames),
                deadline: plan.deadline,
                lease: plan.lease,
                review_pct: plan.review_pct,
            };
            let terms = plan
                .market
                .as_ref()
                .ok_or("Для примера нужен рынок.")?
                .terms;
            edits = [
                Edit::Connect {
                    machine: first_gpu(),
                },
                Edit::Toggle {
                    node: plan.nodes + 1,
                    enabled: true,
                },
                Edit::Buy { draft, terms },
                Edit::Approve { job: 1 },
            ]
            .into_iter()
            .map(|edit| Input { edit, time: 0 })
            .collect();
            // Long enough for all checks in this fixture. Restore stops at
            // the last event; derive the duration from the actual leases.
            let mut record = Self {
                id,
                parent: None,
                plan,
                edits,
                time,
            };
            let mut net = record.restore()?;
            net.advance(net.plan.deadline)?;
            record.time = net.time;
            return Ok(record);
        }
        Ok(Self {
            id,
            parent: None,
            plan,
            edits,
            time,
        })
    }

    /// Reprice one manual order before approval. No branch can replay a
    /// wallet's approval for different terms or silently spend additional funds.
    pub(super) fn reoffer(&self, id: u64, job: u32, strategy: Strategy) -> Checked<Self> {
        let mut copy = self.clone();
        let mut number = self.plan.orders;
        for (i, input) in copy.edits.iter_mut().enumerate() {
            match &mut input.edit {
                // A render has an order number, but its approval is atomic.
                // Only a separate Buy can be replayed up to a new consent.
                Edit::Create { .. } | Edit::Render { .. } => number += 1,
                Edit::Buy { terms, .. } => {
                    number += 1;
                    if number != job {
                        continue;
                    }
                    if terms.strategy == strategy {
                        return Err("Выберите другое правило отбора.");
                    }
                    terms.strategy = strategy;
                    // Include bid edits between the quote and approval.
                    let end = copy.edits.iter().position(|e| {
                        matches!(e.edit, Edit::Approve { job: j }
                            | Edit::Decline { job: j }
                            | Edit::Cancel { job: j } if j == job)
                    });
                    copy.id = id;
                    copy.parent = Some(self.id);
                    if let Some(end) = end {
                        debug_assert!(end > i);
                        copy.time = copy.edits[end].time;
                        copy.edits.truncate(end);
                    }
                    return Ok(copy);
                }
                _ => {}
            }
        }
        Err("Выберите рыночный заказ, созданный вручную.")
    }
}
