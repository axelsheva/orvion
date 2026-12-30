//! Одно право и его закрытие: docs/d3/a14-t07-format.md#close-right,
//! правила — docs/d3/a14-economy.md#close-right.

use std::collections::BTreeSet;

use crate::input::Profile;
use crate::{Code, Refusal, within};

pub struct Right<'a> {
    pub kind: Kind,
    pub free: u128,
    pub stake: u128,
    pub bound: u128,
    pub lines: Vec<(usize, Line<'a>)>,
}

/// Служебное право не закрывают. Кошельки и право комиссии ещё и принимают только сбор.
#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    User,
    Service,
    Purse,
}

#[derive(Clone, Copy)]
pub enum Line<'a> {
    Pending(&'a str),
    Applied(&'a str),
    Used(&'a str),
    /// База и признак класса Priority.
    Shut(u128, bool),
    Pay(u128),
    Receive(u128),
    Ask(&'a str),
}

pub fn run(profile: &Profile, right: &Right) -> Result<String, Refusal> {
    let (mut free, mut closed) = (right.free, false);
    let (mut open, mut used) = (BTreeSet::new(), BTreeSet::new());
    let answer_line = |closed: bool, free: u128, answer: &str| {
        let state = if closed { "closed" } else { "open" };
        format!("right {state} {free} {answer}\n")
    };
    let mut out = answer_line(closed, free, "ok");
    for (line, record) in &right.lines {
        let answer: String = match *record {
            Line::Pending(_) if closed => "RECIPIENT".into(),
            Line::Pending(x) => {
                open.insert(x);
                "ok".into()
            }
            Line::Applied(x) if open.remove(x) => "ok".into(),
            Line::Applied(_) => "impossible".into(),
            Line::Used(_) if closed => "INSUFFICIENT".into(),
            Line::Used(key) => {
                used.insert(key);
                "ok".into()
            }
            Line::Shut(_, true) => "FORM".into(),
            Line::Shut(..) if closed => "INSUFFICIENT".into(),
            Line::Shut(..) if right.kind != Kind::User => "REFUSED".into(),
            Line::Shut(base, _)
                if !open.is_empty() || right.stake > 0 || right.bound > 0 || free > base =>
            {
                "NOT_READY".into()
            }
            Line::Shut(..) => {
                // Списанная база — сам остаток. Ключи из корня уходят, остаётся отметка.
                let charged = std::mem::take(&mut free);
                closed = true;
                used.clear();
                format!("charged {charged}")
            }
            Line::Pay(amount) if closed || amount > free => "INSUFFICIENT".into(),
            Line::Pay(amount) => {
                free -= amount;
                "ok".into()
            }
            Line::Receive(_) if closed || right.kind == Kind::Purse => "RECIPIENT".into(),
            Line::Receive(amount) => {
                free = within(free + amount, profile.max).map_err(|code: Code| Refusal {
                    line: *line,
                    code,
                    word: "receive",
                })?;
                "ok".into()
            }
            Line::Ask(_) if closed => "closed".into(),
            Line::Ask(key) if used.contains(key) => "spent".into(),
            Line::Ask(_) => "free".into(),
        };
        out += &answer_line(closed, free, &answer);
    }
    Ok(out)
}
