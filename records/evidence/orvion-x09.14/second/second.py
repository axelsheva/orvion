"""Вторая программа ДП-07: чтение и запись байтов P1 по docs/d2, без кода первой стороны.

Копия из orvion-x09.7, дополненная записями реестра (13–19), входом 16 и ключами 16–19 по format-net.md.
Сообщения сети, genesis и подписанные байты — в net.py.

Запуск: python3 -B second.py ВХОД.jsonl ВЫХОД.jsonl
Подписи проверяет системный openssl (ML-DSA-65).
"""

import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path

MAX = 999_999_999_999
MAX_TIME = 253_402_300_799_999
BLOCK_LIMIT = 983_040
PART = 16_777_216


class Refusal(Exception):
    pass


def H(purpose, data):
    return hashlib.sha256(bytes([purpose]) + data).digest()


class Reader:
    """log, если задан, получает (путь поля, смещение, длина) каждого взятого поля."""

    def __init__(self, data, log=None, path=(), base=0):
        self.data, self.pos = data, 0
        self.log, self.path, self.base = log, path, base

    def inside(self, t, name):
        outer, self.path = self.path, (*self.path, name)
        value = t.read(self)
        self.path = outer
        return value

    def take(self, n):
        if self.log is not None:
            self.log.append((self.path, self.base + self.pos, n))
        if self.pos + n > len(self.data):
            raise Refusal("обрыв")
        part = self.data[self.pos : self.pos + n]
        self.pos += n
        return part


# Тип — пара «прочитать, записать». Значение: число, hex-строка, метка, None, список, словарь, [имя, словарь].
class T:
    def __init__(self, read, write):
        self.read, self.write = read, write


def number(width, lo=0, hi=MAX, kind="предел"):
    def read(r):
        v = int.from_bytes(r.take(width), "big")
        if not lo <= v <= hi:
            raise Refusal(kind)
        return v

    return T(read, lambda v: v.to_bytes(width, "big"))


u64 = number(8)
positive = number(8, 1)
u32_any = number(4, 0, 2**32 - 1)
moment = number(8, 0, MAX_TIME)
version = number(2, 1, 1, "версия")
validator = number(2, 0, 99)


class Named(int):
    """Код с именем из таблицы описания: для расчётов это число, в ответе — имя."""

    def __new__(cls, value, name):
        self = super().__new__(cls, value)
        self.name = name
        return self


def code(*allowed, names=None):
    def read(r):
        v = r.take(1)[0]
        if v not in allowed:
            raise Refusal("код")
        return Named(v, names[v]) if names else v

    return T(read, lambda v: bytes([v]))


KIND_NAMES = {0x80: "предложение", 0x81: "предголос", 0x82: "голос", 0x83: "готовность"}
REASONS = {0: "PREPARED", 1: "REPLAY", 2: "CONFLICT", 3: "INSUFFICIENT", 4: "RECIPIENT", 5: "LIMIT"}


def named(names):
    return code(*names, names=names)


algorithm = code(1)


def fixed(n):
    return T(lambda r: r.take(n).hex(), lambda v: bytes.fromhex(v))


b16, b32, b1952, b3309 = fixed(16), fixed(32), fixed(1952), fixed(3309)


def read_label(r):
    n = r.take(1)[0]
    if not 1 <= n <= 32:
        raise Refusal("метка")
    s = r.take(n)
    upper = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ"
    if s[0] not in upper or any(c not in upper + b"0123456789_" for c in s):
        raise Refusal("метка")
    return s.decode()


label = T(read_label, lambda v: bytes([len(v)]) + v.encode())


def optional(inner):
    def read(r):
        flag = r.take(1)[0]
        if flag not in (0, 1):
            raise Refusal("код")
        return inner.read(r) if flag else None

    return T(read, lambda v: b"\0" if v is None else b"\1" + inner.write(v))


def many(inner, lo, hi, ordered=None):
    def read(r):
        n = int.from_bytes(r.take(4), "big")
        if not lo <= n <= hi:
            raise Refusal("предел")
        items = [r.inside(inner, "*") for _ in range(n)]
        if ordered and not ordered(items):
            raise Refusal("порядок")
        return items

    return T(read, lambda v: len(v).to_bytes(4, "big") + b"".join(map(inner.write, v)))


def record(*fields, linked=None):
    """linked(значение) -> ложь означает отказ «связь»; проверка после всех полей записи."""

    def read(r):
        value = {name: r.inside(t, name) for name, t in fields}
        if linked and not linked(value):
            raise Refusal("связь")
        return value

    return T(read, lambda v: b"".join(t.write(v[name]) for name, t in fields))


