use orvion_simulator::network::{Action, Checked, Edit, Lab, Role, storage::*};

fn command(lab: &mut Lab, role: Role, edit: Edit, key: &str) -> Checked<()> {
    let request = lab.command(role, Action::Edit { edit }, key);
    lab.submit(request.clone())?;
    lab.submit(request)?;
    lab.net.audit()
}

fn confirm(lab: &mut Lab, terms: Terms, key: &str) -> Checked<()> {
    let quote = lab.net.storage.quote(terms)?;
    let file = matches!(terms, Terms::Place { .. }).then_some(FileKind::Atlas);
    command(
        lab,
        Role::Desktop,
        Edit::Storage {
            quote,
            file,
            ticket: key.into(),
        },
        key,
    )
}

fn place(intervals: u32) -> Lab {
    let mut lab = Lab::open(None).unwrap();
    confirm(&mut lab, Terms::Place { intervals }, "hold").unwrap();
    lab
}

fn advance(lab: &mut Lab, event: EventAction) -> Checked<()> {
    let key = format!("action-{}", lab.net.storage.epoch);
    command(
        lab,
        Role::Simulator,
        Edit::StorageTime { order: 1, event },
        &key,
    )
}

fn recover(lab: &mut Lab, key: &str) {
    confirm(
        lab,
        Terms::Recover {
            order: 1,
            replica: 2,
        },
        key,
    )
    .unwrap();
    for count in 1..=4 {
        advance(lab, EventAction::Read).unwrap();
        assert_eq!(
            lab.net.storage.orders[0].attempts.last().unwrap().parts,
            count * 64
        );
    }
}

#[test]
fn t15_a_second_transfer_reads_the_damaged_replica_before_expiry_and_keeps_the_first_receipt() {
    let mut lab = place(4);
    let reference = lab.net.storage.orders[0].reference();
    assert_eq!(
        reference[1],
        "89b524c9cb944ecc1eef4b95c36528693237be006d9f85deb78b2571b7eada06"
    );
    assert!(
        lab.net.storage.view(true)["orders"][0]
            .get("localBands")
            .is_none()
    );
    advance(&mut lab, EventAction::Inspect).unwrap();
    advance(&mut lab, EventAction::Accept).unwrap();
    advance(&mut lab, EventAction::Remove).unwrap();
    recover(&mut lab, "good");
    let good = lab.net.storage.orders[0].attempts[0].clone();
    let saved = lab.net.storage.view(true)["orders"][0]["localBands"].clone();
    assert_eq!(saved.as_array().unwrap().len(), 512);
    assert_eq!(good.outcome, Outcome::Accepted);
    assert_eq!(
        (good.root_match, good.original_match),
        (Some(true), Some(true))
    );
    advance(&mut lab, EventAction::Corrupt).unwrap();
    recover(&mut lab, "damaged");
    let order = &lab.net.storage.orders[0];
    assert_eq!(order.reference(), reference);
    assert_eq!(order.interval, 2);
    assert!(order.replicas[0].removed);
    assert_eq!(order.attempts.len(), 2);
    assert_eq!(order.attempts[0], good);
    let second = &order.attempts[1];
    assert_eq!(second.outcome, Outcome::WrongRoot);
    assert_eq!(second.root_match, Some(false));
    assert_eq!(second.original_match, None);
    assert_eq!(order.local_copy(), Some(1));
    assert_eq!(lab.net.storage.view(true)["orders"][0]["localBands"], saved);
    assert!(
        lab.net.storage.view(false)["orders"][0]
            .get("localBands")
            .is_none()
    );
    assert_eq!(order.earnings(), [RATE, RATE]);
    advance(&mut lab, EventAction::Inspect).unwrap();
    advance(&mut lab, EventAction::Accept).unwrap();
    assert_eq!(lab.net.storage.orders[0].earnings(), [RATE, RATE]);
}

#[test]
fn only_desktop_can_place_an_affordable_exact_order_once() {
    let mut lab = Lab::open(None).unwrap();
    let before = lab.net.balance();
    let terms = Terms::Place { intervals: 2 };
    let quote = lab.net.storage.quote(terms).unwrap();
    assert_eq!(quote.amount, 4 * RATE);
    assert_eq!(before, lab.net.balance());
    for intervals in [0, MAX_INTERVALS + 1, u32::MAX] {
        assert!(lab.net.storage.quote(Terms::Place { intervals }).is_err());
    }
    for intervals in [1, MAX_INTERVALS - 1, MAX_INTERVALS] {
        assert_eq!(
            lab.net
                .storage
                .quote(Terms::Place { intervals })
                .unwrap()
                .amount,
            2 * intervals as u64 * RATE
        );
    }
    let edit = |quote, file| Edit::Storage {
        quote,
        file,
        ticket: "hold".into(),
    };
    let file = Some(FileKind::Halo);
    let mut bad = quote;
    bad.amount -= 1;
    for (role, action) in [
        (Role::Web, edit(quote, file)),
        (Role::Operator, edit(quote, file)),
        (Role::Desktop, edit(bad, file)),
        (Role::Desktop, edit(quote, None)),
    ] {
        assert!(command(&mut lab, role, action, "bad").is_err());
        assert_eq!(before, lab.net.balance());
    }
    command(&mut lab, Role::Desktop, edit(quote, file), "hold").unwrap();
    assert!(command(&mut lab, Role::Desktop, edit(quote, file), "other").is_err());
    assert_eq!(lab.net.storage.orders.len(), 1);
    assert_eq!(before.available - lab.net.balance().available, 4 * RATE);
    let mut plan = lab.net.plan.clone();
    plan.frames = 1;
    plan.orders = 1;
    plan.funds = 2 * RATE - 1;
    plan.limit = 1;
    lab.submit(lab.command(Role::Simulator, Action::Run { plan, play: false }, "poor"))
        .unwrap();
    assert!(confirm(&mut lab, Terms::Place { intervals: 1 }, "no-funds").is_err());
    assert!(lab.net.storage.orders.is_empty());
}

