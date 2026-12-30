#!/usr/bin/env bash
# Все прогоны AC-1 и AC-2 на одном commit, по очереди.
here=$(cd "$(dirname "$0")" && pwd)
p=$here/packages2
mkdir "$p"
bash "$here/run.sh" plain2 run-a2 "$p"
(export LC_ALL=C; cd "$p" && sha256sum *.deb) | cmp - "$here/plain2/ci/packages.txt" && echo "команда списка: ci/packages.txt байт в байт, строк $(wc -l < "$here/plain2/ci/packages.txt")" > "$here/list-compare.log"
(cd "$here/plain2" && diff <(sed -n 2,31p records/evidence/orvion-kls.1/files.sha256 | LC_ALL=C sort) <(LC_ALL=C sort ci/packages.txt)) && echo "строки 2–31 orvion-kls.1/files.sha256 и ci/packages.txt: имена и суммы совпали" >> "$here/list-compare.log"
bash "$here/run.sh" blocked2 run-b2
bash "$here/run.sh" blocked2 run-c2 "$p"
cp -r "$p" "$here/bad-byte"
printf 'x' | dd of="$here/bad-byte/gcc_4%3a13.2.0-7ubuntu1_amd64.deb" bs=1 seek=100 conv=notrunc status=none
cmp -s "$p/gcc_4%3a13.2.0-7ubuntu1_amd64.deb" "$here/bad-byte/gcc_4%3a13.2.0-7ubuntu1_amd64.deb" && echo "байт не изменён" > "$here/neg-byte.broken"
bash "$here/run.sh" plain2 neg-byte "$here/bad-byte"
cp -r "$p" "$here/missing"
rm "$here/missing/libgomp1_14.2.0-4ubuntu2~24.04.2_amd64.deb"
bash "$here/run.sh" plain2 neg-missing "$here/missing"
bash "$here/run.sh" plain2 neg-nodir "$here/no-such-folder"
echo done > "$here/chain2.done"
