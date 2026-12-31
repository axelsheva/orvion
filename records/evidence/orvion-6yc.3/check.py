"""Проверяющий опыта ДП-12: строит пары, спрашивает наблюдателя, считает верные догадки.

python3 -I check.py <программа lengths> [процессов]   основной опыт, сеть не нужна
python3 -I check.py --faults                          намеренные ошибки, без доказательств

Пары живут только в памяти этого процесса. В вывод идут суммарные числа. Числа и правила — experiment.md.
"""
import json, math, pathlib, random, statistics, subprocess, sys
from concurrent.futures import ThreadPoolExecutor

HERE = pathlib.Path(__file__).resolve().parent
GROUPS, SIZE, LIMIT, LOST, MOST_LOST = 1000, 10, 130, 0.01, 0.05
PLANTED, SHUFFLES = 1 / 9, 1000
VALIDATORS, FULL, CLOCK, SPREAD = 4, 9, 0.25, 0.5
DELAYS, RATES = (0.02, 0.1, 0.3), (0.1, 1, 8)
LEVEL, THRESHOLD = 1000, 0.05 / 14
rnd = random.SystemRandom()
# Что наблюдателю показывать можно. Другое поле — ошибка опыта.
SEEN = {"sent", "delay", "entry", "packet", "proof"}
SHOWN = {"block", "rank", "count", "entry", "packet", "proof"}


def tls(size):
    """Байты записей TLS 1.3: заголовок 5, тип 1 и метка 16 на каждые 16 384 байта. Конверт A11 не посчитан."""
    return size + 22 * math.ceil(size / 16384)


def observe(tasks):
    text = "\n".join(json.dumps(t) for t in tasks)
    run = subprocess.run([sys.executable, "-I", HERE / "observer.py"], input=text, capture_output=True, text=True, check=True)
    return [int(line) for line in run.stdout.split()]


def conclusion(right, missing):
    if missing > MOST_LOST * GROUPS:
        return "вывода нет: пропусков больше 5 %"
    return "связь различима" if right > LIMIT else "этим правилом не найдена"


def series(name, rule, groups, lost=LOST):
    """groups: (увиденное, кандидаты, номер верного). Возвращает число верных догадок и вывод."""
    tasks, truth = [], []
    for seen, candidates, right in groups:
        assert rule == "ответ" or set(seen) <= SEEN, "в наблюдении лишнее поле"
        assert all(set(c) <= SHOWN for c in candidates), "у кандидата лишнее поле"
        order = rnd.sample(range(SIZE), SIZE)
        truth.append(order.index(right))
        if rule == "ответ":
            seen = {"answer": truth[-1]}
        missing = rnd.random() < lost
        tasks.append({"rule": rule, "seen": None if missing else seen, "candidates": [candidates[i] for i in order]})
    guesses = observe(tasks)
    assert len(guesses) == len(truth) == GROUPS, "знаменатель не 1 000"
    right = sum(g == t for g, t in zip(guesses, truth))
    # Контрольная доля: метки внутри группы переставлены случайно. Около 100 у любого наблюдателя: ошибок она не ловит.
    control = sorted(sum(g == rnd.randrange(SIZE) for g in guesses) for _ in range(SHUFFLES))
    missing = sum(t["seen"] is None for t in tasks)
    verdict = conclusion(right, missing)
    print(f"{name} | {right} | {round(statistics.mean(control))}, до {control[-1]} | {missing} | {verdict}", flush=True)
    return right, verdict


def leader_of(block):
    return block % VALIDATORS


