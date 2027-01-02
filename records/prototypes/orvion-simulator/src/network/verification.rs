//! Mock independent comparison and panel. Reviewers have a separate ID range.
//! A timeout causes a retry and never counts as a unanimous mismatch.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Ruling {
    Accept,
    Reject,
    Timeout,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Case {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<Objection>,
    pub id: u32,
    pub job: u32,
    pub frame: u32,
    pub node: u32,
    pub attempt: u32,
    pub time: u32,
    pub due: u32,
    pub resolved: Option<u32>,
    pub rate: u64,
    pub reviewer: u32,
    pub panel: [u32; 3],
    pub mismatch: bool,
    pub disputed: bool,
    pub challenged: bool,
    pub ruling: Option<Ruling>,
    pub costs: Costs,
    pub sample_pct: u32,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Review {
    index: usize,
    lease: Lease,
    invalid: bool,
    disputed: bool,
    id: Option<u32>,
}

impl Experiment {
    pub(super) fn charge(
        &mut self,
        i: usize,
        lease: Lease,
        kind: Change,
        amount: u64,
    ) -> Checked<()> {
        if amount == 0 {
            return Ok(());
        }
        let o = &mut self.orders[lease.job as usize - 1];
        let f = &mut o.frames[lease.frame as usize - 1];
        if amount > f.remaining
            || amount > o.reserved
            || f.attempt != lease.attempt
            || f.node != i as u32 + 1
        {
            return Err("Не хватает доли на расходы кадра.");
        }
        match kind {
            Change::CheckFee => o.costs.checks += amount,
            Change::PanelFee => o.costs.panels += amount,
            Change::Commission => o.costs.fees += amount,
            _ => return Err("Неверная статья расхода."),
        }
        o.reserved -= amount;
        f.remaining -= amount;
        self.log(
            kind,
            lease.job,
            lease.frame,
            i as u32 + 1,
            lease.attempt,
            amount,
        );
        Ok(())
    }

    pub(super) fn open_review(
        &mut self,
        index: usize,
        lease: Lease,
        invalid: bool,
        disputed: bool,
    ) -> Checked<()> {
        let terms = self.orders[lease.job as usize - 1].terms;
        let due = self.time
            + if disputed {
                12
            } else if terms.is_some() {
                6
            } else {
                2
            };
        let checks = terms.map_or(0, |t| t.check);
        self.charge(index, lease, Change::CheckFee, checks)?;
        self.nodes[index].history.checked += 1;
        if terms.is_some() {
            self.nodes[index].reviewing = true;
        }
        let id = if self.batch {
            None
        } else {
            let id = self.cases.len() as u32 + 1;
            let key = sample(
                self.plan.seed ^ lease.job ^ lease.attempt.rotate_left(16),
                lease.frame,
            );
            let pick = |offset: u32| 10_001 + (key % 97 + offset * 17) % 97;
            self.cases.push(Case {
                reason: None,
                id,
                job: lease.job,
                frame: lease.frame,
                node: index as u32 + 1,
                attempt: lease.attempt,
                time: self.time,
                due,
                resolved: None,
                rate: lease.rate,
                reviewer: pick(0),
                panel: [pick(1), pick(2), pick(3)],
                mismatch: invalid,
                disputed,
                challenged: false,
                ruling: None,
                costs: Costs {
                    checks,
                    ..Costs::default()
                },
                sample_pct: lease.sample_pct,
            });
            Some(id)
        };
        self.reviews.entry(due).or_default().push(Review {
            index,
            lease,
            invalid,
            disputed,
            id,
        });
        Ok(())
    }

    fn take_case(&mut self, id: u32, disputed: bool) -> Checked<Review> {
        let case = self
            .cases
            .get(id.wrapping_sub(1) as usize)
            .ok_or("Проверка не найдена.")?;
        if case.resolved.is_some()
            || case.disputed != disputed
            || self.orders[case.job as usize - 1].terms.is_none()
        {
            return Err("Решение уже принято или действие недоступно.");
        }
        let bucket = self
            .reviews
            .get_mut(&case.due)
            .ok_or("Срок проверки прошёл.")?;
        let pos = bucket
            .iter()
            .position(|r| r.id == Some(id))
            .ok_or("Проверка уже завершена.")?;
        Ok(bucket.remove(pos))
    }

    pub(super) fn challenge(&mut self, id: u32) -> Checked<()> {
        let mut review = self.take_case(id, false)?;
        review.disputed = true;
        let l = review.lease;
        let case = &mut self.cases[id as usize - 1];
        case.challenged = true;
        case.disputed = true;
        case.due = self.time + 12;
        self.reviews.entry(case.due).or_default().push(review);
        self.stats.disputes += 1;
        let j = l.job as usize - 1;
        self.orders[j].frames[l.frame as usize - 1].state = Status::Disputed;
        self.log(
            Change::Objection,
            l.job,
            l.frame,
            review.index as u32 + 1,
            l.attempt,
            0,
        );
        if self.time < self.orders[j].expires {
            self.finish_order(j);
        }
        Ok(())
    }

    pub(super) fn rule(&mut self, id: u32, ruling: Ruling) -> Checked<()> {
        let review = self.take_case(id, true)?;
        let j = review.lease.job as usize - 1;
        self.resolve(review, Some(ruling))?;
        self.finish_order(j);
        Ok(())
    }

    pub(super) fn resolve(&mut self, review: Review, manual: Option<Ruling>) -> Checked<()> {
        let Review {
            index,
            lease,
            invalid,
            disputed,
            id,
        } = review;
        let ruling = manual.unwrap_or(if invalid {
            Ruling::Reject
        } else {
            Ruling::Accept
        });
        let j = lease.job as usize - 1;
        let terms = self.orders[j].terms;
        // A classic review can finish while this node waits for a different market verdict.
        if terms.is_some() {
            self.nodes[index].reviewing = false;
        }
        let panels = if disputed && ruling != Ruling::Timeout {
            terms.map_or(0, |t| t.panel)
        } else {
            0
        };
        self.charge(index, lease, Change::PanelFee, panels)?;
        if let Some(id) = id {
            let case = &mut self.cases[id as usize - 1];
            case.resolved = Some(self.time);
            case.ruling = Some(ruling);
            case.costs.panels = panels;
            if ruling == Ruling::Accept {
                case.costs.fees = terms.map_or(0, |t| t.fee);
            }
        }
        if ruling == Ruling::Accept {
            if disputed {
                self.log(
                    Change::Resolved,
                    lease.job,
                    lease.frame,
                    index as u32 + 1,
                    lease.attempt,
                    lease.rate,
                );
            }
            return self.pay(index, lease);
        }
        let order = &mut self.orders[j];
        let stopped = order.cancelled || self.time >= order.expires;
        let was_stopped = order.cancelled || self.time > order.expires;
        order.checking -= 1;
        let f = &mut order.frames[lease.frame as usize - 1];
        let mut release = 0;
        let h = &mut self.nodes[index].history;
        h.failures += 1;
        let mut restrict = false;
        if ruling == Ruling::Reject {
            h.invalid += 1;
            self.stats.invalid += 1;
            if terms.is_some() && h.invalid >= self.trust.strikes {
                h.restricted = true;
                h.appeal = Appeal::None;
                restrict = true;
            }
        }
        if let Some(t) = terms {
            order.novice_losses += u32::from(lease.novice);
            f.excluded.push(index as u32 + 1);
            f.novice_failed |= lease.novice;
            f.ceiling = f.ceiling.min(f.remaining.saturating_sub(t.overhead()));
        }
        if stopped {
            f.state = Status::Refunded;
            order.refunded += 1;
            if terms.is_some() {
                release = std::mem::take(&mut f.remaining);
            } else if was_stopped {
                release = lease.rate;
            }
        } else {
            f.state = Status::Waiting;
            order.queue.push_front(lease.frame);
        }
        self.log(
            if ruling == Ruling::Timeout {
                Change::Timeout
            } else {
                Change::Invalid
            },
            lease.job,
            lease.frame,
            index as u32 + 1,
            lease.attempt,
            0,
        );
        if restrict {
            self.log(
                Change::Restricted,
                lease.job,
                lease.frame,
                index as u32 + 1,
                lease.attempt,
                0,
            );
        }
        self.refund(j, release);
        Ok(())
    }
}
