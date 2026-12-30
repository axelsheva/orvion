"""Порчи проверки снимка: docs/d2/format-snapshot-refusals.json. Запуск: python3 refusals.py

Чтение головы и элементов — программа автора описания, records/evidence/orvion-x09.15/author.py, с правилами набора orvion-x09.16.
Пять шагов docs/d2/format-move.md#snapshot эта программа проверяет сама: ответы даёт она, а не код Rust.
"""
import re
import importlib.util, json, pathlib, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
spec = importlib.util.spec_from_file_location("move_refusals", HERE.parent / "orvion-x09.16/refusals.py")
x = importlib.util.module_from_spec(spec)
spec.loader.exec_module(x)
m, core, net, NAMES = x.m, x.core, x.net, x.r.NAMES
OUT = HERE.parents[2] / "docs/d2/format-snapshot-refusals.json"
DATA = json.load(open(m.SAMPLES))
PART = m.PART
ZERO = "00" * 32


# Чтение

def read_key(s):
    return m.element_key.get(s)


def read_element(s):
    k = read_key(s)
    v = m.element_value[k[0]].get(s)
    core.need(k[0] != "диапазон" or k[1]["начало"] < v["конец"], "связь полей")
    return [k, v]


def elements(stream):
    """Элементы верного потока и байты каждого."""
    s, out = core.In(stream), []
    while s.i < len(s.b):
        start = s.i
        e = read_element(s)
        out.append((e, stream[start:s.i]))
    return out


def pack(e):
    return m.element_key.put(e[0]) + m.element_value[e[0][0]].put(e[1])


def cut(stream):
    return [stream[i:i + PART] for i in range(0, len(stream), PART)]


# Проверка: пять шагов

def check(want, head, parts):
    """want — чего просят, head — байты головы, parts — части в порядке прихода. Ответ и открытые X."""
    top = core.read(m.head, head)
    area = top["область"]
    asked = ["диапазон", {"начало": want["диапазон"][0], "конец": want["диапазон"][1]}] if "диапазон" in want else ["комитет", {}]
    if (core.H("снимок", head).hex() != want["хеш"] or area != asked
            or any(top[f] != want[f] for f in ("genesis_id", "chain_id", "комитет", "h"))):
        return "1", None
    buf, start, before, found, got = b"", 0, None, [], 0
    for i, d in enumerate(parts):
        length = PART if i + 1 < len(top["части"]) else top["байт"] - PART * i
        if i >= len(top["части"]) or len(d) != length or m.part_hash(i, d) != top["части"][i]:
            return "2", None
        buf, got = buf[start:] + d, got + 1
        start = 0
        while start < len(buf):
            s = core.In(buf)
            s.i = start
            try:
                read_key(s)
                key = buf[start:s.i]
                if before is not None and key <= before:
                    return "3 порядок", None
                s.i = start
                e = read_element(s)
            except core.Refuse as why:
                if NAMES[str(why)] == "обрыв":
                    break
                return "3 " + NAMES[str(why)], None
            found.append(e)
            before, start = key, s.i
    if got < len(top["части"]):
        return "2", None
    if start < len(buf):
        return "3 обрыв", None
    if len(found) != top["элементов"]:
        return "3 связь", None
    ranges = [(k[1]["начало"], v["конец"]) for k, v in found if k[0] == "диапазон"]
    inside = lambda w: any(a <= w < b for a, b in ranges)
    open_x = []
    for k, v in found:
        where, linked = [], True
        if k[0] in ("остаток", "израсходован"):
            where = [m.key_place(*k)]
        elif k[0] == "операция":
            seen = set()
            for r in v["записи"]:
                kind, f = r["запись"]["содержание"]
                bound = f.get("привязка")
                linked &= (bound or f)["op_id"] == k[1]["op_id"]
                if kind in ("BIND", "PREPARE", "REFUSE"):
                    linked &= bound["намерение"]["recipient"] == v["получатель"]
                where.append(m.record_place({"op_id": k[1]["op_id"], "получатель": v["получатель"]}, r["запись"]))
                seen.add((kind, f.get("сторона")))
            kinds = {kind for kind, _ in seen}
            if ("BIND" in kinds and not ("RESULT" in kinds and ("APPLY", "отправитель") in seen)
                    or ("PREPARE", "получатель") in seen and ("APPLY", "получатель") not in seen):
                open_x.append(core.op_id.put(k[1]["op_id"]).hex())
        elif k[0] == "запрос":
            where = [core.position.put(k[1]["запрос"]["request_id"]["позиция"]).hex()]
            linked = v[0] == "привязка" or v[1]["запись"]["содержание"][1]["запрос"] == k[1]["запрос"]
        elif k[0] == "служебная":
            linked = v["запись"]["seq"] == k[1]["seq"]
        if not linked or not all(map(inside, where)):
            return "4", None
    if area[0] == "диапазон":
        kinds = [k[0] for k, _ in found]
        r = (area[1]["начало"], area[1]["конец"])
        if ranges != [r] or kinds.count("сжигание") != 1 or set(kinds) & {"комитет", "план", "реестр", "карта", "служебная"}:
            return "4", None
    if len(ranges) > 1024 or any(a[1] > b[0] for a, b in zip(ranges, ranges[1:])):
        return "5", None
    roots = m.roots_of([e for e in found if e[0][0] in core.pair_value], {a: (b, 0) for a, b in ranges})
    if roots != top["корни"] or area[0] == "комитет" and core.committee_root(roots) != want["корень заголовка"]:
        return "5", None
    return "верно", open_x


