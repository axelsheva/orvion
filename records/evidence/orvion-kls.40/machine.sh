#!/usr/bin/env bash
# Чистая машина для агента, который повторяет сборку: machine.sh <папка> <порт>. Нужны KVM с вложенной виртуализацией и пакеты ci/vm.sh.
# Внутри только образ Ubuntu 24.04 и ключ входа: ни репозитория, ни Rust, ни подсказок. Остановка: kill "$(cat <папка>/pid)".
set -euo pipefail
vm=$1; port=$2
mkdir "$vm"; cd "$vm"
curl -fsS --retry 5 -o base.img https://cloud-images.ubuntu.com/releases/noble/release-20261213/ubuntu-24.04-server-cloudimg-amd64.img
echo "ce8aacfc51dca2628edf87901336f21d0443bb9961d8523e727f33d76c2c77e2  base.img" | sha256sum -c --quiet
ssh-keygen -q -t ed25519 -N '' -C machine -f key
printf 'instance-id: machine\nlocal-hostname: machine\n' > meta-data
printf '#cloud-config\nssh_authorized_keys:\n- %s\n' "$(cat key.pub)" > user-data
cloud-localds seed.iso user-data meta-data
qemu-img create -q -f qcow2 -b "$vm/base.img" -F qcow2 disk.qcow2 40G
qemu-system-x86_64 -machine q35 -accel kvm -cpu host -smp 6 -m 12G -display none -daemonize -pidfile "$vm/pid" \
  -drive "file=$vm/disk.qcow2,if=virtio,format=qcow2" -drive "file=$vm/seed.iso,if=virtio,format=raw,readonly=on" \
  -nic "user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:$port-:22"
