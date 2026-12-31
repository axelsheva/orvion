//! orvion-w5d: market probes are model checks only.
use orvion_simulator::network::*;

fn plan(count: u32, frames: u32) -> Plan {
    Plan {
        nodes: count,
        orders: 1,
        frames,
        customers: 1,
        support: 0,
        min_rate: 150_000,
        max_rate: 150_000,
        review_pct: 100,
        market: Some(Box::new(Market::plain())),
        ..Plan::preset(Scenario::Normal)
    }
}

#[test]
fn ordered_bids_and_expected_price_match_mk03() {
    let terms = Terms {
        check: 20_000,
        panel: 10_000,
        delay: 20_000,
        fee: 0,
        strategy: Strategy::Value,
    };
    for (price, ok, fails, num, den) in [
        (15, 98, 0, 1688, 99),
        (14, 0, 0, 21, 1),
        (12, 10, 30, 309, 11),
    ] {
        let score = terms.score(price * 10_000, ok, fails);
        assert_eq!(score.num * den, num * 10_000 * score.den);
    }
    let mut net = Experiment::new(Plan {
        orders: 0,
        ..plan(6, 1)
    })
    .unwrap();
    for (n, (rate, ok, failed)) in net.nodes.iter_mut().zip([
        (15, 98, 0),
        (14, 0, 0),
        (12, 10, 30),
        (13, 50, 0),
        (21, 50, 0),
        (10, 50, 0),
    ]) {
        n.machine.rate = rate * 10_000;
        n.history.ok = ok;
        n.history.failures = failed;
    }
    net.nodes[3].machine.seconds = 102;
    let mut d = draft(1, &terms);
    d.lease = 100;
    let mut bids = net.quotes(&d, &terms);
    assert_eq!(bids[3].reason, Some(Reason::Term));
    assert_eq!(bids[4].reason, Some(Reason::Price));
    assert_eq!(
        net.nodes[5].rejection(&d, d.limit, &[], false, true),
        Some(Reason::Mode)
    );
    bids.pop();
    assert_eq!(winner(&bids, Strategy::Value), Some(1));
    assert_eq!(winner(&bids, Strategy::Price), Some(3));
}

fn draft(count: u32, terms: &Terms) -> Draft {
    Draft {
        title: "Свет".into(),
        customer: 1,
        count,
        resolution: 1080,
        vram: 8,
        limit: 200_000,
        budget: (200_000 + terms.overhead()) * u64::from(count),
        deadline: 180,
        lease: 12,
        review_pct: 100,
    }
}

#[test]
fn compare_all_169_price_pairs() {
    let mut totals = [0u32; 3];
    for x in 10..=22 {
        for y in 10..=22 {
            let mut paid = [0; 3];
            for (idx, strategy) in [Strategy::Queue, Strategy::Price, Strategy::Value]
                .into_iter()
                .enumerate()
            {
                let mut n = Experiment::new(Plan {
                    orders: 0,
                    ..plan(2, 1)
                })
                .unwrap();
                for (node, price) in n.nodes.iter_mut().zip([x, y]) {
                    node.machine.rate = price * 10000
                }
                let terms = Terms {
                    strategy,
                    ..Terms::free()
                };
                n.edit(Edit::Buy {
                    draft: draft(1, &terms),
                    terms,
                })
                .unwrap();
                n.edit(Edit::Approve { job: 1 }).unwrap();
                n.advance(220).unwrap();
                n.audit().unwrap();
                paid[idx] = n.balance().paid;
                assert_eq!(n.balance().reserved, 0);
                assert_eq!(n.balance().returned + paid[idx], 200_000);
            }
            assert_eq!(paid[1], paid[2]);
            assert_eq!(paid[1], if x.min(y) > 20 { 0 } else { x.min(y) * 10_000 });
            totals[if paid[0] == 0 {
                2
            } else if paid[0] == paid[1] {
                1
            } else {
                0
            }] += 1;
        }
    }
    assert_eq!(totals, [55, 110, 4]);
}

fn terms() -> Terms {
    Terms {
        strategy: Strategy::Price,
        ..Market::demo().terms
    }
}

fn purchase(count: u32, frames: u32) -> Experiment {
    let mut net = Experiment::new(Plan {
        orders: 0,
        duplicates: 100,
        ..plan(count, frames)
    })
    .unwrap();
    let terms = terms();
    net.edit(Edit::Buy {
        draft: draft(frames, &terms),
        terms,
    })
    .unwrap();
    net.edit(Edit::Approve { job: 1 }).unwrap();
    net
}

