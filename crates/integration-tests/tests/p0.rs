//! Программа `p0` и её команды: docs/d4/a19-verification.md#commands и #set-verdict.
//! У каждого теста своя папка внутри папки сборки: дерево исходников остаётся чистым.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::{fs, io};

use integration_tests::classes::CLASSES;
use integration_tests::runs::{self, Second};
use integration_tests::verdict::{Failure, Verdict, run};
use simulator::fates::Mode;
use simulator::input::Input;
use simulator::{sha256, trace};

/// Пустая папка этого теста.
fn folder(test: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    fs::create_dir_all(&folder).unwrap();
    folder
}

fn p0<S: AsRef<OsStr>>(folder: &Path, args: &[S]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_p0"));
    command.current_dir(folder).args(args).output().unwrap()
}

fn utf8(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

/// Файлы папки `cases` по порядку имён.
fn cases(folder: &Path) -> Vec<PathBuf> {
    let Ok(files) = fs::read_dir(folder.join("cases")) else {
        return Vec::new();
    };
    let mut files: Vec<_> = files.map(|file| file.unwrap().path()).collect();
    files.sort();
    files
}

/// Верная модель за восемь шагов не кончает: вердикт «не завершён».
fn short(seed: u64) -> Input {
    Input {
        max_steps: 8,
        ..runs::input(seed)
    }
}

/// Что напечатала бы команда `seed` с этим входом.
fn echo(input: &Input) -> Second {
    let mut stdout = Vec::new();
    // На месте папки стоит файл программы: сохранить трассу нельзя, и лишних файлов нет.
    let nowhere = Path::new(env!("CARGO_BIN_EXE_p0"));
    let code = runs::seed(input, nowhere, &mut stdout, &mut io::sink()).unwrap();
    Second {
        stdout,
        code: Some(code.into()),
    }
}

struct Done {
    code: u8,
    out: String,
    err: String,
}

/// Набор с этим входом и этим вторым запуском.
fn set(
    folder: &Path,
    last: u64,
    input: impl Fn(u64) -> Input,
    second: impl FnMut(u64) -> io::Result<Second>,
) -> Done {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let cases = folder.join("cases");
    let code = runs::set(1..=last, input, second, &cases, &mut out, &mut err).unwrap();
    Done {
        code,
        out: utf8(&out).to_owned(),
        err: utf8(&err).to_owned(),
    }
}

fn starting<'a>(text: &'a str, start: &str) -> Vec<&'a str> {
    let lines = text.lines();
    lines.filter(|line| line.starts_with(start)).collect()
}

/// AC-1.
#[test]
fn a_wrong_command_line_runs_nothing() {
    let folder = folder("wrong");
    let lines = [
        "",
        "seed",
        "seed Y1",
        "seed Y1 1 2",
        "seed Y2 1",
        "seed Y1 +5",
        "seed Y1 007",
        "seed Y1 -1",
        "seed Y1 18446744073709551616",
        "set Y1 1",
        "set Y1 1 2 3",
        "set Y2 1 2",
        "set Y1 01 2",
        "set Y1 1 x",
        "set Y1 5 4",
        "replay",
        "replay a b",
        "replay cases/none.trace",
        "shrink",
        "shrink a b",
        "shrink cases/none.trace",
        "help",
        "window I1 0",
        "window I1 0 1 1",
        "window I1 0 0",
        "window I1 -1 1",
        "window I4 0 1",
        "window Y1 0 1",
        "measure I1 0 1",
        "measure I1 0 1 0",
        "measure I1 01 1 1",
        "measure I4 0 1 1",
    ];
    for line in lines {
        let args: Vec<_> = line.split_whitespace().collect();
        let done = p0(&folder, &args);
        assert_eq!(done.status.code(), Some(3), "{line}");
        assert!(done.stdout.is_empty() && !done.stderr.is_empty(), "{line}");
        // У верной строки с пропавшим файлом причина другая.
        let hint = utf8(&done.stderr).contains("replay <файл>, shrink <файл>");
        assert_eq!(
            hint,
            !line.contains("none") && line != "set Y1 5 4",
            "{line}"
        );
    }
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        for number in [&b"\xff"[..], b"1"] {
            let args = [&b"seed"[..], b"Y1", number, b"\xff"].map(OsStr::from_bytes);
            let done = p0(&folder, &args[..]);
            assert_eq!(done.status.code(), Some(3));
            assert!(done.stdout.is_empty() && !done.stderr.is_empty());
        }
    }
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
}

