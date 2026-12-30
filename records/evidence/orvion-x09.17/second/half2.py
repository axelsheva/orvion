"""Вторая половина набора переноса и снимка (orvion-x09.17): задания готовит второй автор.

Запуск: python3 -B half2.py half2.jsonl half2-meant.jsonl
Второй файл — {"id", "meant"}: "принято", вид отказа или поля ответа (сравнение — assigned.matches).
Байты новых записей и снимков строит своя схема ниже, по тексту docs/d2; чтение (move.py) не участвует.
Из прежней программы берётся только запись записей ядра (коды 1–19), уже сверенных.
Ключи подписей испытательные, TEST, из открытых затравок; подписи детерминированные, выход повторяется байт в байт.
"""

import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent / "../../orvion-x09.14/second"))

import second as s  # noqa: E402

MAX = 999_999_999_999
MAX_TIME = 253_402_300_799_999
PART = 983_040
BYTES_LIMIT = 16_106_127_360


def H(purpose, data):
    return hashlib.sha256(bytes([purpose]) + data).digest()


def blob(name, size=32):
    return hashlib.shake_256(("orvion-x09.17/half2/" + name).encode()).hexdigest(size)


# ---------------------------------------------------------------- схема байтов
def I(width, lo=0, hi=MAX, kind="предел"):
    return ("int", width, lo, hi, kind)


def B(size):
    return ("bytes", size)


def C(*codes):
    return ("code", codes)


def OPT(inner):
    return ("opt", inner)


def LIST(inner, lo, hi):
    return ("list", inner, lo, hi)


def REC(*fields):
    return ("rec", fields)


def VAR(cases, codes=None):
    """codes — все коды таблицы, если здесь названы не все: чтобы порча не попала в верный код."""
    return ("var", cases, tuple(codes or cases))


LABEL, DATA, RAW, ELEMENT = ("label",), ("data",), ("raw",), ("element",)
U64, POS, VER, ALG, TIME = I(8), I(8, 1), I(2, 1, 1, "версия"), C(1), I(8, 0, MAX_TIME)
B32, B33, SIG, PUB = B(32), B(33), B(3309), B(1952)
VALIDATOR_NO, PLACE_NO = I(2, 0, 99), I(4, 0, 65534)


def encode(t, v, out, log, path=()):
    """Пишет значение в out; log получает (путь, смещение, длина, тип) каждого поля."""

    def leaf(data, leaf_type=t, leaf_path=path):
        log.append((leaf_path, len(out), len(data), leaf_type))
        out.extend(data)

    tag = t[0]
    if tag == "int":
        leaf(v.to_bytes(t[1], "big"))
    elif tag == "code":
        leaf(bytes([v]))
    elif tag == "bytes":
        leaf(bytes.fromhex(v))
    elif tag == "label":
        leaf(bytes([len(v)]) + v.encode())
    elif tag == "raw":
        leaf(v)
    elif tag == "opt":
        leaf(bytes([v is not None]), C(0, 1), (*path, "есть"))
        if v is not None:
            encode(t[1], v, out, log, path)
    elif tag == "list":
        leaf(len(v).to_bytes(4, "big"), ("count", t[2], t[3]), (*path, "число"))
        for i, item in enumerate(v):
            encode(t[1], item, out, log, (*path, i))
    elif tag == "rec":
        for name, inner in t[1]:
            encode(inner, v[name], out, log, (*path, name))
    elif tag == "var":
        name, value = v
        number = next(c for c, (n, _) in t[1].items() if n == name)
        leaf(bytes([number]), ("code", t[2]), (*path, "код"))
        encode(t[1][number][1], value, out, log, (*path, name))
    elif tag == "data":
        leaf(len(v).to_bytes(4, "big"), ("length",), (*path, "длина"))
        leaf(v, ("body",), (*path, "байты"))
    elif tag == "element":
        key, value = v
        encode(VAR(KEYS), key, out, log, (*path, "ключ"))
        encode(VALUES[key[0]], value, out, log, (*path, "значение"))
    else:
        raise ValueError(tag)


def pack(t, v):
    out, log = bytearray(), []
    encode(t, v, out, log)
    return bytes(out), log


def enc(t, v):
    return pack(t, v)[0]


# ---------------------------------------------------------------- схемы по описанию
POSITION = REC(("код", C(1)), ("право", B32))
OP_ID = REC(("позиция", POSITION), ("связь", B32))
REQUEST_ID = REC(("позиция", POSITION), ("случайная часть", B(16)))
REQUEST_KEY = REC(("chain_id", LABEL), ("authority", B32), ("method", C(1, 2)), ("request_id", REQUEST_ID))
REFERENCE = VAR({1: ("своя", REC(("seq", POS))), 2: ("чужая", REC(("комитет", LABEL), ("блок", B32), ("место", PLACE_NO)))})
VALIDATOR = REC(("оператор", LABEL), ("алгоритм", ALG), ("ключ голоса", PUB), ("ключи узлов", LIST(PUB, 1, 4)), ("вес", POS))
COMMITTEE = LIST(VALIDATOR, 4, 16)

TOTALS = REC(
    ("окно", U64), ("ресурс", C(1, 2)), ("занято", U64), ("доступно", POS),
    ("вклады", LIST(REC(("начало", B33), ("вклад", U64)), 0, 1024)), ("контракт", C(0)),
    ("группа", OPT(REC(("позиция", POSITION), ("вес", U64)))),
    ("делить", OPT(REC(("начало", B33), ("конец", B33), ("вклад", POS)))),
)
SIGNED_NUMBER = VAR({1: ("плюс", U64), 2: ("минус", POS)})
REASON = VAR({
    1: ("горячий ключ", REC(("позиция", POSITION), ("вес", POS), ("занято", POS))),
    2: ("нет диапазона", REC()), 3: ("отложено", REC()), 4: ("причины больше нет", REC()),
})
PLAN2 = REC(
    ("вид", C(1, 2)), ("комитет", LABEL), ("номер", POS), ("действие", C(1, 3)), ("прежний", LABEL), ("начало", B33),
    ("конец", B33), ("карта", U64), ("h", POS), ("состав", OPT(COMMITTEE)),
)
P_NO = ("номер", POS)
RECORDS = {
    13: ("PLAN", PLAN2),
    20: ("MAP", REC(P_NO, ("карта", POS), ("граница", REFERENCE), ("G", POS), ("снимок", B32))),
    21: ("MOVE_CANCEL", REC(P_NO)),
    22: ("WINDOW", REC(("комитет", LABEL), ("h", POS), ("итоги", TOTALS), ("источник", REFERENCE))),
    23: ("NOPLAN", REC(("комитет", LABEL), ("окно", U64), ("причина", REASON))),
    24: ("COPIES", REC(P_NO, ("снимок", B32), ("переход", REFERENCE))),
    25: ("SHUT", REC(P_NO, ("план", REFERENCE), ("начало", B33), ("конец", B33))),
    26: ("BORDER", REC(P_NO, ("закрытие", REFERENCE), ("G", POS), ("снимок", B32))),
    27: ("MOVED", REC(P_NO, ("карта", POS), ("запись карты", REFERENCE), ("граница", REFERENCE), ("G", POS))),
    28: ("REOPEN", REC(P_NO, ("отмена", REFERENCE))),
    29: ("WINDOW_END", REC(("итоги", TOTALS))),
    30: ("OPEN", REC(P_NO, ("карта", POS), ("запись карты", REFERENCE), ("начало", B33), ("конец", B33),
                     ("сдвиг", SIGNED_NUMBER), ("снимок", B32))),
}
# Коды записей, известные P1: 11, 12 и записи вызова 31–34 дают «код».
ROLE_CODES = (*range(1, 11), *range(13, 31))
ROLE = REC(("store_v", VER), ("owner", LABEL), ("seq", POS), ("содержание", VAR(RECORDS, ROLE_CODES)))

SIGNATURES = LIST(REC(("номер", VALIDATOR_NO), ("подпись", SIG)), 1, 100)
INPUTS = {
    17: ("снимок сверен", REC(("комитет", LABEL), ("epoch", U64), P_NO, ("h", POS), ("снимок", B32), ("алгоритм", ALG),
                              ("подписи", SIGNATURES))),
    18: ("готовность к переносу", REC(("комитет", LABEL), ("epoch", U64), P_NO, ("h", POS), ("блок", B32), ("снимок", B32),
                                      ("алгоритм", ALG), ("подписи", SIGNATURES))),
    19: ("копии проверены", REC(P_NO, ("снимок", B32), ("алгоритм", ALG), ("подписи", LIST(
        REC(("комитет", LABEL), ("epoch", U64), ("номер", VALIDATOR_NO), ("подпись", SIG)), 2, 16)))),
}
INPUT = VAR(INPUTS, (1, 2, 3, 16, 17, 18, 19))

PLACE_FIELDS = (("genesis_id", B32), ("chain_id", LABEL), ("комитет", LABEL), ("epoch", U64), ("rules_v", VER))


def signed_schema(purpose, *extra):
    return REC(("вид", C(purpose)), ("алгоритм", ALG), *PLACE_FIELDS, ("план", POS), *extra, ("снимок", B32))


SIG89 = signed_schema(0x89, ("h", POS))
SIG8A = signed_schema(0x8A, ("h", POS), ("блок", B32))
SIG8B = signed_schema(0x8B)
HEADER = REC(
    ("версия", VER), *PLACE_FIELDS, ("h", POS), ("прежний", B32), ("время", TIME), ("корень", B32),
    ("хеш журнала", B32), ("записей", I(4, 1, 65535)), ("хеш тела", B32),
)

SCOPE = VAR({1: ("комитет", REC()), 2: ("диапазон", REC(("начало", B33), ("конец", B33)))})
ROOTS = REC(("строки", LIST(REC(("начало", B33), ("конец", B33), ("корень", B32)), 0, 1024)), ("служебное дерево", B32))
HEAD = REC(
    ("версия", VER), *PLACE_FIELDS, ("h", POS), ("through", POS), ("карта", U64), ("область", SCOPE), ("корни", ROOTS),
    ("элементов", POS), ("байт", I(8, 1, BYTES_LIMIT)), ("части", LIST(B32, 1, 16384)),
)

KEYS = {
    1: ("остаток", REC(("позиция", POSITION), ("имя", C(1, 2, 3, 4, 5)))),
    2: ("сжигание", REC()),
    3: ("израсходован", REC(("позиция", POSITION), ("replay_key", B(16)))),
    16: ("комитет", REC(("комитет", LABEL))),
    17: ("план", REC(("комитет", LABEL))),
    18: ("реестр", REC()),
    19: ("карта", REC()),
    32: ("диапазон", REC(("начало", B33))),
    33: ("операция", REC(("op_id", OP_ID))),
    34: ("запрос", REQUEST_KEY),
    35: ("служебная", REC(("seq", POS))),
}
AT = (("h", POS), ("место", PLACE_NO))
VALUES = {
    "остаток": U64,
    "сжигание": U64,
    "израсходован": OP_ID,
    "комитет": REC(("epoch", U64), ("состав", COMMITTEE), ("начало", B32), ("время", TIME), ("первая", POS),
                   ("снимок", OPT(REC(("h", POS), ("хеш", B32))))),
    "план": REC(("вид", C(1, 2)), ("номер", POS), ("состояние", C(1, 2, 3, 4)), ("высота", POS)),
    "реестр": REC(("точка", U64), ("высота", U64), ("rules_v", VER), ("заморозка", OPT(POS))),
    "карта": REC(("номер", U64), ("строки", LIST(REC(("начало", B33), ("конец", B33), ("комитет", LABEL)), 1, 1024))),
    "диапазон": REC(("конец", B33), ("сдвиг", SIGNED_NUMBER)),
    "операция": REC(("получатель", B32), ("записи", LIST(REC(*AT, ("запись", RAW)), 1, 8))),
    "запрос": VAR({1: ("привязка", REC(("op_id", OP_ID))), 2: ("запись", REC(*AT, ("запись", RAW)))}),
    "служебная": REC(*AT, ("время", TIME), ("запись", RAW)),
}

