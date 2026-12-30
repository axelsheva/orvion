"""Вторая программа ДП-07 для байтов переноса и снимка по docs/d2/format-move.md.

Запуск: python3 -B move.py ВХОД.jsonl ВЫХОД.jsonl — задания обоих протоколов (orvion-x09.14 и orvion-x09.17).
Ядро и сеть берутся импортом из orvion-x09.14/second, здесь только новое.
"""

import json
import sys
from pathlib import Path

sys.dont_write_bytecode = True  # в папке прежней задачи ничего не создаём
sys.path.insert(0, str(Path(__file__).resolve().parent / "../../orvion-x09.14/second"))

import net as n  # noqa: E402
import second as s  # noqa: E402
from second import (  # noqa: E402
    Named, Refusal, Reader, T, b32, b3309, code, decode, label, many, moment, named, number, optional, position,
    position33, positive, record, u64, variant,
)

PART = 983_040
BYTES_LIMIT = 16_106_127_360


def extend(t, cases):
    """Добавляет коды в уже созданный вариант: все прежние ссылки на t видят новые виды."""
    new, old_read, old_write = variant(cases), t.read, t.write
    names = {name for name, _ in cases.values()}
    t.read = lambda r: new.read(r) if r.pos < len(r.data) and r.data[r.pos] in cases else old_read(r)
    t.write = lambda v: new.write(v) if v[0] in names else old_write(v)


def raw(h):
    return bytes.fromhex(h)


def strictly(keys):
    return all(a < b for a, b in zip(keys, keys[1:]))


def ordered_range(v):
    return raw(v["начало"]) < raw(v["конец"])


# --- итоги окна ---
contributions = many(
    record(("начало", position33), ("вклад", u64)), 0, 1024, lambda c: strictly([raw(x["начало"]) for x in c])
)


def totals_agree(v):
    total = sum(x["вклад"] for x in v["вклады"])
    return (
        v["занято"] <= v["доступно"]
        and total <= v["занято"]
        and (v["группа"] is None or v["группа"]["вес"] <= v["занято"])
        and (v["делить"] is None or v["делить"]["вклад"] <= total)
    )


totals = record(
    ("окно", u64), ("ресурс", named({1: "байты", 2: "единицы"})), ("занято", u64), ("доступно", positive),
    ("вклады", contributions), ("контракт", named({0: "нет"})),
    ("группа", optional(record(("позиция", position), ("вес", u64)))),
    ("делить", optional(record(("начало", position33), ("конец", position33), ("вклад", positive), linked=ordered_range))),
    linked=totals_agree,
)

# --- записи 20–30 (PLAN вида 2 уже есть в second.py) ---
signed_number = variant({1: ("плюс", u64), 2: ("минус", positive)})
reason = variant(
    {
        1: (
            "горячий ключ",
            record(("позиция", position), ("вес", positive), ("занято", positive), linked=lambda v: v["вес"] <= v["занято"]),
        ),
        2: ("нет диапазона", record()),
        3: ("отложено", record()),
        4: ("причины больше нет", record()),
    }
)
NUM = ("номер", positive)
extend(
    s.role_body,
    {
        21: ("MOVE_CANCEL", record(NUM)),
        22: ("WINDOW", record(("комитет", label), ("h", positive), ("итоги", totals), ("источник", s.reference))),
        23: ("NOPLAN", record(("комитет", label), ("окно", u64), ("причина", reason))),
        24: ("COPIES", record(NUM, ("снимок", b32), ("переход", s.reference))),
        25: ("SHUT", record(NUM, ("план", s.reference), ("начало", position33), ("конец", position33), linked=ordered_range)),
        26: ("BORDER", record(NUM, ("закрытие", s.reference), ("G", positive), ("снимок", b32))),
        27: (
            "MOVED",
            record(NUM, ("карта", positive), ("запись карты", s.reference), ("граница", s.reference), ("G", positive)),
        ),
        28: ("REOPEN", record(NUM, ("отмена", s.reference))),
        29: ("WINDOW_END", record(("итоги", totals))),
        30: (
            "OPEN",
            record(
                NUM, ("карта", positive), ("запись карты", s.reference), ("начало", position33), ("конец", position33),
                ("сдвиг", signed_number), ("снимок", b32), linked=ordered_range,
            ),
        ),
    },
)

