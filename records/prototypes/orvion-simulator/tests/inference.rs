use orvion_simulator::network::{Action, Checked, Edit, Lab, Role, UNIT, inference::*};

fn apply(lab: &mut Lab, role: Role, edit: Edit) -> Checked<()> {
    let id = format!("inference-{}", lab.net.inference.epoch);
    let command = lab.command(role, Action::Edit { edit }, &id);
    lab.submit(command.clone())?;
    let previous = lab.net.balance();
    lab.submit(command)?;
    let now = lab.net.balance();
    assert_eq!(
        (
            previous.paid,
            previous.charges,
            previous.available,
            previous.reserved
        ),
        (now.paid, now.charges, now.available, now.reserved)
    );
    lab.net.audit()
}
fn terms() -> Terms {
    Terms::Launch {
        model: Model::Lyra,
        seed: 42,
    }
}
fn authorize(lab: &mut Lab, terms: Terms, sample: Sample) -> Checked<()> {
    let run = lab.net.inference.quote(terms)?;
    let ticket = format!("ticket-{}", run.epoch);
    let consent = terms.passport().map(|_| Consent {
        choice: Choice {
            sample,
            mode: Mode::Encrypted,
        },
        skip_trial: sample == Sample::Broken,
        confirmed: true,
    });
    apply(
        lab,
        Role::Desktop,
        Edit::Inference {
            run,
            consent,
            ticket,
        },
    )
}
fn step(lab: &mut Lab, event: Event) -> Checked<()> {
    let order = lab.net.inference.orders.len() as u32;
    apply(
        lab,
        Role::Simulator,
        Edit::InferenceTime {
            order,
            epoch: lab.net.inference.epoch,
            event,
        },
    )
}
fn setup(fault: Fault, sample: Sample) -> Lab {
    let mut lab = Lab::open(None).unwrap();
    authorize(&mut lab, terms(), sample).unwrap();
    if sample != Sample::Broken {
        step(&mut lab, Event::Configure { fault }).unwrap();
    }
    for e in [
        Event::Batch {},
        Event::Submit {},
        Event::Publish {},
        Event::Verify {},
    ] {
        step(&mut lab, e).unwrap()
    }
    lab
}
fn pay(lab: &mut Lab) {
    assert!(step(lab, Event::Pay {}).is_err());
    step(lab, Event::Wait {}).unwrap();
    step(lab, Event::Pay {}).unwrap();
    assert!(step(lab, Event::Pay {}).is_err());
}

#[test]
fn t15_all_positions_and_both_lengths_matter() {
    let expected = vec![12; 512];
    for i in 0..512 {
        let mut changed = expected.clone();
        changed[i] += 1;
        assert_eq!(compare(&expected, &changed).first, Some(i + 1));
    }
    for (l, r) in [(0, 512), (512, 511), (1, 512), (512, 0)] {
        assert_eq!(
            compare(&expected[..l], &expected[..r]).first,
            Some(l.min(r) + 1)
        )
    }
    for (fault, first, matches) in [
        (Fault::Last, 512, 511),
        (Fault::Short, 512, 511),
        (Fault::Smaller, 119, 509),
    ] {
        let l = setup(fault, Sample::Brief);
        let o = &l.net.inference.orders[0];
        assert_eq!(o.phase(), Phase::Disputed);
        let cmp = o.last().unwrap().comparison.unwrap();
        assert_eq!((cmp.first, cmp.matched), (Some(first), matches));
        let evidence = l.net.inference.detail(1, 10, 1).unwrap();
        assert_eq!(evidence["reference"][511], 416);
        if fault == Fault::Last {
            assert_eq!(evidence["submitted"][511], 461)
        }
        if fault == Fault::Short {
            assert_eq!(cmp.submitted, 511)
        }
        assert_eq!(o.totals().held, 1_720_000);
        assert_eq!(o.allocated(), 910_000);
    }
}

