"""Проба orvion-cbb: новая часть журнала в самой группе и заготовка в другом потоке, macOS, F_FULLFSYNC.

python3 ahead.py <новый каталог на проверяемом диске> [повторов] — каталог удаляет сам.
Группа, как в ADR 0003: записи, фиксация, две копии границы, у каждой своя фиксация.
"""
import fcntl, os, sys, threading, time
M = 1 << 20
SIZE = 16 * M
folder, count = sys.argv[1], int(sys.argv[2]) if len(sys.argv) > 2 else 300
os.mkdir(folder); os.chdir(folder)
directory = os.open(".", os.O_RDONLY)
group, boundary = os.urandom(1208320), os.urandom(4096)
full = lambda file: fcntl.fcntl(file, fcntl.F_FULLFSYNC)

def show(values):
    values = sorted(values)
    at = lambda share: values[min(int(len(values) * share), len(values) - 1)] * 1000
    return f"{len(values)} шт., p50 {at(.5):.1f} p99 {at(.99):.1f} наибольшее {values[-1] * 1000:.1f} мс, дольше 100 мс: {sum(v > .1 for v in values)}"

def part(name):
    file = os.open(name, os.O_RDWR | os.O_CREAT | os.O_EXCL, 0o600)
    view, at = memoryview(bytes(SIZE)), 0
    while at < SIZE:
        at += os.pwrite(file, view[at:], at)
    full(file); full(directory); os.close(file)

part("now")
now, a, b = os.open("now", os.O_RDWR), os.open("a", os.O_RDWR | os.O_CREAT, 0o600), os.open("b", os.O_RDWR | os.O_CREAT, 0o600)
def write(at):
    start = time.perf_counter()
    os.pwrite(now, group, at % 12 * len(group)); full(now)
    for copy in (a, b):
        os.pwrite(copy, boundary, 0); full(copy)
    return time.perf_counter() - start

print("нагрузка до:", *(f"{x:.1f}" for x in os.getloadavg()), flush=True)
print("группа одна:", show([write(at) for at in range(count)]), flush=True)
direct = []
for at in range(count):
    start = time.perf_counter(); part("next"); direct.append(time.perf_counter() - start + write(at)); os.unlink("next")
print("новая часть внутри группы:", show(direct), flush=True)
during, ahead = [], []
for _ in range(count):
    took = []
    def spare():
        start = time.perf_counter(); part("next"); took.append(time.perf_counter() - start)
    thread = threading.Thread(target=spare); thread.start()
    at = 0
    while thread.is_alive():
        during.append(write(at)); at += 1
    thread.join(); assert took, "заготовка не удалась"
    ahead += took; os.unlink("next")
print("заготовка в другом потоке, сама:", show(ahead))
print("группы рядом с ней:", show(during))
print("нагрузка после:", *(f"{x:.1f}" for x in os.getloadavg()))
for file in (now, a, b, directory): os.close(file)
for name in ("now", "a", "b"): os.unlink(name)
os.chdir("/"); os.rmdir(folder)
