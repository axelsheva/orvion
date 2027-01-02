//! Состояния узла: обе таблицы docs/d3/a07-network.md#states, строка в строку.

/// Состояние узла. Порядок — как столбцы таблиц.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Unset,
    Seeking,
    Checking,
    CatchingUp,
    Ready,
    Stopped,
}

/// Событие таблицы. Порядок — как строки.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    SameNetwork,
    OtherNetwork,
    Session,
    Foreign,
    NoVersion,
    LastPeerLost,
    Address,
    Restarted,
    Enough,
    Lacking,
    SourcesDisagree,
    Diverged,
    Restored,
    Stale,
    PartValid,
    PartWrong,
    Needed,
    PollDue,
    RegistryCaughtUp,
    OtherCaughtUp,
    Unproven,
    Silent,
    HeadNear,
    RegistryFar,
    OtherFar,
    Stalled,
    Conflict,
    OldConflict,
    UnknownVersion,
    Resumed,
}

/// Поручение вызывающему: данные события у него.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Сохранить genesis ID и адреса.
    SaveNetwork,
    AddAddresses,
    /// Отказать: для другой сети нужны отдельные данные.
    RefuseNetwork,
    /// Новая запись своего адреса.
    PublishAddress,
    SavePoint,
    /// Запросить другие источники точки.
    AskSources,
    /// Обе точки с одним номером.
    SavePoints,
    SaveBranches,
    /// Сохранить часть, обновить точку.
    SavePart,
    /// Искать пиров из другого списка.
    SeekPeers,
    /// Показать давность головы.
    ShowAge,
    /// Оба подтверждения нового противоречия.
    SaveBoth,
    /// Старое подтверждение — как свидетельство.
    SaveEvidence,
    /// После противоречия обе ветки — в архив, пару отметить разобранной.
    Archive,
}

/// Действие клетки. Всё, кроме поручений, узел исполняет сам.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Tell(Order),
    /// Закрыть сеанс с пиром события.
    Close,
    /// Исключить адрес пира события.
    Exclude,
    /// Спросить у нового пира все головы.
    AskHeads,
    /// Общий опрос уже идёт — второй не начинают.
    StartPoll,
    /// Попросить часть или спросить о ней другого. Узел делает это после каждого события.
    AskParts,
}

/// Клетка «Невозможно»: событие в этом состоянии не возникает.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Impossible {
    pub state: State,
    pub change: Change,
}

