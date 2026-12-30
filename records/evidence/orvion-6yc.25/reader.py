"""Вторая программа чтения и записи байтов заказа, спора и рынка (docs/d2/format-market.md).

Кодек написан по тексту описания, формата ядра и вызова до того, как открыты образцы этой задачи,
и без author.py. Комбинаторы с видами отказа и записи вызова взяты из второго читателя вызова
(orvion-6yc.13/reader.py), а тот берёт типы ядра из orvion-x09.5/reader.py.
После образцов добавлен только прогон по файлам; кодек не менялся.

Запуск: python3 -B records/evidence/orvion-6yc.25/reader.py docs/d2
Код выхода 1 при любом расхождении или если пар «правка, ответ» или ответов open_jobs нет.
"""
import importlib.util, json, os, sys

_spec = importlib.util.spec_from_file_location(
    "call_reader", os.path.join(os.path.dirname(os.path.abspath(__file__)), "../orvion-6yc.13/reader.py"))
C = importlib.util.module_from_spec(_spec); _spec.loader.exec_module(C)
R, No, need, take = C.R, C.No, C.need, C.take
U, B, CODE, OPT, LIST, REC, VAR, STRING, LABEL = C.U, C.B, C.CODE, C.OPT, C.LIST, C.REC, C.VAR, C.STRING, C.LABEL
dec, enc = C.dec, C.enc
H = R.H

H32, B16, B33 = C.H32, C.B16, B(33)
U16P, U32, U32P = U(2, 1), U(4), U(4, 1)
U64, U64P, VER, TIME = C.U64, C.U64P, C.VER, U(8, 0, R.TIME)
EMPTY = REC()


def NC(*names, start=1):
    """Код, значение которого - имя из таблицы."""
    by_code = dict(enumerate(names, start))
    by_name = {n: c for c, n in by_code.items()}
    def r(b, p):
        c, p = CODE(*by_code)[0](b, p)
        return by_code[c], p
    return r, lambda v: bytes([by_name[v]])


def ORDERED(t, lo, hi, key=lambda x: x):
    return LIST(t, lo, hi, order=key)


def CHECKED(t, check):
    def r(b, p):
        v, p = t[0](b, p)
        check(v)
        return v, p
    return r, t[1]


def ELSE(cases, other):
    """Вариант: свои коды из cases, остальные читает прежний тип."""
    mine = VAR(cases)
    names = {n for n, _ in cases.values()}
    def r(b, p):
        need(p < len(b), "обрыв")
        return (mine if b[p] in cases else other)[0](b, p)
    return r, lambda v: (mine if v[0] in names else other)[1](v)


# ---- значения
def POS(*codes):
    """Позиция: код 1 - право, код 4 (заказ) - связь из job_id."""
    def r(b, p):
        c, p = CODE(*codes)[0](b, p)
        s, p = take(b, p, 32)
        return {"код": c, ("связь" if c == 4 else "право"): s}, p
    return r, lambda v: bytes([v["код"]]) + v["связь" if v["код"] == 4 else "право"]


def OP(*codes):
    return REC(("позиция", POS(*codes)), ("связь", H32))


JOB, OPID14, ORDERPOS = OP(1), OP(1, 4), POS(4)
KEYID = H32
REF = REC(("комитет", LABEL), ("блок", H32), ("место", U(4, 0, 65534)))
PERMIT = C.PERMIT
CLASSES = ("Blender", "инференс", "хранение", "трафик", "внутренняя работа")
MODES = ("Public", "Encrypted", "Confidential")
MARKS = ("проверять всё", "доступ", "ложный вердикт", "запрет")
CAUSES = ("нет", "критерий", "формат", "размер", "номер", "файл недоступен", "вход недоступен")
CAUSE = NC(*CAUSES, start=0)


def key_id(permit):
    return H(0x04, bytes([permit["алгоритм"]]), permit["ключ"])


LIMITS = REC(("cpu", U32P), ("gpu", U32), ("память", U32P), ("диск", U32), ("сеть", U32), ("время", U32P),
             ("результат", U32P))


def _sealed(o):
    need(o["H2"] >= o["H1"] + 1200, "связь")


SEALED = REC(("контракт", B16), ("раздел", C.SECTION_NAME), ("создатель", H32), ("H1", U64P), ("H2", U64),
             check=_sealed)


def _terms(o):
    need((o["размер_трафика"] is not None) == (o["класс"] == "трафик"), "связь")


