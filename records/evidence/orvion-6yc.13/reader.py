"""Вторая программа чтения и записи байтов вызова (docs/d2/format-call.md).

Кодек написан по тексту описания и формата ядра до того, как открыты образцы этой задачи,
и без author.py; правки новой редакции взяты тоже из описания. Из второго читателя ядра (orvion-x09.5/reader.py) взяты типы, которых
редакция не меняет, и перевод значения в вид образца.

Запуск: python3 -B records/evidence/orvion-6yc.13/reader.py docs/d2
Код выхода 1 при любом расхождении или если пар «правка, ответ» нет.
"""
import importlib.util, json, os, sys

_spec = importlib.util.spec_from_file_location(
    "core_reader", os.path.join(os.path.dirname(os.path.abspath(__file__)), "../orvion-x09.5/reader.py"))
R = importlib.util.module_from_spec(_spec); _spec.loader.exec_module(R)


class No(Exception):
    """Отказ чтения; args[0] - вид отказа из format.md#refusals."""


def need(ok, kind):
    if not ok: raise No(kind)


# ---- тип - пара (read(buf, pos) -> (value, pos), write(value) -> bytes), как у читателя ядра
def take(b, p, n):
    need(p + n <= len(b), "обрыв")
    return bytes(b[p:p + n]), p + n


def U(w, lo=0, hi=None, kind="предел"):
    hi = (1 << 8 * w) - 1 if hi is None else hi
    def r(b, p):
        s, p = take(b, p, w)
        v = int.from_bytes(s, "big")
        need(lo <= v <= hi, kind)
        return v, p
    return r, lambda v: v.to_bytes(w, "big")


def B(n):
    return (lambda b, p: take(b, p, n)), bytes


def CODE(*allowed):
    def r(b, p):
        v, p = U(1)[0](b, p)
        need(v in allowed, "код")
        return v, p
    return r, lambda v: bytes([v])


def LABEL_(longest=32):
    def r(b, p):
        n, p = U(1, 1, longest, "метка")[0](b, p)
        s, p = take(b, p, n)
        need(R.LABEL_RE.match(s), "метка")
        return s.decode(), p
    return r, lambda v: bytes([len(v)]) + v.encode()


def STRING(lo, hi):
    def r(b, p):
        n, p = U(4, lo, hi)[0](b, p)
        return take(b, p, n)
    return r, lambda v: len(v).to_bytes(4, "big") + v


def OPT(t):
    def r(b, p):
        f, p = CODE(0, 1)[0](b, p)
        return t[0](b, p) if f else (None, p)
    return r, lambda v: b"\0" if v is None else b"\1" + t[1](v)


def LIST(t, lo, hi, order=None):
    """order - ключ, который обязан строго расти; проверяется после всех элементов."""
    def r(b, p):
        n, p = U(4, lo, hi)[0](b, p)
        out = []
        for _ in range(n):
            v, p = t[0](b, p); out.append(v)
        if order:
            keys = [order(x) for x in out]
            need(all(a < c for a, c in zip(keys, keys[1:])), "порядок")
        return out, p
    return r, lambda v: len(v).to_bytes(4, "big") + b"".join(map(t[1], v))


def REC(*fields, check=None):
    """Поле - (имя, тип) или функция от прочитанного, которая даёт список таких пар."""
    def each(o):
        for f in fields:
            if callable(f): yield from f(o)
            else: yield f
    def r(b, p):
        o = {}
        for n, t in each(o): o[n], p = t[0](b, p)
        if check: check(o)
        return o, p
    return r, lambda v: b"".join(t[1](v[n]) for n, t in each(v))


def VAR(cases):
    by = {n: (c, t) for c, (n, t) in cases.items()}
    def r(b, p):
        c, p = U(1)[0](b, p)
        need(c in cases, "код")
        n, t = cases[c]
        v, p = t[0](b, p)
        return [n, v], p
    return r, lambda v: bytes([by[v[0]][0]]) + by[v[0]][1][1](v[1])


def dec(t, b):
    v, p = t[0](b, 0)
    need(p == len(b), "лишнее")
    return v


