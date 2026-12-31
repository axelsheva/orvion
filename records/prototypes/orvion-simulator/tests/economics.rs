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