TERMS = REC(("класс", NC(*CLASSES[:4])), ("размер_трафика", OPT(U(4, 1, 1024))), ("ступени", U32P), ("образ", H32),
            ("версии", H32), ("профиль", LABEL), ("пределы", LIMITS), ("режим", NC(*MODES)), ("критерий_v", U16P),
            ("критерий", H32), ("q", U64P), ("c1", U64), ("c2", U64), ("phi", U64), ("t", U64), ("история", U32),
            ("L", U64P), ("K", U64P), ("D", U64P), ("S", U64P), ("C", U64P), ("закрытый", OPT(SEALED)),
            ("возврат", H32), check=_terms)
UNIT = REC(("unit_id", U32P), ("вход", H32), ("объём", U32P))
CARD = REC(("условия", TERMS), ("единицы", ORDERED(UNIT, 1, 10000, lambda u: u["unit_id"])))

PACKAGE = REC(("соль", H32),
              ("входы", ORDERED(REC(("unit_id", U32P), ("файл", H32), ("размер", U64)), 1, 10000,
                                lambda x: x["unit_id"])),
              ("образ", REC(("файл", H32), ("размер", U64))),
              ("версии", ORDERED(STRING(1, 128), 1, 64)), ("критерий", STRING(1, 65536)),
              ("письмо", OPT(REC(("адрес", STRING(1, 256)), ("ключ", STRING(1, 4096))))))

# ---- действия участников
ADMISSION = REC(("класс", NC(*CLASSES)), ("режим", NC(*MODES)), ("профиль", LABEL), ("пределы", LIMITS),
                ("срок", TIME), ("свидетельство", H32), ("эмитент", PERMIT))
HISTORY = REC(("a", U32), ("b", U32), ("v", U32), ("h", OPT(U32P)), ("время", TIME), ("источник", REF))


def _cause_fits(o):
    need((o["причина"] == "нет") == (o["исход"] == "верно"), "связь")


def _verdict(o):
    _cause_fits(o)
    need(o["вид"] == "повтор" or (o["объём"] is None and o["файл"] is None), "связь")


GRADE = REC(("запись", U64P), ("файл", NC("прошёл", "не прошёл", "не показан", "не оценивал")),
            ("сравнение", NC("следует", "не следует", "не проверил")))
ANSWER = REC(("исход", NC("верно", "неверно")), ("причина", CAUSE), ("файл", OPT(H32)),
             ("оценки", ORDERED(GRADE, 0, 8, lambda g: g["запись"])), check=_cause_fits)

UNIT_TRY = (("unit_id", U32P), ("попытка", U32P))
CLAIM = (("номер", U32P), ("право", H32))
ACCESS_FIELDS = REC(*UNIT_TRY, ("хеш", H32), ("размер", U64P))   # что подписывает действие 18

ACTIONS = {
    1: ("заявка", [("номер", U32P), ("p", U64P), ("tau", U64P), ("k", U32P), ("срок", U64P), ("допуск", ADMISSION),
                   ("справка", OPT(HISTORY)), ("право", H32), ("вход", OPT(U64))], None),
    2: ("освобождение", [*UNIT_TRY], None),
    3: ("подтверждение входа", [("карта", H32)], None),
    4: ("сдача", [*UNIT_TRY, ("итог", NC("результат", "вход неверен")), ("хеш", H32), ("размер", U64P),
                  ("подписано", OPT(U64P)), ("доступность", ORDERED(PERMIT, 2, 2, key_id))], None),
    5: ("отметка о выдаче", [("unit_id", U32P)], None),
    6: ("вердикт", [*UNIT_TRY, ("исход", NC("верно", "расхождение")), ("вид", NC("осмотр", "повтор")),
                    ("профиль", LABEL), ("критерий_v", U16P), ("объём", OPT(U32P)), ("причина", CAUSE),
                    ("файл", OPT(H32))], _verdict),
    7: ("возражение", [*UNIT_TRY], None),
    8: ("обязательство", [*UNIT_TRY, ("обязательство", H32)], None),
    9: ("раскрытие", [*UNIT_TRY, ("ответ", ANSWER), ("случайное", H32)], None),
    10: ("просьба о расчёте", [("unit_id", U32P), *CLAIM], None),
    11: ("просьба о плате", [*CLAIM], None),
    12: ("просьба об остатке", [*CLAIM], None),
    13: ("закрытие", [], None),
    14: ("право возврата", [("право", H32)], None),
    15: ("победитель", [("ставка", H32), ("tau", U64P), ("право", H32), ("допуск", ADMISSION),
                        ("доказательства", STRING(1, 65536))], None),
    16: ("апелляция", [*UNIT_TRY, ("кто", NC("исполнитель", "проверяющий"))], None),
}
ACTION_BODY = {name: REC(*fields, check=check) for name, fields, check in ACTIONS.values()}