def enc(t, v):
    """Неверное значение собрать нельзя: запись читается обратно в то же значение."""
    b = t[1](v)
    if dec(t, b) != v: raise No("значение")
    return b


# ---- значения
NUM = 999_999_999_999
GAS = 2_000_000
EMPTY = REC()
H32, B16 = B(32), B(16)
U64, U64P = U(8, 0, NUM), U(8, 1, NUM)
VER = U(2, 1, 1, "версия")
ALG = CODE(1)
LABEL = LABEL_()
SECTION_NAME = LABEL_(16)
KEY_NAME = STRING(1, 128)
KEY_VALUE = STRING(0, 16384)


def _section16(b, p):
    """Имя раздела без байта длины, дальше нули до 16. В виде образца это само имя."""
    s, p = take(b, p, 16)
    name = s.rstrip(b"\0")
    need(R.LABEL_RE.match(name), "метка")
    return name.decode(), p


POSITION = REC(("код", CODE(1)), ("право", H32))
SECTION = REC(("код", CODE(3)), ("контракт", B16), ("раздел", (_section16, lambda v: v.encode().ljust(16, b"\0"))))

CALL_FIELDS = REC(
    ("контракт", B16), ("раздел", SECTION_NAME), ("функция", LABEL), ("program_v", H32),
    ("abi_v", U(2, 1)), ("meter_v", U(2, 1)), ("vm_v", U(2, 1)), ("вход", STRING(0, 16384)),
    ("доказательство", OPT(STRING(1, 65536))),
    ("чтение", LIST(KEY_NAME, 0, 64, order=lambda x: x)), ("запись", LIST(KEY_NAME, 0, 64, order=lambda x: x)),
    ("предел", U(8, 1, GAS)),
    check=lambda o: (need(len(o["чтение"]) + len(o["запись"]) <= 64, "предел"),
                     need(not set(o["чтение"]) & set(o["запись"]), "порядок")))

INTENT = REC(
    ("chain_id", LABEL), ("intent_v", VER), ("kind", CODE(1, 2)), ("source", H32),
    lambda o: [("recipient", H32), ("amount", U64P)] if o["kind"] == 1 else [("вызов", CALL_FIELDS)],
    ("expiry", U64P), ("replay_key", B16), ("fee_limit", U64), ("priority", CODE(1, 2, 3)), ("mode", CODE(1)),
    ("protection_v", VER))

OPID = REC(("позиция", POSITION), ("связь", H32))
REQID = REC(("позиция", POSITION), ("случайная часть", B16))
REQKEY = REC(("chain_id", LABEL), ("authority", H32), ("method", CODE(1, 2)), ("request_id", REQID))
PERMIT = REC(("алгоритм", ALG), ("ключ", B(1952)), ("подпись", B(3309)))


def _distinct(o):
    need(len(set(o["members"])) == len(o["members"]), "порядок")


BINDING = REC(("op_id", OPID), ("намерение", INTENT), ("rules_v", VER), ("epoch", U64), ("bound_map", U64),
              ("members", LIST(LABEL, 1, 2)), ("decider", LABEL), ("fee", U64), ("fee_base", U64), check=_distinct)

# ---- записи роли
SIDE = CODE(1, 2)
REF = VAR({1: ("своя", REC(("seq", U64P))),
           2: ("чужая", REC(("комитет", LABEL), ("блок", H32), ("место", U(4, 0, 65534))))})
BAL = REC(*[(n, U64) for n in ("free", "reserved", "order_reserved", "pledged", "accrued_fee", "pending_credit")])
AMT = REC(("amount", U64P))
POSTING = VAR({1: ("списание", REC(("released", U64), ("accrued", U64), ("burned", U64))),
               2: ("зачисление", AMT), 3: ("возврат", AMT), 4: ("отмена", AMT), 5: ("нет", EMPTY)})


def _is_call(o):
    return o["привязка"]["намерение"]["kind"] == 2


def _payer_side(o):
    need(not _is_call(o) or o["сторона"] == 1, "связь")


TOUCHED = REC(("имя", KEY_NAME),
              ("что", VAR({1: ("прочитан", EMPTY), 2: ("записан", REC(("значение", KEY_VALUE))), 3: ("удалён", EMPTY)})))


