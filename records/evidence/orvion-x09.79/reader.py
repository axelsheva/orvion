#!/usr/bin/env python3
"""Второе независимое чтение журнала голосов P1 (format-votes.md)."""
import hashlib, subprocess, sys, json, tempfile

MAX = 999_999_999_999
BLOCK = 4096
MAXDATA = 2_097_152

class Refuse(Exception): pass
class Lost(Exception): pass

def need(c, why):
    if not c: raise Refuse(why)

# ---------- кодек: тип = (чтение(buf,pos)->(v,pos), запись(v,out)) ----------
class T:
    def __init__(s, r, w, j=None): s.r, s.w, s.j = r, w, j or (lambda x: x)

def take(b, p, n):
    need(p + n <= len(b), "обрыв")
    return b[p:p+n], p+n

def num(w, lo=0, hi=None):
    hi = 256**w - 1 if hi is None else hi
    def r(b, p):
        x, p = take(b, p, w); v = int.from_bytes(x, "big")
        need(lo <= v <= hi, "число вне предела"); return v, p
    def wr(v, o):
        need(lo <= v <= hi, "число вне предела"); o += v.to_bytes(w, "big")
    t = T(r, wr); NUMS.append((w, lo, hi, t)); return t

NUMS = []
def code(*allowed, names=None):
    t = num(1)
    def r(b, p):
        v, p = t.r(b, p); need(v in allowed, "код не из таблицы"); return v, p
    def wr(v, o):
        need(v in allowed, "код не из таблицы"); t.w(v, o)
    back = {n: c for c, n in (names or {}).items()}
    return T(r, wr, lambda x: back.get(x, x))

POOL = {}   # sha256 -> байты ключей и подписей (образцы их сокращают)
def raw_j(x):
    if " байт, SHA-256 " in x: return POOL[x.split()[-1]]
    return bytes.fromhex(x)
def raw(n):
    def wr(v, o):
        need(len(v) == n, "длина поля"); o += v
    return T(lambda b, p: take(b, p, n), wr, raw_j)

LABEL_FIRST = set("ABCDEFGHIJKLMNOPQRSTUVWXYZ")
LABEL_REST = LABEL_FIRST | set("0123456789_")
def _label_ok(s):
    need(1 <= len(s) <= 32 and s[0] in LABEL_FIRST and set(s) <= LABEL_REST, "метка")
def _label_r(b, p):
    x, p = take(b, p, 1); x, p = take(b, p, x[0])
    s = x.decode("latin1"); _label_ok(s); return s, p
def _label_w(s, o):
    _label_ok(s); o.append(len(s)); o += s.encode("ascii")
label = T(_label_r, _label_w)

def opt(t):
    def r(b, p):
        x, p = take(b, p, 1); need(x[0] in (0, 1), "необязательное")
        return t.r(b, p) if x[0] else (None, p)
    def wr(v, o):
        if v is None: o.append(0)
        else: o.append(1); t.w(v, o)
    return T(r, wr, lambda x: None if x is None else t.j(x))

def lst(t, lo, hi, check=None):
    def r(b, p):
        x, p = take(b, p, 4); n = int.from_bytes(x, "big")
        need(lo <= n <= hi, "длина списка")
        out = []
        for _ in range(n):
            v, p = t.r(b, p); out.append(v)
        if check: check(out)
        return out, p
    def wr(v, o):
        need(lo <= len(v) <= hi, "длина списка")
        if check: check(v)
        o += len(v).to_bytes(4, "big")
        for x in v: t.w(x, o)
    return T(r, wr, lambda x: [t.j(y) for y in x])

def rec(*fields, check=None):
    def r(b, p):
        v = {}
        for name, t in fields:
            v[name], p = t.r(b, p)
        if check: check(v)
        return v, p
    def wr(v, o):
        need(set(v) == {n for n, _ in fields}, "поля записи")
        if check: check(v)
        for name, t in fields: t.w(v[name], o)
    def j(x):
        need(set(x) == {n for n, _ in fields}, "поля JSON")
        return {n: t.j(x[n]) for n, t in fields}
    return T(r, wr, j)

def var(table, names=None, flat=False):
    """Вариант: значение — (код, поля)."""
    def r(b, p):
        x, p = take(b, p, 1); need(x[0] in table, "код варианта")
        v, p = table[x[0]].r(b, p); return (x[0], v), p
    def wr(v, o):
        c, f = v; need(c in table, "код варианта"); o.append(c); table[c].w(f, o)
    back = {n: c for c, n in (names or {}).items()}
    def j(x):
        if flat:   # подписанные байты: поле «вид» называет вариант
            c = back[x["вид"]]; need(c in table, "код варианта")
            return (c, table[c].j({k: v for k, v in x.items() if k != "вид"}))
        c = back[x[0]]; return (c, table[c].j(x[1]))
    return T(r, wr, j)

def decode(t, b):
    v, p = t.r(b, 0); need(p == len(b), "лишние байты"); return v

def encode(t, v):
    o = bytearray(); t.w(v, o); return bytes(o)

# ---------- типы format.md / format-net.md ----------
u8, u16, u32 = num(1), num(2), num(4)
u64 = num(8, 0, MAX); pos = num(8, 1, MAX)
time_ = num(8, 0, 253_402_300_799_999)
ver = num(2, 1, 1); alg = num(1, 1, 1)
h32 = raw(32); SIG = raw(3309); KEY = raw(1952)
valno = num(2, 0, 99)
PLACE = (("genesis_id", h32), ("chain_id", label), ("комитет", label), ("epoch", u64), ("rules_v", ver), ("h", pos))

def increasing(xs):
    need(all(a["номер"] < b["номер"] for a, b in zip(xs, xs[1:])), "порядок номеров")

def vote_msg(kind):
    return rec(("алгоритм", alg), *PLACE, ("r", u32), ("за", opt(h32)))
PROPOSAL = rec(("алгоритм", alg), *PLACE, ("r", u32), ("блок", h32), ("vr", opt(u32)))
# подписанные байты: вариант по первому байту
KN = {0x80: "предложение", 0x81: "предголос", 0x82: "голос"}
MSG = var({0x80: PROPOSAL, 0x81: vote_msg(0x81), 0x82: vote_msg(0x82)}, KN, True)
MSG_VOTE = var({0x81: vote_msg(0x81), 0x82: vote_msg(0x82)}, KN, True)
MSG_PROP = var({0x80: PROPOSAL}, KN, True)
READY_MSG = var({0x83: rec(("алгоритм", alg), *PLACE, ("план", pos), ("блок", h32), ("снимок", h32))}, {0x83: "готовность"}, True)
VOTE_S = rec(("сообщение", MSG_VOTE), ("номер", valno), ("подпись", SIG))
PROP_S = rec(("сообщение", MSG_PROP), ("номер", valno), ("подпись", SIG))

def sigset(*kinds):
    return rec(("версия", ver), ("вид", code(*kinds, names=KN)), ("алгоритм", alg), *PLACE, ("r", u32), ("блок", h32),
               ("подписи", lst(rec(("номер", valno), ("подпись", SIG)), 1, 100, increasing)))
def rc_check(v):
    if v["тип"] == 2: need(all(s["вид"] == 0x82 for s in v["подписи"]), "в типе «голоса» вид 82")
ROUNDCERT = rec(("версия", ver), ("тип", code(1, 2, names={1: "пропуск", 2: "голоса"})), ("алгоритм", alg), *PLACE, ("r", u32),
    ("подписи", lst(rec(("номер", valno), ("вид", code(0x81, 0x82, names=KN)), ("за", opt(h32)), ("подпись", SIG)), 1, 100, increasing)),
    check=rc_check)

