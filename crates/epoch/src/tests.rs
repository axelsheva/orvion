use std::collections::BTreeMap;

use format::registry::PlanKind;

use crate::*;

const ORV: u64 = 1_000_000;

/// Допущенный кандидат Auto с весом `weight` при минимуме и делителе 1000 ORV.
fn one(key: &str, operator: &str, weight: u64) -> Candidate {
    Candidate {
        key: key.into(),
        keys: true,
        operator: Some(operator.into()),
        stake: weight * 1000 * ORV,
        exit: false,
        violation: false,
        availability: Availability::Yes,
        bonus: 0,
        mode: Mode::Auto,
    }
}

/// `count` операторов по одному ключу.
fn many(prefix: &str, count: usize, weight: u64) -> Vec<Candidate> {
    (0..count)
        .map(|i| {
            let name = format!("{prefix}{i}");
            one(&name, &name, weight)
        })
        .collect()
}

fn input(committees: &[(&str, u8)], candidates: Vec<Candidate>) -> Input {
    let committee = |&(name, seats): &(&str, u8)| Committee {
        name: name.into(),
        seats,
    };
    Input {
        number: [7; 32],
        epoch: 3,
        kind: PlanKind::Change,
        plan: 1,
        rules: Rules {
            unit: ORV,
            minimum: 1000,
            divisor: 1000,
            variant: Variant::Stake,
        },
        committees: committees.iter().map(committee).collect(),
        candidates,
    }
}

fn composed(input: &Input) -> (Vec<Members>, BTreeMap<String, Refusal>) {
    match assign(input).unwrap().outcome {
        Outcome::New {
            committees,
            refused,
        } => {
            let name = |(key, why)| (String::from_utf8(key).unwrap(), why);
            (committees, refused.into_iter().map(name).collect())
        }
        previous => panic!("{previous:?}"),
    }
}

fn keys(members: &Members) -> Vec<String> {
    let key = |m: &Member| String::from_utf8(m.key.clone()).unwrap();
    members.members.iter().map(key).collect()
}

fn previous(input: &Input) -> (String, Cause) {
    match assign(input).unwrap().outcome {
        Outcome::Previous { committee, cause } => (committee, cause),
        new => panic!("{new:?}"),
    }
}

/// Сумма весов каждого оператора × 5 не больше W, и в комитете от 4 до мест.
fn safe(committees: &[Members]) {
    for c in committees {
        let total: u64 = c.members.iter().map(|m| m.weight).sum();
        let mut by = BTreeMap::new();
        for m in &c.members {
            *by.entry(&m.operator).or_insert(0) += m.weight;
        }
        assert!((4..=16).contains(&c.members.len()), "{c:?}");
        assert!(by.values().all(|own| own * 5 <= total), "{c:?}");
    }
}

/// Порядок очереди, посчитанный здесь по байтам из A08, а не кодом пакета.
fn queue(input: &Input, weights: &[(&str, u64)]) -> Vec<String> {
    let mut order: Vec<_> = weights
        .iter()
        .map(|&(key, weight)| {
            let hash = (0..weight)
                .map(|ticket| {
                    let mut bytes = input.number.to_vec();
                    bytes.extend(input.epoch.to_be_bytes());
                    bytes.push(input.kind as u8);
                    bytes.extend(input.plan.to_be_bytes());
                    bytes.extend(ticket.to_be_bytes());
                    bytes.extend(key.as_bytes());
                    format::hash(0x50, &bytes)
                })
                .min()
                .unwrap();
            (hash, key.to_string())
        })
        .collect();
    order.sort();
    order.into_iter().map(|(_, key)| key).collect()
}

fn pick<'a>(candidates: &'a mut [Candidate], key: &str) -> &'a mut Candidate {
    let found = candidates.iter_mut().find(|c| c.key == key.as_bytes());
    found.unwrap()
}

/// Имена `prefix0…` с одним весом.
fn named(prefix: &str, count: usize, weight: u64) -> Vec<(String, u64)> {
    (0..count)
        .map(|i| (format!("{prefix}{i}"), weight))
        .collect()
}

