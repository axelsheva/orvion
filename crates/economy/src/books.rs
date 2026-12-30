//! Остатки сети, события и сверка сумм: docs/d3/a14-economy.md#charge, docs/d3/a14-economy.md#purses,
//! docs/d3/a14-economy.md#check.

use std::collections::BTreeMap;

use crate::days::Calendar;
use crate::input::{Close, Event, Profile, REGISTRY, State};
use crate::launch::Started;
use crate::{Code, Refusal, within};

/// Остаток базы и надбавка. По одной сумме их не разделить.
type Fee = (u128, u128);

#[derive(Clone, Default)]
pub(crate) struct Books<'a> {
    pub(crate) calendar: Option<Calendar<'a>>,
    pub(crate) supply: u128,
    /// Сжигание, которое ещё не вошло в закрытие.
    burned: u128,
    free: u128,
    bound: u128,
    stake: u128,
    vote: u128,
    seized: u128,
    validators: u128,
    work: u128,
    pub(crate) accrued: BTreeMap<&'a str, Fee>,
    /// Открытые сборы. Их деньги уже стоят в `bound`.
    pub(crate) open: BTreeMap<&'a str, Fee>,
}

pub fn run<'a>(
    profile: &Profile,
    line: usize,
    state: &State<'a>,
    started: Option<&Started>,
) -> Result<String, Refusal> {
    let first = |code| Refusal {
        line,
        code,
        word: "state",
    };
    let mut books = Books::begin(state, started).map_err(first)?;
    books.check().map_err(first)?;
    let mut out = books.line();
    for (line, event) in &state.events {
        let (word, done) = match event {
            Event::Charge(committee, base, extra) => {
                ("charge", books.charge(committee, *base, *extra))
            }
            Event::Collect(committee) => ("collect", books.collect(committee)),
            Event::Collected(committee) => ("collected", books.collected(profile, committee)),
            Event::Returned(committee) => ("returned", books.returned(committee)),
            Event::Seize(amount) => ("seize", books.seize(*amount)),
            Event::Close(close) => ("close", books.close(profile, close)),
            Event::Block(block) => ("block", books.block(profile, block)),
            Event::Seal(committee, time, report) => ("seal", books.seal(committee, *time, *report)),
            Event::Boundary(from, to) => ("boundary", books.boundary(from, to)),
        };
        let refuse = |code| Refusal {
            line: *line,
            code,
            word,
        };
        out += &done.map_err(refuse)?;
        books.check().map_err(refuse)?;
        out += &books.line();
    }
    Ok(out)
}

fn take(from: &mut u128, amount: u128) -> Result<(), Code> {
    *from = from.checked_sub(amount).ok_or(Code::State)?;
    Ok(())
}

impl<'a> Books<'a> {
    fn begin(state: &State<'a>, started: Option<&Started>) -> Result<Self, Code> {
        let mut books = Books::default();
        if let Some(
            [
                supply,
                burned,
                free,
                bound,
                stake,
                vote,
                seized,
                validators,
                work,
            ],
        ) = state.given
        {
            books = Books {
                supply,
                burned,
                free,
                bound,
                stake,
                vote,
                seized,
                validators,
                work,
                ..books
            };
        } else {
            let started = started
                .filter(|started| !started.members.is_empty())
                .ok_or(Code::State)?;
            books.supply = started.supply.ok_or(Code::State)?;
            books.stake = started.stakes;
            books.free = books.supply - books.stake;
        }
        books.calendar = state.calendar.clone();
        books.accrued = state
            .accrued
            .iter()
            .map(|(name, rest, extra)| (*name, (*rest, *extra)))
            .collect();
        Ok(books)
    }

    fn accrued(&self) -> u128 {
        self.accrued
            .values()
            .map(|(rest, extra)| rest + extra)
            .sum()
    }

    /// S − сжигание не в закрытии = сумма всех остатков. Стороны считают порознь.
    fn check(&self) -> Result<(), Code> {
        let rest = self.free
            + self.bound
            + self.stake
            + self.vote
            + self.seized
            + self.accrued()
            + self.validators
            + self.work;
        if self.supply.checked_sub(self.burned) == Some(rest) {
            Ok(())
        } else {
            Err(Code::Sum)
        }
    }

