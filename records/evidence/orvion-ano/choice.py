"""Опыт orvion-ano: помогает ли случайная задержка заготовки. Вне зачёта orvion-x09.18.

python3 choice.py run КРУГ…   — на машинах 1 и 4 сразу: 14 журналов, H = 1, 300 высот, по прогону каждой программы в круге
python3 choice.py judge       — ответ по правилу R-5, оно записано до первого прогона

STAND и PROGRAMS — список машин и папка программ, как в orvion-x09.18/run.py. OLD и NEW — папки двух программ: linux/journal.bin и mac/journal.
STAND_CODE — папка orvion-x09.18, если она не рядом.
Правило: худший p99 пути до голоса (группы 1–3, худший узел) из всех кругов.
  Машина 1: новая не больше 222 мс и меньше нынешней. Машина 4: новая не больше нынешней плюс 10 % и не больше 300 мс.
  У нынешней на машине 1 не больше 222 — рывок не проявился, опыт не решает: ещё три круга, один раз.
"""
import concurrent.futures, os, pathlib, re, subprocess, sys

HERE = pathlib.Path(__file__).resolve().parent
OUT = HERE / "choice"
CODE = pathlib.Path(os.environ.get("STAND_CODE", HERE.parent / "orvion-x09.18"))
sys.path[:0] = [str(CODE), str(CODE / "cause")]
import budget


def run(rounds):
    import run as stand
    OUT.mkdir(exist_ok=True)
    stand.put()
    for at in map(int, rounds):
        for name in ("old", "new") if at % 2 else ("new", "old"):  # порядок в круге меняют: диск машины 1 замедляется со временем
            def one(n):
                if (OUT / f"{at}-{name}-{n}.txt").exists():
                    sys.exit(f"круг {at}, {name}, машина {n}: прогон уже есть, его не заменяют")
                stand.on(n, f"rm -rf {stand.STAND}/out")
                program = pathlib.Path(os.environ[name.upper()]) / ("linux/journal.bin" if n < 4 else "mac/journal")
                subprocess.run(["scp", "-q", str(program), f"{stand.M[n]['ssh']}:{stand.STAND}/"], check=True)
                text = stand.on(n, f"{'caffeinate -ims ' if n > 3 else ''}python3 {stand.STAND}/disk.py node 1", check=False)
                times = stand.on(n, f"cd {stand.STAND}/out && for f in node-*.txt; do echo \"== $f\"; cat $f; done")
                (OUT / f"{at}-{name}-{n}.txt").write_text(text)
                (OUT / f"{at}-{name}-{n}-times.txt").write_text(times)
                print(f"круг {at}, {name}, машина {n}:", budget.judge(budget.journals(times), 1)[0], flush=True)
            with concurrent.futures.ThreadPoolExecutor(2) as pool:
                list(pool.map(one, (1, 4)))
            stand.clean()


def path(found):
    """p99 пути до голоса у худшего узла."""
    return max(budget.late([sum(found[votes][4 * at:4 * at + 3]) for at in range(300)]) for votes, _ in budget.NODES)


def judge():
    worst, rounds, programs = {}, {}, {}
    for file in sorted(OUT.glob("*-times.txt")):
        at, name, n = re.fullmatch(r"(\d+)-(old|new)-(\d)-times\.txt", file.name).groups()
        found = budget.journals(file.read_text())
        if budget.judge(found, 1)[0] == "журналы неполны":
            sys.exit(f"{file.name}: журналы неполны, прогон не в счёт")
        value = path(found)
        print(f"круг {at}, {name}, машина {n}: {value:.0f} мс")
        worst[name, n] = max(worst.get((name, n), 0), value)
        rounds.setdefault((name, n), set()).add(at)
        programs.setdefault((name, n), set()).add(re.search(r"SHA-256 journal (\w+)", file.with_name(file.name.replace("-times", "")).read_text())[1])
    count = len(rounds.get(("old", "1"), ()))
    if len(rounds) != 4 or any(one != rounds["old", "1"] for one in rounds.values()) or count not in (3, 6):
        sys.exit(f"круги разные или их не три и не шесть: {rounds}")
    if any(len(one) != 1 for one in programs.values()) or any(programs["old", n] == programs["new", n] for n in "14"):
        sys.exit(f"программы в кругах не те: {programs}")
    print("худшие:", {f"{name}, машина {n}": round(value) for (name, n), value in worst.items()})
    if worst["old", "1"] <= 222:
        print("рывок у нынешней программы не проявился:", "ещё три круга" if count == 3 else "опыт не решает, вопрос владельцу")
        return 2
    good = worst["new", "1"] <= 222 and worst["new", "1"] < worst["old", "1"] and worst["new", "4"] <= min(300, worst["old", "4"] * 1.1)
    print("способ", "годен" if good else "НЕ ГОДЕН")
    return not good


if __name__ == "__main__":
    if sys.argv[1:2] == ["run"] and len(sys.argv) > 2:
        sys.exit(run(sys.argv[2:]))
    sys.exit(judge() if sys.argv[1:] == ["judge"] else __doc__)