/// AC-2.
#[test]
fn a_seed_gives_one_output_in_two_processes() {
    let folders = [folder("seed_one"), folder("seed_two")];
    let [one, two] = folders.each_ref().map(|f| p0(f, &["seed", "Y1", "417"]));
    assert_eq!(one, two);
    let (trace, sum) = utf8(&one.stdout).rsplit_once("sha256=").unwrap();
    assert_eq!(sum, format!("{}\n", sha256::hex(trace.as_bytes())));
    let last = trace.lines().last().unwrap();
    let exit = format!(" exit={} ", one.status.code().unwrap());
    assert!(
        last.starts_with("verdict=") && last.contains(&exit),
        "{last}"
    );
}

/// AC-2: числа из Z01 и тестов `simulator::random`.
#[test]
fn the_input_of_seed_one_is_the_input_of_the_document() {
    let done = p0(&folder("seed_input"), &["seed", "Y1", "1"]);
    let input = trace::parts(utf8(&done.stdout)).0;
    let given: Vec<_> = input
        .lines()
        .filter(|line| !line.starts_with("decision "))
        .collect();
    assert_eq!(
        given,
        [
            "trace_v=1 scenario=Y1_1 profile=M1 queue=Y1 seed=1",
            "start A=100 B=7 h=40 nocredit=-",
            "height Y1",
            "op X=X1 from=B to=A m=20 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=5",
            "op X=X2 from=A to=B m=46 fee=0 fee_base=0 fee_limit=0 T=53 replay_key=K2 tick=0",
            "op X=X3 from=B to=A m=11 fee=0 fee_base=0 fee_limit=0 T=52 replay_key=K3 tick=22",
            "fault stop=A event=6 point=5 for=33",
            "fault stop=B event=1 point=1 for=37",
            "fault stop=A event=8 point=5 for=12",
            "fault quorum=D from=54 to=91",
            "expect closed=ALL",
            "limit steps=5000 ticks=5000",
        ]
    );
    let last = runs::input(u64::MAX).to_text();
    assert!(last.starts_with("trace_v=1 scenario=Y1_18446744073709551615 "));
    assert_eq!(Input::read(&last), Ok(runs::input(u64::MAX)));
}

/// AC-9: провал самой команды `seed`.
#[test]
fn a_failed_seed_saves_its_trace() {
    let folder = folder("seed_failed");
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = runs::seed(&short(5), &folder.join("cases"), &mut out, &mut err).unwrap();
    assert_eq!(code, 2);
    let files = cases(&folder);
    assert_eq!(files.len(), 1);
    let saved = fs::read_to_string(&files[0]).unwrap();
    assert!(utf8(&out).starts_with(&format!("{saved}sha256=")));
    assert!(utf8(&err).ends_with(&format!("-- replay {}\n", files[0].display())));
}

/// Вывод закрыт: трасса провала уже на диске.
#[test]
fn a_failed_trace_is_saved_before_the_output() {
    struct Closed;
    impl io::Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let input = short(5);
    type Run<'a> = &'a dyn Fn(&Path) -> io::Result<u8>;
    let runs: [(Run, usize); 4] = [
        (
            &|cases| runs::seed(&input, cases, &mut Closed, &mut io::sink()),
            1,
        ),
        (
            &|cases| runs::replay(&input.to_text(), cases, &mut Closed, &mut io::sink()),
            1,
        ),
        (
            &|cases| runs::shrink(&input.to_text(), cases, &mut Closed, &mut io::sink()),
            2,
        ),
        (
            &|cases| {
                let second = |_| Ok(echo(&input));
                runs::set(5..=5, short, second, cases, &mut Closed, &mut io::sink())
            },
            1,
        ),
    ];
    for (run, files) in runs {
        let folder = folder("closed");
        assert!(run(&folder.join("cases")).is_err());
        assert_eq!(cases(&folder).len(), files);
    }
}

