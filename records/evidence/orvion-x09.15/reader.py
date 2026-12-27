#!/usr/bin/env python3
"""Second reader of docs/d2/format-move.md. Usage: python3 reader.py move-samples.json"""
import copy, functools, hashlib, json, subprocess, sys, tempfile

U = 999_999_999_999          # upper limit of every u64 but time and the head field of total bytes
TMAX = 253_402_300_799_999
PART = 983_040
ZERO = bytes(32)
checks, errors = 0, []


def check(cond, what):
    global checks
    checks += 1
    if not cond:
        errors.append(what)


class Bad(Exception):
    """form refusal"""


class Cross(Bad):
    """refusal by a relation between fields"""


def rejected(fn):
    try:
        fn()
    except Bad:
        return True
    return False


def need(c, m):
    if not c:
        raise Cross(m)


def H(p, data):
    return hashlib.sha256(bytes([p]) + data).digest()


# ---------- codec ----------
class R:
    def __init__(self, b):
        self.b, self.i, self.nums, self.codes = b, 0, [], []

    def take(self, n):
        if self.i + n > len(self.b):
            raise Bad("short")
        v = self.b[self.i:self.i + n]
        self.i += n
        return v


class T:
    def __init__(self, rd, wr):
        self.rd, self.wr = rd, wr

    def read(self, b):
        r = R(b)
        v = self.rd(r)
        if r.i != len(b):
            raise Bad("extra bytes")
        return v

    def write(self, v):
        out = bytearray()
        self.wr(v, out)
        return bytes(out)


def num(width, lo=0, hi=None):
    hi = 256 ** width - 1 if hi is None else hi

    def rd(r):
        r.nums.append((r.i, width, lo, hi))
        v = int.from_bytes(r.take(width), "big")
        if not lo <= v <= hi:
            raise Bad("number")
        return v
    return T(rd, lambda v, o: o.extend(v.to_bytes(width, "big")))


u64, pos64, time_ = num(8, 0, U), num(8, 1, U), num(8, 0, TMAX)
ver = num(2, 1, 1)
alg = num(1, 1, 1)


def raw(n):
    def wr(v, o):
        assert len(v) == n
        o.extend(v)
    return T(lambda r: r.take(n), wr)


B32, B33, KEY, SIG = raw(32), raw(33), raw(1952), raw(3309)


def lab_rd(r):
    n = num(1, 1, 32).rd(r)
    s = r.take(n)
    ok = lambda c: 65 <= c <= 90
    if not (ok(s[0]) and all(ok(c) or 48 <= c <= 57 or c == 95 for c in s[1:])):
        raise Bad("label")
    return s.decode()


lab = T(lab_rd, lambda v, o: (o.append(len(v)), o.extend(v.encode())))


def code(table):
    """table: {byte: name}"""
    back = {v: k for k, v in table.items()}

    def rd(r):
        r.codes.append((r.i, set(table)))
        c = r.take(1)[0]
        if c not in table:
            raise Bad("code")
        return table[c]
    return T(rd, lambda v, o: o.append(back[v]))


def rec(*fields, rule=None):
    def rd(r):
        v = {}
        for n, t in fields:
            v[n] = t.rd(r)
        if rule:
            rule(v)
        return v

    def wr(v, o):
        for n, t in fields:
            t.wr(v[n], o)
    return T(rd, wr)


def var(cases):
    """cases: {byte: (name, T)}; value is [name, value]"""
    c = code({k: n for k, (n, _) in cases.items()})
    by = {n: t for n, t in cases.values()}

    def rd(r):
        n = c.rd(r)
        return [n, by[n].rd(r)]

    def wr(v, o):
        c.wr(v[0], o)
        by[v[0]].wr(v[1], o)
    return T(rd, wr)


def opt(t):
    def rd(r):
        r.codes.append((r.i, {0, 1}))
        c = r.take(1)[0]
        if c > 1:
            raise Bad("optional")
        return t.rd(r) if c else None

    def wr(v, o):
        o.append(0 if v is None else 1)
        if v is not None:
            t.wr(v, o)
    return T(rd, wr)


def lst(t, lo, hi, key=None, width=4):
    def rd(r):
        n = num(width, lo, hi).rd(r)
        v = []
        for _ in range(n):
            v.append(t.rd(r))
            if key and len(v) > 1 and not key(v[-2]) < key(v[-1]):
                raise Bad("order")
        return v

    def wr(v, o):
        o.extend(len(v).to_bytes(width, "big"))
        for x in v:
            t.wr(x, o)
    return T(rd, wr)


def lazy(f):
    return T(lambda r: f().rd(r), lambda v, o: f().wr(v, o))


empty = rec()

# ---------- core types ----------
position = rec(("код", num(1, 1, 1)), ("право", B32))
opid = rec(("позиция", position), ("связь", B32))
request = rec(("позиция", position), ("случайная часть", raw(16)))
reqkey = rec(("chain_id", lab), ("authority", B32), ("method", code({1: "подача", 2: "статус"})), ("request_id", request))
intent = rec(("chain_id", lab), ("intent_v", ver), ("kind", code({1: "TRANSFER"})), ("source", B32), ("recipient", B32),
             ("amount", pos64), ("expiry", pos64), ("replay_key", raw(16)), ("fee_limit", u64),
             ("priority", code({1: "Economy", 2: "Standard", 3: "Priority"})), ("mode", code({1: "MODEL"})), ("protection_v", ver))
binding = rec(("op_id", opid), ("намерение", intent), ("rules_v", ver), ("epoch", u64), ("bound_map", u64),
              ("members", lst(lab, 1, 2)), ("decider", lab), ("fee", u64), ("fee_base", u64))
side = code({1: "отправитель", 2: "получатель"})
REASONS = {1: "REPLAY", 2: "CONFLICT", 3: "INSUFFICIENT", 4: "RECIPIENT", 5: "LIMIT"}
reason = code(REASONS)
verdict = code({0: "PREPARED", **REASONS})
ref = var({1: ("своя", rec(("seq", pos64))), 2: ("чужая", rec(("комитет", lab), ("блок", B32), ("место", num(4, 0, 65534))))})
amount1 = rec(("amount", pos64))
posting = var({1: ("списание", rec(("released", u64), ("accrued", u64), ("burned", u64))),
               2: ("зачисление", amount1), 3: ("возврат", amount1), 4: ("отмена", amount1), 5: ("нет", empty)})
balances = rec(*[(n, u64) for n in ("free", "reserved", "order_reserved", "pledged", "accrued_fee", "pending_credit")])

validator = rec(("оператор", lab), ("алгоритм", alg), ("ключ голоса", KEY), ("ключи узлов", lst(KEY, 1, 4)), ("вес", pos64))


def comp_rule(v):
    keys = [x["ключ голоса"] for x in v]
    nodes = [k for x in v for k in x["ключи узлов"]]
    need(len(set(keys)) == len(keys) and len(set(nodes)) == len(nodes), "repeated key")
    need(sum(x["вес"] for x in v) <= U, "weight sum")


_comp = lst(validator, 4, 16)
composition = T(lambda r: (lambda v: (comp_rule(v), v)[1])(_comp.rd(r)), _comp.wr)


def ordered(start, end):
    return lambda v: need(v[start] < v[end], "start<end")


def rng_rule(v):
    need(v["начало"] < v["конец"], "start<end")


totals_t = rec(("окно", u64), ("ресурс", code({1: "байты", 2: "единицы"})), ("занято", u64), ("доступно", pos64),
               ("вклады", lst(rec(("начало", B33), ("вклад", u64)), 0, 1024, key=lambda x: x["начало"])),
               ("контракт", code({0: "нет"})),
               ("группа", opt(rec(("позиция", position), ("вес", u64)))),
               ("делить", opt(rec(("начало", B33), ("конец", B33), ("вклад", pos64), rule=rng_rule))))


def totals_rule(v):
    s = sum(x["вклад"] for x in v["вклады"])
    need(v["занято"] <= v["доступно"], "busy>available")
    need(s <= v["занято"], "sum>busy")
    need(v["группа"] is None or v["группа"]["вес"] <= v["занято"], "group>busy")
    need(v["делить"] is None or v["делить"]["вклад"] <= s, "cut>sum")


totals = T(lambda r: (lambda v: (totals_rule(v), v)[1])(totals_t.rd(r)), totals_t.wr)


def hot_rule(v):
    need(v["вес"] <= v["занято"], "weight>busy")


noplan_reason = var({1: ("горячий ключ", rec(("позиция", position), ("вес", pos64), ("занято", pos64), rule=hot_rule)),
                     2: ("нет диапазона", empty), 3: ("отложено", empty), 4: ("причины больше нет", empty)})
signed = var({1: ("плюс", u64), 2: ("минус", pos64)})

# PLAN: variant by 'вид', rendered flat
plan1 = rec(("комитет", lab), ("epoch", pos64), ("номер", pos64), ("состав", composition))
plan2 = rec(("комитет", lab), ("номер", pos64), ("действие", code({1: "деление", 3: "объединение"})), ("прежний", lab),
            ("начало", B33), ("конец", B33), ("карта", u64), ("h", pos64), ("состав", opt(composition)),
            rule=lambda v: (need(v["прежний"] != v["комитет"], "M=L"), rng_rule(v)))
_plan = var({1: ("смена состава", plan1), 2: ("перенос", plan2)})
plan = T(lambda r: (lambda v: {"вид": v[0], **v[1]})(_plan.rd(r)),
         lambda v, o: _plan.wr([v["вид"], v], o))