CONFIRM = REC(
    ("версия", VER), ("источник", RAW),
    ("путь", REC(("прежний хеш журнала", B32), ("место", PLACE_NO), ("соседи", LIST(B32, 0, 16)), ("запись", RAW))),
)


def signed_body(message):
    return REC(("сообщение", message), ("номер", VALIDATOR_NO), ("подпись", SIG))


# код метода: (имя, класс, есть «ответ на», тело)
METHODS = {
    19: ("снимок сверен", 1, False, signed_body(SIG89)),
    20: ("готовность к переносу", 1, False, signed_body(SIG8A)),
    21: ("копия проверена", 1, False, signed_body(SIG8B)),
    80: ("запись переноса", 4, False, CONFIRM),
    81: ("отчёт о нагрузке", 4, False, REC(
        ("комитет", LABEL), ("epoch", U64), ("окно", U64), ("очередь", U64), ("p95", U64), ("CPU", I(2, 0, 1000)),
        ("память", U64), ("трафик", U64))),
    90: ("запрос снимка", 5, False, VAR({
        1: ("по хешу", REC(("снимок", B32))),
        2: ("по месту", REC(("комитет", LABEL), ("h", POS), ("область", SCOPE)))})),
    91: ("снимок", 5, True, VAR({1: ("голова", HEAD), 2: ("нет", REC())})),
    92: ("запрос части", 5, False, REC(("снимок", B32), ("номер", I(4, 0, 16383)))),
    93: ("часть", 5, True, VAR({1: ("часть", REC(("номер", I(4, 0, 16383)), ("данные", DATA))), 2: ("нет", REC())})),
}
METHOD_CODES = (1, *range(10, 19), 19, 20, 21, *range(30, 37), *range(50, 56), *range(70, 80), 80, 81, *range(90, 95), 110, 111, 112)


def envelope_schema(code):
    return REC(("wire_v", VER), ("chain_id", LABEL), ("метод", C(*METHOD_CODES)), ("номер", POS), ("ответ на", OPT(POS)),
               ("тело", METHODS[code][3]))


def envelope(code, body, reply="как в таблице", klass=None, method_byte=None):
    name, table_class, answers, _ = METHODS[code]
    if reply == "как в таблице":
        reply = 5 if answers else None
    data, log = pack(envelope_schema(code), {
        "wire_v": 1, "chain_id": "HALF2", "метод": method_byte or code, "номер": 9, "ответ на": reply, "тело": body})
    return data, log, klass or table_class


# ---------------------------------------------------------------- порча полей
def variants(t):
    """Неверные значения одного поля: (имя, байты вместо поля, вид отказа)."""
    tag = t[0]
    if tag == "int":
        _, width, lo, hi, kind = t
        top = 256**width - 1
        values = [v for v in (hi + 1, top) if hi < v <= top]
        if lo:
            values.append(lo - 1)
        return [(f"значение {v}", v.to_bytes(width, "big"), kind) for v in dict.fromkeys(values)]
    if tag == "code":
        near = {0, 255} | {c + d for c in t[1] for d in (-1, 1)}
        return [(f"код {v}", bytes([v]), "код") for v in sorted(near - set(t[1])) if 0 <= v <= 255]
    if tag == "label":
        return [("пустая", b"\0", "метка"), ("длина 33", b"\x21" + b"A" * 33, "метка"),
                ("строчная первой", b"\x02kA", "метка"), ("цифра первой", b"\x020A", "метка"), ("дефис", b"\x02A-", "метка")]
    if tag == "count":
        _, lo, hi = t
        values = [hi + 1, 2**32 - 1] + ([lo - 1] if lo else [])
        return [(f"число {v}", v.to_bytes(4, "big"), "предел") for v in values]
    if tag == "length":
        return [(f"длина {v}", v.to_bytes(4, "big"), "предел") for v in (0, PART + 1, 2**32 - 1)]
    return []  # bytes, raw, body: неверного значения нет, только обрыв


def linked_spoils(data, log):
    """Порчи полей, у которых неверное значение есть только вместе с соседним: (путь, имя, байты, отказ)."""
    at = {path: (start, size) for path, start, size, _ in log}

    def get(path):
        start, size = at[path]
        return data[start : start + size]

    def put(path, new):
        start, size = at[path]
        return data[:start] + new + data[start + size :]

    def num(path):
        return int.from_bytes(get(path), "big")

    def set_num(path, value):
        return put(path, value.to_bytes(at[path][1], "big"))

    for path in at:
        up, name = path[:-1], path[-1]
        ends_at = ("значение", "конец") if path == ("ключ", "диапазон", "начало") else (*up, "конец")
        if name == "начало" and ends_at in at:
            yield path, "равно концу", put(path, get(ends_at)), "связь"
            yield ends_at, "равен началу", put(ends_at, get(path)), "связь"
        if name == "прежний" and (*up, "комитет") in at:
            yield path, "равен комитету", put(path, get((*up, "комитет"))), "связь"
            yield (*up, "комитет"), "равен прежнему", put((*up, "комитет"), get(path)), "связь"
        if name == "доступно":
            used = (*up, "занято")
            yield used, "больше доступно", set_num(used, num(path) + 1), "связь"
            if num(used) > 1:
                yield path, "меньше занятого", set_num(path, num(used) - 1), "связь"
        if name == "вес" and (*up, "занято") in at:  # NOPLAN «горячий ключ»
            yield path, "больше занятого", set_num(path, num((*up, "занято")) + 1), "связь"
            yield (*up, "занято"), "меньше веса", set_num((*up, "занято"), num(path) - 1), "связь"
        if name == "вес" and up[-1:] == ("группа",):
            yield path, "больше занятого", set_num(path, num((*up[:-1], "занято")) + 1), "связь"
        if name == "вклад" and up[-1:] == ("делить",):
            listed = sum(num(p) for p in at if p[: len(up)] == (*up[:-1], "вклады") and p[-1] == "вклад")
            yield path, "больше суммы вкладов", set_num(path, listed + 1), "связь"
        if name == "вклад" and path[-3:-2] == ("вклады",):
            yield path, "сумма больше занятого", set_num(path, num((*path[:-3], "занято")) + 1), "связь"
        if path[-3:-1] == ("вклады", 1) and name == "начало":
            yield path, "равно прежнему", put(path, get((*path[:-2], 0, name))), "порядок"
        if path[-3:-1] == ("подписи", 1):
            first = (*path[:-2], 0, name)
            if name == "комитет" or (name == "номер" and (*up, "комитет") not in at):
                yield path, "как у первой", put(path, get(first)), "порядок"
        if path[-3:-1] == ("состав", 1) and name == "ключ голоса":
            yield path, "повтор", put(path, get((*path[:-2], 0, name))), "порядок"
        if path[-4:-2] == ("состав", 1) and path[-2:] == ("ключи узлов", 0):
            yield path, "повтор", put(path, get((*path[:-3], 0, "ключи узлов", 0))), "порядок"
        if path[-3:] == ("состав", 0, "вес"):
            yield path, "сумма за пределом", set_num(path, MAX), "предел"
        if path == ("байт",):
            yield path, "на часть больше", set_num(path, num(("части", "число")) * PART + 1), "связь"
        if path[-3:] == ("строки", 1, "начало") and (*up, "корень") in at:
            yield path, "перекрытие", put(path, get((*path[:-2], 0, "начало"))), "порядок"
        if path[-3:] == ("строки", 0, "начало") and (*up, "комитет") in at:
            yield path, "не с нуля", put(path, bytes(32) + b"\1"), "порядок"
        if path[-3:] == ("строки", 1, "конец") and (*up, "комитет") in at:
            yield path, "не до конца", put(path, b"\xff" * 32 + b"\xfe"), "порядок"


def spoil(prefix, data, log, query):
    """Верный образец, лишний байт и порчи первого появления каждого поля."""
    yield f"{prefix}/верно", query(data), "принято"
    yield f"{prefix}/лишний байт", query(data + b"\0"), "лишнее"
    done = set()
    for path, name, changed, kind in linked_spoils(data, log):
        key = (*(p for p in path if not isinstance(p, int)), name)
        if key not in done:
            done.add(key)
            yield f"{prefix}/{'/'.join(map(str, path))}/{name}", query(changed), kind
    done = set()
    for path, start, size, t in log:
        key = tuple(p for p in path if not isinstance(p, int))
        if key in done:
            continue
        done.add(key)
        field = "/".join(map(str, path))
        if size:
            yield f"{prefix}/{field}/обрыв", query(data[: start + size - 1]), "обрыв"
        if t[0] == "raw":  # вложенная запись или заголовок: первое поле — версия
            yield f"{prefix}/{field}/версия 2", query(data[:start] + b"\0\2" + data[start + 2 :]), "версия"
        for name, new, kind in variants(t):
            yield f"{prefix}/{field}/{name}", query(data[:start] + new + data[start + size :]), kind


def read_query(kind):
    return lambda data: {"task": "read", "kind": kind, "hex": data.hex()}


def env_query(klass):
    return lambda data: {"task": "read", "kind": "конверт", "class": klass, "hex": data.hex()}


# ---------------------------------------------------------------- значения образцов
GENESIS = blob("genesis")


def pos33(byte):
    return "01" + f"{byte:02x}" + "00" * 31


def right(byte, tail="11"):
    """Право, позиция которого лежит сразу после pos33(byte)."""
    return f"{byte:02x}" + tail * 31


def position(law):
    return {"код": 1, "право": law}


A, A2, BB, OUT, C_OUT = right(0x20), right(0x30), right(0xB0), right(0x90), right(0xF8)
LOW, HIGH = "00" * 33, "ff" * 33
R1, R2 = (pos33(0x10), pos33(0x80)), (pos33(0xA0), pos33(0xF0))


def x_of(source, name="x"):
    return {"позиция": position(source), "связь": blob(name)}


def request_key(law, name="request"):
    return {"chain_id": "HALF2", "authority": blob("authority"), "method": 1,
            "request_id": {"позиция": position(law), "случайная часть": blob(name, 16)}}


def committee_of(name, count=4, node_keys=1):
    return [{"оператор": f"OP{i}", "алгоритм": 1, "ключ голоса": blob(f"{name} vote {i}", 1952),
             "ключи узлов": [blob(f"{name} node {i}.{k}", 1952) for k in range(node_keys)], "вес": 1 + i}
            for i in range(count)]


FOUR = committee_of("four")
OWN = ["своя", {"seq": 12}]
FOREIGN = ["чужая", {"комитет": "KL", "блок": blob("foreign"), "место": 5}]


def totals_value(**change):
    value = {
        "окно": 6, "ресурс": 1, "занято": 900, "доступно": 1000,
        "вклады": [{"начало": pos33(0x10), "вклад": 500}, {"начало": pos33(0xA0), "вклад": 300}], "контракт": 0,
        "группа": {"позиция": position(A), "вес": 200},
        "делить": {"начало": pos33(0x40), "конец": pos33(0x80), "вклад": 250},
    }
    return {**value, **change}


EMPTY_TOTALS = totals_value(вклады=[], группа=None, делить=None, ресурс=2, занято=0)
PLAN_WITH = {"вид": 2, "комитет": "KM", "номер": 3, "действие": 1, "прежний": "KL", "начало": R1[0], "конец": R1[1],
             "карта": 4, "h": 77, "состав": FOUR}
