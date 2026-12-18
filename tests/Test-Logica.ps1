# Tests de la logica pura de ManoSegura 2.4 (sin tocar ventanas ni ejecutar comandos).
# Uso en Windows:  powershell -NoProfile -ExecutionPolicy Bypass -File tests\Test-Logica.ps1
$ErrorActionPreference = 'Stop'
. (Join-Path (Split-Path -Parent $PSScriptRoot) 'ManoSegura.Logica.ps1')
$script:fallos = 0; $script:total = 0
function Comprobar([string]$nombre, [bool]$condicion) {
  $script:total++
  if ($condicion) { Write-Output "OK    $nombre" } else { $script:fallos++; Write-Output "FALLO $nombre" }
}

# Niveles
Comprobar 'ver < control < consola' ((Get-NivelValor 'ver') -lt (Get-NivelValor 'control') -and (Get-NivelValor 'control') -lt (Get-NivelValor 'consola'))
Comprobar 'screenshot exige ver' ((Get-NivelComando 'screenshot') -eq 'ver')
Comprobar 'click exige control' ((Get-NivelComando 'click') -eq 'control')
Comprobar 'console exige consola' ((Get-NivelComando 'console') -eq 'consola')
Comprobar 'solo-lectura bloquea control' (-not (Test-NivelPermitido 'control' 'consola' $true))
Comprobar 'solo-lectura permite ver' (Test-NivelPermitido 'ver' 'consola' $true)
Comprobar 'techo ver bloquea consola' (-not (Test-NivelPermitido 'consola' 'ver' $false))

# Coordenadas
Comprobar 'coordenada dentro' (Test-CoordenadaEnVentana 10 10 800 600)
Comprobar 'coordenada fuera derecha' (-not (Test-CoordenadaEnVentana 800 10 800 600))
Comprobar 'coordenada negativa' (-not (Test-CoordenadaEnVentana -1 10 800 600))

# Esquema de pasos
Comprobar 'paso click valido' ($null -eq (Test-PasoValido ([pscustomobject]@{ Cmd='click'; Args=@('10','20','right') })))
Comprobar 'paso desconocido rechazado' ($null -ne (Test-PasoValido ([pscustomobject]@{ Cmd='borrar'; Args=@() })))
Comprobar 'click sin coordenadas rechazado' ($null -ne (Test-PasoValido ([pscustomobject]@{ Cmd='click'; Args=@('a') })))
Comprobar 'drag valido' ($null -eq (Test-PasoValido ([pscustomobject]@{ Cmd='drag'; Args=@('0','0','100','50') })))
Comprobar 'console vacia rechazada' ($null -ne (Test-PasoValido ([pscustomobject]@{ Cmd='console'; Args=@('') })))

