"""Ожидаемые ответы для хешей, путей и испорченных записей журнала голосов. Запуск: python3 -B author.py

Пишет docs/d2/format-votes-refusals.json и docs/d2/format-proofs.json.
Байты и чтение берёт из программ автора описания: orvion-x09.5, orvion-x09.12 и orvion-x09.79. Правки — как в orvion-x09.6.
Номер шага проверки считают функции path_step и key_step ниже: verify_path и verify_key автора шагов не различают,
поэтому здесь сверено только «принять или отказать», а у пути — ещё и без шагов 1 и 7. Код Rust здесь не участвует.
"""
import copy, hashlib, importlib.util, json, pathlib

HERE = pathlib.Path(__file__).resolve().parent
DOCS = HERE.parents[2] / "docs/d2"


def load(name, file):
    spec = importlib.util.spec_from_file_location(name, HERE.parent / file)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


edits = load("edits", "orvion-x09.6/refusals.py")     # раньше остальных: ставит следящее чтение
core = edits.a
# orvion-x09.12 дописывает в схемы ядра записи, входы и ключи реестра. Здесь читают только ядро и журнал голосов.
known = {n: (dict(v.code.by), dict(v.code.of), dict(v.cases)) for n, v in vars(core).items() if isinstance(v, core.Var)}
votes = load("votes", "orvion-x09.79/author.py")
assert votes.core is core
for name, (by, of, cases) in known.items():
    v = getattr(core, name)
    v.code.by, v.code.of, v.cases = by, of, cases
CORE = json.load(open(core.SAMPLES))
VOTES = json.load(open(votes.SAMPLES))


def bend(t, b, change):
    """Правка поля в виде «место, сколько байт убрать, что вставить». Правила при записи выключены."""
    v = core.read(t, b)
    v = change(v) or v
    rule, core.need = core.need, lambda *_: None
    try:
        bad = t.put(v)
    finally:
        core.need = rule
    at = next((i for i, (x, y) in enumerate(zip(b, bad)) if x != y), min(len(b), len(bad)))
    end = 0
    while end < min(len(b), len(bad)) - at and b[-1 - end] == bad[-1 - end]:
        end += 1
    return at, len(b) - at - end, bad[at:len(bad) - end]


# Испорченные записи журнала голосов

edits.NAMES["вид набора"] = "связь"
edits.mark(votes.Said)
plain = edits.edits


def vote_edits(b, at, t):
    if isinstance(t, votes.Said):
        return [(at, 1, bytes([x])) for x in (0, 0x80, 0x81, 0x82, 0x83, 0x84) if x != b[at]]
    # У рамки ещё чужой код, после которого байтов нет.
    return plain(b, at, t) + ([(at + 12, len(b) - at - 12, b"\0")] if isinstance(t, votes.Frame) else [])


edits.edits = vote_edits


def links(name, b, found):
    """Правила связи: docs/d2/format-votes.md#signed, docs/d2/format-votes.md#stop."""
    def put(path, **new):
        def change(v):
            for k, x in new.items():
                v["данные"][k.replace("_", " ")] = x
        return path, bend(votes.frame, b, change)
    spot = lambda r, block: {"r": r, "блок": block}
    if name == "10 подпись":                          # голос за блок, раунд 0
        block = core.read(votes.frame, b)["данные"]["сообщение"]["за"]
        yield put("блокировка", блокировка=None)
        yield put("блокировка", блокировка=spot(0, "00" * 32))
        yield put("возможное решение", возможное_решение=None)
        yield put("возможное решение", возможное_решение=spot(1, block))
    if name == "19 подпись":                          # пустой голос, раунд 1
        yield put("блокировка", блокировка=None)
        yield put("блокировка", блокировка=spot(1, "11" * 32))
        yield put("блокировка", блокировка=spot(2, "11" * 32))
        yield put("возможное решение", возможное_решение=spot(2, "11" * 32))
    if name == "16 подпись":                          # предголос, раунд 1
        yield put("блокировка", блокировка=spot(2, "11" * 32))
        yield put("возможное решение", возможное_решение=spot(2, "11" * 32))
    if name == "подпись предложения":                 # раунд 2
        yield put("блокировка", блокировка=spot(3, "11" * 32))
        yield put("возможное решение", возможное_решение=spot(3, "11" * 32))
    if name == "остановка: противоречие":
        _, d = core.read(votes.frame, b)["данные"]
        one, two = d["первый"], d["второй"]
        other = lambda **new: {**two, "заголовок": {**two["заголовок"], **new}}
        # Сеть у двух источников читатель не сравнивает: такая запись верна, если ID идут по порядку.
        foreign = next(x for x in (other(genesis_id=f"{n:02x}" * 32, chain_id="OTHERNET") for n in range(256)) if core.block_id(one["заголовок"]) < core.block_id(x["заголовок"]))
        for pair in ((two, one), (one, one), (one, other(h=61)), (one, other(комитет="KB")), (one, foreign)):
            def change(v, pair=pair):
                v["данные"] = [v["данные"][0], dict(zip(("первый", "второй"), pair))]
            yield "второй", bend(votes.frame, b, change)


