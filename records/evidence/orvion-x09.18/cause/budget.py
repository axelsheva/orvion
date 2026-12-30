"""Правило диска стенда P1: успевает ли узел записать высоту. Сырые времена прогонов node, каждый узел отдельно.

python3 budget.py [метка]  — по out/node-<метка>-*-times.txt, без метки по всем. Код 0 — все прогоны прошли.
Узел — журнал голосов и журнал его комитета. Группы голосов: 1 — с телом, 2 и 3 — малые, 4 — с телом, вместе с ней пишет журнал комитета.
Прошёл, если у каждого из пяти узлов машины:
  путь до голоса, группы 1–3, — p99 всех высот и отдельно высот с полным блоком не больше 300 мс;
  переход — решение высоты h (дольшее из группы 4 и группы своего комитета) плюс группы 2 и 3 высоты h + 1 — всегда не больше 1 000 мс;
  вся высота вместе с группой комитета — всегда не больше 1 000 мс, и любая группа любого журнала комитета тоже.
Рядом, без суда: группы 2–4 — буквальное прочтение ADR 0003 «три группы занимают 0,3 с».
"""
import pathlib, re, sys

OUT = pathlib.Path(__file__).resolve().parent.parent / "out"
# Порядок файлов в прогоне задаёт JOURNALS в disk.py: журнал голосов, журнал своего комитета.
NODES = [(1, 2), (4, 5), (7, 8), (10, 11), (13, 14)]


def late(values):
    return sorted(values)[-(-len(values) * 99 // 100) - 1]


def journals(text):
    return {int(name): [int(line.split()[0]) / 1000 for line in rows.splitlines()] for name, rows in re.findall(r"== node-(\d+)\.txt\n((?:[^=].*\n)*)", text)}


def judge(found, every, full=300):
    """Числа худшего узла и ответ. Неполный или пропавший журнал — «не прошёл»."""
    heights = full * every
    roles = {at: heights * (4 if at in {votes for votes, _ in NODES} else 1) for at in range(1, 15)}
    if {at: len(rows) for at, rows in found.items()} != roles:
        return "журналы неполны", False
    rows, over = [], []
    for votes, committee in NODES:
        groups = [found[votes][4 * at:4 * at + 4] for at in range(heights)]
        done = [max(one[3], own) for one, own in zip(groups, found[committee])]
        first = [sum(one[:3]) for one in groups]
        step = [was + sum(one[1:3]) for was, one in zip(done, groups[1:])]
        whole = [before + last for before, last in zip(first, done)]
        rows.append((late(first), late(first[::every]), late(step), max(step), max(whole), late([sum(one[1:]) for one in groups])))
        over += [at for at, value in enumerate(first) if value > 300]
    path, big, step99, step, whole, literal = (max(column) for column in zip(*rows))
    slow = max(max(found[at]) for at, count in roles.items() if count == heights)
    good = path <= 300 and big <= 300 and max(step, whole, slow) <= 1000
    return (f"до голоса p99 {path:.0f}, с полным блоком {big:.0f}; переход p99 {step99:.0f}, наибольший {step:.0f}; наибольшая высота {whole:.0f}, группа комитета {slow:.0f}; "
            f"дольше 300 мс до голоса {len(over)} из {5 * heights} высот, в {len(set(over))} секундах; группы 2–4 p99 {literal:.0f}, буквально {'не больше' if literal <= 300 else 'БОЛЬШЕ'} 300"), good


def main(label="*"):
    every_good = True
    for file in sorted(OUT.glob(f"node-{label}-*-times.txt")):
        name, every, machine = re.fullmatch(r"node-(.+)-(\d+)-(\d+)-times\.txt", file.name).groups()
        text, good = judge(journals(file.read_text()), int(every))
        every_good &= good
        print(f"{name}, H = {every}, машина {machine}: {text} — {'прошёл' if good else 'НЕ ПРОШЁЛ'}")
    return not every_good


if __name__ == "__main__":
    # Самопроверка: ровный прогон проходит, а каждая поломка по одной — нет.
    even = lambda: {at: [50.0] * (1200 if at in (1, 4, 7, 10, 13) else 300) for at in range(1, 15)}
    assert judge(even(), 1)[1]
    for at, rows in ((4, {n: 200.0 for n in range(0, 1200, 4)}), (13, {7: 450.0, 9: 300.0, 10: 300.0}), (10, {4: 700.0, 7: 400.0}), (3, {5: 1001.0})):
        broken = even()
        for n, value in rows.items():
            broken[at][n] = value
        assert judge(broken, 1)[1] == (at == 4), at
    broken = even()
    broken[4] = [101.0 if n % 4 < 3 else 50.0 for n in range(1200)]
    assert not judge(broken, 1)[1]
    broken = even()
    broken[14].pop()
    assert not judge(broken, 1)[1]
    sys.exit(main(*sys.argv[1:]))