POSITION = rec(("код", code(1)), ("право", h32))
OPID = rec(("позиция", POSITION), ("связь", h32))
INTENT = rec(("chain_id", label), ("intent_v", ver), ("kind", code(1)), ("source", h32), ("recipient", h32),
    ("amount", pos), ("expiry", pos), ("replay_key", raw(16)), ("fee_limit", u64), ("priority", code(1, 2, 3)),
    ("mode", code(1)), ("protection_v", ver))
REQID = rec(("позиция", POSITION), ("случайная часть", raw(16)))
REQKEY = rec(("chain_id", label), ("authority", h32), ("method", code(1, 2)), ("request_id", REQID))
PERMIT = rec(("алгоритм", alg), ("ключ", KEY), ("подпись", SIG))
def members_check(m): need(len(set(m)) == len(m), "разные комитеты")
BINDING = rec(("op_id", OPID), ("намерение", INTENT), ("rules_v", ver), ("epoch", u64), ("bound_map", u64),
    ("members", lst(label, 1, 2, members_check)), ("decider", label), ("fee", u64), ("fee_base", u64))
SIDE = code(1, 2); REASON = code(1, 2, 3, 4, 5)
REF = var({1: rec(("seq", pos)), 2: rec(("комитет", label), ("блок", h32), ("место", num(4, 0, 65534)))}, {1: "своя", 2: "чужая"})
BAL = rec(*[(n, u64) for n in ("free", "reserved", "order_reserved", "pledged", "accrued_fee", "pending_credit")])
POSTING = var({1: rec(("released", u64), ("accrued", u64), ("burned", u64)), 2: rec(("amount", pos)),
    3: rec(("amount", pos)), 4: rec(("amount", pos)), 5: rec()}, {1: "списание", 2: "зачисление", 3: "возврат", 4: "отмена", 5: "нет"})

def validators_check(vs):
    need(sum(v["вес"] for v in vs) <= MAX, "сумма весов")
    k = [v["ключ голоса"] for v in vs]; n = [x for v in vs for x in v["ключи узлов"]]
    need(len(set(k)) == len(k) and len(set(n)) == len(n), "повтор ключа в составе")
VALIDATOR = rec(("оператор", label), ("алгоритм", alg), ("ключ голоса", KEY), ("ключи узлов", lst(KEY, 1, 4)), ("вес", pos))
COMPOSITION = lst(VALIDATOR, 4, 16, validators_check)
READY_F = (("комитет", label), ("epoch", pos), ("номер", pos), ("h", pos), ("блок", h32), ("снимок", h32))

CONTENT = var({
    1: rec(("запрос", REQKEY), ("привязка", BINDING)),
    2: rec(("запрос", REQKEY), ("op_id", OPID), ("намерение", INTENT)),
    3: rec(("запрос", REQKEY), ("op_id", OPID), ("намерение", INTENT), ("height", pos), ("fee", u64), ("ответ", code(1, 2))),
    4: rec(("запрос", REQKEY), ("op_id", OPID), ("expiry", pos), ("position", u64), ("height", pos), ("ответ", code(1, 2, 3, 4))),
    5: rec(("сторона", SIDE), ("привязка", BINDING), ("сумма", pos)),
    6: rec(("сторона", SIDE), ("привязка", BINDING), ("причина", REASON), ("остатки", BAL)),
    7: rec(("op_id", OPID), ("сторона", SIDE), ("verdict", code(0, 1, 2, 3, 4, 5)), ("основание", REF), ("height", pos)),
    8: rec(("прежняя", u64), ("новая", pos), ("epoch", u64)),
    9: rec(("op_id", OPID), ("основание", code(1, 2, 3, 4)), ("height", pos)),
    10: rec(("op_id", OPID), ("сторона", SIDE), ("итог", REF), ("проводка", POSTING)),
    13: rec(("вид", code(1)), ("комитет", label), ("epoch", pos), ("номер", pos), ("состав", COMPOSITION)),
    14: rec(("план", REF), ("номер", pos), ("снимок", h32)),
    15: rec(*READY_F),
    16: rec(("комитет", label), ("план", REF), ("закрытие", REF), ("готовность", REF), ("h", pos), ("снимок", h32)),
    17: rec(("номер", pos), ("прежняя", h32), ("карта", u64), ("состав", COMPOSITION), ("rules_v", ver), ("wire_v", ver), ("protection_v", ver)),
    18: rec(("номер", pos), ("снимок", h32)),
    19: rec(("номер", pos), ("заморозка", pos)),
}, {1: "BIND", 2: "LINK", 3: "DENY", 4: "READ", 5: "PREPARE", 6: "REFUSE", 7: "EVIDENCE", 8: "HEIGHT", 9: "RESULT",
    10: "APPLY", 13: "PLAN", 14: "CLOSE", 15: "READY", 16: "HANDOVER", 17: "POINT", 18: "FREEZE", 19: "CANCEL"})
ROLE = rec(("store_v", ver), ("owner", label), ("seq", pos), ("содержание", CONTENT))
HEADER = rec(("версия", ver), *PLACE, ("прежний", h32), ("время", time_), ("корень", h32), ("хеш журнала", h32),
             ("записей", num(4, 1, 65535)), ("хеш тела", h32))
CERT = sigset(0x82)
SOURCE = rec(("заголовок", HEADER), ("сертификат", CERT))
PATH = rec(("прежний хеш журнала", h32), ("место", num(4, 0, 65534)), ("соседи", lst(h32, 0, 16)), ("запись", ROLE))
INPUT = var({
    1: rec(("запрос", REQKEY), ("намерение", INTENT), ("разрешение", PERMIT), ("обращение", PERMIT)),
    2: rec(("запрос", REQKEY), ("op_id", OPID), ("expiry", pos), ("обращение", PERMIT)),
    3: rec(("источник", num(4, 0, 65534)), ("путь", PATH)),
    16: rec(*READY_F, ("алгоритм", alg), ("подписи", lst(rec(("номер", valno), ("подпись", SIG)), 1, 100, increasing))),
}, {1: "подача", 2: "статус", 3: "подтверждение", 16: "готовность"})
BODY = rec(("версия", ver), ("источники", lst(SOURCE, 0, 65535)), ("входы", lst(INPUT, 0, 65535)), ("записи", lst(ROLE, 1, 65535)))

def block_size(v):
    need(len(encode(HEADER, v["заголовок"])) + len(encode(BODY, v["тело"])) <= 983_040, "блок больше 983040")
BLOCKREC = rec(("заголовок", HEADER), ("тело", BODY))
def _blk_r(b, p):
    v, q = BLOCKREC.r(b, p); need(q - p <= 983_040, "блок больше 983040"); return v, q
def _blk_w(v, o):
    n = len(o); BLOCKREC.w(v, o); need(len(o) - n <= 983_040, "блок больше 983040")
BLK = T(_blk_r, _blk_w, BLOCKREC.j)

# ---------- записи журнала голосов ----------
LOCK = rec(("r", u32), ("блок", h32))
def sig_check(v):
    k, m = v["сообщение"]
    if k == 0x82 and m["за"] is not None:
        need(v["блокировка"] == {"r": m["r"], "блок": m["за"]}, "блокировка голоса за блок")
    for f in ("блокировка", "возможное решение"):
        need(v[f] is None or v[f]["r"] <= m["r"], "раунд поля больше r")
