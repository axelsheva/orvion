#!/bin/bash
# Повтор проверки ДП-07 для сертификата и журнала: bash run.sh РАБОЧАЯ_ПАПКА
# Нужны python3 3.11, openssl 3.5 или новее и cargo проекта; сеть не нужна.
set -euo pipefail
work=$(mkdir -p "${1:?рабочая папка}" && cd "$1" && pwd)
cd "$(dirname "$0")"
export FIRST_WORK="$work/build" PYTHONDONTWRITEBYTECODE=1

(cd second && python3 -m unittest -q test_second)
(cd first && python3 half1.py "$work/half1.jsonl")
python3 second/half2.py "$work/half2.jsonl"
for half in half1 half2; do
  bash first/answer.sh "$work/$half.jsonl" "$work/$half-first.jsonl"
  python3 second/second.py "$work/$half.jsonl" "$work/$half-second.jsonl"
  echo "== $half"
  extra=""; [ "$half" = half2 ] && extra="$work/coverage.tsv"
  python3 compare.py "$work/$half.jsonl" "$work/$half-first.jsonl" "$work/$half-second.jsonl" $extra
done
cmp coverage.tsv "$work/coverage.tsv"
echo "== опубликованные ответы"
(cd second && python3 published.py)

# Намеренная ошибка в каждой программе: сравнение обязано её поймать.
caught() {
  if python3 compare.py "$work/half2.jsonl" "$work/$1" "$work/$2" > "$work/defect.txt"; then
    echo "СТОП: намеренная ошибка не поймана: $3"; exit 1
  fi
  echo "поймана: $3 — $(grep '^всего' "$work/defect.txt")"
}
spoil() {
  grep -qF "$1" second/second.py || { echo "СТОП: нет строки для ошибки: $1"; exit 1; }
  python3 - "$1" "$2" second/second.py "$work/spoiled.py" <<'PY'
import sys
old, new, source, target = sys.argv[1:]
text = open(source, encoding="utf-8").read()
open(target, "w", encoding="utf-8").write(text.replace(old, new, 1))
PY
  python3 "$work/spoiled.py" "$work/half2.jsonl" "$work/spoiled.jsonl"
}
echo "== намеренные ошибки"
spoil '2: "Standard"' '2: "Standart"'
caught half2-first.jsonl spoiled.jsonl "вторая программа, поле"
spoil 'raise Refusal("лишнее")' 'raise Refusal("обрыв")'
caught half2-first.jsonl spoiled.jsonl "вторая программа, отказ"
for defect in field refusal; do
  DEFECT=$defect bash first/answer.sh "$work/half2.jsonl" "$work/spoiled.jsonl"
  caught spoiled.jsonl half2-second.jsonl "первая программа, $defect"
done

echo "== суммы SHA-256"
(cd "$work" && shasum -a 256 half1.jsonl half1-first.jsonl half1-second.jsonl half2.jsonl half2-first.jsonl half2-second.jsonl)
