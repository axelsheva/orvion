"""Программа автора для docs/d2/format.md: схема полей, запись, чтение и образцы.

python3 author.py make   — собрать образцы заново (подписи делает openssl 3.5 или новее)
python3 author.py check  — прочитать образцы, записать снова, испортить каждое поле и каждый байт
Ключи, genesis и суммы испытательные, TEST. Рабочих ключей здесь нет.
"""
import hashlib, json, os, re, subprocess, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
SAMPLES = os.path.join(HERE, "../../../docs/d2/format-samples.json")
MAX = 999_999_999_999
TIME_MAX = 253_402_300_799_999
BLOCK_MAX = 983_040
ZERO = bytes(32)

# Назначения: первый байт каждого хеша и каждых подписанных байтов.
P = dict(право=0x02, операция=0x03, ключ=0x10, значение=0x11, лист=0x12, узел=0x13, корень=0x14,
         лист_записи=0x20, узел_записей=0x21, журнал=0x22, блок=0x30, тело=0x31, запись=0x40, граница=0x41,
         предложение=0x80, предголос=0x81, голос=0x82, действие=0x84, обращение=0x85)


class Refuse(Exception):
    pass


def need(ok, why):
    if not ok:
        raise Refuse(why)


def H(purpose, *parts):
    return hashlib.sha256(bytes([P[purpose]]) + b"".join(parts)).digest()


class In:
    """Вход. Взять можно только то, что есть: длина из данных память не выделяет."""
    def __init__(self, b, base=0):
        self.b, self.i, self.base = b, 0, base               # base — место этих байтов во внешней записи

    def take(self, n):
        need(self.i + n <= len(self.b), "обрыв")
        self.i += n
        return self.b[self.i - n:self.i]


class U:
    def __init__(self, n, low=0, high=None):
        self.n, self.low, self.high = n, low, (1 << 8 * n) - 1 if high is None else high

    def put(self, v):
        need(isinstance(v, int) and self.low <= v <= self.high, "предел числа")
        return v.to_bytes(self.n, "big")

    def get(self, s):
        v = int.from_bytes(s.take(self.n), "big")
        need(self.low <= v <= self.high, "предел числа")
        return v


class Code:
    def __init__(self, *names, **codes):
        self.by = {**{i + 1: n for i, n in enumerate(names)}, **{c: n for n, c in codes.items()}}
        self.of = {n: c for c, n in self.by.items()}

    def put(self, v):
        need(v in self.of, "код")
        return bytes([self.of[v]])

    def get(self, s):
        c = s.take(1)[0]
        need(c in self.by, "код")
        return self.by[c]


class Fix:
    def __init__(self, n):
        self.n = n

    def put(self, v):
        b = bytes.fromhex(v)
        need(len(b) == self.n, "длина")
        return b

    def get(self, s):
        return s.take(self.n).hex()


class Label:
    def put(self, v):
        need(re.fullmatch(r"[A-Z][A-Z0-9_]{0,31}", v, re.A) is not None, "метка")
        return bytes([len(v)]) + v.encode()

    def get(self, s):
        n = s.take(1)[0]
        need(1 <= n <= 32, "метка")
        v = s.take(n).decode("latin-1")
        need(re.fullmatch(r"[A-Z][A-Z0-9_]*", v, re.A) is not None, "метка")
        return v


class Option:
    def __init__(self, t):
        self.t = t

    def put(self, v):
        return b"\0" if v is None else b"\1" + self.t.put(v)

    def get(self, s):
        c = s.take(1)[0]
        need(c <= 1, "код")
        return self.t.get(s) if c else None


class List:
    def __init__(self, t, high, low=0, rule=None):
        self.t, self.high, self.low, self.rule = t, high, low, rule

    def put(self, v):
        need(self.low <= len(v) <= self.high, "предел списка")
        need(not self.rule or self.rule(v), "порядок")
        return len(v).to_bytes(4, "big") + b"".join(map(self.t.put, v))

    def get(self, s):
        n = int.from_bytes(s.take(4), "big")
        need(self.low <= n <= self.high, "предел списка")
        v = [self.t.get(s) for _ in range(n)]
        need(not self.rule or self.rule(v), "порядок")
        return v


class Rec:
    def __init__(self, *fields, rule=None):
        self.fields, self.rule = fields, rule

    def put(self, v):
        need(set(v) == {n for n, _ in self.fields}, "поля")
        need(not self.rule or self.rule(v), "связь полей")
        return b"".join(t.put(v[n]) for n, t in self.fields)

    def get(self, s):
        v = {n: t.get(s) for n, t in self.fields}
        need(not self.rule or self.rule(v), "связь полей")
        return v


class Var:
    """Код, затем поля этого кода. Значение: [имя, поля]."""
    def __init__(self, **cases):
        self.code = Code(**{n: c for n, (c, _) in cases.items()})
        self.cases = {n: t for n, (_, t) in cases.items()}

    def put(self, v):
        return self.code.put(v[0]) + self.cases[v[0]].put(v[1])

    def get(self, s):
        n = self.code.get(s)
        return [n, self.cases[n].get(s)]


def read(t, b, base=0):
    s = In(b, base)
    v = t.get(s)
    need(s.i == len(b), "лишние байты")
    return v


b32, num, pos_num, ver, lab = Fix(32), U(8, 0, MAX), U(8, 1, MAX), U(2, 1, 1), Label()
alg = U(1, 1, 1)
rounds, index = U(4), U(2, 0, 99)
sig, pub = Fix(3309), Fix(1952)
ascending = lambda key: lambda v: all(key(a) < key(b) for a, b in zip(v, v[1:]))

position = Rec(("код", U(1, 1, 1)), ("право", b32))
op_id = Rec(("позиция", position), ("связь", b32))
request_id = Rec(("позиция", position), ("случайная часть", Fix(16)))
intent = Rec(("chain_id", lab), ("intent_v", ver), ("kind", Code("TRANSFER")), ("source", b32), ("recipient", b32),
             ("amount", pos_num), ("expiry", pos_num), ("replay_key", Fix(16)), ("fee_limit", num),
             ("priority", Code("Economy", "Standard", "Priority")), ("mode", Code("MODEL")), ("protection_v", ver))
