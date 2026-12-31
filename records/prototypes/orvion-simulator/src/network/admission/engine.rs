use super::*;
use std::collections::VecDeque;

// History is indexed by public offer key. A rotated key has no previous work.
#[derive(Clone, Copy, Default)]
struct Past {
    paid: u32,
    failed: u32,
}
struct Candidate {
    id: u32,
    priority: u32,
    wins: u32,
    tested: u32,
    uses: u32,
    allowance: u32,
}

// Keys and responses belong to the experiment. Owner and address labels are
// generated separately for the observer, never passed to the ranking function.
impl Spec {
    fn key(&self, order: u32, id: u32) -> u32 {
        if self.topology == Topology::Rotating && id >= self.honest {
            id + (order - 1) * self.empty
        } else {
            id
        }
    }

    fn describe(&self, order: u32, id: u32, prior: u32) -> Entry {
        let other = id.saturating_sub(self.honest);
        let owner = if id < self.honest || self.topology == Topology::Independent {
            id
        } else if self.topology == Topology::Ten {
            self.honest + other % 10
        } else {
            self.honest
        };
        let address = if self.topology == Topology::Household && id < self.honest {
            id / 4
        } else {
            self.key(order, id)
        };
        let gpu = if id < self.honest {
            id + 1
        } else if self.topology == Topology::Shared {
            self.honest + 1
        } else {
            0
        };
        Entry {
            id: id + 1,
            rank: 0,
            round: 0,
            key: self.key(order, id) + 1,
            owner: owner + 1,
            address: address + 1,
            gpu,
            prior,
            wins: 0,
            reason: Reason::Waiting,
            reading: None,
        }
    }

    fn device_for(&self, order: u32, id: u32) -> Device {
        if id == 0 {
            self.device
        } else if id < self.honest || self.topology == Topology::Shared {
            Device::Normal
        } else if sample(self.seed ^ order.rotate_left(9), self.key(order, id)) % 100
            < self.impostors
        {
            Device::Late
        } else {
            Device::Offline
        }
    }
    pub(super) fn response(&self, order: u32, t: u32, id: u32) -> (Reading, bool) {
        let draw = sample(
            self.seed ^ order.rotate_left(7) ^ t.rotate_left(21),
            self.key(order, id),
        );
        let device = self.device_for(order, id);
        let capable = matches!(device, Device::Normal | Device::Slow)
            || (device == Device::Unstable && !draw.is_multiple_of(3));
        let elapsed = match device {
            Device::Slow => self.difficulty * 31 + draw % 8,
            Device::Offline => self.timeout + 1,
            _ => self.difficulty * 8 + draw % 7,
        };
        let deviation = if device == Device::Unstable {
            (draw >> 8) % 26
        } else {
            (draw >> 8) % 4
        };
        let timeout = elapsed > self.timeout;
        (
            Reading {
                elapsed: elapsed.min(self.timeout),
                deviation,
                timeout,
                passed: !timeout && deviation <= self.tolerance,
            },
            capable,
        )
    }

    pub fn evaluate(&self) -> Checked<Metrics> {
        self.validate()?;
        Ok(self.run(self.orders, false, None).0)
    }
    pub fn trace(&self, order: u32) -> Checked<Trial> {
        self.validate()?;
        if !(1..=self.orders).contains(&order) {
            return Err("Нет такого заказа в опыте.");
        }
        Ok(self.run(order, true, None).1)
    }

    /// One outcome per newcomer and order. Any paid frame counts as work,
    /// even if a later decision on the same offer limited further assignments.
    pub fn outcomes(&self) -> Checked<(Metrics, Vec<Vec<Reason>>)> {
        self.validate()?;
        let mut results = vec![Vec::with_capacity(self.orders as usize); self.honest as usize];
        let totals = self.run(self.orders, false, Some(&mut results)).0;
        Ok((totals, results))
    }

