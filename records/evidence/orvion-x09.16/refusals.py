"""Испорченные образцы переноса и снимка: docs/d2/format-move-refusals.json. Запуск: python3 refusals.py

Правки одного поля и списки делает программа набора сети, records/evidence/orvion-x09.13/refusals.py. Ответ даёт чтение автора описания,
records/evidence/orvion-x09.15/author.py, с правилами набора сети: повтор ключей и сумма весов. Здесь добавлены: элемент снимка целиком
с правилом «начало меньше конца», правки связей и порядка, чужие виды записи. Код Rust здесь не участвует.
"""
import importlib.util, json, pathlib, sys, tempfile

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, HERE.parent / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


sys.path.insert(0, str(HERE.parent / "orvion-x09.6"))
import refusals as r                                              # подменяет чтение классов ядра, поэтому раньше автора

core = r.a
before = [(v, v.code, dict(v.cases)) for v in (core.content, core.given, core.pair_key)]
n = load("net_refusals", "orvion-x09.13/refusals.py")
for v, code, cases in before:                                     # автор переноса сам добавит коды сети ещё раз
    v.code, v.cases = code, cases
m = load("move_author", "orvion-x09.15/author.py")
net = m.net
OUT = HERE.parents[2] / "docs/d2/format-move-refusals.json"
r.NAMES |= {"предел части": "предел"}

# Те же правила реестра, что в наборе сети
net.committee.rule = n.team
grants = dict(net.genesis.fields)["остатки"]
rising = grants.rule
grants.rule = lambda v: rising(v) and n.limited(x["сумма"] for x in v)
net.genesis.rule = n.whole


def plan_get(self, s):
    kind = r.step("вид", net.plan_kind, s)
    return {"вид": kind, **self.kinds[kind].get(s)}


m.Plan.get = plan_get


class Element:
    """Элемент снимка. «Начало меньше конца» у диапазона программа автора не сверяет."""
    def put(self, v):
        (kind, key), value = v
        core.need(kind != "диапазон" or key["начало"] < value["конец"], "связь полей")
        return m.element_key.put(v[0]) + m.element_value[kind].put(value)

    def get(self, s):
        key = r.step("ключ элемента", m.element_key, s)
        value = r.step("значение", m.element_value[key[0]], s)
        core.need(key[0] != "диапазон" or key[1]["начало"] < value["конец"], "связь полей")
        return [key, value]


for t in (core.record, net.committee):                            # внутри элемента от записи и состава берут только первое поле
    n.nested(t)

data = json.load(open(m.SAMPLES))
SAMPLES = {name: {**v, "hex": "".join(v["hex"])} for name, v in data["образцы"].items()}
NEW = {core.content.code.by[c] for c in range(20, 31)}


def is_new(v):
    """Остальные записи этого файла уже испорчены наборами ядра и сети."""
    if v["вид"] != "запись роли":
        return True
    kind, f = v["поля"]["содержание"]
    return kind in NEW or kind == "PLAN" and f["вид"] == "перенос"


def elements():
    """Каждый элемент снимков: имя снимка, место в нём, байты."""
    for name, v in data["общее"]["снимки"].items():
        s = core.In(bytes.fromhex("".join(sum(v["части"], []))))
        while s.i < len(s.b):
            start = s.i
            kind = Element().get(s)[0][0]
            yield name, start, kind, s.b[start:s.i]


# Программа набора сети читает образцы из файла, а «тело» отличает по методу. Для неё элемент — сообщение, а его вид — метод.
LENGTH = {}
for name, start, kind, b in elements():
    LENGTH[f"{name}, элемент с байта {start}"] = len(b)
    SAMPLES[f"{name}, элемент с байта {start}"] = {"вид": "сообщение: элемент", "поля": {"метод": kind}, "hex": b.hex()}
TYPES = {**{f"сообщение К{c}": net.Message(c) for c in range(1, 7)}, **m.TYPES, "сообщение: элемент": Element()}


