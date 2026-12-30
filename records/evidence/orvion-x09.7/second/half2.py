"""Вторая половина набора: байты готовит второй автор, ожидаемые ответы даёт первая сторона.

Запуск: python3 -B half2.py ВЫХОД.jsonl [ЗАДУМАНО.jsonl]
Ключи испытательные, TEST, из открытых затравок; подписи детерминированные, выход повторяется байт в байт.
Второй файл — ответы, задуманные при построении проверок; первой стороне его не дают.
"""

import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path

import second as s


def raw(name, n):
    return hashlib.shake_256(("orvion-x09.7/half2/" + name).encode()).digest(n)


def blob(name, n=32):
    return raw(name, n).hex()


class Key:
    """Испытательный ключ ML-DSA-65, TEST: затравка открыта."""

    def __init__(self, name, folder):
        self.path = folder / f"{name}.pem"
        self.folder = folder
        subprocess.run(
            ["openssl", "genpkey", "-algorithm", "ML-DSA-65", "-pkeyopt", "hexseed:" + blob("key " + name), "-out",
             self.path],
            check=True,
        )
        out = subprocess.run(
            ["openssl", "pkey", "-in", self.path, "-pubout", "-outform", "DER"], check=True, capture_output=True
        )
        self.public = out.stdout[-1952:]

    def sign(self, data, context):
        message, signature = self.folder / "m", self.folder / "s"
        message.write_bytes(data)
        subprocess.run(
            ["openssl", "pkeyutl", "-sign", "-inkey", self.path, "-rawin", "-in", message, "-out", signature,
             "-pkeyopt", "hexcontext-string:" + context.hex(), "-pkeyopt", "deterministic:1"],
            check=True,
        )
        return signature.read_bytes().hex()


folder = tempfile.TemporaryDirectory()
CLIENT = Key("client", Path(folder.name))
VOTERS = [Key(f"e3-v{i}", Path(folder.name)) for i in range(4)]
NEXT = [Key(f"e4-v{i}", Path(folder.name)) for i in range(4)]
ROSTER = [{"key": k.public.hex(), "weight": 1} for k in VOTERS]

GENESIS = blob("genesis")
PLACE = {"genesis_id": GENESIS, "chain_id": "HALF2", "комитет": "QB", "epoch": 3, "rules_v": 1, "h": 41}
right = s.H(0x02, b"\1" + CLIENT.public).hex()
POSITION = {"код": 1, "право": right}
INTENT = {
    "chain_id": "HALF2", "intent_v": 1, "kind": 1, "source": right, "recipient": blob("recipient"), "amount": 37,
    "expiry": 90, "replay_key": blob("replay", 16), "fee_limit": 3, "priority": 1, "mode": 1, "protection_v": 1,
}


def x_of(intent):
    return {"позиция": POSITION, "связь": s.H(0x03, bytes.fromhex(GENESIS) + s.encode(s.intent, intent)).hex()}


X = x_of(INTENT)
REQUEST_ID = {"позиция": POSITION, "случайная часть": blob("request", 16)}
REQUEST_KEY = {"chain_id": "HALF2", "authority": right, "method": 1, "request_id": REQUEST_ID}


def permission(purpose, data):
    signed = bytes([purpose, 1]) + bytes.fromhex(GENESIS) + data
    return {"алгоритм": 1, "ключ": CLIENT.public.hex(), "подпись": CLIENT.sign(signed, s.ctx(purpose))}


ACTION = permission(0x84, s.encode(s.intent, INTENT))
APPEAL = permission(
    0x85, s.encode(s.request_key, REQUEST_KEY) + s.encode(s.op_id, X) + INTENT["expiry"].to_bytes(8, "big")
)
BINDING = {
    "op_id": X, "намерение": INTENT, "rules_v": 1, "epoch": 3, "bound_map": 7, "members": ["QA", "QB"],
    "decider": "QD", "fee": 2, "fee_base": 1,
}
ASKED = {"запрос": REQUEST_KEY, "op_id": X}
OWN = ["своя", {"seq": 12}]
FOREIGN = ["чужая", {"комитет": "QA", "блок": blob("foreign block"), "место": 5}]
BALANCES = dict(free=60, reserved=37, order_reserved=1, pledged=2, accrued_fee=3, pending_credit=4)


def role(seq, name, fields):
    return {"store_v": 1, "owner": "QB", "seq": seq, "содержание": [name, fields]}


