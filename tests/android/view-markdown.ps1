<#
Prueba la vista de Markdown en un emulador o en el movil, con la app ya instalada: abre con
"Abrir con" los archivos inventados de tests\fixtures, busca, pasa al texto, cambia una linea,
vuelve al formato, guarda y compara los bytes; y mide lo que tardan y ocupan dos grandes (1,5 MB
y casi el limite de 8 MB) y uno que lo pasa, que se ve como texto. Comprueba en logcat lo que ha
hecho; las capturas hay que mirarlas.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\view-markdown.ps1 `
      -Serial <serie> -Search x,y -Switch x,y -Line x,y -Done x,y -Save x,y [-OutDir <carpeta>]

-Search es la caja de busqueda; -Switch, el boton de arriba que pasa al texto (sin cambios sin
guardar); -Line, la primera linea del texto; -Done, "Listo" del editor; -Save, "Guardar".

Deja en OutDir (por defecto tests\android\out\view-markdown-<fecha-hora>) las capturas. El movil es
personal: no se borra su logcat, solo se toca y se captura con la app en primer plano y lo que se
sube se borra al acabar.

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [Parameter(Mandatory = $true)][string]$Search,
    [Parameter(Mandatory = $true)][string]$Switch,
    [Parameter(Mandatory = $true)][string]$Line,
    [Parameter(Mandatory = $true)][string]$Done,
    [Parameter(Mandatory = $true)][string]$Save,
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
$type = 'text/markdown'

function Get-Point([string]$Text) { $Text -split ',' | ForEach-Object { [int]$_.Trim() } }
$searchAt = Get-Point $Search
$switchAt = Get-Point $Switch
$lineAt = Get-Point $Line
$doneAt = Get-Point $Done
$saveAt = Get-Point $Save
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\view-markdown-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

if ("$(& $adb -s $Serial shell wm size)" -notmatch '(\d+)x(\d+)') { Write-Output 'FALLO: sin tamano de pantalla'; exit 1 }
$width, $height = [int]$Matches[1], [int]$Matches[2]
$midX = [int]($width / 2)

# Los archivos de la prueba, todos inventados.
$notes = 'notas-sinteticas.md'
Copy-Item -LiteralPath (Join-Path $root "tests\fixtures\documents\markdown\$notes") -Destination (Join-Path $local $notes)
$utf8 = New-Object System.Text.UTF8Encoding $false

# Secciones de unos 100 bytes cada una, hasta unos $Bytes.
function New-Big([string]$Name, [int]$Bytes) {
    $text = New-Object System.Text.StringBuilder
    $number = 0
    while ($text.Length -lt $Bytes) {
        $number++
        [void]$text.Append("## Apartado $number`n`nPersona $number, con **negrita** y ``codigo``.`n`n- uno`n- dos`n`n")
    }
    [IO.File]::WriteAllText((Join-Path $local $Name), $text.ToString(), $utf8)
}
$large = 'grande.md'
$huge = 'enorme.md'
$over = 'pasado.md'
New-Big $large 1500000
New-Big $huge 8300000
New-Big $over 8500000

$failures = @()
# Comprobaciones hechas: si no son todas, la prueba no vale aunque nada haya fallado.
$script:checks = 0
$expectedChecks = 11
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
    $found = $info -match 'TOTAL PSS:' | Select-Object -First 1
    if ($found -match 'TOTAL PSS:\s+(\d+)') { return "$([int]($Matches[1] / 1024)) MB" }
    return '?'
}

