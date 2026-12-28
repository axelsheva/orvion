"""Сводка серий И1–И3: python3 summary.py. Читает series-1 и series-2, печатает таблицы отчёта."""
import datetime as dt, lzma, os, re

here = os.path.dirname(os.path.abspath(__file__))


def read(path):
    path = os.path.join(here, path)
    if os.path.exists(path + '.xz'):
        return lzma.open(path + '.xz', 'rt').read().splitlines()
    return open(path).read().splitlines()


def utc(text):
    return dt.datetime.strptime(text, '%Y-%m-%dT%H:%M:%SZ')


def windows(series, profile):
    """Окна профиля: строки «имя=число», отметки, минутные средние и время начала и конца."""
    out = []
    for line in read(f'{series}/{profile}.txt'):
        if line.startswith('series window='):
            out.append(dict(marks={}, minutes=[], text={}))
        elif m := re.match(r'mark cycles=(\d+) sha256=(\w+)$', line):
            out[-1]['marks'][int(m[1])] = m[2]
        elif m := re.match(r'minute=\d+ samples=(\d+) memory_mib=([\d.]+)$', line):
            out[-1]['minutes'].append((int(m[1]), float(m[2])))
        elif out and not line.startswith(('common', 'exit=0 Серия')):
            out[-1]['text'].setdefault(re.split('[ =]', line)[0], line)
    times = [l.split(' ', 2) for l in read(f'{series}/times.txt')]
    warm = [utc(t) for t, p, rest in (x for x in times if len(x) == 3) if p == profile and rest.startswith('warmup')]
    ends = [utc(t) for t, p, rest in (x for x in times if len(x) == 3) if p == profile and rest.startswith('torn')]
    for i, w in enumerate(out):
        w['from'], w['to'] = warm[i], ends[i] if i < len(ends) else None
    return out


def load(series, a, b):
    rows = [l.split() for l in read(f'{series}/load.txt')]
    x = [float(r[1]) for r in rows if a <= utc(r[0]) <= b]
    return sum(x) / len(x), max(x)


def stolen(series, a, b):
    """Доля времени процессора машины, которую забрал хост: восьмое число строки cpu."""
    rows = [l.split() for l in read(f'{series}/cpu.txt')]
    x = [[int(n) for n in r[2:10]] for r in rows if a <= utc(r[0]) <= b]
    d = [q - p for p, q in zip(x[0], x[-1])]
    return 100 * d[7] / sum(d)


for series, profile in (('series-1', 'I1'), ('series-1', 'I2'), ('series-2', 'I3')):
    ws = windows(series, profile)
    print(f'== {profile}')
    for i, w in enumerate(ws, 1):
        t, m = w['text'], [v for _, v in w['minutes']]
        end = w['to'] or w['from'] + dt.timedelta(minutes=len(m))
        mean, top = load(series, w['from'], end)
        print(f"{i} | {w['from']:%d.%m %H:%M:%S} | {'закончено' if w['to'] else 'ПРЕРВАНО'} | минут {len(m)}, неполных {sum(n != 60 for n, _ in w['minutes'])}"
              f" | память {min(m)}–{max(m)}, рост {sum(m[-5:]) / 5 - sum(m[:5]) / 5:.2f} | фон {mean:.1f}, до {top:.1f} | отнято {stolen(series, w['from'], end):.2f} %")
        for key in ('warmup', 'cycles', 'verdicts', 'torn', 'events_per_second', 'steps', 'ticks', 'queue_events',
                    'cpu_ms_per_1000_steps', 'memory_peak_mib', 'journal_bytes_per_x', 'stable', 'exit'):
            print('   ', t.get(key, f'{key}: нет'))
    common = set(ws[0]['marks']).intersection(*(w['marks'] for w in ws[1:]))
    last = max(common)
    differ = sum(len({w['marks'][k] for w in ws}) > 1 for k in common)
    print(f"общих отметок {len(common)}, расхождений {differ}, последняя {last} {ws[0]['marks'][last]}")
