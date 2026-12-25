"""Кратчайший путь по Markdown-ссылкам из README.md для AC-5: python3 -B records/evidence/orvion-kls.46/path.py (из корня репозитория)."""
import collections
import os
import re

TARGETS = ("Orvion_SRS_RU_v0.1.md", "docs/d0/README.md", "docs/d1/README.md")
seen = {"README.md": []}
queue = collections.deque(seen)
while queue:
    page = queue.popleft()
    with open(page, encoding="utf-8") as f:
        for number, line in enumerate(f, 1):
            for link in re.findall(r"\]\(([^)\s]+)\)", line):
                target = link.split("#")[0]
                if not target or "://" in target:
                    continue
                target = os.path.normpath(os.path.join(os.path.dirname(page), target))
                if target not in seen and os.path.isfile(target):
                    seen[target] = seen[page] + [f"{page}:{number} -> {link}"]
                    if target.endswith(".md"):
                        queue.append(target)
for target in TARGETS:
    print(target, "переходов:", len(seen[target]) if target in seen else "нет пути")
    for step in seen.get(target, []):
        print("   ", step)
