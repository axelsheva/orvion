//! События очереди, сообщения и шаг для наблюдателя. Имена: docs/d4/a19-verification.md#trace.

use ledger::message::{ToDecider, ToParticipant};
use ledger::record::Verdict;
use ledger::state::{Reply, Stop};
use types::{
    Amount, Answer, Code, Height, Method, Number, OpId, Outcome, RecordKind, Request, Tick,
};

use crate::inject::Spoil;
use crate::medium::{self, Point};
use crate::model::{Fate, MessageKey, Party, Role};
use crate::sender::State;

/// Имена сообщений: docs/d4/a19-verification.md#trace.
pub const MESSAGES: [&str; 20] = [
    "REQUEST",
    "STATUS",
    "ASK",
    "ACCEPTED",
    "FORM",
    "AUTH",
    "STALE_MAP",
    "EXPIRED",
    "FEE_LIMIT",
    "IDEMPOTENCY_CONFLICT",
    "UNBOUND",
    "PENDING",
    "PREPARE",
    "COMMIT",
    "ABORT",
    "PREPARED",
    "REFUSED",
    "QUERY",
    "APPLIED",
    "STATE",
];

/// Имена внутренних событий.
pub const INTERNAL: [&str; 8] = [
    "SUBMIT",
    "CHECK",
    "TIMER",
    "HEIGHT",
    "RESTART",
    "QUORUM_DOWN",
    "QUORUM_UP",
    "SPOIL",
];

/// Имя ответа D на запрос. `None` — так отвечают участники.
fn answer_name(answer: Answer) -> Option<&'static str> {
    Some(match answer {
        Answer::Accepted => "ACCEPTED",
        Answer::FormRefusal => "FORM",
        Answer::AuthorizationRefusal => "AUTH",
        Answer::StaleMap => "STALE_MAP",
        Answer::Expired => "EXPIRED",
        Answer::FeeLimit => "FEE_LIMIT",
        Answer::IdempotencyConflict => "IDEMPOTENCY_CONFLICT",
        Answer::NotBound => "UNBOUND",
        Answer::Pending => "PENDING",
        Answer::Final(outcome) => outcome.code(),
        Answer::Prepared | Answer::Refused(_) | Answer::Applied(_) | Answer::NotApplied => {
            return None;
        }
    })
}

/// Ответ D на запрос по имени.
pub fn answer(name: &str) -> Option<Answer> {
    [
        Answer::Accepted,
        Answer::FormRefusal,
        Answer::AuthorizationRefusal,
        Answer::StaleMap,
        Answer::Expired,
        Answer::FeeLimit,
        Answer::IdempotencyConflict,
        Answer::NotBound,
        Answer::Pending,
        Answer::Final(Outcome::Commit),
        Answer::Final(Outcome::Abort),
    ]
    .into_iter()
    .find(|&answer| answer_name(answer) == Some(name))
}

/// Чей это запрос. Ответ на строку `request` до состояния K не доходит.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Sender,
    /// Номер строки `request`, от 1.
    Row(usize),
}

#[derive(Clone, Debug)]
pub enum Message {
    /// Запрос к D. Комиссия — на момент запроса, у статуса её не читают.
    Request {
        request: Box<Request>,
        fee: Amount,
        fee_base: Amount,
        source: Source,
    },
    /// Вопрос K о применении.
    Ask(OpId),
    /// Ответ D на запрос. `map` — действующая карта.
    Reply {
        op_id: OpId,
        reply: Reply,
        map: Number,
        source: Source,
    },
    ToParticipant(ToParticipant),
    ToDecider(ToDecider),
    /// Ответ стороны на вопрос K. `None` — «не применён».
    State {
        op_id: OpId,
        side: Role,
        applied: Option<Outcome>,
    },
}

impl Message {
    /// Вид сообщения в ключе.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Request { request, .. } => match request.key().method {
                Method::Submit => "REQUEST",
                Method::Status => "STATUS",
            },
            Self::Ask(_) => "ASK",
            Self::Reply { reply, .. } => {
                answer_name(reply.answer).expect("так отвечают участники, а не D")
            }
            Self::ToParticipant(ToParticipant::Prepare(_)) => "PREPARE",
            Self::ToParticipant(ToParticipant::Decision { outcome, .. }) => outcome.code(),
            Self::ToParticipant(ToParticipant::Pending { .. }) => "PENDING",
            Self::ToDecider(ToDecider::Evidence { verdict, .. }) => match verdict {
                Verdict::Prepared => "PREPARED",
                Verdict::Refused(_) => "REFUSED",
            },
            Self::ToDecider(ToDecider::Applied { .. }) => "APPLIED",
            Self::ToDecider(ToDecider::AskOutcome { .. }) => "QUERY",
            Self::State { .. } => "STATE",
        }
    }

    pub fn x(&self) -> &OpId {
        match self {
            Self::Request { request, .. } => request.op_id(),
            Self::ToParticipant(ToParticipant::Prepare(binding)) => &binding.op_id,
            Self::Ask(op_id)
            | Self::Reply { op_id, .. }
            | Self::State { op_id, .. }
            | Self::ToParticipant(
                ToParticipant::Decision { op_id, .. } | ToParticipant::Pending { op_id },
            )
            | Self::ToDecider(
                ToDecider::Evidence { op_id, .. }
                | ToDecider::Applied { op_id, .. }
                | ToDecider::AskOutcome { op_id, .. },
            ) => op_id,
        }
    }
}

