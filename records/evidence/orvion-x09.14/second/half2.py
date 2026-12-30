"""Вторая половина набора сети и реестра: задания готовит второй автор, ответы дают обе программы.

Запуск: python3 -B half2.py ВЫХОД.jsonl [ЗАДУМАНО.jsonl]
Ключи подписей испытательные, TEST, из открытых затравок; подписи детерминированные, выход повторяется байт в байт.
Второй файл — ответы, задуманные при построении заданий (без чтения); первой стороне его не дают.
"""

import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path

import net as n
import second as s
from assigned import TABLE


def raw(name, size):
    return hashlib.shake_256(("orvion-x09.14/half2/" + name).encode()).digest(size)


def blob(name, size=32):
    return raw(name, size).hex()


class Key:
    """Испытательный ключ ML-DSA-65, TEST: затравка открыта."""

    def __init__(self, name, folder):
        self.path, self.folder = folder / f"{name}.pem", folder
        subprocess.run(
            ["openssl", "genpkey", "-algorithm", "ML-DSA-65", "-pkeyopt", "hexseed:" + blob("key " + name), "-out", self.path],
            check=True,
        )
        out = subprocess.run(["openssl", "pkey", "-in", self.path, "-pubout", "-outform", "DER"], check=True, capture_output=True)
        self.public = out.stdout[-1952:]

    def sign(self, data, context):
        message, signature = self.folder / "m", self.folder / "s"
        message.write_bytes(data)
        subprocess.run(
            ["openssl", "pkeyutl", "-sign", "-inkey", self.path, "-rawin", "-in", message, "-out", signature,
             "-pkeyopt", "hexcontext-string:" + context.hex(), "-pkeyopt", "deterministic:1"],
            check=True,
        )
        return signature.read_bytes()


GENESIS = blob("genesis")
assert GENESIS[:2] != "01", "нулевой байт алгоритма должен давать отказ кода"
FAKE_KEY, FAKE_SIGNATURE = blob("key", 1952), blob("signature", 3309)
PLACE = {"genesis_id": GENESIS, "chain_id": "HALF2", "комитет": "QB", "epoch": 3, "rules_v": 1, "h": 41}
RIGHT = blob("right")
POSITION = {"код": 1, "право": RIGHT}


def sig(number):
    return {"номер": number, "подпись": FAKE_SIGNATURE}


# --- образцы ядра (их байты уже сверены, здесь только носитель) ---
INTENT = {
    "chain_id": "HALF2", "intent_v": 1, "kind": 1, "source": RIGHT, "recipient": blob("recipient"), "amount": 37,
    "expiry": 90, "replay_key": blob("replay", 16), "fee_limit": 3, "priority": 1, "mode": 1, "protection_v": 1,
}
X = {"позиция": POSITION, "связь": blob("x")}
REQUEST_KEY = {
    "chain_id": "HALF2", "authority": RIGHT, "method": 1,
    "request_id": {"позиция": POSITION, "случайная часть": blob("request", 16)},
}
PERMISSION = {"алгоритм": 1, "ключ": FAKE_KEY, "подпись": FAKE_SIGNATURE}
BINDING = {
    "op_id": X, "намерение": INTENT, "rules_v": 1, "epoch": 3, "bound_map": 7, "members": ["QA", "QB"],
    "decider": "QD", "fee": 2, "fee_base": 1,
}
OWN = ["своя", {"seq": 12}]
FOREIGN = ["чужая", {"комитет": "QA", "блок": blob("foreign"), "место": 5}]


def role(name, fields, seq=1):
    return {"store_v": 1, "owner": "QB", "seq": seq, "содержание": [name, fields]}


HEIGHT = role("HEIGHT", {"прежняя": 40, "новая": 41, "epoch": 3})


def vote_message(kind, block, r=0):
    return {"вид": kind, "алгоритм": 1, **PLACE, "r": r, "за": block}


BP, BQ = blob("BP"), blob("BQ")
SIGNED_VOTE = {"сообщение": vote_message(0x82, BP), **sig(1)}
SIGNED_PREVOTE = {"сообщение": vote_message(0x81, BP), **sig(2)}
PROPOSAL = {"сообщение": {"вид": 0x80, "алгоритм": 1, **PLACE, "r": 1, "блок": BP, "vr": 0}, **sig(0)}


def cert(kind):
    return {"версия": 1, "вид": kind, "алгоритм": 1, **PLACE, "r": 0, "блок": BP, "подписи": [sig(0), sig(1), sig(2)]}


HEADER = {
    "версия": 1, **PLACE, "прежний": blob("previous"), "время": 1_800_000_000_000, "корень": blob("root"),
    "хеш журнала": blob("log"), "записей": 1, "хеш тела": blob("body"),
}
SOURCE = {"заголовок": HEADER, "сертификат": cert(0x82)}
BLOCK = {"заголовок": HEADER, "тело": {"версия": 1, "источники": [], "входы": [], "записи": [HEIGHT]}}


def confirm(record):
    path = {"прежний хеш журнала": blob("before"), "место": 0, "соседи": [], "запись": record}
    return {"версия": 1, "источник": SOURCE, "путь": path}


ASKED = {"запрос": REQUEST_KEY, "op_id": X}
CONFIRM_BIND = confirm(role("BIND", {"запрос": REQUEST_KEY, "привязка": BINDING}))
CONFIRM_PREPARE = confirm(role("PREPARE", {"сторона": 1, "привязка": BINDING, "сумма": 39}))
CONFIRM_RESULT = confirm(role("RESULT", {"op_id": X, "основание": 1, "height": 41}))
CONFIRM_APPLY = confirm(role("APPLY", {"op_id": X, "сторона": 1, "итог": OWN, "проводка": ["зачисление", {"amount": 37}]}))
CONFIRM_READ = confirm(role("READ", {**ASKED, "expiry": 90, "position": 4, "height": 41, "ответ": 4}))


