# Crea un usuario falso, recorre la app real sobre él y comprueba los archivos al final.
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$H = Join-Path ([IO.Path]::GetTempPath()) "cleanbox-$PID"; $fuera = "$H-fuera"
function P($r, $mb) { $f = Join-Path $H $r; New-Item -ItemType Directory -Force (Split-Path $f) | Out-Null; [IO.File]::WriteAllBytes($f, [byte[]]::new($mb * 1MB)) }
New-Item -ItemType Directory -Force $H, "$H/.Trash", $fuera | Out-Null
P 'AppData/Local/Google/Chrome/User Data/Default/Cache/datos' 40
P 'AppData/Local/Google/Chrome/User Data/Default/Login Data' 1
P 'AppData/Local/npm-cache/_cacache/datos' 60; P 'AppData/Local/pip/Cache/datos' 30; P '.nuget/packages/datos' 50
P 'Downloads/peli.mp4' 60; P 'Downloads/disco.iso' 110; P 'Documents/tesis.bin' 70; P 'Documents/Codex/grande.bin' 105
P 'Documents/tema.bin' 3; P 'Downloads/tema (1).bin' 3
P 'Proyectos/web/node_modules/datos' 8; '{}' | Set-Content "$H/Proyectos/web/package.json"; P 'Proyectos/scripts/bin/datos' 8
P '.Trash/carpeta vieja/dato' 1; P '.Trash/se queda' 1
# Una unión dentro de la caché que lleva a otra carpeta: limpiar no puede tocar lo de fuera.
[IO.File]::WriteAllBytes("$fuera/importante", [byte[]]::new(1MB)); New-Item -ItemType Junction -Path "$H/AppData/Local/pip/Cache/fuera" -Target $fuera | Out-Null
New-Item -ItemType Directory -Force "$H/AppData/Roaming/app.cleanbox.escritorio" | Out-Null
'{"version":"0.4.2"}' | Set-Content "$H/AppData/Roaming/app.cleanbox.escritorio/preferencias.json"
# Un archivo sin usar desde hace años y otro que Windows tiene en Recientes.
P 'Documents/vieja.bin' 55; $v = Get-Item "$H/Documents/vieja.bin"; $v.LastWriteTime = $v.CreationTime = [datetime]'2023-01-01'
$rec = "$H/AppData/Roaming/Microsoft/Windows/Recent"; New-Item -ItemType Directory -Force $rec | Out-Null
$w = New-Object -ComObject WScript.Shell; $l = $w.CreateShortcut("$rec\peli.mp4.lnk"); $l.TargetPath = "$H\Downloads\peli.mp4"; $l.Save()
# Lo que deja la app que se quita, y carpetas parecidas que no se pueden ofrecer.
P 'AppData/Roaming/Vieja/ajustes' 2; P 'AppData/Local/Prueba/Vieja/datos' 2; P 'AppData/Local/Vieja dos/datos' 2; P 'AppData/Roaming/Otra/ajustes' 2
'[{"nombre":"Vieja","fabricante":"Prueba","version":"1.0","usado":1672531200},{"nombre":"Otra","fabricante":"Prueba","version":"2.0"}]' | Set-Content "$H/programas.json"
# Otro disco, con un vídeo y un juego que no se puede ofrecer.
$disco = "$H-disco"; function D($r, $mb) { $f = Join-Path $disco $r; New-Item -ItemType Directory -Force (Split-Path $f) | Out-Null; [IO.File]::WriteAllBytes($f, [byte[]]::new($mb * 1MB)) }
D 'Viajes/viaje.mp4' 130; D 'Juegos/Uno/uno.exe' 1; D 'Juegos/Uno/motor.dll' 1; D 'Juegos/Uno/datos/datos.pak' 140; $env:CLEANBOX_DISCO = $disco
# Una versión nueva cuya descarga no es la que se firmó.
$nv = "$H-version"; New-Item -ItemType Directory -Force $nv | Out-Null; 'cambiada' | Set-Content "$nv/CleanBOX_9.9.9_x64-setup.exe"
@{ windows = @{ version = '9.9.9'; etiqueta = 'v9.9.9'; firma = [IO.File]::ReadAllText("$PWD/pruebas/firma_windows.txt"); novedades = @('Una mejora inventada') } } | ConvertTo-Json -Depth 5 | Set-Content "$nv/versiones.json"; $env:CLEANBOX_VERSIONES = $nv
Copy-Item pruebas/iphone.json $H; $env:CLEANBOX_CASA = $H; $env:CLEANBOX_MEDIR = '1'
$log = "$H-log"; $a = Start-Process target/debug/cleanbox.exe -PassThru -RedirectStandardError $log -RedirectStandardOutput "$log-2"
New-Item -ItemType Directory -Force capturas | Out-Null; $n = 0
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
for ($i = 0; $i -lt 900; $i++) {
  $t = Get-Content $log -Raw -Encoding utf8 -ErrorAction SilentlyContinue
  $pide = ([regex]::Matches("$t", 'captura: (\w+)')).Count
  if ($pide -gt $n) {
    $nombre = ([regex]::Matches($t, 'captura: (\w+)'))[$n].Groups[1].Value; $n++
    try { $b = [Windows.Forms.Screen]::PrimaryScreen.Bounds; $m = [Drawing.Bitmap]::new($b.Width, $b.Height); [Drawing.Graphics]::FromImage($m).CopyFromScreen($b.Location, [Drawing.Point]::Empty, $b.Size); $m.Save("$PWD/capturas/$nombre.png") } catch { "sin captura: $_" }
  }
  if ("$t" -match 'FIN correcto|FALLO|panicked' -or $a.HasExited) { break }
  Start-Sleep -Milliseconds 200
}
if (-not $a.WaitForExit(15000)) { 'NO SE CERRÓ SOLA'; Stop-Process $a; $mal = 1 }
Start-Sleep 4
$t = Get-Content $log -Raw -Encoding utf8; $t
if ("$t" -notmatch 'FIN correcto') { $mal = 1 }
function Hay($r) { if (-not (Test-Path -LiteralPath (Join-Path $H $r))) { "FALTA $r"; $script:mal = 1 } }
function No($r) { if (Test-Path -LiteralPath (Join-Path $H $r)) { "SOBRA $r"; $script:mal = 1 } }
Hay 'AppData/Local/Google/Chrome/User Data/Default/Login Data'; No 'AppData/Local/npm-cache/_cacache/datos'; No 'AppData/Local/pip/Cache/datos'; No '.nuget/packages/datos'
if (-not (Test-Path "$fuera/importante")) { 'SE HA SALIDO POR LA UNIÓN'; $mal = 1 }
No 'Downloads/peli.mp4'; No 'Downloads/disco.iso'; Hay 'Documents/tesis.bin'; Hay 'Documents/Codex/grande.bin'
No 'AppData/Roaming/Vieja'; No 'AppData/Local/Prueba/Vieja'; Hay 'AppData/Local/Vieja dos/datos'; Hay 'AppData/Roaming/Otra/ajustes'; Hay 'Documents/vieja.bin'
Hay 'Documents/tema.bin'; No 'Downloads/tema (1).bin'
No 'Proyectos/web/node_modules'; Hay 'Proyectos/web/package.json'; Hay 'Proyectos/scripts/bin/datos'
Hay '.Vaciada/se queda'; No '.Vaciada/carpeta vieja'; Hay '.Vaciada/peli.mp4'; No '.Vaciada/disco.iso'
if ((Get-Content "$H/programas.json" -Raw) -match 'Vieja') { 'Vieja SIGUE'; $mal = 1 }
No 'AppData/Roaming/app.cleanbox.escritorio'
if ((Test-Path "$disco/Viajes/viaje.mp4") -or -not (Test-Path "$disco/Juegos/Uno/datos/datos.pak")) { 'OTRO DISCO MAL'; $mal = 1 }
if ($mal) { exit 1 }
'ARCHIVOS CORRECTOS'
Remove-Item -Recurse -Force $H, $fuera, $disco, $nv -ErrorAction SilentlyContinue
