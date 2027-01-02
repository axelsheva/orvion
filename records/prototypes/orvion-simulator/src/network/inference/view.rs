use super::*;
use serde_json::{Value, json};

impl Service {
    pub fn detail(&self, order: u32, unit: u32, attempt: u32) -> Checked<Value> {
        let o = self.get(order)?;
        let a = o.unit(unit)?.attempt(attempt)?;
        if a.verified.is_none() {
            return Err("Сначала дождитесь проверки совместимым узлом.");
        }
        let mut out = o.pass.evidence(unit, o.consent.choice.sample, a.fault);
        out["order"] = json!(order);
        out["unit"] = json!(unit);
        out["attempt"] = json!(attempt);
        out["comparison"] = json!(a.comparison);
        Ok(out)
    }
    pub fn result(&self, order: u32, unit: u32) -> Checked<Value> {
        let o = self.get(order)?;
        let u = o.unit(unit)?;
        if !u.received {
            return Err("Сначала подтвердите получение в Desktop.");
        }
        let tokens = o.pass.result(unit, o.consent.choice.sample)?;
        Ok(
            json!({"order":order,"unit":unit,"attempt":u.attempts.len(),"passport":o.pass,"tokens":tokens}),
        )
    }
    pub fn public(&self) -> Value {
        self.project(None)
    }
    pub fn view(&self, desktop: bool) -> Value {
        self.project(Some(desktop))
    }
    fn project(&self, customer: Option<bool>) -> Value {
        let orders: Vec<_> = self
            .orders
            .iter()
            .map(|order| order.project(customer))
            .collect();
        let mut out = json!({
            "epoch": self.epoch, "orders": orders, "totals": self.totals(), "series": self.series,
            "count": COUNT, "tokens": TOKENS, "verifier": VERIFIER, "arbiters": ARBITERS,
            "times": {
                "lease": LEASE, "review": REVIEW, "objection": OBJECTION,
                "dispute": DISPUTE, "assign": LAST_ASSIGN
            }
        });
        if customer.is_some() {
            let receipts:Vec<_> = self.receipts.iter().map(|(ticket,q)| {
                json!({"ticket":ticket, "terms":q.terms, "order":q.order, "amount":q.amount})
            }).collect();
            out["receipts"] = Value::Array(receipts);
        }
        out
    }
}

impl Order {
    // Public roles need the ledger, never an input, ticket or token sequence.
    fn project(&self, customer: Option<bool>) -> Value {
        let totals = self.totals();
        let allocated = self.allocated();
        let completed = self
            .units
            .iter()
            .flat_map(|unit| &unit.attempts)
            .filter(|a| a.paid.is_some());
        let mut paid = 0;
        let mut useful = 0;
        let mut retry_income = 0;
        for a in completed {
            paid += 1;
            useful += u32::from(!a.invalid);
            if a.id > 1 {
                retry_income += a.costs.work;
            }
        }
        let phase = self.phase();
        let frozen = if phase == Phase::Disputed {
            allocated
        } else {
            0
        };
        let mut out = json!({
            "id": self.id, "phase": phase, "height": self.height, "fault": self.fault,
            "model": self.pass.model, "totals": totals, "price": self.price,
            "paid": paid, "useful": useful, "canClose": self.can_close(),
            "canRetry": self.can_retry(), "closing": self.closing, "last": self.last(),
            "invalid": self.consent.choice.sample==Sample::Broken,
            "frozen": frozen, "free": totals.held-allocated, "allocated": allocated,
            "mainIncome": totals.work-retry_income, "retryIncome": retry_income
        });
        if let Some(desktop) = customer {
            out["passport"] = json!(self.pass);
            out["units"] = json!(self.units);
            if desktop {
                out["consent"] = json!(self.consent);
            }
        }
        out
    }
}
