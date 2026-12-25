<#
Prueba que la app sigue pintada y viva durante su ciclo de vida: Inicio, giro, pantalla
apagada, modo oscuro, toques, Atras y actividad recreada. Al final comprueba que no hay fallos
ni ANR y que en reposo no gasta CPU. En el emulador o, con -Device, en el movil conectado.

En el movil no se apaga la pantalla (se bloquearia y no habria forma de seguir). Cambia unos
ajustes (giro, tamano de letra, modo oscuro, pantalla encendida) y los deja como estaban.

Uso (con el APK ya compilado con tools\build-apk.ps1):
  powershell -NoProfile -ExecutionPolicy Bypass -File prototypes\hola-android\test-lifecycle.ps1
  Opcional: -Device  -Apk <ruta.apk>  -OutDir <carpeta>
#>
[CmdletBinding()]
param(
    [switch]$Device,
    [string]$Apk,
    [string]$OutDir
)

$ErrorActionPreference = 'Continue'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Drawing

$package = 'app.prodocs.proto.hola'
$packagePattern = [regex]::Escape($package)
$activity = "$package/android.app.NativeActivity"
$color = '00897B'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$adb = Join-Path $env:ANDROID_HOME 'platform-tools\adb.exe'
if (-not $Apk) { $Apk = Join-Path $PSScriptRoot 'target\apk\hola_android.apk' }
if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('target\lifecycle\' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

function Find-Serial {
    foreach ($line in (& $adb devices)) {
        if ($line -match '^(\S+)\s+device$' -and ($Matches[1] -like 'emulator-*') -ne [bool]$Device) {
            return $Matches[1]
        }
    }
    return $null
}

# En el movil no se borra el logcat: hay que saber desde cuando leerlo. Y algunos fabricantes lo
# traen silenciado: se activan las etiquetas de la app mientras dura la prueba.
$since = @()
$savedTags = @{}
if ($Device) {
    $serial = Find-Serial
    if (-not $serial) { Write-Output "ERROR: no hay ningun movil autorizado"; exit 1 }
    $since = @('-T', ("$(& $adb -s $serial shell date +%s)".Trim() + '.000'))
    foreach ($tag in 'ProDOCS', 'RustStdoutStderr', 'DEBUG', 'libc', 'ActivityManager') {
        $savedTags[$tag] = "$(& $adb -s $serial shell getprop log.tag.$tag)".Trim()
        & $adb -s $serial shell setprop log.tag.$tag VERBOSE
    }
}
function Restore-LogTags {
    foreach ($tag in @($savedTags.Keys)) {
        & $adb -s $serial shell "setprop log.tag.$tag '$($savedTags[$tag])'"
    }
}

# 1. Arranque en frio con el guion comun (deja la app abierta).
$launchArguments = @('-Apk', $Apk, '-ExpectLog', 'ProDOCS hola', '-ExpectColor', $color, '-OutDir', $OutDir)
if ($Device) { $launchArguments += '-Device' }
$launch = & powershell -NoProfile -ExecutionPolicy Bypass -File (Join-Path $root 'tests\android\run-on-emulator.ps1') @launchArguments
$launch | Write-Output
if ($LASTEXITCODE -ne 0) { Restore-LogTags; exit 1 }
if (-not $Device) { $serial = Find-Serial }

function Invoke-Shell { & $adb -s $serial shell @args }

function Get-AppPid { "$(Invoke-Shell pidof $package)".Trim() }

function Test-Foreground { [bool]((Invoke-Shell dumpsys activity activities) -match "ResumedActivity.*\s$packagePattern/") }

# Colores distintos del esperado en cinco puntos de la pantalla; vacio si esta bien pintada.
# Sin la app en primer plano no se captura: podria verse cualquier cosa del movil.
function Get-WrongPixels([string]$Name, [bool]$Landscape) {
    if (-not (Test-Foreground)) { return 'la app no esta en primer plano' }
    $file = Join-Path $OutDir "$Name.png"
    Invoke-Shell screencap -p /sdcard/prodocs-life.png
    & $adb -s $serial pull /sdcard/prodocs-life.png $file 2>&1 | Out-Null
    Invoke-Shell rm /sdcard/prodocs-life.png
    $bitmap = New-Object System.Drawing.Bitmap $file
    try {
        if (($bitmap.Width -gt $bitmap.Height) -ne $Landscape) {
            return "orientacion $($bitmap.Width)x$($bitmap.Height)"
        }
        foreach ($point in @(@(0.1, 0.2), @(0.9, 0.2), @(0.5, 0.5), @(0.1, 0.9), @(0.9, 0.9))) {
            $x = [int]($bitmap.Width * $point[0])
            $y = [int]($bitmap.Height * $point[1])
            $pixel = $bitmap.GetPixel($x, $y)
            $actual = '{0:X2}{1:X2}{2:X2}' -f $pixel.R, $pixel.G, $pixel.B
            if ($actual -ne $color) { "($x,$y)=$actual" }
        }
    }
    finally {
        $bitmap.Dispose()
    }
}

$script:failures = @()
$firstPid = Get-AppPid

# Espera (hasta 10 s, por las animaciones) a que la pantalla quede bien pintada.
function Test-Step([string]$Name, [bool]$Landscape = $false) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 700
        $wrong = @(Get-WrongPixels $Name $Landscape)
    } while ($wrong -and $timer.Elapsed.TotalSeconds -lt 10)
    $now = Get-AppPid
    if ($wrong) { $script:failures += "$Name : mal pintada: $($wrong -join ' ')" }
    if ($now -ne $firstPid) { $script:failures += "$Name : el proceso ha cambiado ($firstPid -> '$now')" }
    $state = 'OK'
    if ($wrong -or $now -ne $firstPid) { $state = 'FALLO' }
    Write-Output "$state  $Name"
}

