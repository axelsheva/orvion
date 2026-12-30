#!/usr/bin/env bash
# repeat.sh в новой гостевой машине СБ1 без сетевого устройства. Порядок и проверки входов — как в ci/repro.sh.
#   ORVION_IMAGE=<образ> ORVION_PACKAGES=<папка .deb> ORVION_RUST=<папка комплекта> bash vm.sh <новая папка вывода> <папка .crate> <копия Genoryn>
set -euo pipefail
export LC_ALL=C
stop() { echo "СТОП: $*" >&2; exit 1; }
here=$(cd "$(dirname "$0")" && pwd); ci=$here/../../../ci
mkdir "$1"; out=$(realpath "$1"); crates=$(realpath "$2"); genoryn=$(realpath "$3"); image=$(realpath "$ORVION_IMAGE")
[ -r /dev/kvm ] && [ -w /dev/kvm ] || stop "нет доступа к KVM"
echo "ce8aacfc51dca2628edf87901336f21d0443bb9961d8523e727f33d76c2c77e2  $image" | sha256sum -c --quiet
vm=$(mktemp -d); trap 'rm -rf "$vm"' EXIT
mkdir -p "$vm/in/debs" "$vm/in/crates" "$vm/in/genoryn" "$vm/seed"
(cd "$ORVION_PACKAGES" && sha256sum -c --quiet --strict "$ci/packages.txt") || stop "пакеты Ubuntu"
(cd "$ORVION_RUST" && sha256sum -c --quiet --strict "$ci/rust.txt") || stop "комплект Rust"
while read -r _ file; do cp "$ORVION_PACKAGES/$file" "$vm/in/debs/"; done < "$ci/packages.txt"
while read -r _ file; do case $file in *.tar.xz) mkdir -p "$vm/in/rust"; cp "$ORVION_RUST/$file" "$vm/in/rust/" ;; esac; done < "$ci/rust.txt"
cp "$crates"/*.crate "$vm/in/crates/"
tail -n +2 "$here/sources.tsv" | while IFS=$'\t' read -r file _; do mkdir -p "$vm/in/genoryn/$(dirname "$file")"; cp "$genoryn/$file" "$vm/in/genoryn/$file"; done
cp -R "$here" "$vm/in/evidence"

cat > "$vm/in/guest.sh" <<'END'
set -euo pipefail
export LC_ALL=C HOME=/root PATH=/opt/rust/bin:/usr/sbin:/usr/bin:/sbin:/bin
cd /tmp/in
echo "сетевые устройства: $(ls /sys/class/net | tr '\n' ' ')"; [ "$(ls /sys/class/net)" = lo ]
dpkg -i debs/*.deb > /tmp/dpkg.log || { cat /tmp/dpkg.log; exit 1; }
for archive in rust/*.tar.xz; do
  mkdir /tmp/unpack; tar -xf "$archive" -C /tmp/unpack; /tmp/unpack/*/install.sh --prefix=/opt/rust > /dev/null; rm -rf /tmp/unpack
done
sed -n 's/^PRETTY_NAME=//p' /etc/os-release; cc --version | sed -n 1p; uname -m
chown -R ubuntu: /tmp/in
sudo -u ubuntu env -i PATH="$PATH" HOME=/home/ubuntu bash evidence/repeat.sh /tmp/in/work /tmp/in/crates /tmp/in/genoryn
END
cat > "$vm/seed/user-data" <<'END'
#cloud-config
package_update: false
package_upgrade: false
bootcmd:
- [systemctl, mask, --now, apt-daily.timer, apt-daily-upgrade.timer, apt-daily.service, apt-daily-upgrade.service, unattended-upgrades.service, snapd.service, snapd.socket, systemd-timesyncd.service, systemd-networkd-wait-online.service]
runcmd:
- |
  mkdir -p /tmp/in /tmp/out
  tar -xf /dev/disk/by-id/virtio-orvin -C /tmp/in
  bash /tmp/in/guest.sh 2>&1 | tee /tmp/out/guest.log > /dev/ttyS0
  tar -cf /dev/disk/by-id/virtio-orvout -C /tmp/out .
  sync
  poweroff
END
echo 'instance-id: orvion-6yc2' > "$vm/seed/meta-data"
tar -C "$vm/in" -cf "$vm/in.tar" .
qemu-img create -q -f qcow2 -b "$image" -F qcow2 "$vm/disk.qcow2" 20G
truncate -s 64M "$vm/out.raw"
timeout --foreground 1800 qemu-system-x86_64 -machine q35 -accel kvm -cpu host -smp 4 -m 8G -display none -monitor none -nic none \
  -serial "file:$vm/console.log" \
  -drive "file=$vm/disk.qcow2,if=none,id=root,format=qcow2" -device virtio-blk-pci,drive=root,bootindex=1 \
  -blockdev "driver=vvfat,node-name=seed,dir=$vm/seed,label=cidata,read-only=on" -device virtio-blk-pci,drive=seed \
  -drive "file=$vm/in.tar,if=none,id=in,format=raw,readonly=on" -device virtio-blk-pci,drive=in,serial=orvin \
  -drive "file=$vm/out.raw,if=none,id=out,format=raw" -device virtio-blk-pci,drive=out,serial=orvout ||
  { tail -30 "$vm/console.log"; stop "машина не завершилась сама"; }
tar -xf "$vm/out.raw" -C "$out"
cat "$out/guest.log"
[ "$(tail -1 "$out/guest.log")" = "ВСЁ СОВПАЛО" ]
