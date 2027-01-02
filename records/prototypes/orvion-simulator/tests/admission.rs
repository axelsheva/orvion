use orvion_simulator::network::admission::*;
use orvion_simulator::network::*;

#[test]
fn baseline_keeps_the_saved_hundred_orders_and_offers() {
    let reference = ProbePlan::presets()[1].clone();
    let spec = Spec::default();
    let ctl = reference.run().unwrap();
    let summary = spec.evaluate().unwrap();
    assert_eq!(summary.reached, 15);
    assert_eq!(summary.wins, ctl.wins.iter().sum::<u32>());
    assert_eq!(summary.missed, ctl.missed);
    assert_eq!(summary.registered, ctl.registered);
    assert_eq!(summary.worst, ctl.worst_leases);
    assert_eq!(summary.paid, 10000);
    for order in [1, 2, 17, 63, 100] {
        let trial = spec.trace(order).unwrap();
        let row = &ctl.rounds[(order - 1) as usize];
        assert_eq!(trial.rounds.len() as u32, row.leases);
        assert_eq!(trial.stats.registered, row.admitted);
        assert_eq!(trial.stats.missed, row.missed);
        assert_eq!(trial.offers.len(), 1020);
    }
}
#[test]
fn safe_bounds_and_no_external_identification() {
    for rule in Rule::ALL {
        let spec = Spec {
            rule,
            orders: 3,
            ..Spec::default()
        };
        let first = spec.evaluate().unwrap();
        assert_eq!(first.paid, 300);
        assert_eq!(first, spec.evaluate().unwrap());
        assert_eq!(
            first,
            Spec {
                topology: Topology::Independent,
                ..spec
            }
            .evaluate()
            .unwrap()
        );
        assert_eq!(
            first,
            Spec {
                topology: Topology::Ten,
                ..spec
            }
            .evaluate()
            .unwrap()
        );
        assert!(first.missed <= spec.slots * 3);
        assert_eq!(
            first.reserved,
            first.returned + first.payments + first.charges
        );
        let detail = spec.trace(1).unwrap();
        assert_eq!(detail.rounds.last().unwrap().settled, 100);
        assert_eq!(
            detail
                .rounds
                .iter()
                .map(|r| r.picks.iter().filter(|p| p.success).count())
                .sum::<usize>(),
            100
        );
        assert!(detail.offers.iter().all(|o| o.round <= spec.ttl));
    }
    for s in [
        Spec {
            slots: 0,
            ..Spec::default()
        },
        Spec {
            batch: 0,
            ..Spec::default()
        },
        Spec {
            honest: 0,
            ..Spec::default()
        },
        Spec {
            orders: 101,
            ..Spec::default()
        },
        Spec {
            risk: u64::MAX,
            ..Spec::default()
        },
    ] {
        assert!(s.evaluate().is_err());
    }
}
#[test]
fn risk_cap_before_spend_and_gpu_test_is_observable() {
    for rule in [Rule::Risk, Rule::Hybrid] {
        for risk in [0, 1, 2000, 7999, 8000, 500_000] {
            let s = Spec {
                risk,
                rule,
                ..Spec::default()
            };
            let r = s.trace(1).unwrap();
            assert!(r.stats.risk_used <= risk);
            assert_eq!(r.stats.paid, 100);
            if risk < 8000 {
                assert!(r.stats.denied > 0);
            }
        }
    }
    let s = Spec {
        rule: Rule::Ready,
        ..Spec::default()
    };
    assert!(s.test_gpu().unwrap().passed);
    let slow = Spec {
        device: Device::Slow,
        ..s
    };
    assert!(!slow.test_gpu().unwrap().passed);
    assert!(
        Spec {
            timeout: 100,
            ..slow
        }
        .test_gpu()
        .unwrap()
        .passed
    );
    assert!(
        !Spec {
            device: Device::Offline,
            ..s
        }
        .test_gpu()
        .unwrap()
        .passed
    );
    let bad = Spec {
        device: Device::Late,
        empty: 0,
        ..s
    };
    assert!(bad.test_gpu().unwrap().passed);
    assert!(bad.evaluate().unwrap().missed > 0);
}

