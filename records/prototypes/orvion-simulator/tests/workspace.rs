use orvion_simulator::network::*;
use std::collections::BTreeSet;

fn project() -> Brief {
    Brief {
        title: "Лунный мост".into(),
        first: 1,
        count: 100,
        scene: Scene::Bridge,
        blender: "4.3".into(),
        resolution: 1080,
        vram: 8,
        deadline: 3600,
        budget: 25 * UNIT,
        risk: 20_000,
        outage: true,
    }
}

fn enter(lab: &mut Lab, edit: Edit, key: &str) -> Checked<()> {
    lab.submit(lab.command(Role::Desktop, Action::Edit { edit }, key))
}

fn order(lab: &mut Lab, brief: Brief) -> u32 {
    let before = lab.net.balance();
    let offers = lab.net.estimate(brief).unwrap();
    assert_eq!(before, lab.net.balance());
    let offer = offers[1].clone();
    assert!(offer.estimate <= offer.draft.budget && offer.seconds > 0);
    let edit = Edit::Render {
        offer: Box::new(offer),
        ticket: "render-1".into(),
    };
    let cmd = Action::Edit { edit };
    let wrong = lab.command(Role::Web, cmd.clone(), "unconfirmed");
    assert!(lab.submit(wrong).is_err());
    assert_eq!(before, lab.net.balance());
    let req = lab.command(Role::Desktop, cmd, "submit");
    lab.submit(req.clone()).unwrap();
    lab.submit(req).unwrap();
    let job = lab.net.orders.last().unwrap();
    assert_eq!(job.reserved, job.draft.budget);
    assert_eq!(
        before.available,
        lab.net.balance().available + job.draft.budget
    );
    job.id
}

#[test]
fn branching_a_market_order_never_reuses_the_wallet_consent_after_a_render() {
    let mut lab = Lab::open(None).unwrap();
    let render = order(&mut lab, project());
    let render_balance = lab.net.balance();
    let offer = lab.net.estimate(project()).unwrap()[1].clone();
    let edit = Edit::Buy {
        draft: offer.draft,
        terms: offer.terms,
    };
    lab.submit(lab.command(Role::Web, Action::Edit { edit }, "manual"))
        .unwrap();
    let manual = render + 1;
    enter(&mut lab, Edit::Approve { job: manual }, "confirm").unwrap();
    let original = lab.run();
    let both = lab.net.balance();
    let branch = |job| Action::Reoffer {
        job,
        strategy: Strategy::Entry,
    };
    let invalid = lab.command(Role::Simulator, branch(render), "bad-branch");
    assert!(
        lab.submit(invalid).is_err(),
        "a confirmed render cannot be repriced"
    );
    assert_eq!((lab.run(), lab.net.balance()), (original, both));
    lab.submit(lab.command(Role::Simulator, branch(manual), "branch"))
        .unwrap();
    let last = lab.net.orders.last().unwrap();
    assert_eq!((last.id, last.state), (manual, Stage::Approval));
    assert_eq!(last.terms.unwrap().strategy, Strategy::Entry);
    assert_eq!(last.reserved, 0);
    assert_eq!(lab.net.balance(), render_balance);
    assert!(lab.net.orders[render as usize - 1].render.is_some());
    assert_eq!(
        lab.record(original).unwrap().restore().unwrap().balance(),
        both
    );
}

#[test]
fn forecast_tracks_live_prices_and_bounds_inputs_without_reserving() {
    let mut net = Experiment::new(Plan::preset(Scenario::Normal)).unwrap();
    let mut spec = project();
    let a = net.estimate(spec.clone()).unwrap();
    assert!(a[0].draft.limit <= a[1].draft.limit && a[1].draft.limit <= a[2].draft.limit);
    for node in &mut net.nodes {
        node.machine.rate = 130_000;
    }
    let b = net.estimate(spec.clone()).unwrap();
    assert_ne!(a, b);
    assert!(b.iter().all(|o| o.draft.limit == 130_000));
    spec.risk = spec.budget;
    assert!(net.estimate(spec).is_err());
    for bad in [0, 10001, u32::MAX] {
        assert!(
            net.estimate(Brief {
                count: bad,
                ..project()
            })
            .is_err()
        );
    }
    assert!(
        net.estimate(Brief {
            first: u32::MAX,
            ..project()
        })
        .is_err()
    );
    assert!(
        net.estimate(Brief {
            vram: 512,
            ..project()
        })
        .is_err()
    );
}

