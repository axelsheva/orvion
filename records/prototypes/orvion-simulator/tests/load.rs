//! B101 mock stress test. This is not a network, BFT or throughput benchmark.
use orvion_simulator::{Action, COUNT, INITIAL, Phase, RATE, Simulation};

#[test]
fn a_thousand_runs_preserve_money_and_replay() {
    let mut steps = 0;
    for seed in 0..1_000_u64 {
        let mut sim = Simulation::new();
        let mut random = seed;
        for _ in 0..32 {
            random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
            let choose = random >> 63 != 0;
            use Action::*;
            let next = match sim.phase() {
                Phase::Idle => Create,
                Phase::Approval => Approve,
                Phase::Funded => Start,
                Phase::Rendering | Phase::Finishing => Tick,
                Phase::Checkpoint if choose => Continue,
                Phase::Checkpoint => Disconnect,
                Phase::Offline => Reassign,
                Phase::Reassigned => Late,
                Phase::Review => Verify,
                Phase::Accepted if choose && sim.counts().downloaded == 0 => Collect,
                Phase::Accepted if random & 2 != 0 => Dispute,
                Phase::Accepted | Phase::Disputed => Settle,
                Phase::Checking => Resolve,
                Phase::Paid => break,
                other => panic!("unexpected {other:?} seed={seed}"),
            };
            sim.apply(next)
                .unwrap_or_else(|err| panic!("{err} seed={seed} {next:?}"));
            steps += 1;
            let balance = sim.balance();
            let credited = sim.payouts().iter().sum::<u64>();
            assert_eq!(
                balance.available + balance.reserved + credited,
                INITIAL,
                "seed={seed}"
            );
            assert_eq!(credited, RATE * u64::from(sim.counts().paid), "seed={seed}");
            assert!(
                sim.counts().paid <= sim.counts().accepted
                    && sim.counts().accepted <= sim.counts().submitted
            );
            assert!(sim.counts().submitted <= COUNT);
            if next != Tick {
                let len = sim.events().len();
                assert!(sim.apply(next).is_err(), "duplicate {next:?} seed={seed}");
                assert_eq!(len, sim.events().len());
            }
        }
        assert_eq!(sim.counts().paid, COUNT, "seed={seed}");
        let mut replay = Simulation::new();
        for event in sim.events() {
            replay.apply(event.action).unwrap();
        }
        assert_eq!(
            serde_json::to_vec(&sim).unwrap(),
            serde_json::to_vec(&replay).unwrap(),
            "seed={seed}"
        );
    }
    println!("1000 B101 runs, {steps} transitions plus duplicate attempts and replay");
}
