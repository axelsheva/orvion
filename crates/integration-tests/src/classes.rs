//! Какие классы набора дал прогон. Правила — таблица docs/d4/a19-verification.md#set-verdict.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use ledger::record::{Basis, Content, Denial};
use simulator::event::{Event, Step};
use simulator::leader::Journals;
use simulator::model::{Operation, Party};
use types::{Code, OpId, Outcome, Reason};

/// Имена классов в порядке вывода.
pub const CLASSES: [&str; 30] = [
    "COMMIT",
    "ABORT_DEADLINE",
    "ABORT_REFUSAL",
    "COMMIT_FROM_FIRST",
    "COMMIT_TO_FIRST",
    "ABORT_FROM_FIRST",
    "ABORT_TO_FIRST",
    "CONFLICT",
    "INSUFFICIENT",
    "REPLAY",
    "EXPIRED",
    "LOST",
    "COPY",
    "STANDING",
    "QUORUM",
    "STOP_A1",
    "STOP_A2",
    "STOP_A3",
    "STOP_A4",
    "STOP_A5",
    "STOP_B1",
    "STOP_B2",
    "STOP_B3",
    "STOP_B4",
    "STOP_B5",
    "STOP_D1",
    "STOP_D2",
    "STOP_D3",
    "STOP_D4",
    "STOP_D5",
];
/// Место `STOP_A1`: дальше по пять точек у A, B и D.
const STOPS: usize = 15;

#[derive(Default)]
pub(crate) struct Seen {
    pub(crate) classes: BTreeSet<&'static str>,
    /// X, у которых уже есть APPLY.
    applied: BTreeSet<OpId>,
    /// Роли после шага с остановкой и до RESTART.
    standing: BTreeSet<Party>,
}

impl Seen {
    /// Законченный шаг и настоящие журналы после него.
    pub(crate) fn step(&mut self, ops: &[Operation], step: &Step, now: Journals<'_>) {
        let target = step.event.target();
        match step.event {
            Event::Message(..) if self.standing.contains(&target) => self.add("STANDING"),
            Event::Restart(_) => {
                self.standing.remove(&target);
            }
            Event::QuorumDown => self.add("QUORUM"),
            _ => {}
        }
        if let Some(point) = step.stop {
            self.standing.insert(target);
            self.add(CLASSES[STOPS + 5 * target as usize + point as usize]);
        }
        for sent in &step.sent {
            if sent.first.is_none() {
                self.add("LOST");
            }
            if sent.second.is_some() {
                self.add("COPY");
            }
        }
        let journal = match target {
            Party::A => now.a,
            Party::B => now.b,
            Party::D => now.d,
            Party::K => return,
        };
        // Последняя запись роли: прочитать её ещё раз на шаге без записи не вредно.
        // Журнал, который нельзя прочитать, назовёт вердикт.
        if let Some(record) = journal.accepted().unwrap_or_default().last() {
            self.record(ops, target, &record.content);
        }
    }

    fn record(&mut self, ops: &[Operation], target: Party, content: &Content) {
        match content {
            Content::Result { basis, .. } => self.add(match basis {
                Basis::Complete => "COMMIT",
                Basis::Deadline => "ABORT_DEADLINE",
                Basis::Refusal(_) => "ABORT_REFUSAL",
            }),
            Content::Refuse { reason, .. } => match reason {
                Reason::Conflict => self.add("CONFLICT"),
                Reason::Insufficient => self.add("INSUFFICIENT"),
                Reason::Replay => self.add("REPLAY"),
                Reason::Recipient | Reason::Limit => {}
            },
            Content::Deny {
                denial: Denial::Expired,
                ..
            } => self.add("EXPIRED"),
            Content::Apply { op_id, posting } if self.applied.insert(op_id.clone()) => {
                let sender = ops
                    .iter()
                    .any(|op| op.x == *op_id && op.from.code() == target.code());
                self.add(match (posting.outcome(), sender) {
                    (Outcome::Commit, true) => "COMMIT_FROM_FIRST",
                    (Outcome::Commit, false) => "COMMIT_TO_FIRST",
                    (Outcome::Abort, true) => "ABORT_FROM_FIRST",
                    (Outcome::Abort, false) => "ABORT_TO_FIRST",
                });
            }
            _ => {}
        }
    }

    fn add(&mut self, class: &'static str) {
        self.classes.insert(class);
    }
}
