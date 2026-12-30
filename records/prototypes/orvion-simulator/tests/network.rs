//! ORV-09/12. Public mock experiments, never a claim of T08 acceptance.
use orvion_simulator::network::*;

#[test]
fn a_complete_order_pays_only_accepted_frames_and_returns_the_remainder() {
    let plan = Plan {
        nodes: 2,
        support: 0,
        orders: 1,
        customers: 1,
        frames: 100,
        min_rate: 150_000,
        max_rate: 150_000,
        ..Plan::preset(Scenario::Normal)
    };
    let mut net = Experiment::new(plan).unwrap();
    assert_eq!(net.balance().reserved, 20_000_000);
    net.advance(2000).unwrap();
    let b = net.balance();
    assert!(net.complete());
    assert_eq!(b.paid, 15_000_000);
    assert_eq!(b.returned, 5_000_000);
    assert_eq!(b.reserved, 0);
    assert_eq!(b.available + b.paid, b.initial);
    assert_eq!(net.orders[0].paid, 100);
    assert_eq!(net.nodes.iter().map(|n| n.earned).sum::<u64>(), b.paid);
}

#[test]
fn control_run_replays_outage_and_exactly_five_percent_duplicate_deliveries() {
    let mut net = Experiment::new(Plan::preset(Scenario::Control)).unwrap();
    assert_eq!(
        (net.nodes.len(), net.customers.len(), net.orders.len()),
        (100, 10, 20)
    );
    net.advance(8).unwrap();
    assert_eq!(net.nodes.iter().filter(|n| !n.online).count(), 30);
    net.advance(3592).unwrap();
    assert!(net.complete());
    assert!(net.orders.iter().all(|o| o.paid == 500));
    let total = |kind| net.events.iter().filter(|e| e.kind == kind).count();
    assert_eq!(total(Change::Duplicate), 500);
    assert!(total(Change::Expired) >= 30);
    assert_eq!(total(Change::Late), total(Change::Expired));
    let keys = net
        .events
        .iter()
        .filter(|e| e.kind == Change::Payment)
        .map(|e| (e.job, e.frame))
        .collect::<std::collections::BTreeSet<_>>();
    assert_eq!(keys.len(), 10_000);
    assert_eq!(total(Change::Payment), 10_000);
    assert_eq!(net.balance().reserved, 0);
    let mut again = Experiment::new(net.plan.clone()).unwrap();
    while !again.complete() && again.time < 3600 {
        again.advance(1).unwrap();
    }
    assert_eq!(net.events, again.events);
    assert_eq!(net.balance(), again.balance());
}

#[test]
fn catalog_scenarios_reach_their_own_expected_outcome() {
    assert_eq!(catalog().len(), 13);
    for plan in catalog() {
        let kind = plan.scenario;
        let mut run = Experiment::new(plan).unwrap();
        run.advance(86400).unwrap();
        assert!(run.complete(), "{kind:?}");
        assert_eq!(run.balance().reserved, 0, "{kind:?}");
        assert_eq!(
            run.balance().initial,
            run.balance().paid + run.balance().available
        );
        if kind == Scenario::Budget {
            assert_eq!(run.stats.paid, 0);
            assert!(run.balance().returned > 0);
        } else {
            assert!(
                run.orders.iter().all(|o| o.paid == o.draft.count),
                "{kind:?}"
            );
        }
        match kind {
            Scenario::Outage | Scenario::Late | Scenario::Partition | Scenario::Failure => {
                assert!(run.stats.late > 0)
            }
            Scenario::Invalid => {
                assert_eq!(run.stats.invalid, 1);
                assert!(run.orders[0].frames[36].attempt > 1);
            }
            Scenario::Dispute => assert_eq!(run.stats.disputes, 1),
            Scenario::Duplicate => assert!(run.stats.duplicates > 0),
            Scenario::Newcomer => assert_eq!(run.stats.checked, run.stats.paid),
            _ => {}
        }
    }
}

fn request() -> Draft {
    Draft {
        title: "Свет".into(),
        customer: 1,
        count: 3,
        resolution: 1080,
        vram: 12,
        limit: 200_000,
        budget: 700_000,
        lease: 10,
        deadline: 50,
        review_pct: 100,
    }
}