def variant(cases):
    by_name = {name: (c, t) for c, (name, t) in cases.items()}

    def read(r):
        c = r.take(1)[0]
        if c not in cases:
            raise Refusal("код")
        name, t = cases[c]
        return [name, r.inside(t, name)]

    return T(read, lambda v: bytes([by_name[v[0]][0]]) + by_name[v[0]][1].write(v[1]))


def encode(t, value):
    return t.write(value)


def decode(t, data):
    r = Reader(data)
    value = t.read(r)
    if r.pos != len(data):
        raise Refusal("лишнее")
    return value


def increasing(items):
    numbers = [i["номер"] for i in items]
    return all(a < b for a, b in zip(numbers, numbers[1:]))


# --- операция ---
position = record(("код", code(1)), ("право", b32))
intent = record(
    ("chain_id", label),
    ("intent_v", version),
    ("kind", named({1: "TRANSFER"})),
    ("source", b32),
    ("recipient", b32),
    ("amount", positive),
    ("expiry", positive),
    ("replay_key", b16),
    ("fee_limit", u64),
    ("priority", named({1: "Economy", 2: "Standard", 3: "Priority"})),
    ("mode", named({1: "MODEL"})),
    ("protection_v", version),
)
op_id = record(("позиция", position), ("связь", b32))
request_id = record(("позиция", position), ("случайная часть", b16))
request_key = record(
    ("chain_id", label), ("authority", b32), ("method", named({1: "подача", 2: "статус"})), ("request_id", request_id)
)
permission = record(("алгоритм", algorithm), ("ключ", b1952), ("подпись", b3309))
binding = record(
    ("op_id", op_id),
    ("намерение", intent),
    ("rules_v", version),
    ("epoch", u64),
    ("bound_map", u64),
    ("members", many(label, 1, 2, ordered=lambda m: len(set(m)) == len(m))),
    ("decider", label),
    ("fee", u64),
    ("fee_base", u64),
)

# --- запись роли ---
side = named({1: "отправитель", 2: "получатель"})
reference = variant(
    {
        1: ("своя", record(("seq", positive))),
        2: ("чужая", record(("комитет", label), ("блок", b32), ("место", number(4, 0, 65534)))),
    }
)
posting = variant(
    {
        1: ("списание", record(("released", u64), ("accrued", u64), ("burned", u64))),
        2: ("зачисление", record(("amount", positive))),
        3: ("возврат", record(("amount", positive))),
        4: ("отмена", record(("amount", positive))),
        5: ("нет", record()),
    }
)
def distinct(values):
    return len(set(values)) == len(values)


validator_info = record(
    ("оператор", label),
    ("алгоритм", algorithm),
    ("ключ голоса", b1952),
    ("ключи узлов", many(b1952, 1, 4)),
    ("вес", positive),
)


def read_committee(r):
    members = many(validator_info, 4, 16).read(r)
    if not distinct([m["ключ голоса"] for m in members]):
        raise Refusal("порядок")
    if not distinct([k for m in members for k in m["ключи узлов"]]):
        raise Refusal("порядок")
    if sum(m["вес"] for m in members) > MAX:
        raise Refusal("предел")
    return members


committee = T(read_committee, many(validator_info, 4, 16).write)
position33 = fixed(33)


def ordered_range(v):
    return bytes.fromhex(v["начало"]) < bytes.fromhex(v["конец"])


map_row = record(("начало", position33), ("конец", position33), ("комитет", label), linked=ordered_range)


def covering(rows):
    return (
        rows[0]["начало"] == "00" * 33
        and rows[-1]["конец"] == "ff" * 33
        and all(a["конец"] == b["начало"] for a, b in zip(rows, rows[1:]))
    )


shard_map = many(map_row, 1, 1024, covering)
PLAN_KINDS = {1: "смена состава", 2: "перенос"}
u16_one = number(2, 1, 1, "версия")
change_plan = record(("комитет", label), ("epoch", positive), ("номер", positive), ("состав", committee))
move_plan = record(
    ("комитет", label), ("номер", positive), ("действие", named({1: "деление", 3: "объединение"})), ("прежний", label),
    ("начало", position33), ("конец", position33), ("карта", u64), ("h", positive), ("состав", optional(committee)),
    linked=lambda v: v["прежний"] != v["комитет"] and ordered_range(v),
)


def read_plan(r):
    code_byte = named(PLAN_KINDS).read(r)
    return {"вид": code_byte, **(change_plan if code_byte == 1 else move_plan).read(r)}


def write_plan(v):
    return bytes([v["вид"]]) + (change_plan if v["вид"] == 1 else move_plan).write(v)


plan_record = T(read_plan, write_plan)

