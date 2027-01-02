//! Клетки таблицы решения и срок — из docs/d3/a10-ledger.md#decider и #deadline.
//! AC-9: каждую предложенную переходом запись принимает `Ledger::accept`, это делает `apply`.

use types::{OpId, Outcome, Reason};

use super::*;
use crate::intake::tests::{
    accept, apply, bound, c1, decider, height, label, m1, number, settings, x,
};
use crate::message::ToParticipant;
use crate::record::{Basis, Content, Verdict};

const REFUSED: Verdict = Verdict::Refused(Reason::Recipient);

fn evidence(participant: &str, verdict: Verdict) -> ToDecider {
    ToDecider::Evidence {
        op_id: x(),
        participant: label(participant),
        verdict,
    }
}

fn applied(participant: &str, outcome: Outcome) -> ToDecider {
    ToDecider::Applied {
        op_id: x(),
        participant: label(participant),
        outcome,
    }
}

fn ask_outcome(participant: &str) -> ToDecider {
    ToDecider::AskOutcome {
        op_id: x(),
        participant: label(participant),
    }
}

fn run(ledger: &Ledger, event: Event) -> Result<Step<FromDecider>, Stop> {
    step(ledger, &settings(), event)
}

fn on_message(ledger: &Ledger, message: &ToDecider) -> Result<Step<FromDecider>, Stop> {
    run(ledger, Event::Message(message.clone()))
}

fn on_height(ledger: &Ledger, new: u64) -> Result<Step<FromDecider>, Stop> {
    run(ledger, Event::Height(height(new)))
}

fn check_result(ledger: &Ledger, op_id: &OpId) -> Result<Step<FromDecider>, Stop> {
    run(ledger, Event::Check(op_id.clone()))
}

fn timeout(ledger: &Ledger, op_id: &OpId, answered: &[&str]) -> Result<Step<FromDecider>, Stop> {
    let op_id = op_id.clone();
    let applied = answered.iter().map(|p| label(p)).collect();
    run(ledger, Event::Timeout { op_id, applied })
}

/// Шаг по сообщению с принятием записи.
fn take(ledger: Ledger, message: &ToDecider) -> Ledger {
    let step = on_message(&ledger, message).unwrap();
    assert!(step.record.is_some(), "{message:?}");
    apply(ledger, &step).0
}

fn check(ledger: &Ledger) -> Step<FromDecider> {
    check_result(ledger, &x()).unwrap()
}

fn rise(ledger: Ledger, new: u64) -> Ledger {
    let step = on_height(&ledger, new).unwrap();
    assert!(step.record.is_some());
    apply(ledger, &step).0
}

fn wait(ledger: &Ledger, answered: &[&str]) -> Step<FromDecider> {
    timeout(ledger, &x(), answered).unwrap()
}

fn restart(ledger: &Ledger) -> Step<FromDecider> {
    run(ledger, Event::Restart(x())).unwrap()
}

/// X привязана на высоте 40, свидетельств нет.
fn empty_set() -> Ledger {
    bound(c1())
}

/// «Ждёт»: учтён PREPARED от A, от B свидетельства нет.
fn waiting() -> Ledger {
    take(empty_set(), &evidence("A", Verdict::Prepared))
}

fn committed() -> Ledger {
    let ledger = take(waiting(), &evidence("B", Verdict::Prepared));
    let step = check(&ledger);
    apply(ledger, &step).0
}

/// ABORT по отказу A, от B свидетельства нет.
fn aborted() -> Ledger {
    let ledger = take(empty_set(), &evidence("A", REFUSED));
    let step = check(&ledger);
    apply(ledger, &step).0
}

/// COMMIT без учтённых свидетельств: такой префикс принимает только свёртка.
/// Нужен для клетки «Невозможно. Остановка».
fn committed_without_evidence() -> Ledger {
    let content = Content::Result {
        op_id: x(),
        basis: Basis::Complete,
        height: height(40),
    };
    accept(empty_set(), content)
}

fn nothing() -> Step<FromDecider> {
    Step {
        record: None,
        send: vec![],
    }
}

fn record(content: Content) -> Step<FromDecider> {
    Step {
        record: Some(content),
        send: vec![],
    }
}

fn counted(participant: &str, verdict: Verdict, h: u64) -> Step<FromDecider> {
    record(Content::Evidence {
        op_id: x(),
        participant: label(participant),
        verdict,
        height: height(h),
    })
}

