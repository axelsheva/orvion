"""Намеренные ошибки проверки снимка: каждую обязаны поймать тесты snapshot пакета format.

Запуск из корня копии дерева: python3 -B records/evidence/orvion-x09.89/mutations.py. Программа правит файлы копии и возвращает их.
Сравнения, связки, условия и признаки программа перебирает сама, порядок шагов и пропущенные сверки записаны по одной.
"""
import os, pathlib, re, subprocess

ROOT = pathlib.Path(__file__).resolve().parents[3]
SOURCE = ROOT / "crates/format/src"
CHECK = (SOURCE / "snapshot.rs").read_text(encoding="utf8")
PROOF = (SOURCE / "proof.rs").read_text(encoding="utf8")
TREE = PROOF[PROOF.index("/// Пара дерева состояния"):PROOF.index("/// Первый неверный шаг проверки доказательства")]
MOVES = (SOURCE / "moves.rs").read_text(encoding="utf8")
RUN = ["cargo", "test", "-q", "-j", "2", "-p", "format", "--locked", "--offline", "--lib", "--", "snapshot"]

SWAPS = {" < ": " <= ", " <= ": " < ", " > ": " >= ", " == ": " != ", " != ": " == ", " && ": " || ", " || ": " && ", " |= ": " = "}


def lines_of(text):
    """Строки кода: место начала и сама строка. Комментарии и `use` не трогают."""
    at = 0
    for line in text.splitlines(keepends=True):
        if not line.lstrip().startswith(("//", "use ", "#[")):
            yield at, line
        at += len(line)


def changed(text, at, old, new):
    assert text[at:at + len(old)] == old
    return text[:at] + new + text[at + len(old):]


def generated(file, whole, part):
    """Ошибки по частям текста `part` файла `whole`."""
    base = whole.index(part)
    number = lambda at: whole[:at].count("\n") + 1
    for at, line in lines_of(part):
        for old, new in SWAPS.items():
            for found in re.finditer(re.escape(old), line):
                spot = base + at + found.start()
                yield f"{file}:{number(spot)} «{old.strip()}» теперь «{new.strip()}»", file, changed(whole, spot, old, new)
        text = line.strip()
        start = base + at + len(line) - len(line.lstrip())
        if m := re.fullmatch(r"if (?!let )(.+) \{", text):
            yield f"{file}:{number(start)} условие всегда ложно: {m[1]}", file, changed(whole, start, text, f"if false && ({m[1]}) {{")
        if text.startswith(("&& ", "|| ")):
            end = ";\n" if text.endswith(";") else ""                     # последнее слагаемое выражения оставляет `;`
            yield f"{file}:{number(start)} нет слагаемого {text}", file, changed(whole, base + at, line, end)
        for flag in ("bound = true;", "decided = true;", "self.burned = true;", "self.foreign = true;", "self.seen.count += 1;", "self.count += 1;",
                     "prepared |=", "sent |=", "received |=", "self.broken |=", "self.broken ="):
            if text.startswith(flag) and text.endswith(";"):
                yield f"{file}:{number(start)} нет строки {text}", file, changed(whole, base + at, line, "")


def one(name, file, old, new):
    whole = {"snapshot.rs": CHECK, "proof.rs": PROOF, "moves.rs": MOVES}[file]
    assert whole.count(old) == 1, (name, whole.count(old))
    return name, file, whole.replace(old, new)


