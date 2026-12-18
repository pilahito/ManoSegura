# ManoSegura 2.4 - logica pura (sin Windows Forms ni Win32): validacion de pasos,
# limites de coordenadas, niveles de consentimiento y lista de comandos de consola.
# Se carga con dot-source desde ManoSegura.ps1 y desde tests\Test-Logica.ps1.

$script:ManoNiveles = @{ 'ver' = 1; 'control' = 2; 'consola' = 3 }
$script:ManoComandosPaso = @('focus','screenshot','click','move','drag','type','paste','key','scroll','wait','console','tree','click-name','click-eco','move-eco','monitor','open')

# Comandos de consola permitidos por defecto (solo el primer token; configurable).
$script:ManoConsolaDefecto = @(
  'dir','echo','whoami','hostname','ipconfig','ping','ver','date','time','where','type','findstr',
  'git','dotnet','cargo','rustc','npm','npx','node','python','py','pip','java','mvn','gradle',
  'get-childitem','get-content','get-process','get-service','get-date','get-location','test-path',
  'select-string','measure-object','get-command','get-help','get-computerinfo','systeminfo','tasklist'
)

# Patrones SIEMPRE bloqueados en consola, aunque el comando este en la lista blanca.
$script:ManoConsolaBloqueo = @(
  '(?i)\bformat\s+[a-z]:', '(?i)\bdel\s+/[sq]', '(?i)\brmdir\s+/s', '(?i)remove-item.*-recurse',
  '(?i)\bshutdown\b', '(?i)restart-computer', '(?i)stop-computer', '(?i)\bdiskpart\b',
  '(?i)reg\s+delete', '(?i)vssadmin\s+delete', '(?i)\bbcdedit\b', '(?i)net\s+user',
  '(?i)invoke-expression', '(?i)\biex\b', '(?i)-encodedcommand', '(?i)downloadstring',
  '(?i)invoke-webrequest', '(?i)invoke-restmethod', '(?i)\bcurl\b.*\|', '(?i)\bwget\b.*\|',
  '(?i)start-process.*-verb\s+runas', '(?i)set-executionpolicy', '(?i)disable.*defender',
  '(?i)clear-recyclebin', '(?i)\bcipher\s+/w', '(?i)takeown\b', '(?i)icacls\b.*grant'
)

function Get-NivelValor([string]$nivel) {
  $n = "$nivel".ToLower()
  if ($script:ManoNiveles.ContainsKey($n)) { return $script:ManoNiveles[$n] }
  return 0
}

# Nivel que exige cada comando/paso. '' = no exige (informacion/control local).
function Get-NivelComando([string]$cmd) {
  switch ("$cmd".ToLower()) {
    'screenshot' { return 'ver' }
    'tree' { return 'ver' }
    'list-windows' { return 'ver' }
    'monitors' { return 'ver' }
    'status' { return 'ver' }
    'console' { return 'consola' }
    'monitor' { return 'control' }
    { $_ -in 'focus','click','move','drag','type','paste','key','scroll','click-name','click-eco','move-eco','open' } { return 'control' }
    default { return '' }
  }
}

function Test-NivelPermitido([string]$exigido, [string]$maximo, [bool]$soloLectura) {
  if (-not $exigido) { return $true }
  if ($soloLectura -and $exigido -ne 'ver') { return $false }
  return (Get-NivelValor $exigido) -le (Get-NivelValor $maximo)
}

# Coordenada relativa dentro de la ventana (0,0 = esquina superior izquierda).
function Test-CoordenadaEnVentana([int]$x, [int]$y, [int]$ancho, [int]$alto) {
  return ($x -ge 0 -and $y -ge 0 -and $x -lt $ancho -and $y -lt $alto)
}

function Test-Entero([string]$s) { return ("$s" -match '^-?\d+$') }

