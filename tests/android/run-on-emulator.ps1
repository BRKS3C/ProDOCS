<#
Arranca el emulador si no esta, espera a que termine de arrancar, instala un APK, lo lanza,
saca una captura y guarda el logcat. Con -Device hace lo mismo en el movil conectado por adb.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\run-on-emulator.ps1 `
      -Apk <app.apk> [-Device] [-ExpectLog <regex>] [-ExpectColor RRGGBB] [-WaitSeconds 5]
      [-OutDir <carpeta>] [-Avd ProDOCS_API37] [-Headless] [-CloseEmulator]

Deja en OutDir (por defecto tests\android\out\<fecha-hora>): screen.png, logcat.txt, crash.txt
y start.txt (salida de "am start -W", con TotalTime).

El movil es personal: no se borra su logcat, solo se guardan las lineas de la app desde que se
lanza, y solo se captura la pantalla si la app esta en primer plano. Tiene que estar
desbloqueado.

Sale con 1 si la app no se instala o no arranca, si el arranque no es en frio, si el proceso
muere, si hay un fallo o un ANR suyo, o si no se cumple -ExpectLog o -ExpectColor.
-ExpectColor compara el pixel central.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Apk,
    [switch]$Device,
    [string]$Avd = 'ProDOCS_API37',
    [string]$OutDir,
    [string]$LogTag = 'ProDOCS',
    [string]$ExpectLog,
    [ValidatePattern('^[0-9A-Fa-f]{6}$')][string]$ExpectColor,
    [int]$WaitSeconds = 5,
    [int]$BootTimeoutSeconds = 420,
    [switch]$Headless,
    [switch]$CloseEmulator
)

# 'Continue': con 'Stop', el stderr de un programa nativo redirigido se vuelve fatal en 5.1.
$ErrorActionPreference = 'Continue'
# adb escribe UTF-8; sin esto PowerShell 5.1 estropea las tildes del logcat.
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$sdk = $env:ANDROID_HOME
if (-not $sdk) { $sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk' }
$adb = Join-Path $sdk 'platform-tools\adb.exe'
$emulator = Join-Path $sdk 'emulator\emulator.exe'
$buildTools = Get-ChildItem -LiteralPath (Join-Path $sdk 'build-tools') -Directory |
    Sort-Object { [version]($_.Name -replace '-.*$', '') } | Select-Object -Last 1
$aapt2 = Join-Path $buildTools.FullName 'aapt2.exe'

# Algunos fabricantes (nubia, por ejemplo) traen el log del movil silenciado (log.tag=S). Se
# activan solo las etiquetas necesarias y al acabar se dejan como estaban.
$script:savedTags = @{}
function Enable-LogTags {
    foreach ($tag in $LogTag, 'RustStdoutStderr', 'DEBUG', 'libc', 'ActivityManager') {
        $script:savedTags[$tag] = "$(& $adb -s $serial shell getprop log.tag.$tag)".Trim()
        & $adb -s $serial shell setprop log.tag.$tag VERBOSE
    }
}
function Restore-LogTags {
    foreach ($tag in @($script:savedTags.Keys)) {
        & $adb -s $serial shell "setprop log.tag.$tag '$($script:savedTags[$tag])'"
    }
    $script:savedTags = @{}
}

function Stop-Run([string]$Message) {
    Restore-LogTags
    Write-Output "ERROR: $Message"
    exit 1
}

# Numero de serie del emulador en marcha con ese AVD, o $null.
function Find-EmulatorSerial {
    foreach ($line in (& $adb devices)) {
        # En cualquier estado: uno que aun esta "offline" ya esta en marcha y no se abre otro.
        if ($line -match '^(emulator-\d+)\s') {
            $serial = $Matches[1]
            $name = & $adb -s $serial emu avd name 2>$null | Select-Object -First 1
            if ("$name".Trim() -eq $Avd) { return $serial }
        }
    }
    return $null
}

# Numero de serie del primer movil autorizado, o $null.
function Find-DeviceSerial {
    foreach ($line in (& $adb devices)) {
        if ($line -match '^(\S+)\s+device$' -and $Matches[1] -notlike 'emulator-*') { return $Matches[1] }
    }
    return $null
}

if (-not (Test-Path -LiteralPath $Apk)) { Stop-Run "no existe el APK: $Apk" }
$Apk = (Resolve-Path -LiteralPath $Apk).Path
if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path

$badging = & $aapt2 dump badging $Apk
$package = $badging | Select-String -Pattern "^package: name='([^']+)'" |
    ForEach-Object { $_.Matches[0].Groups[1].Value }
$activity = $badging | Select-String -Pattern "^launchable-activity: name='([^']+)'" |
    ForEach-Object { $_.Matches[0].Groups[1].Value } | Select-Object -First 1
if (-not $package -or -not $activity) { Stop-Run "no se lee el paquete o la actividad de $Apk" }
$packagePattern = [regex]::Escape($package)

# 1. Emulador o movil
& $adb start-server 2>$null | Out-Null
if ($Device) {
    $serial = Find-DeviceSerial
    if (-not $serial) { Stop-Run "no hay ningun movil autorizado (ver 'adb devices')" }
    Write-Output "Movil: $(& $adb -s $serial shell getprop ro.product.model)"
    Enable-LogTags
}
else {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $serial = Find-EmulatorSerial
    $process = $null
    if (-not $serial) {
        Write-Output "Arrancando el emulador $Avd..."
        $arguments = @('-avd', $Avd, '-no-snapshot-save', '-no-boot-anim')
        if ($Headless) { $arguments += '-no-window' }
        # Sin -RedirectStandard*: con ellos el emulador hereda las tuberias del guion y, mientras
        # siga abierto, quien lo llamo cree que el guion no ha terminado. La salida se redirige
        # dentro de cmd, que asi arranca sin heredar nada.
        $out = Join-Path $OutDir 'emulator.out.txt'
        $errorLog = Join-Path $OutDir 'emulator.err.txt'
        $line = "`"`"$emulator`" $($arguments -join ' ') > `"$out`" 2> `"$errorLog`"`""
        $process = Start-Process -FilePath $env:ComSpec -ArgumentList '/s', '/c', $line `
            -WindowStyle Hidden -PassThru
    }
    while ($true) {
        if (-not $serial) { $serial = Find-EmulatorSerial }
        if ($serial -and "$(& $adb -s $serial shell getprop sys.boot_completed 2>$null)".Trim() -eq '1') {
            break
        }
        if ($process -and $process.HasExited) { Stop-Run "el emulador se ha cerrado; ver emulator.err.txt" }
        if ($timer.Elapsed.TotalSeconds -gt $BootTimeoutSeconds) { Stop-Run "el emulador no termina de arrancar" }
        Start-Sleep -Seconds 2
    }
    Write-Output "Emulador $serial listo en $([int]$timer.Elapsed.TotalSeconds) s"
}
& $adb -s $serial shell input keyevent KEYCODE_WAKEUP | Out-Null
& $adb -s $serial shell wm dismiss-keyguard | Out-Null
if ($Device) {
    Start-Sleep -Seconds 1
    if ((& $adb -s $serial shell dumpsys window) -match 'isKeyguardShowing=true') {
        Stop-Run "el movil esta bloqueado: desbloquealo y repite"
    }
}

# 2. Instalar. Antes se cierra la app y se va a Inicio: si se instala encima con la app en primer
# plano, el siguiente "am start" suele encontrarla ya abierta y el arranque no es en frio.
& $adb -s $serial shell input keyevent KEYCODE_HOME | Out-Null
& $adb -s $serial shell am force-stop $package | Out-Null
$install = & $adb -s $serial install -r $Apk 2>&1
if ($LASTEXITCODE -ne 0 -or -not ($install -match 'Success')) {
    Stop-Run "no se ha instalado: $($install -join ' ')"
}

# 3. Lanzar en frio
& $adb -s $serial shell am force-stop $package | Out-Null
$since = @()
if ($Device) {
    # Sin borrar el logcat del movil: se lee desde ahora.
    $since = @('-T', ("$(& $adb -s $serial shell date +%s)".Trim() + '.000'))
}
else {
    & $adb -s $serial logcat -b all -c
}
$start = & $adb -s $serial shell am start -W -n "$package/$activity" 2>&1
$start | Set-Content -LiteralPath (Join-Path $OutDir 'start.txt') -Encoding utf8
if (-not ($start -match 'Status: ok')) { Stop-Run "no arranca: $($start -join ' ')" }
$totalTime = $start | Select-String -Pattern 'TotalTime:\s*(\d+)' |
    ForEach-Object { $_.Matches[0].Groups[1].Value }
$launchState = $start | Select-String -Pattern 'LaunchState:\s*(\w+)' |
    ForEach-Object { $_.Matches[0].Groups[1].Value }
Start-Sleep -Seconds $WaitSeconds

# 4. Captura (via archivo: redirigir binarios en PowerShell 5.1 los corrompe) y logcat
$failures = @()
$screen = Join-Path $OutDir 'screen.png'
$capture = $true
if ($Device) {
    $top = & $adb -s $serial shell dumpsys activity activities
    if (-not ($top -match "ResumedActivity.*\s$packagePattern/")) {
        $capture = $false
        $failures += "la app no esta en primer plano; no se captura la pantalla del movil"
    }
}
if ($capture) {
    $remote = '/sdcard/prodocs-screen.png'
    & $adb -s $serial shell screencap -p $remote
    & $adb -s $serial pull $remote $screen 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { Stop-Run "no se ha podido sacar la captura" }
    & $adb -s $serial shell rm $remote
}

$appPid = "$(& $adb -s $serial shell pidof $package)".Trim()
$log = & $adb -s $serial logcat -d -v time @since
$crash = & $adb -s $serial logcat -b crash -d @since
Restore-LogTags
if ($Device) {
    # Solo las lineas de la app: las que la nombran o son de alguno de sus procesos.
    $pids = @($appPid) + @($log | Select-String -Pattern "Start proc (\d+):$packagePattern/" |
            ForEach-Object { $_.Matches[0].Groups[1].Value }) | Where-Object { $_ }
    $wanted = $packagePattern
    foreach ($id in $pids) { $wanted += "|\(\s*$id\):" }
    $log = @($log -match $wanted)
    if (-not ($crash -match $packagePattern)) { $crash = @() }
}
$logFile = Join-Path $OutDir 'logcat.txt'
$log | Set-Content -LiteralPath $logFile -Encoding utf8
"$($crash -join "`r`n")" | Set-Content -LiteralPath (Join-Path $OutDir 'crash.txt') -Encoding utf8

# 5. Comprobaciones
# TotalTime solo mide el arranque en frio si de verdad lo ha sido.
if ($launchState -ne 'COLD') { $failures += "el arranque no ha sido en frio (LaunchState: $launchState)" }
if (-not $appPid) { $failures += "el proceso $package no esta en marcha" }
if ($crash -match $packagePattern) { $failures += "hay un fallo de $package (crash.txt)" }
if ($log -match "ANR in $packagePattern") { $failures += "ANR de $package (logcat.txt)" }
if ($ExpectLog -and -not ($log -match $ExpectLog)) { $failures += "logcat no contiene '$ExpectLog'" }
if ($ExpectColor -and $capture) {
    Add-Type -AssemblyName System.Drawing
    $bitmap = New-Object System.Drawing.Bitmap $screen
    try {
        $pixel = $bitmap.GetPixel([int]($bitmap.Width / 2), [int]($bitmap.Height / 2))
    }
    finally {
        $bitmap.Dispose()
    }
    $actual = '{0:X2}{1:X2}{2:X2}' -f $pixel.R, $pixel.G, $pixel.B
    if ($actual -ne $ExpectColor.ToUpperInvariant()) {
        $failures += "color central $actual, se esperaba $($ExpectColor.ToUpperInvariant())"
    }
}

if ($CloseEmulator -and -not $Device) { & $adb -s $serial emu kill | Out-Null }

Write-Output "Paquete: $package"
Write-Output "TotalTime: $totalTime ms"
if ($capture) { Write-Output "Captura: $screen" }
Write-Output "Logcat: $logFile"
if ($failures) {
    foreach ($failure in $failures) { Write-Output "FALLO: $failure" }
    exit 1
}
Write-Output 'OK'
exit 0
