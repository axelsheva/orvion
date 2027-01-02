//! Ожидаемые числа и позиции — из docs/d2/recovery.md#cuts и docs/d3/a10-ledger.md, а не из свёртки.

use types::{Intent, IntentFields, Kind, List, Method, Mode, OpId, Priority, Profile, Version};

use super::*;
use Content as C;

fn label(text: &str) -> Label {
    Label::new(text).unwrap()
}

fn x() -> OpId {
    OpId(label("X"))
}

fn number(value: u64) -> Number {
    Number::new(value).unwrap()
}

fn height(value: u64) -> Height {
    Height(number(value))
}

fn expiry() -> types::Expiry {
    types::Expiry::new(height(50)).unwrap()
}

fn m1(units: u64) -> Amount {
    Amount::new(Profile::M1, units).unwrap()
}

fn m3(units: u64) -> Amount {
    Amount::new(Profile::M3, units).unwrap()
}

fn intent(source: &str, recipient: &str, amount: Amount, fee_limit: Amount) -> Intent {
    Intent::new(IntentFields {
        chain_id: label("N"),
        intent_v: Version::new(1).unwrap(),
        kind: Kind::Transfer,
        source: label(source),
        recipient: label(recipient),
        amount,
        expiry: expiry(),
        replay_key: label("K1"),
        fee_limit,
        priority: Priority::Standard,
        mode: Mode::Model,
        protection_v: Version::new(1).unwrap(),
    })
    .unwrap()
}

fn binding_of(intent: Intent, fee: Amount, fee_base: Amount) -> Binding {
    Binding {
        op_id: x(),
        intent,
        rules_v: Version::new(1).unwrap(),
        epoch: number(2),
        bound_map: number(5),
        members: List::new(vec![label("A"), label("B")]).unwrap(),
        decider: label("D"),
        fee,
        fee_base,
    }
}

/// X из C1: A переводит B 25 без комиссии.
fn binding() -> Binding {
    binding_of(intent("A", "B", m1(25), m1(0)), m1(0), m1(0))
}

fn key(method: Method, id: &str) -> RequestKey {
    RequestKey {
        chain_id: label("N"),
        authority: label("W"),
        method,
        request_id: label(id),
    }
}

fn r() -> RequestKey {
    key(Method::Submit, "R")
}

fn s() -> RequestKey {
    key(Method::Status, "S")
}

fn s2() -> RequestKey {
    key(Method::Status, "S2")
}

fn a() -> Ledger {
    Ledger::participant(label("A"), m1(100), true).unwrap()
}

fn b() -> Ledger {
    Ledger::participant(label("B"), m1(7), true).unwrap()
}

fn d() -> Ledger {
    Ledger::decider(label("D"), height(40)).unwrap()
}

/// Журнал из содержаний: каждая запись получает следующий номер после принятия предыдущей.
fn journal(start: Ledger, contents: Vec<Content>) -> Vec<Record> {
    let mut ledger = start;
    let mut records = Vec::new();
    for content in contents {
        let record = ledger.propose(content).unwrap();
        records.push(record.clone());
        ledger = ledger.accept(record).unwrap().0;
    }
    records
}

fn after(start: Ledger, contents: Vec<Content>) -> Ledger {
    let records = journal(start.clone(), contents);
    start.recover(records).unwrap()
}

fn step(ledger: Ledger, content: Content) -> (Ledger, Option<Reply>) {
    let record = ledger.propose(content).unwrap();
    ledger.accept(record).unwrap()
}

fn participant(ledger: &Ledger) -> &Participant {
    match ledger.role() {
        Role::Participant(p) => p,
        Role::Decider(_) | Role::Committee(..) => panic!("ожидался участник"),
    }
}

fn decider(ledger: &Ledger) -> &Decider {
    match ledger.role() {
        Role::Decider(d) => d,
        Role::Participant(_) | Role::Committee(..) => panic!("ожидался D"),
    }
}

fn balances(free: u64, reserved: u64, pending: u64, accrued: u64, burned: u64) -> Balances {
    Balances {
        free: m1(free),
        reserved: m1(reserved),
        pending_credit: m1(pending),
        accrued_fee: m1(accrued),
        burned: m1(burned),
    }
}

