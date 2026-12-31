#!/usr/bin/env bash
# Все серии orvion-6yc.48 одной командой, сети не касается:
#   bash repeat.sh <новая рабочая папка> <папка 100 файлов .crate> <папка 17 файлов .crate> <копия Genoryn на b0bfd44db341>
# Нужны Python 3.11.4 или новее, Rust 1.100.1 и cc. Ответы сверяет с answers.txt.
# Прежние пакеты и модули прототипа готовит prepare.py задачи orvion-6yc.2, модель двух комитетов — код orvion-6yc.51.
set -euo pipefail
export LC_ALL=C RUSTUP_TOOLCHAIN=1.100.1 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
here=$(cd "$(dirname "$0")" && pwd)
python3 -I "$here/../orvion-6yc.2/prepare.py" "$1" "$2" "$4"
python3 -I "$here/vendor.py" "$1" "$3"
export CARGO_HOME="$1/cargo-home" CARGO_TARGET_DIR="$1/bid/target"
cp -R "$here/../orvion-6yc.51/code" "$1/two"
cp -R "$here/code" "$1/bid"
cd "$1/bid"
rustc -V; [ "$(rustc -V | cut -d' ' -f2)" = 1.100.1 ]; rustc -vV | grep '^host'
cargo build --release --locked 2>&1 | tail -2
bid="$1/bid/target/release/bid"
{ "$bid" run 1; "$bid" bits 1 2000; } > answers.txt
diff "$here/answers.txt" answers.txt
echo "ответы, суммы доказательств и вердикты равны answers.txt: строк $(wc -l < answers.txt | tr -d ' ')"
# Другие входы: доказательства другие, ответы те же.
{ "$bid" run 2; "$bid" bits 2 2000; } | sed 's/, SHA-256 .*//' > seed-2.txt
sed 's/, SHA-256 .*//' "$here/answers.txt" | diff - seed-2.txt
echo "seed 2: те же ответы"
echo "ВСЁ СОВПАЛО"
