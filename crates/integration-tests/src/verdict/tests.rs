//! Ожидаемые вердикты взяты из docs/d4/a19-verification.md#run и ответов Z07 и Z15
//! в docs/d4/a19-verification-examples.md. Такты — из хода T02 с задержкой 1.

use ledger::state::Stop;
use simulator::model::Operation;
use simulator::random::{SplitMix64, draw_run};
use simulator::{medium::Error, trace};
use types::RecordKind;

use super::*;

const HEAD: &str = "trace_v=1 scenario=T profile=M1 queue=Y1 seed=-\n";
/// T02: COMMIT, A = 75, B = 32.
const START: &str = "start A=100 B=7 h=40 nocredit=-\nheight none\n";
/// У A не хватает денег: отказ, ABORT.
const POOR: &str = "start A=10 B=7 h=40 nocredit=-\nheight none\n";
const OP: &str =
    "op X=X1 from=A to=B m=25 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n";
/// С ним у D 4 записи: статуса K не спрашивает.
const SILENT: &str = "control silent=K\n";
const COMMIT: &str = "expect X=X1 result=COMMIT A=75 B=32 records=2/2/4\n";
const CLOSED: &str = "expect closed=ALL\n";
const LIMIT: &str = "limit steps=5000 ticks=5000\n";
/// Итог к A идёт девять тактов: A стоит с отказом с такта 3 до такта 12.
const LATE_ABORT: &str = "decision key=ABORT:D:A:X1:1 lost=0 delay=9 copy=-\n";

fn full(parts: &[&str]) -> String {
    HEAD.to_owned() + &parts.concat()
}

/// T02 с этими строками между `op` и `limit`.
fn t02(body: &[&str]) -> Run {
    let text = full(&[START, OP, &body.concat(), LIMIT]);
    let run = run(&text, Mode::Replay);
    assert!(
        !matches!(run.verdict, Verdict::Invalid(Reason::Input(_))),
        "{text}"
    );
    run
}

fn last(run: &Run) -> &str {
    run.trace.as_ref().unwrap().lines().last().unwrap()
}

/// Код из последней строки.
fn code(run: &Run) -> &str {
    let (_, rest) = last(run).split_once(" code=").unwrap();
    rest.split(' ').next().unwrap()
}

fn steps(run: &Run) -> Vec<&str> {
    let lines = run.trace.as_ref().unwrap().lines();
    lines.filter(|line| line.starts_with("step=")).collect()
}

fn invalid(reason: Reason) -> Verdict {
    Verdict::Invalid(reason)
}

fn read(body: &[&str]) -> Input {
    Input::read(&full(&[START, OP, &body.concat(), LIMIT])).unwrap()
}

/// Прогон настоящего ведущего, которому вызывающий назначает конец.
fn ending(input: &Input, ended: Result<Ended, Broken>) -> Run {
    let mut leader = Leader::new(input, Mode::Replay).unwrap();
    let mut watch = Watch::new(input);
    leader.run(|step, now| watch.step(step, now)).unwrap();
    watch.finish(ended, leader.journals())
}

fn at_rest(open: usize) -> Result<Ended, Broken> {
    Ok(Ended {
        end: End::Rest,
        open,
        unused: Vec::new(),
    })
}

/// Первый шаг, который даёт этот прогон с именем события, и журналы после него.
fn first(input: &Input, event: &str) -> (Step, [Journal; 3]) {
    let mut found = None;
    let mut leader = Leader::new(input, Mode::Replay).unwrap();
    leader
        .run(|step, now| {
            if step.event.name() != event {
                return ControlFlow::Continue(());
            }
            found = Some((step.clone(), [now.a, now.b, now.d].map(Journal::clone)));
            ControlFlow::Break(())
        })
        .unwrap();
    found.unwrap()
}

/// Один шаг с этими журналами, затем покой.
fn one_step(input: &Input, step: &Step, [a, b, d]: &[Journal; 3]) -> Run {
    let mut watch = Watch::new(input);
    let now = Journals { a, b, d };
    let _ = watch.step(step, now);
    watch.finish(at_rest(0), now)
}

/// AC-1.
#[test]
fn z07_answers() {
    // а: у очереди остались одни высоты.
    let y1 = "start A=100 B=7 h=40 nocredit=-\nheight Y1\n";
    let result = "expect X=X1 result=COMMIT A=75 B=32 records=2/2/6\n";
    let a = run(&full(&[y1, OP, SILENT, result, LIMIT]), Mode::Replay);
    assert_eq!(a.verdict, Verdict::Passed);
    // б: у A есть подготовка, X не закрыта. Верный ведущий в таком покое не бывает.
    let mut prepared = read(&[SILENT, CLOSED]);
    prepared.max_steps = 4;
    let b = ending(&prepared, at_rest(2));
    assert!(steps(&b)[3].contains(" record=PREPARE pos=1/0/1 "));
    assert_eq!(b.verdict, Verdict::Incomplete);
    // в
    let c = full(&[START, OP, SILENT, CLOSED, "limit steps=8 ticks=5000\n"]);
    assert_eq!(run(&c, Mode::Replay).verdict, Verdict::Incomplete);
    // г: PREPARED от A учтён, подан отказ.
    let d = t02(&["inject tick=5 to=D body=REFUSED:A:X1:LIMIT\n", CLOSED]);
    assert_eq!((d.verdict.clone(), code(&d)), (Verdict::Violation, "STOP"));
    // д
    let stray = "inject tick=0 to=A body=COMMIT:D:X1\n";
    let expected = "expect stop=A cell=COMMIT:NONE\n";
    let e = t02(&[stray, expected]);
    assert_eq!(e.verdict, Verdict::Passed);
    // е: та же остановка, но с записью или с отправкой.
    let input = read(&[stray, expected]);
    let (halted, journals) = first(&input, "COMMIT");
    assert_eq!(
        one_step(&input, &halted, &journals).verdict,
        Verdict::Passed
    );
    let (sending, _) = first(&input, "SUBMIT");
    let spoiled = [
        Step {
            record: Some(RecordKind::Apply),
            ..halted.clone()
        },
        Step {
            sent: sending.sent,
            ..halted
        },
    ];
    for step in spoiled {
        let run = one_step(&input, &step, &journals);
        assert_eq!(
            (run.verdict.clone(), code(&run)),
            (Verdict::Violation, "STOP")
        );
    }
    // ж
    let other = t02(&[SILENT, CLOSED]);
    let twice = t02(&[SILENT, COMMIT]).confirm(&t02(&[SILENT, COMMIT]));
    assert_eq!(twice.verdict, Verdict::Passed);
    let own = twice.trace.clone();
    let changed = twice.confirm(&other);
    assert_eq!(changed.verdict, invalid(Reason::Trace));
    assert_eq!(changed.trace, own);
    // з
    let broken = Broken::Leader(Error::Unknown);
    let h = ending(&read(&[SILENT, COMMIT]), Err(broken));
    assert_eq!(h.verdict, invalid(Reason::Leader(broken)));
    assert_eq!(last(&h), "verdict=invalid exit=3 code=- steps=17 facts=0/1");
    // и
    let i = run(
        &full(&[START, OP, COMMIT, LIMIT]).replace("trace_v=1", "trace_v=2"),
        Mode::Replay,
    );
    assert!(matches!(i.verdict, Verdict::Invalid(Reason::Input(_))));
    assert_eq!(i.trace, None);
    // к: деньги целы, но перевода нет.
    let k = run(&full(&[POOR, OP, SILENT, COMMIT, LIMIT]), Mode::Replay);
    assert_eq!(k.verdict, Verdict::Incomplete);

    let exits = [a, b, d, e, changed, h, i, k].map(|run| run.verdict.exit());
    assert_eq!(exits, [0, 2, 1, 0, 3, 3, 3, 2]);
}

