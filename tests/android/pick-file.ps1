<#
Prueba el selector de archivos en un emulador o en el movil, con la app ya instalada: sube
archivos sinteticos, pulsa "Abrir archivo", los elige en el selector de Android y comprueba en
logcat que llegan enteros. Tambien cancela el selector, sale a Inicio y vuelve, y mata el
proceso de la app con el selector abierto.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\pick-file.ps1 `
      -Serial <serie> -Button x,y [-LargeMB 100] [-OutDir <carpeta>]

-Button son las coordenadas del boton "Abrir archivo" (en el AVD ProDOCS_API37: 540,1610).

Deja en OutDir (por defecto tests\android\out\pick-file-<fecha-hora>) capturas de la app: en
ellas hay que mirar el contenido (el tamano lo comprueba el guion en logcat). El movil es
personal: no se borra su logcat, del selector solo se lee donde estan los archivos de la prueba
(no se guarda ni se captura), y solo se captura con la app en primer plano, quedandose en el
movil con la franja central (sin el nombre del archivo, que va arriba).

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [Parameter(Mandatory = $true)][string]$Button,
    [int]$LargeMB = 100,
    [string]$OutDir
)

$ErrorActionPreference = 'Continue'
# adb escribe y lee UTF-8; sin esto PowerShell 5.1 estropea las tildes.
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$sdk = $env:ANDROID_HOME
if (-not $sdk) { $sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk' }
$adb = Join-Path $sdk 'platform-tools\adb.exe'
. (Join-Path $PSScriptRoot 'input.ps1')
$package = 'app.prodocs'
$activity = "$package/.MainActivity"
$appPattern = [regex]::Escape($package) + '/'
$pickerPattern = 'documentsui'
$remoteDir = '/storage/emulated/0/Download/prodocs-pruebas'
$x, $y = $Button -split ',' | ForEach-Object { [int]$_.Trim() }

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\pick-file-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

# La enie se escribe con su codigo para que el guion siga siendo ASCII.
$cases = @(
    @{ Name = "Elegido del a$([char]0x00F1)o.csv"; Bytes = [byte[]](0xEF, 0xBB, 0xBF, 97, 13, 10) }
    @{ Name = 'prodocs-vacio-elegido.txt'; Bytes = [byte[]]@() }
    @{ Name = 'prodocs-grande-elegido.bin'; Bytes = $null }
    @{ Name = 'prodocs-elegido.txt'; Bytes = [byte[]](1..200) }
)

$failures = @()
# Comprobaciones hechas: si no son todas, la prueba no vale aunque nada haya fallado.
$checks = 0
$expectedChecks = $cases.Count + 4
$savedTags = @{}
foreach ($tag in 'ProDOCS', 'RustStdoutStderr', 'DEBUG', 'libc') {
    $savedTags[$tag] = "$(& $adb -s $Serial shell getprop log.tag.$tag)".Trim()
    & $adb -s $Serial shell setprop log.tag.$tag VERBOSE
}

function Get-Since {
    "$(& $adb -s $Serial shell date +%s)".Trim() + '.000'
}

function Get-Log([string]$Since) {
    @(& $adb -s $Serial logcat -d -v time -T $Since -s ProDOCS:V RustStdoutStderr:V DEBUG:F)
}

function Get-AppPid {
    "$(& $adb -s $Serial shell pidof $package)".Trim()
}

function Get-Resumed {
    "$(@(& $adb -s $Serial shell dumpsys activity activities) -match 'ResumedActivity' | Select-Object -First 1)"
}

function Wait-Resumed([string]$Pattern) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while ($timer.Elapsed.TotalSeconds -lt 30) {
        if ((Get-Resumed) -match $Pattern) { Start-Sleep -Seconds 1; return $true }
        Start-Sleep -Milliseconds 500
    }
    return $false
}

function Send-Back {
    Send-Input keyevent KEYCODE_BACK
    Start-Sleep -Seconds 2
}

function Open-Picker {
    Send-Input tap $x $y
    return (Wait-Resumed $pickerPattern)
}

# Toca en el selector lo primero que se llame asi (texto o descripcion). Del selector solo se usa
# la posicion: lo que hay en el no se guarda ni se escribe.
function Tap-InPicker([string[]]$Names, [int]$Attempts = 2) {
    foreach ($attempt in 1..$Attempts) {
        & $adb -s $Serial shell uiautomator dump /sdcard/prodocs-ui.xml | Out-Null
        $text = @(& $adb -s $Serial shell cat /sdcard/prodocs-ui.xml) -join "`n"
        & $adb -s $Serial shell rm -f /sdcard/prodocs-ui.xml
        foreach ($name in $Names) {
            try { $node = ([xml]$text).SelectSingleNode("//node[@text='$name' or @content-desc='$name']") }
            catch { $node = $null }
            if ($node -and $node.bounds -match '\[(\d+),(\d+)\]\[(\d+),(\d+)\]') {
                $cx = [int](([int]$Matches[1] + [int]$Matches[3]) / 2)
                $cy = [int](([int]$Matches[2] + [int]$Matches[4]) / 2)
                Send-Input tap $cx $cy
                Start-Sleep -Seconds 1
                return $true
            }
        }
        Start-Sleep -Seconds 1
    }
    return $false
}

