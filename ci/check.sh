#!/usr/bin/env bash
# Девять команд из docs/d2/a18-development.md#commands. Внутри машины СБ1 запускает ci/vm.sh, в песочнице — scripts/forgejo-ci-check.
# check.sh <bundle или копия> <commit> <ошибка или none> [sb1, sandbox или macos]. Первая ошибка останавливает остальные команды.
# sandbox и macos пропускают только паспорт СБ1: система там другая. Команды и остальные сверки общие.
# macos — прямо на Mac с ARM64: bash ci/check.sh . "$(git rev-parse HEAD)" none macos. В конце ещё вторые читатели образцов.
set -euo pipefail
bundle=$(realpath "$1"); commit=$2; defect=$3; mode=${4:-sb1}
case $mode in sb1 | macos) export PATH="$HOME/.cargo/bin:$PATH" ;; sandbox) ;; *) echo "неизвестный режим" >&2; exit 2 ;; esac
work=$(realpath "$(mktemp -d)")
filter=()  # только для намеренной ошибки filter
trap 'rm -rf "$work"' EXIT
# В песочнице $work на диске, а /tmp в памяти. Тесты журналов ждут диск на каждой записи и не укладывались в срок сервера.
[ "$mode" != sandbox ] || export TMPDIR=/tmp
# На Mac разработчика свои настройки: RUSTFLAGS или RUSTC_WRAPPER скрыли бы предупреждение или сменили цель.
[ "$mode" != macos ] || unset $(compgen -e | grep -E '^(RUST|CARGO)' | grep -vxE 'RUSTUP_HOME|CARGO_BUILD_JOBS')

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

# Правка файла на месте: у sed -i в Linux и macOS разные аргументы.
change() { sed "$1" "$2" > "$work/changed"; cat "$work/changed" > "$2"; }
# Намеренная ошибка — отдельный коммит в копии, чтобы сверка дерева не сработала раньше.
spoil() {
  local lib=crates/types/src/lib.rs t02=crates/integration-tests/tests/t02.rs
  case $defect in
    none) return ;;
    format) printf '\n#[cfg(test)]\nmod defect {\n  #[test]\n    fn defect() {}\n}\n' >> $lib ;;
    warning) printf '\n#[cfg(test)]\nmod defect {\n    #[test]\n    fn defect() {\n        let unused = 1;\n    }\n}\n' >> $lib ;;
    test) printf '\n#[cfg(test)]\nmod defect {\n    #[test]\n    fn defect() {\n        panic!();\n    }\n}\n' >> $lib ;;
    edge) printf '\n[dev-dependencies]\nledger = { path = "../ledger" }\n' >> crates/types/Cargo.toml; cargo generate-lockfile ;;
    # Один тест выключен: ответ обязана дать сверка числа тестов в команде 9.
    notest) change '1,/#\[test\]/s/#\[test\]/#[cfg(any())]/' crates/types/src/code.rs ;;
    # Число в копии уменьшают вместе с тестом: ответ обязана дать сверка здесь.
    function) change '/^    t02_refusal_b_first$/d' $t02; change '/^t02 /s/ 16$/ 15/' ci/tests.txt ;;
    case) change 's/Point::Committed => \[2, 2, 3\],/Point::Committed => [2, 2, 4],/' $t02 ;;
    filter) filter=(no_such_test); return ;;
    lock) rm Cargo.lock ;;
    stale) change 's/^version = "0.1.0"/version = "0.1.1"/' Cargo.toml ;;
    external) change '/^shlex /d' ci/external.txt ;;
    feature) change 's/"alloc", /"alloc", "non-fips", /' crates/format/Cargo.toml; cargo metadata --format-version 1 > /dev/null ;;
    crate) printf 'x' >> ci/crates/zeroize-1.9.2.crate ;;
    channel) change 's/^channel = .*/channel = "stable"/' rust-toolchain.toml ;;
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

# Только настоящий Mac с ARM64. Виртуальная машина и Rosetta не годятся.
passport_macos() {
  echo "== Паспорт среды, macOS ARM64"
  date -u +%FT%TZ; sw_vers; uname -srm; sysctl -n machdep.cpu.brand_string hw.ncpu hw.memsize
  same "система" "$(uname -sm)" "Darwin arm64"
  same "виртуальная машина" "$(sysctl -n kern.hv_vmm_present)" 0
  cc --version | sed -n 1p; ld -v 2>&1 | sed -n 1p; openssl version; python3 --version
}

check() {
  if [ "$mode" = sb1 ]; then passport; elif [ "$mode" = macos ]; then passport_macos; else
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
  [ "$mode" != macos ] || same "хост rustc" "$(sed -n 's/^host: //p' "$work/out")" aarch64-apple-darwin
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
  run 8 cargo test --locked -p integration-tests --test t02 -- --show-output ${filter[@]+"${filter[@]}"}; quiet 8
  same "T02, итог" "$(sed -n 's/^\(test result: .*\); finished in .*/\1/p' "$work/out")" \
    "test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out"
  same "T02, матрица" "$(grep '^T02: случаев матрицы' "$work/out")" "T02: случаев матрицы 240"
  same "T02, процесс" "$(grep '^T02: остановок процесса' "$work/out")" "T02: остановок процесса 122"
  run 9 cargo test --workspace --locked; quiet 9
  python3 ci/tests.py < "$work/out" || stop "команда 9: число тестов"
  run 9 cargo test --locked -p integration-tests compare -- --show-output; quiet 9
  grep -q '^ДП-07: пар [1-9]' "$work/out" || stop "ДП-07: число пар"
  if [ "$mode" = macos ]; then
    run 10 python3 -B records/evidence/orvion-x09.12/reader.py docs/d2 docs/d2/format-net-samples.json
    grep -q '^проверок [1-9][0-9]*, ошибок 0,' "$work/out" || stop "команда 10: образцы сети"
    run 11 python3 -B records/evidence/orvion-x09.15/reader.py docs/d2/format-move-samples.json
    grep -q '^checks: [1-9][0-9]*, errors: 0$' "$work/out" || stop "команда 11: образцы переноса"
    run 12 python3 -B records/evidence/orvion-6yc.13/reader.py docs/d2
    grep -q '^образцов вызова: [1-9][0-9]*; .*расхождений: 0$' "$work/out" || stop "команда 12: образцы вызова"
    run 13 python3 -B records/evidence/orvion-6yc.25/reader.py docs/d2
    grep -q '^образцов рынка: [1-9][0-9]*; .*расхождений: 0$' "$work/out" || stop "команда 13: образцы рынка"
  fi
  clean
  echo; echo "ВСЁ СОВПАЛО"
}

check 2>&1 | sed -u "s#$work/##g; s#$HOME#~#g"
