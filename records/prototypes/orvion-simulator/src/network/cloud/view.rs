use super::{COPIES, Checked, Cloud, NO_APP};
use serde_json::{Value, json};

impl Cloud {
    /// Shared by the Operator and Simulator test roles. Do not include the
    /// customer's document, private history, data, receipt or wallet here.
    pub fn public(&self) -> Value {
        let Some(spec) = self.spec() else {
            return Value::Null;
        };
        let price = spec.price().expect("accepted spec");
        let slots: Vec<_> = self
            .slots
            .iter()
            .map(|slot| {
                let db = slot.slot == 0;
                json!({
                    "slot": slot.slot, "host": slot.host, "stage": slot.stage,
                    "lease": slot.lease, "restarts": slot.restarts,
                    "cpu": if db { spec.db_cpu } else { spec.cpu },
                    "ram": if db { spec.db_memory } else { spec.memory },
                    "rate": if db { price.database } else { spec.api_rate }
                })
            })
            .collect();
        json!({
            "revision": self.revision(), "epoch": self.epoch, "hour": self.hour,
            "slots": slots, "ready": self.ready(), "desired": spec.replicas + 1,
            "check": spec.check, "available": self.probe(), "db": self.db_ready(),
            "browser": spec.browser, "gateway": self.gateway, "failed": self.failed,
            "browserUp": self.browser_up(), "offline": self.offline,
            "previous": self.former, "generation": self.generation, "denied": self.denied,
            "downtime": self.downtime, "loss": self.loss, "restarts": self.restarts,
            "deleted": self.deleted, "deleteAt": self.delete_at, "stopped": self.stopped(),
            "disk": spec.disk, "copies": if self.deleted { 0 } else { COPIES },
            "copyRate": price.storage / COPIES, "earnings": self.earnings,
            "copiesPaid": self.copies_paid, "hostingPaid": self.spent - self.copies_paid,
            "load": self.samples.back()
        })
    }

    pub fn view(&self) -> Value {
        let mut view = self.public();
        let Some(spec) = self.spec() else { return view };
        let (budget, limit) = self.running_limits();
        let mut private = json!({
            "capBinds": limit.is_some_and(|hours| hours <= budget),
            "fundsBind": !self.slots.is_empty() && limit.is_none_or(|hours| budget <= hours),
            "revisions": self.revisions, "spec": spec, "price": spec.price().ok(),
            "funded": self.funded, "spent": self.spent, "held": self.held(), "free": self.free(),
            "refunded": self.refunded, "periodUsed": self.period_used, "periodLeft": self.period_left(),
            "tail": self.tail, "runway": self.runway(), "leases": self.leases, "ticket": self.last_ticket,
            "writes": self.writes, "samples": self.samples, "snapshots": self.snapshots,
            "log": self.log, "warnings": self.warnings,
            "domain": { "name": "shop.orvion", "version": 1, "owner": "Studio 01" }
        });
        view.as_object_mut()
            .unwrap()
            .append(private.as_object_mut().unwrap());
        view
    }

    /// Small, reproducible checkpoint, not a dump of a live database. The
    /// payload is the exact UTF-8 string covered by the CRC in the envelope.
    pub fn export(&self) -> Checked<Value> {
        self.spec().ok_or(NO_APP)?;
        if self.deleted || self.generation == 0 {
            return Err("Том недоступен.");
        }
        let rows = (self.writes.saturating_sub(9).max(1)..=self.writes)
            .map(|id| json!({"id": id, "sku": format!("ITEM-{:03}", id % 1000), "quantity": id % 5 + 1}))
            .collect::<Vec<_>>();
        let payload = json!({
            "mock": true, "volume": "data", "app": "shop", "generation": self.generation,
            "revision": self.revision(), "hour": self.hour, "checkpoint": self.writes, "rows": rows
        })
        .to_string();
        let crc32 = format!("{:08x}", crc32fast::hash(payload.as_bytes()));
        Ok(json!({"crc32": crc32, "payload": payload}))
    }
}
