#!/usr/bin/env python3
"""Second reader of Orvion P1 bytes (format-net.md + format.md). Usage: reader.py <docs/d2> <net-samples.json>"""
import hashlib, json, os, subprocess, sys

MONEY = HEIGHT = 999_999_999_999
TIME = 253_402_300_799_999
U64 = 2**64 - 1
CHUNK = 16376
BLOCK_MAX = 983_040
GENESIS_MAX = 16_777_216
CLASS_MAX = {0: 65536, 1: 1 << 20, 2: 1 << 20, 3: 262144, 4: 1 << 20, 5: 1 << 20, 6: 65536}


class Bad(Exception):
    pass


def need(c, why):
    if not c:
        raise Bad(why)


class R:
    def __init__(s, b):
        s.b, s.i, s.marks = b, 0, []

    def take(s, n):
        need(s.i + n <= len(s.b), "обрыв")
        s.i += n
        return s.b[s.i - n:s.i]


# A codec is (read(R)->value, write(value)->bytes). Values: ints, hex strings, code names,
# dicts, lists, None, variants [name, fields].
class C:
    def __init__(s, read, write):
        s.read, s.write = read, write

    def dec(s, b):
        r = R(b)
        v = s.read(r)
        need(r.i == len(b), "лишние байты")
        return v

    def enc(s, v):
        return s.write(v)


def num(width, lo=0, hi=None):
    hi = (1 << 8 * width) - 1 if hi is None else hi

    def chk(v):
        need(lo <= v <= hi, "число вне предела")
        return v
    def rd(r):
        r.marks.append(("num", r.i, width, lo, hi))
        return chk(int.from_bytes(r.take(width), "big"))
    return C(rd,
             lambda v: chk(v).to_bytes(width, "big"))


u8, u16, u32, u64 = num(1), num(2), num(4), num(8)
pos64 = num(8, 1, MONEY)                # format-net: every u64 except time
ver = num(2, 1, 1)
alg = num(1, 1, 1)
height = num(8, 0, HEIGHT)
height1 = num(8, 1, HEIGHT)
money = num(8, 0, MONEY)
money1 = num(8, 1, MONEY)
time_ = num(8, 0, TIME)
vno = num(2, 0, 99)


def B(n):
    def w(v):
        b = bytes.fromhex(v)
        need(len(b) == n, "длина байт")
        return b
    return C(lambda r: r.take(n).hex(), w)


H = B(32)


def _label_ok(b):
    need(1 <= len(b) <= 32 and 65 <= b[0] <= 90 and all(65 <= c <= 90 or 48 <= c <= 57 or c == 95 for c in b), "метка")
    return b


label = C(lambda r: _label_ok(r.take(u8.read(r))).decode(),
          lambda v: bytes([len(v)]) + _label_ok(v.encode()))


def code(table):
    """table: {number: name}"""
    inv = {v: k for k, v in table.items()}

    def rd(r):
        r.marks.append(("code", r.i, tuple(sorted(table))))
        c = r.take(1)[0]
        need(c in table, "код не из таблицы")
        return table[c]

    def wr(v):
        need(v in inv, "код не из таблицы")
        return bytes([inv[v]])
    return C(rd, wr)


def opt(c):
    def rd(r):
        r.marks.append(("code", r.i, (0, 1)))
        f = r.take(1)[0]
        need(f in (0, 1), "необязательное")
        return c.read(r) if f else None
    return C(rd, lambda v: b"\0" if v is None else b"\1" + c.write(v))


def lst(c, lo, hi, order=None):
    """order: key(item) must strictly increase"""
    def chk(vs):
        if order:
            ks = [order(v) for v in vs]
            need(all(a < b for a, b in zip(ks, ks[1:])), "порядок списка")

    def rd(r):
        r.marks.append(("num", r.i, 4, lo, hi))
        n = int.from_bytes(r.take(4), "big")
        need(lo <= n <= hi, "длина списка")
        out = []
        for _ in range(n):          # memory grows with bytes actually read
            out.append(c.read(r))
            if order and len(out) > 1:
                need(order(out[-2]) < order(out[-1]), "порядок списка")
        return out

    def wr(vs):
        need(lo <= len(vs) <= hi, "длина списка")
        chk(vs)
        return len(vs).to_bytes(4, "big") + b"".join(map(c.write, vs))
    return C(rd, wr)


def rec(*fields, check=None):
    """fields: (name, codec); name None = inline record merged into the parent"""
    def rd(r):
        v = {}
        for n, c in fields:
            x = c.read(r)
            v.update(x) if n is None else v.__setitem__(n, x)
        if check:
            check(v)
        return v

    def wr(v):
        if check:
            check(v)
        return b"".join(c.write(v if n is None else v[n]) for n, c in fields)
    return C(rd, wr)


def variant(table):
    """table: {number: (name, codec)}"""
    inv = {n: (k, c) for k, (n, c) in table.items()}

    def rd(r):
        r.marks.append(("code", r.i, tuple(sorted(table))))
        k = r.take(1)[0]
        need(k in table, "код не из таблицы")
        n, c = table[k]
        return [n, c.read(r)]

    def wr(v):
        need(v[0] in inv, "код не из таблицы")
        k, c = inv[v[0]]
        return bytes([k]) + c.write(v[1])
    return C(rd, wr)


def checked(c, check):
    def rd(r):
        v = c.read(r)
        check(v)
        return v

    def wr(v):
        check(v)
        return c.write(v)
    return C(rd, wr)


empty = rec()

# ---------------- core (format.md) ----------------
position = rec(("код", num(1, 1, 1)), ("право", H))
op_id = rec(("позиция", position), ("связь", H))
intent = rec(("chain_id", label), ("intent_v", ver), ("kind", code({1: "TRANSFER"})), ("source", H),
             ("recipient", H), ("amount", money1), ("expiry", height1), ("replay_key", B(16)),
             ("fee_limit", money), ("priority", code({1: "Economy", 2: "Standard", 3: "Priority"})),
             ("mode", code({1: "MODEL"})), ("protection_v", ver))
request_id = rec(("позиция", position), ("случайная часть", B(16)))
reqkey = rec(("chain_id", label), ("authority", H), ("method", code({1: "подача", 2: "статус"})),
             ("request_id", request_id))
auth = rec(("алгоритм", alg), ("ключ", B(1952)), ("подпись", B(3309)))
binding = rec(("op_id", op_id), ("намерение", intent), ("rules_v", ver), ("epoch", height), ("bound_map", height),
              ("members", checked(lst(label, 1, 2), lambda v: need(len(set(v)) == len(v), "разные комитеты"))),
              ("decider", label), ("fee", money), ("fee_base", money))
side = code({1: "отправитель", 2: "получатель"})
REASONS = {1: "REPLAY", 2: "CONFLICT", 3: "INSUFFICIENT", 4: "RECIPIENT", 5: "LIMIT"}
balances = rec(*[(n, money) for n in ("free", "reserved", "order_reserved", "pledged", "accrued_fee", "pending_credit")])
ref = variant({1: ("своя", rec(("seq", height1))),
               2: ("чужая", rec(("комитет", label), ("блок", H), ("место", num(4, 0, 65534))))})
posting = variant({1: ("списание", rec(("released", money), ("accrued", money), ("burned", money))),
                   2: ("зачисление", rec(("amount", money1))), 3: ("возврат", rec(("amount", money1))),
                   4: ("отмена", rec(("amount", money1))), 5: ("нет", empty)})

PLACE = rec(("genesis_id", H), ("chain_id", label), ("комитет", label), ("epoch", height), ("rules_v", ver))


def unique(keys):
    need(len(set(keys)) == len(keys), "повтор ключа")


validator = rec(("оператор", label), ("алгоритм", alg), ("ключ голоса", B(1952)),
                ("ключи узлов", lst(B(1952), 1, 4)), ("вес", num(8, 1, MONEY)))


def check_set(v):
    unique([x["ключ голоса"] for x in v])
    unique([k for x in v for k in x["ключи узлов"]])
    need(sum(x["вес"] for x in v) <= MONEY, "сумма весов")


committee_set = checked(lst(validator, 4, 16), check_set)

MIN33, MAX33 = "00" * 33, "ff" * 33
map_row = rec(("начало", B(33)), ("конец", B(33)), ("комитет", label))


