//! Перевод, у которого обе стороны и D ведёт один комитет: docs/d3/a08-consensus.md#local.
//! Всё после привязки следует из неё и состояния, поэтому цепочку считают сразу и целиком.

#[cfg(test)]
mod tests;

use std::collections::VecDeque;

use types::{Ids, Label, Marks};

use crate::participant::{check_recipient, check_sender, debit};
use crate::record::{Basis, Binding, Content, Hold, Posting};
use crate::state::{Decider, Participant, Stop};

/// Сторона X. Метка комитета у местной X одна на обе стороны.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Sender,
    Recipient,
}

/// Запись цепочки и чья она. У итога это сторона, которая отказала, а у COMMIT — отправитель.
pub type Due<I = Marks> = (Side, Content<I>);

pub(crate) fn is_local<I: Ids>(binding: &Binding<I>) -> bool {
    binding.members.as_slice().len() == 1
}

/// Записи после привязки по порядку. Свидетельство не учитывают отдельно: им служит сама подготовка.
pub(crate) fn chain<I: Ids>(
    me: &Label,
    participant: &Participant<I>,
    decider: &Decider<I>,
    binding: &Binding<I>,
) -> Result<VecDeque<Due<I>>, Stop> {
    use Side::{Recipient, Sender};
    let intent = binding.intent.fields();
    let prepare = |hold| Content::Prepare {
        binding: binding.clone(),
        hold,
    };
    let refuse = |right, reason| Content::Refuse {
        binding: binding.clone(),
        reason,
        balances: participant.balances(right),
    };
    let refusal = || Basis::Refusal(me.clone());
    let mut due = VecDeque::new();
    let (who, basis, postings) = match check_sender(participant, binding)? {
        Err(reason) => {
            due.push_back((Sender, refuse(&intent.source, reason)));
            (Sender, refusal(), [Posting::Nothing, Posting::Nothing])
        }
        Ok(held) => {
            due.push_back((Sender, prepare(Hold::Reserve(held))));
            // Права у сторон разные: подготовка отправителя ответа получателя не меняет.
            match check_recipient(participant, binding)? {
                Err(reason) => {
                    due.push_back((Recipient, refuse(&intent.recipient, reason)));
                    let postings = [Posting::Return(held), Posting::Nothing];
                    (Recipient, refusal(), postings)
                }
                Ok(credit) => {
                    due.push_back((Recipient, prepare(Hold::Credit(credit))));
                    let postings = [debit(binding, held)?, Posting::Credit(credit)];
                    (Sender, Basis::Complete, postings)
                }
            }
        }
    };
    let op_id = || binding.op_id.clone();
    let result = Content::Result {
        op_id: op_id(),
        basis,
        height: decider.height,
    };
    due.push_back((who, result));
    for (side, posting) in [Sender, Recipient].into_iter().zip(postings) {
        let op_id = op_id();
        due.push_back((side, Content::Apply { op_id, posting }));
    }
    Ok(due)
}
