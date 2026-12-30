//! Чтение входа: docs/d3/a14-t07-format.md. Здесь все отказы с FORM по REFERENCE.

use std::collections::{BTreeMap, BTreeSet};

use crate::bond::{self, Bond};
use crate::days::{Block, Calendar, Closing, Committee, List, Record};
use crate::right::{self, Kind, Right};
use crate::years::{DAYS, YEARS};
use crate::{Code, Refusal};

/// Числа [профиля](docs/d3/a14-t07-format.md#profile).
#[derive(Default)]
pub struct Profile {
    pub unit: u128,
    pub max: u128,
    pub pool: u128,
    pub batch: u128,
    pub sample: u128,
    pub alpha: Fraction,
    pub beta: Fraction,
    pub weight: u128,
    pub minimum: u128,
    pub price: u128,
}

pub type Fraction = (u128, u128);

/// Имя реестра среди комитетов.
pub const REGISTRY: &str = "registry";

const PROFILE: [&str; 10] = [
    "unit", "max", "pool", "batch", "sample", "alpha", "beta", "weight", "minimum", "price",
];

/// Слова, которые отказ называет сам. Остальное он заменяет на `?`.
const WORDS: [&str; 65] = [
    "orvion-economy",
    "profile",
    "launch",
    "class",
    "receipt",
    "objection",
    "stake",
    "synced",
    "years",
    "quota",
    "share",
    "burned",
    "state",
    "accrued",
    "charge",
    "collect",
    "collected",
    "returned",
    "seize",
    "close",
    "validator",
    "worker",
    "end",
    "calendar",
    "committee",
    "list",
    "work",
    "block",
    "closing",
    "seat",
    "claim",
    "report",
    "accepted",
    "freeze",
    "handover",
    "cancel",
    "restored",
    "seal",
    "boundary",
    "bond",
    "blocks",
    "frozen",
    "prepare",
    "commit",
    "assign",
    "unassign",
    "request",
    "exit",
    "done",
    "abort",
    "violation",
    "accusation",
    "answered",
    "expired",
    "silent",
    "released",
    "verdict",
    "right",
    "pending",
    "applied",
    "used",
    "shut",
    "pay",
    "receive",
    "ask",
];

#[derive(Default)]
pub struct Launch<'a> {
    classes: Vec<(&'a str, u128)>,
    /// Только первые квитанции партий, в порядке журнала.
    pub receipts: Vec<Receipt<'a>>,
    pub objections: Vec<Objection<'a>>,
    /// Ключ, сумма, оператор. Повторы заявок здесь есть.
    pub stakes: Vec<(&'a str, u128, &'a str)>,
    pub synced: BTreeSet<&'a str>,
}

pub struct Receipt<'a> {
    pub key: &'a str,
    class: &'a str,
    number: u128,
    /// Баллы за одну единицу.
    pub points: u128,
    pub sample: Vec<u128>,
    pub wrong: Vec<u128>,
}

pub struct Objection<'a> {
    pub by: &'a str,
    /// Место квитанции в [`Launch::receipts`].
    pub receipt: usize,
    pub unit: u128,
}

/// S₀ `None` — взять из запуска.
pub enum Request {
    Years(Option<u128>, u128),
    Quota(Option<u128>, u128, u128),
    Share(u128, u128, u128),
    Burned(u128, u128),
}

