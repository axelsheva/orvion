//! Independent journal accounting. Cases include non-completion at the deadline.
use orvion_simulator::network::*;
use std::collections::{BTreeMap, BTreeSet};

fn verify(net: &Experiment) {
    let seed = net.plan.seed;
    let mut leases = BTreeMap::new();
    let mut credits = BTreeSet::new();
    let mut balances = vec![0; net.orders.len() + 1];
    let mut total = 0u64;
    for e in &net.events {
        let key = (e.job, e.frame);
        let reserve = &mut balances[e.job as usize];
        match e.kind {
            Change::Reserve => *reserve += e.amount,
            Change::Lease => {
                assert_eq!(net.nodes[e.node as usize - 1].machine.kind, Kind::Compute);
                leases.insert(key, (e.node, e.attempt, e.amount));
            }
            Change::Payment => {
                assert_eq!(
                    leases.get(&key),
                    Some(&(e.node, e.attempt, e.amount)),
                    "seed {seed}"
                );
                assert!(credits.insert(key), "double payment, seed {seed}");
                *reserve = reserve
                    .checked_sub(e.amount)
                    .expect("payment exceeds reserve");
                total += e.amount;
            }
            Change::Closed | Change::Refund => {
                *reserve = reserve
                    .checked_sub(e.amount)
                    .expect("return exceeds reserve")
            }
            Change::Finished => assert_eq!(*reserve, 0, "seed {seed}"),
            Change::Late | Change::Duplicate | Change::Invalid => assert_eq!(e.amount, 0),
            _ => {}
        }
    }
    assert_eq!(total, net.balance().paid);
    assert_eq!(credits.len(), net.stats.paid as usize);
    assert!(balances.iter().all(|&r| r == 0), "seed {seed}");
    net.audit().unwrap();
}

#[test]
fn one_thousand_seeded_mixed_loads_replay_after_an_edit() {
    let scenarios = catalog();
    let (mut events, mut paid, mut verified) = (0, 0, 0);
    for seed in 0..1000 {
        let mut plan = scenarios[seed as usize % scenarios.len()].clone();
        plan.seed = seed;
        plan.frames = 1 + (seed * 101 % 80);
        plan.orders = 1 + seed % 5;
        plan.nodes = 2 + seed % 17;
        plan.deadline = 55 + seed % 90;
        plan.lease = 3 + seed % 11;
        plan.review_pct = seed % 101;
        plan.duplicates = seed % 31;
        let mut net = Experiment::new(plan.clone()).unwrap();
        let time = seed % 7;
        net.advance(time).unwrap();
        let mut machine = net.nodes[0].machine.clone();
        machine.profile = match seed % 6 {
            0 => Profile::Slow,
            1 => Profile::Invalid,
            2 => Profile::Limited,
            3 => Profile::Unstable,
            4 => Profile::Periodic,
            _ => Profile::Reliable,
        };
        let edit = Edit::Update { node: 1, machine };
        let at = net.time;
        net.edit(edit.clone()).unwrap();
        net.advance(300).unwrap();
        assert!(net.complete(), "seed {seed}");
        verify(&net);
        let record = Record {
            id: 1,
            parent: None,
            plan,
            time: net.time,
            edits: vec![Input { time: at, edit }],
        };
        let replay = record.restore().unwrap();
        assert_eq!(net.balance(), replay.balance(), "seed {seed}");
        assert_eq!(net.events, replay.events, "seed {seed}");
        events += net.events.len();
        paid += net.stats.paid;
        verified += 1;
    }
    println!("{verified} runs, {events} events, {paid} paid, no duplicate credit");
}
