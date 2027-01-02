"""Проверка правил назначения на перекос до кода (orvion-x09.61, R-0).

Сравнивает порядок кандидатов: равные шансы на ключ (`key`, предложение критика) и билеты по весу
(`ticket`). Плюс три правила Auto и замену убранного пределом. Это модель, а не реализация: байты
под хешем здесь свои. Запуск: python3 records/evidence/orvion-x09.61/skew.py (seed постоянный).
"""

import hashlib

RUNS = 1000
GRID_RUNS = 200  # Сетки с четырьмя комитетами: сотни убранных за прогон, расстановка каждый раз заново.
SEATS = 16


def draw(run, *parts):
    return hashlib.sha256(repr((20270101, run) + parts).encode()).digest()


def order(run, cands, ticket):
    """cands: (ключ, оператор, вес)."""
    best = lambda c: min(draw(run, c[0], i) for i in range(c[2] if ticket else 1))
    return sorted(cands, key=best)


# Куда Auto ставит кандидата: из комитетов со свободным местом.
AUTO = {
    "первый": lambda members: 0,
    "по числу": len,
    "по весу": lambda members: (sum(w for _, _, w in members), len(members)),
}


def place(queue, committees, auto, strict):
    out = [[] for _ in range(committees)]
    for c in queue:
        free = [i for i in range(committees) if len(out[i]) < SEATS]
        # Нарушитель `a` в режиме Strict идёт только в первый комитет, иначе ждёт.
        if strict and c[1][0] == "a":
            free = [i for i in free if i == 0]
        if free:
            out[min(free, key=lambda i: AUTO[auto](out[i]))].append(c)
    return out


def violator(members, light):
    """Последний по порядку кандидат оператора с наибольшей суммой выше 1/5; `light` — самый лёгкий в комитете."""
    total = sum(w for _, _, w in members)
    by = {}
    for _, op, w in members:
        by[op] = by.get(op, 0) + w
    top = max(by.values(), default=0)
    if top * 5 <= total:
        return None
    if light:
        return min(reversed(members), key=lambda c: c[2])
    return [c for c in members if by[c[1]] == top][-1]


def assign(queue, committees, auto, refill, light, strict):
    queue, out = list(queue), None
    while True:
        if out is None or refill:
            out = place(queue, committees, auto, strict)
        for members in out:
            bad = violator(members, light)
            if bad:
                queue.remove(bad)
                members.remove(bad)
                break
        else:
            return None if any(len(m) < 4 for m in out) else out


def measure(cands, committees=1, ticket=False, auto="по весу", refill=True, light=False, runs=RUNS, strict=False):
    frozen = 0
    share = {}
    for run in range(runs):
        out = assign(order(run, cands, ticket), committees, auto, refill, light, strict)
        if out is None:
            frozen += 1
            continue
        total = sum(w for m in out for _, _, w in m)
        for m in out:
            for _, op, w in m:
                share[op[0]] = share.get(op[0], 0) + w / total
    done = runs - frozen
    return frozen / runs, {k: v / done for k, v in share.items()} if done else {}


def keys(kind, operators, count, weight):
    return [(f"{kind}{o}-{k}", f"{kind}{o}", weight) for o in range(operators) for k in range(count)]


RULES = [
    ("критик: ключ, без замены", dict(ticket=False, refill=False)),
    ("ключ, с заменой", dict(ticket=False)),
    ("ключ, убирают самого лёгкого", dict(ticket=False, light=True)),
    ("билеты, с заменой", dict(ticket=True)),
]


def table(title, cases, **extra):
    print(f"\n== {title}")
    for label, cands in cases:
        total = sum(c[2] for c in cands)
        cheat = sum(c[2] for c in cands if c[0][0] == "a")
        for name, rule in RULES:
            frozen, share = measure(cands, **rule, **extra)
            got = " ".join(f"{k}={v:.1%}" for k, v in sorted(share.items()))
            print(f"{label} (залог a {cheat / total:.1%}) | {name} | прежний состав {frozen:.1%} | доли веса {got or '-'}")


table(
    "1. Опыт критика: 20 честных h по 1 ключу веса 1, у нарушителя a ключи веса 1",
    [(f"a={n}", keys("h", 20, 1, 1) + keys("a", 1, n, 1)) for n in (10, 60, 100)],
)
table(
    "2. Дешёвые ключи: 20 честных веса 100, у нарушителя a ключи веса 1",
    [(f"a={n}", keys("h", 20, 1, 100) + keys("a", 1, n, 1)) for n in (20, 60, 100)],
)
MIXED = keys("h", 10, 1, 100) + keys("m", 10, 1, 20) + keys("s", 20, 1, 5)
# Залог нарушителя один и тот же, 300 единиц веса, меняется только число ключей.
table(
    "3. Один залог нарушителя, разное деление: h 10×100, m 10×20, s 20×5",
    [(f"{n}×{300 // n}", MIXED + keys("a", 1, n, 300 // n)) for n in (1, 3, 15, 60, 300)],
)

table(
    "3а. Один крупный ключ: 20 честных веса 10 и один ключ веса 1000",
    [("1×1000", keys("h", 20, 1, 10) + keys("a", 1, 1, 1000))],
)


def grid(title, cases):
    """Четыре комитета, билеты: доля «прежнего состава» по правилу Auto."""
    print(f"\n== {title}")
    for label, cands in cases:
        total = sum(c[2] for c in cands)
        cheat = sum(c[2] for c in cands if c[0][0] == "a")
        got = " | ".join(f"{a} {measure(cands, committees=4, ticket=True, auto=a, runs=GRID_RUNS)[0]:.1%}" for a in AUTO)
        print(f"{label} (залог a {cheat / total:.2%}) | {got}")


grid(
    "4. Четыре комитета по 16 мест: 20 честных веса 100, у нарушителя a ключи веса 1",
    [(f"a={n}", keys("h", 20, 1, 100) + keys("a", 1, n, 1)) for n in (0, 5, 20, 100)],
)
grid("5. Четыре комитета, 40 честных: равные веса 10", [("h 40×10", keys("h", 40, 1, 10))])
LINEAR = [(f"h{i}-0", f"h{i}", 10 * (i + 1)) for i in range(40)]
grid(
    "6. Четыре комитета, 40 честных с весами 10, 20, …, 400; нарушитель a — ключи веса 1",
    [(f"a={n}", LINEAR + keys("a", 1, n, 1)) for n in (0, 100, 410)],
)
grid(
    "7. Предел правила по весу: h честных веса 100, у нарушителя 15 % их веса ключами веса 1",
    [(f"h={h}", keys("h", h, 1, 100) + keys("a", 1, 15 * h, 1)) for h in (20, 24, 40)],
)

print("\n== 8. Четыре комитета, Auto по весу: режим ключей нарушителя")
for label, cands in [
    ("h 20×100, a 300×1", keys("h", 20, 1, 100) + keys("a", 1, 300, 1)),
    ("h 24×100, a 100×3", keys("h", 24, 1, 100) + keys("a", 1, 100, 3)),
    ("h 10…400, a 200×6", LINEAR + keys("a", 1, 200, 6)),
]:
    total = sum(c[2] for c in cands)
    cheat = sum(c[2] for c in cands if c[0][0] == "a")
    got = " | ".join(
        f"{name} {measure(cands, committees=4, ticket=True, runs=GRID_RUNS, strict=strict)[0]:.1%}"
        for name, strict in (("Auto", False), ("Strict в один комитет", True))
    )
    print(f"{label} (залог a {cheat / total:.2%}) | {got}")