def check_map(rows):
    need(rows[0]["начало"] == MIN33 and rows[-1]["конец"] == MAX33, "края карты")
    need(all(r["начало"] < r["конец"] for r in rows), "начало не меньше конца")
    need(all(a["конец"] == b["начало"] for a, b in zip(rows, rows[1:])), "разрыв карты")


map_rows = checked(lst(map_row, 1, 1024), check_map)

plan_kind = code({1: "смена состава"})
sref = ref
reg_records = {
    13: ("PLAN", rec(("вид", plan_kind), ("комитет", label), ("epoch", height1), ("номер", pos64),
                     ("состав", committee_set))),
    14: ("CLOSE", rec(("план", sref), ("номер", pos64), ("снимок", H))),
    15: ("READY", rec(("комитет", label), ("epoch", height1), ("номер", pos64), ("h", height1), ("блок", H),
                      ("снимок", H))),
    16: ("HANDOVER", rec(("комитет", label), ("план", sref), ("закрытие", sref), ("готовность", sref),
                         ("h", height1), ("снимок", H))),
    17: ("POINT", rec(("номер", pos64), ("прежняя", H), ("карта", height), ("состав", committee_set),
                      ("rules_v", ver), ("wire_v", ver), ("protection_v", ver))),
    18: ("FREEZE", rec(("номер", pos64), ("снимок", H))),
    19: ("CANCEL", rec(("номер", pos64), ("заморозка", height1))),
}
content = variant({
    1: ("BIND", rec(("запрос", reqkey), ("привязка", binding))),
    2: ("LINK", rec(("запрос", reqkey), ("op_id", op_id), ("намерение", intent))),
    3: ("DENY", rec(("запрос", reqkey), ("op_id", op_id), ("намерение", intent), ("height", height1),
                    ("fee", money), ("ответ", code({1: "EXPIRED", 2: "FEE_LIMIT"})))),
    4: ("READ", rec(("запрос", reqkey), ("op_id", op_id), ("expiry", height1), ("position", height),
                    ("height", height1), ("ответ", code({1: "PENDING", 2: "COMMIT", 3: "ABORT", 4: "не привязана"})))),
    5: ("PREPARE", rec(("сторона", side), ("привязка", binding), ("сумма", money1))),
    6: ("REFUSE", rec(("сторона", side), ("привязка", binding), ("причина", code(REASONS)), ("остатки", balances))),
    7: ("EVIDENCE", rec(("op_id", op_id), ("сторона", side), ("verdict", code({0: "PREPARED", **REASONS})),
                        ("основание", ref), ("height", height1))),
    8: ("HEIGHT", rec(("прежняя", height), ("новая", height1), ("epoch", height))),
    9: ("RESULT", rec(("op_id", op_id), ("основание", code({1: "набор полон", 2: "отказ отправителя",
                                                          3: "отказ получателя", 4: "срок"})), ("height", height1))),
    10: ("APPLY", rec(("op_id", op_id), ("сторона", side), ("итог", ref), ("проводка", posting))),
    **reg_records,
})
role = rec(("store_v", ver), ("owner", label), ("seq", height1), ("содержание", content))

place_h = rec((None, PLACE), ("h", height1))
rnd = u32
vote_kind = code({0x81: "предголос", 0x82: "голос"})
vote_msg = rec(("вид", vote_kind), ("алгоритм", alg), (None, place_h), ("r", rnd), ("за", opt(H)))
prop_msg = rec(("вид", code({0x80: "предложение"})), ("алгоритм", alg), (None, place_h), ("r", rnd), ("блок", H),
               ("vr", opt(u32)))
signed_vote = rec(("сообщение", vote_msg), ("номер", vno), ("подпись", B(3309)))
signed_prop = rec(("сообщение", prop_msg), ("номер", vno), ("подпись", B(3309)))
by_no = lambda x: x["номер"]
sigs = lst(rec(("номер", vno), ("подпись", B(3309))), 1, 100, by_no)
sigset = rec(("версия", ver), ("вид", vote_kind), ("алгоритм", alg), (None, place_h), ("r", rnd), ("блок", H),
             ("подписи", sigs))


def set_of(kind):
    return checked(sigset, lambda v: need(v["вид"] == kind, "вид набора"))


round_cert = rec(("версия", ver), ("тип", code({1: "пропуск", 2: "голоса"})), ("алгоритм", alg), (None, place_h),
                 ("r", rnd), ("подписи", lst(rec(("номер", vno), ("вид", vote_kind), ("за", opt(H)),
                                                 ("подпись", B(3309))), 1, 100, by_no)),
                 check=lambda v: need(v["тип"] != "голоса" or all(x["вид"] == "голос" for x in v["подписи"]),
                                      "тип «голоса»"))

header = rec(("версия", ver), (None, place_h), ("прежний", H), ("время", time_), ("корень", H),
             ("хеш журнала", H), ("записей", num(4, 1, 65535)), ("хеш тела", H))
cert = set_of("голос")
source = rec(("заголовок", header), ("сертификат", cert))
path = rec(("прежний хеш журнала", H), ("место", num(4, 0, 65534)), ("соседи", lst(H, 0, 16)), ("запись", role))
confirm = rec(("версия", ver), ("источник", source), ("путь", path))


def confirm_of(*kinds):
    return checked(confirm, lambda v: need(v["путь"]["запись"]["содержание"][0] in kinds, "вид записи"))


ready_fields = (("комитет", label), ("epoch", height1), ("номер", pos64), ("h", height1), ("блок", H), ("снимок", H))
inputs = variant({
    1: ("подача", rec(("запрос", reqkey), ("намерение", intent), ("разрешение", auth), ("обращение", auth))),
    2: ("статус", rec(("запрос", reqkey), ("op_id", op_id), ("expiry", height1), ("обращение", auth))),
    3: ("подтверждение", rec(("источник", num(4, 0, 65534)), ("путь", path))),
    16: ("готовность", rec(*ready_fields, ("алгоритм", alg), ("подписи", sigs))),
})
body = rec(("версия", ver), ("источники", lst(source, 0, 65535)), ("входы", lst(inputs, 0, 65535)),
           ("записи", lst(role, 1, 65535)))


def check_block(v):
    need(len(header.enc(v["заголовок"])) + len(body.enc(v["тело"])) <= BLOCK_MAX, "блок больше 983040")


block = rec(("заголовок", header), ("тело", body), check=check_block)

# ---------------- key root ----------------
SUM = code({1: "free", 2: "reserved", 3: "order_reserved", 4: "pledged", 5: "accrued_fee"})
rootkey = variant({
    1: ("остаток", rec(("позиция", position), ("имя", SUM))), 2: ("сжигание", empty),
    3: ("израсходован", rec(("позиция", position), ("replay_key", B(16)))),
    16: ("комитет", rec(("комитет", label))), 17: ("план", rec(("комитет", label))), 18: ("реестр", empty),
    19: ("карта", empty),
})
VALUES = {
    "остаток": money, "сжигание": money, "израсходован": op_id,
    "комитет": rec(("epoch", height), ("состав", committee_set), ("начало", H), ("время", time_),
                   ("первая", height1), ("снимок", opt(rec(("h", height1), ("хеш", H))))),
    "план": rec(("вид", plan_kind), ("номер", pos64),
                ("состояние", code({1: "план", 2: "готовность", 3: "передан", 4: "отменён"})), ("высота", height1)),
    "реестр": rec(("точка", height), ("высота", height), ("rules_v", ver), ("заморозка", opt(height1))),
    "карта": rec(("номер", height), ("строки", map_rows)),
}
row = rec(("начало", B(33)), ("конец", B(33)), ("корень", H))


def check_rows(rows):
    need(all(r["начало"] < r["конец"] for r in rows), "начало не меньше конца")
    need(all(a["конец"] <= b["начало"] for a, b in zip(rows, rows[1:])), "пересечение строк")


roots = rec(("строки", checked(lst(row, 0, 1024), check_rows)), ("служебное дерево", H))


