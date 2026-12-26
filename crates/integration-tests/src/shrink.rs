//! Минимальная трасса: docs/d4/a19-verification.md#shrink.
//! Прогон даёт вызывающий: у верной модели сбоя из Z09 нет, и тест подставляет его таблицей.

use simulator::fates::DEFAULT;
use simulator::input::{Expect, ExtraRequest, Fault, Input};

use crate::verdict::Failure;

pub struct Minimal {
    pub input: Input,
    /// Вместе с отменёнными без прогона.
    pub attempts: u64,
    pub successes: u64,
}

/// Сокращает вход, пока сбой тот же. `failure` проводит прогон. `None` — сбоя нет.
pub fn minimal(input: &Input, failure: impl Fn(&Input) -> Option<Failure>) -> Option<Minimal> {
    let wanted = failure(input)?;
    let mut input = input.clone();
    // Без такой строки повтор даёт ту же судьбу.
    input.decisions.retain(|(_, fate)| *fate != DEFAULT);
    let (mut attempts, mut successes) = (0, 0);
    loop {
        let next = shorter(&input, &wanted).find(|attempt| {
            attempts += 1;
            Input::read(&attempt.to_text()).is_ok() && failure(attempt).as_ref() == Some(&wanted)
        });
        let Some(next) = next else {
            return Some(Minimal {
                input,
                attempts,
                successes,
            });
        };
        input = next;
        successes += 1;
    }
}

/// Входы без одного элемента, в порядке попыток.
fn shorter<'a>(input: &'a Input, wanted: &'a Failure) -> impl Iterator<Item = Input> + 'a {
    let ops = (0..input.ops.len()).rev();
    let ops = ops.filter(|place| may_go(input, wanted, *place));
    let ops = ops.map(|place| without_op(input, place));

    let requests =
        (0..input.requests.len()).map(|gone| without_requests(input, |place, _| place == gone));

    let kinds: [fn(&Fault) -> bool; 3] = [
        |fault| matches!(fault, Fault::Stop(_)),
        |fault| matches!(fault, Fault::Quorum(_)),
        |fault| matches!(fault, Fault::Channel { .. }),
    ];
    let faults = kinds.into_iter().flat_map(move |is_kind| {
        let places = 0..input.faults.len();
        places.filter(move |place| is_kind(&input.faults[*place]))
    });
    let faults = faults.map(|place| {
        let mut input = input.clone();
        input.faults.remove(place);
        input
    });

    let decisions = (0..input.decisions.len()).map(|place| {
        let mut input = input.clone();
        input.decisions.remove(place);
        input
    });
    ops.chain(requests).chain(faults).chain(decisions)
}

/// Остатки и число записей в `expect … result=` другой X посчитаны вместе с этой операцией.
fn may_go(input: &Input, wanted: &Failure, place: usize) -> bool {
    let gone = &input.ops[place].x;
    let is_other = |expect: &Expect| matches!(expect, Expect::Result { x, .. } if x != gone);
    let is_counted = matches!(wanted, Failure::Fact { .. }) && input.expects.iter().any(is_other);
    input.ops.len() > 1 && !is_counted
}

fn without_op(input: &Input, place: usize) -> Input {
    let gone = &input.ops[place].x;
    let mut input = without_requests(input, |_, request| request.x == *gone);
    let gone = input.ops.remove(place).x;
    input.decisions.retain(|(key, _)| key.x != gone);
    input.expects.retain(|expect| match expect {
        Expect::Result { x, .. } | Expect::OpReply { x, .. } => *x != gone,
        _ => true,
    });
    input
}

