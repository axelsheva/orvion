"""Намеренные ошибки пакета time: тесты обязаны упасть на каждой. Запуск из корня: python3 records/evidence/orvion-x09.19/mutations.py

Каждую ошибку вносит в копию пакета во временной папке. Внешних пакетов у time нет, сеть не нужна.
Код 0: копия без ошибки прошла тесты, и каждая ошибка поймана.
"""
import pathlib, shutil, subprocess, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parents[3]
LIB, MACHINE = "src/lib.rs", "src/machine.rs"
MUTANTS = [
    ("расхождение: край не проходит", LIB, "if spread > LIMIT", "if spread >= LIMIT"),
    ("расхождение не проверено", LIB, "if spread > LIMIT", "if false"),
    ("ошибка источника не проверена", LIB, "if error > LIMIT", "if false"),
    ("значение — нижний ответ", LIB, "zero: low + spread / 2", "zero: low"),
    ("предел без расхождения", LIB, "error: error + spread", "error: error"),
    ("предел без ухода счётчика", LIB, "checked.error + passed / DRIFT", "checked.error"),
    ("один источник годится", LIB, "answers.len() < 2 ||", "answers.is_empty() ||"),
    ("один оператор дважды годится", LIB, "|| answers.iter().enumerate().any(same_operator)", ""),
    ("неудачная проверка не снимает прежнюю", LIB, "self.checked = judge(begun, answers);",
     "self.checked = judge(begun, answers).or(self.checked);"),
    ("сон не виден", LIB, "if now.slept > begun.slept + BLUR", "if false"),
    ("проверка не устаревает", LIB, "if passed > LIFETIME", "if false"),
    ("срок: край не проходит", LIB, "if passed > LIFETIME", "if passed >= LIFETIME"),
    ("уход системных часов не виден", LIB, "> passed + LIMIT", "> passed + LIFETIME * 10"),
    ("рубеж месяца не виден", LIB, "!= month(utc + LEAP)", "!= month(utc + LEAP) && false"),
    ("рубеж месяца без запаса", LIB, "!= month(utc + LEAP)", "!= month(utc)"),
    ("рубеж: проверка сразу после него годится", LIB, ".saturating_sub(LEAP))", ")"),
    ("сдвиг часов во время опроса не виден", MACHINE, "if shift > BLUR ||", "if false ||"),
    ("сон во время опроса не виден", MACHINE, "|| after.slept > before.slept + BLUR", ""),
    ("поправка с обратным знаком", MACHINE, "Some((!value.is_sign_negative(), fix))",
     "Some((value.is_sign_negative(), fix))"),
    ("код выхода клиента не проверен", MACHINE, "if !output.status.success() {", "if false {"),
    ("опрос без NTS", MACHINE, "iburst nts maxsamples", "iburst maxsamples"),
    ("опрос без предела расстояния", MACHINE, "\"maxdistance 0.09\"", "\"maxdistance 1\""),
    ("режим step принят", MACHINE, "split_once(\" seconds (ignored)\")", "split_once(\" seconds\")"),
    ("значение — среднее ответов", LIB, "zero: low + spread / 2",
     "zero: all.iter().map(|a| a.zero).sum::<Duration>() / all.len() as u32"),
    ("слишком большое время обрезано", LIB, "u64::try_from(utc.as_millis()).map_err(|_| NoTime::SourceError)?",
     "utc.as_millis() as u64"),
    ("срок от конца проверки", MACHINE, "clock.check(begun, &answers)", "clock.check(read(), &answers)"),
    ("чужие строки после предела расстояния", MACHINE, ".arg(DISTANCE)", ".arg(DISTANCE).args(extra)"),
]


def tests(folder):
    run = subprocess.run(["cargo", "test", "--offline", "--quiet"], cwd=folder, capture_output=True, text=True)
    return run.returncode, run.stdout + run.stderr


with tempfile.TemporaryDirectory() as temp:
    folder = pathlib.Path(temp, "time")
    shutil.copytree(ROOT / "crates/time", folder)
    (folder / "Cargo.toml").write_text('[package]\nname = "time"\nversion = "0.1.0"\nedition = "2024"\n[workspace]\n')
    code, out = tests(folder)
    if code:
        sys.exit(f"копия без ошибки не прошла:\n{out}")
    print("без ошибки: тесты прошли")
    missed = 0
    for name, file, old, new in MUTANTS:
        source = (ROOT / "crates/time" / file).read_text(encoding="utf-8")
        assert source.count(old) == 1, (name, old)
        (folder / file).write_text(source.replace(old, new), encoding="utf-8")
        code, out = tests(folder)
        caught = code != 0 and "test result: FAILED" in out
        missed += not caught
        print(f"{'поймана' if caught else 'ПРОПУЩЕНА'}: {name}")
        (folder / file).write_text(source, encoding="utf-8")
    print(f"поймано {len(MUTANTS) - missed} из {len(MUTANTS)}")
    sys.exit(bool(missed))
