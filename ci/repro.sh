#!/usr/bin/env bash
# Повторная сборка без сети и манифест: docs/d2/a18-development.md#repro.
#   ci/repro.sh <пустая папка вывода> [none|stamp|net]  собирает HEAD в новой машине СБ1 без сетевого устройства
#   ci/repro.sh compare <вывод 1> <вывод 2>             сравнивает два вывода байт в байт
# Нужны Linux x86-64 с KVM, qemu-system-x86 и qemu-utils. Прав администратора не нужно.
# ORVION_IMAGE — сохранённый образ СБ1. ORVION_PACKAGES — папка файлов ci/packages.txt, пустую заполняет ci/vm.sh.
# ORVION_RUST — папка файлов ci/rust.txt: чего в ней нет, сценарий скачает. ORVION_DATE — дата внутри машины.
# stamp и net — намеренные ошибки: метка времени в t07 и сетевое устройство у машины.
set -euo pipefail
export LC_ALL=C

# Заявленные результаты сборки: пути в target/release, у библиотек внешних пакетов без хешей Cargo.
declared="build/aws-lc-rs/libaws_lc_rs.rlib build/aws-lc-sys/libaws_lc_sys.rlib build/once_cell/libonce_cell.rlib \
build/rustls-pki-types/librustls_pki_types.rlib build/rustls-webpki/libwebpki.rlib build/rustls/librustls.rlib \
build/subtle/libsubtle.rlib build/untrusted/libuntrusted.rlib build/zeroize/libzeroize.rlib \
libchain.rlib libeconomy.rlib libepoch.rlib libformat.rlib libintegration_tests.rlib libledger.rlib libnet.rlib libnode.rlib libsimulator.rlib libstore.rlib libtime.rlib \
libtypes.rlib libvotes.rlib p0 t07"
image_sha=ce8aacfc51dca2628edf87901336f21d0443bb9961d8523e727f33d76c2c77e2
channel_sha=5b7037aed7436905b9c8ebc5af92554df9e045408a294a8f08f216ff7687d273

stop() { echo "СТОП: $*" >&2; exit 1; }
field() { sed -n "s/^$2: //p" "$1"; }
rows() { grep -E '^[0-9a-f]{64} [0-9]+ ' "$1/manifest.txt"; }

compare() {
  [ $# = 2 ] || stop "compare: нужны две папки вывода"
  local a=$1 b=$2 d name names sum size rel failed=
  for d in "$a" "$b"; do
    [ "$(tail -1 "$d/build.log" 2> /dev/null)" = "СБОРКА ГОТОВА" ] || stop "$d: сборка не кончилась успехом"
    names=$(cd "$d/files" && find . -type f | sed 's|^\./||; s|/[0-9a-f]\{16\}/out/|/|; s|-[0-9a-f]\{16\}\.rlib$|.rlib|' | sort | tr '\n' ' ')
    [ "$names" = "$declared " ] || stop "$d: файлы не те, что заявлены: $names"
    [ "$(rows "$d" | wc -l)" -eq "$(wc -w <<< "$declared")" ] || stop "$d: в манифесте не все файлы"
    while read -r sum size rel; do
      [ "$(wc -c < "$d/files/$rel")" -eq "$size" ] && [ "$(sha256sum < "$d/files/$rel")" = "$sum  -" ] ||
        stop "$d: файл не совпал со своим манифестом: $rel"
    done < <(rows "$d")
    # Без паспорта сравнения «тот же прогон» и «тот же хост» ниже прошли бы на пустых строках.
    for name in "загрузка гостя" "загрузка хоста"; do
      [ -n "$(field "$d/passport.txt" "$name" 2> /dev/null)" ] || stop "$d: в паспорте нет строки «$name»"
    done
  done
  [ "$(field "$a/manifest.txt" commit)" = "$(field "$b/manifest.txt" commit)" ] || stop "разные commit"
  [ "$(field "$a/passport.txt" "загрузка гостя")" != "$(field "$b/passport.txt" "загрузка гостя")" ] ||
    stop "это один и тот же прогон"
  [ "$(field "$a/passport.txt" "загрузка хоста")" != "$(field "$b/passport.txt" "загрузка хоста")" ] ||
    stop "оба прогона с одного хоста"
  while read -r sum size rel; do
    if cmp -s "$a/files/$rel" "$b/files/$rel"; then echo "равны: $sum $size $rel"; else echo "РАЗНЫЕ: $rel"; failed=1; fi
  done < <(rows "$a")
  if cmp -s "$a/manifest.txt" "$b/manifest.txt"; then echo "равны: manifest.txt"; else echo "РАЗНЫЕ: manifest.txt"; failed=1; fi
  [ -z "$failed" ] || stop "сборка не воспроизводится"
  echo "ВСЁ СОВПАЛО"
}

[ "${1:-}" != compare ] || { shift; compare "$@"; exit; }

[ $# -ge 1 ] || stop "нужна папка вывода"
out=$1; defect=${2:-none}
case $defect in none | stamp | net) ;; *) stop "неизвестная ошибка" ;; esac
mkdir -p "$out"; [ -z "$(ls -A "$out")" ] || stop "папка вывода не пуста"
out=$(realpath "$out")
image=$(realpath "${ORVION_IMAGE:?задайте ORVION_IMAGE}")
packages=$(realpath "${ORVION_PACKAGES:?задайте ORVION_PACKAGES}")
rust=${ORVION_RUST:+$(realpath "$ORVION_RUST")}
cd "$(dirname "$0")/.."
[ -z "$(git status --porcelain -- ci)" ] || stop "ci/ отличается от HEAD: сценарий и списки берут из commit"
# Без KVM сборка не на настоящей машине: на эмулятор не переходят (A18, toolchain-real).
[ -r /dev/kvm ] && [ -w /dev/kvm ] || stop "нет доступа к KVM"

