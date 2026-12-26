#!/usr/bin/env python3
"""Сверка оценок PRIV. check.py [--write]: строит список строк, читает пороги ОП1 из A19, считает вердикты
по estimates.json и сверяет с ними четыре таблицы, вердикты «Итога» и слагаемые пути в docs/d2/privacy-estimates.md.
С --write сам записывает четыре таблицы. Числа в остальном тексте не читает. Код 1 — есть расхождение."""
import json, math, re, sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
DOC = ROOT / "docs/d2/privacy-estimates.md"
CANDIDATES = ("K1", "K2", "K3", "K4")
MIB, KIB = 1 << 20, 1 << 10
WORST = ("Превышает", "Нет данных", "Не определено", "В пределах")
errors = []


def fail(text):
    errors.append(text)


def limits():
    """Пороги из таблицы «Профиль ОП1» в A19."""
    text = (ROOT / "docs/d4/a19-verification.md").read_text(encoding="utf-8")
    table = text.split("**Профиль ОП1.**", 1)[1].split("\n\n", 2)[1]
    cells = {}
    for line in table.splitlines()[2:]:
        step, _, limit = (cell.strip() for cell in line.strip("|").split("|"))
        cells[step] = re.sub(r"(?<=\d) (?=\d)", "", limit)

    def number(step, pattern, unit):
        found = re.search(pattern, cells[step])
        if not found:
            sys.exit(f"порог не найден: {step}")
        return int(found.group(1)) * unit

    peak = r"пик до (\d+) МиБ"
    send = "Отправить"
    return {
        "create-time": number("Создать доказательство", r"p95 до (\d+) мс", 1),
        "create-mem": number("Создать доказательство", peak, MIB),
        "verify-h-time": number("Проверить на H", r"p95 до (\d+) мс", 1),
        "verify-h-mem": number("Проверить на H", peak, MIB),
        "verify-v-time": number("Проверить на V", r"p95 до (\d+) мс", 1),
        "verify-v-mem": number("Проверить на V", peak, MIB),
        "send-total": number(send, r"До (\d+) байт всего", 1),
        "send-message": number(send, r"сообщение до (\d+) КиБ", KIB),
        "send-proof": number(send, r"доказательство до (\d+) КиБ", KIB),
        "net": number("Передать по сети на один успешный ID", r"До (\d+) байт", 1),
        "path": number("Весь путь", r"p95 до (\d+) мс", 1),
        "restore-time": number("Восстановить кошелёк", r"До (\d+) минут", 60_000),
        "restore-mem": number("Восстановить кошелёк", peak, MIB),
    }


# величина: подпись, единица, среды
STEPS = (
    ("create-time", "Создание, время", "мс", ("H Linux", "H Windows")),
    ("create-mem", "Создание, пик памяти", "байт", ("H Linux", "H Windows")),
    ("verify-h-time", "Проверка на H, время", "мс", ("H Linux", "H Windows")),
    ("verify-h-mem", "Проверка на H, пик памяти", "байт", ("H Linux", "H Windows")),
    ("verify-v-time", "Проверка на V, время", "мс", ("V x86-64", "V ARM64")),
    ("verify-v-mem", "Проверка на V, пик памяти", "байт", ("V x86-64", "V ARM64")),
    ("send-proof", "Доказательство", "байт", ("H и C",)),
    ("send-message", "Сообщение", "байт", ("H и C",)),
    ("send-total", "Вся подача", "байт", ("H и C",)),
    ("net", "Сеть на один успешный ID", "байт", ("Т4",)),
    ("path", "Весь путь C → V → C", "мс", ("C Linux", "C macOS")),
    ("restore-time", "Восстановление, время", "мс",
     ("C Linux, 1 000", "C Linux, 100 000", "C macOS, 1 000", "C macOS, 100 000")),
    ("restore-mem", "Восстановление, пик памяти", "байт",
     ("C Linux, 1 000", "C Linux, 100 000", "C macOS, 1 000", "C macOS, 100 000")),
    # Ниже порога в ОП1 нет: строк требует ведомость A12.4, в общий вердикт они не входят.
    ("create-c-time", "Создание на C, время", "мс", ("C Linux", "C macOS")),
    ("create-cpu", "Создание, время процессора", "мс", ("H и C",)),
    ("verify-cpu", "Проверка, время процессора", "мс", ("H и V",)),
    ("verify-bad", "Проверка испорченного, время", "мс", ("H и V",)),
    ("encode", "Кодирование и шифрование двух выходов", "мс", ("H и C",)),
    ("scan-output", "Поиск: проба одного чужого выхода", "мс", ("C",)),
    ("restore-bytes", "Восстановление, загрузка", "байт", ("1 000", "100 000")),
    ("restore-index", "Восстановление через приватный индекс, загрузка", "байт", ("1 000 и 100 000",)),
)
EXPECTED = [(step, env) for step, _, _, envs in STEPS for env in envs]
KINDS = {"замер", "предел в коде", "формула"}


