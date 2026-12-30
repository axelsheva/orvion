"""Программа автора для docs/d2/format-market.md: поля, образцы и порчи.

python3 author.py make   — собрать docs/d2/format-market-samples.json и format-market-refusals.json
python3 author.py check  — собрать заново и сравнить с файлами, прочитать образцы, применить порчи, затем прежние образцы
Типы ядра — из программы автора orvion-x09.5, порчи — из orvion-x09.6, типы вызова — из orvion-6yc.13. Ключи и права испытательные, TEST.
"""
import contextlib, copy, hashlib, importlib.util, io, json, pathlib, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
# orvion-x09.5 стоит раньше этой папки: там тоже есть author.py
sys.path[:0] = [str(HERE.parent / "orvion-x09.5"), str(HERE.parent / "orvion-x09.6")]
import author as a
import refusals as r

spec = importlib.util.spec_from_file_location("call", HERE.parent / "orvion-6yc.13/author.py")
call = importlib.util.module_from_spec(spec)
spec.loader.exec_module(call)
Bytes, Short, Checked, swap, extend, raw = call.Bytes, call.Short, call.Checked, call.swap, call.extend, call.raw
rising = a.ascending

DOCS = HERE.parents[2] / "docs/d2"
SAMPLES, REFUSALS = DOCS / "format-market-samples.json", DOCS / "format-market-refusals.json"
a.P.update(id_ключа=0x04, соль=0x07, обязательство=0x08, плата_роли=0x09, заявка=0x0a, карта=0x0b)


# ---------------------------------------------------------------- общие виды

class OneOf(a.U):
    """Код позиции числом: допустимы только названные значения."""
    def __init__(self, *codes):
        super().__init__(1, min(codes), max(codes))
        self.codes = codes

    def put(self, v):
        a.need(v in self.codes, "код")
        return bytes([v])

    def get(self, s):
        v = s.take(1)[0]
        a.need(v in self.codes, "код")
        return v


r.mark(OneOf)


class Allowed(a.Code):
    """Часть общей таблицы кодов. Запись чужого имени нужна только порчам."""
    def __init__(self, table, names):
        super().__init__(**{n: table[n] for n in names})
        self.table = table

    def put(self, v):
        a.need(v in self.of, "код")
        return bytes([self.table[v]])


class Position:
    """Позиция: код 1 и право, у позиции заказа код 4 и связь job_id."""
    def __init__(self, *codes):
        self.code = OneOf(*codes)

    @staticmethod
    def name(c):
        return "связь" if c == 4 else "право"

    def put(self, v):
        a.need(set(v) == {"код", self.name(v["код"])}, "поля")
        return self.code.put(v["код"]) + a.b32.put(next(x for n, x in v.items() if n != "код"))

    def get(self, s):
        c = r.step("код", self.code, s)
        return {"код": c, self.name(c): r.step("право", a.b32, s)}


class Signed(a.Rec):
    """Поля действия, проверка связи по ним, затем разрешение."""
    def __init__(self, check, *fields):
        super().__init__(*fields, ("разрешение", permit))
        self.check = check

    def put(self, v):
        b = super().put(v)
        self.check(v)
        return b

    def get(self, s):
        v = {n: r.step(n, t, s) for n, t in self.fields[:-1]}
        self.check(v)
        v["разрешение"] = r.step("разрешение", permit, s)
        return v


def free(v):
    pass


def link(ok):
    a.need(ok, "связь полей")


def cases(*rows):
    """Вариант из строк (имя, код, поля)."""
    return a.Var(**{n: (c, t) for n, c, t in rows})


u32, u32p, u16p = a.U(4), a.U(4, 1), a.U(2, 1)
num, pos = a.num, a.pos_num
time = a.U(8, 0, a.TIME_MAX)
b16, b32, b33 = a.Fix(16), a.b32, a.Fix(33)
pub, sig = a.Fix(1952), a.Fix(3309)
text = lambda high: Bytes(high, 1)
increasing = rising(lambda x: x)

permit = a.Rec(("алгоритм", a.Code("ML-DSA-65")), ("ключ", pub), ("подпись", sig))
job = a.op_id                                                      # код позиции только 1
order_place = a.Rec(("код", OneOf(4)), ("связь", b32))
any_x = a.Rec(("позиция", Position(1, 4)), ("связь", b32))
block_ref = a.Rec(("комитет", a.lab), ("блок", b32), ("место", a.U(4, 0, 65534)))

CLASSES = ("Blender", "инференс", "хранение", "трафик", "внутренняя работа")
card_class, any_class = a.Code(*CLASSES[:4]), a.Code(*CLASSES)
card_mode = a.Code("Public", "Encrypted", "Confidential")
limits = a.Rec(("cpu", u32p), ("gpu", u32), ("память", u32p), ("диск", u32), ("сеть", u32), ("время", u32p), ("результат", u32p))
admission = a.Rec(("класс", any_class), ("режим", card_mode), ("профиль", a.lab), ("пределы", limits), ("срок", time),
                  ("свидетельство", b32), ("эмитент", permit))
history = a.Rec(("a", u32), ("b", u32), ("v", u32), ("h", a.Option(u32p)), ("время", time), ("источник", block_ref))

# ---------------------------------------------------------------- карточка и пакет

sealed = Checked(lambda v: link(v["H2"] >= v["H1"] + 1200), ("контракт", b16), ("раздел", Short()), ("создатель", b32), ("H1", pos), ("H2", num))
terms = Checked(lambda v: link((v["размер_трафика"] is not None) == (v["класс"] == "трафик")),
                ("класс", card_class), ("размер_трафика", a.Option(a.U(4, 1, 1024))), ("ступени", u32p), ("образ", b32), ("версии", b32),
                ("профиль", a.lab), ("пределы", limits), ("режим", card_mode), ("критерий_v", u16p), ("критерий", b32), ("q", pos),
                ("c1", num), ("c2", num), ("phi", num), ("t", num), ("история", u32), ("L", pos), ("K", pos), ("D", pos), ("S", pos), ("C", pos),
                ("закрытый", a.Option(sealed)), ("возврат", b32))
card = a.Rec(("условия", terms), ("единицы", a.List(a.Rec(("unit_id", u32p), ("вход", b32), ("объём", u32p)), 10000, 1,
                                                    rising(lambda x: x["unit_id"]))))
letter = a.Rec(("адрес", text(256)), ("ключ", text(4096)))
package = a.Rec(("соль", b32), ("входы", a.List(a.Rec(("unit_id", u32p), ("файл", b32), ("размер", num)), 10000, 1, rising(lambda x: x["unit_id"]))),
                ("образ", a.Rec(("файл", b32), ("размер", num))), ("версии", a.List(text(128), 64, 1, increasing)),
                ("критерий", text(65536)), ("письмо", a.Option(letter)))

# ---------------------------------------------------------------- действия

cause = a.Code(**{n: i for i, n in enumerate(("нет", "критерий", "формат", "размер", "номер", "файл недоступен", "вход недоступен"))})
rating = a.Rec(("запись", pos), ("файл", a.Code("прошёл", "не прошёл", "не показан", "не оценивал")),
               ("сравнение", a.Code("следует", "не следует", "не проверил")))
reply = Checked(lambda v: link((v["причина"] == "нет") == (v["исход"] == "верно")),
                ("исход", a.Code("верно", "неверно")), ("причина", cause), ("файл", a.Option(b32)),
                ("оценки", a.List(rating, 8, 0, rising(lambda x: x["запись"]))))


def verdict_links(v):
    link((v["причина"] == "нет") == (v["исход"] == "верно"))
    link(v["вид"] == "повтор" or v["объём"] is None and v["файл"] is None)


key_id = lambda permission: a.H("id_ключа", b"\1", bytes.fromhex(permission["ключ"])).hex()
availability = a.List(permit, 2, 2, rising(key_id))
unit, attempt, number = ("unit_id", u32p), ("попытка", u32p), ("номер", u32p)
claim = (number, ("право", b32))
ACTIONS = {
    "заявка": (1, Signed(free, number, ("p", pos), ("tau", pos), ("k", u32p), ("срок", pos), ("допуск", admission),
                         ("справка", a.Option(history)), ("право", b32), ("вход", a.Option(num)))),
    "освобождение": (2, Signed(free, unit, attempt)),
    "подтверждение входа": (3, Signed(free, ("карта", b32))),
    "сдача": (4, Signed(free, unit, attempt, ("итог", a.Code("результат", "вход неверен")), ("хеш", b32), ("размер", pos),
                        ("подписано", a.Option(pos)), ("доступность", availability))),
    "отметка о выдаче": (5, Signed(free, unit)),
    "вердикт": (6, Signed(verdict_links, unit, attempt, ("исход", a.Code("верно", "расхождение")), ("вид", a.Code("осмотр", "повтор")),
                          ("профиль", a.lab), ("критерий_v", u16p), ("объём", a.Option(u32p)), ("причина", cause), ("файл", a.Option(b32)))),
    "возражение": (7, Signed(free, unit, attempt)),
    "обязательство": (8, Signed(free, unit, attempt, ("обязательство", b32))),
    "раскрытие": (9, Signed(free, unit, attempt, ("ответ", reply), ("случайное", b32))),
    "просьба о расчёте": (10, Signed(free, unit, *claim)),
    "просьба о плате": (11, Signed(free, *claim)),
    "просьба о возврате": (12, Signed(free, number, ("сумма", pos), ("право", b32))),
    "закрытие": (13, Signed(free)),
    "право возврата": (14, Signed(free, ("право", b32))),
    "победитель": (15, Signed(free, ("ставка", b32), ("tau", pos), ("право", b32), ("допуск", admission), ("доказательства", text(65536)))),
    "апелляция": (16, Signed(free, unit, attempt, ("кто", a.Code("исполнитель", "проверяющий")))),
}
actions = lambda *codes: a.Var(**{n: x for n, x in ACTIONS.items() if x[0] in codes})
act_actions, order_actions, appeal_actions = actions(1, 2, 5, 13, 14), actions(1, 2, 3, 4, 6, 7, 8, 9, 10, 11, 12, 15), actions(16)

# ---------------------------------------------------------------- намерения

common = a.intent.fields[6:]                                       # expiry … protection_v
PRIORITY = dict(Economy=1, Standard=2, Priority=3)
reason_of_pay = cases(("расчёт", 1, a.Rec(unit)), ("плата роли", 2, a.Rec(("ключ", b32))), ("возврат", 3, a.nothing))


def replay_key(v):
    kind, f = v["повод"]
    four = lambda n: n.to_bytes(4, "big")
    if kind == "плата роли":
        return a.H("плата_роли", bytes.fromhex(f["ключ"]), four(v["номер"]))[:16].hex()
    return (four(f.get("unit_id", 0)) + four(v["номер"]) + bytes(8)).hex()


