"""Набор внешних пакетов для сборки без сети: ci/crates/. Запуск нужен только при смене Cargo.lock и только с сетью.

Для каждого пакета из Cargo.lock кладёт файл .crate и строку его версии из индекса crates.io. Лишнее удаляет.
Суммы сверяет с Cargo.lock. При сборке их сверяет сам Cargo.
"""
import hashlib, json, pathlib, shutil, tomllib, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent
SAVED = ROOT / "crates.new"  # прежний набор меняют целиком и только после всех сверок


def get(url):
    request = urllib.request.Request(url, headers={"User-Agent": "cargo-local-registry"})
    with urllib.request.urlopen(request, timeout=60) as answer:
        return answer.read()


def place(name):
    """Раскладка индекса: https://doc.rust-lang.org/cargo/reference/registry-index.html#index-files"""
    n = name.lower()
    return f"{len(n)}/{n}" if len(n) < 3 else f"3/{n[0]}/{n}" if len(n) == 3 else f"{n[:2]}/{n[2:4]}/{n}"


lock = tomllib.loads((ROOT.parent / "Cargo.lock").read_text(encoding="utf-8"))
packages = [p for p in lock["package"] if "source" in p]
shutil.rmtree(SAVED, ignore_errors=True)
for p in packages:
    name, version, checksum = p["name"], p["version"], p["checksum"]
    if p["source"] != "registry+https://github.com/rust-lang/crates.io-index":
        raise SystemExit(f"чужой источник: {name}")
    data = get(f"https://static.crates.io/crates/{name}/{name}-{version}.crate")
    lines = [l for l in get(f"https://index.crates.io/{place(name)}").decode().splitlines() if json.loads(l)["vers"] == version]
    if hashlib.sha256(data).hexdigest() != checksum or [json.loads(l)["cksum"] for l in lines] != [checksum]:
        raise SystemExit(f"сумма не совпала: {name} {version}")
    index = SAVED / "index" / place(name)
    index.parent.mkdir(parents=True, exist_ok=True)
    with index.open("a", encoding="utf-8") as f:  # у одного имени может быть несколько версий
        f.write(lines[0] + "\n")
    (SAVED / f"{name}-{version}.crate").write_bytes(data)
    print(f"{name} {version}: {len(data)} байт")
shutil.rmtree(ROOT / "crates", ignore_errors=True)
SAVED.rename(ROOT / "crates")
print(f"пакетов {len(packages)}")