balances = record(
    *[(n, u64) for n in ("free", "reserved", "order_reserved", "pledged", "accrued_fee", "pending_credit")]
)
asked = (("запрос", request_key), ("op_id", op_id))
role_body = variant(
    {
        1: ("BIND", record(("запрос", request_key), ("привязка", binding))),
        2: ("LINK", record(*asked, ("намерение", intent))),
        3: ("DENY", record(*asked, ("намерение", intent), ("height", positive), ("fee", u64), ("ответ", named({1: "EXPIRED", 2: "FEE_LIMIT"})))),
        4: (
            "READ",
            record(*asked, ("expiry", positive), ("position", u64), ("height", positive), ("ответ", named({1: "PENDING", 2: "COMMIT", 3: "ABORT", 4: "не привязана"}))),
        ),
        5: ("PREPARE", record(("сторона", side), ("привязка", binding), ("сумма", positive))),
        6: (
            "REFUSE",
            record(("сторона", side), ("привязка", binding), ("причина", named({k: v for k, v in REASONS.items() if k})), ("остатки", balances)),
        ),
        7: (
            "EVIDENCE",
            record(
                ("op_id", op_id),
                ("сторона", side),
                ("verdict", named(REASONS)),
                ("основание", reference),
                ("height", positive),
            ),
        ),
        8: ("HEIGHT", record(("прежняя", u64), ("новая", positive), ("epoch", u64))),
        9: ("RESULT", record(("op_id", op_id), ("основание", named({1: "набор полон", 2: "отказ отправителя", 3: "отказ получателя", 4: "срок"})), ("height", positive))),
        10: ("APPLY", record(("op_id", op_id), ("сторона", side), ("итог", reference), ("проводка", posting))),
        13: ("PLAN", plan_record),
        14: ("CLOSE", record(("план", reference), ("номер", positive), ("снимок", b32))),
        15: (
            "READY",
            record(("комитет", label), ("epoch", positive), ("номер", positive), ("h", positive), ("блок", b32), ("снимок", b32)),
        ),
        16: (
            "HANDOVER",
            record(("комитет", label), ("план", reference), ("закрытие", reference), ("готовность", reference), ("h", positive), ("снимок", b32)),
        ),
        17: (
            "POINT",
            record(
                ("номер", positive), ("прежняя", b32), ("карта", u64), ("состав", committee),
                ("rules_v", u16_one), ("wire_v", u16_one), ("protection_v", u16_one),
            ),
        ),
        18: ("FREEZE", record(("номер", positive), ("снимок", b32))),
        19: ("CANCEL", record(("номер", positive), ("заморозка", positive))),
        # Из записей переноса набор задевает только MAP (код 20), остальные берёт orvion-x09.17.
        20: ("MAP", record(("номер", positive), ("карта", positive), ("граница", reference), ("G", positive), ("снимок", b32))),
    }
)
role = record(("store_v", version), ("owner", label), ("seq", positive), ("содержание", role_body))

# --- голоса ---
place = (
    ("genesis_id", b32),
    ("chain_id", label),
    ("комитет", label),
    ("epoch", u64),
    ("rules_v", version),
    ("h", positive),
)
VOTE_FIELDS = (("алгоритм", algorithm), *place, ("r", u32_any), ("за", optional(b32)))
PROPOSAL_FIELDS = (("алгоритм", algorithm), *place, ("r", u32_any), ("блок", b32), ("vr", optional(u32_any)))


def message(kinds):
    """Подписанные байты: первый байт — вид, дальше поля этого вида."""
    bodies = {0x80: record(*PROPOSAL_FIELDS), 0x81: record(*VOTE_FIELDS), 0x82: record(*VOTE_FIELDS)}

    def read(r):
        kind = r.take(1)[0]
        if kind not in kinds:
            raise Refusal("код")
        return {"вид": Named(kind, KIND_NAMES[kind]), **bodies[kind].read(r)}

    return T(read, lambda v: bytes([v["вид"]]) + bodies[v["вид"]].write(v))


vote_message = message((0x81, 0x82))
proposal_message = message((0x80,))
any_message = message((0x80, 0x81, 0x82))
vote = record(("сообщение", vote_message), ("номер", validator), ("подпись", b3309))
proposal = record(("сообщение", proposal_message), ("номер", validator), ("подпись", b3309))
signature_set = record(
    ("версия", version),
    ("вид", named({k: KIND_NAMES[k] for k in (0x81, 0x82)})),
    ("алгоритм", algorithm),
    *place,
    ("r", u32_any),
    ("блок", b32),
    ("подписи", many(record(("номер", validator), ("подпись", b3309)), 1, 100, increasing)),
)


def of_kind(kind):
    def read(r):
        value = signature_set.read(r)
        if value["вид"] != kind:
            raise Refusal("связь")
        return value

    return T(read, signature_set.write)


