//! Команды `seed`, `set`, `replay` и `shrink`: docs/d4/a19-verification.md#commands.
//! Вход по seed, второй запуск и папку дают параметрами: у верной модели провала нет,
//! и тест подставляет его сам. Разбор аргументов — в `src/bin/p0.rs`.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::{fs, process};

use simulator::fates::Mode;
use simulator::input::{Expect, Fault, Heights, Input};
use simulator::random::{SplitMix64, draw_run};
use simulator::sha256;
use simulator::trace;
use types::{Amount, Height, Label, Number, Profile};

use crate::classes::CLASSES;
use crate::shrink::minimal;
use crate::verdict::{Reason, Run, Verdict, conduct};

/// Код, когда прогона нет или верить ему нельзя.
pub const INVALID: u8 = 3;
/// Меньше стольких прогонов у класса — набор «не завершён».
const ENOUGH: u64 = 10;
/// Seed набора ORV-02.
const ORV02: RangeInclusive<u64> = 1..=1000;

/// Вход прогона ORV-02: docs/d4/a19-verification.md#orv02.
pub fn input(seed: u64) -> Input {
    let number = |value| Number::new(value).expect("не больше MAX");
    let m1 = |units| Amount::new(Profile::M1, units).expect("не больше MAX");
    let drawn = draw_run(&mut SplitMix64::new(seed));
    let stops = drawn.stops.into_iter().map(Fault::Stop);
    Input {
        scenario: Label::new(&format!("Y1_{seed}")).expect("не длиннее метки"),
        profile: Profile::M1,
        seed: Some(seed),
        a: m1(100),
        b: m1(7),
        height: Height(number(40)),
        no_credit: Vec::new(),
        heights: Heights::Y1,
        ops: drawn.ops.into(),
        requests: Vec::new(),
        decisions: Vec::new(),
        faults: stops.chain(drawn.quorum.map(Fault::Quorum)).collect(),
        injects: Vec::new(),
        control: None,
        expects: vec![Expect::AllClosed],
        max_steps: 5000,
        max_ticks: 5000,
    }
}

/// Один прогон в розыгрыше. Ответ — код выхода.
pub fn seed(
    input: &Input,
    folder: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let run = conduct(input, Mode::Draw);
    let trace = text(&run);
    explain(&run.verdict, err)?;
    if run.verdict != Verdict::Passed {
        keep(folder, input, trace, err)?;
    }
    writeln!(out, "{trace}sha256={}", sha256::hex(trace.as_bytes()))?;
    Ok(run.verdict.exit())
}

/// Повтор файла с трассой или только с её «Входом».
pub fn replay(
    file: &str,
    folder: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let Some(input) = read(file, err)? else {
        return Ok(INVALID);
    };
    let run = conduct(&input, Mode::Replay);
    let trace = text(&run);
    let (given, now) = (trace::parts(file).1, trace::parts(trace).1);
    let course = match given {
        "" => "absent",
        _ if given == now => "equal",
        _ => "different",
    };
    explain(&run.verdict, err)?;
    let mut verdict = run.verdict.clone();
    if course == "different" {
        verdict = Verdict::Invalid(Reason::Trace);
        explain(&verdict, err)?;
    }
    if verdict != Verdict::Passed && trace != file {
        keep(folder, &input, trace, err)?;
    }
    let sum = sha256::hex(trace.as_bytes());
    writeln!(out, "{}\nsha256={sum}\ncourse={course}", last(trace))?;
    Ok(verdict.exit())
}

/// Сокращает трассу сбоя: docs/d4/a19-verification.md#shrink. Ответ — код минимальной трассы.
pub fn shrink(
    file: &str,
    folder: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let Some(input) = read(file, err)? else {
        return Ok(INVALID);
    };
    let run = conduct(&input, Mode::Replay);
    let trace = text(&run);
    let given = trace::parts(file).1;
    if !given.is_empty() && given != trace::parts(trace).1 {
        explain(&Verdict::Invalid(Reason::Trace), err)?;
        return Ok(INVALID);
    }
    let Some(minimal) = minimal(&input, |input| conduct(input, Mode::Replay).failure) else {
        explain(&run.verdict, err)?;
        if run.verdict == Verdict::Passed {
            writeln!(err, "сбоя нет: прогон пройден")?;
        }
        return Ok(INVALID);
    };
    let least = conduct(&minimal.input, Mode::Replay);
    let small = text(&least);
    if trace != file {
        keep(folder, &input, trace, err)?;
    }
    if small != trace {
        keep(folder, &input, small, err)?;
    }
    writeln!(
        out,
        "{}\nsha256={}\nМинимальна по одному элементу: попыток {}, удач {}.",
        last(small),
        sha256::hex(small.as_bytes()),
        minimal.attempts,
        minimal.successes
    )?;
    Ok(least.verdict.exit())
}