# Проверка пути записи и доказательства ключа

def path_step(v, genesis, chain, committee, x):
    """docs/d2/format.md#confirm: номер первого неверного шага, 0 — верно. Шаг 3, подписи, здесь не считают."""
    h, c, p = v["источник"]["заголовок"], v["источник"]["сертификат"], v["путь"]
    if h["genesis_id"] != genesis or h["chain_id"] != chain:
        return 1
    if c["блок"] != core.block_id(h) or any(c[n] != h[n] for n in ("genesis_id", "chain_id", "комитет", "epoch", "rules_v", "h")):
        return 2
    if p["место"] >= h["записей"]:
        return 4
    try:
        top = core.climb(core.leaf_of(p["запись"]), p["место"], h["записей"], p["соседи"])
    except core.Refuse:
        return 5
    if core.H("журнал", bytes.fromhex(p["прежний хеш журнала"]), h["записей"].to_bytes(4, "big"), top).hex() != h["хеш журнала"]:
        return 6
    kind, d = p["запись"]["содержание"]
    return 0 if p["запись"]["owner"] == h["комитет"] == committee and kind == "RESULT" and d["op_id"] == x else 7


def key_step(v, wanted, root):
    """docs/adr/0003-node-journal-root.md#root: номер первого неверного шага, 0 — верно. Шаги 3 и 4 дают один ответ, 4."""
    kind, f = wanted
    if kind == "сжигание":
        tree = v["корни"]["служебное дерево"]
    else:
        at = core.position.put(f["позиция"]).hex()
        tree = next((x["корень"] for x in v["корни"]["строки"] if x["начало"] <= at < x["конец"]), None)
        if tree is None:
            return 1
    if v["ключ"] != wanted:
        return 2
    way, near, (end, x) = core.H("ключ", core.pair_key.put(wanted)), v["соседи"], v["конец"]
    if end == "чужой лист":
        alien = bytes.fromhex(x["путь"])
        if alien == way or any(core.bit(alien, d) != core.bit(way, d) for d in range(len(near))):
            return 2
        node = core.H("лист", alien, bytes.fromhex(x["хеш значения"]))
    else:
        node = core.ZERO if end == "пусто" else core.H("лист", way, core.H("значение", core.pair_value[kind].put(x)))
    for d in reversed(range(len(near))):
        n = bytes.fromhex(near[d])
        node = core.H("узел", n, node) if core.bit(way, d) else core.H("узел", node, n)
    return 0 if node.hex() == tree and core.committee_root(v["корни"]) == root else 4


