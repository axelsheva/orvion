//! Запись журнала и содержание десяти видов: docs/d2/records.md#kinds. WINDOW в P0 нет.

use types::{
    Amount, Expiry, Height, Ids, Intent, JournalLine, Label, List, Marks, Number, Outcome, Reason,
    RecordKind, RequestKey, Seq, Version,
};

use crate::state::Stop;

/// Запись одного перехода. Владелец, номер и предшественник явные: их проверяет свёртка.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record<I: Ids = Marks> {
    pub owner: Label,
    pub seq: Seq,
    pub prev: Number,
    pub content: Content<I>,
}

impl<I: Ids> Record<I> {
    /// Заголовок из строки журнала и содержание по её ссылке.
    /// Неизвестный вид читать нечем, поэтому ошибка чтения становится остановкой роли.
    pub fn read(line: &str, content: Content<I>) -> Result<Self, Stop> {
        let header = JournalLine::read(line).map_err(Stop::Form)?;
        if header.record_kind != content.kind() {
            return Err(Stop::Contradiction);
        }
        Ok(Self {
            owner: header.owner,
            seq: header.seq,
            prev: header.seq.prev(),
            content,
        })
    }
}

/// Привязка X с комиссией. Срок, сумма, права и `replay_key` лежат в намерении.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding<I: Ids = Marks> {
    pub op_id: I::Op,
    pub intent: Intent<I>,
    pub rules_v: Version,
    pub epoch: Number,
    pub bound_map: Number,
    pub members: List<Label>,
    pub decider: Label,
    pub fee: Amount,
    pub fee_base: Amount,
}

/// Остатки участника: docs/d3/a10-ledger.md#balances. Заказа и залога в P0 нет.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Balances {
    pub free: Amount,
    pub reserved: Amount,
    /// Не остаток: нужен только для проверки предела.
    pub pending_credit: Amount,
    pub accrued_fee: Amount,
    /// Не остаток, а счётчик.
    pub burned: Amount,
}

/// Что связывает подготовка.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// У отправителя: m + f из свободного остатка.
    Reserve(Amount),
    /// У получателя: ожидаемое зачисление m.
    Credit(Amount),
}

/// Проводка применения: docs/d3/a10-ledger.md#participant. Свёртка берёт числа отсюда и не вычисляет их.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Posting {
    /// COMMIT у отправителя.
    Debit {
        released: Amount,
        accrued: Amount,
        burned: Amount,
    },
    /// COMMIT у получателя.
    Credit(Amount),
    /// ABORT у отправителя после подготовки.
    Return(Amount),
    /// ABORT у получателя после подготовки.
    Cancel(Amount),
    /// ABORT без подготовки или после отказа.
    Nothing,
}

impl Posting {
    pub fn outcome(self) -> Outcome {
        match self {
            Self::Debit { .. } | Self::Credit(_) => Outcome::Commit,
            Self::Return(_) | Self::Cancel(_) | Self::Nothing => Outcome::Abort,
        }
    }
}

/// Ответ стороны, который учитывает D. Для отказа `types::Evidence` не годится: в нём только PREPARED.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Prepared,
    Refused(Reason),
}

/// Основание итога. Итог следует из основания, поэтому разойтись они не могут.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Basis {
    /// Набор PREPARED полон.
    Complete,
    /// Учтён отказ названного участника.
    Refusal(Label),
    /// Набор неполон, срок прошёл.
    Deadline,
}

impl Basis {
    pub fn outcome(&self) -> Outcome {
        match self {
            Self::Complete => Outcome::Commit,
            Self::Refusal(_) | Self::Deadline => Outcome::Abort,
        }
    }
}

/// Причина отказа приёма.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denial {
    Expired,
    FeeLimit,
}

/// Результат чтения статуса.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Pending,
    Final(Outcome),
    NotBound,
}

/// Содержание записи по `payload_ref`. Участник записей PREPARE, REFUSE и APPLY — их владелец.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Content<I: Ids = Marks> {
    Bind {
        key: RequestKey<I>,
        binding: Binding<I>,
    },
    Link {
        key: RequestKey<I>,
        op_id: I::Op,
        intent: Intent<I>,
    },
    Deny {
        key: RequestKey<I>,
        op_id: I::Op,
        intent: Intent<I>,
        height: Height,
        fee: Amount,
        denial: Denial,
    },
    Read {
        key: RequestKey<I>,
        op_id: I::Op,
        expiry: Expiry,
        /// Позиция прочитанного префикса D.
        position: Number,
        /// Высота D на этой позиции.
        height: Height,
        status: Status,
    },
    Evidence {
        op_id: I::Op,
        participant: Label,
        verdict: Verdict,
        /// Высота D при принятии.
        height: Height,
    },
    Height {
        previous: Height,
        new: Height,
        /// Контекст полномочий D.
        epoch: Number,
    },
    Result {
        op_id: I::Op,
        basis: Basis,
        height: Height,
    },
    Prepare {
        binding: Binding<I>,
        hold: Hold,
    },
    Refuse {
        binding: Binding<I>,
        reason: Reason,
        /// Неизменённые остатки.
        balances: Balances,
    },
    Apply {
        op_id: I::Op,
        posting: Posting,
    },
}

impl<I: Ids> Content<I> {
    pub fn kind(&self) -> RecordKind {
        match self {
            Self::Bind { .. } => RecordKind::Bind,
            Self::Link { .. } => RecordKind::Link,
            Self::Deny { .. } => RecordKind::Deny,
            Self::Read { .. } => RecordKind::Read,
            Self::Evidence { .. } => RecordKind::Evidence,
            Self::Height { .. } => RecordKind::Height,
            Self::Result { .. } => RecordKind::Result,
            Self::Prepare { .. } => RecordKind::Prepare,
            Self::Refuse { .. } => RecordKind::Refuse,
            Self::Apply { .. } => RecordKind::Apply,
        }
    }
}
