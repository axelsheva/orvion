//! Трасса прогона: docs/d4/a19-verification.md#trace.
//! Из машины сюда ничего не берут: только вход, шаги, журналы и текст вызывающего.

use std::collections::BTreeMap;

use types::Code;

use crate::event::{Halt, Step};
use crate::input::{Input, InputError, write_key};
use crate::leader::Journals;
use crate::medium::Journal;
use crate::model::{Fate, MessageKey, Party};

/// Трасса по шагам, которые видит наблюдатель, в том числе по шагу с ответом «стоп».
#[derive(Default)]
pub struct Trace {
    /// Судьбы отправок прогона.
    sent: BTreeMap<MessageKey, Fate>,
    /// «Ход».
    course: String,
}

impl Trace {
    /// `code` — код проверки этого шага.
    pub fn step(&mut self, step: &Step, journals: Journals<'_>, code: &str) {
        let fates = step.sent.iter().map(|sent| (sent.key.clone(), sent.fate));
        self.sent.extend(fates);
        self.course += &line(step, journals, code);
        self.course.push('\n');
    }

    /// Вся трасса. `input` — вход этого прогона, `last` — последняя строка без LF.
    pub fn finish(self, input: &Input, last: &str) -> String {
        let mut input = input.clone();
        // Неиспользованные решения остаются, у отправленных — судьба из шага.
        let mut decisions: BTreeMap<_, _> = input.decisions.into_iter().collect();
        decisions.extend(self.sent);
        input.decisions = decisions.into_iter().collect();
        input.to_text() + &self.course + last + "\n"
    }
}

/// Читает «Вход» трассы. «Ход» не читают.
pub fn input(trace: &str) -> Result<Input, InputError> {
    Input::read(parts(trace).0)
}

/// «Вход» — строки по `limit` — и «Ход» вместе с последней строкой.
pub fn parts(trace: &str) -> (&str, &str) {
    let mut end = 0;
    for line in trace.split_inclusive('\n') {
        end += line.len();
        if line.starts_with("limit ") {
            break;
        }
    }
    trace.split_at(end)
}

