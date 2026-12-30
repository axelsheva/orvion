"""python3 half1.py OUT.jsonl — первая половина заданий ДП-07 по ../protocol.md: только задания, без ответов.

Байты и правки полей берут из программ автора описания (orvion-x09.12/author.py и orvion-x09.13/refusals.py),
образцы собирают заново на своих ключах TEST из открытых затравок. Подписи делает openssl 3.5 или новее,
детерминированно: один и тот же файл при каждом запуске. Ответов авторских программ здесь не берут.
"""
import contextlib, copy, hashlib, importlib.util, io, json, os, sys, tempfile

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("net_refusals", os.path.join(HERE, "../../orvion-x09.13/refusals.py"))
ref = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ref)
net, core, edits = ref.net, ref.core, ref.r.edits

SEED = "x09.14 ч1 "
PURPOSES = (0x80, 0x81, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88)
TASKS, IDS, SEEN, NUMBERS = [], set(), set(), {}


def add(ident, task, **fields):
    ident = "ч1/" + ident
    assert ident not in IDS, ident
    IDS.add(ident)
    TASKS.append({"id": ident, "task": task, **fields})


def read(ident, kind, b, cls=None):
    add(ident, "read", kind=kind, hex=b.hex(), **({} if cls is None else {"class": cls}))


def number(kind):
    NUMBERS[kind] = NUMBERS.get(kind, 0) + 1
    return NUMBERS[kind]


def put(b, at, new, cut=None):
    return b[:at] + new + b[at + (len(new) if cut is None else cut):]


def place(found, end):
    return next(at for at, _, path in found if path.endswith(end))


def refused(field, b, edit):
    """Ставит ли правка значение, которого у поля быть не может."""
    at, cut, new = edit
    if isinstance(field, core.U):
        return len(new) == cut == field.n and not field.low <= int.from_bytes(new, "big") <= field.high
    if isinstance(field, core.Code):
        return new[0] not in field.by
    if isinstance(field, core.List):
        return not field.low <= int.from_bytes(new, "big") <= field.high
    return True


def sample(kind, b, t, rules=None, cls=None, method="", wrap=lambda x: x):
    """Верный образец и ошибка в каждом поле. Возвращает номер образца и отметки полей."""
    n = number(kind)
    base = f"{kind}/{n}"
    found = ref.message_marks(rules, b, t)
    nested = list(ref.inside)
    read(base + "/верно", kind, wrap(b), cls)
    todo = []
    if (kind, method) not in SEEN:
        SEEN.add((kind, method))
        todo += [("запись", (0, len(b), b"")), ("запись", (len(b), 0, b"\0")), ("запись", (len(b) - 1, 1, b""))]
    ends = ""
    for i, (at, field, path) in enumerate(found):
        if path.endswith("ключ") and isinstance(field, core.Code):
            ends = field.by[b[at]]
        inner = any(x < at < y for x, y in nested)
        shared = method and i < 4 and path in ("wire_v", "chain_id", "номер")
        key = (kind, "" if shared or inner else method, path, type(field).__name__, ends if "конец/" in path else "")
        if key in SEEN:
            continue
        SEEN.add(key)
        mine = edits(b, at, field)
        wrong = [e for e in mine if refused(field, b, e)]
        if not wrong and isinstance(field, core.U):  # любое значение верно: остаётся обрыв внутри поля
            wrong = [(at + field.n - 1, len(b) - at - field.n + 1, b"")]
            mine = mine + wrong
        if inner:  # вложенные записи ядра: одна ошибка на поле, по возможности в значении
            mine = wrong[:1] or mine[:1]
        todo += [(path or "запись", e) for e in mine]
        if method and path == "ответ на":
            todo.append((path, (at, 1, b"\1" + (1).to_bytes(8, "big")) if b[at] == 0 else (at, 9, b"\0")))
    if rules:
        todo += [(p, e) for p, e in ref.rules(rules, b, found) if p != "содержание/PLAN/вид"]
    done, count = set(), {}
    for path, (at, cut, new) in todo:
        bad = b[:at] + new + b[at + cut:]
        if bad != b and bad not in done:
            done.add(bad)
            count[path] = count.get(path, 0) + 1
            read(f"{base}/{path}/{count[path]}", kind, wrap(bad), cls)
    return n, found