# Основы: сохранённые снимки и снимок из трёх частей

def base_head(name):
    return bytes.fromhex("".join(DATA["образцы"][f"голова {name}"]["hex"]))


def base_stream(name):
    return bytes.fromhex("".join(sum(DATA["общее"]["снимки"][name]["части"], [])))


def wanted(head, committee_root=None):
    top = core.read(m.head, head)
    want = {"хеш": core.H("снимок", head).hex(), **{f: top[f] for f in ("genesis_id", "chain_id", "комитет", "h")}}
    if top["область"][0] == "диапазон":
        want["диапазон"] = [top["область"][1]["начало"], top["область"][1]["конец"]]
    else:
        want["корень заголовка"] = committee_root
    return want


def rebuilt(head, stream, count=None, **changes):
    """Голова того же снимка под новый поток: число, длина и хеши частей."""
    top = core.read(m.head, head)
    top["элементов"] = len(elements(stream)) if count is None else count
    top["байт"] = len(stream)
    top["части"] = [m.part_hash(n, d) for n, d in enumerate(cut(stream))]
    top |= changes
    return m.head.put(top)


def rooted(head, items):
    """Голова с корнями, посчитанными по элементам."""
    stream = b"".join(map(pack, items))
    ranges = {k[1]["начало"]: (v["конец"], 0) for k, v in items if k[0] == "диапазон"}
    roots = m.roots_of([e for e in items if e[0][0] in core.pair_value], ranges)
    return rebuilt(head, stream, len(items), корни=roots), stream, roots


ROOTS = {f"{c} {b['h']}": b["корень"] for c, blocks in DATA["общее"]["ход"].items() for b in blocks if isinstance(b, dict) and "корень" in b}
BASES = {name: {"голова": base_head(name), "поток": base_stream(name)} for name in DATA["общее"]["снимки"]}
for name, base in BASES.items():
    base["просят"] = wanted(base["голова"], ROOTS.get(name))
    assert base["просят"]["хеш"] == DATA["общее"]["снимки"][name]["хеш"], name

COPIES, RANDOM = 15_000, "117d25b879a13ed7a1219913f74aa72c"


def three_parts():
    """KA 4, 15 000 копий одного «запроса» и один новый «израсходован»."""
    items = elements(BASES["KA 4"]["поток"])
    one = next(b for (k, _), b in items if k[0] == "запрос" and k[1]["запрос"]["request_id"]["случайная часть"] == RANDOM)
    at = one.index(bytes.fromhex(RANDOM))
    copies = [one[:at] + n.to_bytes(16, "big") + one[at + 16:] for n in range(COPIES)]
    (k, v), _ = next(i for i in items if i[0][0][0] == "израсходован")
    spent = [["израсходован", {**k[1], "replay_key": core.H("тело", b"TEST ORVION snapshot spent")[:16].hex()}], v]
    stream = b"".join(sorted([b for _, b in items] + copies + [pack(spent)]))
    every = [e for e, _ in elements(stream)]
    head, again, _ = rooted(BASES["KA 4"]["голова"], every)
    assert again == stream and len(cut(stream)) == 3
    recipe = {"из": "KA 4", "копий": COPIES, "копируют": one.hex(), "случайная часть с байта": at, "добавить": pack(spent).hex()}
    return head, stream, recipe


head3, stream3, RECIPE = three_parts()
BASES["три части"] = {"голова": head3, "поток": stream3, "просят": wanted(head3)}


