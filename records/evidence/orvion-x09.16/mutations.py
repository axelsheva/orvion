"""Намеренные ошибки чтения переноса и снимка: каждую обязаны поймать тесты пакета format.
Запуск из корня копии: python3 -B records/evidence/orvion-x09.16/mutations.py. Правит файлы и возвращает их.
Прогон одной ошибки — программа ядра, records/evidence/orvion-x09.6/mutations.py. Ниже: имя, файл, было, стало.
Поля, числа и пределы перебирают функции fields, numbers и limits, правила записаны по одному.
"""
import pathlib, re, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1] / "orvion-x09.6"))
from mutations import run

SOURCE = pathlib.Path(__file__).resolve().parents[3] / "crates/format/src"
TEXT = (SOURCE / "moves.rs").read_text(encoding="utf8")
M = [
    # план и коды
    ("план вида 2 не читают", "moves.rs", "if input.first() == Some(MoveKind::Move as u8) {", "if input.first().is_none() {"),
    ("план без правила", "moves.rs", "Move(Valid<MovePlan>),", "Move(MovePlan),"),
    ("пустой диапазон плана", "moves.rs", "link(self.start < self.end && self.committee != self.before)", "link(self.start <= self.end && self.committee != self.before)"),
    ("план сам себе", "moves.rs", "link(self.start < self.end && self.committee != self.before)", "link(self.start < self.end)"),
    ("край плана не сверен", "moves.rs", "link(self.start < self.end && self.committee != self.before)", "link(self.committee != self.before)"),
    ("объединение кодом 2", "moves.rs", '3 Join "объединение"', '2 Join "объединение"'),
    ("ресурсы переставлены", "moves.rs", '1 Bytes "байты", 2 Units "единицы"', '2 Bytes "байты", 1 Units "единицы"'),
    ("контракт кодом 1", "moves.rs", '0 Absent "нет", }\n    CheckedKind', '1 Absent "нет", }\n    CheckedKind'),
    # ошибки независимого читателя: принят соседний код, порядок сверяют позже
    ("действие 2 принято", "moves.rs", '1 Split "деление", 3', '1 Split "деление", 2 Other "другое", 3'),
    ("ресурс 3 принят", "moves.rs", '2 Units "единицы", }', '2 Units "единицы", 3 Other "другое", }'),
    ("контракт 1 принят", "moves.rs", 'Contract { 0 Absent "нет", }', 'Contract { 0 Absent "нет", 1 Other "другое", }'),
    ("контракт 2 принят", "moves.rs", 'Contract { 0 Absent "нет", }', 'Contract { 0 Absent "нет", 2 Other "другое", }'),
    ("область 3 принята", "moves.rs", '2 Range(Valid<Range>) "диапазон",', '2 Range(Valid<Range>) "диапазон",\n        3 Other(Nothing) "другое",'),
    ("сдвиг 3 принят", "moves.rs", '2 Minus(Positive) "минус",', '2 Minus(Positive) "минус",\n        3 Other(Nothing) "другое",'),
    ("элемент 36 принят", "moves.rs", '    35 Service(', '    36 Other(RangeKey, RangeEnd) "другой",\n    35 Service('),
    ("чужой вид в методе 19 принят", "moves.rs", '0x89 Checked "снимок сверен", }', '0x89 Checked "снимок сверен", 0x8a Other "другое", }'),
    ("порядок вкладов после всех полей", "moves.rs", TEXT, TEXT.replace("Valid<List<Share, 0, 1_024>>", "List<Share, 0, 1_024>").replace("        let used = self.used.get();\n        link(", "        let used = self.used.get();\n        self.shares.check()?;\n        link(")),
    ("ответ 91 с кодом 3", "moves.rs", '1 Head(Box<Valid<SnapshotHead>>) "голова",', '1 Head(Box<Valid<SnapshotHead>>) "голова",\n        3 Other(Nothing) "другое",'),
    ("ответ 93 с кодом 3", "moves.rs", '1 Part(Part) "часть",', '1 Part(Part) "часть",\n        3 Other(Nothing) "другое",'),
    ("без вкладов предел не сверен", "moves.rs", "used <= self.available.get()", "(used <= self.available.get() || self.shares.as_slice().is_empty())"),
    ("записи операции: достаточно роста h", "moves.rs", "order(self.as_slice().is_sorted_by(|a, b| key(a) < key(b)))\n    }\n}\n\n/// Запись роли", "order(self.as_slice().is_sorted_by(|a, b| key(a) < key(b) || a.height < b.height))\n    }\n}\n\n/// Запись роли"),
    # правила записей
    ("пустой диапазон в четырёх записях", "moves.rs", "                link(self.start < self.end)\n", "                link(self.start <= self.end)\n"),
    *((f"{name}: диапазон не сверен", file, old, new) for name, file, old, new in (
        ("SHUT", "record.rs", "Shut(Box<Valid<moves::Shut>>)", "Shut(Box<moves::Shut>)"),
        ("OPEN", "record.rs", "Open(Box<Valid<moves::Open>>)", "Open(Box<moves::Open>)"),
        ("делить", "moves.rs", "Option<Valid<Cut>>", "Option<Cut>"),
        ("область", "moves.rs", "2 Range(Valid<Range>)", "2 Range(Range)"))),
    ("вклады с повтором", "moves.rs", "|a, b| a.start < b.start", "|a, b| a.start <= b.start"),
    ("вклады без порядка", "moves.rs", "Valid<List<Share, 0, 1_024>>", "List<Share, 0, 1_024>"),
    ("итоги WINDOW без правила", "moves.rs", '"h" height: Positive,\n        "итоги" totals: Valid<Totals>', '"h" height: Positive,\n        "итоги" totals: Totals'),
    ("итоги WINDOW_END без правила", "moves.rs", 'WindowEnd { "итоги" totals: Valid<Totals>, }', 'WindowEnd { "итоги" totals: Totals, }'),
    ("занято больше доступного", "moves.rs", "used <= self.available.get()", "used <= self.available.get() + 1"),
    ("занято ровно доступному отклонено", "moves.rs", "used <= self.available.get()", "used < self.available.get()"),
    ("вклады больше занятого", "moves.rs", "&& shares <= used", "&& shares <= used + 1"),
    ("вклады ровно занятому отклонены", "moves.rs", "&& shares <= used", "&& shares < used"),
    ("группа больше занятого", "moves.rs", "g.weight.get() <= used", "g.weight.get() <= used + 1"),
    ("группа ровно занятому отклонена", "moves.rs", "g.weight.get() <= used", "g.weight.get() < used"),
    ("делить больше вкладов", "moves.rs", "c.share.get() <= shares", "c.share.get() <= shares + 1"),
    ("делить сверено с занятым", "moves.rs", "c.share.get() <= shares", "c.share.get() <= used"),
    ("делить ровно вкладам отклонено", "moves.rs", "c.share.get() <= shares", "c.share.get() < shares"),
    ("горячий ключ больше занятого", "moves.rs", "link(self.weight <= self.used)", "link(self.weight.get() <= self.used.get() + 1)"),
    ("горячий ключ ровно занятому отклонён", "moves.rs", "link(self.weight <= self.used)", "link(self.weight < self.used)"),
    ("горячий ключ без правила", "moves.rs", "1 HotKey(Valid<HotKey>)", "1 HotKey(HotKey)"),
    ("минус ноль принят", "moves.rs", '2 Minus(Positive) "минус"', '2 Minus(Number) "минус"'),
    ("знаки переставлены", "moves.rs", '1 Plus(Number) "плюс",\n        2 Minus(Positive) "минус"', '2 Plus(Number) "плюс",\n        1 Minus(Positive) "минус"'),
    # подписи
    ("копии: один номер дважды", "moves.rs", "order(self.as_slice().is_sorted_by(|a, b| key(a) < key(b)))\n    }\n}\n\nimpl Rule for SnapshotHead", "order(self.as_slice().is_sorted_by(|a, b| key(a) <= key(b)))\n    }\n}\n\nimpl Rule for SnapshotHead"),
    ("копии: порядок только по комитету", "moves.rs", "(write(&s.committee), s.index)", "(write(&s.committee), 0)"),
    ("копии: порядок без длины метки", "moves.rs", "(write(&s.committee), s.index)", "(write(&s.committee)[1..].to_vec(), s.index)"),
    ("копии без порядка", "moves.rs", "Valid<List<CopySigned, 2, 16>>", "List<CopySigned, 2, 16>"),
    ("снимок сверен: подписи без порядка", "moves.rs", 'Valid<List<Signed, 1, 100>>,\n    }\n    MovingEntry', 'List<Signed, 1, 100>,\n    }\n    MovingEntry'),
    ("готовность: подписи без порядка", "moves.rs", 'Valid<List<Signed, 1, 100>>,\n    }\n    CopiesEntry', 'List<Signed, 1, 100>,\n    }\n    CopiesEntry'),
    ("назначение 89", "moves.rs", "0x89 Checked", "0x88 Checked"),
    ("назначение 8a", "moves.rs", "0x8a Moving", "0x8b Moving"),
    ("назначение 8b", "moves.rs", "0x8b Copy", "0x8c Copy"),
    ("ctx 89 и 8a переставлены", "proof.rs", "Checked = 0x89,\n    /// Готовность к переносу.\n    Moving = 0x8a", "Checked = 0x8a,\n    /// Готовность к переносу.\n    Moving = 0x89"),
    ("ctx 8b", "proof.rs", "Copy = 0x8b", "Copy = 0x8c"),
    ("эпоха подписи копии", "moves.rs", "home(header, &signed.committee, signed.epoch)", "home(header, &signed.committee, header.place.epoch)"),
    ("комитет подписи копии", "moves.rs", "home(header, &signed.committee, signed.epoch)", "home(header, &header.place.committee, signed.epoch)"),
    ("genesis_id не из места", "moves.rs", "genesis_id: place.genesis_id,", "genesis_id: header.parent,"),
    ("chain_id — метка комитета", "moves.rs", "chain_id: place.chain_id.clone(),", "chain_id: place.committee.clone(),"),
    ("блок и снимок в сообщении переставлены", "moves.rs", "            block: self.block,\n            snapshot: self.snapshot,", "            block: self.snapshot,\n            snapshot: self.block,"),
    ("h и план в сообщении 89 переставлены", "moves.rs", "            plan: self.number,\n            height: self.height,\n            snapshot: self.snapshot,", "            plan: self.height,\n            height: self.number,\n            snapshot: self.snapshot,"),
    # снимок
    ("число частей не сверено", "moves.rs", "1 Head(Box<Valid<SnapshotHead>>)", "1 Head(Box<SnapshotHead>)"),
    ("частей на одну больше", "moves.rs", "self.bytes.get().div_ceil(PART as u64)", "(self.bytes.get() / PART as u64 + 1)"),
    ("часть на байт больше", "moves.rs", "(1..=PART).contains(&length)", "(1..=PART + 1).contains(&length)"),
    ("часть ровно в предел отклонена", "moves.rs", "(1..=PART).contains(&length)", "(1..PART).contains(&length)"),
    ("пустая часть принята", "moves.rs", "(1..=PART).contains(&length)", "(0..=PART).contains(&length)"),
    ("размер части", "moves.rs", "pub const PART: usize = 983_040;", "pub const PART: usize = 983_041;"),
    ("длину части не сверяют до данных", "moves.rs", "        Self::holds(length)?;\n        Ok(Self(input.take(length)?.to_vec()))", "        let data = input.take(length)?.to_vec();\n        Self::holds(length)?;\n        Ok(Self(data))"),
    ("элемент 32: пустой диапазон", "moves.rs", "link(key.start < value.end)", "link(key.start <= value.end)"),
    ("элемент 32 не сверен", "moves.rs", "            Self::Range(key, value) => link(key.start < value.end),\n", ""),
    ("элемент корня без кода значения", "moves.rs", "Self::Root(key, value) => link(value.fits(key)),", "Self::Root(..) => Ok(()),"),
    ("записи операции с повтором", "moves.rs", "order(self.as_slice().is_sorted_by(|a, b| key(a) < key(b)))\n    }\n}\n\n/// Запись роли", "order(self.as_slice().is_sorted_by(|a, b| key(a) <= key(b)))\n    }\n}\n\n/// Запись роли"),
    ("записи операции без порядка", "moves.rs", "Valid<List<OperationRecord, 1, 8>>", "List<OperationRecord, 1, 8>"),
    ("записи операции: только seq", "moves.rs", "(write(&r.record.record.owner), r.record.record.seq)", "r.record.record.seq"),
    ("записи операции: только владелец", "moves.rs", "(write(&r.record.record.owner), r.record.record.seq)", "write(&r.record.record.owner)"),
    ("вид записи операции не сверен", "moves.rs", "record: Valid<OfOperation>", "record: OfOperation"),
    ("вид записи запроса не сверен", "moves.rs", "record: Valid<OfRequest>", "record: OfRequest"),
    ("вид служебной записи не сверен", "moves.rs", "record: Valid<OfService>", "record: OfService"),
    ("привязка запроса кодом 2", "moves.rs", '1 Bound(OperationKey) "привязка",\n        2 Record(', '2 Bound(OperationKey) "привязка",\n        1 Record('),
]


