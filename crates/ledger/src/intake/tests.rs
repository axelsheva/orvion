//! Ожидаемые ответы и записи — из docs/d3/a10-ledger.md#intake и эталонов E09.

use types::{
    Answer, Expiry, Height, Intent, IntentFields, Kind, List, MAX, Mode, OpId, Outcome, Priority,
    Profile, RequestKey,
};

use super::*;
use crate::message::ToParticipant;
use crate::record::{Basis, Binding, Content, Denial, Status, Verdict};
use crate::state::{Decider, Reply, Role};

pub(crate) fn label(text: &str) -> Label {
    Label::new(text).unwrap()
}

pub(crate) fn number(value: u64) -> Number {
    Number::new(value).unwrap()
}

pub(crate) fn height(value: u64) -> Height {
    Height(number(value))
}

pub(crate) fn expiry() -> Expiry {
    Expiry::new(height(50)).unwrap()
}

pub(crate) fn x() -> OpId {
    OpId(label("X"))
}

pub(crate) fn m1(units: u64) -> Amount {
    Amount::new(Profile::M1, units).unwrap()
}

fn m3(units: u64) -> Amount {
    Amount::new(Profile::M3, units).unwrap()
}

pub(crate) fn settings() -> Settings {
    Settings {
        chain_id: label("N"),
        intent_v: Version::new(1).unwrap(),
        protection_v: Version::new(1).unwrap(),
        map: number(5),
        rules_v: Version::new(1).unwrap(),
        epoch: number(2),
        homes: (),
    }
}

/// D на высоте C1.
pub(crate) fn d(h: u64) -> Ledger {
    Ledger::decider(label("D"), height(h)).unwrap()
}

pub(crate) fn decider(ledger: &Ledger) -> &Decider {
    match ledger.role() {
        Role::Decider(d) => d,
        Role::Participant(_) | Role::Committee(..) => panic!("ожидался D"),
    }
}

/// X из C1: A переводит B 25, T = 50.
pub(crate) fn c1() -> IntentFields {
    IntentFields {
        chain_id: label("N"),
        intent_v: Version::new(1).unwrap(),
        kind: Kind::Transfer,
        source: label("A"),
        recipient: label("B"),
        amount: m1(25),
        expiry: expiry(),
        replay_key: label("K1"),
        fee_limit: m1(0),
        priority: Priority::Standard,
        mode: Mode::Model,
        protection_v: Version::new(1).unwrap(),
    }
}

fn submit_with(id: &str, fields: IntentFields, auth: Option<&str>, map: u64) -> Request {
    Request::submit(
        fields.chain_id.clone(),
        label("W"),
        label(id),
        x(),
        Intent::new(fields).unwrap(),
        auth.map(label),
        number(map),
    )
    .unwrap()
}

pub(crate) fn submit(id: &str, fields: IntentFields) -> Request {
    submit_with(id, fields, Some("U1"), 5)
}

fn status_with(chain: &str, id: &str, auth: Option<&str>, map: u64) -> Request {
    Request::status(
        label(chain),
        label("W"),
        label(id),
        x(),
        expiry(),
        auth.map(label),
        number(map),
    )
}

fn status(id: &str) -> Request {
    status_with("N", id, Some("U1"), 5)
}

/// AC-9: каждую предложенную переходом запись принимает `Ledger::accept`.
pub(crate) fn apply(ledger: Ledger, step: &Step<FromDecider>) -> (Ledger, Option<Reply>) {
    match &step.record {
        None => (ledger, None),
        Some(content) => {
            let record = ledger.propose(content.clone()).unwrap();
            ledger.accept(record).unwrap()
        }
    }
}

pub(crate) fn accept(ledger: Ledger, content: Content) -> Ledger {
    let record = ledger.propose(content).unwrap();
    ledger.accept(record).unwrap().0
}

fn ask(ledger: &Ledger, request: &Request, fee: u64) -> Step<FromDecider> {
    receive(ledger, &settings(), request, m1(fee), m1(0)).unwrap()
}

/// D после привязки X под ключом R.
pub(crate) fn bound(fields: IntentFields) -> Ledger {
    let ledger = d(40);
    let step = ask(&ledger, &submit("R", fields), 0);
    assert!(matches!(step.record, Some(Content::Bind { .. })));
    apply(ledger, &step).0
}

fn reply(answer: Answer) -> Reply {
    Reply { answer, read: None }
}

/// Ответ без записи.
fn silent(answer: Answer) -> Step<FromDecider> {
    Step {
        record: None,
        send: vec![FromDecider::Reply(reply(answer))],
    }
}

fn stale() -> Step<FromDecider> {
    Step {
        record: None,
        send: vec![FromDecider::StaleMap { map: number(5) }],
    }
}