/// «Вход» файла. Если его нет, причина уже названа.
fn read(file: &str, err: &mut dyn Write) -> io::Result<Option<Input>> {
    match trace::input(file) {
        Ok(input) => Ok(Some(input)),
        Err(error) => {
            explain(&Verdict::Invalid(Reason::Input(error)), err)?;
            Ok(None)
        }
    }
}

/// Чем кончился второй запуск: весь stdout команды `seed` и код выхода.
pub struct Second {
    pub stdout: Vec<u8>,
    pub code: Option<i32>,
}

/// Набор seed, каждый дважды. Ответ — код набора: docs/d4/a19-verification.md#set-verdict.
pub fn set(
    seeds: RangeInclusive<u64>,
    input: impl Fn(u64) -> Input,
    mut second: impl FnMut(u64) -> io::Result<Second>,
    folder: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    if seeds.is_empty() {
        writeln!(err, "в диапазоне нет ни одного seed")?;
        return Ok(INVALID);
    }
    let mut tally = Tally::default();
    for seed in seeds.clone() {
        let input = input(seed);
        let run = conduct(&input, Mode::Draw);
        let trace = text(&run);
        let sum = sha256::hex(trace.as_bytes());
        let compared = compare(&run, trace, second(seed));
        if let Verdict::Invalid(reason) = &run.verdict {
            writeln!(err, "seed={seed}: {reason}")?;
        }
        if let Err(differs) = &compared {
            writeln!(err, "seed={seed}: {}", differs.reason)?;
        }
        if run.verdict != Verdict::Passed || compared.is_err() {
            keep(folder, &input, trace, err)?;
        }
        if let Err(Differs {
            trace: Some(other), ..
        }) = &compared
        {
            keep(folder, &input, other, err)?;
        }
        let same = compared
            .as_ref()
            .map_or_else(|differs| differs.same, |()| true);
        let word = if same { "yes" } else { "no" };
        writeln!(out, "seed={seed} {} sha256={sum} same={word}", last(trace))?;
        tally.add(&run, compared.is_ok(), same);
    }
    tally.report(out)?;
    if seeds != ORV02 {
        writeln!(out, "Это не набор ORV-02: в нём seed 1–1000.")?;
    }
    Ok(tally.exit())
}

/// Почему второй запуск не подтвердил первый.
struct Differs {
    reason: String,
    /// Трассы равны, а не сошлось другое.
    same: bool,
    /// Другая трасса, если она дошла целой.
    trace: Option<String>,
}

fn compare(run: &Run, trace: &str, second: io::Result<Second>) -> Result<(), Differs> {
    let differs = |reason: &str| Differs {
        reason: reason.to_owned(),
        same: false,
        trace: None,
    };
    let second = second.map_err(|error| differs(&format!("второй процесс не запущен: {error}")))?;
    let stdout = String::from_utf8(second.stdout).unwrap_or_default();
    let (other, sum) = stdout
        .strip_suffix('\n')
        .and_then(|body| body.rsplit_once("\nsha256="))
        .ok_or_else(|| differs("второй процесс не напечатал сумму"))?;
    let other = format!("{other}\n");
    if sha256::hex(other.as_bytes()) != sum {
        return Err(differs("у второго процесса другая сумма"));
    }
    if other != trace {
        return Err(Differs {
            trace: Some(other),
            ..differs("у второго процесса другая трасса")
        });
    }
    if second.code != Some(run.verdict.exit().into()) {
        return Err(Differs {
            same: true,
            ..differs("у второго процесса другой код")
        });
    }
    Ok(())
}

#[derive(Default)]
struct Tally {
    runs: u64,
    /// По коду выхода. Прогон, который второй запуск не подтвердил, — «недействителен».
    verdicts: [u64; 4],
    same: u64,
    steps: u64,
    classes: BTreeMap<&'static str, u64>,
}

impl Tally {
    fn add(&mut self, run: &Run, confirmed: bool, same: bool) {
        let exit = if confirmed {
            run.verdict.exit()
        } else {
            INVALID
        };
        self.runs += 1;
        self.verdicts[usize::from(exit)] += 1;
        self.same += u64::from(same);
        self.steps += run.steps;
        for class in &run.classes {
            *self.classes.entry(class).or_default() += 1;
        }
    }

    fn count(&self, class: &str) -> u64 {
        self.classes.get(class).copied().unwrap_or(0)
    }

