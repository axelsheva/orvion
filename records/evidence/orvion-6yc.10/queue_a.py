"""Комиссия и очередь по experiment.md. Автор A.

python3 queue_a.py blocks [--bug ИМЯ]   часть 1: строки блоков и сводки
python3 queue_a.py check [--bug ИМЯ]    части 1–3 с проверками, код 1 при провале
"""
import heapq
import json
import sys
from fractions import Fraction
from hashlib import sha256

LIMIT, UNITS, SIZE, REFUSAL = 983040, 10_000_000, 2100, 400
FREE, OLD, TTL, SEED = LIMIT // 10, 60, 90, "orvion-6yc.10"
BUG = sys.argv[sys.argv.index("--bug") + 1] if "--bug" in sys.argv else ""
QUORUM = 2 if BUG == "two-votes" else 3


# --- очередь A14 ---
def fill(prio, std, eco, old, limits, used=(0, 0)):
    """Состав блока. Списки уже в порядке ожидания, заявка — (имя, байты, единицы).

    used — место, занятое отказами: вычитают из общего предела, но не из половин.
    """
    total, taken, out = list(used), set(), []

    def take(group, cap, spent):
        for x in group:
            if x[0] in taken:
                continue
            if all(spent[i] + x[1 + i] <= cap[i] and total[i] + x[1 + i] <= limits[i] for i in (0, 1)):
                for i in (0, 1):
                    total[i] += x[1 + i]
                    if spent is not total:
                        spent[i] += x[1 + i]
                taken.add(x[0])
                out.append(x[0])
            elif BUG == "stop":
                return
            # shortcut: все заявки прогона одного размера, дальше ни одна не войдёт
            elif len(group) > 1000:
                return

    half = [Fraction(v, 2) for v in limits]
    plain = [old, std, eco]
    if BUG == "priority-all":
        take(prio, limits, total)
    spent = [0, 0]
    for g in plain:
        take(g, half, spent)
    take(prio, half, [0, 0])
    if BUG != "no-share":
        for g in [prio] + plain:
            take(g, limits, total)
    return out


# --- прогон ---
class Node:
    """Очередь одного узла: три списка и отказы, каждый по порядку ожидания."""

    def __init__(self):
        self.q = {"P": [], "S": [], "E": []}  # (высота, op_id, T)

    def clean(self, done, h):
        for k, items in self.q.items():
            self.q[k] = [x for x in items if x[1] not in done]


