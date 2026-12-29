//! Поддельные источники и логическое время. Настоящие часы читает только последняя часть.

use crate::machine::{self, Source};
use crate::{Answer, Clock, NoTime, Reading};
use std::thread::sleep;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// 2027-01-15 12:00:00 UTC, далеко от рубежа месяца.
const START: u64 = 1_800_014_400;
/// 2027-02-01 00:00:00 UTC.
const FEBRUARY: u64 = 1_801_440_000;
const NS: Duration = Duration::from_nanos(1);

fn ms(value: u64) -> Duration {
    Duration::from_millis(value)
}

fn secs(value: u64) -> Duration {
    Duration::from_secs(value)
}

/// Показания через `passed` после начала проверки. Счётчик в начале показывал 100 с.
fn since(utc: Duration, passed: Duration) -> Reading {
    Reading {
        count: secs(100) + passed,
        slept: secs(7),
        system: utc + passed,
    }
}

fn at(passed: Duration) -> Reading {
    since(secs(START), passed)
}

/// Ответ источника, чьи часы впереди верных на `ahead`, при проверке в миг `utc`.
fn answer_at(utc: Duration, ahead: Duration, error: Duration) -> Option<Answer> {
    Some(Answer {
        zero: utc + ahead - secs(100),
        error,
    })
}

fn answer(ahead: Duration, error: Duration) -> Option<Answer> {
    answer_at(secs(START), ahead, error)
}

/// Часы после проверки двух источников без расхождения, начатой в миг `utc`.
fn checked_at(utc: Duration) -> Clock {
    let mut clock = Clock::default();
    let one = answer_at(utc, ms(0), ms(100));
    clock
        .check(since(utc, ms(0)), &[("a", one), ("b", one)])
        .unwrap();
    clock
}

fn checked() -> Clock {
    checked_at(secs(START))
}

#[test]
fn no_time_before_the_first_check() {
    assert_eq!(Clock::default().time(at(ms(0))), Err(NoTime::NotChecked));
}

#[test]
fn time_is_the_midpoint_and_the_bound_adds_error_and_spread() {
    let mut clock = Clock::default();
    let answers = [("a", answer(ms(0), ms(40))), ("b", answer(ms(60), ms(100)))];
    clock.check(at(ms(0)), &answers).unwrap();
    let time = clock.time(at(ms(0))).unwrap();
    assert_eq!((time.unix_ms, time.error), (START * 1000 + 30, ms(160)));
}

#[test]
fn spread_and_source_error_pass_at_the_limit_only() {
    for (ahead, error, result) in [
        (ms(100), ms(100), Ok(())),
        (ms(100) + NS, ms(100), Err(NoTime::Spread)),
        (ms(100), ms(100) + NS, Err(NoTime::SourceError)),
    ] {
        let mut clock = Clock::default();
        let answers = [("a", answer(ms(0), ms(10))), ("b", answer(ahead, error))];
        assert_eq!(clock.check(at(ms(0)), &answers), result);
        assert_eq!(clock.time(at(ms(0))).map(|_| ()), result);
    }
    // Все три слагаемых на пределе дают 0,25 с.
    let mut clock = Clock::default();
    let answers = [
        ("a", answer(ms(0), ms(100))),
        ("b", answer(ms(100), ms(100))),
    ];
    clock.check(at(ms(0)), &answers).unwrap();
    assert_eq!(clock.time(at(secs(600))).unwrap().error, ms(250));
}

