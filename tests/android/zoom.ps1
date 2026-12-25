<#
Prueba ampliar y reducir la hoja con dos dedos en el movil o en un emulador, con la app ya
instalada: abre el cuadrante sintetico con "Abrir con" y lo pellizca. "adb input" no sabe mover
dos dedos, asi que crea con "uinput" una pantalla tactil virtual y mueve en ella los dedos, un
paso por fotograma. No necesita root y la pantalla virtual desaparece al acabar cada gesto. El
movil tiene que estar de pie.
No valen: "sendevent" en la pantalla de verdad (el movil no deja escribir en ella) ni el
"PinchZoom" de monkey (manda todos los pasos de golpe y la mitad del gesto se pierde antes de que
se reconozca).
Comprueba en logcat la escala en la que queda; las capturas hay que mirarlas.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\zoom.ps1 `
      -Serial <serie> [-Center x,y] [-OutDir <carpeta>]

-Center es un punto de la hoja; por defecto, el centro de la pantalla.

Deja en OutDir (por defecto tests\android\out\zoom-<fecha-hora>) las capturas. El movil es
personal: no se borra su logcat, solo se toca y se captura con la app en primer plano y lo que se
sube se borra al acabar.

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [string]$Center,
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

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\zoom-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path

if ("$(& $adb -s $Serial shell wm size)" -notmatch '(\d+)x(\d+)') { Write-Output 'FALLO: sin tamano de pantalla'; exit 1 }
$width, $height = [int]$Matches[1], [int]$Matches[2]
if ($Center) { $centerX, $centerY = $Center -split ',' | ForEach-Object { [int]$_.Trim() } }
else { $centerX, $centerY = [int]($width / 2), [int]($height / 2) }
$pinchScript = '/data/local/tmp/prodocs-pinch.json'

$failures = @()
# Comprobaciones hechas: si no son todas, la prueba no vale aunque nada haya fallado.
$script:checks = 0
$expectedChecks = 4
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

# Dos dedos en horizontal alrededor del centro, que pasan de estar a $From pixeles a $To.
function Send-Pinch([int]$From, [int]$To) {
    if ((Get-Resumed) -notmatch $appPattern) { throw 'ProDOCS no esta en primer plano: no se toca la pantalla' }
    $axis = {
        param($code, $maximum)
        @{ code = $code; info = @{ value = 0; minimum = 0; maximum = $maximum; fuzz = 0; flat = 0; resolution = 0 } }
    }
    $commands = @(
        @{
            id = 1; command = 'register'; name = 'ProDOCS test touch'; vid = 6353; pid = 11; bus = 'usb'
            configuration = @(
                @{ type = 'UI_SET_EVBIT'; data = @('EV_KEY', 'EV_ABS') }
                @{ type = 'UI_SET_KEYBIT'; data = @('BTN_TOUCH') }
                @{ type = 'UI_SET_ABSBIT'; data = @('ABS_MT_SLOT', 'ABS_MT_TRACKING_ID', 'ABS_MT_POSITION_X', 'ABS_MT_POSITION_Y') }
                @{ type = 'UI_SET_PROPBIT'; data = @('INPUT_PROP_DIRECT') }
            )
            abs_info = @(
                (& $axis 'ABS_MT_SLOT' 1), (& $axis 'ABS_MT_TRACKING_ID' 65535),
                (& $axis 'ABS_MT_POSITION_X' ($width - 1)), (& $axis 'ABS_MT_POSITION_Y' ($height - 1))
            )
        }
        # Lo que tarda Android en dar de alta la pantalla.
        @{ id = 1; command = 'delay'; duration = 1500 }
    )
    $inject = {
        param([object[]]$events)
        @{ id = 1; command = 'inject'; events = @($events) + @('EV_SYN', 'SYN_REPORT', 0) }
    }
    $fingers = {
        param($distance)
        foreach ($finger in 0, 1) {
            $side = if ($finger -eq 0) { -1 } else { 1 }
            'EV_ABS', 'ABS_MT_SLOT', $finger
            'EV_ABS', 'ABS_MT_POSITION_X', ([int]($centerX + $side * $distance / 2))
            'EV_ABS', 'ABS_MT_POSITION_Y', $centerY
        }
    }
    $down = @('EV_ABS', 'ABS_MT_SLOT', 0, 'EV_ABS', 'ABS_MT_TRACKING_ID', 1,
        'EV_ABS', 'ABS_MT_SLOT', 1, 'EV_ABS', 'ABS_MT_TRACKING_ID', 2) + @(& $fingers $From)
    $commands += & $inject ($down + @('EV_KEY', 'BTN_TOUCH', 1))
    $steps = 30
    foreach ($step in 1..$steps) {
        $commands += @{ id = 1; command = 'delay'; duration = 16 }
        $commands += & $inject @(& $fingers ($From + ($To - $From) * $step / $steps))
    }
    $commands += @{ id = 1; command = 'delay'; duration = 16 }
    $commands += & $inject @('EV_ABS', 'ABS_MT_SLOT', 0, 'EV_ABS', 'ABS_MT_TRACKING_ID', -1,
        'EV_ABS', 'ABS_MT_SLOT', 1, 'EV_ABS', 'ABS_MT_TRACKING_ID', -1, 'EV_KEY', 'BTN_TOUCH', 0)
    $commands += @{ id = 1; command = 'delay'; duration = 300 }

    $local = Join-Path $OutDir 'pinch.json'
    $json = $commands | ForEach-Object { ConvertTo-Json -InputObject $_ -Depth 6 -Compress }
    [IO.File]::WriteAllText($local, (($json -join "`n") + "`n"))
    & $adb -s $Serial push $local $pinchScript 2>&1 | Out-Null
    Remove-Item -LiteralPath $local
    $result = & $adb -s $Serial shell uinput $pinchScript 2>&1
    if ($LASTEXITCODE -ne 0 -or $result) { throw "uinput: $($result -join ' | ')" }
}

# Pellizca y devuelve la escala en la que dice la app que se queda, o $null.
function Get-ZoomAfter([int]$From, [int]$To) {
    $since = Get-Since
    Send-Pinch $From $To
    $lines = Wait-Log $since 'hoja al \d+ %' 15
    $found = $lines -match 'hoja al (\d+) %' | Select-Object -Last 1
    if ($found -match 'hoja al (\d+) %') { return [int]$Matches[1] }
    return $null
}

$started = Get-Since
try {
    & $adb -s $Serial shell am force-stop $package
    & $adb -s $Serial shell mkdir -p $remoteDir
    $roster = Join-Path $root 'tests\fixtures\data\xlsx\cuadrante-sintetico.xlsx'
    & $adb -s $Serial push $roster "$remoteDir/cuadrante-sintetico.xlsx" 2>&1 | Out-Null
    & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/cuadrante-sintetico.xlsx'" | Out-Null
    $rows = & $adb -s $Serial shell "content query --uri content://media/external/file --projection _id:_data --where \`"_data LIKE '%/prodocs-pruebas/%'\`""
    $row = $rows | Where-Object { $_.EndsWith('/prodocs-pruebas/cuadrante-sintetico.xlsx') } | Select-Object -First 1
    if (-not $row -or $row -notmatch '_id=(\d+)') { throw 'Android no ha indexado el cuadrante' }
    $uri = "content://media/external/file/$($Matches[1])"
    $since = Get-Since
    & $adb -s $Serial shell am start -W --activity-clear-task -a android.intent.action.VIEW -d $uri -t $xlsxType `
        --grant-read-uri-permission -n $activity | Out-Null
    if (-not ((Wait-Log $since 'libro preparado') -match 'libro preparado: 3 hojas')) { throw 'el cuadrante no se abre' }
    Save-Screen '1-al-100'

    # 1. Juntando mucho los dedos, al limite de abajo.
    $zoom = Get-ZoomAfter 800 200
    if ($zoom -eq 50) { $script:checks++; Write-Output 'Juntar los dedos: 50 %' }
    else { $failures += "juntar los dedos: se esperaba 50 % y es '$zoom'" }
    Save-Screen '2-al-50'

    # 2. Separandolos mucho, al limite de arriba.
    $zoom = Get-ZoomAfter 100 1000
    if ($zoom -eq 200) { $script:checks++; Write-Output 'Separar los dedos: 200 %' }
    else { $failures += "separar los dedos: se esperaba 200 % y es '$zoom'" }
    Save-Screen '3-al-200'

    # 3. Un poco: entre medias.
    $zoom = Get-ZoomAfter 800 560
    if ($zoom -gt 100 -and $zoom -lt 170) { $script:checks++; Write-Output "Juntar un poco: $zoom %" }
    else { $failures += "juntar un poco desde 200 %: es '$zoom'" }
    Save-Screen '4-en-medio'

    # 4. Despues, un solo dedo sigue desplazando y la app sigue en marcha.
    Send-Input swipe $centerX $centerY ([int]($centerX / 3)) ([int]($centerY * 0.8)) 300
    Start-Sleep -Seconds 2
    Save-Screen '5-desplazada'
    if ("$(& $adb -s $Serial shell pidof $package)".Trim() -and (Get-Resumed) -match $appPattern) { $script:checks++ }
    else { $failures += 'la app no sigue en marcha' }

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
    & $adb -s $Serial shell rm -rf $remoteDir $pinchScript
    foreach ($tag in @($savedTags.Keys)) {
        & $adb -s $Serial shell "setprop log.tag.$tag '$($savedTags[$tag])'"
    }
}

if ($checks -ne $expectedChecks) { $failures += "comprobaciones: $checks de $expectedChecks" }
Write-Output "Capturas: $OutDir"
if ($failures) {
    foreach ($failure in $failures) { Write-Output "FALLO: $failure" }
    exit 1
}
Write-Output 'OK'
exit 0
