"""Опыт orvion-x09.82. Рядом лежат vm.sh, journal (программу собирает vm.sh up) и ключ машины.

python3 stand.py host    — на диске хоста: порядок вызовов, остановки, ошибки по заказу, порча
python3 stand.py measure — на диске хоста: три серии по 1 000 групп
python3 stand.py paced   — на диске хоста: 500 групп с паузами, около трёх минут
python3 stand.py trace   — на диске хоста: какие вызовы замедляют новую часть
python3 stand.py vm      — в машине: полный диск, ошибки устройства, случаи ADR
python3 stand.py resets [число] — сбросы машины во время записи; python3 stand.py control — то же без фиксаций
Вывод каждой части лежит в out/<часть>.txt. Код выхода 0 — всё совпало с ожиданием.
"""
import hashlib, json, os, pathlib, random, re, select, shutil, socket, subprocess, sys, time

HERE = pathlib.Path(__file__).resolve().parent
JOURNAL = HERE / "journal"
WORK = HERE / "work"
OUT = HERE / "out"
PORT = os.environ.get("ORVION_PORT", "2261")
SSH = ["ssh", "-p", PORT, "-o", "StrictHostKeyChecking=no", "-o", "UserKnownHostsFile=/dev/null", "-o", "LogLevel=ERROR",
       "-o", "ConnectTimeout=5", "-o", "ServerAliveInterval=2", "-o", "ServerAliveCountMax=3", "-i", str(HERE / "key"), "ubuntu@127.0.0.1"]
CALLS = "openat,write,fdatasync,fsync,rename,unlink,unlinkat,mkdir"
SYNCS = ("fdatasync", "fsync")
failures = []
log = None


def say(*words):
    line = " ".join(map(str, words))
    print(line, flush=True)
    print(line, file=log, flush=True)


def expect(good, *words):
    if not good:
        failures.append(" ".join(map(str, words)))
        say("НЕ СОВПАЛО:", *words)
    return good


def journal(*args, prefix=(), **env):
    result = subprocess.run([*prefix, JOURNAL, *map(str, args)], capture_output=True, text=True,
                            env={**os.environ, "QUIET": "1", **{k: str(v) for k, v in env.items()}},
                            preexec_fn=lambda: __import__("resource").setrlimit(__import__("resource").RLIMIT_CORE, (0, 0)))
    return result.returncode, result.stdout


# --- На диске хоста

def answers_of(text):
    return "".join(line + "\n" for line in text.splitlines() if line.startswith(("answer", "drop")))


def base():
    """Журнал, у которого следующая группа запуска 1 начнёт часть 3: за ней идут снимок и удаление части 1."""
    shutil.rmtree(WORK, ignore_errors=True)
    WORK.mkdir()
    code, text = journal("write", WORK / "probe", 1, 1000)
    lines = text.splitlines()
    groups = [line for line in lines[:lines.index("part 3")] if line.startswith("answer")]
    shutil.rmtree(WORK / "probe")
    code, text = journal("write", WORK / "base", 1, len(groups) - 1)
    assert code == 0 and "part 3" not in text
    (WORK / "base.txt").write_text(answers_of(text))


def fresh():
    shutil.rmtree(WORK / "j", ignore_errors=True)
    subprocess.run(["cp", "-r", WORK / "base", WORK / "j"], check=True)
    return (WORK / "base.txt").read_text()


def verdict(name, given):
    """Сверить журнал с ответами, затем написать ещё две группы и сверить снова."""
    path = WORK / "answers.txt"
    path.write_text(given)
    state = journal("peek", WORK / "j")[1].strip()
    code, text = journal("check", WORK / "j", path)
    if not expect(code == 0, name, state, text.strip()):
        return state
    given += answers_of(text)
    code, text = journal("write", WORK / "j", 9, 2)
    path.write_text(given + answers_of(text))
    expect(code == 0 and journal("check", WORK / "j", path)[0] == 0, name, "продолжение", text.strip()[-200:])
    return state


def strace(*options, calls=CALLS):
    return ["strace", "-qq", "-y", "-e", f"trace={calls}", *options]


