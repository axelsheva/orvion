"""Диск стенда P1: столько журналов сразу, сколько даёт размещение. Рядом лежит программа journal из orvion-cbb.

python3 disk.py place        — 14 журналов по таблице размещения: каждый пишет группу с паузой 300 мс
python3 disk.py roles        — то же по ролям: журналы голосов — 300 мс, журналы комитета — 1 000 мс
python3 disk.py node H       — нагрузка работающего узла: высота каждую секунду, полный блок раз в H секунд, 300 полных
Порог ADR 0003 — для каждого журнала: 99 из 100 групп и каждая новая часть быстрее 100 мс.
"""
import hashlib, os, pathlib, shutil, subprocess, sys, time

HERE = pathlib.Path(__file__).resolve().parent
# Пять узлов на машине. Узел шарда: голоса, свой комитет, реестр. Узел реестра: голоса и реестр.
JOURNALS = [f"{node}-{kind}" for node in ("шард1", "шард2", "шард3", "шард4") for kind in ("голоса", "комитет", "реестр")] + ["реестр-голоса", "реестр-комитет"]
GROUPS = 500


def main(part):
    work, out = HERE / "work", HERE / "out"
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir()
    out.mkdir(exist_ok=True)
    program = HERE / "journal"
    binary = HERE / "journal.bin" if (HERE / "journal.bin").exists() else program  # в Linux рядом свой загрузчик и glibc
    print("начало:", time.strftime("%FT%TZ", time.gmtime()), "| SHA-256 journal", hashlib.sha256(binary.read_bytes()).hexdigest()[:16])
    print("нагрузка до:", *(f"{value:.1f}" for value in os.getloadavg()))
    running = []
    for at, name in enumerate(JOURNALS):
        slow = part == "roles" and not name.endswith("голоса")
        period, count = (1000, GROUPS * 3 // 10) if slow else (300, GROUPS)
        output = open(out / f"{part}-{at + 1:02}.txt", "w")
        running.append((name, count, output, subprocess.Popen([program, "measure", work / str(at), str(count)], stdout=output,
                                                              env={**os.environ, "QUIET": "1", "PERIOD": str(period)})))
        time.sleep(0.3 / len(JOURNALS))  # узлы не начинают высоту в один миг
    good, middles, most, longest = True, [], 0, 0
    for name, count, output, process in running:
        code = process.wait()
        rows = [line.split() for line in pathlib.Path(output.name).read_text().splitlines()]
        times = sorted(int(value) / 1000 for value, _ in rows)
        parts = sorted(int(value) / 1000 for value, kind in rows if kind == "part")
        late = times[-(-len(times) * 99 // 100) - 1]
        right = code == 0 and len(times) == count and late < 100 and parts[-1] < 100
        good &= right
        middles.append(times[len(times) // 2 - 1])
        most, longest = max(most, late), max(longest, parts[-1])
        print(f"{name}: групп {len(times)}, p50 {middles[-1]:.1f}, p99 {late:.1f}, наибольшее {times[-1]:.1f}; новых частей {len(parts)}, до {parts[-1]:.1f} мс", "" if right else "— ПОРОГ НЕ ВЫДЕРЖАН")
    print("нагрузка после:", *(f"{value:.1f}" for value in os.getloadavg()))
    print(f"журналов {len(running)}: p50 {sorted(middles)[len(middles) // 2]:.1f}, худший p99 {most:.1f}, худшая новая часть {longest:.1f} мс —", "прошёл" if good else "не прошёл")
    print("конец:", time.strftime("%FT%TZ", time.gmtime()))
    shutil.rmtree(work)
    return not good


def late(times):
    return times[-(-len(times) * 99 // 100) - 1]


def judge(name, code, rows, heights):
    """Порог для одного журнала. Полные группы судят и отдельно: малых больше, и они спрятали бы долгие полные."""
    every = sorted(time for time, _, _ in rows)
    big = sorted(time for time, kind, _ in rows if kind != "small")
    parts = sorted(time for time, kind, _ in rows if kind == "part")
    turns = 4 if name.endswith("голоса") else 1
    slow = sum(end >= (at // turns + 1) * 1000 for at, (_, _, end) in enumerate(rows))
    good = code == 0 and len(rows) == heights * turns and late(every) < 100 and late(big) < 100 and parts[-1] < 100 and not slow
    print(f"{name}: групп {len(every)}, p50 {every[len(every) // 2]:.1f}, p99 {late(every):.1f}; полных {len(big)}, p50 {big[len(big) // 2]:.1f}, p99 {late(big):.1f}, наибольшее {big[-1]:.1f};"
          f" новых частей {len(parts)}, до {parts[-1]:.1f} мс; высот не успело {slow}", "" if good else "— ПОРОГ НЕ ВЫДЕРЖАН")
    return good, big[len(big) // 2], late(big), parts


def node(every, full=300):
    work, out, heights = HERE / "work", HERE / "out", every * full
    shutil.rmtree(work, ignore_errors=True)
    work.mkdir()
    out.mkdir(exist_ok=True)
    binary = HERE / "journal.bin" if (HERE / "journal.bin").exists() else HERE / "journal"
    print("начало:", time.strftime("%FT%TZ", time.gmtime()), "| SHA-256 journal", hashlib.sha256(binary.read_bytes()).hexdigest()[:16], "| полный блок раз в", every, "с, высот", heights)
    print("нагрузка до:", *(f"{value:.1f}" for value in os.getloadavg()))
    start, running = int(time.time() * 1000) + 3000, []
    spread = int(os.environ.get("SPREAD", 0))  # 0 — все журналы начинают высоту в один миг, иначе по очереди в пределах SPREAD мс
    for at, name in enumerate(JOURNALS):
        output = open(out / f"node-{at + 1:02}.txt", "w")
        role = "votes" if name.endswith("голоса") else "committee"
        running.append((name, output, subprocess.Popen([HERE / "journal", "node", work / str(at), role, str(heights), str(every), str(start + at * spread // len(JOURNALS))], stdout=output, env={**os.environ, "QUIET": "1"})))
    found = []
    for name, output, process in running:
        code = process.wait()
        rows = [(int(took) / 1000, kind, int(end)) for took, kind, end in map(str.split, pathlib.Path(output.name).read_text().splitlines())]
        found.append(judge(name, code, rows, heights))
    print("нагрузка после:", *(f"{value:.1f}" for value in os.getloadavg()))
    good, parts = all(one[0] for one in found), [value for one in found for value in one[3]]
    print(f"журналов {len(found)}, полный блок раз в {every} с: p50 полных {sorted(one[1] for one in found)[len(found) // 2]:.1f}, худший p99 полных {max(one[2] for one in found):.1f},",
          f"новых частей {len(parts)}, дольше 100 мс {sum(value >= 100 for value in parts)}, худшая {max(parts):.1f} мс —", "прошёл" if good else "не прошёл")
    print("конец:", time.strftime("%FT%TZ", time.gmtime()))
    shutil.rmtree(work)
    return not good


if __name__ == "__main__":
    if sys.argv[1:2] == ["node"] and len(sys.argv) == 3:
        sys.exit(node(int(sys.argv[2])))
    if sys.argv[1:] not in (["place"], ["roles"]):
        sys.exit(__doc__)
    sys.exit(main(sys.argv[1]))