# Valida un paso JSON ya convertido: @{ Cmd='click'; Args=@('10','20') }
# Devuelve $null si es valido o un texto con el motivo del rechazo.
function Test-PasoValido($paso) {
  $c = "$($paso.Cmd)".ToLower()
  if ($c -notin $script:ManoComandosPaso) { return "Paso no permitido: '$c'" }
  $a = @($paso.Args)
  switch ($c) {
    'focus'      { if ($a.Count -lt 1 -or -not "$($a[0])") { return 'focus necesita hwnd o titulo' } }
    'click'      { if ($a.Count -lt 2 -or -not (Test-Entero $a[0]) -or -not (Test-Entero $a[1])) { return 'click necesita x y enteros' }
                   if ($a.Count -gt 2 -and "$($a[2])" -notin 'left','right','double','middle') { return "boton de clic no valido: $($a[2])" } }
    'move'       { if ($a.Count -lt 2 -or -not (Test-Entero $a[0]) -or -not (Test-Entero $a[1])) { return 'move necesita x y enteros' } }
    'drag'       { if ($a.Count -lt 4) { return 'drag necesita x1 y1 x2 y2' }
                   foreach ($i in 0..3) { if (-not (Test-Entero $a[$i])) { return 'drag necesita coordenadas enteras' } } }
    'type'       { if (-not ($a -join ' ')) { return 'type necesita texto' }
                   if (($a -join ' ').Length -gt 5000) { return 'type: texto demasiado largo (max 5000)' } }
    'paste'      { if (-not ($a -join ' ')) { return 'paste necesita texto' }
                   if (($a -join ' ').Length -gt 20000) { return 'paste: texto demasiado largo (max 20000)' } }
    'key'        { if (-not ($a -join '')) { return 'key necesita una combinacion' } }
    'scroll'     { if ($a.Count -ge 1 -and -not (Test-Entero $a[0])) { return 'scroll necesita pasos enteros' } }
    'wait'       { if ($a.Count -ge 1 -and -not (Test-Entero $a[0])) { return 'wait necesita ms enteros' } }
    'console'    { $cmd = ($a -join ' '); if (-not $cmd) { return 'console necesita un comando' }
                   if ($cmd.Length -gt 1000) { return 'console: comando demasiado largo (max 1000)' } }
    'screenshot' { if ($a.Count -ge 1 -and "$($a[0])" -notin 'window','monitor','hwnd','eco','mini','zoom','full' -and "$($a[0])" -notmatch '\.(png|jpg)$') { return "screenshot: modo no valido: $($a[0])" }
                   if ("$($a[0])" -eq 'zoom' -and $a.Count -lt 5) { return 'screenshot zoom necesita x y w h' } }
    'tree'       { }
    'monitor'    { if ($a.Count -lt 1 -or -not "$($a[0])") { return 'monitor necesita numero, nombre o ventana' } }
    'click-name' { if (-not ($a -join ' ')) { return 'click-name necesita el nombre del elemento' } }
    'open'       { if (-not ($a -join ' ')) { return 'open necesita la aplicacion (solo en modo control total)' } }
    { $_ -in 'click-eco','move-eco' } { if ($a.Count -lt 2 -or -not (Test-Entero $a[0]) -or -not (Test-Entero $a[1])) { return "$c necesita x y enteros (coordenadas de la captura eco)" } }
  }
  return $null
}

# Comprueba un comando de consola contra lista blanca + bloqueo duro.
# Devuelve $null si se puede ejecutar o el motivo del rechazo.
function Test-ComandoConsola([string]$comando, [string[]]$permitidos) {
  $cmd = "$comando".Trim()
  if (-not $cmd) { return 'Comando vacio' }
  if ($cmd -match '[`$]') { return 'Bloqueado: el comando contiene ` o $ (expansion no permitida)' }
  foreach ($patron in $script:ManoConsolaBloqueo) {
    if ($cmd -match $patron) { return "Bloqueado por seguridad (patron destructivo): $comando" }
  }
  if ($cmd -match '[;&|]') {
    # Encadenar solo se permite si CADA parte pasa la lista blanca.
    foreach ($parte in ($cmd -split '[;&|]+')) {
      $p = $parte.Trim(); if (-not $p) { continue }
      $r = Test-ComandoConsola $p $permitidos
      if ($r) { return $r }
    }
    return $null
  }
  $primero = (($cmd -split '\s+')[0]).ToLower()
  $primero = $primero -replace '\.exe$',''
  $lista = if ($permitidos -and $permitidos.Count) { @($permitidos | ForEach-Object { "$_".ToLower() }) } else { $script:ManoConsolaDefecto }
  if ($primero -notin $lista) { return "Comando no esta en la lista blanca: '$primero'. Anadelo en config.json (ConsolaPermitidos) si confias en el." }
  return $null
}

