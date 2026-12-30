"""R-7: пакет time на этой машине. Программа package — сборка package.rs с crates/time.

package.py live <программа>                — опрос настоящих источников, код 0 при ответе Ok
package.py replay <программа> <файл замера> — ответы замера через подставной chronyd: время то же до 1 мс
Сборка: rustc --edition 2024 --crate-type lib --crate-name time crates/time/src/lib.rs -o libtime.rlib
        rustc --edition 2024 package.rs --extern time=libtime.rlib -o package
"""
import json, os, pathlib, re, subprocess, sys, tempfile
from measure import SOURCES, client, zero


def ask(program, chronyd):
    done = subprocess.run([program, chronyd, *SOURCES], capture_output=True, text=True)
    return done.returncode, (done.stdout + done.stderr).strip()


def live(program):
    for attempt in range(5):
        code, text = ask(program, client())
        print(f"настоящие источники, попытка {attempt + 1}: код {code}, {text}")
        if code == 0:
            return 0
    return 1


def replay(program, name):
    rows = [row for row in map(json.loads, open(name)) if "source" in row and zero(row) is not None]
    signs, wrong, pairs = set(), 0, 0
    for k, attempt in sorted({(row["k"], row["attempt"]) for row in rows}):
        pair = {row["source"]: row["stderr"] for row in rows if (row["k"], row["attempt"]) == (k, attempt)}
        if len(pair) < 2:
            continue
        with tempfile.TemporaryDirectory() as folder:
            fake = pathlib.Path(folder, "chronyd")
            for n, source in enumerate(SOURCES):
                pathlib.Path(folder, str(n)).write_text(pair[source])
            fake.write_text(f"""#!/bin/sh
case "$*" in *"server {SOURCES[0]} "*) cat {folder}/0 >&2 ;; *"server {SOURCES[1]} "*) cat {folder}/1 >&2 ;; *) exit 1 ;; esac
""")
            fake.chmod(0o755)
            code, text = ask(program, str(fake))
        fixes = [float(re.search(r"wrong by (\S+)", pair[source])[1]) * 1000 for source in SOURCES]
        signs |= {fix < 0 for fix in fixes}
        expected = sum(fixes) / 2
        # Пакет отбрасывает доли миллисекунды у времени, программа — у системных часов.
        good = code == 0 and abs(int(text.split()[0]) - expected) <= 1
        wrong += not good
        pairs += 1
        print(f"{'совпало' if good else 'РАСХОЖДЕНИЕ'}: точка {k}, поправки {fixes[0]:+.3f} и {fixes[1]:+.3f} мс, середина {expected:+.3f}, пакет: {text}")
    print(f"пар {pairs}, расхождений {wrong}, знаки поправок: {'оба' if len(signs) == 2 else 'один'}")
    return int(bool(wrong) or not pairs)


if __name__ == "__main__":
    program = os.path.abspath(sys.argv[2])
    sys.exit(live(program) if sys.argv[1] == "live" else replay(program, sys.argv[3]))
