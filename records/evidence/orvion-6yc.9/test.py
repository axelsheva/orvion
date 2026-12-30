#!/usr/bin/env python3
"""Проверка второй программы по числам документов: пример формата, каталог T07, K01, K04, K06."""
import re
from fractions import Fraction

from cases import BOUNDARIES, HEAD, REFUSALS, ROOT, T07, head
from t07 import answer


def out(text):
    result, code = answer(text.encode())
    assert code == 0, result
    return result.splitlines()


# Пример формата: вход и ответ берём из самого документа.
doc = (ROOT / "docs/d3/a14-t07-format.md").read_text()
example, expected = re.findall(r"```text\n(.*?)```", doc.split('<a id="example"></a>')[1], re.S)
assert answer(example.encode()) == (expected, 0)

# Каталог T07, шаги 1-5 и названная часть шага 3.
lines = out(T07.read_text())
for wanted in (
    "payout P1 23076923076923", "payout P2 23076923076923", "payout P3 7692307692307",
    "payout P4 23076923076923", "payout P5 23076923076923", "payout P6 0",
    "supply 99999999999999 rest 1", "members 5 5000", "member P3 O3 1000", "price 170",
    "charged 14 5 6 3", "charged 15 7 8 0",
):
    assert wanted in lines, wanted
years = [line for line in lines if line.startswith("year ")]
assert years[0] == "year 1 1/20 4999999999999 104999999999998", years[0]
assert years[19].endswith(" 143761562963665"), years[19]
assert years[39].endswith(" 121243042132354"), years[39]

# K01: раздача по трём участникам.
k01 = HEAD + "launch\nclass cpu 1\n" + "".join(
    f"receipt {key} cpu {n} 1,2 -\n" for key, count in (("P1", 3), ("P2", 3), ("P3", 1)) for n in range(1, count + 1)
)
assert out(k01)[3:7] == [
    "payout P1 42857142857142", "payout P2 42857142857142", "payout P3 14285714285714",
    "supply 99999999999998 rest 2",
]

# K04: годы от 100 000 000 ORV и квота суток.
k04 = out(HEAD + "years 100000000000000 0\nyears 100000000000000 1000000000000\n"
          "quota 100000000000000 1 1\nquota 100000000000000 1 365\nquota 100000000000000 366 366\n")
assert k04[0].split()[3] == "5000000000000"
assert k04[1].split()[3] == "4462500000000"
assert abs(Fraction(k04[9].split()[2]) - Fraction(1158, 100000)) < Fraction(1, 100000)
assert k04[10].split()[2] == "1/100"
assert k04[19].endswith(" 143761562963670")
assert k04[39].endswith(" 121243042132358")
assert k04[40:] == ["quota 1 1 1 13698630136", "quota 1 1 365 5000000000000", "quota 2 1 1 12226027397"]

# K06: начисление при квоте 1001 и кошельках 100 и 50.
k06 = out(head(price=170) + "state 1000 0 0 0 850 0 0 100 50\nclose 1001 0 2\n"
          "validator v1 2\nvalidator v2 1\nworker e1 1\nworker e2 1\n")
assert k06[1:6] == [
    "paid validator v1 466 66", "paid validator v2 233 33", "paid worker e1 150 25", "paid worker e2 150 25",
    "issued 700 301 999",
]
assert k06[6].split()[-2:] == ["1", "0"]
# Границы: строки, посчитанные вручную по A14 и формату.
for name, (text, wanted) in BOUNDARIES.items():
    got = out(text)
    assert all(line in got for line in wanted), (name, got)

# Каждый случай отказа даёт свой код, и есть все восемь кодов.
assert set(REFUSALS) == {"FORM", "ORDER", "RANGE", "REPEAT", "REFERENCE", "STATE", "OVERFLOW", "SUM"}
for wanted, rows in REFUSALS.items():
    for name, text in rows:
        result, status = answer(text.encode())
        assert status == 1 and result.split()[2] == wanted, (name, result)
print("test.py: всё совпало")