def bounds(stream):
    """Начало и длина элемента на каждой из двух границ частей и место ключа."""
    s, out = core.In(stream), []
    while s.i < len(s.b):
        start = s.i
        read_key(s)
        key = s.i - start
        s.i = start
        read_element(s)
        for edge in (PART, 2 * PART):
            if start < edge < s.i:
                out.append((start, s.i - start, key, edge - start))
    return out


FIRST, SECOND = bounds(stream3)
assert FIRST[3] < FIRST[2] and SECOND[3] > SECOND[2], (FIRST, SECOND)     # первая граница в ключе, вторая в значении


# Случаи

CASES = []


def spans(old, new):
    """Новый поток как куски старого и вставки: общее начало, общий конец и середина."""
    a = next((i for i in range(min(len(old), len(new))) if old[i] != new[i]), min(len(old), len(new)))
    z = 0
    while z < min(len(old), len(new)) - a and old[-1 - z] == new[-1 - z]:
        z += 1
    out = [[0, a]] if a else []
    if new[a:len(new) - z]:
        out.append(new[a:len(new) - z].hex())
    if z:
        out.append([len(old) - z, len(old)])
    return out


def case(name, base, answer, head=None, stream=None, parts=None, send=None, **want):
    """parts — порча частей {номер: что}, send — какие части и в каком порядке шлют, want — другой вход проверки.

    Ответ, названный здесь, сверяется с ответом проверки: случай обязан портить именно то, что назван.
    """
    b = BASES[base]
    head, stream = head or b["голова"], b["поток"] if stream is None else stream
    ask = {**b["просят"], "хеш": core.H("снимок", head).hex()}
    if {"диапазон", "корень заголовка"} & set(want):                  # другая область заменяет прежнюю целиком
        ask = {k: v for k, v in ask.items() if k not in ("диапазон", "корень заголовка")}
    ask |= want
    pieces = cut(stream)
    for i, how in (parts or {}).items():
        d = pieces[i]
        pieces[i] = {"байт": d[:-1] + bytes([d[-1] ^ 1]), "короче": d[:-1], "длиннее": d + b"\0"}[how]
    order = list(range(len(pieces))) if send is None else send
    got, open_x = check(ask, head, [pieces[i] for i in order])
    assert got == answer, (name, base, got, answer)
    row = {"имя": name, "снимок": base, "ответ": got}
    if head != b["голова"]:
        row["голова"] = head.hex()
    if ask != b["просят"]:
        row["просят"] = {k: v for k, v in ask.items() if b["просят"].get(k) != v}
    if stream != b["поток"]:
        row["поток"] = spans(b["поток"], stream)
    if parts:
        row["портят"] = [[i, how] for i, how in parts.items()]
    if send is not None:
        row["шлют"] = send
    if open_x is not None:
        row["открытые"] = open_x
    CASES.append(row)


def items_of(base):
    return [e for e, _ in elements(BASES[base]["поток"])]


def recount(name, base, answer, stream, count=None, **kw):
    """Случай с другим потоком: число, длина и хеши частей пересчитаны."""
    count = len(items_of(base)) if count is None else count
    case(name, base, answer, head=rebuilt(BASES[base]["голова"], stream, count), stream=stream, **kw)


def of(items, kind, nth=0):
    return [i for i, e in enumerate(items) if e[0][0] == kind][nth]


def changed(base, i, edit):
    """Элементы основы, где у элемента i правка edit над копией."""
    items = items_of(base)
    e = json.loads(json.dumps(items[i]))
    edit(e)
    items[i] = e
    return items


def flip(value, at=-1):
    """Другие шестнадцать цифр на том же месте."""
    at %= len(value)
    return value[:at] + ("0" if value[at] != "0" else "1") + value[at + 1:]


def linked(name, base, items, answer="4"):
    """Элементы изменены: голова пересчитана, корни прежние."""
    stream = b"".join(map(pack, items))
    case(name, base, answer, head=rebuilt(BASES[base]["голова"], stream, len(items)), stream=stream)