height_cert = of_kind(0x82)
polka = of_kind(0x81)
round_cert = record(
    ("версия", version),
    ("тип", named({1: "пропуск", 2: "голоса"})),
    ("алгоритм", algorithm),
    *place,
    ("r", u32_any),
    (
        "подписи",
        many(
            record(("номер", validator), ("вид", named({k: KIND_NAMES[k] for k in (0x81, 0x82)})), ("за", optional(b32)), ("подпись", b3309)),
            1,
            100,
            increasing,
        ),
    ),
    linked=lambda v: v["тип"] != 2 or all(s["вид"] == 0x82 for s in v["подписи"]),
)

# --- блок ---
header = record(
    ("версия", version),
    *place,
    ("прежний", b32),
    ("время", moment),
    ("корень", b32),
    ("хеш журнала", b32),
    ("записей", number(4, 1, 65535)),
    ("хеш тела", b32),
)
source = record(("заголовок", header), ("сертификат", height_cert))
record_path = record(
    ("прежний хеш журнала", b32),
    ("место", number(4, 0, 65534)),
    ("соседи", many(b32, 0, 16)),
    ("запись", role),
)
block_input = variant(
    {
        1: (
            "подача",
            record(("запрос", request_key), ("намерение", intent), ("разрешение", permission), ("обращение", permission)),
        ),
        2: ("статус", record(*asked, ("expiry", positive), ("обращение", permission))),
        3: ("подтверждение", record(("источник", number(4, 0, 65534)), ("путь", record_path))),
        16: (
            "готовность",
            record(
                ("комитет", label), ("epoch", positive), ("номер", positive), ("h", positive), ("блок", b32), ("снимок", b32),
                ("алгоритм", algorithm),
                ("подписи", many(record(("номер", validator), ("подпись", b3309)), 1, 100, increasing)),
            ),
        ),
    }
)
body = record(
    ("версия", version),
    ("источники", many(source, 0, 65535)),
    ("входы", many(block_input, 0, 65535)),
    ("записи", many(role, 1, 65535)),
)


def sized(t):
    def read(r):
        start = r.pos
        value = t.read(r)
        if r.pos - start > BLOCK_LIMIT:
            raise Refusal("предел")
        return value

    return T(read, t.write)


block = sized(record(("заголовок", header), ("тело", body)))
confirmation = record(("версия", version), ("источник", source), ("путь", record_path))

# --- корень ---
root_key = variant(
    {
        1: ("остаток", record(("позиция", position), ("имя", named(dict(enumerate(("free", "reserved", "order_reserved", "pledged", "accrued_fee"), 1)))))),
        2: ("сжигание", record()),
        3: ("израсходован", record(("позиция", position), ("replay_key", b16))),
        16: ("комитет", record(("комитет", label))),
        17: ("план", record(("комитет", label))),
        18: ("реестр", record()),
        19: ("карта", record()),
    }
)
row = record(
    ("начало", position33),
    ("конец", position33),
    ("корень", b32),
    linked=lambda v: bytes.fromhex(v["начало"]) < bytes.fromhex(v["конец"]),
)


def rows_ordered(rows):
    return all(bytes.fromhex(a["конец"]) <= bytes.fromhex(b["начало"]) for a, b in zip(rows, rows[1:]))


roots = record(("строки", many(row, 0, 1024, rows_ordered)), ("служебное дерево", b32))
VALUES = {
    "остаток": u64,
    "сжигание": u64,
    "израсходован": op_id,
    "комитет": record(
        ("epoch", u64), ("состав", committee), ("начало", b32), ("время", moment), ("первая", positive),
        ("снимок", optional(record(("h", positive), ("хеш", b32)))),
    ),
    "план": record(
        ("вид", named(PLAN_KINDS)), ("номер", positive),
        ("состояние", named({1: "план", 2: "готовность", 3: "передан", 4: "отменён"})), ("высота", positive),
    ),
    "реестр": record(("точка", u64), ("высота", u64), ("rules_v", u16_one), ("заморозка", optional(positive))),
    "карта": record(("номер", u64), ("строки", shard_map)),
}


def read_key_proof(r):
    value = record(("версия", version), ("ключ", root_key), ("корни", roots), ("соседи", many(b32, 0, 256))).read(r)
    kind = value["ключ"][0]
    value["конец"] = variant(
        {
            1: ("значение", VALUES[kind]),
            2: ("пусто", record()),
            3: ("чужой лист", record(("путь", b32), ("хеш значения", b32))),
        }
    ).read(r)
    return value


def write_key_proof(v):
    head = version.write(v["версия"]) + root_key.write(v["ключ"]) + roots.write(v["корни"])
    head += many(b32, 0, 256).write(v["соседи"])
    name, end = v["конец"]
    if name == "значение":
        return head + b"\1" + VALUES[v["ключ"][0]].write(end)
    if name == "пусто":
        return head + b"\2"
    return head + b"\3" + bytes.fromhex(end["путь"] + end["хеш значения"])


key_proof = T(read_key_proof, write_key_proof)

