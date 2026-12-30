"""Наблюдатель опыта ДП-12: отдельный процесс, меток не получает.

Строка входа — JSON: правило, увиденное и 10 кандидатов. Строка ответа — номер кандидата.
Правила заданы в experiment.md и по данным не подбираются.
"""
import json, random, sys

pick = random.SystemRandom().choice


def nearest(candidates, distance):
    least = min(distance(c) for c in candidates)
    return [c for c in candidates if distance(c) == least]


def by_time(seen, candidates):
    # Место в блоке — доля интервала: раньше пришёл, раньше стоит.
    when = lambda c: c["block"] - 1 + (c["rank"] + 0.5) / c["count"]
    return nearest(candidates, lambda c: abs(when(c) - seen["sent"] - seen["delay"]))


def by(name):
    def rule(seen, candidates):
        return [c for c in candidates if c[name] == seen[name]] or candidates

    return rule


def together(seen, candidates):
    for name in ("packet", "entry"):
        if name in seen:
            candidates = by(name)(seen, candidates)
    return by_time(seen, candidates)


RULES = {
    "время": by_time,
    "путь": by("entry"),
    "размер": by("packet"),
    "вместе": together,
    "длина": lambda seen, candidates: nearest(candidates, lambda c: abs(c["proof"] - seen["proof"])),
    "случайно": lambda seen, candidates: candidates,
    "первая": lambda seen, candidates: candidates[:1],
    # Только для самопроверки счёта: ответ лежит в наблюдении.
    "ответ": lambda seen, candidates: [candidates[seen["answer"]]],
}

for line in sys.stdin:
    task = json.loads(line)
    for number, c in enumerate(task["candidates"]):
        c["number"] = number
    # Пропуск наблюдения — случайная догадка.
    left = RULES[task["rule"]](task["seen"], task["candidates"]) if task["seen"] else task["candidates"]
    print(pick(left)["number"])
