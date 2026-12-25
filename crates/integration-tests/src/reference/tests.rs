//! Ожидаемые числа взяты из документов: docs/d1/answers.md#c1, docs/d3/a10-ledger.md#limits и #fee,
//! docs/d2/records.md#root. Журналы собраны руками.

use std::collections::{BTreeMap, BTreeSet};

use ledger::record::{Balances, Basis, Binding, Content, Hold, Posting, Record};
use types::{
    Amount, Expiry, Height, Intent, IntentFields, Kind, Label, List, MAX, Method, Mode, Number,
    OpId, Priority, Profile, Reason, RequestKey, Seq, Version,
};

use super::{Error, Expected, Key, Spent, Start, Value, check_refusal, expected, root};

fn label(text: &str) -> Label {
    Label::new(text).unwrap()
}

fn op(text: &str) -> OpId {
    OpId(label(text))
}

fn number(value: u64) -> Number {
    Number::new(value).unwrap()
}

fn height() -> Height {
    Height(number(40))
}

fn amount(profile: Profile, units: u64) -> Amount {
    Amount::new(profile, units).unwrap()
}

/// Привязка X. В M3 комиссия 14 и база 11, в M1 обе нулевые.
fn bound(profile: Profile, x: &str, from: &str, to: &str, m: u64, key: &str) -> Binding {
    let (fee, base) = match profile {
        Profile::M1 => (0, 0),
        Profile::M3 => (14, 11),
    };
    let intent = Intent::new(IntentFields {
        chain_id: label("N"),
        intent_v: Version::new(1).unwrap(),
        kind: Kind::Transfer,
        source: label(from),
        recipient: label(to),
        amount: amount(profile, m),
        expiry: Expiry::new(Height(number(50))).unwrap(),
        replay_key: label(key),
        fee_limit: amount(profile, fee),
        priority: Priority::Standard,
        mode: Mode::Model,
        protection_v: Version::new(1).unwrap(),
    })
    .unwrap();
    Binding {
        op_id: op(x),
        intent,
        rules_v: Version::new(1).unwrap(),
        epoch: number(2),
        bound_map: number(5),
        members: List::new(if from == to {
            vec![label(from)]
        } else {
            vec![label(from), label(to)]
        })
        .unwrap(),
        decider: label("D"),
        fee: amount(profile, fee),
        fee_base: amount(profile, base),
    }
}

/// X из C1: 25 от A к B, ключ K1.
fn c1() -> Binding {
    bound(Profile::M1, "X", "A", "B", 25, "K1")
}

fn record(owner: &str, content: Content) -> Record {
    let seq = Seq::new(number(1)).unwrap();
    Record {
        owner: label(owner),
        seq,
        prev: seq.prev(),
        content,
    }
}

fn bind(binding: Binding) -> Record {
    let key = RequestKey {
        chain_id: label("N"),
        authority: label("W"),
        method: Method::Submit,
        request_id: label("R"),
    };
    record("D", Content::Bind { key, binding })
}

fn result(x: &str, basis: Basis) -> Record {
    let content = Content::Result {
        op_id: op(x),
        basis,
        height: height(),
    };
    record("D", content)
}

/// Число подготовки нарочно неверное: эталон считает его сам.
fn prepare(owner: &str, binding: Binding) -> Record {
    let hold = Hold::Reserve(binding.fee);
    record(owner, Content::Prepare { binding, hold })
}

fn apply(owner: &str, x: &str, posting: Posting) -> Record {
    let content = Content::Apply {
        op_id: op(x),
        posting,
    };
    record(owner, content)
}

/// Проводки с нарочно неверными суммами.
fn debit() -> Posting {
    let broken = amount(Profile::M1, 999);
    Posting::Debit {
        released: broken,
        accrued: broken,
        burned: broken,
    }
}

fn credit() -> Posting {
    Posting::Credit(amount(Profile::M1, 999))
}

fn give_back() -> Posting {
    Posting::Return(amount(Profile::M1, 999))
}

fn refuse(owner: &str, binding: Binding, reason: Reason) -> Record {
    let zero = amount(Profile::M1, 0);
    let balances = Balances {
        free: zero,
        reserved: zero,
        pending_credit: zero,
        accrued_fee: zero,
        burned: zero,
    };
    let content = Content::Refuse {
        binding,
        reason,
        balances,
    };
    record(owner, content)
}

