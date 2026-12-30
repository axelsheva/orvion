"""Программа автора для docs/d2/format-call.md: поля, образцы и порчи.

python3 author.py make   — собрать docs/d2/format-call-samples.json и format-call-refusals.json
python3 author.py check  — собрать заново и сравнить с файлами, прочитать образцы, затем образцы ядра
Типы ядра — из программы автора orvion-x09.5, генератор порч — из orvion-x09.6. Ключи и права испытательные, TEST.
"""
import copy, hashlib, json, pathlib, re, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
# orvion-x09.5 стоит раньше этой папки: там тоже есть author.py
sys.path[:0] = [str(HERE.parent / "orvion-x09.5"), str(HERE.parent / "orvion-x09.6")]
import author as a
import refusals as r

DOCS = HERE.parents[2] / "docs/d2"
SAMPLES, REFUSALS = DOCS / "format-call-samples.json", DOCS / "format-call-refusals.json"
a.P.update(образ=0x05, abi=0x06)
rising = a.ascending


class Bytes(a.List):
    """Строка байтов: u32 длина, затем байты. Значение — hex."""
    def __init__(self, high, low=0):
        self.t, self.high, self.low, self.rule = None, high, low, None

    def put(self, v):
        b = bytes.fromhex(v)
        a.need(self.low <= len(b) <= self.high, "предел списка")
        return len(b).to_bytes(4, "big") + b

    def get(self, s):
        n = int.from_bytes(s.take(4), "big")
        a.need(self.low <= n <= self.high, "предел списка")
        return s.take(n).hex()


NAME = re.compile(r"[A-Z][A-Z0-9_]{0,15}", re.A)


class Short(a.Label):
    """Имя раздела: метка до 16 символов."""
    def put(self, v):
        a.need(NAME.fullmatch(v), "метка")
        return bytes([len(v)]) + v.encode()

    def get(self, s):
        n = s.take(1)[0]
        a.need(1 <= n <= 16, "метка")
        v = s.take(n).decode("latin-1")
        a.need(NAME.fullmatch(v), "метка")
        return v


class Padded(a.Fix):
    """Имя раздела в позиции: 16 байт, после имени нули."""
    def __init__(self):
        self.n = 16

    def put(self, v):
        a.need(NAME.fullmatch(v), "метка")
        return v.encode().ljust(16, b"\0")

    def get(self, s):
        v = s.take(16).rstrip(b"\0").decode("latin-1")
        a.need(NAME.fullmatch(v), "метка")
        return v


for c in (Bytes, Short, Padded):
    r.mark(c)


class Checked(a.Rec):
    """Запись с проверками связи в названном порядке."""
    def __init__(self, check, *fields):
        super().__init__(*fields)
        self.check = check

    def put(self, v):
        b = super().put(v)
        self.check(v)
        return b

    def get(self, s):
        v = super().get(s)
        self.check(v)
        return v


def swap(rec, name, t):
    rec.fields = tuple((n, t if n == name else old) for n, old in rec.fields)


def extend(var, **cases):
    var.code = a.Code(**{n: c for n, (c, _) in cases.items()}, **var.code.of)
    var.cases = {**var.cases, **{n: t for n, (_, t) in cases.items()}}


# Значения и намерение
address, name, value = a.Fix(16), Bytes(128, 1), Bytes(16384)
units, spent, version = a.U(8, 0, 2_000_000), a.U(8, 1, 2_000_000), a.U(2, 1)
names = a.List(name, 64, 0, rising(lambda x: x))
place = a.Rec(("код", a.U(1, 3, 3)), ("контракт", address), ("раздел", Padded()))


def call_links(v):
    a.need(len(v["чтение"]) + len(v["запись"]) <= 64, "предел списка")
    a.need(not set(v["чтение"]) & set(v["запись"]), "порядок")


call = Checked(call_links, ("контракт", address), ("раздел", Short()), ("функция", a.lab), ("program_v", a.b32), ("abi_v", version),
               ("meter_v", version), ("vm_v", version), ("вход", Bytes(16384)), ("доказательство", a.Option(Bytes(65536, 1))),
               ("чтение", names), ("запись", names), ("предел", spent))


class Intent:
    head = a.Rec(("chain_id", a.lab), ("intent_v", a.ver))
    kinds = a.Code(TRANSFER=1, CALL=2)
    tail = dict(TRANSFER=a.Rec(*a.intent.fields[3:]), CALL=a.Rec(("source", a.b32), ("вызов", call), *a.intent.fields[6:]))

    def put(self, v):
        rest = {n: x for n, x in v.items() if n not in ("chain_id", "intent_v", "kind")}
        return self.head.put({n: v[n] for n in ("chain_id", "intent_v")}) + self.kinds.put(v["kind"]) + self.tail[v["kind"]].put(rest)

    def get(self, s):
        v = self.head.get(s)
        v["kind"] = r.step("kind", self.kinds, s)
        return {**v, **self.tail[v["kind"]].get(s)}


