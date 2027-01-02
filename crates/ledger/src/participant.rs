//! Переходы и проводки участника A или B: docs/d3/a10-ledger.md#participant и #limits.
//! Переход не меняет состояние: запись предлагает и принимает ведущий, сообщения уходят после этого.
//! Окно W в P0 не пишут: docs/d4/a19-verification.md#p0-out.

#[cfg(test)]
mod tests;

use types::{Amount, AmountError, Ids, Label, Marks, Outcome, Reason};

use crate::message::{Step, ToDecider, ToParticipant};
use crate::record::{Binding, Content, Hold, Posting, Verdict};
use crate::state::{Ledger, Operation, Participant, Phase, Stop};

/// Одно событие участника.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event<I: Ids = Marks> {
    Message(ToParticipant<I>),
    /// Истекло местное время повтора по X.
    Timeout(I::Op),
    /// Строка «Перезапуск» для X. Порядок X задаёт ведущий по журналу: в состоянии его нет.
    Restart(I::Op),
}

/// Переход по одному событию. `Err` — остановка из таблицы, `Stop::Role` — это не участник.
pub fn step<I: Ids>(ledger: &Ledger<I>, event: Event<I>) -> Result<Step<ToDecider<I>, I>, Stop> {
    let state = ledger.rights()?;
    let me = ledger.owner();
    match event {
        Event::Message(ToParticipant::Prepare(binding)) => prepare(me, state, *binding),
        Event::Message(ToParticipant::Decision { op_id, outcome }) => {
            decide(me, state, op_id, outcome)
        }
        Event::Message(ToParticipant::Pending { .. }) => Ok(send([])),
        Event::Timeout(op_id) => Ok(send(repeat(me, state, &op_id, false))),
        Event::Restart(op_id) => Ok(send(repeat(me, state, &op_id, true))),
    }
}

/// Шаг без записи.
fn send<I: Ids>(messages: impl IntoIterator<Item = ToDecider<I>>) -> Step<ToDecider<I>, I> {
    Step {
        record: None,
        send: messages.into_iter().collect(),
    }
}

/// Ответ из принятой записи X.
fn answer<I: Ids>(me: &Label, op_id: &I::Op, phase: &Phase) -> ToDecider<I> {
    let (op_id, participant) = (op_id.clone(), me.clone());
    let verdict = match phase {
        Phase::Prepared(_) => Verdict::Prepared,
        Phase::Refused(reason) => Verdict::Refused(*reason),
        &Phase::Applied(outcome) => {
            return ToDecider::Applied {
                op_id,
                participant,
                outcome,
            };
        }
    };
    ToDecider::Evidence {
        op_id,
        participant,
        verdict,
    }
}

/// Строки «Истекло местное время» и «Перезапуск»: применённую X повторяют только после перезапуска.
fn repeat<I: Ids>(
    me: &Label,
    state: &Participant<I>,
    op_id: &I::Op,
    restart: bool,
) -> Option<ToDecider<I>> {
    let phase = &state.operations.get(op_id)?.phase;
    match phase {
        Phase::Prepared(_) => Some(ToDecider::AskOutcome {
            op_id: op_id.clone(),
            participant: me.clone(),
        }),
        Phase::Applied(_) if !restart => None,
        _ => Some(answer(me, op_id, phase)),
    }
}

fn prepare<I: Ids>(
    me: &Label,
    state: &Participant<I>,
    binding: Binding<I>,
) -> Result<Step<ToDecider<I>, I>, Stop> {
    let op_id = binding.op_id.clone();
    if let Some(Operation {
        binding: saved,
        phase,
    }) = state.operations.get(&op_id)
    {
        // После ABORT без подготовки привязки нет, сравнивать не с чем.
        if saved.as_ref().is_some_and(|saved| *saved != binding) {
            return Err(Stop::Contradiction);
        }
        return Ok(send([answer(me, &op_id, phase)]));
    }
    let (content, phase) = match check(me, state, &binding)? {
        Ok(hold) => (Content::Prepare { binding, hold }, Phase::Prepared(hold)),
        Err(reason) => {
            let right = state.own(me, binding.intent.fields());
            let balances = state.balances(right.ok_or(Stop::Contradiction)?);
            let content = Content::Refuse {
                binding,
                reason,
                balances,
            };
            (content, Phase::Refused(reason))
        }
    };
    Ok(Step {
        record: Some(content),
        send: vec![answer(me, &op_id, &phase)],
    })
}