/// AC-3: настоящий второй процесс.
#[test]
fn a_set_prints_every_seed_and_every_counter() {
    let folder = folder("set");
    let done = p0(&folder, &["set", "Y1", "3", "6"]);
    let out = utf8(&done.stdout);
    let mut steps = 0;
    let seeds = starting(out, "seed=");
    assert_eq!(seeds.len(), 4);
    for (line, seed) in seeds.into_iter().zip(3..) {
        let alone = p0(&folder, &["seed", "Y1", &seed.to_string()]);
        let mut tail = utf8(&alone.stdout).lines().rev();
        let (sum, last) = (tail.next().unwrap(), tail.next().unwrap());
        assert_eq!(line, format!("seed={seed} {last} {sum} same=yes"));
        steps += starting(utf8(&alone.stdout), "step=").len();
    }
    let total = "runs=4 passed=4 violation=0 incomplete=0 invalid=0 same=4";
    assert_eq!(starting(out, "runs="), [format!("{total} steps={steps}")]);
    let names: Vec<_> = starting(out, "class=")
        .into_iter()
        .map(|line| line["class=".len()..].split(' ').next().unwrap())
        .collect();
    assert_eq!(names, CLASSES);
    assert_eq!(done.status.code(), Some(2));
    assert!(out.contains("\nexit=2 ") && out.contains("не набор ORV-02"));
    assert!(done.stderr.is_empty() && cases(&folder).is_empty());
}

/// AC-3: каждый способ не подтвердить первый запуск.
#[test]
fn a_second_run_that_differs_makes_the_run_invalid() {
    let good = |seed| echo(&runs::input(seed));
    let plain = set(&folder("set_good"), 3, runs::input, |seed| Ok(good(seed)));
    assert_eq!(plain.code, 2);
    assert!(plain.err.is_empty());

    type Spoil = fn(Second) -> io::Result<Second>;
    let cases_of: [(&str, usize, Spoil); 6] = [
        ("не запущен", 1, |_| {
            Err(io::Error::other("нет программы"))
        }),
        ("не напечатал сумму", 1, |_| {
            Ok(Second {
                stdout: b"verdict=passed\n".to_vec(),
                code: Some(0),
            })
        }),
        ("не напечатал сумму", 1, |mut s| {
            // Оборванный вывод: последнего LF нет.
            s.stdout.pop();
            Ok(s)
        }),
        ("другая сумма", 1, |mut s| {
            s.stdout[0] = b'T';
            Ok(s)
        }),
        ("другая трасса", 2, |_| {
            Ok(echo(&runs::input(9)))
        }),
        ("другой код", 1, |s| Ok(Second { code: None, ..s })),
    ];
    for (place, (reason, saved, spoil)) in cases_of.into_iter().enumerate() {
        let folder = folder(&format!("set_bad_{place}"));
        let done = set(&folder, 3, runs::input, |seed| match seed {
            2 => spoil(good(seed)),
            _ => Ok(good(seed)),
        });
        assert_eq!(done.code, 1, "{reason}");
        let named = starting(&done.err, "seed=");
        assert_eq!(named.len(), 1);
        assert!(
            named[0].starts_with("seed=2: ") && named[0].contains(reason),
            "{}",
            done.err
        );
        // Трассы равны только там, где разошёлся один код.
        let (pairs, word) = if reason == "другой код" {
            (3, "yes")
        } else {
            (2, "no")
        };
        let total = format!("runs=3 passed=2 violation=0 incomplete=0 invalid=1 same={pairs} ");
        let line = starting(&done.out, "runs=")[0];
        assert!(line.starts_with(&total), "{line}");
        // Шаги и классы — от первого запуска, последняя строка трассы прежняя.
        let rest = |out: &str| {
            let steps = starting(out, "runs=")[0]
                .rsplit(' ')
                .next()
                .unwrap()
                .to_owned();
            (steps, starting(out, "class=").join("\n"))
        };
        assert_eq!(rest(&done.out), rest(&plain.out), "{reason}");
        let line = starting(&done.out, "seed=2 verdict=passed ")[0];
        assert!(line.ends_with(&format!(" same={word}")), "{line}");
        assert_eq!(cases(&folder).len(), saved, "{reason}");
        for file in cases(&folder) {
            let text = fs::read_to_string(&file).unwrap();
            assert!(done.err.contains(file.to_str().unwrap()));
            assert!(text.ends_with(" facts=1/1\n"));
        }
    }
}

