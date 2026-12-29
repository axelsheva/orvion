"""AC-8: настоящий клиент chrony и два местных сервера NTS. Запуск из корня: python3 records/evidence/orvion-x09.19/experiment.py

Нужны chronyd, openssl и rustc. Без root, системные часы не меняет, настоящие службы времени не опрашивает.
Серверы слушают 127.0.0.1, порты NTS-KE 14460–14462. Адрес сервера NTP они называют клиенту ::1 (ntsntpserver),
и на ::1 с тем же портом стоит посредник: пропускает ответы, меняет их или задерживает.
Код 0: каждый случай дал ожидаемый ответ.
"""
import os, pathlib, shutil, socket, struct, subprocess, sys, tempfile, threading, time

ROOT = pathlib.Path(__file__).resolve().parents[3]
# NTP, NTS-KE. Сервер c сначала не синхронизирован: у него нет строки local.
PORTS = {"a": (11123, 14460), "b": (11124, 14461), "c": (11125, 14462)}
MODE = {name: "pass" for name in PORTS}
SHIFT, DELAY = 10, 0.25  # на столько секунд подмена двигает время, на столько задержка держит ответ


def relay(name, port):
    """Посредник UDP: ::1 -> 127.0.0.1. Режим берёт из MODE при каждом ответе."""
    front = socket.socket(socket.AF_INET6, socket.SOCK_DGRAM)
    front.bind(("::1", port))

    def serve(request, client):
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as back:
            back.settimeout(2)
            back.sendto(request, ("127.0.0.1", port))
            try:
                reply = bytearray(back.recv(4096))
            except OSError:
                return
        if MODE[name] == "tamper":
            # Секунды времени приёма и отправки в заголовке NTP, RFC 5905: байты 32..36 и 40..44.
            for at in (32, 40):
                struct.pack_into("!I", reply, at, (struct.unpack_from("!I", reply, at)[0] + SHIFT) % 2**32)
        if MODE[name] == "delay":
            time.sleep(DELAY)
        front.sendto(reply, client)

    def loop():
        while True:
            request, client = front.recvfrom(4096)
            threading.Thread(target=serve, args=(request, client), daemon=True).start()

    threading.Thread(target=loop, daemon=True).start()


def certificate(folder, name):
    subprocess.run(["openssl", "req", "-x509", "-newkey", "rsa:2048", "-nodes", "-days", "2",
                    "-subj", "/CN=127.0.0.1", "-addext", "subjectAltName=IP:127.0.0.1",
                    "-keyout", str(folder / f"{name}.key"), "-out", str(folder / f"{name}.pem")],
                   check=True, capture_output=True)


def server(chronyd, folder, name, synced):
    ntp, ke = PORTS[name]
    config = folder / f"{name}.conf"
    config.write_text("\n".join([
        f"port {ntp}", f"ntsport {ke}", "bindaddress 127.0.0.1", "allow 127.0.0.1", "local stratum 1" if synced else "",
        "ntsntpserver ::1", f"ntsservercert {folder}/server.pem", f"ntsserverkey {folder}/server.key",
        "cmdport 0", "bindcmdaddress /", f"pidfile {folder}/{name}.pid", ""]))
    log = open(folder / f"{name}.log", "w")
    return subprocess.Popen([chronyd, "-4", "-x", "-U", "-d", "-f", str(config)], stdout=log, stderr=log)


def main():
    chronyd = shutil.which("chronyd") or "/opt/homebrew/opt/chrony/sbin/chronyd"
    print(subprocess.run([chronyd, "--version"], capture_output=True, text=True, check=True).stdout.strip())
    with tempfile.TemporaryDirectory() as temp:
        folder = pathlib.Path(temp)
        rustc = ["rustc", "--edition", "2024"]
        subprocess.run(rustc + ["--crate-type", "lib", "--crate-name", "time", str(ROOT / "crates/time/src/lib.rs"),
                                "-o", str(folder / "libtime.rlib")], check=True)
        subprocess.run(rustc + [str(pathlib.Path(__file__).with_name("driver.rs")),
                                "--extern", f"time={folder}/libtime.rlib", "-o", str(folder / "driver")], check=True)
        certificate(folder, "server")
        certificate(folder, "other")
        processes = []
        try:
            for name, (ntp, _) in PORTS.items():
                relay(name, ntp)
                processes.append(server(chronyd, folder, name, name != "c"))
            time.sleep(1)
            if any(p.poll() is not None for p in processes):
                sys.exit("сервер не запустился:\n" + "".join((folder / f"{n}.log").read_text() for n in PORTS))
            return cases(chronyd, folder, processes)
        finally:
            for process in processes:
                process.terminate()
                process.wait()


def cases(chronyd, folder, processes):
    def module(cert, names):
        servers = [f"127.0.0.1 ntsport {PORTS[name][1]}" for name in names]
        run = subprocess.run([str(folder / "driver"), chronyd, f"ntstrustedcerts {folder}/{cert}.pem", *servers],
                             capture_output=True, text=True, timeout=60)
        return (run.stdout + run.stderr).strip()

    def bare(*limit):
        """Тот же клиент без NTS через посредника b: показывает, что подмена и задержка действуют."""
        run = subprocess.run([chronyd, "-Q", "-t", "10", f"server ::1 port {PORTS['b'][0]} iburst maxsamples 4", *limit],
                             capture_output=True, text=True, timeout=60)
        lines = [line.split(" ", 1)[1] for line in run.stderr.splitlines() if "clock" in line or "source" in line]
        return " | ".join(lines + [f"код {run.returncode}"])

    failed = 0

    def case(title, mode, cert, names, expected):
        nonlocal failed
        MODE["b"] = mode
        got = module(cert, names)
        ok = got.startswith(expected)
        failed += not ok
        print(f"{'совпало' if ok else 'РАСХОЖДЕНИЕ'}: {title}: {got}")
        if mode != "pass":
            print(f"  тот же посредник без NTS: {bare()}")

    for arguments in [
        ("ответы без изменений", "pass", "server", "ab", "есть Ok"),
        ("время в ответе b подменено на 10 с", "tamper", "server", "ab", "нет Missing"),
        ("ответ b задержан на 0,25 с: расстояние выше предела", "delay", "server", "ab", "нет Missing"),
        ("клиент не доверяет сертификату сервера", "pass", "other", "ab", "нет Missing"),
        ("второй сервер не синхронизирован", "pass", "server", "ac", "нет Missing"),
        ("снова без изменений", "pass", "server", "ab", "есть Ok"),
    ]:
        case(*arguments)
        if arguments[1] == "delay":
            # Отказ именно по расстоянию: тот же клиент без NTS, но с пределом, тоже не берёт источник.
            got = bare("maxdistance 0.09")
            failed += "wrong by" in got or got.endswith("код 0")
            print(f"  он же с maxdistance 0.09: {got}")

    # Тот же сервер c после синхронизации годится: отказ выше был не из-за него самого.
    processes[2].terminate()
    processes[2].wait()
    processes[2] = server(chronyd, folder, "c", True)
    time.sleep(1)
    case("тот же второй сервер после синхронизации", "pass", "server", "ac", "есть Ok")
    print("ВСЁ СОВПАЛО" if not failed else f"расхождений {failed}")
    return bool(failed)


if __name__ == "__main__":
    sys.exit(main())