def kinds():
    """Из каждого списка разрешённых видов убран один вид, потом добавлен чужой."""
    for name, body in re.findall(r"\n    (Of\w+): ([^;]+);", TEXT) + re.findall(r"\n    (MoveProof): ([^;]+);", (SOURCE / "net.rs").read_text(encoding="utf8")):
        file = "net.rs" if name == "MoveProof" else "moves.rs"
        old = f"    {name}: {body};"
        words = [w.strip() for w in body.split("|")]
        for word in words:
            yield f"{name}: нет {word}", file, old, f"    {name}: {' | '.join(w for w in words if w != word)};"
        for word in ("Height", "Close", "Link", "Bind", "Handover"):
            if word not in words:
                yield f"{name}: лишний {word}", file, old, f"    {name}: {' | '.join(words + [word])};"


def records():
    """Поля каждой записи: имя записи, её текст, строки полей."""
    for body in re.findall(r"^record! \{\n(.*?)^\}", TEXT, re.S | re.M):
        for text, name in re.findall(r"(^    (\w+) \{\n.*?^    \})", body, re.S | re.M):
            yield name, text, re.findall(r'^        "[^\n]*,\n', text, re.M)


def fields():
    """Соседние поля одного типа переставлены: запись той же длины, другой смысл."""
    for name, text, lines in records():
        for a, b in zip(lines, lines[1:]):
            if a.split(": ", 1)[1] == b.split(": ", 1)[1]:
                yield f"{name}: {a.split()[0]} и {b.split()[0]} переставлены", "moves.rs", text, text.replace(a + b, b + a)


