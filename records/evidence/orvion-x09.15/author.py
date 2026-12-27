"""Программа автора для docs/d2/format-move.md: перенос диапазона, итоги окна, снимок, образцы и проверки.

python3 author.py make   — собрать образцы заново (подписи делает openssl 3.5 или новее)
python3 author.py check  — прочитать образцы, испортить их, пройти историю целиком и от снимка
Схемы взяты из программ автора orvion-x09.5 и orvion-x09.12. Ключи, genesis, суммы и нагрузка испытательные, TEST.
"""
import copy, hashlib, importlib.util, json, os, re, sys, tempfile

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "../orvion-x09.5"))
import author as core
spec = importlib.util.spec_from_file_location("net", os.path.join(HERE, "../orvion-x09.12/author.py"))
net = importlib.util.module_from_spec(spec)
spec.loader.exec_module(net)
from author import (Code, Fix, H, In, Key, List, MAX, Option, Rec, Refuse, U, Var, alg, ascending, b32, index, lab, need, nothing, num,
                    place, pos_num, position, read, refused, right, short, sig, signed_by, ver)

DOCS = os.path.join(HERE, "../../../docs")
DOC, SAMPLES = os.path.join(DOCS, "d2/format-move.md"), os.path.join(DOCS, "d2/format-move-samples.json")
core.P.update({"снимок": 0x23, "часть": 0x24, "снимок сверен": 0x89, "готовность к переносу": 0x8A, "копия проверена": 0x8B})
PART, PARTS = 983_040, 16_384
ZERO = "00" * 32
WINDOW = 60_000
edge = Fix(33)
J = lambda v: json.dumps(v, ensure_ascii=False, sort_keys=True)

# План вида 2, genesis с планами переноса
for kinds in (net.plan_kind,):
    kinds.by[2], kinds.of["перенос"] = "перенос", 2
within = lambda v: v["начало"] < v["конец"]


class Plan:
    """Поля после кода вида зависят от вида. Байты вида 1 прежние."""
    kinds = {"смена состава": Rec(("комитет", lab), ("epoch", pos_num), ("номер", pos_num), ("состав", net.committee)),
             "перенос": Rec(("комитет", lab), ("номер", pos_num), ("действие", Code(деление=1, объединение=3)), ("прежний", lab), ("начало", edge), ("конец", edge),
                            ("карта", num), ("h", pos_num), ("состав", Option(net.committee)), rule=lambda v: within(v) and v["комитет"] != v["прежний"])}

    def put(self, v):
        return net.plan_kind.put(v["вид"]) + self.kinds[v["вид"]].put({k: x for k, x in v.items() if k != "вид"})

    def get(self, s):
        kind = net.plan_kind.get(s)
        return {"вид": kind, **self.kinds[kind].get(s)}


def whole_genesis(v):
    """Комитет плана переноса — новая метка: она стоит в планах вида 2 один раз и не из «комитетов»."""
    names = [x["комитет"] for x in v["комитеты"]]
    new = [x["комитет"] for x in v["планы"] if x["вид"] == "перенос"]
    return (v["реестр"] in names and all(x["комитет"] in names and x["комитет"] != v["реестр"] for x in v["карта"])
            and net.unique(names + new) and all(x["вид"] == "перенос" or x["комитет"] in names + new for x in v["планы"]) and sum(x["сумма"] for x in v["остатки"]) <= MAX)


net.genesis.rule = whole_genesis
core.content.cases["PLAN"] = Plan()

# Записи роли
ground = core.ground
totals = Rec(("окно", num), ("ресурс", Code("байты", "единицы")), ("занято", num), ("доступно", pos_num),
             ("вклады", List(Rec(("начало", edge), ("вклад", num)), 1024, 0, ascending(lambda x: x["начало"]))), ("контракт", Code(нет=0)),
             ("группа", Option(Rec(("позиция", position), ("вес", num)))), ("делить", Option(Rec(("начало", edge), ("конец", edge), ("вклад", pos_num), rule=within))),
             rule=lambda v: v["занято"] <= v["доступно"] and sum(x["вклад"] for x in v["вклады"]) <= v["занято"] and (v["группа"] is None or v["группа"]["вес"] <= v["занято"])
             and (v["делить"] is None or v["делить"]["вклад"] <= sum(x["вклад"] for x in v["вклады"])))
why = Var(**{"горячий ключ": (1, Rec(("позиция", position), ("вес", pos_num), ("занято", pos_num), rule=lambda v: v["вес"] <= v["занято"])),
             "нет диапазона": (2, nothing), "отложено": (3, nothing), "причины больше нет": (4, nothing)})
shift = Var(плюс=(1, num), минус=(2, pos_num))
net.extend(core.content,
    MAP=(20, Rec(("номер", pos_num), ("карта", pos_num), ("граница", ground), ("G", pos_num), ("снимок", b32))),
    MOVE_CANCEL=(21, Rec(("номер", pos_num))),
    WINDOW=(22, Rec(("комитет", lab), ("h", pos_num), ("итоги", totals), ("источник", ground))),
    NOPLAN=(23, Rec(("комитет", lab), ("окно", num), ("причина", why))),
    COPIES=(24, Rec(("номер", pos_num), ("снимок", b32), ("переход", ground))),
    SHUT=(25, Rec(("номер", pos_num), ("план", ground), ("начало", edge), ("конец", edge), rule=within)),
    BORDER=(26, Rec(("номер", pos_num), ("закрытие", ground), ("G", pos_num), ("снимок", b32))),
    MOVED=(27, Rec(("номер", pos_num), ("карта", pos_num), ("запись карты", ground), ("граница", ground), ("G", pos_num))),
    REOPEN=(28, Rec(("номер", pos_num), ("отмена", ground))),
    WINDOW_END=(29, Rec(("итоги", totals))),
    OPEN=(30, Rec(("номер", pos_num), ("карта", pos_num), ("запись карты", ground), ("начало", edge), ("конец", edge), ("сдвиг", shift), ("снимок", b32), rule=within)))

# Подписи и входы
checked_bytes = Rec(("вид", Code(**{"снимок сверен": 0x89})), ("алгоритм", alg), *place, ("план", pos_num), ("h", pos_num), ("снимок", b32))
moving_bytes = Rec(("вид", Code(**{"готовность к переносу": 0x8A})), ("алгоритм", alg), *place, ("план", pos_num), ("h", pos_num), ("блок", b32), ("снимок", b32))
copy_bytes = Rec(("вид", Code(**{"копия проверена": 0x8B})), ("алгоритм", alg), *place, ("план", pos_num), ("снимок", b32))
FORMS = {"снимок сверен": checked_bytes, "готовность к переносу": moving_bytes, "копия проверена": copy_bytes}
said = lambda form: Rec(("сообщение", form), ("номер", index), ("подпись", sig))
team_signs = ("подписи", List(Rec(("номер", index), ("подпись", sig)), 100, 1, core.by_index))
net.extend(core.given, **{
    "снимок сверен": (17, Rec(("комитет", lab), ("epoch", num), ("номер", pos_num), ("h", pos_num), ("снимок", b32), ("алгоритм", alg), team_signs)),
    "готовность к переносу": (18, Rec(("комитет", lab), ("epoch", num), ("номер", pos_num), ("h", pos_num), ("блок", b32), ("снимок", b32), ("алгоритм", alg), team_signs)),
    "копии проверены": (19, Rec(("номер", pos_num), ("снимок", b32), ("алгоритм", alg),
        ("подписи", List(Rec(("комитет", lab), ("epoch", num), ("номер", index), ("подпись", sig)), 16, 2, ascending(lambda x: (lab.put(x["комитет"]), x["номер"]))))))})

# Снимок
scope = Var(комитет=(1, nothing), диапазон=(2, Rec(("начало", edge), ("конец", edge), rule=within)))
OF_X = ("BIND", "PREPARE", "REFUSE", "EVIDENCE", "RESULT", "APPLY")


class Of:
    """Запись роли одного из названных видов."""
    def __init__(self, *kinds):
        self.kinds = kinds

    def put(self, v):
        need(v["содержание"][0] in self.kinds, "вид записи")
        return core.record.put(v)

    def get(self, s):
        v = core.record.get(s)
        need(v["содержание"][0] in self.kinds, "вид записи")
        return v


spot = [("h", pos_num), ("место", U(4, 0, 65534))]
element_key = Var(**{n: (c, core.pair_key.cases[n]) for c, n in core.pair_key.code.by.items()}, диапазон=(32, Rec(("начало", edge))), операция=(33, Rec(("op_id", core.op_id))),
                  запрос=(34, Rec(("запрос", core.request_key))), служебная=(35, Rec(("seq", pos_num))))
element_value = {**core.pair_value, "диапазон": Rec(("конец", edge), ("сдвиг", shift)),
    "операция": Rec(("получатель", b32), ("записи", List(Rec(*spot, ("запись", Of(*OF_X))), 8, 1, ascending(lambda x: (lab.put(x["запись"]["owner"]), x["запись"]["seq"]))))),
    "запрос": Var(привязка=(1, Rec(("op_id", core.op_id))), запись=(2, Rec(*spot, ("запись", Of("LINK", "DENY", "READ"))))),
    "служебная": Rec(*spot, ("время", net.time_), ("запись", Of("PLAN", "READY", "MAP", "MOVE_CANCEL", "COPIES", "WINDOW", "NOPLAN", "FREEZE", "SHUT", "BORDER", "MOVED", "REOPEN", "OPEN")))}
