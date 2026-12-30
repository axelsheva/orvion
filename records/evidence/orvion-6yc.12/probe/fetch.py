"""Папка пакетов для пробной сборки ADR 0010: локальный реестр Cargo, раскладка как у ci/crates.

python3 -I fetch.py <wasmi|wasmtime> <новая папка>               скачать пакеты и строки индекса; только после разрешения владельца
python3 -I fetch.py <wasmi|wasmtime> <новая папка> --index-only  только строки индекса: их хватает для cargo generate-lockfile --offline
python3 -I fetch.py <wasmi|wasmtime> - --list                    без сети: что будет скачано
"""
import csv, hashlib, json, pathlib, shutil, sys, urllib.request

HERE = pathlib.Path(__file__).resolve().parent
SAVED = HERE.parents[3] / "ci" / "crates"  # пакеты, которые уже лежат в репозитории


def get(url):
    request = urllib.request.Request(url, headers={"User-Agent": "generic-research-client/1.0"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return answer.read()


def place(name):
    """Раскладка индекса: https://doc.rust-lang.org/cargo/reference/registry-index.html#index-files"""
    n = name.lower()
    return f"{len(n)}/{n}" if len(n) < 3 else f"3/{n[0]}/{n}" if len(n) == 3 else f"{n[:2]}/{n[2:4]}/{n}"


variant, folder, mode = sys.argv[1], sys.argv[2], sys.argv[3] if len(sys.argv) > 3 else ""
if variant not in ("wasmi", "wasmtime") or mode not in ("", "--index-only", "--list"):
    raise SystemExit(__doc__)
with (HERE.parent / "download-list.tsv").open(encoding="utf-8", newline="") as f:
    rows = [r for r in csv.DictReader(f, delimiter="\t") if variant in r["варианты"].split("+")]
if mode == "--list":
    for r in rows:
        print(r["пакет"], r["версия"], r["байт"], r["sha256"], sep="\t")
    print(f"пакетов {len(rows)}, байт {sum(int(r['байт']) for r in rows)}")
    raise SystemExit

out = pathlib.Path(folder)
shutil.copytree(SAVED, out)  # падает, если папка уже есть
for r in rows:
    name, version, checksum = r["пакет"], r["версия"], r["sha256"]
    lines = [l for l in get(f"https://index.crates.io/{place(name)}").decode().splitlines() if json.loads(l)["vers"] == version]
    if [json.loads(l)["cksum"] for l in lines] != [checksum]:
        raise SystemExit(f"сумма в индексе не та: {name} {version}")
    index = out / "index" / place(name)
    index.parent.mkdir(parents=True, exist_ok=True)
    with index.open("a", encoding="utf-8") as f:  # у одного имени может быть несколько версий
        f.write(lines[0] + "\n")
    if mode != "--index-only":
        data = get(f"https://static.crates.io/crates/{name}/{name}-{version}.crate")
        if hashlib.sha256(data).hexdigest() != checksum:
            raise SystemExit(f"сумма файла не та: {name} {version}")
        (out / f"{name}-{version}.crate").write_bytes(data)
    print(name, version)
print(f"пакетов {len(rows)}")
