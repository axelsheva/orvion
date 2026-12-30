"""Сколько времени высоты уходит на записи: журналы голосов, сырые времена прогонов node.

python3 budget.py  — по всем out/node-*-times.txt: сумма трёх групп до голоса и сумма всех четырёх групп высоты.
Высоты с полным блоком считают и отдельно: малых больше, и они спрятали бы долгие.
"""
import pathlib, re

OUT = pathlib.Path(__file__).resolve().parent.parent / "out"


def late(values):
    return sorted(values)[-(-len(values) * 99 // 100) - 1]


print("прогон, H, машина: высот; три группы до голоса: p99, p99 с полным блоком, наибольшее, дольше 300 мс; вся высота: p99, наибольшее, дольше 1000 мс")
for file in sorted(OUT.glob("node-*-times.txt")):
    label, every, machine = re.fullmatch(r"node-(.+)-(\d+)-(\d+)-times\.txt", file.name).groups()
    three, full, whole = [], [], []
    for journal in file.read_text().split("== ")[1:]:
        times = [int(line.split()[0]) / 1000 for line in journal.splitlines()[1:]]
        if len(times) != 4 * 300 * int(every):
            continue  # журнал комитета: одна группа на высоту
        for height in range(0, len(times) // 4):
            groups = times[4 * height:4 * height + 4]
            three.append(sum(groups[:3]))
            whole.append(sum(groups))
            if height % int(every) == 0:
                full.append(three[-1])
    print(f"{label}, {every}, {machine}: {len(three)}; {late(three):.0f}, {late(full):.0f}, {max(three):.0f}, {sum(value > 300 for value in three)} ({sum(value > 300 for value in three) / len(three):.2%}); {late(whole):.0f}, {max(whole):.0f}, {sum(value > 1000 for value in whole)}")
