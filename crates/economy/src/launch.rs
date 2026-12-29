//! Раздача и первый состав: docs/d3/a14-economy.md#accept, docs/d3/a14-economy.md#first-stake.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::input::{Launch, Profile};
use crate::{Code, within};

/// Предел оператора — 1/5 веса комитета: docs/d3/a08-consensus.md#admission.
const OPERATOR: u128 = 5;

pub struct Started<'a> {
    points: BTreeMap<&'a str, u128>,
    payouts: BTreeMap<&'a str, u128>,
    /// S₀. Пусто, если раздачи нет.
    pub supply: Option<u128>,
    pool: u128,
    /// Сумма заявок всех кандидатов.
    pub stakes: u128,
    /// Ключ → оператор и вес. Пусто, если состава нет.
    pub members: BTreeMap<&'a str, (&'a str, u128)>,
    price: u128,
}

pub fn count<'a>(profile: &Profile, launch: &Launch<'a>) -> Result<Started<'a>, Code> {
    let points = points(profile, launch)?;
    let mut all = 0;
    for own in points.values() {
        all = within(all + own, profile.max)?;
    }
    let payouts: BTreeMap<_, _> = match all {
        0 => BTreeMap::new(),
        _ => points
            .iter()
            .map(|(key, own)| (*key, profile.pool * own / all))
            .collect(),
    };
    let supply = (all > 0).then(|| payouts.values().sum());

    let (mut seen, mut stakes, mut members) = (BTreeSet::new(), 0, BTreeMap::new());
    for (key, amount, operator) in &launch.stakes {
        // Первая заявка ключа окончательна, даже если она не годится.
        let first = seen.insert(*key);
        let paid = payouts.get(key).is_some_and(|payout| amount <= payout);
        let enough = *amount >= profile.minimum * profile.unit;
        if first && paid && enough && launch.synced.contains(key) {
            stakes += amount;
            members.insert(*key, (*operator, amount / (profile.weight * profile.unit)));
        }
    }
    let total: u128 = members.values().map(|(_, weight)| weight).sum();
    let mut operators = BTreeMap::new();
    for (operator, weight) in members.values() {
        *operators.entry(*operator).or_insert(0) += weight;
    }
    if operators.values().any(|weight| weight * OPERATOR > total) {
        members.clear();
    }
    Ok(Started {
        points,
        payouts,
        supply,
        pool: profile.pool,
        stakes,
        members,
        price: profile.price,
    })
}

/// Баллы каждого ключа с квитанцией, и нулевые тоже.
fn points<'a>(profile: &Profile, launch: &Launch<'a>) -> Result<BTreeMap<&'a str, u128>, Code> {
    let mut batches: BTreeMap<&str, Vec<u128>> = BTreeMap::new();
    let mut caught = BTreeSet::new();
    for receipt in &launch.receipts {
        batches
            .entry(receipt.key)
            .or_default()
            .push(profile.batch * receipt.points);
        if receipt
            .sample
            .iter()
            .any(|unit| receipt.wrong.contains(unit))
        {
            caught.insert(receipt.key);
        }
    }
    // Все возражения разбирают по баллам после выборки, поэтому `caught` здесь уже не меняют.
    let mut made: BTreeMap<&str, usize> = BTreeMap::new();
    let mut lost: BTreeMap<&str, usize> = BTreeMap::new();
    let mut proved = BTreeSet::new();
    for objection in &launch.objections {
        let Some(own) = batches
            .get(objection.by)
            .filter(|_| !caught.contains(objection.by))
        else {
            continue;
        };
        let made = made.entry(objection.by).or_default();
        if *made == own.len() {
            continue;
        }
        *made += 1;
        let receipt = &launch.receipts[objection.receipt];
        if receipt.wrong.contains(&objection.unit) {
            proved.insert(receipt.key);
        } else {
            *lost.entry(objection.by).or_default() += 1;
        }
    }
    let mut points = BTreeMap::new();
    for (key, own) in &batches {
        let mut sum = 0;
        if !caught.contains(key) && !proved.contains(key) {
            let kept = own.len() - lost.get(key).copied().unwrap_or(0);
            for batch in &own[..kept] {
                sum = within(sum + batch, profile.max)?;
            }
        }
        points.insert(*key, sum);
    }
    Ok(points)
}

impl fmt::Display for Started<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (key, points) in &self.points {
            writeln!(f, "points {key} {points}")?;
        }
        let Some(supply) = self.supply else {
            return writeln!(f, "launch none");
        };
        for (key, payout) in &self.payouts {
            writeln!(f, "payout {key} {payout}")?;
        }
        writeln!(f, "supply {supply} rest {}", self.pool - supply)?;
        if self.members.is_empty() {
            return writeln!(f, "members none");
        }
        for (key, (operator, weight)) in &self.members {
            writeln!(f, "member {key} {operator} {weight}")?;
        }
        let total: u128 = self.members.values().map(|(_, weight)| weight).sum();
        writeln!(f, "members {} {total}", self.members.len())?;
        writeln!(f, "capture skipped\nprice {}", self.price)
    }
}
