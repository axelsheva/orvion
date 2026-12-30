#!/bin/sh
# R-4 на Linux: без системных корневых сертификатов клиент обязан отвергнуть оба настоящих источника. sh trust.sh
# Контроль — та же команда с сертификатами, до трёх попыток. Код 0: оба отвергнуты, оба ответили в контроле.
chronyd=$(command -v chronyd || echo /usr/sbin/chronyd)
"$chronyd" --version
wrong=0
ask() { "$chronyd" -Q -t 10 "$@" "server $server iburst nts maxsamples 1" "maxdistance 0.09" 2>&1; }
for server in ptbtime1.ptb.de nts.netnod.se; do
  answer=$(ask nosystemcert) && { echo "ПРИНЯТ без сертификатов: $server"; wrong=1; }
  echo "$answer" | grep -q "certificate is NOT trusted" || { echo "отказ по другой причине: $server"; wrong=1; }
  echo "$answer" | grep -E "TLS|suitable" | cut -d' ' -f2-
  for attempt in 1 2 3; do answer=$(ask) && break; done || wrong=1
  echo "контроль с сертификатами: $(echo "$answer" | grep -E "wrong by|Timeout" | cut -d' ' -f2-)"
done
[ $wrong = 0 ] && echo "ВСЁ СОВПАЛО" || echo "РАСХОЖДЕНИЕ"
exit $wrong
