"""Программа автора для docs/d2/format-votes.md: записи журнала голосов, свёртка, образцы и проверки.

python3 author.py make   — собрать образцы заново (подписи делает openssl 3.5 или новее)
python3 author.py check  — прочитать образцы, испортить их, свернуть журнал после каждой записи и каждого обрыва
Схемы взяты из программ автора orvion-x09.5 и orvion-x09.12. Ключи и genesis испытательные, TEST.
"""
import copy, hashlib, importlib.util, json, os, sys, tempfile

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "../orvion-x09.5"))
import author as core
spec = importlib.util.spec_from_file_location("net", os.path.join(HERE, "../orvion-x09.12/author.py"))
net = importlib.util.module_from_spec(spec)
spec.loader.exec_module(net)
from author import Code, Fix, H, In, Key, List, Option, Rec, Refuse, U, Var, b32, block, header, index, lab, need, pos_num, pub, quorum, read, refused, round_cert, rounds, short, sig, signed_by, source, vote, proposal

SAMPLES = os.path.join(HERE, "../../../docs/d2/format-votes-samples.json")
core.P["остановка"] = 0x42
FRAME_MAX = 2_097_152
KINDS = {0x80: "предложение", 0x81: "предголос", 0x82: "голос", 0x83: "готовность"}


class Said:
    """Подписанные байты: какая схема, говорит первый байт."""
    def __init__(self, *codes):
        self.codes = codes

    def form(self, kind):
        return {"предложение": core.proposal_bytes, "готовность": net.ready_bytes}.get(kind, core.vote_bytes)

    def put(self, v):
        need(v["вид"] in [KINDS[c] for c in self.codes], "код")
        return self.form(v["вид"]).put(v)

    def get(self, s):
        need(s.i < len(s.b), "обрыв")
        need(s.b[s.i] in self.codes, "код")
        return self.form(KINDS[s.b[s.i]]).get(s)


message = Said(0x80, 0x81, 0x82)
point = Option(Rec(("r", rounds), ("блок", b32)))


def locks(v):
    m, a, b = v["сообщение"], v["блокировка"], v["возможное решение"]
    own = m["вид"] != "голос" or m["за"] is None or a == {"r": m["r"], "блок": m["за"]}
    return own and all(x is None or x["r"] <= m["r"] for x in (a, b))


def split_history(v):
    a, b = v["первый"]["заголовок"], v["второй"]["заголовок"]
    return (a["комитет"], a["h"]) == (b["комитет"], b["h"]) and core.block_id(a) < core.block_id(b)


decided = core.decided
stop = Var(**{"чужая подпись нашим ключом": (1, Var(голос=(1, vote), предложение=(2, proposal), готовность=(3, Rec(("сообщение", Said(0x83)), ("подпись", sig))))),
              "противоречие истории": (2, Rec(("первый", source), ("второй", source), rule=split_history)),
              "решён неверный блок": (3, decided), "просят вторую подпись": (4, message), "просят вторую готовность": (5, Said(0x83)),
              "повтор не сошёлся": (6, Rec(("h", pos_num), ("r", rounds)))})
data = {
    "подпись": (16, Rec(("сообщение", message), ("подпись", sig), ("блокировка", point), ("возможное решение", point), rule=locks)),
    "готовность": (17, Rec(("сообщение", Said(0x83)), ("подпись", sig))),
    "остановка": (18, stop),
    "выход": (19, Rec(("остановка", b32), ("основание", Code("восстановление подтверждено", "блок верен")))),
    "сводка": (20, Rec(("genesis_id", b32), ("chain_id", lab), ("комитет", lab), ("ключ", pub), ("первая", pos_num))),
    "тело блока": (21, block), "кворум предголосов": (22, net.Kind("предголос")), "сертификат раунда": (23, round_cert), "принятый блок": (24, decided),
    "вход «голос»": (32, vote), "вход «предложение»": (33, proposal), "вход «кворум»": (34, net.Kind("предголос")),
    "вход «таймер»": (35, Rec(("h", pos_num), ("r", rounds), ("таймер", Code("предложение", "предголоса", "голоса")))),
    "вход «отказ»": (36, Rec(("h", pos_num), ("r", rounds), ("вид", Code(предложение=0x80, предголос=0x81, голос=0x82)))),
    "вход «значение»": (37, Rec(("h", pos_num), ("r", rounds), ("vr", Option(rounds)), ("ведущий", index), ("блок", b32), ("ответ", Code("верен", "неверен")))),
}


