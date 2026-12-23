"""D5, orvion-wf6.13: полнота docs/d5/review.md. Запуск из корня Orvion: python3 records/evidence/orvion-wf6.13/check_review.py"""
import collections, pathlib, re, sys

here = pathlib.Path(__file__).parent
review = (here / "../../../docs/d5/review.md").resolve().read_text(encoding="utf-8")
errors = []
found = {}
for name in sorted(here.glob("r[1-8].md")):
    for line in name.read_text(encoding="utf-8").splitlines():
        m = re.match(r"\| (?:\*\*)?(R\d-\d\d)(?:\*\*)? \| (?:\*\*)?(\w+)", line)
        if m:
            found[m[1]] = m[2].lower()
table, level = {}, None
section = review.split('<a id="findings"></a>')[1].split('<a id="journal"></a>')[0]
for line in section.splitlines():
    if line.startswith("### "):
        level = {"Блокирующие": "блокирующее", "Важные": "важное", "Малые": "малое"}[line[4:]]
    m = re.match(r"\| ((?:R\d|D5)-\d\d) \|", line)
    if m:
        cells = [c.strip() for c in line.strip("|").split(" | ")]
        if m[1] in table:
            errors.append(f"{m[1]} записан дважды")
        table[m[1]] = level
        if not re.search(r"\]\(\.\./d\d/", cells[1]) or not re.fullmatch(r"A\d\d(, A\d\d)*", cells[-2]) or not re.search(r"P\d", cells[-1]):
            errors.append(f"{m[1]}: нет места, владельца или срока")
# Тяжесть, которую ведущий изменил после ревью. Причины — в review-1.md.
found |= {"R2-03": "блокирующее", "R7-03": "блокирующее", "R7-04": "малое"}
for i in sorted(found.keys() | {k for k in table if k[0] == "R"}):
    if found.get(i) != table.get(i):
        errors.append(f"{i}: в записи {found.get(i)}, в протоколе {table.get(i)}")
rows = set(re.findall(r"^\| (A\d\d) \| `44aa3c0` \|", review, re.M))
if rows != {f"A{n:02}" for n in range(1, 21)}:
    errors.append("охвачены не все направления")
directions = {}
for line in re.findall(r"^\| A\d\d \| `44aa3c0` \|.*$", review, re.M):
    cell = line.strip("|").split(" | ")[-1]
    for a, x, y in re.findall(r"(R\d|D5)-(\d\d)(?: – (?:R\d|D5)-(\d\d))?", cell):
        for n in range(int(x), int(y or x) + 1):
            directions.setdefault(f"{a}-{n:02}", []).append(line[2:5])
for i in table:
    if i not in directions:
        errors.append(f"{i}: не назван ни у одного направления")
if len(re.findall(r"^\| \[F0[1-8]\]", review, re.M)) != 8:
    errors.append("строк F01–F08 не восемь")
print(f"замечаний {len(table)}: {dict(collections.Counter(table.values()))}, ошибок {len(errors)}")
print("\n".join(errors))
sys.exit(bool(errors))