fn saved(answer: Answer, read: Option<(u64, u64)>) -> Reply {
    Reply {
        answer,
        read: read.map(|(position, h)| (number(position), height(h))),
    }
}

fn bind() -> Content {
    C::Bind {
        key: r(),
        binding: binding(),
    }
}

fn evidence(participant: &str, verdict: Verdict) -> Content {
    C::Evidence {
        op_id: x(),
        participant: label(participant),
        verdict,
        height: height(40),
    }
}

fn read(key: RequestKey, position: u64, h: u64, status: Status) -> Content {
    C::Read {
        key,
        op_id: x(),
        expiry: expiry(),
        position: number(position),
        height: height(h),
        status,
    }
}

fn rise(previous: u64, new: u64) -> Content {
    C::Height {
        previous: height(previous),
        new: height(new),
        epoch: number(2),
    }
}

fn result(basis: Basis, h: u64) -> Content {
    C::Result {
        op_id: x(),
        basis,
        height: height(h),
    }
}

fn prepare(hold: Hold) -> Content {
    C::Prepare {
        binding: binding(),
        hold,
    }
}

fn apply(posting: Posting) -> Content {
    C::Apply {
        op_id: x(),
        posting,
    }
}

fn reserve() -> Content {
    prepare(Hold::Reserve(m1(25)))
}

fn credit() -> Content {
    prepare(Hold::Credit(m1(25)))
}

fn refuse() -> Content {
    C::Refuse {
        binding: binding(),
        reason: Reason::Recipient,
        balances: balances(7, 0, 0, 0, 0),
    }
}

fn debit() -> Content {
    apply(Posting::Debit {
        released: m1(25),
        accrued: m1(0),
        burned: m1(0),
    })
}

/// D2 и D3 общей части: подтверждение A и чтение S по префиксу 2 на высоте 40.
fn d_common() -> Vec<Content> {
    vec![
        bind(),
        evidence("A", Verdict::Prepared),
        read(s(), 2, 40, Status::Pending),
    ]
}

fn d_commit() -> Vec<Content> {
    let mut journal = d_common();
    journal.extend([
        evidence("B", Verdict::Prepared),
        result(Basis::Complete, 40),
        read(s2(), 5, 40, Status::Final(Outcome::Commit)),
    ]);
    journal
}

fn d_abort() -> Vec<Content> {
    let mut journal = d_common();
    journal.extend([
        rise(40, 51),
        result(Basis::Deadline, 51),
        read(s2(), 5, 51, Status::Final(Outcome::Abort)),
    ]);
    journal
}

fn d_refusal() -> Vec<Content> {
    vec![
        bind(),
        evidence("A", Verdict::Prepared),
        evidence("B", Verdict::Refused(Reason::Recipient)),
        result(Basis::Refusal(label("B")), 40),
    ]
}

#[test]
fn ac1_bind_keeps_binding_and_answer() {
    let (d, reply) = step(d(), bind());
    assert_eq!(reply, Some(saved(Answer::Accepted, None)));
    assert_eq!(d.position(), number(1));
    assert_eq!(decider(&d).bindings.get(&x()), Some(&binding()));
    let stored = decider(&d).saved(&r()).unwrap();
    assert_eq!(stored.action, Action::Submit(binding().intent));
    assert_eq!(stored.reply, saved(Answer::Accepted, None));
}

#[test]
fn ac1_link_adds_a_request_to_the_same_binding() {
    let other = key(Method::Submit, "R2");
    let link = C::Link {
        key: other.clone(),
        op_id: x(),
        intent: binding().intent,
    };
    let (d, reply) = step(after(d(), vec![bind()]), link);
    assert_eq!(reply, Some(saved(Answer::Accepted, None)));
    assert_eq!(decider(&d).bindings.len(), 1);
    let stored = decider(&d).saved(&other).unwrap();
    assert_eq!(stored.action, Action::Submit(binding().intent));
}

#[test]
fn ac1_deny_keeps_the_answer_and_binds_nothing() {
    for (denial, answer) in [
        (Denial::Expired, Answer::Expired),
        (Denial::FeeLimit, Answer::FeeLimit),
    ] {
        let deny = C::Deny {
            key: r(),
            op_id: x(),
            intent: binding().intent,
            height: height(51),
            fee: m1(0),
            denial,
        };
        let (d, reply) = step(d(), deny);
        assert_eq!(reply, Some(saved(answer, None)));
        let stored = decider(&d).saved(&r()).unwrap();
        assert_eq!(stored.action, Action::Submit(binding().intent));
        assert_eq!(stored.reply, saved(answer, None));
        assert!(decider(&d).bindings.is_empty());
    }
}