def twice(b, at, number, start, size, change=lambda x: x):
    """Список из двух: прежний элемент и ещё один сразу за ним."""
    one = b[start:start + size]
    return at, start + size - at, number.to_bytes(4, "big") + one + change(one)


def rules(name, b, found):
    """Правки, которых не даёт порча одного поля."""
    spot = lambda end: [x[0] for x in found if x[2].endswith(end)]
    swap = lambda at, put: (at, len(put), put)
    u64 = lambda x: x.to_bytes(8, "big")
    u32 = lambda x: x.to_bytes(4, "big")
    kind = fields_of(name).get("содержание", [""])[0]
    low, high = bytes(33), b"\xff" * 33
    # Правка одного поля ставит чужим кодом только 0 и 255. Здесь все соседние и пропущенные коды, один раз на поле
    for at, field, path in found:
        if isinstance(field, core.Code) and "/запись/" not in path:
            top = max(field.by)
            for x in range(1 if top < 64 else top - 1, top + 3):
                key = (name not in LENGTH and fields_of(name).get("метод"), path, x)       # у разных методов тело на одном пути
                if x not in field.by and key not in codes:
                    codes.add(key)
                    yield path.split("/")[-1], swap(at, bytes([x]))
    # Правки связи — один раз на каждый вид с тем же набором полей
    shape = (SAMPLES[name]["вид"], kind, fields_of(name).get("метод"), tuple(x[2] for x in found if "/запись/" not in x[2]))
    if shape in done:
        return
    done.add(shape)

    # Начало и конец: связь сверяют после всей своей записи, поэтому ошибка дальше в этой же записи важнее
    for at in spot("начало"):
        end = next((x for x in spot("конец") if x == at + 33), None)
        if end is None:
            continue
        yield "начало", swap(at, b[end:end + 33])
        yield "начало", swap(at, high + low)
        yield "начало", (at, len(b) - at, high + low)
        yield "начало", (at, len(b) - at, high + low + b[end + 33:-1])
        yield "начало", swap(at, b[at:at + 32] + b"\xff" + b[at:at + 33]) if b[at + 32] != 0xFF else swap(at, high + high)
    # Карта: пробел, перекрытие, второй владелец, неполное покрытие
    if name == "genesis" or fields_of(name).get("метод") == "карта":
        rows = "карта" if name == "genesis" else "значение/строки"
        starts, ends = spot(rows + "/[]/начало"), spot(rows + "/[]/конец")
        yield "карта", swap(starts[1] + 32, b"\1")
        yield "карта", swap(ends[0] + 32, b"\1")
        yield "карта", swap(starts[0] + 32, b"\1")
        yield "карта", swap(ends[-1] + 32, b"\xfe")
        count, size = starts[0] - 4, starts[1] - starts[0]
        for owner in (b[starts[0]:starts[1]][66:], b[starts[1]:starts[1] + size][66:]):
            again = b[starts[0]:starts[0] + 66] + owner                 # та же строка ещё раз: тот же владелец и другой
            yield "карта", (count, 4 + size, u32(len(starts) + 1) + b[starts[0]:starts[1]] + again)
        yield "карта", (count, 4 + size, u32(len(starts) - 1))
        yield "карта", (starts[1], starts[1] - starts[0], b[starts[0]:starts[0] + size])
        yield "карта", swap(starts[0], b[ends[0]:ends[0] + 33] + b[starts[0]:starts[0] + 33])
    if kind == "PLAN":                                             # M и L — один комитет
        new, old = spot("PLAN/комитет")[0], spot("PLAN/прежний")[0]
        yield "прежний", (old, b[old] + 1, b[new:new + b[new] + 1])
        yield "комитет", (new, b[new] + 1, b[old:old + b[old] + 1])
        yield "прежний", (new, b[new] + 1, b[old:old + b[old] + 1] + bytes(8))
        members = spot("PLAN/состав")
        if b[members[0]] == 1:
            yield "состав", (members[0], len(b) - members[0], b"\0")
        else:
            yield "состав", (old, len(b) - old, b[new:new + b[new] + 1] + b[old + b[old] + 1:-1] + b"\2")
    if kind in ("WINDOW", "WINDOW_END"):
        used, able = spot("занято")[0], spot("доступно")[0]
        shares = [int.from_bytes(b[x:x + 8], "big") for x in spot("вклады/[]/вклад")]
        total, first = sum(shares), spot("вклады/[]/вклад")[0]
        at, start = spot("вклады")[0], spot("вклады/[]/начало")[0]
        space, busy = int.from_bytes(b[able:able + 8], "big"), int.from_bytes(b[used:used + 8], "big")
        weight, group = spot("группа/вес"), spot("группа")[0]
        most = max([total] + [int.from_bytes(b[x:x + 8], "big") for x in weight])
        yield "доступно", swap(able, u64(busy))
        yield "доступно", swap(able, u64(busy - 1))
        yield "занято", swap(used, u64(space))
        yield "занято", swap(used, u64(space + 1))
        yield "занято", swap(used, u64(most))
        yield "занято", swap(used, u64(most - 1))
        yield "вклады", swap(first, u64(busy - total + shares[0]))
        yield "вклады", swap(first, u64(busy - total + shares[0] + 1))
        if weight:
            yield "группа/вес", swap(weight[0], u64(busy))
            yield "группа/вес", swap(weight[0], u64(busy + 1))
            yield "группа", (group, 42, b"\0")
        cut = spot("делить/вклад")
        if cut:
            yield "делить/вклад", swap(cut[0], u64(total))
            yield "делить/вклад", swap(cut[0], u64(total + 1))
            yield "делить", (spot("делить")[0], 75, b"\0")
            # Вкладов нет, а делить есть что: диапазон для деления — из них
            yield "делить/вклад", (at, 4 + 41 * len(shares), u32(0))
        else:
            split = spot("делить")[0]
            for share in (total, total + 1):
                yield "делить/вклад", (split, 1, b"\1" + low + high + u64(share))
            yield "делить/начало", (split, 1, b"\1" + high + high + u64(1))
            # Диапазон сверяют раньше сумм: здесь неверны оба, а дальше обрыв
            yield "делить/начало", (split, len(b) - split, b"\1" + high + low + u64(total + 1))
        # Два диапазона: порядок начал, сумма, повтор. Порядок сверяют раньше сумм
        a, z = b"\1" + bytes(32), b"\2" + bytes(32)
        half = total // 2
        for one, two in (((a, half), (z, total - half)), ((z, half), (a, total - half)), ((a, half), (a, total - half)), ((a, busy), (z, 0)), ((a, busy), (z, 1)), ((a, core.MAX), (z, core.MAX)), ((a, core.MAX), (a, core.MAX))):
            yield "вклады", (at, 4 + 41 * len(shares), u32(2) + one[0] + u64(one[1]) + two[0] + u64(two[1]))
        # Порядок вкладов называют раньше поля за ними, правило итогов — раньше поля за итогами
        after = spot("контракт")[0]
        assert after == at + 4 + 41 * len(shares)
        yield "вклады", (at, after + 1 - at, u32(2) + z + u64(half) + a + u64(half) + b"\1")
        yield "занято", (used, after - used, u64(space + 1) + u64(space) + u32(0))     # вкладов нет, предел остаётся
        if kind == "WINDOW":
            source = spot("источник")[0]
            yield "занято", (used, source + 1 - used, u64(space + 1) + b[used + 8:source] + b"\3")
    if spot("горячий ключ/вес"):
        weight, used = spot("горячий ключ/вес")[0], spot("горячий ключ/занято")[0]
        for x, y in ((5, 5), (6, 5), (1, core.MAX), (core.MAX, 1)):
            yield "причина/горячий ключ", swap(weight, u64(x) + u64(y))
        assert used == weight + 8
    for at in spot("сдвиг"):                                       # знак и число; у другого знака свой предел
        for sign, x in ((1, 0), (1, core.MAX), (2, 0), (2, 1), (2, core.MAX), (2, core.MAX + 1)):
            yield "сдвиг", swap(at, bytes([sign]) + u64(x))
    if SAMPLES[name]["вид"] == "вход":
        numbers = spot("подписи/[]/номер")
        if spot("подписи/[]/комитет"):
            teams, end = spot("подписи/[]/комитет"), len(b)
            step = teams[1] - teams[0]
            one, two = b[teams[0]:teams[1]], b[teams[1]:teams[1] + step]
            label = lambda x, text, index: bytes([len(text)]) + text + x[3:11] + core.index.put(index) + x[13:]
            assert one[0] == 2 and len(teams) == 2 and teams[1] + step == end
            # Растут пары «метка с длиной, номер». Эпоха в пару не входит
            for x, y in (((b"KA", 1), (b"KA", 2)), ((b"KA", 2), (b"KA", 1)), ((b"KA", 1), (b"KA", 1)), ((b"KA", 1), (b"KB", 0)), ((b"KB", 0), (b"KA", 1)), ((b"Z", 5), (b"KA", 1)), ((b"KA", 1), (b"Z", 5))):
                yield "подписи", swap2(teams[0], end, label(one, *x) + label(two, *y))
            changed = bytearray(label(two, b"KA", 1))
            changed[3:11] = u64(9)
            yield "подписи", swap2(teams[0], end, label(one, b"KA", 1) + bytes(changed))
        else:
            one, two, *_ = numbers
            yield "подписи", swap(two, b[one:one + 2])
            yield "подписи", swap(one, core.index.put(98))
    if SAMPLES[name]["вид"] == "голова снимка":
        size, parts = spot("байт")[0], spot("части")[0]
        for x in (m.PART, m.PART + 1, 2 * m.PART):
            yield "байт", swap(size, u64(x))
        for x in (m.PART, m.PART + 1, 2 * m.PART, 2 * m.PART + 1):
            yield "части", (size, len(b) - size, u64(x) + u32(2) + bytes(64))
    method = fields_of(name).get("метод")
    if method == "операция":
        # Порядок записей: метка владельца с длиной, затем номер
        first, count = spot("записи/[]/h")[0], spot("записи")[0]
        record = core.In(b[first:])
        m.element_value["операция"].fields[1][1].t.get(record)
        body = b[first:first + record.i]
        own = 8 + 4 + 2                                              # h, место, store_v
        tail = body[own + body[own] + 1 + 8:]
        write = lambda owner, seq: body[:own] + bytes([len(owner)]) + owner + u64(seq) + tail
        for x, y in (((b"KA", 1), (b"KA", 2)), ((b"KA", 2), (b"KA", 1)), ((b"KA", 1), (b"KA", 1)), ((b"KA", 9), (b"KB", 1)), ((b"KB", 1), (b"KA", 9)), ((b"Z", 9), (b"KA", 1)), ((b"KA", 1), (b"Z", 9))):
            yield "значение/записи", (count, len(b) - count, u32(2) + write(*x) + write(*y))
        # Высота растёт, а пары нет
        yield "значение/записи", (count, len(b) - count, u32(2) + u64(1) + write(b"KB", 1)[8:] + u64(2) + write(b"KA", 1)[8:])
    if method == "диапазон":
        end = spot("значение/конец")[0]
        yield "значение/конец", swap(end, b[1:34])
        yield "значение/конец", swap(1, high + low)
        yield "значение/конец", (1, len(b) - 1, high + low + b[67:-1])
        yield "значение/конец", swap(1, low + high)
    if name.startswith("К5 часть"):
        at = spot("часть/номер")[0] + 4
        size = int.from_bytes(b[at:at + 4], "big")
        assert at + 4 + size == len(b)
        for x in (0, 1, size - 1, size + 1, m.PART, m.PART + 1, 2 ** 32 - 1):   # отказ по длине — раньше обрыва
            yield "данные", swap(at, u32(x))


