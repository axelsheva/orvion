"""Известные уязвимости версий из перечня допуска: python3 osv.py. Спрашивает открытую базу OSV, наружу уходят только имя и версия пакета."""
import json, pathlib, re, urllib.request
text = (pathlib.Path(__file__).parent.parent / "orvion-x09.11/components.md").read_text(encoding="utf-8")
packages = sorted(set(re.findall(r"^\| `([\w-]+)` \| (\d+\.\d+\.\d+[\w.+-]*) \|", text, re.M)))
def ask(name, version):
    body = json.dumps({"version": version, "package": {"name": name, "ecosystem": "crates.io"}}).encode()
    with urllib.request.urlopen(urllib.request.Request("https://api.osv.dev/v1/query", body), timeout=30) as answer:
        return [v["id"] for v in json.load(answer).get("vulns", [])]
assert ask("rustls", "0.23.4"), "контроль: у старой версии запись есть"
found = 0
for name, version in packages:
    ids = ask(name, version); found += len(ids)
    print(name, version, " ".join(ids) or "нет записей")
print("пакетов", len(packages), "записей", found)
