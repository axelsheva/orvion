"""Разбор compare.sh: python3 analyze.py <папка ab>. Смена части — от конца прежней группы до конца группы с переименованием."""
import pathlib, sys

folder = pathlib.Path(sys.argv[1])


def ms(value):
    return f"{value / 1000:.1f}"


for kind in "ab":
    all_parts, groups, after, inside, spares, slow = [], [], [], 0, [], []
    for turn in "123":
        rows = [line.split() for line in (folder / f"{kind}{turn}-groups.txt").read_text().splitlines()]
        times = [(int(t), k) for t, k in rows]
        assert len(times) == 1000, (kind, turn, len(times))
        all_parts += [t for t, k in times if k == "part"]
        groups += [t for t, k in times if k == "group"]
        after += [times[i + 1][0] for i, (_, k) in enumerate(times[:-1]) if k == "part"]
        calls = [line.split() for line in (folder / f"{kind}{turn}-calls.txt").read_text().splitlines()]
        calls = [(int(a), int(d), thread, call, name) for a, d, thread, call, name in calls]
        spare = [c for c in calls if c[2] == "spare"]
        spares += [c[1] for c in spare if c[3] == "fullfsync"]
        main = [c for c in calls if c[2] == "main"]
        for i, c in enumerate(main):
            if c[3] != "rename":
                continue
            # rename, каталог, часть, её фиксация, граница A и фиксация, граница B и фиксация
            own = main[i:i + 8]
            begin, end = own[0][0], own[-1][0] + own[-1][1]
            beside = [s for s in spare if s[0] < end and s[0] + s[1] > begin]
            inside += bool(beside)
            slow.append((end - begin, f"{kind}{turn}", " ".join(f"{x[3]}:{ms(x[1])}" for x in own),
                         "заготовка рядом: " + (" ".join(f"{s[3]}:{ms(s[1])}" for s in beside) or "нет")))
    rank = lambda values, share: ms(sorted(values)[int(len(values) * share) - 1])
    print(f"{kind}: смен части {len(all_parts)}, p50 {rank(all_parts, .5)}, p95 {rank(all_parts, .95)}, наибольшее {ms(max(all_parts))}, дольше 100 мс {sum(t >= 100_000 for t in all_parts)}, рядом с заготовкой {inside}")
    print(f"   группа сразу после смены: p50 {rank(after, .5)}, p95 {rank(after, .95)}, наибольшее {ms(max(after))}")
    print(f"   остальные группы: {len(groups)}, p50 {rank(groups, .5)}, p99 {rank(groups, .99)}, наибольшее {ms(max(groups))}, дольше 100 мс {sum(t >= 100_000 for t in groups)}")
    print(f"   фиксация заготовки: {len(spares)}, p50 {rank(spares, .5)}, наибольшее {ms(max(spares))}")
    for row in sorted(slow, reverse=True)[:4]:
        print("   ", ms(row[0]), *row[1:])