def confirmations():
    s = CORE["образцы"]["подтверждение COMMIT по X"]
    b, t, x = bytes.fromhex(s["hex"]), core.confirm, s["поля"]["путь"]["запись"]["содержание"][1]["op_id"]
    h = s["поля"]["источник"]["заголовок"]
    trust = dict(genesis=h["genesis_id"], chain=h["chain_id"], committee=h["комитет"], x=x)
    near = s["поля"]["путь"]["соседи"]
    head, cert = (lambda **n: lambda v: v["источник"]["заголовок"].update(n)), (lambda **n: lambda v: v["источник"]["сертификат"].update(n))
    way = lambda **n: lambda v: v["путь"].update({k.replace("_", " "): y for k, y in n.items()})
    def record(**n):
        return lambda v: v["путь"]["запись"].update(n)
    def both(one, two):
        def change(v):
            one(v)
            two(v)
        return change
    def alien_record(v):
        """Хеши сходятся, но в блоке стоит запись другого комитета."""
        h, p = v["источник"]["заголовок"], v["путь"]
        p["запись"]["owner"] = "KB"
        top = core.climb(core.leaf_of(p["запись"]), p["место"], h["записей"], p["соседи"])
        h["хеш журнала"] = core.H("журнал", bytes.fromhex(p["прежний хеш журнала"]), h["записей"].to_bytes(4, "big"), top).hex()
        v["источник"]["сертификат"]["блок"] = core.block_id(h)
    cases = [("верно", None, {}), ("запись другого комитета, хеши верны", alien_record, {}), ("запись другого комитета, его и ждали", alien_record, dict(committee="KB")),
             ("чужая genesis и чужой сертификат", cert(блок="00" * 32), dict(genesis="00" * 32)), ("чужой сертификат и место за концом", both(cert(блок="00" * 32), way(место=4)), {}),
             ("место за концом и нет соседа", way(место=4, соседи=near[1:]), {}), ("чужая genesis", None, dict(genesis="00" * 32)), ("чужая сеть", None, dict(chain="OTHERNET")),
             ("сертификат другого блока", cert(блок="00" * 32), {}), ("заголовок изменён", head(время=1), {}),
             *((f"место сертификата: {n}", cert(**{n: y}), {}) for n, y in (("genesis_id", "00" * 32), ("chain_id", "OTHERNET"), ("комитет", "KB"), ("epoch", 3), ("h", 42))),
             ("место за концом", way(место=4), {}), ("место другое, 3", way(место=3), {}), ("место другое, 0", way(место=0), {}),
             ("нет последнего соседа", way(соседи=near[:-1]), {}), ("нет первого соседа", way(соседи=near[1:]), {}), ("лишний сосед", way(соседи=near + near[:1]), {}),
             ("соседи наоборот", way(соседи=near[::-1]), {}), ("прежний хеш другой", way(прежний_хеш_журнала="00" * 32), {}),
             ("запись другая", record(seq=108), {}), ("запись другого комитета", record(owner="KB"), {}),
             ("ждали другой комитет", None, dict(committee="KB")), ("ждали другую X", None, dict(x={**x, "связь": "00" * 32}))]
    rows = []
    for name, change, other in cases:
        at, cut, put = bend(t, b, change) if change else (0, 0, b"")
        v, know = core.read(t, b[:at] + put + b[at + cut:]), {**trust, **other}
        step = path_step(v, **know)
        # Шаги 1 и 7 программа автора не проверяет.
        assert step == 1 or (step in (0, 7)) == (not core.refused(core.verify_path, v["источник"], v["путь"])), name
        rows.append([name, at, cut, put.hex(), know["genesis"], know["chain"], know["committee"], core.op_id.put(know["x"]).hex(), step])
    assert {r[-1] for r in rows} == {0, 1, 2, 4, 5, 6, 7}
    return rows