def long_lists(kind, n, name, b, t, cls=None, wrap=lambda x: x):
    """Списки на краю предела и за ним."""
    for k, row in enumerate(ref.repeats(name, b, ref.message_marks(name, b, t))):
        read(f"{kind}/{n}/{row[0]}/край-{row[2]}-{k}", kind, wrap(ref.apply(b, row)), cls)


def body_of(entry, record):
    """Тело блока из одного входа 16 и одной записи HEIGHT: приставка и хвост вокруг байтов входа."""
    head = (1).to_bytes(2, "big") + (0).to_bytes(4, "big") + (1).to_bytes(4, "big")
    tail = (1).to_bytes(4, "big") + core.record.put(record)
    return lambda b: head + b + tail, head + entry + tail


def kinds(doc):
    """Виды записей на образцах: все поля."""
    samples = doc["образцы"]
    value = lambda name: net.pick(samples[name]["вид"]).get(core.In(bytes.fromhex(samples[name]["hex"])))
    raw = lambda name: bytes.fromhex(samples[name]["hex"])
    for name, v in samples.items():
        kind, b, t = v["вид"], raw(name), net.pick(v["вид"])
        if kind == "вход готовности":
            height = dict(store_v=1, owner="REG", seq=1, содержание=["HEIGHT", {"прежняя": 10, "новая": 11, "epoch": 0}])
            wrap, whole = body_of(b, height)
            n, _ = sample("тело блока", b, t, rules=name, wrap=wrap)
            long_lists("тело блока", n, name, b, t, wrap=wrap)
            sample("тело блока", whole, core.body)
            continue
        cls = int(name[1]) if kind.startswith("сообщение") else None
        label = "конверт" if cls else kind
        method = v["поля"]["метод"] if cls else ""
        n, _ = sample(label, b, t, rules=name, cls=cls, method=method)
        long_lists(label, n, name, b, t, cls=cls)

    genesis = value("genesis")
    teams = [genesis["комитеты"][0]["состав"], genesis["планы"][0]["состав"]]
    for team in teams:
        sample("состав", net.committee.put(team), net.committee, rules="запись POINT")
    one = teams[0][0]
    for count in (0, 1, 3, 4, 16, 17):  # ключи не повторяются: в каждом номер валидатора
        members = [{**one, "ключ голоса": f"{i:04x}" + one["ключ голоса"][4:], "ключи узлов": [f"{i:04x}" + one["ключи узлов"][0][4:]]} for i in range(count)]
        read(f"состав/край/валидаторы-{count}", "состав", count.to_bytes(4, "big") + b"".join(map(net.validator.put, members)))
    for count in (0, 1, 4, 5):
        keys = b"".join(i.to_bytes(2, "big") + bytes.fromhex(one["ключи узлов"][0])[2:] for i in range(count))
        head = net.lab.put(one["оператор"]) + b"\1" + bytes.fromhex(one["ключ голоса"])
        rest = [core.pos_num.put(one["вес"])] + [net.validator.put(x) for x in teams[0][1:]]
        read(f"состав/край/ключи-узлов-{count}", "состав", len(teams[0]).to_bytes(4, "big") + head + count.to_bytes(4, "big") + keys + b"".join(rest))

    for name in ("доказательство: комитет KA", "доказательство: план KA", "доказательство: реестр", "доказательство: карта"):
        sample("ключ корня", core.pair_key.put(value(name)["ключ"]), core.pair_key)

    signed = [("байты готовности", net.ready_bytes, "К1 готовность")]
    signed += [("байты адреса", net.address_bytes, "К6 запись адреса")]
    signed += [("байты источника", net.source_bytes, n) for n in samples if n.startswith("К4 ответ:")]
    signed += [("байты чтения", net.read_bytes, n) for n in samples if n.startswith("К3 чтение среза")]
    for kind, t, name in signed:
        body = value(name)["тело"]
        b = t.put(body["чтение" if kind == "байты чтения" else "сообщение"])
        rules = "К6 запись адреса" if kind == "байты адреса" else None
        n, _ = sample(kind, b, t, rules=rules)
        for label, bad in [("алгоритм-0", put(b, 1, b"\0")), ("алгоритм-2", put(b, 1, b"\2")), ("без-алгоритма", put(b, 1, b"", 1))] + [
                (f"чужое-назначение-{p:02x}", put(b, 0, bytes([p]))) for p in PURPOSES if p != b[0]]:
            read(f"{kind}/{n}/особое/{label}", kind, bad)


