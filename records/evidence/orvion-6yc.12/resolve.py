"""Resolve a dependency tree from crates.io index pages (no package download).

usage: tree.py NAME=VERSION:feature,feature [...]
Prints one TSV row per package: name, version, size, sha256, rust_version, scope.
Sizes come from HEAD requests. Nothing is written to disk.
"""
import json
import re
import sys
import urllib.request

UA = {"User-Agent": "generic-research-client/1.0"}
MSRV = (1, 100, 1)
TARGETS = {
    "macos-arm64": {"target_os": "macos", "target_arch": "aarch64", "target_family": "unix",
                    "target_env": "", "target_vendor": "apple", "target_pointer_width": "64",
                    "target_endian": "little", "flags": {"unix"}, "triple": "aarch64-apple-darwin"},
    "linux-x86-64": {"target_os": "linux", "target_arch": "x86_64", "target_family": "unix",
                     "target_env": "gnu", "target_vendor": "unknown", "target_pointer_width": "64",
                     "target_endian": "little", "flags": {"unix"}, "triple": "x86_64-unknown-linux-gnu"},
}
cache = {}


def index(name):
    if name not in cache:
        n = name.lower()
        path = f"{len(n)}/{n}" if len(n) < 3 else f"3/{n[0]}/{n}" if len(n) == 3 else f"{n[:2]}/{n[2:4]}/{n}"
        with urllib.request.urlopen(urllib.request.Request(f"https://index.crates.io/{path}", headers=UA), timeout=30) as r:
            cache[name] = [json.loads(line) for line in r.read().decode().splitlines()]
    return cache[name]


def ver(v):
    core = v.split("+")[0]
    main, _, pre = core.partition("-")
    parts = [int(x) for x in main.split(".")]
    return tuple(parts + [0] * (3 - len(parts))), pre


def matches(req, v):
    num, pre = ver(v)
    if pre:
        return False
    for clause in req.split(","):
        op, text = re.match(r"\s*(\^|~|>=|<=|>|<|=)?\s*([\d.*]+[^\s]*)", clause).groups()
        if text == "*":
            continue
        given = [p for p in text.split("-")[0].split(".") if p != "*"]
        low = tuple([int(p) for p in given] + [0] * (3 - len(given)))
        if "*" in text and not op:
            op = "~" if len(given) > 1 else "^"
        op = op or "^"
        if op in ("^", "~"):
            if op == "~" and len(given) > 1:
                fixed = 2
            elif op == "~":
                fixed = 1
            else:
                fixed = next((i + 1 for i, p in enumerate(given) if int(p) != 0), len(given))
            if num < low or num[:fixed] != low[:fixed]:
                return False
        elif op == "=":
            if num[:len(given)] != low[:len(given)]:
                return False
        elif not {">=": num >= low, "<=": num[:len(given)] <= low[:len(given)],
                  ">": num[:len(given)] > low[:len(given)], "<": num < low}[op]:
            return False
    return True


def cfg(expr, t):
    tokens = re.findall(r'"[^"]*"|[\w-]+|[(),=]', expr)

    def parse(i):
        word = tokens[i]
        if word in ("all", "any", "not"):
            i += 2
            values = []
            while tokens[i] != ")":
                value, i = parse(i)
                values.append(value)
                if tokens[i] == ",":
                    i += 1
            result = all(values) if word == "all" else any(values) if word == "any" else not values[0]
            return result, i + 1
        if i + 1 < len(tokens) and tokens[i + 1] == "=":
            return t.get(word) == tokens[i + 2].strip('"'), i + 3
        return word in t["flags"], i + 1

    return parse(0)[0]


def applies(target, t):
    if not target:
        return True
    return cfg(target[4:-1], t) if target.startswith("cfg(") else target == t["triple"]


PIN = {"generic-array": "0.14.7", "windows-sys": "0.61.2"}  # one version per compatible range, as Cargo does


def pick(name, req):
    if name in PIN and matches(req, PIN[name]):
        req = "=" + PIN[name]
    good = [e for e in index(name) if not e["yanked"] and matches(req, e["vers"])
            and (not e.get("rust_version") or ver(e["rust_version"])[0] <= MSRV)]
    return max(good, key=lambda e: ver(e["vers"])[0])


chosen = {}    # (name, version) -> entry
features = {}  # (name, version) -> enabled features
scopes = {}    # (name, version) -> target names that build it
queue = []


def want(entry, feats, default, scope):
    key = (entry["name"], entry["vers"])
    chosen[key] = entry
    have = features.setdefault(key, set())
    table = {**entry.get("features", {}), **entry.get("features2", {})}
    new = set(feats) | ({"default"} if default and "default" in table else set())
    seen = scopes.get(key)
    if seen is None or not new <= have or not scope <= seen:
        have |= new
        scopes[key] = (seen or set()) | scope
        queue.append(key)


def resolve():
    while queue:
        key = queue.pop()
        entry = chosen[key]
        table = {**entry.get("features", {}), **entry.get("features2", {})}
        names = {d["name"] for d in entry["deps"] if d["kind"] != "dev"}
        on, dep_feats, todo = set(), {}, list(features[key])
        done = set()
        weak = []
        while todo:
            f = todo.pop()
            if f in done:
                continue
            done.add(f)
            if f.startswith("dep:"):
                on.add(f[4:])
            elif "/" in f:
                dep, sub = f.split("/", 1)
                if dep.endswith("?"):
                    weak.append((dep[:-1], sub))
                    continue
                on.add(dep)
                dep_feats.setdefault(dep, set()).add(sub)
                if dep in table:
                    todo.append(dep)
            elif f in table:
                todo.extend(table[f])
            elif f in names:
                on.add(f)
        for dep, sub in weak:  # Cargo locks and downloads a weak dependency even when it does not build it
            on.add(dep)
            dep_feats.setdefault(dep, set()).add(sub)
        for d in entry["deps"]:
            if d["kind"] == "dev" or (d["optional"] and d["name"] not in on):
                continue
            real = d.get("package") or d["name"]
            sub = pick(real, d["req"])
            scope = {n for n in scopes[key] if applies(d["target"], TARGETS[n])}
            want(sub, set(d["features"]) | dep_feats.get(d["name"], set()), d["default_features"], scope)


for arg in sys.argv[1:]:
    spec, _, feats = arg.partition(":")
    name, version = spec.split("=")
    want(pick(name, "=" + version), [f for f in feats.split(",") if f], False, set(TARGETS))
resolve()


def size(name, version):
    url = f"https://static.crates.io/crates/{name}/{name}-{version}.crate"
    with urllib.request.urlopen(urllib.request.Request(url, method="HEAD", headers=UA), timeout=30) as r:
        return int(r.headers["Content-Length"])


for (name, version), entry in sorted(chosen.items()):
    scope = scopes[(name, version)]
    where = "обе" if len(scope) == 2 else next(iter(scope), "другие платформы")
    print(name, version, size(name, version), entry["cksum"], entry.get("rust_version") or "-", where,
          ",".join(sorted(features[(name, version)])) or "-", sep="\t")
