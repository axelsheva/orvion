use super::model::*;
use super::pricing::*;
use super::verification::*;
use serde::Serialize;
use std::collections::BTreeMap;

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
    #[serde(skip)]
    pub cloud: Box<super::cloud::Cloud>,
    #[serde(skip)]
    pub storage: Box<super::storage::Vault>,
    #[serde(skip)]
    pub inference: Box<super::inference::Service>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub admission: Option<Box<super::admission::Live>>,
    pub plan: Plan,
    #[serde(skip)]
    pub(super) trust: super::TrustRules,
    #[serde(skip)]
    pub(super) track: bool,
    pub time: u32,
    pub stats: Stats,
    pub nodes: Vec<Node>,
    pub customers: Vec<Customer>,
    pub orders: Vec<Order>,
    #[serde(skip)]
    pub events: Vec<Event>,
    #[serde(skip)]
    pub(super) next_job: usize,
    pub prices: std::collections::VecDeque<Point>,
    #[serde(skip)]
    pub cases: Vec<Case>,
    #[serde(skip)]
    pub(super) watch: Option<(u32, u32, u32)>,
    #[serde(skip)]
    pub(super) auction: Option<Auction>,
    #[serde(skip)]
    pub(super) batch: bool,
    #[serde(skip)]
    pub(super) meter: super::study::Meter,
    #[serde(skip)]
    pub(super) last_close: u32,
    #[serde(skip)]
    pub(super) reviews: BTreeMap<u32, Vec<Review>>,
}

impl Experiment {
    pub fn new(plan: Plan) -> Checked<Self> {
        Self::start(plan, false, None)
    }