# Поле записи и то же поле подписанных байтов — один тип: по одному их менять не даёт сборка.
TIED = [
    ("Positive", "Number", [("CheckedMessage", "план"), ("CheckedEntry", "номер")]),
    ("Positive", "Number", [("CheckedMessage", "h"), ("CheckedEntry", "h")]),
    ("Positive", "Number", [("MovingMessage", "план"), ("MovingEntry", "номер")]),
    ("Positive", "Number", [("MovingMessage", "h"), ("MovingEntry", "h")]),
    ("Positive", "Number", [("CopyMessage", "план"), ("CopiesEntry", "номер")]),
    ("Positive", "Number", [("HotKey", "вес"), ("HotKey", "занято")]),
]
# Эпоха — тот же тип, что в ядре и в тестах: другой тип не собирается нигде.
FIXED = {("Home", "epoch"), ("CheckedEntry", "epoch"), ("MovingEntry", "epoch"), ("CopySigned", "epoch")}


def tied():
    """Связанные поля ослаблены вместе."""
    for old, new, places in TIED:
        text = TEXT
        for record, field in places:
            start = text.index(f"    {record} {{\n")
            at = text.index(f'"{field}" ', start)
            line = text[at:text.index("\n", at)]
            assert line.endswith(f": {old},"), (record, field, line)
            text = text[:at] + line.replace(f": {old},", f": {new},") + text[at + len(line):]
        yield " и ".join(f"{a}.{b}" for a, b in places) + f" теперь {new}", "moves.rs", TEXT, text