# Genera un token local de emparejamiento (sin nube ni cuentas).
function New-TokenLocal {
  $bytes = New-Object byte[] 16
  [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
  return (($bytes | ForEach-Object { $_.ToString('x2') }) -join '')
}

# ---------- 2.1: capturas economicas (menos tokens para la IA) ----------
# Escala para que el ancho no supere $maxAncho (nunca amplia). 1.0 = tamano real.
function Get-EscalaCaptura([int]$ancho, [int]$maxAncho) {
  if ($ancho -le 0 -or $maxAncho -le 0) { return 1.0 }
  if ($ancho -le $maxAncho) { return 1.0 }
  return [math]::Round($maxAncho / $ancho, 4)
}
# Coordenada vista en la captura escalada -> coordenada real de la ventana.
function Convert-CoordenadaImagen([int]$x, [int]$y, [double]$escala) {
  if ($escala -le 0) { $escala = 1.0 }
  return [pscustomobject]@{ X = [int][math]::Round($x / $escala); Y = [int][math]::Round($y / $escala) }
}
# Region de zoom dentro de la ventana.
function Test-RegionValida([int]$x, [int]$y, [int]$w, [int]$h, [int]$ancho, [int]$alto) {
  return ($x -ge 0 -and $y -ge 0 -and $w -gt 0 -and $h -gt 0 -and ($x + $w) -le $ancho -and ($y + $h) -le $alto)
}
# Hash para detectar "sin cambios" sin enviar la imagen otra vez.
function Get-HashBytes([byte[]]$bytes) {
  $sha = [Security.Cryptography.SHA256]::Create()
  try { return (($sha.ComputeHash($bytes) | ForEach-Object { $_.ToString('x2') }) -join '') } finally { $sha.Dispose() }
}
# Porcentaje ahorrado frente a la captura completa (0-100, nunca negativo).
function Get-AhorroPct([long]$bytesEco, [long]$bytesFull) {
  if ($bytesFull -le 0) { return 0 }
  $pct = [int][math]::Round(100 * (1 - ($bytesEco / $bytesFull)))
  if ($pct -lt 0) { return 0 }; if ($pct -gt 100) { return 100 }; return $pct
}
# Valida un lote entero de una vez y devuelve @{ Motivo; NivelMax; N }.
function Test-LoteValido($steps) {
  $lista = @($steps)
  if (-not $lista.Count) { return [pscustomobject]@{ Motivo = 'Lote vacio'; NivelMax = ''; N = 0 } }
  if ($lista.Count -gt 50) { return [pscustomobject]@{ Motivo = 'Maximo 50 pasos por lote'; NivelMax = ''; N = $lista.Count } }
  $nivelMax = 'ver'
  foreach ($s in $lista) {
    $motivo = Test-PasoValido $s
    if ($motivo) { return [pscustomobject]@{ Motivo = $motivo; NivelMax = ''; N = $lista.Count } }
    $n = Get-NivelComando "$($s.Cmd)"
    if ($n -and (Get-NivelValor $n) -gt (Get-NivelValor $nivelMax)) { $nivelMax = $n }
  }
  return [pscustomobject]@{ Motivo = $null; NivelMax = $nivelMax; N = $lista.Count }
}
# Respuesta compacta de una linea para la IA: sin verborrea, solo lo util.
function New-RespuestaCompacta([hashtable]$datos) {
  $o = [ordered]@{}
  foreach ($k in @('ok','cmd','n','sin_cambios','ruta','w','h','orig_w','orig_h','escala','bytes','ahorro_pct','monitor','gesto','mano','ambito','admin','total','error','resultados')) {
    if ($datos.ContainsKey($k) -and $null -ne $datos[$k]) { $o[$k] = $datos[$k] }
  }
  return ($o | ConvertTo-Json -Compress -Depth 4)
}

# ---------- 2.2: mano guante (gestos), multimonitor confinado ----------
# Gesto de la mano segun lo que esta haciendo la IA. Nombres estables para la UI.
$script:ManoGestos = @('abierta','senalar','pellizco','agarrar','rueda','teclado','mirar','espera','oculta')
function Get-GestoAccion([string]$cmd) {
  switch ("$cmd".ToLower()) {
    { $_ -in 'move','move-eco' }        { return 'abierta' }   # desplazarse, mano abierta
    'focus'                             { return 'senalar' }   # apuntar a la ventana elegida
    { $_ -in 'click','click-name','click-eco' } { return 'pellizco' } # clic = pellizco
    'drag'                              { return 'agarrar' }   # arrastrar = mano cerrada agarrando
    'scroll'                            { return 'rueda' }     # gesto de rueda
    { $_ -in 'type','paste','key','console' }   { return 'teclado' }
    { $_ -in 'screenshot','tree','monitors','list-windows','status' } { return 'mirar' }
    { $_ -in 'wait','confirm','consentimiento','pause' } { return 'espera' } # mano en alto: espera permiso
    default                             { return 'abierta' }
  }
}
function Test-GestoValido([string]$gesto) { return ("$gesto".ToLower() -in $script:ManoGestos) }

# Rects como objetos con X,Y,Width,Height (compatibles con System.Drawing.Rectangle).
function Test-PuntoEnRect([int]$x, [int]$y, $rect) {
  return ($x -ge $rect.X -and $y -ge $rect.Y -and $x -lt ($rect.X + $rect.Width) -and $y -lt ($rect.Y + $rect.Height))
}
# La ventana entera dentro del monitor (confinamiento: nada a medias entre pantallas).
function Test-RectEnMonitor($rect, $monitor) {
  return ($rect.X -ge $monitor.X -and $rect.Y -ge $monitor.Y -and
          ($rect.X + $rect.Width) -le ($monitor.X + $monitor.Width) -and
          ($rect.Y + $rect.Height) -le ($monitor.Y + $monitor.Height))
}
# Indice del monitor que contiene el centro del rect; -1 si ninguno (ventana entre pantallas/fuera).
function Get-MonitorDeRect($rect, $monitores) {
  $cx = [int]($rect.X + $rect.Width / 2); $cy = [int]($rect.Y + $rect.Height / 2)
  $i = 0
  foreach ($m in @($monitores)) { if (Test-PuntoEnRect $cx $cy $m.Bounds) { return $i }; $i++ }
  return -1
}
# Coordenada relativa a la ventana -> absoluta de pantalla; y relativa al monitor.
function Convert-VentanaAPantalla([int]$x, [int]$y, $rectVentana) {
  return [pscustomobject]@{ X = $rectVentana.X + $x; Y = $rectVentana.Y + $y }
}
function Convert-PantallaAMonitor([int]$x, [int]$y, $monitor) {
  return [pscustomobject]@{ X = $x - $monitor.X; Y = $y - $monitor.Y }
}
# Eleccion de monitor por numero, nombre (parcial) o principal/primary. Devuelve indice o -1.
# $monitores: objetos con DeviceName, MonitorId, Primary, Bounds.
function Resolve-MonitorElegido([string]$spec, $monitores) {
  $lista = @($monitores); if (-not $lista.Count) { return -1 }
  $s = "$spec".Trim().ToLower()
  if (-not $s -or $s -in 'primary','principal') {
    for ($i = 0; $i -lt $lista.Count; $i++) { if ($lista[$i].Primary) { return $i } }
    return 0
  }
  if ($s -match '^\d+$') { $i = [int]$s; if ($i -lt $lista.Count) { return $i } else { return -1 } }
  for ($i = 0; $i -lt $lista.Count; $i++) { if ("$($lista[$i].DeviceName)".ToLower() -eq $s) { return $i } }
  for ($i = 0; $i -lt $lista.Count; $i++) {
    if ("$($lista[$i].DeviceName) $($lista[$i].MonitorId)".ToLower() -like "*$s*") { return $i }
  }
  return -1
}

# ---------- 2.3: sistema de diseno (estados semanticos e iconos del panel) ----------
# Situacion general -> presentacion profesional: texto ES/EN, color semantico
# (verde activo, ambar pausa/espera, rojo panico, gris inactivo) e icono.
function Get-EstadoVisual([string]$situacion) {
  switch ("$situacion".ToLower()) {
    'activa'      { return [pscustomobject]@{ Texto='ACTIVA';      TextoEn='ACTIVE';   Color='verde'; Icono='●' } }
    'pausa'       { return [pscustomobject]@{ Texto='EN PAUSA';    TextoEn='PAUSED';   Color='ambar'; Icono='❚❚' } }
    'espera'      { return [pscustomobject]@{ Texto='ESPERANDO PERMISO'; TextoEn='WAITING FOR PERMISSION'; Color='ambar'; Icono='✋' } }
    'desactivada' { return [pscustomobject]@{ Texto='DESACTIVADA'; TextoEn='DISABLED'; Color='rojo';  Icono='⛔' } }
    default       { return [pscustomobject]@{ Texto='INACTIVA';    TextoEn='INACTIVE'; Color='gris';  Icono='○' } }
  }
}
# Icono por tipo de accion para el registro reciente del panel.
function Get-IconoAccion([string]$accion) {
  switch ("$accion".ToLower()) {
    { $_ -in 'click','click-name','click-eco','drag','move','move-eco','scroll' } { return '🖱' }
    { $_ -in 'type','paste','key' } { return '⌨' }
    { $_ -in 'screenshot','tree','focus' } { return '👀' }
    'console' { return '▸_' }
    'monitor' { return '🖥' }
    'batch'   { return '≣' }
    'panico'  { return '⛔' }
    'pause'   { return '❚❚' }
    default   { return '·' }
  }
}
# Paleta oficial ManoSegura (hex) compartida por panel Windows, GTK y README.
function Get-PaletaManoSegura {
  return [pscustomobject]@{
    Fondo='#0E131A'; Tarjeta='#18212D'; Borde='#263445'; Acento='#3DDC97'
    Texto='#EBF0F5'; Suave='#96A3B2'; Verde='#3DDC97'; Ambar='#FFC440'
    Rojo='#EB5050'; Gris='#7A8794' }
}

# ---------- 2.4: control total + administrador (solo los activa el dueno) ----------
# Ambitos: 'ventana' (confinado, por defecto) y 'total' (todo el equipo, opt-in
# del dueno con caducidad). Administrador es ortogonal: privilegio via UAC en
# Windows o pkexec/sudo en Linux; la contrasena la escribe SIEMPRE el usuario
# en el aviso del sistema, ManoSegura nunca la ve ni la guarda.
$script:ManoConsolaAdminDefecto = @(
  'systemctl','journalctl','pacman','apt','dnf','ip','ss','lsblk','blkid','mount','umount',
  'modprobe','sysctl','service','sc','netsh','dism','sfc','chkdsk','defrag',
  'get-eventlog','get-disk','get-volume','get-netadapter')
$script:ManoConsolaCatastrofico = @(
  '(?i)\bformat\s+[a-z]:', '(?i)\bmkfs\b', '(?i)\bdd\s+if=', '(?i)\bdiskpart\b',
  '(?i)vssadmin\s+delete', '(?i)\bbcdedit\b', '(?i)disable.*defender', '(?i)\bcipher\s+/w')
$script:ManoConsolaConfirmar = @(
  '(?i)\brm\b', '(?i)\bdel\b', '(?i)remove-item', '(?i)\brmdir\b', '(?i)\bshutdown\b',
  '(?i)\breboot\b', '(?i)\bpoweroff\b', '(?i)restart-computer', '(?i)stop-computer',
  '(?i)systemctl\s+(stop|disable|mask|poweroff|reboot|halt)', '(?i)\bkill\b',
  '(?i)stop-process', '(?i)taskkill', '(?i)\breg\s+(delete|add)', '(?i)net\s+user',
  '(?i)\bchmod\b', '(?i)\bchown\b', '(?i)pacman\s+-R', '(?i)apt\s+(remove|purge)',
  '(?i)set-executionpolicy', '(?i)takeown\b', '(?i)icacls\b')

function Test-ModoActivo($hasta, [datetime]$ahora) {
  if (-not $hasta) { return $false }
  try { return ([datetime]::Parse("$hasta") -gt $ahora) } catch { return $false }
}
# Que exige cada comando segun el ambito. $null = vale; texto = motivo.
function Test-AmbitoPermite([string]$cmd, [bool]$totalActivo) {
  if ("$cmd".ToLower() -eq 'open' -and -not $totalActivo) {
    return 'Abrir aplicaciones exige el modo CONTROL TOTAL activado por el dueno (total on).' }
  return $null
}
# Clasifica un comando de consola: @{ Clase=permitido|confirmar|bloqueado; Motivo; Sudo; Comando }
function Test-ClasificarConsola([string]$comando, [string[]]$permitidos, [string[]]$permitidosAdmin,
                                [bool]$adminActivo, [bool]$totalActivo) {
  $cmd = "$comando".Trim()
  if (-not $cmd) { return [pscustomobject]@{ Clase='bloqueado'; Motivo='Comando vacio'; Sudo=$false; Comando=$cmd } }
  if ($cmd -match '[`$]') { return [pscustomobject]@{ Clase='bloqueado'; Motivo='Bloqueado: contiene ` o $ (expansion no permitida)'; Sudo=$false; Comando=$cmd } }
  $sudo = $false
  if ($cmd -match '^(?i)(sudo|pkexec)\s+(.*)$') {
    if (-not $adminActivo) {
      return [pscustomobject]@{ Clase='bloqueado'; Sudo=$true; Comando=$cmd
        Motivo='sudo exige el modo ADMINISTRADOR activado por el dueno (admin on: aviso del sistema, el escribe su contrasena).' } }
    $sudo = $true; $cmd = $Matches[2].Trim()
  }
  foreach ($patron in $script:ManoConsolaCatastrofico) {
    if ($cmd -match $patron) {
      return [pscustomobject]@{ Clase='bloqueado'; Sudo=$sudo; Comando=$cmd
        Motivo="Bloqueado siempre (catastrofico, ni con administrador): $comando" } } }
  if ($cmd -match '[;&|]') {
    $clase = 'permitido'
    foreach ($parte in ($cmd -split '[;&|]+')) {
      $p = $parte.Trim(); if (-not $p) { continue }
      $r = Test-ClasificarConsola $p $permitidos $permitidosAdmin $adminActivo $totalActivo
      if ($r.Clase -eq 'bloqueado') { return $r }
      if ($r.Clase -eq 'confirmar') { $clase = 'confirmar' } }
    return [pscustomobject]@{ Clase=$clase; Motivo=$null; Sudo=$sudo; Comando=$cmd } }
  foreach ($patron in $script:ManoConsolaConfirmar) {
    if ($cmd -match $patron) {
      return [pscustomobject]@{ Clase='confirmar'; Sudo=$sudo; Comando=$cmd
        Motivo='Comando destructivo: confirmacion expresa del dueno, accion a accion.' } } }
  $primero = (($cmd -split '\s+')[0]).ToLower() -replace '\.exe$',''
  $lista = if ($permitidos -and $permitidos.Count) { @($permitidos | ForEach-Object { "$_".ToLower() }) } else { @($script:ManoConsolaDefecto) }
  if ($adminActivo -or $totalActivo) {
    $extra = if ($permitidosAdmin -and $permitidosAdmin.Count) { @($permitidosAdmin | ForEach-Object { "$_".ToLower() }) } else { @($script:ManoConsolaAdminDefecto) }
    $lista = $lista + $extra }
  if ($primero -notin $lista) {
    return [pscustomobject]@{ Clase='bloqueado'; Sudo=$sudo; Comando=$cmd
      Motivo="Comando no esta en la lista blanca: '$primero'. Anadelo en config.json (ConsolaPermitidos / ConsolaPermitidosAdmin)." } }
  return [pscustomobject]@{ Clase='permitido'; Motivo=$null; Sudo=$sudo; Comando=$cmd }
}