/// Запись итога и итог обоим участникам в порядке members.
fn result(basis: Basis, h: u64) -> Step<FromDecider> {
    result_to(basis, h, &["A", "B"])
}

fn result_to(basis: Basis, h: u64, members: &[&str]) -> Step<FromDecider> {
    let send = decisions(basis.outcome(), members).send;
    let content = Content::Result {
        op_id: x(),
        basis,
        height: height(h),
    };
    Step {
        send,
        ..record(content)
    }
}

fn to(participant: &str, message: ToParticipant) -> FromDecider {
    FromDecider::Participant {
        to: label(participant),
        message,
    }
}

fn send(messages: Vec<FromDecider>) -> Step<FromDecider> {
    Step {
        record: None,
        send: messages,
    }
}

fn decisions(outcome: Outcome, participants: &[&str]) -> Step<FromDecider> {
    let decision = |p: &&str| {
        let op_id = x();
        to(p, ToParticipant::Decision { op_id, outcome })
    };
    send(participants.iter().map(decision).collect())
}

fn prepares(ledger: &Ledger, participants: &[&str]) -> Step<FromDecider> {
    let binding = Box::new(decider(ledger).bindings[&x()].clone());
    let prepare = |p: &&str| to(p, ToParticipant::Prepare(binding.clone()));
    send(participants.iter().map(prepare).collect())
}

/// AC-4: «PREPARED от i» и «Отказ i», свидетельств i нет.
#[test]
fn ac4_first_evidence_in_every_state() {
    for verdict in [Verdict::Prepared, REFUSED] {
        let message = evidence("B", verdict);
        let ledger = waiting();
        let step = on_message(&ledger, &message).unwrap();
        assert_eq!(step, counted("B", verdict, 40));
        assert!(apply(ledger, &step).1.is_none());
        let late = rise(waiting(), 51);
        assert_eq!(on_message(&late, &message), Ok(nothing()));
        let impossible = committed_without_evidence();
        assert_eq!(on_message(&impossible, &message), Err(Stop::Contradiction));
        let step = on_message(&aborted(), &message);
        assert_eq!(step, Ok(decisions(Outcome::Abort, &["B"])));
    }
}

/// AC-4: «То же свидетельство i ещё раз».
#[test]
fn ac4_the_same_evidence_again() {
    let again = evidence("A", Verdict::Prepared);
    assert_eq!(on_message(&waiting(), &again), Ok(nothing()));
    let step = on_message(&committed(), &again);
    assert_eq!(step, Ok(decisions(Outcome::Commit, &["A"])));
    let step = on_message(&aborted(), &evidence("A", REFUSED));
    assert_eq!(step, Ok(decisions(Outcome::Abort, &["A"])));
}

/// AC-4: «Другое свидетельство i». Другая причина отказа — тоже другое свидетельство.
#[test]
fn ac4_another_evidence_stops() {
    let refused = evidence("A", REFUSED);
    for ledger in [waiting(), committed()] {
        assert_eq!(on_message(&ledger, &refused), Err(Stop::Contradiction));
    }
    let another_reason = evidence("A", Verdict::Refused(Reason::Limit));
    for message in [evidence("A", Verdict::Prepared), another_reason] {
        let step = on_message(&aborted(), &message);
        assert_eq!(step, Err(Stop::Contradiction), "{message:?}");
    }
}

/// AC-4: «Подтверждена новая высота».
#[test]
fn ac4_a_new_height_is_recorded_in_every_state() {
    for ledger in [waiting(), committed(), aborted()] {
        let step = on_height(&ledger, 41).unwrap();
        let content = Content::Height {
            previous: height(40),
            new: height(41),
            epoch: number(2),
        };
        assert_eq!(step, record(content));
        assert!(apply(ledger, &step).1.is_none());
    }
}

/// AC-8: высота, равная записанной и меньше её, не даёт ни записи, ни остановки.
#[test]
fn ac8_a_height_not_above_the_recorded_one_writes_nothing() {
    for new in [40, 39, 0] {
        let step = on_height(&waiting(), new);
        assert_eq!(step, Ok(nothing()), "{new}");
    }
}

