<#
Prueba editar y guardar en un emulador o en el movil, con la app ya instalada: sube archivos
sinteticos, los abre, cambia lineas, guarda y compara byte a byte el archivo del telefono con lo
esperado. Tambien comprueba que sin permiso para escribir no se puede editar y nada cambia.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\edit-save.ps1 `
      -Serial <serie> -Button x,y -Line x,y -Done x,y -Save x,y -Delete x,y `
      -Keys "x,y x,y x,y" [-OutDir <carpeta>]

Coordenadas (en el AVD ProDOCS_API37, ver SKILLS.md):
  -Button  "Abrir archivo", en el inicio
  -Line    el centro de la primera fila de un archivo abierto
  -Done    "Listo", en el editor
  -Save    "Guardar", en el archivo con cambios
  -Delete  "Borrar linea", en el editor con el teclado puesto
  -Keys    las teclas x, y, z del teclado de Android en pantalla

Deja en OutDir (por defecto tests\android\out\edit-save-<fecha-hora>) las capturas. El movil es
personal: no se borra su logcat, solo se captura con la app en primer plano y lo que se sube se
borra al acabar.

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [Parameter(Mandatory = $true)][string]$Button,
    [Parameter(Mandatory = $true)][string]$Line,
    [Parameter(Mandatory = $true)][string]$Done,
    [Parameter(Mandatory = $true)][string]$Save,
    [Parameter(Mandatory = $true)][string]$Delete,
    [Parameter(Mandatory = $true)][string]$Keys,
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

function Get-Point([string]$Text) { $Text -split ',' | ForEach-Object { [int]$_.Trim() } }
$buttonAt = Get-Point $Button
$lineAt = Get-Point $Line
$doneAt = Get-Point $Done
$saveAt = Get-Point $Save
$deleteAt = Get-Point $Delete

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\edit-save-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

# Cada fila mide 20 dp.
$density = 160
if ("$(& $adb -s $Serial shell wm density)" -match '(\d+)\s*$') { $density = [int]$Matches[1] }
$pitch = 20 * $density / 160

# Las letras con tilde se escriben con su codigo para que el guion siga siendo ASCII.
$n = [char]0x00F1; $i = [char]0x00ED; $euro = [char]0x20AC
$utf8 = New-Object System.Text.UTF8Encoding $false
$ansi = [Text.Encoding]::GetEncoding(1252)

function Join-Bytes([byte[]]$Mark, [Text.Encoding]$Encoding, [string]$Text) {
    return [byte[]](@($Mark) + @($Encoding.GetBytes($Text)))
}
$bom8 = [byte[]](0xEF, 0xBB, 0xBF)
$bom16 = [byte[]](0xFF, 0xFE)

$failures = @()
# Comprobaciones hechas: si no son todas, la prueba no vale aunque nada haya fallado.
$checks = 0
$expectedChecks = 9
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
    $screen = Join-Path $OutDir "$Name.png"
    & $adb -s $Serial shell screencap -p /sdcard/prodocs-screen.png
    & $adb -s $Serial pull /sdcard/prodocs-screen.png $screen 2>&1 | Out-Null
    & $adb -s $Serial shell rm /sdcard/prodocs-screen.png
}

function Tap([int[]]$At, [int]$Seconds = 1) {
    & $adb -s $Serial shell input tap $At[0] $At[1]
    Start-Sleep -Seconds $Seconds
}

# Toca la fila (desde 1) y espera al editor con su teclado.
function Open-Line([int]$Row) {
    Tap @($lineAt[0], [int]($lineAt[1] + ($Row - 1) * $pitch)) 3
    if (-not (Test-KeyboardShown)) { $script:failures += "fila $Row : no se abre el editor" }
}

function Publish-File([string]$Name, [byte[]]$Bytes) {
    $path = Join-Path $local $Name
    [IO.File]::WriteAllBytes($path, $Bytes)
    & $adb -s $Serial push $path "$remoteDir/$Name" 2>&1 | Out-Null
    & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/$Name'" | Out-Null
}

