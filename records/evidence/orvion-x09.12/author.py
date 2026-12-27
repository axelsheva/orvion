"""Программа автора для docs/d2/format-net.md: схема полей, образцы и проверки.

python3 author.py make   — собрать образцы заново (подписи делает openssl 3.5 или новее)
python3 author.py check  — прочитать образцы, записать снова, испортить байты, пределы, коды и подписи
Схемы ядра взяты из программы автора orvion-x09.5. Ключи, genesis и суммы испытательные, TEST.
"""
import copy, hashlib, json, os, re, sys, tempfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.dont_write_bytecode = True
sys.path.insert(0, os.path.join(HERE, "../orvion-x09.5"))
import author as core
from author import (Block, Code, Fix, H, In, Key, Label, List, MAX, Option, Rec, Refuse, TIME_MAX, U, Var, alg, ascending, b32, block,
                    confirm, header, index, lab, need, nothing, num, permit, place, pos_num, position, proposal, pub, quorum, read,
                    refused, right, round_cert, rounds, short, sig, signed_by, source, ver, vote)

DOC = os.path.join(HERE, "../../../docs/d2/format-net.md")
SAMPLES = os.path.join(HERE, "../../../docs/d2/format-net-samples.json")
core.P.update({"genesis": 0x01, "ID узла": 0x04, "готовность": 0x83, "адрес": 0x86, "источник": 0x87, "чтение": 0x88})
P = core.P
PIECE = 16_376
LIMIT = {0: 65_536, 1: 1_048_576, 2: 1_048_576, 3: 262_144, 4: 1_048_576, 5: 1_048_576, 6: 65_536}
time_ = U(8, 0, TIME_MAX)
unique = lambda v: len(set(v)) == len(v)


def extend(var, **cases):
    var.code = Code(**{n: c for n, (c, _) in cases.items()}, **var.code.of)
    var.cases = {**var.cases, **{n: t for n, (_, t) in cases.items()}}


class Bytes:
    """Длина u32, затем байты. Общий предел даёт класс."""
    def put(self, v):
        b = bytes.fromhex(v)
        need(b, "длина")
        return len(b).to_bytes(4, "big") + b

    def get(self, s):
        n = int.from_bytes(s.take(4), "big")
        need(n, "длина")
        return s.take(n).hex()


# Состав, genesis и карта
validator = Rec(("оператор", lab), ("алгоритм", alg), ("ключ голоса", pub), ("ключи узлов", List(pub, 4, 1)), ("вес", pos_num))
committee = List(validator, 16, 4, lambda v: unique([x["ключ голоса"] for x in v]) and unique([k for x in v for k in x["ключи узлов"]])
                 and sum(x["вес"] for x in v) <= MAX)
row = Rec(("начало", Fix(33)), ("конец", Fix(33)), ("комитет", lab), rule=lambda v: v["начало"] < v["конец"])
rows = List(row, 1024, 1, lambda v: v[0]["начало"] == "00" * 33 and v[-1]["конец"] == "ff" * 33 and all(a["конец"] == b["начало"] for a, b in zip(v, v[1:])))
plan_kind = Code(**{"смена состава": 1})
triple = lambda v: plan_kind.put(v["вид"]) + lab.put(v["комитет"]) + pos_num.put(v["номер"])


def whole_genesis(v):
    names = [x["комитет"] for x in v["комитеты"]]
    return (v["реестр"] in names and all(x["комитет"] in names and x["комитет"] != v["реестр"] for x in v["карта"])
            and all(x["комитет"] in names for x in v["планы"]) and sum(x["сумма"] for x in v["остатки"]) <= MAX)


genesis = Rec(("версия", ver), ("chain_id", lab), ("время", time_), ("rules_v", ver), ("реестр", lab),
              ("комитеты", List(Rec(("комитет", lab), ("состав", committee)), 64, 2, ascending(lambda x: lab.put(x["комитет"])))),
              ("карта", rows), ("остатки", List(Rec(("право", b32), ("сумма", pos_num)), 65535, 0, ascending(lambda x: x["право"]))),
              ("планы", List(Rec(("вид", plan_kind), ("комитет", lab), ("номер", pos_num), ("состав", committee)), 1024, 0, ascending(triple))),
              rule=whole_genesis)

# Записи реестра, вход и ключи: новые коды в схемах ядра
extend(core.content,
       PLAN=(13, Rec(("вид", plan_kind), ("комитет", lab), ("epoch", pos_num), ("номер", pos_num), ("состав", committee))),
       CLOSE=(14, Rec(("план", core.ground), ("номер", pos_num), ("снимок", b32))),
       READY=(15, Rec(("комитет", lab), ("epoch", pos_num), ("номер", pos_num), ("h", pos_num), ("блок", b32), ("снимок", b32))),
       HANDOVER=(16, Rec(("комитет", lab), ("план", core.ground), ("закрытие", core.ground), ("готовность", core.ground), ("h", pos_num), ("снимок", b32))),
       POINT=(17, Rec(("номер", pos_num), ("прежняя", b32), ("карта", num), ("состав", committee), ("rules_v", ver), ("wire_v", ver), ("protection_v", ver))),
       FREEZE=(18, Rec(("номер", pos_num), ("снимок", b32))),
       CANCEL=(19, Rec(("номер", pos_num), ("заморозка", pos_num))))
extend(core.given, готовность=(16, Rec(("комитет", lab), ("epoch", pos_num), ("номер", pos_num), ("h", pos_num), ("блок", b32), ("снимок", b32), ("алгоритм", alg),
       ("подписи", List(Rec(("номер", index), ("подпись", sig)), 100, 1, core.by_index)))))
extend(core.pair_key, комитет=(16, Rec(("комитет", lab))), план=(17, Rec(("комитет", lab))), реестр=(18, nothing), карта=(19, nothing))
core.pair_value.update(
    комитет=Rec(("epoch", num), ("состав", committee), ("начало", b32), ("время", time_), ("первая", pos_num), ("снимок", Option(Rec(("h", pos_num), ("хеш", b32))))),
    план=Rec(("вид", plan_kind), ("номер", pos_num), ("состояние", Code("план", "готовность", "передан", "отменён")), ("высота", pos_num)),
    реестр=Rec(("точка", num), ("высота", num), ("rules_v", ver), ("заморозка", Option(pos_num))),
    карта=Rec(("номер", num), ("строки", rows)))

# Сообщения
version = U(2)
pair = Rec(("wire_v", version), ("protection_v", version))
pairs = List(pair, 64, 1, ascending(lambda x: (x["wire_v"], x["protection_v"])))
hello = Rec(("вид", Code(приветствие=1)), ("genesis_id", b32), ("chain_id", lab), ("пары", pairs), ("пределы", Rec(*[(f"К{n}", U(4, 1)) for n in range(1, 7)])))
agree = Rec(("вид", Code(подтверждение=2)), ("выбрана", pair), ("свои", pairs), ("чужие", pairs))
ready_bytes = Rec(("вид", Code(готовность=0x83)), ("алгоритм", alg), *place, ("h", pos_num), ("план", pos_num), ("блок", b32), ("снимок", b32))
ready = Rec(("сообщение", ready_bytes), ("номер", index), ("подпись", sig))


def offence(message):
    """Одни вид, место, h, r и номер, разное содержание, меньшие байты первыми."""
    same = ("вид", "алгоритм", "genesis_id", "chain_id", "комитет", "epoch", "rules_v", "h", "r")
    def rule(v):
        a, b = v["первое"], v["второе"]
        return (a["номер"] == b["номер"] and all(a["сообщение"][n] == b["сообщение"][n] for n in same)
                and message.put(a["сообщение"]) < message.put(b["сообщение"]))
    return rule