def bound(cell, where, up):
    """Граница: число, род, источник. Формула обязана давать то же число."""
    if cell is None:
        return None
    if set(cell) - {"value", "kind", "source", "formula"} or cell["kind"] not in KINDS:
        fail(f"{where}: род границы или лишнее поле")
    if not re.search(r"\]\(\S+\)", cell["source"]):
        fail(f"{where}: нет ссылки на источник")
    if cell["kind"] == "формула" and "formula" not in cell:
        fail(f"{where}: формула не показана")
    if "formula" in cell:
        text = cell["formula"].replace("×", "*").replace(" ", "")
        if not re.fullmatch(r"[\d+\-*/().]+", text):
            fail(f"{where}: формула не читается")
        else:
            exact = eval(text)  # только цифры и знаки, проверено строкой выше
            if (math.ceil(exact) if up else math.floor(exact)) != cell["value"]:
                fail(f"{where}: формула даёт {exact}, записано {cell['value']}")
    if cell["value"] <= 0:
        fail(f"{where}: ноль вместо оценки")
    return cell["value"]


def verdict(low, high, limit):
    if limit is None:
        return "Порога нет"
    if low is not None and low > limit:
        return "Превышает"
    if high is not None and high <= limit:
        return "В пределах"
    return "Нет данных" if low is None or high is None else "Не определено"


def show(value):
    return "нет данных" if value is None else f"{value:,}".replace(",", " ")