/// AC-2.
#[test]
fn the_limit_yields_to_rest_and_to_a_violation() {
    let limited =
        |body: &[&str], limit: &str| run(&full(&[START, OP, &body.concat(), limit]), Mode::Replay);
    let calm = [SILENT, CLOSED];
    let rest = limited(&calm, "limit steps=17 ticks=5000\n");
    assert_eq!(
        (rest.verdict.clone(), steps(&rest).len()),
        (Verdict::Passed, 17)
    );
    assert_eq!(
        limited(&calm, "limit steps=17 ticks=27\n").verdict,
        Verdict::Passed
    );
    for limit in ["limit steps=8 ticks=5000\n", "limit steps=5000 ticks=3\n"] {
        assert_eq!(
            limited(&calm, limit).verdict,
            Verdict::Incomplete,
            "{limit}"
        );
    }
    let stray = ["inject tick=0 to=A body=COMMIT:D:X1\n", CLOSED];
    let stopped = limited(&stray, "limit steps=2 ticks=5000\n");
    assert_eq!(stopped.verdict, Verdict::Violation);
    // Ожидаемой остановки до предела не было: действует предел, а не STOP.
    let never = [SILENT, "expect stop=A cell=COMMIT:NONE\n"];
    let short = limited(&never, "limit steps=8 ticks=5000\n");
    assert_eq!(
        (short.verdict.clone(), code(&short)),
        (Verdict::Incomplete, "-")
    );
}

/// AC-3.
#[test]
fn a_bad_input_is_invalid_before_the_first_step() {
    let refused = |number| Reason::Refused(leader::Refusal::Inject(number));
    let cases: [(&[&str], Reason); 20] = [
        (&["expect code=SETS\n"], Reason::Name("code")),
        (&["expect op=X1 reply=PREPARED\n"], Reason::Name("reply")),
        (
            &[
                "request tick=0 method=STATUS key=S1 X=X1 m=- map=5 auth=1 fee=- fee_base=-\n",
                "expect request=1 reply=UNKNOWN\n",
            ],
            Reason::Name("reply"),
        ),
        (&["expect stop=A cell=COMMITS:NONE\n"], Reason::Name("cell")),
        // WAIT бывает только у D, READY — только у A и B, SAVED — только у K.
        (&["expect stop=A cell=COMMIT:WAIT\n"], Reason::Name("cell")),
        (
            &["expect stop=D cell=PREPARED:READY\n"],
            Reason::Name("cell"),
        ),
        (&["expect stop=B cell=COMMIT:SAVED\n"], Reason::Name("cell")),
        (
            &[
                "decision key=COMMITS:D:A:X1:1 lost=0 delay=1 copy=-\n",
                CLOSED,
            ],
            Reason::Name("decision"),
        ),
        (
            &["control point5=ACCEPT:D:K:X1:1\n", CLOSED],
            Reason::Name("point5"),
        ),
        (&["expect code=SET\n", CLOSED], Reason::Expect),
        (
            &[CLOSED, "expect stop=A cell=COMMIT:NONE\n"],
            Reason::Expect,
        ),
        (&["expect code=SET\n", "expect code=SET\n"], Reason::Expect),
        (&["inject tick=0 to=A body=COMMIT\n", CLOSED], refused(1)),
        // Второй строке верить нельзя, номер — её.
        (
            &[
                "inject tick=0 to=A body=PENDING:D:X1\n",
                "inject tick=0 to=K body=DROP:1\n",
                CLOSED,
            ],
            refused(2),
        ),
        (
            &["inject tick=0 to=K body=COMMIT:D:X9\n", CLOSED],
            refused(1),
        ),
        (
            &["inject tick=0 to=A body=PREPARE:D:X9:25\n", CLOSED],
            refused(1),
        ),
        (
            &[
                "decision key=COMMIT:D:A:X1:1 lost=0 delay=1 copy=-\n",
                "inject tick=0 to=D body=PREPARED:K:X1\n",
                CLOSED,
            ],
            refused(1),
        ),
        (
            &["inject tick=0 to=K body=UNBOUND:D:X1\n", CLOSED],
            refused(1),
        ),
        (
            &["inject tick=0 to=D body=ADD:REFUSE:X1:LIMIT\n", CLOSED],
            refused(1),
        ),
        (
            &["inject tick=0 to=B body=ADD:RESULT:X1:ABORT\n", CLOSED],
            refused(1),
        ),
    ];
    for (body, reason) in cases {
        let run = t02(body);
        assert_eq!(run.verdict, invalid(reason), "{body:?}");
        assert_eq!(run.verdict.exit(), 3);
        assert!(steps(&run).is_empty());
        let expects = body
            .iter()
            .filter(|line| line.starts_with("expect"))
            .count();
        let line = format!("verdict=invalid exit=3 code=- steps=0 facts=0/{expects}");
        assert_eq!(last(&run), line);
        assert!(run.trace.unwrap().starts_with(&full(&[START, OP])));
    }
    // Ответ K раньше подачи X. На такте подачи K его уже ждёт.
    let late = OP.replace("tick=0", "tick=5");
    for (tick, exit) in [(4, 3), (5, 0)] {
        let inject = format!("inject tick={tick} to=K body=PENDING:D:X1\n");
        let text = full(&[START, &late, &inject, SILENT, CLOSED, LIMIT]);
        assert_eq!(run(&text, Mode::Replay).verdict.exit(), exit, "{tick}");
    }
    // Розыгрыш без seed. В повторе тот же вход исполняется.
    let text = full(&[START, OP, SILENT, CLOSED, LIMIT]);
    let drawn = run(&text, Mode::Draw);
    let no_seed = Reason::Refused(leader::Refusal::NoSeed);
    assert_eq!(drawn.verdict, invalid(no_seed));
    let again = run(&text, Mode::Draw);
    assert_eq!(drawn.confirm(&again).trace, again.trace);
    assert_eq!(run(&text, Mode::Replay).verdict, Verdict::Passed);
}