#[test]
fn rule_or_timeout_retries_once_and_preserves_each_share() {
    for ruling in [Ruling::Accept, Ruling::Reject, Ruling::Timeout] {
        let mut net = purchase(4, 1);
        net.advance(6).unwrap();
        let case = net.cases[0].clone();
        let unique = std::collections::BTreeSet::from([
            case.reviewer,
            case.panel[0],
            case.panel[1],
            case.panel[2],
            case.node,
        ]);
        assert_eq!(unique.len(), 5);
        net.edit(Edit::Challenge { id: 1 }).unwrap();
        assert!(net.edit(Edit::Challenge { id: 1 }).is_err());
        let held = case.rate + terms().fee + terms().panel;
        assert_eq!(net.balance().reserved, held);
        net.edit(Edit::Rule { id: 1, ruling }).unwrap();
        assert!(net.edit(Edit::Rule { id: 1, ruling }).is_err());
        net.advance(200).unwrap();
        net.audit().unwrap();
        let o = &net.orders[0];
        assert_eq!(
            o.costs.panels,
            if ruling == Ruling::Timeout {
                0
            } else {
                terms().panel
            }
        );
        assert_eq!(o.costs.checks, terms().check);
        assert_eq!(o.reserved, 0);
        // A smaller reserve after the objection can no longer pay an equal bid plus a second check.
        assert_eq!(o.paid, u32::from(ruling == Ruling::Accept));
        assert_eq!(net.stats.duplicates, 1);
        assert_eq!(o.spent + o.costs.total() + o.returned, o.draft.budget);
        assert_eq!(
            net.nodes[case.node as usize - 1].history.invalid,
            u32::from(ruling == Ruling::Reject)
        );
        assert_eq!(o.costs.fees, u64::from(o.paid) * terms().fee);
    }
}

#[test]
fn challenge_then_cancel_or_close_has_one_final_settlement() {
    for ruling in [Ruling::Accept, Ruling::Reject, Ruling::Timeout] {
        for cancel in [false, true] {
            let mut net = purchase(2, 12);
            net.advance(6).unwrap();
            net.edit(Edit::Challenge { id: 1 }).unwrap();
            if cancel {
                net.edit(Edit::Cancel { job: 1 }).unwrap();
            }
            net.edit(Edit::Rule { id: 1, ruling }).unwrap();
            net.advance(500).unwrap();
            net.audit().unwrap();
            assert_eq!(net.balance().reserved, 0);
            let o = &net.orders[0];
            if !cancel {
                assert_eq!(o.paid, 12);
                if ruling != Ruling::Accept {
                    assert_eq!(o.frames[net.cases[0].frame as usize - 1].attempt, 2);
                }
            } else {
                assert_eq!(o.state, Stage::Cancelled);
            }
            assert_eq!(
                net.events
                    .iter()
                    .filter(|e| e.kind == Change::Payment)
                    .count(),
                o.paid as usize
            );
        }
    }
}

#[test]
fn outages_are_distinct_from_three_unanimous_mismatches() {
    let mut net = purchase(5, 50);
    let node = net.orders[0].frames[0].node;
    net.edit(Edit::Toggle {
        node,
        enabled: false,
    })
    .unwrap();
    net.advance(13).unwrap();
    assert_eq!(net.nodes[node as usize - 1].lost, 1);
    assert!(!net.nodes[node as usize - 1].history.restricted);
    assert_eq!(net.nodes[node as usize - 1].history.invalid, 0);
    assert!(net.edit(Edit::Appeal { node }).is_err());
    let mut machine = net.nodes[node as usize - 1].machine.clone();
    machine.profile = Profile::Invalid;
    net.edit(Edit::Update { node, machine }).unwrap();
    net.edit(Edit::Toggle {
        node,
        enabled: true,
    })
    .unwrap();
    net.advance(200).unwrap();
    net.audit().unwrap();
    assert_eq!(net.nodes[node as usize - 1].history.invalid, 3);
    assert!(net.nodes[node as usize - 1].history.restricted);
    assert!(
        net.edit(Edit::ResolveAppeal { node, accept: true })
            .is_err()
    );
    net.edit(Edit::Appeal { node }).unwrap();
    let mut denied = net.clone();
    denied
        .edit(Edit::ResolveAppeal {
            node,
            accept: false,
        })
        .unwrap();
    assert!(denied.nodes[node as usize - 1].history.restricted);
    net.edit(Edit::ResolveAppeal { node, accept: true })
        .unwrap();
    assert!(!net.nodes[node as usize - 1].history.restricted);
    assert_eq!(net.balance(), denied.balance());
}