#[test]
fn ac1_read_keeps_the_answer_with_position_and_height() {
    let (d, reply) = step(d(), read(s(), 0, 40, Status::NotBound));
    let expected = saved(Answer::NotBound, Some((0, 40)));
    assert_eq!(reply, Some(expected));
    let stored = decider(&d).saved(&s()).unwrap();
    assert_eq!(stored.reply, expected);
    assert_eq!(
        stored.action,
        Action::Status {
            op_id: x(),
            expiry: expiry()
        }
    );
}

/// AC-1: EVIDENCE проверяют дважды — PREPARED и отказ с причиной RECIPIENT.
#[test]
fn ac1_evidence_keeps_participant_verdict_and_height() {
    let (d, first) = step(after(d(), vec![bind()]), evidence("A", Verdict::Prepared));
    let refusal = Verdict::Refused(Reason::Recipient);
    let (d, second) = step(d, evidence("B", refusal));
    assert_eq!((first, second), (None, None));
    let kept = &decider(&d).evidence;
    assert_eq!(
        kept.get(&(x(), label("A"))),
        Some(&(Verdict::Prepared, height(40)))
    );
    assert_eq!(kept.get(&(x(), label("B"))), Some(&(refusal, height(40))));
}

#[test]
fn ac1_height_raises_the_height() {
    let (d, reply) = step(d(), rise(40, 51));
    assert_eq!(reply, None);
    assert_eq!(decider(&d).height, height(51));
}

#[test]
fn ac1_result_keeps_the_outcome_and_its_basis() {
    let (d, reply) = step(d(), result(Basis::Complete, 40));
    assert_eq!(reply, None);
    let kept = decider(&d).results.get(&x()).unwrap();
    assert_eq!(kept, &(Basis::Complete, height(40)));
    assert_eq!(kept.0.outcome(), Outcome::Commit);
    for basis in [Basis::Deadline, Basis::Refusal(label("B"))] {
        assert_eq!(basis.outcome(), Outcome::Abort);
    }
}

#[test]
fn ac1_prepare_binds_money_at_the_sender_only() {
    let (a, reply) = step(a(), reserve());
    assert_eq!(reply, Some(saved(Answer::Prepared, None)));
    let at_a = participant(&a);
    assert_eq!(at_a.balances(a.owner()), balances(75, 25, 0, 0, 0));
    assert_eq!(
        at_a.keys.get(&(label("A"), label("K1"))),
        Some(&Key::Busy(x()))
    );
    let kept = &at_a.operations[&x()];
    assert_eq!(kept.phase, Phase::Prepared(Hold::Reserve(m1(25))));
    assert_eq!(kept.binding, Some(binding()));

    let (b, _) = step(b(), credit());
    let at_b = participant(&b);
    assert_eq!(at_b.balances(b.owner()), balances(7, 0, 25, 0, 0));
    assert!(at_b.keys.is_empty());
}

#[test]
fn ac1_refuse_keeps_the_reason_and_the_balances() {
    let (b, reply) = step(b(), refuse());
    assert_eq!(reply, Some(saved(Answer::Refused(Reason::Recipient), None)));
    let at_b = participant(&b);
    assert_eq!(at_b.balances(b.owner()), balances(7, 0, 0, 0, 0));
    assert_eq!(
        at_b.operations[&x()].phase,
        Phase::Refused(Reason::Recipient)
    );
}

#[test]
fn ac1_apply_posts_and_closes_the_operation() {
    let (a, reply) = step(after(a(), vec![reserve()]), debit());
    let answer = Answer::Applied(Outcome::Commit);
    assert_eq!(reply, Some(saved(answer, None)));
    assert_eq!(
        participant(&a).balances(a.owner()),
        balances(75, 0, 0, 0, 0)
    );
    assert_eq!(
        participant(&a).operations[&x()].phase,
        Phase::Applied(Outcome::Commit)
    );
    assert_eq!(participant(&a).operations[&x()].binding, Some(binding()));
    // ABORT без подготовки записывают без проводки: он запрещает позднюю подготовку.
    let (b, reply) = step(b(), apply(Posting::Nothing));
    assert_eq!(reply, Some(saved(Answer::Applied(Outcome::Abort), None)));
    assert_eq!(participant(&b).balances(b.owner()), balances(7, 0, 0, 0, 0));
    assert_eq!(
        participant(&b).operations[&x()].phase,
        Phase::Applied(Outcome::Abort)
    );
}

