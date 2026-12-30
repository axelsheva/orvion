#!/usr/bin/env bash
# Машина СБ1 (docs/d2/a18-development.md#toolchain) для одной проверки: ci/vm.sh [ошибка]. Проверяет HEAD этой копии.
# Нужны Linux x86-64 с KVM, qemu-system-x86, qemu-utils, cloud-image-utils. Прав администратора не нужно.
# ORVION_IMAGE — путь к сохранённому образу, если не хотите скачивать его. ORVION_PORT — свой порт для второй машины рядом.
# ORVION_PACKAGES — папка файлов пакетов (A18, linker). Пустую сценарий заполнит, с файлами сервер снимков не нужен.
# Диск машины лежит в TMPDIR, обычно это /tmp, и растёт до 3 ГБ. Если места нет, команды внутри машины падают
# с «Input/output error». Тогда задайте TMPDIR на диске, где место есть.
set -euo pipefail
defect=${1:-none}
case $defect in none|format|warning|test|edge|notest|function|case|filter|lock|stale|external|feature|crate|channel|version) ;; *) echo "неизвестная ошибка" >&2; exit 2 ;; esac
image_url=https://cloud-images.ubuntu.com/releases/noble/release-20261213/ubuntu-24.04-server-cloudimg-amd64.img
image_sha=ce8aacfc51dca2628edf87901336f21d0443bb9961d8523e727f33d76c2c77e2
port=${ORVION_PORT:-2223}
cd "$(dirname "$0")/.."
# Без KVM проверка не настоящая: на программный эмулятор не переходят (A18, toolchain-real).
[ -r /dev/kvm ] && [ -w /dev/kvm ] || { echo "СТОП: нет доступа к KVM" >&2; exit 1; }

vm=$(mktemp -d)
trap '[ ! -s "$vm/pid" ] || kill "$(cat "$vm/pid")" 2> /dev/null; rm -rf "$vm"' EXIT
image=${ORVION_IMAGE:-$vm/base.img}
[ -n "${ORVION_IMAGE:-}" ] || curl -fsS --retry 5 --retry-all-errors -o "$image" "$image_url"
echo "$image_sha  $image" | sha256sum -c --quiet
echo "сверено: SHA-256 образа: $image_sha"

saved=  # имена сохранённых файлов пакетов; пусто — пакеты берут из снимка
if [ -n "${ORVION_PACKAGES:-}" ]; then
  [ -d "$ORVION_PACKAGES" ] || { echo "СТОП: ORVION_PACKAGES не называет папку" >&2; exit 1; }
  # Сначала cd: знаки [ ] * ? в пути папки не должны стать шаблоном.
  if (cd "$ORVION_PACKAGES" && compgen -G '*.deb' > /dev/null); then
    list=$(git show HEAD:ci/packages.txt)
    (cd "$ORVION_PACKAGES" && sha256sum -c --quiet --strict) <<< "$list" ||
      { echo "СТОП: файлы пакетов не совпали с ci/packages.txt: верните нужные файлы или очистите папку" >&2; exit 1; }
    saved=$(awk '{print $2}' <<< "$list")
    echo "сверено: SHA-256 файлов пакетов: $(wc -l <<< "$list")"
  fi
fi
if [ -n "$saved" ]; then
  echo "пакеты: из сохранённых файлов, сервер снимков не нужен"
else
  echo "пакеты: из снимка архива${ORVION_PACKAGES:+, файлы будут сохранены в ORVION_PACKAGES}"
fi

