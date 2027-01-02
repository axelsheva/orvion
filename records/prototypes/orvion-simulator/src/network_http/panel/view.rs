use super::*;
use network::{Change, Experiment, Kind, Stage};

pub(super) fn public(net: &Experiment) -> Value {
    let computes: Vec<_> = net
        .nodes
        .iter()
        .filter(|n| n.online && n.machine.kind == Kind::Compute && !n.history.restricted)
        .collect();
    let mut rates: Vec<_> = computes.iter().map(|n| n.machine.rate).collect();
    rates.sort_unstable();
    let n = rates.len();
    let median = (n > 0).then(|| (rates[n / 2] + rates[(n - 1) / 2]) / 2);
    let orders: Vec<_> = net
        .orders
        .iter()
        .rev()
        .filter(|o| !o.frames.is_empty())
        .take(6)
        .map(|o| {
            json!({
                "id":o.id, "count":o.draft.count, "paid":o.paid,
                "resolution":o.draft.resolution, "state":o.state
            })
        })
        .collect();
    json!({"online":computes.len(),"median":median,
        "paid":net.stats.paid,"active":net.orders.iter().filter(|o|o.state==Stage::Active).count(),
        "admission":net.admission.is_some(),"orders":orders})
}

pub(super) fn projection(
    net: &Experiment,
    job: Option<u32>,
    frame: Option<u32>,
    period: Option<u32>,
) -> Value {
    let own = |id: u32| {
        net.orders
            .get(id.wrapping_sub(1) as usize)
            .is_some_and(|o| o.draft.customer == 1)
    };
    let orders: Vec<_> = net
        .orders
        .iter()
        .rev()
        .filter(|o| o.draft.customer == 1)
        .collect();
    let incident = net.events.iter().rev().find(|e| {
        e.frame != 0
            && matches!(e.kind, Change::Late | Change::Invalid | Change::Expired)
            && own(e.job)
    });
    let mut activity = Vec::new();
    let period = period.unwrap_or(0);
    let begin = if period == 0 {
        0
    } else {
        net.time.saturating_sub(period - 1)
    };
    let mut spend = [0u64; 12];
    let mut selected_spend = [0u64; 12];
    for e in net
        .events
        .iter()
        .rev()
        .take_while(|e| e.time >= begin)
        .filter(|e| own(e.job))
    {
        if matches!(
            e.kind,
            Change::Payment
                | Change::CheckFee
                | Change::PanelFee
                | Change::Commission
                | Change::ReadinessFee
                | Change::RetryFee
        ) {
            let index = u64::from(e.time - begin) * 12 / u64::from(net.time - begin + 1);
            spend[index as usize] += e.amount;
            if job == Some(e.job) {
                selected_spend[index as usize] += e.amount;
            }
        }
        if activity.len() < 10
            && matches!(
                e.kind,
                Change::Payment
                    | Change::Offline
                    | Change::Late
                    | Change::Expired
                    | Change::Reserve
                    | Change::Finished
                    | Change::Dispute
                    | Change::Objection
                    | Change::Resolved
                    | Change::Cancelled
                    | Change::Closed
                    | Change::Invalid
            )
        {
            activity.push(e);
        }
    }
    let disputes: Vec<_> = net
        .cases
        .iter()
        .rev()
        .filter(|c| c.disputed && own(c.job))
        .collect();
    let nodes: Vec<_> = net
        .nodes
        .iter()
        .map(|n| {
            json!({
                "id": n.id, "name": n.machine.name, "gpu": n.machine.gpu,
                "vram": n.machine.vram, "online": n.online
            })
        })
        .collect();
    let mut data = json!({
        "account":net.customers[0], "initial":net.plan.funds, "orders":orders,
        "nodes":nodes, "activity":activity, "incident":incident,
        "spend":spend, "selectedSpend":selected_spend, "begin":begin, "disputes":disputes
    });
    let order = match job {
        Some(0) => orders
            .iter()
            .copied()
            .find(|o| o.paid > 0)
            .or_else(|| orders.first().copied()),
        Some(id) => orders.iter().copied().find(|o| o.id == id),
        None => None,
    };
    if let Some(o) = order {
        let frame = frame.unwrap_or(0);
        let first = o.render.as_ref().map_or(1, |r| r.offer.brief.first);
        let mut events: Vec<_> = net
            .events
            .iter()
            .rev()
            .filter(|e| e.job == o.id && (frame == 0 || e.frame == frame))
            .take(100)
            .collect();
        events.reverse();
        let review = net
            .cases
            .iter()
            .rev()
            .take_while(|c| net.time - c.time <= 12)
            .find(|c| {
                c.job == o.id && c.resolved.is_none() && !c.disputed && c.frame + first - 1 != 37
            });
        let current = net
            .cases
            .iter()
            .rev()
            .find(|c| c.job == o.id && c.frame == frame);
        let preview = o
            .frames
            .get(frame.wrapping_sub(1) as usize)
            .filter(|f| {
                matches!(
                    f.state,
                    network::Status::Checking | network::Status::Disputed | network::Status::Paid
                )
            })
            .map(|f| super::files::image(o, f));
        let offline = net.has_gap(o.id);
        data["detail"] = json!({
            "job":o.id, "focus":frame, "frames":o.frames, "events":events,
            "review":review, "current":current, "preview":preview, "gap":offline
        });
    }
    data
}
