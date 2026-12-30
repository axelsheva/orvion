use orvion_simulator::{Action, Phase, Simulation};

#[test]
fn web_draft_needs_a_separate_wallet_approval() {
    let mut sim = Simulation::new();
    assert_eq!(sim.phase(), Phase::Idle);
    let initial = sim.balance();
    assert_eq!(initial.available, 248_800_000);
    sim.apply(Action::Create).unwrap();
    assert_eq!(sim.phase(), Phase::Approval);
    assert_eq!(sim.balance(), initial);
    assert!(sim.apply(Action::Start).is_err());
    sim.apply(Action::Approve).unwrap();
    assert_eq!(sim.phase(), Phase::Funded);
    assert_eq!(sim.balance().reserved, 21_000_000);
    assert_eq!(sim.balance().available, 227_800_000);
    assert!(sim.apply(Action::Approve).is_err());
    assert_eq!(sim.balance().reserved, 21_000_000);
}
fn funded() -> Simulation {
    let mut sim = Simulation::new();
    sim.apply(Action::Create).unwrap();
    sim.apply(Action::Approve).unwrap();
    sim
}

fn checkpoint() -> Simulation {
    let mut sim = funded();
    sim.apply(Action::Start).unwrap();
    assert_eq!(sim.frames().len(), 100);
    assert!(sim.apply(Action::Settle).is_err());
    for _ in 0..6 {
        sim.apply(Action::Tick).unwrap();
    }
    assert_eq!(sim.phase(), Phase::Checkpoint);
    assert_eq!(sim.counts().submitted, 66);
    sim
}

#[test]
fn two_nodes_deliver_distinct_results_and_the_contract_pays_once() {
    let mut sim = checkpoint();
    sim.apply(Action::Continue).unwrap();
    for _ in 0..4 {
        sim.apply(Action::Tick).unwrap();
    }
    assert_eq!(sim.phase(), Phase::Review);
    assert_eq!(sim.counts().submitted, 100);
    assert_eq!(sim.counts().accepted, 0);
    assert!(sim.apply(Action::Settle).is_err());
    sim.apply(Action::Verify).unwrap();
    assert_eq!(sim.counts().accepted, 100);
    assert_eq!(sim.counts().paid, 0);
    sim.apply(Action::Settle).unwrap();
    assert_eq!(sim.phase(), Phase::Paid);
    assert_eq!(sim.counts().paid, 100);
    let ids: std::collections::HashSet<_> = sim.frames().iter().map(|f| f.number).collect();
    assert_eq!(ids.len(), 100);
    assert_eq!(sim.payouts(), [7_500_000, 7_500_000]);
    assert_eq!(sim.balance().returned, 6_000_000);
    assert_eq!(sim.balance().reserved, 0);
    assert_eq!(sim.balance().available, 233_800_000);
    assert!(sim.apply(Action::Settle).is_err());
    assert_eq!(sim.payouts(), [7_500_000, 7_500_000]);
}
fn recovered() -> Simulation {
    use orvion_simulator::{Node, Status};
    let mut sim = checkpoint();
    sim.apply(Action::Disconnect).unwrap();
    assert_eq!(sim.phase(), Phase::Offline);
    assert_eq!(sim.frames()[36].node, Some(Node::Atlas));
    assert!(sim.apply(Action::Late).is_err());
    sim.apply(Action::Reassign).unwrap();
    assert_eq!(sim.frames()[35].attempt, 1);
    assert_eq!(sim.frames()[35].status, Status::Submitted);
    assert_eq!(sim.frames()[36].node, Some(Node::Vega));
    assert_eq!(sim.frames()[36].attempt, 2);
    assert_eq!(sim.frames().iter().filter(|f| f.attempt == 2).count(), 14);
    sim.apply(Action::Late).unwrap();
    assert!(sim.apply(Action::Late).is_err());
    assert_eq!(sim.counts().submitted, 66);
    assert_eq!(sim.frames()[36].status, Status::Leased);
    assert_eq!(sim.frames()[36].node, Some(Node::Vega));
    for _ in 0..7 {
        sim.apply(Action::Tick).unwrap();
    }
    assert_eq!(sim.phase(), Phase::Review);
    sim.apply(Action::Verify).unwrap();
    sim
}