/// AC-4.
#[test]
fn an_unknown_journal_is_invalid_whatever_was_expected() {
    let stop = Error::Stop(Stop::Contradiction);
    let expects = [
        CLOSED,
        "expect code=SET\n",
        "expect stop=D cell=REQUEST:NONE\n",
    ];
    for expect in expects {
        let input = read(&[SILENT, expect]);
        let (step, journals) = first(&input, "REQUEST");
        for place in 0..3 {
            let mut journals = journals.clone();
            journals[place].lose_boundary();
            let unknown = one_step(&input, &step, &journals);
            assert_eq!(unknown.verdict, invalid(Reason::Journal(Error::Unknown)));
            assert!(steps(&unknown)[0].ends_with(" code=-"));
            assert_eq!(
                last(&unknown),
                "verdict=invalid exit=3 code=- steps=1 facts=0/1"
            );
            // Причину назвал сам шаг.
            let named = Step {
                halt: Some(Halt::Medium(stop)),
                record: None,
                sent: Vec::new(),
                ..step.clone()
            };
            let run = one_step(&input, &named, &journals);
            assert_eq!(run.verdict, invalid(Reason::Journal(stop)));
        }
    }
    // Правка нечитаемого журнала — ошибка журнала, а не правки.
    let input = read(&["inject tick=10 to=D body=DROP:1\n", SILENT, CLOSED]);
    let (step, mut journals) = first(&input, "SPOIL");
    journals[2].lose_boundary();
    let run = one_step(&input, &step, &journals);
    assert_eq!(run.verdict, invalid(Reason::Journal(Error::Unknown)));
}

/// AC-5.
#[test]
fn an_unused_part_of_the_input_is_invalid_only_at_rest() {
    let decision = "decision key=COMMIT:D:A:X1:9 lost=0 delay=1 copy=-\n";
    let process = "fault process=99\n";
    let key = read(&[decision, CLOSED]).decisions[0].0.clone();
    let stray = "inject tick=0 to=A body=COMMIT:D:X1\n";
    for (line, reason) in [
        (decision, Reason::Decision(key)),
        (process, Reason::Process(99)),
    ] {
        for expect in [
            CLOSED,
            COMMIT,
            "expect code=SET\n",
            "expect stop=A cell=COMMIT:NONE\n",
        ] {
            let run = t02(&[line, SILENT, expect]);
            assert_eq!(run.verdict, invalid(reason.clone()), "{line}{expect}");
        }
        assert_eq!(t02(&[line, stray, CLOSED]).verdict, Verdict::Violation);
        let stop = t02(&[line, stray, "expect stop=A cell=COMMIT:NONE\n"]);
        assert_eq!(stop.verdict, Verdict::Passed);
        let short = full(&[
            START,
            OP,
            line,
            SILENT,
            CLOSED,
            "limit steps=8 ticks=5000\n",
        ]);
        assert_eq!(run(&short, Mode::Replay).verdict, Verdict::Incomplete);
    }
    // Не понадобилось всё: названо первое решение по порядку ключей.
    let earlier = "decision key=ACCEPTED:D:K:X1:9 lost=0 delay=1 copy=-\n";
    let run_all = t02(&[decision, earlier, process, SILENT, CLOSED]);
    let key = read(&[earlier, CLOSED]).decisions[0].0.clone();
    assert_eq!(run_all.verdict, invalid(Reason::Decision(key)));
    // В целом прогоне 17 шагов: на последнем процесс ещё останавливается, следующего нет.
    for (number, exit) in [(17, 0), (18, 3)] {
        let run = t02(&[&format!("fault process={number}\n"), SILENT, CLOSED]);
        assert_eq!(run.verdict.exit(), exit, "{number}");
    }
}

/// AC-6.
#[test]
fn each_part_of_a_fact_matters() {
    let exits = |body: &[&str], expects: &[(&str, u8)]| {
        for (expect, exit) in expects {
            let expect = format!("expect {expect}\n");
            let run = t02(&[body, &[&expect]].concat());
            assert_eq!(run.verdict.exit(), *exit, "{expect}{}", last(&run));
            let facts = u8::from(*exit == 0);
            assert!(last(&run).ends_with(&format!(" facts={facts}/1")));
        }
    };
    exits(
        &[SILENT],
        &[
            ("closed=ALL", 0),
            ("X=X1 result=COMMIT A=75 B=32 records=2/2/4", 0),
            ("X=X1 result=ABORT A=75 B=32 records=2/2/4", 2),
            ("X=X1 result=COMMIT A=74 B=32 records=2/2/4", 2),
            ("X=X1 result=COMMIT A=75 B=33 records=2/2/4", 2),
            ("X=X1 result=COMMIT A=75 B=32 records=1/2/4", 2),
            ("X=X1 result=COMMIT A=75 B=32 records=2/3/4", 2),
            ("X=X1 result=COMMIT A=75 B=32 records=2/2/5", 2),
        ],
    );
    // Первый ответ на свой запрос — ACCEPTED, позже придёт COMMIT.
    exits(
        &[],
        &[
            ("op=X1 reply=ACCEPTED", 0),
            ("op=X1 reply=COMMIT", 2),
            ("op=X1 reply=-", 2),
        ],
    );
    let status = "request tick=5 method=STATUS key=S1 X=X1 m=- map=5 auth=1 fee=- fee_base=-\n";
    exits(
        &[status, SILENT],
        &[
            ("request=1 reply=COMMIT", 0),
            ("request=1 reply=PENDING", 2),
            ("request=1 reply=-", 2),
        ],
    );
    let lost = "decision key=COMMIT:D:K:X1:1 lost=1 delay=1 copy=-\n";
    exits(
        &[status, lost, SILENT],
        &[("request=1 reply=-", 0), ("request=1 reply=COMMIT", 2)],
    );
    // Первая копия строки пришла до привязки X, вторая — после: ответы разные.
    let row = "request tick=0 method=REQUEST key=Q1 X=X1 m=25 map=5 auth=0 fee=0 fee_base=0\n";
    let own = "decision key=REQUEST:K:D:X1:1 lost=0 delay=5 copy=-\n";
    let copies = "decision key=REQUEST:K:D:X1:2 lost=0 delay=1 copy=9\n";
    exits(
        &[row, own, copies, SILENT],
        &[
            ("request=1 reply=AUTH", 2),
            ("request=1 reply=ACCEPTED", 2),
            ("op=X1 reply=ACCEPTED", 0),
        ],
    );
    // До K доходит только поданный ответ: он закрывает её, но факта не даёт.
    let deaf = "fault channel=D:K from=0 to=5000\n";
    let fed = "inject tick=3 to=K body=ACCEPTED:D:X1\n";
    exits(
        &[deaf, fed, SILENT],
        &[
            ("closed=ALL", 0),
            ("op=X1 reply=-", 0),
            ("op=X1 reply=ACCEPTED", 2),
        ],
    );
    // Две X: факт называет свою.
    let second = "op X=X2 from=B to=A m=5 fee=0 fee_base=0 fee_limit=0 T=39 replay_key=K2 tick=0\n";
    exits(
        &[second, SILENT],
        &[
            ("op=X1 reply=ACCEPTED", 0),
            ("op=X2 reply=EXPIRED", 0),
            ("op=X2 reply=ACCEPTED", 2),
        ],
    );
    // Две строки: факт называет свою. X2 получила отказ приёма, её D не знает.
    let other = status.replace("S1", "S2").replace("X=X1", "X=X2");
    exits(
        &[second, status, &other, SILENT],
        &[
            ("request=1 reply=COMMIT", 0),
            ("request=2 reply=UNBOUND", 0),
            ("request=1 reply=UNBOUND", 2),
            ("request=2 reply=COMMIT", 2),
        ],
    );
    // Две привязанные X: у B нет 50 единиц, X2 кончается ABORT.
    let refused = second.replace("m=5 ", "m=50 ").replace("T=39", "T=50");
    exits(
        &[&refused, SILENT],
        &[
            ("X=X1 result=COMMIT A=75 B=32 records=4/4/8", 0),
            ("X=X2 result=ABORT A=75 B=32 records=4/4/8", 0),
            ("X=X1 result=ABORT A=75 B=32 records=4/4/8", 2),
            ("X=X2 result=COMMIT A=75 B=32 records=4/4/8", 2),
        ],
    );
    // Нет одного из двух фактов.
    let half = t02(&[SILENT, COMMIT, "expect op=X1 reply=PENDING\n"]);
    assert_eq!(
        last(&half),
        "verdict=incomplete exit=2 code=- steps=17 facts=1/2"
    );
}

