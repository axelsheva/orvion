#!/usr/bin/env python3
"""Вторая реализация расчёта T07: docs/d3/a14-t07-format.md (редакция 1) и A14.

Стандартный ввод — файл входа, стандартный вывод — ответ, код 1 при отказе.
Написана по документам, без чтения первой программы и без emission.py.
"""
import re
import sys
from fractions import Fraction

NUMBER = re.compile(r"(0|[1-9][0-9]{0,17})\Z")
NAME = re.compile(r"[A-Za-z0-9_-]{1,32}\Z")
PROFILE = ("unit", "max", "pool", "batch", "sample", "alpha", "beta", "weight", "minimum", "price")
POSITIVE = ("unit", "max", "batch", "sample", "weight")
# Виды строк после профиля: поля. n число, m имя, l список, s S0 или launch.
FIELDS = {
    "launch": "", "class": "mn", "receipt": "mmnll", "objection": "mmmnn", "stake": "mnm", "synced": "m",
    "years": "sn", "quota": "snn", "share": "nnn", "burned": "nn",
    "accrued": "mnn", "charge": "mnn", "collect": "m", "collected": "m", "returned": "m",
    "seize": "n", "close": "nnn", "validator": "mn", "worker": "mn",
}
LAUNCH_ORDER = ("class", "receipt", "objection", "stake", "synced")
WORDS = set(FIELDS) | {"orvion-economy", "profile", "state", "end"}


class Refused(Exception):
    def __init__(self, line, code, word):
        super().__init__(f"refused {line} {code} {word if word in WORDS else '?'}")


class Line:
    def __init__(self, number, word, args):
        self.number, self.word, self.args = number, word, args

    def refuse(self, code):
        raise Refused(self.number, code, self.word)


def field(kind, text):
    """Значение поля или None, когда запись не та."""
    if kind == "n":
        return int(text) if NUMBER.match(text) else None
    if kind == "m":
        return text if NAME.match(text) else None
    if kind == "s":
        return text if text == "launch" else field("n", text)
    if kind == "f":
        parts = [field("n", part) for part in text.split("/")]
        return tuple(parts) if len(parts) == 2 and None not in parts else None
    if text == "-":
        return []
    items = [field("n", part) for part in text.split(",")]
    if None in items or any(a >= b for a, b in zip(items, items[1:])):
        return None
    return items


def form(line, tokens):
    word, rest = tokens[0], tokens[1:]
    if word == "orvion-economy":
        kinds = "1" if rest == ["1"] else None
        values = []
    elif word == "profile":
        if len(rest) != 2 or rest[0] not in PROFILE:
            line.refuse("FORM")
        kinds = "f" if rest[0] in ("alpha", "beta") else "n"
        values = [rest[0], field(kinds, rest[1])]
    elif word == "state":
        kinds = "s" if rest == ["launch"] else "n" * 9 if len(rest) == 9 else None
        values = None
    else:
        kinds = FIELDS.get(word)
        values = None
    if kinds is None:
        line.refuse("FORM")
    if values is None:
        if len(rest) != len(kinds):
            line.refuse("FORM")
        values = [field(kind, text) for kind, text in zip(kinds, rest)]
    if any(value is None for value in values):
        line.refuse("FORM")
    return values


def numbers(value):
    """Все числа поля: число, дробь или список."""
    if isinstance(value, int):
        return [value]
    if isinstance(value, (tuple, list)):
        return list(value)
    return []


