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
ORDER = [re.sub(r"^(fdatasync|fsync) ", "fullfsync ", step).replace("openat ", "create ") for step in stand.ORDER]


def traced(*args, **env):
    """Запуск с перехватом вызовов. Ответ — код, вывод и строки трассы: вызов, файл, подробность."""
    code, text = journal(*args, **{"DYLD_INSERT_LIBRARIES": HERE / "calls.dylib", "CALLS": WORK / "trace", "CALLS_IN": f"{WORK}/", **env})
    return code, text, [line.split("\t") for line in (WORK / "trace").read_text().splitlines()]


def order(**env):
    fresh()
    code, text, trace = traced("write", WORK / "j", 1, 1, **env)
    assert code == 0 and trace, text
    out = []
    for call, path, more, *_ in trace:
        name = pathlib.Path(path).name
        if name == "lock":
            continue
        step = f"{call} " + ("SNAPSHOT" if call == "rename" and "/snapshot-" in more else re.sub(r"0*(\d+)$", r"\1", name))
        if not (call == "write" and out and out[-1] == step):
            out.append(step)
    return out, collections.Counter(call for call, *_ in trace)


def calls():
    stand.base()
    found, counts = order()
    for step in found:
        say("  ", step)
    expect(found == ORDER, "порядок вызовов", [pair for pair in zip(found, ORDER) if pair[0] != pair[1]][:3], len(found), len(ORDER))
    say(f"порядок: {len(found)} действий, как в ADR 0003, каждая фиксация — F_FULLFSYNC:", found == ORDER)
    for name, env in (("нет фиксации записей", {"SKIP": "records"}), ("нет фиксации каталога", {"SKIP": "dir"}),
                      ("fsync вместо F_FULLFSYNC", {"WEAK": 1})):
        caught = order(**env)[0] != ORDER
        expect(caught, "сверка не заметила намеренную ошибку:", name)
        say(f"намеренная ошибка «{name}»:", "поймана" if caught else "ПРОПУЩЕНА")
    # Новый журнал: каталог фиксируют в папке над ним раньше, чем в нём появятся файлы.
    code, text, trace = traced("write", WORK / "new", 1, 1, CALLS_IN=WORK)
    first = code == 0 and trace[0][:2] == ["fullfsync", str(WORK)]
    expect(first, "папка над новым журналом не зафиксирована", trace[:2])
    say("новый журнал, первой фиксируют папку над ним:", first)
    say("вызовов:", dict(counts))
    for call in ("create", "write", "fullfsync", "rename", "unlink"):
        expect(counts[call], "стенд не видит вызов", call)

    # Остановка перед каждым вызовом. Перед следующим вызовом — это и есть после прежнего.
    states = collections.Counter()
    for call, count in counts.items():
        for n in range(1, count + 1):
            given = fresh()
            code, text, trace = traced("write", WORK / "j", 1, 1, KILL_AT=f"{call}:{n}")
            expect(code == -9 and trace[-1][0] == call, "остановка не сработала", call, n, code)
            states[verdict(f"остановка {call} {n}", given + answers_of(text))] += 1
            expect(not (WORK / "j/snapshot.tmp").exists(), "недописанный снимок остался", call, n)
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

    errors = collections.Counter()
    for call, error in ERRORS:
        for n in range(1, counts[call] + 1):
            given = fresh()
            code, text, trace = traced("write", WORK / "j", 1, 1, FAIL_AT=f"{call}:{n}:{error}")
            at = next(i for i, line in enumerate(trace) if line[-1] == "INJECTED")
            expect(code == 1 and "error" in text and at == len(trace) - 1, "ошибка", call, n, code, text.strip()[-100:], trace[at + 1:][:2])
            verdict(f"ошибка {call} {error} {n}", given + answers_of(text))
            errors[f"{call} {NAMES[error]}"] += 1
    say("ошибок по заказу, после каждой ни ответа, ни вызова:", dict(errors))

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
    # Поэтому запас внутри готовой части пропадает, и на полном диске журнал не запускается, пока место не освободят.
    # Снимок журнала: место кончается перед первой записью в его файл. Файл уже создан, запуск обязан его убрать.
    stand.base()
    fresh()
    writes = [path for call, path, *_ in traced("write", WORK / "j", 1, 1)[2] if call == "write"]
    before = next(n for n, path in enumerate(writes, 1) if path.endswith("/snapshot.tmp"))
    for case, copied in (("обычная часть", False), ("часть с копией", True), ("снимок журнала", False)):
        subprocess.run(["hdiutil", "create", "-quiet", "-size", "400m", "-fs", "APFS", "-volname", "orvion-x0985", WORK / "small.dmg"], check=True)
        subprocess.run(["hdiutil", "attach", "-quiet", "-nobrowse", "-mountpoint", small, WORK / "small.dmg"], check=True)
        try:
            if case == "снимок журнала":
                subprocess.run(["cp", "-R", WORK / "base", small / "j"], check=True)
                given = (WORK / "base.txt").read_text()
                text, trace = traced("write", small / "j", 1, 1, FULL_AT=f"write:{before}", FULL_FILE=small / "fill")[1:]
                expect(trace[-1][1].endswith("/snapshot.tmp") and "part 3" in text, case, "не та точка", trace[-1])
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
            expect(last.startswith("error Disk") and "StorageFull" in last and (inside == 0) == copied, case, inside, last)
            state, checked = check(given)
            expect(state == "unfinished=snapshot" or case != "снимок журнала", case, "недописанного снимка не было", state)
            expect("StorageFull" in checked if copied else checked.startswith("ok"), case, "запуск на полном диске", state, checked)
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
    for name in ("journal", "calls.dylib"):
        say("SHA-256", name, hashlib.sha256((HERE / name).read_bytes()).hexdigest())
    {"calls": calls, "full": full, "measure": stand.measure, "paced": stand.paced}[part]()
    say("конец:", time.strftime("%FT%TZ", time.gmtime()))
    say(f"НЕ СОВПАЛО: {len(stand.failures)}" if stand.failures else "ВСЁ СОВПАЛО")
    sys.exit(bool(stand.failures))