ORDER = Checked(lambda v: link((v["заказ"] is None) != (v["карточка"] is None)),
                ("source", b32), ("заказ", a.Option(job)), ("карточка", a.Option(card)), ("amount", pos), *common)
ACT = a.Rec(("source", b32), ("заказ", job), ("действие", act_actions), *common)
APPEAL = a.Rec(("source", b32), ("заказ", job), ("действие", appeal_actions), ("amount", pos), *common)
PAY = Checked(lambda v: link(v["replay_key"] == replay_key(v)),
              ("заказ", job), ("повод", reason_of_pay), number, ("recipient", b32), ("amount", pos), ("expiry", pos), ("replay_key", b16),
              ("fee_limit", num), ("priority", Allowed(PRIORITY, ["Standard"])), ("mode", a.Code("MODEL")), ("protection_v", a.ver))


class Intent:
    head = call.Intent.head
    kinds = a.Code(TRANSFER=1, CALL=2, ORDER=3, ACT=4, APPEAL=5, PAY=6)
    tail = dict(call.Intent.tail, ORDER=ORDER, ACT=ACT, APPEAL=APPEAL, PAY=PAY)

    def put(self, v):
        rest = {n: x for n, x in v.items() if n not in ("chain_id", "intent_v", "kind")}
        return self.head.put({n: v[n] for n in ("chain_id", "intent_v")}) + self.kinds.put(v["kind"]) + self.tail[v["kind"]].put(rest)

    def get(self, s):
        v = self.head.get(s)
        kind = v["kind"] = r.step("kind", self.kinds, s)
        t = self.tail[kind]
        return {**v, **(t.get(s) if kind in ("TRANSFER", "CALL") else r.step(kind, t, s))}


intent = Intent()
kind_of = lambda binding: binding["намерение"]["kind"]
article = (("b0", num), ("Z", num), ("W", num))


class Binding(a.Rec):
    """У ORDER ещё b0, Z, W. Код позиции X следует из вида намерения."""
    def names(self, v):
        return self.fields + (article if kind_of(v) == "ORDER" else ())

    def check(self, v):
        link(v["op_id"]["позиция"]["код"] == (4 if kind_of(v) == "PAY" else 1))
        if kind_of(v) == "ORDER" and v["намерение"]["заказ"] is not None:
            link(v["b0"] == v["Z"] == v["W"] == 0)

    def put(self, v):
        a.need(set(v) == {n for n, _ in self.names(v)}, "поля")
        b = b"".join(t.put(v[n]) for n, t in self.names(v))
        self.check(v)
        return b

    def get(self, s):
        v = {n: r.step(n, t, s) for n, t in self.fields}
        for n, t in self.names(v)[len(self.fields):]:
            v[n] = r.step(n, t, s)
        self.check(v)
        return v


a.binding.__class__ = Binding                                      # один объект во всех записях
swap(a.binding, "op_id", any_x)
swap(a.binding, "намерение", intent)
for rec_ in (a.content.cases["LINK"], a.content.cases["DENY"], a.given.cases["подача"]):
    swap(rec_, "намерение", intent)
a.TYPES["намерение"] = intent

# ---------------------------------------------------------------- записи журнала

NEW = dict(NOT_READY=11, OFFER_EXPIRED=12, NOT_ADMITTED=13, MODE=14, BANNED=15, **{"RESOURCE заявки": 16}, TERM=17, PRICE=18,
           HISTORY=19, OFFERS_FULL=20, LEASE_EXPIRED=21, ALREADY_SUBMITTED=22, TOO_LATE=23)
REASONS = dict(call.reasons, **NEW)
CORE = ("REPLAY", "CONFLICT", "INSUFFICIENT", "RECIPIENT", "LIMIT")
SENDER_ONLY = ("CALL", "ACT")


def sender_only(v):
    link(kind_of(v["привязка"]) not in SENDER_ONLY or v["сторона"] == "отправитель")


class Prepare:
    def amount(self, binding):
        return a.U(8, 0 if kind_of(binding) in SENDER_ONLY else 1, a.MAX)

    def put(self, v):
        b = a.side.put(v["сторона"]) + a.binding.put(v["привязка"]) + self.amount(v["привязка"]).put(v["сумма"])
        sender_only(v)
        return b

    def get(self, s):
        v = dict(сторона=r.step("сторона", a.side, s), привязка=r.step("привязка", a.binding, s))
        v["сумма"] = r.step("сумма", self.amount(v["привязка"]), s)
        sender_only(v)
        return v


class Refuse:
    """Таблица причин зависит от вида намерения."""
    tables = {True: Allowed(REASONS, [*CORE, *NEW]), False: Allowed(REASONS, CORE)}

    def reason(self, binding):
        return self.tables[kind_of(binding) in ("ORDER", "ACT", "APPEAL", "PAY")]

    def put(self, v):
        b = (a.side.put(v["сторона"]) + a.binding.put(v["привязка"]) + self.reason(v["привязка"]).put(v["причина"])
             + a.balances.put(v["остатки"]))
        sender_only(v)
        return b

    def get(self, s):
        v = dict(сторона=r.step("сторона", a.side, s), привязка=r.step("привязка", a.binding, s))
        v["причина"] = r.step("причина", self.reason(v["привязка"]), s)
        v["остатки"] = r.step("остатки", a.balances, s)
        sender_only(v)
        return v


a.content.cases["PREPARE"] = Prepare()
a.content.cases["REFUSE"] = Refuse()
# PAY не бывает в BIND, LINK, DENY и в подаче: у него нет запроса
a.content.cases["BIND"] = Checked(lambda v: link(kind_of(v["привязка"]) != "PAY"), *a.content.cases["BIND"].fields)
for n in ("LINK", "DENY"):
    a.content.cases[n] = Checked(lambda v: link(v["намерение"]["kind"] != "PAY"), *a.content.cases[n].fields)
a.given.cases["подача"] = Checked(lambda v: link(v["намерение"]["kind"] != "PAY"), *a.given.cases["подача"].fields)
swap(a.content.cases["EVIDENCE"], "verdict", a.Code(PREPARED=0, **REASONS))
for n in ("EVIDENCE", "RESULT", "APPLY"):
    swap(a.content.cases[n], "op_id", any_x)

# ---------------------------------------------------------------- события и реестр

FLAGS = ("проверять всё", "доступ", "ложный вердикт", "запрет")
flag = a.Code(*FLAGS)
history_key = a.Rec(("ключ", b32), ("класс", any_class))
volumes = a.List(u32p, 99)
signature = a.Rec(("номер", a.index), ("алгоритм", a.Code("ML-DSA-65")), ("подпись", sig))
number_links = lambda v: link((v["unit_id"] == 0 and v["попытка"] == 0) if v["назначение"] == "хранители"
                              else (v["unit_id"] > 0 and v["попытка"] > 0))
event = cases(
    ("число", 1, Checked(number_links, ("заказ", job), ("назначение", a.Code("хранители", "проверка", "спор", "довыбор")), ("unit_id", u32),
                         ("попытка", u32), ("число", b32), ("время", time), ("источник", block_ref))),
    ("итог аукциона", 2, a.Rec(("заказ", job), ("победитель", a.Option(a.Rec(("ставка", b32), ("цена", pos)))), ("основание", block_ref))),
    ("заказ закончен", 3, a.Rec(("заказ", job), ("остаток", num))),
    ("передача истории", 4, a.Rec(("номер", pos), ("список", a.List(
        a.Rec(("ключ", b32), ("класс", any_class), ("a", u32), ("b", u32), ("v", u32), ("объёмы", volumes)), 256, 1,
        rising(lambda x: history_key.put({n: x[n] for n in ("ключ", "класс")})))))),
    ("снимок принят", 5, a.Rec(("комитет", a.lab), ("epoch", num), ("начало", b33), ("h", pos), ("хеш", b32), ("размер", pos),
                               ("исполнитель", b32), ("подписи", a.List(signature, 100, 1, rising(lambda x: x["номер"]))))),
    ("проверок нет", 6, a.Rec(("ключ", b32), ("запрос", pos))),
    ("отметка", 7, a.Rec(("ключ", b32), ("вид", a.Code(**{"проверять всё": 1, "запрет": 2})), ("до", time), ("источник", block_ref))))
work = Checked(lambda v: link(v["конец"] > v["начало"]), ("начало", b33), ("конец", b33), ("h", pos), ("хеш", b32), ("размер", pos), ("баллы", num))
registry = cases(
    ("список внутренней работы", 1, a.Rec(("день", num), ("работы", a.List(work, 1024, 1, rising(lambda x: x["начало"]))))),
    ("заявка внутренней работы", 2, a.Rec(("день", num), ("работа", u32), ("цена", num), ("разрешение", permit))),
    ("апелляция", 3, a.Rec(("op_id", a.op_id), ("заказ", job), unit, attempt, ("кто", a.Code("исполнитель", "проверяющий")),
                           ("записи", a.List(block_ref, 8, 1)))),
    ("итог апелляции", 4, a.Rec(("op_id", a.op_id), ("итог", a.Code("верно", "неверно", "нет")))),
    ("отметка", 5, a.Rec(("ключ", b32), ("вид", flag), ("заказ", job), unit, ("до", time))))

extend(a.content,
       ORDER_ACT=(35, a.Rec(("заказ", job), ("действие", order_actions))),
       ORDER_BIND=(36, Checked(lambda v: link(kind_of(v["привязка"]) == "PAY"), ("привязка", a.binding))),
       ACT_ACCEPT=(37, Checked(lambda v: link(kind_of(v["привязка"]) == "ACT"), ("привязка", a.binding))),
       ACT_REFUSE=(38, a.Rec(("op_id", a.op_id), ("причина", Allowed(REASONS, ["RECIPIENT", *NEW])))),
       ORDER_EVENT=(39, a.Rec(("событие", event))),
       MARKET_REG=(40, a.Rec(("запись", registry))))
extend(a.given, **{"действие заказа": (21, a.Rec(("заказ", job), ("действие", order_actions)))})

# ---------------------------------------------------------------- ключи корня

ids = lambda high: a.List(b32, high, 0, increasing)
order_state = a.Code("открыт", "закрыт", "закончен")
assignment = a.Rec(("исполнитель", b32), ("p", pos), ("заявка", b32), ("аренда", num))
submission = a.Rec(("итог", a.Code("результат", "вход неверен")), ("хеш", b32), ("размер", pos))
yes = a.Code(нет=0, да=1)
open_x = a.Code(**{"нет": 0, "есть X": 1})
abort = a.Rec(("высота", num), ("по_сроку", a.Code(отказ=0, срок=1)))
STATES = ("FUNDED", "LEASED", "SUBMITTED", "DISPUTED", "ACCEPTED", "PAID", "REFUNDED")