def ACTION(*codes):
    """Подписанное действие своего места: код, поля, разрешение. Чужой код - `код`."""
    def signed(name, body):
        def r(b, p):
            o, p = body[0](b, p)
            o["разрешение"], p = PERMIT[0](b, p)
            return o, p
        return name, (r, lambda v: body[1](v) + PERMIT[1](v["разрешение"]))
    return VAR({c: signed(ACTIONS[c][0], ACTION_BODY[ACTIONS[c][0]]) for c in codes})


ORDER_ACT_CODES = (1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 15)
ORDER_ACTION = ACTION(*ORDER_ACT_CODES)
ANY_ACTION = ACTION(*ACTIONS)


# ---- намерения
CAUSE_OF_PAY = VAR({1: ("расчёт", REC(("unit_id", U32P))), 2: ("плата роли", REC(("ключ", KEYID))),
                    3: ("возврат", EMPTY)})


def pay_replay_key(o):
    what, f = o["повод"]
    number = o["номер"].to_bytes(4, "big")
    if what == "расчёт": return f["unit_id"].to_bytes(4, "big") + number + bytes(8)
    if what == "возврат": return bytes(4) + number + bytes(8)
    return H(0x09, f["ключ"], number)[:16]


def _intent_fields(o):
    k = o["kind"]
    order = ("заказ", JOB)
    mine = {
        1: [("source", H32), ("recipient", H32), ("amount", U64P)],
        2: [("source", H32), ("вызов", C.CALL_FIELDS)],
        3: [("source", H32), ("заказ", OPT(JOB)), ("карточка", OPT(CARD)), ("amount", U64P)],
        4: [("source", H32), order, ("действие", ACTION(1, 2, 5, 13, 14))],
        5: [("source", H32), order, ("действие", ACTION(16)), ("amount", U64P)],
        6: [order, ("повод", CAUSE_OF_PAY), ("номер", U32P), ("recipient", H32), ("amount", U64P)],
    }[k]
    return mine + [("expiry", U64P), ("replay_key", B16), ("fee_limit", U64),
                   ("priority", CODE(2) if k == 6 else CODE(1, 2, 3)), ("mode", CODE(1)), ("protection_v", VER)]


def _intent_checks(o):
    if o["kind"] == 3: need((o["заказ"] is None) != (o["карточка"] is None), "связь")
    if o["kind"] == 6: need(o["replay_key"] == pay_replay_key(o), "связь")


INTENT = REC(("chain_id", LABEL), ("intent_v", VER), ("kind", CODE(1, 2, 3, 4, 5, 6)), _intent_fields,
             check=_intent_checks)


def _distinct(v):
    need(len(set(v)) == len(v), "порядок")


def _binding(o):
    kind = o["намерение"]["kind"]
    need(o["op_id"]["позиция"]["код"] == (4 if kind == 6 else 1), "связь")
    if kind == 3 and o["намерение"]["заказ"] is not None:
        need(o["b0"] == o["Z"] == o["W"] == 0, "связь")


BINDING = REC(("op_id", OPID14), ("намерение", INTENT), ("rules_v", VER), ("epoch", U64), ("bound_map", U64),
              ("members", CHECKED(LIST(LABEL, 1, 2), _distinct)), ("decider", LABEL), ("fee", U64),
              ("fee_base", U64),
              lambda o: [("b0", U64), ("Z", U64), ("W", U64)] if o["намерение"]["kind"] == 3 else [],
              check=_binding)


# ---- события и записи реестра
PURPOSES = ("хранители", "проверка", "спор", "довыбор")


def _number(o):
    zero = o["назначение"] == "хранители"
    for n in ("unit_id", "попытка"): need((o[n] == 0) == zero, "связь")


HISTORY_ROW = REC(("ключ", KEYID), ("класс", NC(*CLASSES)), ("a", U32), ("b", U32), ("v", U32),
                  ("объёмы", LIST(U32P, 0, 99)))
SNAP_SIG = REC(("номер", U(2, 0, 99)), ("алгоритм", CODE(1)), ("подпись", B(3309)))
GOT_HEAD = (("комитет", LABEL), ("epoch", U64), ("начало", B33), ("h", U64P), ("хеш", H32), ("размер", U64P),
            ("исполнитель", KEYID))


def _history_key(x):
    return x["ключ"], CLASSES.index(x["класс"])


