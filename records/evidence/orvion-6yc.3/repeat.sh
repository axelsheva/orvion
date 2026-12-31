#!/usr/bin/env bash
# Опыт orvion-6yc.3 одной командой, сети не касается:
#   bash repeat.sh <новая рабочая папка> <папка 100 файлов .crate> <копия Genoryn на b0bfd44db341> [процессов]
# Нужны Python 3.11.4 или новее, Rust 1.100.1 и cc. Числа случайны: сравнивать выводы с папкой runs, а не байты.
set -euo pipefail
export LC_ALL=C.UTF-8 PYTHONUTF8=1 RUSTUP_TOOLCHAIN=1.100.1 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
here=$(cd "$(dirname "$0")" && pwd)
python3 -I "$here/../orvion-6yc.2/prepare.py" "$1" "$2" "$3"
export CARGO_HOME="$1/cargo-home" CARGO_TARGET_DIR="$1/target"
cp -R "$here/../orvion-6yc.51/code" "$1/two"
cp -R "$here/code" "$1/lengths"
cd "$1/lengths"
[ "$(rustc -V | cut -d' ' -f2)" = 1.100.1 ]; rustc -vV | grep '^host'
cargo build --release --locked 2>&1 | tail -1
python3 -I "$here/check.py" --faults
python3 -I "$here/check.py" "$1/target/release/lengths" "${4:-4}"
echo "ОПЫТ ЗАКОНЧЕН"
