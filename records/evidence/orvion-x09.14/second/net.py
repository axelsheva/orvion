"""Вторая программа ДП-07 для сообщений сети, genesis и подписанных байтов по docs/d2/format-net.md.

Запуск: python3 -B net.py ВХОД.jsonl ВЫХОД.jsonl (задания — protocol.md). Ядро берёт из second.py рядом.
"""

import hashlib
import json
import sys

import second as s
from second import (
    MAX, Named, Refusal, Reader, T, b16, b32, b1952, b3309, code, confirmation, decode, fixed, label, many, moment,
    named, number, optional, position, position33, positive, record, u32_any, u64, variant,
)

BIG = 16_777_216
CLASS_LIMITS = {0: 65_536, 1: 1_048_576, 2: 1_048_576, 3: 262_144, 4: 1_048_576, 5: 1_048_576, 6: 65_536}
CHUNK = 16_376


def summary(raw):
    return f"{len(raw)} байт, SHA-256 {hashlib.sha256(raw).hexdigest()}"


def strictly(keys):
    return all(a < b for a, b in zip(keys, keys[1:]))


# --- поток кусков ---
def read_stream(data):
    r, open_messages, done = Reader(data), {}, []
    while r.pos < len(data):
        klass = r.take(1)[0]
        if klass not in CLASS_LIMITS:
            raise Refusal("код")
        place = r.take(1)[0]
        if place not in (1, 2):
            raise Refusal("код")
        if (place == 1) == (klass in open_messages):
            raise Refusal("порядок")
        if place == 1:
            total = int.from_bytes(r.take(4), "big")
            if not 1 <= total <= CLASS_LIMITS[klass]:
                raise Refusal("предел")
            open_messages[klass] = (total, bytearray())
        total, got = open_messages[klass]
        length = int.from_bytes(r.take(2), "big")
        if not 1 <= length <= CHUNK:
            raise Refusal("предел")
        if length != min(CHUNK, total - len(got)):
            raise Refusal("связь")
        got += r.take(length)
        if len(got) == total:
            done.append({"класс": klass, "сообщение": summary(bytes(got))})
            del open_messages[klass]
    if open_messages:
        raise Refusal("обрыв")
    return done


def write_stream(messages):
    """messages: [(класс, байты)] подряд, без чередования."""
    out = b""
    for klass, body in messages:
        for at in range(0, len(body), CHUNK):
            part = body[at : at + CHUNK]
            head = bytes([klass, 1 if at == 0 else 2]) + (len(body).to_bytes(4, "big") if at == 0 else b"")
            out += head + len(part).to_bytes(2, "big") + part
    return out


# --- класс 0 ---
def u16_any():
    return number(2, 0, 65535)


pair = record(("wire_v", u16_any()), ("protection_v", u16_any()))
pairs = many(pair, 1, 64, lambda items: strictly([(p["wire_v"], p["protection_v"]) for p in items]))


def fixed_list(inner, count):
    return T(
        lambda r: [inner.read(r) for _ in range(count)],
        lambda v: b"".join(inner.write(x) for x in v),
    )


hello = record(
    ("вид", named({1: "приветствие"})), ("genesis_id", b32), ("chain_id", label), ("пары", pairs),
    ("пределы", fixed_list(number(4, 1, 2**32 - 1), 6)),
)
pair_confirmation = record(("вид", named({2: "подтверждение"})), ("выбрана", pair), ("свои", pairs), ("чужие", pairs))

# --- состав и genesis ---
committee = s.committee
genesis_committee = record(("комитет", label), ("состав", committee))
share = record(("право", b32), ("сумма", positive))
plan_row = record(("вид", named(s.PLAN_KINDS)), ("комитет", label), ("номер", positive), ("состав", committee))


def label_bytes(name):
    return bytes([len(name)]) + name.encode()


def plan_key(p):
    return bytes([p["вид"]]) + label_bytes(p["комитет"]) + p["номер"].to_bytes(8, "big")


def summed(shares):
    """В остатках genesis — порядок, затем сумма, до следующего поля (format-net.md#refusals)."""

    def read(r):
        items = shares.read(r)
        if sum(x["сумма"] for x in items) > MAX:
            raise Refusal("предел")
        return items

    return T(read, shares.write)