class KeyProof:
    head = rec(("версия", ver), ("ключ", rootkey), ("корни", roots), ("соседи", lst(H, 0, 256)))

    @classmethod
    def read(cls, r):
        v = cls.head.read(r)
        v["конец"] = cls.end(v["ключ"][0]).read(r)
        return v

    @staticmethod
    def end(kind):
        return variant({1: ("значение", VALUES[kind]), 2: ("пусто", empty),
                        3: ("чужой лист", rec(("путь", H), ("хеш значения", H)))})

    @classmethod
    def write(cls, v):
        return cls.head.write(v) + cls.end(v["ключ"][0]).write(v["конец"])


keyproof = C(KeyProof.read, KeyProof.write)


def proof_of(kind, name=None):
    return checked(keyproof, lambda v: need(v["ключ"][0] == kind and (name is None or v["ключ"][1]["имя"] == name),
                                            "не тот ключ"))


# ---------------- format-net ----------------
genesis = rec(
    ("версия", ver), ("chain_id", label), ("время", time_), ("rules_v", ver), ("реестр", label),
    ("комитеты", lst(rec(("комитет", label), ("состав", committee_set)), 2, 64,
                     lambda x: label.enc(x["комитет"]))),
    ("карта", map_rows),
    ("остатки", checked(lst(rec(("право", H), ("сумма", money1)), 0, 65535, lambda x: x["право"]),
                        lambda v: need(sum(x["сумма"] for x in v) <= MONEY, "сумма остатков"))),
    ("планы", lst(rec(("вид", plan_kind), ("комитет", label), ("номер", pos64), ("состав", committee_set)), 0, 1024,
                  lambda x: plan_kind.enc(x["вид"]) + label.enc(x["комитет"]) + x["номер"].to_bytes(8, "big"))),
)


def check_genesis(v):
    names = [c["комитет"] for c in v["комитеты"]]
    need(v["реестр"] in names, "реестр не из комитетов")
    need(all(r["комитет"] in names and r["комитет"] != v["реестр"] for r in v["карта"]), "комитет строки карты")
    need(all(p["комитет"] in names for p in v["планы"]), "комитет плана")


genesis = checked(genesis, check_genesis)
_g = genesis
genesis = C(lambda r: (need(len(r.b) <= GENESIS_MAX, "файл genesis велик"), _g.read(r))[1], _g.write)

pair = rec(("wire_v", u16), ("protection_v", u16))
pairs = lst(pair, 1, 64, lambda p: (p["wire_v"], p["protection_v"]))
hello = variant({
    1: ("приветствие", rec(("genesis_id", H), ("chain_id", label), ("пары", pairs),
                           ("пределы", rec(*[(f"К{i}", num(4, 1)) for i in range(1, 7)])))),
    2: ("подтверждение пары", rec(("выбрана", pair), ("свои", pairs), ("чужие", pairs))),
})

ready_msg = rec(("вид", code({0x83: "готовность"})), ("алгоритм", alg), (None, place_h), ("план", pos64),
                ("блок", H), ("снимок", H))
address = variant({1: ("IPv4", rec(("ip", B(4)), ("порт", num(2, 1)))),
                   2: ("IPv6", rec(("ip", B(16)), ("порт", num(2, 1)))),
                   3: ("ретранслятор", rec(("узел", H)))})
addr_msg = rec(("вид", code({0x86: "адрес"})), ("алгоритм", alg), ("genesis_id", H), ("ключ", B(1952)),
               ("адреса", checked(lst(address, 1, 8), lambda v: unique([address.enc(a) for a in v]))),
               ("номер", pos64), ("срок", time_))
answer = variant({1: ("точка", rec(("номер", height), ("блок", H))),
                  2: ("сеть стоит", rec(("номер", height), ("блок", H), ("время", time_))),
                  3: ("время", rec(("время", time_))), 4: ("нет такой точки", rec(("последняя", height)))})
question = variant({1: ("последняя точка", empty), 2: ("точка", rec(("номер", height))), 3: ("время", empty),
                    4: ("сеть стоит", empty)})
source_msg = rec(("вид", code({0x87: "источник"})), ("алгоритм", alg), ("genesis_id", H), ("число", H),
                 ("вопрос", question), ("ответ", answer))
read_msg = rec(("вид", code({0x88: "чтение"})), ("алгоритм", alg), ("genesis_id", H), ("кому", H),
               ("позиция", position), ("срез", variant({1: ("новый", empty), 2: ("одна сторона", empty)})))


def check_violation(v):
    a, b = v[1]["первое"]["сообщение"], v[1]["второе"]["сообщение"]
    same = ("вид", "genesis_id", "chain_id", "комитет", "epoch", "rules_v", "h", "r")
    need(all(a[k] == b[k] for k in same) and v[1]["первое"]["номер"] == v[1]["второе"]["номер"], "нарушение: место")
    c = prop_msg if a["вид"] == "предложение" else vote_msg
    cont = ("блок", "vr") if a["вид"] == "предложение" else ("за",)
    need(any(a[k] != b[k] for k in cont), "нарушение: содержание одно")
    need(c.enc(a) < c.enc(b), "нарушение: порядок пары")


violation = checked(variant({1: ("предложения", rec(("первое", signed_prop), ("второе", signed_prop))),
                             2: ("голоса", rec(("первое", signed_vote), ("второе", signed_vote)))}), check_violation)


def relay_data_read(r):
    n = u32.read(r)
    need(n > 0, "пустые данные")
    return r.take(n).hex()