# Elige el archivo. Lo que no sale en "Recientes" (Android no pone ahi lo que no reconoce) se
# busca en la carpeta de descargas.
function Select-InPicker([string]$Name) {
    if (Tap-InPicker $Name) { return $true }
    $roots = @('Show roots', "Mostrar ra$([char]0x00ED)ces")
    if (-not (Tap-InPicker $roots)) { return $false }
    if (-not (Tap-InPicker @('Downloads', 'Descargas'))) { return $false }
    # Puede que la carpeta ya este abierta.
    if (Tap-InPicker $Name 1) { return $true }
    if (-not (Tap-InPicker 'prodocs-pruebas')) { return $false }
    return (Tap-InPicker $Name 3)
}

# Atras hasta salir del selector: dentro de una carpeta, cada pulsacion sube un nivel.
function Close-Picker {
    foreach ($press in 1..6) {
        if ((Get-Resumed) -notmatch $pickerPattern) { return }
        Send-Back
    }
}

# Espera a que la app diga que ha leido (o no) el archivo y comprueba su tamano.
function Test-Read([string]$Since, $Case) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Seconds 1
        $log = Get-Log $Since
    } until (($log -match 'archivo le|no se puede abrir') -or $timer.Elapsed.TotalSeconds -gt 60)
    Start-Sleep -Seconds 1
    $line = $log -match 'archivo le' | Select-Object -First 1
    if ($line -notmatch ':\s(\d+) bytes en (\d+) ms') {
        $script:failures += "$($Case.Name): no ha llegado ($($log -join ' | '))"
        return $false
    }
    Write-Host "$($Case.Name): $($Matches[1]) bytes en $($Matches[2]) ms"
    if ([long]$Matches[1] -ne $Case.Size) {
        $script:failures += "$($Case.Name): se esperaban $($Case.Size) bytes"
        return $false
    }
    return $true
}

function Save-Screen([string]$Name) {
    if ((Get-Resumed) -notmatch $appPattern) {
        $script:failures += "$Name : la app no esta en primer plano"
        return
    }
    $screen = Join-Path $OutDir "$Name.png"
    & $adb -s $Serial shell screencap -p /sdcard/prodocs-screen.png
    & $adb -s $Serial pull /sdcard/prodocs-screen.png $screen 2>&1 | Out-Null
    & $adb -s $Serial shell rm /sdcard/prodocs-screen.png
    if ($Serial -notlike 'emulator-*') { Limit-ToCenter $screen }
}

# Deja de la captura la franja del centro, con el contenido del archivo y sin lo de arriba.
function Limit-ToCenter([string]$Path) {
    Add-Type -AssemblyName System.Drawing
    $whole = New-Object System.Drawing.Bitmap $Path
    $top = [int]($whole.Height * 0.4)
    $band = New-Object System.Drawing.Rectangle 0, $top, $whole.Width, ([int]($whole.Height * 0.35))
    $part = $whole.Clone($band, $whole.PixelFormat)
    $whole.Dispose()
    $part.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $part.Dispose()
}

# Abre el selector, elige el archivo y comprueba que llega: $true si llega entero, $false si llega
# mal y $null si no se ha podido elegir.
function Test-Pick($Case) {
    if (-not (Open-Picker)) { $script:failures += "$($Case.Name): no se abre el selector"; return $null }
    $since = Get-Since
    if (-not (Select-InPicker $Case.Name)) {
        $script:failures += "$($Case.Name): no aparece en el selector"
        Close-Picker
        return $null
    }
    return (Test-Read $since $Case)
}

