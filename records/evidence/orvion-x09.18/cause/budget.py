"""Сколько времени высоты уходит на записи: сырые времена прогонов node, каждый узел отдельно.

python3 budget.py [метка]  — по out/node-<метка>-*-times.txt, без метки по всем.
Узел — журнал голосов и журнал его комитета. Группы голосов: 1 — с телом, 2 и 3 — малые, 4 — с телом, вместе с ней пишет журнал комитета.
Печатает худший из пяти узлов машины. Группы 1–3 и 2–4 — два прочтения бюджета ADR 0003 «три группы занимают 0,3 с».
"""
import pathlib, re, sys

OUT = pathlib.Path(__file__).resolve().parent.parent / "out"
# Порядок файлов в прогоне задаёт JOURNALS в disk.py: журнал голосов, журнал своего комитета.
NODES = [(1, 2), (4, 5), (7, 8), (10, 11), (13, 14)]


def late(values):
    return sorted(values)[-(-len(values) * 99 // 100) - 1]


def journals(text):
    return {int(name): [int(line.split()[0]) / 1000 for line in rows.splitlines()] for name, rows in re.findall(r"== node-(\d+)\.txt\n((?:[^=].*\n)*)", text)}


def main(label="*"):
    print("прогон, H, машина: худший узел, p99: группы 1–3; они же с полным блоком; группы 2–4; высота с комитетом. Наибольшие: группы 1–3; высота; группа комитета. Высот дольше 300 мс, в скольких секундах")
    for file in sorted(OUT.glob(f"node-{label}-*-times.txt")):
        name, every, machine = re.fullmatch(r"node-(.+)-(\d+)-(\d+)-times\.txt", file.name).groups()
        found, heights = journals(file.read_text()), 300 * int(every)
        assert len(found) == 14 and all(len(rows) in (heights, 4 * heights) for rows in found.values()), file
        rows, over = [], []
        for votes, committee in NODES:
            groups = [found[votes][4 * at:4 * at + 4] for at in range(heights)]
            first, second = [sum(one[:3]) for one in groups], [sum(one[1:]) for one in groups]
            whole = [sum(one[:3]) + max(one[3], own) for one, own in zip(groups, found[committee])]
            rows.append((late(first), late(first[::int(every)]), late(second), late(whole), max(first), max(whole)))
            over += [at for at, value in enumerate(first) if value > 300]
        worst = [max(column) for column in zip(*rows)]
        slow = max(max(rows) for rows in found.values() if len(rows) == heights)
        print(f"{name}, {every}, {machine}: {worst[0]:.0f}; {worst[1]:.0f}; {worst[2]:.0f}; {worst[3]:.0f}. {worst[4]:.0f}; {worst[5]:.0f}; {slow:.0f}. {len(over)} из {5 * heights}, {len(set(over))}")


main(*sys.argv[1:])
