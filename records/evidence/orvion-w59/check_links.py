"""Orvion, orvion-w59: ссылки, якоря и строки #L всех md. Запуск из корня Orvion: python3 records/evidence/orvion-w59/check_links.py"""
import pathlib, re, subprocess, sys
from urllib.parse import unquote

BASE = "3cbf940"  # версия, на которую ведут прежние ссылки #L
root = pathlib.Path.cwd()
git = lambda *a: subprocess.run(["git", *a], capture_output=True, text=True, check=True).stdout
files = [root / f for f in git("ls-files", "-co", "--exclude-standard", "*.md").split("\n") if f and not f.startswith("records/evidence/")]
cache, errors, links = {}, [], 0


def load(p):
    if p not in cache:
        t = p.read_text(encoding="utf-8")
        ids = re.findall(r'<a id="([^"]+)"', t)
        for h in re.findall(r"^#+ (.+)$", re.sub(r"^```.*?^```", "", t, flags=re.S | re.M), re.M):
            h = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", h).replace("`", "").strip().lower()
            ids.append(re.sub(r"[^\w\- ]", "", h).replace(" ", "-"))
        cache[p] = (t, ids)
    return cache[p]


for f in files:
    text, _ = load(f)
    rel = f.relative_to(root)
    ids = re.findall(r'<a id="([^"]+)"', text)
    errors += [f"{rel}: якорь {i} повторён" for i in {i for i in ids if ids.count(i) > 1}]
    for n, line in enumerate(text.splitlines(), 1):
        for target in re.findall(r"\]\(([^)\s]+)\)", re.sub(r"`[^`]*`", "", line)):
            if re.match(r"[a-z]+:", target):
                continue
            links += 1
            name, _, frag = target.partition("#")
            p = (f.parent / unquote(name)).resolve() if name else f
            if not p.exists():
                errors.append(f"{rel}:{n}: нет файла {target}")
            elif m := re.fullmatch(r"L(\d+)(?:-L(\d+))?", frag):
                if int(m[2] or m[1]) > len(p.read_text(encoding="utf-8").splitlines()):
                    errors.append(f"{rel}:{n}: нет строки {target}")
            elif frag and p.suffix == ".md" and frag not in load(p)[1]:
                errors.append(f"{rel}:{n}: нет якоря {target}")
# Прежние якоря живы, строки с номерами не сдвинуты.
for name in git("ls-tree", "-r", "--name-only", BASE).splitlines():
    if not name.endswith(".md") or name.startswith("records/"):
        continue
    old = git("show", f"{BASE}:{name}")
    new = (root / name).read_text(encoding="utf-8") if (root / name).exists() else ""
    gone = set(re.findall(r'<a id="([^"]+)"', old)) - set(re.findall(r'<a id="([^"]+)"', new))
    errors += [f"{name}: пропал якорь {i}" for i in sorted(gone)]
    if name in ("Orvion_SRS_RU_v0.1.md", "AGENTS.md", "README.md") or name.startswith("docs/d0/"):
        head = 28 if name == "README.md" else None  # ссылки #L ведут в README не дальше строки 20, новое стоит после 28
        if old.splitlines()[:head] != new.splitlines()[:head]:
            errors.append(f"{name}: строки, на которые ведут #L, изменились")
print(f"файлов {len(files)}, ссылок {links}, ошибок {len(errors)}")
print("\n".join(errors))
sys.exit(bool(errors))