# --- входы 17–19 ---
set_signatures = many(record(("номер", s.validator), ("подпись", b3309)), 1, 100, s.increasing)
copy_signatures = many(
    record(("комитет", label), ("epoch", u64), ("номер", s.validator), ("подпись", b3309)),
    2,
    16,
    lambda items: strictly([label.write(i["комитет"]) + i["номер"].to_bytes(2, "big") for i in items]),
)
extend(
    s.block_input,
    {
        17: (
            "снимок сверен",
            record(
                ("комитет", label), ("epoch", u64), NUM, ("h", positive), ("снимок", b32), ("алгоритм", s.algorithm),
                ("подписи", set_signatures),
            ),
        ),
        18: (
            "готовность к переносу",
            record(
                ("комитет", label), ("epoch", u64), NUM, ("h", positive), ("блок", b32), ("снимок", b32),
                ("алгоритм", s.algorithm), ("подписи", set_signatures),
            ),
        ),
        19: ("копии проверены", record(NUM, ("снимок", b32), ("алгоритм", s.algorithm), ("подписи", copy_signatures))),
    },
)


# --- подписанные байты 89, 8a, 8b ---
def signed_message(purpose, name, *extra):
    return record(
        ("вид", named({purpose: name})), ("алгоритм", s.algorithm), *s.place[:-1], ("план", positive), *extra,
        ("снимок", b32),
    )


MOVE_SIGNED = {
    "снимок сверен": (signed_message(0x89, "снимок сверен", ("h", positive)), 0x89),
    "готовность к переносу": (signed_message(0x8A, "готовность к переносу", ("h", positive), ("блок", b32)), 0x8A),
    "копия проверена": (signed_message(0x8B, "копия проверена"), 0x8B),
}
n.SIGNED.update(MOVE_SIGNED)

