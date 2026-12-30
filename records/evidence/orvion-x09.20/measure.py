"""Замер двух источников времени на машине валидатора, orvion-x09.20. Только стандартный Python 3.9+, без root, часы не меняет.

measure.py run <файл> <начало, секунды UTC> [точек=144]  — опросы, строка JSON на опрос
measure.py check <файл> [точек=144]                      — пересчёт по сырым строкам, код 0 только при «пройдено»
measure.py test                                          — самопроверка пересчёта
"""
import json, os, platform, re, shutil, subprocess, sys, time

SOURCES = ("ptbtime1.ptb.de", "nts.netnod.se")
STEP, TRIES, WINDOW = 600, 5, 120  # с между точками, попыток на точку, с на начало последней попытки
LATE = 5  # с: точка, начатая позже, пропущена
MS = 10**6  # нс
LIMIT, BLUR = 100 * MS, 10 * MS  # как LIMIT и BLUR пакета time
SPAN, PASS, FAIL = 36, 44.4, 55.6  # окно ухода в точках, пределы ухода в мс за 10 мин
JUMP = 50 * MS
LINUX = platform.system() == "Linux"
COUNT = time.CLOCK_MONOTONIC_RAW
# Сон — рост разности первого и второго, как в crates/time/src/machine.rs. Номер 7 — CLOCK_BOOTTIME.
SLEEP = (7, time.CLOCK_MONOTONIC) if LINUX else (COUNT, time.CLOCK_UPTIME_RAW)


def read():
    """Счётчик, сон и системные часы, нс: самое тесное из трёх чтений."""
    slept = []
    for _ in range(3):
        awake = time.clock_gettime_ns(SLEEP[1])
        slept.append(max(0, time.clock_gettime_ns(SLEEP[0]) - awake))
    pairs = []
    for _ in range(3):
        count = time.clock_gettime_ns(COUNT)
        system = time.time_ns()
        pairs.append((time.clock_gettime_ns(COUNT) - count, count, system))
    _, count, system = min(pairs)
    return {"count": count, "slept": min(slept), "system": system}


def client():
    return shutil.which("chronyd") or next(p for p in ("/usr/sbin/chronyd", "/opt/homebrew/sbin/chronyd") if os.path.exists(p))


def poll(program, server):
    """Та же команда, что в пакете time."""
    before = read()
    try:
        done = subprocess.run([program, "-Q", "-t", "10", f"server {server} iburst nts maxsamples 1", "maxdistance 0.09"],
                              capture_output=True, text=True, timeout=30)
        code, text = done.returncode, done.stderr
    except subprocess.TimeoutExpired:
        code, text = None, "нет ответа 30 с"
    return {"before": before, "after": read(), "code": code, "stderr": text}


def run(name, start, points):
    program = client()
    with open(name, "x") as out:
        def write(row):
            out.write(json.dumps(row, ensure_ascii=False) + "\n")
            out.flush()
            os.fsync(out.fileno())
        version = subprocess.run([program, "--version"], capture_output=True, text=True).stdout.strip()
        write({"start": start, "points": points, "chronyd": version, "system": f"{platform.system()} {platform.release()} {platform.machine()}"})
        for k in range(points):
            due = start + k * STEP
            time.sleep(max(0, due - time.time()))
            for attempt in range(TRIES):
                if time.time() > due + WINDOW:
                    break
                rows = [dict(poll(program, server), k=k, attempt=attempt, source=server) for server in SOURCES]
                for row in rows:
                    write(row)
                if all(zero(row) is not None for row in rows):
                    break
        write({"end": time.time()})


def zero(row):
    """Нуль счётчика по источнику, нс. None — источник не ответил, правила те же, что в пакете time."""
    found = re.search(r"System clock wrong by (\S+) seconds \(ignored\)", row["stderr"])
    before, after = row["before"], row["after"]
    shift = abs((after["system"] - before["system"]) - (after["count"] - before["count"]))
    if row["code"] != 0 or not found or shift > BLUR or after["slept"] > before["slept"] + BLUR:
        return None
    return after["system"] + round(float(found[1]) * 1e9) - after["count"]