EVENT = VAR({
    1: ("число", REC(("заказ", JOB), ("назначение", NC(*PURPOSES)), ("unit_id", U32), ("попытка", U32),
                     ("число", H32), ("время", TIME), ("источник", REF), check=_number)),
    2: ("итог аукциона", REC(("заказ", JOB), ("победитель", OPT(REC(("ставка", H32), ("цена", U64P)))),
                             ("основание", REF))),
    3: ("заказ закончен", REC(("заказ", JOB), ("остаток", U64))),
    4: ("передача истории", REC(("номер", U64P), ("список", ORDERED(HISTORY_ROW, 1, 256, _history_key)))),
    5: ("снимок принят", REC(*GOT_HEAD, ("подписи", ORDERED(SNAP_SIG, 1, 100, lambda s: s["номер"])))),
    6: ("проверок нет", REC(("ключ", KEYID), ("запрос", U64P))),
    7: ("отметка", REC(("ключ", KEYID), ("вид", NC("проверять всё", "запрет")), ("до", TIME), ("источник", REF))),
})
# у отметки события запрет - код 2, а не 4: таблица события называет свои два кода


def _work(o):
    need(o["конец"] > o["начало"], "связь")


WORK = REC(("начало", B33), ("конец", B33), ("h", U64P), ("хеш", H32), ("размер", U64P), ("баллы", U64), check=_work)
INNER_BID = (("день", U64), ("работа", U32), ("цена", U64))
REGISTRY = VAR({
    1: ("список внутренней работы", REC(("день", U64),
                                        ("работы", ORDERED(WORK, 1, 1024, lambda w: w["начало"])))),
    2: ("заявка внутренней работы", REC(*INNER_BID, ("разрешение", PERMIT))),
    3: ("апелляция", REC(("op_id", C.OPID), ("заказ", JOB), *UNIT_TRY, ("кто", NC("исполнитель", "проверяющий")),
                         ("записи", LIST(REF, 1, 8)))),
    4: ("итог апелляции", REC(("op_id", C.OPID), ("итог", NC("верно", "неверно", "нет")))),
    5: ("отметка", REC(("ключ", KEYID), ("вид", NC(*MARKS)), ("заказ", JOB), ("unit_id", U32P), ("до", TIME))),
})

# ---- записи журнала
JOURNAL_REASONS = ["REPLAY", "CONFLICT", "INSUFFICIENT", "RECIPIENT", "LIMIT", "VERSION", "ACCESS", "RESOURCE",
                   "PROGRAM", "PROOF_INVALID", "NOT_READY", "OFFER_EXPIRED", "NOT_ADMITTED", "MODE", "BANNED",
                   "RESOURCE заявки", "TERM", "PRICE", "HISTORY", "OFFERS_FULL", "LEASE_EXPIRED",
                   "ALREADY_SUBMITTED", "TOO_LATE"]
R.NAMES.update({"kind": dict(enumerate(["TRANSFER", "CALL", "ORDER", "ACT", "APPEAL", "PAY"], 1)),
                "причина": dict(enumerate(JOURNAL_REASONS, 1)),
                "verdict": dict(enumerate(["PREPARED"] + JOURNAL_REASONS))})


def _kind(o):
    return o["привязка"]["намерение"]["kind"]


def _only(*kinds):
    def check(o): need(_kind(o) in kinds, "связь")
    return check


def _not_pay(o):
    intent = o["привязка"]["намерение"] if "привязка" in o else o["намерение"]
    need(intent["kind"] != 6, "связь")


def _payer_side(o):
    need(_kind(o) not in (2, 4) or o["сторона"] == 1, "связь")


def _refuse_reasons(o):
    codes = (1, 2, 3, 4, 5) + (() if _kind(o) in (1, 2) else tuple(range(11, 24)))
    return [("причина", CODE(*codes))]


