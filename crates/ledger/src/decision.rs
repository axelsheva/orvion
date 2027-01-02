//! Решение D, срок и высоты: docs/d3/a10-ledger.md#decider и #deadline.
//! Переход только выбирает запись и сообщения: состояние меняет [`Ledger::accept`].
//! Ответ участника «вне окна» в P0 не бывает.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use types::{Height, Ids, Label, Marks, Outcome};

use crate::intake::{Settings, decider, write};
use crate::message::{FromDecider, Step, ToDecider, ToParticipant};
use crate::record::{Basis, Binding, Content, Verdict};
use crate::state::{Decider, Ledger, Stop};

/// Событие D, кроме запроса клиента: его принимает [`crate::intake::receive`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event<I: Ids = Marks> {
    /// Свидетельство, ответ о применении или вопрос об итоге.
    Message(ToDecider<I>),
    /// Подтверждена новая высота.
    Height(Height),
    /// Проверка итога X.
    Check(I::Op),
    /// Истекло местное время по X. `applied` — кто уже ответил о применении:
    /// этот набор ведущий хранит в памяти.
    Timeout {
        op_id: I::Op,
        applied: BTreeSet<Label>,
    },
    /// Перезапуск: по вызову на каждую X. Порядок X ведущий берёт из журнала.
    Restart(I::Op),
}

/// Один переход D: не больше одной записи.
pub fn step<I: Ids>(
    ledger: &Ledger<I>,
    settings: &Settings<I>,
    event: Event<I>,
) -> Result<Step<FromDecider<I>, I>, Stop> {
    match event {
        Event::Message(message) => on_message(ledger, &message),
        Event::Height(new) => on_height(ledger, settings, new),
        Event::Check(op_id) => check_result(ledger, &op_id),
        Event::Timeout { op_id, applied } => repeat(ledger, &op_id, &applied),
        // После перезапуска набор ответивших пуст.
        Event::Restart(op_id) => repeat(ledger, &op_id, &BTreeSet::new()),
    }
}

/// Сообщение участника: свидетельство, ответ о применении или вопрос об итоге.
fn on_message<I: Ids>(
    ledger: &Ledger<I>,
    message: &ToDecider<I>,
) -> Result<Step<FromDecider<I>, I>, Stop> {
    let decider = decider(ledger)?;
    let (ToDecider::Evidence {
        op_id, participant, ..
    }
    | ToDecider::Applied {
        op_id, participant, ..
    }
    | ToDecider::AskOutcome { op_id, participant }) = message;
    let binding = binding(decider, op_id)?;
    if !binding.members.as_slice().contains(participant) {
        return Err(Stop::Contradiction);
    }
    let outcome = decider.results.get(op_id).map(|(basis, _)| basis.outcome());
    let resend = |outcome| send(vec![decision(participant, op_id, outcome)]);
    match message {
        ToDecider::Evidence { verdict, .. } => {
            let key = (op_id.clone(), participant.clone());
            let counted = decider.evidence.get(&key);
            if counted.is_some_and(|(first, _)| first != verdict) {
                return Err(Stop::Contradiction);
            }
            match outcome {
                // COMMIT без свидетельства участника невозможен.
                Some(Outcome::Commit) if counted.is_none() => Err(Stop::Contradiction),
                Some(outcome) => Ok(resend(outcome)),
                None if counted.is_none() && decider.height <= deadline(binding) => {
                    Ok(write(Content::Evidence {
                        op_id: op_id.clone(),
                        participant: participant.clone(),
                        verdict: *verdict,
                        height: decider.height,
                    }))
                }
                // Повтор или свидетельство после срока.
                None => Ok(send(Vec::new())),
            }
        }
        // Пустой шаг: ведущий прекращает повтор этому участнику.
        ToDecider::Applied {
            outcome: applied, ..
        } if outcome == Some(*applied) => Ok(send(Vec::new())),
        ToDecider::Applied { .. } => Err(Stop::Contradiction),
        ToDecider::AskOutcome { .. } => Ok(match outcome {
            Some(outcome) => resend(outcome),
            None => {
                let op_id = op_id.clone();
                send(vec![to(participant, ToParticipant::Pending { op_id })])
            }
        }),
    }
}