fields_of = lambda name: v if isinstance(v := SAMPLES[name]["поля"], dict) else {}      # у входа поля — список
swap2 = lambda at, end, put: (at, end - at, put)


def repeats(name, b, found):
    """Списки на краю предела и за ним. Устройство строки — в наборе сети, последнее поле здесь — ещё одна правка: место и байты."""
    place = {}
    for at, field, path in found:
        place.setdefault(path, []).append((at, field))

    def whole(path, sizes, width, parts, more=lambda count: []):
        at, field = next(x for x in place[path] if isinstance(x[1], core.List))     # «состав» отмечен ещё и как необязательный
        s = core.In(b[at:])
        field.get(s)
        for count in sizes:
            yield path, at, count, at + 4, s.i - 4, count, width, parts, more(count)

    key, one = bytes(1950), (1).to_bytes(8, "big")
    if name == "запись REG 8 PLAN":
        yield from whole("содержание/PLAN/состав", (3, 4, 16, 17), 2, [b"\1V\1", key + b"\0\0\0\1", key + one])
    if name in ("запись KA 33 WINDOW_END", "запись REG 15 WINDOW"):
        yield from whole("содержание/" + name.split()[-1] + "/итоги/вклады", (0, 1, 1_024, 1_025), 2, [b"", bytes(31 + 8)])
    if name in ("вход KA 5 снимок сверен", "вход REG 6 готовность к переносу"):
        yield from whole(name.split(" ", 3)[3] + "/подписи", (0, 1, 100, 101), 2, [b"", bytes(3309)])
    if name == "вход REG 7 копии проверены":
        yield from whole("копии проверены/подписи", (0, 1, 2, 16, 17), 2, [b"\2KA" + bytes(8), bytes(3309)])
    if name == "голова KA 4":
        size = place["байт"][0][0]
        yield from whole("части", (0, 1, 16_384, 16_385), 4, [b"", bytes(28)], lambda count: [size, (m.PART * min(max(count, 1), m.PARTS)).to_bytes(8, "big")])
        yield from whole("корни/строки", (0, 1, 1_024, 1_025), 2, [b"\1", bytes(30) + b"\1", bytes(29) + b"\1" + bytes(32)])
    if fields_of(name).get("метод") == "операция" and "записи" not in done:
        done.add("записи")
        path = "значение/записи"
        first = place[path + "/[]/h"][0][0]
        s = core.In(b[first:])
        m.element_value["операция"].fields[1][1].t.get(s)
        body = b[first:first + s.i]
        own = 14 + body[14] + 1
        yield from whole(path, (0, 1, 8, 9), 1, [body[:own] + bytes(6) + b"\1", body[own + 8:]])
    if name == "К5 часть":
        at = place["часть/номер"][0][0] + 4
        size = len(b) - at - 4
        yield "часть/данные", at, m.PART, at + 4, size, m.PART // 64, 4, [bytes(60), b""], []
        yield "часть/данные", at, m.PART + 1, at + 4, size - 1, m.PART // 64, 4, [bytes(60), b""], []


