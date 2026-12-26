#!/usr/bin/env python3
"""Порчи для check.py: копия нужных файлов, одна правка, ожидаемый код 1. Последняя строка — копия без правки, код 0."""
import json, shutil, subprocess, sys, tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
A19, DOC, DATA = "docs/d4/a19-verification.md", "docs/d2/privacy-estimates.md", "records/evidence/orvion-kls.44/estimates.json"
CHECK = "records/evidence/orvion-kls.44/check.py"


def text(path, old, new):
    def change(root):
        body = (root / path).read_text(encoding="utf-8")
        assert old in body, old
        (root / path).write_text(body.replace(old, new, 1), encoding="utf-8")
    return change


def row(change_row, name="K4", step="send-proof"):
    def change(root):
        data = json.loads((root / DATA).read_text(encoding="utf-8"))
        rows = data["rows"]
        change_row(rows, next(r for r in rows if r["candidate"] == name and r["step"] == step))
        (root / DATA).write_text(json.dumps(data, ensure_ascii=False), encoding="utf-8")
    return change


CASES = (
    ("порог доказательства в A19: 192 → 160 КиБ", text(A19, "доказательство до 192 КиБ", "доказательство до 160 КиБ")),
    ("порог сети в A19: 8 388 608 → 838 860 800", text(A19, "До 8 388 608 байт |", "До 838 860 800 байт |")),
    ("граница в данных: 171 281 → 171 280", row(lambda rows, r: r["low"].update(value=171280))),
    ("число не равно своей формуле", row(lambda rows, r: r["low"].update(value=1416519), step="restore-time")),
    ("нижняя больше верхней", row(lambda rows, r: r["low"].update(value=171849))),
    ("ноль вместо оценки", row(lambda rows, r: r["low"].update(value=0))),
    ("граница без источника", row(lambda rows, r: r["low"].update(source="авторы"))),
    ("строка удалена", row(lambda rows, r: rows.remove(r))),
    ("пустое основание", row(lambda rows, r: r.update(note=" "))),
    ("«нет данных» без опыта", row(lambda rows, r: r.update(tests=[]), step="create-time")),
    ("опыт без срока в документе", text(DOC, "| Исследователь с независимым специалистом | До P2 |", "| Исследователь с независимым специалистом |")),
    ("вердикт в документе: превышает → в пределах", text(DOC, "**Превышает**", "В пределах")),
    ("клетка документа: 432 916 → 432 917", text(DOC, "| 432 916 |", "| 432 917 |")),
    ("вердикт K4 в «Итоге»: превышает → нет данных", text(DOC, "| K4 Hegemon | **превышает** |", "| K4 Hegemon | **нет данных** |")),
    ("слагаемое пути K4: 141 → 140", text(DOC, "| 141 – 143 |", "| 140 – 143 |")),
    ("без порчи", lambda root: None),
)
bad = 0
for name, change in CASES:
    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)
        for path in (A19, DOC, DATA, CHECK):
            (root / path).parent.mkdir(parents=True, exist_ok=True)
            shutil.copy(ROOT / path, root / path)
        change(root)
        run = subprocess.run([sys.executable, str(root / CHECK)], capture_output=True, text=True)
        want = int(name != "без порчи")
        bad += run.returncode != want
        first = next((line for line in run.stdout.splitlines() if line.startswith("РАСХОЖДЕНИЕ")), "расхождений нет")
        print(f"{'верно' if run.returncode == want else 'НЕ ПОЙМАНО'} | {name} | код {run.returncode} | {first or run.stderr[-200:]}")
print(f"порч {len(CASES) - 1}, не поймано {bad}")
sys.exit(bool(bad))
