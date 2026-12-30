"""Опыт orvion-x09.85: журнал узла прямо на диске Mac, без виртуальной машины и прав администратора.

Рядом лежат journal (программа опыта orvion-x09.82), calls.dylib (из calls.c) и stand.py из orvion-x09.82.
python3 mac.py calls   — порядок вызовов, намеренные ошибки, остановки, рваные записи, ошибки по заказу, порча
python3 mac.py full    — полный диск на образе APFS
python3 mac.py measure — три серии по 1 000 групп и серия с первой группой; python3 mac.py paced — 500 групп с паузами
Вывод каждой части лежит в out/<часть>.txt. Код выхода 0 — всё совпало с ожиданием.
"""
import collections, hashlib, os, pathlib, re, shutil, subprocess, sys, time

HERE = pathlib.Path(__file__).resolve().parent
sys.path[:0] = [str(HERE), str(HERE.parent / "orvion-x09.82")]
sys.dont_write_bytecode = True
import stand
from stand import answers_of, expect, fresh, journal, say, verdict

stand.JOURNAL, stand.WORK, stand.OUT = HERE / "journal", HERE / "work", HERE / "out"
WORK = stand.WORK
ERRORS = [("create", 28), ("write", 5), ("write", 28), ("fullfsync", 5), ("rename", 5), ("unlink", 5)]
NAMES = {5: "EIO", 28: "ENOSPC"}
# Порядок тот же, что в Linux: обе фиксации на Mac — F_FULLFSYNC.
ORDER, SPARE_ORDER = ([re.sub(r"^(fdatasync|fsync) ", "fullfsync ", step).replace("openat ", "create ") for step in steps]
                      for steps in (stand.ORDER, stand.SPARE_ORDER))


def traced(*args, **env):
    """Запуск с перехватом вызовов. Ответ — код, вывод и строки трассы: вызов, файл, подробность, поток."""
    code, text = journal(*args, **{"DYLD_INSERT_LIBRARIES": HERE / "calls.dylib", "CALLS": WORK / "trace", "CALLS_IN": f"{WORK}/", **env})
    return code, text, [line.split("\t") for line in (WORK / "trace").read_text().splitlines()]


def order(**env):
    fresh()
    code, text, trace = traced("write", WORK / "j", 1, 1, **env)
    assert code == 0 and trace, text
    found = {"main": [], "spare": []}
    for call, path, more, thread, *_ in trace:
        name, out = pathlib.Path(more if call == "rename" else path).name, found[thread]
        if name == "lock":
            continue
        step = f"{call} " + ("SNAPSHOT" if call == "rename" and name.startswith("snapshot-") else re.sub(r"0*(\d+)$", r"\1", name))
        if not (call == "write" and out and out[-1] == step):
            out.append(step)
    # Следующую заготовку начинают после обеих групп смены части.
    rows = [(line[0], pathlib.Path(line[1]).name) for line in trace]
    begin, second = rows.index(("rename", stand.SPARE)), [i for i, row in enumerate(rows) if row == ("create", stand.SPARE)][-1]
    later = rows[begin:second].count(("fullfsync", "boundary-b")) >= 2  # поток стартует не сразу
    # Снимок после смены части не ждёт конца заготовки: 16 МиБ пишутся дольше, чем начинается следующий вызов.
    synced = [i for i, line in enumerate(trace) if line[0] == "fullfsync" and line[3] == "spare"][-1:]
    beside = not synced or rows.index(("create", "snapshot.tmp")) < synced[0]
    return found["main"], found["spare"], (later, beside), collections.Counter((call, pathlib.Path(path).name) for call, path, *_ in trace)