/// AC-2: строки таблиц docs/d2/recovery.md#cuts. Префиксы A / B / D, затем A свободно
/// и связано, B свободно и ожидаемое зачисление.
#[test]
fn ac2_balances_of_every_cut() {
    type Row = (usize, usize, usize, u64, u64, u64, u64);
    const COMMON: [Row; 7] = [
        (0, 0, 0, 100, 0, 7, 0),
        (0, 0, 1, 100, 0, 7, 0),
        (1, 0, 1, 75, 25, 7, 0),
        (0, 1, 1, 100, 0, 7, 25),
        (1, 1, 1, 75, 25, 7, 25),
        (1, 1, 2, 75, 25, 7, 25),
        (1, 1, 3, 75, 25, 7, 25),
    ];
    const COMMIT: [Row; 6] = [
        (1, 1, 4, 75, 25, 7, 25),
        (1, 1, 5, 75, 25, 7, 25),
        (2, 1, 5, 75, 0, 7, 25),
        (1, 2, 5, 75, 25, 32, 0),
        (2, 2, 5, 75, 0, 32, 0),
        (2, 2, 6, 75, 0, 32, 0),
    ];
    const ABORT: [Row; 6] = [
        (1, 1, 4, 75, 25, 7, 25),
        (1, 1, 5, 75, 25, 7, 25),
        (2, 1, 5, 100, 0, 7, 25),
        (1, 2, 5, 75, 25, 7, 0),
        (2, 2, 5, 100, 0, 7, 0),
        (2, 2, 6, 100, 0, 7, 0),
    ];
    const REFUSAL: [Row; 7] = [
        (1, 0, 2, 75, 25, 7, 0),
        (1, 1, 2, 75, 25, 7, 0),
        (1, 1, 3, 75, 25, 7, 0),
        (1, 1, 4, 75, 25, 7, 0),
        (2, 1, 4, 100, 0, 7, 0),
        (1, 2, 4, 75, 25, 7, 0),
        (2, 2, 4, 100, 0, 7, 0),
    ];
    let branches: [(&str, &[Row], _, _, _); 4] = [
        (
            "общая",
            &COMMON,
            vec![reserve()],
            vec![credit()],
            d_common(),
        ),
        (
            "COMMIT",
            &COMMIT,
            vec![reserve(), debit()],
            vec![credit(), apply(Posting::Credit(m1(25)))],
            d_commit(),
        ),
        (
            "ABORT",
            &ABORT,
            vec![reserve(), apply(Posting::Return(m1(25)))],
            vec![credit(), apply(Posting::Cancel(m1(25)))],
            d_abort(),
        ),
        (
            "отказ B",
            &REFUSAL,
            vec![reserve(), apply(Posting::Return(m1(25)))],
            vec![refuse(), apply(Posting::Nothing)],
            d_refusal(),
        ),
    ];
    for (name, rows, at_a, at_b, at_d) in branches {
        let journals = [
            (a(), journal(a(), at_a)),
            (b(), journal(b(), at_b)),
            (d(), journal(d(), at_d)),
        ];
        for &(pa, pb, pd, a_free, a_reserved, b_free, b_pending) in rows {
            let row = format!("{name} {pa}/{pb}/{pd}");
            let [a, b, d] = [0, 1, 2].map(|i| {
                let (start, records) = &journals[i];
                let length = [pa, pb, pd][i];
                let prefix = records[..length].to_vec();
                let ledger = start.clone().recover(prefix).unwrap();
                assert_eq!(ledger.position(), number(length as u64), "{row}");
                ledger
            });
            assert_eq!(
                participant(&a).balances(a.owner()),
                balances(a_free, a_reserved, 0, 0, 0),
                "A, {row}"
            );
            assert_eq!(
                participant(&b).balances(b.owner()),
                balances(b_free, 0, b_pending, 0, 0),
                "B, {row}"
            );
            assert_eq!(
                decider(&d).results.len(),
                usize::from(pd >= 5 || (pd == 4 && name == "отказ B")),
                "D, {row}"
            );
        }
    }
}