fn binding(fields: IntentFields, fee: Amount, fee_base: Amount) -> Binding {
    Binding {
        op_id: x(),
        members: List::new(vec![fields.source.clone(), fields.recipient.clone()]).unwrap(),
        intent: Intent::new(fields).unwrap(),
        rules_v: Version::new(1).unwrap(),
        epoch: number(2),
        bound_map: number(5),
        decider: label("D"),
        fee,
        fee_base,
    }
}

fn denied(request: &Request, h: u64, fee: u64, denial: Denial) -> Step<FromDecider> {
    Step {
        record: Some(Content::Deny {
            key: request.key().clone(),
            op_id: x(),
            intent: Intent::new(c1()).unwrap(),
            height: height(h),
            fee: m1(fee),
            denial,
        }),
        send: vec![],
    }
}

fn read(key: &RequestKey, position: u64, h: u64, status: Status) -> Step<FromDecider> {
    Step {
        record: Some(Content::Read {
            key: key.clone(),
            op_id: x(),
            expiry: expiry(),
            position: number(position),
            height: height(h),
            status,
        }),
        send: vec![],
    }
}

fn link(request: &Request) -> Step<FromDecider> {
    Step {
        record: Some(Content::Link {
            key: request.key().clone(),
            op_id: x(),
            intent: Intent::new(c1()).unwrap(),
        }),
        send: vec![],
    }
}

fn rise(ledger: Ledger, new: u64) -> Ledger {
    let previous = decider(&ledger).height;
    let content = Content::Height {
        previous,
        new: height(new),
        epoch: number(2),
    };
    accept(ledger, content)
}

/// AC-1, строка 1: сеть, права, m + fee_limit, профиль. AC-8: source = recipient.
#[test]
fn ac1_row1_wrong_form_is_refused_without_a_record() {
    let other_chain = IntentFields {
        chain_id: label("N2"),
        ..c1()
    };
    let same_right = IntentFields {
        recipient: label("A"),
        ..c1()
    };
    let over_max = IntentFields {
        amount: m1(MAX),
        fee_limit: m1(1),
        ..c1()
    };
    let other_profile = IntentFields {
        amount: m3(25),
        fee_limit: m3(0),
        ..c1()
    };
    for fields in [other_chain, same_right, over_max, other_profile] {
        let step = ask(&d(40), &submit("R", fields.clone()), 0);
        assert_eq!(step, silent(Answer::FormRefusal), "{fields:?}");
    }
    let status = status_with("N2", "S", Some("U1"), 5);
    assert_eq!(ask(&d(40), &status, 0), silent(Answer::FormRefusal));
}

/// AC-1, строка 2. AC-2: новая подпись тех же условий и другой маршрут — не конфликт.
#[test]
fn ac2_repeat_with_a_new_signature_returns_the_saved_answer() {
    let ledger = bound(c1());
    for again in [
        submit_with("R", c1(), Some("U2"), 5),
        submit_with("R", c1(), None, 5),
        // Строка 2 раньше строки 4.
        submit_with("R", c1(), Some("U1"), 4),
    ] {
        assert_eq!(ask(&ledger, &again, 0), silent(Answer::Accepted));
    }
}

/// AC-1, строка 3. E09 · 7.
#[test]
fn ac1_row3_other_content_under_the_same_key_is_a_conflict() {
    let ledger = bound(c1());
    let other = IntentFields {
        amount: m1(26),
        ..c1()
    };
    let step = ask(&ledger, &submit("R", other.clone()), 0);
    assert_eq!(step, silent(Answer::IdempotencyConflict));
    // Строка 3 раньше строки 4.
    let step = ask(&ledger, &submit_with("R", other, Some("U1"), 4), 0);
    assert_eq!(step, silent(Answer::IdempotencyConflict));
    // Строка 1 раньше строки 3.
    let same_right = IntentFields {
        recipient: label("A"),
        ..c1()
    };
    let step = ask(&ledger, &submit("R", same_right), 0);
    assert_eq!(step, silent(Answer::FormRefusal));
}

/// AC-1, строка 4. E09 · 1. Строка 4 раньше строк 5 и 6.
#[test]
fn ac1_row4_an_old_map_gives_stale_map_with_the_current_number() {
    let old = submit_with("R", c1(), Some("U1"), 4);
    assert_eq!(ask(&d(40), &old, 0), stale());
    let new_key = submit_with("R2", c1(), None, 4);
    assert_eq!(ask(&bound(c1()), &new_key, 0), stale());
    let status = status_with("N", "S", None, 4);
    assert_eq!(ask(&d(40), &status, 0), stale());
    // Строка 1 раньше строки 4.
    let same_right = IntentFields {
        recipient: label("A"),
        ..c1()
    };
    let old_and_wrong = submit_with("R", same_right, Some("U1"), 4);
    assert_eq!(ask(&d(40), &old_and_wrong, 0), silent(Answer::FormRefusal));
    // Более новый номер не устарел, а привязка берёт карту из настройки D.
    let newer = submit_with("R", c1(), Some("U1"), 6);
    let step = ask(&d(40), &newer, 0);
    let record = Content::Bind {
        key: newer.key().clone(),
        binding: binding(c1(), m1(0), m1(0)),
    };
    assert_eq!(step.record, Some(record));
}