def calls():
    stand.base()
    found, spare, later, counts = order()
    for step in found:
        say("  ", step)
    say("  другой поток:", *(f"{step};" for step in spare))
    expect(spare == SPARE_ORDER and later == (True, True), "порядок вызовов заготовки", spare, later)
    say("следующую заготовку начинают после группы, её конца не ждут:", *later)
    expect(found == ORDER, "порядок вызовов", [pair for pair in zip(found, ORDER) if pair[0] != pair[1]][:3], len(found), len(ORDER))
    say(f"порядок: {len(found)} действий, как в ADR 0003, каждая фиксация — F_FULLFSYNC:", found == ORDER)
    for name, env in (("нет фиксации записей", {"SKIP": "records"}), ("нет фиксации каталога", {"SKIP": "dir"}), ("нет фиксации заготовки", {"SKIP": "spare"}),
                      ("fsync вместо F_FULLFSYNC", {"WEAK": 1})):
        caught = order(**env)[:2] != (ORDER, SPARE_ORDER)  # ожидание фиксации сверяет стенд Linux: здесь трасса пишется до вызова
        expect(caught, "сверка не заметила намеренную ошибку:", name)
        say(f"намеренная ошибка «{name}»:", "поймана" if caught else "ПРОПУЩЕНА")
    # Новый журнал: каталог фиксируют в папке над ним раньше, чем в нём появятся файлы.
    code, text, trace = traced("write", WORK / "new", 1, 1, CALLS_IN=WORK)
    first = code == 0 and trace[0][:2] == ["fullfsync", str(WORK)]
    expect(first, "папка над новым журналом не зафиксирована", trace[:2])
    say("новый журнал, первой фиксируют папку над ним:", first)
    kinds = collections.Counter()
    for (call, _), count in counts.items():
        kinds[call] += count
    say("вызовов:", dict(kinds))
    for call in ("create", "write", "fullfsync", "rename", "unlink"):
        expect(kinds[call], "стенд не видит вызов", call)

    # Остановка перед каждым вызовом. Перед следующим вызовом — это и есть после прежнего.
    states = collections.Counter()
    for (call, name), count in counts.items():
        for n in range(1, count + 1):
            given = fresh()
            code, text, trace = traced("write", WORK / "j", 1, 1, KILL_AT=f"{call}:{name}:{n}")
            expect(code == -9 and trace[-1][0] == call and trace[-1][1].endswith(f"/{name}"), "остановка не сработала", call, name, n, code)
            states[verdict(f"остановка {call} {name} {n}", given + answers_of(text))] += 1
            expect(not (WORK / "j/snapshot.tmp").exists(), "недописанный снимок остался", call, name, n)
    say("остановок процесса:", sum(states.values()), "что застали:", dict(states))

    torn = 0
    while True:
        given = fresh()
        code, text = journal("write", WORK / "j", 1, 1, TORN=torn + 1)
        if "done" in text:
            break
        torn += 1
        verdict(f"рваная запись {torn}", given + answers_of(text))
    expect(torn, "рваных записей нет")
    say("рваных записей:", torn)

    errors, late = collections.Counter(), 0
    for (call, name), count in counts.items():
        for error in (error for kind, error in ERRORS if kind == call):
            for n in range(1, count + 1):
                given = fresh()
                code, text, trace = traced("write", WORK / "j", 1, 1, FAIL_AT=f"{call}:{name}:{n}:{error}")
                at = next(i for i, line in enumerate(trace) if line[-1] == "INJECTED")
                # Правило только для главного потока: заготовка при отказе дописывается.
                after = [line for line in trace[at + 1:] if line[3] == "main"]
                if trace[at][3] == "spare" and n == 2:
                    # Вторая заготовка: части 4 запуск не дождался, ошибки никто не видит, принятое цело.
                    good, late = code == 0 and "done" in text, late + 1
                else:
                    good = code == 1 and "error" in text and not after
                if trace[at][3] == "spare":
                    expect(not (WORK / "j" / stand.SPARE).exists(), "недописанная заготовка держит место", call, n)
                expect(good, "ошибка", call, name, n, code, text.strip()[-100:], after[:2])
                verdict(f"ошибка {call} {name} {error} {n}", given + answers_of(text))
                errors[f"{call} {NAMES[error]}"] += 1
    say("ошибок по заказу:", dict(errors), "— после каждой ни ответа, ни вызова главного потока,",
        f"кроме {late} ошибок второй заготовки: её никто не ждал, работа закончена")

    # На каждый байт журнал открывают заново. Порчу читают из файла, поэтому фиксации здесь пропущены.
    shutil.rmtree(WORK)
    WORK.mkdir()
    journal("write", WORK / "small", 5, 2)
    code, text = journal("damage", WORK / "small", SKIP="all")
    expect(code == 0, "порча", text)
    say(text.strip())
    shutil.rmtree(WORK)


