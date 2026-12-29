"""Испорченные образцы сети и реестра: docs/d2/format-net-refusals.json. Запуск: python3 refusals.py

Правки одного поля делает программа набора ядра, records/evidence/orvion-x09.6/refusals.py. Ответ даёт чтение автора описания,
records/evidence/orvion-x09.12/author.py. Здесь добавлены: имена видов отказа для правил сети, план вида 2, правки связей и куски.
Код Rust здесь не участвует.
"""
import importlib.util, json, pathlib, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.dont_write_bytecode = True
sys.path.insert(0, str(HERE.parent / "orvion-x09.6"))
import refusals as r                                              # подменяет чтение классов ядра, поэтому раньше автора сети

spec = importlib.util.spec_from_file_location("net_author", HERE.parent / "orvion-x09.12/author.py")
net = importlib.util.module_from_spec(spec)
spec.loader.exec_module(net)
core = r.a
OUT = HERE.parents[2] / "docs/d2/format-net-refusals.json"
r.NAMES |= {"предел класса": "предел", "длина": "предел", "класс": "связь", "ответ на": "связь", "вид записи": "связь", "вид набора": "связь", "ключ": "связь",
            "начало до конца прежнего": "порядок", "продолжение без начала": "порядок"}

# План вида 2 читают в genesis и в ключе «план», а запись PLAN — только вида 1: docs/d2/format-net.md#refusals
plan = core.content.cases["PLAN"]
plan.fields = [(n, core.Code(**{"смена состава": 1}) if n == "вид" else t) for n, t in plan.fields]
net.plan_kind.by[2], net.plan_kind.of["перенос"] = "перенос", 2


def limited(values):
    core.need(sum(values) <= core.MAX, "предел списка")
    return True


def team(v):
    return net.unique([x["ключ голоса"] for x in v]) and net.unique([k for x in v for k in x["ключи узлов"]]) and limited(x["вес"] for x in v)


def whole(v):
    names = [x["комитет"] for x in v["комитеты"]]
    new = [x["комитет"] for x in v["планы"] if x["вид"] == "перенос"]
    return (v["реестр"] in names and all(x["комитет"] in names and x["комитет"] != v["реестр"] for x in v["карта"])
            and net.unique(names + new) and all(x["комитет"] in names + new for x in v["планы"]))


net.committee.rule = team
grants = dict(net.genesis.fields)["остатки"]
rising = grants.rule
grants.rule = lambda v: rising(v) and limited(x["сумма"] for x in v)
net.genesis.rule = whole

# Записи ядра внутри сообщений уже испорчены набором ядра: от каждой берут только первое поле
inside = []


def nested(t):
    old = t.get
    def get(s):
        start = s.base + s.i
        v = old(s)
        inside.append((start, s.base + s.i))
        return v
    t.get = get


for t in (core.proposal, core.vote, core.quorum, core.round_cert, core.block, core.source, core.confirm, core.permit, core.roots, core.given.cases["подача"]):
    nested(t)