/// AC-4 и AC-3: «Проверка итога» и каждое основание.
#[test]
fn ac3_every_basis_of_the_result() {
    let full = take(waiting(), &evidence("B", Verdict::Prepared));
    assert_eq!(check(&full), result(Basis::Complete, 40));

    let refusal = Basis::Refusal(label("B"));
    let refused = take(waiting(), &evidence("B", REFUSED));
    assert_eq!(check(&refused), result(refusal, 40));
    // Отказ учтён при неполном наборе.
    let alone = take(empty_set(), &evidence("A", REFUSED));
    assert_eq!(check(&alone), result(Basis::Refusal(label("A")), 40));

    let late = rise(waiting(), 51);
    let step = check(&late);
    assert_eq!(step, result(Basis::Deadline, 51));
    assert!(apply(late, &step).1.is_none());

    // Другого пути к итогу нет.
    for ledger in [empty_set(), waiting()] {
        assert_eq!(check(&ledger), nothing());
    }
}

/// AC-3: полный набор остаётся полным после срока, записанный итог не меняется.
#[test]
fn ac3_a_later_height_keeps_the_outcome_of_a_full_set() {
    let full = take(waiting(), &evidence("B", Verdict::Prepared));
    let late = rise(full, 51);
    assert_eq!(check(&late), result(Basis::Complete, 51));
    for ledger in [committed(), aborted()] {
        let ledger = rise(ledger, 51);
        assert_eq!(check(&ledger), nothing());
    }
}

/// AC-1: свидетельство на высоте 50 при T = 50 учтено, на 51 — нет.
#[test]
fn ac1_the_expiry_height_is_still_in_time() {
    let at = rise(waiting(), 50);
    let message = evidence("B", Verdict::Prepared);
    let step = on_message(&at, &message).unwrap();
    assert_eq!(step, counted("B", Verdict::Prepared, 50));
    // Высота итога своевременность не меняет.
    let full = rise(apply(at, &step).0, 51);
    assert_eq!(check(&full), result(Basis::Complete, 51));
    let after = rise(waiting(), 51);
    assert_eq!(on_message(&after, &message), Ok(nothing()));
}

/// AC-2: учёт последнего свидетельства и итог — две записи и два события.
#[test]
fn ac2_the_last_evidence_does_not_write_the_result() {
    let ledger = waiting();
    let step = on_message(&ledger, &evidence("B", Verdict::Prepared)).unwrap();
    assert_eq!(step, counted("B", Verdict::Prepared, 40));
    let ledger = apply(ledger, &step).0;
    assert!(decider(&ledger).results.is_empty());
    assert_eq!(check(&ledger), result(Basis::Complete, 40));
}

/// AC-6: неполный набор при h = T ждёт, учтённый отказ после срока — «отказ», а не «срок».
#[test]
fn ac6_an_incomplete_set_waits_and_a_refusal_wins_over_the_expiry() {
    assert_eq!(check(&rise(waiting(), 50)), nothing());
    let refused = take(waiting(), &evidence("B", REFUSED));
    let late = rise(refused, 51);
    assert_eq!(check(&late), result(Basis::Refusal(label("B")), 51));
    // Набор неполон: без отказа здесь был бы «срок».
    let alone = rise(take(empty_set(), &evidence("A", REFUSED)), 51);
    assert_eq!(check(&alone), result(Basis::Refusal(label("A")), 51));
}

/// AC-7: два отказа при members = B, A — основание называет B, хотя отказ A учтён раньше.
#[test]
fn ac7_the_first_member_is_named_of_two_refusals() {
    let mut fields = c1();
    (fields.source, fields.recipient) = (fields.recipient, fields.source);
    let ledger = take(bound(fields), &evidence("A", REFUSED));
    let ledger = take(ledger, &evidence("B", REFUSED));
    let step = check(&ledger);
    let refusal = Basis::Refusal(label("B"));
    assert_eq!(step, result_to(refusal, 40, &["B", "A"]));
    assert!(apply(ledger, &step).1.is_none());
}

