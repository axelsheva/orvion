"""Вторая программа для orvion-x09.26: строит и проверяет блоки пакета chain по документам.

python3 check.py <папка out>   — experiment.txt, genesis.hex, roots.txt, blocks.txt
python3 check.py block <файл>  — один блок от искусственного состояния: строки «имя значение»
Записи блока выводятся из входов заново и сверяются с телом. Затем то же для образцов docs/d2/format-samples.json.
Подписи (назначения 84 и 85) и сертификаты (подписи и вес) здесь не проверяются.
Типы, хеши и деревья — из orvion-x09.5/author.py. Код Rust здесь не участвует.
"""
import collections, hashlib, json, os, sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "../orvion-x09.5"))
import author as a

NAMES = ("free", "reserved", "order_reserved", "pledged", "accrued_fee")
RESULTS = ("набор полон", "отказ отправителя", "отказ получателя", "срок")
count = collections.Counter()


class Differ(Exception):
    def __init__(self, field, mine, theirs):
        self.args = (field, mine, theirs)


def same(field, mine, theirs):
    if mine != theirs:
        raise Differ(field, mine, theirs)


def must(ok, field, why):
    if not ok:
        raise Differ(field, "по правилам: " + why, "блок принят")


def diff(mine, theirs, at):
    """Первое различие двух значений: (поле, моё, в блоке) или None."""
    if isinstance(mine, dict) and isinstance(theirs, dict) and mine.keys() == theirs.keys():
        pairs = [(f"{at}.{k}", mine[k], theirs[k]) for k in mine]
    elif isinstance(mine, list) and isinstance(theirs, list) and len(mine) == len(theirs):
        pairs = [(f"{at}[{i}]", x, y) for i, (x, y) in enumerate(zip(mine, theirs))]
    else:
        return None if mine == theirs else (at, mine, theirs)
    return next((d for p, x, y in pairs if (d := diff(x, y, p))), None)


# Genesis: format-net.md#genesis и #genesis-text

validator = a.Rec(("оператор", a.lab), ("алгоритм", a.alg), ("ключ голоса", a.pub), ("ключи узлов", a.List(a.pub, 4, 1)), ("вес", a.pos_num))
members = a.List(validator, 16, 4)
map_row = a.Rec(("начало", a.Fix(33)), ("конец", a.Fix(33)), ("комитет", a.lab))
map_rows = a.List(map_row, 1024, 1)
by_label = a.ascending(lambda x: (len(x["комитет"]), x["комитет"]))
genesis_rec = a.Rec(("версия", a.ver), ("chain_id", a.lab), ("время", a.U(8, 0, a.TIME_MAX)), ("rules_v", a.ver), ("реестр", a.lab),
                    ("комитеты", a.List(a.Rec(("комитет", a.lab), ("состав", members)), 64, 2, by_label)), ("карта", map_rows),
                    ("остатки", a.List(a.Rec(("право", a.b32), ("сумма", a.pos_num)), 65535, 0, a.ascending(lambda x: x["право"]))),
                    ("планы", a.List(a.Rec(("вид", a.Code("смена состава", "перенос")), ("комитет", a.lab), ("номер", a.pos_num), ("состав", members)), 1024)))


def genesis_from(text):
    g = dict(версия=1, rules_v=1, комитеты=[], карта=[], остатки=[], планы=[])
    lines = text.split("\n")
    under = None
    for line in lines[lines.index("[genesis]") + 1:]:
        if line.startswith("["):
            break
        if not line or line.startswith("#"):
            continue
        k, *f = line.split(" ")
        if k == "сеть":
            g["chain_id"], = f
        elif k == "время":
            g["время"] = int(f[0])
        elif k == "реестр":
            g["реестр"], = f
        elif k == "комитет":
            under = []
            g["комитеты"].append(dict(комитет=f[0], состав=under))
        elif k == "план":
            under = []
            g["планы"].append({"вид": {"состав": "смена состава", "перенос": "перенос"}[f[0]], "комитет": f[1], "номер": int(f[2]), "состав": under})
        elif k == "валидатор":
            mark, weight, op, vote, *nodes = f
            a.need(mark == "TEST", "нет TEST")
            under.append({"оператор": op, "алгоритм": 1, "ключ голоса": vote, "ключи узлов": nodes, "вес": int(weight)})
        elif k == "карта":
            g["карта"].append(dict(начало=f[0], конец=f[1], комитет=f[2]))
        elif k == "остаток":
            a.need(f[0] == "TEST", "нет TEST")
            g["остатки"].append(dict(право=f[1], сумма=int(f[2])))
        else:
            a.need(False, "строка genesis: " + k)
    return g