/// Причину называет и сам прогон, не только сверка.
#[test]
fn a_set_names_the_reason_of_an_invalid_run() {
    let input = |seed| {
        let text = runs::input(seed).to_text();
        let unused = "decision key=ASK:K:B:X1:99 lost=0 delay=1 copy=-\nfault ";
        let text = match seed {
            2 => text.replacen("fault ", unused, 1),
            _ => text,
        };
        Input::read(&text).unwrap()
    };
    let done = set(&folder("set_invalid"), 3, input, |seed| {
        Ok(echo(&input(seed)))
    });
    assert_eq!(done.code, 1);
    let named = starting(&done.err, "seed=");
    assert_eq!(named, ["seed=2: неиспользованное решение ASK:K:B:X1:99"]);
    let total = "runs=3 passed=2 violation=0 incomplete=0 invalid=1 same=3 ";
    assert!(starting(&done.out, "runs=")[0].starts_with(total));
}

/// AC-5: о другом наборе говорят, если диапазон не 1–1000. Вход здесь короткий: отказ по сроку.
#[test]
fn only_another_range_is_called_another_set() {
    let text = "trace_v=1 scenario=LATE profile=M1 queue=Y1 seed=1\n\
        start A=100 B=7 h=40 nocredit=-\n\
        height none\n\
        op X=X1 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=39 replay_key=K1 tick=0\n\
        expect closed=ALL\n\
        limit steps=5000 ticks=5000\n";
    let input = |_| Input::read(text).unwrap();
    for (last, other) in [(999, true), (1000, false), (1001, true)] {
        let done = set(&folder("set_range"), last, input, |s| Ok(echo(&input(s))));
        assert_eq!(done.code, 2);
        assert_eq!(done.out.contains("Это не набор ORV-02"), other, "{last}");
        let expired = format!("class=EXPIRED runs={last}");
        assert_eq!(starting(&done.out, "class=EXPIRED "), [expired]);
    }
}

/// AC-4: класс получает единицу за прогон, сколько бы X в него ни попало.
#[test]
fn a_run_gives_a_class_one_at_most() {
    let text = "trace_v=1 scenario=TWO profile=M1 queue=Y1 seed=1\n\
        start A=100 B=7 h=40 nocredit=-\n\
        height none\n\
        op X=X1 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0\n\
        op X=X2 from=A to=B m=5 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=0\n\
        expect closed=ALL\n\
        limit steps=5000 ticks=5000\n";
    let input = |_| Input::read(text).unwrap();
    let done = set(&folder("set_two"), 2, input, |seed| Ok(echo(&input(seed))));
    let commits = echo(&input(1));
    assert_eq!(utf8(&commits.stdout).matches(" record=RESULT ").count(), 2);
    assert_eq!(
        starting(&done.out, "class=COMMIT "),
        ["class=COMMIT runs=2"]
    );
}

/// AC-5 и AC-6: один провал среди пройденных, его трасса и повтор.
#[test]
fn a_failed_run_fails_the_set_and_its_trace_is_replayed() {
    let folder = folder("set_failed");
    let input = |seed| {
        if seed == 2 {
            short(2)
        } else {
            runs::input(seed)
        }
    };
    let done = set(&folder, 3, input, |seed| Ok(echo(&input(seed))));
    assert_eq!(done.code, 1);
    let total = "runs=3 passed=2 violation=0 incomplete=1 invalid=0 same=3 ";
    assert!(starting(&done.out, "runs=")[0].starts_with(total));
    let files = cases(&folder);
    assert_eq!(files.len(), 1);
    let saved = fs::read_to_string(&files[0]).unwrap();
    let sum = sha256::hex(saved.as_bytes());
    let name = format!("cases/Y1_2_{}.trace", &sum[..8]);
    assert_eq!(files[0], folder.join(&name));
    assert!(
        done.err
            .contains(&format!("-- replay {}", files[0].display()))
    );

    let again = p0(&folder, &["replay", &name]);
    let last = saved.lines().last().unwrap();
    let expected = format!("{last}\nsha256={sum}\ncourse=equal\n");
    assert_eq!(utf8(&again.stdout), expected);
    assert_eq!(again.status.code(), Some(2));
    assert!(again.stderr.is_empty());
    assert_eq!(cases(&folder), files);
}

