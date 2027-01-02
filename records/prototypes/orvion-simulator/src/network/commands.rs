use super::*;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Edit {
    Inference {
        run: inference::Quote,
        consent: Option<inference::Consent>,
        ticket: String,
    },
    InferenceTime {
        order: u32,
        epoch: u32,
        event: inference::Event,
    },
    InferenceSeries {
        epoch: u32,
        drift: bool,
    },
    Storage {
        quote: storage::Quote,
        file: Option<storage::FileKind>,
        ticket: String,
    },
    StorageTime {
        order: u32,
        event: storage::EventAction,
    },
    Cloud {
        approval: Box<cloud::Approval>,
        ticket: String,
    },
    CloudTime {
        event: cloud::Pulse,
    },
    CloudManage {
        command: cloud::Manage,
    },
    Render {
        offer: Box<Offer>,
        ticket: String,
    },
    Contest {
        id: u32,
        reason: Objection,
    },
    PrepareAdmission {
        spec: admission::Spec,
    },
    LabConnect,
    LabTest,
    LabBid {
        rate: u64,
    },
    LabOrder {
        rule: admission::Rule,
        risk: u64,
    },
    Connect {
        machine: Machine,
    },
    Buy {
        draft: Draft,
        terms: Terms,
    },
    Challenge {
        id: u32,
    },
    Rule {
        id: u32,
        ruling: Ruling,
    },
    Appeal {
        node: u32,
    },
    ResolveAppeal {
        node: u32,
        accept: bool,
    },
    Create {
        draft: Draft,
    },
    Approve {
        job: u32,
    },
    Decline {
        job: u32,
    },
    Cancel {
        job: u32,
    },
    Add {
        machine: Machine,
    },
    Update {
        node: u32,
        machine: Machine,
    },
    Toggle {
        node: u32,
        enabled: bool,
    },
    Generate {
        count: u32,
        kind: Kind,
        profile: Profile,
    },
}

fn label(s: &str) -> bool {
    !s.trim().is_empty() && s.chars().count() <= 64 && !s.chars().any(char::is_control)
}
fn validate(m: &Machine) -> Checked<()> {
    if !label(&m.name)
        || !label(&m.gpu)
        || !(1..=512).contains(&m.vram)
        || !(1..=512).contains(&m.cores)
        || !(1..=4096).contains(&m.ram)
        || !(1..=1_000_000).contains(&m.disk)
        || !(1..=1_000_000).contains(&m.mbps)
        || m.latency > 60_000
        || !(1..=3600).contains(&m.seconds)
        || !(1..=10 * UNIT).contains(&m.rate)
    {
        return Err("Проверьте параметры ноды и цену.");
    }
    Ok(())
}

impl Experiment {
    fn job_index(&self, id: u32) -> Checked<usize> {
        if id == 0 || id as usize > self.orders.len() {
            return Err("Заказ не найден.");
        }
        Ok(id as usize - 1)
    }
    fn node(&mut self, id: u32) -> Checked<&mut Node> {
        self.nodes
            .get_mut(id.wrapping_sub(1) as usize)
            .ok_or("Нода не найдена.")
    }