/// AC-6, Z15 · д: отказ приёма.
#[test]
fn an_expected_refusal_of_the_request_is_passed() {
    let late = "start A=100 B=7 h=51 nocredit=-\nheight none\n";
    let text = full(&[late, OP, "expect op=X1 reply=EXPIRED\n", LIMIT]);
    assert_eq!(run(&text, Mode::Replay).verdict, Verdict::Passed);
}

/// AC-7.
#[test]
fn an_open_operation_at_rest_is_incomplete_even_with_the_fact() {
    let fact = read(&[SILENT, "expect op=X1 reply=ACCEPTED\n"]);
    let open = ending(&fact, at_rest(1));
    assert_eq!(
        last(&open),
        "verdict=incomplete exit=2 code=- steps=17 facts=1/1"
    );
    assert_eq!(ending(&fact, at_rest(0)).verdict, Verdict::Passed);
    let awaited = ending(&read(&[SILENT, "expect code=SET\n"]), at_rest(1));
    assert_eq!(awaited.verdict, Verdict::Violation);
}

/// AC-8, Z15 · е.
#[test]
fn a_stop_counts_only_in_the_expected_cell() {
    let stray = "inject tick=0 to=A body=COMMIT:D:X1\n";
    let hit = "expect stop=A cell=COMMIT:NONE\n";
    let passed = t02(&[stray, hit]);
    assert_eq!(
        last(&passed),
        "verdict=passed exit=0 code=- steps=2 facts=1/1"
    );
    let elsewhere = [
        "expect stop=A cell=COMMIT:READY\n",
        "expect stop=A cell=ABORT:NONE\n",
        "expect stop=B cell=COMMIT:NONE\n",
        CLOSED,
    ];
    for expect in elsewhere {
        let run = t02(&[stray, expect]);
        assert_eq!(
            last(&run),
            "verdict=violation exit=1 code=STOP steps=2 facts=0/1"
        );
        assert!(steps(&run)[1].ends_with(" stop=CELL record=- pos=0/0/0 sent=- code=STOP"));
    }
    // Роль промолчала.
    let silent = t02(&["inject tick=0 to=A body=PENDING:D:X1\n", SILENT, hit]);
    assert_eq!(
        last(&silent),
        "verdict=violation exit=1 code=STOP steps=18 facts=0/1"
    );
    // Остановка там, где ждали, но журналы уже неверны: код — первая неверная проверка.
    let spoiled = [
        "inject tick=10 to=D body=DROP:4\n",
        "inject tick=11 to=A body=ABORT:D:X1\n",
        SILENT,
        "expect stop=A cell=ABORT:COMMIT\n",
    ];
    assert_eq!(code(&t02(&spoiled)), "SET");
    // То же в одном шаге: и клетка не та, и набор записей невозможен.
    let input = read(&[stray, "expect stop=B cell=COMMIT:NONE\n"]);
    let (halted, _) = first(&input, "COMMIT");
    let (_, [a, b, d]) = first(&read(&[SILENT, CLOSED]), "APPLIED");
    let edits = Edits {
        dropped: [3].into(),
        added: Vec::new(),
    };
    let journals = [a, b, edits.apply(&d).unwrap()];
    assert_eq!(code(&one_step(&input, &halted, &journals)), "SET");
}