def rules(name, b, found):
    """Правки, которых не даёт порча одного поля."""
    spot = lambda end: [m[0] for m in found if m[2].endswith(end)]
    swap = lambda at, put: (at, len(put), put)
    if name == "genesis":
        names = spot("комитеты/[]/комитет")
        yield "комитеты", swap(names[1], b[names[0]:names[0] + 3])
        rows, ends = spot("карта/[]/начало"), spot("карта/[]/конец")
        yield "карта", swap(rows[0] + 32, b"\1")
        yield "карта", swap(ends[-1] + 32, b"\xfe")
        yield "карта", swap(rows[1] + 32, b"\1")
        yield "карта", swap(ends[0] + 32, b"\1")
        yield "карта/[]", swap(ends[0], bytes(33))
        team_ = spot("карта/[]/комитет")
        yield "карта/[]/комитет", (team_[0], 3, b"\3REG")
        yield "карта/[]/комитет", swap(team_[0], b"\2KZ")
        yield "реестр", (spot("реестр")[0], 4, b"\2KZ")
        yield "реестр", (spot("реестр")[0], 4, b"\2KA")
        rights, sums = spot("остатки/[]/право"), spot("остатки/[]/сумма")
        yield "остатки", swap(rights[1], b[rights[0]:rights[0] + 32])
        yield "остатки", swap(sums[0], core.MAX.to_bytes(8, "big"))
        rest = sum(int.from_bytes(b[at:at + 8], "big") for at in sums[1:])
        yield "остатки", swap(sums[0], (core.MAX - rest).to_bytes(8, "big"))
        yield "остатки", swap(sums[0], (core.MAX - rest + 1).to_bytes(8, "big"))
        # Сумма больше предела и повтор права сразу: порядок сверяют раньше суммы
        yield "остатки", swap(sums[0], core.MAX.to_bytes(8, "big") + b[rights[0]:rights[0] + 32])
        # Метка короче, но больше по буквам: сравнивают вместе с длиной
        yield "комитеты/[]/комитет", (names[0], 3, b"\1Z")
        yield "комитеты/[]/комитет", (names[-1], 4, b"\1Z")
        kinds, whose, numbers = spot("планы/[]/вид"), spot("планы/[]/комитет"), spot("планы/[]/номер")
        yield "планы", swap(numbers[1], (1).to_bytes(8, "big"))
        yield "планы/[]/комитет", (whose[0], b[whose[0]] + 1, b"\1Z")
        yield "планы/[]/комитет", (whose[2], 4, b"\2RZ")
        yield "планы/[]/комитет", (kinds[2], 5, b"\2\2KC")
        yield "планы/[]/комитет", (kinds[2], 5, b"\2\2KB")
        # Два плана вида 2: разные новые метки, одна метка дважды. Смена состава нового комитета.
        body = b[whose[1] + 3:kinds[2]]
        for first, last in ((b"\2\2KC", b"\2\2KD"), (b"\2\2KC", b"\2\2KC"), (b"\1\2KC", b"\2\2KC")):
            number = b"" if last != b"\2\2KC" or first[0] == 1 else (9).to_bytes(8, "big")
            yield "планы/[]/комитет", (kinds[1], kinds[2] + 5 + len(number) - kinds[1], first + body + last + number)
    if name == "запись PLAN":
        yield "содержание/PLAN/вид", swap(spot("PLAN/вид")[0], b"\2")
    if name in ("запись PLAN", "запись POINT", "доказательство: комитет KA"):
        votes, nodes, weights = spot("ключ голоса"), spot("ключи узлов/[]"), spot("вес")
        yield "состав", swap(votes[1], b[votes[0]:votes[0] + 1952])
        yield "состав", swap(nodes[1], b[nodes[0]:nodes[0] + 1952])
        yield "состав", swap(votes[-1], b[votes[0]:votes[0] + 1952])
        yield "состав", swap(nodes[-1], b[nodes[0]:nodes[0] + 1952])
        yield "состав", swap(weights[0], core.MAX.to_bytes(8, "big"))
        rest = sum(int.from_bytes(b[at:at + 8], "big") for at in weights[1:])
        yield "состав", swap(weights[0], (core.MAX - rest).to_bytes(8, "big"))
        yield "состав", swap(weights[0], (core.MAX - rest + 1).to_bytes(8, "big"))
        # Сумма больше предела и повтор ключа сразу: повтор сверяют раньше суммы
        yield "состав", swap(weights[0], core.MAX.to_bytes(8, "big") + b[weights[0] + 8:votes[1]] + b[votes[0]:votes[0] + 1952])
    if name == "вход «готовность»":
        one, two, *_ = spot("подписи/[]/номер")
        yield "подписи", swap(two, b[one:one + 2])
    if name == "приветствие будущей версии":
        one, two = spot("пары/[]/wire_v")[:2]
        yield "пары", swap(two, b[one:one + 4])
        yield "пары", swap(one, b[two:two + 4] + b[one:one + 4])
    if name == "К6 запись адреса":
        four, six = spot("IPv4/ip")[0] - 1, spot("IPv6/ip")[0] - 1
        yield "адреса", (six, 19, b[four:four + 7])
        yield "адреса", (six + 19, 33, b[four:four + 7])
        relay = spot("ретранслятор/узел")[0] - 1
        yield "адреса", (relay, 33, b[six:six + 19])
        yield "адреса", (four, 7, b[relay:relay + 33])
        # Один ip с другим портом — другой адрес, тот же порт у другого ip — тоже
        yield "адреса", (relay, 33, b[six:six + 17] + b"\1\1")
        yield "адреса", (six, 19, b[four:four + 5] + b"\1\1")
        yield "адреса", (six, 19, b[four:four + 4] + b"\2" + b[four + 5:four + 7])
    if name == "доказательство: комитет KB":
        votes, nodes = spot("ключ голоса"), spot("ключи узлов/[]")
        spare = next(y for x, y in zip(nodes, nodes[1:]) if y == x + 1952)
        yield "состав", swap(spare, b[(nodes[0] if nodes[0] + 1952 != spare else nodes[-1]):][:1952])
    if name == "К2 подготовка":                                    # числа конверта сверяют раньше класса метода
        yield "метод", swap(spot("метод")[0], b"\x0a" + bytes(8))
        yield "метод", (spot("метод")[0], 10, b"\x0a" + (1).to_bytes(8, "big") + b"\1" + bytes(8))
        yield "метод", swap(spot("метод")[0], b"\xff" + bytes(8))      # а код, которого нет в таблице, — раньше чисел
    if name == "доказательство: комитет KA":                       # в образцах снимка нет
        at = len(b) - 1
        assert b[at] == 0
        for height in (0, 1, core.MAX, core.MAX + 1):
            yield "конец/значение/снимок", (at, 1, b"\1" + height.to_bytes(8, "big") + b"\xff" * 32)
        yield "конец/значение/снимок", (at, 1, b"\1" + (1).to_bytes(8, "big") + b"\xff" * 31)
    if name == "доказательство: реестр":                           # и заморозки нет
        at = len(b) - 1
        assert b[at] == 0
        for height in (0, 1, core.MAX, core.MAX + 1):
            yield "конец/значение/заморозка", (at, 1, b"\1" + height.to_bytes(8, "big"))
        yield "конец/значение/заморозка", (at, 1, b"\1" + bytes(7))
    if name == "К5 пересылаемые данные":
        at = spot("пересылка")[0] + 8
        for n in (0, 1, 6, 8, 2 ** 32 - 1):
            yield "данные", swap(at, n.to_bytes(4, "big"))
        yield "данные", (at, len(b) - at, bytes(4))
    if name in ("К2 STALE_MAP", "К3 STALE_MAP"):
        key, end = spot("ключ")[-1], spot("конец")[-1]
        yield "доказательство", (end, len(b) - end, b"\2")
        yield "доказательство", (end, len(b) - end, b"\3" + bytes(64))
        yield "доказательство", (key, len(b) - key, b"\x12" + b[key + 1:end] + b"\1" + bytes(16) + b"\0\1\0")
    if name == "К2 итог":
        x = [m[0] for m in found if m[2].endswith("RESULT/op_id/связь")][0]
        yield "op_id", swap(x, bytes(32))
        yield "op_id", swap(x - 32, bytes(32))                         # право позиции: X другая при той же связи
    if name.startswith("К1 нарушение"):
        one, two = [m[0] for m in found if m[2].endswith("сообщение/вид")]
        first, last, size = b[one:two], b[two:], two - one
        yield "порядок", (one, len(b) - one, last + first)
        yield "порядок", (two, len(b) - two, first)
        round_ = [m[0] for m in found if m[2].endswith("сообщение/r")][1]
        yield "r", swap(round_, (7).to_bytes(4, "big"))
        yield "h", swap(round_ - 8, (7).to_bytes(8, "big"))
        index = [m[0] for m in found if m[2].endswith("номер")][-1]
        yield "номер", swap(index, core.index.put(98))
        yield "вид", swap(two, bytes([b[two] ^ 3]))
    if name == "К1 нарушение, голоса":                             # голоса за два разных блока, меньший первым
        yield "за", (spot("первое/сообщение/за")[0], 1, b"\1" + bytes(32))
    if name == "К1 нарушение, предложения":                        # один блок, но разный vr — тоже два разных сообщения
        block, valid = spot("второе/сообщение/блок")[0], spot("второе/сообщение/vr")[0]
        same = b[spot("первое/сообщение/блок")[0]:][:32]
        yield "vr", (block, valid + 1 - block, same + b"\1" + bytes(4))
        yield "vr", (block, valid + 1 - block, same + b"\0")
    # Правило набора подписей действует и внутри сообщения. Одинаковые места одного метода портят один раз.
    if name[0] == "К":
        for at, _, path in found:
            if path.endswith("сертификат/вид"):
                yield path, swap(at, b"\x81")
    if name == "К1 сертификат раунда":
        for at in spot("подписи/[]/вид"):
            yield "подписи/[]/вид", swap(at, b"\x81")
        yield "тип", swap(spot("тип")[0], b"\1")