permit = Rec(("алгоритм", alg), ("ключ", pub), ("подпись", sig))
request_key = Rec(("chain_id", lab), ("authority", b32), ("method", Code("подача", "статус")), ("request_id", request_id))
binding = Rec(("op_id", op_id), ("намерение", intent), ("rules_v", ver), ("epoch", num), ("bound_map", num),
              ("members", List(lab, 2, 1, lambda v: len(set(v)) == len(v))), ("decider", lab), ("fee", num), ("fee_base", num))
side = Code("отправитель", "получатель")
reason = dict(REPLAY=1, CONFLICT=2, INSUFFICIENT=3, RECIPIENT=4, LIMIT=5)
ground = Var(своя=(1, Rec(("seq", pos_num))), чужая=(2, Rec(("комитет", lab), ("блок", b32), ("место", U(4, 0, 65534)))))
balances = Rec(*[(n, num) for n in ("free", "reserved", "order_reserved", "pledged", "accrued_fee", "pending_credit")])
nothing = Rec()
posting = Var(списание=(1, Rec(("released", num), ("accrued", num), ("burned", num))), зачисление=(2, Rec(("amount", pos_num))),
              возврат=(3, Rec(("amount", pos_num))), отмена=(4, Rec(("amount", pos_num))), нет=(5, nothing))
content = Var(
    BIND=(1, Rec(("запрос", request_key), ("привязка", binding))),
    LINK=(2, Rec(("запрос", request_key), ("op_id", op_id), ("намерение", intent))),
    DENY=(3, Rec(("запрос", request_key), ("op_id", op_id), ("намерение", intent), ("height", pos_num), ("fee", num), ("ответ", Code("EXPIRED", "FEE_LIMIT")))),
    READ=(4, Rec(("запрос", request_key), ("op_id", op_id), ("expiry", pos_num), ("position", num), ("height", pos_num), ("ответ", Code("PENDING", "COMMIT", "ABORT", "не привязана")))),
    PREPARE=(5, Rec(("сторона", side), ("привязка", binding), ("сумма", pos_num))),
    REFUSE=(6, Rec(("сторона", side), ("привязка", binding), ("причина", Code(**reason)), ("остатки", balances))),
    EVIDENCE=(7, Rec(("op_id", op_id), ("сторона", side), ("verdict", Code(PREPARED=0, **reason)), ("основание", ground), ("height", pos_num))),
    HEIGHT=(8, Rec(("прежняя", num), ("новая", pos_num), ("epoch", num))),
    RESULT=(9, Rec(("op_id", op_id), ("основание", Code("набор полон", "отказ отправителя", "отказ получателя", "срок")), ("height", pos_num))),
    APPLY=(10, Rec(("op_id", op_id), ("сторона", side), ("итог", ground), ("проводка", posting))))
record = Rec(("store_v", ver), ("owner", lab), ("seq", pos_num), ("содержание", content))

target = Option(b32)
place = [("genesis_id", b32), ("chain_id", lab), ("комитет", lab), ("epoch", num), ("rules_v", ver)]
vote_code = Code(предголос=0x81, голос=0x82)
vote_bytes = Rec(("вид", vote_code), ("алгоритм", alg), *place, ("h", pos_num), ("r", rounds), ("за", target))
proposal_bytes = Rec(("вид", Code(предложение=0x80)), ("алгоритм", alg), *place, ("h", pos_num), ("r", rounds), ("блок", b32), ("vr", Option(rounds)))
vote = Rec(("сообщение", vote_bytes), ("номер", index), ("подпись", sig))
proposal = Rec(("сообщение", proposal_bytes), ("номер", index), ("подпись", sig))
by_index = ascending(lambda x: x["номер"])
quorum = Rec(("версия", ver), ("вид", vote_code), ("алгоритм", alg), *place, ("h", pos_num), ("r", rounds), ("блок", b32),
             ("подписи", List(Rec(("номер", index), ("подпись", sig)), 100, 1, by_index)))
round_cert = Rec(("версия", ver), ("тип", Code("пропуск", "голоса")), ("алгоритм", alg), *place, ("h", pos_num), ("r", rounds),
                 ("подписи", List(Rec(("номер", index), ("вид", vote_code), ("за", target), ("подпись", sig)), 100, 1, by_index)),
                 rule=lambda v: v["тип"] == "пропуск" or all(x["вид"] == "голос" for x in v["подписи"]))

header = Rec(("версия", ver), *place, ("h", pos_num), ("прежний", b32), ("время", U(8, 0, TIME_MAX)), ("корень", b32),
             ("хеш журнала", b32), ("записей", U(4, 1, 65535)), ("хеш тела", b32))
source = Rec(("заголовок", header), ("сертификат", quorum), rule=lambda v: v["сертификат"]["вид"] == "голос")
path = Rec(("прежний хеш журнала", b32), ("место", U(4, 0, 65534)), ("соседи", List(b32, 16)), ("запись", record))
confirm = Rec(("версия", ver), ("источник", source), ("путь", path))
given = Var(подача=(1, Rec(("запрос", request_key), ("намерение", intent), ("разрешение", permit), ("обращение", permit))),
            статус=(2, Rec(("запрос", request_key), ("op_id", op_id), ("expiry", pos_num), ("обращение", permit))),
            подтверждение=(3, Rec(("источник", U(4, 0, 65534)), ("путь", path))))
body = Rec(("версия", ver), ("источники", List(source, 65535)), ("входы", List(given, 65535)), ("записи", List(record, 65535, 1)))


class Block:
    fields = Rec(("заголовок", header), ("тело", body))

    def put(self, v):
        b = self.fields.put(v)
        need(len(b) <= BLOCK_MAX, "предел блока")
        return b

    def get(self, s):
        start = s.i
        v = self.fields.get(s)
        need(s.i - start <= BLOCK_MAX, "предел блока")
        return v


block = Block()