n32 = ("снимок", B32)
CONTENT = {
    1: ("BIND", rec(("запрос", reqkey), ("привязка", binding))),
    2: ("LINK", rec(("запрос", reqkey), ("op_id", opid), ("намерение", intent))),
    3: ("DENY", rec(("запрос", reqkey), ("op_id", opid), ("намерение", intent), ("height", pos64), ("fee", u64),
                    ("ответ", code({1: "EXPIRED", 2: "FEE_LIMIT"})))),
    4: ("READ", rec(("запрос", reqkey), ("op_id", opid), ("expiry", pos64), ("position", u64), ("height", pos64),
                    ("ответ", code({1: "PENDING", 2: "COMMIT", 3: "ABORT", 4: "не привязана"})))),
    5: ("PREPARE", rec(("сторона", side), ("привязка", binding), ("сумма", pos64))),
    6: ("REFUSE", rec(("сторона", side), ("привязка", binding), ("причина", reason), ("остатки", balances))),
    7: ("EVIDENCE", rec(("op_id", opid), ("сторона", side), ("verdict", verdict), ("основание", ref), ("height", pos64))),
    8: ("HEIGHT", rec(("прежняя", u64), ("новая", pos64), ("epoch", u64))),
    9: ("RESULT", rec(("op_id", opid), ("основание", code({1: "набор полон", 2: "отказ отправителя", 3: "отказ получателя", 4: "срок"})), ("height", pos64))),
    10: ("APPLY", rec(("op_id", opid), ("сторона", side), ("итог", ref), ("проводка", posting))),
    13: ("PLAN", plan),
    14: ("CLOSE", rec(("план", ref), ("номер", pos64), n32)),
    15: ("READY", rec(("комитет", lab), ("epoch", pos64), ("номер", pos64), ("h", pos64), ("блок", B32), n32)),
    16: ("HANDOVER", rec(("комитет", lab), ("план", ref), ("закрытие", ref), ("готовность", ref), ("h", pos64), n32)),
    17: ("POINT", rec(("номер", pos64), ("прежняя", B32), ("карта", u64), ("состав", composition), ("rules_v", ver), ("wire_v", ver), ("protection_v", ver))),
    18: ("FREEZE", rec(("номер", pos64), n32)),
    19: ("CANCEL", rec(("номер", pos64), ("заморозка", pos64))),
    20: ("MAP", rec(("номер", pos64), ("карта", pos64), ("граница", ref), ("G", pos64), n32)),
    21: ("MOVE_CANCEL", rec(("номер", pos64))),
    22: ("WINDOW", rec(("комитет", lab), ("h", pos64), ("итоги", totals), ("источник", ref))),
    23: ("NOPLAN", rec(("комитет", lab), ("окно", u64), ("причина", noplan_reason))),
    24: ("COPIES", rec(("номер", pos64), n32, ("переход", ref))),
    25: ("SHUT", rec(("номер", pos64), ("план", ref), ("начало", B33), ("конец", B33), rule=rng_rule)),
    26: ("BORDER", rec(("номер", pos64), ("закрытие", ref), ("G", pos64), n32)),
    27: ("MOVED", rec(("номер", pos64), ("карта", pos64), ("запись карты", ref), ("граница", ref), ("G", pos64))),
    28: ("REOPEN", rec(("номер", pos64), ("отмена", ref))),
    29: ("WINDOW_END", rec(("итоги", totals))),
    30: ("OPEN", rec(("номер", pos64), ("карта", pos64), ("запись карты", ref), ("начало", B33), ("конец", B33), ("сдвиг", signed), n32, rule=rng_rule)),
}
record = rec(("store_v", ver), ("owner", lab), ("seq", pos64), ("содержание", var(CONTENT)))

# ---------- blocks ----------
place = [("genesis_id", B32), ("chain_id", lab), ("комитет", lab), ("epoch", u64), ("rules_v", ver), ("h", pos64)]
header = rec(("версия", ver), *place, ("прежний", B32), ("время", time_), ("корень", B32), ("хеш журнала", B32),
             ("записей", num(4, 1, 65535)), ("хеш тела", B32))
num_ = ("номер", num(2, 0, 99))
sigs = lst(rec(num_, ("подпись", SIG)), 1, 100, key=lambda x: x["номер"])
votekind = code({0x81: "предголос", 0x82: "голос"})
cert = rec(("версия", ver), ("вид", votekind), ("алгоритм", alg), *place, ("r", num(4)), ("блок", B32), ("подписи", sigs))
source = rec(("заголовок", header), ("сертификат", cert))
path = rec(("прежний хеш журнала", B32), ("место", num(4, 0, 65534)), ("соседи", lst(B32, 0, 16)), ("запись", record))
confirm = rec(("версия", ver), ("источник", source), ("путь", path))

# ---------- inputs 17-19 ----------
m_common = [("комитет", lab), ("epoch", u64), ("номер", pos64), ("h", pos64)]
sig19 = rec(("комитет", lab), ("epoch", u64), num_, ("подпись", SIG))
INPUTS = var({17: ("снимок сверен", rec(*m_common, n32, ("алгоритм", alg), ("подписи", sigs))),
              18: ("готовность к переносу", rec(*m_common, ("блок", B32), n32, ("алгоритм", alg), ("подписи", sigs))),
              19: ("копии проверены", rec(("номер", pos64), n32, ("алгоритм", alg),
                   ("подписи", lst(sig19, 2, 16, key=lambda x: lab.write(x["комитет"]) + x["номер"].to_bytes(2, "big")))))})

# ---------- signed bytes ----------
splace = place[:-1]
M89 = rec(("вид", code({0x89: "снимок сверен"})), ("алгоритм", alg), *splace, ("план", pos64), ("h", pos64), n32)
M8A = rec(("вид", code({0x8a: "готовность к переносу"})), ("алгоритм", alg), *splace, ("план", pos64), ("h", pos64), ("блок", B32), n32)
M8B = rec(("вид", code({0x8b: "копия проверена"})), ("алгоритм", alg), *splace, ("план", pos64), n32)
VOTE = rec(("вид", votekind), ("алгоритм", alg), *place, ("r", num(4)), ("за", opt(B32)))

# ---------- snapshot ----------
area = var({1: ("комитет", empty), 2: ("диапазон", rec(("начало", B33), ("конец", B33), rule=rng_rule))})
row = rec(("начало", B33), ("конец", B33), ("корень", B32))


def rows_rule(v):
    for a, b in zip(v, v[1:]):
        need(a["конец"] <= b["начало"], "rows overlap")
    for x in v:
        need(x["начало"] < x["конец"], "row empty")


_rows = lst(row, 0, 1024, key=lambda x: x["начало"])
roots = rec(("строки", T(lambda r: (lambda v: (rows_rule(v), v)[1])(_rows.rd(r)), _rows.wr)), ("служебное дерево", B32))