/// AC-6, AC-7 и AC-9: файл только со «Входом».
#[test]
fn a_replay_without_the_course_saves_a_failed_trace() {
    let folder = folder("replay_input");
    fs::write(folder.join("short"), short(5).to_text()).unwrap();
    let done = p0(&folder, &["replay", "short"]);
    assert_eq!(done.status.code(), Some(2));
    assert!(utf8(&done.stdout).ends_with("\ncourse=absent\n"));
    let files = cases(&folder);
    assert_eq!(files.len(), 1);
    let saved = fs::read_to_string(&files[0]).unwrap();
    let name = files[0].strip_prefix(&folder).unwrap().to_str().unwrap();
    let command = "cargo run --locked -p integration-tests --bin p0 -- replay";
    let said = format!("трасса: {name}\nповтор: {command} {name}\n");
    assert_eq!(utf8(&done.stderr), said);
    let sum = format!("\nsha256={}\n", sha256::hex(saved.as_bytes()));
    assert!(utf8(&done.stdout).contains(&sum));
    // seed во входе розыгрыша не включает: без решения сообщение идёт такт.
    let decisions = starting(&saved, "decision ");
    assert!(!decisions.is_empty());
    let usual = |line: &&str| line.ends_with(" lost=0 delay=1 copy=-");
    assert!(decisions.iter().all(usual), "{decisions:?}");

    // Пройденный прогон не сохраняют.
    fs::write(folder.join("full"), runs::input(5).to_text()).unwrap();
    let passed = p0(&folder, &["replay", "full"]);
    assert_eq!(passed.status.code(), Some(0));
    assert!(utf8(&passed.stdout).ends_with("\ncourse=absent\n"));
    assert!(passed.stderr.is_empty());
    assert_eq!(cases(&folder), files);
}

/// AC-7.
#[test]
fn a_changed_course_is_invalid_but_the_new_verdict_is_shown() {
    let folder = folder("replay_changed");
    let trace = p0(&folder, &["seed", "Y1", "7"]).stdout;
    let (trace, _) = utf8(&trace).rsplit_once("sha256=").unwrap();
    fs::write(folder.join("same"), trace).unwrap();
    let same = p0(&folder, &["replay", "same"]);
    assert_eq!(same.status.code(), Some(0));
    assert!(utf8(&same.stdout).ends_with("\ncourse=equal\n"));

    let last = trace.lines().last().unwrap();
    let cut = trace.strip_suffix(&format!("{last}\n")).unwrap();
    for changed in [
        trace.replacen("step=1 tick=", "step=1 tick=9", 1),
        cut.into(),
    ] {
        fs::write(folder.join("changed"), &changed).unwrap();
        let done = p0(&folder, &["replay", "changed"]);
        assert_eq!(done.status.code(), Some(3));
        let out = utf8(&done.stdout);
        assert!(
            out.starts_with(last) && out.ends_with("\ncourse=different\n"),
            "{out}"
        );
        assert!(utf8(&done.stderr).starts_with("недействителен: другая трасса\n"));
        // Новая трасса сохранена, прочитанный файл прежний.
        let files = cases(&folder);
        assert_eq!(files.len(), 1);
        assert_eq!(fs::read_to_string(&files[0]).unwrap(), trace);
        assert_eq!(fs::read_to_string(folder.join("changed")).unwrap(), changed);
    }
}

/// AC-7: что нельзя прочитать и чему нельзя верить.
#[test]
fn an_unreadable_file_gives_a_reason() {
    let folder = folder("replay_bad");
    let input = runs::input(5).to_text();
    let unused = "decision key=ASK:K:B:X1:99 lost=0 delay=1 copy=-\nfault ";
    let unused = input.replacen("fault ", unused, 1);
    let texts: [(&[u8], &str, bool); 4] = [
        (b"\xff\xfe", "UTF-8", false),
        (b"", "вход не прочитан", false),
        (input.trim_end().as_bytes(), "вход не прочитан", false),
        (
            unused.as_bytes(),
            "неиспользованное решение ASK:K:B:X1:99",
            true,
        ),
    ];
    for (text, reason, is_run) in texts {
        fs::write(folder.join("file"), text).unwrap();
        let done = p0(&folder, &["replay", "file"]);
        assert_eq!(done.status.code(), Some(3), "{reason}");
        assert!(
            utf8(&done.stderr).contains(reason),
            "{}",
            utf8(&done.stderr)
        );
        assert_eq!(!done.stdout.is_empty(), is_run, "{reason}");
        assert_eq!(cases(&folder).len(), usize::from(is_run), "{reason}");
    }
}

