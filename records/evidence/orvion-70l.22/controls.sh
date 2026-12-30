#!/usr/bin/env bash
# Отрицательные случаи сравнения (AC-2): controls.sh <вывод A> <вывод B с другого хоста> <второй прогон хоста A>.
# Сначала годная пара обязана пройти, затем каждый случай — дать отказ по своей причине.
# Испорченные копии лежат во временной папке.
set -euo pipefail
a=$(realpath "$1"); b=$(realpath "$2"); same_host=$(realpath "$3")
repo=$(cd "$(dirname "$0")/../../.." && pwd)
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
failed=0

expect() {
  local name=$1 reason=$2 text code=0
  shift 2
  text=$(bash "$repo/ci/repro.sh" compare "$@" 2>&1) || code=$?
  echo "== $name: код $code"
  { grep -E 'СТОП|РАЗНЫЕ|ВСЁ' <<< "$text" || true; } | sed "s|$t/||g; s|$a|A|g; s|$b|B|g; s|$same_host|A2|g"
  [ "$code" != 0 ] && grep -qF "$reason" <<< "$text" || { echo "НЕ ПОЙМАНО: ждали «$reason»"; failed=1; }
}

bash "$repo/ci/repro.sh" compare "$a" "$b" > /dev/null || { echo "СТОП: годная пара не прошла сравнение"; exit 1; }
echo "== годная пара: код 0"

cp -R "$b" "$t/missing"; rm "$t/missing/files/t07"
cp -R "$b" "$t/extra"; : > "$t/extra/files/extra"
mkdir "$t/empty"
cp -R "$b" "$t/byte"; printf x >> "$t/byte/files/p0"
cp -R "$b" "$t/nopassport"; rm "$t/nopassport/passport.txt"
expect "нет файла" "файлы не те" "$a" "$t/missing"
expect "лишний файл" "файлы не те" "$a" "$t/extra"
expect "пустая папка" "сборка не кончилась успехом" "$a" "$t/empty"
expect "изменён байт" "не совпал со своим манифестом" "$a" "$t/byte"
expect "нет паспорта" "в паспорте нет строки" "$a" "$t/nopassport"
expect "один и тот же прогон дважды" "один и тот же прогон" "$a" "$a"
expect "два прогона с одного хоста" "с одного хоста" "$a" "$same_host"
[ "$failed" = 0 ] && echo "ВСЕ ОТКАЗЫ ПОЛУЧЕНЫ"