def proofs_check(v):
    a, b = v["первый"]["заголовок"], v["второй"]["заголовок"]
    need(a["комитет"] == b["комитет"] and a["h"] == b["h"], "источники: комитет и h")
    need(block_id(a) < block_id(b), "источники: разные ID, первым меньший")

def H(purpose, data): return hashlib.sha256(bytes([purpose]) + data).digest()
def block_id(header): return H(0x30, encode(HEADER, header))

def only(name, t):
    r = rec((name, t))
    return T(r.r, r.w, lambda x: {name: t.j(x)})
STOP = var({
    1: only("свидетельство", var({1: VOTE_S, 2: PROP_S, 3: rec(("сообщение", READY_MSG), ("подпись", SIG))},
        {1: "голос", 2: "предложение", 3: "готовность"})),
    2: rec(("первый", SOURCE), ("второй", SOURCE), check=proofs_check),
    3: rec(("блок", BLK), ("сертификат", CERT)),
    4: only("сообщение", MSG),
    5: only("сообщение", READY_MSG),
    6: rec(("h", pos), ("r", u32)),
}, {1: "чужая подпись нашим ключом", 2: "противоречие истории", 3: "решён неверный блок",
    4: "просят вторую подпись", 5: "просят вторую готовность", 6: "повтор не сошёлся"})
WKIND = code(0x80, 0x81, 0x82, names=KN)
KINDS = {
    16: ("подпись", rec(("сообщение", MSG), ("подпись", SIG), ("блокировка", opt(LOCK)), ("возможное решение", opt(LOCK)), check=sig_check)),
    17: ("готовность", rec(("сообщение", READY_MSG), ("подпись", SIG))),
    18: ("остановка", STOP),
    19: ("выход", rec(("остановка", h32), ("основание", code(1, 2, names={1: "восстановление подтверждено", 2: "блок верен"})))),
    20: ("сводка", rec(("genesis_id", h32), ("chain_id", label), ("комитет", label), ("ключ", KEY), ("первая", pos))),
    21: ("тело блока", BLK),
    22: ("кворум предголосов", sigset(0x81)),
    23: ("сертификат раунда", ROUNDCERT),
    24: ("принятый блок", rec(("блок", BLK), ("сертификат", CERT))),
    32: ("вход «голос»", VOTE_S),
    33: ("вход «предложение»", PROP_S),
    34: ("вход «кворум»", sigset(0x81)),
    35: ("вход «таймер»", rec(("h", pos), ("r", u32), ("таймер", code(1, 2, 3, names={1: "предложение", 2: "предголоса", 3: "голоса"})))),
    36: ("вход «отказ»", rec(("h", pos), ("r", u32), ("вид", WKIND))),
    37: ("вход «значение»", rec(("h", pos), ("r", u32), ("vr", opt(u32)), ("ведущий", valno), ("блок", h32), ("ответ", code(1, 2, names={1: "верен", 2: "неверен"})))),
}

def read_rec(kind, data):
    need(kind in KINDS, "вид записи")
    need(1 <= len(data) <= MAXDATA, "длина данных")
    return decode(KINDS[kind][1], data)

def write_rec(kind, value):
    need(kind in KINDS, "вид записи")
    b = encode(KINDS[kind][1], value)
    need(1 <= len(b) <= MAXDATA, "длина данных")
    return b

def stop_id(data): return H(0x42, data)

# ---------- рамка, цепочка, группы, граница ----------
def chain(prev, no, kind, data):
    return H(0x40, prev + no.to_bytes(8, "big") + bytes([kind]) + data)

def frame(prev, no, kind, data):
    need(1 <= len(data) <= MAXDATA and 1 <= no <= MAX, "рамка")
    h = chain(prev, no, kind, data)
    return len(data).to_bytes(4, "big") + no.to_bytes(8, "big") + bytes([kind]) + data + h, h

def write_group(part, prev, no, records):
    """part: bytearray части; records: [(вид, данные)]. Группа с нового блока."""
    part += bytes(-len(part) % BLOCK)
    for kind, data in records:
        if BLOCK - len(part) % BLOCK < 4: part += bytes(-len(part) % BLOCK)
        no += 1
        f, prev = frame(prev, no, kind, data); part += f
    return prev, no

BORDER_F = (("версия", ver), ("номер журнала", h32), ("группа", u64), ("последняя запись", u64),
            ("хеш последней записи", h32), ("файл конца", pos), ("место конца", num(8, 0, 67_108_864)),
            ("первый нужный файл", pos), ("хеш перед ним", h32))
def write_border(v):
    b = encode(rec(*BORDER_F), v); return b + H(0x41, b)
def read_border(b):
    need(len(b) == 170, "длина границы")
    need(H(0x41, b[:138]) == b[138:], "хеш границы")
    return decode(rec(*BORDER_F), b[:138])

def scan(files, border):
    """files: {номер части: байты}. Возвращает [(номер, вид, данные, хеш, файл, конец)] до границы."""
    last, lhash = border["последняя запись"], border["хеш последней записи"]
    prev = border["хеш перед ним"]
    out, no = [], None
    if last == 0:
        return out
    def accepted(): return no is not None and no >= last
    for fno in range(border["первый нужный файл"], border["файл конца"] + 1):
        if fno not in files: break
        b = files[fno]
        end = border["место конца"] if fno == border["файл конца"] else len(b)
        p = 0
        while p < end and not accepted():
            left = BLOCK - p % BLOCK
            n = int.from_bytes(b[p:p+4], "big") if left >= 4 and p + 4 <= len(b) else 0
            if left < 4 or n == 0:
                if any(b[p:p+left]): raise Lost("ненулевой остаток блока")
                p += left; continue
            q = p + 4 + 8 + 1 + n + 32
            if n > MAXDATA or q > min(end, len(b)): raise Lost("запись обрезана или длина неверна")
            k = int.from_bytes(b[p+4:p+12], "big"); kind = b[p+12]; data = b[p+13:q-32]; h = b[q-32:q]
            if k < 1 or k > MAX or (no is not None and k != no + 1): raise Lost("номер не подряд")
            if h != chain(prev, k, kind, data): raise Lost("цепочка хешей")
            no, prev = k, h
            out.append((k, kind, data, h, fno, q)); p = q
    if no != last or prev != lhash: raise Lost("раньше последней принятой или не та запись")
    if (out[-1][4], out[-1][5]) != (border["файл конца"], border["место конца"]): raise Lost("место конца не у последней записи")
    return out

# ---------- свёртка ----------
def place_of(kind, v):
    """Сообщения/наборы с местом, которые обязаны совпадать со сводкой."""
    if kind in (16, 17): return v["сообщение"][1]
    if kind == 21: return v["заголовок"]
    if kind in (22, 23, 34): return v
    if kind in (32, 33): return v["сообщение"][1]
    return None

def places(kind, v):
    if kind == 24: return [v["блок"]["заголовок"], v["сертификат"]]
    p = place_of(kind, v)
    return [p] if p else []

def height_of(kind, v):
    if kind in (35, 36, 37): return v["h"]
    if kind == 24: return v["блок"]["заголовок"]["h"]
    if kind == 18 or kind in (17, 19, 20): return None
    return place_of(kind, v)["h"]

