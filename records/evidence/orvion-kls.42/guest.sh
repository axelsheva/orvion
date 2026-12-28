#!/usr/bin/env bash
# Внутри машины СБ1: guest.sh build <commit>, затем guest.sh series <папка в out> <I1,I2,I3> <прогрев> <окно>...
set -euo pipefail
. "$HOME/.cargo/env"
export LC_ALL=C.UTF-8
run=$PWD
now() { date -u +%FT%TZ; }
case $1 in
build)
  git clone -q orvion.bundle orvion && cd orvion && git checkout -q --detach "$2"
  cargo build --release --locked -p integration-tests --bin p0 2> "$run/build.log" || { tail -40 "$run/build.log"; exit 1; }
  { echo "commit: $(git rev-parse HEAD), строк в git status: $(git status --porcelain | wc -l)"
    echo "машина: $(uname -srm), ядер $(nproc), память $(awk '/MemTotal/ {printf "%d МиБ", $2 / 1024}' /proc/meminfo), диск $(lsblk -dno SIZE /dev/vda | xargs)"
    echo "образ: $(grep -h serial /etc/cloud/build.info)"
    echo "часы: $(cat /sys/devices/system/clocksource/clocksource0/current_clocksource)"
    timedatectl show -p NTPSynchronized
    rustup --version 2> /dev/null; rustc --version; cargo --version; cc --version | head -1; ld --version | head -1
    echo "программа: $(sha256sum target/release/p0 | cut -d' ' -f1)"
    echo "службы обновления: $(systemctl is-enabled apt-daily.timer apt-daily-upgrade.timer unattended-upgrades.service snapd.service 2>&1 | xargs)"; } > "$run/out/passport.txt"
  dpkg-query -W > "$run/out/packages.txt" ;;
series)
  out=$run/out/$2; profiles=${3//,/ }; shift 3; cd orvion
  # Раз в минуту счётчики процессора машины: в восьмом числе время, которое забрал хост.
  while :; do echo "$(now) $(head -1 /proc/stat)" >> "$out/cpu.txt"; sleep 60; done &
  trap 'kill %1' EXIT
  for profile in $profiles; do
    echo "$(now) $profile начало" >> "$out/times.txt"
    set +e
    cargo run --release --locked -p integration-tests --bin p0 -- measure $profile "$@" 2> "$out/$profile.err" |
      while IFS= read -r line; do
        printf '%s\n' "$line" >> "$out/$profile.txt"
        case $line in series*|warmup*|torn*|common*|exit=*) echo "$(now) $profile $line" >> "$out/times.txt" ;; esac
      done
    code=${PIPESTATUS[0]}
    set -e
    echo "$(now) $profile код $code" >> "$out/times.txt"
  done
  echo "$(now) конец" >> "$out/times.txt" ;;
esac
