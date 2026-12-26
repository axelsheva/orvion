//! Тело намеренной подачи: docs/d4/a19-verification.md#cells.

use ledger::message::{ToDecider, ToParticipant};
use ledger::record::{Binding, Verdict};
use ledger::state::Reply;
use types::{Amount, Answer, Code, Height, Label, Number, OpId, Outcome, Profile, Reason};

use crate::event::{Event, Message, Source, answer};
use crate::input::{Inject, Refusal, bounded, code, label, positive, side};
use crate::model::{MessageKey, Party};

/// Правка копии журнала, которую видит наблюдатель.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Spoil {
    /// Номер удалённой записи, от 1.
    Drop(u64),
    /// Лишний итог у D.
    Result(OpId, Outcome),
    /// Лишний отказ у A или B.
    Refuse(OpId, Reason),
}

const BODY: &str = "body";

/// Событие из строки `inject`. `binding` — привязка операции с другой суммой, `map` — действующая карта.
pub(crate) fn read(
    inject: &Inject,
    profile: Profile,
    map: Number,
    binding: impl Fn(&OpId, Amount) -> Option<Binding>,
) -> Result<Event, Refusal> {
    let wrong = || Refusal::Value(BODY);
    let to = inject.to;
    let parts: Vec<_> = inject.body.split(':').collect();
    let spoil = match (to, &parts[..]) {
        (_, ["DROP", number]) => Some(Spoil::Drop(positive(number, BODY)?)),
        (Party::D, ["ADD", "RESULT", x, outcome]) => {
            Some(Spoil::Result(OpId(label(x, BODY)?), code(outcome, BODY)?))
        }
        (Party::A | Party::B, ["ADD", "REFUSE", x, reason]) => {
            Some(Spoil::Refuse(OpId(label(x, BODY)?), code(reason, BODY)?))
        }
        _ => None,
    };
    if let Some(spoil) = spoil {
        // Журнала у K нет.
        return Ok(Event::Spoil(code(to.code(), BODY)?, spoil));
    }

    let [kind, from, x, rest @ ..] = &parts[..] else {
        return Err(wrong());
    };
    let op_id = OpId(label(x, BODY)?);
    let message = if to == Party::D {
        let participant: Label = label(side(from, BODY)?.code(), BODY)?;
        let x = op_id.clone();
        Message::ToDecider(match (*kind, rest) {
            ("PREPARED", []) => ToDecider::Evidence {
                op_id: x,
                participant,
                verdict: Verdict::Prepared,
            },
            ("REFUSED", [reason]) => ToDecider::Evidence {
                op_id: x,
                participant,
                verdict: Verdict::Refused(code(reason, BODY)?),
            },
            ("APPLIED", [outcome]) => ToDecider::Applied {
                op_id: x,
                participant,
                outcome: code(outcome, BODY)?,
            },
            ("QUERY", []) => ToDecider::AskOutcome {
                op_id: x,
                participant,
            },
            _ => return Err(wrong()),
        })
    } else if *from != Party::D.code() {
        return Err(wrong());
    } else if to == Party::K {
        let answer = answer(kind).ok_or_else(wrong)?;
        let read = match (answer, rest) {
            // Позицию K не читает.
            (Answer::NotBound, [height]) => {
                Some((bounded("0", BODY)?, Height(bounded(height, BODY)?)))
            }
            (Answer::NotBound, _) => return Err(wrong()),
            (_, []) => None,
            _ => return Err(wrong()),
        };
        Message::Reply {
            op_id: op_id.clone(),
            reply: Reply { answer, read },
            map,
            source: Source::Sender,
        }
    } else {
        Message::ToParticipant(match (*kind, rest) {
            ("PREPARE", [amount]) => {
                let amount = Amount::new(profile, positive(amount, BODY)?).map_err(|_| wrong())?;
                ToParticipant::Prepare(Box::new(binding(&op_id, amount).ok_or_else(wrong)?))
            }
            ("COMMIT" | "ABORT", []) => ToParticipant::Decision {
                op_id: op_id.clone(),
                outcome: code(kind, BODY)?,
            },
            ("PENDING", []) => ToParticipant::Pending {
                op_id: op_id.clone(),
            },
            _ => return Err(wrong()),
        })
    };
    let key = MessageKey {
        kind: label(message.kind(), BODY)?,
        from: code(from, BODY)?,
        to,
        x: op_id,
        number: MessageKey::INJECTED,
    };
    Ok(Event::Message(key, message))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fates::Mode;
    use crate::input::Input;
    use crate::leader::Leader;

    /// Событие, которое ведущий поставил из строки `inject`.
    fn fed(to: &str, body: &str) -> Option<Event> {
        let text = format!(
            "trace_v=1 scenario=T profile=M3 queue=Y1 seed=-\nstart A=10000 B=700 h=40 nocredit=-\nheight none\nop X=X1 from=A to=B m=2500 fee=14 fee_base=11 fee_limit=14 T=50 replay_key=K1 tick=0\ninject tick=0 to={to} body={body}\nexpect closed=ALL\nlimit steps=9 ticks=9\n"
        );
        let mut leader = Leader::new(&Input::read(&text).unwrap(), Mode::Replay).ok()?;
        let mut found = None;
        leader
            .run(|step, _| {
                if step.event.is_injected() {
                    found = Some(step.event.clone());
                }
                std::ops::ControlFlow::Continue(())
            })
            .unwrap();
        Some(found.expect("подача вышла из очереди"))
    }

    fn x1() -> OpId {
        OpId(Label::new("X1").unwrap())
    }

    #[test]
    fn every_message_body_is_read() {
        let a = || Label::new("A").unwrap();
        let to_decider = [
            (
                "PREPARED:A:X1",
                ToDecider::Evidence {
                    op_id: x1(),
                    participant: a(),
                    verdict: Verdict::Prepared,
                },
            ),
            (
                "REFUSED:A:X1:LIMIT",
                ToDecider::Evidence {
                    op_id: x1(),
                    participant: a(),
                    verdict: Verdict::Refused(Reason::Limit),
                },
            ),
            (
                "APPLIED:A:X1:ABORT",
                ToDecider::Applied {
                    op_id: x1(),
                    participant: a(),
                    outcome: Outcome::Abort,
                },
            ),
            (
                "QUERY:A:X1",
                ToDecider::AskOutcome {
                    op_id: x1(),
                    participant: a(),
                },
            ),
        ];
        let named = |event: &Event, from: Party, to: Party, body: &str| {
            let Event::Message(key, message) = event else {
                panic!("{event:?}");
            };
            let (kind, _) = body.split_once(':').unwrap();
            assert_eq!((key.kind.as_str(), event.name()), (kind, kind));
            let place = (key.from, key.to, key.x.clone(), key.number);
            assert_eq!(place, (from, to, x1(), MessageKey::INJECTED));
            message.clone()
        };
        for (body, wanted) in to_decider {
            let event = fed("D", body).unwrap();
            let message = named(&event, Party::A, Party::D, body);
            assert!(matches!(message, Message::ToDecider(got) if got == wanted));
        }
        for (role, to) in [("A", Party::A), ("B", Party::B)] {
            let decision = |outcome| ToParticipant::Decision {
                op_id: x1(),
                outcome,
            };
            for (body, wanted) in [
                ("COMMIT:D:X1", decision(Outcome::Commit)),
                ("ABORT:D:X1", decision(Outcome::Abort)),
                ("PENDING:D:X1", ToParticipant::Pending { op_id: x1() }),
            ] {
                let message = named(&fed(role, body).unwrap(), Party::D, to, body);
                assert!(matches!(message, Message::ToParticipant(got) if got == wanted));
            }
            let body = "PREPARE:D:X1:26";
            let message = named(&fed(role, body).unwrap(), Party::D, to, body);
            let Message::ToParticipant(ToParticipant::Prepare(binding)) = message else {
                panic!("{message:?}");
            };
            let fees = [binding.fee, binding.fee_base].map(|fee| fee.units());
            assert_eq!(binding.intent.fields().amount.units(), 26);
            assert_eq!((binding.op_id, fees), (x1(), [14, 11]));
        }
        // Высота есть только у «X не привязана», карта — действующая.
        let mut names = Vec::new();
        for name in crate::event::MESSAGES {
            let Some(wanted) = answer(name) else { continue };
            let height = if wanted == Answer::NotBound {
                ":60"
            } else {
                ""
            };
            let body = format!("{name}:D:X1{height}");
            let message = named(&fed("K", &body).unwrap(), Party::D, Party::K, &body);
            let Message::Reply {
                reply, map, source, ..
            } = message
            else {
                panic!("{message:?}");
            };
            let read = reply.read.map(|(_, height)| height.0.get());
            let due = (wanted == Answer::NotBound).then_some(60);
            assert_eq!((reply.answer, read, map.get()), (wanted, due, 5));
            assert_eq!(source, Source::Sender);
            names.push(name);
        }
        assert_eq!(names.len(), 11);
    }

    #[test]
    fn every_edit_body_is_read() {
        use crate::model::Role;
        for (to, body, role, wanted) in [
            ("A", "DROP:1", Role::A, Spoil::Drop(1)),
            ("B", "DROP:20", Role::B, Spoil::Drop(20)),
            ("D", "DROP:3", Role::D, Spoil::Drop(3)),
            (
                "D",
                "ADD:RESULT:X1:COMMIT",
                Role::D,
                Spoil::Result(x1(), Outcome::Commit),
            ),
            (
                "D",
                "ADD:RESULT:X1:ABORT",
                Role::D,
                Spoil::Result(x1(), Outcome::Abort),
            ),
            (
                "A",
                "ADD:REFUSE:X1:REPLAY",
                Role::A,
                Spoil::Refuse(x1(), Reason::Replay),
            ),
            (
                "B",
                "ADD:REFUSE:X1:LIMIT",
                Role::B,
                Spoil::Refuse(x1(), Reason::Limit),
            ),
        ] {
            let event = fed(to, body).unwrap();
            assert_eq!((event.name(), event.x()), ("SPOIL", None));
            let Event::Spoil(target, spoil) = event else {
                panic!("{body}");
            };
            assert_eq!((target, spoil), (role, wanted), "{to} {body}");
        }
    }

    #[test]
    fn a_body_of_another_form_is_refused() {
        for (to, bodies) in [
            (
                "D",
                &[
                    "PREPARED",
                    "PREPARED:A",
                    "PREPARED:D:X1",
                    "PREPARED:K:X1",
                    "PREPARED:A:x1",
                    "PREPARED:A:X1:1",
                    "REFUSED:A:X1",
                    "REFUSED:A:X1:LATE",
                    "APPLIED:A:X1",
                    "APPLIED:A:X1:NONE",
                    "QUERY:A:X1:1",
                    "COMMIT:D:X1",
                    "STATUS:K:X1",
                    "DROP",
                    "DROP:0",
                    "DROP:01",
                    "DROP:1:2",
                    "DROP:A",
                    "ADD:RESULT:X1",
                    "ADD:RESULT:X1:LIMIT",
                    "ADD:REFUSE:X1:LIMIT",
                    "ADD:APPLY:X1:COMMIT",
                ][..],
            ),
            (
                "A",
                &[
                    "COMMIT",
                    "COMMIT:B:X1",
                    "COMMIT:K:X1",
                    "COMMIT:D:X1:1",
                    "ABORT:D:X1:1",
                    "PENDING:D:X1:1",
                    "PREPARE:D:X1",
                    "PREPARE:D:X1:0",
                    "PREPARE:D:X1:05",
                    "PREPARE:D:X2:25",
                    "PREPARE:D:X1:1:1",
                    "PREPARED:A:X1",
                    "ACCEPTED:D:X1",
                    "ADD:RESULT:X1:COMMIT",
                    "ADD:REFUSE:X1",
                    "ADD:REFUSE:X1:COMMIT",
                ],
            ),
            (
                "K",
                &[
                    "ACCEPTED:A:X1",
                    "ACCEPTED:D:X1:1",
                    "ACCEPTED:D:X2",
                    "UNBOUND:D:X1",
                    "UNBOUND:D:X1:1:1",
                    "UNBOUND:D:X1:H",
                    "STATE:A:X1",
                    "PREPARED:D:X1",
                    "DROP:1",
                    "ADD:RESULT:X1:COMMIT",
                    "ADD:REFUSE:X1:LIMIT",
                ],
            ),
        ] {
            for body in bodies {
                assert!(fed(to, body).is_none(), "{to} {body}");
            }
        }
    }
}
