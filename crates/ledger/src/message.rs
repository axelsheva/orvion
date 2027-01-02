//! Сообщения между D и участниками и результат одного события: docs/d3/a10-ledger.md#a10-2.
//! Имена в трассе и доставку знает `simulator`, здесь только содержание.

use types::{Ids, Label, Marks, Number, Outcome};

use crate::record::{Binding, Content, Verdict};
use crate::state::Reply;

/// Сообщение D участнику.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToParticipant<I: Ids = Marks> {
    /// Запрос подготовки.
    Prepare(Box<Binding<I>>),
    /// Итог X.
    Decision { op_id: I::Op, outcome: Outcome },
    /// Итога ещё нет: ответ на вопрос участника.
    Pending { op_id: I::Op },
}

/// Что отправляет D.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FromDecider<I: Ids = Marks> {
    Participant {
        to: Label,
        message: ToParticipant<I>,
    },
    /// Ответ клиенту без новой записи. Ответ с записью даёт `Ledger::accept`.
    Reply(Reply),
    /// STALE_MAP с номером действующей карты.
    StaleMap { map: Number },
}

/// Сообщение участника D. Участник назван явно: по нему D ведёт учёт.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ToDecider<I: Ids = Marks> {
    /// PREPARED или отказ.
    Evidence {
        op_id: I::Op,
        participant: Label,
        verdict: Verdict,
    },
    /// Итог применён.
    Applied {
        op_id: I::Op,
        participant: Label,
        outcome: Outcome,
    },
    /// Запрос итога.
    AskOutcome { op_id: I::Op, participant: Label },
}

/// Что даёт одно событие: не больше одной записи и сообщения `M`.
/// Если запись есть, сообщения отправляют только после её принятия.
/// Пустой шаг — ожидание или «прекратить повтор». Остановку переход возвращает как `Err(Stop)`
/// и сам её не помнит: после неё ведущий больше не вызывает переходы этой роли.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Step<M, I: Ids = Marks> {
    pub record: Option<Content<I>>,
    pub send: Vec<M>,
}