def full():
    shutil.rmtree(WORK, ignore_errors=True)
    WORK.mkdir()
    answers, small = WORK / "answers.txt", WORK / "small"
    small.mkdir()

    def check(given):
        answers.write_text(given)
        state = journal("peek", small / "j")[1].strip()
        return state, journal("check", small / "j", answers)[1].strip().splitlines()[-1]

    # Часть с копией (clone): APFS пишет в неё на новое место. Снимок Time Machine не проверен, от него ждём того же.
    # Поэтому запас внутри готовой части пропадает, и на полном диске запуск может отказать, пока место не освободят.
    # Место от удалённой заготовки ему иногда хватает, иногда нет: APFS отдаёт его не сразу. Данные целы в обоих случаях.
    # Снимок журнала: место кончается перед первой записью в его файл. Файл уже создан, запуск обязан его убрать.
    stand.base()
    for case, copied in (("обычная часть", False), ("часть с копией", True), ("снимок журнала", False)):
        subprocess.run(["hdiutil", "create", "-quiet", "-size", "400m", "-fs", "APFS", "-volname", "orvion-x0985", WORK / "small.dmg"], check=True)
        subprocess.run(["hdiutil", "attach", "-quiet", "-nobrowse", "-mountpoint", small, WORK / "small.dmg"], check=True)
        try:
            if case == "снимок журнала":
                subprocess.run(["cp", "-R", WORK / "base", small / "j"], check=True)
                given = (WORK / "base.txt").read_text()
                text, trace = traced("write", small / "j", 1, 1, FULL_AT="write:snapshot.tmp:1", FULL_FILE=small / "fill")[1:]
                last = [line for line in trace if line[3] == "main"][-1]
                expect(last[1].endswith("/snapshot.tmp") and "part 3" in text, case, "не та точка", last)
            else:
                given = answers_of(journal("write", small / "j", 1, 3)[1])
                if copied:
                    subprocess.run(["cp", "-c", small / "j/part-000000000001", small / "copy"], check=True)
                with open(small / "fill", "wb", buffering=0) as file:
                    for size in (1 << 20, 4096):
                        try:
                            while True:
                                file.write(b"\1" * size)
                        except OSError as error:
                            assert error.errno == 28, error
                text = journal("write", small / "j", 2, 1000)[1]
            given += answers_of(text)
            inside, last = text.count("answer"), text.strip().splitlines()[-1]
            expect(last.startswith("error Disk") and "StorageFull" in last and (inside > 0 or copied), case, inside, last)
            state, checked = check(given)
            expect(state.split()[0] == "unfinished=snapshot" or case != "снимок журнала", case, "недописанного снимка не было", state)
            expect(checked.startswith("ok") or copied and "StorageFull" in checked, case, "запуск на полном диске", state, checked)
            say(f"полный диск, {case}: принято групп {inside}, затем «{last}»; запуск на полном диске: {state}, «{checked}»")
            (small / "fill").unlink()
            state, checked = check(given)
            expect(checked.startswith("ok"), case, "запуск после освобождения", state, checked)
            given += answers_of(journal("check", small / "j", answers)[1])
            text = journal("write", small / "j", 3, 60)[1]
            state, after = check(given + answers_of(text))
            expect("done" in text and after.startswith("ok"), case, "место освободили", text[-200:], after)
            expect(not (small / "j/snapshot.tmp").exists(), case, "недописанный снимок остался")
            say(f"  место освободили: запуск «{checked}», журнал пишет дальше: «{after}»")
        finally:
            subprocess.run(["hdiutil", "detach", "-quiet", "-force", small], check=True)
            (WORK / "small.dmg").unlink()
    shutil.rmtree(WORK)


if __name__ == "__main__":
    part = sys.argv[1]
    stand.OUT.mkdir(exist_ok=True)
    stand.log = open(stand.OUT / f"{part}.txt", "w")
    say("начало:", time.strftime("%FT%TZ", time.gmtime()))
    for name in ("journal", "calls.dylib", "stand.py", "mac.py"):
        say("SHA-256", name, hashlib.sha256((HERE / name).read_bytes()).hexdigest())
    {"calls": calls, "full": full, "measure": stand.measure, "paced": stand.paced}[part]()
    say("конец:", time.strftime("%FT%TZ", time.gmtime()))
    say(f"НЕ СОВПАЛО: {len(stand.failures)}" if stand.failures else "ВСЁ СОВПАЛО")
    sys.exit(bool(stand.failures))