def streams(doc):
    rows, alone = ref.chunks()
    good = bytes.fromhex(doc["общее"]["поток кусков"]["hex"])
    read("поток кусков/1/верно", "поток кусков", good)
    for k, (path, at, cut, new, _, _) in enumerate(rows):
        read(f"поток кусков/1/{path}/{k}", "поток кусков", good[:at] + bytes.fromhex(new) + good[at + cut:])
    for k, (_, hexed, _) in enumerate(alone):
        read(f"поток кусков/{k + 2}/отдельный", "поток кусков", bytes.fromhex(hexed))
    read("поток кусков/особое/класс-7", "поток кусков", bytes([7, 1, 0, 0, 0, 1, 0, 1, 0x61]))
    for cls, most in net.LIMIT.items():  # сообщение ровно на пределе класса и на байт длиннее объявленного
        read(f"поток кусков/особое/на-пределе-{cls}", "поток кусков", b"".join(net.cut(cls, bytes(most))))
    for cls, code, reply, _ in ref.envelopes():
        b = bytes([0, 1, 1]) + b"T" + bytes([code]) + (1).to_bytes(8, "big") + (b"\1" + (1).to_bytes(8, "big") if reply else b"\0")
        read(f"конверт/голова/{cls}-{code}-{reply}", "конверт", b, cls)


