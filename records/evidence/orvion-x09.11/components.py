"""Сверка components.md: cargo tree -e normal,build --target ЦЕЛЬ --prefix none -f '{p} [{f}]' | python3 -I components.py

Пакеты, версии, суммы и функции — с Cargo.lock и сборкой стенда. Общие пакеты — с ci/external.txt.
"""
import pathlib, re, sys, tomllib

here = pathlib.Path(__file__).parent
locked = {
    (p["name"], p["version"]): p["checksum"]
    for p in tomllib.loads((here / "stand/Cargo.lock").read_text())["package"] if "source" in p
}
rows = [[c.strip(" `") for c in line.split("|")[1:-1]] for line in (here / "components.md").read_text().splitlines()]
rows = [r for r in rows if r and re.fullmatch("[0-9a-f]{64}", r[-1])]
listed = {(r[0], r[1]): r[-1] for r in rows}
built = {(r[0], r[1]): {f for f in r[2].split(", ") if f != "—"} for r in rows if len(r) == 7}
assert len(rows) == len(listed) and listed == locked, set(listed.items()) ^ set(locked.items())

tree = {}
for line in sys.stdin:
    if found := re.match(r"(\S+) v(\S+) .*\[(.*)\]", line):
        tree[found[1], found[2]] = {f for f in found[3].split(",") if f}
del tree["session-stand", "0.1.0"]
assert tree == built, (tree, built)

external = [line.split(" | ") for line in (here / "../../../ci/external.txt").read_text().splitlines() if line[:1] != "#"]
licences = {(r[0], r[1]): r[3 if len(r) == 7 else 2] for r in rows}
for name, version, features, licence, checksum, _ in external:
    key = name, version
    assert listed[key] == checksum and licences[key] == licence, key
    extra = built[key] ^ (set(features.split()) - {"-"}) if key in built else set()
    assert extra <= {"prebuilt-nasm"}, (key, extra)
    print(*key, "как в СБ2" + (", лишняя функция prebuilt-nasm" if extra else ""))
missing = sorted(name for name, version in built if (name, version) not in {(e[0], e[1]) for e in external})
assert missing == ["once_cell", "rustls", "rustls-pki-types", "rustls-webpki", "subtle", "untrusted"], missing
print(f"ВСЁ СОВПАЛО: в Cargo.lock {len(locked)}, собираются {len(built)}, нет в СБ2: {', '.join(missing)}")