def unit_links(v):
    at = STATES.index(v["состояние"]) + 1
    link((v["назначение"] is not None) == (2 <= at <= 6))
    link((v["сдача"] is not None) == (3 <= at <= 6))


extend(a.pair_key,
       заказ=(6, a.Rec(("позиция", order_place))),
       единица=(7, a.Rec(("позиция", order_place), unit)),
       долг=(8, a.Rec(("позиция", order_place), ("ключ", b32))),
       отбор=(9, a.Rec(("позиция", order_place))),
       **{"открытые заказы": (10, a.Rec(("начало", b33))),
          "история": (21, history_key),
          "отметки": (22, a.Rec(("ключ", b32), ("вид", flag)))})
VALUES = {
    "заказ": a.Rec(("карта", b32), ("условия", terms), ("b0", num), ("Z", num), ("W", num), ("связано", num), ("состояние", order_state),
                   ("открыт", num), ("закрыт", a.Option(num)), ("нерабочих", num), ("номер_возврата", u32), ("возвраты_открыты", num),
                   ("abort_возврата", a.Option(abort)), ("abort_последнего", u32), ("хранители", a.Option(b32)), ("вход", ids(2))),
    "единица": Checked(unit_links, ("вход", b32), ("объём", u32p), ("состояние", a.Code(*STATES)), ("u", num), ("попытка", u32),
                       ("назначение", a.Option(assignment)), ("сдача", a.Option(submission)), ("c1", num), ("c2", num), ("phi", num),
                       ("срок", a.Option(num)), ("число_до", a.Option(num)),
                       ("спор", a.Code("нет", "ждёт", "идёт", "верно", "неверно", "апелляция", "закрыт")),
                       ("открыл", a.Code("не было", "вердикт", "возражение")),
                       ("довыбор", a.Code("не было", "идёт", "кончился")), ("молчали", ids(2)), ("сорвали", ids(64)), ("новичкам_нет", yes),
                       ("номер_расчёта", u32), ("открыт_расчёт", yes), ("обращение", a.Option(num)),
                       ("abort", a.Option(abort))),
    "долг": a.Rec(("сумма", num), ("номер", u32), ("открыта", open_x)),
    "отбор": a.Rec(("высота", num), ("следующая", u32p)),
    "открытые заказы": a.Rec(("конец", b33), ("заказы", a.List(job, 4096, 1, rising(job.put)))),
    "история": a.Rec(("a", u32), ("b", u32), ("v", u32), ("объёмы", volumes)),
    "отметки": a.Rec(("времена", a.List(time, 64, 1, increasing))),
}
# ключи вызова тоже нужны: порча кода ключа читает и их значения
a.pair_value.update(VALUES, контракт=call.value, **{"версия раздела": call.partition_value, "версия контракта": call.contract_value})

VALUE_NAMES = {"заказ": "значение заказа", "единица": "значение единицы", "долг": "значение долга", "отбор": "значение отбора",
               "открытые заказы": "значение открытых заказов", "история": "значение истории", "отметки": "значение отметок"}
TYPES = {"намерение": intent, "карточка": card, "пакет значений": package, "запись роли": a.record, "вход": a.given,
         "ключ корня": a.pair_key, **{VALUE_NAMES[k]: t for k, t in VALUES.items()}}

# ---------------------------------------------------------------- проверка ответа open_jobs

SERVICE = ("история", "отметки")
order_at = lambda j: "04" + j["связь"]


def proves(v, root, asked):
    """Четыре шага docs/adr/0003-node-journal-root.md#root и корень комитета из заголовка."""
    if v["ключ"] != asked or a.committee_root(v["корни"]) != root:
        return False
    kind, f = v["ключ"]
    if kind in SERVICE:
        want = v["корни"]["служебное дерево"]
    else:
        at = f["начало"] if kind == "открытые заказы" else order_at(f["позиция"])
        found = [x["корень"] for x in v["корни"]["строки"] if x["начало"] <= at < x["конец"]]
        if not found:
            return False
        want = found[0]
    way, near = a.H("ключ", a.pair_key.put(v["ключ"])), v["соседи"]
    end, x = v["конец"]
    if end == "значение":
        node = a.H("лист", way, a.H("значение", a.pair_value[kind].put(x)))
    elif end == "пусто":
        node = a.ZERO
    else:
        alien = bytes.fromhex(x["путь"])
        if alien == way or any(a.bit(alien, d) != a.bit(way, d) for d in range(len(near))):
            return False
        node = a.H("лист", alien, bytes.fromhex(x["хеш значения"]))
    for d in reversed(range(len(near))):
        n = bytes.fromhex(near[d])
        node = a.H("узел", n, node) if a.bit(way, d) else a.H("узел", node, n)
    return node.hex() == want


def jobs_answer(b, root, start):
    """Вид отказа чтения, номер первого неверного шага списка или «верно»."""
    try:
        v = a.read(a.key_proof, b)
    except a.Refuse as e:
        return r.NAMES[str(e)]
    if not proves(v, root, ["открытые заказы", {"начало": start}]):
        return 1
    rows = [x for x in v["корни"]["строки"] if x["начало"] == start]
    end, x = v["конец"]
    if not rows or end == "значение" and x["конец"] != rows[0]["конец"]:
        return 2
    if end == "значение" and not all(rows[0]["начало"] <= order_at(j) < rows[0]["конец"] for j in x["заказы"]):
        return 3
    return "верно"


class Answer:
    """Образец «ответ open_jobs»: байты доказательства, корень и начало спросившего."""
    def __init__(self, root, start):
        self.root, self.start = root, start

    def put(self, v):
        return a.key_proof.put(v)

    def get(self, s):
        return a.key_proof.get(s)


read_answer = r.answer
r.answer = lambda t, b: jobs_answer(b, t.root, t.start) if isinstance(t, Answer) else read_answer(t, b)
ACCEPTED = ("принято", "верно")

# ---------------------------------------------------------------- образцы

sha = lambda s: hashlib.sha256(s.encode()).digest()
fake = lambda key, sign: {"алгоритм": "ML-DSA-65", "ключ": (bytes([key]) * 1952).hex(), "подпись": (bytes([sign]) * 3309).hex()}
CUSTOMER, WORKER, INPUT_KEEPER = fake(0x11, 0x12), fake(0x22, 0x23), fake(0x33, 0x34)
CHECKER, JUDGE, ONE_TIME, ISSUER, INTERNAL = fake(0x66, 0x67), fake(0x77, 0x78), fake(0x88, 0x89), fake(0x99, 0x9a), fake(0xbb, 0xbc)
KEEPERS = sorted((fake(0x44, 0x45), fake(0x55, 0x56)), key=key_id)
right = lambda p: a.H("право", b"\1", bytes.fromhex(p["ключ"])).hex()
GENESIS = sha("TEST genesis market")
var = lambda case, **f: [case, f]
h = lambda s: sha(s).hex()

SALT = h("TEST salt")
salted = lambda label, value: a.H("соль", bytes.fromhex(SALT), a.lab.put(label), value).hex()
PACKAGE = {"соль": SALT, "входы": [{"unit_id": u, "файл": h(f"TEST input {u}"), "размер": 5_000_000 * u} for u in (1, 2, 3)],
           "образ": {"файл": h("TEST image"), "размер": 300_000_000}, "версии": [b"blender-4.2".hex(), b"blender-4.2.1".hex()],
           "критерий": b"TEST: frames match".hex(), "письмо": {"адрес": b"TEST mailbox".hex(), "ключ": b"TEST letter key".hex()}}
VERSIONS = a.List(text(128), 64, 1, increasing).put(PACKAGE["версии"])
LIMITS = {"cpu": 4000, "gpu": 1, "память": 16384, "диск": 20480, "сеть": 1024, "время": 3600, "результат": 512}


def make_card(**over):
    t = {"класс": "Blender", "размер_трафика": None, "ступени": 4, "образ": salted("IMAGE", bytes.fromhex(PACKAGE["образ"]["файл"])),
         "версии": salted("VERSIONS", VERSIONS), "профиль": "X86_CUDA_550", "пределы": LIMITS, "режим": "Public", "критерий_v": 1,
         "критерий": salted("CRITERION", bytes.fromhex(PACKAGE["критерий"])), "q": 1000, "c1": 80, "c2": 360, "phi": 100, "t": 50, "история": 0,
         "L": 600, "K": 300, "D": 300, "S": 900, "C": 86400, "закрытый": None, "возврат": right(CUSTOMER)}
    t.update(over)
    return {"условия": t, "единицы": [{"unit_id": x["unit_id"], "вход": salted("INPUT", bytes.fromhex(x["файл"])), "объём": 1000 * x["unit_id"]}
                                      for x in PACKAGE["входы"]]}


CARD = make_card()
SEALED_CARD = make_card(класс="инференс", режим="Encrypted", закрытый={"контракт": sha("TEST contract auction")[:16].hex(), "раздел": "LOT1",
                                                                       "создатель": right(CUSTOMER), "H1": 2000, "H2": 3200})
TRAFFIC_CARD = make_card(класс="трафик", размер_трафика=512)
CARD_HASH = a.H("карта", card.put(CARD)).hex()


def tail(fee_limit=100, replay="TEST replay", priority="Standard", expiry=500):
    return {"expiry": expiry, "replay_key": sha(replay)[:16].hex(), "fee_limit": fee_limit, "priority": priority, "mode": "MODEL", "protection_v": 1}


def make(kind, **f):
    return {"chain_id": "TESTNET", "intent_v": 1, "kind": kind, **f}


link_of = lambda i: a.H("операция", GENESIS, intent.put(i)).hex()


def x_of(i):
    if i["kind"] == "PAY":
        return {"позиция": {"код": 4, "связь": i["заказ"]["связь"]}, "связь": link_of(i)}
    return {"позиция": {"код": 1, "право": i["source"]}, "связь": link_of(i)}


FIRST = make("ORDER", source=right(CUSTOMER), заказ=None, карточка=CARD, amount=20000, **tail())
JOB = x_of(FIRST)                                                   # job_id — это op_id резерва
PLACE = {"код": 4, "связь": JOB["связь"]}
TOP = make("ORDER", source=right(CUSTOMER), заказ=JOB, карточка=None, amount=500, **tail(replay="TEST replay top"))
BLOCK = {"комитет": "REG", "блок": h("TEST block REG"), "место": 1}
ADMISSION = {"класс": "Blender", "режим": "Public", "профиль": "X86_CUDA_550", "пределы": LIMITS, "срок": 1_798_329_600_000,
             "свидетельство": salted("ADMISSION", b"TEST evidence"), "эмитент": ISSUER}