def _call_checks(o):
    need(_is_call(o), "связь")
    size = 0
    for k in o["ключи"]:
        what, f = k["что"]
        if what != "прочитан": size += len(k["имя"]) + len(f.get("значение", b""))
    need(size <= 65536, "предел")
    need(sum(map(len, o["события"])) <= 4096, "предел")
    call = o["привязка"]["намерение"]["вызов"]
    for k in o["ключи"]:
        allowed = call["запись"] if k["что"][0] != "прочитан" else call["чтение"] + call["запись"]
        need(k["имя"] in allowed, "связь")
    need(o["расход"] <= call["предел"], "связь")


def _refuse_checks(o):
    need(o["код"] == 0 or o["причина"] == 9, "связь")
    need((o["расход"] == 0) == (o["причина"] in (2, 6)), "связь")


CONTENT = VAR({
    1: ("BIND", REC(("запрос", REQKEY), ("привязка", BINDING))),
    2: ("LINK", REC(("запрос", REQKEY), ("op_id", OPID), ("намерение", INTENT))),
    3: ("DENY", REC(("запрос", REQKEY), ("op_id", OPID), ("намерение", INTENT), ("height", U64P), ("fee", U64),
                    ("ответ", CODE(1, 2)))),
    4: ("READ", REC(("запрос", REQKEY), ("op_id", OPID), ("expiry", U64P), ("position", U64), ("height", U64P),
                    ("ответ", CODE(1, 2, 3, 4)))),
    5: ("PREPARE", REC(("сторона", SIDE), ("привязка", BINDING),
                       lambda o: [("сумма", U64 if _is_call(o) else U64P)], check=_payer_side)),
    6: ("REFUSE", REC(("сторона", SIDE), ("привязка", BINDING), ("причина", CODE(1, 2, 3, 4, 5)), ("остатки", BAL),
                      check=_payer_side)),
    7: ("EVIDENCE", REC(("op_id", OPID), ("сторона", SIDE), ("verdict", CODE(*range(11))), ("основание", REF),
                        ("height", U64P))),
    8: ("HEIGHT", REC(("прежняя", U64), ("новая", U64P), ("epoch", U64))),
    9: ("RESULT", REC(("op_id", OPID), ("основание", CODE(1, 2, 3, 4)), ("height", U64P))),
    10: ("APPLY", REC(("op_id", OPID), ("сторона", SIDE), ("итог", REF), ("проводка", POSTING))),
    31: ("CONTRACT", REC(("контракт", B16), ("program_v", H32), ("abi", H32), ("изменяет", OPT(H32)))),
    32: ("PARTITION", REC(("позиция", SECTION), ("program_v", H32), ("abi", H32), ("h", U64P), ("основание", REF))),
    33: ("CALL", REC(("привязка", BINDING), ("расход", U(8, 1, GAS)), ("ключи", LIST(TOUCHED, 0, 64, order=lambda k: k["имя"])),
                     ("события", LIST(STRING(0, 4096), 0, 4096)), ("результат", OPT(STRING(0, 4096))),
                     check=_call_checks)),
    34: ("CALL_REFUSE", REC(("op_id", OPID), ("причина", CODE(2, 6, 7, 8, 9, 10)), ("код", U(2)),
                            ("расход", U(8, 0, GAS)), check=_refuse_checks)),
})
RECORD = REC(("store_v", VER), ("owner", LABEL), ("seq", U64P), ("содержание", CONTENT))

PATH = REC(("прежний хеш журнала", H32), ("место", U(4, 0, 65534)), ("соседи", LIST(H32, 0, 16)), ("запись", RECORD))
SOURCE_PLACE = U(4, 0, 65534)
INPUT = VAR({1: ("подача", REC(("запрос", REQKEY), ("намерение", INTENT), ("разрешение", PERMIT), ("обращение", PERMIT))),
             2: ("статус", REC(("запрос", REQKEY), ("op_id", OPID), ("expiry", U64P), ("обращение", PERMIT))),
             3: ("подтверждение", REC(("источник", SOURCE_PLACE), ("путь", PATH))),
             20: ("версия раздела", REC(("позиция", SECTION), ("источник", SOURCE_PLACE), ("путь", PATH)))})

