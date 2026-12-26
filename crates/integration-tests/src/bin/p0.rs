//! Программа `p0`: docs/d4/a19-verification.md#commands.

use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};
use std::{env, fs};

use integration_tests::measure::{self, FIRST, Kind, MARK, Machine, Usage, Window};
use integration_tests::runs::{self, INVALID, Second};
use integration_tests::verdict::conduct;

const FOLDER: &str = "cases";
const USAGE: &str = "команды: seed Y1 <seed>, set Y1 <от> <до>, replay <файл>, shrink <файл>, window <I1|I2|I3> <прогрев, с> <окно, с>, measure <I1|I2|I3> <прогрев, с> <окно, с> <окно, с>…. Числа — от 0 до 2^64 - 1 без знака и ведущего нуля";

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
        Some(["window", kind, warmup, length])
            if let (Some(kind), Some(warmup), Some(length @ 1..)) =
                (Kind::from_code(kind), number(warmup), number(length)) =>
        {
            let start = Instant::now();
            let machine = Machine {
                now: &|| start.elapsed(),
                usage: &Usage::read,
            };
            let plan = Window {
                kind,
                first: FIRST,
                warmup: Duration::from_secs(warmup),
                length: Duration::from_secs(length),
                mark: MARK,
            };
            measure::window(&plan, &machine, &conduct, folder, out, err)
        }
        // Одно окно сверять не с чем.
        Some(["measure", kind, warmup, windows @ ..])
            if let (Some(kind), Some(warmup), Some(windows @ [_, _, ..])) = (
                Kind::from_code(kind),
                number(warmup),
                windows
                    .iter()
                    .map(|length| number(length).filter(|length| *length > 0))
                    .collect::<Option<Vec<_>>>()
                    .as_deref(),
            ) =>
        {
            measure::series(
                windows,
                &mut |length, line| child(kind, warmup, length, line),
                out,
            )
        }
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

/// Одно окно в другом процессе. Его строки идут дальше сразу: обрыв серии их не теряет.
fn child(
    kind: Kind,
    warmup: u64,
    length: u64,
    line: &mut dyn FnMut(&str) -> io::Result<()>,
) -> io::Result<Option<i32>> {
    let mut child = Command::new(env::current_exe()?)
        .args([
            "window",
            kind.code(),
            &warmup.to_string(),
            &length.to_string(),
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .spawn()?;
    let stdout = child.stdout.take().expect("вывод забирают в канал");
    for text in BufReader::new(stdout).lines() {
        line(&text?)?;
    }
    Ok(child.wait()?.code())
}