HISTORY = {"a": 40, "b": 2, "v": 1, "h": 3, "время": 1_798_329_000_000, "источник": BLOCK}
result_hash = salted("RESULT", sha("TEST result"))
ANSWER = {"исход": "неверно", "причина": "критерий", "файл": salted("FILE", sha("TEST judge file")),
          "оценки": [{"запись": 120, "файл": "прошёл", "сравнение": "следует"},
                     {"запись": 125, "файл": "не показан", "сравнение": "не проверил"}]}
NONCE = h("TEST nonce")
commitment = a.H("обязательство", job.put(JOB), (1).to_bytes(4, "big"), (1).to_bytes(4, "big"), bytes.fromhex(key_id(JUDGE)),
                 reply.put(ANSWER), bytes.fromhex(NONCE)).hex()


def signed(name, who, **f):
    return [name, {**f, "разрешение": who}]


U1 = dict(unit_id=1, попытка=1)
OFFER = dict(номер=1, p=700, tau=1200, k=2, срок=5000, допуск=ADMISSION, справка=HISTORY, право=right(WORKER), вход=25)
ORDER_ACTS = {
    "заявка": signed("заявка", WORKER, **OFFER),
    "освобождение": signed("освобождение", WORKER, **U1),
    "подтверждение входа": signed("подтверждение входа", INPUT_KEEPER, карта=CARD_HASH),
    "сдача": signed("сдача", WORKER, **U1, итог="результат", хеш=result_hash, размер=4_000_000, подписано=1_000_000, доступность=KEEPERS),
    "вердикт": signed("вердикт", CHECKER, **U1, исход="расхождение", вид="повтор", профиль="X86_CUDA_550", критерий_v=1, объём=1010,
                      причина="критерий", файл=salted("FILE", sha("TEST checker file"))),
    "возражение": signed("возражение", CUSTOMER, **U1),
    "обязательство": signed("обязательство", JUDGE, **U1, обязательство=commitment),
    "раскрытие": signed("раскрытие", JUDGE, **U1, ответ=ANSWER, случайное=NONCE),
    "просьба о расчёте": signed("просьба о расчёте", WORKER, unit_id=1, номер=1, право=right(WORKER)),
    "просьба о плате": signed("просьба о плате", CHECKER, номер=1, право=right(CHECKER)),
    "просьба о возврате": signed("просьба о возврате", CUSTOMER, номер=1, сумма=500, право=right(CUSTOMER)),
    "победитель": signed("победитель", ONE_TIME, ставка=h("TEST bid"), tau=900, право=right(WORKER), допуск=ADMISSION,
                         доказательства=b"TEST proofs".hex()),
}
ACTS = {
    "заявка без справки": signed("заявка", WORKER, **{**OFFER, "справка": None, "вход": None}),
    "освобождение": ORDER_ACTS["освобождение"],
    "отметка о выдаче": signed("отметка о выдаче", CUSTOMER, unit_id=1),
    "закрытие": signed("закрытие", CUSTOMER),
    "право возврата": signed("право возврата", CUSTOMER, право=right(CUSTOMER)),
}
ACT_INTENTS = {n: make("ACT", source=right(CUSTOMER if x[1]["разрешение"] is CUSTOMER else WORKER), заказ=JOB, действие=x,
                       **tail(replay="TEST replay " + n)) for n, x in ACTS.items()}
APPEAL_INTENT = make("APPEAL", source=right(WORKER), заказ=JOB, действие=signed("апелляция", WORKER, **U1, кто="исполнитель"), amount=300,
                     **tail(replay="TEST replay appeal"))


def pay(reason, to, amount, номер=1):
    v = make("PAY", заказ=JOB, повод=reason, номер=номер, recipient=to, amount=amount, expiry=700, fee_limit=26, priority="Standard",
             mode="MODEL", protection_v=1)
    v["replay_key"] = replay_key(v)
    return v


PAYS = {"расчёт за единицу": pay(var("расчёт", unit_id=1), right(WORKER), 700),
        "плата роли": pay(var("плата роли", ключ=key_id(CHECKER)), right(CHECKER), 59),
        "последний возврат": pay(var("возврат"), right(CUSTOMER), 1500)}


def binding(i, members, **over):
    v = {"op_id": x_of(i), "намерение": i, "rules_v": 1, "epoch": 0, "bound_map": 0, "members": members, "decider": members[-1],
         "fee": 26, "fee_base": 10}
    return {**v, **over}


def rec(owner, seq, kind, **fields):
    return {"store_v": 1, "owner": owner, "seq": seq, "содержание": [kind, fields]}


ACT_BINDING = binding(ACT_INTENTS["заявка без справки"], ["KB", "KA"])
PAY_BINDING = binding(PAYS["расчёт за единицу"], ["KA", "KB"])
REMAINDERS = {**dict.fromkeys(("reserved", "order_reserved", "pledged", "accrued_fee", "pending_credit"), 0), "free": 5}
APPEAL_X = x_of(APPEAL_INTENT)
work_row = lambda lo, hi: {"начало": lo * 33, "конец": hi * 33, "h": 9, "хеш": h("TEST work " + lo), "размер": 64, "баллы": 1000}
EVENTS = {
    "число проверки": var("число", заказ=JOB, назначение="проверка", **U1, число=h("TEST number"), время=1_798_329_600_000, источник=BLOCK),
    "итог аукциона": var("итог аукциона", заказ=JOB, победитель={"ставка": h("TEST bid"), "цена": 650}, основание=BLOCK),
    "заказ закончен": var("заказ закончен", заказ=JOB, остаток=1500),
    "передача истории": var("передача истории", номер=1, список=sorted(
        [{"ключ": key_id(WORKER), "класс": "Blender", "a": 41, "b": 2, "v": 1, "объёмы": [1000, 2000]},
         {"ключ": key_id(WORKER), "класс": "инференс", "a": 1, "b": 0, "v": 0, "объёмы": []}], key=lambda x: (x["ключ"], CLASSES.index(x["класс"])))),
    "снимок принят": var("снимок принят", комитет="KB", epoch=2, начало="00" * 33, h=40, хеш=h("TEST snapshot"), размер=12,
                         исполнитель=key_id(INTERNAL), подписи=[{"номер": 0, "алгоритм": "ML-DSA-65", "подпись": (b"\xa1" * 3309).hex()},
                                                               {"номер": 1, "алгоритм": "ML-DSA-65", "подпись": (b"\xa2" * 3309).hex()}]),
    "проверок нет": var("проверок нет", ключ=key_id(WORKER), запрос=1),
    "отметка": var("отметка", ключ=key_id(WORKER), вид="запрет", до=1_798_900_000_000, источник=BLOCK),
}
ENTRIES = {
    "список внутренней работы": var("список внутренней работы", день=20_000, работы=[work_row("10", "20"), work_row("20", "30")]),
    "заявка внутренней работы": var("заявка внутренней работы", день=20_000, работа=0, цена=90, разрешение=INTERNAL),
    "апелляция": var("апелляция", op_id=APPEAL_X, заказ=JOB, **U1, кто="исполнитель", записи=[
        {"комитет": "KA", "блок": h("TEST block KA"), "место": 1}, {"комитет": "KA", "блок": h("TEST block KA"), "место": 4}]),
    "итог апелляции": var("итог апелляции", op_id=APPEAL_X, итог="верно"),
    "отметка": var("отметка", ключ=key_id(CHECKER), вид="ложный вердикт", заказ=JOB, unit_id=1, до=1_798_900_000_000),
}

# Ключи корня: значения, диапазоны и три комитета
ORDER_VALUE = {"карта": CARD_HASH, "условия": CARD["условия"], "b0": 10, "Z": 1280, "W": 130, "связано": 1400, "состояние": "закрыт",
               "открыт": 120, "закрыт": 400, "нерабочих": 2, "номер_возврата": 1, "возвраты_открыты": 500,
               "abort_возврата": {"высота": 390, "по_сроку": "отказ"}, "abort_последнего": 2, "хранители": h("TEST number keepers"), "вход": sorted([key_id(INPUT_KEEPER), key_id(CHECKER)])}
UNIT_VALUE = {"вход": CARD["единицы"][0]["вход"], "объём": 1000, "состояние": "DISPUTED", "u": 900, "попытка": 1,
              "назначение": {"исполнитель": key_id(WORKER), "p": 700, "аренда": 900,
                             # хеш 0a: job_id и поля заявки без разрешения
                             "заявка": a.H("заявка", job.put(JOB), *(t.put(OFFER[n]) for n, t in ACTIONS["заявка"][1].fields[:-1])).hex()},
              "сдача": {"итог": "результат", "хеш": result_hash, "размер": 4_000_000}, "c1": 39, "c2": 360, "phi": 100, "срок": 1300,
              "число_до": 1000, "спор": "идёт", "открыл": "вердикт", "довыбор": "кончился", "молчали": [key_id(CHECKER)],
              "сорвали": sorted([key_id(WORKER), key_id(INTERNAL)]), "новичкам_нет": "да", "номер_расчёта": 0, "открыт_расчёт": "нет",
              "обращение": 1200, "abort": {"высота": 1250, "по_сроку": "срок"}}


def jobs():
    """Заказы разных клиентов: три в первой строке диапазона, один в третьей и ещё один лишний в первой."""
    low, high, i = [], [], 0
    while len(low) < 4 or not high:
        x = x_of(make("ORDER", source=h(f"TEST customer {i}"), заказ=None, карточка=CARD, amount=20000, **tail()))
        (low if x["связь"] < "80" else high if x["связь"] >= "c0" else []).append(x)
        i += 1
    return sorted(low[:3], key=job.put), low[3], high[0]


LISTED, EXTRA, FAR = jobs()
EDGES = ["00" * 33, "0480" + "00" * 31, "04c0" + "00" * 31, "ff" * 33]
start_key = lambda i: ["открытые заказы", {"начало": EDGES[i]}]
pair = lambda key, value: (a.H("ключ", a.pair_key.put(key)), a.H("значение", a.pair_value[key[0]].put(value)))
DEBT = {"сумма": 59, "номер": 1, "открыта": "есть X"}
PICK = {"высота": 130, "следующая": 2}
STORY = {"a": 40, "b": 2, "v": 1, "объёмы": [1000, 2000]}
FLAG_TIMES = {"времена": [1_798_900_000_000, 1_799_000_000_000]}
KEYS = {
    "заказ": var("заказ", позиция=PLACE),
    "единица": var("единица", позиция=PLACE, unit_id=1),
    "долг": var("долг", позиция=PLACE, ключ=key_id(CHECKER)),
    "отбор": var("отбор", позиция=PLACE),
    "открытые заказы": start_key(0),
    "история": var("история", ключ=key_id(WORKER), класс="Blender"),
    "отметки": var("отметки", ключ=key_id(WORKER), вид="запрет"),
}
LIST = {"конец": EDGES[1], "заказы": LISTED}
KEY_VALUES = {"заказ": ORDER_VALUE, "единица": UNIT_VALUE, "долг": DEBT, "отбор": PICK, "открытые заказы": LIST, "история": STORY,
              "отметки": FLAG_TIMES}


