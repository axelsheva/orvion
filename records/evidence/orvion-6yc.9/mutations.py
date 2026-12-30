#!/usr/bin/env python3
"""Намеренные ошибки T07: python3 mutations.py <первая программа>.

Каждую ошибку вносят по одной в копию t07.py в памяти. Сверка с первой программой обязана её заметить.
"""
import pathlib
import subprocess
import sys
import types

from cases import HEAD, T07

SOURCE = (pathlib.Path(__file__).parent / "t07.py").read_text()

# Две квитанции одной партии: у P1 первой идёт верная, у P2 — неверная в единице выборки.
REPEATED = (HEAD + "launch\nclass cpu 1\nreceipt P1 cpu 1 1,2 -\nreceipt P1 cpu 1 1,2 1\n"
            "receipt P2 cpu 1 3,4 3\nreceipt P2 cpu 1 3,4 -\n").encode()

MUTATIONS = [
    ("ставка года округлена до 0,01 %", "t07",
     "    return max(Fraction(1, 100), Fraction(5, 100) * Fraction(85, 100) ** (year - 1))\n",
     "    return Fraction(round(max(Fraction(1, 100), Fraction(5, 100) * Fraction(85, 100) ** (year - 1)) * 10000), 10000)\n"),
    ("остаток раздачи отдан первому ключу", "t07",
     "    supply = sum(payout.values())\n",
     "    payout[keys[0]] += profile['pool'] - sum(payout.values())\n    supply = sum(payout.values())\n"),
    ("сжигание округлено вверх", "t07",
     "            burned = base // 2\n", "            burned = (base + 1) // 2\n"),
    ("квитанции в порядке памяти: повтор заменяет первую", "repeated",
     "                self.receipts.setdefault(tuple(args[:3]), (args[3], args[4]))\n",
     "                self.receipts[tuple(args[:3])] = (args[3], args[4])\n"),
    ("P6 начислено за подделку", "t07",
     "            zeroed.add(key)\n", "            pass\n"),
]


def answer(source, data):
    module = types.ModuleType("mutant")
    exec(compile(source, "mutant", "exec"), module.__dict__)
    return module.answer(data)


def main(binary):
    inputs = {"t07": T07.read_bytes(), "repeated": REPEATED}
    expected = {}
    for name, data in inputs.items():
        done = subprocess.run([binary], input=data, capture_output=True, timeout=60)
        expected[name] = (done.stdout.decode("ascii"), done.returncode)
        same = answer(SOURCE, data) == expected[name]
        print(f"контроль, вход {name}: без ошибки {'равно' if same else 'РАЗНОЕ'}")
        assert same
    missed = 0
    for title, name, old, new in MUTATIONS:
        assert SOURCE.count(old) == 1, title
        text, code = answer(SOURCE.replace(old, new), inputs[name])
        first, second = expected[name][0].splitlines(), text.splitlines()
        diff = [(a, b) for a, b in zip(first, second) if a != b]
        caught = (text, code) != expected[name]
        missed += not caught
        print(f"== {title}: {'поймана' if caught else 'НЕ ПОЙМАНА'}, вход {name}, разных строк {len(diff)}")
        for a, b in diff[:2]:
            print(f"   первая: {a}\n   вторая: {b}")
        for line in second:
            if title.startswith("ставка") and line.startswith("year 20 "):
                print(f"   после года 20: {line}")
                break
    print(f"ошибок {len(MUTATIONS)}, не поймано {missed}")
    return 1 if missed else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1]))