def numbers():
    """«Больше 0» ослаблено до «не меньше 0» и наоборот, в каждом поле, кроме связанных."""
    together = {place for _, _, places in TIED for place in places} | FIXED
    for name, text, lines in records():
        for line in lines:
            if (name, line.split('"')[1]) in together:
                continue
            for old, new in ((": Positive,", ": Number,"), (": Number,", ": Positive,")):
                if line.endswith(old + "\n"):
                    yield f"{name}: {line.split()[0]} теперь {new[2:-1]}", "moves.rs", text, text.replace(line, line.replace(old, new))


def limits():
    """Каждый предел списка и числа сдвинут на один в обе стороны, во всём файле сразу."""
    for item, low, high in sorted(set(re.findall(r"List<(\w+), ([\d_]+), ([\d_]+)>", TEXT))):
        if item == "Signed":                                       # тип общий с ядром, его края держат образцы ядра
            continue
        bottom, top = int(low), int(high)
        for a, b in ((bottom - 1, top), (bottom + 1, top), (bottom, top - 1), (bottom, top + 1)):
            if a >= 0:
                yield f"{item}: {a}–{b}", "moves.rs", TEXT, TEXT.replace(f"List<{item}, {low}, {high}>", f"List<{item}, {a}, {b}>")
    for size, low, high in sorted(set(re.findall(r"Num<(\d), ([\d_]+), ([\d_]+)>", TEXT))):
        bottom, top = int(low), int(high)
        for a, b in ((bottom - 1, top), (bottom + 1, top), (bottom, top - 1), (bottom, top + 1)):
            if a >= 0:
                yield f"число {low}–{high}: {a}–{b}", "moves.rs", TEXT, TEXT.replace(f"Num<{size}, {low}, {high}>", f"Num<{size}, {a}, {b}>")