def committee(listed):
    """Три строки: список заказов, пустое дерево и дерево с одним чужим ключом. Значение первой строки задаёт вызывающий."""
    first = [pair(start_key(0), listed)] + [pair(["отбор", {"позиция": {"код": 4, "связь": j["связь"]}}], PICK) for j in LISTED[:2]]
    third = [pair(["долг", {"позиция": {"код": 4, "связь": FAR["связь"]}, "ключ": key_id(CHECKER)}], DEBT)]
    trees = [first, [], third]
    service = [pair(KEYS["история"], STORY), pair(KEYS["отметки"], FLAG_TIMES)]
    roots = {"строки": [{"начало": EDGES[i], "конец": EDGES[i + 1], "корень": a.state_tree(t).hex()} for i, t in enumerate(trees)],
             "служебное дерево": a.state_tree(service).hex()}

    def proof(i):
        key = start_key(i)
        way = a.H("ключ", a.pair_key.put(key))
        near, leaf = a.prove(trees[i], way)
        if leaf is None:
            end = var("пусто")
        elif leaf[0] == way:
            end = var("значение", **listed)
        else:
            end = ["чужой лист", {"путь": leaf[0].hex(), "хеш значения": leaf[1].hex()}]
        return {"версия": 1, "ключ": key, "корни": roots, "соседи": [x.hex() for x in near], "конец": end}

    return a.committee_root(roots), proof


def open_jobs():
    root, proof = committee(LIST)
    foreign_root, foreign = committee({"конец": EDGES[1], "заказы": sorted(LISTED + [FAR], key=job.put)})
    end_root, wrong_end = committee({"конец": EDGES[2], "заказы": LISTED})
    return {"ответ open_jobs: полный список": (proof(0), root, EDGES[0], "верно"),
            "ответ open_jobs: заказов нет, конец «пусто»": (proof(1), root, EDGES[1], "верно"),
            "ответ open_jobs: заказов нет, чужой лист": (proof(2), root, EDGES[2], "верно"),
            "ответ open_jobs: в списке комитета заказ вне диапазона": (foreign(0), foreign_root, EDGES[0], 3),
            "ответ open_jobs: конец значения не равен концу строки": (wrong_end(0), end_root, EDGES[0], 2)}


# Хеши и подписанные байты: назначение, поля по строке таблицы и значения. Это вычисление, порчей у них нет.
class Raw:
    """Значение под солью: байты без длины."""
    def put(self, v):
        return bytes.fromhex(v)


offer_fields = a.Rec(*ACTIONS["заявка"][1].fields[:-1])
FIELDS = {                                                               # имена — из таблицы «Имена в данные»
    "07": (("соль", b32), ("метка", a.lab), ("значение", Raw())),
    "08": (("job_id", job), unit, attempt, ("ключ", b32), ("ответ", reply), ("случайное", b32)),
    "09": (("ключ", b32), number),
    "0a": (("job_id", job), ("заявка", offer_fields)),
    "0b": (("карточка", card),),
    "8d": event.cases["снимок принят"].fields[:-1],
    "8e": registry.cases["заявка внутренней работы"].fields[:-1],
}
action_code = a.Code(**{n: c for n, (c, _) in ACTIONS.items()}, доступность=18)
DOWNLOAD = (unit, attempt, ("хеш", b32), ("размер", pos))               # поля действия 18


def parts(purpose, data):
    """Пары «имя, байты» по порядку строки таблицы назначений."""
    if purpose == "8c":
        kind = data["код"]
        fields_ = a.Rec(*(DOWNLOAD if kind == "доступность" else ACTIONS[kind][1].fields[:-1]))
        data_fields = (("job_id", job), ("код", action_code), ("поля", fields_))
    else:
        data_fields = FIELDS[purpose]
    assert list(data) == [n for n, _ in data_fields], (purpose, list(data))
    return [(n, t.put(data[n])) for n, t in data_fields]


def compute(purpose, body_, genesis=GENESIS):
    """Хеш (назначения 07–0b) или подписанные байты (8c–8e, алгоритм 1)."""
    head = bytes([int(purpose, 16)])
    if purpose < "80":
        return hashlib.sha256(head + body_).digest()
    return head + b"\1" + genesis + body_


def calc(purpose, data):
    return compute(purpose, b"".join(x for _, x in parts(purpose, data)))


def pick(v, data_fields):
    return {n: v[n] for n, _ in data_fields}


def calculations():
    salted_values = {"INPUT": PACKAGE["входы"][0]["файл"], "IMAGE": PACKAGE["образ"]["файл"], "VERSIONS": VERSIONS.hex(),
                     "CRITERION": PACKAGE["критерий"], "RESULT": sha("TEST result").hex(), "FILE": sha("TEST judge file").hex(),
                     "ADMISSION": b"TEST evidence".hex()}
    hashes = {f"хеш 07: {n}": ("07", {"соль": SALT, "метка": n, "значение": v}) for n, v in salted_values.items()}
    hashes.update({
        "хеш 08: обязательство решающего": ("08", {"job_id": JOB, **U1, "ключ": key_id(JUDGE), "ответ": ANSWER, "случайное": NONCE}),
        "хеш 09: replay_key платы роли": ("09", {"ключ": key_id(CHECKER), "номер": 1}),
        "хеш 0a: цена входа новичка": ("0a", {"job_id": JOB, "заявка": pick(OFFER, offer_fields.fields)}),
        "хеш 0b: карточка": ("0b", {"карточка": CARD}),
    })
    # те же значения стоят в других образцах
    got = {p: calc(p, d).hex() for p, d in hashes.values()}
    assert got["08"] == commitment and got["0b"] == CARD_HASH and got["0a"] == UNIT_VALUE["назначение"]["заявка"]
    assert got["09"][:32] == PAYS["плата роли"]["replay_key"] and calc(*hashes["хеш 07: RESULT"]).hex() == result_hash
    verdict = ORDER_ACTS["вердикт"][1]
    signatures = {
        "подписанные байты 8c: вердикт": ("8c", {"job_id": JOB, "код": "вердикт", "поля": pick(verdict, ACTIONS["вердикт"][1].fields[:-1])}),
        "подписанные байты 8c: доступность, действие 18": ("8c", {"job_id": JOB, "код": "доступность", "поля": {**U1, "хеш": result_hash, "размер": 4_000_000}}),
        "подписанные байты 8d: снимок получен": ("8d", pick(EVENTS["снимок принят"][1], FIELDS["8d"])),
        "подписанные байты 8e: заявка на внутреннюю работу": ("8e", pick(ENTRIES["заявка внутренней работы"][1], FIELDS["8e"])),
    }
    return {**{n: ("хеш", v) for n, v in hashes.items()}, **{n: ("подписанные байты", v) for n, v in signatures.items()}}


CALC = ("хеш", "подписанные байты")


def calc_fields(kind, purpose, data):
    pairs = [[n, pack(x.hex())] for n, x in parts(purpose, data)]
    if kind == "хеш":
        return {"назначение": purpose, "данные": pairs}
    return {"назначение": purpose, "алгоритм": 1, "genesis_id": GENESIS.hex(), "данные": pairs}


INSIDE = "04a0" + "00" * 31                                             # внутри второй строки, её дерево пусто


def more_jobs():
    """Начало внутри строки (шаг 2) и заказ ниже начала строки в списке комитета (шаг 3)."""
    root, proof = committee(LIST)
    inside = {**proof(1), "ключ": ["открытые заказы", {"начало": INSIDE}]}
    key = start_key(1)
    listed = {"конец": EDGES[3], "заказы": sorted([LISTED[0], FAR], key=job.put)}
    roots = {"строки": [{"начало": EDGES[0], "конец": EDGES[1], "корень": a.ZERO.hex()},
                        {"начало": EDGES[1], "конец": EDGES[3], "корень": a.state_tree([pair(key, listed)]).hex()}],
             "служебное дерево": a.ZERO.hex()}
    below = {"версия": 1, "ключ": key, "корни": roots, "соседи": [], "конец": var("значение", **listed)}
    return {"ответ open_jobs: начало внутри строки": (inside, root, INSIDE, 2),
            "ответ open_jobs: в списке комитета заказ ниже начала строки": (below, a.committee_root(roots), EDGES[1], 3)}


def samples():
    out = {}
    add = lambda n, kind, v: out.__setitem__(n, (kind, v))
    add("намерение ORDER: первый резерв с карточкой", "намерение", FIRST)
    add("намерение ORDER: пополнение", "намерение", TOP)
    for n, v in ACT_INTENTS.items():
        add("намерение ACT: " + n, "намерение", v)
    add("намерение APPEAL: взнос апелляции", "намерение", APPEAL_INTENT)
    for n, v in PAYS.items():
        add("намерение PAY: " + n, "намерение", v)

    asked = {"chain_id": "TESTNET", "authority": FIRST["source"], "method": "подача",
             "request_id": {"позиция": JOB["позиция"], "случайная часть": sha("TEST request")[:16].hex()}}
    add("BIND: привязка ORDER первого резерва с b0, Z, W", "запись роли",
        rec("KA", 1, "BIND", запрос=asked, привязка=binding(FIRST, ["KA"], b0=10, Z=1280, W=130)))
    add("PREPARE: привязка ACT, сторона отправителя", "запись роли",
        rec("KB", 2, "PREPARE", сторона="отправитель", привязка=ACT_BINDING, сумма=26))
    add("REFUSE: ACT, причина BANNED", "запись роли",
        rec("KB", 3, "REFUSE", сторона="отправитель", привязка=ACT_BINDING, причина="BANNED", остатки=REMAINDERS))
    add("EVIDENCE: новая причина NOT_ADMITTED", "запись роли",
        rec("KA", 4, "EVIDENCE", op_id=ACT_BINDING["op_id"], сторона="получатель", verdict="NOT_ADMITTED",
            основание=var("чужая", комитет="KA", блок=h("TEST block KA"), место=2), height=40))
    add("RESULT: X расчёта, код позиции 4", "запись роли", rec("KA", 5, "RESULT", op_id=PAY_BINDING["op_id"], основание="набор полон", height=41))
    add("APPLY: X расчёта, код позиции 4", "запись роли",
        rec("KA", 6, "APPLY", op_id=PAY_BINDING["op_id"], сторона="отправитель", итог=var("своя", seq=5),
            проводка=var("списание", released=700, accrued=26, burned=0)))
    add("ORDER_BIND: расчёт за единицу", "запись роли", rec("KA", 7, "ORDER_BIND", привязка=PAY_BINDING))
    add("ACT_ACCEPT: заявка", "запись роли", rec("KA", 8, "ACT_ACCEPT", привязка=ACT_BINDING))
    add("ACT_REFUSE: OFFERS_FULL", "запись роли", rec("KA", 9, "ACT_REFUSE", op_id=ACT_BINDING["op_id"], причина="OFFERS_FULL"))
    for n, v in ORDER_ACTS.items():
        add("ORDER_ACT: " + n, "запись роли", rec("KA", 10, "ORDER_ACT", заказ=JOB, действие=v))
    for n, v in EVENTS.items():
        add("ORDER_EVENT: " + n, "запись роли", rec("KA", 11, "ORDER_EVENT", событие=v))
    for n, v in ENTRIES.items():
        add("MARKET_REG: " + n, "запись роли", rec("REG", 12, "MARKET_REG", запись=v))
    add("вход «действие заказа»: сдача", "вход", var("действие заказа", заказ=JOB, действие=ORDER_ACTS["сдача"]))
    add("карточка Blender без закрытого отбора", "карточка", CARD)
    add("карточка инференса с закрытым отбором", "карточка", SEALED_CARD)
    add("карточка трафика с размером единицы", "карточка", TRAFFIC_CARD)
    add("пакет значений с письмом", "пакет значений", PACKAGE)
    for n, v in KEYS.items():
        add("ключ корня: " + n, "ключ корня", v)
    for n, v in KEY_VALUES.items():
        add(VALUE_NAMES[n], VALUE_NAMES[n], v)
    for n, v in {**open_jobs(), **more_jobs()}.items():
        add(n, "ответ open_jobs", v)
    for n, (kind, v) in calculations().items():
        add(n, kind, v)
    return out


