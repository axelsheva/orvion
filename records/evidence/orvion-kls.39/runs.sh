#!/usr/bin/env bash
# Прогоны P0, которых нет в девяти командах или вывод которых там короткий. Работает внутри чистой машины СБ1.
# Запуск на хосте, в копии ревизии: машина та же, что у ci/vm.sh, вместо ci/check.sh в ней идёт этот файл.
#   sed 's|git show HEAD:ci/check.sh|cat "$RUNS"|' ci/vm.sh > ci/second.sh && RUNS=<путь>/runs.sh bash ci/second.sh
# runs.sh <bundle> <commit> none. Первый код не 0 останавливает остальные.
set -euo pipefail
export PATH="$HOME/.cargo/bin:$PATH"
stop() { echo "СТОП: $*"; exit 1; }
run() {
  local code=0
  echo; echo "== Прогон: $*"
  "$@" 2>&1 < /dev/null || code=$?
  echo "код $code"
  [ "$code" = 0 ] || stop "код $code"
}
runs() {
  git clone -q "$1" orvion 2> /dev/null; cd orvion; git checkout -q --detach "$2"
  [ "$(git rev-parse HEAD)" = "$2" ] || stop commit
  echo "commit: $(git rev-parse HEAD)"
  date -u +%FT%TZ; grep PRETTY_NAME /etc/os-release; uname -srm; lscpu | grep 'Model name'; nproc; free -m | sed -n 2p
  findmnt -no FSTYPE,SIZE /; python3 -V; rustc -V; cargo -V
  run cargo build --workspace --locked
  run cargo test --locked -p integration-tests --test t02 -- --show-output
  run cargo test --locked -p integration-tests --lib examples:: -- --show-output
  run cargo test --locked -p integration-tests --lib verdict:: -- --show-output
  run cargo test --locked -p integration-tests compare -- --show-output
  run cargo run --locked -p integration-tests --bin p0 -- set Y1 1 1000
  run python3 -I -S ci/emission.py
  echo; echo "== SHA-256 исполненных программ и входов"
  # Пути называет сам Cargo. Сборки здесь уже нет: файлы те же, что выше.
  cargo test --locked -p integration-tests --no-run --message-format=json 2> /dev/null |
    python3 -c 'import json, sys
for line in sys.stdin:
    if file := json.loads(line).get("executable"): print(file)' | sort > ../programs
  [ "$(wc -l < ../programs)" = 5 ] || stop "программ не пять"
  xargs sha256sum < ../programs
  sha256sum ci/emission.py emission.py baseline.csv burn.csv ci/defects.py Cargo.lock rust-toolchain.toml
  run python3 ci/defects.py
  [ -z "$(git status --porcelain)" ] || stop "дерево изменилось"
  echo; echo "сверено: дерево не изменилось"; echo "ВСЁ СОВПАЛО"
}
runs "$@" 2>&1 | sed -u "s#$HOME#~#g"