$autoRotate = "$(Invoke-Shell settings get system accelerometer_rotation)".Trim()
$userRotation = "$(Invoke-Shell settings get system user_rotation)".Trim()
$fontScale = "$(Invoke-Shell settings get system font_scale)".Trim()
$stayOn = "$(Invoke-Shell settings get global stay_on_while_plugged_in)".Trim()
$night = "$(Invoke-Shell cmd uimode night)" -replace '.*:\s*', ''

try {
    Invoke-Shell svc power stayon true

    Invoke-Shell input keyevent KEYCODE_HOME
    Start-Sleep -Seconds 2
    Invoke-Shell am start -n $activity | Out-Null
    Test-Step 'volver-desde-inicio'

    Invoke-Shell settings put system accelerometer_rotation 0
    Invoke-Shell settings put system user_rotation 1
    Test-Step 'girada-a-horizontal' $true
    Invoke-Shell settings put system user_rotation 0
    Test-Step 'girada-a-vertical'

    if (-not $Device) {
        Invoke-Shell input keyevent KEYCODE_SLEEP
        Start-Sleep -Seconds 2
        Invoke-Shell input keyevent KEYCODE_WAKEUP
        Invoke-Shell wm dismiss-keyguard
        Test-Step 'pantalla-apagada-y-encendida'
    }

    Invoke-Shell cmd uimode night yes | Out-Null
    Test-Step 'modo-oscuro'
    Invoke-Shell cmd uimode night no | Out-Null
    Test-Step 'modo-claro'

    if (Test-Foreground) {
        foreach ($i in 1..15) { Invoke-Shell input tap 540 1200 }
        foreach ($i in 1..5) { Invoke-Shell input swipe 540 1600 540 800 100 }
        Invoke-Shell input keyevent KEYCODE_A KEYCODE_B KEYCODE_ENTER
        # Un ANR por entrada sin atender salta a los 5 s.
        Start-Sleep -Seconds 7
    }
    Test-Step 'toques-y-teclas'

    Invoke-Shell input keyevent KEYCODE_BACK
    Start-Sleep -Seconds 2
    Invoke-Shell am start -n $activity | Out-Null
    Test-Step 'atras-y-reabrir'

    # fontScale no esta en configChanges: Android destruye la actividad y la crea de nuevo en el
    # mismo proceso, asi que android_main se ejecuta otra vez.
    Invoke-Shell settings put system font_scale 1.3
    Test-Step 'actividad-recreada'
    $starts = @(& $adb -s $serial logcat -d @since -s ProDOCS | Select-String -SimpleMatch 'ProDOCS hola').Count
    if ($starts -lt 2) { $script:failures += "la actividad no se ha recreado (android_main: $starts)" }

    Start-Sleep -Seconds 5
    $before = "$(Invoke-Shell cat /proc/$firstPid/stat)" -split ' '
    Start-Sleep -Seconds 10
    $after = "$(Invoke-Shell cat /proc/$firstPid/stat)" -split ' '
    # Campos 14 y 15: ticks de CPU en modo usuario y sistema (100 por segundo).
    $ticks = ([long]$after[13] + [long]$after[14]) - ([long]$before[13] + [long]$before[14])
    Write-Output "CPU en reposo: $ticks ticks en 10 s"
    if ($ticks -gt 10) { $script:failures += "gasta CPU en reposo: $ticks ticks en 10 s" }
}
finally {
    Invoke-Shell settings put system user_rotation $userRotation
    Invoke-Shell settings put system accelerometer_rotation $autoRotate
    if ($fontScale -eq 'null') { Invoke-Shell settings delete system font_scale | Out-Null }
    else { Invoke-Shell settings put system font_scale $fontScale }
    if ($stayOn -eq 'null') { Invoke-Shell settings delete global stay_on_while_plugged_in | Out-Null }
    else { Invoke-Shell settings put global stay_on_while_plugged_in $stayOn }
    Invoke-Shell cmd uimode night $night | Out-Null
}

$log = & $adb -s $serial logcat -d -v time @since
$crash = & $adb -s $serial logcat -b crash -d @since
Restore-LogTags
if ($Device) {
    $wanted = "$packagePattern|\(\s*$firstPid\):"
    $log = @($log -match $wanted)
    if (-not ($crash -match $packagePattern)) { $crash = @() }
}
$log | Set-Content -LiteralPath (Join-Path $OutDir 'logcat-final.txt') -Encoding utf8
if ($crash -match $packagePattern) { $script:failures += 'hay un fallo en el buffer crash' }
if ($log -match "ANR in $packagePattern") { $script:failures += 'hay un ANR' }
if ($log -match ' E/ProDOCS') { $script:failures += 'la app ha escrito errores en logcat' }

Write-Output "Salida: $OutDir"
if ($script:failures) {
    foreach ($failure in $script:failures) { Write-Output "FALLO: $failure" }
    exit 1
}
Write-Output 'CICLO DE VIDA OK'
exit 0
