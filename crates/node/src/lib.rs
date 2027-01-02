//! Основание доверия и состояния узла: docs/d3/a07-network.md#trust, #states. С какой истории начать,
//! когда остановиться и догнал ли узел каждый комитет.
//!
//! Сокета, часов и случайности здесь нет: байты, показания счётчика и одноразовые числа даёт вызывающий.

mod clock;
mod heads;
mod point;
mod sources;
mod states;
#[cfg(test)]
mod tests;
mod trust;

pub use clock::{Clock, Doubt, RECHECK, is_awake};
pub use heads::{
    Action, Committee, Event, FAR, HeadReply, NEAR, Node, PAUSE, PERIOD, PartReply, STALL, Voter,
};
pub use point::{Answer, Fault, Known, Network, NoNetwork, Point, Transition, check};
pub use sources::{External, Judgement, Poll, REPLY, Source, Unheard, fits};
pub use states::{Change, Deed, Impossible, Order, State, step};
pub use trust::{
    Accepted, Admission, Basis, Closing, Conflict, Error, Kept, Linked, NotAccepted, Trust,
};

use std::collections::BTreeSet;

/// Окно доверия: 10 эпох по 1 ч, миллисекунды. docs/d3/a07-network.md#n1.
pub const WINDOW: u64 = 36_000_000;
/// Допуск времени, миллисекунды.
pub const TOLERANCE: u64 = 60_000;

/// Почему точки недостаточно: docs/d3/a07-network.md#checkpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lack {
    /// Нет подтверждённого времени.
    NoTime,
    /// Старше окна доверия.
    Stale,
    /// Впереди подтверждённого времени больше чем на допуск.
    Ahead,
    /// Двух согласных операторов нет.
    FewSources,
    /// Точку назвали, но её верных байтов никто не дал.
    NoBody { number: u64 },
    /// Опрошенный источник назвал другую точку с тем же номером.
    Other { number: u64 },
    /// После спора нужна внешняя точка.
    Dispute,
}

/// Возраст отсчёта `since` или почему он не годится.
fn age(since: u64, now: u64) -> Result<u64, Lack> {
    if since > now + TOLERANCE {
        return Err(Lack::Ahead);
    }
    let age = now.saturating_sub(since);
    if age > WINDOW {
        return Err(Lack::Stale);
    }
    Ok(age)
}

/// Не меньше двух разных операторов.
fn independent<'a>(operators: impl IntoIterator<Item = &'a str>) -> bool {
    operators.into_iter().collect::<BTreeSet<_>>().len() >= 2
}
