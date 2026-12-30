"""Мелкая плата роли: числа docs/d2/format-market.md#pay по длинам образцов.

python3 pay.py — посчитать и сверить с числами страницы. Цена места и J1 — из A14 и A15.
"""
import json, pathlib

DOCS = pathlib.Path(__file__).resolve().parents[3] / "docs/d2"
PRICE, B0, C1, C2 = 170, 10, 80, 360


def fee(place_bytes):
    return -(-PRICE * 20 * place_bytes // 10**6)


def one(n):
    return fee(n + 2200)


def two(n):
    return fee(2 * n + 2200)


def lengths():
    """Наибольшая длина записи ORDER_ACT каждого действия и длина заголовка записи."""
    out, head = {}, set()
    for s in json.loads((DOCS / "format-market-samples.json").read_text())["образцы"].values():
        fields = s.get("поля")
        if not isinstance(fields, dict) or not isinstance(fields.get("содержание"), list):
            continue
        kind, body = fields["содержание"]
        if kind == "ORDER_ACT":
            name = body["действие"][0]
            out[name] = max(s["длина"], out.get(name, 0))
            head.add(2 + 1 + len(fields["owner"]) + 8 + 1)
    assert len(head) == 1, "у образцов разные заголовки записи"
    return out, head.pop()


size, head = lengths()
claim = size["просьба о плате"] - head
record = {name: fee(n + 600) for name, n in size.items()}
commission = (one(claim), two(claim))
c0 = max(-(-C1 // 10), 2 * B0)
keeper = B0 + B0
w = 5 * B0 + 2 * B0
decider = (C2 - record["возражение"] - 3 * record["обязательство"] - 3 * record["раскрытие"]) // 3
roles = {
    "осмотр": c0,
    "повтор": C1 - record["вердикт"],
    "довыбор после осмотра": C1 - record["вердикт"] - c0 - record["вердикт"],
    "решающий": decider,
    "хранитель выдачи": keeper,
    "хранитель входа, второй": min(keeper, w - 2 * record["подтверждение входа"] - keeper),
    "решающий апелляции": C1,
}
print(f"n просьбы о плате: {claim}; комиссия в одном и двух комитетах: {commission}")
for role, value in roles.items():
    print(f"{role}: {value}; больше в одном: {value > commission[0]}; в двух: {value > commission[1]}")
settle = (fee(500 + 2200), fee(2 * 500 + 2200))
print(f"записи: {record}; комиссия расчёта: {settle}; заявок новичков в Z: {128 * B0 // record['заявка']}")

assert claim == 5364 and commission == (26, 44)
assert list(roles.values()) == [20, 59, 18, 71, 20, 8, 80]
assert (record["вердикт"], record["возражение"], record["обязательство"], record["раскрытие"]) == (21, 21, 21, 21)
assert record["сдача"] == 57 and record["подтверждение входа"] == 21 and settle == (10, 11)
assert size["заявка"] == 10826 and record["заявка"] == 39

# предложенные числа
new_c0, new_keeper, new_c1, new_c2 = 5 * B0, 5 * B0 + B0, 14 * B0, 3 * 14 * B0 + 12 * B0
assert new_c0 > commission[1] and new_keeper > commission[1]
assert new_c1 - record["вердикт"] - new_c0 - record["вердикт"] == 48 > commission[1]
assert (new_c2 - record["возражение"] - 3 * record["обязательство"] - 3 * record["раскрытие"]) // 3 == 131
assert record["сдача"] + 2 * new_keeper + settle[1] == 188 <= 20 * B0
assert 2 * record["подтверждение входа"] + 2 * new_keeper == 162 <= 15 * B0 + 2 * B0
print("СОВПАЛО с числами страницы")