vm=$(mktemp -d)
trap 'rm -rf "$vm"' EXIT
rust=${rust:-$vm/rust}
commit=$(git rev-parse HEAD)
echo "$image_sha  $image" | sha256sum -c --quiet

# Входы готовят и сверяют здесь, а потом ещё раз в машине: сети там нет.
mkdir -p "$vm/in/debs" "$vm/in/rust" "$vm/seed"
git archive --format=tar -o "$vm/in/src.tar" "$commit"
git show "$commit:ci/packages.txt" > "$vm/in/packages.txt"
git show "$commit:ci/rust.txt" > "$vm/in/rust.txt"
while read -r _ file; do cp "$packages/$file" "$vm/in/debs/"; done < "$vm/in/packages.txt"
(cd "$vm/in/debs" && sha256sum -c --quiet --strict ../packages.txt) || stop "пакеты не совпали с ci/packages.txt"
while read -r _ file; do
  if [ ! -f "$rust/$file" ]; then
    mkdir -p "$rust/$(dirname "$file")"
    curl -fsS --retry 5 -o "$rust/$file.part" "https://static.rust-lang.org/$file"
    mv "$rust/$file.part" "$rust/$file"
    echo "скачано: $file, $(wc -c < "$rust/$file") байт"
  fi
  mkdir -p "$vm/in/rust/$(dirname "$file")"; cp "$rust/$file" "$vm/in/rust/$file"
done < "$vm/in/rust.txt"
(cd "$vm/in/rust" && sha256sum -c --quiet --strict ../rust.txt) || stop "файлы Rust не совпали с ci/rust.txt"
# ci/rust.txt сверяют с описанием канала, а описание — с суммой из A18.
channel=$vm/in/rust/dist/channel-rust-1.100.1.toml
echo "$channel_sha  $channel" | sha256sum -c --quiet
[ "$(wc -l < "$vm/in/rust.txt")" -eq 6 ] || stop "в ci/rust.txt не шесть файлов"
while read -r sum file; do
  [ "$file" = dist/channel-rust-1.100.1.toml ] ||
    grep -A1 -Fx "xz_url = \"https://static.rust-lang.org/$file\"" "$channel" | grep -qFx "xz_hash = \"$sum\"" ||
    stop "ci/rust.txt расходится с описанием канала: $file"
done < "$vm/in/rust.txt"

printf 'defect=%q\ncommit=%q\ndate=%q\nimage_sha=%q\nhost=%q\n' "$defect" "$commit" "${ORVION_DATE:-}" "$image_sha" \
  "$(sha256sum < /proc/sys/kernel/random/boot_id | cut -c1-12)" > "$vm/in/params"

cat > "$vm/in/guest.sh" <<'END'
set -euo pipefail
export LC_ALL=C HOME=/root PATH=/opt/rust/bin:/usr/sbin:/usr/bin:/sbin:/bin
stop() { echo "СТОП: $*"; exit 1; }
cd /tmp/in; . ./params
[ -z "$date" ] || date -s "$date" > /dev/null