fn command(lab: &mut Lab, role: Role, action: Action, key: &str) -> Checked<()> {
    let request = lab.command(role, action, key);
    lab.submit(request.clone())?;
    let snapshot = lab.snapshot();
    lab.submit(request)?;
    assert_eq!(snapshot, lab.snapshot());
    Ok(())
}
fn edit(lab: &mut Lab, role: Role, edit: Edit, key: &str) -> Checked<()> {
    command(lab, role, Action::Edit { edit }, key)
}
#[test]
fn shared_order_branch_settlement_and_consent() {
    let mut lab = Lab::open(None).unwrap();
    let spec = Spec::default();
    command(
        &mut lab,
        Role::Simulator,
        Action::Admission {
            spec,
            example: false,
        },
        "open",
    )
    .unwrap();
    let start = lab.net.balance();
    assert!(edit(&mut lab, Role::Web, Edit::LabConnect, "connect").is_err());
    assert!(
        edit(
            &mut lab,
            Role::Desktop,
            Edit::PrepareAdmission { spec },
            "prepare"
        )
        .is_err()
    );
    edit(&mut lab, Role::Desktop, Edit::LabConnect, "connect").unwrap();
    assert!(
        edit(
            &mut lab,
            Role::Operator,
            Edit::LabBid { rate: 100_000 },
            "bid"
        )
        .is_err()
    );
    edit(&mut lab, Role::Desktop, Edit::LabTest, "test").unwrap();
    edit(
        &mut lab,
        Role::Operator,
        Edit::LabBid { rate: 103_000 },
        "bid",
    )
    .unwrap();
    edit(
        &mut lab,
        Role::Web,
        Edit::LabOrder {
            rule: Rule::J1,
            risk: 500_000,
        },
        "create",
    )
    .unwrap();
    assert_eq!(lab.net.balance(), start);
    assert!(edit(&mut lab, Role::Web, Edit::Approve { job: 1 }, "approve").is_err());
    edit(&mut lab, Role::Desktop, Edit::Approve { job: 1 }, "approve").unwrap();
    assert!(
        edit(
            &mut lab,
            Role::Operator,
            Edit::LabBid { rate: 99_000 },
            "late"
        )
        .is_err()
    );
    assert_eq!(lab.net.balance().reserved, spec.budget());
    command(&mut lab, Role::Simulator, Action::NextLease, "next").unwrap();
    assert!(lab.net.stats.expired > 0);
    lab.net.audit().unwrap();
    let source = lab.run();
    let original = lab.net.events.clone();
    command(
        &mut lab,
        Role::Simulator,
        Action::ForkAdmission {
            rule: Rule::Hybrid,
            risk: 10_000,
        },
        "fork",
    )
    .unwrap();
    assert_eq!(lab.net.orders[0].state, Stage::Approval);
    assert_eq!(lab.net.balance(), start);
    assert_eq!(
        lab.record(source).unwrap().restore().unwrap().events,
        original
    );
    edit(
        &mut lab,
        Role::Desktop,
        Edit::Approve { job: 1 },
        "approve2",
    )
    .unwrap();
    command(&mut lab, Role::Simulator, Action::Play, "play").unwrap();
    lab.tick(500).unwrap();
    lab.net.audit().unwrap();
    let live = lab.net.admission.as_ref().unwrap();
    assert_eq!(live.spec.bid, 103_000);
    assert!(live.risk_used <= 10_000);
    assert!(live.denied > 0);
    let trace = live.spec.trace(1).unwrap();
    let b = lab.net.balance();
    assert_eq!(lab.net.stats.paid, 100);
    assert_eq!(b.reserved, 0);
    assert_eq!(b.paid, trace.stats.payments);
    assert_eq!(b.charges, trace.stats.charges);
    assert_eq!(b.returned, trace.stats.returned);
    assert_eq!(
        lab.record(lab.run()).unwrap().restore().unwrap().events,
        lab.net.events
    );
    assert!(edit(&mut lab, Role::Desktop, Edit::Approve { job: 1 }, "again").is_err());
    command(
        &mut lab,
        Role::Simulator,
        Action::ForkAdmission {
            rule: Rule::Risk,
            risk: 0,
        },
        "refuse",
    )
    .unwrap();
    edit(&mut lab, Role::Desktop, Edit::Decline { job: 1 }, "decline").unwrap();
    assert_eq!(lab.net.balance(), start);
}
#[test]
fn all_rules_pay_each_frame_once_or_release_the_unused_balance() {
    for rule in Rule::ALL {
        for topology in [Topology::Single, Topology::Shared] {
            for cancel in [None, Some(0), Some(7)] {
                let mut lab = Lab::open(None).unwrap();
                let spec = Spec {
                    rule,
                    topology,
                    ..Spec::default()
                };
                command(
                    &mut lab,
                    Role::Simulator,
                    Action::Admission {
                        spec,
                        example: true,
                    },
                    "demo",
                )
                .unwrap();
                command(&mut lab, Role::Simulator, Action::Play, "play").unwrap();
                lab.tick(cancel.unwrap_or(1000)).unwrap();
                if cancel.is_some() {
                    edit(&mut lab, Role::Web, Edit::Cancel { job: 1 }, "cancel").unwrap();
                    assert_eq!(lab.net.orders[0].state, Stage::Cancelled);
                } else {
                    let stats = spec.trace(1).unwrap().stats;
                    let b = lab.net.balance();
                    assert_eq!(
                        (b.paid, b.charges, b.returned),
                        (stats.payments, stats.charges, stats.returned)
                    );
                    assert_eq!(lab.net.stats.paid, 100);
                    assert_eq!(lab.net.stats.expired, stats.missed);
                }
                let mut frames = std::collections::BTreeSet::new();
                for e in &lab.net.events {
                    if e.kind == Change::Payment {
                        assert!(frames.insert(e.frame));
                    }
                }
                assert_eq!(frames.len() as u32, lab.net.stats.paid);
                assert_eq!(lab.net.balance().reserved, 0);
                lab.net.audit().unwrap();
            }
        }
    }
}

