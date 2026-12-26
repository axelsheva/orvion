#!/usr/bin/env bash
# Внешняя машина для агента, который повторяет сборку: machine.sh <папка> <порт>. Нужны KVM с вложенной виртуализацией и пакеты ci/vm.sh.
# Внутри Debian 13 и ключ входа: ни репозитория, ни образа СБ1, ни Rust, ни QEMU. Машину СБ1 агент поднимает в ней сам.
# Имя пользователя ubuntu — чтобы launch.sh и shell.py из orvion-kls.40 работали без изменений. Остановка: kill "$(cat <папка>/pid)".
set -euo pipefail
vm=$1; port=$2
mkdir "$vm"; cd "$vm"
curl -fsSL --retry 5 -o base.qcow2 https://cloud.debian.org/images/cloud/trixie/20261217-2695/debian-13-generic-amd64-20261217-2695.qcow2
echo "9f1a8c1fbca490070086a4c815400a9e6da6815aabe14cc855f295177feb51b4d24eb88beeafcd8979231f7b0571b03cea264aa4a1c4eb8e18fcbcf8fb953c96  base.qcow2" | sha512sum -c --quiet
ssh-keygen -q -t ed25519 -N '' -C machine -f key
printf 'instance-id: machine\nlocal-hostname: machine\n' > meta-data
cat > user-data <<END
#cloud-config
users:
- name: ubuntu
  shell: /bin/bash
  sudo: ALL=(ALL) NOPASSWD:ALL
  ssh_authorized_keys:
  - $(cat key.pub)
END
cloud-localds seed.iso user-data meta-data
qemu-img create -q -f qcow2 -b "$vm/base.qcow2" -F qcow2 disk.qcow2 40G
qemu-system-x86_64 -machine q35 -accel kvm -cpu host -smp 6 -m 12G -display none -daemonize -pidfile "$vm/pid" \
  -drive "file=$vm/disk.qcow2,if=virtio,format=qcow2" -drive "file=$vm/seed.iso,if=virtio,format=raw,readonly=on" \
  -nic "user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:$port-:22"
