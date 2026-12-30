"""python3 half1.py OUT.jsonl — половина 1 заданий ДП-07 по ../protocol.md: только задания, без ответов.

Входы — опубликованные наборы переноса и снимка: образцы, правки, списки, чужие записи, конверты и случаи снимка.
Ответы этих наборов сюда не попадают. Поток снимка из трёх частей собирает программа набора, orvion-x09.89/refusals.py.
Подписи делает openssl 3.5 или новее, детерминированно, ключами TEST из открытых затравок.
"""
import importlib.util, json, os, sys, tempfile

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
DOCS = os.path.join(HERE, "../../../../docs/d2")
spec = importlib.util.spec_from_file_location("snapshot_refusals", os.path.join(HERE, "../../orvion-x09.89/refusals.py"))
source = importlib.util.module_from_spec(spec)
spec.loader.exec_module(source)
core, m = source.core, source.m

TASKS, IDS, NUMBERS = [], set(), {}
SIGNED = {"снимок сверен": "байты сверки", "готовность к переносу": "байты переноса", "копия проверена": "байты копии"}


def add(ident, task, **fields):
    ident = "ч1/" + ident
    assert ident not in IDS, ident
    IDS.add(ident)
    TASKS.append({"id": ident, "task": task, **fields})


def load(name):
    with open(os.path.join(DOCS, f"format-{name}.json"), encoding="utf-8") as f:
        return json.load(f)


def join(v):
    """hex, целый или кусками."""
    return bytes.fromhex(v if isinstance(v, str) else "".join(v))


class Sample:
    """Образец: вид, номер внутри вида и байты."""
    def __init__(self, kind, b, method=None, cls=None):
        self.kind, self.b, self.cls = kind, b, cls
        self.label = f"{kind} {method}" if method else kind
        NUMBERS[self.label] = NUMBERS.get(self.label, 0) + 1
        self.base = f"{self.label}/{NUMBERS[self.label]}"
        self.read("верно", b)

    def read(self, tail, b):
        extra = {} if self.cls is None else {"class": self.cls}
        add(f"{self.base}/{tail}", "read", kind=self.kind, hex=b.hex(), **extra)

    def edits(self, rows):
        count = {}
        for path, at, cut, new, *_ in rows:
            count[path] = count.get(path, 0) + 1
            self.read(f"{path or 'запись'}/{count[path]}", self.b[:at] + join(new) + self.b[at + cut:])


