#!/usr/bin/env bash
# Девять команд из docs/d2/a18-development.md#commands. Внутри машины СБ1 запускает ci/vm.sh, в песочнице — scripts/forgejo-ci-check.
# check.sh <bundle или копия> <commit> <ошибка или none> [sb1 или sandbox]. Первая ошибка останавливает остальные команды.
# sandbox пропускает только паспорт СБ1: система там другая. Команды и остальные сверки общие.
set -euo pipefail
bundle=$(realpath "$1"); commit=$2; defect=$3; mode=${4:-sb1}
case $mode in sb1) export PATH="$HOME/.cargo/bin:$PATH" ;; sandbox) ;; *) echo "неизвестный режим" >&2; exit 2 ;; esac
work=$(mktemp -d)
filter=()  # только для намеренной ошибки filter
trap 'rm -rf "$work"' EXIT

stop() { echo "СТОП: $*"; exit 1; }
same() { [ "$2" = "$3" ] || stop "$1: ожидалось «$3», получено «$2»"; echo "сверено: $1: $2"; }
# У каждой команды пустой CARGO_HOME: тест копии не подложит туда настройки или программы для следующей.
# Файлы .cargo в папках выше рабочей это не закрывает, как и другие записи намеренно вредной копии.
# Путь один и тот же, иначе Cargo собирал бы внешние пакеты заново для каждой команды.
# Внешние пакеты лежат в копии, в ci/crates, и сеть не нужна. Сумму каждого Cargo сверяет с Cargo.lock при распаковке.
fresh() {
  export CARGO_HOME=$work/cargo
  rm -rf "$CARGO_HOME"; mkdir "$CARGO_HOME"
  [ -d "$work/orvion/ci/crates" ] || return 0
  export AWS_LC_SYS_USE_SYSTEM=0 CARGO_NET_OFFLINE=true
  printf '[source.crates-io]\nreplace-with = "saved"\n[source.saved]\nlocal-registry = "%s"\n' "$work/orvion/ci/crates" > "$CARGO_HOME/config.toml"
}
run() {
  local number=$1 code=0; shift
  echo; echo "== Команда $number: $*"
  fresh
  "$@" > "$work/out" 2>&1 < /dev/null || code=$?
  cat "$work/out"; echo "код $code"
  [ "$code" = 0 ] || stop "команда $number: код $code"
}
clean() {
  local changes; changes=$(git status --porcelain) || stop "git status"
  [ -z "$changes" ] || stop "дерево изменилось: $changes"
  echo "сверено: дерево и Cargo.lock не изменились"
}
# Предупреждения самого Cargo не меняют код завершения, «-D warnings» их не ловит.
quiet() { ! grep '^warning' "$work/out" || stop "команда $1: есть предупреждения"; echo "сверено: предупреждений нет"; }

# Намеренная ошибка — отдельный коммит в копии, чтобы сверка дерева не сработала раньше.
spoil() {
  local lib=crates/types/src/lib.rs t02=crates/integration-tests/tests/t02.rs
  case $defect in
    none) return ;;
    format) printf '\n#[cfg(test)]\nmod defect {\n  #[test]\n    fn defect() {}\n}\n' >> $lib ;;
    warning) printf '\n#[cfg(test)]\nmod defect {\n    #[test]\n    fn defect() {\n        let unused = 1;\n    }\n}\n' >> $lib ;;
    test) printf '\n#[cfg(test)]\nmod defect {\n    #[test]\n    fn defect() {\n        panic!();\n    }\n}\n' >> $lib ;;
    edge) printf '\n[dev-dependencies]\nledger = { path = "../ledger" }\n' >> crates/types/Cargo.toml; cargo generate-lockfile ;;
    notest) sed -i 's/#\[test\]/#[cfg(any())]/' $lib ;;
    # Число в копии уменьшают вместе с тестом: ответ обязана дать сверка здесь.
    function) sed -i '/^    t02_refusal_b_first$/d' $t02; sed -i '/^t02 /s/ 16$/ 15/' ci/tests.txt ;;
    case) sed -i 's/Point::Committed => \[2, 2, 3\],/Point::Committed => [2, 2, 4],/' $t02 ;;
    filter) filter=(no_such_test); return ;;
    lock) rm Cargo.lock ;;
    stale) sed -i 's/^version = "0.1.0"/version = "0.1.1"/' Cargo.toml ;;
    external) sed -i '/^shlex /d' ci/external.txt ;;
    feature) sed -i 's/"alloc", /"alloc", "prebuilt-nasm", /' crates/format/Cargo.toml; cargo metadata --format-version 1 > /dev/null ;;
    crate) printf 'x' >> ci/crates/zeroize-1.9.2.crate ;;
    channel) sed -i 's/^channel = .*/channel = "stable"/' rust-toolchain.toml ;;
    version) rustup toolchain install 1.99.0 --no-self-update --profile minimal -c clippy -c rustfmt; export RUSTUP_TOOLCHAIN=1.99.0; return ;;
    *) stop "неизвестная ошибка" ;;
  esac
  git -c user.name=ci -c user.email=ci@invalid commit -qam "намеренная ошибка: $defect"
  git show --stat --format='%s' HEAD; git show --format= -U0 HEAD -- crates Cargo.toml rust-toolchain.toml ci/tests.txt ci/external.txt
}