# El archivo que hay ahora en el telefono es exactamente el esperado.
function Test-Content([string]$Name, [byte[]]$Expected, [string]$What) {
    $path = Join-Path $local "leido-$Name"
    Remove-Item -LiteralPath $path -ErrorAction SilentlyContinue
    & $adb -s $Serial pull "$remoteDir/$Name" $path 2>&1 | Out-Null
    if (-not (Test-Path -LiteralPath $path)) { $script:failures += "$What : no se puede leer $Name"; return }
    $found = [IO.File]::ReadAllBytes($path)
    if ([Convert]::ToBase64String($found) -ne [Convert]::ToBase64String($Expected)) {
        $hex = { param($b) ($b | ForEach-Object { '{0:X2}' -f $_ }) -join ' ' }
        $script:failures += "$What : esperado [$(& $hex $Expected)] y hay [$(& $hex $found)]"
        return
    }
    $script:checks++
    Write-Output "$What : $($found.Length) bytes, como se esperaba"
}

# Pulsa "Guardar", espera a que la app diga que ha escrito y compara el archivo.
function Save-AndCheck([string]$Name, [byte[]]$Expected, [string]$What) {
    $since = Get-Since
    Tap $saveAt
    $lines = Wait-Log $since 'archivo guardado|no se puede guardar'
    $done = $lines -match 'archivo guardado' | Select-Object -First 1
    if (-not $done) { $script:failures += "$What : no se ha guardado ($($lines -join ' | '))"; return }
    Write-Host ($done -replace '^.*?: ', '')
    Test-Content $Name $Expected $What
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
        -t text/plain $grant -n $activity | Out-Null
    $lines = Wait-Log $since 'vista preparada|no se puede abrir'
    if (-not ($lines -match 'vista preparada')) { throw "no se abre $Name ($($lines -join ' | '))" }
}

function Tap-InPicker([string[]]$Names, [int]$Attempts = 2) {
    foreach ($attempt in 1..$Attempts) {
        & $adb -s $Serial shell uiautomator dump /sdcard/prodocs-ui.xml | Out-Null
        $text = @(& $adb -s $Serial shell cat /sdcard/prodocs-ui.xml) -join "`n"
        & $adb -s $Serial shell rm -f /sdcard/prodocs-ui.xml
        foreach ($name in $Names) {
            try { $node = ([xml]$text).SelectSingleNode("//node[@text='$name' or @content-desc='$name']") }
            catch { $node = $null }
            if ($node -and $node.bounds -match '\[(\d+),(\d+)\]\[(\d+),(\d+)\]') {
                Tap @([int](([int]$Matches[1] + [int]$Matches[3]) / 2), [int](([int]$Matches[2] + [int]$Matches[4]) / 2))
                return $true
            }
        }
        Start-Sleep -Seconds 1
    }
    return $false
}

# Elige el archivo en el selector de Android, pasando por Descargas si no sale en "Recientes".
function Select-InPicker([string]$Name) {
    if (Tap-InPicker $Name) { return $true }
    if (-not (Tap-InPicker @('Show roots', "Mostrar ra$($i)ces"))) { return $false }
    if (-not (Tap-InPicker @('Downloads', 'Descargas'))) { return $false }
    if (Tap-InPicker $Name 1) { return $true }
    if (-not (Tap-InPicker 'prodocs-pruebas')) { return $false }
    return (Tap-InPicker $Name 3)
}

$mixed = 'prodocs-mezcla.txt'
$first = "A$($n)o se$($n)alado"; $second = "segunda l$($i)nea"
$wide = 'prodocs-utf16.txt'
$windows = 'prodocs-windows.txt'
$locked = 'prodocs-protegido.txt'
$picked = 'prodocs-elegido-editar.txt'
$typed = 'prodocs-teclado.txt'