def simulate(run, steps):
    nodes, done, info = [Node() for _ in range(4)], set(), {}
    waiting = {}  # высота, на которой узел увидит заявку -> [(узел, поток, запись)]
    rows, first = [], steps[0][1]
    stat = {s[0]: {"submitted": dict(P=0, S=0, E=0), "included": dict(P=0, S=0, E=0),
                   "expired": dict(P=0, S=0, E=0), "waiting": dict(P=0, S=0, E=0),
                   "longest": dict(P=0, S=0, E=0), "over": 0} for s in steps}
    for step, lo, hi, demand in steps:
        for h in range(lo, hi + 1):
            for stream, count in demand.items():
                stat[step]["submitted"][stream] += count
                for k in range(count):
                    op = sha256(f"{SEED}|{run}|{h}|{stream}|{k}".encode()).digest()
                    info[op] = (step, stream, h)
                    for v in range(4):
                        d = 1 if op[v] < 64 else 0
                        waiting.setdefault(h + d, []).append((v, stream, (h + d, op, h + TTL)))
            for v, stream, item in sorted(waiting.pop(h, []), key=lambda x: x[2]):
                nodes[v].q[stream].append(item)
            r = 0
            while True:
                leader = (h - 1 + r) % 4
                q = nodes[leader].q
                late = heapq.nsmallest(FREE // REFUSAL, (
                    (info[x[1]][2], x[1]) for k in "PSE" for x in q[k] if x[2] < h and x[1] not in done))
                live = {k: [x for x in q[k] if x[2] >= h and x[1] not in done] for k in "PSE"}
                old = sorted(x for k in "SE" for x in live[k] if h - x[0] >= OLD)
                mark = {x[1] for x in old}
                seen = {x[1]: x[0] for k in "PSE" for x in live[k]}
                row = lambda items: [(x[1], SIZE, 0) for x in items]
                block = fill(row(live["P"]), row(x for x in live["S"] if x[1] not in mark),
                             row(x for x in live["E"] if x[1] not in mark), row(old),
                             (LIMIT, UNITS), (len(late) * REFUSAL, 0))
                votes = 2 if run == "A" and 100 <= h <= 102 and r == 0 else 4
                ok = votes >= QUORUM
                kinds = [info[op][1] for op in block]
                rows.append({"run": run, "h": h, "r": r, "leader": leader, "votes": votes, "decided": ok,
                             "expired": len(late), "p": kinds.count("P"), "s": kinds.count("S"),
                             "e": kinds.count("E"), "aged": sum(op in mark for op in block),
                             "digest": sha256(b"".join([op for _, op in late] + block)).hexdigest()})
                rows[-1]["_wait"] = len(live["S"]) + len(live["E"])
                rows[-1]["_step"] = step
                rows[-1]["_order"] = [op in mark for op in block if info[op][1] != "P"]
                if ok:
                    break
                r += 1
            if len(live["P"]) > LIMIT // SIZE:
                stat[step]["over"] += 1
            for _, op in late:
                stat[info[op][0]]["expired"][info[op][1]] += 1
            for op in block:
                s, k, _ = info[op]
                stat[s]["included"][k] += 1
                stat[s]["longest"][k] = max(stat[s]["longest"][k], h - seen[op])
            done.update(block)
            done.update(op for _, op in late)
            if h % 4 == 0:  # чистить каждую высоту незачем: записанные и так пропускают
                for n in nodes:
                    n.clean(done, h)
    for op, (s, k, _) in info.items():
        if op not in done:
            stat[s]["waiting"][k] += 1
    return rows, [{"step": s, **stat[s]} for s in stat]


def runs():
    a = simulate("A", [(2, 1, 300, dict(P=702, S=78, E=39)), (3, 301, 600, dict(P=702, S=234, E=117))])
    b = simulate("B", [(4, 1, 300, dict(P=0, S=234, E=117))])
    return a, b


def dump(obj):
    print(json.dumps({k: v for k, v in obj.items() if k[0] != "_"}, ensure_ascii=False, separators=(",", ":")))