def pack(put):
    """Рецепт вызова; участок без повторов длиннее 2000 знаков режется на части."""
    got = short_pack(put)
    if isinstance(got, str) and len(got) <= 2000:
        return got
    parts = [got] if isinstance(got, str) else got
    return [q for p in parts for q in ([p[i:i + 2000] for i in range(0, len(p), 2000)] if isinstance(p, str) else [p])]


short_pack, call.pack = call.pack, pack
unpack = lambda x: bytes.fromhex(x if isinstance(x, str) else "".join(p if isinstance(p, str) else p[0] * p[1] for p in x))
line = lambda v: json.dumps(v, ensure_ascii=False)


def samples_file():
    out = {}
    for n, (kind, v) in samples().items():
        if kind == "ответ open_jobs":
            proof, root, start, answer = v
            b = a.key_proof.put(proof)
            assert jobs_answer(b, root, start) == answer, (n, jobs_answer(b, root, start))
            fields = {"корень": root, "начало": start, "ответ": answer}
        elif kind in CALC:
            b = calc(*v)
            fields = calc_fields(kind, *v)
        else:
            b = TYPES[kind].put(v)
            assert a.read(TYPES[kind], b) == v, n
            fields = a.short(v)
        out[n] = {"вид": kind, "длина": len(b), "поля": fields, "hex": pack(b.hex())}
    common_ = {"genesis_id": GENESIS.hex()}
    note = "Образцы рынка, TEST. Ключи и подписи — повтор одного байта, подписи не настоящие. Описание: docs/d2/format-market.md."
    return ('{"о файле": ' + line(note) + ',\n"общее": ' + line(common_) + ',\n"образцы": {\n'
            + ",\n".join(line(n) + ": " + line(v) for n, v in out.items()) + "\n}}\n")


# ---------------------------------------------------------------- порчи сверх правок одного поля

body = lambda v: v["содержание"][1]
act = lambda v: body(v)["действие"][1]
ev = lambda v: body(v)["событие"][1]
entry = lambda v: body(v)["запись"][1]
bound = lambda v: body(v)["привязка"]
terms_of = lambda v: v["условия"]
jobs_of = lambda v: v["конец"][1]["заказы"]


def top_up(v, **article_):
    bound(v)["намерение"].update(заказ=JOB, карточка=None)
    bound(v).update(b0=0, Z=0, W=0)
    bound(v).update(article_)


def as_kind(v, i, code):
    bound(v).update(намерение=i, op_id={"позиция": {"код": code, Position.name(code): JOB["связь"]}, "связь": JOB["связь"]})


def transfer():
    return make("TRANSFER", source=right(CUSTOMER), recipient=right(WORKER), amount=25, **tail())


def no_article(v):
    for n, _ in article:
        bound(v).pop(n, None)


def pay_in(v, kind):
    """LINK или DENY с намерением PAY вместо содержания записи."""
    i = PAYS["расчёт за единицу"]
    asked = {"chain_id": "TESTNET", "authority": right(CUSTOMER), "method": "подача",
             "request_id": {"позиция": JOB["позиция"], "случайная часть": sha("TEST request")[:16].hex()}}
    f = {"запрос": asked, "op_id": JOB, "намерение": i}
    if kind == "DENY":
        f.update(height=51, fee=0, ответ="EXPIRED")
    v.update(содержание=[kind, f])


def submit_pay(v):
    i = PAYS["расчёт за единицу"]
    asked = {"chain_id": "TESTNET", "authority": right(CUSTOMER), "method": "подача",
             "request_id": {"позиция": JOB["позиция"], "случайная часть": sha("TEST request")[:16].hex()}}
    core = {**CUSTOMER, "алгоритм": 1}
    v[:] = ["подача", {"запрос": asked, "намерение": i, "разрешение": core, "обращение": core}]