# --- журнал ---
readiness_message = record(
    ("вид", named({0x83: KIND_NAMES[0x83]})),
    ("алгоритм", algorithm),
    *place,
    ("план", positive),
    ("блок", b32),
    ("снимок", b32),
)
readiness = record(("сообщение", readiness_message), ("подпись", b3309))
lock = record(("r", u32_any), ("блок", b32))


def signed_link(v):
    m = v["сообщение"]
    if m["вид"] == 0x82 and m["за"] is not None and v["блокировка"] != {"r": m["r"], "блок": m["за"]}:
        return False
    return all(v[k] is None or v[k]["r"] <= m["r"] for k in ("блокировка", "возможное решение"))


signed = record(
    ("сообщение", any_message),
    ("подпись", b3309),
    ("блокировка", optional(lock)),
    ("возможное решение", optional(lock)),
    linked=signed_link,
)


def header_id(h):
    return H(0x30, header.write(h))


def conflict_link(v):
    a, b = v["первый"]["заголовок"], v["второй"]["заголовок"]
    return a["комитет"] == b["комитет"] and a["h"] == b["h"] and header_id(a) < header_id(b)


stop = variant(
    {
        1: (
            "чужая подпись",
            record(
                (
                    "свидетельство",
                    variant({1: ("голос", vote), 2: ("предложение", proposal), 3: ("готовность", readiness)}),
                )
            ),
        ),
        2: ("противоречие", record(("первый", source), ("второй", source), linked=conflict_link)),
        3: ("неверный блок", record(("блок", block), ("сертификат", height_cert))),
        4: ("вторая подпись", record(("сообщение", any_message))),
        5: ("вторая готовность", record(("сообщение", readiness_message))),
        6: ("повтор не сошёлся", record(("h", positive), ("r", u32_any))),
    }
)
summary = record(("genesis_id", b32), ("chain_id", label), ("комитет", label), ("ключ", b1952), ("первая", positive))
height_round = (("h", positive), ("r", u32_any))
accepted = record(("блок", block), ("сертификат", height_cert))
VOTE_LOG = {
    16: ("подпись", signed),
    17: ("готовность", readiness),
    18: ("остановка", stop),
    19: ("выход", record(("остановка", b32), ("основание", named({1: "восстановление подтверждено", 2: "блок верен"})))),
    20: ("сводка", summary),
    21: ("тело блока", block),
    22: ("кворум предголосов", polka),
    23: ("сертификат раунда", round_cert),
    24: ("принятый блок", accepted),
    32: ("вход «голос»", vote),
    33: ("вход «предложение»", proposal),
    34: ("вход «кворум»", polka),
    35: ("вход «таймер»", record(*height_round, ("таймер", named({1: "предложение", 2: "предголоса", 3: "голоса"})))),
    36: ("вход «отказ»", record(*height_round, ("вид", named({k: KIND_NAMES[k] for k in (0x80, 0x81, 0x82)})))),
    37: (
        "вход «значение»",
        record(*height_round, ("vr", optional(u32_any)), ("ведущий", validator), ("блок", b32), ("ответ", named({1: "верен", 2: "неверен"}))),
    ),
}
NODE_LOG = {
    1: ("блок", accepted),
    2: ("снимок", record(("версия", version), ("h", positive), ("хеш снимка", b32), ("корень", b32))),
}


def frame(kinds):
    def read(r):
        length = int.from_bytes(r.take(4), "big")
        if not 1 <= length <= 2_097_152:
            raise Refusal("предел")
        n = r.inside(positive, "номер")
        kind = r.inside(number(1, 0, 255), "вид")
        if kind not in kinds:
            raise Refusal("код")
        log, r.log = r.log, None
        start = r.pos
        data = r.take(length)
        r.log = log
        inner = Reader(data, log, (*r.path, "данные", kinds[kind][0]), r.base + start)
        value = kinds[kind][1].read(inner)
        if inner.pos != len(data):
            raise Refusal("лишнее")
        return {"номер": n, "вид": Named(kind, kinds[kind][0]), "данные": value, "хеш": r.inside(b32, "хеш")}

    def write(v):
        data = kinds[v["вид"]][1].write(v["данные"])
        head = len(data).to_bytes(4, "big") + positive.write(v["номер"]) + bytes([v["вид"]])
        return head + data + bytes.fromhex(v["хеш"])

    return T(read, write)


boundary = record(
    ("версия", version),
    ("номер журнала", b32),
    ("группа", u64),
    ("последняя запись", u64),
    ("хеш последней записи", b32),
    ("файл конца", positive),
    ("место конца", number(8, 0, 67_108_864)),
    ("первый нужный файл", positive),
    ("хеш перед ним", b32),
    ("хеш границы", b32),
)