/// AC-1, строка 5. E09 · 8. Строка 5 раньше строк 6, 8 и 9.
#[test]
fn ac1_row5_a_bound_x_links_a_new_request() {
    let ledger = rise(bound(c1()), 51);
    let request = submit_with("R2", c1(), None, 5);
    let step = ask(&ledger, &request, 1);
    assert_eq!(step, link(&request));
    let (ledger, answer) = apply(ledger, &step);
    assert_eq!(answer, Some(reply(Answer::Accepted)));
    assert_eq!(ask(&ledger, &request, 0), silent(Answer::Accepted));
}

/// AC-1, строка 6. Она раньше строки 8. AC-7: отказ разрешения на статус.
#[test]
fn ac1_row6_no_permission_is_refused_without_a_record() {
    let request = submit_with("R", c1(), None, 5);
    let step = ask(&d(51), &request, 1);
    assert_eq!(step, silent(Answer::AuthorizationRefusal));
    let status = status_with("N", "S", None, 5);
    let step = ask(&bound(c1()), &status, 0);
    assert_eq!(step, silent(Answer::AuthorizationRefusal));
}

/// AC-1, строка 8. Она раньше строки 9. AC-3: отказ приёма записан и повторяется.
#[test]
fn ac1_row8_a_passed_expiry_is_a_recorded_refusal() {
    let request = submit("R", c1());
    let step = ask(&d(51), &request, 1);
    assert_eq!(step, denied(&request, 51, 1, Denial::Expired));
    let (ledger, answer) = apply(d(51), &step);
    assert_eq!(answer, Some(reply(Answer::Expired)));
    assert!(decider(&ledger).bindings.is_empty());
    assert_eq!(ask(&ledger, &request, 0), silent(Answer::Expired));
}

/// AC-1, строка 9. AC-3. AC-8: f = fee_limit + 1.
#[test]
fn ac1_row9_a_fee_over_the_limit_is_a_recorded_refusal() {
    let request = submit("R", c1());
    let step = ask(&d(40), &request, 1);
    assert_eq!(step, denied(&request, 40, 1, Denial::FeeLimit));
    let (ledger, answer) = apply(d(40), &step);
    assert_eq!(answer, Some(reply(Answer::FeeLimit)));
    assert!(decider(&ledger).bindings.is_empty());
    assert_eq!(ask(&ledger, &request, 0), silent(Answer::FeeLimit));
}

/// AC-1, строка 10. Запрос подготовки идёт source, затем recipient.
#[test]
fn ac1_row10_binds_and_asks_both_participants() {
    let fields = IntentFields {
        source: label("B"),
        recipient: label("A"),
        ..c1()
    };
    let request = submit("R", fields.clone());
    let step = ask(&d(40), &request, 0);
    let expected = binding(fields, m1(0), m1(0));
    let prepare = |to: &str| FromDecider::Participant {
        to: label(to),
        message: ToParticipant::Prepare(Box::new(expected.clone())),
    };
    let record = Content::Bind {
        key: request.key().clone(),
        binding: expected.clone(),
    };
    assert_eq!(step.record, Some(record));
    assert_eq!(step.send, [prepare("B"), prepare("A")]);
    assert_eq!(apply(d(40), &step).1, Some(reply(Answer::Accepted)));
}

/// AC-4: после смены комиссии новый R получает «X принята», привязка прежняя.
#[test]
fn ac4_the_binding_keeps_its_fee_after_the_fee_changes() {
    let fields = IntentFields {
        amount: m3(25),
        fee_limit: m3(14),
        ..c1()
    };
    let first = submit("R", fields.clone());
    let step = receive(&d(40), &settings(), &first, m3(14), m3(11)).unwrap();
    let ledger = apply(d(40), &step).0;
    let second = submit("R2", fields.clone());
    let step = receive(&ledger, &settings(), &second, m3(20), m3(17)).unwrap();
    assert!(matches!(step.record, Some(Content::Link { .. })));
    let (ledger, answer) = apply(ledger, &step);
    assert_eq!(answer, Some(reply(Answer::Accepted)));
    assert_eq!(
        decider(&ledger).bindings[&x()],
        binding(fields, m3(14), m3(11))
    );
}

