//! Программа `p0`: docs/d4/a19-verification.md#commands.

use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::{env, fs};

use integration_tests::runs::{self, INVALID, Second};

const FOLDER: &str = "cases";
const USAGE: &str = "команды: seed Y1 <seed>, set Y1 <от> <до>, replay <файл>, shrink <файл>. Числа — от 0 до 2^64 - 1 без знака и ведущего нуля";

fn main() -> ExitCode {
    let mut err = io::stderr();
    let code = command(&mut io::stdout(), &mut err).unwrap_or_else(|error| {
        // Если закрыт и stderr, сказать об ошибке некому: остаётся код.
        let _ = writeln!(err, "{error}");
        INVALID
    });
    ExitCode::from(code)
}

fn command(out: &mut dyn Write, err: &mut dyn Write) -> io::Result<u8> {
    let folder = Path::new(FOLDER);
    let args: Vec<_> = env::args_os().skip(1).collect();
    let args: Option<Vec<_>> = args.iter().map(|arg| arg.to_str()).collect();
    match args.as_deref() {
        Some(["seed", "Y1", seed]) if let Some(seed) = number(seed) => {
            runs::seed(&runs::input(seed), folder, out, err)
        }
        Some(["set", "Y1", from, to])
            if let (Some(from), Some(to)) = (number(from), number(to)) =>
        {
            runs::set(from..=to, runs::input, second, folder, out, err)
        }
        Some(["replay", file]) => runs::replay(&fs::read_to_string(file)?, folder, out, err),
        Some(["shrink", file]) => runs::shrink(&fs::read_to_string(file)?, folder, out, err),
        _ => {
            writeln!(err, "{USAGE}")?;
            Ok(INVALID)
        }
    }
}

/// Только та запись числа, которую дал бы сам вывод: `+5` и `007` не подходят.
fn number(text: &str) -> Option<u64> {
    let number: u64 = text.parse().ok()?;
    (number.to_string() == text).then_some(number)
}

/// Тот же seed в другом процессе.
fn second(seed: u64) -> io::Result<Second> {
    let output = Command::new(env::current_exe()?)
        .args(["seed", "Y1", &seed.to_string()])
        .stderr(Stdio::inherit())
        .output()?;
    Ok(Second {
        stdout: output.stdout,
        code: output.status.code(),
    })
}
