# ManoSegura 2.4.0 - "mano remota" segura: UNA ventana en UN monitor por defecto;
# control total y administrador solo si el dueno los activa (UAC, con caducidad).
# Raton, teclado, captura de pantalla y consola autorizada, siempre con permiso del usuario.
# Sin descargas, sin admin, sin nube ni cuentas. Panico: Ctrl+Alt+P corta todo y desactiva.
# Copyright (c) 2026 pilahito - ManoSegura Source-Available License v1.0. Ver LICENSE.
param([Parameter(Position=0)][string]$Cmd = 'help', [Parameter(Position=1, ValueFromRemainingArguments=$true)][string[]]$Rest)
$ErrorActionPreference = 'Stop'
$Version = '2.4.0'
$Root  = Split-Path -Parent $MyInvocation.MyCommand.Path
$Self  = $MyInvocation.MyCommand.Path
. (Join-Path $Root 'ManoSegura.Logica.ps1')

# ---------- flags ----------
$DryRun = $false; $TokenArg = ''; $Compact = $false
if ($Rest) {
  $limpio = @()
  for ($i = 0; $i -lt $Rest.Count; $i++) {
    if ($Rest[$i] -eq '--dry-run') { $DryRun = $true }
    elseif ($Rest[$i] -eq '--compact') { $Compact = $true }
    elseif ($Rest[$i] -eq '--token' -and $i + 1 -lt $Rest.Count) { $TokenArg = $Rest[$i+1]; $i++ }
    else { $limpio += $Rest[$i] }
  }
  $Rest = $limpio
} else { $Rest = @() }
if ($env:MANOSEGURA_DRYRUN -eq '1') { $DryRun = $true }
if (-not $TokenArg -and $env:MANOSEGURA_TOKEN) { $TokenArg = $env:MANOSEGURA_TOKEN }

# ---------- config ----------
$ConfigFile = Join-Path $Root 'config.json'
$Cfg = [ordered]@{
  TargetMonitor = 'primary'; ShotsDir = ''; ConfirmTimeoutSec = 20; TrustMaxMinutes = 60
  ExtraBlockedTitles = @()
  NivelMaximo = 'consola'        # ver | control | consola : techo de lo que la IA puede pedir
  SoloLectura = $false           # true = solo nivel 'ver' (capturas e informacion)
  SesionMinutos = 30             # caducidad de la sesion de confianza (0 = sin sesion, permiso por accion)
  RequerirToken = $false         # true = exige token local de emparejamiento (comando token-new)
  IndicadorVisible = $true       # cartel en pantalla mientras el control esta activo
  OcultarZonas = @()             # zonas negras en capturas: [{"x":0,"y":0,"w":200,"h":60}] relativas a la ventana
  ConsolaPermitidos = @()        # vacio = lista blanca por defecto de ManoSegura.Logica.ps1
  ConsolaCarpeta = ''            # carpeta de trabajo de la consola autorizada
  ConsolaTimeoutSec = 60
  CapturaAnchoEco = 960          # ancho maximo de la captura eco (JPEG, pocos tokens)
  CapturaAnchoMini = 480         # miniatura de orientacion
  CapturaCalidadJpeg = 65        # calidad JPEG de las capturas eco/mini/zoom
  CapturaSinCambios = $true      # si no cambio la pantalla, responder sin imagen
  ManoGuante = $true             # mano con guante de la IA (cursor virtual, no toca tu raton)
  ManoTamano = 72                # tamano de la mano en px
  ManoOpacidad = 0.92            # opacidad de la mano (0.2-1.0)
  RestaurarRaton = $true         # devolver tu raton a su sitio tras cada clic/arrastre de la IA
  OjosIA = $true                 # ojos junto a la mano: pupilas hacia donde mira la IA
  TotalMinutos = 30              # caducidad del modo control total (lo activa el dueno)
  AdminMinutos = 15              # caducidad del modo administrador (UAC, lo activa el dueno)
  ConsolaPermitidosAdmin = @()   # lista blanca extra en modo total/administrador
}
if (Test-Path $ConfigFile) {
  $j = Get-Content $ConfigFile -Raw -Encoding UTF8 | ConvertFrom-Json
  foreach ($k in @($Cfg.Keys)) { if ($null -ne $j.PSObject.Properties[$k] -and $null -ne $j.$k -and "$($j.$k)" -ne '') { $Cfg[$k] = $j.$k } }
}
if ($env:MANOSEGURA_MONITOR) { $Cfg.TargetMonitor = $env:MANOSEGURA_MONITOR }

$State = Join-Path $Root 'state'; $Logs = Join-Path $Root 'logs'
$Shots = if ($Cfg.ShotsDir) { [Environment]::ExpandEnvironmentVariables($Cfg.ShotsDir) } else { Join-Path $Root 'shots' }
foreach ($d in $State,$Logs,$Shots) { if (-not (Test-Path $d)) { New-Item -ItemType Directory $d -Force | Out-Null } }
$DisabledFlag = Join-Path $State 'disabled.flag'; $TrustFile = Join-Path $State 'trust.json'
$TargetFile = Join-Path $State 'target.txt'; $TokenFile = Join-Path $State 'token.txt'
$IndicadorFlag = Join-Path $State 'indicador.flag'; $PausedFlag = Join-Path $State 'paused.flag'
$LastShotFile = Join-Path $State 'last-shot.json'; $AhorroFile = Join-Path $State 'ahorro.json'
$MonitorFile = Join-Path $State 'monitor.txt'; $ManoFile = Join-Path $State 'mano.json'; $ManoOffFlag = Join-Path $State 'mano-off.flag'
$ModosFile = Join-Path $State 'modos.json'  # control total / administrador (solo el dueno, con caducidad)
$LogFile = Join-Path $Logs 'manosegura.log'; $AuditFile = Join-Path $Logs 'auditoria.jsonl'

# ---------- reglas duras (no se desactivan con config ni confianza) ----------
$BlockedRegex = '(?i)(\blog ?in\b|\bsign ?in\b|\bsign ?up\b|iniciar sesi|inicio de sesi|acceder a tu cuenta|contrase|password|passwort|\b2fa\b|verificaci.n en dos|one-time code|' +
  'gmail|mail\.google|inbox \(|bandeja de entrada|outlook\.live|' +
  '\(\d+\) x$| / x$| on x:| en x:|\bx\.com\b|twitter|' +
  'paypal|stripe|checkout|\bpago\b|\bpagar\b|payment|\bpay\b|billing|facturaci|tarjeta|credit card|\bbank|\bbanco|banca online|bizum|transferencia|wallet|cartera|coinbase|binance|crypto|cripto)'