# Сначала печатают и устройства, и пробу, потом решают: так видно, что проба умеет пройти.
network() {
  echo "== Сеть $1 сборки, дата в машине $(date -u +%F)"
  ip -o link; cat /proc/net/dev
  local url open=
  for url in https://static.rust-lang.org/ https://1.1.1.1/; do
    if curl -sS --max-time 10 -o /dev/null "$url"; then echo "проба $url: прошла"; open=1; else echo "проба $url: не прошла"; fi
  done
  [ "$(ls /sys/class/net)" = lo ] && [ -z "$open" ] || stop "у машины есть сеть: устройства $(ls /sys/class/net | tr '\n' ' ')"
  echo "сверено: устройство только lo, проба наружу не прошла"
}
network до

echo "== Пакеты и Rust"
(cd debs && sha256sum -c --quiet --strict ../packages.txt)
dpkg -i debs/*.deb > /tmp/dpkg.log || { cat /tmp/dpkg.log; stop "dpkg"; }
(cd rust && sha256sum -c --quiet --strict ../rust.txt)
for archive in rust/dist/*/*.tar.xz; do
  mkdir /tmp/unpack; tar -xf "$archive" -C /tmp/unpack
  /tmp/unpack/*/install.sh --prefix=/opt/rust > /dev/null; rm -rf /tmp/unpack
done
# rustup здесь нет, и rust-toolchain.toml никто не читает: версии сверяют сами (A18, toolchain).
[ "$(rustc -V)" = "rustc 1.100.1 (20ddd0171 2026-11-25)" ] || stop "версия rustc: $(rustc -V)"
[ "$(cargo -V)" = "cargo 1.100.1 (3acc79c0c 2026-11-05)" ] || stop "версия cargo: $(cargo -V)"
rustc -V; cargo -V

echo "== Сборка commit $commit"
# Пути одни и те же на каждой машине: они попадают в байты сборки.
mkdir -p /build/orvion /build/cargo
[ "$(git get-tar-commit-id < src.tar)" = "$commit" ] || stop "архив не того commit"
tar -xf src.tar -C /build/orvion
printf '[source.crates-io]\nreplace-with = "saved"\n[source.saved]\nlocal-registry = "/build/orvion/ci/crates"\n' > /build/cargo/config.toml
cd /build/orvion
if [ "$defect" = stamp ]; then
  echo "намеренная ошибка: метка времени в t07"
  printf 'fn main() {\n    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap();\n    println!("cargo::rustc-env=BUILD_STAMP={}", now.as_nanos());\n}\n' > crates/economy/build.rs
  sed -i 's|^fn main() -> io::Result<ExitCode> {$|&\n    eprint!("{}", env!("BUILD_STAMP"));|' crates/economy/src/bin/t07.rs
  grep -q BUILD_STAMP crates/economy/src/bin/t07.rs || stop "метка не внесена"
fi
chown -R ubuntu: /build
sudo -u ubuntu env -i PATH="$PATH" LC_ALL=C HOME=/home/ubuntu CARGO_HOME=/build/cargo CARGO_BUILD_JOBS=2 \
  AWS_LC_SYS_USE_SYSTEM=0 cargo build --workspace --release --frozen || stop "сборка"
network после

mkdir -p /tmp/out/files
cd target/release
cp p0 t07 lib{chain,economy,epoch,format,integration_tests,ledger,net,node,simulator,store,time,types,votes}.rlib /tmp/out/files/
for package in aws-lc-rs aws-lc-sys once_cell rustls rustls-pki-types rustls-webpki subtle untrusted zeroize; do
  found=(build/$package/*/out/lib*.rlib)
  [ ${#found[@]} = 1 ] && [ -f "${found[0]}" ] || stop "$package: нужен ровно один файл, есть ${found[*]}"
  cp --parents "${found[0]}" /tmp/out/files/
done
find . -type f -printf '%s %p\n' | sort -k2 > /tmp/out/release-files.txt
cd /build/orvion

# В манифесте нет ничего про этот прогон: у двух независимых сборщиков он равен байт в байт.
{
  echo "Orvion: манифест сборки. Это не выпуск: не подписан и не опубликован."
  [ "$defect" = none ] || echo "НАМЕРЕННАЯ ОШИБКА ($defect): исходники изменены, это не манифест commit."
  echo
  echo "репозиторий: https://github.com/axelsheva/orvion"
  echo "commit: $commit"
  echo "версия пакетов: $(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)"
  echo "цель: $(rustc -vV | sed -n 's/^host: //p')"
  echo "команда: cargo build --workspace --release --frozen"
  echo "среда: исходники /build/orvion, CARGO_HOME /build/cargo, Rust /opt/rust, пакеты ci/crates, LC_ALL=C, AWS_LC_SYS_USE_SYSTEM=0"
  echo "инструкция: docs/d2/a18-development.md#repro, сценарий ci/repro.sh"
  echo "rustc: $(rustc -V)"
  echo "cargo: $(cargo -V)"
  echo "cc: $(cc --version | sed -n 1p)"
  echo "ld: $(ld --version | sed -n 1p)"
  echo "образ, SHA-256: $image_sha"
  for file in ci/packages.txt ci/rust.txt Cargo.lock; do echo "$file, SHA-256: $(sha256sum < $file | cut -d' ' -f1)"; done
  echo
  echo "ограничения:"
  echo "- сборку повторяют только с этими путями, образом, пакетами и комплектом Rust, другие не проверяли;"
  echo "- нет программы узла, кошелька, Compute, CLI, панели, SDK и облачных компонентов;"
  echo "- p0 и t07 — программы проверки проекта, не программы для пользователя; библиотеки — промежуточные результаты;"
  echo "- сумма не заменяет подпись выпуска (docs/d3/a07-network.md#a07-3)."
  echo
  echo "файлы: SHA-256, байты, путь в target/release"
  cd /tmp/out/files
  find . -type f | sed 's|^\./||' | sort | while read -r file; do
    echo "$(sha256sum < "$file" | cut -d' ' -f1) $(wc -c < "$file") $file"
  done
} > /tmp/out/manifest.txt

{
  echo "дата в машине: $(date -u +%FT%TZ)"
  echo "загрузка гостя: $(sha256sum < /proc/sys/kernel/random/boot_id | cut -c1-12)"
  echo "загрузка хоста: $host"
  echo "система: $(sed -n 's/^PRETTY_NAME=//p' /etc/os-release | tr -d '"'), ядро $(uname -r)"
  lscpu | grep 'Model name'
  echo "ядер: $(nproc)"; free -m | sed -n 2p
  echo "пакетов $(dpkg-query -W | wc -l), SHA-256 списка $(dpkg-query -W | sha256sum | cut -d' ' -f1)"
} > /tmp/out/passport.txt
echo "СБОРКА ГОТОВА"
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
  bash /tmp/in/guest.sh 2>&1 | tee /tmp/out/build.log > /dev/ttyS0
  tar -cf /dev/disk/by-id/virtio-orvout -C /tmp/out .
  sync
  poweroff
END
echo 'instance-id: orvion-repro' > "$vm/seed/meta-data"
tar -C "$vm/in" -cf "$vm/in.tar" .
qemu-img create -q -f qcow2 -b "$image" -F qcow2 "$vm/disk.qcow2" 20G
truncate -s 1G "$vm/out.raw"

# Сетевого устройства у машины нет. Исходные данные и результат идут через диски, ssh не нужен.
nic=(-nic none); [ "$defect" != net ] || nic=(-nic user,model=virtio-net-pci)
qemu=(qemu-system-x86_64 -machine q35 -accel kvm -cpu host -smp 4 -m 8G -display none -monitor none
  -serial "file:$out/console.log"
  -drive "file=$vm/disk.qcow2,if=none,id=root,format=qcow2" -device virtio-blk-pci,drive=root,bootindex=1
  -blockdev "driver=vvfat,node-name=seed,dir=$vm/seed,label=cidata,read-only=on" -device virtio-blk-pci,drive=seed
  -drive "file=$vm/in.tar,if=none,id=in,format=raw,readonly=on" -device virtio-blk-pci,drive=in,serial=orvin
  -drive "file=$vm/out.raw,if=none,id=out,format=raw" -device virtio-blk-pci,drive=out,serial=orvout
  "${nic[@]}")
printf '%s\n' "${qemu[*]}" | sed "s|$vm/||g; s|$out/||g" > "$out/qemu.txt"
# qemu в переднем плане: прерванный сценарий не оставляет машину работать.
timeout --foreground 3600 "${qemu[@]}" || stop "машина не завершилась сама, см. console.log в папке вывода"
tar -xf "$vm/out.raw" -C "$out"
[ "$(tail -1 "$out/build.log" 2> /dev/null)" = "СБОРКА ГОТОВА" ] || {
  tail -30 "$out/build.log" 2> /dev/null || tail -30 "$out/console.log"
  stop "сборка не кончилась успехом"
}
cat "$out/manifest.txt"
echo "СБОРКА ГОТОВА"
