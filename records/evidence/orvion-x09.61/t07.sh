#!/usr/bin/env bash
# AC-6 orvion-x09.61: t07 и тест epoch на одних входах и ответах. Запуск из любой папки копии.
set -euo pipefail
here=records/evidence/orvion-x09.61
cd "$(dirname "$0")/../../.."
for case in fifth over; do
  cargo run -q --locked -p economy --bin t07 < "$here/t07-$case.txt" | grep -E '^members? ' | diff - "$here/t07-$case.out"
  echo "t07 $case: ответ совпал с $here/t07-$case.out"
done
cargo test --locked -p epoch t07