def repeated(b, row):
    """Список на краю предела: устройство строки — docs/d2/format-net.md#refusals."""
    at, number, where, cut, times, width, parts, _, _, *more = row
    out = bytearray(b[:where])
    out[at:at + 4] = number.to_bytes(4, "big")
    for i in range(times):
        out += i.to_bytes(width, "big").join(map(bytes.fromhex, parts))
    out += b[where + cut:]
    if more:
        out[more[0]:more[0] + len(more[1]) // 2] = bytes.fromhex(more[1])
    return bytes(out)


def records():
    doc, bad = load("move-samples"), load("move-refusals")
    known = {}
    for name, v in doc["образцы"].items():
        kind, b = v["вид"], join(v["hex"])
        if kind.startswith("сообщение К"):
            known[name] = Sample("конверт", b, v["поля"]["метод"], int(kind[-1]))
        else:
            known[name] = Sample(kind, b)
    for name, base in source.BASES.items():                            # каждый элемент каждого сохранённого снимка
        if name == "три части":
            continue
        at = 0
        for _, b in source.elements(base["поток"]):
            known[f"{name}, элемент с байта {at}"] = Sample("элемент снимка", b)
            at += len(b)
    for name, rows in bad["правки"].items():
        known[name].edits(rows)
    for name, size, rows in bad["элементы"]:
        assert len(known[name].b) == size, name
        known[name].edits(rows)
    for i, (name, path, *row) in enumerate(bad["списки"]):
        known[name].read(f"{path}/край-{row[1]}-{i}", repeated(known[name].b, row))
    others = {"ядро": load("samples"), "сеть": load("net-samples"), "перенос": doc}
    for i, (name, at, cut, first, file, other, *_) in enumerate(bad["записи"]):
        b, record = known[name].b, join(others[file]["образцы"][other]["hex"])
        known[name].read(f"чужая запись/{i}", b[:at] + bytes.fromhex(first) + record + b[at + cut:])
    for cls, code, reply, _ in bad["конверты"]:
        b = bytes([0, 1, 1]) + b"T" + bytes([code]) + (1).to_bytes(8, "big") + (b"\1" + (1).to_bytes(8, "big") if reply else b"\0")
        add(f"конверт/голова/{cls}-{code}-{reply}", "read", kind="конверт", hex=b.hex(), **{"class": cls})
    for code in (37, 38, 39):
        for cls in range(1, 7):
            b = bytes([0, 1, 1]) + b"T" + bytes([code]) + (1).to_bytes(8, "big") + b"\0"
            add(f"конверт/голова/запрещённый-{cls}-{code}", "read", kind="конверт", hex=b.hex(), **{"class": cls})
    return doc


def snapshots():
    names = {"хеш": "hash", "genesis_id": "genesis_id", "chain_id": "chain_id", "комитет": "committee", "h": "h", "корень заголовка": "committee_root"}
    for i, case in enumerate(load("snapshot-refusals")["случаи"], 1):
        base = source.BASES[case["снимок"]]
        head = join(case["голова"]) if "голова" in case else base["голова"]
        stream = base["поток"]
        if "поток" in case:
            stream = b"".join(stream[p[0]:p[1]] if isinstance(p, list) else bytes.fromhex(p) for p in case["поток"])
        pieces = source.cut(stream)
        for k, how in case.get("портят", []):
            d = pieces[k]
            pieces[k] = {"байт": d[:-1] + bytes([d[-1] ^ 1]), "короче": d[:-1], "длиннее": d + b"\0"}[how]
        asked = dict(base["просят"])
        if {"диапазон", "корень заголовка"} & set(case.get("просят", {})):  # другая область заменяет прежнюю целиком
            asked = {k: v for k, v in asked.items() if k not in ("диапазон", "корень заголовка")}
        asked |= case.get("просят", {})
        wanted = {names[k]: v for k, v in asked.items() if k in names}
        if "диапазон" in asked:
            wanted["start"], wanted["end"] = asked["диапазон"]
        sent = [pieces[k] for k in case.get("шлют", range(len(pieces)))]
        send = lambda tail, parts: add(f"snapshot/{i}/{tail}", "snapshot", head=head.hex(), wanted=wanted, parts=[p.hex() for p in parts])
        send(case["имя"], sent)
        if case.get("портят"):                                         # та же часть ещё раз, теперь верная
            right = source.cut(stream)
            again = [p for k, bad in enumerate(pieces) for p in ([bad, right[k]] if bad != right[k] else [bad])]
            send(case["имя"] + ", повтор", again)


def signatures(doc, folder):
    samples = doc["образцы"]
    key, other = (core.Key(folder, "x09.17 ч1 " + n) for n in ("подпись", "чужая подпись"))
    flip = lambda hexed, at: (lambda b: b[:at] + bytes([b[at] ^ 1]) + b[at + 1:])(bytes.fromhex(hexed)).hex()
    for title, name in (("К1 снимок сверен", "снимок сверен"), ("К1 готовность к переносу", "готовность к переносу"), ("К1 копия проверена", "копия проверена")):
        whole = join(samples[title]["hex"])
        value = core.read(m.TYPES[samples[title]["вид"]], whole)["тело"]
        tail = core.index.put(value["номер"]) + bytes.fromhex(value["подпись"])
        net_head = len(whole) - len(tail)
        text = next(whole[i:net_head] for i in range(net_head) if whole[i:i + 1] == bytes([core.P[name]]) and whole[i + 1:i + 34] == b"\1" + bytes.fromhex(doc["общее"]["genesis ID"]))
        kind, n = SIGNED[name], 0
        sample = Sample(kind, text)
        cuts = [("запись", 0, len(text), ""), ("запись", len(text), 0, "00"), ("запись", len(text) - 1, 1, "")]
        cuts += [("вид", 0, 1, f"{p:02x}") for p in range(0x80, 0x8D) if p != text[0]] + [("алгоритм", 1, 1, x) for x in ("00", "02", "")]
        sample.edits(cuts)
        voters = doc["общее"]["валидаторы"][f"{value['сообщение']['комитет']} {value['сообщение']['epoch']}"]
        ask = lambda label, message=text, sig=None, pub=None: add(
            f"signature/{name}/{label}", "signature", of=name, message=message.hex(), signature=sig or good, key=pub or key.pub.hex())
        good = key.sign(name, text)
        ask("верно")
        ask("подпись образца", sig=value["подпись"], pub=voters[value["номер"]])
        ask("другой ключ", pub=other.pub.hex())
        ask("подпись изменена", sig=flip(good, 7))
        ask("сообщение изменено", message=text[:-1] + bytes([text[-1] ^ 1]))
        ask("алгоритм 2", message=text[:1] + b"\2" + text[2:])
        ask("обрыв", message=text[:-1])
        ask("лишнее", message=text + b"\0")
        for purpose in core.P:
            if core.P[purpose] >= 0x80 and purpose != name:
                ask("ctx " + purpose, sig=key.sign(purpose, text))
        for foreign in SIGNED:
            if foreign != name:
                ask("вид " + foreign, message=bytes([core.P[foreign]]) + text[1:])
    blocks = {f"{c} {b['h']}": b["заголовок"] for c, rows in doc["общее"]["ход"].items() for b in rows if "h" in b}
    for name, v in samples.items():
        if v["вид"] == "вход":
            place, b = " ".join(name.split()[1:3]), join(v["hex"])
            head = join(blocks[place])
            ask = lambda label, h=head, e=b: add(f"entry-signed/{name}/{label}", "entry-signed", header=h.hex(), hex=e.hex())
            ask("верно")
            ask("другой блок", h=join(blocks["KA 5" if place != "KA 5" else "REG 6"]))
            ask("вход обрыв", e=b[:-1])
            ask("заголовок обрыв", h=head[:-1])
            ask("оба неверны", h=head + b"\0", e=b[:-1])


def main(target):
    with tempfile.TemporaryDirectory() as folder:
        doc = records()
        snapshots()
        signatures(doc, folder)
    with open(target, "w", encoding="utf-8") as out:
        for task in TASKS:
            out.write(json.dumps(task, ensure_ascii=False, separators=(",", ":")) + "\n")
    print("заданий:", len(TASKS))


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("нужно: python3 half1.py OUT.jsonl")
    main(sys.argv[1])
