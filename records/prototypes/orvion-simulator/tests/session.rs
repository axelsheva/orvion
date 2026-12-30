use orvion_simulator::{
    Action, Phase,
    service::{Command, Role, Session},
};

fn request(s: &Session, role: Role, action: Action) -> Command {
    Command {
        session_id: s.id().to_owned(),
        request_id: format!("req-{}", s.revision()),
        revision: s.revision(),
        role,
        action,
    }
}

#[test]
fn client_retries_are_idempotent_and_old_tabs_cannot_approve_new_orders() {
    let mut s = Session::default();
    let first = request(&s, Role::Web, Action::Create);
    let stale = Command {
        request_id: "other".into(),
        ..first.clone()
    };
    s.execute(first.clone()).unwrap();
    let draft = request(&s, Role::Desktop, Action::Approve);
    assert!(s.execute(stale).is_err());
    assert!(
        s.execute(Command {
            role: Role::Web,
            ..draft.clone()
        })
        .is_err()
    );
    assert!(
        s.execute(Command {
            request_id: first.request_id.clone(),
            ..draft.clone()
        })
        .is_err()
    );
    s.execute(draft.clone()).unwrap();
    s.execute(first).unwrap();
    s.execute(draft.clone()).unwrap();
    assert_eq!(s.revision(), 2);
    assert_eq!(s.simulation().balance().reserved, 21_000_000);
    let reset = request(&s, Role::Simulator, Action::Reset);
    s.execute(reset.clone()).unwrap();
    s.execute(request(&s, Role::Web, Action::Create)).unwrap();
    s.execute(reset).unwrap();
    assert!(
        s.execute(Command {
            revision: s.revision(),
            ..draft
        })
        .is_err()
    );
    assert_eq!(s.simulation().phase(), Phase::Approval);
    assert_eq!(s.simulation().balance().reserved, 0);
    let json = serde_json::to_value(s.snapshot()).unwrap();
    assert_eq!(json["revision"], 4);
    assert_eq!(json["order"]["budget"], 21_000_000);
    assert_eq!(json["phase"], "approval");
    assert_eq!(json["events"].as_array().unwrap().len(), 1);
}

#[test]
fn the_clock_stops_at_manual_decisions_and_reset_cancels_it() {
    let mut s = Session::default();
    assert!(!s.tick());
    for (role, action) in [
        (Role::Web, Action::Create),
        (Role::Desktop, Action::Approve),
        (Role::Operator, Action::Start),
    ] {
        s.execute(request(&s, role, action)).unwrap();
    }
    assert!(
        s.execute(request(&s, Role::Operator, Action::Tick))
            .is_err()
    );
    assert!(s.tick());
    for _ in 1..6 {
        assert!(s.tick());
    }
    assert!(!s.tick());
    assert_eq!(s.simulation().counts().submitted, 66);
    s.execute(request(&s, Role::Operator, Action::Continue))
        .unwrap();
    assert!(s.tick());
    s.execute(request(&s, Role::Simulator, Action::Reset))
        .unwrap();
    assert!(!s.tick());
    assert_eq!(s.simulation().phase(), Phase::Idle);
    assert_eq!(s.simulation().events().len(), 0);
}
