"""Сверяет вход и решения набора ORV-02 с текстом docs/d4/a19-verification.md.

Правила взяты из разделов #y1, #random, #orv02, #trace и #input-lines. Код Rust скрипт
не читает: он запускает готовую программу `p0` и разбирает её вывод.
Запуск: python3 -B check_input.py <программа p0> <вывод p0 set Y1 1 1000>
"""

import hashlib
import re
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor

WORD = 2**64 - 1


def answers(state):
    while True:
        state = (state + 0x9E3779B97F4A7C15) & WORD
        z = state
        z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & WORD
        z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & WORD
        yield z ^ (z >> 31)


def head(seed, draw):
    """Строки «Входа» до решений и после них. Берёт первый 31 ответ."""
    before = [
        f"trace_v=1 scenario=Y1_{seed} profile=M1 queue=Y1 seed={seed}",
        "start A=100 B=7 h=40 nocredit=-",
        "height Y1",
    ]
    last = None
    for n in (1, 2, 3):
        side, amount, term, tick, same = (next(draw) for _ in range(5))
        source, target = ("A", "B") if side % 2 == 0 else ("B", "A")
        key = last[1] if last and same % 5 == 0 and last[0] == source else f"K{n}"
        last = (source, key)
        before.append(
            f"op X=X{n} from={source} to={target} m={amount % 60 + 1} fee=0 fee_base=0 "
            f"fee_limit=0 T={term % 12 + 44} replay_key={key} tick={tick % 30}"
        )
    stops = next(draw) % 4
    after = []
    for n in range(3):
        role, event, point, time = (next(draw) for _ in range(4))
        if n < stops:
            after.append(
                f"fault stop={'ABD'[role % 3]} event={event % 12 + 1} "
                f"point={point % 5 + 1} for={time % 40 + 1}"
            )
    lost, start, time = (next(draw) for _ in range(3))
    if lost % 2 == 1:
        after.append(f"fault quorum=D from={start % 100} to={start % 100 + time % 100 + 1}")
    return before, after + ["expect closed=ALL", "limit steps=5000 ticks=5000"]


def order(key):
    kind, source, target, x, number = key.split(":")
    return kind.encode(), "ABDK".index(source), "ABDK".index(target), x.encode(), int(number)


def fates(course, draw):
    """Решения по порядку отправок «Хода». Такты доставки в `sent` обязаны им отвечать."""
    found = {}
    for line in course:
        step = dict(field.split("=", 1) for field in line.split(" "))
        assert step["code"] == "OK", line
        now = int(step["tick"])
        for sent in [] if step["sent"] == "-" else step["sent"].split(","):
            loss, delay, copy, late = (next(draw) for _ in range(4))
            lost = loss % 100 < 10 and now < 400
            delay, late = delay % 20 + 1, late % 20 + 1
            second = copy % 100 < 10
            key, arrival = sent.split("@")
            want = ("lost" if lost else str(now + delay)) + (f"+{now + late}" if second else "")
            assert arrival == want, (line, sent, want)
            assert key not in found, key
            found[key] = f"decision key={key} lost={int(lost)} delay={delay} copy={late if second else '-'}"
    return [found[key] for key in sorted(found, key=order)]


def run(program, seed):
    out = subprocess.run([program, "seed", "Y1", str(seed)], capture_output=True, check=True).stdout
    trace, _, tail = out.rpartition(b"sha256=")
    total = hashlib.sha256(trace).hexdigest()
    assert tail == f"{total}\n".encode(), seed
    lines = trace.decode().split("\n")
    assert lines.pop() == "", seed
    last = lines.pop()
    split = next(n for n, line in enumerate(lines) if line.startswith("step="))
    given, course = lines[:split], lines[split:]
    assert [int(re.match(r"step=(\d+) ", line)[1]) for line in course] == list(range(1, len(course) + 1)), seed
    draw = answers(seed)
    before, after = head(seed, draw)
    decisions = fates(course, draw)
    assert given == before + decisions + after, (seed, given, before, after)
    assert last == f"verdict=passed exit=0 code=- steps={len(course)} facts=1/1", (seed, last)
    return f"seed={seed} {last} sha256={total} same=yes", len(course), len(decisions)


def main(program, output):
    first = answers(1)
    assert [next(first) for _ in range(3)] == [
        10451216379200822465, 13757245211066428519, 17911839290282890590]
    with open(output, encoding="utf-8") as file:
        report = file.read().splitlines()
    with ThreadPoolExecutor(8) as pool:
        runs = list(pool.map(lambda seed: run(program, seed), range(1, 1001)))
    assert [line for line in report if line.startswith("seed=")] == [line for line, _, _ in runs]
    steps = sum(count for _, count, _ in runs)
    assert re.search(rf"\bsteps={steps}\b", "\n".join(report[1000:])), steps
    print(f"seed 1000, шагов с code=OK {steps}, решений {sum(count for _, _, count in runs)}: вход и решения равны правилам")


main(*sys.argv[1:])
