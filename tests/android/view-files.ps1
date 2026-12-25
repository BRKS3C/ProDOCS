<#
Prueba el visor en un emulador o en el movil, con la app ya instalada: sube archivos sinteticos
grandes y pequenos, los abre con "Abrir con", desplaza, busca y comprueba en logcat y en las
capturas que se ven. Mide lo que tarda cada cosa y la memoria.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\view-files.ps1 `
      -Serial <serie> -Search x,y [-LargeMB 50] [-OutDir <carpeta>]

-Search son las coordenadas de la caja de busqueda de un archivo abierto (en el AVD
ProDOCS_API37: 500,330).

Deja en OutDir (por defecto tests\android\out\view-files-<fecha-hora>) las capturas. El movil es
personal: no se borra su logcat, solo se captura con la app en primer plano y lo que se sube se
borra al acabar.

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [Parameter(Mandatory = $true)][string]$Search,
    [int]$LargeMB = 50,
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
$searchX, $searchY = $Search -split ',' | ForEach-Object { [int]$_.Trim() }

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\view-files-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

$utf8 = New-Object System.Text.UTF8Encoding $false
# Las letras con tilde se escriben con su codigo para que el guion siga siendo ASCII.
$o = [char]0x00F3; $n = [char]0x00F1; $i = [char]0x00ED

# Un bloque de 1 MB que se repite: un registro con una linea "ERROR" en cada bloque.
function New-LogBlock {
    $text = New-Object System.Text.StringBuilder
    $line = 0
    while ($text.Length -lt 1MB - 200) {
        $line++
        [void]$text.Append("2026-12-25 10:00:00 INFO  petici${o}n $line servida en 12 ms por el a${n}o nuevo`r`n")
        if ($line -eq 500) { [void]$text.Append("2026-12-25 10:00:01 ERROR  fall$o la petici${o}n al servidor`r`n") }
    }
    return $utf8.GetBytes($text.ToString())
}

function Write-Repeated([string]$Path, [byte[]]$Block, [int]$Times) {
    $stream = [IO.File]::Create($Path)
    try { foreach ($time in 1..$Times) { $stream.Write($Block, 0, $Block.Length) } }
    finally { $stream.Dispose() }
}

$log = Join-Path $local 'registro-grande.log'
Write-Repeated $log (New-LogBlock) $LargeMB

# Un JSON de una sola linea de 5 MB, con una marca en medio.
$json = Join-Path $local 'una-linea.json'
$item = '{"nombre":"Lucia","puesto":"Sala","turno":"07:00-15:00"},'
$half = $item * [int](2.5MB / $item.Length)
[IO.File]::WriteAllText($json, "[$half{`"marca`":`"AGUJA`"},$half{}]", $utf8)

# 1 MB de ruido con una marca, repetido.
$binary = Join-Path $local 'datos-grandes.bin'
$block = New-Object byte[] (1MB)
(New-Object Random 11).NextBytes($block)
$mark = [Text.Encoding]::ASCII.GetBytes('ProDOCS-marca')
[Array]::Copy($mark, 0, $block, 500000, $mark.Length)
Write-Repeated $binary $block $LargeMB

$utf16 = Join-Path $local 'utf16.txt'
[IO.File]::WriteAllText($utf16, "Nombre;A${n}o`r`nI${n}aki Pe${n}a;2026`r`nLuc${i}a;1999`r`n", [Text.Encoding]::Unicode)
$ansi = Join-Path $local 'windows.txt'
[IO.File]::WriteAllBytes($ansi, [Text.Encoding]::GetEncoding(1252).GetBytes("A${n}o se${n}alado $([char]0x2013) $([char]0x201C)comillas$([char]0x201D) 5 $([char]0x20AC)`r`n"))

# Cada caso: archivo, tipo, lo que se busca (o nada) y cuantas filas debe dejar la busqueda. En
# el registro, por cada MB: la coincidencia y dos lineas a cada lado, de dos filas cada una.
$cases = @(
    @{ Path = $utf16; Type = 'text/plain'; Query = $null }
    @{ Path = $ansi; Type = 'text/plain'; Query = $null }
    @{ Path = $log; Type = 'text/plain'; Query = 'error'; Found = 10 * $LargeMB }
    @{ Path = $json; Type = 'application/json'; Query = 'aguja'; Found = 5 }
    @{ Path = $binary; Type = 'application/octet-stream'; Query = 'prodocs-marca'; Found = $null }
)