    pub(super) fn start(plan: Plan, batch: bool, watch: Option<(u32, u32, u32)>) -> Checked<Self> {
        if !batch {
            plan.validate()?;
        }
        let customers = (1..=plan.customers)
            .map(|id| Customer {
                id,
                name: format!("Studio {id:02}"),
                available: plan.funds,
            })
            .collect();
        let mut s = Self {
            cloud: Default::default(),
            storage: Default::default(),
            inference: Default::default(),
            admission: None,
            trust: super::TrustRules::default(),
            track: !batch,
            plan,
            batch,
            meter: Default::default(),
            last_close: 0,
            watch,
            auction: None,
            cases: vec![],
            prices: Default::default(),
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
        s.prepare_market();
        s.init_access();
        s.log(Change::Started, 0, 0, 0, 0, 0);
        if !batch {
            for i in 0..s.plan.orders {
                s.schedule(i, 8)?;
            }
            s.assign();
        }
        Ok(s)
    }

    pub(super) fn schedule(&mut self, i: u32, vram: u32) -> Checked<()> {
        let s = self;
        let title = [
            "Лунный мост",
            "Полярная станция",
            "Берег океана",
            "Сад камней",
            "Затмение",
            "Долина",
        ][i as usize % 6];
        let id = s.push_job(
            Draft {
                title: format!("{title} · {:02}", i + 1),
                customer: 1 + i % s.plan.customers,
                count: s.plan.frames,
                resolution: 1080,
                vram,
                limit: s.plan.limit,
                budget: s.plan.per_frame() * u64::from(s.plan.frames),
                deadline: s.plan.deadline,
                lease: s.plan.lease,
                review_pct: s.plan.review_pct,
            },
            s.plan.market.as_ref().map(|m| m.terms),
        );
        s.fund(id)
    }

    pub(super) fn push_node(&mut self, machine: Machine) {
        self.nodes.push(Node {
            outage_until: 0,
            access: super::Participation::new(self.nodes.len() as u32 + 1, self.time),
            id: self.nodes.len() as u32 + 1,
            machine,
            online: true,
            enabled: true,
            interrupted: false,
            active: None,
            earned: 0,
            paid: 0,
            lost: 0,
            history: History {
                offered_at: self.time,
                ..History::default()
            },
            reviewing: false,
        });
    }

    pub(super) fn push_job(&mut self, draft: Draft, terms: Option<Terms>) -> u32 {
        let id = self.orders.len() as u32 + 1;
        self.orders.push(Order {
            render: None,
            rules: self.trust,
            id,
            state: Stage::Approval,
            cancelled: false,
            created: self.time,
            expires: 0,
            reserved: 0,
            spent: 0,
            terms,
            costs: Costs::default(),
            novices: 0,
            novice_losses: 0,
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
                remaining: if order.terms.is_some() {
                    amount / u64::from(order.draft.count)
                        + u64::from(u64::from(number) <= amount % u64::from(order.draft.count))
                } else {
                    0
                },
                excluded: vec![],
                novice_failed: false,
            })
            .collect();
        order.queue = (1..=order.draft.count).collect();
        self.log(Change::Reserve, id, 0, 0, 0, amount);
        Ok(())
    }

    pub fn balance(&self) -> Balance {
        let storage = self.storage.totals();
        let inference = self.inference.totals();
        Balance {
            initial: self.plan.funds * self.customers.len() as u64,
            available: self.customers.iter().map(|c| c.available).sum(),
            reserved: self.orders.iter().map(|o| o.reserved).sum::<u64>()
                + self.cloud.held()
                + storage.held
                + inference.held,
            charges: self.orders.iter().map(|o| o.costs.total()).sum::<u64>() + inference.charges(),
            paid: self.nodes.iter().map(|n| n.earned).sum::<u64>()
                + self.cloud.spent
                + storage.paid
                + inference.work,
            returned: self.orders.iter().map(|o| o.returned).sum::<u64>()
                + self.cloud.refunded
                + storage.returned
                + inference.returned,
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
        if self.track && node != 0 {
            let n = &mut self.nodes[node as usize - 1];
            n.access.observe(
                kind,
                super::PointInTime {
                    time: self.time,
                    job,
                    frame,
                    attempt,
                    amount,
                },
                n.paid,
            );
        }
        if self.batch {
            self.meter.events += 1;
            if kind == Change::Lease {
                if attempt == 1 {
                    self.meter
                        .waits
                        .push(self.time - self.orders[job as usize - 1].created);
                } else {
                    self.meter.retries += 1;
                }
            }
            if kind == Change::Finished {
                self.last_close = self.time;
            }
            return;
        }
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
        if self.admission.is_some() {
            return;
        }
        // An unapproved or declined quote cannot change the classic scheduler.
        if self.plan.market.is_some()
            || self
                .orders
                .iter()
                .any(|o| o.state == Stage::Active && o.terms.is_some())
        {
            self.assign_market();
        } else {
            self.classic();
        }
        self.record_price();
    }

    fn classic(&mut self) {
        let count = self.orders.len();
        if count == 0 {
            return;
        }
        for i in 0..self.nodes.len() {
            let node = &self.nodes[i];
            let m = &node.machine;
            if !node.online
                || node.active.is_some()
                || node.reviewing
                || node.history.restricted
                || m.kind != Kind::Compute
            {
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
            self.issue(i, j);
        }
    }

    pub(super) fn availability(&mut self) {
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
            let online =
                node.enabled && !node.interrupted && profile_up && node.outage_until <= self.time;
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
        self.account_time(i, lease);
        let o = &mut self.orders[lease.job as usize - 1];
        let f = &mut o.frames[lease.frame as usize - 1];
        if o.terms.is_some() {
            f.excluded.push(self.nodes[i].id);
            f.novice_failed |= lease.novice;
            o.novice_losses += u32::from(lease.novice);
        }
        self.nodes[i].history.failures += 1;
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
        self.account_time(i, lease);
        self.nodes[i].active = None;
        self.stats.submitted += 1;
        let special = lease.job == 1
            && lease.frame == self.orders[0].draft.count.min(37)
            && lease.attempt == 1;
        let invalid = (self.plan.scenario == Scenario::Invalid && special) || lease.invalid;
        let disputed = invalid || (self.plan.scenario == Scenario::Dispute && special);
        let order = &mut self.orders[lease.job as usize - 1];
        let checked =
            disputed || sample(self.plan.seed ^ lease.job, lease.frame) % 100 < lease.sample_pct;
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
            self.open_review(i, lease, invalid, disputed)?;
        } else {
            self.pay(i, lease)?;
        }
        if self.stats.submitted * self.plan.duplicates % 100 < self.plan.duplicates {
            self.submit(i, lease)?;
        }
        Ok(())
    }

    pub(super) fn pay(&mut self, i: usize, lease: Lease) -> Checked<()> {
        let j = lease.job as usize - 1;
        if let Some(terms) = self.orders[j].terms {
            self.charge(i, lease, Change::Commission, terms.fee)?;
        }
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
        let release = if o.terms.is_some() {
            if f.remaining < lease.rate {
                return Err("Не хватает доли кадра.");
            }
            o.novices -= u32::from(lease.novice);
            std::mem::take(&mut f.remaining) - lease.rate
        } else {
            0
        };
        f.state = Status::Paid;
        self.nodes[i].history.ok += 1;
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
        self.refund(j, release);
        Ok(())
    }

    pub(super) fn refund(&mut self, j: usize, amount: u64) {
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
                hold += f.rate + order.terms.map_or(0, |t| t.fee + t.panel);
                if let Some(t) = order.terms {
                    f.remaining = f.rate + t.fee + t.panel;
                }
            }
        }
        let release = order.reserved - hold;
        self.refund(j, release);
    }