genesis_record = record(
    ("версия", number(2, 1, 1, "версия")),
    ("chain_id", label),
    ("время", moment),
    ("rules_v", number(2, 1, 1, "версия")),
    ("реестр", label),
    ("комитеты", many(genesis_committee, 2, 64, lambda c: strictly([label_bytes(x["комитет"]) for x in c]))),
    ("карта", s.shard_map),
    ("остатки", summed(many(share, 0, 65535, lambda items: strictly([x["право"] for x in items])))),
    ("планы", many(plan_row, 0, 1024, lambda p: strictly([plan_key(x) for x in p]))),
)


def read_genesis(r):
    start = r.pos
    value = genesis_record.read(r)
    names = [c["комитет"] for c in value["комитеты"]]
    registry = value["реестр"]
    moved = [p["комитет"] for p in value["планы"] if p["вид"] == 2]
    bad = (
        registry not in names
        or any(row["комитет"] not in names or row["комитет"] == registry for row in value["карта"])
        or any(m in names for m in moved)
        or len(set(moved)) != len(moved)
        or any(p["вид"] == 1 and p["комитет"] not in names and p["комитет"] not in moved for p in value["планы"])
    )
    if bad:
        raise Refusal("связь")
    return value


genesis = T(read_genesis, genesis_record.write)


def read_genesis_file(data):
    if len(data) > BIG:
        raise Refusal("предел")
    return decode(genesis, data)


# --- подписанные байты ---
def u16_port():
    return number(2, 1, 65535)


address = variant(
    {
        1: ("IPv4", record(("ip", fixed(4)), ("порт", u16_port()))),
        2: ("IPv6", record(("ip", b16), ("порт", u16_port()))),
        3: ("ретранслятор", record(("узел", b32))),
    }
)
address_bytes = record(
    ("вид", named({0x86: "адрес"})), ("алгоритм", s.algorithm), ("genesis_id", b32), ("ключ", b1952),
    ("адреса", many(address, 1, 8, lambda a: len({address.write(x) for x in a}) == len(a))),
    ("номер", positive), ("срок", moment),
)
question = variant(
    {1: ("последняя точка", record()), 2: ("точка", record(("номер", u64))), 3: ("время", record()), 4: ("сеть стоит", record())}
)
source_answer = variant(
    {
        1: ("точка", record(("номер", u64), ("блок", b32))),
        2: ("сеть стоит", record(("номер", u64), ("блок", b32), ("время", moment))),
        3: ("время", record(("время", moment))),
        4: ("нет такой точки", record(("последняя", u64))),
    }
)
source_bytes = record(
    ("вид", named({0x87: "источник"})), ("алгоритм", s.algorithm), ("genesis_id", b32), ("число", b32),
    ("вопрос", question), ("ответ", source_answer),
)
slice_kind = variant({1: ("новый", record()), 2: ("одна сторона", record())})
read_bytes = record(
    ("вид", named({0x88: "чтение"})), ("алгоритм", s.algorithm), ("genesis_id", b32), ("кому", b32),
    ("позиция", position), ("срез", slice_kind),
)
readiness_bytes = s.readiness_message
SIGNED = {"готовность": (readiness_bytes, 0x83), "адрес": (address_bytes, 0x86), "источник": (source_bytes, 0x87), "чтение": (read_bytes, 0x88)}


# --- тела конверта ---
def of_record(*kinds):
    """Подтверждение по X с записью названного вида; вид сверяют после прочтения целиком."""

    def read(r):
        value = confirmation.read(r)
        if value["путь"]["запись"]["содержание"][0] not in kinds:
            raise Refusal("связь")
        return value

    return T(read, confirmation.write)


source = s.source
block = s.block


def x_of(conf):
    content = conf["путь"]["запись"]["содержание"][1]
    return content.get("op_id") or content["привязка"]["op_id"]


settle = record(
    ("карта", u64), ("итог", of_record("RESULT")), ("привязка", of_record("BIND")),
    linked=lambda v: x_of(v["итог"]) == x_of(v["привязка"]),
)