#[derive(Clone, Debug)]
pub enum Event {
    /// K подаёт операцию.
    Submit(OpId),
    /// K отправляет строку `request` с этим номером, от 1.
    Row(usize, OpId),
    /// Копия сообщения дошла.
    Message(MessageKey, Message),
    /// Проверка итога.
    Check(OpId),
    /// Повтор роли по X.
    Timer(Party, OpId),
    Height(Height),
    /// Возврат роли: строка «Перезапуск» для каждой её X.
    Restart(Role),
    /// Начало и конец потери кворума D.
    QuorumDown,
    QuorumUp,
    /// Правка копии журнала этой роли. Роли это событие не касается.
    Spoil(Role, Spoil),
}

impl Event {
    pub fn name(&self) -> &'static str {
        match self {
            Self::Submit(_) | Self::Row(..) => "SUBMIT",
            Self::Message(_, message) => message.kind(),
            Self::Check(_) => "CHECK",
            Self::Timer(..) => "TIMER",
            Self::Height(_) => "HEIGHT",
            Self::Restart(_) => "RESTART",
            Self::QuorumDown => "QUORUM_DOWN",
            Self::QuorumUp => "QUORUM_UP",
            Self::Spoil(..) => "SPOIL",
        }
    }

    /// Намеренная подача, а не событие самого прогона.
    pub fn is_injected(&self) -> bool {
        match self {
            Self::Message(key, _) => key.number == MessageKey::INJECTED,
            Self::Spoil(..) => true,
            _ => false,
        }
    }

    /// Кто выполняет событие. K в трассе — `ENV`.
    pub fn target(&self) -> Party {
        match self {
            Self::Submit(_) | Self::Row(..) => Party::K,
            Self::Message(key, _) => key.to,
            Self::Check(_) | Self::Height(_) | Self::QuorumDown | Self::QuorumUp => Party::D,
            Self::Restart(role) | Self::Spoil(role, _) => match role {
                Role::A => Party::A,
                Role::B => Party::B,
                Role::D => Party::D,
            },
            Self::Timer(party, _) => *party,
        }
    }

    pub fn x(&self) -> Option<&OpId> {
        match self {
            Self::Submit(op_id)
            | Self::Row(_, op_id)
            | Self::Check(op_id)
            | Self::Timer(_, op_id) => Some(op_id),
            Self::Message(_, message) => Some(message.x()),
            Self::Height(_)
            | Self::Restart(_)
            | Self::QuorumDown
            | Self::QuorumUp
            | Self::Spoil(..) => None,
        }
    }
}

/// Почему роль остановилась.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Halt {
    /// Клетка «Остановка» или невозможная запись.
    Ledger(Stop),
    Medium(medium::Error),
    /// K. Журнала у неё нет, поэтому здесь её состояние.
    Sender(State),
}

impl From<Stop> for Halt {
    fn from(stop: Stop) -> Self {
        Self::Ledger(stop)
    }
}

impl From<medium::Error> for Halt {
    fn from(error: medium::Error) -> Self {
        Self::Medium(error)
    }
}

/// Одна отправка. `fate` — решение по ключу. `None` — эта копия не придёт: потеряна или канал закрыт.
#[derive(Clone, Debug)]
pub struct Sent {
    pub key: MessageKey,
    pub message: Message,
    pub fate: Fate,
    pub first: Option<Tick>,
    pub second: Option<Tick>,
}

/// Законченная работа роли по одному событию. Памяти ролей здесь нет.
#[derive(Clone, Debug)]
pub struct Step {
    /// Номер шага, от 1.
    pub number: u64,
    pub tick: Tick,
    /// Номер постановки.
    pub order: u64,
    /// Шаг, который поставил событие. `None` — вход.
    pub cause: Option<u64>,
    pub event: Event,
    /// Принятая в этом шаге запись, также при остановке в точках 4 и 5.
    pub record: Option<RecordKind>,
    /// Плановая остановка роли из `fault`. Это не нарушение.
    pub stop: Option<Point>,
    /// Клетка «Остановка» или ошибка носителя. Роль — [`Event::target`].
    pub halt: Option<Halt>,
    /// В порядке постановки.
    pub sent: Vec<Sent>,
}
