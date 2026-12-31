use orvion_simulator::network::*;
use std::collections::HashSet;

fn send(lab: &mut Lab, role: Role, action: Action) {
    let req = lab.command(role, action, &format!("id-{}", lab.revision()));
    lab.submit(req.clone()).unwrap();
    lab.submit(req).unwrap();
}
fn edit(lab: &mut Lab, role: Role, edit: Edit) {
    send(lab, role, Action::Edit { edit });
}

#[test]
fn zero_balance_first_frame_and_independent_consent() {
    let mut lab = Lab::open(None).unwrap();
    send(
        &mut lab,
        Role::Simulator,
        Action::FirstJob { example: true },
    );
    let original = lab.run();
    let n = lab.net.nodes.last().unwrap();
    assert_eq!((n.paid, n.earned, n.access.initial_ok), (0, 0, 0));
    assert_eq!((n.access.eligible, n.access.lost), (100, 100));
    let d = n.access.last_loss.as_ref().unwrap();
    assert!(d.bid.rate < d.winner.rate);
    assert_eq!(d.bid.node, n.id);
    let a = lab
        .record(original)
        .unwrap()
        .auction(1, d.point.frame, 1)
        .unwrap();
    assert_eq!(a.auction.winner, Some(d.winner.node));
    let settled = lab.net.balance();
    assert_eq!(settled.reserved, 0);
    send(
        &mut lab,
        Role::Simulator,
        Action::Reoffer {
            job: 1,
            strategy: Strategy::Entry,
        },
    );
    assert_eq!(lab.net.balance().paid, 0);
    assert_eq!(lab.net.orders[0].state, Stage::Approval);
    let bad = lab.command(
        Role::Simulator,
        Action::Edit {
            edit: Edit::Approve { job: 1 },
        },
        "bad",
    );
    assert!(lab.submit(bad).is_err());
    edit(&mut lab, Role::Desktop, Edit::Approve { job: 1 });
    let node = lab.net.nodes.last().unwrap();
    assert_eq!(node.active.unwrap().frame, 1);
    assert_eq!(node.active.unwrap().sample_pct, 100);
    let bid = lab
        .record(lab.run())
        .unwrap()
        .auction(1, 1, 1)
        .unwrap()
        .auction;
    assert_eq!(winner(&bid.bids, Strategy::Entry), Some(node.id));
    send(&mut lab, Role::Simulator, Action::Play);
    lab.tick(200).unwrap();
    assert!(!lab.playing());
    let n = lab.net.nodes.last().unwrap();
    assert_eq!(n.paid, 1);
    assert_eq!(n.earned, n.machine.rate);
    assert!(n.access.first_lease.unwrap().time < n.access.first_check.unwrap().time);
    assert!(n.access.first_check.unwrap().time < n.access.first_paid.unwrap().time);
    let mut frames = HashSet::new();
    for e in &lab.net.events {
        if e.kind == Change::Payment {
            assert!(frames.insert((e.job, e.frame)));
        }
    }
    assert_eq!(frames.len(), 100);
    assert_eq!(lab.net.balance().reserved, 0);
    let frozen = lab.record(original).unwrap().restore().unwrap();
    assert_eq!(frozen.balance(), settled);
    assert_eq!(frozen.nodes.last().unwrap().paid, 0);
    assert_eq!(
        lab.net.events,
        lab.record(lab.run()).unwrap().restore().unwrap().events
    );
    lab.net.audit().unwrap();
}

#[test]
fn desktop_connects_only_disabled_compute_and_operator_enables() {
    let mut lab = Lab::open(None).unwrap();
    send(
        &mut lab,
        Role::Simulator,
        Action::FirstJob { example: false },
    );
    let mut machine = first_gpu();
    let request = Action::Edit {
        edit: Edit::Connect {
            machine: machine.clone(),
        },
    };
    assert!(
        lab.submit(lab.command(Role::Web, request.clone(), "x"))
            .is_err()
    );
    send(&mut lab, Role::Desktop, request);
    let node = lab.net.nodes.last().unwrap();
    let id = node.id;
    assert!(!node.enabled && !node.online);
    assert_eq!(node.earned, 0);
    machine.rate = 102_000;
    edit(&mut lab, Role::Operator, Edit::Update { node: id, machine });
    edit(
        &mut lab,
        Role::Operator,
        Edit::Toggle {
            node: id,
            enabled: true,
        },
    );
    let node = lab.net.nodes.last().unwrap();
    assert_eq!(node.machine.rate, 102_000);
    assert!(node.enabled && node.online);
}

