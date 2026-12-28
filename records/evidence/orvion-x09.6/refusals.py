"""Испорченные образцы ядра P1: docs/d2/format-refusals.json. Запуск: python3 refusals.py

Берёт верные образцы и описание полей из программы автора описания, records/evidence/orvion-x09.5/author.py.
В каждом поле каждого вида записи делает по одной правке: край предела, шаг за край, чужой код, обрыв.
Ожидаемый ответ даёт чтение той же программы. Имена видов отказа — таблица NAMES и функция number ниже. Код Rust здесь не участвует.
"""
import json, pathlib, sys

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "orvion-x09.5"))
import author as a

OUT = HERE.parents[2] / "docs/d2/format-refusals.json"
# Виды отказа: docs/d2/format.md#rules
NAMES = {"обрыв": "обрыв", "лишние байты": "лишнее", "предел числа": "предел", "предел списка": "предел", "предел блока": "предел",
         "предел записи": "предел", "код": "код", "метка": "метка", "версия": "версия", "порядок": "порядок", "связь полей": "связь"}
where, marks = [], []


def step(name, t, s):
    where.append(name)
    try:
        return t.get(s)
    finally:
        where.pop()


def mark(cls):
    old = cls.get
    def get(self, s):
        marks.append((s.base + s.i, self, "/".join(where)))
        return old(self, s)
    cls.get = get


def number(self, s):
    v = int.from_bytes(s.take(self.n), "big")
    a.need(self.low <= v <= self.high, "версия" if self is a.ver else "код" if self.n == 1 else "предел числа")
    return v


def fields(self, s):
    v = {n: step(n, t, s) for n, t in self.fields}
    a.need(not self.rule or self.rule(v), "связь полей")
    return v


def items(self, s):
    n = int.from_bytes(s.take(4), "big")
    a.need(self.low <= n <= self.high, "предел списка")
    v = [step("[]", self.t, s) for _ in range(n)]
    a.need(not self.rule or self.rule(v), "порядок")
    return v


def variant(self, s):
    n = self.code.get(s)
    return [n, step(n, self.cases[n], s)]


def proof(self, s):
    v = self.head.get(s)
    return {**v, "конец": step("конец", self.end(v), s)}


def frame(self, s):
    marks.append((s.base + s.i, self, "длина данных"))
    n = int.from_bytes(s.take(4), "big")
    a.need(1 <= n <= 2_097_152, "предел записи")
    v = {"номер": step("номер", a.pos_num, s), "вид": step("вид", self.kinds, s)}
    inner = a.In(s.take(n), s.base + s.i - n)
    v["данные"] = step("данные", self.data[v["вид"]], inner)
    a.need(inner.i == n, "лишние байты")
    return {**v, "хеш": step("хеш", a.b32, s)}


a.U.get, a.Rec.get, a.List.get, a.Var.get, a.KeyProof.get, a.Frame.get = number, fields, items, variant, proof, frame
for c in (a.U, a.Code, a.Fix, a.Label, a.Option, a.List):
    mark(c)


def edits(b, at, t):
    """Правки одного поля: место, сколько байт убрать, что вставить."""
    if isinstance(t, a.U):
        near = {t.low - 1, t.low, t.high, t.high + 1}
        return [(at, t.n, x.to_bytes(t.n, "big")) for x in sorted(near) if 0 <= x < 1 << 8 * t.n]
    if isinstance(t, a.Code):
        alien = next(x for x in range(256) if x not in t.by)
        return [(at, 1, bytes([x])) for x in sorted({*t.by, alien, 255}) if x != b[at]]
    if isinstance(t, a.Fix):
        return [(at + t.n - 1, len(b) - at - t.n + 1, b"")]
    if isinstance(t, a.Label):
        n = b[at]
        long = b"\x20" + b"K" * 32, b"\x21" + b"K" * 33
        return [(at, 1, b"\0"), (at, 1, b"\xff"), *((at, n + 1, x) for x in long), (at + 1, 1, b"1"), (at + n, 1, b"a"), (at + n, 1, b"\xff"),
                *((at, len(b) - at, x) for x in (b"\x20", b"\x21"))]                                                # длина на пределе и за ним, байтов нет
    if isinstance(t, a.Option):
        return [(at, 1, b"\2")]
    if isinstance(t, a.List):
        return [(at, 4, x.to_bytes(4, "big")) for x in sorted({t.low - 1, t.low, t.high, t.high + 1, 2 ** 32 - 1}) if x >= 0]
    return [(at, 4, x.to_bytes(4, "big")) for x in (0, 1, 2_097_152, 2_097_153, 2 ** 32 - 1)]