def proof_of(*kinds):
    """Подтверждение с записью одного из названных видов."""
    class Of:
        def put(self, v):
            need(v["путь"]["запись"]["содержание"][0] in kinds, "вид записи")
            return confirm.put(v)

        def get(self, s):
            v = confirm.get(s)
            need(v["путь"]["запись"]["содержание"][0] in kinds, "вид записи")
            return v
    return Of()


class Kind:
    """Набор подписей одного вида."""
    def __init__(self, kind):
        self.kind = kind

    def put(self, v):
        need(v["вид"] == self.kind, "вид набора")
        return quorum.put(v)

    def get(self, s):
        v = quorum.get(s)
        need(v["вид"] == self.kind, "вид набора")
        return v


class Map_proof:
    """Доказательство ключа «карта» со значением."""
    def put(self, v):
        need(v["ключ"][0] == "карта" and v["конец"][0] == "значение", "ключ")
        return core.key_proof.put(v)

    def get(self, s):
        v = core.key_proof.get(s)
        need(v["ключ"][0] == "карта" and v["конец"][0] == "значение", "ключ")
        return v


FIVE = ("free", "reserved", "order_reserved", "pledged", "accrued_fee")


class Five:
    """Пять раз «соседи» и «конец»: корни и позиция у них общие."""
    one = Rec(("соседи", List(b32, 256)), ("конец", core.key_proof.end({"ключ": ["остаток", {}]})))

    def put(self, v):
        need(len(v) == 5, "предел списка")
        return b"".join(map(self.one.put, v))

    def get(self, s):
        return [self.one.get(s) for _ in FIVE]


def same_x(v):
    record_ = lambda n: v[n]["путь"]["запись"]["содержание"][1]
    return record_("итог")["op_id"] == record_("привязка")["привязка"]["op_id"]


decision = Kind("голос")
question = Var(**{"последняя точка": (1, nothing), "точка": (2, Rec(("номер", num))), "время": (3, nothing), "сеть стоит": (4, nothing)})
answer = Var(точка=(1, Rec(("номер", num), ("блок", b32))), **{"сеть стоит": (2, Rec(("номер", num), ("блок", b32), ("время", time_))),
             "время": (3, Rec(("время", time_))), "нет такой точки": (4, Rec(("последняя", num)))})
source_bytes = Rec(("вид", Code(источник=0x87)), ("алгоритм", alg), ("genesis_id", b32), ("число", b32), ("вопрос", question), ("ответ", answer))
port = U(2, 1)
address = Var(IPv4=(1, Rec(("ip", Fix(4)), ("порт", port))), IPv6=(2, Rec(("ip", Fix(16)), ("порт", port))), ретранслятор=(3, Rec(("узел", b32))))
address_bytes = Rec(("вид", Code(адрес=0x86)), ("алгоритм", alg), ("genesis_id", b32), ("ключ", pub),
                    ("адреса", List(address, 8, 1, lambda v: unique([address.put(x) for x in v]))), ("номер", pos_num), ("срок", time_))
read_bytes = Rec(("вид", Code(чтение=0x88)), ("алгоритм", alg), ("genesis_id", b32), ("кому", b32), ("позиция", position),
                 ("срез", Var(новый=(1, nothing), **{"одна сторона": (2, nothing)})))
map_ = ("карта", num)
by_map = lambda *kinds: Rec(map_, ("подтверждение", proof_of(*kinds)))
# код: имя, классы, «ответ на» (да, нет, можно), тело
METHODS = {
    1: ("перегрузка", "2345", "да", nothing),
    10: ("предложение", "1", "нет", Rec(("предложение", proposal), ("блок", block))),
    11: ("голос", "1", "нет", vote), 12: ("кворум предголосов", "1", "можно", Kind("предголос")),
    13: ("сертификат раунда", "1", "нет", round_cert), 14: ("сертификат высоты", "1", "нет", decision),
    15: ("запрос недостающего", "1", "нет", Rec(("комитет", lab), ("epoch", num), ("h", pos_num), ("r", rounds), ("что", Var(тело=(1, Rec(("блок", b32))), предголоса=(2, nothing))))),
    16: ("тело блока", "1", "да", block), 17: ("готовность", "1", "нет", ready),
    18: ("нарушение", "1", "нет", Var(предложения=(1, Rec(("первое", proposal), ("второе", proposal), rule=offence(core.proposal_bytes))),
                                       голоса=(2, Rec(("первое", vote), ("второе", vote), rule=offence(core.vote_bytes))))),
    30: ("подготовка", "2", "нет", by_map("BIND")), 31: ("свидетельство", "2", "можно", by_map("PREPARE", "REFUSE")),
    32: ("запрос итога", "2", "нет", by_map("PREPARE", "REFUSE")), 33: ("итог", "2", "можно", Rec(map_, ("итог", proof_of("RESULT")), ("привязка", proof_of("BIND")), rule=same_x)), 34: ("применение", "2", "можно", by_map("APPLY")),
    35: ("PENDING", "23", "да", Var(X=(1, Rec(("op_id", core.op_id))), срез=(2, nothing))),
    36: ("STALE_MAP", "23", "да", Rec(("источник", source), ("доказательство", Map_proof()))),
    50: ("подача", "3", "нет", Rec(map_, *core.given.cases["подача"].fields)), 51: ("статус", "3", "нет", Rec(map_, *core.given.cases["статус"].fields)),
    52: ("чтение среза", "3", "нет", Rec(map_, ("чтение", read_bytes), ("разрешение", permit))),
    53: ("ответ записью", "3", "да", proof_of("BIND", "LINK", "DENY", "READ")),
    54: ("срез", "3", "да", Rec(("источник", source), ("позиция", position), ("корни", core.roots), ("остатки", Five()))),
    55: ("отказ", "3", "да", Code("IDEMPOTENCY_CONFLICT", "отказ формы", "отказ разрешения")),
    70: ("запрос истории", "4", "нет", Rec(("комитет", lab), ("h", pos_num))),
    71: ("история", "4", "да", Var(блок=(1, Rec(("блок", block), ("сертификат", decision))), нет=(2, Rec(("голова", num))))),
    72: ("запрос головы", "4", "нет", Rec(("комитет", lab))), 73: ("голова", "4", "да", Var(начало=(1, nothing), голова=(2, Rec(("источник", source))), **{"не слежу": (3, nothing)})),
    74: ("вопрос источнику", "4", "нет", Rec(("число", b32), ("вопрос", question))),
    75: ("ответ источника", "4", "да", Rec(("сообщение", source_bytes), ("подпись", sig))),
    76: ("запрос точки назад", "4", "нет", Rec(("номер", pos_num))), 77: ("точка", "4", "да", Var(точка=(1, Rec(("подтверждение", proof_of("POINT")))), нет=(2, nothing))),
    78: ("запрос ключа", "4", "нет", Rec(("комитет", lab), ("h", pos_num), ("ключ", core.pair_key))),
    79: ("ключ", "4", "да", Var(ключ=(1, Rec(("источник", source), ("доказательство", core.key_proof))), нет=(2, Rec(("голова", num))))),
    94: ("пересылаемые данные", "5", "нет", Rec(("пересылка", pos_num), ("данные", Bytes()))),
    110: ("запись адреса", "6", "нет", Rec(("сообщение", address_bytes), ("подпись", sig))),
    111: ("запрос пересылки", "6", "нет", Rec(("сторона", Code("к узлу", "от узла")), ("узел", b32), ("пересылка", pos_num))),
    112: ("ответ о пересылке", "6", "да", Code("согласие", "отказ")),
}


