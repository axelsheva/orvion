"""Замеры стенда P1 с машины 5. Список машин — файл STAND: {"1": {"ssh": имя или null, "ip": адрес}, …}. Он в Git не входит.

python3 run.py put              — разложить программы стенда, journal берут из папок $PROGRAMS/linux и $PROGRAMS/mac
python3 run.py passport         — паспорт каждой машины
python3 run.py links МЕТКА [серий] — 20 направлений напрямую, затем все машины сразу
python3 run.py faults ОТКУДА КУДА — помехи через прокси на машине ОТКУДА и контроль правила
python3 run.py disk МЕТКА [roles] — диск машин 1, 2, 4 и 5 по очереди
python3 run.py node МЕТКА H      — диск тех же машин сразу под нагрузкой узла, полный блок раз в H секунд
python3 run.py clean            — сброс всех машин
python3 run.py compare ИМЯ      — связь и диск «до» и «после» по правилу задачи, диск — прогоны node ИМЯ-before и ИМЯ-after при H = 1
"""
import concurrent.futures, json, os, pathlib, re, subprocess, sys, threading, time

HERE = pathlib.Path(__file__).resolve().parent
OUT = HERE / "out"
STAND = "/var/tmp/orvion-stand"
SERVE, PROXY, CONTROL = 47100, 47101, 47102
M = {int(n): value for n, value in json.loads(pathlib.Path(os.environ["STAND"]).read_text()).items()}
PAIRS = [(a, b) for a in M for b in M if a != b]


def on(n, command, check=True, **options):
    ssh = M[n]["ssh"]
    line = ["ssh", "-o", "ConnectTimeout=8", "-o", "ServerAliveInterval=15", ssh, command] if ssh else ["bash", "-c", command]
    result = subprocess.run(line, capture_output=True, text=True, stdin=subprocess.DEVNULL, **options)
    if check and result.returncode:
        raise SystemExit(f"машина {n}: код {result.returncode}: {result.stdout[-300:]} {result.stderr[-300:]}")
    return result.stdout


def start(n, *words):
    on(n, f"nohup python3 {STAND}/link.py {' '.join(map(str, words))} > /dev/null 2>&1 < /dev/null &")


def put():
    programs = pathlib.Path(os.environ["PROGRAMS"])
    for n in M:
        on(n, f"mkdir -p {STAND}")
        files = [*map(str, (HERE / "link.py", HERE / "disk.py", HERE / "host.py")), *map(str, (programs / ("linux" if n < 4 else "mac")).iterdir())]
        subprocess.run(["scp", "-q", *files, f"{M[n]['ssh']}:{STAND}/"] if M[n]["ssh"] else ["cp", *files, STAND], check=True)


def ask(a, b, *words, port=SERVE, host=None):
    return json.loads(on(a, f"python3 {STAND}/link.py probe {host or M[b]['ip']} {port} {' '.join(map(str, words))}"))


