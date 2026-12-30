#!/usr/bin/env python3
"""Случайные входы: python3 fuzz.py <первая программа> <сколько> <seed>.

Входы строятся по формату, часть портится. Ответ и код выхода двух программ должны совпасть.
"""
import collections
import random
import subprocess
import sys

from t07 import answer

KEYS = [f"k{i}" for i in range(8)]
COMMITTEES = ["c1", "c2", "registry"]


def profile(r):
    big = r.random() < 0.15
    unit = 1000000 if big else r.choice([1, 1, 2, 10])
    batch = 100 if big else r.randint(1, 6)
    weight = 1000 if big else r.randint(1, 20)
    values = dict(
        unit=unit, max=999999999999999999 if r.random() < 0.85 else r.randint(100, 10**7),
        pool=10**14 if big else r.choice([0, 1000, 99999, 10**6, 10**9]),
        batch=batch, sample=min(2, batch) if big else r.randint(1, batch),
        alpha=r.choice(["7/10", "0/1", "1/1", "1/3", "5/7"]), beta=r.choice(["1/2", "0/1", "1/1", "2/3"]),
        weight=weight, minimum=weight if big else weight + r.choice([0, 0, 3, 40]), price=r.choice([0, 1, 170]),
    )
    return values


def units(r, p, size):
    picked = sorted(r.sample(range(1, p["batch"] + 1), min(size, p["batch"])))
    return ",".join(map(str, picked)) or "-"


def launch(r, p, out):
    out.append("launch")
    classes = {f"q{i}": r.choice([1, 1, 7, 10**6]) for i in range(r.randint(1, 3))}
    out += [f"class {name} {score}" for name, score in classes.items()]
    even = r.random() < 0.5
    keys = r.sample(KEYS, r.randint(0, len(KEYS)))
    samples, receipts = {}, []
    for key in keys:
        for _ in range(1 if even else r.randint(1, 4)):
            name = "q0" if even else r.choice(list(classes))
            number = r.randint(1, 4)
            sample = samples.setdefault((key, name, number), units(r, p, p["sample"]))
            bad = 0 if even or r.random() < 0.75 else r.randint(1, 2)
            receipts.append((key, name, number))
            out.append(f"receipt {key} {name} {number} {sample} {units(r, p, bad)}")
    for _ in range(r.randint(0, 6) if receipts else 0):
        key, name, number = r.choice(receipts)
        others = [k for k in KEYS if k != key]
        out.append(f"objection {r.choice(others)} {key} {name} {number} {r.randint(1, p['batch'])}")
    share = p["pool"] // max(1, len(keys))
    level = max(p["minimum"] * p["unit"], p["weight"] * p["unit"] * r.randint(1, 30))
    for key in keys:
        amount = level if even else r.choice([level, share, share + 1, p["minimum"] * p["unit"] - 1, r.randint(0, share + 1)])
        operator = f"o-{key}" if even else r.choice(["a", "b", "c", "d", "e", "f", "g"])
        out.append(f"stake {key} {min(amount, 10**17)} {operator}")
        if r.random() < 0.05:
            out.append(f"stake {key} {level} other")
    out += [f"synced {key}" for key in keys if even or r.random() < 0.85]


