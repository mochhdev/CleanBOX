#!/bin/bash
# Crea un usuario falso, recorre la app real sobre él y comprueba los archivos al final.
set -uo pipefail
cd "$(dirname "$0")/.."
command -v rustc >/dev/null || PATH="$(ls -d "$HOME"/.rustup/toolchains/stable-*/bin | head -1):$PATH"
./construir.sh pantallas
cargo build -q -p cleanbox --features prueba,tauri/custom-protocol || exit 1
H=$(mktemp -d); trap 'rm -rf "$H"' EXIT; mkdir "$H/.Trash"
p() { mkdir -p "$H/$1"; dd if=/dev/zero of="$H/$1/datos" bs=1048576 count="$2" 2>/dev/null; }
L=Library/Caches
p $L/Google/Chrome 40; p .npm/_cacache 60; p $L/pip 30; p $L/bueno.ShipIt 20; p $L/com.electron.smowlcm.ShipIt 25
p .cache/codex-runtimes 50; p .nuget/packages 50; p Documentos/Codex 1; p Library/Logs/uno 10; p $L/JetBrains/IntelliJIdea2026.2 30; p $L/JetBrains/IntelliJIdea2025.2 15; p $L/rara 130; p Documentos 5
mkdir -p "$H/Applications/SmowlCM.app/Contents" "$H/$L/app.cleanbox.escritorio" "$H/Library/WebKit/app.cleanbox.escritorio" "$H/T/com.apple.WebKit.GPU+app.cleanbox.escritorio"
echo '<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.electron.smowlcm</string></dict></plist>' > "$H/Applications/SmowlCM.app/Contents/Info.plist"
# Una copia de la app, para comprobar que se borra a sí misma.
A="$H/Applications/CleanBOX.app"; mkdir -p "$A/Contents/MacOS"; cp target/debug/cleanbox "$A/Contents/MacOS/CleanBOX"
echo '<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>app.cleanbox.escritorio</string><key>CFBundleExecutable</key><string>CleanBOX</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>' > "$A/Contents/Info.plist"
# Archivos grandes, apps, un programa abierto y copias de Time Machine, todo falso.
p Downloads 1; for f in "Documents/tesis.bin 70" "Downloads/peli.mov 60" "Downloads/disco.iso 110" "Documents/Codex/grande.bin 105"; do set -- $f; mkdir -p "$H/$(dirname "$1")"; dd if=/dev/zero of="$H/$1" bs=1048576 count="$2" 2>/dev/null; done
una() { p "Applications/$1.app/Contents" 3; echo "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>CFBundleIdentifier</key><string>com.prueba.$1</string></dict></plist>" > "$H/Applications/$1.app/Contents/Info.plist"; }
una Vieja; una Falsa; una Ajena; p $L/com.prueba.Vieja 2; p "Library/Application Support/com.prueba.Vieja" 2; p $L/com.prueba.ViejaOtra 2
mkdir "$H/Applications/Falsa.app/Contents/MacOS"; echo 'fn main(){std::thread::sleep(std::time::Duration::from_secs(60))}' | rustc -o "$H/Applications/Falsa.app/Contents/MacOS/Falsa" - || exit 1; "$H/Applications/Falsa.app/Contents/MacOS/Falsa" 60 & falsa=$!
chmod 555 "$H/Applications/Ajena.app"; trap 'kill $falsa 2>/dev/null; chmod -R u+w "$H"; rm -rf "$H"' EXIT
dd if=/dev/zero of="$H/Documents/vieja.bin" bs=1048576 count=55 2>/dev/null; touch -t 202301010000 "$H/Documents/vieja.bin"
# Un proyecto recreable, una carpeta "bin" que no lo es y un archivo repetido.
p Proyectos/web/node_modules 8; echo '{}' > "$H/Proyectos/web/package.json"; p Proyectos/scripts/bin 8
for f in "Documents/tema.bin" "Downloads/tema (1).bin"; do dd if=/dev/zero of="$H/$f" bs=1048576 count=3 2>/dev/null; done
# Viene de una versión anterior que tenía permiso para Música.
D="$H/Library/Application Support/app.cleanbox.escritorio"; mkdir -p "$D"; echo '{"version":"0.4.2","dados":["musica"]}' > "$D/preferencias.json"
printf '2026-12-20-171917\n2026-12-26-012023\n' > "$H/copias"
cat > "$H/tmutil" <<T
#!/bin/sh
if [ \$1 = destinationinfo ]; then echo "Name : T7"; exit; fi
if [ \$1 = localsnapshot ]; then echo 2026-12-27-090000 >> "$H/copias"; exit; fi
if [ \$1 = listlocalsnapshotdates ]; then cat "$H/copias"; exit; fi
case \$2 in 2026-12-20*) echo 'Operation not permitted' >&2; exit 1;; esac
grep -v "\$2" "$H/copias" > "$H/copias.n"; mv "$H/copias.n" "$H/copias"
T
# La copia del 26 es la base de la próxima en el disco externo. La ficha va en hora universal.
base=$(date -ju -f %s "$(date -j -f %Y-%m-%d-%H%M%S 2026-12-26-012023 +%s)" +%Y-%m-%dT%H:%M:%SZ)
cat > "$H/defaults" <<T
#!/bin/sh
[ \$1 = export ] || { echo 1; exit; }
echo '<dict><key>ReferenceLocalSnapshotDate</key><date>$base</date><key>SnapshotDates</key><array><date>2024-09-10T10:22:56Z</date></array></dict>'
T
chmod +x "$H/tmutil" "$H/defaults"
# Una app que ya no está, y otra de la que solo queda algo con nombre parecido al de una instalada.
p "Library/Application Support/com.borrada.Antigua" 25; p $L/com.borrada.Antigua 2; p $L/com.smowl.registro 2
# Virus inventados: archivos inofensivos con un texto que solo busca una regla hecha para esta prueba.
mkdir -p "$H/reglas" "$H/Library/LaunchAgents" "$H/.escondido" "$H/Applications/Mala.app/Contents/MacOS"
echo 'rule P { meta: description = "PRUEBA.INVENTADA" strings: $a = "cleanbox-muestra-inofensiva" condition: $a }' > "$H/reglas/XProtect.yara"
ficha() { echo "<?xml version=\"1.0\"?><plist version=\"1.0\"><dict><key>Label</key><string>$1</string><key>ProgramArguments</key><array>$2</array></dict></plist>" > "$H/Library/LaunchAgents/$1.plist"; }
echo 'extern "C"{fn signal(a:i32,b:usize)->usize;} static M:&str="cleanbox-muestra-inofensiva"; fn main(){unsafe{signal(15,1);} println!("{}",M); std::thread::sleep(std::time::Duration::from_secs(60))}' | rustc -o "$H/Applications/Mala.app/Contents/MacOS/Mala" - || exit 1
echo '<?xml version="1.0"?><plist version="1.0"><dict><key>CFBundleIdentifier</key><string>com.inventada.Mala</string></dict></plist>' > "$H/Applications/Mala.app/Contents/Info.plist"
"$H/Applications/Mala.app/Contents/MacOS/Mala" >/dev/null & mala=$!; disown $mala
printf 'cleanbox-muestra-inofensiva' > "$H/Downloads/factura.pdf"; cp "$H/Applications/Falsa.app/Contents/MacOS/Falsa" "$H/.escondido/agente"
ficha com.inventada.arranque "<string>$H/Applications/Mala.app/Contents/MacOS/Mala</string>"; ficha com.inventada.raro "<string>$H/.escondido/agente</string>"; ficha com.inventada.normal "<string>/bin/ls</string>"
trap 'kill -9 $falsa $mala 2>/dev/null; chmod -R u+w "$H"; rm -rf "$H"' EXIT
mkdir "$H/.Trash/carpeta vieja"; echo x > "$H/.Trash/carpeta vieja/dato"; echo x > "$H/.Trash/se queda"
# Una versión nueva cuya descarga no es la que se firmó.
mkdir "$H/version"; echo cambiada > "$H/version/CleanBOX_9.9.9_aarch64.dmg"
node -e 'console.log(JSON.stringify({mac:{version:"9.9.9",etiqueta:"v9.9.9",firma:require("fs").readFileSync("pruebas/firma_mac.txt","utf8"),novedades:["Una mejora inventada"]}}))' > "$H/version/versiones.json"
cp pruebas/iphone.json "$H/"
CLEANBOX_VERSIONES="$H/version" CLEANBOX_CASA="$H" CLEANBOX_MEDIR=1 "$A/Contents/MacOS/CleanBOX" 2> "$H/log" & a=$!
for _ in $(seq 250); do grep -qE 'FIN correcto|FALLO|panicked' "$H/log" && break; sleep 0.2; done
for _ in $(seq 40); do [ -e "$A" ] || break; sleep 0.2; done
kill "$a" 2>/dev/null && echo "NO SE CERRÓ SOLA"; wait "$a" 2>/dev/null
cat "$H/log"
mal=0
grep -q 'FIN correcto' "$H/log" || mal=1
hay() { [ -e "$H/$1" ] || { echo "FALTA $1"; mal=1; }; }
no() { [ ! -e "$H/$1" ] || { echo "SOBRA $1"; mal=1; }; }
hay $L/com.electron.smowlcm.ShipIt/datos; hay Documentos/datos; hay .cache/codex-runtimes/datos; hay Library/Logs/uno/datos
hay $L/JetBrains/IntelliJIdea2026.2/datos; hay $L/JetBrains/IntelliJIdea2025.2/datos
no .npm/_cacache; no $L/pip; no $L/bueno.ShipIt; no .nuget/packages; no $L/rara
no Applications/CleanBOX.app; no $L/app.cleanbox.escritorio; no Library/WebKit/app.cleanbox.escritorio; no "Library/Application Support/app.cleanbox.escritorio"; no "T/com.apple.WebKit.GPU+app.cleanbox.escritorio"
hay Applications/SmowlCM.app; no permisos
no Proyectos/web/node_modules; hay .Vaciada/node_modules/datos; hay Proyectos/web/package.json; hay Proyectos/scripts/bin/datos
hay Documents/tema.bin; no "Downloads/tema (1).bin"; no ".Vaciada/tema (1).bin"
no Downloads/peli.mov; hay .Vaciada/peli.mov; no Downloads/disco.iso; no .Vaciada/disco.iso; hay Documents/Codex/grande.bin
no Applications/Vieja.app; hay .Vaciada/Vieja.app; no $L/com.prueba.Vieja; hay $L/com.prueba.ViejaOtra; hay "Library/Application Support/com.prueba.Vieja/datos"
hay Applications/Falsa.app; hay Applications/Ajena.app; pgrep -f "$H/Applications/Falsa.app" >/dev/null && { echo "Falsa SIGUE"; mal=1; }
[ "$(tr "\n" " " < "$H/copias")" = "2026-12-20-171917 2026-12-27-090000 " ] || { echo "COPIAS MAL"; mal=1; }
no ".Vaciada/carpeta vieja"; hay ".Vaciada/se queda"; no "Library/Application Support/com.borrada.Antigua"; hay $L/com.smowl.registro/datos; hay Documents/tesis.bin; no .Vaciada/tesis.bin; no .Trash/peli.mov; hay .Vaciada/_cacache/datos; hay .Vaciada/pip/datos; no .Vaciada/packages
no Applications/Mala.app; no Library/LaunchAgents/com.inventada.arranque.plist; no Downloads/factura.pdf; no Library/LaunchAgents/com.inventada.raro.plist; hay .escondido/agente; hay Library/LaunchAgents/com.inventada.normal.plist; hay .Vaciada/Mala.app
pgrep -f "$H/Applications/Mala.app" >/dev/null && { echo "Mala SIGUE"; mal=1; }
[ $mal = 0 ] && echo "ARCHIVOS CORRECTOS"
exit $mal
