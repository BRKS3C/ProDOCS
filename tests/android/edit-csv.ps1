<#
Prueba editar y guardar celdas de CSV y TSV en un emulador o en el movil, con la app ya instalada:
abre los archivos inventados de tests\fixtures, cambia celdas, guarda y compara byte a byte el
archivo del telefono con lo esperado, que se calcula aqui sobre los bytes del original. Lo vuelve a
abrir, y tambien comprueba que un archivo sin permiso para escribir no se edita.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\edit-csv.ps1 `
      -Serial <serie> -CellHours x,y -CellShift x,y -CellNote x,y -CellShort x,y -CellStock x,y `
      -Done x,y -Save x,y [-OutDir <carpeta>]

Coordenadas (ver SKILLS.md):
  -CellHours  la celda C2 de turnos recien abierto (7,5)
  -CellShift  la celda B3 (noche)
  -CellNote   la celda D4 (entre comillas)
  -CellShort  la celda C5 (la fila 5 no llega hasta ella)
  -CellStock  la celda B3 del inventario (TSV)
  -Done       "Listo", en el editor
  -Save       "Guardar", en la tabla con cambios

Deja en OutDir (por defecto tests\android\out\edit-csv-<fecha-hora>) las capturas, que hay que
mirar. El movil es personal: no se borra su logcat, solo se toca y se captura con la app en primer
plano y lo que se sube se borra al acabar.

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [Parameter(Mandatory = $true)][string]$CellHours,
    [Parameter(Mandatory = $true)][string]$CellShift,
    [Parameter(Mandatory = $true)][string]$CellNote,
    [Parameter(Mandatory = $true)][string]$CellShort,
    [Parameter(Mandatory = $true)][string]$CellStock,
    [Parameter(Mandatory = $true)][string]$Done,
    [Parameter(Mandatory = $true)][string]$Save,
    [string]$OutDir
)