def registry_pairs(g, gid):
    """Ключи реестра в начале: format-net.md#keys. Байты: ключ и значение."""
    n = lambda v: v.to_bytes(8, "big")
    out = [(bytes([16]) + a.lab.put(c["комитет"]), n(0) + members.put(c["состав"]) + bytes.fromhex(gid) + n(g["время"]) + n(1) + b"\0")
           for c in g["комитеты"]]
    out += [(bytes([18]), n(0) + n(0) + (1).to_bytes(2, "big") + b"\0"), (bytes([19]), n(0) + map_rows.put(g["карта"]))]
    return [(a.H("ключ", k), a.H("значение", v)) for k, v in out]


# Состояние комитета и корень

def state(name, genesis, chain, rows, rights, epoch=0, map_no=0, h=0, prev=None, time=0, jh=a.ZERO.hex(), seq=0, reg=()):
    st = dict(name=name, genesis=genesis, chain=chain, rows=rows, epoch=epoch, map_no=map_no, h=h, prev=prev or genesis, time=time, jh=jh, seq=seq, reg=list(reg),
              bal={}, burned=0, pending=collections.Counter(), spent={}, busy={}, x={}, part={}, req={})
    for r, s in rights:
        if owner(st, r) == name:
            st["bal"][r] = {**dict.fromkeys(NAMES, 0), "free": s}
    return st


def position(r):
    return {"код": 1, "право": r}


def owner(st, r):
    p = "01" + r
    return next(x["комитет"] for x in st["rows"] if x["начало"] <= p < x["конец"])


def root(st):
    rows = []
    for row in st["rows"]:
        if row["комитет"] != st["name"]:
            continue
        inside = lambda r: row["начало"] <= "01" + r < row["конец"]
        pairs = [a.pair(["остаток", {"позиция": position(r), "имя": n}], b[n]) for r, b in st["bal"].items() if inside(r) for n in NAMES]
        pairs += [a.pair(["израсходован", {"позиция": position(r), "replay_key": k}], x) for (r, k), x in st["spent"].items() if inside(r)]
        rows.append(dict(начало=row["начало"], конец=row["конец"], корень=a.state_tree(pairs).hex()))
    service = [a.pair(["сжигание", {}], st["burned"])] + st["reg"]
    return a.committee_root(dict(строки=rows, **{"служебное дерево": a.state_tree(service).hex()}))


# Исполнение: a10-ledger.md#limits, #intake, #decider, #participant; a08-consensus.md#record-order

def xid(x):
    return a.op_id.put(x).hex()


def emit(st, out, kind, **fields):
    st["seq"] += 1
    out.append(dict(store_v=1, owner=st["name"], seq=st["seq"], содержание=[kind, fields]))
    return st["seq"]


def own(seq):
    return ["своя", {"seq": seq}]


def refusal(st, r, why):
    b = st["bal"].get(r, dict.fromkeys(NAMES, 0))
    return dict(причина=why, остатки={**b, "pending_credit": st["pending"][r]})


def apply_sender(st, out, h, X, X_, basis):
    """Итог и сразу применение у A: A и D — один комитет."""
    seq = emit(st, out, "RESULT", op_id=X, основание=basis, height=h)
    X_["result"] = basis
    i, fee = X_["bind"]["намерение"], X_["bind"]["fee"]
    r, total = i["source"], i["amount"] + fee
    key = (r, i["replay_key"])
    if X_["a"] == "отказ":
        post = ["нет", {}]
    elif basis == "набор полон":
        burn = X_["bind"]["fee_base"] // 2
        st["bal"][r]["reserved"] -= total
        st["bal"][r]["accrued_fee"] += fee - burn
        st["burned"] += burn
        st["spent"][key] = X
        del st["busy"][key]
        X_["a"] = "commit"
        post = ["списание", dict(released=total, accrued=fee - burn, burned=burn)]
    else:
        st["bal"][r]["reserved"] -= total
        st["bal"][r]["free"] += total
        del st["busy"][key]
        X_["a"] = "abort"
        post = ["возврат", {"amount": total}]
    emit(st, out, "APPLY", op_id=X, сторона="отправитель", итог=own(seq), проводка=post)
    if len(X_["bind"]["members"]) == 1:        # местный перевод: получатель тоже здесь
        apply_recipient(st, out, X_["bind"], basis == "набор полон", own(seq), "местный итог")