KINDS = {
    "намерение": intent,
    "op_id": op_id,
    "request_id": request_id,
    "ключ запроса": request_key,
    "привязка": binding,
    "разрешение": permission,
    "запись роли": role,
    "тело блока": body,
    "заголовок блока": header,
    "предложение": proposal,
    "голос": vote,
    "набор подписей": signature_set,
    "сертификат раунда": round_cert,
    "подтверждение по X": confirmation,
    "ключ корня": root_key,
    "доказательство ключа": key_proof,
    "корни комитета": roots,
    "запись журнала узла": frame(NODE_LOG),
    "граница": boundary,
    "запись журнала": frame(VOTE_LOG),
}


# --- проверки ---
def ctx(purpose, alg=1):
    return b"ORVION" + bytes([purpose, alg])


SPKI = bytes.fromhex("308207b2300b0609608648016503040312038207a100")


def verify(key, signed_bytes, context, signature):
    with tempfile.TemporaryDirectory() as d:
        d = Path(d)
        (d / "k").write_bytes(SPKI + key)
        (d / "m").write_bytes(signed_bytes)
        (d / "s").write_bytes(signature)
        run = subprocess.run(
            ["openssl", "pkeyutl", "-verify", "-pubin", "-keyform", "DER", "-inkey", d / "k", "-rawin", "-in", d / "m",
             "-sigfile", d / "s", "-pkeyopt", "hexcontext-string:" + context.hex()],
            capture_output=True,
        )
        if run.returncode not in (0, 1):
            raise RuntimeError(run.stderr.decode())
        return run.returncode == 0


def set_message(cert):
    fields = {k: cert[k] for k, _ in VOTE_FIELDS if k != "за"}
    return vote_message.write({"вид": cert["вид"], **fields, "за": cert["блок"]})


def quorum(cert, validators):
    signed_bytes, context = set_message(cert), ctx(cert["вид"], cert["алгоритм"])
    weight = 0
    for s in cert["подписи"]:
        if s["номер"] >= len(validators):
            return False
        member = validators[s["номер"]]
        if not verify(bytes.fromhex(member["key"]), signed_bytes, context, bytes.fromhex(s["подпись"])):
            return False
        weight += member["weight"]
    return 3 * weight > 2 * sum(v["weight"] for v in validators)


def tree_root(leaves):
    if len(leaves) == 1:
        return leaves[0]
    k = 1
    while k * 2 < len(leaves):
        k *= 2
    return H(0x21, tree_root(leaves[:k]) + tree_root(leaves[k:]))


def path_root(leaf, index, size, neighbours):
    """RFC 9162: соседи от корня к листу; None, если их не столько, сколько нужно."""
    if size == 1:
        return None if neighbours else leaf
    if not neighbours:
        return None
    k = 1
    while k * 2 < size:
        k *= 2
    top, rest = neighbours[0], neighbours[1:]
    if index < k:
        low = path_root(leaf, index, k, rest)
        return None if low is None else H(0x21, low + top)
    low = path_root(leaf, index - k, size - k, rest)
    return None if low is None else H(0x21, top + low)


def check_path(q):
    value = decode(confirmation, bytes.fromhex(q["hex"]))
    head, cert = value["источник"]["заголовок"], value["источник"]["сертификат"]
    path = value["путь"]
    if head["genesis_id"] != q["genesis_id"] or head["chain_id"] != q["chain_id"]:
        return 1
    if cert["блок"] != header_id(head).hex() or any(cert[k] != head[k] for k, _ in place):
        return 2
    # Без состава (null) шаг 3 не проверяют: так устроены опубликованные проверки «путь».
    if q["validators"] is not None and not quorum(cert, q["validators"]):
        return 3
    if path["место"] >= head["записей"]:
        return 4
    leaf = H(0x20, role.write(path["запись"]))
    top = path_root(leaf, path["место"], head["записей"], [bytes.fromhex(n) for n in path["соседи"]])
    if top is None:
        return 5
    log = H(0x22, bytes.fromhex(path["прежний хеш журнала"]) + head["записей"].to_bytes(4, "big") + top)
    if log.hex() != head["хеш журнала"]:
        return 6
    entry = path["запись"]
    if entry["owner"] != head["комитет"] or entry["owner"] != q["committee"]:
        return 7
    kind, content = entry["содержание"]
    if q.get("record_kind") is not None and kind != q["record_kind"]:
        return 7
    if q.get("op_id") is not None:
        found = content.get("op_id") or content.get("привязка", {}).get("op_id")
        if found is None or op_id.write(found).hex() != q["op_id"]:
            return 7
    return 0