done, codes = set(), set()


def long_lists():
    rows = []
    for name, v in SAMPLES.items():
        if is_new(v):
            t, b = TYPES[v["вид"]], bytes.fromhex(v["hex"])
            for *row, more in repeats(name, b, n.message_marks(name, b, t)):
                bad = n.apply(b, row)
                if more:
                    bad = bad[:more[0]] + more[1] + bad[more[0] + len(more[1]):]
                rows.append([name, *row[:-1], [x.hex() for x in row[-1] if row[5]], len(bad), r.answer(t, bad), *([more[0], more[1].hex()] if more else [])])
    return rows


def alien_records():
    """Запись внутри элемента и внутри метода 80 заменена записью каждого вида.

    Строка: образец, место, сколько убрать, что вставить перед записью, чей образец, его имя, длина, ответ.
    """
    others = {}
    for label, path in (("ядро", core.SAMPLES), ("сеть", net.SAMPLES), ("перенос", m.SAMPLES)):
        for name, v in json.load(open(path))["образцы"].items():
            if v["вид"] == "запись роли":
                kind, f = v["поля"]["содержание"]
                others.setdefault((kind, f.get("вид")), (label, name, bytes.fromhex("".join(v["hex"]))))
    rows, seen = [], set()
    for name, v in SAMPLES.items():
        method = fields_of(name).get("метод")
        b, t = bytes.fromhex(v["hex"]), TYPES[v["вид"]]
        if method not in ("операция", "запрос", "служебная", "запись переноса") or method in seen:
            continue
        n.message_marks(name, b, t)
        records = [x for x, y in n.inside if b[x:x + 2] == b"\0\1" and y <= len(b)]
        spans = [(x, y) for x, y in n.inside if any(core_record(b, x, y))]
        if not spans:                                              # «запрос» с привязкой записи не несёт
            continue
        seen.add(method)
        (x, y), first = spans[0], b""
        if method == "операция":                                   # от списка остаётся одна запись: у двух сперва важен порядок
            x, y, first = x - 16, len(b), (1).to_bytes(4, "big") + b[x - 12:x]
        for label, other, body in others.values():
            bad = b[:x] + first + body + b[y:]
            rows.append([name, x, y - x, first.hex(), label, other, len(bad), r.answer(t, bad)])
    assert len(seen) == 4 and {k for k, _ in others} == set(core.content.code.of), (seen, set(core.content.code.of) - {k for k, _ in others})
    return rows