# --- образцы реестра и сети ---
def node_key(i):
    return blob(f"node {i}", 1952)


def validator(i, weight=1):
    return {"оператор": f"OP{i}", "алгоритм": 1, "ключ голоса": blob(f"vote {i}", 1952), "ключи узлов": [node_key(i)], "вес": weight}


def committee_of(count, start=0):
    return [validator(start + i) for i in range(count)]


FOUR = committee_of(4)
LOW, MIDDLE, HIGH = "00" * 33, "01" + "80" + "00" * 31, "ff" * 33


def rows(owners, bounds):
    return [{"начало": a, "конец": b, "комитет": c} for (a, b), c in zip(zip(bounds, bounds[1:]), owners)]


ROWS = rows(["QA", "QB"], [LOW, MIDDLE, HIGH])
GENESIS_VALUE = {
    "версия": 1, "chain_id": "HALF2", "время": 1_800_000_000_000, "rules_v": 1, "реестр": "QR",
    "комитеты": [{"комитет": "QA", "состав": FOUR}, {"комитет": "QB", "состав": committee_of(4, 4)},
                 {"комитет": "QR", "состав": committee_of(4, 8)}],
    "карта": ROWS,
    "остатки": [{"право": "11" * 32, "сумма": 5}, {"право": "22" * 32, "сумма": 7}],
    "планы": [{"вид": 1, "комитет": "QA", "номер": 1, "состав": committee_of(4, 12)},
              {"вид": 2, "комитет": "QM", "номер": 1, "состав": committee_of(4, 16)}],
}

READINESS = {"вид": 0x83, "алгоритм": 1, **PLACE, "план": 4, "блок": BP, "снимок": blob("snapshot")}
ADDRESS = {
    "вид": 0x86, "алгоритм": 1, "genesis_id": GENESIS, "ключ": node_key(0),
    "адреса": [["IPv4", {"ip": "c0000201", "порт": 4000}], ["IPv6", {"ip": "20010db8" + "00" * 12, "порт": 4001}],
               ["ретранслятор", {"узел": blob("relay")}]],
    "номер": 2, "срок": 1_900_000_000_000,
}
SOURCE_ANSWER = {
    "вид": 0x87, "алгоритм": 1, "genesis_id": GENESIS, "число": blob("nonce"), "вопрос": ["точка", {"номер": 3}],
    "ответ": ["точка", {"номер": 3, "блок": BP}],
}
READ = {"вид": 0x88, "алгоритм": 1, "genesis_id": GENESIS, "кому": blob("to"), "позиция": POSITION, "срез": ["новый", {}]}

ROLES_13_19 = [
    role("PLAN", {"вид": 1, "комитет": "QB", "epoch": 4, "номер": 1, "состав": FOUR}),
    role("CLOSE", {"план": FOREIGN, "номер": 1, "снимок": blob("snap")}),
    role("READY", {"комитет": "QB", "epoch": 4, "номер": 1, "h": 41, "блок": BP, "снимок": blob("snap")}),
    role("HANDOVER", {"комитет": "QB", "план": OWN, "закрытие": FOREIGN, "готовность": OWN, "h": 41, "снимок": blob("snap")}),
    role("POINT", {"номер": 1, "прежняя": GENESIS, "карта": 0, "состав": FOUR, "rules_v": 1, "wire_v": 1, "protection_v": 1}),
    role("FREEZE", {"номер": 1, "снимок": blob("snap")}),
    role("CANCEL", {"номер": 1, "заморозка": 40}),
]
READY_INPUT = [
    "готовность",
    {"комитет": "QB", "epoch": 4, "номер": 1, "h": 41, "блок": BP, "снимок": blob("snap"), "алгоритм": 1,
     "подписи": [sig(0), sig(1), sig(2)]},
]
BODY_16 = {"версия": 1, "источники": [], "входы": [READY_INPUT], "записи": [HEIGHT]}

ROOT_KEYS = [["комитет", {"комитет": "QB"}], ["план", {"комитет": "QB"}], ["реестр", {}], ["карта", {}]]
VALUES = {
    "комитет": {"epoch": 3, "состав": FOUR, "начало": GENESIS, "время": 1_800_000_000_000, "первая": 1,
                "снимок": {"h": 40, "хеш": blob("snap")}},
    "план": {"вид": 1, "номер": 1, "состояние": 1, "высота": 7},
    "реестр": {"точка": 0, "высота": 0, "rules_v": 1, "заморозка": 5},
    "карта": {"номер": 0, "строки": ROWS},
}


# --- деревья (ADR 0003): доказательства ключей реестра ---
def key_bytes(key):
    return s.encode(s.root_key, key)


