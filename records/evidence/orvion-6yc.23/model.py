"""Источник случайного числа реестра: сколько чисел нарушитель получает на выбор.

Запуск: python3 model.py [seed]. Только стандартная библиотека, вывод зависит только от seed.
Модель схемы, а не код сети: поле GF(256), SHA-256, хеш каждой доли.
"""
import hashlib
import itertools
import math
import random
import sys

SEED = int(sys.argv[1]) if len(sys.argv) > 1 else 20261227
RNG = random.Random(SEED)

# --- поле GF(256), многочлен 0x11b ---
EXP, LOG = [0] * 510, [0] * 256
x = 1
for i in range(255):
    EXP[i] = EXP[i + 255] = x
    LOG[x] = i
    x ^= (x << 1) ^ (0x11B if x & 0x80 else 0)
    x &= 0xFF


def mul(a, b):
    return EXP[LOG[a] + LOG[b]] if a and b else 0


def H(*parts):
    h = hashlib.sha256()
    for p in parts:
        h.update(len(p).to_bytes(4, "big") + p)
    return h.digest()


def value(points, at):
    """Значение многочлена в точке at по долям {номер: доля}. Точка 0 — основа секрета."""
    res = bytearray(32)
    for j, y in points.items():
        lam = 1
        for k in points:
            if k != j:
                lam = mul(lam, mul(k ^ at, EXP[255 - LOG[k ^ j]]))
        for b in range(32):
            res[b] ^= mul(y[b], lam)
    return bytes(res)


def deal(t, n):
    """Случайный многочлен степени t - 1: t случайных долей задают остальные."""
    base = {j: RNG.randbytes(32) for j in range(1, t + 1)}
    return base, [value(base, j) for j in range(1, n + 1)]


def leaf(ctx, j, share):
    return H(b"share", ctx, bytes([j]), share)


def opened(ctx, points, hashes):
    """Алгоритм 2 из Das и др., CCS 2024: восстановить, сверить хеши всех долей, иначе ноль."""
    for j in range(1, len(hashes) + 1):
        if leaf(ctx, j, value(points, j)) != hashes[j - 1]:
            return bytes(32)
    return leaf(ctx, 0, value(points, 0))


# --- доли по весу ---
def most(weights, sh):
    """Наибольшее число долей у группы с весом строго меньше трети."""
    total, best = sum(weights), {0: 0}  # доли -> наименьший вес
    for w, s in zip(weights, sh):
        for k, v in list(best.items()):
            if 3 * (v + w) < total and v + w < best.get(k + s, total):
                best[k + s] = v + w
    return max(best)