def head_rule(v):
    need(len(v["части"]) == (v["байт"] + PART - 1) // PART, "part count")


head = rec(("версия", ver), *place, ("through", pos64), ("карта", u64), ("область", area), ("корни", roots),
           ("элементов", pos64), ("байт", num(8, 1, 16384 * PART)), ("части", lst(B32, 1, 16384)), rule=head_rule)


def maprow_ok(rows):
    need(rows and rows[0]["начало"] == bytes(33) and rows[-1]["конец"] == b"\xff" * 33, "map bounds")
    for a, b in zip(rows, rows[1:]):
        need(a["конец"] == b["начало"], "map gap")
    for x in rows:
        need(x["начало"] < x["конец"], "map row empty")


maprow = rec(("начало", B33), ("конец", B33), ("комитет", lab))
maprows = lst(maprow, 1, 1024)

def op_order(x):
    return lab.write(x["запись"]["owner"]), x["запись"]["seq"]


place_h = rec(("h", pos64), ("место", num(4, 0, 65534)), ("запись", record))
ELEM = {
    1: (rec(("позиция", position), ("имя", code({1: "free", 2: "reserved", 3: "order_reserved", 4: "pledged", 5: "accrued_fee"}))), u64),
    2: (empty, u64),
    3: (rec(("позиция", position), ("replay_key", raw(16))), opid),
    16: (rec(("комитет", lab)), rec(("epoch", u64), ("состав", composition), ("начало", B32), ("время", time_), ("первая", pos64),
                                   ("снимок", opt(rec(("h", pos64), ("хеш", B32)))))),
    17: (rec(("комитет", lab)), rec(("вид", code({1: "смена состава", 2: "перенос"})), ("номер", pos64),
                                   ("состояние", code({1: "план", 2: "готовность", 3: "передан", 4: "отменён"})), ("высота", pos64))),
    18: (empty, rec(("точка", u64), ("высота", u64), ("rules_v", ver), ("заморозка", opt(pos64)))),
    19: (empty, rec(("номер", u64), ("строки", maprows))),
    32: (rec(("начало", B33)), rec(("конец", B33), ("сдвиг", signed))),
    33: (rec(("op_id", opid)), rec(("получатель", B32), ("записи", lst(place_h, 1, 8, key=lambda x: op_order(x))))),
    34: (rec(("ключ", reqkey)), var({1: ("привязка", opid), 2: ("запись", place_h)})),
    35: (rec(("seq", pos64)), rec(("h", pos64), ("место", num(4, 0, 65534)), ("время", time_), ("запись", record))),
}


def kb(c, k):
    return bytes([c]) + ELEM[c][0].write(k)


def elem_rd(r):
    r.codes.append((r.i, set(ELEM)))
    c = r.take(1)[0]
    if c not in ELEM:
        raise Bad("element code")
    k = ELEM[c][0].rd(r)
    v = ELEM[c][1].rd(r)
    if c == 32:
        need(k["начало"] < v["конец"], "range")
    return c, k, v


elem = T(elem_rd, lambda e, o: (o.append(e[0]), ELEM[e[0]][0].wr(e[1], o), ELEM[e[0]][1].wr(e[2], o)))


def read_elems(stream):
    r, out, prev = R(stream), [], None
    while r.i < len(stream):
        start = r.i
        e = elem.rd(r)
        k = kb(e[0], e[1])
        if prev is not None and not prev < k:
            raise Bad("element order")
        prev = k
        out.append((e, stream[start:r.i]))
    return out


# ---------- genesis ----------
def genesis_rule(v):
    names = [c["комитет"] for c in v["комитеты"]]
    need(v["реестр"] in names, "registry")
    maprow_ok(v["карта"])
    need(all(x["комитет"] in names and x["комитет"] != v["реестр"] for x in v["карта"]), "map committee")
    need(sum(x["сумма"] for x in v["остатки"]) <= U, "sum")
    moves = [p["комитет"] for p in v["планы"] if p["вид"] == "перенос"]
    need(len(set(moves)) == len(moves) and not set(moves) & set(names), "move plan label")
    need(all(p["комитет"] in names or p["комитет"] in moves for p in v["планы"]), "plan committee")


gplan = rec(("вид", code({1: "смена состава", 2: "перенос"})), ("комитет", lab), ("номер", pos64), ("состав", composition))
genesis = rec(("версия", ver), ("chain_id", lab), ("время", time_), ("rules_v", ver), ("реестр", lab),
              ("комитеты", lst(rec(("комитет", lab), ("состав", composition)), 2, 64, key=lambda x: lab.write(x["комитет"]))),
              ("карта", maprows),
              ("остатки", lst(rec(("право", B32), ("сумма", pos64)), 0, 65535, key=lambda x: x["право"])),
              ("планы", lst(gplan, 0, 1024, key=lambda x: bytes([1 if x["вид"] == "смена состава" else 2]) + lab.write(x["комитет"]) + x["номер"].to_bytes(8, "big"))),
              rule=genesis_rule)

# ---------- messages ----------
signed_msg = lambda m: rec(("сообщение", m), num_, ("подпись", SIG))
_conf_kinds = {"PLAN", "BORDER", "MAP", "MOVED", "MOVE_CANCEL", "WINDOW_END"}


def conf80_rd(r):
    v = confirm.rd(r)
    need(v["путь"]["запись"]["содержание"][0] in _conf_kinds, "kind in method 80")
    return v


METHODS = {
    19: ("снимок сверен", signed_msg(M89), False),
    20: ("готовность к переносу", signed_msg(M8A), False),
    21: ("копия проверена", signed_msg(M8B), False),
    80: ("запись переноса", T(conf80_rd, confirm.wr), False),
    81: ("отчёт о нагрузке", rec(("комитет", lab), ("epoch", u64), ("окно", u64), ("очередь", u64), ("p95", u64), ("CPU", num(2, 0, 1000)), ("память", u64), ("трафик", u64)), False),
    90: ("запрос снимка", var({1: ("по хешу", rec(n32)), 2: ("по месту", rec(("комитет", lab), ("h", pos64), ("область", area)))}), False),
    91: ("снимок", var({1: ("голова", head), 2: ("нет", empty)}), True),
    92: ("запрос части", rec(n32, ("номер", num(4, 0, 16383))), False),
    93: ("часть", var({1: ("часть", rec(("номер", num(4, 0, 16383)), ("данные", T(
        lambda r: r.take(num(4, 1, PART).rd(r)), lambda v, o: (o.extend(len(v).to_bytes(4, "big")), o.extend(v)))))), 2: ("нет", empty)}), True),
}
_mcode = code({k: v[0] for k, v in METHODS.items()})
_mby = {v[0]: v for v in METHODS.values()}


def msg_rd(r):
    v = {"wire_v": ver.rd(r), "chain_id": lab.rd(r), "метод": _mcode.rd(r), "номер": pos64.rd(r)}
    at = r.i
    v["ответ на"] = opt(pos64).rd(r)
    need((v["ответ на"] is not None) == _mby[v["метод"]][2], "reply field")
    v["тело"] = _mby[v["метод"]][1].rd(r)
    return v


def msg_wr(v, o):
    ver.wr(v["wire_v"], o)
    lab.wr(v["chain_id"], o)
    _mcode.wr(v["метод"], o)
    pos64.wr(v["номер"], o)
    opt(pos64).wr(v["ответ на"], o)
    _mby[v["метод"]][1].wr(v["тело"], o)


message = T(msg_rd, msg_wr)


# ---------- trees ----------
@functools.lru_cache(maxsize=None)
def tree(pairs):
    items = [(H(0x10, k), H(0x11, v)) for k, v in pairs]

    def go(it, d):
        if not it:
            return ZERO
        if len(it) == 1:
            return H(0x12, it[0][0] + it[0][1])
        bit = lambda p: (p[d // 8] >> (7 - d % 8)) & 1
        return H(0x13, go([x for x in it if not bit(x[0])], d + 1) + go([x for x in it if bit(x[0])], d + 1))
    return go(items, 0)


def mtree(leaves):
    if len(leaves) == 1:
        return H(0x20, leaves[0])
    k = 1
    while k * 2 < len(leaves):
        k *= 2
    return H(0x21, mtree(leaves[:k]) + mtree(leaves[k:]))


def pkey(p):
    return position.write(p)


def rk(right):
    return b"\x01" + right


def inr(p, a, b):
    return a <= p < b


# ---------- state ----------
def new_state(cid):
    return {"id": cid, "ranges": {}, "bal": {}, "spent": {}, "burn": 0, "ops": {}, "req": {}, "serv": {},
            "map": 0, "keys16": {}, "keys17": {}, "reg": None, "mapkey": None}


def content(e):
    return e["запись"]["содержание"]


def is_reg(s):
    return s["reg"] is not None


def elements(s, h=None, burn_in_reg=False):
    out = []
    add = lambda c, k, v: out.append((c, k, v))
    for (p, name), v in s["bal"].items():
        add(1, {"позиция": position.read(p), "имя": name}, v)
    if not is_reg(s) or burn_in_reg:
        add(2, {}, s["burn"])
    for (p, rkey), v in s["spent"].items():
        add(3, {"позиция": position.read(p), "replay_key": rkey}, v)
    if is_reg(s):
        for n, v in s["keys16"].items():
            add(16, {"комитет": n}, v)
        for n, v in s["keys17"].items():
            add(17, {"комитет": n}, v)
        add(18, {}, s["reg"])
        add(19, {}, s["mapkey"])
    for a, (b, sh) in s["ranges"].items():
        add(32, {"начало": a}, {"конец": b, "сдвиг": sh})
    for k, v in s["ops"].items():
        add(33, {"op_id": opid.read(k)}, {"получатель": v[0], "записи": sorted(v[1], key=op_order)})
    for k, v in s["req"].items():
        add(34, {"ключ": reqkey.read(k)}, v)
    for seq, v in s["serv"].items():
        if is_reg(s) and content(v)[0] == "FREEZE" and v["h"] == h:
            continue
        add(35, {"seq": seq}, v)
    return sorted(out, key=lambda e: kb(e[0], e[1]))


def roots_of(els):
    ranges = [(e[1]["начало"], e[2]["конец"]) for e in els if e[0] == 32]
    trees = [[] for _ in ranges]
    service = []
    for c, k, v in els:
        if c in (1, 3):
            p = pkey(k["позиция"])
            for i, (a, b) in enumerate(ranges):
                if inr(p, a, b):
                    trees[i].append((kb(c, k), ELEM[c][1].write(v)))
                    break
            else:
                raise Cross("key outside ranges")
        elif c in (2, 16, 17, 18, 19):
            service.append((kb(c, k), ELEM[c][1].write(v)))
    return {"строки": [{"начало": a, "конец": b, "корень": tree(tuple(t))} for (a, b), t in zip(ranges, trees)],
            "служебное дерево": tree(tuple(service))}


def root14(rt):
    return H(0x14, roots.write(rt))


def snapshot(els, hd, through, mapv, where):
    stream = b"".join(elem.write(e) for e in els)
    parts = [stream[i:i + PART] for i in range(0, len(stream), PART)]
    els = copy.deepcopy(els)
    h = {"версия": 1, **{n: hd[n] for n, _ in place}, "through": through, "карта": mapv, "область": where,
         "корни": roots_of(els), "элементов": len(els), "байт": len(stream), "части": [H(0x24, i.to_bytes(4, "big") + p) for i, p in enumerate(parts)]}
    hb = head.write(h)
    return {"head": hb, "hash": H(0x23, hb), "parts": parts, "els": els, "h": h}


def rec_position(rc, opkey):
    c = rc["содержание"]
    if c[0] in ("PREPARE", "REFUSE", "APPLY") and c[1]["сторона"] == "получатель":
        return None
    return opkey["позиция"]


def range_elements(s, a, b):
    """elements of the snapshot of range [a,b) of committee s"""
    (ra, (rb, sh)), = [(x, y) for x, y in s["ranges"].items() if x <= a and b <= y[0]]
    last = len(s["ranges"]) == 1 and ra == a and rb == b
    out = []
    for e in elements(s):
        c, k, v = e
        if c in (1, 3) and inr(pkey(k["позиция"]), a, b):
            out.append(e)
        elif c == 33:
            keep = []
            for x in v["записи"]:
                p = rec_position(x["запись"], k["op_id"])
                p = rk(v["получатель"]) if p is None else pkey(p)
                if inr(p, a, b):
                    keep.append(x)
            if keep:
                out.append((33, k, {"получатель": v["получатель"], "записи": keep}))
        elif c == 34 and inr(pkey(k["ключ"]["request_id"]["позиция"]), a, b):
            out.append(e)
    out.append((2, {}, s["burn"] if last else 0))
    out.append((32, {"начало": a}, {"конец": b, "сдвиг": sh}))
    return sorted(out, key=lambda e: kb(e[0], e[1])), last


def check_snapshot(hbytes, parts, want_hash, want_place, want_area, block_root=None):
    """the five steps"""
    if H(0x23, hbytes) != want_hash:
        raise Bad("1 hash")
    h = head.read(hbytes)
    for n, v in want_place.items():
        if h[n] != v:
            raise Bad("1 place")
    if h["область"] != want_area:
        raise Bad("1 area")
    if len(parts) != len(h["части"]):
        raise Bad("2 count")
    for i, p in enumerate(parts):
        length = PART if i + 1 < len(parts) else h["байт"] - PART * (len(parts) - 1)
        if len(p) != length or H(0x24, i.to_bytes(4, "big") + p) != h["части"][i]:
            raise Bad("2 part")
    stream = b"".join(parts)
    es = [e for e, _ in read_elems(stream)]
    if len(es) != h["элементов"] or len(stream) != h["байт"]:
        raise Bad("3 totals")
    ranges = [(e[1]["начало"], e[2]["конец"]) for e in es if e[0] == 32]
    inside = lambda p: any(inr(p, a, b) for a, b in ranges)
    for c, k, v in es:
        if c in (1, 3):
            need(inside(pkey(k["позиция"])), "4 key position")
        elif c == 33:
            for x in v["записи"]:
                rc = x["запись"]["содержание"]
                oid = rc[1]["привязка"]["op_id"] if rc[0] in ("BIND", "PREPARE", "REFUSE") else rc[1].get("op_id")
                need(oid == k["op_id"], "4 op_id")
                p = rec_position(x["запись"], k["op_id"])
                need(inside(rk(v["получатель"]) if p is None else pkey(p)), "4 position")
        elif c == 34:
            need(inside(pkey(k["ключ"]["request_id"]["позиция"])), "4 position")
            if v[0] == "запись":
                need(v[1]["запись"]["содержание"][1].get("запрос") == k["ключ"], "4 request key")
        elif c == 35:
            need(v["запись"]["seq"] == k["seq"], "4 seq")
    if want_area[0] == "диапазон":
        need([e[0] for e in es].count(2) == 1 and [(e[1]["начало"], e[2]["конец"]) for e in es if e[0] == 32]
             == [(want_area[1]["начало"], want_area[1]["конец"])] and not any(16 <= e[0] <= 19 or e[0] == 35 for e in es), "4 range composition")
    rt = roots_of(es)
    if rt != h["корни"]:
        raise Bad("5 roots")
    if want_area[0] == "комитет" and block_root is not None and root14(rt) != block_root:
        raise Bad("5 block root")
    return es


def load(cid, registry, es, mapv):
    """state from a full snapshot only"""
    s = new_state(cid)
    s["map"] = mapv
    for c, k, v in copy.deepcopy(es):
        if c == 1:
            s["bal"][(pkey(k["позиция"]), k["имя"])] = v
        elif c == 2:
            s["burn"] = v
        elif c == 3:
            s["spent"][(pkey(k["позиция"]), k["replay_key"])] = v
        elif c == 16:
            s["keys16"][k["комитет"]] = v
        elif c == 17:
            s["keys17"][k["комитет"]] = v
        elif c == 18:
            s["reg"] = v
        elif c == 19:
            s["mapkey"] = v
        elif c == 32:
            s["ranges"][k["начало"]] = (v["конец"], v["сдвиг"])
        elif c == 33:
            s["ops"][opid.write(k["op_id"])] = [v["получатель"], v["записи"]]
        elif c == 34:
            s["req"][reqkey.write(k["ключ"])] = v
        elif c == 35:
            s["serv"][k["seq"]] = v
    return s


def balance(s, p):
    for n in ("free", "reserved", "order_reserved", "pledged", "accrued_fee"):
        s["bal"].setdefault((p, n), 0)


def add_op(s, oid, recipient, entry):
    k = opid.write(oid)
    s["ops"].setdefault(k, [recipient, []])[1].append(entry)


WINDOW_MS = 60_000


def once(s, entry, ctx):
    """table #once: refuse a step that the state shows as done or impossible"""
    name, f = content(entry)
    have = lambda *names: [content(v)[1] for v in s["serv"].values() if content(v)[0] in names]
    same_p = lambda *names: [x for x in have(*names) if x["номер"] == f["номер"]]
    if name == "SHUT":
        # "another unfinished SHUT": read as any unfinished SHUT, the same p too
        need(not same_p("MOVED", "REOPEN", "OPEN") and not have("SHUT"), "once SHUT")
        need(any(a <= f["начало"] and f["конец"] <= b for a, (b, _) in s["ranges"].items()), "once SHUT range")
    elif name == "BORDER":
        need(same_p("SHUT") and not same_p("BORDER"), "once BORDER")
    elif name == "MOVED":
        need(same_p("BORDER"), "once MOVED")
    elif name == "REOPEN":
        need(not same_p("MOVED", "REOPEN", "OPEN"), "once REOPEN")
    elif name == "OPEN":
        need(not same_p("OPEN"), "once OPEN")
    elif name in ("MAP", "MOVE_CANCEL"):
        need(not same_p("MAP", "MOVE_CANCEL"), "once: plan finished")
        need([x for x in same_p("PLAN") if x["вид"] == "перенос"], "once: no plan")
    elif name == "COPIES":
        need(same_p("MAP") and not same_p("COPIES"), "once COPIES")
    elif name == "WINDOW":
        need(not any(x["комитет"] == f["комитет"] and x["итоги"]["окно"] == f["итоги"]["окно"] for x in have("WINDOW")), "once WINDOW")
        end = ctx["genesis_time"] + WINDOW_MS * (f["итоги"]["окно"] + 1)
        need(entry["время"] - end <= 2 * WINDOW_MS, "once WINDOW too old")


def binding_of(s, oid, ctx):
    """binding of X: from the state; only without one, from the block inputs (BIND of the sender)"""
    for x in s["ops"].get(opid.write(oid), [None, []])[1]:
        if "привязка" in content(x)[1]:
            return content(x)[1]["привязка"]
    ctx["from_inputs"].append(oid)
    return ctx["bind"][opid.write(oid)]


def apply_committee(s, entry, ctx):
    full_entry = entry
    if content(entry)[0] not in ("SHUT", "BORDER", "MOVED", "REOPEN", "OPEN"):
        entry = {k: v for k, v in entry.items() if k != "время"}
    once(s, full_entry, ctx)
    name, f = content(entry)
    if name in ("BIND", "PREPARE", "REFUSE"):
        bnd = f["привязка"]
        it = bnd["намерение"]
        add_op(s, bnd["op_id"], it["recipient"], entry)
        if name == "BIND":
            s["req"][reqkey.write(f["запрос"])] = ["привязка", bnd["op_id"]]
        elif name == "PREPARE" and f["сторона"] == "отправитель":
            p = rk(it["source"])
            balance(s, p)
            s["bal"][(p, "free")] -= f["сумма"]
            s["bal"][(p, "reserved")] += f["сумма"]
    elif name in ("LINK", "DENY", "READ"):
        s["req"][reqkey.write(f["запрос"])] = ["запись", entry]
    elif name in ("EVIDENCE", "RESULT"):
        add_op(s, f["op_id"], binding_of(s, f["op_id"], ctx)["намерение"]["recipient"], entry)
    elif name == "APPLY":
        it = binding_of(s, f["op_id"], ctx)["намерение"]
        add_op(s, f["op_id"], it["recipient"], entry)
        kind, a = f["проводка"]
        src, dst = rk(it["source"]), rk(it["recipient"])
        if kind == "списание":
            balance(s, src)
            s["bal"][(src, "reserved")] -= a["released"]
            s["bal"][(src, "accrued_fee")] += a["accrued"]
            s["burn"] += a["burned"]
            s["spent"][(src, it["replay_key"])] = f["op_id"]
        elif kind == "зачисление":
            balance(s, dst)
            s["bal"][(dst, "free")] += a["amount"]
        elif kind == "возврат":
            balance(s, src)
            s["bal"][(src, "reserved")] -= a["amount"]
            s["bal"][(src, "free")] += a["amount"]
    elif name in ("SHUT", "BORDER"):
        s["serv"][entry["запись"]["seq"]] = entry
    elif name in ("MOVED", "REOPEN"):
        mine = {k: v for k, v in s["serv"].items() if content(v)[0] in ("SHUT", "BORDER") and content(v)[1]["номер"] == f["номер"]}
        if name == "MOVED":
            shut, = [content(v)[1] for v in mine.values() if content(v)[0] == "SHUT"]
            move_out(s, shut["начало"], shut["конец"])
            s["map"] = f["карта"]
        for k in mine:
            del s["serv"][k]
        s["serv"][entry["запись"]["seq"]] = entry
    elif name == "OPEN":
        s["serv"][entry["запись"]["seq"]] = entry
        for c, k, v in copy.deepcopy(ctx["border"][f["снимок"]]):
            if c == 1:
                s["bal"][(pkey(k["позиция"]), k["имя"])] = v
            elif c == 2:
                s["burn"] += v
            elif c == 3:
                s["spent"][(pkey(k["позиция"]), k["replay_key"])] = v
            elif c == 32:
                s["ranges"][k["начало"]] = (v["конец"], f["сдвиг"])
            elif c == 33:
                cur = s["ops"].setdefault(opid.write(k["op_id"]), [v["получатель"], []])
                cur[1] += [x for x in v["записи"] if x not in cur[1]]
            elif c == 34:
                s["req"][reqkey.write(k["ключ"])] = v
        s["map"] = f["карта"]


def move_out(s, a, b):
    els, last = range_elements(s, a, b)
    for c, k, v in els:
        if c == 1:
            del s["bal"][(pkey(k["позиция"]), k["имя"])]
        elif c == 3:
            del s["spent"][(pkey(k["позиция"]), k["replay_key"])]
        elif c == 33:
            key = opid.write(k["op_id"])
            s["ops"][key][1] = [x for x in s["ops"][key][1] if x not in v["записи"]]
            if not s["ops"][key][1]:
                del s["ops"][key]
        elif c == 34:
            del s["req"][reqkey.write(k["ключ"])]
    (ra, (rb, sh)), = [(x, y) for x, y in s["ranges"].items() if x <= a and b <= y[0]]
    del s["ranges"][ra]
    if ra < a:
        s["ranges"][ra] = (a, sh)
    if b < rb:
        s["ranges"][b] = (rb, sh)
    if last:
        s["burn"] = 0


# ---------- registry ----------
def split(rows, a, b, m):
    out = []
    for x in rows:
        if x["начало"] <= a and b <= x["конец"]:
            if x["начало"] < a:
                out.append({**x, "конец": a})
            out.append({"начало": a, "конец": b, "комитет": m})
            if b < x["конец"]:
                out.append({**x, "начало": b})
        else:
            out.append(x)
    return out


def serv_list(s, name):
    return [(k, v) for k, v in sorted(s["serv"].items()) if content(v)[0] == name]


def plan_of(s, p):
    f, = [content(v)[1] for _, v in serv_list(s, "PLAN") if content(v)[1]["вид"] == "перенос" and content(v)[1]["номер"] == p]
    return f


def plan_valid(s, f, gplans):
    """rules 1-5 of the move plan"""
    moves = [content(v)[1] for _, v in serv_list(s, "PLAN") if content(v)[1]["вид"] == "перенос"]
    need(f["номер"] == max((m["номер"] for m in moves), default=0) + 1, "1 number")
    need(f["прежний"] != f["комитет"], "M=L")
    mk = s["mapkey"]
    need(f["карта"] == mk["номер"] and any(x["начало"] <= f["начало"] < f["конец"] <= x["конец"] and x["комитет"] == f["прежний"] for x in mk["строки"]), "2 map")
    wins = [content(v)[1] for _, v in serv_list(s, "WINDOW") if content(v)[1]["комитет"] == f["прежний"]]
    need(wins and f["h"] == max(wins, key=lambda w: w["итоги"]["окно"])["h"], "3 window")
    if f["комитет"] in s["keys16"]:
        need(f["состав"] is None, "4 composition of existing")
    else:
        want = [g["состав"] for g in gplans if (g["вид"], g["комитет"], g["номер"]) == ("перенос", f["комитет"], f["номер"])]
        need(want and f["состав"] == want[0], "4 composition")
    rows = mk["строки"]
    done = {content(v)[1]["номер"] for n in ("MAP", "MOVE_CANCEL") for _, v in serv_list(s, n)}
    for m in [m for m in moves if m["номер"] not in done] + [f]:
        rows = split(rows, m["начало"], m["конец"], m["комитет"])
    need(len(rows) <= 1024, "5 rows")


def apply_registry(s, entry, ctx):
    once(s, entry, ctx)
    name, f = content(entry)
    H_, t, seq = entry["h"], entry["время"], entry["запись"]["seq"]
    k16, k17 = s["keys16"], s["keys17"]
    state = lambda n, st: k17[n].update({"состояние": st, "высота": H_})
    if name == "PLAN":
        if f["вид"] == "смена состава":
            k17[f["комитет"]] = {"вид": "смена состава", "номер": f["номер"], "состояние": "план", "высота": H_}
        else:
            plan_valid(s, f, ctx["gplans"])
            for n in (f["прежний"], f["комитет"]):
                k17[n] = {"вид": "перенос", "номер": f["номер"], "состояние": "план", "высота": H_}
            if f["состав"] is not None:
                k16[f["комитет"]] = {"epoch": 0, "состав": f["состав"], "начало": ZERO, "время": t, "первая": 1, "снимок": None}
                ctx["pending"].append(f["комитет"])
        s["serv"][seq] = entry
    elif name == "READY":
        state(f["комитет"], "готовность")
        s["serv"][seq] = entry
    elif name == "HANDOVER":
        n = f["комитет"]
        pl = [content(v)[1] for _, v in serv_list(s, "PLAN") if content(v)[1]["вид"] == "смена состава" and content(v)[1]["комитет"] == n][-1]
        isreg = n == ctx["registry"]
        sh = s["reg"]["заморозка"] if isreg else f["h"]
        k16[n] = {**k16[n], "epoch": pl["epoch"], "состав": pl["состав"], "время": t, "первая": f["h"] + 1, "снимок": {"h": sh, "хеш": f["снимок"]}}
        state(n, "передан")
        if isreg:
            s["reg"]["заморозка"] = None
            for k, _ in serv_list(s, "FREEZE"):
                del s["serv"][k]
    elif name == "POINT":
        s["reg"].update({"точка": f["номер"], "высота": H_})
    elif name == "FREEZE":
        s["reg"]["заморозка"] = H_
        s["serv"][seq] = entry
    elif name == "CANCEL":
        s["reg"]["заморозка"] = None
        state(ctx["registry"], "отменён")
        k16[ctx["registry"]]["время"] = t
        for k, _ in serv_list(s, "FREEZE"):
            del s["serv"][k]
    elif name in ("MAP", "MOVE_CANCEL"):
        pl = plan_of(s, f["номер"])
        L, M = pl["прежний"], pl["комитет"]
        if name == "MAP":
            s["mapkey"] = {"номер": s["mapkey"]["номер"] + 1, "строки": split(s["mapkey"]["строки"], pl["начало"], pl["конец"], M)}
            state(L, "передан")
            state(M, "передан")
        else:
            state(L, "отменён")
            state(M, "отменён")
            if pl["состав"] is not None:
                del k16[M], k17[M]
        s["serv"][seq] = entry
    elif name == "COPIES":
        L = plan_of(s, f["номер"])["прежний"]
        s["serv"][seq] = entry
        copied = {content(v)[1]["номер"] for _, v in serv_list(s, "COPIES")}
        mapped = {content(v)[1]["номер"] for _, v in serv_list(s, "MAP")}
        owed = [n for n in mapped - copied if plan_of(s, n)["прежний"] == L]
        if not any(x["комитет"] == L for x in s["mapkey"]["строки"]) and not owed:
            del k16[L], k17[L]
    elif name in ("WINDOW", "NOPLAN"):
        s["serv"][seq] = entry


def prune(s):
    """which service records stay in the registry"""
    k16 = s["keys16"]
    keep = set()
    last1, lastready, lastno, wins = {}, {}, {}, {}
    moves, ends = {}, {}
    for seq, v in sorted(s["serv"].items()):
        name, f = content(v)
        if name == "PLAN" and f["вид"] == "смена состава":
            last1[f["комитет"]] = seq
        elif name == "PLAN":
            moves[f["номер"]] = f
            lastno.pop(f["прежний"], None)
        elif name == "READY":
            lastready[f["комитет"]] = seq
        elif name == "FREEZE":
            keep.add(seq)
        elif name in ("MAP", "MOVE_CANCEL"):
            ends[f["номер"]] = (seq, name)
        elif name == "WINDOW":
            wins.setdefault(f["комитет"], []).append((f["итоги"]["окно"], seq))
        elif name == "NOPLAN":
            lastno[f["комитет"]] = seq
    keep |= {q for n, q in last1.items() if n in k16}
    for n, q in lastready.items():
        k = s["keys17"].get(n)
        if n in k16 and k and k["вид"] == "смена состава" and k["состояние"] == "готовность":
            keep.add(q)
    keep |= {q for n, q in lastno.items() if n in k16}
    for n, w in wins.items():
        if n in k16:
            keep |= {q for _, q in sorted(w)[-10:]}
    copied = {content(v)[1]["номер"] for _, v in serv_list(s, "COPIES")}
    needed = {max(moves)} if moves else set()
    needed |= {p for p in moves if p not in ends or (ends[p][1] == "MAP" and p not in copied)}
    lastend = {}
    for p, (seq, _) in sorted(ends.items(), key=lambda x: x[1][0]):
        for n in (moves[p]["прежний"], moves[p]["комитет"]):
            lastend[n] = p
    needed |= {p for n, p in lastend.items() if n in k16}
    for seq, v in s["serv"].items():
        name, f = content(v)
        if (name in ("MAP", "MOVE_CANCEL", "COPIES") or (name == "PLAN" and f["вид"] == "перенос")) and f["номер"] in needed:
            keep.add(seq)
    s["serv"] = {k: v for k, v in s["serv"].items() if k in keep}


# ---------- signatures ----------
SPKI = bytes.fromhex("308207b2300b0609608648016503040312038207a100")


def verify(pub, msg, sig, ctx):
    files = []
    try:
        for data in (SPKI + pub, msg, sig):
            f = tempfile.TemporaryFile()      # already unlinked: nothing stays on disk
            f.write(data)
            f.flush()
            f.seek(0)
            files.append(f)
        k, m, s = [f"/dev/fd/{f.fileno()}" for f in files]
        p = subprocess.run(["openssl", "pkeyutl", "-verify", "-pubin", "-keyform", "DER", "-inkey", k, "-rawin", "-in", m,
                            "-sigfile", s, "-pkeyopt", "hexcontext-string:" + ctx.hex()],
                           capture_output=True, pass_fds=[f.fileno() for f in files])
        return p.returncode == 0
    finally:
        for f in files:
            f.close()


def ctx_of(kind, a=1):
    return b"ORVION" + bytes([kind, a])


# ---------- samples ----------
def view(v):
    if isinstance(v, bytes):
        return f"{len(v)} байт, SHA-256 {hashlib.sha256(v).hexdigest()}" if len(v) > 100 else v.hex()
    if isinstance(v, dict):
        return {k: view(x) for k, x in v.items()}
    if isinstance(v, (list, tuple)):
        return [view(x) for x in v]
    return v


TYPES = {"genesis": genesis, "запись роли": record, "вход": INPUTS, "сообщение К1": message,
         "сообщение К4": message, "сообщение К5": message, "голова снимка": head}


def same(a, b):
    """compare rendering with the sample; a sample may render empty/one-field variants differently"""
    return json.dumps(a, ensure_ascii=False, sort_keys=True) == json.dumps(b, ensure_ascii=False, sort_keys=True)


def mutate(name, t, b):
    r = R(b)
    t.rd(r)
    check(rejected(lambda: t.read(b[:-1])), name + " truncated")
    check(rejected(lambda: t.read(b[:len(b) // 2])), name + " halved")
    check(rejected(lambda: t.read(b + b"\0")), name + " extra byte")
    for at, known in r.codes:
        bad = max(x for x in range(256) if x not in known)
        check(rejected(lambda: t.read(b[:at] + bytes([bad]) + b[at + 1:])), f"{name} unknown code at {at}")
    for at, w, lo, hi in r.nums:
        put = lambda v: b[:at] + v.to_bytes(w, "big") + b[at + w:]
        if lo > 0:
            check(rejected(lambda: t.read(put(lo - 1))), f"{name} below limit at {at}")
        if hi < 256 ** w - 1:
            check(rejected(lambda: t.read(put(hi + 1))), f"{name} above limit at {at}")
        for v in (lo, hi):
            r2 = R(put(v))
            try:
                t.rd(r2)
                ok = True
            except Cross:
                ok = True
            except Bad as e:
                # a count or a length changes the frame of what follows
                ok = str(e) != "number" or r2.nums[-1][0] != at
            check(ok, f"{name} limit {v} refused at {at}")


def main(file):
    data = json.load(open(file, encoding="utf-8"))
    common, samples = data["общее"], data["образцы"]
    obj, blob = {}, {}
    for name, x in samples.items():
        b = bytes.fromhex("".join(x["hex"]))
        t = TYPES[x["вид"]]
        check(len(b) == x["длина"], name + " length")
        try:
            v = t.read(b)
        except Bad as e:
            check(False, f"{name} unreadable: {e}")
            continue
        obj[name], blob[name] = v, b
        check(t.write(v) == b, name + " write back")
        check(same(view(v), x["поля"]), name + " fields")
    seen = set()
    for name, x in samples.items():
        shape = x["вид"] + " " + str(x["поля"])[:0]
        if name in obj and (len(blob[name]) < 20000 or shape not in seen):
            seen.add(shape)
            mutate(name, TYPES[x["вид"]], blob[name])
    for h in (b for b in blob if b.startswith("запись ")):
        break

    g = obj["genesis"]
    gid = H(0x01, blob["genesis"])
    check(gid.hex() == common["genesis ID"], "genesis ID")
    registry, chain = g["реестр"], g["chain_id"]
    comps = {(c["комитет"], 0): c["состав"] for c in g["комитеты"]}
    for p in g["планы"]:
        comps[(p["комитет"], 0 if p["вид"] == "перенос" else None)] = p["состав"]

    records = {n: v for n, v in obj.items() if samples[n]["вид"] == "запись роли"}
    bind = {}
    for v in records.values():
        c = v["содержание"]
        if c[0] in ("BIND", "PREPARE", "REFUSE"):
            bind[opid.write(c[1]["привязка"]["op_id"])] = c[1]["привязка"]
        if c[0] == "PLAN" and c[1]["вид"] == "смена состава":
            comps[(c[1]["комитет"], c[1]["epoch"])] = c[1]["состав"]

    def genesis_state(cid):
        s = new_state(cid)
        if cid == registry:
            s["reg"] = {"точка": 0, "высота": 0, "rules_v": 1, "заморозка": None}
            s["mapkey"] = {"номер": 0, "строки": copy.deepcopy(g["карта"])}
            for c in g["комитеты"]:
                s["keys16"][c["комитет"]] = {"epoch": 0, "состав": c["состав"], "начало": gid, "время": g["время"], "первая": 1, "снимок": None}
        rights = [x for x in g["остатки"]]
        for x in g["карта"]:
            if x["комитет"] == cid:
                s["ranges"][x["начало"]] = (x["конец"], ["плюс", 0])
        for x in rights:
            if any(inr(rk(x["право"]), a, b) for a, (b, _) in s["ranges"].items()):
                balance(s, rk(x["право"]))
                s["bal"][(rk(x["право"]), "free")] = x["сумма"]
        return s

    # expand the history into blocks
    chains = {}
    for cid, items in common["ход"].items():
        out = []
        for it in items:
            if "пустые высоты" in it:
                lo, hi = it["пустые высоты"]
                out += [{"h": h, "empty": True, "time": it["время первой"] + (h - lo) * it["шаг"]} for h in range(lo, hi + 1)]
            else:
                out.append(it)
        chains[cid] = out

    ctx = {"bind": bind, "border": {}, "gplans": g["планы"], "registry": registry, "pending": [], "from_inputs": [], "genesis_time": g["время"]}
    done = {}          # (cid, h) -> info
    order = []
    state = {c: genesis_state(c) for c in chains}
    tip = {c: {"id": gid, "jh": ZERO, "seq": 0, "time": g["время"], "epoch": 0, "root": None} for c in chains}

    def exec_block(s, cid, hd, entries, c):
        s_is_reg = cid == registry
        if s_is_reg:
            for m in c["pending"]:
                if m in s["keys16"]:
                    s["keys16"][m]["начало"] = hd["прежний"]
            c["pending"] = []
        for e in entries:
            (apply_registry if s_is_reg else apply_committee)(s, e, c)
            if s_is_reg:
                prune(s)

    def take_snapshots(s, cid, hd, entries, c):
        """full snapshot after the block, and border snapshots of ranges"""
        through = entries[-1]["запись"]["seq"]
        full = snapshot(elements(s, hd["h"]), hd, through, s["mapkey"]["номер"] if is_reg(s) else s["map"], ["комитет", {}])
        rng = {}
        for e in entries:
            if content(e)[0] == "BORDER":
                p = content(e)[1]["номер"]
                shut, = [content(v)[1] for v in s["serv"].values() if content(v)[0] == "SHUT" and content(v)[1]["номер"] == p]
                a, b = shut["начало"], shut["конец"]
                sn = snapshot(range_elements(s, a, b)[0], hd, through, s["map"], ["диапазон", {"начало": a, "конец": b}])
                rng[sn["hash"]] = sn
                c["border"][sn["hash"]] = sn["els"]
        return full, rng

    def build(cid, i):
        """build block i of committee cid from the history"""
        it = chains[cid][i]
        t = tip[cid]
        h = it["h"]
        if it.get("empty"):
            hd = None
            time, epoch = it["time"], t["epoch"]
            names = ["HEIGHT"]
        else:
            hd = header.read(bytes.fromhex(it["заголовок"]))
            time, epoch = hd["время"], hd["epoch"]
            names = it["записи"]
        if i == 0 and cid not in [x["комитет"] for x in g["комитеты"]]:
            t["id"], = [v["id"] for (c, _), v in done.items() if c == registry and any(
                content(e)[0] == "PLAN" and content(e)[1]["вид"] == "перенос" and content(e)[1]["комитет"] == cid for e in v["entries"])]
        entries, raws = [], []
        for idx, n in enumerate(names):
            seq = t["seq"] + idx + 1
            if n == "HEIGHT":
                rc = {"store_v": 1, "owner": cid, "seq": seq, "содержание": ["HEIGHT", {"прежняя": h - 1, "новая": h, "epoch": epoch}]}
            else:
                rc = records[n]
                check(rc["seq"] == seq and rc["owner"] == cid, f"{n} seq/owner")
            raws.append(record.write(rc))
            entries.append({"h": h, "место": idx, "время": time, "запись": rc})
        s = state[cid]
        exec_block(s, cid, {"прежний": t["id"]}, entries, ctx)
        rt = root14(roots_of(elements(s, h)))
        jh = H(0x22, t["jh"] + len(raws).to_bytes(4, "big") + mtree(raws))
        body = (1).to_bytes(2, "big") + bytes(8) + len(raws).to_bytes(4, "big") + b"".join(raws)
        if hd is None:
            hd = {"версия": 1, "genesis_id": gid, "chain_id": chain, "комитет": cid, "epoch": epoch, "rules_v": 1, "h": h,
                  "прежний": t["id"], "время": time, "корень": rt, "хеш журнала": jh, "записей": len(raws), "хеш тела": H(0x31, body)}
            bid = H(0x30, header.write(hd))
        else:
            bid = H(0x30, header.write(hd))
            check(header.write(hd).hex() == it["заголовок"], f"{cid} {h} header write")
            check(bid.hex() == it["ID"], f"{cid} {h} ID")
            check(hd["прежний"] == t["id"], f"{cid} {h} previous")
            check(t["jh"].hex() == it["хеш журнала до"], f"{cid} {h} journal before")
            check(hd["хеш журнала"] == jh, f"{cid} {h} journal")
            check(hd["корень"] == rt, f"{cid} {h} root")
            check(rt.hex() == it["корень"], f"{cid} {h} sample root")
            check(hd["записей"] == len(raws), f"{cid} {h} count")
        full, rng = take_snapshots(s, cid, hd, entries, ctx)
        info = {"hd": hd, "id": bid, "entries": entries, "raws": raws, "full": full, "rng": rng, "root": rt,
                "jh_before": t["jh"], "state": copy.deepcopy(s), "pending": list(ctx["pending"]) if cid == registry else []}
        done[(cid, h)] = info
        order.append((cid, h))
        tip[cid] = {"id": bid, "jh": jh, "seq": t["seq"] + len(raws), "time": time, "epoch": epoch}

    # interleave committees by block time: a block that needs another one is later
    cursor = {c: 0 for c in chains}

    def next_time(c):
        it = chains[c][cursor[c]]
        return it["time"] if it.get("empty") else header.read(bytes.fromhex(it["заголовок"]))["время"]

    while any(cursor[c] < len(chains[c]) for c in chains):
        c = min((c for c in chains if cursor[c] < len(chains[c])), key=lambda c: (next_time(c), c != registry))
        try:
            build(c, cursor[c])
        except (Bad, KeyError, ValueError) as e:
            check(False, f"history {c} {chains[c][cursor[c]]['h']}: {type(e).__name__} {e}")
            cursor[c] = len(chains[c])
            continue
        cursor[c] += 1

    # snapshots against the samples
    allsn = {}
    for (cid, h), inf in done.items():
        allsn[inf["full"]["hash"]] = inf["full"]
        allsn.update(inf["rng"])
    for name, x in common["снимки"].items():
        cid, h = name.split()
        inf = done.get((cid, int(h)))
        if inf is None:
            check(False, f"snapshot {name}: no block")
            continue
        cands = [inf["full"], *inf["rng"].values()]
        want_h = x["хеш"]
        if not any(s["hash"].hex() == want_h for s in cands):
            # range snapshot at the height s of a plan
            for n, f in ((n, v["содержание"][1]) for n, v in records.items() if v["содержание"][0] == "PLAN"):
                if f["вид"] == "перенос" and f["прежний"] == cid and f["h"] == int(h):
                    s = inf["state"]
                    sn = snapshot(range_elements(s, f["начало"], f["конец"])[0], inf["hd"], inf["entries"][-1]["запись"]["seq"], s["map"],
                                  ["диапазон", {"начало": f["начало"], "конец": f["конец"]}])
                    cands.append(sn)
                    allsn[sn["hash"]] = sn
        hit = [s for s in cands if s["hash"].hex() == want_h]
        check(bool(hit), f"snapshot {name}: hash")
        if not hit:
            hit = cands
        sn = hit[0]
        check([p.hex() if isinstance(p, bytes) else p for p in sn["parts"]] == ["".join(p) for p in x["части"]], f"snapshot {name}: parts")
        mine = [view(list(e)) for e in sn["els"]]
        theirs = x["элементы"]
        check(len(mine) == len(theirs), f"snapshot {name}: element count {len(mine)} {len(theirs)}")
        stream = b"".join(bytes.fromhex("".join(p)) for p in x["части"])
        check([e for e, _ in read_elems(stream)] == sn["els"], f"snapshot {name}: elements")
    for n, v in obj.items():
        if n.startswith("голова "):
            _, cid, h = n.split()
            check(H(0x23, blob[n]) in allsn and allsn[H(0x23, blob[n])]["head"] == blob[n], f"{n} head equals built")

    check(not ctx["from_inputs"], "binding missing in the state")

    # CLOSE: epoch of the plan; input 19: epoch of the key before the block; input 17: L compares its own R on s
    for (cid, h), inf in done.items():
        for e in inf["entries"]:
            name, f = content(e)
            if name == "CLOSE":
                pl, = [v["содержание"][1] for v in records.values() if v["содержание"][0] == "PLAN" and v["содержание"][1]["вид"] == "смена состава"
                       and v["содержание"][1]["комитет"] == cid and v["содержание"][1]["номер"] == f["номер"]]
                check(pl["epoch"] == inf["hd"]["epoch"] + 1, f"epoch of CLOSE {cid} {h}")
            elif name == "COPIES":
                got = [v[1] for n, v in obj.items() if samples[n]["вид"] == "вход" and v[0] == "копии проверены" and v[1]["номер"] == f["номер"]]
                check(got and all(x["epoch"] == done[(cid, h - 1)]["state"]["keys16"][x["комитет"]]["epoch"] for x in got[0]["подписи"]), f"epochs of COPIES {h}")
    for n, v in obj.items():
        if samples[n]["вид"] == "вход" and v[0] == "снимок сверен":
            x = v[1]
            pl, = [r["содержание"][1] for r in records.values() if r["содержание"][0] == "PLAN" and r["содержание"][1]["вид"] == "перенос"
                   and r["содержание"][1]["номер"] == x["номер"]]
            inf = done[(pl["прежний"], x["h"])]
            st = inf["state"]
            sn = snapshot(range_elements(st, pl["начало"], pl["конец"])[0], inf["hd"], inf["entries"][-1]["запись"]["seq"], st["map"],
                          ["диапазон", {"начало": pl["начало"], "конец": pl["конец"]}])
            check(sn["hash"] == x["снимок"] and x["h"] == pl["h"], f"{n}: not the snapshot of L on s")

    # G and the shift of the scale
    for (cid, h), inf in done.items():
        for e in inf["entries"]:
            name, f = content(e)
            if name == "BORDER":
                shut, = [content(v)[1] for v in inf["state"]["serv"].values()
                         if content(v)[0] == "SHUT" and content(v)[1]["номер"] == f["номер"]]
                sh, = [v for a, (b, v) in inf["state"]["ranges"].items() if a <= shut["начало"] and shut["конец"] <= b]
                check(f["G"] == h + (sh[1] if sh[0] == "плюс" else -sh[1]), f"G of BORDER {cid} {h}")
            elif name == "OPEN":
                g_, = {content(x)[1]["G"] for i in done.values() for x in i["entries"]
                       if content(x)[0] == "BORDER" and content(x)[1]["снимок"] == f["снимок"]}
                d = g_ + 1 - h
                check(f["сдвиг"] == (["плюс", d] if d >= 0 else ["минус", -d]), f"shift of OPEN {cid} {h}")

    # hashes written in records
    for n, v in records.items():
        name, f = v["содержание"]
        if name in ("BORDER", "MAP", "OPEN", "COPIES"):
            check(any(f["снимок"] in i["rng"] for i in done.values()), f"{n} range snapshot hash")
        if name == "CLOSE":
            inf, = [i for i in done.values() if any(e["запись"] == v for e in i["entries"])]
            check(f["снимок"] == inf["full"]["hash"], f"{n} close hash")
        if name == "FREEZE":
            inf, = [i for i in done.values() if any(e["запись"] == v for e in i["entries"])]
            check(f["снимок"] == inf["full"]["hash"], f"{n} freeze hash")
    for n, v in obj.items():
        if samples[n]["вид"] == "вход" and v[0] != "копии проверены":
            check(v[1]["снимок"] in allsn, f"{n}: snapshot hash built")

    # verification of every snapshot by the five steps
    def want(sn):
        h = sn["h"]
        return {n: h[n] for n, _ in place}, h["область"]

    for (cid, h), inf in done.items():
        for sn in [inf["full"], *inf["rng"].values()]:
            pl, ar = want(sn)
            try:
                check_snapshot(sn["head"], sn["parts"], sn["hash"], pl, ar, inf["hd"]["корень"])
                check(True, "")
            except Bad as e:
                check(False, f"verify {cid} {h} {ar[0]}: {e}")

    # restore from every height and replay
    for cid, items in chains.items():
        blocks = [done[(cid, it["h"])] for it in items if (cid, it["h"]) in done]
        for i, inf in enumerate(blocks):
            sn = inf["full"]
            try:
                es = check_snapshot(sn["head"], sn["parts"], sn["hash"], *want(sn), inf["hd"]["корень"])
                s = load(cid, registry, es, sn["h"]["карта"] if cid != registry else 0)
                for e in inf["entries"]:
                    if content(e)[0] == "FREEZE":
                        s["serv"][e["запись"]["seq"]] = e
                c = {**ctx, "pending": [n for n, v in s["keys16"].items() if v["начало"] == ZERO]}
                for old in blocks[:i + 1]:
                    for e in old["entries"]:
                        name, f = content(e)
                        if name in ("SHUT", "BORDER", "MOVED", "REOPEN", "OPEN", "MAP", "MOVE_CANCEL", "COPIES", "WINDOW") or (
                                name == "PLAN" and f["вид"] == "перенос"):
                            again = {**e, "h": inf["hd"]["h"] + 1, "время": inf["hd"]["время"] + 1,
                                     "запись": {**e["запись"], "seq": sn["h"]["through"] + 1}}
                            apply = apply_registry if cid == registry else apply_committee
                            check(rejected(lambda: apply(copy.deepcopy(s), again, c)),
                                  f"repeat of {name} {e['запись']['seq']} accepted at {cid} {inf['hd']['h']}")
                prev = inf
                for nxt in blocks[i + 1:]:
                    exec_block(s, cid, {"прежний": prev["id"]}, nxt["entries"], c)
                    full, _ = take_snapshots(s, cid, nxt["hd"], nxt["entries"], c)
                    # hashes are compared at every height that has records and at the last one
                    check(root14(full["h"]["корни"]) == nxt["root"], f"restore {cid} {inf['hd']['h']} root at {nxt['hd']['h']}")
                    check(full["hash"] == nxt["full"]["hash"], f"restore {cid} {inf['hd']['h']} hash at {nxt['hd']['h']}")
                    prev = nxt
            except (Bad, KeyError, ValueError) as e:
                check(False, f"restore {cid} {inf['hd']['h']}: {type(e).__name__} {e}")

    rule_tests(done, gid, registry, ctx)
    snapshot_damage(done)
    plan_tests(done, records, g, registry)
    signatures(obj, samples, done, comps, registry)


def snapshot_damage(done):
    cands = [(i, s) for i in done.values() for s in [i["full"], *i["rng"].values()]]
    cands = sorted(cands, key=lambda x: -x[1]["h"]["элементов"])
    picks = [next(c for c in cands if c[1]["h"]["область"][0] == k) for k in ("комитет", "диапазон")]
    for inf, sn in picks:
        h = sn["h"]
        args = ({n: h[n] for n, _ in place}, h["область"], inf["hd"]["корень"])
        run = lambda parts, hb=sn["head"], hh=sn["hash"]: check_snapshot(hb, parts, hh, *args)
        p = sn["parts"]
        for name, bad in (("missing part", p[:-1]), ("extra part", p + p[-1:]), ("foreign part", [bytes(len(p[0]))] + p[1:]),
                          ("short part", p[:-1] + [p[-1][:-1]])):
            check(rejected(lambda: run(bad)), name)

        def rebuilt(stream, count):
            nh = {**h, "байт": len(stream), "элементов": count,
                  "части": [H(0x24, i.to_bytes(4, "big") + stream[i * PART:(i + 1) * PART]) for i in range((len(stream) + PART - 1) // PART)]}
            hb = head.write(nh)
            return run([stream[i:i + PART] for i in range(0, len(stream), PART)], hb, H(0x23, hb))

        enc = [elem.write(e) for e in sn["els"]]
        check(rejected(lambda: rebuilt(b"".join([enc[1], enc[0]] + enc[2:]), len(enc))), "swapped elements")
        check(rejected(lambda: rebuilt(b"".join(enc), len(enc) + 1)), "element count")
        check(rejected(lambda: rebuilt(b"".join(enc) + b"\0", len(enc))), "extra byte in stream")
        foreign = (1, {"позиция": {"код": 1, "право": b"\xff" * 32}, "имя": "free"}, 1)
        more = sorted(sn["els"] + [foreign], key=lambda e: kb(e[0], e[1]))
        ranges = [(e[1]["начало"], e[2]["конец"]) for e in sn["els"] if e[0] == 32]
        if not any(inr(b"\x01" + b"\xff" * 32, a, b) for a, b in ranges):
            check(rejected(lambda: rebuilt(b"".join(map(elem.write, more)), len(more))), "element of another range")


def rule_tests(done, gid, registry, ctx):
    # REOPEN without SHUT is valid and SHUT of the same p after it is not
    cid, inf = next((c, i) for (c, h), i in done.items() if c != registry and i["state"]["ranges"] and not i["state"]["serv"])
    s = copy.deepcopy(inf["state"])
    a, (b, _) = next(iter(s["ranges"].items()))
    seq = inf["full"]["h"]["through"]
    mk = lambda name, f, n: {"h": inf["hd"]["h"] + 1, "место": n, "время": inf["hd"]["время"] + 1,
                             "запись": {"store_v": 1, "owner": cid, "seq": seq + n, "содержание": [name, f]}}
    shut = mk("SHUT", {"номер": 999, "план": ["своя", {"seq": 1}], "начало": a, "конец": b}, 2)
    check(not rejected(lambda: apply_committee(copy.deepcopy(s), shut, ctx)), "SHUT alone")
    reopen = mk("REOPEN", {"номер": 999, "отмена": ["своя", {"seq": 1}]}, 1)
    check(not rejected(lambda: apply_committee(s, reopen, ctx)) and (seq + 1) in s["serv"], "REOPEN without SHUT")
    check(rejected(lambda: apply_committee(s, shut, ctx)), "SHUT after REOPEN")

    # snapshot of several parts
    big = copy.deepcopy(inf["state"])
    for i in range(6000):
        balance(big, rk(hashlib.sha256(i.to_bytes(4, "big")).digest()))
    lo, hi = bytes(33), b"\xff" * 33
    big["ranges"] = {lo: (hi, ["плюс", 0])}
    sn = snapshot(elements(big), inf["hd"], seq, big["map"], ["комитет", {}])
    h = sn["h"]
    args = ({n: h[n] for n, _ in place}, h["область"])
    run = lambda parts: check_snapshot(sn["head"], parts, sn["hash"], *args)
    p = sn["parts"]
    ends, at = set(), 0
    for e in sn["els"]:
        at += len(elem.write(e))
        ends.add(at)
    check(len(p) >= 2 and PART not in ends, "element across the part boundary")
    check(not rejected(lambda: run(p)) and run(p) == sn["els"], "several parts read")
    check(rejected(lambda: run(p[::-1])), "swapped parts")
    for i in range(len(p)):
        check(rejected(lambda: run(p[:i] + p[i + 1:])), "skipped part")

    # records of one X, owners of different length: "B" (01 42) before "AA" (02 41 41)
    hgt = next(v for i in done.values() for v in i["state"]["ops"].values() if v[1])
    x = {k: v for k, v in hgt[1][0].items() if k != "время"}
    two = [{**x, "запись": {**x["запись"], "owner": o, "seq": n}} for o, n in (("AA", 1), ("B", 2))]
    st = new_state("B")
    oid = content(x)[1].get("op_id") or content(x)[1]["привязка"]["op_id"]
    st["ops"][opid.write(oid)] = [hgt[0], two]
    el, = [e for e in elements(st) if e[0] == 33]
    check([y["запись"]["owner"] for y in el[2]["записи"]] == ["B", "AA"], "order of owners")
    check(not rejected(lambda: elem.read(elem.write(el))), "order of owners read")
    bad = (33, el[1], {**el[2], "записи": el[2]["записи"][::-1]})
    check(rejected(lambda: elem.read(elem.write(bad))), "wrong order of owners")

    # 12 windows of a committee: 10 stay
    st = copy.deepcopy(done[(registry, 1)]["state"])
    st["serv"] = {}
    name = next(iter(st["keys16"]))
    for n in (3, 1, 12, 2, 4, 5, 6, 7, 8, 9, 10, 11):
        st["serv"][100 + n] = {"h": 1, "место": 0, "время": 0, "запись": {"store_v": 1, "owner": registry, "seq": 100 + n, "содержание": [
            "WINDOW", {"комитет": name, "итоги": {"окно": n}}]}}
    prune(st)
    check(sorted(content(v)[1]["итоги"]["окно"] for v in st["serv"].values()) == list(range(3, 13)), "10 of 12 windows")


def plan_tests(done, records, g, registry):
    for (cid, h), inf in done.items():
        if cid != registry:
            continue
        for e in inf["entries"]:
            if content(e)[0] != "PLAN" or content(e)[1]["вид"] != "перенос":
                continue
            f = content(e)[1]
            s = done[(cid, h - 1)]["state"]
            valid = lambda s=s, f=f: plan_valid(s, f, g["планы"])
            check(not rejected(valid), f"plan {f['номер']} valid")
            check(rejected(lambda: valid(f={**f, "номер": f["номер"] + 1})), "plan number")
            check(rejected(lambda: valid(f={**f, "карта": f["карта"] + 1})), "plan foreign map")
            check(rejected(lambda: valid(f={**f, "h": f["h"] + 1})), "plan wrong height")
            nowin = {**s, "serv": {k: v for k, v in s["serv"].items() if not (content(v)[0] == "WINDOW" and content(v)[1]["комитет"] == f["прежний"])}}
            check(rejected(lambda: valid(s=nowin)), "plan without window")
            if f["состав"] is None:
                check(rejected(lambda: valid(f={**f, "состав": g["комитеты"][0]["состав"]})), "plan extra composition")
            else:
                check(rejected(lambda: valid(f={**f, "состав": f["состав"][::-1]})), "plan wrong composition")
                check(rejected(lambda: valid(f={**f, "состав": None})), "plan no composition")
            # 1024 / 1025 map rows: fill the space above the plan range with tiny rows
            rows = s["mapkey"]["строки"]
            host = next(x for x in rows if x["начало"] <= f["начало"] and f["конец"] <= x["конец"])
            grown = len(split(rows, f["начало"], f["конец"], f["комитет"]))
            for total, ok in ((1024, True), (1025, False)):
                extra = total - grown
                width = lambda x: int.from_bytes(x["конец"], "big") - int.from_bytes(x["начало"], "big")
                # fill a row that does not hold the plan range with tiny rows
                at = max((i for i, x in enumerate(rows) if x is not host), key=lambda i: width(rows[i]))
                base, prev, fill = int.from_bytes(rows[at]["начало"], "big"), rows[at]["начало"], []
                for i in range(1, extra + 1):
                    cut = (base + i).to_bytes(33, "big")
                    fill.append({**rows[at], "начало": prev, "конец": cut})
                    prev = cut
                big = rows[:at] + fill + [{**rows[at], "начало": prev}] + rows[at + 1:]
                maprow_ok(big)
                check(len(split(big, f["начало"], f["конец"], f["комитет"])) == total, "row count built")
                s2 = {**s, "mapkey": {**s["mapkey"], "строки": big}}
                check(rejected(lambda: valid(s=s2)) != ok, f"plan {f['номер']} rows {total}")


def signatures(obj, samples, done, comps, registry):
    def comp_at(cid, epoch):
        return comps[(cid, epoch)]

    def test(what, pub, m, fields, kind, sig):
        msg = m.write(fields)
        check(verify(pub, msg, sig, ctx_of(kind)), f"{what} signature")

    def tamper(what, pub, m, fields, kind, sig):
        msg = m.write(fields)
        for n, v in fields.items():
            if n == "вид":
                continue
            if isinstance(v, bytes):
                nv = bytes([v[0] ^ 1]) + v[1:]
            elif isinstance(v, str):
                nv = v[:-1] + ("A" if v[-1] != "A" else "B")
            else:
                nv = v + 1
            bad = m.write({**fields, n: nv})
            check(not verify(pub, bad, sig, ctx_of(kind)), f"{what} changed {n} accepted")
        other = kind + 1 if kind < 0x8b else 0x89
        check(not verify(pub, bytes([other]) + msg[1:], sig, ctx_of(other)), f"{what} changed purpose accepted")
        check(not verify(pub, msg, sig, ctx_of(other)), f"{what} changed ctx accepted")

    gid = H(0x01, genesis.write(obj["genesis"]))
    base = lambda cid, ep: {"алгоритм": 1, "genesis_id": gid, "chain_id": obj["genesis"]["chain_id"], "комитет": cid, "epoch": ep, "rules_v": 1}
    KINDS = {"снимок сверен": (M89, 0x89), "готовность к переносу": (M8A, 0x8a), "копия проверена": (M8B, 0x8b)}
    tampered = set()

    def one(what, pub, kname, fields, sig):
        m, kind = KINDS[kname]
        test(what, pub, m, fields, kind, sig)
        if kind not in tampered:
            tampered.add(kind)
            tamper(what, pub, m, fields, kind, sig)

    for n, v in obj.items():
        kind = samples[n]["вид"]
        if kind == "вход":
            name, f = v
            for x in f["подписи"]:
                if name == "копии проверены":
                    cid, ep, kname = x["комитет"], x["epoch"], "копия проверена"
                    fields = {"вид": kname, **base(cid, ep), "план": f["номер"], "снимок": f["снимок"]}
                else:
                    cid, ep, kname = f["комитет"], f["epoch"], name
                    fields = {"вид": kname, **base(cid, ep), "план": f["номер"], "h": f["h"]}
                    if name == "готовность к переносу":
                        fields["блок"] = f["блок"]
                    fields["снимок"] = f["снимок"]
                one(f"{n} {x['номер']}", comp_at(cid, ep)[x["номер"]]["ключ голоса"], kname, fields, x["подпись"])
        elif kind == "сообщение К1":
            b = v["тело"]
            f = b["сообщение"]
            one(n, comp_at(f["комитет"], f["epoch"])[b["номер"]]["ключ голоса"], f["вид"], f, b["подпись"])
        elif kind == "сообщение К4" and v["метод"] == "запись переноса":
            src, p = v["тело"]["источник"], v["тело"]["путь"]
            hd, ct = src["заголовок"], src["сертификат"]
            raw_rec = record.write(p["запись"])
            inf = done.get((hd["комитет"], hd["h"]))
            check(inf is not None and inf["hd"] == hd, n + " header from history")
            check(ct["блок"] == H(0x30, header.write(hd)) and all(ct[k] == hd[k] for k, _ in place), n + " certificate place")
            if inf:
                i = p["место"]
                check(inf["raws"][i] == raw_rec and p["прежний хеш журнала"] == inf["jh_before"], n + " path record")

                def sib(leaves, i):
                    if len(leaves) == 1:
                        return []
                    k = 1
                    while k * 2 < len(leaves):
                        k *= 2
                    if i < k:
                        return [mtree(leaves[k:])] + sib(leaves[:k], i)
                    return [mtree(leaves[:k])] + sib(leaves[k:], i - k)
                check(p["соседи"] == sib(inf["raws"], i), n + " siblings")
            comp = comp_at(hd["комитет"], hd["epoch"])
            weight = 0
            for x in ct["подписи"]:
                fields = {"вид": ct["вид"], **{k: ct[k] for k, _ in place}, "алгоритм": 1, "r": ct["r"], "за": ct["блок"]}
                check(verify(comp[x["номер"]]["ключ голоса"], VOTE.write(fields), x["подпись"], ctx_of(0x82)), n + " vote")
                weight += comp[x["номер"]]["вес"]
            check(3 * weight > 2 * sum(c["вес"] for c in comp), n + " quorum")


if __name__ == "__main__":
    main(sys.argv[1])
    print(f"checks: {checks}, errors: {len(errors)}")
    for e in errors[:40]:
        print("  " + e)
    sys.exit(1 if errors else 0)