#[test]
fn novice_progresses_without_bypassing_slots() {
    let mut config = plan(5, 20);
    config.market.as_mut().unwrap().novices = 100;
    config.review_pct = 0;
    let mut net = Experiment::new(config).unwrap();
    assert_eq!(net.orders[0].leased, 2);
    net.advance(6).unwrap();
    assert_eq!(net.orders[0].leased, 0);
    assert_eq!(net.orders[0].checking, 2);
    net.advance(200).unwrap();
    net.audit().unwrap();
    assert_eq!(net.stats.checked, 20);
    assert!(
        net.nodes
            .iter()
            .any(|n| n.history.ok == 10 && n.history.sample_pct() == 50)
    );
    let mut d = draft(1, &terms());
    d.limit = UNIT + 1;
    let bids = net.quotes(&d, &terms());
    assert!(bids.iter().any(|b| b.reason == Some(Reason::History)));
    assert!(bids.iter().any(|b| b.reason.is_none()));
}

#[test]
fn tie_and_frozen_bid_survive_update_and_replay() {
    let p = plan(3, 1);
    let net = Experiment::new(p.clone()).unwrap();
    let node = net.orders[0].frames[0].node;
    let mut machine = net.nodes[node as usize - 1].machine.clone();
    machine.rate = 1;
    let record = Record {
        id: 7,
        parent: None,
        plan: p,
        time: net.nodes[node as usize - 1].active.unwrap().due + 6,
        edits: vec![Input {
            time: 1,
            edit: Edit::Update { node, machine },
        }],
    };
    let view = record.auction(1, 1, 1).unwrap().auction;
    assert_eq!(view.winner, Some(node));
    assert_eq!(winner(&view.bids, view.terms.strategy), Some(node));
    assert!(view.bids.iter().all(|b| b.rate == 150_000));
    let restored = record.restore().unwrap();
    assert_eq!(restored.nodes[node as usize - 1].machine.rate, 1);
    assert_eq!(restored.balance().paid, 150_000);
    assert_eq!(restored.prices.back().unwrap().min, 1);
    assert!(record.auction(1, 1, 2).is_err());
}

#[test]
fn demo_has_visible_bids_and_cases() {
    let net = Lab::open(None).unwrap().net;
    let active = net.cases.iter().filter(|c| c.resolved.is_none()).count();
    let disputes = net
        .cases
        .iter()
        .filter(|c| c.resolved.is_none() && c.disputed)
        .count();
    println!(
        "demo {:?}, pending {active} disputes {disputes}, prices {:?}",
        net.stats,
        net.prices.back()
    );
    assert!(active > 0 && disputes > 0);
}

#[test]
fn classic_result_cannot_unlock_a_later_market_review() {
    // The classic mode lets the same machine start the next frame before its old check returns.
    let mut net = Experiment::new(Plan {
        orders: 0,
        market: None,
        ..plan(1, 1)
    })
    .unwrap();
    net.nodes[0].machine.seconds = 1;
    net.edit(Edit::Create {
        draft: draft(1, &Terms::free()),
    })
    .unwrap();
    net.edit(Edit::Approve { job: 1 }).unwrap();
    net.edit(Edit::Buy {
        draft: draft(2, &terms()),
        terms: terms(),
    })
    .unwrap();
    net.edit(Edit::Approve { job: 2 }).unwrap();
    net.advance(2).unwrap();
    assert!(net.nodes[0].reviewing);
    assert!(net.nodes[0].active.is_none());
    net.advance(1).unwrap();
    assert_eq!(net.orders[0].state, Stage::Paid);
    assert!(net.nodes[0].reviewing);
    let d = draft(1, &terms());
    assert_eq!(net.quotes(&d, &terms())[0].reason, Some(Reason::Busy));
    net.advance(30).unwrap();
    assert_eq!(net.stats.paid, 3);
    net.audit().unwrap();
}