/// Очередь для входа с этими ключами и весами: по ней раздают роли, на порядок роли не влияют.
fn queue_of(plan: &Input, weights: &[(String, u64)]) -> Vec<String> {
    let borrowed: Vec<_> = weights.iter().map(|(k, w)| (k.as_str(), *w)).collect();
    queue(plan, &borrowed)
}

/// Первое число эпохи, при котором очередь подходит: перебор постоянный.
fn number_where(plan: &mut Input, weights: &[(String, u64)], fits: impl Fn(&str) -> bool) {
    let found = (0..=u8::MAX).find(|&seed| {
        plan.number = [seed; 32];
        fits(queue_of(plan, weights).last().unwrap())
    });
    assert!(found.is_some());
}

#[test]
fn order_is_the_smallest_ticket_hash_of_a_candidate() {
    let names: Vec<String> = (0..9).map(|i| format!("v{i}")).collect();
    let weights: Vec<(&str, u64)> = names.iter().map(|n| (n.as_str(), 10)).collect();
    let mut heavy = weights.clone();
    heavy[8].1 = 12;
    for weights in [weights, heavy] {
        let candidates = weights.iter().map(|&(n, w)| one(n, n, w)).collect();
        let mut input = input(&[("A", 16)], candidates);
        for kind in [PlanKind::Change, PlanKind::Move] {
            input.kind = kind;
            assert_eq!(keys(&composed(&input).0[0]), queue(&input, &weights));
        }
    }
}

#[test]
fn a_seat_goes_to_the_queue_not_to_the_input_order() {
    let mut input = input(&[("A", 16)], many("v", 17, 1));
    let names: Vec<String> = (0..17).map(|i| format!("v{i}")).collect();
    let weights: Vec<(&str, u64)> = names.iter().map(|n| (n.as_str(), 1)).collect();
    let last = queue(&input, &weights).pop().unwrap();
    let (committees, refused) = composed(&input);
    assert_eq!(refused, BTreeMap::from([(last, Refusal::NoSeat)]));
    safe(&committees);
    let first = assign(&input).unwrap();
    input.candidates.reverse();
    assert_eq!(assign(&input).unwrap(), first);
    assert!(!first.capture_checked);
}

#[test]
fn reordered_committees_and_candidates_give_the_same_answer() {
    let mut candidates = many("v", 30, 3);
    candidates[0].mode = Mode::Strict("B".into());
    candidates[1].mode = Mode::Preferred("AA".into());
    candidates[2].exit = true;
    let mut input = input(&[("AA", 8), ("B", 8), ("C", 8)], candidates);
    let first = assign(&input).unwrap();
    assert_eq!(assign(&input).unwrap(), first);
    input.committees.reverse();
    input.candidates.rotate_left(11);
    assert_eq!(assign(&input).unwrap(), first);
    // Метки сравнивают сначала по длине.
    let (committees, _) = composed(&input);
    let names: Vec<_> = committees.iter().map(|c| c.committee.as_str()).collect();
    assert_eq!(names, ["B", "C", "AA"]);
}

/// Дешёвые ключи не занимают у Auto столько же, сколько крупные: иначе честные выше 1/5.
#[test]
fn cheap_keys_do_not_freeze_four_committees() {
    let mut candidates = many("h", 20, 100);
    candidates.extend((0..100).map(|i| one(&format!("a{i}"), "attacker", 1)));
    let committees = [("A", 16), ("B", 16), ("C", 16), ("D", 16)];
    let mut plan = input(&committees, candidates);
    for seed in 0..10 {
        plan.number = [seed; 32];
        safe(&composed(&plan).0);
    }
}

#[test]
fn auto_takes_the_lightest_committee() {
    let (committees, refused) = composed(&input(&[("A", 16), ("B", 16)], many("v", 13, 1)));
    let sizes: Vec<_> = committees.iter().map(|c| c.members.len()).collect();
    assert_eq!(sizes, [7, 6]);
    assert!(refused.is_empty());
}

