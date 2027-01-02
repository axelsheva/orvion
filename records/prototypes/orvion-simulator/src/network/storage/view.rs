use super::*;
use serde_json::{Value, json};

impl Vault {
    /// Simulator and Operator share only the current service state.
    pub fn public(&self) -> Value {
        self.project(None)
    }

    pub fn view(&self, desktop: bool) -> Value {
        self.project(Some(desktop))
    }

    fn project(&self, customer: Option<bool>) -> Value {
        let orders = self
            .orders
            .iter()
            .map(|order| {
                let mut out = json!({
                    "id":order.id, "interval":order.interval, "intervals":order.intervals,
                    "cancelled":order.cancelled, "phase":order.phase, "replicas":order.replicas,
                    "funded":order.funded, "held":order.held(), "returned":order.returned,
                    "earnings":order.earnings(), "inspection":order.checks.last(),
                    "attempt":order.attempts.last(),
                    "lastPayment":order.checks.iter().rev().find_map(|c| {
                        c.paid.map(|paid| json!({"interval": c.interval, "paid": paid}))
                    }),
                });
                if let Some(desktop) = customer {
                    out["file"] = json!(order.file);
                    out["checks"] = json!(order.checks);
                    out["attempts"] = json!(order.attempts);
                    out["localCopy"] = json!(order.local_copy());
                    if desktop {
                        let [root, original] = order.reference();
                        if !order.local_bands.is_empty() {
                            out["localBands"] = json!(order.local_bands);
                        }
                        out["reference"] = json!({"root":root, "original":original});
                    }
                }
                out
            })
            .collect::<Vec<_>>();
        let mut out = json!({
            "epoch":self.epoch, "rate":RATE, "maxIntervals":MAX_INTERVALS,
            "parts":PARTS, "sample":SAMPLE, "heights":HEIGHTS, "fullEvery":FULL_EVERY,
            "orders":orders, "totals":self.totals()
        });
        if customer.is_some() {
            out["receipts"] = json!(self.receipts.iter().map(|(ticket, quote)|
                json!({"ticket":ticket, "order":quote.order,"terms":quote.terms, "amount":quote.amount})
            ).collect::<Vec<_>>());
        }
        out
    }
}
