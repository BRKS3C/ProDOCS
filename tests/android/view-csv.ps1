<#
Prueba la vista de CSV y TSV como tabla en un emulador o en el movil, con la app ya instalada:
abre con "Abrir con" los archivos inventados de tests\fixtures, busca, toca una celda, abre uno
que no se puede ver como tabla y mide lo que tarda y ocupa uno de 200.000 filas.
Comprueba en logcat lo que ha leido; las capturas hay que mirarlas.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\view-csv.ps1 `
      -Serial <serie> -Search x,y -Cell x,y [-OutDir <carpeta>]

-Search son las coordenadas de la caja de busqueda y -Cell, las de la celda de la columna A en la
fila 2 de la tabla (en el AVD ProDOCS_API37: 500,357 y 250,683).

Deja en OutDir (por defecto tests\android\out\view-csv-<fecha-hora>) las capturas. El movil es
personal: no se borra su logcat, solo se toca y se captura con la app en primer plano y lo que se
sube se borra al acabar.

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [Parameter(Mandatory = $true)][string]$Search,
    [Parameter(Mandatory = $true)][string]$Cell,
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
$remoteDir = '/storage/emulated/0/Download/prodocs-pruebas'
$searchX, $searchY = $Search -split ',' | ForEach-Object { [int]$_.Trim() }
$cellX, $cellY = $Cell -split ',' | ForEach-Object { [int]$_.Trim() }
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\view-csv-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

# Los archivos de la prueba, todos inventados.
$fixtures = Join-Path $root 'tests\fixtures\data\csv'
$turnos = 'turnos-punto-y-coma-utf8-bom.csv'
$inventory = 'inventario-utf16le-bom.tsv'
foreach ($name in $turnos, $inventory) {
    Copy-Item -LiteralPath (Join-Path $fixtures $name) -Destination (Join-Path $local $name)
}
$broken = 'comillas-sin-cerrar.csv'
[IO.File]::WriteAllText((Join-Path $local $broken), "a,b`n`"sin cerrar,1`n2,3`n")
$large = 'grande.csv'
$writer = New-Object IO.StreamWriter((Join-Path $local $large), $false, (New-Object Text.UTF8Encoding $false))
try {
    $writer.Write("id;nombre;turno;horas;nota`n")
    foreach ($row in 1..200000) { $writer.Write("$row;persona $row;noche;7,5;sin nota`n") }
}
finally { $writer.Dispose() }

$failures = @()
# Comprobaciones hechas: si no son todas, la prueba no vale aunque nada haya fallado.
$script:checks = 0
$expectedChecks = 8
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

function Get-Resumed {
    "$(@(& $adb -s $Serial shell dumpsys activity activities) -match 'ResumedActivity' | Select-Object -First 1)"
}

function Save-Screen([string]$Name) {
    if ((Get-Resumed) -notmatch $appPattern) {
        $script:failures += "$Name : la app no esta en primer plano"
        return
    }
    & $adb -s $Serial shell screencap -p /sdcard/prodocs-screen.png
    & $adb -s $Serial pull /sdcard/prodocs-screen.png (Join-Path $OutDir "$Name.png") 2>&1 | Out-Null
    & $adb -s $Serial shell rm /sdcard/prodocs-screen.png
}

function Get-Memory {
    $info = @(& $adb -s $Serial shell dumpsys meminfo $package)
    $line = $info -match 'TOTAL PSS:' | Select-Object -First 1
    if ($line -match 'TOTAL PSS:\s+(\d+)') { return "$([int]($Matches[1] / 1024)) MB" }
    return '?'
}

