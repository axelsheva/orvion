//! ORV-09 and ORV-12. Check every debit using the journal without calling the scheduler.
use orvion_simulator::network::*;
use std::collections::{BTreeMap, BTreeSet};

fn check(net: &Experiment) {
    let mut balances = vec![0; net.orders.len() + 1];
    let mut credited = BTreeSet::new();
    let mut charges = BTreeSet::new();
    let mut attempts = BTreeMap::new();
    let (mut payments, mut expenses, mut returns) = (0, 0, 0);
    for e in &net.events {
        let key = (e.job, e.frame);
        let r = &mut balances[e.job as usize];
        let mut debit = 0;
        match e.kind {
            Change::Reserve => *r += e.amount,
            Change::Lease => {
                assert!(!credited.contains(&key));
                attempts.insert(key, (e.attempt, e.node, e.amount));
            }
            Change::Payment => {
                assert_eq!(attempts[&key], (e.attempt, e.node, e.amount));
                assert!(
                    credited.insert(key),
                    "double credit on seed {}",
                    net.plan.seed
                );
                payments += e.amount;
                debit = e.amount;
            }
            Change::CheckFee | Change::Commission | Change::PanelFee => {
                let (attempt, node, _) = attempts[&key];
                assert_eq!((e.attempt, e.node), (attempt, node));
                let t = net.orders[e.job as usize - 1].terms.unwrap();
                let (line, expected) = match e.kind {
                    Change::CheckFee => (0, t.check),
                    Change::Commission => (1, t.fee),
                    _ => (2, t.panel),
                };
                assert!(
                    charges.insert((key, attempt, line)),
                    "duplicate debit on seed {}",
                    net.plan.seed
                );
                assert_eq!(e.amount, expected);
                expenses += e.amount;
                debit = e.amount;
            }
            Change::Closed | Change::Refund => {
                returns += e.amount;
                debit = e.amount;
            }
            Change::Duplicate
            | Change::Expired
            | Change::Invalid
            | Change::Late
            | Change::Timeout => assert_eq!(e.amount, 0),
            Change::Finished => assert_eq!(*r, 0),
            _ => {}
        }
        assert!(
            debit <= *r,
            "overdraft on seed {}, event {}",
            net.plan.seed,
            e.id
        );
        *r -= debit;
    }
    let b = net.balance();
    assert!(balances.iter().all(|&v| v == 0));
    assert_eq!(
        (payments, expenses, returns),
        (b.paid, b.charges, b.returned)
    );
    assert_eq!(b.available + payments + expenses, b.initial);
    for c in &net.cases {
        assert!(c.resolved.is_some());
        assert_eq!(c.costs.fees > 0, c.ruling == Some(Ruling::Accept));
        assert_eq!(
            c.costs.panels > 0,
            c.disputed && c.ruling != Some(Ruling::Timeout)
        );
        assert_ne!(c.reviewer, c.node);
        assert!(!c.panel.contains(&c.reviewer) && !c.panel.contains(&c.node));
    }
}

#[test]
fn mixed_pricing_outages_and_manual_decisions_reconcile_and_replay() {
    replay_rules(&[Strategy::Queue, Strategy::Price, Strategy::Value]);
}

#[test]
fn experimental_rules_match_the_access_and_payment_journals() {
    replay_rules(&[Strategy::Adaptive, Strategy::Entry]);
}