def journal(rate, delay, to_all, together=False, by_id=False):
    """Одна независимая группа: 10 соседних операций журнала и канал клиента одной из них.

    by_id — другое чтение очереди A14: ждали одинаковое число высот, значит порядок по op_id, то есть случайный."""
    link = lambda: delay * rnd.uniform(1 - SPREAD, 1 + SPREAD)
    span = 40 / rate
    if together:
        moments = [span / 2] * SIZE
    else:
        moments, now = [], 0.0
        while (now := now + rnd.expovariate(rate)) < span:
            moments.append(now)
    ops = []
    for sent in moments:
        entry = rnd.randrange(VALIDATORS)
        if to_all:
            arrive = [sent + link() for _ in range(VALIDATORS)]
        else:
            first = sent + link()
            arrive = [first + (0 if v == entry else link()) for v in range(VALIDATORS)]
        ops.append({"sent": sent, "entry": entry, "arrive": arrive, "tie": rnd.random()})
    written, waiting, block = [], ops[:], 0
    while waiting:
        block += 1
        leader = leader_of(block)
        ready = [o for o in waiting if o["arrive"][leader] < block]
        wait = (lambda o: (int(o["arrive"][leader]), o["tie"])) if by_id else lambda o: o["arrive"][leader]
        ready.sort(key=lambda o: o["tie"] if together else wait(o))
        for rank, o in enumerate(ready[:FULL + together]):
            o.update(block=block, rank=rank, count=len(ready[:FULL + together]))
            written.append(o)
        waiting = [o for o in waiting if "block" not in o]
    if len(written) < 3 * SIZE and not together:
        return journal(rate, delay, to_all, by_id=by_id)
    # Цель — из середины, её место среди десяти случайно.
    target = rnd.randrange(SIZE, len(written) - SIZE) if not together else rnd.randrange(SIZE)
    start = target - rnd.randrange(SIZE) if not together else 0
    group = written[start:start + SIZE]
    mean = delay if to_all else delay * (1 + (VALIDATORS - 1) / VALIDATORS)
    seen = {"sent": group[target - start]["sent"] + rnd.uniform(-CLOCK, CLOCK), "delay": mean}
    if not to_all:
        seen["entry"] = group[target - start]["entry"]
    shown = [{k: o[k] for k in ("block", "rank", "count") + (() if to_all else ("entry",))} for o in group]
    return seen, shown, target - start


# Задания с одним верным ответом у каждого правила: увиденное, кандидаты, ответ.
EXACT = [
    ("время", {"sent": 5.0, "delay": 1.5}, [{"block": b, "rank": 0, "count": 1} for b in (5, 6, 7, 8)], 2),
    ("время", {"sent": 5.0, "delay": 1.5}, [{"block": 7, "rank": k, "count": 5} for k in range(5)], 2),
    ("путь", {"entry": 2}, [{"entry": e} for e in (0, 1, 3, 2)], 3),
    ("размер", {"packet": 90001}, [{"packet": n} for n in (90000, 90001, 90002)], 1),
    ("длина", {"proof": 90000}, [{"proof": n} for n in (80000, 95000, 89000, 90900)], 3),
    ("вместе", {"sent": 5.0, "delay": 1.5, "entry": 1, "packet": 9},
     [{"block": b, "rank": 0, "count": 1, "entry": e, "packet": p} for b, e, p in ((7, 0, 9), (7, 1, 8), (9, 1, 9), (3, 1, 9))], 2),
]


def self_check(lengths):
    print("== Самопроверка модели и счёта")
    answers = observe([{"rule": rule, "seen": seen, "candidates": c} for rule, seen, c, _ in EXACT])
    wave = [journal(1, 0.1, False, True) for _ in range(GROUPS)]
    late = [seen["sent"] - 20 for seen, _, _ in wave]
    flat = lengths[0] * 100
    results = {
        "задания с одним ответом": answers == [right for *_, right in EXACT],
        "пределы": [conclusion(130, 50), conclusion(131, 50), conclusion(1000, 51)]
        == ["этим правилом не найдена", "связь различима", "вывода нет: пропусков больше 5 %"],
        "ошибка часов": 0.2 < max(late) <= CLOCK and -CLOCK <= min(late) < -0.2,
        "ведущий меняется": len({leader_of(b) for b in range(VALIDATORS)}) == VALIDATORS,
        "сдвиг длины": compare("сдвиг длины на 900", flat, [n + 900 for n in flat]) == "различие есть",
        "сдвига нет": compare("сдвига нет", flat, flat) == "различие не найдено",
    }
    groups = [({"proof": g[-1]}, [{"proof": n} for n in g[:SIZE]], rnd.randrange(SIZE)) for g in lengths]
    count = lambda name, *rest, **more: series(name, *rest, **more)[0]
    # Длина, которую задаёт владелец: проверяет, что новая операция взята у верного владельца.
    fake = owners(lambda lines: [(88000 + int(line.split()[-1]) % 7000, 0) for line in lines])
    # Доля пути: верный и ещё Bin(9, 1/4) кандидатов с тем же входом, около 375 с пропусками. Допуск — 4 разброса.
    results |= {
        "случайная догадка": count("случайная догадка", "случайно", groups) <= LIMIT,
        "всегда первая": count("всегда первая", "первая", groups) <= LIMIT,
        "знающий ответ": count("знающий ответ", "ответ", groups, lost=0) == GROUPS,
        "всё пропущено": count("всё пропущено", "ответ", groups, lost=1) <= LIMIT,
        "вписанная связь": count("вписанная связь", "длина", planted(groups)) > LIMIT,
        "длина от владельца": count("длина от владельца", "длина", by_owner(fake)) >= 900,
        "размер": count("размер, все разные", "размер", [({"packet": c[r]["proof"]}, [{"packet": x["proof"]} for x in c], r) for _, c, r in groups]) >= 900,
        "путь": 314 <= count("путь", "путь", [journal(1, 0.1, False) for _ in range(GROUPS)]) <= 436,
        "редкие операции": count("редкие операции, время", "время", [journal(0.02, 0.1, False) for _ in range(GROUPS)]) >= 900,
        "одна волна": count("одна волна, порядок случаен", "время", wave) <= LIMIT,
    }
    bad = [name for name, good in results.items() if not good]
    if bad:
        raise SystemExit(f"самопроверка не сошлась: {bad}")
    print(f"сошлось проверок: {len(results)}")