def specials(doc):
    samples = doc["образцы"]
    raw = lambda name: bytes.fromhex(samples[name]["hex"])
    marks = lambda name: ref.message_marks(name, raw(name), net.pick(samples[name]["вид"]))
    value = lambda name: net.pick(samples[name]["вид"]).get(core.In(raw(name)))

    def message(label, name, b):
        read(f"конверт/особое/{label}", "конверт", b, int(name[1]))

    for name in ("К1 голос", "К2 подготовка", "К6 запись адреса"):
        b = raw(name)
        message(f"wire_v-2/{name}", name, put(b, 0, b"\0\2"))
        message(f"метод-2/{name}", name, put(b, place(marks(name), "метод"), b"\2"))
    for name, end in (("К1 голос", "сообщение/алгоритм"), ("К1 предложение", "предложение/сообщение/алгоритм"), ("К1 готовность", "сообщение/алгоритм"),
                      ("К3 чтение среза, новый", "чтение/алгоритм"), ("К4 ответ: точка", "сообщение/алгоритм"), ("К6 запись адреса", "сообщение/алгоритм")):
        for alg in (0, 2):
            message(f"wire_v-1-алгоритм-{alg}/{name}", name, put(raw(name), place(marks(name), end), bytes([alg])))
    for field in ("rules_v", "wire_v", "protection_v"):
        for label, kind, name, cls in (("запись", "запись роли", "запись POINT", None), ("конверт", "конверт", "К4 точка", 4)):
            found = marks(name)
            at = [a for a, _, p in found if p.endswith("POINT/" + field)][0]
            read(f"{kind}/особое/POINT-{field}-2-{label}", kind, put(raw(name), at, b"\0\2"), cls)

    b = raw("запись CANCEL")
    at = 2 + 1 + b[2] + 8  # store_v, метка владельца, seq, затем код содержания
    for code in (11, 12):
        read(f"запись роли/особое/код-{code}", "запись роли", put(b, at, bytes([code])))

    # Готовность вместо вида голоса — в теле голоса и в наборе подписей
    vote = core.vote.put(value("К1 голос")["тело"])
    read("голос/1/верно", "голос", vote)
    read("голос/1/особое/готовность", "голос", put(vote, 0, b"\x83"))
    message("голос-готовность", "К1 голос", put(raw("К1 голос"), place(marks("К1 голос"), "сообщение/вид"), b"\x83"))
    for name in ("К1 кворум предголосов", "К1 сертификат высоты"):
        quorum = value(name)["тело"]
        b, whole = core.quorum.put(quorum), raw(name)
        head = whole[:-len(b)]
        kind = "набор подписей"
        read(f"{kind}/особое/{name}/верно", kind, b)
        read(f"{kind}/особое/{name}/готовность", kind, put(b, 2, b"\x83"))
        message(f"{name}/готовность", name, head + put(b, 2, b"\x83"))
        entry = [core.index.put(s["номер"]) + bytes.fromhex(s["подпись"]) for s in quorum["подписи"]]
        front = b[:len(b) - 4 - sum(map(len, entry))]
        rows = lambda count: count.to_bytes(4, "big") + b"".join(i.to_bytes(2, "big") + entry[0][2:] for i in range(count))
        for count in (0, 1, 99, 100, 101):
            message(f"{name}/подписей-{count}", name, head + front + rows(count))
        twice = len(entry).to_bytes(4, "big") + entry[0] + entry[1] + entry[1]
        message(f"{name}/повтор-номера", name, head + front + twice)
    # Участники привязки: пусто, один, два, три, повтор
    bound = value("К2 подготовка")["тело"]["подтверждение"]["путь"]["запись"]["содержание"][1]["привязка"]
    b = core.binding.put(bound)
    members = lambda names: len(names).to_bytes(4, "big") + b"".join(map(net.lab.put, names))
    old = members(bound["members"])
    at = b.index(old)
    whole = raw("К2 подготовка")
    inside = whole.index(b)
    for names in ([], ["KA"], ["KA", "KB"], ["KA", "KB", "KC"], ["KA", "KA"]):
        label = "+".join(names) or "пусто"
        changed = put(b, at, members(names), len(old))
        read(f"привязка/особое/members-{label}", "привязка", changed)
        message(f"подготовка-members-{label}", "К2 подготовка", put(whole, inside, changed, len(b)))


def signature(ident, of, message, sig, key, field="message"):
    if of == "голос":
        add(ident, "signature", of=of, vote=message.hex(), key=key)
    else:
        add(ident, "signature", of=of, message=message.hex(), signature=sig, key=key)


@contextlib.contextmanager
def ctx_algorithm(alg):
    old = core.ctx
    core.ctx = lambda purpose: old(purpose)[:-1] + bytes([alg])
    try:
        yield
    finally:
        core.ctx = old


def flip(hexed, at):
    b = bytearray.fromhex(hexed)
    b[at] ^= 1
    return b.hex()


