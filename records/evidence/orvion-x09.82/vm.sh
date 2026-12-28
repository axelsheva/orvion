#!/usr/bin/env bash
# Машина опыта orvion-x09.82. Хост: Linux x86-64 с KVM, ext4 на местном диске. Прав администратора не нужно.
# vm.sh up <commit>  — поднять машину и собрать программу; vm.sh ssh <команда>; vm.sh down
# Вторая машина рядом: своя папка и свой ORVION_PORT.
# Рядом лежат ci-vm.sh (это ci/vm.sh ревизии) и orvion.bundle. Образ и пакеты берут из ci/vm.sh.
set -euo pipefail
cd "$(dirname "$0")"
port=${ORVION_PORT:-2261}
options=(-o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ConnectTimeout=5 -i key)
guest() { ssh -p "$port" "${options[@]}" ubuntu@127.0.0.1 "$@"; }
case ${1:-} in
up)
  commit=$2
  [ -r /dev/kvm ] && [ -w /dev/kvm ] || { echo "СТОП: нет доступа к KVM" >&2; exit 1; }
  image=$(realpath "${ORVION_IMAGE:?путь к образу}"); sha=$(sed -n 's/^image_sha=//p' ci-vm.sh)
  echo "$sha  $image" | sha256sum -c --quiet
  ssh-keygen -q -t ed25519 -N '' -f key
  vm=.; eval "$(sed -n '/^echo .instance-id/p; /^cat > "$vm\/user-data" <<END$/,/^END$/p' ci-vm.sh)"
  sed -n "/^guest 'cat > setup.sh' <<'END'\$/,/^END\$/p" ci-vm.sh | sed '1d;$d' > setup.sh
  grep -q 'default-toolchain 1.100.1' setup.sh
  cloud-localds seed.iso user-data meta-data
  qemu-img create -q -f qcow2 -b "$image" -F qcow2 disk.qcow2 20G
  # Диск журнала — отдельный файл без сжатия и без кэша хоста. Место занято заранее.
  fallocate -l 12G data.img
  setsid -f systemd-run --user --scope --quiet --collect --unit=orvion-x0982-$port \
    qemu-system-x86_64 -machine q35 -accel kvm -cpu host -smp 4 -m 4G -display none \
    -drive file=disk.qcow2,if=virtio,format=qcow2,cache=none -drive file=data.img,if=virtio,format=raw,cache=none \
    -drive file=seed.iso,if=virtio,format=raw,readonly=on -qmp unix:qmp.sock,server=on,wait=off \
    -nic "user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:$port-:22" < /dev/null > vm.log 2>&1
  for _ in $(seq 60); do guest true < /dev/null 2> /dev/null && break; sleep 2; done
  guest cloud-init status --wait < /dev/null
  scp -q -P "$port" "${options[@]}" setup.sh orvion.bundle ubuntu@127.0.0.1:
  guest 'bash setup.sh > setup.log 2>&1 || { tail -40 setup.log; exit 1; }' < /dev/null
  guest "git clone -q orvion.bundle orvion && cd orvion && git checkout -q --detach $commit &&
    cd records/evidence/orvion-x09.82/journal && . ~/.cargo/env && cargo build --release --locked 2>&1 | tail -1 &&
    sudo install target/release/journal /usr/local/bin/journal && sudo touch /etc/cloud/cloud-init.disabled" < /dev/null
  guest 'cat /usr/local/bin/journal' < /dev/null > journal; chmod +x journal
  guest 'sudo mkfs.ext4 -q -E lazy_itable_init=0,lazy_journal_init=0 /dev/vdb && sudo mkdir -p /mnt/j &&
    echo "/dev/vdb /mnt/j ext4 defaults 0 2" | sudo tee -a /etc/fstab > /dev/null && sudo mount /mnt/j && sudo chown ubuntu /mnt/j && sync' < /dev/null
  { echo "commit: $commit"; echo "программа: $(sha256sum journal | cut -d' ' -f1)"
    echo "хост: $(uname -srm), $(qemu-system-x86_64 --version | head -1 | cut -d'(' -f1), $(strace -V | head -1)"
    echo "процессор: $(sed -n 's/^model name[^:]*: //p' /proc/cpuinfo | head -1), потоков $(nproc), память $(awk '/MemTotal/ {printf "%d МиБ", $2 / 1024}' /proc/meminfo)"
    source=$(findmnt -no SOURCE -T .); disk=$(lsblk -no PKNAME "$source" | head -1)
    echo "диск хоста: $(lsblk -dno MODEL,TRAN "/dev/$disk" | xargs), кэш записи: $(cat "/sys/block/$disk/queue/write_cache"), файловая система: $(findmnt -no FSTYPE,OPTIONS -T . | xargs)"
    echo "машина: $(guest 'uname -srm; findmnt -no FSTYPE,OPTIONS /mnt/j; cat /sys/block/vdb/queue/write_cache' < /dev/null | paste -sd' ')"
    echo "диск машины: raw на диске хоста, cache=none"; } | tee passport.txt ;;
ssh) shift; guest "$@" ;;
down) systemctl --user stop "orvion-x0982-$port.scope" ;;
*) sed -n 2,5p "$0" ;;
esac