SIDE, BAL = C.SIDE, C.BAL
CONTENT = ELSE({
    1: ("BIND", REC(("запрос", C.REQKEY), ("привязка", BINDING), check=_not_pay)),
    2: ("LINK", REC(("запрос", C.REQKEY), ("op_id", C.OPID), ("намерение", INTENT), check=_not_pay)),
    3: ("DENY", REC(("запрос", C.REQKEY), ("op_id", C.OPID), ("намерение", INTENT), ("height", U64P), ("fee", U64),
                    ("ответ", CODE(1, 2)), check=_not_pay)),
    5: ("PREPARE", REC(("сторона", SIDE), ("привязка", BINDING),
                       lambda o: [("сумма", U64 if _kind(o) in (2, 4) else U64P)], check=_payer_side)),
    6: ("REFUSE", REC(("сторона", SIDE), ("привязка", BINDING), _refuse_reasons, ("остатки", BAL),
                      check=_payer_side)),
    7: ("EVIDENCE", REC(("op_id", OPID14), ("сторона", SIDE), ("verdict", CODE(*range(24))), ("основание", C.REF),
                        ("height", U64P))),
    9: ("RESULT", REC(("op_id", OPID14), ("основание", CODE(1, 2, 3, 4)), ("height", U64P))),
    10: ("APPLY", REC(("op_id", OPID14), ("сторона", SIDE), ("итог", C.REF), ("проводка", C.POSTING))),
    33: ("CALL", REC(("привязка", BINDING), ("расход", U(8, 1, C.GAS)),
                     ("ключи", ORDERED(C.TOUCHED, 0, 64, lambda k: k["имя"])),
                     ("события", LIST(STRING(0, 4096), 0, 4096)), ("результат", OPT(STRING(0, 4096))),
                     check=C._call_checks)),
    35: ("ORDER_ACT", REC(("заказ", JOB), ("действие", ORDER_ACTION))),
    36: ("ORDER_BIND", REC(("привязка", BINDING), check=_only(6))),
    37: ("ACT_ACCEPT", REC(("привязка", BINDING), check=_only(4))),
    38: ("ACT_REFUSE", REC(("op_id", C.OPID), ("причина", CODE(4, *range(11, 24))))),
    39: ("ORDER_EVENT", REC(("событие", EVENT))),
    40: ("MARKET_REG", REC(("запись", REGISTRY))),
}, C.CONTENT)
RECORD = REC(("store_v", VER), ("owner", LABEL), ("seq", U64P), ("содержание", CONTENT))

PATH = REC(("прежний хеш журнала", H32), ("место", U(4, 0, 65534)), ("соседи", LIST(H32, 0, 16)), ("запись", RECORD))


def _submit(o):
    need(o["намерение"]["kind"] != 6, "связь")


INPUT = ELSE({
    1: ("подача", REC(("запрос", C.REQKEY), ("намерение", INTENT), ("разрешение", PERMIT), ("обращение", PERMIT),
                      check=_submit)),
    3: ("подтверждение", REC(("источник", C.SOURCE_PLACE), ("путь", PATH))),
    20: ("версия раздела", REC(("позиция", C.SECTION), ("источник", C.SOURCE_PLACE), ("путь", PATH))),
    21: ("действие заказа", REC(("заказ", JOB), ("действие", ORDER_ACTION))),
}, C.INPUT)

# ---- ключи корня и значения
ROOTKEY = ELSE({
    6: ("заказ", REC(("позиция", ORDERPOS))),
    7: ("единица", REC(("позиция", ORDERPOS), ("unit_id", U32P))),
    8: ("долг", REC(("позиция", ORDERPOS), ("ключ", KEYID))),
    9: ("отбор", REC(("позиция", ORDERPOS))),
    10: ("открытые заказы", REC(("начало", B33))),
    21: ("история", REC(("ключ", KEYID), ("класс", NC(*CLASSES)))),
    22: ("отметки", REC(("ключ", KEYID), ("вид", NC(*MARKS)))),
}, C.ROOTKEY)

IDS = lambda hi: ORDERED(KEYID, 0, hi)
ABORT = REC(("высота", U64), ("по_сроку", NC("отказ", "срок", start=0)))
OPEN_X = NC("нет", "есть X", start=0)
ORDER_VALUE = REC(("карта", H32), ("условия", TERMS), ("b0", U64), ("Z", U64), ("W", U64), ("связано", U64),
                  ("состояние", NC("открыт", "закрыт", "закончен")), ("открыт", U64), ("закрыт", OPT(U64)),
                  ("нерабочих", U64), ("номер_возврата", U32), ("открыт_возврат", OPEN_X),
                  ("abort_возврата", OPT(ABORT)), ("хранители", OPT(H32)), ("вход", IDS(2)))
UNIT_STATES = ("FUNDED", "LEASED", "SUBMITTED", "DISPUTED", "ACCEPTED", "PAID", "REFUNDED")
YESNO = NC("нет", "да", start=0)


def _unit_state(o):
    state = UNIT_STATES.index(o["состояние"]) + 1
    need((o["назначение"] is not None) == (2 <= state <= 6), "связь")
    need((o["сдача"] is not None) == (3 <= state <= 6), "связь")