#[test]
fn desktop_funds_once_late_frame_loses_and_confirmed_objection_settles() {
    let mut lab = Lab::open(None).unwrap();
    let id = order(&mut lab, project());
    let j = id as usize - 1;
    let cmd = lab.command(
        Role::Simulator,
        Action::InspectRender {
            job: id,
            stop: Milestone::Review,
        },
        "review",
    );
    lab.submit(cmd).unwrap();
    let case = lab
        .net
        .cases
        .iter()
        .find(|c| c.job == id && c.frame != 37 && c.resolved.is_none() && !c.disputed)
        .unwrap()
        .id;
    enter(
        &mut lab,
        Edit::Contest {
            id: case,
            reason: Objection::Difference,
        },
        "object",
    )
    .unwrap();
    assert!(
        enter(
            &mut lab,
            Edit::Contest {
                id: case,
                reason: Objection::Difference
            },
            "again"
        )
        .is_err()
    );
    lab.submit(lab.command(
        Role::Simulator,
        Action::InspectRender {
            job: id,
            stop: Milestone::Finish,
        },
        "finish",
    ))
    .unwrap();
    let o = &lab.net.orders[j];
    assert_eq!(o.paid, 100);
    assert_eq!(o.reserved, 0);
    assert_eq!(o.spent + o.costs.total() + o.returned, o.draft.budget);
    let events: Vec<_> = lab
        .net
        .events
        .iter()
        .filter(|e| e.job == id && e.frame == 37)
        .collect();
    assert_eq!(events.iter().filter(|e| e.kind == Change::Lease).count(), 2);
    assert_eq!(
        events
            .iter()
            .filter(|e| e.kind == Change::Lease)
            .map(|e| e.node)
            .collect::<BTreeSet<_>>()
            .len(),
        2
    );
    for k in [
        Change::Offline,
        Change::Expired,
        Change::Late,
        Change::Payment,
    ] {
        assert_eq!(events.iter().filter(|e| e.kind == k).count(), 1, "{k:?}");
    }
    let c = &lab.net.cases[case as usize - 1];
    assert!(c.challenged && c.ruling == Some(Ruling::Accept));
    assert_eq!(c.reason, Some(Objection::Difference));
    assert_eq!(
        lab.record(lab.run()).unwrap().restore().unwrap().events,
        lab.net.events
    );
    lab.net.audit().unwrap();
}

#[test]
fn full_order_limit_recovers_ten_thousand_distinct_payments() {
    let mut lab = Lab::open(None).unwrap();
    let mut plan = Plan::preset(Scenario::Normal);
    plan.orders = 0;
    plan.nodes = 48;
    plan.customers = 1;
    lab.submit(lab.command(Role::Simulator, Action::Run { plan, play: false }, "go"))
        .unwrap();
    let job = order(
        &mut lab,
        Brief {
            count: 10_000,
            budget: 2500 * UNIT,
            deadline: 86400,
            ..project()
        },
    );
    let start = std::time::Instant::now();
    lab.submit(lab.command(Role::Simulator, Action::Play, "play"))
        .unwrap();
    lab.tick(86400).unwrap();
    let paid: Vec<_> = lab
        .net
        .events
        .iter()
        .filter(|e| e.kind == Change::Payment && e.job == job)
        .map(|e| e.frame)
        .collect();
    assert_eq!(paid.len(), 10_000);
    assert_eq!(paid.into_iter().collect::<BTreeSet<_>>().len(), 10_000);
    assert_eq!(lab.net.balance().reserved, 0);
    assert_eq!(
        lab.net.balance(),
        lab.record(lab.run()).unwrap().restore().unwrap().balance()
    );
    eprintln!("10 000 frames and replay: {:?}", start.elapsed());
}