/// Убирает строки `request` и ответы на них. Номера остальных сдвигает.
fn without_requests(input: &Input, is_gone: impl Fn(usize, &ExtraRequest) -> bool) -> Input {
    let gone: Vec<_> = (0..)
        .zip(&input.requests)
        .map(|(place, request)| is_gone(place, request))
        .collect();
    let mut input = input.clone();
    let mut goes = gone.iter();
    input.requests.retain(|_| goes.next() == Some(&false));
    input.expects.retain_mut(|expect| {
        let Expect::RequestReply { request, .. } = expect else {
            return true;
        };
        let place = *request - 1;
        *request -= gone[..place].iter().filter(|gone| **gone).count();
        !gone[place]
    });
    input
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use simulator::model::Party;
    use types::RecordKind;

    use super::*;
    use crate::observer::Check;

    const HEAD: &str = "trace_v=1 scenario=T profile=M1 queue=Y1 seed=-\nstart A=100 B=7 h=40 nocredit=-\nheight none\n";
    const X1: &str =
        "op X=X1 from=A to=B m=25 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n";
    const X2: &str =
        "op X=X2 from=B to=A m=3 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=2\n";
    const ASK1: &str =
        "request tick=6 method=STATUS key=S1 X=X1 m=- map=1 auth=1 fee=- fee_base=-\n";
    const ASK2: &str =
        "request tick=7 method=STATUS key=S2 X=X2 m=- map=1 auth=1 fee=- fee_base=-\n";
    const LOST: &str = "decision key=PREPARED:B:D:X1:1 lost=1 delay=1 copy=-\n";
    const USUAL: &str = "decision key=PREPARED:A:D:X1:1 lost=0 delay=1 copy=-\n";
    const LATE: &str = "decision key=PREPARED:A:D:X2:1 lost=0 delay=3 copy=-\n";
    const STOP: &str = "fault stop=A event=4 point=1 for=3\n";
    const STOP_B: &str = "fault stop=B event=2 point=2 for=4\n";
    const CHANNEL: &str = "fault channel=D:K from=5 to=9\n";
    const QUORUM: &str = "fault quorum=D from=20 to=40\n";
    /// Не элемент: его не пробуют.
    const PROCESS: &str = "fault process=9\n";
    const CLOSED: &str = "expect closed=ALL\n";
    const LIMIT: &str = "limit steps=5000 ticks=5000\n";

    fn read(body: &[&str]) -> Input {
        Input::read(&[HEAD, &body.concat(), LIMIT].concat()).unwrap()
    }

    fn step(code: Check, role: Party, record: Option<RecordKind>) -> Failure {
        Failure::Step {
            code,
            role,
            record,
            cell: None,
        }
    }

    /// Сбой Z09: код SET, роль D, запись итога.
    fn set() -> Failure {
        step(Check::Set, Party::D, Some(RecordKind::Result))
    }

    /// Сокращает и записывает, каких строк нет в каждом запущенном входе. Первым идёт исходный.
    fn watched(input: &Input, failure: impl Fn(&str) -> Option<Failure>) -> (Minimal, Vec<String>) {
        let (whole, runs) = (input.to_text(), RefCell::new(Vec::new()));
        let minimal = minimal(input, |attempt| {
            let text = attempt.to_text();
            let gone = whole.split_inclusive('\n').filter(|l| !text.contains(l));
            runs.borrow_mut().push(gone.collect());
            failure(&text)
        });
        (minimal.unwrap(), runs.into_inner())
    }

    /// AC-1 и AC-2: Z09 · а–г.
    #[test]
    fn z09_answers() {
        let (minimal, runs) = watched(&read(&[X1, X2, LOST, STOP, CLOSED]), |text| {
            if !text.contains(STOP) {
                None
            } else if !text.contains(LOST) {
                Some(step(Check::Sum, Party::B, Some(RecordKind::Apply)))
            } else {
                Some(set())
            }
        });
        assert_eq!(minimal.input, read(&[X1, LOST, STOP, CLOSED]));
        let gone = [vec![], vec![X2], vec![X2, STOP], vec![X2, LOST]];
        assert_eq!(runs, gone.map(|lines| lines.concat()));
        assert_eq!((minimal.attempts, minimal.successes), (3, 1));
    }

    /// AC-2: порядок попыток и возврат к операциям после удачи.
    #[test]
    fn the_order_starts_again_after_a_success() {
        // Каналы, кворум и остановки во входе стоят не в порядке попыток.
        let faults = [PROCESS, CHANNEL, QUORUM, STOP, STOP_B];
        let input = read(
            &[
                &[X1, X2, ASK1, ASK2, LATE, LOST, USUAL][..],
                &faults,
                &[CLOSED],
            ]
            .concat(),
        );
        let whole = input.to_text();
        let (minimal, runs) = watched(&input, |text| {
            let is_original = whole == text;
            (is_original || !text.contains(CHANNEL) && text.contains(X1) && text.contains(X2))
                .then(set)
                .filter(|_| {
                    is_original
                        || [ASK1, ASK2, STOP, STOP_B, QUORUM, LATE, LOST]
                            .iter()
                            .all(|l| text.contains(l))
                })
        });
        // Обычное решение ушло до первой попытки.
        let without = |lines: &[&str]| {
            let kept = whole.split_inclusive('\n');
            let kept = kept.filter(|line| *line != USUAL && !lines.contains(line));
            Input::read(&kept.collect::<String>()).unwrap()
        };
        assert_eq!(minimal.input, without(&[CHANNEL]));
        let order = [
            [X2, ASK2, LATE].concat(),
            [X1, ASK1, LOST].concat(),
            ASK1.into(),
            ASK2.into(),
            STOP.into(),
            STOP_B.into(),
            QUORUM.into(),
        ];
        // Строки входа идут в порядке входа, поэтому сравнивают наборы строк.
        let lines = |text: &str| {
            let mut lines: Vec<_> = text
                .lines()
                .filter(|l| *l != USUAL.trim_end())
                .map(str::to_owned)
                .collect();
            lines.sort();
            lines
        };
        let first = order.iter().cloned().chain([CHANNEL.to_owned()]);
        let second = order.iter().cloned().chain([LATE.into(), LOST.into()]);
        let second = second.map(|gone| gone + CHANNEL);
        let expected: Vec<_> = first.chain(second).map(|gone| lines(&gone)).collect();
        let runs: Vec<_> = runs[1..].iter().map(|gone| lines(gone)).collect();
        assert_eq!(runs, expected);
        assert_eq!((minimal.attempts, minimal.successes), (17, 1));
    }

    /// AC-1: удача — только равный сбой.
    #[test]
    fn a_failure_with_one_difference_is_another_failure() {
        let halt = |cell| Failure::Step {
            code: Check::Stop,
            role: Party::A,
            record: None,
            cell: Some(cell),
        };
        let fact = |line: &str, instead: &str| Failure::Fact {
            expect: read(&[X1, line]).expects.remove(0),
            row: None,
            instead: Some(instead.into()),
        };
        let (accepted, bound) = (
            "expect op=X1 reply=ACCEPTED\n",
            "expect op=X1 reply=UNBOUND\n",
        );
        let pairs = [
            (set(), step(Check::Sum, Party::D, Some(RecordKind::Result))),
            (set(), step(Check::Set, Party::B, Some(RecordKind::Result))),
            (
                set(),
                step(Check::Set, Party::D, Some(RecordKind::Evidence)),
            ),
            (set(), step(Check::Set, Party::D, None)),
            (halt(("COMMIT", "NONE")), halt(("COMMIT", "ABORT"))),
            (halt(("COMMIT", "NONE")), halt(("ABORT", "NONE"))),
            (Failure::Limit, Failure::Open),
            (Failure::Absent, Failure::Limit),
            (Failure::Open, fact(accepted, "FORM")),
            (fact(accepted, "FORM"), fact(bound, "FORM")),
            (fact(accepted, "FORM"), fact(accepted, "EXPIRED")),
        ];
        let input = read(&[X1, X2, LOST, STOP, CLOSED]);
        let whole = input.to_text();
        for (wanted, other) in pairs {
            for (wanted, other) in [(&wanted, &other), (&other, &wanted)] {
                let (kept, _) = watched(&input, |text| {
                    Some(if text == whole { wanted } else { other }.clone())
                });
                assert_eq!((kept.successes, &kept.input), (0, &input), "{wanted:?}");
                let (short, _) = watched(&input, |_| Some(wanted.clone()));
                assert_eq!(short.input, read(&[X1, CLOSED]), "{wanted:?}");
            }
        }
        assert!(minimal(&input, |_| None).is_none());
    }

    /// AC-3: ответы уходят со своими строками, номера сдвигаются.
    #[test]
    fn answers_leave_with_their_requests() {
        let first = "expect request=1 reply=PENDING\n";
        let second = "expect request=2 reply=UNBOUND\n";
        let moved = "expect request=1 reply=UNBOUND\n";
        let ops = "expect op=X1 reply=ACCEPTED\nexpect op=X2 reply=ACCEPTED\n";
        let kept = "expect op=X2 reply=ACCEPTED\n";
        let input = read(&[X1, X2, ASK1, ASK2, LATE, LOST, first, second, ops]);
        let only_row = without_requests(&input, |place, _| place == 0);
        assert_eq!(only_row, read(&[X1, X2, ASK2, LATE, LOST, moved, ops]));
        assert_eq!(without_op(&input, 0), read(&[X2, ASK2, LATE, moved, kept]));
        // Номера перед ушедшей строкой прежние.
        let last_row = without_requests(&input, |place, _| place == 1);
        assert_eq!(last_row, read(&[X1, X2, ASK1, LATE, LOST, first, ops]));
        let result = "expect X=X1 result=COMMIT A=75 B=32 records=2/2/4\n";
        let input = read(&[X1, X2, result, kept]);
        assert_eq!(without_op(&input, 0), read(&[X2, kept]));
    }

    /// AC-3: чужие остатки в `result` держат операцию, только если сбой — нет факта.
    #[test]
    fn an_operation_counted_in_a_result_stays() {
        let result = "expect X=X1 result=COMMIT A=78 B=29 records=4/4/8\n";
        let missing = "expect op=X1 reply=UNBOUND\n";
        let fact = Failure::Fact {
            expect: read(&[X1, missing]).expects.remove(0),
            row: None,
            instead: None,
        };
        let shrink = |expects: &str, wanted: &Failure| {
            let (minimal, _) = watched(&read(&[X1, X2, expects]), |_| Some(wanted.clone()));
            (minimal.input, minimal.attempts)
        };
        let both = result.to_owned() + missing;
        // X2 не пробуют из-за строки `result` о X1. X1 пробуют: своя строка уходит вместе с ней,
        // и вход без `expect` не читается.
        let (input, attempts) = shrink(&both, &fact);
        assert_eq!((input.ops.len(), attempts), (2, 1));
        assert_eq!(shrink(missing, &fact), (read(&[X1, missing]), 1));
        assert_eq!(shrink(&both, &set()), (read(&[X1, &both]), 1));
    }

    /// AC-3: единственная операция и вход, который нельзя прочитать.
    #[test]
    fn an_unreadable_attempt_does_not_run() {
        let (alone, runs) = watched(&read(&[X1, CLOSED]), |_| Some(set()));
        assert_eq!((alone.attempts, runs.len()), (0, 1));
        // Единственная строка `expect` — об X2: без неё ждать нечего.
        let input = read(&[X1, X2, "expect op=X2 reply=ACCEPTED\n"]);
        let (minimal, runs) = watched(&input, |text| {
            assert!(Input::read(text).is_ok(), "{text}");
            Some(set())
        });
        assert_eq!(minimal.input.ops.len(), 1);
        assert_eq!(minimal.input.ops[0].x.0.as_str(), "X2");
        assert_eq!((minimal.attempts, minimal.successes, runs.len()), (2, 1, 2));
    }
}