def repeats(name, b, found):
    """Списки на краю предела и за ним, целиком из верных элементов, и блоки такой же длины.

    Поле, место числа, число, место вставки, сколько убрать, сколько раз вставить, ширина счёта, части. Между частями элемента стоит
    его номер с нуля: `ширина` байт, а при ширине 0 — пять десятичных цифр.
    """
    place = {}
    for at, field, path in found:
        place.setdefault(path, []).append((at, field))

    def whole(path, sizes, width, parts):
        """Список заменён целиком."""
        at, field = place[path][0]
        s = core.In(b[at:])
        field.get(s)
        for n in sizes:
            yield path, at, n, at + 4, s.i - 4, n, width, parts

    one, key = (1).to_bytes(8, "big"), bytes(1950)
    member = [b"\1V\1", key + b"\0\0\0\1", key + one]
    if name == "запись PLAN":
        yield from whole("содержание/PLAN/состав/[]/ключи узлов", (0, 1, 4, 5), 2, [b"", key])
        yield from whole("содержание/PLAN/состав", (3, 4, 16, 17), 2, member)
    if name == "genesis":
        at, last = place["комитеты"][0][0], place["карта"][0][0]
        names = [x for x, _ in place["комитеты/[]/комитет"]]
        for n in (1, 64, 65):
            more = max(n - 3, 0)
            yield "комитеты", at, n, last if more else names[1], 0 if more else last - names[1], more, 0, [b"\6K", b[names[0] + 3:names[1]]]
        # Два комитета: KA и REG, вся карта у KA
        yield "комитеты", at, 2, names[1], place["остатки"][0][0] - names[1], 1, 0, [b[names[2]:last] + b"\0\0\0\1" + bytes(33) + b"\xff" * 33 + b"\2KA"]
        yield from whole("остатки", (0, 65_535, 65_536), 4, [b"", bytes(28) + one])
        body = place["планы/[]/состав"][0][0]
        yield from whole("планы", (0, 1_024, 1_025), 2, [b"\1\2KA" + bytes(5) + b"\1", b[body:place["планы/[]/вид"][1][0]]])
    if name in ("genesis", "доказательство: карта"):
        path = "карта" if name == "genesis" else "конец/значение/строки"
        at, start = place[path][0][0], place[path + "/[]/начало"][0][0]
        end, final = place[path + "/[]/конец"][0][0], place[path + "/[]/конец"][-1][0]
        for n in (0, 1, 1_024, 1_025):
            yield path, at, n, end if n else start, (final if n else final + 33 + 1 + b[final + 33]) - (end if n else start), max(n - 1, 0), 2, [b"\1", bytes(30) + b"\2KA\1", bytes(30)]
    if name == "вход «готовность»":
        yield from whole("готовность/подписи", (0, 1, 100, 101), 2, [b"", bytes(3309)])
    if name in ("приветствие P1", "подтверждение пары"):
        for path in ("пары", "свои", "чужие"):
            if path in place:
                yield from whole(path, (0, 1, 64, 65), 2, [b"", b"\0\1"])
    if name == "К3 срез":
        yield from whole("остатки/соседи", (0, 1, 256, 257), 2, [b"", bytes(30)])
    if name == "К6 запись адреса":
        yield from whole("сообщение/адреса", (0, 1, 8, 9), 2, [b"\2" + bytes(14), b"\0\1"])
    if name in ("К1 предложение", "К1 тело блока", "К4 история"):  # записи HEIGHT добирают длину блока
        path = next(x for x in place if x.endswith("тело/записи"))
        at, field = place[path][0]
        first, second = [x for x, _ in place[path + "/[]/store_v"]]
        s = core.In(b[at:])
        field.get(s)
        start = place[path.removesuffix("тело/записи") + "заголовок/версия"][0][0]
        for size in (983_040, 983_041):
            # Часть прежних записей убирают, а длину метки владельца берут такую, чтобы новые записи заняли место нацело
            had, cut, letters = next((had, cut, x) for had, cut in enumerate((first, second, at + s.i)) for x in range(1, 33) if (size - cut + start) % (36 + x) == 0)
            count = (size - cut + start) // (36 + letters)
            yield path, at, had + count, cut, at + s.i - cut, count, 4, [b[first:first + 2] + bytes([letters]) + b"K" * letters + b[first + 5:second]]


