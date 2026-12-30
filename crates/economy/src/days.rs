//! Календарь реестра, итоги комитетов и закрытие суток: docs/d3/a14-t07-format.md#days,
//! правила — docs/d3/a14-economy.md#close-day и #day-report.

use std::collections::BTreeMap;

use crate::Code;
use crate::books::Books;
use crate::input::{Close, Profile, REGISTRY};
use crate::years::{self, DAYS, YEARS};

/// Секунд в сутках. Это правило A14, а не число профиля; столько же ждут пропавший итог.
const DAY: u128 = 86400;

/// Строки календаря из входа.
#[derive(Clone)]
pub struct Calendar<'a> {
    pub height: u128,
    pub time: u128,
    pub year_supply: u128,
    /// Первые незакрытые сутки.
    pub day: u128,
    pub wait: u128,
    pub committees: BTreeMap<&'a str, Committee>,
    pub lists: BTreeMap<&'a str, List<'a>>,
    pub frozen: bool,
    /// Сжигание итогов, записанных после прошлого закрытия.
    pub pending: u128,
    /// Сжигание самого реестра после прошлого закрытия.
    pub own: u128,
}

#[derive(Clone)]
pub struct Committee {
    pub start: u128,
    /// Номер и сутки итога у самого комитета.
    pub number: u128,
    pub day: u128,
    /// То же у реестра.
    pub recorded: (u128, u128),
    /// Сжигание после последнего итога.
    pub burned: u128,
    /// Отдал последний диапазон.
    pub gone: bool,
}

#[derive(Clone)]
pub struct List<'a> {
    pub deadline: u128,
    /// Работа → исполнитель, баллы, «снимок принят».
    pub works: BTreeMap<&'a str, (&'a str, u128, bool)>,
    /// Высота первого блока реестра после срока сдачи.
    pub first: Option<u128>,
    /// Уже вошёл в закрытие.
    pub done: bool,
}

#[derive(Clone)]
pub struct Block<'a> {
    pub height: u128,
    pub time: u128,
    pub closing: Option<Closing<'a>>,
    pub records: Vec<Record<'a>>,
}

#[derive(Clone)]
pub struct Closing<'a> {
    pub days: u128,
    pub seats: Vec<(&'a str, u128)>,
    /// Строки `paid`, которые заявил ведущий.
    pub claims: Vec<String>,
}

#[derive(Clone, Copy)]
pub enum Record<'a> {
    /// Комитет, номер, сутки, сжигание.
    Report(&'a str, u128, u128, u128),
    Accepted(&'a str, &'a str),
    Freeze,
    Handover,
    Cancel,
    Restored,
}

impl Calendar<'_> {
    /// Наибольшие готовые подряд сутки года первых незакрытых.
    fn ready(&self) -> Option<u128> {
        let year_end = self.day.div_ceil(DAYS) * DAYS;
        let ended = (self.time / DAY).min(year_end).min(DAYS * YEARS);
        let reported = |d: u128| {
            self.committees.values().all(|c| {
                c.gone || DAY * d <= c.start || c.recorded.1 >= d || self.time >= DAY * (d + 1)
            })
        };
        (self.day..=ended).take_while(|d| reported(*d)).last()
    }
}