#[test]
fn ten_independent_repeats_pay_after_availability_and_objection_even_without_collection() {
    let mut l = setup(Fault::Clean, Sample::Report);
    assert_eq!(l.net.inference.orders[0].phase(), Phase::Accepted);
    pay(&mut l);
    let o = &l.net.inference.orders[0];
    assert_eq!(
        o.totals(),
        Totals {
            funded: 10 * UNIT,
            held: 0,
            returned: 900_000,
            work: 8 * UNIT,
            checks: 900_000,
            disputes: 0,
            fees: 200_000
        }
    );
    for unit in 1..=10 {
        let u = o.unit(unit).unwrap();
        assert!(!u.received);
        let a = u.attempt(1).unwrap();
        assert_eq!(a.comparison.unwrap().matched, 512);
        assert_ne!(a.executor, VERIFIER);
        assert!(a.paid.unwrap() > a.verified.unwrap() + OBJECTION);
    }
    let one = l.net.inference.detail(1, 1, 1).unwrap();
    assert_ne!(
        one["reference"],
        l.net.inference.detail(1, 2, 1).unwrap()["reference"]
    );
    assert!(l.net.inference.result(1, 1).is_err());
    let collect = Terms::Collect {
        order: 1,
        unit: 1,
        attempt: 1,
    };
    authorize(&mut l, collect, Sample::Brief).unwrap();
    assert_eq!(
        l.net.inference.result(1, 1).unwrap()["tokens"],
        one["reference"]
    );
    assert!(authorize(&mut l, collect, Sample::Brief).is_err());
}

#[test]
fn disputed_retry_preserves_fees_and_pays_only_the_new_executor() {
    let mut l = setup(Fault::Last, Sample::Brief);
    assert!(step(&mut l, Event::Pay {}).is_err());
    assert!(step(&mut l, Event::Retry {}).is_err());
    step(&mut l, Event::Resolve {}).unwrap();
    let o = &l.net.inference.orders[0];
    assert_eq!(o.totals().held - o.allocated(), 630_000);
    assert_eq!(o.last().unwrap().decision, Some(Decision::Wrong));
    for e in [
        Event::Retry {},
        Event::Submit {},
        Event::Publish {},
        Event::Verify {},
    ] {
        step(&mut l, e).unwrap()
    }
    pay(&mut l);
    let o = &l.net.inference.orders[0];
    let a = &o.units[9].attempts;
    assert_eq!(a.len(), 2);
    assert_eq!((a[0].id, a[1].id), (1, 2));
    assert_ne!(a[0].executor, a[1].executor);
    assert_eq!(
        (a[0].costs.work, a[0].costs.checks, a[0].costs.disputes),
        (0, 90_000, 90_000)
    );
    assert_eq!(a[1].costs.work, 800_000);
    assert_eq!(
        o.totals(),
        Totals {
            funded: 10 * UNIT,
            work: 8 * UNIT,
            checks: 990_000,
            fees: 200_000,
            disputes: 90_000,
            returned: 720_000,
            held: 0
        }
    );
    assert!(
        l.net
            .inference
            .quote(Terms::Collect {
                order: 1,
                unit: 10,
                attempt: 1
            })
            .is_err()
    );
    assert_eq!(
        l.net.inference.detail(1, 10, 1).unwrap()["comparison"]["first"],
        512
    );
    assert_eq!(
        l.record(1)
            .unwrap()
            .restore()
            .unwrap()
            .inference
            .view(false),
        l.net.inference.view(false)
    );
}

#[test]
fn a_rejected_profile_has_no_fee_or_verdict_and_invalid_input_has_no_useful_output() {
    let mut l = setup(Fault::Foreign, Sample::Brief);
    let o = &l.net.inference.orders[0];
    assert_eq!(o.phase(), Phase::Incompatible);
    let a = o.last().unwrap();
    assert_eq!(a.costs, Totals::default());
    assert!(a.verified.is_none() && a.comparison.is_none() && a.decision.is_none());
    assert!(l.net.inference.detail(1, 10, 1).is_err());
    step(&mut l, Event::Verify {}).unwrap();
    pay(&mut l);
    let mut other = setup(Fault::Clean, Sample::Broken);
    pay(&mut other);
    assert_eq!(other.net.inference.totals(), l.net.inference.totals());
    assert_eq!(other.net.inference.public()["orders"][0]["useful"], 0);
    assert!(
        other
            .net
            .inference
            .quote(Terms::Collect {
                order: 1,
                unit: 10,
                attempt: 1
            })
            .is_err()
    );
    assert_eq!(
        other.net.inference.detail(1, 10, 1).unwrap()["reference"],
        serde_json::Value::Null
    );
}