ssh-keygen -q -t ed25519 -N '' -f "$vm/key"
echo 'instance-id: orvion-ci' > "$vm/meta-data"
cat > "$vm/user-data" <<END
#cloud-config
package_update: false
package_upgrade: false
bootcmd:
- [systemctl, mask, --now, apt-daily.timer, apt-daily-upgrade.timer, apt-daily.service, apt-daily-upgrade.service, unattended-upgrades.service, snapd.service, snapd.socket]
ssh_authorized_keys:
- $(cat "$vm/key.pub")
END
cloud-localds "$vm/seed.iso" "$vm/user-data" "$vm/meta-data"
qemu-img create -q -f qcow2 -b "$(realpath "$image")" -F qcow2 "$vm/disk.qcow2" 20G
qemu-system-x86_64 -machine q35 -accel kvm -cpu host -smp 4 -m 8G -display none -daemonize -pidfile "$vm/pid" \
  -drive "file=$vm/disk.qcow2,if=virtio,format=qcow2" -drive "file=$vm/seed.iso,if=virtio,format=raw,readonly=on" \
  -nic "user,model=virtio-net-pci,hostfwd=tcp:127.0.0.1:$port-:22"

options=(-o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR -o ConnectTimeout=5 -i "$vm/key")
guest() { ssh -p $port "${options[@]}" ubuntu@127.0.0.1 "$@"; }
for _ in $(seq 60); do guest true < /dev/null 2> /dev/null && break; sleep 2; done
guest cloud-init status --wait < /dev/null

echo "== Пакеты и Rust"
# Только файлы из списка: лишние в папке в машину не попадают.
[ -z "$saved" ] || tar -C "$ORVION_PACKAGES" -chf - $saved | guest 'mkdir debs && tar -C debs -xf -'
# Ещё раз уже в машине: папку на диске могли изменить после первой сверки.
[ -z "$saved" ] || guest 'cd debs && sha256sum -c --quiet --strict' <<< "$list"
guest 'cat > setup.sh' <<'END'
set -euo pipefail
snapshot=20261213T000000Z
export DEBIAN_FRONTEND=noninteractive
if [ -d debs ]; then
  sudo -E dpkg -i debs/*.deb  # у dpkg нет сети, а неполный список даёт ошибку зависимости
else
  sudo apt-get update -q -o Acquire::Retries=5 --snapshot $snapshot
  sudo -E apt-get install -yq -o Acquire::Retries=5 --no-install-recommends --snapshot $snapshot \
    gcc=4:13.2.0-7ubuntu1 gcc-13=13.3.0-6ubuntu2~24.04.2 binutils=2.42-4ubuntu2.11 libc6-dev=2.39-0ubuntu8.13
fi
curl -fsS --retry 5 https://static.rust-lang.org/dist/channel-rust-1.100.1.toml -o channel.toml
echo '5b7037aed7436905b9c8ebc5af92554df9e045408a294a8f08f216ff7687d273  channel.toml' | sha256sum -c
curl -fsS --retry 5 https://static.rust-lang.org/rustup/rustup-init.sh -o rustup-init.sh
sh rustup-init.sh -y --profile minimal --default-toolchain 1.100.1 -c clippy -c rustfmt
END
guest 'bash setup.sh > setup.log 2>&1 || { tail -40 setup.log; exit 1; }; grep channel.toml setup.log' < /dev/null
if [ -n "${ORVION_PACKAGES:-}" ] && [ -z "$saved" ]; then
  # apt-get оставляет скачанные файлы в своём кэше.
  guest 'cd /var/cache/apt/archives && tar -cf - *.deb' < /dev/null | tar -C "$ORVION_PACKAGES" -xf -
  echo "файлы пакетов сохранены в ORVION_PACKAGES"
  # Не остановка: после смены снимка список создают из этих файлов.
  (export LC_ALL=C; cd "$ORVION_PACKAGES" && sha256sum *.deb) | diff <(git show HEAD:ci/packages.txt) - ||
    echo "ВНИМАНИЕ: сохранённые файлы расходятся с ci/packages.txt (A18, linker)" >&2
fi

git bundle create -q "$vm/orvion.bundle" HEAD
git show HEAD:ci/check.sh > "$vm/check.sh"
scp -q -P $port "${options[@]}" "$vm/orvion.bundle" "$vm/check.sh" ubuntu@127.0.0.1:
# Нужны и код 0, и последняя строка: обрыв связи не должен стать успехом.
guest "bash check.sh orvion.bundle $(git rev-parse HEAD) $defect" < /dev/null | tee "$vm/log"
[ "$(tail -1 "$vm/log")" = "ВСЁ СОВПАЛО" ]
