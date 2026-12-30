#!/usr/bin/env bash
# Отрицательные случаи сравнения (AC-2): controls.sh <вывод A> <вывод B с другого хоста> <второй прогон хоста A>.
# Каждый случай обязан дать отказ. Испорченные копии лежат во временной папке.
set -u
a=$(realpath "$1") b=$(realpath "$2") same_host=$(realpath "$3")
repo=$(cd "$(dirname "$0")/../../.." && pwd)
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
failed=0

expect() {
  local name=$1 text code=0
  shift
  text=$(bash "$repo/ci/repro.sh" compare "$@" 2>&1) || code=$?
  echo "== $name: код $code"
  grep -E 'СТОП|РАЗНЫЕ|ВСЁ' <<< "$text" | sed "s|$t/||g; s|$a|A|g; s|$b|B|g; s|$same_host|A2|g"
  [ "$code" != 0 ] || { echo "НЕ ПОЙМАНО"; failed=1; }
}

cp -R "$b" "$t/missing"; rm "$t/missing/files/t07"
cp -R "$b" "$t/extra"; : > "$t/extra/files/extra"
mkdir "$t/empty"
cp -R "$b" "$t/byte"; printf x >> "$t/byte/files/p0"
expect "нет файла" "$a" "$t/missing"
expect "лишний файл" "$a" "$t/extra"
expect "пустая папка" "$a" "$t/empty"
expect "изменён байт" "$a" "$t/byte"
expect "один и тот же прогон дважды" "$a" "$a"
expect "два прогона с одного хоста" "$a" "$same_host"
[ "$failed" = 0 ] && echo "ВСЕ ОТКАЗЫ ПОЛУЧЕНЫ"
