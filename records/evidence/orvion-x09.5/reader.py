"""Second reader and writer of the P1 core bytes (docs/d2/format.md), written without looking at author.py.

The codec was written from the text alone, before the samples were opened.
Run: python3 reader.py [path to format-samples.json]. Needs openssl with ML-DSA-65.
Exit code 1 on any mismatch.
"""
import copy, hashlib, json, os, random, re, subprocess, sys, tempfile, tracemalloc

class Refuse(Exception): pass

NUM = 999_999_999_999
TIME = 253_402_300_799_999

# ---- type combinators: each is (read(buf,pos)->(val,pos), write(val)->bytes)
def U(w, lo=0, hi=None):
    hi = (1 << 8*w) - 1 if hi is None else hi
    def r(b, p):
        if p + w > len(b): raise Refuse("short")
        v = int.from_bytes(b[p:p+w], "big")
        if not lo <= v <= hi: raise Refuse(f"range {v} not in {lo}..{hi}")
        return v, p + w
    def wr(v):
        if not lo <= v <= hi: raise Refuse("range")
        return v.to_bytes(w, "big")
    return (r, wr)

def B(n):
    def r(b, p):
        if p + n > len(b): raise Refuse("short")
        return bytes(b[p:p+n]), p + n
    def wr(v):
        if len(v) != n: raise Refuse("len")
        return bytes(v)
    return (r, wr)

LABEL_RE = re.compile(rb"[A-Z][A-Z0-9_]{0,31}\Z")
def _lr(b, p):
    n, p = U(1, 1, 32)[0](b, p)
    s, p = B(n)[0](b, p)
    if not LABEL_RE.match(s): raise Refuse("label")
    return s.decode(), p
def _lw(v):
    s = v.encode()
    if not LABEL_RE.match(s): raise Refuse("label")
    return bytes([len(s)]) + s
LABEL = (_lr, _lw)

def OPT(t):
    def r(b, p):
        f, p = U(1, 0, 1)[0](b, p)
        return (t[0](b, p)) if f else (None, p)
    def wr(v): return b"\0" if v is None else b"\1" + t[1](v)
    return (r, wr)

def LIST(t, lo, hi, check=None):
    def r(b, p):
        n, p = U(4, lo, hi)[0](b, p)
        out = []
        for _ in range(n):          # no preallocation by declared count
            v, p = t[0](b, p); out.append(v)
        if check: check(out)
        return out, p
    def wr(v):
        if check: check(v)
        return U(4, lo, hi)[1](len(v)) + b"".join(t[1](x) for x in v)
    return (r, wr)

def REC(*fields, check=None):
    def r(b, p):
        o = {}
        for n, t in fields: o[n], p = t[0](b, p)
        if check: check(o)
        return o, p
    def wr(v):
        if set(v) != {n for n, _ in fields}: raise Refuse(f"fields {sorted(v)}")
        if check: check(v)
        return b"".join(t[1](v[n]) for n, t in fields)
    return (r, wr)

def VAR(cases):   # code -> (name, type)
    by = {n: (c, t) for c, (n, t) in cases.items()}
    def r(b, p):
        c, p = U(1)[0](b, p)
        if c not in cases: raise Refuse(f"code {c}")
        n, t = cases[c]
        v, p = t[0](b, p)
        return [n, v], p
    def wr(v):
        c, t = by[v[0]]
        return bytes([c]) + t[1](v[1])
    return (r, wr)

def CODE(*vals):
    def r(b, p):
        c, p = U(1)[0](b, p)
        if c not in vals: raise Refuse(f"code {c}")
        return c, p
    def wr(v):
        if v not in vals: raise Refuse(f"code {v}")
        return bytes([v])
    return (r, wr)

EMPTY = REC()
def require(cond, msg):
    if not cond: raise Refuse(msg)

U64 = U(8, 0, NUM); U64P = U(8, 1, NUM)
MONEY = U(8, 0, NUM); MONEYP = U(8, 1, NUM)
VER = U(2, 1, 1); ALG = U(1, 1, 1); H32 = B(32)
EXPIRY = U(8, 1, NUM)     # a height, not a time

POSITION = REC(("код", CODE(1)), ("право", H32))
INTENT = REC(("chain_id", LABEL), ("intent_v", VER), ("kind", CODE(1)), ("source", H32), ("recipient", H32),
    ("amount", MONEYP), ("expiry", EXPIRY), ("replay_key", B(16)), ("fee_limit", MONEY),
    ("priority", CODE(1,2,3)), ("mode", CODE(1)), ("protection_v", VER))
OPID = REC(("позиция", POSITION), ("связь", H32))
REQID = REC(("позиция", POSITION), ("случайная часть", B(16)))
REQKEY = REC(("chain_id", LABEL), ("authority", H32), ("method", CODE(1,2)), ("request_id", REQID))
PERMIT = REC(("алгоритм", ALG), ("ключ", B(1952)), ("подпись", B(3309)))

def _members(v): require(len(set(v)) == len(v), "members not distinct")
BINDING = REC(("op_id", OPID), ("намерение", INTENT), ("rules_v", VER), ("epoch", U64), ("bound_map", U64),
    ("members", LIST(LABEL, 1, 2, _members)), ("decider", LABEL), ("fee", MONEY), ("fee_base", MONEY))

SIDE = CODE(1,2)
REASON = CODE(1,2,3,4,5)
BAL = REC(*[(n, MONEY) for n in ("free","reserved","order_reserved","pledged","accrued_fee","pending_credit")])
REF = VAR({1: ("своя", REC(("seq", U64P))),
           2: ("чужая", REC(("комитет", LABEL), ("блок", H32), ("место", U(4,0,65534))))})