#[test]
fn closure_honors_expired_or_decided_disputes_before_one_refund() {
    for (end, returned) in [
        (Event::Expire {}, 1_720_000),
        (Event::Resolve {}, 1_630_000),
    ] {
        let mut l = setup(Fault::Smaller, Sample::Brief);
        let close = Terms::Close { order: 1 };
        authorize(&mut l, close, Sample::Brief).unwrap();
        assert_eq!(l.net.inference.totals().returned, 0);
        step(&mut l, end).unwrap();
        assert_eq!(l.net.inference.totals().returned, returned);
        assert_eq!(l.net.inference.totals().work, 7_200_000);
        assert_eq!(l.net.inference.orders[0].phase(), Phase::Refunded);
        assert!(authorize(&mut l, close, Sample::Brief).is_err());
        assert!(step(&mut l, Event::Retry {}).is_err());
        assert!(step(&mut l, end).is_err());
    }
}

#[test]
fn t15_series_rejects_a_single_drift_and_never_reopens_this_profile_by_rerunning() {
    let mut l = Lab::open(None).unwrap();
    for (epoch, drift) in [(0, false), (1, true)] {
        apply(
            &mut l,
            Role::Simulator,
            Edit::InferenceSeries { epoch, drift },
        )
        .unwrap();
        let s = l.net.inference.series.unwrap();
        assert_eq!(
            (s.requests, s.differences, s.first, s.closed),
            (1000, u32::from(drift), drift.then_some(1000), drift)
        );
    }
    assert!(l.net.inference.quote(terms()).is_err());
    assert!(
        apply(
            &mut l,
            Role::Simulator,
            Edit::InferenceSeries {
                epoch: 2,
                drift: false
            }
        )
        .is_err()
    );
    let replay = l.record(1).unwrap().restore().unwrap();
    assert_eq!(replay.inference.series, l.net.inference.series);
}

#[test]
fn one_thousand_edits_with_duplicates_replay_the_same_receipts_and_balances() {
    use Event::*;
    let mut l = Lab::open(None).unwrap();
    let started = std::time::Instant::now();
    for _ in 0..100 {
        authorize(&mut l, terms(), Sample::Brief).unwrap();
        for e in [
            Batch {},
            Submit {},
            Publish {},
            Verify {},
            Resolve {},
            Retry {},
            Submit {},
            Publish {},
            Verify {},
            Wait {},
            Pay {},
        ] {
            step(&mut l, e).unwrap();
        }
    }
    let live = started.elapsed();
    assert!(l.net.inference.quote(terms()).is_err());
    let record = l.record(1).unwrap();
    assert_eq!(record.edits.len(), 1200);
    let start = std::time::Instant::now();
    let again = record.restore().unwrap();
    println!(
        "1200 edits + 1200 duplicate deliveries {:?}, replay {:?}",
        live,
        start.elapsed()
    );
    assert_eq!(again.customers[0].available, l.net.customers[0].available);
    assert_eq!(again.inference.totals().work, 800 * UNIT);
    assert_eq!(again.inference.view(true), l.net.inference.view(true));
}

#[test]
#[ignore = "explicit release test at the journal limit"]
fn inference_at_the_journal_limit_rejects_a_new_reserve_and_keeps_the_last_receipt() {
    let mut lab = Lab::open(None).unwrap();
    authorize(&mut lab, terms(), Sample::Brief).unwrap();
    for i in 1..4095 {
        step(
            &mut lab,
            Event::Configure {
                fault: if i % 2 == 0 {
                    Fault::Last
                } else {
                    Fault::Clean
                },
            },
        )
        .unwrap();
    }
    authorize(&mut lab, Terms::Close { order: 1 }, Sample::Brief).unwrap();
    let balance = lab.net.customers[0].available;
    let view = lab.net.inference.view(true);
    assert_eq!(lab.net.inference.totals().held, 0);
    assert_eq!(lab.net.inference.totals().returned, 10 * UNIT);
    assert_eq!(lab.record(1).unwrap().edits.len(), 4096);
    assert!(
        authorize(&mut lab, terms(), Sample::Brief)
            .unwrap_err()
            .contains("предел команд")
    );
    assert_eq!(view, lab.net.inference.view(true));
    assert_eq!(balance, lab.net.customers[0].available);
    let replay = lab.record(1).unwrap().restore().unwrap();
    assert_eq!(view, replay.inference.view(true));
    assert_eq!(balance, replay.customers[0].available);
}