def message_marks(name, b, t):
    r.marks.clear(), inside.clear()
    core.read(t, b)
    return list(r.marks)


def table():
    """Правки к образцам. Поля конверта портят один раз на класс, код метода и «ответ на» — у каждого метода."""
    out, seen, count = {}, set(), {}
    for name, v in json.load(open(net.SAMPLES))["образцы"].items():
        t, b, kind = net.TYPES[v["вид"]], bytes.fromhex(v["hex"]), v["вид"]
        found = message_marks(name, b, t)
        hidden = list(inside)
        method = v["поля"].get("метод", "") if kind.startswith("сообщение") else ""
        whole_ = (kind, method)
        todo = [("", (0, len(b), b"")), ("", (len(b), 0, b"\0")), ("", (len(b) - 1, 1, b""))] if whole_ not in seen else []
        seen.add(whole_)
        ends = ""
        for i, (at, field, path) in enumerate(found):
            if path.endswith("ключ") and isinstance(field, core.Code):
                ends = field.by[b[at]]                             # от вида ключа зависят поля значения
            # Конверт стоит первым. Поле «номер» есть и в телах, а «ответ на» отмечен дважды: код и число.
            shared = method and i < 4 and path in ("wire_v", "chain_id", "номер")
            key = (kind, "" if shared else method, path, type(field).__name__, ends if "конец/" in path else "")
            if key in seen or method and any(x < at < y for x, y in hidden):
                continue
            seen.add(key)
            todo += [(path, e) for e in r.edits(b, at, field)]
            if method and path == "ответ на":
                todo.append((path, (at, 1, b"\1" + (1).to_bytes(8, "big")) if b[at] == 0 else (at, 9, b"\0")))
        todo += rules(name, b, found)
        rows = []
        for path, (at, cut, put) in todo:
            bad = b[:at] + put + b[at + cut:]
            row = [path, at, cut, put.hex(), len(bad)]
            if bad != b and row not in [x[:5] for x in rows]:
                rows.append(row + [r.answer(t, bad)])
                count[rows[-1][-1]] = count.get(rows[-1][-1], 0) + 1
        out[name] = rows
    return out, count