class Frame(core.Frame):
    kinds = Code(**{n: c for n, (c, _) in data.items()})
    data = {n: t for n, (_, t) in data.items()}


frame = Frame()


def frame_hash(before, v):
    return H("запись", bytes.fromhex(before), pos_num.put(v["номер"]), Frame.kinds.put(v["вид"]), Frame.data[v["вид"]].put(v["данные"])).hex()


def stop_id(d):
    return H("остановка", stop.put(d)).hex()


class Lost(Exception):
    pass


def lost(bad, why):
    if bad:
        raise Lost(why)


ORDER = {"предложение": 0, "предголос": 1, "голос": 2}


def spot(kind, d):
    """Высота, раунд и место записи; None — чего нет."""
    if kind == "подпись":
        m = d["сообщение"]
        return m["h"], m["r"], m
    if kind in ("вход «голос»", "вход «предложение»"):
        return d["сообщение"]["h"], d["сообщение"]["r"], d["сообщение"]
    if kind == "тело блока":
        return d["заголовок"]["h"], None, d["заголовок"]
    if kind == "принятый блок":
        return d["блок"]["заголовок"]["h"], None, d["блок"]["заголовок"]
    if kind in ("кворум предголосов", "сертификат раунда", "вход «кворум»"):
        return d["h"], d["r"], d
    if kind in ("вход «таймер»", "вход «отказ»", "вход «значение»"):
        return d["h"], d["r"], None
    return None, None, d["сообщение"] if kind == "готовность" else None


def fold(entries):
    """docs/d2/format-votes.md#fold. entries — пары «вид, данные» до последней принятой записи."""
    lost(not entries or entries[0][0] != "сводка", "первая запись — не сводка")
    first = entries[0][1]
    last = ready = None
    low, stops, by_height, top, done = first["первая"], [], {}, 0, set()
    for kind, d in entries[1:]:
        h, _, at = spot(kind, d)
        lost(at is not None and any(at[n] != first[n] for n in ("genesis_id", "chain_id", "комитет")), "другая сеть или комитет")
        if kind == "сводка":
            lost(any(d[n] != first[n] for n in ("genesis_id", "chain_id", "комитет", "ключ")) or d["первая"] < low, "другая сводка")
            low = d["первая"]
        elif kind == "подпись":
            if d != last:
                key = lambda x: (x["сообщение"]["h"], x["сообщение"]["r"], ORDER[x["сообщение"]["вид"]])
                lost(last is not None and key(d) <= key(last), "подпись не позже последней")
                lost(stops, "подпись при остановке")
                last = d
        elif kind == "готовность":
            if d != ready:
                lost(ready is not None and d["сообщение"]["план"] <= ready["сообщение"]["план"], "номер плана не больше")
                lost(stops, "готовность при остановке")
                ready = d
        elif kind == "остановка":
            if stop_id(d) not in [x for x, _ in stops]:
                stops.append((stop_id(d), d[0]))
        elif kind == "выход":
            why = dict(stops).get(d["остановка"])
            lost(why is None, "такой остановки нет")
            lost(d["основание"] == "блок верен" and why != "решён неверный блок", "основание не подходит")
            stops = [x for x in stops if x[0] != d["остановка"]]
        else:
            by_height.setdefault(h, []).append((kind, d))
            if kind == "принятый блок":
                done.add(h)
        top = max(top, h or 0)
    H_ = max(first["первая"], top + 1 if top in done else top)
    here = by_height.get(H_, [])
    pick = lambda k: [d for n, d in here if n == k]
    cert, polka = pick("сертификат раунда"), pick("кворум предголосов")
    mine = last if last and last["сообщение"]["h"] == H_ else None
    return {"первая": first["первая"], "последняя подпись": last, "готовность": ready, "остановки": [x for x, _ in stops], "высота": H_,
            "раунд": max([0] + [x["r"] for x in cert[-1:]] + ([mine["сообщение"]["r"]] if mine else [])),
            "блокировка": mine and mine["блокировка"], "возможное решение": mine and mine["возможное решение"],
            "сертификат раунда": cert[-1] if cert else None, "кворум": max(polka, key=lambda x: x["r"]) if polka else None,
            "тела": list(dict.fromkeys(core.block_id(d["заголовок"]) for d in pick("тело блока"))),
            "входы": [(n, d) for n, d in here if n.startswith("вход")]}


