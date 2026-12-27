#!/usr/bin/env python3
"""Independent recount of the PRIV verdicts. Usage: python3 recount.py <documents-root>"""
import json
import math
import re
import sys
from pathlib import Path

MIB = 1048576
ORDER = ["превышает", "нет данных", "не определено", "в пределах"]


def num(text):
    digits = re.sub(r"\s", "", text)
    return int(digits) if digits.isdigit() else None


def thresholds(a19):
    part = a19.split('<a id="priv"></a>')[1].split("**Профиль ОП1.**")[1].split("Пороги взяты")[0]

    def row(name):
        line = next(x for x in part.splitlines() if x.startswith("| " + name))
        return line.split("|")[3]

    def get(name, pattern):
        return num(re.search(pattern, row(name)).group(1))

    ms, mib = r"p95 до ([\d ]+) мс", r"пик до ([\d ]+) МиБ"
    out = {}
    for step, name in (("create", "Создать"), ("verify-h", "Проверить на H"), ("verify-v", "Проверить на V")):
        out[step + "-time"] = get(name, ms)
        out[step + "-mem"] = get(name, mib) * MIB
    out["send-total"] = get("Отправить", r"До ([\d ]+) байт всего")
    out["send-message"] = get("Отправить", r"сообщение до ([\d ]+) КиБ") * 1024
    out["send-proof"] = get("Отправить", r"доказательство до ([\d ]+) КиБ") * 1024
    out["net"] = get("Передать", r"До ([\d ]+) байт")
    out["path"] = get("Весь путь", ms)
    out["restore-time"] = get("Восстановить", r"До ([\d ]+) минут") * 60000
    out["restore-mem"] = get("Восстановить", mib) * MIB
    return out


def verdict(low, high, limit):
    if limit is None:
        return "порога нет"
    if high is not None and high <= limit:
        return "в пределах"
    if low is not None and low > limit:
        return "превышает"
    if low is not None and high is not None:
        return "не определено"
    return "нет данных"


def tables(doc):
    """Rows of the four candidate tables, in document order."""
    out = {}
    for n in range(1, 5):
        block = doc.split(f"<!-- K{n}: таблицу пишет check.py -->")[1]
        rows = []
        for line in block.lstrip("\n").splitlines():
            if not line.startswith("|"):
                break
            rows.append([c.strip() for c in line.strip("|").split("|")])
        out[f"K{n}"] = rows[2:]
    return out


def main(root):
    root = Path(root)
    limits = thresholds((root / "docs/d4/a19-verification.md").read_text(encoding="utf-8"))
    data = json.loads((root / "records/evidence/orvion-kls.44/estimates.json").read_text(encoding="utf-8"))
    doc = (root / "docs/d2/privacy-estimates.md").read_text(encoding="utf-8")
    ser = data["series"]
    per_send, per_op = ser["sent"] / ser["success"], ser["ids"] / ser["success"]
    factor = {"sent": per_send, "created": per_op, "one": None}
    problems = []
    docrows = tables(doc)
    experiments = {m.group(1): m.group(0) for m in re.finditer(r"^\| *(?:<a id=\"[^\"]*\"></a>)? *(О\d+) *\|.*$", doc, re.M)}
    print("Пороги:", limits)
    print("Опыты:", len(experiments))
    for line in experiments.values():
        cells = [c.strip() for c in line.strip("|").split("|")]
        print("  ", cells[0], "| роль/срок:", " | ".join(cells[-2:]))
    summary = {}
    for cand in ("K1", "K2", "K3", "K4"):
        rows = [r for r in data["rows"] if r["candidate"] == cand]
        table = docrows[cand]
        if len(rows) != len(table):
            problems.append(f"{cand}: строк в json {len(rows)}, в таблице {len(table)}")
        got = {}
        for i, (row, cells) in enumerate(zip(rows, table), 1):
            step = row["step"]
            low = row["low"]["value"] if row["low"] else None
            high = row["high"]["value"] if row["high"] else None
            limit = limits.get(step)
            k = factor[row["series"]]
            # The network threshold includes retries, so it is judged per successful ID.
            if step == "net":
                v = verdict(low and round(low * k), high and round(high * k), limit)
            else:
                v = verdict(low, high, limit)
            tag = f"{cand} строка {i} {step} [{row['env']}]"
            got.setdefault(v, []).append(step)
            shown = cells[6].replace("*", "").lower()
            if shown != v:
                problems.append(f"{tag}: вердикт в таблице «{shown}», пересчёт «{v}»")
            if num(cells[2]) != limit and not step.startswith("restore-time"):
                problems.append(f"{tag}: порог в таблице «{cells[2]}», по A19 {limit}")
            for label, cell, value in (("нижняя", cells[3], low), ("верхняя", cells[4], high)):
                if num(cell) != value:
                    problems.append(f"{tag}: {label} в таблице «{cell}», в json {value}")
            if k is not None and (low is not None or high is not None) and not step.endswith("-mem"):
                # Outward rounding: the lower bound down, the upper bound up.
                want = [None if low is None else math.floor(low * k), None if high is None else math.ceil(high * k)]
                have = [num(x) for x in cells[5].split("–")]
                if len(have) == 1:
                    have = have * 2
                if have != want:
                    problems.append(f"{tag}: серия в таблице «{cells[5]}», пересчёт {want}")
            unknown = v in ("нет данных", "не определено") or (low is None and high is None)
            tests = row["tests"]
            if unknown and not tests:
                problems.append(f"{tag}: «{v}» без опыта")
            for t in tests:
                if t not in experiments:
                    problems.append(f"{tag}: опыта {t} нет в таблице опытов")
        judged = [v for v in got if v != "порога нет"]
        summary[cand] = min(judged, key=ORDER.index)
        print(f"\n{cand}: общий вердикт: {summary[cand]}")
        for v in ORDER + ["порога нет"]:
            if v in got:
                print(f"  {v}: {len(got[v])} ({', '.join(sorted(set(got[v])))})")
    result = doc.split('<a id="result"></a>')[1].split('<a id="rules"></a>')[0]
    for cand, v in summary.items():
        line = next(x for x in result.splitlines() if x.startswith(f"| {cand} "))
        shown = line.split("|")[2].strip().replace("*", "")
        if shown != v:
            problems.append(f"Итог {cand}: «{shown}», пересчёт «{v}»")
    print("\nРасхождения:", len(problems))
    for p in problems:
        print(" ", p)


if __name__ == "__main__":
    assert verdict(1, 2, 2) == "в пределах" and verdict(3, None, 2) == "превышает"
    assert verdict(1, 3, 2) == "не определено" and verdict(1, None, 2) == "нет данных"
    main(sys.argv[1])