/// AC-6: сохранение не портит готовый файл и не меняет код.
#[test]
fn a_trace_that_cannot_be_saved_keeps_the_code() {
    let folder = folder("save");
    fs::write(folder.join("short"), short(5).to_text()).unwrap();
    let first = p0(&folder, &["replay", "short"]);
    let file = cases(&folder).pop().unwrap();
    // Те же байты — не ошибка.
    assert_eq!(p0(&folder, &["replay", "short"]), first);
    fs::write(&file, "другое").unwrap();
    let taken = p0(&folder, &["replay", "short"]);
    assert_eq!(
        (taken.status.code(), &taken.stdout),
        (Some(2), &first.stdout)
    );
    assert!(utf8(&taken.stderr).starts_with("трасса не сохранена: "));
    assert_eq!(fs::read_to_string(&file).unwrap(), "другое");
    assert_eq!(cases(&folder), [file]);

    fs::remove_dir_all(folder.join("cases")).unwrap();
    fs::write(folder.join("cases"), "файл").unwrap();
    let blocked = p0(&folder, &["replay", "short"]);
    assert_eq!(
        (blocked.status.code(), &blocked.stdout),
        (Some(2), &first.stdout)
    );
    assert!(utf8(&blocked.stderr).starts_with("трасса не сохранена: "));
}

/// Две операции, все виды отказов, запрос и два необычных решения. Лишний COMMIT у D подан, пока
/// тот учёл только один PREPARED: код SET. Если кворум цел или PREPARED дошёл, у D уже есть свой
/// COMMIT, и код — ONCE.
const DEFECT: &str = "\
trace_v=1 scenario=DEFECT profile=M1 queue=Y1 seed=-
start A=100 B=7 h=40 nocredit=-
height none
op X=X1 from=A to=B m=25 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K1 tick=0
op X=X2 from=B to=A m=3 fee=0 fee_base=0 fee_limit=0 T=50 replay_key=K2 tick=2
request tick=6 method=STATUS key=S1 X=X1 m=- map=5 auth=1 fee=- fee_base=-
decision key=PREPARED:B:D:X1:1 lost=1 delay=1 copy=-
decision key=STATUS:K:D:X1:1 lost=0 delay=2 copy=-
fault stop=A event=4 point=1 for=3
fault channel=D:K from=5 to=9
fault quorum=D from=20 to=40
inject tick=30 to=D body=ADD:RESULT:X1:COMMIT
expect closed=ALL
limit steps=5000 ticks=5000
";

/// Файлы, которые назвал stderr, по порядку.
fn named(folder: &Path, stderr: &[u8]) -> Vec<PathBuf> {
    let lines = starting(utf8(stderr), "трасса: ");
    let names = lines
        .iter()
        .map(|line| line.strip_prefix("трасса: ").unwrap());
    names.map(|name| folder.join(name)).collect()
}