def shares_for(weights, limit=255):
    """Наименьшее число долей M, при котором M >= 3a + 1. a — больше всего долей у нарушителя."""
    total = sum(weights)
    for scale in range(1, limit + 1):
        sh = [w * scale // total for w in weights]
        a = most(weights, sh)
        if sum(sh) >= 3 * a + 1 and a > 0:
            return sh, a
    return None


# --- исходы после закрепления списка ---
def outcomes(n, dealing, recheck):
    """Все числа, которые нарушитель может вызвать после закрепления, выбирая, чьи доли увидят первыми."""
    a = (n - 1) // 3
    t, ctx = a + 1, b"genesis|round|dealer"
    shares = deal(t, n)[1]
    if dealing == "разные многочлены":
        shares = [RNG.randbytes(32) for _ in range(n)]
    if dealing == "одна доля чужая":
        shares[0] = RNG.randbytes(32)
    hashes = [leaf(ctx, j, s) for j, s in enumerate(shares, 1)]
    if dealing == "хеш без доли":
        hashes[n - 1] = RNG.randbytes(32)
    # Все наборы из a + 1 долей: шире, чем может нарушитель, ведь честные доли увидят всё равно.
    seen = set()
    for sub in itertools.combinations(range(1, n + 1), t):
        pts = {j: shares[j - 1] for j in sub}
        seen.add(opened(ctx, pts, hashes) if recheck else leaf(ctx, 0, value(pts, 0)))
    return len(seen)


# --- роли рынка ---
def tail(n, k, p):
    return sum(math.comb(n, i) * p ** i * (1 - p) ** (n - i) for i in range(k, n + 1))


ROLES = [("проверяющий", 1, 1), ("2 из 3 решающих", 3, 2), ("3 из 5 в апелляции", 5, 3),
         ("2 из 5 хранителей", 5, 2), ("4 из 5 хранителей", 5, 4)]


def best(p, k):
    """Вероятность, что хоть одно из k чисел выгодно."""
    return -math.expm1(k * math.log1p(-p))


def pct(p):
    return f"{100 * p:.2f} %" if p < 0.99995 else "~100 %"


def quorums(n):
    """Сколько разных наборов подписей с кворумом может выбрать ведущий."""
    q = 2 * n // 3 + 1
    return sum(math.comb(n, i) for i in range(q, n + 1))


def main():
    print(f"seed {SEED}\n")
    print("1. Сколько чисел на выбор у нарушителя, вес меньше трети, равные веса")
    print("| Валидаторов | Нарушителей | Раскрытие без долей | Вклады ведущих подряд | Набор подписей | Доли секрета |")
    print("|---:|---:|---:|---:|---:|---:|")
    for n in (4, 7, 16, 100):
        f = (n - 1) // 3
        print(f"| {n} | {f} | {2 ** f} | {2 ** f} | {quorums(n)} | 1 |")

    print("\n2. Перебор после закрепления: сколько разных чисел даёт один вклад нарушителя")
    print("| Валидаторов | Раздача | Со сверкой всех долей | Контроль: без неё |")
    print("|---:|---|---:|---:|")
    for n in (4, 7, 10, 13):
        for d in ("верная", "разные многочлены", "одна доля чужая", "хеш без доли"):
            good, bad = outcomes(n, d, True), outcomes(n, d, False)
            assert good == 1, (n, d, good)
            assert (bad == 1) == (d in ("верная", "хеш без доли")), (n, d, bad)
            print(f"| {n} | {d} | {good} | {bad} |")

    print("\n3. Кто знает число до раскрытия, равные веса")
    print("| Валидаторов | Нарушителей | Долей у них | Порог | Знают заранее |")
    print("|---:|---:|---:|---:|---|")
    for n in (4, 7, 16):
        a = (n - 1) // 3
        for f in (a, a + 1):
            base, sh = deal(a + 1, n)
            got = value({j: sh[j - 1] for j in range(1, f + 1)}, 0) == value(base, 0)
            assert got == (f > a)
            print(f"| {n} | {f} | {f} | {a + 1} | {'да' if got else 'нет'} |")

    print("\n4. Копия чужой раздачи")
    share = RNG.randbytes(32)
    same = leaf(b"A", 1, share) == leaf(b"B", 1, share)
    print("хеши долей приняты у другого раздающего:", "да" if same else "нет")
    assert not same
    s = RNG.randbytes(32)
    xor = bytes(p ^ q for p, q in zip(s, s))
    print("контроль: сложение по XOR двух одинаковых вкладов даёт ноль:", "да" if xor == bytes(32) else "нет")

    print("\n5. Доли по весу")
    print("| Веса | Доли | Всего M | Нарушителю a | Порог a + 1 | Подтверждений 2a + 1 |")
    print("|---|---|---:|---:|---:|---:|")
    for w in ([1] * 4, [30, 30, 20, 20], [40, 20, 20, 20], [30, 30, 21, 19], [1] * 16,
              [20, 15, 12, 10, 9, 8, 7, 6, 5, 4, 3, 1], [1] * 100):
        got = shares_for(w)
        if got is None:
            print(f"| {w} | нет | | | | |")
            continue
        sh, a = got
        name = f"{len(w)} равных" if len(set(w)) == 1 else ", ".join(map(str, w))
        text = "по одной" if len(set(sh)) == 1 and sh[0] == 1 else ", ".join(map(str, sh))
        print(f"| {name} | {text} | {sum(sh)} | {a} | {a + 1} | {2 * a + 1} |")
    tried = fail = 0
    while tried < 1000:
        w = [RNG.randint(1, 1000) for _ in range(RNG.randint(6, 16))]
        if 5 * max(w) <= sum(w):
            tried += 1
            fail += shares_for(w) is None
    print(f"случайные составы, вес каждого не больше W/5: подходящих долей нет у {fail} из {tried}")

    print("\n6. Вероятность своей роли, если нарушитель выбирает из k чисел")
    for s in (0.2, 1 / 3):
        print(f"\nДоля билетов {pct(s)}\n")
        print("| Роль | k = 1 | k = 2 | k = 32 | k = 2³³ |")
        print("|---|---:|---:|---:|---:|")
        for name, n, k in ROLES:
            p = tail(n, k, s)
            print(f"| {name} | " + " | ".join(pct(best(p, c)) for c in (1, 2, 32, 2 ** 33)) + " |")

    print("\n7. Сверка с выбором по наименьшему хешу: 1 000 000 испытаний, 2 из 3, доля 20 %")
    trials, hit1, hit2 = 1_000_000, 0, 0
    for _ in range(trials):
        r = [sum(RNG.random() < 0.2 for _ in range(3)) >= 2 for _ in range(2)]
        hit1 += r[0]
        hit2 += r[0] or r[1]
    for name, hit, k in (("одно число", hit1, 1), ("два числа", hit2, 2)):
        p, exact = hit / trials, best(tail(3, 2, 0.2), k)
        e = 1.96 * math.sqrt(p * (1 - p) / trials)
        print(f"{name}: {100 * p:.3f} ± {100 * e:.3f} %, точно {100 * exact:.3f} %")
        assert abs(p - exact) < 2.5 * e

    print("\n8. Доля оборотов без числа, если каждый валидатор молчит независимо")
    print("| Валидаторов | Молчит 1 % | Молчит 5 % | Молчит 10 % |")
    print("|---:|---:|---:|---:|")
    for n in (4, 7, 16, 100):
        q = 2 * n // 3 + 1
        print(f"| {n} | " + " | ".join(f"{1 - tail(n, q, 1 - o):.2e}" for o in (0.01, 0.05, 0.1)) + " |")

    print("\n9. Наибольший промежуток между числами и размер записей, равные веса, таймеры B1")
    print("| Валидаторов | Ведущих-нарушителей подряд | Их задержка, с | Промежуток при шаге 10 с | При шаге 30 с "
          "| Закрепление, байт | Раскрытие, байт | За сутки при шаге 10 с, МБ | От события до раскрытия, с |")
    print("|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for n in (4, 7, 10, 13, 16):
        f = (n - 1) // 3
        # Раунд r: предложение 4 + 0,5r, предголоса и голоса по 1 + 0,5r. Ещё 3 с на обычные блоки.
        wait = sum(6 + 1.5 * r for r in range(f))
        # Закрепление: номер и n хешей на раздающего, подпись ML-DSA-65 3309, номер и отметки на участника.
        # Раскрытие: номер раздающего и f + 1 долей с номерами.
        fix = n * (1 + 32 * n) + n * (1 + 3309 + (n + 7) // 8)
        show = n * (1 + (f + 1) * 33)
        print(f"| {n} | {f} | {wait} | {10 + wait + 3} | {30 + wait + 3} | {fix} | {show} "
              f"| {(fix + show) * 8640 / 1e6:.0f} | {60 + 10 + wait + 3 + wait + 3} |")
        assert 10 + wait + 3 <= 60

    print("\n10. Варианты: вероятность роли при 20 % билетов и доля оборотов без числа, 16 и 4 валидатора")
    print("| Вариант | n | На выбор | " + " | ".join(r[0] for r in ROLES) + " | Без числа, молчит 1 % |")
    print("|---|---:|---:|" + "---:|" * (len(ROLES) + 1))
    for name, count, stops in (
            ("Доли секрета", lambda n: 1, True),
            ("Обязательство и раскрытие", lambda n: 2 ** ((n - 1) // 3), True),
            ("То же со штрафом", lambda n: 2 ** ((n - 1) // 3), True),
            ("Вклады ведущих подряд", lambda n: 2 ** ((n - 1) // 3), True),
            ("Набор подписей кворума", quorums, True),
            ("Пороговая подпись", lambda n: 1, True),
            ("Проверяемая задержка", lambda n: 1, True),
            ("Внешний маяк", lambda n: 1, False)):
        for n in (16, 4):
            k = count(n)
            lost = f"{100 * (1 - tail(n, 2 * n // 3 + 1, 0.99)):.7f} %" if stops else "нет данных: чужая служба"
            print(f"| {name} | {n} | {k} | " + " | ".join(pct(best(tail(m, c, 0.2), k)) for _, m, c in ROLES)
                  + f" | {lost} |")
    print("\nПРОЙДЕНО")


if __name__ == "__main__":
    main()
