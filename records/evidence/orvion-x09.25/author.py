"""Программа автора для docs/d2/format-trust.md: образцы записи журнала основания.

python3 -B author.py make   — собрать образцы заново
python3 -B author.py check  — собрать и сверить с файлом на диске (код 1, если не совпало)
Байтовые помощники и схемы ядра и сети — из программ автора orvion-x09.5 и orvion-x09.12.
Вложенные подтверждение и источник взяты из образцов сети. Подписи у изменённых копий не сходятся:
чтение их не проверяет.
"""
import copy, hashlib, importlib.util, json, os, sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "../orvion-x09.5"))
import author as core
spec = importlib.util.spec_from_file_location("net", os.path.join(HERE, "../orvion-x09.12/author.py"))
net = importlib.util.module_from_spec(spec)
spec.loader.exec_module(net)
from author import Code, H, List, Option, Rec, TIME_MAX, U, Var, b32, lab, need, num, pos_num, read, short, source, ver

SAMPLES = os.path.join(HERE, "../../../docs/d2/format-trust-samples.json")
JOURNAL = "07" * 32

# Схема: порядок полей — порядок таблиц описания.
time_ = U(8, 0, TIME_MAX)
point = net.proof_of("POINT")
halt = Var(**{
    "блоки высоты": (1, Rec(("свой", source), ("чужой", source),
                            rule=lambda v: place(v["свой"]) == place(v["чужой"]) and v["свой"]["заголовок"] != v["чужой"]["заголовок"])),
    "точки": (2, Rec(("номер", num), ("своя", b32), ("чужая", b32), ("свидетельства", List(point, 2, 1)), rule=lambda v: v["своя"] != v["чужая"])),
    "версия": (3, Rec(("точка", Option(net.Bytes()))))})
spot = Var(высота=(1, Rec(("комитет", lab), ("h", pos_num))), точка=(2, Rec(("номер", num))))
pair = Rec(("место", spot), ("первый", b32), ("второй", b32), ("верный", Option(b32)), rule=lambda v: v["первый"] != v["второй"])
link = Rec(("номер", num), ("h", num), ("блок", b32))
state = Rec(("версия", ver), ("genesis_id", b32), ("точка", Option(point)), ("отсчёт", time_),
            ("сверка", List(link, 16)), ("остановка", Option(halt)),
            ("открытые", List(pair, 16)), ("разобранные", List(pair, 256)))
KIND = Code(основание=48)


def place(s):
    """Место источника: шесть полей из format.md#votes."""
    return [s["заголовок"][n] for n in ("genesis_id", "chain_id", "комитет", "epoch", "rules_v", "h")]


class Frame:
    def put(self, v):
        d = state.put(v["данные"])
        need(1 <= len(d) <= 2_097_152, "предел записи")
        return len(d).to_bytes(4, "big") + pos_num.put(v["номер"]) + KIND.put(v["вид"]) + d + b32.put(v["хеш"])

    def get(self, s):
        n = int.from_bytes(s.take(4), "big")
        need(1 <= n <= 2_097_152, "предел записи")
        number, kind = pos_num.get(s), KIND.get(s)
        return {"номер": number, "вид": kind, "данные": read(state, s.take(n), s.i - n), "хеш": b32.get(s)}


frame = Frame()


def text(s):
    return hashlib.sha256(b"TEST ORVION trust " + s.encode()).hexdigest()


def other(s, mark):
    """Копия источника с другим корнем: другой заголовок того же места, в сертификате его ID."""
    s = copy.deepcopy(s)
    s["заголовок"]["корень"] = text(mark)
    s["сертификат"]["блок"] = core.block_id(s["заголовок"])
    return s


