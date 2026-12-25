<#
Prueba editar y guardar celdas de Excel en un emulador o en el movil, con la app ya instalada:
abre el cuadrante sintetico, cambia dos celdas, guarda y compara el archivo del telefono con lo
que da la logica en el PC: cada parte dice lo mismo y las no tocadas conservan sus bytes. Lo
vuelve a abrir, y tambien comprueba que una formula y un archivo sin permiso para escribir no se
editan.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\edit-xlsx.ps1 `
      -Serial <serie> -CellOne x,y -CellTwo x,y -Done x,y -Save x,y -Total x,y [-OutDir <carpeta>]

Coordenadas (ver SKILLS.md):
  -CellOne  la celda B3 del cuadrante recien abierto (entrada del primer dia)
  -CellTwo  la celda B5 (horas del primer dia)
  -Done     "Listo", en el editor
  -Save     "Guardar", en el libro con cambios
  -Total    la celda AH5, con la hoja desplazada hasta el final a la derecha

Deja en OutDir (por defecto tests\android\out\edit-xlsx-<fecha-hora>) las capturas, que hay que
mirar. El movil es personal: no se borra su logcat, solo se toca y se captura con la app en primer
plano y lo que se sube se borra al acabar.

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [Parameter(Mandatory = $true)][string]$CellOne,
    [Parameter(Mandatory = $true)][string]$CellTwo,
    [Parameter(Mandatory = $true)][string]$Done,
    [Parameter(Mandatory = $true)][string]$Save,
    [Parameter(Mandatory = $true)][string]$Total,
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
$xlsxType = 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path

function Get-Point([string]$Text) { $Text -split ',' | ForEach-Object { [int]$_.Trim() } }
$oneAt = Get-Point $CellOne
$twoAt = Get-Point $CellTwo
$doneAt = Get-Point $Done
$saveAt = Get-Point $Save
$totalAt = Get-Point $Total

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\edit-xlsx-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

# Los archivos de la prueba, todos inventados. El esperado lo calcula la logica en el PC.
$name = 'cuadrante-editar.xlsx'
$lockedName = 'cuadrante-protegido.xlsx'
$roster = Join-Path $root 'tests\fixtures\data\xlsx\cuadrante-sintetico.xlsx'
$expected = Join-Path $local 'esperado.xlsx'
Push-Location $root
try { & cargo run --quiet -p prodocs-tests --example xlsx_fixtures -- cambiar $roster $expected B3=9:30 B5=6:00 }
finally { Pop-Location }
if (-not (Test-Path -LiteralPath $expected)) { Write-Output 'FALLO: no se ha generado lo esperado'; exit 1 }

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

# Toca una celda, borra lo que tiene (el cursor esta al final) y escribe.
function Set-Cell([int[]]$At, [int]$Length, [string]$Text) {
    Tap $At 3
    if (-not (Test-KeyboardShown)) { $script:failures += "$Text : no se abre el editor"; return $false }
    foreach ($key in 1..$Length) { Send-Input keyevent KEYCODE_DEL }
    Send-Input text $Text
    Start-Sleep -Seconds 1
    return $true
}

function Publish-File([string]$Name, [string]$Path) {
    & $adb -s $Serial push $Path "$remoteDir/$Name" 2>&1 | Out-Null
    & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/$Name'" | Out-Null
}

# Trae el archivo que hay ahora en el telefono; $null si no se puede.
function Get-Remote([string]$Name, [string]$What) {
    $path = Join-Path $local "leido-$Name"
    Remove-Item -LiteralPath $path -ErrorAction SilentlyContinue
    & $adb -s $Serial pull "$remoteDir/$Name" $path 2>&1 | Out-Null
    if (Test-Path -LiteralPath $path) { return $path }
    $script:failures += "$What : no se puede leer $Name"
    return $null
}

# Lo guardado es lo que da la logica (ver "-- comprobar" en tests\examples\xlsx_fixtures.rs).
function Test-Saved([string]$Name, [string]$Expected, [string]$What) {
    $path = Get-Remote $Name $What
    if (-not $path) { return }
    Push-Location $root
    try { $said = & cargo run --quiet -p prodocs-tests --example xlsx_fixtures -- comprobar $roster $Expected $path }
    finally { Pop-Location }
    if ($LASTEXITCODE -ne 0) { $script:failures += "$What : $said"; return }
    $script:checks++
    Write-Output "$What : $((Get-Item -LiteralPath $path).Length) bytes, $said"
}

# El archivo del telefono sigue byte a byte como estaba.
function Test-Untouched([string]$Name, [string]$Original, [string]$What) {
    $path = Get-Remote $Name $What
    if (-not $path) { return }
    if ((Get-FileHash -LiteralPath $path).Hash -ne (Get-FileHash -LiteralPath $Original).Hash) {
        $script:failures += "$What : el archivo ha cambiado"
        return
    }
    $script:checks++
    Write-Output "$What : no ha cambiado"
}

function Get-MediaUri([string]$Name) {
    # \`" : PowerShell 5.1 se come las comillas de los argumentos si no van escapadas asi.
    $rows = & $adb -s $Serial shell "content query --uri content://media/external/file --projection _id:_data --where \`"_data LIKE '%/prodocs-pruebas/%'\`""
    $row = $rows | Where-Object { $_.EndsWith("/prodocs-pruebas/$Name") } | Select-Object -First 1
    if ($row -match '_id=(\d+)') { return "content://media/external/file/$($Matches[1])" }
    throw "Android no ha indexado $Name"
}

# Lo abre como lo haria otra app con "Abrir con", dando o no permiso para escribir.
function Open-With([string]$Name, [switch]$Writable) {
    $grant = @('--grant-read-uri-permission')
    if ($Writable) { $grant += '--grant-write-uri-permission' }
    $since = Get-Since
    # Sin "-f": sustituiria los indicadores y quitaria el permiso.
    & $adb -s $Serial shell am start -W --activity-clear-task -a android.intent.action.VIEW -d (Get-MediaUri $Name) `
        -t $xlsxType $grant -n $activity | Out-Null
    $lines = Wait-Log $since 'libro preparado|no se puede abrir'
    if (-not ($lines -match 'libro preparado')) { throw "no se abre $Name ($($lines -join ' | '))" }
}