PLAN_WITHOUT = {**PLAN_WITH, "действие": 3, "состав": None}
OPEN_VALUE = {"номер": 1, "карта": 5, "запись карты": FOREIGN, "начало": R1[0], "конец": R1[1],
              "сдвиг": ["плюс", 1200], "снимок": blob("snap")}
WINDOW_VALUE = {"комитет": "KL", "h": 80, "итоги": totals_value(), "источник": FOREIGN}

NEW_RECORDS = [
    ("MAP", {"номер": 1, "карта": 5, "граница": FOREIGN, "G": 90, "снимок": blob("snap")}),
    ("MOVE_CANCEL", {"номер": 2}),
    ("WINDOW", WINDOW_VALUE),
    ("WINDOW", {**WINDOW_VALUE, "итоги": EMPTY_TOTALS, "источник": OWN}),
    ("NOPLAN", {"комитет": "KL", "окно": 0, "причина": ["горячий ключ", {"позиция": position(A), "вес": 7, "занято": 9}]}),
    ("NOPLAN", {"комитет": "KL", "окно": 1, "причина": ["нет диапазона", {}]}),
    ("NOPLAN", {"комитет": "KL", "окно": 2, "причина": ["отложено", {}]}),
    ("NOPLAN", {"комитет": "KL", "окно": 3, "причина": ["причины больше нет", {}]}),
    ("COPIES", {"номер": 1, "снимок": blob("snap"), "переход": FOREIGN}),
    ("SHUT", {"номер": 1, "план": FOREIGN, "начало": R1[0], "конец": R1[1]}),
    ("BORDER", {"номер": 1, "закрытие": OWN, "G": 91, "снимок": blob("snap")}),
    ("MOVED", {"номер": 1, "карта": 5, "запись карты": FOREIGN, "граница": OWN, "G": 91}),
    ("REOPEN", {"номер": 2, "отмена": FOREIGN}),
    ("WINDOW_END", {"итоги": totals_value()}),
    ("OPEN", OPEN_VALUE),
    ("OPEN", {**OPEN_VALUE, "сдвиг": ["минус", 1]}),
    ("PLAN", PLAN_WITH),
    ("PLAN", PLAN_WITHOUT),
]


def role_value(name, fields, seq=1, owner="KL"):
    return {"store_v": 1, "owner": owner, "seq": seq, "содержание": [name, fields]}


def new_role(name, fields, seq=1, owner="KL"):
    return enc(ROLE, role_value(name, fields, seq, owner))


def core_role(name, fields, seq=1, owner="KA"):
    return s.encode(s.role, role_value(name, fields, seq, owner))


def intent(recipient, source=A):
    return {"chain_id": "HALF2", "intent_v": 1, "kind": 1, "source": source, "recipient": recipient, "amount": 37,
            "expiry": 90, "replay_key": blob("replay", 16), "fee_limit": 3, "priority": 1, "mode": 1, "protection_v": 1}


def binding(x, recipient):
    return {"op_id": x, "намерение": intent(recipient), "rules_v": 1, "epoch": 3, "bound_map": 4,
            "members": ["KA", "KB"], "decider": "KD", "fee": 2, "fee_base": 1}


BALANCES = {"free": 1, "reserved": 0, "order_reserved": 0, "pledged": 0, "accrued_fee": 0, "pending_credit": 0}


def rec(kind, x, seq, recipient=BB, side=1, owner="KA", request=None):
    """Запись X вида kind (ядро, коды 1–10)."""
    asked = {"запрос": request or request_key(x["позиция"]["право"]), "op_id": x}
    fields = {
        "BIND": lambda: {"запрос": asked["запрос"], "привязка": binding(x, recipient)},
        "LINK": lambda: {**asked, "намерение": intent(recipient)},
        "DENY": lambda: {**asked, "намерение": intent(recipient), "height": 40, "fee": 2, "ответ": 1},
        "READ": lambda: {**asked, "expiry": 90, "position": 4, "height": 40, "ответ": 4},
        "PREPARE": lambda: {"сторона": side, "привязка": binding(x, recipient), "сумма": 37},
        "REFUSE": lambda: {"сторона": side, "привязка": binding(x, recipient), "причина": 3, "остатки": BALANCES},
        "EVIDENCE": lambda: {"op_id": x, "сторона": side, "verdict": 0, "основание": OWN, "height": 40},
        "HEIGHT": lambda: {"прежняя": 40, "новая": 41, "epoch": 3},
        "RESULT": lambda: {"op_id": x, "основание": 1, "height": 40},
        "APPLY": lambda: {"op_id": x, "сторона": side, "итог": OWN, "проводка": ["зачисление", {"amount": 37}]},
    }[kind]()
    return core_role(kind, fields, seq, owner)


def all_kinds():
    """По записи каждого вида: (имя вида, байты)."""
    x = x_of(A)
    out = [(k, rec(k, x, 1)) for k in
           ("BIND", "LINK", "DENY", "READ", "PREPARE", "REFUSE", "EVIDENCE", "HEIGHT", "RESULT", "APPLY")]
    registry = [
        ("PLAN", "PLAN вида 1", {"вид": 1, "комитет": "KL", "epoch": 4, "номер": 1, "состав": FOUR}),
        ("CLOSE", "CLOSE", {"план": FOREIGN, "номер": 1, "снимок": blob("snap")}),
        ("READY", "READY", {"комитет": "KL", "epoch": 4, "номер": 1, "h": 41, "блок": blob("b"), "снимок": blob("snap")}),
        ("HANDOVER", "HANDOVER",
         {"комитет": "KL", "план": OWN, "закрытие": FOREIGN, "готовность": OWN, "h": 41, "снимок": blob("snap")}),
        ("POINT", "POINT", {"номер": 1, "прежняя": GENESIS, "карта": 0, "состав": FOUR, "rules_v": 1, "wire_v": 1,
                            "protection_v": 1}),
        ("FREEZE", "FREEZE", {"номер": 1, "снимок": blob("snap")}),
        ("CANCEL", "CANCEL", {"номер": 1, "заморозка": 40}),
    ]
    out += [(label, core_role(kind, fields)) for kind, label, fields in registry]
    seen = set()
    for name, fields in NEW_RECORDS:
        label = "PLAN вида 2" if name == "PLAN" else name
        if label not in seen:
            seen.add(label)
            out.append((label, new_role(name, fields)))
    return out


IN_33 = {"BIND", "PREPARE", "REFUSE", "EVIDENCE", "RESULT", "APPLY"}
IN_34 = {"LINK", "DENY", "READ"}
IN_35 = {"PLAN вида 1", "PLAN вида 2", "READY", "FREEZE", "MAP", "MOVE_CANCEL", "COPIES", "WINDOW", "NOPLAN", "SHUT",
         "BORDER", "MOVED", "REOPEN", "OPEN"}
IN_80 = {"PLAN вида 1", "PLAN вида 2", "BORDER", "MAP", "MOVED", "MOVE_CANCEL", "WINDOW_END"}


# --- элементы снимка как значения схемы ELEMENT ---
def balance(law, name, value):
    return [["остаток", {"позиция": position(law), "имя": name}], value]


def burn(value):
    return [["сжигание", {}], value]


def spent(law, x, name="replay"):
    return [["израсходован", {"позиция": position(law), "replay_key": blob(name, 16)}], x]


def span(bounds, shift=("плюс", 0)):
    return [["диапазон", {"начало": bounds[0]}], {"конец": bounds[1], "сдвиг": list(shift)}]


def operation(x, recipient, records):
    return [["операция", {"op_id": x}],
            {"получатель": recipient, "записи": [{"h": 30 + i, "место": i, "запись": r} for i, r in enumerate(records)]}]


def asked_bound(key, x):
    return [["запрос", key], ["привязка", {"op_id": x}]]


def asked_record(key, record_bytes):
    return [["запрос", key], ["запись", {"h": 31, "место": 2, "запись": record_bytes}]]


def service(seq, record_bytes):
    return [["служебная", {"seq": seq}], {"h": 33, "место": 1, "время": 1_800_000_000_000, "запись": record_bytes}]


def registry_value(label, members):
    return [["комитет", {"комитет": label}],
            {"epoch": 2, "состав": members, "начало": blob("start"), "время": 1_800_000_000_000, "первая": 5,
             "снимок": {"h": 4, "хеш": blob("snap")}}]


MAP_ROWS = [{"начало": LOW, "конец": pos33(0x80), "комитет": "KA"}, {"начало": pos33(0x80), "конец": HIGH, "комитет": "KB"}]
REGISTRY_REST = [
    [["план", {"комитет": "KA"}], {"вид": 2, "номер": 1, "состояние": 3, "высота": 7}],
    [["реестр", {}], {"точка": 1, "высота": 9, "rules_v": 1, "заморозка": 8}],
    [["карта", {}], {"номер": 2, "строки": MAP_ROWS}],
]


# ---------------------------------------------------------------- свой построитель снимка
def tree(pairs, depth=0):
    if len(pairs) < 2:
        return pairs[0][1] if pairs else bytes(32)
    left = [p for p in pairs if not (int.from_bytes(p[0], "big") >> (255 - depth)) & 1]
    right_side = [p for p in pairs if (int.from_bytes(p[0], "big") >> (255 - depth)) & 1]
    return H(0x13, tree(left, depth + 1) + tree(right_side, depth + 1))


def key_bytes(element):
    return enc(VAR(KEYS), element[0])


def element_bytes(element):
    return enc(ELEMENT, element)


def make_roots(elements):
    """Корни по элементам. Строки, которых голова записать не может (пересечение, 1 025-я), сюда не попадают."""
    rows = []
    for element in sorted((e for e in elements if e[0][0] == "диапазон"), key=key_bytes):
        start, end = element[0][1]["начало"], element[1]["конец"]
        if len(rows) < 1024 and start < end and (not rows or rows[-1][1] <= start):
            rows.append((start, end, {}))
    common = {}
    for element in elements:
        name = element[0][0]
        if name in ("диапазон", "операция", "запрос", "служебная"):
            continue
        key = key_bytes(element)
        path = H(0x10, key)
        pair = (path, H(0x12, path + H(0x11, element_bytes(element)[len(key) :])))
        if name in ("остаток", "израсходован"):
            where = "01" + element[0][1]["позиция"]["право"]
            for start, end, pairs in rows:
                if start <= where < end:
                    pairs[key] = pair
        else:
            common[key] = pair
    return {
        "строки": [{"начало": a, "конец": b, "корень": tree(list(p.values())).hex()} for a, b, p in rows],
        "служебное дерево": tree(list(common.values())).hex(),
    }


def chunks(stream):
    return [stream[i : i + PART] for i in range(0, len(stream), PART)]


def part_hash(i, data):
    return H(0x24, i.to_bytes(4, "big") + data).hex()


def build(elements, scope=None, committee="KA", sort=True, stream=None, head=None):
    """scope — границы диапазона или None (комитет). stream(байты) и head(значение) портят до хешей."""
    ordered = sorted(elements, key=key_bytes) if sort else list(elements)
    data = b"".join(map(element_bytes, ordered))
    if stream:
        data = stream(data)
    parts = chunks(data)
    roots = make_roots(ordered)
    value = {
        "версия": 1, "genesis_id": GENESIS, "chain_id": "HALF2", "комитет": committee, "epoch": 3, "rules_v": 1, "h": 41,
        "through": 17, "карта": 4,
        "область": ["диапазон", {"начало": scope[0], "конец": scope[1]}] if scope else ["комитет", {}],
        "корни": roots, "элементов": len(ordered), "байт": len(data), "части": [part_hash(i, p) for i, p in enumerate(parts)],
    }
    if head:
        head(value)
    head_bytes = enc(HEAD, value)
    wanted = {"hash": H(0x23, head_bytes).hex(), "genesis_id": GENESIS, "chain_id": "HALF2", "committee": committee, "h": 41}
    if scope:
        wanted.update(start=scope[0], end=scope[1])
    else:
        wanted["committee_root"] = H(0x14, enc(ROOTS, value["корни"])).hex()
    return {"task": "snapshot", "head": head_bytes.hex(), "wanted": wanted, "parts": [p.hex() for p in parts]}, value


