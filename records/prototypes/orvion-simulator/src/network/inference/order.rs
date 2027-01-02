use super::*;

// Demonstration heights. Render and Cloud never advance these clocks.
pub const LEASE: u32 = 8;
pub const REVIEW: u32 = 4;
pub const OBJECTION: u32 = 6;
pub const DISPUTE: u32 = 12;
pub const LAST_ASSIGN: u32 = 96;
pub const ARBITERS: [&str; 3] = ["Riga 02", "Oslo 09", "Delta 06"];
pub const VERIFIER: &str = "Polar 07";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    Funded,
    Leased,
    Delivered,
    Submitted,
    Incompatible,
    Disputed,
    Retry,
    Accepted,
    Payable,
    Paid,
    Rejected,
    Refunded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Decision {
    Wrong,
    Timeout,
}

#[derive(Debug, Default, Clone, Copy, Serialize, PartialEq, Eq)]
pub struct Totals {
    pub funded: u64,
    pub held: u64,
    pub returned: u64,
    pub work: u64,
    pub checks: u64,
    pub disputes: u64,
    pub fees: u64,
}
impl Totals {
    pub fn charges(self) -> u64 {
        self.checks + self.disputes + self.fees
    }
    pub fn spent(self) -> u64 {
        self.work + self.charges()
    }
    pub(super) fn add(&mut self, other: Self) {
        self.funded += other.funded;
        self.held += other.held;
        self.returned += other.returned;
        self.work += other.work;
        self.checks += other.checks;
        self.disputes += other.disputes;
        self.fees += other.fees;
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Attempt {
    pub id: u32,
    pub phase: Phase,
    pub executor: &'static str,
    pub fault: Fault,
    pub assigned: u32,
    pub delivered: Option<u32>,
    pub available: Option<u32>,
    pub refused: Option<u32>,
    pub verified: Option<u32>,
    pub comparison: Option<Comparison>,
    pub invalid: bool,
    pub decision: Option<Decision>,
    pub resolved: Option<u32>,
    pub paid: Option<u32>,
    pub costs: Totals,
}
impl Attempt {
    fn assigned(id: u32, at: u32, fault: Fault) -> Self {
        Self {
            id,
            phase: Phase::Leased,
            executor: if id == 1 { "Atlas 11" } else { "Vega 03" },
            fault,
            assigned: at,
            delivered: None,
            available: None,
            refused: None,
            verified: None,
            comparison: None,
            invalid: false,
            decision: None,
            resolved: None,
            paid: None,
            costs: Totals::default(),
        }
    }
    pub fn accepted(&self) -> bool {
        matches!(self.phase, Phase::Accepted | Phase::Payable | Phase::Paid)
    }

    fn verify(&mut self, at: u32, pass: Passport, unit: u32, sample: Sample, price: Price) {
        if self.fault == Fault::Foreign && self.refused.is_none() {
            self.refused = Some(at);
            self.phase = Phase::Incompatible;
            return;
        }
        let comparison = pass.verify(unit, sample, self.fault);
        self.invalid = comparison.is_none();
        self.comparison = comparison;
        self.verified = Some(at);
        self.costs.checks = price.check;
        self.phase = if comparison.is_some_and(|c| c.first.is_some()) {
            Phase::Disputed
        } else {
            Phase::Accepted
        };
    }
    fn pay(&mut self, at: u32, price: Price) {
        self.phase = Phase::Paid;
        self.paid = Some(at);
        self.costs.work = price.work;
        self.costs.fees = price.fee;
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Unit {
    pub id: u32,
    pub attempts: Vec<Attempt>,
    pub received: bool,
}
impl Unit {
    pub fn attempt(&self, id: u32) -> Checked<&Attempt> {
        self.attempts
            .get(id.wrapping_sub(1) as usize)
            .ok_or("Попытка не найдена.")
    }
}

#[derive(Debug, Clone)]
pub struct Order {
    pub id: u32,
    pub pass: Passport,
    pub consent: Consent,
    pub price: Price,
    pub units: Vec<Unit>,
    pub height: u32,
    pub fault: Fault,
    pub closing: bool,
    pub refunded: bool,
    pub returned: u64,
}

impl Order {
    pub(super) fn new(id: u32, pass: Passport, consent: Consent) -> Self {
        let fault = if consent.choice.sample == Sample::Broken {
            Fault::Clean
        } else {
            Fault::Last
        };
        Self {
            id,
            pass,
            consent,
            price: Price::new(pass.model),
            height: 0,
            fault,
            closing: false,
            refunded: false,
            returned: 0,
            units: (1..=COUNT)
                .map(|id| Unit {
                    id,
                    attempts: vec![],
                    received: false,
                })
                .collect(),
        }
    }
    pub fn unit(&self, n: u32) -> Checked<&Unit> {
        self.units
            .get(n.wrapping_sub(1) as usize)
            .ok_or("Запрос не найден.")
    }
    pub fn last(&self) -> Option<&Attempt> {
        self.units.last()?.attempts.last()
    }
    pub fn phase(&self) -> Phase {
        if self.refunded {
            return Phase::Refunded;
        }
        match self.last().map(|a| a.phase) {
            Some(Phase::Rejected) => Phase::Retry,
            Some(p) => p,
            None => Phase::Funded,
        }
    }
    pub fn finished(&self) -> bool {
        matches!(self.phase(), Phase::Refunded | Phase::Paid)
    }
    pub fn can_close(&self) -> bool {
        !self.closing && matches!(self.phase(), Phase::Funded | Phase::Retry | Phase::Disputed)
    }
    pub fn totals(&self) -> Totals {
        let mut t = Totals {
            funded: self.price.share() * u64::from(COUNT),
            returned: self.returned,
            ..Totals::default()
        };
        for a in self.units.iter().flat_map(|u| &u.attempts) {
            t.add(a.costs)
        }
        t.held = t.funded.saturating_sub(t.spent() + t.returned);
        t
    }
    // The first nine units have paid before the last one can be retried.
    // Only their unspent provisions and the remaining share can fund it.
    pub fn allocated(&self) -> u64 {
        match self.phase() {
            Phase::Funded => self.totals().funded,
            Phase::Paid | Phase::Refunded => 0,
            Phase::Disputed | Phase::Accepted | Phase::Payable => {
                self.price.share() - self.price.check
            }
            Phase::Retry => self.price.share().min(self.totals().held),
            _ => self.price.share(),
        }
    }
    pub fn can_retry(&self) -> bool {
        self.phase() == Phase::Retry
            && !self.closing
            && self.height < LAST_ASSIGN
            && self.allocated() == self.price.share()
    }
    fn release(&mut self, wallet: &mut u64) {
        let amount = self.totals().held;
        self.returned += amount;
        *wallet += amount;
    }
    pub(super) fn close(&mut self, wallet: &mut u64) {
        self.closing = true;
        if self.phase() != Phase::Disputed {
            self.refunded = true;
            self.release(wallet)
        }
    }

    fn batch(&mut self) {
        // The fast path records the same milestones, exact repeats and payouts
        // as the interactive last unit. Each request uses its own input ID.
        let sample = self.consent.choice.sample;
        for u in self.units.iter_mut().take((COUNT - 1) as usize) {
            let mut a = Attempt::assigned(1, 0, Fault::Clean);
            a.delivered = Some(1);
            a.available = Some(2);
            a.verify(3, self.pass, u.id, sample, self.price);
            a.pay(4 + OBJECTION, self.price);
            u.attempts.push(a);
        }
        self.height = 4 + OBJECTION;
        self.units[COUNT as usize - 1]
            .attempts
            .push(Attempt::assigned(1, self.height, self.fault));
    }
    fn resolve(&mut self, timeout: bool, wallet: &mut u64) -> Checked<()> {
        let a = self.last().ok_or(STALE)?;
        let due = a.verified.ok_or(STALE)? + DISPUTE;
        if !timeout {
            let votes = ARBITERS
                .iter()
                .filter(|_| {
                    self.pass
                        .verify(COUNT, self.consent.choice.sample, a.fault)
                        .is_some_and(|c| c.first.is_some())
                })
                .count();
            if votes < 2 {
                return Err("Нет большинства для решения спора.");
            }
        }
        self.height = if timeout { due } else { self.height + 3 };
        let a = self.units[COUNT as usize - 1].attempts.last_mut().unwrap();
        a.phase = Phase::Rejected;
        a.resolved = Some(self.height);
        a.decision = Some(if timeout {
            Decision::Timeout
        } else {
            Decision::Wrong
        });
        if !timeout {
            a.costs.disputes = self.price.dispute
        }
        if self.closing {
            self.refunded = true;
            self.release(wallet)
        }
        Ok(())
    }

    pub(super) fn step(&mut self, event: Event, wallet: &mut u64) -> Checked<()> {
        use Phase::*;
        let phase = self.phase();
        match (phase, event) {
            (Funded, Event::Batch {}) => self.batch(),
            (Funded | Leased, Event::Configure { fault })
                if self.consent.choice.sample != Sample::Broken
                    && self.last().is_none_or(|a| a.id == 1) =>
            {
                self.fault = fault;
                if let Some(a) = self.units[COUNT as usize - 1].attempts.last_mut() {
                    a.fault = fault
                }
            }
            (Disputed, Event::Resolve {} | Event::Expire {}) => {
                self.resolve(matches!(event, Event::Expire {}), wallet)?
            }
            (Retry, Event::Retry {}) if self.can_retry() => {
                self.height += 1;
                self.units[COUNT as usize - 1]
                    .attempts
                    .push(Attempt::assigned(2, self.height, Fault::Clean));
            }
            _ => {
                let a = self.units[COUNT as usize - 1]
                    .attempts
                    .last_mut()
                    .ok_or(STALE)?;
                let at = self.height + 1;
                self.height = match (phase, event) {
                    (Leased, Event::Submit {}) if at <= a.assigned + LEASE => {
                        a.delivered = Some(at);
                        a.phase = Delivered;
                        at
                    }
                    (Delivered, Event::Publish {}) if at <= a.assigned + LEASE => {
                        a.available = Some(at);
                        a.phase = Submitted;
                        at
                    }
                    (Submitted | Incompatible, Event::Verify {})
                        if at <= a.available.ok_or(STALE)? + REVIEW =>
                    {
                        a.verify(at, self.pass, COUNT, self.consent.choice.sample, self.price);
                        at
                    }
                    (Accepted, Event::Wait {}) => {
                        a.phase = Payable;
                        a.verified.ok_or(STALE)? + OBJECTION
                    }
                    (Payable, Event::Pay {}) if at > a.verified.ok_or(STALE)? + OBJECTION => {
                        a.pay(at, self.price);
                        self.release(wallet);
                        at
                    }
                    _ => return Err("Этот шаг уже выполнен или ещё недоступен. Обновите заказ."),
                }
            }
        }
        Ok(())
    }

    pub(super) fn audit(&self) -> Checked<()> {
        let t = self.totals();
        if t.funded != t.held + t.spent() + t.returned
            || t.held < self.allocated()
            || self.finished() != (t.held == 0)
            || (!self.finished() && t.returned != 0)
        {
            return Err("Не сошёлся резерв инференса.");
        }
        for (i, u) in self.units.iter().enumerate() {
            if u.id != i as u32 + 1
                || u.attempts.len() > 2
                || u.attempts.iter().filter(|a| a.paid.is_some()).count() > 1
                || u.received && !u.attempts.iter().any(|a| a.accepted() && !a.invalid)
            {
                return Err("Неверная единица инференса.");
            }
            for (j, a) in u.attempts.iter().enumerate() {
                let paid = a.paid.is_some();
                if a.id != j as u32 + 1
                    || j > 0 && u.attempts[j - 1].phase != Phase::Rejected
                    || paid != (a.phase == Phase::Paid)
                    || a.costs.work != u64::from(paid) * self.price.work
                    || a.costs.fees != u64::from(paid) * self.price.fee
                    || a.costs.checks != u64::from(a.verified.is_some()) * self.price.check
                    || a.costs.disputes
                        != u64::from(a.decision == Some(Decision::Wrong)) * self.price.dispute
                    || a.verified.is_some() && a.available.is_none()
                    || a.paid
                        .is_some_and(|h| a.verified.is_none_or(|k| h <= k + OBJECTION))
                    || a.accepted() && a.comparison.is_some_and(|c| c.first.is_some())
                {
                    return Err("Попытка инференса не прошла сверку.");
                }
            }
        }
        Ok(())
    }
}