def recover(file, number, end, last):
    """Файл журнала и граница (место конца, хеш последней записи) → записи. Хвост после границы не читают."""
    lost(len(file) < end, "файл короче границы")
    try:
        got = [read(frame, r) for r in core.unlay(file[:end], end)]
    except Refuse as e:
        raise Lost(str(e))
    before = number
    for n, f in enumerate(got, 1):
        lost(f["номер"] != n or frame_hash(before, f) != f["хеш"], "цепочка не сошлась")
        before = f["хеш"]
    lost(before != last, "последняя запись не та")
    return [(f["вид"], f["данные"]) for f in got]


def digest(kind, d):
    return hashlib.sha256(Frame.data[kind].put(d)).hexdigest()


def told(s):
    """Состояние для файла образцов: большие записи заменены SHA-256 их данных."""
    of = lambda k, v: v and digest(k, v)
    return {**s, "последняя подпись": of("подпись", s["последняя подпись"]), "готовность": of("готовность", s["готовность"]), "сертификат раунда": of("сертификат раунда", s["сертификат раунда"]),
            "кворум": of("кворум предголосов", s["кворум"]), "входы": [[n, digest(n, d)] for n, d in s["входы"]]}


def ask(entries, state, m):
    """Правило подписи: что модуль ответит на просьбу подписать m."""
    if state["остановки"] or any(m[n] != entries[0][1][n] for n in ("genesis_id", "chain_id", "комитет")):
        return "отказ"
    if m["вид"] == "готовность":
        old, key = state["готовность"], lambda x: (x["план"],)
    else:
        old, key = state["последняя подпись"], lambda x: (x["h"], x["r"], ORDER[x["вид"]])
    if old is None or key(m) > key(old["сообщение"]):
        return "подписать"
    if any(d["сообщение"] == m for k, d in entries if k in ("подпись", "готовность")):
        return "прежняя подпись"
    return "отказ и остановка"


def chain(number, entries):
    out, before = [], number
    for n, (k, d) in enumerate(entries, 1):
        f = {"номер": n, "вид": k, "данные": d}
        f["хеш"] = before = frame_hash(before, f)
        out.append(f)
    return out


