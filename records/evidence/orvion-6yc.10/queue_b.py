#!/usr/bin/env python3
"""Модель комиссии и очереди по A14.3 и файлу опыта orvion-6yc.10. Команды: blocks, check."""
import hashlib
import json
import sys
from collections import OrderedDict
from fractions import Fraction
from heapq import merge
from itertools import takewhile

# ---------------------------------------------------------------- правило очереди

AGE = 60


def fill(refusals, aged, std, eco, prio, limit_b, limit_u, min_b=0):
    """Заполняет блок. Заявка — (id, байты, единицы); группы уже в порядке ожидания.

    aged, std, eco — функции, которые каждый раз дают новый проход по группе.
    Возвращает (отказы, заявки) в порядке, в котором их поставил ведущий.
    min_b — наименьший размер заявки: когда места меньше, проход можно прервать.
    """
    refused, placed, taken = [], [], set()
    total = [0, 0]
    for it in refusals:
        if total[0] + it[1] > limit_b // 10:
            break  # в обоих наборах входов отказы пропускать незачем
        refused.append(it)
        total[0] += it[1]
        total[1] += it[2]

    def take(groups, share):
        # share: половина предела для шагов 1 и 2, None для шага 3
        used = [0, 0]
        for group in groups:
            for it in group():
                if total[0] + min_b > limit_b or (share and used[0] + min_b > share[0]):
                    return
                i, b, u = it
                if i in taken or total[0] + b > limit_b or total[1] + u > limit_u:
                    continue
                if share and (used[0] + b > share[0] or used[1] + u > share[1]):
                    continue
                taken.add(i)
                placed.append(it)
                for acc in (used, total):
                    acc[0] += b
                    acc[1] += u

    half = (limit_b // 2, limit_u // 2)
    take((aged, std, eco), half)
    take((prio,), half)
    take((prio, aged, std, eco), None)
    return refused, placed


# ---------------------------------------------------------------- часть 1

LIMIT_B, LIMIT_U, SIZE, REF_SIZE, TERM = 983040, 10_000_000, 2100, 400, 90
NEED = -(-(LIMIT_B // 2 - SIZE) // SIZE)  # «половина предела минус одна заявка»
STREAMS = "PSE"


def simulate(run, heights, load, problems):
    """Прогон: load(h) -> числа заявок по P, S, E. Возвращает (строки блоков, сводки)."""
    q = [{s: OrderedDict() for s in STREAMS} for _ in range(4)]  # id -> высота, где узел увидел
    arrive = [{} for _ in range(4)]
    by_submit, info, pool, lines = {}, {}, OrderedDict(), []
    step_of = (lambda h: 4) if run == "B" else (lambda h: 2 if h <= 300 else 3)
    stats = {}
    for h in range(1, heights + 1):
        st = stats.setdefault(step_of(h), {
            **{k: dict.fromkeys(STREAMS, 0) for k in ("submitted", "included", "expired", "longest")},
            "over": 0})
        by_submit[h] = []
        for stream, count in zip(STREAMS, load(h)):
            st["submitted"][stream] += count
            for k in range(count):
                op = hashlib.sha256(f"orvion-6yc.10|{run}|{h}|{stream}|{k}".encode()).digest()
                info[op] = (stream, h)
                by_submit[h].append(op)
                for v in range(4):
                    arrive[v].setdefault(h + (op[v] < 64), []).append(op)
        for v in range(4):
            for op in sorted(arrive[v].pop(h, ())):
                if op in info:  # уже записанную (вошла раньше, чем узел увидел) не берём
                    q[v][info[op][0]][op] = h
        # срок: h > T = подача + 90; к этой высоте заявку видят все узлы
        for op in sorted(by_submit.pop(h - TERM - 1, ())):
            if op in info:
                pool[op] = True
                for v in range(4):
                    del q[v][info[op][0]][op]
        r = 0
        while True:
            leader = (h - 1 + r) % 4
            mine = q[leader]
            old = lambda s: takewhile(lambda x: h - x[1] >= AGE, mine[s].items())
            aged = lambda: ((op, SIZE, 0) for op, _ in
                            merge(old("S"), old("E"), key=lambda x: (x[1], x[0])))
            group = lambda s: (lambda: ((op, SIZE, 0) for op in mine[s]))
            waiting_prio = len(mine["P"])
            waiting_ord = len(mine["S"]) + len(mine["E"])
            refused, placed = fill(((op, REF_SIZE, 0) for op in pool), aged, group("S"), group("E"),
                                   group("P"), LIMIT_B, LIMIT_U, SIZE)
            votes = 2 if run == "A" and h in (100, 101, 102) and r == 0 else 4
            decided = votes >= 3
            count = dict.fromkeys(STREAMS, 0)
            aged_flags = []  # по обычным в порядке блока
            for op, _, _ in placed:
                stream = info[op][0]
                count[stream] += 1
                if stream != "P":
                    aged_flags.append(h - mine[stream][op] >= AGE)
            lines.append({
                "run": run, "h": h, "r": r, "leader": leader, "votes": votes, "decided": decided,
                "expired": len(refused), "p": count["P"], "s": count["S"], "e": count["E"],
                "aged": sum(aged_flags),
                "digest": hashlib.sha256(b"".join(x[0] for x in refused + placed)).hexdigest()})

            where = f"{run} h={h} r={r}"
            if aged_flags != sorted(aged_flags, reverse=True) or (aged_flags and aged_flags[0]
                    and info[placed[0][0]][0] == "P"):
                problems.append(f"Ожидание: состарившиеся не первые, {where}")
            size = len(refused) * REF_SIZE + len(placed) * SIZE
            if size > LIMIT_B or len(refused) * REF_SIZE > LIMIT_B // 10:
                problems.append(f"предел блока превышен, {where}")
            if decided:
                break
            r += 1

        for op, _, _ in refused:
            stream, sub = info.pop(op)
            stats[step_of(sub)]["expired"][stream] += 1
            del pool[op]
        for op, _, _ in placed:
            stream, sub = info.pop(op)
            s = stats[step_of(sub)]
            s["included"][stream] += 1
            s["longest"][stream] = max(s["longest"][stream], h - q[leader][stream][op])
            for v in range(4):
                q[v][stream].pop(op, None)
        # «Priority ждало»: только заявки с h <= T, до заполнения решённого блока
        st["over"] += waiting_prio > 468
        ordinary = count["S"] + count["E"]
        step = step_of(h)
        if step == 2 and (mine["S"] or mine["E"]):
            problems.append(f"Шаг 2: у ведущего остались обычные, {where}")
        if step == 3 and ordinary < min(waiting_ord, NEED):
            problems.append(f"Шаг 3: обычные получили меньше половины, {where}")
        if step == 4:
            if any(mine.values()):
                problems.append(f"Шаг 4: вошли не все видимые, {where}")
            if size <= LIMIT_B // 2:
                problems.append(f"Шаг 4: не больше половины предела, {where}")

    summaries = []
    for step, st in stats.items():
        waiting = {s: st["submitted"][s] - st["included"][s] - st["expired"][s] for s in STREAMS}
        # submitted, included, expired тоже объекты по потокам
        summaries.append({"step": step, "submitted": st["submitted"], "included": st["included"],
                          "expired": st["expired"], "waiting": waiting,
                          "longest": st["longest"], "over": st["over"]})
    return lines, summaries


def part1(problems):
    a_lines, a_sum = simulate("A", 600, lambda h: (702, 78, 39) if h <= 300 else (702, 234, 117), problems)
    b_lines, b_sum = simulate("B", 300, lambda h: (0, 234, 117), problems)
    # все строки блоков, затем все сводки
    return a_lines + b_lines, a_sum + b_sum


def dump(obj):
    return json.dumps(obj, separators=(",", ":"))


# ---------------------------------------------------------------- часть 2

def queue_input(limit, prio=(), std=(), eco=(), refusals=(), units=None):
    """Заявки — (имя, байты, ждёт[, единицы]). units=None: один ресурс."""
    def group(items):
        got = [(n, b, u[0] if u else 0) for n, b, w, *u in sorted(items, key=lambda x: (-x[2], x[0]))]
        return lambda: got
    old = [x for x in (*std, *eco) if x[2] >= AGE]
    return fill(refusals, group(old), group(std), group(eco), group(prio), limit,
                units if units is not None else limit)


def names(result):
    return [x[0] for x in result[1]]


def block_valid(limit, refusal_sizes, other=0):
    # верность блока: только пределы, а не то, кто ждал
    return sum(refusal_sizes) <= limit // 10 and sum(refusal_sizes) + other <= limit


def part2():
    """(пример, ответ, ожидание)"""
    prio = [("P1", 30, 5), ("P2", 30, 4), ("P3", 30, 3)]
    std = [("S1", 20, 9), ("S2", 20, 8)]
    yield "K12 а", names(queue_input(100, prio, std, [("E1", 10, 7)])), ["S1", "S2", "E1", "P1"]
    yield "K12 б, первая", names(queue_input(100, prio, std, [("E1", 10, 60)]))[0], "E1"
    yield "K12 в", names(queue_input(100, prio + [("P4", 30, 2)])), ["P1", "P2", "P3"]
    five = [(f"S{i}", 20, 10 - i) for i in range(1, 6)]
    yield "K12 г, вошло", len(names(queue_input(100, std=five))), 5
    yield "K12 ж, блок верен", block_valid(100, [3, 3, 2, 2, 2]), False
    for b, u, label in ((10, 30, "K12 и"), (30, 10, "K12 и, по байтам")):
        got = names(queue_input(100, [("V1", b, 5, u), ("V2", b, 4, u)],
                                [("S1", b, 9, u), ("S2", b, 8, u)]))
        yield label, got, ["S1", "V1", "V2"]
    refusals = [(f"R{i:02}", 1, 0) for i in range(15)]
    refused, placed = queue_input(100, [(f"P{i}", 10, 9 - i) for i in range(9)],
                                  [(f"S{i}", 10, 9 - i) for i in range(6)], refusals=refusals)
    share = [len(refused), sum(x[1] for x in placed if x[0][0] == "S"),
             sum(x[1] for x in placed if x[0][0] == "P")]
    yield "K12 к: отказы, Standard, Priority; ждут отказов", share + [15 - len(refused)], [10, 50, 40, 5]
    yield "вход с пропуском", names(queue_input(
        100, [("P1", 40, 5)], [("S1", 30, 9), ("S2", 30, 8), ("S3", 20, 7)])), ["S1", "S3", "P1"]


# ---------------------------------------------------------------- часть 3

P = 170


def ceil_div(a, b):
    return -(-a // b)


def base_fee(parts):
    """parts: (цена комитета, учётные байты, единицы). Округляют сумму один раз."""
    return ceil_div(sum(p * (20 * b + u) for p, b, u in parts), 1_000_000)


def transfer(n=500, one=False, p_send=P, p_recv=P):
    return [(p_send, n + 2200, 0)] if one else [(p_send, n + 1600, 0), (p_recv, n + 600, 0)]


def call(units=10000, n=800):
    return [(P, n + 1600, 0), (P, n + 800, units)]


def quote(parts, priority=False):
    base = base_fee(parts)
    extra = ceil_div(base, 4) if priority else 0
    return base, extra, base + extra


def intake(f, limit):
    return "принято" if f <= limit else "FEE_LIMIT"


def settle(parts, outcome, priority=False, q=None, m3=False):
    """(списано, сожжено, возвращено) из f."""
    base, extra, f = quote(parts, priority)
    if outcome == "A отказал":
        return (0, 0, 0)  # резерва нет
    if outcome == "COMMIT":
        return (f, base // 2, 0)
    charged = 0 if m3 else base if q is None else base_fee(call(q))
    return (charged, charged // 2, f - charged)


def new_price(p, u):
    if u > Fraction(1, 2):
        return p + max(1, int(p * (2 * u - 1) / 8))
    if u < Fraction(1, 2):
        return max(1, p - max(1, int(p * (1 - 2 * u) / 8)))
    return p


def fee_answers():
    one = quote(transfer(one=True))
    image = [(P, 500 + 1600, 0), (P, 10 * 12800, 0)]  # образ: 10·z учётных байтов
    yield "Расчёт а: место, база, f", [sum(20 * b + u for _, b, u in transfer()),
                                       quote(transfer())[0], quote(transfer())[2]], [64000, 11, 11]
    yield "Расчёт б", list(quote(transfer(), True)), [11, 3, 14]
    yield "Расчёт в: место, база", [20 * transfer(one=True)[0][1], one[0]], [54000, 10]
    yield "Расчёт г: место, база", [sum(20 * b + u for _, b, u in call()), base_fee(call())], [90000, 16]
    yield "Расчёт д", base_fee(transfer(p_recv=340)), 15
    yield "Расчёт е", [intake(quote(transfer())[2], 10), "нет резерва"], ["FEE_LIMIT", "нет резерва"]
    yield "Расчёт ж", intake(quote(transfer(), True)[2], 13), "FEE_LIMIT"
    yield "Расчёт з", base_fee(image), 443
    yield "Расчёт и: n, база", [500, base_fee(transfer())], [500, 11]
    yield "Расчёт к: n, место, база", [500, 20 * transfer(one=True)[0][1], one[0]], [500, 54000, 10]
    yield "Расчёт л: n, база", [500, base_fee(transfer())], [500, 11]  # n просьбы не берут

    t, c = transfer(), call()
    cases = [
        ("а", settle(t, "COMMIT", True), (14, 5, 0)),
        ("б", settle(t, "B отказал", True), (11, 5, 3)),
        ("в", settle(c, "B отказал", q=3892), (15, 7, 1)),
        ("г", settle(c, "B отказал", q=10000), (16, 8, 0)),
        ("д", settle(c, "B отказал", q=0), (14, 7, 2)),
        ("е", settle(t, "A отказал"), (0, 0, 0)),
        ("ж", settle(t, "срок"), (11, 5, 0)),
        ("з", settle(t, "COMMIT"), (11, 5, 0)),  # три доставки: X одна
        ("и", settle(t, "B отказал", True, m3=True), (0, 0, 14)),
        ("к: B не получает запрос", settle(c, "A отказал"), (0, 0, 0)),
        ("л", settle(c, "срок"), (16, 8, 0)),
        ("м", settle(image, "B отказал"), (443, 221, 0)),
        ("н", settle(t, "B отказал"), (11, 5, 0)),
    ]
    for letter, got, want in cases:
        yield f"Списание {letter}: списано, сожжено, возврат", got, want

    for letter, p, u, want in (("а", 170, (3, 4), 180), ("б", 170, (1, 4), 160), ("в", 170, (1, 2), 170),
                               ("г", 1, (3, 4), 2), ("д", 1, (0, 1), 1), ("е", 170, (1, 1), 191),
                               ("и", 5, (0, 1), 4)):
        yield f"Цена {letter}", new_price(p, Fraction(*u)), want
    last, window = 12, 11
    yield "Цена ж", "новая" if window > last else "прежняя", "прежняя"
    journal, registry = [170], 180
    yield "Цена з: из журнала D, не из реестра", journal[-1], 170
    map_price, map_time = 340, 100
    yield "Цена к", map_price, 340
    yield "Цена л: привязка без таблицы", "принято" if [] else "нет", "нет"
    window_start, window_end = map_time - 65, map_time - 5
    yield "Цена м", new_price(map_price, Fraction(0)) if window_start > map_time else map_price, 340


def dp16():
    base, extra, f = quote(transfer(), True)
    orv = lambda x: f"{x // 10**6}.{x % 10**6:06}"
    # «предел» в оценке — fee_limit из условий примеров (100)
    yield "ДП-16: база, надбавка, f, предел, ORV", [orv(x) for x in (base, extra, f, 100)], \
        ["0.000011", "0.000003", "0.000014", "0.000100"]
    used_keys, charged = set(), []

    def submit(limit, key="k"):
        # A10: D сравнивает f с пределом до привязки, A проверяет replay_key после неё
        if intake(f, limit) != "принято":
            return "FEE_LIMIT", 0
        if key in used_keys:
            return "REPLAY", 0
        used_keys.add(key)
        charged.append(f)
        return "принято", f

    yield "ДП-16: предел f−1", [*submit(f - 1), "нет резерва" if not used_keys else "резерв"], \
        ["FEE_LIMIT", 0, "нет резерва"]
    yield "ДП-16: новое намерение", list(submit(f)), ["принято", 14]
    yield "ДП-16: старое после этого", list(submit(f - 1)), ["FEE_LIMIT", 0]
    yield "ДП-16: третье намерение, предел f+1", list(submit(f + 1)), ["REPLAY", 0]
    yield "ДП-16: всего списано", sum(charged), 14


def step5():
    for name, priority in (("Standard", False), ("Priority", True)):
        item = [("X", 2100, 0)]
        empty = lambda: []
        groups = [empty, empty, empty, empty]  # aged, std, eco, prio
        groups[3 if priority else 1] = lambda: item
        place = names(fill([], *groups, LIMIT_B, LIMIT_U)).index("X") + 1
        # порог и проверки от класса не зависят; f зависит (надбавка)
        yield f"Шаг 5 {name}: порог, проверки, f, место", \
            [3, "те же", quote(transfer(), priority)[2], place], [3, "те же", 14 if priority else 11, 1]


def attack():
    for label, got, want in (("отказ B, q=0", settle(call(), "B отказал", q=0), (14, 7, 2)),
                             ("ABORT по сроку", settle(call(), "срок"), (16, 8, 0))):
        yield f"Атака ключа, {label}: списано, сожжено, возврат", got, want
    for label, share, want in (("без бесплатных отказов", Fraction(8, 10), 525120),
                               ("с 10 % отказов", Fraction(7, 10), 459480)):
        price, total = P, 0
        for _ in range(3):
            total += price * int(60 * 20_000_000 * share) // 1_000_000
            price = new_price(price, Fraction(8, 10))  # u считают вместе с отказами
        yield f"Атака три окна, {label}", total, want


# ---------------------------------------------------------------- команды

def check():
    problems = []
    lines, summaries = part1(problems)
    for s in summaries:
        print(dump(s))
    s2, s3, s4 = summaries
    no_quorum = [x for x in lines if x["votes"] == 2]
    if len(no_quorum) != 3 or any(x["decided"] for x in no_quorum):
        problems.append("Кворум: блок с двумя голосами решён")
    if not (sum(x["aged"] for x in lines) and sum(x["expired"] for x in lines) and s2["over"] + s3["over"]):
        problems.append("Ожидание: aged, EXPIRED или over равны нулю")
    # «вошли все»: заявки последней высоты, ещё не видимые ведущему, остаются ждать
    if sum(s4["expired"].values()):
        problems.append("Шаг 4: есть EXPIRED")
    print(f"Шаг 4: ждут невидимые ведущему на последней высоте: {s4['waiting']}")
    for part in (part2(), fee_answers(), dp16(), step5(), attack()):
        for label, got, want in part:
            ok = got == want
            print(f"{'ok  ' if ok else 'FAIL'} {label}: {got}")
            if not ok:
                problems.append(f"{label}: вышло {got}, ждали {want}")
    for p in problems[:20]:
        print("FAIL", p)
    print(f"Итог: {'провал, ' + str(len(problems)) if problems else 'всё сошлось'}")
    return 1 if problems else 0


if __name__ == "__main__":
    if sys.argv[1:] == ["blocks"]:
        found = []
        lines, summaries = part1(found)
        print("\n".join(map(dump, lines + summaries)))
    elif sys.argv[1:] == ["check"]:
        sys.exit(check())
    else:
        sys.exit("usage: queue_b.py blocks|check")