pair_key = Var(остаток=(1, Rec(("позиция", position), ("имя", Code("free", "reserved", "order_reserved", "pledged", "accrued_fee")))),
               сжигание=(2, nothing), израсходован=(3, Rec(("позиция", position), ("replay_key", Fix(16)))))
pair_value = dict(остаток=num, сжигание=num, израсходован=op_id)
row = Rec(("начало", Fix(33)), ("конец", Fix(33)), ("корень", b32), rule=lambda v: v["начало"] < v["конец"])
rows = List(row, 1024, 0, lambda v: all(a["конец"] <= b["начало"] for a, b in zip(v, v[1:])))
roots = Rec(("строки", rows), ("служебное дерево", b32))


class KeyProof:
    """Вид значения следует из вида ключа, поэтому в байтах его нет."""
    head = Rec(("версия", ver), ("ключ", pair_key), ("корни", roots), ("соседи", List(b32, 256)))
    other = Rec(("путь", b32), ("хеш значения", b32))

    def end(self, v):
        return Var(значение=(1, pair_value[v["ключ"][0]]), пусто=(2, nothing), **{"чужой лист": (3, self.other)})

    def put(self, v):
        v = dict(v)
        end = v.pop("конец")
        return self.head.put(v) + self.end(v).put(end)

    def get(self, s):
        v = self.head.get(s)
        return {**v, "конец": self.end(v).get(s)}


key_proof = KeyProof()
snapshot = Rec(("версия", ver), ("h", pos_num), ("хеш снимка", b32), ("корень", b32))
decided = Rec(("блок", block), ("сертификат", quorum), rule=lambda v: v["сертификат"]["вид"] == "голос")
journal_id = b32


class Frame:
    """Рамка записи журнала узла. Хеш проверяют отдельно: нужен хеш прежней записи."""
    kinds = Code(блок=1, снимок=2)
    data = dict(блок=decided, снимок=snapshot)

    def put(self, v):
        d = self.data[v["вид"]].put(v["данные"])
        need(len(d) <= 2_097_152, "предел записи")
        return len(d).to_bytes(4, "big") + pos_num.put(v["номер"]) + self.kinds.put(v["вид"]) + d + b32.put(v["хеш"])

    def get(self, s):
        n = int.from_bytes(s.take(4), "big")
        need(1 <= n <= 2_097_152, "предел записи")
        number, kind = pos_num.get(s), self.kinds.get(s)
        return {"номер": number, "вид": kind, "данные": read(self.data[kind], s.take(n), s.i - n), "хеш": b32.get(s)}


frame = Frame()


def lay(groups):
    """Группы записей по правилу docs/d2/format.md#node-journal. Возвращает байты и место конца."""
    out = b""
    fill = lambda: bytes(-len(out) % 4096)
    for g in groups:
        out += fill()
        for r in g:
            if -len(out) % 4096 in (1, 2, 3):
                out += fill()
            out += r
    return out, len(out)


def unlay(b, end):
    """Обратно: записи до места конца из границы."""
    i, got = 0, []
    while i < end:
        left = 4096 - i % 4096
        n = int.from_bytes(b[i:i + 4], "big") if left >= 4 else 0
        if n == 0:
            need(not any(b[i:i + left]), "в остатке блока не нули")
            i += left
        else:
            need(i + n + 45 <= end, "обрыв")
            got.append(b[i:i + n + 45]); i += n + 45
    return got


boundary = Rec(("версия", ver), ("номер журнала", journal_id), ("группа", num), ("последняя запись", num), ("хеш последней записи", b32),
               ("файл конца", pos_num), ("место конца", U(8, 0, 67_108_864)), ("первый нужный файл", pos_num),
               ("хеш перед ним", b32), ("хеш границы", b32))

TYPES = dict(намерение=intent, **{"op_id": op_id, "request_id": request_id, "ключ запроса": request_key, "привязка": binding, "разрешение": permit,
    "запись роли": record, "предложение": proposal, "голос": vote, "набор подписей": quorum, "сертификат раунда": round_cert,
    "заголовок блока": header, "тело блока": body, "подтверждение по X": confirm, "ключ корня": pair_key, "корни комитета": roots,
    "доказательство ключа": key_proof, "запись журнала узла": frame, "граница": boundary})


# Хеши и проверки поверх байтов

def ctx(purpose):
    return b"ORVION" + bytes([P[purpose], 1])


def right(pk):
    return H("право", b"\1", pk).hex()


def make_op_id(genesis, i):
    return {"позиция": {"код": 1, "право": i["source"]}, "связь": H("операция", bytes.fromhex(genesis), intent.put(i)).hex()}


def action_bytes(genesis, i):
    return bytes([P["действие"], 1]) + bytes.fromhex(genesis) + intent.put(i)


def request_bytes(genesis, key, x, expiry):
    return bytes([P["обращение"], 1]) + bytes.fromhex(genesis) + request_key.put(key) + op_id.put(x) + pos_num.put(expiry)


def split(n):
    k = 1
    while k * 2 < n:
        k *= 2
    return k


def tree(leaves):
    if not leaves:
        return ZERO
    if len(leaves) == 1:
        return leaves[0]
    k = split(len(leaves))
    return H("узел_записей", tree(leaves[:k]), tree(leaves[k:]))


def siblings(leaves, i):
    """Соседи от корня к листу."""
    if len(leaves) == 1:
        return []
    k = split(len(leaves))
    return [tree(leaves[k:])] + siblings(leaves[:k], i) if i < k else [tree(leaves[:k])] + siblings(leaves[k:], i - k)


def climb(leaf, i, n, near):
    if n == 1:
        need(not near, "лишний сосед")
        return leaf
    need(near, "нет соседа")
    k, first = split(n), bytes.fromhex(near[0])
    if i < k:
        return H("узел_записей", climb(leaf, i, k, near[1:]), first)
    return H("узел_записей", first, climb(leaf, i - k, n - k, near[1:]))


def leaf_of(r):
    return H("лист_записи", record.put(r))


def journal_hash(before, records):
    return H("журнал", bytes.fromhex(before), len(records).to_bytes(4, "big"), tree([leaf_of(r) for r in records])).hex()