def read_key_proof_map(r):
    value = s.key_proof.read(r)
    if value["ключ"][0] != "карта" or value["конец"][0] != "значение":
        raise Refusal("связь")
    return value


def violation(body_type):
    def linked(v):
        a, b = v["первое"]["сообщение"], v["второе"]["сообщение"]
        same = all(a[k] == b[k] for k in ("вид", "r", *[name for name, _ in s.place])) and v["первое"]["номер"] == v["второе"]["номер"]
        return same and s.any_message.write(a) < s.any_message.write(b)

    return record(("первое", body_type), ("второе", body_type), linked=linked)


balance = record(
    ("соседи", many(b32, 0, 256)),
    ("конец", variant({1: ("значение", u64), 2: ("пусто", record()), 3: ("чужой лист", record(("путь", b32), ("хеш значения", b32)))})),
)


def code_body(names):
    return record(("код", named(names)))


class Data(str):
    """Байты без пределов ключа или подписи: в ответе всегда длиной и SHA-256."""


def data_type():
    def read(r):
        n = int.from_bytes(r.take(4), "big")
        if not n:
            raise Refusal("предел")
        return Data(r.take(n).hex())

    return T(read, lambda v: len(bytes.fromhex(v)).to_bytes(4, "big") + bytes.fromhex(v))


readiness_signed = record(("сообщение", readiness_bytes), ("номер", s.validator), ("подпись", b3309))
evidence = record(("карта", u64), ("подтверждение", of_record("PREPARE", "REFUSE")))
committee_h = record(("комитет", label), ("h", positive))
# код: (имя, допустимые классы, ответ на: "нет" | "да" | "можно", тело)
METHODS = {
    1: ("перегрузка", (2, 3, 4, 5), "да", record()),
    10: ("предложение", (1,), "нет", record(("предложение", s.proposal), ("блок", block))),
    11: ("голос", (1,), "нет", s.vote),
    12: ("кворум предголосов", (1,), "можно", s.polka),
    13: ("сертификат раунда", (1,), "нет", s.round_cert),
    14: ("сертификат высоты", (1,), "нет", s.height_cert),
    15: (
        "запрос недостающего", (1,), "нет",
        record(
            ("комитет", label), ("epoch", u64), ("h", positive), ("r", u32_any),
            ("что", variant({1: ("тело", record(("блок", b32))), 2: ("предголоса", record())})),
        ),
    ),
    16: ("тело блока", (1,), "да", record(("блок", block))),
    17: ("готовность", (1,), "нет", readiness_signed),
    18: ("нарушение", (1,), "нет", variant({1: ("предложения", violation(s.proposal)), 2: ("голоса", violation(s.vote))})),
    30: ("подготовка", (2,), "нет", record(("карта", u64), ("подтверждение", of_record("BIND")))),
    31: ("свидетельство", (2,), "можно", evidence),
    32: ("запрос итога", (2,), "нет", evidence),
    33: ("итог", (2,), "можно", settle),
    34: ("применение", (2,), "можно", record(("карта", u64), ("подтверждение", of_record("APPLY")))),
    35: ("PENDING", (2, 3), "да", variant({1: ("X", record(("op_id", s.op_id))), 2: ("срез", record())})),
    36: ("STALE_MAP", (2, 3), "да", record(("источник", source), ("доказательство", T(read_key_proof_map, s.key_proof.write)))),
    50: (
        "подача", (3,), "нет",
        record(
            ("карта", u64), ("запрос", s.request_key), ("намерение", s.intent), ("разрешение", s.permission),
            ("обращение", s.permission),
        ),
    ),
    51: (
        "статус", (3,), "нет",
        record(("карта", u64), ("запрос", s.request_key), ("op_id", s.op_id), ("expiry", positive), ("обращение", s.permission)),
    ),
    52: ("чтение среза", (3,), "нет", record(("карта", u64), ("чтение", read_bytes), ("разрешение", s.permission))),
    53: ("ответ записью", (3,), "да", of_record("BIND", "LINK", "DENY", "READ")),
    54: (
        "срез", (3,), "да",
        record(("источник", source), ("позиция", position), ("корни", s.roots), ("остатки", fixed_list(balance, 5))),
    ),
    55: ("отказ", (3,), "да", code_body({1: "IDEMPOTENCY_CONFLICT", 2: "отказ формы", 3: "отказ разрешения"})),
    70: ("запрос истории", (4,), "нет", committee_h),
    71: (
        "история", (4,), "да",
        variant({1: ("блок", record(("блок", block), ("сертификат", s.height_cert))), 2: ("нет", record(("голова", u64)))}),
    ),
    72: ("запрос головы", (4,), "нет", record(("комитет", label))),
    73: (
        "голова", (4,), "да",
        variant({1: ("начало", record()), 2: ("голова", record(("источник", source))), 3: ("не слежу", record())}),
    ),
    74: ("вопрос источнику", (4,), "нет", record(("число", b32), ("вопрос", question))),
    75: ("ответ источника", (4,), "да", record(("сообщение", source_bytes), ("подпись", b3309))),
    76: ("запрос точки назад", (4,), "нет", record(("номер", positive))),
    77: ("точка", (4,), "да", variant({1: ("точка", record(("подтверждение", of_record("POINT")))), 2: ("нет", record())})),
    78: ("запрос ключа", (4,), "нет", record(("комитет", label), ("h", positive), ("ключ", s.root_key))),
    79: (
        "ключ", (4,), "да",
        variant({1: ("ключ", record(("источник", source), ("доказательство", s.key_proof))), 2: ("нет", record(("голова", u64)))}),
    ),
    94: ("пересылаемые данные", (5,), "нет", record(("пересылка", positive), ("данные", data_type()))),
    110: ("запись адреса", (6,), "нет", record(("сообщение", address_bytes), ("подпись", b3309))),
    111: (
        "запрос пересылки", (6,), "нет",
        record(("сторона", named({1: "к узлу", 2: "от узла"})), ("узел", b32), ("пересылка", positive)),
    ),
    112: ("ответ о пересылке", (6,), "да", code_body({1: "согласие", 2: "отказ"})),
}


