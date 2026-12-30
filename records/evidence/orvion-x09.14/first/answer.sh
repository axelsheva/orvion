#!/usr/bin/env bash
# bash answer.sh INPUT.jsonl OUTPUT.jsonl — собрать адаптер без сети и ответить на каждую строку.
# FIRST_WORK — папка сборки (CARGO_HOME и target). Без неё — временная папка системы.
# DEFECT=field, refusal, open или links — намеренная ошибка: сборка из копии в FIRST_WORK с одной изменённой строкой.
set -euo pipefail
[ $# = 2 ] || { echo "нужно: bash answer.sh INPUT.jsonl OUTPUT.jsonl" >&2; exit 2; }
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../../../.." && pwd)
work=${FIRST_WORK:-${TMPDIR:-/tmp}/orvion-x09.14-first}
mkdir -p "$work" && work=$(cd "$work" && pwd)
mkdir -p "$work/cargo"
export CARGO_HOME=$work/cargo CARGO_TARGET_DIR=$work/target CARGO_NET_OFFLINE=true AWS_LC_SYS_USE_SYSTEM=0
printf '[source.crates-io]\nreplace-with = "saved"\n[source.saved]\nlocal-registry = "%s"\n' "$root/ci/crates" > "$CARGO_HOME/config.toml"
# rust-toolchain.toml проекта берётся по текущей папке.
input=$(cd "$(dirname "$1")" && pwd)/$(basename "$1")
output=$(cd "$(dirname "$2")" && pwd)/$(basename "$2")
adapter=$here/adapter
if [ -n "${DEFECT:-}" ]; then
  source=wire.rs
  case $DEFECT in
    field) old='Json::Number(self.0)' new='Json::Number(self.0 + u64::from(self.0 == 25))' ;;
    refusal) old='Err(Refusal::Extra)' new='Err(Refusal::Cut)' ;;
    open) source=snapshot.rs old='(mut prepared, mut received) = (false, false)' new='(mut prepared, mut received) = (false, true)' ;;
    links) source=snapshot.rs old='value.record.record.seq != key.seq' new='value.record.record.seq < key.seq' ;;
    *) echo "неизвестный DEFECT: $DEFECT" >&2; exit 2 ;;
  esac
  copy=$work/defect-$DEFECT
  export CARGO_TARGET_DIR=$work/target-$DEFECT
  adapter=$copy/records/evidence/orvion-x09.14/first/adapter
  rm -rf "$copy"
  mkdir -p "$(dirname "$adapter")"
  cp -R "$root/crates" "$root/Cargo.toml" "$root/Cargo.lock" "$root/rust-toolchain.toml" "$copy/"
  cp -R "$here/adapter" "$adapter"
  file=$copy/crates/format/src/$source
  [ "$(grep -cF "$old" "$file")" = 1 ] || { echo "DEFECT=$DEFECT: строка не найдена ровно один раз" >&2; exit 1; }
  sed "s|$old|$new|" "$file" > "$file.new"
  mv "$file.new" "$file"
fi
cd "$adapter"
# --cfg test получает только сам бинарник: с ним у типов `format` есть имена полей образцов.
cargo rustc --quiet --release --locked -j 2 --bin answer -- --cfg test -A explicit_builtin_cfgs_in_flags >&2
"$CARGO_TARGET_DIR/release/answer" "$input" "$output"