/// Q16 · а: Strict в заполненный комитет ждёт, хотя в другом есть место.
#[test]
fn q16a_strict_waits_for_its_committee() {
    let mut candidates = many("v", 12, 1);
    for (i, c) in candidates.iter_mut().enumerate() {
        c.mode = Mode::Strict(if i < 6 { "A" } else { "B" }.into());
    }
    let (committees, refused) = composed(&input(&[("A", 5), ("B", 16)], candidates));
    assert_eq!(committees[0].members.len(), 5);
    assert_eq!(refused.len(), 1, "{refused:?}");
    let (key, why) = refused.first_key_value().unwrap();
    assert_eq!(*why, Refusal::Waits);
    assert!(committees.iter().all(|c| !keys(c).contains(key)));
}

/// Q16 · б: Preferred из заполненного комитета получает место в другом.
#[test]
fn q16b_preferred_goes_to_another_committee() {
    let mut candidates = many("v", 12, 1);
    for c in &mut candidates[..6] {
        c.mode = Mode::Preferred("A".into());
    }
    // Комитета «нет» в плане нет: он недоступен.
    candidates[11].mode = Mode::Preferred("X".into());
    let (committees, refused) = composed(&input(&[("A", 5), ("B", 16)], candidates));
    assert!(refused.is_empty(), "{refused:?}");
    let placed = keys(&committees[0]).len() + keys(&committees[1]).len();
    assert_eq!(placed, 12);
    safe(&committees);
}

#[test]
fn preferred_takes_its_committee_even_when_another_is_lighter() {
    let mut candidates = many("v", 18, 1);
    for (i, c) in candidates.iter_mut().enumerate() {
        c.mode = if i < 12 {
            Mode::Preferred("B".into())
        } else {
            Mode::Strict("A".into())
        };
    }
    let (committees, refused) = composed(&input(&[("A", 16), ("B", 16)], candidates));
    assert!(refused.is_empty(), "{refused:?}");
    let b = keys(&committees[1]);
    assert_eq!(b.len(), 12);
    assert!((0..12).all(|i| b.contains(&format!("v{i}"))));
}

/// Веса комитетов равны, а мест занято по-разному: Auto идёт туда, где поставленных меньше.
#[test]
fn auto_breaks_a_tie_of_weights_by_the_member_count() {
    let weights = [named("c", 16, 1), named("h", 5, 3)].concat();
    let candidates = weights.iter().map(|(k, w)| one(k, k, *w)).collect();
    let mut plan = input(&[("A", 16), ("B", 16)], candidates);
    // Auto — последний в очереди: к этому месту оба комитета уже по 15.
    number_where(&mut plan, &weights, |last| last.starts_with('c'));
    let last = queue_of(&plan, &weights).pop().unwrap();
    for c in &mut plan.candidates {
        let heavy = c.key.starts_with(b"h");
        c.mode = Mode::Strict(if heavy { "B" } else { "A" }.into());
    }
    pick(&mut plan.candidates, &last).mode = Mode::Auto;
    let (committees, _) = composed(&plan);
    assert!(keys(&committees[1]).contains(&last));
    assert_eq!(committees[0].members.len(), 15);
}

#[test]
fn committees_are_checked_for_the_limit_in_their_order() {
    let weights = named("v", 12, 1);
    let mut plan = input(&[("A", 5), ("B", 16)], many("v", 12, 1));
    let q = queue_of(&plan, &weights);
    for (at, key) in q.iter().enumerate() {
        pick(&mut plan.candidates, key).mode = match at {
            0..5 => Mode::Strict("A".into()),
            5 => Mode::Preferred("A".into()),
            _ => Mode::Strict("B".into()),
        };
    }
    // В A два ключа x, в B два ключа y: y из Preferred, который в A не вошёл.
    for (at, operator) in [(0, "x"), (1, "x"), (5, "y"), (6, "y")] {
        pick(&mut plan.candidates, &q[at]).operator = Some(operator.into());
    }
    // Сначала A: убирают q1, Preferred переходит в A, и B становится верным сам.
    let (committees, refused) = composed(&plan);
    assert_eq!(
        refused,
        BTreeMap::from([(q[1].clone(), Refusal::OperatorLimit)])
    );
    safe(&committees);
}

