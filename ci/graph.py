"""Сверка `cargo metadata --locked --format-version 1` с A06.2: пакеты, прямые связи, внешние пакеты и цели. Вход — stdin."""
import json, sys

ALLOWED = {
    "types": set(),
    "ledger": {"types"},
    "simulator": {"types", "ledger"},
    "integration-tests": {"types", "ledger", "simulator"},
}
# Новую цель, например tests/t02.rs, добавляют сюда тем же коммитом.
TARGETS = {name: ["lib"] for name in ALLOWED} | {"integration-tests": ["bin", "lib", "test"]}

meta = json.load(sys.stdin)
members = set(meta["workspace_members"])
errors = [f"внешний пакет {p['name']}" for p in meta["packages"] if p["id"] not in members]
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