    fn run(
        &self,
        orders: u32,
        detail: bool,
        mut results: Option<&mut [Vec<Reason>]>,
    ) -> (Metrics, Trial) {
        let mut past = vec![Past::default(); (self.honest + self.empty) as usize];
        let mut keys = Vec::with_capacity(past.len());
        let mut total = Metrics::default();
        let mut trial = Trial::default();
        for order in 1..=orders {
            let capture = (detail && order == orders) || results.is_some();
            if capture {
                trial = Trial::default();
            }
            if self.topology == Topology::Rotating {
                past[self.honest as usize..].fill(Past::default());
            }
            keys.clear();
            for (i, p) in past.iter().enumerate() {
                let id = i as u32;
                let penalty = self.rule.learns() && p.failed > p.paid;
                keys.push((penalty, sample(self.seed ^ order, self.key(order, id)), id));
                if capture {
                    trial.offers.push(self.describe(order, id, p.paid));
                }
            }
            // A partial sort is equivalent to a full sort for every offer the
            // finite record book can read. The inspector also needs tail ranks.
            let limit = self.records as usize;
            if !capture && keys.len() > limit {
                keys.select_nth_unstable(limit);
                keys[..limit].sort_unstable();
            } else {
                keys.sort_unstable();
            }
            if capture {
                trial.order = order;
                for (i, &(_, _, id)) in keys.iter().enumerate() {
                    trial.offers[id as usize].rank = i as u32 + 1;
                }
            }
            let mut result = self.order(order, &keys, &mut past, capture.then_some(&mut trial));
            let cohort = &past[..self.honest as usize];
            total.reached = cohort.iter().filter(|p| p.paid > 0).count() as u32;
            if capture {
                if let Some(rows) = &mut results {
                    for (history, offer) in rows.iter_mut().zip(&trial.offers) {
                        history.push(if offer.wins > 0 {
                            Reason::Paid
                        } else {
                            offer.reason
                        });
                    }
                }
                trial.cumulative = cohort.iter().map(|p| p.paid).collect();
                result.reached = trial.offers[..cohort.len()]
                    .iter()
                    .filter(|o| o.wins != 0)
                    .count() as u32;
                trial.stats = result;
                trial.offers.sort_unstable_by_key(|o| o.rank);
            }
            total.worst = total.worst.max(result.leases);
            total.worst_risk = total.worst_risk.max(result.risk_used);
            total.add(result);
        }
        (total, trial)
    }

