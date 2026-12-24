#!/bin/sh
# usage: bench2.sh SIZE ROUNDS
B=${B:-target/release/island-resort}
run() { printf '%s | %s | %s | ' "$round" "$1" "$2"; ISLAND_TEST=$2 "$B" --graphics "$1" --size "$3" --benchmark 2>/dev/null | tr '\n' ';'; echo; }
for round in $(seq 1 "$2"); do
  for t in none env=64 env=32 env=freeze sky=small env=freeze,sky=small; do run low $t "$1"; done
  run low none 1920x1080
  for t in none env=freeze env=freeze,ssao=off env=freeze,ssao=off,sky=small env=freeze,ssao=off,shadow=2048 env=freeze,ssao=off,shadow=3 env=freeze,ssao=off,filter=hardware env=freeze,ssao=off,filter=temporal env=freeze,ssao=off,taa=off env=freeze,ssao=off,bloom=off; do run high "rows=1440,$t" "$1"; done
  run high env=freeze,ssao=off "$1"
  run high env=freeze,ssao=off,dynamic,unfocused "$1"
done