def threads(trace):
    """Вызовы `strace -f` по потокам: главный и потоки заготовки. Вызов, который прервал чужой, склеен.
    Ответ — строки главного, строки заготовки и три правды: переименование ждало конца фиксации заготовки,
    следующую заготовку начали после обеих групп смены части, а снимок после них её конца не ждал."""
    main, spare, open_, done, waited, groups, later, snapshot = None, [], {}, 0, True, None, False, None
    own = {}
    for line in pathlib.Path(trace).read_text(errors="replace").splitlines():
        thread, text = re.match(r"(\d+) +(.*)", line).groups()
        main = main or thread
        if text.startswith("<... "):
            text = open_.pop(thread) + text.partition(" resumed>")[2]
            own[thread][-1] = text
        else:
            own.setdefault(thread, []).append(text)
            if text.startswith("rename(") and f"/{SPARE}" in text:
                waited &= done == 1
                groups = 0
            # Смотрят, когда главный создал поток. Файл поток открывает позже, и это время случайно.
            if text.startswith("openat(") and "/snapshot.tmp" in text and thread == main:
                snapshot = done
            if text.startswith("clone") and thread == main and groups is not None:
                later = groups == 2
            if text.endswith("<unfinished ...>"):
                open_[thread] = text.removesuffix("<unfinished ...>")
                continue
        done += thread != main and text.startswith("fsync(") and text.endswith("= 0")
        if groups is not None and thread == main and text.startswith("fdatasync(") and "/boundary-b>" in text:
            groups += 1
    for thread, lines in own.items():
        spare += lines if thread != main else []
    return own[main], spare, (waited, later, snapshot == 1)


# Как называется действие в сверке порядка: вызов и файл.
def steps(lines):
    out = []
    for line in lines:
        call, _, rest = line.partition("(")
        if f"{WORK}/" not in rest:
            continue
        name = pathlib.Path(re.findall(re.escape(str(WORK)) + r"/[^\">]*", rest)[-1]).name
        name = re.sub(r"0*(\d+)$", r"\1", name)
        if call == "openat" and "O_CREAT" not in rest or name == "lock":
            continue
        step = f"{call} {name}"
        # Одна запись идёт несколькими вызовами подряд.
        if not (call == "write" and out and out[-1] == step):
            out.append(step)
    return out


COPIES = ["write boundary-a", "fdatasync boundary-a", "write boundary-b", "fdatasync boundary-b"]
SWAPPED = COPIES[2:] + COPIES[:2]
def GROUP(part):
    return [f"write part-{part}", f"fdatasync part-{part}", *COPIES]
def CREATE(name):
    return [f"openat {name}", f"write {name}", f"fsync {name}"]
SPARE = "part.tmp"
START = [f"unlink {SPARE}", "fdatasync part-2", "fdatasync boundary-a", "fdatasync boundary-b", "fsync j", *SWAPPED,
         "write part-2", "fdatasync part-2", "fsync j"]
# Запуск, группа с новой частью и её первой группой, снимок, группа снимка, граница удаления, удаление.
ORDER = [*START, "rename part-3", "fsync j", *GROUP(3), *GROUP(3),
         *CREATE("snapshot.tmp"), "rename SNAPSHOT", "fsync j", *GROUP(3), *COPIES, "unlink part-1", "fsync j", "fsync j"]
# Другой поток: заготовка части 3 после запуска и заготовка части 4 после смены.
SPARE_ORDER = CREATE(SPARE) * 2


def order(skip=""):
    fresh()
    code, text = journal("write", WORK / "j", 1, 1, prefix=strace("-f", "-o", WORK / "trace", calls=f"{CALLS},clone,clone3"), SKIP=skip)
    assert code == 0, text
    main, spare, times = threads(WORK / "trace")
    return [re.sub(r"^rename snapshot-\d+$", "rename SNAPSHOT", step) for step in steps(main)], steps(spare), times


