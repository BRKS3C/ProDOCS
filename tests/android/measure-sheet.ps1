<#
Mide la hoja de ejemplo en el movil o en el emulador, ya con el APK instalado: arranque en frio,
memoria (en el inicio y con la hoja abierta) y fotogramas mientras se desplaza.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\measure-sheet.ps1 `
      -Serial <adb serial> -Menu x,y -Item x,y [-Runs 3] [-OutDir <carpeta>]

-Menu es el centro del boton del menu y -Item el de "Hoja de ejemplo", en pixeles (se sacan de
una captura). Los fotogramas salen de "dumpsys SurfaceFlinger --timestats", que ve lo que la
app pinta aunque no use las vistas de Android. El movil es personal: solo toca la app, y se
detiene si deja de estar en primer plano.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    # Como texto: con "powershell -File", "1032,183" llega entero y como numero seria 1032183.
    [Parameter(Mandatory = $true)][ValidatePattern('^\d+,\d+$')][string]$Menu,
    [Parameter(Mandatory = $true)][ValidatePattern('^\d+,\d+$')][string]$Item,
    [int]$Runs = 3,
    # Veces que se repite la tanda de gestos (para ver si la memoria deja de crecer).
    [int]$Rounds = 1,
    [string]$OutDir
)

$ErrorActionPreference = 'Continue'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$menuX, $menuY = $Menu -split ','
$itemX, $itemY = $Item -split ','

$sdk = $env:ANDROID_HOME
if (-not $sdk) { $sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk' }
$adb = Join-Path $sdk 'platform-tools\adb.exe'
$package = 'app.prodocs'
$activity = "$package/android.app.NativeActivity"
if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\medidas-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

function Invoke-Shell { & $adb -s $Serial shell @args }

function Assert-Foreground {
    $top = Invoke-Shell dumpsys activity activities
    if (-not ($top -match "ResumedActivity.*\s$([regex]::Escape($package))/")) {
        throw 'la app no esta en primer plano: no se toca nada mas'
    }
}

function Get-TotalPss {
    $line = Invoke-Shell dumpsys meminfo $package | Select-String -Pattern 'TOTAL PSS:\s*(\d+)' |
        Select-Object -First 1
    if (-not $line) { throw 'no se lee la memoria' }
    [int]$line.Matches[0].Groups[1].Value
}

$size = "$(Invoke-Shell wm size | Select-Object -Last 1)" -replace '^.*:\s*', ''
$width, $height = $size.Trim() -split 'x' | ForEach-Object { [int]$_ }
$middle = [int]($width / 2)
# Gestos con el dedo, rapidos, para que sigan con inercia: arriba, izquierda, derecha y abajo.
$up = @($middle, [int]($height * 0.75), $middle, [int]($height * 0.35))
$down = @($middle, [int]($height * 0.35), $middle, [int]($height * 0.75))
$left = @([int]($width * 0.85), $middle, [int]($width * 0.15), $middle)
$right = @([int]($width * 0.15), $middle, [int]($width * 0.85), $middle)
$gestures = @($up, $up, $up, $up, $up, $left, $left, $left, $right, $right, $down, $down, $down)

$results = @()
# Algunos moviles (nubia) traen el log silenciado: se activa la etiqueta y se deja como estaba.
$savedTag = "$(Invoke-Shell getprop log.tag.ProDOCS)".Trim()
Invoke-Shell setprop log.tag.ProDOCS VERBOSE
try {
foreach ($run in 1..$Runs) {
    Invoke-Shell input keyevent KEYCODE_WAKEUP | Out-Null
    Invoke-Shell am force-stop $package | Out-Null
    Start-Sleep -Seconds 2
    $start = Invoke-Shell am start -W -n $activity
    if (-not ($start -match 'LaunchState:\s*COLD')) { throw "no ha arrancado en frio: $($start -join ' ')" }
    $totalTime = [int]($start | Select-String -Pattern 'TotalTime:\s*(\d+)').Matches[0].Groups[1].Value
    Start-Sleep -Seconds 3
    Assert-Foreground
    $pssStart = Get-TotalPss

    $since = "$(Invoke-Shell date +%s)".Trim() + '.000'
    Invoke-Shell input tap $menuX $menuY | Out-Null
    Start-Sleep -Seconds 1
    Invoke-Shell input tap $itemX $itemY | Out-Null
    Start-Sleep -Seconds 3
    Assert-Foreground
    # La hoja tiene que estar abierta: si el toque falla, las medidas no valen.
    $loaded = & $adb -s $Serial logcat -d -T $since -s 'ProDOCS:*' | Select-String 'hoja de ejemplo'
    if (-not $loaded) { throw 'la hoja no se ha abierto: revisa -Menu y -Item' }
    $loadMs = [int]($loaded[-1].Line -replace '^.* en (\d+) ms.*$', '$1')
    $pssSheet = Get-TotalPss

    Invoke-Shell dumpsys SurfaceFlinger --timestats -clear -enable | Out-Null
    foreach ($g in @($gestures) * $Rounds) {
        Invoke-Shell input swipe $g[0] $g[1] $g[2] $g[3] 80 | Out-Null
        Start-Sleep -Milliseconds 400
        Assert-Foreground
    }
    Start-Sleep -Seconds 2
    $stats = Invoke-Shell dumpsys SurfaceFlinger --timestats -dump
    Invoke-Shell dumpsys SurfaceFlinger --timestats -disable | Out-Null
    $stats | Set-Content -LiteralPath (Join-Path $OutDir "timestats-$run.txt") -Encoding utf8
    Invoke-Shell screencap -p /sdcard/prodocs-screen.png | Out-Null
    & $adb -s $Serial pull /sdcard/prodocs-screen.png (Join-Path $OutDir "sheet-$run.png") 2>&1 | Out-Null
    Invoke-Shell rm /sdcard/prodocs-screen.png | Out-Null
    $pssAfter = Get-TotalPss

    $results += [pscustomobject]@{
        Repeticion     = $run
        ArranqueMs     = $totalTime
        CargaHojaMs    = $loadMs
        PssInicioKB    = $pssStart
        PssHojaKB      = $pssSheet
        PssTrasGestoKB = $pssAfter
    }
    Write-Output "Repeticion $run hecha"
}
}
finally {
    Invoke-Shell "setprop log.tag.ProDOCS '$savedTag'"
}
$results | Format-Table -AutoSize | Out-String | Write-Output
$results | Export-Csv -LiteralPath (Join-Path $OutDir 'medidas.csv') -NoTypeInformation -Encoding utf8
Write-Output "Fotogramas y capturas en: $OutDir"
