"""R-1: автономные системы на пути к источникам. python3 paths.py <машины.json> <номер машины>=<файл замера> ...

Файл машин: {"1": {"ssh": "имя для ssh"}, "5": {"ssh": ""}}. Пустое имя — машина, где идёт программа.
Адреса источников — те, что выбрал клиент: PTB один, у Netnod — строки «changed to» и «replaced with» из замера.
Путь даёт traceroute или tracepath на самой машине, номер системы — DNS службы origin.asn.cymru.com.
Адреса переходов не печатает. Первая система на пути — провайдер площадки, она названа так.
"""
import collections, concurrent.futures, functools, json, re, subprocess, sys

PTB = "ptbtime1.ptb.de"


def text(name):
    return subprocess.run(["dig", "+short", "-t", "txt", name], capture_output=True, text=True).stdout


@functools.cache
def system(address):
    """Номер системы. Частный адрес и точка обмена без записи — None."""
    found = re.search(r'"(\d+)', text(".".join(reversed(address.split("."))) + ".origin.asn.cymru.com"))
    return found and found[1]


@functools.cache
def owner(number):
    found = re.search(r"\| ([^|]+)\"$", text(f"AS{number}.asn.cymru.com").strip())
    return f"AS{number} {found[1].split(',')[0].strip() if found else ''}".strip()


def path(ssh, address):
    command = f"if command -v traceroute > /dev/null; then traceroute -n -q 1 -w 1 -m 24 {address}; else tracepath -n -m 24 {address}; fi"
    lines = subprocess.run(["ssh", ssh, command] if ssh else ["sh", "-c", command], capture_output=True, text=True).stdout.splitlines()
    hops = [m[1] for line in lines if (m := re.match(r"\s*\d+[:?]*\s+(\d+\.\d+\.\d+\.\d+)", line))]
    systems = [s for hop in [*hops, address] if (s := system(hop))]
    return list(dict.fromkeys(systems))


machines = json.load(open(sys.argv[1]))
common = 0
pool = concurrent.futures.ThreadPoolExecutor(8)
for argument in sys.argv[2:]:
    number, name = argument.split("=")
    logs = "".join(json.loads(line).get("stderr", "") for line in open(name))
    chosen = collections.Counter(re.findall(r"(?:changed to|replaced with) (\d+\.\d+\.\d+\.\d+)", logs))
    ways = list(pool.map(functools.partial(path, machines[number]["ssh"]), [PTB, *chosen]))
    ptb = ways[0]
    home = ptb[0]
    print(f"Машина {number}")
    print("  PTB: провайдер площадки → " + " → ".join(owner(s) for s in ptb[1:]))
    for address, way in sorted(zip(chosen, ways[1:])):
        shared = (set(way) & set(ptb)) - {home}
        common += bool(shared) or home not in way
        print(f"  Netnod {address}: провайдер площадки → " + " → ".join(owner(s) for s in way if s != home)
              + f"; общих систем после провайдера: {len(shared)}")
print("ОБЩИХ НЕТ" if not common else f"есть общие: {common}")
sys.exit(bool(common))
