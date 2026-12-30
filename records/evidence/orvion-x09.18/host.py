"""Одна машина стенда P1. Имён машин, адресов и имён сетей не печатает.

python3 host.py passport — свойства машины для паспорта A04
python3 host.py clean    — остановить всё, что запущено из папки стенда, удалить в ней всё, кроме программ, и назвать остаток
"""
import os, pathlib, platform, re, shutil, signal, socket, subprocess, sys, time

HERE = pathlib.Path(__file__).resolve().parent
PORTS = (47100, 47101, 47102)
MAC = platform.system() == "Darwin"


def run(command):
    env = {**os.environ, "LC_ALL": "C", "PATH": os.environ["PATH"] + ":/usr/sbin:/sbin:/opt/homebrew/bin"}
    return subprocess.run(command, shell=True, capture_output=True, text=True, env=env).stdout.strip()


def pick(text, *names):
    """Строки «имя: значение» с этими именами."""
    found = [re.search(rf"^\s*{re.escape(name)}\s*:\s*(.+?)\s*$", text, re.M) for name in names]
    return "; ".join(f"{name} {match[1]}" for name, match in zip(names, found) if match) or "нет: система не назвала"


def passport():
    say = lambda name, value: print(f"{name}: {value if value else 'нет: система не назвала'}")
    say("снято", time.strftime("%FT%TZ", time.gmtime()))
    say("архитектура и ядро", f"{platform.machine()}, {platform.system()} {platform.release()}")
    free = shutil.disk_usage(HERE)
    if MAC:
        get = lambda name: run(f"sysctl -n {name}")
        say("система", f"macOS {run('sw_vers -productVersion')} ({run('sw_vers -buildVersion')})")
        say("процессор", get("machdep.cpu.brand_string"))
        say("ядра", f"{get('hw.perflevel0.physicalcpu')} быстрых и {get('hw.perflevel1.physicalcpu')} экономных. Частоты система не называет")
        pages = {key: int(value) for key, value in re.findall(r"Pages (free|inactive|speculative):\s+(\d+)", run("vm_stat"))}
        say("память, МиБ", f"всего {int(get('hw.memsize')) >> 20}, доступно около {sum(pages.values()) * int(get('hw.pagesize')) >> 20}")
        say("виртуализация", "нет" if get("kern.hv_vmm_present") == "0" else "да")
        drive = run("system_profiler SPNVMeDataType")
        say("диск", pick(drive, "Model", "TRIM Support"))
        say("файловая система", pick(run("diskutil info /System/Volumes/Data"), "File System Personality", "Device Location"))
        say("библиотека C", "системная libSystem")
        air = "".join(run("system_profiler SPAirPortDataType").split("Current Network Information:")[1:2]).split("Other Local")[0]
        say("сеть", "Wi-Fi: " + pick(air, "PHY Mode", "Channel", "Transmit Rate", "Signal / Noise"))
        say("экономия питания Wi-Fi", "нет: система не называет")
        say("межсетевой экран", run("/usr/libexec/ApplicationFirewall/socketfilterfw --getglobalstate"))
        say("питание и сон", re.sub(r"\s+", " ", run("pmset -g batt | head -1") + "; " + run("pmset -g | grep -E '^ (sleep|lowpowermode)' | cut -d'(' -f1")))
        say("графический процессор", pick(run("system_profiler SPDisplaysDataType"), "Chipset Model") + ", в опыте не занят")
    else:
        cpu = run("lscpu")
        say("система", run(". /etc/os-release; echo $PRETTY_NAME"))
        say("процессор", pick(cpu, "Model name"))
        say("ядра", pick(cpu, "CPU(s)", "Core(s) per socket", "Thread(s) per core", "CPU max MHz", "CPU min MHz"))
        total, *_, usable = run("free -m | sed -n 2p").split()[1:]
        say("память, МиБ", f"всего {total}, доступно {usable}")
        say("виртуализация", "нет" if run("systemd-detect-virt") == "none" else "да")
        source = run(f"findmnt -no SOURCE -T {HERE}")
        drive = run(f"lsblk -no PKNAME {source} | head -1")
        say("диск", run(f"lsblk -dno MODEL,TRAN,SIZE /dev/{drive}"))
        say("файловая система", run(f"findmnt -no FSTYPE,OPTIONS -T {HERE}"))
        say("библиотека C", run("ldd --version | head -1"))
        card = run("ip -o route get 1.1.1.1 | sed -E 's/.* dev ([^ ]+).*/\\1/'")
        state = "беспроводная" if pathlib.Path(f"/sys/class/net/{card}/wireless").exists() else "кабель"
        say("сеть", f"{state}, драйвер {os.path.basename(os.path.realpath(f'/sys/class/net/{card}/device/driver'))}, " + pick(run(f"iw dev {card} link"), "freq", "signal", "tx bitrate", "rx bitrate"))
        say("экономия питания Wi-Fi", run(f"iw dev {card} get power_save").replace("Power save: ", ""))
        say("межсетевой экран", ", ".join(name for name in ("ufw", "nftables", "firewalld") if run(f"systemctl is-active {name}") == "active") or "выключен")
        say("питание и сон", "сеть" if not list(pathlib.Path("/sys/class/power_supply").glob("BAT*")) else "есть батарея")
        say("графический процессор", "; ".join(re.sub(r"^\S+ ", "", line) for line in run("lspci | grep -iE 'vga|3d|display'").splitlines()) + ", в опыте не занят")
        say("контейнеры", f"Docker {run('systemctl is-active docker')}, работает контейнеров: {run('docker ps -q 2>/dev/null | wc -l')}")
    say("место на диске, ГиБ", f"всего {free.total >> 30}, свободно {free.free >> 30}")
    clock = run("chronyc -N sources")
    say("служба времени", run("chronyc --version").split(" (+")[0] + ("" if "MS Name" in clock else ", служба не запущена"))
    if MAC:
        say("  часы ведёт", f"timed, {run('launchctl print system/com.apple.timed | grep -m1 state')}, источник: {run('cat /etc/ntp.conf')}")
    for line in clock.splitlines()[2:]:
        say("  источник", " ".join(line.split()[:3]))
    say("Python", platform.python_version())
    say("нагрузка", " ".join(f"{value:.1f}" for value in os.getloadavg()))
    say("другие заметные программы", run("ps -Ao pcpu,comm -r 2>/dev/null | sed 1d | head -4 | awk '$1 > 5' | wc -l" if MAC else "ps -eo pcpu,comm --sort=-pcpu | sed 1d | head -4 | awk '$1 > 5' | wc -l") + " занимают больше 5 % ядра, имена не записаны")


