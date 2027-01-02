#!/bin/sh
# The simulator only accepts requests on the loopback interface.
set -eu
cd "$(dirname "$0")"
port=${ORVION_PORT:-5191}
case "$port" in *[!0-9]*|0*) echo "Проверьте номер порта." >&2; exit 1 ;; esac
if [ "${#port}" -gt 5 ] || [ "$port" -gt 65535 ]; then
  echo "Проверьте номер порта." >&2
  exit 1
fi
url=http://127.0.0.1:$port/
online(){
  curl --noproxy '*' -fs --max-time 1 "${url}api/network/state" | grep -q '"workspace":"network-'
}
show(){
  target="${url}#/admission"
  if [ "${ORVION_OPEN_WEB:-0}" = 1 ] || [ "${ORVION_OPEN_WEB:-0}" = cloud ] || [ "${ORVION_OPEN_WEB:-0}" = storage ] || [ "${ORVION_OPEN_WEB:-0}" = inference ]; then
    if ! curl --noproxy '*' -fs --max-time 4 -H 'Content-Type: application/json' \
      -d '{"role":"web","client":"launcher","action":{"type":"status"}}' \
      "${url}api/network/panel" | grep -q '"inferenceVersion":1'; then
      echo "Сервер на порту $port не поддерживает Web 0.5. Проверьте версию Simulator."
      exit 1
    fi
    target="${url}web"
    if [ "$ORVION_OPEN_WEB" != 1 ]; then target="${target}#/$ORVION_OPEN_WEB"; fi
  fi
  if [ "${ORVION_NO_OPEN:-0}" != 1 ]; then open "$target"; else echo "$target"; fi
}
if online; then
  echo "Симулятор уже работает на $url"
  show
  exit 0
fi
if [ -n "${ORVION_STATE_FILE:-}" ]; then
  ./orvion-simulator --port "$port" --state "$ORVION_STATE_FILE" &
else
  ./orvion-simulator --port "$port" &
fi
pid=$!
trap 'kill "$pid" 2>/dev/null || true' EXIT
trap 'exit 0' INT TERM HUP
i=0
until online; do
  if ! kill -0 "$pid" 2>/dev/null || [ "$i" -gt 80 ]; then
    echo "Не удалось запустить симулятор. Проверьте порт $port и папку apps."
    exit 1
  fi
  sleep 0.1
  i=$((i+1))
done
echo "Orvion Simulator 0.5 · Оставьте это окно открытым."
echo "Для остановки нажмите Ctrl+C. Сеть сохранится. Отдельное демо B101 начнётся заново."
show
wait "$pid"
