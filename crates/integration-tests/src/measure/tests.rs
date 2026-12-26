use super::*;

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::ops::ControlFlow;
use std::rc::Rc;

use simulator::leader::Leader;

use crate::verdict::conduct;

/// Каталог, в который трассу не сохранить: лишних файлов от тестов нет.
const NOWHERE: &str = "/dev/null/нет";
const SECOND: Duration = Duration::from_secs(1);

/// Вход И2 из таблицы документа, seed 1 000 001.
const I2: &str = "\
trace_v=1 scenario=I2_1000001 profile=M1 queue=Y1 seed=1000001
start A=100 B=7 h=40 nocredit=-
height Y1
op X=X1 from=A to=B m=60 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0
op X=X2 from=A to=B m=60 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=1
op X=X3 from=A to=B m=60 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K3 tick=2
expect closed=ALL
limit steps=5000 ticks=5000
";

#[test]
fn the_inputs_follow_the_table() {
    assert_eq!(Kind::I2.input(FIRST).to_text(), I2);
    let mut stopped = 0;
    for seed in FIRST..FIRST + 100 {
        let set = runs::input(seed);
        assert_eq!(Kind::I3.input(seed), set);
        let even = Kind::I1.input(seed);
        assert_eq!(even.scenario.as_str(), format!("I1_{seed}"));
        assert!(even.faults.is_empty());
        stopped += usize::from(!set.faults.is_empty());
        let scenario = set.scenario.clone();
        let faults = set.faults.clone();
        assert_eq!(
            Input {
                scenario,
                faults,
                ..even
            },
            set
        );
    }
    assert!(stopped > 0);
    assert_eq!(Kind::I3.mode(), Mode::Draw);
}

/// Без отказов остаются только задержки, и они разные.
#[test]
fn quiet_profiles_have_delays_and_no_faults() {
    for kind in [Kind::I1, Kind::I2] {
        let mut delays = BTreeSet::new();
        for seed in FIRST..FIRST + 50 {
            let run = conduct(&kind.input(seed), kind.mode());
            assert_eq!(run.verdict, Verdict::Passed);
            let quiet = ["LOST", "COPY", "STANDING", "QUORUM"];
            let faulty = |class: &&str| quiet.contains(class) || class.starts_with("STOP");
            assert_eq!(run.classes.iter().find(|class| faulty(class)), None);
            let input = simulator::trace::input(runs::text(&run)).unwrap();
            for (_, fate) in input.decisions {
                assert!(!fate.lost && fate.copy.is_none());
                delays.insert(fate.delay);
            }
        }
        assert_eq!(delays, (1..=20).collect());
    }
}

/// Часы, которые идут на секунду за цикл, и память, которая растёт с ними.
struct Fake {
    seconds: Cell<u64>,
    /// На этих циклах с начала прогрева, от 1, прогон не кончает.
    failing: Vec<u64>,
    cycles: Cell<u64>,
    seeds: RefCell<Vec<String>>,
}

impl Fake {
    fn new(failing: &[u64]) -> Self {
        Self {
            seconds: Cell::new(100),
            failing: failing.to_vec(),
            cycles: Cell::new(0),
            seeds: RefCell::default(),
        }
    }

    fn window(&self, plan: &Window) -> (u8, String) {
        let now = || SECOND * self.seconds.get() as u32;
        // Процесс до окна уже занял 7 с, дальше — 250 мс за цикл.
        let usage = || {
            Ok(Usage {
                cpu_ms: 7000 + 250 * self.cycles.get(),
                memory_kib: 10 * 1024 + 512 * self.cycles.get(),
                peak_kib: 300 * 1024,
            })
        };
        let conduct = |input: &Input, mode| {
            self.seconds.set(self.seconds.get() + 1);
            self.cycles.set(self.cycles.get() + 1);
            let scenario = input.scenario.as_str().to_owned();
            self.seeds.borrow_mut().push(scenario);
            let mut input = input.clone();
            if self.failing.contains(&self.cycles.get()) {
                input.max_steps = 8;
            }
            conduct(&input, mode)
        };
        let machine = Machine {
            now: &now,
            usage: &usage,
        };
        let mut out = Vec::new();
        let mut err = io::sink();
        let folder = Path::new(NOWHERE);
        let code = window(plan, &machine, &conduct, folder, &mut out, &mut err).unwrap();
        (code, String::from_utf8(out).unwrap())
    }
}

