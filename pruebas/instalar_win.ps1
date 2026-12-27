# Instala CleanBOX sin ventanas, comprueba que se abre y la desinstala. Solo para el equipo de pruebas de GitHub.
$ErrorActionPreference = 'Stop'
if (-not $env:GITHUB_ACTIONS) { throw 'Instala y desinstala de verdad: solo en GitHub.' }
$i = Get-ChildItem target/release/bundle/nsis/*-setup.exe | Select-Object -First 1
"Instalador: $($i.Name), $([math]::Round($i.Length / 1MB, 1)) MB"
Start-Process $i.FullName -ArgumentList '/S' -Wait
$d = Join-Path $env:LOCALAPPDATA 'CleanBOX'
$exe = Get-ChildItem $d -Filter *.exe | Where-Object Name -ne 'uninstall.exe' | Select-Object -First 1
if (-not $exe) { throw "No está instalada en $d" }
$p = Start-Process $exe.FullName -PassThru
Start-Sleep 8
if ($p.HasExited) { throw "Se cerró sola con $($p.ExitCode)" }
$p.Refresh(); if (-not $p.MainWindowHandle) { throw 'No ha abierto la ventana' }
"bien: abre su ventana, «$($p.MainWindowTitle)»"
$null = $p.CloseMainWindow(); if (-not $p.WaitForExit(10000)) { throw 'No se cierra al cerrar la ventana' }
'bien: al cerrar la ventana no queda abierta'
Start-Process (Join-Path $d 'uninstall.exe') -ArgumentList '/S' -Wait; Start-Sleep 4
if (Test-Path $exe.FullName) { throw 'No se ha desinstalado' }
'bien: se desinstala'
