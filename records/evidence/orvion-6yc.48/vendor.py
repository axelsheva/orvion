"""Добавляет в рабочую папку orvion-6yc.2 пакеты voleith со сверкой сумм из packages.tsv.

python3 -I vendor.py <рабочая папка после prepare.py> <папка файлов .crate>
Сети не касается. Чужой код не правит.
"""
import csv, hashlib, json, pathlib, sys, tarfile

work, crates = map(pathlib.Path, sys.argv[1:3])
with open(pathlib.Path(__file__).resolve().parent / "packages.tsv", encoding="utf-8") as f:
    packages = list(csv.DictReader(f, delimiter="\t"))
for p in packages:
    top = f"{p['пакет']}-{p['версия']}"
    data = (crates / f"{top}.crate").read_bytes()
    if hashlib.sha256(data).hexdigest() != p["sha256"]:
        raise SystemExit(f"сумма не совпала: {top}")
    with tarfile.open(crates / f"{top}.crate") as t:
        if any(m.name.split("/")[0] != top for m in t.getmembers()):
            raise SystemExit(f"файл вне своей папки: {top}")
        t.extractall(work / "vendor", filter="data")
    (work / "vendor" / top / ".cargo-checksum.json").write_text(json.dumps({"files": {}, "package": p["sha256"]}))
print(f"сверено: пакетов voleith {len(packages)}")