/// Вход с намерениями и комиссиями всех X, которые названы в записях.
fn known<'a>(mut start: Start, records: impl IntoIterator<Item = &'a Record>) -> Start {
    for record in records {
        if let Content::Bind { binding, .. }
        | Content::Prepare { binding, .. }
        | Content::Refuse { binding, .. } = &record.content
        {
            start
                .intents
                .insert(binding.op_id.clone(), binding.intent.clone());
            let pairs = start.fees.entry(binding.op_id.clone()).or_default();
            pairs.push((binding.fee, binding.fee_base));
        }
    }
    start
}

fn run(start: &Start, d: &[Record]) -> Result<Expected, Error> {
    expected(&known(start.clone(), d), d)
}

fn verify(start: &Start, before: &[Record], refusal: &Record) -> Result<(), Error> {
    let input = known(start.clone(), before.iter().chain([refusal]));
    check_refusal(&input, before, refusal)
}

fn start(profile: Profile, a: u64, b: u64) -> Start {
    let free = [("A", a), ("B", b)].map(|(who, units)| (label(who), amount(profile, units)));
    Start {
        free: BTreeMap::from(free),
        intents: BTreeMap::new(),
        fees: BTreeMap::new(),
        no_credit: BTreeSet::new(),
    }
}

/// free, reserved, pending_credit, accrued_fee, burned.
fn units(state: &Expected, who: &str) -> [u64; 5] {
    let b = state.balances[&label(who)];
    [
        b.free,
        b.reserved,
        b.pending_credit,
        b.accrued_fee,
        b.burned,
    ]
    .map(Amount::units)
}

fn commit(binding: Binding) -> [Record; 2] {
    let x = binding.op_id.0.as_str().to_owned();
    [bind(binding), result(&x, Basis::Complete)]
}

/// Все упоминания крейта правил в тексте, кроме `ledger::record` и имени документа A10.
fn foreign(source: &str) -> usize {
    let source = source.replace("a10-ledger.md", "");
    source
        .match_indices("ledger")
        .filter(|(at, name)| {
            let tail = source[at + name.len()..].strip_prefix("::record");
            !tail.is_some_and(|rest| {
                !rest.starts_with(|c: char| c.is_ascii_alphanumeric() || c == '_')
            })
        })
        .count()
}

/// AC-1: эталон берёт из крейта правил только типы записей.
#[test]
fn ac1_the_reference_names_only_record_types() {
    let source = include_str!("../reference.rs");
    assert!(source.contains("use ledger::record::"));
    assert_eq!(foreign(source), 0);
    for bad in [
        "use ledger::state::Ledger;",
        "use ledger::{record, state};",
        "use ledger as rules;",
        "use ledger :: state;",
        "ledger::records::x()",
        "use ledger::*;",
    ] {
        assert_eq!(foreign(bad), 1, "{bad}");
    }
}

/// AC-1: суммы проводок APPLY не меняют ожидаемого и позиции участника.
#[test]
fn ac1_a_broken_apply_sum_changes_nothing() {
    let start = start(Profile::M1, 100, 7);
    let mut all = commit(c1()).to_vec();
    all.extend([apply("A", "X", debit()), apply("B", "X", credit())]);
    let state = run(&start, &all).unwrap();
    assert_eq!(units(&state, "A"), [75, 0, 0, 0, 0]);
    assert_eq!(units(&state, "B"), [32, 0, 0, 0, 0]);

    // После COMMIT у A свободно ровно 75, что бы ни было написано в проводке.
    let before = [prepare("A", c1()), apply("A", "X", debit())];
    let next = |m| bound(Profile::M1, "Y", "A", "B", m, "K2");
    let true_refusal = refuse("A", next(76), Reason::Insufficient);
    assert_eq!(verify(&start, &before, &true_refusal), Ok(()));
    let false_refusal = refuse("A", next(75), Reason::Insufficient);
    assert_eq!(
        verify(&start, &before, &false_refusal),
        Err(Error::Refusal {
            op_id: op("Y"),
            due: None
        })
    );
}