UNIT_VALUE = REC(
    ("вход", H32), ("объём", U32P), ("состояние", NC(*UNIT_STATES)), ("u", U64), ("попытка", U32),
    ("назначение", OPT(REC(("исполнитель", KEYID), ("p", U64P), ("заявка", H32), ("аренда", U64)))),
    ("сдача", OPT(REC(("итог", NC("результат", "вход неверен")), ("хеш", H32), ("размер", U64P)))),
    ("c1", U64), ("c2", U64), ("phi", U64), ("срок", OPT(U64)), ("число_до", OPT(U64)),
    ("спор", NC("нет", "ждёт", "идёт", "верно", "неверно", "апелляция", "закрыт")),
    ("открыл", NC("не было", "вердикт", "возражение")),
    ("довыбор", NC("не было", "идёт", "кончился")), ("молчали", IDS(2)), ("сорвали", IDS(64)),
    ("новичкам_нет", YESNO), ("номер_расчёта", U32), ("открыт_расчёт", YESNO), ("обращение", OPT(U64)),
    ("abort", OPT(ABORT)), check=_unit_state)
DEBT_VALUE = REC(("сумма", U64P), ("номер", U32), ("открыта", OPEN_X))
PICK_VALUE = REC(("высота", U64), ("следующая", U32P))
OPEN_VALUE = REC(("конец", B33), ("заказы", ORDERED(JOB, 1, 4096, lambda j: JOB[1](j))))
HISTORY_VALUE = REC(("a", U32), ("b", U32), ("v", U32), ("объёмы", LIST(U32P, 0, 99)))
MARKS_VALUE = REC(("времена", ORDERED(TIME, 1, 64)))
VALUES = {"заказ": ORDER_VALUE, "единица": UNIT_VALUE, "долг": DEBT_VALUE, "отбор": PICK_VALUE,
          "открытые заказы": OPEN_VALUE, "история": HISTORY_VALUE, "отметки": MARKS_VALUE,
          "остаток": U64, "сжигание": U64, **C.ROOT_VALUE}


def _row(o):
    need(o["начало"] < o["конец"], "связь")


def _rows(v):
    need(all(a["конец"] <= c["начало"] for a, c in zip(v, v[1:])), "порядок")


ROOTS = REC(("строки", CHECKED(LIST(REC(("начало", B33), ("конец", B33), ("корень", H32), check=_row), 0, 1024), _rows)),
            ("служебное дерево", H32))


def _end(o):
    return [("конец", VAR({1: ("значение", VALUES[o["ключ"][0]]), 2: ("пусто", EMPTY),
                           3: ("чужой лист", REC(("путь", H32), ("хеш значения", H32)))}))]


PROOF = REC(("версия", VER), ("ключ", ROOTKEY), ("корни", ROOTS), ("соседи", LIST(H32, 0, 256)), _end)

# ---- прежние типы ядра поверх новых
BODY = REC(("версия", VER), ("источники", LIST(R.SOURCE, 0, 65535)), ("входы", LIST(INPUT, 0, 65535)),
           ("записи", LIST(RECORD, 1, 65535)))
CONFIRM = REC(("версия", VER), ("источник", R.SOURCE), ("путь", PATH))
R.BLOCKDATA = R.REC(("блок", R.REC(("заголовок", R.HEADER), ("тело", BODY))), ("сертификат", R.CERT))


# ---- подписанные и хешируемые байты
def signed(purpose, gid, data):
    return bytes([purpose, 1]) + gid + data


def action_bytes(gid, job, action):
    """Подпись 8c: job_id, код действия, поля действия."""
    name, fields = action
    code = next(c for c, a in ACTIONS.items() if a[0] == name)
    return signed(0x8c, gid, JOB[1](job) + bytes([code]) + ACTION_BODY[name][1](fields))


def salted(salt, field, value):
    return H(0x07, salt, LABEL[1](field), value)


def commitment(job, unit_id, attempt, kid, answer, nonce):
    return H(0x08, JOB[1](job), U32[1](unit_id), U32[1](attempt), kid, ANSWER[1](answer), nonce)


def bid_hash(job, bid):
    return H(0x0a, JOB[1](job), ACTION_BODY["заявка"][1](bid))


def card_hash(card):
    return H(0x0b, CARD[1](card))


# ---- образцы «хеш» и «подписанные байты»: части «данные» по порядку строки таблицы
def RAW(t):
    """Часть берётся байтами, но обязана быть ровно одним значением своего типа."""
    return lambda b: dec(t, b)


SALT_FIELDS = ("INPUT", "IMAGE", "VERSIONS", "CRITERION", "RESULT", "FILE", "ADMISSION")


