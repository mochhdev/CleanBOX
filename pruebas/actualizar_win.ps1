# Instala la 1.1.1 publicada y la actualiza desde la app a la última de GitHub. Solo para el equipo de pruebas de GitHub.
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'Instala de verdad: solo en GitHub.' }
$lista = try { Invoke-RestMethod 'https://raw.githubusercontent.com/mochhdev/CleanBOX/main/versiones.json' } catch { $null }
if (-not $lista.windows) { 'AVISO: todavía no hay ninguna versión publicada para actualizar'; exit 0 }
$t = Join-Path $env:RUNNER_TEMP 'vieja-setup.exe'; $H = Join-Path $env:RUNNER_TEMP 'usuario'; New-Item -ItemType Directory -Force $H | Out-Null
Invoke-WebRequest 'https://github.com/mochhdev/CleanBOX/releases/download/v1.1.1-prueba/CleanBOX_1.1.1_x64-setup.exe' -OutFile $t
Start-Process $t -ArgumentList '/S' -Wait
$d = Join-Path $env:LOCALAPPDATA 'CleanBOX'
function Instalada { (Get-ChildItem $d -Filter *.exe | Where-Object Name -ne 'uninstall.exe' | Select-Object -First 1).VersionInfo.ProductVersion }
"antes: $(Instalada)"
$env:CLEANBOX_CASA = $H; $env:CLEANBOX_MEDIR = '1'; $env:CLEANBOX_SOY = '1.1.1'; $env:CLEANBOX_VERSIONES = 'github'; $env:CLEANBOX_GUION = "$PWD/pruebas/actualizar.js"
$log = Join-Path $env:RUNNER_TEMP 'actualizar.log'
$p = Start-Process target/debug/cleanbox.exe -PassThru -RedirectStandardError $log
$sale = $p.WaitForExit(90000); Get-Content $log | Select-String 'disponible|FALLO'
if (-not $sale) { Stop-Process -Id $p.Id; throw 'MAL: no se ha cerrado para actualizarse' }
foreach ($i in 1..40) { if ((Instalada) -like "$($lista.windows.version)*") { break }; Start-Sleep 1 }
"después: $(Instalada)"
if ((Instalada) -notlike "$($lista.windows.version)*") { throw 'MAL: no se ha actualizado' }
$abierta = $null
foreach ($i in 1..20) { $abierta = Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith($d) -and $_.MainWindowHandle }; if ($abierta) { break }; Start-Sleep 1 }
if (-not $abierta) { throw 'MAL: no se ha vuelto a abrir' }
'ACTUALIZACIÓN CORRECTA'
$abierta | Stop-Process