#[test]
fn two_intervals_credit_three_units_and_return_one_despite_repeat_delivery() {
    use EventAction::*;
    let mut lab = place(2);
    let held = lab.net.balance();
    assert_eq!(lab.net.storage.totals().held, 4 * RATE);
    advance(&mut lab, Inspect).unwrap();
    let original_number = lab.net.storage.orders[0].checks[0].number;
    assert!(advance(&mut lab, Inspect).is_err());
    assert!(advance(&mut lab, Remove).is_err());
    assert_eq!(lab.net.storage.orders[0].checks[0].number, original_number);
    advance(&mut lab, Accept).unwrap();
    assert_eq!(lab.net.storage.totals().held, 2 * RATE);
    advance(&mut lab, Remove).unwrap();
    advance(&mut lab, Inspect).unwrap();
    // An unpaid inspection must not hide the latest settlement.
    let state = lab.net.storage.public();
    let order = &state["orders"][0];
    assert_eq!(order["inspection"]["interval"], 2);
    assert!(order["inspection"]["paid"].is_null());
    assert_eq!(order["lastPayment"]["interval"], 1);
    assert_eq!(order["lastPayment"]["paid"][0], RATE);
    advance(&mut lab, Accept).unwrap();
    let settled = lab.net.storage.public();
    assert_eq!(settled["orders"][0]["lastPayment"]["interval"], 2);
    assert_eq!(settled["orders"][0]["lastPayment"]["paid"][0], 0);
    let after = lab.net.balance();
    let o = &lab.net.storage.orders[0];
    assert_eq!(o.phase, Phase::Closed);
    assert_eq!(o.checks[0].paid, Some([RATE, RATE]));
    assert_eq!(o.checks[1].paid, Some([0, RATE]));
    assert_eq!(o.earnings(), [RATE, 2 * RATE]);
    assert_eq!((o.held(), o.returned), (0, RATE));
    assert_eq!(after.available - held.available, RATE);
    assert_eq!(after.paid - held.paid, 3 * RATE);
    assert!(advance(&mut lab, Accept).is_err());
    assert_eq!(lab.net.balance(), after);
}

#[test]
fn thirty_different_parts_can_miss_a_loss_that_full_reads_always_find() {
    for event in [EventAction::Hit, EventAction::Miss] {
        let mut lab = place(2);
        advance(&mut lab, event).unwrap();
        advance(&mut lab, EventAction::Inspect).unwrap();
        let o = &lab.net.storage.orders[0];
        let c = &o.checks[0];
        let selected: std::collections::HashSet<_> = c.selected.iter().collect();
        assert_eq!(selected.len(), SAMPLE);
        assert_eq!(c.selected.len(), SAMPLE);
        assert!(selected.iter().all(|&&n| (1..=PARTS).contains(&n)));
        assert_eq!(o.replicas[1].missing.len(), 26);
        assert_eq!(
            c.correct,
            [30, if event == EventAction::Hit { 29 } else { 30 }]
        );
        assert_eq!(c.full, [None, None]);
        advance(&mut lab, EventAction::Full { replica: 2 }).unwrap();
        advance(&mut lab, EventAction::Accept).unwrap();
        let o = &lab.net.storage.orders[0];
        assert!(!o.replicas[1].last_full.unwrap().valid);
        assert_eq!(o.earnings(), [RATE, 0]);
    }
}

#[test]
fn thirty_intervals_trigger_separate_full_checks_at_the_boundary() {
    let mut lab = place(FULL_EVERY + 1);
    for interval in 1..=FULL_EVERY + 1 {
        advance(&mut lab, EventAction::Inspect).unwrap();
        let o = &lab.net.storage.orders[0];
        for replica in &o.replicas {
            assert_eq!(
                replica.last_full.map(|check| (check.interval, check.valid)),
                (interval >= FULL_EVERY).then_some((FULL_EVERY, true))
            );
        }
        let c = o.checks.last().unwrap();
        assert_eq!(c.height, interval * HEIGHTS - HEIGHTS / 10);
        assert_eq!(c.correct, [30, 30]);
        if interval == FULL_EVERY {
            assert_eq!(c.full, [Some(true), Some(true)]);
        } else {
            assert_eq!(c.full, [None, None]);
        }
        advance(&mut lab, EventAction::Accept).unwrap();
    }
}

