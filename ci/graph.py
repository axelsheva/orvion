"""Сверка `cargo metadata --locked --format-version 1` с A06.2: пакеты, прямые связи, внешние пакеты и цели. Вход — stdin.

Внешние пакеты сверяют с ci/external.txt: источник, имя, версия, функции, лицензия, сумма. Файлы ci/crates — с Cargo.lock.
"""
import hashlib, json, pathlib, sys, tomllib

ALLOWED = {
    "types": set(),
    "ledger": {"types"},
    "simulator": {"types", "ledger"},
    "integration-tests": {"types", "ledger", "simulator"},
    "format": {"types", "aws-lc-rs"},
    "store": {"format"},
    "votes": {"format", "store"},
    "time": set(),
    "economy": set(),
    "net": {"types", "format", "rustls", "aws-lc-rs"},
    "epoch": {"format"},
    "chain": {"types", "ledger", "format", "store"},
    "node": {"types", "format", "store", "time"},
    "peers": {"types", "format", "store", "time", "chain", "node", "net"},
}
# Новую цель добавляют сюда тем же коммитом.
TARGETS = {name: ["lib"] for name in ALLOWED} | {"integration-tests": ["bin", "lib", "test", "test"], "economy": ["bin", "lib"], "net": ["lib", "test"], "chain": ["lib", "test"], "peers": ["lib", "test"]}

meta = json.load(sys.stdin)
members = set(meta["workspace_members"])
here = pathlib.Path(__file__).resolve().parent
listed = [tuple(x.strip() for x in line.split("|")) for line in (here / "external.txt").read_text(encoding="utf-8").splitlines() if line and line[0] != "#"]
features = {n["id"]: " ".join(sorted(n["features"])) or "-" for n in meta["resolve"]["nodes"]}
used = {(p["name"], p["version"], features[p["id"]], p["license"]) for p in meta["packages"] if p["id"] not in members}
errors = [f"внешний пакет не из списка: {' | '.join(map(str, p))}" for p in sorted(used - {x[:4] for x in listed})]
errors += [f"в списке, но не в сборке: {' | '.join(x[:4])}" for x in listed if x[:4] not in used]
errors += [f"нет причины: {x[0]}" for x in listed if len(x) != 6 or not x[5]]
errors += [f"чужой источник: {p['name']}" for p in meta["packages"]
           if p["id"] not in members and p["source"] != "registry+https://github.com/rust-lang/crates.io-index"]
locked = {f"{p['name']}-{p['version']}.crate": p["checksum"]
          for p in tomllib.loads((here.parent / "Cargo.lock").read_text(encoding="utf-8"))["package"] if "source" in p}
errors += [f"сумма не из списка: {x[0]}" for x in listed if locked.get(f"{x[0]}-{x[1]}.crate") != x[4]]
crates = here / "crates"
files = [f.relative_to(crates).as_posix() for f in crates.rglob("*") if not f.is_dir()]
saved = {f: hashlib.sha256((crates / f).read_bytes()).hexdigest() for f in files if not f.startswith("index/")}
index = {f.rsplit("/", 1)[1] for f in files if f.startswith("index/")}
errors += [f"лишнее в индексе: {n}" for n in sorted(index - {x[0] for x in listed})]
errors += [f"ci/crates и Cargo.lock расходятся: {n}" for n in sorted(locked.keys() | saved.keys()) if locked.get(n) != saved.get(n)]
found = {p["name"]: p for p in meta["packages"] if p["id"] in members}
if set(found) != set(ALLOWED):
    errors.append(f"пакеты {sorted(found)}")
edges = 0
for name, package in sorted(found.items()):
    allowed = ALLOWED.get(name, set())
    for d in package["dependencies"]:
        edges += 1
        if d["kind"] or d["name"] not in allowed:
            errors.append(f"запрещённая связь {name} → {d['name']}, вид: {d['kind'] or 'обычная'}")
    for missing in sorted(allowed - {d["name"] for d in package["dependencies"]}):
        errors.append(f"нет связи {name} → {missing}")
    targets = sorted(k for t in package["targets"] for k in t["kind"])
    if targets != TARGETS.get(name):
        errors.append(f"цели {name}: {targets}")
    errors += [f"у цели {name} {t['name']} выключены тесты" for t in package["targets"] if not t["test"]]
print(f"пакетов {len(found)}, прямых связей {edges}, внешних пакетов {len(meta['packages']) - len(found)}, ошибок {len(errors)}")
print(*errors, sep="\n", end="\n" if errors else "")
sys.exit(bool(errors))
