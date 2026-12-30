#!/usr/bin/env bash
# Все серии orvion-6yc.51 одной командой, сети не касается:
#   bash repeat.sh <новая рабочая папка> <папка 100 файлов .crate> <копия Genoryn на b0bfd44db341>
# Нужны Python 3.11.4 или новее, Rust 1.100.1 и cc. Ответы сверяет с answers.txt.
# Пакеты, форк winterfell и модули прототипа готовит prepare.py задачи orvion-6yc.2.
set -euo pipefail
export LC_ALL=C RUSTUP_TOOLCHAIN=1.100.1 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
here=$(cd "$(dirname "$0")" && pwd)
python3 -I "$here/../orvion-6yc.2/prepare.py" "$1" "$2" "$3"
export CARGO_HOME="$1/cargo-home" CARGO_TARGET_DIR="$1/two/target"
cp -R "$here/code" "$1/two"
cd "$1/two"
rustc -V; [ "$(rustc -V | cut -d' ' -f2)" = 1.100.1 ]; rustc -vV | grep '^host'
cargo build --release --locked 2>&1 | tail -2
two="$1/two/target/release/two"
series() { "$two" run "$1"; "$two" restore "$1" 1000; "$two" restore "$1" 100000; }
series 1 > answers.txt
diff "$here/answers.txt" answers.txt
echo "ответы равны answers.txt: строк $(wc -l < answers.txt | tr -d ' ')"
# Другие входы дают те же ответы.
series 2 2> seed-2.log | diff "$here/answers.txt" -
echo "seed 2: те же ответы"
echo "ВСЁ СОВПАЛО"