/// Независимость: деньги берут из намерения входа, а не из привязки, которую записала роль.
#[test]
fn a_wrong_intent_in_the_records_changes_nothing() {
    let input = known(start(Profile::M1, 100, 7), &[bind(c1())]);
    let wrong = |x, key| bound(Profile::M1, x, "A", "B", 26, key);
    let state = expected(&input, &commit(wrong("X", "K1"))).unwrap();
    assert_eq!(units(&state, "A"), [75, 0, 0, 0, 0]);
    assert_eq!(units(&state, "B"), [32, 0, 0, 0, 0]);

    let before = [prepare("A", wrong("X", "K1"))];
    let next = known(input, &[bind(bound(Profile::M1, "Y", "A", "B", 75, "K2"))]);
    let refusal = refuse("A", wrong("Y", "K2"), Reason::Conflict);
    assert_eq!(
        check_refusal(&next, &before, &refusal),
        Err(Error::Refusal {
            op_id: op("Y"),
            due: None
        })
    );
}

/// Комиссию и базу задаёт вход: docs/d4/a19-verification.md#input. Иную пару роли эталон не принимает.
#[test]
fn a_fee_that_the_input_does_not_offer_is_an_error() {
    let paid = bound(Profile::M3, "X", "A", "B", 2_500, "K1");
    let pair = |fee, base| (amount(Profile::M3, fee), amount(Profile::M3, base));
    let with = |(fee, fee_base)| Binding {
        fee,
        fee_base,
        ..paid.clone()
    };
    let mut input = known(start(Profile::M3, 2_600, 700), &[bind(paid.clone())]);
    let fee_error = Error::Fee(op("X"));
    let next = bound(Profile::M3, "Y", "A", "B", 1, "K2");
    input = known(input, &[bind(next.clone())]);
    for wrong in [pair(14, 0), pair(500, 11)].map(with) {
        assert_eq!(
            expected(&input, &commit(wrong.clone())),
            Err(fee_error.clone())
        );
        // Комиссия 500 оправдала бы ложный INSUFFICIENT.
        let refusal = refuse("A", wrong.clone(), Reason::Insufficient);
        assert_eq!(check_refusal(&input, &[], &refusal), Err(fee_error.clone()));
        let refusal = refuse("A", next.clone(), Reason::Insufficient);
        let before = [prepare("A", wrong)];
        assert_eq!(
            check_refusal(&input, &before, &refusal),
            Err(fee_error.clone())
        );
    }

    // Вторую пару даёт строка `request`: привязка с ней верна.
    let offered = input.fees.get_mut(&op("X")).unwrap();
    offered.extend([pair(12, 9), pair(500, 11)]);
    let state = expected(&input, &commit(with(pair(12, 9)))).unwrap();
    assert_eq!(units(&state, "A"), [88, 0, 0, 8, 4]);
    // Пара из входа выше fee_limit 14 тоже неверна: D такую не привязывает.
    let above = commit(with(pair(500, 11)));
    assert_eq!(expected(&input, &above), Err(fee_error));
}

/// docs/d3/a10-ledger.md#numbers: в M1 комиссии нет.
#[test]
fn a_fee_in_m1_is_an_error() {
    let input = known(start(Profile::M1, 100, 7), &[bind(c1())]);
    let fee = amount(Profile::M1, 5);
    let wrong = Binding { fee, ..c1() };
    assert_eq!(expected(&input, &commit(wrong)), Err(Error::Fee(op("X"))));
}

/// docs/d3/a10-ledger.md#same-right: такую X не привязывают и не готовят.
#[test]
fn a_transfer_to_the_same_right_is_an_error() {
    let same = bound(Profile::M1, "X", "A", "A", 25, "K1");
    let other = bound(Profile::M1, "Y", "A", "B", 1, "K2");
    let input = known(
        start(Profile::M1, 100, 7),
        &[bind(same.clone()), bind(other.clone())],
    );
    let error = Err(Error::SameRight(op("X")));
    assert_eq!(expected(&input, &commit(same.clone())).map(drop), error);
    let refusal = refuse("A", same.clone(), Reason::Insufficient);
    assert_eq!(check_refusal(&input, &[], &refusal), error);
    let refusal = refuse("A", other, Reason::Insufficient);
    let before = [prepare("A", same)];
    assert_eq!(check_refusal(&input, &before, &refusal), error);
}

/// docs/d3/a10-ledger.md#participant: по X с записью участник новый отказ не пишет.
#[test]
fn a_refusal_of_a_recorded_x_is_an_error() {
    let x = bound(Profile::M1, "X", "A", "B", 80, "K1");
    let input = known(start(Profile::M1, 100, 7), &[bind(x.clone())]);
    let held = prepare("A", x.clone());
    for before in [
        vec![held.clone()],
        vec![held, apply("A", "X", debit())],
        vec![refuse("A", x.clone(), Reason::Insufficient)],
        vec![apply("A", "X", Posting::Nothing)],
    ] {
        for reason in [Reason::Conflict, Reason::Replay] {
            let refusal = refuse("A", x.clone(), reason);
            assert_eq!(
                check_refusal(&input, &before, &refusal),
                Err(Error::Repeat(op("X"))),
                "{before:?}"
            );
        }
    }
}