def move_body(r):
    raise Refusal("тело переноса вне набора")


def move_signed(vote_kind, *extra):
    """Подписанные сообщения переноса 89, 8a, 8b с номером и подписью (format-move.md#messages)."""
    message = record(
        ("вид", named({vote_kind: f"{vote_kind:02x}"})), ("алгоритм", s.algorithm), *s.place[:-1], ("план", positive), *extra,
        ("снимок", b32),
    )
    return record(("сообщение", message), ("номер", s.validator), ("подпись", b3309))


# Методы переноса (format-move.md#methods): 19–21 читают целиком, тела 80–93 берёт orvion-x09.17.
for _code, _klass, _reply, _body in (
    (19, 1, "нет", move_signed(0x89, ("h", positive))),
    (20, 1, "нет", move_signed(0x8A, ("h", positive), ("блок", b32))),
    (21, 1, "нет", move_signed(0x8B)),
    (80, 4, "нет", None), (81, 4, "нет", None), (90, 5, "нет", None), (91, 5, "да", None), (92, 5, "нет", None),
    (93, 5, "да", None),
):
    METHODS[_code] = (f"метод {_code}", (_klass,), _reply, _body or T(move_body, None))


def read_envelope(data, klass, log=None):
    if len(data) > CLASS_LIMITS[klass]:
        raise Refusal("предел")
    r = Reader(data, log)
    r_value = {"wire_v": r.inside(number(2, 1, 1, "версия"), "wire_v"), "chain_id": r.inside(label, "chain_id")}
    method = r.inside(code(*METHODS), "метод")
    name, classes, reply, body = METHODS[method]
    r_value["метод"] = name
    r_value["номер"] = r.inside(positive, "номер")
    r_value["ответ на"] = r.inside(optional(positive), "ответ на")
    if klass not in classes or (reply == "да" and r_value["ответ на"] is None) or (reply == "нет" and r_value["ответ на"] is not None):
        raise Refusal("связь")
    r_value["тело"] = r.inside(body, "тело")
    if r.pos != len(data):
        raise Refusal("лишнее")
    written = write_envelope(r_value["chain_id"], method, r_value["номер"], r_value["ответ на"], r_value["тело"])
    assert written == data, "запись прочитанного не равна входу"
    return r_value


