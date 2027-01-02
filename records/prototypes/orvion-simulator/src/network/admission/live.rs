//! Apply one trial to the shared ledger. A branch copies the original
//! connection and bid, and stops before any funds can move.
use super::*;
use crate::network::{
    Change, Draft, Edit, Experiment, Input, Lease, Plan, Record, Scenario, Stage, Status, first_gpu,
};
use std::collections::VecDeque;

const LEASE: u32 = 5;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Live {
    pub spec: Spec,
    pub gpu: u32,
    pub reading: Option<Reading>,
    pub offered: bool,
    pub round: u32,
    pub tests: u32,
    pub risk_used: u64,
    pub denied: u32,
    #[serde(skip)]
    windows: VecDeque<Window>,
}

fn plan(spec: Spec) -> Plan {
    Plan {
        nodes: spec.workers + spec.honest - 1
            + u32::from(spec.topology == Topology::Shared && spec.empty > 0),
        support: 0,
        customers: 1,
        orders: 0,
        frames: FRAMES,
        min_rate: NEW_RATE,
        max_rate: VETERAN_RATE,
        lease: LEASE,
        limit: CEILING,
        deadline: (FRAMES + 1) * LEASE,
        seed: spec.seed,
        funds: 1000 * UNIT,
        ..Plan::preset(Scenario::Normal)
    }
}

impl Record {
    pub(in crate::network) fn admission(id: u64, spec: Spec, example: bool) -> Checked<Self> {
        spec.validate()?;
        let mut edits = vec![Input {
            time: 0,
            edit: Edit::PrepareAdmission { spec },
        }];
        if example {
            edits.extend(
                [
                    Edit::LabConnect,
                    Edit::LabTest,
                    Edit::LabBid { rate: spec.bid },
                    Edit::LabOrder {
                        rule: spec.rule,
                        risk: spec.risk,
                    },
                    Edit::Approve { job: 1 },
                ]
                .map(|edit| Input { time: 0, edit }),
            );
        }
        Ok(Self {
            id,
            parent: None,
            plan: plan(spec),
            edits,
            time: 0,
        })
    }
    pub(in crate::network) fn admission_branch(
        &self,
        id: u64,
        rule: Rule,
        risk: u64,
    ) -> Checked<Self> {
        let split = self
            .edits
            .iter()
            .position(|input| matches!(input.edit, Edit::LabOrder { .. }))
            .ok_or("Сначала создайте заказ допуска.")?;
        let mut edits = self.edits[..split].to_vec();
        edits.push(Input {
            time: 0,
            edit: Edit::LabOrder { rule, risk },
        });
        Ok(Self {
            id,
            parent: Some(self.id),
            plan: self.plan.clone(),
            edits,
            time: 0,
        })
    }
}

impl Live {
    fn worker(&self, p: Pick) -> u32 {
        if p.veteran {
            p.id
        } else if p.id == 1 {
            self.gpu
        } else if p.id <= self.spec.honest {
            self.spec.workers + p.id - 1
        } else if self.spec.topology == Topology::Shared && p.success {
            self.gpu - 1
        } else {
            0
        } // Unfulfilled offer, no extra physical machine.
    }

    pub(in crate::network) fn audit(&self, net: &Experiment) -> Checked<()> {
        if net.nodes.iter().any(|n| {
            n.history.checked != n.paid
                || n.history.failures != n.lost
                || n.history.ok != n.access.initial_ok + n.paid
        }) {
            return Err("История ноды расходится с кадрами допуска.");
        }
        if let Some(o) = net.orders.first() {
            if o.costs.readiness != u64::from(self.tests) * self.spec.check_cost
                || o.costs.retries != u64::from(net.stats.expired) * self.spec.lost_cost
                || o.costs.checks != u64::from(o.paid) * VERIFY
                || o.costs.fees != u64::from(o.paid) * FEE
                || self.risk_used != o.costs.readiness + o.costs.retries
                || self.risk_used > self.spec.exposure()
                || o.draft.budget != self.spec.budget()
            {
                return Err("Сверка лимита допуска и платежей не прошла.");
            }
            if o.state == Stage::Paid && !self.windows.is_empty() {
                return Err("Есть незакрытые этапы выдачи.");
            }
        }
        Ok(())
    }
}