change = lambda f: lambda **kw: lambda v: f(v).update(kw)
on_v, on_body, on_act, on_ev, on_entry, on_terms = (change(f) for f in (lambda v: v, body, act, ev, entry, terms_of))
on_bound = change(bound)
P_KEYS = ["расчёт за единицу", "плата роли", "последний возврат"]
CASES = {
    "намерение ORDER: первый резерв с карточкой": [
        ("и заказ, и карточка", "связь", on_v(заказ=JOB)),
        ("нет ни заказа, ни карточки", "связь", on_v(карточка=None)),
        ("карточка: размер трафика не у трафика", "связь", lambda v: v["карточка"]["условия"].update(размер_трафика=1)),
    ],
    **{"намерение PAY: " + n: [("replay_key не от повода", "связь", on_v(replay_key="ff" * 16)),
                               ("priority Economy", "код", on_v(priority="Economy")),
                               ("priority Priority", "код", on_v(priority="Priority"))] for n in P_KEYS},
    "BIND: привязка ORDER первого резерва с b0, Z, W": [
        ("пополнение с нулями", "принято", lambda v: top_up(v)),
        ("пополнение с b0", "связь", lambda v: top_up(v, b0=1)),
        ("пополнение с Z", "связь", lambda v: top_up(v, Z=1)),
        ("пополнение с W", "связь", lambda v: top_up(v, W=1)),
        ("первый резерв с нулями", "принято", on_bound(b0=0, Z=0, W=0)),
        ("код позиции 4 у ORDER", "связь", lambda v: bound(v)["op_id"].update(позиция=PLACE)),
        ("BIND с намерением PAY", "связь", lambda v: (no_article(v), as_kind(v, PAYS["расчёт за единицу"], 4))),
        ("LINK с намерением PAY", "связь", lambda v: pay_in(v, "LINK")),
        ("DENY с намерением PAY", "связь", lambda v: pay_in(v, "DENY")),
    ],
    "PREPARE: привязка ACT, сторона отправителя": [
        ("ACT, сторона получателя", "связь", on_body(сторона="получатель")),
        ("ACT, сумма 0", "принято", on_body(сумма=0)),
        ("код позиции 4 у ACT", "связь", lambda v: bound(v)["op_id"].update(позиция=PLACE)),
        ("перевод, сумма 0", "предел", lambda v: (as_kind(v, transfer(), 1), body(v).update(сумма=0))),
        ("ORDER, сторона получателя", "принято", lambda v: (as_kind(v, TOP, 1), bound(v).update(b0=0, Z=0, W=0), body(v).update(сторона="получатель"))),
        ("ORDER, сумма 0", "предел", lambda v: (as_kind(v, TOP, 1), bound(v).update(b0=0, Z=0, W=0), body(v).update(сумма=0))),
        ("APPEAL, сторона получателя", "принято", lambda v: (as_kind(v, APPEAL_INTENT, 1), body(v).update(сторона="получатель"))),
        ("APPEAL, сумма 0", "предел", lambda v: (as_kind(v, APPEAL_INTENT, 1), body(v).update(сумма=0))),
        ("PAY, сторона получателя", "принято", lambda v: (as_kind(v, PAYS["расчёт за единицу"], 4), body(v).update(сторона="получатель"))),
        ("PAY с кодом позиции 1", "связь", lambda v: as_kind(v, PAYS["расчёт за единицу"], 1)),
        ("PAY, сумма 0", "предел", lambda v: (as_kind(v, PAYS["расчёт за единицу"], 4), body(v).update(сумма=0))),
    ],
    "REFUSE: ACT, причина BANNED": [
        ("ACT, отказ получателя", "связь", on_body(сторона="получатель")),
        ("ACT, причина REPLAY", "принято", on_body(причина="REPLAY")),
        ("ACT, причина LIMIT", "принято", on_body(причина="LIMIT")),
        ("ACT, причина TOO_LATE", "принято", on_body(причина="TOO_LATE")),
        ("ACT, причина вызова 6", "код", on_body(причина="VERSION")),
        ("ACT, причина вызова 10", "код", on_body(причина="PROOF_INVALID")),
        ("перевод с причиной 11", "код", lambda v: (as_kind(v, transfer(), 1), body(v).update(причина="NOT_READY"))),
        ("перевод с причиной 6", "код", lambda v: (as_kind(v, transfer(), 1), body(v).update(причина="VERSION"))),
        ("вызов с причиной 23", "код", lambda v: (as_kind(v, call.W, 1), body(v).update(причина="TOO_LATE"))),
    ],
    "EVIDENCE: новая причина NOT_ADMITTED": [
        ("verdict 23", "принято", on_body(verdict="TOO_LATE")),
        ("код позиции 4", "принято", lambda v: body(v)["op_id"].update(позиция=PLACE)),
        ("код позиции 2", "код", lambda v: body(v)["op_id"]["позиция"].update(код=2)),
    ],
    "RESULT: X расчёта, код позиции 4": [("код позиции 3", "код", lambda v: body(v)["op_id"]["позиция"].update(код=3))],
    "APPLY: X расчёта, код позиции 4": [("код позиции 5", "код", lambda v: body(v)["op_id"]["позиция"].update(код=5))],
    "ORDER_BIND: расчёт за единицу": [
        ("намерение ACT", "связь", lambda v: as_kind(v, ACT_INTENTS["закрытие"], 1)),
        ("PAY с кодом позиции 1", "связь", lambda v: as_kind(v, PAYS["расчёт за единицу"], 1)),
    ],
    "ACT_ACCEPT: заявка": [
        ("намерение PAY", "связь", lambda v: as_kind(v, PAYS["расчёт за единицу"], 4)),
        ("намерение APPEAL", "связь", lambda v: as_kind(v, APPEAL_INTENT, 1)),
    ],
    "ACT_REFUSE: OFFERS_FULL": [
        ("причина RECIPIENT", "принято", on_body(причина="RECIPIENT")),
        *[(f"причина {n}", "код", on_body(причина=n)) for n in ("REPLAY", "CONFLICT", "INSUFFICIENT", "LIMIT", "PROOF_INVALID")],
        ("код позиции 4", "код", lambda v: body(v)["op_id"]["позиция"].update(код=4)),
    ],
    "ORDER_ACT: сдача": [
        ("ключи доступности не по порядку", "порядок", lambda v: act(v)["доступность"].reverse()),
        ("ключ доступности дважды", "порядок", on_act(доступность=KEEPERS[:1] * 2)),
        ("одна доступность", "предел", on_act(доступность=KEEPERS[:1])),
        ("итог «вход неверен», без подписанного объёма", "принято", on_act(итог="вход неверен", подписано=None)),
    ],
    "ORDER_ACT: вердикт": [
        ("верно с причиной", "связь", on_act(исход="верно")),
        ("расхождение без причины", "связь", on_act(причина="нет")),
        ("осмотр с объёмом", "связь", on_act(вид="осмотр", файл=None)),
        ("осмотр с файлом", "связь", on_act(вид="осмотр", объём=None)),
        ("осмотр без объёма и файла", "принято", on_act(вид="осмотр", объём=None, файл=None)),
        ("повтор без объёма и файла", "принято", on_act(объём=None, файл=None)),
        ("верно без причины", "принято", on_act(исход="верно", причина="нет")),
    ],
    "ORDER_ACT: раскрытие": [
        ("верно с причиной", "связь", lambda v: act(v)["ответ"].update(исход="верно")),
        ("неверно без причины", "связь", lambda v: act(v)["ответ"].update(причина="нет")),
        ("оценки не по порядку", "порядок", lambda v: act(v)["ответ"]["оценки"].reverse()),
        ("оценка одной записи дважды", "порядок", lambda v: act(v)["ответ"].update(оценки=act(v)["ответ"]["оценки"][:1] * 2)),
        ("оценок нет", "принято", lambda v: act(v)["ответ"].update(оценки=[])),
    ],
    "ORDER_EVENT: число проверки": [
        ("хранители с unit_id и попыткой", "связь", on_ev(назначение="хранители")),
        ("хранители только с unit_id", "связь", on_ev(назначение="хранители", попытка=0)),
        ("хранители только с попыткой", "связь", on_ev(назначение="хранители", unit_id=0)),
        ("хранители с нулями", "принято", on_ev(назначение="хранители", unit_id=0, попытка=0)),
        ("проверка с unit_id 0", "связь", on_ev(unit_id=0)),
        ("спор с попыткой 0", "связь", on_ev(назначение="спор", попытка=0)),
        ("довыбор с нулями", "связь", on_ev(назначение="довыбор", unit_id=0, попытка=0)),
    ],
    "ORDER_EVENT: итог аукциона": [("победителя нет", "принято", on_ev(победитель=None))],
    "ORDER_EVENT: передача истории": [
        ("строки не по порядку", "порядок", lambda v: ev(v)["список"].reverse()),
        ("ключ и класс дважды", "порядок", lambda v: ev(v).update(список=ev(v)["список"][:1] * 2)),
    ],
    "ORDER_EVENT: снимок принят": [
        ("номера не по порядку", "порядок", lambda v: ev(v)["подписи"].reverse()),
        ("номер дважды", "порядок", lambda v: ev(v).update(подписи=ev(v)["подписи"][:1] * 2)),
    ],
    "MARKET_REG: список внутренней работы": [
        ("начала не по порядку", "порядок", lambda v: entry(v)["работы"].reverse()),
        ("начало дважды", "порядок", lambda v: entry(v).update(работы=entry(v)["работы"][:1] * 2)),
        ("конец равен началу", "связь", lambda v: entry(v)["работы"][0].update(конец="10" * 33)),
        ("конец меньше начала", "связь", lambda v: entry(v)["работы"][0].update(конец="0f" * 33)),
    ],
    "карточка Blender без закрытого отбора": [
        ("размер трафика не у трафика", "связь", on_terms(размер_трафика=1)),
        ("единицы не по порядку", "порядок", lambda v: v["единицы"].reverse()),
        ("unit_id дважды", "порядок", lambda v: v.update(единицы=v["единицы"][:1] * 2)),
    ],
    "карточка инференса с закрытым отбором": [
        ("H2 = H1 + 1199", "связь", lambda v: terms_of(v)["закрытый"].update(H2=3199)),
        ("H2 больше H1 + 1200", "принято", lambda v: terms_of(v)["закрытый"].update(H2=3201)),
    ],
    "карточка трафика с размером единицы": [
        ("класс Blender с размером трафика", "связь", on_terms(класс="Blender")),
        ("трафик без размера", "связь", on_terms(размер_трафика=None)),
    ],
    "пакет значений с письмом": [
        ("входы не по порядку", "порядок", lambda v: v["входы"].reverse()),
        ("вход дважды", "порядок", lambda v: v.update(входы=v["входы"][:1] * 2)),
        ("версии не по порядку", "порядок", lambda v: v["версии"].reverse()),
        ("версия дважды", "порядок", lambda v: v.update(версии=v["версии"][:1] * 2)),
        ("продолжение раньше начала", "порядок", on_v(версии=["6100", "61"])),
        ("порядок по байтам, не по длине", "принято", on_v(версии=["6100", "62"])),
        ("письма нет", "принято", on_v(письмо=None)),
    ],
    "значение заказа": [
        ("ID входа не по порядку", "порядок", lambda v: v["вход"].reverse()),
        ("ID входа дважды", "порядок", lambda v: v.update(вход=v["вход"][:1] * 2)),
        ("условия: размер трафика не у трафика", "связь", lambda v: terms_of(v).update(размер_трафика=1)),
    ],
    "значение долга": [("номер 0: X ещё не было", "принято", on_v(номер=0, открыта="нет")),
                       ("сумма 0: долг выплачен, номер остаётся", "принято", on_v(сумма=0, открыта="нет"))],
    "значение единицы": [
        ("размер сдачи 0", "предел", lambda v: v["сдача"].update(размер=0)),
        ("объём 0", "предел", on_v(объём=0)),
        ("FUNDED с назначением и сдачей", "связь", on_v(состояние="FUNDED")),
        ("FUNDED с назначением без сдачи", "связь", on_v(состояние="FUNDED", сдача=None)),
        ("FUNDED без назначения и сдачи", "принято", on_v(состояние="FUNDED", назначение=None, сдача=None)),
        ("LEASED со сдачей", "связь", on_v(состояние="LEASED")),
        ("LEASED без сдачи", "принято", on_v(состояние="LEASED", сдача=None)),
        ("SUBMITTED без сдачи", "связь", on_v(состояние="SUBMITTED", сдача=None)),
        ("DISPUTED без назначения", "связь", on_v(назначение=None)),
        ("PAID с назначением и сдачей", "принято", on_v(состояние="PAID")),
        ("REFUNDED с назначением и сдачей", "связь", on_v(состояние="REFUNDED")),
        ("сорвали не по порядку", "порядок", lambda v: v["сорвали"].reverse()),
        ("сорвали: ID дважды", "порядок", lambda v: v.update(сорвали=v["сорвали"][:1] * 2)),
        ("молчали: ID дважды", "порядок", lambda v: v.update(молчали=v["молчали"] * 2)),
    ],
    "значение открытых заказов": [
        ("заказы не по порядку", "порядок", lambda v: v["заказы"].reverse()),
        ("заказ дважды", "порядок", lambda v: v.update(заказы=v["заказы"][:1] * 2)),
    ],
    "значение отметок": [
        ("времена не по порядку", "порядок", lambda v: v["времена"].reverse()),
        ("время дважды", "порядок", lambda v: v.update(времена=v["времена"][:1] * 2)),
    ],
    "вход «действие заказа»: сдача": [("подача с намерением PAY", "связь", submit_pay)],
    "ответ open_jobs: полный список": [
        ("одного заказа нет в значении", 1, lambda v: jobs_of(v).pop()),
        ("лишний заказ в значении", 1, lambda v: v["конец"][1].update(заказы=sorted(jobs_of(v) + [EXTRA], key=job.put))),
        ("заказ повторён", "порядок", lambda v: jobs_of(v).insert(0, jobs_of(v)[0])),
        ("job_id не по порядку", "порядок", lambda v: jobs_of(v).reverse()),
        ("доказательство другого диапазона", 1, lambda v: (v.clear(), v.update(committee(LIST)[1](1)))),
    ],
}
# правки байтов, которых запись не собирает: (случай, поле, новые байты, ответ)
ACT_PATH = "содержание/ORDER_ACT/действие"
BYTES = {
    "ORDER_ACT: заявка": [(f"код {c} не своего места", ACT_PATH, bytes([c]), "код") for c in (5, 13, 14, 16, 17, 18)],
    "намерение ACT: заявка без справки": [(f"код {c} не своего места", "ACT/действие", bytes([c]), "код") for c in (3, 4, 6, 7, 8, 9, 10, 11, 12, 15, 16, 18)],
    "намерение APPEAL: взнос апелляции": [(f"код {c} не своего места", "APPEAL/действие", bytes([c]), "код") for c in (1, 2, 5, 13, 14, 15, 18)],
    "вход «действие заказа»: сдача": [(f"код {c} не своего места", "действие заказа/действие", bytes([c]), "код") for c in (5, 13, 16, 18)],
    "EVIDENCE: новая причина NOT_ADMITTED": [("verdict 24", "содержание/EVIDENCE/verdict", bytes([24]), "код")],
    "ACT_REFUSE: OFFERS_FULL": [("причина 24", "содержание/ACT_REFUSE/причина", bytes([24]), "код")],
    "ORDER_ACT: возражение": [("код 5 с полями отметки о выдаче", ACT_PATH, bytes([5]) + (1).to_bytes(4, "big"), "код", 9)],
    "карточка Blender без закрытого отбора": [("класс 5", "условия/класс", bytes([5]), "код")],
}
def overlap(v):
    v["корни"]["строки"][1]["начало"] = "0470" + "00" * 31


def other_range(i):
    return lambda v: (v.clear(), v.update(committee(LIST)[1](i)))


