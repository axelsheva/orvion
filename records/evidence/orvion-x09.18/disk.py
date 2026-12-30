"""Диск стенда P1: столько журналов сразу, сколько даёт размещение. Рядом лежит программа journal из orvion-cbb.

python3 disk.py place        — 14 журналов по таблице размещения: каждый пишет группу с паузой 300 мс
python3 disk.py roles        — то же по ролям: журналы голосов — 300 мс, журналы комитета — 1 000 мс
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


if __name__ == "__main__":
    if sys.argv[1:] not in (["place"], ["roles"]):
        sys.exit(__doc__)
    sys.exit(main(sys.argv[1]))