def block_id(h):
    return H("блок", header.put(h)).hex()


def bit(path_, d):
    return path_[d // 8] >> 7 - d % 8 & 1


def state_tree(pairs, d=0):
    """pairs: [(путь, хеш значения)] без повторов путей."""
    if not pairs:
        return ZERO
    if len(pairs) == 1:
        return H("лист", *pairs[0])
    return H("узел", *(state_tree([p for p in pairs if bit(p[0], d) == b], d + 1) for b in (0, 1)))


def prove(pairs, want, d=0):
    if len(pairs) <= 1:
        return [], pairs[0] if pairs else None
    mine, near = ([p for p in pairs if (bit(p[0], d) == bit(want, d)) == same] for same in (True, False))
    s, end = prove(mine, want, d + 1)
    return [state_tree(near, d + 1)] + s, end


def pair(key, value):
    return H("ключ", pair_key.put(key)), H("значение", pair_value[key[0]].put(value))


def committee_root(r):
    return H("корень", roots.put(r)).hex()


def quorum_message(q, i=None):
    """Подписанные байты одной подписи набора или сертификата раунда."""
    s = q["подписи"][i] if i is not None else None
    m = {n: q[n] for n in ("алгоритм", "genesis_id", "chain_id", "комитет", "epoch", "rules_v", "h", "r")}
    m["вид"], m["за"] = (s["вид"], s["за"]) if "тип" in q else (q["вид"], q["блок"])
    return vote_bytes.put(m)


def verify_path(src, p):
    """Путь от сертификата до записи X. Подписи проверяют отдельно."""
    h, c = src["заголовок"], src["сертификат"]
    need(c["блок"] == block_id(h), "сертификат другого блока")
    need(all(c[n] == h[n] for n in ("genesis_id", "chain_id", "комитет", "epoch", "rules_v", "h")), "сертификат другого места")
    need(p["место"] < h["записей"], "место записи")
    top = climb(leaf_of(p["запись"]), p["место"], h["записей"], p["соседи"])
    got = H("журнал", bytes.fromhex(p["прежний хеш журнала"]), h["записей"].to_bytes(4, "big"), top).hex()
    need(got == h["хеш журнала"], "путь не сошёлся")


def verify_key(v, root):
    need(committee_root(v["корни"]) == root, "корень другой")
    kind, f = v["ключ"]
    if kind == "сжигание":
        want = v["корни"]["служебное дерево"]
    else:
        at = position.put(f["позиция"]).hex()
        found = [x["корень"] for x in v["корни"]["строки"] if x["начало"] <= at < x["конец"]]
        need(found, "диапазона нет")
        want = found[0]
    way, near = H("ключ", pair_key.put(v["ключ"])), v["соседи"]
    end, x = v["конец"]
    if end == "значение":
        node = H("лист", way, H("значение", pair_value[kind].put(x)))
    elif end == "пусто":
        node = ZERO
    else:
        alien = bytes.fromhex(x["путь"])
        need(alien != way and all(bit(alien, d) == bit(way, d) for d in range(len(near))), "чужой лист")
        node = H("лист", alien, bytes.fromhex(x["хеш значения"]))
    for d in reversed(range(len(near))):
        n = bytes.fromhex(near[d])
        node = H("узел", n, node) if bit(way, d) else H("узел", node, n)
    need(node.hex() == want, "дерево не сошлось")


def frame_hash(before, v):
    d = Frame.data[v["вид"]].put(v["данные"])
    return H("запись", bytes.fromhex(before), pos_num.put(v["номер"]), Frame.kinds.put(v["вид"]), d).hex()


def boundary_hash(v):
    return H("граница", boundary.put({**v, "хеш границы": ZERO.hex()})[:-32]).hex()


# Подписи: openssl, ключи TEST из известных затравок

def openssl(*a, data=None):
    return subprocess.run(["openssl", *a], input=data, capture_output=True)


class Key:
    def __init__(self, folder, name):
        self.f = os.path.join(folder, name + ".pem")
        seed = hashlib.sha256(b"TEST ORVION " + name.encode()).hexdigest()
        openssl("genpkey", "-algorithm", "ML-DSA-65", "-pkeyopt", "hexseed:" + seed, "-out", self.f)
        self.pub = openssl("pkey", "-in", self.f, "-pubout", "-outform", "DER").stdout[-1952:]

    def sign(self, purpose, message):
        with tempfile.NamedTemporaryFile() as m:
            m.write(message); m.flush()
            r = openssl("pkeyutl", "-sign", "-inkey", self.f, "-rawin", "-in", m.name, "-pkeyopt", "hexcontext-string:" + ctx(purpose).hex(), "-pkeyopt", "deterministic:1")
        assert len(r.stdout) == 3309, r.stderr
        return r.stdout.hex()


SPKI = bytes.fromhex("308207b2300b0609608648016503040312038207a100")


def signed_by(pk, purpose, message, s, context=None):
    with tempfile.TemporaryDirectory() as d:
        for n, b in (("k", SPKI + pk), ("m", message), ("s", bytes.fromhex(s))):
            open(os.path.join(d, n), "wb").write(b)
        r = openssl("pkeyutl", "-verify", "-pubin", "-inkey", d + "/k", "-keyform", "DER", "-rawin", "-in", d + "/m", "-sigfile", d + "/s",
                    "-pkeyopt", "hexcontext-string:" + (context or ctx(purpose)).hex())
    return r.returncode == 0


def short(v):
    """Ключ и подпись в полях образца заменены длиной и SHA-256: сами байты есть в hex."""
    if isinstance(v, dict):
        return {k: short(x) for k, x in v.items()}
    if isinstance(v, list):
        return [short(x) for x in v]
    if isinstance(v, str) and len(v) > 200:
        return f"{len(v) // 2} байт, SHA-256 {hashlib.sha256(bytes.fromhex(v)).hexdigest()}"
    return v


def make():
    out, facts = {}, {}
    def add(name, kind, value):
        b = TYPES[kind].put(value)
        assert read(TYPES[kind], b) == value, name
        out[name] = {"вид": kind, "длина": len(b), "поля": short(value), "hex": b.hex()}
        return b
    text = lambda s: hashlib.sha256(b"TEST ORVION " + s.encode()).hexdigest()
    genesis = text("genesis")
    with tempfile.TemporaryDirectory() as d:
        a, b = Key(d, "right A"), Key(d, "right B")
        votes = {c: [Key(d, f"{c} validator {i}") for i in range(4)] for c in ("KA", "KB")}
        A, B = right(a.pub), right(b.pub)
        at = lambda c, e: dict(genesis_id=genesis, chain_id="TESTNET", комитет=c, epoch=e, rules_v=1)
        pos = {"код": 1, "право": A}
        i = dict(chain_id="TESTNET", intent_v=1, kind="TRANSFER", source=A, recipient=B, amount=25, expiry=50, replay_key=text("K1")[:32],
                 fee_limit=0, priority="Standard", mode="MODEL", protection_v=1)
        x = make_op_id(genesis, i)
        rid = lambda s: {"позиция": pos, "случайная часть": text(s)[:32]}
        key = lambda s, m: dict(chain_id="TESTNET", authority=A, method=m, request_id=rid(s))
        R, S = key("R", "подача"), key("S", "статус")
        permit_of = lambda p, m: {"алгоритм": 1, "ключ": a.pub.hex(), "подпись": a.sign(p, m)}
        ask_r = permit_of("обращение", request_bytes(genesis, R, x, 50))
        allow = permit_of("действие", action_bytes(genesis, i))
        bound = dict(op_id=x, намерение=i, rules_v=1, epoch=2, bound_map=5, members=["KA", "KB"], decider="KA", fee=0, fee_base=0)
        rec = lambda o, n, k, **f: dict(store_v=1, owner=o, seq=n, содержание=[k, f])
        add("намерение C1", "намерение", i)
        add("X", "op_id", x)
        add("R", "request_id", R["request_id"])
        add("ключ подачи R", "ключ запроса", R)
        add("привязка X", "привязка", bound)
        add("разрешение клиента", "разрешение", allow)

        def certify(c, h, r=0, kind="голос", who=(0, 1, 3)):
            q = dict(версия=1, вид=kind, алгоритм=1, **{n: h[n] for n in ("genesis_id", "chain_id", "комитет", "epoch", "rules_v", "h")}, r=r, блок=block_id(h), подписи=[])
            m = quorum_message(q)
            q["подписи"] = [{"номер": n, "подпись": votes[c][n].sign(kind, m)} for n in who]
            return q

        def service(burned):
            return state_tree([pair(["сжигание", {}], burned)]).hex()

        def money(p, free, reserved=0, spent=()):
            names = dict(free=free, reserved=reserved, order_reserved=0, pledged=0, accrued_fee=0)
            return [pair(["остаток", {"позиция": p, "имя": n}], v) for n, v in names.items()] + [pair(["израсходован", {"позиция": p, "replay_key": k}], v) for k, v in spent]

        # Карта одна: KA ведёт позиции до middle, KB — остальные.
        middle = "0150" + "00" * 31
        assert A < middle[2:] < B
        side_of = lambda start, end: lambda pairs: dict(строки=[dict(начало=start, конец=end, корень=state_tree(pairs).hex())], **{"служебное дерево": service(0)})
        in_ka, in_kb = side_of("00" * 33, middle), side_of(middle, "ff" * 33)
        pos_b = {"код": 1, "право": B}
        blocks = {}

        def solve(c, e, h, prev, before, time, state, sources, inputs, records):
            bd = dict(версия=1, источники=sources, входы=inputs, записи=records)
            hd = dict(версия=1, **at(c, e), h=h, прежний=prev, время=time, корень=committee_root(state), **{"хеш журнала": journal_hash(before, records), "записей": len(records), "хеш тела": H("тело", body.put(bd)).hex()})
            blocks[c, h] = dict(заголовок=hd, тело=bd, до=before, корни=state, сертификат=certify(c, hd))
            return block_id(hd)

        def evidence(c, h, n):
            k = blocks[c, h]
            leaves = [leaf_of(r) for r in k["тело"]["записи"]]
            return dict(заголовок=k["заголовок"], сертификат=k["сертификат"]), {"прежний хеш журнала": k["до"], "место": n, "соседи": [s.hex() for s in siblings(leaves, n)], "запись": k["тело"]["записи"][n]}

        own = lambda n: ["своя", {"seq": n}]
        t0 = 1_798_329_600_000
        ka40 = solve("KA", 2, 40, text("KA block 39"), text("KA journal 39"), t0, in_ka(money(pos, 75, 25)), [],
                     [["подача", dict(запрос=R, намерение=i, разрешение=allow, обращение=ask_r)]],
                     [rec("KA", 101, "HEIGHT", прежняя=39, новая=40, epoch=2), rec("KA", 102, "BIND", запрос=R, привязка=bound),
                      rec("KA", 103, "PREPARE", сторона="отправитель", привязка=bound, сумма=25),
                      rec("KA", 104, "EVIDENCE", op_id=x, сторона="отправитель", verdict="PREPARED", основание=own(103), height=40)])
        s1, p1 = evidence("KA", 40, 1)
        kb7 = solve("KB", 2, 7, text("KB block 6"), text("KB journal 6"), t0 + 700, in_kb(money(pos_b, 7)), [s1], [["подтверждение", dict(источник=0, путь=p1)]],
                    [rec("KB", 21, "HEIGHT", прежняя=6, новая=7, epoch=2), rec("KB", 22, "PREPARE", сторона="получатель", привязка=bound, сумма=25)])
        s2, p2 = evidence("KB", 7, 1)
        done = in_ka(money(pos, 75, 0, [(i["replay_key"], x)]))
        ka41 = solve("KA", 2, 41, ka40, blocks["KA", 40]["заголовок"]["хеш журнала"], t0 + 1500, done, [s2], [["подтверждение", dict(источник=0, путь=p2)]],
                     [rec("KA", 105, "HEIGHT", прежняя=40, новая=41, epoch=2),
                      rec("KA", 106, "EVIDENCE", op_id=x, сторона="получатель", verdict="PREPARED", основание=["чужая", {"комитет": "KB", "блок": kb7, "место": 1}], height=41),
                      rec("KA", 107, "RESULT", op_id=x, основание="набор полон", height=41),
                      rec("KA", 108, "APPLY", op_id=x, сторона="отправитель", итог=own(107), проводка=["списание", dict(released=25, accrued=0, burned=0)])])
        s3, p3 = evidence("KA", 41, 2)
        solve("KB", 2, 8, kb7, blocks["KB", 7]["заголовок"]["хеш журнала"], t0 + 2200, in_kb(money(pos_b, 32)), [s3], [["подтверждение", dict(источник=0, путь=p3)]],
              [rec("KB", 23, "HEIGHT", прежняя=7, новая=8, epoch=2),
               rec("KB", 24, "APPLY", op_id=x, сторона="получатель", итог=["чужая", {"комитет": "KA", "блок": ka41, "место": 2}], проводка=["зачисление", {"amount": 25}])])
        for (c, h), k in blocks.items():
            for r in k["тело"]["записи"]:
                add(f"запись {c} {r['seq']} {r['содержание'][0]}", "запись роли", r)
        add("запись LINK", "запись роли", rec("KA", 111, "LINK", запрос=key("R2", "подача"), op_id=x, намерение=i))
        late = {**i, "expiry": 41}
        add("запись DENY", "запись роли", rec("KA", 112, "DENY", запрос=key("R3", "подача"), op_id=make_op_id(genesis, late), намерение=late, height=42, fee=0, ответ="EXPIRED"))
        add("запись READ", "запись роли", rec("KA", 110, "READ", запрос=S, op_id=x, expiry=50, position=109, height=42, ответ="COMMIT"))
        add("запись REFUSE", "запись роли", rec("KB", 25, "REFUSE", сторона="получатель", привязка=bound, причина="LIMIT",
            остатки=dict(free=MAX, reserved=0, order_reserved=0, pledged=0, accrued_fee=0, pending_credit=0)))
        for n, (o, s, p) in enumerate((("KA", "отправитель", ["возврат", {"amount": 25}]), ("KB", "получатель", ["отмена", {"amount": 25}]), ("KB", "получатель", ["нет", {}]))):
            add(f"запись APPLY, {p[0]}", "запись роли", rec(o, 200 + n, "APPLY", op_id=x, сторона=s, итог=own(150) if o == "KA" else ["чужая", {"комитет": "KA", "блок": ka41, "место": 2}], проводка=p))
        add("вход «статус» в теле", "тело блока", dict(версия=1, источники=[], входы=[["статус", dict(запрос=S, op_id=x, expiry=50, обращение=permit_of("обращение", request_bytes(genesis, S, x, 50)))]],
            записи=[rec("KA", 109, "HEIGHT", прежняя=41, новая=42, epoch=2), rec("KA", 110, "READ", запрос=S, op_id=x, expiry=50, position=109, height=42, ответ="COMMIT")]))
        for (c, h), k in blocks.items():
            add(f"заголовок {c} {h}", "заголовок блока", k["заголовок"])
            add(f"тело {c} {h}", "тело блока", k["тело"])
        head = blocks["KA", 41]["заголовок"]
        spot = lambda k, r: dict(вид=k, алгоритм=1, **at("KA", 2), h=41, r=r)
        m = {**spot("предложение", 1), "блок": ka41, "vr": 0}
        add("предложение, vr = 0", "предложение", dict(сообщение=m, номер=1, подпись=votes["KA"][1].sign("предложение", proposal_bytes.put(m))))
        m = {**spot("предложение", 0), "блок": ka41, "vr": None}
        add("предложение, vr нет", "предложение", dict(сообщение=m, номер=0, подпись=votes["KA"][0].sign("предложение", proposal_bytes.put(m))))
        for k in ("предголос", "голос"):
            for t, w in ((ka41, "за блок"), (None, "пусто")):
                m = {**spot(k, 0), "за": t}
                add(f"{k} {w}", "голос", dict(сообщение=m, номер=2, подпись=votes["KA"][2].sign(k, vote_bytes.put(m))))
        add("кворум предголосов KA 41", "набор подписей", certify("KA", head, kind="предголос"))
        add("сертификат высоты KA 41", "набор подписей", blocks["KA", 41]["сертификат"])
        for t, r, who in (("пропуск", 5, ((1, "предголос", None), (2, "голос", None))), ("голоса", 0, ((0, "голос", None), (1, "голос", ka41), (3, "голос", None)))):
            q = dict(версия=1, тип=t, алгоритм=1, **at("KA", 2), h=41, r=r, подписи=[{"номер": n, "вид": k, "за": z, "подпись": "00"} for n, k, z in who])
            for j, s in enumerate(q["подписи"]):
                s["подпись"] = votes["KA"][s["номер"]].sign(s["вид"], quorum_message(q, j))
            add(f"сертификат раунда, {t}", "сертификат раунда", q)
        s3, p3 = evidence("KA", 41, 2)
        add("подтверждение COMMIT по X", "подтверждение по X", dict(версия=1, источник=s3, путь=p3))
        spent = [(i["replay_key"], x)]
        gone = lambda k: ["израсходован", {"позиция": pos, "replay_key": k}]
        empty = next(k for k in (text(f"K{n}")[:32] for n in range(3, 99)) if prove(money(pos, 75, 0, spent), H("ключ", pair_key.put(gone(k))))[1] is None)
        pairs = money(pos, 75, 0, spent)
        for n, k, v in (("остаток free", ["остаток", {"позиция": pos, "имя": "free"}], 75), ("сжигание", ["сжигание", {}], 0),
                        ("израсходован K1", ["израсходован", {"позиция": pos, "replay_key": i["replay_key"]}], x), ("нет K2, чужой лист", gone(text("K2")[:32]), None), ("нет ключа, пусто", gone(empty), None)):
            add(f"ключ корня: {n}", "ключ корня", k)
            way = H("ключ", pair_key.put(k))
            near, end = prove([pair(k, 0)] if k[0] == "сжигание" else pairs, way)
            e = ["значение", v] if v is not None else ["пусто", {}] if end is None else ["чужой лист", {"путь": end[0].hex(), "хеш значения": end[1].hex()}]
            add(f"доказательство: {n}", "доказательство ключа", dict(версия=1, ключ=k, корни=done, соседи=[s.hex() for s in near], конец=e))
        add("корни KA 41", "корни комитета", done)
        number = text("journal number")
        k = blocks["KB", 8]
        f1 = dict(номер=1, вид="блок", данные=dict(блок=dict(заголовок=k["заголовок"], тело=k["тело"]), сертификат=k["сертификат"]))
        f1["хеш"] = frame_hash(number, f1)
        f2 = dict(номер=2, вид="снимок", данные={"версия": 1, "h": 8, "хеш снимка": text("snapshot"), "корень": k["заголовок"]["корень"]})
        f2["хеш"] = frame_hash(f1["хеш"], f2)
        add("запись журнала: блок", "запись журнала узла", f1)
        add("запись журнала: снимок", "запись журнала узла", f2)
        size = out["запись журнала: блок"]["длина"]
        g = {"версия": 1, "номер журнала": number, "группа": 2, "последняя запись": 2, "хеш последней записи": f2["хеш"], "файл конца": 1,
             "место конца": -(-size // 4096) * 4096 + out["запись журнала: снимок"]["длина"], "первый нужный файл": 1, "хеш перед ним": number}
        g["хеш границы"] = boundary_hash({**g, "хеш границы": ""})
        add("граница", "граница", g)
        facts = {"genesis ID": genesis, "номер журнала": number, "ключ права A": a.pub.hex(), "право A": A, "ключ права B": b.pub.hex(), "право B": B,
                 "корень KA 41": committee_root(done), "ID блока KA 41": ka41, "валидаторы": {c: [v.pub.hex() for v in ks] for c, ks in votes.items()}}
    note = "Испытательные образцы, TEST. Ключи получены из открытых затравок и не дают прав ни в одной сети. Описание: docs/d2/format.md."
    with open(SAMPLES, "w") as f:
        line = lambda v: json.dumps(v, ensure_ascii=False)
        f.write('{"о файле": ' + line(note) + ',\n"общее": ' + line(facts) + ',\n"образцы": {\n')
        f.write(",\n".join(line(n) + ": " + line(v) for n, v in out.items()) + "\n}}\n")
    print("образцов", len(out), "байт", sum(v["длина"] for v in out.values()))


def walk(v, kind):
    """Все подписанные места внутри значения: назначение, ключ, сообщение, подпись."""
    if isinstance(v, dict):
        if {"вид", "блок", "подписи"} <= set(v) or {"тип", "подписи"} <= set(v):
            for i, s in enumerate(v["подписи"]):
                yield s.get("вид") or v["вид"], (v["комитет"], s["номер"]), quorum_message(v, i), s["подпись"]
        if "сообщение" in v:
            m = v["сообщение"]
            yield m["вид"], (m["комитет"], v["номер"]), (proposal_bytes if "vr" in m else vote_bytes).put(m), v["подпись"]
        for x in v.values():
            yield from walk(x, kind)
    elif isinstance(v, list):
        if v[:1] == ["подача"]:
            f, x = v[1], make_op_id(GENESIS, v[1]["намерение"])
            yield "действие", f["разрешение"]["ключ"], action_bytes(GENESIS, f["намерение"]), f["разрешение"]["подпись"]
            yield "обращение", f["обращение"]["ключ"], request_bytes(GENESIS, f["запрос"], x, f["намерение"]["expiry"]), f["обращение"]["подпись"]
        if v[:1] == ["статус"]:
            f = v[1]
            yield "обращение", f["обращение"]["ключ"], request_bytes(GENESIS, f["запрос"], f["op_id"], f["expiry"]), f["обращение"]["подпись"]
        for x in v:
            yield from walk(x, kind)


def refused(f, *a, why=None):
    try:
        f(*a)
    except Refuse as e:
        return why is None or str(e) == why
    return False


def check():
    global GENESIS
    j = json.load(open(SAMPLES))
    facts, count = j["общее"], dict.fromkeys(("обрыв", "лишний байт", "порча байта", "принята порча", "пределы чисел", "коды", "длины списков", "подписи", "порча подписанного", "порча пути"), 0)
    GENESIS, values = facts["genesis ID"], {}
    places = []
    def spy(cls):
        old = cls.get
        def get(self, s):
            places.append((s.base + s.i, self)); return old(self, s)
        cls.get = get
    for c in (U, Code, List):
        spy(c)
    for name, v in j["образцы"].items():
        t, b = TYPES[v["вид"]], bytes.fromhex(v["hex"])
        places.clear()
        values[name] = got = read(t, b)
        marks = list(places)
        assert short(got) == v["поля"] and t.put(got) == b and len(b) == v["длина"], name
        assert refused(read, t, b + b"\0"), name
        count["лишний байт"] += 1
        for n in range(len(b)) if len(b) < 1000 else sorted({x for m in marks for x in (m[0], m[0] + 1) if x < len(b)} | {len(b) - 1}):
            assert refused(read, t, b[:n]), (name, n)
            count["обрыв"] += 1
        for n in range(len(b)):
            bad = b[:n] + bytes([b[n] ^ 1]) + b[n + 1:]
            try:
                assert t.put(read(t, bad)) == bad, (name, n, "второй вид")
                count["принята порча"] += 1
            except Refuse:
                pass
            count["порча байта"] += 1
        for at, f in marks:
            if isinstance(f, U):
                put = lambda x: b[:at] + x.to_bytes(f.n, "big") + b[at + f.n:]
                for x in {f.low, f.high}:
                    assert not refused(read, t, put(x), why="предел числа"), (name, at, x)
                    count["пределы чисел"] += 1
                for x in {f.low - 1, f.high + 1, (1 << 8 * f.n) - 1}:
                    if 0 <= x < 1 << 8 * f.n and not f.low <= x <= f.high:
                        assert refused(read, t, put(x), why="предел числа"), (name, at, x)
                        count["пределы чисел"] += 1
            elif isinstance(f, Code):
                for x in range(256):
                    if x not in f.by:
                        assert refused(read, t, b[:at] + bytes([x]) + b[at + 1:], why="код"), (name, at, x)
                        count["коды"] += 1
            else:
                for x in (f.high + 1, 2 ** 32 - 1):
                    assert refused(read, t, b[:at] + x.to_bytes(4, "big") + b[at + 4:], why="предел списка"), (name, at)
                    count["длины списков"] += 1
    A, i = facts["право A"], values["намерение C1"]
    assert right(bytes.fromhex(facts["ключ права A"])) == A == i["source"] and right(bytes.fromhex(facts["ключ права B"])) == i["recipient"]
    assert make_op_id(GENESIS, i) == values["X"] and values["R"]["позиция"]["право"] == A
    seen = set()
    for name, v in values.items():
        for purpose, who, m, s in walk(v, None):
            pk = bytes.fromhex(facts["валидаторы"][who[0]][who[1]] if isinstance(who, tuple) else who)
            if (m, s) in seen:
                continue
            seen.add((m, s))
            assert m[0] == P[purpose] and signed_by(pk, purpose, m, s), (name, purpose)
            count["подписи"] += 1
            other = "голос" if purpose != "голос" else "предголос"
            assert not signed_by(pk, purpose, m, s, ctx(other)) and not signed_by(pk, purpose, m, s, ctx(purpose)[:-1] + b"\2")
            for n in (0, 1, 2, 33):                              # назначение, алгоритм, края genesis ID
                assert not signed_by(pk, purpose, m[:n] + bytes([m[n] ^ 1]) + m[n + 1:], s)
                count["порча подписанного"] += 1
    p = values["разрешение клиента"]
    m = action_bytes(GENESIS, i)
    assert right(bytes.fromhex(p["ключ"])) == A and signed_by(bytes.fromhex(p["ключ"]), "действие", m, p["подпись"])
    assert right(bytes.fromhex(facts["ключ права B"])) != A      # чужой ключ: хеш не равен source
    for (c, h) in (("KA", 40), ("KB", 7), ("KA", 41), ("KB", 8)):
        hd, bd = values[f"заголовок {c} {h}"], values[f"тело {c} {h}"]
        assert H("тело", body.put(bd)).hex() == hd["хеш тела"] and len(bd["записи"]) == hd["записей"]
        for x in bd["входы"]:
            if x[0] == "подтверждение":
                verify_path(bd["источники"][x[1]["источник"]], x[1]["путь"])
    c = values["подтверждение COMMIT по X"]
    verify_path(c["источник"], c["путь"])
    r = record.put(c["путь"]["запись"])
    for n in range(len(r)):
        try:
            bad = read(record, r[:n] + bytes([r[n] ^ 1]) + r[n + 1:])
        except Refuse:
            bad = None
        assert bad is None or refused(verify_path, c["источник"], {**c["путь"], "запись": bad}), n
        count["порча пути"] += 1
    root = facts["корень KA 41"]
    assert values["заголовок KA 41"]["корень"] == root == committee_root(values["корни KA 41"])
    for name, v in values.items():
        if name.startswith("доказательство"):
            verify_key(v, root)
            for n in range(len(v["соседи"])):
                assert refused(verify_key, {**v, "соседи": v["соседи"][:n] + v["соседи"][n + 1:]}, root)
    f1, f2, g = values["запись журнала: блок"], values["запись журнала: снимок"], values["граница"]
    assert g["хеш перед ним"] == g["номер журнала"]            # первый нужный файл — самый первый
    assert frame_hash(g["номер журнала"], f1) == f1["хеш"] and frame_hash(f1["хеш"], f2) == f2["хеш"] == g["хеш последней записи"]
    assert boundary_hash(g) == g["хеш границы"]
    # Большие пределы: 100 подписей, блок в 983 040 байт, запись журнала узла
    q = values["сертификат высоты KA 41"]
    many = lambda n: {**q, "подписи": [{"номер": k, "подпись": q["подписи"][0]["подпись"]} for k in range(n)]}
    assert read(quorum, quorum.put(many(100))) == many(100)
    raw = quorum.put(many(100)) + index.put(99) + bytes(3309)
    at = len(raw) - 101 * 3311 - 4
    assert refused(read, quorum, raw[:at] + (101).to_bytes(4, "big") + raw[at + 4:], why="предел списка")
    tick = values["запись KA 105 HEIGHT"]
    def big(size):
        v = {"заголовок": values["заголовок KA 41"], "тело": {"версия": 1, "источники": [], "входы": [], "записи": []}}
        left = size - 203 - 14
        while left:
            n = 38 if left >= 38 + 69 or left == 38 else min(left - 38, 68) if left > 68 else left
            v["тело"]["записи"].append({**tick, "owner": "K" * (n - 36)})
            left -= n
        return v
    fit, over = big(BLOCK_MAX), big(BLOCK_MAX + 1)
    b = block.put(fit)
    assert len(b) == BLOCK_MAX and read(block, b) == fit
    assert refused(read, block, block.fields.put(over), why="предел блока")
    assert refused(read, frame, (2_097_153).to_bytes(4, "big") + bytes(64), why="предел записи")
    part = lambda n: n.to_bytes(4, "big") + b"\1" * (n + 41)
    for n in range(4096):                                       # любой остаток блока после первой записи
        for g in ([[part(n + 1)], [part(70_000)]], [[part(n + 1), part(5)], [part(9)]]):
            assert unlay(*lay(g)) == [x for y in g for x in y], n
    print("образцов", len(values)); print(*(f"{k}: {v}" for k, v in count.items()), sep="\n"); print("все проверки прошли")


if __name__ == "__main__":
    {"make": make, "check": check}[sys.argv[1]]()
