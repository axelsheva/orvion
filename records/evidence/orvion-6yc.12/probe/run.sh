#!/usr/bin/env bash
# Пробная сборка одного варианта без сети. macOS ARM64 или Linux x86-64 с Rust 1.100.1 и компилятором C.
# bash run.sh <wasmi|wasmtime> <папка с пакетами от fetch.py> <новая папка для сборки и записей>
set -euo pipefail
[ $# = 3 ] || { sed -n 2,3p "$0"; exit 2; }
here=$(cd "$(dirname "$0")" && pwd -P)
variant=$here/$1
[ -f "$variant/Cargo.toml" ] || { echo "нет варианта $1" >&2; exit 2; }
crates=$(cd "$2" && pwd -P)
mkdir "$3"; out=$(cd "$3" && pwd -P)

export PATH="$HOME/.cargo/bin:$PATH"
# Чужие RUSTFLAGS или RUSTC_WRAPPER изменили бы сборку.
unset $(compgen -e | grep -E '^(RUST|CARGO)' | grep -vx RUSTUP_HOME)
# Свой CARGO_HOME: пакеты берутся только из папки, сеть запрещена.
export CARGO_HOME=$out/cargo CARGO_TARGET_DIR=$out/target CARGO_NET_OFFLINE=true
mkdir "$CARGO_HOME"
printf '[source.crates-io]\nreplace-with = "saved"\n[source.saved]\nlocal-registry = "%s"\n' "$crates" > "$CARGO_HOME/config.toml"

sum() { openssl dgst -sha256 -r "$1" | cut -d' ' -f1; }

probe() {
  cd "$variant"
  echo "== Паспорт"
  date -u +%FT%TZ; uname -srm
  if [ "$(uname -s)" = Darwin ]; then
    sysctl -n machdep.cpu.brand_string; echo "виртуальная машина: $(sysctl -n kern.hv_vmm_present)"
  else
    lscpu | grep 'Model name'; echo "виртуализация: $(systemd-detect-virt || true)"
  fi
  rustc -Vv; cargo -V; cc --version | sed -n 1p

  [ -f Cargo.lock ] || cargo generate-lockfile --offline
  local code profile release
  # Выпускная сборка идёт по другому коду, чем отладочная, поэтому нужны обе.
  for profile in debug release; do
    release=; [ $profile = debug ] || release=--release
    code=0
    echo; echo "== cargo build $release --locked --offline -j 2"
    cargo build $release --locked --offline -j 2 || code=$?
    echo "код $code"; echo "Cargo.lock: $(sum Cargo.lock)"
    [ "$code" = 0 ] || return "$code"
    echo "программа $profile: $(sum "$CARGO_TARGET_DIR/$profile/probe-${variant##*/}")"
  done
  cargo metadata --locked --offline --format-version 1 > "$out/metadata.json"
  python3 -I "$here/inventory.py" "$out/metadata.json" Cargo.lock > "$out/packages.tsv"
  echo "пакетов: $(($(wc -l < "$out/packages.tsv") - 1))"
}

# Полные пути в записи не идут.
probe 2>&1 | sed "s#$out/#OUT/#g; s#$crates#CRATES#g; s#$here/##g; s#$HOME#~#g" | tee "$out/build.log"