/// AC-9.
#[test]
fn every_state_of_a_role_is_told_apart() {
    // Начало, подача, роль, клетка.
    let cells = [
        (
            START,
            "tick=0 to=D body=PREPARED:A:X1",
            "D",
            "PREPARED:NONE",
        ),
        (
            START,
            "tick=3 to=D body=APPLIED:A:X1:COMMIT",
            "D",
            "APPLIED:WAIT",
        ),
        (
            START,
            "tick=5 to=D body=APPLIED:B:X1:ABORT",
            "D",
            "APPLIED:COMMIT",
        ),
        (
            POOR,
            "tick=5 to=D body=APPLIED:A:X1:COMMIT",
            "D",
            "APPLIED:ABORT",
        ),
        (START, "tick=0 to=A body=COMMIT:D:X1", "A", "COMMIT:NONE"),
        (START, "tick=0 to=B body=COMMIT:D:X1", "B", "COMMIT:NONE"),
        (
            START,
            "tick=3 to=A body=PREPARE:D:X1:26",
            "A",
            "PREPARE:READY",
        ),
        (
            START,
            "tick=3 to=B body=PREPARE:D:X1:26",
            "B",
            "PREPARE:READY",
        ),
        (POOR, "tick=5 to=A body=COMMIT:D:X1", "A", "COMMIT:REFUSED"),
        (START, "tick=5 to=A body=ABORT:D:X1", "A", "ABORT:COMMIT"),
        (START, "tick=5 to=B body=ABORT:D:X1", "B", "ABORT:COMMIT"),
        (POOR, "tick=13 to=A body=COMMIT:D:X1", "A", "COMMIT:ABORT"),
        (POOR, "tick=5 to=B body=COMMIT:D:X1", "B", "COMMIT:ABORT"),
        (
            START,
            "tick=0 to=K body=IDEMPOTENCY_CONFLICT:D:X1",
            "K",
            "IDEMPOTENCY_CONFLICT:SAVED",
        ),
        (
            START,
            "tick=3 to=K body=EXPIRED:D:X1",
            "K",
            "EXPIRED:ACCEPTED",
        ),
        (START, "tick=28 to=K body=ABORT:D:X1", "K", "ABORT:KNOWN"),
        (START, "tick=30 to=K body=ABORT:D:X1", "K", "ABORT:DONE"),
    ];
    for (start, inject, role, cell) in cells {
        let late = if start == POOR { LATE_ABORT } else { "" };
        let conduct = |cell: &str| {
            let inject = format!("inject {inject}\n");
            let expect = format!("expect stop={role} cell={cell}\n");
            run(
                &full(&[start, OP, late, &inject, &expect, LIMIT]),
                Mode::Replay,
            )
        };
        let hit = conduct(cell);
        assert_eq!(
            hit.verdict,
            Verdict::Passed,
            "{role} {cell}: {}",
            last(&hit)
        );
        let (event, own) = cell.split_once(':').unwrap();
        let party = Party::from_code(role).unwrap();
        for state in states(party).iter().filter(|state| **state != own) {
            let missed = conduct(&format!("{event}:{state}"));
            assert_eq!(missed.verdict, Verdict::Violation, "{role} {cell} {state}");
        }
    }
    // У отказавшей B своя строка: права B зачисления не принимают.
    let refusing = START.replace("nocredit=-", "nocredit=B");
    let late = LATE_ABORT.replace("D:A", "D:B");
    let inject = "inject tick=5 to=B body=COMMIT:D:X1\n";
    let expect = "expect stop=B cell=COMMIT:REFUSED\n";
    let run_b = run(
        &full(&[&refusing, OP, &late, inject, expect, LIMIT]),
        Mode::Replay,
    );
    assert_eq!(run_b.verdict, Verdict::Passed);
    // Две X: клетка — состояние той, о которой событие.
    let second =
        "op X=X2 from=B to=A m=50 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=0\n";
    for (inject, cell) in [
        ("to=A body=ABORT:D:X1", "stop=A cell=ABORT:COMMIT"),
        ("to=A body=COMMIT:D:X2", "stop=A cell=COMMIT:ABORT"),
        ("to=D body=APPLIED:A:X1:ABORT", "stop=D cell=APPLIED:COMMIT"),
        ("to=D body=APPLIED:A:X2:COMMIT", "stop=D cell=APPLIED:ABORT"),
    ] {
        let run = t02(&[
            second,
            &format!("inject tick=10 {inject}\n"),
            &format!("expect {cell}\n"),
        ]);
        assert_eq!(run.verdict, Verdict::Passed, "{inject}: {}", last(&run));
    }
    // Внутреннее событие — тоже имя клетки, хотя верный D в ней не останавливается.
    let check = t02(&[SILENT, "expect stop=D cell=CHECK:WAIT\n"]);
    assert_eq!(check.verdict, Verdict::Violation);
    // Закрытая K пропускает любой ответ.
    let conflict = "inject tick=9 to=K body=IDEMPOTENCY_CONFLICT:D:X1\n";
    let closed = t02(&[
        conflict,
        SILENT,
        "expect stop=K cell=IDEMPOTENCY_CONFLICT:CLOSED\n",
    ]);
    assert_eq!(
        (closed.verdict.clone(), code(&closed)),
        (Verdict::Violation, "STOP")
    );
}

/// AC-10, Z15 · ж.
#[test]
fn a_spoiled_copy_is_seen_by_the_observer_only() {
    let set = "expect code=SET\n";
    let drop = "inject tick=10 to=D body=DROP:4\n";
    let named = t02(&[drop, SILENT, set]);
    assert_eq!(
        last(&named),
        "verdict=passed exit=0 code=SET steps=14 facts=1/1"
    );
    assert!(steps(&named)[13].contains(
        " target=D event=SPOIL X=- cause_ref=inject stop=- record=- pos=2/2/4 sent=- code=SET"
    ));
    let other = t02(&[drop, SILENT, "expect code=SUM\n"]);
    assert_eq!(
        (other.verdict.clone(), code(&other)),
        (Verdict::Violation, "SET")
    );
    let clean = t02(&[SILENT, set]);
    assert_eq!(
        (clean.verdict.clone(), code(&clean)),
        (Verdict::Violation, "-")
    );
    // Два итога, подготовка и отказ.
    for add in [
        "inject tick=10 to=D body=ADD:RESULT:X1:ABORT\n",
        "inject tick=3 to=A body=ADD:REFUSE:X1:INSUFFICIENT\n",
        "inject tick=3 to=B body=ADD:REFUSE:X1:LIMIT\n",
    ] {
        assert_eq!(t02(&[add, SILENT, set]).verdict, Verdict::Passed, "{add}");
    }
    // Итог удалён, пока его никто не применил: первым нарушение даёт шаг A.
    let early = t02(&["inject tick=4 to=D body=DROP:4\n", SILENT, set]);
    assert_eq!(early.verdict, Verdict::Passed);
    let found = steps(&early);
    assert!(found[9].contains(" event=SPOIL ") && found[9].ends_with(" code=OK"));
    assert!(found[10].contains(" target=A event=COMMIT ") && found[10].ends_with(" code=SET"));
    // Записи нет, запись уже удалена, X не привязана.
    for wrong in [
        "inject tick=10 to=D body=DROP:5\n",
        "inject tick=0 to=A body=DROP:1\n",
        "inject tick=2 to=D body=DROP:1\ninject tick=2 to=D body=DROP:1\n",
        "inject tick=0 to=D body=ADD:RESULT:X1:COMMIT\n",
        "inject tick=0 to=B body=ADD:REFUSE:X1:LIMIT\n",
        "inject tick=10 to=D body=ADD:RESULT:X9:COMMIT\n",
    ] {
        let run = t02(&[wrong, SILENT, CLOSED]);
        assert_eq!(run.verdict, invalid(Reason::Spoil), "{wrong}");
        assert!(steps(&run).last().unwrap().ends_with(" code=-"));
    }
}