class Message:
    """Конверт и тело. Класс узнают из куска, поэтому он дан чтению заранее."""
    names = Code(**{m[0]: c for c, m in METHODS.items()})
    head = Rec(("wire_v", ver), ("chain_id", lab), ("метод", names), ("номер", pos_num), ("ответ на", Option(pos_num)))

    def __init__(self, cls):
        self.cls = cls

    def check(self, h):
        _, classes, reply, body = METHODS[self.names.of[h["метод"]]]
        need(str(self.cls) in classes, "класс")
        need(reply == "можно" or (h["ответ на"] is not None) == (reply == "да"), "ответ на")
        return body

    def put(self, v):
        h = {n: v[n] for n, _ in self.head.fields}
        b = self.head.put(h) + self.check(h).put(v["тело"])
        need(len(b) <= LIMIT[self.cls], "предел класса")
        return b

    def get(self, s):
        need(len(s.b) <= LIMIT[self.cls], "предел класса")
        h = self.head.get(s)
        return {**h, "тело": self.check(h).get(s)}


def cut(cls, message):
    """Сообщение → куски."""
    need(1 <= len(message) <= LIMIT[cls], "предел класса")
    for i in range(0, len(message), PIECE):
        d = message[i:i + PIECE]
        yield bytes([cls, 2 if i else 1]) + (b"" if i else len(message).to_bytes(4, "big")) + len(d).to_bytes(2, "big") + d


class Joiner:
    """Куски → сообщения. taken — сколько памяти занято: растёт только с пришедшими данными."""
    def __init__(self):
        self.open, self.taken = {}, 0

    def feed(self, s):
        cls, at = s.take(1)[0], s.take(1)[0]
        need(cls in LIMIT and at in (1, 2), "код")
        if at == 1:
            need(cls not in self.open, "начало до конца прежнего")
            total = int.from_bytes(s.take(4), "big")
            need(1 <= total <= LIMIT[cls], "предел класса")
            self.open[cls] = [total, b""]
        need(cls in self.open, "продолжение без начала")
        total, got = self.open[cls]
        n = int.from_bytes(s.take(2), "big")
        need(n == min(PIECE, total - len(got)), "длина куска")
        got += s.take(n)
        self.taken += n
        self.open[cls][1] = got
        if len(got) == total:
            del self.open[cls]
            return cls, got


TYPES = {"genesis": genesis, "запись роли": core.record, "вход готовности": core.given, "доказательство ключа": core.key_proof, "подтверждение по X": confirm,
         "приветствие": hello, "подтверждение пары": agree, **{f"сообщение К{n}": Message(n) for n in range(1, 7)}}


def pick(name):
    return TYPES[name]


def node_id(pk):
    return H("ID узла", b"\1", pk).hex()


def first_state(g, G):
    """docs/d2/format-net.md#keys, начальное состояние: ключ → значение, по порядку."""
    s = [(["комитет", {"комитет": c["комитет"]}], {"epoch": 0, "состав": c["состав"], "начало": G, "время": g["время"], "первая": 1, "снимок": None}) for c in g["комитеты"]]
    return s + [(["реестр", {}], {"точка": 0, "высота": 0, "rules_v": 1, "заморозка": None}), (["карта", {}], {"номер": 0, "строки": g["карта"]})]


def apply(state, registry, H_, time, kind, f, plans):
    """Одна запись реестра: таблица «Что меняет запись». plans — составы из записей PLAN."""
    s = {json.dumps(k, ensure_ascii=False): (k, dict(v)) for k, v in state}
    at = lambda *k: s.setdefault(json.dumps(list(k), ensure_ascii=False), (list(k), {}))[1]
    plan = lambda c: at("план", {"комитет": c})
    if kind == "PLAN":
        plan(f["комитет"]).update(вид=f["вид"], номер=f["номер"], состояние="план", высота=H_)
        plans[f["комитет"]] = f
    elif kind == "READY":
        plan(f["комитет"]).update(состояние="готовность", высота=H_)
    elif kind == "HANDOVER":
        own = f["комитет"] == registry
        p, reg = plans[f["комитет"]], at("реестр", {})
        at("комитет", {"комитет": f["комитет"]}).update(epoch=p["epoch"], состав=p["состав"], время=time, первая=f["h"] + 1, снимок={"h": reg["заморозка"] if own else f["h"], "хеш": f["снимок"]})
        plan(f["комитет"]).update(состояние="передан", высота=H_)
        if own:
            reg["заморозка"] = None
    elif kind == "POINT":
        at("реестр", {}).update(точка=f["номер"], высота=H_)
    elif kind == "FREEZE":
        at("реестр", {})["заморозка"] = H_
    elif kind == "CANCEL":
        at("реестр", {})["заморозка"] = None
        plan(registry).update(состояние="отменён", высота=H_)
        at("комитет", {"комитет": registry})["время"] = time
    return list(s.values())


def registry_root(state):
    return {"строки": [], "служебное дерево": core.state_tree([core.pair(k, v) for k, v in state]).hex()}