#[test]
fn operator_and_wallet_use_the_same_lease_and_approval() {
    let mut net = Experiment::new(Plan {
        orders: 0,
        nodes: 1,
        support: 0,
        min_rate: 150_000,
        max_rate: 150_000,
        ..Plan::preset(Scenario::Normal)
    })
    .unwrap();
    let initial = net.balance();
    net.edit(Edit::Create { draft: request() }).unwrap();
    assert_eq!(net.balance(), initial);
    net.edit(Edit::Approve { job: 1 }).unwrap();
    assert!(net.edit(Edit::Approve { job: 1 }).is_err());
    assert_eq!(net.balance().reserved, 700_000);
    net.edit(Edit::Toggle {
        node: 1,
        enabled: false,
    })
    .unwrap();
    let mut machine = net.nodes[0].machine.clone();
    machine.name = "Spare".into();
    machine.seconds = 3;
    net.edit(Edit::Add {
        machine: machine.clone(),
    })
    .unwrap();
    net.advance(11).unwrap();
    assert!(net.stats.expired >= 1);
    machine.rate = 170_000;
    net.edit(Edit::Update { node: 2, machine }).unwrap();
    net.advance(30).unwrap();
    assert_eq!(net.nodes[0].earned, 0);
    assert_eq!(net.nodes[1].earned, 450_000);
    assert_eq!(net.orders[0].paid, 3);
    net.audit().unwrap();
}

#[test]
fn cancel_keeps_submitted_work_and_never_funds_an_unapproved_order() {
    let mut net = Experiment::new(Plan {
        orders: 0,
        nodes: 1,
        min_rate: 150_000,
        max_rate: 150_000,
        ..Plan::preset(Scenario::Normal)
    })
    .unwrap();
    net.edit(Edit::Create { draft: request() }).unwrap();
    net.edit(Edit::Decline { job: 1 }).unwrap();
    assert_eq!(net.balance().reserved, 0);
    net.edit(Edit::Create { draft: request() }).unwrap();
    net.edit(Edit::Approve { job: 2 }).unwrap();
    net.advance(net.nodes[0].machine.seconds).unwrap();
    net.edit(Edit::Cancel { job: 2 }).unwrap();
    assert_eq!(net.balance().reserved, 150_000);
    net.advance(100).unwrap();
    assert_eq!((net.orders[1].paid, net.orders[1].refunded), (1, 2));
    assert_eq!(net.orders[1].state, Stage::Cancelled);
    assert_eq!(net.balance().paid, 150_000);
    assert_eq!(net.balance().returned, 550_000);
    net.audit().unwrap();
}

#[test]
fn replay_across_process_state_restores_original_approvals_and_branch_prefix() {
    let file = std::env::temp_dir().join(format!("orvion-net-{}-input.json", std::process::id()));
    let mut lab = Lab::open(Some(file.clone())).unwrap();
    let job = lab.net.orders.len() as u32 + 1;
    let create = lab.command(
        Role::Web,
        Action::Edit {
            edit: Edit::Create { draft: request() },
        },
        "create-1",
    );
    lab.submit(create).unwrap();
    let approve = lab.command(
        Role::Desktop,
        Action::Edit {
            edit: Edit::Approve { job },
        },
        "approve-1",
    );
    lab.submit(approve.clone()).unwrap();
    let run = lab.run();
    let play = lab.command(Role::Simulator, Action::Play, "play");
    lab.submit(play).unwrap();
    lab.tick(5).unwrap();
    let prior = lab.net.events.clone();
    let balance = lab.net.balance();
    let t = lab.net.time;
    drop(lab);
    let mut lab = Lab::open(Some(file.clone())).unwrap();
    assert_eq!(lab.net.events, prior);
    assert!(!lab.playing());
    lab.submit(approve).unwrap();
    assert_eq!(lab.net.balance(), balance);
    let branch = lab.command(
        Role::Simulator,
        Action::Branch {
            source: run,
            time: t - 2,
        },
        "branch",
    );
    lab.submit(branch).unwrap();
    assert_ne!(lab.run(), run);
    assert_eq!(lab.net.time, t - 2);
    assert_eq!(
        lab.net.events,
        prior
            .iter()
            .filter(|e| e.time <= t - 2)
            .cloned()
            .collect::<Vec<_>>()
    );
    let change = lab.command(
        Role::Operator,
        Action::Edit {
            edit: Edit::Toggle {
                node: 1,
                enabled: false,
            },
        },
        "change",
    );
    lab.submit(change).unwrap();
    assert_eq!(lab.record(run).unwrap().restore().unwrap().events, prior);
    drop(lab);
    std::fs::remove_file(&file).unwrap();
    std::fs::remove_file(file.with_extension("json.lock")).unwrap();
}