#[test]
fn cancellation_leaves_the_current_interval_payable_and_dispute_extends_retrieval_until_collection()
{
    use EventAction::*;
    for dispute in [false, true] {
        let mut lab = place(4);
        confirm(&mut lab, Terms::Cancel { order: 1 }, "cancel").unwrap();
        let before = lab.net.balance();
        let recover_terms = Terms::Recover {
            order: 1,
            replica: 2,
        };
        assert!(lab.net.storage.quote(recover_terms).is_ok());
        assert!(advance(&mut lab, Accept).is_err());
        advance(&mut lab, Inspect).unwrap();
        if dispute {
            advance(&mut lab, Dispute).unwrap();
            assert!(advance(&mut lab, Accept).is_err());
            assert_eq!(lab.net.storage.orders[0].phase, Phase::Disputed);
            assert_eq!(lab.net.storage.totals().held, 8 * RATE);
            recover(&mut lab, "during-dispute");
            assert_eq!(lab.net.storage.orders[0].local_copy(), Some(1));
        }
        assert_eq!(before, lab.net.balance());
        confirm(&mut lab, recover_terms, "before-expiry").unwrap();
        advance(&mut lab, Read).unwrap();
        advance(&mut lab, if dispute { Collect } else { Accept }).unwrap();
        let o = &lab.net.storage.orders[0];
        assert_eq!(o.attempts.last().unwrap().outcome, Outcome::Expired);
        assert_eq!(o.checks.len(), 1);
        assert_eq!(o.checks[0].disputed, dispute);
        assert_eq!(o.earnings(), [RATE, RATE]);
        assert_eq!(o.returned, 6 * RATE);
        assert_eq!(lab.net.balance().available - before.available, 6 * RATE);
        assert!(lab.net.storage.quote(recover_terms).is_err());
        for event in [Read, Collect, Accept, Inspect, Full { replica: 1 }] {
            assert!(advance(&mut lab, event).is_err());
        }
    }
}

#[test]
fn one_hundred_file_orders_share_one_balance_and_stop_before_the_next_reserve() {
    let mut lab = Lab::open(None).unwrap();
    let before = lab.net.balance();
    for i in 1..=100 {
        confirm(
            &mut lab,
            Terms::Place { intervals: 1 },
            &format!("order-{i}"),
        )
        .unwrap();
    }
    let full = lab.net.balance();
    assert_eq!(before.available - full.available, 200 * RATE);
    assert!(confirm(&mut lab, Terms::Place { intervals: 1 }, "order-101").is_err());
    assert_eq!(lab.net.storage.orders.len(), 100);
    assert_eq!(lab.net.storage.epoch, 100);
    assert_eq!(lab.net.balance(), full);
    assert_eq!(lab.net.storage.totals().held, 200 * RATE);
    lab.net.audit().unwrap();
}

#[test]
#[ignore = "T15 storage load, 1000 commands with duplicates plus replay"]
fn a_thousand_inputs_against_both_keepers_replay_without_a_second_credit() {
    let mut lab = Lab::open(None).unwrap();
    let before = lab.net.balance();
    let mut actions = 0;
    let start = std::time::Instant::now();
    // 8 × 121 + 1 × 31 + one last check. Each command is delivered twice.
    for order in 1..=9 {
        let intervals = if order < 9 { MAX_INTERVALS } else { 16 };
        confirm(
            &mut lab,
            Terms::Place { intervals },
            &format!("hold-{order}"),
        )
        .unwrap();
        actions += 1;
        for _ in 0..intervals {
            for event in [EventAction::Inspect, EventAction::Accept] {
                let key = format!("event-{actions}");
                command(
                    &mut lab,
                    Role::Simulator,
                    Edit::StorageTime { order, event },
                    &key,
                )
                .unwrap();
                actions += 1;
                if actions == 1000 {
                    break;
                }
            }
        }
    }
    let run_time = start.elapsed();
    assert_eq!(actions, 1000);
    assert_eq!(lab.net.storage.epoch, 1000);
    let replay = std::time::Instant::now();
    let reconstructed = lab.record(lab.run()).unwrap().restore().unwrap();
    let replay_time = replay.elapsed();
    assert_eq!(lab.net.storage.view(true), reconstructed.storage.view(true));
    assert_eq!(lab.net.balance(), reconstructed.balance());
    assert_eq!(before.available - lab.net.balance().available, 992 * RATE);
    assert_eq!(lab.net.storage.totals().paid, 990 * RATE);
    assert_eq!(lab.net.storage.totals().held, 2 * RATE);
    println!(
        "1000 inputs, 1000 duplicates, 495 settlements. Run {run_time:?}. Replay {replay_time:?}."
    );
}