/// X без намерения во входе посчитать не из чего.
#[test]
fn a_binding_without_an_intent_is_an_error() {
    let start = start(Profile::M1, 100, 7);
    let missing = Error::NoIntent(op("X"));
    assert_eq!(expected(&start, &commit(c1())), Err(missing.clone()));
    let refusal = refuse("A", c1(), Reason::Replay);
    assert_eq!(check_refusal(&start, &[], &refusal), Err(missing));
}

/// AC-2: C1 даёт 75 и 32 при COMMIT, 100 и 7 при ABORT.
#[test]
fn ac2_c1_commit_and_abort() {
    let start = start(Profile::M1, 100, 7);
    let cases = [
        (Basis::Complete, 75, 32),
        (Basis::Deadline, 100, 7),
        (Basis::Refusal(label("B")), 100, 7),
    ];
    for (basis, a, b) in cases {
        let state = run(&start, &[bind(c1()), result("X", basis.clone())]).unwrap();
        assert_eq!(units(&state, "A"), [a, 0, 0, 0, 0], "{basis:?}");
        assert_eq!(units(&state, "B"), [b, 0, 0, 0, 0], "{basis:?}");
    }
    let open = run(&start, &[bind(c1())]).unwrap();
    assert_eq!(units(&open, "A"), [100, 0, 0, 0, 0]);
}

/// Итоги идут по порядку: B тратит то, что получил раньше.
#[test]
fn results_are_applied_in_the_order_of_d() {
    let start = start(Profile::M1, 100, 7);
    let back = bound(Profile::M1, "Y", "B", "A", 32, "K2");
    let mut d = vec![bind(back.clone()), bind(c1())];
    d.extend([result("X", Basis::Complete), result("Y", Basis::Complete)]);
    let state = run(&start, &d).unwrap();
    assert_eq!(units(&state, "A"), [107, 0, 0, 0, 0]);
    assert_eq!(units(&state, "B"), [0, 0, 0, 0, 0]);
    d.swap(2, 3);
    assert_eq!(run(&start, &d), Err(Error::Funds(op("Y"))));
}

/// Итог без привязки и второй итог той же X деньги не двигают.
#[test]
fn a_result_without_an_open_binding_is_an_error() {
    let start = start(Profile::M1, 100, 7);
    let unbound = Err(Error::Unbound(op("X")));
    assert_eq!(run(&start, &[result("X", Basis::Complete)]), unbound);
    let mut twice = commit(c1()).to_vec();
    twice.push(result("X", Basis::Complete));
    assert_eq!(run(&start, &twice), unbound);
}