fn replay_rules(rules: &[Strategy]) {
    let mut totals = (0, 0, 0, 0);
    for seed in 0..1000 {
        let mut p = Plan {
            seed,
            orders: 1 + seed % 4,
            nodes: 1 + seed % 16,
            support: 0,
            frames: 1 + seed % 39,
            deadline: 4 + seed % 90,
            lease: 3 + seed % 13,
            review_pct: seed % 101,
            fail_pct: seed % 45,
            duplicates: seed % 101,
            market: Some(Box::new(Market {
                terms: Terms {
                    strategy: rules[seed as usize % rules.len()],
                    check: u64::from(seed) * 71 + 1,
                    fee: 1000,
                    panel: 5000,
                    delay: 10000,
                },
                novices: seed % 101,
                unstable: seed % 30,
                invalid: seed % 27,
                high: Some(seed % 101),
            })),
            ..Plan::preset(Scenario::Normal)
        };
        if seed % 7 == 0 {
            p.scenario = Scenario::Dispute;
        }
        let mut net = Experiment::new(p.clone()).unwrap();
        let mut edits = vec![];
        for second in 0..130 {
            if net.complete() {
                break;
            }
            net.advance(1).unwrap();
            let case = net.cases.iter().find(|c| c.resolved.is_none());
            let next = match (second % 7, case) {
                (1, Some(c)) if !c.disputed => Some(Edit::Challenge { id: c.id }),
                (2, Some(c)) if c.disputed => Some(Edit::Rule {
                    id: c.id,
                    ruling: [Ruling::Accept, Ruling::Reject, Ruling::Timeout][seed as usize % 3],
                }),
                (3, _)
                    if seed % 5 == 0
                        && net.orders[0].state == Stage::Active
                        && net.orders[0].expires > net.time =>
                {
                    Some(Edit::Cancel { job: 1 })
                }
                (4, _) if second < 12 => Some(Edit::Update {
                    node: 1,
                    machine: Machine {
                        rate: 15000 + u64::from(seed),
                        ..net.nodes[0].machine.clone()
                    },
                }),
                _ => None,
            };
            if let Some(edit) = next {
                net.edit(edit.clone())
                    .unwrap_or_else(|e| panic!("seed {seed}, time {}, {edit:?}: {e}", net.time));
                edits.push(Input {
                    time: net.time,
                    edit,
                });
            }
            net.audit()
                .unwrap_or_else(|e| panic!("seed {seed}, time {}: {e}", net.time));
        }
        assert!(net.complete(), "seed {seed}");
        check(&net);
        let issued = net
            .events
            .iter()
            .filter(|e| e.kind == Change::Lease)
            .count() as u32;
        for n in &net.nodes {
            let a = &n.access;
            let own = |kind| {
                net.events
                    .iter()
                    .filter(move |e| e.node == n.id && e.kind == kind)
            };
            let point = |e: &Event| PointInTime {
                time: e.time,
                job: e.job,
                frame: e.frame,
                attempt: e.attempt,
                amount: e.amount,
            };
            assert_eq!(a.eligible + a.reasons.values().sum::<u32>(), issued);
            assert_eq!(a.eligible, a.lost + a.leases);
            assert_eq!(a.leases, own(Change::Lease).count() as u32);
            assert_eq!(a.first_lease, own(Change::Lease).next().map(point));
            assert_eq!(a.first_paid, own(Change::Payment).next().map(point));
            assert_eq!(a.tenth_paid, own(Change::Payment).nth(9).map(point));
            assert_eq!(
                n.earned,
                own(Change::Payment).map(|e| e.amount).sum::<u64>()
            );
        }
        let record = Record {
            id: 1,
            plan: p,
            time: net.time,
            edits,
            parent: None,
        };
        let restored = record.restore().unwrap();
        assert_eq!(restored.events, net.events, "seed {seed}");
        totals.0 += net.events.len();
        totals.1 += net.stats.paid;
        totals.2 += net.stats.disputes;
        totals.3 += net.stats.duplicates;
    }
    println!(
        "{rules:?} 1000 seeds: {} events, {} payments, {} disputes, {} duplicates",
        totals.0, totals.1, totals.2, totals.3
    );
}

#[test]
fn opening_a_legacy_file_does_not_rewrite_it_and_a_new_study_survives_reopen() {
    let path =
        std::env::temp_dir().join(format!("orvion-market-legacy-{}.json", std::process::id()));
    let old = serde_json::json!({"workspace":"legacy", "version":0,"revision":0,"format":2,"speed":1,
        "record":{"id":1,"parent":null,"plan":Plan::preset(Scenario::Normal),"edits":[],"time":18},
        "accepted":{},"previous":[]});
    let before = serde_json::to_vec_pretty(&old).unwrap();
    std::fs::write(&path, &before).unwrap();
    let mut lab = Lab::open(Some(path.clone())).unwrap();
    assert!(
        std::fs::read(&path).unwrap() == before,
        "reading the journal must not change its bytes"
    );
    let original = lab.net.events.clone();
    let start = lab.command(
        Role::Simulator,
        Action::Compare {
            spec: Box::new(studies().remove(0)),
            source: None,
        },
        "first",
    );
    let backup = path.with_extension("json.v2.bak");
    std::fs::write(&backup, b"unrelated backup").unwrap();
    assert!(lab.submit(start.clone()).is_err());
    assert_eq!(std::fs::read(&backup).unwrap(), b"unrelated backup");
    assert!(std::fs::read(&path).unwrap() == before);
    assert!(lab.results().is_empty());
    std::fs::remove_file(&backup).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(&path, &backup).unwrap();
        let refused = lab.submit(start.clone()).is_err();
        std::fs::remove_file(&backup).unwrap();
        assert!(
            refused,
            "renaming the current file would replace the backup target"
        );
        assert_eq!(std::fs::read(&path).unwrap(), before);
        assert!(lab.results().is_empty());
    }
    // A previous process can stop after it writes a complete backup.
    std::fs::copy(&path, &backup).unwrap();
    lab.submit(start.clone()).unwrap();
    assert!(std::fs::read(&backup).unwrap() == before);
    std::fs::remove_file(&backup).unwrap();
    drop(lab);
    let mut next = Lab::open(Some(path.clone())).unwrap();
    next.submit(start).unwrap();
    assert_eq!(next.net.events, original);
    assert_eq!(next.results().len(), 1);
    drop(next);
    std::fs::remove_file(path.with_extension("json.lock")).unwrap();
    std::fs::remove_file(path).unwrap();
}