def key_proofs():
    """Комитет с четырьмя диапазонами: один ключ, много ключей, ни одного ключа и разрыв перед последним."""
    text = lambda s: hashlib.sha256(b"TEST ORVION " + s.encode()).hexdigest()
    edge = lambda n: "01" + f"{n:02x}" + "00" * 31
    where = lambda n, tail="00" * 31: {"код": 1, "право": f"{n:02x}" + tail}
    names = ("free", "reserved", "order_reserved", "pledged", "accrued_fee")
    money = lambda p, start: [(["остаток", {"позиция": p, "имя": n}], start + i) for i, n in enumerate(names)]
    x = core.read(core.op_id, bytes.fromhex(CORE["образцы"]["X"]["hex"]))
    spent = lambda p, n: ["израсходован", {"позиция": p, "replay_key": text(f"key {n}")[:32]}]
    first, many, late = where(0x40), where(0x50, "ab" * 31), where(0xa0)
    one = money(where(0x10), 7)[:1]
    crowd = money(first, 100) + money(many, 200) + [(spent(many, n), x) for n in range(5)]
    last = money(late, 300)
    burned = [(["сжигание", {}], 25)]
    tree = lambda pairs: core.state_tree([core.pair(*p) for p in pairs]).hex()
    spans = [("00" * 33, edge(0x40), one), (edge(0x40), edge(0x80), crowd), (edge(0x80), edge(0x90), []), (edge(0xa0), "ff" * 33, last)]
    roots = {"строки": [{"начало": s, "конец": e, "корень": tree(p)} for s, e, p in spans], "служебное дерево": tree(burned)}
    root = core.committee_root(roots)

    def proof(key, pairs):
        way = core.H("ключ", core.pair_key.put(key))
        near, end = core.prove([core.pair(*p) for p in pairs], way)
        value = next((v for k, v in pairs if k == key), None)
        done = ["пусто", {}] if end is None else ["значение", value] if end[0] == way else ["чужой лист", {"путь": end[0].hex(), "хеш значения": end[1].hex()}]
        return {"версия": 1, "ключ": key, "корни": roots, "соседи": [n.hex() for n in near], "конец": done}

    absent = [proof(spent(many, n), crowd) for n in range(5, 60)]
    good = {"первый ключ диапазона": proof(crowd[0][0], crowd), "единственный ключ": proof(one[0][0], one), "остаток": proof(crowd[7][0], crowd),
            "израсходован": proof(crowd[11][0], crowd), "последний диапазон": proof(last[2][0], last), "сжигание": proof(burned[0][0], burned),
            "нет ключа, диапазон пуст": proof(spent(where(0x85), 0), []), "нет ключа, пусто": next(p for p in absent if p["конец"][0] == "пусто" and p["соседи"]),
            "нет ключа, чужой лист": next(p for p in absent if p["конец"][0] == "чужой лист" and len(p["соседи"]) > 1)}
    samples = {n: core.read(core.key_proof, bytes.fromhex(s["hex"])) for n, s in CORE["образцы"].items() if s["вид"] == "доказательство ключа"}
    have, none = good["остаток"], good["нет ключа, чужой лист"]
    own = core.pair(*crowd[7])
    alien = lambda way, value: ["чужой лист", {"путь": way.hex(), "хеш значения": value.hex()}]
    last_bit = len(have["соседи"]) - 1
    beside = next(p for p in (core.pair(*p) for p in crowd) if core.bit(p[0], last_bit) != core.bit(own[0], last_bit) and all(core.bit(p[0], d) == core.bit(own[0], d) for d in range(last_bit)))
    assert last_bit > 0
    far = next(core.pair(*p) for p in crowd if core.bit(core.pair(*p)[0], 0) != core.bit(own[0], 0))
    leaf = core.pair(*burned[0])
    bad = {"позиция в разрыве": {**have, "ключ": ["остаток", {"позиция": where(0x95), "имя": "free"}]},
           "позиция на конце диапазона": {**have, "ключ": ["остаток", {"позиция": where(0x90), "имя": "free"}]},
           "свой лист назван чужим": {**have, "конец": alien(*own)}, "честный путь к другому листу": {**have, "конец": alien(*far)}, "лист соседней ветви": {**have, "конец": alien(*beside)},
           "«пусто» без соседей": {**have, "соседи": [], "конец": ["пусто", {}]},
           "ключ есть, сказано «пусто»": {**have, "конец": ["пусто", {}]}, "значение другое": {**have, "конец": ["значение", 999]},
           "значение другого ключа": {**have, "ключ": crowd[6][0]}, "нет первого соседа": {**have, "соседи": have["соседи"][1:]},
           "нет последнего соседа": {**have, "соседи": have["соседи"][:-1]}, "лишний сосед": {**have, "соседи": have["соседи"] + ["00" * 32]},
           "соседи наоборот": {**have, "соседи": have["соседи"][::-1]}, "чужой лист, другое значение": {**none, "конец": alien(bytes.fromhex(none["конец"][1]["путь"]), bytes(32))},
           "сжигание по дереву диапазона": {**proof(["сжигание", {}], crowd)}, "остаток по служебному дереву": {**have, "соседи": [], "конец": alien(*leaf)},
           "корень диапазона другой": {**have, "корни": {**roots, "строки": [{**r, "корень": tree(last)} for r in roots["строки"]]}},
           "дерево верно, корень комитета другой": {**have, "корни": {**roots, "служебное дерево": "00" * 32}}}
    rows = []
    asked = [("ждали другой корень", have, have["ключ"], "00" * 32), ("ждали другой ключ", have, crowd[6][0], root), ("ждали ключ из разрыва", have, ["остаток", {"позиция": where(0x95), "имя": "free"}], root),
             ("ждали сжигание", have, burned[0][0], root), ("нет другого ключа", none, spent(many, 99), root)]
    for name, v, wanted, expected in [*((n, v, v["ключ"], CORE["общее"]["корень KA 41"]) for n, v in samples.items()), *((n, v, v["ключ"], root) for n, v in {**good, **bad}.items()), *asked]:
        step = key_step(v, wanted, expected)
        # Программа автора не знает, о каком ключе спрашивали.
        assert wanted != v["ключ"] or (step == 0) == (not core.refused(core.verify_key, v, expected)), name
        assert (step == 0) == (name in good or name in samples), name
        b = core.key_proof.put(v)
        assert core.read(core.key_proof, b) == v
        rows.append([name, b.hex(), core.pair_key.put(wanted).hex(), expected, step])
    assert {r[-1] for r in rows} == {0, 1, 2, 4}
    return rows