    fn line(&self) -> String {
        let Books {
            supply,
            burned,
            free,
            bound,
            stake,
            vote,
            seized,
            validators,
            work,
            ..
        } = self;
        let accrued = self.accrued();
        format!(
            "state {supply} {burned} {free} {bound} {stake} {vote} {seized} {accrued} {validators} {work}\n"
        )
    }

    fn charge(&mut self, committee: &'a str, base: u128, extra: u128) -> Result<String, Code> {
        take(&mut self.free, base + extra)?;
        let burned = base / 2;
        let rest = base - burned;
        self.burned += burned;
        self.burn(committee, burned);
        self.accrue(committee, (rest, extra));
        Ok(format!(
            "charged {} {burned} {rest} {extra}\n",
            base + extra
        ))
    }

    fn accrue(&mut self, committee: &'a str, (rest, extra): Fee) {
        let own = self.accrued.entry(committee).or_default();
        *own = (own.0 + rest, own.1 + extra);
    }

    pub(crate) fn collect(&mut self, committee: &'a str) -> Result<String, Code> {
        let fee = self.accrued.get(committee).copied().unwrap_or_default();
        if fee == (0, 0) || self.open.contains_key(committee) {
            return Err(Code::State);
        }
        self.accrued.remove(committee);
        self.open.insert(committee, fee);
        self.bound += fee.0 + fee.1;
        Ok(String::new())
    }

    /// Конец сбора: деньги уходят из связанного.
    fn end(&mut self, committee: &str) -> Result<Fee, Code> {
        let fee = self.open.remove(committee).ok_or(Code::State)?;
        take(&mut self.bound, fee.0 + fee.1)?;
        Ok(fee)
    }

    fn collected(&mut self, profile: &Profile, committee: &str) -> Result<String, Code> {
        let fee = self.end(committee)?;
        self.fill(profile, fee);
        Ok(String::new())
    }

    fn returned(&mut self, committee: &'a str) -> Result<String, Code> {
        let fee = self.end(committee)?;
        self.accrue(committee, fee);
        Ok(String::new())
    }

    /// Комиссию делят на два кошелька: надбавка вся идёт валидаторам.
    fn fill(&mut self, profile: &Profile, (rest, extra): Fee) {
        let part = rest * profile.beta.0 / profile.beta.1;
        self.validators += part + extra;
        self.work += rest - part;
    }

    fn seize(&mut self, amount: u128) -> Result<String, Code> {
        take(&mut self.stake, amount)?;
        self.seized += amount;
        Ok(String::new())
    }

    pub(crate) fn close(&mut self, profile: &Profile, close: &Close) -> Result<String, Code> {
        take(&mut self.burned, close.burned)?;
        take(&mut self.supply, close.burned)?;
        // Сначала своя комиссия реестра, потом раздача.
        let own = self.accrued.remove(REGISTRY).unwrap_or_default();
        self.fill(profile, own);
        // C из списков по суткам чтение не проверяло; выплаты ниже считают с C не больше max.
        within(close.works, profile.max)?;

        let validators = close.quota * profile.alpha.0 / profile.alpha.1;
        let work = close.quota - validators;
        let weight = within(
            close.validators.iter().map(|(_, weight)| weight).sum(),
            profile.max,
        )?;
        let mut out = String::new();
        let mut issued = 0;
        for (word, list, all, part, purse) in [
            (
                "validator",
                &close.validators,
                weight,
                validators,
                &mut self.validators,
            ),
            ("worker", &close.workers, close.works, work, &mut self.work),
        ] {
            let before = *purse;
            let paid: BTreeMap<_, _> = list
                .iter()
                .map(|(key, own)| (*key, (part * own / all, before * own / all)))
                .collect();
            for (key, (new, old)) in paid {
                issued += new;
                *purse -= old;
                self.free += new + old;
                out += &format!("paid {word} {key} {new} {old}\n");
            }
        }
        self.supply = within(self.supply + issued, profile.max)?;
        Ok(out + &format!("issued {validators} {work} {issued}\n"))
    }
}