/// orvion-kls.26, AC-5 и AC-7.
#[test]
fn a_real_failure_is_shrunk_and_both_traces_repeat_it() {
    let folder = folder("shrink");
    fs::write(folder.join("defect"), DEFECT).unwrap();
    let done = p0(&folder, &["shrink", "defect"]);
    assert_eq!(done.status.code(), Some(1), "{}", utf8(&done.stderr));
    let files = named(&folder, &done.stderr);
    assert_eq!(files.len(), 2);
    let mut sorted = files.clone();
    sorted.sort();
    assert_eq!(cases(&folder), sorted);
    let [whole, small] = [0, 1].map(|n| fs::read_to_string(&files[n]).unwrap());

    // Обычные решения в готовой трассе есть, необычное осталось одно.
    let elements = |trace: &str| {
        let lines = trace::parts(trace).0.lines();
        let unusual = |line: &&str| !line.ends_with(" lost=0 delay=1 copy=-");
        lines.filter(unusual).map(str::to_owned).collect::<Vec<_>>()
    };
    let given: Vec<_> = DEFECT.lines().map(str::to_owned).collect();
    assert_eq!(elements(&whole), given);
    let gone = [4, 5, 7, 8, 9];
    let kept = given.iter().enumerate().filter(|(n, _)| !gone.contains(n));
    let kept: Vec<_> = kept.map(|(_, line)| line.clone()).collect();
    assert_eq!(elements(&small), kept);
    assert!(small.lines().filter(|l| l.starts_with("decision ")).count() > 1);

    let last = small.lines().last().unwrap();
    let sum = sha256::hex(small.as_bytes());
    // Удачи: X2, запрос, остановка и канал, затем решение STATUS.
    let words = "Минимальна по одному элементу: попыток 10, удач 5.";
    assert_eq!(
        utf8(&done.stdout),
        format!("{last}\nsha256={sum}\n{words}\n")
    );

    for (file, trace) in files.iter().zip([&whole, &small]) {
        let again = p0(&folder, &["replay", file.to_str().unwrap()]);
        assert_eq!(again.status.code(), Some(1));
        assert!(utf8(&again.stdout).ends_with("\ncourse=equal\n"));
        assert!(trace.lines().last().unwrap().contains(" code=SET "));
    }

    // Без любого оставшегося элемента сбой другой. Операция одна, её не трогают.
    let failure = |text: &str| {
        let run = run(text, Mode::Replay);
        assert!(!matches!(run.verdict, Verdict::Invalid(_)), "{text}");
        run.failure
    };
    let small = kept.join("\n") + "\n";
    let wanted = failure(&small);
    assert!(matches!(wanted, Some(Failure::Step { .. })));
    assert_eq!(failure(DEFECT), wanted);
    let is_element = |line: &&String| line.starts_with("decision ") || line.starts_with("fault ");
    let left: Vec<_> = kept.iter().filter(is_element).collect();
    assert_eq!(left.len(), 2);
    for line in left {
        let without = small.replacen(&format!("{line}\n"), "", 1);
        assert_ne!(failure(&without), wanted, "{line}");
    }
}

/// orvion-kls.26, AC-6 и AC-7: «не завершён» и повторное сокращение.
#[test]
fn a_minimal_trace_stays_the_same() {
    let folder = folder("shrink_again");
    fs::write(folder.join("short"), short(1).to_text()).unwrap();
    let done = p0(&folder, &["shrink", "short"]);
    assert_eq!(done.status.code(), Some(2));
    let small = named(&folder, &done.stderr).pop().unwrap();
    let trace = fs::read_to_string(&small).unwrap();
    assert_eq!(starting(&trace, "op ").len(), 1);
    assert!(starting(&trace, "fault ").is_empty());
    let decisions = starting(&trace, "decision ");
    assert!(!decisions.is_empty());
    let usual = |line: &&str| line.ends_with(" lost=0 delay=1 copy=-");
    assert!(decisions.iter().all(usual), "{decisions:?}");

    let files = cases(&folder);
    assert_eq!(files.len(), 2);
    let again = p0(&folder, &["shrink", small.to_str().unwrap()]);
    let (first, _) = utf8(&done.stdout).split_once("Минимальна").unwrap();
    let expected = format!("{first}Минимальна по одному элементу: попыток 0, удач 0.\n");
    assert_eq!(utf8(&again.stdout), expected);
    assert_eq!((again.status.code(), again.stderr.len()), (Some(2), 0));
    assert_eq!(cases(&folder), files);

    // Файл только со «Входом», который уже минимален: одна трасса, а не две.
    fs::remove_dir_all(folder.join("cases")).unwrap();
    fs::write(folder.join("input"), trace::parts(&trace).0).unwrap();
    let input = p0(&folder, &["shrink", "input"]);
    assert_eq!(input.stdout, again.stdout);
    assert_eq!(named(&folder, &input.stderr), [small]);

    // Сохранить нельзя: код и вывод прежние.
    fs::remove_dir_all(folder.join("cases")).unwrap();
    fs::write(folder.join("cases"), "файл").unwrap();
    let blocked = p0(&folder, &["shrink", "short"]);
    let same = (blocked.status.code(), &blocked.stdout);
    assert_eq!(same, (Some(2), &done.stdout));
    assert_eq!(
        starting(utf8(&blocked.stderr), "трасса не сохранена: ").len(),
        2
    );
}

