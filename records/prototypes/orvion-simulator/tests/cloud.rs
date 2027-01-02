use orvion_simulator::network::{cloud::*, *};

fn change(spec: Spec, funding: u64) -> ChangeRequest {
    ChangeRequest::Deploy { spec, funding }
}

fn apply(lab: &mut Lab, role: Role, edit: Edit, key: &str) -> Checked<()> {
    lab.submit(lab.command(role, Action::Edit { edit }, key))?;
    lab.net.audit()
}

fn approve(lab: &mut Lab, request: ChangeRequest, key: &str) -> Checked<()> {
    let approval = lab.net.cloud.quote(request)?;
    apply(
        lab,
        Role::Desktop,
        Edit::Cloud {
            approval: Box::new(approval),
            ticket: key.into(),
        },
        key,
    )
}

fn advance(lab: &mut Lab, event: Pulse, key: &str) -> Checked<()> {
    apply(lab, Role::Simulator, Edit::CloudTime { event }, key)
}

fn start(spec: Spec) -> Lab {
    let mut lab = Lab::open(None).unwrap();
    approve(&mut lab, change(spec, 120 * UNIT), "reserve").unwrap();
    assert_eq!(lab.net.cloud.ready(), 0);
    advance(&mut lab, Pulse::Step, "place").unwrap();
    assert_eq!(lab.net.cloud.ready(), 0);
    advance(&mut lab, Pulse::Step, "boot").unwrap();
    assert_eq!(lab.net.cloud.ready(), 4);
    assert_eq!(lab.net.cloud.writes, 600);
    assert!(lab.net.cloud.available());
    lab
}

#[test]
fn plan_is_free_and_the_same_application_keeps_one_reserve() {
    let mut lab = Lab::open(None).unwrap();
    let initial = lab.net.balance();
    let spec = Spec::default();
    let first = lab
        .net
        .cloud
        .quote(change(spec.clone(), 120 * UNIT))
        .unwrap();
    let price = first.price;
    assert_eq!(
        (
            price.hourly,
            price.period,
            price.tail,
            price.minimum,
            price.forecast
        ),
        (154000, 110880000, 4608000, 4762000, 115488000)
    );
    assert_eq!(initial, lab.net.balance());
    let edit = Edit::Cloud {
        approval: Box::new(first.clone()),
        ticket: "apply".into(),
    };
    assert!(apply(&mut lab, Role::Web, edit.clone(), "unauthorized").is_err());
    apply(&mut lab, Role::Desktop, edit.clone(), "apply").unwrap();
    apply(&mut lab, Role::Desktop, edit.clone(), "same").unwrap();
    assert_eq!(initial.available - lab.net.balance().available, 120 * UNIT);
    let leases = lab.net.cloud.slots.clone();
    let update = Spec {
        start_extra: 60,
        ..spec
    };
    approve(&mut lab, change(update, 0), "new").unwrap();
    apply(&mut lab, Role::Desktop, edit, "first-again").unwrap();
    assert_eq!(lab.net.cloud.revision(), 2);
    assert_eq!(lab.net.cloud.slots, leases);
    assert_eq!(initial.available - lab.net.balance().available, 120 * UNIT);
    let mut conflict = first;
    conflict.change = change(Spec::default(), 110 * UNIT);
    let replay = |a| Edit::Cloud {
        approval: Box::new(a),
        ticket: "conflict".into(),
    };
    assert_eq!(
        apply(
            &mut lab,
            Role::Desktop,
            replay(conflict.clone()),
            "conflict"
        ),
        Err("IDEMPOTENCY_CONFLICT")
    );
    conflict.revision = 4;
    assert_eq!(
        apply(&mut lab, Role::Desktop, replay(conflict), "gap"),
        Err("REVISION_GAP")
    );
    assert_eq!(
        lab.net.cloud,
        lab.record(lab.run()).unwrap().restore().unwrap().cloud
    );
}

