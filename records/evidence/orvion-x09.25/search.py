"""Запустить перебор search.rs на копии пакета node. Запуск: python3 search.py <папка для копии>. Код 0 — нарушений нет."""
import pathlib
import shutil
import subprocess
import sys

HERE = pathlib.Path(__file__).resolve().parent
ROOT = HERE.parents[2]
COPY = pathlib.Path(sys.argv[1]).resolve() / "copy"
PROBE = """
    pub(crate) fn probe(&self) -> (&State, Option<(u64, Hash)>) {
        (&self.state, self.next)
    }

    pub(crate) fn with_next(mut self, next: Option<(u64, Hash)>) -> Self {
        self.next = next;
        self
    }
"""

shutil.rmtree(COPY, ignore_errors=True)
COPY.mkdir(parents=True)
for item in ("Cargo.toml", "Cargo.lock", "rust-toolchain.toml"):
    shutil.copy(ROOT / item, COPY)
for item in ("crates", "docs", "records/evidence"):
    (COPY / item).parent.mkdir(parents=True, exist_ok=True)
    shutil.copytree(ROOT / item, COPY / item, copy_function=shutil.copyfile)
source = COPY / "crates/node/src"
shutil.copy(HERE / "search.rs", source / "tests/search.rs")
with (source / "tests.rs").open("a", encoding="utf-8") as file:
    file.write("\nmod search;\n")
# Перебор сравнивает состояние целиком, поэтому копии нужны два доступа к нему.
trust = source / "trust.rs"
text = trust.read_text(encoding="utf-8")
start = "    pub fn network(&self)"
assert text.count(start) == 1
trust.write_text(text.replace(start, PROBE.lstrip("\n") + "\n" + start), encoding="utf-8")
command = ["cargo", "test", "-p", "node", "--locked", "--lib", "search", "--", "--ignored", "--nocapture"]
sys.exit(subprocess.run(command, cwd=COPY, check=False).returncode)