def planted(groups):
    """В одной группе из девяти длина новой операции равна прежней длине того же владельца."""
    return [({"proof": c[r]["proof"]} if rnd.random() < PLANTED else s, c, r) for s, c, r in groups]


def worker(program, lines):
    run = subprocess.run([program], input="\n".join(lines) + "\n", capture_output=True, text=True, check=True)
    return [tuple(map(int, line.split())) for line in run.stdout.splitlines()]


def prove(program, lines, workers):
    parts = [lines[i::workers] for i in range(workers)]
    with ThreadPoolExecutor(workers) as pool:
        done = list(pool.map(lambda p: worker(program, p), parts))
    out = [None] * len(lines)
    for i, part in enumerate(done):
        out[i::workers] = part
    return out


def owner():
    return rnd.getrandbits(63)


def distance(a, b):
    """Наибольшая разница накопленных долей."""
    steps = {}
    for n in a:
        steps[n] = steps.get(n, 0) + 1 / len(a)
    for n in b:
        steps[n] = steps.get(n, 0) - 1 / len(b)
    total = worst = 0
    for n in sorted(steps):
        total += steps[n]
        worst = max(worst, abs(total))
    return worst


def compare(name, a, b):
    gap = statistics.mean(b) - statistics.mean(a)
    error = 1.96 * math.sqrt(statistics.variance(a) / len(a) + statistics.variance(b) / len(b))
    both, mean_hits, shape_hits, rounds = a + b, 0, 0, 5000
    shape = distance(a, b)
    for _ in range(rounds):
        random.shuffle(both)
        x, y = both[:len(a)], both[len(a):]
        mean_hits += abs(sum(y) / len(y) - sum(x) / len(x)) >= abs(gap)
        shape_hits += distance(x, y) >= shape
    p, q = (mean_hits + 1) / (rounds + 1), (shape_hits + 1) / (rounds + 1)
    verdict = "различие есть" if min(p, q) < THRESHOLD else "различие не найдено"
    print(f"{name} | {len(a)} и {len(b)} | {gap:+.0f} ± {error:.0f} | {p:.4f} | {q:.4f} | {verdict}", flush=True)
    return verdict