def receive(st, out, b):
    """Получатель: проверки a10-ledger.md#limits, подготовка или отказ."""
    X, to, m = b["op_id"], b["намерение"]["recipient"], b["намерение"]["amount"]
    bal = st["bal"].get(to, dict.fromkeys(NAMES, 0))
    if sum(bal.values()) + st["pending"][to] + m > a.MAX:
        emit(st, out, "REFUSE", сторона="получатель", привязка=b, **refusal(st, to, "LIMIT"))
        st["part"][xid(X)] = dict(bind=b, s="отказ")
    else:
        emit(st, out, "PREPARE", сторона="получатель", привязка=b, сумма=m)
        st["pending"][to] += m
        st["part"][xid(X)] = dict(bind=b, s="готов")
    return st["part"][xid(X)]["s"]


def apply_recipient(st, out, b, commit, ground, at):
    X, to, m = b["op_id"], b["намерение"]["recipient"], b["намерение"]["amount"]
    s = st["part"].get(xid(X), {}).get("s", "нет")
    must(s in ("нет", "готов", "отказ") and (not commit or s == "готов"), at, f"итог в состоянии «{s}»: повтор или остановка")
    if s == "готов":
        st["pending"][to] -= m
    if commit:
        st["bal"].setdefault(to, dict.fromkeys(NAMES, 0))["free"] += m
    post = ["нет", {}] if s != "готов" else ["зачисление" if commit else "отмена", {"amount": m}]
    emit(st, out, "APPLY", op_id=X, сторона="получатель", итог=ground, проводка=post)
    st["part"][xid(X)] = dict(bind=b, s="commit" if commit else "abort")


def evidence(st, out, h, X, side, verdict, ground):
    X_ = st["x"][xid(X)]
    emit(st, out, "EVIDENCE", op_id=X, сторона=side, verdict=verdict, основание=ground, height=h)
    X_["ev"][side] = verdict
    if verdict != "PREPARED":
        apply_sender(st, out, h, X, X_, "отказ отправителя" if side == "отправитель" else "отказ получателя")
    elif len(X_["ev"]) == 2:
        apply_sender(st, out, h, X, X_, "набор полон")


def submit(st, out, h, f, at):
    key, i = f["запрос"], f["намерение"]
    r, m = i["source"], i["amount"]
    X = a.make_op_id(st["genesis"], i)
    must(key["chain_id"] == i["chain_id"] == st["chain"], at, "чужая сеть")
    must(key["method"] == "подача" and key["request_id"]["позиция"] == position(r), at, "метод или позиция запроса")
    must(key["authority"] == a.right(bytes.fromhex(f["обращение"]["ключ"])) == r, at, "право обращения")
    must(a.right(bytes.fromhex(f["разрешение"]["ключ"])) == r, at, "право разрешения")
    must(1 <= m and m + i["fee_limit"] <= a.MAX and r != i["recipient"], at, "отказ формы: сумма или то же право")
    must(owner(st, r) == st["name"], at, "позиция чужого комитета")
    rk = a.request_key.put(key)
    must(rk not in st["req"], at, "R уже записан: повтор или конфликт, записи нет")
    st["req"][rk] = i
    if xid(X) in st["x"]:
        emit(st, out, "LINK", запрос=key, op_id=X, намерение=i)
        return
    fee = 0                                    # платы в P1 нет: a08-consensus.md#executed
    if h > i["expiry"]:
        emit(st, out, "DENY", запрос=key, op_id=X, намерение=i, height=h, fee=fee, ответ="EXPIRED")
        return
    A, B = st["name"], owner(st, i["recipient"])
    bind = dict(op_id=X, намерение=i, rules_v=1, epoch=st["epoch"], bound_map=st["map_no"], members=[A] if A == B else [A, B], decider=A,
                fee=fee, fee_base=0)
    emit(st, out, "BIND", запрос=key, привязка=bind)
    X_ = st["x"][xid(X)] = dict(bind=bind, ev={}, result=None, a="отказ")
    b = st["bal"].get(r, dict.fromkeys(NAMES, 0))
    k = (r, i["replay_key"])
    why = ("REPLAY" if k in st["spent"] or k in st["busy"] else None if m + fee <= b["free"]
           else "CONFLICT" if m + fee <= b["free"] + b["reserved"] else "INSUFFICIENT")
    if why:
        seq = emit(st, out, "REFUSE", сторона="отправитель", привязка=bind, **refusal(st, r, why))
    else:
        b["free"] -= m + fee
        b["reserved"] += m + fee
        st["busy"][k] = X
        X_["a"] = "готов"
        seq = emit(st, out, "PREPARE", сторона="отправитель", привязка=bind, сумма=m + fee)
    if A != B:
        evidence(st, out, h, X, "отправитель", why or "PREPARED", own(seq))
        return
    # a08-consensus.md#local: учёта нет; после отказа A получателя не проверяют
    basis = "отказ отправителя" if why else "набор полон" if receive(st, out, bind) == "готов" else "отказ получателя"
    apply_sender(st, out, h, X, X_, basis)