/// AC-10: место записей при нескольких правках и содержание добавленных.
#[test]
fn edits_keep_their_places_in_the_copy() {
    let text = full(&[
        "start A=100 B=7 h=40 nocredit=-\nheight 1:41\n",
        OP,
        SILENT,
        CLOSED,
        LIMIT,
    ]);
    let input = Input::read(&text).unwrap();
    let mut leader = Leader::new(&input, Mode::Replay).unwrap();
    let mut watch = Watch::new(&input);
    let x1 = OpId(Label::new("X1").unwrap());
    let result = |outcome| Spoil::Result(x1.clone(), outcome);
    let mut edited = false;
    leader
        .run(|_, now| {
            // HEIGHT, BIND и ещё одна запись: правят, затем журнал растёт.
            if !edited && now.d.accepted().unwrap().len() == 3 {
                for spoil in [
                    Spoil::Drop(2),
                    result(Outcome::Abort),
                    result(Outcome::Commit),
                ] {
                    watch.spoil(Role::D, &spoil, now).unwrap();
                }
                for (role, reason) in [
                    (Role::A, types::Reason::Replay),
                    (Role::B, types::Reason::Limit),
                ] {
                    let refuse = Spoil::Refuse(x1.clone(), reason);
                    watch.spoil(role, &refuse, now).unwrap();
                }
                edited = true;
            }
            ControlFlow::Continue(())
        })
        .unwrap();
    let real = leader.journals().d.accepted().unwrap();
    let copy = watch.edits[2].apply(leader.journals().d).unwrap();
    let copy = copy.accepted().unwrap();
    assert_eq!(real.len(), 5);
    let added = |record: &Record, wanted: Basis| {
        let content = Content::Result {
            op_id: x1.clone(),
            basis: wanted,
            height: types::Height(Number::new(41).unwrap()),
        };
        assert_eq!(record.content, content);
    };
    assert_eq!(copy.len(), 6);
    assert_eq!([&copy[0], &copy[1]], [&real[0], &real[2]]);
    added(&copy[2], Basis::Deadline);
    added(&copy[3], Basis::Complete);
    assert_eq!(copy[4..], real[3..]);

    // Отказы: привязка D, своя причина и остатки каждой стороны после её подготовки.
    let journals = leader.journals();
    let sides = [
        (Role::A, journals.a, types::Reason::Replay, [75, 25, 0]),
        (Role::B, journals.b, types::Reason::Limit, [7, 0, 25]),
    ];
    for (place, (role, own, due, units)) in sides.into_iter().enumerate() {
        let copy = watch.edits[place].apply(own).unwrap();
        let refusal = &copy.accepted().unwrap()[1];
        let Content::Refuse {
            binding,
            reason,
            balances,
        } = &refusal.content
        else {
            panic!("{refusal:?}");
        };
        let number = |record: &Record| (record.owner.clone(), record.seq, record.prev);
        // Номер — следующий за подготовкой, как у настоящей записи на этом месте.
        assert_eq!(number(refusal), number(&own.accepted().unwrap()[1]));
        assert_eq!(refusal.owner, label(role));
        assert_eq!((Ok(binding), *reason), (bound(real, &x1), due));
        let balances = [balances.free, balances.reserved, balances.pending_credit];
        assert_eq!(balances.map(|amount| amount.units()), units);
    }
}

/// AC-10: факты считают по настоящим журналам, правку видит только наблюдатель.
#[test]
fn facts_come_from_the_real_journals() {
    // Без последней записи B копия верна: X просто открыта.
    let run = t02(&["inject tick=10 to=B body=DROP:2\n", SILENT, COMMIT]);
    assert_eq!(
        last(&run),
        "verdict=passed exit=0 code=- steps=18 facts=1/1"
    );
    assert!(steps(&run)[13].contains(" event=SPOIL ") && steps(&run)[13].contains(" pos=2/2/4 "));
}

/// AC-7: D поверил поданному «применён», а у A записей нет. Покой открытой X не прячет.
#[test]
fn an_operation_closed_by_words_only_is_still_open() {
    let deaf = "fault channel=D:A from=0 to=5000\n";
    let lie = "inject tick=60 to=D body=APPLIED:A:X1:ABORT\n";
    let start = "start A=100 B=7 h=40 nocredit=-\nheight 40:51\n";
    for (expect, facts) in [("closed=ALL", 0), ("op=X1 reply=ACCEPTED", 1)] {
        let expect = format!("expect {expect}\n");
        let run = run(
            &full(&[start, OP, deaf, lie, SILENT, &expect, LIMIT]),
            Mode::Replay,
        );
        assert_eq!(run.verdict, Verdict::Incomplete, "{}", last(&run));
        assert!(
            last(&run).ends_with(&format!(" facts={facts}/1")),
            "{}",
            last(&run)
        );
        let applied = steps(&run)
            .iter()
            .any(|line| line.contains("target=B event=ABORT"));
        assert!(applied && steps(&run).last().unwrap().contains(" pos=0/"));
        // Покой, а не предел: без лжи D повторял бы ABORT до такта 5000.
        let (_, tick) = steps(&run).last().unwrap().split_once(" tick=").unwrap();
        let tick: u64 = tick.split(' ').next().unwrap().parse().unwrap();
        assert!(tick < 100, "{tick}");
    }
}

/// AC-11: подача выходит после других начальных событий своего такта.
#[test]
fn an_injection_is_numbered_after_the_other_first_events() {
    let start = "start A=100 B=7 h=40 nocredit=-\nheight 0:41\n";
    let row = "request tick=0 method=STATUS key=S1 X=X1 m=- map=5 auth=1 fee=- fee_base=-\n";
    let quorum = "fault quorum=D from=0 to=9\n";
    let fed = "inject tick=0 to=D body=DROP:1\ninject tick=0 to=A body=PENDING:D:X1\n";
    let input = Input::read(&full(&[start, OP, row, quorum, fed, SILENT, CLOSED, LIMIT])).unwrap();
    let mut names = Vec::new();
    let mut leader = Leader::new(&input, Mode::Replay).unwrap();
    leader
        .run(|step, _| {
            names.push((step.order, step.event.name()));
            ControlFlow::Continue(())
        })
        .unwrap();
    let first = [
        (1, "SUBMIT"),
        (2, "SUBMIT"),
        (3, "HEIGHT"),
        (4, "QUORUM_DOWN"),
        (6, "SPOIL"),
        (7, "PENDING"),
    ];
    assert_eq!(names[..6], first);
}

/// AC-11: подача без реакции ничего не сдвигает.
#[test]
fn an_injected_message_takes_no_key_no_fate_and_no_answer() {
    let input = |inject: &str, seed: u64| {
        let head = HEAD.replace("seed=-", &format!("seed={seed}"));
        head + &[START, OP, inject, CLOSED, LIMIT].concat()
    };
    let decisions = |run: &Run| {
        let lines = run.trace.as_ref().unwrap().lines();
        let lines = lines.filter(|line| line.starts_with("decision "));
        lines.map(str::to_owned).collect::<Vec<_>>()
    };
    for seed in 1..=50 {
        for mode in [Mode::Draw, Mode::Replay] {
            let plain = run(&input("", seed), mode);
            let fed = run(&input("inject tick=1 to=A body=PENDING:D:X1\n", seed), mode);
            assert_eq!(fed.verdict, Verdict::Passed, "{seed}");
            assert_eq!(steps(&fed).len(), steps(&plain).len() + 1);
            assert_eq!(decisions(&fed), decisions(&plain), "{seed}");
        }
    }
}

