//! Программа `t07`: вход из stdin, ответ в stdout. docs/d3/a14-t07-format.md.

use std::io::{self, Read, Write};
use std::process::ExitCode;

fn main() -> io::Result<ExitCode> {
    let mut input = Vec::new();
    io::stdin().read_to_end(&mut input)?;
    let (text, code) = match economy::answer(&input) {
        Ok(text) => (text, ExitCode::SUCCESS),
        Err(refusal) => (format!("{refusal}\n"), ExitCode::from(1)),
    };
    io::stdout().write_all(text.as_bytes())?;
    Ok(code)
}