POSTINGS = [
    ["списание", {"released": 37, "accrued": 2, "burned": 1}],
    ["зачисление", {"amount": 37}],
    ["возврат", {"amount": 37}],
    ["отмена", {"amount": 37}],
    ["нет", {}],
]
ROLES = [
    role(1, "HEIGHT", {"прежняя": 40, "новая": 41, "epoch": 3}),
    role(2, "BIND", {"запрос": REQUEST_KEY, "привязка": BINDING}),
    role(3, "LINK", {**ASKED, "намерение": INTENT}),
    role(4, "DENY", {**ASKED, "намерение": INTENT, "height": 41, "fee": 1, "ответ": 2}),
    role(5, "READ", {**ASKED, "expiry": 90, "position": 4, "height": 41, "ответ": 4}),
    role(6, "PREPARE", {"сторона": 1, "привязка": BINDING, "сумма": 39}),
    role(7, "REFUSE", {"сторона": 2, "привязка": BINDING, "причина": 3, "остатки": BALANCES}),
    role(8, "EVIDENCE", {"op_id": X, "сторона": 1, "verdict": 0, "основание": FOREIGN, "height": 41}),
    role(9, "RESULT", {"op_id": X, "основание": 1, "height": 41}),
    *[role(10 + i, "APPLY", {"op_id": X, "сторона": 1, "итог": OWN, "проводка": p}) for i, p in enumerate(POSTINGS)],
]


def vote_message(kind, block, r=0, place=PLACE):
    return {"вид": kind, "алгоритм": 1, **place, "r": r, "за": block}


def proposal_message(block, vr, r=1):
    return {"вид": 0x80, "алгоритм": 1, **PLACE, "r": r, "блок": block, "vr": vr}


def signed_vote(number, m, key=None):
    key = key or VOTERS[number]
    data = s.encode(s.any_message, m)
    return {"сообщение": m, "номер": number, "подпись": key.sign(data, s.ctx(m["вид"]))}


def cert(kind, block, signers, place=PLACE, r=0, keys=VOTERS, signed_kind=None, signed_r=None):
    head = {"версия": 1, "вид": kind, "алгоритм": 1, **place, "r": r, "блок": block}
    signed = s.set_message({**head, "вид": signed_kind or kind, "r": r if signed_r is None else signed_r})
    context = s.ctx(signed_kind or kind)
    return {**head, "подписи": [{"номер": n, "подпись": keys[n].sign(signed, context)} for n in signers]}


def make_block(entries, place=PLACE, previous="previous", signers=(0, 1, 2)):
    leaves = [s.H(0x20, s.encode(s.role, e)) for e in entries]
    before = blob(previous + " log")
    log = s.H(0x22, bytes.fromhex(before) + len(entries).to_bytes(4, "big") + s.tree_root(leaves)).hex()
    head = {
        "версия": 1, **place, "прежний": blob(previous), "время": 1_800_000_000_000, "корень": blob("root"),
        "хеш журнала": log, "записей": len(entries), "хеш тела": blob("body hash"),
    }
    certificate = cert(0x82, s.header_id(head).hex(), signers, place=place)
    return head, certificate, before, leaves


def neighbours(leaves, index):
    """Соседи пути от корня к листу."""
    if len(leaves) == 1:
        return []
    k = 1
    while k * 2 < len(leaves):
        k *= 2
    if index < k:
        return [s.tree_root(leaves[k:]).hex(), *neighbours(leaves[:k], index)]
    return [s.tree_root(leaves[:k]).hex(), *neighbours(leaves[k:], index - k)]


HEAD, CERT, BEFORE, LEAVES = make_block(ROLES[:5])
SOURCE = {"заголовок": HEAD, "сертификат": CERT}
PATH = {"прежний хеш журнала": BEFORE, "место": 1, "соседи": neighbours(LEAVES, 1), "запись": ROLES[1]}
CONFIRMATION = {"версия": 1, "источник": SOURCE, "путь": PATH}
INPUTS = [
    ["подача", {"запрос": REQUEST_KEY, "намерение": INTENT, "разрешение": ACTION, "обращение": APPEAL}],
    ["статус", {**ASKED, "expiry": 90, "обращение": APPEAL}],
    ["подтверждение", {"источник": 0, "путь": PATH}],
]
BODY = {"версия": 1, "источники": [SOURCE], "входы": INPUTS, "записи": ROLES[:2]}
SMALL_BODY = {"версия": 1, "источники": [], "входы": [], "записи": ROLES[:1]}
BLOCK = {"заголовок": HEAD, "тело": SMALL_BODY}
BP, BQ = blob("BP"), blob("BQ")
VOTE = signed_vote(1, vote_message(0x82, BP))
PREVOTE = signed_vote(2, vote_message(0x81, BP))
NIL = signed_vote(3, vote_message(0x82, None))
PROPOSAL = signed_vote(0, proposal_message(BP, 0))
POLKA = cert(0x81, BP, (0, 1, 2))
ROUND_SKIP = {
    "версия": 1, "тип": 1, "алгоритм": 1, **PLACE, "r": 2,
    "подписи": [
        {"номер": 0, "вид": 0x81, "за": None, "подпись": VOTERS[0].sign(b"skip 0", s.ctx(0x81))},
        {"номер": 2, "вид": 0x82, "за": BP, "подпись": VOTERS[2].sign(b"skip 2", s.ctx(0x82))},
    ],
}
ROUND_VOTES = {
    "версия": 1, "тип": 2, "алгоритм": 1, **PLACE, "r": 2,
    "подписи": [{"номер": n, "вид": 0x82, "за": BP, "подпись": VOTERS[n].sign(b"votes", s.ctx(0x82))} for n in (1, 3)],
}
READINESS_MESSAGE = {"вид": 0x83, "алгоритм": 1, **PLACE, "план": 4, "блок": BP, "снимок": blob("snapshot")}
READINESS = {
    "сообщение": READINESS_MESSAGE,
    "подпись": VOTERS[0].sign(s.encode(s.readiness_message, READINESS_MESSAGE), s.ctx(0x83)),
}

