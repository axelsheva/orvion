//! Замеры P0: docs/d4/a19-verification.md#measure. Команды `window` и `measure` — в `src/bin/p0.rs`.
//! Часы, показания процесса, прогон и дочерний процесс дают параметрами: тест подставляет их сам.
//! Память окна не растёт с числом циклов: в суточном окне их десятки миллионов.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::Path;
use std::time::Duration;
use std::{fmt, fs};

use ledger::record::Verdict as Said;
use ledger::record::{Balances, Basis, Binding, Content, Denial, Hold, Posting, Record, Status};
use simulator::fates::Mode;
use simulator::input::Input;
use simulator::leader::Journals;
use simulator::random::operation;
use simulator::sha256;
use types::{Amount, Code, Label, Number, RequestKey};

use crate::runs::{self, INVALID};
use crate::verdict::{Run, Verdict};

/// Первый seed прогрева и каждого окна.
pub const FIRST: u64 = 1_000_001;
/// Через сколько циклов окно печатает отметку.
pub const MARK: u64 = 1_000;
/// Операций в цикле у всех трёх профилей.
const OPS: u64 = 3;
/// Гипотезы устойчивости: рост средней памяти и пик, КиБ.
const GROWTH: f64 = 16.0 * 1024.0;
const PEAK: u64 = 1024 * 1024;

/// Профиль И1, И2 или И3. В команде и метках буква латинская.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    I1,
    I2,
    I3,
}

impl Kind {
    pub fn from_code(code: &str) -> Option<Self> {
        let all = [Self::I1, Self::I2, Self::I3];
        all.into_iter().find(|kind| kind.code() == code)
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::I1 => "I1",
            Self::I2 => "I2",
            Self::I3 => "I3",
        }
    }

    pub fn mode(self) -> Mode {
        match self {
            Self::I1 | Self::I2 => Mode::Calm,
            Self::I3 => Mode::Draw,
        }
    }

    /// Вход цикла. У И3 это вход команды `seed`.
    pub fn input(self, seed: u64) -> Input {
        let mut input = runs::input(seed);
        if self == Self::I3 {
            return input;
        }
        input.faults.clear();
        input.scenario = Label::new(&format!("{}_{seed}", self.code())).expect("не длиннее метки");
        if self == Self::I2 {
            // Ответы генератора по #orv02: от A к B, 59 + 1, 6 + 44, такт, новый ключ.
            input.ops = (1..=3)
                .map(|n| operation(n, None, [0, 59, 6, u64::from(n) - 1, 0]))
                .collect();
        }
        input
    }
}

/// Показания процесса.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Usage {
    pub cpu_ms: u64,
    pub memory_kib: u64,
    pub peak_kib: u64,
}

impl Usage {
    /// Показания этого процесса. Они есть только в Linux.
    pub fn read() -> io::Result<Self> {
        let read = |name: &str| {
            fs::read_to_string(name).map_err(|error| {
                let words = format!("память и время процессора берут из {name}: {error}");
                io::Error::new(error.kind(), words)
            })
        };
        let (stat, status) = (read("/proc/self/stat")?, read("/proc/self/status")?);
        Self::parse(&stat, &status)
            .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "/proc/self не разобран"))
    }

    /// Поля 14 и 15 `stat` — такты по 10 мс: Linux отдаёт программам 100 тактов в секунду.
    fn parse(stat: &str, status: &str) -> Option<Self> {
        // Имя программы в скобках бывает с пробелами и скобками, после него идёт поле 3.
        let mut fields = stat.rsplit_once(')')?.1.split_whitespace().skip(11);
        let mut ticks = || fields.next()?.parse::<u64>().ok();
        let cpu_ms = (ticks()? + ticks()?) * 10;
        let kib = |name| {
            let line = status.lines().find_map(|line| line.strip_prefix(name))?;
            line.trim().strip_suffix(" kB")?.parse().ok()
        };
        Some(Self {
            cpu_ms,
            memory_kib: kib("VmRSS:")?,
            peak_kib: kib("VmHWM:")?,
        })
    }
}

