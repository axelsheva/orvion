"""Рабочая папка прототипа вне Git: чужие пакеты и исходники со сверкой сумм, наш код рядом.

python3 -I prepare.py <новая папка> <папка файлов .crate> <копия Genoryn на b0bfd44db341>
Сети не касается. Списки: packages.tsv (SHA-256 архивов), sources.tsv (хеши git файлов Genoryn).
"""
import csv, hashlib, json, pathlib, shutil, sys, tarfile

HERE = pathlib.Path(__file__).resolve().parent
work, crates, genoryn = (pathlib.Path(a).resolve() for a in sys.argv[1:4])
work.mkdir(parents=True)


def table(name):
    with open(HERE / name, encoding="utf-8") as f:
        return list(csv.DictReader(f, delimiter="\t"))


packages = table("packages.tsv")
for p in packages:
    top = f"{p['пакет']}-{p['версия']}"
    data = (crates / f"{top}.crate").read_bytes()
    if hashlib.sha256(data).hexdigest() != p["sha256"]:
        raise SystemExit(f"сумма не совпала: {top}")
    with tarfile.open(crates / f"{top}.crate") as t:
        if any(m.name.split("/")[0] != top for m in t.getmembers()):
            raise SystemExit(f"файл вне своей папки: {top}")
        t.extractall(work / "vendor", filter="data")
    # Сумму архива сверили выше. Cargo сверит её с Cargo.lock.
    (work / "vendor" / top / ".cargo-checksum.json").write_text(json.dumps({"files": {}, "package": p["sha256"]}))

sources = table("sources.tsv")
for s in sources:
    data = (genoryn / s["файл"]).read_bytes()
    if hashlib.sha1(b"blob %d\0" % len(data) + data).hexdigest() != s["хеш git"]:
        raise SystemExit(f"хеш git не совпал: {s['файл']}")
    to = work / "genoryn" / s["файл"]
    to.parent.mkdir(parents=True, exist_ok=True)
    to.write_bytes(data)

shutil.copytree(HERE / "code", work / "code", ignore=shutil.ignore_patterns("target"))
(work / ".cargo").mkdir()
(work / ".cargo/config.toml").write_text(
    '[source.crates-io]\nreplace-with = "saved"\n[source.saved]\ndirectory = "vendor"\n[net]\noffline = true\n')
print(f"сверено: пакетов {len(packages)}, файлов Genoryn {len(sources)}")
