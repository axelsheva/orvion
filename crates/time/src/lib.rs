//! Точное время валидатора: docs/d2/a06-architecture.md#time-package, docs/d3/a08-consensus.md#time.
//!
//! Правила здесь не читают часы: показания [`Reading`] даёт вызывающий. Настоящие часы и опрос
//! источников — в [`machine`].

pub mod machine;
#[cfg(test)]
mod tests;

use std::time::Duration;

/// Наибольшие ошибка источника, расхождение и уход системных часов вперёд счётчика.
pub const LIMIT: Duration = Duration::from_millis(100);
/// Столько от начала проверки есть точное время.
pub const LIFETIME: Duration = Duration::from_secs(600);
/// Уход счётчика — 1/12000 прошедшего: 50 мс за [`LIFETIME`].
const DRIFT: u32 = 12_000;
/// Допуск на неодновременное чтение двух счётчиков.
const BLUR: Duration = Duration::from_millis(10);
/// Запас вокруг рубежа месяца: високосная секунда повторяет или пропускает секунду.
const LEAP: Duration = Duration::from_secs(1);

/// Часы машины в один миг.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reading {
    /// Непрерывный счётчик без поправок частоты.
    pub count: Duration,
    /// Сколько устройство спало.
    pub slept: Duration,
    /// Системные часы, от 1970 года.
    pub system: Duration,
}

/// Ответ источника.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Answer {
    /// Время UTC от 1970 года в миг, когда счётчик показывал ноль.
    pub zero: Duration,
    pub error: Duration,
}

/// Точное время.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Time {
    /// Миллисекунды от 1970 года без високосных секунд, как время блока. Доли отброшены.
    pub unix_ms: u64,
    /// Предел ошибки.
    pub error: Duration,
}

/// Почему точного времени нет: таблица в A06.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum NoTime {
    NotChecked,
    FewSources,
    Missing,
    SourceError,
    Spread,
    Stale,
    Slept,
    Jumped,
    Month,
}

#[derive(Clone, Copy, Debug)]
struct Checked {
    zero: Duration,
    error: Duration,
    begun: Reading,
}

/// Последняя проверка. После запуска проверки нет.
#[derive(Debug)]
pub struct Clock {
    checked: Result<Checked, NoTime>,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            checked: Err(NoTime::NotChecked),
        }
    }
}

impl Clock {
    /// Записывает проверку. `begun` — показания до первого опроса: от них идёт срок.
    /// `answers` — по одному на каждый настроенный источник, с именем его оператора.
    pub fn check(
        &mut self,
        begun: Reading,
        answers: &[(&str, Option<Answer>)],
    ) -> Result<(), NoTime> {
        self.checked = judge(begun, answers);
        self.checked.map(|_| ())
    }

    pub fn time(&self, now: Reading) -> Result<Time, NoTime> {
        let checked = self.checked?;
        let begun = checked.begun;
        if now.slept > begun.slept + BLUR {
            return Err(NoTime::Slept);
        }
        let passed = now.count.saturating_sub(begun.count);
        if passed > LIFETIME {
            return Err(NoTime::Stale);
        }
        if now.system.saturating_sub(begun.system) > passed + LIMIT {
            return Err(NoTime::Jumped);
        }
        let utc = checked.zero + now.count;
        if month((checked.zero + begun.count).saturating_sub(LEAP)) != month(utc + LEAP) {
            return Err(NoTime::Month);
        }
        Ok(Time {
            unix_ms: u64::try_from(utc.as_millis()).map_err(|_| NoTime::SourceError)?,
            error: checked.error + passed / DRIFT,
        })
    }
}

fn judge(begun: Reading, answers: &[(&str, Option<Answer>)]) -> Result<Checked, NoTime> {
    let same_operator = |(i, (operator, _)): (usize, &(&str, Option<Answer>))| {
        answers[..i].iter().any(|(other, _)| other == operator)
    };
    if answers.len() < 2 || answers.iter().enumerate().any(same_operator) {
        return Err(NoTime::FewSources);
    }
    let all: Option<Vec<Answer>> = answers.iter().map(|(_, answer)| *answer).collect();
    let all = all.ok_or(NoTime::Missing)?;
    let error = all.iter().map(|a| a.error).max().unwrap_or_default();
    if error > LIMIT {
        return Err(NoTime::SourceError);
    }
    let low = all.iter().map(|a| a.zero).min().unwrap_or_default();
    let spread = all.iter().map(|a| a.zero).max().unwrap_or_default() - low;
    if spread > LIMIT {
        return Err(NoTime::Spread);
    }
    Ok(Checked {
        zero: low + spread / 2,
        error: error + spread,
        begun,
    })
}

/// Номер месяца UTC: растёт на каждом рубеже. Счёт дней — по
/// <https://howardhinnant.github.io/date_algorithms.html#civil_from_days>.
fn month(utc: Duration) -> u64 {
    let days = utc.as_secs() / 86_400 + 719_468;
    let era = days / 146_097;
    let day = days % 146_097;
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let march_day = day - (365 * year + year / 4 - year / 100);
    (era * 400 + year) * 12 + (5 * march_day + 2) / 153
}