/// Часы и показания, которыми меряют окно.
pub struct Machine<'a> {
    pub now: &'a dyn Fn() -> Duration,
    pub usage: &'a dyn Fn() -> io::Result<Usage>,
}

#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub kind: Kind,
    pub first: u64,
    pub warmup: Duration,
    pub length: Duration,
    pub mark: u64,
}

/// Сколько раз встретилось каждое число.
#[derive(Default)]
struct Histogram(BTreeMap<u64, u64>);

impl Histogram {
    fn add(&mut self, value: u64) {
        *self.0.entry(value).or_default() += 1;
    }

    /// Наименьшее число, не больше которого не меньше `percent` процентов всех.
    fn at(&self, percent: u64) -> u64 {
        let due = (self.0.values().sum::<u64>() * percent).div_ceil(100);
        let mut seen = 0;
        let found = self.0.iter().find(|(_, count)| {
            seen += **count;
            seen >= due
        });
        found.map_or(0, |(value, _)| *value)
    }
}

impl fmt::Display for Histogram {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (half, most, max) = (self.at(50), self.at(95), self.at(100));
        write!(f, "p50={half} p95={most} max={max}")
    }
}

/// Сумма и число показаний памяти за минуту, КиБ.
type Minute = (u64, u64);

fn mean(minutes: &[Minute]) -> f64 {
    let (sum, count) = minutes
        .iter()
        .fold((0, 0), |(sum, count), (s, c)| (sum + s, count + c));
    sum as f64 / count as f64
}

/// Рост средней памяти, КиБ, и устойчивость. `None` — полных минут меньше десяти.
fn stable(full: &[Minute], peak_kib: u64) -> Option<(f64, bool)> {
    if full.len() < 10 || full.iter().any(|(_, count)| *count == 0) {
        return None;
    }
    let growth = mean(&full[full.len() - 5..]) - mean(&full[..5]);
    Some((growth, growth <= GROWTH && peak_kib <= PEAK))
}

/// Частное с таким числом знаков. Делить не на что — прочерк.
fn ratio(all: u64, count: u64, digits: usize) -> String {
    if count == 0 {
        return "-".to_owned();
    }
    format!("{:.digits$}", all as f64 / count as f64)
}

fn mib(kib: f64) -> f64 {
    kib / 1024.0
}

