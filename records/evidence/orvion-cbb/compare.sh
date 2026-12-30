#!/bin/bash
# Диагностика: заготовка начата до группы (journal-a) или после неё (journal-b). Три пары прогонов по очереди.
set -eu
cd "$(dirname "$0")"; mkdir -p ab
for turn in 1 2 3; do for kind in a b; do
  rm -rf m
  echo "$kind$turn до: $(sysctl -n vm.loadavg)"
  QUIET=1 PERIOD=100 TIMES=ab/$kind$turn-calls.txt DYLD_INSERT_LIBRARIES=times.dylib ./journal-$kind measure m 1000 > ab/$kind$turn-groups.txt
  echo "$kind$turn после: $(sysctl -n vm.loadavg)"
done; done > ab/load.txt
rm -rf m