class Fold:
    def __init__(s):
        s.summary = None; s.first = None; s.prevfirst = None
        s.sig = None; s.ready = None; s.stops = []   # (id, код причины)
        s.sigs = []; s.readies = []; s.high = []     # (h, вид записи, v, data)

    def add(s, kind, data):
        try: v = read_rec(kind, data)
        except Refuse as e: raise Lost(f"запись не читается: {e}")
        def no(c, why):
            if c: raise Lost(why)
        if s.summary is None:
            no(kind != 20, "первая запись — не сводка")
            s.summary = v; s.first = s.prevfirst = v["первая"]; return
        for p in places(kind, v):
            no(any(p[f] != s.summary[f] for f in ("genesis_id", "chain_id", "комитет")), "другая сеть или комитет")
        stopped = bool(s.stops)
        if kind == 20:
            no(any(v[f] != s.summary[f] for f in ("genesis_id", "chain_id", "комитет", "ключ")), "сводка: другая сеть, комитет или ключ")
            no(v["первая"] < s.prevfirst, "первая меньше прежней")
            s.prevfirst = v["первая"]
        elif kind == 16:
            if s.sig and s.sig[1] == data: return
            no(stopped, "подпись при остановке")
            no(s.sig and order(v["сообщение"]) <= order(s.sig[0]["сообщение"]), "подпись не позже последней")
            s.sig = (v, data); s.sigs.append((v, data))
        elif kind == 17:
            if s.ready and s.ready[1] == data: return
            no(stopped, "готовность при остановке")
            no(s.ready and v["сообщение"][1]["план"] <= s.ready[0]["сообщение"][1]["план"], "номер плана не больше прежнего")
            s.ready = (v, data); s.readies.append((v, data))
        elif kind == 18:
            i = stop_id(data)
            if all(x != i for x, _ in s.stops): s.stops.append((i, v[0]))
        elif kind == 19:
            found = [c for i, c in s.stops if i == v["остановка"]]
            no(not found, "выход: такой остановки нет")
            no(v["основание"] == 2 and found[0] != 3, "основание 2 не для этой причины")
            s.stops = [x for x in s.stops if x[0] != v["остановка"]]
        else:
            s.high.append((height_of(kind, v), kind, v, data))

    def state(s):
        if s.summary is None: raise Lost("нет ни одной записи")
        hs = [h for h, *_ in s.high]
        if s.sig: hs.append(s.sig[0]["сообщение"][1]["h"])
        # подписи не убывают по h, поэтому последняя — наибольшая
        if hs:
            h = max(hs)
            height = max(h + 1 if any(x == h and k == 24 for x, k, *_ in s.high) else h, s.first)
        else:
            height = s.first
        here = [(k, v, d) for x, k, v, d in s.high if x == height]
        sm = s.sig[0] if s.sig and s.sig[0]["сообщение"][1]["h"] == height else None
        certs = [(v, d) for k, v, d in here if k == 23]
        rounds = []
        if sm: rounds.append(sm["сообщение"][1]["r"])
        if certs: rounds.append(certs[-1][0]["r"])
        q = None
        for k, v, d in here:
            if k == 22 and (q is None or v["r"] > q[0]["r"]): q = (v, d)
        bodies = []
        for k, v, d in here:
            if k == 21:
                i = block_id(v["заголовок"])
                if i not in bodies: bodies.append(i)
        return {
            "первая": s.first,
            "последняя подпись": s.sig and s.sig[1],
            "готовность": s.ready and s.ready[1],
            "остановки": [i for i, _ in s.stops],
            "высота": height,
            "раунд": max(rounds, default=0),
            "блокировка": sm and sm["блокировка"],
            "возможное решение": sm and sm["возможное решение"],
            "сертификат раунда": certs[-1][1] if certs else None,
            "кворум": q and q[1],
            "тела": bodies,
            "входы": [(k, d) for k, v, d in here if 32 <= k <= 37],
        }

def order(msg):
    return (msg[1]["h"], msg[1]["r"], msg[0])

def fold(records):
    f = Fold()
    for kind, data in records: f.add(kind, data)
    return f

def recover(files, border, journal=None):
    if journal is not None and border["номер журнала"] != journal: raise Lost("не тот номер журнала")
    f = fold((k, d) for _, k, d, *_ in scan(files, border))
    f.state()
    return f

# ---------- правило подписи ----------
def ask_sign(f, msg_bytes, admitted=True):
    """Ответ модуля: ('подписать',) | ('вернуть', подпись) | ('отказ',) | ('отказ и остановка',)."""
    ready = msg_bytes[:1] == b"\x83"
    t = READY_MSG if ready else MSG
    msg = decode(t, msg_bytes)
    if f.stops or not admitted: return ("отказ",)
    if any(msg[1][k] != f.summary[k] for k in ("genesis_id", "chain_id", "комитет")): return ("отказ",)
    saved = f.readies if ready else f.sigs
    last = f.ready if ready else f.sig
    key = (lambda m: m[1]["план"]) if ready else order
    if last is None or key(msg) > key(last[0]["сообщение"]): return ("подписать",)
    for v, _ in saved:
        if encode(t, v["сообщение"]) == msg_bytes: return ("вернуть", v["подпись"])
    return ("отказ и остановка",)

# ---------- ML-DSA-65 через openssl, без файлов ----------
SPKI = bytes.fromhex("308207b2300b0609608648016503040312038207a100")
_vcache = {}
def verify(key, msg, sig):
    k = (key, msg, sig)
    if k not in _vcache:
        # openssl требует размер входа, канал не годится: безымянные временные файлы, имён на диске нет
        with tempfile.TemporaryFile() as fk, tempfile.TemporaryFile() as fm, tempfile.TemporaryFile() as fs:
            for f, blob in ((fk, SPKI + key), (fm, msg), (fs, sig)):
                f.write(blob); f.flush(); f.seek(0)
            fds = [f.fileno() for f in (fk, fm, fs)]
            p = subprocess.run(["openssl", "pkeyutl", "-verify", "-rawin", "-pubin", "-keyform", "DER",
                "-inkey", f"/dev/fd/{fds[0]}", "-in", f"/dev/fd/{fds[1]}", "-sigfile", f"/dev/fd/{fds[2]}",
                "-pkeyopt", "hexcontext-string:" + (b"ORVION" + msg[:2]).hex()], pass_fds=fds, capture_output=True)
        _vcache[k] = p.returncode == 0
    return _vcache[k]

# ================= проверки по образцам =================
N = [0, 0]
def check(c, what):
    N[0] += 1
    if not c:
        N[1] += 1
        if N[1] <= 40: print("ОШИБКА:", what)

def sha(b): return hashlib.sha256(b).hexdigest()

def refused(fn, what):
    try: fn(); check(False, "принято: " + what)
    except (Refuse, Lost): check(True, what)

def is_lost(fn, what):
    try: fn(); check(False, "не утрачен: " + what)
    except Lost: check(True, what)

def pool(v):
    if isinstance(v, bytes):
        if len(v) in (1952, 3309): POOL[sha(v)] = v
    elif isinstance(v, dict):
        for x in v.values(): pool(x)
    elif isinstance(v, (list, tuple)):
        for x in v: pool(x)

def state_json(st):
    h = lambda b: None if b is None else sha(b)
    lk = lambda l: l and {"r": l["r"], "блок": l["блок"].hex()}
    return {**st, "последняя подпись": h(st["последняя подпись"]), "готовность": h(st["готовность"]),
        "остановки": [i.hex() for i in st["остановки"]], "блокировка": lk(st["блокировка"]),
        "возможное решение": lk(st["возможное решение"]), "сертификат раунда": h(st["сертификат раунда"]),
        "кворум": h(st["кворум"]), "тела": [i.hex() for i in st["тела"]],
        "входы": [[KINDS[k][0], sha(d)] for k, d in st["входы"]]}