/// Новое состояние, если оно другое, и действия. `None` — «Невозможно».
type Cell = Option<(Option<State>, &'static [Deed])>;

const NO: Cell = None;
const SAME: Cell = Some((None, &[]));

const fn same(deeds: &'static [Deed]) -> Cell {
    Some((None, deeds))
}

const fn go(state: State, deeds: &'static [Deed]) -> Cell {
    Some((Some(state), deeds))
}

/// Одна клетка таблицы: новое состояние и действия.
pub fn step(state: State, change: Change) -> Result<(State, &'static [Deed]), Impossible> {
    let (next, deeds) = row(change)[state as usize].ok_or(Impossible { state, change })?;
    Ok((next.unwrap_or(state), deeds))
}

/// Столбцы: не настроен, ищет пиров, проверяет основание, догоняет, готов, остановлен.
#[rustfmt::skip]
fn row(change: Change) -> [Cell; 6] {
    use Change as C;
    use Deed::{AskHeads, AskParts, Close, Exclude, StartPoll, Tell};
    use Order as O;
    use State::{CatchingUp, Checking, Ready, Seeking, Stopped};

    const ADD: Cell = same(&[Tell(Order::AddAddresses)]);
    const REFUSE: Cell = same(&[Tell(Order::RefuseNetwork)]);
    const FOREIGN: Cell = same(&[Close, Exclude]);
    const CLOSE: Cell = same(&[Close]);
    const PUBLISH: Cell = same(&[Tell(Order::PublishAddress)]);
    const POINT: Cell = same(&[Tell(Order::SavePoint)]);
    const BRANCHES: Cell = go(Stopped, &[Tell(Order::SaveBranches)]);
    const PART: Cell = same(&[Tell(Order::SavePart)]);
    const POLL: Cell = same(&[StartPoll]);
    const PARTS: Cell = same(&[AskParts]);
    const SEEK: Cell = same(&[Tell(Order::SeekPeers)]);
    const BOTH: Cell = go(Stopped, &[Tell(Order::SaveBoth)]);
    const EVIDENCE: Cell = same(&[Tell(Order::SaveEvidence), Close]);
    match change {
        C::SameNetwork => [go(Seeking, &[Tell(O::SaveNetwork)]), ADD, ADD, ADD, ADD, ADD],
        C::OtherNetwork => [NO, REFUSE, REFUSE, REFUSE, REFUSE, REFUSE],
        C::Session => [NO, go(Checking, &[]), SAME, same(&[AskHeads]), same(&[AskHeads]), NO],
        C::Foreign => [NO, FOREIGN, FOREIGN, FOREIGN, FOREIGN, NO],
        C::NoVersion => [NO, CLOSE, CLOSE, CLOSE, CLOSE, NO],
        C::LastPeerLost => [NO, NO, go(Seeking, &[]), go(Seeking, &[]), go(Seeking, &[]), NO],
        C::Address => [SAME, PUBLISH, PUBLISH, PUBLISH, PUBLISH, SAME],
        C::Restarted => [SAME, SAME, go(Seeking, &[]), go(Seeking, &[]), go(Seeking, &[]), SAME],

        C::Enough => [NO, NO, go(CatchingUp, &[Tell(O::SavePoint), StartPoll]), POINT, POINT, NO],
        C::Lacking => [NO, NO, same(&[Tell(O::AskSources)]), NO, NO, NO],
        C::SourcesDisagree => [NO, NO, go(Stopped, &[Tell(O::SavePoints)]), NO, NO, NO],
        C::Diverged => [NO, NO, BRANCHES, BRANCHES, BRANCHES, NO],
        C::Restored => [NO, NO, SAME, BRANCHES, BRANCHES, NO],
        C::Stale => [NO, SAME, SAME, go(Checking, &[]), go(Checking, &[]), SAME],
        C::PartValid => [NO, NO, SAME, PART, PART, NO],
        C::PartWrong => [NO, NO, CLOSE, same(&[Close, AskParts]), CLOSE, NO],
        C::Needed => [NO, SAME, SAME, POLL, POLL, SAME],
        C::PollDue => [NO, NO, SAME, POLL, POLL, NO],
        C::RegistryCaughtUp => [NO, NO, NO, go(Ready, &[]), SAME, NO],
        C::OtherCaughtUp => [NO, NO, NO, SAME, SAME, NO],
        C::Unproven => [NO, NO, NO, SEEK, SEEK, NO],
        C::Silent => [NO, NO, SAME, PARTS, PARTS, NO],
        C::HeadNear => [NO, NO, NO, PARTS, PARTS, NO],
        C::RegistryFar => [NO, NO, NO, PARTS, go(CatchingUp, &[StartPoll, AskParts]), NO],
        C::OtherFar => [NO, NO, NO, PARTS, PARTS, NO],
        C::Stalled => [NO, NO, NO, SEEK, same(&[Tell(O::ShowAge), Tell(O::SeekPeers)]), NO],
        C::Conflict => [NO, NO, SAME, BOTH, BOTH, NO],
        C::OldConflict => [NO, NO, SAME, EVIDENCE, EVIDENCE, NO],
        C::UnknownVersion => [NO, NO, go(Stopped, &[Tell(O::SavePoint)]), go(Stopped, &[]), go(Stopped, &[]), NO],
        C::Resumed => [SAME, SAME, SAME, SAME, SAME, go(Seeking, &[Tell(O::Archive)])],
    }
}
