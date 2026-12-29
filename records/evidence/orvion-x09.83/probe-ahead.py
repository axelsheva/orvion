"""Проба orvion-x09.83: сколько ждёт группа, пока второй поток готовит следующую часть, и цена хвоста при запуске.

python3 probe-ahead.py <новый каталог на проверяемом диске> — меньше минуты, каталог удаляет сам.
"""
import os, sys, threading, time
M = 1 << 20
folder = sys.argv[1]; os.mkdir(folder); os.chdir(folder)
directory = os.open(".", os.O_RDONLY)
group = os.urandom(1208320)
def show(values):
    values = sorted(values)
    return f"p50 {values[len(values) // 2] * 1000:.1f} max {values[-1] * 1000:.1f}"
def zeros(name, size):
    file = os.open(name, os.O_RDWR | os.O_CREAT, 0o600)
    os.pwrite(file, bytes(size), 0); os.fsync(file); os.fsync(directory); os.close(file)
print("load", open("/proc/loadavg").read().split()[:3], open("/proc/pressure/io").read().split("\n")[0])
zeros("now", 64 * M)
now = os.open("now", os.O_RDWR)
def write(at):
    start = time.perf_counter(); os.pwrite(now, group, at % 50 * len(group)); os.fdatasync(now)
    return time.perf_counter() - start
print("группа одна:", show([write(at) for at in range(100)]))
for size in (64, 16):
    during, ahead = [], []
    for _ in range(20):
        start = time.perf_counter()
        thread = threading.Thread(target=zeros, args=("next", size * M)); thread.start()
        worst, at = 0, 0
        while thread.is_alive():
            worst = max(worst, write(at)); at += 1
        ahead.append(time.perf_counter() - start); during.append(worst)
        thread.join(); os.unlink("next"); time.sleep(0.1)
    print(f"заготовка {size} МиБ в другом потоке: сама {show(ahead)} | самая долгая группа рядом с ней {show(during)}")
for size in (64, 16):
    zeros("tail", size * M); times = []
    for _ in range(20):
        start = time.perf_counter(); zeros("tail", size * M); times.append(time.perf_counter() - start)
    print(f"запуск, стереть хвост части {size} МиБ: {show(times)}")
os.close(now)
for name in ("now", "tail"): os.unlink(name)
print("load", open("/proc/loadavg").read().split()[:3]); os.chdir("/"); os.rmdir(folder)