def make():
    ks = json.load(open(core.SAMPLES))["образцы"]
    kernel = {n: read(core.TYPES[v["вид"]], bytes.fromhex(v["hex"])) for n, v in ks.items()}
    out = {}
    def add(name, kind, value):
        b = TYPES[kind].put(value)
        assert read(TYPES[kind], b) == value, name
        out[name] = {"вид": kind, "длина": len(b), "поля": short(value), "hex": b.hex()}
        return b
    text = lambda s: hashlib.sha256(b"TEST ORVION " + s.encode()).hexdigest()
    t0 = 1_798_329_600_000
    with tempfile.TemporaryDirectory() as d:
        a, b_, spring = Key(d, "right A"), Key(d, "right B"), Key(d, "checkpoint source")
        voters, nodes = {}, {}
        def body_of(c, epoch, weights=(1, 1, 1, 1)):
            keys = voters[c, epoch] = [Key(d, f"{c} validator {i}" + (f" epoch {epoch}" if epoch else "")) for i in range(4)]
            near = nodes[c, epoch] = [Key(d, f"{c} node {i}" + (f" epoch {epoch}" if epoch else "")) for i in range(4)]
            return [{"оператор": f"OP{i}", "алгоритм": 1, "ключ голоса": k.pub.hex(), "ключи узлов": [n.pub.hex()], "вес": w} for i, (k, n, w) in enumerate(zip(keys, near, weights))]
        first = {c: body_of(c, 0) for c in ("KA", "KB", "REG")}
        first["KB"][3]["ключи узлов"].append(Key(d, "KB node 3 spare").pub.hex())
        next_ka, next_reg = body_of("KA", 1, (3, 2, 2, 1)), body_of("REG", 1)
        A, B = right(a.pub), right(b_.pub)
        middle = "0180" + "00" * 31
        card = [{"начало": "00" * 33, "конец": middle, "комитет": "KA"}, {"начало": middle, "конец": "ff" * 33, "комитет": "KB"}]
        g = {"версия": 1, "chain_id": "TESTNET", "время": t0, "rules_v": 1, "реестр": "REG", "комитеты": [{"комитет": c, "состав": first[c]} for c in ("KA", "KB", "REG")],
             "карта": card, "остатки": sorted(({"право": r, "сумма": m} for r, m in ((A, 100), (B, 7))), key=lambda x: x["право"]),
             "планы": [{"вид": "смена состава", "комитет": c, "номер": n, "состав": s} for c, n, s in (("KA", 1, next_ka), ("KA", 2, first["KA"]), ("REG", 1, next_reg))]}
        G = H("genesis", add("genesis", "genesis", g)).hex()
        at = lambda c, e: dict(genesis_id=G, chain_id="TESTNET", комитет=c, epoch=e, rules_v=1)
        rec = lambda o, n, k, **f: dict(store_v=1, owner=o, seq=n, содержание=[k, f])
        own, far = lambda n: ["своя", {"seq": n}], lambda c, b, n: ["чужая", {"комитет": c, "блок": b, "место": n}]

        def certify(c, e, hd, kind="голос"):
            q = dict(версия=1, вид=kind, алгоритм=1, **{n: hd[n] for n in ("genesis_id", "chain_id", "комитет", "epoch", "rules_v", "h")}, r=0, блок=core.block_id(hd), подписи=[])
            q["подписи"] = [{"номер": n, "подпись": voters[c, e][n].sign(kind, core.quorum_message(q))} for n in (0, 1, 3)]
            return q

        def solve(c, e, h, prev, before, time, state, inputs, records, sources=()):
            bd = dict(версия=1, источники=list(sources), входы=inputs, записи=records)
            hd = dict(версия=1, **at(c, e), h=h, прежний=prev, время=time, корень=core.committee_root(state), **{"хеш журнала": core.journal_hash(before, records), "записей": len(records), "хеш тела": H("тело", core.body.put(bd)).hex()})
            return dict(заголовок=hd, тело=bd, до=before, корни=state, сертификат=certify(c, e, hd), id=core.block_id(hd))

        def evidence(k, n):
            leaves = [core.leaf_of(r) for r in k["тело"]["записи"]]
            return dict(заголовок=k["заголовок"], сертификат=k["сертификат"]), {"прежний хеш журнала": k["до"], "место": n, "соседи": [s.hex() for s in core.siblings(leaves, n)], "запись": k["тело"]["записи"][n]}

        def proof(k, n):
            s, p = evidence(k, n)
            return dict(версия=1, источник=s, путь=p)

        def prove(kvs, state, key):
            near, end = core.prove([core.pair(k, v) for k, v in kvs], H("ключ", core.pair_key.put(key)))
            value = next(v for k, v in kvs if k == key)
            return dict(версия=1, ключ=key, корни=state, соседи=[s.hex() for s in near], конец=["значение", value])

        snap = text("snapshot KA")
        # Реестр: план KA, готовность и передача, точка
        plan = dict(вид="смена состава", комитет="KA", epoch=1, номер=1, состав=next_ka)
        kv, plans, walked = first_state(g, G), {}, []
        def step(h, time, *records):
            """Высота реестра: записи меняют состояние, корень берут после них."""
            nonlocal kv
            for r in records:
                kv = apply(kv, "REG", h, time, *r["содержание"], plans)
            walked.append((h, time, records, core.committee_root(registry_root(kv))))
            return kv, registry_root(kv)
        kv9, state = step(9, t0 + 3_600_000, rec("REG", 31, "PLAN", **plan))
        reg9 = solve("REG", 0, 9, text("REG block 8"), text("REG journal 8"), t0 + 3_600_000, state, [], [rec("REG", 30, "HEIGHT", прежняя=8, новая=9, epoch=0), rec("REG", 31, "PLAN", **plan)])
        s9, p9 = evidence(reg9, 1)
        empty = {"строки": [], "служебное дерево": core.state_tree([core.pair(["сжигание", {}], 0)]).hex()}
        ka60 = solve("KA", 0, 60, text("KA block 59"), text("KA journal 59"), t0 + 3_602_000, empty, [["подтверждение", dict(источник=0, путь=p9)]],
                     [rec("KA", 200, "HEIGHT", прежняя=59, новая=60, epoch=0), rec("KA", 201, "CLOSE", план=far("REG", reg9["id"], 1), номер=1, снимок=snap)], [s9])
        rb = dict(вид="готовность", алгоритм=1, **at("KA", 1), h=60, план=1, блок=ka60["id"], снимок=snap)
        hands = [{"номер": n, "подпись": voters["KA", 1][n].sign("готовность", ready_bytes.put(rb))} for n in (0, 1, 2)]
        s60, p60 = evidence(ka60, 1)
        same = dict(комитет="KA", epoch=1, номер=1, h=60, блок=ka60["id"], снимок=snap)
        gave = ["готовность", dict(**same, алгоритм=1, подписи=hands)]
        ready11, hand11 = rec("REG", 35, "READY", **same), rec("REG", 36, "HANDOVER", комитет="KA", план=own(31), закрытие=far("KA", ka60["id"], 1), готовность=own(35), h=60, снимок=snap)
        _, state11 = step(11, t0 + 3_605_000, ready11, hand11)
        reg11 = solve("REG", 0, 11, text("REG block 10"), text("REG journal 10"), t0 + 3_605_000, state11, [["подтверждение", dict(источник=0, путь=p60)], gave],
                      [rec("REG", 34, "HEIGHT", прежняя=10, новая=11, epoch=0), ready11, hand11], [s60])
        # Реестр меняет свой состав: план и заморозка на 12, готовность и передача на 15, точка на 16
        frozen = text("snapshot REG")
        plan12, freeze12 = rec("REG", 40, "PLAN", вид="смена состава", комитет="REG", epoch=1, номер=1, состав=next_reg), rec("REG", 41, "FREEZE", номер=1, снимок=frozen)
        ready15 = rec("REG", 45, "READY", комитет="REG", epoch=1, номер=1, h=12, блок=text("REG block 12"), снимок=frozen)
        hand15 = rec("REG", 46, "HANDOVER", комитет="REG", план=own(40), закрытие=own(41), готовность=own(45), h=15, снимок=frozen)
        point16 = rec("REG", 48, "POINT", номер=1, прежняя=G, карта=0, состав=next_reg, rules_v=1, wire_v=1, protection_v=1)
        step(12, t0 + 3_606_000, plan12, freeze12)
        step(15, t0 + 3_609_000, ready15, hand15)
        _, state16 = step(16, t0 + 3_610_000, point16)
        reg16 = solve("REG", 1, 16, text("REG block 15"), text("REG journal 15"), t0 + 3_610_000, state16, [],
                      [rec("REG", 47, "HEIGHT", прежняя=15, новая=16, epoch=1), point16])
        for n, k, i in (("PLAN", reg9, 1), ("CLOSE", ka60, 1), ("READY", reg11, 1), ("HANDOVER", reg11, 2), ("POINT", reg16, 1)):
            add(f"запись {n}", "запись роли", k["тело"]["записи"][i])
        add("запись PLAN реестра", "запись роли", plan12)
        add("запись FREEZE", "запись роли", freeze12)
        add("запись READY реестра", "запись роли", ready15)
        add("запись CANCEL", "запись роли", rec("REG", 99, "CANCEL", номер=1, заморозка=12))
        add("запись HANDOVER реестра", "запись роли", hand15)
        add("вход «готовность»", "вход готовности", gave)
        for k, _ in kv9:
            add(f"доказательство: {k[0]}" + (f" {k[1]['комитет']}" if k[1] else ""), "доказательство ключа", prove(kv9, state, k))
        by_bytes = {v["hex"]: n for n, v in out.items()}
        path_of = [{"высота": h, "время": time, "записи": [by_bytes[core.record.put(r).hex()] for r in rs], "корень": root} for h, time, rs, root in walked]

        numbers = iter(range(1, 999))
        def say(cls, name, body, reply=None, title=None):
            add(f"К{cls} {title or name}", f"сообщение К{cls}", {"wire_v": 1, "chain_id": "TESTNET", "метод": name, "номер": next(numbers), "ответ на": reply, "тело": body})
        limits = {f"К{n}": LIMIT[n] for n in range(1, 7)}
        one, strange = {"wire_v": 1, "protection_v": 1}, {"wire_v": 7, "protection_v": 65535}
        add("приветствие P1", "приветствие", dict(вид="приветствие", genesis_id=G, chain_id="TESTNET", пары=[one], пределы=limits))
        add("приветствие будущей версии", "приветствие", dict(вид="приветствие", genesis_id=G, chain_id="TESTNET", пары=[one, {"wire_v": 1, "protection_v": 2}, strange], пределы={n: 2 ** 32 - 1 for n in limits}))
        add("подтверждение пары", "подтверждение пары", dict(вид="подтверждение", выбрана=one, свои=[one], чужие=[one, strange]))
        for cls in (2, 3, 4, 5):
            say(cls, "перегрузка", {}, 5)
        hd = ka60["заголовок"]
        whole = dict(заголовок=hd, тело=ka60["тело"])
        spot = lambda kind, r=0: dict(вид=kind, алгоритм=1, **at("KA", 0), h=60, r=r)
        def signed(kind, who=2, **f):
            m = {**spot(kind), **f}
            return dict(сообщение=m, номер=who, подпись=voters["KA", 0][who].sign(kind, (core.proposal_bytes if kind == "предложение" else core.vote_bytes).put(m)))
        offer = signed("предложение", 0, блок=ka60["id"], vr=None)
        say(1, "предложение", dict(предложение=offer, блок=whole))
        yes, no = signed("голос", за=ka60["id"]), signed("голос", за=None)
        say(1, "голос", yes)
        say(1, "кворум предголосов", certify("KA", 0, hd, "предголос"))
        q = dict(версия=1, тип="голоса", алгоритм=1, **at("KA", 0), h=60, r=0, подписи=[{"номер": n, "вид": "голос", "за": z, "подпись": "00"} for n, z in ((0, None), (1, ka60["id"]), (3, None))])
        for j, s in enumerate(q["подписи"]):
            s["подпись"] = voters["KA", 0][s["номер"]].sign("голос", core.quorum_message(q, j))
        say(1, "сертификат раунда", q)
        say(1, "сертификат высоты", ka60["сертификат"])
        ask = dict(комитет="KA", epoch=0, h=60, r=0)
        say(1, "запрос недостающего", {**ask, "что": ["тело", {"блок": ka60["id"]}]}, title="запрос тела")
        say(1, "запрос недостающего", {**ask, "что": ["предголоса", {}]}, title="запрос предголосов")
        say(1, "тело блока", whole, 9)
        say(1, "готовность", dict(сообщение=rb, номер=1, подпись=hands[1]["подпись"]))
        say(1, "нарушение", ["голоса", dict(первое=no, второе=yes)], title="нарушение, голоса")
        two = sorted((offer, signed("предложение", 0, блок=text("other block"), vr=None)), key=lambda x: core.proposal_bytes.put(x["сообщение"]))
        say(1, "нарушение", ["предложения", dict(первое=two[0], второе=two[1])], title="нарушение, предложения")

        # Перевод в сети этого genesis
        pos = {"код": 1, "право": A}
        i = {**kernel["намерение C1"], "chain_id": "TESTNET"}
        x = core.make_op_id(G, i)
        key = lambda s, m: dict(chain_id="TESTNET", authority=A, method=m, request_id={"позиция": pos, "случайная часть": text(s)[:32]})
        R, S = key("R", "подача"), key("S", "статус")
        allow = lambda p, m: {"алгоритм": 1, "ключ": a.pub.hex(), "подпись": a.sign(p, m)}
        bound = dict(op_id=x, намерение=i, rules_v=1, epoch=0, bound_map=0, members=["KA", "KB"], decider="KA", fee=0, fee_base=0)
        body_r = dict(запрос=R, намерение=i, разрешение=allow("действие", core.action_bytes(G, i)), обращение=allow("обращение", core.request_bytes(G, R, x, i["expiry"])))
        names = ("free", "reserved", "order_reserved", "pledged", "accrued_fee")
        cash = [(["остаток", {"позиция": pos, "имя": n}], v) for n, v in zip(names, (75, 25, 0, 0, 0))]
        tree = [core.pair(k, v) for k, v in cash]
        money = {"строки": [{"начало": "00" * 33, "конец": middle, "корень": core.state_tree(tree).hex()}], "служебное дерево": empty["служебное дерево"]}
        k20 = solve("KA", 0, 20, text("KA block 19"), text("KA journal 19"), t0 + 20_000, money, [["подача", body_r]],
                    [rec("KA", 70, "HEIGHT", прежняя=19, новая=20, epoch=0), rec("KA", 71, "BIND", запрос=R, привязка=bound), rec("KA", 72, "PREPARE", сторона="отправитель", привязка=bound, сумма=25),
                     rec("KA", 73, "RESULT", op_id=x, основание="отказ получателя", height=20), rec("KA", 74, "APPLY", op_id=x, сторона="отправитель", итог=own(73), проводка=["возврат", {"amount": 25}]),
                     rec("KA", 75, "READ", запрос=S, op_id=x, expiry=i["expiry"], position=74, height=20, ответ="ABORT")])
        say(2, "подготовка", dict(карта=0, подтверждение=proof(k20, 1)))
        say(2, "свидетельство", dict(карта=0, подтверждение=proof(k20, 2)), 21)
        say(2, "запрос итога", dict(карта=0, подтверждение=proof(k20, 2)))
        say(2, "итог", dict(карта=0, итог=proof(k20, 3), привязка=proof(k20, 1)), 23)
        say(2, "применение", dict(карта=0, подтверждение=proof(k20, 4)))
        for cls in (2, 3):
            say(cls, "PENDING", ["X", dict(op_id=x)], 7)
            say(cls, "STALE_MAP", dict(источник=s9, доказательство=prove(kv9, state, ["карта", {}])), 7)
        say(3, "подача", dict(карта=0, **body_r))
        say(3, "статус", dict(карта=0, запрос=S, op_id=x, expiry=i["expiry"], обращение=allow("обращение", core.request_bytes(G, S, x, i["expiry"]))))
        there = node_id(nodes["KA", 0][0].pub)
        for w in ("новый", "одна сторона"):
            m = dict(вид="чтение", алгоритм=1, genesis_id=G, кому=there, позиция=pos, срез=[w, {}])
            say(3, "чтение среза", dict(карта=0, чтение=m, разрешение=allow("чтение", read_bytes.put(m))), title=f"чтение среза, {w}")
        say(3, "ответ записью", proof(k20, 5), 30)
        say(3, "PENDING", ["срез", {}], 31, "PENDING, срез")
        five = [{n: v for n, v in prove(cash, money, k).items() if n in ("соседи", "конец")} for k, _ in cash]
        say(3, "срез", dict(источник=evidence(k20, 0)[0], позиция=pos, корни=money, остатки=five), 31)
        say(3, "отказ", "IDEMPOTENCY_CONFLICT", 32)
        say(4, "запрос истории", dict(комитет="KA", h=60))
        say(4, "история", ["блок", dict(блок=whole, сертификат=ka60["сертификат"])], 41)
        say(4, "история", ["нет", {"голова": 60}], 41, "истории нет")
        say(4, "запрос головы", dict(комитет="KA"))
        say(4, "голова", ["начало", {}], 43, "голова, начало")
        say(4, "голова", ["голова", {"источник": evidence(ka60, 0)[0]}], 43)
        say(4, "голова", ["не слежу", {}], 43, "голова, не слежу")
        reg = ["комитет", {"комитет": "KA"}]
        say(4, "запрос ключа", dict(комитет="REG", h=9, ключ=reg))
        say(4, "ключ", ["ключ", dict(источник=s9, доказательство=prove(kv9, state, reg))], 47)
        say(4, "ключ", ["нет", {"голова": 16}], 47, "ключа нет")
        nonce = text("nonce")
        for w in (["последняя точка", {}], ["точка", {"номер": 1}], ["время", {}], ["сеть стоит", {}]):
            say(4, "вопрос источнику", dict(число=nonce, вопрос=w), title=f"вопрос: {w[0]}")
        for asked, w in zip((["точка", {"номер": 1}], ["сеть стоит", {}], ["время", {}], ["точка", {"номер": 2}]), (["точка", {"номер": 1, "блок": reg16["id"]}], ["сеть стоит", {"номер": 1, "блок": reg16["id"], "время": t0 + 9_000_000}], ["время", {"время": t0 + 9_000_000}], ["нет такой точки", {"последняя": 1}])):
            m = dict(вид="источник", алгоритм=1, genesis_id=G, число=nonce, вопрос=asked, ответ=w)
            say(4, "ответ источника", dict(сообщение=m, подпись=spring.sign("источник", source_bytes.put(m))), 45, f"ответ: {w[0]}")
        say(4, "запрос точки назад", {"номер": 1})
        say(4, "точка", ["точка", {"подтверждение": proof(reg16, 1)}], 50)
        say(4, "точка", ["нет", {}], 50, "точки нет")
        say(5, "пересылаемые данные", dict(пересылка=3, данные="16030300020100"))
        home = nodes["KB", 0][1]
        m = dict(вид="адрес", алгоритм=1, genesis_id=G, ключ=home.pub.hex(), номер=1, срок=t0 + 604_800_000,
                 адреса=[["IPv4", {"ip": "c0000201", "порт": 29470}], ["IPv6", {"ip": "20010db8" + "00" * 11 + "01", "порт": 29470}], ["ретранслятор", {"узел": there}]])
        say(6, "запись адреса", dict(сообщение=m, подпись=home.sign("адрес", address_bytes.put(m))))
        say(6, "запрос пересылки", dict(сторона="к узлу", узел=node_id(home.pub), пересылка=3))
        say(6, "ответ о пересылке", "согласие", 60)
        long_, vote_ = Message(5).put({"wire_v": 1, "chain_id": "TESTNET", "метод": "пересылаемые данные", "номер": 1, "ответ на": None, "тело": dict(пересылка=3, данные="5a" * 20_000)}), bytes.fromhex(out["К1 голос"]["hex"])
        (p1, p2), (p3,) = cut(5, long_), cut(1, vote_)
        facts = {"ход реестра": path_of, "поток кусков": {"hex": (p1 + p3 + p2).hex(), "сообщения": [[n, len(m), hashlib.sha256(m).hexdigest()] for n, m in ((1, vote_), (5, long_))]}, "genesis ID": G, "ключ права A": a.pub.hex(), "право A": A, "ключ источника": spring.pub.hex(), "ключ узла KA 0": nodes["KA", 0][0].pub.hex(), "ID узла KA 0": there,
                 "ID точки 1": reg16["id"], "валидаторы": {f"{c} {e}": [k.pub.hex() for k in v] for (c, e), v in voters.items()}}
    note = "Испытательные образцы, TEST. Ключи получены из открытых затравок и не дают прав ни в одной сети. Описание: docs/d2/format-net.md."
    with open(SAMPLES, "w") as f:
        line = lambda v: json.dumps(v, ensure_ascii=False)
        f.write('{"о файле": ' + line(note) + ',\n"общее": ' + line(facts) + ',\n"образцы": {\n' + ",\n".join(line(n) + ": " + line(v) for n, v in out.items()) + "\n}}\n")
    print("образцов", len(out), "байт", sum(v["длина"] for v in out.values()))


