"""Сверяет ответы с назначенными: таблица пар P1 (a19-verification.md#p0-pairs) и ответы, задуманные в half2.py.

Запуск: python3 -B assigned.py ПОЛОВИНА1.jsonl ПОЛОВИНА2.jsonl ЗАДУМАНО.jsonl (первые два — ответы одной программы).
"""

import json
import sys

LOST, YES = {"result": "журнал утрачен"}, {"result": "принят"}
# Ответ на изменённую пару строки таблицы; у принятого журнала сверяют только исход.
TABLE = {
    "k3-data": LOST, "k3-hash": LOST, "k3-cut": LOST, "k3-after": YES,
    "k4-permit": {"refusal": "код"}, "k4-vote": {"refusal": "код"}, "k4-set": {"refusal": "код"},
    "k5-source": {"step": 7}, "k5-cert": {"step": 2}, "k5-handover": {"step": 7}, "k5-expiry": {"step": 7},
    "k6-2of4": {"step": 3}, "k6-repeat": {"refusal": "порядок"}, "k6-prevote-set": {"refusal": "связь"},
    "k6-prevote-one": {"step": 3}, "k6-round": {"step": 3}, "k6-epoch-one": {"step": 3},
    "k6-epoch-all": {"step": 2}, "k6-two-votes": {"result": "нарушение"},
}


def load(path):
    with open(path, encoding="utf-8") as lines:
        return {a["id"]: a for a in map(json.loads, lines)}


def main(half1, half2, meant):
    one, two = load(half1), load(half2)
    checked = [(f"p1/{row}/изменено", one, expected) for row, expected in TABLE.items()]
    checked += [(i, two, {k: v for k, v in e.items() if k != "id"}) for i, e in load(meant).items()]
    wrong = []
    for name, answers, expected in checked:
        got = {k: v for k, v in answers.get(name, {}).items() if k != "id"}
        if any(got.get(k) != v for k, v in expected.items()):
            wrong.append((name, expected, got))
    print(f"назначенных ответов {len(checked)}, не сошлись {len(wrong)}")
    for row in wrong[:10]:
        print("не сошёлся:", *row)
    sys.exit(1 if wrong or len(checked) <= len(TABLE) else 0)


if __name__ == "__main__":
    main(*sys.argv[1:])