class Reader:
    """Первый проход: FORM, ORDER, RANGE, REPEAT, REFERENCE по строкам."""

    def __init__(self):
        self.header = False
        self.profile = {}
        self.stage = 0  # 0 после профиля, 1 запуск, 2 годы и запросы, 3 состояние
        self.launch_rank = 0
        self.after = None  # в состоянии: accrued, event, validator, worker
        self.classes = {}
        self.receipts = {}
        self.accrued = set()
        self.close = None
        self.plan = []  # строки расчёта

    def order(self, line):
        word = line.word
        if not self.header:
            return word == "orvion-economy"
        if len(self.profile) < len(PROFILE):
            return word == "profile" and line.args[0] == PROFILE[len(self.profile)]
        if word in ("orvion-economy", "profile"):
            return False
        if word == "launch":
            return self.stage == 0
        if word in LAUNCH_ORDER:
            return self.stage == 1 and LAUNCH_ORDER.index(word) >= self.launch_rank
        if word in ("years", "quota", "share", "burned"):
            return self.stage < 3
        if word == "state":
            return self.stage < 3
        if self.stage != 3:
            return False
        if word == "accrued":
            return self.after == "accrued"
        if word == "validator":
            return self.after in ("close", "validator")
        if word == "worker":
            return self.after in ("close", "validator", "worker")
        return True

    def ranged(self, line):
        word, args, profile = line.word, line.args, self.profile
        if word == "profile":
            name, value = args
            if name in ("alpha", "beta"):
                top, bottom = value
                if bottom == 0 or top > bottom:
                    return False
            if name in POSITIVE and value == 0:
                return False
            if name == "sample" and value > profile["batch"]:
                return False
            if name == "minimum" and value < profile["weight"]:
                return False
            return name in ("unit", "max") or all(n <= profile["max"] for n in numbers(value))
        if word == "orvion-economy":
            return True
        if any(n > profile["max"] for value in args for n in numbers(value)):
            return False
        units = range(1, profile["batch"] + 1)
        if word == "class":
            return args[1] > 0
        if word == "receipt":
            sample, wrong = args[3], args[4]
            return args[2] > 0 and len(sample) == profile["sample"] and all(u in units for u in sample + wrong)
        if word == "objection":
            return args[3] > 0 and args[4] in units
        if word == "quota":
            first, last = args[1], args[2]
            return 0 < first <= last <= 7300 and (first - 1) // 365 == (last - 1) // 365
        if word == "burned":
            return args[1] <= args[0]
        if word == "validator":
            return args[1] > 0
        if word == "worker":
            return args[1] > 0 and self.close["points"] + args[1] <= self.close["C"]
        return True

    def repeated(self, line):
        word, args = line.word, line.args
        if word == "class":
            return args[0] in self.classes
        if word == "receipt":
            first = self.receipts.get(tuple(args[:3]))
            return first is not None and first[0] != args[3]
        if word == "accrued":
            return args[0] in self.accrued
        if word in ("validator", "worker"):
            return args[0] in self.close[word]
        return False

    def known(self, line):
        word, args = line.word, line.args
        launched = any(item.word == "launch" for item in self.plan)
        if word == "receipt":
            return args[1] in self.classes
        if word == "objection":
            who, key = args[0], args[1]
            return who != key and tuple(args[1:4]) in self.receipts
        if word in ("years", "quota", "state") and args[:1] == ["launch"]:
            return launched
        if word in ("collect", "collected", "returned"):
            return args[0] != "registry"
        return True

    def take(self, line):
        if not self.order(line):
            line.refuse("ORDER")
        for check, code in ((self.ranged, "RANGE"), (lambda item: not self.repeated(item), "REPEAT"), (self.known, "REFERENCE")):
            if not check(line):
                line.refuse(code)
        self.remember(line)

    def remember(self, line):
        word, args = line.word, line.args
        if word == "orvion-economy":
            self.header = True
        elif word == "profile":
            self.profile[args[0]] = args[1]
        elif word == "launch":
            self.stage = 1
            self.plan.append(line)
            line.classes, line.receipts, line.objections, line.stakes, line.synced = self.classes, self.receipts, [], {}, set()
        elif word in LAUNCH_ORDER:
            self.launch_rank = LAUNCH_ORDER.index(word)
            launch = next(item for item in self.plan if item.word == "launch")
            if word == "class":
                self.classes[args[0]] = args[1]
            elif word == "receipt":
                self.receipts.setdefault(tuple(args[:3]), (args[3], args[4]))
            elif word == "objection":
                launch.objections.append(args)
            elif word == "stake":
                launch.stakes.setdefault(args[0], (args[1], args[2]))
            else:
                launch.synced.add(args[0])
        elif word in ("years", "quota", "share", "burned"):
            self.stage = 2
            self.plan.append(line)
        elif word == "state":
            self.stage, self.after = 3, "accrued"
            line.accrued = []
            self.plan.append(line)
        elif word == "accrued":
            self.accrued.add(args[0])
            next(item for item in self.plan if item.word == "state").accrued.append(args)
        elif word in ("validator", "worker"):
            self.after = word
            self.close[word][args[0]] = args[1]
            if word == "worker":
                self.close["points"] += args[1]
        else:
            self.after = "event"
            if word == "close":
                self.after = "close"
                self.close = line.close = {"C": args[2], "points": 0, "validator": {}, "worker": {}}
            self.plan.append(line)