#[test]
fn the_largest_operator_over_the_limit_loses_first() {
    let weights = [named("v", 14, 1), named("w", 1, 2)].concat();
    let candidates = weights.iter().map(|(k, w)| one(k, k, *w)).collect();
    let mut plan = input(&[("A", 14)], candidates);
    // Тяжёлый w0 сначала не помещается и входит на освободившееся место.
    number_where(&mut plan, &weights, |last| last == "w0");
    let q = queue_of(&plan, &weights);
    for at in [1, 2, 3, 4] {
        pick(&mut plan.candidates, &q[at]).operator = Some("x".into());
    }
    for at in [0, 5, 13] {
        pick(&mut plan.candidates, &q[at]).operator = Some("y".into());
    }
    // x = 4 и y = 3 из 14: оба выше, но убирают у x. После этого W = 15, и y проходит.
    let (committees, refused) = composed(&plan);
    assert_eq!(
        refused,
        BTreeMap::from([(q[4].clone(), Refusal::OperatorLimit)])
    );
    safe(&committees);
}

#[test]
fn previous_names_the_first_short_committee_and_its_own_cause() {
    let strict = |prefix: &str, count, name: &str| {
        let mut candidates = many(prefix, count, 1);
        for c in &mut candidates {
            c.mode = Mode::Strict(name.into());
        }
        candidates
    };
    let committees = [("A", 16), ("B", 16)];
    let both = [strict("a", 3, "A"), strict("b", 3, "B")];
    let plan = input(&committees, both.into_iter().flatten().collect());
    assert_eq!(previous(&plan), ("A".into(), Cause::Shortage));
    let second = [strict("a", 6, "A"), strict("b", 3, "B")];
    let plan = input(&committees, second.into_iter().flatten().collect());
    assert_eq!(previous(&plan), ("B".into(), Cause::Shortage));
}

#[test]
fn strict_for_a_committee_outside_the_plan_waits_and_is_not_in_w() {
    // Оператор o0 выше 1/5 только без веса ждущего: 2 из 7.
    let mut candidates = many("o", 6, 1);
    candidates.push(one("second", "o0", 1));
    candidates.push(Candidate {
        mode: Mode::Strict("X".into()),
        ..one("waiting", "w", 100)
    });
    let (committees, refused) = composed(&input(&[("A", 16)], candidates));
    assert_eq!(refused["waiting"], Refusal::Waits);
    assert_eq!(refused.len(), 2, "{refused:?}");
    assert!(refused.values().any(|why| *why == Refusal::OperatorLimit));
    assert_eq!(committees[0].members.len(), 6);
}

/// Q16 · в: три ключа одного оператора с весами 10, 8 и 6 в комитете с W = 100 — 24 больше 20.
#[test]
fn q16c_three_keys_of_one_operator_are_over_the_limit() {
    let mut candidates = vec![one("k10", "x", 10), one("k8", "x", 8), one("k6", "x", 6)];
    candidates.extend(many("v", 12, 6));
    candidates.push(one("v12", "v12", 4));
    let weights = input(&[("A", 16)], Vec::new());
    let (committees, refused) = composed(&input(&[("A", 16)], candidates));
    let mut all = vec![("k10", 10), ("k8", 8), ("k6", 6), ("v12", 4)];
    let names: Vec<String> = (0..12).map(|i| format!("v{i}")).collect();
    all.extend(names.iter().map(|n| (n.as_str(), 6)));
    // Убирают тот из трёх ключей, что в очереди последний.
    let last = queue(&weights, &all)
        .into_iter()
        .rfind(|key| key.starts_with('k'))
        .unwrap();
    assert_eq!(refused, BTreeMap::from([(last, Refusal::OperatorLimit)]));
    safe(&committees);
}

/// Q16 · г: безопасного состава для нового комитета нет — прежний состав у всего плана.
#[test]
fn q16d_one_unsafe_committee_keeps_the_previous_composition() {
    let mut candidates = many("v", 10, 1);
    for c in &mut candidates {
        c.mode = Mode::Strict("OLD".into());
    }
    candidates.extend(many("n", 4, 1).into_iter().map(|c| Candidate {
        mode: Mode::Strict("NEW".into()),
        ..c
    }));
    let plan = input(&[("OLD", 10), ("NEW", 16)], candidates);
    assert_eq!(previous(&plan), ("NEW".into(), Cause::OperatorLimit));
}

