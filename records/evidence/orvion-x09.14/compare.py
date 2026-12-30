"""Сравнивает ответы двух программ на одном входе.

Запуск: python3 -B compare.py ВХОД.jsonl ПЕРВАЯ.jsonl ВТОРАЯ.jsonl [ПОКРЫТИЕ.tsv]
Код 0 — все ответы равны и ни одна группа не пуста.
"""

import collections
import json
import sys


def load(path):
    with open(path, encoding="utf-8") as lines:
        return [json.loads(line) for line in lines if line.strip()]


def main(source, first_path, second_path, coverage=None):
    asked = load(source)
    first = {a["id"]: a for a in load(first_path)}
    second = {a["id"]: a for a in load(second_path)}
    ids = [q["id"] for q in asked]
    if not ids or len(set(ids)) != len(ids) or set(ids) != set(first) or set(ids) != set(second):
        sys.exit("недействительно: пустой вход или номера пар и ответов не совпадают")
    total, equal = collections.Counter(), collections.Counter()
    for q in asked:
        if q["task"] != "read":
            group = "задание " + q["task"]
        elif q["kind"] == "конверт":
            group = "конверт " + q["id"].split("/")[1].removeprefix("конверт ") if q["id"].split("/")[1].startswith("конверт ") else "конверт, особые"
        else:
            group = q["kind"]
        total[group] += 1
        equal[group] += first[q["id"]] == second[q["id"]]
    for group in sorted(total):
        print(f"{group}: пар {total[group]}, одинаковых {equal[group]}")
    different = [i for i in ids if first[i] != second[i]]
    print(f"всего пар {len(ids)}, одинаковых {len(ids) - len(different)}, различных {len(different)}")
    for i in different[:5]:
        print("различие:", i)
    if coverage:
        write_coverage(asked, first, coverage)
    sys.exit(1 if different else 0)


def write_coverage(asked, answers, target):
    """Вид записи -> поле -> пара с отказом (R-3). Берут отказ, отличный от «обрыв», если он есть."""
    fields = {}
    for q in asked:
        parts = q["id"].split("/")
        if q["task"] != "read" or len(parts) < 5 or parts[1].startswith("особые"):
            continue
        kind = parts[1]
        # Первое поле записи не имеет имени: у рамки это длина, у варианта — код.
        field = "/".join(parts[3:-1]) or "код варианта"
        refusal = answers[q["id"]].get("refusal")
        best = fields.setdefault((kind, field), (None, None))
        if refusal and (best[0] is None or best[0] == "обрыв" != refusal):
            fields[kind, field] = (refusal, q["id"])
    empty = [key for key, value in fields.items() if value[0] is None]
    with open(target, "w", encoding="utf-8") as out:
        out.write("вид\tполе\tотказ\tпара\n")
        for (kind, field), (refusal, pair) in sorted(fields.items()):
            out.write(f"{kind}\t{field}\t{refusal}\t{pair}\n")
    only_cut = [key for key, value in fields.items() if value[0] == "обрыв"]
    print(f"полей {len(fields)}, без отказа {len(empty)}, только «обрыв» {len(only_cut)}")
    for kind, field in sorted(only_cut):
        print(f"только обрыв: {kind}: {field}")
    if not fields or empty:
        sys.exit("недействительно: есть поле без пары с отказом")


if __name__ == "__main__":
    main(*sys.argv[1:])
