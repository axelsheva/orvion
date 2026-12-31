//! A15 / ДП-20. Bounded admission experiments only. An offer identifier
//! never creates another GPU. No network, signatures or actual proof of work.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Probe {
    Flood,
    Honest,
    Book,
    Purchased,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProbePlan {
    pub case: Probe,
    pub seed: u32,
    pub empty: u32,
    pub honest: u32,
    pub orders: u32,
    pub workers: u32,
    pub records: u32,
    pub batch: u32,
    pub slots: u32,
    pub ttl: u32,
    pub one_per_owner: bool,
    pub capacity: u32,
    pub rate: u64,
    pub honest_rate: u64,
    pub failures: u32,
    pub history: u32,
    pub disrupted: u32,
    pub terms: Terms,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Round {
    pub order: u32,
    pub admitted: u32,
    pub expired: u32,
    pub full: u32,
    pub missed: u32,
    pub honest_wins: u32,
    pub reached: u32,
    pub settled: u32,
    pub leases: u32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ProbeResult {
    pub passed: bool,
    pub reached: u32,
    pub missed: u32,
    pub considered: u32,
    pub registered: u32,
    pub honest_registered: u32,
    pub honest_full: u32,
    pub full: u32,
    pub expired: u32,
    pub deferred: u32,
    pub worst_leases: u32,
    pub offered_score: Option<Score>,
    pub honest_score: Option<Score>,
    pub displaced: bool,
    pub cost: u64,
    pub loss: u64,
    pub rounds: Vec<Round>,
    pub wins: Vec<u32>,
}

impl ProbePlan {
    pub fn presets() -> [Self; 4] {
        [Probe::Flood, Probe::Honest, Probe::Book, Probe::Purchased].map(|case| Self {
            case,
            seed: 48291,
            empty: 1000,
            honest: if case == Probe::Honest { 20 } else { 0 },
            orders: if case == Probe::Honest { 100 } else { 1 },
            workers: 10,
            records: 64,
            batch: 8,
            slots: 10,
            ttl: 8,
            one_per_owner: false,
            capacity: 256,
            rate: 100_000,
            honest_rate: 101_000,
            failures: 12,
            history: 100,
            disrupted: 10,
            terms: Market::demo().terms,
        })
    }

    pub fn run(&self) -> Checked<ProbeResult> {
        self.terms.validate()?;
        if self.terms.strategy != Strategy::Value
            || !(1..=5000).contains(&self.empty)
            || self.honest > 100
            || !(1..=200).contains(&self.orders)
            || !(1..=100).contains(&self.workers)
            || !(1..=1024).contains(&self.records)
            || !(1..=128).contains(&self.batch)
            || !(1..=100).contains(&self.slots)
            || !(1..=100).contains(&self.ttl)
            || !(1..=1024).contains(&self.capacity)
            || !(1..=UNIT).contains(&self.rate)
            || !(1..=UNIT).contains(&self.honest_rate)
            || self.failures > 10000
            || !(10..=100000).contains(&self.history)
            || !(1..=100).contains(&self.disrupted)
            || (self.case == Probe::Flood && self.honest != 0)
            || (self.case == Probe::Honest && self.honest == 0)
        {
            return Err("Проверьте размер списка, число заявок, срок и условия опыта.");
        }
        Ok(match self.case {
            Probe::Flood | Probe::Honest => self.admission(),
            Probe::Book => self.full_book(),
            Probe::Purchased => self.purchased(),
        })
    }

    fn admission(&self) -> ProbeResult {
        let mut result = ProbeResult {
            wins: vec![0; self.honest as usize],
            ..Default::default()
        };
        let population = self.honest + self.empty;
        for order in 1..=self.orders {
            // One offer per identity per job. Lower sample wins admission.
            // All empty identities share a synthetic operator; the optional
            // owner limit is a counterfactual, not available in the protocol.
            let mut waiting: Vec<_> = (0..population).collect();
            waiting.sort_unstable_by_key(|&id| (sample(self.seed ^ order, id), id));
            if self.one_per_owner {
                let mut seen = BTreeSet::new();
                waiting.retain(|&id| seen.insert(id.min(self.honest)));
                result.deferred += population - waiting.len() as u32;
            }
            let mut row = Round {
                order,
                ..Default::default()
            };
            let mut offers = waiting.iter().copied().peekable();
            let mut active = Vec::<(u32, u32)>::new();
            let mut retry_only = 0;
            // One step lasts one lease L, including a mock check of a valid
            // frame. A failed frame can only go to a veteran on retry.
            while row.settled < 100 {
                row.leases += 1;
                if row.leases <= self.ttl && row.missed < self.slots {
                    let available = self.batch.min(self.records - row.admitted);
                    for id in offers.by_ref().take(available as usize) {
                        row.admitted += 1;
                        result.honest_registered += u32::from(id < self.honest);
                        active.push((sample(self.seed ^ order.rotate_left(13), id), id));
                    }
                }
                if row.leases > self.ttl {
                    active.clear();
                }
                if row.admitted == self.records || row.missed >= self.slots {
                    for id in offers.by_ref() {
                        row.full += 1;
                        result.honest_full += u32::from(id < self.honest);
                    }
                } else if row.leases > self.ttl {
                    row.expired += offers.by_ref().count() as u32;
                }
                let mut remaining = 100 - row.settled;
                let mut free = (self.slots - row.missed).min(remaining - retry_only);
                // Entrants underbid the fallback pool. Each working GPU can
                // take at most one frame per step, including the honest ones.
                active.sort_unstable();
                let mut working = vec![];
                let mut lost = 0;
                for (priority, id) in active.drain(..) {
                    if free == 0 {
                        working.push((priority, id));
                        continue;
                    }
                    free -= 1;
                    remaining -= 1;
                    if id >= self.honest {
                        lost += 1;
                    } else {
                        row.honest_wins += 1;
                        result.wins[id as usize] += 1;
                        working.push((priority, id));
                    }
                }
                active = working;
                let served = self.workers.min(remaining);
                retry_only = retry_only.saturating_sub(served) + lost;
                row.settled = 100 - remaining + served - lost;
                row.missed += lost;
            }
            // Refusals and expiry are separate from offers still waiting at close.
            if row.missed >= self.slots {
                for id in offers.by_ref() {
                    row.full += 1;
                    result.honest_full += u32::from(id < self.honest);
                }
            }
            result.deferred += offers.count() as u32;
            row.reached = result.wins.iter().filter(|&&v| v > 0).count() as u32;
            result.reached = row.reached;
            result.considered += population;
            result.registered += row.admitted;
            result.full += row.full;
            result.expired += row.expired;
            result.missed += row.missed;
            result.worst_leases = result.worst_leases.max(row.leases);
            result.rounds.push(row);
        }
        result.passed = if self.case == Probe::Flood {
            result.worst_leases <= 20
        } else {
            result.reached == self.honest
        };
        result
    }

    fn full_book(&self) -> ProbeResult {
        let honest = self.terms.score(self.honest_rate, self.history, 0);
        // Fill the list with cheaper bids with purchased history. At capacity
        // A15 replaces the highest E only when the new E is strictly lower.
        let mut book: Vec<_> = (0..self.capacity)
            .map(|i| {
                let extra = sample(self.seed, i) % 3;
                (
                    i,
                    self.terms
                        .score(self.rate, self.history, self.failures + extra),
                )
            })
            .collect();
        let offered = book.iter().min_by(|a, b| a.1.compare(b.1)).unwrap().1;
        let worst = book
            .iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.1.compare(b.1))
            .unwrap()
            .0;
        let displaced = honest.compare(book[worst].1).is_lt();
        let honest_id = self.capacity;
        if displaced {
            book[worst] = (honest_id, honest);
        }
        let winner = book
            .iter()
            .min_by(|a, b| {
                a.1.compare(b.1)
                    .then_with(|| sample(self.seed, a.0).cmp(&sample(self.seed, b.0)))
            })
            .unwrap();
        let won = winner.0 == honest_id;
        ProbeResult {
            offered_score: Some(offered),
            honest_score: Some(honest),
            displaced,
            considered: self.capacity + 1,
            registered: self.capacity + u32::from(displaced),
            full: u32::from(!displaced),
            reached: u32::from(won),
            worst_leases: u32::from(won),
            passed: honest.compare(offered).is_lt() && won,
            ..Default::default()
        }
    }
    fn purchased(&self) -> ProbeResult {
        // Transfers to oneself cancel. Each synthetic self-order pays one
        // verification and one commission; each failed unit costs c1+c2+φ+t.
        let t = self.terms;
        let cost = u64::from(self.history) * (t.check + t.fee);
        let loss = u64::from(self.disrupted) * (t.overhead() + t.delay);
        ProbeResult {
            cost,
            loss,
            passed: cost >= loss,
            missed: self.disrupted,
            ..Default::default()
        }
    }
}
