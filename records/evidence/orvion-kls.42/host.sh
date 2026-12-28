#!/usr/bin/env bash
# Машина для замеров И1–И3 (docs/d4/a19-verification.md#measure). Хост: Linux x86-64 с KVM и systemd.
# В новой папке рядом лежат host.sh, guest.sh, vm.sh (ci/vm.sh ревизии) и orvion.bundle.
# host.sh up <commit>  — поднять машину, собрать программу, записать паспорт
# host.sh start <I1,I2,I3> <прогрев> <окно>... — пустить серии подряд и запись фона. Каждый запуск пишет в свою папку out/<время>
# host.sh pull         — забрать вывод; host.sh ssh <команда>
# Машину и серию ведут службы, поэтому обрыв SSH их не останавливает. Прав администратора на хосте не нужно.
set -euo pipefail
cd "$(dirname "$0")"
port=${ORVION_PORT:-2242}
options=(-o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ConnectTimeout=5 -i key)
guest() { ssh -p "$port" "${options[@]}" ubuntu@127.0.0.1 "$@"; }
# Код 1 у tar значит, что файл рос во время чтения: для копии на ходу это не ошибка.
pull() { guest 'cd run; tar cf - out $(ls -d orvion/cases 2> /dev/null) 2> /dev/null || [ $? = 1 ]' < /dev/null | tar xf -; }

case ${1:-} in
up)
  commit=$2
  [ "$(loginctl show-user "$USER" -p Linger)" = Linger=yes ] || { echo "СТОП: службы не живут без входа" >&2; exit 1; }
  [ -r /dev/kvm ] && [ -w /dev/kvm ] || { echo "СТОП: нет доступа к KVM" >&2; exit 1; }
  image_url=$(sed -n 's/^image_url=//p' vm.sh); image_sha=$(sed -n 's/^image_sha=//p' vm.sh)
  [ -f base.img ] || curl -fsS --retry 5 --retry-all-errors -o base.img "$image_url"
  echo "$image_sha  base.img" | sha256sum -c --quiet
  ssh-keygen -q -t ed25519 -N '' -f key
  # Начальная настройка и установка пакетов — дословно из ci/vm.sh.
  vm=.; eval "$(sed -n '/^echo .instance-id/p; /^cat > "$vm\/user-data" <<END$/,/^END$/p' vm.sh)"
  grep -q 'mask, --now, apt-daily.timer' user-data
  sed -n "/^guest 'cat > setup.sh' <<'END'\$/,/^END\$/p" vm.sh | sed '1d;$d' > setup.sh
  grep -q 'default-toolchain 1.100.1' setup.sh
  cloud-localds seed.iso user-data meta-data
  qemu-img create -q -f qcow2 -b "$PWD/base.img" -F qcow2 disk.qcow2 100G
  # scope, а не service: менеджер служб мог запуститься до того, как пользователя добавили в группу kvm.
  setsid -f systemd-run --user --scope --quiet --collect --unit=orvion-p0-vm -p ManagedOOMPreference=avoid \
    qemu-system-x86_64 -machine q35 -accel kvm -cpu host -smp 4 -m 16G -display none \
    -drive file=disk.qcow2,if=virtio,format=qcow2 -drive file=seed.iso,if=virtio,format=raw,readonly=on \
    -nic "user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:$port-:22" < /dev/null > vm.log 2>&1
  sleep 3; systemctl --user -q is-active orvion-p0-vm.scope || { echo "СТОП: машина не запустилась" >&2; cat vm.log >&2; exit 1; }
  for _ in $(seq 60); do guest true < /dev/null 2> /dev/null && break; sleep 2; done
  guest cloud-init status --wait < /dev/null
  guest 'mkdir -p run/out'
  scp -q -P "$port" "${options[@]}" setup.sh guest.sh orvion.bundle ubuntu@127.0.0.1:run/
  guest 'cd run && bash setup.sh > setup.log 2>&1 || { tail -40 setup.log; exit 1; }' < /dev/null
  guest "cd run && bash guest.sh build $commit" < /dev/null
  { echo "хост: $(uname -srm), $(qemu-system-x86_64 --version | head -1 | cut -d'(' -f1)"
    echo "процессор: $(sed -n 's/^model name[^:]*: //p' /proc/cpuinfo | head -1), потоков $(nproc)"
    echo "память хоста: $(awk '/MemTotal/ {printf "%d МиБ", $2 / 1024}' /proc/meminfo); диск: $(lsblk -dno TRAN,ROTA "$(findmnt -no SOURCE -T . | sed 's/p[0-9]*$//')" | xargs) (0 — без вращения)"
    echo "часы хоста: $(cat /sys/devices/system/clocksource/clocksource0/current_clocksource)"
    chronyc tracking 2> /dev/null | grep -E '^(System time|Leap status)' || timedatectl show -p NTPSynchronized
    echo "образ: $image_sha"; } > host-passport.txt
  pull; cat host-passport.txt out/passport.txt ;;
start)
  shift
  guest 'systemctl is-active orvion-p0' < /dev/null > /dev/null && { echo "СТОП: серия уже идёт" >&2; exit 1; }
  stamp=$(date -u +%Y%m%dT%H%M%SZ)
  scp -q -P "$port" "${options[@]}" guest.sh ubuntu@127.0.0.1:run/
  guest "mkdir run/out/$stamp && sudo systemd-run --quiet --collect --unit=orvion-p0 -p User=ubuntu -p WorkingDirectory=\$HOME/run bash guest.sh series $stamp $*" < /dev/null
  systemctl --user stop orvion-p0-load 2> /dev/null || true
  systemd-run --user --quiet --collect --unit=orvion-p0-load -p WorkingDirectory="$PWD" bash host.sh load "load-$stamp.txt"
  echo "$stamp" ;;
load) # раз в минуту: время UTC, нагрузка, свободная память и подкачка в МиБ. Раз в час забрать вывод.
  n=0
  while systemctl --user -q is-active orvion-p0-vm.scope; do
    echo "$(date -u +%FT%TZ) $(cut -d' ' -f1-3 /proc/loadavg) $(awk '/^MemAvailable|^SwapFree/ {printf "%d ", $2 / 1024}' /proc/meminfo)" >> "$2"
    n=$((n + 1)); [ $((n % 60)) != 0 ] || pull || echo "$(date -u +%FT%TZ) вывод не забран" >> pull.txt
    sleep 60
  done ;;
pull) pull ;;
ssh) shift; guest "$@" < /dev/null ;;
*) echo "host.sh up|start|pull|ssh" >&2; exit 2 ;;
esac
