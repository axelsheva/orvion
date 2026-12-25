//! Переходы и проводки участника A или B: docs/d3/a10-ledger.md#participant и #limits.
//! Переход не меняет состояние: запись предлагает и принимает ведущий, сообщения уходят после этого.
//! Окно W в P0 не пишут: docs/d4/a19-verification.md#p0-out.

#[cfg(test)]
mod tests;

use types::{Amount, AmountError, Label, OpId, Outcome, Reason};

use crate::message::{Step, ToDecider, ToParticipant};
use crate::record::{Binding, Content, Hold, Posting, Verdict};
use crate::state::{Ledger, Operation, Participant, Phase, Role, Stop};

/// Одно событие участника.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Message(ToParticipant),
    /// Истекло местное время повтора по X.
    Timeout(OpId),
    Restart,
}

/// Переход по одному событию. `Err` — остановка из таблицы, `Stop::Role` — это не участник.
pub fn step(ledger: &Ledger, event: Event) -> Result<Step<ToDecider>, Stop> {
    let Role::Participant(state) = ledger.role() else {
        return Err(Stop::Role);
    };
    let me = ledger.owner();
    match event {
        Event::Message(ToParticipant::Prepare(binding)) => prepare(me, state, *binding),
        Event::Message(ToParticipant::Decision { op_id, outcome }) => {
            decide(me, state, op_id, outcome)
        }
        Event::Message(ToParticipant::Pending { .. }) => Ok(send([])),
        Event::Timeout(op_id) => {
            let operation = state.operations.get(&op_id);
            Ok(send(
                operation.and_then(|o| repeat(me, &op_id, &o.phase, false)),
            ))
        }
        Event::Restart => {
            Ok(send(state.operations.iter().filter_map(|(op_id, o)| {
                repeat(me, op_id, &o.phase, true)
            })))
        }
    }
}

/// Шаг без записи.
fn send(messages: impl IntoIterator<Item = ToDecider>) -> Step<ToDecider> {
    Step {
        record: None,
        send: messages.into_iter().collect(),
    }
}

/// Ответ из принятой записи X.
fn answer(me: &Label, op_id: &OpId, phase: &Phase) -> ToDecider {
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
fn repeat(me: &Label, op_id: &OpId, phase: &Phase, restart: bool) -> Option<ToDecider> {
    match phase {
        Phase::Prepared(_) => Some(ToDecider::AskOutcome {
            op_id: op_id.clone(),
            participant: me.clone(),
        }),
        Phase::Applied(_) if !restart => None,
        _ => Some(answer(me, op_id, phase)),
    }
}

fn prepare(me: &Label, state: &Participant, binding: Binding) -> Result<Step<ToDecider>, Stop> {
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
            let balances = state.balances;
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
fn check(me: &Label, state: &Participant, binding: &Binding) -> Result<Result<Hold, Reason>, Stop> {
    let intent = binding.intent.fields();
    let balances = state.balances;
    if *me == intent.source {
        let due = intent.amount.checked_add(binding.fee)?;
        let key = (intent.source.clone(), intent.replay_key.clone());
        Ok(if state.keys.contains_key(&key) {
            Err(Reason::Replay)
        } else if due.compare(balances.free)?.is_le() {
            Ok(Hold::Reserve(due))
        // Всё связанное принадлежит другим X.
        } else if due
            .compare(balances.free.checked_add(balances.reserved)?)?
            .is_le()
        {
            Err(Reason::Conflict)
        } else {
            Err(Reason::Insufficient)
        })
    } else if *me == intent.recipient {
        if !state.accepts_credit {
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
            Ok(_) => Ok(Ok(Hold::Credit(intent.amount))),
            Err(AmountError::Overflow) => Ok(Err(Reason::Limit)),
            Err(error) => Err(error.into()),
        }
    } else {
        Err(Stop::Contradiction)
    }
}

/// Строки COMMIT и ABORT таблицы участников и проводки под ней.
fn decide(
    me: &Label,
    state: &Participant,
    op_id: OpId,
    outcome: Outcome,
) -> Result<Step<ToDecider>, Stop> {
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
            let binding = binding.ok_or(Stop::Contradiction)?;
            // docs/d3/a10-ledger.md#fee: сжигают половину базы с округлением вниз.
            let base = binding.fee_base;
            let burned = Amount::new(base.profile(), base.units() / 2)?;
            Posting::Debit {
                released,
                accrued: binding.fee.checked_sub(burned)?,
                burned,
            }
        }
        _ => return Err(Stop::Contradiction),
    };
    let message = answer(me, &op_id, &Phase::Applied(outcome));
    Ok(Step {
        record: Some(Content::Apply { op_id, posting }),
        send: vec![message],
    })
}
