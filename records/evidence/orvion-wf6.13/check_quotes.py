"""D5, orvion-wf6.13: цитаты «…» из таблиц замечаний есть в пакете. Запуск: python3 check_quotes.py <корень копии> <записи>"""
import pathlib, re, sys


def norm(s):
    s = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", s)
    return re.sub(r"[\s*`«»„“\"]+", " ", s.replace("\\|", "|")).strip().lower()


root = pathlib.Path(sys.argv[1])
corpus = " ".join(norm(p.read_text(encoding="utf-8")) for p in sorted(root.rglob("*")) if p.suffix in {".md", ".csv", ".py"})
total = missing = 0
for name in sys.argv[2:]:
    for line in pathlib.Path(name).read_text(encoding="utf-8").splitlines():
        m = re.match(r"\| (?:\*\*)?(R\d-\d\d)", line)
        if not m:
            continue
        for quote in re.findall(r"«((?:[^«»]|«[^«»]*»)*)»", line):
            for part in re.split(r"…|\.\.\.", quote):
                part = norm(part).strip(" .,;:")
                if len(part) < 12:
                    continue
                total += 1
                if part not in corpus:
                    missing += 1
                    print(f"{m[1]}: {part}")
print(f"фрагментов {total}, не найдено {missing}")
