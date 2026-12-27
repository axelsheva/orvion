#!/usr/bin/env python3
"""Перечень пакетов voleith по шагам 1-2 A12.2: python3 deps.py <deps.json>

Замыкание считает по Cargo.lock закреплённого commit без зависимостей тестов.
Лицензию, дату и последний выпуск берёт с crates.io. Чужой код не скачивает и не запускает.
"""
import json, sys, time, tomllib, urllib.request

COMMIT = "f8709270b7b68f68f0aa472ebfe83761426db38a"
RAW = f"https://raw.githubusercontent.com/votura-io/voleith/{COMMIT}/"


def get(url):
    ask = urllib.request.Request(url, headers={"User-Agent": "dependency-list/1"})
    return urllib.request.urlopen(ask, timeout=30).read().decode()


by_name = {}
for p in tomllib.loads(get(RAW + "Cargo.lock"))["package"]:
    by_name.setdefault(p["name"], []).append(p)


def find(dep):
    name, *version = dep.split(" ")
    found = [p for p in by_name[name] if not version or p["version"] == version[0]]
    assert len(found) == 1, dep
    return found[0]


manifest = tomllib.loads(get(RAW + "Cargo.toml"))
direct = {d.get("package", n): d.get("optional", False) for n, d in manifest["dependencies"].items()}
todo = [find(d) for d in by_name["voleith"][0]["dependencies"] if d.split(" ")[0] in direct]
assert {p["name"] for p in todo} == set(direct)
seen = {}
while todo:
    p = todo.pop()
    if (p["name"], p["version"]) not in seen:
        seen[p["name"], p["version"]] = p
        todo += [find(d) for d in p.get("dependencies", [])]
crate = json.loads(get("https://crates.io/api/v1/crates/voleith/0.5.0"))["version"]
rows = [{"name": "voleith", "version": "0.5.0", "checksum": crate["checksum"], "license": crate["license"],
         "released": crate["created_at"][:10], "yanked": crate["yanked"], "direct": None}]
for (name, version), p in sorted(seen.items()):
    info = json.loads(get(f"https://crates.io/api/v1/crates/{name}"))
    this = next(v for v in info["versions"] if v["num"] == version)
    assert this["checksum"] == p["checksum"], name
    rows.append({"name": name, "version": version, "checksum": this["checksum"], "license": this["license"],
                 "released": this["created_at"][:10], "yanked": this["yanked"],
                 "latest": info["crate"]["max_stable_version"], "repository": info["crate"]["repository"],
                 "direct": name in direct, "optional": direct.get(name, False)})
    time.sleep(1)
json.dump({"commit": COMMIT, "read_on": "2026-12-27", "packages": rows}, open(sys.argv[1], "w"), ensure_ascii=False, indent=1)
print(len(rows) - 1, "пакетов кроме voleith, прямых", len(direct))