#[test]
fn t16_exhausts_only_the_running_funds_then_protects_copies_until_hour_816() {
    let mut lab = start(Spec {
        api_rate: 40000,
        ..Spec::default()
    });
    for (hour, delta) in [
        (554, 554),
        (555, 1),
        (602, 47),
        (603, 1),
        (626, 23),
        (627, 1),
        (720, 93),
        (744, 24),
        (792, 48),
        (815, 23),
        (816, 1),
    ] {
        advance(
            &mut lab,
            Pulse::Tick { hours: delta },
            &format!("tick-{hour}"),
        )
        .unwrap();
        let c = &lab.net.cloud;
        assert_eq!(c.hour, hour);
        assert_eq!(c.available(), hour < 627);
        let warnings = [
            (555, 72, false),
            (603, 24, false),
            (744, 72, true),
            (792, 24, true),
        ];
        assert_eq!(
            c.warnings.iter().rev().copied().collect::<Vec<_>>(),
            warnings
                .into_iter()
                .filter(|w| w.0 <= hour)
                .collect::<Vec<_>>()
        );
        if hour >= 627 {
            assert_eq!(c.free(), if hour == 816 { 96000 } else { 24000 });
        }
        assert_eq!(c.deleted, hour == 816);
        if (627..816).contains(&hour) {
            assert_eq!(c.delete_at, Some(816));
            assert!(c.export().is_ok());
        }
        if hour == 627 {
            assert_eq!(c.spent, 115_368_000);
            assert_eq!(c.slots.len(), 0);
        }
    }
    assert!(lab.net.cloud.export().is_err());
    assert_eq!(
        lab.net.cloud,
        lab.record(lab.run()).unwrap().restore().unwrap().cloud
    );
}

fn manage(lab: &mut Lab, command: Manage, key: &str) -> Checked<()> {
    apply(lab, Role::Web, Edit::CloudManage { command }, key)
}

#[test]
fn t10_only_a_replacement_writer_can_change_the_recovered_disk() {
    let mut lab = start(Spec::default());
    advance(&mut lab, Pulse::Tick { hours: 1 }, "pay").unwrap();
    for slot in [1, 0] {
        let host = lab
            .net
            .cloud
            .slots
            .iter()
            .find(|s| s.slot == slot)
            .unwrap()
            .host;
        let before = lab.net.cloud.clone();
        advance(
            &mut lab,
            Pulse::Disconnect { host },
            &format!("lose-{slot}"),
        )
        .unwrap();
        assert_eq!(lab.net.cloud.ready(), 3);
        assert_eq!(lab.net.cloud.available(), slot != 0);
        assert!(advance(&mut lab, Pulse::Tick { hours: 1 }, "not-paid").is_err());
        for i in 0..4 {
            advance(&mut lab, Pulse::Step, &format!("replace-{slot}-{i}")).unwrap();
            if slot == 0 && i < 3 {
                assert!(!lab.net.cloud.available());
            }
        }
        assert!(lab.net.cloud.available());
        assert_eq!(lab.net.cloud.writes, before.writes);
        assert_eq!(lab.net.cloud.loss, 0);
        assert_eq!(lab.net.cloud.leases, before.leases + 1);
        assert!(!lab.net.cloud.slots.iter().any(|s| s.host == host));
        assert_eq!(
            lab.net.cloud.generation,
            before.generation + u32::from(slot == 0)
        );
        advance(
            &mut lab,
            Pulse::Reconnect { host },
            &format!("return-{slot}"),
        )
        .unwrap();
        if slot == 0 {
            advance(&mut lab, Pulse::OldWriter, "old-writer").unwrap();
            assert_eq!(lab.net.cloud.denied, 1);
            assert_eq!(lab.net.cloud.writes, before.writes);
            assert_eq!(lab.net.cloud.downtime, 1080);
        }
        advance(&mut lab, Pulse::Tick { hours: 1 }, &format!("after-{slot}")).unwrap();
        assert_eq!(
            lab.net.cloud.earnings.get(&host),
            before.earnings.get(&host)
        );
    }
    assert_eq!(
        lab.net.cloud,
        lab.record(lab.run()).unwrap().restore().unwrap().cloud
    );
    manage(&mut lab, Manage::Restart { slot: 0 }, "restart-db").unwrap();
    advance(&mut lab, Pulse::Step, "restarted-db").unwrap();
    assert_eq!(lab.net.cloud.downtime, 1080);
}

