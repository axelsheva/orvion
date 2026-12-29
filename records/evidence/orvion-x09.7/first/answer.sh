#!/usr/bin/env bash
# bash answer.sh INPUT.jsonl OUTPUT.jsonl — собрать адаптер без сети и ответить на каждую строку.
# FIRST_WORK — папка сборки (CARGO_HOME и target). Без неё — временная папка системы.
set -euo pipefail
[ $# = 2 ] || { echo "нужно: bash answer.sh INPUT.jsonl OUTPUT.jsonl" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
work=${FIRST_WORK:-${TMPDIR:-/tmp}/orvion-x09.7-first}
mkdir -p "$work/cargo"
export CARGO_HOME=$work/cargo CARGO_TARGET_DIR=$work/target CARGO_NET_OFFLINE=true AWS_LC_SYS_USE_SYSTEM=0
printf '[source.crates-io]\nreplace-with = "saved"\n[source.saved]\nlocal-registry = "%s"\n' "$root/ci/crates" > "$CARGO_HOME/config.toml"
# rust-toolchain.toml проекта берётся по текущей папке.
input=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
output=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
cd "$here/adapter"
# --cfg test получает только сам бинарник: с ним у типов `format` есть имена полей образцов.
cargo rustc --quiet --release --locked --bin answer -- --cfg test -A explicit_builtin_cfgs_in_flags >&2
"$work/target/release/answer" "$input" "$output"
