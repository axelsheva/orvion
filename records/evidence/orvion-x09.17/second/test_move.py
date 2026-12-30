"""Самопроверка: move.py на половине 2 против задуманных ответов.

Запуск: python3 -B test_move.py ПАПКА_ДЛЯ_ВЫХОДА
"""

import collections
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE / "../../orvion-x09.14/second"))

from assigned import load, matches  # noqa: E402


def run(*args):
    subprocess.run([sys.executable, "-B", *map(str, args)], check=True)


def main(folder):
    folder = Path(folder)
    tasks, meant, answers = (folder / name for name in ("half2.jsonl", "half2-meant.jsonl", "answers.jsonl"))
    run(HERE / "half2.py", tasks, meant)
    run(HERE / "move.py", tasks, answers)
    planned, got = load(meant), load(answers)
    assert set(planned) == set(got) == set(load(tasks)), "не на каждое задание есть ответ и замысел"
    wrong = [i for i, m in planned.items() if not matches(m["meant"], got[i])]
    for i in wrong[:30]:
        print("не сошёлся:", i, str(planned[i]["meant"])[:150], "->", str({k: v for k, v in got[i].items() if k != "id"})[:150])
    assert not wrong, f"не сошлось {len(wrong)} из {len(planned)}"
    assert all("fields" in a for i, a in got.items() if i.endswith("/верно") and "signature" not in i and "snapshot" not in i
               and "entry-signed" not in i), "верный образец не читается"
    # У каждого поля каждого образца есть порча с отказом.
    fields = collections.defaultdict(bool)
    for i, a in got.items():
        found = re.fullmatch(r"ч2/([^/]+)/(\d+)/(.+)/[^/]+", i)
        if found and found[1] != "snapshot":
            fields[found.groups()] |= "refusal" in a
    empty = [k for k, refused in fields.items() if not refused]
    assert not empty, f"поля без отказа: {empty[:10]}"
    groups = collections.Counter(i.split("/")[1] for i in got)
    print(f"заданий {len(got)}, все задуманные сошлись; полей с отказом {len(fields)}")
    for name, count in sorted(groups.items()):
        print(f"  {name}: {count}")


if __name__ == "__main__":
    main(*sys.argv[1:])