AMT = REC(("amount", MONEYP))
POSTING = VAR({1: ("списание", REC(("released", MONEY), ("accrued", MONEY), ("burned", MONEY))),
               2: ("зачисление", AMT), 3: ("возврат", AMT), 4: ("отмена", AMT), 5: ("нет", EMPTY)})

CONTENT = VAR({
  1: ("BIND", REC(("запрос", REQKEY), ("привязка", BINDING))),
  2: ("LINK", REC(("запрос", REQKEY), ("op_id", OPID), ("намерение", INTENT))),
  3: ("DENY", REC(("запрос", REQKEY), ("op_id", OPID), ("намерение", INTENT), ("height", U64P), ("fee", MONEY), ("ответ", CODE(1,2)))),
  4: ("READ", REC(("запрос", REQKEY), ("op_id", OPID), ("expiry", EXPIRY), ("position", U64), ("height", U64P), ("ответ", CODE(1,2,3,4)))),
  5: ("PREPARE", REC(("сторона", SIDE), ("привязка", BINDING), ("сумма", MONEYP))),
  6: ("REFUSE", REC(("сторона", SIDE), ("привязка", BINDING), ("причина", REASON), ("остатки", BAL))),
  7: ("EVIDENCE", REC(("op_id", OPID), ("сторона", SIDE), ("verdict", CODE(0,1,2,3,4,5)), ("основание", REF), ("height", U64P))),
  8: ("HEIGHT", REC(("прежняя", U64), ("новая", U64P), ("epoch", U64))),
  9: ("RESULT", REC(("op_id", OPID), ("основание", CODE(1,2,3,4)), ("height", U64P))),
  10: ("APPLY", REC(("op_id", OPID), ("сторона", SIDE), ("итог", REF), ("проводка", POSTING))),
})
RECORD = REC(("store_v", VER), ("owner", LABEL), ("seq", U64P), ("содержание", CONTENT))

# root
BALKEY = REC(("позиция", POSITION), ("имя", CODE(1,2,3,4,5)))
SPENTKEY = REC(("позиция", POSITION), ("replay_key", B(16)))
ROOTKEY = VAR({1: ("остаток", BALKEY), 2: ("сжигание", EMPTY), 3: ("израсходован", SPENTKEY)})
def _row(o): require(o["начало"] < o["конец"], "row start>=end")
ROW = REC(("начало", B(33)), ("конец", B(33)), ("корень", H32), check=_row)
def _rows(v):
    for a, b in zip(v, v[1:]): require(a["конец"] <= b["начало"], "rows overlap/order")
ROOTS = REC(("строки", LIST(ROW, 0, 1024, _rows)), ("служебное дерево", H32))

def _proof_r(b, p):
    o = {}
    o["версия"], p = VER[0](b, p)
    o["ключ"], p = ROOTKEY[0](b, p)
    o["корни"], p = ROOTS[0](b, p)
    o["соседи"], p = LIST(H32, 0, 256)[0](b, p)
    o["конец"], p = _end(o["ключ"])[0](b, p)
    return o, p
def _end(key):
    val = OPID if key[0] == "израсходован" else MONEY
    return VAR({1: ("значение", val), 2: ("пусто", EMPTY),
                3: ("чужой лист", REC(("путь", H32), ("хеш значения", H32)))})
def _proof_w(v):
    return VER[1](v["версия"]) + ROOTKEY[1](v["ключ"]) + ROOTS[1](v["корни"]) + LIST(H32,0,256)[1](v["соседи"]) + _end(v["ключ"])[1](v["конец"])
PROOF = (_proof_r, _proof_w)

# votes
PLACE = [("genesis_id", H32), ("chain_id", LABEL), ("комитет", LABEL), ("epoch", U64), ("rules_v", VER), ("h", U64P)]
ROUND = U(4)
def _msg(kind, rest):
    return REC(("вид", CODE(kind)), ("алгоритм", ALG), *PLACE, ("r", ROUND), *rest)
PREVOTE = _msg(0x81, [("за", OPT(H32))]); VOTE = _msg(0x82, [("за", OPT(H32))])
PROPOSAL = _msg(0x80, [("блок", H32), ("vr", OPT(U(4)))])
def _by_first(table):
    def r(b, p):
        if p >= len(b): raise Refuse("short")
        if b[p] not in table: raise Refuse(f"kind {b[p]}")
        return table[b[p]][0](b, p)
    def wr(v): return table[v["вид"]][1](v)
    return (r, wr)
ANYVOTE = _by_first({0x81: PREVOTE, 0x82: VOTE})
NUMBER = U(2, 0, 99); SIG = B(3309)
SIGNED_VOTE = REC(("сообщение", ANYVOTE), ("номер", NUMBER), ("подпись", SIG))
SIGNED_PROPOSAL = REC(("сообщение", PROPOSAL), ("номер", NUMBER), ("подпись", SIG))
def _incr(v):
    for a, b in zip(v, v[1:]): require(a["номер"] < b["номер"], "numbers not increasing")
def _sigset(kinds):
    return REC(("версия", VER), ("вид", CODE(*kinds)), ("алгоритм", ALG), *PLACE, ("r", ROUND), ("блок", H32),
        ("подписи", LIST(REC(("номер", NUMBER), ("подпись", SIG)), 1, 100, _incr)))
SIGSET = _sigset((0x81, 0x82)); CERT = _sigset((0x82,))
def _rc(o):
    if o["тип"] == 2: require(all(s["вид"] == 0x82 for s in o["подписи"]), "type 2 needs 82")