    pub fn edit(&mut self, change: Edit) -> Checked<()> {
        if self.admission.is_some() && !matches!(change, Edit::Decline { .. } | Edit::Cancel { .. })
        {
            return self.edit_lab(change);
        }
        let terms = match &change {
            Edit::Buy { terms, .. } => Some(*terms),
            _ => None,
        };
        match change {
            Edit::Inference {
                run,
                consent,
                ticket,
            } => self
                .inference
                .approve(run, consent, ticket, &mut self.customers[0].available)?,
            Edit::InferenceTime {
                order,
                epoch,
                event,
            } => self
                .inference
                .pulse(epoch, order, event, &mut self.customers[0].available)?,
            Edit::InferenceSeries { epoch, drift } => self.inference.check_profile(epoch, drift)?,
            Edit::Storage {
                quote,
                file,
                ticket,
            } => self.storage.approve(
                quote,
                file,
                ticket,
                self.plan.seed,
                &mut self.customers[0].available,
            )?,
            Edit::StorageTime { order, event } => {
                self.storage
                    .pulse(order, event, &mut self.customers[0].available)?
            }
            Edit::Cloud { approval, ticket } => {
                self.cloud
                    .approve(&approval, &ticket, &mut self.customers[0].available)?
            }
            Edit::CloudTime { event } => self.cloud.pulse(event)?,
            Edit::CloudManage { command } => self.cloud.manage(command)?,
            Edit::PrepareAdmission { spec } => return self.prepare_lab(spec),
            Edit::LabConnect | Edit::LabTest | Edit::LabBid { .. } | Edit::LabOrder { .. } => {
                return Err("Сначала создайте запуск допуска.");
            }
            Edit::Render { offer, ticket } => self.place_render(offer, ticket)?,
            Edit::Contest { id, reason } => {
                let case = self
                    .cases
                    .get(id.wrapping_sub(1) as usize)
                    .ok_or("Проверка не найдена.")?;
                if self.orders[case.job as usize - 1].render.is_none() {
                    return Err("Откройте проверки в Simulator.");
                }
                self.challenge(id)?;
                self.cases[id as usize - 1].reason = Some(reason);
            }
            Edit::Challenge { id } => {
                if self
                    .cases
                    .get(id.wrapping_sub(1) as usize)
                    .is_some_and(|c| self.orders[c.job as usize - 1].render.is_some())
                {
                    return Err("Для этого заказа подтвердите возражение в Desktop.");
                }
                self.challenge(id)?
            }
            Edit::Rule { id, ruling } => self.rule(id, ruling)?,
            Edit::Appeal { node } => {
                let n = self.node(node)?;
                if !n.history.restricted || n.history.appeal != Appeal::None {
                    return Err("Нет ограничения для апелляции.");
                }
                n.history.appeal = Appeal::Pending;
                self.log(Change::Appealed, 0, 0, node, 0, 0);
            }
            Edit::ResolveAppeal { node, accept } => {
                let n = self.node(node)?;
                if n.history.appeal != Appeal::Pending {
                    return Err("Нет открытой апелляции.");
                }
                n.history.restricted = !accept;
                if accept {
                    n.history.invalid = n.history.invalid.saturating_sub(1);
                }
                n.history.appeal = if accept {
                    Appeal::Accepted
                } else {
                    Appeal::Denied
                };
                self.log(
                    if accept {
                        Change::Reinstated
                    } else {
                        Change::Denied
                    },
                    0,
                    0,
                    node,
                    0,
                    0,
                );
            }
            Edit::Connect { machine } => {
                validate(&machine)?;
                if self.nodes.len() >= MAX_NODES || machine.kind != Kind::Compute {
                    return Err("Для подключения нужна свободная позиция и вычислительная нода.");
                }
                self.push_node(machine);
                let node = self.nodes.last_mut().unwrap();
                node.enabled = false;
                node.online = false;
                let id = node.id;
                self.log(Change::Added, 0, 0, id, 0, 0);
            }
            Edit::Add { machine } => {
                validate(&machine)?;
                if self.nodes.len() >= MAX_NODES {
                    return Err("В запуске уже 256 нод.");
                }
                self.push_node(machine);
                self.log(Change::Added, 0, 0, self.nodes.len() as u32, 0, 0);
            }
            Edit::Generate {
                count,
                kind,
                profile,
            } => {
                if count == 0 || count as usize > MAX_NODES - self.nodes.len() {
                    return Err("В запуске доступно до 256 нод.");
                }
                for _ in 0..count {
                    let id = self.nodes.len() as u32 + 1;
                    let mut m = machine(&self.plan, id, kind);
                    m.profile = profile;
                    if profile == Profile::Expensive {
                        m.rate = (self.plan.limit * 2).min(10 * UNIT);
                    }
                    self.push_node(m);
                    self.log(Change::Added, 0, 0, id, 0, 0);
                }
            }
            Edit::Update { node, machine } => {
                validate(&machine)?;
                let now = self.time;
                let n = self.node(node)?;
                if n.machine.kind != machine.kind {
                    return Err("Создайте отдельную ноду для другой роли.");
                }
                n.history.revision += 1;
                n.history.offered_at = now;
                n.machine = machine;
                self.log(Change::Updated, 0, 0, node, 0, 0);
            }
            Edit::Toggle { node, enabled } => {
                let n = self.node(node)?;
                n.enabled = enabled;
                if enabled {
                    n.interrupted = false;
                }
                self.log(Change::Updated, 0, 0, node, 0, 0);
            }
            Edit::Buy { draft, .. } | Edit::Create { draft } => {
                self.validate_order(&draft, terms)?;
                let id = self.push_job(draft, terms);
                self.log(Change::Created, id, 0, 0, 0, 0);
            }
            Edit::Approve { job } => {
                self.job_index(job)?;
                self.fund(job)?;
            }
            Edit::Decline { job } => {
                let j = self.job_index(job)?;
                if self.orders[j].state != Stage::Approval {
                    return Err("Заказ уже обработан.");
                }
                self.orders[j].state = Stage::Declined;
                self.log(Change::Declined, job, 0, 0, 0, 0);
            }
            Edit::Cancel { job } => {
                let j = self.job_index(job)?;
                match self.orders[j].state {
                    Stage::Approval => self.orders[j].state = Stage::Cancelled,
                    Stage::Active if self.orders[j].expires > self.time => {
                        self.orders[j].cancelled = true;
                        self.stop_order(j);
                        if self.orders[j].checking == 0 {
                            self.close(j, Stage::Cancelled);
                        }
                    }
                    _ => return Err("Этот заказ уже закрыт."),
                }
                self.log(Change::Cancelled, job, 0, 0, 0, 0);
            }
        }
        self.sync_nodes();
        self.assign();
        self.audit()
    }