$started = Get-Since
try {
    & $adb -s $Serial shell am force-stop $package
    & $adb -s $Serial shell mkdir -p $remoteDir
    Publish-File $name $roster
    Publish-File $lockedName $roster

    # 1. Dos celdas: la primera con "Listo" y la segunda con Intro.
    Open-With $name -Writable
    Save-Screen '1-abierto'
    if (Set-Cell $oneAt 4 '9:30') {
        Save-Screen '2-editor'
        $since = Get-Since
        Tap $doneAt 2
        if ((Wait-Log $since 'cambio en el libro') -match 'cambio en el libro') {
            $script:checks++
            Write-Output 'Listo: la celda cambia'
        }
        else { $failures += 'Listo no cambia la celda' }
    }
    if (Set-Cell $twoAt 4 '6:00') {
        $since = Get-Since
        Send-Input keyevent KEYCODE_ENTER
        $lines = Wait-Log $since 'cambio en el libro'
        if ($lines -match 'cambio en el libro') {
            $script:checks++
            Write-Output "Intro: $("$($lines -match 'cambio en el libro' | Select-Object -First 1)" -replace '^.*?: ', '')"
        }
        else { $failures += 'Intro no cambia la celda' }
    }
    Start-Sleep -Seconds 1
    Save-Screen '3-sin-guardar'

    $since = Get-Since
    Tap $saveAt
    $lines = Wait-Log $since 'archivo guardado|no se puede guardar'
    if ($lines -match 'archivo guardado') { Test-Saved $name $expected 'guardar dos celdas' }
    else { $failures += "no se ha guardado ($($lines -join ' | '))" }
    Save-Screen '4-guardado'

    # 2. Se vuelve a abrir: el total del mes ya es el nuevo. Su celda tiene formula.
    & $adb -s $Serial shell am force-stop $package
    Open-With $name -Writable
    foreach ($swipe in 1..8) { Send-Input swipe 900 1000 100 1000 100 }
    Start-Sleep -Seconds 3
    Save-Screen '5-total'
    Tap $totalAt 2
    Save-Screen '6-formula'
    if (Test-KeyboardShown) { $failures += 'una formula se edita' }
    else { $checks++; Write-Output 'Formula: no se edita (mirar la captura 6)' }
    # Atras cierra el aviso y la app sigue.
    Send-Input keyevent KEYCODE_BACK
    Start-Sleep -Seconds 2
    Save-Screen '7-sin-aviso'
    if ((Get-Resumed) -match $appPattern) { $checks++; Write-Output 'Atras cierra el aviso' }
    else { $failures += 'Atras en el aviso sale de la app' }

    # 3. "Abrir con" sin permiso para escribir: no se edita.
    Open-With $lockedName
    Tap $oneAt 3
    Save-Screen '8-solo-lectura'
    if (Test-KeyboardShown) { $failures += 'sin permiso para escribir se abre el editor' }
    else { Test-Untouched $lockedName $roster 'solo lectura' }

    if (-not "$(& $adb -s $Serial shell pidof $package)".Trim()) { $failures += 'la app no esta en marcha' }
    else { $checks++ }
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