intent = Intent()
swap(a.binding, "намерение", intent)
for rec in (a.content.cases["LINK"], a.content.cases["DENY"], a.given.cases["подача"]):
    swap(rec, "намерение", intent)
a.TYPES["намерение"] = intent
is_call = lambda binding: binding["намерение"]["kind"] == "CALL"

# Записи участников
reasons = dict(a.reason, VERSION=6, ACCESS=7, RESOURCE=8, PROGRAM=9, PROOF_INVALID=10)
swap(a.content.cases["EVIDENCE"], "verdict", a.Code(PREPARED=0, **reasons))


def sender_only(v):
    a.need(not is_call(v["привязка"]) or v["сторона"] == "отправитель", "связь полей")


class Prepare:
    """Нижняя граница суммы зависит от вида намерения в привязке."""
    def amount(self, binding):
        return a.U(8, 0 if is_call(binding) else 1, a.MAX)

    def put(self, v):
        b = a.side.put(v["сторона"]) + a.binding.put(v["привязка"]) + self.amount(v["привязка"]).put(v["сумма"])
        sender_only(v)
        return b

    def get(self, s):
        v = dict(сторона=r.step("сторона", a.side, s), привязка=r.step("привязка", a.binding, s))
        v["сумма"] = r.step("сумма", self.amount(v["привязка"]), s)
        sender_only(v)
        return v


a.content.cases["PREPARE"] = Prepare()
a.content.cases["REFUSE"] = Checked(sender_only, *a.content.cases["REFUSE"].fields)

what = a.Var(прочитан=(1, a.nothing), записан=(2, a.Rec(("значение", value))), удалён=(3, a.nothing))
touched = a.Rec(("имя", name), ("что", what))


