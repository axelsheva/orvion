"""Распределение счёта, когда связи нет: python3 -I null.py [повторов]. Сверка с биномиальным, доказательства не нужны."""
import contextlib, io, pathlib, statistics, sys
from concurrent.futures import ProcessPoolExecutor
from math import comb

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import check

check.SHUFFLES = 1
TAIL = (110, 120, 130)


def one(rule):
    if rule == "одна волна":
        rule, groups = "время", [check.journal(1, 0.1, False, True) for _ in range(check.GROUPS)]
        with contextlib.redirect_stdout(io.StringIO()):
            return check.series("", rule, groups)[0]
    length = lambda: {"proof": check.rnd.randrange(88000, 95000)}
    groups = [(length(), [length() for _ in range(check.SIZE)], check.rnd.randrange(check.SIZE)) for _ in range(check.GROUPS)]
    with contextlib.redirect_stdout(io.StringIO()):
        return check.series("", rule, groups)[0]


if __name__ == "__main__":
    times = int(sys.argv[1]) if len(sys.argv) > 1 else 1000
    over = lambda n: sum(comb(1000, k) * 0.1**k * 0.9 ** (1000 - k) for k in range(n + 1, 1001))
    print("правило | повторов | среднее, ждём 100 | разброс, ждём 9,49 | больше 110, 120, 130: получено и ожидалось")
    with ProcessPoolExecutor() as pool:
        for rule in ("случайно", "первая", "длина", "одна волна"):
            got = list(pool.map(one, [rule] * times, chunksize=10))
            tail = ", ".join(f"{sum(g > n for g in got)} и {times * over(n):.1f}" for n in TAIL)
            print(f"{rule} | {times} | {statistics.mean(got):.2f} | {statistics.stdev(got):.2f} | {tail}")
