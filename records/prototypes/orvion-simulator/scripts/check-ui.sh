#!/bin/sh
# Start a separate server on an ephemeral port. Never reuse the interactive demo.
set -eu
cd "$(dirname "$0")/.."
ROOT=$PWD
tmp=$(mktemp -d "${TMPDIR:-/tmp}/orvion-ui.XXXXXXXX")
session=orvion-$$
cli() { npx --yes --package @playwright/cli@0.1.27 playwright-cli --session "$session" "$@"; }
"${SIM_BINARY:-./target/release/orvion-simulator}" --port 0 --tick-ms 50 > "$tmp/server" &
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
cli open "$(head -1 server)" > startup || { cat startup; exit 1; }
cli run-code --filename="$ROOT/tests/network.playwright.js" > result || { head -30 result; exit 1; }
grep -q '^"NETWORK_UI_OK"$' result || { head -30 result; exit 1; }
echo NETWORK_UI_OK
node "$ROOT/tests/exports.mjs" "$(head -1 server)"
cli run-code --filename="$ROOT/tests/render.playwright.js" > result || { head -30 result; exit 1; }
if ! grep -q '^"B101_UI_OK"$' result; then
  head -30 result
  exit 1
fi
echo 'B101_UI_OK'