def good(value, opened=()):
    """Ответ верного снимка: части приняты, корни головы, названные открытые X."""
    parts = [0] * len(value["части"])
    end = {"step": 0, "корни": value["корни"], "корень": H(0x14, enc(ROOTS, value["корни"])).hex(),
           "элементов": value["элементов"], "открытые": sorted(enc(OP_ID, x).hex() for x in opened)}
    return {"parts": parts, "end": end}


def ends(step, parts=(0,), refusal=None):
    end = {"step": step, **({"refusal": refusal} if refusal else {})}
    return {"parts": list(parts), "end": end}


def breaks(kind, before=()):
    return {"parts": [*before, {"step": 3, "refusal": kind}], "end": None}


# --- образцы снимков ---
X1 = x_of(A, "x1")
KEY1, KEY2, KEY3, KEY4 = (request_key(A, f"req{i}") for i in range(1, 5))


def full_elements(x1_kinds=("BIND", "EVIDENCE", "RESULT", "APPLY")):
    """Полный снимок обычного комитета: два диапазона, все виды элементов."""
    records = [rec(k, X1, i + 1) for i, k in enumerate(x1_kinds)]
    return [
        *[balance(A, n, 10 * n) for n in range(1, 6)],
        *[balance(BB, n, 0) for n in range(1, 6)],
        burn(3),
        spent(A, X1),
        span(R1), span(R2, ("минус", 5)),
        operation(X1, BB, records),
        asked_bound(KEY1, X1),
        asked_record(KEY2, rec("LINK", X1, 5, request=KEY2)),
        asked_record(KEY3, rec("DENY", X1, 6, request=KEY3)),
        asked_record(KEY4, rec("READ", X1, 7, request=KEY4)),
        service(8, new_role("SHUT", NEW_RECORDS[9][1], seq=8, owner="KA")),
        service(9, new_role("BORDER", NEW_RECORDS[10][1], seq=9, owner="KA")),
    ]


X_IN = x_of(C_OUT, "incoming")  # отправитель вне R, получатель в R


def range_elements():
    return [
        *[balance(A, n, n) for n in range(1, 6)],
        burn(0),
        spent(A, X1),
        span(R1, ("плюс", 100)),
        operation(X1, C_OUT, [rec("BIND", X1, 1, C_OUT), rec("RESULT", X1, 2), rec("APPLY", X1, 3)]),
        operation(X_IN, A2, [rec("PREPARE", X_IN, 4, A2, side=2), rec("APPLY", X_IN, 5, side=2)]),
        asked_bound(KEY1, X1),
    ]


def replaced(elements, name, new, index=0):
    """Тот же набор, где index-й элемент вида name заменён (new=None — убран)."""
    out, seen = [], 0
    for element in elements:
        if element[0][0] == name:
            if seen == index:
                seen += 1
                if new is not None:
                    out.append(new)
                continue
            seen += 1
        out.append(element)
    return out


def registry_elements(labels=("KA", "KB"), node_keys=1, count=4):
    return [
        *[registry_value(name, committee_of(name, count, node_keys)) for name in labels],
        *REGISTRY_REST,
        service(3, new_role("MAP", NEW_RECORDS[0][1], seq=3, owner="REG")),
        service(4, new_role("NOPLAN", NEW_RECORDS[4][1], seq=4, owner="REG")),
    ]


# ---------------------------------------------------------------- задания
def reading_cases():
    count = {}

    def sample(kind, t, value, query=None):
        index = count[kind] = count.get(kind, -1) + 1
        data, log = pack(t, value)
        yield from spoil(f"ч2/{kind}/{index}", data, log, query or read_query(kind))

    for name, fields in NEW_RECORDS:
        yield from sample("запись роли", ROLE, role_value(name, fields))
    signatures = [{"номер": i, "подпись": blob("signature", 3309)} for i in (0, 2, 5)]
    for name, value in (
        ("снимок сверен", {"комитет": "KM", "epoch": 0, "номер": 1, "h": 77, "снимок": blob("snap"), "алгоритм": 1,
                           "подписи": signatures}),
        ("готовность к переносу", {"комитет": "KM", "epoch": 2, "номер": 1, "h": 90, "блок": blob("border"),
                                   "снимок": blob("snap"), "алгоритм": 1, "подписи": signatures}),
        ("копии проверены", {"номер": 1, "снимок": blob("snap"), "алгоритм": 1, "подписи": copy_sigs([("KA", 1), ("KB", 0)])}),
    ):
        yield from sample("вход", INPUT, [name, value])
    for kind, t in (("байты сверки", SIG89), ("байты переноса", SIG8A), ("байты копии", SIG8B)):
        yield from sample(kind, t, signed_value(t))

    small = [balance(A, 1, 5), burn(0), span(R1), span(R2)]
    yield from sample("голова снимка", HEAD, build(small)[1])
    yield from sample("голова снимка", HEAD, build(range_elements(), scope=R1)[1])

    x = x_of(A)
    elements = [
        balance(A, 1, 5), burn(7), spent(A, x),
        registry_value("KA", FOUR),
        [["комитет", {"комитет": "KM"}], {"epoch": 0, "состав": FOUR, "начало": "00" * 32, "время": 0, "первая": 1,
                                          "снимок": None}],
        *REGISTRY_REST,
        [["реестр", {}], {"точка": 0, "высота": 0, "rules_v": 1, "заморозка": None}],
        span(R1), span(R2, ("минус", 4)),
        operation(x, BB, [rec("BIND", x, 1), rec("RESULT", x, 2)]),
        asked_bound(request_key(A), x),
        asked_record(request_key(A), rec("LINK", x, 1)),
        service(5, new_role("MOVE_CANCEL", {"номер": 2}, seq=5)),
    ]
    for element in elements:
        yield from sample("элемент снимка", ELEMENT, element)


def copy_sigs(pairs):
    return [{"комитет": c, "epoch": 3 + i, "номер": no, "подпись": blob("signature", 3309)} for i, (c, no) in enumerate(pairs)]


def signed_value(t, **change):
    purpose = t[1][0][1][1][0]
    value = {"вид": purpose, "алгоритм": 1, "genesis_id": GENESIS, "chain_id": "HALF2", "комитет": "KM", "epoch": 2,
             "rules_v": 1, "план": 1, "h": 90, "блок": blob("border"), "снимок": blob("snap")}
    return {**value, **change}


def confirm(record_bytes):
    header = {"версия": 1, "genesis_id": GENESIS, "chain_id": "HALF2", "комитет": "KL", "epoch": 1, "rules_v": 1, "h": 41,
              "прежний": blob("previous"), "время": 1_800_000_000_000, "корень": blob("root"),
              "хеш журнала": blob("log"), "записей": 1, "хеш тела": blob("body")}
    certificate = {"версия": 1, "вид": 0x82, "алгоритм": 1,
                   **{k: header[k] for k in ("genesis_id", "chain_id", "комитет", "epoch", "rules_v", "h")}, "r": 0,
                   "блок": blob("block"),
                   "подписи": [{"номер": i, "подпись": blob("signature", 3309)} for i in range(3)]}
    origin = enc(HEADER, header) + s.encode(s.signature_set, certificate)
    return {"версия": 1, "источник": origin,
            "путь": {"прежний хеш журнала": blob("before"), "место": 0, "соседи": [blob("near")], "запись": record_bytes}}


def method_bodies():
    head = build([balance(A, 1, 5), burn(0), span(R1)])[1]
    return [
        (19, {"сообщение": signed_value(SIG89), "номер": 1, "подпись": blob("signature", 3309)}),
        (20, {"сообщение": signed_value(SIG8A), "номер": 2, "подпись": blob("signature", 3309)}),
        (21, {"сообщение": signed_value(SIG8B), "номер": 3, "подпись": blob("signature", 3309)}),
        (80, confirm(new_role("PLAN", PLAN_WITHOUT))),
        (81, {"комитет": "KL", "epoch": 1, "окно": 6, "очередь": 12, "p95": 900, "CPU": 1000, "память": 5, "трафик": 0}),
        (90, ["по хешу", {"снимок": blob("snap")}]),
        (90, ["по месту", {"комитет": "KL", "h": 41, "область": ["комитет", {}]}]),
        (90, ["по месту", {"комитет": "KL", "h": 41, "область": ["диапазон", {"начало": R1[0], "конец": R1[1]}]}]),
        (91, ["голова", head]),
        (91, ["нет", {}]),
        (92, {"снимок": blob("snap"), "номер": 16383}),
        (93, ["часть", {"номер": 0, "данные": b"\x01\x02\x03\x04\x05"}]),
        (93, ["нет", {}]),
    ]


HEADER_FIELDS = ("wire_v", "chain_id", "метод", "номер", "ответ на")


def envelope_cases():
    count, classes = {}, set()
    for code, body in method_bodies():
        name = METHODS[code][0]
        index = count[name] = count.get(name, -1) + 1
        data, log, klass = envelope(code, body)
        # Поля конверта портят один раз на класс.
        log = [entry for entry in log if not (klass in classes and entry[0][0] in HEADER_FIELDS)]
        classes.add(klass)
        yield from spoil(f"ч2/конверт {name}/{index}", data, log, env_query(klass))

    bodies = dict(reversed(method_bodies()))
    for code, (name, klass, answers, _) in METHODS.items():
        prefix = f"ч2/конверт {name}/особые"
        for wrong in range(1, 7):
            if wrong != klass:
                data = envelope(code, bodies[code])[0]
                yield f"{prefix}/класс {wrong}", env_query(wrong)(data), "связь"
        data = envelope(code, bodies[code], reply=None if answers else 5)[0]
        yield f"{prefix}/«ответ на» наоборот", env_query(klass)(data), "связь"
    for byte in (2, 9, 37, 38, 39, 56, 82, 89, 95, 113):
        data = envelope(92, bodies[92], method_byte=byte)[0]
        yield f"ч2/конверт запрос части/особые/метод {byte}", env_query(5)(data), "код"
    for code, message in ((19, SIG8A), (19, SIG8B), (20, SIG89), (20, SIG8B), (21, SIG89), (21, SIG8A)):
        data, log, klass = envelope(code, bodies[code])
        at = next(start for path, start, *_ in log if path == ("тело", "сообщение", "вид"))
        changed = data[:at] + bytes([message[1][0][1][1][0]]) + data[at + 1 :]
        yield f"ч2/конверт {METHODS[code][0]}/особые/вид {changed[at]:02x}", env_query(klass)(changed), "код"
    for label, record_bytes in all_kinds():
        data, _, klass = envelope(80, confirm(record_bytes))
        yield (f"ч2/конверт запись переноса/особые/запись {label}", env_query(klass)(data),
               "принято" if label in IN_80 else "связь")
    for size, meant in ((0, "предел"), (1, "принято"), (PART, "принято"), (PART + 1, "предел")):
        data, _, klass = envelope(93, ["часть", {"номер": 16383, "данные": bytes(size)}])
        yield f"ч2/конверт часть/особые/данные {size} байт", env_query(klass)(data), meant
    for name, start, end in (("начало равно концу", R1[0], R1[0]), ("начало больше конца", R1[1], R1[0])):
        data, _, klass = envelope(90, ["по месту", {"комитет": "KL", "h": 41,
                                                    "область": ["диапазон", {"начало": start, "конец": end}]}])
        yield f"ч2/конверт запрос снимка/особые/{name}", env_query(klass)(data), "связь"


