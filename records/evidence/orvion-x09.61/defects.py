"""AC-5 orvion-x09.61: намеренные ошибки в crates/epoch. Каждую обязан поймать тест.

Запуск из корня копии: python3 records/evidence/orvion-x09.61/defects.py. Файл lib.rs возвращает
как было. Код 0 — все пойманы.
"""

import pathlib
import re
import subprocess
import sys

SOURCE = pathlib.Path("crates/epoch/src/lib.rs")
ALL = "queue.iter().enumerate().filter(|(at, q)| matches!(q.candidate.mode, Mode::Strict(_)) && !seats.contains(at)).map(|(_, q)| q.weight).sum::<u64>()"
DEFECTS = [
    ("< вместо ≤", [("most * 5 <= total", "most * 5 < total")]),
    ("предел по ключу", [
        ("entry(queue[at].operator)", "entry(queue[at].candidate.key.as_slice())"),
        ("by[queue[at].operator]", "by[queue[at].candidate.key.as_slice()]"),
    ]),
    ("предел по всей сети", [("seats.iter().find_map(|s| over(&queue, s))", "over(&queue, &seats.concat())")]),
    ("W с ожидающими", [("let total: u64 = by.values().sum();", f"let total: u64 = by.values().sum::<u64>() + {ALL};")]),
    ("округление до надбавки", [
        ("stake * (1000 + u128::from(candidate.bonus)) / (1000 * divisor)",
         "(stake / divisor) * (1000 + u128::from(candidate.bonus)) / 1000"),
    ]),
    ("Strict как Preferred", [("(chosen(name), Refusal::Waits)", "(chosen(name).or_else(any), Refusal::Waits)")]),
    ("Auto по числу мест", [("(load[c], seats[c].len())", "seats[c].len()")]),
    ("порядок входа вместо хеша", [
        ("queue.sort_by(|a, b| (a.ticket, &a.candidate.key).cmp(&(b.ticket, &b.candidate.key)));", ""),
    ]),
]

original = SOURCE.read_text(encoding="utf-8")
missed = 0
try:
    for name, changes in DEFECTS:
        text = original
        for old, new in changes:
            assert text.count(old) == 1, f"{name}: в коде нет строки «{old}»"
            text = text.replace(old, new)
        SOURCE.write_text(text, encoding="utf-8")
        run = subprocess.run(["cargo", "test", "--offline", "-p", "epoch", "--lib"], capture_output=True, text=True, timeout=900)
        failed = re.findall(r"^test tests::(\S+) \.\.\. FAILED$", run.stdout, re.M)
        # Ошибка сборки тестом не поймана.
        caught = run.returncode != 0 and bool(failed)
        missed += not caught
        print(f"{name}: {'поймана' if caught else 'НЕ ПОЙМАНА'}, код {run.returncode}: {', '.join(sorted(failed)) or '-'}")
finally:
    SOURCE.write_text(original, encoding="utf-8")
print(f"ошибок {len(DEFECTS)}, не поймано {missed}")
sys.exit(bool(missed))
