<#
Arranca el emulador si no esta, espera a que termine de arrancar, instala un APK, lo lanza,
saca una captura y guarda el logcat.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\run-on-emulator.ps1 `
      -Apk <app.apk> [-ExpectLog <regex>] [-ExpectColor RRGGBB] [-WaitSeconds 5]
      [-OutDir <carpeta>] [-Avd ProDOCS_API37] [-Headless] [-CloseEmulator]

Deja en OutDir (por defecto tests\android\out\<fecha-hora>): screen.png, logcat.txt, crash.txt
y start.txt (salida de "am start -W", con TotalTime).

Sale con 1 si la app no se instala o no arranca, si el arranque no es en frio, si el proceso
muere, si hay un fallo o un ANR suyo, o si no se cumple -ExpectLog o -ExpectColor.
-ExpectColor compara el pixel central.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Apk,
    [string]$Avd = 'ProDOCS_API37',
    [string]$OutDir,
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

function Stop-Run([string]$Message) {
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

# 1. Emulador
& $adb start-server 2>$null | Out-Null
$timer = [Diagnostics.Stopwatch]::StartNew()
$serial = Find-EmulatorSerial
$process = $null
if (-not $serial) {
    Write-Output "Arrancando el emulador $Avd..."
    $arguments = @('-avd', $Avd, '-no-snapshot-save', '-no-boot-anim')
    if ($Headless) { $arguments += '-no-window' }
    $process = Start-Process -FilePath $emulator -ArgumentList $arguments -PassThru `
        -RedirectStandardOutput (Join-Path $OutDir 'emulator.out.txt') `
        -RedirectStandardError (Join-Path $OutDir 'emulator.err.txt')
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
& $adb -s $serial shell input keyevent KEYCODE_WAKEUP | Out-Null
& $adb -s $serial shell wm dismiss-keyguard | Out-Null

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
& $adb -s $serial logcat -b all -c
$start = & $adb -s $serial shell am start -W -n "$package/$activity" 2>&1
$start | Set-Content -LiteralPath (Join-Path $OutDir 'start.txt') -Encoding utf8
if (-not ($start -match 'Status: ok')) { Stop-Run "no arranca: $($start -join ' ')" }
$totalTime = $start | Select-String -Pattern 'TotalTime:\s*(\d+)' |
    ForEach-Object { $_.Matches[0].Groups[1].Value }
$launchState = $start | Select-String -Pattern 'LaunchState:\s*(\w+)' |
    ForEach-Object { $_.Matches[0].Groups[1].Value }
Start-Sleep -Seconds $WaitSeconds

# 4. Captura (via archivo: redirigir binarios en PowerShell 5.1 los corrompe) y logcat
$screen = Join-Path $OutDir 'screen.png'
$remote = '/sdcard/prodocs-screen.png'
& $adb -s $serial shell screencap -p $remote
& $adb -s $serial pull $remote $screen 2>&1 | Out-Null
if ($LASTEXITCODE -ne 0) { Stop-Run "no se ha podido sacar la captura" }
& $adb -s $serial shell rm $remote

$logFile = Join-Path $OutDir 'logcat.txt'
$log = & $adb -s $serial logcat -d -v time
$log | Set-Content -LiteralPath $logFile -Encoding utf8
$crash = & $adb -s $serial logcat -b crash -d
"$($crash -join "`r`n")" | Set-Content -LiteralPath (Join-Path $OutDir 'crash.txt') -Encoding utf8

# 5. Comprobaciones
$failures = @()
# TotalTime solo mide el arranque en frio si de verdad lo ha sido.
if ($launchState -ne 'COLD') { $failures += "el arranque no ha sido en frio (LaunchState: $launchState)" }
$appPid = "$(& $adb -s $serial shell pidof $package)".Trim()
if (-not $appPid) { $failures += "el proceso $package no esta en marcha" }
if ($crash -match [regex]::Escape($package)) { $failures += "hay un fallo de $package (crash.txt)" }
if ($log -match "ANR in $([regex]::Escape($package))") { $failures += "ANR de $package (logcat.txt)" }
if ($ExpectLog -and -not ($log -match $ExpectLog)) { $failures += "logcat no contiene '$ExpectLog'" }
if ($ExpectColor) {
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

if ($CloseEmulator) { & $adb -s $serial emu kill | Out-Null }

Write-Output "Paquete: $package"
Write-Output "TotalTime: $totalTime ms"
Write-Output "Captura: $screen"
Write-Output "Logcat: $logFile"
if ($failures) {
    foreach ($failure in $failures) { Write-Output "FALLO: $failure" }
    exit 1
}
Write-Output 'OK'
exit 0
