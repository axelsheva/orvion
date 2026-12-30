#!/usr/bin/env bash
# Один прогон ci/vm.sh для доказательств orvion-up2: run.sh <копия> <имя вывода> [папка пакетов].
# Лежит в своей рабочей папке на машине с KVM, рядом с копиями. ORVION_IMAGE и ORVION_PORT берёт из окружения.
here=$(cd "$(dirname "$0")" && pwd)
mkdir -p "$here/tmp"
export TMPDIR=$here/tmp
cd "$here/$1" || exit 2
[ -z "${3:-}" ] || export ORVION_PACKAGES=$3
code=0
bash ci/vm.sh > "$here/$2.log" 2>&1 || code=$?
echo "код $code" >> "$here/$2.log"