def owners(make):
    """Группы вопроса о владельце: 10 прежних операций и новая у одного из десяти. make — строки в пары длин."""
    profiles = [(1 + i % 2, 10 ** (2 + 2 * (i // 2))) for i in range(SIZE)]
    lines = []
    for _ in range(GROUPS):
        keys = [owner() for _ in range(SIZE)]
        target = rnd.randrange(SIZE)
        for i in [*range(SIZE), target]:
            lines.append(f"transfer {profiles[i][0]} {profiles[i][1]} 0 {keys[i]}")
        lines.append(target)
    made = iter(make([x for x in lines if isinstance(x, str)]))
    groups = []
    for target in (x for x in lines if isinstance(x, int)):
        group = [next(made) for _ in range(SIZE + 1)]
        groups.append((group, target))
    return groups


def by_owner(groups):
    return [({"proof": g[SIZE][0]}, [{"proof": p} for p, _ in g[:SIZE]], t) for g, t in groups]


def main(program, workers):
    groups = owners(lambda lines: prove(program, lines, workers))
    self_check([[p for p, _ in g] for g, _ in groups])

    print("== Серии: верных из 1 000 | контроль | пропусков | вывод")
    series("длина доказательства и владелец", "длина", by_owner(groups))
    sizes = [[tls(p + o) for p, o in g[:SIZE]] for g, _ in groups]
    for name, pad in (("размер пакета", None), ("размер пакета, дополнение", 1)):
        shown = [[pad or n for n in s] for s in sizes]
        places = [rnd.randrange(SIZE) for _ in shown]
        series(name, "размер", [({"packet": s[r]}, [{"packet": n} for n in s], r) for s, r in zip(shown, places)])
    for to_all in (False, True):
        way = "всем" if to_all else "одному"
        for delay in DELAYS:
            for rate in RATES:
                flow = [journal(rate, delay, to_all) for _ in range(GROUPS)]
                title = f"подача {way}, {round(delay * 1000)} мс, {rate} в секунду"
                series(f"время | {title}", "время", flow)
                if not to_all:
                    series(f"путь | {title}", "путь", flow)
                    series(f"вместе, дополнение | {title}", "вместе", flow)
                full = [({**s, "packet": z[r]}, [{**c, "packet": n} for c, n in zip(cs, z)], r)
                        for (s, cs, r), z in zip(flow, sizes)]
                series(f"вместе | {title}", "вместе", full)
    for rate in RATES:
        series(f"время, порядок по op_id | подача одному, 100 мс, {rate} в секунду", "время",
               [journal(rate, 0.1, False, by_id=True) for _ in range(GROUPS)])
    everything = [p for g, _ in groups for p, _ in g]
    print(f"длин доказательства: {len(set(everything))} разных на {len(everything)}, от {min(everything)} до {max(everything)}")
    del groups

    print("== Признаки длины: число | разница средних, байт, 95 % | p средних | p распределений | вывод")
    one, two = owner(), owner()
    levels = {
        "основа": f"transfer 1 1000000 0 {one}",
        "другой владелец": f"transfer 1 1000000 0 {two}",
        "два входа": f"transfer 2 1000000 0 {one}",
        "большая сумма": f"transfer 1 1000000000000000 0 {one}",
        "место 1 000": f"transfer 1 1000000 1000 {one}",
        "ввод": f"deposit 1 1000000 0 {one}",
        "вывод": f"withdraw 1 1000000 0 {one}",
        "вызов": f"call 1 1000000 0 {one}",
    }
    made = prove(program, [line for line in levels.values() for _ in range(LEVEL)], workers)
    data = {name: made[i * LEVEL:(i + 1) * LEVEL] for i, name in enumerate(levels)}
    base = [p for p, _ in data["основа"]]
    for name in list(levels)[1:]:
        compare(name, base, [p for p, _ in data[name]])
    print("== Байты: вид | доказательство, от и до | остальные поля | записи TLS, наибольшие")
    for name in ("основа", "ввод", "вывод", "вызов"):
        proofs, other = [p for p, _ in data[name]], data[name][0][1]
        print(f"{name.replace('основа', 'перевод')} | {min(proofs)}–{max(proofs)} | {other} | {tls(max(proofs) + other)}")


def faults():
    """Каждую ошибку опыта обязан поймать счёт или контроль."""
    global rnd
    clean = lambda: [[rnd.randrange(88000, 95000) for _ in range(SIZE + 1)] for _ in range(GROUPS)]
    self_check(clean())
    groups = [({"proof": g[-1]}, [{"proof": n} for n in g[:SIZE]], rnd.randrange(SIZE)) for g in clean()]

    def caught(what, call):
        try:
            call()
        except (AssertionError, SystemExit) as error:
            print(f"поймано: {what}: {error}")
        else:
            raise SystemExit(f"не поймано: {what}")

    caught("пара видна наблюдателю", lambda: series("—", "длина", [({**s, "answer": r}, c, r) for s, c, r in groups]))
    caught("метка у кандидата", lambda: series("—", "длина", [(s, [{**x, "mine": i == r} for i, x in enumerate(c)], r) for s, c, r in groups]))
    caught("пропуски убраны из знаменателя", lambda: series("—", "длина", groups[:990]))

    class Still(random.SystemRandom):
        """Кандидатов не перемешали."""
        def sample(self, population, k):
            return list(population)

    first = [(s, c, 0) for s, c, _ in groups]
    kept, rnd = rnd, Still()
    right, _ = series("цель всегда первая и не перемешана", "первая", first)
    rnd = kept
    if right <= LIMIT:
        raise SystemExit("не поймано: цель всегда первая")
    print("поймано: цель всегда первая: контроль «всегда первая» больше 130")
    if series("та же цель после перемешивания", "первая", first)[0] > LIMIT:
        raise SystemExit("перемешивание не помогло")
    if not series("пропусков 10 %", "длина", groups, lost=0.10)[1].startswith("вывода нет"):
        raise SystemExit("не поймано: пропусков 10 %")
    print("поймано: пропусков 10 %: вывода нет")
    print("ВСЕ ОШИБКИ ПОЙМАНЫ")


if __name__ == "__main__":
    if sys.argv[1:] == ["--faults"]:
        faults()
    else:
        main(sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 4)
