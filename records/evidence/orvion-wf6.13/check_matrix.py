"""D5, orvion-wf6.13: сверка docs/d1/matrix.csv с пакетом. Запуск: python3 check_matrix.py <корень копии Orvion>"""
import csv, pathlib, re, sys

root = pathlib.Path(sys.argv[1]).resolve()
errors = []


def check(ok, text):
    if not ok:
        errors.append(text)


def table(name):
    with open(root / name, encoding="utf-8-sig", newline="") as f:
        return list(csv.DictReader(f))


def text(name):
    return (root / name).read_text(encoding="utf-8")


def anchors(name):
    return set(re.findall(r'id="([^"]+)"', text(name)))


matrix, registry = table("docs/d1/matrix.csv"), table("docs/d0/registry.csv")
srs, trace = text("Orvion_SRS_RU_v0.1.md"), text("docs/d1/trace.md")
trace_anchors, gaps = anchors("docs/d1/trace.md"), anchors("docs/d1/gaps.md")
agents_orv, srs_t = set(re.findall(r"^\| (ORV-\d\d) ", text("AGENTS.md"), re.M)), set(re.findall(r"\bT\d\d\b", srs))

ids = [r["ID D0"] for r in matrix]
check(len(ids) == 178 and len(set(ids)) == 178, f"строк {len(ids)}, разных ID {len(set(ids))}")
check(ids == [r["ID D0"] for r in registry], "набор или порядок ID расходится с docs/d0/registry.csv")
in_register = {a for a in anchors("docs/d1/register.md") if a.startswith("r-")}
expected = {"r-" + i.lower().replace(".", "-") for i in ids}
check(expected == in_register, f"якоря register.md: лишние или пропавшие {sorted(expected ^ in_register)}")
check({r["Документ"] for r in matrix} == {f"A{n:02}" for n in range(1, 21)}, "охвачены не все A01–A20")

links = 0
for m, d in zip(matrix, registry):
    i = m["ID D0"]
    for column in d:
        check(m[column] == d[column], f"{i}: столбец «{column}» расходится с registry.csv")
    source_lines = len(text(m["Источник"]).splitlines())
    for n in re.findall(r"\d+", m["Строки"]):
        check(1 <= int(n) <= source_lines, f"{i}: строки {n} нет в {m['Источник']}")
    for orv in re.findall(r"ORV-\d\d", m["Связанные работы"]):
        check(orv in agents_orv, f"{i}: {orv} нет в очереди AGENTS.md")
        check("by-" + orv.lower() in trace_anchors, f"{i}: {orv} нет в trace.md")
    for t in re.findall(r"T\d\d", m["Сценарий приёмки"]):
        check(t in srs_t and "by-" + t.lower() in trace_anchors, f"{i}: {t} нет в ТЗ или trace.md")
    for f in re.findall(r"F\d\d", m["Пробел"]):
        check(f.lower() in gaps, f"{i}: {f} нет в gaps.md")
    check(f"#r-{i.lower().replace('.', '-')}" in trace, f"{i}: trace.md на запись не ссылается")
    for column in ("Источник от папки D1", "Запись D0", "Запись D1", "Раздел или план", "Позиция F", "Разбор в D1"):
        for link in filter(None, re.split(r"[;,]\s*", m[column])):
            name, _, frag = link.partition("#")
            target = (root / "docs/d1" / name).resolve()
            links += 1
            if not target.is_file():
                check(False, f"{i}: «{column}» → нет файла {link}")
            elif re.fullmatch(r"L\d+(-L\d+)?", frag):
                last = int(re.findall(r"\d+", frag)[-1])
                check(last <= len(target.read_text(encoding="utf-8").splitlines()), f"{i}: нет строки {link}")
            elif frag:
                check(f'id="{frag}"' in target.read_text(encoding="utf-8"), f"{i}: нет якоря {link}")

print(f"строк {len(matrix)}, столбцов {len(matrix[0])}, ссылок {links}, ошибок {len(errors)}")
print("\n".join(errors))
sys.exit(bool(errors))