def rules(name, b, found):
    """Нарушения порядка и связи полей, которых правка одного поля не даёт."""
    spot = lambda end: [m[0] for m in found if m[2].endswith(end)]
    if name == "привязка X":
        yield "members", (spot("members/[]")[1], 3, b"\2KA")
    if name in ("сертификат высоты KA 41", "сертификат раунда, голоса"):
        one, two, *_ = spot("подписи/[]/номер")
        yield "подписи", (two, 2, b[one:one + 2])
        yield "подписи", (one, 2, a.index.put(98))
    if name == "корни KA 41":
        at, low, high = spot("строки")[0], bytes(33), b"\xff" * 33
        line = lambda x, y: x + y + bytes(32)
        mid = b"\1" + bytes(32)
        yield "строки/[]", (at + 4, 66, high + low)
        yield "строки/[]", (at + 4, 66, mid + mid)
        yield "строки", (at, 4 + 98, b"\0\0\0\2" + line(low, mid) + line(mid, high))
        yield "строки", (at, 4 + 98, b"\0\0\0\2" + line(mid, high) + line(low, mid))
        yield "строки", (at, 4 + 98, b"\0\0\0\2" + line(low, b"\2" + bytes(32)) + line(mid, high))


def answer(t, b):
    try:
        v = a.read(t, b)
    except a.Refuse as e:
        return NAMES[str(e)]
    assert t.put(v) == b
    return "принято"


def build(source, types, file, note, kind=lambda v: v["вид"], rules=rules):
    """Набор правок к образцам source. kind — вид записи, у каждого вида свои поля."""
    out, seen, count = {}, set(), {}
    for name, v in json.load(open(source))["образцы"].items():
        t, b, k = types[v["вид"]], bytes.fromhex(v["hex"]), kind(v)
        marks.clear()
        a.read(t, b)
        found = list(marks)
        todo = [("", (0, len(b), b"")), ("", (len(b), 0, b"\0"))] if k not in seen else []
        seen.add(k)
        for at, field, path in found:
            if (k, path) not in seen:
                seen.add((k, path))
                todo += [(path, e) for e in edits(b, at, field)]
        todo += rules(name, b, found)
        rows = []
        for path, (at, cut, put) in todo:
            bad = b[:at] + put + b[at + cut:]
            if bad != b:
                rows.append([path, at, cut, put.hex(), len(bad), answer(t, bad)])
                count[rows[-1][-1]] = count.get(rows[-1][-1], 0) + 1
        if rows:
            out[name] = rows
    line = lambda v: json.dumps(v, ensure_ascii=False)
    with open(file, "w", encoding="utf-8") as f:
        f.write('{"о файле": ' + line(note) + ',\n"редакция": 1,\n"правки": {\n')
        f.write(",\n".join(line(n) + ": [\n" + ",\n".join(map(line, r)) + "]" for n, r in out.items()) + "\n}}\n")
    print("образцов", len(out), "правок", sum(map(len, out.values())), count, "полей", len(seen))


if __name__ == "__main__":
    build(a.SAMPLES, a.TYPES, OUT, "Испорченные образцы, TEST. Правка: поле, место, сколько байт убрать, что вставить, длина после правки, ответ чтения. Описание: docs/d2/format.md#samples.")
