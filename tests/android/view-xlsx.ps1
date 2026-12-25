<#
Prueba la vista de Excel en un emulador o en el movil, con la app ya instalada: abre el
cuadrante sintetico con "Abrir con" y con el selector, lo recorre, cambia de hoja, busca a una
persona, abre un libro cortado y un ZIP que no es un libro, y mide lo que tarda y ocupa una hoja
de 10.000 x 30, y lo que tarda en filtrarla.
Comprueba en logcat lo que ha leido; las capturas hay que mirarlas.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\view-xlsx.ps1 `
      -Serial <serie> -Button x,y -Tab x,y -Search x,y [-OutDir <carpeta>]

-Button son las coordenadas del boton "Abrir archivo", -Tab, las de la segunda pestana del
cuadrante y -Search, las de la caja de busqueda (en el AVD ProDOCS_API37: 540,1610, 378,2230 y
500,357).

Deja en OutDir (por defecto tests\android\out\view-xlsx-<fecha-hora>) las capturas. El movil es
personal: no se borra su logcat, solo se captura con la app en primer plano y lo que se sube se
borra al acabar.

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [Parameter(Mandatory = $true)][string]$Button,
    [Parameter(Mandatory = $true)][string]$Tab,
    [Parameter(Mandatory = $true)][string]$Search,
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
$appPattern = [regex]::Escape($package) + '/'
$remoteDir = '/storage/emulated/0/Download/prodocs-pruebas'
$xlsxType = 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'
$buttonX, $buttonY = $Button -split ',' | ForEach-Object { [int]$_.Trim() }
$tabX, $tabY = $Tab -split ',' | ForEach-Object { [int]$_.Trim() }
$searchX, $searchY = $Search -split ',' | ForEach-Object { [int]$_.Trim() }
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\view-xlsx-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

# Los archivos de la prueba, todos inventados.
$roster = Join-Path $local 'cuadrante-sintetico.xlsx'
Copy-Item -LiteralPath (Join-Path $root 'tests\fixtures\data\xlsx\cuadrante-sintetico.xlsx') -Destination $roster
$broken = Join-Path $local 'cortado.xlsx'
$bytes = [IO.File]::ReadAllBytes($roster)
[IO.File]::WriteAllBytes($broken, $bytes[0..([int]($bytes.Length / 2))])
$plain = Join-Path $local 'notas.txt'
[IO.File]::WriteAllText($plain, "hola")
$zip = Join-Path $local 'no-es-un-libro.zip'
Compress-Archive -LiteralPath $plain -DestinationPath $zip
$large = Join-Path $local 'grande.xlsx'
Push-Location $root
try { & cargo run --quiet --release -p prodocs-tests --example xlsx_fixtures -- grande $large }
finally { Pop-Location }
if (-not (Test-Path -LiteralPath $large)) { Write-Output 'FALLO: no se ha generado la hoja grande'; exit 1 }

$failures = @()
# Comprobaciones hechas: si no son todas, la prueba no vale aunque nada haya fallado.
$script:checks = 0
$expectedChecks = 9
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

function Wait-Resumed([string]$Pattern) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    while ($timer.Elapsed.TotalSeconds -lt 30) {
        if ((Get-Resumed) -match $Pattern) { Start-Sleep -Seconds 1; return $true }
        Start-Sleep -Milliseconds 500
    }
    return $false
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
    $found = $lines -match $Expect | Select-Object -First 1
    if (-not $found) { $script:failures += "$Name : no llega '$Expect' ($($lines -join ' | '))"; return $null }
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
    & $adb -s $Serial shell input tap $searchX $searchY
    Start-Sleep -Seconds 2
    & $adb -s $Serial shell input text $Text
    $lines = Wait-Log $since 'filtro:' $Seconds
    Start-Sleep -Seconds 2
    return @(& $adb -s $Serial logcat -d -v time -T $since -s ProDOCS:V)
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
                & $adb -s $Serial shell input tap $cx $cy
                Start-Sleep -Seconds 1
                return $true
            }
        }
        Start-Sleep -Seconds 1
    }
    return $false
}

function Select-InPicker([string]$Name) {
    if (Tap-InPicker $Name) { return $true }
    $roots = @('Show roots', "Mostrar ra$([char]0x00ED)ces")
    if (-not (Tap-InPicker $roots)) { return $false }
    if (-not (Tap-InPicker @('Downloads', 'Descargas'))) { return $false }
    if (Tap-InPicker $Name 1) { return $true }
    if (-not (Tap-InPicker 'prodocs-pruebas')) { return $false }
    return (Tap-InPicker $Name 3)
}

$started = Get-Since
try {
    & $adb -s $Serial shell am force-stop $package
    & $adb -s $Serial shell mkdir -p $remoteDir
    foreach ($path in $roster, $broken, $zip, $large) {
        $name = Split-Path -Leaf $path
        & $adb -s $Serial push $path "$remoteDir/$name" 2>&1 | Out-Null
        & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/$name'" | Out-Null
    }
    # \`" : PowerShell 5.1 se come las comillas de los argumentos si no van escapadas asi.
    $script:rows = & $adb -s $Serial shell "content query --uri content://media/external/file --projection _id:_data --where \`"_data LIKE '%/prodocs-pruebas/%'\`""

    # 1. El cuadrante con "Abrir con": tres hojas, la primera de 24 x 36.
    $lines = Open-With 'cuadrante-sintetico.xlsx' $xlsxType 'libro preparado'
    if ($lines) {
        if ($lines -match 'libro preparado: 3 hojas' -and $lines -match 'hoja preparada: 24 filas x 36 columnas') {
            $script:checks++
            Write-Output "Cuadrante: abierto en $(Get-Match $lines 'libro preparado: 3 hojas en (\d+) ms') ms, memoria $(Get-Memory)"
        }
        else { $failures += "cuadrante: no es lo esperado ($($lines -join ' | '))" }
        Save-Screen '1-abierto'

        # 2. Se recorre en los dos sentidos.
        foreach ($swipe in 1..2) { & $adb -s $Serial shell input swipe 700 1700 700 1000 300 }
        & $adb -s $Serial shell input swipe 900 1300 200 1300 300
        Start-Sleep -Seconds 2
        Save-Screen '2-desplazado'

        # 3. Otra hoja.
        $since = Get-Since
        & $adb -s $Serial shell input tap $tabX $tabY
        $lines = Wait-Log $since 'hoja preparada' 15
        if ($lines -match 'hoja preparada') { $script:checks++; Write-Output "Segunda hoja: $(Get-Match $lines 'hoja preparada: (\d+ filas x \d+ columnas)')" }
        else { $failures += 'la pestana no cambia de hoja' }
        Save-Screen '3-segunda-hoja'

        # 4. Ha llegado de otra app: Atras sale de ProDOCS.
        & $adb -s $Serial shell input keyevent KEYCODE_BACK
        Start-Sleep -Seconds 2
        if ((Get-Resumed) -notmatch $appPattern) { $script:checks++; Write-Output 'Atras: vuelve a la app anterior' }
        else { $failures += 'Atras no sale de la app' }
    }

    # 5. Buscar a una persona: solo quedan las cabeceras y su bloque, y las pestanas lo cuentan.
    $lines = Open-With 'cuadrante-sintetico.xlsx' $xlsxType 'libro preparado'
    if ($lines) {
        $lines = Search-For 'estefania'
        if ($lines -match 'filtro: 5 filas') {
            $script:checks++
            Write-Output "Buscar: 5 filas; indice en $(Get-Match $lines 'ndice de b\S+squeda en ([\d.]+) ms') ms"
        }
        else { $failures += "buscar: no queda el bloque de la persona ($($lines -join ' | '))" }
        Save-Screen '3b-enfoque'
        # El primer Atras solo cierra el teclado.
        & $adb -s $Serial shell input keyevent KEYCODE_BACK
        Start-Sleep -Seconds 1
        & $adb -s $Serial shell input tap $tabX $tabY
        Start-Sleep -Seconds 2
        Save-Screen '3c-enfoque-segunda-hoja'
        & $adb -s $Serial shell input keyevent KEYCODE_BACK
        Start-Sleep -Seconds 2
        Save-Screen '3d-sin-busqueda'
    }

    # 6. Un libro cortado se ve como bytes, con su aviso.
    $lines = Open-With 'cortado.xlsx' $xlsxType 'vista preparada'
    if ($lines) { $script:checks++; Save-Screen '4-cortado' }

    # 7. Un ZIP cualquiera, como bytes.
    $lines = Open-With 'no-es-un-libro.zip' 'application/zip' 'vista preparada'
    if ($lines) { $script:checks++; Save-Screen '5-zip' }

    # 8. Una hoja grande: tiempo de apertura, memoria y filtrado.
    & $adb -s $Serial shell am force-stop $package
    $lines = Open-With 'grande.xlsx' $xlsxType 'libro preparado'
    if ($lines) {
        if ($lines -match 'hoja preparada: 10000 filas x 30 columnas') {
            $script:checks++
            Write-Output "Grande: $((Get-Item -LiteralPath $large).Length) bytes, leer $(Get-Match $lines 'bytes en (\d+) ms') ms, libro $(Get-Match $lines 'libro preparado: \d+ hojas en (\d+) ms') ms (rejilla $(Get-Match $lines 'columnas en (\d+) ms') ms), memoria $(Get-Memory)"
        }
        else { $failures += "grande: no es lo esperado ($($lines -join ' | '))" }
        Save-Screen '6-grande'
        foreach ($swipe in 1..8) { & $adb -s $Serial shell input swipe 500 1900 500 500 120 }
        Start-Sleep -Seconds 2
        Write-Output "Grande tras desplazar: memoria $(Get-Memory)"
        Save-Screen '7-grande-desplazada'

        # Cada letra filtra las 10.000 filas. La persona 7 (y las 70...79 y 7xx) sale en ellas.
        $lines = Search-For 'inventada' 60
        $times = @($lines -match 'filtro: \d+ filas' | ForEach-Object { if ($_ -match 'en ([\d.]+) ms') { [double]$Matches[1] } })
        if ($times.Count -gt 0) {
            $script:checks++
            Write-Output "Filtrar 10.000 x 30: indice en $(Get-Match $lines 'ndice de b\S+squeda en ([\d.]+) ms') ms, $($times.Count) letras, la mas lenta $(($times | Measure-Object -Maximum).Maximum) ms, memoria $(Get-Memory)"
        }
        else { $failures += 'grande: la busqueda no filtra' }
        Save-Screen '7b-grande-enfoque'
    }

    # 9. El mismo cuadrante con el selector.
    & $adb -s $Serial shell am force-stop $package
    & $adb -s $Serial shell am start -W -n $activity | Out-Null
    if (-not (Wait-Resumed $appPattern)) { throw 'la app no arranca' }
    & $adb -s $Serial shell input tap $buttonX $buttonY
    if (-not (Wait-Resumed 'documentsui')) { $failures += 'no se abre el selector' }
    else {
        $since = Get-Since
        if (-not (Select-InPicker 'cuadrante-sintetico.xlsx')) { $failures += 'el cuadrante no aparece en el selector' }
        else {
            $lines = Wait-Log $since 'libro preparado' 30
            if ($lines -match 'libro preparado: 3 hojas') { $script:checks++; Write-Output 'Selector: el cuadrante se abre como libro' }
            else { $failures += 'selector: no se abre como libro' }
            Save-Screen '8-selector'
        }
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