def salt_label(b):
    need(dec(LABEL, b) in SALT_FIELDS, "метка")


ANY = lambda b: None
PARTS = {
    "07": [("соль", RAW(H32)), ("метка", salt_label), ("значение", ANY)],
    "08": [("job_id", RAW(JOB)), ("unit_id", RAW(U32P)), ("попытка", RAW(U32P)), ("ключ", RAW(KEYID)),
           ("ответ", RAW(ANSWER)), ("случайное", RAW(H32))],
    "09": [("ключ", RAW(KEYID)), ("номер", RAW(U32P))],
    "0a": [("job_id", RAW(JOB)), ("заявка", RAW(ACTION_BODY["заявка"]))],
    "0b": [("карточка", RAW(CARD))],
    "8c": [("job_id", RAW(JOB)), ("код", RAW(CODE(*ACTIONS, 18))), ("поля", ANY)],
    "8d": [(n, RAW(t)) for n, t in GOT_HEAD],
    "8e": [(n, RAW(t)) for n, t in INNER_BID],
}


def computed(kind, fields, parts):
    """Байты образца из «данные»; parts - список (имя, байты)."""
    purpose = fields["назначение"]
    need([n for n, _ in parts] == [n for n, _ in PARTS[purpose]], "имена")
    for (_, check), (_, b) in zip(PARTS[purpose], parts): check(b)
    if purpose == "8c":
        code = parts[1][1][0]
        body = ACCESS_FIELDS if code == 18 else ACTION_BODY[ACTIONS[code][0]]
        dec(body, parts[2][1])
    data = b"".join(b for _, b in parts)
    number = int(purpose, 16)
    if kind == "хеш":
        need(number < 0x80, "назначение")
        return H(number, data)
    need(number >= 0x80, "назначение")
    return signed(number, bytes.fromhex(fields["genesis_id"]), data) if fields["алгоритм"] == 1 else b""