def bits(path, i):
    return path[i // 8] >> (7 - i % 8) & 1


def subtree(pairs, depth=0):
    if not pairs:
        return bytes(32)
    if len(pairs) == 1:
        return pairs[0][1]
    sides = [[p for p in pairs if bits(p[0], depth) == side] for side in (0, 1)]
    return s.H(0x13, subtree(sides[0], depth + 1) + subtree(sides[1], depth + 1))


def leaf(key):
    path = s.H(0x10, key_bytes(key))
    value_hash = s.H(0x11, s.VALUES[key[0]].write(VALUES[key[0]]))
    return path, s.H(0x12, path + value_hash), value_hash


SERVICE = [leaf(k) for k in ROOT_KEYS]
ROOTS = {"строки": [], "служебное дерево": subtree(SERVICE).hex()}
ROOT_HASH = s.H(0x14, s.encode(s.roots, ROOTS)).hex()


def proof(key):
    path, depth, near, tree = s.H(0x10, key_bytes(key)), 0, [], SERVICE
    while len(tree) > 1:
        side = bits(path, depth)
        near.append(subtree([p for p in tree if bits(p[0], depth) != side], depth + 1).hex())
        tree = [p for p in tree if bits(p[0], depth) == side]
        depth += 1
    if not tree:
        end = ["пусто", {}]
    elif tree[0][0] == path:
        end = ["значение", VALUES[key[0]]]
    else:
        end = ["чужой лист", {"путь": tree[0][0].hex(), "хеш значения": tree[0][2].hex()}]
    return {"версия": 1, "ключ": key, "корни": ROOTS, "соседи": near, "конец": end}


PROOFS = [proof(k) for k in ROOT_KEYS]


# --- тела методов ---
BALANCE = {"соседи": [blob("near")], "конец": ["значение", 5]}
BODIES = {
    1: {},
    10: {"предложение": PROPOSAL, "блок": BLOCK},
    11: SIGNED_VOTE,
    12: cert(0x81),
    13: {"версия": 1, "тип": 2, "алгоритм": 1, **PLACE, "r": 2, "подписи": [{"номер": 1, "вид": 0x82, "за": BP, "подпись": FAKE_SIGNATURE}]},
    14: cert(0x82),
    15: {"комитет": "QB", "epoch": 3, "h": 41, "r": 2, "что": ["тело", {"блок": BP}]},
    16: {"блок": BLOCK},
    17: {"сообщение": READINESS, **sig(2)},
    18: ["голоса", None],  # заполняется ниже: порядок по подписанным байтам
    30: {"карта": 7, "подтверждение": CONFIRM_BIND},
    31: {"карта": 7, "подтверждение": CONFIRM_PREPARE},
    32: {"карта": 7, "подтверждение": CONFIRM_PREPARE},
    33: {"карта": 7, "итог": CONFIRM_RESULT, "привязка": CONFIRM_BIND},
    34: {"карта": 7, "подтверждение": CONFIRM_APPLY},
    35: ["X", {"op_id": X}],
    36: {"источник": SOURCE, "доказательство": PROOFS[3]},
    50: {"карта": 7, "запрос": REQUEST_KEY, "намерение": INTENT, "разрешение": PERMISSION, "обращение": PERMISSION},
    51: {"карта": 7, "запрос": REQUEST_KEY, "op_id": X, "expiry": 90, "обращение": PERMISSION},
    52: {"карта": 7, "чтение": READ, "разрешение": PERMISSION},
    53: CONFIRM_READ,
    54: {"источник": SOURCE, "позиция": POSITION, "корни": {"строки": [], "служебное дерево": blob("service")},
         "остатки": [BALANCE] * 5},
    55: {"код": 2},
    70: {"комитет": "QB", "h": 41},
    71: ["блок", {"блок": BLOCK, "сертификат": cert(0x82)}],
    72: {"комитет": "QB"},
    73: ["голова", {"источник": SOURCE}],
    74: {"число": blob("nonce"), "вопрос": ["точка", {"номер": 3}]},
    75: {"сообщение": SOURCE_ANSWER, "подпись": FAKE_SIGNATURE},
    76: {"номер": 3},
    77: ["точка", {"подтверждение": confirm(ROLES_13_19[4])}],
    78: {"комитет": "QB", "h": 41, "ключ": ROOT_KEYS[0]},
    79: ["ключ", {"источник": SOURCE, "доказательство": PROOFS[0]}],
    94: {"пересылка": 1, "данные": "0102030405"},
    110: {"сообщение": ADDRESS, "подпись": FAKE_SIGNATURE},
    111: {"сторона": 1, "узел": blob("node id"), "пересылка": 1},
    112: {"код": 1},
}
two = sorted([SIGNED_VOTE, {"сообщение": vote_message(0x82, BQ), **sig(1)}], key=lambda v: s.any_message.write(v["сообщение"]))
BODIES[18] = ["голоса", {"первое": two[0], "второе": two[1]}]
assert set(BODIES) <= set(n.METHODS) and len(BODIES) == 37


def envelope(code, body=None, klass=None, reply=None, **extra):
    """Конверт метода: класс и «ответ на» по таблице методов."""
    _, classes, kind, _ = n.METHODS[code]
    if reply is None:
        reply = 5 if kind == "да" else None
    data = n.write_envelope("HALF2", code, 9, reply, BODIES[code] if body is None else body)
    return {"task": "read", "kind": "конверт", "class": klass or classes[0], "hex": data.hex()}


# --- порча полей ---
# Записи ядра и повторяющиеся части: внутри другой записи портят только их первое поле.
CORE = {
    "предложение", "блок", "подтверждение", "итог", "привязка", "запрос", "намерение", "разрешение", "обращение", "op_id",
    "источник", "доказательство", "корни", "позиция", "состав", "сообщение", "источники", "записи",
}
WHOLE_BODY_CORE = {11, 12, 13, 14, 53}  # тело целиком — запись ядра


def edits(part):
    """Замены одного поля: значения на краях пределов и чужие коды."""
    size, old = len(part), int.from_bytes(part, "big")
    if size in (1, 2, 4, 8):
        values = {
            1: (0, 1, 2, 3, 4, 5, 6, 7, 10, 11, 12, 13, 20, 0x80, 0x81, 0x82, 0x83, 0x86, 0xFF),
            2: (0, 1, 2, 99, 100, 65535),
            4: (0, 1, 2, 3, 4, 5, 9, 17, 65, 101, 257, 1025, 65536, 2**32 - 1, old + 1),
            8: (0, 1, s.MAX, s.MAX + 1, s.MAX_TIME, s.MAX_TIME + 1, 2**64 - 1),
        }[size]
        return [v.to_bytes(size, "big") for v in dict.fromkeys(values) if v != old and v < 256**size]
    changed = [bytes([part[0] ^ 1]) + part[1:]]
    if size <= 33:
        changed += [bytes(size), b"\xff" * size, b"a" + part[1:], b"0" + part[1:]]
    return [c for c in dict.fromkeys(changed) if c != part]


def unit(path, core_body):
    """Часть пути, за которую портят только первое встреченное поле."""
    if core_body and path[:1] == ("тело",) and len(path) > 1:
        return ("тело",)
    for i, name in enumerate(path):
        if name in CORE:
            return path[: i + 1]
    return path


def spoil(base, data, log, query, skip=(), core_body=False):
    done = set()
    yield base + "/верно", query(data)
    yield base + "/лишний байт", query(data + b"\0")
    for path, start, size in log:
        key = unit(path, core_body)
        if key in done or (path and path[0] in skip):
            continue
        done.add(key)
        field = "/".join(path) or "код варианта"
        yield f"{base}/{field}/обрыв", query(data[:start])
        for i, new in enumerate(edits(data[start : start + size])):
            yield f"{base}/{field}/{i}", query(data[:start] + new + data[start + size :])


def logged(read, data):
    log = []
    read(s.Reader(data, log))
    return log


def read_query(kind):
    return lambda data: {"task": "read", "kind": kind, "hex": data.hex()}


HEADER_FIELDS = ("wire_v", "chain_id", "метод", "номер", "ответ на")


def reading_cases():
    samples = [
        ("приветствие", n.hello, {
            "вид": 1, "genesis_id": GENESIS, "chain_id": "HALF2",
            "пары": [{"wire_v": 1, "protection_v": 1}, {"wire_v": 2, "protection_v": 1}], "пределы": [1048576] * 6}),
        ("подтверждение пары", n.pair_confirmation, {
            "вид": 2, "выбрана": {"wire_v": 1, "protection_v": 1}, "свои": [{"wire_v": 1, "protection_v": 1}],
            "чужие": [{"wire_v": 1, "protection_v": 1}, {"wire_v": 1, "protection_v": 2}]}),
        ("состав", n.committee, FOUR),
        ("genesis", n.genesis, GENESIS_VALUE),
        ("байты готовности", n.readiness_bytes, READINESS),
        ("байты адреса", n.address_bytes, ADDRESS),
        ("байты источника", n.source_bytes, SOURCE_ANSWER),
        ("байты источника", n.source_bytes, {**SOURCE_ANSWER, "вопрос": ["сеть стоит", {}], "ответ": ["сеть стоит", {"номер": 3, "блок": BP, "время": 5}]}),
        ("байты источника", n.source_bytes, {**SOURCE_ANSWER, "вопрос": ["время", {}], "ответ": ["время", {"время": 5}]}),
        ("байты источника", n.source_bytes, {**SOURCE_ANSWER, "вопрос": ["последняя точка", {}], "ответ": ["нет такой точки", {"последняя": 2}]}),
        ("байты чтения", n.read_bytes, READ),
        ("байты чтения", n.read_bytes, {**READ, "срез": ["одна сторона", {}]}),
        *[("запись роли", s.role, r) for r in ROLES_13_19],
        ("тело блока", s.body, BODY_16),
        *[("ключ корня", s.root_key, k) for k in ROOT_KEYS],
        *[("доказательство ключа", s.key_proof, p) for p in PROOFS],
    ]
    count = {}
    for kind, t, value in samples:
        data = s.encode(t, value)
        index = count[kind] = count.get(kind, -1) + 1
        read_t = n.genesis if t is n.genesis else t
        log = logged(read_t.read, data)
        yield from spoil(f"ч2/{kind}/{index}", data, log, read_query(kind))

    # конверты: поля конверта портят один раз на класс
    seen_classes = set()
    for code in BODIES:
        name, classes = n.METHODS[code][:2]
        q = envelope(code)
        data = bytes.fromhex(q["hex"])
        log = []
        n.read_envelope(data, q["class"], log)
        skip = HEADER_FIELDS if q["class"] in seen_classes else ()
        seen_classes.add(q["class"])
        # тело логируется под «тело»; поля конверта — под своими именами
        query = lambda d, q=q: {**q, "hex": d.hex()}
        yield from spoil(f"ч2/конверт {name}/0", data, log, query, skip=skip, core_body=code in WHOLE_BODY_CORE)


def stream_cases():
    long = raw("long", 16376 + 100)
    short = raw("short", 40)
    k5 = n.write_stream([(5, long)])
    first, rest = k5[: 8 + 16376], k5[8 + 16376 :]
    hello = n.write_stream([(0, short)])
    stream = hello + first + n.write_stream([(1, short)]) + rest
    q = read_query("поток кусков")
    yield "ч2/поток кусков/0/верно", q(stream)
    yield "ч2/поток кусков/0/лишний байт", q(stream + b"\0")
    # поля первого куска (начало класса 0): класс, место, всего, длина, данные
    at, done = 0, []
    for field, size in (("класс", 1), ("место", 1), ("всего", 4), ("длина", 2), ("данные", 40)):
        yield f"ч2/поток кусков/0/{field}/обрыв", q(hello[:at])  # пустой или рваный поток
        for i, new in enumerate(edits(hello[at : at + size])):
            yield f"ч2/поток кусков/0/{field}/{i}", q(hello[:at] + new + hello[at + size :])
        at += size
    # продолжение: место и длина второго куска
    start = len(hello) + len(first) + len(n.write_stream([(1, short)]))
    for field, offset, size in (("место продолжения", 1, 1), ("длина продолжения", 2, 2), ("класс продолжения", 0, 1)):
        for i, new in enumerate(edits(stream[start + offset : start + offset + size])):
            yield f"ч2/поток кусков/0/{field}/{i}", q(stream[: start + offset] + new + stream[start + offset + size :])
    yield "ч2/поток кусков/особые/начало поверх начала", q(hello[:-5] + hello)
    yield "ч2/поток кусков/особые/продолжение без начала", q(rest)
    yield "ч2/поток кусков/особые/обрыв сообщения", q(first)
    yield "ч2/поток кусков/особые/неполный кусок в середине", q(n.write_stream([(5, long)])[: 8 + 16000] + hello)
    for klass, limit in n.CLASS_LIMITS.items():
        body = bytes(limit)
        yield f"ч2/поток кусков/особые/класс {klass} в пределе", q(n.write_stream([(klass, body)]))
        head = bytes([klass, 1]) + (limit + 1).to_bytes(4, "big") + (16376).to_bytes(2, "big") + bytes(16376)
        yield f"ч2/поток кусков/особые/класс {klass} больше предела", q(head)


def list_cases():
    """Списки на краю предела из верных элементов и повторы."""
    hello = lambda count: {"вид": 1, "genesis_id": GENESIS, "chain_id": "HALF2",
                           "пары": [{"wire_v": i + 1, "protection_v": 1} for i in range(count)], "пределы": [1048576] * 6}
    for count in (0, 1, 64, 65):
        yield f"ч2/особые-списки/приветствие {count} пар", read_query("приветствие")(s.encode(n.hello, hello(count)))
    yield "ч2/особые-списки/пары не по порядку", read_query("приветствие")(s.encode(n.hello, {**hello(2), "пары": [{"wire_v": 2, "protection_v": 1}, {"wire_v": 1, "protection_v": 2}]}))
    yield "ч2/особые-списки/предел сообщения 0", read_query("приветствие")(s.encode(n.hello, {**hello(1), "пределы": [0] * 6}))
    for count in (3, 4, 16, 17):
        yield f"ч2/особые-списки/состав {count}", read_query("состав")(s.encode(n.committee, committee_of(count)))
    for count in (0, 1, 4, 5):
        v = {**validator(0), "ключи узлов": [node_key(100 + i) for i in range(count)]}
        yield f"ч2/особые-списки/ключей узла {count}", read_query("состав")(s.encode(n.committee, [v, *committee_of(3, 1)]))
    for count in (0, 1, 8, 9):
        value = {**ADDRESS, "адреса": [["IPv4", {"ip": "c0000201", "порт": 4000 + i}] for i in range(count)]}
        yield f"ч2/особые-списки/адресов {count}", read_query("байты адреса")(s.encode(n.address_bytes, value))
    heavy = lambda count: sum((v["вес"] for v in count), 0)
    big = [validator(i, weight=s.MAX // 4 + 1) for i in range(4)]
    yield "ч2/особые-списки/сумма весов за пределом", read_query("состав")(s.encode(n.committee, big))
    exact = [validator(i, weight=s.MAX // 4) for i in range(3)] + [validator(3, weight=s.MAX - 3 * (s.MAX // 4))]
    yield "ч2/особые-списки/сумма весов в пределе", read_query("состав")(s.encode(n.committee, exact))
    for count in (1, 2, 64):
        names = [f"C{i:02}" for i in range(count)]
        committees = [{"комитет": name, "состав": FOUR} for name in names]
        value = {**GENESIS_VALUE, "реестр": names[0], "комитеты": committees,
                 "карта": rows([names[-1]], [LOW, HIGH]), "остатки": [], "планы": []}
        yield f"ч2/особые-списки/комитетов genesis {count}", read_query("genesis")(s.encode(n.genesis, value))
    for count in (1, 1024):
        bounds = [LOW] + [f"{i:066x}" for i in range(1, count)] + [HIGH]
        value = {**GENESIS_VALUE, "карта": rows(["QA"] * count, bounds)}
        yield f"ч2/особые-списки/строк карты {count}", read_query("genesis")(s.encode(n.genesis, value))
    for count in (100, 101):
        entry = ["готовность", {**READY_INPUT[1], "подписи": [sig(i % 100) for i in range(count)]}]
        yield f"ч2/особые-списки/подписей готовности {count}", read_query("тело блока")(s.encode(s.body, {**BODY_16, "входы": [entry]}))


def genesis_cases():
    def case(name, **change):
        value = {**GENESIS_VALUE, **change}
        return f"ч2/особые-genesis/{name}", read_query("genesis")(s.encode(n.genesis, value))

    base = GENESIS_VALUE["комитеты"]
    yield case("реестра нет среди комитетов", реестр="QZ")
    yield case("строка карты у реестра", карта=rows(["QR", "QB"], [LOW, MIDDLE, HIGH]))
    yield case("строка карты у чужого комитета", карта=rows(["QZ", "QB"], [LOW, MIDDLE, HIGH]))
    yield case("карта не с нуля", карта=rows(["QA"], ["00" * 32 + "01", HIGH]))
    yield case("карта не до конца", карта=rows(["QA"], [LOW, "ff" * 32 + "fe"]))
    yield case("карта с пробелом", карта=rows(["QA"], [LOW, MIDDLE]) + rows(["QB"], ["02" + "00" * 32, HIGH]))
    yield case("карта с перекрытием", карта=rows(["QA"], [LOW, MIDDLE]) + rows(["QB"], ["00" * 32 + "01", HIGH]))
    yield case("пустая строка карты", карта=rows(["QA", "QA", "QB"], [LOW, MIDDLE, MIDDLE, HIGH]))
    yield case("комитеты не по порядку", комитеты=[base[1], base[0], base[2]])
    yield case("комитет повторён", комитеты=[base[0], base[0], base[2]])
    yield case("остатки не по порядку", остатки=GENESIS_VALUE["остатки"][::-1])
    yield case("остатки повторены", остатки=[GENESIS_VALUE["остатки"][0]] * 2)
    yield case("сумма остатков за пределом", остатки=[{"право": "11" * 32, "сумма": s.MAX}, {"право": "22" * 32, "сумма": 1}])
    yield case("сумма остатков в пределе", остатки=[{"право": "11" * 32, "сумма": s.MAX - 1}, {"право": "22" * 32, "сумма": 1}])
    plan = lambda kind, name, num: {"вид": kind, "комитет": name, "номер": num, "состав": FOUR}
    yield case("планы не по порядку", планы=[plan(2, "QM", 1), plan(1, "QA", 1)])
    yield case("планы повторены", планы=[plan(1, "QA", 1), plan(1, "QA", 1)])
    yield case("план чужого комитета", планы=[plan(1, "QZ", 1)])
    yield case("план реестра", планы=[plan(1, "QR", 1)])
    yield case("план вида 1 нового комитета", планы=[plan(1, "QM", 1), plan(2, "QM", 1)])
    yield case("перенос на занятую метку", планы=[plan(2, "QA", 1)])
    yield case("перенос с меткой дважды", планы=[plan(2, "QM", 1), plan(2, "QM", 2)])
    data = s.encode(n.genesis, GENESIS_VALUE)
    yield "ч2/особые-genesis/файл длиннее предела", read_query("genesis")(data + bytes(n.BIG + 1 - len(data)))
    yield "ч2/особые-genesis/файл в пределе с лишним", read_query("genesis")(data + bytes(n.BIG - len(data)))


def envelope_cases():
    for code in BODIES:
        name, classes, kind, _ = n.METHODS[code]
        wrong = next(c for c in range(1, 7) if c not in classes)
        yield f"ч2/особые-конверт/{name} чужой класс", envelope(code, klass=wrong)
        toggled = envelope(code, reply=5 if kind == "нет" else None)
        if kind == "да":
            data = n.write_envelope("HALF2", code, 9, None, BODIES[code])
            toggled = {**toggled, "hex": data.hex()}
        yield f"ч2/особые-конверт/{name} «ответ на» наоборот", toggled
        yield f"ч2/особые-конверт/{name} класс вне таблицы", envelope(code, klass=classes[-1]) if len(classes) == 1 else envelope(code, klass=classes[-1])
    for klass, code in ((1, 11), (2, 1), (3, 55), (4, 72), (5, 94), (6, 112)):
        data = bytes.fromhex(envelope(code, klass=klass)["hex"])
        for name, size in (("в пределе", n.CLASS_LIMITS[klass]), ("за пределом", n.CLASS_LIMITS[klass] + 1)):
            yield (
                f"ч2/особые-конверт/длина {name}, класс {klass}",
                {"task": "read", "kind": "конверт", "class": klass, "hex": (data + bytes(size - len(data))).hex()},
            )
    for code, alternatives in (
        (30, [("подготовка с PREPARE", {"карта": 7, "подтверждение": CONFIRM_PREPARE})]),
        (31, [("свидетельство с BIND", {"карта": 7, "подтверждение": CONFIRM_BIND})]),
        (33, [("итог с чужой X", {"карта": 7, "итог": CONFIRM_RESULT, "привязка": confirm(role("BIND", {"запрос": REQUEST_KEY, "привязка": {**BINDING, "op_id": {**X, "связь": BP}}}))}),
              ("итог без RESULT", {"карта": 7, "итог": CONFIRM_BIND, "привязка": CONFIRM_BIND})]),
        (36, [("карта заменена ключом реестра", {"источник": SOURCE, "доказательство": PROOFS[2]}),
              ("карта без значения", {"источник": SOURCE, "доказательство": {**PROOFS[3], "конец": ["пусто", {}]}})]),
        (53, [("ответ записью RESULT", CONFIRM_RESULT)]),
        (18, [("пара не по порядку", ["голоса", {"первое": two[1], "второе": two[0]}]),
              ("пара одна и та же", ["голоса", {"первое": two[0], "второе": two[0]}]),
              ("пара разных видов", ["голоса", {"первое": SIGNED_PREVOTE, "второе": SIGNED_VOTE}]),
              ("пара разных раундов", ["голоса", {"первое": SIGNED_VOTE, "второе": {"сообщение": vote_message(0x82, BQ, r=1), **sig(1)}}]),
              ("пара разных номеров", ["голоса", {"первое": two[0], "второе": {**two[1], "номер": 3}}])]),
        (77, [("точка с BIND", ["точка", {"подтверждение": CONFIRM_BIND}])]),
        (54, [("четыре остатка", {**BODIES[54], "остатки": [BALANCE] * 4})]),
    ):
        for name, body in alternatives:
            yield f"ч2/особые-конверт/{name}", envelope(code, body=body)


def special_cases():
    """Назначенные пары R-3, R-4 и AC-2: имена — из assigned.TABLE."""
    out = {}

    def read(name, kind, data, **extra):
        out[name] = {"task": "read", "kind": kind, "hex": data.hex(), **extra}

    def conv(name, value):
        out[name] = value

    two_keys = [*FOUR[:3], {**FOUR[3], "ключ голоса": FOUR[0]["ключ голоса"]}]
    read("дубль ключа голоса", "состав", s.encode(n.committee, two_keys))
    read("дубль ключа узла у двух", "состав", s.encode(n.committee, [*FOUR[:3], {**FOUR[3], "ключи узлов": [node_key(0)]}]))
    read("дубль ключа узла у одного", "состав", s.encode(n.committee, [{**FOUR[0], "ключи узлов": [node_key(0)] * 2}, *FOUR[1:]]))
    same = ["IPv4", {"ip": "c0000201", "порт": 4000}]
    read("дубль адреса", "байты адреса", s.encode(n.address_bytes, {**ADDRESS, "адреса": [same, same]}))
    read("дубль номера подписи в наборе", "набор подписей", s.encode(s.signature_set, {**cert(0x82), "подписи": [sig(0), sig(0)]}))
    entry = ["готовность", {**READY_INPUT[1], "подписи": [sig(0), sig(0)]}]
    read("дубль номера подписи во входе готовности", "тело блока", s.encode(s.body, {**BODY_16, "входы": [entry]}))

    vote_bytes = s.encode(s.vote, SIGNED_VOTE)
    read("готовность в голосе", "голос", b"\x83" + vote_bytes[1:])
    set_bytes = s.encode(s.signature_set, cert(0x82))
    read("готовность в наборе подписей", "набор подписей", set_bytes[:2] + b"\x83" + set_bytes[3:])
    body = envelope(11)
    data = bytes.fromhex(body["hex"])
    at = data.index(vote_bytes[:40])
    conv("готовность в конверте голоса", {**body, "hex": (data[:at] + b"\x83" + data[at + 1 :]).hex()})
    conv("wire_v 1, в голосе алгоритм 2", {**body, "hex": (data[: at + 1] + b"\x02" + data[at + 2 :]).hex()})

    point = dict(ROLES_13_19[4]["содержание"][1])
    for field in ("wire_v", "rules_v", "protection_v"):
        read(f"POINT с {field} 2", "запись роли", s.encode(s.role, role("POINT", {**point, field: 2})))
    env = bytes.fromhex(envelope(72)["hex"])
    conv("конверт с wire_v 2", {**envelope(72), "hex": (b"\x00\x02" + env[2:]).hex()})

    for count, name in ((0, "ноль участников"), (1, "один участник")):
        read(name, "привязка", s.encode(s.binding, {**BINDING, "members": ["QA"] * count}))
    at = 2 + 1 + 5  # wire_v, метка HALF2
    env = bytes.fromhex(envelope(72)["hex"])
    conv("метод 2", {**envelope(72), "hex": (env[:at] + b"\x02" + env[at + 1 :]).hex()})
    record_bytes = s.encode(s.role, HEIGHT)
    read("запись 12", "запись роли", record_bytes[: 2 + 3 + 8] + b"\x0c" + record_bytes[2 + 3 + 8 + 1 :])
    chunk = n.write_stream([(1, b"abc")])
    read("класс 7", "поток кусков", b"\x07" + chunk[1:])

    for kind, name in (("приветствие", "приветствие"), ("подтверждение пары", "подтверждение пары")):
        read(f"{name} длиннее предела класса", kind, bytes(n.CLASS_LIMITS[0] + 1))
    data = s.encode(n.genesis, {**GENESIS_VALUE, "остатки": [{"право": "11" * 32, "сумма": s.MAX}, {"право": "22" * 32, "сумма": 1}]})
    read("сумма остатков за пределом, планы оборваны", "genesis", data[:-1])

    foreign = {**ADDRESS, "genesis_id": blob("other genesis")}
    read("адрес чужой сети, чтение", "байты адреса", s.encode(n.address_bytes, foreign))
    return out


def signature_cases(folder):
    """Подписи 83, 86, 87, 88, голос под готовностью, проверка адреса; хеши genesis и узла."""
    key, other = Key("node", folder), Key("other", folder)
    address = {**ADDRESS, "ключ": key.public.hex()}
    messages = {
        "готовность": (n.readiness_bytes, 0x83, READINESS),
        "адрес": (n.address_bytes, 0x86, address),
        "источник": (n.source_bytes, 0x87, SOURCE_ANSWER),
        "чтение": (n.read_bytes, 0x88, READ),
    }
    out = {}
    for name, (t, purpose, value) in messages.items():
        data = s.encode(t, value)
        good = key.sign(data, s.ctx(purpose))
        task = {"task": "signature", "of": name, "message": data.hex(), "signature": good.hex(), "key": key.public.hex()}
        out[f"{name}: верно"] = (task, {"signed": data.hex(), "ctx": s.ctx(purpose).hex(), "valid": True})
        out[f"{name}: чужой ключ"] = ({**task, "key": other.public.hex()}, {"valid": False})
        wrong = key.sign(data, s.ctx(0x82))
        out[f"{name}: подпись под чужим назначением"] = ({**task, "signature": wrong.hex()}, None)
        # те же ошибки в задании подписи, в чтении и внутри конверта той же версии сеанса
        method, field = {"готовность": (17, "сообщение"), "адрес": (110, "сообщение"), "источник": (75, "сообщение"), "чтение": (52, "чтение")}[name]
        env = bytes.fromhex(envelope(method, body={**BODIES[method], field: value})["hex"])
        at = env.index(data)
        for case, changed in (
            ("алгоритм 0", data[:1] + b"\x00" + data[2:]),
            ("алгоритм 2", data[:1] + b"\x02" + data[2:]),
            ("без байта алгоритма", data[:1] + data[2:]),
            ("чужое назначение", bytes([0x82]) + data[1:]),
        ):
            out[f"{name}: {case}"] = ({"task": "read", "kind": f"байты {GENITIVE[name]}", "hex": changed.hex()}, None)
            out[f"{name}: {case}, в задании подписи"] = ({**task, "message": changed.hex()}, None)
            wrapped = env[:at] + changed + env[at + len(data) :]
            out[f"{name}: {case} в конверте"] = ({**envelope(method), "hex": wrapped.hex()}, None)

    vote = s.encode(s.vote, {**SIGNED_VOTE, "подпись": key.sign(s.encode(n.readiness_bytes, READINESS), s.ctx(0x83)).hex()})
    out["подпись готовности под байтами голоса"] = ({"task": "signature", "of": "голос", "vote": vote.hex(), "key": key.public.hex()}, None)

    def address_task(name, value, signature, network=GENESIS, result="принят"):
        body = s.encode(s.record(("сообщение", n.address_bytes), ("подпись", s.b3309)), {"сообщение": value, "подпись": signature.hex()})
        out[name] = ({"task": "address-check", "hex": body.hex(), "genesis_id": network}, {"result": result})

    signed = key.sign(s.encode(n.address_bytes, address), s.ctx(0x86))
    address_task("адрес своей сети, проверка", address, signed)
    foreign = {**address, "genesis_id": blob("other genesis")}
    foreign_signed = key.sign(s.encode(n.address_bytes, foreign), s.ctx(0x86))
    address_task("адрес чужой сети, проверка", foreign, foreign_signed, result="чужая сеть")
    address_task("адрес, подпись чужого ключа", address, other.sign(s.encode(n.address_bytes, address), s.ctx(0x86)), result="подпись неверна")
    address_task("адрес, подпись под чужим назначением", address, key.sign(s.encode(n.address_bytes, address), s.ctx(0x87)), result="подпись неверна")

    data = s.encode(n.genesis, GENESIS_VALUE)
    out["genesis-id: верно"] = ({"task": "genesis-id", "hex": data.hex()}, {"value": s.H(0x01, data).hex()})
    out["genesis-id: версия 2"] = ({"task": "genesis-id", "hex": (b"\x00\x02" + data[2:]).hex()}, {"refusal": "версия"})
    out["genesis-id: лишний байт"] = ({"task": "genesis-id", "hex": (data + b"\0").hex()}, {"refusal": "лишнее"})
    out["genesis-id: обрыв"] = ({"task": "genesis-id", "hex": data[:-1].hex()}, {"refusal": "обрыв"})
    node = b"\x01" + key.public
    out["node-id: верно"] = ({"task": "node-id", "hex": node.hex()}, {"value": s.H(0x04, node).hex()})
    for case, changed, kind in (
        ("алгоритм 0", b"\x00" + node[1:], "код"), ("алгоритм 2", b"\x02" + node[1:], "код"),
        ("лишний байт", node + b"\0", "лишнее"), ("обрыв", node[:-1], "обрыв"),
    ):
        out[f"node-id: {case}"] = ({"task": "node-id", "hex": changed.hex()}, {"refusal": kind})
    return out


GENITIVE = {"готовность": "готовности", "адрес": "адреса", "источник": "источника", "чтение": "чтения"}


def proof_cases():
    for key, proved in zip(ROOT_KEYS, PROOFS):
        q = {"task": "proof-key", "hex": s.encode(s.key_proof, proved).hex(), "key": key_bytes(key).hex(), "committee_root": ROOT_HASH}
        yield f"ч2/ключ реестра/{key[0]}, верно", q, {"step": 0}
        yield f"ч2/ключ реестра/{key[0]}, другой корень", {**q, "committee_root": blob("root")}, {"step": 4}
        yield f"ч2/ключ реестра/{key[0]}, искали другой ключ", {**q, "key": key_bytes(["комитет", {"комитет": "QZ"}]).hex()}, {"step": 2}
        value = dict(VALUES[key[0]])
        first = next(iter(value))
        changed = {**proved, "конец": ["значение", {**value, first: (value[first] + 1) if isinstance(value[first], int) else value[first]}]}
        if isinstance(value[first], int):
            yield f"ч2/ключ реестра/{key[0]}, значение другое", {**q, "hex": s.encode(s.key_proof, changed).hex()}, {"step": 4}
    absent = ["план", {"комитет": "QZ"}]
    near = proof(absent)
    q = {"task": "proof-key", "hex": s.encode(s.key_proof, near).hex(), "key": key_bytes(absent).hex(), "committee_root": ROOT_HASH}
    yield "ч2/ключ реестра/ключа нет", q, {"step": 0}


def cases():
    for name, q in reading_cases():
        yield name, q, None
    for name, q in stream_cases():
        yield name, q, None
    for name, q in list_cases():
        yield name, q, None
    for name, q in genesis_cases():
        yield name, q, None
    for name, q in envelope_cases():
        yield name, q, None
    yield from proof_cases()
    special = {name: (q, None) for name, q in special_cases().items()}
    with tempfile.TemporaryDirectory() as folder:
        special.update(signature_cases(Path(folder)))
    missing = set(TABLE) - set(special)
    assert not missing, f"нет заданий для назначенных ответов: {sorted(missing)}"
    for name, (q, meant) in special.items():
        yield f"ч2/особые/{name}", q, meant


def main(target, intended=None):
    seen, meant = set(), []
    with open(target, "w", encoding="utf-8") as out:
        for name, q, expected in cases():
            assert name not in seen, name
            seen.add(name)
            out.write(json.dumps({"id": name, **q}, ensure_ascii=False) + "\n")
            if expected is not None:
                meant.append({"id": name, **expected})
    if intended:
        Path(intended).write_text("".join(json.dumps(m, ensure_ascii=False) + "\n" for m in meant), encoding="utf-8")


if __name__ == "__main__":
    main(*sys.argv[1:])