/// AC-3: у каждой из пяти причин есть верный отказ и найденный ложный.
#[test]
fn ac3_every_reason_true_and_false() {
    let m1 = |x, from, to, m, key| bound(Profile::M1, x, from, to, m, key);
    // X — проверяемая операция A → B, Y — более ранняя.
    let x = |m, key| m1("X", "A", "B", m, key);
    let y = |m| prepare("A", m1("Y", "A", "B", m, "K1"));
    let plain = start(Profile::M1, 100, 7);
    let closed = Start {
        no_credit: BTreeSet::from([label("B")]),
        ..plain.clone()
    };
    let near = start(Profile::M1, 100, MAX - 25);
    let full = start(Profile::M1, 100, MAX - 24);
    let y_credit = || prepare("B", m1("Y", "A", "B", 10, "K2"));
    let low = start(Profile::M1, 100, MAX - 35);
    let closed_and_full = Start {
        no_credit: closed.no_credit.clone(),
        ..full.clone()
    };

    use Reason::{Conflict, Insufficient, Limit, Recipient, Replay};
    type Case<'a> = (
        &'a Start,
        Vec<Record>,
        &'a str,
        Binding,
        Reason,
        Option<Reason>,
    );
    let cases: Vec<Case> = vec![
        // REPLAY: ключ занят, израсходован, свободен после ABORT и в другом праве.
        (&plain, vec![y(25)], "A", x(25, "K1"), Replay, Some(Replay)),
        (
            &plain,
            vec![y(25), apply("A", "Y", debit())],
            "A",
            x(25, "K1"),
            Replay,
            Some(Replay),
        ),
        (
            &plain,
            vec![y(25), apply("A", "Y", give_back())],
            "A",
            x(25, "K1"),
            Replay,
            None,
        ),
        (&plain, vec![y(25)], "A", x(25, "K2"), Replay, None),
        // Ожидаемое зачисление с тем же ключом чужого права ключ A не занимает.
        (
            &plain,
            vec![prepare("A", m1("Y", "B", "A", 7, "K1"))],
            "A",
            x(25, "K1"),
            Replay,
            None,
        ),
        // CONFLICT и INSUFFICIENT: граница — свободно плюс связанное по другим X.
        (
            &plain,
            vec![y(80)],
            "A",
            x(25, "K2"),
            Conflict,
            Some(Conflict),
        ),
        (
            &plain,
            vec![y(80)],
            "A",
            x(100, "K2"),
            Conflict,
            Some(Conflict),
        ),
        (&plain, vec![y(80)], "A", x(20, "K2"), Conflict, None),
        (
            &plain,
            vec![],
            "A",
            x(101, "K2"),
            Conflict,
            Some(Insufficient),
        ),
        (
            &plain,
            vec![],
            "A",
            x(101, "K2"),
            Insufficient,
            Some(Insufficient),
        ),
        (
            &plain,
            vec![y(80)],
            "A",
            x(101, "K2"),
            Insufficient,
            Some(Insufficient),
        ),
        (&plain, vec![], "A", x(100, "K2"), Insufficient, None),
        // ABORT вернул связанное в свободное.
        (
            &plain,
            vec![y(80), apply("A", "Y", give_back())],
            "A",
            x(100, "K2"),
            Conflict,
            None,
        ),
        // RECIPIENT.
        (
            &closed,
            vec![],
            "B",
            x(25, "K1"),
            Recipient,
            Some(Recipient),
        ),
        (&plain, vec![], "B", x(25, "K1"), Recipient, None),
        // LIMIT: остаток и ожидаемые зачисления.
        (&full, vec![], "B", x(25, "K1"), Limit, Some(Limit)),
        (&near, vec![], "B", x(25, "K1"), Limit, None),
        (&low, vec![y_credit()], "B", x(25, "K1"), Limit, None),
        (&low, vec![y_credit()], "B", x(26, "K1"), Limit, Some(Limit)),
        // Применённое зачисление считают один раз.
        (
            &low,
            vec![y_credit(), apply("B", "Y", credit())],
            "B",
            x(25, "K1"),
            Limit,
            None,
        ),
        // Причина не первой нарушенной строки.
        (
            &plain,
            vec![y(80)],
            "A",
            x(101, "K1"),
            Insufficient,
            Some(Replay),
        ),
        (
            &closed_and_full,
            vec![],
            "B",
            x(25, "K1"),
            Limit,
            Some(Recipient),
        ),
    ];
    for (i, (from, before, owner, binding, reason, due)) in cases.into_iter().enumerate() {
        let refusal = refuse(owner, binding, reason);
        let want = if due == Some(reason) {
            Ok(())
        } else {
            Err(Error::Refusal {
                op_id: op("X"),
                due,
            })
        };
        assert_eq!(verify(from, &before, &refusal), want, "случай {i}");
    }
    assert_eq!(verify(&plain, &[], &bind(c1())), Err(Error::NotRefusal));
}

/// docs/d3/a10-ledger.md#limits, B: в предел входят связанное и начисленная комиссия, сожжённое — нет.
#[test]
fn the_limit_counts_reserved_and_accrued() {
    let start = start(Profile::M3, 100, MAX - 25);
    let sent = || bound(Profile::M3, "Z", "B", "A", 1, "K9");
    let next = |m| bound(Profile::M3, "X", "A", "B", m, "K1");
    let limit = |before: &[Record], m| verify(&start, before, &refuse("B", next(m), Reason::Limit));
    // Связано 15: занятое у B не изменилось, MAX − 25.
    let held = [prepare("B", sent())];
    assert!(limit(&held, 25).is_err());
    assert_eq!(limit(&held, 26), Ok(()));
    // После COMMIT: свободно MAX − 40 и начислено 9, итого MAX − 31.
    let done = [prepare("B", sent()), apply("B", "Z", debit())];
    assert!(limit(&done, 31).is_err());
    assert_eq!(limit(&done, 32), Ok(()));
}