def special_cases():
    def record(group, name, kind_name, fields, meant, change=None):
        data, log = pack(ROLE, role_value(kind_name, fields))
        if change:
            data = change(data, {"/".join(map(str, path)): (start, size) for path, start, size, _ in log})
        return f"ч2/{group}/особые/{name}", read_query("запись роли")(data), meant

    def put(path, new):
        return lambda data, at: data[: at[path][0]] + new + data[at[path][0] + at[path][1] :]

    def cut(path):
        return lambda data, at: data[: at[path][0]]

    group = "запись роли"
    # число со знаком: края в OPEN и в элементе 32
    for name, shift, meant in (
        ("плюс 0", ("плюс", 0), "принято"), ("минус 1", ("минус", 1), "принято"), ("плюс предел", ("плюс", MAX), "принято"),
        ("минус предел", ("минус", MAX), "принято"), ("минус 0", ("минус", 0), "предел"),
        ("плюс за пределом", ("плюс", MAX + 1), "предел"), ("минус за пределом", ("минус", MAX + 1), "предел"),
    ):
        yield record(group, f"OPEN, сдвиг {name}", "OPEN", {**OPEN_VALUE, "сдвиг": list(shift)}, meant)
        yield (f"ч2/элемент снимка/особые/диапазон, сдвиг {name}",
               read_query("элемент снимка")(enc(ELEMENT, span(R1, shift))), meant)
    # номер чужого или отменённого плана читается
    yield record(group, "MAP с номером отменённого плана 2", "MAP", {**NEW_RECORDS[0][1], "номер": 2}, "принято")
    yield record(group, "OPEN с чужим номером", "OPEN", {**OPEN_VALUE, "номер": MAX}, "принято")
    yield record(group, "MOVE_CANCEL неизвестного плана", "MOVE_CANCEL", {"номер": 777}, "принято")

    # коды
    base = {"номер": 2}
    for byte in (11, 12, 31, 32, 33, 34):
        yield record(group, f"код записи {byte}", "MOVE_CANCEL", base, "код", put("содержание/код", bytes([byte])))
    yield record(group, "действие 2", "PLAN", {**PLAN_WITHOUT, "действие": 2}, "код")

    # связь и порядок проверок внутри записи
    same = {**PLAN_WITHOUT, "прежний": "KM"}
    yield record(group, "PLAN, M равно L", "PLAN", same, "связь")
    yield record(group, "PLAN, M равно L и действие 2", "PLAN", {**same, "действие": 2}, "код")
    yield record(group, "PLAN, M равно L и h 0", "PLAN", {**same, "h": 0}, "предел")
    yield record(group, "PLAN, M равно L, состав оборван", "PLAN", {**PLAN_WITH, "прежний": "KM"}, "обрыв",
                 lambda data, at: data[:-1])
    for name, start, end in (("начало равно концу", R1[0], R1[0]), ("начало больше конца", R1[1], R1[0])):
        yield record(group, f"PLAN, {name}", "PLAN", {**PLAN_WITHOUT, "начало": start, "конец": end}, "связь")
        yield record(group, f"SHUT, {name}", "SHUT", {**NEW_RECORDS[9][1], "начало": start, "конец": end}, "связь")
        yield record(group, f"OPEN, {name}", "OPEN", {**OPEN_VALUE, "начало": start, "конец": end}, "связь")
        yield record(group, f"делить, {name}", "WINDOW_END",
                     {"итоги": totals_value(делить={"начало": start, "конец": end, "вклад": 1})}, "связь")
        yield (f"ч2/элемент снимка/особые/диапазон, {name}",
               read_query("элемент снимка")(enc(ELEMENT, span((start, end)))), "связь")
        yield (f"ч2/элемент снимка/особые/диапазон, {name} и минус 0",
               read_query("элемент снимка")(enc(ELEMENT, span((start, end), ("минус", 0)))), "предел")
    reverse = {**OPEN_VALUE, "начало": R1[1], "конец": R1[0]}
    yield record(group, "OPEN, конец раньше начала и минус 0", "OPEN", {**reverse, "сдвиг": ["минус", 0]}, "предел")
    yield record(group, "OPEN, конец раньше начала, снимок оборван", "OPEN", reverse, "обрыв", lambda data, at: data[:-1])

    # NOPLAN
    hot = lambda weight, used: {"комитет": "KL", "окно": 4,
                                "причина": ["горячий ключ", {"позиция": position(A), "вес": weight, "занято": used}]}
    yield record(group, "NOPLAN, вес равен занятому", "NOPLAN", hot(9, 9), "принято")
    yield record(group, "NOPLAN, вес больше занятого", "NOPLAN", hot(10, 9), "связь")
    yield record(group, "NOPLAN, вес больше занятого и занято 0", "NOPLAN", hot(10, 0), "предел")

    # списки вкладов
    def contributions(count):
        return [{"начало": f"{i:066x}", "вклад": 1} for i in range(count)]

    for count, meant in ((0, "принято"), (1024, "принято"), (1025, "предел")):
        value = totals_value(вклады=contributions(count), занято=2000, доступно=2000, делить=None, группа=None)
        yield record(group, f"вкладов {count}", "WINDOW_END", {"итоги": value}, meant)

    # числа итогов и порядок проверок внутри них
    two = totals_value()["вклады"]
    unordered, repeated = two[::-1], [two[0], {**two[1], "начало": two[0]["начало"]}]
    end = lambda name, meant, change=None, **values: record(
        group, f"итоги, {name}", "WINDOW_END", {"итоги": totals_value(**values)}, meant, change)
    yield end("занято равно доступно", "принято", занято=1000)
    yield end("занято больше доступно", "связь", занято=1001)
    yield end("доступно и занято на пределе", "принято", занято=MAX, доступно=MAX)
    yield end("сумма вкладов равна занято", "принято", занято=800)
    yield end("сумма вкладов больше занято", "связь", занято=799, группа=None)
    yield end("вес группы равен занято", "принято", группа={"позиция": position(A), "вес": 900})
    yield end("вес группы больше занято", "связь", группа={"позиция": position(A), "вес": 901})
    yield end("вклад деления равен сумме", "принято", делить={"начало": R1[0], "конец": R1[1], "вклад": 800})
    yield end("вклад деления больше суммы", "связь", делить={"начало": R1[0], "конец": R1[1], "вклад": 801})
    yield end("начала вкладов убывают", "порядок", вклады=unordered)
    yield end("начала вкладов равны", "порядок", вклады=repeated)
    yield end("порядок вкладов и занято больше доступно", "порядок", вклады=unordered, занято=1001)
    yield end("порядок вкладов и неверный диапазон деления", "порядок", вклады=unordered,
              делить={"начало": R1[1], "конец": R1[0], "вклад": 1})
    yield end("порядок вкладов и контракт 1", "порядок", put("содержание/WINDOW_END/итоги/контракт", b"\1"),
              вклады=unordered)
    yield end("диапазон деления и вклад деления 0", "предел", делить={"начало": R1[1], "конец": R1[0], "вклад": 0})
    yield end("занято больше доступно и контракт 1", "код", put("содержание/WINDOW_END/итоги/контракт", b"\1"), занято=1001)
    yield end("занято больше доступно и признак группы 2", "код",
              put("содержание/WINDOW_END/итоги/группа/есть", b"\2"), занято=1001)
    bad = {**WINDOW_VALUE, "итоги": totals_value(занято=1001)}
    yield record(group, "итоги спорят, источник с кодом 3", "WINDOW", bad, "связь",
                 put("содержание/WINDOW/источник/код", b"\3"))
    yield record(group, "итоги спорят, источника нет", "WINDOW", bad, "связь", cut("содержание/WINDOW/источник/код"))
    yield record(group, "диапазон деления, источник с кодом 3", "WINDOW",
                 {**WINDOW_VALUE, "итоги": totals_value(делить={"начало": R1[1], "конец": R1[0], "вклад": 1})}, "связь",
                 put("содержание/WINDOW/источник/код", b"\3"))

    # подписи входов
    def vote_input(name, numbers):
        value = {"комитет": "KM", "epoch": 2, "номер": 1, "h": 90, "блок": blob("border"), "снимок": blob("snap"),
                 "алгоритм": 1, "подписи": [{"номер": i, "подпись": blob("signature", 3309)} for i in numbers]}
        return enc(INPUT, [name, value])

    for name in ("снимок сверен", "готовность к переносу"):
        for case, numbers, meant in (
            ("подписей 0", [], "предел"), ("подписей 1", [99], "принято"), ("подписей 100", range(100), "принято"),
            ("подписей 101", [i % 100 for i in range(101)], "предел"), ("номера равны", [3, 3], "порядок"),
            ("номера убывают", [3, 2], "порядок"),
        ):
            yield f"ч2/вход/особые/{name}, {case}", read_query("вход")(vote_input(name, numbers)), meant

    def copies(pairs):
        return enc(INPUT, ["копии проверены", {"номер": 1, "снимок": blob("snap"), "алгоритм": 1, "подписи": copy_sigs(pairs)}])

    many = lambda count: [(f"K{i:02}", 0) for i in range(count)]
    for case, pairs, meant in (
        ("подписей 1", many(1), "предел"), ("подписей 2", many(2), "принято"), ("подписей 16", many(16), "принято"),
        ("подписей 17", many(17), "предел"), ("один комитет, два номера", [("KA", 0), ("KA", 1)], "принято"),
        ("номера убывают", [("KA", 1), ("KA", 0)], "порядок"), ("пара повторена", [("KA", 1), ("KA", 1)], "порядок"),
        ("метки убывают", [("KB", 0), ("KA", 1)], "порядок"),
        ("короткая метка раньше длинной", [("Z", 0), ("AA", 0)], "принято"),
        ("длинная метка раньше короткой", [("AA", 0), ("Z", 0)], "порядок"),
    ):
        yield f"ч2/вход/особые/копии, {case}", read_query("вход")(copies(pairs)), meant
    for byte in (0, 4, 15, 20, 21):
        yield f"ч2/вход/особые/код {byte}", read_query("вход")(bytes([byte]) + copies(many(2))[1:]), "код"

    # подписанные байты: чужое назначение
    for kind, own in (("байты сверки", SIG89), ("байты переноса", SIG8A), ("байты копии", SIG8B)):
        data = enc(own, signed_value(own))
        for byte in (0x80, 0x81, 0x82, 0x83, 0x89, 0x8A, 0x8B):
            if byte != data[0]:
                yield f"ч2/{kind}/особые/вид {byte:02x}", read_query(kind)(bytes([byte]) + data[1:]), "код"

    # элементы: коды, списки, чужие записи
    element_query = read_query("элемент снимка")
    plain = enc(ELEMENT, burn(1))
    for byte in (0, 4, 5, 15, 20, 21, 31, 36, 37):
        yield f"ч2/элемент снимка/особые/код {byte}", element_query(bytes([byte]) + plain[1:]), "код"
    x = x_of(A)
    for count, meant in ((0, "предел"), (1, "принято"), (8, "принято"), (9, "предел")):
        records = [rec("RESULT", x, i + 1) for i in range(count)]
        yield (f"ч2/элемент снимка/особые/записей в операции {count}",
               element_query(enc(ELEMENT, operation(x, BB, records))), meant)
    for case, keys, meant in (
        ("seq растёт", [("KA", 1), ("KA", 2)], "принято"), ("seq равен", [("KA", 2), ("KA", 2)], "порядок"),
        ("seq убывает", [("KA", 2), ("KA", 1)], "порядок"), ("метки растут, seq убывает", [("KA", 9), ("KB", 1)], "принято"),
        ("метки убывают", [("KB", 1), ("KA", 9)], "порядок"),
        ("короткая метка раньше длинной", [("Z", 9), ("AA", 1)], "принято"),
        ("длинная метка раньше короткой", [("AA", 1), ("Z", 9)], "порядок"),
    ):
        records = [rec("RESULT", x, seq, owner=owner) for owner, seq in keys]
        yield f"ч2/элемент снимка/особые/{case}", element_query(enc(ELEMENT, operation(x, BB, records))), meant
    wrong_then_order = [rec("RESULT", x, 2), rec("LINK", x, 1)]
    yield ("ч2/элемент снимка/особые/чужая запись и порядок",
           element_query(enc(ELEMENT, operation(x, BB, wrong_then_order))), "связь")
    for label, record_bytes in all_kinds():
        yield (f"ч2/элемент снимка/особые/в операции {label}", element_query(enc(ELEMENT, operation(x, BB, [record_bytes]))),
               "принято" if label in IN_33 else "связь")
        yield (f"ч2/элемент снимка/особые/в запросе {label}",
               element_query(enc(ELEMENT, asked_record(request_key(A), record_bytes))),
               "принято" if label in IN_34 else "связь")
        yield (f"ч2/элемент снимка/особые/в служебной {label}", element_query(enc(ELEMENT, service(1, record_bytes))),
               "принято" if label in IN_35 else "связь")

    # строки ключа «карта»
    def map_rows(count):
        edges = [0, *(range(1, count)), 2**264 - 1] if count else []
        rows_list = [{"начало": f"{a:066x}", "конец": f"{b:066x}", "комитет": "KA"} for a, b in zip(edges, edges[1:])]
        return enc(ELEMENT, [["карта", {}], {"номер": 1, "строки": rows_list}])

    for count, meant in ((0, "предел"), (1, "принято"), (1024, "принято"), (1025, "предел")):
        yield f"ч2/элемент снимка/особые/строк карты {count}", element_query(map_rows(count)), meant

    # голова: части, байты, строки
    head = build([balance(A, 1, 5), burn(0), span(R1)])[1]
    head_query = read_query("голова снимка")

    def with_parts(count, size):
        return head_query(enc(HEAD, {**head, "байт": size, "части": [blob("part")] * count}))

    for case, count, size, meant in (
        ("1 часть, байт 1", 1, 1, "принято"), ("1 полная часть", 1, PART, "принято"), ("2 части", 2, PART + 1, "принято"),
        ("16384 полных части", 16384, BYTES_LIMIT, "принято"),
        ("16384 части, последняя в байт", 16384, 16383 * PART + 1, "принято"),
        ("16385 частей и их байты", 16385, 16384 * PART + 1, "предел"),
        ("16385 частей, байт на пределе", 16385, BYTES_LIMIT, "предел"),
        ("0 частей", 0, 1, "предел"), ("2 части на одну", 2, PART, "связь"), ("1 часть на две", 1, PART + 1, "связь"),
        ("16384 части на 16383", 16384, 16383 * PART, "связь"),
    ):
        yield f"ч2/голова снимка/особые/{case}", with_parts(count, size), meant

    def rows(count):
        return [{"начало": f"{2 * i:066x}", "конец": f"{2 * i + 1:066x}", "корень": blob("row")} for i in range(count)]

    def with_rows(items):
        return head_query(enc(HEAD, {**head, "корни": {"строки": items, "служебное дерево": blob("service")}}))

    pair = lambda a, b, c, d: [{"начало": pos33(a), "конец": pos33(b), "корень": blob("row")},
                               {"начало": pos33(c), "конец": pos33(d), "корень": blob("row")}]
    for case, items, meant in (
        ("0 строк", [], "принято"), ("1024 строки", rows(1024), "принято"), ("1025 строк", rows(1025), "предел"),
        ("строки встык", pair(1, 2, 2, 3), "принято"), ("строки пересекаются", pair(1, 3, 2, 4), "порядок"),
        ("строки не по порядку", pair(3, 4, 1, 2), "порядок"), ("пустая строка", pair(1, 1, 2, 3), "связь"),
    ):
        yield f"ч2/голова снимка/особые/{case}", with_rows(items), meant
    for case, start, end in (("начало равно концу", R1[0], R1[0]), ("начало больше конца", R1[1], R1[0])):
        value = {**head, "область": ["диапазон", {"начало": start, "конец": end}]}
        data, log = pack(HEAD, value)
        yield f"ч2/голова снимка/особые/область, {case}", head_query(data), "связь"
        at = next(start for path, start, *_ in log if path == ("корни", "строки", "число"))
        yield (f"ч2/голова снимка/особые/область, {case}, строк 1025",
               head_query(data[:at] + (1025).to_bytes(4, "big") + data[at + 4 :]), "связь")