def status(st, out, h, f, at):
    key, X = f["запрос"], f["op_id"]
    must(key["chain_id"] == st["chain"], at, "чужая сеть")
    must(key["method"] == "статус" and key["request_id"]["позиция"] == X["позиция"], at, "метод или позиция запроса")
    must(key["authority"] == a.right(bytes.fromhex(f["обращение"]["ключ"])), at, "право обращения")
    must(owner(st, X["позиция"]["право"]) == st["name"], at, "позиция чужого комитета")
    rk = a.request_key.put(key)
    must(rk not in st["req"], at, "S уже записан: повтор или конфликт, записи нет")
    st["req"][rk] = (X, f["expiry"])
    X_ = st["x"].get(xid(X))
    answer = "не привязана" if X_ is None else "PENDING" if X_["result"] is None else "COMMIT" if X_["result"] == "набор полон" else "ABORT"
    emit(st, out, "READ", запрос=key, op_id=X, expiry=f["expiry"], position=st["seq"], height=h, ответ=answer)


def confirm(st, out, h, src, p, block, aborts, binds, fresh_abort, at):
    r = p["запись"]
    kind, f = r["содержание"]
    head = src["заголовок"]
    c = head["комитет"]
    ground = ["чужая", {"комитет": c, "блок": a.block_id(head), "место": p["место"]}]
    must(c != st["name"] and r["owner"] == c, at, "запись не того комитета")
    me = st["name"]
    if kind == "BIND":
        b = f["привязка"]
        X, i = b["op_id"], b["намерение"]
        must(c == b["decider"] == owner(st, i["source"]) and b["members"] == [c, me] and owner(st, i["recipient"]) == me, at, "участники привязки не по карте")
        if xid(X) in fresh_abort:              # format.md#block: ABORT той же X в этом блоке
            fresh_abort.remove(xid(X))
            count["привязок без записей из-за ABORT в том же блоке"] += 1
            return
        must(xid(X) not in st["part"], at, "у участника уже есть ответ по X: повтор, записи нет")
        receive(st, out, b)
    elif kind in ("PREPARE", "REFUSE"):
        b = f["привязка"]
        X = b["op_id"]
        X_ = st["x"].get(xid(X))
        must(X_ and f["сторона"] == "получатель" and X_["bind"] == b and b["members"][1:] == [c], at, "свидетельство не к нашей привязке")
        must("получатель" not in X_["ev"] and X_["result"] is None and h <= b["намерение"]["expiry"], at, "свидетельство повторное, после итога или после срока: записи нет")
        evidence(st, out, h, X, "получатель", "PREPARED" if kind == "PREPARE" else f["причина"], ground)
    elif kind == "RESULT":
        X = f["op_id"]
        part = st["part"].get(xid(X))
        b = part["bind"] if part else binds.get(xid(X))
        must(b, at, "нет ни подготовки, ни BIND в этом блоке")
        must(c == b["decider"] and b["members"][1:] == [me], at, "итог не того комитета")
        apply_recipient(st, out, b, f["основание"] == "набор полон", ground, at)
    else:
        must(False, at, f"подтверждение записи {kind} записей не даёт")