relay_data = C(relay_data_read, lambda v: (need(v != "", "пустые данные"), u32.enc(len(v) // 2) + bytes.fromhex(v))[1])


def m_ev(*kinds):
    return rec(("карта", height), ("подтверждение", confirm_of(*kinds)))


class Times:
    """exactly n items in a row, without a count"""
    def __init__(s, c, n):
        s.c, s.n = c, n

    def read(s, r):
        return [s.c.read(r) for _ in range(s.n)]

    def write(s, v):
        need(len(v) == s.n, "не пять остатков")
        return b"".join(map(s.c.write, v))


balances5 = Times(rec(("соседи", lst(H, 0, 256)), ("конец", KeyProof.end("остаток"))), 5)


def xid_of(conf):
    b = conf["путь"]["запись"]["содержание"][1]
    return b["привязка"]["op_id"] if "привязка" in b else b["op_id"]


# code: (name, classes, reply 0=no 1=yes 2=maybe, body)
METHODS = {
    1: ("перегрузка", (2, 3, 4, 5), 1, empty),
    10: ("предложение", (1,), 0, rec(("предложение", signed_prop), ("блок", block))),
    11: ("голос", (1,), 0, signed_vote),
    12: ("кворум предголосов", (1,), 2, set_of("предголос")),
    13: ("сертификат раунда", (1,), 0, round_cert),
    14: ("сертификат высоты", (1,), 0, set_of("голос")),
    15: ("запрос недостающего", (1,), 0, rec(("комитет", label), ("epoch", height), ("h", height1), ("r", rnd),
                                            ("что", variant({1: ("тело", rec(("блок", H))), 2: ("предголоса", empty)})))),
    16: ("тело блока", (1,), 1, rec(("блок", block))),
    17: ("готовность", (1,), 0, rec(("сообщение", ready_msg), ("номер", vno), ("подпись", B(3309)))),
    18: ("нарушение", (1,), 0, violation),
    30: ("подготовка", (2,), 0, m_ev("BIND")),
    31: ("свидетельство", (2,), 2, m_ev("PREPARE", "REFUSE")),
    32: ("запрос итога", (2,), 0, m_ev("PREPARE", "REFUSE")),
    33: ("итог", (2,), 2, rec(("карта", height), ("итог", confirm_of("RESULT")), ("привязка", confirm_of("BIND")),
                              check=lambda v: need(xid_of(v["итог"]) == xid_of(v["привязка"]), "привязка другой X"))),
    34: ("применение", (2,), 2, m_ev("APPLY")),
    35: ("PENDING", (2, 3), 1, variant({1: ("X", rec(("op_id", op_id))), 2: ("срез", empty)})),
    36: ("STALE_MAP", (2, 3), 1, rec(("источник", source), ("доказательство", checked(proof_of("карта"),
                                                          lambda p: need(p["конец"][0] == "значение", "нет значения"))))),
    50: ("подача", (3,), 0, rec(("карта", height), ("запрос", reqkey), ("намерение", intent), ("разрешение", auth),
                                ("обращение", auth))),
    51: ("статус", (3,), 0, rec(("карта", height), ("запрос", reqkey), ("op_id", op_id), ("expiry", height1),
                                ("обращение", auth))),
    52: ("чтение среза", (3,), 0, rec(("карта", height), ("чтение", read_msg), ("разрешение", auth))),
    53: ("ответ записью", (3,), 1, confirm_of("BIND", "LINK", "DENY", "READ")),
    54: ("срез", (3,), 1, rec(("источник", source), ("позиция", position), ("корни", roots),
                               ("остатки", balances5))),
    55: ("отказ", (3,), 1, rec(("код", code({1: "IDEMPOTENCY_CONFLICT", 2: "отказ формы", 3: "отказ разрешения"})))),
    70: ("запрос истории", (4,), 0, rec(("комитет", label), ("h", height1))),
    71: ("история", (4,), 1, variant({1: ("блок", rec(("блок", block), ("сертификат", cert))),
                                      2: ("нет", rec(("голова", height)))})),
    72: ("запрос головы", (4,), 0, rec(("комитет", label))),
    73: ("голова", (4,), 1, variant({1: ("начало", empty), 2: ("голова", rec(("источник", source))), 3: ("не слежу", empty)})),
    74: ("вопрос источнику", (4,), 0, rec(("число", H), ("вопрос", question))),
    75: ("ответ источника", (4,), 1, rec(("сообщение", source_msg), ("подпись", B(3309)))),
    76: ("запрос точки назад", (4,), 0, rec(("номер", pos64))),
    77: ("точка", (4,), 1, variant({1: ("точка", confirm_of("POINT")), 2: ("нет", empty)})),
    78: ("запрос ключа", (4,), 0, rec(("комитет", label), ("h", height1), ("ключ", rootkey))),
    79: ("ключ", (4,), 1, variant({1: ("ключ", rec(("источник", source), ("доказательство", keyproof))),
                                   2: ("нет", rec(("голова", height)))})),
    94: ("пересылаемые данные", (5,), 0, rec(("пересылка", pos64), ("данные", relay_data))),
    110: ("запись адреса", (6,), 0, rec(("сообщение", addr_msg), ("подпись", B(3309)))),
    111: ("запрос пересылки", (6,), 0, rec(("сторона", code({1: "к узлу", 2: "от узла"})), ("узел", H),
                                           ("пересылка", pos64))),
    112: ("ответ о пересылке", (6,), 1, rec(("ответ", code({1: "согласие", 2: "отказ"})))),
}
# 37-39, 90-93 are absent from the table, hence refused like any unknown code.
env_head = rec(("wire_v", ver), ("chain_id", label), ("метод", code({k: v[0] for k, v in METHODS.items()})),
               ("номер", pos64), ("ответ на", opt(pos64)))
BY_NAME = {v[0]: v for v in METHODS.values()}


def check_reply(v):
    mode = BY_NAME[v["метод"]][2]
    need(not (mode == 1 and v["ответ на"] is None), "нет «ответ на»")
    need(not (mode == 0 and v["ответ на"] is not None), "лишний «ответ на»")


def env_read(r):
    v = env_head.read(r)
    check_reply(v)
    v["тело"] = BY_NAME[v["метод"]][3].read(r)
    return v


def env_write(v):
    check_reply(v)
    return env_head.write(v) + BY_NAME[v["метод"]][3].write(v["тело"])


envelope = C(env_read, env_write)


def decode_message(cls, data):
    need(cls in CLASS_MAX and len(data) <= CLASS_MAX[cls], "предел класса")
    if cls == 0:
        return hello.dec(data)
    v = envelope.dec(data)
    need(cls in BY_NAME[v["метод"]][1], "метод в чужом классе")
    return v


# ---------------- frames ----------------
def split(cls, msg):
    need(cls in CLASS_MAX and 1 <= len(msg) <= CLASS_MAX[cls], "предел класса")
    out = []
    for off in range(0, len(msg), CHUNK):
        d = msg[off:off + CHUNK]
        head = bytes([cls, 2 if off else 1]) + (b"" if off else len(msg).to_bytes(4, "big"))
        out.append(head + len(d).to_bytes(2, "big") + d)
    return out


class Assembler:
    def __init__(s):
        s.open = {}  # class -> [total, bytearray]; buffer grows with data, never preallocated

    def feed(s, stream):
        """whole frames only; returns [(class, message)]; .pending tells about unfinished ones"""
        r, out = R(stream), []
        while r.i < len(stream):
            cls, place = r.take(2)
            need(cls in CLASS_MAX, "класс")
            need(place in (1, 2), "место")
            if place == 1:
                need(cls not in s.open, "начало при незаконченном")
                total = u32.read(r)
                need(1 <= total <= CLASS_MAX[cls], "предел класса")
                s.open[cls] = [total, bytearray()]
            else:
                need(cls in s.open, "продолжение без начала")
            total, buf = s.open[cls]
            n = u16.read(r)
            need(1 <= n <= CHUNK, "длина куска")
            need(n <= total - len(buf), "данные сверх всего")
            need(n == min(CHUNK, total - len(buf)), "неполный кусок в середине")
            buf += r.take(n)
            if len(buf) == total:
                out.append((cls, bytes(buf)))
                del s.open[cls]
        return out


# ---------------- hashes, paths, signatures ----------------
def h(tag, data):
    return hashlib.sha256(bytes([tag]) + data).digest()


def genesis_id(g):
    return h(0x01, genesis.enc(g)).hex()


def node_id(key_hex, a=1):
    return h(0x04, bytes([a]) + bytes.fromhex(key_hex)).hex()


def block_id(hd):
    return h(0x30, header.enc(hd)).hex()


def body_hash(bd):
    return h(0x31, body.enc(bd)).hex()


def tree(leaves):
    if len(leaves) == 1:
        return leaves[0]
    k = 1
    while k * 2 < len(leaves):
        k *= 2
    return h(0x21, tree(leaves[:k]) + tree(leaves[k:]))


def path_root(leaf, m, n, sib):
    """RFC 9162 2.1.3.2 inclusion proof; neighbours are listed root to leaf"""
    need(m < n, "место вне записей")
    fn, sn, x = m, n - 1, leaf
    for p in reversed(sib):
        need(sn > 0, "лишний сосед")
        if fn & 1 or fn == sn:
            x = h(0x21, p + x)
            while not fn & 1 and fn:
                fn >>= 1
                sn >>= 1
        else:
            x = h(0x21, x + p)
        fn >>= 1
        sn >>= 1
    need(sn == 0, "мало соседей")
    return x


def check_path(hd, p):
    leaf = h(0x20, role.enc(p["запись"]))
    root = path_root(leaf, p["место"], hd["записей"], [bytes.fromhex(x) for x in p["соседи"]])
    j = h(0x22, bytes.fromhex(p["прежний хеш журнала"]) + u32.enc(hd["записей"]) + root)
    return j.hex() == hd["хеш журнала"] and p["запись"]["owner"] == hd["комитет"]


def check_keyproof(hd, v):
    key = rootkey.enc(v["ключ"])
    kp = h(0x10, key)
    end = v["конец"]
    if end[0] == "значение":
        x = h(0x12, kp + h(0x11, VALUES[v["ключ"][0]].enc(end[1])))
    elif end[0] == "пусто":
        x = bytes(32)
    else:
        other = bytes.fromhex(end[1]["путь"])
        need(other != kp, "чужой лист с тем же путём")
        x = h(0x12, other + bytes.fromhex(end[1]["хеш значения"]))
    bits = int.from_bytes(kp, "big")
    for i in reversed(range(len(v["соседи"]))):
        s = bytes.fromhex(v["соседи"][i])
        x = h(0x13, s + x if bits >> (255 - i) & 1 else x + s)
    if "позиция" in v["ключ"][1]:
        pos = position.enc(v["ключ"][1]["позиция"]).hex()
        want = [r["корень"] for r in v["корни"]["строки"] if r["начало"] <= pos < r["конец"]]
    else:
        want = [v["корни"]["служебное дерево"]]
    return want == [x.hex()] and h(0x14, roots.enc(v["корни"])).hex() == hd["корень"]


_vcache = {}


def verify(key_hex, sig_hex, msg):
    """ML-DSA-65 with ctx = ORVION, purpose (first byte of msg), algorithm (second).
    Everything goes to openssl through pipes: nothing is written to disk."""
    k = (key_hex, sig_hex, msg)
    if k not in _vcache:
        fds = []
        for data in (bytes.fromhex("308207b2300b0609608648016503040312038207a100" + key_hex), bytes.fromhex(sig_hex)):
            r_, w_ = os.pipe()                              # far below the pipe buffer
            os.write(w_, data)
            os.close(w_)
            fds.append(r_)
        key_, sig_ = (f"/dev/fd/{n}" for n in fds)          # the only absolute path: a POSIX device
        p = subprocess.run(["openssl", "dgst", "-verify", key_, "-keyform", "DER", "-signature", sig_, "-sigopt",
                            f"hexcontext-string:{(b'ORVION' + msg[:2]).hex()}"],
                           input=msg, capture_output=True, pass_fds=fds)
        for n in fds:
            os.close(n)
        _vcache[k] = p.returncode == 0
    return _vcache[k]


# ---------------- registry state (#keys) ----------------
def initial_state(g):
    gid = genesis_id(g)
    st = {("комитет", c["комитет"]): {"epoch": 0, "состав": c["состав"], "начало": gid, "время": g["время"],
                                      "первая": 1, "снимок": None} for c in g["комитеты"]}
    st[("реестр",)] = {"точка": 0, "высота": 0, "rules_v": 1, "заморозка": None}
    st[("карта",)] = {"номер": 0, "строки": g["карта"]}
    return st


def apply_record(st, history, reg, record, at, time_block):
    """one registry record executed in a block of height `at`; history: {(committee, plan number): PLAN}"""
    kind, f = record["содержание"]
    r = st[("реестр",)]
    if kind == "PLAN":
        history[(f["комитет"], f["номер"])] = f
        st[("план", f["комитет"])] = {"вид": f["вид"], "номер": f["номер"], "состояние": "план", "высота": at}
    elif kind == "READY":
        st[("план", f["комитет"])] = {**st[("план", f["комитет"])], "состояние": "готовность", "высота": at}
    elif kind == "HANDOVER":
        com = f["комитет"]
        plan = history[(com, st[("план", com)]["номер"])]
        snap_h = r["заморозка"] if com == reg else f["h"]       # read f before the freeze is cleared
        st[("комитет", com)] = {**st[("комитет", com)], "epoch": plan["epoch"], "состав": plan["состав"],
                                "время": time_block, "первая": f["h"] + 1, "снимок": {"h": snap_h, "хеш": f["снимок"]}}
        st[("план", com)] = {**st[("план", com)], "состояние": "передан", "высота": at}
        if com == reg:
            st[("реестр",)] = {**r, "заморозка": None}
    elif kind == "POINT":
        st[("реестр",)] = {**r, "точка": f["номер"], "высота": at}
    elif kind == "FREEZE":
        st[("реестр",)] = {**r, "заморозка": at}
    elif kind == "CANCEL":
        st[("реестр",)] = {**r, "заморозка": None}
        st[("план", reg)] = {**st[("план", reg)], "состояние": "отменён", "высота": at}
        st[("комитет", reg)] = {**st[("комитет", reg)], "время": time_block}
    else:
        raise Bad("не запись реестра")


def key_bytes(k):
    return rootkey.enc([k[0], {"комитет": k[1]} if len(k) > 1 else {}])


def service_root(st):
    """service tree from the state: empty subtree is zeros, a lone leaf is the subtree"""
    leaves = []
    for k in st:
        p = h(0x10, key_bytes(k))
        leaves.append((int.from_bytes(p, "big"), h(0x12, p + h(0x11, VALUES[k[0]].enc(st[k])))))

    def node(ls, depth):
        if not ls:
            return bytes(32)
        if len(ls) == 1:
            return ls[0][1]
        bit = 255 - depth
        return h(0x13, node([x for x in ls if not x[0] >> bit & 1], depth + 1) +
                 node([x for x in ls if x[0] >> bit & 1], depth + 1))
    return node(leaves, 0)


# ---------------- checks ----------------
import re, struct, time

KINDS = {"genesis": genesis, "запись роли": role, "вход готовности": inputs, "доказательство ключа": keyproof,
         "приветствие": hello, "подтверждение пары": hello}
N = {"checks": 0, "errors": 0}


def check(ok, what):
    N["checks"] += 1
    if not ok:
        N["errors"] += 1
        if N["errors"] <= 60:
            print("ОШИБКА:", what)


def rejects(fn, what):
    try:
        fn()
        check(False, "принято: " + what)
    except Bad:
        check(True, what)
    except Exception as e:
        check(False, f"{what}: {type(e).__name__} {e}")


def diff(mine, theirs, at):
    """differences between my decoded value and the sample's «поля»"""
    if isinstance(theirs, str) and (m := re.match(r"(\d+) байт, SHA-256 (\w+)$", theirs)):
        ok = isinstance(mine, str) and len(mine) == 2 * int(m[1]) and hashlib.sha256(bytes.fromhex(mine)).hexdigest() == m[2]
        return [] if ok else [f"{at}: длинные байты"]
    if isinstance(mine, dict) and isinstance(theirs, dict):
        out = [f"{at}: поля {sorted(set(mine) ^ set(theirs))}"] if set(mine) != set(theirs) else []
        return out + [d for k in mine if k in theirs for d in diff(mine[k], theirs[k], f"{at}.{k}")]
    if isinstance(mine, list) and isinstance(theirs, list) and len(mine) == len(theirs):
        return [d for i, (a, b) in enumerate(zip(mine, theirs)) if not (a == {} and b in (None, {}))
                for d in diff(a, b, f"{at}[{i}]")]
    return [] if mine == theirs and type(mine) is type(theirs) else [f"{at}: моё {str(mine)[:60]!r}, в образце {str(theirs)[:60]!r}"]


def walk(v, ctx=None):
    """every dict / variant inside a value, with the nearest block header"""
    if isinstance(v, dict):
        ctx = v.get("заголовок", ctx)
        yield v, ctx
        for x in v.values():
            yield from walk(x, ctx)
    elif isinstance(v, list):
        yield v, ctx
        for x in v:
            yield from walk(x, ctx)


class Msg:
    def __init__(s, name, b, cls, codec):
        s.name, s.b, s.cls, s.codec = name, b, cls, codec

    def decode(s, b):
        return decode_message(s.cls, b) if s.cls is not None else s.codec.dec(b)

    def marks(s):
        r = R(s.b)
        (envelope if s.cls else hello if s.cls == 0 else s.codec).read(r)
        return r.marks


def damage(m, seen_tables):
    b = m.b
    cuts = range(len(b)) if len(b) <= 700 else sorted({*range(64), *range(len(b) - 64, len(b)), *range(0, len(b), len(b) // 97)})
    marks = m.marks()
    cuts = sorted({*cuts, *[x[1] for x in marks[::max(1, len(marks) // 100)]]})
    for n in cuts:
        rejects(lambda: m.decode(b[:n]), f"{m.name}: обрыв на {n}")
    rejects(lambda: m.decode(b + b"\0"), f"{m.name}: лишний байт")
    done = {}
    for mk in marks:
        kind, pos = mk[0], mk[1]
        key = (kind,) + mk[2:]
        done[key] = done.get(key, 0) + 1
        if done[key] > 2:
            continue
        if kind == "code":
            table = mk[2]
            if table not in seen_tables:
                seen_tables.add(table)
                bad = [c for c in range(256) if c not in table]
            else:
                bad = [c for c in (0, max(table) + 1, 255) if c not in table and c < 256]
            for c in bad:
                rejects(lambda: m.decode(b[:pos] + bytes([c]) + b[pos + 1:]), f"{m.name}: код {c} на {pos}")
        else:
            w, lo, hi = mk[2:]
            for x in (lo - 1, hi + 1):
                if 0 <= x < 1 << 8 * w:
                    rejects(lambda: m.decode(b[:pos] + x.to_bytes(w, "big") + b[pos + w:]),
                            f"{m.name}: число {x} вне [{lo},{hi}] на {pos}")


def frame_checks(messages):
    for c, lim in CLASS_MAX.items():
        big = bytes(range(256)) * (lim // 256)
        check(len(big) == lim and Assembler().feed(b"".join(split(c, big))) == [(c, big)], f"предел класса {c}")
        check(all(len(f) <= 16384 for f in split(c, big)), "кусок не больше 16384")
        rejects(lambda: split(c, big + b"x"), "разрезать предел+1")
        # start header alone: must fail on the limit, not on missing data
        for total in (lim + 1, 0, 2**32 - 1):
            try:
                Assembler().feed(bytes([c, 1]) + total.to_bytes(4, "big"))
                check(False, "всего вне предела принято")
            except Bad as e:
                check(str(e) == "предел класса", f"класс {c} всего {total}: {e}")
    for m in messages:
        fr = split(m.cls, m.b)
        check(Assembler().feed(b"".join(fr)) == [(m.cls, m.b)], "сборка " + m.name)
    parts = {c: split(c, bytes([c]) * min(CLASS_MAX[c], 40000)) for c in CLASS_MAX}
    stream = b"".join(parts[c][i] for i in range(3) for c in (3, 0, 6, 1, 5, 2, 4) if i < len(parts[c]))
    got = Assembler().feed(stream)
    check(sorted(got) == sorted((c, bytes([c]) * 40000) for c in CLASS_MAX), "чередование классов")
    a, b, c = split(1, b"\5" * 40000)

    def fr(cls, place, total, data, n=None):
        head = bytes([cls, place]) + (total.to_bytes(4, "big") if total is not None else b"")
        return head + (len(data) if n is None else n).to_bytes(2, "big") + data
    bad = {
        "начало при незаконченном": a + a, "продолжение без начала": b, "продолжение после конца": a + b + c + c,
        "сверх всего в начале": fr(1, 1, 5, b"123456"), "сверх всего в продолжении": a + b + fr(1, 2, None, b"x" * 7617),
        "короткий в начале": fr(1, 1, 20000, b"x" * 100), "короткий в середине": a + fr(1, 2, None, b"x" * 100),
        "короткий последний": a + b + fr(1, 2, None, b"x" * 7000), "длина 0": fr(1, 1, 5, b""),
        "длина 16377": fr(1, 1, 20000, b"x" * 16377), "класс 7": fr(7, 1, 1, b"x"), "место 0": fr(1, 0, None, b"x"),
        "место 3": fr(1, 3, None, b"x"), "обрыв куска": a[:-1], "обрыв заголовка": a[:5],
        "длинное продолжение": a + fr(1, 2, None, b"x" * 16380),
    }
    for name, s in bad.items():
        rejects(lambda: Assembler().feed(s), name)


def main(d2, sample_path):
    t0 = time.time()
    core = json.load(open(os.path.join(d2, "format-samples.json")))
    core_kinds = {'намерение': intent, 'op_id': op_id, 'request_id': request_id, 'ключ запроса': reqkey,
                  'привязка': binding, 'разрешение': auth, 'запись роли': role, 'тело блока': body,
                  'заголовок блока': header, 'предложение': signed_prop, 'голос': signed_vote, 'набор подписей': sigset,
                  'сертификат раунда': round_cert, 'подтверждение по X': confirm, 'ключ корня': rootkey,
                  'доказательство ключа': keyproof, 'корни комитета': roots}
    for n, s in core["образцы"].items():
        if s["вид"] in core_kinds:          # node journal is not part of format-net
            c, b = core_kinds[s["вид"]], bytes.fromhex(s["hex"])
            check(c.enc(c.dec(b)) == b, "ядро " + n)

    data = json.load(open(sample_path))
    common = data["общее"]
    messages, values = [], {}
    for name, s in data["образцы"].items():
        b = bytes.fromhex(s["hex"])
        k = s["вид"]
        cls = int(k[-1]) if k.startswith("сообщение К") else 0 if k in ("приветствие", "подтверждение пары") else None
        m = Msg(name, b, cls, KINDS.get(k))
        check(len(b) == s["длина"], name + ": длина")
        try:
            v = m.decode(b)
            enc = (envelope if cls else m.codec if cls is None else hello).enc(v)
        except Bad as e:
            check(False, f"{name}: отказ {e}")
            continue
        check(enc == b, name + ": запись байтов")
        # naming only: how the sample file nests «поля» (bytes are compared above)
        shown = v
        if cls == 0:
            shown = {"вид": "подтверждение" if v[0] == "подтверждение пары" else v[0], **v[1]}
        elif cls:
            body_ = v["тело"]
            if v["метод"] == "тело блока":
                body_ = body_["блок"]
            elif v["метод"] in ("отказ", "ответ о пересылке"):
                body_ = next(iter(body_.values()))
            elif v["метод"] == "точка" and body_[0] == "точка":
                body_ = ["точка", {"подтверждение": body_[1]}]
            shown = {**v, "тело": body_}
        ds = diff(shown, s["поля"], name)
        check(not ds, "; ".join(ds[:6]))
        messages.append(m)
        values[name] = v

    # IDs
    g = values["genesis"]
    gid = genesis_id(g)
    check(gid == common["genesis ID"], "genesis ID")
    check(node_id(common["ключ узла KA 0"]) == common["ID узла KA 0"], "ID узла")
    check(h(0x02, b"\1" + bytes.fromhex(common["ключ права A"])).hex() == common["право A"], "право A")

    comps = {}
    for c in g["комитеты"]:
        comps[(c["комитет"], 0)] = c["состав"]
    plans = {(p["комитет"], p["номер"]): p["состав"] for p in g["планы"]}
    for name, v in values.items():
        for x, _ in walk(v):
            if isinstance(x, list) and len(x) == 2 and x[0] == "PLAN":
                p = x[1]
                check(plans.get((p["комитет"], p["номер"])) == p["состав"], name + ": состав плана = genesis")
                comps[(p["комитет"], p["epoch"])] = p["состав"]
    for key, keys in common["валидаторы"].items():
        com, ep = key.split()
        check([x["ключ голоса"] for x in comps.get((com, int(ep)), [])] == keys, f"валидаторы {key}")

    headers = {}
    for v in values.values():
        for x, _ in walk(v):
            if isinstance(x, dict) and "хеш тела" in x:
                headers[block_id(x)] = x
    check(common["ID точки 1"] in headers, "ID точки 1 = ID блока с записью POINT")

    def val_key(com, ep, i):
        s = comps.get((com, ep))
        return s[i]["ключ голоса"] if s and i < len(s) else None

    nsig = {}

    def vsig(tag, key, sig, msg, what):
        nsig[tag] = nsig.get(tag, 0) + 1
        check(key is not None and verify(key, sig, msg), what + f": подпись {tag:02x}")

    def ready_bytes(x, place):
        return ready_msg.enc({"вид": "готовность", "алгоритм": x["алгоритм"], "genesis_id": place["genesis_id"],
                              "chain_id": place["chain_id"], "комитет": x["комитет"], "epoch": x["epoch"],
                              "rules_v": place["rules_v"], "h": x["h"], "план": x["номер"], "блок": x["блок"],
                              "снимок": x["снимок"]})

    gidb = bytes.fromhex(gid)
    net = {"genesis_id": gid, "chain_id": g["chain_id"], "rules_v": 1}
    for name, v in values.items():
        for x, hd in walk(v):
            if isinstance(x, list):
                if len(x) == 2 and x[0] == "готовность" and isinstance(x[1], dict) and "подписи" in x[1]:
                    y = x[1]
                    for s in y["подписи"]:
                        vsig(0x83, val_key(y["комитет"], y["epoch"], s["номер"]), s["подпись"],
                             ready_bytes(y, hd or net), name)
                continue
            if "сообщение" in x and "подпись" in x:
                msg = x["сообщение"]
                t = msg["вид"]
                if t in ("предголос", "голос", "предложение"):
                    c = prop_msg if t == "предложение" else vote_msg
                    vsig({"предложение": 0x80, "предголос": 0x81, "голос": 0x82}[t],
                         val_key(msg["комитет"], msg["epoch"], x["номер"]), x["подпись"], c.enc(msg), name)
                elif t == "готовность":
                    vsig(0x83, val_key(msg["комитет"], msg["epoch"], x["номер"]), x["подпись"], ready_msg.enc(msg), name)
                elif t == "адрес":
                    vsig(0x86, msg["ключ"], x["подпись"], addr_msg.enc(msg), name)
                elif t == "источник":
                    vsig(0x87, common["ключ источника"], x["подпись"], source_msg.enc(msg), name)
            if "подписи" in x and "версия" in x:
                for s in x["подписи"]:
                    kind = s.get("вид", x.get("вид"))
                    vm = {"вид": kind, "алгоритм": x["алгоритм"], **{k: x[k] for k in
                          ("genesis_id", "chain_id", "комитет", "epoch", "rules_v", "h", "r")},
                          "за": s["за"] if "за" in s else x["блок"]}
                    vsig(0x81 if kind == "предголос" else 0x82, val_key(x["комитет"], x["epoch"], s["номер"]),
                         s["подпись"], vote_msg.enc(vm), name)
            if "разрешение" in x and "чтение" in x:
                a, rm = x["разрешение"], x["чтение"]
                vsig(0x88, a["ключ"], a["подпись"], read_msg.enc(rm), name)
                check(h(0x02, bytes([a["алгоритм"]]) + bytes.fromhex(a["ключ"])).hex() == rm["позиция"]["право"],
                      name + ": ключ чтения = право")
                check(rm["genesis_id"] == gid, name + ": genesis в чтении")
            if "обращение" in x:
                a = x["обращение"]
                if "намерение" in x:
                    it = intent.enc(x["намерение"])
                    d = x["разрешение"]
                    vsig(0x84, d["ключ"], d["подпись"], bytes([0x84, d["алгоритм"]]) + gidb + it, name)
                    xid = position.enc({"код": 1, "право": x["намерение"]["source"]}) + h(0x03, gidb + it)
                    exp = x["намерение"]["expiry"]
                else:
                    xid, exp = op_id.enc(x["op_id"]), x["expiry"]
                vsig(0x85, a["ключ"], a["подпись"],
                     bytes([0x85, a["алгоритм"]]) + gidb + reqkey.enc(x["запрос"]) + xid + u64.enc(exp), name)
            # hashes, paths, proofs
            if "заголовок" in x and "сертификат" in x or "блок" in x and "сертификат" in x:
                hh = x["заголовок"] if "заголовок" in x else x["блок"]["заголовок"]
                ct = x["сертификат"]
                check(ct["блок"] == block_id(hh), name + ": блок сертификата")
                check(all(ct[k] == hh[k] for k in ("genesis_id", "chain_id", "комитет", "epoch", "rules_v", "h")),
                      name + ": место сертификата")
                w = comps.get((ct["комитет"], ct["epoch"]), [])
                got = sum(w[s["номер"]]["вес"] for s in ct["подписи"] if s["номер"] < len(w))
                check(3 * got > 2 * sum(y["вес"] for y in w), name + ": вес сертификата")
                check(hh["genesis_id"] == gid, name + ": genesis заголовка")
            if "заголовок" in x and "тело" in x:
                hh, bd = x["заголовок"], x["тело"]
                check(body_hash(bd) == hh["хеш тела"], name + ": хеш тела")
                check(len(bd["записи"]) == hh["записей"], name + ": число записей")
                leaves = [h(0x20, role.enc(z)) for z in bd["записи"]]
                prev = [p["прежний хеш журнала"] for y in values.values() for p, ph in walk(y)
                        if isinstance(p, dict) and "прежний хеш журнала" in p and p["запись"] in bd["записи"]]
                for pv in set(prev):
                    check(h(0x22, bytes.fromhex(pv) + u32.enc(len(leaves)) + tree(leaves)).hex() == hh["хеш журнала"],
                          name + ": хеш журнала тела")
            if "путь" in x and "источник" in x and isinstance(x["источник"], dict):
                check(check_path(x["источник"]["заголовок"], x["путь"]), name + ": путь до записи")
            if "доказательство" in x:
                check(check_keyproof(x["источник"]["заголовок"], x["доказательство"]), name + ": доказательство")
            if "остатки" in x and "источник" in x:
                for n_, part in zip(("free", "reserved", "order_reserved", "pledged", "accrued_fee"), x["остатки"]):
                    p = {"ключ": ["остаток", {"позиция": x["позиция"], "имя": n_}], "корни": x["корни"], **part}
                    check(check_keyproof(x["источник"]["заголовок"], p), name + ": остаток")
        if name.startswith("доказательство"):
            check(any(check_keyproof(hh, v) for hh in headers.values()),
                  name + ": нет заголовка образцов с этим корнем и путём")
    # input paths inside block bodies
    for name, v in values.items():
        for x, _ in walk(v):
            if isinstance(x, dict) and "источники" in x and "входы" in x:
                for kind, inp in x["входы"]:
                    if kind == "подтверждение":
                        check(check_path(x["источники"][inp["источник"]]["заголовок"], inp["путь"]), name + ": путь входа")

    # damage
    seen = set()
    for m in messages:
        damage(m, seen)

    # method class, «ответ на», reserved codes, record kind, field links
    for m in messages:
        if m.cls:
            meth = values[m.name]["метод"]
            for c in CLASS_MAX:
                if c not in BY_NAME[meth][1]:
                    rejects(lambda: decode_message(c, m.b), f"{m.name}: класс {c}")
            v = values[m.name]
            flipped = {**v, "ответ на": None if v["ответ на"] is not None else 1}
            raw = env_head.enc(flipped) + BY_NAME[meth][3].enc(v["тело"])
            if BY_NAME[meth][2] == 2:
                check(decode_message(m.cls, raw) == flipped, m.name + ": «можно»")
            else:
                rejects(lambda: decode_message(m.cls, raw), m.name + ": «ответ на» наоборот")
    for num_ in (37, 38, 39, 90, 91, 92, 93):
        check(num_ not in METHODS, f"занятый метод {num_}")
    k2 = [m for m in messages if m.cls == 2 and values[m.name]["метод"] not in ("перегрузка", "PENDING", "STALE_MAP")]
    for m in k2:
        v = values[m.name]
        kind = v["тело"]["итог" if v["метод"] == "итог" else "подтверждение"]["путь"]["запись"]["содержание"][0]
        allowed = {30: ("BIND",), 31: ("PREPARE", "REFUSE"), 32: ("PREPARE", "REFUSE"), 33: ("RESULT",), 34: ("APPLY",)}
        at = 2 + 1 + len(v["chain_id"])
        for c, kinds in allowed.items():
            raw = m.b[:at] + bytes([c]) + m.b[at + 1:]
            if kind not in kinds:
                rejects(lambda: decode_message(2, raw), f"{m.name}: метод {c} с записью {kind}")
    for name, v in values.items():
        t = v.get("тело", {}) if isinstance(v, dict) else {}
        head = env_head.enc(v) if "метод" in t or isinstance(v, dict) and "метод" in v else None
        if head is None:
            continue
        if v.get("метод") in ("кворум предголосов", "сертификат высоты"):
            other = "голос" if t["вид"] == "предголос" else "предголос"
            rejects(lambda: decode_message(1, head + sigset.enc({**t, "вид": other})), name + ": чужой вид набора")
        if v.get("метод") == "нарушение":
            a, b = t[1]["первое"], t[1]["второе"]
            c = signed_prop if t[0] == "предложения" else signed_vote
            for why, x, y in (("порядок", b, a), ("то же", a, a)):
                rejects(lambda: decode_message(1, head + bytes([1 if t[0] == "предложения" else 2]) + c.enc(x) + c.enc(y)),
                        f"{name}: {why}")
    for why, change in (("порядок комитетов", {"комитеты": g["комитеты"][::-1]}),
                        ("порядок планов", {"планы": g["планы"][::-1]}),
                        ("порядок прав", {"остатки": g["остатки"][::-1]}),
                        ("разрыв карты", {"карта": g["карта"][1:]})):
        bad = {**g, **change}
        if bad == g or why == "порядок прав" and len(g["остатки"]) < 2:
            continue
        rejects(lambda: genesis.enc(bad), why)
        fields = ["версия", "chain_id", "время", "rules_v", "реестр", "комитеты", "карта", "остатки", "планы"]
        raw = b"".join(_raw_field(f, bad[f]) for f in fields)
        rejects(lambda: genesis.dec(raw), why + " (чтение)")
    rejects(lambda: genesis.dec(bytes(GENESIS_MAX + 1)), "genesis > 16 МиБ")
    bl = values["К1 тело блока"]["тело"]["блок"]
    one = len(role.enc(bl["тело"]["записи"][-1]))
    big = {**bl["тело"], "записи": bl["тело"]["записи"] + [bl["тело"]["записи"][-1]] * (BLOCK_MAX // one + 1)}
    v = values["К1 тело блока"]
    rejects(lambda: decode_message(1, env_head.enc(v) + header.enc(bl["заголовок"]) + body.enc(big)), "блок > 983040")

    # signed bytes 83, 86, 87, 88: every field
    for name, codec, keyf in (("К1 готовность", ready_msg, None), ("К6 запись адреса", addr_msg, None),
                              ("К4 ответ: точка", source_msg, None), ("К4 ответ: сеть стоит", source_msg, None),
                              ("К4 ответ: время", source_msg, None), ("К4 ответ: нет такой точки", source_msg, None),
                              ("К3 чтение среза, новый", read_msg, None),
                              ("К3 чтение среза, одна сторона", read_msg, None)):
        t = values[name]["тело"]
        if codec is read_msg:
            msg, key, sig = t["чтение"], t["разрешение"]["ключ"], t["разрешение"]["подпись"]
        else:
            msg, sig = t["сообщение"], t["подпись"]
            key = msg.get("ключ") or common["ключ источника"]
            if codec is ready_msg:
                key = val_key(msg["комитет"], msg["epoch"], t["номер"])
        raw = codec.enc(msg)
        check(verify(key, sig, raw), name + ": исходная подпись")
        for f in msg:
            x = msg[f]
            if f in ("вид", "алгоритм", "rules_v"):
                y = None
            elif isinstance(x, int):
                y = x + 1
            elif f == "ip" or isinstance(x, str):
                y = ("B" if x[0] != "B" else "C") + x[1:] if f == "chain_id" or f == "комитет" else x[:-1] + ("0" if x[-1] != "0" else "1")
            elif f == "позиция":
                y = {**x, "право": "00" * 32}
            elif f == "адреса":
                y = x[::-1] if len(x) > 1 else [["ретранслятор", {"узел": "00" * 32}]]
            elif f == "вопрос":
                y = ["время" if x[0] != "время" else "сеть стоит", {}]
            elif f == "срез":
                y = ["новый" if x[0] != "новый" else "одна сторона", {}]
            else:  # ответ
                y = [x[0], {k: z + 1 if isinstance(z, int) else "00" * 32 for k, z in x[1].items()}]
            if y is None:
                at = 0 if f == "вид" else 1 if f == "алгоритм" else 2 + 32 + len(label.enc(msg["chain_id"]) + label.enc(msg["комитет"])) + 8 + 1
                changed = raw[:at] + bytes([raw[at] ^ 2]) + raw[at + 1:]
                rejects(lambda: codec.dec(changed), f"{name}: поле {f}")
            else:
                changed = codec.enc({**msg, f: y})
            check(changed != raw and not verify(key, sig, changed), f"{name}: подпись пережила правку поля {f}")

    # 87: every other question must break the signature
    for name, v in values.items():
        if isinstance(v, dict) and v.get("метод") == "ответ источника":
            msg, sig = v["тело"]["сообщение"], v["тело"]["подпись"]
            for q in (["последняя точка", {}], ["точка", {"номер": 1}], ["точка", {"номер": 2}], ["время", {}],
                      ["сеть стоит", {}]):
                if q != msg["вопрос"]:
                    check(not verify(common["ключ источника"], sig, source_msg.enc({**msg, "вопрос": q})),
                          f"{name}: подмена вопроса на {q}")
    # chunk stream from «общее»
    stream = common["поток кусков"]
    got = Assembler().feed(bytes.fromhex(stream["hex"]))
    check([[c, len(b), hashlib.sha256(b).hexdigest()] for c, b in got] == stream["сообщения"], "поток кусков")
    for c, b in got:
        v = decode_message(c, b)
        check(envelope.enc(v) == b, f"поток: сообщение К{c}")
    check(split(got[0][0], got[0][1])[0] in bytes.fromhex(stream["hex"]), "поток: кусок К1 внутри")
    big_ = split(got[1][0], got[1][1])
    check(len(big_) == 2 and big_[0] + split(*got[0])[0] + big_[1] == bytes.fromhex(stream["hex"]), "поток: те же куски")
    state_checks(values, g, headers, common["ход реестра"])

    frame_checks([m for m in messages if m.cls is not None])
    print("подписи по назначениям:", {f"{k:02x}": n for k, n in sorted(nsig.items())})
    print(f"проверок {N['checks']}, ошибок {N['errors']}, {time.time() - t0:.1f} с")
    return 1 if N["errors"] else 0


def state_checks(values, g, headers, course):
    """registry state from genesis, replayed over «ход реестра»"""
    reg = g["реестр"]

    def committee_root(st):
        return h(0x14, roots.enc({"строки": [], "служебное дерево": service_root(st).hex()})).hex()

    def check_values(st, what):
        for k in st:
            b = VALUES[k[0]].enc(st[k])
            check(VALUES[k[0]].dec(b) == st[k], f"{what}: значение {k}")

    st, hist, after, used = initial_state(g), {}, {}, set()
    for step in course:
        for name in step["записи"]:
            apply_record(st, hist, reg, values[name], step["высота"], step["время"])
            used.add(name)
        check_values(st, f"высота {step['высота']}")
        after[step["высота"]] = (dict(st), dict(hist))
        same = committee_root(st) == step["корень"]
        check(same, f"корень на высоте {step['высота']}")
        print(f"высота {step['высота']}: корень {'совпал' if same else 'НЕ совпал'}")
    records = {n for n in values if n.startswith("запись ") and n not in ("запись CLOSE", "запись CANCEL")
               and "содержание" in values[n]}
    check(used == records, f"ход реестра и записи реестра: {used ^ records}")

    seen = set()
    for hd in headers.values():
        if hd["комитет"] == reg:
            past = [x for x in after if x <= hd["h"]]
            seen.add(hd["h"])
            check(bool(past) and committee_root(after[max(past)][0]) == hd["корень"], f"корень заголовка h={hd['h']}")
    print("заголовки реестра в сообщениях, высоты:", sorted(seen))

    first = course[0]["высота"]
    for n, p in values.items():
        if n.startswith("доказательство: "):
            key = (p["ключ"][0], *p["ключ"][1].values())
            check(p["конец"] == ["значение", after[first][0][key]], n + ": значение из состояния")
            check(p["корни"]["служебное дерево"] == service_root(after[first][0]).hex(), n + ": корень дерева")

    # CANCEL is not part of the course: apply it to the state after height 12
    before, hist = after[12]
    st, t = dict(before), g["время"] + 313_000
    apply_record(st, dict(hist), reg, values["запись CANCEL"], 313, t)
    check_values(st, "CANCEL")
    changed = {k: {f: v for f, v in st[k].items() if before[k][f] != v} for k in st if st[k] != before[k]}
    check(changed == {("реестр",): {"заморозка": None}, ("план", reg): {"состояние": "отменён", "высота": 313},
                      ("комитет", reg): {"время": t}}, "CANCEL: изменённые ключи")
    check(values["запись CANCEL"]["содержание"][1]["заморозка"] == before[("реестр",)]["заморозка"],
          "CANCEL: высота заморозки")
    for k, v in changed.items():
        print("CANCEL", " ".join(k), v)


def _raw_field(name, v):
    """encode one genesis field without the writer's limits, to feed the reader bad input"""
    if name in ("версия", "rules_v"):
        return u16.enc(v)
    if name in ("chain_id", "реестр"):
        return label.enc(v)
    if name == "время":
        return u64.enc(v)
    item = {"комитеты": rec(("комитет", label), ("состав", committee_set)), "карта": map_row,
            "остатки": rec(("право", H), ("сумма", money1)),
            "планы": rec(("вид", plan_kind), ("комитет", label), ("номер", pos64), ("состав", committee_set))}[name]
    return u32.enc(len(v)) + b"".join(item.enc(x) for x in v)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1], sys.argv[2]))
