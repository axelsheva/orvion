#!/usr/bin/env bash
# Предупреждение ci/vm.sh о расхождении сохранённых файлов со списком, без машины. Из корня копии:
# bash records/evidence/orvion-up2/warn-check.sh. Берёт строки из самого ci/vm.sh, папку с чужим файлом делает сам.
set -euo pipefail
block=$(sed -n '/# Не остановка: после смены снимка/,/ВНИМАНИЕ/p' ci/vm.sh)
dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
printf x > "$dir/stray_1_all.deb"
ORVION_PACKAGES=$dir bash -c "set -euo pipefail
$block
echo 'прогон продолжается'"
