"""Связь стенда P1: пробная программа и TCP-прокси помех. Прав администратора не нужно, Python 3.9 и новее.

python3 link.py serve ПОРТ                       — отвечать на пробы
python3 link.py probe АДРЕС ПОРТ [обменов] [секунд] — время обменов по 1 КиБ и скорость передачи, ответ в JSON
python3 link.py proxy ПОРТ АДРЕС ПОРТ УПРАВЛЕНИЕ [seed] — прокси. УПРАВЛЕНИЕ — порт на 127.0.0.1
python3 link.py ctl УПРАВЛЕНИЕ КОМАНДА…           — команда прокси, ответ в JSON
python3 link.py selftest                         — каждая помеха и намеренные ошибки на этой машине

Команды: `set СТОРОНА delay=МС p=ДОЛЯ hold=МС silent=0|1` (СТОРОНА: out — к цели, back — обратно, both), `cut` — разорвать
соединения и не принимать новых, `join` — принимать снова, `clear` — снять всё и обнулить счётчики, `status`, `quit`.
Прокси не теряет байты: потерянный пакет TCP повторил бы сам, а выброшенный кусок сломал бы шифрованный сеанс.
Поэтому «потеря» здесь — удержание куска с вероятностью p на hold миллисекунд.
"""
import asyncio, concurrent.futures, json, os, random, socket, subprocess, sys, time

CHUNK, WINDOW = 65536, 256  # в очереди одной стороны не больше 16 МиБ
BLOCK = 1024
MSS = int(os.environ.get("MSS", 0))  # наибольший сегмент TCP пробы, 0 — выбирает система


# --- Пробная программа

def exact(conn, size):
    data = b""
    while len(data) < size:
        piece = conn.recv(size - len(data))
        if not piece:
            raise ConnectionError("соединение закрыто")
        data += piece
    return data


def answer(conn):
    """E — вернуть каждый блок. D — принять поток до конца и назвать, сколько байтов и за сколько секунд."""
    with conn:
        conn.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        conn.settimeout(120)
        try:
            kind = exact(conn, 1)
            if kind == b"E":
                while True:
                    conn.sendall(exact(conn, BLOCK))
            total, start = 0, time.monotonic()
            while piece := conn.recv(1 << 20):
                total += len(piece)
            conn.sendall(json.dumps([total, time.monotonic() - start]).encode())
        except OSError:
            pass


def serve(port):
    import threading
    server = socket.create_server(("", port))
    while True:
        conn, _ = server.accept()
        threading.Thread(target=answer, args=(conn,), daemon=True).start()


def dial(host, port, kind, timeout):
    conn = socket.socket()
    conn.settimeout(timeout)
    if MSS:
        conn.setsockopt(socket.IPPROTO_TCP, socket.TCP_MAXSEG, MSS)
    conn.setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
    conn.connect((host, port))
    conn.sendall(kind)
    return conn


def probe(host, port, count=200, seconds=30, timeout=60):
    """Время каждого обмена в мс и скорость в Мбит/с, как её видит принимающая сторона."""
    times, block = [], os.urandom(BLOCK)
    with dial(host, port, b"E", timeout) as conn:
        for _ in range(count):
            start = time.monotonic()
            conn.sendall(block)
            assert exact(conn, BLOCK) == block, "блок изменился в пути"
            times.append(round((time.monotonic() - start) * 1000, 2))
    speed = None
    if seconds:
        data = os.urandom(CHUNK)
        with dial(host, port, b"D", timeout) as conn:
            end = time.monotonic() + seconds
            while time.monotonic() < end:
                conn.sendall(data)
            conn.shutdown(socket.SHUT_WR)
            total, took = json.loads(conn.makefile().read())
        speed = round(total * 8 / took / 1e6, 2)
    return {"rtt_ms": times, "mbit": speed}


# --- Прокси

class Way:
    """Одна сторона: помехи и счётчики."""
    def __init__(self):
        self.clear()

    def clear(self):
        self.delay = self.p = self.hold = 0.0
        self.silent = 0
        self.passed = self.delayed = self.held = 0