#[test]
fn policy_trials_match_03_and_are_repeatable() {
    let plan = PolicyPlan::baseline();
    let rows = plan.compare().unwrap();
    assert_eq!(rows.len(), 15);
    assert_eq!(rows, plan.compare().unwrap());
    let old = plan.study.compare().unwrap();
    for (new, old) in rows.iter().zip(old.rows) {
        assert_eq!(new.outcome, old);
    }
    for group in rows.as_chunks::<5>().0 {
        let base = &group[2];
        let entry = &group[4];
        assert_eq!(base.outcome.strategy, Strategy::Value);
        assert_eq!(entry.outcome.strategy, Strategy::Entry);
        assert!(entry.outcome.entrants > 0);
        for r in group {
            let o = &r.outcome;
            assert_eq!(r.seed, base.seed);
            assert_eq!(o.reserved, 0);
            assert_eq!(o.budget, o.refund + o.turnover + o.costs.total());
            assert_eq!(o.budget, base.outcome.budget);
            assert!(r.access.eligible >= r.access.assigned && r.access.assigned >= o.entrants);
            assert!(o.entrants >= r.access.tenth);
        }
    }
    let mut changed = plan.clone();
    changed.trust.prior = 0;
    changed.trust.per_operator = 4;
    let adjusted = changed.compare().unwrap();
    assert_eq!(adjusted[2].access.operators, 40);
    assert_eq!(adjusted[2].outcome.turnover, adjusted[3].outcome.turnover);
    assert_eq!(rows[2].outcome.turnover, adjusted[2].outcome.turnover);
    assert!(adjusted[2].access.leader >= rows[2].access.leader);
    changed.seeds = 0;
    assert!(changed.compare().is_err());
    changed.seeds = 2;
    changed.study.plan.seed = u32::MAX;
    assert!(changed.compare().is_err());
}

#[test]
fn unstable_exit_concentration_recovery_have_different_effects() {
    for mut spec in PolicyPlan::scenarios() {
        spec.seeds = 1;
        let rows = spec.compare().unwrap();
        assert_eq!(rows.len(), 5);
        let r = &rows[0];
        match spec.study.preset {
            Preset::Unreliable => assert!(rows.iter().any(|r| r.outcome.failed_leases > 0)),
            Preset::Outage => assert!(r.access.peak_offline >= 20),
            Preset::Concentration => assert!(r.access.operators < spec.study.plan.nodes),
            Preset::Invalid => {
                assert!(r.access.recovered > 0 && r.access.paid_after_recovery > 0);
                spec.trust.recovery = 0;
                let again = spec.compare().unwrap();
                assert_eq!(again[0].access.recovered, 0);
                assert!(again[0].outcome.restricted > 0);
            }
            _ => panic!(),
        }
    }
}
#[test]
fn dp20_does_not_award_empty_identities_and_reports_negative_results() {
    let [flood, mut honest, mut book, mut history] = ProbePlan::presets();
    for plan in [&flood, &honest] {
        let result = plan.run().unwrap();
        println!(
            "{:?}: {} of {}, {}L, {} missed, {} refused, {} expired, {} accepted",
            plan.case,
            result.reached,
            plan.honest,
            result.worst_leases,
            result.missed,
            result.full,
            result.expired,
            result.registered
        );
        assert_eq!(result, plan.run().unwrap());
        assert_eq!(
            result.considered,
            result.registered + result.full + result.expired + result.deferred
        );
        for row in &result.rounds {
            assert!(row.settled == 100 && row.missed <= plan.slots && row.admitted <= plan.records);
        }
        assert_eq!(
            result.wins.iter().sum::<u32>(),
            result.rounds.iter().map(|r| r.honest_wins).sum::<u32>()
        );
    }
    let mut slow = flood.clone();
    assert!(slow.run().unwrap().passed);
    slow.workers = 1;
    assert!(!slow.run().unwrap().passed);
    let before = honest.run().unwrap();
    assert!(before.reached < 20 && before.honest_full > 0 && !before.passed);
    honest.one_per_owner = true;
    let balanced = honest.run().unwrap();
    println!("Grouped operators: {} of 20", balanced.reached);
    assert_eq!(balanced.reached, 20);
    assert!(balanced.passed);
    honest.one_per_owner = false;
    honest.ttl = 1;
    let expired = honest.run().unwrap();
    assert!(expired.expired > 0 && expired.registered < before.registered);
    let row = book.run().unwrap();
    assert!(row.passed && row.displaced && row.reached == 1);
    book.honest_rate = 200_000;
    assert!(!book.run().unwrap().displaced);
    let row = history.run().unwrap();
    assert_eq!((row.cost, row.loss), (300_000, 280_000));
    history.disrupted = 11;
    assert!(!history.run().unwrap().passed);
    honest.workers = 0;
    assert!(honest.run().is_err());
}

