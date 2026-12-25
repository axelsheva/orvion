"""ДП-39: emission.py повторяет baseline.csv и burn.csv и отвергает плохой вход. Запуск: python3 ci/emission.py"""
import pathlib, subprocess, sys, tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
# CSV: аргументы команды из README и итог года 20 из реестра (MODEL-04, MODEL-05).
RUNS = {"baseline.csv": ([], 143761562963670),
        "burn.csv": (["--annual-burn", "1000000000000"], 121243042132358)}
REFUSALS = {
    "--initial=-1": "Negative input",
    "--annual-burn=-1": "Negative input",
    "--annual-burn=106000000000000": "Burn exceeds available supply",  # остатка не хватает в году 1
    "--annual-burn=7000000000000": "Burn exceeds available supply",  # остатка не хватает позже
}


def compare(model, tables):
    """Все сравнения для одной модели и одной папки с CSV: имя → совпало."""
    def run(*args):
        # -I -S: без пакетов из site-packages и настроек окружения.
        return subprocess.run([sys.executable, "-I", "-S", "-B", model, *args], capture_output=True)

    result = {}
    for name, (args, total) in RUNS.items():
        done = run(*args)
        rows = [line.split(b",") for line in done.stdout.splitlines()[1:]]
        result[f"csv {name}"] = (done.returncode == 0 and done.stdout == (tables / name).read_bytes()
                                 and [r[0] for r in rows] == [b"%d" % year for year in range(1, 21)])
        result[f"итог {name}"] = done.returncode == 0 and [r[-1] for r in rows[-1:]] == [b"%d" % total]
    # MODEL-03: при запасе 10 выпуск меньше единицы (не выше 5 %) и округляется до 0; ставки по годам — из baseline.csv.
    rates = [line.split(b",")[2] for line in (tables / "baseline.csv").read_bytes().splitlines()[1:]]
    done = run("--initial=10")
    result["старт --initial=10"] = (done.returncode == 0 and len(rates) == 20
                                    and [line.split(b",") for line in done.stdout.splitlines()[1:]]
                                    == [[b"%d" % year, b"10", rate, b"0", b"0", b"10"] for year, rate in enumerate(rates, 1)])
    for arg, text in REFUSALS.items():
        done = run(arg)
        last = done.stderr.decode(errors="replace").splitlines()[-1:]
        result[f"отказ {arg}"] = done.returncode == 1 and not done.stdout and last == [f"ValueError: {text}"]
    return result


def spoil(path, old, new):
    data = path.read_bytes()
    if data.count(old) != 1:
        sys.exit(f"порча не применилась: {path.name}, {old.decode()!r}")
    path.write_bytes(data.replace(old, new))


# Порча копии: что изменено, файл, было, стало, какие сравнения обязаны стать красными (и только они).
SPOILS = [
    ("одно число", "baseline.csv", b"1489940020297", b"1489940020298", {"csv baseline.csv"}),
    ("одно число", "burn.csv", b"4420000000000", b"4420000000001", {"csv burn.csv"}),
    ("нет отказа при лишнем сжигании", "emission.py",
     b'raise ValueError("Burn exceeds available supply")', b"pass",
     {"отказ --annual-burn=106000000000000", "отказ --annual-burn=7000000000000"}),
    ("выпуск округляется вверх", "emission.py",
     b"supply * rate.numerator // rate.denominator", b"-(-supply * rate.numerator // rate.denominator)",
     {f"{kind} {name}" for kind in ("csv", "итог") for name in RUNS} | {"старт --initial=10"}),
    ("--initial не действует", "emission.py",
     b"simulate(args.initial, args.annual_burn)", b"simulate(100_000_000 * 10**6, args.annual_burn)",
     {"старт --initial=10", "отказ --initial=-1"}),
]

errors = count = 0
for name, ok in compare(ROOT / "emission.py", ROOT).items():
    count, errors = count + 1, errors + (not ok)
    print("совпало:" if ok else "РАЗНИЦА:", name)

for what, file, old, new, expected in SPOILS:
    with tempfile.TemporaryDirectory() as tmp:
        copy = pathlib.Path(tmp)
        for source in ("emission.py", *RUNS):
            (copy / source).write_bytes((ROOT / source).read_bytes())
        spoil(copy / file, old, new)
        red = {name for name, ok in compare(copy / "emission.py", copy).items() if not ok}
    count, errors = count + 1, errors + (red != expected)
    print("порча найдена:" if red == expected else "ПОРЧА НЕ НАЙДЕНА:",
          f"{file}, {what}; красные: {', '.join(sorted(red)) or 'нет'}")

print(f"сравнений {count}, ошибок {errors}")
sys.exit(bool(errors))
