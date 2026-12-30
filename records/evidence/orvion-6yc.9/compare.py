#!/usr/bin/env python3
"""Прогон входов автора.

python3 compare.py            — ответы второй программы (так записан expected.txt)
python3 compare.py <t07>      — сверка с первой программой по всем входам
"""
import difflib
import hashlib
import subprocess
import sys

from cases import CASES
from t07 import answer


def main(binary):
    differ = 0
    for name, data in CASES.items():
        text, code = answer(data)
        head = f"== {name} sha256={hashlib.sha256(data).hexdigest()[:16]} код={code}"
        if binary is None:
            print(head)
            print(text, end="")
            continue
        other = subprocess.run([binary], input=data, capture_output=True, timeout=60)
        theirs = other.stdout.decode("ascii", "replace")
        if (theirs, other.returncode) == (text, code):
            print(f"{head} равно")
            continue
        differ += 1
        print(f"{head} РАЗНОЕ: первая код={other.returncode}")
        print("\n".join(difflib.unified_diff(theirs.splitlines(), text.splitlines(), "первая", "вторая", lineterm="", n=1)))
    if binary is not None:
        print(f"входов {len(CASES)}, различий {differ}")
    return 1 if differ else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if len(sys.argv) > 1 else None))