def host():
    base()
    found, spare, times = order()
    for step in found:
        say("  ", step)
    say("  другой поток:", *(f"{step};" for step in spare))
    expect(spare == SPARE_ORDER and times == (True,) * 3, "порядок вызовов заготовки", spare, times)
    say("переименование ждёт конца фиксации заготовки, следующую начинают после группы, её конца не ждут:", *times)
    expect(found == ORDER, "порядок вызовов", [pair for pair in zip(found, ORDER) if pair[0] != pair[1]][:3], len(found), len(ORDER))
    say(f"порядок: {len(found)} действий, как в ADR 0003:", found == ORDER)
    for skip in ("records", "dir", "spare", "wait"):
        caught = order(skip) != (ORDER, SPARE_ORDER, (True,) * 3)
        expect(caught, "сверка не заметила сборку без фиксации", skip)
        say(f"намеренная ошибка «нет фиксации: {skip}» — сверка порядка:", "поймана" if caught else "ПРОПУЩЕНА")

    # Остановка перед каждым вызовом. Номер — по порядку вызовов этого вида. Без -f strace видит только главный поток.
    counts = {}
    fresh()
    journal("write", WORK / "j", 1, 1, prefix=strace("-o", WORK / "trace"))
    for line in (WORK / "trace").read_text(errors="replace").splitlines():
        call = line.partition("(")[0]
        counts[call] = counts.get(call, 0) + 1
    say("вызовов:", counts)
    total, states = 0, {}
    for call, count in counts.items():
        for n in range(1, count + 1):
            given = fresh()
            code, text = journal("write", WORK / "j", 1, 1, prefix=strace("-o", "/dev/null", "-e", f"inject={call}:signal=KILL:when={n}"))
            expect("done" not in text, "остановка не сработала", call, n)
            state = verdict(f"остановка {call} {n}", given + answers_of(text))
            states[state] = states.get(state, 0) + 1
            total += 1
    say("остановок процесса:", total, "что застали:", states)

    # Другой поток: вызовы выбирают по имени файла. strace считает их в каждом потоке отдельно, поэтому это первая заготовка.
    aside = lambda rule: strace("-f", "-P", WORK / "j" / SPARE, "-o", WORK / "trace", "-e", f"inject={rule}:when=1")
    states = {}
    for call in ("openat", "write", "fsync"):
        given = fresh()
        code, text = journal("write", WORK / "j", 1, 1, prefix=aside(f"{call}:signal=KILL"))
        expect(code == -9 and "answer" not in text, "остановка заготовки не сработала", call, code, text)
        state = verdict(f"остановка заготовки {call}", given + answers_of(text))
        states[state] = states.get(state, 0) + 1
    say("остановок в потоке заготовки:", sum(states.values()), "что застали:", states)
    failed = 0
    for call, error in (("openat", "ENOSPC"), ("openat", "EIO"), ("write", "ENOSPC"), ("write", "EIO"), ("fsync", "EIO")):
        given = fresh()
        code, text = journal("write", WORK / "j", 1, 1, prefix=aside(f"{call}:error={error}"))
        lines = (WORK / "trace").read_text(errors="replace")
        expect(code == 1 and "error Disk" in text and "answer" not in text and "(INJECTED)" in lines and "rename(" not in lines,
               "ошибка заготовки", call, error, text.strip()[-100:])
        expect(not (WORK / "j" / SPARE).exists(), "недописанная заготовка держит место", call, error)
        verdict(f"ошибка заготовки {call} {error}", given + answers_of(text))
        failed += 1
    say("ошибок в потоке заготовки, после каждой ни ответа, ни переименования:", failed)

    torn = 0
    while True:
        given = fresh()
        code, text = journal("write", WORK / "j", 1, 1, TORN=torn + 1)
        if "done" in text:
            break
        torn += 1
        verdict(f"рваная запись {torn}", given + answers_of(text))
    say("рваных записей:", torn)

    errors = {}
    for call, error in (("write", "EIO"), ("write", "ENOSPC"), ("fdatasync", "EIO"), ("fsync", "EIO"), ("rename", "EIO"), ("unlink", "EIO")):
        for n in range(1, counts.get(call, 0) + 1):
            given = fresh()
            code, text = journal("write", WORK / "j", 1, 1, prefix=strace("-o", WORK / "trace", "-e", f"inject={call}:error={error}:when={n}"))
            lines = (WORK / "trace").read_text(errors="replace").splitlines()
            at = next(i for i, line in enumerate(lines) if "(INJECTED)" in line)
            if f"{WORK}/" not in lines[at]:
                continue        # это запись в stdout
            after = [line for line in lines[at + 1:] if f"{WORK}/" in line and not line.startswith("openat")]
            expect(code == 1 and "error Disk" in text and not after, "ошибка", call, error, n, text.strip()[-100:], after[:2])
            verdict(f"ошибка {call} {error} {n}", given + answers_of(text))
            errors[f"{call} {error}"] = errors.get(f"{call} {error}", 0) + 1
    say("ошибок по заказу, после каждой ни ответа, ни записи:", errors)

    shutil.rmtree(WORK)
    WORK.mkdir()
    # У запуска 5 группы малы: 40 и 3 записи. На каждый байт журнал открывают заново.
    code, text = journal("write", WORK / "small", 5, 2)
    # Порчу читают из файла, поэтому фиксации и заготовка здесь пропущены: иначе вышли бы сотни гигабайт записи.
    code, text = journal("damage", WORK / "small", SKIP="all")
    expect(code == 0, "порча", text)
    say(text.strip())
    shutil.rmtree(WORK)


