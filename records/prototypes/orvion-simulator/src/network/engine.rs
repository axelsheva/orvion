use super::model::*;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy)]
struct Review {
    index: usize,
    lease: Lease,
    invalid: bool,
    disputed: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Stats {
    pub paid: u32,
    pub expired: u32,
    pub duplicates: u32,
    pub late: u32,
    pub peak_offline: u32,
    pub checked: u32,
    pub disputes: u32,
    pub invalid: u32,
    pub submitted: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Experiment {
    pub plan: Plan,
    pub time: u32,
    pub stats: Stats,
    pub nodes: Vec<Node>,
    pub customers: Vec<Customer>,
    pub orders: Vec<Order>,
    #[serde(skip)]
    pub events: Vec<Event>,
    #[serde(skip)]
    next_job: usize,
    #[serde(skip)]
    reviews: BTreeMap<u32, Vec<Review>>,
}

impl Experiment {
    pub fn new(plan: Plan) -> Checked<Self> {
        plan.validate()?;
        let customers = (1..=plan.customers)
            .map(|id| Customer {
                id,
                name: format!("Studio {id:02}"),
                available: plan.funds,
            })
            .collect();
        let mut s = Self {
            plan,
            customers,
            time: 0,
            stats: Stats::default(),
            nodes: vec![],
            orders: vec![],
            events: vec![],
            next_job: 0,
            reviews: BTreeMap::new(),
        };
        for (kind, count) in [
            (Kind::Compute, s.plan.nodes),
            (Kind::Storage, s.plan.support),
            (Kind::Hosting, s.plan.support),
            (Kind::Validator, s.plan.support),
        ] {
            for _ in 0..count {
                s.push_node(machine(&s.plan, s.nodes.len() as u32 + 1, kind));
            }
        }
        s.log(Change::Started, 0, 0, 0, 0, 0);
        for i in 0..s.plan.orders {
            let title = [
                "Лунный мост",
                "Полярная станция",
                "Берег океана",
                "Сад камней",
                "Затмение",
                "Долина",
            ][i as usize % 6];
            let id = s.push_job(Draft {
                title: format!("{title} · {:02}", i + 1),
                customer: 1 + i % s.plan.customers,
                count: s.plan.frames,
                resolution: 1080,
                vram: 8,
                limit: s.plan.limit,
                budget: s.plan.limit * u64::from(s.plan.frames),
                deadline: s.plan.deadline,
                lease: s.plan.lease,
                review_pct: s.plan.review_pct,
            });
            s.fund(id)?;
        }
        s.assign();
        Ok(s)
    }

    pub(super) fn push_node(&mut self, machine: Machine) {
        self.nodes.push(Node {
            id: self.nodes.len() as u32 + 1,
            machine,
            online: true,
            enabled: true,
            interrupted: false,
            active: None,
            earned: 0,
            paid: 0,
            lost: 0,
        });
    }

    pub(super) fn push_job(&mut self, draft: Draft) -> u32 {
        let id = self.orders.len() as u32 + 1;
        self.orders.push(Order {
            id,
            state: Stage::Approval,
            cancelled: false,
            created: self.time,
            expires: 0,
            reserved: 0,
            spent: 0,
            returned: 0,
            paid: 0,
            leased: 0,
            checking: 0,
            refunded: 0,
            queue: Default::default(),
            frames: vec![],
            draft,
        });
        id
    }

    pub(super) fn fund(&mut self, id: u32) -> Checked<()> {
        let order = &mut self.orders[id as usize - 1];
        let account = &mut self.customers[order.draft.customer as usize - 1];
        let amount = order.draft.budget;
        if order.state != Stage::Approval || account.available < amount {
            return Err("Проверьте запрос и доступный баланс.");
        }
        account.available -= amount;
        order.reserved = amount;
        order.state = Stage::Active;
        order.expires = self.time + order.draft.deadline;
        order.frames = (1..=order.draft.count)
            .map(|number| Frame {
                number,
                ceiling: order.draft.limit,
                state: Status::Waiting,
                attempt: 0,
                node: 0,
                rate: 0,
            })
            .collect();
        order.queue = (1..=order.draft.count).collect();
        self.log(Change::Reserve, id, 0, 0, 0, amount);
        Ok(())
    }

    pub fn balance(&self) -> Balance {
        Balance {
            initial: self.plan.funds * self.customers.len() as u64,
            available: self.customers.iter().map(|c| c.available).sum(),
            reserved: self.orders.iter().map(|o| o.reserved).sum(),
            paid: self.nodes.iter().map(|n| n.earned).sum(),
            returned: self.orders.iter().map(|o| o.returned).sum(),
        }
    }

    pub fn complete(&self) -> bool {
        !self
            .orders
            .iter()
            .any(|o| matches!(o.state, Stage::Active | Stage::Approval))
    }

    pub(super) fn log(
        &mut self,
        kind: Change,
        job: u32,
        frame: u32,
        node: u32,
        attempt: u32,
        amount: u64,
    ) {
        self.events.push(Event {
            id: self.events.len() + 1,
            time: self.time,
            kind,
            job,
            frame,
            node,
            attempt,
            amount,
        });
    }

    // Rotate orders after each assignment. The lease freezes price and attempt.
    pub(super) fn assign(&mut self) {
        let count = self.orders.len();
        if count == 0 {
            return;
        }
        for i in 0..self.nodes.len() {
            let node = &self.nodes[i];
            let m = &node.machine;
            if !node.online || node.active.is_some() || m.kind != Kind::Compute {
                continue;
            }
            let Some(j) = (0..count).map(|k| (self.next_job + k) % count).find(|&j| {
                let o = &self.orders[j];
                o.state == Stage::Active
                    && m.vram >= o.draft.vram
                    && o.queue.front().is_some_and(|&id| {
                        let frame = &o.frames[id as usize - 1];
                        m.rate <= frame.ceiling
                            && !(m.profile == Profile::Invalid && frame.node == node.id)
                    })
            }) else {
                continue;
            };
            self.next_job = (j + 1) % count;
            let order = &mut self.orders[j];
            let frame = order.queue.pop_front().expect("nonempty order");
            let f = &mut order.frames[frame as usize - 1];
            f.state = Status::Leased;
            f.attempt += 1;
            f.node = node.id;
            f.rate = m.rate;
            order.leased += 1;
            let lease = Lease {
                job: order.id,
                frame,
                attempt: f.attempt,
                rate: m.rate,
                invalid: m.profile == Profile::Invalid,
                due: self.time
                    + m.seconds
                        * order.draft.resolution.div_ceil(1080)
                        * if m.profile == Profile::Slow { 3 } else { 1 },
                expires: self.time + order.draft.lease,
            };
            self.nodes[i].active = Some(lease);
            self.log(
                Change::Lease,
                lease.job,
                frame,
                i as u32 + 1,
                lease.attempt,
                lease.rate,
            );
        }
    }

    fn availability(&mut self) {
        if self.time == self.plan.fail_at && self.plan.fail_pct > 0 {
            let mut targets: Vec<_> = self
                .nodes
                .iter()
                .filter(|n| n.machine.kind == Kind::Compute)
                .map(|n| n.id)
                .collect();
            if self.plan.scenario != Scenario::Partition {
                targets.sort_by_key(|&id| sample(self.plan.seed, id + 5000));
            }
            let count = (targets.len() * self.plan.fail_pct as usize).div_ceil(100);
            for &id in targets.iter().take(count) {
                self.nodes[id as usize - 1].interrupted = true;
            }
        }
        if self.time == self.plan.restore_at {
            for node in &mut self.nodes {
                node.interrupted = false;
            }
        }
        self.sync_nodes();
    }

    pub(super) fn sync_nodes(&mut self) {
        let mut offline = 0;
        for i in 0..self.nodes.len() {
            let node = &mut self.nodes[i];
            let profile_up = match node.machine.profile {
                Profile::Periodic => self.time % 60 < 40,
                Profile::Limited => self.time % 120 < 65,
                Profile::Unstable => {
                    !sample(self.plan.seed ^ (self.time / 12), node.id).is_multiple_of(5)
                }
                _ => true,
            };
            let online = node.enabled && !node.interrupted && profile_up;
            if !online {
                offline += 1;
            }
            if node.online == online {
                continue;
            }
            node.online = online;
            self.log(
                if online {
                    Change::Online
                } else {
                    Change::Offline
                },
                0,
                0,
                i as u32 + 1,
                0,
                0,
            );
        }
        self.stats.peak_offline = self.stats.peak_offline.max(offline);
    }

    fn expire(&mut self, i: usize, lease: Lease) {
        let o = &mut self.orders[lease.job as usize - 1];
        let f = &mut o.frames[lease.frame as usize - 1];
        f.state = Status::Waiting;
        o.leased -= 1;
        o.queue.push_front(lease.frame);
        self.nodes[i].lost += 1;
        self.nodes[i].active = None;
        self.stats.expired += 1;
        self.log(
            Change::Expired,
            lease.job,
            lease.frame,
            i as u32 + 1,
            lease.attempt,
            0,
        );
    }

    fn submit(&mut self, i: usize, lease: Lease) -> Checked<()> {
        let frame = &self.orders[lease.job as usize - 1].frames[lease.frame as usize - 1];
        if self.time > lease.expires || lease.attempt != frame.attempt || frame.node != i as u32 + 1
        {
            self.stats.late += 1;
            self.log(
                Change::Late,
                lease.job,
                lease.frame,
                i as u32 + 1,
                lease.attempt,
                0,
            );
            return Ok(());
        }
        if frame.state != Status::Leased {
            self.stats.duplicates += 1;
            self.log(
                Change::Duplicate,
                lease.job,
                lease.frame,
                i as u32 + 1,
                lease.attempt,
                0,
            );
            return Ok(());
        }
        self.nodes[i].active = None;
        self.stats.submitted += 1;
        let special = lease.job == 1
            && lease.frame == self.orders[0].draft.count.min(37)
            && lease.attempt == 1;
        let invalid = (self.plan.scenario == Scenario::Invalid && special) || lease.invalid;
        let disputed = invalid || (self.plan.scenario == Scenario::Dispute && special);
        let order = &mut self.orders[lease.job as usize - 1];
        let checked = disputed
            || sample(self.plan.seed ^ lease.job, lease.frame) % 100 < order.draft.review_pct;
        order.leased -= 1;
        order.checking += 1;
        order.frames[lease.frame as usize - 1].state = if disputed {
            Status::Disputed
        } else {
            Status::Checking
        };
        if checked {
            self.stats.checked += 1;
            if disputed {
                self.stats.disputes += 1;
            }
            self.log(
                if disputed {
                    Change::Dispute
                } else {
                    Change::Review
                },
                lease.job,
                lease.frame,
                i as u32 + 1,
                lease.attempt,
                lease.rate,
            );
            self.reviews
                .entry(self.time + if disputed { 12 } else { 2 })
                .or_default()
                .push(Review {
                    index: i,
                    lease,
                    invalid,
                    disputed,
                });
        } else {
            self.pay(i, lease)?;
        }
        if self.stats.submitted * self.plan.duplicates % 100 < self.plan.duplicates {
            self.submit(i, lease)?;
        }
        Ok(())
    }

    fn resolve(&mut self, review: Review) -> Checked<()> {
        let Review {
            index,
            lease,
            invalid,
            disputed,
        } = review;
        if invalid {
            let j = lease.job as usize - 1;
            let order = &mut self.orders[j];
            let already_stopped = self.time > order.expires;
            order.checking -= 1;
            let frame = &mut order.frames[lease.frame as usize - 1];
            if self.time >= order.expires {
                frame.state = Status::Refunded;
                order.refunded += 1;
            } else {
                frame.state = Status::Waiting;
                order.queue.push_front(lease.frame);
            }
            self.stats.invalid += 1;
            self.log(
                Change::Invalid,
                lease.job,
                lease.frame,
                index as u32 + 1,
                lease.attempt,
                0,
            );
            // On the deadline itself stop_order will release the unclaimed amount.
            if already_stopped {
                self.refund(j, lease.rate);
            }
            return Ok(());
        }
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
        self.pay(index, lease)
    }

    fn pay(&mut self, i: usize, lease: Lease) -> Checked<()> {
        let o = &mut self.orders[lease.job as usize - 1];
        let f = &mut o.frames[lease.frame as usize - 1];
        if !matches!(f.state, Status::Checking | Status::Disputed)
            || f.attempt != lease.attempt
            || f.node != self.nodes[i].id
            || f.rate != lease.rate
            || o.reserved < lease.rate
        {
            return Err("Нарушена связь выплаты с попыткой кадра.");
        }
        f.state = Status::Paid;
        o.checking -= 1;
        o.paid += 1;
        o.spent += lease.rate;
        o.reserved -= lease.rate;
        self.nodes[i].earned += lease.rate;
        self.nodes[i].paid += 1;
        self.stats.paid += 1;
        self.log(
            Change::Payment,
            lease.job,
            lease.frame,
            i as u32 + 1,
            lease.attempt,
            lease.rate,
        );
        Ok(())
    }

    fn refund(&mut self, j: usize, amount: u64) {
        if amount == 0 {
            return;
        }
        let o = &mut self.orders[j];
        self.customers[o.draft.customer as usize - 1].available += amount;
        o.returned += amount;
        o.reserved -= amount;
        self.log(Change::Refund, j as u32 + 1, 0, 0, 0, amount);
    }

    pub(super) fn close(&mut self, j: usize, state: Stage) {
        self.orders[j].state = state;
        self.refund(j, self.orders[j].reserved);
        self.log(Change::Finished, j as u32 + 1, 0, 0, 0, 0);
    }

    // JOB-03. When only contested work remains, release the free amount.
    // A retry can use only the amount still held for that individual frame.
    fn hold_disputes(&mut self, j: usize) {
        let order = &mut self.orders[j];
        if order.checking == 0
            || !order.queue.is_empty()
            || order.leased != 0
            || !order.frames.iter().any(|f| f.state == Status::Disputed)
        {
            return;
        }
        let mut hold = 0;
        for f in &mut order.frames {
            if matches!(f.state, Status::Checking | Status::Disputed) {
                f.ceiling = f.rate;
                hold += f.rate;
            }
        }
        let release = order.reserved - hold;
        self.refund(j, release);
    }

    // Keep submitted frames and their individual reserves until the verdict.
    pub(super) fn stop_order(&mut self, j: usize) {
        let order = &mut self.orders[j];
        order.expires = self.time;
        order.queue.clear();
        order.leased = 0;
        for f in &mut order.frames {
            if matches!(f.state, Status::Waiting | Status::Leased) {
                f.state = Status::Refunded;
                order.refunded += 1;
            }
        }
        for n in &mut self.nodes {
            if n.active.is_some_and(|a| a.job == order.id) {
                n.active = None;
            }
        }
        let hold = order
            .frames
            .iter()
            .filter(|f| matches!(f.state, Status::Checking | Status::Disputed))
            .map(|f| f.rate)
            .sum::<u64>();
        let release = order.reserved - hold;
        order.reserved = hold;
        order.returned += release;
        self.customers[order.draft.customer as usize - 1].available += release;
        self.log(Change::Closed, j as u32 + 1, 0, 0, 0, release);
    }

    pub fn advance(&mut self, seconds: u32) -> Checked<()> {
        for _ in 0..seconds {
            if !self.orders.iter().any(|o| o.state == Stage::Active) {
                break;
            }
            if self.events.len() > 300_000 {
                return Err(
                    "Достигнут предел журнала в 300 000 событий. Сохраните отчёт и уменьшите нагрузку.",
                );
            }
            self.time += 1;
            if self.plan.scenario == Scenario::Recovery && self.time == self.plan.fail_at {
                self.log(Change::Recovery, 0, 0, 0, 0, 0);
            }
            let mut stale = Vec::new();
            self.availability();
            for review in self.reviews.remove(&self.time).unwrap_or_default() {
                self.resolve(review)?;
            }
            for i in 0..self.nodes.len() {
                if let Some(lease) = self.nodes[i].active {
                    if self.time > lease.expires {
                        self.expire(i, lease);
                        stale.push((i, lease));
                    } else if self.time >= lease.due && self.nodes[i].online {
                        self.submit(i, lease)?;
                    }
                }
            }
            for j in 0..self.orders.len() {
                let o = &self.orders[j];
                if o.state != Stage::Active {
                    continue;
                }
                if o.cancelled && o.checking == 0 {
                    self.close(j, Stage::Cancelled);
                } else if o.paid == o.draft.count {
                    self.close(j, Stage::Paid);
                } else if self.time >= o.expires {
                    // The last frame can enter review on this tick with an empty queue.
                    if self.time == o.expires {
                        self.stop_order(j);
                    }
                    if self.orders[j].checking == 0 {
                        self.close(j, Stage::Closed);
                    }
                } else {
                    self.hold_disputes(j);
                }
            }
            self.assign();
            // Deliver old results after reassignment through the normal submission path.
            for (i, lease) in stale {
                self.submit(i, lease)?;
            }
            let b = self.balance();
            if b.initial != b.available + b.reserved + b.paid {
                return Err("Сумма на счетах изменилась.");
            }
        }
        Ok(())
    }
}
