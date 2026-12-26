<#
Prueba la vista de un Excel antiguo (.xls) en un emulador o en el movil, con la app ya instalada:
abre el cuadrante sintetico como .xlsx y como .xls con "Abrir con" y compara las dos pantallas,
busca a una persona en los dos, toca una celda del .xls (no se puede cambiar), abre uno cortado
(se ve como bytes) y lo abre tambien con el selector. Comprueba en logcat lo que ha leido; las
capturas hay que mirarlas.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\view-xls.ps1 `
      -Serial <serie> -Button x,y -Search x,y -Cell x,y -Header y [-OutDir <carpeta>]

-Button son las coordenadas del boton "Abrir archivo", -Search, las de la caja de busqueda,
-Cell, las de una celda (B3 del cuadrante) y -Header, la altura en pixeles donde empieza la hoja:
lo de arriba (la hora, el nombre y "Excel antiguo") no se compara. En el AVD ProDOCS_API37:
540,2232 (con recientes en la pantalla de inicio), 500,357, 840,757 y 500.

Deja en OutDir (por defecto tests\android\out\view-xls-<fecha-hora>) las capturas. El movil es
personal: no se borra su logcat, solo se captura con la app en primer plano y lo que se sube se
borra al acabar.

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [Parameter(Mandatory = $true)][string]$Button,
    [Parameter(Mandatory = $true)][string]$Search,
    [Parameter(Mandatory = $true)][string]$Cell,
    [Parameter(Mandatory = $true)][int]$Header,
    [string]$OutDir
)

$ErrorActionPreference = 'Continue'
# adb escribe y lee UTF-8; sin esto PowerShell 5.1 estropea las tildes.
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
Add-Type -AssemblyName System.Drawing

$sdk = $env:ANDROID_HOME
if (-not $sdk) { $sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk' }
$adb = Join-Path $sdk 'platform-tools\adb.exe'
. (Join-Path $PSScriptRoot 'input.ps1')
$package = 'app.prodocs'
$activity = "$package/.MainActivity"
$appPattern = [regex]::Escape($package) + '/'
$remoteDir = '/storage/emulated/0/Download/prodocs-pruebas'
$xlsxType = 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'
$xlsType = 'application/vnd.ms-excel'
$buttonX, $buttonY = $Button -split ',' | ForEach-Object { [int]$_.Trim() }
$searchX, $searchY = $Search -split ',' | ForEach-Object { [int]$_.Trim() }
$cellX, $cellY = $Cell -split ',' | ForEach-Object { [int]$_.Trim() }
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\view-xls-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

# Los archivos de la prueba, todos inventados.
$fixtures = Join-Path $root 'tests\fixtures\data'
$new = Join-Path $local 'cuadrante-sintetico.xlsx'
Copy-Item -LiteralPath (Join-Path $fixtures 'xlsx\cuadrante-sintetico.xlsx') -Destination $new
$old = Join-Path $local 'cuadrante-sintetico.xls'
Copy-Item -LiteralPath (Join-Path $fixtures 'xls\cuadrante-sintetico.xls') -Destination $old
$broken = Join-Path $local 'cortado.xls'
$bytes = [IO.File]::ReadAllBytes($old)
[IO.File]::WriteAllBytes($broken, $bytes[0..([int]($bytes.Length / 2))])

$failures = @()
# Comprobaciones hechas: si no son todas, la prueba no vale aunque nada haya fallado.
$script:checks = 0
$expectedChecks = 7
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
        return $null
    }
    $screen = Join-Path $OutDir "$Name.png"
    & $adb -s $Serial shell screencap -p /sdcard/prodocs-screen.png
    & $adb -s $Serial pull /sdcard/prodocs-screen.png $screen 2>&1 | Out-Null
    & $adb -s $Serial shell rm /sdcard/prodocs-screen.png
    return $screen
}

# Cuantos puntos cambian entre dos capturas por debajo de la fila $Header.
function Compare-Screens([string]$First, [string]$Second) {
    if (-not $First -or -not $Second) { return -1 }
    $a = New-Object System.Drawing.Bitmap($First)
    $b = New-Object System.Drawing.Bitmap($Second)
    try {
        if ($a.Width -ne $b.Width -or $a.Height -ne $b.Height) { return -1 }
        $different = 0
        # Los ultimos 150 puntos son la barra de Android.
        for ($y = $Header; $y -lt $a.Height - 150; $y += 2) {
            for ($x = 0; $x -lt $a.Width; $x += 2) {
                if ($a.GetPixel($x, $y) -ne $b.GetPixel($x, $y)) { $different++ }
            }
        }
        return $different
    }
    finally { $a.Dispose(); $b.Dispose() }
}

# Abre con "Abrir con" y espera a que la app diga lo que se pide. $null si no llega.
function Open-With([string]$Name, [string]$Type, [string]$Expect) {
    $row = $script:rows | Where-Object { $_.EndsWith("/prodocs-pruebas/$Name") } | Select-Object -First 1
    if (-not $row -or $row -notmatch '_id=(\d+)') { $script:failures += "$Name : Android no lo ha indexado"; return $null }
    $uri = "content://media/external/file/$($Matches[1])"
    & $adb -s $Serial shell am force-stop $package
    $since = Get-Since
    # Sin "-f": sustituiria los indicadores y quitaria el permiso de lectura.
    & $adb -s $Serial shell am start -W --activity-clear-task -a android.intent.action.VIEW -d $uri -t $Type `
        --grant-read-uri-permission -n $activity | Out-Null
    $lines = Wait-Log $since $Expect
    $found = $lines -match $Expect | Select-Object -First 1
    if (-not $found) { $script:failures += "$Name : no llega '$Expect' ($($lines -join ' | '))"; return $null }
    Start-Sleep -Seconds 2
    return $lines
}