def busy():
    """Нагрузка хоста. На macOS нет /proc, там только средняя нагрузка."""
    files = [pathlib.Path(p) for p in ("/proc/loadavg", "/proc/pressure/io")]
    return [p.read_text().split("\n")[0] for p in files if p.exists()] or [" ".join(f"{x:.2f}" for x in os.getloadavg())]


def measure():
    WORK.mkdir(exist_ok=True)
    for series in (1, 2, 3):
        shutil.rmtree(WORK / "m", ignore_errors=True)
        load = busy()
        code, text = journal("measure", WORK / "m", 1000)
        after = busy()
        (OUT / f"measure-{series}.txt").write_text(text)
        rows = [line.split() for line in text.splitlines()]
        times = sorted(int(time) for time, _ in rows)
        parts = sorted(int(time) for time, kind in rows if kind == "part")
        ms = lambda value: f"{value / 1000:.1f}"
        at = lambda share: ms(times[int(len(times) * share) - 1])
        say(f"серия {series}: групп {len(times)}, p50 {at(.5)}, p95 {at(.95)}, p99 {at(.99)}, наибольшее {ms(times[-1])} мс;",
            f"новых частей {len(parts)}: от {ms(parts[0])} до {ms(parts[-1])} мс")
        say("  до:", *load, "| после:", *after)
        expect(code == 0 and len(times) == 1000 and times[989] < 100_000, "порог 100 мс, серия", series)
        expect(parts[-1] < 100_000, "новая часть дольше 100 мс, серия", series)
    # Новая часть с первой группой, как в журнале голосов: на одну принятую группу больше.
    shutil.rmtree(WORK / "m", ignore_errors=True)
    code, text = journal("measure", WORK / "m", 1000, OPENING=1)
    (OUT / "measure-opening.txt").write_text(text)
    times = sorted(int(line.split()[0]) for line in text.splitlines())
    parts = sorted(int(line.split()[0]) for line in text.splitlines() if line.endswith("part"))
    say(f"новая часть с первой группой: {len(parts)}, от {ms(parts[0])} до {ms(parts[-1])} мс, p99 серии {ms(times[989])}")
    expect(code == 0 and len(times) == 1000 and times[989] < 100_000, "порог 100 мс, серия с первой группой")
    shutil.rmtree(WORK)


def paced():
    """Одна группа раз в 300 мс, как у работающего узла: три группы на высоту в секунду."""
    WORK.mkdir(exist_ok=True)
    shutil.rmtree(WORK / "m", ignore_errors=True)
    before = busy()[-1]
    code, text = journal("measure", WORK / "m", 500, PERIOD=300)
    (OUT / "paced-times.txt").write_text(text)
    times = sorted(int(line.split()[0]) for line in text.splitlines())
    parts = sorted(int(line.split()[0]) for line in text.splitlines() if line.endswith("part"))
    say(f"с паузами: групп {len(times)}, p50 {times[249] / 1000:.1f}, p99 {times[494] / 1000:.1f}, наибольшее {times[-1] / 1000:.1f} мс;"
        f" новых частей {len(parts)}, до {parts[-1] / 1000:.1f} мс")
    say("  до:", before, "| после:", busy()[-1])
    expect(code == 0 and len(times) == 500 and times[494] < 100_000, "порог 100 мс с паузами")
    expect(parts[-1] < 100_000, "новая часть дольше 100 мс, с паузами")
    shutil.rmtree(WORK)