def signatures(v, facts, G):
    """Все подписи внутри значения: назначение, ключ, сообщение, подпись."""
    team = lambda c, e, n: facts["валидаторы"][f"{c} {e}"][n]
    if isinstance(v, dict):
        if {"вид", "блок", "подписи"} <= set(v) or {"тип", "подписи"} <= set(v):
            for i, s in enumerate(v["подписи"]):
                yield s.get("вид") or v["вид"], team(v["комитет"], v["epoch"], s["номер"]), core.quorum_message(v, i), s["подпись"]
        if "сообщение" in v and "подпись" in v:
            m = v["сообщение"]
            kind = m["вид"]
            form = {"готовность": ready_bytes, "источник": source_bytes, "адрес": address_bytes, "предложение": core.proposal_bytes}.get(kind, core.vote_bytes)
            who = facts["ключ источника"] if kind == "источник" else m["ключ"] if kind == "адрес" else team(m["комитет"], m["epoch"], v["номер"])
            yield kind, who, form.put(m), v["подпись"]
        if "чтение" in v:
            yield "чтение", v["разрешение"]["ключ"], read_bytes.put(v["чтение"]), v["разрешение"]["подпись"]
        if "разрешение" in v and "намерение" in v:
            yield "действие", v["разрешение"]["ключ"], core.action_bytes(G, v["намерение"]), v["разрешение"]["подпись"]
            yield "обращение", v["обращение"]["ключ"], core.request_bytes(G, v["запрос"], core.make_op_id(G, v["намерение"]), v["намерение"]["expiry"]), v["обращение"]["подпись"]
        elif "обращение" in v:
            yield "обращение", v["обращение"]["ключ"], core.request_bytes(G, v["запрос"], v["op_id"], v["expiry"]), v["обращение"]["подпись"]
        for x in v.values():
            yield from signatures(x, facts, G)
    elif isinstance(v, list):
        if v[:1] == ["готовность"] and isinstance(v[1], dict) and "подписи" in v[1]:
            f = v[1]
            m = dict(вид="готовность", алгоритм=1, genesis_id=G, chain_id="TESTNET", комитет=f["комитет"], epoch=f["epoch"], rules_v=1, h=f["h"], план=f["номер"], блок=f["блок"], снимок=f["снимок"])
            for s in f["подписи"]:
                yield "готовность", team(f["комитет"], f["epoch"], s["номер"]), ready_bytes.put(m), s["подпись"]
        for x in v:
            yield from signatures(x, facts, G)


