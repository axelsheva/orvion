"""Перебор сбоев для границы журнала в двух копиях. Диск — модель, а не настоящий носитель.

Кэш ОС и диск хранятся отдельно. Сбои: процесс убит (кэш цел), пропало питание (незафиксированное
дошло, не дошло или рваное), фиксация вернула ошибку (ОС считает данные записанными, на диске старое
или рваное), порча одного места. Сбои идут подряд в любом месте, в том числе посреди восстановления.
Каждая группа начинается с нового блока диска. Новые файлы журнала и сокращение здесь не проверяются.
"""
import sys
from itertools import product

BAD = "рваная"
GROUPS = 3
RULES = ("ADR", "без перезаписи копий", "по очереди в две ячейки")

def recover(c, rule):
    """Принятая цепочка групп или None: журнал утрачен."""
    a, b = c["A"], c["B"]
    good = [x for x in (a, b) if x != BAD]
    if not good:
        return None
    if rule != RULES[2] and len(good) == 2 and len(a) - len(b) not in (0, 1):
        return None
    chain = max(good, key=len)
    if len(good) == 2 and len(a) == len(b) and a != b:
        return None
    return chain if all(c[i + 1] == chain[:i + 1] for i in range(len(chain))) else None

def repair(c, chain, rule):
    """Что переписать при запуске. Первой идёт копия, без которой вторая остаётся опорой."""
    a, b = c["A"], c["B"]
    if rule == RULES[0]:
        first = "A" if a == BAD or (b != BAD and len(a) > len(b)) else "B"
        order = (first, "B" if first == "A" else "A")
        return [("sync", "L"), ("sync", "A"), ("sync", "B")] + [s for w in order for s in (("write", w, chain), ("sync", w))]
    if rule == RULES[1]:
        return [s for w in "AB" if c[w] != chain for s in (("write", w, chain), ("sync", w))]
    return []

def group(chain, life, rule):
    new = chain + (life,)                 # life отличает новую группу n от забытого хвоста с тем же n
    n = len(new)
    out = [("write", n, new), ("sync", "L")]
    for w in ("AB" if rule != RULES[2] else "BA"[n % 2]):
        out += [("write", w, new), ("sync", w)]
    return out + [("answer", new)]

def explore(rule, kinds, limit):
    empty = {**{i: () for i in range(1, GROUPS + 1)}, "A": (), "B": ()}
    keys = tuple(empty)
    freeze = lambda d: tuple(d[k] for k in keys)
    seen, stats = set(), {"состояний": 0, "остановок": 0, "потерь": 0, "остановок без порчи и ошибок": 0}
    example = None
    # (кэш, диск, незафиксированное, программа, отправлено, жизнь, сбои)
    todo = [(freeze(empty), freeze(empty), frozenset(), tuple(group((), 0, rule)), (), 0, ())]
    while todo:
        s = todo.pop()
        if s in seen:
            continue
        seen.add(s); stats["состояний"] += 1
        cache, disk, dirty, prog, sent, life, faults = s
        c, d = dict(zip(keys, cache)), dict(zip(keys, disk))

        def restart(c2, d2, dirty2, fault):
            nonlocal example
            f2 = faults + (fault,)
            chain = recover(c2, rule)
            if chain is None:
                stats["остановок"] += 1
                if not {"порча", "ошибка"} & set(f2):
                    stats["остановок без порчи и ошибок"] += 1
                return
            if chain[:len(sent)] != sent:
                stats["потерь"] += 1
                example = example or (f2, sent, chain)
                return
            rest = repair(c2, chain, rule)
            if len(chain) < GROUPS:
                rest += group(chain, life + 1, rule)
            # принятое после запуска повторяют, поэтому после починки оно считается отправленным
            cut = len(repair(c2, chain, rule))
            rest = rest[:cut] + [("answer", chain)] + rest[cut:]
            todo.append((freeze(c2), freeze(d2), frozenset(dirty2), tuple(rest), sent, life + 1, f2))

        def torn(names, d0):
            for pick in product(("новое", "старое", BAD), repeat=len(names)):
                d2 = dict(d0)
                for w, p in zip(names, pick):
                    if p != "старое":
                        d2[w] = c[w] if p == "новое" else BAD
                yield d2

        if len(faults) < limit:
            if "убит" in kinds:
                restart(c, d, dirty, "убит")
            if "питание" in kinds:
                for d2 in torn(sorted(dirty, key=str), d):
                    restart(dict(d2), d2, (), "питание")
            if "порча" in kinds and "порча" not in faults:
                for w in keys:
                    if d[w] != () and w not in dirty:
                        restart({**c, w: BAD}, {**d, w: BAD}, dirty, "порча")
        if not prog:
            continue
        step, rest = prog[0], prog[1:]
        if step[0] == "answer":
            new_sent = step[1]
            more = tuple(group(new_sent, life, rule)) if not rest and len(new_sent) < GROUPS else rest
            todo.append((cache, disk, dirty, more, new_sent, life, faults))
        elif step[0] == "write":
            todo.append((freeze({**c, step[1]: step[2]}), disk, dirty | {step[1]}, rest, sent, life, faults))
        else:
            mine = [w for w in dirty if (isinstance(w, int) if step[1] == "L" else w == step[1])]
            todo.append((cache, freeze({**d, **{w: c[w] for w in mine}}), dirty - set(mine), rest, sent, life, faults))
            if "ошибка" in kinds and len(faults) < limit and mine:
                for d2 in torn(mine, d):
                    restart(c, d2, dirty - set(mine), "ошибка")
    return stats, example

SETS = (("убит", "питание"), ("убит", "питание", "порча"), ("убит", "питание", "ошибка"),
        ("убит", "питание", "ошибка", "порча"))
limit = int(sys.argv[1]) if len(sys.argv) > 1 else 3
for rule in RULES:
    print(f"\n{rule}, сбоев подряд до {limit}")
    total = 0
    for kinds in SETS:
        stats, example = explore(rule, kinds, limit)
        total += stats["потерь"]
        print("  " + " + ".join(kinds) + ": " + ", ".join(f"{k} {v}" for k, v in stats.items()))
        if example:
            print("    пример потери: сбои", example[0], "| отправлено групп", len(example[1]), "| осталось", len(example[2]))
        if rule == RULES[0]:
            assert stats["потерь"] == 0 and stats["остановок без порчи и ошибок"] == 0
    assert (total == 0) == (rule == RULES[0])      # проверка обязана находить ошибку в двух других правилах
