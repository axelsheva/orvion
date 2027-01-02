//! Подтверждённое время: docs/d3/a07-network.md#time. Оно решает только, можно ли продолжить от точки.
//! Строгие часы валидатора — пакет `time`.

use crate::{TOLERANCE, independent};
use std::time::Duration;
use time::{Answer, Reading};

/// Срок повторной проверки.
pub const RECHECK: Duration = Duration::from_secs(3_600);
/// Допуск на неодновременное чтение двух счётчиков.
const BLUR: Duration = Duration::from_millis(10);

/// Не спало ли устройство между двумя показаниями.
pub(crate) fn is_awake(before: Reading, now: Reading) -> bool {
    now.slept <= before.slept + BLUR
}

/// Почему проверка не удалась. Прежнее время она не отменяет.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Doubt {
    FewSources,
    Spread,
}

/// После запуска процесса времени нет.
#[derive(Debug, Default)]
pub struct Clock {
    /// UTC в миг, когда счётчик показывал ноль, и показания в начале проверки.
    checked: Option<(Duration, Reading)>,
}

impl Clock {
    /// `answers` — оператор и его ответ. `begun` — показания до первого вопроса.
    pub fn check(&mut self, begun: Reading, answers: &[(&str, Answer)]) -> Result<(), Doubt> {
        if !independent(answers.iter().map(|(operator, _)| *operator)) {
            return Err(Doubt::FewSources);
        }
        let zeros = || answers.iter().map(|(_, answer)| answer.zero);
        let latest = zeros().max().unwrap_or_default();
        let earliest = zeros().min().unwrap_or_default();
        if latest - earliest > Duration::from_millis(TOLERANCE) {
            return Err(Doubt::Spread);
        }
        // Счётчик мог стоять, поэтому берут большее.
        let before = self.awake(begun).map_or(Duration::ZERO, |(zero, _)| zero);
        self.checked = Some((latest.max(before), begun));
        Ok(())
    }

    /// Миллисекунды от 1970 года.
    pub fn time(&self, now: Reading) -> Option<u64> {
        let (zero, _) = self.awake(now)?;
        u64::try_from((zero + now.count).as_millis()).ok()
    }

    /// Пора ли проверить снова.
    pub fn is_due(&self, now: Reading) -> bool {
        self.awake(now)
            .is_none_or(|(_, begun)| now.count.saturating_sub(begun.count) >= RECHECK)
    }

    /// Сон отменяет проверку.
    fn awake(&self, now: Reading) -> Option<(Duration, Reading)> {
        self.checked.filter(|(_, begun)| is_awake(*begun, now))
    }
}