def execute(st, h, body, accepted):
    out = []
    emit(st, out, "HEIGHT", прежняя=st["h"], новая=h, epoch=st["epoch"])
    late = sorted((xid(X_["bind"]["op_id"]), X_) for X_ in st["x"].values() if X_["result"] is None and X_["bind"]["намерение"]["expiry"] < h)
    for _, X_ in late[:256]:
        apply_sender(st, out, h, X_["bind"]["op_id"], X_, "срок")

    sources, used = body["источники"], []
    aborts, binds = set(), {}
    for n, (kind, f) in enumerate(body["входы"]):
        if kind != "подтверждение":
            continue
        at, p = f"вход {n}", f["путь"]
        must(f["источник"] < len(sources), at, "нет такого источника")
        src = sources[f["источник"]]
        head = src["заголовок"]
        must(head["genesis_id"] == st["genesis"] and head["chain_id"] == st["chain"], at, "чужая сеть")
        bid = a.block_id(head)
        must(bid in accepted and accepted[bid][0] == head, at, "блок источника не был принят раньше")
        try:
            a.verify_path(src, p)
        except a.Refuse as e:
            must(False, at, f"путь: {e}")
        must(accepted[bid][1][p["место"]] == p["запись"], at, "записи нет на этом месте принятого блока")
        count["проверено путей"] += 1
        k, g = p["запись"]["содержание"]
        if k == "RESULT" and g["основание"] != "набор полон":
            aborts.add(xid(g["op_id"]))
        if k == "BIND":
            binds[xid(g["привязка"]["op_id"])] = g["привязка"]
        if f["источник"] not in used:
            used.append(f["источник"])
    same("порядок источников по первому использованию", list(range(len(sources))), used)
    same("повторы источников", len(sources), len({a.block_id(s["заголовок"]) for s in sources}))

    fresh_abort = {x for x in aborts & binds.keys() if x not in st["part"]}
    for n, (kind, f) in enumerate(body["входы"]):
        at = f"вход {n} «{kind}»"
        if kind == "подача":
            submit(st, out, h, f, at)
        elif kind == "статус":
            status(st, out, h, f, at)
        else:
            confirm(st, out, h, sources[f["источник"]], f["путь"], out, aborts, binds, fresh_abort, at)
    return out


def check_block(st, b, accepted, time_of_prev=True):
    """Проверяет блок и переводит состояние. Возвращает ID и корень."""
    hd, body = b["заголовок"], b["тело"]
    h = st["h"] + 1
    for field, mine in (("h", h), ("прежний", st["prev"]), ("epoch", st["epoch"]), ("комитет", st["name"]), ("genesis_id", st["genesis"]),
                        ("chain_id", st["chain"]), ("rules_v", 1), ("версия", 1)):
        same(field, mine, hd[field])
    if hd["время"] <= st["time"]:
        raise Differ("время", f"больше {st['time']}", hd["время"])
    want = execute(st, h, body, accepted)
    got = body["записи"]
    for i, (x, y) in enumerate(zip(want, got)):
        if d := diff(x, y, f"запись {i}"):
            raise Differ(*d)
    same("число записей тела", len(want), len(got))
    same("записей", len(want), hd["записей"])
    jh = a.journal_hash(st["jh"], want)
    same("хеш журнала", jh, hd["хеш журнала"])
    same("хеш тела", a.H("тело", a.body.put(body)).hex(), hd["хеш тела"])
    top = root(st)
    same("корень", top, hd["корень"])
    bid = a.block_id(hd)
    st.update(h=h, prev=bid, time=hd["время"], jh=jh)
    accepted[bid] = (hd, want)
    return bid, top


def tally(st, b, genesis_rights):
    records = b["тело"]["записи"]
    count[f"блоков {st['name']}"] += 1
    count["пустых высот (только HEIGHT)"] += len(records) == 1
    for name in ("местных COMMIT", "местных отказов отправителя", "местных отказов получателя"):
        count[name] += 0
    for r in records:
        kind, f = r["содержание"]
        count[f"записей {kind}"] += 1
        if kind == "RESULT" and len(st["x"][xid(f["op_id"])]["bind"]["members"]) == 1:
            count[{"набор полон": "местных COMMIT", "отказ отправителя": "местных отказов отправителя",
                   "отказ получателя": "местных отказов получателя"}[f["основание"]]] += 1
        if kind == "RESULT":
            count[f"итог {'COMMIT' if f['основание'] == 'набор полон' else 'ABORT'}: {f['основание']}"] += 1
        if kind == "REFUSE":
            count[f"отказ {f['сторона']}: {f['причина']}"] += 1
        if kind == "APPLY":
            post = f["проводка"][0]
            count[f"проводка {post}"] += 1
    for kind, f in (r["содержание"] for r in records):
        if kind != "APPLY" or f["проводка"][0] not in ("зачисление", "списание"):
            continue
        X = xid(f["op_id"])
        if f["проводка"][0] == "зачисление":
            count["зачислений праву не из genesis"] += st["part"][X]["bind"]["намерение"]["recipient"] not in genesis_rights
        else:
            count["списаний с права не из genesis"] += st["x"][X]["bind"]["намерение"]["source"] not in genesis_rights