/// Одно окно с прогревом. Ответ — код: 0 — действительно, 1 — есть провал или нет целого цикла.
pub fn window(
    plan: &Window,
    machine: &Machine<'_>,
    conduct: &dyn Fn(&Input, Mode) -> Run,
    folder: &Path,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> io::Result<u8> {
    let Window {
        kind,
        first,
        warmup,
        length,
        mark,
    } = *plan;
    // Если мерить нечем, это видно до прогрева.
    (machine.usage)()?;
    writeln!(
        out,
        "window profile={} first={first} warmup_s={} window_s={} mark={mark}",
        kind.code(),
        warmup.as_secs(),
        length.as_secs()
    )?;
    let mut kept = false;
    let mut cycle = |seed| {
        let input = kind.input(seed);
        let run = conduct(&input, kind.mode());
        // Трассу хранят одну: у неверной модели провалов бывает столько же, сколько циклов.
        if run.verdict != Verdict::Passed && !kept {
            kept = true;
            runs::keep(folder, &input, runs::text(&run), err)?;
        }
        Ok::<_, io::Error>(run)
    };
    let failed = |run: &Run| u64::from(run.verdict != Verdict::Passed);

    let (mut warmed, mut warm_failed) = (0, 0);
    let start = (machine.now)();
    while (machine.now)() - start < warmup {
        warm_failed += failed(&cycle(first + warmed)?);
        warmed += 1;
    }
    writeln!(out, "warmup cycles={warmed} failed={warm_failed}")?;

    let (mut whole, mut all_steps, mut journal) = (0, 0, 0);
    let mut verdicts = [0u64; 4];
    let [mut steps, mut ticks, mut queue] = [const { Histogram(BTreeMap::new()) }; 3];
    let mut minutes: Vec<Minute> = Vec::new();
    let mut next_second = 0;
    let mut chain = String::new();
    let cpu = (machine.usage)()?.cpu_ms;
    let start = (machine.now)();
    let torn = loop {
        let run = cycle(first + whole)?;
        let at = (machine.now)() - start;
        // Окно полуоткрытое: цикл, который кончился ровно на границе, в него не входит.
        if at >= length {
            break run;
        }
        whole += 1;
        all_steps += run.steps;
        journal += run.load.journal;
        verdicts[usize::from(run.verdict.exit())] += 1;
        steps.add(run.steps);
        ticks.add(run.load.ticks);
        queue.add(run.load.queue);
        let sum = sha256::hex(runs::text(&run).as_bytes());
        chain = sha256::hex(format!("{chain} {} {sum}", run.verdict.exit()).as_bytes());
        if whole % mark == 0 {
            writeln!(out, "mark cycles={whole} sha256={chain}")?;
        }
        if at.as_secs() >= next_second {
            next_second = at.as_secs() + 1;
            let minute = (at.as_secs() / 60) as usize;
            if minute >= minutes.len() {
                memory(&minutes, out)?;
                minutes.resize(minute + 1, (0, 0));
            }
            let (sum, count) = &mut minutes[minute];
            *sum += (machine.usage)()?.memory_kib;
            *count += 1;
        }
    };
    memory(&minutes, out)?;
    let after = (machine.usage)()?;

    let torn_failed = failed(&torn);
    writeln!(
        out,
        "torn seed={} {}",
        first + whole,
        runs::last(runs::text(&torn))
    )?;
    let [passed, violation, incomplete, invalid] = verdicts;
    writeln!(out, "cycles whole={whole} torn=1")?;
    writeln!(
        out,
        "verdicts passed={passed} violation={violation} incomplete={incomplete} invalid={invalid}"
    )?;
    let valid = whole > 0 && passed == whole && warm_failed + torn_failed == 0;
    if valid {
        let speed = all_steps as f64 / length.as_secs_f64();
        writeln!(out, "events_per_second={speed:.1}")?;
    } else {
        writeln!(out, "events_per_second=-")?;
    }
    writeln!(out, "steps {steps}\nticks {ticks}\nqueue_events {queue}")?;
    // Время процесса взято вместе с оборванным циклом, поэтому его шаги в знаменателе.
    let cost = ratio((after.cpu_ms - cpu) * 1000, all_steps + torn.steps, 3);
    writeln!(out, "cpu_ms_per_1000_steps={cost}")?;
    writeln!(out, "memory_peak_mib={:.1}", mib(after.peak_kib as f64))?;
    let per_x = ratio(journal, whole * OPS, 1);
    writeln!(out, "journal_bytes_per_x={per_x}")?;
    // Последняя минута бывает неполной, а без показаний её нет вовсе.
    let full = (length.as_secs() / 60) as usize;
    match minutes
        .get(..full)
        .and_then(|full| stable(full, after.peak_kib))
    {
        Some((growth, stable)) => {
            let word = if stable { "yes" } else { "no" };
            writeln!(out, "stable={word} growth_mib={:.1}", mib(growth))?;
        }
        None => writeln!(out, "stable=- growth_mib=-")?,
    }
    if valid {
        writeln!(out, "exit=0 Окно действительно.")?;
        return Ok(0);
    }
    writeln!(
        out,
        "exit=1 Окно недействительно. Целых циклов {whole}, провалов в прогреве {warm_failed}, в окне {}, в оборванном цикле {torn_failed}.",
        whole - passed
    )?;
    Ok(1)
}

/// Среднее за последнюю начатую минуту: её печатают, когда она кончилась.
fn memory(minutes: &[Minute], out: &mut dyn Write) -> io::Result<()> {
    if let Some(minute @ (_, count @ 1..)) = minutes.last() {
        let mean = mib(mean(&[*minute]));
        let number = minutes.len();
        writeln!(out, "minute={number} samples={count} memory_mib={mean:.1}")?;
    }
    Ok(())
}

/// Запускает окно такой длины в своём процессе и отдаёт каждую его строку сразу. Ответ — код процесса.
pub type Spawn<'a> =
    dyn FnMut(u64, &mut dyn FnMut(&str) -> io::Result<()>) -> io::Result<Option<i32>> + 'a;

/// Что серия запомнила об окне.
#[derive(Default)]
struct Seen {
    first: Option<u64>,
    /// Число циклов и цепочка сумм.
    marks: Vec<(u64, String)>,
    whole: u64,
}

impl Seen {
    fn read(&mut self, line: &str) {
        let field = |name: &str| {
            let mut words = line.split(' ').filter_map(|word| word.split_once('='));
            words.find(|(n, _)| *n == name).map(|(_, value)| value)
        };
        let number = |name| field(name).and_then(|value| value.parse().ok());
        match line.split(' ').next() {
            Some("window") => self.first = number("first"),
            Some("mark") => {
                if let (Some(cycles), Some(sum)) = (number("cycles"), field("sha256")) {
                    self.marks.push((cycles, sum.to_owned()));
                }
            }
            Some("cycles") => self.whole = number("whole").unwrap_or(0),
            _ => {}
        }
    }
}

/// Сверка общей части. Ответ — сколько циклов сверено и длина хвоста самого короткого окна.
fn common(windows: &[Seen]) -> Result<(u64, u64), String> {
    for (number, window) in (1..).zip(windows) {
        if window.first != Some(FIRST) {
            return Err(format!("окно {number} начато не с seed {FIRST}"));
        }
    }
    let least = windows.iter().map(|w| w.marks.len()).min().unwrap_or(0);
    for place in 0..least {
        let expected = &windows[0].marks[place];
        let other = windows.iter().position(|w| w.marks[place] != *expected);
        if let Some(other) = other {
            let (number, cycles) = (other + 1, expected.0);
            return Err(format!("окна 1 и {number} разошлись к отметке {cycles}"));
        }
    }
    let Some(last) = least.checked_sub(1) else {
        return Err("общей отметки нет, сверять нечего".to_owned());
    };
    let checked = windows[0].marks[last].0;
    let shortest = windows.iter().map(|w| w.whole).min().unwrap_or(0);
    Ok((checked, shortest.saturating_sub(checked)))
}

/// Окна подряд и сверка их общей части. Ответ — код: 0, 1 — в окне провал, 3 — недействительна.
pub fn series(lengths: &[u64], spawn: &mut Spawn<'_>, out: &mut dyn Write) -> io::Result<u8> {
    let mut windows = Vec::new();
    let mut failed = false;
    for (number, length) in (1..).zip(lengths) {
        writeln!(out, "series window={number}/{}", lengths.len())?;
        let mut seen = Seen::default();
        let code = spawn(*length, &mut |line| {
            seen.read(line);
            writeln!(out, "{line}")?;
            out.flush()
        })?;
        windows.push(seen);
        match code {
            Some(0) => {}
            Some(1) => failed = true,
            _ => {
                let words = "Серия недействительна: окно не измерено";
                writeln!(out, "exit={INVALID} {words}, номер {number}.")?;
                return Ok(INVALID);
            }
        }
    }
    let (code, words) = match common(&windows) {
        Err(reason) => (INVALID, format!("Серия недействительна: {reason}.")),
        Ok((checked, tail)) => {
            writeln!(out, "common cycles={checked} tail={tail}")?;
            if failed {
                (1, "В серии есть недействительное окно.".to_owned())
            } else {
                (0, "Серия действительна.".to_owned())
            }
        }
    };
    writeln!(out, "exit={code} {words}")?;
    Ok(code)
}

/// Длина всех принятых записей. Точных байтов записи в P0 нет, поэтому меряют учебный текст.
pub fn journal_length(journals: Journals<'_>) -> u64 {
    let Journals { a, b, d } = journals;
    let records = [a, b, d].map(|journal| journal.accepted().unwrap_or_default());
    records
        .into_iter()
        .flatten()
        .map(|record| text(record).len() as u64)
        .sum()
}

/// Учебный текст записи: заголовок и все значения содержания через `/`.
fn text(record: &Record) -> String {
    let number = |number: Number| number.get().to_string();
    let label = |label: &Label| label.as_str().to_owned();
    let content = match &record.content {
        Content::Bind { key, binding } => vec![asked(key), bound(binding)],
        Content::Link { key, op_id, intent } => {
            vec![asked(key), label(&op_id.0), intent.to_line()]
        }
        Content::Deny {
            key,
            op_id,
            intent,
            height,
            fee,
            denial,
        } => vec![
            asked(key),
            label(&op_id.0),
            intent.to_line(),
            number(height.0),
            units(*fee),
            match denial {
                Denial::Expired => "EXPIRED",
                Denial::FeeLimit => "FEE_LIMIT",
            }
            .to_owned(),
        ],
        Content::Read {
            key,
            op_id,
            expiry,
            position,
            height,
            status,
        } => vec![
            asked(key),
            label(&op_id.0),
            number(expiry.height().0),
            number(*position),
            number(height.0),
            match status {
                Status::Pending => "PENDING",
                Status::Final(outcome) => outcome.code(),
                Status::NotBound => "UNBOUND",
            }
            .to_owned(),
        ],
        Content::Evidence {
            op_id,
            participant,
            verdict,
            height,
        } => vec![
            label(&op_id.0),
            label(participant),
            match verdict {
                Said::Prepared => "PREPARED",
                Said::Refused(reason) => reason.code(),
            }
            .to_owned(),
            number(height.0),
        ],
        Content::Height {
            previous,
            new,
            epoch,
        } => vec![number(previous.0), number(new.0), number(*epoch)],
        Content::Result {
            op_id,
            basis,
            height,
        } => vec![
            label(&op_id.0),
            match basis {
                Basis::Complete => "COMPLETE".to_owned(),
                Basis::Refusal(who) => format!("REFUSAL/{}", who.as_str()),
                Basis::Deadline => "DEADLINE".to_owned(),
            },
            number(height.0),
        ],
        Content::Prepare { binding, hold } => vec![
            bound(binding),
            match hold {
                Hold::Reserve(amount) => format!("RESERVE/{}", units(*amount)),
                Hold::Credit(amount) => format!("CREDIT/{}", units(*amount)),
            },
        ],
        Content::Refuse {
            binding,
            reason,
            balances,
        } => {
            let Balances {
                free,
                reserved,
                pending_credit,
                accrued_fee,
                burned,
            } = *balances;
            let balances = [free, reserved, pending_credit, accrued_fee, burned];
            vec![
                bound(binding),
                reason.code().to_owned(),
                balances.map(units).join("/"),
            ]
        }
        Content::Apply { op_id, posting } => vec![
            label(&op_id.0),
            match *posting {
                Posting::Debit {
                    released,
                    accrued,
                    burned,
                } => format!("DEBIT/{}", [released, accrued, burned].map(units).join("/")),
                Posting::Credit(amount) => format!("CREDIT/{}", units(amount)),
                Posting::Return(amount) => format!("RETURN/{}", units(amount)),
                Posting::Cancel(amount) => format!("CANCEL/{}", units(amount)),
                Posting::Nothing => "NOTHING".to_owned(),
            },
        ],
    };
    format!(
        "1/{}/{}/{}/{}/{}",
        record.owner.as_str(),
        number(record.seq.number()),
        number(record.prev),
        record.content.kind().code(),
        content.join("/")
    )
}

fn units(amount: Amount) -> String {
    amount.units().to_string()
}

fn asked(key: &RequestKey) -> String {
    let method = match key.method {
        types::Method::Submit => "SUBMIT",
        types::Method::Status => "STATUS",
    };
    let (chain, who, id) = (&key.chain_id, &key.authority, &key.request_id);
    [chain.as_str(), who.as_str(), method, id.as_str()].join("/")
}

fn bound(binding: &Binding) -> String {
    let members = binding.members.as_slice();
    let members: Vec<_> = members.iter().map(Label::as_str).collect();
    format!(
        "{}/{}/{}/{}/{}/{}/{}/{}/{}/{}",
        binding.op_id.0.as_str(),
        binding.intent.to_line(),
        binding.rules_v.get(),
        binding.epoch.get(),
        binding.bound_map.get(),
        members.len(),
        members.join("/"),
        binding.decider.as_str(),
        units(binding.fee),
        units(binding.fee_base)
    )
}