def write_envelope(chain_id, method, num, reply, body_value, wire_v=1):
    body = METHODS[method][3]
    head = wire_v.to_bytes(2, "big") + label.write(chain_id) + bytes([method]) + positive.write(num)
    return head + optional(positive).write(reply) + body.write(body_value)


KINDS = {
    "приветствие": hello,
    "подтверждение пары": pair_confirmation,
    "состав": committee,
    "genesis": genesis,
    "байты готовности": readiness_bytes,
    "байты адреса": address_bytes,
    "байты источника": source_bytes,
    "байты чтения": read_bytes,
}


def shown(value):
    """Форма ответа protocol.md: коды именем, ключи и подписи длиной и SHA-256."""
    if isinstance(value, Named):
        return value.name
    if isinstance(value, Data):
        return summary(bytes.fromhex(value))
    if isinstance(value, dict):
        return {k: shown(v) for k, v in value.items()}
    if isinstance(value, list):
        return [shown(v) for v in value]
    if isinstance(value, str) and len(value) in (2 * 1952, 2 * 3309):
        return summary(bytes.fromhex(value))
    return value


def read_task(q):
    """Возвращает поля ответа; для видов ядра — None (их читает second.py)."""
    kind, raw = q["kind"], bytes.fromhex(q["hex"])
    if kind == "поток кусков":
        return read_stream(raw)
    if kind == "конверт":
        return shown(read_envelope(raw, q["class"]))
    if kind not in KINDS:
        return None
    # Длину сообщения класса 0 сверяют раньше первого поля.
    if kind in ("приветствие", "подтверждение пары") and len(raw) > CLASS_LIMITS[0]:
        raise Refusal("предел")
    value = read_genesis_file(raw) if kind == "genesis" else decode(KINDS[kind], raw)
    assert KINDS[kind].write(value) == raw, "запись прочитанного не равна входу"
    return shown(value)


def signature_task(q):
    if q["of"] == "голос":
        return s.check_signature(q)
    kind, purpose = SIGNED[q["of"]]
    message = bytes.fromhex(q["message"])
    value = decode(kind, message)
    context = s.ctx(purpose, value["алгоритм"])
    valid = s.verify(bytes.fromhex(q["key"]), message, context, bytes.fromhex(q["signature"]))
    return {"signed": message.hex(), "ctx": context.hex(), "valid": valid}


def address_check(q):
    body = decode(record(("сообщение", address_bytes), ("подпись", b3309)), bytes.fromhex(q["hex"]))
    message, signature = body["сообщение"], bytes.fromhex(body["подпись"])
    if message["genesis_id"] != q["genesis_id"]:
        return "чужая сеть"
    signed = address_bytes.write(message)
    ok = s.verify(bytes.fromhex(message["ключ"]), signed, s.ctx(0x86, message["алгоритм"]), signature)
    return "принят" if ok else "подпись неверна"


def answer(q):
    task = q["task"]
    try:
        if task == "read":
            fields = read_task(q)
            return s.answer(q) if fields is None else {"id": q["id"], "fields": fields}
        if task == "genesis-id":
            raw = bytes.fromhex(q["hex"])
            read_genesis_file(raw)
            return {"id": q["id"], "value": s.H(0x01, raw).hex()}
        if task == "node-id":
            raw = bytes.fromhex(q["hex"])
            decode(record(("алгоритм", s.algorithm), ("ключ", b1952)), raw)
            return {"id": q["id"], "value": s.H(0x04, raw).hex()}
        if task == "signature":
            return {"id": q["id"], **signature_task(q)}
        if task == "address-check":
            return {"id": q["id"], "result": address_check(q)}
    except Refusal as refusal:
        return {"id": q["id"], "refusal": str(refusal)}
    return s.answer(q)


def main(source_path, target_path):
    with open(source_path, encoding="utf-8") as lines, open(target_path, "w", encoding="utf-8") as out:
        for line in lines:
            if line.strip():
                out.write(json.dumps(answer(json.loads(line)), ensure_ascii=False, sort_keys=True) + "\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
