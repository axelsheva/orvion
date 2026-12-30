"""Нарочные ошибки в reader.py: каждую должны поймать сохранённые образцы и правки.

Запуск: python3 -B records/evidence/orvion-6yc.25/mutations.py docs/d2
Уцелевшая ошибка - дыра набора. Код выхода 1, если она есть или чтение без ошибок не чистое.
"""
import os, sys, types

PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "reader.py")
with open(PATH, encoding="utf-8") as fh: SOURCE = fh.read()

CAUGHT = [  # (что сломано, было, стало)
    # порядок и повторы
    ("единицы карточки без порядка",
     'ORDERED(UNIT, 1, 10000, lambda u: u["unit_id"])', 'LIST(UNIT, 1, 10000)'),
    ("версии пакета без порядка", '("версии", ORDERED(STRING(1, 128), 1, 64))', '("версии", LIST(STRING(1, 128), 1, 64))'),
    ("хранители выдачи без порядка ID", 'ORDERED(PERMIT, 2, 2, key_id)', 'LIST(PERMIT, 2, 2)'),
    ("оценки без порядка", 'ORDERED(GRADE, 0, 8, lambda g: g["запись"])', 'LIST(GRADE, 0, 8)'),
    ("строки истории без порядка", 'ORDERED(HISTORY_ROW, 1, 256, _history_key)', 'LIST(HISTORY_ROW, 1, 256)'),
    ("подписи приёмки без порядка номеров",
     'ORDERED(SNAP_SIG, 1, 100, lambda s: s["номер"])', 'LIST(SNAP_SIG, 1, 100)'),
    ("работы внутреннего списка без порядка",
     'ORDERED(WORK, 1, 1024, lambda w: w["начало"])', 'LIST(WORK, 1, 1024)'),
    ("открытые заказы без порядка", 'ORDERED(JOB, 1, 4096, lambda j: JOB[1](j))', 'LIST(JOB, 1, 4096)'),
    ("списки ID состояния без порядка", 'IDS = lambda hi: ORDERED(KEYID, 0, hi)', 'IDS = lambda hi: LIST(KEYID, 0, hi)'),
    ("времена отметок без порядка", 'ORDERED(TIME, 1, 64)', 'LIST(TIME, 1, 64)'),
    ("два одинаковых участника X", 'need(len(set(v)) == len(v), "порядок")', 'None'),
    ("строки доказательства пересекаются",
     'need(all(a["конец"] <= c["начало"] for a, c in zip(v, v[1:])), "порядок")', 'None'),
    # пределы
    ("10 001 единица в карточке", 'ORDERED(UNIT, 1, 10000,', 'ORDERED(UNIT, 1, 10001,'),
    ("один хранитель выдачи принят", 'ORDERED(PERMIT, 2, 2,', 'ORDERED(PERMIT, 1, 2,'),
    ("9 оценок", 'ORDERED(GRADE, 0, 8,', 'ORDERED(GRADE, 0, 9,'),
    ("трафик 1025 МиБ", 'OPT(U(4, 1, 1024))', 'OPT(U(4, 1, 1025))'),
    ("cpu 0 принят", '("cpu", U32P)', '("cpu", U32)'),
    ("номер просьбы 0 принят", 'CLAIM = (("номер", U32P)', 'CLAIM = (("номер", U32)'),
    ("сумма просьбы о возврате 0 принята", '("сумма", U64P), ("право", H32)], None)', '("сумма", U64), ("право", H32)], None)'),
    ("пустые доказательства победителя", '("доказательства", STRING(1, 65536))', '("доказательства", STRING(0, 65536))'),
    ("H2 раньше H1 + 1200", 'o["H1"] + 1200', 'o["H1"] + 1199'),
    ("три молчавших", '("молчали", IDS(2))', '("молчали", IDS(3))'),
    ("очередь отбора с unit_id 0", '("следующая", U32P)', '("следующая", U32)'),
    ("время на 1 больше", 'U(8, 0, R.TIME)', 'U(8, 0, R.TIME + 1)'),
    # коды
    ("ORDER_ACT принимает отметку о выдаче", 'ORDER_ACT_CODES = (1, 2, 3, 4, 6,', 'ORDER_ACT_CODES = (1, 2, 3, 4, 5, 6,'),
    ("ACT принимает подтверждение входа", 'ACTION(1, 2, 5, 13, 14)', 'ACTION(1, 2, 3, 5, 13, 14)'),
    ("ACT_REFUSE принимает причину 3", 'CODE(4, *range(11, 24))', 'CODE(3, 4, *range(11, 24))'),
    ("REFUSE перевода принимает новые причины",
     '(() if _kind(o) in (1, 2) else tuple(range(11, 24)))', 'tuple(range(11, 24))'),
    ("verdict 24", 'CODE(*range(24))', 'CODE(*range(25))'),
    ("PAY не только Standard", 'CODE(2) if k == 6 else CODE(1, 2, 3)', 'CODE(1, 2, 3)'),
    ("позиция X с кодом 3", 'OP(1), OP(1, 4), POS(4)', 'OP(1), OP(1, 3, 4), POS(4)'),
    ("ключ заказа с позицией права", 'OP(1, 4), POS(4)', 'OP(1, 4), POS(1, 4)'),
    ("job_id с кодом 4", 'JOB, OPID14, ORDERPOS = OP(1),', 'JOB, OPID14, ORDERPOS = OP(1, 4),'),
    ("алгоритм подписи приёмки 0", '("алгоритм", CODE(1)), ("подпись"', '("алгоритм", CODE(0, 1)), ("подпись"'),
    ("класс 5 в карточке", 'NC(*CLASSES[:4])', 'NC(*CLASSES)'),
    ("по_сроку 2 принят", 'NC("отказ", "срок", start=0)', 'NC("отказ", "срок", "иное", start=0)'),
    # версия
    ("intent_v 2", '("intent_v", VER)', '("intent_v", U(2, 1, 2, "версия"))'),
    ("store_v 2", 'RECORD = REC(("store_v", VER)', 'RECORD = REC(("store_v", U(2, 1, 2, "версия"))'),
    ("версия доказательства 2", 'PROOF = REC(("версия", VER)', 'PROOF = REC(("версия", U(2, 1, 2, "версия"))'),
    # связи полей
    ("вердикт: причина не связана с исходом",
     '_cause_fits(o)\n    need(o["вид"]', 'need(o["вид"]'),
    ("вердикт: объём у осмотра",
     'need(o["вид"] == "повтор" or (o["объём"] is None and o["файл"] is None), "связь")', 'None'),
    ("полный ответ: причина не связана с исходом", 'check=_cause_fits)', 'check=None)'),
    ("размер трафика не связан с классом",
     'need((o["размер_трафика"] is not None) == (o["класс"] == "трафик"), "связь")', 'None'),
    ("код позиции X не связан с видом", 'need(o["op_id"]["позиция"]["код"] == (4 if kind == 6 else 1), "связь")', 'None'),
    ("пополнение с b0, Z, W", 'need(o["b0"] == o["Z"] == o["W"] == 0, "связь")', 'None'),
    ("резерв с заказом и карточкой", 'need((o["заказ"] is None) != (o["карточка"] is None), "связь")', 'None'),
    ("PAY в BIND, LINK, DENY", 'need(intent["kind"] != 6, "связь")', 'None'),
    ("PAY во входе «подача»", 'need(o["намерение"]["kind"] != 6, "связь")', 'None'),
    ("ORDER_BIND с ACT", 'check=_only(6)', 'check=_only(6, 4)'),
    ("ACT_ACCEPT с APPEAL", 'check=_only(4)', 'check=_only(4, 5)'),
    ("ACT: PREPARE получателя", 'need(_kind(o) not in (2, 4) or', 'need(_kind(o) not in (2,) or'),
    ("ACT: сумма PREPARE 0 отвергнута", 'U64 if _kind(o) in (2, 4) else U64P', 'U64 if _kind(o) == 2 else U64P'),
    ("«число»: unit_id не связан с назначением", 'need((o[n] == 0) == zero, "связь")', 'None'),
    ("работа с концом не больше начала", 'need(o["конец"] > o["начало"], "связь")', 'None'),
    ("строка доказательства без начало < конец", 'need(o["начало"] < o["конец"], "связь")', 'None'),
    ("назначение не связано с состоянием", 'need((o["назначение"] is not None) == (2 <= state <= 6), "связь")', 'None'),
    ("сдача не связана с состоянием", 'need((o["сдача"] is not None) == (3 <= state <= 6), "связь")', 'None'),
    # выплата и возврат
    ("replay_key PAY не проверен", 'need(o["replay_key"] == pay_replay_key(o), "связь")', 'None'),
    ("replay_key расчёта: номер впереди", 'return f["unit_id"].to_bytes(4, "big") + number + bytes(8)',
     'return number + f["unit_id"].to_bytes(4, "big") + bytes(8)'),
    ("replay_key возврата без нулей впереди", 'return bytes(4) + number + bytes(8)', 'return number + bytes(12)'),
    ("replay_key платы роли: хвост хеша", 'H(0x09, f["ключ"], number)[:16]', 'H(0x09, f["ключ"], number)[16:]'),
    ("просьба о возврате без суммы", '("номер", U32P), ("сумма", U64P), ("право", H32)', '("номер", U32P), ("право", H32)'),
    ("возвраты_открыты как u32", '("возвраты_открыты", U64)', '("возвраты_открыты", U32)'),
    ("нет abort_последнего", '("abort_последнего", U32), ', ''),
    # ответ open_jobs
    ("список: корень комитета не сверен", ' and H(0x14, ROOTS[1](p["корни"])) == root', ''),
    ("список: корень строки не сверен", 'return cur == rows[0]["корень"] and ', 'return '),
    ("список: чужой лист с любым путём",
     'if leaf == path or any(bit(leaf, i) != bit(path, i) for i in range(depth)): return False', 'pass'),
    ("список: конец значения не сверен",
     'if row is None or (end == "значение" and value["конец"] != row["конец"]): return 2',
     'if row is None: return 2'),
    ("список: начало строки не сверено",
     'if row is None or (end == "значение" and value["конец"] != row["конец"]): return 2',
     'if row is not None and end == "значение" and value["конец"] != row["конец"]: return 2'),
    ("список: заказ вне диапазона принят", 'return 3', 'pass'),
    ("список: позиция не ниже начала не проверена", 'if not start <= position < value["конец"]',
     'if not position < value["конец"]'),
    ("список: позиция заказа с кодом права", 'position = b"\\x04" + job["связь"]', 'position = b"\\x01" + job["связь"]'),
    # пересчёт хешей и подписанных байтов
    ("хеш без байта назначения", 'return H(number, data)', 'return R.hashlib.sha256(data).digest()'),
    ("подписанные байты без алгоритма", 'return bytes([purpose, 1]) + gid + data', 'return bytes([purpose]) + gid + data'),
    ("подписанные байты без genesis ID", 'return bytes([purpose, 1]) + gid + data', 'return bytes([purpose, 1]) + data'),
    ("части «данные» без последней", 'data = b"".join(b for _, b in parts)', 'data = b"".join(b for _, b in parts[:-1])'),
    # первый код после последнего
    ("класс допуска 6", '("класс", NC(*CLASSES)), ("режим"', '("класс", NC(*CLASSES, "шестой")), ("режим"'),
    ("класс строки истории 6", '("класс", NC(*CLASSES)), ("a"', '("класс", NC(*CLASSES, "шестой")), ("a"'),
    ("класс ключа истории 6", '("класс", NC(*CLASSES)))),', '("класс", NC(*CLASSES, "шестой")))),'),
    ("режим карточки 4", '("режим", NC(*MODES)), ("критерий_v"', '("режим", NC(*MODES, "4")), ("критерий_v"'),
    ("режим допуска 4", '("режим", NC(*MODES)), ("профиль"', '("режим", NC(*MODES, "4")), ("профиль"'),
    ("job_id с кодом 2", 'JOB, OPID14, ORDERPOS = OP(1),', 'JOB, OPID14, ORDERPOS = OP(1, 2),'),
    ("позиция X с кодом 5", 'OP(1), OP(1, 4), POS(4)', 'OP(1), OP(1, 4, 5), POS(4)'),
    ("позиция заказа с кодом 5", 'OP(1, 4), POS(4)', 'OP(1, 4), POS(4, 5)'),
    ("ключ корня 11", '    6: ("заказ",', '    11: ("одиннадцатый", EMPTY), 6: ("заказ",'),
    ("ключ корня 23", '    6: ("заказ",', '    23: ("двадцать третий", EMPTY), 6: ("заказ",'),
    ("причина вердикта 7", 'CAUSE = NC(*CAUSES, start=0)', 'CAUSE = NC(*CAUSES, "7", start=0)'),
    ("ACT_REFUSE с причиной 24", 'CODE(4, *range(11, 24))', 'CODE(4, *range(11, 25))'),
    ("REFUSE с причиной 24", 'else tuple(range(11, 24))', 'else tuple(range(11, 25))'),
    ("REFUSE с причиной 6", 'codes = (1, 2, 3, 4, 5) +', 'codes = (1, 2, 3, 4, 5, 6) +'),
    ("событие 8", '    1: ("число",', '    8: ("восьмое", EMPTY), 1: ("число",'),
    ("запись реестра 6", '    1: ("список внутренней работы",', '    6: ("шестая", EMPTY), 1: ("список внутренней работы",'),
    ("вид записи 41", '    35: ("ORDER_ACT",', '    41: ("сорок первый", EMPTY), 35: ("ORDER_ACT",'),
    ("вход 22", '    21: ("действие заказа",', '    22: ("двадцать второй", EMPTY), 21: ("действие заказа",'),
    ("вид намерения 7", 'CODE(1, 2, 3, 4, 5, 6)), _intent_fields', 'CODE(1, 2, 3, 4, 5, 6, 7)), _intent_fields'),
    ("повод выплаты 4", '3: ("возврат", EMPTY)})', '3: ("возврат", EMPTY), 4: ("четвёртый", EMPTY)})'),
    ("priority 4", 'CODE(1, 2, 3)), ("mode"', 'CODE(1, 2, 3, 4)), ("mode"'),
    ("mode намерения 2", '("mode", CODE(1)), ("protection_v"', '("mode", CODE(1, 2)), ("protection_v"'),
    ("назначение числа 5", '("назначение", NC(*PURPOSES))', '("назначение", NC(*PURPOSES, "5"))'),
    ("вид отметки события 3", 'NC("проверять всё", "запрет")', 'NC("проверять всё", "запрет", "3")'),
    ("вид отметки реестра 5", '("вид", NC(*MARKS)), ("заказ"', '("вид", NC(*MARKS, "5")), ("заказ"'),
    ("вид ключа отметок 5", '("вид", NC(*MARKS)))),', '("вид", NC(*MARKS, "5")))),'),
]


def failures(directory, old=None, new=None):
    source = SOURCE
    if old is not None:
        assert source.count(old) == 1, f"место не одно: {old}"
        source = source.replace(old, new)
    module = types.ModuleType("mutant"); module.__file__ = PATH
    code = compile(source, "mutant", "exec")   # синтаксическая ошибка в подмене - ошибка списка, не поимка
    try:
        exec(code, module.__dict__)
        return module.run(directory)[-1]
    except Exception as e:     # падение на образцах тоже значит, что ошибка замечена
        return [f"падение {type(e).__name__}: {e}"]


def main():
    directory = sys.argv[1]
    clean = failures(directory)
    print(f"без ошибок: расхождений {len(clean)}")
    survived = 0
    for title, old, new in CAUGHT:
        bad = failures(directory, old, new)
        survived += not bad
        print(f"{'поймана' if bad else 'УЦЕЛЕЛА'} ({len(bad)}): {title}" + (f"\n    {bad[0][:150]}" if bad else ""))
    print(f"итого: ошибок {len(CAUGHT)}, поймано {len(CAUGHT) - survived}, уцелело {survived}")
    return 1 if survived or clean else 0


if __name__ == "__main__":
    sys.exit(main())