$started = Get-Since
try {
    & $adb -s $Serial shell am force-stop $package
    & $adb -s $Serial shell mkdir -p $remoteDir
    foreach ($case in $cases) {
        $path = Join-Path $local $case.Name
        if ($null -eq $case.Bytes) {
            $stream = [IO.File]::Create($path)
            try {
                $block = New-Object byte[] (1MB)
                (New-Object Random 7).NextBytes($block)
                foreach ($i in 1..$LargeMB) { $stream.Write($block, 0, $block.Length) }
            }
            finally { $stream.Dispose() }
        }
        else { [IO.File]::WriteAllBytes($path, $case.Bytes) }
        $case.Size = (Get-Item -LiteralPath $path).Length
        & $adb -s $Serial push $path "$remoteDir/$($case.Name)" 2>&1 | Out-Null
        & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/$($case.Name)'" | Out-Null
    }

    # Con la tarea limpia: un selector que hubiera quedado abierto seguiria encima de la app.
    & $adb -s $Serial shell am start -W --activity-clear-task -n $activity | Out-Null
    if (-not (Wait-Resumed $appPattern)) { throw 'la app no arranca' }

    # 1. Cada archivo llega, y Atras vuelve al inicio sin cerrar la app.
    $index = 0
    foreach ($case in $cases) {
        $index++
        $ok = Test-Pick $case
        if ($null -eq $ok) { continue }
        Save-Screen "$index-elegido"
        Send-Back
        if ((Get-Resumed) -notmatch $appPattern) { $failures += "$($case.Name): Atras ha cerrado la app"; break }
        if ($ok) { $checks++ }
    }

    # 2. Cancelar el selector no abre nada.
    $since = Get-Since
    if (Open-Picker) {
        Close-Picker
        if (-not (Wait-Resumed $appPattern)) { $failures += 'al cancelar no se vuelve a la app' }
        elseif ((Get-Log $since) -match 'archivo le|no se puede abrir') { $failures += 'al cancelar se ha abierto algo' }
        else { $checks++; Write-Output 'Cancelar: no se abre nada' }
        Save-Screen 'cancelado'
    }
    else { $failures += 'cancelar: no se abre el selector' }

    # 3. Salir a Inicio y volver no lee el archivo otra vez.
    $last = $cases[$cases.Count - 1]
    if ((Test-Pick $last) -eq $true) {
        $since = Get-Since
        Send-Input keyevent KEYCODE_HOME
        Start-Sleep -Seconds 2
        & $adb -s $Serial shell am start -W -n $activity | Out-Null
        if (-not (Wait-Resumed $appPattern)) { $failures += 'no se vuelve a la app' }
        elseif ((Get-Log $since) -match 'archivo le') { $failures += 'al volver se ha leido otra vez' }
        else { $checks++; Write-Output 'Inicio y volver: no se relee' }
        Save-Screen 'de-vuelta'
        Send-Back
    }

    # 4. Android mata el proceso con el selector abierto: el archivo llega igual.
    if (Open-Picker) {
        $before = Get-AppPid
        & $adb -s $Serial shell am kill $package
        Start-Sleep -Seconds 2
        if (Get-AppPid) { $failures += 'no se ha podido matar el proceso' }
        $since = Get-Since
        if (-not (Select-InPicker $last.Name)) { $failures += 'tras matar el proceso, el archivo no aparece' }
        elseif (Test-Read $since $last) {
            $after = Get-AppPid
            if (-not $after -or $after -eq $before) { $failures += "el proceso no es nuevo ($before, $after)" }
            else { $checks++; Write-Output 'Proceso cerrado con el selector abierto: llega igual' }
            Save-Screen 'proceso-nuevo'
            # 5. En el proceso recien arrancado, Atras tambien vuelve al inicio y despues sale.
            Send-Back
            $stayed = (Get-Resumed) -match $appPattern
            Save-Screen 'proceso-nuevo-inicio'
            Send-Back
            $left = (Get-Resumed) -notmatch $appPattern
            if (-not $stayed) { $failures += 'proceso nuevo: Atras cierra la app en vez de volver al inicio' }
            elseif (-not $left) { $failures += 'proceso nuevo: en el inicio, Atras no sale de la app' }
            else { $checks++; Write-Output 'Atras: del archivo al inicio y del inicio fuera' }
        }
    }
    else { $failures += 'no se abre el selector antes de matar el proceso' }

    # Solo desde que empieza la prueba y solo el paquete exacto. No se guarda: el movil es personal.
    $crash = & $adb -s $Serial logcat -b crash -d -T $started
    $name = [regex]::Escape($package)
    if ($crash -match ">>> $name <<<|Process: $name,") { $failures += 'la app se ha cerrado por un fallo' }
}
catch {
    $failures += "error del guion: $_"
}
finally {
    # Al borrar los archivos, Android quita tambien sus entradas de MediaStore.
    & $adb -s $Serial shell rm -rf $remoteDir
    foreach ($tag in @($savedTags.Keys)) {
        & $adb -s $Serial shell "setprop log.tag.$tag '$($savedTags[$tag])'"
    }
}

if ($checks -ne $expectedChecks) { $failures += "comprobaciones: $checks de $expectedChecks" }
Write-Output "Capturas: $OutDir"
if ($failures) {
    foreach ($failure in $failures) { Write-Output "FALLO: $failure" }
    exit 1
}
Write-Output 'OK'
exit 0