def main():
    data = json.loads((HERE / "estimates.json").read_text(encoding="utf-8"))
    limit = limits()
    series = data["series"]
    done = series["ids"] - series["rejected"] - series["unknown"]
    sent = series["ids"] + series["resent"] + series["unknown"]
    factor = {"created": (series["ids"], done), "sent": (sent, done), "one": (1, 1)}
    if (done, sent) != (series["success"], series["sent"]):
        fail("серия: успешных или отправок другое число")

    doc = DOC.read_text(encoding="utf-8")
    known = set(re.findall(r"^\| (О\d+) \|(?:[^|\n]+\|){4}$", doc, re.M))  # опыт, что неизвестно, роль, срок
    totals, sending = {}, {}
    for name in CANDIDATES:
        rows = {(row["step"], row["env"]): row for row in data["rows"] if row["candidate"] == name}
        if list(rows) != EXPECTED:
            missing = [key for key in EXPECTED if key not in rows]
            fail(f"{name}: строк {len(rows)}, ожидалось {len(EXPECTED)}, нет {missing}")
            continue
        lines = ["| Строка | Среда | Порог | Нижняя | Верхняя | Серия, на успех | Вердикт | Основание | Опыт |",
                 "|---|---|---:|---:|---:|---:|---|---|---|"]
        verdicts = []
        for step, label, unit, envs in STEPS:
            for env in envs:
                row, where = rows[step, env], f"{name} · {step} · {env}"
                low = bound(row["low"], where + " · нижняя", False)
                high = bound(row["high"], where + " · верхняя", True)
                if low is not None and high is not None and low > high:
                    fail(f"{where}: нижняя граница больше верхней")
                up, down = factor[row["series"]]
                over = [None if low is None else low * up // down, None if high is None else -(-high * up // down)]
                # Порог сети включает повторы, поэтому её вердикт ставят по серии.
                answer = verdict(*(over if step == "net" else (low, high)), limit.get(step))
                if answer != "Порога нет":
                    verdicts.append(answer)
                open_row = answer in ("Нет данных", "Не определено") or (answer == "Порога нет" and None in (low, high))
                if open_row and (not row["tests"] or not set(row["tests"]) <= known):
                    fail(f"{where}: не назван опыт с ролью и сроком")
                if not row["note"].strip():
                    fail(f"{where}: пустое основание")
                sources = [cell["source"] + (f": {cell['formula']}" if "formula" in cell else "") + f" ({cell['kind']})"
                           for cell in (row["low"], row["high"]) if cell]
                if len(sources) == 2 and sources[0] == sources[1]:
                    sources.pop()
                basis = " ".join([row["note"]] + [f"{side}: {text}." for side, text in
                                  zip(("Нижняя", "Верхняя") if row["low"] else ("Верхняя",), sources)])
                if len(sources) == 1 and row["low"] and row["high"]:
                    basis = f"{row['note']} Обе границы: {sources[0]}."
                one = "—" if row["series"] == "one" or over == [None, None] else " – ".join(map(show, over))
                top = "нет" if step not in limit else show(limit[step])
                lines.append(f"| {label}, {unit} | {env} | {top} | {show(low)} | {show(high)} | {one} | "
                             f"{'**' + answer + '**' if answer == 'Превышает' else answer} | {basis} | {', '.join(row['tests']) or '—'} |")
        totals[name] = min(verdicts, key=WORST.index)
        whole = rows["send-total", "H и C"]
        sending[name] = (whole["low"]["value"] * 8 // 10_000, -(-whole["high"]["value"] * 8 // 10_000))  # линия C, 10 Мбит/с
        lines.append("")
        lines.append(f"Общий вердикт {name}: **{totals[name].lower()}**. По порогам: " +
                     ", ".join(f"{word.lower()} — {verdicts.count(word)}" for word in WORST) + ".\n")
        begin, end = f"<!-- {name}: таблицу пишет check.py -->\n", f"<!-- {name}: конец -->"
        if doc.count(begin) != 1 or doc.count(end) != 1:
            fail(f"{name}: в документе нет места для таблицы")
            continue
        head, rest = doc.split(begin)
        old, tail = rest.split(end)
        if "--write" in sys.argv:
            doc = head + begin + "\n".join(lines) + end + tail
        elif old != "\n".join(lines):
            fail(f"{name}: таблица документа не равна данным")
    for name, word in totals.items():
        if not re.search(rf"^\| {name} \w+ \| \*\*{word.lower()}\*\* \|", doc, re.M):
            fail(f"{name}: вердикт в «Итоге» не равен данным")
    if len(sending) == len(CANDIDATES):
        for line in ("| Отправка с C, 10 Мбит/с | " + " | ".join(f"{show(a)} – {show(b)}" for a, b in sending.values()) + " |",
                     "| **Сумма известного** | " + " | ".join(f"от {show(a)}" for a, _ in sending.values()) + " |"):
            if doc.count(line + "\n") != 1:
                fail(f"слагаемые пути не равны данным, ожидалось: {line}")
    if "--write" in sys.argv:
        DOC.write_text(doc, encoding="utf-8")
    for text in errors:
        print("РАСХОЖДЕНИЕ", text)
    print(f"кандидатов {len(totals)}, строк {len(data['rows'])}, ожидалось {len(CANDIDATES) * len(EXPECTED)}, расхождений {len(errors)}")
    print("вердикты:", ", ".join(f"{name} — {word.lower()}" for name, word in totals.items()))
    return 1 if errors else 0


sys.exit(main())