/// orvion-kls.26, AC-4: Z09 · е и остальное, что сокращать нельзя.
#[test]
fn nothing_is_shrunk_without_a_failure_that_repeats() {
    let folder = folder("shrink_nothing");
    let failed = p0(&folder, &["shrink", "none"]);
    assert_eq!(failed.status.code(), Some(3));
    let input = short(5);
    let mut trace = Vec::new();
    runs::seed(&input, &folder, &mut trace, &mut io::sink()).unwrap();
    for file in fs::read_dir(&folder).unwrap() {
        fs::remove_file(file.unwrap().path()).unwrap();
    }
    let (trace, _) = utf8(&trace).rsplit_once("sha256=").unwrap();
    let last = trace.lines().last().unwrap();
    let full = runs::input(5).to_text();
    let unused = "decision key=ASK:K:B:X1:99 lost=0 delay=1 copy=-\nfault ";
    let texts = [
        (
            trace.replacen("step=1 tick=", "step=1 tick=9", 1),
            "другая трасса",
        ),
        (trace.replacen(last, "", 1), "другая трасса"),
        (full.clone(), "сбоя нет: прогон пройден"),
        (
            full.replacen("fault ", unused, 1),
            "неиспользованное решение ASK:K:B:X1:99",
        ),
        (full.trim_end().to_owned(), "вход не прочитан"),
    ];
    for (text, reason) in texts {
        fs::write(folder.join("file"), text).unwrap();
        let done = p0(&folder, &["shrink", "file"]);
        assert_eq!(done.status.code(), Some(3), "{reason}");
        let err = utf8(&done.stderr);
        assert!(err.contains(reason) && err.lines().count() == 1, "{err}");
        assert!(
            done.stdout.is_empty() && cases(&folder).is_empty(),
            "{reason}"
        );
    }
    // Тот же файл без порчи сокращается.
    fs::write(folder.join("file"), trace).unwrap();
    assert_eq!(p0(&folder, &["shrink", "file"]).status.code(), Some(2));
}

/// Замеры идут только в Linux: в другой системе нет `/proc`, и код 3 стоит до первого прогона.
#[test]
fn a_window_is_measured_where_the_readings_are() {
    let folder = folder("window");
    let done = p0(&folder, &["window", "I1", "0", "1"]);
    let (out, err) = (utf8(&done.stdout), utf8(&done.stderr));
    if cfg!(target_os = "linux") {
        assert_eq!(done.status.code(), Some(0), "{out}{err}");
        let first = "window profile=I1 first=1000001 warmup_s=0 window_s=1 mark=1000\n";
        assert!(out.starts_with(first), "{out}");
        for name in [
            "events_per_second=",
            "cpu_ms_per_1000_steps=",
            "memory_peak_mib=",
        ] {
            let value = starting(out, name)[0].strip_prefix(name).unwrap();
            assert!(value.parse::<f64>().unwrap() > 0.0, "{out}");
        }
    } else {
        assert_eq!(done.status.code(), Some(3));
        assert!(out.is_empty() && err.contains("/proc/self/stat"), "{err}");
    }

    // Оба окна короче отметки, а без показаний нет и первого.
    let done = p0(&folder, &["measure", "I1", "0", "1", "2"]);
    let out = utf8(&done.stdout);
    let (windows, reason) = if cfg!(target_os = "linux") {
        // Профиль, прогрев и длина дошли до каждого окна.
        let first = [1, 2].map(|length| {
            format!("window profile=I1 first=1000001 warmup_s=0 window_s={length} mark=1000")
        });
        assert_eq!(starting(out, "window "), first);
        (2, "общей отметки нет, сверять нечего.")
    } else {
        (1, "окно не измерено, номер 1.")
    };
    assert_eq!(done.status.code(), Some(3));
    assert_eq!(starting(out, "series window=").len(), windows, "{out}");
    assert!(out.trim_end().ends_with(reason), "{out}");
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
}
