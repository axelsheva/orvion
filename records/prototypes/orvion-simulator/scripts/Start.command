#!/bin/sh
# The simulator only accepts requests on the loopback interface.
set -eu
cd "$(dirname "$0")"
url=http://127.0.0.1:5191/
online(){
  curl --noproxy '*' -fs --max-time 1 "${url}api/network/state" | grep -q '"workspace":"network-'
}
show(){
  target="${url}#/admission"
  if [ "${ORVION_OPEN_WEB:-0}" = 1 ]; then
    if ! curl --noproxy '*' -fs --max-time 4 -H 'Content-Type: application/json' \
      -d '{"role":"web","client":"launcher","action":{"type":"status"}}' \
      "${url}api/network/panel" >/dev/null; then
      echo "Сервер на порту 5191 не отвечает Web 0.2. Проверьте версию Simulator."
      exit 1
    fi
    target="${url}web"
  fi
  if [ "${ORVION_NO_OPEN:-0}" != 1 ]; then open "$target"; fi
}
if online; then
  echo "Симулятор уже работает на $url"
  show
  exit 0
fi
if [ -n "${ORVION_STATE_FILE:-}" ]; then
  ./orvion-simulator --state "$ORVION_STATE_FILE" &
else
  ./orvion-simulator &
fi
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
trap 'exit 0' INT TERM HUP
i=0
until online; do
  if ! kill -0 "$pid" 2>/dev/null || [ "$i" -gt 80 ]; then
    echo "Не удалось запустить симулятор. Проверьте порт 5191 и папку apps."
    exit 1
  fi
  sleep 0.1
  i=$((i+1))
done
echo "Orvion Simulator 0.5 · Оставьте это окно открытым."
echo "Для остановки нажмите Ctrl+C. Сеть сохранится. Отдельное демо B101 начнётся заново."
show
wait "$pid"