passport() {
  echo "== Паспорт среды, снимок архива 20261213T000000Z"
  date -u +%FT%TZ; grep PRETTY_NAME /etc/os-release; uname -srm
  echo "виртуализация: $(systemd-detect-virt)"; lscpu | grep 'Model name'; nproc; free -m | sed -n 2p; findmnt -no FSTYPE,SIZE /
  cc --version | sed -n 1p; ld --version | sed -n 1p; rustup --version 2> /dev/null
  for p in gcc=4:13.2.0-7ubuntu1 gcc-13=13.3.0-6ubuntu2~24.04.2 binutils=2.42-4ubuntu2.11 libc6-dev=2.39-0ubuntu8.13; do
    same "пакет ${p%%=*}" "$(dpkg-query -W -f '${Version}' "${p%%=*}")" "${p#*=}"
  done
  dpkg-query -W > "$work/packages"; echo "пакетов $(wc -l < "$work/packages"), SHA-256 списка $(sha256sum < "$work/packages" | cut -d' ' -f1)"
}

check() {
  if [ "$mode" = sb1 ]; then passport; else
    echo "== Песочница: паспорт СБ1 пропущен, образ СБ1 проверяет ci/vm.sh"
    date -u +%FT%TZ; grep PRETTY_NAME /etc/os-release; uname -srm
    cc --version | sed -n 1p; ld --version | sed -n 1p
  fi

  git init -q "$work/orvion"; cd "$work/orvion"
  git fetch -q "$bundle" HEAD; git checkout -q --detach FETCH_HEAD
  same commit "$(git rev-parse HEAD)" "$commit"
  echo "намеренная ошибка: $defect"; fresh; spoil; clean
  # Эти файлы меняют смысл команд 4–6 и 9: другие флаги, отключённое форматирование, мягкие пороги Clippy.
  local settings; settings=$(git ls-files -- ':(glob)**/.cargo' ':(glob)**/.cargo/**' ':(glob)**/rustfmt.toml' \
    ':(glob)**/.rustfmt.toml' ':(glob)**/clippy.toml' ':(glob)**/.clippy.toml') || stop "git ls-files"
  [ -z "$settings" ] || stop "настройки инструментов в копии запрещены: $settings"

  same "канал в rust-toolchain.toml" "$(grep '^channel' rust-toolchain.toml)" 'channel = "1.100.1"'
  run 1 rustc -Vv;              same rustc "$(sed -n 1p "$work/out")" "rustc 1.100.1 (20ddd0171 2026-11-25)"
  run 1 cargo --version;        same cargo "$(cat "$work/out")" "cargo 1.100.1 (3acc79c0c 2026-11-05)"
  run 1 rustfmt --version;      same rustfmt "$(cat "$work/out")" "rustfmt 1.11.0-stable (20ddd01716 2026-11-25)"
  run 1 cargo clippy --version; same clippy "$(cat "$work/out")" "clippy 0.1.100 (20ddd01716 2026-11-25)"
  run 2 cargo fetch --locked; clean
  echo; echo "== Команда 3: cargo metadata --locked --format-version 1"; fresh
  cargo metadata --locked --format-version 1 > "$work/metadata" < /dev/null || stop "команда 3: код $?"
  echo "код 0"; python3 ci/graph.py < "$work/metadata" || stop "команда 3: сверка графа"
  run 4 cargo fmt --all -- --check; [ ! -s "$work/out" ] || stop "команда 4: есть вывод"
  run 5 cargo build --workspace --locked; quiet 5; clean
  run 6 cargo clippy --workspace --all-targets --locked -- -D warnings; quiet 6
  # Числа T02 стоят здесь: песочница берёт этот файл из базы, и копия их не ослабит.
  run 7 cargo test --locked -p integration-tests --test t02 -- --list; quiet 7
  same "T02, функций в списке" "$(grep -c ': test$' "$work/out")" 16
  run 8 cargo test --locked -p integration-tests --test t02 -- --show-output "${filter[@]}"; quiet 8
  same "T02, итог" "$(sed -n 's/^\(test result: .*\); finished in .*/\1/p' "$work/out")" \
    "test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out"
  same "T02, матрица" "$(grep '^T02: случаев матрицы' "$work/out")" "T02: случаев матрицы 240"
  same "T02, процесс" "$(grep '^T02: остановок процесса' "$work/out")" "T02: остановок процесса 122"
  run 9 cargo test --workspace --locked; quiet 9
  python3 ci/tests.py < "$work/out" || stop "команда 9: число тестов"
  run 9 cargo test --locked -p integration-tests compare -- --show-output; quiet 9
  grep -q '^ДП-07: пар [1-9]' "$work/out" || stop "ДП-07: число пар"
  clean
  echo; echo "ВСЁ СОВПАЛО"
}

check 2>&1 | sed -u "s#$work/##g; s#$HOME#~#g"