/// Q16 · д, ж и з. Доступность и срез реестра делает вызывающий.
#[test]
fn q16_availability_and_exit_request_come_from_the_caller() {
    let mut candidates = many("v", 8, 1);
    // 85 % высот меньше 90 %: вызывающий пишет «нет».
    candidates[0].availability = Availability::No;
    // ж: запрос записан до блока, закрепившего число, — он в срезе.
    candidates[1].exit = true;
    // з: запрос записан позже этого блока — в срезе его нет.
    candidates[2].exit = false;
    candidates[3].availability = Availability::Synced;
    let (committees, refused) = composed(&input(&[("A", 16)], candidates));
    let expected = [("v0", Refusal::Availability), ("v1", Refusal::Exit)];
    assert_eq!(
        refused,
        BTreeMap::from(expected.map(|(k, w)| (k.into(), w)))
    );
    assert!(keys(&committees[0]).contains(&"v2".into()));
    assert!(keys(&committees[0]).contains(&"v3".into()));
}

#[test]
fn exactly_one_fifth_passes_and_one_unit_more_fails() {
    for variant in [Variant::Stake, Variant::History] {
        let mut plan = input(&[("A", 16)], many("v", 5, 20));
        plan.rules.variant = variant;
        let (committees, refused) = composed(&plan);
        assert!(refused.is_empty());
        safe(&committees);
        // 21 из 101: 105 больше 101.
        plan.candidates[0].stake = 21 * 1000 * ORV;
        assert_eq!(previous(&plan), ("A".into(), Cause::OperatorLimit));
    }
}

#[test]
fn four_operators_keep_the_previous_composition() {
    let mut candidates = many("v", 4, 1);
    candidates.extend((0..4).map(|i| one(&format!("more{i}"), &format!("v{i}"), 1)));
    let plan = input(&[("A", 16)], candidates);
    assert_eq!(previous(&plan), ("A".into(), Cause::OperatorLimit));
    assert_eq!(
        previous(&input(&[("A", 16)], many("v", 3, 1))),
        ("A".into(), Cause::Shortage)
    );
    // На 4 места предел 1/5 не пройти.
    let four = input(&[("A", 4)], many("v", 40, 1));
    assert_eq!(previous(&four), ("A".into(), Cause::OperatorLimit));
}

#[test]
fn the_limit_is_per_committee_not_per_network() {
    let mut candidates = many("v", 6, 1);
    candidates.push(one("second", "v0", 1));
    for c in &mut candidates {
        c.mode = Mode::Strict("A".into());
    }
    candidates.extend(many("w", 12, 1).into_iter().map(|c| Candidate {
        mode: Mode::Strict("B".into()),
        ..c
    }));
    let (committees, refused) = composed(&input(&[("A", 16), ("B", 16)], candidates));
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(refused.values().all(|why| *why == Refusal::OperatorLimit));
    safe(&committees);
}

#[test]
fn a_removed_candidate_leaves_its_seat_to_the_next_one() {
    let mut candidates = many("h", 20, 1);
    candidates.extend((0..60).map(|i| one(&format!("a{i}"), "attacker", 1)));
    let (committees, refused) = composed(&input(&[("A", 16)], candidates));
    assert_eq!(committees[0].members.len(), 16);
    assert!(refused.values().any(|why| *why == Refusal::OperatorLimit));
    safe(&committees);
}

#[test]
fn every_new_composition_is_within_the_limit_in_both_variants() {
    let mut new = 0;
    for seed in 0..200u8 {
        let mut candidates = many("v", 12 + usize::from(seed % 30), 1);
        for (i, c) in candidates.iter_mut().enumerate() {
            let i = i as u64;
            c.operator = Some(format!("o{}", i % (5 + u64::from(seed) % 9)));
            c.stake = (1000 + i * i * 37 % 4001) * ORV;
            c.bonus = i * 13 % 101;
        }
        let mut plan = input(&[("A", 16), ("B", 7)], candidates);
        plan.number = [seed; 32];
        plan.rules.variant = [Variant::Stake, Variant::History][usize::from(seed % 2)];
        if let Outcome::New { committees, .. } = assign(&plan).unwrap().outcome {
            safe(&committees);
            new += 1;
        }
    }
    assert!((20..200).contains(&new), "{new}");
}

