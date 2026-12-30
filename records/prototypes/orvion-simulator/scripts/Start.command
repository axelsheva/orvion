#!/bin/sh
# The simulator only accepts requests on the loopback interface.
set -eu
cd "$(dirname "$0")"
url=http://127.0.0.1:5187/
online(){
  curl --noproxy '*' -fs --max-time 1 "${url}api/state" | grep -q '"sessionId":"b101-'
}
show(){
  if [ "${ORVION_NO_OPEN:-0}" != 1 ]; then open "$url"; fi
}
if online; then
  echo "Симулятор уже работает на $url"
  show
  exit 0
fi
./orvion-simulator &
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
trap 'exit 0' INT TERM HUP
i=0
until online; do
  if ! kill -0 "$pid" 2>/dev/null || [ "$i" -gt 80 ]; then
    echo "Не удалось запустить симулятор. Проверьте порт 5187 и папку apps."
    exit 1
  fi
  sleep 0.1
  i=$((i+1))
done
echo "Orvion Simulator · Оставьте это окно открытым."
echo "Для остановки нажмите Ctrl+C. Симулятор удалит данные этого запуска."
show
wait "$pid"