def years(r, p, out, launched):
    for _ in range(r.randint(0, 3)):
        start = "launch" if launched and r.random() < 0.4 else str(r.choice([0, 1, 999, 10**6, 10**14, 10**17]))
        kind = r.random()
        if kind < 0.3:
            out.append(f"years {start} {r.choice([0, 0, 1, 50, 10**12])}")
        elif kind < 0.6:
            first = r.randint(1, 7300)
            last = min(first + r.randint(0, 400), (first - 1) // 365 * 365 + 365)
            out.append(f"quota {start} {first} {last}")
        elif kind < 0.8:
            out.append(f"share {r.choice([0, 3, 300])} {r.choice([0, 6, 600])} {r.choice([0, 1, 100])}")
        else:
            total = r.randint(0, 10**6)
            out.append(f"burned {total + r.randint(0, 100)} {total}")


def state(r, p, out, launched):
    if launched and r.random() < 0.3:
        out.append("state launch")
        accrued, rest = [], True
    else:
        money = [r.choice([0, 0, 10**4, 10**6]) for _ in range(7)]  # от «свободно» до кошелька работы
        money[0] = r.choice([0, 100, 10**6])
        accrued = [(c, r.randint(0, 500), r.randint(0, 100)) for c in r.sample(COMMITTEES, r.randint(0, 3))]
        burn = r.choice([0, 0, 40, 1000])
        total = burn + sum(money) + sum(b + s for _, b, s in accrued) + (r.random() < 0.05)
        out.append("state " + " ".join(map(str, [total, burn, *money])))
    out += [f"accrued {c} {b} {s}" for c, b, s in accrued]
    pending = {c for c, b, s in accrued if b + s}
    opened = set()
    for _ in range(r.randint(0, 12)):
        kind, c = r.random(), r.choice(COMMITTEES)
        if kind < 0.3:
            base = r.randint(0, 60)
            out.append(f"charge {c} {base} {r.randint(0, 15)}")
            pending.add(c)
        elif kind < 0.45 and pending - opened - {"registry"}:
            c = r.choice(sorted(pending - opened - {"registry"}))
            out.append(f"collect {c}")
            opened.add(c)
            pending.discard(c)
        elif kind < 0.65 and opened:
            c = r.choice(sorted(opened))
            word = r.choice(["collected", "returned"])
            out.append(f"{word} {c}")
            opened.discard(c)
            if word == "returned":
                pending.add(c)
        elif kind < 0.68:
            out.append(f"{r.choice(['collect', 'collected', 'returned'])} {c}")
        elif kind < 0.75:
            out.append(f"seize {r.choice([0, 1, 500])}")
        else:
            total = r.choice([0, 1, 2, 4, 1000])
            out.append(f"close {r.choice([0, 7, 1001, 10**6])} {r.choice([0, 0, 1, 20])} {total}")
            out += [f"validator {k} {r.randint(1, 9)}" for k in r.sample(KEYS, r.choice([0, 0, 1, 3]))]
            for k in r.sample(KEYS, r.choice([0, 1, 2])):
                if total:
                    points = r.randint(1, max(1, total // 2))
                    total -= points
                    out.append(f"worker {k} {points}")
            if "registry" in pending:
                pending.discard("registry")


def spoil(r, out):
    i = r.randrange(len(out))
    kind = r.random()
    if kind < 0.15:
        del out[i]
    elif kind < 0.3:
        out.insert(i, out[r.randrange(len(out))])
    elif kind < 0.4:
        j = r.randrange(len(out))
        out[i], out[j] = out[j], out[i]
    elif kind < 0.45:
        out.insert(i, r.choice(["", "# note", "end", " ", "points a 1"]))
    elif kind < 0.5:
        out[i] += r.choice([" ", "\r", " 1", "é"])
    else:
        tokens = out[i].split(" ")
        j = r.randrange(len(tokens))
        tokens[j] = r.choice(["0", "1", "2", "101", "-", "launch", "registry", "k0", "01", "1/0", "3/2", "2,1", "1,1",
                              "999999999999999999", "1000000000000000000", "x" * 33, ""])
        out[i] = " ".join(tokens)


def build(r):
    p = profile(r)
    out = ["orvion-economy 1"] + [f"profile {name} {value}" for name, value in p.items()]
    launched = r.random() < 0.75
    if launched:
        launch(r, p, out)
    years(r, p, out, launched)
    if r.random() < 0.6:
        state(r, p, out, launched)
    for _ in range(r.choice([0, 0, 0, 1, 1, 2])):
        spoil(r, out)
    data = ("\n".join(out) + "\n").encode()
    return data[:-1] if r.random() < 0.02 else data


def main(binary, count, seed):
    r = random.Random(seed)
    seen, differ = collections.Counter(), 0
    for number in range(count):
        data = build(r)
        text, code = answer(data)
        other = subprocess.run([binary], input=data, capture_output=True, timeout=60)
        seen["принят" if code == 0 else text.split()[2]] += 1
        for line in text.splitlines() if code == 0 else []:
            seen["строка " + line.split()[0]] += 1
        if (other.stdout.decode("ascii", "replace"), other.returncode) != (text, code):
            differ += 1
            if differ <= 5:
                print(f"== различие на входе {number}\n{data.decode('latin-1')}-- первая ({other.returncode})\n"
                      f"{other.stdout.decode('latin-1')}-- вторая ({code})\n{text}")
    print(f"seed {seed}, входов {count}, различий {differ}")
    print("; ".join(f"{name} {total}" for name, total in sorted(seen.items())))
    return 1 if differ else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], int(sys.argv[2]), int(sys.argv[3])))
