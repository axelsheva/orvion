//! Paired experiments: build the fleet once per seed, then clone it for
//! each policy. The live journal and the 0.3 comparison remain independent.
use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PolicyPlan {
    pub study: Study,
    pub trust: TrustRules,
    pub seeds: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PolicyRow {
    pub seed: u32,
    #[serde(flatten)]
    pub outcome: Outcome,
    pub access: Reach,
}

#[derive(Default, Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reach {
    pub novices: u32,
    pub eligible: u32,
    pub assigned: u32,
    pub tenth: u32,
    pub first_lease_total: u64,
    pub first_paid_total: u64,
    pub tenth_total: u64,
    pub newcomer_income: u64,
    pub operators: u32,
    pub earning_operators: u32,
    pub leader: u64,
    pub top_ten_operators: u64,
    pub restrictions: u32,
    pub recovered: u32,
    pub paid_after_recovery: u32,
    pub peak_offline: u32,
}

impl Reach {
    fn measure(sim: &Experiment) -> Self {
        let mut data = Self {
            peak_offline: sim.stats.peak_offline,
            ..Self::default()
        };
        let mut owners = BTreeMap::<u32, u64>::new();
        for n in &sim.nodes {
            let a = &n.access;
            *owners.entry(a.operator).or_default() += n.earned;
            data.restrictions += u32::from(a.restricted_at.is_some());
            data.recovered += u32::from(a.recovered_at.is_some());
            data.paid_after_recovery += a.paid_after_recovery;
            if a.initial_ok >= 10 {
                continue;
            }
            data.novices += 1;
            data.eligible += u32::from(a.eligible > 0);
            data.newcomer_income += n.earned;
            if let Some(e) = a.first_lease {
                data.assigned += 1;
                data.first_lease_total += u64::from(e.time - a.joined);
            }
            if let Some(e) = a.first_paid {
                data.first_paid_total += u64::from(e.time - a.joined);
            }
            if let Some(e) = a.tenth_paid {
                data.tenth += 1;
                data.tenth_total += u64::from(e.time - a.joined);
            }
        }
        let mut totals: Vec<_> = owners.into_values().collect();
        totals.sort_unstable_by(|a, b| b.cmp(a));
        data.operators = totals.len() as u32;
        data.earning_operators = totals.iter().filter(|&&v| v > 0).count() as u32;
        data.leader = totals[0];
        data.top_ten_operators = totals.iter().take(10).sum();
        data
    }
}

impl PolicyPlan {
    pub fn baseline() -> Self {
        let mut study = Study::preset(Preset::Free);
        study.plan.nodes = 160;
        study.plan.orders = 12;
        study.plan.frames = 32;
        study.plan.min_rate = 100_000;
        study.plan.max_rate = 180_000;
        study.hourly = 60;
        Self {
            study,
            trust: TrustRules::default(),
            seeds: 3,
        }
    }
    pub fn scenarios() -> Vec<Self> {
        [
            Preset::Unreliable,
            Preset::Outage,
            Preset::Concentration,
            Preset::Invalid,
        ]
        .map(|preset| {
            let mut plan = Self {
                study: Study::preset(preset),
                trust: TrustRules::default(),
                seeds: 3,
            };
            match preset {
                Preset::Concentration => plan.trust.per_operator = 5,
                Preset::Invalid => plan.trust.recovery = 300,
                _ => {}
            }
            plan
        })
        .into()
    }
    pub fn compare(&self) -> Checked<Vec<PolicyRow>> {
        self.trust.validate()?;
        self.study.validate()?;
        let p = &self.study.plan;
        if !(1..=20).contains(&self.seeds)
            || p.seed.checked_add(self.seeds - 1).is_none()
            || u64::from(p.nodes) * u64::from(p.orders * p.frames) * u64::from(self.seeds)
                > 100_000_000
        {
            return Err(
                "Укажите от 1 до 20 seed. Сумма произведений числа нод на кадры не должна превышать 100 млн.",
            );
        }
        let mut rows = vec![];
        for k in 0..self.seeds {
            let mut study = self.study.clone();
            study.plan.seed += k;
            let mut fleet = study.fleet()?;
            fleet.track = true;
            fleet.trust = self.trust;
            for n in &mut fleet.nodes {
                if n.history.novice() {
                    n.history.ok = self.trust.initial_ok;
                    n.history.failures = self.trust.initial_failures;
                }
            }
            fleet.init_access();
            let entrants: Vec<_> = fleet.nodes.iter().map(|n| n.history.novice()).collect();
            for strategy in [
                Strategy::Queue,
                Strategy::Price,
                Strategy::Value,
                Strategy::Adaptive,
                Strategy::Entry,
            ] {
                let mut sim = fleet.clone();
                sim.plan.market.as_mut().unwrap().terms.strategy = strategy;
                let outcome = study.run(&mut sim, strategy, study.days * 86400, &entrants)?;
                let access = Reach::measure(&sim);
                if !(access.novices >= access.eligible
                    && access.eligible >= access.assigned
                    && access.assigned >= outcome.entrants
                    && outcome.entrants >= access.tenth)
                {
                    return Err("Не сошлись этапы первой работы.");
                }
                rows.push(PolicyRow {
                    seed: study.plan.seed,
                    outcome,
                    access,
                });
            }
        }
        Ok(rows)
    }
}

impl Experiment {
    pub(super) fn next_return(&self) -> Option<u32> {
        let delay = self.trust.recovery;
        if delay == 0 {
            return None;
        }
        self.nodes
            .iter()
            .filter(|n| n.history.restricted)
            .filter_map(|n| n.access.restricted_at)
            .map(|at| at + delay)
            .filter(|&at| at > self.time)
            .min()
    }
    pub(super) fn recover_operators(&mut self) {
        let delay = self.trust.recovery;
        if delay == 0 {
            return;
        }
        // Explicit lab hypothesis: after the chosen wait the mock operator
        // repairs the machine and an independent review accepts the appeal.
        for i in 0..self.nodes.len() {
            let n = &mut self.nodes[i];
            if n.history.restricted
                && n.access
                    .restricted_at
                    .is_some_and(|at| at + delay <= self.time)
            {
                n.machine.profile = Profile::Reliable;
                n.history.appeal = Appeal::Accepted;
                n.history.restricted = false;
                n.history.invalid = n.history.invalid.saturating_sub(1);
                self.log(Change::Reinstated, 0, 0, i as u32 + 1, 0, 0);
            }
        }
    }
}