$started = Get-Since
try {
    & $adb -s $Serial shell am force-stop $package
    & $adb -s $Serial shell mkdir -p $remoteDir
    Publish-File $mixed (Join-Bytes $bom8 $utf8 "$first`r`n$second`ntercera`r`ncuarta")
    Publish-File $wide (Join-Bytes $bom16 ([Text.Encoding]::Unicode) "Nombre;A$($n)o`r`nI$($n)aki;2026`r`n")
    Publish-File $windows (Join-Bytes @() $ansi "A$($n)o $([char]0x2013) 5 $euro`r`nfin`r`n")
    $lockedBytes = Join-Bytes @() $utf8 "no se toca`nni esto`n"
    Publish-File $locked $lockedBytes
    Publish-File $picked (Join-Bytes @() $utf8 "uno`ndos`n")
    Publish-File $typed (Join-Bytes @() $utf8 "hola `nfin`n")

    # 1. Escribir al final de una linea: solo cambia esa linea.
    Open-With $mixed -Writable
    Save-Screen '1-abierto'
    Open-Line 2
    & $adb -s $Serial shell input text XYZ
    Start-Sleep -Seconds 1
    Save-Screen '2-editor'
    Tap $doneAt 2
    Save-Screen '3-sin-guardar'
    Save-AndCheck $mixed (Join-Bytes $bom8 $utf8 "$first`r`n$($second)XYZ`ntercera`r`ncuarta") 'editar una linea'
    Save-Screen '4-guardado'

    # 2. Intro dentro del editor: linea nueva con el mismo fin que la editada.
    Open-Line 1
    & $adb -s $Serial shell input keyevent KEYCODE_ENTER
    & $adb -s $Serial shell input text nueva
    Start-Sleep -Seconds 1
    Tap $doneAt 2
    Save-AndCheck $mixed (Join-Bytes $bom8 $utf8 "$first`r`nnueva`r`n$($second)XYZ`ntercera`r`ncuarta") 'linea nueva'

    # 3. Borrar una linea: el archivo queda mas corto.
    Open-Line 4
    Save-Screen '5-borrar'
    Tap $deleteAt 2
    Save-AndCheck $mixed (Join-Bytes $bom8 $utf8 "$first`r`nnueva`r`n$($second)XYZ`ncuarta") 'borrar una linea'

    # 4. Atras en el editor no cambia nada y, sin cambios, no hay nada que guardar.
    Open-Line 1
    & $adb -s $Serial shell input text ZZZ
    Start-Sleep -Seconds 1
    # La primera pulsacion cierra el teclado y la segunda, el editor.
    foreach ($press in 1..2) { & $adb -s $Serial shell input keyevent KEYCODE_BACK; Start-Sleep -Seconds 2 }
    Save-Screen '6-atras'
    if ((Get-Resumed) -notmatch $appPattern) { $failures += 'Atras en el editor cierra la app' }
    elseif (Test-KeyboardShown) { $failures += 'Atras no cierra el editor' }
    else { $checks++; Write-Output 'Atras en el editor: no cambia nada' }

    # 5. UTF-16 y Windows-1252 se escriben como estaban.
    Open-With $wide -Writable
    Open-Line 2
    & $adb -s $Serial shell input text 7
    Start-Sleep -Seconds 1
    Tap $doneAt 2
    Save-AndCheck $wide (Join-Bytes $bom16 ([Text.Encoding]::Unicode) "Nombre;A$($n)o`r`nI$($n)aki;20267`r`n") 'UTF-16'

    Open-With $windows -Writable
    Open-Line 1
    & $adb -s $Serial shell input text ok
    Start-Sleep -Seconds 1
    Tap $doneAt 2
    Save-AndCheck $windows (Join-Bytes @() $ansi "A$($n)o $([char]0x2013) 5 $($euro)ok`r`nfin`r`n") 'Windows-1252'

    # Lo tecleado en el teclado de Android, sin espacio al final, llega al archivo. "input text"
    # no pasa por el teclado: manda teclas sueltas.
    Open-With $typed -Writable
    Open-Line 1
    foreach ($key in ($Keys.Trim() -split '\s+')) { Tap (Get-Point $key) 1 }
    Tap $doneAt 2
    Save-AndCheck $typed (Join-Bytes @() $utf8 "hola xyz`nfin`n") 'teclado en pantalla'

    # 6. "Abrir con" sin permiso para escribir: no se edita.
    Open-With $locked
    Tap @($lineAt[0], $lineAt[1]) 3
    Save-Screen '7-solo-lectura'
    if (Test-KeyboardShown) { $failures += 'sin permiso para escribir se abre el editor' }
    else { Test-Content $locked $lockedBytes 'solo lectura' }

    # 7. Elegido en el selector, que si deja escribir.
    & $adb -s $Serial shell am start -W --activity-clear-task -n $activity | Out-Null
    Start-Sleep -Seconds 2
    $since = Get-Since
    Tap $buttonAt 3
    if (-not (Select-InPicker $picked)) { $failures += 'el archivo no aparece en el selector' }
    else {
        $null = Wait-Log $since 'vista preparada'
        Open-Line 2
        & $adb -s $Serial shell input text tres
        Start-Sleep -Seconds 1
        Tap $doneAt 2
        Save-AndCheck $picked (Join-Bytes @() $utf8 "uno`ndostres`n") 'elegido en el selector'
        Save-Screen '8-elegido-guardado'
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
