<#
Prueba la vista de Word (DOCX) en un emulador o en el movil, con la app ya instalada: abre con
"Abrir con" los documentos inventados de tests\fixtures, busca, sale de la busqueda, abre uno
danado y mide lo que tarda y ocupa uno largo (5.100 piezas), desplazandolo y buscando en el.
Comprueba en logcat lo que ha hecho; las capturas hay que mirarlas.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\view-docx.ps1 `
      -Serial <serie> -Search x,y [-OutDir <carpeta>]

-Search son las coordenadas de la caja de busqueda (en el AVD ProDOCS_API37: 500,357).

Deja en OutDir (por defecto tests\android\out\view-docx-<fecha-hora>) las capturas. El movil es
personal: no se borra su logcat, solo se toca y se captura con la app en primer plano y lo que se
sube se borra al acabar.

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [Parameter(Mandatory = $true)][string]$Search,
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
$type = 'application/vnd.openxmlformats-officedocument.wordprocessingml.document'
$searchX, $searchY = $Search -split ',' | ForEach-Object { [int]$_.Trim() }
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\view-docx-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

if ("$(& $adb -s $Serial shell wm size)" -notmatch '(\d+)x(\d+)') { Write-Output 'FALLO: sin tamano de pantalla'; exit 1 }
$width, $height = [int]$Matches[1], [int]$Matches[2]
$midX = [int]($width / 2)

# Los archivos de la prueba, todos inventados.
$fixtures = Join-Path $root 'tests\fixtures\documents\docx'
$report = 'informe-sintetico.docx'
$damaged = 'danado.docx'
$large = 'grande.docx'
foreach ($name in $report, $damaged) {
    Copy-Item -LiteralPath (Join-Path $fixtures $name) -Destination (Join-Path $local $name)
}
Push-Location -LiteralPath $root
try { cargo run -q -p prodocs-tests --example docx_fixtures -- grande (Join-Path $local $large) | Out-Null }
finally { Pop-Location }

$failures = @()
# Comprobaciones hechas: si no son todas, la prueba no vale aunque nada haya fallado.
$script:checks = 0
$expectedChecks = 6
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
    Start-Sleep -Seconds 2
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
function Open-With([string]$Name, [string]$Expect) {
    $row = $script:rows | Where-Object { $_.EndsWith("/prodocs-pruebas/$Name") } | Select-Object -First 1
    if (-not $row -or $row -notmatch '_id=(\d+)') { $script:failures += "$Name : Android no lo ha indexado"; return $null }
    $uri = "content://media/external/file/$($Matches[1])"
    $since = Get-Since
    # Sin "-f": sustituiria los indicadores y quitaria el permiso de lectura.
    & $adb -s $Serial shell am start -W --activity-clear-task -a android.intent.action.VIEW -d $uri -t $type `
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
    Wait-Log $since 'en el documento:' $Seconds | Out-Null
    Start-Sleep -Seconds 2
    return @(& $adb -s $Serial logcat -d -v time -T $since -s ProDOCS:V)
}

# El primer Atras cierra el teclado y el segundo, la busqueda.
function Exit-Search {
    $since = Get-Since
    Send-Input keyevent KEYCODE_BACK
    Start-Sleep -Seconds 1
    Send-Input keyevent KEYCODE_BACK
    return Wait-Log $since 'en el documento: todo' 15
}

function Send-Scroll([int]$Times) {
    foreach ($swipe in 1..$Times) {
        Send-Input swipe $midX ([int]($height * 0.8)) $midX ([int]($height * 0.3)) 120
    }
    Start-Sleep -Seconds 2
}

$started = Get-Since
try {
    & $adb -s $Serial shell am force-stop $package
    & $adb -s $Serial shell mkdir -p $remoteDir
    foreach ($name in $report, $damaged, $large) {
        & $adb -s $Serial push (Join-Path $local $name) "$remoteDir/$name" 2>&1 | Out-Null
        & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/$name'" | Out-Null
    }
    # \`" : PowerShell 5.1 se come las comillas de los argumentos si no van escapadas asi.
    $script:rows = & $adb -s $Serial shell "content query --uri content://media/external/file --projection _id:_data --where \`"_data LIKE '%/prodocs-pruebas/%'\`""

    # 1. El informe se ve como documento.
    $lines = Open-With $report 'documento preparado'
    if ($lines) {
        $script:checks++
        Write-Output "Informe: $(Get-Match $lines 'documento preparado: (\d+) piezas') piezas en $(Get-Match $lines 'piezas en (\d+) ms') ms, tipo $(Get-Match $lines 'tipo ([\w./+-]+)')"
        Save-Screen '1-informe'
        Send-Scroll 2
        Save-Screen '2-desplazado'

        # 2. Buscar deja los titulos, la cabecera de la tabla y la fila.
        $lines = Search-For 'berta'
        if ($lines -match 'en el documento: 5 filas') { $script:checks++; Write-Output 'Buscar: titulos, cabecera y la fila' }
        else { $failures += "buscar: se esperaban 5 filas ($($lines -join ' | '))" }
        Save-Screen '3-enfoque'

        # 3. Atras quita la busqueda y se sigue donde se estaba.
        $lines = Exit-Search
        if ($lines -match 'en el documento: todo') { $script:checks++; Write-Output 'Atras: vuelve todo el documento' }
        else { $failures += "Atras no quita la busqueda ($($lines -join ' | '))" }
        Save-Screen '4-sin-busqueda'
    }

    # 4. Uno danado se ve como lo que es, con su aviso.
    $lines = Open-With $damaged 'vista preparada'
    if ($lines) { $script:checks++; Write-Output 'Danado: se ve como bytes, con su aviso'; Save-Screen '5-danado' }

    # 5. Uno largo: tiempo, memoria, desplazar y buscar.
    & $adb -s $Serial shell am force-stop $package
    $lines = Open-With $large 'documento preparado'
    if ($lines) {
        $script:checks++
        Write-Output "Largo: $((Get-Item -LiteralPath (Join-Path $local $large)).Length) bytes, leer $(Get-Match $lines 'bytes en (\d+) ms') ms, $(Get-Match $lines 'documento preparado: (\d+) piezas') piezas en $(Get-Match $lines 'piezas en (\d+) ms') ms, memoria $(Get-Memory)"
        Save-Screen '6-largo'
        Send-Scroll 8
        Write-Output "Largo tras desplazar: memoria $(Get-Memory)"
        Save-Screen '7-largo-desplazado'
        $lines = Search-For 'persona 1999' 60
        $times = @($lines -match 'en el documento: \d+ filas' | ForEach-Object { if ($_ -match 'en ([\d.]+) ms') { [double]$Matches[1] } })
        # El titulo, la cabecera y "persona 1999" (ninguna otra empieza asi).
        if ($times.Count -gt 0 -and ($lines -match 'en el documento: \d+ filas')) {
            $script:checks++
            Write-Output "Buscar en el largo: la letra mas lenta $(($times | Measure-Object -Maximum).Maximum) ms, memoria $(Get-Memory)"
        }
        else { $failures += "largo: no busca ($($lines -join ' | '))" }
        Save-Screen '8-largo-enfoque'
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
