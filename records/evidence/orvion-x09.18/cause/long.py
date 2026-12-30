"""Обход у машины 1: 30 минут, три потока сразу к машинам 2, 4 и 5 с сегментом 900 байт, по одной минуте.
Затем то же одну минуту с обычным сегментом. Запуск из папки стенда: STAND=… python3 cause/long.py"""
import concurrent.futures, json, pathlib, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parents[1]))
import run

run.servers()
rows = []
for minute in range(1, 32):
    segment = 900 if minute <= 30 else 0
    one = lambda b: json.loads(run.on(1, f"MSS={segment} python3 {run.STAND}/link.py probe {run.M[b]['ip']} {run.SERVE} 100 55"))
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        found = list(pool.map(one, (2, 4, 5)))
    rows.append((minute, segment, [each["mbit"] for each in found], [run.middle(each["rtt_ms"]) for each in found]))
    print(f"минута {minute}, сегмент {segment or 'обычный'}: к машинам 2, 4, 5 — {rows[-1][2]} Мбит/с, вместе {sum(rows[-1][2]):.1f}; обмен {rows[-1][3]} мс", flush=True)
mine = [row for row in rows if row[1]]
print(f"30 минут с сегментом 900: вместе от {min(sum(row[2]) for row in mine):.1f} до {max(sum(row[2]) for row in mine):.1f} Мбит/с, худший поток {min(min(row[2]) for row in mine):.1f}")
