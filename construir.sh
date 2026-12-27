#!/bin/bash
# Prepara las pantallas, compila y crea salida/CleanBOX.app y salida/CleanBOX.zip, sin instalarla.
# Se firma siempre con el mismo certificado anónimo, "CleanBOX": así macOS sabe que la versión nueva
# es la misma app y conserva los permisos de cada usuario. Está fuera del proyecto y no se comparte.
# Sin ese certificado, "./construir.sh anonima" crea una app para uno mismo.
set -euo pipefail
cd "$(dirname "$0")"
command -v cargo >/dev/null || PATH="$(ls -d "$HOME"/.rustup/toolchains/stable-*/bin | head -1):$PATH"
rm -rf app/dist && mkdir -p app/dist
cp -R app/ui/index.html app/ui/estilo.css app/ui/letra app/dist/
# TypeScript sin herramientas extra: Node quita los tipos.
node --no-warnings -e 'const m=require("module"),f=require("fs");for(const n of ["app","iphone"])f.writeFileSync(`app/dist/${n}.js`,m.stripTypeScriptTypes(f.readFileSync(`app/ui/${n}.ts`,"utf8"),{mode:"strip"}).replace(/[ \t]+$/gm,""))'
[ "${1:-}" = pantallas ] && exit 0
FIRMA="$HOME/Library/Application Support/CleanBOX-firma"
# Con otra firma, todos perderían sus permisos: mejor no crear nada.
[ "${1:-}" = anonima ] || [ -f "$FIRMA/firma.keychain-db" ] || { echo "Falta el certificado de CleanBOX. Para crear una app para ti: ./construir.sh anonima"; exit 1; }
# Las rutas de este equipo no se quedan escritas en el programa.
RUSTFLAGS="--remap-path-prefix=$HOME=/" cargo build --release -p cleanbox --features tauri/custom-protocol
A=salida/CleanBOX.app
rm -rf "$A" && mkdir -p "$A/Contents/MacOS" "$A/Contents/Resources"
cp target/release/cleanbox "$A/Contents/MacOS/CleanBOX"
# El rust-objcopy de esta instalación de Rust falla; strip de macOS hace lo mismo.
strip -x "$A/Contents/MacOS/CleanBOX" 2>/dev/null
cp app/src-tauri/icons/icon.icns "$A/Contents/Resources/"
cat > "$A/Contents/Info.plist" <<'P'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleName</key><string>CleanBOX</string>
<key>CFBundleExecutable</key><string>CleanBOX</string>
<key>CFBundleIdentifier</key><string>app.cleanbox.escritorio</string>
<key>CFBundleIconFile</key><string>icon</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>VERSION</string>
<key>CFBundleVersion</key><string>1</string>
<key>CFBundleDevelopmentRegion</key><string>es</string>
<key>NSDownloadsFolderUsageDescription</key><string>Para medir lo que ocupa y buscar qué limpiar. Nada sale de tu Mac.</string>
<key>NSDesktopFolderUsageDescription</key><string>Para medir lo que ocupa y buscar qué limpiar. Nada sale de tu Mac.</string>
<key>NSDocumentsFolderUsageDescription</key><string>Para medir lo que ocupa y buscar qué limpiar. Nada sale de tu Mac.</string>
<key>NSAppleMusicUsageDescription</key><string>Para medir lo que ocupa la música de tu Mac. No sale de tu Mac.</string>
<key>NSAppleEventsUsageDescription</key><string>Para pedirle a Finder que vacíe la Papelera cuando tú lo pulses.</string>
<key>LSMinimumSystemVersion</key><string>12.0</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
P
# La versión se escribe solo en app/src-tauri/Cargo.toml y tauri.conf.json.
sed -i '' "s/VERSION/$(sed -n 's/^version = "\(.*\)"/\1/p' app/src-tauri/Cargo.toml)/" "$A/Contents/Info.plist"
if [ "${1:-}" = anonima ]; then
  codesign --force --sign - "$A"
else
  security unlock-keychain -p "$(cat "$FIRMA/clave")" "$FIRMA/firma.keychain-db"
  HUELLA=1776567B968E04285B27B3505A6077B75D8083B1
  codesign --force --sign "$HUELLA" --keychain "$FIRMA/firma.keychain-db" "$A"
  codesign --verify --strict "-R=identifier \"app.cleanbox.escritorio\" and certificate leaf = H\"$HUELLA\"" "$A"
fi
rm -f salida/*.zip && ditto -c -k --keepParent "$A" salida/CleanBOX.zip
echo "Creada $A: $(du -sh "$A" | cut -f1)"
./instalador.sh