def crypto(doc, folder):
    samples, facts = doc["образцы"], doc["общее"]
    value = lambda name: net.pick(samples[name]["вид"]).get(core.In(bytes.fromhex(samples[name]["hex"])))
    G = facts["genesis ID"]
    key, other = (core.Key(folder, SEED + n) for n in ("подпись", "чужая подпись"))
    pub = key.pub.hex()

    ready = value("К1 готовность")["тело"]["сообщение"]
    address = {**value("К6 запись адреса")["тело"]["сообщение"], "ключ": pub}
    sources = [value(n)["тело"]["сообщение"] for n in samples if n.startswith("К4 ответ:")]
    slices = [value(n)["тело"]["чтение"] for n in samples if n.startswith("К3 чтение среза")]
    # of: сообщения и место байта, изменение которого оставляет запись читаемой
    cases = {"готовность": [net.ready_bytes.put(ready), net.ready_bytes.put({**ready, "h": 61, "план": 2})],
             "адрес": [net.address_bytes.put(address), net.address_bytes.put({**address, "номер": 2, "адреса": address["адреса"][:1]})],
             "источник": [net.source_bytes.put(m) for m in sources], "чтение": [net.read_bytes.put(m) for m in slices]}
    changed = {"готовность": -1, "адрес": -1, "источник": 40, "чтение": 40}
    for of, messages in cases.items():
        for i, m in enumerate(messages, 1):
            signature(f"signature/{of}/{i}/верно", of, m, key.sign(of, m), pub)
        m = messages[0]
        good = key.sign(of, m)
        base = f"signature/{of}/1"
        signature(f"{base}/другой-ключ", of, m, good, other.pub.hex())
        signature(f"{base}/подпись-начало", of, m, flip(good, 0), pub)
        signature(f"{base}/подпись-конец", of, m, flip(good, -1), pub)
        signature(f"{base}/сообщение-изменено", of, bytes.fromhex(flip(m.hex(), changed[of])), good, pub)
        for purpose in ("готовность", "адрес", "источник", "чтение", "голос", "предголос", "предложение", "действие", "обращение"):
            if purpose != of:
                signature(f"{base}/ctx-{purpose}", of, m, key.sign(purpose, m), pub)
        for alg in (0, 2):
            with ctx_algorithm(alg):
                signature(f"{base}/ctx-алгоритм-{alg}", of, m, key.sign(of, m), pub)
            signature(f"{base}/байт-алгоритма-{alg}", of, put(m, 1, bytes([alg])), good, pub)
        signature(f"{base}/без-алгоритма", of, put(m, 1, b"", 1), good, pub)
        for p in PURPOSES:
            if p != m[0]:
                signature(f"{base}/назначение-{p:02x}", of, put(m, 0, bytes([p])), good, pub)
        signature(f"{base}/обрыв", of, m[:-1], good, pub)
        signature(f"{base}/лишнее", of, m + b"\0", good, pub)

    # Голос: верный, подписанный как готовность, с видом готовности. Подпись готовности над байтами голоса не годится
    body = value("К1 голос")["тело"]
    spoken = body["сообщение"]
    sealed = lambda m, purpose: core.vote.put({"сообщение": m, "номер": body["номер"], "подпись": key.sign(purpose, core.vote_bytes.put(m))})
    for kind in ("голос", "предголос"):
        m = {**spoken, "вид": kind}
        signature(f"signature/голос/{kind}/верно", "голос", sealed(m, kind), None, pub)
        signature(f"signature/голос/{kind}/ctx-готовность", "голос", sealed(m, "готовность"), None, pub)
    signature("signature/голос/вид-готовность", "голос", put(sealed(spoken, "готовность"), 0, b"\x83"), None, pub)
    m = core.vote_bytes.put(spoken)
    signature("signature/готовность/байты-голоса", "готовность", m, key.sign("готовность", m), pub)
    m = net.ready_bytes.put(ready)
    signature("signature/готовность/подпись-голоса-над-байтами-голоса", "готовность", m, key.sign("голос", core.vote_bytes.put(spoken)), pub)

    # Запись адреса и проверка сети
    def check(label, message, sig, network=G):
        add(f"address-check/{label}", "address-check", hex=(message + bytes.fromhex(sig)).hex(), genesis_id=network)

    m = net.address_bytes.put(address)
    good, foreign = key.sign("адрес", m), "ab" * 32
    check("верно", m, good)
    for i, one in enumerate(address["адреса"]):
        lone = net.address_bytes.put({**address, "адреса": [one]})
        check(f"один-адрес-{i}", lone, key.sign("адрес", lone))
    check("чужая-сеть", m, good, foreign)
    check("сеть-на-один-бит", m, good, flip(G, -1))
    away = net.address_bytes.put({**address, "genesis_id": foreign})
    check("запись-другой-сети", away, key.sign("адрес", away))
    check("запись-другой-сети-своя-сеть", away, key.sign("адрес", away), foreign)
    check("подпись-изменена", m, flip(good, 100))
    check("чужая-сеть-и-подпись", m, flip(good, 100), foreign)
    check("чужой-ключ", m, other.sign("адрес", m))
    check("ctx-готовность", m, key.sign("готовность", m))
    check("сообщение-изменено", bytes.fromhex(flip(m.hex(), -1)), good)
    check("алгоритм-2", put(m, 1, b"\2"), good)
    check("алгоритм-0", put(m, 1, b"\0"), good)
    check("без-алгоритма", put(m, 1, b"", 1), good)
    check("назначение", put(m, 0, b"\x87"), good)
    check("обрыв", m, good[:-2])
    check("лишнее", m, good + "00")

    # genesis-id
    genesis = value("genesis")
    whole = net.genesis.put(genesis)
    for label, changed_ in (("образец", {}), ("другая-метка", {"chain_id": "TESTNET2"}), ("без-остатков", {"остатки": []}),
                            ("без-планов", {"планы": []}), ("другое-время", {"время": genesis["время"] + 1})):
        add(f"genesis-id/{label}", "genesis-id", hex=net.genesis.put({**genesis, **changed_}).hex())
    for label, bad in (("версия-2", put(whole, 0, b"\0\2")), ("лишнее", whole + b"\0"), ("обрыв", whole[:-1]), ("пусто", b""),
                       ("метка", put(whole, 3, b"a"))):
        add(f"genesis-id/{label}", "genesis-id", hex=bad.hex())

    # node-id
    for i, k in enumerate((key.pub.hex(), other.pub.hex(), facts["ключ узла KA 0"], "00" * 1952), 1):
        add(f"node-id/{i}/верно", "node-id", hex="01" + k)
    for label, bad in (("алгоритм-0", "00" + pub), ("алгоритм-2", "02" + pub), ("без-алгоритма", pub), ("обрыв", "01" + pub[:-2]),
                       ("лишнее", "01" + pub + "00"), ("пусто", "")):
        add(f"node-id/1/{label}", "node-id", hex=bad)

    # proof-key на ключах реестра
    proofs = [n for n in samples if n.startswith("доказательство:")]
    for i, name in enumerate(proofs, 1):
        v, b = value(name), bytes.fromhex(samples[name]["hex"])
        asked = core.pair_key.put(v["ключ"]).hex()
        root = core.committee_root(v["корни"])
        task = lambda label, proof=b, wanted=asked, top=root: add(f"proof-key/{i}/{label}", "proof-key", hex=proof.hex(), key=wanted, committee_root=top)
        task("верно")
        next_name = proofs[i % len(proofs)]
        task("другой-ключ", wanted=core.pair_key.put(value(next_name)["ключ"]).hex())
        task("другой-корень", top=flip(root, 0))
        other_value = copy.deepcopy(v)
        if other_value["соседи"]:
            other_value["соседи"][0] = flip(other_value["соседи"][0], 0)
            task("сосед-изменён", proof=core.key_proof.put(other_value))
        task("значение-изменено", proof=bytes.fromhex(flip(b.hex(), -2)))
        task("пусто", proof=core.key_proof.put({**v, "конец": ["пусто", {}]}))
        task("лишнее", proof=b + b"\0")


def main(target):
    with tempfile.TemporaryDirectory() as folder:
        own = core.Key
        net.Key = lambda d, name: own(d, SEED + name)
        net.SAMPLES = os.path.join(folder, "samples.json")
        with contextlib.redirect_stdout(io.StringIO()):
            net.make()
        with open(net.SAMPLES, encoding="utf-8") as f:
            doc = json.load(f)
        kinds(doc)
        streams(doc)
        specials(doc)
        crypto(doc, folder)
    with open(target, "w", encoding="utf-8") as out:
        for task in TASKS:
            out.write(json.dumps(task, ensure_ascii=False, separators=(",", ":")) + "\n")
    print("заданий:", len(TASKS))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("нужно: python3 half1.py OUT.jsonl")
    main(sys.argv[1])