def read(data):
    reader = Reader()
    pieces = data.split(b"\n")
    tail = pieces.pop()
    lines = [(piece, True) for piece in pieces]
    if tail:
        lines.append((tail, False))
    for number, (raw, ended) in enumerate(lines, 1):
        tokens = raw.decode("latin-1").split(" ")
        line = Line(number, tokens[0], None)
        if not raw.isascii() or not ended:
            line.refuse("FORM")
        if not raw or raw.startswith(b"#"):
            continue
        line.args = form(line, tokens)
        reader.take(line)
    if not reader.header or len(reader.profile) < len(PROFILE):
        raise Refused(len(lines) + 1, "ORDER", "end")
    return reader


def launch(line, profile):
    """Раздача и первый состав. Возвращает строки ответа и итог или None."""
    batches = {}  # ключ -> [(баллы, выборка прошла)] в порядке журнала
    for (key, name, _), (sample, wrong) in line.receipts.items():
        score = line.classes[name] * profile["batch"]  # баллы класса даны за единицу
        batches.setdefault(key, []).append((score, not set(sample) & set(wrong)))
    passed = {key for key, own in batches.items() if all(good for _, good in own)}
    zeroed, lost, used = set(batches) - passed, {}, {}
    for who, key, name, number, unit in line.objections:
        if who not in passed:
            continue
        used[who] = used.get(who, 0) + 1
        if used[who] > len(batches[who]):
            continue
        if unit in line.receipts[(key, name, number)][1]:
            zeroed.add(key)
        else:
            lost[who] = lost.get(who, 0) + 1
    points = {}
    for key, own in batches.items():
        kept = own[:max(0, len(own) - lost.get(key, 0))]
        points[key] = 0 if key in zeroed else sum(score for score, _ in kept)
    total = sum(points.values())
    if total > profile["max"]:
        line.refuse("OVERFLOW")
    keys = sorted(points)
    out = [f"points {key} {points[key]}" for key in keys]
    if total == 0:
        return out + ["launch none"], None
    payout = {key: profile["pool"] * points[key] // total for key in keys}
    supply = sum(payout.values())
    out += [f"payout {key} {payout[key]}" for key in keys]
    out.append(f"supply {supply} rest {profile['pool'] - supply}")
    unit = profile["unit"]
    candidates = {
        key: (amount, operator)
        for key, (amount, operator) in line.stakes.items()
        if key in line.synced and profile["minimum"] * unit <= amount <= payout.get(key, 0)
    }
    weights = {key: amount // (profile["weight"] * unit) for key, (amount, _) in candidates.items()}
    whole, operators = sum(weights.values()), {}
    for key, (_, operator) in candidates.items():
        operators[operator] = operators.get(operator, 0) + weights[key]
    safe = bool(candidates) and all(5 * own <= whole for own in operators.values())
    if safe:
        out += [f"member {key} {candidates[key][1]} {weights[key]}" for key in sorted(candidates)]
        out += [f"members {len(candidates)} {whole}", "capture skipped", f"price {profile['price']}"]
    else:
        out.append("members none")
    staked = sum(amount for amount, _ in candidates.values())
    return out, {"supply": supply, "staked": staked, "safe": safe}


def rate(year):
    return max(Fraction(1, 100), Fraction(5, 100) * Fraction(85, 100) ** (year - 1))


def issue(supply, year):
    share = rate(year)
    return supply * share.numerator // share.denominator


def year_after(line, profile, supply, year, burn):
    """Выпуск года и S после него."""
    issued = issue(supply, year)
    if burn > supply + issued:
        line.refuse("STATE")
    supply += issued - burn
    if supply > profile["max"]:
        line.refuse("OVERFLOW")
    return issued, supply


class State:
    MONEY = ("supply", "burn", "free", "bound", "stake", "vote", "seized", "validators", "workers")

    def __init__(self, line, values, profile):
        self.profile = profile
        for name, value in zip(self.MONEY, values):
            setattr(self, name, value)
        self.accrued = {name: [base, extra] for name, base, extra in line.accrued}
        self.open = {}
        self.check(line)

    def total(self):
        return sum(base + extra for base, extra in self.accrued.values())

    def check(self, line):
        left = self.supply - self.burn
        right = self.free + self.bound + self.stake + self.vote + self.seized + self.total() + self.validators + self.workers
        if left != right:
            line.refuse("SUM")

    def text(self):
        values = [getattr(self, name) for name in self.MONEY]
        values.insert(7, self.total())
        return "state " + " ".join(map(str, values))

    def to_purses(self, base, extra):
        top, bottom = self.profile["beta"]
        part = base * top // bottom
        self.validators += part + extra
        self.workers += base - part

    def event(self, line):
        out = []
        word, args = line.word, line.args
        if word == "charge":
            name, base, extra = args
            if base + extra > self.free:
                line.refuse("STATE")
            burned = base // 2
            self.free -= base + extra
            self.burn += burned
            own = self.accrued.setdefault(name, [0, 0])
            own[0] += base - burned
            own[1] += extra
            out.append(f"charged {base + extra} {burned} {base - burned} {extra}")
        elif word == "collect":
            own = self.accrued.get(args[0], [0, 0])
            if args[0] in self.open or sum(own) == 0:
                line.refuse("STATE")
            self.open[args[0]] = self.accrued.pop(args[0])
            self.bound += sum(own)
        elif word in ("collected", "returned"):
            if args[0] not in self.open:
                line.refuse("STATE")
            base, extra = self.open.pop(args[0])
            self.bound -= base + extra
            if word == "collected":
                self.to_purses(base, extra)
            else:
                own = self.accrued.setdefault(args[0], [0, 0])
                own[0] += base
                own[1] += extra
        elif word == "seize":
            if args[0] > self.stake:
                line.refuse("STATE")
            self.stake -= args[0]
            self.seized += args[0]
        else:
            out = self.close_day(line)
        self.check(line)
        return out + [self.text()]

    def close_day(self, line):
        quota, burn, points = line.args
        validators, workers = line.close["validator"], line.close["worker"]
        if burn > self.burn:
            line.refuse("STATE")
        weight = sum(validators.values())
        if weight > self.profile["max"]:
            line.refuse("OVERFLOW")
        self.supply -= burn
        self.burn -= burn
        self.to_purses(*self.accrued.pop("registry", [0, 0]))
        top, bottom = self.profile["alpha"]
        for_validators = quota * top // bottom
        for_workers = quota - for_validators
        out, emitted = [], 0
        for kind, shares, whole, part, purse in (
            ("validator", validators, weight, for_validators, "validators"),
            ("worker", workers, points, for_workers, "workers"),
        ):
            held = getattr(self, purse)
            for key in sorted(shares):
                new = part * shares[key] // whole
                old = held * shares[key] // whole
                emitted += new
                self.free += new + old
                setattr(self, purse, getattr(self, purse) - old)
                out.append(f"paid {kind} {key} {new} {old}")
        self.supply += emitted
        if self.supply > self.profile["max"]:
            line.refuse("OVERFLOW")
        return out + [f"issued {for_validators} {for_workers} {emitted}"]


def run(reader):
    profile, out, started, state = reader.profile, [], None, None
    for line in reader.plan:
        word, args = line.word, line.args
        if word == "launch":
            lines, started = launch(line, profile)
            out += lines
        elif word in ("years", "quota"):
            supply = args[0]
            if supply == "launch":
                if started is None:
                    line.refuse("STATE")
                supply = started["supply"]
            if word == "years":
                for year in range(1, 21):
                    issued, supply = year_after(line, profile, supply, year, args[1])
                    share = rate(year)
                    out.append(f"year {year} {share.numerator}/{share.denominator} {issued} {supply}")
            else:
                first, last = args[1], args[2]
                year = (first - 1) // 365 + 1
                for before in range(1, year):
                    supply = year_after(line, profile, supply, before, 0)[1]
                issued, k, m = issue(supply, year), first - 365 * (year - 1), last - 365 * (year - 1)
                out.append(f"quota {year} {k} {m} {issued * m // 365 - issued * (k - 1) // 365}")
        elif word == "share":
            paid = sum(args)
            share = Fraction(args[0], paid) if paid else None
            out.append(f"share {share.numerator}/{share.denominator}" if paid else "share none")
        elif word == "burned":
            out.append(f"burned {args[0] - args[1]}")
        elif word == "state":
            if args == ["launch"]:
                if started is None or not started["safe"]:
                    line.refuse("STATE")
                supply, staked = started["supply"], started["staked"]
                values = [supply, 0, supply - staked, 0, staked, 0, 0, 0, 0]
            else:
                values = args
            state = State(line, values, profile)
            out.append(state.text())
        else:
            out += state.event(line)
    return out


def answer(data):
    """Ответ и код выхода на байты входа."""
    try:
        return "".join(line + "\n" for line in run(read(data))), 0
    except Refused as refusal:
        return f"{refusal}\n", 1


if __name__ == "__main__":
    text, code = answer(sys.stdin.buffer.read())
    sys.stdout.write(text)
    sys.exit(code)