fn plan(warmup: u64, length: u64) -> Window {
    Window {
        kind: Kind::I3,
        first: FIRST,
        warmup: SECOND * warmup as u32,
        length: SECOND * length as u32,
        mark: 2,
    }
}

#[test]
fn a_window_counts_whole_cycles() {
    // Шестой цикл окна кончается ровно на его границе.
    let fake = Fake::new(&[]);
    let (code, out) = fake.window(&plan(2, 6));
    assert_eq!(out, WINDOW);
    assert_eq!(code, 0);
    let seeds = [1, 2, 1, 2, 3, 4, 5, 6].map(|n| format!("Y1_{}", 1_000_000 + n));
    assert_eq!(*fake.seeds.borrow(), seeds);
}

/// Посчитано отдельно от программы: records/evidence/orvion-kls.38/window.py по трассам `p0 seed Y1`.
const WINDOW: &str = "\
window profile=I3 first=1000001 warmup_s=2 window_s=6 mark=2
warmup cycles=2 failed=0
mark cycles=2 sha256=d29f47924e3e314f6ee3fdde84fc09a80c1cb61a6e2dba26dbfe19ca448bb8a4
mark cycles=4 sha256=02fea7d9804e68b5efe41582beefcf4a1fe6e56a5c891e749199ec1a7d7e84f6
minute=1 samples=5 memory_mib=12.5
torn seed=1000006 verdict=passed exit=0 code=- steps=170 facts=1/1
cycles whole=5 torn=1
verdicts passed=5 violation=0 incomplete=0 invalid=0
events_per_second=142.8
steps p50=169 p95=218 max=218
ticks p50=198 p95=270 max=270
queue_events p50=26 p95=27 max=27
cpu_ms_per_1000_steps=1460.565
memory_peak_mib=300.0
journal_bytes_per_x=661.7
stable=- growth_mib=-
exit=0 Окно действительно.
";

#[test]
fn memory_is_averaged_by_minutes() {
    let (_, out) = Fake::new(&[]).window(&plan(0, 125));
    let minutes: Vec<_> = out.lines().filter(|l| l.starts_with("minute=")).collect();
    // Показание в секунду n — 10 МиБ и ещё n раз по 0,5. В первой минуте n от 1 до 59.
    assert_eq!(
        minutes,
        [
            "minute=1 samples=59 memory_mib=25.0",
            "minute=2 samples=60 memory_mib=54.8",
            "minute=3 samples=5 memory_mib=71.0",
        ]
    );
    assert!(out.contains("\nstable=- growth_mib=-\n"));
}

/// Одиннадцатая минута неполная, в расчёт она не входит: (449,5 − 150) раз по 0,5 МиБ.
#[test]
fn a_window_is_judged_by_its_full_minutes() {
    let (code, out) = Fake::new(&[]).window(&plan(0, 630));
    assert_eq!(code, 0);
    assert!(out.contains("\nminute=11 samples=30 "));
    assert!(out.contains("\nstable=no growth_mib=149.8\n"), "{out}");
}

/// Прогрев — циклы 1 и 2, окно — 3–7, оборванный — 8.
#[test]
fn any_failure_makes_the_window_invalid() {
    for (cycle, words) in [
        (2, "в прогреве 1, в окне 0, в оборванном цикле 0"),
        (4, "в прогреве 0, в окне 1, в оборванном цикле 0"),
        (8, "в прогреве 0, в окне 0, в оборванном цикле 1"),
    ] {
        let (code, out) = Fake::new(&[cycle]).window(&plan(2, 6));
        assert_eq!(code, 1, "{out}");
        assert!(out.contains("\nevents_per_second=-\n"), "{out}");
        assert!(out.lines().last().unwrap().contains(words), "{out}");
        assert!(out.contains("\ncycles whole=5 torn=1\n"));
    }
    let (_, out) = Fake::new(&[4]).window(&plan(2, 6));
    assert!(out.contains("\nverdicts passed=4 violation=0 incomplete=1 invalid=0\n"));
}

