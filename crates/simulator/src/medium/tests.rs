//! Ожидаемые длины и остатки — из docs/d2/recovery.md#cuts, ветвь COMMIT случая C1.

use ledger::record::{
    Balances, Basis, Binding, Content as C, Denial, Hold, Posting, Status, Verdict,
};
use ledger::state::{Participant, Role};
use types::{
    Amount, Expiry, Height, Intent, IntentFields, Kind, Label, List, Method, Mode, Number, OpId,
    Outcome, Priority, Profile, Reason, RecordKind, RequestKey, Version,
};

use super::*;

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

fn m1(units: u64) -> Amount {
    Amount::new(Profile::M1, units).unwrap()
}

fn expiry() -> Expiry {
    Expiry::new(height(50)).unwrap()
}

/// A переводит B 25 без комиссии.
fn intent() -> Intent {
    Intent::new(IntentFields {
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
    })
    .unwrap()
}

fn binding() -> Binding {
    Binding {
        op_id: x(),
        intent: intent(),
        rules_v: Version::new(1).unwrap(),
        epoch: number(2),
        bound_map: number(5),
        members: List::new(vec![label("A"), label("B")]).unwrap(),
        decider: label("D"),
        fee: m1(0),
        fee_base: m1(0),
    }
}

fn key(method: Method, id: &str) -> RequestKey {
    RequestKey {
        chain_id: label("N"),
        authority: label("W"),
        method,
        request_id: label(id),
    }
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

fn bind() -> C {
    C::Bind {
        key: key(Method::Submit, "R"),
        binding: binding(),
    }
}

fn read(id: &str, position: u64, status: Status) -> C {
    C::Read {
        key: key(Method::Status, id),
        op_id: x(),
        expiry: expiry(),
        position: number(position),
        height: height(40),
        status,
    }
}

fn evidence(participant: &str) -> C {
    C::Evidence {
        op_id: x(),
        participant: label(participant),
        verdict: Verdict::Prepared,
        height: height(40),
    }
}

fn result() -> C {
    C::Result {
        op_id: x(),
        basis: Basis::Complete,
        height: height(40),
    }
}

fn prepare(hold: Hold) -> C {
    C::Prepare {
        binding: binding(),
        hold,
    }
}

fn reserve() -> C {
    prepare(Hold::Reserve(m1(25)))
}

fn apply(posting: Posting) -> C {
    C::Apply {
        op_id: x(),
        posting,
    }
}

fn debit() -> C {
    apply(Posting::Debit {
        released: m1(25),
        accrued: m1(0),
        burned: m1(0),
    })
}

/// Обычный переход роли: запись, тело, сдвиг границы, принятие.
fn run(journal: &mut Journal, start: Ledger, contents: Vec<C>) -> Ledger {
    contents.into_iter().fold(start, |ledger, content| {
        let record = ledger.propose(content).unwrap();
        journal
            .write(Body::Whole(Box::new(record.clone())))
            .unwrap();
        journal.commit().unwrap();
        ledger.accept(record).unwrap().0
    })
}

fn participant(ledger: &Ledger) -> &Participant {
    match ledger.role() {
        Role::Participant(participant) => participant,
        Role::Decider(_) | Role::Committee(..) => panic!("ожидался участник"),
    }
}

/// Свободно, связано, ожидаемое зачисление.
fn money(ledger: &Ledger) -> (u64, u64, u64) {
    let Balances {
        free,
        reserved,
        pending_credit,
        ..
    } = participant(ledger).balances(ledger.owner());
    (free.units(), reserved.units(), pending_credit.units())
}

/// AC-1: тело выше границы ещё не принято, после сдвига оно принято и входит в состояние.
fn boundary_moves(start: Ledger, prefix: Vec<C>, content: C, kind: RecordKind) {
    let mut journal = Journal::default();
    let ledger = run(&mut journal, start.clone(), prefix);
    let before = journal.accepted().unwrap().to_vec();
    let record = ledger.propose(content).unwrap();
    assert_eq!(record.content.kind(), kind);

    journal
        .write(Body::Whole(Box::new(record.clone())))
        .unwrap();
    assert_eq!(journal.accepted().unwrap(), before);
    journal.commit().unwrap();

    let after = [before, vec![record.clone()]].concat();
    assert_eq!(journal.accepted().unwrap(), after);
    let expected = ledger.accept(record).unwrap().0;
    assert_eq!(journal.recover(start), Ok(expected));
}

#[test]
fn ac1_boundary_moves_over_bind() {
    boundary_moves(d(), vec![], bind(), RecordKind::Bind);
}

#[test]
fn ac1_boundary_moves_over_link() {
    let link = C::Link {
        key: key(Method::Submit, "R2"),
        op_id: x(),
        intent: intent(),
    };
    boundary_moves(d(), vec![bind()], link, RecordKind::Link);
}

#[test]
fn ac1_boundary_moves_over_deny() {
    let deny = C::Deny {
        key: key(Method::Submit, "R"),
        op_id: x(),
        intent: intent(),
        height: height(51),
        fee: m1(0),
        denial: Denial::Expired,
    };
    boundary_moves(d(), vec![], deny, RecordKind::Deny);
}

#[test]
fn ac1_boundary_moves_over_read() {
    let content = read("S", 1, Status::Pending);
    boundary_moves(d(), vec![bind()], content, RecordKind::Read);
}

#[test]
fn ac1_boundary_moves_over_evidence() {
    boundary_moves(d(), vec![bind()], evidence("A"), RecordKind::Evidence);
}

#[test]
fn ac1_boundary_moves_over_height() {
    let rise = C::Height {
        previous: height(40),
        new: height(51),
        epoch: number(2),
    };
    boundary_moves(d(), vec![], rise, RecordKind::Height);
}

#[test]
fn ac1_boundary_moves_over_result() {
    let prefix = vec![bind(), evidence("A"), evidence("B")];
    boundary_moves(d(), prefix, result(), RecordKind::Result);
}

#[test]
fn ac1_boundary_moves_over_prepare() {
    boundary_moves(a(), vec![], reserve(), RecordKind::Prepare);
}

#[test]
fn ac1_boundary_moves_over_refuse() {
    let refuse = C::Refuse {
        binding: binding(),
        reason: Reason::Recipient,
        balances: participant(&b()).balances(b().owner()),
    };
    boundary_moves(b(), vec![], refuse, RecordKind::Refuse);
}

#[test]
fn ac1_boundary_moves_over_apply() {
    boundary_moves(a(), vec![reserve()], debit(), RecordKind::Apply);
}

/// AC-2: у A принята подготовка, роль останавливают на записи применения (n = 2).
/// Возвращает хвост до возврата, длину журнала, деньги и номер следующей записи.
fn stop_at(point: Point) -> (Option<Body>, usize, (u64, u64, u64), u64) {
    let mut journal = Journal::default();
    let ledger = run(&mut journal, a(), vec![reserve()]);
    let record = ledger.propose(debit()).unwrap();
    journal.write_until(record, point).unwrap();
    let tail = journal.tail.clone();

    let ledger = journal.recover(a()).unwrap();

    assert_eq!(journal.tail, None);
    // Отброшенный хвост уже нельзя принять.
    assert_eq!(journal.commit(), Err(Error::NoBody));
    let next = ledger.propose(apply(Posting::Nothing)).unwrap();
    let length = journal.accepted().unwrap().len();
    (tail, length, money(&ledger), next.seq.number().get())
}

fn whole_debit() -> Body {
    let prepared = run(&mut Journal::default(), a(), vec![reserve()]);
    Body::Whole(Box::new(prepared.propose(debit()).unwrap()))
}

const BEFORE: (u64, u64, u64) = (75, 25, 0);
const AFTER: (u64, u64, u64) = (75, 0, 0);

#[test]
fn ac2_point_1_keeps_the_previous_journal() {
    assert_eq!(stop_at(Point::Nothing), (None, 1, BEFORE, 2));
}

#[test]
fn ac2_point_2_drops_the_torn_tail() {
    assert_eq!(stop_at(Point::TornBody), (Some(Body::Torn), 1, BEFORE, 2));
}

#[test]
fn ac2_point_3_drops_the_whole_tail() {
    let expected = (Some(whole_debit()), 1, BEFORE, 2);
    assert_eq!(stop_at(Point::WholeBody), expected);
}

#[test]
fn ac2_point_4_keeps_the_record() {
    assert_eq!(stop_at(Point::Committed), (None, 2, AFTER, 3));
}

#[test]
fn ac2_point_5_is_point_4_for_the_medium() {
    assert_eq!(stop_at(Point::Sent), (None, 2, AFTER, 3));
}

#[test]
fn ac3_unknown_boundary_gives_no_state_and_changes_nothing() {
    let mut journal = Journal::default();
    run(&mut journal, a(), vec![reserve()]);
    let accepted = journal.accepted.clone();
    // Хвост целый: без неизвестной границы сдвиг и возврат прошли бы.
    journal.write(whole_debit()).unwrap();
    journal.lose_boundary();

    assert_eq!(journal.recover(a()), Err(Error::Unknown));
    assert_eq!(journal.write(Body::Torn), Err(Error::Unknown));
    assert_eq!(journal.commit(), Err(Error::Unknown));

    assert_eq!(journal.accepted(), Err(Error::Unknown));
    assert_eq!(journal.accepted, accepted);
    assert_eq!(journal.tail, Some(whole_debit()));
}

#[test]
fn ac4_states_of_all_roles_come_back_from_the_medium() {
    let mut medium = Medium::new("шаг 0");
    // Все три Ledger отброшены сразу: дальше есть только носитель.
    run(&mut medium.a, a(), vec![reserve(), debit()]);
    let credit = apply(Posting::Credit(m1(25)));
    run(
        &mut medium.b,
        b(),
        vec![prepare(Hold::Credit(m1(25))), credit],
    );
    let decided = vec![
        bind(),
        evidence("A"),
        read("S", 2, Status::Pending),
        evidence("B"),
        result(),
        read("S2", 5, Status::Final(Outcome::Commit)),
    ];
    run(&mut medium.d, d(), decided);
    medium.leader.replace("шаг 1").unwrap();
    medium.leader.replace("шаг 2").unwrap();

    let at_a = medium.a.recover(a()).unwrap();
    let at_b = medium.b.recover(b()).unwrap();
    let at_d = medium.d.recover(d()).unwrap();

    // Строка (2, 2, 6) таблицы: A свободно 75, B свободно 32.
    assert_eq!((at_a.position(), money(&at_a)), (number(2), (75, 0, 0)));
    assert_eq!((at_b.position(), money(&at_b)), (number(2), (32, 0, 0)));
    assert_eq!(at_d.position(), number(6));
    let Role::Decider(decider) = at_d.role() else {
        panic!("ожидался D")
    };
    assert_eq!(decider.results[&x()], (Basis::Complete, height(40)));
    assert!(decider.saved(&key(Method::Status, "S2")).is_some());
    assert_eq!(medium.leader.read(), Ok(&"шаг 2"));
}

#[test]
fn ac4_unknown_leader_cell_is_not_read_or_replaced() {
    let mut medium = Medium::new(1);
    medium.leader.lose_boundary();
    assert_eq!(medium.leader.read(), Err(Error::Unknown));
    assert_eq!(medium.leader.replace(2), Err(Error::Unknown));
    assert_eq!(medium.leader.read(), Err(Error::Unknown));
}

#[test]
fn ac5_boundary_of_one_journal_does_not_move_the_others() {
    let mut medium = Medium::new(());
    let at_a = a().propose(reserve()).unwrap();
    let at_b = b().propose(prepare(Hold::Credit(m1(25)))).unwrap();
    let at_d = d().propose(bind()).unwrap();
    for (journal, record) in [
        (&mut medium.a, at_a),
        (&mut medium.b, at_b),
        (&mut medium.d, at_d),
    ] {
        journal.write(Body::Whole(Box::new(record))).unwrap();
    }
    let (b_tail, d_tail) = (medium.b.tail.clone(), medium.d.tail.clone());

    medium.a.commit().unwrap();

    assert_eq!(medium.a.accepted().unwrap().len(), 1);
    assert!(medium.b.accepted().unwrap().is_empty() && medium.d.accepted().unwrap().is_empty());
    assert_eq!((medium.b.tail, medium.d.tail), (b_tail, d_tail));
}

#[test]
fn ac5_boundary_does_not_move_without_a_new_whole_body() {
    let mut journal = Journal::default();
    assert_eq!(journal.commit(), Err(Error::NoBody));
    run(&mut journal, a(), vec![reserve()]);
    // Прежнее тело уже принято и новым не считается.
    assert_eq!(journal.commit(), Err(Error::NoBody));
    journal.write(Body::Torn).unwrap();
    assert_eq!(journal.commit(), Err(Error::NoBody));
    assert_eq!(journal.accepted().unwrap().len(), 1);
}

#[test]
fn a_stop_of_the_fold_makes_the_boundary_unknown_and_keeps_the_data() {
    let mut journal = Journal::default();
    run(&mut journal, a(), vec![reserve()]);
    let accepted = journal.accepted.clone();
    // Хвост целый: без остановки сдвиг прошёл бы.
    journal.write(whole_debit()).unwrap();
    // Журнал A поверх начального состояния B — чужой.
    assert_eq!(journal.recover(b()), Err(Error::Stop(Stop::Owner)));

    assert_eq!(journal.write(Body::Torn), Err(Error::Unknown));
    assert_eq!(journal.commit(), Err(Error::Unknown));
    assert_eq!(journal.recover(a()), Err(Error::Unknown));
    assert_eq!(journal.accepted(), Err(Error::Unknown));

    assert_eq!(journal.accepted, accepted);
    assert_eq!(journal.tail, Some(whole_debit()));
}

#[test]
fn a_new_body_replaces_the_old_tail() {
    let mut journal = Journal::default();
    journal.write(whole_debit()).unwrap();
    journal.write(Body::Torn).unwrap();
    assert_eq!(journal.tail, Some(Body::Torn));
    assert_eq!(journal.commit(), Err(Error::NoBody));
}
