use super::{Checked, Cloud, Spec};
use serde::Serialize;

// Failed slots remain occupied through the grace period. The old lease
// leaves the slot before a new provider can start, even if it reconnects.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Waiting,
    Starting,
    Ready,
    Lost,
    Silent,
    Vacant,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Slot {
    pub slot: u32,
    pub host: u32,
    pub stage: Stage,
    pub lease: u32,
    pub restarts: u32,
}

impl Slot {
    pub fn failed(&self) -> bool {
        matches!(self.stage, Stage::Lost | Stage::Silent | Stage::Vacant)
    }
}

impl Cloud {
    pub fn ready(&self) -> u32 {
        self.slots
            .iter()
            .filter(|s| s.stage == Stage::Ready)
            .count() as u32
    }
    pub fn db_ready(&self) -> bool {
        self.slots
            .iter()
            .any(|s| s.slot == 0 && s.stage == Stage::Ready)
    }
    pub fn available(&self) -> bool {
        self.db_ready() && self.ready() >= 2 && self.writes > 0
    }

    pub fn probe(&self) -> Option<bool> {
        let enabled = self.spec().is_some_and(|s| s.check);
        (enabled && self.writes > 0 && self.delete_at.is_none()).then(|| self.available())
    }

    /// A writer must own the current generation and the ready DB slot.
    /// A returning host can later be picked again with a different generation.
    pub(super) fn check_writer(&self, host: u32, generation: u32) -> Checked<()> {
        if generation != self.generation {
            return Err("WRITER_OLD");
        }
        if !self
            .slots
            .iter()
            .any(|s| s.slot == 0 && s.stage == Stage::Ready && s.host == host)
            || self.offline.contains(&host)
        {
            return Err("NOT_WRITER");
        }
        Ok(())
    }

    pub(super) fn commit_writes(&mut self, count: u64) -> Checked<()> {
        let writer = self
            .slots
            .iter()
            .find(|s| s.slot == 0)
            .ok_or("NOT_WRITER")?;
        self.check_writer(writer.host, self.generation)?;
        self.writes += count;
        Ok(())
    }

    pub(super) fn prepare(&mut self, spec: &Spec, previous: Option<&Spec>) {
        self.slots.retain(|s| {
            s.slot <= spec.replicas && !previous.is_some_and(|old| spec.renew(old, s.slot == 0))
        });
        for slot in (1..=spec.replicas).chain([0]) {
            if self.slots.iter().all(|s| s.slot != slot) {
                self.slots.push(Slot {
                    slot,
                    host: 0,
                    lease: 0,
                    stage: Stage::Waiting,
                    restarts: 0,
                });
            }
        }
    }

    pub(super) fn disconnect(&mut self, host: u32) -> Checked<()> {
        let slot = self
            .slots
            .iter_mut()
            .find(|s| s.host == host && s.stage == Stage::Ready)
            .ok_or("Выберите ноду с готовой репликой.")?;
        slot.stage = Stage::Lost;
        self.offline.insert(host);
        let db = slot.slot == 0;
        if db {
            self.downtime = 0;
            self.recovering = true;
            self.former = Some((host, self.generation));
        }
        self.record(
            if db { "db" } else { "api" },
            format!("Нет сигнала H{host:02} · окно k"),
            0,
        );
        Ok(())
    }

    pub(super) fn step(&mut self) -> Checked<()> {
        if self.slots.is_empty() || self.ready() as usize == self.slots.len() {
            return Err("Нет размещений или замен в очереди.");
        }
        let spec = self.spec().unwrap();
        let pool: Vec<u32> = (0..7)
            .flat_map(|index| spec.regions.iter().map(move |r| r.hosts().start() + index))
            .collect();
        let mut hosts: Vec<u32> = self
            .slots
            .iter()
            .map(|s| s.host)
            .filter(|n| *n != 0)
            .collect();
        let mut updates = vec![];
        for slot in &mut self.slots {
            let db = slot.slot == 0;
            let service = if db { "db" } else { "api" };
            let before = slot.stage;
            let message = match before {
                Stage::Ready => continue,
                Stage::Lost => {
                    slot.stage = Stage::Silent;
                    format!("H{:02} молчит · окно k + 4", slot.host)
                }
                Stage::Silent => {
                    slot.stage = Stage::Vacant;
                    slot.host = 0;
                    slot.lease = 0;
                    format!("Слот {} свободен · окно k + 7", slot.slot)
                }
                Stage::Waiting | Stage::Vacant => {
                    let Some(&host) = pool
                        .iter()
                        .find(|h| !self.offline.contains(h) && !hosts.contains(h))
                    else {
                        updates.push((
                            service,
                            "Нет свободной площадки. Верните ноду в Simulator.".to_owned(),
                        ));
                        continue;
                    };
                    hosts.push(host);
                    slot.host = host;
                    slot.stage = Stage::Starting;
                    self.leases += 1;
                    slot.lease = self.leases;
                    if db {
                        self.generation += 1;
                        if before == Stage::Vacant {
                            self.loss = 0;
                        }
                    }
                    format!("Слот {} · H{host:02} · аренда №{}", slot.slot, slot.lease)
                }
                Stage::Starting => {
                    slot.stage = Stage::Ready;
                    format!("H{:02} · проверка готовности пройдена", slot.host)
                }
            };
            if db && self.recovering {
                self.downtime += match before {
                    Stage::Lost => 480,
                    Stage::Silent => 360,
                    _ => 120,
                };
            }
            updates.push((service, message));
        }
        for (service, label) in updates {
            self.record(service, label, 0);
        }
        if self.db_ready() && self.writes == 0 {
            self.commit_writes(600)?;
        }
        if self.recovering && self.db_ready() {
            self.recovering = false;
            self.record(
                "db",
                format!(
                    "База восстановлена · простой {} с · потеря {} записей",
                    self.downtime, self.loss
                ),
                0,
            );
        }
        if self.probe() == Some(true) {
            self.record("check", "API прочитал контрольную запись БД", 0);
        }
        Ok(())
    }
}
