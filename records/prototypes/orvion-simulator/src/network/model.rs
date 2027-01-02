use super::pricing::*;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub type Checked<T> = Result<T, &'static str>;
pub const UNIT: u64 = 1_000_000;
pub const MAX_NODES: usize = 256;
pub const MAX_FRAMES: u32 = 50_000;
pub const MAX_ORDERS: usize = 100;

#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Scenario {
    Normal,
    Control,
    Failure,
    Outage,
    Late,
    Invalid,
    Dispute,
    Duplicate,
    Budget,
    Surge,
    Partition,
    Newcomer,
    Recovery,
}

pub fn catalog() -> Vec<Plan> {
    use Scenario::*;
    [
        Normal, Control, Failure, Outage, Late, Invalid, Dispute, Duplicate, Budget, Surge,
        Partition, Newcomer, Recovery,
    ]
    .into_iter()
    .map(Plan::preset)
    .collect()
}

/// Inputs are demo parameters, not network defaults. Time is in logical seconds,
/// rates and amounts are integer millionths of a test ORV.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Plan {
    pub scenario: Scenario,
    pub seed: u32,
    pub nodes: u32,
    pub support: u32,
    pub customers: u32,
    pub orders: u32,
    pub frames: u32,
    pub min_rate: u64,
    pub max_rate: u64,
    pub limit: u64,
    pub lease: u32,
    pub deadline: u32,
    pub review_pct: u32,
    pub funds: u64,
    pub fail_pct: u32,
    pub fail_at: u32,
    pub restore_at: u32,
    pub duplicates: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub market: Option<Box<Market>>,
}

impl Plan {
    pub fn preset(scenario: Scenario) -> Self {
        let mut plan = Self {
            scenario,
            seed: 48291,
            nodes: 24,
            support: 2,
            customers: 4,
            orders: 6,
            frames: 120,
            min_rate: 100_000,
            max_rate: 180_000,
            limit: 200_000,
            lease: 12,
            deadline: 3600,
            review_pct: 20,
            funds: 5_000 * UNIT,
            fail_pct: 0,
            fail_at: 8,
            restore_at: 40,
            duplicates: 0,
            market: None,
        };
        use Scenario::*;
        match scenario {
            Normal | Recovery => {}
            Control => {
                plan.nodes = 100;
                plan.support = 0;
                plan.customers = 10;
                plan.orders = 20;
                plan.frames = 500;
                plan.fail_pct = 30;
                plan.duplicates = 5;
            }
            Failure | Late => {
                plan.nodes = if scenario == Late { 2 } else { 10 };
                plan.fail_pct = 100 / plan.nodes;
                plan.orders = 1;
                plan.frames = 100;
            }
            Outage => {
                plan.nodes = 40;
                plan.orders = 10;
                plan.frames = 200;
                plan.fail_pct = 30;
            }
            Partition => {
                plan.fail_pct = 50;
                plan.restore_at = 54;
            }
            Invalid | Dispute => {
                plan.orders = 1;
                plan.frames = 100;
                plan.review_pct = 100;
            }
            Duplicate => plan.duplicates = 25,
            Budget => {
                plan.limit = 50_000;
                plan.deadline = 45;
            }
            Surge => {
                plan.orders = 50;
                plan.customers = 20;
                plan.frames = 200;
                plan.nodes = 32;
            }
            Newcomer => {
                plan.nodes = 1;
                plan.customers = 1;
                plan.orders = 1;
                plan.frames = 12;
                plan.review_pct = 100;
            }
        }
        plan
    }

    pub fn per_frame(&self) -> u64 {
        self.limit + self.market.as_ref().map_or(0, |m| m.terms.overhead())
    }

