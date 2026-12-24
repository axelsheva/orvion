"""Сверка `cargo metadata --locked --format-version 1` с A06.2: пакеты, прямые связи, внешние пакеты и цели. Вход — stdin."""
import json, sys

ALLOWED = {
    "types": set(),
    "ledger": {"types"},
    "simulator": {"types", "ledger"},
    "integration-tests": {"types", "ledger", "simulator"},
}
meta = json.load(sys.stdin)
members = set(meta["workspace_members"])
errors = [f"внешний пакет {p['name']}" for p in meta["packages"] if p["id"] not in members]
found = {p["name"]: p for p in meta["packages"] if p["id"] in members}
if set(found) != set(ALLOWED):
    errors.append(f"пакеты {sorted(found)}")
edges = 0
for name, package in found.items():
    normal = {d["name"] for d in package["dependencies"] if d["kind"] is None}
    other = [(d["name"], d["kind"]) for d in package["dependencies"] if d["kind"] is not None]
    edges += len(package["dependencies"])
    if normal != ALLOWED.get(name) or other:
        errors.append(f"связи {name}: {sorted(normal)}, для тестов и сборки {other}")
    targets = [t["kind"] for t in package["targets"]]
    if targets != [["lib"]]:
        errors.append(f"цели {name}: {targets}")
print(f"пакетов {len(found)}, прямых связей {edges}, ошибок {len(errors)}")
print("\n".join(errors))
sys.exit(bool(errors))