#[test]
fn ac3_no_state_and_no_answer_before_acceptance() {
    let start = d();
    let record = start.propose(bind()).unwrap();
    assert_eq!(start, d());
    assert_eq!(start.position(), number(0));
    assert!(decider(&start).saved(&r()).is_none());
    assert!(decider(&start).bindings.is_empty());
    assert_eq!((record.seq.number(), record.prev), (number(1), number(0)));
    let (next, reply) = start.accept(record).unwrap();
    assert_eq!(reply, Some(saved(Answer::Accepted, None)));
    assert!(decider(&next).saved(&r()).is_some());

    let start = a();
    start.propose(reserve()).unwrap();
    assert_eq!(
        participant(&start).balances(start.owner()),
        balances(100, 0, 0, 0, 0)
    );
}

/// AC-4: запись стоит внутри префикса, после неё идут ещё записи.
#[test]
fn ac4_a_broken_prefix_stops_the_role() {
    let good = journal(d(), d_common());
    let with_second = |change: &dyn Fn(&mut Record)| {
        let mut records = good.clone();
        change(&mut records[1]);
        d().recover(records)
    };
    assert_eq!(d().recover(good.clone()).unwrap().position(), number(3));
    let gap = vec![good[0].clone(), good[2].clone()];
    assert_eq!(d().recover(gap), Err(Stop::Seq));
    let repeated = vec![good[0].clone(), good[0].clone()];
    assert_eq!(d().recover(repeated), Err(Stop::Seq));
    for prev in [0, 2] {
        assert_eq!(with_second(&|r| r.prev = number(prev)), Err(Stop::Prev));
    }
    assert_eq!(with_second(&|r| r.owner = label("A")), Err(Stop::Owner));
    assert_eq!(with_second(&|r| r.content = reserve()), Err(Stop::Role));
    assert_eq!(a().recover(journal(d(), vec![bind()])), Err(Stop::Owner));

    let mut at_a = journal(a(), vec![reserve(), debit()]);
    at_a[1].content = bind();
    assert_eq!(a().recover(at_a), Err(Stop::Role));
}

/// AC-4: каждый вид записи чужой роли, а не только PREPARE у D и BIND у A.
#[test]
fn ac4_every_kind_of_another_role_stops() {
    let of_d = [
        bind(),
        C::Link {
            key: r(),
            op_id: x(),
            intent: binding().intent,
        },
        C::Deny {
            key: r(),
            op_id: x(),
            intent: binding().intent,
            height: height(51),
            fee: m1(0),
            denial: Denial::Expired,
        },
        read(s(), 0, 40, Status::NotBound),
        evidence("A", Verdict::Prepared),
        rise(40, 51),
        result(Basis::Complete, 40),
    ];
    let of_participant = [reserve(), refuse(), apply(Posting::Nothing)];
    for (start, contents) in [(a(), &of_d[..]), (d(), &of_participant[..])] {
        for content in contents {
            let record = start.propose(content.clone()).unwrap();
            assert_eq!(start.clone().accept(record), Err(Stop::Role), "{content:?}");
        }
    }
}

/// AC-4 и R-8: неизвестный вид виден только при чтении строки журнала.
#[test]
fn ac4_an_unknown_kind_stops_the_role() {
    let prefix = |second: &str| {
        [
            Record::read("1/D/1/0/BIND/P1/I1", bind()),
            Record::read(second, rise(40, 51)),
            Record::read("1/D/3/2/RESULT/P3/I3", result(Basis::Deadline, 51)),
        ]
        .into_iter()
        .collect::<Result<Vec<_>, _>>()
        .and_then(|records| d().recover(records))
    };
    assert_eq!(
        prefix("1/D/2/1/HEIGHT/P2/I2").unwrap().position(),
        number(3)
    );
    assert_eq!(
        prefix("1/D/2/1/WINDOW/P2/I2"),
        Err(Stop::Form(types::FormError::Code))
    );
    assert_eq!(
        prefix("1/D/2/0/HEIGHT/P2/I2"),
        Err(Stop::Form(types::FormError::Prev))
    );
    assert_eq!(prefix("1/D/2/1/RESULT/P2/I2"), Err(Stop::Contradiction));
}