# ---- ABI
SIZE = U(2, 1, 16384)
TYPE = VAR({1: ("u8", EMPTY), 2: ("u16", EMPTY), 3: ("u32", EMPTY), 4: ("u64", EMPTY),
            5: ("байты", REC(("n", SIZE))), 6: ("строка", REC(("предел", SIZE)))})
TYPES_32 = LIST(TYPE, 0, 32)
FUNCTION = REC(("имя", LABEL), ("режим", CODE(1, 2)), ("вход", TYPES_32), ("результат", TYPES_32),
               ("события", LIST(TYPES_32, 0, 16)), ("ошибки", LIST(U(2, 1), 0, 64, order=lambda x: x)))
ABI = REC(("abi_v", VER), ("функции", LIST(FUNCTION, 1, 64, order=lambda f: LABEL[1](f["имя"]))))

# ---- ключи корня и их значения
ROOTKEY = VAR({1: ("остаток", REC(("позиция", POSITION), ("имя", CODE(1, 2, 3, 4, 5)))),
               2: ("сжигание", EMPTY),
               3: ("израсходован", REC(("позиция", POSITION), ("replay_key", B16))),
               4: ("контракт", REC(("позиция", SECTION), ("имя", KEY_NAME))),
               5: ("версия раздела", REC(("позиция", SECTION))),
               20: ("версия контракта", REC(("контракт", B16)))})
SECTION_VALUE = REC(("program_v", H32), ("abi", H32), ("h", U64P))
CONTRACT_VALUE = REC(("program_v", H32), ("abi", H32), ("изменяет", OPT(H32)), ("h", U64P))
ROOT_VALUE = {"израсходован": OPID, "контракт": KEY_VALUE, "версия раздела": SECTION_VALUE,
              "версия контракта": CONTRACT_VALUE}

# ---- прежние типы ядра поверх новых: тело блока, подтверждение, блок, доказательство ключа
BODY = REC(("версия", VER), ("источники", LIST(R.SOURCE, 0, 65535)), ("входы", LIST(INPUT, 0, 65535)),
           ("записи", LIST(RECORD, 1, 65535)))
CONFIRM = REC(("версия", VER), ("источник", R.SOURCE), ("путь", PATH))
R.BLOCKDATA = R.REC(("блок", R.REC(("заголовок", R.HEADER), ("тело", BODY))), ("сертификат", R.CERT))
R.ROOTKEY = ROOTKEY
R._end = lambda key: R.VAR({1: ("значение", ROOT_VALUE.get(key[0], R.MONEY)), 2: ("пусто", R.EMPTY),
                            3: ("чужой лист", R.REC(("путь", R.H32), ("хеш значения", R.H32)))})
CORE_TYPES = dict(R.TYPES, **{"намерение": INTENT, "op_id": OPID, "request_id": REQID, "ключ запроса": REQKEY,
                              "привязка": BINDING, "разрешение": PERMIT, "запись роли": RECORD, "тело блока": BODY,
                              "подтверждение по X": CONFIRM, "ключ корня": ROOTKEY})
CALL_TYPES = {"намерение": INTENT, "позиция раздела": SECTION, "ABI": ABI, "ключ корня": ROOTKEY,
              "значение ключа контракта": KEY_VALUE, "значение версии раздела": SECTION_VALUE,
              "значение версии контракта": CONTRACT_VALUE, "запись роли": RECORD, "вход": INPUT}

# имена кодов для вида образца
_REASONS = ["REPLAY", "CONFLICT", "INSUFFICIENT", "RECIPIENT", "LIMIT",
            "VERSION", "ACCESS", "RESOURCE", "PROGRAM", "PROOF_INVALID"]
R.NAMES.update({"kind": {1: "TRANSFER", 2: "CALL"}, "причина": dict(enumerate(_REASONS, 1)),
                "verdict": dict(enumerate(["PREPARED"] + _REASONS)), "режим": {1: "public", 2: "private"}})


# ---- прогон по сохранённым файлам
def load(directory, name):
    with open(os.path.join(directory, name), encoding="utf-8") as fh: return json.load(fh)