# --- корень: два диапазона и служебное дерево ---
MIDDLE = "01" + "80" + "00" * 31
LOW, HIGH = "00" * 33, "ff" * 33


def key_bytes(name, fields):
    return s.encode(s.root_key, [name, fields])


def path_of(key):
    return s.H(0x10, key)


def bits(path, i):
    return path[i // 8] >> (7 - i % 8) & 1


def subtree(pairs, depth=0):
    """pairs: список (путь, лист). Определение ADR 0003."""
    if not pairs:
        return bytes(32)
    if len(pairs) == 1:
        return pairs[0][1]
    sides = [[p for p in pairs if bits(p[0], depth) == side] for side in (0, 1)]
    return s.H(0x13, subtree(sides[0], depth + 1) + subtree(sides[1], depth + 1))


def prove(tree, key):
    """Возвращает соседей от корня вниз и то, чем кончается путь ключа."""
    path, depth, near = path_of(key), 0, []
    while len(tree) > 1:
        side = bits(path, depth)
        near.append(subtree([p for p in tree if bits(p[0], depth) != side], depth + 1).hex())
        tree = [p for p in tree if bits(p[0], depth) == side]
        depth += 1
    if not tree:
        return near, ["пусто", {}]
    if tree[0][0] == path:
        return near, "value"
    other = tree[0][0]
    return near, ["чужой лист", {"путь": other.hex(), "хеш значения": tree[0][2].hex()}]


def leaf(key, value_bytes):
    path, value_hash = path_of(key), s.H(0x11, value_bytes)
    return path, s.H(0x12, path + value_hash), value_hash


def holder(i, side):
    """Право в нижней (side 0) или верхней половине позиций."""
    first = bytes([side * 0x80 | raw(f"holder {side} {i}", 1)[0] & 0x7F])
    return (first + raw(f"holder tail {side} {i}", 31)).hex()


def balance_key(who, name=1):
    return "остаток", {"позиция": {"код": 1, "право": who}, "имя": name}


TREES = []
for side in (0, 1):
    TREES.append([leaf(key_bytes(*balance_key(holder(i, side))), (100 + i).to_bytes(8, "big")) for i in range(5)])
SPENT_KEY = ("израсходован", {"позиция": {"код": 1, "право": holder(0, 0)}, "replay_key": blob("spent", 16)})
TREES[0].append(leaf(key_bytes(*SPENT_KEY), s.encode(s.op_id, X)))
SERVICE = [leaf(key_bytes("сжигание", {}), (9).to_bytes(8, "big"))]
ROOTS = {
    "строки": [
        {"начало": LOW, "конец": MIDDLE, "корень": subtree(TREES[0]).hex()},
        {"начало": MIDDLE, "конец": HIGH, "корень": subtree(TREES[1]).hex()},
    ],
    "служебное дерево": subtree(SERVICE).hex(),
}


def proof(key, tree, value):
    near, end = prove(tree, key_bytes(*key))
    if end == "value":
        end = ["значение", value]
    return {"версия": 1, "ключ": list(key), "корни": ROOTS, "соседи": near, "конец": end}


PROOF_VALUE = proof(balance_key(holder(2, 0)), TREES[0], 102)
PROOF_BURNED = proof(("сжигание", {}), SERVICE, 9)
ABSENT = [balance_key(holder(i, 1)) for i in range(20, 60)]
PROOF_EMPTY = next(p for k in ABSENT if (p := proof(k, TREES[1], 0))["конец"][0] == "пусто")
PROOF_FOREIGN = next(p for k in ABSENT if (p := proof(k, TREES[1], 0))["конец"][0] == "чужой лист")
PROOF_SPENT = proof(SPENT_KEY, TREES[0], X)

# --- образцы чтения ---
RECORD_2 = {"номер": 2, "вид": 2, "данные": {"версия": 1, "h": 41, "хеш снимка": blob("snap"), "корень": blob("root")}}
BOUNDARY = {
    "версия": 1, "номер журнала": blob("journal"), "группа": 3, "последняя запись": 5,
    "хеш последней записи": blob("last"), "файл конца": 1, "место конца": 8192, "первый нужный файл": 1,
    "хеш перед ним": blob("journal"), "хеш границы": blob("boundary"),
}
first, second_source = sorted(
    (
        {"заголовок": h, "сертификат": c}
        for h, c, _, _ in (make_block(ROLES[:1], previous=n) for n in ("left", "right"))
    ),
    key=lambda v: s.header_id(v["заголовок"]),
)
STOPS = [
    ["чужая подпись", {"свидетельство": ["голос", VOTE]}],
    ["чужая подпись", {"свидетельство": ["предложение", PROPOSAL]}],
    ["чужая подпись", {"свидетельство": ["готовность", READINESS]}],
    ["противоречие", {"первый": first, "второй": second_source}],
    ["неверный блок", {"блок": BLOCK, "сертификат": CERT}],
    ["вторая подпись", {"сообщение": VOTE["сообщение"]}],
    ["вторая готовность", {"сообщение": READINESS_MESSAGE}],
    ["повтор не сошёлся", {"h": 41, "r": 2}],
]
LOCK = {"r": 0, "блок": BP}
LOG = [
    (16, {"сообщение": VOTE["сообщение"], "подпись": VOTE["подпись"], "блокировка": LOCK, "возможное решение": LOCK}),
    (16, {"сообщение": PROPOSAL["сообщение"], "подпись": PROPOSAL["подпись"], "блокировка": None,
          "возможное решение": None}),
    (17, READINESS),
    *[(18, v) for v in STOPS],
    (19, {"остановка": blob("stop id"), "основание": 2}),
    (20, {"genesis_id": GENESIS, "chain_id": "HALF2", "комитет": "QB", "ключ": VOTERS[0].public.hex(), "первая": 41}),
    (21, BLOCK),
    (22, POLKA),
    (23, ROUND_VOTES),
    (24, {"блок": BLOCK, "сертификат": CERT}),
    (32, VOTE),
    (33, PROPOSAL),
    (34, POLKA),
    (35, {"h": 41, "r": 1, "таймер": 2}),
    (36, {"h": 41, "r": 1, "вид": 0x81}),
    (37, {"h": 41, "r": 1, "vr": 0, "ведущий": 3, "блок": BP, "ответ": 2}),
]

SAMPLES = [
    ("намерение", INTENT),
    ("op_id", X),
    ("request_id", REQUEST_ID),
    ("ключ запроса", REQUEST_KEY),
    ("привязка", BINDING),
    ("разрешение", ACTION),
    *[("запись роли", r) for r in ROLES],
    ("тело блока", BODY),
    ("заголовок блока", HEAD),
    ("предложение", PROPOSAL),
    ("голос", VOTE),
    ("голос", PREVOTE),
    ("голос", NIL),
    ("набор подписей", CERT),
    ("набор подписей", POLKA),
    ("сертификат раунда", ROUND_SKIP),
    ("сертификат раунда", ROUND_VOTES),
    ("подтверждение по X", CONFIRMATION),
    *[("ключ корня", list(k)) for k in (balance_key(right, 5), ("сжигание", {}), SPENT_KEY)],
    *[("доказательство ключа", p) for p in (PROOF_VALUE, PROOF_BURNED, PROOF_EMPTY, PROOF_FOREIGN, PROOF_SPENT)],
    ("корни комитета", ROOTS),
    ("запись журнала узла", {"номер": 1, "вид": 1, "данные": {"блок": BLOCK, "сертификат": CERT}, "хеш": blob("r1")}),
    ("запись журнала узла", {**RECORD_2, "хеш": blob("r2")}),
    ("граница", BOUNDARY),
    *[("запись журнала", {"номер": i + 1, "вид": k, "данные": d, "хеш": blob(f"log {i}")}) for i, (k, d) in enumerate(LOG)],
]


def edits(part):
    """Замены одного поля: значения на границах пределов и чужие коды."""
    n, old = len(part), int.from_bytes(part, "big")
    if n in (1, 2, 4, 8):
        values = {
            1: (0, 1, 2, 3, 4, 5, 6, 11, 0x30, 0x61, 0x80, 0x81, 0x82, 0x83, 0xFF),
            2: (0, 1, 2, 99, 100, 65535),
            4: (0, 1, 2, 3, 17, 101, 257, 1025, 65535, 65536, 2**32 - 1, old + 1),
            8: (0, 1, s.MAX, s.MAX + 1, 67_108_865, s.MAX_TIME, s.MAX_TIME + 1, 2**64 - 1),
        }[n]
        return [v.to_bytes(n, "big") for v in dict.fromkeys(values) if v != old and v < 256**n]
    changed = [bytes([part[0] ^ 1]) + part[1:]]
    if n <= 33:
        changed += [bytes(n), b"\xff" * n, b"a" + part[1:], b"0" + part[1:]]
    return [c for c in dict.fromkeys(changed) if c != part]


def reading_pairs():
    seen = {}
    for kind, value in SAMPLES:
        data = s.encode(s.KINDS[kind], value)
        index = seen[kind] = seen.get(kind, -1) + 1
        base = f"ч2/{kind}/{index}"
        log = []
        reader = s.Reader(data, log)
        read_back = s.KINDS[kind].read(reader)
        assert reader.pos == len(data) and s.KINDS[kind].write(read_back) == data, base
        yield base + "/верно", kind, data, None
        yield base + "/лишний байт", kind, data + b"\0", None
        done = set()
        for path, start, n in log:
            field = "/".join(path)
            if field in done:
                continue
            done.add(field)
            yield f"{base}/{field}/обрыв", kind, data[:start], field
            for i, new in enumerate(edits(data[start : start + n])):
                yield f"{base}/{field}/{i}", kind, data[:start] + new + data[start + n :], field


def special_reading_pairs():
    """Нарушения, которых замена одного поля не даёт."""
    two = {**CERT, "подписи": [CERT["подписи"][0], CERT["подписи"][0]]}
    swapped = {**CERT, "подписи": CERT["подписи"][1::-1]}
    stop_swapped = {
        "номер": 1, "вид": 18, "данные": ["противоречие", {"первый": second_source, "второй": first}], "хеш": blob("x")
    }
    overlap = {**ROOTS, "строки": ROOTS["строки"][::-1]}
    status = ["статус", {**ASKED, "expiry": 90, "обращение": APPEAL}]
    one = len(s.encode(s.block_input, status))
    free = s.BLOCK_LIMIT - len(s.encode(s.header, HEAD)) - len(s.encode(s.body, SMALL_BODY))
    cases = [
        ("участники повторены", "привязка", {**BINDING, "members": ["QA", "QA"]}),
        ("номер повторён", "набор подписей", two),
        ("номера не растут", "набор подписей", swapped),
        ("источники переставлены", "запись журнала", stop_swapped),
        ("диапазоны переставлены", "корни комитета", overlap),
        ("101 подпись", "набор подписей", {**CERT, "подписи": [{**CERT["подписи"][0], "номер": i % 100} for i in range(101)]}),
    ]
    for name, count in (("блок в пределе", free // one), ("блок больше предела", free // one + 1)):
        big = {"заголовок": HEAD, "тело": {**SMALL_BODY, "входы": [status] * count}}
        cases.append((name, "запись журнала", {"номер": 1, "вид": 21, "данные": big, "хеш": blob("big")}))
    for name, kind, value in cases:
        yield f"ч2/особые/{name}", kind, s.encode(s.KINDS[kind], value), None


# --- проверки ---
def path_checks():
    def case(name, step, confirmation=CONFIRMATION, **asked):
        q = {
            "task": "proof-path", "hex": s.encode(s.confirmation, confirmation).hex(), "genesis_id": GENESIS,
            "chain_id": "HALF2", "committee": "QB", "op_id": s.encode(s.op_id, X).hex(), "record_kind": "BIND",
            "validators": ROSTER, **asked,
        }
        return "путь " + name, q, {"step": step}

    def with_source(**change):
        return {**CONFIRMATION, "источник": {**SOURCE, **change}}

    def with_path(**change):
        return {**CONFIRMATION, "путь": {**PATH, **change}}

    block_id = s.header_id(HEAD).hex()
    yield case("верно", 0)
    for place in range(5):
        entry = {**PATH, "место": place, "соседи": neighbours(LEAVES, place), "запись": ROLES[place]}
        yield case(f"место {place}", 0 if place else 7, {**CONFIRMATION, "путь": entry},
                   record_kind=ROLES[place]["содержание"][0], op_id=s.encode(s.op_id, X).hex())
    yield case("чужой genesis", 1, genesis_id=blob("other genesis"))
    yield case("чужая сеть", 1, chain_id="OTHER")
    yield case("сертификат другого блока", 2, with_source(сертификат=cert(0x82, BQ, (0, 1, 2))))
    other = {**PLACE, "комитет": "QA"}
    yield case("сертификат другого комитета", 2, with_source(сертификат=cert(0x82, block_id, (0, 1, 2), place=other)))
    later = {**PLACE, "epoch": 4}
    yield case("весь набор эпохи 4", 2, with_source(сертификат=cert(0x82, block_id, (0, 1, 2), place=later, keys=NEXT)))
    yield case("две подписи", 3, with_source(сертификат=cert(0x82, block_id, (0, 1))))
    yield case("подписи эпохи 4", 3, with_source(сертификат=cert(0x82, block_id, (0, 1, 2), keys=NEXT)))
    yield case("место за концом", 4, with_path(место=5))
    yield case("сосед убран", 5, with_path(соседи=PATH["соседи"][:-1]))
    yield case("сосед добавлен", 5, with_path(соседи=PATH["соседи"] + [blob("extra")]))
    yield case("сосед другой", 6, with_path(соседи=[blob("wrong")] + PATH["соседи"][1:]))
    yield case("прежний хеш другой", 6, with_path(**{"прежний хеш журнала": blob("wrong log")}))
    yield case("запись изменена", 6, with_path(запись={**ROLES[1], "seq": 99}))
    yield case("ждали другой комитет", 7, committee="QA")
    yield case("другой вид записи", 7, record_kind="PREPARE")
    longer = x_of({**INTENT, "expiry": 91})
    yield case("другой срок", 7, op_id=s.encode(s.op_id, longer).hex())
    alien = {**ROLES[1], "owner": "QA"}
    head, certificate, before, leaves = make_block([ROLES[0], alien])
    yield case("владелец не комитет заголовка", 7, {
        "версия": 1, "источник": {"заголовок": head, "сертификат": certificate},
        "путь": {"прежний хеш журнала": before, "место": 1, "соседи": neighbours(leaves, 1), "запись": alien},
    })


def key_checks():
    def case(name, step, proved, key=None, root=None):
        q = {
            "task": "proof-key", "hex": s.encode(s.key_proof, proved).hex(),
            "key": (key or key_bytes(*proved["ключ"])).hex(),
            "committee_root": root or s.H(0x14, s.encode(s.roots, proved["корни"])).hex(),
        }
        return "ключ " + name, q, {"step": step}

    for name, proved in (("значение", PROOF_VALUE), ("сжигание", PROOF_BURNED), ("пусто", PROOF_EMPTY),
                         ("чужой лист", PROOF_FOREIGN), ("израсходован", PROOF_SPENT)):
        yield case(name, 0, proved)
        yield case(name + ", другой корень комитета", 4, proved, root=blob("root"))
        yield case(name + ", искали другой ключ", 2, proved, key=key_bytes(*balance_key(holder(2, 0), 2))
                   if name != "сжигание" else key_bytes(*balance_key(holder(2, 0))))
    gap = {**ROOTS, "строки": ROOTS["строки"][:1]}
    yield case("ключ вне диапазонов", 1, {**PROOF_EMPTY, "корни": gap})
    near = [blob("near")] + PROOF_VALUE["соседи"][1:]
    yield case("сосед другой", 4, {**PROOF_VALUE, "соседи": near})
    yield case("значение другое", 4, {**PROOF_VALUE, "конец": ["значение", 103]})
    own = {"путь": path_of(key_bytes(*PROOF_FOREIGN["ключ"])).hex(), "хеш значения": blob("v")}
    yield case("чужой лист со своим путём", 2, {**PROOF_FOREIGN, "конец": ["чужой лист", own]})


def certificate_checks():
    def case(name, expected, value):
        q = {"task": "certificate", "hex": s.encode(s.signature_set, value).hex(), "validators": ROSTER}
        return "сертификат " + name, q, expected

    ok, bad = {"step": 0}, {"step": 3}
    yield case("три из четырёх", ok, cert(0x82, BP, (0, 1, 2)))
    yield case("четыре из четырёх", ok, cert(0x82, BP, (0, 1, 2, 3)))
    yield case("кворум предголосов", ok, cert(0x81, BP, (1, 2, 3)))
    yield case("две из четырёх", bad, cert(0x82, BP, (0, 1)))
    yield case("номер вне состава", bad, {**CERT, "подписи": CERT["подписи"] + [{"номер": 4, "подпись": blob("n", 3309)}]})
    yield case("подпись испорчена", bad, {**CERT, "подписи": [{"номер": 0, "подпись": blob("bad", 3309)}] + CERT["подписи"][1:]})
    yield case("подписи по предголосу", bad, cert(0x82, BP, (0, 1, 2), signed_kind=0x81))
    yield case("подписи другого раунда", bad, cert(0x82, BP, (0, 1, 2), signed_r=1))
    yield case("состав эпохи 4", bad, cert(0x82, BP, (0, 1, 2), keys=NEXT))
    repeated = {**CERT, "подписи": CERT["подписи"] + CERT["подписи"][-1:]}
    yield case("повтор номера", {"refusal": "порядок"}, repeated)


def vote_checks():
    def case(name, result, a, b):
        q = {"task": "two-votes", "hex_a": s.encode(s.vote, a).hex(), "hex_b": s.encode(s.vote, b).hex(),
             "validators": ROSTER}
        return "два голоса " + name, q, {"result": result}

    yes, no = "нарушение", "нет нарушения"
    other = signed_vote(1, vote_message(0x82, BQ))
    yield case("за BP и за BQ", yes, VOTE, other)
    yield case("за BP и пустой", yes, VOTE, signed_vote(1, vote_message(0x82, None)))
    yield case("один и тот же", no, VOTE, VOTE)
    yield case("другой раунд", no, VOTE, signed_vote(1, vote_message(0x82, BQ, r=1)))
    yield case("другой валидатор", no, VOTE, signed_vote(2, vote_message(0x82, BQ)))
    yield case("голос и предголос", no, VOTE, signed_vote(1, vote_message(0x81, BQ)))
    yield case("подпись чужая", no, VOTE, signed_vote(1, vote_message(0x82, BQ), key=VOTERS[2]))


def journal_checks():
    journal = blob("journal")

    def chain(previous, numbers):
        out, digest = b"", previous
        for n in numbers:
            body = s.encode(s.NODE_LOG[2][1], {**RECORD_2["данные"], "h": n})
            head = len(body).to_bytes(4, "big") + n.to_bytes(8, "big") + b"\2" + body
            digest = s.H(0x40, digest + head[4:])
            out += head + digest
        return out, digest

    one, hash_one = chain(bytes.fromhex(journal), (1, 2))
    two, hash_two = chain(hash_one, (3,))
    part = one.ljust(4096, b"\0") + two
    end = 4096 + len(two)

    def mark(group, last, digest, at, last_file=1, first_file=1, before=journal, number=journal):
        value = {
            "версия": 1, "номер журнала": number, "группа": group, "последняя запись": last,
            "хеш последней записи": digest.hex(), "файл конца": last_file, "место конца": at,
            "первый нужный файл": first_file, "хеш перед ним": before, "хеш границы": "00" * 32,
        }
        data = s.encode(s.boundary, value)[:-32]
        return (data + s.H(0x41, data)).hex()

    newest, older = mark(2, 3, hash_two, end), mark(1, 2, hash_one, len(one))
    torn = newest[:-2] + ("00" if newest[-2:] != "00" else "11")

    def case(name, last, a=newest, b=newest, parts=None, **more):
        q = {"task": "journal", "journal_id": journal, "boundary_a": a, "boundary_b": b,
             "parts": parts if parts is not None else {"1": part.hex()}, **more}
        expected = {"result": "принят", "last": last} if last else {"result": "журнал утрачен"}
        return "журнал " + name, q, expected

    def flipped(at):
        padded = part.ljust(8192, b"\0")
        return {"1": (padded[:at] + bytes([padded[at] ^ 1]) + padded[at + 1 :]).hex()}

    yield case("верно", 3)
    yield case("A рваная", 3, a=torn)
    yield case("B рваная", 3, b=torn)
    yield case("обе рваные", None, a=torn, b=torn)
    yield case("A новее B", 3, b=older)
    yield case("B новее A", None, a=older)
    yield case("разница два", None, a=mark(3, 3, hash_two, end), b=older)
    yield case("один номер, разное содержимое", None, b=mark(2, 2, hash_one, len(one)))
    yield case("хвост за границей", 2, a=older, b=older)
    yield case("порча после принятой", 2, a=older, b=older, parts=flipped(4096 + 20))
    yield case("порча последней", None, parts=flipped(4096 + 20))
    yield case("порча в середине", None, parts=flipped(20))
    yield case("порча хеша записи", None, parts=flipped(end - 1))
    yield case("ненулевой остаток группы", None, parts=flipped(len(one) + 10))
    yield case("ненулевой остаток после конца", None, parts=flipped(end + 1))
    yield case("мусор в следующем блоке", 3, parts={"1": (part.ljust(8192, b"\0") + b"tail").hex()})
    yield case("обрыв принятой", None, parts={"1": part[:-10].hex()})
    yield case("части нет", None, parts={})
    yield case("часть короче", None, part_length=8192)
    yield case("чужой номер журнала", None, a=mark(2, 3, hash_two, end, number=blob("x")), b=newest)
    second_part = mark(2, 3, hash_two, len(two), last_file=2, first_file=2, before=hash_one.hex())
    yield case("первая нужная часть 2", 3, a=second_part, b=second_part, parts={"2": two.hex()})
    both = mark(2, 3, hash_two, len(two), last_file=2)
    yield case("две части", 3, a=both, b=both, parts={"1": one.hex(), "2": two.hex()})

    # Добавлены после замечаний проверяющего: журнал комитета и журнал голосов не смешиваются.
    kinds = {**s.NODE_LOG, **s.VOTE_LOG}
    summary = (20, {"genesis_id": GENESIS, "chain_id": "HALF2", "комитет": "QB", "ключ": VOTERS[0].public.hex(),
                    "первая": 41})
    timer = (35, {"h": 41, "r": 1, "таймер": 2})
    for name, last, records in (
        ("запись голосов в журнале комитета", None, [(2, RECORD_2["данные"]), timer]),
        ("журнал голосов без сводки", None, [timer]),
        ("журнал голосов со сводкой", 2, [summary, timer]),
    ):
        out, digest = b"", bytes.fromhex(journal)
        for n, (kind, value) in enumerate(records, 1):
            body = s.encode(kinds[kind][1], value)
            head = len(body).to_bytes(4, "big") + n.to_bytes(8, "big") + bytes([kind]) + body
            digest = s.H(0x40, digest + head[4:])
            out += head + digest
        taken = mark(1, len(records), digest, len(out))
        yield case(name, last, a=taken, b=taken, parts={"1": out.hex()})


def signature_checks():
    def case(name, q, expected):
        return "подпись " + name, {"task": "signature", **q}, expected

    action = {"of": "действие", "genesis_id": GENESIS, "intent": s.encode(s.intent, INTENT).hex()}
    appeal = {"of": "обращение", "genesis_id": GENESIS, "request_key": s.encode(s.request_key, REQUEST_KEY).hex(),
              "op_id": s.encode(s.op_id, X).hex(), "expiry": INTENT["expiry"]}

    def signed(purpose, data, context_purpose=None):
        out = bytes([purpose, 1]) + bytes.fromhex(GENESIS) + data
        return {"signed": out.hex(), "ctx": s.ctx(context_purpose or purpose).hex(), "valid": True}

    for name, q, value, purpose, data in (
        ("действия", action, ACTION, 0x84, bytes.fromhex(action["intent"])),
        ("обращения", appeal, APPEAL, 0x85,
         bytes.fromhex(appeal["request_key"] + appeal["op_id"]) + INTENT["expiry"].to_bytes(8, "big")),
    ):
        whole = s.encode(s.permission, value)
        yield case(name + " верно", {**q, "permission": whole.hex()}, signed(purpose, data))
        yield case(name + ", алгоритм 2", {**q, "permission": (b"\2" + whole[1:]).hex()}, {"refusal": "код"})
        yield case(name + ", алгоритм 0", {**q, "permission": (b"\0" + whole[1:]).hex()}, {"refusal": "код"})
        yield case(name + ", без алгоритма", {**q, "permission": whole[1:].hex()}, None)
    for name, value, key in (("голоса", VOTE, VOTERS[1]), ("предголоса", PREVOTE, VOTERS[2]),
                             ("предложения", PROPOSAL, VOTERS[0])):
        whole = s.encode(s.record(("сообщение", s.any_message), ("номер", s.validator), ("подпись", s.b3309)), value)
        message = s.encode(s.any_message, value["сообщение"])
        q = {"of": "голос", "key": key.public.hex()}
        expected = {"signed": message.hex(), "ctx": s.ctx(value["сообщение"]["вид"]).hex(), "valid": True}
        yield case(name + " верно", {**q, "vote": whole.hex()}, expected)
        yield case(name + ", алгоритм 2", {**q, "vote": (whole[:1] + b"\2" + whole[2:]).hex()}, {"refusal": "код"})
        yield case(name + ", без алгоритма", {**q, "vote": (whole[:1] + whole[2:]).hex()}, None)


# Пары, добавленные после замечаний первой стороны к описаниям (R-5).
def late_reading_pairs():
    """Коды, которые чтение отклоняет: 12 занят записью P3, остальных нет ни в format.md, ни в format-net.md, ни в format-move.md."""
    for kind, value, path, codes in (
        ("запись роли", ROLES[0], ("содержание",), (12, 31, 255)),
        ("тело блока", {**SMALL_BODY, "входы": [INPUTS[1]]}, ("входы", "*"), (4, 20)),
    ):
        data, log = s.encode(s.KINDS[kind], value), []
        s.KINDS[kind].read(s.Reader(data, log))
        at = next(start for found, start, n in log if found == path and n == 1)
        for new in codes:
            yield f"ч2/уточнения/{kind}, код {new}", kind, data[:at] + bytes([new]) + data[at + 1 :], None


def late_checks():
    stranger = VOTERS[3]
    for name, purpose, data, extra in (
        ("действие", 0x84, s.encode(s.intent, INTENT), {"intent": s.encode(s.intent, INTENT).hex()}),
        ("обращение", 0x85,
         s.encode(s.request_key, REQUEST_KEY) + s.encode(s.op_id, X) + INTENT["expiry"].to_bytes(8, "big"),
         {"request_key": s.encode(s.request_key, REQUEST_KEY).hex(), "op_id": s.encode(s.op_id, X).hex(),
          "expiry": INTENT["expiry"]}),
    ):
        signed = bytes([purpose, 1]) + bytes.fromhex(GENESIS) + data
        other = {"алгоритм": 1, "ключ": stranger.public.hex(), "подпись": stranger.sign(signed, s.ctx(purpose))}
        yield (
            f"подпись {name}, верная подпись чужим ключом",
            {"task": "signature", "of": name, "genesis_id": GENESIS, "permission": s.encode(s.permission, other).hex(),
             **extra},
            {"signed": signed.hex(), "ctx": s.ctx(purpose).hex(), "valid": False},
        )
    for name, expiry in (("срок 0", 0), ("срок за пределом", s.MAX + 1)):
        yield (
            f"подпись обращения, {name}",
            {"task": "signature", "of": "обращение", "genesis_id": GENESIS,
             "request_key": s.encode(s.request_key, REQUEST_KEY).hex(), "op_id": s.encode(s.op_id, X).hex(),
             "expiry": expiry, "permission": s.encode(s.permission, APPEAL).hex()},
            {"refusal": "предел"},
        )
    later = signed_vote(1, vote_message(0x82, BQ, place={**PLACE, "epoch": 4}))
    yield (
        "два голоса разных эпох",
        {"task": "two-votes", "hex_a": s.encode(s.vote, VOTE).hex(), "hex_b": s.encode(s.vote, later).hex(),
         "validators": ROSTER},
        {"result": "нет нарушения"},
    )


def main(target, intended=None):
    meant = []
    with open(target, "w", encoding="utf-8") as out:
        def line(q):
            out.write(json.dumps(q, ensure_ascii=False) + "\n")

        for name, kind, data, _ in [*reading_pairs(), *special_reading_pairs(), *late_reading_pairs()]:
            line({"id": name, "task": "read", "kind": kind, "hex": data.hex()})
        for group in (path_checks, key_checks, certificate_checks, vote_checks, journal_checks, signature_checks, late_checks):
            for name, q, expected in group():
                line({"id": "ч2/" + name, **q})
                if expected is not None:
                    meant.append({"id": "ч2/" + name, **expected})
    if intended:
        Path(intended).write_text("".join(json.dumps(m, ensure_ascii=False) + "\n" for m in meant), encoding="utf-8")


if __name__ == "__main__":
    main(*sys.argv[1:])