    pub fn validate_order(&self, d: &Draft, terms: Option<Terms>) -> Checked<()> {
        if let Some(t) = terms {
            t.validate()?;
        }
        if !label(&d.title)
            || d.customer == 0
            || d.customer > self.plan.customers
            || !(1..=10_000).contains(&d.count)
            || !(1..=512).contains(&d.vram)
            || !matches!(d.resolution, 720 | 1080 | 2160 | 4320)
            || !(1..=10 * UNIT).contains(&d.limit)
            || d.budget < (d.limit + terms.map_or(0, Terms::overhead)) * u64::from(d.count)
            || d.budget > self.plan.funds
            || !(1..=86400).contains(&d.deadline)
            || !(1..=3600).contains(&d.lease)
            || d.review_pct > 100
        {
            return Err(
                "Проверьте параметры заказа. Бюджет должен покрывать лимит, проверки, споры и комиссию всех кадров в пределах начального баланса.",
            );
        }
        if self.orders.len() >= MAX_ORDERS
            || self.orders.iter().map(|o| o.draft.count).sum::<u32>() + d.count > MAX_FRAMES
        {
            return Err("Предел запуска — 100 заказов и 50 000 кадров.");
        }
        Ok(())
    }

    /// Reconcile individual frame records against order totals and the owners'
    /// wallets. No positive result based on conservation alone.
    pub fn audit(&self) -> Checked<()> {
        if let Some(ref live) = self.admission {
            live.audit(self)?;
        }
        let b = self.balance();
        let mut credited = vec![(0u32, 0u64); self.nodes.len()];
        let mut spent = vec![0; self.customers.len()];
        self.cloud.audit()?;
        self.storage.audit()?;
        self.inference.audit()?;
        let inference = self.inference.totals();
        let storage = self.storage.totals();
        spent[0] = self.cloud.funded - self.cloud.refunded + storage.funded - storage.returned
            + inference.funded
            - inference.returned;
        let mut paid = 0;
        for o in &self.orders {
            if o.frames.is_empty() {
                if o.reserved + o.spent + o.costs.total() + o.returned != 0 {
                    return Err("Резерв без подтверждения.");
                }
                continue;
            }
            let mut due = 0;
            let mut leases = 0;
            let mut count = 0;
            let mut checking = 0;
            let mut held = 0;
            let mut refunded = 0;
            for f in &o.frames {
                match f.state {
                    Status::Paid => {
                        let income = &mut credited[f.node as usize - 1];
                        income.0 += 1;
                        income.1 += f.rate;
                        count += 1;
                        due += f.rate;
                    }
                    Status::Leased => leases += 1,
                    Status::Checking | Status::Disputed => {
                        checking += 1;
                        held += f.rate + o.terms.map_or(0, |t| t.panel + t.fee);
                    }
                    Status::Refunded => refunded += 1,
                    Status::Waiting => {}
                }
            }
            if count != o.paid
                || due != o.spent
                || leases != o.leased
                || checking != o.checking
                || (self.time >= o.expires && o.reserved != held)
                || o.terms.is_some()
                    && o.reserved != o.frames.iter().map(|f| f.remaining).sum::<u64>()
                || refunded != o.refunded
                || o.queue.len() as u32 + o.leased + o.checking + o.paid + o.refunded
                    != o.draft.count
                || o.returned + o.spent + o.reserved + o.costs.total() != o.draft.budget
                || (o.state != Stage::Active
                    && (o.reserved != 0 || count + refunded != o.draft.count))
            {
                return Err("Сверка кадров и резерва не прошла.");
            }
            paid += o.paid;
            spent[o.draft.customer as usize - 1] += o.reserved + o.spent + o.costs.total();
        }
        if !self
            .nodes
            .iter()
            .zip(credited)
            .all(|(n, expected)| (n.paid, n.earned) == expected)
            || !self
                .customers
                .iter()
                .zip(spent)
                .all(|(c, out)| c.available + out == self.plan.funds)
            || b.available + b.reserved + b.paid + b.charges != b.initial
            || paid != self.stats.paid
        {
            return Err("Сверка счетов и выплат не прошла.");
        }
        Ok(())
    }
}