def check_key(q):
    proof = decode(key_proof, bytes.fromhex(q["hex"]))
    wanted = bytes.fromhex(q["key"])
    kind, fields = decode(root_key, wanted)
    path = H(0x10, wanted)
    bits = int.from_bytes(path, "big")
    bit = lambda value, i: (value >> (255 - i)) & 1
    rows = proof["корни"]["строки"]
    if kind in ("сжигание", "комитет", "план", "реестр", "карта"):
        expected = proof["корни"]["служебное дерево"]
    else:
        at = position.write(fields["позиция"])
        expected = next(
            (r["корень"] for r in rows if bytes.fromhex(r["начало"]) <= at < bytes.fromhex(r["конец"])), None
        )
        if expected is None:
            return 1
    if root_key.write(proof["ключ"]) != wanted:
        return 2
    depth = len(proof["соседи"])
    name, end = proof["конец"]
    if name == "чужой лист":
        other = bytes.fromhex(end["путь"])
        other_bits = int.from_bytes(other, "big")
        if other == path or any(bit(other_bits, i) != bit(bits, i) for i in range(depth)):
            return 2
        node = H(0x12, other + bytes.fromhex(end["хеш значения"]))
    elif name == "пусто":
        node = bytes(32)
    else:
        node = H(0x12, path + H(0x11, VALUES[kind].write(end)))
    for i in reversed(range(depth)):
        near = bytes.fromhex(proof["соседи"][i])
        node = H(0x13, near + node if bit(bits, i) else node + near)
    if node.hex() != expected or H(0x14, roots.write(proof["корни"])).hex() != q["committee_root"]:
        return 4
    return 0


def check_two_votes(q):
    votes = [decode(vote, bytes.fromhex(q[k])) for k in ("hex_a", "hex_b")]
    for v in votes:
        m, n = v["сообщение"], v["номер"]
        if n >= len(q["validators"]) or not verify(
            bytes.fromhex(q["validators"][n]["key"]), vote_message.write(m), ctx(m["вид"], m["алгоритм"]),
            bytes.fromhex(v["подпись"]),
        ):
            return "нет нарушения"
    a, b = votes
    same = a["номер"] == b["номер"] and all(
        a["сообщение"][k] == b["сообщение"][k] for k in ("вид", "r", *[name for name, _ in place])
    )
    return "нарушение" if same and a["сообщение"] != b["сообщение"] else "нет нарушения"


class Lost(Exception):
    pass