def trace():
    """Куда уходит время группы с новой частью: вызовы дольше 5 мс."""
    WORK.mkdir(exist_ok=True)
    shutil.rmtree(WORK / "m", ignore_errors=True)
    journal("measure", WORK / "m", 130, prefix=["strace", "-qq", "-y", "-T", "-e", "trace=write,fsync,fdatasync", "-o", WORK / "trace"])
    for line in (WORK / "trace").read_text(errors="replace").splitlines():
        call, seconds = line.partition("(")[0], float(line.rpartition("<")[2].rstrip(">"))
        if "/part-" in line and seconds > 0.005:
            size = line.rpartition(" = ")[2].split()[0]
            say(f"  {call} {re.search(r'part-0*([0-9]+)', line)[0]}, вернул {size}: {seconds * 1000:.1f} мс")
    shutil.rmtree(WORK)


# --- В машине

def guest(command, check=True, timeout=600):
    result = subprocess.run([*SSH, command], capture_output=True, text=True, timeout=timeout, stdin=subprocess.DEVNULL)
    if check and result.returncode:
        raise RuntimeError(f"{command}: {result.stdout[-300:]} {result.stderr[-300:]}")
    return result.stdout


def reset():
    with socket.socket(socket.AF_UNIX) as monitor:
        monitor.connect(str(HERE / "qmp.sock"))
        stream = monitor.makefile("rw")
        stream.readline()
        for command in ("qmp_capabilities", "system_reset"):
            stream.write(json.dumps({"execute": command}) + "\n")
            stream.flush()
            while "return" not in json.loads(stream.readline()):
                pass


def boot_id():
    try:
        return guest("cat /proc/sys/kernel/random/boot_id", check=False, timeout=8).strip()
    except subprocess.TimeoutExpired:
        return ""


def wait_boot(old):
    for _ in range(120):
        new = boot_id()
        if new and new != old:
            for _ in range(30):
                if guest("findmnt -no TARGET /mnt/j", check=False).strip():
                    return new
                time.sleep(1)
        time.sleep(0.5)
    raise RuntimeError("машина не поднялась")


def remote_check(path, given, **env):
    """Сверить журнал в машине с ответами, которые лежат на хосте."""
    subprocess.run([*SSH, "cat > /tmp/answers"], input=given.read_text(), text=True, check=True)
    state = guest(f"journal peek {path}", check=False).strip()
    text = guest(f"journal check {path} /tmp/answers 2>&1", check=False)
    return state, text