def verify_registry(v, root):
    """Ключ реестра со значением. Он лежит в служебном дереве, как «сжигание»."""
    need(core.committee_root(v["корни"]) == root, "корень другой")
    way = H("ключ", core.pair_key.put(v["ключ"]))
    node = H("лист", way, H("значение", core.pair_value[v["ключ"][0]].put(v["конец"][1])))
    for d in reversed(range(len(v["соседи"]))):
        n = bytes.fromhex(v["соседи"][d])
        node = H("узел", n, node) if core.bit(way, d) else H("узел", node, n)
    need(node.hex() == v["корни"]["служебное дерево"], "дерево не сошлось")


def check_tables():
    """AC-1: методы текста равны схеме, каждая строка A07 и A08 имеет метод или названное исключение."""
    doc = open(DOC, encoding="utf-8").read()
    rows_ = re.findall(r"^\| (\d+) \| ([^|]+) \| ([^|]+) \| (Да|Нет|Можно) \|", doc.split('<a id="methods"></a>')[1].split('<a id="k1"></a>')[0], re.M)
    classes = {"К2–К5, класс вопроса": "2345", "К2, К3, класс вопроса": "23"}
    got = {int(c): (n.strip(), classes.get(k, k.strip().lstrip("К")), r.lower()) for c, n, k, r in rows_}
    assert got == {c: m[:3] for c, m in METHODS.items()}, set(got.items()) ^ {(c, m[:3]) for c, m in METHODS.items()}
    where = {
        "a07-network.md": {"Приветствие": "класс 0", "Подтверждение выбранной пары": "класс 0", "Подача X": [50, 53, 55], "Статус X с T": [51, 53, 35], "Чтение среза": [52, 54],
            "Запрос подготовки со всей привязкой": [30], "Свидетельство PREPARED или отказ": [31], "Запрос итога": [32, 35], "Итог COMMIT или ABORT": [33], "Ответ о применении": [34],
            "«Все ли применили X?» и ответ D": "заняты 38, 39", "«Вне окна»": "занят 37", "Запрос истории с высоты и ответ": [70, 71],
            "Запрос последней точки или точки с названным номером, времени или заявления «сеть стоит» и ответ": [74, 75], "Запрос точек назад от названной и ответ": [76, 77], "Запрос головы и ответ": [72, 73],
            "Список частей и часть": "orvion-x09.15, коды 90–93", "Запись адреса": [110], "Запрос пересылки и ответ": [111, 112], "Пересылаемые данные": [94], "Сообщение консенсуса": list(range(10, 19)), "Перегрузка": [1]},
        "a08-consensus.md": {"Предложение": [10], "Предголос": [11], "Голос": [11], "Кворум предголосов": [12], "Сертификат раунда": [13], "Сертификат высоты": [14], "Запрос недостающего": [15, 16, 12],
            "Подпись готовности": [17], "Нарушение": [18]}}
    used = {36, 78, 79}                                          # STALE_MAP — ответ A09, ключ — вход по поздней точке (A07#start)
    for name, want in where.items():
        page = open(os.path.join(HERE, "../../../docs/d3", name), encoding="utf-8").read().split('<a id="messages"></a>')[1]
        table = page.split("| Сообщение |")[1].split("\n\n")[0]
        names = [r.split("|")[1].strip() for r in table.splitlines()[2:] if r.startswith("|")]
        assert names == list(want), (name, set(names) ^ set(want))
        used |= {c for v in want.values() if isinstance(v, list) for c in v}
    assert used == set(METHODS), used ^ set(METHODS)
    print("строк в таблицах A07 и A08:", sum(map(len, where.values())), "методов:", len(METHODS))