HAND = [
    # шаг 1
    one("область не сверена", "snapshot.rs", "(Area::Range(wanted), Scope::Range(range)) => wanted == range,", "(Area::Range(_), Scope::Range(_)) => true,"),
    one("другая область принята", "snapshot.rs", "_ => false,\n        };\n        let holds", "_ => true,\n        };\n        let holds"),
    # шаги 2 и 3
    one("номер части в хеше — всегда 0", "snapshot.rs", "part_hash(self.parts as u32, data)", "part_hash(0, data)"),
    one("длину части не сверяют", "snapshot.rs", "data.len() as u64 != left.min(PART as u64)\n            || ", ""),
    one("отказ части окончателен", "snapshot.rs", "        {\n            return Err(Fault::Part);\n        }\n        self.buffer", "        {\n            self.fault = Some(Fault::Part);\n            return Err(Fault::Part);\n        }\n        self.buffer"),
    one("отказ элементов не окончателен", "snapshot.rs", ".inspect_err(|&fault| self.fault = Some(fault))", ""),
    one("буфер не освобождают", "snapshot.rs", "        self.buffer.drain(..self.start);\n        self.start = 0;\n", ""),
    one("элементы читают после всех частей", "snapshot.rs", "self.elements()\n            .inspect_err", "if self.parts < self.head.parts.as_slice().len() {\n            return Ok(());\n        }\n        self.elements()\n            .inspect_err"),
    one("порядок ключей не сверяют", "snapshot.rs", "return Err(Fault::Element(Refusal::Order));", ""),
    one("порядок ключей сверяют после значения", "snapshot.rs",
        "            if !self.previous.is_empty() && key <= &self.previous[..] {\n                return Err(Fault::Element(Refusal::Order));\n            }\n"
        "            let mut input = Input::new(rest);\n            let element = match Valid::<Element>::get(&mut input) {\n                Err(Refusal::Cut) => break,\n                other => other.map_err(Fault::Element)?,\n            };\n",
        "            let mut tail = Input::new(rest);\n            let element = match Valid::<Element>::get(&mut tail) {\n                Err(Refusal::Cut) => break,\n                other => other.map_err(Fault::Element)?,\n            };\n"
        "            if !self.previous.is_empty() && key <= &self.previous[..] {\n                return Err(Fault::Element(Refusal::Order));\n            }\n            let input = tail;\n"),
    one("обрыв внутри ключа — отказ", "snapshot.rs", "            match Element::pass_key(&mut input) {\n                Err(Refusal::Cut) => break,\n", "            match Element::pass_key(&mut input) {\n"),
    one("обрыв внутри значения — отказ", "snapshot.rs", "            let element = match Valid::<Element>::get(&mut input) {\n                Err(Refusal::Cut) => break,\n", "            let element = match Valid::<Element>::get(&mut input) {\n"),
    one("ключ без кода элемента", "snapshot.rs", "let key = &rest[..rest.len() - input.rest().len()];", "let key = &rest[1..rest.len() - input.rest().len()];"),
    one("ключ элемента 32–35 читают как ключ корня", "moves.rs", "                match input.first() {\n                    $(Some($code) => {\n                        input.take(1)?;\n                        <$key>::get(input).map(drop)\n                    })*\n                    _ => Key::get(input).map(drop),\n                }\n            }", "                Key::get(input).map(drop)\n            }"),
    one("незаконченный элемент не замечен", "snapshot.rs", "return Err(Fault::Element(Refusal::Cut));", ""),
    one("число элементов не сверено", "snapshot.rs", "return Err(Fault::Element(Refusal::Link));", ""),
    one("число элементов раньше частей", "snapshot.rs", "        if self.parts < self.head.parts.as_slice().len() {\n            return Err(Fault::Part);\n        }\n        if self.start",
        "        if self.seen.count != self.head.elements.get() {\n            return Err(Fault::Element(Refusal::Link));\n        }\n        if self.parts < self.head.parts.as_slice().len() {\n            return Err(Fault::Part);\n        }\n        if self.start"),
    # шаг 4
    one("шаг 4 после шага 5", "snapshot.rs", "return Err(Fault::Link);\n        }\n        let Seen", "}\n        let linked = self.seen.linked(&self.area);\n        let Seen"),
    one("op_id записи не сверен", "snapshot.rs", "self.broken |= op_id != x\n                        || ", "let _ = op_id;\n                    self.broken |= "),
    one("получатель не сверен", "snapshot.rs", "|| recipient.is_some_and(|right| right != value.recipient)\n", "|| recipient.is_some_and(|_| false)\n"),
    one("получатель сверен только у BIND", "snapshot.rs", "(&binding.op_id, Some(binding.intent.recipient), Some(f.side))\n                        }\n                        Content::Refuse", "(&binding.op_id, None, Some(f.side))\n                        }\n                        Content::Refuse"),
    one("позиция записи получателя — из X", "snapshot.rs", "position(value.recipient)", "x.position.clone()"),
    one("APPLY получателя стоит по X", "snapshot.rs", "(&f.op_id, None, Some(f.side))", "(&f.op_id, None, None)"),
    one("позиция запроса не сверена", "snapshot.rs", "self.broken |= !self.holds(&edge(&request.request_id.position));", ""),
    one("запрос записи не сверен", "snapshot.rs", "self.broken |= inner != request;", "let _ = inner;"),
    one("seq служебной не сверен", "snapshot.rs", "self.broken |= value.record.record.seq != key.seq;", "let _ = (key, value);"),
    one("позиции ключей 1 и 3 не сверены", "snapshot.rs", "&& self.pairs.iter().all(|pair| self.holds(&pair.0))", ""),
    one("конец R не сверен", "snapshot.rs", "&& only.end == range.end ", ""),
    one("начало R не сверено", "snapshot.rs", "only.start == range.start && ", ""),
    one("«сжигание» в R не требуют", "snapshot.rs", "&& self.burned ", ""),
    one("реестр и служебные в R приняты", "snapshot.rs", "&& !self.foreign", ""),
    one("второй элемент 32 принят", "snapshot.rs", "let [only] = &self.spans[..] else {", "let [only, ..] = &self.spans[..] else {"),
    one("конец диапазона входит в него", "snapshot.rs", ".is_some_and(|span| *at < span.reach)", ".is_some_and(|span| *at <= span.reach)"),
    one("достаточно последнего диапазона", "snapshot.rs", "map_or(value.end, |span| span.reach.max(value.end))", "map_or(value.end, |_| value.end)"),
    one("получатель не сверен у BIND", "snapshot.rs", "(&binding.op_id, Some(binding.intent.recipient), None)", "(&binding.op_id, None, None)"),
    one("получатель не сверен у REFUSE", "snapshot.rs", "Content::Refuse(f) => {\n                            let binding = &f.binding;\n                            (&binding.op_id, Some(binding.intent.recipient), Some(f.side))", "Content::Refuse(f) => {\n                            let binding = &f.binding;\n                            (&binding.op_id, None, Some(f.side))"),
    one("op_id не сверен у BIND", "snapshot.rs", "(&binding.op_id, Some(binding.intent.recipient), None)", "(x, Some(binding.intent.recipient), None)"),
    one("op_id не сверен у EVIDENCE", "snapshot.rs", "Content::Evidence(f) => (&f.op_id, None, None),", "Content::Evidence(_) => (x, None, None),"),
    one("op_id не сверен у RESULT", "snapshot.rs", "decided = true;\n                            (&f.op_id, None, None)", "decided = true;\n                            (x, None, None)"),
    one("в ключе запроса сверен только request_id", "snapshot.rs", "self.broken |= inner != request;", "self.broken |= inner.request_id != request.request_id;"),
    one("лишняя сверка epoch головы", "snapshot.rs", "\n            && place.height == wanted.height;", "\n            && place.height == wanted.height\n            && place.epoch.get() == 0;"),
    # открытые X
    one("открыта только без RESULT", "snapshot.rs", "bound && !(decided && sent)", "bound && !decided"),
    one("открыта только без APPLY отправителя", "snapshot.rs", "bound && !(decided && sent)", "bound && !sent"),
    one("REFUSE получателя открывает X", "snapshot.rs", "Content::Refuse(f) => {\n", "Content::Refuse(f) => {\n                            prepared |= f.side == Side::Recipient;\n"),
    one("открытые X по убыванию", "snapshot.rs", "self.open.push(x.clone());", "self.open.insert(0, x.clone());"),
    # шаг 5
    one("корни головы не сверяют", "snapshot.rs", "if roots != self.head.roots || !header {", "if !header {"),
    one("корень заголовка не сверяют", "snapshot.rs", "Area::Committee { root } => committee_root(&roots) == *root,", "Area::Committee { .. } => true,"),
    one("строки без ключей пропущены", "snapshot.rs", "pairs.sort_unstable_by_key(|pair| pair.0);\n", "pairs.sort_unstable_by_key(|pair| pair.0);\n        let spans: Vec<Span> = spans.into_iter().filter(|span| pairs.iter().any(|p| p.0 >= span.start && p.0 < span.end)).collect();\n"),
    one("служебное дерево без пар", "snapshot.rs", "service: state_root(service),", "service: state_root(Vec::new()),"),
    # дерево и хеши
    one("лист вместо узла", "proof.rs", "pair(0x13, &subtree(left, depth + 1), &subtree(right, depth + 1))", "pair(0x12, &subtree(left, depth + 1), &subtree(right, depth + 1))"),
    one("ветви переставлены", "proof.rs", "pair(0x13, &subtree(left, depth + 1), &subtree(right, depth + 1))", "pair(0x13, &subtree(right, depth + 1), &subtree(left, depth + 1))"),
    one("биты пути от младшего", "proof.rs", "leaves.partition_point(|leaf| !bit(&leaf.path, depth))", "leaves.partition_point(|leaf| !bit(&leaf.path, 7 - depth % 8 + depth / 8 * 8))"),
    one("путь — хеш значения", "proof.rs", "path: hash(0x10, &write(key)),", "path: hash(0x11, &write(key)),"),
    one("хеш части без номера", "proof.rs", "hash_of(0x24, &[&number.to_be_bytes(), data])", "hash_of(0x24, &[data])"),
    one("номер части от младшего байта", "proof.rs", "&number.to_be_bytes()", "&number.to_le_bytes()"),
]


def run(errors):
    count = {}
    for name, file, text in errors:
        path = SOURCE / file
        was = path.read_text(encoding="utf8")
        assert was != text, name
        path.write_text(text, encoding="utf8")
        try:
            done = subprocess.run(RUN, cwd=ROOT, capture_output=True, text=True, timeout=900, env={**os.environ, "AWS_LC_SYS_USE_SYSTEM": "0"})
            out = done.stdout + done.stderr
            failed = sorted(set(re.findall(r"^    (\w*samples::\w+)$", out, re.M)))
            answer = "поймана" if done.returncode and failed else "не собралась" if done.returncode and "could not compile" in out else "ПРОПУЩЕНА"
        except subprocess.TimeoutExpired:
            answer, failed = "поймана", ["не кончилась за 900 с"]
        finally:
            path.write_text(was, encoding="utf8")
        count[answer] = count.get(answer, 0) + 1
        print(answer, name, failed[:2], flush=True)
    print("ошибок", sum(count.values()), ", ".join(f"{k} {v}" for k, v in sorted(count.items())))


if __name__ == "__main__":
    run([*generated("snapshot.rs", CHECK, CHECK), *generated("proof.rs", PROOF, TREE), *HAND])