def prepared_links(v):
    a.need(is_call(v["привязка"]), "связь полей")
    if not is_call(v["привязка"]):
        return                                  # только пока raw() пишет неверные байты
    asked = v["привязка"]["намерение"]["вызов"]
    changed = [k for k in v["ключи"] if k["что"][0] != "прочитан"]
    size = sum(len(k["имя"]) // 2 + len(k["что"][1].get("значение", "")) // 2 for k in changed)
    a.need(size <= 65536, "предел списка")
    a.need(sum(len(e) // 2 for e in v["события"]) <= 4096, "предел списка")
    a.need({k["имя"] for k in v["ключи"]} <= set(asked["чтение"] + asked["запись"]) and {k["имя"] for k in changed} <= set(asked["запись"]), "связь полей")
    a.need(v["расход"] <= asked["предел"], "связь полей")


prepared = Checked(prepared_links, ("привязка", a.binding), ("расход", spent),
                   ("ключи", a.List(touched, 64, 0, rising(lambda x: x["имя"]))), ("события", a.List(Bytes(4096), 4096)),
                   ("результат", a.Option(Bytes(4096))))


def refused_links(v):
    a.need(v["код"] == 0 or v["причина"] == "PROGRAM", "связь полей")
    a.need((v["расход"] == 0) == (v["причина"] in ("CONFLICT", "VERSION")), "связь полей")


call_reasons = a.Code(**{n: reasons[n] for n in ("CONFLICT", "VERSION", "ACCESS", "RESOURCE", "PROGRAM", "PROOF_INVALID")})
refused = Checked(refused_links, ("op_id", a.op_id), ("причина", call_reasons), ("код", a.U(2)), ("расход", units))

# Реестр, версия раздела, вход и ключи корня
owner = a.Option(a.b32)
registered = a.Rec(("контракт", address), ("program_v", a.b32), ("abi", a.b32), ("изменяет", owner))
partition = a.Rec(("позиция", place), ("program_v", a.b32), ("abi", a.b32), ("h", a.pos_num), ("основание", a.ground))
extend(a.content, CONTRACT=(31, registered), PARTITION=(32, partition), CALL=(33, prepared), CALL_REFUSE=(34, refused))
extend(a.given, **{"версия раздела": (20, a.Rec(("позиция", place), ("источник", a.U(4, 0, 65534)), ("путь", a.path)))})
extend(a.pair_key, контракт=(4, a.Rec(("позиция", place), ("имя", name))), **{"версия раздела": (5, a.Rec(("позиция", place))),
       "версия контракта": (20, a.Rec(("контракт", address)))})
partition_value = a.Rec(("program_v", a.b32), ("abi", a.b32), ("h", a.pos_num))
contract_value = a.Rec(("program_v", a.b32), ("abi", a.b32), ("изменяет", owner), ("h", a.pos_num))

# ABI
kind_of_value = a.Var(u8=(1, a.nothing), u16=(2, a.nothing), u32=(3, a.nothing), u64=(4, a.nothing),
                      байты=(5, a.Rec(("n", a.U(2, 1, 16384)))), строка=(6, a.Rec(("предел", a.U(2, 1, 16384)))))
kinds = a.List(kind_of_value, 32)
function = a.Rec(("имя", a.lab), ("режим", a.Code("public", "private")), ("вход", kinds), ("результат", kinds),
                 ("события", a.List(kinds, 16)), ("ошибки", a.List(a.U(2, 1), 64, 0, rising(lambda x: x))))
abi = a.Rec(("abi_v", a.ver), ("функции", a.List(function, 64, 1, rising(lambda f: a.lab.put(f["имя"])))))

TYPES = {"намерение": intent, "позиция раздела": place, "ABI": abi, "ключ корня": a.pair_key, "значение ключа контракта": value,
         "значение версии раздела": partition_value, "значение версии контракта": contract_value, "запись роли": a.record, "вход": a.given}

# ---------------------------------------------------------------- образцы

sha = lambda text: hashlib.sha256(text.encode()).digest()
u64 = lambda n: n.to_bytes(8, "big")
bal = lambda who: (b"bal/" + who.encode().ljust(4, b"\0")).hex()
COND = (b"cond" + bytes(4)).hex()
BID = (b"bid/" + sha("TEST bid")).hex()
A, B, SELLER = sha("TEST right A").hex(), sha("TEST right B").hex(), sha("TEST seller").hex()
GENESIS = sha("TEST genesis call")
TOKENS, AUCTION = sha("TEST contract tokens")[:16].hex(), sha("TEST contract auction")[:16].hex()
IMAGE = {n: a.H("образ", (n.encode().ljust(4, b" ")) * (size // 4)).hex() for n, size in (("TOK", 12800), ("AUC", 19200))}

var = lambda case, **f: [case, f]
bytes_ = lambda n: var("байты", n=n)
fn = lambda n, mode, inp, errors, out=(), events=(): {"имя": n, "режим": mode, "вход": list(inp), "результат": list(out),
                                                     "события": list(events), "ошибки": list(errors)}
TOKENS_ABI = {"abi_v": 1, "функции": [fn("TRANSFER", "public", [bytes_(4), bytes_(4), var("u64")], [1, 2, 3])]}
AUCTION_ABI = {"abi_v": 1, "функции": [
    fn("BID", "private", [bytes_(32), var("u64")], [1, 2, 3, 5]),
    fn("CREATE", "public", [var("u64"), var("u64"), var("u64")], [1, 2]),
    fn("REVEAL", "private", [bytes_(32), var("u64")], [1, 3, 4, 6])]}
ALL_ABI = {"abi_v": 1, "функции": [fn("ALL", "public", [var("u8"), var("u16"), var("u32"), var("u64"), bytes_(16), var("строка", предел=64)],
                                      [1, 65535], [var("u64")], [[var("u8")], []])]}
ABI_HASH = {n: a.H("abi", abi.put(v)).hex() for n, v in (("TOK", TOKENS_ABI), ("AUC", AUCTION_ABI))}


def make_intent(source, contract, part, function_, program, inp, read, write, limit, proof=None, replay="TEST replay", fee_limit=0):
    return {"chain_id": "TESTNET", "intent_v": 1, "kind": "CALL", "source": source,
            "вызов": {"контракт": contract, "раздел": part, "функция": function_, "program_v": program, "abi_v": 1, "meter_v": 1, "vm_v": 1,
                      "вход": inp, "доказательство": proof, "чтение": sorted(read), "запись": sorted(write), "предел": limit},
            "expiry": 50, "replay_key": sha(replay)[:16].hex(), "fee_limit": fee_limit, "priority": "Standard", "mode": "MODEL", "protection_v": 1}


transfer_in = (b"A".ljust(4, b"\0") + b"B".ljust(4, b"\0") + u64(25)).hex()
W = make_intent(A, TOKENS, "MAIN", "TRANSFER", IMAGE["TOK"], transfer_in, [], [bal("A"), bal("B")], 10000)
W2 = make_intent(A, TOKENS, "MAIN", "TRANSFER", IMAGE["TOK"], transfer_in, [], [bal("A"), bal("B")], 10000, replay="TEST replay 2")
W02B = make_intent(A, TOKENS, "MAIN", "TRANSFER", IMAGE["TOK"], transfer_in, [], [bal("A")], 10000, replay="TEST replay 02b")
W02D = make_intent(A, TOKENS, "MAIN", "TRANSFER", IMAGE["TOK"], transfer_in, [], [bal("A"), bal("B")], 3000, replay="TEST replay 02d")
W02Z = make_intent(A, TOKENS, "MAIN", "TRANSFER", sha("TEST old image").hex(), transfer_in, [], [bal("A"), bal("B")], 10000, replay="TEST replay 02z")
POOR = make_intent(A, TOKENS, "MAIN", "TRANSFER", IMAGE["TOK"], transfer_in, [], [bal("A"), bal("B")], 10000, replay="TEST replay poor", fee_limit=100)
bid_in = (sha("TEST commitment") + u64(500)).hex()
BID_CALL = make_intent(SELLER, AUCTION, "LOT1", "BID", IMAGE["AUC"], bid_in, [COND], [BID], 300000, proof=(sha("TEST proof") * 2).hex())
CREATE = make_intent(A, AUCTION, "LOT1", "CREATE", IMAGE["AUC"], (u64(500) + u64(100) + u64(120)).hex(), [], [COND], 300000)
COVER = make_intent(A, AUCTION, "LOT1", "CREATE", IMAGE["AUC"], "", [bal("R")], [bal("D"), bal("W")], 300000)


def x_of(i):
    return {"позиция": {"код": 1, "право": i["source"]}, "связь": a.H("операция", GENESIS, intent.put(i)).hex()}


def binding(i):
    return {"op_id": x_of(i), "намерение": i, "rules_v": 1, "epoch": 0, "bound_map": 0, "members": ["KA", "KB"], "decider": "KA",
            "fee": 0, "fee_base": 0}


def rec(owner_, seq, kind, **fields):
    return {"store_v": 1, "owner": owner_, "seq": seq, "содержание": [kind, fields]}


def chain():
    """Цепочки COMMIT (W01) и ABORT (W02 а) при комиссии 0."""
    out = {}
    block_b = sha("TEST block KB").hex()
    for tag, i, verdict, outcome in (("COMMIT", W, "PREPARED", "набор полон"), ("ABORT", W2, "PROGRAM", "отказ получателя")):
        x, bind = x_of(i), binding(i)
        request = {"chain_id": "TESTNET", "authority": i["source"], "method": "подача",
                   "request_id": {"позиция": x["позиция"], "случайная часть": sha("TEST request " + tag)[:16].hex()}}
        out[tag + " 1 BIND"] = rec("KA", 1, "BIND", запрос=request, привязка=bind)
        out[tag + " 2 PREPARE у A, сумма 0"] = rec("KA", 2, "PREPARE", сторона="отправитель", привязка=bind, сумма=0)
        if tag == "COMMIT":
            out[tag + " 3 CALL у B, W01"] = rec("KB", 1, "CALL", привязка=bind, расход=6916, события=[], результат=None, ключи=[
                {"имя": bal("A"), "что": var("записан", значение=u64(75).hex())},
                {"имя": bal("B"), "что": var("записан", значение=u64(32).hex())}])
        else:
            out[tag + " 3 CALL_REFUSE у B, W02 а"] = rec("KB", 1, "CALL_REFUSE", op_id=x, причина="PROGRAM", код=1, расход=3892)
        away = var("чужая", комитет="KB", блок=block_b, место=1)
        out[tag + " 4 EVIDENCE о B"] = rec("KA", 4, "EVIDENCE", op_id=x, сторона="получатель", verdict=verdict, основание=away, height=40)
        out[tag + " 5 RESULT"] = rec("KA", 5, "RESULT", op_id=x, основание=outcome, height=40)
        posting = var("списание", released=0, accrued=0, burned=0) if tag == "COMMIT" else var("нет")
        out[tag + " 6 APPLY у A"] = rec("KA", 6, "APPLY", op_id=x, сторона="отправитель", итог=var("своя", seq=5), проводка=posting)
        out[tag + " 7 APPLY у B"] = rec("KB", 2, "APPLY", op_id=x, сторона="получатель",
                                        итог=var("чужая", комитет="KA", блок=sha("TEST block KA").hex(), место=1), проводка=var("нет"))
    return out


def samples():
    out = {}
    add = lambda n, kind, v: out.__setitem__(n, (kind, v))
    add("намерение W, перевод жетонов", "намерение", W)
    add("намерение: ставка с доказательством", "намерение", BID_CALL)
    add("намерение CREATE", "намерение", CREATE)
    add("намерение W02 б: bal/B не объявлен", "намерение", W02B)
    add("намерение W02 д: предел 3000", "намерение", W02D)
    for n, v in (("ABI «Жетоны»", TOKENS_ABI), ("ABI «Аукцион»", AUCTION_ABI), ("ABI, все типы", ALL_ABI)):
        add(n, "ABI", v)
    for n, v in chain().items():
        add(n, "запись роли", v)
    x = x_of(W)
    for n, i, reason, code, cost in (("W02 б ACCESS", W02B, "ACCESS", 0, 4172), ("W02 д RESOURCE", W02D, "RESOURCE", 0, 3000),
                                     ("W02 з VERSION", W02Z, "VERSION", 0, 0), ("W04 б CONFLICT", W2, "CONFLICT", 0, 0),
                                     ("PROOF_INVALID, только байты", BID_CALL, "PROOF_INVALID", 0, 200000)):
        add("CALL_REFUSE " + n, "запись роли", rec("KB", 3, "CALL_REFUSE", op_id=x_of(i), причина=reason, код=code, расход=cost))
    add("EVIDENCE о A", "запись роли", rec("KA", 3, "EVIDENCE", op_id=x, сторона="отправитель", verdict="PREPARED",
                                          основание=var("своя", seq=2), height=40))
    add("REFUSE у A, нет средств на комиссию", "запись роли", rec("KA", 2, "REFUSE", сторона="отправитель", привязка={**binding(POOR), "fee": 10},
        причина="INSUFFICIENT", остатки={**dict.fromkeys(("reserved", "order_reserved", "pledged", "accrued_fee", "pending_credit"), 0), "free": 5}))
    asked = {"chain_id": "TESTNET", "authority": A, "method": "подача", "request_id": {"позиция": x["позиция"], "случайная часть": sha("TEST request link")[:16].hex()}}
    add("LINK вызова", "запись роли", rec("KA", 7, "LINK", запрос=asked, op_id=x, намерение=W))
    add("DENY вызова", "запись роли", rec("KA", 8, "DENY", запрос=asked, op_id=x_of(W2), намерение=W2, height=51, fee=0, ответ="EXPIRED"))
    add("CALL: все виды тронутых ключей, события и результат", "запись роли", rec("KB", 4, "CALL", привязка=binding(COVER), расход=5000,
        ключи=[{"имя": bal("D"), "что": var("удалён")}, {"имя": bal("R"), "что": var("прочитан")},
               {"имя": bal("W"), "что": var("записан", значение="")}], события=["00", "01" + u64(7).hex()], результат="2a"))
    add("CALL: CREATE, ключ cond", "запись роли", rec("KB", 5, "CALL", привязка=binding(CREATE), расход=5000, события=[], результат=None,
        ключи=[{"имя": COND, "что": var("записан", значение=(u64(500) + u64(100) + u64(120) + bytes.fromhex(A)).hex())}]))

    change = sha("TEST registry owner").hex()
    contract = rec("REG", 9, "CONTRACT", контракт=TOKENS, program_v=IMAGE["TOK"], abi=ABI_HASH["TOK"], изменяет=change)
    add("CONTRACT «Жетоны»", "запись роли", contract)
    add("CONTRACT «Аукцион», неизменяемый", "запись роли",
        rec("REG", 10, "CONTRACT", контракт=AUCTION, program_v=IMAGE["AUC"], abi=ABI_HASH["AUC"], изменяет=None))
    main = {"код": 3, "контракт": TOKENS, "раздел": "MAIN"}
    basis = var("чужая", комитет="REG", блок=sha("TEST block REG").hex(), место=1)
    add("PARTITION «версия раздела»", "запись роли", rec("KB", 6, "PARTITION", позиция=main, program_v=IMAGE["TOK"], abi=ABI_HASH["TOK"],
                                                       h=7, основание=basis))
    path = {"прежний хеш журнала": sha("TEST journal").hex(), "место": 1, "соседи": [sha("TEST sibling").hex()], "запись": contract}
    add("вход «версия раздела»", "вход", var("версия раздела", позиция=main, источник=0, путь=path))
    add("позиция раздела MAIN", "позиция раздела", main)
    add("ключ корня: остаток жетонов", "ключ корня", var("контракт", позиция=main, имя=bal("A")))
    add("ключ корня: версия раздела", "ключ корня", var("версия раздела", позиция=main))
    add("ключ корня: версия контракта", "ключ корня", var("версия контракта", контракт=TOKENS))
    add("значение bal/A после W", "значение ключа контракта", u64(75).hex())
    add("значение cond после CREATE, 56 байт", "значение ключа контракта", (u64(500) + u64(100) + u64(120) + bytes.fromhex(A)).hex())
    add("значение bid/ до раскрытия, 8 байт", "значение ключа контракта", u64(500).hex())
    add("значение bid/ после раскрытия, 16 байт", "значение ключа контракта", (u64(500) + u64(450)).hex())
    add("значение версии раздела", "значение версии раздела", {"program_v": IMAGE["TOK"], "abi": ABI_HASH["TOK"], "h": 7})
    add("значение версии контракта", "значение версии контракта",
        {"program_v": IMAGE["TOK"], "abi": ABI_HASH["TOK"], "изменяет": change, "h": 7})
    return out


def samples_file():
    out = {}
    for n, (kind, v) in samples().items():
        b = TYPES[kind].put(v)
        assert a.read(TYPES[kind], b) == v, n
        out[n] = {"вид": kind, "длина": len(b), "поля": v, "hex": b.hex()}
    other = sha("TEST contract auction")[:16].hex()
    positions = [place.put({"код": 3, "контракт": c, "раздел": p}).hex()
                 for c, p in sorted([(TOKENS, "B"), (TOKENS, "A1"), (TOKENS, "A"), (other, "A")])]
    assert positions == sorted(positions)
    common = {"genesis_id": GENESIS.hex(), "позиции по возрастанию: разделы A, A1, B контракта «Жетоны» и раздел A «Аукциона»": positions}
    line = lambda v: json.dumps(v, ensure_ascii=False)
    note = "Образцы вызова, TEST. Права и адреса — хеши открытых строк, подписей нет. Описание: docs/d2/format-call.md."
    return ('{"о файле": ' + line(note) + ',\n"общее": ' + line(common) + ',\n"образцы": {\n'
            + ",\n".join(line(n) + ": " + line(v) for n, v in out.items()) + "\n}}\n")


# ---------------------------------------------------------------- порчи сверх правок одного поля

def raw(t, v):
    """Байты неверного значения: проверки на время записи выключены."""
    need, a.need = a.need, lambda *_: None
    try:
        return t.put(v)
    finally:
        a.need = need


def keys(n, start=0):
    return [(start + i).to_bytes(2, "big").hex() for i in range(n)]


def big(n, size):
    return [{"имя": k, "что": var("записан", значение="00" * size)} for k in keys(n)]


def writes(v, n, size, extra=0):
    """n записанных ключей с именами по 2 байта и значениями size байт, объявленные в намерении."""
    rows = big(n, size)
    rows[-1]["что"][1]["значение"] += "00" * extra
    v["содержание"][1]["привязка"]["намерение"]["вызов"].update(чтение=[], запись=keys(n))
    v["содержание"][1]["ключи"] = rows


call_of = lambda v: v["вызов"]
body = lambda v: v["содержание"][1]
declared = lambda v: body(v)["привязка"]["намерение"]["вызов"]
transfer_of = lambda i: {**{n: x for n, x in i.items() if n != "вызов"}, "kind": "TRANSFER", "recipient": B, "amount": 1}
CASES = {
    "намерение W, перевод жетонов": [
        ("одно имя в чтении и записи", "порядок", lambda v: call_of(v).update(чтение=call_of(v)["запись"][:1])),
        ("ключей вместе 65", "предел", lambda v: call_of(v).update(чтение=keys(33), запись=keys(32, 100))),
        ("ключей вместе 64", "принято", lambda v: call_of(v).update(чтение=keys(32), запись=keys(32, 100))),
        ("имена не по порядку", "порядок", lambda v: call_of(v)["запись"].reverse()),
        ("имя дважды", "порядок", lambda v: call_of(v).update(запись=call_of(v)["запись"][:1] * 2)),
        ("короткое имя раньше", "принято", lambda v: call_of(v).update(запись=["6b", "6b00"])),
        ("длинное имя раньше", "порядок", lambda v: call_of(v).update(запись=["6b00", "6b"])),
        ("чтение не по порядку", "порядок", lambda v: call_of(v).update(чтение=["6b00", "6b"])),
        ("65 имён и имя в обоих списках", "предел", lambda v: call_of(v).update(чтение=keys(33), запись=keys(32))),
        ("чтение: порядок по байтам, не по длине", "принято", lambda v: call_of(v).update(чтение=["6100", "62"])),
        ("пустое доказательство", "предел", lambda v: call_of(v).update(доказательство="")),
        ("имя 128 байт", "принято", lambda v: call_of(v).update(запись=["ff" * 128])),
        ("имя 129 байт", "предел", lambda v: call_of(v).update(запись=["ff" * 129])),
        ("пустое имя", "предел", lambda v: call_of(v).update(запись=[""])),
        ("вход 16384", "принято", lambda v: call_of(v).update(вход="00" * 16384)),
        ("вход 16385", "предел", lambda v: call_of(v).update(вход="00" * 16385)),
        ("доказательство 65536", "принято", lambda v: call_of(v).update(доказательство="00" * 65536)),
        ("доказательство 65537", "предел", lambda v: call_of(v).update(доказательство="00" * 65537)),
        ("раздел 16 символов", "принято", lambda v: call_of(v).update(раздел="M" * 16)),
        ("раздел 17 символов", "метка", lambda v: call_of(v).update(раздел="M" * 17)),
    ],
    "позиция раздела MAIN": [
        ("раздел 16 символов", "принято", lambda v: v.update(раздел="M" * 16)),
        ("малая буква", "метка", lambda v: v.update(раздел="Main")),
        ("нуль внутри имени", "метка", lambda v: v.update(раздел="M\0N")),
        ("пустое имя", "метка", lambda v: v.update(раздел="")),
    ],
    "COMMIT 2 PREPARE у A, сумма 0": [
        ("сторона получатель", "связь", lambda v: body(v).update(сторона="получатель")),
        ("перевод с суммой 0", "предел", lambda v: body(v)["привязка"].update(намерение=transfer_of(body(v)["привязка"]["намерение"]))),
        ("сумма 1", "принято", lambda v: body(v).update(сумма=1)),
    ],
    "REFUSE у A, нет средств на комиссию": [
        ("сторона получатель", "связь", lambda v: body(v).update(сторона="получатель")),
    ],
    "COMMIT 3 CALL у B, W01": [
        ("намерение перевода", "связь", lambda v: body(v)["привязка"].update(намерение=transfer_of(body(v)["привязка"]["намерение"]))),
        ("ключ не объявлен", "связь", lambda v: body(v)["ключи"][1].update(имя=bal("C"))),
        ("записан ключ, объявленный для чтения", "связь", lambda v: declared(v).update(чтение=[bal("B")], запись=[bal("A")])),
        ("прочитан ключ, объявленный для записи", "принято", lambda v: body(v)["ключи"][1].update(что=var("прочитан"))),
        ("расход равен пределу", "принято", lambda v: body(v).update(расход=10000)),
        ("расход больше предела", "связь", lambda v: body(v).update(расход=10001)),
        ("ключи не по порядку", "порядок", lambda v: body(v)["ключи"].reverse()),
        ("ключ дважды", "порядок", lambda v: body(v).update(ключи=body(v)["ключи"][:1] * 2)),
        ("записано 65536", "принято", lambda v: writes(v, 4, 16382)),
        ("записано 65537", "предел", lambda v: writes(v, 4, 16382, 1)),
        ("удалённое имя сверх 65536", "предел", lambda v: (writes(v, 4, 16382), body(v)["ключи"].append({"имя": "ff", "что": var("удалён")}),
                                                           declared(v)["запись"].append("ff"))),
        ("тронутых ключей 65", "предел", lambda v: body(v).update(ключи=[{"имя": k, "что": var("прочитан")} for k in keys(65)])),
    ],
    "CALL: все виды тронутых ключей, события и результат": [
        ("удалён ключ, объявленный для чтения", "связь", lambda v: body(v)["ключи"][1].update(что=var("удалён"))),
        ("события 4096", "принято", lambda v: body(v).update(события=["00" * 4096])),
        ("события 4097", "предел", lambda v: body(v).update(события=["00" * 4096, "00"])),
        ("пустое событие", "принято", lambda v: body(v).update(события=[""])),
        ("пустой результат", "принято", lambda v: body(v).update(результат="")),
        ("результат 4096", "принято", lambda v: body(v).update(результат="00" * 4096)),
        ("результат 4097", "предел", lambda v: body(v).update(результат="00" * 4097)),
    ],
    "CALL_REFUSE W02 з VERSION": [("VERSION с расходом", "связь", lambda v: body(v).update(расход=1))],
    "CALL_REFUSE W04 б CONFLICT": [("CONFLICT с расходом", "связь", lambda v: body(v).update(расход=1))],
    "CALL_REFUSE W02 б ACCESS": [
        ("ACCESS без расхода", "связь", lambda v: body(v).update(расход=0)),
        ("код ошибки не у PROGRAM", "связь", lambda v: body(v).update(код=1)),
    ],
    "ABORT 3 CALL_REFUSE у B, W02 а": [("ловушка: код 0", "принято", lambda v: body(v).update(код=0))],
    "ABI «Аукцион»": [
        ("функции не по порядку", "порядок", lambda v: v["функции"].reverse()),
        ("функция дважды", "порядок", lambda v: v.update(функции=v["функции"][:1] * 2)),
        ("короткое имя функции раньше", "принято", lambda v: v.update(функции=[fn("B", "public", [], []), fn("AA", "public", [], [])])),
        ("имена функций по буквам без длины", "порядок", lambda v: v.update(функции=[fn("AA", "public", [], []), fn("B", "public", [], [])])),
        ("ошибки не по порядку", "порядок", lambda v: v["функции"][0]["ошибки"].reverse()),
        ("типов 33", "предел", lambda v: v["функции"][0].update(вход=[var("u8")] * 33)),
        ("событий 17", "предел", lambda v: v["функции"][0].update(события=[[]] * 17)),
        ("функций 64", "принято", lambda v: v.update(функции=[fn(f"F{i:02}", "public", [], []) for i in range(64)])),
        ("функций 65", "предел", lambda v: v.update(функции=[fn(f"F{i:02}", "public", [], []) for i in range(65)])),
    ],
}
BYTES = {
    # число имён 65, дальше байт нет: отказ раньше чтения самих имён
    "намерение W, перевод жетонов": [("чтение: число 65", "чтение", (65).to_bytes(4, "big"), "предел", "хвост прочь")],
    "CALL_REFUSE W02 б ACCESS": [("причина REPLAY", "причина", b"\1", "код"), ("причина 11", "причина", b"\x0b", "код")],
    "REFUSE у A, нет средств на комиссию": [("причина вызова 6", "причина", b"\6", "код")],
    "позиция раздела MAIN": [("код 1", "код", b"\1", "код")],
}
done = set()


def rules(name_, b, found):
    for label, expected, change in CASES.get(name_, ()):
        kind, v = samples()[name_]
        v = copy.deepcopy(v)
        change(v)
        bad = raw(TYPES[kind], v)
        low = 0
        while low < min(len(b), len(bad)) and b[low] == bad[low]:
            low += 1
        high = 0
        while high < min(len(b), len(bad)) - low and b[-1 - high] == bad[-1 - high]:
            high += 1
        assert bad != b and r.answer(TYPES[kind], bad) == expected, (name_, label, r.answer(TYPES[kind], bad))
        done.add((name_, label))
        yield label, (low, len(b) - low - high, bad[low:len(bad) - high])
    for label, field, new, expected, *tail in BYTES.get(name_, ()):  # байты, которых запись не принимает
        at = next(at for at, _, path in found if path.endswith(field))
        kind, _v = samples()[name_]
        cut = len(b) - at if tail else len(new)
        got = r.answer(TYPES[kind], b[:at] + new + b[at + cut:])
        assert got == expected, (name_, label, got)
        done.add((name_, label))
        yield label, (at, cut, new)


def pack(put):
    """Вставка: участок из 64 и более одинаковых байт — пара [байт, число повторов]."""
    b, parts, last = bytes.fromhex(put), [], 0
    for m in re.finditer(rb"(.)\1{63,}", b, re.S):
        parts += [b[last:m.start()].hex(), [m[1].hex(), len(m[0])]]
        last = m.end()
    if not parts:
        return put
    parts = [p for p in parts + [b[last:].hex()] if p]
    assert "".join(p if isinstance(p, str) else p[0] * p[1] for p in parts) == put
    return parts


def pack_file(path):
    data = json.load(open(path))
    line = lambda v: json.dumps(v, ensure_ascii=False)
    for rows in data["правки"].values():
        for row in rows:
            row[3] = pack(row[3])
    path.write_text('{"о файле": ' + line(data["о файле"]) + ',\n"редакция": 1,\n"правки": {\n'
                    + ",\n".join(line(n) + ": [\n" + ",\n".join(map(line, rows)) + "]" for n, rows in data["правки"].items()) + "\n}}\n", encoding="utf-8")


def build(samples_path, refusals_path):
    done.clear()
    r.build(samples_path, TYPES, refusals_path, "Испорченные образцы вызова, TEST. Правка: поле, место, сколько байт убрать, "
            "что вставить (hex или части с парой [байт, число повторов]), длина после правки, ответ чтения. Описание: docs/d2/format-call.md#samples.", rules=rules)
    assert done == {(n, c[0]) for table in (CASES, BYTES) for n, rows in table.items() for c in rows}, "не все случаи построены"
    pack_file(refusals_path)


def core_unchanged():
    """Образцы ядра читаются расширенными типами так же, байт в байт."""
    core = json.load(open(a.SAMPLES))["образцы"]
    for n, v in core.items():
        t, b = a.TYPES[v["вид"]], bytes.fromhex(v["hex"])
        assert t.put(a.read(t, b)) == b, n
    print("образцы ядра прежние:", len(core))


if __name__ == "__main__":
    if sys.argv[1:] == ["make"]:
        SAMPLES.write_text(samples_file(), encoding="utf-8")
        build(SAMPLES, REFUSALS)
    elif sys.argv[1:] == ["check"]:
        assert SAMPLES.read_text(encoding="utf-8") == samples_file(), "образцы разошлись с программой"
        with tempfile.TemporaryDirectory() as d:
            build(SAMPLES, pathlib.Path(d) / "r.json")
            assert (pathlib.Path(d) / "r.json").read_bytes() == REFUSALS.read_bytes(), "порчи разошлись с программой"
        core_unchanged()
        rows = json.load(open(REFUSALS))["правки"]
        pairs = sum(map(len, rows.values()))
        assert pairs, "нет ни одной пары"
        print("СОВПАЛО: образцов", len(json.load(open(SAMPLES))["образцы"]), "порч", pairs)
    else:
        sys.exit(__doc__)