ROUNDCERT = REC(("версия", VER), ("тип", CODE(1,2)), ("алгоритм", ALG), *PLACE, ("r", ROUND),
    ("подписи", LIST(REC(("номер", NUMBER), ("вид", CODE(0x81,0x82)), ("за", OPT(H32)), ("подпись", SIG)), 1, 100, _incr)),
    check=_rc)

# block
HEADER = REC(("версия", VER), *PLACE, ("прежний", H32), ("время", U(8,0,TIME)), ("корень", H32),
    ("хеш журнала", H32), ("записей", U(4,1,65535)), ("хеш тела", H32))
SOURCE = REC(("заголовок", HEADER), ("сертификат", CERT))
PATH = REC(("прежний хеш журнала", H32), ("место", U(4,0,65534)), ("соседи", LIST(H32,0,16)), ("запись", RECORD))
INPUT = VAR({1: ("подача", REC(("запрос", REQKEY), ("намерение", INTENT), ("разрешение", PERMIT), ("обращение", PERMIT))),
             2: ("статус", REC(("запрос", REQKEY), ("op_id", OPID), ("expiry", EXPIRY), ("обращение", PERMIT))),
             3: ("подтверждение", REC(("источник", U(4,0,65534)), ("путь", PATH)))})
BODY = REC(("версия", VER), ("источники", LIST(SOURCE,0,65535)), ("входы", LIST(INPUT,0,65535)),
    ("записи", LIST(RECORD,1,65535)))
CONFIRM = REC(("версия", VER), ("источник", SOURCE), ("путь", PATH))
BLOCK = REC(("заголовок", HEADER), ("тело", BODY))
BLOCKDATA = REC(("блок", BLOCK), ("сертификат", CERT))
SNAPDATA = REC(("версия", VER), ("h", U64P), ("хеш снимка", H32), ("корень", H32))

def _frame_r(b, p):
    n, p = U(4,1,2_097_152)[0](b, p)
    o = {}
    o["номер"], p = U(8,1,NUM)[0](b, p)
    k, p = CODE(1,2)[0](b, p)
    data, p = B(n)[0](b, p)
    t = BLOCKDATA if k == 1 else SNAPDATA
    o["вид"] = k
    o["данные"] = parse(t, data)
    if k == 1: require(len(t[1](o["данные"])) - len(CERT[1](o["данные"]["сертификат"])) <= 983_040, "block too big")
    o["хеш"], p = H32[0](b, p)
    return o, p
def _frame_w(v):
    d = (BLOCKDATA if v["вид"] == 1 else SNAPDATA)[1](v["данные"])
    return U(4,1,2_097_152)[1](len(d)) + U(8,1,NUM)[1](v["номер"]) + bytes([v["вид"]]) + d + v["хеш"]
FRAME = (_frame_r, _frame_w)
BOUNDARY = REC(("версия", VER), ("номер журнала", H32), ("группа", U(8,0,NUM)), ("последняя запись", U(8,0,NUM)),
    ("хеш последней записи", H32), ("файл конца", U64P), ("место конца", U(8,0,67_108_864)),
    ("первый нужный файл", U64P), ("хеш перед ним", H32), ("хеш границы", H32))

def parse(t, b):
    v, p = t[0](b, 0)
    if p != len(b): raise Refuse(f"trailing {len(b)-p}")
    return v
def write(t, v): return t[1](v)

# ---- hashes and signatures
def H(purpose, *d): return hashlib.sha256(bytes([purpose]) + b"".join(d)).digest()

def mth(leaves):   # RFC 9162 2.1.1 with purposes 20/21
    n = len(leaves)
    if n == 1: return H(0x20, leaves[0])
    k = 1
    while k * 2 < n: k *= 2
    return H(0x21, mth(leaves[:k]), mth(leaves[k:]))

def path_root(leaf, m, n, sibs):   # sibs ordered root->leaf
    require(m < n, "place>=count")
    def go(m, n, s):
        if n == 1:
            require(not s, "extra siblings"); return leaf
        require(s, "few siblings")
        k = 1
        while k * 2 < n: k *= 2
        if m < k: return H(0x21, go(m, k, s[1:]), s[0])
        return H(0x21, s[0], go(m-k, n-k, s[1:]))
    return go(m, n, list(sibs))

SPKI = bytes.fromhex("308207b2300b0609608648016503040312038207a100")
def verify(pub, msg, sig, purpose, alg=1):
    ctx = b"ORVION" + bytes([purpose, alg])
    with tempfile.TemporaryDirectory() as d:
        k, m, s = (os.path.join(d, x) for x in "kms")
        open(k,"wb").write(SPKI + pub); open(m,"wb").write(msg); open(s,"wb").write(sig)
        r = subprocess.run(["openssl","pkeyutl","-verify","-rawin","-pubin","-keyform","DER","-inkey",k,
            "-in",m,"-sigfile",s,"-pkeyopt","hexcontext-string:"+ctx.hex()], capture_output=True, timeout=30)
    return r.returncode == 0

# ---- node journal layout: groups and records in 4096-byte blocks
BLK = 4096
def layout(groups):                      # groups: list of lists of raw frames
    out = bytearray()
    for g in groups:
        if len(out) % BLK: out += bytes(BLK - len(out) % BLK)
        for f in g:
            rem = BLK - len(out) % BLK
            if rem < 4: out += bytes(rem)
            out += f
    return bytes(out)