def codes():
    """Коды записей, входов и методов: соседние переставлены, класс и ответ метода изменены."""
    record = (SOURCE / "record.rs").read_text(encoding="utf8")
    for a in range(20, 30):
        yield f"виды записи {a} и {a + 1} переставлены", "record.rs", record, re.sub(rf"^        ({a}|{a + 1}) (?=[A-Z]\w+\((?:Box<)?(?:Valid<)?moves::)", lambda m: f"        {2 * a + 1 - int(m[1])} ", record, flags=re.M)
    block = (SOURCE / "block.rs").read_text(encoding="utf8")
    for a in (17, 18):
        yield f"входы {a} и {a + 1} переставлены", "block.rs", block, re.sub(rf"^        ({a}|{a + 1}) (?=\w+\(Box<\w+Entry>)", lambda m: f"        {2 * a + 1 - int(m[1])} ", block, flags=re.M)
    net = (SOURCE / "net.rs").read_text(encoding="utf8")
    for code, tail, kind, reply in re.findall(r"^    (19|20|21|80|81|90|91|92|93) (.*?), (K\d), (\w+);$", net, re.M):
        old = f"    {code} {tail}, {kind}, {reply};"
        yield f"метод {code}: класс", "net.rs", old, f"    {code} {tail}, {'K2' if kind != 'K2' else 'K3'}, {reply};"
        yield f"метод {code}: ответ", "net.rs", old, f"    {code} {tail}, {kind}, {'May' if reply != 'May' else 'Must'};"
        yield f"метод {code}: код", "net.rs", old, f"    {int(code) + 100} {tail}, {kind}, {reply};"
    for name in ("Checked", "Moving", "Copies"):
        yield f"вход {name} с чужим кодом", "block.rs", block, re.sub(rf"^        (\d+) {name}\(Box<", lambda m: f"        {int(m[1]) + 10} {name}(Box<", block, flags=re.M)


M += [*kinds(), *fields(), *numbers(), *tied(), *limits(), *codes()]

if __name__ == "__main__":
    run(M)