/// AC-7: непривязанная X и чужой участник.
#[test]
fn ac7_a_foreign_x_or_participant_stops() {
    let y = OpId(label("Y"));
    let participant = label("A");
    let foreign_x = [
        ToDecider::Evidence {
            op_id: y.clone(),
            participant: participant.clone(),
            verdict: Verdict::Prepared,
        },
        ToDecider::Applied {
            op_id: y.clone(),
            participant: participant.clone(),
            outcome: Outcome::Commit,
        },
        ToDecider::AskOutcome {
            op_id: y.clone(),
            participant,
        },
    ];
    let foreign_participant = [
        evidence("C", Verdict::Prepared),
        applied("C", Outcome::Commit),
        ask_outcome("C"),
    ];
    for ledger in [waiting(), committed(), aborted()] {
        for message in foreign_x.iter().chain(&foreign_participant) {
            let step = on_message(&ledger, message);
            assert_eq!(step, Err(Stop::Contradiction), "{message:?}");
        }
    }
    let ledger = waiting();
    assert_eq!(check_result(&ledger, &y), Err(Stop::Contradiction));
    assert_eq!(timeout(&ledger, &y, &[]), Err(Stop::Contradiction));
    let step = run(&ledger, Event::Restart(y));
    assert_eq!(step, Err(Stop::Contradiction));
}

/// AC-4: «Ответ о применении от i». Пустой шаг значит «прекратить повтор».
#[test]
fn ac4_an_applied_answer_in_every_state() {
    let commit = applied("A", Outcome::Commit);
    let abort = applied("A", Outcome::Abort);
    for message in [&commit, &abort] {
        assert_eq!(on_message(&waiting(), message), Err(Stop::Contradiction));
    }
    assert_eq!(on_message(&committed(), &commit), Ok(nothing()));
    assert_eq!(on_message(&committed(), &abort), Err(Stop::Contradiction));
    assert_eq!(on_message(&aborted(), &abort), Ok(nothing()));
    assert_eq!(on_message(&aborted(), &commit), Err(Stop::Contradiction));
}

/// AC-4: «Запрос итога от участника».
#[test]
fn ac4_a_question_about_the_outcome_in_every_state() {
    let question = ask_outcome("B");
    let pending = to("B", ToParticipant::Pending { op_id: x() });
    let step = on_message(&waiting(), &question);
    assert_eq!(step, Ok(send(vec![pending])));
    let step = on_message(&committed(), &question);
    assert_eq!(step, Ok(decisions(Outcome::Commit, &["B"])));
    let step = on_message(&aborted(), &question);
    assert_eq!(step, Ok(decisions(Outcome::Abort, &["B"])));
}

/// AC-4: «Истекло местное время». AC-5: итог уходит только тем, кто не ответил.
#[test]
fn ac5_local_time_repeats_to_those_who_did_not_answer() {
    let ledger = waiting();
    assert_eq!(wait(&ledger, &[]), prepares(&ledger, &["B"]));
    let ledger = empty_set();
    assert_eq!(wait(&ledger, &[]), prepares(&ledger, &["A", "B"]));
    // Высота выше T клетку не меняет: итог пишет проверка итога.
    let late = rise(waiting(), 51);
    assert_eq!(wait(&late, &[]), prepares(&late, &["B"]));

    for (ledger, outcome) in [(committed(), Outcome::Commit), (aborted(), Outcome::Abort)] {
        assert_eq!(wait(&ledger, &["A"]), decisions(outcome, &["B"]));
        assert_eq!(wait(&ledger, &["A", "B"]), nothing());
    }
}

/// AC-4: «Перезапуск». AC-5: набор ответивших пуст, поэтому итог уходит обоим. Журнал не растёт.
#[test]
fn ac5_a_restart_repeats_to_both_and_writes_nothing() {
    for (ledger, outcome) in [(committed(), Outcome::Commit), (aborted(), Outcome::Abort)] {
        let answer = applied("A", outcome);
        assert_eq!(on_message(&ledger, &answer), Ok(nothing()));
        assert_eq!(wait(&ledger, &["A"]), decisions(outcome, &["B"]));
        assert_eq!(restart(&ledger), decisions(outcome, &["A", "B"]));
    }
    let ledger = waiting();
    assert_eq!(restart(&ledger), prepares(&ledger, &["B"]));
    let ledger = empty_set();
    assert_eq!(restart(&ledger), prepares(&ledger, &["A", "B"]));
}

#[test]
fn a_participant_journal_cannot_decide() {
    let a = Ledger::participant(label("A"), m1(100), true).unwrap();
    assert_eq!(on_message(&a, &ask_outcome("A")), Err(Stop::Role));
    assert_eq!(on_height(&a, 41), Err(Stop::Role));
    assert_eq!(check_result(&a, &x()), Err(Stop::Role));
    assert_eq!(timeout(&a, &x(), &[]), Err(Stop::Role));
    assert_eq!(run(&a, Event::Restart(x())), Err(Stop::Role));
}
