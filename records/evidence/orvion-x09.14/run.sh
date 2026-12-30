#!/bin/bash
# Повтор проверки ДП-07 для сообщений сети и записей реестра: bash run.sh РАБОЧАЯ_ПАПКА
# Нужны python3 3.11, openssl 3.5 или новее и cargo проекта; сеть не нужна. Папке нужно около 1 ГБ.
set -euo pipefail
work=$(mkdir -p "${1:?рабочая папка}" && cd "$1" && pwd)
cd "$(dirname "$0")"
export FIRST_WORK="$work/build" PYTHONDONTWRITEBYTECODE=1

python3 first/half1.py "$work/half1.jsonl"
python3 second/half2.py "$work/half2.jsonl" "$work/half2-meant.jsonl"
for half in half1 half2; do
  bash first/answer.sh "$work/$half.jsonl" "$work/$half-first.jsonl"
  python3 second/net.py "$work/$half.jsonl" "$work/$half-second.jsonl"
  echo "== $half"
  extra=""; [ "$half" = half2 ] && extra="$work/coverage.tsv"
  python3 compare.py "$work/$half.jsonl" "$work/$half-first.jsonl" "$work/$half-second.jsonl" $extra
done
cmp coverage.tsv "$work/coverage.tsv"

echo "== назначенные и задуманные ответы половины 2"
for who in first second; do
  python3 second/assigned.py "$work/half2-$who.jsonl" "$work/half2-meant.jsonl"
done

# Намеренная ошибка в каждой программе: сравнение обязано её поймать хотя бы на одной половине.
# Ответы испорченной программы сравнивают с ответами другой, не испорченной.
different() {
  python3 compare.py "$work/$1.jsonl" "$2" "$3" > "$work/defect.txt" && { echo 0; return; }
  grep -q '^всего' "$work/defect.txt" || { echo "СТОП: сравнение не прошло: $2" >&2; exit 1; }
  sed -n 's/^всего .*различных \([0-9]*\)$/\1/p' "$work/defect.txt"
}
caught() {
  [ $(($2 + $3)) -gt 0 ] || { echo "СТОП: намеренная ошибка не поймана: $1"; exit 1; }
  echo "поймана: $1 — различий: половина 1 — $2, половина 2 — $3"
}
spoil() { # старое новое: копия второй программы с одной изменённой строкой net.py
  rm -rf "$work/spoiled" && mkdir -p "$work/spoiled" && cp second/second.py second/net.py "$work/spoiled/"
  python3 - "$1" "$2" "$work/spoiled/net.py" <<'PY'
import sys
old, new, target = sys.argv[1:]
text = open(target, encoding="utf-8").read()
if text.count(old) != 1:
    sys.exit("СТОП: нет ровно одной строки для ошибки: " + old)
open(target, "w", encoding="utf-8").write(text.replace(old, new))
PY
  for half in half1 half2; do python3 "$work/spoiled/net.py" "$work/$half.jsonl" "$work/spoiled-$half.jsonl"; done
}
second_defect() {
  spoil "$2" "$3"
  one=$(different half1 "$work/half1-first.jsonl" "$work/spoiled-half1.jsonl")
  two=$(different half2 "$work/half2-first.jsonl" "$work/spoiled-half2.jsonl")
  caught "вторая программа, $1" "$one" "$two"
}
echo "== намеренные ошибки"
second_defect поле '1: "приветствие"' '1: "приветствия"'
second_defect отказ 'open_messages):
            raise Refusal("порядок")' 'open_messages):
            raise Refusal("связь")'
for defect in field refusal; do
  for half in half1 half2; do
    DEFECT=$defect bash first/answer.sh "$work/$half.jsonl" "$work/spoiled-$half.jsonl"
  done
  one=$(different half1 "$work/spoiled-half1.jsonl" "$work/half1-second.jsonl")
  two=$(different half2 "$work/spoiled-half2.jsonl" "$work/half2-second.jsonl")
  caught "первая программа, $defect" "$one" "$two"
done

echo "== суммы SHA-256 против sums.txt"
# Семь строк сумм: пропавшая пара или другой ответ меняют сумму, а пропавшая строка — число строк.
grep -v '^#' sums.txt > "$work/sums"
[ "$(wc -l < "$work/sums")" -eq 7 ] || { echo "СТОП: в sums.txt не семь сумм" >&2; exit 1; }
(cd "$work" && shasum -a 256 -c sums)