$extra = @($Cfg.ExtraBlockedTitles | Where-Object { $_ }) | ForEach-Object { [regex]::Escape("$_") }
if ($extra) { $BlockedRegex = $BlockedRegex.TrimEnd(')') + '|' + ($extra -join '|') + ')' }

Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes
if (-not ('MS2.W' -as [type])) {
Add-Type -Namespace MS2 -Name W -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
public delegate bool EnumProc(IntPtr h, IntPtr p);
[DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr p);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
[DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
[DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr pid);
[DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
[DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool f);
[StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
[DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out RECT r, int s);
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
[DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
[DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
[DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
[DllImport("user32.dll")] public static extern int SetWindowLong(IntPtr h, int i, int v);
[DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
[DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, IntPtr e);
[DllImport("user32.dll")] public static extern bool RegisterHotKey(IntPtr h, int id, uint mod, uint vk);
[DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint f);
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern bool EnumDisplayDevices(string dev, uint i, ref DISPLAY_DEVICE d, uint f);
[StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] public struct DISPLAY_DEVICE { public int cb; [MarshalAs(UnmanagedType.ByValTStr, SizeConst=32)] public string DeviceName; [MarshalAs(UnmanagedType.ByValTStr, SizeConst=128)] public string DeviceString; public int StateFlags; [MarshalAs(UnmanagedType.ByValTStr, SizeConst=128)] public string DeviceID; [MarshalAs(UnmanagedType.ByValTStr, SizeConst=128)] public string DeviceKey; }
'@ -UsingNamespace System.Text
}
[void][MS2.W]::SetProcessDPIAware()

class ManoError : System.Exception { [int]$Code; ManoError([string]$m, [int]$c) : base($m) { $this.Code = $c } }
function Log($m) { try { Add-Content -Path $LogFile -Encoding UTF8 -Value ("{0:yyyy-MM-dd HH:mm:ss} [{1}] {2}" -f (Get-Date), $PID, $m) } catch {} }
function Get-Modos {
  if (Test-Path $ModosFile) { try { return (Get-Content $ModosFile -Raw -Encoding UTF8 | ConvertFrom-Json) } catch {} }
  return $null }
function Test-TotalActivo { $m = Get-Modos; return ($m -and (Test-ModoActivo $m.total_hasta (Get-Date))) }
function Test-AdminActivo { $m = Get-Modos; return ($m -and (Test-ModoActivo $m.admin_hasta (Get-Date))) }
function Set-Modos($totalHasta, $adminHasta) {
  $m = Get-Modos
  $o = [ordered]@{ total_hasta = if ($null -ne $totalHasta) { $totalHasta } elseif ($m) { $m.total_hasta } else { $null }
                   admin_hasta = if ($null -ne $adminHasta) { $adminHasta } elseif ($m) { $m.admin_hasta } else { $null } }
  $o | ConvertTo-Json | Set-Content $ModosFile -Encoding UTF8 }
function Test-Elevado {
  $id = [Security.Principal.WindowsIdentity]::GetCurrent()
  return ([Security.Principal.WindowsPrincipal]$id).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator) }
function Audit([string]$nivel, [string]$accion, [string]$detalle, [string]$resultado) {
  try {
    $o = [ordered]@{ hora = (Get-Date).ToString('yyyy-MM-dd HH:mm:ss'); nivel = $nivel
      ambito = $(if (Test-TotalActivo) { 'total' } else { 'ventana' }); admin = [bool](Test-AdminActivo)
      accion = $accion; detalle = $detalle; resultado = $resultado }
    Add-Content -Path $AuditFile -Encoding UTF8 -Value ($o | ConvertTo-Json -Compress)
  } catch {}
}
function Fail($m) { Log "RECHAZADO: $m"; Audit '' $Cmd "$m" 'rechazado'; throw [ManoError]::new($m, 2) }
function Cancelled($m) { Log "CANCELADO: $m"; Audit '' $Cmd "$m" 'cancelado'; throw [ManoError]::new("CANCELADO: $m", 3) }
function Clip($s) { if ("$s".Length -gt 200) { "$s".Substring(0,200) + '...' } else { "$s" } }

# ---------- token local de emparejamiento (sin nube ni cuentas) ----------
function Assert-Token {
  if (-not $Cfg.RequerirToken) { return }
  if (-not (Test-Path $TokenFile)) { Fail 'RequerirToken esta activo pero no hay token. El usuario debe ejecutar: token-new' }
  $guardado = (Get-Content $TokenFile -Raw).Trim()
  if (-not $TokenArg -or $TokenArg -ne $guardado) { Fail 'Token de emparejamiento ausente o incorrecto (--token o MANOSEGURA_TOKEN).' }
}

# ---------- niveles de consentimiento y sesion con caducidad ----------
function Get-Trust {
  if (Test-Path $TrustFile) {
    try {
      $t = Get-Content $TrustFile -Raw -Encoding UTF8 | ConvertFrom-Json
      if ([datetime]::Parse($t.hasta) -gt (Get-Date)) { return $t }
    } catch {}
  }
  return $null
}
function Trust-Cubre([string]$nivel) {
  $t = Get-Trust; if (-not $t) { return $false }
  return (Get-NivelValor $nivel) -le (Get-NivelValor "$($t.nivel)")
}
function Assert-Nivel([string]$cmd) {
  $nivel = Get-NivelComando $cmd
  if (-not $nivel) { return '' }
  if (-not (Test-NivelPermitido $nivel "$($Cfg.NivelMaximo)" ([bool]$Cfg.SoloLectura))) {
    if ($Cfg.SoloLectura) { Fail "Modo solo-lectura: '$cmd' exige nivel '$nivel' y solo se permite ver." }
    Fail "Nivel no permitido: '$cmd' exige '$nivel' y NivelMaximo es '$($Cfg.NivelMaximo)'."
  }
  return $nivel
}

# ---------- monitores / ventanas ----------
$script:MonCache = $null
function Get-Monitors {
  if ($script:MonCache) { return $script:MonCache }
  $script:MonCache = @(foreach ($s in [System.Windows.Forms.Screen]::AllScreens) {
    $dd = New-Object MS2.W+DISPLAY_DEVICE; $dd.cb = [Runtime.InteropServices.Marshal]::SizeOf($dd)
    $ids = @(); $i = 0
    while ([MS2.W]::EnumDisplayDevices($s.DeviceName, $i, [ref]$dd, 0)) { $ids += "$($dd.DeviceID) $($dd.DeviceString)"; $i++ }
    [pscustomobject]@{ DeviceName=$s.DeviceName; Bounds=$s.Bounds; Primary=$s.Primary; MonitorId=($ids -join ' ; ') } })
  $script:MonCache
}
function Find-Monitor([string]$spec) {
  $all = Get-Monitors
  if (-not $spec -or $spec -eq 'primary') { return ($all | Where-Object Primary | Select-Object -First 1) }
  if ($spec -match '^\d+$') { $i = [int]$spec; if ($i -lt $all.Count) { return $all[$i] } }
  $m = @($all | Where-Object { $_.DeviceName -eq $spec }); if ($m.Count) { return $m[0] }
  $m = @($all | Where-Object { $_.MonitorId -like "*$spec*" }); if ($m.Count) { return $m[0] }
  Fail "No encuentro el monitor '$spec' (config TargetMonitor). Usa: monitors"
}
function Get-TargetMonitor {
  # Eleccion en caliente (comando monitor / panel) manda sobre config y entorno.
  if (Test-Path $MonitorFile) {
    $spec = (Get-Content $MonitorFile -Raw).Trim()
    if ($spec) { $i = Resolve-MonitorElegido $spec (Get-Monitors); if ($i -ge 0) { return (Get-Monitors)[$i] } }
  }
  Find-Monitor "$($Cfg.TargetMonitor)"
}
function Get-MonitorIndex($mon) { $i = 0; foreach ($m in (Get-Monitors)) { if ($m.DeviceName -eq $mon.DeviceName) { return $i }; $i++ }; return -1 }
function Get-Rect($h) { $r = New-Object MS2.W+RECT; if ([MS2.W]::DwmGetWindowAttribute($h, 9, [ref]$r, 16) -ne 0) { [void][MS2.W]::GetWindowRect($h, [ref]$r) }; [System.Drawing.Rectangle]::FromLTRB($r.L,$r.T,$r.R,$r.B) }
function Get-Title($h) { $sb = New-Object Text.StringBuilder 512; [void][MS2.W]::GetWindowText($h, $sb, 512); $sb.ToString() }
function Get-Windows {
  $list = New-Object Collections.ArrayList
  $cb = [MS2.W+EnumProc]{ param($h,$p) if ([MS2.W]::IsWindowVisible($h)) { [void]$list.Add($h) }; $true }
  [void][MS2.W]::EnumWindows($cb, [IntPtr]::Zero)
  $mon = Get-TargetMonitor; $procs = @{}; Get-Process | ForEach-Object { $procs[[uint32]$_.Id] = $_.ProcessName }
  foreach ($h in $list) { $t = Get-Title $h; if (-not $t) { continue }
    $pid2 = [uint32]0; [void][MS2.W]::GetWindowThreadProcessId($h, [ref]$pid2); $r = Get-Rect $h
    [pscustomobject]@{ Hwnd=[int64]$h; Proceso=$procs[$pid2]; Titulo=$t; Rect="$($r.X),$($r.Y) $($r.Width)x$($r.Height)"; EnMonitor=$mon.Bounds.Contains($r); Bloqueada=($t -match $BlockedRegex) } }
}
function Get-Target {
  if (-not (Test-Path $TargetFile)) { Fail 'No hay ventana objetivo. Usa: focus <hwnd|titulo>' }
  $h = [IntPtr][int64](Get-Content $TargetFile -Raw).Trim()
  if (-not [MS2.W]::IsWindow($h)) { Fail 'La ventana objetivo ya no existe.' }
  $h
}
function Assert-Allowed($h) { $t = Get-Title $h; if ($t -match $BlockedRegex) { Fail "Ventana PROHIBIDA por reglas de seguridad (login/contrasena, Gmail, X, pagos): '$t'" }; $t }
function Assert-OnMonitor($h) {
  $r = Get-Rect $h
  if (Test-TotalActivo) { return $r }  # control total del dueno: cualquier ventana/monitor
  $m = Get-TargetMonitor
  if (-not (Test-RectEnMonitor $r $m.Bounds)) {
    # La ventana salio del monitor de trabajo: pausa y confirmacion antes de seguir en otra pantalla.
    Set-Content $PausedFlag (Get-Date).ToString('o'); Set-Mano 'espera' ($m.Bounds.Left + 90) ($m.Bounds.Top + 90) $true
    $donde = Get-MonitorDeRect $r (Get-Monitors)
    $pista = if ($donde -ge 0) { "Ahora esta en el monitor $donde. Para trabajar alli: monitor $donde (pide permiso) y luego resume." } else { 'Esta entre pantallas o fuera. Muevela entera a un monitor y luego resume.' }
    Fail "PAUSA: la ventana ya no esta entera en el monitor de trabajo $($m.DeviceName). No sigo en otra pantalla sin tu permiso. $pista"
  }
  $r
}
function Assert-Enabled {
  if (Test-Path $DisabledFlag) { Fail 'ManoSegura esta DESACTIVADA (boton de panico). El usuario debe reactivarla con: enable' }
  if (Test-Path $PausedFlag) { Fail 'ManoSegura esta EN PAUSA por el usuario (panel o comando resume).' }
}

function Ensure-Panic {
  if ($DryRun) { return }
  $m = $null; if ([Threading.Mutex]::TryOpenExisting('Local\ManoSeguraPanic', [ref]$m)) { $m.Dispose(); return }
  Start-Process powershell.exe -WindowStyle Hidden -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$Self`"",'_panic') | Out-Null
  for ($i = 0; $i -lt 20; $i++) { Start-Sleep -Milliseconds 50; if ([Threading.Mutex]::TryOpenExisting('Local\ManoSeguraPanic', [ref]$m)) { $m.Dispose(); return } }
}

# Indicador visible de control activo (cartel en el monitor objetivo).
function Ensure-Indicador {
  if ($DryRun -or -not $Cfg.IndicadorVisible) { return }
  Set-Content $IndicadorFlag (Get-Date).ToString('o')
  $m = $null; if ([Threading.Mutex]::TryOpenExisting('Local\ManoSeguraIndicador', [ref]$m)) { $m.Dispose(); return }
  Start-Process powershell.exe -WindowStyle Hidden -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$Self`"",'_indicador') | Out-Null
}
function Stop-Indicador { Remove-Item $IndicadorFlag -ErrorAction SilentlyContinue }

# ---------- 2.2: mano con guante de la IA (cursor virtual, nunca tu raton) ----------
# La mano es un overlay transparente click-through en el monitor de trabajo: muestra
# donde actua la IA sin mover tu raton. Limite honesto de Windows: el clic real usa
# el cursor del sistema un instante; por eso guardamos tu posicion y la restauramos
# tras cada clic/arrastre/scroll (RestaurarRaton). 'move' ni siquiera toca tu raton.
function Test-ManoActiva { return ([bool]$Cfg.ManoGuante -and -not (Test-Path $ManoOffFlag)) }
function Ensure-Mano {
  if ($DryRun -or -not (Test-ManoActiva)) { return }
  $m = $null; if ([Threading.Mutex]::TryOpenExisting('Local\ManoSeguraMano', [ref]$m)) { $m.Dispose(); return }
  Start-Process powershell.exe -WindowStyle Hidden -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$Self`"",'_mano') | Out-Null
}
function Set-Mano([string]$gesto, [int]$x, [int]$y, [bool]$visible = $true) {
  if (-not (Test-GestoValido $gesto)) { $gesto = 'abierta' }
  try {
    [ordered]@{ gesto = $gesto; x = $x; y = $y; visible = [bool]($visible -and (Test-ManoActiva)); ojos = [bool]$Cfg.OjosIA; hora = (Get-Date).ToString('o') } |
      ConvertTo-Json -Compress | Set-Content $ManoFile -Encoding UTF8
  } catch {}
  if ($visible) { Ensure-Mano }
}
function Hide-Mano { Set-Mano 'oculta' 0 0 $false }
# Ejecuta el bloque que necesita el cursor del sistema y devuelve tu raton a su sitio.
function Invoke-ConCursorSistema([scriptblock]$bloque) {
  $antes = New-Object MS2.W+POINT; $tenia = [MS2.W]::GetCursorPos([ref]$antes)
  try { & $bloque } finally {
    if ($tenia -and $Cfg.RestaurarRaton -and -not $DryRun) { [void][MS2.W]::SetCursorPos($antes.X, $antes.Y) }
  }
}

# ---------- dialogo de confirmacion (en el monitor objetivo) ----------
function Confirm-Action([string]$desc, [string]$nivel = 'control', [switch]$NoTrust) {
  if ($DryRun) { Write-Output "[dry-run] pediria permiso (nivel $nivel): $($desc -replace "`r`n",' | ')"; return $true }
  if (-not $NoTrust -and (Trust-Cubre $nivel)) { Log "AUTO (sesion nivel $nivel): $desc"; Audit $nivel 'consentimiento' (Clip $desc) 'auto-sesion'; return $true }
  $a = Get-TargetMonitor; $timeout = [int]$Cfg.ConfirmTimeoutSec
  Set-Mano 'espera' ($a.Bounds.Left + 90) ($a.Bounds.Top + 110) $true
  $f = New-Object Windows.Forms.Form
  $f.Text = 'ManoSegura - confirmar accion'; $f.TopMost = $true; $f.FormBorderStyle = 'FixedDialog'; $f.ControlBox = $false; $f.ShowInTaskbar = $false
  $f.StartPosition = 'Manual'; $f.Size = New-Object Drawing.Size(560, 320); $f.BackColor = [Drawing.Color]::FromArgb(24,28,32); $f.ForeColor = [Drawing.Color]::White
  $f.Location = New-Object Drawing.Point(($a.Bounds.Right - 580), ($a.Bounds.Top + 40))
  $lbl = New-Object Windows.Forms.TextBox; $lbl.Multiline = $true; $lbl.ReadOnly = $true; $lbl.ScrollBars = 'Vertical'; $lbl.BorderStyle = 'None'
  $lbl.BackColor = $f.BackColor; $lbl.ForeColor = [Drawing.Color]::White; $lbl.Location = '15,12'; $lbl.Size = '520,160'; $lbl.Font = New-Object Drawing.Font('Segoe UI', 10)
  $lbl.Text = "El asistente quiere hacer (nivel: $nivel) / The assistant wants to (level: $nivel):`r`n$desc`r`n`r`n(Ctrl+Alt+P = PANICO / PANIC)"
  $chk = New-Object Windows.Forms.CheckBox; $chk.Location = '15,180'; $chk.Size = '300,24'; $chk.Text = "Sesion de confianza nivel '$nivel' (min):"
  $maxMin = [int]$Cfg.TrustMaxMinutes; if ([int]$Cfg.SesionMinutos -gt 0) { $maxMin = [math]::Min($maxMin, [int]$Cfg.SesionMinutos) }
  $num = New-Object Windows.Forms.NumericUpDown; $num.Location = '320,180'; $num.Size = '60,24'; $num.Minimum = 1; $num.Maximum = [math]::Max(1, $maxMin); $num.Value = [math]::Min(10, [math]::Max(1, $maxMin))
  if ($NoTrust -or [int]$Cfg.SesionMinutos -eq 0) { $chk.Enabled = $false; $num.Enabled = $false }
  $cnt = New-Object Windows.Forms.Label; $cnt.Location = '15,220'; $cnt.Size = '230,24'
  $ok = New-Object Windows.Forms.Button; $ok.Text = 'Permitir'; $ok.Location = '310,240'; $ok.Size = '110,32'; $ok.BackColor = [Drawing.Color]::FromArgb(61,220,151); $ok.ForeColor = [Drawing.Color]::Black
  $no = New-Object Windows.Forms.Button; $no.Text = 'Cancelar'; $no.Location = '430,240'; $no.Size = '110,32'; $no.ForeColor = [Drawing.Color]::Black; $no.BackColor = [Drawing.Color]::LightGray
  $script:res = $false; $script:left = $timeout
  $ok.Add_Click({ $script:res = $true; $f.Close() }); $no.Add_Click({ $f.Close() })
  $tm = New-Object Windows.Forms.Timer; $tm.Interval = 1000
  $tm.Add_Tick({ $script:left--; $cnt.Text = "Se cancela solo en $($script:left) s"; if ($script:left -le 0 -or (Test-Path $DisabledFlag)) { $f.Close() } })
  $f.Controls.AddRange(@($lbl,$chk,$num,$cnt,$ok,$no)); $f.CancelButton = $no
  $cnt.Text = "Se cancela solo en $timeout s"; $f.Add_Shown({ $f.Activate(); $no.Focus() }); $tm.Start()
  [void]$f.ShowDialog(); $tm.Stop(); $f.Dispose()
  if (Test-Path $DisabledFlag) { $script:res = $false }
  if ($script:res -and $chk.Checked) {
    $hasta = (Get-Date).AddMinutes([int]$num.Value)
    [ordered]@{ nivel = $nivel; hasta = $hasta.ToString('o') } | ConvertTo-Json | Set-Content $TrustFile -Encoding UTF8
    Log "Usuario activo sesion nivel $nivel $($num.Value) min (hasta $hasta)"
  }
  Log ("{0}: {1}" -f ($(if ($script:res) {'PERMITIDO'} else {'CANCELADO'})), ($desc -replace "`r`n",' | '))
  Audit $nivel 'consentimiento' (Clip $desc) $(if ($script:res) { 'permitido' } else { 'cancelado' })
  $script:res
}

# ---------- foco fiable, solo cuando hace falta ----------
function Focus-Window([IntPtr]$h) {
  if ([MS2.W]::GetForegroundWindow() -eq $h) { return $true }
  if ($DryRun) { return $true }
  if ([MS2.W]::IsIconic($h)) { [void][MS2.W]::ShowWindow($h, 9) }
  $fg = [MS2.W]::GetForegroundWindow(); $me = [MS2.W]::GetCurrentThreadId()
  $t1 = [MS2.W]::GetWindowThreadProcessId($fg, [IntPtr]::Zero); $t2 = [MS2.W]::GetWindowThreadProcessId($h, [IntPtr]::Zero)
  [void][MS2.W]::AttachThreadInput($me, $t1, $true); [void][MS2.W]::AttachThreadInput($me, $t2, $true)
  try {
    [MS2.W]::keybd_event(0x12, 0, 0, [IntPtr]::Zero); [MS2.W]::keybd_event(0x12, 0, 2, [IntPtr]::Zero)
    [void][MS2.W]::BringWindowToTop($h); [void][MS2.W]::SetForegroundWindow($h)
  } finally { [void][MS2.W]::AttachThreadInput($me, $t1, $false); [void][MS2.W]::AttachThreadInput($me, $t2, $false) }
  for ($i = 0; $i -lt 15; $i++) { if ([MS2.W]::GetForegroundWindow() -eq $h) { return $true }; Start-Sleep -Milliseconds 20 }
  $false
}

# Valida objetivo, pide permiso (salvo batch aprobado), enfoca y comprueba que el foco no cambio.
$script:BatchApproved = $false; $script:BatchNivel = ''
function Prepare-Action([string]$desc, [string]$nivel = 'control') {
  Assert-Enabled; Assert-Token; Ensure-Panic
  $h = Get-Target; $t = Assert-Allowed $h; $r = Assert-OnMonitor $h
  if (-not $script:BatchApproved) { if (-not (Confirm-Action "$desc`r`nVentana: $t" $nivel)) { Cancelled $desc } }
  Assert-Enabled
  if (-not (Focus-Window $h)) { Fail 'No pude traer la ventana objetivo al frente.' }
  if (-not $DryRun -and [MS2.W]::GetForegroundWindow() -ne $h) {
    # El foco cambio: pausa y pide consentimiento de nuevo antes de tocar nada.
    Log 'Foco cambiado antes de actuar; pidiendo consentimiento de nuevo'
    if (-not (Confirm-Action "El foco cambio de ventana. Reintentar:`r`n$desc`r`nVentana: $t" $nivel)) { Cancelled $desc }
    if (-not (Focus-Window $h)) { Fail 'La ventana objetivo no tiene el foco; no actuo.' }
  }
  [void](Assert-Allowed $h)
  Ensure-Indicador
  @{ H=$h; R=(Get-Rect $h); T=$t }
}

function Assert-NotPasswordField {
  if ($DryRun) { return }
  try { $fe = [Windows.Automation.AutomationElement]::FocusedElement } catch { $fe = $null }
  if (-not $fe) { Fail 'No puedo comprobar el campo enfocado; no escribo.' }
  if ($fe.Current.IsPassword) { Fail 'El campo enfocado es de CONTRASENA. Nunca escribo ahi.' }
}

function Convert-Combo([string]$c) {
  if ($c -match '(?i)alt\+f4|ctrl\+alt\+(del|delete)|ctrl\+shift\+esc') { Fail "Combinacion bloqueada: $c" }
  $map = @{ enter='{ENTER}'; tab='{TAB}'; esc='{ESC}'; escape='{ESC}'; backspace='{BACKSPACE}'; delete='{DELETE}'; supr='{DELETE}'; up='{UP}'; down='{DOWN}'; left='{LEFT}'; right='{RIGHT}'; home='{HOME}'; end='{END}'; pageup='{PGUP}'; pagedown='{PGDN}'; space=' ' }
  1..12 | ForEach-Object { $map["f$_"] = "{F$_}" }
  $mods = ''; $keyPart = ''
  foreach ($p in ($c.ToLower() -split '\+')) {
    switch ($p) { 'ctrl' { $mods += '^' } 'control' { $mods += '^' } 'shift' { $mods += '+' } 'alt' { $mods += '%' }
      'win' { Fail 'La tecla Windows no esta permitida.' }
      default { if ($map.ContainsKey($p)) { $keyPart = $map[$p] } elseif ($p.Length -eq 1) { $keyPart = ($p -replace '([+^%~(){}\[\]])','{$1}') } else { Fail "Tecla desconocida: $p" } } }
  }
  if (-not $keyPart) { Fail 'Combinacion sin tecla principal.' }
  "$mods$keyPart"
}

# ---------- capturas (solo ventana/monitor autorizado, zonas sensibles tapadas) ----------
function Save-Bitmap($bmp, $path) {
  if (-not $path) { $path = Join-Path $Shots ("shot_{0:yyyyMMdd_HHmmss_fff}.png" -f (Get-Date)) }
  $bmp.Save($path, [Drawing.Imaging.ImageFormat]::Png); $bmp.Dispose()
  Copy-Item $path (Join-Path $Shots 'latest.png') -Force -ErrorAction SilentlyContinue
  Log "Captura $path"; Audit 'ver' 'screenshot' $path 'hecho'; $path
}
function Shot-Rect([Drawing.Rectangle]$r, $path, [bool]$taparZonas = $true) {
  if ($DryRun) { return "[dry-run] capturaria $r" }
  $bmp = New-Object Drawing.Bitmap($r.Width, $r.Height); $g = [Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($r.Location, [Drawing.Point]::Empty, $r.Size)
  if ($taparZonas) {
    foreach ($z in @($Cfg.OcultarZonas)) {
      if ($null -eq $z) { continue }
      $g.FillRectangle([Drawing.Brushes]::Black, [int]$z.x, [int]$z.y, [int]$z.w, [int]$z.h)
    }
  }
  $g.Dispose()
  Save-Bitmap $bmp $path
}


# ---------- 2.1: capturas economicas, arbol de texto y medidor de ahorro ----------
function Save-JpegEco($bmp, $path, [int]$calidad) {
  $codec = [Drawing.Imaging.ImageCodecInfo]::GetImageEncoders() | Where-Object { $_.MimeType -eq 'image/jpeg' } | Select-Object -First 1
  $params = New-Object Drawing.Imaging.EncoderParameters(1)
  $params.Param[0] = New-Object Drawing.Imaging.EncoderParameter([Drawing.Imaging.Encoder]::Quality, [long]$calidad)
  $ms = New-Object IO.MemoryStream
  $bmp.Save($ms, $codec, $params)
  $bytes = $ms.ToArray(); $ms.Dispose()
  if ($path) { [IO.File]::WriteAllBytes($path, $bytes) }
  return $bytes
}
function Get-PngBytes($bmp) {
  $ms = New-Object IO.MemoryStream
  $bmp.Save($ms, [Drawing.Imaging.ImageFormat]::Png)
  $n = $ms.Length; $ms.Dispose(); return $n
}
# Captura JPEG escalada/recortada. Devuelve respuesta compacta JSON de una linea.
function Shot-Eco([Drawing.Rectangle]$r, [string]$modo, [int]$maxAncho, $path) {
  if ($DryRun) { return "[dry-run] captura $modo de $r (max $maxAncho px, JPEG q$($Cfg.CapturaCalidadJpeg))" }
  $bmp = New-Object Drawing.Bitmap($r.Width, $r.Height); $g = [Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($r.Location, [Drawing.Point]::Empty, $r.Size)
  foreach ($z in @($Cfg.OcultarZonas)) { if ($null -ne $z) { $g.FillRectangle([Drawing.Brushes]::Black, [int]$z.x, [int]$z.y, [int]$z.w, [int]$z.h) } }
  $g.Dispose()
  $bytesFull = Get-PngBytes $bmp
  $escala = Get-EscalaCaptura $r.Width $maxAncho
  $w2 = [math]::Max(1, [int][math]::Round($r.Width * $escala)); $h2 = [math]::Max(1, [int][math]::Round($r.Height * $escala))
  $bmp2 = New-Object Drawing.Bitmap($w2, $h2); $g2 = [Drawing.Graphics]::FromImage($bmp2)
  $g2.InterpolationMode = [Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
  $g2.DrawImage($bmp, 0, 0, $w2, $h2); $g2.Dispose(); $bmp.Dispose()
  $bytes = Save-JpegEco $bmp2 $null ([int]$Cfg.CapturaCalidadJpeg); $bmp2.Dispose()
  $hash = Get-HashBytes $bytes
  $prev = $null
  if (Test-Path $LastShotFile) { try { $prev = Get-Content $LastShotFile -Raw -Encoding UTF8 | ConvertFrom-Json } catch {} }
  if ($Cfg.CapturaSinCambios -and $prev -and $prev.hash -eq $hash -and $prev.modo -eq $modo) {
    Audit 'ver' 'screenshot' "$modo sin cambios" 'sin-cambios'
    return New-RespuestaCompacta @{ ok = $true; cmd = 'screenshot'; sin_cambios = $true; bytes = 0; w = $w2; h = $h2; escala = $escala }
  }
  if (-not $path) { $path = Join-Path $Shots ("shot_{0:yyyyMMdd_HHmmss_fff}_{1}.jpg" -f (Get-Date), $modo) }
  [IO.File]::WriteAllBytes($path, $bytes)
  Copy-Item $path (Join-Path $Shots 'latest.jpg') -Force -ErrorAction SilentlyContinue
  $ahorro = Get-AhorroPct $bytes.Length $bytesFull
  [ordered]@{ hash = $hash; modo = $modo; ruta = $path; w = $w2; h = $h2; orig_w = $r.Width; orig_h = $r.Height; escala = $escala; bytes = $bytes.Length; bytes_full = $bytesFull; ahorro_pct = $ahorro; hora = (Get-Date).ToString('yyyy-MM-dd HH:mm:ss') } |
    ConvertTo-Json | Set-Content $LastShotFile -Encoding UTF8
  $tot = @{ capturas = 0; bytes_eco = 0; bytes_full = 0 }
  if (Test-Path $AhorroFile) { try { $t = Get-Content $AhorroFile -Raw -Encoding UTF8 | ConvertFrom-Json; $tot = @{ capturas = [int]$t.capturas; bytes_eco = [long]$t.bytes_eco; bytes_full = [long]$t.bytes_full } } catch {} }
  $tot.capturas++; $tot.bytes_eco += $bytes.Length; $tot.bytes_full += $bytesFull
  $tot | ConvertTo-Json | Set-Content $AhorroFile -Encoding UTF8
  Log "Captura $modo $path ($($bytes.Length) bytes, ahorro $ahorro% frente a PNG completo $bytesFull)"
  Audit 'ver' 'screenshot' "$modo $($bytes.Length)B ahorro $ahorro%" 'hecho'
  return New-RespuestaCompacta @{ ok = $true; cmd = 'screenshot'; ruta = $path; w = $w2; h = $h2; orig_w = $r.Width; orig_h = $r.Height; escala = $escala; bytes = $bytes.Length; ahorro_pct = $ahorro }
}
# Arbol de texto (UI Automation): alternativa barata a la imagen.
function Get-ArbolVentana($h, $r, [int]$maximo = 120) {
  $raiz = [Windows.Automation.AutomationElement]::FromHandle($h)
  if (-not $raiz) { Fail 'No puedo leer el arbol de elementos de la ventana.' }
  $todos = $raiz.FindAll([Windows.Automation.TreeScope]::Descendants, [Windows.Automation.Condition]::TrueCondition)
  $lineas = New-Object Collections.ArrayList
  foreach ($el in $todos) {
    if ($lineas.Count -ge $maximo) { break }
    try {
      $nombre = "$($el.Current.Name)".Trim(); $tipo = "$($el.Current.ControlType.ProgrammaticName)" -replace '^ControlType\.',''
      $rect = $el.Current.BoundingRectangle
      if (-not $nombre -and $tipo -in 'Pane','Custom','Group') { continue }
      if ($rect.Width -le 0 -or $rect.Height -le 0) { continue }
      $x = [int]($rect.X - $r.X); $y = [int]($rect.Y - $r.Y)
      [void]$lineas.Add(("{0}|{1}|{2},{3},{4},{5}" -f ($nombre -replace '[|\r\n]',' '), $tipo, $x, $y, [int]$rect.Width, [int]$rect.Height))
    } catch {}
  }
  return @($lineas)
}
function Find-ElementoPorNombre($h, $r, [string]$texto) {
  foreach ($linea in (Get-ArbolVentana $h $r 300)) {
    $partes = $linea -split '\|'
    if ($partes[0] -like "*$texto*") {
      $c = $partes[2] -split ','
      return [pscustomobject]@{ Nombre = $partes[0]; Tipo = $partes[1]; X = [int]$c[0] + [int]([int]$c[2] / 2); Y = [int]$c[1] + [int]([int]$c[3] / 2) }
    }
  }
  return $null
}

# ---------- consola autorizada (lista blanca, consentimiento, salida registrada) ----------
function Do-Console([string]$comando) {
  Assert-Enabled; Assert-Token; Ensure-Panic
  $cl = Test-ClasificarConsola $comando @($Cfg.ConsolaPermitidos) @($Cfg.ConsolaPermitidosAdmin) (Test-AdminActivo) (Test-TotalActivo)
  if ($cl.Clase -eq 'bloqueado') { Fail $cl.Motivo }
  if ($cl.Sudo -and -not (Test-Elevado)) {
    Fail 'Modo administrador activo pero este proceso no esta elevado. Abre el panel elevado con: admin on (aviso UAC del sistema) y trabaja desde ahi.' }
  $comando = $cl.Comando
  if ($cl.Clase -eq 'confirmar') {
    # Destructivo: confirmacion expresa del dueno, accion a accion (sin sesion ni lote).
    if (-not (Confirm-Action "COMANDO DESTRUCTIVO. Confirmas ejecutarlo?`r`n$comando" 'consola' -NoTrust)) { Cancelled "console $comando" }
  } elseif (-not $script:BatchApproved) {
    if (-not (Confirm-Action "Ejecutar en consola autorizada:`r`n$comando" 'consola')) { Cancelled "console $comando" }
  }
  Assert-Enabled
  $mc = Get-TargetMonitor; Set-Mano 'teclado' ($mc.Bounds.Left + 90) ($mc.Bounds.Bottom - 90) $true
  if ($DryRun) { return "[dry-run] ejecutaria en consola: $comando" }
  $carpeta = if ($Cfg.ConsolaCarpeta) { [Environment]::ExpandEnvironmentVariables("$($Cfg.ConsolaCarpeta)") } else { $Root }
  if (-not (Test-Path $carpeta)) { Fail "ConsolaCarpeta no existe: $carpeta" }
  $timeoutMs = [int]$Cfg.ConsolaTimeoutSec * 1000
  $psi = New-Object Diagnostics.ProcessStartInfo
  $psi.FileName = 'powershell.exe'
  $psi.Arguments = "-NoProfile -NonInteractive -Command `"$($comando -replace '"','\"')`""
  $psi.WorkingDirectory = $carpeta; $psi.UseShellExecute = $false
  $psi.RedirectStandardOutput = $true; $psi.RedirectStandardError = $true; $psi.CreateNoWindow = $true
  $proc = [Diagnostics.Process]::Start($psi)
  $salidaTask = $proc.StandardOutput.ReadToEndAsync(); $errorTask = $proc.StandardError.ReadToEndAsync()
  if (-not $proc.WaitForExit($timeoutMs)) {
    try { $proc.Kill() } catch {}
    Audit 'consola' 'console' (Clip $comando) 'timeout'
    Fail "Consola: el comando supero $($Cfg.ConsolaTimeoutSec) s y fue detenido: $comando"
  }
  $salida = $salidaTask.Result; $errores = $errorTask.Result
  if ($salida.Length -gt 20000) { $salida = $salida.Substring(0,20000) + "`n[...salida recortada...]" }
  Log "HECHO consola ($($proc.ExitCode)): $comando"
  Audit 'consola' 'console' (Clip $comando) "exit $($proc.ExitCode)"
  $txt = "OK consola (exit $($proc.ExitCode)) en $carpeta`n$salida"
  if ($errores) { $txt += "`n[stderr]`n$errores" }
  return $txt.TrimEnd()
}

# ---------- acciones (CLI y batch) ----------
function Do-Action([string]$c, [string[]]$a) {
  $nivel = Assert-Nivel $c
  switch ($c) {
    'focus' {
      Assert-Enabled; Assert-Token; $q = ($a -join ' '); if (-not $q) { Fail 'Uso: focus <hwnd|titulo>' }
      $w = @(Get-Windows | Where-Object { "$($_.Hwnd)" -eq $q }); if (-not $w.Count) { $w = @(Get-Windows | Where-Object { $_.Titulo -like "*$q*" }) }
      if ($w.Count -ne 1) { Fail "Coinciden $($w.Count) ventanas con '$q'. Usa el hwnd (list-windows)." }
      $h = [IntPtr]$w[0].Hwnd; [void](Assert-Allowed $h); [void](Assert-OnMonitor $h)
      if (-not $script:BatchApproved) { if (-not (Confirm-Action "Elegir como ventana objetivo y traerla al frente:`r`n$($w[0].Titulo)" 'control')) { Cancelled 'focus' } }
      if (-not $DryRun) { "$($w[0].Hwnd)" | Set-Content $TargetFile }
      [void](Focus-Window $h); Ensure-Indicador
      $rf = Get-Rect $h; Set-Mano 'senalar' ($rf.X + [int]($rf.Width/2)) ($rf.Y + [int]($rf.Height/2)) $true
      Audit 'control' 'focus' $w[0].Titulo 'hecho'
      return "Objetivo: $($w[0].Hwnd) $($w[0].Titulo) $($w[0].Rect)"
    }
    'screenshot' {
      Assert-Enabled; Assert-Token
      $mode = if ($a.Count -and $a[0] -in 'window','monitor','hwnd','eco','mini','zoom','full') { $a[0] } else { 'window' }
      $args2 = if ($a.Count -and $a[0] -in 'window','monitor','hwnd','eco','mini','zoom','full') { @($a | Select-Object -Skip 1) } else { @($a) }
      if (-not $script:BatchApproved -and -not (Trust-Cubre 'ver')) {
        if (-not (Confirm-Action "Capturar pantalla ($mode) de la zona autorizada" 'ver')) { Cancelled 'screenshot' }
      }
      $mm = Get-TargetMonitor; Set-Mano 'mirar' ($mm.Bounds.Left + 90) ($mm.Bounds.Top + 110) $true
      switch ($mode) {
        'monitor' { $spec = if ($args2.Count -and $args2[0] -notmatch '\.png$') { $args2[0] } else { "$($Cfg.TargetMonitor)" }
                    $p = @($args2 | Where-Object { $_ -match '\.png$' })[0]
                    $m = Find-Monitor $spec
                    if ($m.DeviceName -ne (Get-TargetMonitor).DeviceName) { Fail "Solo se captura el monitor autorizado ($((Get-TargetMonitor).DeviceName)), no $($m.DeviceName)." }
                    return "Captura monitor $($m.DeviceName): $(Shot-Rect $m.Bounds $p $false)" }
        'hwnd'    { if (-not $args2.Count) { Fail 'Uso: screenshot hwnd <hwnd> [ruta.png]' }
                    $h = [IntPtr][int64]$args2[0]; if (-not [MS2.W]::IsWindow($h)) { Fail 'Ese hwnd no existe.' }
                    [void](Assert-Allowed $h); $r = Assert-OnMonitor $h; return "Captura ventana: $(Shot-Rect $r $args2[1])" }
        'eco'     { $h = Get-Target; [void](Assert-Allowed $h); $r = Assert-OnMonitor $h
                    return Shot-Eco $r 'eco' ([int]$Cfg.CapturaAnchoEco) $args2[0] }
        'mini'    { $h = Get-Target; [void](Assert-Allowed $h); $r = Assert-OnMonitor $h
                    return Shot-Eco $r 'mini' ([int]$Cfg.CapturaAnchoMini) $args2[0] }
        'zoom'    { if ($args2.Count -lt 4) { Fail 'Uso: screenshot zoom x y w h [ruta.jpg]' }
                    $h = Get-Target; [void](Assert-Allowed $h); $r = Assert-OnMonitor $h
                    $zx=[int]$args2[0]; $zy=[int]$args2[1]; $zw=[int]$args2[2]; $zh=[int]$args2[3]
                    if (-not (Test-RegionValida $zx $zy $zw $zh $r.Width $r.Height)) { Fail "Region zoom fuera de la ventana ($($r.Width)x$($r.Height)): $zx,$zy ${zw}x${zh}" }
                    $zr = New-Object Drawing.Rectangle(($r.X + $zx), ($r.Y + $zy), $zw, $zh)
                    return Shot-Eco $zr 'zoom' ([int]$Cfg.CapturaAnchoEco) $args2[4] }
        default   { $h = Get-Target; [void](Assert-Allowed $h); $r = Assert-OnMonitor $h
                    return "Captura: $(Shot-Rect $r $args2[0])  (ventana $($r.Width)x$($r.Height) en $($r.X),$($r.Y))" }
      }
    }
    { $_ -in 'click','move','drag' } {
      $r = Assert-OnMonitor (Get-Target)
      if ($c -eq 'drag') {
        if ($a.Count -lt 4) { Fail 'Uso: drag x1 y1 x2 y2' }
        $x1=[int]$a[0]; $y1=[int]$a[1]; $x2=[int]$a[2]; $y2=[int]$a[3]
        if (-not (Test-CoordenadaEnVentana $x1 $y1 $r.Width $r.Height) -or -not (Test-CoordenadaEnVentana $x2 $y2 $r.Width $r.Height)) {
          Fail "Arrastre fuera de la ventana ($($r.Width)x$($r.Height)): ($x1,$y1)->($x2,$y2)" }
        $p = Prepare-Action "Arrastrar de ($x1,$y1) a ($x2,$y2) en la ventana" 'control'
        if ($DryRun) { return "[dry-run] arrastraria ($x1,$y1)->($x2,$y2) (tu raton se restaura despues)" }
        Set-Mano 'agarrar' ($p.R.X + $x1) ($p.R.Y + $y1) $true
        Invoke-ConCursorSistema {
          [void][MS2.W]::SetCursorPos($p.R.X + $x1, $p.R.Y + $y1); Start-Sleep -Milliseconds 60
          [MS2.W]::mouse_event(0x2,0,0,0,[IntPtr]::Zero)
          for ($i = 1; $i -le 10; $i++) {
            $ix = $p.R.X + $x1 + [int](($x2-$x1) * $i / 10); $iy = $p.R.Y + $y1 + [int](($y2-$y1) * $i / 10)
            [void][MS2.W]::SetCursorPos($ix, $iy); Set-Mano 'agarrar' $ix $iy $true; Start-Sleep -Milliseconds 25
          }
          [MS2.W]::mouse_event(0x4,0,0,0,[IntPtr]::Zero)
        }
        Set-Mano 'abierta' ($p.R.X + $x2) ($p.R.Y + $y2) $true
        Log "HECHO arrastrar ($x1,$y1)->($x2,$y2)"; Audit 'control' 'drag' "($x1,$y1)->($x2,$y2)" 'hecho'
        return "OK arrastrar ($x1,$y1)->($x2,$y2)"
      }
      if ($a.Count -lt 2) { Fail "Uso: $c x y [left|right|double|middle]" }
      $x = [int]$a[0]; $y = [int]$a[1]; $btn = if ($a.Count -gt 2) { $a[2] } else { 'left' }
      if (-not (Test-CoordenadaEnVentana $x $y $r.Width $r.Height)) { Fail "($x,$y) esta fuera de la ventana ($($r.Width)x$($r.Height))." }
      $desc = if ($c -eq 'move') { "Mover el raton a ($x,$y) de la ventana" } else { "Clic $btn en ($x,$y) de la ventana" }
      $p = Prepare-Action $desc 'control'; $sx = $p.R.X + $x; $sy = $p.R.Y + $y
      if (-not (Get-TargetMonitor).Bounds.Contains($sx, $sy)) { Fail 'El punto no esta en el monitor objetivo.' }
      if ($c -eq 'move') {
        # Mover = solo la mano guante: tu raton de verdad ni se toca.
        Set-Mano 'abierta' $sx $sy $true
        if ($DryRun) { return "[dry-run] mano abierta a pantalla ($sx,$sy), tu raton intacto" }
        Log "HECHO mano mover ($x,$y)"; Audit 'control' 'move' "($x,$y) solo-mano" 'hecho'; return "OK mano a ($x,$y) (tu raton no se ha movido)"
      }
      if ($DryRun) { return "[dry-run] $c $btn en pantalla ($sx,$sy) (tu raton se restaura despues)" }
      Set-Mano 'senalar' $sx $sy $true; Start-Sleep -Milliseconds 120
      Set-Mano 'pellizco' $sx $sy $true
      Invoke-ConCursorSistema {
        [void][MS2.W]::SetCursorPos($sx, $sy); Start-Sleep -Milliseconds 30
        switch ($btn) {
          'right'  { [MS2.W]::mouse_event(0x8,0,0,0,[IntPtr]::Zero); [MS2.W]::mouse_event(0x10,0,0,0,[IntPtr]::Zero) }
          'middle' { [MS2.W]::mouse_event(0x20,0,0,0,[IntPtr]::Zero); [MS2.W]::mouse_event(0x40,0,0,0,[IntPtr]::Zero) }
          default  { [MS2.W]::mouse_event(0x2,0,0,0,[IntPtr]::Zero); [MS2.W]::mouse_event(0x4,0,0,0,[IntPtr]::Zero)
                     if ($btn -eq 'double') { Start-Sleep -Milliseconds 40; [MS2.W]::mouse_event(0x2,0,0,0,[IntPtr]::Zero); [MS2.W]::mouse_event(0x4,0,0,0,[IntPtr]::Zero) } }
        }
      }
      Set-Mano 'abierta' $sx $sy $true
      Log "HECHO clic $btn ($x,$y) -> ($sx,$sy)"; Audit 'control' 'click' "$btn ($x,$y)" 'hecho'
      return "OK clic $btn en ($x,$y)"
    }
    'type' {
      $text = ($a -join ' '); if (-not $text) { Fail 'Uso: type "texto"' }
      $p = Prepare-Action "Escribir el texto:`r`n`"$(Clip $text)`"" 'control'; Assert-NotPasswordField
      if ($DryRun) { return "[dry-run] escribiria $($text.Length) caracteres" }
      $esc = ($text -replace '([+^%~(){}\[\]])','{$1}') -replace "`r?`n", '{ENTER}'
      Set-Mano 'teclado' ($p.R.X + [int]($p.R.Width/2)) ($p.R.Y + $p.R.Height - 40) $true
      [Windows.Forms.SendKeys]::SendWait($esc); Log "HECHO escribir $($text.Length) caracteres"
      Audit 'control' 'type' "$($text.Length) caracteres" 'hecho'; return "OK escrito ($($text.Length) caracteres)"
    }
    'paste' {
      $text = ($a -join ' '); if (-not $text) { Fail 'Uso: paste "texto"' }
      $p = Prepare-Action "Pegar el texto (portapapeles + Ctrl+V):`r`n`"$(Clip $text)`"" 'control'; Assert-NotPasswordField
      if ($DryRun) { return "[dry-run] pegaria $($text.Length) caracteres" }
      Set-Mano 'teclado' ($p.R.X + [int]($p.R.Width/2)) ($p.R.Y + $p.R.Height - 40) $true
      $old = $null; try { if ([Windows.Forms.Clipboard]::ContainsText()) { $old = [Windows.Forms.Clipboard]::GetText() } } catch {}
      [Windows.Forms.Clipboard]::SetText($text); [Windows.Forms.SendKeys]::SendWait('^v'); Start-Sleep -Milliseconds 120
      try { if ($null -ne $old) { [Windows.Forms.Clipboard]::SetText($old) } else { [Windows.Forms.Clipboard]::Clear() } } catch {}
      Log "HECHO pegar $($text.Length) caracteres"; Audit 'control' 'paste' "$($text.Length) caracteres" 'hecho'
      return "OK pegado ($($text.Length) caracteres)"
    }
    'key' {
      $combo = $a -join ''; $sk = Convert-Combo $combo
      $p = Prepare-Action "Pulsar teclas: $combo" 'control'
      Set-Mano 'teclado' ($p.R.X + [int]($p.R.Width/2)) ($p.R.Y + $p.R.Height - 40) $true
      if ($DryRun) { return "[dry-run] teclas $combo" }
      [Windows.Forms.SendKeys]::SendWait($sk); Log "HECHO tecla $combo"; Audit 'control' 'key' $combo 'hecho'
      return "OK tecla $combo"
    }
    'scroll' {
      $amt = if ($a.Count -ge 1) { [int]$a[0] } else { -3 }
      $r = Assert-OnMonitor (Get-Target)
      $x = if ($a.Count -ge 3) { [int]$a[1] } else { [int]($r.Width/2) }; $y = if ($a.Count -ge 3) { [int]$a[2] } else { [int]($r.Height/2) }
      if (-not (Test-CoordenadaEnVentana $x $y $r.Width $r.Height)) { Fail 'Punto fuera de la ventana.' }
      $dir = if ($amt -lt 0) { 'abajo' } else { 'arriba' }
      $p = Prepare-Action "Desplazar $([math]::Abs($amt)) pasos hacia $dir en ($x,$y)" 'control'
      Set-Mano 'rueda' ($p.R.X + $x) ($p.R.Y + $y) $true
      if ($DryRun) { return "[dry-run] scroll $amt (tu raton se restaura despues)" }
      Invoke-ConCursorSistema {
        [void][MS2.W]::SetCursorPos($p.R.X + $x, $p.R.Y + $y); [MS2.W]::mouse_event(0x800,0,0,120*$amt,[IntPtr]::Zero)
      }
      Log "HECHO scroll $amt"; Audit 'control' 'scroll' "$amt" 'hecho'; return "OK scroll $amt"
    }
    'tree' {
      Assert-Enabled; Assert-Token
      if (-not $script:BatchApproved -and -not (Trust-Cubre 'ver')) {
        if (-not (Confirm-Action 'Leer el arbol de elementos (texto) de la ventana autorizada' 'ver')) { Cancelled 'tree' }
      }
      $h = Get-Target; [void](Assert-Allowed $h); $r = Assert-OnMonitor $h
      if ($DryRun) { return '[dry-run] leeria el arbol de elementos de la ventana' }
      Set-Mano 'mirar' ($r.X + [int]($r.Width/2)) ($r.Y + [int]($r.Height/2)) $true
      $lineas = Get-ArbolVentana $h $r
      Audit 'ver' 'tree' "$($lineas.Count) elementos" 'hecho'
      if ($Compact) { return New-RespuestaCompacta @{ ok = $true; cmd = 'tree'; n = $lineas.Count; resultados = @($lineas) } }
      return ("Arbol de la ventana (nombre|tipo|x,y,w,h relativos; clic con click-name o click x y):`n" + ($lineas -join "`n"))
    }
    'click-name' {
      $texto = ($a -join ' '); if (-not $texto) { Fail 'Uso: click-name "texto del elemento"' }
      $h = Get-Target; [void](Assert-Allowed $h); $r = Assert-OnMonitor $h
      if ($DryRun) { return "[dry-run] buscaria el elemento '$texto' y haria clic en su centro" }
      $el = Find-ElementoPorNombre $h $r $texto
      if (-not $el) { Fail "No encuentro ningun elemento con '$texto' en la ventana. Usa tree para ver los nombres." }
      return Do-Action 'click' @("$($el.X)", "$($el.Y)")
    }
    { $_ -in 'click-eco','move-eco' } {
      if ($a.Count -lt 2) { Fail "Uso: $c x y  (coordenadas de la ultima captura eco/mini/zoom)" }
      if (-not (Test-Path $LastShotFile)) { Fail 'No hay captura eco previa. Haz antes: screenshot eco' }
      $meta = Get-Content $LastShotFile -Raw -Encoding UTF8 | ConvertFrom-Json
      $conv = Convert-CoordenadaImagen ([int]$a[0]) ([int]$a[1]) ([double]$meta.escala)
      $destino = if ($c -eq 'click-eco') { 'click' } else { 'move' }
      return Do-Action $destino @("$($conv.X)", "$($conv.Y)")
    }
    'monitor' {
      # Elegir el monitor de trabajo: la IA queda confinada ahi; el otro queda libre.
      Assert-Enabled; Assert-Token; Ensure-Panic
      $spec = ($a -join ' '); if (-not $spec) { Fail 'Uso: monitor <numero|nombre|ventana>' }
      if ($spec -eq 'ventana') {
        $h = Get-Target; $r = Get-Rect $h; $idx = Get-MonitorDeRect $r (Get-Monitors)
        if ($idx -lt 0) { Fail 'La ventana objetivo esta entre pantallas; muevela entera a un monitor primero.' }
      } else {
        $idx = Resolve-MonitorElegido $spec (Get-Monitors)
        if ($idx -lt 0) { Fail "No encuentro el monitor '$spec'. Usa: monitors" }
      }
      $mon = (Get-Monitors)[$idx]
      if (-not $script:BatchApproved) {
        if (-not (Confirm-Action "Trabajar SOLO en el monitor $idx ($($mon.DeviceName) $($mon.Bounds)). El resto de pantallas queda libre, sin carteles ni mano." 'control')) { Cancelled 'monitor' }
      }
      if (-not $DryRun) { "$idx" | Set-Content $MonitorFile; Remove-Item $PausedFlag -ErrorAction SilentlyContinue; Stop-Indicador; Ensure-Indicador }
      Set-Mano 'senalar' ($mon.Bounds.Left + 90) ($mon.Bounds.Top + 110) $true
      Log "Monitor de trabajo: $idx $($mon.DeviceName)"; Audit 'control' 'monitor' "$idx $($mon.DeviceName)" 'hecho'
      if ($Compact) { return New-RespuestaCompacta @{ ok = $true; cmd = 'monitor'; monitor = $idx; mano = (Test-ManoActiva) } }
      return "OK monitor de trabajo: [$idx] $($mon.DeviceName) $($mon.Bounds). Los demas monitores quedan libres."
    }
    'open' {
      Assert-Enabled; Assert-Token; $app = ($a -join ' ')
      $motivo = Test-AmbitoPermite 'open' (Test-TotalActivo); if ($motivo) { Fail $motivo }
      if ($app -match '[;&|`$<>]') { Fail 'open: nombre de aplicacion sin metacaracteres de shell.' }
      if (-not $script:BatchApproved) {
        if (-not (Confirm-Action "Abrir aplicacion (control total):`r`n$app" 'control')) { Cancelled "open $app" } }
      Assert-Enabled
      if ($DryRun) { return "[dry-run] abriria la aplicacion: $app" }
      $partes = $app -split '\s+'; $exe = $partes[0]
      $resto = if ($partes.Count -gt 1) { @($partes | Select-Object -Skip 1) } else { @() }
      if ($resto.Count) { Start-Process $exe -ArgumentList $resto | Out-Null } else { Start-Process $exe | Out-Null }
      Audit 'control' 'open' $app 'hecho'
      return "OK abierta: $app"
    }
    'console' { return Do-Console ($a -join ' ') }
    'wait' { $ms = if ($a.Count) { [int]$a[0] } else { 300 }; if ($ms -gt 10000) { $ms = 10000 }; if (-not $DryRun) { Start-Sleep -Milliseconds $ms }; return "OK espera $ms ms" }
    default { Fail "Comando desconocido: $c" }
  }
}

function Read-Steps([string]$src) {
  $json = if ($src -eq '-') { [Console]::In.ReadToEnd() } elseif (Test-Path $src) { Get-Content $src -Raw -Encoding UTF8 } else { $src }
  try { $obj = $json | ConvertFrom-Json } catch { Fail "JSON de pasos no valido: $($_.Exception.Message)" }
  $steps = if ($obj.steps) { @($obj.steps) } else { @($obj) }
  foreach ($s in $steps) {
    $paso = [pscustomobject]@{ Cmd = "$($s.cmd)".ToLower(); Args = @($s.args | ForEach-Object { "$_" }) }
    $motivo = Test-PasoValido $paso
    if ($motivo) { Fail "Paso rechazado por esquema: $motivo" }
    $paso
  }
}

# ---------- main ----------
Log "CMD: $Cmd $(Clip ($Rest -join ' '))$(if ($DryRun) {' [dry-run]'})"
$exit = 0
try {
switch ($Cmd) {
  '_panic' {
    $created = $false; $mtx = New-Object Threading.Mutex($true, 'Local\ManoSeguraPanic', [ref]$created); if (-not $created) { exit }
    Add-Type -ReferencedAssemblies System.Windows.Forms -TypeDefinition @'
public class MsHot2 : System.Windows.Forms.NativeWindow { public event System.EventHandler Hot; public MsHot2(System.IntPtr h){ AssignHandle(h);} protected override void WndProc(ref System.Windows.Forms.Message m){ if (m.Msg==0x0312 && Hot!=null) Hot(this, System.EventArgs.Empty); base.WndProc(ref m);} }
'@
    $f = New-Object Windows.Forms.Form; $f.ShowInTaskbar = $false; $f.WindowState = 'Minimized'; $f.Opacity = 0
    $f.Add_Load({ if (-not [MS2.W]::RegisterHotKey($f.Handle, 1, 0x4003, 0x50)) { Log 'PANICO: no pude registrar Ctrl+Alt+P' } else { Log 'PANICO: escuchando Ctrl+Alt+P' } })
    $f.Add_HandleCreated({ $script:hw = New-Object MsHot2($f.Handle); $script:hw.add_Hot({
      Set-Content $DisabledFlag (Get-Date).ToString('o'); Remove-Item $TrustFile -ErrorAction SilentlyContinue; Stop-Indicador; Hide-Mano
      Get-CimInstance Win32_Process -Filter "Name='powershell.exe' OR Name='pwsh.exe'" | Where-Object { $_.ProcessId -ne $PID -and $_.CommandLine -match 'ManoSegura\.ps1' -and $_.CommandLine -notmatch '_panic|_indicador' } | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
      Log 'PANICO PULSADO: acciones detenidas, ManoSegura desactivada'; Audit '' 'panico' 'Ctrl+Alt+P' 'desactivada'
      [Windows.Forms.MessageBox]::Show('ManoSegura DESACTIVADA. Acciones pendientes canceladas.', 'ManoSegura - PANICO', 'OK', 'Warning', 'Button1', 'ServiceNotification') | Out-Null }) })
    [Windows.Forms.Application]::Run($f)
  }
  '_indicador' {
    $created = $false; $mtx = New-Object Threading.Mutex($true, 'Local\ManoSeguraIndicador', [ref]$created); if (-not $created) { exit }
    $a = Get-TargetMonitor
    $f = New-Object Windows.Forms.Form
    $f.FormBorderStyle = 'None'; $f.TopMost = $true; $f.ShowInTaskbar = $false; $f.StartPosition = 'Manual'
    $f.Size = New-Object Drawing.Size(430, 34); $f.BackColor = [Drawing.Color]::FromArgb(160, 20, 20)
    $f.Location = New-Object Drawing.Point(($a.Bounds.Left + 20), ($a.Bounds.Top + 16))
    $lbl = New-Object Windows.Forms.Label
    $lbl.Text = 'ManoSegura: CONTROL ACTIVO' + $(if (Test-AdminActivo) { ' - ADMINISTRADOR' } elseif (Test-TotalActivo) { ' - CONTROL TOTAL' } else { '' }) + '  (Ctrl+Alt+P = panico)'; $lbl.ForeColor = [Drawing.Color]::White
    $lbl.Font = New-Object Drawing.Font('Segoe UI', 10, [Drawing.FontStyle]::Bold); $lbl.Dock = 'Fill'; $lbl.TextAlign = 'MiddleCenter'
    $f.Controls.Add($lbl)
    $tm = New-Object Windows.Forms.Timer; $tm.Interval = 1000
    $tm.Add_Tick({ if (-not (Test-Path $IndicadorFlag) -or (Test-Path $DisabledFlag)) { $f.Close() } })
    $f.Add_Shown({ $tm.Start() })
    [Windows.Forms.Application]::Run($f)
  }

  '_mano' {
    # Overlay de la mano guante: transparente, click-through, sin foco, solo en el
    # monitor de trabajo. Lee state\mano.json (gesto + posicion) cada 50 ms.
    $created = $false; $mtx = New-Object Threading.Mutex($true, 'Local\ManoSeguraMano', [ref]$created); if (-not $created) { exit }
    Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
public class MsManoForm : System.Windows.Forms.Form {
  protected override System.Windows.Forms.CreateParams CreateParams {
    get { System.Windows.Forms.CreateParams cp = base.CreateParams;
      cp.ExStyle |= 0x80000 | 0x20 | 0x8000000 | 0x80; // LAYERED|TRANSPARENT(click-through)|NOACTIVATE|TOOLWINDOW
      return cp; } }
  protected override bool ShowWithoutActivation { get { return true; } }
}
'@
    $tam = [int]$Cfg.ManoTamano; if ($tam -lt 32) { $tam = 32 }; if ($tam -gt 160) { $tam = 160 }
    $f = New-Object MsManoForm
    $f.FormBorderStyle = 'None'; $f.TopMost = $true; $f.ShowInTaskbar = $false; $f.StartPosition = 'Manual'
    $f.Size = New-Object Drawing.Size($tam, [int]($tam * 1.45)); $f.BackColor = [Drawing.Color]::Magenta
    $f.TransparencyKey = [Drawing.Color]::Magenta
    $op = [double]$Cfg.ManoOpacidad; if ($op -lt 0.2) { $op = 0.2 }; if ($op -gt 1) { $op = 1 }; $f.Opacity = $op
    $script:gesto = 'abierta'; $script:ultimo = ''; $script:ojos = $true; $script:parpadeo = 0; $script:pausa = $false
    $f.Add_Paint({
      param($sender, $e)
      $g = $e.Graphics; $g.SmoothingMode = 'AntiAlias'; $g.TranslateTransform(0, [float]($tam * 0.42))
      $u = $tam / 72.0
      # Sombra suave bajo la mano (acabado profesional, no tapa el punto)
      $sombra = New-Object Drawing.SolidBrush([Drawing.Color]::FromArgb(70, 10, 18, 24))
      $g.FillEllipse($sombra, [float](18*$u), [float](40*$u), [float](38*$u), [float](28*$u)); $sombra.Dispose()
      $guante = New-Object Drawing.SolidBrush([Drawing.Color]::FromArgb(245, 248, 250))
      $borde  = New-Object Drawing.Pen([Drawing.Color]::FromArgb(20, 120, 80), [float](3 * $u))
      $acento = New-Object Drawing.SolidBrush([Drawing.Color]::FromArgb(61, 220, 151))
      function Dedo([double]$x, [double]$y, [double]$w, [double]$h) {
        $g.FillEllipse($guante, [float]($x*$u), [float]($y*$u), [float]($w*$u), [float]($h*$u))
        $g.DrawEllipse($borde, [float]($x*$u), [float]($y*$u), [float]($w*$u), [float]($h*$u)) }
      # Puno/palma base + puno (cuff) verde ManoSegura
      $g.FillEllipse($guante, [float](16*$u), [float](30*$u), [float](40*$u), [float](34*$u))
      $g.DrawEllipse($borde, [float](16*$u), [float](30*$u), [float](40*$u), [float](34*$u))
      $punoRect = New-Object Drawing.RectangleF([float](22*$u), [float](58*$u), [float](28*$u), [float](10*$u))
      $degradado = New-Object Drawing.Drawing2D.LinearGradientBrush($punoRect,
        [Drawing.Color]::FromArgb(61,220,151), [Drawing.Color]::FromArgb(20,140,95), 90.0)
      $g.FillRectangle($degradado, $punoRect); $degradado.Dispose()
      switch ($script:gesto) {
        'abierta'  { Dedo 8 18 12 26; Dedo 22 6 12 30; Dedo 36 6 12 30; Dedo 50 14 12 26; Dedo 54 34 14 12 }
        'senalar'  { Dedo 30 2 12 38; Dedo 44 26 12 16; Dedo 54 34 14 12 }
        'pellizco' { Dedo 26 12 12 28; Dedo 44 20 12 24
                     $g.DrawEllipse($borde, [float](30*$u), [float](4*$u), [float](16*$u), [float](16*$u)) }
        'agarrar'  { Dedo 18 24 12 18; Dedo 32 22 12 18; Dedo 46 24 12 18; Dedo 54 36 14 12 }
        'rueda'    { Dedo 22 6 12 30; Dedo 36 6 12 30
                     $g.DrawArc($borde, [float](14*$u), [float](2*$u), [float](44*$u), [float](44*$u), 300, 120) }
        'teclado'  { Dedo 14 22 11 24; Dedo 28 16 11 28; Dedo 42 22 11 24
                     $g.FillRectangle($acento, [float](8*$u), [float](64*$u), [float](56*$u), [float](5*$u)) }
        'mirar'    { Dedo 22 10 12 26; Dedo 38 10 12 26
                     $g.FillEllipse($acento, [float](30*$u), [float](38*$u), [float](12*$u), [float](12*$u)) }
        'espera'   { Dedo 8 18 12 26; Dedo 22 6 12 30; Dedo 36 6 12 30; Dedo 50 14 12 26
                     $g.DrawLine($borde, [float](10*$u), [float](66*$u), [float](62*$u), [float](66*$u)) }
        default    { Dedo 22 6 12 30; Dedo 36 6 12 30 }
      }
      # Ojos de la IA sobre la mano: pupilas hacia el punto de accion (la mano
      # esta centrada en el, asi que miran hacia abajo-centro; de frente al
      # pedir consentimiento; cerrados en pausa). Parpadeo breve cada ~4 s.
      if ($script:ojos) {
        $cerrados = $script:pausa -or ($script:parpadeo -gt 0)
        foreach ($ex in @(18, 42)) {
          if ($cerrados) {
            $g.DrawArc($borde, [float]($ex*$u), [float](-2*$u), [float](14*$u), [float](10*$u), 15, 150)
          } else {
            $g.FillEllipse([Drawing.Brushes]::White, [float]($ex*$u), [float](-6*$u), [float](15*$u), [float](17*$u))
            $g.DrawEllipse($borde, [float]($ex*$u), [float](-6*$u), [float](15*$u), [float](17*$u))
            $dx = if ($script:gesto -eq 'espera') { 0 } else { 1.5 }
            $dy = if ($script:gesto -eq 'espera') { 0 } else { 3.5 }
            if ($script:gesto -eq 'mirar') { $dy = 4.5 }
            $iris = New-Object Drawing.SolidBrush([Drawing.Color]::FromArgb(18, 90, 70))
            $g.FillEllipse($iris, [float](($ex+3.8+$dx)*$u), [float](($dy-0.8)*$u), [float](7.4*$u), [float](8.6*$u)); $iris.Dispose()
            $g.FillEllipse([Drawing.Brushes]::Black, [float](($ex+5.2+$dx)*$u), [float](($dy+0.6)*$u), [float](4.6*$u), [float](5.6*$u))
            $g.FillEllipse([Drawing.Brushes]::White, [float](($ex+6.2+$dx)*$u), [float](($dy+0.8)*$u), [float](1.8*$u), [float](1.8*$u))
          }
        }
      }
      $guante.Dispose(); $borde.Dispose(); $acento.Dispose()
    })
    $script:destX = 0; $script:destY = 0
    $tm = New-Object Windows.Forms.Timer; $tm.Interval = 30
    $tm.Add_Tick({
      # Movimiento suave hacia el destino (interpolacion), sin saltos.
      if ($f.Visible -and -not $script:pausa) {
        $nx = $f.Location.X + [int](($script:destX - $f.Location.X) * 0.35)
        $ny = $f.Location.Y + [int](($script:destY - $f.Location.Y) * 0.35)
        if ([math]::Abs($script:destX - $nx) -le 2) { $nx = $script:destX }
        if ([math]::Abs($script:destY - $ny) -le 2) { $ny = $script:destY }
        if ($nx -ne $f.Location.X -or $ny -ne $f.Location.Y) { $f.Location = New-Object Drawing.Point($nx, $ny) }
      }
      if ((Test-Path $DisabledFlag) -or -not (Test-ManoActiva)) { $f.Hide(); return }
      if (Test-Path $PausedFlag) {
        # En pausa: mano quieta en la esquina del monitor de trabajo, ojos cerrados.
        if (-not $script:pausa) { $script:pausa = $true; $script:gesto = 'espera'
          $monP = Get-TargetMonitor; $f.Location = New-Object Drawing.Point(($monP.Bounds.Left + 24), ($monP.Bounds.Top + 48))
          if (-not $f.Visible) { $f.Show() }; $f.Invalidate() }
        return
      }
      $script:pausa = $false
      $script:parpadeo = if ((Get-Date).Second % 4 -eq 0 -and (Get-Date).Millisecond -lt 150) { 1 } else { 0 }
      if ($f.Visible -and $script:parpadeo) { $f.Invalidate() }
      if (-not (Test-Path $ManoFile)) { $f.Hide(); return }
      try {
        $raw = Get-Content $ManoFile -Raw -Encoding UTF8
        if ($raw -ne $script:ultimo) {
          $script:ultimo = $raw; $o = $raw | ConvertFrom-Json
          $script:gesto = "$($o.gesto)"; $script:ojos = [bool]$o.ojos
          $mon = Get-TargetMonitor
          $x = [int]$o.x; $y = [int]$o.y
          # Confinada al monitor de trabajo: fuera de el, la mano no aparece.
          if (-not $o.visible -or $script:gesto -eq 'oculta' -or -not (Test-PuntoEnRect $x $y $mon.Bounds)) { $f.Hide(); return }
          # Sigue al raton DESDE ARRIBA: ojos+mano por encima del punto de accion,
          # pupilas mirando hacia abajo al punto exacto, sin tapar el elemento.
          # Viaja con la accion por todo el monitor (vertical y horizontal),
          # nunca fijo en el centro; destino limitado al monitor de trabajo.
          $script:destX = [math]::Max($mon.Bounds.Left, [math]::Min($x - [int]($tam/2), $mon.Bounds.Right - $tam))
          $script:destY = [math]::Max($mon.Bounds.Top, [math]::Min($y - [int]($tam * 1.45) - 10, $mon.Bounds.Bottom - [int]($tam * 1.45)))
          if (-not $f.Visible) { $f.Location = New-Object Drawing.Point($script:destX, $script:destY); $f.Show() }
          $f.Invalidate()
        }
      } catch {}
    })
    $f.Add_Shown({ $tm.Start() })
    [Windows.Forms.Application]::Run($f)
  }
  'version' { "ManoSegura $Version" }
  'monitors' {
    $tm = Get-TargetMonitor; $i = 0
    if ($Compact) {
      $lista = @(Get-Monitors | ForEach-Object { $o = [ordered]@{ n = $i; nombre = $_.DeviceName; x = $_.Bounds.X; y = $_.Bounds.Y; w = $_.Bounds.Width; h = $_.Bounds.Height; primario = [bool]$_.Primary; trabajo = [bool]($_.DeviceName -eq $tm.DeviceName) }; $i++; $o })
      New-RespuestaCompacta @{ ok = $true; cmd = 'monitors'; monitor = (Get-MonitorIndex $tm); resultados = $lista }
    } else {
      Get-Monitors | ForEach-Object { "[{0}] {1}  {2}  primario={3}  trabajo={4}  id={5}" -f $i, $_.DeviceName, $_.Bounds, $_.Primary, ($_.DeviceName -eq $tm.DeviceName), $_.MonitorId; $i++ }
      'Elige donde trabaja la IA con: monitor <numero|nombre|ventana>  (el otro monitor queda libre)' } }
  'monitor' { Do-Action 'monitor' $Rest }
  'mano' {
    $que = if ($Rest.Count) { "$($Rest[0])".ToLower() } else { 'status' }
    switch ($que) {
      'off' { Set-Content $ManoOffFlag (Get-Date).ToString('o'); Hide-Mano; 'Mano guante apagada (tu raton sigue igual; la IA actua sin mano visible).' }
      'on'  { Remove-Item $ManoOffFlag -ErrorAction SilentlyContinue; Ensure-Mano; 'Mano guante encendida.' }
      'ojos-off' { $Cfg.OjosIA = $false; 'Ojos apagados en esta sesion (permanente: OjosIA=false en config.json).' }
      'ojos-on'  { $Cfg.OjosIA = $true; 'Ojos encendidos en esta sesion (permanente: OjosIA=true en config.json).' }
      default { "Mano guante: activa=$(Test-ManoActiva) config=$($Cfg.ManoGuante) tamano=$($Cfg.ManoTamano) opacidad=$($Cfg.ManoOpacidad) restaurar-raton=$($Cfg.RestaurarRaton)" } } }
  'list-windows' { Get-Windows | Format-Table -AutoSize | Out-String -Width 300 }
  'status' {
    $tm = Get-TargetMonitor; $t = Get-Trust
    "ManoSegura $Version"; "Desactivada: $(Test-Path $DisabledFlag)"
    "Nivel maximo: $($Cfg.NivelMaximo)  SoloLectura: $($Cfg.SoloLectura)  RequerirToken: $($Cfg.RequerirToken)"
    "Sesion de confianza: $(if ($t) { "nivel $($t.nivel) hasta $($t.hasta)" } else { 'ninguna' })"
    "Monitor de trabajo: [$(Get-MonitorIndex $tm)] $($tm.DeviceName) $($tm.Bounds) (los demas libres)"; "Mano guante: $(Test-ManoActiva)"; "Capturas: $Shots"
    "Control total: $(Test-TotalActivo)  Administrador: $(Test-AdminActivo)  Elevado: $(Test-Elevado) (solo los activa el dueno: total on / admin on)"
    "Objetivo: $(if (Test-Path $TargetFile) { $h=[IntPtr][int64](Get-Content $TargetFile -Raw).Trim(); "$h  $(Get-Title $h)" } else { '(ninguno)' })"
    $m = $null; "Panico escuchando: $([Threading.Mutex]::TryOpenExisting('Local\ManoSeguraPanic',[ref]$m))" }
  'start-panic' { Ensure-Panic; 'Escucha de panico (Ctrl+Alt+P) activa.' }
  'token-new' {
    $tok = New-TokenLocal; Set-Content $TokenFile $tok -Encoding UTF8
    Log 'Token local generado (no se registra el valor)'; Audit '' 'token-new' '' 'generado'
    "Token local nuevo guardado en state\token.txt. Pasaselo a tu asistente por un canal seguro y activa RequerirToken en config.json.`nToken: $tok" }
  'session-end' { Remove-Item $TrustFile -ErrorAction SilentlyContinue; Stop-Indicador; 'Sesion terminada.' }
  'console-list' {
    $lista = if (@($Cfg.ConsolaPermitidos).Count) { @($Cfg.ConsolaPermitidos) } else { $script:ManoConsolaDefecto }
    "Comandos de consola permitidos (primer token):"; $lista -join ', ' }
  'batch' {
    if (-not $Rest.Count) { Fail 'Uso: batch <steps.json>' }
    $steps = @(Read-Steps ($Rest -join ' '))
    $lote = Test-LoteValido $steps; if ($lote.Motivo) { Fail $lote.Motivo }
    Assert-Enabled; Assert-Token; Ensure-Panic
    $nivelBatch = 'ver'
    foreach ($s in $steps) {
      $n = Assert-Nivel $s.Cmd
      if ($s.Cmd -eq 'console') {
        $cl = Test-ClasificarConsola ($s.Args -join ' ') @($Cfg.ConsolaPermitidos) @($Cfg.ConsolaPermitidosAdmin) (Test-AdminActivo) (Test-TotalActivo)
        if ($cl.Clase -ne 'permitido') { Fail "Paso de consola rechazado en lote ($($cl.Clase)): $($cl.Motivo) Los destructivos van de uno en uno." }
      }
      $motivoAmbito = Test-AmbitoPermite $s.Cmd (Test-TotalActivo)
      if ($motivoAmbito) { Fail $motivoAmbito }
      if ((Get-NivelValor $n) -gt (Get-NivelValor $nivelBatch)) { $nivelBatch = $n }
    }
    $summary = ($steps | ForEach-Object -Begin { $n = 0 } -Process { $n++; "$n. $($_.Cmd) $(Clip ($_.Args -join ' '))" }) -join "`r`n"
    $needsTarget = @($steps | Where-Object { $_.Cmd -in 'click','move','drag','type','paste','key','scroll' }).Count -gt 0
    if ($needsTarget -and $steps[0].Cmd -ne 'focus') { $h = Get-Target; $t = Assert-Allowed $h; $summary += "`r`nVentana: $t" }
    if (-not (Confirm-Action "Ejecutar $($steps.Count) pasos (nivel maximo del lote: $nivelBatch):`r`n$summary" $nivelBatch)) { Cancelled 'batch' }
    $script:BatchApproved = $true; $script:BatchNivel = $nivelBatch; $i = 0; $resultados = @()
    foreach ($s in $steps) { $i++; Assert-Enabled; $salida = "$(Do-Action $s.Cmd $s.Args)"
      if ($Compact) { $resultados += $salida } else { "[$i/$($steps.Count)] $salida" } }
    Log "HECHO batch $($steps.Count) pasos"; Audit $nivelBatch 'batch' "$($steps.Count) pasos" 'hecho'
    if ($Compact) { New-RespuestaCompacta @{ ok = $true; cmd = 'batch'; n = $steps.Count; resultados = @($resultados) } }
    else { "OK batch ($($steps.Count) pasos)" }
  }

  'pause' { Set-Content $PausedFlag (Get-Date).ToString('o'); Hide-Mano; Log 'PAUSA por el usuario'; Audit '' 'pause' '' 'pausada'; 'ManoSegura EN PAUSA. Reanuda con: resume' }
  'resume' { Remove-Item $PausedFlag -ErrorAction SilentlyContinue; Log 'Reanudada por el usuario'; 'ManoSegura reanudada.' }
  'panel' {
    $m = $null
    if ([Threading.Mutex]::TryOpenExisting('Local\ManoSeguraPanel', [ref]$m)) { $m.Dispose(); 'El panel ya esta abierto.'; break }
    Start-Process powershell.exe -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$Self`"",'_panel') | Out-Null
    'Panel de ManoSegura abierto (ventana local del dueno del PC).' }
  '_panel' {
    # Panel del dueno, acabado profesional (2.3): sistema de diseno propio
    # (paleta oscura + acento ManoSegura, tarjetas redondeadas GDI+, estados
    # semanticos verde/ambar/rojo/gris, iconos por accion). WinForms desde
    # PowerShell: sin dependencias ni servidor web, nada escucha en red.
    $created = $false; $mtx = New-Object Threading.Mutex($true, 'Local\ManoSeguraPanel', [ref]$created); if (-not $created) { exit }
    Ensure-Panic
    Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
public class MsTarjeta : System.Windows.Forms.Panel {
  public System.Drawing.Color BordeColor = System.Drawing.Color.FromArgb(38,52,69);
  protected override void OnPaint(System.Windows.Forms.PaintEventArgs e) {
    var g = e.Graphics; g.SmoothingMode = System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
    int r = 14; var rect = new System.Drawing.Rectangle(1, 1, Width - 3, Height - 3);
    using (var path = new System.Drawing.Drawing2D.GraphicsPath()) {
      path.AddArc(rect.X, rect.Y, r, r, 180, 90); path.AddArc(rect.Right - r, rect.Y, r, r, 270, 90);
      path.AddArc(rect.Right - r, rect.Bottom - r, r, r, 0, 90); path.AddArc(rect.X, rect.Bottom - r, r, r, 90, 90);
      path.CloseFigure();
      using (var sombra = new System.Drawing.SolidBrush(System.Drawing.Color.FromArgb(60,0,0,0)))
        g.FillPath(sombra, path);
      using (var relleno = new System.Drawing.SolidBrush(BackColor)) g.FillPath(relleno, path);
      using (var pen = new System.Drawing.Pen(BordeColor, 1f)) g.DrawPath(pen, path);
    }
    base.OnPaint(e);
  }
}
'@
    $pal = Get-PaletaManoSegura
    function C([string]$hex) { [Drawing.ColorTranslator]::FromHtml($hex) }
    $fondo = C $pal.Fondo; $tarjeta = C $pal.Tarjeta; $borde = C $pal.Borde
    $acento = C $pal.Acento; $texto = C $pal.Texto; $suave = C $pal.Suave
    $colEstado = @{ verde = (C $pal.Verde); ambar = (C $pal.Ambar); rojo = (C $pal.Rojo); gris = (C $pal.Gris) }
    $fTitulo = New-Object Drawing.Font('Segoe UI', 20, [Drawing.FontStyle]::Bold)
    $fSub    = New-Object Drawing.Font('Segoe UI', 9.5)
    $fCardT  = New-Object Drawing.Font('Segoe UI', 8.5, [Drawing.FontStyle]::Bold)
    $fCardV  = New-Object Drawing.Font('Segoe UI', 11, [Drawing.FontStyle]::Bold)
    $fCardS  = New-Object Drawing.Font('Segoe UI', 9)
    $fBtn    = New-Object Drawing.Font('Segoe UI', 11, [Drawing.FontStyle]::Bold)

    $f = New-Object Windows.Forms.Form
    $f.Text = "ManoSegura $Version - Panel"; $f.Size = New-Object Drawing.Size(980, 700)
    $f.MinimumSize = New-Object Drawing.Size(880, 620)
    $f.BackColor = $fondo; $f.ForeColor = $texto; $f.StartPosition = 'CenterScreen'
    $f.Font = New-Object Drawing.Font('Segoe UI', 10)

    # Cabecera: marca + lema + pastilla de estado general
    $titulo = New-Object Windows.Forms.Label; $titulo.Text = '🖐 ManoSegura'; $titulo.Font = $fTitulo
    $titulo.ForeColor = $acento; $titulo.Location = '24,14'; $titulo.AutoSize = $true
    $lema = New-Object Windows.Forms.Label
    $lema.Text = 'Una ventana. Un monitor. Tu permiso. Pocos tokens. / One window. One monitor. Your permission. Few tokens.'
    $lema.ForeColor = $suave; $lema.Font = $fSub; $lema.Location = '27,54'; $lema.AutoSize = $true
    $pastilla = New-Object Windows.Forms.Label; $pastilla.Location = '760,20'; $pastilla.Size = '196,34'
    $pastilla.TextAlign = 'MiddleCenter'; $pastilla.Font = $fBtn; $pastilla.ForeColor = [Drawing.Color]::Black
    $pastilla.Anchor = 'Top,Right'

    # Tarjetas de estado (titulo pequeno + valor + detalle)
    function New-Tarjeta([string]$tituloTxt, [int]$x, [int]$y, [int]$w) {
      $card = New-Object MsTarjeta; $card.Location = "$x,$y"; $card.Size = "$w,86"
      $card.BackColor = $tarjeta; $card.BordeColor = $borde
      $t = New-Object Windows.Forms.Label; $t.Text = $tituloTxt; $t.Font = $fCardT; $t.ForeColor = $suave
      $t.Location = '14,10'; $t.Size = "$($w-28),16"
      $v = New-Object Windows.Forms.Label; $v.Font = $fCardV; $v.ForeColor = $texto
      $v.Location = '14,28'; $v.Size = "$($w-28),24"
      $s = New-Object Windows.Forms.Label; $s.Font = $fCardS; $s.ForeColor = $suave
      $s.Location = '14,54'; $s.Size = "$($w-28),26"
      $card.Controls.AddRange(@($t,$v,$s))
      return @{ Card = $card; Valor = $v; Detalle = $s }
    }
    $cMonitor = New-Tarjeta '🖥 MONITOR DE TRABAJO / WORK MONITOR' 24 88 300
    $cVentana = New-Tarjeta '▦ VENTANA AUTORIZADA / AUTHORIZED WINDOW' 338 88 300
    $cSesion  = New-Tarjeta '🔒 NIVEL Y SESION / LEVEL & SESSION' 652 88 304
    $cSesion.Card.Anchor = 'Top,Right'
    $cMano    = New-Tarjeta '👀 MANO Y OJOS DE LA IA / AI HAND & EYES' 24 186 300
    $cAhorro  = New-Tarjeta '◐ AHORRO DE TOKENS / TOKEN SAVINGS' 338 186 300

    # Vista previa de lo que ve la IA, en su tarjeta
    $cardVista = New-Object MsTarjeta; $cardVista.Location = '652,186'; $cardVista.Size = '304,86'
    $cardVista.BackColor = $tarjeta; $cardVista.BordeColor = $borde; $cardVista.Anchor = 'Top,Right'
    $vistaLbl = New-Object Windows.Forms.Label; $vistaLbl.Text = 'LO QUE VE LA IA / WHAT THE AI SEES'
    $vistaLbl.Font = $fCardT; $vistaLbl.ForeColor = $suave; $vistaLbl.Location = '14,10'; $vistaLbl.AutoSize = $true
    $vista = New-Object Windows.Forms.PictureBox; $vista.Location = '14,30'; $vista.Size = '276,48'
    $vista.BackColor = $fondo; $vista.SizeMode = 'Zoom'
    $cardVista.Controls.AddRange(@($vistaLbl,$vista))

    # Registro reciente con iconos por tipo de accion
    $regLbl = New-Object Windows.Forms.Label; $regLbl.Text = 'REGISTRO RECIENTE / RECENT ACTIVITY'
    $regLbl.Font = $fCardT; $regLbl.ForeColor = $suave; $regLbl.Location = '24,288'; $regLbl.AutoSize = $true
    $registro = New-Object Windows.Forms.TextBox; $registro.Multiline = $true; $registro.ReadOnly = $true
    $registro.ScrollBars = 'Vertical'; $registro.Location = '24,310'; $registro.Size = '932,170'
    $registro.BackColor = $tarjeta; $registro.ForeColor = $texto; $registro.BorderStyle = 'FixedSingle'
    $registro.Font = New-Object Drawing.Font('Consolas', 9.5); $registro.Anchor = 'Top,Left,Right'

    # Selector de monitor + mano (fila de ajustes)
    $monLbl = New-Object Windows.Forms.Label; $monLbl.Text = 'Monitor de trabajo de la IA (el otro queda libre para ti):'
    $monLbl.ForeColor = $suave; $monLbl.Font = $fSub; $monLbl.Location = '24,494'; $monLbl.AutoSize = $true
    $monLbl.Anchor = 'Bottom,Left'
    $monSel = New-Object Windows.Forms.ComboBox; $monSel.Location = '24,518'; $monSel.Size = '380,30'
    $monSel.DropDownStyle = 'DropDownList'; $monSel.Anchor = 'Bottom,Left'
    $mi = 0; foreach ($mm in (Get-Monitors)) { [void]$monSel.Items.Add("[$mi] $($mm.DeviceName) $($mm.Bounds.Width)x$($mm.Bounds.Height)$(if ($mm.Primary) {' (principal)'})"); $mi++ }
    $monSel.SelectedIndex = [math]::Max(0, (Get-MonitorIndex (Get-TargetMonitor)))
    $btnMonitor = New-Object Windows.Forms.Button; $btnMonitor.Text = 'Trabajar aqui'
    $btnMonitor.Location = '416,517'; $btnMonitor.Size = '150,32'; $btnMonitor.Anchor = 'Bottom,Left'
    $btnMonitor.BackColor = $acento; $btnMonitor.ForeColor = [Drawing.Color]::Black
    $btnMonitor.FlatStyle = 'Flat'; $btnMonitor.Font = $fBtn
    $btnMonitor.Add_Click({ if ($monSel.SelectedIndex -ge 0) { "$($monSel.SelectedIndex)" | Set-Content $MonitorFile
      Remove-Item $PausedFlag -ErrorAction SilentlyContinue; Stop-Indicador; Ensure-Indicador
      Log "Monitor de trabajo elegido desde el panel: $($monSel.SelectedIndex)"; Audit 'control' 'monitor' "panel $($monSel.SelectedIndex)" 'hecho' } })
    $chkMano = New-Object Windows.Forms.CheckBox; $chkMano.Text = '🖐 Mano con guante y ojos de la IA'
    $chkMano.Location = '590,522'; $chkMano.Size = '300,26'; $chkMano.Anchor = 'Bottom,Left'
    $chkMano.Checked = (Test-ManoActiva); $chkMano.ForeColor = $texto
    $chkMano.Add_CheckedChanged({ if ($chkMano.Checked) { Remove-Item $ManoOffFlag -ErrorAction SilentlyContinue; Ensure-Mano }
      else { Set-Content $ManoOffFlag (Get-Date).ToString('o'); Hide-Mano } })
    # 2.4: interruptores del dueno - control total y administrador (UAC).
    # Activarlos pasa por el mismo aviso que los comandos total/admin on:
    # confirmacion expresa y, en administrador, el aviso UAC del sistema.
    # La contrasena la escribe el usuario en el aviso de Windows, nunca aqui.
    $chkTotal = New-Object Windows.Forms.CheckBox; $chkTotal.Text = '🌐 Control total / Full control'
    $chkTotal.Location = '24,540'; $chkTotal.Size = '280,26'; $chkTotal.Anchor = 'Bottom,Left'
    $chkTotal.Checked = (Test-TotalActivo); $chkTotal.ForeColor = $texto
    $chkTotal.Add_CheckedChanged({
      if ($chkTotal.Checked -and -not (Test-TotalActivo)) {
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $Self total on | Out-Null
        $chkTotal.Checked = (Test-TotalActivo) }
      elseif (-not $chkTotal.Checked -and (Test-TotalActivo)) { Set-Modos '' $null; Audit 'control' 'total-off' 'panel' 'apagado' } })
    $chkAdmin = New-Object Windows.Forms.CheckBox; $chkAdmin.Text = '🛡 Administrador / Administrator (UAC)'
    $chkAdmin.Location = '316,540'; $chkAdmin.Size = '330,26'; $chkAdmin.Anchor = 'Bottom,Left'
    $chkAdmin.Checked = (Test-AdminActivo); $chkAdmin.ForeColor = $texto
    $chkAdmin.Add_CheckedChanged({
      if ($chkAdmin.Checked -and -not (Test-AdminActivo)) {
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $Self admin on | Out-Null
        $chkAdmin.Checked = (Test-AdminActivo) }
      elseif (-not $chkAdmin.Checked -and (Test-AdminActivo)) { Set-Modos $null ''; Audit 'consola' 'admin-off' 'panel' 'apagado' } })
    $lblModos = New-Object Windows.Forms.Label
    $lblModos.Location = '660,544'; $lblModos.Size = '320,22'; $lblModos.Anchor = 'Bottom,Left'
    $lblModos.ForeColor = $suave; $lblModos.Font = $fSub

    # Botones principales: grandes, semanticos, con confirmacion en lo peligroso
    function New-BotonPanel([string]$txt, [int]$x, $color, $accion) {
      $b = New-Object Windows.Forms.Button; $b.Text = $txt; $b.Location = "$x,578"; $b.Size = '222,52'
      $b.BackColor = $color; $b.ForeColor = [Drawing.Color]::Black; $b.Font = $fBtn
      $b.FlatStyle = 'Flat'; $b.FlatAppearance.BorderSize = 0; $b.Anchor = 'Bottom,Left'
      $b.Add_Click($accion); return $b
    }
    $btnPausa = New-BotonPanel '❚❚ Pausar / Pause' 24 (C $pal.Ambar) {
      if (Test-Path $PausedFlag) { Remove-Item $PausedFlag -ErrorAction SilentlyContinue }
      else { Set-Content $PausedFlag (Get-Date).ToString('o'); Hide-Mano } }
    $btnPanico = New-BotonPanel '⛔ PANICO / PANIC' 260 (C $pal.Rojo) {
      $r = [Windows.Forms.MessageBox]::Show("Desactivar ManoSegura al instante y cancelar todo?`nDisable ManoSegura immediately and cancel everything?",
        'ManoSegura - PANICO', 'YesNo', 'Warning', 'Button2')
      if ($r -eq 'Yes') { Set-Content $DisabledFlag (Get-Date).ToString('o'); Remove-Item $TrustFile -ErrorAction SilentlyContinue; Remove-Item $ModosFile -ErrorAction SilentlyContinue
        Stop-Indicador; Hide-Mano; Log 'PANICO desde el panel'; Audit '' 'panico' 'panel' 'desactivada' } }
    $btnSesion = New-BotonPanel 'Cerrar sesion / End session' 496 (C '#A0BEDC') {
      $r = [Windows.Forms.MessageBox]::Show("Cerrar la sesion de confianza? La IA volvera a pedir permiso por accion.`nEnd the trust session? The AI will ask permission per action again.",
        'ManoSegura', 'YesNo', 'Question', 'Button2')
      if ($r -eq 'Yes') { Remove-Item $TrustFile -ErrorAction SilentlyContinue; Stop-Indicador } }
    $btnReactivar = New-BotonPanel '● Reactivar / Re-enable' 732 $acento {
      Remove-Item $DisabledFlag -ErrorAction SilentlyContinue; Remove-Item $PausedFlag -ErrorAction SilentlyContinue }
    $btnReactivar.Anchor = 'Bottom,Right'
    $pie = New-Object Windows.Forms.Label
    $pie.Text = 'Panico rapido: Ctrl+Alt+P  ·  Todo ocurre en tu PC: sin nube, sin cuentas. / Panic shortcut: Ctrl+Alt+P · Everything stays on your PC.'
    $pie.ForeColor = $suave; $pie.Font = $fSub; $pie.Location = '24,644'; $pie.AutoSize = $true; $pie.Anchor = 'Bottom,Left'

    $f.Controls.AddRange(@($titulo,$lema,$pastilla,$cMonitor.Card,$cVentana.Card,$cSesion.Card,
      $cMano.Card,$cAhorro.Card,$cardVista,$regLbl,$registro,$monLbl,$monSel,$btnMonitor,$chkMano,
      $btnPausa,$btnPanico,$btnSesion,$btnReactivar,$chkTotal,$chkAdmin,$lblModos,$pie))
    $f.AcceptButton = $btnPausa

    $tm = New-Object Windows.Forms.Timer; $tm.Interval = 1000
    $tm.Add_Tick({
      $t = Get-Trust; $tm2 = Get-TargetMonitor
      $obj = '(ninguna / none)'
      if (Test-Path $TargetFile) { try { $h=[IntPtr][int64](Get-Content $TargetFile -Raw).Trim(); $obj = Get-Title $h } catch {} }
      $sit = if (Test-Path $DisabledFlag) { 'desactivada' } elseif (Test-Path $PausedFlag) { 'pausa' } else { 'activa' }
      $ev = Get-EstadoVisual $sit
      $pastilla.Text = "$($ev.Icono) $($ev.Texto)"; $pastilla.BackColor = $colEstado[$ev.Color]
      $cMonitor.Valor.Text = "[$(Get-MonitorIndex $tm2)] $($tm2.DeviceName)"
      $cMonitor.Detalle.Text = "$($tm2.Bounds.Width)x$($tm2.Bounds.Height) - el otro monitor queda libre"
      $cVentana.Valor.Text = $obj
      $cVentana.Detalle.Text = 'Solo esta ventana recibe acciones'
      $cSesion.Valor.Text = "Nivel maximo: $($Cfg.NivelMaximo)$(if (Test-AdminActivo) { ' - ADMINISTRADOR' } elseif (Test-TotalActivo) { ' - CONTROL TOTAL' })"
      $chkTotal.Checked = (Test-TotalActivo); $chkAdmin.Checked = (Test-AdminActivo)
      $lblModos.Text = "Total: $(Test-TotalActivo) · Admin: $(Test-AdminActivo) · Elevado: $(Test-Elevado)" 
      $cSesion.Detalle.Text = if ($t) { "Sesion nivel $($t.nivel) hasta $($t.hasta)" } else { 'Sin sesion: permiso por accion' }
      $mirando = 'Sin mirar ahora'
      if (Test-Path $ManoFile) { try { $mo = Get-Content $ManoFile -Raw -Encoding UTF8 | ConvertFrom-Json
        $mirando = "Mirando a: $($mo.gesto) en ($($mo.x),$($mo.y))$(if (-not $mo.visible) {' (oculta)'})" } catch {} }
      $cMano.Valor.Text = if (Test-ManoActiva) { 'Mano visible' } else { 'Mano apagada' }
      $cMano.Detalle.Text = $mirando
      if (Test-Path $LastShotFile) { try { $ls = Get-Content $LastShotFile -Raw -Encoding UTF8 | ConvertFrom-Json
        $cAhorro.Valor.Text = "Ultima captura: $($ls.bytes) bytes"
        $cAhorro.Detalle.Text = "Modo $($ls.modo) - ahorro $($ls.ahorro_pct)% vs PNG completo" } catch {} }
      else { $cAhorro.Valor.Text = 'Sin capturas aun'; $cAhorro.Detalle.Text = 'Capturas eco, mini, zoom y sin-cambios' }
      $btnPausa.Text = if (Test-Path $PausedFlag) { '▶ Reanudar / Resume' } else { '❚❚ Pausar / Pause' }
      if (Test-Path $AuditFile) {
        $ultimas = @(Get-Content $AuditFile -Tail 12 -Encoding UTF8 | ForEach-Object {
          try { $o = $_ | ConvertFrom-Json; "$($o.hora)  $(Get-IconoAccion $o.accion) [$($o.nivel)] $($o.accion) - $($o.detalle) -> $($o.resultado)" } catch { $_ } })
        $nuevo = ($ultimas -join "`r`n"); if ($registro.Text -ne $nuevo) { $registro.Text = $nuevo }
      }
      $ultimaImg = Join-Path $Shots 'latest.jpg'; if (-not (Test-Path $ultimaImg)) { $ultimaImg = Join-Path $Shots 'latest.png' }
      if (Test-Path $ultimaImg) {
        try { $fs = [IO.File]::OpenRead($ultimaImg); $img = [Drawing.Image]::FromStream($fs); $fs.Dispose()
              if ($vista.Image) { $vista.Image.Dispose() }; $vista.Image = $img } catch {}
      }
    })
    $f.Add_Shown({ $tm.Start() }); $f.Add_FormClosed({ $tm.Stop() })
    [Windows.Forms.Application]::Run($f)
  }
  'enable' {
    if (-not (Test-Path $DisabledFlag)) { 'Ya estaba activada.'; break }
    Remove-Item $DisabledFlag; if (Confirm-Action 'REACTIVAR ManoSegura despues del boton de panico' 'control' -NoTrust) { 'Reactivada.' } else { Set-Content $DisabledFlag (Get-Date).ToString('o'); 'Sigue desactivada.' } }
  'disable' { Set-Content $DisabledFlag (Get-Date).ToString('o'); Remove-Item $TrustFile -ErrorAction SilentlyContinue; Remove-Item $ModosFile -ErrorAction SilentlyContinue; Stop-Indicador; Log 'Desactivada por comando'; 'Desactivada.' }
  'trust-off' { Remove-Item $TrustFile -ErrorAction SilentlyContinue; Stop-Indicador; 'Sesion de confianza desactivada.' }
  'check-title' { $t = $Rest -join ' '; if ($t -match $BlockedRegex) { "BLOQUEADA: $t" } else { "permitida: $t" } }
  'check-console' { $cl = Test-ClasificarConsola ($Rest -join ' ') @($Cfg.ConsolaPermitidos) @($Cfg.ConsolaPermitidosAdmin) (Test-AdminActivo) (Test-TotalActivo)
    "$($cl.Clase.ToUpper()): $($Rest -join ' ')$(if ($cl.Motivo) { " - $($cl.Motivo)" })" }
  'total' {
    $que = if ($Rest.Count) { "$($Rest[0])".ToLower() } else { 'status' }
    switch ($que) {
      'on' {
        $minutos = if ($Rest.Count -gt 1 -and "$($Rest[1])" -match '^\d+$') { [int]$Rest[1] } else { [int]$Cfg.TotalMinutos }
        $aviso = "ACTIVAR CONTROL TOTAL: la IA podra trabajar en cualquier ventana y monitor, abrir aplicaciones y usar consola amplia durante $minutos min. Siguen prohibidos: contrasenas, login y pagos; los destructivos pediran tu confirmacion expresa. Pausa y panico cortan igual."
        if ($DryRun) { "[dry-run] pediria confirmacion del dueno: $aviso"; '[dry-run] sin esa confirmacion NO hay control total.' }
        elseif (Confirm-Action $aviso 'control' -NoTrust) {
          Set-Modos ((Get-Date).AddMinutes($minutos).ToString('o')) $null
          Audit 'control' 'total-on' "$minutos min" 'activado por el dueno'
          "CONTROL TOTAL activo $minutos min (apagar: total off; panico lo corta)." }
        else { Audit 'control' 'total-on' '' 'cancelado'; 'Control total NO activado.' } }
      'off' { Set-Modos '' $null; Audit 'control' 'total-off' '' 'apagado'; 'Control total apagado: vuelta a una ventana en un monitor.' }
      default { "Control total: $(Test-TotalActivo) (apagado por defecto; lo activa el dueno con: total on [minutos])" } } }
  'admin' {
    $que = if ($Rest.Count) { "$($Rest[0])".ToLower() } else { 'status' }
    switch ($que) {
      'on' {
        $minutos = if ($Rest.Count -gt 1 -and "$($Rest[1])" -match '^\d+$') { [int]$Rest[1] } else { [int]$Cfg.AdminMinutos }
        if ($DryRun) { '[dry-run] saldria el aviso UAC de Windows para que TU aceptes (y escribas tu contrasena si Windows la pide). ManoSegura nunca la ve ni la guarda.'
                       '[dry-run] sin ese aviso aceptado NO hay administrador.' }
        elseif (Test-Elevado) {
          Set-Modos $null ((Get-Date).AddMinutes($minutos).ToString('o'))
          Audit 'consola' 'admin-on' "$minutos min" 'ya elevado, activado por el dueno'
          "ADMINISTRADOR activo $minutos min (este proceso ya esta elevado). Apagar: admin off." }
        else {
          # Relanza el panel elevado: Windows muestra el aviso UAC; si el dueno
          # lo rechaza, Start-Process lanza excepcion y seguimos en modo normal.
          try {
            Start-Process powershell.exe -Verb RunAs -ArgumentList @('-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$Self`"",'admin','on',"$minutos") | Out-Null
            Audit 'consola' 'admin-on' 'UAC aceptado, panel elevado lanzado' 'activado por el dueno'
            'Aviso UAC aceptado: se abre ManoSegura elevado (ADMINISTRADOR). La contrasena, si Windows la pidio, la escribiste tu en el aviso del sistema.' }
          catch {
            Audit 'consola' 'admin-on' '' 'rechazado en el aviso UAC'
            'Administrador NO activado (aviso UAC rechazado o cancelado). Sigues en modo normal.' } } }
      'off' { Set-Modos $null ''; Audit 'consola' 'admin-off' '' 'apagado'; 'Administrador apagado: vuelta a modo normal (cierra tambien la ventana elevada).' }
      default { "Administrador: $(Test-AdminActivo)  Proceso elevado: $(Test-Elevado) (apagado por defecto; lo activa el dueno con: admin on [minutos])" } } }
  { $_ -in 'focus','screenshot','click','move','drag','type','paste','key','scroll','wait','console','tree','click-name','click-eco','move-eco','monitor','open' } { Do-Action $Cmd $Rest }
  default { @"
ManoSegura $Version - uso / usage:  powershell -NoProfile -ExecutionPolicy Bypass -File ManoSegura.ps1 <comando> [--dry-run] [--token X]
  panel                               panel frontal local (estado, pausa, panico, registro)
  pause | resume                      pausa/reanuda todo el control
  monitors [--compact]                pantallas: numero, resolucion, cual es la de trabajo
  monitor <n|nombre|ventana>          la IA trabaja SOLO en ese monitor; el otro queda libre
  mano on|off|status                  mano con guante de la IA (no toca tu raton)
  version | monitors | list-windows | status | start-panic
  focus <hwnd|titulo>                 elegir ventana objetivo (nivel control)
  screenshot eco [ruta.jpg]           captura JPEG reducida, pocos tokens (JSON compacto)
  screenshot mini | zoom x y w h      miniatura de orientacion | recorte de zona
  screenshot [ruta.png]               captura completa PNG de la ventana (nivel ver)
  tree                                arbol de elementos en texto (barato, sin imagen)
  click-name "Guardar"                clic en el elemento por su nombre
  click-eco x y | move-eco x y        clic/mover con coordenadas de la captura eco
  screenshot monitor [nombre|n] [ruta.png]   solo el monitor autorizado
  screenshot hwnd <hwnd> [ruta.png]   captura otra ventana del monitor autorizado
  click x y [left|right|double|middle] | move x y | drag x1 y1 x2 y2
  type "texto"  |  paste "texto"      (rechaza campos de contrasena)
  key ctrl+l | enter | tab ...
  scroll [pasos(-abajo/+arriba)] [x y]
  console "comando"                   consola autorizada con lista blanca (nivel consola)
  console-list | check-console "cmd"  ver/probar la lista blanca
  wait [ms]
  batch <steps.json> [--compact]      un permiso para toda la lista; --compact = JSON de una linea
  token-new                           genera token local de emparejamiento
  session-end | trust-off             cierra la sesion de confianza
  check-title "titulo"                prueba las reglas de bloqueo
  total on [min] | total off | total  control total del dueno (todo el equipo, con caducidad)
  admin on [min] | admin off | admin  administrador via aviso UAC del sistema (con caducidad)
  open <aplicacion>                   abrir aplicacion (solo en control total)
  disable | enable                    Panico: Ctrl+Alt+P
Config: config.json (TargetMonitor, NivelMaximo, SoloLectura, SesionMinutos, RequerirToken,
  IndicadorVisible, OcultarZonas, ConsolaPermitidos, ConsolaCarpeta, ExtraBlockedTitles...)
"@ }
}
} catch [ManoError] { Write-Output "ERROR: $($_.Exception.Message)"; $exit = $_.Exception.Code }
  catch { Log "EXCEPCION: $($_.Exception.Message)"; Write-Output "ERROR: $($_.Exception.Message)"; $exit = 1 }
exit $exit