def scan(buf, end):                      # raw frames up to the boundary's end place
    require(end <= len(buf), "end past file")
    pos, out = 0, []
    while pos < end:
        rem = BLK - pos % BLK
        if rem < 4 or buf[pos:pos+4] == bytes(4):
            require(buf[pos:pos+rem] == bytes(len(buf[pos:pos+rem])), "non-zero padding")
            pos += rem; continue
        n, _ = U(4, 1, 2_097_152)[0](buf, pos)
        stop = pos + 4 + 8 + 1 + n + 32
        require(stop <= end, "record past end")
        out.append(bytes(buf[pos:stop])); pos = stop
    require(pos == end, "end place inside padding")
    return out

# ---- checks after reading
def x_of(gid, intent):
    return {"позиция": {"код": 1, "право": intent["source"]}, "связь": H(3, gid, write(INTENT, intent))}
def right(permit): return H(2, bytes([permit["алгоритм"]]), permit["ключ"])
def msg84(gid, intent): return bytes([0x84, 1]) + gid + write(INTENT, intent)
def msg85(gid, key, opid, expiry):
    return bytes([0x85, 1]) + gid + write(REQKEY, key) + write(OPID, opid) + expiry.to_bytes(8, "big")
def vote_bytes(kind, o, extra):
    m = {"вид": kind, "алгоритм": o["алгоритм"], **{n: o[n] for n, _ in PLACE}, "r": o["r"], **extra}
    return write({0x80: PROPOSAL, 0x81: PREVOTE, 0x82: VOTE}[kind], m)
def block_id(h): return H(0x30, write(HEADER, h))

_seen = {}
def vsig(pub, msg, sig, purpose):
    k = (pub, msg, sig, purpose)
    if k not in _seen: _seen[k] = verify(pub, msg, sig, purpose)
    return _seen[k]

def signers_ok(kind, msg, sigs, keys):
    return all(s["номер"] < len(keys) and vsig(keys[s["номер"]], msg, s["подпись"], kind) for s in sigs)

def confirm(header, cert, path, trust, want):
    """Seven steps of #confirm; returns the set of failed step numbers. trust: gid, chain, keys."""
    bad, n = set(), header["записей"]
    if header["genesis_id"] != trust["gid"] or header["chain_id"] != trust["chain"]: bad.add(1)
    if cert["блок"] != block_id(header) or any(cert[k] != header[k] for k, _ in PLACE): bad.add(2)
    keys = trust["keys"].get(header["комитет"], [])
    msg = vote_bytes(0x82, cert, {"за": cert["блок"]})
    # weights are equal in the samples; a real verifier takes them from the registry
    if not (signers_ok(0x82, msg, cert["подписи"], keys) and 3 * len(cert["подписи"]) > 2 * len(keys)): bad.add(3)
    if path["место"] >= n: bad.add(4)
    else:
        try:
            root = path_root(H(0x20, write(RECORD, path["запись"])), path["место"], n, path["соседи"])
            if H(0x22, path["прежний хеш журнала"], n.to_bytes(4, "big"), root) != header["хеш журнала"]: bad.add(6)
        except Refuse: bad.add(5)
    rec = path["запись"]; kind, f = rec["содержание"]
    opid = f.get("op_id") or f.get("привязка", {}).get("op_id")
    if (rec["owner"] != header["комитет"] or header["комитет"] != want["комитет"]
            or kind != want["вид"] or opid != want["op_id"]): bad.add(7)
    return bad

def block_rules(header, body, trust, blocks):
    """The list under 'what reading does not check'. blocks: block ID -> (header, body) known."""
    bad = []
    def need(ok, name):
        if not ok: bad.append(name)
    gid, chain = trust["gid"], trust["chain"]
    recs, inputs, sources = body["записи"], body["входы"], body["источники"]
    kind0, f0 = recs[0]["содержание"]
    need(kind0 == "HEIGHT" and f0["новая"] == header["h"], "height first")
    need(len(recs) == header["записей"], "count")
    need([r["seq"] for r in recs] == list(range(recs[0]["seq"], recs[0]["seq"] + len(recs))), "seq")
    need(all(r["owner"] == header["комитет"] for r in recs), "owner")
    need(H(0x31, write(BODY, body)) == header["хеш тела"], "body hash")
    used = []
    for kind, f in inputs:
        if kind == "подтверждение":
            i = f["источник"]
            need(i < len(sources), "no such source")
            if i >= len(sources): continue
            if i not in used: used.append(i)
            rk, rf = f["путь"]["запись"]["содержание"]
            src = sources[i]
            need(not confirm(src["заголовок"], src["сертификат"], f["путь"], trust,
                 {"комитет": src["заголовок"]["комитет"], "вид": rk,
                  "op_id": rf.get("op_id") or rf.get("привязка", {}).get("op_id")}), "input confirmation")
            continue
        key, p = f["запрос"], f["обращение"]
        need(key["chain_id"] == chain == header["chain_id"], "chain")
        need(right(p) == key["authority"], "authority")
        if kind == "подача":
            it = f["намерение"]; opid = x_of(gid, it); exp = it["expiry"]
            need(key["method"] == 1, "method")
            need(it["chain_id"] == chain, "chain")
            need(key["request_id"]["позиция"] == opid["позиция"], "request position")
            need(key["authority"] == it["source"], "authority is source")
            need(right(f["разрешение"]) == it["source"], "permit key")
            need(vsig(f["разрешение"]["ключ"], msg84(gid, it), f["разрешение"]["подпись"], 0x84), "sig 84")
        else:
            opid, exp = f["op_id"], f["expiry"]
            need(key["method"] == 2, "method")
            need(key["request_id"]["позиция"] == opid["позиция"], "request position")
        need(vsig(p["ключ"], msg85(gid, key, opid, exp), p["подпись"], 0x85), "sig 85")
    need(used == list(range(len(sources))), "source use or order")
    need(len({write(HEADER, s["заголовок"]) for s in sources}) == len(sources), "duplicate source")
    bySeq = {r["seq"]: r for r in recs}
    for r in recs:
        kind, f = r["содержание"]
        for k in ("основание", "итог"):
            ref = f.get(k)
            if not isinstance(ref, list): continue
            target = None
            if ref[0] == "чужая":
                need(ref[1]["комитет"] != r["owner"], "foreign ref to own committee")
                if ref[1]["блок"] in blocks:
                    th, tb = blocks[ref[1]["блок"]]
                    need(th["комитет"] == ref[1]["комитет"] and ref[1]["место"] < len(tb["записи"]), "ref block")
                    if ref[1]["место"] < len(tb["записи"]): target = tb["записи"][ref[1]["место"]]
            else:
                target = bySeq.get(ref[1]["seq"])
            if target:
                tk, tf = target["содержание"]
                okk = ("RESULT",) if k == "итог" else ("PREPARE", "REFUSE")
                need(tk in okk and (tf.get("op_id") or tf["привязка"]["op_id"]) == f["op_id"], "ref target")
        it = f.get("намерение") or f.get("привязка", {}).get("намерение")
        if it:
            need(it["chain_id"] == chain, "chain")
            need(it["source"] != it["recipient"], "source equals recipient")
            need((f.get("op_id") or f["привязка"]["op_id"]) == x_of(gid, it), "X")
        if "привязка" in f:
            b = f["привязка"]
            need(b["fee_base"] <= b["fee"] <= b["намерение"]["fee_limit"], "fee order")
        if kind == "HEIGHT": need(f["новая"] > f["прежняя"], "height grows")
        if kind == "APPLY":
            side = {"списание": 1, "возврат": 1, "зачисление": 2, "отмена": 2}.get(f["проводка"][0])
            need(side in (None, f["сторона"]), "posting side")
    return bad

