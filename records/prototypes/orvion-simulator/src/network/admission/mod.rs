//! A15, ДП-20. Admission policies on a deterministic stream of mock offers.
//! The same model drives a funded order, a preview and a batch of trials.
mod engine;
mod live;
mod series;
use super::{Checked, UNIT, sample};
pub use live::Live;
use serde::{Deserialize, Serialize};
pub use series::*;

pub const FRAMES: u32 = 100;
pub const VETERAN_RATE: u64 = 150_000;
pub const NEW_RATE: u64 = 100_000;
pub const CEILING: u64 = 200_000;
pub const VERIFY: u64 = 2_000;
pub const FEE: u64 = 1_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Rule {
    J1,
    Random,
    Ready,
    Adaptive,
    Progressive,
    Risk,
    Hybrid,
}
impl Rule {
    pub const ALL: [Self; 7] = [
        Self::J1,
        Self::Random,
        Self::Ready,
        Self::Adaptive,
        Self::Progressive,
        Self::Risk,
        Self::Hybrid,
    ];
    fn screens(self) -> bool {
        matches!(self, Self::Ready | Self::Hybrid)
    }
    fn bounded(self) -> bool {
        matches!(self, Self::Risk | Self::Hybrid)
    }
    fn learns(self) -> bool {
        matches!(self, Self::Adaptive | Self::Hybrid)
    }
    fn staged(self) -> bool {
        matches!(self, Self::Progressive | Self::Hybrid)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Topology {
    Independent,
    Single,
    Ten,
    Household,
    Rotating,
    Shared,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Device {
    Normal,
    Slow,
    Unstable,
    Offline,
    Late,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Spec {
    pub version: u32,
    pub seed: u32,
    pub rule: Rule,
    pub topology: Topology,
    pub device: Device,
    pub orders: u32,
    pub workers: u32,
    pub honest: u32,
    pub empty: u32,
    pub records: u32,
    pub batch: u32,
    pub slots: u32,
    pub ttl: u32,
    pub difficulty: u32,
    pub timeout: u32,
    pub validity: u32,
    pub frequency: u32,
    pub tolerance: u32,
    pub impostors: u32,
    pub check_cost: u64,
    pub lost_cost: u64,
    pub delay_cost: u64,
    pub risk: u64,
    pub bid: u64,
}
impl Default for Spec {
    fn default() -> Self {
        Self {
            version: 1,
            seed: 48291,
            rule: Rule::J1,
            topology: Topology::Single,
            device: Device::Normal,
            orders: 100,
            workers: 10,
            honest: 20,
            empty: 1000,
            records: 64,
            batch: 8,
            slots: 10,
            ttl: 8,
            difficulty: 2,
            timeout: 30,
            validity: 4,
            frequency: 3,
            tolerance: 5,
            impostors: 2,
            check_cost: 2000,
            lost_cost: 8000,
            delay_cost: 20000,
            risk: 500000,
            bid: NEW_RATE,
        }
    }
}
impl Spec {
    pub fn validate(self) -> Checked<()> {
        if self.version != 1 {
            return Err("Эту версию правил симулятор не поддерживает.");
        }
        if !(1..=100).contains(&self.orders)
            || !(1..=40).contains(&self.workers)
            || !(1..=40).contains(&self.honest)
            || self.empty > 2000
            || !(1..=128).contains(&self.records)
            || !(1..=64).contains(&self.batch)
            || !(1..=80).contains(&self.slots)
            || !(1..=24).contains(&self.ttl)
        {
            return Err("Проверьте размер очереди, число заказов, места и срок заявок.");
        }
        if !(1..=10).contains(&self.difficulty)
            || !(1..=300).contains(&self.timeout)
            || !(1..=24).contains(&self.validity)
            || !(1..=24).contains(&self.frequency)
            || self.tolerance > 100
            || self.impostors > 100
            || self.check_cost > UNIT / 10
            || self.lost_cost > UNIT
            || self.delay_cost > UNIT
            || self.risk > 100 * UNIT
            || !(1..=CEILING).contains(&self.bid)
        {
            return Err("Проверьте параметры пробы, ставку и лимит риска.");
        }
        Ok(())
    }
    pub fn exposure(self) -> u64 {
        let checks = if self.rule.screens() {
            self.check_cost * u64::from(self.records * self.ttl)
        } else {
            0
        };
        let amount = checks + self.lost_cost * u64::from(self.slots);
        if self.rule.bounded() {
            amount.min(self.risk)
        } else {
            amount
        }
    }
    pub fn budget(self) -> u64 {
        (CEILING + VERIFY + FEE) * u64::from(FRAMES) + self.exposure()
    }
    pub fn test_gpu(self) -> Checked<Reading> {
        self.validate()?;
        Ok(self.response(1, 1, 0).0)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    pub passed: bool,
    pub elapsed: u32,
    pub deviation: u32,
    pub timeout: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Metrics {
    pub reached: u32,
    pub wins: u32,
    pub missed: u32,
    pub registered: u32,
    pub expired: u32,
    pub no_records: u32,
    pub no_slots: u32,
    pub worst: u32,
    pub leases: u32,
    pub tests: u32,
    pub accepted: u32,
    pub false_accept: u32,
    pub false_reject: u32,
    pub capable: u32,
    pub denied: u32,
    pub paid: u32,
    pub payments: u64,
    pub risk_used: u64,
    pub worst_risk: u64,
    pub charges: u64,
    pub returned: u64,
    pub reserved: u64,
    pub delay: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Reason {
    Waiting,
    Recorded,
    NoSlots,
    NoRecords,
    Expired,
    Test,
    Risk,
    Price,
    Lost,
    Paid,
    Stage,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: u32,
    pub rank: u32,
    pub round: u32,
    pub key: u32,
    pub owner: u32,
    pub address: u32,
    pub gpu: u32,
    pub prior: u32,
    pub wins: u32,
    pub reason: Reason,
    pub reading: Option<Reading>,
}
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pick {
    pub id: u32,
    pub frame: u32,
    pub veteran: bool,
    pub rate: u64,
    pub success: bool,
    pub retry: bool,
}
#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    pub index: u32,
    pub admitted: u32,
    pub places: u32,
    pub lost: u32,
    pub tests: u32,
    pub rejected: u32,
    pub refused: u32,
    pub settled: u32,
    pub expense: u64,
    pub picks: Vec<Pick>,
    pub decisions: Vec<(u32, Reason)>,
}
#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Trial {
    pub order: u32,
    pub rounds: Vec<Window>,
    pub offers: Vec<Entry>,
    pub stats: Metrics,
    pub cumulative: Vec<u32>,
}
