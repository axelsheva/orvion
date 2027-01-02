//! APP-01…05. Deterministic local shop scenario. Its ticks are journaled
//! independently of the render clock. Both workloads debit Studio 01.
mod ledger;
mod placement;
mod plan;
mod view;
use super::{Checked, UNIT};
pub use placement::*;
pub use plan::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Revision {
    pub spec: Spec,
    pub number: u32,
    pub ticket: String,
    pub stopped: bool,
    pub hour: u32,
    pub funding: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    pub id: u32,
    pub hour: u32,
    pub writes: u64,
    pub generation: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub hour: u32,
    pub label: String,
    pub source: &'static str,
    pub amount: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Sample {
    pub hour: u32,
    pub ok: Option<bool>,
    pub cpu: u32,
    pub ram: u32,
    pub disk: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cloud {
    pub epoch: u32,
    pub hour: u32,
    pub revisions: Vec<Revision>,
    pub slots: Vec<Slot>,
    pub offline: BTreeSet<u32>,
    pub generation: u32,
    pub former: Option<(u32, u32)>,
    pub denied: u32,
    pub writes: u64,
    pub downtime: u32,
    recovering: bool,
    pub loss: u64,
    pub snapshots: Vec<Snapshot>,
    pub gateway: usize,
    pub failed: [bool; 2],
    pub funded: u64,
    pub refunded: u64,
    pub spent: u64,
    pub period_used: u64,
    pub tail: u64,
    pub delete_at: Option<u32>,
    pub deleted: bool,
    pub earnings: BTreeMap<u32, u64>,
    pub copies_paid: u64,
    pub log: VecDeque<Entry>,
    pub samples: VecDeque<Sample>,
    pub leases: u32,
    pub restarts: u32,
    pub warnings: VecDeque<(u32, u32, bool)>,
    warning_level: Option<(u32, bool)>,
    pub last_ticket: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Pulse {
    Step,
    Tick { hours: u32 },
    Disconnect { host: u32 },
    Reconnect { host: u32 },
    OldWriter,
    Gateway { gateway: usize, online: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum Manage {
    Snapshot,
    Restart { slot: u32 },
    Select { gateway: usize },
    Probe,
}

impl Cloud {
    pub fn revision(&self) -> u32 {
        self.revisions.len() as u32
    }
    pub fn spec(&self) -> Option<&Spec> {
        self.revisions.last().map(|r| &r.spec)
    }
    pub fn stopped(&self) -> bool {
        self.revisions.last().is_some_and(|r| r.stopped)
    }
    pub fn browser_up(&self) -> bool {
        self.spec().is_some_and(|s| s.browser) && !self.failed[self.gateway] && self.available()
    }
    fn record(&mut self, source: &'static str, message: impl Into<String>, amount: u64) {
        self.log.push_front(Entry {
            hour: self.hour,
            source,
            label: message.into(),
            amount,
        });
        self.log.truncate(120);
    }
    fn measured(&mut self) {
        self.epoch += 1;
        let Some(s) = self.spec() else { return };
        let ready = self.ready();
        let cpu = if ready == 0 {
            0
        } else {
            24 + ((self.hour * 7 + self.epoch * 11) % 35) + 8 * (s.replicas + 1 - ready)
        };
        let ram = if ready == 0 {
            0
        } else {
            42 + (self.epoch * 5 + self.hour) % 23
        };
        let disk = if self.deleted {
            0
        } else {
            (11 + self.writes / 100000).min(95) as u32
        };
        self.samples.push_back(Sample {
            hour: self.hour,
            ok: self.probe(),
            cpu,
            ram,
            disk,
        });
        if self.samples.len() > 24 {
            self.samples.pop_front();
        }
    }

    pub fn repeat(&self, number: u32) -> Checked<&Revision> {
        self.revisions
            .get(number.wrapping_sub(1) as usize)
            .ok_or("Ревизия не принята.")
    }

    /// Verify the same material the wallet displayed. Reject stale sensitive
    /// decisions even if a second tab still holds a valid connection stamp.
    pub(crate) fn approve(&mut self, a: &Approval, ticket: &str, wallet: &mut u64) -> Checked<()> {
        let deployment = matches!(a.change, ChangeRequest::Deploy { .. } | ChangeRequest::Stop);
        if deployment && a.revision <= self.revision() {
            let r = self.repeat(a.revision)?;
            return match &a.change {
                ChangeRequest::Deploy { spec, funding }
                    if !r.stopped && spec == &r.spec && *funding == r.funding =>
                {
                    Ok(())
                }
                ChangeRequest::Stop if r.stopped => Ok(()),
                _ => Err("IDEMPOTENCY_CONFLICT"),
            };
        }
        if deployment && a.revision != self.revision() + 1 {
            return Err("REVISION_GAP");
        }
        if self.epoch != a.epoch || self.quote(a.change.clone())? != *a {
            return Err(STALE);
        }
        if let Some(reason) = a.problem {
            return Err(reason.message());
        }
        if *wallet < a.amount {
            return Err("Недостаточно средств в кошельке Studio 01.");
        }
        if ticket.is_empty() || ticket.len() > 100 {
            return Err("Проверьте номер запроса.");
        }
        self.funded += a.amount;
        self.refunded += a.refund;
        *wallet = *wallet - a.amount + a.refund;
        self.last_ticket = ticket.to_owned();
        if a.amount > 0 {
            self.record("wallet", "Пополнение резерва", a.amount);
        }
        match &a.change {
            ChangeRequest::Deploy { spec, .. } => {
                let old = self.spec().cloned();
                self.revisions.push(Revision {
                    spec: spec.clone(),
                    ticket: ticket.into(),
                    stopped: false,
                    number: a.revision,
                    hour: self.hour,
                    funding: a.amount,
                });
                self.prepare(spec, old.as_ref());
                self.allocate_tail(a.price.tail);
                self.delete_at = None;
                self.record("shop", format!("Ревизия {} принята", a.revision), 0);
                self.warn();
            }
            ChangeRequest::Stop => {
                self.revisions.push(Revision {
                    spec: self.spec().unwrap().clone(),
                    ticket: ticket.into(),
                    stopped: true,
                    number: a.revision,
                    hour: self.hour,
                    funding: 0,
                });
                self.close_leases("Остановка по запросу владельца");
            }
            ChangeRequest::TopUp { .. } => {
                self.try_resume();
                self.warn();
            }
            ChangeRequest::Refund => self.record("wallet", "Возврат в кошелёк", a.refund),
            ChangeRequest::Restore { snapshot } => {
                self.writes = a.point;
                self.loss = a.loss;
                self.generation += 1;
                self.record(
                    "data",
                    format!(
                        "Восстановлен снимок №{snapshot} · отброшено {} записей",
                        a.loss
                    ),
                    0,
                );
            }
        }
        self.measured();
        Ok(())
    }

    pub(crate) fn manage(&mut self, action: Manage) -> Checked<()> {
        let spec = self.spec().ok_or(NO_APP)?;
        match action {
            Manage::Snapshot => {
                if !self.db_ready() {
                    return Err("Снимок доступен, когда база готова.");
                }
                let id = self.snapshots.last().map_or(1, |s| s.id + 1);
                if self.snapshots.len() >= 12 {
                    return Err("Лимит опыта — 12 снимков.");
                }
                self.snapshots.push(Snapshot {
                    id,
                    hour: self.hour,
                    writes: self.writes,
                    generation: self.generation,
                });
                self.record("data", format!("Снимок №{id} · точка {}", self.writes), 0);
            }
            Manage::Select { gateway } => {
                if !spec.browser {
                    return Err("Включите доступ через браузер в плане.");
                }
                if self.failed.get(gateway) != Some(&false) {
                    return Err("Шлюз недоступен.");
                }
                self.gateway = gateway;
                self.record(
                    "https",
                    format!("Выбран шлюз {} · запись имени прежняя", gateway + 1),
                    0,
                );
            }
            Manage::Probe => {
                if !spec.check {
                    return Err("Включите внешнюю проверку в плане.");
                }
                self.record(
                    "check",
                    if self.available() {
                        "Контрольная запись прочитана"
                    } else {
                        "Не удалось прочитать контрольную запись"
                    },
                    0,
                );
            }
            Manage::Restart { slot } => {
                let entry = self
                    .slots
                    .iter_mut()
                    .find(|s| s.slot == slot && s.stage == Stage::Ready)
                    .ok_or("Для перезапуска выберите работающую реплику.")?;
                entry.stage = Stage::Starting;
                entry.restarts += 1;
                self.restarts += 1;
                self.record(
                    if slot == 0 { "db" } else { "api" },
                    format!("Перезапуск слота {slot}"),
                    0,
                );
            }
        }
        self.measured();
        Ok(())
    }

    pub(crate) fn pulse(&mut self, pulse: Pulse) -> Checked<()> {
        self.spec().ok_or(NO_APP)?;
        match pulse {
            Pulse::Tick { hours } => self.advance(hours)?,
            Pulse::Step => self.step()?,
            Pulse::Disconnect { host } => self.disconnect(host)?,
            Pulse::Reconnect { host } => {
                if !self.offline.remove(&host) {
                    return Err("Нода уже на связи.");
                }
                for s in &mut self.slots {
                    if s.host == host && matches!(s.stage, Stage::Lost | Stage::Silent) {
                        s.stage = Stage::Ready;
                        if s.slot == 0 {
                            self.recovering = false;
                        }
                    }
                }
                self.record("node", format!("Нода H{host:02} вернулась"), 0);
            }
            Pulse::OldWriter => {
                let (node, gen_id) = self.former.ok_or("Нет прежнего писателя.")?;
                if self.deleted || gen_id >= self.generation {
                    return Err("Сначала подтвердите новое поколение.");
                }
                // Submit the former writer to the same check as an ordinary write.
                if self.check_writer(node, gen_id) != Err("WRITER_OLD") {
                    return Err("Старый писатель не отделён от нового.");
                }
                self.denied += 1;
                self.record(
                    "data",
                    format!("H{node:02} · поколение {gen_id} · запись отклонена"),
                    0,
                );
            }
            Pulse::Gateway { gateway, online } => {
                let bad = self.failed.get_mut(gateway).ok_or("Шлюз не найден.")?;
                *bad = !online;
                self.record(
                    "https",
                    format!(
                        "Шлюз {} · {}",
                        gateway + 1,
                        if online {
                            "снова доступен"
                        } else {
                            "нет связи"
                        }
                    ),
                    0,
                );
            }
        }
        self.measured();
        Ok(())
    }
}
