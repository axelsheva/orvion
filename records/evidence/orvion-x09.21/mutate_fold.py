"""Опыт проверяющего: одна испорченная строка свёртки в reader.py; ловят ли её опубликованные состояния и журналы.
Код 0 — не ловят. python3 mutate_fold.py <папка копии>"""
import subprocess, sys, tempfile
root, mut = sys.argv[1], tempfile.mkdtemp() + "/reader.py"
src = open(root + "/records/evidence/orvion-x09.79/reader.py", encoding="utf-8").read()
M = [("кворум: при равных r последний", 'v["r"] > q[0]["r"]', 'v["r"] >= q[0]["r"]'),
 ("тела с повторами", "if i not in bodies: bodies.append(i)", "bodies.append(i)"),
 ("нет H+1 при принятом блоке", "h + 1 if any(", "h if any("),
 ("высота без первой", "for x, k, *_ in s.high) else h, s.first)", "for x, k, *_ in s.high) else h, 0)"),
 ("раунд без сертификата", 'if certs: rounds.append(certs[-1][0]["r"])', "pass"),
 ("раунд без подписи", 'if sm: rounds.append(sm["сообщение"][1]["r"])', "pass"),
 ("блокировка с чужой высоты", 'if s.sig and s.sig[0]["сообщение"][1]["h"] == height else None', "if s.sig else None"),
 ("первый сертификат", '"сертификат раунда": certs[-1][1]', '"сертификат раунда": certs[0][1]'),
 ("входы только 32–36", "32 <= k <= 37", "32 <= k <= 36"),
 ("повтор остановки добавлен", "if all(x != i for x, _ in s.stops): s.stops", "if True: s.stops"),
 ("первая из последней сводки", 's.prevfirst = v["первая"]\n        elif', 's.prevfirst = s.first = v["первая"]\n        elif')]
for n, old, new in M:
    if src.count(old) != 1: print("НЕТ СТРОКИ", n, src.count(old)); continue
    open(mut, "w", encoding="utf-8").write(src.replace(old, new))
    r = subprocess.run([sys.executable, mut, root + "/docs/d2/format-votes-samples.json"], capture_output=True, text=True)
    print(n, "| код", r.returncode, "|", (r.stdout + r.stderr).strip().splitlines()[-1][:150])