/// Проверки до подготовки сверху вниз: docs/d3/a10-ledger.md#limits. X здесь ещё без записей.
fn check<I: Ids>(
    me: &Label,
    state: &Participant<I>,
    binding: &Binding<I>,
) -> Result<Result<Hold, Reason>, Stop> {
    let intent = binding.intent.fields();
    // Сторону даёт карта: в X участвует только право своего комитета.
    let own = state.own(me, intent).ok_or(Stop::Contradiction)?;
    Ok(if *own == intent.source {
        check_sender(state, binding)?.map(Hold::Reserve)
    } else {
        check_recipient(state, binding)?.map(Hold::Credit)
    })
}

/// Строки A: сколько связать или причина отказа.
pub(crate) fn check_sender<I: Ids>(
    state: &Participant<I>,
    binding: &Binding<I>,
) -> Result<Result<Amount, Reason>, Stop> {
    let intent = binding.intent.fields();
    let balances = state.balances(&intent.source);
    let due = intent.amount.checked_add(binding.fee)?;
    let key = (intent.source.clone(), intent.replay_key.clone());
    Ok(if state.keys.contains_key(&key) {
        Err(Reason::Replay)
    } else if due.compare(balances.free)?.is_le() {
        Ok(due)
    // Всё связанное принадлежит другим X.
    } else if due
        .compare(balances.free.checked_add(balances.reserved)?)?
        .is_le()
    {
        Err(Reason::Conflict)
    } else {
        Err(Reason::Insufficient)
    })
}

/// Строки B: сколько зачислят или причина отказа.
pub(crate) fn check_recipient<I: Ids>(
    state: &Participant<I>,
    binding: &Binding<I>,
) -> Result<Result<Amount, Reason>, Stop> {
    let intent = binding.intent.fields();
    let balances = state.balances(&intent.recipient);
    if !state.accepts_credit(&intent.recipient) {
        return Ok(Err(Reason::Recipient));
    }
    let total = [
        balances.reserved,
        balances.accrued_fee,
        balances.pending_credit,
        intent.amount,
    ]
    .into_iter()
    .try_fold(balances.free, Amount::checked_add);
    match total {
        Ok(_) => Ok(Ok(intent.amount)),
        Err(AmountError::Overflow) => Ok(Err(Reason::Limit)),
        Err(error) => Err(error.into()),
    }
}

/// Проводка COMMIT у отправителя.
pub(crate) fn debit<I: Ids>(binding: &Binding<I>, released: Amount) -> Result<Posting, Stop> {
    // docs/d3/a10-ledger.md#fee: сжигают половину базы с округлением вниз.
    let base = binding.fee_base;
    let burned = Amount::new(base.profile(), base.units() / 2)?;
    Ok(Posting::Debit {
        released,
        accrued: binding.fee.checked_sub(burned)?,
        burned,
    })
}

/// Строки COMMIT и ABORT таблицы участников и проводки под ней.
fn decide<I: Ids>(
    me: &Label,
    state: &Participant<I>,
    op_id: I::Op,
    outcome: Outcome,
) -> Result<Step<ToDecider<I>, I>, Stop> {
    let operation = state.operations.get(&op_id);
    let posting = match (outcome, operation.map(|o| &o.phase)) {
        (_, Some(phase @ Phase::Applied(done))) if *done == outcome => {
            return Ok(send([answer(me, &op_id, phase)]));
        }
        (Outcome::Abort, None | Some(Phase::Refused(_))) => Posting::Nothing,
        (Outcome::Abort, Some(&Phase::Prepared(Hold::Reserve(held)))) => Posting::Return(held),
        (Outcome::Abort, Some(&Phase::Prepared(Hold::Credit(held)))) => Posting::Cancel(held),
        (Outcome::Commit, Some(&Phase::Prepared(Hold::Credit(held)))) => Posting::Credit(held),
        (Outcome::Commit, Some(&Phase::Prepared(Hold::Reserve(released)))) => {
            let binding = operation.and_then(|o| o.binding.as_ref());
            debit(binding.ok_or(Stop::Contradiction)?, released)?
        }
        _ => return Err(Stop::Contradiction),
    };
    let message = answer(me, &op_id, &Phase::Applied(outcome));
    Ok(Step {
        record: Some(Content::Apply { op_id, posting }),
        send: vec![message],
    })
}
