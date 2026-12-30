"""Функции и привязки собранных пакетов: python3 -I bindings.py <рабочая папка repeat.sh> > built.tsv

Состав и функции даёт cargo tree для двух платформ. Привязки — число слов в исходниках пакета без tests, benches и
examples: это указатель, где читать, а не доказательство, что ветвь исполнялась.
"""
import os, pathlib, re, subprocess, sys

work = pathlib.Path(sys.argv[1]).resolve()
TARGETS = ("aarch64-apple-darwin", "x86_64-unknown-linux-gnu")
WORDS = {
    "extern C": r'extern\s+"(?:C|system)"',
    "asm": r"\b(?:asm|global_asm)!",
    "ветви процессора": r"target_feature|cpufeatures|is_(?:x86|aarch64)_feature_detected|cpuid",
    "unsafe": r"\bunsafe\b(?!_code)",
}
rows = {}
for i, target in enumerate(TARGETS):
    out = subprocess.run(
        ["cargo", "tree", "--locked", "--offline", "--workspace", "-e", "normal,build", "--target", target,
         "--prefix", "none", "--no-dedupe", "-f", "{p}|{f}"],
        cwd=work / "code", env={**os.environ, "CARGO_HOME": str(work / "cargo-home")},
        check=True, capture_output=True, text=True).stdout
    for line in filter(None, out.splitlines()):
        name, features = line.split("|")
        rows.setdefault(tuple(name.split()[:2]), ["нет", "нет"])[i] = features.removesuffix(" (*)") or "без функций"
print("пакет", "версия", "функции macOS ARM64", "функции Linux x86-64", "привязки в исходниках", "код C и ассемблер", "build.rs", sep="\t")
for (name, version), (mac, linux) in sorted(rows.items()):
    folder = work / "vendor" / f"{name}-{version[1:]}"
    if not folder.is_dir():
        folder = work / "genoryn/crates" / name
    if not folder.is_dir():
        continue  # свои пакеты опыта
    count = dict.fromkeys(WORDS, 0)
    for file in folder.rglob("*.rs"):
        if file.relative_to(folder).parts[0] not in ("tests", "benches", "examples"):
            for word, pattern in WORDS.items():
                count[word] += len(re.findall(pattern, file.read_text(errors="replace")))
    foreign = sum(1 for f in folder.rglob("*") if f.suffix in (".c", ".S", ".asm"))
    print(name, version[1:], mac, "те же" if linux == mac else linux, ", ".join(f"{w}: {n}" for w, n in count.items() if n) or "нет",
          f"файлов {foreign}" if foreign else "нет", "да" if (folder / "build.rs").exists() else "нет", sep="\t")
