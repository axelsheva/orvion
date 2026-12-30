#!/bin/sh
# Build the portable clients against their own lockfiles, then the Rust service.
set -eu
cd "$(dirname "$0")/.."
for app in web desktop operator
do
  (
    cd "../orvion-$app"
    if [ ! -d node_modules ] || [ "${CLEAN_INSTALL:-0}" = 1 ]; then
      npm ci --no-fund --no-audit
    fi
    npm run portable
  )
done
cargo build --release --locked