/// AC-5 и AC-7: E09 · 4–6. Повтор S после COMMIT — сохранённый PENDING с прежними позицией и высотой.
#[test]
fn ac5_a_repeated_status_keeps_the_saved_pending() {
    let ledger = bound(c1());
    let first = status("S");
    let step = ask(&ledger, &first, 0);
    assert_eq!(step, read(first.key(), 1, 40, Status::Pending));
    let (mut ledger, answer) = apply(ledger, &step);
    let pending = Reply {
        answer: Answer::Pending,
        read: Some((number(1), height(40))),
    };
    assert_eq!(answer, Some(pending));
    for participant in ["A", "B"] {
        let evidence = Content::Evidence {
            op_id: x(),
            participant: label(participant),
            verdict: Verdict::Prepared,
            height: height(40),
        };
        ledger = accept(ledger, evidence);
    }
    let result = Content::Result {
        op_id: x(),
        basis: Basis::Complete,
        height: height(40),
    };
    let ledger = rise(accept(ledger, result), 41);
    let step = ask(&ledger, &first, 0);
    assert_eq!(step.record, None);
    assert_eq!(step.send, [FromDecider::Reply(pending)]);
    // Новый ключ читает свежий префикс: 6 записей, высота 41.
    let second = status("S2");
    let step = ask(&ledger, &second, 0);
    let commit = Status::Final(Outcome::Commit);
    assert_eq!(step, read(second.key(), 6, 41, commit));
    let answer = apply(ledger, &step).1.unwrap();
    assert_eq!(answer.answer, Answer::Final(Outcome::Commit));
}

/// AC-1, строка 3 для статуса: тот же S с другой X или другим сроком.
#[test]
fn ac1_row3_a_status_key_with_other_content_is_a_conflict() {
    let ledger = bound(c1());
    let first = status("S");
    let step = ask(&ledger, &first, 0);
    let ledger = apply(ledger, &step).0;
    let about = |op_id: &str, h| {
        Request::status(
            label("N"),
            label("W"),
            label("S"),
            OpId(label(op_id)),
            Expiry::new(height(h)).unwrap(),
            Some(label("U1")),
            number(5),
        )
    };
    for other in [about("Y", 50), about("X", 51)] {
        let step = ask(&ledger, &other, 0);
        assert_eq!(step, silent(Answer::IdempotencyConflict), "{other:?}");
    }
}

/// AC-7: ABORT и «X не привязана». До записи в журнале пусто: позиция 0.
#[test]
fn ac7_status_of_an_aborted_and_of_an_unbound_x() {
    let abort = Content::Result {
        op_id: x(),
        basis: Basis::Deadline,
        height: height(51),
    };
    let ledger = accept(rise(bound(c1()), 51), abort);
    let request = status("S");
    let step = ask(&ledger, &request, 0);
    let aborted = Status::Final(Outcome::Abort);
    assert_eq!(step, read(request.key(), 3, 51, aborted));
    assert!(apply(ledger, &step).1.is_some());

    let step = ask(&d(40), &request, 0);
    assert_eq!(step, read(request.key(), 0, 40, Status::NotBound));
    let answer = apply(d(40), &step).1.unwrap();
    assert_eq!(answer.answer, Answer::NotBound);
}

/// AC-6: новый R, та же X, другая сумма.
#[test]
fn ac6_another_intent_for_a_bound_x_is_a_form_refusal() {
    let other = IntentFields {
        amount: m1(26),
        ..c1()
    };
    let step = ask(&bound(c1()), &submit("R2", other), 0);
    assert_eq!(step, silent(Answer::FormRefusal));
}

/// AC-8: h = T, f = fee_limit и m + fee_limit = MAX приняты.
#[test]
fn ac8_the_borders_are_accepted() {
    let binds = |h, fields, fee| {
        let step = ask(&d(h), &submit("R", fields), fee);
        assert!(
            matches!(step.record, Some(Content::Bind { .. })),
            "{step:?}"
        );
        assert!(apply(d(h), &step).1.is_some());
    };
    binds(50, c1(), 0);
    let limit = IntentFields {
        fee_limit: m1(3),
        ..c1()
    };
    binds(40, limit, 3);
    let top = IntentFields {
        amount: m1(MAX - 1),
        fee_limit: m1(1),
        ..c1()
    };
    binds(40, top, 1);
}

#[test]
fn a_participant_journal_cannot_receive_requests() {
    let a = Ledger::participant(label("A"), m1(100), true).unwrap();
    let request = submit("R", c1());
    let step = receive(&a, &settings(), &request, m1(0), m1(0));
    assert_eq!(step, Err(Stop::Role));
}