def money(states):
    """Сверка a10-ledger.md#check: остатки, сумма в пути, сжигание."""
    held = sum(sum(b.values()) for st in states.values() for b in st["bal"].values())
    burned = sum(st["burned"] for st in states.values())
    transit = 0
    for st in states.values():
        for k, X_ in st["x"].items():
            i, fee = X_["bind"]["намерение"], X_["bind"]["fee"]
            credited = states[X_["bind"]["members"][-1]]["part"].get(k, {}).get("s") == "commit"
            if X_["a"] == "готов":
                transit += fee if credited else i["amount"] + fee
            elif X_["a"] == "commit" and not credited:
                transit += i["amount"]
    return held, transit, burned


def report(states, total, source, complete):
    for k in sorted(count):
        print(f"  {k}: {count[k]}")
    held, transit, burned = money(states)
    print(f"деньги: остатки {held} + в пути {transit} + сожжено {burned} = {held + transit + burned}; в {source} {total}")
    if complete and held + transit + burned != total:
        print(f"РАСХОЖДЕНИЕ: сумма не сходится с {source}")
        return True
    return False


def one_block(file):
    """Один блок от состояния из файла. Сумма остатков может быть больше MAX: состояние искусственное."""
    v, rows, rights, maps = {}, [], [], set()
    for line in open(file, encoding="utf-8").read().split("\n"):
        if not line:
            continue
        k = "хеш журнала" if line.startswith("хеш журнала ") else line.split(" ")[0]
        f = line[len(k) + 1:].split(" ")
        if k == "карта":
            maps.add(int(f[0]))
            rows.append(dict(начало=f[1], конец=f[2], комитет=f[3]))
        elif k == "остаток":
            rights.append((f[0], int(f[1])))
        else:
            a.need(k not in v, "повтор строки " + k)
            v[k], = f
    map_no, = maps
    st = state(v["комитет"], v["genesis_id"], v["сеть"], rows, rights, epoch=int(v["эпоха"]), map_no=map_no, h=int(v["высота"]),
               prev=v["прежний"], time=int(v["время"]), jh=v["хеш журнала"], seq=int(v["seq"]))
    a.need(len(st["bal"]) == len(rights), "остаток повторён или право чужого комитета")
    bad = root(st) != v["корень"]
    if bad:
        print(f"РАСХОЖДЕНИЕ начальный корень: мой {root(st)}, в файле {v['корень']}")
    else:
        print("начальный корень совпал", v["корень"])
    try:
        b = a.read(a.block, bytes.fromhex(v["блок"]))
        bid, top = check_block(st, b, {})
    except (Differ, a.Refuse) as e:
        field, mine, theirs = e.args if isinstance(e, Differ) else ("чтение", "байты блока", str(e))
        print(f"РАСХОЖДЕНИЕ поле «{field}»:\n  моё:    {a.short(mine)}\n  в блоке: {a.short(theirs)}")
        return True
    tally(st, b, dict(rights))
    bad = report({st["name"]: st}, sum(s for _, s in rights), "файле", True) or bad
    print(f"принят блок {st['name']} {st['h']} {bid} {top}")
    return bad