def check_journal(q):
    number_of_journal = q["journal_id"]
    length = q.get("part_length", PART)
    parts = {int(n): bytes.fromhex(h).ljust(length, b"\0")[:length] for n, h in q["parts"].items()}
    copies = []
    for name in ("boundary_a", "boundary_b"):
        raw = bytes.fromhex(q.get(name) or "")
        try:
            value = decode(boundary, raw)
        except Refusal:
            copies.append(None)
            continue
        copies.append(value if H(0x41, raw[:-32]).hex() == value["хеш границы"] else None)
    a, b = copies
    if any(c and c["номер журнала"] != number_of_journal for c in copies) or not (a or b):
        raise Lost
    if a and b:
        if a["группа"] == b["группа"] and a != b:
            raise Lost
        if a["группа"] not in (b["группа"], b["группа"] + 1):
            raise Lost
    mark = a or b
    kinds = {**NODE_LOG, **VOTE_LOG}
    # Виды одного журнала: голосов, если он начинается со сводки, иначе комитета.
    allowed = None
    previous = bytes.fromhex(mark["хеш перед ним"])
    first, last_part, end = mark["первый нужный файл"], mark["файл конца"], mark["место конца"]
    expected = 1 if first == 1 else None
    last = 0
    if first == 1 and previous.hex() != number_of_journal:
        raise Lost
    if first > last_part:
        raise Lost
    for part in range(first, last_part + 1):
        data = parts.get(part)
        if data is None or len(data) != PART:
            raise Lost
        limit = end if part == last_part else PART
        if limit > PART:
            raise Lost
        pos = 0
        while pos < limit:
            block_end = (pos // 4096 + 1) * 4096
            if block_end - pos < 4 or data[pos : pos + 4] == bytes(4):
                if any(data[pos:block_end]):
                    raise Lost
                pos = block_end
                continue
            size = int.from_bytes(data[pos : pos + 4], "big")
            stop_at = pos + 4 + 8 + 1 + size + 32
            if stop_at > limit:
                raise Lost
            try:
                entry = frame(kinds).read(Reader(data[pos:stop_at]))
            except Refusal:
                raise Lost from None
            if allowed is None:
                allowed = VOTE_LOG if entry["вид"] == 20 else NODE_LOG
            if entry["вид"] not in allowed or (expected is not None and entry["номер"] != expected):
                raise Lost
            digest = H(0x40, previous + data[pos + 4 : stop_at - 32])
            if digest.hex() != entry["хеш"]:
                raise Lost
            previous, last, expected, pos = digest, entry["номер"], entry["номер"] + 1, stop_at
        if part == last_part:
            # Конец последней принятой записи обязан совпасть с местом конца.
            if pos != end or any(data[end : -(-end // 4096) * 4096]):
                raise Lost
    if last != mark["последняя запись"] or previous.hex() != mark["хеш последней записи"]:
        raise Lost
    return last


def check_signature(q):
    if q["of"] == "голос":
        any_vote = record(("сообщение", any_message), ("номер", validator), ("подпись", b3309))
        value = decode(any_vote, bytes.fromhex(q["vote"]))
        m = value["сообщение"]
        signed_bytes, context = any_message.write(m), ctx(m["вид"], m["алгоритм"])
        key, signature = bytes.fromhex(q["key"]), bytes.fromhex(value["подпись"])
    else:
        allowed = decode(permission, bytes.fromhex(q["permission"]))
        genesis = bytes.fromhex(q["genesis_id"])
        if q["of"] == "действие":
            raw = bytes.fromhex(q["intent"])
            owner = decode(intent, raw)["source"]
            purpose, data = 0x84, raw
        else:
            raw, x = bytes.fromhex(q["request_key"]), bytes.fromhex(q["op_id"])
            owner = decode(request_key, raw)["authority"]
            decode(op_id, x)
            if not 1 <= q["expiry"] <= MAX:
                raise Refusal("предел")
            purpose, data = 0x85, raw + x + positive.write(q["expiry"])
        signed_bytes = bytes([purpose, allowed["алгоритм"]]) + genesis + data
        context = ctx(purpose, allowed["алгоритм"])
        key, signature = bytes.fromhex(allowed["ключ"]), bytes.fromhex(allowed["подпись"])
        # format.md#operation: сначала право ключа, потом подпись.
        if H(0x02, bytes([allowed["алгоритм"]]) + key).hex() != owner:
            return {"signed": signed_bytes.hex(), "ctx": context.hex(), "valid": False}
    return {"signed": signed_bytes.hex(), "ctx": context.hex(), "valid": verify(key, signed_bytes, context, signature)}


# Причина остановки в ответе названа полной строкой таблицы, свидетельство — без своей обёртки.
STOP_SHOWN = {
    "чужая подпись": ("чужая подпись нашим ключом", "свидетельство"),
    "противоречие": ("противоречие истории", None),
    "неверный блок": ("решён неверный блок", None),
    "вторая подпись": ("просят вторую подпись", "сообщение"),
    "вторая готовность": ("просят вторую готовность", "сообщение"),
    "повтор не сошёлся": ("повтор не сошёлся", None),
}


def shown(value):
    """Форма ответа: коды именем, ключи и подписи длиной и SHA-256."""
    if isinstance(value, Named):
        return value.name
    if isinstance(value, list) and len(value) == 2 and isinstance(value[0], str) and value[0] in STOP_SHOWN:
        name, inner = STOP_SHOWN[value[0]]
        return [name, shown(value[1][inner] if inner else value[1])]
    if isinstance(value, dict):
        return {k: shown(v) for k, v in value.items()}
    if isinstance(value, list):
        return [shown(v) for v in value]
    if isinstance(value, str) and len(value) in (2 * 1952, 2 * 3309):
        raw = bytes.fromhex(value)
        return f"{len(raw)} байт, SHA-256 {hashlib.sha256(raw).hexdigest()}"
    return value


def answer(q):
    try:
        task = q["task"]
        if task == "read":
            t = KINDS[q["kind"]]
            raw = bytes.fromhex(q["hex"])
            value = decode(t, raw)
            assert t.write(value) == raw, "запись прочитанного не равна входу"
            return {"id": q["id"], "fields": shown(value)}
        if task == "proof-path":
            return {"id": q["id"], "step": check_path(q)}
        if task == "proof-key":
            return {"id": q["id"], "step": check_key(q)}
        if task == "certificate":
            cert = decode(signature_set, bytes.fromhex(q["hex"]))
            return {"id": q["id"], "step": 0 if quorum(cert, q["validators"]) else 3}
        if task == "two-votes":
            return {"id": q["id"], "result": check_two_votes(q)}
        if task == "journal":
            try:
                return {"id": q["id"], "result": "принят", "last": check_journal(q)}
            except Lost:
                return {"id": q["id"], "result": "журнал утрачен"}
        if task == "signature":
            return {"id": q["id"], **check_signature(q)}
        raise ValueError("неизвестное задание " + task)
    except Refusal as refusal:
        return {"id": q["id"], "refusal": str(refusal)}


def main(source_path, target_path):
    with open(source_path, encoding="utf-8") as lines, open(target_path, "w", encoding="utf-8") as out:
        for line in lines:
            if line.strip():
                out.write(json.dumps(answer(json.loads(line)), ensure_ascii=False, sort_keys=True) + "\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