function Get-Match($Lines, [string]$Pattern) {
    $line = $Lines -match $Pattern | Select-Object -First 1
    if ($line -match $Pattern) { return $Matches[1] }
    return '?'
}

# Toca la caja de busqueda, escribe y devuelve las lineas del registro. Cada letra filtra.
function Search-For([string]$Text) {
    $since = Get-Since
    Send-Input tap $searchX $searchY
    Start-Sleep -Seconds 2
    Send-Input text $Text
    $lines = Wait-Log $since 'filtro: 5 filas' 30
    Start-Sleep -Seconds 2
    # El primer Atras solo cierra el teclado.
    Send-Input keyevent KEYCODE_BACK
    Start-Sleep -Seconds 2
    return $lines
}

# Toca en el selector lo primero que se llame asi (texto o descripcion).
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
    foreach ($path in $new, $old, $broken) {
        $name = Split-Path -Leaf $path
        & $adb -s $Serial push $path "$remoteDir/$name" 2>&1 | Out-Null
        & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/$name'" | Out-Null
    }
    # \`" : PowerShell 5.1 se come las comillas de los argumentos si no van escapadas asi.
    $script:rows = & $adb -s $Serial shell "content query --uri content://media/external/file --projection _id:_data --where \`"_data LIKE '%/prodocs-pruebas/%'\`""

    # 1. El .xlsx, para tener con que comparar, y su busqueda.
    $newScreen = $null
    $newSearch = $null
    $lines = Open-With 'cuadrante-sintetico.xlsx' $xlsxType 'libro preparado'
    if ($lines) {
        $newScreen = Save-Screen '1-xlsx'
        $lines = Search-For 'estefania'
        if ($lines -match 'filtro: 5 filas') { $newSearch = Save-Screen '2-xlsx-enfoque' }
        else { $failures += 'xlsx: la busqueda no deja el bloque' }
    }

    # 2. El .xls: las mismas hojas y la misma pantalla.
    $lines = Open-With 'cuadrante-sintetico.xls' $xlsType 'libro preparado'
    if ($lines) {
        if ($lines -match 'libro preparado: 3 hojas' -and $lines -match 'hoja preparada: 24 filas x 36 columnas') {
            $script:checks++
            Write-Output "Excel antiguo: abierto en $(Get-Match $lines 'libro preparado: 3 hojas en (\d+) ms') ms"
        }
        else { $failures += "xls: no es lo esperado ($($lines -join ' | '))" }
        $oldScreen = Save-Screen '3-xls'
        $different = Compare-Screens $newScreen $oldScreen
        if ($different -eq 0) { $script:checks++; Write-Output 'Pantalla: identica a la del .xlsx' }
        else { $failures += "xls: la pantalla difiere de la del xlsx en $different puntos" }

        # 3. La busqueda da lo mismo.
        $lines = Search-For 'estefania'
        if ($lines -match 'filtro: 5 filas') {
            $script:checks++
            Write-Output 'Buscar: 5 filas'
            $oldSearch = Save-Screen '4-xls-enfoque'
            $different = Compare-Screens $newSearch $oldSearch
            if ($different -eq 0) { $script:checks++; Write-Output 'Enfoque: identico al del .xlsx' }
            else { $failures += "xls: el enfoque difiere del del xlsx en $different puntos" }
        }
        else { $failures += "xls: la busqueda no deja el bloque ($($lines -join ' | '))" }
    }

    # 4. Tocar una celda dice que no se puede cambiar.
    $lines = Open-With 'cuadrante-sintetico.xls' $xlsType 'libro preparado'
    if ($lines) {
        $since = Get-Since
        Send-Input tap $cellX $cellY
        $lines = Wait-Log $since 'no se puede cambiar' 15
        if ($lines -match 'no se puede cambiar: OldFormat') { $script:checks++; Write-Output 'Tocar una celda: solo se puede ver' }
        else { $failures += "xls: tocar la celda no lo dice ($($lines -join ' | '))" }
        Save-Screen '5-xls-celda' | Out-Null
    }

    # 5. Uno cortado se ve como bytes, con su aviso.
    $lines = Open-With 'cortado.xls' $xlsType 'vista preparada'
    if ($lines) { $script:checks++; Save-Screen '6-cortado' | Out-Null }

    # 6. Con el selector.
    & $adb -s $Serial shell am force-stop $package
    & $adb -s $Serial shell am start -W -n $activity | Out-Null
    if (-not (Wait-Resumed $appPattern)) { throw 'la app no arranca' }
    Start-Sleep -Seconds 2
    Send-Input tap $buttonX $buttonY
    if (-not (Wait-Resumed 'documentsui')) { $failures += 'no se abre el selector' }
    else {
        $since = Get-Since
        if (-not (Select-InPicker 'cuadrante-sintetico.xls')) { $failures += 'el .xls no aparece en el selector' }
        else {
            $lines = Wait-Log $since 'libro preparado' 30
            if ($lines -match 'libro preparado: 3 hojas') { $script:checks++; Write-Output 'Selector: el .xls se abre como libro' }
            else { $failures += 'selector: no se abre como libro' }
            Save-Screen '7-selector' | Out-Null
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