#[test]
fn snapshot_is_a_separate_consent_and_gateway_selection_leaves_the_name_unchanged() {
    let mut lab = start(Spec::default());
    let name = lab.net.cloud.view()["domain"].clone();
    advance(
        &mut lab,
        Pulse::Gateway {
            gateway: 0,
            online: false,
        },
        "g1",
    )
    .unwrap();
    assert!(lab.net.cloud.available() && !lab.net.cloud.browser_up());
    manage(&mut lab, Manage::Select { gateway: 1 }, "g2").unwrap();
    assert!(lab.net.cloud.browser_up());
    assert_eq!(lab.net.cloud.view()["domain"], name);
    manage(&mut lab, Manage::Snapshot, "snap").unwrap();
    advance(&mut lab, Pulse::Tick { hours: 2 }, "hours").unwrap();
    let request = ChangeRequest::Restore { snapshot: 1 };
    let q = lab.net.cloud.quote(request.clone()).unwrap();
    assert_eq!(q.loss, 7200);
    advance(&mut lab, Pulse::Tick { hours: 1 }, "later").unwrap();
    let stale = Edit::Cloud {
        approval: Box::new(q),
        ticket: "stale".into(),
    };
    assert_eq!(apply(&mut lab, Role::Desktop, stale, "stale"), Err(STALE));
    assert_eq!(lab.net.cloud.writes, 11400);
    approve(&mut lab, request, "consent").unwrap();
    assert_eq!(lab.net.cloud.loss, 10800);
    let file = lab.net.cloud.export().unwrap();
    let body = file["payload"].as_str().unwrap();
    assert_eq!(
        file["crc32"],
        format!("{:08x}", crc32fast::hash(body.as_bytes()))
    );
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(body).unwrap()["checkpoint"],
        600
    );
}

#[test]
fn minimum_wallet_cap_and_shortage_have_separate_guards() {
    let mut lab = Lab::open(None).unwrap();
    let initial = lab.net.balance();
    for (funding, cap, word) in [
        (4_761_999, 120 * UNIT, "резерва"),
        (120 * UNIT, 4_761_999, "Предел"),
        (6000 * UNIT, 120 * UNIT, "кошельке"),
    ] {
        let reason = approve(
            &mut lab,
            change(
                Spec {
                    cap,
                    ..Spec::default()
                },
                funding,
            ),
            "low",
        )
        .unwrap_err();
        assert!(reason.contains(word), "{reason}");
        assert_eq!(lab.net.balance(), initial);
    }
    approve(&mut lab, change(Spec::default(), 4_762_000), "min").unwrap();
    for key in ["place", "ready"] {
        advance(&mut lab, Pulse::Step, key).unwrap();
    }
    advance(&mut lab, Pulse::Tick { hours: 2 }, "window").unwrap();
    assert_eq!(lab.net.cloud.delete_at, Some(192));
    approve(&mut lab, ChangeRequest::TopUp { amount: UNIT }, "top-up").unwrap();
    assert_eq!(lab.net.cloud.delete_at, None);
    assert_eq!(lab.net.cloud.tail, 4_608_000);
    approve(&mut lab, ChangeRequest::Stop, "stop").unwrap();
    approve(&mut lab, ChangeRequest::TopUp { amount: UNIT }, "wallet").unwrap();
    assert!(lab.net.cloud.slots.is_empty());
    advance(&mut lab, Pulse::Tick { hours: 200 }, "expire").unwrap();
    approve(&mut lab, ChangeRequest::Refund, "return").unwrap();
    assert_eq!(lab.net.cloud.held(), 0);
    assert_eq!(
        initial.available - lab.net.balance().available,
        lab.net.cloud.spent
    );
}