# ---------------------------------------------------------------- подписи и entry-signed
class Key:
    """Испытательный ключ ML-DSA-65, TEST: затравка открыта."""

    def __init__(self, name, folder):
        self.path, self.folder = folder / f"{name}.pem", folder
        subprocess.run(["openssl", "genpkey", "-algorithm", "ML-DSA-65", "-pkeyopt", "hexseed:" + blob("key " + name),
                        "-out", self.path], check=True)
        out = subprocess.run(["openssl", "pkey", "-in", self.path, "-pubout", "-outform", "DER"], check=True,
                             capture_output=True)
        self.public = out.stdout[-1952:]

    def sign(self, data, purpose):
        message, signature = self.folder / "m", self.folder / "s"
        message.write_bytes(data)
        context = (b"ORVION" + bytes([purpose, 1])).hex()
        subprocess.run(["openssl", "pkeyutl", "-sign", "-inkey", self.path, "-rawin", "-in", message, "-out", signature,
                        "-pkeyopt", "hexcontext-string:" + context, "-pkeyopt", "deterministic:1"], check=True)
        return signature.read_bytes()


def signature_cases(folder):
    key, other = Key("voter", folder), Key("other", folder)
    for of, t, purpose in (("снимок сверен", SIG89, 0x89), ("готовность к переносу", SIG8A, 0x8A),
                           ("копия проверена", SIG8B, 0x8B)):
        data = enc(t, signed_value(t))
        signature = key.sign(data, purpose)
        task = {"task": "signature", "of": of, "message": data.hex(), "signature": signature.hex(), "key": key.public.hex()}

        def answer(valid, message=data):
            return {"signed": message.hex(), "ctx": (b"ORVION" + bytes([purpose, 1])).hex(), "valid": valid}

        prefix = f"ч2/signature/{of}"
        yield f"{prefix}/верно", task, answer(True)
        yield f"{prefix}/чужой ключ", {**task, "key": other.public.hex()}, answer(False)
        yield f"{prefix}/ctx чужого назначения", {**task, "signature": key.sign(data, 0x82).hex()}, answer(False)
        neighbour = {0x89: 0x8A, 0x8A: 0x8B, 0x8B: 0x89}[purpose]
        yield f"{prefix}/ctx соседнего назначения", {**task, "signature": key.sign(data, neighbour).hex()}, answer(False)
        changed = data[:-1] + bytes([data[-1] ^ 1])
        yield f"{prefix}/другое сообщение", {**task, "message": changed.hex()}, answer(False, changed)
        flipped = bytes([signature[0] ^ 1]) + signature[1:]
        yield f"{prefix}/другая подпись", {**task, "signature": flipped.hex()}, answer(False)
        yield f"{prefix}/алгоритм 2", {**task, "message": (data[:1] + b"\2" + data[2:]).hex()}, "код"
        yield f"{prefix}/алгоритм 0", {**task, "message": (data[:1] + b"\0" + data[2:]).hex()}, "код"
        yield f"{prefix}/чужой вид", {**task, "message": (bytes([neighbour]) + data[1:]).hex()}, "код"
        yield f"{prefix}/сообщение оборвано", {**task, "message": data[:-1].hex()}, "обрыв"
        yield f"{prefix}/лишний байт", {**task, "message": (data + b"\0").hex()}, "лишнее"


def entry_cases():
    header = {"версия": 1, "genesis_id": blob("other genesis"), "chain_id": "HALF2X", "комитет": "KL", "epoch": 9,
              "rules_v": 1, "h": 120, "прежний": blob("previous"), "время": 1_800_000_000_000, "корень": blob("root"),
              "хеш журнала": blob("log"), "записей": 1, "хеш тела": blob("body")}
    network = {k: header[k] for k in ("genesis_id", "chain_id", "rules_v")}
    sigs = lambda count: [{"номер": i, "подпись": blob("signature", 3309)} for i in range(count)]
    ready = {"комитет": "KM", "epoch": 2, "номер": 3, "h": 90, "блок": blob("border"), "снимок": blob("snap"),
             "алгоритм": 1, "подписи": sigs(3)}
    checked = {k: v for k, v in ready.items() if k != "блок"}

    def task(name, value):
        return {"task": "entry-signed", "header": enc(HEADER, header).hex(), "hex": enc(INPUT, [name, value]).hex()}

    def message(t, purpose, committee, epoch, value):
        fields = {"вид": purpose, "алгоритм": 1, **network, "комитет": committee, "epoch": epoch, "план": value["номер"],
                  "h": value.get("h"), "блок": value.get("блок"), "снимок": value["снимок"]}
        return enc(t, fields).hex()

    for name, t, purpose, value in (("снимок сверен", SIG89, 0x89, checked), ("готовность к переносу", SIG8A, 0x8A, ready)):
        yield (f"ч2/entry-signed/{name}/верно", task(name, value),
               {"signed": [message(t, purpose, "KM", 2, value)] * 3})
    for case, pairs in (("два комитета", [("KA", 1), ("KB", 0)]),
                        ("два комитета, три подписи", [("KA", 0), ("KA", 3), ("KB", 2)])):
        value = {"номер": 3, "снимок": blob("snap"), "алгоритм": 1, "подписи": copy_sigs(pairs)}
        yield (f"ч2/entry-signed/копии проверены/верно, {case}", task("копии проверены", value),
               {"signed": [message(SIG8B, 0x8B, x["комитет"], x["epoch"], value) for x in value["подписи"]]})
    good_task = task("снимок сверен", checked)
    broken = "0002" + good_task["header"][4:]
    yield "ч2/entry-signed/отказ/версия заголовка", {**good_task, "header": broken}, "версия"
    yield "ч2/entry-signed/отказ/заголовок раньше входа", {**good_task, "header": broken, "hex": "ff"}, "версия"
    yield "ч2/entry-signed/отказ/вход оборван", {**good_task, "hex": good_task["hex"][:-2]}, "обрыв"
    yield "ч2/entry-signed/отказ/порядок подписей", task("снимок сверен", {**checked, "подписи": sigs(2)[::-1]}), "порядок"
    yield "ч2/entry-signed/отказ/лишний байт входа", {**good_task, "hex": good_task["hex"] + "00"}, "лишнее"


# ---------------------------------------------------------------- задания snapshot
def flip(hex_text, at=-1):
    data = bytearray.fromhex(hex_text)
    data[at] ^= 1
    return data.hex()


def offset_of(element, *path):
    """Смещение и длина поля внутри байтов элемента."""
    _, log = pack(ELEMENT, element)
    return next((start, size) for p, start, size, _ in log if p == path)


def patch(elements, pick, new, *path):
    """stream-порча: заменить поле path элемента pick новыми байтами той же или другой длины."""
    ordered = sorted(elements, key=key_bytes)
    at = 0
    for element in ordered:
        if element is pick:
            start, size = offset_of(element, *path)
            return lambda data: data[: at + start] + new + data[at + start + size :]
        at += len(element_bytes(element))
    raise ValueError("элемента нет")


