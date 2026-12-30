"""Ответы одной программы против задуманных и условие AC-2 о верных снимках.

Запуск: python3 -B planned.py ЗАДУМАНО.jsonl ПОЛОВИНА_2.jsonl ОТВЕТЫ_2.jsonl ПОЛОВИНА_1.jsonl ОТВЕТЫ_1.jsonl
Код 0 — все задуманные ответы сошлись, среди верных есть полный снимок и непустой список открытых X.
"""

import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent / "../orvion-x09.14/second"))

from assigned import load, matches  # noqa: E402

meant, tasks2, answers2, tasks1, answers1 = map(load, sys.argv[1:])
wrong = [i for i, m in meant.items() if not matches(m["meant"], answers2.get(i, {}))]
print(f"задуманных ответов {len(meant)}, не сошлись {len(wrong)}", *wrong[:5])
good = [
    ("committee_root" in tasks[i]["wanted"], a["end"]["открытые"])
    for tasks, answers in ((tasks1, answers1), (tasks2, answers2))
    for i, a in answers.items()
    if tasks[i]["task"] == "snapshot" and a.get("end") and a["end"]["step"] == 0
]
full, opened = sum(whole for whole, _ in good), sum(bool(x) for _, x in good)
print(f"верных снимков {len(good)}, полных {full}, диапазона {len(good) - full}, с открытыми X {opened}")
sys.exit(1 if wrong or not meant or not full or not opened else 0)
