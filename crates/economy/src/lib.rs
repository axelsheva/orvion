//! Расчёт раздачи, выпуска, начисления и сумм, а также закрытия суток, залога и закрытия права
//! по правилам docs/d3/a14-economy.md.
//!
//! Вход и вывод задаёт docs/d3/a14-t07-format.md. Числа профиля берут из входа.
//! Вторая реализация для T07 этот код не читает: спор решает документ.

mod bond;
mod books;
mod days;
mod input;
mod launch;
mod right;
#[cfg(test)]
mod tests;
mod years;

use std::fmt;

use input::{Part, Request};

/// Код отказа: docs/d3/a14-t07-format.md#refusals.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Code {
    Form,
    Order,
    Range,
    Repeat,
    Reference,
    State,
    Overflow,
    Sum,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Refusal {
    pub line: usize,
    pub code: Code,
    /// Первое слово строки, `end` или `?`.
    pub word: &'static str,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let code = match self.code {
            Code::Form => "FORM",
            Code::Order => "ORDER",
            Code::Range => "RANGE",
            Code::Repeat => "REPEAT",
            Code::Reference => "REFERENCE",
            Code::State => "STATE",
            Code::Overflow => "OVERFLOW",
            Code::Sum => "SUM",
        };
        write!(f, "refused {} {code} {}", self.line, self.word)
    }
}

/// Весь ответ на файл входа.
pub fn answer(bytes: &[u8]) -> Result<String, Refusal> {
    let input = input::read(bytes)?;
    let profile = &input.profile;
    let mut out = String::new();
    let mut started = None;
    if let Some((line, launch)) = &input.launch {
        let at = |code| Refusal {
            line: *line,
            code,
            word: "launch",
        };
        let result = launch::count(profile, launch).map_err(at)?;
        out += &result.to_string();
        started = Some(result);
    }
    // Чтение уже проверило, что запуск, который называют ниже, в файле есть.
    let supply = |given: Option<u128>| {
        given
            .or(started.as_ref().and_then(|result| result.supply))
            .ok_or(Code::State)
    };
    for (line, request) in &input.requests {
        let (word, text) = match *request {
            Request::Years(given, burn) => (
                "years",
                supply(given).and_then(|s| years::table(profile, s, burn)),
            ),
            Request::Quota(given, first, last) => (
                "quota",
                supply(given).and_then(|s| years::quota(profile, s, first, last)),
            ),
            Request::Share(orders, issued, fees) => {
                ("share", Ok(years::share(orders, issued, fees)))
            }
            Request::Burned(supply, rest) => ("burned", Ok(format!("burned {}\n", supply - rest))),
        };
        out += &text.map_err(|code| Refusal {
            line: *line,
            code,
            word,
        })?;
    }
    if let Some((line, state)) = &input.state {
        out += &books::run(profile, *line, state, started.as_ref())?;
    }
    for part in &input.parts {
        out += &match part {
            Part::Bond(bond) => bond::run(profile, bond)?,
            Part::Right(right) => right::run(profile, right)?,
        };
    }
    Ok(out)
}

/// Сумма или результат не больше MAX профиля.
fn within(value: u128, max: u128) -> Result<u128, Code> {
    if value > max {
        Err(Code::Overflow)
    } else {
        Ok(value)
    }
}