    /// Классы, которых мало.
    fn rare(&self) -> Vec<&'static str> {
        let few = |class: &&str| self.count(class) < ENOUGH;
        CLASSES.into_iter().filter(few).collect()
    }

    fn exit(&self) -> u8 {
        if self.verdicts[0] < self.runs {
            1
        } else if !self.rare().is_empty() {
            2
        } else {
            0
        }
    }

    fn report(&self, out: &mut dyn Write) -> io::Result<()> {
        let [passed, violation, incomplete, invalid] = self.verdicts;
        writeln!(
            out,
            "runs={} passed={passed} violation={violation} incomplete={incomplete} invalid={invalid} same={} steps={}",
            self.runs, self.same, self.steps
        )?;
        for class in CLASSES {
            writeln!(out, "class={class} runs={}", self.count(class))?;
        }
        let words = match self.exit() {
            0 => "Условия 1–3 выполнены.".to_owned(),
            1 => "Набор не пройден.".to_owned(),
            _ => format!(
                "Набор не завершён, меньше {ENOUGH} прогонов у классов: {}.",
                self.rare().join(", ")
            ),
        };
        writeln!(
            out,
            "exit={} {words} Условие 4, намеренные дефекты, программа не проверяет.",
            self.exit()
        )
    }
}

/// Трасса прогона, у которого вход прочитан.
pub(crate) fn text(run: &Run) -> &str {
    run.trace.as_deref().expect("вход прочитан, трасса есть")
}

pub(crate) fn last(trace: &str) -> &str {
    trace.lines().last().expect("трасса кончается вердиктом")
}

fn explain(verdict: &Verdict, err: &mut dyn Write) -> io::Result<()> {
    match verdict {
        Verdict::Invalid(reason) => writeln!(err, "недействителен: {reason}"),
        _ => Ok(()),
    }
}

/// Сохраняет трассу и называет команду повтора. Ошибка сохранения вердикт не меняет.
pub(crate) fn keep(
    folder: &Path,
    input: &Input,
    trace: &str,
    err: &mut dyn Write,
) -> io::Result<()> {
    match save(folder, input.scenario.as_str(), trace) {
        Ok(path) => writeln!(
            err,
            "трасса: {0}\nповтор: cargo run --locked -p integration-tests --bin p0 -- replay {0}",
            path.display()
        ),
        Err(error) => writeln!(err, "трасса не сохранена: {error}"),
    }
}

fn save(folder: &Path, scenario: &str, trace: &str) -> io::Result<PathBuf> {
    let sum = sha256::hex(trace.as_bytes());
    let path = folder.join(format!("{scenario}_{}.trace", &sum[..8]));
    match fs::read(&path) {
        Ok(ready) if ready == trace.as_bytes() => return Ok(path),
        Ok(_) => {
            let words = format!("{} уже есть, и содержание другое", path.display());
            return Err(io::Error::new(io::ErrorKind::AlreadyExists, words));
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    fs::create_dir_all(folder)?;
    let draft = path.with_extension(format!("{}.tmp", process::id()));
    fs::write(&draft, trace)?;
    fs::rename(&draft, &path)?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tally(rare: u64) -> Tally {
        let mut classes: BTreeMap<_, _> = CLASSES.into_iter().map(|class| (class, 10)).collect();
        classes.insert("STOP_D5", rare);
        Tally {
            runs: 20,
            verdicts: [20, 0, 0, 0],
            same: 20,
            steps: 100,
            classes,
        }
    }

    /// AC-5: 10 прогонов у класса хватает, 9 — нет, а провал сильнее нехватки.
    #[test]
    fn the_set_needs_every_run_and_ten_runs_of_every_class() {
        assert_eq!(tally(10).exit(), 0);
        assert_eq!(tally(9).exit(), 2);
        assert_eq!(tally(9).rare(), ["STOP_D5"]);
        for code in 1..4 {
            for rare in [9, 10] {
                let mut failed = tally(rare);
                failed.verdicts[0] -= 1;
                failed.verdicts[code] += 1;
                assert_eq!(failed.exit(), 1, "{code} {rare}");
            }
        }
        let mut absent = tally(10);
        absent.classes.remove("COPY");
        assert_eq!((absent.exit(), absent.rare()), (2, vec!["COPY"]));
    }

    #[test]
    fn the_words_of_the_set_name_its_code() {
        let words = |tally: Tally| {
            let mut out = Vec::new();
            tally.report(&mut out).unwrap();
            let out = String::from_utf8(out).unwrap();
            out.lines().last().unwrap().to_owned()
        };
        let four = " Условие 4, намеренные дефекты, программа не проверяет.";
        let full = words(tally(10));
        assert_eq!(full, format!("exit=0 Условия 1–3 выполнены.{four}"));
        let rare = "exit=2 Набор не завершён, меньше 10 прогонов у классов: STOP_D5.";
        assert_eq!(words(tally(9)), format!("{rare}{four}"));
        let mut failed = tally(10);
        failed.verdicts = [19, 0, 1, 0];
        assert_eq!(words(failed), format!("exit=1 Набор не пройден.{four}"));
    }
}