/// Подтверждена высота. Не больше записанной — записи нет.
fn on_height<I: Ids>(
    ledger: &Ledger<I>,
    settings: &Settings<I>,
    new: Height,
) -> Result<Step<FromDecider<I>, I>, Stop> {
    let previous = decider(ledger)?.height;
    if new <= previous {
        return Ok(send(Vec::new()));
    }
    let epoch = settings.epoch;
    Ok(write(Content::Height {
        previous,
        new,
        epoch,
    }))
}

/// Проверка итога: единственный путь к записи итога. Записанный итог не меняется.
fn check_result<I: Ids>(
    ledger: &Ledger<I>,
    op_id: &I::Op,
) -> Result<Step<FromDecider<I>, I>, Stop> {
    let decider = decider(ledger)?;
    let binding = binding(decider, op_id)?;
    if decider.results.contains_key(op_id) {
        return Ok(send(Vec::new()));
    }
    let members = binding.members.as_slice();
    let verdict = |member: &Label| {
        let key = (op_id.clone(), member.clone());
        decider.evidence.get(&key).map(|(verdict, _)| *verdict)
    };
    // Отказ раньше срока: так основание единственное.
    let refused = members
        .iter()
        .find(|member| matches!(verdict(member), Some(Verdict::Refused(_))));
    let basis = if let Some(member) = refused {
        Basis::Refusal(member.clone())
    } else if members.iter().all(|member| verdict(member).is_some()) {
        Basis::Complete
    } else if decider.height > deadline(binding) {
        Basis::Deadline
    } else {
        return Ok(send(Vec::new()));
    };
    // Итог уходит всем участникам после принятия записи.
    let outcome = basis.outcome();
    let send = members
        .iter()
        .map(|member| decision(member, op_id, outcome))
        .collect();
    let record = Some(Content::Result {
        op_id: op_id.clone(),
        basis,
        height: decider.height,
    });
    Ok(Step { record, send })
}

/// Повтор по X: запрос подготовки без свидетельства или итог без ответа о применении.
fn repeat<I: Ids>(
    ledger: &Ledger<I>,
    op_id: &I::Op,
    applied: &BTreeSet<Label>,
) -> Result<Step<FromDecider<I>, I>, Stop> {
    let decider = decider(ledger)?;
    let binding = binding(decider, op_id)?;
    let members = binding.members.as_slice().iter();
    let messages = match decider.results.get(op_id) {
        None => members
            .filter(|&member| {
                let key = (op_id.clone(), member.clone());
                !decider.evidence.contains_key(&key)
            })
            .map(|member| to(member, ToParticipant::Prepare(Box::new(binding.clone()))))
            .collect(),
        Some((basis, _)) => members
            .filter(|&member| !applied.contains(member))
            .map(|member| decision(member, op_id, basis.outcome()))
            .collect(),
    };
    Ok(send(messages))
}

/// Всё, что D получает по X, требует её привязки.
fn binding<'a, I: Ids>(decider: &'a Decider<I>, op_id: &I::Op) -> Result<&'a Binding<I>, Stop> {
    decider.bindings.get(op_id).ok_or(Stop::Contradiction)
}

/// Последняя высота D, на которой принимают свидетельства по X.
fn deadline<I: Ids>(binding: &Binding<I>) -> Height {
    binding.intent.fields().expiry.height()
}

fn to<I: Ids>(participant: &Label, message: ToParticipant<I>) -> FromDecider<I> {
    let to = participant.clone();
    FromDecider::Participant { to, message }
}

fn decision<I: Ids>(participant: &Label, op_id: &I::Op, outcome: Outcome) -> FromDecider<I> {
    let op_id = op_id.clone();
    to(participant, ToParticipant::Decision { op_id, outcome })
}

/// Шаг без записи, пустой список — ожидание.
fn send<I: Ids>(send: Vec<FromDecider<I>>) -> Step<FromDecider<I>, I> {
    Step { record: None, send }
}