# Abre con "Abrir con", con permiso para escribir, y espera a que la app diga lo que se pide.
function Open-With([string]$Name, [string]$Expect) {
    $row = $script:rows | Where-Object { $_.EndsWith("/prodocs-pruebas/$Name") } | Select-Object -First 1
    if (-not $row -or $row -notmatch '_id=(\d+)') { $script:failures += "$Name : Android no lo ha indexado"; return $null }
    $uri = "content://media/external/file/$($Matches[1])"
    $since = Get-Since
    # Sin "-f": sustituiria los indicadores y quitaria el permiso.
    & $adb -s $Serial shell am start -W --activity-clear-task -a android.intent.action.VIEW -d $uri -t $type `
        --grant-read-uri-permission --grant-write-uri-permission -n $activity | Out-Null
    $lines = Wait-Log $since "$Expect|no se puede abrir"
    if (-not ($lines -match $Expect)) { $script:failures += "$Name : no llega '$Expect' ($($lines -join ' | '))"; return $null }
    return $lines
}

function Get-Match($Lines, [string]$Pattern) {
    $found = $Lines -match $Pattern | Select-Object -First 1
    if ($found -match $Pattern) { return $Matches[1] }
    return '?'
}

function Tap([int[]]$At, [int]$Seconds = 2) {
    Send-Input tap $At[0] $At[1]
    Start-Sleep -Seconds $Seconds
}

# Toca un boton y espera a la linea del registro que lo confirma.
function Tap-Expecting([int[]]$At, [string]$Expect, [string]$What, [int]$Seconds = 30) {
    $since = Get-Since
    Send-Input tap $At[0] $At[1]
    $lines = Wait-Log $since $Expect $Seconds
    if ($lines -match $Expect) { $script:checks++; Write-Output $What; return $lines }
    $script:failures += "$What : no llega '$Expect' ($($lines -join ' | '))"
    return $lines
}

function Search-For([string]$Text, [int]$Seconds = 30) {
    $since = Get-Since
    Tap $searchAt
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
    foreach ($name in $notes, $large, $huge, $over) {
        & $adb -s $Serial push (Join-Path $local $name) "$remoteDir/$name" 2>&1 | Out-Null
        & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/$name'" | Out-Null
    }
    # \`" : PowerShell 5.1 se come las comillas de los argumentos si no van escapadas asi.
    $script:rows = & $adb -s $Serial shell "content query --uri content://media/external/file --projection _id:_data --where \`"_data LIKE '%/prodocs-pruebas/%'\`""

    # 1. Se ve con su formato.
    $lines = Open-With $notes 'Markdown preparado'
    if ($lines) {
        $script:checks++
        Write-Output "Notas: $(Get-Match $lines 'Markdown preparado: (\d+) piezas') piezas en $(Get-Match $lines 'filas en (\d+) ms') ms"
        Save-Screen '1-notas'
        Send-Scroll 2
        Save-Screen '2-notas-abajo'

        # 2. Buscar deja los titulos, la cabecera de la tabla y la fila.
        $lines = Search-For 'berta'
        if ($lines -match 'en el documento: 4 filas') { $script:checks++; Write-Output 'Buscar: titulos, cabecera y la fila' }
        else { $failures += "buscar: se esperaban 4 filas ($($lines -join ' | '))" }
        Save-Screen '3-enfoque'
        $lines = Exit-Search
        if ($lines -match 'en el documento: todo') { $script:checks++; Write-Output 'Atras: vuelve todo' }
        else { $failures += "Atras no quita la busqueda ($($lines -join ' | '))" }

        # 3. El texto, se cambia una linea, Atras vuelve al formato y se guarda.
        $null = Tap-Expecting $switchAt 'Markdown: se ve el texto' 'Boton: se ve el texto'
        Save-Screen '4-texto'
        Tap $lineAt 3
        Send-Input text '%shoy'
        Start-Sleep -Seconds 1
        Tap $doneAt 2
        Save-Screen '5-texto-cambiado'
        $since = Get-Since
        Send-Input keyevent KEYCODE_BACK
        $lines = Wait-Log $since 'Markdown: se ve con formato' 15
        if ($lines -match 'Markdown: se ve con formato') { $script:checks++; Write-Output 'Atras: vuelve al formato, leido otra vez' }
        else { $failures += "Atras no vuelve al formato ($($lines -join ' | '))" }
        Save-Screen '6-formato-cambiado'
        $null = Tap-Expecting $saveAt 'archivo guardado' 'Guardar desde el formato'
        Save-Screen '7-guardado'
        $expected = [IO.File]::ReadAllText((Join-Path $local $notes), $utf8).Replace("# Notas de ejemplo", "# Notas de ejemplo hoy")
        $read = Join-Path $local 'leido.md'
        & $adb -s $Serial pull "$remoteDir/$notes" $read 2>&1 | Out-Null
        if ([Convert]::ToBase64String([IO.File]::ReadAllBytes($read)) -eq [Convert]::ToBase64String($utf8.GetBytes($expected))) {
            $script:checks++; Write-Output 'Guardado: solo cambia esa linea'
        }
        else { $failures += 'guardado: los bytes no son los esperados' }
    }

    # 4. Dos grandes: tiempo, memoria, desplazar, buscar y pasar al texto.
    foreach ($name in $large, $huge) {
        & $adb -s $Serial shell am force-stop $package
        $lines = Open-With $name 'Markdown preparado'
        if (-not $lines) { continue }
        $script:checks++
        Write-Output "$name : $((Get-Item -LiteralPath (Join-Path $local $name)).Length) bytes, leer $(Get-Match $lines 'bytes en (\d+) ms') ms, $(Get-Match $lines 'preparado: (\d+) piezas') piezas y $(Get-Match $lines 'y (\d+) filas') filas en $(Get-Match $lines 'filas en (\d+) ms') ms, memoria $(Get-Memory)"
        Send-Scroll 6
        Save-Screen "8-$($name -replace '\.md$', '')-desplazado"
        $lines = Search-For 'persona 1999' 60
        $times = @($lines -match 'en el documento: \d+ filas' | ForEach-Object { if ($_ -match 'en ([\d.]+) ms') { [double]$Matches[1] } })
        if ($times.Count -gt 0) {
            $script:checks++
            Write-Output "$name : la letra mas lenta $(($times | Measure-Object -Maximum).Maximum) ms, memoria $(Get-Memory)"
        }
        else { $failures += "$name : no busca ($($lines -join ' | '))" }
        Save-Screen "9-$($name -replace '\.md$', '')-enfoque"
    }

    # 5. Uno que pasa del limite se ve como texto y lo dice.
    & $adb -s $Serial shell am force-stop $package
    $lines = Open-With $over 'vista preparada'
    if ($lines) {
        $script:checks++
        Write-Output "Pasado del limite: como texto, $(Get-Match $lines 'vista preparada: (\d+) filas') filas en $(Get-Match $lines 'filas en (\d+) ms') ms, memoria $(Get-Memory)"
        Save-Screen '10-pasado'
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
