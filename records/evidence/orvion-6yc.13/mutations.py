"""Нарочные ошибки в reader.py: каждую должны поймать сохранённые образцы и правки.

Запуск: python3 -B records/evidence/orvion-6yc.13/mutations.py docs/d2
Уцелевшая ошибка - дыра набора. Код выхода 1, если она есть или чтение без ошибок не чистое.
"""
import os, sys, types

PATH = os.path.join(os.path.dirname(os.path.abspath(__file__)), "reader.py")
with open(PATH, encoding="utf-8") as fh: SOURCE = fh.read()

CAUGHT = [  # (что сломано, было, стало)
    ("нет проверки порядка списка «запись»",
     '("запись", LIST(KEY_NAME, 0, 64, order=lambda x: x))', '("запись", LIST(KEY_NAME, 0, 64))'),
    ("имя может стоять в обоих списках", 'need(not set(o["чтение"]) & set(o["запись"]), "порядок")', 'None'),
    ("нет общего предела 64 имён", 'need(len(o["чтение"]) + len(o["запись"]) <= 64, "предел")', 'None'),
    ("имя раздела до 32 символов", 'SECTION_NAME = LABEL_(16)', 'SECTION_NAME = LABEL_(32)'),
    ("нет связи «тронутый ключ объявлен»", 'need(k["имя"] in allowed, "связь")', 'None'),
    ("записанный ключ можно объявить чтением",
     'call["запись"] if k["что"][0] != "прочитан" else call["чтение"] + call["запись"]', 'call["чтение"] + call["запись"]'),
    ("нет связи «расход не больше предела»", 'need(o["расход"] <= call["предел"], "связь")', 'None'),
    ("нет предела 65 536 байт записанного", 'need(size <= 65536, "предел")', 'None'),
    ("нет предела 4 096 байт событий", 'need(sum(map(len, o["события"])) <= 4096, "предел")', 'None'),
    ("код ошибки не только у PROGRAM", 'need(o["код"] == 0 or o["причина"] == 9, "связь")', 'None'),
    ("нет связи расхода с причиной отказа", 'need((o["расход"] == 0) == (o["причина"] in (2, 6)), "связь")', 'None'),
    ("вызов со стороны получателя принят",
     'need(not _is_call(o) or o["сторона"] == 1, "связь")', 'None'),
    ("сумма PREPARE вызова обязана быть больше 0", 'U64 if _is_call(o) else U64P', 'U64P'),
    ("предел расхода на 1 больше", '("предел", U(8, 1, GAS))', '("предел", U(8, 1, GAS + 1))'),
    ("abi_v вызова 0 принят", '("abi_v", U(2, 1))', '("abi_v", U(2, 0))'),
    ("версия ABI даёт «предел», а не «версия»", '("abi_v", VER), ("функции"', '("abi_v", U(2, 1, 1)), ("функции"'),
    ("имя ключа 129 байт", 'KEY_NAME = STRING(1, 128)', 'KEY_NAME = STRING(1, 129)'),
    ("нуль внутри имени раздела", 'name = s.rstrip(b"\\0")', 'name = s.split(b"\\0")[0]'),
    ("неверный номер записи CALL", '33: ("CALL",', '35: ("CALL",'),
    ("неверный номер входа «версия раздела»", '20: ("версия раздела", REC(("позиция"', '21: ("версия раздела", REC(("позиция"'),
    ("неверный номер ключа «версия контракта»", '20: ("версия контракта"', '19: ("версия контракта"'),
    ("неверный номер причины PROGRAM", 'CODE(2, 6, 7, 8, 9, 10)', 'CODE(2, 6, 7, 8, 11, 10)'),
    ("verdict без 10", 'CODE(*range(11))', 'CODE(*range(10))'),

    # бывшие дыры первой редакции образцов
    ("нет проверки порядка списка «чтение»",
     '("чтение", LIST(KEY_NAME, 0, 64, order=lambda x: x))', '("чтение", LIST(KEY_NAME, 0, 64))'),
    ("имена функций ABI сравнены без байта длины", 'order=lambda f: LABEL[1](f["имя"])', 'order=lambda f: f["имя"]'),
    ("удалённые имена не входят в 65 536", 'if what != "прочитан": size', 'if what == "записан": size'),
    ("REFUSE принимает причину 6", 'CODE(1, 2, 3, 4, 5)), ("остатки"', 'CODE(1, 2, 3, 4, 5, 6)), ("остатки"'),
    ("CALL_REFUSE принимает причину 11", 'CODE(2, 6, 7, 8, 9, 10)', 'CODE(2, 6, 7, 8, 9, 10, 11)'),
    ("пустое доказательство принято", 'OPT(STRING(1, 65536))', 'OPT(STRING(0, 65536))'),
    ("результат 4 097 байт принят", 'OPT(STRING(0, 4096))', 'OPT(STRING(0, 4097))'),
    ("65 тронутых ключей", 'LIST(TOUCHED, 0, 64,', 'LIST(TOUCHED, 0, 65,'),
    ("позиция раздела с кодом 1", 'CODE(3)), ("контракт"', 'CODE(1, 3)), ("контракт"'),
    ("проверки «64 вместе» и «в обоих списках» переставлены",
     'need(len(o["чтение"]) + len(o["запись"]) <= 64, "предел"),\n'
     '                     need(not set(o["чтение"]) & set(o["запись"]), "порядок")',
     'need(not set(o["чтение"]) & set(o["запись"]), "порядок"),\n'
     '                     need(len(o["чтение"]) + len(o["запись"]) <= 64, "предел")'),
    # правила новой редакции и прочие прежние пробы
    ("пустое событие отвергнуто", 'LIST(STRING(0, 4096), 0, 4096)', 'LIST(STRING(1, 4096), 0, 4096)'),
    ("пустой результат отвергнут", 'OPT(STRING(0, 4096))', 'OPT(STRING(1, 4096))'),
    ("порядок «чтения» сначала по длине имени",
     '("чтение", LIST(KEY_NAME, 0, 64, order=lambda x: x))', '("чтение", LIST(KEY_NAME, 0, 64, order=lambda x: (len(x), x)))'),
    ("65 имён в «чтении»", '("чтение", LIST(KEY_NAME, 0, 64,', '("чтение", LIST(KEY_NAME, 0, 65,'),
    ("PREPARE перевода с суммой 0 принят", 'U64 if _is_call(o) else U64P', 'U64'),
]


def failures(directory, old=None, new=None):
    source = SOURCE
    if old is not None:
        assert source.count(old) == 1, f"место не одно: {old}"
        source = source.replace(old, new)
    module = types.ModuleType("mutant"); module.__file__ = PATH
    try:
        exec(compile(source, "mutant", "exec"), module.__dict__)
        return module.run(directory)[3]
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