#[test]
fn the_bonus_is_added_before_the_only_rounding() {
    let mut candidates = many("v", 6, 2);
    // ⌊1999 × 1001 / 1 000 000⌋ = 2, а с округлением до надбавки вышло бы 1.
    for c in &mut candidates {
        c.stake = 1999 * ORV;
        c.bonus = 1;
    }
    let mut plan = input(&[("A", 16)], candidates);
    let weights = |plan: &Input| -> Vec<u64> {
        let (committees, _) = composed(plan);
        committees[0].members.iter().map(|m| m.weight).collect()
    };
    assert_eq!(weights(&plan), [1; 6]);
    plan.rules.variant = Variant::History;
    assert_eq!(weights(&plan), [2; 6]);
}

#[test]
fn units_minimum_and_divisor_come_from_the_input() {
    let mut plan = input(&[("A", 16)], many("v", 6, 1));
    plan.rules = Rules {
        unit: 10,
        minimum: 50,
        divisor: 20,
        variant: Variant::History,
    };
    for c in &mut plan.candidates {
        c.stake = 500;
        c.bonus = 100;
    }
    // Минимум проверяют без надбавки: 499 × 1,1 выше 500, а кандидата всё равно нет.
    plan.candidates[0].stake = 499;
    let (committees, refused) = composed(&plan);
    assert_eq!(refused, BTreeMap::from([("v0".into(), Refusal::Stake)]));
    assert!(committees[0].members.iter().all(|m| m.weight == 2));
}

#[test]
fn each_refusal_and_the_first_of_two() {
    // Отсев: с причины `from` и дальше плохо всё, называют первую.
    let order = [
        Refusal::NoKeys,
        Refusal::NoOperator,
        Refusal::Stake,
        Refusal::Exit,
        Refusal::Violation,
        Refusal::Availability,
    ];
    let spoil = |c: &mut Candidate, why| match why {
        Refusal::NoKeys => c.keys = false,
        Refusal::NoOperator => c.operator = None,
        Refusal::Stake => c.stake = 1000 * ORV - 1,
        Refusal::Exit => c.exit = true,
        Refusal::Violation => c.violation = true,
        _ => c.availability = Availability::No,
    };
    for (from, first) in order.iter().enumerate() {
        for only in [&order[from..=from], &order[from..]] {
            let mut candidates = many("v", 8, 1);
            for why in only {
                spoil(&mut candidates[0], *why);
            }
            // Отсев раньше мест: и Strict без комитета получает причину отсева.
            candidates[0].mode = Mode::Strict("X".into());
            let (_, refused) = composed(&input(&[("A", 16)], candidates));
            assert_eq!(refused, BTreeMap::from([("v0".into(), *first)]));
        }
    }
    // Свободных мест нет нигде: Strict «ждёт», Preferred и Auto — «нет места».
    let mut plan = input(&[("A", 5)], many("v", 12, 1));
    let q = queue_of(&plan, &named("v", 12, 1));
    pick(&mut plan.candidates, &q[5]).mode = Mode::Strict("A".into());
    pick(&mut plan.candidates, &q[6]).mode = Mode::Preferred("A".into());
    let (_, refused) = composed(&plan);
    assert_eq!(refused.len(), 7);
    assert_eq!(refused[&q[5]], Refusal::Waits);
    assert!(q[6..].iter().all(|key| refused[key] == Refusal::NoSeat));
}

