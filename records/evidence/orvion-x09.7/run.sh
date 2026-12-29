#!/bin/bash
# Повтор проверки ДП-07 для сертификата и журнала: bash run.sh РАБОЧАЯ_ПАПКА
# Нужны python3 3.11, openssl 3.5 или новее и cargo проекта; сеть не нужна.
set -euo pipefail
work=$(mkdir -p "${1:?рабочая папка}" && cd "$1" && pwd)
cd "$(dirname "$0")"
export FIRST_WORK="$work/build" PYTHONDONTWRITEBYTECODE=1

(cd second && python3 -m unittest -q test_second)
(cd first && python3 half1.py "$work/half1.jsonl")
python3 second/half2.py "$work/half2.jsonl" "$work/half2-meant.jsonl"
for half in half1 half2; do
  bash first/answer.sh "$work/$half.jsonl" "$work/$half-first.jsonl"
  python3 second/second.py "$work/$half.jsonl" "$work/$half-second.jsonl"
  echo "== $half"
  extra=""; [ "$half" = half2 ] && extra="$work/coverage.tsv"
  python3 compare.py "$work/$half.jsonl" "$work/$half-first.jsonl" "$work/$half-second.jsonl" $extra
done
cmp coverage.tsv "$work/coverage.tsv"
echo "== назначенные ответы"
for who in first second; do
  python3 second/assigned.py "$work/half1-$who.jsonl" "$work/half2-$who.jsonl" "$work/half2-meant.jsonl"
done
echo "== опубликованные ответы"
(cd second && python3 published.py)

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
spoil() {
  python3 - "$1" "$2" second/second.py "$work/spoiled.py" <<'PY'
import sys
old, new, source, target = sys.argv[1:]
text = open(source, encoding="utf-8").read()
if text.count(old) != 1:
    sys.exit("СТОП: нет ровно одной строки для ошибки: " + old)
open(target, "w", encoding="utf-8").write(text.replace(old, new))
PY
  for half in half1 half2; do python3 "$work/spoiled.py" "$work/$half.jsonl" "$work/spoiled-$half.jsonl"; done
}
echo "== намеренные ошибки"
spoil '2: "Standard"' '2: "Standart"'
one=$(different half1 "$work/half1-first.jsonl" "$work/spoiled-half1.jsonl")
two=$(different half2 "$work/half2-first.jsonl" "$work/spoiled-half2.jsonl")
caught "вторая программа, поле" "$one" "$two"
spoil 'raise Refusal("лишнее")
    return value' 'raise Refusal("обрыв")
    return value'
one=$(different half1 "$work/half1-first.jsonl" "$work/spoiled-half1.jsonl")
two=$(different half2 "$work/half2-first.jsonl" "$work/spoiled-half2.jsonl")
caught "вторая программа, отказ" "$one" "$two"
for defect in field refusal; do
  for half in half1 half2; do
    DEFECT=$defect bash first/answer.sh "$work/$half.jsonl" "$work/spoiled-$half.jsonl"
  done
  one=$(different half1 "$work/spoiled-half1.jsonl" "$work/half1-second.jsonl")
  two=$(different half2 "$work/spoiled-half2.jsonl" "$work/half2-second.jsonl")
  caught "первая программа, $defect" "$one" "$two"
done

echo "== суммы SHA-256"
(cd "$work" && shasum -a 256 half1.jsonl half1-first.jsonl half1-second.jsonl half2.jsonl half2-first.jsonl half2-second.jsonl)