    // Keep submitted frames and their individual reserves until the verdict.
    pub(super) fn stop_order(&mut self, j: usize) {
        self.observe_unassigned(j);
        let order = &mut self.orders[j];
        order.expires = self.time;
        order.queue.clear();
        order.leased = 0;
        for f in &mut order.frames {
            if matches!(f.state, Status::Waiting | Status::Leased) {
                f.state = Status::Refunded;
                f.remaining = 0;
                order.refunded += 1;
            }
        }
        for n in &mut self.nodes {
            if let Some(lease) = n.active.filter(|a| a.job == order.id) {
                n.history.active_seconds += u64::from(self.time - lease.start);
                order.novices -= u32::from(lease.novice);
                n.active = None;
            }
        }
        let hold = order
            .frames
            .iter_mut()
            .filter(|f| matches!(f.state, Status::Checking | Status::Disputed))
            .map(|f| {
                if let Some(t) = order.terms {
                    f.remaining = f.rate + t.fee + t.panel;
                    f.remaining
                } else {
                    f.rate
                }
            })
            .sum::<u64>();
        let release = order.reserved - hold;
        order.reserved = hold;
        order.returned += release;
        self.customers[order.draft.customer as usize - 1].available += release;
        self.log(Change::Closed, j as u32 + 1, 0, 0, 0, release);
    }

    pub(super) fn finish_order(&mut self, j: usize) {
        let o = &self.orders[j];
        if o.state != Stage::Active {
            return;
        }
        if o.cancelled && o.checking == 0 {
            self.close(j, Stage::Cancelled);
        } else if o.paid == o.draft.count {
            self.close(j, Stage::Paid);
        } else if self.time >= o.expires {
            if self.time == o.expires && !o.cancelled {
                self.stop_order(j);
            }
            if self.orders[j].checking == 0 {
                self.close(j, Stage::Closed);
            }
        } else {
            self.hold_disputes(j);
        }
    }

    fn account_time(&mut self, i: usize, lease: Lease) {
        self.nodes[i].history.active_seconds += u64::from(self.time - lease.start);
    }

    pub fn advance(&mut self, seconds: u32) -> Checked<()> {
        if self.admission.is_some() {
            return self.advance_lab(seconds);
        }
        for _ in 0..seconds {
            if !self.orders.iter().any(|o| o.state == Stage::Active) {
                break;
            }
            if !self.batch && self.events.len() > 300_000 {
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
            self.recover_operators();
            for review in self.reviews.remove(&self.time).unwrap_or_default() {
                self.resolve(review, None)?;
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
                self.finish_order(j);
            }
            self.assign();
            // Deliver old results after reassignment through the normal submission path.
            for (i, lease) in stale {
                self.submit(i, lease)?;
            }
            let b = self.balance();
            if b.initial != b.available + b.reserved + b.paid + b.charges {
                return Err("Сумма на счетах изменилась.");
            }
        }
        Ok(())
    }
}
