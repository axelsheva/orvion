//! ORV-09. Batch outcomes must represent the entire configured population.
use orvion_simulator::network::*;

#[test]
fn all_presets_repeat_and_strategies_share_inputs() {
    let list = studies();
    assert_eq!(list.len(), 10);
    for study in list {
        let r = study.compare().unwrap();
        assert_eq!(r, study.compare().unwrap());
        assert_eq!(r.rows.len(), 3);
        for row in &r.rows {
            assert_eq!(row.frames, row.paid + row.unfilled);
            assert_eq!(row.frames, study.plan.frames * study.plan.orders);
            assert_eq!(row.budget, row.turnover + row.costs.total() + row.refund);
            assert_eq!(row.reserved, 0);
            assert!(row.at_horizon <= row.paid);
        }
        println!(
            "{:?} {:?} paid, {:?} total",
            study.preset,
            r.rows.iter().map(|v| v.paid).collect::<Vec<_>>(),
            r.rows
                .iter()
                .map(|v| v.turnover + v.costs.total())
                .collect::<Vec<_>>()
        );
    }
}
#[test]
fn duration_parameters_and_costs_change_outcomes() {
    let mut spec = studies().remove(0);
    spec.days = 30;
    spec.orv_cents = 0;
    spec.hourly = 1;
    spec.plan.orders = 3;
    spec.plan.frames = 20;
    let base = spec.compare().unwrap();
    assert_eq!(base.horizon, 30 * 86400);
    assert!(
        base.rows
            .iter()
            .all(|row| row.margin.is_none() && row.energy > 0)
    );
    spec.cents *= 2;
    spec.orv_cents = 25;
    let costly = spec.compare().unwrap();
    for (a, b) in base.rows.iter().zip(&costly.rows) {
        assert!(b.margin.is_some());
        assert!(b.power_cost > a.power_cost);
        assert_eq!(a.turnover, b.turnover);
    }
    spec.plan.nodes = 1001;
    assert!(spec.compare().is_err());
    spec.plan.nodes = 10;
    spec.plan.orders = 500;
    spec.plan.frames = 201;
    assert!(spec.compare().is_err());
    spec.days = 1;
    spec.plan.orders = 30;
    spec.plan.frames = 1;
    assert!(spec.compare().is_err());
}
#[test]
#[ignore = "explicit 100k load check in release mode"]
fn full_day() {
    let spec = Study::control();
    let t = std::time::Instant::now();
    let r = spec.compare().unwrap();
    println!(
        "duration {:?}, bytes {}, {:?}",
        t.elapsed(),
        serde_json::to_vec(&r).unwrap().len(),
        r
    );
    assert_eq!(r.horizon, 86400);
    assert_eq!((r.providers, r.customers, r.orders), (1000, 100, 500));
    assert_eq!((r.novices, r.unstable, r.invalid), (200, 100, 30));
    for row in &r.rows {
        assert_eq!(row.frames, 100_000);
        assert_eq!(row.duplicates, row.submitted / 20);
        assert_eq!(row.paid + row.unfilled, 100_000);
        assert!(row.paid > 95_000);
        assert_eq!(row.reserved, 0);
        assert_eq!(row.budget, row.turnover + row.costs.total() + row.refund);
    }
}

#[test]
fn last_order_can_settle_after_the_horizon_without_an_eligible_offer() {
    let mut s = studies().remove(0);
    s.plan.orders = 48;
    s.plan.frames = 1;
    s.plan.nodes = 3;
    s.plan.deadline = 3600;
    s.vram = 512;
    let result = s.compare().unwrap();
    for r in result.rows {
        assert_eq!(r.settled, 86400 + 1800);
        assert_eq!(r.held_at_horizon, s.plan.per_frame());
        assert_eq!(r.assigned, 0);
        assert_eq!((r.checked, r.paid, r.unfilled, r.reserved), (0, 0, 48, 0));
        assert_eq!(r.budget, r.refund);
    }
}