    pub fn validate(&self) -> Checked<()> {
        if !(1..=256).contains(&self.nodes)
            || self.support > 32
            || self.nodes + 3 * self.support > MAX_NODES as u32
        {
            return Err("Укажите от 1 до 256 нод с учётом дополнительных ролей.");
        }
        if !(1..=50).contains(&self.customers)
            || self.orders > MAX_ORDERS as u32
            || !(1..=10_000).contains(&self.frames)
            || self.orders * self.frames > MAX_FRAMES
        {
            return Err(
                "Допустимо до 50 заказчиков, 100 заказов, 10 000 кадров на заказ и 50 000 на запуск.",
            );
        }
        if !(1..=10 * UNIT).contains(&self.limit)
            || !(1..=10 * UNIT).contains(&self.min_rate)
            || !(self.min_rate..=10 * UNIT).contains(&self.max_rate)
            || !(1..=1_000_000 * UNIT).contains(&self.funds)
        {
            return Err("Проверьте цены и начальный баланс.");
        }
        if let Some(m) = self.market.as_ref() {
            m.validate()?;
        }
        if self.per_frame()
            * u64::from(self.frames)
            * u64::from(self.orders.div_ceil(self.customers))
            > self.funds
        {
            return Err("Начального баланса заказчика не хватает для резерва.");
        }
        if !(1..=3600).contains(&self.lease)
            || !(1..=86400).contains(&self.deadline)
            || self.review_pct > 100
        {
            return Err("Проверьте срок, аренду и долю проверок.");
        }
        if self.fail_pct > 100
            || self.duplicates > 100
            || self.fail_at == 0
            || self.restore_at <= self.fail_at
            || self.restore_at > 86400
        {
            return Err(
                "Проверьте доли и время отключения. Восстановление должно быть позднее сбоя.",
            );
        }
        Ok(())
    }
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Kind {
    Compute,
    Storage,
    Hosting,
    Validator,
}

#[derive(Debug, Copy, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Profile {
    Reliable,
    Slow,
    Unstable,
    Periodic,
    Invalid,
    Expensive,
    Limited,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Machine {
    pub name: String,
    pub kind: Kind,
    pub profile: Profile,
    pub gpu: String,
    pub vram: u32,
    pub cores: u32,
    pub ram: u32,
    pub disk: u32,
    pub mbps: u32,
    pub latency: u32,
    pub seconds: u32,
    pub rate: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    #[serde(skip)]
    pub(super) outage_until: u32,
    pub id: u32,
    pub access: super::Participation,
    #[serde(flatten)]
    pub machine: Machine,
    pub online: bool,
    pub enabled: bool,
    pub interrupted: bool,
    pub active: Option<Lease>,
    pub paid: u32,
    pub earned: u64,
    pub lost: u32,
    pub history: History,
    pub reviewing: bool,
}

#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Lease {
    pub job: u32,
    pub frame: u32,
    pub attempt: u32,
    pub rate: u64,
    pub due: u32,
    pub expires: u32,
    pub sample_pct: u32,
    pub novice: bool,
    pub start: u32,
    #[serde(skip)]
    pub(super) invalid: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Customer {
    pub id: u32,
    pub name: String,
    pub available: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Draft {
    pub title: String,
    pub customer: u32,
    pub count: u32,
    pub resolution: u32,
    pub vram: u32,
    pub limit: u64,
    pub budget: u64,
    pub deadline: u32,
    pub lease: u32,
    pub review_pct: u32,
}

#[derive(Debug, Copy, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    Approval,
    Active,
    Paid,
    Closed,
    Declined,
    Cancelled,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Order {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub render: Option<super::Render>,
    pub id: u32,
    #[serde(skip)]
    pub(super) rules: super::TrustRules,
    #[serde(flatten)]
    pub draft: Draft,
    pub state: Stage,
    // Keep cancellation intent while submitted frames await verification.
    #[serde(skip)]
    pub(super) cancelled: bool,
    pub created: u32,
    pub expires: u32,
    pub reserved: u64,
    pub spent: u64,
    pub terms: Option<Terms>,
    pub costs: Costs,
    pub novices: u32,
    pub novice_losses: u32,
    pub returned: u64,
    pub paid: u32,
    pub leased: u32,
    pub checking: u32,
    pub refunded: u32,
    #[serde(skip)]
    pub queue: VecDeque<u32>,
    #[serde(skip)]
    pub frames: Vec<Frame>,
}

#[derive(Debug, Copy, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Status {
    Waiting,
    Leased,
    Checking,
    Disputed,
    Paid,
    Refunded,
}

#[derive(Debug, Clone, Serialize)]
pub struct Frame {
    pub number: u32,
    pub ceiling: u64,
    pub state: Status,
    pub attempt: u32,
    pub node: u32,
    pub rate: u64,
    pub remaining: u64,
    #[serde(skip)]
    pub(super) excluded: Vec<u32>,
    #[serde(skip)]
    pub(super) novice_failed: bool,
}

fn zero(amount: &u64) -> bool {
    *amount == 0
}

#[derive(Debug, Clone, Copy, Serialize, Default, PartialEq, Eq)]
pub struct Balance {
    pub initial: u64,
    pub available: u64,
    pub reserved: u64,
    pub paid: u64,
    #[serde(skip_serializing_if = "zero")]
    pub charges: u64,
    pub returned: u64,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Change {
    Created,
    Declined,
    Cancelled,
    Added,
    Updated,
    Review,
    Dispute,
    Invalid,
    Resolved,
    Closed,
    Started,
    Recovery,
    Reserve,
    Lease,
    Payment,
    Refund,
    Finished,
    Offline,
    Online,
    Expired,
    Late,
    Duplicate,
    ReadinessFee,
    RetryFee,
    CheckFee,
    PanelFee,
    Commission,
    Objection,
    Timeout,
    Restricted,
    Appealed,
    Reinstated,
    Denied,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Event {
    pub id: usize,
    pub time: u32,
    pub kind: Change,
    pub job: u32,
    pub frame: u32,
    pub node: u32,
    pub attempt: u32,
    pub amount: u64,
}

pub(super) fn sample(seed: u32, index: u32) -> u32 {
    // A pure draw, independent of wall clock, UI clients and execution speed.
    let mut x = seed.wrapping_add(index.wrapping_mul(0x9e3779b9));
    x = (x ^ (x >> 16)).wrapping_mul(0x7feb352d);
    x = (x ^ (x >> 15)).wrapping_mul(0x846ca68b);
    x ^ (x >> 16)
}

pub(super) fn machine(plan: &Plan, id: u32, kind: Kind) -> Machine {
    let x = sample(plan.seed, id);
    let tier = (x % 4) as usize;
    equipment(plan, id, kind, tier)
}

pub(super) fn equipment(plan: &Plan, id: u32, kind: Kind, tier: usize) -> Machine {
    let x = sample(plan.seed, id);
    let prefix = [
        "Atlas", "Vega", "Helios", "Lyra", "Orion", "Nova", "Sirius", "Mira",
    ][(id - 1) as usize % 8];
    let rate =
        plan.min_rate + u64::from(x / 1000) % ((plan.max_rate - plan.min_rate) / 1000 + 1) * 1000;
    Machine {
        name: format!("{prefix} {id:02}"),
        kind,
        profile: Profile::Reliable,
        gpu: ["RTX 3060", "RTX 4070 Ti", "RTX 4080", "RTX 4090"][tier].into(),
        vram: [12, 12, 16, 24][tier],
        cores: [8, 12, 16, 24][tier],
        ram: [16, 32, 64, 128][tier],
        disk: [1024, 2048, 4096, 8192][tier],
        mbps: [100, 250, 500, 1000][tier],
        latency: 8 + x % 63,
        seconds: 6 - tier as u32,
        rate,
    }
}
