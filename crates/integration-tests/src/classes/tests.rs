//! Ожидаемые классы выведены из входа по docs/d4/a19-verification.md#set-verdict: все сообщения идут такт.
//! Набор сверяют целиком, поэтому каждый случай показывает и классы, которых прогон не даёт.

use simulator::fates::Mode;

use super::*;
use crate::verdict::run;

const START: &str = "start A=100 B=7 h=40 nocredit=-\n";
const NONE: &str = "height none\n";
const OP: &str =
    "op X=X1 from=A to=B m=25 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n";
/// С ним K повторяет только непринятый запрос.
const SILENT: &str = "control silent=K\n";

fn profile(profile: &str, parts: &[&str]) -> Vec<&'static str> {
    let head = format!("trace_v=1 scenario=T profile={profile} queue=Y1 seed=-\n");
    let tail = "expect closed=ALL\nlimit steps=5000 ticks=5000\n";
    let text = head + &parts.concat() + tail;
    let run = run(&text, Mode::Replay);
    assert_eq!(run.verdict.exit(), 0, "{text}{:?}", run.verdict);
    let mut classes: Vec<_> = run.classes.into_iter().collect();
    classes.sort_by_key(|class| CLASSES.iter().position(|name| name == class).unwrap());
    classes
}

/// Перевод T02 и эти строки после `op`.
fn t02(lines: &str) -> Vec<&'static str> {
    profile("M1", &[START, NONE, OP, lines, SILENT])
}

fn has(classes: &[&str], class: &str) -> bool {
    classes.contains(&class)
}

#[test]
fn the_side_that_applies_first_is_named_by_its_part_in_the_operation() {
    assert_eq!(t02(""), ["COMMIT", "COMMIT_FROM_FIRST"]);
    let late = "decision key=COMMIT:D:A:X1:1 lost=0 delay=2 copy=-\n";
    assert_eq!(t02(late), ["COMMIT", "COMMIT_TO_FIRST"]);
    // B платит 5 и применяет первой, потом второй.
    let back = "op X=X1 from=B to=A m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n";
    let swapped = |lines| profile("M1", &[START, NONE, back, lines, SILENT]);
    assert_eq!(swapped(late), ["COMMIT", "COMMIT_FROM_FIRST"]);
    assert_eq!(swapped(""), ["COMMIT", "COMMIT_TO_FIRST"]);
}

#[test]
fn an_abort_is_split_by_its_basis() {
    let poor = "start A=10 B=7 h=40 nocredit=-\n";
    let refused = |lines| profile("M1", &[poor, NONE, OP, lines, SILENT]);
    assert_eq!(
        refused(""),
        ["ABORT_REFUSAL", "ABORT_FROM_FIRST", "INSUFFICIENT"]
    );
    assert_eq!(
        refused("decision key=ABORT:D:A:X1:1 lost=0 delay=2 copy=-\n"),
        ["ABORT_REFUSAL", "ABORT_TO_FIRST", "INSUFFICIENT"]
    );
    let deadline = "fault channel=B:D from=0 to=60\n";
    assert_eq!(
        profile("M1", &[START, "height 40:51\n", OP, deadline, SILENT]),
        ["ABORT_DEADLINE", "ABORT_FROM_FIRST", "LOST"]
    );
}

#[test]
fn a_refusal_is_split_by_its_reason() {
    let second = |amount, key, tick| {
        format!(
            "op X=X2 from=A to=B m={amount} fee=0 fee_base=0 fee_limit=0 T=50 replay_key={key} tick={tick}\n"
        )
    };
    let with = |class| {
        let commit = ["COMMIT", "ABORT_REFUSAL", "COMMIT_FROM_FIRST"];
        [&commit[..], &["ABORT_FROM_FIRST", class]].concat()
    };
    // Свободно 75. Пока X1 держит 25, их хватило бы на 80, потом уже нет.
    assert_eq!(t02(&second(80, "K2", 0)), with("CONFLICT"));
    assert_eq!(t02(&second(80, "K2", 20)), with("INSUFFICIENT"));
    // Ключ занят подготовкой X1, затем израсходован.
    assert_eq!(t02(&second(5, "K1", 0)), with("REPLAY"));
    assert_eq!(t02(&second(5, "K1", 20)), with("REPLAY"));

    let expired = OP.replace("T=50", "T=39");
    assert_eq!(profile("M1", &[START, NONE, &expired, SILENT]), ["EXPIRED"]);
    // Отказы, которых в таблице нет.
    let dear = OP.replace(
        "fee=0 fee_base=0 fee_limit=0",
        "fee=10 fee_base=5 fee_limit=9",
    );
    let none: [&str; 0] = [];
    assert_eq!(profile("M3", &[START, NONE, &dear, SILENT]), none);
    let closed = START.replace("nocredit=-", "nocredit=B");
    assert_eq!(
        profile("M1", &[&closed, NONE, OP, SILENT]),
        ["ABORT_REFUSAL", "ABORT_FROM_FIRST"]
    );
}

