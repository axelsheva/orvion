//! Finite batches use the same leases, disputes and ledger as a live run.
//! A comparison never changes a live order, customer or node.
use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Preset {
    Free,
    Competition,
    Scarcity,
    Surplus,
    Newcomers,
    Unreliable,
    Outage,
    Invalid,
    Power,
    Concentration,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Study {
    pub preset: Preset,
    pub plan: Plan,
    pub vram: u32,
    pub days: u32,
    pub hourly: u32,
    pub watts: u32,
    pub cents: u32,
    /// Percent of the original tariff in the second half.
    pub shock: u32,
    /// 0 disables the illustrative conversion.
    pub orv_cents: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Comparison {
    pub study: Study,
    pub horizon: u32,
    pub providers: u32,
    pub customers: u32,
    pub orders: u32,
    pub novices: u32,
    pub invalid: u32,
    pub unstable: u32,
    pub high: u32,
    pub rows: Vec<Outcome>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Outcome {
    pub strategy: Strategy,
    pub frames: u32,
    pub paid: u32,
    pub unfilled: u32,
    pub complete: u32,
    pub failed: u32,
    pub at_horizon: u32,
    pub held_at_horizon: u64,
    pub settled: u32,
    pub budget: u64,
    pub turnover: u64,
    pub costs: Costs,
    pub refund: u64,
    pub reserved: u64,
    pub assigned: u32,
    pub wait_ms: u64,
    pub p95: u32,
    pub failed_leases: u32,
    pub retries: u32,
    pub checked: u32,
    pub disputes: u32,
    pub invalid: u32,
    pub submitted: u32,
    pub duplicates: u32,
    pub active: u32,
    pub entrants: u32,
    pub top: u64,
    pub top_ten: u64,
    pub restricted: u32,
    /// GPU seconds, watt seconds, millionths of the illustrative dollar.
    pub seconds: u64,
    pub energy: u64,
    pub power_cost: u64,
    pub margin: Option<i64>,
    pub loss_making: Option<u32>,
    pub events: u64,
    pub series: Vec<Sample>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub time: u32,
    pub paid: u32,
    pub orders: u32,
    pub waiting: u32,
    pub turnover: u64,
}

#[derive(Debug, Default, Clone)]
pub(super) struct Meter {
    pub events: u64,
    pub waits: Vec<u32>,
    pub retries: u32,
}

pub fn studies() -> Vec<Study> {
    use Preset::*;
    [
        Free,
        Competition,
        Scarcity,
        Surplus,
        Newcomers,
        Unreliable,
        Outage,
        Invalid,
        Power,
        Concentration,
    ]
    .into_iter()
    .map(Study::preset)
    .collect()
}
impl Study {
    pub fn preset(preset: Preset) -> Self {
        use Preset::*;
        let mut p = Plan {
            nodes: 32,
            support: 0,
            customers: 12,
            orders: 48,
            frames: 100,
            deadline: 300,
            review_pct: 10,
            market: Some(Box::new(Market {
                high: Some(50),
                invalid: 0,
                ..Market::demo()
            })),
            ..Plan::preset(Scenario::Normal)
        };
        let mut vram = 8;
        let mut hourly = 2;
        let mut shock = 100;
        let m = p.market.as_mut().expect("configured market");
        match preset {
            Free => {}
            Competition => {
                p.nodes = 72;
                p.min_rate = 80_000;
                p.max_rate = 150_000;
                p.limit = 130_000;
            }
            Scarcity => {
                p.nodes = 12;
                m.high = Some(25);
                vram = 16;
                p.deadline = 90;
                hourly = 120;
            }
            Surplus => {
                p.nodes = 200;
                p.frames = 25;
            }
            Newcomers => {
                m.novices = 85;
                p.nodes = 24;
                p.frames = 50;
            }
            Unreliable => {
                m.unstable = 35;
                p.min_rate = 95_000;
                p.max_rate = 125_000;
                m.terms.delay = 150_000;
                p.lease = 6;
            }
            Outage => {
                p.fail_pct = 70;
                p.fail_at = 9;
                p.restore_at = 2400;
                p.deadline = 60;
                hourly = 60;
            }
            Invalid => {
                m.invalid = 20;
                p.duplicates = 5;
            }
            Power => {
                shock = 300;
            }
            Concentration => {
                p.nodes = 100;
                p.frames = 10;
                m.high = Some(8);
                vram = 16;
            }
        }
        Self {
            preset,
            plan: p,
            vram,
            days: 1,
            hourly,
            watts: 320,
            cents: 15,
            shock,
            orv_cents: 25,
        }
    }
    pub fn control() -> Self {
        let mut s = Self::preset(Preset::Free);
        s.plan.nodes = 1000;
        s.plan.customers = 100;
        s.plan.orders = 500;
        s.plan.frames = 200;
        s.plan.duplicates = 5;
        s.plan.market.as_mut().unwrap().invalid = 3;
        s.hourly = 21;
        s
    }
    pub(super) fn validate(&self) -> Checked<()> {
        let p = &self.plan;
        if !(1..=1000).contains(&p.nodes)
            || p.support != 0
            || !(1..=100).contains(&p.customers)
            || !(1..=500).contains(&p.orders)
            || p.frames > 10000
            || p.orders * p.frames > 100000
            || p.market.is_none()
            || p.scenario != Scenario::Normal
        {
            return Err(
                "Опыт допускает до 1 000 GPU, 100 заказчиков, 500 заказов и 100 000 кадров.",
            );
        }
        let mut sizes = p.clone();
        sizes.nodes = 1;
        sizes.customers = 1;
        sizes.orders = 0;
        sizes.validate()?;
        if p.per_frame() * u64::from(p.frames) * u64::from(p.orders.div_ceil(p.customers)) > p.funds
        {
            return Err("У заказчика не хватает средств на все резервы.");
        }
        if !matches!(self.days, 1 | 7 | 30)
            || !(1..=3600).contains(&self.hourly)
            || self.hourly * self.days * 24 < p.orders
        {
            return Err(
                "Заказы должны поступить до конца периода. Увеличьте число заказов в час или период.",
            );
        }
        if !(1..=512).contains(&self.vram)
            || !(1..=5000).contains(&self.watts)
            || self.cents > 1000
            || self.shock > 1000
            || self.orv_cents > 100000
        {
            return Err("Проверьте память, мощность, тариф и условный курс.");
        }
        Ok(())
    }

    pub(super) fn fleet(&self) -> Checked<Experiment> {
        self.validate()?;
        let p = &self.plan;
        let mut base = Experiment::start(p.clone(), true, None)?;
        if self.preset == Preset::Unreliable {
            // Unstable operators deliberately undercut the other offers.
            for n in &mut base.nodes {
                if n.machine.profile == Profile::Unstable {
                    n.machine.rate = p.min_rate;
                }
            }
        }
        Ok(base)
    }
    pub fn compare(&self) -> Checked<Comparison> {
        let base = self.fleet()?;
        let p = &self.plan;
        let horizon = self.days * 86400;
        let mut result = Comparison {
            study: self.clone(),
            horizon,
            providers: p.nodes,
            customers: p.customers,
            orders: p.orders,
            novices: 0,
            unstable: 0,
            invalid: 0,
            high: 0,
            rows: vec![],
        };
        let mut entrants = Vec::new();
        for n in &base.nodes {
            entrants.push(n.history.novice());
            result.novices += u32::from(n.history.novice());
            result.unstable += u32::from(n.machine.profile == Profile::Unstable);
            result.invalid += u32::from(n.machine.profile == Profile::Invalid);
            result.high += u32::from(n.machine.vram >= 16);
        }
        for strategy in [Strategy::Queue, Strategy::Price, Strategy::Value] {
            let mut sim = base.clone();
            sim.plan.market.as_mut().unwrap().terms.strategy = strategy;
            result
                .rows
                .push(self.run(&mut sim, strategy, horizon, &entrants)?);
        }
        Ok(result)
    }

    pub(super) fn run(
        &self,
        sim: &mut Experiment,
        strategy: Strategy,
        horizon: u32,
        entrants: &[bool],
    ) -> Checked<Outcome> {
        let p = &self.plan;
        let mut series = vec![];
        let mut first = vec![0; sim.nodes.len()];
        let mut scheduled = 0;
        // Record twelve evenly spaced points. All policies see identical arrivals.
        for slot in 1..=12 {
            let t = horizon / 12 * slot;
            while scheduled < p.orders && scheduled * 3600 / self.hourly < t {
                sim.until(scheduled * 3600 / self.hourly)?;
                sim.schedule(scheduled, self.vram)?;
                sim.assign();
                scheduled += 1;
            }
            sim.until(t)?;
            if slot == 6 {
                for (v, n) in first.iter_mut().zip(&sim.nodes) {
                    *v = n.history.active_seconds + n.active.map_or(0, |l| u64::from(t - l.start));
                }
            }
            series.push(Sample {
                time: t,
                paid: sim.stats.paid,
                orders: scheduled,
                waiting: sim.orders.iter().map(|o| o.queue.len() as u32).sum(),
                turnover: sim.balance().paid,
            });
        }
        let at_horizon = sim.stats.paid;
        let held_at_horizon = sim.balance().reserved;
        sim.until(horizon + p.deadline + 12)?;
        sim.audit()?;
        let b = sim.balance();
        if !sim.complete() || b.reserved != 0 || scheduled != p.orders {
            return Err("Остались незакрытые заказы или резерв.");
        }
        let mut seconds = 0;
        let mut power_cost = 0;
        let mut losses = 0;
        let mut active = 0;
        let mut newcomers = 0;
        let mut paid_out = vec![];
        for (i, n) in sim.nodes.iter().enumerate() {
            let secs = n.history.active_seconds;
            seconds += secs;
            // 1 kWh = 3 600 000 W s. Round once per machine to a micro-dollar.
            let weighted = first[i] * 100 + (secs - first[i]) * u64::from(self.shock);
            let cost = (weighted * u64::from(self.watts) * u64::from(self.cents) + 18000) / 36000;
            power_cost += cost;
            losses += u32::from(secs > 0 && n.earned * u64::from(self.orv_cents) < cost * 100);
            if n.paid > 0 {
                active += 1;
                newcomers += u32::from(entrants[i]);
            }
            paid_out.push(n.earned);
        }
        paid_out.sort_unstable_by(|a, b| b.cmp(a));
        let mut costs = Costs::default();
        let mut complete = 0;
        let mut budget = 0;
        for o in &sim.orders {
            costs.checks += o.costs.checks;
            costs.panels += o.costs.panels;
            costs.fees += o.costs.fees;
            complete += u32::from(o.state == Stage::Paid);
            budget += o.draft.budget;
        }
        let frames = p.orders * p.frames;
        let s = &sim.stats;
        let estimated = self.orv_cents > 0;
        let meter = &mut sim.meter;
        let waits = &mut meter.waits;
        waits.sort_unstable();
        let assigned = waits.len() as u32;
        Ok(Outcome {
            strategy,
            frames,
            paid: s.paid,
            unfilled: frames - s.paid,
            complete,
            failed: p.orders - complete,
            at_horizon,
            held_at_horizon,
            settled: sim.last_close,
            turnover: b.paid,
            costs,
            refund: b.returned,
            reserved: b.reserved,
            budget,
            assigned,
            wait_ms: waits.iter().map(|&x| u64::from(x) * 1000).sum::<u64>()
                / u64::from(assigned.max(1)),
            p95: waits
                .get((waits.len() * 95).div_ceil(100).saturating_sub(1))
                .copied()
                .unwrap_or_default(),
            failed_leases: s.expired,
            retries: meter.retries,
            checked: s.checked,
            disputes: s.disputes,
            invalid: s.invalid,
            submitted: s.submitted,
            duplicates: s.duplicates,
            active,
            entrants: newcomers,
            top: paid_out[0],
            top_ten: paid_out.iter().take(10).sum(),
            restricted: sim.nodes.iter().filter(|n| n.history.restricted).count() as u32,
            seconds,
            energy: seconds * u64::from(self.watts),
            power_cost,
            margin: estimated
                .then_some((b.paid * u64::from(self.orv_cents) / 100) as i64 - power_cost as i64),
            loss_making: estimated.then_some(losses),
            events: meter.events,
            series,
        })
    }
}

impl Experiment {
    // Between events there is no bid change, payment or result to process.
    // Only unstable profiles change state on the batch clock, every 12 seconds.
    fn until(&mut self, target: u32) -> Checked<()> {
        let unstable = self.plan.market.as_ref().is_some_and(|m| m.unstable > 0);
        while self.time < target {
            let now = self.time;
            let mut next = target;
            for edge in [self.plan.fail_at, self.plan.restore_at] {
                if edge > now {
                    next = next.min(edge);
                }
            }
            if let Some(at) = self.next_return() {
                next = next.min(at);
            }
            if self.complete() {
                self.time = next;
                self.availability();
                self.recover_operators();
                continue;
            }
            if unstable {
                next = next.min(12 * (now / 12 + 1));
            }
            for o in &self.orders {
                if o.state == Stage::Active && o.expires > now {
                    next = next.min(o.expires);
                }
            }
            for l in self.nodes.iter().filter_map(|n| n.active) {
                if l.due > now {
                    next = next.min(l.due);
                }
                next = next.min(l.expires + 1);
            }
            if let Some((&due, _)) = self.reviews.first_key_value() {
                next = next.min(due);
            }
            self.time = next - 1;
            self.advance(1)?;
        }
        Ok(())
    }
}