def build():
    # Сохранённые снимки верны
    for name in BASES:
        case("верный", name, "верно")

    # Шаг 1
    k = BASES["KA 4"]["просят"]
    for base in ("KA 4", "KA 13"):
        w = BASES[base]["просят"]
        case("чужой хеш", base, "1", хеш=flip(w["хеш"]))
        case("чужой genesis_id", base, "1", genesis_id=flip(w["genesis_id"]))
        case("чужой chain_id", base, "1", chain_id="TESTNEU")
        case("чужой комитет", base, "1", комитет="KB")
        case("чужая высота", base, "1", h=w["h"] + 1)
    a, b = k["диапазон"]
    case("чужое начало области", "KA 4", "1", диапазон=[flip(a, 5), b])
    case("чужой конец области", "KA 4", "1", диапазон=[a, flip(b, 5)])
    case("другая область", "KA 4", "1", **{"корень заголовка": ZERO})
    case("другая область", "KA 13", "1", диапазон=k["диапазон"])

    # Шаг 2
    case("нет части", "KA 4", "2", send=[])
    case("лишняя часть", "KA 4", "2", send=[0, 0])
    for how in ("байт", "короче", "длиннее"):
        case(f"часть {how}", "KA 4", "2", parts={0: how})
    case("нет последней части", "три части", "2", send=[0, 1])
    top = core.read(m.head, BASES["KA 4"]["голова"])
    for d in (-1, 1):                                                 # хеш части верен, а длина не та, что задаёт голова
        case(f"байт головы {d:+}", "KA 4", "2", head=rebuilt(BASES["KA 4"]["голова"], BASES["KA 4"]["поток"], top["элементов"], байт=top["байт"] + d))
    case("части переставлены", "три части", "2", send=[1, 0, 2])
    case("вторая часть повторена", "три части", "2", send=[0, 1, 1])
    case("четвёртая часть", "три части", "2", send=[0, 1, 2, 2])

    # Шаг 3
    base, stream = "KA 4", BASES["KA 4"]["поток"]
    items = elements(stream)
    blobs = [b for _, b in items]
    n = len(blobs)
    put = lambda i, b: b"".join(blobs[:i] + [b] + blobs[i + 1:])
    recount("порядок ключей", base, "3 порядок", b"".join([blobs[1], blobs[0]] + blobs[2:]))
    recount("повтор ключа", base, "3 порядок", b"".join(blobs[:1] + blobs), n + 1)
    recount("второй элемент 2", base, "3 порядок", b"".join(sorted(blobs + [blobs[of(items_of(base), "сжигание")]])), n + 1)
    for d in (-1, 1):
        recount(f"число элементов {d:+}", base, "3 связь", stream, n + d)
    recount("обрезан последний элемент", base, "3 обрыв", stream[:-1], n)
    recount("байт 1 после элементов", base, "3 обрыв", stream + b"\x01", n)
    recount("байт 0 после элементов", base, "3 код", stream + b"\0", n)
    recount("код 36", base, "3 код", stream + b"\x24", n)
    op = of(items_of(base), "операция")
    key = len(m.element_key.put(items[op][0][0]))
    blob = blobs[op]
    count_at = key + 32                                              # после кода, op_id и получателя
    record_at = count_at + 4 + 8 + 4                                 # список, h и место первой записи
    owner = record_at + 2
    edit = lambda at, new, size: put(op, blob[:at] + new + blob[at + size:])
    recount("записей 0", base, "3 предел", edit(count_at, (0).to_bytes(4, "big"), 4), n)
    recount("записей 9", base, "3 предел", edit(count_at, (9).to_bytes(4, "big"), 4), n)
    recount("версия записи 2", base, "3 версия", edit(record_at, b"\0\x02", 2), n)
    recount("метка записи пустая", base, "3 метка", edit(owner, b"\0", 1), n)
    rng = of(items_of(base), "диапазон")
    rb = blobs[rng]
    recount("начало не меньше конца", base, "3 связь", put(rng, rb[:34] + rb[1:34] + rb[67:]), n)
    reg = elements(BASES["REG 315"]["поток"])
    rblobs = [b for _, b in reg]
    at = of([e for e, _ in reg], "карта")
    end = bytes.fromhex(reg[at][0][1]["строки"][0]["конец"])         # в байтах он стоит дважды: конец и следующее начало
    spot = rblobs[at].index(end, len(m.element_key.put(reg[at][0][0])))
    for label, step_by in (("пробел", -1), ("перекрытие", 1)):
        moved = (int.from_bytes(end, "big") + step_by).to_bytes(33, "big")
        raw = rblobs[at][:spot] + moved + rblobs[at][spot + 33:]
        stream_ = b"".join(rblobs[:at] + [raw] + rblobs[at + 1:])
        head = rebuilt(BASES["REG 315"]["голова"], stream_, len(rblobs))
        got = check({**BASES["REG 315"]["просят"], "хеш": core.H("снимок", head).hex()}, head, cut(stream_))[0]
        assert got in ("3 связь", "3 порядок"), (label, got)
        case(f"карта: {label}", "REG 315", got, head=head, stream=stream_)

    # Шаг 4
    def records(e):
        return [r["запись"]["содержание"][1] for r in e[1]["записи"]]

    def op_of(f):
        return f.get("привязка") or f

    for base in ("KA 4", "KA 7", "KB 4"):
        i = of(items_of(base), "операция")
        linked("чужой op_id в записи", base, changed(base, i, lambda e: op_of(records(e)[-1])["op_id"].__setitem__("связь", flip(op_of(records(e)[-1])["op_id"]["связь"]))))
        linked("чужой получатель", base, changed(base, i, lambda e: e[1].__setitem__("получатель", flip(e[1]["получатель"]))))
    i = of(items_of("KA 4"), "запрос")
    asked = [j for j, e in enumerate(items_of("KA 4")) if e[0][0] == "запрос" and e[1][0] == "запись"][0]
    linked("чужой ключ запроса в записи", "KA 4", changed("KA 4", asked, lambda e: e[1][1]["запись"]["содержание"][1]["запрос"]["request_id"].__setitem__("случайная часть", "00" * 16)))
    i = of(items_of("KA 13"), "служебная")
    linked("чужой seq служебной", "KA 13", changed("KA 13", i, lambda e: e[1]["запись"].__setitem__("seq", e[1]["запись"]["seq"] + 1)))
    far = "10" + "00" * 31                                            # позиция этого права ниже диапазона KA 4

    def moved_request(e):
        e[0][1]["запрос"]["request_id"]["позиция"]["право"] = far
        if e[1][0] == "запись":
            e[1][1]["запись"]["содержание"][1]["запрос"] = e[0][1]["запрос"]

    last = [j for j, e in enumerate(items_of("KA 4")) if e[0][0] == "запрос"][-1]
    moved = changed("KA 4", last, moved_request)
    linked("чужая позиция запроса", "KA 4", sorted(moved, key=lambda e: m.element_key.put(e[0])))
    i = of(items_of("KA 4"), "остаток")
    linked("чужая позиция остатка", "KA 4", changed("KA 4", i, lambda e: e[0][1]["позиция"].__setitem__("право", far)))
    i = of(items_of("KB 4"), "операция")

    def moved_recipient(e):
        e[1]["получатель"] = far
        for f in records(e):
            if "привязка" in f:
                f["привязка"]["намерение"]["recipient"] = far

    linked("чужая позиция записи получателя", "KB 4", changed("KB 4", i, moved_recipient))
    base = "KA 4"
    items = items_of(base)
    for kind in ("сжигание", "диапазон"):
        linked(f"нет элемента {kind}", base, [e for e in items if e[0][0] != kind])
    rng = items[of(items, "диапазон")]
    other = [["диапазон", {"начало": rng[1]["конец"]}], {**rng[1], "конец": "ff" * 33}]
    linked("второй элемент 32", base, sorted(items + [other], key=lambda e: m.element_key.put(e[0])))
    linked("начало элемента 32 не равно R", base, changed(base, of(items, "диапазон"), lambda e: e[0][1].__setitem__("начало", "00" * 33)))
    linked("элемент 32 не равен R", base, changed(base, of(items, "диапазон"), lambda e: e[1].__setitem__("конец", "ff" * 33)))
    reg_items = items_of("REG 315")
    for kind in ("комитет", "план", "реестр", "карта", "служебная"):
        extra = reg_items[of(reg_items, kind)]
        linked(f"{kind} в снимке диапазона", base, sorted(items + [extra], key=lambda e: m.element_key.put(e[0])))

    # Сверка каждой записи отдельно: портят одну запись «операции», остальные прежние
    i = of(items_of("KA 7"), "операция")
    kinds = [r["запись"]["содержание"][0] for r in items_of("KA 7")[i][1]["записи"]]
    body = lambda e, kind: records(e)[kinds.index(kind)]
    for kind in ("BIND", "PREPARE", "EVIDENCE", "RESULT", "APPLY"):
        linked(f"чужой op_id только у {kind}", "KA 7", changed("KA 7", i, lambda e: op_of(body(e, kind))["op_id"].__setitem__("связь", flip(op_of(body(e, kind))["op_id"]["связь"]))))
    for kind in ("BIND", "PREPARE"):
        linked(f"чужой получатель только у {kind}", "KA 7", changed("KA 7", i, lambda e: body(e, kind)["привязка"]["намерение"].__setitem__("recipient", flip(e[1]["получатель"]))))

    # Каждое поле ключа запроса в записи
    for field, edit in (("chain_id", lambda r: r.__setitem__("chain_id", "TESTNEU")),
                        ("authority", lambda r: r.__setitem__("authority", flip(r["authority"]))),
                        ("method", lambda r: r.__setitem__("method", "статус" if r["method"] == "подача" else "подача")),
                        ("позиция", lambda r: r["request_id"]["позиция"].__setitem__("право", flip(r["request_id"]["позиция"]["право"])))):
        linked(f"чужой {field} запроса в записи", "KA 4", changed("KA 4", asked, lambda e: edit(e[1][1]["запись"]["содержание"][1]["запрос"])))
    spent = of(items_of("KA 4"), "израсходован")
    moved = changed("KA 4", spent, lambda e: e[0][1]["позиция"].__setitem__("право", far))
    linked("чужая позиция израсходован", "KA 4", sorted(moved, key=lambda e: m.element_key.put(e[0])))

    # Получателя «операции» без BIND, PREPARE и REFUSE сравнить не с чем
    j = of(items_of("KB 4"), "операция")

    def lone_apply(e):
        e[1]["записи"] = [r for r in e[1]["записи"] if r["запись"]["содержание"][0] == "APPLY"]
        e[1]["получатель"] = flip(e[1]["получатель"])

    linked("один APPLY получателя с другим получателем", "KB 4", changed("KB 4", j, lone_apply), "верно")

    # Шаг 5
    for base in ("KA 4", "KA 13", "REG 315"):
        top = core.read(m.head, BASES[base]["голова"])
        for label, roots in (("служебного дерева", {**top["корни"], "служебное дерево": flip(top["корни"]["служебное дерево"])}),
                             *([("строки", {**top["корни"], "строки": [{**top["корни"]["строки"][0], "корень": flip(top["корни"]["строки"][0]["корень"])}]})] if top["корни"]["строки"] else [])):
            case(f"чужой корень {label}", base, "5", head=rebuilt(BASES[base]["голова"], BASES[base]["поток"], top["элементов"], корни=roots))
    for base in ("KA 13", "REG 315"):
        case("чужой корень заголовка", base, "5", **{"корень заголовка": flip(BASES[base]["просят"]["корень заголовка"])})
    base = "KA 13"
    items = items_of(base)
    rng = items[of(items, "диапазон")]
    start, end = rng[0][1]["начало"], rng[1]["конец"]
    ranged = lambda a, b: [["диапазон", {"начало": a}], {"конец": b, "сдвиг": ["плюс", 0]}]
    without = [e for e in items if e[0][0] != "диапазон"]

    def with_ranges(name, base, rest, ranges, answer):
        new = sorted(rest + [ranged(a, b) for a, b in ranges], key=lambda e: m.element_key.put(e[0]))
        if len(ranges) > 1024:                                        # таких корней у головы быть не может
            stream_ = b"".join(map(pack, new))
            case(name, base, answer, head=rebuilt(BASES[base]["голова"], stream_, len(new)), stream=stream_)
            return
        head, stream_, roots = rooted(BASES[base]["голова"], new)
        case(name, base, answer, head=head, stream=stream_, **{"корень заголовка": core.committee_root(roots)})

    mid = ((int(start, 16) + int(end, 16)) // 2).to_bytes(33, "big").hex()
    assert start < mid < end
    with_ranges("два соседних диапазона", base, without, [(start, mid), (mid, end)], "верно")
    empty = ("00" * 33, start) if start != "00" * 33 else (end, "ff" * 33)
    assert empty[0] < empty[1]
    with_ranges("пустой диапазон без ключей", base, without, [(start, end), empty], "верно")
    over = sorted(without + [ranged(start, end), ranged(mid, "ff" * 33)], key=lambda e: m.element_key.put(e[0]))
    stream_ = b"".join(map(pack, over))
    case("диапазоны пересекаются", base, "5", head=rebuilt(BASES[base]["голова"], stream_, len(over)), stream=stream_)
    edge_ = max(m.key_place(*k) for k, _ in items if k[0] in ("остаток", "израсходован"))
    assert start < edge_ < end
    with_ranges("граница диапазонов на позиции ключа", base, without, [(start, edge_), (edge_, end)], "верно")
    linked("конец диапазона на позиции ключа", base, sorted(without + [ranged(start, edge_)], key=lambda e: m.element_key.put(e[0])))
    low = (int(start, 16) + 1).to_bytes(33, "big").hex()
    above = (int(start, 16) + 2).to_bytes(33, "big").hex()
    assert all(m.key_place(*k) >= above for k, _ in items if k[0] in ("остаток", "израсходован"))
    nested = sorted(without + [ranged(start, end), ranged(low, above)], key=lambda e: m.element_key.put(e[0]))
    stream_ = b"".join(map(pack, nested))
    case("вложенный диапазон", base, "5", head=rebuilt(BASES[base]["голова"], stream_, len(nested)), stream=stream_)
    reg_items = items_of("REG 315")
    point = lambda i: "00" + i.to_bytes(32, "big").hex()
    for count, answer in ((1024, "верно"), (1025, "5")):
        with_ranges(f"диапазонов {count}", "REG 315", reg_items, [(point(i), point(i + 1)) for i in range(count)], answer)

    # Открытые X: те же снимки без одной записи
    def without_record(name, base, nth, drop, answer="верно"):
        items = items_of(base)
        i = of(items, "операция", nth)
        e = json.loads(json.dumps(items[i]))
        e[1]["записи"] = [r for r in e[1]["записи"] if not drop(r["запись"]["содержание"])]
        assert 0 < len(e[1]["записи"]) < len(items[i][1]["записи"]), (name, base)
        items[i] = e
        linked(name, base, items, answer)

    i = of(items_of("KA 7"), "операция")
    records_ = items_of("KA 7")[i][1]["записи"]
    has = lambda kind: any(r["запись"]["содержание"][0] == kind for r in records_)
    assert has("BIND") and has("RESULT") and has("APPLY")            # X закончена со стороны отправителя
    without_record("без RESULT", "KA 7", 0, lambda c: c[0] == "RESULT")
    without_record("без APPLY отправителя", "KA 7", 0, lambda c: c[0] == "APPLY")

    # Обе стороны одной X в одном снимке: получатель переносится в область, к записям добавлена его сторона
    near = "40" + "00" * 31

    def two_sides(drop=(), first=False):
        items = items_of("KA 7")
        e = json.loads(json.dumps(items[i]))
        e[1]["получатель"] = near
        own = e[1]["записи"]
        for r in own:
            f = r["запись"]["содержание"][1]
            if "привязка" in f:
                f["привязка"]["намерение"]["recipient"] = near
        assert min(r["запись"]["seq"] for r in own) > 2
        last_seq = 0 if first else max(r["запись"]["seq"] for r in own)
        for kind in ("PREPARE", "APPLY"):
            copy_ = json.loads(json.dumps(next(r for r in own if r["запись"]["содержание"][0] == kind)))
            last_seq += 1
            copy_["запись"]["seq"], copy_["запись"]["содержание"][1]["сторона"] = last_seq, "получатель"
            own.append(copy_)
        own.sort(key=lambda r: r["запись"]["seq"])
        e[1]["записи"] = [r for r in own if (r["запись"]["содержание"][0], r["запись"]["содержание"][1].get("сторона")) not in drop]
        items[i] = e
        return items

    linked("обе стороны закончены", "KA 7", two_sides(), "верно")
    linked("обе стороны без APPLY получателя", "KA 7", two_sides((("APPLY", "получатель"),)), "верно")
    linked("обе стороны без APPLY отправителя", "KA 7", two_sides((("APPLY", "отправитель"),)), "верно")
    opened = [row["открытые"] for row in CASES[-3:]]
    assert opened[0] == [] and len(opened[1]) == len(opened[2]) == 1, opened
    linked("получатель раньше отправителя", "KA 7", two_sides(first=True), "верно")
    linked("получатель раньше отправителя без APPLY получателя", "KA 7", two_sides((("APPLY", "получатель"),), first=True), "верно")
    assert CASES[-2]["открытые"] == [] and len(CASES[-1]["открытые"]) == 1
    without_record("две открытые X", "KA 4", 0, lambda c: c[0] == "RESULT")
    assert len(CASES[-1]["открытые"]) == 2

    # REFUSE получателя без APPLY открытой X не делает
    items = items_of("KB 4")
    j = of(items, "операция")
    e = json.loads(json.dumps(items[j]))
    first = e[1]["записи"][0]
    bound = first["запись"]["содержание"][1]["привязка"]
    first["запись"]["содержание"] = ["REFUSE", {"сторона": "получатель", "привязка": bound, "причина": "RECIPIENT",
                                                "остатки": dict.fromkeys(("free", "reserved", "order_reserved", "pledged", "accrued_fee", "pending_credit"), 0)}]
    e[1]["записи"] = [first]
    items[j] = e
    linked("REFUSE получателя без APPLY", "KB 4", items, "верно")
    assert CASES[-1]["открытые"] == []
    other = json.loads(json.dumps(items))
    refused = other[j][1]["записи"][0]["запись"]["содержание"][1]["привязка"]
    refused["намерение"]["recipient"] = flip(refused["намерение"]["recipient"])
    linked("чужой получатель только у REFUSE", "KB 4", other)

    # Поля головы, которых шаги не сверяют
    top = core.read(m.head, BASES["KA 4"]["голова"])
    for field in ("epoch", "through", "карта"):
        head = rebuilt(BASES["KA 4"]["голова"], BASES["KA 4"]["поток"], **{field: top[field] + 1})
        case(f"другое поле головы: {field}", "KA 4", "верно", head=head)

    without_record("без APPLY: открыта X получателя", "KB 4", 0, lambda c: c[0] == "APPLY")
    assert len(CASES[-1]["открытые"]) == 1

    # Снимок из трёх частей: двойные порчи. Первая по порядку даёт ответ
    base, stream = "три части", stream3
    head = BASES[base]["голова"]
    total = core.read(m.head, head)["элементов"]
    bad = lambda at, new: stream[:at] + new + stream[at + len(new):]

    def smaller(bound):
        """Ключ элемента на границе меньше прежнего: первый байт authority равен 0."""
        start = bound[0]
        assert stream[start] == 0x22 and stream[start + 9] != 0 and 9 < bound[3]
        return bad(start + 9, b"\0")

    first_query = next(i for i in range(PART) if stream[i:i + 1] == b"\x22" and stream[i + 1:i + 9] == b"\x07TESTNET")
    wrong = bad(first_query + 1, b"\0")                              # пустая метка в ключе элемента части 1
    recount("неверный элемент части 1 и чужой хеш части 2", base, "3 метка", wrong, total, parts={1: "байт"})
    recount("порядок на второй границе и чужой хеш части 3", base, "3 порядок", smaller(SECOND), total, parts={2: "байт"})
    recount("порядок на первой границе и чужой хеш части 2", base, "2", smaller(FIRST), total, parts={1: "байт"})
    case("нет последней части и незаконченный элемент", base, "2", send=[0, 1])
    recount("лишняя часть и неверное число", base, "2", stream, total + 1, send=[0, 1, 2, 2])
    unlinked = wrong_link(stream)
    recount("неверное число и чужая связь", base, "3 связь", unlinked, total + 1)
    top = core.read(m.head, head)
    roots = {**top["корни"], "служебное дерево": flip(top["корни"]["служебное дерево"])}
    case("чужая связь и чужой корень", base, "4", head=rebuilt(head, unlinked, total, корни=roots), stream=unlinked)


def wrong_link(stream):
    """Получатель первого элемента «операция» другой: связь с намерением нарушена, байты после него те же."""
    s = core.In(stream)
    while True:
        start = s.i
        k, v = read_element(s)
        if k[0] == "операция":
            at = start + len(m.element_key.put(k)) + 31
            return stream[:at] + bytes([stream[at] ^ 1]) + stream[at + 1:]


CHUNK = 2000  # знаков, как `hex` в образцах: на строках длиннее поиск перед отправкой работает квадратично долго


def chunks(text):
    return [text[i:i + CHUNK] for i in range(0, len(text), CHUNK)]


def split(row):
    """Длинные байты случая и основы — списком строк; куски вставки встают в «поток» подряд."""
    if len(row.get("голова", "")) > CHUNK:
        row["голова"] = chunks(row["голова"])
    if "поток" in row:
        row["поток"] = [q for p in row["поток"] for q in (chunks(p) if isinstance(p, str) else [p])]
    return row


def main():
    build()
    note = ("Порчи проверки снимка, TEST. Описание: docs/d2/format-move.md#snapshot. «основы» — чего просят у каждого снимка; "
            "«поток» случая — куски потока основы [от, до] и вставки hex; «портят» и «шлют» — части.")
    line = lambda v: re.sub(f'"([0-9a-f]{{{CHUNK}}})", ', '"\\1",\n', json.dumps(v, ensure_ascii=False))
    bases = {name: {"просят": b["просят"]} for name, b in BASES.items()}
    bases["три части"] |= {"голова": head3.hex(), "рецепт": RECIPE, "границы": [FIRST, SECOND]}
    bases = {name: split(row) for name, row in bases.items()}
    with open(OUT, "w", encoding="utf-8") as f:
        f.write('{"о файле": ' + line(note) + ',\n"редакция": 1,\n"основы": {\n' + ",\n".join(line(k) + ": " + line(v) for k, v in bases.items()))
        f.write('\n},\n"случаи": [\n' + ",\n".join(map(line, map(split, map(dict, CASES)))) + "]}\n")
    count = {}
    for row in CASES:
        count[row["ответ"]] = count.get(row["ответ"], 0) + 1
    print("случаев", len(CASES), dict(sorted(count.items())), "байт", OUT.stat().st_size)


if __name__ == "__main__":
    main()