impl<'a> Books<'a> {
    fn calendar(&mut self) -> Result<&mut Calendar<'a>, Code> {
        // Чтение пускает события календаря только вместе со строкой `calendar`.
        self.calendar.as_mut().ok_or(Code::State)
    }

    /// Копит сжигание для итога комитета или реестра.
    pub(crate) fn burn(&mut self, committee: &str, amount: u128) {
        let Some(calendar) = &mut self.calendar else {
            return;
        };
        if committee == REGISTRY {
            calendar.own += amount;
        } else if let Some(c) = calendar.committees.get_mut(committee) {
            c.burned += amount;
        }
    }

    /// Неверный блок ничего не меняет.
    pub(crate) fn block(&mut self, profile: &Profile, block: &Block<'a>) -> Result<String, Code> {
        let calendar = self.calendar()?;
        if block.height <= calendar.height || block.time <= calendar.time {
            return Err(Code::State);
        }
        let mut next = self.clone();
        match next.apply(profile, block)? {
            Ok(out) => {
                *self = next;
                Ok(out)
            }
            Err(reason) => Ok(format!("block {} invalid {reason}\n", block.height)),
        }
    }

    /// Внешняя ошибка — отказ всего входа, внутренняя — причина неверности блока.
    fn apply(
        &mut self,
        profile: &Profile,
        block: &Block<'a>,
    ) -> Result<Result<String, &'static str>, Code> {
        let has = |wanted: fn(&Record) -> bool| block.records.iter().any(wanted);
        let calendar = self.calendar()?;
        (calendar.height, calendar.time) = (block.height, block.time);
        if has(|r| matches!(r, Record::Restored)) {
            calendar.frozen = false;
        }
        for list in calendar.lists.values_mut() {
            if list.first.is_none() && block.time >= list.deadline {
                list.first = Some(block.height);
            }
        }
        let (ready, frozen) = (calendar.ready(), calendar.frozen);
        let mut out = String::new();
        match &block.closing {
            Some(closing) => {
                if frozen {
                    return Ok(Err("FROZEN"));
                }
                if ready != Some(closing.days) {
                    return Ok(Err("DAYS"));
                }
                out = self.close_days(profile, block.height, closing)?;
                if !closing
                    .claims
                    .iter()
                    .all(|claim| out.lines().any(|line| line == claim))
                {
                    return Ok(Err("SUM"));
                }
            }
            None if ready.is_some() && !frozen => return Ok(Err("CLOSE")),
            None => {}
        }
        let calendar = self.calendar()?;
        for record in &block.records {
            match *record {
                Record::Report(committee, number, day, burned) => {
                    let c = calendar.committees.get_mut(committee).ok_or(Code::State)?;
                    let next = c.recorded.0 + 1;
                    let answer = if number < next {
                        "recorded".into()
                    } else if number > next {
                        format!("need {next}")
                    } else {
                        c.recorded = (number, c.recorded.1.max(day));
                        calendar.pending += burned;
                        "taken".into()
                    };
                    out += &format!("report {committee} {number} {answer}\n");
                }
                Record::Accepted(list, work) => {
                    let work = calendar
                        .lists
                        .get_mut(list)
                        .and_then(|list| list.works.get_mut(work));
                    work.ok_or(Code::State)?.2 = true;
                }
                Record::Freeze | Record::Handover | Record::Cancel | Record::Restored => {}
            }
        }
        if has(|r| matches!(r, Record::Handover | Record::Cancel)) {
            calendar.frozen = false;
        }
        if has(|r| matches!(r, Record::Freeze)) {
            calendar.frozen = true;
        }
        let ended = calendar.time / DAY;
        out += &format!("block {} ok {} {ended}\n", block.height, calendar.day);
        Ok(Ok(out))
    }

    /// Квота готовых суток, накопленное сжигание и списки, которым пора, — в обычное `close`.
    fn close_days(
        &mut self,
        profile: &Profile,
        height: u128,
        closing: &Closing<'a>,
    ) -> Result<String, Code> {
        let calendar = self.calendar()?;
        let (first, last) = (calendar.day, closing.days);
        let quota = years::span(calendar.year_supply, first, last);
        let burned = calendar.pending + calendar.own;
        let (mut works, mut done) = (0, BTreeMap::new());
        for list in calendar.lists.values_mut() {
            if list.done || list.first.is_none_or(|at| height < at + calendar.wait) {
                continue;
            }
            list.done = true;
            for &(key, points, accepted) in list.works.values() {
                works += points;
                if accepted {
                    *done.entry(key).or_default() += points;
                }
            }
        }
        (calendar.pending, calendar.own, calendar.day) = (0, 0, last + 1);
        let close = Close {
            quota,
            burned,
            works,
            validators: closing.seats.clone(),
            workers: done.into_iter().collect(),
        };
        let out = self.close(profile, &close)?;
        if last.is_multiple_of(DAYS) {
            let supply = self.supply;
            self.calendar()?.year_supply = supply;
        }
        Ok(format!("closed {first} {last} {quota} {burned}\n{out}"))
    }

    /// Блок комитета: docs/d3/a14-economy.md#day-report.
    pub(crate) fn seal(
        &mut self,
        committee: &'a str,
        time: u128,
        report: Option<(u128, u128, u128)>,
    ) -> Result<String, Code> {
        let ended = time / DAY;
        let c = self.calendar()?.committees.get_mut(committee);
        let c = c.ok_or(Code::State)?;
        let new = DAY * ended > c.start;
        let good = !c.gone
            && match report {
                None => !(new && ended > c.day),
                Some(report) => new && ended >= c.day && report == (c.number + 1, ended, c.burned),
            };
        if good && let Some((number, day, _)) = report {
            (c.number, c.day, c.burned) = (number, day, 0);
            // В том же блоке открывают сбор всей начисленной комиссии.
            if self.owes(committee) && !self.open.contains_key(committee) {
                self.collect(committee)?;
            }
        }
        Ok(format!("seal {committee} {}\n", verdict(good)))
    }

    /// Роспуск: неучтённого у отдающего не остаётся.
    pub(crate) fn boundary(&mut self, from: &str, to: &str) -> Result<String, Code> {
        let clean = !self.owes(from) && !self.open.contains_key(from);
        let committees = &mut self.calendar()?.committees;
        let there = committees.get(to).is_some_and(|c| !c.gone);
        let c = committees.get_mut(from).ok_or(Code::State)?;
        let good = clean && there && from != to && !c.gone && c.burned == 0;
        let good = good && c.recorded.0 == c.number;
        c.gone |= good;
        Ok(format!("boundary {from} {to} {}\n", verdict(good)))
    }

    fn owes(&self, committee: &str) -> bool {
        self.accrued
            .get(committee)
            .is_some_and(|fee| *fee != (0, 0))
    }
}

fn verdict(good: bool) -> &'static str {
    if good { "ok" } else { "invalid" }
}