# Abre con "Abrir con" y espera a que la app diga lo que se pide. $null si no llega.
function Open-With([string]$Name, [string]$Type, [string]$Expect) {
    $row = $script:rows | Where-Object { $_.EndsWith("/prodocs-pruebas/$Name") } | Select-Object -First 1
    if (-not $row -or $row -notmatch '_id=(\d+)') { $script:failures += "$Name : Android no lo ha indexado"; return $null }
    $uri = "content://media/external/file/$($Matches[1])"
    $since = Get-Since
    # Sin "-f": sustituiria los indicadores y quitaria el permiso de lectura.
    & $adb -s $Serial shell am start -W --activity-clear-task -a android.intent.action.VIEW -d $uri -t $Type `
        --grant-read-uri-permission -n $activity | Out-Null
    $lines = Wait-Log $since "$Expect|no se puede abrir"
    if (-not ($lines -match $Expect)) { $script:failures += "$Name : no llega '$Expect' ($($lines -join ' | '))"; return $null }
    return $lines
}

function Get-Match($Lines, [string]$Pattern) {
    $line = $Lines -match $Pattern | Select-Object -First 1
    if ($line -match $Pattern) { return $Matches[1] }
    return '?'
}

# Toca la caja de busqueda, escribe y devuelve las lineas del registro. Cada letra filtra.
function Search-For([string]$Text, [int]$Seconds = 30) {
    $since = Get-Since
    Send-Input tap $searchX $searchY
    Start-Sleep -Seconds 2
    # "input text" corta en los espacios: se escriben como %s.
    Send-Input text ($Text -replace ' ', '%s')
    Wait-Log $since 'filtro:' $Seconds | Out-Null
    Start-Sleep -Seconds 2
    return @(& $adb -s $Serial logcat -d -v time -T $since -s ProDOCS:V)
}

$started = Get-Since
try {
    & $adb -s $Serial shell am force-stop $package
    & $adb -s $Serial shell mkdir -p $remoteDir
    foreach ($name in $turnos, $inventory, $broken, $large) {
        & $adb -s $Serial push (Join-Path $local $name) "$remoteDir/$name" 2>&1 | Out-Null
        & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/$name'" | Out-Null
    }
    # \`" : PowerShell 5.1 se come las comillas de los argumentos si no van escapadas asi.
    $script:rows = & $adb -s $Serial shell "content query --uri content://media/external/file --projection _id:_data --where \`"_data LIKE '%/prodocs-pruebas/%'\`""

    # 1. El CSV se ve como tabla: 6 filas y 5 columnas.
    $lines = Open-With $turnos 'text/comma-separated-values' 'tabla preparada'
    if ($lines) {
        if ($lines -match 'hoja preparada: 6 filas x 5 columnas') {
            $script:checks++
            Write-Output "Turnos: tabla en $(Get-Match $lines 'tabla preparada en (\d+) ms') ms, tipo $(Get-Match $lines 'tipo ([\w./+-]+)')"
        }
        else { $failures += "turnos: no es lo esperado ($($lines -join ' | '))" }
        Save-Screen '1-turnos'

        # 2. Tocar una celda dice que solo se puede ver.
        $since = Get-Since
        Send-Input tap $cellX $cellY
        $lines = Wait-Log $since 'es una tabla' 15
        if ($lines -match 'no se puede cambiar: es una tabla') { $script:checks++; Write-Output 'Tocar una celda: avisa de que solo se ve' }
        else { $failures += "tocar una celda: no avisa ($($lines -join ' | '))" }
        Save-Screen '2-solo-ver'
        Send-Input keyevent KEYCODE_BACK
        Start-Sleep -Seconds 1

        # 3. Buscar deja la cabecera y la fila que coincide; la segunda busqueda, tres.
        $lines = Search-For 'estefania'
        if ($lines -match 'filtro: 2 filas') { $script:checks++; Write-Output 'Buscar: la cabecera y una fila' }
        else { $failures += "buscar: se esperaban 2 filas ($($lines -join ' | '))" }
        Save-Screen '3-enfoque'
        # El primer Atras cierra el teclado y el segundo, la busqueda.
        $since = Get-Since
        Send-Input keyevent KEYCODE_BACK
        Start-Sleep -Seconds 1
        Send-Input keyevent KEYCODE_BACK
        $lines = Wait-Log $since 'filtro: 6 filas' 15
        if ($lines -match 'filtro: 6 filas') { $script:checks++; Write-Output 'Atras: quita la busqueda y vuelve la tabla entera' }
        else { $failures += "Atras no quita la busqueda ($($lines -join ' | '))" }
        Save-Screen '4-sin-busqueda'
    }

    # 4. Un TSV en UTF-16.
    $lines = Open-With $inventory 'text/tab-separated-values' 'tabla preparada'
    if ($lines) {
        if ($lines -match 'hoja preparada: 3 filas x 2 columnas') { $script:checks++; Write-Output 'TSV en UTF-16: 3 x 2' }
        else { $failures += "tsv: no es lo esperado ($($lines -join ' | '))" }
        Save-Screen '5-tsv'
    }

    # 5. Lo que no se puede ver como tabla se ve como texto, con su aviso.
    $lines = Open-With $broken 'text/comma-separated-values' 'vista preparada'
    if ($lines) { $script:checks++; Write-Output 'Comillas sin cerrar: se ve como texto'; Save-Screen '6-roto' }

    # 6. Uno grande: tiempo, memoria, desplazar y filtrar.
    & $adb -s $Serial shell am force-stop $package
    $lines = Open-With $large 'text/comma-separated-values' 'tabla preparada'
    if ($lines) {
        if ($lines -match 'hoja preparada: 200001 filas x 5 columnas') {
            $script:checks++
            Write-Output "Grande: $((Get-Item -LiteralPath (Join-Path $local $large)).Length) bytes, leer $(Get-Match $lines 'bytes en (\d+) ms') ms, tabla $(Get-Match $lines 'tabla preparada en (\d+) ms') ms (rejilla $(Get-Match $lines 'columnas en (\d+) ms') ms), memoria $(Get-Memory)"
        }
        else { $failures += "grande: no es lo esperado ($($lines -join ' | '))" }
        Save-Screen '7-grande'
        foreach ($swipe in 1..8) { Send-Input swipe 500 1900 500 500 120 }
        Start-Sleep -Seconds 2
        Write-Output "Grande tras desplazar: memoria $(Get-Memory)"
        Save-Screen '8-grande-desplazada'
        $lines = Search-For 'persona 19999' 60
        $times = @($lines -match 'filtro: \d+ filas' | ForEach-Object { if ($_ -match 'en ([\d.]+) ms') { [double]$Matches[1] } })
        # "persona 19999" y las diez que empiezan por ella (199990 a 199999), mas la cabecera.
        if ($times.Count -gt 0 -and ($lines -match 'filtro: 12 filas')) {
            $script:checks++
            Write-Output "Filtrar 200.000 x 5: indice en $(Get-Match $lines 'ndice de b\S+squeda en ([\d.]+) ms') ms, la letra mas lenta $(($times | Measure-Object -Maximum).Maximum) ms, memoria $(Get-Memory)"
        }
        else { $failures += "grande: la busqueda no deja 12 filas ($($lines -join ' | '))" }
        Save-Screen '9-grande-enfoque'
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
    & $adb -s $Serial shell am force-stop $package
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
