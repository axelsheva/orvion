//! B101 is a local prototype. The mock contract never accesses a real wallet.
pub mod network;
mod results;
pub mod service;
use serde::{Deserialize, Serialize};

pub const COUNT: u16 = 100;
const ATLAS_BATCH: u16 = 6;
const VEGA_BATCH: u16 = 5;
const FIRST_WINDOW: u16 = 6;
pub const RETRY_FRAME: u16 = FIRST_WINDOW * ATLAS_BATCH + 1;
const RETRY_INDEX: usize = RETRY_FRAME as usize - 1;
pub const RATE: u64 = 150_000;
pub const LIMIT: u64 = 200_000;
pub const EXTRAS: u64 = 1_000_000;
pub const BUDGET: u64 = COUNT as u64 * LIMIT + EXTRAS;
pub const INITIAL: u64 = 248_800_000;

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct Balance {
    pub available: u64,
    pub reserved: u64,
    pub returned: u64,
}

#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
pub struct Counts {
    pub submitted: u16,
    pub accepted: u16,
    pub downloaded: u16,
    pub paid: u16,
}

#[derive(Clone, Copy, Debug, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    #[default]
    Idle,
    Approval,
    Funded,
    Rendering,
    Checkpoint,
    Offline,
    Reassigned,
    Finishing,
    Review,
    Accepted,
    Disputed,
    Checking,
    Paid,
    Declined,
    Cancelled,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Action {
    Create,
    Approve,
    Start,
    Tick,
    Continue,
    Disconnect,
    Reassign,
    Late,
    Verify,
    Settle,
    Decline,
    Cancel,
    Dispute,
    Resolve,
    Collect,
    Reset,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Funded,
    Leased,
    Submitted,
    Accepted,
    Disputed,
    Paid,
    Refunded,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Node {
    Atlas,
    Vega,
}

#[derive(Clone, Debug, Serialize)]
pub struct Frame {
    pub number: u16,
    pub node: Option<Node>,
    pub attempt: u8,
    pub status: Status,
}

impl Frame {
    fn submit(&mut self, node: Node, attempt: u8) -> Result<(), &'static str> {
        if self.attempt != attempt {
            return Err("LEASE_EXPIRED");
        }
        if self.node != Some(node) || self.status != Status::Leased {
            return Err("INVALID_ATTEMPT");
        }
        self.status = Status::Submitted;
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Rejection {
    pub frame: u16,
    pub node: Node,
    pub attempt: u8,
    pub reason: &'static str,
}

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum EntryKind {
    Reserve,
    Payout,
    Refund,
    Resolution,
}

#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub kind: EntryKind,
    pub amount: u64,
    pub frames: u16,
    /// Credits in the same order as Simulation::payouts, first Atlas then Vega.
    pub credits: [u64; 2],
    pub step: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct Event {
    pub action: Action,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rejection: Option<Rejection>,
    pub phase: Phase,
    pub submitted: u16,
    pub paid: u16,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Simulation {
    phase: Phase,
    frames: Vec<Frame>,
    events: Vec<Event>,
    ledger: Vec<Entry>,
    offline: bool,
    collected: bool,
}

impl Simulation {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn phase(&self) -> Phase {
        self.phase
    }
    pub fn events(&self) -> &[Event] {
        &self.events
    }
    pub fn ledger(&self) -> &[Entry] {
        &self.ledger
    }
    pub fn frames(&self) -> &[Frame] {
        &self.frames
    }

    pub fn counts(&self) -> Counts {
        let mut counts = Counts {
            downloaded: if self.collected { COUNT } else { 0 },
            ..Counts::default()
        };
        for frame in &self.frames {
            if matches!(
                frame.status,
                Status::Submitted | Status::Accepted | Status::Disputed | Status::Paid
            ) {
                counts.submitted += 1;
            }
            if matches!(frame.status, Status::Accepted | Status::Paid) {
                counts.accepted += 1;
            }
            if frame.status == Status::Paid {
                counts.paid += 1;
            }
        }
        counts
    }

    fn record(&mut self, kind: EntryKind, amount: u64, frames: u16, credits: [u64; 2]) {
        self.ledger.push(Entry {
            kind,
            amount,
            frames,
            credits,
            step: self.events.len() + 1,
        });
    }

    // JOB-03. Only the winning attempt owns the single payment slot for (B101, number).
    fn pay_accepted(&mut self, kind: EntryKind) {
        let mut credits = [0; 2];
        let mut count = 0;
        for frame in &mut self.frames {
            if frame.status == Status::Accepted {
                frame.status = Status::Paid;
                credits[frame.node.expect("accepted frame has an owner") as usize] += RATE;
                count += 1;
            }
        }
        self.record(kind, credits.iter().sum(), count, credits);
    }

    pub fn payouts(&self) -> [u64; 2] {
        self.ledger
            .iter()
            .fold([0; 2], |[a, b], e| [a + e.credits[0], b + e.credits[1]])
    }

    pub fn balance(&self) -> Balance {
        let mut b = Balance {
            available: INITIAL,
            reserved: 0,
            returned: 0,
        };
        for entry in &self.ledger {
            match entry.kind {
                EntryKind::Reserve => {
                    b.available -= entry.amount;
                    b.reserved += entry.amount;
                }
                EntryKind::Payout | EntryKind::Resolution => b.reserved -= entry.amount,
                EntryKind::Refund => {
                    b.reserved -= entry.amount;
                    b.returned += entry.amount;
                    b.available += entry.amount;
                }
            }
        }
        b
    }

    pub fn apply(&mut self, action: Action) -> Result<(), &'static str> {
        use Phase::*;
        let mut rejection = None;
        self.phase = match (self.phase, action) {
            (Idle, Action::Create) => Approval,
            (Approval, Action::Decline) => Declined,
            (Funded, Action::Cancel) => {
                for frame in &mut self.frames {
                    frame.status = Status::Refunded;
                }
                self.record(EntryKind::Refund, BUDGET, 0, [0, 0]);
                Cancelled
            }
            (Approval, Action::Approve) => {
                self.frames = (1..=COUNT)
                    .map(|number| Frame {
                        number,
                        node: None,
                        attempt: 0,
                        status: Status::Funded,
                    })
                    .collect();
                self.record(EntryKind::Reserve, BUDGET, COUNT, [0, 0]);
                Funded
            }
            (Funded, Action::Start) => {
                for frame in &mut self.frames {
                    frame.node = Some(if frame.number <= COUNT / 2 {
                        Node::Atlas
                    } else {
                        Node::Vega
                    });
                    frame.attempt = 1;
                    frame.status = Status::Leased;
                }
                Rendering
            }
            (Rendering, Action::Tick) => {
                self.submit_batch(Node::Atlas, usize::from(ATLAS_BATCH));
                self.submit_batch(Node::Vega, usize::from(VEGA_BATCH));
                if self.counts().submitted == FIRST_WINDOW * (ATLAS_BATCH + VEGA_BATCH) {
                    Checkpoint
                } else {
                    Rendering
                }
            }
            (Checkpoint, Action::Continue) => Finishing,
            (Checkpoint, Action::Disconnect) => {
                self.offline = true;
                Offline
            }
            (Offline, Action::Reassign) => {
                // Advance the logical clock to the lease deadline. Keep submitted results.
                for frame in self
                    .frames
                    .iter_mut()
                    .filter(|f| f.node == Some(Node::Atlas) && f.status == Status::Leased)
                {
                    frame.attempt += 1;
                    frame.node = Some(Node::Vega);
                }
                Reassigned
            }
            (Reassigned, Action::Late) => {
                // Inject the old delivery through the same guard as an on-time delivery.
                let reason = self.frames[RETRY_INDEX]
                    .submit(Node::Atlas, 1)
                    .expect_err("lease expired");
                rejection = Some(Rejection {
                    frame: RETRY_FRAME,
                    node: Node::Atlas,
                    attempt: 1,
                    reason,
                });
                Finishing
            }
            (Finishing, Action::Tick) => {
                self.submit_batch(Node::Atlas, usize::from(ATLAS_BATCH));
                self.submit_batch(Node::Vega, usize::from(VEGA_BATCH));
                if self.counts().submitted == COUNT {
                    Review
                } else {
                    Finishing
                }
            }
            (Review, Action::Verify) => {
                for frame in &mut self.frames {
                    frame.status = Status::Accepted;
                }
                Accepted
            }
            (Accepted | Disputed | Checking | Paid, Action::Collect) if !self.collected => {
                self.collected = true;
                self.phase
            }
            (Accepted, Action::Dispute) => {
                self.frames[RETRY_INDEX].status = Status::Disputed;
                Disputed
            }
            (Accepted | Disputed, Action::Settle) => {
                self.pay_accepted(EntryKind::Payout);
                self.record(
                    EntryKind::Refund,
                    BUDGET - RATE * u64::from(COUNT),
                    0,
                    [0, 0],
                );
                if self.phase == Disputed {
                    Checking
                } else {
                    Paid
                }
            }
            (Checking, Action::Resolve) => {
                // Predetermined mock verdict: the matching second review accepts frame 37.
                self.frames[RETRY_INDEX].status = Status::Accepted;
                self.pay_accepted(EntryKind::Resolution);
                Paid
            }
            _ => return Err("Это действие недоступно на текущем этапе."),
        };
        let counts = self.counts();
        self.events.push(Event {
            action,
            rejection,
            phase: self.phase,
            submitted: counts.submitted,
            paid: counts.paid,
        });
        Ok(())
    }

    fn submit_batch(&mut self, node: Node, capacity: usize) {
        for frame in self
            .frames
            .iter_mut()
            .filter(|frame| frame.node == Some(node) && frame.status == Status::Leased)
            .take(capacity)
        {
            frame
                .submit(node, frame.attempt)
                .expect("lease belongs to this batch");
        }
    }
}
