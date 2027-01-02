#!/bin/sh
# Give each suite its own process and isolated browser. Never reuse the interactive demo.
set -eu
cd "$(dirname "$0")/.."
ROOT=$PWD
suite() (
  tmp=$(mktemp -d "${TMPDIR:-/tmp}/orvion-ui.XXXXXXXX")
  session=orvion-$$-$1
  cli() { npx --yes --package @playwright/cli@0.1.27 playwright-cli --session "$session" "$@"; }
  binary=${SIM_BINARY:-$ROOT/target/release/orvion-simulator}
  case "$binary" in /*) ;; *) binary="$ROOT/$binary" ;; esac
  "$binary" --port 0 --tick-ms 50 > "$tmp/server" &
  pid=$!
  cleanup(){
    kill "$pid" 2>/dev/null || true
    wait "$pid" 2>/dev/null || true
    cli close >/dev/null 2>&1 || true
    rm -rf "$tmp"
  }
  trap cleanup EXIT
  trap 'exit 1' INT TERM
  cd "$tmp"
  i=0
  until [ -s server ]; do
    kill -0 "$pid" && [ "$i" -lt 100 ] || exit 1
    sleep 0.1
    i=$((i+1))
  done
  url=$(head -1 server)
  case "$1" in
    inference*)
      mkdir -p .playwright
      echo '{"browser":{"contextOptions":{"locale":"ru-RU","timezoneId":"UTC","reducedMotion":"reduce"}}}' > .playwright/cli.config.json
      ;;
  esac
  cli open "$url" > startup || { cat startup; exit 1; }
  check_page(){
    cli run-code --filename="$ROOT/tests/$1.playwright.js" > result || { head -30 result; exit 1; }
    grep -Fxq "\"$2\"" result || { head -30 result; exit 1; }
    echo "$2"
  }
  case "$1" in
    inference-overview|inference-controls)
      if [ "$1" = inference-overview ]; then
        if [ "${INFERENCE_BASELINE:-0}" = 1 ]; then
          check_page inference-overview INFERENCE_OVERVIEW_BEFORE
        else
          check_page inference-overview INFERENCE_OVERVIEW_OK
          node "$ROOT/tests/inference-csv.mjs" render-only.csv
        fi
      else
        check_page inference-controls INFERENCE_CONTROLS_OK
      fi
      if [ -n "${INFERENCE_GALLERY:-}" ]; then
        mkdir -p "$INFERENCE_GALLERY"
        cp ./*.png "$INFERENCE_GALLERY/"
      fi
      ;;
    inference)
      check_page inference INFERENCE_UI_OK
      node "$ROOT/tests/inference-copy.mjs" Orvion-I001-10.json
      if [ -n "${INFERENCE_GALLERY:-}" ]; then
        mkdir -p "$INFERENCE_GALLERY"
        cp ./*.png "$INFERENCE_GALLERY/"
      fi
      ;;
    storage)
      check_page storage STORAGE_UI_OK
      node "$ROOT/tests/storage-copy.mjs" Atlas.rgba
      if [ -n "${STORAGE_GALLERY:-}" ]; then
        mkdir -p "$STORAGE_GALLERY"
        cp ./*.png "$STORAGE_GALLERY/"
      fi
      ;;
    storage-controls)
      check_page storage-controls STORAGE_CONTROLS_OK
      if [ -n "${STORAGE_GALLERY:-}" ]; then
        mkdir -p "$STORAGE_GALLERY"
        cp ./*.png "$STORAGE_GALLERY/"
      fi
      ;;
    budget)
      check_page cloud-budget CLOUD_BUDGET_UI_OK
      if [ -n "${CLOUD_GALLERY:-}" ]; then
        mkdir -p "$CLOUD_GALLERY"
        cp ./*.png ./shop-window.json "$CLOUD_GALLERY/"
      fi
      ;;
    cloud)
      check_page cloud CLOUD_WORKSPACE_UI_OK
      if [ -n "${CLOUD_GALLERY:-}" ]; then
        mkdir -p "$CLOUD_GALLERY"
        cp ./*.png ./shop-data-4200.json "$CLOUD_GALLERY/"
      fi
      ;;
    workspace)
      check_page workspace RENDER_WORKSPACE_UI_OK
      python3 "$ROOT/tests/workspace-exports.py" "$url"
      check_page workspace-range RENDER_RANGE_UI_OK
      if [ -n "${WORKSPACE_GALLERY:-}" ]; then
        mkdir -p "$WORKSPACE_GALLERY"
        cp ./*.png "$WORKSPACE_GALLERY/"
      fi
      ;;
    views) check_page market_views MARKET_VIEWS_UI_OK ;;
    admission)
      check_page admission ADMISSION_UI_OK
      node "$ROOT/tests/admission-exports.mjs" "$binary"
      ;;
    access)
      check_page access ACCESS_UI_OK
      node "$ROOT/tests/access-exports.mjs" "$url" "$binary"
      ;;
    market)
      check_page market MARKET_UI_OK
      node "$ROOT/tests/study-exports.mjs" "$url"
      ;;
    network)
      check_page network NETWORK_UI_OK
      node "$ROOT/tests/exports.mjs" "$url"
      check_page render B101_UI_OK
      ;;
  esac
)
if [ "${1:-}" = workspace ]; then suite workspace; exit; fi
if [ "${1:-}" = budget ]; then suite budget; exit; fi
if [ "${1:-}" = cloud ]; then suite cloud; suite budget; exit; fi
case "${1:-}" in
  inference-overview|inference-controls) suite "$1"; exit ;;
  inference|'')
    suite inference
    suite inference-controls
    suite inference-overview
    if [ "${1:-}" = inference ]; then exit; fi
    ;;
esac
suite storage
suite storage-controls
if [ "${1:-}" = storage ]; then exit; fi
suite cloud
suite budget
suite workspace
suite views
suite admission
suite access
suite market
suite network
