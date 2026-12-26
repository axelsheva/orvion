//! Общие типы прогона: docs/d4/a19-verification.md#a19-2.
//! Их берут вход прогона и розыгрыш. Пределы значений проверяет тот, кто читает вход.

use types::{Amount, Code, Expiry, FormError, Label, OpId, Tick};

/// Роль с журналом.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Role {
    A,
    B,
    D,
}

/// Участник обмена: роли и отправитель K, у которого журнала нет.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Party {
    A,
    B,
    D,
    K,
}

impl Code for Role {
    fn code(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::D => "D",
        }
    }

    fn from_code(code: &str) -> Result<Self, FormError> {
        match code {
            "A" => Ok(Self::A),
            "B" => Ok(Self::B),
            "D" => Ok(Self::D),
            _ => Err(FormError::Code),
        }
    }
}

impl Code for Party {
    fn code(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::D => "D",
            Self::K => "K",
        }
    }

    fn from_code(code: &str) -> Result<Self, FormError> {
        match code {
            "A" => Ok(Self::A),
            "B" => Ok(Self::B),
            "D" => Ok(Self::D),
            "K" => Ok(Self::K),
            _ => Err(FormError::Code),
        }
    }
}

/// Операция X: строка `op`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Operation {
    pub x: OpId,
    /// Стороны перевода: A или B.
    pub from: Role,
    pub to: Role,
    pub amount: Amount,
    pub fee: Amount,
    pub fee_base: Amount,
    pub fee_limit: Amount,
    pub expiry: Expiry,
    pub replay_key: Label,
    /// Такт подачи.
    pub tick: Tick,
}

/// Судьба одного сообщения. Задержки заданы в тактах.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fate {
    pub lost: bool,
    pub delay: u64,
    /// Задержка второй копии, если копия есть. Она приходит и при потере первой.
    pub copy: Option<u64>,
}

/// Ключ сообщения: docs/d4/a19-verification.md#message-key.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MessageKey {
    pub kind: Label,
    pub from: Party,
    pub to: Party,
    pub x: OpId,
    /// Номер среди таких же отправок с начала прогона, от 1.
    pub number: u64,
}

impl MessageKey {
    /// Номер у намеренной подачи: ключа отправки она не берёт.
    pub const INJECTED: u64 = 0;
}

/// Где роль останавливается.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StopAt {
    /// Которое по счёту событие приняла работающая роль, от 1.
    Event(u64),
    /// Номер записи её журнала, от 1.
    Record(u64),
}

/// Остановка роли: docs/d4/a19-verification.md#faults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoleStop {
    pub role: Role,
    pub at: StopAt,
    /// Точка от 1 до 5.
    pub point: u8,
    /// Через сколько тактов роль вернётся.
    pub duration: u64,
}

/// Потеря кворума D с такта `from` до такта `until`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct QuorumLoss {
    pub from: Tick,
    pub until: Tick,
}