#[test]
fn batch_matches_single_step_clock_for_each_policy() {
    let mut s = studies().remove(0);
    s.plan.orders = 1;
    s.plan.frames = 180;
    s.plan.fail_pct = 25;
    s.plan.duplicates = 35;
    s.plan.market.as_mut().unwrap().invalid = 20;
    let batch = s.compare().unwrap();
    for r in batch.rows {
        let mut p = s.plan.clone();
        p.market.as_mut().unwrap().terms.strategy = r.strategy;
        let mut live = Experiment::new(p).unwrap();
        live.advance(s.plan.deadline + 12).unwrap();
        live.audit().unwrap();
        let b = live.balance();
        assert_eq!(r.paid, live.stats.paid);
        assert_eq!(r.failed_leases, live.stats.expired);
        assert_eq!(r.duplicates, live.stats.duplicates);
        assert_eq!(r.checked, live.stats.checked);
        assert_eq!(r.disputes, live.stats.disputes);
        assert_eq!(r.settled, live.time);
        assert_eq!(
            (r.turnover, r.costs.total(), r.refund),
            (b.paid, b.charges, b.returned)
        );
        assert_eq!(
            r.seconds,
            live.nodes
                .iter()
                .map(|n| n.history.active_seconds)
                .sum::<u64>()
        );
    }
}

#[test]
#[ignore = "explicit worst-case load check in release mode"]
fn crowded_newcomers_with_no_open_slots_must_settle() {
    let mut s = Study::control();
    s.plan.deadline = 86400;
    s.hourly = 3600;
    let m = s.plan.market.as_mut().unwrap();
    m.novices = 100;
    m.unstable = 30;
    m.invalid = 70;
    let start = std::time::Instant::now();
    let out = s.compare().unwrap();
    println!(
        "full queue elapsed {:?}, paid {:?}",
        start.elapsed(),
        out.rows.iter().map(|r| r.paid).collect::<Vec<_>>()
    );
    assert_eq!((out.novices, out.unstable, out.invalid), (1000, 300, 700));
    for r in out.rows {
        assert_eq!(r.frames, r.paid + r.unfilled);
        assert!(r.invalid > 0 && r.restricted > 0);
        assert_eq!(r.reserved, 0);
        assert_eq!(r.budget, r.turnover + r.costs.total() + r.refund);
    }
}

#[test]
fn prepared_comparison_must_match_live_workspace_and_inputs() {
    let mut lab = Lab::open(None).unwrap();
    let mut spec = studies().remove(0);
    spec.plan.orders = 1;
    spec.plan.frames = 1;
    let request = |lab: &Lab, id: &str| {
        lab.command(
            Role::Simulator,
            Action::Compare {
                spec: Box::new(spec.clone()),
                source: None,
            },
            id,
        )
    };
    let old = request(&lab, "stale-compare");
    let result = Prepared::run(&spec).unwrap();
    lab.submit(lab.command(Role::Simulator, Action::Step, "one"))
        .unwrap();
    assert!(lab.submit_prepared(old, Some(result)).is_err());
    assert!(lab.results().is_empty());
    let mut other = spec.clone();
    other.watts += 1;
    assert!(
        lab.submit_prepared(
            request(&lab, "mismatch"),
            Some(Prepared::run(&other).unwrap())
        )
        .is_err()
    );
    assert!(lab.results().is_empty());
    lab.submit(lab.command(Role::Simulator, Action::Play, "resume"))
        .unwrap();
    let current = request(&lab, "valid-compare");
    let computed = Prepared::run(&spec).unwrap();
    let time = lab.net.time;
    lab.tick(2).unwrap();
    lab.submit_prepared(current.clone(), Some(computed))
        .unwrap();
    lab.submit(current).unwrap();
    assert_eq!(lab.net.time, time + 2);
    assert_eq!(lab.results().len(), 1);
    assert!(lab.playing());
}

#[test]
fn old_branch_source_survives_history_limit() {
    let mut lab = Lab::open(None).unwrap();
    let mut spec = studies().remove(0);
    spec.plan.orders = 1;
    spec.plan.frames = 1;
    for i in 1..=14 {
        spec.plan.seed = i;
        let action = Action::Compare {
            spec: Box::new(spec.clone()),
            source: (i > 1).then_some(1),
        };
        lab.submit(lab.command(Role::Simulator, action, &format!("study-{i}")))
            .unwrap();
    }
    let ids = lab.results().iter().map(|r| r.id).collect::<Vec<_>>();
    assert_eq!(ids, [14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 1]);
    assert_eq!(lab.results()[11].result.study.plan.seed, 1);
    let missing = Action::Compare {
        spec: Box::new(spec),
        source: Some(3),
    };
    assert!(
        lab.submit(lab.command(Role::Simulator, missing, "unknown"))
            .is_err()
    );
    assert_eq!(lab.results()[0].id, 14);
}