#[test]
fn unfunded_market_order_keeps_the_classic_queue() {
    // If the first bidder only fits job 2, classic assigns it before the other bidders.
    // The alternate scheduler would give job 1 to bidder 2 and job 2 to bidder 1 first.
    let mut net = Experiment::new(Plan {
        orders: 0,
        market: None,
        ..plan(3, 1)
    })
    .unwrap();
    for (i, node) in net.nodes.iter_mut().enumerate() {
        node.machine.vram = if i == 0 { 8 } else { 16 };
        node.interrupted = true;
    }
    for job in 1..=2 {
        let mut d = draft(2, &Terms::free());
        if job == 1 {
            d.vram = 16;
        }
        net.edit(Edit::Create { draft: d }).unwrap();
        net.edit(Edit::Approve { job }).unwrap();
    }
    net.edit(Edit::Buy {
        draft: draft(1, &terms()),
        terms: terms(),
    })
    .unwrap();
    net.edit(Edit::Decline { job: 3 }).unwrap();
    for n in &mut net.nodes {
        n.interrupted = false;
    }
    net.advance(1).unwrap();
    assert_eq!(
        net.events
            .iter()
            .filter(|e| e.kind == Change::Lease)
            .map(|e| (e.node, e.job))
            .collect::<Vec<_>>(),
        [(1, 2), (2, 1), (3, 2)]
    );
    net.advance(60).unwrap();
    net.audit().unwrap();
}

#[test]
fn tied_prices_and_histories_use_the_same_seed_after_restart() {
    let mut p = plan(6, 1);
    let m = p.market.as_mut().unwrap();
    m.novices = 100;
    m.terms = Market::demo().terms;
    let r = Record {
        id: 1,
        parent: None,
        plan: p,
        time: 0,
        edits: vec![],
    };
    let a = r.auction(1, 1, 1).unwrap().auction;
    let tie = a.bids.iter().min_by_key(|b| (b.tie, b.node)).unwrap().node;
    assert!(
        a.bids
            .iter()
            .all(|b| b.reason.is_none() && b.ok == 0 && b.failures == 0)
    );
    assert_eq!(a.winner, Some(tie));
    let mut reverse = a.bids;
    reverse.reverse();
    assert_eq!(winner(&reverse, Strategy::Value), Some(tie));
    assert_eq!(winner(&reverse, Strategy::Price), Some(tie));
    assert_eq!(winner(&reverse, Strategy::Queue), Some(1));
    assert_eq!(r.restore().unwrap().orders[0].frames[0].node, tie);
}

#[test]
fn never_leased_frame_reports_the_bids_at_close_even_after_a_price_cut() {
    let p = Plan::preset(Scenario::Budget);
    let mut m = Experiment::new(p.clone()).unwrap().nodes[0].machine.clone();
    let old = m.rate;
    m.rate = 1;
    let r = Record {
        id: 1,
        parent: None,
        time: p.deadline,
        plan: p,
        edits: vec![Input {
            time: 45,
            edit: Edit::Update {
                node: 1,
                machine: m,
            },
        }],
    };
    let a = r.auction(1, 1, 0).unwrap();
    assert_eq!(a.status, Status::Refunded);
    assert_eq!(a.attempts, 0);
    assert_eq!(a.auction.attempt, 0);
    assert_eq!(a.auction.time, 45);
    assert_eq!(a.auction.winner, None);
    assert_eq!(a.auction.bids[0].rate, old);
    assert!(
        a.auction
            .bids
            .iter()
            .all(|b| b.reason == Some(Reason::Price))
    );
    assert!(r.auction(1, 1, 1).is_err());
    assert!(r.auction(1, 0, 0).is_err());
}

#[test]
fn queued_frame_distinguishes_busy_offers_from_excluded_or_overpriced_retries() {
    for novices in [0, 100] {
        let mut p = plan(1, 2);
        p.orders = 0;
        p.market.as_mut().unwrap().novices = novices;
        let mut lab = Lab::open(None).unwrap();
        lab.submit(lab.command(
            Role::Simulator,
            Action::Run {
                plan: p,
                play: false,
            },
            "empty",
        ))
        .unwrap();
        let mut m = lab.net.nodes[0].machine.clone();
        m.profile = Profile::Invalid;
        lab.net
            .edit(Edit::Update {
                node: 1,
                machine: m,
            })
            .unwrap();
        lab.net
            .edit(Edit::Buy {
                draft: draft(2, &terms()),
                terms: terms(),
            })
            .unwrap();
        lab.net.edit(Edit::Approve { job: 1 }).unwrap();
        assert_eq!(lab.snapshot()["offerGaps"], serde_json::json!([]));
        lab.net.advance(18).unwrap();
        let gaps = lab.snapshot()["offerGaps"].clone();
        assert_eq!(gaps, serde_json::json!([{"job":1,"frame":1}]));
        lab.net.advance(200).unwrap();
        lab.net.audit().unwrap();
        assert_eq!(lab.snapshot()["offerGaps"], serde_json::json!([]));
    }
}
