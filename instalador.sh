#!/bin/bash
# Crea salida/CleanBOX_VERSION_aarch64.dmg a partir de salida/CleanBOX.app.
set -euo pipefail
cd "$(dirname "$0")"
A=salida/CleanBOX.app
V=$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$A/Contents/Info.plist")
D="salida/CleanBOX_${V}_aarch64.dmg"
T=$(mktemp -d); trap 'rm -rf "$T"' EXIT
ditto "$A" "$T/CleanBOX.app"
ln -s /Applications "$T/Applications"
cat > "$T/Cómo instalar.txt" <<'I'
1. Arrastra CleanBOX a la carpeta Applications.
2. Ábrela desde Aplicaciones. macOS avisará de que no puede verificarla, porque no está registrada en Apple. Cierra el aviso.
3. Ve a Ajustes del Sistema > Privacidad y seguridad, baja hasta el final y pulsa «Abrir igualmente». Solo hace falta la primera vez.
4. Expulsa este disco. Ya puedes borrar el archivo .dmg.
I
rm -f salida/*.dmg
hdiutil create -quiet -volname CleanBOX -srcfolder "$T" -fs HFS+ -format UDZO -imagekey zlib-level=9 "$D"
hdiutil verify -quiet "$D"
echo "Creado $D: $(du -h "$D" | cut -f1)"