def make():
    out = {}
    text = lambda s: hashlib.sha256(b"TEST ORVION " + s.encode()).hexdigest()
    G, t0 = json.load(open(net.SAMPLES))["общее"]["genesis ID"], 1_798_329_600_000
    with tempfile.TemporaryDirectory() as d:
        keys = [Key(d, f"KA validator {i}") for i in range(4)]
        me = keys[2]
        place = dict(genesis_id=G, chain_id="TESTNET", комитет="KA", epoch=0, rules_v=1)

        def made(h, prev, mark):
            r = dict(store_v=1, owner="KA", seq=h + 100, содержание=["HEIGHT", dict(прежняя=h - 1, новая=h, epoch=0)])
            bd = dict(версия=1, источники=[], входы=[], записи=[r])
            hd = dict(версия=1, **place, h=h, прежний=prev, время=t0 + h * 1000, корень=text(mark), **{"хеш журнала": core.journal_hash(text(f"KA journal {h - 1}"), [r]), "записей": 1, "хеш тела": H("тело", core.body.put(bd)).hex()})
            return dict(заголовок=hd, тело=bd), core.block_id(hd)

        def say(kind, h, r, who=2, **f):
            m = dict(вид=kind, алгоритм=1, **place, h=h, r=r, **f)
            return dict(сообщение=m, номер=who, подпись=keys[who].sign(kind, (core.proposal_bytes if kind == "предложение" else core.vote_bytes).put(m)))

        def sign(kind, h, r, lock=None, may=None, **f):
            v = say(kind, h, r, **f)
            return "подпись", dict(сообщение=v["сообщение"], подпись=v["подпись"], блокировка=lock, **{"возможное решение": may})

        def certify(kind, h, r, b, who):
            q = dict(версия=1, вид=kind, алгоритм=1, **place, h=h, r=r, блок=b, подписи=[])
            q["подписи"] = [{"номер": n, "подпись": keys[n].sign(kind, core.quorum_message(q))} for n in who]
            return q

        A, a = made(60, text("KA block 59"), "root A")
        B, b = made(60, text("KA block 59"), "root B")
        C, c = made(61, a, "root C")
        lock = {"r": 0, "блок": a}
        brief = lambda first: ("сводка", dict(genesis_id=G, chain_id="TESTNET", комитет="KA", ключ=me.pub.hex(), первая=first))
        value = lambda h, r, vr, who, id_, ok: ("вход «значение»", dict(h=h, r=r, vr=vr, ведущий=who, блок=id_, ответ=ok))
        timer = lambda h, r, k: ("вход «таймер»", dict(h=h, r=r, таймер=k))
        polka = certify("предголос", 60, 0, a, (0, 1, 2))
        jump = dict(версия=1, тип="голоса", алгоритм=1, **place, h=60, r=0, подписи=[])
        jump["подписи"] = [{"номер": n, "вид": "голос", "за": z, "подпись": say("голос", 60, 0, n, за=z)["подпись"]} for n, z in ((0, None), (1, None), (2, a))]
        skip = {**jump, "тип": "пропуск", "r": 1}
        skip["подписи"] = [{"номер": n, "вид": "предголос", "за": b, "подпись": say("предголос", 60, 1, n, за=b)["подпись"]} for n in (0, 1)]
        ready = dict(вид="готовность", алгоритм=1, **{**place, "комитет": "KA", "epoch": 1}, h=90, план=1, блок=text("KA block 90"), снимок=text("snapshot KA"))
        ready_ = ("готовность", dict(сообщение=ready, подпись=me.sign("готовность", net.ready_bytes.put(ready))))
        final_b = dict(блок=B, сертификат=certify("голос", 60, 1, b, (0, 1, 3)))
        wrong = ("остановка", ["решён неверный блок", final_b])
        alien = ("остановка", ["чужая подпись нашим ключом", ["голос", say("голос", 61, 3, за=None)]])
        foreign = {**ready, "план": 2, "блок": text("KA block 150"), "h": 150}
        s1 = sign("предголос", 60, 0, за=a)
        s2 = sign("голос", 60, 0, lock, lock, за=a)
        s3 = sign("предголос", 60, 1, lock, lock, за=None)
        s4 = sign("голос", 60, 1, lock, lock, за=None)
        late = sign("предголос", 61, 0, за=None)
        polka_b = certify("предголос", 60, 1, b, (0, 1, 3))
        groups = [
            [brief(60)],
            [("вход «предложение»", say("предложение", 60, 0, 0, блок=a, vr=None)), ("тело блока", A), value(60, 0, None, 0, a, "верен"), s1],
            [("вход «голос»", say("предголос", 60, 0, 2, за=a)), ("вход «голос»", say("предголос", 60, 0, 0, за=a)), ("вход «кворум»", polka), ("кворум предголосов", polka), s2],
            [("вход «голос»", say("голос", 60, 0, 0, за=None)), timer(60, 0, "голоса"), ("сертификат раунда", jump), ("сертификат раунда", skip), timer(60, 1, "предложение"), s3],
            [("вход «отказ»", dict(h=60, r=1, вид="голос")), timer(60, 1, "предголоса"), s4],
            [ready_],
            [("кворум предголосов", polka_b), wrong],
            [("выход", {"остановка": stop_id(wrong[1]), "основание": "блок верен"})],
            [("тело блока", B), ("принятый блок", final_b)],
            [brief(61), s4, ready_],
            [("вход «предложение»", say("предложение", 61, 0, 1, блок=c, vr=None)), ("тело блока", C), value(61, 0, None, 1, c, "неверен"), value(61, 0, None, 1, c, "верен"), late],
            [alien],
            [brief(62), late, ready_, alien],
        ]
        parts = [0, 9, 12]                                        # с каких групп начинаются части
        entries = [e for g in groups for e in g]
        number = text("vote journal")
        names, journal = {}, []
        for f in chain(number, entries):
            b_ = frame.put(f)
            assert read(frame, b_) == f
            name = f"{f['номер']} {f['вид']}"
            out[name] = {"вид": "запись журнала", "длина": len(b_), "поля": short(f), "hex": b_.hex()}
        others = {"подпись предложения": sign("предложение", 60, 2, lock, lock, блок=a, vr=0),
                  "остановка: чужое предложение": ("остановка", ["чужая подпись нашим ключом", ["предложение", say("предложение", 61, 2, блок=c, vr=None)]]),
                  "остановка: чужая готовность": ("остановка", ["чужая подпись нашим ключом", ["готовность", dict(сообщение=foreign, подпись=me.sign("готовность", net.ready_bytes.put(foreign)))]]),
                  "остановка: противоречие": ("остановка", ["противоречие истории", dict(zip(("первый", "второй"), (dict(заголовок=x["заголовок"], сертификат=certify("голос", 60, 0, i, (0, 1, 3))) for i, x in sorted(((a, A), (b, B)), key=lambda y: y[0]))))]),
                  "остановка: вторая подпись": ("остановка", ["просят вторую подпись", {**s4[1]["сообщение"], "за": a}]),
                  "остановка: вторая готовность": ("остановка", ["просят вторую готовность", {**ready, "блок": text("other block")}]),
                  "остановка: повтор не сошёлся": ("остановка", ["повтор не сошёлся", {"h": 60, "r": 1}]),
                  "выход: восстановление": ("выход", {"остановка": stop_id(alien[1]), "основание": "восстановление подтверждено"}),
                  "вход «кворум» раунда 1": ("вход «кворум»", polka_b), "отказ в предложении": ("вход «отказ»", dict(h=60, r=2, вид="предложение")),
                  "значение с vr": value(60, 2, 0, 2, a, "верен")}
        for name, e in others.items():
            f = chain(number, [e])[0]
            out[name] = {"вид": "запись журнала", "длина": len(frame.put(f)), "поля": short(f), "hex": frame.put(f).hex()}
        n, at = 0, []
        for g in groups:
            at.append(list(range(n + 1, n + len(g) + 1))); n += len(g)
        facts = {"номер журнала": number, "ключ голоса": me.pub.hex(), "валидаторы": [k.pub.hex() for k in keys],
                 "журнал": {"группы": at, "части начинаются с групп": [p + 1 for p in parts],
                            "состояние после записи": {str(i): told(fold(entries[:i])) for i in range(1, n + 1)},
                            "состояние частей с": {str(at[p][0]): told(fold(entries[at[p][0] - 1:])) for p in parts[1:]}},
                 "ID остановок": {str(i): stop_id(e[1]) for i, e in enumerate(entries, 1) if e[0] == "остановка"}}
    note = "Испытательные образцы, TEST. Ключи получены из открытых затравок и не дают прав ни в одной сети. Описание: docs/d2/format-votes.md."
    line = lambda v: json.dumps(v, ensure_ascii=False)
    with open(SAMPLES, "w") as f:
        f.write('{"о файле": ' + line(note) + ',\n"общее": ' + line(facts) + ',\n"образцы": {\n' + ",\n".join(line(k) + ": " + line(v) for k, v in out.items()) + "\n}}\n")
    print("образцов", len(out), "байт", sum(v["длина"] for v in out.values()))


