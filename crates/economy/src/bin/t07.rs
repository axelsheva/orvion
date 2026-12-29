//! Программа `t07`: вход из stdin, ответ в stdout. docs/d3/a14-t07-format.md.

use std::io::{self, Read, Write};
use std::process::ExitCode;

fn main() -> io::Result<ExitCode> {
    let mut input = Vec::new();
    io::stdin().read_to_end(&mut input)?;
    let (text, code) = respond(&input);
    io::stdout().write_all(text.as_bytes())?;
    Ok(ExitCode::from(code))
}

/// Вывод и код завершения. При отказе вывод — одна строка.
fn respond(input: &[u8]) -> (String, u8) {
    match economy::answer(input) {
        Ok(text) => (text, 0),
        Err(refusal) => (format!("{refusal}\n"), 1),
    }
}

#[cfg(test)]
mod tests {
    use super::respond;

    #[test]
    fn refusal_is_one_line_and_code_1() {
        let input = include_str!("../../../../docs/d3/a14-t07.txt");
        let (text, code) = respond(input.as_bytes());
        assert!(code == 0 && text.starts_with("points P1 300\n"));
        let spent = format!("{input}charge c1 99999999999999 0\n");
        let line = spent.lines().count();
        let expected = (format!("refused {line} STATE charge\n"), 1);
        assert_eq!(respond(spent.as_bytes()), expected);
    }
}
