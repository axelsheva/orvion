"""Новый состав реестра: что даёт нарушителю выбор ответов, отказов и повторов попытки.

Запуск: python3 model.py [seed]. Только стандартная библиотека, вывод зависит только от seed.
Кандидаты равного веса, состав — случайная выборка без возврата по числу. Предел оператора не учтён.
«Выгоды нет» доказывает раздел 2, а раздел 3 проверяет выборку и контрольные случаи.
b — нарушители в новом составе из n. Треть: 3b >= n, готовность можно не подписать.
Власть: 3b > 2n, нарушители решают одни.
"""
import hashlib
import random
import sys
from math import comb

SEED = int(sys.argv[1]) if len(sys.argv) > 1 else 20261227
RNG = random.Random(SEED)
N = 100  # кандидаты, ответившие на вызов


def third(b, n):
    return 3 * b >= n


def power(b, n):
    return 3 * b > 2 * n


def chance(event, bad, good, n):
    """Точная вероятность события при случайной выборке n из bad + good."""
    return sum(comb(bad, b) * comb(good, n - b) for b in range(min(bad, n) + 1) if event(b, n)) / comb(bad + good, n)


def H(*parts):
    return hashlib.sha256(repr(parts).encode()).digest()


def seats(number, bad, good, n):
    """Худший случай: любое изменение списка ответивших даёт совсем другой состав."""
    pick = random.Random(H(number, bad)).sample(sorted([(k, 1) for k in bad] + [(k, 0) for k in good]), n)
    return sum(f for _, f in pick)


print(f"seed {SEED}, кандидатов {N}")
print("\n1. Одно число и повтор попытки, точный счёт")
print("Повтор: у нарушителя треть, но не власть, он не подписывает готовность и ждёт новое число.")
print("n    доля  треть      власть: одно число  две попытки  без предела  рост  попыток в среднем")
for n in (10, 16, 31, 100):
    for bad in (10, 20, 25, 30):
        t, p = chance(third, bad, N - bad, n), chance(power, bad, N - bad, n)
        m = t - p
        grow = f"{1 / (1 - m):.3f}" if p else "—    "
        print(f"{n:<4} {bad:>3}%  {t:.2e}   {p:.2e}            {p * (1 + m):.2e}     {p / (1 - m):.2e}     "
              f"{grow}  {1 / (1 - m):.3f}")

print("\nРазмеры от 4 до 100: где рост власти наибольший")
for bad in (10, 20, 25, 30):
    grow = {n: 1 / (1 - chance(third, bad, N - bad, n) + chance(power, bad, N - bad, n))
            for n in range(4, 101) if chance(power, bad, N - bad, n)}
    worst = max(grow, key=grow.get)
    print(f"{bad}%: n = {worst}, рост {grow[worst]:.3f}")

print("\nТреть в одном СТАРОМ комитете: отвергает любую попытку, берёт первую удачную из K")
for K in (1, 10, 100, 1000):
    t, p = (1 - (1 - chance(e, 20, 80, 10)) ** K for e in (third, power))
    print(f"K {K:<5} n 10, 20%: треть {t:.4f}, власть {p:.4f}")

print("\n2. Меньше ответов до числа, точный счёт: наибольшая вероятность трети по всем числам ответов")
for n in (10, 31):  # при n = 100 выбора нет: в состав входят все
    for bad in (20, 30):
        good = N - bad
        by = [chance(third, k, good, n) for k in range(max(0, n - good), bad + 1)]
        best = max(range(len(by)), key=by.__getitem__) + max(0, n - good)
        print(f"n {n}, у нарушителя {bad}: лучше всего ответить всем: {'да' if best == bad else 'НЕТ'}")
        assert best == bad

print("\n3. Прогон с составом из 10, у нарушителя 20 ключей из 100, событие — треть")
bad, good, n, runs = list(range(20)), list(range(20, 100)), 10, 20000
exact = chance(third, 20, 80, n)
subsets = [bad] + [[k for k in bad if k != out] for out in bad]


def rate(win):
    return sum(win() for _ in range(runs)) / runs


honest = rate(lambda: third(seats(RNG.randbytes(32), bad, good, n), n))
blind = rate(lambda: third(seats(RNG.randbytes(32), RNG.choice(subsets), good, n), n))


def known():
    x = RNG.randbytes(32)
    return any(third(seats(x, s, good, n), n) for s in subsets)


early = rate(known)
print(f"точно {exact:.4f}, одно число {honest:.4f}, выбор ответов до числа {blind:.4f}")
print(f"КОНТРОЛЬ, число известно до ответов, 21 набор: {early:.4f}")
again = rate(lambda: any(third(seats(RNG.randbytes(32), bad, good, n), n) for _ in range(3)))
print(f"КОНТРОЛЬ, три попытки по желанию нарушителя: {again:.4f}, точно {1 - (1 - exact) ** 3:.4f}")
assert abs(honest - exact) < 0.01 and blind < exact + 0.01
assert early > 3 * exact and abs(again - (1 - (1 - exact) ** 3)) < 0.01

print("\n4. Число комитетов: три комитета по 4, последний закрепляет, когда числа двух уже видны")
print("Цель — событие с вероятностью 1/5. Ведущий последнего выбирает любые два вклада из четырёх, свой он знает.")


def last(visible):
    first = [RNG.randbytes(32), RNG.randbytes(32)]
    gifts = [RNG.randbytes(32) for _ in range(4)]
    pairs = [(i, j) for i in range(4) for j in range(i + 1, 4)]
    hit = lambda p: H(first, p, gifts[p[0]], gifts[p[1]])[0] < 51  # 51/256
    return any(map(hit, pairs)) if visible else hit(RNG.choice(pairs))


base = 51 / 256
hidden, shown = rate(lambda: last(False)), rate(lambda: last(True))
print(f"точно {base:.4f}, чужие вклады скрыты {hidden:.4f}")
print(f"КОНТРОЛЬ, чужие вклады видны до закрепления: {shown:.4f}, точно {1 - (1 - base) ** 6:.4f}")
assert abs(hidden - base) < 0.015 and abs(shown - (1 - (1 - base) ** 6)) < 0.015

print("\n5. Заголовок биткоина: майнер с долей h отбрасывает свой неудобный блок, событие с вероятностью p")
for h in (0.1, 0.2, 0.3):
    for p in (0.01, 0.2):
        print(f"h {h}, p {p}: {p / (1 - h * (1 - p)):.4f}, рост {1 / (1 - h * (1 - p)):.3f}")
print("\nПРОЙДЕНО")