/// AC-11: правка не событие роли.
#[test]
fn a_spoil_does_not_move_the_stop_of_the_role() {
    // Первое событие B — PREPARE, второе — COMMIT. Правка стоит между ними.
    let fault = "fault stop=B event=2 point=1 for=5\n";
    let place = |run: &Run| {
        let found = steps(run)
            .into_iter()
            .find(|line| line.contains(" stop=1 "));
        let line = found.unwrap().to_owned();
        let (_, rest) = line.split_once(" target=").unwrap();
        rest.split_once(" cause_ref=").unwrap().0.to_owned()
    };
    let plain = t02(&[fault, SILENT, CLOSED]);
    let spoil = "inject tick=3 to=B body=ADD:REFUSE:X1:LIMIT\n";
    let input = read(&[fault, spoil, SILENT, CLOSED]);
    // Без наблюдателя: он остановил бы прогон на самой правке.
    let mut leader = Leader::new(&input, Mode::Replay).unwrap();
    let mut found = Vec::new();
    leader
        .run(|step, _| {
            found.push((step.event.name(), step.event.target(), step.stop));
            ControlFlow::Continue(())
        })
        .unwrap();
    assert!(found.contains(&("SPOIL", Party::B, None)));
    let stopped: Vec<_> = found.iter().filter(|(.., stop)| stop.is_some()).collect();
    assert_eq!(stopped, [&("COMMIT", Party::B, Some(Point::Nothing))]);
    assert_eq!(place(&plain), "B event=COMMIT X=X1");
}

/// AC-11: привязка в поданном PREPARE та же, что у D.
#[test]
fn an_injected_prepare_carries_the_binding_of_the_decider() {
    let first = "inject tick=2 to=A body=PREPARE:D:X1:25\n";
    let run = t02(&[first, SILENT, COMMIT]);
    assert_eq!(run.verdict, Verdict::Passed, "{}", last(&run));
    assert!(
        steps(&run)[2]
            .contains(" target=A event=PREPARE X=X1 cause_ref=inject stop=- record=PREPARE ")
    );
}

/// AC-12.
#[test]
fn a_run_with_injections_is_replayed_byte_for_byte() {
    let seeded = |body: &[&str]| {
        let text = full(&[START, OP, &body.concat(), LIMIT]);
        text.replace("seed=-", "seed=7")
    };
    let unused = "decision key=COMMIT:D:A:X1:99 lost=0 delay=1 copy=-\n";
    let spoil = "inject tick=300 to=D body=DROP:4\n";
    let pending = "inject tick=1 to=B body=PENDING:D:X1\n";
    let process = "fault process=3\n";
    for (body, exit) in [
        (&[pending, CLOSED][..], 0),
        (&[pending, spoil, "expect code=SET\n"], 0),
        (&[process, pending, spoil, CLOSED], 1),
        (&[unused, pending, CLOSED], 3),
        (&["inject tick=0 to=A body=COMMIT:D:X1\n", CLOSED], 1),
        (&["expect code=SETS\n"], 3),
    ] {
        let drawn = run(&seeded(body), Mode::Draw);
        assert_eq!(drawn.verdict.exit(), exit, "{body:?}: {}", last(&drawn));
        let input = trace::input(drawn.trace.as_ref().unwrap()).unwrap();
        let again = conduct(&input, Mode::Replay);
        assert_eq!(again.trace, drawn.trace, "{body:?}");
        assert_eq!(again.verdict, drawn.verdict);
        let injects = body
            .iter()
            .filter(|line| line.starts_with("inject"))
            .count();
        let marked = |line: &&&str| line.contains(" cause_ref=inject ");
        let found = steps(&drawn).iter().filter(marked).count();
        if drawn.verdict.exit() != 3 {
            assert_eq!(found, injects, "{body:?}");
        }
    }
}

/// AC-13: операции и отказы ORV-02 своего seed.
#[test]
fn three_hundred_random_runs_pass_and_repeat() {
    let mut losses = 0;
    for seed in 1..=300 {
        let mut input = read(&[CLOSED]);
        let drawn = draw_run(&mut SplitMix64::new(seed));
        input.seed = Some(seed);
        input.heights = simulator::input::Heights::Y1;
        input.ops = Vec::<Operation>::from(drawn.ops);
        let stops = drawn.stops.into_iter().map(Fault::Stop);
        input.faults = stops.chain(drawn.quorum.map(Fault::Quorum)).collect();
        let first = conduct(&input, Mode::Draw);
        assert_eq!(first.verdict, Verdict::Passed, "{seed}: {}", last(&first));
        let text = first.trace.clone().unwrap();
        losses += text.matches("@lost").count();
        let again = conduct(&trace::input(&text).unwrap(), Mode::Replay);
        assert_eq!(first.confirm(&again).verdict, Verdict::Passed, "{seed}");
    }
    assert!(losses > 0);
}

/// AC-14: последняя строка целиком. Вид остальных строк сверяет `simulator`.
#[test]
fn the_last_line_is_exact() {
    let line = |body: &[&str], limit: &str| {
        let text = full(&[START, OP, &body.concat(), limit]);
        let run = run(&text, Mode::Replay);
        assert!(run.trace.as_ref().unwrap().ends_with('\n'));
        last(&run).to_owned()
    };
    assert_eq!(
        line(&[SILENT, COMMIT], LIMIT),
        "verdict=passed exit=0 code=- steps=17 facts=1/1"
    );
    let stray = "inject tick=0 to=A body=COMMIT:D:X1\n";
    assert_eq!(
        line(&[stray, COMMIT], LIMIT),
        "verdict=violation exit=1 code=STOP steps=2 facts=0/1"
    );
    assert_eq!(
        line(&[SILENT, COMMIT, CLOSED], "limit steps=8 ticks=5000\n"),
        "verdict=incomplete exit=2 code=- steps=8 facts=0/2"
    );
    assert_eq!(
        line(&["expect code=SETS\n"], LIMIT),
        "verdict=invalid exit=3 code=- steps=0 facts=0/1"
    );
}

