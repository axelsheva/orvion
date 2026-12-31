#!/usr/bin/env bash
# Повтор серий orvion-6yc.2, orvion-6yc.51 и orvion-6yc.48 на Linux x86-64, в новой гостевой машине СБ1 без сети:
#   ORVION_IMAGE=<образ> ORVION_PACKAGES=<папка .deb> ORVION_RUST=<папка комплекта> \
#     bash linux.sh <новая папка вывода> <папка всех 117 файлов .crate> <копия Genoryn на b0bfd44db341>
# Машину создаёт vm.sh задачи orvion-6yc.2. Он зовёт repeat.sh из своей папки, поэтому здесь папка собрана из трёх задач.
# После серий — 40 seed по 500 порченых бит, orvion-6yc.52. Код 0 и последняя строка «ВСЁ СОВПАЛО»: всё совпало.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
stage=$(mktemp -d); trap 'rm -rf "$stage"' EXIT
all=$stage/records/evidence/all
mkdir -p "$all"
cp -R "$here/../../../ci" "$stage/ci"
cp "$here/../orvion-6yc.2/vm.sh" "$here/../orvion-6yc.2/sources.tsv" "$all/"
cp -R "$here/../orvion-6yc.2" "$here/../orvion-6yc.51" "$here" "$all/"
cat > "$all/repeat.sh" <<'END'
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
mkdir "$1"; cd "$1"
bash "$here/orvion-6yc.2/repeat.sh" "$1/2" "$2" "$3" > 2.log 2>&1 & a=$!
bash "$here/orvion-6yc.51/repeat.sh" "$1/51" "$2" "$3" > 51.log 2>&1 & b=$!
bash "$here/orvion-6yc.48/repeat.sh" "$1/48" "$2" "$2" "$3" > 48.log 2>&1 & c=$!
wrong=0
for run in "2 $a" "51 $b" "48 $c"; do
  code=0; wait "${run#* }" || code=$?
  echo "== orvion-6yc.${run% *}: код $code"; cat "${run% *}.log"
  [ $code = 0 ] || wrong=1
done
echo "== orvion-6yc.52: порченые биты, seed 2–41"
[ -x 2/code/target/release/prototype ] || exit 1
seq 2 41 | xargs -P 4 -I{} sh -c '2/code/target/release/prototype run {} > seed-{}.txt 2> seed-{}.err; echo "$?" > seed-{}.code'
bad=$(cat seed-*.code | grep -vc '^0$' || true)
echo "seed 40, порченых бит $(cat seed-*.txt | grep -c '^500 испорченных бит: все отклонены') раз по 500, с ненулевым кодом: $bad"
for file in seed-*.code; do [ "$(cat "$file")" = 0 ] || { echo "$file"; tail -3 "${file%.code}.err"; }; done
[ "$bad" = 0 ] && [ $wrong = 0 ] || exit 1
echo "ВСЁ СОВПАЛО"
END
bash "$all/vm.sh" "$1" "$2" "$3"