# Consola: lista blanca y bloqueo duro
Comprobar 'git status permitido' ($null -eq (Test-ComandoConsola 'git status' @()))
Comprobar 'dir permitido' ($null -eq (Test-ComandoConsola 'dir C:\' @()))
Comprobar 'comando fuera de lista rechazado' ($null -ne (Test-ComandoConsola 'miprograma --haz-lo-que-sea' @()))
Comprobar 'format bloqueado' ($null -ne (Test-ComandoConsola 'format C:' @()))
Comprobar 'shutdown bloqueado' ($null -ne (Test-ComandoConsola 'shutdown /s' @()))
Comprobar 'Remove-Item -Recurse bloqueado' ($null -ne (Test-ComandoConsola 'Remove-Item C:\datos -Recurse' @()))
Comprobar 'iex bloqueado' ($null -ne (Test-ComandoConsola 'iex (New-Object Net.WebClient)' @()))
Comprobar 'encadenado con parte mala rechazado' ($null -ne (Test-ComandoConsola 'git status; shutdown /s' @()))
Comprobar 'encadenado bueno permitido' ($null -eq (Test-ComandoConsola 'git status; git log --oneline -3' @()))
Comprobar 'lista blanca propia sustituye' ($null -eq (Test-ComandoConsola 'miprograma --ok' @('miprograma')))
Comprobar 'expansion $ bloqueada' ($null -ne (Test-ComandoConsola 'echo $env:PATH' @()))

# Token
$tok = New-TokenLocal
Comprobar 'token de 32 hex' ($tok -match '^[0-9a-f]{32}$')
Comprobar 'tokens distintos' ((New-TokenLocal) -ne $tok)


# 2.1: capturas economicas y lotes
Comprobar 'escala reduce a 960' ((Get-EscalaCaptura 1920 960) -eq 0.5)
Comprobar 'escala no amplia' ((Get-EscalaCaptura 800 960) -eq 1.0)
$conv = Convert-CoordenadaImagen 100 50 0.5
Comprobar 'coordenada eco a real' ($conv.X -eq 200 -and $conv.Y -eq 100)
Comprobar 'region zoom valida' (Test-RegionValida 10 10 100 50 800 600)
Comprobar 'region zoom fuera rechazada' (-not (Test-RegionValida 750 10 100 50 800 600))
Comprobar 'hash estable' ((Get-HashBytes ([Text.Encoding]::UTF8.GetBytes('hola'))) -eq (Get-HashBytes ([Text.Encoding]::UTF8.GetBytes('hola'))))
Comprobar 'hash distinto si cambia' ((Get-HashBytes ([Text.Encoding]::UTF8.GetBytes('hola'))) -ne (Get-HashBytes ([Text.Encoding]::UTF8.GetBytes('hola!'))))
Comprobar 'ahorro 75 por ciento' ((Get-AhorroPct 25 100) -eq 75)
Comprobar 'ahorro nunca negativo' ((Get-AhorroPct 200 100) -eq 0)
$lote = Test-LoteValido @([pscustomobject]@{Cmd='tree';Args=@()},[pscustomobject]@{Cmd='click-name';Args=@('Guardar')},[pscustomobject]@{Cmd='console';Args=@('git status')})
Comprobar 'lote valido nivel consola' ($null -eq $lote.Motivo -and $lote.NivelMax -eq 'consola' -and $lote.N -eq 3)
Comprobar 'lote con paso malo rechazado' ($null -ne (Test-LoteValido @([pscustomobject]@{Cmd='borrar';Args=@()})).Motivo)
Comprobar 'tree exige ver' ((Get-NivelComando 'tree') -eq 'ver')
Comprobar 'click-name exige control' ((Get-NivelComando 'click-name') -eq 'control')
Comprobar 'screenshot eco valido' ($null -eq (Test-PasoValido ([pscustomobject]@{ Cmd='screenshot'; Args=@('eco') })))
Comprobar 'screenshot zoom sin region rechazado' ($null -ne (Test-PasoValido ([pscustomobject]@{ Cmd='screenshot'; Args=@('zoom','1','2') })))
$rc = New-RespuestaCompacta @{ ok=$true; cmd='screenshot'; bytes=1234; sin_cambios=$false; ruido='fuera' }
Comprobar 'respuesta compacta sin ruido' ($rc -match '"bytes":1234' -and $rc -notmatch 'ruido')

# 2.2: mano guante (gestos) y multimonitor confinado
Comprobar 'gesto mover = abierta' ((Get-GestoAccion 'move') -eq 'abierta')
Comprobar 'gesto clic = pellizco' ((Get-GestoAccion 'click') -eq 'pellizco')
Comprobar 'gesto click-name = pellizco' ((Get-GestoAccion 'click-name') -eq 'pellizco')
Comprobar 'gesto arrastrar = agarrar' ((Get-GestoAccion 'drag') -eq 'agarrar')
Comprobar 'gesto scroll = rueda' ((Get-GestoAccion 'scroll') -eq 'rueda')
Comprobar 'gesto escribir = teclado' ((Get-GestoAccion 'type') -eq 'teclado')
Comprobar 'gesto consola = teclado' ((Get-GestoAccion 'console') -eq 'teclado')
Comprobar 'gesto captura = mirar' ((Get-GestoAccion 'screenshot') -eq 'mirar')
Comprobar 'gesto consentimiento = espera' ((Get-GestoAccion 'consentimiento') -eq 'espera')
Comprobar 'gesto focus = senalar' ((Get-GestoAccion 'focus') -eq 'senalar')
Comprobar 'gesto valido' (Test-GestoValido 'pellizco')
Comprobar 'gesto invalido rechazado' (-not (Test-GestoValido 'saludar'))
$monA = [pscustomobject]@{ DeviceName='\\.\DISPLAY1'; MonitorId='DEL 27'; Primary=$true;  Bounds=[pscustomobject]@{X=0;Y=0;Width=1920;Height=1080} }
$monB = [pscustomobject]@{ DeviceName='\\.\DISPLAY2'; MonitorId='LG 24';  Primary=$false; Bounds=[pscustomobject]@{X=1920;Y=0;Width=1920;Height=1080} }
$mons = @($monA, $monB)
Comprobar 'punto en monitor B' (Test-PuntoEnRect 2000 100 $monB.Bounds)
Comprobar 'punto fuera de monitor B' (-not (Test-PuntoEnRect 100 100 $monB.Bounds))
Comprobar 'ventana entera en B' (Test-RectEnMonitor ([pscustomobject]@{X=2000;Y=100;Width=800;Height=600}) $monB.Bounds)
Comprobar 'ventana a medias entre pantallas rechazada' (-not (Test-RectEnMonitor ([pscustomobject]@{X=1800;Y=100;Width=800;Height=600}) $monB.Bounds))
Comprobar 'monitor del centro en B' ((Get-MonitorDeRect ([pscustomobject]@{X=2000;Y=100;Width=800;Height=600}) $mons) -eq 1)
Comprobar 'monitor del centro en A' ((Get-MonitorDeRect ([pscustomobject]@{X=100;Y=100;Width=800;Height=600}) $mons) -eq 0)
$abs = Convert-VentanaAPantalla 50 60 ([pscustomobject]@{X=2000;Y=100;Width=800;Height=600})
Comprobar 'ventana a pantalla' ($abs.X -eq 2050 -and $abs.Y -eq 160)
$rel = Convert-PantallaAMonitor 2050 160 $monB.Bounds
Comprobar 'pantalla a monitor' ($rel.X -eq 130 -and $rel.Y -eq 160)
Comprobar 'elegir monitor por numero' ((Resolve-MonitorElegido '1' $mons) -eq 1)
Comprobar 'elegir monitor principal' ((Resolve-MonitorElegido 'principal' $mons) -eq 0)
Comprobar 'elegir monitor por nombre parcial' ((Resolve-MonitorElegido 'LG' $mons) -eq 1)
Comprobar 'elegir monitor inexistente = -1' ((Resolve-MonitorElegido '9' $mons) -eq -1)
Comprobar 'elegir monitor desconocido = -1' ((Resolve-MonitorElegido 'no-existe' $mons) -eq -1)
Comprobar 'monitor exige control' ((Get-NivelComando 'monitor') -eq 'control')
Comprobar 'paso monitor valido' ($null -eq (Test-PasoValido ([pscustomobject]@{ Cmd='monitor'; Args=@('1') })))
Comprobar 'paso monitor sin destino rechazado' ($null -ne (Test-PasoValido ([pscustomobject]@{ Cmd='monitor'; Args=@() })))
$rc2 = New-RespuestaCompacta @{ ok=$true; cmd='monitor'; monitor=1; mano=$true }
Comprobar 'respuesta compacta con monitor y mano' ($rc2 -match '"monitor":1' -and $rc2 -match '"mano":true')


# 2.3: sistema de diseno (estados semanticos, iconos, paleta)
Comprobar 'estado activa verde' ((Get-EstadoVisual 'activa').Color -eq 'verde')
Comprobar 'estado pausa ambar' ((Get-EstadoVisual 'pausa').Color -eq 'ambar')
Comprobar 'estado desactivada rojo' ((Get-EstadoVisual 'desactivada').Color -eq 'rojo')
Comprobar 'estado desconocido gris' ((Get-EstadoVisual 'loquesea').Color -eq 'gris')
Comprobar 'icono consola' ((Get-IconoAccion 'console') -eq '▸_')
Comprobar 'icono captura ojos' ((Get-IconoAccion 'screenshot') -eq '👀')
Comprobar 'paleta acento' ((Get-PaletaManoSegura).Acento -eq '#3DDC97')

# 2.4: control total + administrador
Comprobar 'modo sin fecha apagado' (-not (Test-ModoActivo $null (Get-Date)))
Comprobar 'modo vigente' (Test-ModoActivo ((Get-Date).AddMinutes(5).ToString('o')) (Get-Date))
Comprobar 'modo caducado' (-not (Test-ModoActivo ((Get-Date).AddMinutes(-5).ToString('o')) (Get-Date)))
Comprobar 'open exige total' ($null -ne (Test-AmbitoPermite 'open' $false))
Comprobar 'open con total' ($null -eq (Test-AmbitoPermite 'open' $true))
Comprobar 'sudo sin admin bloqueado' ((Test-ClasificarConsola 'sudo ls' @() @() $false $false).Clase -eq 'bloqueado')
Comprobar 'sudo con admin permitido' ((Test-ClasificarConsola 'sudo ls' @() @() $true $false).Clase -eq 'permitido')
Comprobar 'admin amplia lista' ((Test-ClasificarConsola 'dism /online' @() @() $true $false).Clase -eq 'permitido')
Comprobar 'dism sin admin/total bloqueado' ((Test-ClasificarConsola 'dism /online' @() @() $false $false).Clase -eq 'bloqueado')
Comprobar 'del destructivo confirmar' ((Test-ClasificarConsola 'del fichero.txt' @() @() $false $false).Clase -eq 'confirmar')
Comprobar 'format catastrofico siempre' ((Test-ClasificarConsola 'format c:' @() @() $true $true).Clase -eq 'bloqueado')
Comprobar 'shutdown confirmar no auto' ((Test-ClasificarConsola 'shutdown /s' @() @() $false $false).Clase -eq 'confirmar')
Comprobar 'paso open valido' ($null -eq (Test-PasoValido ([pscustomobject]@{ Cmd='open'; Args=@('notepad') })))
Comprobar 'open nivel control' ((Get-NivelComando 'open') -eq 'control')

Write-Output ""
Write-Output "$($script:total - $script:fallos)/$($script:total) tests OK"
if ($script:fallos) { exit 1 } else { exit 0 }
