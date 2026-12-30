//! Годы и квота: docs/d3/a14-economy.md#year. Доля заказов: docs/d3/a14-economy.md#flows.

use crate::input::Profile;
use crate::{Code, within};

pub const YEARS: u128 = 20;
pub const DAYS: u128 = 365;

/// Ставка года точной несократимой дробью: max(1/100, 5/100 × (85/100)^(t − 1)).
/// 5/100 = 1/20 и 85/100 = 17/20, поэтому дробь — 17^(t − 1) / 20^t.
fn rate(year: u128) -> (u128, u128) {
    let power = year as u32;
    let (top, bottom) = (17u128.pow(power - 1), 20u128.pow(power));
    if top * 100 > bottom {
        (top, bottom)
    } else {
        (1, 100)
    }
}

/// Произведение помещается: S меньше 10^18, а числитель не больше 17^9, дальше ставка 1/100.
fn issue(supply: u128, year: u128) -> u128 {
    let (top, bottom) = rate(year);
    supply * top / bottom
}

fn next(profile: &Profile, supply: u128, year: u128, burn: u128) -> Result<u128, Code> {
    let end = (supply + issue(supply, year))
        .checked_sub(burn)
        .ok_or(Code::State)?;
    within(end, profile.max)
}

pub fn table(profile: &Profile, mut supply: u128, burn: u128) -> Result<String, Code> {
    let mut out = String::new();
    for year in 1..=YEARS {
        let ((top, bottom), issue) = (rate(year), issue(supply, year));
        supply = next(profile, supply, year, burn)?;
        out += &format!("year {year} {top}/{bottom} {issue} {supply}\n");
    }
    Ok(out)
}

/// Квота закрытия суток с `first` по `last` одного года.
pub fn quota(profile: &Profile, mut supply: u128, first: u128, last: u128) -> Result<String, Code> {
    let year = first.div_ceil(DAYS);
    for past in 1..year {
        supply = next(profile, supply, past, 0)?;
    }
    let sum = span(supply, first, last);
    Ok(format!(
        "quota {year} {} {} {sum}\n",
        number(first),
        number(last)
    ))
}

/// Номер суток в их году.
fn number(day: u128) -> u128 {
    (day - 1) % DAYS + 1
}

/// Квота суток с `first` по `last` по S начала их года.
pub fn span(supply: u128, first: u128, last: u128) -> u128 {
    let issue = issue(supply, first.div_ceil(DAYS));
    issue * number(last) / DAYS - issue * (number(first) - 1) / DAYS
}

pub fn share(orders: u128, issued: u128, fees: u128) -> String {
    let all = orders + issued + fees;
    if all == 0 {
        return "share none\n".into();
    }
    let (mut a, mut b) = (orders, all);
    while b > 0 {
        (a, b) = (b, a % b);
    }
    format!("share {}/{}\n", orders / a, all / a)
}