# ---- ответ open_jobs (#open)
def proof_holds(p, start, root):
    """Четыре шага ADR 0003 для ключа «открытые заказы» с началом, которое спросил клиент."""
    path = H(0x10, ROOTKEY[1](["открытые заказы", {"начало": start}]))
    if p["ключ"] != ["открытые заказы", {"начало": start}]: return False
    rows = [r for r in p["корни"]["строки"] if r["начало"] <= start < r["конец"]]
    if len(rows) != 1: return False
    bit = lambda x, i: (x[i // 8] >> (7 - i % 8)) & 1
    end, value = p["конец"]
    depth = len(p["соседи"])
    if end == "значение":
        cur = H(0x12, path, H(0x11, OPEN_VALUE[1](value)))
    elif end == "пусто":
        cur = bytes(32)
    else:
        leaf = value["путь"]
        if leaf == path or any(bit(leaf, i) != bit(path, i) for i in range(depth)): return False
        cur = H(0x12, leaf, value["хеш значения"])
    for i in reversed(range(depth)):
        side = p["соседи"][i]
        cur = H(0x13, side, cur) if bit(path, i) else H(0x13, cur, side)
    return cur == rows[0]["корень"] and H(0x14, ROOTS[1](p["корни"])) == root


def open_jobs(raw, root, start):
    """«верно», номер первого неверного шага или вид отказа чтения."""
    try:
        p = dec(PROOF, raw)
    except No as e:
        return e.args[0]
    if not proof_holds(p, start, root): return 1
    row = next((r for r in p["корни"]["строки"] if r["начало"] == start), None)
    end, value = p["конец"]
    if row is None or (end == "значение" and value["конец"] != row["конец"]): return 2
    if end == "значение":
        for job in value["заказы"]:
            position = b"\x04" + job["связь"]
            if not start <= position < value["конец"]: return 3
    return "верно"


# ---- прогон по сохранённым файлам
TYPES = {"намерение": INTENT, "запись роли": RECORD, "вход": INPUT, "карточка": CARD, "пакет значений": PACKAGE,
         "ключ корня": ROOTKEY, "значение заказа": ORDER_VALUE, "значение единицы": UNIT_VALUE,
         "значение долга": DEBT_VALUE, "значение отбора": PICK_VALUE, "значение открытых заказов": OPEN_VALUE,
         "значение истории": HISTORY_VALUE, "значение отметок": MARKS_VALUE, "ответ open_jobs": PROOF}
CORE_TYPES = dict(C.CORE_TYPES, **{"намерение": INTENT, "привязка": BINDING, "запись роли": RECORD,
                                   "тело блока": BODY, "подтверждение по X": CONFIRM, "ключ корня": ROOTKEY,
                                   "доказательство ключа": PROOF, "корни комитета": ROOTS})
OPEN = "ответ open_jobs"


def named_algorithm(v):
    """В наборе рынка код алгоритма записан именем."""
    if isinstance(v, dict):
        return {k: "ML-DSA-65" if k == "алгоритм" and x == 1 else named_algorithm(x) for k, x in v.items()}
    return [named_algorithm(x) for x in v] if isinstance(v, list) else v


def check_sample(t, s, view_of=lambda v: v):
    raw = bytes.fromhex(s["hex"]) if isinstance(s["hex"], str) else C.inserted(s["hex"])
    bad = []
    try:
        if s["вид"] != OPEN and view_of(R.fields(t, raw)[0]) != s["поля"]: bad.append("поля")
        if len(raw) != s["длина"]: bad.append("длина")
        if enc(t, dec(t, raw)) != raw: bad.append("запись")
    except (No, R.Refuse) as e:
        bad.append(f"отказ {e.args[0]}")
    return raw, bad


COMPUTED = {"хеш": {"назначение", "данные"}, "подписанные байты": {"назначение", "алгоритм", "genesis_id", "данные"}}


def check_computed(s, genesis):
    """Хеш или подписанные байты: пересчитать из «данные» и сравнить."""
    f, raw, bad = s["поля"], C.inserted(s["hex"]), []
    try:
        if set(f) != COMPUTED[s["вид"]] or f.get("genesis_id", genesis) != genesis: bad.append("поля")
        if len(raw) != s["длина"]: bad.append("длина")
        if computed(s["вид"], f, [(n, C.inserted(v)) for n, v in f["данные"]]) != raw: bad.append("байты")
    except (No, R.Refuse) as e:
        bad.append(f"отказ {e.args[0]}")
    return bad


def run(directory):
    D, F = C.load(directory, "format-market-samples.json"), C.load(directory, "format-market-refusals.json")
    core = C.load(directory, "format-samples.json")["образцы"]
    S, bad, raws, pairs, lists = D["образцы"], [], {}, 0, 0
    purposes = set()
    for name, s in S.items():
        if s["вид"] in COMPUTED:
            bad += [f"образец {name}: {x}" for x in check_computed(s, D["общее"]["genesis_id"])]
            purposes.add(s["поля"]["назначение"])
            continue
        raws[name], wrong = check_sample(TYPES[s["вид"]], s, named_algorithm)
        bad += [f"образец {name}: {x}" for x in wrong]
        if s["вид"] == OPEN:
            lists += 1
            f = s["поля"]
            got = open_jobs(raws[name], bytes.fromhex(f["корень"]), bytes.fromhex(f["начало"]))
            if got != f["ответ"]: bad.append(f"образец {name}: ответ списка {got}, записан {f['ответ']}")
    for name, edits in F["правки"].items():
        s, raw = S[name], raws[name]
        for field, off, cut, ins, length, want in edits:
            x = raw[:off] + C.inserted(ins) + raw[off + cut:]
            pairs += 1
            if len(x) != length: bad.append(f"правка {name} / {field} @{off}: длина {len(x)}, записана {length}")
            if s["вид"] == OPEN:
                got = open_jobs(x, bytes.fromhex(s["поля"]["корень"]), bytes.fromhex(s["поля"]["начало"]))
            else:
                got = C.answer(TYPES[s["вид"]], x)
            if got != want:
                bad.append(f"правка {name} / {field} @{off} -{cut} +{str(ins)[:60]}: ответ {got}, записан {want}")
    for name, s in core.items():
        bad += [f"ядро {name}: {x}" for x in check_sample(CORE_TYPES[s["вид"]], s)[1]]
    bad += [f"нет образца назначения {x}" for x in sorted(set(PARTS) - purposes)]
    computed_count = sum(s["вид"] in COMPUTED for s in S.values())
    return len(S), pairs, lists, computed_count, len(core), bad


def main():
    samples, pairs, lists, hashed, core, bad = run(sys.argv[1])
    for x in bad[:80]: print("FAIL", x)
    print(f"образцов рынка: {samples}; пар «правка, ответ»: {pairs}; ответов open_jobs: {lists}; "
          f"пересчитано хешей и подписанных байтов: {hashed}; образцов ядра: {core}; расхождений: {len(bad)}")
    return 1 if bad or not pairs or not lists else 0


if __name__ == "__main__":
    sys.exit(main())