$failures = @()
# Comprobaciones hechas: si no son todas, la prueba no vale aunque nada haya fallado.
$checks = 0
$expectedChecks = 2 * $cases.Count + @($cases | Where-Object { $_.Query }).Count
$savedTags = @{}
foreach ($tag in 'ProDOCS', 'RustStdoutStderr', 'DEBUG', 'libc') {
    $savedTags[$tag] = "$(& $adb -s $Serial shell getprop log.tag.$tag)".Trim()
    & $adb -s $Serial shell setprop log.tag.$tag VERBOSE
}

function Get-Since {
    "$(& $adb -s $Serial shell date +%s)".Trim() + '.000'
}

# Espera a que el registro de la app diga algo y devuelve sus lineas.
function Wait-Log([string]$Since, [string]$Expect, [int]$Seconds = 90) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 700
        $lines = @(& $adb -s $Serial logcat -d -v time -T $Since -s ProDOCS:V RustStdoutStderr:V DEBUG:F)
    } until (($lines -match $Expect) -or $timer.Elapsed.TotalSeconds -gt $Seconds)
    # La pantalla se pinta un momento despues de escribir el registro.
    Start-Sleep -Seconds 1
    return $lines
}

function Test-Front {
    $top = & $adb -s $Serial shell dumpsys activity activities
    return [bool]($top -match "ResumedActivity.*\s$([regex]::Escape($package))/")
}

function Save-Screen([string]$Name) {
    if (-not (Test-Front)) {
        $script:failures += "$Name : la app no esta en primer plano"
        return
    }
    $screen = Join-Path $OutDir "$Name.png"
    & $adb -s $Serial shell screencap -p /sdcard/prodocs-screen.png
    & $adb -s $Serial pull /sdcard/prodocs-screen.png $screen 2>&1 | Out-Null
    & $adb -s $Serial shell rm /sdcard/prodocs-screen.png
}

# La vista llega hasta abajo: el margen de las filas, con su color (claro u oscuro), sigue justo
# encima de la barra de navegacion. Si no, la app cree que el teclado sigue puesto.
function Test-FillsScreen([string]$Name) {
    $path = Join-Path $OutDir "$Name.png"
    if (-not (Test-Path -LiteralPath $path)) { return $false }
    Add-Type -AssemblyName System.Drawing
    $bitmap = New-Object System.Drawing.Bitmap $path
    try { $pixel = $bitmap.GetPixel(20, $bitmap.Height - 140) }
    finally { $bitmap.Dispose() }
    return ('{0:X2}{1:X2}{2:X2}' -f $pixel.R, $pixel.G, $pixel.B) -in 'E8EAF2', '23262F'
}

function Get-Memory {
    $info = @(& $adb -s $Serial shell dumpsys meminfo $package)
    $line = $info -match 'TOTAL PSS:' | Select-Object -First 1
    if ($line -match 'TOTAL PSS:\s+(\d+)') { return "$([int]($Matches[1] / 1024)) MB" }
    return '?'
}