def snapshot_cases():
    number = [0]

    def case(what, task, meant):
        number[0] += 1
        return f"ч2/snapshot/{number[0]}/{what}", task, meant

    def valid(what, elements, opened=(), **options):
        task, value = build(elements, **options)
        return case("верно" + (f", {what}" if what else ""), task, good(value, opened))

    def built(what, elements, meant, **options):
        return case(what, build(elements, **options)[0], meant)

    full = full_elements()
    small_range = range_elements()
    yield valid("", full)
    yield valid("диапазон", small_range, scope=R1)
    yield valid("реестр", registry_elements(), committee="REG")
    yield valid("другой epoch головы", full, head=lambda h: h.update(epoch=0))
    yield valid("другой through", full, head=lambda h: h.update(through=1))
    yield valid("другая карта", full, head=lambda h: h.update({"карта": MAX}))
    yield valid("привязка в запросе без операции", replaced(full, "операция", None))
    nothing = [span(R1), burn(0)]
    yield valid("только диапазон и сжигание", nothing)
    yield valid("пустой диапазон рядом с непустым", [balance(A, 1, 5), burn(0), span(R1), span(R2)])
    yield valid("позиция равна началу диапазона", [balance("10" + "00" * 31, 1, 5), burn(0), span(R1)])
    yield built("позиция равна концу диапазона",
                [balance("80" + "00" * 31, 1, 5), burn(0), span(R1)], ends(4))

    # открытые X
    base = [balance(A, 1, 5), burn(0), span((LOW, HIGH))]

    def with_x(kinds, x=X1):
        records = []
        for i, item in enumerate(kinds):
            kind, side = item if isinstance(item, tuple) else (item, 1)
            records.append(rec(kind, x, i + 1, side=side))
        return operation(x, BB, records)

    sent = ["BIND", "RESULT", ("APPLY", 1)]
    for what, kinds, is_open in (
        ("только BIND", ["BIND"], True),
        ("BIND и RESULT", ["BIND", "RESULT"], True),
        ("BIND и APPLY отправителя без RESULT", ["BIND", ("APPLY", 1)], True),
        ("BIND, RESULT и APPLY отправителя", sent, False),
        ("PREPARE получателя без APPLY", [("PREPARE", 2)], True),
        ("PREPARE получателя и его APPLY", [("PREPARE", 2), ("APPLY", 2)], False),
        ("только REFUSE получателя", [("REFUSE", 2)], False),
        ("только PREPARE отправителя", [("PREPARE", 1)], False),
        ("обе стороны, получатель не применил", [*sent, ("PREPARE", 2)], True),
        ("обе стороны, обе применили", [*sent, ("PREPARE", 2), ("APPLY", 2)], False),
        ("обе стороны, отправитель не применил", ["BIND", ("PREPARE", 2), ("APPLY", 2)], True),
        ("APPLY получателя не закрывает отправителя", ["BIND", "RESULT", ("APPLY", 2)], True),
    ):
        yield valid(what, [*base, with_x(kinds)], [X1] if is_open else [])
    xs = [x_of(A, "a"), x_of(A, "b"), x_of(A2, "c"), x_of(A, "d")]
    elements = [*base, *[with_x(["BIND"], x) for x in xs[:3]], with_x(sent, xs[3])]
    yield valid("несколько открытых X", elements, xs[:3])

    # строки: 1024 и 1025, пересечения
    def narrow(count):
        return [burn(0), *[span((f"{2 * i:066x}", f"{2 * i + 1:066x}")) for i in range(count)]]

    yield valid("1024 диапазона", narrow(1024))
    yield built("1025 диапазонов", narrow(1025), ends(5))
    yield built("диапазоны пересекаются", [balance(A, 1, 5), burn(0), span(R1), span((pos33(0x70), pos33(0x90)))], ends(5))
    yield built("диапазон внутри диапазона", [burn(0), span(R1), span((pos33(0x20), pos33(0x30)))], ends(5))

    crowded, _ = build(full, head=lambda h: h.update({"корни": {
        "строки": [{"начало": f"{2 * i:066x}", "конец": f"{2 * i + 1:066x}", "корень": "00" * 32} for i in range(1025)],
        "служебное дерево": "00" * 32}}))
    yield case("1025 строк в голове", crowded, "предел")

    # шаг 1
    task, value = build(full)
    wanted = task["wanted"]
    for what, change in (
        ("хеш", {"hash": blob("other hash")}), ("genesis_id", {"genesis_id": blob("other genesis")}),
        ("chain_id", {"chain_id": "HALF3"}), ("комитет", {"committee": "KB"}), ("h", {"h": 42}),
    ):
        yield case(f"wanted {what}", {**task, "wanted": {**wanted, **change}}, {"step": 1})
    as_range = {k: v for k, v in wanted.items() if k != "committee_root"}
    yield case("просят диапазон, голова комитета", {**task, "wanted": {**as_range, "start": R1[0], "end": R1[1]}}, {"step": 1})
    yield case("голова изменена после хеша", {**task, "head": flip(task["head"])}, {"step": 1})
    rtask, _ = build(small_range, scope=R1)
    rwanted = {k: v for k, v in rtask["wanted"].items() if k not in ("start", "end")}
    yield case("просят комитет, голова диапазона",
               {**rtask, "wanted": {**rwanted, "committee_root": blob("root")}}, {"step": 1})
    yield case("wanted start", {**rtask, "wanted": {**rtask["wanted"], "start": pos33(0x11)}}, {"step": 1})
    yield case("wanted end", {**rtask, "wanted": {**rtask["wanted"], "end": pos33(0x81)}}, {"step": 1})
    yield case("wanted committee_root", {**task, "wanted": {**wanted, "committee_root": blob("root")}}, ends(5))

    # голова не читается
    for what, text, kind in (
        ("версия головы 2", "0002" + task["head"][4:], "версия"), ("лишний байт головы", task["head"] + "00", "лишнее"),
        ("голова оборвана", task["head"][:-2], "обрыв"),
    ):
        yield case(what, {**task, "head": text}, kind)

    # шаг 2
    part = task["parts"][0]
    right_answer = good(value)
    for what, wrong in (("изменённая", flip(part, 5)), ("короткая", part[:-2]), ("длинная", part + "00"), ("пустая", "")):
        yield case(f"часть {what}", {**task, "parts": [wrong]}, ends(2, [2]))
        yield case(f"часть {what}, затем верная", {**task, "parts": [wrong, part]}, {**right_answer, "parts": [2, 0]})
    yield case("частей нет", {**task, "parts": []}, ends(2, []))
    yield case("лишняя часть", {**task, "parts": [part, part]}, {**right_answer, "parts": [0, 2]})

    # шаг 3
    n = len(full)
    by_name = lambda name, index=0: [e for e in full if e[0][0] == name][index]
    first, burned = by_name("остаток"), by_name("сжигание")
    yield built("обрыв: незаконченный элемент в конце", full, ends(3, refusal="обрыв"), stream=lambda d: d[:-3])
    lone = with_x(["BIND"])
    yield built("обрыв: записей обещано больше, чем есть", [*base, lone], ends(3, refusal="обрыв"),
                stream=patch([*base, lone], lone, (2).to_bytes(4, "big"), "значение", "записи", "число"))
    yield built("обрыв: только код в конце", full, ends(3, refusal="обрыв"), stream=lambda d: d + b"\x23")
    yield built("код: нулевой байт после элементов", full, breaks("код"), stream=lambda d: d + b"\0")
    yield built("код: элемент 36", full, breaks("код"), stream=lambda d: d + b"\x24" + bytes(8))
    yield built("предел: сумма остатка", full, breaks("предел"),
                stream=patch(full, first, (MAX + 1).to_bytes(8, "big"), "значение"))
    yield built("предел: минус 0 в диапазоне", full, breaks("предел"),
                stream=patch(full, by_name("диапазон", 1), bytes(8), "значение", "сдвиг", "минус"))
    reg = registry_elements()
    yield built("метка: ключ комитета", reg, breaks("метка"), committee="REG",
                stream=patch(reg, reg[0], b"\x02kA", "ключ", "комитет", "комитет"))
    yield built("версия: store_v служебной записи", full, breaks("версия"),
                stream=patch(full, by_name("служебная"), b"\0\2" + by_name("служебная")[1]["запись"][2:],
                             "значение", "запись"))
    yield built("код: действие 2 в служебной записи",
                [*base, service(3, new_role("PLAN", {**PLAN_WITHOUT, "действие": 2}))], breaks("код"))
    yield built("порядок: записи операции", [*base, operation(X1, BB, [rec("BIND", X1, 2), rec("RESULT", X1, 1)])],
                breaks("порядок"))
    for what, element in (
        ("в операции LINK", operation(X1, BB, [rec("LINK", X1, 1)])),
        ("в запросе BIND", asked_record(KEY1, rec("BIND", X1, 1, request=KEY1))),
        ("в служебной HEIGHT", service(1, rec("HEIGHT", X1, 1))),
    ):
        yield built(f"связь: {what}", [*base, element], breaks("связь"))
    yield built("связь: начало диапазона равно концу", [burn(0), span((R1[0], R1[0]))], breaks("связь"))
    ordered = sorted(full, key=key_bytes)
    swapped = [ordered[1], ordered[0], *ordered[2:]]
    yield built("порядок: ключи переставлены", swapped, breaks("порядок"), sort=False)
    yield built("порядок: ключ повторён", [ordered[0], *ordered], breaks("порядок"), sort=False)
    yield built("порядок раньше значения", [burn(1), burn(2)], breaks("порядок"), sort=False,
                stream=lambda d: d[:-8] + b"\xff" * 8)
    yield built("элементов на один больше", full, ends(3, refusal="связь"), head=lambda h: h.update({"элементов": n + 1}))
    yield built("элементов на один меньше", full, ends(3, refusal="связь"), head=lambda h: h.update({"элементов": n - 1}))

    # шаг 4: каждая связь отдельно
    other_x = {**X1, "связь": blob("other x")}
    for i, kind in enumerate(("BIND", "EVIDENCE", "RESULT", "APPLY")):
        records = [rec(k, other_x if j == i else X1, j + 1) for j, k in enumerate(("BIND", "EVIDENCE", "RESULT", "APPLY"))]
        yield built(f"связь: op_id в {kind}", replaced(full, "операция", operation(X1, BB, records)), ends(4))
    for kind in ("PREPARE", "REFUSE"):
        yield built(f"связь: op_id в {kind}", [*base, operation(X1, BB, [rec(kind, other_x, 1)])], ends(4))
    for kind, side in (("BIND", 1), ("PREPARE", 1), ("PREPARE", 2), ("REFUSE", 1), ("REFUSE", 2)):
        yield built(f"связь: получатель в {kind}, сторона {side}",
                    [*base, operation(X1, BB, [rec(kind, X1, 1, recipient=A2, side=side)])], ends(4))
    for i, kind in enumerate(("LINK", "DENY", "READ")):
        key = (KEY2, KEY3, KEY4)[i]
        other_key = {**key, "authority": blob("other authority")}
        element = asked_record(key, rec(kind, X1, 5 + i, request=other_key))
        yield built(f"связь: запрос в {kind}", replaced(full, "запрос", element, index=position_of(full, key)), ends(4))
    yield built("связь: seq служебной",
                replaced(full, "служебная", service(10, by_name("служебная")[1]["запись"])), ends(4))
    yield built("позиция остатка вне диапазонов", [*full, balance(OUT, 1, 1)], ends(4))
    yield built("позиция израсходованного вне диапазонов", [*full, spent(OUT, X1)], ends(4))
    out_x = x_of(OUT, "out")
    for kind, side in (("BIND", 1), ("RESULT", 1), ("APPLY", 1), ("EVIDENCE", 2), ("PREPARE", 1), ("REFUSE", 1)):
        yield built(f"позиция операции вне диапазонов: {kind}, сторона {side}",
                    [*full, operation(out_x, BB, [rec(kind, out_x, 1, side=side)])], ends(4))
    for kind in ("PREPARE", "REFUSE", "APPLY"):
        yield built(f"позиция получателя вне диапазонов: {kind}",
                    [*full, operation(x_of(A, "y"), OUT, [rec(kind, x_of(A, "y"), 1, recipient=OUT, side=2)])], ends(4))
    yield valid("отправитель вне диапазонов, записи получателя внутри",
                [*full, operation(out_x, A2, [rec("PREPARE", out_x, 1, A2, side=2), rec("APPLY", out_x, 2, side=2)])])
    outside_key = request_key(OUT, "outside")
    yield built("позиция запроса вне диапазонов (привязка)", [*full, asked_bound(outside_key, X1)], ends(4))
    yield built("позиция запроса вне диапазонов (запись)",
                [*full, asked_record(outside_key, rec("LINK", X1, 1, request=outside_key))], ends(4))

    # шаг 4 в снимке диапазона
    for what, elements in (
        ("нет элемента 32", [e for e in small_range if e[0][0] != "диапазон"]),
        ("два элемента 32", [*small_range, span(R2)]),
        ("элемент 32 не равен R: начало", replaced(small_range, "диапазон", span((pos33(0x11), R1[1])))),
        ("элемент 32 не равен R: конец", replaced(small_range, "диапазон", span((R1[0], pos33(0x81))))),
        ("нет элемента 2", [e for e in small_range if e[0][0] != "сжигание"]),
        ("элемент 16", [*small_range, registry_value("KA", FOUR)]),
        ("элемент 17", [*small_range, REGISTRY_REST[0]]),
        ("элемент 18", [*small_range, REGISTRY_REST[1]]),
        ("элемент 19", [*small_range, REGISTRY_REST[2]]),
        ("элемент 35", [*small_range, service(3, new_role("MOVE_CANCEL", {"номер": 2}, seq=3))]),
    ):
        yield built(f"диапазон: {what}", elements, ends(4), scope=R1)

    # шаг 5
    def roots_change(what, change):
        return built(f"корни головы: {what}", full, ends(5), head=change)

    def edit(h, function):
        h["корни"] = json.loads(json.dumps(h["корни"]))
        function(h["корни"])

    yield roots_change("корень строки", lambda h: edit(h, lambda r: r["строки"][0].update({"корень": blob("row")})))
    yield roots_change("служебное дерево", lambda h: edit(h, lambda r: r.update({"служебное дерево": blob("service")})))
    yield roots_change("конец строки", lambda h: edit(h, lambda r: r["строки"][0].update({"конец": pos33(0x81)})))
    yield roots_change("начало строки", lambda h: edit(h, lambda r: r["строки"][0].update({"начало": pos33(0x11)})))
    yield roots_change("строки нет", lambda h: edit(h, lambda r: r["строки"].pop()))
    yield roots_change("лишняя строка", lambda h: edit(h, lambda r: r["строки"].append(
        {"начало": pos33(0xF0), "конец": HIGH, "корень": "00" * 32})))
    changed = build(replaced(full, "остаток", balance(A, 1, 11)))[1]["корни"]
    yield roots_change("от другого остатка", lambda h: h.update({"корни": changed}))
    rtask, _ = build(small_range, scope=R1, head=lambda h: edit(h, lambda r: r.update({"служебное дерево": blob("s")})))
    yield case("корни головы диапазона", rtask, ends(5))

    # пары ошибок разных шагов
    bad_value = patch(full, first, (MAX + 1).to_bytes(8, "big"), "значение")
    bad_part, _ = build(full, stream=bad_value)
    broken = flip(bad_part["parts"][0], 0)
    yield case("шаги 1 и 2", {**task, "wanted": {**wanted, "h": 42}, "parts": [flip(part)]}, {"step": 1})
    yield case("шаги 1 и 3", {**bad_part, "wanted": {**bad_part["wanted"], "hash": blob("h")}}, {"step": 1})
    yield case("шаги 2 и 3: часть не принята", {**bad_part, "parts": [broken]}, ends(2, [2]))
    yield case("шаги 2 и 3: повтор той же части", {**bad_part, "parts": [broken, *bad_part["parts"]]}, breaks("предел", [2]))
    yield case("шаги 2 и 3: части нет", {**build(full, stream=lambda d: d[:-3])[0], "parts": []}, ends(2, []))
    yield built("шаги 3 и 4", [*full, balance(OUT, 1, 1)], breaks("код"), stream=lambda d: d + b"\0")
    yield built("шаги 3 (число) и 4", [*full, balance(OUT, 1, 1)], ends(3, refusal="связь"),
                head=lambda h: h.update({"элементов": 1}))
    yield built("шаги 3 (обрыв) и 4", [*full, balance(OUT, 1, 1)], ends(3, refusal="обрыв"), stream=lambda d: d[:-1])
    yield built("шаги 3 (обрыв) и число", full, ends(3, refusal="обрыв"), stream=lambda d: d[:-1],
                head=lambda h: h.update({"элементов": 1}))
    yield built("шаги 3 (число) и 5", full, ends(3, refusal="связь"),
                head=lambda h: h.update({"элементов": 1, "корни": changed}))
    yield built("шаги 4 и 5", [*full, balance(OUT, 1, 1)], ends(4), head=lambda h: h.update({"корни": changed}))
    wrong_root, _ = build([*full, balance(OUT, 1, 1)])
    yield case("шаги 4 и 5 (committee_root)",
               {**wrong_root, "wanted": {**wrong_root["wanted"], "committee_root": blob("root")}}, ends(4))

    yield from big_cases(case)