def run(folder):
    bad = False
    read = lambda n: open(os.path.join(folder, n), encoding="utf-8").read()
    g = genesis_from(read("experiment.txt"))
    raw = genesis_rec.put(g)
    gid = hashlib.sha256(b"\x01" + raw).hexdigest()       # назначение 01: format.md#purposes
    theirs = bytes.fromhex(read("genesis.hex").strip())
    if raw != theirs:
        at = next((i for i, (x, y) in enumerate(zip(raw, theirs)) if x != y), min(len(raw), len(theirs)))
        print(f"РАСХОЖДЕНИЕ genesis: байт {at}; длина моя {len(raw)}, в файле {len(theirs)}; мой {raw[at:at + 8].hex()}, в файле {theirs[at:at + 8].hex()}")
        bad = True
    print("genesis ID", gid, "байт", len(raw))

    rights = [(x["право"], x["сумма"]) for x in g["остатки"]]
    states = {c["комитет"]: state(c["комитет"], gid, g["chain_id"], g["карта"], rights, time=g["время"],
                                  reg=registry_pairs(g, gid) if c["комитет"] == g["реестр"] else ()) for c in g["комитеты"]}
    roots = dict(line.split(" ") for line in read("roots.txt").split("\n") if line)
    for c in sorted(states.keys() | roots.keys()):
        mine = root(states[c]) if c in states else None
        if mine != roots.get(c):
            print(f"РАСХОЖДЕНИЕ {c} высота 0 начальный корень: мой {mine}, в файле {roots.get(c)}")
            bad = True
    print("начальных корней", len(roots))

    accepted, stopped, lines = {}, set(), []
    for n, line in enumerate(x for x in read("blocks.txt").split("\n") if x):
        c, hx = line.split(" ")
        if c in stopped:
            count[f"пропущено после расхождения {c}"] += 1
            continue
        height = states[c]["h"] + 1
        try:
            b = a.read(a.block, bytes.fromhex(hx))
            bid, top = check_block(states[c], b, accepted)
        except (Differ, a.Refuse) as e:
            field, mine, theirs = e.args if isinstance(e, Differ) else ("чтение", "байты блока", str(e))
            print(f"РАСХОЖДЕНИЕ {c} высота {height} (строка {n + 1}) поле «{field}»:\n  моё:    {a.short(mine)}\n  в блоке: {a.short(theirs)}")
            stopped.add(c)
            bad = True
            continue
        tally(states[c], b, dict(rights))
        lines.append(f"{c} {height} {bid} {top}")

    bad = report(states, sum(s for _, s in rights), "genesis", not stopped) or bad
    print("принято блоков", len(lines), "SHA-256 списка", hashlib.sha256("".join(x + "\n" for x in sorted(lines)).encode()).hexdigest())
    return bad


def samples():
    """Образцы format-samples.json: KA 40–41 и KB 7–8, эпоха 2. Начало задано как в make() author.py."""
    j = json.load(open(a.SAMPLES, encoding="utf-8"))
    facts, s = j["общее"], j["образцы"]
    text = lambda t: hashlib.sha256(b"TEST ORVION " + t.encode()).hexdigest()
    A, B = facts["право A"], facts["право B"]
    middle = "0150" + "00" * 31
    rows = [dict(начало="00" * 33, конец=middle, комитет="KA"), dict(начало=middle, конец="ff" * 33, комитет="KB")]
    start = lambda c, h, seq, r, free: state(c, text("genesis"), "TESTNET", rows, [(r, free)], epoch=2, map_no=5, h=h,
                                             prev=text(f"{c} block {h}"), jh=text(f"{c} journal {h}"), seq=seq)
    states = {"KA": start("KA", 39, 100, A, 100), "KB": start("KB", 6, 20, B, 7)}
    accepted, ids, bad = {}, {}, False
    for c, h in (("KA", 40), ("KB", 7), ("KA", 41), ("KB", 8)):
        try:
            b = a.read(a.block, bytes.fromhex(s[f"заголовок {c} {h}"]["hex"] + s[f"тело {c} {h}"]["hex"]))
            ids[c, h] = check_block(states[c], b, accepted)
        except (Differ, a.Refuse) as e:
            print(f"РАСХОЖДЕНИЕ образец {c} {h}: {a.short(list(e.args))}")
            return True
        print(f"образец {c} {h}: совпал, ID {ids[c, h][0][:16]}…, корень {ids[c, h][1][:16]}…")
    for name, mine in (("корень KA 41", ids["KA", 41][1]), ("ID блока KA 41", ids["KA", 41][0])):
        if mine != facts[name]:
            print(f"РАСХОЖДЕНИЕ {name}: мой {mine}, в образцах {facts[name]}")
            bad = True
    return bad


if __name__ == "__main__":
    if sys.argv[1] == "block":
        bad = one_block(sys.argv[2])
    else:
        bad = run(sys.argv[1])
        count.clear()
        bad = samples() or bad
    print("ЕСТЬ РАСХОЖДЕНИЯ" if bad else "ВСЁ СОВПАЛО")
    sys.exit(bad)
