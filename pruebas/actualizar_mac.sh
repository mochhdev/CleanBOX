#!/bin/bash
# Actualiza de verdad una copia de CleanBOX dentro de un usuario falso: descarga, firma, cambio de una app por otra.
# Uso: pruebas/actualizar_mac.sh PROGRAMA_DE_PRUEBA INSTALADOR.dmg   (o "github" en vez del .dmg, con lo ya publicado)
set -uo pipefail
cd "$(dirname "$0")/.."
H=$(mktemp -d); a=; trap '[ -n "$a" ] && kill $a 2>/dev/null; rm -rf "$H"' EXIT
A="$H/Applications/CleanBOX.app"; mkdir -p "$A/Contents/MacOS" "$H/T" "$H/version"; cp "$1" "$A/Contents/MacOS/CleanBOX"
echo '<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>app.cleanbox.escritorio</string><key>CFBundleExecutable</key><string>CleanBOX</string><key>CFBundlePackageType</key><string>APPL</string><key>CFBundleShortVersionString</key><string>1.0.0</string></dict></plist>' > "$A/Contents/Info.plist"
if [ "$2" = github ]; then V=github; else
  V="$H/version"; cp "$2" "$V/"; n=$(basename "$2" | cut -d_ -f2)
  node firmar.mjs "$2" > "$H/firma" || exit 1
  node -e 'console.log(JSON.stringify({mac:{version:process.argv[1],etiqueta:"v"+process.argv[1],firma:require("fs").readFileSync(process.argv[2],"utf8"),novedades:["Prueba"]}}))' "$n" "$H/firma" > "$V/versiones.json"
fi
TMPDIR="$H/T/" CLEANBOX_SOY=1.0.0 CLEANBOX_VERSIONES="$V" CLEANBOX_GUION="$PWD/pruebas/actualizar.js" CLEANBOX_CASA="$H" CLEANBOX_MEDIR=1 "$A/Contents/MacOS/CleanBOX" 2> "$H/log" & a=$!
for _ in $(seq 90); do kill -0 $a 2>/dev/null || break; grep -q FALLO "$H/log" && break; sleep 1; done
sleep 3; grep -E 'disponible|FALLO' "$H/log"
kill -0 $a 2>/dev/null && { echo "MAL: no se ha cerrado"; exit 1; }
a=
v=$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$A/Contents/Info.plist"); echo "versión instalada: $v"
codesign --verify --strict "$A" || exit 1
sobra=$(ls -A "$H/Applications" | grep -v '^CleanBOX.app$'; ls "$H/T" | grep cleanbox-version; mount | grep "$H")
[ "$v" != 1.0.0 ] && [ -z "$sobra" ] && echo "ACTUALIZACIÓN CORRECTA" || { echo "MAL: $sobra"; exit 1; }
