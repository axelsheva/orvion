"""Сколько замеров нужно одному опросу: python3 samples.py [секунд=100]. Опрашивает оба источника, варианты вперемежку.

Меняется только maxsamples, остальная команда — как в пакете time. Печатает поправку в мс и длительность опроса.
"""
import random, re, subprocess, sys, threading, time
from measure import SOURCES, client

SECONDS = int(sys.argv[1]) if len(sys.argv) > 1 else 100
found = {}


def ask(server):
    end = time.monotonic() + SECONDS
    while time.monotonic() < end:
        for samples in random.sample([1, 4], 2):
            begun = time.monotonic()
            text = subprocess.run([client(), "-Q", "-t", "10", f"server {server} iburst nts maxsamples {samples}", "maxdistance 0.09"],
                                  capture_output=True, text=True).stderr
            fix = re.search(r"wrong by (\S+)", text)
            found.setdefault((server, samples), []).append((fix and float(fix[1]) * 1000, time.monotonic() - begun))


threads = [threading.Thread(target=ask, args=(server,)) for server in SOURCES]
for thread in threads:
    thread.start()
for thread in threads:
    thread.join()
for (server, samples), polls in sorted(found.items()):
    print(f"{server}, замеров {samples}: отказов {sum(fix is None for fix, _ in polls)} из {len(polls)}: "
          + " ".join(("НЕТ" if fix is None else f"{fix:+.0f}") + f"/{took:.0f}с" for fix, took in polls))