#[test]
fn pending_dispute_only_retains_the_one_frozen_lease_rate() {
    let mut net = Experiment::new(Plan {
        frames: 1,
        min_rate: 150_000,
        max_rate: 150_000,
        ..Plan::preset(Scenario::Dispute)
    })
    .unwrap();
    net.advance(8).unwrap();
    assert_eq!(net.stats.disputes, 1);
    assert_eq!(net.balance().reserved, 150_000);
    assert_eq!(net.balance().returned, 50_000);
    assert_eq!(net.balance().paid, 0);
    net.advance(15).unwrap();
    assert_eq!(net.balance().reserved, 0);
    assert_eq!(net.balance().paid, 150_000);
}

#[test]
fn recovery_preset_has_an_observable_rebuild_and_preserves_payments() {
    let mut lab = Lab::open(None).unwrap();
    let plan = Plan::preset(Scenario::Recovery);
    let run = lab.command(
        Role::Simulator,
        Action::Run {
            plan: plan.clone(),
            play: true,
        },
        "recover",
    );
    lab.submit(run).unwrap();
    lab.tick(25).unwrap();
    let events = &lab.net.events;
    let rebuilds = events
        .iter()
        .filter(|e| e.kind == Change::Recovery)
        .map(|e| e.time)
        .collect::<Vec<_>>();
    assert_eq!(rebuilds, vec![plan.fail_at]);
    let mut baseline = Experiment::new(Plan {
        scenario: Scenario::Normal,
        ..plan
    })
    .unwrap();
    baseline.advance(25).unwrap();
    assert_eq!(lab.net.balance(), baseline.balance());
    assert_eq!(lab.net.stats.paid, baseline.stats.paid);
}

