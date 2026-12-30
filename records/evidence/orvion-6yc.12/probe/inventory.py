"""Таблица внешних пакетов дерева (AC-3): python3 -I inventory.py <вывод cargo metadata> <Cargo.lock> > packages.tsv"""
import json, sys, tomllib

with open(sys.argv[1], encoding="utf-8") as f:
    meta = json.load(f)
with open(sys.argv[2], "rb") as f:
    sums = {(p["name"], p["version"]): p.get("checksum", "-") for p in tomllib.load(f)["package"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}

print("пакет\tверсия\tисточник\tsha256\tлицензия\tфункции\tbuild.rs\tкомпилятор C")
for p in sorted(meta["packages"], key=lambda p: (p["name"], p["version"])):
    if not p["source"]:
        continue  # сама пробная программа
    node = nodes[p["id"]]
    script = any("custom-build" in t["kind"] for t in p["targets"])
    # Компилятор C нужен сборочному сценарию, который берёт cc или cmake.
    native = any(d["name"] in ("cc", "cmake") and any(k["kind"] == "build" for k in d["dep_kinds"]) for d in node["deps"])
    print(p["name"], p["version"], p["source"], sums[p["name"], p["version"]],
          p["license"] or p["license_file"] or "нет", ",".join(node["features"]) or "-",
          "есть" if script else "нет", "да" if native else "нет", sep="\t")