#[test]
fn a_window_without_a_whole_cycle_is_invalid() {
    let (code, out) = Fake::new(&[]).window(&plan(0, 0));
    assert_eq!(code, 1);
    assert!(out.contains("\ncycles whole=0 torn=1\n"));
    assert!(out.contains("\njournal_bytes_per_x=-\n"));
}

/// Верную память и скорость не выдумывают: без показаний окна нет, и прогрев не начат.
#[test]
fn a_window_needs_the_readings_of_the_process() {
    let machine = Machine {
        now: &|| panic!("прогрев начат"),
        usage: &|| Err(io::Error::other("нет /proc")),
    };
    let mut out = Vec::new();
    let folder = Path::new(NOWHERE);
    let plan = plan(1, 1);
    let done = window(&plan, &machine, &conduct, folder, &mut out, &mut io::sink());
    assert_eq!(done.unwrap_err().to_string(), "нет /proc");
    assert!(out.is_empty());
}

#[test]
fn percentiles_are_real_values() {
    let mut numbers = Histogram::default();
    assert_eq!(numbers.at(95), 0);
    (1..=20).for_each(|n| numbers.add(n));
    assert_eq!(numbers.to_string(), "p50=10 p95=19 max=20");
    numbers.add(100);
    assert_eq!(numbers.to_string(), "p50=11 p95=20 max=100");
}

/// Z11 · б и в и пик выше предела.
#[test]
fn stability_follows_z11() {
    let mib = 1024;
    let minutes = |last: u64| {
        let mut minutes = vec![(60 * 200 * mib, 60); 5];
        minutes.extend(vec![(0, 60); 3]);
        minutes.extend(vec![(60 * last * mib, 60); 5]);
        minutes
    };
    let grown = |last: u64, peak| stable(&minutes(last), peak * mib).unwrap();
    assert_eq!(grown(214, 300), (14.0 * 1024.0, true));
    assert_eq!(grown(216, 1024), (16.0 * 1024.0, true));
    assert_eq!(grown(217, 300), (17.0 * 1024.0, false));
    assert!(!grown(214, 1025).1);
    assert_eq!(stable(&minutes(214)[..9], 300 * mib), None);
    let mut blind = minutes(214);
    blind[6] = (0, 0);
    assert_eq!(stable(&blind, 300 * mib), None);
}

#[test]
fn the_readings_come_from_two_files() {
    let stat = "41 (p0 (x) y) R 1 2 3 4 5 6 7 8 9 10 1234 56 7 8 20 0 1 0 99 1000 200";
    let status = "Name:\tp0\nVmPeak:\t  9999 kB\nVmHWM:\t    2048 kB\nVmRSS:\t    1024 kB\n";
    let read = Usage {
        cpu_ms: 12_900,
        memory_kib: 1024,
        peak_kib: 2048,
    };
    assert_eq!(Usage::parse(stat, status), Some(read));
    assert_eq!(Usage::parse(stat, "Name:\tp0\n"), None);
    assert_eq!(Usage::parse("41 (p0) R 1 2", status), None);
}

/// Вывод одного окна: первый seed, отметки и число целых циклов.
fn told(first: u64, marks: &[(u64, &str)], whole: u64) -> Vec<String> {
    let mut lines = vec![format!("window profile=I1 first={first} window_s=5")];
    lines.extend(
        marks
            .iter()
            .map(|(n, s)| format!("mark cycles={n} sha256={s}")),
    );
    lines.push(format!("cycles whole={whole} torn=1"));
    lines
}

fn run_series(windows: &[(Vec<String>, Option<i32>)]) -> (u8, String) {
    let mut out = Vec::new();
    let mut windows = windows.iter();
    let lengths = vec![5; windows.len()];
    let mut spawn = |length, line: &mut dyn FnMut(&str) -> io::Result<()>| {
        assert_eq!(length, 5);
        let (lines, code) = windows.next().unwrap();
        lines.iter().try_for_each(|text| line(text))?;
        Ok(*code)
    };
    let code = series(&lengths, &mut spawn, &mut out).unwrap();
    (code, String::from_utf8(out).unwrap())
}

