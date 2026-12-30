"""R-3: валидатор одного процесса теряет источник времени. Запуск из корня: python3 records/evidence/orvion-x09.20/loss.py

Берёт опыт orvion-x09.9, накладывает validator.patch, вместо главной программы ставит loss.rs и собирает без сети.
Источники — два местных сервера NTS из опыта orvion-x09.19, второй останавливают и запускают снова.
Нужны chronyd, openssl, cargo и пакеты Malachite 0.9.0 в местном хранилище cargo. Код 0: всё совпало.
"""
import functools, importlib.util, pathlib, shutil, subprocess, sys, tempfile, time

ROOT = pathlib.Path(__file__).resolve().parents[3]
HERE = pathlib.Path(__file__).resolve().parent
WORK = ROOT / ".local/x0920/validator"  # глубина та же, что у orvion-x09.9: пути к crates/ относительные

spec = importlib.util.spec_from_file_location("nts", ROOT / "records/evidence/orvion-x09.19/experiment.py")
nts = importlib.util.module_from_spec(spec)
spec.loader.exec_module(nts)
relay = functools.cache(nts.relay)  # порты посредника занимают один раз на процесс


def build():
    shutil.rmtree(WORK / "src", ignore_errors=True)
    shutil.copytree(HERE.parent / "orvion-x09.9", WORK, dirs_exist_ok=True)
    with open(HERE / "validator.patch") as patch:
        subprocess.run(["patch", "-p1", "-s"], cwd=WORK, stdin=patch, check=True)
    shutil.copy(HERE / "loss.rs", WORK / "src/main.rs")
    subprocess.run(["cargo", "build", "--release", "--offline", "--locked", "-q", "-j", "2"], cwd=WORK, check=True)
    return WORK / "target/release/time-loss"


def main():
    program = build()
    chronyd = shutil.which("chronyd") or "/opt/homebrew/opt/chrony/sbin/chronyd"
    with tempfile.TemporaryDirectory() as temp:
        folder = pathlib.Path(temp)
        nts.certificate(folder, "server")
        servers = {}
        try:
            for name in "ab":
                relay(name, nts.PORTS[name][0])
                servers[name] = nts.server(chronyd, folder, name, True)
            time.sleep(1)
            addresses = [f"127.0.0.1 ntsport {nts.PORTS[name][1]}" for name in "ab"]
            run = subprocess.Popen([program, chronyd, f"ntstrustedcerts {folder}/server.pem", *addresses],
                                   stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, bufsize=1)
            for line in run.stdout:
                print(line, end="", flush=True)
                if line.strip() == "ОСТАНОВИТЬ":
                    servers["b"].terminate()
                    servers["b"].wait()
                elif line.strip() == "ВЕРНУТЬ":
                    servers["b"] = nts.server(chronyd, folder, "b", True)
                    time.sleep(1)
                else:
                    continue
                run.stdin.write("\n")
                run.stdin.flush()
            return run.wait()
        finally:
            for server in servers.values():
                server.terminate()
                server.wait()


if __name__ == "__main__":
    sys.exit(main())