def core_record(b, x, y):
    try:
        core.read(core.record, b[x:y])
        yield True
    except core.Refuse:
        pass


def envelopes():
    """Конверты девяти новых методов. Остальные — в наборе сети."""
    return [row for row in n.envelopes() if row[1] in m.METHODS]


if __name__ == "__main__":
    n.net, n.rules = net, rules
    net.TYPES = TYPES
    with tempfile.NamedTemporaryFile("w", suffix=".json", encoding="utf-8") as f:
        json.dump({"образцы": {name: v for name, v in SAMPLES.items() if is_new(v)}}, f, ensure_ascii=False)
        f.flush()
        kept, net.SAMPLES = net.SAMPLES, f.name
        out, count = n.table()
        net.SAMPLES = kept
    out["genesis"] = [row for row in out["genesis"] if row[0] == "карта"]    # остальное уже есть в наборе сети
    edits = {name: v for name, v in out.items() if v and name not in LENGTH}
    inner = [[name, LENGTH[name], v] for name, v in out.items() if v and name in LENGTH]
    longs, aliens, methods = long_lists(), alien_records(), envelopes()
    count = {}
    for row in [x for v in out.values() for x in v]:
        count[row[-1]] = count.get(row[-1], 0) + 1
    line = lambda v: json.dumps(v, ensure_ascii=False)
    lines = lambda v: "[\n" + ",\n".join(map(line, v)) + "]"
    note = "Испорченные образцы, TEST. Правка: поле, место, сколько байт убрать, что вставить, длина после правки, ответ чтения. Описание: docs/d2/format-move.md#refusals."
    with open(OUT, "w", encoding="utf-8") as f:
        f.write('{"о файле": ' + line(note) + ',\n"редакция": 1,\n"правки": {\n' + ",\n".join(line(k) + ": " + lines(v) for k, v in edits.items()))
        f.write('\n},\n"элементы": [\n' + ",\n".join(f"[{line(name)}, {size}, {lines(v)}]" for name, size, v in inner))
        f.write('\n],\n"списки": ' + lines(longs) + ',\n"записи": ' + lines(aliens) + ',\n"конверты": ' + lines(methods) + "}\n")
    assert all(row[-1] in ("принято", "связь") for row in aliens)
    print("образцов", len(edits), "правок", sum(map(len, edits.values())), "элементов", len(inner), "правок элементов", sum(len(x[2]) for x in inner), count,
          "списков", len(longs), "чужих записей", len(aliens), "конвертов", len(methods), "байт", OUT.stat().st_size)