def places():
    """Рабочая папка каждого процесса этого пользователя."""
    if MAC:
        return {int(pid): place for pid, place in re.findall(r"^p(\d+)\n(?:f.*\n)?n(.*)$", run(f"lsof -a -d cwd -u {os.getuid()} -Fpn"), re.M)}
    found = {}
    for link in pathlib.Path("/proc").glob("[0-9]*/cwd"):
        try:
            found[int(link.parent.name)] = os.readlink(link)
        except OSError:  # чужой или уже закончился
            pass
    return found


def ours():
    """Процессы, у которых в команде или рабочей папке стоит папка стенда. Свои предки не в счёт."""
    table = {int(pid): (int(parent), text) for pid, parent, text in re.findall(r"^\s*(\d+)\s+(\d+)\s+(.*)$", run("ps -Awwo pid,ppid,args"), re.M)}
    where, here = places(), str(HERE).removeprefix("/private")
    mine, at = set(), os.getpid()
    while at in table:
        mine.add(at)
        at = table[at][0]
    return [pid for pid, (parent, text) in table.items() if pid not in mine and parent not in (os.getpid(),) and here in f"{text} {where.get(pid, '')}"
            and not re.match(r"(\S*/)?ssh ", text)]  # на macOS /var — ссылка на /private/var; ssh — это управление другими машинами, а не опыт


def clean():
    if HERE.name != "orvion-stand":  # рядом с исходником лежат свидетельства, их удалять нельзя
        sys.exit(f"сброс работает только в папке стенда orvion-stand, а не в {HERE.name}")
    for pid in ours():
        os.kill(pid, signal.SIGKILL)
    time.sleep(0.5)
    keep = {"link.py", "disk.py", "host.py", "journal", "journal.bin", "ld-linux-x86-64.so.2", "libc.so.6", "libgcc_s.so.1"}  # программы стенда, состояния в них нет
    for entry in HERE.iterdir():
        if entry.name not in keep:
            shutil.rmtree(entry) if entry.is_dir() else entry.unlink()
    left = [f"процессов {len(ours())}", f"открытых портов {sum(busy(port) for port in PORTS)}", f"каталогов опыта {sum(entry.name not in keep for entry in HERE.iterdir())}"]
    print("осталось:", ", ".join(left))
    return any(not text.endswith(" 0") for text in left)


def busy(port):
    try:
        socket.create_connection(("127.0.0.1", port), timeout=1).close()
        return True
    except OSError:
        return False


if __name__ == "__main__":
    action = {"passport": passport, "clean": clean}.get(" ".join(sys.argv[1:]))
    sys.exit(action() if action else __doc__)