#[test]
fn one_thousand_steps_replay_the_same_lease_credits_and_balance() {
    let mut lab = start(Spec::default());
    let timer = std::time::Instant::now();
    for step in 0..1000 {
        let action = if step % 2 == 0 {
            Edit::CloudManage {
                command: Manage::Probe,
            }
        } else {
            Edit::CloudTime {
                event: Pulse::Tick { hours: 1 },
            }
        };
        let role = if step % 2 == 0 {
            Role::Web
        } else {
            Role::Simulator
        };
        let r = lab.command(role, Action::Edit { edit: action }, &format!("load-{step}"));
        lab.submit(r.clone()).unwrap();
        lab.submit(r).unwrap();
        lab.net.audit().unwrap();
    }
    let restored = lab.record(lab.run()).unwrap().restore().unwrap();
    assert_eq!(lab.net.cloud, restored.cloud);
    assert_eq!(lab.net.balance(), restored.balance());
    assert_eq!(restored.cloud.spent, 77 * UNIT);
    assert_eq!(restored.cloud.copies_paid, 12 * UNIT);
    assert_eq!(restored.cloud.earnings.values().sum::<u64>(), 65 * UNIT);
    eprintln!("1000 actions + duplicates + replay: {:?}", timer.elapsed());
}

#[test]
fn the_warning_rearms_after_top_up_and_a_disabled_check_does_not_disable_the_gateway() {
    let mut lab = start(Spec::default());
    advance(&mut lab, Pulse::Tick { hours: 677 }, "cross").unwrap();
    assert_eq!(lab.net.cloud.runway(), 72);
    assert_eq!(lab.net.cloud.warnings.len(), 1);
    approve(&mut lab, ChangeRequest::TopUp { amount: 1540000 }, "add-10").unwrap();
    advance(&mut lab, Pulse::Tick { hours: 10 }, "cross-again").unwrap();
    assert_eq!(lab.net.cloud.warnings.len(), 2);
    let slots = lab.net.cloud.slots.clone();
    approve(
        &mut lab,
        change(
            Spec {
                check: false,
                start_extra: 80,
                ..Spec::default()
            },
            0,
        ),
        "no-probes",
    )
    .unwrap();
    assert_eq!(slots, lab.net.cloud.slots);
    assert!(lab.net.cloud.browser_up());
    assert!(manage(&mut lab, Manage::Probe, "off").is_err());
}

#[test]
fn reconfiguring_near_a_reset_considers_the_next_period_cap() {
    let mut lab = start(Spec::default());
    advance(&mut lab, Pulse::Tick { hours: 710 }, "near-reset").unwrap();
    let next = Spec {
        replicas: 5,
        ..Spec::default()
    };
    approve(&mut lab, change(next, 300 * UNIT), "scale").unwrap();
    let expected = 10 + 120 * UNIT / 214_000;
    assert_eq!(lab.net.cloud.runway(), expected);
    for k in ["scale-place", "scale-start"] {
        advance(&mut lab, Pulse::Step, k).unwrap();
    }
    advance(
        &mut lab,
        Pulse::Tick {
            hours: expected as u32,
        },
        "cap",
    )
    .unwrap();
    assert!(lab.net.cloud.free() > 100 * UNIT);
    assert!(lab.net.cloud.delete_at.is_some());
}

#[test]
fn warning_distinguishes_a_shared_deadline_from_an_independent_cap_or_funding_limit() {
    let mut lab = start(Spec {
        api_rate: 40_000,
        ..Spec::default()
    });
    advance(&mut lab, Pulse::Tick { hours: 603 }, "warn").unwrap();
    let at_603 = lab.net.cloud.view();
    assert_eq!(at_603["runway"], 24);
    assert_eq!(at_603["capBinds"], true);
    assert_eq!(at_603["fundsBind"], true);
    approve(
        &mut lab,
        ChangeRequest::TopUp { amount: UNIT },
        "only-funds",
    )
    .unwrap();
    let after = lab.net.cloud.view();
    assert_eq!(after["runway"], 24);
    assert_eq!(after["capBinds"], true);
    assert_eq!(after["fundsBind"], false);
    let mut next = lab.net.cloud.spec().unwrap().clone();
    next.cap = 150 * UNIT;
    approve(&mut lab, change(next, 0), "raise-cap").unwrap();
    let extended = lab.net.cloud.view();
    assert_eq!(extended["runway"], 29);
    assert_eq!(extended["capBinds"], false);
    assert_eq!(extended["fundsBind"], true);
    // At the normal price, only the funding runs short after the period turns.
    let mut regular = start(Spec::default());
    advance(&mut regular, Pulse::Tick { hours: 718 }, "near-turn").unwrap();
    assert_eq!(regular.net.cloud.view()["capBinds"], false);
}
