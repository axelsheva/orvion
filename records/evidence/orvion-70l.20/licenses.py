"""Перечень лицензий зависимостей, orvion-70l.20. Python 3.11+, без сети. Правовых выводов не делает.

licenses.py archives <папка>...  — archives.tsv: лицензия и её текст из уже скачанных архивов .crate, сумма сверена
licenses.py build                — licenses.tsv из файлов репозитория, archives.tsv, ubuntu.tsv и system.tsv
licenses.py check                — сверка licenses.tsv с источниками в обе стороны и сводка видов, код 0 только без ошибок
licenses.py test                 — шесть намеренных ошибок
"""
import collections, csv, hashlib, io, json, pathlib, re, sys, tarfile, tomllib

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
E = ROOT / "records/evidence"
FIELDS = ["имя", "версия", "источник", "сумма", "лицензия", "текст лицензии", "откуда", "роль", "причина"]
CRATES = "crates.io"
# Откуда пакеты Rust и роль. Роль записи — первая по этому порядку.
BUILD, CHOSEN, TRIAL = "в сборке СБ2", "выбрана, ещё не в сборке", "только опыт"
TOOL, HOST = "средство сборки", "часть системы"
TEXT = re.compile(r"(?i)^(licen[cs]e|copying|unlicense|notice|copyright)")


def read(name):
    with open(HERE / name, encoding="utf-8", newline="") as file:
        return list(csv.DictReader(file, delimiter="\t"))


def write(name, fields, rows):
    with open(HERE / name, "w", encoding="utf-8", newline="") as file:
        out = csv.DictWriter(file, fields, delimiter="\t", lineterminator="\n")
        out.writeheader()
        out.writerows(rows)


def lock(path):
    """Пакеты crates.io из Cargo.lock: имя, версия, сумма."""
    return {(p["name"], p["version"], p["checksum"]) for p in tomllib.loads(path.read_text(encoding="utf-8"))["package"] if "checksum" in p}


def rust():
    """(откуда, роль, {ключ: лицензия или None}) для каждого источника пакетов Rust."""
    archives = {(r["имя"], r["версия"], r["сумма"]): r["лицензия"] for r in read("archives.tsv")}
    external = {(x[0], x[1], x[4]): x[3] for x in ([c.strip() for c in line.split("|")] for line in (ROOT / "ci/external.txt").read_text(encoding="utf-8").splitlines() if line and line[0] != "#")}
    stand = {}
    for line in (E / "orvion-x09.11/components.md").read_text(encoding="utf-8").splitlines():
        cells = [c.strip() for c in line.strip("|").split("|")]
        found = re.fullmatch(r"`([0-9a-f]{64})`", cells[-1])
        if found:
            stand[cells[0].strip("`"), cells[1], found[1]] = cells[3] if len(cells) > 4 else cells[2]
    private = [p for p in json.loads((E / "orvion-6yc.1/deps.json").read_text(encoding="utf-8"))["packages"] if "verifier_prover" in p["in"]]
    function = json.loads((E / "orvion-6yc.47/deps.json").read_text(encoding="utf-8"))["packages"]
    with open(E / "orvion-6yc.12/builds/packages.tsv", encoding="utf-8", newline="") as file:
        wasm = {(r["пакет"], r["версия"], r["sha256"]): r["лицензия"] for r in csv.DictReader(file, delimiter="\t")}

    def pick(keys, table):
        return {k: table.get(k) for k in keys}

    return [
        ("Cargo.lock", BUILD, pick(lock(ROOT / "Cargo.lock"), external)),
        ("ADR 0004", CHOSEN, pick(lock(E / "orvion-x09.11/stand/Cargo.lock"), stand)),
        ("ADR 0005", CHOSEN, {(p["name"], p["version"], p["checksum"]): p["license"] for p in private}),
        ("ADR 0006", CHOSEN, {(p["name"], p["version"], p["checksum"]): p["license"] for p in function}),
        ("ADR 0010", CHOSEN, wasm),
        ("ADR 0002", TRIAL, pick(lock(E / "orvion-x09.9/Cargo.lock"), archives)),
    ]