# --- голова снимка ---
scope = variant(
    {
        1: ("комитет", record()),
        2: ("диапазон", record(("начало", position33), ("конец", position33), linked=ordered_range)),
    }
)
snapshot_head = record(
    ("версия", s.version), *s.place[:-1], ("h", positive), ("through", positive), ("карта", u64), ("область", scope),
    ("корни", s.roots), ("элементов", positive), ("байт", number(8, 1, BYTES_LIMIT)), ("части", many(b32, 1, 16_384)),
    linked=lambda v: len(v["части"]) == -(-v["байт"] // PART),
)


# --- элементы снимка ---
def of_kinds(*kinds):
    """Запись роли названных видов; вид сверяют, когда запись прочитана целиком."""

    def read(r):
        value = s.role.read(r)
        if value["содержание"][0] not in kinds:
            raise Refusal("связь")
        return value

    return T(read, lambda v: s.role.write(v))


place_in_log = (("h", positive), ("место", number(4, 0, 65_534)))
operation_records = many(
    record(*place_in_log, ("запись", of_kinds("BIND", "PREPARE", "REFUSE", "EVIDENCE", "RESULT", "APPLY"))),
    1,
    8,
    lambda items: strictly([(label.write(i["запись"]["owner"]), i["запись"]["seq"]) for i in items]),
)
SERVICE_KINDS = (
    "PLAN", "READY", "FREEZE", "MAP", "MOVE_CANCEL", "COPIES", "WINDOW", "NOPLAN", "SHUT", "BORDER", "MOVED",
    "REOPEN", "OPEN",
)
NEW_KEYS = {
    32: ("диапазон", record(("начало", position33))),
    33: ("операция", record(("op_id", s.op_id))),
    34: ("запрос", record(("запрос", s.request_key))),
    35: ("служебная", record(("seq", positive))),
}
new_key = variant(NEW_KEYS)
element_key = T(
    lambda r: new_key.read(r) if r.pos < len(r.data) and r.data[r.pos] in NEW_KEYS else s.root_key.read(r),
    lambda v: (new_key if v[0] in [name for name, _ in NEW_KEYS.values()] else s.root_key).write(v),
)
VALUES = {
    **s.VALUES,
    "диапазон": record(("конец", position33), ("сдвиг", signed_number)),
    "операция": record(("получатель", b32), ("записи", operation_records)),
    "запрос": variant(
        {
            1: ("привязка", record(("op_id", s.op_id))),
            2: ("запись", record(*place_in_log, ("запись", of_kinds("LINK", "DENY", "READ")))),
        }
    ),
    "служебная": record(*place_in_log, ("время", moment), ("запись", of_kinds(*SERVICE_KINDS))),
}


def read_value(r, key):
    value = VALUES[key[0]].read(r)
    # У элемента 32 связь сверяют по ключу вместе со значением.
    if key[0] == "диапазон" and not raw(key[1]["начало"]) < raw(value["конец"]):
        raise Refusal("связь")
    return value


def read_element(r):
    key = element_key.read(r)
    return [key, read_value(r, key)]


element = T(read_element, lambda v: element_key.write(v[0]) + VALUES[v[0][0]].write(v[1]))

# --- методы 19–21, 80, 81, 90–93 ---
part_number = number(4, 0, 16_383)


def read_data(r):
    size = int.from_bytes(r.take(4), "big")
    if not 1 <= size <= PART:
        raise Refusal("предел")
    return n.Data(r.take(size).hex())


part_data = T(read_data, lambda v: (len(v) // 2).to_bytes(4, "big") + raw(v))


def signed_body(name):
    return record(("сообщение", MOVE_SIGNED[name][0]), ("номер", s.validator), ("подпись", b3309))


for _code, _name, _class, _reply, _body in (
    (19, "снимок сверен", 1, "нет", signed_body("снимок сверен")),
    (20, "готовность к переносу", 1, "нет", signed_body("готовность к переносу")),
    (21, "копия проверена", 1, "нет", signed_body("копия проверена")),
    (80, "запись переноса", 4, "нет", n.of_record("PLAN", "BORDER", "MAP", "MOVED", "MOVE_CANCEL", "WINDOW_END")),
    (81, "отчёт о нагрузке", 4, "нет", record(
        ("комитет", label), ("epoch", u64), ("окно", u64), ("очередь", u64), ("p95", u64), ("CPU", number(2, 0, 1000)),
        ("память", u64), ("трафик", u64))),
    (90, "запрос снимка", 5, "нет", variant({
        1: ("по хешу", record(("снимок", b32))),
        2: ("по месту", record(("комитет", label), ("h", positive), ("область", scope)))})),
    (91, "снимок", 5, "да", variant({1: ("голова", snapshot_head), 2: ("нет", record())})),
    (92, "запрос части", 5, "нет", record(("снимок", b32), ("номер", part_number))),
    (93, "часть", 5, "да", variant({1: ("часть", record(("номер", part_number), ("данные", part_data))), 2: ("нет", record())})),
):
    n.METHODS[_code] = (_name, (_class,), _reply, _body)

n.KINDS.update(
    {
        "вход": s.block_input,
        "голова снимка": snapshot_head,
        "элемент снимка": element,
        "байты сверки": MOVE_SIGNED["снимок сверен"][0],
        "байты переноса": MOVE_SIGNED["готовность к переносу"][0],
        "байты копии": MOVE_SIGNED["копия проверена"][0],
    }
)


# --- что подписал участник набора ---
def entry_signed(q):
    head = decode(s.header, raw(q["header"]))
    name, v = decode(s.block_input, raw(q["hex"]))
    if name not in MOVE_SIGNED and name != "копии проверены":
        raise Refusal("код")

    def message(kind, committee, epoch, **extra):
        kind_type, purpose = MOVE_SIGNED[kind]
        return kind_type.write(
            {
                "вид": purpose, "алгоритм": v["алгоритм"], "genesis_id": head["genesis_id"], "chain_id": head["chain_id"],
                "комитет": committee, "epoch": epoch, "rules_v": head["rules_v"], "план": v["номер"],
                "снимок": v["снимок"], **extra,
            }
        ).hex()

    if name == "копии проверены":
        return [message("копия проверена", sig["комитет"], sig["epoch"]) for sig in v["подписи"]]
    extra = {k: v[k] for k in ("h", "блок") if k in v}
    return [message(name, v["комитет"], v["epoch"], **extra) for _ in v["подписи"]]


# --- проверка снимка ---
def step_one(head_bytes, head, wanted):
    expected = (
        ["комитет", {}]
        if "committee_root" in wanted
        else ["диапазон", {"начало": wanted["start"], "конец": wanted["end"]}]
    )
    return (
        s.H(0x23, head_bytes).hex() == wanted["hash"]
        and head["genesis_id"] == wanted["genesis_id"]
        and head["chain_id"] == wanted["chain_id"]
        and head["комитет"] == wanted["committee"]
        and head["h"] == wanted["h"]
        and head["область"] == expected
    )


def scan(stream, pos, found):
    """Читает элементы, пришедшие целиком; возвращает начало первого незаконченного."""
    r = Reader(bytes(stream))
    r.pos = pos
    while r.pos < len(r.data):
        start = r.pos
        try:
            key = element_key.read(r)
            key_bytes = r.data[start : r.pos]
            if found and key_bytes <= found[-1][2]:
                raise Refusal("порядок")
            value_at = r.pos
            value = read_value(r, key)
        except Refusal as refusal:
            if str(refusal) == "обрыв":
                return start
            raise
        found.append((key, value, key_bytes, r.data[value_at : r.pos]))
    return r.pos


def ranges_of(found):
    return [(raw(key[1]["начало"]), raw(value["конец"])) for key, value, *_ in found if key[0] == "диапазон"]


def links_hold(head, found):
    ranges = ranges_of(found)

    def inside(where):
        at = position.write(where)
        return any(a <= at < b for a, b in ranges)

    for (name, key), value, *_ in found:
        if name in ("остаток", "израсходован") and not inside(key["позиция"]):
            return False
        if name == "операция":
            for item in value["записи"]:
                kind, content = item["запись"]["содержание"]
                bound = content.get("привязка")
                x = bound["op_id"] if bound else content["op_id"]
                if x != key["op_id"]:
                    return False
                if bound and bound["намерение"]["recipient"] != value["получатель"]:
                    return False
                receiving = kind in ("PREPARE", "REFUSE", "APPLY") and content["сторона"] == 2
                if not inside({"код": 1, "право": value["получатель"]} if receiving else x["позиция"]):
                    return False
        if name == "запрос":
            if value[0] == "запись" and value[1]["запись"]["содержание"][1]["запрос"] != key["запрос"]:
                return False
            if not inside(key["запрос"]["request_id"]["позиция"]):
                return False
        if name == "служебная" and value["запись"]["seq"] != key["seq"]:
            return False
    if head["область"][0] == "диапазон":
        names = [key[0] for key, *_ in found]
        wanted = head["область"][1]
        if names.count("сжигание") != 1 or ranges != [(raw(wanted["начало"]), raw(wanted["конец"]))]:
            return False
        if any(name in ("комитет", "план", "реестр", "карта", "служебная") for name in names):
            return False
    return True


def tree(pairs, depth=0):
    """ADR 0003: пусто — нули, одна пара — лист, иначе узел из двух ветвей по биту пути."""
    if not pairs:
        return bytes(32)
    if len(pairs) == 1:
        return pairs[0][1]
    sides = ([], [])
    for pair in pairs:
        sides[pair[0][depth // 8] >> (7 - depth % 8) & 1].append(pair)
    return s.H(0x13, tree(sides[0], depth + 1) + tree(sides[1], depth + 1))


def roots_of(found):
    """Корни по элементам 1–3, 16–19 и 32; None — таких корней у головы нет."""
    ranges = ranges_of(found)
    if len(ranges) > 1024 or any(a[1] > b[0] for a, b in zip(ranges, ranges[1:])):
        return None
    rows, service = [[] for _ in ranges], []
    for (name, key), _value, key_bytes, value_bytes in found:
        if name in NEW_NAMES:
            continue
        path = s.H(0x10, key_bytes)
        pair = (path, s.H(0x12, path + s.H(0x11, value_bytes)))
        if name in ("остаток", "израсходован"):
            at = position.write(key["позиция"])
            next(row for row, (a, b) in zip(rows, ranges) if a <= at < b).append(pair)
        else:
            service.append(pair)
    return {
        "строки": [{"начало": a.hex(), "конец": b.hex(), "корень": tree(row).hex()} for (a, b), row in zip(ranges, rows)],
        "служебное дерево": tree(service).hex(),
    }


NEW_NAMES = {name for name, _ in NEW_KEYS.values()}


def open_operations(found):
    result = []
    for (name, key), value, *_ in found:
        if name != "операция":
            continue
        have = set()
        for item in value["записи"]:
            kind, content = item["запись"]["содержание"]
            have.add((kind, int(content["сторона"]) if kind in ("PREPARE", "APPLY") else 0))
        sender_open = ("BIND", 0) in have and not (("RESULT", 0) in have and ("APPLY", 1) in have)
        if sender_open or (("PREPARE", 2) in have and ("APPLY", 2) not in have):
            result.append(s.op_id.write(key["op_id"]).hex())
    return result


def snapshot(q):
    head_bytes, wanted = raw(q["head"]), q["wanted"]
    head = decode(snapshot_head, head_bytes)
    if not step_one(head_bytes, head, wanted):
        return {"step": 1}
    hashes, total = head["части"], head["байт"]
    stream, got, pos, found, answers = bytearray(), 0, 0, [], []
    for text in q["parts"]:
        data = raw(text)
        if (
            got >= len(hashes)
            or len(data) != min(PART, total - got * PART)
            or s.H(0x24, got.to_bytes(4, "big") + data).hex() != hashes[got]
        ):
            answers.append(2)
            continue
        stream += data
        got += 1
        try:
            pos = scan(stream, pos, found)
        except Refusal as refusal:
            answers.append({"step": 3, "refusal": str(refusal)})
            return {"parts": answers, "end": None}
        answers.append(0)
    return {"parts": answers, "end": finish(head, wanted, got, pos, len(stream), found)}


def finish(head, wanted, got, pos, size, found):
    if got < len(head["части"]):
        return {"step": 2}
    if pos < size:
        return {"step": 3, "refusal": "обрыв"}
    if len(found) != head["элементов"]:
        return {"step": 3, "refusal": "связь"}
    if not links_hold(head, found):
        return {"step": 4}
    roots = roots_of(found)
    if roots is None or roots != head["корни"]:
        return {"step": 5}
    root = s.H(0x14, s.roots.write(roots)).hex()
    if head["область"][0] == "комитет" and root != wanted["committee_root"]:
        return {"step": 5}
    return {"step": 0, "корни": roots, "корень": root, "элементов": len(found), "открытые": open_operations(found)}


def answer(q):
    try:
        if q["task"] == "snapshot":
            return {"id": q["id"], **snapshot(q)}
        if q["task"] == "entry-signed":
            return {"id": q["id"], "signed": entry_signed(q)}
    except Refusal as refusal:
        return {"id": q["id"], "refusal": str(refusal)}
    return n.answer(q)


def main(source_path, target_path):
    with open(source_path, encoding="utf-8") as lines, open(target_path, "w", encoding="utf-8") as out:
        for line in lines:
            if line.strip():
                out.write(json.dumps(answer(json.loads(line)), ensure_ascii=False, sort_keys=True) + "\n")


if __name__ == "__main__":
    main(*sys.argv[1:])