#[test]
fn ac5_types_is_the_only_direct_dependency() {
    let manifest = include_str!("../../Cargo.toml");
    assert_eq!(manifest.matches("dependencies").count(), 1);
    let (_, dependencies) = manifest.split_once("[dependencies]").unwrap();
    let lines: Vec<_> = dependencies.lines().filter(|l| !l.is_empty()).collect();
    assert_eq!(lines, [r#"types = { path = "../types" }"#]);
}

/// AC-6: B переводит A в M3. f = 14 и база 11 из docs/d3/a10-ledger.md#fee.
#[test]
fn ac6_transfer_from_b_to_a_with_a_fee() {
    let binding = || binding_of(intent("B", "A", m3(2500), m3(14)), m3(14), m3(11));
    let prepare = |hold| C::Prepare {
        binding: binding(),
        hold,
    };
    let sender = Ledger::participant(label("B"), m3(10_000), true).unwrap();
    let recipient = Ledger::participant(label("A"), m3(700), true).unwrap();
    let expect = |free, reserved, pending, accrued, burned| Balances {
        free: m3(free),
        reserved: m3(reserved),
        pending_credit: m3(pending),
        accrued_fee: m3(accrued),
        burned: m3(burned),
    };

    let (sender, _) = step(sender, prepare(Hold::Reserve(m3(2514))));
    let (recipient, _) = step(recipient, prepare(Hold::Credit(m3(2500))));
    assert_eq!(
        participant(&sender).balances(sender.owner()),
        expect(7486, 2514, 0, 0, 0)
    );
    assert_eq!(
        participant(&recipient).balances(recipient.owner()),
        expect(700, 0, 2500, 0, 0)
    );
    assert_eq!(
        participant(&sender).keys.get(&(label("B"), label("K1"))),
        Some(&Key::Busy(x()))
    );

    let debit = |accrued, burned| {
        apply(Posting::Debit {
            released: m3(2514),
            accrued: m3(accrued),
            burned: m3(burned),
        })
    };
    // Доли меньше или больше f: единицы пропали бы или появились.
    for (accrued, burned) in [(9, 4), (9, 6)] {
        let record = sender.propose(debit(accrued, burned)).unwrap();
        assert_eq!(sender.clone().accept(record), Err(Stop::Contradiction));
    }
    let (sender, _) = step(sender, debit(9, 5));
    let (recipient, _) = step(recipient, apply(Posting::Credit(m3(2500))));
    assert_eq!(
        participant(&sender).balances(sender.owner()),
        expect(7486, 0, 0, 9, 5)
    );
    assert_eq!(
        participant(&recipient).balances(recipient.owner()),
        expect(3200, 0, 0, 0, 0)
    );
}

/// AC-7: после D6 сохранённые ответы на S и S2 не меняются.
#[test]
fn ac7_saved_answers_after_d6() {
    let commit = after(d(), d_commit());
    let abort = after(d(), d_abort());
    let pending = saved(Answer::Pending, Some((2, 40)));
    for (ledger, s2_reply) in [
        (
            &commit,
            saved(Answer::Final(Outcome::Commit), Some((5, 40))),
        ),
        (&abort, saved(Answer::Final(Outcome::Abort), Some((5, 51)))),
    ] {
        assert_eq!(ledger.position(), number(6));
        assert_eq!(decider(ledger).saved(&s()).unwrap().reply, pending);
        assert_eq!(decider(ledger).saved(&s2()).unwrap().reply, s2_reply);
    }
}

/// AC-7: ответ на S прочитан на позиции 2 и высоте 40, запись высоты 51 его не меняет.
#[test]
fn ac7_a_later_height_leaves_the_saved_answer() {
    let pending = saved(Answer::Pending, Some((2, 40)));
    let (d, reply) = step(
        after(d(), vec![bind(), evidence("A", Verdict::Prepared)]),
        read(s(), 2, 40, Status::Pending),
    );
    assert_eq!(reply, Some(pending));
    let (d, _) = step(d, rise(40, 51));
    assert_eq!(decider(&d).height, height(51));
    assert_eq!(decider(&d).saved(&s()).unwrap().reply, pending);
}

#[test]
fn ac7_replay_key_is_busy_then_spent_or_free() {
    let key = (label("A"), label("K1"));
    let state = |contents| participant(&after(a(), contents)).keys.get(&key).cloned();
    assert_eq!(state(vec![reserve()]), Some(Key::Busy(x())));
    assert_eq!(state(vec![reserve(), debit()]), Some(Key::Spent(x())));
    let back = apply(Posting::Return(m1(25)));
    assert_eq!(state(vec![reserve(), back]), None);
}

/// docs/d2/recovery.md#restart: дефект внутри принятого префикса останавливает роль.
#[test]
fn a_record_that_contradicts_the_prefix_stops() {
    let last = |start: Ledger, contents: Vec<Content>| {
        let mut ledger = start;
        let mut result = Ok(());
        for content in contents {
            let record = ledger.propose(content).unwrap();
            match ledger.clone().accept(record) {
                Ok((next, _)) => ledger = next,
                Err(stop) => result = Err(stop),
            }
        }
        result
    };
    let other = || {
        let mut binding = binding();
        binding.op_id = OpId(label("Y"));
        C::Prepare {
            binding,
            hold: Hold::Reserve(m1(25)),
        }
    };
    let contradiction = Err(Stop::Contradiction);
    for contents in [
        vec![reserve(), reserve()],
        vec![reserve(), other()],
        vec![debit()],
        vec![reserve(), apply(Posting::Nothing)],
        vec![reserve(), apply(Posting::Return(m1(24)))],
        vec![reserve(), apply(Posting::Credit(m1(25)))],
        vec![reserve(), apply(Posting::Cancel(m1(25)))],
        vec![reserve(), debit(), debit()],
        // Остатки в отказе не равны остаткам A.
        vec![refuse()],
        // Проводка COMMIT не той суммы, что связана.
        vec![
            reserve(),
            apply(Posting::Debit {
                released: m1(24),
                accrued: m1(0),
                burned: m1(0),
            }),
        ],
        // Резерв не равен m + f привязки, меньше или больше.
        vec![prepare(Hold::Reserve(m1(24)))],
        vec![prepare(Hold::Reserve(m1(26)))],
        // Начислено и сожжено вместе не равны f привязки.
        vec![
            reserve(),
            apply(Posting::Debit {
                released: m1(25),
                accrued: m1(1),
                burned: m1(0),
            }),
        ],
    ] {
        assert_eq!(last(a(), contents.clone()), contradiction, "{contents:?}");
    }
    for contents in [
        vec![credit(), apply(Posting::Credit(m1(24)))],
        vec![credit(), apply(Posting::Cancel(m1(24)))],
        // Ожидаемое зачисление не равно m привязки, меньше или больше.
        vec![prepare(Hold::Credit(m1(24)))],
        vec![prepare(Hold::Credit(m1(26)))],
    ] {
        assert_eq!(last(b(), contents.clone()), contradiction, "{contents:?}");
    }
    for contents in [
        vec![bind(), bind()],
        vec![bind(), read(r(), 1, 40, Status::Pending)],
        vec![
            evidence("A", Verdict::Prepared),
            evidence("A", Verdict::Prepared),
        ],
        vec![result(Basis::Complete, 40), result(Basis::Deadline, 40)],
        vec![rise(39, 51)],
        vec![rise(40, 40)],
    ] {
        assert_eq!(last(d(), contents.clone()), contradiction, "{contents:?}");
    }
    let too_much = C::Prepare {
        binding: binding_of(intent("A", "B", m1(101), m1(0)), m1(0), m1(0)),
        hold: Hold::Reserve(m1(101)),
    };
    assert_eq!(
        last(a(), vec![too_much]),
        Err(Stop::Amount(AmountError::Negative))
    );
}

/// docs/d2/records.md#kinds: LINK называет уже привязанную X.
#[test]
fn a_link_to_an_unbound_x_stops() {
    let link = C::Link {
        key: r(),
        op_id: x(),
        intent: binding().intent,
    };
    let start = d();
    let record = start.propose(link).unwrap();
    assert_eq!(start.accept(record), Err(Stop::Contradiction));
}