def check():
    check_tables()
    j = json.load(open(SAMPLES))
    facts, G = j["общее"], j["общее"]["genesis ID"]
    count = dict.fromkeys(("обрыв", "лишний байт", "порча байта", "принята порча", "пределы чисел", "коды", "длины списков", "подписи", "порча подписанного"), 0)
    values, places = {}, []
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
        edges = sorted({x + n for x, _ in marks for n in (0, 1) if x + n < len(b)} | {len(b) - 1})
        for n in range(len(b)) if len(b) < 1000 else edges[::1 + len(edges) // 400]:
            assert refused(read, t, b[:n]), (name, n)
            count["обрыв"] += 1
        near = sorted({m + n for m, _ in marks for n in range(9) if m + n < len(b)})
        step = lambda x, most: x[::1 + len(x) // most]
        for n in range(len(b)) if len(b) < 1000 else step(near, 1500) + step(list(range(len(b))), 300):
            bad = b[:n] + bytes([b[n] ^ 1]) + b[n + 1:]
            try:
                assert t.put(read(t, bad)) == bad, (name, n, "второй вид")
                count["принята порча"] += 1
            except Refuse:
                pass
            count["порча байта"] += 1
        for at, f in step(marks, 150):
            if isinstance(f, U):
                for x in {f.low - 1, f.high + 1, (1 << 8 * f.n) - 1}:
                    if 0 <= x < 1 << 8 * f.n and not f.low <= x <= f.high:
                        assert refused(read, t, b[:at] + x.to_bytes(f.n, "big") + b[at + f.n:], why="предел числа"), (name, at, x)
                        count["пределы чисел"] += 1
            elif isinstance(f, Code):
                for x in range(256):
                    if x not in f.by:
                        assert refused(read, t, b[:at] + bytes([x]) + b[at + 1:], why="код"), (name, at, x)
                        count["коды"] += 1
            else:
                for x in {f.high + 1, 2 ** 32 - 1} | ({f.low - 1} if f.low else set()):
                    assert refused(read, t, b[:at] + x.to_bytes(4, "big") + b[at + 4:], why="предел списка"), (name, at, x)
                    count["длины списков"] += 1

    # AC-3: подписи и каждое поле подписанных байтов
    seen, spoiled = set(), set()
    for name, v in values.items():
        for purpose, who, m, s in signatures(v, facts, G):
            if (m, s) in seen:
                continue
            seen.add((m, s))
            pk = bytes.fromhex(who)
            assert m[0] == P[purpose] and signed_by(pk, purpose, m, s), (name, purpose)
            count["подписи"] += 1
            if purpose in ("готовность", "адрес", "источник", "чтение") and purpose not in spoiled:
                spoiled.add(purpose)
                form = {"готовность": ready_bytes, "источник": source_bytes, "адрес": address_bytes, "чтение": read_bytes}[purpose]
                places.clear()
                starts, i = [], 0
                f = read(form, m)
                for n, t in form.fields:
                    starts.append(i); i += len(t.put(f[n]))
                assert i == len(m)
                for n in starts + [len(m) - 1]:                  # первый байт каждого поля: назначение, алгоритм, genesis ID, …
                    assert not signed_by(pk, purpose, m[:n] + bytes([m[n] ^ 1]) + m[n + 1:], s), (purpose, n)
                    count["порча подписанного"] += 1
                for other in set(P) & {"голос", "готовность", "адрес", "источник", "чтение", "обращение"} - {purpose}:
                    assert not signed_by(pk, purpose, m, s, core.ctx(other)), (purpose, other)
                assert not signed_by(pk, purpose, m, s, core.ctx(purpose)[:-1] + b"\2")
    assert spoiled == {"готовность", "адрес", "источник", "чтение"}

    # Связи: genesis ID, ID узла, пути и ключи
    g = values["genesis"]
    raw = genesis.put(g)
    assert H("genesis", raw).hex() == G and node_id(bytes.fromhex(facts["ключ узла KA 0"])) == facts["ID узла KA 0"]
    def confirmations(v):
        if isinstance(v, dict):
            if {"источник", "путь"} <= set(v) and isinstance(v["источник"], dict):
                yield v
            for x in v.values():
                yield from confirmations(x)
        elif isinstance(v, list):
            for x in v:
                yield from confirmations(x)
    ways = [c for v in values.values() for c in confirmations(v)]
    for c in ways:
        core.verify_path(c["источник"], c["путь"])
    stale, slice_ = values["К2 STALE_MAP"]["тело"], values["К3 срез"]["тело"]
    verify_registry(stale["доказательство"], stale["источник"]["заголовок"]["корень"])
    for n, p in zip(FIVE, slice_["остатки"]):
        core.verify_key({"версия": 1, "ключ": ["остаток", {"позиция": slice_["позиция"], "имя": n}], "корни": slice_["корни"], **p}, slice_["источник"]["заголовок"]["корень"])
    for n in ("карта", "реестр", "комитет KA", "комитет KB", "комитет REG", "план KA"):
        v = values[f"доказательство: {n}"]
        verify_registry(v, stale["источник"]["заголовок"]["корень"])
        assert v["соседи"] and refused(verify_registry, {**v, "соседи": v["соседи"][1:]}, stale["источник"]["заголовок"]["корень"])
    got = values["К4 ключ"]["тело"][1]
    verify_registry(got["доказательство"], got["источник"]["заголовок"]["корень"])
    # Состояние реестра из genesis и записей: корень каждой высоты
    state, plans, roots_ = first_state(g, G), {}, {}
    for s in facts["ход реестра"]:
        for n in s["записи"]:
            state = apply(state, g["реестр"], s["высота"], s["время"], *values[n]["содержание"], plans)
        roots_[s["высота"]] = core.committee_root(registry_root(state))
        assert roots_[s["высота"]] == s["корень"], s["высота"]
    seen_ = {h["h"]: h["корень"] for h in (c["источник"]["заголовок"] for c in ways) if h["комитет"] == "REG"} | {9: stale["источник"]["заголовок"]["корень"]}
    assert {9, 16} <= set(seen_) and all(roots_[h] == r for h, r in seen_.items())
    # AC-6: состав плана следует из genesis, замена меняет genesis ID
    for n, c in (("запись PLAN", "KA"), ("запись PLAN реестра", "REG")):
        f = values[n]["содержание"][1]
        assert f["состав"] == next(p["состав"] for p in g["планы"] if (p["вид"], p["комитет"], p["номер"]) == (f["вид"], c, f["номер"]))
    for n in range(len(g["планы"])):
        other = copy.deepcopy(g)
        other["планы"][n]["состав"][0]["вес"] += 1
        assert H("genesis", genesis.put(other)).hex() != G
    wrong = 0
    def broken(change):
        nonlocal wrong
        v = copy.deepcopy(g)
        change(v)
        assert refused(genesis.put, v), change
        wrong += 1
    for change in (lambda v: v["комитеты"].reverse(), lambda v: v["карта"].pop(), lambda v: v["карта"][0].update(комитет="REG"), lambda v: v["карта"][0].update(комитет="KZ"), lambda v: v.update(реестр="KZ"),
                   lambda v: v["карта"][1].update(начало="01" + "81" + "00" * 31), lambda v: v["остатки"].reverse(), lambda v: v["остатки"][0].update(сумма=MAX), lambda v: v["планы"].reverse(),
                   lambda v: v["комитеты"][0]["состав"].pop(), lambda v: v["комитеты"][0]["состав"][1].update({"ключ голоса": v["комитеты"][0]["состав"][0]["ключ голоса"]}),
                   lambda v: v["комитеты"][0]["состав"][1].update({"ключи узлов": v["комитеты"][0]["состав"][0]["ключи узлов"]}), lambda v: v["комитеты"][0]["состав"][0].update(вес=MAX)):
        broken(change)
    # Класс, «ответ на», вид записи, порядок нарушения
    for name, v in values.items():
        kind = j["образцы"][name]["вид"]
        if kind.startswith("сообщение"):
            b = bytes.fromhex(j["образцы"][name]["hex"])
            allowed, reply = METHODS[Message.names.of[v["метод"]]][1:3]
            for c in range(1, 7):
                assert (str(c) in allowed) or refused(read, Message(c), b, why="класс"), name
            if reply != "можно":
                assert refused(Message(int(kind[-1])).put, {**v, "ответ на": None if reply == "да" else 1}, why="ответ на"), name
    m = values["К2 подготовка"]
    assert refused(Message(2).put, {**m, "метод": "применение"}, why="вид записи") and refused(Message(1).put, {**values["К1 сертификат высоты"], "метод": "кворум предголосов"}, why="вид набора")
    v = copy.deepcopy(values["К2 итог"])
    v["тело"]["привязка"]["путь"]["запись"]["содержание"][1]["привязка"]["op_id"]["связь"] = "00" * 32
    assert refused(Message(2).put, v, why="связь полей")
    v = values["К1 нарушение, голоса"]
    f = v["тело"][1]
    for bad in (dict(первое=f["второе"], второе=f["первое"]), dict(первое=f["первое"], второе=f["первое"]), dict(первое={**f["первое"], "номер": 3}, второе=f["второе"])):
        assert refused(Message(1).put, {**v, "тело": ["голоса", bad]}, why="связь полей")

    # AC-4: пределы класса и куски
    for c, most in LIMIT.items():
        zeros = bytes(most)
        joiner, got = Joiner(), None
        for p in cut(c, zeros):
            assert len(p) <= 16_384
            got = joiner.feed(In(p))
        assert got == (c, zeros)
        joiner = Joiner()
        assert refused(joiner.feed, In(bytes([c, 1]) + (most + 1).to_bytes(4, "big") + PIECE.to_bytes(2, "big") + bytes(PIECE)), why="предел класса") and joiner.taken == 0 and not joiner.open
        assert refused(lambda: list(cut(c, zeros + b"\0")), why="предел класса")
    big, small = list(cut(5, bytes(40_000))), list(cut(1, b"abc"))
    joiner = Joiner()
    assert [joiner.feed(In(p)) for p in (big[0], small[0], big[1], big[2])] == [None, (1, b"abc"), None, (5, bytes(40_000))]
    for bad in ((big[0], big[0]), (big[1],), (big[0], big[2]), (small[0], big[1]), (bytes([7]) + small[0][1:],), (small[0][:1] + b"\3" + small[0][2:],), (bytes([5, 1]) + (0).to_bytes(4, "big") + b"\0\0",), (small[0][:-1],)):
        joiner = Joiner()
        assert refused(lambda: [joiner.feed(In(p)) for p in bad]), bad
    flow, joiner, got = In(bytes.fromhex(facts["поток кусков"]["hex"])), Joiner(), []
    while flow.i < len(flow.b):
        if m := joiner.feed(flow):
            read(Message(m[0]), m[1])
            got.append([m[0], len(m[1]), hashlib.sha256(m[1]).hexdigest()])
    assert got == facts["поток кусков"]["сообщения"] and not joiner.open
    # R-8: самый большой ответ «история» при составе 16 и при 100
    long = "K" * 32
    hd = {**values["К4 история"]["тело"][1]["блок"]["заголовок"], "chain_id": long, "комитет": long}
    q = values["К1 сертификат высоты"]["тело"]
    size = lambda n: (len(Message(4).head.put({"wire_v": 1, "chain_id": long, "метод": "история", "номер": 1, "ответ на": 1})) + 1 + core.BLOCK_MAX
                      + len(quorum.put({**q, "chain_id": long, "комитет": long, "подписи": [{"номер": k, "подпись": q["подписи"][0]["подпись"]} for k in range(n)]})))
    text_size = int(re.search(r"конверт дают ([\d ]+) байт", open(DOC, encoding="utf-8").read())[1].replace(" ", ""))
    assert size(16) == text_size <= LIMIT[4] < size(100), (size(16), text_size, size(100))
    offer = len(Message(1).head.put({"wire_v": 1, "chain_id": long, "метод": "предложение", "номер": 1, "ответ на": None})) + core.BLOCK_MAX + 3600
    assert offer < LIMIT[1]
    # Наибольшие тела К3 и состав: 16 подписей, метки по 32, 1 024 строки, 256 соседей
    team = values["genesis"]["комитеты"][0]["состав"][0]
    wide = len(lab.put(long))
    src = len(header.put(hd)) + len(quorum.put({**q, "chain_id": long, "комитет": long, "подписи": [{"номер": k, "подпись": q["подписи"][0]["подпись"]} for k in range(16)]}))
    envelope = 2 + wide + 1 + 8 + 9
    near = 4 + 256 * 32
    most = {"срез": envelope + src + 33 + 4 + 1024 * 98 + 32 + 5 * (near + 1 + 64),
            "STALE_MAP": envelope + src + 2 + 1 + 36 + near + 1 + 8 + 4 + 1024 * (66 + wide),
            "состав": 4 + 16 * (wide + 1 + 1952 + 4 + 4 * 1952 + 8)}
    assert len(validator.put({**team, "оператор": long, "ключи узлов": [team["ключи узлов"][0]] * 4})) * 16 + 4 == most["состав"]
    assert max(most["срез"], most["STALE_MAP"]) <= LIMIT[3] and most["состав"] + src + near < LIMIT[4]
    print("наибольшие:", *(f"{k} {v}" for k, v in most.items()))
    print("образцов", len(values), "путей", len(ways), "неверных genesis", wrong)
    print(*(f"{k}: {v}" for k, v in count.items()), sep="\n")
    print("ответ «история»: состав 16 —", size(16), "байт, состав 100 —", size(100), "байт")
    print("все проверки прошли")


if __name__ == "__main__":
    {"make": make, "check": check}[sys.argv[1]]()
