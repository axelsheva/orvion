#!/bin/bash
# Один окончательный замер диска Mac, правила R-6 задачи orvion-cbb. Рядом лежат mac.py, stand.py, calls.dylib и journal.
# Части measure и paced идут обе при любом итоге. Второй раз сценарий не запускается: прежний вывод мешает.
set -u
cd "$(dirname "$0")"
if [ -e out/measure.txt ] || [ -e out/paced.txt ]; then echo "СТОП: замер уже был" >&2; exit 2; fi
mkdir -p out
around() {
  echo "== $1, $(date -u +%FT%TZ)"
  diskutil info "$(df . | awk 'NR == 2 {print $1}')" | grep -E 'Device Location|Protocol|Solid State|File System Personality|FileVault' | sed 's/^ *//; s/  */ /g'
  df -h . | awk 'NR == 2 {print "занято " $5 ", свободно " $4}'
  pmset -g batt | head -1
  pmset -g therm | grep -v '^$'
  echo "Time Machine: $(tmutil status | grep Running | tr -d ' ;')"
}
around "до" > out/around.txt
grep -q 'Device Location: Internal' out/around.txt || { echo "СТОП: папка не на внутреннем диске" >&2; exit 2; }
( while :; do echo "$(date -u +%T) $(sysctl -n vm.loadavg)"; sleep 5; done ) > out/load.txt &
load=$!
trap 'kill $load 2> /dev/null' EXIT
for part in measure paced; do python3 mac.py $part; echo "код $part: $?" >> out/codes.txt; done
around "после" >> out/around.txt
cat out/codes.txt
