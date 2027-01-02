use super::{Checked, Cloud, HOURS, MAX_FUNDING, NO_APP};
use std::collections::BTreeSet;
impl Cloud {
    pub fn held(&self) -> u64 {
        self.funded - self.refunded - self.spent
    }
    pub fn free(&self) -> u64 {
        self.held() - self.tail
    }
    pub fn period_left(&self) -> u64 {
        self.spec()
            .map_or(0, |s| s.cap.saturating_sub(self.period_used))
    }
    // Compare whole hours. Different balances can run out at the same
    // boundary. A cap that covers every full period never binds.
    pub(super) fn running_limits(&self) -> (u64, Option<u64>) {
        if self.slots.is_empty() {
            return (0, None);
        }
        let spec = self.spec().unwrap();
        let price = spec.price().unwrap();
        let budget = self.free() / price.hourly;
        let limited = self.period_left() / price.hourly;
        let reset = u64::from(HOURS - self.hour % HOURS);
        let next_period = spec.cap / price.hourly;
        let limit = if limited < reset {
            Some(limited)
        } else if next_period < u64::from(HOURS) {
            Some(reset + next_period)
        } else {
            None
        };
        (budget, limit)
    }

    pub fn runway(&self) -> u64 {
        let (budget, limit) = self.running_limits();
        limit.map_or(budget, |hours| hours.min(budget))
    }
    pub(super) fn deadline(&self) -> u32 {
        (self.hour + 168).div_ceil(24) * 24
    }
    pub(super) fn allocate_tail(&mut self, amount: u64) {
        self.period_used += amount - self.tail;
        self.tail = amount;
    }
    pub(super) fn close_leases(&mut self, cause: &str) {
        self.slots.clear();
        self.recovering = false;
        let at = self.delete_at.unwrap_or_else(|| self.deadline());
        self.delete_at = Some(at);
        self.record(
            "budget",
            format!("{cause} · данные доступны до часа {at}"),
            0,
        );
    }
    pub(super) fn warn(&mut self) {
        if self.deleted || self.spec().is_none() {
            return;
        }
        let window = self.delete_at.is_some();
        let left = self
            .delete_at
            .map_or_else(|| self.runway(), |end| u64::from(end - self.hour));
        let threshold = match left {
            0..=24 => 24,
            25..=72 => 72,
            _ => {
                self.warning_level = None;
                return;
            }
        };
        if self.warning_level == Some((threshold, window)) {
            return;
        }
        self.warning_level = Some((threshold, window));
        self.warnings.push_front((self.hour, threshold, window));
        self.warnings.truncate(16);
        let topic = if window {
            "До удаления тома"
        } else {
            "До остановки"
        };
        self.record("budget", format!("{topic} · {left} ч"), 0);
    }
    pub(super) fn try_resume(&mut self) {
        if self.stopped() || self.deleted || self.delete_at.is_none() {
            return;
        }
        let spec = self.spec().unwrap().clone();
        let price = spec.price().unwrap();
        if self.free().min(self.period_left()) >= price.tail - self.tail + price.hourly {
            self.allocate_tail(price.tail);
            self.delete_at = None;
            self.prepare(&spec, None);
            self.record("budget", "Резерв восстановлен · ожидаем размещения", 0);
        }
    }

    pub(super) fn advance(&mut self, hours: u32) -> Checked<()> {
        if hours == 0 || hours > 1000 {
            return Err("Выберите от 1 до 1000 часов.");
        }
        if self.deleted {
            return Err("Окно выдачи закрыто.");
        }
        if !self.slots.is_empty() && self.slots.len() != self.ready() as usize {
            return Err("Сначала завершите размещение или замену.");
        }
        let spec = self.spec().ok_or(NO_APP)?.clone();
        let price = spec.price()?;
        let start = self.hour;
        let before = self.spent;
        for _ in 0..hours {
            if let Some(until) = self.delete_at {
                self.tail -= price.storage;
                self.copies_paid += price.storage;
                self.spent += price.storage;
                self.hour += 1;
                if self.hour.is_multiple_of(HOURS) {
                    self.period_used = 0;
                }
                if self.hour >= until {
                    self.tail = 0;
                    self.deleted = true;
                    self.snapshots.clear();
                    self.writes = 0;
                    self.record("data", "Окно выдачи закрыто · том удалён", 0);
                    break;
                }
                if self.hour.is_multiple_of(HOURS) {
                    self.try_resume();
                    if self.delete_at.is_none() {
                        self.warn();
                        break;
                    }
                }
            } else {
                // Commands are bounded by the edit journal and by the
                // available balance. Each active lease receives one credit.
                for s in &self.slots {
                    *self.earnings.entry(s.host).or_default() += if s.slot == 0 {
                        price.database
                    } else {
                        spec.api_rate
                    };
                }
                self.copies_paid += price.storage;
                self.spent += price.hourly;
                self.period_used += price.hourly;
                self.hour += 1;
                self.commit_writes(3600)?;
                if self.hour.is_multiple_of(HOURS) {
                    self.period_used = 0;
                }
                if self.free().min(self.period_left()) < price.hourly {
                    self.close_leases(if self.free() < price.hourly {
                        "Исчерпан резерв"
                    } else {
                        "Достигнут предел периода"
                    });
                }
            }
            self.warn();
        }
        self.record(
            "wallet",
            format!("Оплата аренды и хранения · часы {start}–{}", self.hour),
            self.spent - before,
        );
        Ok(())
    }

    pub(crate) fn audit(&self) -> Checked<()> {
        let mut occupied = BTreeSet::new();
        let mut hosts = BTreeSet::new();
        if self.funded > MAX_FUNDING
            || self.spent + self.refunded + self.tail > self.funded
            || self.earnings.values().sum::<u64>() + self.copies_paid != self.spent
            || self
                .slots
                .iter()
                .any(|s| !occupied.insert(s.slot) || (s.host != 0 && !hosts.insert(s.host)))
            || (self.deleted && (self.writes > 0 || !self.snapshots.is_empty() || self.tail > 0))
            || self.delete_at.is_some() && !self.slots.is_empty()
        {
            return Err("Не совпали аренды или баланс Cloud.");
        }
        if let Some(s) = self.spec()
            && self.delete_at.is_none()
        {
            let price = s.price()?;
            if self.tail != price.tail
                || self.free().min(self.period_left()) < price.hourly
                || occupied.len() != s.replicas as usize + 1
            {
                return Err("Неверный резерв Cloud.");
            }
        }
        Ok(())
    }
}