async def pump(reader, writer, way, dice):
    queue = asyncio.Queue(WINDOW)

    async def read():
        data = b"-"
        while data:
            try:
                data = await reader.read(CHUNK)
            except OSError:
                data = b""
            wait = 0.0
            if data and way.delay:
                wait, way.delayed = way.delay, way.delayed + 1
            if data and way.p and dice.random() < way.p:
                wait, way.held = wait + way.hold, way.held + 1
            await queue.put((time.monotonic() + wait / 1000, data))

    task = asyncio.ensure_future(read())
    try:
        while True:
            due, data = await queue.get()
            await asyncio.sleep(max(0, due - time.monotonic()))
            while way.silent:
                await asyncio.sleep(0.005)
            if not data:
                writer.write_eof()
                return
            way.passed += 1
            writer.write(data)
            await writer.drain()
    except OSError:
        writer.close()
    finally:
        task.cancel()


async def proxy(port, host, target, control, seed=0):
    ways, live, state = {"out": Way(), "back": Way()}, set(), {"cut": False}
    dice, broken = random.Random(seed), os.environ.get("BROKEN", "")
    stop = asyncio.Event()

    async def session(reader, writer):
        if state["cut"]:
            writer.transport.abort()
            return
        live.add(writer)
        try:
            other_reader, other = await asyncio.open_connection(host, target)
        except OSError:
            live.discard(writer)
            writer.transport.abort()
            return
        live.add(other)
        for side in (writer, other):
            side.get_extra_info("socket").setsockopt(socket.IPPROTO_TCP, socket.TCP_NODELAY, 1)
        await asyncio.gather(pump(reader, other, ways["out"], dice), pump(other_reader, writer, ways["back"], dice))
        for side in (writer, other):
            live.discard(side)
            side.close()

    def order(words):
        name = words[0]
        if name == "set":
            pairs = dict(word.split("=") for word in words[2:])
            for side in ("out", "back") if words[1] == "both" else (words[1],):
                for key, value in pairs.items():
                    assert key in ("delay", "p", "hold", "silent"), key
                    if key != broken:  # намеренная ошибка самопроверки: команду приняли и забыли
                        setattr(ways[side], key, float(value))
        elif name == "cut":
            state["cut"] = broken != "cut"
            for side in list(live) if state["cut"] else ():
                side.transport.abort()
        elif name in ("join", "clear"):
            state["cut"] = False
            for way in ways.values() if name == "clear" and broken != "clear" else ():
                way.clear()
        elif name == "quit":
            stop.set()
        else:
            assert name == "status", name
        return {"cut": state["cut"], "live": len(live) // 2, **{side: vars(way) for side, way in ways.items()}}

    async def command(reader, writer):
        try:
            text = json.dumps(order((await reader.readline()).decode().split()))
        except (AssertionError, KeyError, ValueError, IndexError) as error:
            text = json.dumps({"error": repr(error)})
        writer.write(text.encode() + b"\n")
        await writer.drain()
        writer.close()

    await asyncio.start_server(session, None, port, family=socket.AF_INET)
    await asyncio.start_server(command, "127.0.0.1", control)
    await stop.wait()
    await asyncio.sleep(0.1)


def ctl(control, *words):
    with socket.create_connection(("127.0.0.1", control), timeout=10) as conn:
        conn.sendall(" ".join(words).encode() + b"\n")
        reply = json.loads(conn.makefile().read())
    if "error" in reply:
        raise SystemExit(f"прокси не принял команду: {reply['error']}")
    return reply


# --- Самопроверка

def median(values):
    return sorted(values)[len(values) // 2]


def faults(ask, order):
    """Поставить каждую помеху и назвать, видна ли она по пути через прокси. ask — проба, order — команда прокси."""
    order("clear")
    clean = median(ask(50)["rtt_ms"])
    seen = {}
    order("set", "out", "delay=80")
    one = median(ask(100)["rtt_ms"])
    order("set", "back", "delay=80")
    two = median(ask(100)["rtt_ms"])
    # Короче заданной задержки обмен быть не может, а «чисто» после простоя Wi-Fi бывает и 20 мс.
    seen["delay"] = clean < 60 and 80 <= one < clean + 130 and 160 <= two < clean + 230
    order("clear")
    order("set", "both", "p=0.05", "hold=300")
    times = ask(200)["rtt_ms"]
    slow, held = sum(time > clean + 250 for time in times), order("status")
    held = held["out"]["held"] + held["back"]["held"]
    seen["p"] = 5 <= slow <= 40 and slow <= held and median(times) < clean + 100
    seen["hold"] = slow > 0
    order("clear")
    order("set", "out", "silent=1")
    seen["silent"] = failed(lambda: ask(1, timeout=2)) == "TimeoutError"
    order("clear")
    order("cut")
    seen["cut"] = failed(lambda: ask(1, timeout=5)) in ("ConnectionError", "ConnectionResetError", "BrokenPipeError")
    order("join")
    order("set", "both", "delay=80", "p=1", "hold=50")
    order("clear")
    times = []
    stuck = failed(lambda: times.extend(ask(50, timeout=5)["rtt_ms"]))
    after, left = stuck or median(times), order("status")
    seen["clear"] = not stuck and after < clean + 20 and not any(left[side][key] for side in ("out", "back") for key in ("delayed", "held"))
    return seen, {"чисто": clean, "80 мс туда": one, "80 мс в обе стороны": two, "удержано": held, "медленных из 200": slow, "после снятия": after}


def failed(action):
    try:
        action()
    except OSError as error:
        return "TimeoutError" if isinstance(error, socket.timeout) else type(error).__name__
    return ""


def attempt(broken):
    """Помехи через свой прокси на этой машине. broken — команда, которую прокси принимает и забывает."""
    ports = [free() for _ in range(3)]
    here = [sys.executable, os.path.abspath(__file__)]
    server = subprocess.Popen([*here, "serve", str(ports[0])])
    middle = subprocess.Popen([*here, "proxy", str(ports[1]), "127.0.0.1", str(ports[0]), str(ports[2])], env={**os.environ, "BROKEN": broken})
    try:
        for port in ports:
            wait(port)
        return faults(lambda count, timeout=60: probe("127.0.0.1", ports[1], count, 0, timeout), lambda *words: ctl(ports[2], *words))
    finally:
        server.kill(), middle.kill()


def selftest():
    good, names = True, ("", "delay", "p", "hold", "silent", "cut", "clear")
    with concurrent.futures.ThreadPoolExecutor(len(names)) as pool:
        for broken, (seen, numbers) in zip(names, pool.map(attempt, names)):
            missed = [name for name, value in seen.items() if not value]
            right = missed == [] if not broken else broken in missed
            good &= right
            print(f"команда «{broken}» забыта:" if broken else "прокси без ошибки:", "не видны" if missed else "все помехи видны", *missed, "" if right else "— НЕ СОВПАЛО")
            if not broken:
                print("  мс:", json.dumps(numbers, ensure_ascii=False))
    print("ВСЁ СОВПАЛО" if good else "НЕ СОВПАЛО")
    return not good


def free():
    with socket.create_server(("127.0.0.1", 0)) as server:
        return server.getsockname()[1]


def wait(port):
    for _ in range(100):
        try:
            return socket.create_connection(("127.0.0.1", port), timeout=1).close()
        except OSError:
            time.sleep(0.05)
    raise SystemExit(f"порт {port} не открылся")


if __name__ == "__main__":
    name, words = sys.argv[1], [int(word) if word.isdigit() else word for word in sys.argv[2:]]
    if name == "serve":
        serve(*words)
    elif name == "probe":
        print(json.dumps(probe(*words)))
    elif name == "proxy":
        asyncio.run(proxy(*words))
    elif name == "ctl":
        print(json.dumps(ctl(words[0], *map(str, words[1:]))))
    elif name == "selftest":
        sys.exit(selftest())
    else:
        sys.exit(__doc__)