def writer(path, life, given, seconds, env="", least=1):
    """Писать в машине и подтверждать каждый ответ после записи на диск хоста. Сбросить машину через `seconds` после первого ответа."""
    process = subprocess.Popen([*SSH, f"{env} journal write {path} {life} 1000000 2>&1"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, bufsize=0)
    count, deadline, rest = 0, None, ""
    told = max([int(line.split()[2]) for line in given.read_text().splitlines() if line.startswith("answer")], default=0)
    start = time.time()
    with open(given, "a") as file:
        while deadline is None or time.time() < deadline:
            if time.time() - start > 60:
                raise RuntimeError(f"нет ответа 60 секунд: {rest}")
            left = 1 if deadline is None else max(0, deadline - time.time())
            if not select.select([process.stdout], [], [], left)[0]:
                continue
            chunk = os.read(process.stdout.fileno(), 65536).decode()
            if not chunk:
                raise RuntimeError(f"программа остановилась сама: {rest}")
            *lines, rest = (rest + chunk).split("\n")
            for line in lines:
                if line.startswith("error"):
                    raise RuntimeError(line)
                if line.startswith(("answer", "drop", "open")):
                    count += line.startswith("answer")
                    if line.startswith("open"):
                        # Группу без ответа запуск принял. Теперь её тоже нельзя потерять.
                        last = int(line.split()[2])
                        if last < told:
                            raise RuntimeError(f"ОТВЕТ ПОТЕРЯН: запуск видит до {last}, обещано до {told}")
                        line = f"answer {told + 1} {last} {life - 1}" if last > told else ""
                    if line:
                        file.write(line + "\n")
                        file.flush()
                        os.fsync(file.fileno())
                    process.stdin.write(b"ok\n")
                if count >= least and deadline is None:
                    deadline = time.time() + seconds
        reset()
    process.kill()
    process.wait()
    return count


def resets(count=100, env="", name="resets"):
    given = OUT / f"{name}-answers.txt"
    given.write_text("")
    path = f"/mnt/j/{name}"
    guest(f"rm -rf {path}; sync")
    seed = random.randrange(1 << 32)
    dice = random.Random(seed)
    say("случайное число:", seed)
    boot, states, extras, answers, lost = boot_id(), {}, 0, 0, 0
    for life in range(1, count + 1):
        answers += (got := writer(path, life, given, dice.uniform(0, 3), env))
        boot = wait_boot(boot)
        state, text = remote_check(path, given)
        states[state] = states.get(state, 0) + 1
        say(f"  сброс {life}: ответов {got}, {state}, {text.strip().splitlines()[-1] if text.strip() else 'нет вывода'}")
        if not text.strip().splitlines()[-1:] or not text.strip().splitlines()[-1].startswith("ok"):
            lost += 1
            if env:
                break
            expect(False, "сброс", life, text)
            break
        extra = answers_of(text)
        extras += bool(extra)
        with open(given, "a") as file:
            file.write(extra)
    unfinished = sum(n for state, n in states.items() if state.split()[0] != "unfinished=no")
    say(f"сбросов {life}, ответов {answers}, застали незаконченную запись {unfinished}, принятую группу без ответа {extras}, провалов {lost}")
    say("что застали:", states)
    return unfinished, lost


def control():
    unfinished, lost = resets(20, "SKIP=all", "control")
    expect(lost == 1, "сборка без фиксаций не потеряла ответ: серия сбросов недействительна")
    say("намеренная ошибка «нет ни одной фиксации» — сбросы:", "поймана" if lost else "ПРОПУЩЕНА")


def vm():
    boot, traces = boot_id(), 0
    for turn in range(1, 11):
        # Остановка между шагами 5 и 6, запуск, ответ, новая группа, сброс.
        given = OUT / "case-answers.txt"
        guest("rm -rf /mnt/j/case; QUIET=1 journal write /mnt/j/case 1 5 > /tmp/a; sync")
        given.write_text(answers_of(guest("cat /tmp/a")))
        text = guest("ulimit -c 0; QUIET=1 KILL=9 journal write /mnt/j/case 2 1 2> /dev/null; echo code $?", check=False)
        expect(text.split()[-1] == "134" and "answer" not in text, "остановка между шагами 5 и 6 не сработала", turn, text)
        given.write_text(given.read_text() + answers_of(text))
        extra = remote_check("/mnt/j/case", given)[1] if turn % 2 else ""
        with open(given, "a") as file:
            file.write(answers_of(extra))
        # Группа после ответа начинается через доли миллисекунды: сеть до машины местная.
        writer("/mnt/j/case", 3, given, 0.002 if turn % 2 else random.uniform(0.002, 0.05))
        boot = wait_boot(boot)
        state, text = remote_check("/mnt/j/case", given)
        expect(text.strip().splitlines()[-1].startswith("ok"), "шаги 5 и 6", turn, text)
        traces += state.split()[0] != "unfinished=no" or "extra=0" not in text
        say(f"между шагами 5 и 6, раз {turn}: {state}, {text.strip().splitlines()[-1]}")

    say("новая группа оставила след на диске, раз:", traces)
    expect(traces, "ни один сброс не застал новую группу")

    for name in ("boundary-a", "boundary-b"):
        guest("rm -rf /mnt/j/case; QUIET=1 journal write /mnt/j/case 1 5 > /tmp/a")
        given.write_text(answers_of(guest("cat /tmp/a")))
        guest(f"rm /mnt/j/case/{name}; sync; ulimit -c 0; QUIET=1 KILL_DIR=2 journal write /mnt/j/case 2 1 2> /dev/null; ls /mnt/j/case/{name}")
        writer("/mnt/j/case", 3, given, 0.002)
        boot = wait_boot(boot)
        text = remote_check("/mnt/j/case", given)[1]
        expect(text.strip().splitlines()[-1].startswith("ok"), "копии нет", name, text)
        say(f"не было {name}, остановка до фиксации каталога, ответ, сброс: {text.strip().splitlines()[-1]}")

    # Полный диск: раздел 400 МиБ внутри файла.
    guest("truncate -s 400M /mnt/j/small.img; mkfs.ext4 -q -m 0 /mnt/j/small.img; sudo mkdir -p /mnt/small; sudo mount -o loop /mnt/j/small.img /mnt/small; sudo chown ubuntu /mnt/small")
    guest("QUIET=1 journal write /mnt/small/j 1 3 > /tmp/a; dd if=/dev/zero of=/mnt/small/fill bs=1M 2> /dev/null; sync", check=False)
    given.write_text(answers_of(guest("cat /tmp/a")))
    text = guest("QUIET=1 journal write /mnt/small/j 2 1000", check=False)
    given.write_text(given.read_text() + answers_of(text))
    inside, last = text.count("answer"), text.strip().splitlines()[-1]
    expect(inside > 0 and last.startswith("error Disk") and "StorageFull" in last, "полный диск, новая часть", last)
    state, checked = remote_check("/mnt/small/j", given)
    expect(checked.strip().splitlines()[-1].startswith("ok"), "полный диск, запуск", checked)
    guest("rm /mnt/small/fill")
    text = guest("QUIET=1 journal write /mnt/small/j 3 400", check=False)
    given.write_text(given.read_text() + answers_of(checked) + answers_of(text))
    expect("part 3" in text, "полный диск, место освободили", text[-200:])
    checked = remote_check("/mnt/small/j", given)[1]
    expect(checked.strip().splitlines()[-1].startswith("ok"), "полный диск, сверка после освобождения", checked)
    say(f"полный диск: внутри готовой части принято групп {inside}, затем «{last}», запуск {state}; место освободили — часть 3 создана")
    guest("sudo umount /mnt/small; rm /mnt/j/small.img")

    # Полный диск при снимке: место кончается, когда часть 3 уже есть.
    guest("truncate -s 260M /mnt/j/small.img; mkfs.ext4 -q -m 0 /mnt/j/small.img; sudo mount -o loop /mnt/j/small.img /mnt/small; sudo chown ubuntu /mnt/small")
    free = int(guest("df --output=avail -B1 /mnt/small | tail -1"))
    part = int(guest("stat -c %s /mnt/j/case/part-000000000001"))
    # Заготовке части 4 места уже нет: её ошибка не видна, отказ получает снимок.
    room = free - 3 * part - 100_000
    guest(f"fallocate -l {room} /mnt/small/fill; sync")
    text = guest("QUIET=1 journal write /mnt/small/j 1 2000", check=False)
    given.write_text(answers_of(text))
    last = text.strip().splitlines()[-1]
    expect("part 3" in text and last.startswith("error Disk") and "StorageFull" in last, "полный диск, снимок", last)
    state, checked = remote_check("/mnt/small/j", given)
    expect(state.split()[0].endswith("snapshot") and checked.strip().splitlines()[-1].startswith("ok"), "полный диск при снимке, запуск", state, checked)
    say(f"полный диск при снимке: «{last}», запуск: {state}, {checked.strip().splitlines()[-1]}")
    left = guest("ls /mnt/small/j; rm /mnt/small/fill")
    expect("snapshot.tmp" not in left, "недописанный снимок остался", left)
    text = guest("QUIET=1 journal write /mnt/small/j 2 3", check=False)
    given.write_text(given.read_text() + answers_of(checked) + answers_of(text))
    checked = remote_check("/mnt/small/j", given)[1]
    expect("done" in text and checked.strip().splitlines()[-1].startswith("ok"), "полный диск при снимке, место освободили", text, checked)
    say("  недописанный снимок удалён, место освободили:", checked.strip().splitlines()[-1])
    guest("sudo umount /mnt/small; rm /mnt/j/small.img")

    # Ошибка устройства: линейное устройство поверх файла меняют на «error», не сбрасывая кэш.
    for case in ("sync", "background"):
        guest("truncate -s 400M /mnt/j/dev.img; mkfs.ext4 -q /mnt/j/dev.img; sudo losetup /dev/loop7 /mnt/j/dev.img;"
              " echo 0 $(sudo blockdev --getsz /dev/loop7) linear /dev/loop7 0 | sudo dmsetup create bad;"
              " sudo mount /dev/mapper/bad /mnt/small; sudo chown ubuntu /mnt/small; QUIET=1 journal write /mnt/small/j 1 3 > /tmp/a; sync")
        given.write_text(answers_of(guest("cat /tmp/a")))
        # Программа стоит перед фиксацией записей новой группы: седьмая фиксация файла после запуска.
        process = subprocess.Popen([*SSH, "rm -f /dev/shm/go; QUIET=1 PAUSE=7 journal write /mnt/small/j 2 5"], stdout=subprocess.PIPE, text=True)
        for line in process.stdout:
            if line.startswith("paused"):
                break
        guest("sudo dmesg -C; sudo dmsetup suspend --noflush --nolockfs bad; echo 0 $(sudo blockdev --getsz /dev/loop7) error | sudo dmsetup load bad; sudo dmsetup resume bad")
        if case == "background":
            # Пусть ОС сама попробует записать кэш и получит ошибку раньше программы.
            guest("echo 1 | sudo tee /proc/sys/vm/dirty_expire_centisecs /proc/sys/vm/dirty_writeback_centisecs > /dev/null; sleep 3;"
                  " echo 3000 | sudo tee /proc/sys/vm/dirty_expire_centisecs > /dev/null; echo 500 | sudo tee /proc/sys/vm/dirty_writeback_centisecs > /dev/null")
        # Только ошибки записи данных файла после замены устройства. В случае sync их до фиксации быть не должно.
        errors = guest("sudo dmesg | grep -c 'ext4_end_bio.*writing to inode'", check=False).strip()
        say(f"  {case}: ошибок записи в журнале ядра до фиксации: {errors}")
        expect(errors.isdigit() and (int(errors) > 0) == (case == "background"), "фоновая запись", case, errors)
        guest("touch /dev/shm/go")
        text = line + process.stdout.read()
        process.wait()
        last = text.strip().splitlines()[-1]
        expect(last.startswith("error Disk") and "answer" not in text, "ошибка устройства", case, text)
        guest("sudo umount /mnt/small; sudo dmsetup suspend --noflush --nolockfs bad;"
              " echo 0 $(sudo blockdev --getsz /dev/loop7) linear /dev/loop7 0 | sudo dmsetup load bad; sudo dmsetup resume bad; sudo mount /dev/mapper/bad /mnt/small")
        state, checked = remote_check("/mnt/small/j", given)
        result = checked.strip().splitlines()[-1]
        expect(result.startswith("ok") or "Lost" in result, "ошибка устройства, запуск", case, checked)
        say(f"ошибка устройства, {case}: «{last}», ответа нет; устройство вернули: {state}, {result}")
        guest("sudo umount /mnt/small; sudo dmsetup remove bad; sudo losetup -d /dev/loop7; rm /mnt/j/dev.img")


if __name__ == "__main__":
    part = sys.argv[1]
    OUT.mkdir(exist_ok=True)
    log = open(OUT / f"{part}.txt", "w")
    say("начало:", time.strftime("%FT%TZ", time.gmtime()))
    for file in (JOURNAL, pathlib.Path(__file__)):
        say("SHA-256", file.name, hashlib.sha256(file.read_bytes()).hexdigest())
    {"host": host, "measure": measure, "trace": trace, "paced": paced, "vm": vm, "control": control,
     "resets": lambda: expect(resets(int(sys.argv[2]) if len(sys.argv) > 2 else 100)[0] >= 10, "мало сбросов застали запись")}[part]()
    say("конец:", time.strftime("%FT%TZ", time.gmtime()))
    say(f"НЕ СОВПАЛО: {len(failures)}" if failures else "ВСЁ СОВПАЛО")
    sys.exit(bool(failures))