def check_sample(t, s):
    """Список расхождений образца: вид, длина, обратная запись."""
    raw = bytes.fromhex(s["hex"])
    try:
        view = R.fields(t, raw)[0]
        bad = [] if view == s["поля"] else ["поля"]
        if len(raw) != s["длина"]: bad.append("длина")
        if enc(t, dec(t, raw)) != raw: bad.append("запись")
        return bad
    except (No, R.Refuse) as e:
        return [f"отказ {e.args[0]}"]


def answer(t, raw):
    try: v = dec(t, raw)
    except No as e: return e.args[0]
    return "принято" if t[1](v) == raw else "принято, но обратная запись другая"


def inserted(ins):
    """«Что вставить»: hex или части по порядку, часть - hex или [байт hex, число повторов]."""
    out = b""
    for part in [ins] if isinstance(ins, str) else ins:
        if isinstance(part, str): out += bytes.fromhex(part); continue
        byte, count = part
        if len(bytes.fromhex(byte)) != 1 or type(count) is not int or count < 1: raise ValueError(f"часть рецепта {part}")
        out += bytes.fromhex(byte) * count
    return out


def cross_checks(D):
    """Связи образцов между собой по двум хешам описания: X (03) и ABI (06)."""
    S, gid = D["образцы"], bytes.fromhex(D["общее"]["genesis_id"])
    val = {n: dec(CALL_TYPES[s["вид"]], bytes.fromhex(s["hex"])) for n, s in S.items()}
    abi = {R.H(6, bytes.fromhex(s["hex"])) for s in S.values() if s["вид"] == "ABI"}
    bad = []
    def walk(v, name):
        if isinstance(v, dict):
            if "abi" in v and v["abi"] not in abi: bad.append(f"{name}: abi не хеш 06 образца ABI")
            intent = v.get("намерение")
            if intent and "op_id" in v:
                x = {"позиция": {"код": 1, "право": intent["source"]}, "связь": R.H(3, gid, enc(INTENT, intent))}
                if v["op_id"] != x: bad.append(f"{name}: X не от этого намерения")
            v = list(v.values())
        if isinstance(v, list):
            for x in v: walk(x, name)
    for n, v in val.items(): walk(v, n)
    pos = next(x for x in D["общее"].values() if isinstance(x, list))
    if pos != sorted(pos) or any(answer(SECTION, bytes.fromhex(x)) != "принято" for x in pos):
        bad.append("общее: позиции разделов")
    return bad


def run(directory):
    D, F = load(directory, "format-call-samples.json"), load(directory, "format-call-refusals.json")
    core = load(directory, "format-samples.json")["образцы"]
    S, bad, pairs = D["образцы"], [], 0
    for name, s in S.items():
        bad += [f"образец {name}: {x}" for x in check_sample(CALL_TYPES[s["вид"]], s)]
    for name, edits in F["правки"].items():
        t, raw = CALL_TYPES[S[name]["вид"]], bytes.fromhex(S[name]["hex"])
        for field, off, cut, ins, length, want in edits:
            x = raw[:off] + inserted(ins) + raw[off + cut:]
            pairs += 1
            if len(x) != length: bad.append(f"правка {name} / {field} @{off}: длина {len(x)}, записана {length}")
            got = answer(t, x)
            if got != want: bad.append(f"правка {name} / {field} @{off} -{cut} +{str(ins)[:40]}: ответ {got}, записан {want}")
    if not bad: bad += cross_checks(D)
    for name, s in core.items():
        bad += [f"ядро {name}: {x}" for x in check_sample(CORE_TYPES[s["вид"]], s)]
    return len(S), pairs, len(core), bad


def main():
    assert inserted(["01", ["ff", 3], "02"]) == b"\x01\xff\xff\xff\x02" and inserted("0a") == b"\x0a"
    samples, pairs, core, bad = run(sys.argv[1])
    print(f"образцов вызова: {samples}; пар «правка, ответ»: {pairs}; образцов ядра: {core}; расхождений: {len(bad)}")
    for x in bad[:60]: print("FAIL", x)
    return 1 if bad or not pairs else 0


if __name__ == "__main__":
    sys.exit(main())