pub struct State<'a> {
    /// `None` — взять из запуска. Иначе девять чисел строки `state`.
    pub given: Option<[u128; 9]>,
    pub accrued: Vec<(&'a str, u128, u128)>,
    pub calendar: Option<Calendar<'a>>,
    /// Имя последнего списка: к нему идут строки `work`.
    list: &'a str,
    pub events: Vec<(usize, Event<'a>)>,
}

pub enum Event<'a> {
    Charge(&'a str, u128, u128),
    Collect(&'a str),
    Collected(&'a str),
    Returned(&'a str),
    Seize(u128),
    Close(Close<'a>),
    Block(Block<'a>),
    /// Комитет, время, номер с сутками и сжиганием.
    Seal(&'a str, u128, Option<(u128, u128, u128)>),
    Boundary(&'a str, &'a str),
}

pub struct Close<'a> {
    pub quota: u128,
    pub burned: u128,
    /// C, баллы всех работ.
    pub works: u128,
    pub validators: Vec<(&'a str, u128)>,
    pub workers: Vec<(&'a str, u128)>,
}

#[derive(Default)]
pub struct Input<'a> {
    pub profile: Profile,
    pub launch: Option<(usize, Launch<'a>)>,
    pub requests: Vec<(usize, Request)>,
    pub state: Option<(usize, State<'a>)>,
    pub parts: Vec<Part<'a>>,
}

pub enum Part<'a> {
    Bond(Bond<'a>),
    Right(Right<'a>),
}

/// Места строк в файле. Профиль занимает места с 1 по 10.
mod place {
    pub const READY: usize = 11;
    pub const LAUNCH: usize = 12;
    pub const CLASS: usize = 13;
    pub const RECEIPT: usize = 14;
    pub const OBJECTION: usize = 15;
    pub const STAKE: usize = 16;
    pub const SYNCED: usize = 17;
    pub const REQUEST: usize = 18;
    pub const STATE: usize = 19;
    pub const ACCRUED: usize = 20;
    pub const CALENDAR: usize = 21;
    pub const COMMITTEE: usize = 22;
    pub const LIST: usize = 23;
    pub const WORK: usize = 24;
    pub const EVENT: usize = 25;
    pub const CLOSE: usize = 26;
    pub const VALIDATOR: usize = 27;
    pub const WORKER: usize = 28;
    pub const BLOCK: usize = 29;
    pub const CLOSING: usize = 30;
    pub const RECORD: usize = 31;
    pub const BOND: usize = 32;
    pub const BOND_LINE: usize = 33;
    pub const RIGHT: usize = 34;
    pub const RIGHT_LINE: usize = 35;
}

pub fn read(bytes: &[u8]) -> Result<Input<'_>, Refusal> {
    let mut input = Input {
        profile: Profile {
            max: u128::MAX,
            ..Default::default()
        },
        ..Default::default()
    };
    let (mut stage, mut last) = (0, 0);
    for (index, line) in bytes.split_inclusive(|byte| *byte == b'\n').enumerate() {
        last = index + 1;
        line_of(&mut input, &mut stage, last, line).map_err(|code| Refusal {
            line: last,
            code,
            word: word(line),
        })?;
    }
    if stage < place::READY {
        return Err(Refusal {
            line: last + 1,
            code: Code::Order,
            word: "end",
        });
    }
    Ok(input)
}

fn word(line: &[u8]) -> &'static str {
    let first = line
        .split(|byte| matches!(byte, b' ' | b'\n'))
        .next()
        .unwrap_or_default();
    WORDS
        .into_iter()
        .find(|word| word.as_bytes() == first)
        .unwrap_or("?")
}

/// Одна строка: сначала запись полей, затем место, затем смысл. Таков порядок кодов в документе.
fn line_of<'a>(
    input: &mut Input<'a>,
    stage: &mut usize,
    at: usize,
    line: &'a [u8],
) -> Result<(), Code> {
    let line = line
        .strip_suffix(b"\n")
        .filter(|line| line.is_ascii())
        .ok_or(Code::Form)?;
    let line = std::str::from_utf8(line).map_err(|_| Code::Form)?;
    if line.is_empty() || line.starts_with('#') {
        return Ok(());
    }
    let fields: Vec<&str> = line.split(' ').collect();
    let mut f = Fields {
        numbers: Vec::new(),
    };
    let (from, to, next, line) = parse(&fields, &mut f)?;
    if !(from..=to).contains(stage) {
        return Err(Code::Order);
    }
    *stage = next;
    if !matches!(line, Line::Profile(0 | 1, _)) && f.numbers.iter().any(|n| *n > input.profile.max)
    {
        return Err(Code::Range);
    }
    accept(input, at, line)
}

/// Собирает все числа строки, чтобы одним местом сверить их с MAX.
struct Fields {
    numbers: Vec<u128>,
}

impl Fields {
    fn number(&mut self, text: &str) -> Result<u128, Code> {
        let digits =
            (1..=18).contains(&text.len()) && text.bytes().all(|byte| byte.is_ascii_digit());
        if !digits || (text.len() > 1 && text.starts_with('0')) {
            return Err(Code::Form);
        }
        let number = text.parse().map_err(|_| Code::Form)?;
        self.numbers.push(number);
        Ok(number)
    }

    fn fraction(&mut self, text: &str) -> Result<Fraction, Code> {
        let (top, bottom) = text.split_once('/').ok_or(Code::Form)?;
        Ok((self.number(top)?, self.number(bottom)?))
    }

    fn list(&mut self, text: &str) -> Result<Vec<u128>, Code> {
        if text == "-" {
            return Ok(Vec::new());
        }
        let list = text
            .split(',')
            .map(|part| self.number(part))
            .collect::<Result<Vec<_>, _>>()?;
        if list.is_sorted_by(|a, b| a < b) {
            Ok(list)
        } else {
            Err(Code::Form)
        }
    }

    /// `launch` вместо S₀.
    fn supply(&mut self, text: &str) -> Result<Option<u128>, Code> {
        if text == "launch" {
            Ok(None)
        } else {
            self.number(text).map(Some)
        }
    }
}

fn name(text: &str) -> Result<&str, Code> {
    let known = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    if (1..=32).contains(&text.len()) && text.bytes().all(known) {
        Ok(text)
    } else {
        Err(Code::Form)
    }
}

enum Line<'a> {
    Header,
    Profile(usize, Fraction),
    Launch,
    Class(&'a str, u128),
    /// Баллы пока ноль: класс находит [`accept`].
    Receipt(Receipt<'a>),
    /// Кто, ключ, класс, номер, единица.
    Objection(&'a str, &'a str, &'a str, u128, u128),
    Stake(&'a str, u128, &'a str),
    Synced(&'a str),
    Request(Request),
    State(Option<[u128; 9]>),
    Accrued(&'a str, u128, u128),
    Event(Event<'a>),
    Validator(&'a str, u128),
    Worker(&'a str, u128),
    Calendar(Calendar<'a>),
    Committee(&'a str, Committee),
    List(&'a str, u128),
    Work(&'a str, &'a str, u128),
    Closing(u128),
    Seat(&'a str, u128),
    Claim(String),
    Record(Record<'a>),
    Bond(bool, u128),
    OfBond(bond::Line<'a>),
    Right(Kind, [u128; 3]),
    OfRight(right::Line<'a>),
}

/// Места, после которых строка допустима, место после неё и сама строка.
fn parse<'a>(fields: &[&'a str], f: &mut Fields) -> Result<(usize, usize, usize, Line<'a>), Code> {
    use place::*;
    let request = |request| (READY, REQUEST, REQUEST, Line::Request(request));
    let event = |event| (STATE, RECORD, EVENT, Line::Event(event));
    let record = |record| (BLOCK, RECORD, RECORD, Line::Record(record));
    let bond = |line| (BOND, BOND_LINE, BOND_LINE, Line::OfBond(line));
    let right = |line| (RIGHT, RIGHT_LINE, RIGHT_LINE, Line::OfRight(line));
    Ok(match *fields {
        ["orvion-economy", "1"] => (0, 0, 1, Line::Header),
        ["profile", what, value] => {
            let index = PROFILE
                .iter()
                .position(|known| *known == what)
                .ok_or(Code::Form)?;
            let value = match what {
                "alpha" | "beta" => f.fraction(value)?,
                _ => (f.number(value)?, 1),
            };
            (index + 1, index + 1, index + 2, Line::Profile(index, value))
        }
        ["launch"] => (READY, READY, LAUNCH, Line::Launch),
        ["class", class, points] => (
            LAUNCH,
            CLASS,
            CLASS,
            Line::Class(name(class)?, f.number(points)?),
        ),
        ["receipt", key, class, number, sample, wrong] => {
            let (key, class, number) = (name(key)?, name(class)?, f.number(number)?);
            let (sample, wrong) = (f.list(sample)?, f.list(wrong)?);
            let receipt = Receipt {
                key,
                class,
                number,
                points: 0,
                sample,
                wrong,
            };
            (LAUNCH, RECEIPT, RECEIPT, Line::Receipt(receipt))
        }
        ["objection", by, key, class, number, unit] => {
            let (by, key, class) = (name(by)?, name(key)?, name(class)?);
            let line = Line::Objection(by, key, class, f.number(number)?, f.number(unit)?);
            (LAUNCH, OBJECTION, OBJECTION, line)
        }
        ["stake", key, amount, operator] => {
            let line = Line::Stake(name(key)?, f.number(amount)?, name(operator)?);
            (LAUNCH, STAKE, STAKE, line)
        }
        ["synced", key] => (LAUNCH, SYNCED, SYNCED, Line::Synced(name(key)?)),
        ["years", supply, burn] => request(Request::Years(f.supply(supply)?, f.number(burn)?)),
        ["quota", supply, first, last] => request(Request::Quota(
            f.supply(supply)?,
            f.number(first)?,
            f.number(last)?,
        )),
        ["share", orders, issued, fees] => request(Request::Share(
            f.number(orders)?,
            f.number(issued)?,
            f.number(fees)?,
        )),
        ["burned", supply, rest] => request(Request::Burned(f.number(supply)?, f.number(rest)?)),
        ["state", "launch"] => (READY, REQUEST, STATE, Line::State(None)),
        ["state", ref numbers @ ..] => {
            let numbers = numbers
                .iter()
                .map(|n| f.number(n))
                .collect::<Result<Vec<_>, _>>()?;
            let numbers = numbers.try_into().map_err(|_| Code::Form)?;
            (READY, REQUEST, STATE, Line::State(Some(numbers)))
        }
        ["accrued", committee, rest, extra] => {
            let line = Line::Accrued(name(committee)?, f.number(rest)?, f.number(extra)?);
            (STATE, ACCRUED, ACCRUED, line)
        }
        ["charge", committee, base, extra] => event(Event::Charge(
            name(committee)?,
            f.number(base)?,
            f.number(extra)?,
        )),
        ["collect", committee] => event(Event::Collect(name(committee)?)),
        ["collected", committee] => event(Event::Collected(name(committee)?)),
        ["returned", committee] => event(Event::Returned(name(committee)?)),
        ["seize", amount] => event(Event::Seize(f.number(amount)?)),
        ["close", quota, burned, works] => {
            let (quota, burned, works) = (f.number(quota)?, f.number(burned)?, f.number(works)?);
            let close = Close {
                quota,
                burned,
                works,
                validators: Vec::new(),
                workers: Vec::new(),
            };
            (STATE, RECORD, CLOSE, Line::Event(Event::Close(close)))
        }
        ["validator", key, weight] => (
            CLOSE,
            VALIDATOR,
            VALIDATOR,
            Line::Validator(name(key)?, f.number(weight)?),
        ),
        ["worker", key, points] => (
            CLOSE,
            WORKER,
            WORKER,
            Line::Worker(name(key)?, f.number(points)?),
        ),
        ["calendar", height, time, supply, day, wait] => {
            let calendar = Calendar {
                height: f.number(height)?,
                time: f.number(time)?,
                year_supply: f.number(supply)?,
                day: f.number(day)?,
                wait: f.number(wait)?,
                committees: BTreeMap::new(),
                lists: BTreeMap::new(),
                frozen: false,
                pending: 0,
                own: 0,
            };
            (STATE, ACCRUED, CALENDAR, Line::Calendar(calendar))
        }
        ["committee", committee, start, number, day, burned] => {
            let (start, number, day) = (f.number(start)?, f.number(number)?, f.number(day)?);
            let known = Committee {
                start,
                number,
                day,
                recorded: (number, day),
                burned: f.number(burned)?,
                gone: false,
            };
            (
                CALENDAR,
                COMMITTEE,
                COMMITTEE,
                Line::Committee(name(committee)?, known),
            )
        }
        ["list", list, deadline] => (
            CALENDAR,
            WORK,
            LIST,
            Line::List(name(list)?, f.number(deadline)?),
        ),
        ["work", work, key, points] => (
            LIST,
            WORK,
            WORK,
            Line::Work(name(work)?, name(key)?, f.number(points)?),
        ),
        ["block", height, time] => {
            let block = Block {
                height: f.number(height)?,
                time: f.number(time)?,
                closing: None,
                records: Vec::new(),
            };
            (STATE, RECORD, BLOCK, Line::Event(Event::Block(block)))
        }
        ["seal", committee, time] => event(Event::Seal(name(committee)?, f.number(time)?, None)),
        ["seal", committee, time, number, day, burned] => {
            let (committee, time) = (name(committee)?, f.number(time)?);
            let report = (f.number(number)?, f.number(day)?, f.number(burned)?);
            event(Event::Seal(committee, time, Some(report)))
        }
        ["boundary", from, to] => event(Event::Boundary(name(from)?, name(to)?)),
        ["closing", day] => (BLOCK, BLOCK, CLOSING, Line::Closing(f.number(day)?)),
        ["seat", key, weight] => (
            CLOSING,
            CLOSING,
            CLOSING,
            Line::Seat(name(key)?, f.number(weight)?),
        ),
        ["claim", word @ ("validator" | "worker"), key, new, old] => {
            let (key, new, old) = (name(key)?, f.number(new)?, f.number(old)?);
            let line = Line::Claim(format!("paid {word} {key} {new} {old}"));
            (CLOSING, CLOSING, CLOSING, line)
        }
        ["report", committee, number, day, burned] => {
            let committee = name(committee)?;
            let (number, day) = (f.number(number)?, f.number(day)?);
            record(Record::Report(committee, number, day, f.number(burned)?))
        }
        ["accepted", list, work] => record(Record::Accepted(name(list)?, name(work)?)),
        ["freeze"] => record(Record::Freeze),
        ["handover"] => record(Record::Handover),
        ["cancel"] => record(Record::Cancel),
        ["restored"] => record(Record::Restored),
        ["bond", kind @ ("validator" | "verifier"), term] => (
            READY,
            RIGHT_LINE,
            BOND,
            Line::Bond(kind == "verifier", f.number(term)?),
        ),
        [
            "right",
            kind @ ("user" | "service" | "purse"),
            free,
            stake,
            bound,
        ] => {
            let kind = match kind {
                "user" => Kind::User,
                "service" => Kind::Service,
                _ => Kind::Purse,
            };
            let balances = [f.number(free)?, f.number(stake)?, f.number(bound)?];
            let line = Line::Right(kind, balances);
            (READY, RIGHT_LINE, RIGHT, line)
        }
        ["blocks", count, gap] => bond(bond::Line::Blocks(f.number(count)?, f.number(gap)?, false)),
        ["frozen", count, gap] => bond(bond::Line::Blocks(f.number(count)?, f.number(gap)?, true)),
        ["prepare", amount] => bond(bond::Line::Prepare(f.number(amount)?)),
        ["commit", amount] => bond(bond::Line::Commit(f.number(amount)?)),
        ["assign", committee] => bond(bond::Line::Assign(name(committee)?)),
        ["unassign", committee] => bond(bond::Line::Unassign(name(committee)?)),
        ["request", number] => bond(bond::Line::Request(f.number(number)?)),
        ["exit", amount, limit] => bond(bond::Line::Exit(f.number(amount)?, f.number(limit)?)),
        ["done", fee] => bond(bond::Line::Done(f.number(fee)?)),
        ["abort", base] => bond(bond::Line::Abort(f.number(base)?)),
        ["violation"] => bond(bond::Line::Violation(None)),
        ["violation", committee] => bond(bond::Line::Violation(Some(name(committee)?))),
        ["accusation"] => bond(bond::Line::Accusation),
        ["answered"] => bond(bond::Line::Answered),
        ["expired"] => bond(bond::Line::Expired),
        ["silent"] => bond(bond::Line::Silent),
        ["released"] => bond(bond::Line::Released),
        ["verdict"] => bond(bond::Line::Verdict),
        ["pending", x] => right(right::Line::Pending(name(x)?)),
        ["applied", x] => right(right::Line::Applied(name(x)?)),
        ["used", key] => right(right::Line::Used(name(key)?)),
        ["shut", base, class @ ("standard" | "economy" | "priority")] => {
            right(right::Line::Shut(f.number(base)?, class == "priority"))
        }
        ["pay", amount] => right(right::Line::Pay(f.number(amount)?)),
        ["receive", amount] => right(right::Line::Receive(f.number(amount)?)),
        ["ask", key] => right(right::Line::Ask(name(key)?)),
        _ => return Err(Code::Form),
    })
}

fn check(good: bool, code: Code) -> Result<(), Code> {
    if good { Ok(()) } else { Err(code) }
}

fn accept<'a>(input: &mut Input<'a>, at: usize, line: Line<'a>) -> Result<(), Code> {
    let Input {
        profile,
        launch,
        requests,
        state,
        parts,
    } = input;
    match line {
        Line::Header => {}
        Line::Profile(index, value) => return set(profile, index, value),
        Line::Launch => *launch = Some((at, Launch::default())),
        Line::State(given) => {
            check(given.is_some() || launch.is_some(), Code::Reference)?;
            *state = Some((
                at,
                State {
                    given,
                    accrued: Vec::new(),
                    calendar: None,
                    list: "",
                    events: Vec::new(),
                },
            ));
        }
        Line::Request(request) => {
            match request {
                Request::Quota(_, first, last) => {
                    let known = first > 0 && first <= last && last <= DAYS * YEARS;
                    check(
                        known && first.div_ceil(DAYS) == last.div_ceil(DAYS),
                        Code::Range,
                    )?;
                }
                Request::Burned(supply, rest) => check(rest <= supply, Code::Range)?,
                Request::Years(..) | Request::Share(..) => {}
            }
            let own = matches!(request, Request::Years(None, _) | Request::Quota(None, ..));
            check(!own || launch.is_some(), Code::Reference)?;
            requests.push((at, request));
        }
        Line::Class(..)
        | Line::Receipt(_)
        | Line::Objection(..)
        | Line::Stake(..)
        | Line::Synced(_) => {
            // Место строки уже сверено, поэтому запуск есть.
            let (_, launch) = launch.as_mut().ok_or(Code::Order)?;
            return journal(profile, launch, line);
        }
        Line::Accrued(..) | Line::Event(_) | Line::Validator(..) | Line::Worker(..) => {
            let (_, state) = state.as_mut().ok_or(Code::Order)?;
            return happen(state, at, line);
        }
        Line::Calendar(_)
        | Line::Committee(..)
        | Line::List(..)
        | Line::Work(..)
        | Line::Closing(_)
        | Line::Seat(..)
        | Line::Claim(_)
        | Line::Record(_) => {
            let (_, state) = state.as_mut().ok_or(Code::Order)?;
            return keep(state, line);
        }
        Line::Bond(verifier, term) => {
            check(term > 0, Code::Range)?;
            parts.push(Part::Bond(Bond {
                verifier,
                term,
                lines: Vec::new(),
            }));
        }
        Line::Right(kind, [free, stake, bound]) => parts.push(Part::Right(Right {
            kind,
            free,
            stake,
            bound,
            lines: Vec::new(),
        })),
        Line::OfBond(line) => {
            let Some(Part::Bond(bond)) = parts.last_mut() else {
                return Err(Code::Order);
            };
            match line {
                bond::Line::Blocks(count, ..) => check(count > 0, Code::Range)?,
                bond::Line::Request(number) => check(number > 0, Code::Range)?,
                _ => {}
            }
            bond.lines.push((at, line));
        }
        Line::OfRight(line) => {
            let Some(Part::Right(right)) = parts.last_mut() else {
                return Err(Code::Order);
            };
            right.lines.push((at, line));
        }
    }
    Ok(())
}

fn set(profile: &mut Profile, index: usize, (value, bottom): Fraction) -> Result<(), Code> {
    let good = match PROFILE[index] {
        "unit" | "max" | "batch" | "weight" => value > 0,
        "sample" => value > 0 && value <= profile.batch,
        "alpha" | "beta" => bottom > 0 && value <= bottom,
        "minimum" => value >= profile.weight,
        _ => true,
    };
    check(good, Code::Range)?;
    match PROFILE[index] {
        "unit" => profile.unit = value,
        "max" => profile.max = value,
        "pool" => profile.pool = value,
        "batch" => profile.batch = value,
        "sample" => profile.sample = value,
        "alpha" => profile.alpha = (value, bottom),
        "beta" => profile.beta = (value, bottom),
        "weight" => profile.weight = value,
        "minimum" => profile.minimum = value,
        _ => profile.price = value,
    }
    Ok(())
}

fn journal<'a>(profile: &Profile, launch: &mut Launch<'a>, line: Line<'a>) -> Result<(), Code> {
    let unit = |unit: &u128| (1..=profile.batch).contains(unit);
    match line {
        Line::Class(class, points) => {
            check(points > 0, Code::Range)?;
            check(
                launch.classes.iter().all(|(known, _)| *known != class),
                Code::Repeat,
            )?;
            launch.classes.push((class, points));
        }
        Line::Receipt(mut receipt) => {
            let length = receipt.sample.len() as u128 == profile.sample;
            let units = receipt.sample.iter().chain(&receipt.wrong).all(unit);
            check(receipt.number > 0 && length && units, Code::Range)?;
            if let Some(first) = find(launch, receipt.key, receipt.class, receipt.number) {
                return check(
                    launch.receipts[first].sample == receipt.sample,
                    Code::Repeat,
                );
            }
            let class = launch
                .classes
                .iter()
                .find(|(known, _)| *known == receipt.class);
            receipt.points = class.ok_or(Code::Reference)?.1;
            launch.receipts.push(receipt);
        }
        Line::Objection(by, key, class, number, called) => {
            check(number > 0 && unit(&called), Code::Range)?;
            check(by != key, Code::Reference)?;
            let receipt = find(launch, key, class, number).ok_or(Code::Reference)?;
            launch.objections.push(Objection {
                by,
                receipt,
                unit: called,
            });
        }
        Line::Stake(key, amount, operator) => launch.stakes.push((key, amount, operator)),
        Line::Synced(key) => {
            launch.synced.insert(key);
        }
        _ => return Err(Code::Order),
    }
    Ok(())
}

// shortcut: поиск перебором, квадрат от числа квитанций. Заменить картой, когда журнал превысит тысячи строк.
fn find(launch: &Launch, key: &str, class: &str, number: u128) -> Option<usize> {
    launch
        .receipts
        .iter()
        .position(|r| (r.key, r.class, r.number) == (key, class, number))
}

fn happen<'a>(state: &mut State<'a>, at: usize, line: Line<'a>) -> Result<(), Code> {
    match line {
        Line::Accrued(committee, rest, extra) => {
            check(
                state.accrued.iter().all(|(known, ..)| *known != committee),
                Code::Repeat,
            )?;
            state.accrued.push((committee, rest, extra));
        }
        Line::Event(event) => {
            if let Event::Collect(name) | Event::Collected(name) | Event::Returned(name) = event {
                check(name != REGISTRY, Code::Reference)?;
            }
            if let Event::Block(_) | Event::Seal(..) | Event::Boundary(..) = event {
                let calendar = state.calendar.as_ref().ok_or(Code::Reference)?;
                let known = |name| calendar.committees.contains_key(name);
                let named = match event {
                    Event::Seal(committee, ..) => known(committee),
                    Event::Boundary(from, to) => known(from) && known(to),
                    _ => true,
                };
                check(named, Code::Reference)?;
            }
            state.events.push((at, event));
        }
        Line::Validator(key, points) | Line::Worker(key, points) => {
            let Some((_, Event::Close(close))) = state.events.last_mut() else {
                return Err(Code::Order);
            };
            let worker = matches!(line, Line::Worker(..));
            let list = if worker {
                &mut close.workers
            } else {
                &mut close.validators
            };
            let done: u128 = list.iter().map(|(_, points)| points).sum();
            check(
                points > 0 && (!worker || done + points <= close.works),
                Code::Range,
            )?;
            check(list.iter().all(|(known, _)| *known != key), Code::Repeat)?;
            list.push((key, points));
        }
        _ => return Err(Code::Order),
    }
    Ok(())
}

/// Строки календаря, закрытия блока и его записи.
fn keep<'a>(state: &mut State<'a>, line: Line<'a>) -> Result<(), Code> {
    let State {
        calendar,
        list: last,
        events,
        ..
    } = state;
    let calendar = match line {
        Line::Calendar(new) => {
            check((1..=DAYS * YEARS).contains(&new.day), Code::Range)?;
            *calendar = Some(new);
            return Ok(());
        }
        _ => calendar.as_mut(),
    };
    // Место строки уже сверено: без календаря ни списка, ни блока нет.
    let calendar = calendar.ok_or(Code::Order)?;
    match line {
        Line::Committee(name, committee) => {
            check(name != REGISTRY, Code::Reference)?;
            let new = calendar.committees.insert(name, committee).is_none();
            check(new, Code::Repeat)?;
        }
        Line::List(name, deadline) => {
            let list = List {
                deadline,
                works: BTreeMap::new(),
                // Срок прошёл до блока `calendar`: первым блоком считают его.
                first: (calendar.time >= deadline).then_some(calendar.height),
                done: false,
            };
            check(calendar.lists.insert(name, list).is_none(), Code::Repeat)?;
            *last = name;
        }
        Line::Work(work, key, points) => {
            check(points > 0, Code::Range)?;
            let list = calendar.lists.get_mut(last).ok_or(Code::Order)?;
            let new = list.works.insert(work, (key, points, false)).is_none();
            check(new, Code::Repeat)?;
        }
        line => {
            let Some((_, Event::Block(block))) = events.last_mut() else {
                return Err(Code::Order);
            };
            match line {
                Line::Closing(day) => {
                    check(day > 0, Code::Range)?;
                    block.closing = Some(Closing {
                        days: day,
                        seats: Vec::new(),
                        claims: Vec::new(),
                    });
                }
                Line::Seat(key, weight) => {
                    let closing = block.closing.as_mut().ok_or(Code::Order)?;
                    check(weight > 0, Code::Range)?;
                    check(
                        closing.seats.iter().all(|(known, _)| *known != key),
                        Code::Repeat,
                    )?;
                    closing.seats.push((key, weight));
                }
                Line::Claim(claim) => {
                    let closing = block.closing.as_mut().ok_or(Code::Order)?;
                    closing.claims.push(claim);
                }
                Line::Record(record) => {
                    let known = match record {
                        Record::Report(committee, ..) => {
                            calendar.committees.contains_key(committee)
                        }
                        Record::Accepted(list, work) => calendar
                            .lists
                            .get(list)
                            .is_some_and(|list| list.works.contains_key(work)),
                        _ => true,
                    };
                    check(known, Code::Reference)?;
                    block.records.push(record);
                }
                _ => return Err(Code::Order),
            }
        }
    }
    Ok(())
}