def walk(v):
    """Все вложенные словари и пары значения."""
    yield v
    for x in (v.values() if isinstance(v, dict) else v if isinstance(v, (list, tuple)) else ()):
        yield from walk(x)

def walk_types(): return list(NUMS)

def limits(recs, byno):
    """Оба предела каждого числа принимаются, соседнее значение отвергается."""
    for w, lo, hi, t in walk_types():
        for v in (lo, hi):
            try: check(decode(t, encode(t, v)) == v, f"предел {v}")
            except Refuse as e: check(False, f"предел {v} отвергнут: {e}")
        if lo > 0: refused(lambda: encode(t, lo - 1), f"ниже {lo}")
        if hi < 256**w - 1: refused(lambda: decode(t, (hi + 1).to_bytes(w, "big")), f"выше {hi}")
    U, P = (0, MAX), (1, MAX)
    R32, V = (0, 2**32 - 1), (0, 99)
    def place(*pre): return [(pre + ("epoch",), U), (pre + ("h",), P)]
    def msg(*pre): return place(*pre, 1) + [(pre + (1, "r"), R32)]
    first = {}
    for no, kind, data, val, _ in recs.values(): first.setdefault(kind, val)
    table = {
        16: msg("сообщение"), 17: place("сообщение", 1) + [(("сообщение", 1, "план"), P)], 20: [(("первая",), P)],
        21: place("заголовок") + [(("заголовок", "время"), (0, 253_402_300_799_999)), (("заголовок", "записей"), (1, 65535)),
             (("тело", "записи", 0, "seq"), P)],
        22: place() + [(("r",), R32), (("подписи", -1, "номер"), V)],
        23: place() + [(("r",), R32), (("подписи", -1, "номер"), V)],
        32: msg("сообщение") + [(("номер",), V)], 33: msg("сообщение") + [(("номер",), V)],
        35: [(("h",), P), (("r",), R32)], 36: [(("h",), P), (("r",), R32)],
        37: [(("h",), P), (("r",), R32), (("vr",), R32), (("ведущий",), V)],
    }
    for kind, rows in table.items():
        for path, (lo, hi) in rows:
            for x, ok in ((lo, True), (hi, True), (lo - 1, False), (hi + 1, False)):
                v = read_rec(kind, write_rec(kind, first[kind]))
                o = v
                for p in path[:-1]: o = o[p]
                if isinstance(o, tuple): o = o[1]
                if path[-1] == "номер" and isinstance(path[0], str) and path[0] == "подписи" and x == 0:
                    del v["подписи"][1:]; o = v["подписи"][0]
                o[path[-1]] = x
                if kind == 16:
                    k, m = v["сообщение"]
                    v["возможное решение"] = None
                    v["блокировка"] = {"r": m["r"], "блок": m["за"]} if k == 0x82 and m["за"] is not None else None
                what = f"вид {kind}, {path} = {x}"
                if ok:
                    try: check(read_rec(kind, write_rec(kind, v)) == v, what)
                    except (Refuse, OverflowError) as e: check(False, f"{what}: {e}")
                elif 0 <= x < 2**32 or (x > 0 and path[-1] in ("h", "epoch", "план", "первая", "seq", "время")):
                    refused(lambda: write_rec(kind, v), what)
    # таймер-подобные r u32 имеют только пределы ширины; граница и рамка
    base = {"версия": 1, "номер журнала": bytes(32), "группа": 0, "последняя запись": 0, "хеш последней записи": bytes(32),
            "файл конца": 1, "место конца": 0, "первый нужный файл": 1, "хеш перед ним": bytes(32)}
    for f, lo, hi in (("группа", 0, MAX), ("последняя запись", 0, MAX), ("файл конца", 1, MAX),
                      ("место конца", 0, 67_108_864), ("первый нужный файл", 1, MAX)):
        for x in (lo, hi):
            v = {**base, f: x}; check(read_border(write_border(v)) == v, f"граница {f}={x}")
        refused(lambda: write_border({**base, f: hi + 1}), f"граница {f} выше")
    for size in (1, MAXDATA):
        check(len(frame(bytes(32), 1, 16, bytes(size))[0]) == size + 45, f"длина данных {size}")
    refused(lambda: frame(bytes(32), 1, 16, b""), "пустые данные")
    refused(lambda: frame(bytes(32), 0, 16, b"x"), "номер 0")
    for num_ in (1, MAX):
        _, k, data, _, _ = byno[1]
        fr, h = frame(bytes(32), num_, k, data)
        bd = {**base, "последняя запись": num_, "хеш последней записи": h, "место конца": len(fr),
              "первый нужный файл": 1}
        try: check(scan({1: fr}, bd)[0][0] == num_, f"номер записи {num_}")
        except Lost as e: check(False, f"номер {num_}: {e}")