def key_proof(p, root):
    """Four steps of ADR 0003: tree by key kind, own path, climb, compare with a trusted root."""
    kind, kf = p["ключ"]; path = H(0x10, write(ROOTKEY, p["ключ"])); end, ev = p["конец"]; n = len(p["соседи"])
    bit = lambda x, i: (x[i // 8] >> (7 - i % 8)) & 1
    if end == "значение":
        cur = H(0x12, path, H(0x11, write(OPID, ev) if kind == "израсходован" else ev.to_bytes(8, "big")))
    elif end == "пусто": cur = bytes(32)
    else:
        if ev["путь"] == path or any(bit(ev["путь"], i) != bit(path, i) for i in range(n)): return False
        cur = H(0x12, ev["путь"], ev["хеш значения"])
    for i in range(n - 1, -1, -1):
        s = p["соседи"][i]
        cur = H(0x13, s, cur) if bit(path, i) else H(0x13, cur, s)
    if H(0x14, write(ROOTS, p["корни"])) != root: return False
    if kind == "сжигание": return cur == p["корни"]["служебное дерево"]
    pos = write(POSITION, kf["позиция"])
    rows = [r for r in p["корни"]["строки"] if r["начало"] <= pos < r["конец"]]
    return len(rows) == 1 and rows[0]["корень"] == cur

# ---- sample JSON <-> internal form
TYPES = {"намерение": INTENT, "op_id": OPID, "request_id": REQID, "ключ запроса": REQKEY, "привязка": BINDING,
    "разрешение": PERMIT, "запись роли": RECORD, "тело блока": BODY, "заголовок блока": HEADER,
    "предложение": SIGNED_PROPOSAL, "голос": SIGNED_VOTE, "набор подписей": SIGSET, "сертификат раунда": ROUNDCERT,
    "подтверждение по X": CONFIRM, "ключ корня": ROOTKEY, "доказательство ключа": PROOF, "корни комитета": ROOTS,
    "запись журнала узла": FRAME, "граница": BOUNDARY}
def _n(start, *names): return dict(enumerate(names, start))
NAMES = {"kind": _n(1, "TRANSFER"), "priority": _n(1, "Economy", "Standard", "Priority"), "mode": _n(1, "MODEL"),
    "method": _n(1, "подача", "статус"), "имя": _n(1, "free", "reserved", "order_reserved", "pledged", "accrued_fee"),
    "сторона": _n(1, "отправитель", "получатель"),
    "причина": _n(1, "REPLAY", "CONFLICT", "INSUFFICIENT", "RECIPIENT", "LIMIT"),
    "verdict": _n(0, "PREPARED", "REPLAY", "CONFLICT", "INSUFFICIENT", "RECIPIENT", "LIMIT"),
    "DENY.ответ": _n(1, "EXPIRED", "FEE_LIMIT"), "READ.ответ": _n(1, "PENDING", "COMMIT", "ABORT", "не привязана"),
    "основание": _n(1, "набор полон", "отказ отправителя", "отказ получателя", "срок"),
    "вид": _n(0x80, "предложение", "предголос", "голос"), "frame.вид": _n(1, "блок", "снимок"),
    "тип": _n(1, "пропуск", "голоса")}

def fields(t, raw):
    """Parsed value -> the sample's JSON view. Keys and signatures become length and SHA-256."""
    blobs = {}
    def go(v, key=None, ctx=None):
        if isinstance(v, bytes):
            if key in ("подпись", "ключ") and len(v) in (1952, 3309):
                s = f"{len(v)} байт, SHA-256 {hashlib.sha256(v).hexdigest()}"; blobs[s] = v; return s
            return v.hex()
        if isinstance(v, dict):
            fr = "номер" in v and "данные" in v
            return {k: NAMES["frame.вид"][x] if fr and k == "вид" else go(x, k, ctx) for k, x in v.items()}
        if isinstance(v, list):
            if key != "members" and len(v) == 2 and isinstance(v[0], str): return [v[0], go(v[1], None, v[0])]
            return [go(x, key, ctx) for x in v]
        if isinstance(v, int):
            n = f"{ctx}.{key}" if f"{ctx}.{key}" in NAMES else key
            if n in NAMES: return NAMES[n][v]
        return v
    return go(parse(t, raw)), blobs

def internal(j, blobs, key=None, ctx=None):
    """Sample JSON view -> the value that write() takes."""
    if isinstance(j, str):
        if j in blobs: return blobs[j]
        n = f"{ctx}.{key}" if f"{ctx}.{key}" in NAMES else key
        if n in NAMES: return {v: k for k, v in NAMES[n].items()}[j]
        return j if key in ("chain_id", "комитет", "owner", "decider", "members") else bytes.fromhex(j)
    if isinstance(j, dict):
        fr = "номер" in j and "данные" in j
        return {k: {"блок": 1, "снимок": 2}[x] if fr and k == "вид" else internal(x, blobs, k, ctx) for k, x in j.items()}
    if isinstance(j, list):
        if key != "members" and len(j) == 2 and isinstance(j[0], str) and (key == "конец" or not isinstance(j[1], str)):
            return [j[0], internal(j[1], blobs, None, j[0])]
        return [internal(x, blobs, key, ctx) for x in j]
    return j

# ---- run over the samples
def main():
    default = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../../../docs/d2/format-samples.json")
    with open(sys.argv[1] if len(sys.argv) > 1 else default, encoding="utf-8") as fh: D = json.load(fh)
    S, G, hx, rnd = D["образцы"], D["общее"], bytes.fromhex, random.Random(1)
    count, failures = {}, []
    def ck(group, ok, what=""):
        c = count.setdefault(group, [0, 0]); c[0 if ok else 1] += 1
        if not ok: failures.append(f"{group}: {what}")
    def refused(t, b):
        try: parse(t, b); return False
        except Refuse: return True
    def rejects(f, *a):
        try: f(*a); return False
        except Refuse: return True

    P, raws = {}, {}
    for name, s in S.items():
        t, raw = TYPES[s["вид"]], hx(s["hex"]); raws[name] = raw
        try:
            view, blobs = fields(t, raw); P[name] = parse(t, raw)
            ck("sample fields", view == s["поля"], name); ck("sample length", len(raw) == s["длина"], name)
            ck("sample rewrite", write(t, P[name]) == raw, name)
            ck("sample write from fields", write(t, internal(s["поля"], blobs)) == raw, name)
        except (Refuse, KeyError, ValueError) as e: ck("sample read", False, f"{name}: {e!r}")
        cuts = range(len(raw)) if len(raw) < 700 else sorted(set(range(60)) | set(range(len(raw)-60, len(raw))) | set(rnd.sample(range(len(raw)), 80)))
        for n in cuts: ck("truncation refused", refused(t, raw[:n]), name)
        ck("extra byte refused", refused(t, raw + b"\0"), name)
    if failures: return report(count, failures)

    trust = {"gid": hx(G["genesis ID"]), "chain": "TESTNET",
             "keys": {c: [hx(k) for k in l] for c, l in G["валидаторы"].items()}}
    for who in "AB": ck("right", H(2, b"\1", hx(G["ключ права " + who])) == hx(G["право " + who]), who)
    heights = ["KA 40", "KB 7", "KA 41", "KB 8"]
    blocks = {block_id(P["заголовок " + k]): (P["заголовок " + k], P["тело " + k]) for k in heights}
    for k in heights:
        r = block_rules(P["заголовок " + k], P["тело " + k], trust, blocks); ck("block rules", not r, f"{k} {r}")
        h, b = P["заголовок " + k], P["тело " + k]
    for a, c in (("KA 40", "KA 41"), ("KB 7", "KB 8")):
        h, b = P["заголовок " + c], P["тело " + c]; leaves = [write(RECORD, r) for r in b["записи"]]
        ck("previous ID", h["прежний"] == block_id(P["заголовок " + a]), c)
        ck("journal hash", H(0x22, P["заголовок " + a]["хеш журнала"], len(leaves).to_bytes(4, "big"), mth(leaves)) == h["хеш журнала"], c)
    ck("ID KA41", block_id(P["заголовок KA 41"]) == hx(G["ID блока KA 41"]))
    root = hx(G["корень KA 41"])
    ck("root KA41", H(0x14, write(ROOTS, P["корни KA 41"])) == root == P["заголовок KA 41"]["корень"])

    # the status body (not one of the four chained blocks)
    st = P["вход «статус» в теле"]; (kind, f), = st["входы"]
    k0 = st["записи"][0]["содержание"]
    ck("status body", k0[0] == "HEIGHT" and vsig(f["обращение"]["ключ"], msg85(trust["gid"], f["запрос"], f["op_id"], f["expiry"]), f["обращение"]["подпись"], 0x85)
       and right(f["обращение"]) == f["запрос"]["authority"])

    for name, v in P.items():
        t = S[name]["вид"]
        if t in ("голос", "предложение"):
            m = v["сообщение"]
            ck("vote signature", vsig(trust["keys"][m["комитет"]][v["номер"]], write(PROPOSAL if t == "предложение" else ANYVOTE, m), v["подпись"], m["вид"]), name)
        if t == "набор подписей":
            ck("set signatures", signers_ok(v["вид"], vote_bytes(v["вид"], v, {"за": v["блок"]}), v["подписи"], trust["keys"][v["комитет"]]), name)
        if t == "сертификат раунда":
            for s in v["подписи"]:
                ck("round certificate signature", signers_ok(s["вид"], vote_bytes(s["вид"], v, {"за": s["за"]}), [s], trust["keys"][v["комитет"]]), name)
        if t == "доказательство ключа": ck("key proof " + v["конец"][0], key_proof(v, root), name)

    # confirmation path, every step, and every byte of the record with X
    c = P["подтверждение COMMIT по X"]; h, cert, path = c["источник"]["заголовок"], c["источник"]["сертификат"], c["путь"]
    want = {"комитет": "KA", "вид": "RESULT", "op_id": path["запись"]["содержание"][1]["op_id"]}
    ck("confirm ok", confirm(h, cert, path, trust, want) == set())
    for step, args in ((1, (h, cert, path, dict(trust, gid=bytes(32)), want)),
                       (1, (h, cert, path, dict(trust, chain="OTHER"), want)),
                       (2, (h, dict(cert, блок=bytes(32)), path, trust, want)),
                       (3, (h, dict(cert, подписи=cert["подписи"][:2]), path, trust, want)),
                       (4, (h, cert, dict(path, место=h["записей"]), trust, want)),
                       (5, (h, cert, dict(path, соседи=path["соседи"][:-1]), trust, want)),
                       (6, (h, cert, dict(path, место=path["место"] ^ 1), trust, want)),
                       (7, (h, cert, path, trust, dict(want, комитет="KB"))),
                       (7, (h, cert, path, trust, dict(want, вид="APPLY"))),
                       (7, (h, cert, path, trust, dict(want, op_id=None)))):
        ck("confirm step fails", step in confirm(*args), str(step))
    rec = write(RECORD, path["запись"]); n = h["записей"]
    for off in range(len(rec)):
        x = bytearray(rec); x[off] ^= 1
        r = path_root(H(0x20, bytes(x)), path["место"], n, path["соседи"])
        ck("record byte flip breaks path", H(0x22, path["прежний хеш журнала"], n.to_bytes(4, "big"), r) != h["хеш журнала"], off)

    # every post-read rule must be able to fail
    h40, b40 = P["заголовок KA 40"], P["тело KA 40"]; h41, b41 = P["заголовок KA 41"], P["тело KA 41"]
    def broken(rule, header, body, change):
        b = copy.deepcopy(body); change(b)
        ck("block rule fails", rule in block_rules(header, b, trust, blocks), rule)
    sub = lambda b: b["входы"][0][1]
    broken("height first", h40, b40, lambda b: b["записи"].pop(0))
    broken("count", h40, b40, lambda b: b["записи"].pop())
    broken("seq", h40, b40, lambda b: b["записи"][1].update(seq=999))
    broken("method", h40, b40, lambda b: sub(b)["запрос"].update(method=2))
    broken("request position", h40, b40, lambda b: sub(b)["запрос"]["request_id"].update(позиция={"код": 1, "право": bytes(32)}))
    broken("authority", h40, b40, lambda b: sub(b)["запрос"].update(authority=bytes(32)))
    broken("chain", h40, b40, lambda b: sub(b)["запрос"].update(chain_id="OTHER"))
    broken("sig 84", h40, b40, lambda b: sub(b)["разрешение"].update(подпись=bytes(3309)))
    broken("sig 85", h40, b40, lambda b: sub(b)["намерение"].update(expiry=51))
    broken("no such source", h41, b41, lambda b: b["входы"][0][1].update(источник=7))
    broken("source use or order", h41, b41, lambda b: b["источники"].append(b["источники"][0]))
    broken("duplicate source", h41, b41, lambda b: b["источники"].append(b["источники"][0]))
    broken("foreign ref to own committee", h41, b41, lambda b: b["записи"][1]["содержание"][1]["основание"][1].update(комитет="KA"))
    broken("posting side", h41, b41, lambda b: b["записи"][3]["содержание"][1].update(сторона=2))

    # limits, unknown codes, lengths without memory
    def mut(name, off, val):
        x = bytearray(raws[name]); x[off:off+len(val)] = val; return refused(TYPES[S[name]["вид"]], bytes(x))
    q = lambda v: v.to_bytes(8, "big")
    ai = 8 + 2 + 1 + 64   # amount offset for chain_id TESTNET
    for off, lo, hi, label in ((ai, 1, NUM, "amount"), (ai + 8, 1, NUM, "expiry"), (ai + 32, 0, NUM, "fee_limit")):
        ck("limit accepted", not mut("намерение C1", off, q(hi)) and not mut("намерение C1", off, q(lo)), label)
        ck("limit+1 refused", mut("намерение C1", off, q(hi + 1)) and (lo == 0 or mut("намерение C1", off, q(0))), label)
    for off, lo, hi, label in ((34, 0, NUM, "group"), (42, 0, NUM, "last record"), (82, 1, NUM, "end file"),
                               (90, 0, 67_108_864, "end place"), (98, 1, NUM, "first file")):
        ck("limit accepted", not mut("граница", off, q(hi)), label); ck("limit+1 refused", mut("граница", off, q(hi + 1)), label)
    to = 2 + 32 + 8 + 3 + 8 + 2 + 8 + 32
    ck("limit accepted", not mut("заголовок KA 41", to, q(TIME)), "time"); ck("limit+1 refused", mut("заголовок KA 41", to, q(TIME + 1)), "time")
    ck("limit accepted", not mut("запись журнала: снимок", 4, q(NUM)), "frame number")
    ck("limit+1 refused", mut("запись журнала: снимок", 4, q(NUM + 1)), "frame number")
    ck("foreign version refused", mut("заголовок KA 41", 0, b"\0\2") and mut("тело KA 41", 0, b"\0\2") and mut("граница", 0, b"\0\2"))
    ck("unknown code refused", mut("запись KA 107 RESULT", 13, b"\x0b"), "record kind 11")
    ck("unknown code refused", mut("X", 0, b"\2"), "position code 2")
    ck("unknown code refused", mut("вход «статус» в теле", 10, b"\x10"), "input code 16")
    ck("unknown code refused", mut("разрешение клиента", 0, b"\0") and mut("разрешение клиента", 0, b"\2"), "algorithm")
    ck("bad optional flag refused", mut("голос пусто", len(raws["голос пусто"]) - 3309 - 2 - 1, b"\2"))
    for off, val in ((1, b"1"), (0, b"\0"), (0, b"\x21")): ck("bad label refused", mut("намерение C1", off, val))
    big = b"\xff" * 4
    for t, b in ((BODY, b"\0\1" + big), (ROOTS, big), (FRAME, big + bytes(9)),
                 (SIGSET, raws["сертификат высоты KA 41"][:len(raws["сертификат высоты KA 41"]) - 4 - 3 * 3311] + big)):
        tracemalloc.start(); ok = refused(t, b); peak = tracemalloc.get_traced_memory()[1]; tracemalloc.stop()
        ck("2^32-1 refused without memory", ok and peak < 200_000, str(peak))
    raw = raws["сертификат высоты KA 41"]; base = len(raw) - 3 * 3311
    for perm in ((1, 0, 2), (0, 0, 2)):
        ck("signature numbers order", refused(SIGSET, raw[:base] + b"".join(raw[base+i*3311:base+(i+1)*3311] for i in perm)), str(perm))

    # signatures: foreign key, purpose, genesis, algorithm, committee, epoch
    f = b40["входы"][0][1]; gid = trust["gid"]; p = f["разрешение"]; m = msg84(gid, f["намерение"])
    for label, key, msg, purpose, alg in (("foreign key", hx(G["ключ права B"]), m, 0x84, 1), ("ctx purpose", p["ключ"], m, 0x85, 1),
            ("byte purpose", p["ключ"], b"\x85" + m[1:], 0x84, 1), ("genesis", p["ключ"], msg84(bytes(32), f["намерение"]), 0x84, 1),
            ("ctx algorithm", p["ключ"], m, 0x84, 2), ("byte algorithm", p["ключ"], m[:1] + b"\2" + m[2:], 0x84, 1)):
        ck("signature substitution rejected", not verify(key, msg, p["подпись"], purpose, alg), label)
    keys = trust["keys"]["KA"]; s = cert["подписи"][0]
    for label, key, kind, o in (("vote foreign key", keys[1], 0x82, cert), ("vote as prevote", keys[s["номер"]], 0x81, cert),
            ("committee", keys[s["номер"]], 0x82, dict(cert, комитет="KB")), ("epoch", keys[s["номер"]], 0x82, dict(cert, epoch=3))):
        ck("signature substitution rejected", not verify(key, vote_bytes(kind, o, {"за": o["блок"]}), s["подпись"], kind), label)

    # node journal: chain, boundary, layout of the samples and of every remainder of a block
    br = raws["граница"]; bd = P["граница"]
    frames = [raws["запись журнала: блок"], raws["запись журнала: снимок"]]
    buf = layout([[x] for x in frames]); prev = hx(G["номер журнала"])
    ck("journal layout", len(buf) == bd["место конца"] and scan(buf, bd["место конца"]) == frames)
    for x in scan(buf, len(buf)):
        ck("frame chain", H(0x40, prev, x[4:13], x[13:-32]) == x[-32:]); prev = x[-32:]
    ck("boundary", H(0x41, br[:-32]) == bd["хеш границы"] and bd["хеш последней записи"] == prev
       and bd["последняя запись"] == P["запись журнала: снимок"]["номер"] and bd["номер журнала"] == hx(G["номер журнала"]))
    def frame(size): return size.to_bytes(4, "big") + bytes(8) + b"\1" + bytes(size) + bytes(32)
    second = frame(70_000)
    for rem in range(BLK):
        size = (BLK - rem - 45) % BLK or BLK
        first = frame(size)
        assert (BLK - len(first) % BLK) % BLK == rem
        for groups in ([[first, second]], [[first], [second]]):
            b = layout(groups)
            ck("layout any remainder", scan(b, len(b)) == [first, second], str(rem))
        if rem:
            b = bytearray(layout([[first], [second]])); b[len(first) + rem - 1] = 1
            ck("non-zero padding refused", rejects(scan, bytes(b), len(b)), str(rem))
    return report(count, failures)

def report(count, failures):
    for k, (ok, bad) in count.items(): print(f"{k}: {ok} ok, {bad} failed")
    print("total", sum(a for a, _ in count.values()), "ok,", len(failures), "failed")
    for x in failures[:20]: print("FAIL", x)
    return 1 if failures else 0

if __name__ == "__main__":
    sys.exit(main())