def middle(values):
    return sorted(values)[len(values) // 2]


def save(name, value):
    OUT.mkdir(exist_ok=True)
    (OUT / name).write_text(value if isinstance(value, str) else json.dumps(value) + "\n")


def servers():
    for n in M:
        start(n, "serve", SERVE)
    time.sleep(2)


def links(label, series=5):
    servers()
    print("начало:", time.strftime("%FT%TZ", time.gmtime()), flush=True)
    rows = []
    for at in range(1, int(series) + 1):
        for a, b in PAIRS:
            try:
                found = ask(a, b, 200, 10)
            except SystemExit as error:  # обрыв — тоже наблюдение, серию не выбрасывают
                found = {"rtt_ms": [], "mbit": 0, "error": re.sub(r"\d+\.\d+\.\d+\.\d+", "адрес", str(error))[-160:]}
            rows.append({"series": at, "from": a, "to": b, **found})
            save(f"links-{label}.json", "\n".join(map(json.dumps, rows)) + "\n")
        print(f"серия {at} закончена", time.strftime("%TZ", time.gmtime()), flush=True)
    for name, flows in (("кольцо из пяти", [(a, a % 5 + 1) for a in M]), ("все двадцать сразу", PAIRS)):
        with concurrent.futures.ThreadPoolExecutor(len(flows)) as pool:
            found = list(pool.map(lambda pair: ask(*pair, 50, 30), flows))
        save(f"together-{label}-{len(flows)}.json", [{"from": a, "to": b, **one} for (a, b), one in zip(flows, found)])
        print(f"{name}: сумма {sum(one['mbit'] for one in found):.0f} Мбит/с, меньше всех {min(one['mbit'] for one in found):.1f}; "
              f"худшая медиана обмена {max(middle(one['rtt_ms']) for one in found):.1f} мс")
    print("конец:", time.strftime("%FT%TZ", time.gmtime()))
    for n in M:
        print(f"машина {n}:", on(n, f"python3 {STAND}/host.py clean", check=False).strip())


def summary(rows, a, b):
    mine = [row for row in rows if (row["from"], row["to"]) == (a, b)]
    return [middle(row["rtt_ms"]) if row["rtt_ms"] else 1e9 for row in mine], [row["mbit"] for row in mine]


def near(before, after):
    """Правило задачи: медиана медиан не выше наибольшей прежней + 10 мс, медиана скоростей не ниже половины наименьшей прежней."""
    return middle(after[0]) <= max(before[0]) + 10 and middle(after[1]) >= min(before[1]) / 2


def faults(a, b):
    """Помехи на пути узла: прокси стоит на машине отправителя."""
    sys.path.insert(0, str(HERE))
    import link
    a, b = int(a), int(b)
    servers()
    start(a, "proxy", PROXY, M[b]["ip"], SERVE, CONTROL)
    time.sleep(1)
    order = lambda *words: json.loads(on(a, f"python3 {STAND}/link.py ctl {CONTROL} {' '.join(words)}"))

    def through(count, timeout=60, seconds=0):
        text = on(a, f"python3 {STAND}/link.py probe 127.0.0.1 {PROXY} {count} {seconds} {timeout} 2>&1", check=False)
        if "Traceback" in text:
            kind = text.strip().splitlines()[-1].split(":")[0]
            raise {"TimeoutError": TimeoutError, "socket.timeout": TimeoutError}.get(kind, ConnectionError)(kind)
        return json.loads(text)

    straight, empty = ask(a, b, 200, 30), through(200, seconds=30)
    print(f"машины {a} → {b}. напрямую: {middle(straight['rtt_ms']):.1f} мс, {straight['mbit']} Мбит/с; через прокси без помех: {middle(empty['rtt_ms']):.1f} мс, {empty['mbit']} Мбит/с")
    seen, numbers = link.faults(through, order)
    print("помехи:", ", ".join(f"{name} — {'видна' if value else 'НЕ ВИДНА'}" for name, value in seen.items()))
    print("  мс:", json.dumps(numbers, ensure_ascii=False))
    series = lambda: [(middle(one["rtt_ms"]), one["mbit"]) for one in (through(200, seconds=5) for _ in range(5))]
    before = tuple(zip(*series()))
    same = tuple(zip(*series()))
    order("set", "out", "delay=100")
    late = tuple(zip(*series()))
    order("clear")
    order("set", "both", "p=0.05", "hold=300")
    through(200)
    left = order("status")
    held = left["out"]["held"] + left["back"]["held"]
    good = all(seen.values()) and near(before, same) and not near(before, late) and held > 0
    print("правило без помех:", "близко" if near(before, same) else "НЕ БЛИЗКО", "| с забытой задержкой 100 мс:", "БЛИЗКО" if near(before, late) else "не близко", "| забытое удержание, счётчик:", held)
    print("  медианы, мс:", before[0], same[0], late[0])
    print("ВСЁ СОВПАЛО" if good else "НЕ СОВПАЛО")
    for n in M:
        print(f"машина {n}:", on(n, f"python3 {STAND}/host.py clean", check=False).strip())
    return not good


def disk(label, part="place"):
    bad = []
    for n in (1, 2, 4, 5):
        stop, loads = threading.Event(), []

        def watch():
            while not stop.wait(5):
                loads.append(f"{time.strftime('%T', time.gmtime())} {os.getloadavg()[0]:.2f}")
        if n == 5:
            print("машина 5 перед запуском, нагрузка", f"{os.getloadavg()[0]:.1f}", flush=True)
            if os.getloadavg()[0] > 6:
                raise SystemExit("нагрузка машины 5 больше 6, прогон не начат")
            threading.Thread(target=watch, daemon=True).start()
        keep = "caffeinate -ims " if n > 3 else ""
        text = on(n, f"{keep}python3 {STAND}/disk.py {part}", check=False)
        stop.set()
        save(f"disk-{label}-{n}.txt", text)
        if loads:
            save(f"disk-{label}-{n}-load.txt", "\n".join(loads) + "\n")
        save(f"disk-{label}-{n}-times.txt", on(n, f"cd {STAND}/out && for f in *.txt; do echo \"== $f\"; cat $f; done"))
        last = [line for line in text.splitlines() if line.startswith("журналов")] or ["нет итога"]
        print(f"машина {n}: {last[0]}", flush=True)
        bad += [n] if not last[0].endswith(" прошёл") or "не прошёл" in last[0] else []
        print("  ", on(n, f"python3 {STAND}/host.py clean", check=False).strip(), flush=True)
    return bool(bad)


def node(label, every):
    """Нагрузка узла на дисках четырёх машин сразу."""
    print("машина 5 перед запуском, нагрузка", f"{os.getloadavg()[0]:.1f}", flush=True)
    if os.getloadavg()[0] > 6:
        raise SystemExit("нагрузка машины 5 больше 6, прогон не начат")
    stop, loads = threading.Event(), []

    def watch():
        while not stop.wait(5):
            loads.append(f"{time.strftime('%T', time.gmtime())} {os.getloadavg()[0]:.2f}")

    def one(n):
        text = on(n, f"{'caffeinate -ims ' if n > 3 else ''}python3 {STAND}/disk.py node {every}", check=False)
        save(f"node-{label}-{every}-{n}.txt", text)
        save(f"node-{label}-{every}-{n}-times.txt", on(n, f"cd {STAND}/out && for f in node-*.txt; do echo \"== $f\"; cat $f; done"))
        return next((line for line in text.splitlines() if line.startswith("журналов")), "нет итога")
    threading.Thread(target=watch, daemon=True).start()
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        last = list(pool.map(one, (1, 2, 4, 5)))
    stop.set()
    save(f"node-{label}-{every}-5-load.txt", "\n".join(loads) + "\n")
    for n, line in zip((1, 2, 4, 5), last):
        print(f"машина {n}: {line}")
    clean()
    print("правило стенда P1, строки выше — по прежнему порогу 100 мс:", flush=True)
    return subprocess.run([sys.executable, "-B", str(HERE / "cause" / "budget.py"), label]).returncode


def compare(name):
    sys.path.insert(0, str(HERE / "cause"))
    import budget
    read = lambda label: [json.loads(line) for line in (OUT / f"links-{label}.json").read_text().splitlines()]
    before, after, good = read("before"), read("after"), True
    for a, b in PAIRS:
        was, now = summary(before, a, b), summary(after, a, b)
        right = near(was, now)
        good &= right
        print(f"{a} → {b}: обмен {middle(was[0]):.1f} ({min(was[0]):.1f}–{max(was[0]):.1f}) → {middle(now[0]):.1f} ({min(now[0]):.1f}–{max(now[0]):.1f}) мс; "
              f"скорость {middle(was[1]):.0f} ({min(was[1]):.0f}–{max(was[1]):.0f}) → {middle(now[1]):.0f} ({min(now[1]):.0f}–{max(now[1]):.0f}) Мбит/с —", "близко" if right else "НЕ БЛИЗКО")
    for n in (1, 2, 4, 5):
        runs = [OUT / f"node-{name}-{label}-1-{n}" for label in ("before", "after")]
        p50 = [float(re.search(r"^журналов .*?p50 полных ([\d.]+)", run.with_name(run.name + ".txt").read_text(), re.M)[1]) for run in runs]
        right = all(budget.judge(budget.journals(run.with_name(run.name + "-times.txt").read_text()), 1)[1] for run in runs) and (p50[1] <= 2 * p50[0] or p50[1] <= 20)
        good &= right
        print(f"диск машины {n}: p50 {p50[0]} → {p50[1]} мс —", "близко" if right else "НЕ БЛИЗКО")
    print("ВСЁ БЛИЗКО" if good else "НЕ ВСЁ БЛИЗКО")
    return not good


def passport():
    for n in M:
        save(f"passport-{n}.txt", on(n, f"python3 {STAND}/host.py passport"))


def clean():
    for n in M:
        print(f"машина {n}:", on(n, f"python3 {STAND}/host.py clean", check=False).strip())


if __name__ == "__main__":
    action = {name: globals()[name] for name in ("put", "passport", "links", "faults", "disk", "node", "clean", "compare")}.get(sys.argv[1] if len(sys.argv) > 1 else "")
    sys.exit(action(*sys.argv[2:]) if action else __doc__)