def biggest(recs, byno):
    """Остановка причины 3: блок ровно 983 040 байт и 100 подписей; блок на байт больше."""
    stop = next(v for _, k, _, v, _ in recs.values() if k == 18 and v[0] == 3)[1]
    long_ = "A" * 32
    hdr = {**stop["блок"]["заголовок"], "chain_id": long_, "комитет": long_}
    cert = {**stop["сертификат"], "chain_id": long_, "комитет": long_,
            "подписи": [{"номер": i, "подпись": bytes(3309)} for i in range(100)]}
    one = stop["блок"]["тело"]["записи"][0]
    fixed = len(encode(HEADER, hdr)) + 2 + 4 + 4 + 4
    def block(total):
        room = total - fixed; base_ = len(encode(ROLE, {**one, "owner": "A"}))
        n = -(-room // (base_ + 31)); extra = room - n * base_
        rs = []
        for _ in range(n):
            e = min(31, extra); extra -= e
            rs.append({**one, "owner": "A" * (1 + e)})
        check(extra == 0 and n <= 65535, "набор блока")
        return {"заголовок": hdr, "тело": {"версия": 1, "источники": [], "входы": [], "записи": rs}}
    big, over = block(983_040), block(983_041)
    check(len(encode(BLOCKREC, big)) == 983_040 and len(encode(BLOCKREC, over)) == 983_041, "размеры блоков")
    data = write_rec(18, (3, {"блок": big, "сертификат": cert}))
    check(len(data) == 1 + 983_040 + len(encode(CERT, cert)), "длина остановки")
    check(read_rec(18, data) == (3, {"блок": big, "сертификат": cert}), "наибольшая остановка читается")
    s1 = (byno[1][1], byno[1][2])
    check(fold([s1, (18, data)]).state()["остановки"] == [stop_id(data)], "наибольшая остановка в свёртке")
    part = bytearray(); h, n = write_group(part, bytes(32), 0, [s1, (18, data)])
    bd = {"номер журнала": bytes(32), "последняя запись": n, "хеш последней записи": h, "файл конца": 1,
          "место конца": len(part), "первый нужный файл": 1, "хеш перед ним": bytes(32)}
    check(recover({1: bytes(part)}, bd).state()["остановки"] == [stop_id(data)], "наибольшая остановка из файла")
    refused(lambda: write_rec(18, (3, {"блок": over, "сертификат": cert})), "блок +1: запись")
    raw_ = b"\x03" + encode(BLOCKREC, over) + encode(CERT, cert)
    refused(lambda: read_rec(18, raw_), "блок +1: чтение")
    for kind, v in ((21, over), (24, {"блок": over, "сертификат": cert})):
        refused(lambda: write_rec(kind, v), f"блок +1, вид {kind}")
    for kind, v in ((21, big), (24, {"блок": big, "сертификат": cert})):
        check(read_rec(kind, write_rec(kind, v)) == v, f"блок на пределе, вид {kind}")

def rows(byno):
    """Все строки таблицы модуля подписи и порядок строк."""
    rv = lambda n: read_rec(byno[n][1], byno[n][2])
    S = (20, byno[1][2]); stop = (18, byno[22][2])
    for n, t, step in ((5, MSG, "r"), (20, READY_MSG, "план")):
        kind = byno[n][1]; val = rv(n); c, m = val["сообщение"]
        key = "за" if kind == 16 else "снимок"
        same = encode(t, (c, m)); later = encode(t, (c, {**m, step: m[step] + 1}))
        other = encode(t, (c, {**m, key: bytes(32)}))
        f = fold([S, (kind, byno[n][2])])
        stopped = fold([S, (kind, byno[n][2]), stop])
        for req in (same, later, other):
            check(ask_sign(stopped, req) == ("отказ",), f"строка 1, остановка, вид {kind}")
            check(ask_sign(f, req, admitted=False) == ("отказ",), f"строка 1, допуск, вид {kind}")
        for field, v in (("genesis_id", bytes(32)), ("chain_id", "OTHER"), ("комитет", "KB")):
            for base_ in (m, {**m, step: m[step] + 1}):
                check(ask_sign(f, encode(t, (c, {**base_, field: v}))) == ("отказ",), f"строка 2, {field}")
        check(ask_sign(f, later) == ("подписать",), f"строка 3, вид {kind}")
        check(ask_sign(f, same) == ("вернуть", val["подпись"]), f"строка 4, вид {kind}")
        check(ask_sign(f, other) == ("отказ и остановка",), f"строка 5, вид {kind}")
        if kind == 17:
            f2 = fold([S, (17, write_rec(17, {**val, "сообщение": (c, {**m, "план": 5})}))])
            check(ask_sign(f2, same) == ("отказ и остановка",), "строка 5: меньший номер без записи")

def new_parts(J, files, where, firsts, border, byno, states):
    """Состояние сразу после первой группы каждой новой части против состояния до неё."""
    for gi in J["части начинаются с групп"][1:]:
        g = J["группы"][gi - 1]; k = g[-1]; before_no = g[0] - 1; p = where[g[0]][0]
        check(firsts[p] == g[0], "часть начинается группой")
        before = recover(files, border(before_no)); after_all = recover(files, border(k))
        alone = recover(files, border(k, p))
        b, a, n = before.state(), after_all.state(), alone.state()
        check(a == b, f"группа {gi}: повторы изменили свёртку всего журнала")
        for key in ("последняя подпись", "готовность", "остановки"):
            check(n[key] == b[key], f"группа {gi}: {key}")
        first = alone.first
        h = read_rec(16, b["последняя подпись"])["сообщение"][1]["h"] if b["последняя подпись"] else 0
        check(n["высота"] == max(h, first) and n["высота"] >= b["высота"], f"группа {gi}: высота {n['высота']}, до {b['высота']}")
        for key in ("блокировка", "возможное решение"):
            check(n[key] == (b[key] if h == n["высота"] else None), f"группа {gi}: {key}")
        check(not (n["тела"] or n["входы"] or n["кворум"] or n["сертификат раунда"]) and n["раунд"] ==
              (read_rec(16, b["последняя подпись"])["сообщение"][1]["r"] if h == n["высота"] else 0), f"группа {gi}: данные высоты")
        for i in range(1, before_no + 1):
            if byno[i][1] in (16, 17):
                v = read_rec(byno[i][1], byno[i][2])
                req = encode(MSG if byno[i][1] == 16 else READY_MSG, v["сообщение"])
                check(ask_sign(alone, req)[0] != "подписать", f"группа {gi}: вторая подпись записи {i}")

def signatures(kind, val, ourkey, vals, name):
    def vs(msg, sig, key, what):
        check(verify(key, msg, sig), f"подпись: {name}: {what}")
    if kind == 18 and val[0] == 1 and val[1]["свидетельство"][0] == 3:
        e = val[1]["свидетельство"][1]; vs(encode(READY_MSG, e["сообщение"]), e["подпись"], ourkey, "свидетельство-готовность")
    def signed(v):
        vs(encode(MSG, v["сообщение"]), v["подпись"], vals[v["номер"]], "голос")
    def sset(c):
        place = {f: c[f] for f, _ in PLACE}
        for s in c["подписи"]:
            k = s.get("вид", c.get("вид"))
            if k is None: continue
            za = s["за"] if "за" in s else c["блок"]
            m = (k, {"алгоритм": c["алгоритм"], **place, "r": c["r"], "за": za})
            vs(encode(MSG, m), s["подпись"], vals[s["номер"]], "набор")
    if kind == 16: vs(encode(MSG, val["сообщение"]), val["подпись"], ourkey, "своя")
    if kind == 17: vs(encode(READY_MSG, val["сообщение"]), val["подпись"], ourkey, "готовность")
    for x in walk(val):
        if isinstance(x, dict):
            if "номер" in x and "сообщение" in x: signed(x)
            elif "подписи" in x and "h" in x: sset(x)

def run(path):
    D = json.load(open(path, encoding="utf-8"))
    S, G = D["образцы"], D["общее"]
    jn = bytes.fromhex(G["номер журнала"])
    ourkey = bytes.fromhex(G["ключ голоса"]); vals = [bytes.fromhex(x) for x in G["валидаторы"]]
    check(ourkey in vals, "наш ключ в составе")
    POOL[sha(ourkey)] = ourkey
    kind_of = {n: k for k, (n, _) in KINDS.items()}

    recs = {}
    for name, s in S.items():                      # чтение и запись каждого образца
        b = bytes.fromhex(s["hex"]); f = s["поля"]; kind = kind_of[f["вид"]]
        try:
            ln = int.from_bytes(b[:4], "big")
            check(len(b) == s["длина"] == ln + 45, f"длина {name}")
            no, k, data = int.from_bytes(b[4:12], "big"), b[12], b[13:-32]
            check((no, k, b[-32:].hex()) == (f["номер"], kind, f["хеш"]), f"рамка {name}")
            val = read_rec(kind, data); pool(val)
            check(write_rec(kind, val) == data, f"повторная запись {name}")
            fromj = KINDS[kind][1].j(f["данные"])
            check(write_rec(kind, fromj) == data, f"запись из полей {name}")
            recs[name] = (no, kind, data, val, b)
        except (Refuse, KeyError, TypeError, ValueError) as e:
            check(False, f"{name}: {type(e).__name__} {e}")
    for name, (no, kind, data, val, b) in recs.items():
        signatures(kind, val, ourkey, vals, name)
    check(any(not verify(ourkey, encode(MSG, v["сообщение"]), bytes(3309)) for _, k, _, v, _ in recs.values() if k == 16),
          "нулевая подпись не проходит")

    J = G["журнал"]
    byno = {r[0]: r for n, r in recs.items() if n[0].isdigit()}
    order_ = [no for g in J["группы"] for no in g]
    check(order_ == list(range(1, len(order_) + 1)) and len(order_) == len(byno), "номера групп")
    for name, (no, kind, data, val, b) in recs.items():
        if not name[0].isdigit() and no == 1:
            check(frame(jn, no, kind, data)[0] == b, f"рамка одиночного {name}")
    for no_s, sid in G["ID остановок"].items():
        check(stop_id(byno[int(no_s)][2]).hex() == sid, f"ID остановки {no_s}")
    check({str(n) for n, r in byno.items() if r[1] == 18} == set(G["ID остановок"]), "все остановки названы")

    # файл журнала из групп
    files, where, prev, no = {}, {}, jn, 0
    part = 0
    for gi, g in enumerate(J["группы"], 1):
        if gi in J["части начинаются с групп"]: part += 1; files[part] = bytearray()
        f = files[part]
        start = len(f) + (-len(f) % BLOCK)
        prev, no = write_group(f, prev, no, [(byno[i][1], byno[i][2]) for i in g])
        p = start
        for i in g:
            if BLOCK - p % BLOCK < 4: p += -p % BLOCK
            b = byno[i][4]
            check(bytes(f[p:p+len(b)]) == b, f"байты записи {i} в файле")
            prevhash = jn if i == 1 else byno[i-1][4][-32:]
            where[i] = (part, p, p + len(b), prevhash); p += len(b)
    files = {k: bytes(v) for k, v in files.items()}
    firsts = {p: min(i for i in where if where[i][0] == p) for p in files}

    def border(k, first=1):
        v = {"версия": 1, "номер журнала": jn, "группа": k, "последняя запись": k,
             "хеш последней записи": byno[k][4][-32:], "файл конца": where[k][0], "место конца": where[k][2],
             "первый нужный файл": first, "хеш перед ним": where[firsts[first]][3]}
        b = write_border(v); check(read_border(b) == v and len(b) == 170, "граница")
        return v

    states = J["состояние после записи"]
    for k in range(1, no + 1):
        want = states[str(k)]
        try:
            f = recover(files, border(k), jn); got = state_json(f.state())
            for key in set(want) | set(got):
                check(got.get(key) == want.get(key), f"состояние {k}, поле {key}: {got.get(key)!r} != {want.get(key)!r}")
        except Lost as e:
            check(False, f"запись {k}: {e}")
    for start, want in J["состояние частей с"].items():
        p = where[int(start)][0]
        check(firsts[p] == int(start), "сводка начинает часть")
        got = state_json(recover(files, border(no, p), jn).state())
        for key in set(want) | set(got):
            check(got.get(key) == want.get(key), f"часть с {start}, {key}: {got.get(key)!r} != {want.get(key)!r}")

    # правило подписи в каждой принятой точке, для каждой доступной первой части
    # граница ставится только после целой группы
    for k in [g[-1] for g in J["группы"]]:
        past = [byno[i] for i in range(1, k + 1) if byno[i][1] in (16, 17)]
        for first in range(1, where[k][0] + 1):
            f = recover(files, border(k, first), jn)
            for _, kind, data, val, _ in past:
                t = MSG if kind == 16 else READY_MSG
                c, m = val["сообщение"]
                same = encode(t, val["сообщение"])
                a = ask_sign(f, same)
                check(a[0] != "подписать", f"повторная подпись той же просьбы: точка {k}, часть {first}")
                if a[0] == "вернуть": check(a[1] == val["подпись"], "сохранённая подпись")
                other = dict(m); key = "снимок" if kind == 17 else ("блок" if c == 0x80 else "за")
                other[key] = bytes(32)
                a = ask_sign(f, encode(t, (c, other)))
                check(a[0] in ("отказ", "отказ и остановка"), f"вторая подпись: точка {k}, часть {first}, {a}")
                check((a[0] == "отказ") == bool(f.stops), f"вид отказа: точка {k}")

    # обрезы
    for k in range(1, no + 1):
        bd = border(k)
        cuts = set()
        for i, (p, a, e, _) in where.items():
            cuts |= {(p, a), (p, a + 2), (p, a + 13), (p, (a + e) // 2), (p, e - 1), (p, e)}
        for p, c in sorted(cuts):
            cut = {q: (v if q < p else v[:c]) for q, v in files.items() if q <= p}
            if (p, c) >= (where[k][0], where[k][2]):
                try: check(state_json(recover(cut, bd, jn).state()) == states[str(k)], f"обрез {p}:{c}, граница {k}")
                except Lost as e: check(False, f"обрез {p}:{c}, граница {k}: {e}")
            else:
                is_lost(lambda: recover(cut, bd, jn), f"обрез {p}:{c}, граница {k}")
        # порча до и после границы
        def flip(p, at):
            x = bytearray(files[p]); x[at] ^= 1
            return {**files, p: bytes(x)}
        for i in {1, (k + 1) // 2, k}:
            p, a, e, _ = where[i]
            for at in (a + 3, a + 11, a + 12, a + 13, e - 33, e - 1):
                is_lost(lambda: recover(flip(p, at), bd, jn), f"порча записи {i} на {at - a}, граница {k}")
        for i in range(k + 1, min(k + 3, no + 1)):
            p, a, e, _ = where[i]
            for at in (a + 3, (a + e) // 2, e - 1):
                check(state_json(recover(flip(p, at), bd, jn).state()) == states[str(k)], f"порча хвоста {i}, граница {k}")
        p, a, e, _ = where[k]
        if e % BLOCK and e < len(files[p]):
            check(state_json(recover(flip(p, e), bd, jn).state()) == states[str(k)], f"мусор сразу за границей {k}")
    p, a, e, _ = where[1]
    x = bytearray(files[p]); x[e + 10] = 1
    is_lost(lambda: recover({**files, p: bytes(x)}, border(no), jn), "ненулевой остаток блока")
    is_lost(lambda: recover(files, border(no), bytes(32)), "чужой номер журнала")
    bb = write_border(border(no))
    for i in (0, 5, 100, 169): refused(lambda: read_border(bb[:i] + bytes([bb[i] ^ 1]) + bb[i+1:]), "порча границы")
    refused(lambda: read_border(bb + b"\0"), "граница +байт"); refused(lambda: read_border(bb[:-1]), "граница -байт")

    new_parts(J, files, where, firsts, border, byno, states)
    limits(recs, byno)
    biggest(recs, byno)
    rows(byno)
    nelzya(byno)
    broken(recs)

def nelzya(byno):
    """Журналы, нарушающие каждую строку «Нельзя»."""
    def rec_(n): return (byno[n][1], byno[n][2])
    def mod(n, **kw):
        kind = byno[n][1]; v = read_rec(kind, byno[n][2]); v.update(kw)
        return kind, write_rec(kind, v)
    def msgmod(n, sig=None, **kw):
        kind = byno[n][1]; v = read_rec(kind, byno[n][2]); c, m = v["сообщение"]
        v["сообщение"] = (c, {**m, **kw})
        if sig: v["подпись"] = sig
        return kind, write_rec(kind, v)
    def bad(rs, what): is_lost(lambda: fold(rs).state(), what)
    def ok(rs, what):
        try: fold(rs).state(); check(True, what)
        except Lost as e: check(False, f"{what}: {e}")
    S = rec_(1); sig = rec_(5); ready = rec_(20); stop = rec_(22); foreign = rec_(34)
    exit_ = lambda data, why: (19, write_rec(19, {"остановка": stop_id(data), "основание": why}))
    bad([sig], "первая не сводка")
    bad([], "пустой журнал")
    for field, v in (("genesis_id", bytes(32)), ("chain_id", "OTHER"), ("комитет", "KB"), ("ключ", bytes(1952)), ("первая", 59)):
        bad([S, mod(1, **{field: v})], "следующая сводка: " + field)
    ok([S, S, mod(1, первая=61)], "сводка та же и с большей первой")
    bad([S, mod(1, первая=70), mod(1, первая=65)], "первая меньше прежней")
    ok([S, sig, sig], "повтор подписи")
    bad([S, sig, msgmod(5, за=bytes(32))], "подпись того же h, r, вида")
    bad([S, sig, (16, write_rec(16, {**read_rec(16, sig[1]), "подпись": bytes(3309)}))], "те же сообщение, другие байты записи")
    bad([S, msgmod(5, r=1), sig], "раунд назад")
    bad([S, msgmod(5, h=61), sig], "высота назад")
    ok([S, sig, msgmod(5, r=1), msgmod(5, h=61)], "порядок вперёд")
    bad([S, sig, msgmod(5, r=1), sig], "повтор не последней подписи")
    bad([S, stop, sig], "подпись при остановке")
    ok([S, sig, stop, sig, stop], "повторы при остановке")
    ok([S, ready, ready], "повтор готовности")
    bad([S, ready, msgmod(20, снимок=bytes(32))], "тот же номер плана")
    bad([S, msgmod(20, план=2), ready], "номер плана меньше")
    bad([S, stop, ready], "готовность при остановке")
    ok([S, ready, stop, ready], "повтор готовности при остановке")
    bad([S, exit_(stop[1], 1)], "выход без остановки")
    bad([S, stop, exit_(stop[1], 1), exit_(stop[1], 1)], "выход дважды")
    ok([S, stop, exit_(stop[1], 2)], "основание 2 у причины 3")
    ok([S, stop, exit_(stop[1], 1)], "основание 1 у причины 3")
    bad([S, foreign, exit_(foreign[1], 2)], "основание 2 у причины 1")
    ok([S, foreign, exit_(foreign[1], 1)], "основание 1 у причины 1")
    for n in (5, 20):
        bad([S, msgmod(n, комитет="KB")], f"чужой комитет, запись {n}")
        bad([S, msgmod(n, chain_id="OTHER")], f"чужая сеть, запись {n}")
    for n in (2, 6):
        bad([S, msgmod(n, genesis_id=bytes(32))], f"чужая сеть, вход {n}")
    for n in (8, 9, 13):
        bad([S, mod(n, комитет="KB")], f"чужой комитет, запись {n}")
    for n in (3, 25):
        v = read_rec(byno[n][1], byno[n][2])
        (v if n == 3 else v["блок"])["заголовок"]["комитет"] = "KB"
        bad([S, (byno[n][1], write_rec(byno[n][1], v))], f"чужой комитет, запись {n}")

def broken(recs):
    """Обрыв, лишний байт, неизвестный код, предел плюс один."""
    for name, (no, kind, data, val, b) in recs.items():
        L = len(data)
        for n in sorted(set(range(0, min(L, 180))) | set(range(max(0, L - 40), L)) | set(range(180, L, 509))):
            refused(lambda: read_rec(kind, data[:n]), f"обрыв {name} на {n}")
        refused(lambda: read_rec(kind, data + b"\0"), f"лишний байт {name}")
    for k in (0, 1, 2, 15, 25, 31, 38, 255):
        refused(lambda: read_rec(k, b"\0" * 40), f"вид записи {k}")
    refused(lambda: frame(bytes(32), 1, 16, bytes(MAXDATA + 1)), "данные больше 2 МиБ")
    refused(lambda: frame(bytes(32), MAX + 1, 16, b"x"), "номер записи")
    def first(kind, pred=lambda v: True):
        return next((d, v) for _, k, d, v, _ in recs.values() if k == kind and pred(v))
    def patch(kind, at, new, what, pred=lambda v: True):
        d = first(kind, pred)[0]
        at %= len(d)
        refused(lambda: read_rec(kind, d[:at] + new + d[at+len(new):]), what)
    big = (MAX + 1).to_bytes(8, "big")
    patch(35, 0, big, "h больше предела"); patch(35, 0, bytes(8), "h = 0")
    patch(35, -1, b"\4", "код таймера"); patch(36, -1, b"\x83", "вид отказа")
    patch(37, -1, b"\3", "ответ"); patch(37, 12, b"\2", "признак необязательного", lambda v: v["vr"] is None)
    patch(19, -1, b"\3", "основание"); patch(18, 0, b"\7", "причина")
    patch(18, 0, b"\0", "причина 0")
    patch(16, 0, b"\x84", "вид сообщения"); patch(16, 1, b"\2", "алгоритм")
    patch(17, 0, b"\x82", "готовность не 83")
    patch(20, 32, b"\x21", "метка 33"); patch(20, 32, b"\0", "метка пустая"); patch(20, 33, b"a", "метка строчная")
    patch(20, 33, b"1", "метка с цифры"); patch(20, -8, big, "первая больше предела"); patch(20, -8, bytes(8), "первая 0")
    patch(22, 0, b"\0\2", "версия"); patch(22, 2, b"\x82", "вид набора в кворуме")
    def bad_value(kind, change, what):
        v = read_rec(kind, first(kind)[0]); change(v)
        refused(lambda: write_rec(kind, v), what)
        # тот же отказ при чтении: пишем без проверок предела
    s0 = lambda v: v["подписи"]
    bad_value(22, lambda v: v.update(подписи=[]), "пустой список подписей")
    bad_value(22, lambda v: v.update(подписи=[{**s0(v)[0], "номер": i} for i in range(101)]), "101 подпись")
    bad_value(22, lambda v: v.update(подписи=s0(v)[::-1]), "порядок номеров")
    bad_value(22, lambda v: v.update(подписи=[s0(v)[0]] * 2), "номер дважды")
    bad_value(22, lambda v: s0(v)[-1].update(номер=100), "номер 100")
    bad_value(23, lambda v: v.update(тип=3), "тип сертификата")
    bad_value(23, lambda v: v.update(тип=2, подписи=[{**s0(v)[0], "вид": 0x81}]), "предголос в типе «голоса»")
    hdr, n_ = first(22)
    at = len(hdr) - len(n_["подписи"]) * 3311 - 4
    patch(22, at, (101).to_bytes(4, "big"), "длина списка 101 при чтении")
    patch(22, at, bytes(4), "длина списка 0 при чтении")
    patch(22, at + 4, (100).to_bytes(2, "big"), "номер 100 при чтении")
    vote = lambda v: v["сообщение"][0] == 0x82 and v["сообщение"][1]["за"] is not None
    if any(k == 16 and vote(v) for _, k, _, v, _ in recs.values()):
        base = first(16, vote)[1]
        for change, what in (({"блокировка": None}, "голос без блокировки"),
                             ({"блокировка": {"r": base["сообщение"][1]["r"], "блок": bytes(32)}}, "блокировка на другом"),
                             ({"возможное решение": {"r": base["сообщение"][1]["r"] + 1, "блок": bytes(32)}}, "раунд решения больше r")):
            refused(lambda: write_rec(16, {**base, **change}), what)
    pair = first(18, lambda v: v[0] == 2)[1][1]
    refused(lambda: write_rec(18, (2, {"первый": pair["второй"], "второй": pair["первый"]})), "источники наоборот")
    refused(lambda: write_rec(18, (2, {"первый": pair["первый"], "второй": pair["первый"]})), "источники одинаковы")

if __name__ == "__main__":
    if len(sys.argv) != 2:
        print("запуск: python3 reader.py <файл образцов>"); sys.exit(2)
    try: run(sys.argv[1])
    except Exception as e:
        check(False, f"сбой: {type(e).__name__}: {e}")
    print(f"проверок: {N[0]}, ошибок: {N[1]}")
    sys.exit(1 if N[1] else 0)
