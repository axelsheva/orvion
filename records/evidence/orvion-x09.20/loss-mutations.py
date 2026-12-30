"""Намеренные ошибки опыта loss.py: каждую обязан поймать сам опыт. Запуск из корня, как loss.py."""
import pathlib, subprocess, sys

HERE = pathlib.Path(__file__).resolve().parent
WORK = HERE.parents[2] / ".local/x0920/validator"
sys.path.insert(0, str(HERE))
import loss

NODE = "src/node.rs"
ERRORS = [
    ("предголос не смотрит на время", NODE, "(valid_round.is_some() || self.layer.has_time)", "true"),
    ("без времени отвергают и повторное предложение", NODE, "(valid_round.is_some() || self.layer.has_time)", "self.layer.has_time"),
    ("без времени узел собирает новый блок", NODE, "None if !self.layer.has_time => return,", ""),
    ("после возврата источника времени нет", NODE, "self.layer.has_time = has_time ||", "self.layer.has_time = self.layer.has_time && has_time ||"),
]
build, missed = loss.build, 0
for title, name, old, new in ERRORS:
    def broken():
        build()
        file = WORK / name
        text = file.read_text()
        assert text.count(old) == 1, title
        file.write_text(text.replace(old, new))
        subprocess.run(["cargo", "build", "--release", "--offline", "--locked", "-q", "-j", "2"], cwd=WORK, check=True)
        return WORK / "target/release/time-loss"
    loss.build = broken
    code = loss.main()
    missed += code == 0
    print(f"=== {'НЕ ПОЙМАНА' if code == 0 else 'поймана'}: {title}", flush=True)
print("ВСЕ ПОЙМАНЫ" if not missed else f"не поймано {missed}")
sys.exit(bool(missed))
