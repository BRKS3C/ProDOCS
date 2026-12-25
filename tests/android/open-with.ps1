<#
Prueba "Abrir con" en un emulador o en el movil, con la app ya instalada: sube archivos
sinteticos, pide a Android que los abra con ProDOCS y comprueba en logcat que llegan enteros.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\open-with.ps1 `
      -Serial <serie> [-LargeMB 100] [-OutDir <carpeta>]

Deja en OutDir (por defecto tests\android\out\open-with-<fecha-hora>) una captura por archivo:
en ellas hay que mirar el contenido (el tamano lo comprueba el guion en logcat). El movil es
personal: no se borra su logcat, solo se captura con la app en primer plano, en el movil se
guarda solo la franja central (una notificacion puede aparecer encima de la app, y por eso el
nombre del archivo, que va arriba, no sale) y lo que se sube se borra al acabar.

Sale con 1 si no se prueban todos los archivos, si alguno no llega con su tamano, si la app
falla o si queda mas de una actividad suya.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [int]$LargeMB = 100,
    [string]$OutDir
)

$ErrorActionPreference = 'Continue'
# adb escribe y lee UTF-8; sin esto PowerShell 5.1 estropea las tildes.
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$sdk = $env:ANDROID_HOME
if (-not $sdk) { $sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk' }
$adb = Join-Path $sdk 'platform-tools\adb.exe'
$package = 'app.prodocs'
$activity = "$package/.MainActivity"
$remoteDir = '/storage/emulated/0/Download/prodocs-pruebas'

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\open-with-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

# Nombres con tildes, espacios y sin extension. La enie y las tildes se escriben con su codigo
# para que el guion siga siendo ASCII.
$accented = "A$([char]0x00F1)o se$([char]0x00F1)alado (v2).csv"
$cases = @(
    @{ Name = 'prodocs-prueba.txt'; Type = 'text/plain'; Bytes = [byte[]](1..34) }
    @{ Name = $accented; Type = 'text/csv'; Bytes = [byte[]](0xEF, 0xBB, 0xBF, 97, 13, 10) }
    @{ Name = 'prodocs-sin-extension'; Type = 'application/octet-stream'; Bytes = [byte[]](0..255) }
    @{ Name = 'prodocs-vacio.txt'; Type = 'text/plain'; Bytes = [byte[]]@() }
    @{ Name = 'prodocs-grande.bin'; Type = 'application/octet-stream'; Bytes = $null }
)

$failures = @()
# Archivos comprobados: si no son todos, la prueba no vale aunque nada haya fallado.
$checked = 0
$savedTags = @{}
foreach ($tag in 'ProDOCS', 'RustStdoutStderr', 'DEBUG', 'libc') {
    $savedTags[$tag] = "$(& $adb -s $Serial shell getprop log.tag.$tag)".Trim()
    & $adb -s $Serial shell setprop log.tag.$tag VERBOSE
}

function Get-Since {
    "$(& $adb -s $Serial shell date +%s)".Trim() + '.000'
}

# Abre una direccion con la app y devuelve las lineas de su registro desde ese momento.
function Open-Uri([string]$Uri, [string]$Type, [string]$Expect, [switch]$NoGrant) {
    $since = Get-Since
    # Sin "-f": sustituiria los indicadores y quitaria el permiso de lectura.
    $grant = @(if (-not $NoGrant) { '--grant-read-uri-permission' })
    $start = & $adb -s $Serial shell am start -W -a android.intent.action.VIEW -d $Uri -t $Type `
        @grant -n $activity 2>&1
    if (-not ($start -match 'Status: ok')) { return @("no arranca: $($start -join ' ')") }
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Seconds 1
        $log = @(& $adb -s $Serial logcat -d -v time -T $since -s ProDOCS:V RustStdoutStderr:V DEBUG:F)
    } until (($log -match $Expect) -or $timer.Elapsed.TotalSeconds -gt 60)
    # La pantalla se pinta un momento despues de escribir el registro.
    Start-Sleep -Seconds 1
    return $log
}

function Save-Screen([string]$Name) {
    $top = & $adb -s $Serial shell dumpsys activity activities
    if (-not ($top -match "ResumedActivity.*\s$([regex]::Escape($package))/")) {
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
    $band = New-Object System.Drawing.Rectangle 0, $top, $whole.Width, ([int]($whole.Height * 0.25))
    $part = $whole.Clone($band, $whole.PixelFormat)
    $whole.Dispose()
    $part.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    $part.Dispose()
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
                (New-Object Random 5).NextBytes($block)
                foreach ($i in 1..$LargeMB) { $stream.Write($block, 0, $block.Length) }
            }
            finally { $stream.Dispose() }
        }
        else { [IO.File]::WriteAllBytes($path, $case.Bytes) }
        $case.Size = (Get-Item -LiteralPath $path).Length
        & $adb -s $Serial push $path "$remoteDir/$($case.Name)" 2>&1 | Out-Null
        & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/$($case.Name)'" | Out-Null
    }

    # \`" : PowerShell 5.1 se come las comillas de los argumentos si no van escapadas asi.
    $rows = & $adb -s $Serial shell "content query --uri content://media/external/file --projection _id:_data --where \`"_data LIKE '%/prodocs-pruebas/%'\`""
    $index = 0
    foreach ($case in $cases) {
        $index++
        $row = $rows | Where-Object { $_.EndsWith("/prodocs-pruebas/$($case.Name)") } | Select-Object -First 1
        if (-not $row -or $row -notmatch '_id=(\d+)') { $failures += "$($case.Name): Android no lo ha indexado"; continue }
        $uri = "content://media/external/file/$($Matches[1])"
        $log = Open-Uri $uri $case.Type 'archivo le|no se puede abrir'
        $line = $log -match 'archivo le' | Select-Object -First 1
        if ($line -match ':\s(\d+) bytes en (\d+) ms') {
            Write-Output "$($case.Name): $($Matches[1]) bytes en $($Matches[2]) ms"
            if ([long]$Matches[1] -ne $case.Size) { $failures += "$($case.Name): se esperaban $($case.Size) bytes" }
            else { $checked++ }
        }
        else { $failures += "$($case.Name): no ha llegado ($($log -join ' | '))" }
        Save-Screen "$index-abierto"
    }

    # Cada archivo llega en una actividad nueva: solo puede quedar una.
    $records = @(& $adb -s $Serial shell dumpsys activity activities |
            Select-String -Pattern "^\s*\* Hist .*$([regex]::Escape($package))/")
    Write-Output "Actividades vivas: $($records.Count)"
    if ($records.Count -ne 1) { $failures += "quedan $($records.Count) actividades" }

    # Un archivo que no existe: la app lo dice y no se cierra. Android no deja conceder permiso
    # sobre lo que no existe.
    $log = Open-Uri 'content://media/external/file/999999999' 'text/plain' 'archivo le|no se puede abrir' -NoGrant
    if (-not ($log -match 'no se puede abrir el archivo')) { $failures += "no avisa de un archivo que no existe: $($log -join ' | ')" }
    else { Write-Output (($log -match 'no se puede abrir' | Select-Object -First 1) -replace '^.*?: ', '') }
    Save-Screen 'no-existe'

    if (-not "$(& $adb -s $Serial shell pidof $package)".Trim()) { $failures += 'la app no esta en marcha' }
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

if ($checked -ne $cases.Count) { $failures += "comprobados $checked de $($cases.Count) archivos" }
Write-Output "Capturas: $OutDir"
if ($failures) {
    foreach ($failure in $failures) { Write-Output "FALLO: $failure" }
    exit 1
}
Write-Output 'OK'
exit 0
