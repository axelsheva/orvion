#!/usr/bin/env bash
# Проверка orvion-kls.1 на чистой машине СБ1: паспорт среды, команды 1–6 и 9 из A18, контроль сверки графа.
# Запуск: env -i HOME="$HOME" LANG=C.UTF-8 PATH="$HOME/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin" bash run.sh <bundle> <commit>
# Рядом лежит graph.py. Пишет packages.txt и result.txt. Первая ошибка останавливает остальные команды.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
bundle=$(realpath "$1"); commit=$2
work=$(mktemp -d); tree=$work/orvion

stop() { echo "СТОП: $*"; exit 1; }
same() { [ "$2" = "$3" ] || stop "$1: ждали «$3», получили «$2»"; echo "сверено: $1: $2"; }
run() { echo; echo "\$ $*"; local code=0; "$@" > "$work/out" 2>&1 || code=$?; cat "$work/out"; echo "код $code"; [ "$code" = 0 ] || stop "$*"; }
# Предупреждения самого Cargo не меняют код завершения, «-D warnings» их не ловит.
quiet() { ! grep -q "^warning" "$work/out" || stop "есть предупреждения"; echo "сверено: предупреждений нет"; }
clean() { [ -z "$(git status --porcelain)" ] || stop "дерево изменилось"; echo "сверено: дерево и Cargo.lock не изменились"; }

check() {
  echo "== Паспорт среды"
  date -u +%FT%TZ
  grep PRETTY_NAME /etc/os-release; uname -srm; echo "виртуализация: $(systemd-detect-virt)"
  lscpu | grep -E 'Model name|^CPU\(s\)|Hypervisor|Virtualization type'
  echo "частота по гостевой системе, МГц: $(awk -F: '/cpu MHz/{print $2}' /proc/cpuinfo | sort -n | sed -n '1p;$p' | xargs)"
  free -m; findmnt -no FSTYPE,SIZE,AVAIL /
  echo "таймеры обновлений: $(systemctl is-enabled apt-daily.timer apt-daily-upgrade.timer unattended-upgrades.service 2>&1 | xargs)"
  echo "снимок архива: 20261213T000000Z"
  dpkg-query -W > "$here/packages.txt"; echo "пакетов в packages.txt: $(wc -l < "$here/packages.txt")"
  cc --version | sed -n 1p; ld --version | sed -n 1p; rustup --version 2>/dev/null; git --version
  echo "переменные окружения: $(env | cut -d= -f1 | sort | xargs)"

  echo; echo "== Сверка с СБ1 до сборки"
  same "описание канала Rust" "$(curl -fsS --retry 3 https://static.rust-lang.org/dist/channel-rust-1.100.1.toml | sha256sum | cut -d' ' -f1)" 5b7037aed7436905b9c8ebc5af92554df9e045408a294a8f08f216ff7687d273
  for p in gcc=4:13.2.0-7ubuntu1 gcc-13=13.3.0-6ubuntu2~24.04.2 binutils=2.42-4ubuntu2.11 libc6-dev=2.39-0ubuntu8.13; do
    same "пакет ${p%%=*}" "$(dpkg-query -W -f '${Version}' "${p%%=*}")" "${p#*=}"
  done
  git clone -q "$bundle" "$tree"; cd "$tree"; git checkout -q --detach "$commit"
  same "commit" "$(git rev-parse HEAD)" "$commit"; clean

  echo; echo "== Команды A18"
  run rustc -Vv;               same rustc "$(sed -n 1p "$work/out")" "rustc 1.100.1 (20ddd0171 2026-11-25)"
  run cargo --version;         same cargo "$(cat "$work/out")" "cargo 1.100.1 (3acc79c0c 2026-11-05)"
  run rustfmt --version;       same rustfmt "$(cat "$work/out")" "rustfmt 1.11.0-stable (20ddd01716 2026-11-25)"
  run cargo clippy --version;  same clippy "$(cat "$work/out")" "clippy 0.1.100 (20ddd01716 2026-11-25)"
  run cargo fetch --locked; clean
  echo; echo "\$ cargo metadata --locked --format-version 1"
  cargo metadata --locked --format-version 1 > "$work/metadata.json" || stop metadata
  echo "код 0"; python3 "$here/graph.py" < "$work/metadata.json" || stop "граф"
  run cargo fmt --all -- --check; [ ! -s "$work/out" ] || stop "fmt что-то вывел"
  run cargo build --workspace --locked; quiet; clean
  run cargo clippy --workspace --all-targets --locked -- -D warnings; quiet
  echo; echo "пропуск: команды 7 и 8, цели T02 ещё нет"
  run cargo test --workspace --locked; quiet
  python3 - "$work/out" <<'PY' || stop "число тестов"
import re, sys
text = open(sys.argv[1]).read()
units = dict(re.findall(r"Running unittests src/lib\.rs \(\S*/(\w+)-\w+\)\n\nrunning \d+ tests?\n(?:test .*\n)*\n(test result: .*?;) finished", text))
want = "test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out;"
names = ("integration_tests", "ledger", "simulator", "types")
for name in names:
    print(f"сверено: {name}: {units.get(name)}")
sys.exit(units != dict.fromkeys(names, want))
PY
  clean

  echo; echo "== Контроль сверки графа: обратная связь types → ledger только для тестов, отдельная копия"
  cp -R "$tree" "$work/control"; cd "$work/control"; rm -rf target
  printf '\n[dev-dependencies]\nledger = { path = "../ledger" }\n' >> crates/types/Cargo.toml
  cargo generate-lockfile
  cargo metadata --locked --format-version 1 > "$work/control.json"; echo "cargo metadata: код 0"
  if python3 "$here/graph.py" < "$work/control.json"; then stop "сверка графа пропустила связь"; fi
  echo "сверка графа нашла связь: код 1"
  echo; echo "ВСЁ СОВПАЛО"
}

check 2>&1 | sed -u "s#$work/##g; s#$HOME#~#g" | tee "$here/result.txt"