count_parts = lambda n: -(-n // PART)
head = Rec(("версия", ver), ("genesis_id", b32), ("chain_id", lab), ("комитет", lab), ("epoch", num), ("rules_v", ver), ("h", pos_num), ("through", pos_num), ("карта", num),
           ("область", scope), ("корни", core.roots), ("элементов", pos_num), ("байт", U(8, 1, PART * PARTS)), ("части", List(b32, PARTS, 1)), rule=lambda v: len(v["части"]) == count_parts(v["байт"]))
part_hash = lambda n, d: H("часть", n.to_bytes(4, "big"), d).hex()
head_hash = lambda v: H("снимок", head.put(v)).hex()
at_of = lambda right_: "01" + right_


def key_place(kind, f):
    """Позиция ключа корня или «служебное»."""
    return position.put(f["позиция"]).hex() if kind in ("остаток", "израсходован") else None


def record_place(op, r):
    kind, f = r["содержание"]
    return at_of(op["получатель"]) if f.get("сторона") == "получатель" and kind in ("PREPARE", "REFUSE", "APPLY") else position.put(op["op_id"]["позиция"]).hex()


def roots_of(pairs, ranges):
    """Корни комитета из пар (ключ, значение) и диапазонов."""
    tree = lambda kv: core.state_tree([core.pair(k, v) for k, v in kv]).hex()
    return {"строки": [{"начало": a, "конец": b, "корень": tree([p for p in pairs if (w := key_place(*p[0])) and a <= w < b])} for a, (b, _) in sorted(ranges.items())],
            "служебное дерево": tree([p for p in pairs if key_place(*p[0]) is None])}


signed_number = lambda v: v[1] if v[0] == "плюс" else -v[1]
to_shift = lambda n: ["плюс", n] if n >= 0 else ["минус", -n]


def cut_rows(rows, a, b, owner):
    """Строки карты после перехода [a, b) к owner."""
    out = []
    for r in rows:
        if r["начало"] <= a and b <= r["конец"]:
            out += [x for x in ({**r, "конец": a}, dict(начало=a, конец=b, комитет=owner), {**r, "начало": b}) if x["начало"] < x["конец"]]
        else:
            out.append(r)
    return out


class Node:
    """Состояние комитета: ключи корня, диапазоны, X, запросы и нужные служебные записи."""
    def __init__(self, g, G, c):
        self.c, self.g, self.G, self.reg = c, g, G, c == g["реестр"]
        self.pairs, self.ranges, self.ops, self.asked, self.service = {}, {}, {}, {}, []
        self.card = self.h = self.through = self.epoch = 0
        if self.reg:
            for k, v in net.first_state(g, G):
                self.pairs[J(k)] = [k, v]
        else:
            self.set(["сжигание", {}], 0)
            for r in g["карта"]:
                if r["комитет"] == c:
                    self.ranges[r["начало"]] = [r["конец"], 0]
            for x in g["остатки"]:
                if self.leads(at_of(x["право"])):
                    self.right(x["право"], x["сумма"])

    leads = lambda self, w: any(a <= w < b for a, (b, _) in self.ranges.items())
    get = lambda self, *k: self.pairs[J(list(k))][1]

    def set(self, k, v):
        self.pairs[J(k)] = [k, v]

    def right(self, r, free=0):
        for n in net.FIVE:
            self.pairs.setdefault(J(["остаток", {"позиция": {"код": 1, "право": r}, "имя": n}]), [["остаток", {"позиция": {"код": 1, "право": r}, "имя": n}], free if n == "free" else 0])

    def move(self, r, **add):
        for n, x in add.items():
            p = self.pairs[J(["остаток", {"позиция": {"код": 1, "право": r}, "имя": n}])]
            p[1] += x
            assert p[1] >= 0

    def roots(self):
        return roots_of(list(self.pairs.values()), self.ranges)

    def owner_of(self, c):
        return [r for r in self.get("карта", {})["строки"] if r["комитет"] == c]

    # Блок: h, время, прежний, epoch, записи. snapshots — снимки границ для OPEN
    def apply(self, b, snapshots=()):
        assert b["h"] == self.h + 1 and b["epoch"] >= self.epoch
        self.h, self.epoch = b["h"], b["epoch"]
        if self.reg:                                             # начало комитета, который создал план прежнего блока
            for k, v in self.pairs.values():
                if k[0] == "комитет" and v["начало"] == ZERO:
                    v["начало"] = b["прежний"]
        for i, r in enumerate(b["записи"]):
            self.through = r["seq"]
            kind, f = r["содержание"]
            here = dict(h=b["h"], место=i, запись=r)
            if kind in OF_X:
                self.on_x(kind, f, here)
            elif kind in ("LINK", "DENY", "READ"):
                self.asked[J(f["запрос"])] = [f["запрос"], ["запись", here]]
            elif kind != "HEIGHT":
                (self.on_registry if self.reg else self.on_committee)(kind, f, b, {**here, "время": b["время"]}, snapshots)
        if self.reg:
            self.service = self.needed()

    def on_x(self, kind, f, here):
        bound = f.get("привязка")
        x = bound["op_id"] if bound else f["op_id"]
        if bound:
            self.ops.setdefault(J(x), dict(op_id=x, получатель=bound["намерение"]["recipient"], записи=[]))
        op = self.ops[J(x)]                                      # APPLY без подготовки берёт получателя из входа; в образцах такого нет
        op["записи"].append(here)
        a, b = x["позиция"]["право"], op["получатель"]
        if kind == "BIND":
            self.asked[J(f["запрос"])] = [f["запрос"], ["привязка", {"op_id": x}]]
        elif kind == "PREPARE" and f["сторона"] == "отправитель":
            self.move(a, free=-f["сумма"], reserved=f["сумма"])
        elif kind == "APPLY":
            what, m = f["проводка"]
            if what == "списание":
                self.move(a, reserved=-m["released"], accrued_fee=m["accrued"])
                self.set(["сжигание", {}], self.get("сжигание", {}) + m["burned"])
                intent = next(r["запись"]["содержание"][1]["привязка"]["намерение"] for r in op["записи"] if r["запись"]["содержание"][0] == "PREPARE")
                self.set(["израсходован", {"позиция": x["позиция"], "replay_key": intent["replay_key"]}], x)
            elif what == "зачисление":
                self.right(b); self.move(b, free=m["amount"])
            elif what == "возврат":
                self.move(a, free=m["amount"], reserved=-m["amount"])

    def on_committee(self, kind, f, b, here, snapshots):
        def mine(k):
            found = [x for x in self.fields(k) if x["номер"] == f["номер"]]
            need(found, "нет записи " + k)
            return found[0]
        if kind == "WINDOW_END" or kind == "CLOSE":
            return
        done = {x["номер"] for k in ("MOVED", "REOPEN", "OPEN") for x in self.fields(k)}
        need(f["номер"] not in done, "номер закончен")               # старый сертификат годен, но второй раз запись неверна
        if kind == "SHUT":
            need(not self.fields("SHUT") and any(a <= f["начало"] and f["конец"] <= e for a, (e, _) in self.ranges.items()), "диапазон")
        if kind in ("SHUT", "BORDER"):
            if kind == "BORDER":
                need(not any(x["номер"] == f["номер"] for x in self.fields("BORDER")), "граница уже есть")
                assert f["G"] == b["h"] + next(d for a, (e, d) in self.ranges.items() if a <= mine("SHUT")["начало"] < e)
            self.service.append(here)
        elif kind in ("MOVED", "REOPEN"):
            if kind == "MOVED":
                self.card = f["карта"]
                self.drop(mine("SHUT")["начало"], mine("SHUT")["конец"])
            if kind == "MOVED":
                mine("BORDER")
            self.service = [s for s in self.service if s["запись"]["содержание"][1]["номер"] != f["номер"]] + [here]
        elif kind == "OPEN":
            self.card = f["карта"]
            top, elements = snapshots[f["снимок"]]
            assert top["область"] == ["диапазон", {"начало": f["начало"], "конец": f["конец"]}]
            self.take(elements)
            self.ranges[f["начало"]][1] = signed_number(f["сдвиг"])
            self.service.append(here)

    def drop(self, a, b):
        """L отдал [a, b): данные уходят, соседние куски остаются отдельными диапазонами."""
        inside = lambda w: w is not None and a <= w < b
        if list(self.ranges) == [a] and self.ranges[a][0] == b:
            self.set(["сжигание", {}], 0)
        self.pairs = {n: p for n, p in self.pairs.items() if not inside(key_place(*p[0]))}
        for op in self.ops.values():
            op["записи"] = [r for r in op["записи"] if not inside(record_place(op, r["запись"]))]
        self.ops = {n: op for n, op in self.ops.items() if op["записи"]}
        self.asked = {n: q for n, q in self.asked.items() if not inside(position.put(q[0]["request_id"]["позиция"]).hex())}
        start = next(x for x, (e, _) in self.ranges.items() if x <= a and b <= e)
        end, d = self.ranges.pop(start)
        self.ranges.update({x: [e, d] for x, e in ((start, a), (b, end)) if x < e})

    def take(self, elements):
        """Элементы снимка входят в состояние. То же и при восстановлении, и при открытии диапазона."""
        for (kind, f), v in elements:
            if kind == "диапазон":
                self.ranges[f["начало"]] = [v["конец"], signed_number(v["сдвиг"])]
            elif kind == "операция":
                op = self.ops.setdefault(J(f["op_id"]), dict(op_id=f["op_id"], получатель=v["получатель"], записи=[]))
                op["записи"] = op["записи"] + copy.deepcopy(v["записи"])
            elif kind == "запрос":
                self.asked[J(f["запрос"])] = [f["запрос"], copy.deepcopy(v)]
            elif kind == "служебная":
                self.service.append(copy.deepcopy(v))
            elif kind == "сжигание":
                self.set([kind, f], v + (self.get("сжигание", {}) if J([kind, f]) in self.pairs else 0))
            else:
                self.set([kind, f], copy.deepcopy(v))

    # Реестр
    records = lambda self, kind: [s for s in self.service if s["запись"]["содержание"][0] == kind]
    fields = lambda self, kind: [s["запись"]["содержание"][1] for s in self.records(kind)]
    move_plan = lambda self, p: next(f for f in self.fields("PLAN") if f["вид"] == "перенос" and f["номер"] == p)

    def on_registry(self, kind, f, b, here, _):
        state = lambda c, **v: self.set(["план", {"комитет": c}], {**(self.get("план", {"комитет": c}) if J(["план", {"комитет": c}]) in self.pairs else {}), **v, "высота": b["h"]})
        kv = lambda: [(k, v) for k, v in self.pairs.values()]
        open_ = {x["номер"] for x in self.fields("PLAN") if x["вид"] == "перенос"} - {x["номер"] for k in ("MAP", "MOVE_CANCEL") for x in self.fields(k)}
        need(kind not in ("MAP", "MOVE_CANCEL") or f["номер"] in open_, "номер закончен")
        need(kind != "COPIES" or f["номер"] in self.uncopied(), "проверка копий")
        need(kind != "WINDOW" or (f["комитет"], f["итоги"]["окно"]) not in {(x["комитет"], x["итоги"]["окно"]) for x in self.fields("WINDOW")}
             and J(["комитет", {"комитет": f["комитет"]}]) in self.pairs and b["время"] <= self.g["время"] + (f["итоги"]["окно"] + 3) * WINDOW, "окно")
        need(kind != "PLAN" or f["вид"] != "перенос" or plan_fault(self, f) is None, "план")
        self.service.append(here)
        if kind == "PLAN" and f["вид"] == "перенос":
            if f["состав"] is not None:
                self.set(["комитет", {"комитет": f["комитет"]}], dict(epoch=0, состав=f["состав"], начало=ZERO, время=b["время"], первая=1, снимок=None))
            for c in (f["комитет"], f["прежний"]):
                state(c, вид="перенос", номер=f["номер"], состояние="план")
        elif kind == "MAP":
            p = self.move_plan(f["номер"])
            card = self.get("карта", {})
            assert f["карта"] == card["номер"] + 1
            self.set(["карта", {}], dict(номер=f["карта"], строки=cut_rows(card["строки"], p["начало"], p["конец"], p["комитет"])))
            self.card = f["карта"]
            for c in (p["комитет"], p["прежний"]):
                state(c, состояние="передан")
        elif kind == "MOVE_CANCEL":
            p = self.move_plan(f["номер"])
            for c in (p["комитет"], p["прежний"]):
                state(c, состояние="отменён")
            if p["состав"] is not None:
                self.dissolve(p["комитет"])
        elif kind == "COPIES":
            old = self.move_plan(f["номер"])["прежний"]
            if not self.owner_of(old) and not any(self.move_plan(p)["прежний"] == old for p in self.uncopied()):
                self.dissolve(old)
        elif kind in ("PLAN", "READY", "HANDOVER", "POINT", "FREEZE", "CANCEL"):     # правила orvion-x09.12 без изменений
            plans = {x["комитет"]: x for x in self.fields("PLAN") if x["вид"] == "смена состава"}
            self.pairs = {J(k): [k, v] for k, v in net.apply(kv(), self.c, b["h"], b["время"], kind, f, plans)}

    def dissolve(self, c):
        for k in ("комитет", "план"):
            self.pairs.pop(J([k, {"комитет": c}]))

    def uncopied(self):
        return {f["номер"] for f in self.fields("MAP")} - {f["номер"] for f in self.fields("COPIES")}

    def needed(self):
        """Какие записи реестра остаются в снимке: docs/d2/format-move.md#service."""
        alive = [k[1]["комитет"] for k, _ in self.pairs.values() if k[0] == "комитет"]
        moves = [f for f in self.fields("PLAN") if f["вид"] == "перенос"]
        ends = [s["запись"]["содержание"][1]["номер"] for s in self.service if s["запись"]["содержание"][0] in ("MAP", "MOVE_CANCEL")]
        want = {f["номер"] for f in moves} - set(ends) | self.uncopied() | {max((f["номер"] for f in moves), default=0)}
        for c in alive:
            of = [p for p in ends if c in (self.move_plan(p)["комитет"], self.move_plan(p)["прежний"])]
            want |= set(of[-1:])
        def last(kind, c, good=lambda f: True):
            return [s for s in self.records(kind) if s["запись"]["содержание"][1]["комитет"] == c and good(s["запись"]["содержание"][1])][-1:]
        keep = [s for s in self.service if s["запись"]["содержание"][0] in ("MAP", "MOVE_CANCEL", "COPIES") and s["запись"]["содержание"][1]["номер"] in want]
        keep += [s for s in self.records("PLAN") if s["запись"]["содержание"][1]["вид"] == "перенос" and s["запись"]["содержание"][1]["номер"] in want]
        frozen = self.get("реестр", {})["заморозка"]
        keep += [s for s in self.records("FREEZE") if s["h"] == frozen]
        for c in alive:
            keep += last("PLAN", c, lambda f: f["вид"] == "смена состава")
            plan = self.pairs.get(J(["план", {"комитет": c}]), [None, {}])[1]
            keep += last("READY", c) if plan.get("вид") == "смена состава" and plan["состояние"] == "готовность" else []
            keep += sorted((s for s in self.records("WINDOW") if s["запись"]["содержание"][1]["комитет"] == c), key=lambda s: s["запись"]["содержание"][1]["итоги"]["окно"])[-10:]
            given = [s["запись"]["seq"] for s in self.records("PLAN") if s["запись"]["содержание"][1]["вид"] == "перенос" and s["запись"]["содержание"][1]["прежний"] == c]
            keep += [s for s in last("NOPLAN", c) if s["запись"]["seq"] > max(given, default=0)]
        return sorted(keep, key=lambda s: s["запись"]["seq"])

    def snapshot(self, area=None):
        """Элементы, голова и части. area — [начало, конец] или весь комитет."""
        inside = lambda w: area is None or area[0] <= w < area[1]
        out = []
        whole = area is None or (len(self.ranges) == 1 and self.ranges.get(area[0], [0])[0] == area[1])
        for k, v in self.pairs.values():
            w = key_place(*k)
            if w is not None and inside(w) or w is None and area is None:
                out.append([k, v])
            elif k[0] == "сжигание":
                out.append([k, v if whole else 0])
        for a, (b, d) in self.ranges.items():
            if area is None or a <= area[0] and area[1] <= b:
                out.append([["диапазон", {"начало": area[0] if area else a}], {"конец": area[1] if area else b, "сдвиг": to_shift(d)}])
        for op in self.ops.values():
            rs = sorted((r for r in op["записи"] if inside(record_place(op, r["запись"]))), key=lambda r: (lab.put(r["запись"]["owner"]), r["запись"]["seq"]))
            if rs:
                out.append([["операция", {"op_id": op["op_id"]}], {"получатель": op["получатель"], "записи": rs}])
        out += [[["запрос", {"запрос": k}], v] for k, v in self.asked.values() if inside(position.put(k["request_id"]["позиция"]).hex())]
        if area is None:                                         # FREEZE несёт хеш полного снимка своей высоты, поэтому в него не входит
            out += [[["служебная", {"seq": s["запись"]["seq"]}], s] for s in self.service if not (s["запись"]["содержание"][0] == "FREEZE" and s["h"] == self.h)]
        out.sort(key=lambda e: element_key.put(e[0]))
        data = b"".join(element_key.put(k) + element_value[k[0]].put(v) for k, v in out)
        parts = [data[i:i + PART] for i in range(0, len(data), PART)]
        ranges = {k[1]["начало"]: (v["конец"], 0) for k, v in out if k[0] == "диапазон"}
        top = dict(версия=1, genesis_id=self.G, chain_id=self.g["chain_id"], комитет=self.c, epoch=self.epoch, rules_v=1, h=self.h, through=self.through, карта=self.card,
                   область=["диапазон", {"начало": area[0], "конец": area[1]}] if area else ["комитет", {}], корни=roots_of([e for e in out if e[0][0] in core.pair_value], ranges),
                   элементов=len(out), байт=len(data), части=[part_hash(n, d) for n, d in enumerate(parts)])
        return top, parts, copy.deepcopy(out)


def open_snapshot(top, parts):
    """Проверить части по голове и прочитать элементы. Каждую часть сверяют раньше, чем принимают."""
    head.put(top)
    need(len(parts) == len(top["части"]), "число частей")
    for n, (d, h) in enumerate(zip(parts, top["части"])):
        need(len(d) == (PART if n + 1 < len(parts) else top["байт"] - PART * n) and part_hash(n, d) == h, "часть")
    s, out, before = In(b"".join(parts)), [], b""
    while s.i < len(s.b):
        start = s.i
        k = element_key.get(s)
        now = s.b[start:s.i]
        need(before < now, "порядок"); before = now
        out.append([k, element_value[k[0]].get(s)])
    need(len(out) == top["элементов"], "число элементов")
    area = top["область"][1] if top["область"][0] == "диапазон" else None
    ranges = {k[1]["начало"]: (v["конец"], 0) for k, v in out if k[0] == "диапазон"}
    need(area is None or ranges == {area["начало"]: (area["конец"], 0)} and [k[0] for k, _ in out].count("сжигание") == 1, "область")
    for k, v in out:
        if k[0] == "операция":
            op = {**k[1], **v}
            where = [record_place(op, r["запись"]) for r in v["записи"]]
            need(all((r["запись"]["содержание"][1].get("привязка") or r["запись"]["содержание"][1])["op_id"] == k[1]["op_id"] for r in v["записи"]), "связь полей")
        elif k[0] == "запрос":
            where = [position.put(k[1]["запрос"]["request_id"]["позиция"]).hex()]
            need(v[0] == "привязка" or v[1]["запись"]["содержание"][1]["запрос"] == k[1]["запрос"], "связь полей")
        elif k[0] == "служебная":
            need(area is None and v["запись"]["seq"] == k[1]["seq"], "связь полей"); where = []
        else:
            where = [key_place(*k)] if k[0] in ("остаток", "израсходован") else []
            need(area is None or k[0] in ("остаток", "израсходован", "сжигание", "диапазон"), "область")
        need(all(any(a <= w < b for a, (b, _) in ranges.items()) for w in where), "позиция вне диапазонов")
    need(roots_of([e for e in out if e[0][0] in core.pair_value], ranges) == top["корни"], "корни")
    return out


def restore(g, G, top, elements, block=None):
    """block — принятый блок высоты снимка. Из него берут FREEZE: в снимок своей высоты она не входит."""
    n = Node(g, G, top["комитет"])
    n.pairs, n.ranges, n.ops, n.asked, n.service = {}, {}, {}, {}, []
    n.h, n.through, n.epoch, n.card = top["h"], top["through"], top["epoch"], top["карта"]
    n.take(elements)
    for i, r in enumerate(block["записи"] if block else ()):
        if r["содержание"][0] == "FREEZE":
            n.service.append(dict(h=block["h"], место=i, время=block["время"], запись=r))
    return n


def plan_fault(node, f):
    """Почему план переноса неверен: форма карты и окно, docs/d2/format-move.md#plan. None — верен."""
    moves = [x for x in node.fields("PLAN") if x["вид"] == "перенос"]
    ended = {x["номер"] for k in ("MAP", "MOVE_CANCEL") for x in node.fields(k)}
    card = node.get("карта", {})
    known = [k[1]["комитет"] for k, _ in node.pairs.values() if k[0] == "комитет"]
    windows = [x for x in node.fields("WINDOW") if x["комитет"] == f["прежний"]]
    if f["номер"] != max((x["номер"] for x in moves), default=0) + 1:
        return "номер"
    if not windows or f["h"] != max(windows, key=lambda x: x["итоги"]["окно"])["h"]:
        return "окно"
    if f["карта"] != card["номер"] or not any(r["комитет"] == f["прежний"] and r["начало"] <= f["начало"] and f["конец"] <= r["конец"] for r in card["строки"]):
        return "карта"
    planned = next((x["состав"] for x in node.g["планы"] if (x["вид"], x["комитет"], x["номер"]) == ("перенос", f["комитет"], f["номер"])), None)
    if f["комитет"] == node.c or (f["состав"] is None) != (f["комитет"] in known) or f["состав"] != (None if f["комитет"] in known else planned):
        return "состав"
    rows = card["строки"]
    for x in [x for x in moves if x["номер"] not in ended] + [f]:
        rows = cut_rows(rows, x["начало"], x["конец"], x["комитет"])
    return "строк" if len(rows) > 1024 else None


# Сообщения
class Part_bytes:
    def put(self, v):
        b = bytes.fromhex(v)
        need(1 <= len(b) <= PART, "предел части")
        return len(b).to_bytes(4, "big") + b

    def get(self, s):
        n = int.from_bytes(s.take(4), "big")
        need(1 <= n <= PART, "предел части")
        return s.take(n).hex()


part_number = U(4, 0, PARTS - 1)
MOVES = ("PLAN", "BORDER", "MAP", "MOVED", "MOVE_CANCEL", "WINDOW_END")
METHODS = {
    19: ("снимок сверен", "1", "нет", said(checked_bytes)), 20: ("готовность к переносу", "1", "нет", said(moving_bytes)), 21: ("копия проверена", "1", "нет", said(copy_bytes)),
    80: ("запись переноса", "4", "нет", net.proof_of(*MOVES)),
    81: ("отчёт о нагрузке", "4", "нет", Rec(("комитет", lab), ("epoch", num), ("окно", num), ("очередь", num), ("p95", num), ("CPU", U(2, 0, 1000)), ("память", num), ("трафик", num))),
    90: ("запрос снимка", "5", "нет", Var(**{"по хешу": (1, Rec(("снимок", b32))), "по месту": (2, Rec(("комитет", lab), ("h", pos_num), ("область", scope)))})),
    91: ("снимок", "5", "да", Var(голова=(1, head), нет=(2, nothing))),
    92: ("запрос части", "5", "нет", Rec(("снимок", b32), ("номер", part_number))),
    93: ("часть", "5", "да", Var(часть=(1, Rec(("номер", part_number), ("данные", Part_bytes()))), нет=(2, nothing)))}
net.METHODS.update(METHODS)
for c, m in METHODS.items():
    net.Message.names.by[c], net.Message.names.of[m[0]] = m[0], c
TYPES = {"genesis": net.genesis, "запись роли": core.record, "вход": core.given, "голова снимка": head, **{f"сообщение К{n}": net.Message(n) for n in (1, 4, 5)}}


text = lambda s: hashlib.sha256(b"TEST ORVION " + s.encode()).hexdigest()
T0 = 1_798_329_600_000
own = lambda n: ["своя", {"seq": n}]
window_of = lambda t: (t - T0) // WINDOW


class Chain:
    """Цепочка блоков одного комитета. Хеш снимка своей высоты ставят во второй проход."""
    def __init__(self, world, c, start, time):
        self.w, self.c, self.node = world, c, Node(world.g, world.G, c)
        self.prev, self.before, self.time, self.seq, self.epoch, self.blocks = start, ZERO, time, 0, 0, []

    def block(self, sec, *contents, inputs=(), sources=(), area=None):
        time, h = T0 + sec * 1000, self.node.h + 1
        assert time > self.time
        first = [["HEIGHT", dict(прежняя=h - 1, новая=h, epoch=self.epoch)]]
        if self.blocks and self.node.ranges and window_of(time) > window_of(self.time):
            starts = sorted(self.node.ranges)
            pos = next((k[1]["позиция"] for k, _ in self.node.pairs.values() if k[0] == "остаток"), None)
            t = dict(окно=window_of(self.time), ресурс="байты", занято=800_000, доступно=PART, вклады=[{"начало": a, "вклад": 300_000 + n} for n, a in enumerate(starts)][:2], контракт="нет",
                     группа=pos and dict(позиция=pos, вес=250_000), делить=None)
            if len(starts) == 1 and starts[0] < self.w.cut < self.node.ranges[starts[0]][0]:
                t["делить"] = dict(начало=self.w.cut, конец=self.node.ranges[starts[0]][0], вклад=150_000)
            first.append(["WINDOW_END", {"итоги": t}])
        def build(snap):
            cs = first + [[k, f(snap) if callable(f) else f] for k, f in contents]
            return dict(h=h, время=time, прежний=self.prev, epoch=self.epoch, записи=[dict(store_v=1, owner=self.c, seq=self.seq + 1 + n, содержание=c) for n, c in enumerate(cs)])
        node = self.node
        if any(callable(f) for _, f in contents):
            trial = copy.deepcopy(node)
            trial.apply(build(ZERO), self.w.snaps)
            snap = head_hash(trial.snapshot(area)[0])
        else:
            snap = None
        b = build(snap)
        node.apply(b, self.w.snaps)
        if snap:                                                 # круга нет: с настоящим хешем снимок тот же
            top, parts, elements = node.snapshot(area)
            assert head_hash(top) == snap
            self.w.snaps[snap] = (top, elements)
            self.w.files[f"{self.c} {h}"] = (top, parts, elements)
        rs = b["записи"]
        body = dict(версия=1, источники=list(sources), входы=list(inputs), записи=rs)
        hd = dict(версия=1, genesis_id=self.w.G, chain_id="TESTNET", комитет=self.c, epoch=self.epoch, rules_v=1, h=h, прежний=self.prev, время=time, корень=core.committee_root(node.roots()),
                  **{"хеш журнала": core.journal_hash(self.before, rs), "записей": len(rs), "хеш тела": H("тело", core.body.put(body)).hex()})
        k = dict(заголовок=hd, тело=body, до=self.before, id=core.block_id(hd), сертификат=None, h=h)
        self.blocks.append(k)
        self.prev, self.before, self.time, self.seq = k["id"], hd["хеш журнала"], time, self.seq + len(rs)
        return k

    def place(self, k, kind):
        return next(n for n, r in enumerate(k["тело"]["записи"]) if r["содержание"][0] == kind)


class World:
    def __init__(self, g, G, cut, voters):
        self.g, self.G, self.cut, self.voters, self.snaps, self.files = g, G, cut, voters, {}, {}

    def far(self, k, kind):
        n = Chain.place(None, k, kind)
        return ["чужая", {"комитет": k["заголовок"]["комитет"], "блок": k["id"], "место": n}]

    def evidence(self, k, n):
        hd = k["заголовок"]
        if not k["сертификат"]:
            q = dict(версия=1, вид="голос", алгоритм=1, **{x: hd[x] for x in ("genesis_id", "chain_id", "комитет", "epoch", "rules_v", "h")}, r=0, блок=k["id"], подписи=[])
            q["подписи"] = [{"номер": i, "подпись": self.voters[hd["комитет"], hd["epoch"]][i].sign("голос", core.quorum_message(q))} for i in (0, 1, 3)]
            k["сертификат"] = q
        leaves = [core.leaf_of(r) for r in k["тело"]["записи"]]
        return dict(заголовок=hd, сертификат=k["сертификат"]), {"прежний хеш журнала": k["до"], "место": n, "соседи": [s.hex() for s in core.siblings(leaves, n)], "запись": k["тело"]["записи"][n]}

    def proof(self, k, kind):
        s, p = self.evidence(k, Chain.place(None, k, kind))
        return dict(версия=1, источник=s, путь=p)

    def given(self, *pairs):
        """Источники и входы «подтверждение» для блока."""
        got = [self.evidence(k, Chain.place(None, k, kind)) for k, kind in pairs]
        return dict(sources=[s for s, _ in got], inputs=[["подтверждение", {"источник": n, "путь": p}] for n, (_, p) in enumerate(got)])

    def message(self, kind, c, e, **f):
        return dict(вид=kind, алгоритм=1, genesis_id=self.G, chain_id="TESTNET", комитет=c, epoch=e, rules_v=1, **f)

    def signs(self, kind, c, e, who, **f):
        m = FORMS.get(kind, net.ready_bytes).put(self.message(kind, c, e, **f))
        return [{"номер": n, "подпись": self.voters[c, e][n].sign(kind, m)} for n in who]


def scenario(d):
    """Три плана переноса: новый комитет, отмена, последний диапазон. Затем смена состава KA и реестра."""
    voters = {}
    def team(c, epoch, base):
        ks = voters[c, epoch] = [Key(d, f"move {c} {epoch} voter {i}") for i in range(4)]
        near = [Key(d, f"move {c} {epoch} node {i}") for i in range(4)]
        return [{"оператор": f"OP{base + i}", "алгоритм": 1, "ключ голоса": k.pub.hex(), "ключи узлов": [n.pub.hex()], "вес": 1} for i, (k, n) in enumerate(zip(ks, near))]
    first = {"KA": team("KA", 0, 0), "KB": team("KB", 0, 4), "REG": team("REG", 0, 8)}
    kc, ka1, reg1 = team("KC", 0, 12), team("KA", 1, 1), team("REG", 1, 9)
    A, B, C = "40" + text("move right A")[2:], "c0" + text("move right B")[2:], "10" + text("move right C")[2:]
    middle, cut = "0180" + "00" * 31, "0130" + "00" * 31
    g = {"версия": 1, "chain_id": "TESTNET", "время": T0, "rules_v": 1, "реестр": "REG", "комитеты": [{"комитет": c, "состав": first[c]} for c in ("KA", "KB", "REG")],
         "карта": [{"начало": "00" * 33, "конец": middle, "комитет": "KA"}, {"начало": middle, "конец": "ff" * 33, "комитет": "KB"}],
         "остатки": [{"право": C, "сумма": 5}, {"право": A, "сумма": 100}, {"право": B, "сумма": 7}],
         "планы": [{"вид": "смена состава", "комитет": "KA", "номер": 1, "состав": ka1}, {"вид": "смена состава", "комитет": "REG", "номер": 1, "состав": reg1}, {"вид": "перенос", "комитет": "KC", "номер": 1, "состав": kc}]}
    G = H("genesis", net.genesis.put(g)).hex()
    w = World(g, G, cut, voters)
    ka, kb, reg = (Chain(w, c, G, T0) for c in ("KA", "KB", "REG"))
    pos = {"код": 1, "право": A}
    base = dict(chain_id="TESTNET", intent_v=1, kind="TRANSFER", source=A, fee_limit=0, priority="Standard", mode="MODEL", protection_v=1)
    x_of = lambda i: core.make_op_id(G, i)
    asked = lambda s, m="подача": dict(chain_id="TESTNET", authority=A, method=m, request_id={"позиция": pos, "случайная часть": text(s)[:32]})
    i1, i2 = ({**base, "recipient": r, "amount": m, "expiry": 50, "replay_key": text(k)[:32]} for r, m, k in ((B, 25, "K1"), (C, 10, "K2")))
    late = {**i1, "expiry": 1, "replay_key": text("K3")[:32]}
    bind = lambda i, members: dict(op_id=x_of(i), намерение=i, rules_v=1, epoch=0, bound_map=0, members=members, decider="KA", fee=0, fee_base=0)
    b1, b2 = bind(i1, ["KA", "KB"]), bind(i2, ["KA"])
    x1, x2 = x_of(i1), x_of(i2)
    paid = lambda m: ["списание", dict(released=m, accrued=0, burned=0)]
    proof_x = lambda x, side_, n, h, what="PREPARED": ["EVIDENCE", dict(op_id=x, сторона=side_, verdict=what, основание=n, height=h)]

    # X1 идёт из KA в KB, X2 — внутри KA, но между двумя будущими диапазонами
    k1 = ka.block(10, ["BIND", dict(запрос=asked("R1"), привязка=b1)], ["PREPARE", dict(сторона="отправитель", привязка=b1, сумма=25)], proof_x(x1, "отправитель", own(3), 1))
    b_1 = kb.block(20, ["PREPARE", dict(сторона="получатель", привязка=b1, сумма=25)], **w.given((k1, "BIND")))
    k2 = ka.block(60, ["BIND", dict(запрос=asked("R2"), привязка=b2)], ["PREPARE", dict(сторона="отправитель", привязка=b2, сумма=10)], ["PREPARE", dict(сторона="получатель", привязка=b2, сумма=10)],
                  proof_x(x2, "отправитель", own(8), 2), proof_x(x2, "получатель", own(9), 2), ["RESULT", dict(op_id=x2, основание="набор полон", height=2)],
                  ["APPLY", dict(op_id=x2, сторона="отправитель", итог=own(12), проводка=paid(10))], ["APPLY", dict(op_id=x2, сторона="получатель", итог=own(12), проводка=["зачисление", {"amount": 10}])])
    k3 = ka.block(120, ["LINK", dict(запрос=asked("R4"), op_id=x1, намерение=i1)], ["DENY", dict(запрос=asked("R3"), op_id=x_of(late), намерение=late, height=3, fee=0, ответ="EXPIRED")],
                  ["READ", dict(запрос=asked("S1", "статус"), op_id=x1, expiry=50, position=15, height=3, ответ="PENDING")])
    k4 = ka.block(180, )
    win = lambda k: ["WINDOW", dict(комитет=k["заголовок"]["комитет"], h=k["h"], итоги=k["тело"]["записи"][1]["содержание"][1]["итоги"], источник=w.far(k, "WINDOW_END"))]
    for sec, k in ((61, k2), (121, k3), (181, k4)):
        reg.block(sec, win(k), **w.given((k, "WINDOW_END")))

    # Перенос 1: деление, новый комитет KC
    R = [cut, middle]
    range_ = lambda r: ["диапазон", {"начало": r[0], "конец": r[1]}]
    def early(chain, r, k):
        """Снимок диапазона на высоте s: его хеш подписывают в «снимок сверен»."""
        assert chain.node.h == k["h"]
        top, parts, elements = chain.node.snapshot(r)
        w.files[f"{chain.c} {k['h']}"] = (top, parts, elements)
        return head_hash(top)
    s1 = early(ka, R, k4)
    p1 = reg.block(182, ["PLAN", dict(вид="перенос", комитет="KC", номер=1, действие="деление", прежний="KA", начало=R[0], конец=R[1], карта=0, h=4, состав=kc)])
    reg.block(183)
    def shut(chain, sec, plan, r, m, h, snap, more=()):
        p = plan["тело"]["записи"][-1]["содержание"][1]["номер"]
        got = w.given((plan, "PLAN"))
        got["inputs"].append(["снимок сверен", dict(комитет=m, epoch=0, номер=p, h=h, снимок=snap, алгоритм=1, подписи=w.signs("снимок сверен", m, 0, (0, 1, 2), план=p, h=h, снимок=snap))])
        return chain.block(sec, ["SHUT", dict(номер=p, план=w.far(plan, "PLAN"), начало=r[0], конец=r[1])], *more, **got)
    def border(chain, sec, p, r):
        n = next(s["запись"]["seq"] for s in chain.node.service if s["запись"]["содержание"][0] == "SHUT")
        G_ = chain.node.h + 1 + next(d_ for a, (e, d_) in chain.node.ranges.items() if a <= r[0] < e)
        return chain.block(sec, ["BORDER", lambda snap: dict(номер=p, закрытие=own(n), G=G_, снимок=snap)], area=r)
    def card(sec, k, p, m, v):
        f = k["тело"]["записи"][Chain.place(None, k, "BORDER")]["содержание"][1]
        same = dict(h=k["h"], блок=k["id"], снимок=f["снимок"])
        got = w.given((k, "BORDER"))
        got["inputs"].append(["готовность к переносу", dict(комитет=m, epoch=0, номер=p, **same, алгоритм=1, подписи=w.signs("готовность к переносу", m, 0, (0, 2, 3), план=p, **same))])
        return reg.block(sec, ["MAP", dict(номер=p, карта=v, граница=w.far(k, "BORDER"), G=f["G"], снимок=f["снимок"])], **got)
    def opened(chain, sec, plan, m, r):
        f = m["тело"]["записи"][Chain.place(None, m, "MAP")]["содержание"][1]
        return chain.block(sec, ["OPEN", {**{"номер": f["номер"], "карта": f["карта"], "запись карты": w.far(m, "MAP")}, "начало": r[0], "конец": r[1], "сдвиг": to_shift(f["G"] + 1 - (chain.node.h + 1)), "снимок": f["снимок"]}],
                           **w.given((plan, "PLAN"), (m, "MAP")))
    def moved(chain, sec, m):
        f = m["тело"]["записи"][Chain.place(None, m, "MAP")]["содержание"][1]
        n = next(s["запись"]["seq"] for s in chain.node.service if s["запись"]["содержание"][0] == "BORDER")
        return chain.block(sec, ["MOVED", {"номер": f["номер"], "карта": f["карта"], "запись карты": w.far(m, "MAP"), "граница": own(n), "G": f["G"]}], **w.given((m, "MAP")))
    def copies(sec, k, p, snap, who):
        got = w.given((k, "MOVED"))
        got["inputs"].append(["копии проверены", dict(номер=p, снимок=snap, алгоритм=1, подписи=[dict(комитет=c, epoch=e, **w.signs("копия проверена", c, e, (n,), план=p, снимок=snap)[0]) for c, e, n in who])])
        return reg.block(sec, ["COPIES", dict(номер=p, снимок=snap, переход=w.far(k, "MOVED"))], **got)

    shut(ka, 190, p1, R, "KC", 4, s1)
    k6 = ka.block(200, proof_x(x1, "получатель", w.far(b_1, "PREPARE"), 6), ["RESULT", dict(op_id=x1, основание="набор полон", height=6)],
                  ["APPLY", dict(op_id=x1, сторона="отправитель", итог=own(ka.seq + 3), проводка=paid(25))], **w.given((b_1, "PREPARE")))
    kb.block(205, ["APPLY", dict(op_id=x1, сторона="получатель", итог=w.far(k6, "RESULT"), проводка=["зачисление", {"amount": 25}])], **w.given((k6, "RESULT")))
    k7 = border(ka, 210, 1, R)
    map_1 = card(212, k7, 1, "KC", 1)
    kc_ = Chain(w, "KC", p1["id"], p1["заголовок"]["время"])
    o1 = opened(kc_, 215, p1, map_1, R)
    k8 = moved(ka, 216, map_1)
    copies(220, k8, 1, map_1["тело"]["записи"][1]["содержание"][1]["снимок"], (("KB", 0, 0), ("KC", 0, 1)))

    # Перенос 2: отменён по сроку
    rest = ["00" * 33, cut]
    ka.block(900)
    k10 = ka.block(960)
    s2 = early(ka, rest, k10)
    reg.block(961, win(k10), **w.given((k10, "WINDOW_END")))
    p2 = reg.block(962, ["PLAN", dict(вид="перенос", комитет="KB", номер=2, действие="объединение", прежний="KA", начало=rest[0], конец=rest[1], карта=1, h=k10["h"], состав=None)])
    shut_2 = shut(ka, 965, p2, rest, "KB", k10["h"], s2)
    idle = [reg.node.h + 1, reg.node.h + 300]
    for n in range(300):
        reg.block(963 + n)
    c2 = reg.block(1263, ["MOVE_CANCEL", {"номер": 2}])
    ka.block(1264, ["REOPEN", dict(номер=2, отмена=w.far(c2, "MOVE_CANCEL"))], **w.given((c2, "MOVE_CANCEL")))

    # Перенос 3: последний диапазон KB уходит в KC, но карту пишет уже новый состав реестра
    kb.block(1900); kc_.block(1901)
    for n in range(5):                                           # у KC высот больше, чем у KB: сдвиг станет отрицательным
        kc_.block(1902 + n)
    b4, c3 = kb.block(1925), kc_.block(1926)
    reg.block(1927, win(b4), win(c3), **w.given((b4, "WINDOW_END"), (c3, "WINDOW_END")))
    reg.block(1928, ["NOPLAN", dict(комитет="KC", окно=31, причина=["горячий ключ", dict(позиция=pos, вес=500_000, занято=800_000)])])
    last = [middle, "ff" * 33]
    s3 = early(kb, last, b4)
    p3 = reg.block(1929, ["PLAN", dict(вид="перенос", комитет="KC", номер=3, действие="объединение", прежний="KB", начало=last[0], конец=last[1], карта=1, h=b4["h"], состав=None)])
    shut(kb, 1930, p3, last, "KC", b4["h"], s3)
    b6 = border(kb, 1935, 3, last)

    # Смена состава KA: план до заморозки реестра, передача после неё
    q1 = reg.block(3601, ["PLAN", dict(вид="смена состава", комитет="KA", epoch=1, номер=1, состав=ka1)])
    kz = ka.block(3602, ["CLOSE", lambda snap: dict(план=w.far(q1, "PLAN"), номер=1, снимок=snap)], **w.given((q1, "PLAN")))
    fz = reg.block(3603, ["PLAN", dict(вид="смена состава", комитет="REG", epoch=1, номер=1, состав=reg1)], ["FREEZE", lambda snap: dict(номер=1, снимок=snap)])
    f_ = fz["h"]
    snap_of = lambda k, kind: k["тело"]["записи"][Chain.place(None, k, kind)]["содержание"][1]["снимок"]
    def handover(sec, c, k, kind, plan_seq, closing, h_, sources=None):
        same = dict(h=k["h"], блок=k["id"], снимок=snap_of(k, kind))
        got = sources or dict(sources=[], inputs=[])
        got["inputs"].append(["готовность", dict(комитет=c, epoch=1, номер=1, **same, алгоритм=1, подписи=w.signs("готовность", c, 1, (0, 1, 3), план=1, **same))])
        n = reg.seq + 2
        return reg.block(sec, ["READY", dict(комитет=c, epoch=1, номер=1, **same)], ["HANDOVER", dict(комитет=c, план=own(plan_seq), закрытие=closing, готовность=own(n), h=h_, снимок=same["снимок"])], **got)
    seq_of = lambda k, kind, c: next(r["seq"] for r in k["тело"]["записи"] if r["содержание"][0] == kind and r["содержание"][1].get("комитет", c) == c)
    handover(3605, "REG", fz, "FREEZE", seq_of(fz, "PLAN", "REG"), own(seq_of(fz, "FREEZE", "REG")), f_ + 1)
    reg.epoch = 1
    reg.block(3606, ["POINT", dict(номер=1, прежняя=G, карта=1, состав=reg1, rules_v=1, wire_v=1, protection_v=1)])
    handover(3607, "KA", kz, "CLOSE", seq_of(q1, "PLAN", "KA"), w.far(kz, "CLOSE"), kz["h"], w.given((kz, "CLOSE")))
    map_3 = card(3608, b6, 3, "KC", 2)
    ka.epoch = 1
    ka.block(3609)
    opened(kc_, 3610, p3, map_3, last)
    b7 = moved(kb, 3611, map_3)
    copies(3612, b7, 3, map_3["тело"]["записи"][1]["содержание"][1]["снимок"], (("KA", 1, 0), ("KC", 0, 2)))
    w.chains = {"REG": reg, "KA": ka, "KB": kb, "KC": kc_}
    w.idle, w.freeze, w.close = idle, fz, kz
    w.known = dict(p1=p1, k7=k7, map_1=map_1, k8=k8, c2=c2, k4=k4, b6=b6, s1=s1, A=A)
    return w


def make():
    out = {}
    def add(name, kind, value):
        b = TYPES[kind].put(value)
        assert read(TYPES[kind], b) == value, name
        assert name not in out, name
        out[name] = {"вид": kind, "длина": len(b), "поля": short(value), "hex": lines(b)}
    lines = lambda b: [b[i:i + 1000].hex() for i in range(0, len(b), 1000)]
    with tempfile.TemporaryDirectory() as d:
        w = scenario(d)
        k = w.known
        add("genesis", "genesis", w.g)
        seen = {}
        for c, chain in w.chains.items():                        # каждая запись, кроме HEIGHT, — образец
            for bl in chain.blocks:
                for r in bl["тело"]["записи"]:
                    if r["содержание"][0] != "HEIGHT":
                        seen[J(r)] = f"запись {c} {r['seq']} {r['содержание'][0]}"
                        add(seen[J(r)], "запись роли", r)
                for v in bl["тело"]["входы"]:
                    if v[0] in ("снимок сверен", "готовность к переносу", "копии проверены"):
                        add(f"вход {c} {bl['h']} {v[0]}", "вход", v)
        rec = lambda kind, **f: dict(store_v=1, owner="REG", seq=99, содержание=[kind, f])
        for n, v in (("нет диапазона", ["нет диапазона", {}]), ("отложено", ["отложено", {}]), ("причины больше нет", ["причины больше нет", {}])):
            add(f"запись NOPLAN, {n}", "запись роли", rec("NOPLAN", комитет="KA", окно=15, причина=v))
        files = {}
        for name, (top, parts, elements) in w.files.items():
            add(f"голова {name}", "голова снимка", top)
            files[name] = {"хеш": head_hash(top), "части": [lines(p) for p in parts], "элементы": short(elements)}
        numbers = iter(range(1, 999))
        def say(cls, name, body, reply=None, title=None):
            add(f"К{cls} {title or name}", f"сообщение К{cls}", {"wire_v": 1, "chain_id": "TESTNET", "метод": name, "номер": next(numbers), "ответ на": reply, "тело": body})
        def one(kind, c, e, n, **f):
            m = w.message(kind, c, e, **f)
            say(1, kind, dict(сообщение=m, номер=n, подпись=w.signs(kind, c, e, (n,), **f)[0]["подпись"]))
        edge_ = k["map_1"]["тело"]["записи"][1]["содержание"][1]["снимок"]
        one("снимок сверен", "KC", 0, 1, план=1, h=4, снимок=k["s1"])
        one("готовность к переносу", "KC", 0, 2, план=1, h=k["k7"]["h"], блок=k["k7"]["id"], снимок=edge_)
        one("копия проверена", "KB", 0, 3, план=1, снимок=edge_)
        for bl, kind in ((k["p1"], "PLAN"), (k["k7"], "BORDER"), (k["map_1"], "MAP"), (k["k8"], "MOVED"), (k["c2"], "MOVE_CANCEL"), (k["k4"], "WINDOW_END")):
            say(4, "запись переноса", w.proof(bl, kind), title=f"запись переноса, {kind}")
        say(4, "отчёт о нагрузке", {"комитет": "KA", "epoch": 0, "окно": 2, "очередь": 12, "p95": 850, "CPU": 415, "память": 2_147_483_648, "трафик": 18_000_000})
        top, parts, _ = w.files["KA 7"]
        area = top["область"]
        say(5, "запрос снимка", ["по хешу", {"снимок": edge_}], title="запрос снимка по хешу")
        say(5, "запрос снимка", ["по месту", dict(комитет="KA", h=4, область=area)], title="запрос снимка по месту")
        say(5, "запрос снимка", ["по месту", dict(комитет="KA", h=w.close["h"], область=["комитет", {}])], title="запрос полного снимка")
        say(5, "снимок", ["голова", top], 11)
        say(5, "снимок", ["нет", {}], 11, "снимка нет")
        say(5, "запрос части", dict(снимок=edge_, номер=0))
        say(5, "часть", ["часть", dict(номер=0, данные=parts[0].hex())], 16)
        say(5, "часть", ["нет", {}], 16, "части нет")
        way = {}
        for c, chain in w.chains.items():
            way[c] = []
            for bl in chain.blocks:
                if c == "REG" and w.idle[0] <= bl["h"] <= w.idle[1]:
                    if bl["h"] == w.idle[0]:
                        way[c].append({"пустые высоты": w.idle, "время первой": bl["заголовок"]["время"], "шаг": 1000})
                    continue
                way[c].append({"h": bl["h"], "ID": bl["id"], "корень": bl["заголовок"]["корень"], "заголовок": core.header.put(bl["заголовок"]).hex(), "хеш журнала до": bl["до"],
                               "записи": ["HEIGHT" if r["содержание"][0] == "HEIGHT" else seen[J(r)] for r in bl["тело"]["записи"]]})
        facts = {"genesis ID": w.G, "валидаторы": {f"{c} {e}": [x.pub.hex() for x in v] for (c, e), v in w.voters.items()}, "ход": way, "снимки": files,
                 "снимок закрытия KA": f"KA {w.close['h']}", "снимок заморозки реестра": f"REG {w.freeze['h']}"}
    note = "Испытательные образцы, TEST. Ключи из открытых затравок, нагрузка окон придумана и политике A09 не следует. Описание: docs/d2/format-move.md."
    line = lambda v: json.dumps(v, ensure_ascii=False)
    def spread(v, deep):
        """Одна строка файла на значение: длинные hex лежат короткими строками."""
        if deep and isinstance(v, dict) and v:
            return "{\n" + ",\n".join(line(n) + ": " + spread(x, deep - 1) for n, x in v.items()) + "\n}"
        if isinstance(v, list) and v and isinstance(v[0], str) and len(v[0]) > 200:
            return "[\n" + ",\n".join(map(line, v)) + "\n]"
        if deep and isinstance(v, list) and v:
            return "[\n" + ",\n".join(spread(x, deep - 1) for x in v) + "\n]"
        return line(v)
    with open(SAMPLES, "w") as f:
        f.write(spread({"о файле": note, "общее": facts, "образцы": out}, 5) + "\n")
    print("образцов", len(out), "байт", sum(v["длина"] for v in out.values()), "снимки", {n: (v[0]["элементов"], v[0]["байт"]) for n, v in w.files.items()})



def rows_of(doc, anchor, end):
    part = open(DOC, encoding="utf-8").read().split(f'<a id="{anchor}"></a>')[1].split(f'<a id="{end}"></a>')[0]
    return [[c.strip() for c in x.strip().strip("|").split(" | ")] for x in part.splitlines() if x.startswith("| ") and not x.startswith("|---")]


def check_tables():
    """AC-1 и AC-6: коды и поля текста равны схеме, у каждой записи A09 есть вид и доставка."""
    ticks = lambda s: [x for x in re.findall(r"`([^`]+)`", s) if x not in ("u8", "u16", "u32", "u64", "seq")]
    kinds = {}
    for x in rows_of(DOC, "records", "totals"):
        if x[0].isdigit():
            kinds[int(x[0])] = x[1]
            form = core.content.cases[x[1]]
            want = [n for n, _ in form.fields]
            assert ticks(x[3])[:len(want)] == want, (x[1], ticks(x[3]), want)
    mine = {c: n for c, n in core.content.code.by.items() if c >= 20}
    assert kinds == mine, set(kinds.items()) ^ set(mine.items())
    got = {int(x[0]): (x[1], x[2].lstrip("К"), x[3].lower()) for x in rows_of(DOC, "methods", "messages") if x[0].isdigit()}
    assert got == {c: m[:3] for c, m in METHODS.items()}, got
    assert all(len(x) == 7 and all(x) for x in rows_of(DOC, "methods", "messages"))
    # Каждая строка таблицы ведущих A09 и каждая запись долга A11 имеет вид, вход или метод
    a09 = open(os.path.join(DOCS, "d3/a09-shards.md"), encoding="utf-8").read()
    table = a09.split("**Кто обязан предложить запись.**")[1].split("**Планы идут независимо.**")[0]
    names = [x.split("|")[1].strip() for x in table.splitlines() if x.startswith("| ")][1:]
    where = {"План": "PLAN", "Приём закрыт": "SHUT", "Граница": "BORDER", "Новая карта": "MAP", "Открытие": "OPEN", "Подтверждение перехода": "MOVED", "Отмена": "MOVE_CANCEL", "Доказательство отмены": "REOPEN"}
    assert [n for n in names if n in where] == list(where) and {"Итоги окна", "Запись окна", "Запись без плана", "Проверка копий"} >= set(names) - set(where), names
    assert set(where.values()) | {"WINDOW", "WINDOW_END", "NOPLAN", "COPIES"} == set(mine.values()) | {"PLAN"}
    a07 = open(os.path.join(DOCS, "d3/a07-network.md"), encoding="utf-8").read()
    rest = a07.split("**Ещё без класса.**")[1].split("\n\n")[0]
    assert "a09-shards" not in rest and "для A09" not in rest
    table = [[c.strip() for c in x.strip("|").split("|")] for x in a07.split('<a id="move-messages"></a>')[1].split("**Ещё без класса.**")[0].splitlines() if x.startswith("| ")][1:]
    want = {"«Снимок сверен»": [19], "Готовность к переносу": [20], "Копия проверена": [21], "План, граница, карта, подтверждение перехода, отмена, итоги окна": [80], "Отчёт о нагрузке": [81]}
    assert [x[0] for x in table] == list(want) and all("К" + METHODS[c][1] == x[2] for x in table for c in want[x[0]]), table
    assert {c for v in want.values() for c in v} | {90, 91, 92, 93} == set(METHODS)       # 90–93 — строка A07 «Список частей и часть»
    print("видов записей", len(mine) + 1, "методов", len(METHODS), "строк A07 о переносе", len(table))


def signatures(v, facts, G):
    """Подписи переноса внутри значения. Остальные виды разбирает orvion-x09.12."""
    team = lambda c, e, n: facts["валидаторы"][f"{c} {e}"][n]
    if isinstance(v, dict):
        m = v.get("сообщение")
        if isinstance(m, dict) and m.get("вид") in FORMS:
            yield m["вид"], team(m["комитет"], m["epoch"], v["номер"]), FORMS[m["вид"]].put(m), v["подпись"]
        elif {"вид", "блок", "подписи"} <= set(v):
            for i, s in enumerate(v["подписи"]):
                yield v["вид"], team(v["комитет"], v["epoch"], s["номер"]), core.quorum_message(v, i), s["подпись"]
        for x in v.values():
            yield from signatures(x, facts, G)
    elif isinstance(v, list):
        if len(v) == 2 and v[0] in (*FORMS, "копии проверены") and isinstance(v[1], dict):
            f = v[1]
            kind = "копия проверена" if v[0] == "копии проверены" else v[0]
            for s in f["подписи"]:
                c, e = (s["комитет"], s["epoch"]) if kind == "копия проверена" else (f["комитет"], f["epoch"])
                m = dict(вид=kind, алгоритм=1, genesis_id=G, chain_id="TESTNET", комитет=c, epoch=e, rules_v=1, план=f["номер"], **{n: f[n] for n in ("h", "блок", "снимок") if n in f})
                yield kind, team(c, e, s["номер"]), FORMS[kind].put(m), s["подпись"]
        for x in v:
            yield from signatures(x, facts, G)


def check():
    check_tables()
    j = json.load(open(SAMPLES))
    facts, G = j["общее"], j["общее"]["genesis ID"]
    count = dict.fromkeys(("обрыв", "лишний байт", "порча байта", "принята порча", "пределы чисел", "коды", "длины списков", "подписи", "порча подписанного", "корни", "восстановления", "высоты после них", "повторы отклонены", "неверные снимки", "неверные планы"), 0)
    values, places = {}, []
    olds = [(c, c.get) for c in (U, Code, List)]
    def spy(cls):
        old = cls.get
        def get(self, s):
            places.append((s.base + s.i, self)); return old(self, s)
        cls.get = get
    for c, _ in olds:
        spy(c)
    step = lambda x, most: x[::1 + len(x) // most]
    for name, v in j["образцы"].items():
        t, b = TYPES[v["вид"]], bytes.fromhex("".join(v["hex"]))
        places.clear()
        values[name] = got = read(t, b)
        marks = list(places)
        assert short(got) == v["поля"] and t.put(got) == b and len(b) == v["длина"], name
        assert refused(read, t, b + b"\0"), name; count["лишний байт"] += 1
        for n in step(list(range(len(b))), 200):
            assert refused(read, t, b[:n]), (name, n); count["обрыв"] += 1
        near = sorted({m + i for m, _ in marks for i in range(5) if m + i < len(b)})
        for n in sorted(set(step(near, 300)) | set(step(list(range(len(b))), 200))):
            bad = b[:n] + bytes([b[n] ^ 1]) + b[n + 1:]
            try:
                assert t.put(read(t, bad)) == bad, (name, n, "второй вид"); count["принята порча"] += 1
            except Refuse:
                pass
            count["порча байта"] += 1
        for at, f in step(marks, 80):
            change = lambda x, n: b[:at] + x.to_bytes(n, "big") + b[at + n:]
            if isinstance(f, U):
                for x in {f.low, f.high}:
                    assert not refused(read, t, change(x, f.n), why="предел числа"), (name, at, x); count["пределы чисел"] += 1
                for x in {f.low - 1, f.high + 1, (1 << 8 * f.n) - 1}:
                    if 0 <= x < 1 << 8 * f.n and not f.low <= x <= f.high:
                        assert refused(read, t, change(x, f.n), why="предел числа"), (name, at, x); count["пределы чисел"] += 1
            elif isinstance(f, Code):
                for x in set(range(256)) - set(f.by):
                    assert refused(read, t, change(x, 1), why="код"), (name, at, x); count["коды"] += 1
            else:
                for x in {f.high + 1, 2 ** 32 - 1} | ({f.low - 1} if f.low else set()):
                    assert refused(read, t, change(x, 4), why="предел списка"), (name, at, x); count["длины списков"] += 1
    for c, old in olds:
        c.get = old
    kinds = {v["содержание"][0] for n, v in values.items() if n.startswith("запись ")}
    assert set(core.content.code.by[c] for c in range(20, 31)) <= kinds and {v["метод"] for n, v in values.items() if n[0] == "К"} == {m[0] for m in METHODS.values()}

    # Подписи: каждое поле, чужое назначение
    seen, spoiled = set(), set()
    others = (*FORMS, "готовность", "голос")
    for name, v in values.items():
        for purpose, who, m, s in signatures(v, facts, G):
            if (m, s) in seen:
                continue
            seen.add((m, s))
            pk = bytes.fromhex(who)
            assert signed_by(pk, purpose, m, s), (name, purpose); count["подписи"] += 1
            if purpose in FORMS and purpose not in spoiled:
                spoiled.add(purpose)
                f, i, starts = read(FORMS[purpose], m), 0, []
                for n, t in FORMS[purpose].fields:
                    starts.append(i); i += len(t.put(f[n]))
                for n in starts + [len(m) - 1]:
                    assert not signed_by(pk, purpose, m[:n] + bytes([m[n] ^ 1]) + m[n + 1:], s), (purpose, n); count["порча подписанного"] += 1
                for o in set(others) - {purpose}:
                    assert not signed_by(pk, purpose, m, s, core.ctx(o)); count["порча подписанного"] += 1
    assert spoiled == set(FORMS)

    # Снимки: хеш, части, элементы
    g = values["genesis"]
    assert H("genesis", net.genesis.put(g)).hex() == G
    files = {}
    for name, v in facts["снимки"].items():
        top, parts = values[f"голова {name}"], [bytes.fromhex("".join(p)) for p in v["части"]]
        elements = open_snapshot(top, parts)
        assert head_hash(top) == v["хеш"] and short(elements) == v["элементы"], name
        files[v["хеш"]] = (top, elements, parts)

    # Полная история: корень каждой высоты и хеш каждого снимка
    snaps = {n: f[:2] for n, f in files.items()}
    def blocks(c):
        prev, epoch, seq, h = G, 0, 0, 0
        for x in facts["ход"][c]:
            if "пустые высоты" in x:
                a, z = x["пустые высоты"]
                for n in range(z - a + 1):                       # заголовок не нужен: пустая высота меняет только высоту и номер записи
                    h, seq = h + 1, seq + 1
                    yield dict(h=h, время=x["время первой"] + n * x["шаг"], прежний=None, epoch=epoch, записи=[dict(store_v=1, owner=c, seq=seq, содержание=["HEIGHT", dict(прежняя=h - 1, новая=h, epoch=epoch)])]), None
                continue
            hd = read(core.header, bytes.fromhex(x["заголовок"]))
            assert core.block_id(hd) == x["ID"] and hd["h"] == h + 1
            h, epoch = hd["h"], hd["epoch"]
            rs = [dict(store_v=1, owner=c, seq=seq + 1, содержание=["HEIGHT", dict(прежняя=h - 1, новая=h, epoch=epoch)]) if n == "HEIGHT" else values[n] for n in x["записи"]]
            assert [r["seq"] for r in rs] == list(range(seq + 1, seq + 1 + len(rs)))
            seq += len(rs)
            assert core.journal_hash(x["хеш журнала до"], rs) == hd["хеш журнала"]
            yield dict(h=h, время=hd["время"], прежний=hd["прежний"], epoch=epoch, записи=rs), hd
    ends, stands, total = {}, {}, 0
    for c in facts["ход"]:
        line = list(blocks(c))
        node, want, stand = Node(g, G, c), {}, {}
        for b, hd in line:
            node.apply(b, snaps)
            if hd:
                assert core.committee_root(node.roots()) == hd["корень"], (c, b["h"]); count["корни"] += 1
                top, parts, elements = node.snapshot()
                assert open_snapshot(top, parts) == elements and core.committee_root(top["корни"]) == hd["корень"]
                want[b["h"]], stand[b["h"]] = head_hash(top), (top, elements, b)
                for r in b["записи"]:
                    kind, f = r["содержание"]
                    if kind in ("CLOSE", "FREEZE"):
                        assert f["снимок"] == want[b["h"]]
                    if kind == "BORDER":
                        area = files[f["снимок"]][0]["область"][1]
                        assert head_hash(node.snapshot([area["начало"], area["конец"]])[0]) == f["снимок"]
        for name, v in facts["снимки"].items():                  # снимки высоты s: из полной истории
            cc, h = name.split()
            if cc == c and files[v["хеш"]][0]["область"][0] == "диапазон":
                again = Node(g, G, c)
                for b, _ in line[:int(h)]:
                    again.apply(b, snaps)
                a = files[v["хеш"]][0]["область"][1]
                assert head_hash(again.snapshot([a["начало"], a["конец"]])[0]) == v["хеш"]
        # Восстановление с каждой высоты: те же корни и снимки до конца
        for h, (top, elements, b0) in stand.items():
            other = restore(g, G, top, read_again(top, elements), b0)
            count["восстановления"] += 1
            for b, hd in line[h:]:
                other.apply(b, snaps)
                if hd:
                    assert core.committee_root(other.roots()) == hd["корень"] and head_hash(other.snapshot()[0]) == want[b["h"]], (c, h, b["h"])
                    count["высоты после них"] += 1
        ends[c] = node
        stands[c] = [stand[max(stand)][0], stand[max(stand)][1]]
        # Повтор: после снимка старая запись с годным сертификатом неверна
        for b, _ in line:
            for r in b["записи"]:
                kind, f = r["содержание"]
                if kind in ("SHUT", "BORDER", "MOVED", "REOPEN", "OPEN", "MAP", "MOVE_CANCEL", "COPIES", "WINDOW") or kind == "PLAN" and f["вид"] == "перенос":
                    for h, (top, elements, b0) in stand.items():
                        if h >= b["h"]:
                            other = restore(g, G, top, elements, b0)
                            again = dict(h=h + 1, время=b0["время"] + 1, прежний=text("replay"), epoch=top["epoch"], записи=[{**r, "seq": top["through"] + 1}])
                            assert refused(other.apply, again, snaps), (c, kind, f["номер"], h); count["повторы отклонены"] += 1
        total += sum(v for k, v in node.pairs.values() if k[0] == "остаток" and k[1]["имя"] in ("free", "reserved"))
    assert total == sum(x["сумма"] for x in g["остатки"]), total
    last = ends["REG"]
    late = next(v for n, v in values.items() if n.endswith(" WINDOW") and v["содержание"][1]["комитет"] == "KB")
    f_ = late["содержание"][1]
    assert refused(last.apply, dict(h=last.h + 1, время=g["время"] + (f_["итоги"]["окно"] + 1) * WINDOW, прежний=ZERO, epoch=1, записи=[late]), why="окно")     # KB распущен
    names = {k[1]["комитет"] for k, _ in last.pairs.values() if k[0] == "комитет"}
    assert names == {"KA", "KC", "REG"} and [r["комитет"] for r in last.get("карта", {})["строки"]] == ["KA", "KC", "KC"] and not ends["KB"].ranges
    start = last.get("комитет", {"комитет": "KC"})["начало"]
    assert start == next(x["ID"] for x in facts["ход"]["REG"] if any("PLAN" in n for n in x.get("записи", []))) and read(core.header, bytes.fromhex(facts["ход"]["KC"][0]["заголовок"]))["прежний"] == start
    assert [v[1] for _, v in sorted(ends["KC"].ranges.items())] == [7, -2]

    # Отмена пришла раньше закрытия: REOPEN верна без SHUT, а SHUT по старому плану после неё — нет
    shut2, reopen2 = (next(v for n, v in values.items() if n.startswith("запись KA") and v["содержание"][0] == k and v["содержание"][1]["номер"] == 2) for k in ("SHUT", "REOPEN"))
    line = [b for b, _ in blocks("KA")]
    at = next(b["h"] for b in line if shut2 in b["записи"])
    early = Node(g, G, "KA")
    for b in line[:at - 1]:
        early.apply(b, snaps)
    one = lambda r: dict(h=early.h + 1, время=0, прежний=ZERO, epoch=0, записи=[{**r, "seq": early.through + 1}])
    assert not refused(copy.deepcopy(early).apply, one(shut2)) and not refused(early.apply, one(reopen2)) and refused(early.apply, one(shut2), why="номер закончен")

    # Записи orvion-x09.12: байты прежние, корни реестра те же
    old = json.load(open(net.SAMPLES))
    for name, v in old["образцы"].items():
        t = core.key_proof if v["вид"] == "доказательство ключа" else net.TYPES[v["вид"]]
        assert t.put(read(t, bytes.fromhex(v["hex"]))).hex() == v["hex"], name
    was = {n: read(core.record, bytes.fromhex(v["hex"])) for n, v in old["образцы"].items() if v["вид"] == "запись роли"}
    og = read(net.genesis, bytes.fromhex(old["образцы"]["genesis"]["hex"]))
    node = Node(og, old["общее"]["genesis ID"], "REG")
    for s in old["общее"]["ход реестра"]:
        node.h = s["высота"] - 1
        node.apply(dict(h=s["высота"], время=s["время"], прежний=text("any"), epoch=0, записи=[was[n] for n in s["записи"]]))
        assert core.committee_root(node.roots()) == s["корень"], s["высота"]

    # AC-4: части
    name = next(n for n, v in facts["снимки"].items() if n == facts["снимок заморозки реестра"])
    top, elements, parts = files[facts["снимки"][name]["хеш"]]
    other_part = next(f[2][0] for n, f in files.items() if f[2] != parts)
    def broken(change=None, ps=None):
        v = copy.deepcopy(top)
        if change:
            change(v)
        assert refused(open_snapshot, v, parts if ps is None else ps), change
        count["неверные снимки"] += 1
    broken(ps=[]); broken(ps=parts + [b"\0"]); broken(ps=[other_part]); broken(ps=[parts[0][:-1]]); broken(ps=[parts[0][:-1] + b"\0"])
    broken(lambda v: v["части"].append(ZERO)); broken(lambda v: v.update(элементов=v["элементов"] + 1)); broken(lambda v: v.update(байт=v["байт"] - 1)); broken(lambda v: v["корни"].update({"служебное дерево": ZERO}))
    def rebuilt(es, base=top):
        data = b"".join(element_key.put(k) + element_value[k[0]].put(v) for k, v in es)
        ps = [data[i:i + PART] for i in range(0, len(data), PART)]
        return {**base, "элементов": len(es), "байт": len(data), "части": [part_hash(n, d) for n, d in enumerate(ps)]}, ps
    swapped = [elements[1], elements[0], *elements[2:]]
    for es in (swapped, elements + [elements[-1]], elements[:-1] + [[["служебная", {"seq": 999_999}], elements[-1][1]]]):
        assert refused(open_snapshot, *rebuilt(es)); count["неверные снимки"] += 1
    rtop, res, rparts = next(f for f in files.values() if f[0]["область"][0] == "диапазон" and f[0]["элементов"] > 10)
    for es in ([e for e in res if e[0][0] != "диапазон"], res[:-1] + [[["запрос", {"запрос": {**res[-1][0][1]["запрос"], "request_id": {"позиция": {"код": 1, "право": "ff" * 32}, "случайная часть": "00" * 16}}}], ["привязка", {"op_id": next(e for e in res if e[0][0] == "операция")[0][1]["op_id"]}]]]):
        assert refused(open_snapshot, *rebuilt(es, rtop)); count["неверные снимки"] += 1
    assert refused(read, element_key, bytes([36]) + bytes(33), why="код") and refused(shift.put, ["минус", 0]) and read(shift, shift.put(["минус", 5])) == ["минус", 5]
    m5 = lambda n, d: {"wire_v": 1, "chain_id": "TESTNET", "метод": "часть", "номер": 1, "ответ на": 1, "тело": ["часть", dict(номер=n, данные=d.hex())]}
    full = net.Message(5).put(m5(PARTS - 1, bytes(PART)))
    assert len(full) <= net.LIMIT[5] and read(net.Message(5), full)["тело"][1]["данные"] == "00" * PART
    assert refused(net.Message(5).put, m5(PARTS, b"1")) and refused(net.Message(5).put, m5(0, bytes(PART + 1)))
    s = In((PART + 1).to_bytes(4, "big") + bytes(10))
    assert refused(Part_bytes().get, s, why="предел части") and s.i == 4            # отказ до чтения данных
    wide = {**top, "chain_id": "K" * 32, "комитет": "K" * 32, "область": ["диапазон", {"начало": "00" * 33, "конец": "ff" * 33}], "байт": PART * PARTS, "части": [ZERO] * PARTS,
            "корни": {"строки": [{"начало": f"{n:066x}", "конец": f"{n + 1:066x}", "корень": ZERO} for n in range(1024)], "служебное дерево": ZERO}}
    most = len(net.Message(5).put({"wire_v": 1, "chain_id": "K" * 32, "метод": "снимок", "номер": 1, "ответ на": 1, "тело": ["голова", wide]}))
    assert most <= net.LIMIT[5] and refused(head.put, {**wide, "байт": PART * PARTS, "части": [ZERO] * (PARTS + 1)})
    # Настоящий снимок из трёх частей: элемент лежит на стыке, части не переставить и не укоротить
    long = restore(g, G, *stands["KC"])
    q0 = next(iter(long.asked.values()))
    for n in range(15_000):
        q = {**q0[0], "request_id": {"позиция": {"код": 1, "право": "c1" * 32}, "случайная часть": f"{n:032x}"}}
        long.asked[J(q)] = [q, q0[1]]
    ltop, lparts, les = long.snapshot()
    assert len(lparts) == 3 and [len(x) == PART for x in lparts] == [True, True, False] and open_snapshot(ltop, lparts) == les
    for ps in ([lparts[1], lparts[0], lparts[2]], lparts[:2], [lparts[0], lparts[2]], [lparts[0], lparts[1][:-1], lparts[1][-1:] + lparts[2]], [lparts[0], lparts[0], lparts[2]]):
        assert refused(open_snapshot, ltop, ps, why="часть" if len(ps) == 3 else "число частей"); count["неверные снимки"] += 1

    # AC-7: планы
    good = next(v["содержание"][1] for n, v in values.items() if v.get("содержание", [0])[0] == "PLAN" and v["содержание"][1]["вид"] == "перенос" and v["содержание"][1]["номер"] == 1)
    before = Node(g, G, "REG")
    for b, _ in list(blocks("REG"))[:3]:
        before.apply(b)
    assert plan_fault(before, good) is None and good["комитет"] not in [x["комитет"] for x in g["комитеты"]]
    fresh = Node(g, G, "REG")
    def wrong(node, f, reason):
        assert plan_fault(node, f) == reason, (reason, plan_fault(node, f)); count["неверные планы"] += 1
    wrong(fresh, good, "окно")
    for f, reason in (({**good, "h": 3}, "окно"), ({**good, "номер": 2}, "номер"), ({**good, "карта": 1}, "карта"), ({**good, "конец": "ff" * 33}, "карта"), ({**good, "состав": None}, "состав"),
                      ({**good, "состав": g["комитеты"][0]["состав"]}, "состав"), ({**good, "комитет": "KB"}, "состав")):
        wrong(before, f, reason)
    for rows, reason in ((1022, None), (1023, "строк"), (1024, "строк")):     # план из середины строки добавляет две
        node = copy.deepcopy(before)
        cards = [{"начало": f"01{n:064x}" if n else "00" * 33, "конец": f"01{n + 1:064x}", "комитет": "KB"} for n in range(rows - 1)]
        cards += [{"начало": cards[-1]["конец"], "конец": "ff" * 33, "комитет": "KA"}]
        node.set(["карта", {}], {"номер": 0, "строки": cards})
        assert plan_fault(node, good) == reason; count["неверные планы"] += reason is not None
    # Лишние записи реестра уходят: 12 окон, причина без плана, отменённый план с новым комитетом
    node, seq = Node(g, G, "REG"), 0
    def write(*cs, at=11):
        nonlocal seq
        rs = [dict(store_v=1, owner="REG", seq=seq + 1 + n, содержание=c) for n, c in enumerate(cs)]
        seq += len(rs)
        node.apply(dict(h=node.h + 1, время=T0 + (at + 1) * WINDOW + seq, прежний=text(f"block {node.h}"), epoch=0, записи=rs))
        same = restore(g, G, *node.snapshot()[::2])
        assert head_hash(same.snapshot()[0]) == head_hash(node.snapshot()[0]) and same.needed() == same.service
        return [s["запись"]["содержание"][0] for s in node.service]
    win = next(v["содержание"][1] for n, v in values.items() if n.endswith(" WINDOW"))
    for n in range(12):
        got = write(["WINDOW", {**win, "h": n + 1, "итоги": {**win["итоги"], "окно": n}}], at=n)
    assert got == ["WINDOW"] * 10 and node.fields("WINDOW")[0]["итоги"]["окно"] == 2
    assert write(["NOPLAN", dict(комитет="KA", окно=11, причина=["отложено", {}])])[-1] == "NOPLAN"
    plan = {**good, "h": 12}
    assert plan_fault(node, plan) is None and write(["PLAN", plan])[10:] == ["PLAN"]
    write()
    assert node.get("комитет", {"комитет": "KC"})["начало"] == text(f"block {node.h - 1}")
    assert write(["MOVE_CANCEL", {"номер": 1}])[10:] == ["PLAN", "MOVE_CANCEL"] and J(["комитет", {"комитет": "KC"}]) not in node.pairs and J(["план", {"комитет": "KC"}]) not in node.pairs
    count_labels = 0
    for change in (lambda v: v["планы"][-1].update(комитет="KB"), lambda v: v["планы"].append({**v["планы"][-1], "номер": 2}), lambda v: v["планы"].append({**v["планы"][0], "комитет": "KZ"})):
        v = copy.deepcopy(g)
        change(v)
        v["планы"].sort(key=net.triple)
        assert refused(net.genesis.put, v); count_labels += 1
    print("образцов", len(values), "снимков", len(files), "наибольшая голова", most, "часть с конвертом", len(full), "неверных genesis", count_labels)
    print(*(f"{k}: {v}" for k, v in count.items()), sep="\n")
    print("все проверки прошли")


def read_again(top, elements):
    """Элементы через байты: восстановление не получает ничего, кроме снимка."""
    data = b"".join(element_key.put(k) + element_value[k[0]].put(v) for k, v in elements)
    return open_snapshot(top, [data[i:i + PART] for i in range(0, len(data), PART)])


if __name__ == "__main__":
    {"make": make, "check": check}[sys.argv[1]]()