fn line(step: &Step, journals: Journals<'_>, code: &str) -> String {
    let target = match step.event.target() {
        Party::K => "ENV",
        party => party.code(),
    };
    let x = step.event.x().map_or("-", |x| x.0.as_str());
    let cause = match step.cause {
        Some(cause) => cause.to_string(),
        None if step.event.is_injected() => "inject".into(),
        None => "input".into(),
    };
    let stop = match (&step.halt, step.stop) {
        (Some(Halt::Medium(_)), _) => "BOUNDARY".into(),
        (Some(Halt::Ledger(_) | Halt::Sender(_)), _) => "CELL".into(),
        (None, Some(point)) => (point as u8 + 1).to_string(),
        (None, None) => "-".into(),
    };
    let record = step.record.map_or("-", Code::code);
    let position = |journal: &Journal| {
        let records = journal.accepted();
        records.map_or("-".into(), |records| records.len().to_string())
    };
    let pos = [journals.a, journals.b, journals.d].map(position).join("/");
    let sent: Vec<_> = step
        .sent
        .iter()
        .map(|sent| {
            let first = sent
                .first
                .map_or("lost".into(), |tick| tick.0.get().to_string());
            let second = sent
                .second
                .map_or(String::new(), |tick| format!("+{}", tick.0.get()));
            format!("{}@{first}{second}", write_key(&sent.key))
        })
        .collect();
    let sent = if sent.is_empty() {
        "-".into()
    } else {
        sent.join(",")
    };
    format!(
        "step={} tick={} order={} target={target} event={} X={x} cause_ref={cause} stop={stop} record={record} pos={pos} sent={sent} code={code}",
        step.number,
        step.tick.0.get(),
        step.order,
        step.event.name(),
    )
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::ops::ControlFlow;
    use std::process::Command;

    use ledger::state::Stop;
    use types::{Label, Number, OpId, Tick};

    use super::*;
    use crate::event::{Event, Halt, Message, Sent};
    use crate::fates::Mode;
    use crate::leader::{End, Leader};
    use crate::medium::{self, Body, Journal, Point};
    use crate::model::{Party, Role};
    use crate::sender::State;
    use crate::sha256;

    const DOC: &str = include_str!("../../../docs/d4/a19-verification.md");
    /// Форму последней строки задаёт вызывающий.
    const LAST: &str = "verdict=passed steps=1";
    /// Признак второго процесса.
    const CHILD: &str = "TRACE_CHILD";

    /// Три X при розыгрыше по seed: в прогоне есть потери и вторые копии.
    const THREE: &str = "trace_v=1 scenario=THREE profile=M1 queue=Y1 seed=7\n\
        start A=100 B=70 h=40 nocredit=-\n\
        height Y1\n\
        op X=X1 from=A to=B m=25 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n\
        op X=X2 from=B to=A m=9 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=3\n\
        op X=X3 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K3 tick=5\n\
        expect closed=ALL\n\
        limit steps=5000 ticks=5000\n";

    fn three() -> Input {
        Input::read(THREE).unwrap()
    }

    /// Прогон с трассой. Наблюдатель отвечает «стоп» на первом шаге, где `stop` верно.
    fn run(input: &Input, mode: Mode, stop: fn(&Step) -> bool) -> (String, End) {
        let mut leader = Leader::new(input, mode).unwrap();
        let mut trace = Trace::default();
        let end = leader
            .run(|step, journals| {
                trace.step(step, journals, "OK");
                if stop(step) {
                    ControlFlow::Break(())
                } else {
                    ControlFlow::Continue(())
                }
            })
            .unwrap();
        (trace.finish(input, LAST), end)
    }

    fn never(_: &Step) -> bool {
        false
    }

    fn loses(step: &Step) -> bool {
        step.sent.iter().any(|sent| sent.fate.lost)
    }

    fn starting<'a>(text: &'a str, start: &str) -> Vec<&'a str> {
        text.lines()
            .filter(|line| line.starts_with(start))
            .collect()
    }

    /// Ключи из полей `sent` всех шагов.
    fn sent_keys(trace: &str) -> Vec<&str> {
        starting(trace, "step=")
            .into_iter()
            .flat_map(|line| {
                let (_, sent) = line.split_once(" sent=").unwrap();
                let (sent, _) = sent.split_once(' ').unwrap();
                sent.split(',')
            })
            .filter_map(|sent| sent.split_once('@'))
            .map(|(key, _)| key)
            .collect()
    }

    fn decision_keys(trace: &str) -> Vec<&str> {
        starting(trace, "decision ")
            .into_iter()
            .map(|line| line.split(['=', ' ']).nth(2).unwrap())
            .collect()
    }

    /// AC-1: вход случая и два первых шага из примера #trace.
    #[test]
    fn the_t02_commit_trace_matches_the_example_of_the_document() {
        let (_, after) = DOC.split_once("первым применяет A").unwrap();
        let example: Vec<_> = after
            .lines()
            .skip_while(|line| !line.starts_with("    "))
            .map_while(|line| line.strip_prefix("    "))
            .collect();
        let (steps, given): (Vec<&str>, Vec<&str>) =
            example.iter().partition(|line| line.starts_with("step="));
        assert_eq!((given.len(), steps.len()), (8, 2));
        let input = Input::read(&(given.join("\n") + "\n")).unwrap();

        let (trace, _) = run(&input, Mode::Replay, never);

        let other = |line: &&str| !line.starts_with("decision ");
        let written: Vec<_> = trace
            .lines()
            .take_while(|line| !line.starts_with("step="))
            .filter(other)
            .collect();
        assert!(written.iter().eq(given.iter().filter(|line| other(line))));
        assert_eq!(starting(&trace, "step=")[..2], steps[..]);
        let explicit = "decision key=COMMIT:D:B:X1:1 lost=0 delay=2 copy=-";
        assert!(starting(&trace, "decision ").contains(&explicit));
        let mut keys = sent_keys(&trace);
        let mut decisions = decision_keys(&trace);
        assert!(decisions.len() > 1);
        keys.sort_unstable();
        decisions.sort_unstable();
        assert_eq!(decisions, keys);
    }

    /// AC-2: повтор читает только «Вход», ни seed, ни «Ход» ему не нужны.
    #[test]
    fn replay_from_the_input_part_gives_the_same_bytes() {
        let (trace, _) = run(&three(), Mode::Draw, never);
        assert!(trace.contains(" lost=1 "));
        assert!(
            starting(&trace, "decision ")
                .iter()
                .any(|line| !line.ends_with("copy=-"))
        );
        assert!(trace.contains('+'));
        for x in ["X=X1", "X=X2", "X=X3"] {
            assert!(trace.contains(&format!(" {x} cause_ref=")), "{x}");
        }
        let replay = |text: &str| run(&input(text).unwrap(), Mode::Replay, never).0;

        assert_eq!(replay(&trace), trace);

        let without_seed = trace.replacen(" seed=7\n", " seed=-\n", 1);
        assert_ne!(without_seed, trace);
        let again = replay(&without_seed);
        assert_eq!(again, without_seed);

        let (given, _) = trace.split_once("step=1 ").unwrap();
        let spoiled = format!("{given}step=1 tick=999\nchanged\n");
        assert_eq!(replay(&spoiled), trace);
    }

    /// AC-6: судьбы последнего шага и неиспользованное решение не теряются.
    #[test]
    fn a_run_stopped_by_the_observer_is_replayed_byte_for_byte() {
        let mut given = three();
        // Две отправки с номером 99 прогон не делает. Порядок здесь обратный порядку ключей.
        let unused = [
            "decision key=STATE:B:K:X3:99 lost=0 delay=4 copy=-",
            "decision key=ASK:K:B:X1:99 lost=1 delay=2 copy=3",
        ];
        let text = THREE.replace("expect ", &format!("{}\nexpect ", unused.join("\n")));
        given.decisions = Input::read(&text).unwrap().decisions;

        let (trace, end) = run(&given, Mode::Draw, loses);
        assert_eq!(end, End::Observer);
        let last = *starting(&trace, "step=").last().unwrap();
        assert!(last.contains("@lost"), "{last}");

        let read = input(&trace).unwrap();
        assert!(read.decisions.is_sorted_by(|a, b| a.0 < b.0));
        let (again, end) = run(&read, Mode::Replay, loses);
        assert_eq!(end, End::Observer);
        assert_eq!(again, trace);
        for line in unused {
            assert!(starting(&again, "decision ").contains(&line), "{line}");
        }
    }

    /// AC-2 с отказами orvion-kls.19: остановки, закрытый канал и потеря кворума.
    #[test]
    fn a_run_with_faults_is_replayed_byte_for_byte() {
        let faults = "fault stop=A record=1 point=5 for=9\n\
            fault stop=D event=4 point=2 for=7\n\
            fault channel=B:D from=0 to=30\n\
            fault quorum=D from=50 to=60\n\
            expect ";
        let given = Input::read(&THREE.replace("expect ", faults)).unwrap();
        let (trace, end) = run(&given, Mode::Draw, never);
        assert_eq!(end, End::Rest);
        for part in [
            " stop=5 ",
            " stop=2 ",
            " target=A event=RESTART X=- ",
            " target=D event=RESTART X=- ",
            " target=D event=QUORUM_UP X=- ",
        ] {
            assert!(trace.contains(part), "{part}");
        }
        let (again, _) = run(&input(&trace).unwrap(), Mode::Replay, never);
        assert_eq!(again, trace);
    }

    /// Прерванного шага в трассе нет, остановку процесса повторяет строка входа (orvion-kls.21).
    #[test]
    fn a_run_with_a_process_stop_is_replayed_byte_for_byte() {
        let given = Input::read(&THREE.replace("expect ", "fault process=4\nexpect ")).unwrap();
        let (trace, end) = run(&given, Mode::Draw, never);
        assert_eq!(end, End::Rest);
        assert_eq!(starting(&trace, "step=4 ").len(), 1);
        for (step, role) in [(5, "A"), (6, "B"), (7, "D")] {
            let line = starting(&trace, &format!("step={step} "))[0];
            let part = format!(" target={role} event=RESTART X=- cause_ref=4 stop=- ");
            assert!(line.contains(&part), "{line}");
        }
        let (again, _) = run(&input(&trace).unwrap(), Mode::Replay, never);
        assert_eq!(again, trace);
    }

    /// AC-4: у второго процесса свои случайные таблицы.
    #[test]
    fn two_processes_give_one_sha256() {
        let (trace, _) = run(&three(), Mode::Draw, never);
        let line = format!("sha256={}", sha256::hex(trace.as_bytes()));
        if std::env::var_os(CHILD).is_some() {
            println!("{line}");
            return;
        }
        let child = Command::new(std::env::current_exe().unwrap())
            .args(["trace::tests::two_processes_give_one_sha256", "--exact"])
            .arg("--nocapture")
            .env(CHILD, "1")
            .output()
            .unwrap();
        let output = String::from_utf8(child.stdout).unwrap();
        assert!(child.status.success(), "{output}");
        assert!(output.contains(&line), "{line}\n{output}");
    }

    /// AC-5: имена полей — из таблиц #trace и #input-lines. Других в трассе нет.
    #[test]
    fn the_trace_has_only_the_allowed_fields() {
        let every = THREE
            .replace(
                "expect closed=ALL\n",
                "request tick=5 method=STATUS key=S1 X=X1 m=- map=5 auth=1 fee=- fee_base=-\n\
                decision key=ASK:K:B:X1:9 lost=1 delay=2 copy=3\n\
                fault stop=A event=1 point=1 for=3\n\
                fault stop=B record=1 point=5 for=3\n\
                fault channel=B:D from=0 to=60\n\
                fault quorum=D from=1 to=2\n\
                fault process=4\n\
                inject tick=7 to=D body=ANY\n\
                control silent=K point5=ASK:K:B:X1:1\n\
                expect X=X1 result=COMMIT A=75 B=32 records=2/2/4\n\
                expect request=1 reply=-\n\
                expect op=X1 reply=-\n\
                expect stop=D cell=PREPARE:NONE\n\
                expect code=SUM\n\
                expect closed=ALL\n",
            )
            .replace("height Y1", "height 40:51");
        let allowed = [
            ("trace_v", "trace_v scenario profile queue seed"),
            ("start", "A B h nocredit"),
            ("height", ""),
            ("op", "X from to m fee fee_base fee_limit T replay_key tick"),
            ("request", "tick method key X m map auth fee fee_base"),
            ("decision", "key lost delay copy"),
            (
                "fault",
                "stop event record point for channel from to quorum process",
            ),
            ("inject", "tick to body"),
            ("control", "silent point5"),
            (
                "expect",
                "X result A B records request reply op stop cell code closed",
            ),
            ("limit", "steps ticks"),
        ];
        let step = "step tick order target event X cause_ref stop record pos sent code";
        let mut leader = Leader::new(&three(), Mode::Draw).unwrap();
        let mut trace = Trace::default();
        leader
            .run(|step, journals| {
                trace.step(step, journals, "OK");
                ControlFlow::Continue(())
            })
            .unwrap();
        let text = trace.finish(&Input::read(&every).unwrap(), LAST);

        let body = text.strip_suffix(&format!("{LAST}\n")).unwrap();
        let mut seen = BTreeSet::new();
        for line in body.lines() {
            let mut words = line.split(' ').peekable();
            let first = words.peek().unwrap();
            let kind = first.split('=').next().unwrap();
            // Слово вида без `=` полем не является.
            words.next_if(|word| !word.contains('='));
            let names = words.filter_map(|word| word.split_once('='));
            let names: Vec<_> = names.map(|(name, _)| name).collect();
            if kind == "step" {
                assert!(names.iter().copied().eq(step.split(' ')), "{line}");
            } else {
                let (_, fields) = allowed.iter().find(|(k, _)| *k == kind).unwrap();
                let known = |name| fields.split(' ').any(|field| field == name);
                assert!(names.into_iter().all(known), "{line}");
            }
            seen.insert(kind);
        }
        assert_eq!(seen.len(), allowed.len() + 1, "{seen:?}");
    }

    fn number(value: u64) -> Number {
        Number::new(value).unwrap()
    }

    fn x1() -> OpId {
        OpId(Label::new("X1").unwrap())
    }

    /// Шаг, которого прогон пока не даёт, собирают руками.
    fn made(event: Event) -> Step {
        Step {
            number: 7,
            tick: Tick(number(9)),
            order: 12,
            cause: Some(3),
            event,
            record: None,
            stop: None,
            halt: None,
            sent: Vec::new(),
        }
    }

    fn written(step: &Step, [a, b, d]: &[Journal; 3], code: &str) -> String {
        let mut trace = Trace::default();
        trace.step(step, Journals { a, b, d }, code);
        trace.course
    }

    /// Строка шага [`made`] для события без X у D.
    fn line(target: &str, event: &str, stop: &str, pos: &str) -> String {
        format!(
            "step=7 tick=9 order=12 target={target} event={event} X=- cause_ref=3 stop={stop} record=- pos={pos} sent=- code=OK\n"
        )
    }

    /// AC-7: RESTART, QUORUM_DOWN и QUORUM_UP и события без X.
    #[test]
    fn events_without_x_have_a_dash_and_their_target() {
        let empty = Default::default();
        let cases = [
            (Event::Restart(Role::A), "A", "RESTART"),
            (Event::Restart(Role::B), "B", "RESTART"),
            (Event::Restart(Role::D), "D", "RESTART"),
            (Event::QuorumDown, "D", "QUORUM_DOWN"),
            (Event::QuorumUp, "D", "QUORUM_UP"),
        ];
        for (event, target, name) in cases {
            let expected = line(target, name, "-", "0/0/0");
            assert_eq!(written(&made(event), &empty, "OK"), expected);
        }
    }

    /// AC-7: `stop=` с точкой 1–5, клетка «Остановка» и ошибка носителя.
    #[test]
    fn stop_is_a_point_or_cell_or_boundary() {
        let empty = Default::default();
        let cases = [
            (Some(Point::Nothing), None, "1"),
            (Some(Point::TornBody), None, "2"),
            (Some(Point::WholeBody), None, "3"),
            (Some(Point::Committed), None, "4"),
            (Some(Point::Sent), None, "5"),
            (None, Some(Halt::Ledger(Stop::Seq)), "CELL"),
            (None, Some(Halt::Sender(State::Saved)), "CELL"),
            (None, Some(Halt::Medium(medium::Error::Unknown)), "BOUNDARY"),
            (Some(Point::Sent), Some(Halt::Ledger(Stop::Seq)), "CELL"),
        ];
        for (stop, halt, expected) in cases {
            let mut step = made(Event::QuorumUp);
            (step.stop, step.halt) = (stop, halt);
            let expected = line("D", "QUORUM_UP", expected, "0/0/0");
            assert_eq!(written(&step, &empty, "OK"), expected);
        }
    }

    /// AC-7: A, B и D по порядку, у неизвестной границы — `-`.
    #[test]
    fn positions_follow_a_b_d_and_an_unknown_boundary_is_a_dash() {
        let mut leader = Leader::new(&three(), Mode::Replay).unwrap();
        leader.run(|_, _| ControlFlow::Continue(())).unwrap();
        let records = leader.journals().d.accepted().unwrap().to_vec();
        let journal = |length| {
            let mut journal = Journal::default();
            for record in &records[..length] {
                journal
                    .write(Body::Whole(Box::new(record.clone())))
                    .unwrap();
                journal.commit().unwrap();
            }
            journal
        };
        let mut journals = [journal(1), journal(2), journal(3)];
        let step = made(Event::QuorumUp);
        let expected = |pos| line("D", "QUORUM_UP", "-", pos);
        assert_eq!(written(&step, &journals, "OK"), expected("1/2/3"));
        journals[1].lose_boundary();
        assert_eq!(written(&step, &journals, "OK"), expected("1/-/3"));
        journals[0].lose_boundary();
        journals[2].lose_boundary();
        assert_eq!(written(&step, &journals, "OK"), expected("-/-/-"));
    }

    /// AC-7: `@<такт>+<такт второй копии>` и `@lost+<такт>`.
    #[test]
    fn a_second_copy_follows_its_send_after_a_plus() {
        let mut step = made(Event::Submit(x1()));
        let ticks = [
            (Some(5), None),
            (Some(5), Some(9)),
            (None, Some(9)),
            (None, None),
        ];
        for (number_of, (first, second)) in (1..).zip(ticks) {
            let tick = |value| Tick(number(value));
            step.sent.push(Sent {
                key: MessageKey {
                    kind: Label::new("ASK").unwrap(),
                    from: Party::K,
                    to: Party::B,
                    x: x1(),
                    number: number_of,
                },
                message: Message::Ask(x1()),
                fate: Fate {
                    lost: first.is_none(),
                    delay: 1,
                    copy: second,
                },
                first: first.map(tick),
                second: second.map(tick),
            });
        }
        assert_eq!(
            written(&step, &Default::default(), "OK"),
            "step=7 tick=9 order=12 target=ENV event=SUBMIT X=X1 cause_ref=3 stop=- record=- pos=0/0/0 \
             sent=ASK:K:B:X1:1@5,ASK:K:B:X1:2@5+9,ASK:K:B:X1:3@lost+9,ASK:K:B:X1:4@lost code=OK\n"
        );
    }

    /// AC-7: строка с `code=SUM` и строка с точкой 3.
    #[test]
    fn the_code_of_the_caller_and_point_three_are_written() {
        let mut step = made(Event::Check(x1()));
        step.cause = None;
        assert_eq!(
            written(&step, &Default::default(), "SUM"),
            "step=7 tick=9 order=12 target=D event=CHECK X=X1 cause_ref=input stop=- record=- pos=0/0/0 sent=- code=SUM\n"
        );
        step.stop = Some(Point::WholeBody);
        assert_eq!(
            written(&step, &Default::default(), "OK"),
            "step=7 tick=9 order=12 target=D event=CHECK X=X1 cause_ref=input stop=3 record=- pos=0/0/0 sent=- code=OK\n"
        );
    }

    /// AC-7: переданный текст — последняя строка с LF.
    #[test]
    fn the_text_of_the_caller_is_the_last_line() {
        let (trace, _) = run(&three(), Mode::Draw, never);
        assert!(trace.ends_with(&format!(" code=OK\n{LAST}\n")));
    }

    /// R-2: вид и X — по байтам, участники — A, B, D, K, номер — как число.
    #[test]
    fn decisions_go_by_the_documented_order() {
        let sorted = [
            "ASK:K:A:X1:1",
            "ASK:K:A:X1:2",
            "ASK:K:A:X1:10",
            "ASK:K:A:X10:1",
            "ASK:K:A:X2:1",
            "Z:A:B:X1:1",
            "Z:A:D:X1:1",
            "Z:A:K:X1:1",
            "Z:B:A:X1:1",
            "Z:D:A:X1:1",
            "Z:K:A:X1:1",
        ];
        let line = |key: &&str| format!("decision key={key} lost=0 delay=1 copy=-\n");
        let mixed: String = sorted.iter().rev().map(line).collect();
        let given = Input::read(&THREE.replace("expect ", &(mixed + "expect "))).unwrap();
        let trace = Trace::default().finish(&given, LAST);
        assert_eq!(decision_keys(&trace), sorted);
    }

    /// AC-7: K без отправок, запись в шаге остановки и отправка в закрытый канал.
    #[test]
    fn a_silent_k_a_stopped_record_and_a_closed_channel() {
        let empty = Default::default();
        let mut step = made(Event::Timer(Party::K, x1()));
        assert!(written(&step, &empty, "OK").contains(" target=ENV event=TIMER "));

        step.stop = Some(Point::Committed);
        step.record = Some(types::RecordKind::Prepare);
        assert!(written(&step, &empty, "OK").contains(" stop=4 record=PREPARE "));

        step.sent.push(Sent {
            key: MessageKey {
                kind: Label::new("ASK").unwrap(),
                from: Party::K,
                to: Party::B,
                x: x1(),
                number: 1,
            },
            message: Message::Ask(x1()),
            fate: Fate {
                lost: false,
                delay: 1,
                copy: Some(3),
            },
            first: None,
            second: None,
        });
        assert!(written(&step, &empty, "OK").contains(" sent=ASK:K:B:X1:1@lost code="));
    }
}
