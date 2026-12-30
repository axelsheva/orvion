#!/usr/bin/env bash
# again.sh <commit>: поднять готовую машину опыта ещё раз и собрать в ней другую ревизию.
# Нужен, когда сервер пакетов не отвечает. Рядом лежат disk.qcow2, data.img, seed.iso и key, их создал vm.sh up.
set -euo pipefail
cd "$(dirname "$0")"
port=${ORVION_PORT:-2261} commit=$1
options=(-o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ConnectTimeout=5 -i key)
guest() { ssh -p "$port" "${options[@]}" ubuntu@127.0.0.1 "$@"; }
rm -f qmp.sock journal
  setsid -f systemd-run --user --scope --quiet --collect --unit=orvion-x0982-$port \
    qemu-system-x86_64 -machine q35 -accel kvm -cpu host -smp 4 -m 4G -display none \
    -drive file=disk.qcow2,if=virtio,format=qcow2,cache=none -drive file=data.img,if=virtio,format=raw,cache=none \
    -drive file=seed.iso,if=virtio,format=raw,readonly=on -qmp unix:qmp.sock,server=on,wait=off \
    -nic "user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:$port-:22" < /dev/null > vm.log 2>&1
  for _ in $(seq 60); do guest true < /dev/null 2> /dev/null && break; sleep 2; done
  scp -q -P "$port" "${options[@]}" orvion.bundle ubuntu@127.0.0.1:
  guest "rm -rf orvion && git clone -q orvion.bundle orvion && cd orvion && git checkout -q --detach $commit &&
    cd records/evidence/orvion-x09.82/journal && . ~/.cargo/env && cargo build --release --locked 2>&1 | tail -1 &&
    sudo install target/release/journal /usr/local/bin/journal && sudo touch /etc/cloud/cloud-init.disabled" < /dev/null
  guest 'cat /usr/local/bin/journal' < /dev/null > journal; chmod +x journal
  guest 'sudo umount /mnt/j && sudo mkfs.ext4 -q -E lazy_itable_init=0,lazy_journal_init=0 /dev/vdb && sudo mkdir -p /mnt/j &&
    sudo mount /mnt/j && sudo chown ubuntu /mnt/j && sync' < /dev/null
  { echo "commit: $commit"; echo "программа: $(sha256sum journal | cut -d' ' -f1)"
    echo "хост: $(uname -srm), $(qemu-system-x86_64 --version | head -1 | cut -d'(' -f1), $(strace -V | head -1)"
    echo "процессор: $(sed -n 's/^model name[^:]*: //p' /proc/cpuinfo | head -1), потоков $(nproc), память $(awk '/MemTotal/ {printf "%d МиБ", $2 / 1024}' /proc/meminfo)"
    source=$(findmnt -no SOURCE -T .); disk=$(lsblk -no PKNAME "$source" | head -1)
    echo "диск хоста: $(lsblk -dno MODEL,TRAN "/dev/$disk" | xargs), кэш записи: $(cat "/sys/block/$disk/queue/write_cache"), файловая система: $(findmnt -no FSTYPE,OPTIONS -T . | xargs)"
    echo "машина: $(guest 'uname -srm; findmnt -no FSTYPE,OPTIONS /mnt/j; cat /sys/block/vdb/queue/write_cache' < /dev/null | paste -sd' ')"
    echo "диск машины: raw на диске хоста, cache=none"; } | tee passport.txt