#[test]
fn labels_expiry_and_failed_tests_are_not_synthetic_nodes() {
    let base = Spec {
        orders: 2,
        ..Spec::default()
    };
    let trial = base.trace(1).unwrap();
    let rekey = Spec {
        topology: Topology::Rotating,
        ..base
    }
    .trace(2)
    .unwrap();
    assert!(
        rekey
            .offers
            .iter()
            .filter(|o| o.id > 20)
            .all(|o| o.key > 1020 && o.prior == 0)
    );
    let household = Spec {
        topology: Topology::Household,
        ..base
    };
    let home = household.trace(1).unwrap();
    assert_eq!(household.evaluate().unwrap(), base.evaluate().unwrap());
    for id in 1..=4 {
        let offer = home.offers.iter().find(|o| o.id == id).unwrap();
        assert_eq!((offer.address, offer.owner, offer.gpu), (1, id, id));
    }
    for (topology, count) in [
        (Topology::Independent, 1020),
        (Topology::Ten, 30),
        (Topology::Household, 21),
        (Topology::Single, 21),
        (Topology::Rotating, 21),
        (Topology::Shared, 21),
    ] {
        let trial = Spec { topology, ..base }.trace(1).unwrap();
        let owners = trial
            .offers
            .iter()
            .map(|o| o.owner)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(owners.len(), count);
        for w in &trial.rounds {
            let physical = w
                .picks
                .iter()
                .filter(|p| !p.veteran && p.id > 20 && p.success)
                .count();
            assert!(physical <= usize::from(topology == Topology::Shared));
        }
    }
    assert!(trial.stats.no_slots > 0);
    let small = Spec { records: 1, ..base }.trace(1).unwrap();
    assert_eq!(small.stats.no_records, 1019);
    let expired = Spec {
        ttl: 1,
        slots: 80,
        ..base
    }
    .trace(1)
    .unwrap();
    assert_eq!(expired.stats.expired, 1012);
    assert_eq!(expired.rounds[1].places, 0);
    let slow = Spec {
        rule: Rule::Ready,
        timeout: 1,
        ..base
    };
    let denial = slow.evaluate().unwrap();
    assert!(denial.false_reject > 0);
    assert_eq!(denial.accepted, 0);
    let exposed = Spec {
        rule: Rule::Ready,
        impostors: 100,
        ..base
    }
    .evaluate()
    .unwrap();
    assert!(exposed.false_accept > 0 && exposed.missed > 0);
    let retest = Spec {
        empty: 0,
        frequency: 1,
        rule: Rule::Ready,
        ..base
    };
    assert!(
        retest.evaluate().unwrap().tests
            > Spec {
                frequency: 10,
                validity: 10,
                ..retest
            }
            .evaluate()
            .unwrap()
            .tests
    );
}

#[test]
fn frame_numbers_retries_and_public_outcomes_match_in_detail_and_in_bulk() {
    for seed in [0, 1, 48291, u32::MAX] {
        for rule in Rule::ALL {
            for device in [
                Device::Normal,
                Device::Unstable,
                Device::Late,
                Device::Slow,
                Device::Offline,
            ] {
                let spec = Spec {
                    seed,
                    orders: 2,
                    rule,
                    device,
                    empty: 2000,
                    records: 128,
                    slots: 80,
                    batch: 64,
                    ttl: 24,
                    difficulty: 10,
                    timeout: 300,
                    tolerance: 100,
                    validity: 1,
                    frequency: 1,
                    impostors: 90,
                    check_cost: 100000,
                    lost_cost: UNIT,
                    risk: 2 * UNIT,
                    ..Spec::default()
                };
                let summary = spec.evaluate().unwrap();
                let mut missed = 0;
                for order in 1..=2 {
                    let trial = spec.trace(order).unwrap();
                    let mut failed = std::collections::BTreeSet::new();
                    let mut paid = std::collections::BTreeSet::new();
                    for w in trial.rounds {
                        for p in w.picks {
                            assert!((1..=100).contains(&p.frame));
                            assert_eq!(p.retry, failed.contains(&p.frame));
                            if p.retry {
                                assert!(p.veteran && p.success);
                                failed.remove(&p.frame);
                            }
                            if p.success {
                                assert!(paid.insert(p.frame));
                            } else {
                                assert!(failed.insert(p.frame));
                                missed += 1;
                            }
                        }
                    }
                    assert!(failed.is_empty());
                    assert_eq!(paid.len(), 100);
                }
                assert_eq!(summary.missed, missed);
                assert_eq!(
                    summary.payments + summary.charges + summary.returned,
                    summary.reserved
                );
                if matches!(rule, Rule::Hybrid | Rule::Risk) {
                    assert!(summary.worst_risk <= spec.risk);
                }
            }
        }
    }
}