# --- комиссия A14 ---
def ceil(a, b):
    return -(-a // b)


def base(places):
    return ceil(sum(p * m for p, m in places), 1_000_000)


def place(n, extra, units=0):
    return 20 * (n + extra) + units


def fee(b, prio=False):
    return b + (ceil(b, 4) if prio else 0)


def price(p, u):
    if u > Fraction(1, 2):
        return p + max(1, int(p * (2 * u - 1) / 8))
    if u < Fraction(1, 2):
        return max(1, p - max(1, int(p * (1 - 2 * u) / 8)))
    return p


def orv(x):
    return f"{x // 10**6}.{x % 10**6:06d}"


# --- проверки ---
FAILED = []


def check(name, got, want):
    good = got == want
    print(("верно  " if good else "ПРОВАЛ ") + f"{name}: {got}" + ("" if good else f", нужно {want}"))
    if not good:
        FAILED.append(name)


def small(prio="", std="", eco="", size=None, limits=(100, 100)):
    def parse(text):
        rows = [x.split(":") for x in text.split()]
        return [(n, *(size or (int(m), 0)), int(w)) for n, m, w in rows]
    p, s, e = (sorted(parse(t), key=lambda x: -x[3]) for t in (prio, std, eco))
    old = sorted((x for x in s + e if x[3] >= OLD), key=lambda x: -x[3])
    cut = lambda g: [x[:3] for x in g if x not in old]
    return " ".join(fill(cut(p), cut(s), cut(e), [x[:3] for x in old], limits))


def part2():
    abc = dict(prio="P1:30:5 P2:30:4 P3:30:3", std="S1:20:9 S2:20:8")
    check("K12 а", small(**abc, eco="E1:10:7"), "S1 S2 E1 P1")
    check("K12 б, первая", small(**abc, eco="E1:10:60").split()[0], "E1")
    check("K12 в", small(prio=abc["prio"] + " P4:30:2"), "P1 P2 P3")
    check("K12 г", len(small(std="S1:20:9 S2:20:8 S3:20:7 S4:20:6 S5:20:5").split()), 5)
    check("K12 ж", "верен" if LIMIT * 12 // 100 <= FREE else "неверен", "неверен")
    for size in ((10, 30), (30, 10)):
        check(f"K12 и, {size}", small(prio="V1:0:5 V2:0:4", std="S1:0:9 S2:0:8", size=size), "S1 V1 V2")
    p = [(f"P{i}", 10, 0) for i in range(9)]
    s = [(f"S{i}", 10, 0) for i in range(6)]
    got = fill(p, s, [], [], (100, 100), (min(15, 10), 0))
    check("K12 к", (min(15, 10), 10 * sum(x[0] == "S" for x in got), 10 * sum(x[0] == "P" for x in got)), (10, 50, 40))
    check("вход с пропуском", small(prio="P1:40:5", std="S1:30:9 S2:30:8 S3:20:7"), "S1 S3 P1")


def part3():
    P = 170
    pay = [(P, place(500, 1600)), (P, place(500, 600))]
    own = [(P, place(500, 2200))]
    call = lambda q: [(P, place(800, 1600)), (P, place(800, 800, q))]
    image = [(P, place(500, 1600)), (P, 20 * 10 * 12800)]
    limit = lambda f, cap: "FEE_LIMIT" if f > cap else "принято"
    check("Расчёт а", (sum(m for _, m in pay), base(pay), fee(base(pay))), (64000, 11, 11))
    check("Расчёт б", (base(pay), fee(base(pay), True)), (11, 14))
    check("Расчёт в", (own[0][1], base(own)), (54000, 10))
    check("Расчёт г", (sum(m for _, m in call(10000)), base(call(10000))), (90000, 16))
    check("Расчёт д", base([(170, pay[0][1]), (340, pay[1][1])]), 15)
    check("Расчёт е", limit(fee(base(pay)), 10), "FEE_LIMIT")
    check("Расчёт ж", limit(fee(base(pay), True), 13), "FEE_LIMIT")
    check("Расчёт з", (base(image), limit(base(image), 1000)), (443, "принято"))
    check("Расчёт и, л", base(pay), 11)
    check("Расчёт к", (own[0][1], base(own)), (54000, 10))

    def charge(f, x, extra=0):
        """Списано, сожжено, возвращено. extra — надбавка, которую берут только при COMMIT."""
        return x + extra, x // 2, f - x - extra
    b, f, c = base(pay), fee(base(pay), True), base(call(10000))
    for name, got, want in (
            ("а", charge(f, b, f - b), (14, 5, 0)), ("б", charge(f, b), (11, 5, 3)),
            ("в", charge(c, base(call(3892))), (15, 7, 1)), ("г", charge(c, c), (16, 8, 0)),
            ("д", charge(c, base(call(0))), (14, 7, 2)), ("е", charge(0, 0), (0, 0, 0)),
            ("ж", charge(b, b), (11, 5, 0)), ("з", charge(b, b), (11, 5, 0)), ("и", charge(f, 0), (0, 0, 14)),
            ("к", charge(0, 0), (0, 0, 0)), ("л", charge(c, c), (16, 8, 0)),
            ("м", charge(base(image), base(image)), (443, 221, 0)), ("н", charge(b, b), (11, 5, 0))):
        check("Списание " + name, got, want)
    for name, p, u, want in (("а", 170, "3/4", 180), ("б", 170, "1/4", 160), ("в", 170, "1/2", 170),
                             ("г", 1, "3/4", 2), ("д", 1, "0", 1), ("е", 170, "1", 191), ("и", 5, "0", 4)):
        check("Цена " + name, price(p, Fraction(u)), want)

    print("\nДП-16. Перевод Priority: база", orv(b), "надбавка", orv(f - b), "всего", orv(f), "ORV")
    book = {}  # replay_key -> списано

    def submit(cap, key="r1"):
        if f > cap:  # D проверяет предел до привязки, A — ключ после неё
            return "FEE_LIMIT", 0
        if key in book:
            return "REPLAY", 0
        book[key] = f
        return "COMMIT", f
    check("ДП-16, предел " + orv(f - 1), submit(f - 1), ("FEE_LIMIT", 0))
    check("ДП-16, резерва нет", book, {})
    check("ДП-16, новое намерение, предел " + orv(f), submit(f), ("COMMIT", 14))
    check("ДП-16, старое намерение после него", submit(f - 1), ("FEE_LIMIT", 0))
    check("ДП-16, третье намерение, предел " + orv(f + 1), submit(f + 1), ("REPLAY", 0))
    check("ДП-16, списано всего", sum(book.values()), 14)
    check("Шаг 5: Standard и Priority, пустой блок", (small(std="X:1:0"), small(prio="X:1:0"), b, f), ("X", "X", 11, 14))

    print("\nЦены атаки")
    check("Занять ключ: отказ с q = 0", base(call(0)), 14)
    check("Занять ключ: ABORT по сроку", base(call(10000)), 16)
    for name, part, want in (("без бесплатных отказов", 80, 525120), ("с ними", 70, 459480)):
        p, total, path = 170, 0, []
        for _ in range(3):
            total += p * 20_000_000 * 60 * part // 100 // 1_000_000
            path.append(p)
            p = price(p, Fraction(4, 5))
        check(f"Три окна {name}, цены {path}, {orv(total)} ORV", total, want)


def part1():
    (rows, stats), (rows_b, stats_b) = runs()
    half = LIMIT // 2 // SIZE
    ok2 = ok3 = okq = okold = True
    for x in rows:
        plain = x["s"] + x["e"]
        okold &= x["_order"] == sorted(x["_order"], reverse=True) or x["aged"] == plain
        okq &= x["decided"] == (x["votes"] >= 3)
        if x["decided"] and x["_step"] == 2:
            ok2 &= plain == x["_wait"]
        if x["decided"] and x["_step"] == 3:
            ok3 &= plain >= min(half - 1, x["_wait"])
    s2, s3, s4 = stats[0], stats[1], stats_b[0]
    check("Шаг 2, обычные вошли все", ok2, True)
    check("Шаг 3, обычным не меньше половины", ok3, True)
    lag = 4 * 351 // 4  # заявки последней высоты, которых ведущий ещё не видел
    left = sum(s4["waiting"].values())
    late = [x for x in rows_b if x["s"] + x["e"] != x["_wait"]]
    check("Шаг 4, вошли все, кого видел ведущий", (len(late), left < lag), (0, True))
    check("Шаг 4, больше половины предела", all(x["s"] + x["e"] > half for x in rows_b[1:]), True)
    check("Состарившиеся идут первыми", okold, True)
    aged = sum(x["aged"] for x in rows if x["decided"])
    expired = sum(sum(s["expired"].values()) for s in stats)
    check("Состарившихся, EXPIRED и over больше нуля", (aged > 0, expired > 0, s2["over"] + s3["over"] > 0), (True,) * 3)
    check("Кворум: два голоса не решают", okq, True)
    print(f"состарившихся вошло {aged}, EXPIRED {expired}, высот с Priority выше предела {s2['over'] + s3['over']}")
    for s in stats + stats_b:
        dump(s)


if __name__ == "__main__":
    if sys.argv[1] == "blocks":
        for rows, stats in runs():
            for obj in rows + stats:
                dump(obj)
    else:
        part2()
        part3()
        print("\nПрогон T14")
        part1()
        print("\nПРОВАЛ: " + ", ".join(FAILED) if FAILED else "\nПРОЙДЕНО")
        sys.exit(bool(FAILED))