#[test]
fn a_series_compares_the_common_marks() {
    let long = told(FIRST, &[(2, "aa"), (4, "bb"), (6, "cc")], 7);
    let short = told(FIRST, &[(2, "aa"), (4, "bb")], 5);
    let last = |out: &str| out.lines().last().unwrap().to_owned();
    let good = |lines: &Vec<String>| (lines.clone(), Some(0));

    let (code, out) = run_series(&[good(&long), good(&short), good(&long)]);
    assert_eq!(code, 0);
    assert!(out.contains("\ncommon cycles=4 tail=1\n"), "{out}");
    assert_eq!(last(&out), "exit=0 Серия действительна.");
    assert!(out.starts_with("series window=1/3\nwindow profile=I1 "));

    // Провал в окне: остальные окна показаны, сверка сделана.
    let (code, out) = run_series(&[(long.clone(), Some(1)), good(&short)]);
    assert_eq!(code, 1);
    assert!(out.contains("series window=2/2\n") && out.contains("common cycles=4 tail=1"));

    let seed = told(FIRST + 1, &[(2, "aa"), (4, "bb")], 5);
    let other = told(FIRST, &[(2, "aa"), (4, "xx")], 5);
    // Цепочка расходится и дальше, а называют первую отметку: сбой в её тысяче циклов.
    let early = told(FIRST, &[(2, "xx"), (4, "yy")], 5);
    let empty = told(FIRST, &[], 1);
    for (window, words) in [
        (&seed, "окно 2 начато не с seed 1000001"),
        (&other, "окна 1 и 2 разошлись к отметке 4"),
        (&early, "окна 1 и 2 разошлись к отметке 2"),
        (&empty, "общей отметки нет"),
    ] {
        let (code, out) = run_series(&[good(&long), good(window)]);
        assert_eq!(code, INVALID);
        assert!(last(&out).contains(words), "{out}");
        // Недействительная серия важнее провала в окне.
        assert_eq!(
            run_series(&[(long.clone(), Some(1)), good(window)]).0,
            INVALID
        );
    }

    // Окно не измерено или убито: следующих не запускают.
    for code in [Some(3), None] {
        let (code, out) = run_series(&[(long.clone(), code), good(&short)]);
        assert_eq!(code, INVALID);
        assert!(!out.contains("window=2/2"));
    }
}