#[test]
fn a_corrupt_state_file_is_preserved_and_two_writers_cannot_share_a_journal() {
    let base = std::env::temp_dir().join(format!("orvion-02-lock-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    let path = base.join("run.json");
    let first = Lab::open(Some(path.clone())).unwrap();
    assert!(Lab::open(Some(path.clone())).is_err());
    drop(first);
    std::fs::write(&path, "incomplete").unwrap();
    assert!(Lab::open(Some(path.clone())).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "incomplete");
    std::fs::remove_dir_all(base).unwrap();
}

#[test]
fn editing_a_profile_does_not_change_work_already_under_lease() {
    let mut net = Experiment::new(Plan {
        orders: 1,
        customers: 1,
        frames: 2,
        nodes: 1,
        support: 0,
        min_rate: 150_000,
        max_rate: 150_000,
        review_pct: 0,
        ..Plan::preset(Scenario::Normal)
    })
    .unwrap();
    let mut machine = net.nodes[0].machine.clone();
    machine.profile = Profile::Invalid;
    machine.rate = 160_000;
    net.edit(Edit::Update { node: 1, machine }).unwrap();
    net.advance(50).unwrap();
    assert_eq!(net.orders[0].frames[0].state, Status::Paid);
    assert_eq!(net.nodes[0].earned, 150_000);
    assert_eq!(net.stats.invalid, 1);
    assert_eq!(net.orders[0].frames[1].state, Status::Waiting);
    net.audit().unwrap();
}

#[test]
fn the_last_frame_arriving_at_deadline_only_holds_its_frozen_rate() {
    for scenario in [Scenario::Dispute, Scenario::Invalid, Scenario::Normal] {
        let mut net = Experiment::new(Plan {
            orders: 1,
            customers: 1,
            frames: 1,
            nodes: 1,
            support: 0,
            min_rate: 150_000,
            max_rate: 150_000,
            deadline: 6,
            review_pct: 100,
            ..Plan::preset(scenario)
        })
        .unwrap();
        let due = net.nodes[0].active.unwrap().due;
        assert_eq!(due, net.orders[0].expires);
        net.advance(due).unwrap();
        assert_eq!(net.orders[0].checking, 1);
        assert_eq!(net.balance().reserved, 150_000, "{scenario:?}");
        assert_eq!(net.balance().returned, 50_000);
        net.advance(1).unwrap();
        assert_eq!(net.balance().returned, 50_000);
        net.advance(12).unwrap();
        assert_eq!(net.balance().reserved, 0);
        assert_eq!(
            net.balance().paid,
            if scenario == Scenario::Invalid {
                0
            } else {
                150_000
            }
        );
        assert_eq!(net.balance().returned + net.balance().paid, 200_000);
        net.audit().unwrap();
    }
}

#[test]
fn a_full_archive_preserves_the_source_of_repeat_and_branch() {
    for action in [
        Action::Branch { source: 1, time: 3 },
        Action::Repeat { source: 1 },
    ] {
        let mut lab = Lab::open(None).unwrap();
        let before = lab.net.events.clone();
        let mut plan = Plan::preset(Scenario::Normal);
        plan.orders = 0;
        for id in 1..=15 {
            let req = lab.command(
                Role::Simulator,
                Action::Run {
                    plan: plan.clone(),
                    play: false,
                },
                &format!("new-{id}"),
            );
            lab.submit(req).unwrap();
        }
        let copy = lab.command(Role::Simulator, action, "copy");
        lab.submit(copy).unwrap();
        assert_eq!(lab.record(lab.run()).unwrap().parent, Some(1));
        assert_eq!(lab.record(1).unwrap().restore().unwrap().events, before);
        assert!(lab.record(2).is_err());
        assert_eq!(lab.snapshot()["history"].as_array().unwrap().len(), 15);
    }
}

#[test]
fn control_after_restart_has_the_same_live_events_as_an_uninterrupted_experiment() {
    let path = std::env::temp_dir().join(format!("orvion-control-{}.json", std::process::id()));
    let plan = Plan::preset(Scenario::Control);
    let mut reference = Experiment::new(plan.clone()).unwrap();
    reference.advance(plan.deadline).unwrap();
    {
        let mut lab = Lab::open(Some(path.clone())).unwrap();
        let req = lab.command(Role::Simulator, Action::Run { plan, play: true }, "start");
        lab.submit(req).unwrap();
        lab.tick(10).unwrap();
        assert!(lab.net.nodes.iter().any(|n| n.active.is_some()));
        assert!(lab.net.balance().reserved > 0);
    }
    {
        let mut lab = Lab::open(Some(path.clone())).unwrap();
        assert_eq!(lab.net.time, 10);
        let resume = lab.command(Role::Simulator, Action::Play, "resume");
        lab.submit(resume).unwrap();
        for _ in 0..200 {
            if !lab.playing() {
                break;
            }
            lab.tick(20).unwrap();
        }
        assert!(lab.net.complete());
        assert_eq!(lab.net.events, reference.events);
        assert_eq!(lab.net.balance(), reference.balance());
        lab.net.audit().unwrap();
    }
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_file(path.with_extension("json.lock")).unwrap();
}

#[test]
fn an_invalid_verdict_after_the_deadline_releases_only_its_own_rate() {
    let mut net = Experiment::new(Plan {
        orders: 1,
        customers: 1,
        frames: 3,
        nodes: 1,
        support: 0,
        min_rate: 150_000,
        max_rate: 150_000,
        deadline: 18,
        review_pct: 0,
        ..Plan::preset(Scenario::Normal)
    })
    .unwrap();
    // The first lease is already fixed. The next two will fail at t=24 and t=30.
    let mut machine = net.nodes[0].machine.clone();
    machine.profile = Profile::Invalid;
    net.edit(Edit::Update { node: 1, machine }).unwrap();
    net.advance(18).unwrap();
    assert_eq!(net.orders[0].checking, 2);
    assert_eq!(net.balance().reserved, 300_000);
    net.advance(6).unwrap();
    assert_eq!(net.orders[0].checking, 1);
    assert_eq!(net.balance().reserved, 150_000);
    assert_eq!(net.balance().returned, 300_000);
    net.audit().unwrap();
    net.advance(6).unwrap();
    assert_eq!(net.balance().returned, 450_000);
    assert_eq!(net.balance().paid, 150_000);
    assert_eq!(net.balance().reserved, 0);
    net.audit().unwrap();
}