def signed():
    """Подписанные байты, которых нет в самой записи: их собирают из её полей."""
    of = lambda n: core.read(core.TYPES[CORE["образцы"][n]["вид"]], bytes.fromhex(CORE["образцы"][n]["hex"]))
    genesis, x, i, key = CORE["общее"]["genesis ID"], of("X"), of("намерение C1"), of("ключ подачи R")
    out = {"действие": core.action_bytes(genesis, i).hex(), "обращение": core.request_bytes(genesis, key, x, i["expiry"]).hex()}
    for n, s in CORE["образцы"].items():
        if s["вид"] == "набор подписей":
            out[n] = core.quorum_message(of(n)).hex()
        if s["вид"] == "сертификат раунда":
            out |= {f"{n}, {k}": core.quorum_message(of(n), k).hex() for k in range(len(of(n)["подписи"]))}
    return out


def trees():
    """Деревья из 1–9 записей HEIGHT: seq равен номеру листа, с единицы."""
    s = CORE["образцы"]["запись KA 101 HEIGHT"]
    of = lambda n: core.leaf_of({**core.read(core.record, bytes.fromhex(s["hex"])), "seq": n})
    out = []
    for n in range(1, 10):
        leaves = [of(i) for i in range(1, n + 1)]
        out.append({"корень": core.tree(leaves).hex(), "соседи": [[x.hex() for x in core.siblings(leaves, i)] for i in range(n)]})
    return out


def journals():
    """Хеш журнала: прежний хеш, число записей, корень дерева записей."""
    before, top = hashlib.sha256(b"before").hexdigest(), hashlib.sha256(b"root").hexdigest()
    return [[before, n, top, core.H("журнал", bytes.fromhex(before), n.to_bytes(4, "big"), bytes.fromhex(top)).hex()] for n in (1, 256, 65_535)]


def main():
    edits.build(votes.SAMPLES, {"запись журнала": votes.frame}, DOCS / "format-votes-refusals.json",
                "Испорченные записи журнала голосов, TEST. Правка: поле, место, сколько байт убрать, что вставить, длина после правки, ответ чтения. Описание: docs/d2/format-votes.md#samples.",
                kind=lambda v: v["поля"]["вид"], rules=links)
    P = core.P
    parts = {"о файле": "Хеши, подписанные байты и проверки, TEST. Описание: docs/d2/format.md#proofs.", "редакция": 1,
             "ctx": {n: core.ctx(n).hex() for n in ("предложение", "предголос", "голос", "готовность", "действие", "обращение")},
             "подписанные байты": signed(),
             "ID остановок": {n: votes.stop_id(core.read(votes.frame, bytes.fromhex(s["hex"]))["данные"]) for n, s in VOTES["образцы"].items() if s["поля"]["вид"] == "остановка"},
             "деревья записей": trees(), "хеш журнала": journals(), "путь": confirmations(), "ключ": key_proofs()}
    line = lambda v: json.dumps(v, ensure_ascii=False)
    def block(v):
        if isinstance(v, dict):
            return "{\n" + ",\n".join(line(k) + ": " + line(x) for k, x in v.items()) + "}"
        return "[\n" + ",\n".join(map(line, v)) + "]" if isinstance(v, list) else line(v)
    with open(DOCS / "format-proofs.json", "w", encoding="utf-8") as f:
        f.write("{" + ",\n".join(line(k) + ": " + block(v) for k, v in parts.items()) + "}\n")
    print({k: len(v) for k, v in parts.items() if isinstance(v, (list, dict))})


if __name__ == "__main__":
    main()