$ErrorActionPreference = 'Continue'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$sdk = $env:ANDROID_HOME
if (-not $sdk) { $sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk' }
$adb = Join-Path $sdk 'platform-tools\adb.exe'
. (Join-Path $PSScriptRoot 'input.ps1')
$package = 'app.prodocs'
$activity = "$package/.MainActivity"
$appPattern = [regex]::Escape($package) + '/'
$remoteDir = '/storage/emulated/0/Download/prodocs-pruebas'
$csvType = 'text/comma-separated-values'
$tsvType = 'text/tab-separated-values'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path

function Get-Point([string]$Text) { $Text -split ',' | ForEach-Object { [int]$_.Trim() } }
$hoursAt = Get-Point $CellHours
$shiftAt = Get-Point $CellShift
$noteAt = Get-Point $CellNote
$shortAt = Get-Point $CellShort
$stockAt = Get-Point $CellStock
$doneAt = Get-Point $Done
$saveAt = Get-Point $Save

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\edit-csv-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

# Sustituye una sola vez los bytes de $Old por los de $New. Latin-1 da una letra por byte, asi que
# lo demas no se toca. $Old y $New van como bytes.
function Edit-Bytes([byte[]]$Bytes, [byte[]]$Old, [byte[]]$New) {
    $latin = [System.Text.Encoding]::GetEncoding(28591)
    $text = $latin.GetString($Bytes)
    $wanted = $latin.GetString($Old)
    $at = $text.IndexOf($wanted, [StringComparison]::Ordinal)
    if ($at -lt 0 -or $text.IndexOf($wanted, $at + 1, [StringComparison]::Ordinal) -ge 0) {
        throw "el fixture no tiene una sola vez lo que se cambia"
    }
    return , $latin.GetBytes($text.Substring(0, $at) + $latin.GetString($New) + $text.Substring($at + $wanted.Length))
}
function Get-Utf8([string]$Text) { return , [System.Text.Encoding]::UTF8.GetBytes($Text) }
function Get-Utf16([string]$Text) { return , [System.Text.Encoding]::Unicode.GetBytes($Text) }

# Los archivos de la prueba, todos inventados, y como tienen que quedar.
$fixtures = Join-Path $root 'tests\fixtures\data\csv'
$turnos = 'turnos-punto-y-coma-utf8-bom.csv'
$stock = 'inventario-utf16le-bom.tsv'
$locked = 'turnos-protegido.csv'
$turnosFile = Join-Path $fixtures $turnos
$stockFile = Join-Path $fixtures $stock

# C2: 7,5 -> 9,25. B3: noche -> tarde. D4: entre comillas, que se quedan. C5: una celda que su fila
# no tiene, con el separador justo delante. D3: dos lineas, a las que se anade un 2 sin tocar el fin
# de linea de dentro. La n con tilde sale de su codigo: este archivo es ASCII.
$n = [string][char]0x00F1
$i = [string][char]0x00ED
$bytes = [IO.File]::ReadAllBytes($turnosFile)
$bytes = Edit-Bytes $bytes (Get-Utf8 ';7,5;') (Get-Utf8 ';9,25;')
$bytes = Edit-Bytes $bytes (Get-Utf8 "Sol${i}s;noche;") (Get-Utf8 "Sol${i}s;tarde;")
$bytes = Edit-Bytes $bytes (Get-Utf8 '"dijo ""vale"""') (Get-Utf8 '"ok"')
$bytes = Edit-Bytes $bytes (Get-Utf8 "Pe${n}a;ma${n}ana`r`n") (Get-Utf8 "Pe${n}a;ma${n}ana;5`r`n")
$bytes = Edit-Bytes $bytes (Get-Utf8 "ver`r`nel cuadro`"") (Get-Utf8 "ver`r`nel cuadro2`"")
$expectedTurnos = Join-Path $local 'esperado-turnos.csv'
[IO.File]::WriteAllBytes($expectedTurnos, $bytes)

# B3 del inventario, en UTF-16: la palabra entera.
$o = [string][char]0x00F3
$bytes = Edit-Bytes ([IO.File]::ReadAllBytes($stockFile)) (Get-Utf16 "marr${o}n") (Get-Utf16 'verde')
$expectedStock = Join-Path $local 'esperado-inventario.tsv'
[IO.File]::WriteAllBytes($expectedStock, $bytes)

$failures = @()
# Comprobaciones hechas: si no son todas, la prueba no vale aunque nada haya fallado.
$script:checks = 0
$expectedChecks = 10
$savedTags = @{}
foreach ($tag in 'ProDOCS', 'RustStdoutStderr', 'DEBUG', 'libc') {
    $savedTags[$tag] = "$(& $adb -s $Serial shell getprop log.tag.$tag)".Trim()
    & $adb -s $Serial shell setprop log.tag.$tag VERBOSE
}

function Get-Since {
    "$(& $adb -s $Serial shell date +%s)".Trim() + '.000'
}

function Wait-Log([string]$Since, [string]$Expect, [int]$Seconds = 30) {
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

function Test-KeyboardShown {
    return [bool](@(& $adb -s $Serial shell dumpsys input_method) -match 'mInputShown=true')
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

function Tap([int[]]$At, [int]$Seconds = 1) {
    Send-Input tap $At[0] $At[1]
    Start-Sleep -Seconds $Seconds
}

# Toca una celda, borra lo que tiene (el cursor esta al final), escribe y acepta con "Listo" o, con
# -Enter, con la tecla Intro. Comprueba que la tabla cambia.
function Set-Cell([int[]]$At, [int]$Length, [string]$Text, [string]$What, [switch]$Enter) {
    Tap $At 3
    if (-not (Test-KeyboardShown)) { $script:failures += "$What : no se abre el editor"; return }
    if ($Length -gt 0) { foreach ($key in 1..$Length) { Send-Input keyevent KEYCODE_DEL } }
    Send-Input text $Text
    Start-Sleep -Seconds 1
    Save-Screen "editor-$What"
    $since = Get-Since
    if ($Enter) { Send-Input keyevent KEYCODE_ENTER } else { Send-Input tap $doneAt[0] $doneAt[1] }
    $lines = Wait-Log $since 'cambio en el libro' 15
    if ($lines -match 'cambio en el libro') {
        $script:checks++
        Write-Output "$What : la celda cambia"
    }
    else { $script:failures += "$What : no cambia ($($lines -join ' | '))" }
}

function Publish-File([string]$Name, [string]$Path) {
    & $adb -s $Serial push $Path "$remoteDir/$Name" 2>&1 | Out-Null
    & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/$Name'" | Out-Null
}

# El archivo del telefono es byte a byte $Expected.
function Test-Bytes([string]$Name, [string]$Expected, [string]$What) {
    $path = Join-Path $local "leido-$Name"
    Remove-Item -LiteralPath $path -ErrorAction SilentlyContinue
    & $adb -s $Serial pull "$remoteDir/$Name" $path 2>&1 | Out-Null
    if (-not (Test-Path -LiteralPath $path)) { $script:failures += "$What : no se puede leer $Name"; return }
    if ((Get-FileHash -LiteralPath $path).Hash -ne (Get-FileHash -LiteralPath $Expected).Hash) {
        $found = [IO.File]::ReadAllBytes($path)
        $wanted = [IO.File]::ReadAllBytes($Expected)
        $at = 0
        while ($at -lt $found.Length -and $at -lt $wanted.Length -and $found[$at] -eq $wanted[$at]) { $at++ }
        $script:failures += "$What : difiere en el byte $at ($($found.Length) y $($wanted.Length) bytes)"
        return
    }
    $script:checks++
    Write-Output "$What : $((Get-Item -LiteralPath $path).Length) bytes, los esperados"
}

function Get-MediaUri([string]$Name) {
    # \`" : PowerShell 5.1 se come las comillas de los argumentos si no van escapadas asi.
    $rows = & $adb -s $Serial shell "content query --uri content://media/external/file --projection _id:_data --where \`"_data LIKE '%/prodocs-pruebas/%'\`""
    $row = $rows | Where-Object { $_.EndsWith("/prodocs-pruebas/$Name") } | Select-Object -First 1
    if ($row -match '_id=(\d+)') { return "content://media/external/file/$($Matches[1])" }
    throw "Android no ha indexado $Name"
}

# Lo abre como lo haria otra app con "Abrir con", dando o no permiso para escribir.
function Open-With([string]$Name, [string]$Type, [switch]$Writable) {
    $grant = @('--grant-read-uri-permission')
    if ($Writable) { $grant += '--grant-write-uri-permission' }
    $since = Get-Since
    # Sin "-f": sustituiria los indicadores y quitaria el permiso.
    & $adb -s $Serial shell am start -W --activity-clear-task -a android.intent.action.VIEW -d (Get-MediaUri $Name) `
        -t $Type $grant -n $activity | Out-Null
    $lines = Wait-Log $since 'tabla preparada|vista preparada|no se puede abrir'
    $script:opened = $lines
    if (-not ($lines -match 'tabla preparada')) { throw "no se abre $Name como tabla ($($lines -join ' | '))" }
}

function Save-Table([string]$Name, [string]$Expected, [string]$What) {
    $since = Get-Since
    Tap $saveAt
    $lines = Wait-Log $since 'archivo guardado|no se puede guardar'
    if ($lines -match 'archivo guardado') { Test-Bytes $Name $Expected $What }
    else { $script:failures += "$What : no se ha guardado ($($lines -join ' | '))" }
}

$started = Get-Since
try {
    & $adb -s $Serial shell am force-stop $package
    & $adb -s $Serial shell mkdir -p $remoteDir
    Publish-File $turnos $turnosFile
    Publish-File $stock $stockFile
    Publish-File $locked $turnosFile

    # 1. Cuatro celdas del CSV: con "Listo" y con Intro.
    Open-With $turnos $csvType -Writable
    Save-Screen '1-abierto'
    Set-Cell $hoursAt 3 '9,25' 'horas'
    Set-Cell $shiftAt 5 'tarde' 'turno' -Enter
    Set-Cell $noteAt 11 'ok' 'nota'
    Set-Cell $shortAt 0 '5' 'fila-corta'
    # D3 esta en la columna de la nota y en la fila del turno.
    Set-Cell @($noteAt[0], $shiftAt[1]) 0 '2' 'dos-lineas'
    Start-Sleep -Seconds 1
    Save-Screen '2-sin-guardar'
    Save-Table $turnos $expectedTurnos 'guardar el CSV'
    Save-Screen '3-guardado'

    # 2. Se vuelve a abrir lo guardado: la misma tabla.
    & $adb -s $Serial shell am force-stop $package
    Open-With $turnos $csvType -Writable
    if ($opened -match 'hoja preparada: 6 filas x 5 columnas') { $checks++; Write-Output 'Volver a abrir: la misma tabla' }
    else { $failures += "volver a abrir: no es la misma tabla ($($opened -join ' | '))" }
    Save-Screen '4-reabierto'

    # 3. Un TSV en UTF-16.
    Open-With $stock $tsvType -Writable
    Set-Cell $stockAt 6 'verde' 'tsv'
    Save-Table $stock $expectedStock 'guardar el TSV'
    Save-Screen '5-tsv'

    # 4. "Abrir con" sin permiso para escribir: no se edita.
    Open-With $locked $csvType
    Tap $hoursAt 3
    Save-Screen '6-solo-lectura'
    if (Test-KeyboardShown) { $failures += 'sin permiso para escribir se abre el editor' }
    else { Test-Bytes $locked $turnosFile 'solo lectura' }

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
    & $adb -s $Serial shell am force-stop $package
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