/// Куда пишет серия. Читать можно, пока она ещё пишет.
#[derive(Clone, Default)]
struct Shared(Rc<RefCell<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// Обрыв на второй строке второго окна: всё, что было до него, уже в выводе.
#[test]
fn a_broken_series_keeps_every_line_before_the_break() {
    let shared = Shared::default();
    let seen = || String::from_utf8(shared.0.borrow().clone()).unwrap();
    let lines = told(FIRST, &[(2, "aa")], 3);
    let mut number = 0;
    let mut spawn = |_, line: &mut dyn FnMut(&str) -> io::Result<()>| {
        number += 1;
        for text in &lines {
            line(text)?;
            assert!(seen().ends_with(&format!("{text}\n")));
            if number == 2 && text.starts_with("mark") {
                return Err(io::Error::other("обрыв"));
            }
        }
        Ok(Some(0))
    };
    let done = series(&[5, 5], &mut spawn, &mut shared.clone());
    assert_eq!(done.unwrap_err().to_string(), "обрыв");
    let expected = format!(
        "series window=1/2\n{}\nseries window=2/2\n{}\n",
        lines.join("\n"),
        lines[..2].join("\n")
    );
    assert_eq!(seen(), expected);
}

/// Все десять видов записей одного прогона.
#[test]
fn the_text_of_a_record_holds_its_values() {
    let input = Input::read(RECORDS).unwrap();
    let mut leader = Leader::new(&input, Mode::Replay).unwrap();
    // До первого шага ждут три операции, два запроса и две высоты.
    assert_eq!(leader.longest_queue(), 7);
    leader.run(|_, _| ControlFlow::Continue(())).unwrap();
    let Journals { a, b, d } = leader.journals();
    let records = [a, b, d].map(|journal| journal.accepted().unwrap());
    let texts: Vec<_> = records.into_iter().flatten().map(text).collect();
    assert_eq!(texts.join("\n") + "\n", TEXTS);
    let length = TEXTS.lines().map(str::len).sum::<usize>();
    assert_eq!(journal_length(leader.journals()), length as u64);
    assert_eq!(conduct(&input, Mode::Replay).load.journal, length as u64);
}

const RECORDS: &str = "\
trace_v=1 scenario=RECORDS profile=M3 queue=Y1 seed=-
start A=1000 B=7 h=40 nocredit=-
height 5:41,60:51
op X=X1 from=A to=B m=25 fee=5 fee_base=4 fee_limit=9 T=50 replay_key=K1 tick=0
op X=X2 from=A to=B m=5000 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=0
op X=X3 from=A to=B m=1 fee=0 fee_base=0 fee_limit=0 T=40 replay_key=K3 tick=8
request tick=20 method=REQUEST key=R9 X=X1 m=25 map=5 auth=1 fee=5 fee_base=4
request tick=30 method=STATUS key=R8 X=X1 m=- map=5 auth=1 fee=- fee_base=-
expect closed=ALL
limit steps=5000 ticks=5000
";
const TEXTS: &str = "\
1/A/1/0/PREPARE/X1/N/1/TRANSFER/A/B/25/50/K1/9/Standard/MODEL/1/1/2/5/2/A/B/D/5/4/RESERVE/30
1/A/2/1/REFUSE/X2/N/1/TRANSFER/A/B/5000/50/K2/0/Standard/MODEL/1/1/2/5/2/A/B/D/0/0/INSUFFICIENT/970/30/0/0/0
1/A/3/2/APPLY/X1/DEBIT/30/3/2
1/A/4/3/APPLY/X2/NOTHING
1/B/1/0/PREPARE/X1/N/1/TRANSFER/A/B/25/50/K1/9/Standard/MODEL/1/1/2/5/2/A/B/D/5/4/CREDIT/25
1/B/2/1/PREPARE/X2/N/1/TRANSFER/A/B/5000/50/K2/0/Standard/MODEL/1/1/2/5/2/A/B/D/0/0/CREDIT/5000
1/B/3/2/APPLY/X1/CREDIT/25
1/B/4/3/APPLY/X2/CANCEL/5000
1/D/1/0/BIND/N/W/SUBMIT/RX1/X1/N/1/TRANSFER/A/B/25/50/K1/9/Standard/MODEL/1/1/2/5/2/A/B/D/5/4
1/D/2/1/BIND/N/W/SUBMIT/RX2/X2/N/1/TRANSFER/A/B/5000/50/K2/0/Standard/MODEL/1/1/2/5/2/A/B/D/0/0
1/D/3/2/EVIDENCE/X1/A/PREPARED/40
1/D/4/3/EVIDENCE/X1/B/PREPARED/40
1/D/5/4/EVIDENCE/X2/A/INSUFFICIENT/40
1/D/6/5/EVIDENCE/X2/B/PREPARED/40
1/D/7/6/RESULT/X1/COMPLETE/40
1/D/8/7/RESULT/X2/REFUSAL/A/40
1/D/9/8/HEIGHT/40/41/2
1/D/10/9/DENY/N/W/SUBMIT/RX3/X3/N/1/TRANSFER/A/B/1/40/K3/0/Standard/MODEL/1/41/0/EXPIRED
1/D/11/10/LINK/N/W/SUBMIT/R9/X1/N/1/TRANSFER/A/B/25/50/K1/9/Standard/MODEL/1
1/D/12/11/READ/N/W/STATUS/S_X1_1/X1/50/11/41/COMMIT
1/D/13/12/READ/N/W/STATUS/S_X2_1/X2/50/12/41/ABORT
1/D/14/13/READ/N/W/STATUS/R8/X1/50/13/41/COMMIT
";