#[test]
fn expired_lease_cannot_replace_or_charge_for_frame_37() {
    let mut sim = recovered();
    sim.apply(Action::Settle).unwrap();
    assert_eq!(sim.payouts(), [5_400_000, 9_600_000]);
    assert_eq!(sim.counts().paid, 100);
    assert_eq!(sim.balance().returned, 6_000_000);
    assert_eq!(sim.balance().reserved, 0);
    assert_eq!(sim.frames()[36].attempt, 2);
    assert!(sim.apply(Action::Late).is_err());
    assert_eq!(sim.payouts(), [5_400_000, 9_600_000]);
    assert_eq!(
        sim.events()
            .iter()
            .filter(|e| e.action == Action::Late)
            .count(),
        1
    );
}
#[test]
fn disputed_frame_is_the_only_held_payment_and_download_is_independent() {
    let mut sim = recovered();
    sim.apply(Action::Collect).unwrap();
    assert_eq!(sim.counts().downloaded, 100);
    assert_eq!(sim.counts().paid, 0);
    sim.apply(Action::Dispute).unwrap();
    assert_eq!(sim.counts().accepted, 99);
    assert!(sim.apply(Action::Dispute).is_err());
    sim.apply(Action::Settle).unwrap();
    assert_eq!(sim.counts().paid, 99);
    assert_eq!(sim.balance().reserved, 150_000);
    assert_eq!(sim.balance().returned, 6_000_000);
    assert_eq!(sim.payouts(), [5_400_000, 9_450_000]);
    assert!(sim.apply(Action::Settle).is_err());
    sim.apply(Action::Resolve).unwrap();
    assert_eq!(sim.counts().paid, 100);
    assert_eq!(sim.balance().reserved, 0);
    assert_eq!(sim.payouts(), [5_400_000, 9_600_000]);
    assert!(sim.apply(Action::Resolve).is_err());
    assert!(sim.apply(Action::Dispute).is_err());
    let mut paid_first = recovered();
    paid_first.apply(Action::Settle).unwrap();
    assert_eq!(paid_first.counts().downloaded, 0);
    paid_first.apply(Action::Collect).unwrap();
    assert_eq!(paid_first.counts().downloaded, 100);
    assert_eq!(paid_first.phase(), Phase::Paid);
}

#[test]
fn decline_and_early_cancellation_leave_no_debt() {
    let mut sim = Simulation::new();
    assert!(sim.apply(Action::Collect).is_err());
    sim.apply(Action::Create).unwrap();
    sim.apply(Action::Decline).unwrap();
    assert_eq!(sim.phase(), Phase::Declined);
    assert_eq!(sim.balance().available, 248_800_000);
    assert!(sim.apply(Action::Approve).is_err());
    let mut sim = funded();
    sim.apply(Action::Cancel).unwrap();
    assert_eq!(sim.phase(), Phase::Cancelled);
    assert_eq!(sim.balance().available, 248_800_000);
    assert_eq!(sim.balance().returned, 21_000_000);
    assert_eq!(sim.balance().reserved, 0);
    assert!(sim.apply(Action::Start).is_err());
}
#[test]
fn zip_has_100_distinct_mock_frames_and_only_one_frame_37() {
    use std::io::{Cursor, Read};
    assert!(funded().archive().is_err());
    let sim = recovered();
    let mut zip = zip::ZipArchive::new(Cursor::new(sim.archive().unwrap())).unwrap();
    assert_eq!(zip.len(), 100);
    let mut contents = std::collections::HashSet::new();
    for n in 1..=100 {
        let mut f = zip.by_name(&format!("B101/{n:04}.svg")).unwrap();
        let mut svg = String::new();
        f.read_to_string(&mut svg).unwrap();
        assert!(svg.starts_with("<svg"));
        assert!(svg.contains("ORVION / MOCK"));
        if n == 37 {
            assert!(svg.contains("Vega GPU / 2"));
        }
        assert_eq!(svg, sim.result_svg(n).unwrap());
        assert!(contents.insert(svg));
    }
    assert!(sim.result_svg(0).is_none());
    assert!(sim.result_svg(101).is_none());
}
#[test]
fn ledger_and_late_receipt_are_the_same_for_all_clients() {
    use orvion_simulator::{EntryKind, Node};
    let mut sim = recovered();
    let receipt = sim
        .events()
        .iter()
        .find_map(|e| e.rejection.as_ref())
        .unwrap();
    assert_eq!(
        (receipt.frame, receipt.node, receipt.attempt, receipt.reason),
        (37, Node::Atlas, 1, "LEASE_EXPIRED")
    );
    sim.apply(Action::Dispute).unwrap();
    sim.apply(Action::Settle).unwrap();
    sim.apply(Action::Resolve).unwrap();
    let rows = sim
        .ledger()
        .iter()
        .map(|e| (e.kind, e.amount, e.frames))
        .collect::<Vec<_>>();
    assert_eq!(
        rows,
        vec![
            (EntryKind::Reserve, 21_000_000, 100),
            (EntryKind::Payout, 14_850_000, 99),
            (EntryKind::Refund, 6_000_000, 0),
            (EntryKind::Resolution, 150_000, 1)
        ]
    );
    assert_eq!(sim.ledger()[1].credits, [5_400_000, 9_450_000]);
    assert_eq!(sim.ledger()[3].credits, [0, 150_000]);
}