fn pairs(who: &str, free: u64, spent: Option<(&str, &str)>) -> BTreeMap<Key, Value> {
    let owner = label(who);
    let balance = |name, units| {
        let key = Key::Balance {
            owner: owner.clone(),
            account: owner.clone(),
            name,
        };
        (key, Value::Units(units))
    };
    let mut root = BTreeMap::from([
        balance("free", free),
        balance("reserved", 0),
        balance("order_reserved", 0),
        balance("pledged", 0),
        balance("accrued_fee", 0),
        (
            Key::Burned {
                owner: owner.clone(),
            },
            Value::Units(0),
        ),
    ]);
    if let Some((key, x)) = spent {
        let spent = Key::Spent {
            owner: owner.clone(),
            source: owner.clone(),
            replay_key: label(key),
        };
        root.insert(spent, Value::Op(op(x)));
    }
    root
}

fn root_of(state: &Expected, who: &str) -> BTreeMap<Key, Value> {
    let owner = label(who);
    root(&owner, &state.balances[&owner], &state.spent)
}

/// AC-4: корни A и B после COMMIT — пример docs/d2/records.md#root.
#[test]
fn ac4_c1_roots_after_commit() {
    let state = run(&start(Profile::M1, 100, 7), &commit(c1())).unwrap();
    assert_eq!(root_of(&state, "A"), pairs("A", 75, Some(("K1", "X"))));
    assert_eq!(root_of(&state, "B"), pairs("B", 32, None));
}

/// AC-5: сумма остатков выше MAX не переполняется.
#[test]
fn ac5_a_total_above_max() {
    let one = bound(Profile::M1, "X", "A", "B", 1, "K1");
    let state = run(&start(Profile::M1, MAX, MAX - 1), &commit(one)).unwrap();
    assert_eq!(state.total(), 1_999_999_999_997);
}

/// AC-6: M3, f = 14, база 11: списано m + 14, начислено 9, сожжено 5.
#[test]
fn ac6_m3_fee() {
    let paid = bound(Profile::M3, "X", "A", "B", 2_500, "K1");
    let state = run(&start(Profile::M3, 10_000, 700), &commit(paid.clone())).unwrap();
    assert_eq!(units(&state, "A"), [7_486, 0, 0, 9, 5]);
    assert_eq!(units(&state, "B"), [3_200, 0, 0, 0, 0]);
    assert_eq!(state.total(), 10_695);
    let aborted = [bind(paid), result("X", Basis::Deadline)];
    let state = run(&start(Profile::M3, 10_000, 700), &aborted).unwrap();
    assert_eq!(units(&state, "A"), [10_000, 0, 0, 0, 0]);
}

/// AC-7: COMMIT без денег у A и выше предела у B найдены и названы по X.
#[test]
fn ac7_commit_without_funds_or_above_the_limit() {
    let c1_with = |a, b| run(&start(Profile::M1, a, b), &commit(c1()));
    assert!(c1_with(25, MAX - 25).is_ok());
    assert_eq!(c1_with(24, 7), Err(Error::Funds(op("X"))));
    assert_eq!(c1_with(100, MAX - 24), Err(Error::Limit(op("X"))));
    // Комиссия входит в нужные деньги.
    let paid = commit(bound(Profile::M3, "X", "A", "B", 2_500, "K1"));
    assert!(run(&start(Profile::M3, 2_514, 0), &paid).is_ok());
    assert_eq!(
        run(&start(Profile::M3, 2_513, 0), &paid),
        Err(Error::Funds(op("X")))
    );
}

/// AC-8: после ABORT расхода в корне нет, pending_credit и занятый ключ в корень не входят.
#[test]
fn ac8_an_abort_and_open_holds_leave_no_trace_in_the_root() {
    let start = start(Profile::M1, 100, 7);
    for d in [
        vec![bind(c1()), result("X", Basis::Deadline)],
        vec![bind(c1())],
    ] {
        let state = run(&start, &d).unwrap();
        assert_eq!(state.spent, Spent::new());
        assert_eq!(root_of(&state, "A"), pairs("A", 100, None));
        assert_eq!(root_of(&state, "B"), pairs("B", 7, None));
    }
    let state = run(&start, &[]).unwrap();
    let waiting = Balances {
        pending_credit: amount(Profile::M1, 25),
        ..state.balances[&label("B")]
    };
    assert_eq!(
        root(&label("B"), &waiting, &state.spent),
        pairs("B", 7, None)
    );
}