    fn order(
        &self,
        order: u32,
        keys: &[(bool, u32, u32)],
        past: &mut [Past],
        mut detail: Option<&mut Trial>,
    ) -> Metrics {
        let mut m = Metrics {
            reserved: self.budget(),
            ..Default::default()
        };
        let mut queue = Vec::<Candidate>::with_capacity(self.records as usize);
        let mut frames = 1;
        let mut retries = VecDeque::new();
        let mut adaptive = self.slots;
        let mut closed = None;
        let limit = if self.rule.bounded() {
            self.risk
        } else {
            u64::MAX
        };
        let mut settled = 0;
        while settled < FRAMES {
            m.leases += 1;
            let t = m.leases;
            let mut w = Window {
                index: t,
                ..Default::default()
            };
            let ceiling = self.slots - m.missed;
            if t <= self.ttl && ceiling > 0 {
                let n = self
                    .batch
                    .min(self.records - m.registered)
                    .min(keys.len() as u32 - m.registered);
                for &(_, _, id) in &keys[m.registered as usize..(m.registered + n) as usize] {
                    if let Some(trial) = &mut detail {
                        let row = &mut trial.offers[id as usize];
                        row.round = t;
                        row.reason = Reason::Recorded;
                    }
                    let p = past[id as usize];
                    let allowance = if self.rule.staged() {
                        (1 + p.paid).min(8)
                    } else {
                        FRAMES
                    };
                    queue.push(Candidate {
                        id,
                        priority: sample(self.seed ^ order.rotate_left(13), self.key(order, id)),
                        wins: 0,
                        uses: 0,
                        tested: 0,
                        allowance,
                    });
                }
                m.registered += n;
            } else {
                queue.clear();
            }
            if m.registered == self.records {
                closed.get_or_insert(Reason::NoRecords);
            }
            if t > self.ttl {
                closed.get_or_insert(Reason::Expired);
            }
            w.admitted = m.registered;
            w.places = if t <= self.ttl { ceiling } else { 0 }
                .min(adaptive)
                .min(FRAMES - settled - retries.len() as u32);
            let mut free = w.places;
            let mut held = 0;
            let mut shared_busy = false;
            let mut lost = Vec::new();
            if self.rule == Rule::Random {
                for c in &mut queue {
                    c.priority = sample(
                        self.seed ^ order.rotate_left(13) ^ t.rotate_left(20),
                        self.key(order, c.id),
                    );
                }
            }
            queue.sort_unstable_by_key(|c| (c.priority, c.id));
            let mut won = 0;
            queue.retain_mut(|c| {
                if free == 0 {
                    return true;
                }
                let id = c.id as usize;
                let rate = if id == 0 { self.bid } else { NEW_RATE };
                let mut reading = None;
                let reason = if rate > VETERAN_RATE {
                    Reason::Price
                } else if c.wins >= c.allowance {
                    Reason::Stage
                } else {
                    let test = self.rule.screens()
                        && (c.tested == 0
                            || t - c.tested >= self.validity
                            || c.uses >= self.frequency);
                    let due = if test { self.check_cost } else { 0 };
                    if m.risk_used + held + due + self.lost_cost > limit {
                        m.denied += 1;
                        w.refused += 1;
                        Reason::Risk
                    } else {
                        let mut passed = true;
                        if test {
                            let (report, capable) = self.response(order, t, c.id);
                            reading = Some(report);
                            passed = report.passed;
                            m.capable += u32::from(capable);
                            m.tests += 1;
                            w.tests += 1;
                            m.risk_used += due;
                            m.accepted += u32::from(passed);
                            m.false_reject += u32::from(!passed && capable);
                            m.false_accept += u32::from(passed && !capable);
                            c.tested = t;
                            c.uses = 0;
                        }
                        if !passed {
                            w.rejected += 1;
                            Reason::Test
                        } else {
                            // Reserve the worst case until the round closes.
                            // Only actual losses become charges.
                            held += self.lost_cost;
                            free -= 1;
                            c.uses += 1;
                            let frame = frames;
                            frames += 1;
                            let success =
                                if c.id >= self.honest && self.topology == Topology::Shared {
                                    !std::mem::replace(&mut shared_busy, true)
                                } else {
                                    self.response(order, t, c.id).1
                                };
                            if detail.is_some() {
                                w.picks.push(Pick {
                                    id: c.id + 1,
                                    frame,
                                    veteran: false,
                                    rate,
                                    success,
                                    retry: false,
                                });
                            }
                            if success {
                                past[id].paid += 1;
                                c.wins += 1;
                                won += 1;
                                m.wins += 1;
                                m.payments += rate;
                                Reason::Paid
                            } else {
                                past[id].failed += 1;
                                lost.push(frame);
                                Reason::Lost
                            }
                        }
                    }
                };
                if let Some(trial) = &mut detail {
                    let row = &mut trial.offers[id];
                    row.wins = c.wins;
                    if reading.is_some() {
                        row.reading = reading;
                    }
                    row.reason = reason;
                    w.decisions.push((c.id + 1, reason));
                }
                reason == Reason::Paid
            });
            w.lost = lost.len() as u32;
            m.missed += w.lost;
            m.risk_used += self.lost_cost * u64::from(w.lost);
            if m.missed >= self.slots {
                closed.get_or_insert(Reason::NoSlots);
            }
            if self.rule.learns() {
                adaptive = if w.lost > won {
                    adaptive.div_ceil(2)
                } else {
                    (adaptive + won).min(self.slots)
                };
            }
            let served = self.workers.min(FRAMES - settled - won - w.lost);
            for veteran in 1..=served {
                let retry = retries.pop_front();
                let frame = retry.unwrap_or_else(|| {
                    frames += 1;
                    frames - 1
                });
                if detail.is_some() {
                    w.picks.push(Pick {
                        id: veteran,
                        frame,
                        veteran: true,
                        rate: VETERAN_RATE,
                        success: true,
                        retry: retry.is_some(),
                    });
                }
            }
            retries.extend(lost);
            m.payments += u64::from(served) * VETERAN_RATE;
            settled += served + won;
            w.settled = settled;
            w.expense = m.risk_used;
            if let Some(trial) = &mut detail {
                trial.rounds.push(w);
            }
        }
        let waiting = keys.len() as u32 - m.registered;
        match closed {
            Some(Reason::NoSlots) => m.no_slots = waiting,
            Some(Reason::NoRecords) => m.no_records = waiting,
            Some(Reason::Expired) => m.expired = waiting,
            _ => (),
        }
        if let Some(trial) = detail {
            for row in &mut trial.offers {
                if row.round == 0 {
                    row.reason = closed.unwrap_or(Reason::Waiting);
                } else if row.reason == Reason::Recorded && m.leases > self.ttl {
                    row.reason = Reason::Expired;
                }
            }
        }
        debug_assert_eq!(frames, FRAMES + 1);
        debug_assert_eq!(retries.len(), 0);
        debug_assert!(m.risk_used <= self.exposure());
        m.worst = m.leases;
        m.paid = settled;
        m.charges = m.risk_used + u64::from(settled) * (VERIFY + FEE);
        m.worst_risk = m.risk_used;
        m.returned = m.reserved - m.payments - m.charges;
        m.delay =
            u64::from(m.leases.saturating_sub(FRAMES.div_ceil(self.workers))) * self.delay_cost;
        m
    }
}
impl Metrics {
    fn add(&mut self, r: Self) {
        self.wins += r.wins;
        self.missed += r.missed;
        self.registered += r.registered;
        self.expired += r.expired;
        self.no_records += r.no_records;
        self.no_slots += r.no_slots;
        self.leases += r.leases;
        self.tests += r.tests;
        self.accepted += r.accepted;
        self.false_accept += r.false_accept;
        self.false_reject += r.false_reject;
        self.capable += r.capable;
        self.denied += r.denied;
        self.paid += r.paid;
        self.payments += r.payments;
        self.risk_used += r.risk_used;
        self.charges += r.charges;
        self.returned += r.returned;
        self.reserved += r.reserved;
        self.delay += r.delay;
    }
}
