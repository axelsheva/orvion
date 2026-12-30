"""Назначенные ответы на особые пары половины 2: их даёт описание, а не программа.

Запуск: python3 -B assigned.py ОТВЕТЫ.jsonl [ЗАДУМАНО.jsonl] (ответы одной программы на половину 2).
Значение: "принято" — пришли поля, "отказ X" — вид отказа X, словарь — ответ задания.
"""

import json
import sys

PREFIX = "ч2/особые/"
TABLE = {
    # R-3: дубли
    "дубль ключа голоса": "порядок",
    "дубль ключа узла у двух": "порядок",
    "дубль ключа узла у одного": "порядок",
    "дубль адреса": "порядок",
    "дубль номера подписи в наборе": "порядок",
    "дубль номера подписи во входе готовности": "порядок",
    # R-3: смешанные и неизвестные версии
    "wire_v 1, в голосе алгоритм 2": "код",
    "POINT с wire_v 2": "версия",
    "POINT с rules_v 2": "версия",
    "POINT с protection_v 2": "версия",
    "конверт с wire_v 2": "версия",
    # R-3: списки и неизвестные коды
    "ноль участников": "предел",
    "один участник": "принято",
    "метод 2": "код",
    "запись 12": "код",
    "класс 7": "код",
    # AC-2: чужая сеть читается, проверка сети отклоняет
    "адрес чужой сети, чтение": "принято",
    "адрес чужой сети, проверка": {"result": "чужая сеть"},
    # AC-2: готовность в теле голоса и в наборе подписей
    "готовность в голосе": "код",
    "готовность в наборе подписей": "код",
    "готовность в конверте голоса": "код",
    "подпись готовности под байтами голоса": {"valid": False},
}
# Пополнение после замечаний читателя: пределы, которые проверяют раньше остального.
TABLE["приветствие длиннее предела класса"] = "предел"
TABLE["подтверждение пары длиннее предела класса"] = "предел"
TABLE["сумма остатков за пределом, планы оборваны"] = "предел"
# R-4: для подписанных байтов 83, 86, 87 и 88
for kind in ("готовность", "адрес", "источник", "чтение"):
    for case, answer in (
        ("алгоритм 0", "код"), ("алгоритм 2", "код"), ("без байта алгоритма", "код"), ("чужое назначение", "код"),
    ):
        TABLE[f"{kind}: {case}"] = answer
        TABLE[f"{kind}: {case}, в задании подписи"] = answer
    TABLE[f"{kind}: подпись под чужим назначением"] = {"valid": False}
    # Пополнение после замечания проверяющего: те же четыре ошибки внутри конверта с общей версией сеанса.
    for case in ("алгоритм 0", "алгоритм 2", "без байта алгоритма", "чужое назначение"):
        TABLE[f"{kind}: {case} в конверте"] = "код"


def matches(expected, got):
    if expected == "принято":
        return "fields" in got
    if isinstance(expected, str):
        return got.get("refusal") == expected
    return all(got.get(k) == v for k, v in expected.items())


def load(path):
    with open(path, encoding="utf-8") as lines:
        return {a["id"]: a for a in map(json.loads, lines)}


def main(path, meant=None):
    answers = load(path)
    wrong = [(n, e, answers.get(PREFIX + n, {})) for n, e in TABLE.items() if not matches(e, answers.get(PREFIX + n, {}))]
    print(f"назначенных ответов {len(TABLE)}, не сошлись {len(wrong)}")
    if meant:
        planned = load(meant)
        missed = [
            (i, e, answers.get(i, {})) for i, e in planned.items()
            if any(answers.get(i, {}).get(k) != v for k, v in e.items() if k != "id")
        ]
        print(f"задуманных ответов {len(planned)}, не сошлись {len(missed)}")
        wrong += missed
    for name, expected, got in wrong:
        print("не сошёлся:", name, expected, str({k: v for k, v in got.items() if k != "id"})[:200])
    sys.exit(1 if wrong else 0)


if __name__ == "__main__":
    main(*sys.argv[1:])