type Answers<'a> = &'a [(&'a str, Option<Answer>)];

#[test]
fn every_configured_source_must_answer() {
    let good = answer(ms(0), ms(10));
    let cases: [(Answers, NoTime); 5] = [
        (&[], NoTime::FewSources),
        (&[("a", good)], NoTime::FewSources),
        (&[("a", good), ("a", good)], NoTime::FewSources),
        (&[("a", good), ("b", None)], NoTime::Missing),
        (&[("a", good), ("b", good), ("c", None)], NoTime::Missing),
    ];
    for (answers, reason) in cases {
        let mut clock = checked();
        assert_eq!(clock.check(at(ms(0)), answers), Err(reason));
        // Прежняя удачная проверка снята.
        assert_eq!(clock.time(at(ms(0))), Err(reason));
    }
}

#[test]
fn a_check_lives_ten_minutes_and_drifts_50_ms() {
    let clock = checked();
    assert_eq!(clock.time(at(ms(0))).unwrap().error, ms(100));
    assert_eq!(clock.time(at(secs(300))).unwrap().error, ms(125));
    assert_eq!(clock.time(at(secs(600))).unwrap().error, ms(150));
    assert_eq!(clock.time(at(secs(600) + NS)), Err(NoTime::Stale));
}

#[test]
fn sleep_needs_a_new_check() {
    let clock = checked();
    let mut now = at(secs(1));
    now.slept += ms(10);
    assert!(clock.time(now).is_ok());
    now.slept += NS;
    assert_eq!(clock.time(now), Err(NoTime::Slept));
}

#[test]
fn system_clock_never_changes_the_value_and_a_jump_ahead_needs_a_check() {
    let clock = checked();
    let same = clock.time(at(secs(1))).unwrap();
    let mut now = at(secs(1));
    now.system -= secs(3600);
    assert_eq!(clock.time(now), Ok(same));
    now.system = at(secs(1)).system + ms(100);
    assert_eq!(clock.time(now), Ok(same));
    now.system += NS;
    assert_eq!(clock.time(now), Err(NoTime::Jumped));
}

#[test]
fn a_check_does_not_outlive_its_month() {
    let before = secs(FEBRUARY - 30);
    let clock = checked_at(before);
    assert!(clock.time(since(before, secs(29) - NS)).is_ok());
    assert_eq!(clock.time(since(before, secs(29))), Err(NoTime::Month));
    // Проверка, начатая ближе секунды после рубежа, тоже не годится.
    let early = secs(FEBRUARY) + ms(999);
    assert_eq!(
        checked_at(early).time(since(early, ms(0))),
        Err(NoTime::Month)
    );
    let after = secs(FEBRUARY + 1);
    assert!(checked_at(after).time(since(after, ms(0))).is_ok());
}

#[test]
fn month_ends_follow_the_calendar() {
    // Полночь перед 29 февраля 2028 года — не рубеж, перед 1 марта и 1 января — рубеж.
    for (midnight, result) in [
        (1_835_395_200, Ok(())),
        (1_835_481_600, Err(NoTime::Month)),
        (1_798_761_600, Err(NoTime::Month)),
    ] {
        let before = secs(midnight - 30);
        let now = since(before, secs(60));
        assert_eq!(checked_at(before).time(now).map(|_| ()), result);
    }
}

// Опрос клиента. Вместо chronyd — оболочка, которая видит те же аргументы.

/// Отвечает, только если опрос идёт с NTS и пределом расстояния.
const CLIENT: &str = r#"
case "$*" in
"-Q -t 10 server a.test iburst nts maxsamples 4 maxdistance 0.09 extra line") fix=0.020000 ;;
"-Q -t 10 server b.test iburst nts maxsamples 4 maxdistance 0.09 extra line") fix=0.060000 ;;
*) echo "No suitable source for synchronisation" >&2; exit 1 ;;
esac
echo "2027-01-15T12:00:00Z chronyd version 4.9 starting" >&2
echo "2027-01-15T12:00:03Z System clock wrong by $fix seconds (ignored)" >&2
"#;

const SOURCES: [Source; 2] = [
    Source {
        operator: "a",
        server: "a.test",
    },
    Source {
        operator: "b",
        server: "b.test",
    },
];

fn system() -> Duration {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap()
}

#[test]
fn client_corrections_give_the_time() {
    let mut clock = Clock::default();
    let chronyd = ["/bin/sh", "-c", CLIENT, "chronyd"];
    machine::check(&mut clock, &chronyd, &SOURCES, &["extra line"]).unwrap();
    let time = clock.time(machine::read()).unwrap();
    let expected = (system() + ms(40)).as_millis() as u64;
    assert!(time.unix_ms.abs_diff(expected) < 1_000, "{time:?}");
    // Расхождение 40 мс держится с точностью до неодновременного чтения часов.
    assert!(time.error.abs_diff(ms(140)) < ms(10), "{time:?}");
}

#[test]
fn a_failed_or_unclear_client_is_a_missing_source() {
    for script in [
        "exit 1",
        "echo 'System clock wrong by 0.1 seconds (ignored)' >&2; exit 1",
        "echo 'No suitable source for synchronisation' >&2",
        "echo 'System clock wrong by nan seconds (ignored)' >&2",
        "echo 'System clock wrong by 1e30 seconds (ignored)' >&2",
        "echo 'System clock wrong by 0.1 seconds (step)' >&2",
    ] {
        let mut clock = Clock::default();
        let chronyd = ["/bin/sh", "-c", script, "chronyd"];
        let result = machine::check(&mut clock, &chronyd, &SOURCES, &[]);
        assert_eq!(result, Err(NoTime::Missing), "{script}");
    }
    let mut clock = Clock::default();
    let result = machine::check(&mut clock, &["/nonexistent/chronyd"], &SOURCES, &[]);
    assert_eq!(result, Err(NoTime::Missing));
}

#[test]
fn a_poll_fails_when_the_system_clock_moves_or_the_device_sleeps() {
    let before = at(ms(0));
    let after = |drift: Duration, slept: Duration| {
        let mut after = at(secs(5));
        after.system += drift;
        after.slept += slept;
        after
    };
    let zero = |behind, after| machine::answer(before, after, behind, ms(500)).map(|a| a.zero);
    let true_zero = secs(START) - secs(100);
    assert_eq!(zero(true, after(ms(10), ms(10))), Some(true_zero + ms(510)));
    assert_eq!(zero(false, after(ms(0), ms(0))), Some(true_zero - ms(500)));
    assert_eq!(zero(true, after(ms(10) + NS, ms(0))), None);
    assert_eq!(zero(true, after(ms(0), ms(10) + NS)), None);
    let mut back = after(ms(0), ms(0));
    back.system -= ms(10) + NS;
    assert_eq!(zero(true, back), None);
}

// Настоящие часы этой машины: macOS здесь, Linux в ci/vm.sh.

#[test]
fn machine_clocks_count_and_see_no_sleep_while_awake() {
    let first = machine::read();
    sleep(ms(200));
    let second = machine::read();
    let passed = second.count - first.count;
    assert!(passed >= ms(195) && passed < secs(60), "{passed:?}");
    assert!(
        second.slept.abs_diff(first.slept) <= ms(10),
        "{first:?} {second:?}"
    );
    assert!(second.system.abs_diff(system()) < secs(1), "{second:?}");
}