impl Experiment {
    pub(in crate::network) fn prepare_lab(&mut self, spec: Spec) -> Checked<()> {
        spec.validate()?;
        if self.plan != plan(spec)
            || self.time != 0
            || !self.orders.is_empty()
            || self.events.len() != 1
            || self.nodes.len() != self.plan.nodes as usize
            || self.admission.is_some()
        {
            return Err("Нужен новый запуск допуска.");
        }
        for n in &mut self.nodes {
            let veteran = n.id <= spec.workers;
            n.machine.name = if veteran {
                format!("Atlas {:02}", n.id)
            } else if n.id >= spec.workers + spec.honest {
                "Общий GPU".into()
            } else {
                format!("Nova {:02}", n.id - spec.workers + 1)
            };
            n.machine.rate = if veteran { VETERAN_RATE } else { NEW_RATE };
            n.machine.seconds = LEASE;
            n.history.ok = if veteran { 100 } else { 0 };
            n.access.initial_ok = n.history.ok;
            n.access.operator = n.id;
        }
        self.admission = Some(Box::new(Live {
            spec,
            gpu: 0,
            reading: None,
            offered: false,
            round: 0,
            tests: 0,
            risk_used: 0,
            denied: 0,
            windows: VecDeque::new(),
        }));
        self.audit()
    }

    pub(in crate::network) fn edit_lab(&mut self, edit: Edit) -> Checked<()> {
        let live = self.admission.as_ref().unwrap();
        let new = self.orders.is_empty();
        let id = live.gpu;
        match edit {
            Edit::LabConnect if new && id == 0 => {
                let mut machine = first_gpu();
                machine.rate = live.spec.bid;
                machine.seconds = LEASE;
                self.push_node(machine);
                let n = self.nodes.last_mut().unwrap();
                let id = n.id;
                n.enabled = false;
                n.online = false;
                self.admission.as_mut().unwrap().gpu = id;
                self.log(Change::Added, 0, 0, id, 0, 0);
            }
            Edit::LabTest if new && id != 0 => {
                let report = live.spec.test_gpu()?;
                self.admission.as_mut().unwrap().reading = Some(report);
                self.log(Change::Updated, 0, 0, id, 0, 0);
            }
            Edit::LabBid { rate } if new && live.reading.is_some() => {
                let spec = Spec {
                    bid: rate,
                    ..live.spec
                };
                spec.validate()?;
                let n = &mut self.nodes[id as usize - 1];
                n.enabled = true;
                n.online = spec.device != Device::Offline;
                n.interrupted = !n.online;
                n.machine.rate = rate;
                n.history.revision += 1;
                let live = self.admission.as_mut().unwrap();
                live.spec = spec;
                live.offered = true;
                self.log(Change::Updated, 0, 0, id, 0, 0);
            }
            Edit::LabOrder { rule, risk } if new && live.offered => {
                let spec = Spec {
                    rule,
                    risk,
                    ..live.spec
                };
                spec.validate()?;
                let draft = Draft {
                    title: "Лунный мост · Blender".into(),
                    customer: 1,
                    count: FRAMES,
                    resolution: 1080,
                    vram: 8,
                    limit: CEILING,
                    budget: spec.budget(),
                    deadline: self.plan.deadline,
                    lease: LEASE,
                    review_pct: 100,
                };
                self.validate_order(&draft, None)?;
                self.admission.as_mut().unwrap().spec = spec;
                self.push_job(draft, None);
                self.log(Change::Created, 1, 0, 0, 0, 0);
            }
            Edit::Approve { job: 1 } if !new && self.orders[0].state == Stage::Approval => {
                let trial = live.spec.trace(1)?;
                self.fund(1)?;
                self.admission.as_mut().unwrap().windows = trial.rounds.into();
                self.issue_window()?;
            }
            _ => {
                return Err(
                    "Проверьте текущий шаг допуска. Для других условий создайте новый запуск или ветку.",
                );
            }
        }
        self.audit()
    }

