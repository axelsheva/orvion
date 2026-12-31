use orvion_simulator::network::Role;
use orvion_simulator::network::admission::*;
use std::path::PathBuf;
fn sweep() -> Sweep {
    Sweep {
        spec: Spec {
            orders: 2,
            ..Spec::default()
        },
        rules: vec![Rule::J1, Rule::Hybrid],
        seeds: 17,
        axes: vec![Axis {
            parameter: Parameter::Slots,
            start: 5,
            end: 15,
            step: 5,
        }],
    }
}
fn cmd(r: &mut Runner, action: Instruction) -> Result<(), &'static str> {
    let revision = r.state().revision;
    r.control(Control {
        workspace: "test".into(),
        role: Role::Simulator,
        revision,
        action,
    })
}
#[test]
fn limits_checked_before_mutation() {
    let plan = sweep();
    assert_eq!(plan.variants().unwrap().len(), 6);
    let mut r = Runner::open(None, "test".into()).unwrap();
    for bad in [
        Sweep {
            seeds: 0,
            ..plan.clone()
        },
        Sweep {
            seeds: 10001,
            ..plan.clone()
        },
        Sweep {
            rules: vec![Rule::J1; 2],
            ..plan.clone()
        },
        Sweep {
            axes: vec![plan.axes[0]; 2],
            ..plan.clone()
        },
        Sweep {
            axes: vec![Axis {
                step: 0,
                ..plan.axes[0]
            }],
            ..plan.clone()
        },
        Sweep {
            axes: vec![Axis {
                end: u32::MAX,
                ..plan.axes[0]
            }],
            ..plan.clone()
        },
        Sweep {
            seeds: 10000,
            rules: Rule::ALL.to_vec(),
            ..plan.clone()
        },
    ] {
        assert!(cmd(&mut r, Instruction::Start { sweep: bad }).is_err());
    }
    assert_eq!(r.state().status, Phase::Idle);
    assert!(
        r.control(Control {
            role: Role::Web,
            workspace: "test".into(),
            revision: 0,
            action: Instruction::Start {
                sweep: plan.clone()
            }
        })
        .is_err()
    );
    cmd(
        &mut r,
        Instruction::Start {
            sweep: plan.clone(),
        },
    )
    .unwrap();
    assert!(cmd(&mut r, Instruction::Start { sweep: plan }).is_err());
    let stale = r.next().unwrap().compute();
    cmd(&mut r, Instruction::Pause).unwrap();
    cmd(&mut r, Instruction::Resume).unwrap();
    r.accept(stale).unwrap();
    assert!(r.state().rows.is_empty());
    let stale = r.next().unwrap().compute();
    cmd(&mut r, Instruction::Stop).unwrap();
    r.accept(stale).unwrap();
    assert!(r.state().rows.is_empty());
    assert_eq!(r.state().status, Phase::Stopped);
    assert!(cmd(&mut r, Instruction::Resume).is_err());
}
#[test]
fn restart_uses_exact_prefix_and_replay_counts_each_seed_once() {
    let dir = std::env::temp_dir().join(format!("orvion-series-test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let file = || Some(PathBuf::from(&dir).join("run"));
    let mut r = Runner::open(file(), "test".into()).unwrap();
    let plan = Sweep {
        seeds: 250,
        ..sweep()
    };
    cmd(
        &mut r,
        Instruction::Start {
            sweep: plan.clone(),
        },
    )
    .unwrap();
    r.accept(r.next().unwrap().compute()).unwrap();
    let prefix = r.state().rows.clone();
    assert!(!prefix.is_empty());
    drop(r);
    let mut r = Runner::open(file(), "test".into()).unwrap();
    assert_eq!(r.state().status, Phase::Paused);
    assert_eq!(r.state().rows, prefix);
    cmd(&mut r, Instruction::Resume).unwrap();
    while let Some(chunk) = r.next() {
        r.accept(chunk.compute()).unwrap();
    }
    assert_eq!(r.state().status, Phase::Complete);
    let rows = &r.state().rows;
    assert_eq!(rows.len(), 1500);
    let expected = plan.replay(rows.len()).unwrap();
    assert_eq!(rows, &expected);
    let report = r.state().report();
    let groups = report["groups"].as_array().unwrap();
    assert_eq!(groups.len(), 6);
    assert!(groups.iter().all(|g| g["count"] == 250));
    let mut reach: Vec<_> = rows.iter().step_by(6).map(|r| r.reached).collect();
    reach.sort_unstable();
    assert_eq!(groups[0]["reach"]["median"], reach[124]);
    assert_eq!(groups[0]["reach"]["p95"], reach[237]);
    assert_eq!(r.state().csv().unwrap().lines().count(), 1501);
    drop(r);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn torn_batch_recovers_the_last_complete_prefix_and_rejects_bad_ordinals() {
    use std::io::Write;
    let dir = std::env::temp_dir().join(format!("orvion-crash-test-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("rows");
    let open = || Runner::open(Some(path.clone()), "test".to_string());
    let mut runner = open().unwrap();
    let plan = Sweep {
        seeds: 400,
        ..sweep()
    };
    cmd(
        &mut runner,
        Instruction::Start {
            sweep: plan.clone(),
        },
    )
    .unwrap();
    let batch = runner.next().unwrap().compute();
    runner.accept(batch).unwrap();
    let complete = runner.state().rows.clone();
    assert!(!complete.is_empty() && complete.len() < 2400);
    drop(runner);
    let append = |bytes: &[u8]| {
        std::fs::OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap()
            .write_all(bytes)
            .unwrap()
    };
    append(b"\n{\"start\":33,\"rows\":[");
    let mut runner = open().unwrap();
    assert_eq!(runner.state().rows, complete);
    assert_eq!(runner.state().status, Phase::Paused);
    cmd(&mut runner, Instruction::Resume).unwrap();
    drop(runner);
    append(b"\n{\"start\":0,\"rows\":[]}\n");
    assert!(open().is_err());
    std::fs::remove_dir_all(dir).unwrap();
}
