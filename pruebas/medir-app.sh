#!/bin/bash
# Abre CleanBOX cinco veces en modo de medida (solo lee) y anota tiempos y memoria.
# Suma el proceso principal y los del navegador interno que aparecen al abrirla.
set -uo pipefail
cd "$(dirname "$0")/.."
B=${1:-salida/CleanBOX.app}/Contents/MacOS/CleanBOX
ESPERA=${2:-1}  # segundos entre pintar y medir
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
webs() { pgrep -f 'com.apple.WebKit.(WebContent|GPU|Networking)' | sort; }
for i in $(seq "${3:-5}"); do
  webs > "$D/antes"
  CLEANBOX_MEDIR=1 "$B" 2> "$D/log" &
  p=$!
  for _ in $(seq 60); do grep -q 'pintado' "$D/log" && break; sleep 0.2; done
  sleep "$ESPERA"
  webs > "$D/ahora"
  nuevos=$(comm -13 "$D/antes" "$D/ahora")
  mb=0
  for q in $p $nuevos; do
    v=$(footprint "$q" 2>/dev/null | sed -nE 's/.*Footprint: ([0-9.]+) (KB|MB|GB).*/\1 \2/p' | head -1 | awk '{ if ($2 == "KB") print $1/1024; else if ($2 == "GB") print $1*1024; else print $1 }')
    mb=$(echo "$mb + ${v:-0}" | bc)
  done
  echo "--- vuelta $i: $mb MB en $(echo "$p" $nuevos | wc -w | tr -d ' ') procesos"
  cat "$D/log"
  kill "$p"; wait "$p" 2>/dev/null
  sleep 1
  for q in $p $nuevos; do if kill -0 "$q" 2>/dev/null; then echo "SIGUE ABIERTO: $q"; fi; done
done
