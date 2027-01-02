//! The Web client normalizes a strict subset of the shop manifest. Only
//! these values can enter the durable record. No free text or secret values.
use super::{Checked, Cloud, UNIT};
use serde::{Deserialize, Serialize};

pub const HOURS: u32 = 720;
pub const COPIES: u64 = 3;
pub const TAIL: u64 = 192;
pub const DB_RATE: u64 = 40_000;
pub const GIB_RATE: u64 = 400;
pub const MAX_FUNDING: u64 = 1_000_000 * UNIT;
pub const STALE: &str = "Условия Cloud изменились. Откройте новый план.";
pub const NO_APP: &str = "Сначала примените план shop.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, PartialOrd, Ord)]
#[serde(rename_all = "camelCase")]
pub enum Region {
    North,
    West,
    East,
}

impl Region {
    /// Separate test hosts per region, with spare capacity for replacement.
    pub fn hosts(self) -> std::ops::RangeInclusive<u32> {
        let first = 1 + self as u32 * 10;
        first..=first + 6
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Spec {
    pub replicas: u32,
    pub image: u32,
    pub api_rate: u64,
    pub cpu: u32,
    pub memory: u32,
    pub db_cpu: u32,
    pub db_memory: u32,
    pub regions: Vec<Region>,
    pub disk: u32,
    pub port: u16,
    pub browser: bool,
    pub check: bool,
    pub start_extra: u32,
    pub cap: u64,
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            replicas: 3,
            image: 1,
            api_rate: 30_000,
            cpu: 500,
            memory: 512,
            db_cpu: 1000,
            db_memory: 2048,
            regions: vec![Region::North, Region::West, Region::East],
            disk: 20,
            port: 3000,
            browser: true,
            check: true,
            start_extra: 0,
            cap: 120 * UNIT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Price {
    pub api: u64,
    pub database: u64,
    pub storage: u64,
    pub hourly: u64,
    pub period: u64,
    pub tail: u64,
    pub forecast: u64,
    pub minimum: u64,
}

impl Spec {
    pub fn price(&self) -> Checked<Price> {
        if !(3..=5).contains(&self.replicas)
            || !(1..=2).contains(&self.image)
            || !matches!(self.api_rate, 30_000 | 40_000)
            || self.port == 0
            || self.start_extra > 86_400
            || !(1..=1024).contains(&self.disk)
            || self.regions.is_empty()
            || self.regions.len() > 3
            || self
                .regions
                .iter()
                .enumerate()
                .any(|(i, r)| self.regions[..i].contains(r))
            || [self.cpu, self.db_cpu]
                .iter()
                .any(|n| !(1..=8000).contains(n))
            || [self.memory, self.db_memory]
                .iter()
                .any(|n| !(1..=32768).contains(n))
            || !(1..=MAX_FUNDING).contains(&self.cap)
        {
            return Err("Проверьте поля профиля shop и лимиты тестовых нод.");
        }
        let api = self.api_rate * u64::from(self.replicas);
        let storage = u64::from(self.disk) * COPIES * GIB_RATE;
        let hourly = api + DB_RATE + storage;
        let period = hourly * u64::from(HOURS);
        let tail = storage * TAIL;
        Ok(Price {
            api,
            database: DB_RATE,
            storage,
            hourly,
            period,
            tail,
            forecast: period + tail,
            minimum: hourly + tail,
        })
    }
    pub(super) fn renew(&self, old: &Self, db: bool) -> bool {
        self.regions != old.regions
            || if db {
                self.db_cpu != old.db_cpu || self.db_memory != old.db_memory
            } else {
                (self.cpu, self.memory, self.port, self.image)
                    != (old.cpu, old.memory, old.port, old.image)
            }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub enum ChangeRequest {
    Deploy { spec: Spec, funding: u64 },
    Stop,
    TopUp { amount: u64 },
    Restore { snapshot: u32 },
    Refund,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Shortage {
    Funds,
    PeriodCap,
}

impl Shortage {
    pub fn message(self) -> &'static str {
        match self {
            Self::Funds => "Недостаточно резерва для запуска.",
            Self::PeriodCap => "Предел периода слишком мал для запуска.",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Approval {
    pub epoch: u32,
    pub revision: u32,
    pub change: ChangeRequest,
    pub price: Price,
    pub amount: u64,
    pub refund: u64,
    pub loss: u64,
    pub point: u64,
    pub hour: u32,
    pub until: Option<u32>,
    pub free_after: u64,
    pub period_left: u64,
    pub problem: Option<Shortage>,
}

impl Cloud {
    pub fn quote(&self, change: ChangeRequest) -> Checked<Approval> {
        let mut revision = self.revision();
        let mut amount = 0;
        let mut refund = 0;
        let mut loss = 0;
        let mut until = self.delete_at;
        let mut problem = None;
        let mut point = self.writes;
        let previous = self.spec();
        let mut spec = previous;
        if self.deleted && change != ChangeRequest::Refund {
            return Err("VOLUME_GONE · Окно выдачи данных закрыто.");
        }
        match &change {
            ChangeRequest::Deploy { spec: new, funding } => {
                new.price()?;
                if let Some(old) = previous {
                    if old.disk > new.disk {
                        return Err("Уменьшать существующий том нельзя.");
                    }
                    if old.api_rate != new.api_rate {
                        return Err(
                            "Тариф задают до первой ревизии. Откройте новый запуск Simulator.",
                        );
                    }
                    if !self.stopped() && self.delete_at.is_none() && new == old {
                        return Err("Изменений нет. Используйте повтор принятой ревизии.");
                    }
                    if self.slots.iter().any(|s| s.failed()) {
                        return Err("Сначала завершите замену ноды.");
                    }
                }
                amount = *funding;
                spec = Some(new);
                revision += 1;
                until = None;
            }
            ChangeRequest::Stop => {
                if self.stopped() {
                    return Err("Приложение уже остановлено.");
                }
                revision += 1;
                until = Some(self.delete_at.unwrap_or_else(|| self.deadline()));
            }
            ChangeRequest::Restore { snapshot } => {
                if !self.db_ready() {
                    return Err("Сначала восстановите доступ к базе.");
                }
                point = self
                    .snapshots
                    .iter()
                    .find(|s| s.id == *snapshot)
                    .ok_or("Снимок недоступен.")?
                    .writes;
                loss = self.writes.saturating_sub(point);
            }
            ChangeRequest::TopUp { amount: value } => {
                if *value == 0 {
                    return Err("Введите сумму пополнения.");
                }
                amount = *value;
            }
            ChangeRequest::Refund => {
                if !self.deleted || self.held() == 0 {
                    return Err("Возврат доступен после удаления тома.");
                }
                refund = self.held();
            }
        }
        if amount > MAX_FUNDING || self.funded + amount > MAX_FUNDING {
            return Err("Сумма превышает предел модели.");
        }
        let s = spec.ok_or(NO_APP)?;
        let mut price = s.price()?;
        let added_tail = if self.deleted {
            0
        } else {
            price.tail.saturating_sub(self.tail)
        };
        let free = self.free() + amount - refund;
        let period_left = s.cap.saturating_sub(self.period_used);
        if matches!(change, ChangeRequest::Deploy { .. }) {
            // The fixture charges complete hours. Keep one hour free before
            // reconfiguration, plus the reserve for one API replacement.
            // The fixture replaces affected slots together, without overlap.
            let extra = if previous.is_some_and(|old| s.renew(old, false)) && !self.slots.is_empty()
            {
                s.api_rate
            } else {
                0
            };
            price.minimum = price.hourly + added_tail + extra;
            if free < price.minimum {
                problem = Some(Shortage::Funds);
            } else if period_left < price.minimum {
                problem = Some(Shortage::PeriodCap);
            }
        }
        let replenish = matches!(change, ChangeRequest::Deploy { .. })
            || (matches!(change, ChangeRequest::TopUp { .. })
                && !self.stopped()
                && self.delete_at.is_some()
                && free.min(period_left) >= price.hourly + added_tail);
        let taken = if replenish { added_tail } else { 0 };
        Ok(Approval {
            epoch: self.epoch,
            revision,
            change,
            price,
            amount,
            refund,
            loss,
            point,
            hour: self.hour,
            until,
            free_after: free.saturating_sub(taken),
            period_left: period_left.saturating_sub(taken),
            problem,
        })
    }
}
