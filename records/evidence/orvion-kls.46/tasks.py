"""Подсчёт для AC-3: python3 -B records/evidence/orvion-kls.46/tasks.py <commit> (из корня репозитория)."""
import json
import re
import subprocess
import sys

rev = sys.argv[1]


def show(path):
    return subprocess.check_output(["git", "show", f"{rev}:{path}"]).decode("utf-8-sig")


issues = [json.loads(line) for line in show(".beads/issues.jsonl").splitlines()]
issues = [i for i in issues if i.get("_type", "issue") == "issue"]
known = set(re.findall(r'^\| <a id="r-[^"]+"></a>\*\*\[([^\]]+)\]', show("docs/d1/register.md"), re.M))

REQ = re.compile(r"^Требовани[яе]:(.*?)(?=Проверк[аи]:|Результат проверя|$)", re.M)
CHECK = re.compile(r"(?:Проверк[аи]|Результат проверяют):")
NONE = "отдельного номера T или ДП у неё нет"


def lacks(issue):
    text = issue.get("description", "")
    return [name for name, ok in (("Требования", REQ.search(text)), ("Проверки", CHECK.search(text))) if not ok]


work = [i for i in issues if i["issue_type"] != "epic" and "needs-human" not in (i.get("labels") or [])]
opened = [i for i in work if i["status"] != "closed"]
print("требований в реестре:", len(known))
print("задач в наборе:", len(opened))
bad = [(i["id"], lacks(i)) for i in opened if lacks(i)]
print("без строки:", len(bad), bad)
closed = [(i["id"], lacks(i)) for i in work if i["status"] == "closed" and lacks(i)]
print("закрытые без строки:", len(closed), [(k, "+".join(v)) for k, v in closed])

unknown, numbers = [], 0
for i in opened:
    for seg in REQ.findall(i.get("description", "")):
        for token in re.findall(r"[A-Z][A-Z0-9]*-[A-Z0-9]+(?:\.[a-z])?", seg):
            numbers += 1
            if token not in known:
                unknown.append((i["id"], token))
        rest = re.sub(r"[A-Z][A-Z0-9]*-[A-Z0-9]+(?:\.[a-z])?|[\s,.;]", "", seg)
        if rest:
            print("прочий текст в строке «Требования»:", i["id"], seg.strip())
    if not any(re.search(r"[A-Z]+-", s) for s in REQ.findall(i.get("description", ""))):
        print("строка без номера:", i["id"])
print("номеров в строках:", numbers, "нет в реестре:", len(unknown), unknown)
none = [i["id"] for i in opened if NONE in i.get("description", "")]
print("со словами об отсутствии T и ДП:", len(none), " ".join(none))
print("то же среди закрытых:", [i["id"] for i in work if i["status"] == "closed" and NONE in i.get("description", "")])
for prefix in ("kls", "x09", "6yc", "70l", "8e4"):
    ids = sorted(
        (i["id"] for i in opened if i["id"].startswith(f"orvion-{prefix}.")),
        key=lambda s: [int(p) for p in s.split(".")[1:]],
    )
    print("первые два", prefix, ids[:2])