/// orvion-kls.26, AC-1: сбой берут из самого шага.
#[test]
fn a_failure_names_the_step_but_not_its_number_or_operation() {
    // D записал итог, а учтённых PREPARED в его журнале нет: Z09.
    let input = read(&[SILENT, CLOSED]);
    let mut found = None;
    let mut leader = Leader::new(&input, Mode::Replay).unwrap();
    leader
        .run(|step, now| {
            if step.record != Some(RecordKind::Result) {
                return ControlFlow::Continue(());
            }
            found = Some((step.clone(), [now.a, now.b, now.d].map(Journal::clone)));
            ControlFlow::Break(())
        })
        .unwrap();
    let (step, [a, b, d]) = found.unwrap();
    let edits = Edits {
        dropped: [1].into(),
        added: Vec::new(),
    };
    let journals = [a, b, edits.apply(&d).unwrap()];
    let failed = one_step(&input, &step, &journals);
    assert_eq!(failed.verdict, Verdict::Violation);
    let set = Failure::Step {
        code: Check::Set,
        role: Party::D,
        record: Some(RecordKind::Result),
        cell: None,
    };
    assert_eq!(failed.failure, Some(set));

    // Остановка роли: другая X и другой шаг дают тот же сбой.
    let stopped = |state| Failure::Step {
        code: Check::Stop,
        role: Party::A,
        record: None,
        cell: Some(("COMMIT", state)),
    };
    let stray = t02(&["inject tick=0 to=A body=COMMIT:D:X1\n", CLOSED]);
    let other = OP.replace("X1", "X2").replace("K1", "K2");
    let later = t02(&[&other, "inject tick=1 to=A body=COMMIT:D:X2\n", CLOSED]);
    assert!(stray.steps < later.steps);
    assert_eq!(stray.failure, Some(stopped("NONE")));
    assert_eq!(later.failure, stray.failure);

    // Клетка без X.
    let (mut step, journals) = first(&input, "PREPARE");
    step.event = Event::Restart(Role::A);
    step.record = None;
    step.sent.clear();
    step.halt = Some(Halt::Ledger(Stop::Owner));
    let halted = one_step(&input, &step, &journals);
    let nameless = Failure::Step {
        code: Check::Stop,
        role: Party::A,
        record: None,
        cell: Some(("RESTART", "-")),
    };
    assert_eq!(halted.failure, Some(nameless));
}

/// orvion-kls.26, AC-1: сбои без кода и прогоны без сбоя.
#[test]
fn a_failure_without_a_code_has_its_own_name() {
    let short = full(&[START, OP, SILENT, CLOSED, "limit steps=8 ticks=5000\n"]);
    assert_eq!(run(&short, Mode::Replay).failure, Some(Failure::Limit));
    for expect in ["expect code=SUM\n", "expect stop=A cell=COMMIT:NONE\n"] {
        assert_eq!(t02(&[SILENT, expect]).failure, Some(Failure::Absent));
    }
    // Открытая X раньше факта, которого тоже нет.
    for expect in [CLOSED, COMMIT] {
        let open = ending(&read(&[SILENT, expect]), at_rest(1));
        assert_eq!(open.failure, Some(Failure::Open));
    }
    assert_eq!(t02(&[SILENT, COMMIT]).failure, None);
    let stray = "inject tick=0 to=A body=COMMIT:D:X1\n";
    let expected = t02(&[stray, "expect stop=A cell=COMMIT:NONE\n"]);
    assert_eq!(
        (expected.verdict, expected.failure),
        (Verdict::Passed, None)
    );
    let unused = t02(&["decision key=ASK:K:B:X1:9 lost=0 delay=1 copy=-\n", CLOSED]);
    assert_eq!((unused.verdict.exit(), unused.failure), (3, None));
    let spoiled = t02(&["inject tick=0 to=A body=DROP:1\n", CLOSED]);
    assert_eq!(
        (spoiled.verdict, spoiled.failure),
        (invalid(Reason::Spoil), None)
    );
    // Сбой пропадает вместе с доверием к прогону.
    let failed = t02(&[SILENT, "expect code=SUM\n"]).confirm(&t02(&[CLOSED]));
    assert_eq!(
        (failed.verdict, failed.failure),
        (invalid(Reason::Trace), None)
    );
}

/// orvion-kls.26, AC-1: первый факт, которого нет, и то, что было вместо него.
#[test]
fn a_missing_fact_is_told_by_what_was_there_instead() {
    let missing = |body: &[&str]| match t02(body).failure {
        Some(Failure::Fact {
            expect,
            row,
            instead,
        }) => (expect, row, instead),
        other => panic!("{body:?} {other:?}"),
    };
    let instead = |body: &[&str]| missing(body).2;
    let abort = "expect X=X1 result=ABORT A=75 B=32 records=2/2/4\n";
    assert_eq!(instead(&[SILENT, abort]), Some("COMMIT".into()));
    // Итог верен: другое число записей и другие остатки — разные сбои.
    let nine = "expect X=X1 result=COMMIT A=75 B=32 records=2/2/9\n";
    let four = instead(&[SILENT, nine]);
    let status = "request tick=5 method=STATUS key=S1 X=X1 m=- map=5 auth=1 fee=- fee_base=-\n";
    let five = instead(&[status, SILENT, nine]);
    assert!(four.is_some() && five.is_some());
    assert_ne!(four, five);
    let refund = "op X=X2 from=B to=A m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=0\n";
    let richer = refund.replace("m=5 ", "m=4 ");
    assert_ne!(
        instead(&[refund, SILENT, nine]),
        instead(&[&richer, SILENT, nine])
    );
    // Верный факт перед пропавшим в сбой не входит.
    let wrong = "expect op=X1 reply=PENDING\n";
    let (expect, row, got) = missing(&[SILENT, COMMIT, wrong, nine]);
    assert_eq!(expect, read(&[wrong]).expects[0]);
    assert_eq!((row, got), (None, Some("ACCEPTED".into())));
    let deaf = "fault channel=D:K from=0 to=5000\n";
    let fed = "inject tick=3 to=K body=ACCEPTED:D:X1\n";
    let nothing = instead(&[deaf, fed, SILENT, "expect op=X1 reply=ACCEPTED\n"]);
    assert_eq!(nothing, None);

    // Строка `request` — сама строка, а не её номер.
    let before = status.replace("S1", "S0");
    let pending = |number| format!("expect request={number} reply=PENDING\n");
    let second = missing(&[&before, status, SILENT, &pending(2)]);
    assert_eq!(second, missing(&[status, SILENT, &pending(1)]));
    assert_eq!(second.1, read(&[status, CLOSED]).requests.pop());
    assert_eq!(second.2, Some("COMMIT".into()));
    assert_ne!(second, missing(&[&before, SILENT, &pending(1)]));
    // Первым пришёл верный ответ, затем другой: называют другой.
    let row = "request tick=0 method=REQUEST key=Q1 X=X1 m=25 map=5 auth=0 fee=0 fee_base=0\n";
    let own = "decision key=REQUEST:K:D:X1:1 lost=0 delay=5 copy=-\n";
    let copies = "decision key=REQUEST:K:D:X1:2 lost=0 delay=1 copy=9\n";
    let two = |reply: &str| {
        let expect = format!("expect request=1 reply={reply}\n");
        instead(&[row, own, copies, SILENT, &expect])
    };
    let replies = (two("AUTH"), two("ACCEPTED"));
    assert_eq!(replies, (Some("ACCEPTED".into()), Some("AUTH".into())));
}