def ubuntu():
    """{(имя, версия, сумма)} из ci/packages.txt."""
    found = set()
    for line in (ROOT / "ci/packages.txt").read_text(encoding="utf-8").splitlines():
        digest, name = line.split()
        package, version, _ = name.removesuffix(".deb").split("_")
        found.add((package, version.replace("%3a", ":"), digest))
    return found


def expected():
    """{ключ: (лицензии источников, откуда, роль)}: что обязано стоять в перечне."""
    rows = {}
    for origin, role, packages in rust():
        for key, license in packages.items():
            licenses, origins, first = rows.setdefault((*key, CRATES), (set(), [], role))
            licenses.add(license)
            origins.append(origin)
    for key in ubuntu():
        rows[(*key, "Ubuntu")] = (set(), ["ci/packages.txt"], TOOL)
    for r in read("system.tsv"):
        rows[r["имя"], r["версия"], r["сумма"], r["источник"]] = ({r["лицензия"]}, [r["откуда"]], r["роль"])
    for r in read("ubuntu.tsv"):
        key = (r["имя"], r["версия"], r["сумма"], "Ubuntu")
        if key in rows:
            rows[key][0].add(r["лицензия"])
    return rows


def build():
    text = {(r["имя"], r["версия"], r["сумма"]): r["текст лицензии"] for r in read("archives.tsv")}
    notes = {(r["имя"], r["версия"], r["сумма"]): r for r in read("system.tsv") + read("ubuntu.tsv")}
    rows = []
    for (name, version, digest, source), (licenses, origins, role) in sorted(expected().items()):
        key, note = (name, version, digest), notes.get((name, version, digest), {})
        have = note.get("текст лицензии") or text.get(key) or "нет данных"
        why = note.get("причина") or ("архива на диске нет, скачивать его эта задача не вправе" if have == "нет данных" else "")
        # Разная запись одной лицензии в источниках видна сразу: «MIT/Apache-2.0» и «MIT OR Apache-2.0».
        rows.append(dict(zip(FIELDS, [name, version, source, digest, " ; ".join(sorted(x or "нет данных" for x in licenses)), have, ", ".join(origins), role, why])))
    return rows


def check(rows):
    """Список ошибок перечня против источников."""
    want, errors, seen = expected(), [], set()
    for r in rows:
        key = (r["имя"], r["версия"], r["сумма"], r["источник"])
        name = f"{r['имя']} {r['версия']}"
        if key in seen:
            errors.append(f"дважды: {name}")
        seen.add(key)
        if key not in want:
            errors.append(f"лишний: {name}")
            continue
        licenses, origins, role = want[key]
        if not r["лицензия"]:
            errors.append(f"лицензия пуста: {name}")
        elif r["лицензия"] != " ; ".join(sorted(x or "нет данных" for x in licenses)):
            errors.append(f"лицензия не из источника: {name}")
        if r["откуда"] != ", ".join(origins) or r["роль"] != role:
            errors.append(f"откуда или роль: {name}")
        if "нет данных" in (r["лицензия"], r["текст лицензии"]) and not r["причина"]:
            errors.append(f"нет данных без причины: {name}")
    return errors + [f"пропущен: {k[0]} {k[1]}" for k in sorted(want.keys() - seen)]


def kind(license):
    """Одна запись для «MIT/Apache-2.0», «Apache-2.0 OR MIT» и подобных. Только порядок и разделитель, смысл не меняет."""
    if " AND " in license or " ; " in license or "(" in license:
        return license
    return " OR ".join(sorted(re.split(r"\s*/\s*| OR ", license)))