def check():
    j = json.load(open(SAMPLES))
    facts = j["общее"]
    count = dict.fromkeys(("обрыв", "лишний байт", "порча байта", "принята порча", "пределы чисел", "коды", "подписи", "состояния", "обрывы журнала", "порча журнала", "вторая подпись отклонена", "неверные журналы"), 0)
    values, places = {}, []
    def spy(cls):
        old = cls.get
        def get(self, s):
            places.append((s.base + s.i, self)); return old(self, s)
        cls.get = get
    for c in (U, Code):
        spy(c)
    step = lambda x, most: x[::1 + len(x) // most]
    for name, v in j["образцы"].items():
        b = bytes.fromhex(v["hex"])
        places.clear()
        values[name] = got = read(frame, b)
        marks = list(places)
        assert short(got) == v["поля"] and frame.put(got) == b and len(b) == v["длина"], name
        assert refused(read, frame, b + b"\0"); count["лишний байт"] += 1
        for n in step(list(range(len(b))), 400):
            assert refused(read, frame, b[:n]), (name, n); count["обрыв"] += 1
        for n in sorted(set(step(list(range(len(b))), 600)) | {m + i for m, _ in marks for i in range(3) if m + i < len(b)}):
            bad = b[:n] + bytes([b[n] ^ 1]) + b[n + 1:]
            try:
                assert frame.put(read(frame, bad)) == bad, (name, n, "второй вид"); count["принята порча"] += 1
            except Refuse:
                pass
            count["порча байта"] += 1
        for at, f in marks:
            if isinstance(f, U):
                for x in {f.low, f.high}:
                    assert not refused(read, frame, b[:at] + x.to_bytes(f.n, "big") + b[at + f.n:], why="предел числа"), (name, at, x); count["пределы чисел"] += 1
                for x in {f.low - 1, f.high + 1, (1 << 8 * f.n) - 1}:
                    if 0 <= x < 1 << 8 * f.n and not f.low <= x <= f.high:
                        assert refused(read, frame, b[:at] + x.to_bytes(f.n, "big") + b[at + f.n:]), (name, at, x); count["пределы чисел"] += 1
            else:
                for x in set(range(256)) - set(f.by):
                    assert refused(read, frame, b[:at] + bytes([x]) + b[at + 1:]), (name, at, x); count["коды"] += 1
    assert set(data) == {v["вид"] for v in values.values()} and set(stop.cases) == {v["данные"][0] for v in values.values() if v["вид"] == "остановка"}
    # Подписи
    seen = set()
    def signed(v, own=None):
        if isinstance(v, dict):
            if "сообщение" in v and "подпись" in v:
                m = v["сообщение"]
                yield m["вид"], v.get("номер", 2), Said(*KINDS).put(m), v["подпись"]
            if "подписи" in v:
                for i, s in enumerate(v["подписи"]):
                    yield s.get("вид") or v["вид"], s["номер"], core.quorum_message(v, i), s["подпись"]
            for x in v.values():
                yield from signed(x)
        elif isinstance(v, list):
            for x in v:
                yield from signed(x)
    for name, v in values.items():
        for purpose, who, m, s in signed(v["данные"]):
            if (m, s) not in seen:
                seen.add((m, s))
                assert signed_by(bytes.fromhex(facts["валидаторы"][who]), purpose, m, s), (name, purpose); count["подписи"] += 1
    assert facts["валидаторы"][2] == facts["ключ голоса"]
    # Журнал: цепочка, части по 4 096, состояние после каждой записи
    J = facts["журнал"]
    numbers = [n for g in J["группы"] for n in g]
    frames = [next(v for k, v in values.items() if k.split(" ")[0] == str(n)) for n in numbers]
    entries = [(f["вид"], f["данные"]) for f in frames]
    before = facts["номер журнала"]
    for f in frames:
        assert frame_hash(before, f) == f["хеш"]; before = f["хеш"]
    for n in numbers:
        assert told(fold(entries[:n])) == J["состояние после записи"][str(n)], n; count["состояния"] += 1
    for start, want in J["состояние частей с"].items():
        got = told(fold(entries[int(start) - 1:]))
        full = J["состояние после записи"][str(numbers[-1])]
        begun = J["состояние после записи"][str(int(start) - 1)]    # состояние перед сводкой
        whole = begun["высота"] >= got["первая"]                  # часть начата после решения высоты: прежнюю можно удалить
        keep = [k for k in full if k != "первая"] if whole else ["последняя подпись", "готовность", "остановки"]
        assert got == want and all(got[k] == full[k] for k in keep), start; count["состояния"] += 1
    # Сразу после сводки с повторами: то, что обязано пережить удаление прежней части
    for g in J["части начинаются с групп"][1:]:
        ns = J["группы"][g - 1]
        now, before_ = fold(entries[ns[0] - 1:ns[-1]]), fold(entries[:ns[0] - 1])
        assert now["высота"] >= now["первая"] >= before_["высота"], g
        assert all(now[k] == before_[k] for k in ("последняя подпись", "готовность", "остановки"))
        assert now["первая"] > before_["высота"] or all(now[k] == before_[k] for k in ("высота", "раунд", "блокировка", "возможное решение")), g
        count["состояния"] += 1
    for n, id_ in facts["ID остановок"].items():
        assert stop_id(entries[int(n) - 1][1]) == id_
    raw = [[frame.put(frames[n - 1]) for n in g] for g in J["группы"]]
    b, end = core.lay(raw)
    assert core.unlay(b, end) == [x for g in raw for x in g]
    # Обрыв и порча: граница на каждой записи, файл режут у конца каждой записи и посреди неё
    ends, i = [], 0
    for r in [x for g in raw for x in g]:
        i = b.index(r, i) + len(r); ends.append(i)
    assert ends[-1] == end
    def opened(file, accepted):
        try:
            return recover(file, facts["номер журнала"], ends[accepted - 1], frames[accepted - 1]["хеш"])
        except Lost:
            return None
    for accepted in numbers:
        state = fold(entries[:accepted])
        for at in sorted({e + n for e in ends for n in (-1, 0, 1, -40)}):
            got = opened(b[:at], accepted)
            assert (got is None) == (at < ends[accepted - 1]) and (got is None or got == entries[:accepted]), (accepted, at); count["обрывы журнала"] += 1
        for at in [e - n for e in ends for n in (1, 33, 60)]:
            got = opened(b[:at] + bytes([b[at] ^ 1]) + b[at + 1:], accepted)
            assert (got is None) == (at < ends[accepted - 1]) and (got is None or got == entries[:accepted]), (accepted, at); count["порча журнала"] += 1
        out_ = {json.dumps(d["сообщение"]): d["сообщение"] for k, d in entries[:accepted] if k in ("подпись", "готовность")}
        for m in out_.values():
            assert ask(entries[:accepted], state, m) == ("отказ" if state["остановки"] else "прежняя подпись")
            other = {**m, "блок": "ab" * 32} if "блок" in m else {**m, "за": "ab" * 32}
            assert ask(entries[:accepted], state, other).startswith("отказ"), (accepted, m["вид"]); count["вторая подпись отклонена"] += 1
    # После сжатия: меньший номер плана — отказ, прежний — прежняя подпись
    ready = next(d for k, d in entries if k == "готовность")["сообщение"]
    tail = entries[J["группы"][9][0] - 1:J["группы"][9][-1]]
    state = fold(tail)
    assert ask(tail, state, ready) == "прежняя подпись" and ask(tail, state, {**ready, "план": 2}) == "подписать"
    for other in (dict(genesis_id="00" * 32), dict(комитет="KB"), dict(chain_id="OTHER")):
        assert ask(tail, state, {**ready, "план": 9, **other}) == "отказ"
    up = copy.deepcopy(tail); up[2][1]["сообщение"]["план"] = 5
    assert ask(up, fold(up), {**ready, "план": 4}) == "отказ и остановка"
    # Журналы, которых порядок записи не создаёт
    def wrong(change, base=entries):
        e = copy.deepcopy(base)
        done = change(e)
        e = e if done is None else done
        try:
            fold(e)
        except Lost:
            count["неверные журналы"] += 1
            return
        assert False, change
    kind = lambda e, k: next(i for i, x in enumerate(e) if x[0] == k)
    wrong(lambda e: e[1:]); wrong(lambda e: [])
    s, r = kind(entries, "подпись"), kind(entries, "готовность")
    for n in (s, r):                                              # та же запись — повтор, другая с тем же местом — нельзя
        assert told(fold(entries[:n + 1] + [entries[n]])) == told(fold(entries[:n + 1]))
        wrong(lambda e: e[:n + 1] + [(e[n][0], {**e[n][1], "подпись": "00" * 3309})])
    wrong(lambda e: e[:r + 1] + [e[s]])
    wrong(lambda e: e[kind(e, "выход")][1].update(остановка="00" * 32))
    wrong(lambda e: e + [("выход", {"остановка": facts["ID остановок"][str(numbers[-1])], "основание": "блок верен"})])
    wrong(lambda e: e[0][1].update(первая=62)); wrong(lambda e: e[0][1].update(комитет="KB")); wrong(lambda e: e[0][1].update(genesis_id="00" * 32))
    i = kind(entries, "выход")
    wrong(lambda e: e[:i] + [("подпись", next(d for k, d in reversed(e) if k == "подпись"))])
    sign_ = next(v for v in values.values() if v["вид"] == "подпись" and v["данные"]["сообщение"]["вид"] == "голос" and v["данные"]["сообщение"]["за"])
    for change in (dict(блокировка=None), dict(блокировка={"r": 1, "блок": sign_["данные"]["сообщение"]["за"]}), {"возможное решение": {"r": 9, "блок": "00" * 32}}):
        assert refused(frame.put, {**sign_, "данные": {**sign_["данные"], **change}}, why="связь полей")
    v = values["остановка: противоречие"]
    f = v["данные"][1]
    assert refused(frame.put, {**v, "данные": ["противоречие истории", dict(первый=f["второй"], второй=f["первый"])]}, why="связь полей")
    assert refused(read, frame, (FRAME_MAX + 1).to_bytes(4, "big") + bytes(64), why="предел записи")
    # Наибольшая остановка: блок 983 040 байт и 100 подписей помещаются в рамку
    f = values["остановка: противоречие"]["данные"][1]["первый"]
    tick = next(d for k, d in entries if k == "тело блока")["тело"]["записи"][0]
    full, left = [], core.BLOCK_MAX - len(header.put(f["заголовок"])) - 14
    while left:
        n = 38 if left == 38 or left >= 38 + 69 else left if left <= 68 else left - 38
        full.append({**tick, "owner": "K" * (n - 36)}); left -= n
    q = f["сертификат"]
    whole = ["решён неверный блок", {"блок": {"заголовок": f["заголовок"], "тело": {"версия": 1, "источники": [], "входы": [], "записи": full}}, "сертификат": {**q, "подписи": [{"номер": k, "подпись": q["подписи"][0]["подпись"]} for k in range(100)]}}]
    v = {"номер": 1, "вид": "остановка", "данные": whole, "хеш": "00" * 32}
    raw_ = frame.put(v)
    assert core.BLOCK_MAX + 331_000 < len(raw_) <= FRAME_MAX and read(frame, raw_) == v
    print("образцов", len(values), "записей в журнале", len(numbers)); print(*(f"{k}: {v}" for k, v in count.items()), sep="\n"); print("все проверки прошли")


if __name__ == "__main__":
    {"make": make, "check": check}[sys.argv[1]]()