    fn lab_charge(
        &mut self,
        kind: Change,
        frame: u32,
        node: u32,
        attempt: u32,
        amount: u64,
    ) -> Checked<()> {
        let o = &mut self.orders[0];
        if o.reserved < amount {
            return Err("Недостаточно резерва допуска.");
        }
        match kind {
            Change::ReadinessFee => o.costs.readiness += amount,
            Change::RetryFee => o.costs.retries += amount,
            Change::CheckFee => o.costs.checks += amount,
            Change::Commission => o.costs.fees += amount,
            _ => return Err("Неизвестная статья затрат допуска."),
        }
        o.reserved -= amount;
        self.admission.as_mut().unwrap().risk_used = o.costs.retries + o.costs.readiness;
        if amount > 0 {
            self.log(kind, 1, frame, node, attempt, amount);
        }
        Ok(())
    }
    fn issue_window(&mut self) -> Checked<()> {
        let live = self.admission.as_mut().unwrap();
        let window = live.windows.front().ok_or("Нет очередного этапа.")?.clone();
        live.round = window.index;
        live.tests += window.tests;
        live.denied += window.refused;
        let checks = live.spec.check_cost * u64::from(window.tests);
        let exposure =
            window.picks.iter().filter(|p| !p.veteran).count() as u64 * live.spec.lost_cost;
        if live.risk_used + exposure + checks > live.spec.exposure() {
            return Err("Недостаточно лимита для попытки.");
        }
        self.lab_charge(Change::ReadinessFee, 0, 0, 0, checks)?;
        for p in window.picks {
            let id = self.admission.as_ref().unwrap().worker(p);
            let o = &mut self.orders[0];
            let index = o
                .queue
                .iter()
                .position(|&f| f == p.frame)
                .ok_or("Кадр уже назначен.")?;
            o.queue.remove(index);
            let f = &mut o.frames[p.frame as usize - 1];
            if f.state != Status::Waiting
                || f.attempt != u32::from(p.retry)
                || p.retry && !p.veteran
            {
                return Err("Неверный повтор кадра.");
            }
            f.state = Status::Leased;
            f.node = id;
            f.rate = p.rate;
            f.attempt += 1;
            let attempt = f.attempt;
            o.leased += 1;
            if id != 0 {
                let n = &mut self.nodes[id as usize - 1];
                if n.active.is_some() || !n.enabled || n.machine.rate != p.rate {
                    return Err("Исполнитель недоступен.");
                }
                n.active = Some(Lease {
                    job: 1,
                    frame: p.frame,
                    attempt,
                    rate: p.rate,
                    due: self.time + LEASE,
                    expires: self.time + LEASE,
                    sample_pct: 100,
                    novice: false,
                    start: self.time,
                    invalid: false,
                });
            }
            self.log(Change::Lease, 1, p.frame, id, attempt, p.rate);
        }
        Ok(())
    }

    fn finish_window(&mut self) -> Checked<()> {
        let live = self.admission.as_mut().unwrap();
        let window = live.windows.pop_front().ok_or("Этап уже завершён.")?;
        let loss = live.spec.lost_cost;
        for p in window.picks {
            let o = &mut self.orders[0];
            let f = &mut o.frames[p.frame as usize - 1];
            let id = f.node;
            let attempt = f.attempt;
            o.leased -= 1;
            let lease = if id != 0 {
                let n = &mut self.nodes[id as usize - 1];
                n.history.active_seconds += u64::from(LEASE);
                n.active.take()
            } else {
                None
            };
            if p.success {
                let lease = lease.ok_or("Нет аренды для платежа.")?;
                f.state = Status::Checking;
                o.checking += 1;
                self.stats.submitted += 1;
                self.stats.checked += 1;
                self.nodes[id as usize - 1].history.checked += 1;
                self.log(Change::Review, 1, p.frame, id, attempt, 0);
                self.lab_charge(Change::CheckFee, p.frame, id, attempt, VERIFY)?;
                self.lab_charge(Change::Commission, p.frame, id, attempt, FEE)?;
                self.pay(id as usize - 1, lease)?;
            } else {
                f.state = Status::Waiting;
                f.novice_failed = true;
                o.novice_losses += 1;
                o.queue.push_back(p.frame);
                self.stats.expired += 1;
                if id != 0 {
                    let node = &mut self.nodes[id as usize - 1];
                    node.lost += 1;
                    node.history.failures += 1;
                }
                self.log(Change::Expired, 1, p.frame, id, attempt, 0);
                self.lab_charge(Change::RetryFee, p.frame, id, attempt, loss)?;
            }
        }
        if self.orders[0].paid != window.settled
            || self.admission.as_ref().unwrap().risk_used != window.expense
        {
            return Err("Итог аренды расходится с моделью.");
        }
        if window.settled == FRAMES {
            self.close(0, Stage::Paid);
        } else {
            self.issue_window()?;
        }
        self.audit()
    }

    pub(in crate::network) fn advance_lab(&mut self, seconds: u32) -> Checked<()> {
        for _ in 0..seconds {
            if !self
                .orders
                .first()
                .is_some_and(|o| o.state == Stage::Active)
            {
                break;
            }
            self.time += 1;
            if self.time.is_multiple_of(LEASE) {
                self.finish_window()?;
            }
        }
        Ok(())
    }
}