/// Кто отправитель, решает операция этой X, а не другая.
#[test]
fn two_operations_in_opposite_directions_keep_their_senders() {
    let back = "op X=X2 from=B to=A m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=0\n";
    assert_eq!(
        t02(back),
        ["COMMIT", "COMMIT_FROM_FIRST", "COMMIT_TO_FIRST"]
    );
}

/// Две X с одним итогом — тот же набор классов.
#[test]
fn two_operations_with_one_outcome_give_one_class() {
    let second = "op X=X2 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=0\n";
    assert_eq!(t02(second), ["COMMIT", "COMMIT_FROM_FIRST"]);
}

#[test]
fn a_loss_and_a_second_copy_are_apart() {
    let fate = |fate: &str| t02(&format!("decision key=PREPARE:D:A:X1:1 {fate}\n"));
    let commit = ["COMMIT", "COMMIT_FROM_FIRST"];
    assert_eq!(
        fate("lost=0 delay=1 copy=3"),
        [&commit[..], &["COPY"]].concat()
    );
    assert_eq!(
        fate("lost=1 delay=1 copy=-"),
        [&commit[..], &["LOST"]].concat()
    );
    assert_eq!(
        fate("lost=1 delay=1 copy=3"),
        [&commit[..], &["LOST", "COPY"]].concat()
    );
}

/// Пятнадцать пар, каждая своя. Остановка на первом событии роли.
#[test]
fn every_role_and_point_has_its_own_class() {
    for (place, role) in ["A", "B", "D"].into_iter().enumerate() {
        for point in 1..=5 {
            let classes = t02(&format!("fault stop={role} event=1 point={point} for=1\n"));
            let stops: Vec<_> = classes.iter().filter(|c| c.starts_with("STOP_")).collect();
            assert_eq!(
                stops,
                [&CLASSES[STOPS + 5 * place + point - 1]],
                "{classes:?}"
            );
            assert_eq!(*stops[0], format!("STOP_{role}{point}"));
        }
    }
    // A принимает только PREPARE и COMMIT: до двенадцатого события не доходит.
    assert_eq!(
        t02("fault stop=A event=12 point=1 for=1\n"),
        ["COMMIT", "COMMIT_FROM_FIRST"]
    );
}

/// Точка 3 у события без записи: повтор ASK запись не даёт, а остановка есть.
#[test]
fn a_point_counts_without_a_record() {
    let ask = "fault stop=A event=3 point=3 for=1\n";
    let classes = profile("M1", &[START, NONE, OP, ask]);
    assert_eq!(classes, ["COMMIT", "COMMIT_FROM_FIRST", "STOP_A3"]);
}

/// D останавливается на REQUEST (такт 1), K повторяет его на такте 25, он идёт такт.
#[test]
fn a_message_counts_as_standing_only_before_the_restart() {
    let stopped = |length: u32, more: &str| {
        t02(&format!(
            "fault stop=D event=1 point=1 for={length}\n{more}"
        ))
    };
    assert!(!has(&stopped(24, ""), "STANDING"));
    // Второй REQUEST приходит на такте 26, RESTART — на такте 27.
    assert!(has(&stopped(26, ""), "STANDING"));

    // D вернулся на такте 4, но кворума нет до такта 30.
    let quorum = "fault quorum=D from=2 to=30\n";
    let returned = stopped(3, quorum);
    assert!(
        has(&returned, "QUORUM") && !has(&returned, "STANDING"),
        "{returned:?}"
    );
    let still = stopped(28, quorum);
    assert!(
        has(&still, "QUORUM") && has(&still, "STANDING"),
        "{still:?}"
    );
    // D не останавливался, а сообщения без кворума пропали.
    let alone = t02("fault quorum=D from=1 to=30\n");
    assert!(
        has(&alone, "QUORUM") && !has(&alone, "STANDING"),
        "{alone:?}"
    );
}

/// PREPARE останавливает A или B на такте 2. Копия PREPARE приходит на такте 4.
#[test]
fn every_role_can_stand() {
    for role in ["A", "B"] {
        let lines = |length| {
            t02(&format!(
                "decision key=PREPARE:D:{role}:X1:1 lost=0 delay=1 copy=3\n\
                 fault stop={role} event=1 point=1 for={length}\n"
            ))
        };
        assert!(has(&lines(3), "STANDING"), "{role}");
        assert!(!has(&lines(1), "STANDING"), "{role}");
    }
}

/// D стоит с такта 1 до такта 4, высота 41 выходит из очереди на такте 2.
#[test]
fn a_height_at_a_standing_role_is_not_a_message() {
    let stop = "fault stop=D event=1 point=1 for=3\n";
    let classes = profile("M1", &[START, "height 2:41\n", OP, stop, SILENT]);
    assert_eq!(classes, ["COMMIT", "COMMIT_FROM_FIRST", "STOP_D1"]);
}

#[test]
fn the_names_are_different() {
    let names: BTreeSet<_> = CLASSES.into_iter().collect();
    assert_eq!(names.len(), CLASSES.len());
}