CASES["ответ open_jobs: полный список"].append(("строки диапазонов пересекаются", "порядок", overlap))
CASES["ответ open_jobs: заказов нет, конец «пусто»"] = [
    ("строки диапазонов пересекаются", "порядок", overlap),
    ("доказательство другого диапазона", 1, other_range(0)),
]
CASES["ответ open_jobs: конец значения не равен концу строки"] = [
    ("строки диапазонов пересекаются", "порядок", overlap),
    ("конец значения исправлен, корень прежний", 1, lambda v: v["конец"][1].update(конец=EDGES[1])),
    ("доказательство другого диапазона", 1, other_range(1)),
]
def service_byte(v):
    old = v["корни"]["служебное дерево"]
    v["корни"]["служебное дерево"] = f"{int(old[:2], 16) ^ 1:02x}" + old[2:]


def own_leaf(v):
    """«Чужой лист» с путём самого ключа и хешем его значения: так подделывают «открытых заказов нет»."""
    value = a.pair_value[v["ключ"][0]].put(v["конец"][1])
    v["конец"] = ["чужой лист", {"путь": a.H("ключ", a.pair_key.put(v["ключ"])).hex(), "хеш значения": a.H("значение", value).hex()}]


def claim_of_unit_2(v):
    v["повод"][1]["unit_id"] = 2
    v["replay_key"] = replay_key(v)


CASES["намерение PAY: расчёт за единицу"].append(("unit_id 2 и номер 1 в replay_key", "принято", claim_of_unit_2))
CASES["ORDER_ACT: раскрытие"].append(
    ("оценок 9", "предел", lambda v: act(v)["ответ"].update(оценки=[{"запись": 100 + i, "файл": "прошёл", "сравнение": "следует"} for i in range(9)])))
CASES["карточка трафика с размером единицы"].append(("размер 1025", "предел", on_terms(размер_трафика=1025)))
CASES["ORDER_ACT: освобождение"] = [("job_id с кодом позиции 4", "код", lambda v: body(v)["заказ"]["позиция"].update(код=4))]
for n in ("заказ", "единица", "долг", "отбор"):
    CASES["ключ корня: " + n] = [("позиция с кодом 1", "код", lambda v: v[1]["позиция"].update(код=1))]
CASES["ответ open_jobs: полный список"] += [("служебное дерево: один байт другой", 1, service_byte),
                                           ("чужой лист с путём самого ключа", 1, own_leaf)]
CASES["ответ open_jobs: начало внутри строки"] = [
    ("строки диапазонов пересекаются", "порядок", overlap),
    ("доказательство начала строки", 1, other_range(1)),
]
CASES["ответ open_jobs: в списке комитета заказ ниже начала строки"] = [
    ("строки диапазонов пересекаются", "порядок", overlap),
    ("доказательство другого диапазона", 1, other_range(0)),
]
UNCHANGED = "ответ open_jobs: в списке комитета заказ вне диапазона"
done, seen, fields_seen, codes_added, context = set(), set(), set(), set(), {}


def rules(name, b, found):
    kind, v = context["samples"][name]
    t = context["types"][name]
    # поле, у которого любое значение верно: отказ даёт обрыв
    for at, field, path in found:
        fields_seen.add((kind, path))
        if (kind, path) not in seen:
            seen.add((kind, path))
            if all(r.answer(t, b[:i] + put + b[i + cut:]) in ACCEPTED for i, cut, put in r.edits(b, at, field)):
                yield path, (at, len(b) - at, b"")
    # r.build правит путь один раз, а у необязательного числа путь общий с признаком: края значения добавляются здесь
    # коды и варианты: первый свободный после последнего и первая дыра набора. Общие правки берут только 0 и 255
    for at, field, path in found:
        values = set(field.by) if isinstance(field, a.Code) else set(field.codes) if isinstance(field, OneOf) else None
        key = (kind, path, frozenset(values or ()))
        if values and key not in seen:
            seen.add(key)
            hole = sorted(set(range(min(values), max(values))) - values)[:1]
            for code in [*hole, max(values) + 1]:
                got = r.answer(t, b[:at] + bytes([code]) + b[at + 1:])
                assert got == "код", ("свободный код не даёт «код»", name, path, code, got)
                codes_added.add((name, path, code))
                yield path, (at, 1, bytes([code]))
    optional = {path for _, field, path in found if isinstance(field, a.Option)}
    for at, field, path in found:
        if path in optional and not isinstance(field, a.Option) and (kind, path, "значение") not in seen:
            seen.add((kind, path, "значение"))
            for i, cut, put in r.edits(b, at, field):
                if b[:i] + put + b[i + cut:] != b:
                    yield path, (i, cut, put)
    for label, expected, change_ in CASES.get(name, ()):
        value = copy.deepcopy(v[0] if kind == "ответ open_jobs" else v)
        change_(value)
        bad = raw(a.key_proof if kind == "ответ open_jobs" else TYPES[kind], value)
        low = 0
        while low < min(len(b), len(bad)) and b[low] == bad[low]:
            low += 1
        high = 0
        while high < min(len(b), len(bad)) - low and b[-1 - high] == bad[-1 - high]:
            high += 1
        got = r.answer(t, bad)
        assert bad != b and got == expected, (name, label, got)
        done.add((name, label))
        yield label, (low, len(b) - low - high, bad[low:len(bad) - high])
    for label, path, new, expected, *cut in BYTES.get(name, ()):
        at = next(at for at, _, p in found if p == path)
        cut = cut[0] if cut else len(new)
        got = r.answer(t, b[:at] + new + b[at + cut:])
        assert got == expected, (name, label, got)
        done.add((name, label))
        yield label, (at, cut, new)


def build(samples_path, refusals_path):
    done.clear(), seen.clear(), fields_seen.clear(), codes_added.clear()
    context["samples"] = samples()
    data = json.load(open(samples_path, encoding="utf-8"))
    data["образцы"] = {n: v for n, v in data["образцы"].items() if v["вид"] not in CALC}
    types, context["types"] = dict(TYPES), {}
    for n, v in data["образцы"].items():
        v["hex"] = unpack(v["hex"]).hex()
        if v["вид"] == "ответ open_jobs":                          # у каждого такого образца свои корень и начало
            v["вид"] += "#" + n
            types[v["вид"]] = Answer(v["поля"]["корень"], v["поля"]["начало"])
        context["types"][n] = types[v["вид"]]
    with tempfile.TemporaryDirectory() as d:
        whole = pathlib.Path(d) / "samples.json"
        whole.write_text(line(data), encoding="utf-8")
        with contextlib.redirect_stdout(io.StringIO()):
            r.build(whole, types, refusals_path, "Испорченные образцы рынка, TEST. Правка: поле, место, сколько байт убрать, "
                    "что вставить (hex или части с парой [байт, число повторов]), длина после правки, ответ чтения, у «ответ open_jobs» — "
                    "ответ проверки списка. Описание: docs/d2/format-market.md#samples.", kind=lambda v: v["вид"].split("#")[0], rules=rules)
    assert done == {(n, c[0]) for table in (CASES, BYTES) for n, rows in table.items() for c in rows}, "не все случаи построены"
    # верный корень и чужой заказ: правки не нужно, а r.build пустые правки пропускает
    made = json.load(open(refusals_path, encoding="utf-8"))
    foreign = data["образцы"][UNCHANGED]
    made["правки"][UNCHANGED] = [["заказ вне диапазона, байты прежние", 0, 0, "", foreign["длина"], 3], *made["правки"].get(UNCHANGED, [])]
    pathlib.Path(refusals_path).write_text(line(made), encoding="utf-8")
    call.pack_file(pathlib.Path(refusals_path))
    refused = {(context["samples"][n][0], row[0]) for n, rows in json.load(open(refusals_path, encoding="utf-8"))["правки"].items()
               for row in rows if row[5] not in ACCEPTED}
    assert fields_seen <= refused, ("поля без отказа", sorted(fields_seen - refused))


def strings(v):
    if isinstance(v, str):
        yield v
    for x in v.values() if isinstance(v, dict) else v if isinstance(v, list) else ():
        yield from strings(x)


def read_back():
    """Каждый образец из файла читается в свои поля, каждая правка даёт свой ответ."""
    data = json.load(open(SAMPLES, encoding="utf-8"))["образцы"]
    refusals_ = json.load(open(REFUSALS, encoding="utf-8"))["правки"]
    pairs = 0
    for n, v in data.items():
        b, f = unpack(v["hex"]), v["поля"]
        assert len(b) == v["длина"], n
        if v["вид"] == "ответ open_jobs":
            t = Answer(f["корень"], f["начало"])
            assert jobs_answer(b, t.root, t.start) == f["ответ"], n
        elif v["вид"] in CALC:
            body_ = b"".join(unpack(x) for _, x in f["данные"])
            assert compute(f["назначение"], body_, bytes.fromhex(f.get("genesis_id", ""))) == b and n not in refusals_, n
            assert f.get("алгоритм", 1) == 1, n
            continue
        else:
            t = TYPES[v["вид"]]
            assert a.short(a.read(t, b)) == f and t.put(a.read(t, b)) == b, n
        for field, at, cut, put, length, expected in refusals_.get(n, ()):
            bad = b[:at] + unpack(put) + b[at + cut:]
            assert len(bad) == length and r.answer(t, bad) == expected, (n, field, at, r.answer(t, bad), expected)
            pairs += 1
    assert set(refusals_) <= set(data) and pairs, "порчи без образца или их нет"
    for path in (SAMPLES, REFUSALS):
        assert max(map(len, strings(json.load(open(path, encoding="utf-8"))))) <= 2000, "строка длиннее 2000 знаков"
    return len(data), pairs


def earlier_unchanged():
    """Образцы ядра и вызова читаются расширенными типами так же, байт в байт."""
    call.core_unchanged()
    old = json.load(open(call.SAMPLES, encoding="utf-8"))["образцы"]
    types = {**call.TYPES, "намерение": intent}
    for n, v in old.items():
        t, b = types[v["вид"]], bytes.fromhex(v["hex"])
        assert t.put(a.read(t, b)) == b, n
    print("образцы вызова прежние:", len(old))


if __name__ == "__main__":
    if sys.argv[1:] == ["make"]:
        SAMPLES.write_text(samples_file(), encoding="utf-8")
        build(SAMPLES, REFUSALS)
        print("СОБРАНО: образцов %d порч %d" % read_back())
    elif sys.argv[1:] == ["check"]:
        assert SAMPLES.read_text(encoding="utf-8") == samples_file(), "образцы разошлись с программой"
        with tempfile.TemporaryDirectory() as d:
            build(SAMPLES, pathlib.Path(d) / "r.json")
            assert (pathlib.Path(d) / "r.json").read_bytes() == REFUSALS.read_bytes(), "порчи разошлись с программой"
        earlier_unchanged()
        print("СОВПАЛО: образцов %d порч %d" % read_back())
    else:
        sys.exit(__doc__)
