#!/bin/sh
# usage: bench.sh SIZE ROUNDS ; prints one line per run
B=${B:-target/release/island-resort}
for round in $(seq 1 "$2"); do
  for t in full rows=1440 rows=1440,ssao=off rows=1440,ssao=low rows=1440,ssao=medium rows=1440,taa=off rows=1440,bloom=off rows=1440,shadow=low rows=1440,env=off dynamic,unfocused; do
    printf '%s | %s | ' "$round" "$t"
    ISLAND_TEST=$t "$B" --graphics high --size "$1" --benchmark 2>/dev/null | tr '\n' ';'; echo
  done
  printf '%s | LOW | ' "$round"; "$B" --graphics low --size "$1" --benchmark 2>/dev/null
  printf '%s | LOW env=off | ' "$round"; ISLAND_TEST=env=off "$B" --graphics low --size "$1" --benchmark 2>/dev/null
done