def summary(rows):
    lines = [f"записей {len(rows)}: " + ", ".join(f"{r} — {n}" for r, n in collections.Counter(r["роль"] for r in rows).most_common())]
    lines.append(f"лицензия «нет данных»: {sum(r['лицензия'] == 'нет данных' for r in rows)}")
    lines.append("текст лицензии: " + ", ".join(f"{t} — {n}" for t, n in collections.Counter(r["текст лицензии"] for r in rows).most_common()))
    for title, sources in (("Пакеты Rust", {CRATES, "git"}), ("Средства сборки и система", {r["источник"] for r in rows} - {CRATES, "git"})):
        table = collections.defaultdict(collections.Counter)
        for r in rows:
            if r["источник"] in sources:
                table[kind(r["лицензия"])][r["роль"]] += 1
        lines += ["", f"== {title}: видов {len(table)}"]
        lines += [f"{sum(c.values()):4} | {k} | " + ", ".join(f"{r} {n}" for r, n in sorted(c.items())) for k, c in sorted(table.items(), key=lambda x: (-sum(x[1].values()), x[0]))]
    return "\n".join(lines)


def archives(folders):
    wanted = {k for _, _, packages in rust() for k in packages} if (HERE / "archives.tsv").exists() else set()
    rows = {}
    for folder in folders:
        for file in sorted(pathlib.Path(folder).rglob("*.crate")):
            data = file.read_bytes()
            digest = hashlib.sha256(data).hexdigest()
            with tarfile.open(fileobj=io.BytesIO(data)) as tar:
                top = [m.name.split("/", 1) for m in tar.getmembers() if m.isfile() and "/" in m.name]
                root = top[0][0]
                package = tomllib.loads(tar.extractfile(f"{root}/Cargo.toml").read().decode())["package"]
            key = (package["name"], package["version"], digest)
            if key in wanted:
                texts = sorted(n for _, n in top if TEXT.match(n.rsplit("/", 1)[-1]))
                rows[key] = dict(zip(FIELDS, [*key[:2], CRATES, digest, package.get("license") or f"файл {package['license-file']}", "есть: " + ", ".join(texts[:4]) + (f" и ещё {len(texts) - 4}" if len(texts) > 4 else "") if texts else "в архиве нет"]))
    return [rows[k] for k in sorted(rows)]


def test():
    good = build()
    assert not check(good), check(good)[:5]
    twice = [n for n, c in collections.Counter(r["имя"] for r in good).items() if c > 1]
    second = next(i for i, r in enumerate(good) if r["имя"] == twice[0])

    def without(i):
        return good[:i] + good[i + 1:]

    def change(i, **fields):
        return good[:i] + [{**good[i], **fields}] + good[i + 1:]

    unknown = next(i for i, r in enumerate(good) if r["текст лицензии"] == "нет данных")
    cases = [
        ("пропущен пакет", without(0), "пропущен"),
        ("лишний пакет", good + [{**good[0], "имя": "nowhere"}], "лишний"),
        (f"пропущена одна из версий {twice[0]}", without(second), "пропущен"),
        ("пустая лицензия", change(0, лицензия=""), "лицензия пуста"),
        ("изменена лицензия", change(0, лицензия="GPL-3.0-only"), "лицензия не из источника"),
        ("«нет данных» без причины", change(unknown, причина=""), "нет данных без причины"),
    ]
    failed = 0
    for title, rows, answer in cases:
        errors = check(rows)
        ok = len(errors) == 1 and errors[0].startswith(answer)
        failed += not ok
        print("поймано" if ok else "НЕ ПОЙМАНО", "|", title, "|", *errors[:2])
    return failed


mode = sys.argv[1] if len(sys.argv) > 1 else ""
if mode == "archives":
    if not (HERE / "archives.tsv").exists():
        write("archives.tsv", FIELDS[:6], [])
    found = archives(sys.argv[2:])
    write("archives.tsv", FIELDS[:6], found)
    print(f"архивов {len(found)}")
elif mode == "build":
    write("licenses.tsv", FIELDS, build())
elif mode == "check":
    problems = check(read("licenses.tsv"))
    print(summary(read("licenses.tsv")), "", f"ошибок {len(problems)}", *problems, sep="\n")
    sys.exit(bool(problems))
elif mode == "test":
    sys.exit(bool(test()))
else:
    sys.exit(__doc__)