#[test]
fn capacity_pressure_can_fail_the_time_goal_without_breaking_the_order() {
    for workers in [0, 41] {
        assert!(
            Spec {
                workers,
                ..Spec::default()
            }
            .evaluate()
            .is_err()
        );
    }
    for workers in [1, 4, 5, 10, 40] {
        let spec = Spec {
            workers,
            rule: Rule::Risk,
            risk: 0,
            orders: 1,
            ..Spec::default()
        };
        let trial = spec.trace(1).unwrap();
        assert_eq!(trial.stats.worst, 100_u32.div_ceil(workers));
        assert_eq!(trial.stats.worst > 20, workers < 5);
        let mut lab = Lab::open(None).unwrap();
        command(
            &mut lab,
            Role::Simulator,
            Action::Admission {
                spec,
                example: true,
            },
            "demo",
        )
        .unwrap();
        command(&mut lab, Role::Simulator, Action::Play, "play").unwrap();
        lab.tick(1000).unwrap();
        assert_eq!(lab.net.time, trial.stats.worst * 5);
        assert_eq!(lab.net.stats.paid, 100);
        lab.net.audit().unwrap();
    }
}

#[test]
fn newcomer_history_explains_coverage_and_first_paid_order() {
    use orvion_simulator::network::admission::Reason;
    for rule in Rule::ALL {
        let spec = Spec {
            rule,
            orders: 9,
            workers: 4,
            honest: 7,
            empty: 24,
            ..Spec::default()
        };
        let (metrics, results) = spec.outcomes().unwrap();
        assert_eq!(metrics, spec.evaluate().unwrap());
        assert_eq!(results.len(), spec.honest as usize);
        assert_eq!(
            results
                .iter()
                .filter(|row| row.contains(&Reason::Paid))
                .count() as u32,
            metrics.reached
        );
        for order in 1..=spec.orders {
            let t = spec.trace(order).unwrap();
            for row in t.offers.iter().filter(|r| r.id <= spec.honest) {
                assert_eq!(
                    results[(row.id - 1) as usize][(order - 1) as usize],
                    if row.wins > 0 {
                        Reason::Paid
                    } else {
                        row.reason
                    }
                );
            }
        }
    }
    let spec = Spec::default();
    let (metrics, results) = spec.outcomes().unwrap();
    assert_eq!(metrics.reached, 15);
    assert_eq!(
        results
            .iter()
            .filter(|r| !r.contains(&Reason::Paid))
            .count(),
        5
    );
    assert!(results.iter().all(|r| r.len() == 100));
}

#[test]
fn admission_history_matches_checked_and_failed_frames_after_replay() {
    for device in [
        Device::Normal,
        Device::Slow,
        Device::Late,
        Device::Offline,
        Device::Unstable,
    ] {
        let spec = Spec {
            honest: 1,
            empty: 0,
            orders: 1,
            device,
            ..Spec::default()
        };
        let mut lab = Lab::open(None).unwrap();
        command(
            &mut lab,
            Role::Simulator,
            Action::Admission {
                spec,
                example: true,
            },
            "demo",
        )
        .unwrap();
        command(&mut lab, Role::Simulator, Action::Play, "play").unwrap();
        lab.tick(1000).unwrap();
        let a = lab.net.nodes.last().unwrap();
        if device == Device::Late || device == Device::Offline {
            assert_eq!(a.lost, 1);
        } else if device == Device::Normal {
            assert_eq!(a.paid, 8);
        }
        for n in &lab.net.nodes {
            assert_eq!(n.history.checked, n.paid);
            assert_eq!(n.history.failures, n.lost);
            assert_eq!(n.history.ok, n.access.initial_ok + n.paid);
        }
        let snapshot = lab.snapshot();
        let run = lab.run();
        command(
            &mut lab,
            Role::Simulator,
            Action::Repeat { source: run },
            "again",
        )
        .unwrap();
        assert_eq!(lab.snapshot()["net"]["nodes"], snapshot["net"]["nodes"]);
    }
}