#[test]
fn research_branches_reject_stale_results_and_restore_after_restart() {
    let path = std::env::temp_dir().join(format!("orvion-access-{}.json", std::process::id()));
    let mut lab = Lab::open(Some(path.clone())).unwrap();
    let input = Research::Policies(PolicyPlan::baseline());
    let pending = lab.command(
        Role::Simulator,
        Action::Research {
            spec: Box::new(input.clone()),
            source: None,
        },
        "stale",
    );
    let result = Prepared::research(&input).unwrap();
    let first = Research::Probe(ProbePlan::presets()[0].clone());
    send(
        &mut lab,
        Role::Simulator,
        Action::Research {
            spec: Box::new(first),
            source: None,
        },
    );
    assert!(lab.submit_prepared(pending, Some(result)).is_err());
    let old = lab.research()[0].result.clone();
    send(
        &mut lab,
        Role::Simulator,
        Action::Research {
            spec: Box::new(input.clone()),
            source: Some(1),
        },
    );
    let stored = lab.research()[0].result.clone();
    assert_eq!(lab.research()[0].parent, Some(1));
    let events = lab.net.events.clone();
    drop(lab);
    let lab = Lab::open(Some(path.clone())).unwrap();
    assert_eq!(lab.research()[0].result, stored);
    assert_eq!(lab.research()[1].result, old);
    assert_eq!(lab.net.events, events);
    drop(lab);
    std::fs::remove_file(&path).unwrap();
    std::fs::remove_file(path.with_extension("json.lock")).unwrap();
}
// A new operator has no payouts at join. The tenth payment is an event, not
// a count copied from the profile. An ineligible bid never receives priority.
#[test]
fn tenth_payment_and_rejections_have_exact_frames() {
    let mut p = first_job_plan();
    p.nodes = 1;
    p.orders = 1;
    p.frames = 12;
    p.deadline = 900;
    let m = p.market.as_mut().unwrap();
    m.novices = 100;
    m.terms.strategy = Strategy::Entry;
    let mut net = Experiment::new(p.clone()).unwrap();
    net.advance(1200).unwrap();
    let node = &net.nodes[0];
    assert_eq!(node.paid, 12);
    assert_eq!(node.access.tenth_paid.unwrap().frame, 10);
    assert_eq!(
        node.access.tenth_paid.unwrap().time,
        net.events
            .iter()
            .filter(|e| e.kind == Change::Payment)
            .nth(9)
            .unwrap()
            .time
    );
    p.orders = 0;
    let mut net = Experiment::new(p.clone()).unwrap();
    let mut machine = first_gpu();
    machine.rate = p.limit + 1;
    net.edit(Edit::Connect { machine }).unwrap();
    net.edit(Edit::Toggle {
        node: 2,
        enabled: true,
    })
    .unwrap();
    let draft = Draft {
        title: "One".into(),
        customer: 1,
        count: 1,
        resolution: 1080,
        vram: 8,
        limit: p.limit,
        budget: p.per_frame(),
        deadline: p.deadline,
        lease: p.lease,
        review_pct: 10,
    };
    net.edit(Edit::Buy {
        draft,
        terms: p.market.unwrap().terms,
    })
    .unwrap();
    net.edit(Edit::Approve { job: 1 }).unwrap();
    let a = &net.nodes[1].access;
    assert_eq!(
        a.last_rejection.as_ref().unwrap().bid.reason,
        Some(Reason::Price)
    );
    assert_eq!((a.eligible, a.lost, a.leases), (0, 0, 0));
    net.advance(1200).unwrap();
    assert_eq!(net.nodes[1].earned, 0);
    net.audit().unwrap();
}