def apply(b, row):
    _, at, number, where, cut, times, width, parts = row
    out = bytearray(b[:where])
    out[at:at + 4] = number.to_bytes(4, "big")
    for n in range(times):
        out += (n.to_bytes(width, "big") if width else b"%05d" % n).join(parts)
    return bytes(out) + b[where + cut:]


def long_lists():
    rows = []
    for name, v in json.load(open(net.SAMPLES))["образцы"].items():
        t, b = net.TYPES[v["вид"]], bytes.fromhex(v["hex"])
        for row in repeats(name, b, message_marks(name, b, t)):
            bad = apply(b, row)
            rows.append([name, *row[:-1], [x.hex() for x in row[-1] if row[5]], len(bad), r.answer(t, bad)])
    return rows


def flow(b):
    """Законченный поток: вид отказа или «принято»."""
    s, joiner = core.In(b), net.Joiner()
    try:
        while s.i < len(b):
            joiner.feed(s)
        core.need(not joiner.open, "обрыв")
    except core.Refuse as e:
        if str(e) == "длина куска":
            n = int.from_bytes(b[s.i - 2:s.i], "big")
            return "связь" if 1 <= n <= net.PIECE else "предел"
        return r.NAMES[str(e)]
    return "принято"


def chunks():
    good = bytes.fromhex(json.load(open(net.SAMPLES))["общее"]["поток кусков"]["hex"])
    # К5 начало, К1 целиком, К5 конец
    heads = [0, 8 + net.PIECE]
    heads.append(heads[1] + 8 + int.from_bytes(good[heads[1] + 6:heads[1] + 8], "big"))
    n32 = lambda x: x.to_bytes(4, "big")
    n16 = lambda x: x.to_bytes(2, "big")
    edits = [("класс", heads[0], 1, bytes([x])) for x in (0, 1, 4, 6, 7, 255)] + [("класс", heads[2], 1, bytes([x])) for x in (4, 7)]
    edits += [("место", h, 1, bytes([x])) for h in (heads[0] + 1, heads[1] + 1, heads[2] + 1) for x in (0, 1, 2, 3, 255) if good[h] != x]
    edits += [("всего", heads[0] + 2, 4, n32(x)) for x in (0, 1, net.PIECE, net.LIMIT[5], net.LIMIT[5] + 1, 2 ** 32 - 1)]
    edits += [("длина", h, 2, n16(x)) for h in (heads[0] + 6, heads[1] + 6, heads[2] + 2) for x in (0, 1, net.PIECE - 1, net.PIECE, net.PIECE + 1, 65_535) if good[h:h + 2] != n16(x)]
    edits += [("конец потока", at, len(good) - at, b"") for h in heads for at in range(h + 1, h + 10)] + [("конец потока", heads[1], len(good) - heads[1], b""), ("конец потока", len(good) - 1, 1, b"")]
    edits += [("лишнее", len(good), 0, b"\0"), ("порядок кусков", heads[2], 0, good[:8] + good[8:heads[1]]), ("порядок кусков", 0, heads[1], b"")]
    rows = [[path, at, cut, put.hex(), len(good) - cut + len(put), flow(good[:at] + put + good[at + cut:])] for path, at, cut, put in edits]
    alone = []
    for c, most in net.LIMIT.items():
        for total in (0, most, most + 1, 2 ** 32 - 1):
            b = bytes([c, 1]) + n32(total)
            alone.append([f"только заголовок, класс {c}, всего {total}", b.hex(), flow(b)])
    alone += [[text, b.hex(), flow(b)] for text, b in (
        ("пустой поток", b""), ("целое сообщение", bytes([1, 1]) + n32(3) + n16(3) + b"abc"), ("два сообщения подряд", (bytes([1, 1]) + n32(1) + n16(1) + b"a") * 2),
        ("данные сверх всего", bytes([1, 1]) + n32(3) + n16(4) + b"abcd"), ("короткий кусок в середине", bytes([1, 1]) + n32(20_000) + n16(3) + b"abc"), ("класс 7", b"\7\1"))]
    return rows, alone