#[test]
fn a_bad_input_is_an_error() {
    let good = || input(&[("A", 16)], many("v", 6, 1));
    let check = |expected, change: &dyn Fn(&mut Input)| {
        let mut plan = good();
        change(&mut plan);
        assert_eq!(assign(&plan).unwrap_err(), expected);
    };
    check(Error::Committees, &|p| p.committees.clear());
    check(Error::Committees, &|p| p.committees[0].seats = 3);
    check(Error::Committees, &|p| p.committees[0].seats = 17);
    check(Error::Committees, &|p| {
        p.committees.push(Committee {
            name: "A".into(),
            seats: 4,
        });
    });
    check(Error::Key, &|p| p.candidates.push(one("v0", "z", 1)));
    // Повтор ключа — ошибка, даже если один из двух не прошёл бы отсев.
    check(Error::Key, &|p| {
        p.candidates.push(Candidate {
            keys: false,
            ..one("v0", "z", 1)
        });
    });
    check(Error::Bonus, &|p| p.candidates[0].bonus = 101);
    // h проверяют и у того, кого отсеяли бы.
    check(Error::Bonus, &|p| {
        p.candidates[0].keys = false;
        p.candidates[0].bonus = 101;
    });
    check(Error::Rules, &|p| p.rules.unit = 0);
    check(Error::Rules, &|p| p.rules.divisor = 0);
    check(Error::Rules, &|p| p.rules.minimum = 999);
    check(Error::Rules, &|p| p.rules.unit = u64::MAX);
    check(Error::Rules, &|p| {
        p.rules.divisor = u64::MAX;
        p.rules.minimum = u64::MAX;
    });
    // Переполнение веса — ошибка, а не неверный вес.
    check(Error::Weight, &|p| {
        p.rules = Rules {
            unit: 1,
            minimum: 1,
            divisor: 1,
            variant: Variant::History,
        };
        for c in &mut p.candidates {
            c.stake = u64::MAX;
            c.bonus = 100;
        }
    });
    // Ровно предел билетов проходит, на единицу больше — нет.
    let mut plan = good();
    plan.candidates = many("v", 16, 1 << 16);
    assert!(assign(&plan).is_ok());
    plan.candidates[0].stake += 1000 * ORV;
    assert_eq!(assign(&plan), Err(Error::Weight));
}

/// AC-6: вход и ответы — общие со сценарием records/evidence/orvion-x09.61/t07.sh, который запускает `t07`.
#[test]
fn t07_and_epoch_agree_on_one_fifth() {
    let fifth = (
        include_str!("../../../records/evidence/orvion-x09.61/t07-fifth.txt"),
        include_str!("../../../records/evidence/orvion-x09.61/t07-fifth.out"),
    );
    let over = include_str!("../../../records/evidence/orvion-x09.61/t07-over.txt");
    let read = |text: &str, variant| {
        let words = |line: &str| line.split(' ').map(String::from).collect::<Vec<_>>();
        let lines: Vec<_> = text.lines().map(words).collect();
        let profile = |name: &str| {
            let line = lines.iter().find(|l| l[0] == "profile" && l[1] == name);
            line.unwrap()[2].parse::<u64>().unwrap()
        };
        let candidates = lines
            .iter()
            .filter(|l| l[0] == "stake")
            .map(|l| Candidate {
                stake: l[2].parse().unwrap(),
                ..one(&l[1], &l[3], 0)
            })
            .collect();
        let mut plan = input(&[("A", 16)], candidates);
        plan.rules = Rules {
            unit: profile("unit"),
            minimum: profile("minimum"),
            divisor: profile("weight"),
            variant,
        };
        plan
    };
    for variant in [Variant::Stake, Variant::History] {
        let (committees, refused) = composed(&read(fifth.0, variant));
        assert!(refused.is_empty());
        let mut members: Vec<_> = committees[0].members.iter().collect();
        members.sort_by(|a, b| a.key.cmp(&b.key));
        let mut text = String::new();
        for m in &members {
            let key = String::from_utf8_lossy(&m.key);
            text += &format!("member {key} {} {}\n", m.operator, m.weight);
        }
        let total: u64 = members.iter().map(|m| m.weight).sum();
        text += &format!("members {} {total}\n", members.len());
        assert_eq!(text, fifth.1);
        // Выше 1/5 обе программы видят нарушение, итоговые составы не сравнивают.
        match assign(&read(over, variant)).unwrap().outcome {
            Outcome::New { refused, .. } => {
                assert!(refused.iter().any(|r| r.1 == Refusal::OperatorLimit));
            }
            Outcome::Previous { cause, .. } => assert_eq!(cause, Cause::OperatorLimit),
        }
    }
}
