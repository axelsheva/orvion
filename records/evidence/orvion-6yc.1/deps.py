#!/usr/bin/env python3
"""Перечень пакетов K3 по шагам 1-2 A12.2: python3 deps.py <черновик.json> <deps.json>

Берёт имена и версии из черновика, суммы - из Cargo.lock закреплённого commit,
лицензию, дату и последний выпуск - с crates.io. Чужой код не скачивает и не запускает.
"""
import json, sys, time, tomllib, urllib.request

COMMIT = "b0bfd44db341"
LOCK = f"https://raw.githubusercontent.com/genoryn/genoryn/{COMMIT}/Cargo.lock"


def get(url):
    ask = urllib.request.Request(url, headers={"User-Agent": "dependency-list/1"})
    for attempt in range(4):
        try:
            return urllib.request.urlopen(ask, timeout=30).read()
        except OSError:
            if attempt == 3:
                raise
            time.sleep(3)


draft = json.load(open(sys.argv[1]))
lock = {(p["name"], p["version"]): p for p in tomllib.loads(get(LOCK).decode())["package"]}
surface = {(p["name"], p["version"]): p for p in draft["build_surface"]}
known = {(p["name"], p["version"]): p for p in draft["crypto"]}
rows = []
for p in sorted(draft["crypto"] + draft["other"], key=lambda p: (p["name"], p["version"])):
    key = (p["name"], p["version"])
    info = json.loads(get(f"https://crates.io/api/v1/crates/{key[0]}"))
    this = next(v for v in info["versions"] if v["num"] == key[1])
    time.sleep(1)
    assert this["checksum"] == lock[key]["checksum"], key
    assert lock[key]["source"].startswith("registry+https://github.com/rust-lang/crates.io-index"), key
    s = surface[key]
    rows.append({
        "name": key[0], "version": key[1], "checksum": this["checksum"], "license": this["license"],
        "released": this["created_at"][:10], "yanked": this["yanked"],
        "latest": info["crate"]["max_stable_version"], "repository": info["crate"]["repository"],
        "in": p["in"], "direct_in": p["direct_in"], "build_rs": bool(s["build_rs"]),
        "links": s["links"], "advisories": known.get(key, {}).get("advisories_for_version", []),
    })
out = {"commit": COMMIT, "source": "crates.io", "read_on": "2026-12-27", "counts": draft["counts"], "packages": rows}
json.dump(out, open(sys.argv[2], "w"), ensure_ascii=False, indent=1)
print(len(rows), "пакетов, суммы совпали с Cargo.lock")