def envelopes():
    """Конверт без тела: класс, код метода, есть ли «ответ на», ответ. Кодов вне списка в таблице методов нет."""
    rows = []
    for c in range(1, 7):
        for code in range(256):
            for reply in (0, 1):
                b = bytes([0, 1, 1]) + b"T" + bytes([code]) + (1).to_bytes(8, "big") + (b"\1" + (1).to_bytes(8, "big") if reply else b"\0")
                got = r.answer(net.TYPES[f"сообщение К{c}"], b)
                rows.append([c, code, reply, got])
    known = {row[1] for row in rows if row[3] != "код"}
    return [row for row in rows if row[1] in known]


if __name__ == "__main__":
    out, count = table()
    rows, alone = chunks()
    methods = envelopes()
    longs = long_lists()
    line = lambda v: json.dumps(v, ensure_ascii=False)
    lines = lambda v: "[\n" + ",\n".join(map(line, v)) + "]"
    note = "Испорченные образцы, TEST. Правка: поле, место, сколько байт убрать, что вставить, длина после правки, ответ чтения. Описание: docs/d2/format-net.md#refusals."
    with open(OUT, "w", encoding="utf-8") as f:
        f.write('{"о файле": ' + line(note) + ',\n"редакция": 1,\n"правки": {\n' + ",\n".join(line(n) + ": " + lines(v) for n, v in out.items() if v))
        f.write('\n},\n"списки": ' + lines(longs) + ',\n"куски": {"правки": ' + lines(rows) + ',\n"потоки": ' + lines(alone) + '},\n"конверты": ' + lines(methods) + "}\n")
    print("образцов", len(out), "правок", sum(map(len, out.values())), count, "списков", len(longs), "кусков", len(rows), "потоков", len(alone), "конвертов", len(methods), "байт", OUT.stat().st_size)