def values():
    j = json.load(open(net.SAMPLES))
    sample = lambda name: bytes.fromhex(j["образцы"][name]["hex"])
    G = j["общее"]["genesis ID"]
    t0 = read(net.genesis, sample("genesis"))["время"]
    proof = read(net.Message(4), sample("К4 точка"))["тело"][1]["подтверждение"]
    head = read(net.Message(4), sample("К4 голова"))["тело"][1]["источник"]
    assert core.confirm.put(proof) in sample("К4 точка") and source.put(head) in sample("К4 голова")
    assert proof["источник"]["заголовок"]["genesis_id"] == head["заголовок"]["genesis_id"] == G

    def rec(point=None, since=t0, links=(), stop=None, open_=(), done=()):
        return {"версия": 1, "genesis_id": G, "точка": point, "отсчёт": since, "сверка": list(links),
                "остановка": stop, "открытые": list(open_), "разобранные": list(done)}

    # Две точки с номером 1; своя — первая по ID, свидетельства в том же порядке.
    twin = {**proof, "источник": other(proof["источник"], "point root B")}
    (a, pa), (b, pb) = sorted(((p["источник"]["сертификат"]["блок"], p) for p in (proof, twin)), key=lambda x: x[0])
    second = other(head, "height root B")
    x, y = head["сертификат"]["блок"], second["сертификат"]["блок"]
    # Точка неизвестной версии: байты подтверждения с `версия` = 2.
    future = (b"\0\2" + core.confirm.put(proof)[2:]).hex()

    height = lambda c, h: ["высота", {"комитет": c, "h": h}]
    number = lambda n: ["точка", {"номер": n}]
    dispute = lambda at, first, second_, true=None: {"место": at, "первый": first, "второй": second_, "верный": true}
    open_ = [dispute(height(head["заголовок"]["комитет"], head["заголовок"]["h"]), x, y), dispute(number(1), a, b)]
    done = [dispute(height("KA", 58), text("KA 58 A"), text("KA 58 B"), text("KA 58 A")),
            dispute(height("REG", 12), text("REG 12 A"), text("REG 12 B"), text("REG 12 C")),
            dispute(number(2), text("point 2 A"), text("point 2 B"), text("point 2 B"))]
    return G, {
        "основание: genesis": rec(),
        "основание: точка и сверка": rec(proof, proof["источник"]["заголовок"]["время"], [{"номер": 1, "h": 9, "блок": text("link block 1")},
                                                                                      {"номер": 2, "h": 10, "блок": text("link block 2")}]),
        "остановка: блоки высоты": rec(stop=["блоки высоты", {"свой": head, "чужой": second}]),
        "остановка: точки": rec(stop=["точки", {"номер": 1, "своя": a, "чужая": b, "свидетельства": [pa, pb]}]),
        "остановка: версия точки": rec(stop=["версия", {"точка": future}]),
        "остановка: версия истории": rec(stop=["версия", {"точка": None}]),
        "споры": rec(open_=open_, done=done)}


def build():
    G, records = values()
    out, before = {}, JOURNAL
    for n, (name, data) in enumerate(records.items(), 1):
        d = state.put(data)
        before = H("запись", bytes.fromhex(before), pos_num.put(n), KIND.put("основание"), d).hex()
        f = {"номер": n, "вид": "основание", "данные": data, "хеш": before}
        b = frame.put(f)
        assert read(frame, b) == f, name
        out[name] = {"вид": "запись журнала основания", "длина": len(b), "поля": short(f), "hex": b.hex()}
    # 17 сверок не пишет и не читает: счёт стоит после версии, genesis_id, пустой точки и отсчёта.
    entry = records["основание: точка и сверка"]["сверка"][0]
    empty = records["основание: genesis"]
    d, at = state.put(empty), 2 + 32 + 1 + 8
    over = d[:at] + (17).to_bytes(4, "big") + link.put(entry) * 17 + d[at + 4:]
    for bad in (lambda: state.put({**empty, "сверка": [entry] * 17}), lambda: read(state, over, 0)):
        try:
            bad()
        except Exception as e:
            need("предел" in str(e), "17 сверок: не тот отказ")
        else:
            need(False, "17 сверок прошли")
    note = "Испытательные образцы, TEST. Ключи получены из открытых затравок и не дают прав ни в одной сети. Описание: docs/d2/format-trust.md."
    line = lambda v: json.dumps(v, ensure_ascii=False)
    body = ",\n".join(line(k) + ": " + line(v) for k, v in out.items())
    return out, ('{"о файле": ' + line(note) + ',\n"общее": ' + line({"номер журнала": JOURNAL, "genesis ID": G})
                 + ',\n"образцы": {\n' + body + "\n}}\n")


def main(cmd):
    out, new = build()
    if cmd == "make":
        with open(SAMPLES, "w", encoding="utf-8") as f:
            f.write(new)
    else:
        need(cmd == "check", "make или check")
        try:
            with open(SAMPLES, encoding="utf-8") as f:
                old = f.read()
        except FileNotFoundError:
            old = None
        if old != new:
            print("образцы на диске не совпадают")
            sys.exit(1)
    for name, v in out.items():
        print(v["длина"], name)


if __name__ == "__main__":
    main(sys.argv[1])
