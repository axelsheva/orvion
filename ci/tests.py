"""Сверка вывода `cargo test --workspace` с ci/tests.txt: выполненные, упавшие, пропущенные тесты каждой цели. Вход — stdin."""
import pathlib, re, sys

expected = {}
for line in pathlib.Path(__file__).with_name("tests.txt").read_text().splitlines():
    if line and not line.startswith("#"):
        name, where, count = line.split()
        expected[name, where] = int(count)
errors = [f"у пакета {n} нет ни одного ожидаемого теста" for n in {n for n, _ in expected}
          if not sum(c for (m, w), c in expected.items() if m == n and w != "doc")]

found, target = {}, None
for line in sys.stdin:
    if m := re.match(r"\s+Running (?:unittests )?(\S+) \(\S*/(\w+)-\w+\)", line):
        target = (m[2], m[1])
    elif m := re.match(r"\s+Doc-tests (\S+)", line):
        target = (m[1], "doc")
    elif line.startswith("test result: "):
        m = re.match(r"test result: (?:ok|FAILED)\. (\d+) passed; (\d+) failed; (\d+) ignored; \d+ measured; (\d+) filtered out;", line)
        if not m or target is None or target in found:
            errors.append(f"непонятная строка: {line.strip()}")
        else:
            found[target] = tuple(map(int, m.groups()))
        target = None

print("цель | ожидалось | пройдено | упало | пропущено | отфильтровано")
for key in sorted(expected.keys() | found.keys()):
    got = found.get(key)
    print(" ".join(key), "|", expected.get(key, "нет"), "|", " | ".join(map(str, got)) if got else "цель не запускалась")
    if key not in expected or got != (expected[key], 0, 0, 0):
        errors.append(f"{' '.join(key)}: ожидалось {expected.get(key, 'нет цели')}, получено {got}")
print(f"всего пройдено {sum(g[0] for g in found.values())}, ошибок сверки {len(errors)}")
print(*errors, sep="\n", end="\n" if errors else "")
sys.exit(bool(errors))