def check(rows, points):
    """Итог и строки отчёта по сырым строкам."""
    start = rows[0]["start"]
    polls = [row for row in rows if "source" in row]
    unsure, bad, spreads, chosen = [], [], [], {}
    if not polls:
        return "не подтверждено", ["опросов нет"]
    slept = max(r["after"]["slept"] for r in polls) - min(r["before"]["slept"] for r in polls)
    if slept > BLUR:
        unsure.append(f"устройство спало {slept / 1e9:.1f} с")
    counts = [c for r in polls for c in (r["before"]["count"], r["after"]["count"])]
    if counts != sorted(counts):
        unsure.append("счётчик пошёл назад: машину перезапускали")
    for k in range(points):
        here = [r for r in polls if r["k"] == k]
        if not here or abs(here[0]["before"]["system"] / 1e9 - start - k * STEP) > LATE:
            unsure.append(f"точка {k} пропущена")
            continue
        for attempt in sorted({r["attempt"] for r in here}):
            pair = {r["source"]: r for r in here if r["attempt"] == attempt}
            zeros = [zero(pair[s]) if s in pair else None for s in SOURCES]
            if None not in zeros:
                chosen[k] = [(z, pair[s]["after"]["count"]) for z, s in zip(zeros, SOURCES)]
                spreads.append((abs(zeros[0] - zeros[1]), k))
                break
        else:
            unsure.append(f"точка {k}: нет ответа обоих источников")
    text = []
    if spreads:
        worst, at = max(spreads)
        text.append(f"точек {len(spreads)} из {points}, наибольшее расхождение {worst / MS:.3f} мс в точке {at}")
        bad += [f"точка {k}: расхождение {s / MS:.1f} мс" for s, k in spreads if s > LIMIT]
    for n, source in enumerate(SOURCES):
        mine = [r for r in polls if r["source"] == source]
        failed = sum(zero(r) is None for r in mine)
        good = [r["after"]["count"] for r in mine if zero(r) is not None]
        gap = max((b - a for a, b in zip(good, good[1:])), default=0) / 1e9
        drift = [(abs(chosen[k + SPAN][n][0] - chosen[k][n][0]) / (chosen[k + SPAN][n][1] - chosen[k][n][1]) * STEP * 1e3, k)
                 for k in chosen if k + SPAN in chosen]
        text.append(f"{source}: отказов {failed} из {len(mine)}, без ответа не дольше {gap:.0f} с"
                    + (f", уход счётчика до {max(drift)[0]:.3f} мс за 10 мин, окон {len(drift)}" if drift else ", ухода не посчитать"))
        if points > SPAN and len(drift) < points - SPAN:
            unsure.append(f"{source}: окон ухода {len(drift)} из {points - SPAN}")
        if drift and max(drift)[0] > FAIL:
            bad.append(f"{source}: уход {max(drift)[0]:.1f} мс")
        elif drift and max(drift)[0] > PASS:
            unsure.append(f"{source}: уход {max(drift)[0]:.1f} мс в пределах ошибки")
    for k in chosen:
        if k + 1 in chosen and all(abs(b[0] - a[0]) > JUMP for a, b in zip(chosen[k], chosen[k + 1])):
            unsure.append(f"точки {k} и {k + 1}: скачок у обоих источников")
    return ("сбой" if bad else "не подтверждено" if unsure else "пройдено"), text + bad + unsure


def test():
    def made(points=144, drift=0.0, change=lambda rows: None):
        """Счётчик ушёл на drift мс за 10 мин, системные часы верны до 3 мс."""
        rows = [{"start": 1000, "points": points}]
        for k in range(points):
            for n, source in enumerate(SOURCES):
                true = (1000 + k * STEP + 8 * n) * 10**9
                def at(t):
                    return {"count": t - 500 * 10**9 - round((t - 1000 * 10**9) / (STEP * 10**9) * drift * MS), "slept": 0, "system": t + 3 * MS}
                rows.append({"k": k, "attempt": 0, "source": source, "before": at(true), "after": at(true + 7 * 10**9), "code": 0,
                             "stderr": f"System clock wrong by {-0.003 + 0.001 * n:.6f} seconds (ignored)\n"})
        change(rows)
        return check(rows, points)

    def edit(k, n, **values):
        return lambda rows: rows[1 + 2 * k + n].update(values)

    def wrong(k, ms):
        return edit(k, 1, stderr=f"System clock wrong by {ms / 1e3:.6f} seconds (ignored)")

    def drop(rows):
        del rows[21:23]

    def again(rows):
        """Netnod не ответил, вторая попытка дала ответ обоих."""
        first = rows[11:13]
        rows[13:13] = [dict(r, attempt=1) for r in first]
        rows[12] = dict(rows[12], code=1, stderr="No suitable source")
        for r in rows[13:15]:
            for side in ("before", "after"):
                r[side] = {n: v + 20 * 10**9 * (n != "slept") for n, v in r[side].items()}

    def jump(rows):
        for r in rows[1 + 2 * 70:]:
            for side in ("before", "after"):
                r[side] = dict(r[side], count=r[side]["count"] - 60 * MS)

    def slept(rows):
        for r in rows[101:]:
            for side in ("before", "after"):
                r[side] = dict(r[side], slept=10**9)

    cases = [("ровно", {}, "пройдено"), ("повтор после отказа", {"change": again}, "пройдено"),
             ("расхождение 99 мс", {"change": wrong(5, 96)}, "пройдено"), ("расхождение 101 мс", {"change": wrong(5, 98.1)}, "сбой"),
             ("уход 40 мс", {"drift": 40}, "пройдено"), ("уход 50 мс", {"drift": 50}, "не подтверждено"),
             ("уход -60 мс", {"drift": -60}, "сбой"), ("нет точки", {"change": drop}, "не подтверждено"),
             ("нет ответа", {"change": edit(9, 0, code=1)}, "не подтверждено"), ("скачок 60 мс", {"change": jump}, "не подтверждено"),
             ("сон", {"change": slept}, "не подтверждено")]
    wrongs = 0
    for title, arguments, expected in cases:
        got, text = made(**arguments)
        wrongs += got != expected
        print("совпало" if got == expected else "РАСХОЖДЕНИЕ", title, "->", got, "" if got == expected else text)
    print("ВСЁ СОВПАЛО" if not wrongs else f"расхождений {wrongs}")
    return wrongs


if __name__ == "__main__":
    if sys.argv[1] == "test":
        sys.exit(bool(test()))
    size = int(sys.argv[4 if sys.argv[1] == "run" else 3]) if len(sys.argv) > (4 if sys.argv[1] == "run" else 3) else 144
    if sys.argv[1] == "run":
        run(sys.argv[2], int(sys.argv[3]), size)
    else:
        with open(sys.argv[2]) as file:
            verdict, lines = check([json.loads(line) for line in file], size)
        print(verdict.upper(), *lines, sep="\n  ")
        sys.exit(verdict != "пройдено")
