#!/usr/bin/env bash
# Сколько голос ждёт при полной очереди К5. Сценарий ставят на место ci/check.sh во временной копии и запускают ci/vm.sh:
#   git clone -q . КОПИЯ && cd КОПИЯ && cp records/evidence/orvion-x09.95/voice.sh ci/check.sh && git commit -qam замер && bash ci/vm.sh
# Всё идёт внутри машины СБ1. У каждой строки таблицы своё сетевое пространство и свой 127.0.0.1, помеху даёт netem.
# Задержка — в одну сторону, туда и обратно вдвое больше. Последняя строка «ВСЁ СОВПАЛО» значит, что замер прошёл, а не что порог выдержан.
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH" AWS_LC_SYS_USE_SYSTEM=0 CARGO_NET_OFFLINE=true CARGO_HOME=$PWD/cargo
voices=1000
git init -q orvion; cd orvion; git fetch -q "../$1" HEAD; git checkout -q --detach FETCH_HEAD
mkdir -p "$CARGO_HOME"
printf '[source.crates-io]\nreplace-with = "saved"\n[source.saved]\nlocal-registry = "%s"\n' "$PWD/ci/crates" > "$CARGO_HOME/config.toml"
cargo test -p net --locked --release --test processes --no-run > build.txt 2>&1 || { tail -30 build.txt; exit 1; }
program=$(sed -n 's/.*(\(target.*\))$/\1/p' build.txt)
sudo modprobe sch_netem
echo "ядро $(uname -r), $(nproc) ядра, голосов $voices на строку, сборка release"

# имя, задержка мс, настройки ядра
measure() {
  local name=$1 delay=$2; shift 2
  local inside="sudo ip netns exec $name"
  sudo ip netns add "$name"
  $inside ip link set lo mtu 1500 up
  # Иначе ядро шлёт по 64 КиБ за раз, и потеря 1 % считалась бы от них, а не от пакетов по 1500.
  $inside ethtool -K lo tso off gso off gro off
  $inside tc qdisc add dev lo root netem rate 100mbit delay "${delay}ms" loss 1% limit 10000
  for setting in "$@"; do $inside sysctl -q -w "$setting"; done
  $inside env ORVION_NET_TEST_VOICES=$voices "$program" --exact voice_wait --nocapture > "$name.out" 2>&1 &
  local work=$!
  while kill -0 $work 2> /dev/null; do $inside ss -tmiH state established >> "$name.ss"; sleep 1; done
  wait $work || { cat "$name.out"; return 1; }
  {
    echo; echo "== $name: задержка $delay мс, настройки: ${*:-обычные}"
    grep '^К5' "$name.out"
    $inside tc -s qdisc show dev lo | sed -n '1p;/Sent/p'
    # Наибольшие за прогон: предел буфера отправки, всё в нём, из этого ещё не отправлено, окно в пакетах.
    for key in 'tb' 't' 'notsent:' 'cwnd:' 'mss:'; do
      case $key in tb | t) grep -oE "[(,]$key[0-9]+" "$name.ss" ;; *) grep -oE "\b$key[0-9]+" "$name.ss" ;; esac |
        grep -oE '[0-9]+$' | sort -n | tail -1 | sed "s/^/наибольшее $key /"
    done
  } > "$name.txt"
}

batch() { # по четыре рядом: ядер четыре
  local work=()
  for line in "$@"; do measure $line & work+=($!); done
  for one in "${work[@]}"; do wait "$one"; done
  for line in "$@"; do cat "${line%% *}.txt"; done
}
batch "d10 10" "d20 20" "d50 50" "d100 100"
# Для сравнения: другой способ ядра выбирать скорость, он не принимает случайную потерю за перегрузку.
sudo modprobe tcp_bbr
bbr="net.ipv4.tcp_congestion_control=bbr"
batch "b10 10 $bbr" "b20 20 $bbr" "b50 50 $bbr" "b100 100 $bbr"
echo "ВСЁ СОВПАЛО"