$started = Get-Since
try {
    & $adb -s $Serial shell am force-stop $package
    & $adb -s $Serial shell mkdir -p $remoteDir
    foreach ($case in $cases) {
        $name = Split-Path -Leaf $case.Path
        & $adb -s $Serial push $case.Path "$remoteDir/$name" 2>&1 | Out-Null
        & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/$name'" | Out-Null
    }
    # \`" : PowerShell 5.1 se come las comillas de los argumentos si no van escapadas asi.
    $rows = & $adb -s $Serial shell "content query --uri content://media/external/file --projection _id:_data --where \`"_data LIKE '%/prodocs-pruebas/%'\`""

    $index = 0
    foreach ($case in $cases) {
        $index++
        $name = Split-Path -Leaf $case.Path
        $row = $rows | Where-Object { $_.EndsWith("/prodocs-pruebas/$name") } | Select-Object -First 1
        if (-not $row -or $row -notmatch '_id=(\d+)') { $failures += "$name : Android no lo ha indexado"; continue }
        $uri = "content://media/external/file/$($Matches[1])"
        $since = Get-Since
        # Sin "-f": sustituiria los indicadores y quitaria el permiso de lectura.
        & $adb -s $Serial shell am start -W --activity-clear-task -a android.intent.action.VIEW -d $uri -t $case.Type `
            --grant-read-uri-permission -n $activity | Out-Null
        $lines = Wait-Log $since 'vista preparada|no se puede abrir'
        $read = $lines -match 'archivo le' | Select-Object -First 1
        $ready = $lines -match 'vista preparada' | Select-Object -First 1
        if ($ready -notmatch 'preparada: (\d+) filas en (\d+) ms') { $failures += "$name : no se ha visto ($($lines -join ' | '))"; continue }
        $shownRows = $Matches[1]; $preparing = $Matches[2]
        $reading = if ($read -match 'bytes en (\d+) ms') { $Matches[1] } else { '?' }
        Start-Sleep -Seconds 1
        Write-Output "$name : $((Get-Item -LiteralPath $case.Path).Length) bytes, leer $reading ms, preparar $preparing ms, $shownRows filas, memoria $(Get-Memory)"
        Save-Screen "$index-abierto"
        $checks++
        # Tambien cuando llega con el teclado puesto por la busqueda del archivo anterior.
        if (Test-FillsScreen "$index-abierto") { $checks++ }
        else { $failures += "$name : la vista no llega hasta abajo" }

        # Desplazar con el dedo.
        foreach ($swipe in 1..4) { & $adb -s $Serial shell input swipe 500 1800 500 500 150 }
        Start-Sleep -Seconds 2
        Save-Screen "$index-desplazado"

        if ($case.Query) {
            & $adb -s $Serial shell input tap $searchX $searchY
            Start-Sleep -Seconds 1
            $since = Get-Since
            & $adb -s $Serial shell input text $case.Query
            # Cada letra es una busqueda: se espera a que la ultima termine.
            Start-Sleep -Seconds 5
            $lines = Wait-Log $since 'squeda en el archivo'
            $done = @($lines -match 'squeda en el archivo: ')
            if (-not $done) { $failures += "$name : no busca ($($lines -join ' | '))"; continue }
            $times = @($done | ForEach-Object { if ($_ -match 'filas en ([\d.]+) ms') { [double]$Matches[1] } })
            $count = if ($done[-1] -match ': (\d+) filas en') { [int]$Matches[1] } else { -1 }
            Write-Output "$name : buscar '$($case.Query)' deja $count filas; por letra, hasta $(($times | Measure-Object -Maximum).Maximum) ms; memoria $(Get-Memory)"
            Save-Screen "$index-buscado"
            if ($null -ne $case.Found -and $count -ne $case.Found) { $failures += "$name : se esperaban $($case.Found) filas y hay $count" }
            elseif ($count -lt 1) { $failures += "$name : no encuentra nada" }
            else { $checks++ }
        }
        if (-not (Test-Front)) { $failures += "$name : la app se ha ido" }
    }

    if (-not "$(& $adb -s $Serial shell pidof $package)".Trim()) { $failures += 'la app no esta en marcha' }
    # Solo desde que empieza la prueba y solo el paquete exacto. No se guarda: el movil es personal.
    $crash = & $adb -s $Serial logcat -b crash -d -T $started
    $escaped = [regex]::Escape($package)
    if ($crash -match ">>> $escaped <<<|Process: $escaped,") { $failures += 'la app se ha cerrado por un fallo' }
    $anr = & $adb -s $Serial logcat -d -T $started -s ActivityManager:E
    if ($anr -match "ANR in $escaped") { $failures += 'la app no responde (ANR)' }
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
    Remove-Item -Recurse -Force -LiteralPath $local
}

if ($checks -ne $expectedChecks) { $failures += "comprobaciones: $checks de $expectedChecks" }
Write-Output "Capturas: $OutDir"
if ($failures) {
    foreach ($failure in $failures) { Write-Output "FALLO: $failure" }
    exit 1
}
Write-Output 'OK'
exit 0