def position_of(elements, key):
    keys = [e[0][1] for e in elements if e[0][0] == "запрос"]
    return keys.index(key)


def big_cases(case):
    """Снимок реестра из двух частей: седьмой комитет пересекает границу."""
    labels = ("KA", "KB", "KC", "KD", "KE", "KF", "KG")
    elements = registry_elements(labels, node_keys=4, count=16)
    ordered = sorted(elements, key=key_bytes)
    task, value = build(elements, committee="REG")
    assert len(task["parts"]) == 2
    crossing = ordered[6]
    before = sum(len(element_bytes(e)) for e in ordered[:6])
    assert before < PART < before + len(element_bytes(crossing))
    one, two = task["parts"]
    ok = good(value)
    yield case("верно, две части, элемент на границе", task, ok)
    yield case("верно, повтор обеих частей", {**task, "parts": [flip(one), one, flip(two), two]},
               {**ok, "parts": [2, 0, 2, 0]})
    yield case("части переставлены", {**task, "parts": [two, one]}, ends(2, [2, 0]))
    yield case("части переставлены, затем вторая", {**task, "parts": [two, one, two]}, {**ok, "parts": [2, 0, 0]})
    yield case("второй части нет", {**task, "parts": [one]}, ends(2, [0]))
    yield case("вторая часть изменена", {**task, "parts": [one, flip(two)]}, ends(2, [0, 2]))
    yield case("вторая часть короче", {**task, "parts": [one, two[:-2]]}, ends(2, [0, 2]))
    yield case("вторая часть длиннее", {**task, "parts": [one, two + "00"]}, ends(2, [0, 2]))
    yield case("первая часть короче", {**task, "parts": [one[:-2], one, two]}, {**ok, "parts": [2, 0, 0]})
    yield case("третья часть", {**task, "parts": [one, two, two]}, {**ok, "parts": [0, 0, 2]})

    def starts(validator, field):
        """Смещение в потоке поля валидатора в комитете на границе."""
        return before + offset_of(crossing, "значение", "состав", validator, field)[0]

    def broken(what, meant, data_change, wrong_second=False, **options):
        t, _ = build(elements, committee="REG", stream=data_change, **options)
        if wrong_second:
            t = {**t, "parts": [t["parts"][0], flip(t["parts"][1])]}
        return case(what, t, meant)

    early = lambda data: data[: starts(0, "алгоритм")] + b"\2" + data[starts(0, "алгоритм") + 1 :]
    assert starts(0, "алгоритм") < PART
    yield broken("код в первой части незаконченного элемента", breaks("код"), early)
    yield broken("код в первой части, вторая тоже неверна", breaks("код"), early, wrong_second=True)
    late = lambda data: data[: starts(15, "вес")] + b"\xff" * 8 + data[starts(15, "вес") + 8 :]
    assert starts(15, "вес") > PART
    yield broken("предел во второй части элемента", breaks("предел", [0]), late)
    count_at = before + offset_of(crossing, "значение", "состав", "число")[0]
    yield broken("предел: валидаторов 17, видно по первой части", breaks("предел"),
                 lambda data: data[:count_at] + (17).to_bytes(4, "big") + data[count_at + 4 :])
    repeated = lambda data: data[: before + 2] + b"KA" + data[before + 4 :]
    assert bytes.fromhex(one)[before + 2 : before + 4] == b"KG"
    yield broken("порядок: ключ элемента на границе, до значения", breaks("порядок"), repeated, wrong_second=True)
    yield broken("обрыв: незаконченный элемент в конце двух частей", ends(3, [0, 0], "обрыв"), lambda data: data[:-1])
    yield broken("элементов на один больше, две части", ends(3, [0, 0], "связь"), None,
                 head=lambda h: h.update({"элементов": len(elements) + 1}))
    yield broken("служебное дерево головы, две части", ends(5, [0, 0]), None,
                 head=lambda h: h.update({"корни": {"строки": [], "служебное дерево": blob("s")}}))
    yield from straddle_cases(case, labels)


def straddle_cases(case, labels):
    """Вес валидатора лежит на самой границе: по 4 байта в каждой части."""
    members = {name: committee_of(name, 16, 4) for name in labels}

    def elements_with(extra, filler):
        padded = [dict(v) for v in members["KA"]]
        for v in padded:
            add = min(extra, 32 - len(v["оператор"]))
            v["оператор"] += "A" * add
            extra -= add
        assert extra == 0
        return [
            *[balance(f"{i:064x}", 1, 1) for i in range(filler)],
            *[registry_value(name, padded if name == "KA" else members[name]) for name in labels],
            *REGISTRY_REST,
        ]

    def weights(elements):
        at, found = 0, []
        for element in sorted(elements, key=key_bytes):
            data, log = pack(ELEMENT, element)
            found += [at + start for path, start, _, _ in log if path[-1] == "вес"]
            at += len(data)
        return found

    plain = weights(elements_with(0, 0))
    index = max(i for i, at in enumerate(plain) if at <= PART - 4)
    filler, extra = divmod(PART - 4 - plain[index], len(element_bytes(balance(A, 1, 1))))
    elements = elements_with(extra, filler)
    at = weights(elements)[index]
    assert at == PART - 4
    # Ключи остатка без диапазонов: верный поток доходит до шага 4.
    yield case("вес на границе частей, остатки без диапазонов", build(elements, committee="REG")[0], ends(4, [0, 0]))
    task, _ = build(elements, committee="REG", stream=lambda d: d[:at] + b"\xff" * 8 + d[at + 8 :])
    yield case("предел: вес на границе виден только со второй частью", task, breaks("предел", [0]))


def cases():
    yield from reading_cases()
    yield from envelope_cases()
    yield from special_cases()
    with tempfile.TemporaryDirectory() as folder:
        yield from signature_cases(Path(folder))
    yield from entry_cases()
    yield from snapshot_cases()


def main(target, intended):
    seen = set()
    with open(target, "w", encoding="utf-8") as out, open(intended, "w", encoding="utf-8") as meant_out:
        for name, task, meant in cases():
            assert name not in seen, name
            seen.add(name)
            out.write(json.dumps({"id": name, **task}, ensure_ascii=False) + "\n")
            meant_out.write(json.dumps({"id": name, "meant": meant}, ensure_ascii=False) + "\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
