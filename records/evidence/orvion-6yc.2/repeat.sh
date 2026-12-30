#!/usr/bin/env bash
# Все серии orvion-6yc.2 одной командой, сети не касается:
#   bash repeat.sh <новая рабочая папка> <папка 100 файлов .crate> <копия Genoryn на b0bfd44db341>
# Нужны Python 3.11.4 или новее, Rust 1.100.1 и cc. Ответы сверяет с answers.txt.
set -euo pipefail
export LC_ALL=C RUSTUP_TOOLCHAIN=1.100.1 CARGO_NET_OFFLINE=true CARGO_BUILD_JOBS=${CARGO_BUILD_JOBS:-2}
here=$(cd "$(dirname "$0")" && pwd)
python3 -I "$here/prepare.py" "$1" "$2" "$3"
export CARGO_HOME="$1/cargo-home"
cd "$1/code"
rustc -V; [ "$(rustc -V | cut -d' ' -f2)" = 1.100.1 ]; rustc -vV | grep '^host'
cargo build --release --locked --workspace 2>&1 | tail -2
target/release/roots
target/release/prototype run 1 > answers.txt
diff "$here/answers.txt" answers.txt
echo "ответы равны answers.txt: строк $(wc -l < answers.txt | tr -d ' ')"
# Другие входы дают те же ответы и номера строк.
target/release/prototype run 2 2> seed-2.log | diff "$here/answers.txt" -
echo "seed 2: те же ответы"
# Сборка с panic = abort обязана не собраться именно по нашей причине.
if cargo rustc --release --locked -p prototype -- -C panic=abort > abort.log 2>&1; then echo "СТОП: panic = abort собрался"; exit 1; fi
grep -q 'panic = abort запрещён' abort.log
echo "panic = abort: сборка отказана"
echo "ВСЁ СОВПАЛО"
