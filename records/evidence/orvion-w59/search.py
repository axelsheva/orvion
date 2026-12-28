"""Search of orvion-w59. Usage: search.py git <label> <mirror> | search.py dolt <label> <db> | search.py range <label> <repo> <base>..<head> | search.py crates <label> <folder of .crate files>
Reads local copies only. Prints kind, count and place. Values go only to hits-<label>.tsv in a new private temporary folder: delete it after use.
The patterns lie outside Git (D15): without that file the script stops.
The range mode reads commits only: check tag messages and ref names by hand.
The other modes do not open .crate files: use the crates mode for them (D22)."""
import collections, json, pathlib, re, subprocess, sys, tarfile, tempfile

HERE = pathlib.Path(tempfile.mkdtemp(prefix="orvion-search-"))
KINDS = {k: (v["pattern"], v["control"]) for k, v in json.loads((pathlib.Path.home() / ".config/orvion/search-patterns.json").read_text()).items()}
if not KINDS:
    raise SystemExit("no patterns")
RX = {k: re.compile(p) for k, (p, _) in KINDS.items()}
for kind, (_, control) in KINDS.items():
    assert RX[kind].search(control), "control failed: " + kind

hits = collections.defaultdict(lambda: collections.defaultdict(set))


def look(place, text):
    for kind, rx in RX.items():
        for m in rx.finditer(text):
            if kind == "other_mail" and RX["owner_mail"].fullmatch(m[0]):
                continue
            hits[kind][place].add(m[0])


def scan_dolt(db):
    def rows(sql):
        o = subprocess.run(["dolt", "sql", "-r", "json", "-q", sql], cwd=db, capture_output=True, text=True)
        if o.returncode:
            raise SystemExit("dolt failed: " + sql + " " + o.stderr[:200])
        return json.loads(o.stdout or "{}").get("rows", [])

    tables = [r["t"] for r in rows("select table_name as t from information_schema.tables "
                                   "where table_schema = database() and table_type = 'BASE TABLE'")]
    assert "issues" in tables and "comments" in tables, tables
    for t in tables:
        history, seen = rows(f"select * from `dolt_history_{t}`"), set()
        for r in history:
            for c in ("commit_hash", "committer", "commit_date"):
                r.pop(c, None)
            s = json.dumps(r, ensure_ascii=False, sort_keys=True)
            if s not in seen:
                seen.add(s)
                look(f"{t}:{r.get('issue_id') or r.get('id') or r.get('key') or '-'}", s)
        print(f"  {t}: rows in all commits {len(history)}, distinct {len(seen)}")
    log = rows("select * from dolt_log")
    for r in log:
        look("dolt_log", json.dumps(r, ensure_ascii=False))
    print("  dolt commits", len(log), "author mails", len({r["email"] for r in log}))


def scan_git(repo):
    def git(*a):
        return subprocess.run(["git", "-C", repo, *a], capture_output=True, check=True).stdout

    names = {}
    for line in git("rev-list", "--all", "--objects").decode().splitlines():
        h, _, name = line.partition(" ")
        if name:
            names[h] = name
    data, i, count, binary = git("cat-file", "--batch-all-objects", "--batch"), 0, collections.Counter(), 0
    while i < len(data):
        e = data.index(b"\n", i)
        h, kind, size = data[i:e].decode().split()
        body = data[e + 1:e + 1 + int(size)]
        i = e + 2 + int(size)
        count[kind] += 1
        if kind == "tree":
            look("tree names", " ".join(x.decode(errors="ignore") for x in re.findall(rb"\d+ ([^\0]+)\0", body)))
            continue
        try:
            text = body.decode()
        except UnicodeDecodeError:
            binary += 1
            continue  # Dolt chunks are compressed: scan_dolt reads them
        if kind == "commit":
            head, _, message = text.partition("\n\n")
            look("commit header", head)
            look("commit message", message)
        else:
            look(names.get(h, "blob outside refs"), text)
    print("  objects", dict(count), "binary blobs left to dolt", binary)


def scan_range(repo):
    def git(*a):
        return subprocess.run(["git", "-C", repo, *a], capture_output=True, text=True, errors="replace", check=True).stdout

    commits = git("rev-list", sys.argv[4]).split()
    for c in commits:
        look(f"{c[:7]} header and message", git("log", "-1", "--format=%an %ae %cn %ce%n%B", c))
        look(f"{c[:7]} file names", git("-c", "core.quotePath=false", "show", "-m", "--format=", "--name-only", c))
        name = None
        # -m: a merge shows its changes against each parent
        for line in git("show", "-m", "--text", "--format=", "-U0", "--no-color", c).splitlines():
            if line.startswith("+++ "):
                name = line[6:]
            elif line.startswith("+"):
                look(f"{c[:7]} {name}", line[1:])
    print("  commits", len(commits))


def scan_crates(folder):
    files = sorted(pathlib.Path(folder).glob("*.crate"))
    assert files, "no .crate files"
    for path in files:
        with tarfile.open(path, "r:gz", ignore_zeros=True) as crate:
            for member in crate:
                look(member.name, " ".join([member.name, member.linkname, member.uname, member.gname, *map(str, member.pax_headers.values())]))
                if member.isfile():
                    look(member.name, crate.extractfile(member).read().decode(errors="replace"))
    print("  crates", len(files))


mode, label, src = sys.argv[1:4]
{"dolt": scan_dolt, "git": scan_git, "range": scan_range, "crates": scan_crates}[mode](src)
with open(HERE / f"hits-{label}.tsv", "w") as f:
    for kind in hits:
        for place in sorted(hits[kind]):
            for value in sorted(hits[kind][place]):
                f.write(f"{kind}\t{place}\t{value}\n")
for kind in RX:
    places = hits[kind]
    values = set().union(*places.values()) if places else set()
    print(f"{kind}: values {len(values)}, places {len(places)}: " + ", ".join(sorted(places)[:9]) + (" …" if len(places) > 9 else ""))
