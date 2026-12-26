<#
Prueba la vista de imagen en un emulador o en el movil, con la app ya instalada: abre con "Abrir
con" imagenes inventadas (una foto de 4000 x 3000 guardada de lado, un PNG que se llama como un
texto, un GIF animado, una rota y una enorme), amplia y desplaza la foto, y despues la elige en el
selector. Comprueba en logcat lo que ha hecho la app y en las capturas que la foto se ve derecha
(cada cuarto es de su color); las capturas hay que mirarlas.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\view-image.ps1 `
      -Serial <serie> -Button x,y [-OutDir <carpeta>]

-Button son las coordenadas del boton "Abrir archivo" al volver del primer archivo (con
"Recientes" a la vista va abajo).

El movil tiene que estar de pie. Deja en OutDir (por defecto tests\android\out\view-image-<fecha-hora>)
las capturas. El movil es personal: no se borra su logcat, solo se toca y se captura con la app en
primer plano, del selector solo se lee donde estan los archivos de la prueba y lo que se sube se
borra al acabar.

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [Parameter(Mandatory = $true)][string]$Button,
    [string]$OutDir
)

$ErrorActionPreference = 'Continue'
# adb escribe y lee UTF-8; sin esto PowerShell 5.1 estropea las tildes.
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$sdk = $env:ANDROID_HOME
if (-not $sdk) { $sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk' }
$adb = Join-Path $sdk 'platform-tools\adb.exe'
. (Join-Path $PSScriptRoot 'input.ps1')
. (Join-Path $PSScriptRoot 'pinch.ps1')
Add-Type -AssemblyName System.Drawing
$package = 'app.prodocs'
$activity = "$package/.MainActivity"
$appPattern = [regex]::Escape($package) + '/'
$pickerPattern = 'documentsui'
$remoteDir = '/storage/emulated/0/Download/prodocs-pruebas'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path
$buttonX, $buttonY = $Button -split ',' | ForEach-Object { [int]$_.Trim() }

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\view-image-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

if ("$(& $adb -s $Serial shell wm size)" -notmatch '(\d+)x(\d+)') { Write-Output 'FALLO: sin tamano de pantalla'; exit 1 }
$width, $height = [int]$Matches[1], [int]$Matches[2]
$midX, $midY = [int]($width / 2), [int]($height / 2)

# Los archivos de la prueba, todos inventados. El nombre del PNG miente a proposito.
$fixtures = Join-Path $root 'tests\fixtures\images'
$photo = 'prodocs-foto.jpg'
$lying = 'prodocs-no-es-un-texto.txt'
$animated = 'prodocs-animada.gif'
$broken = 'prodocs-rota.png'
$huge = 'prodocs-enorme.png'
Copy-Item -LiteralPath (Join-Path $fixtures 'png\colores.png') -Destination (Join-Path $local $lying)
Copy-Item -LiteralPath (Join-Path $fixtures 'gif\animada.gif') -Destination (Join-Path $local $animated)
Copy-Item -LiteralPath (Join-Path $fixtures 'png\rota.png') -Destination (Join-Path $local $broken)
Copy-Item -LiteralPath (Join-Path $fixtures 'png\enorme.png') -Destination (Join-Path $local $huge)
Push-Location -LiteralPath $root
try { cargo run -q -p prodocs-tests --example image_fixtures -- foto (Join-Path $local $photo) | Out-Null }
finally { Pop-Location }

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
        return
    }
    & $adb -s $Serial shell screencap -p /sdcard/prodocs-screen.png
    & $adb -s $Serial pull /sdcard/prodocs-screen.png (Join-Path $OutDir "$Name.png") 2>&1 | Out-Null
    & $adb -s $Serial shell rm /sdcard/prodocs-screen.png
}

# Por cada color (rojo, verde y azul), cuantos puntos hay en la captura y donde cae su centro.
# Mira uno de cada 8 por lado y admite lo que se desvia un JPEG.
function Get-Colors([string]$Name) {
    $result = @{}
    foreach ($color in 'red', 'green', 'blue') { $result[$color] = @{ Count = 0; X = 0.0; Y = 0.0 } }
    $path = Join-Path $OutDir "$Name.png"
    if (-not (Test-Path -LiteralPath $path)) { return $result }
    $image = New-Object System.Drawing.Bitmap $path
    try {
        for ($y = 0; $y -lt $image.Height; $y += 8) {
            for ($x = 0; $x -lt $image.Width; $x += 8) {
                $pixel = $image.GetPixel($x, $y)
                $color = $null
                if ($pixel.R -gt 225 -and $pixel.G -lt 30 -and $pixel.B -lt 30) { $color = 'red' }
                elseif ($pixel.G -gt 225 -and $pixel.R -lt 30 -and $pixel.B -lt 30) { $color = 'green' }
                elseif ($pixel.B -gt 225 -and $pixel.R -lt 30 -and $pixel.G -lt 30) { $color = 'blue' }
                if ($color) {
                    $result[$color].Count++
                    $result[$color].X += $x
                    $result[$color].Y += $y
                }
            }
        }
    }
    finally { $image.Dispose() }
    foreach ($color in @($result.Keys)) {
        $found = $result[$color]
        if ($found.Count) { $found.X = $found.X / $found.Count; $found.Y = $found.Y / $found.Count }
    }
    return $result
}

# Derecha y entera: el rojo arriba a la izquierda, el verde a su derecha y el azul debajo, los
# tres del mismo tamano.
function Test-Upright([string]$Name) {
    $c = Get-Colors $Name
    $r, $g, $b = $c.red, $c.green, $c.blue
    if ($r.Count -lt 1000 -or $g.Count -lt 1000 -or $b.Count -lt 1000) { return $false }
    $tolerance = $width * 0.05
    return ($g.X -gt $r.X + $width * 0.3) -and ([Math]::Abs($g.Y - $r.Y) -lt $tolerance) -and
        ($b.Y -gt $r.Y + $width * 0.2) -and ([Math]::Abs($b.X - $r.X) -lt $tolerance)
}

function Get-Memory {
    $info = @(& $adb -s $Serial shell dumpsys meminfo $package)
    $line = $info -match 'TOTAL PSS:' | Select-Object -First 1
    if ($line -match 'TOTAL PSS:\s+(\d+)') { return "$([int]($Matches[1] / 1024)) MB" }
    return '?'
}

# Abre con "Abrir con" y espera a que la app diga lo que se pide. $null si no llega.
function Open-With([string]$Name, [string]$Mime, [string]$Expect) {
    $row = $script:rows | Where-Object { $_.EndsWith("/prodocs-pruebas/$Name") } | Select-Object -First 1
    if (-not $row -or $row -notmatch '_id=(\d+)') { $script:failures += "$Name : Android no lo ha indexado"; return $null }
    $uri = "content://media/external/file/$($Matches[1])"
    $since = Get-Since
    # Sin "-f": sustituiria los indicadores y quitaria el permiso de lectura.
    & $adb -s $Serial shell am start -W --activity-clear-task -a android.intent.action.VIEW -d $uri -t $Mime `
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

# Pellizca en el centro y espera a que la app diga la escala.
function Get-AfterPinch([int]$From, [int]$To) {
    $since = Get-Since
    Send-Pinch $midX $midY $From $To $width $height $OutDir
    return Wait-Log $since 'imagen al \d+ %' 20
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
                Send-Input tap $cx $cy
                Start-Sleep -Seconds 1
                return $true
            }
        }
        Start-Sleep -Seconds 1
    }
    return $false
}

# Elige el archivo. Lo que no sale en "Recientes" se busca en la carpeta de descargas.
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
    foreach ($name in $photo, $lying, $animated, $broken, $huge) {
        & $adb -s $Serial push (Join-Path $local $name) "$remoteDir/$name" 2>&1 | Out-Null
        & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/$name'" | Out-Null
    }
    # \`" : PowerShell 5.1 se come las comillas de los argumentos si no van escapadas asi.
    $script:rows = & $adb -s $Serial shell "content query --uri content://media/external/file --projection _id:_data --where \`"_data LIKE '%/prodocs-pruebas/%'\`""

    # 1. La foto guardada de lado se ve derecha.
    $lines = Open-With $photo 'image/jpeg' 'imagen preparada'
    if ($lines) {
        Save-Screen '1-foto'
        if (($lines -match 'imagen preparada: 4000 x 3000') -and (Test-Upright '1-foto')) {
            $script:checks++
            Write-Output "Foto con Abrir con: derecha, en $(Get-Match $lines 'a la vista .*, en (\d+) ms') ms, leer $(Get-Match $lines 'bytes en (\d+) ms') ms, memoria $(Get-Memory)"
        }
        else { $failures += "foto: no se ve derecha ($($lines -join ' | '))" }

        # 2. Separando dos dedos se amplia.
        $lines = Get-AfterPinch 200 700
        $zoom = [int](Get-Match $lines 'imagen al (\d+) %')
        Save-Screen '2-ampliada'
        if ($zoom -gt 150) { $script:checks++; Write-Output "Ampliar: $zoom %, memoria $(Get-Memory)" }
        else { $failures += "ampliar: $zoom % ($($lines -join ' | '))" }

        # 3. Con un dedo se desplaza: el rojo, que estaba arriba a la izquierda, se va.
        $before = (Get-Colors '2-ampliada').red.Count
        foreach ($swipe in 1..5) {
            Send-Input swipe ([int]($width * 0.85)) ([int]($height * 0.65)) ([int]($width * 0.1)) ([int]($height * 0.35)) 120
        }
        Start-Sleep -Seconds 2
        Save-Screen '3-desplazada'
        $after = Get-Colors '3-desplazada'
        if ($before -gt 500 -and $after.red.Count -lt $before / 4) {
            $script:checks++
            Write-Output 'Desplazar: se ve la otra esquina'
        }
        else { $failures += "desplazar: rojo $before antes y $($after.red.Count) despues" }

        # 4. Juntando los dedos vuelve a verse entera.
        $lines = Get-AfterPinch 900 150
        Save-Screen '4-entera'
        if (($lines -match 'imagen al 100 %') -and (Test-Upright '4-entera')) {
            $script:checks++
            Write-Output 'Reducir: vuelve a verse entera'
        }
        else { $failures += "reducir: no vuelve ($($lines -join ' | '))" }
    }

    # 5. Un PNG que se llama como un texto es un PNG.
    $lines = Open-With $lying 'text/plain' 'imagen preparada|vista preparada'
    if ($lines) {
        Save-Screen '5-nombre-que-miente'
        if ($lines -match 'imagen preparada: 60 x 40') { $script:checks++; Write-Output 'Nombre que miente: se ve la imagen' }
        else { $failures += "nombre que miente ($($lines -join ' | '))" }
    }

    # 6. Animada.
    $lines = Open-With $animated 'image/gif' 'imagen preparada|vista preparada'
    if ($lines) {
        Save-Screen '6-animada'
        if ($lines -match 'imagen preparada: 32 x 24') { $script:checks++; Write-Output 'Animada: se ve el primer fotograma (mirar que lo diga)' }
        else { $failures += "animada ($($lines -join ' | '))" }
    }

    # 7 y 8. Rota y enorme: como bytes.
    foreach ($case in @(@($broken, '7-rota'), @($huge, '8-enorme'))) {
        $lines = Open-With $case[0] 'image/png' 'imagen preparada|vista preparada'
        if ($lines) {
            Save-Screen $case[1]
            if ($lines -match 'vista preparada') { $script:checks++; Write-Output "$($case[1]): como bytes (mirar el aviso), memoria $(Get-Memory)" }
            else { $failures += "$($case[1]) ($($lines -join ' | '))" }
        }
    }

    # 9 y 10. Desde el selector: se elige, se ve derecha y Atras vuelve al inicio.
    & $adb -s $Serial shell am start -W --activity-clear-task -n $activity | Out-Null
    if (-not (Wait-Resumed $appPattern)) { throw 'la app no arranca' }
    Start-Sleep -Seconds 3
    Send-Input tap $buttonX $buttonY
    if (Wait-Resumed $pickerPattern) {
        $since = Get-Since
        if (Select-InPicker $photo) {
            $lines = Wait-Log $since 'imagen preparada|no se puede abrir'
            Save-Screen '9-del-selector'
            if (($lines -match 'imagen preparada: 4000 x 3000') -and (Test-Upright '9-del-selector')) {
                $script:checks++
                Write-Output 'Foto desde el selector: derecha'
            }
            else { $failures += "selector: no se ve derecha ($($lines -join ' | '))" }
            Send-Input keyevent KEYCODE_BACK
            Start-Sleep -Seconds 2
            Save-Screen '10-inicio'
            if ((Get-Resumed) -match $appPattern -and (Get-Colors '10-inicio').green.Count -eq 0) {
                $script:checks++
                Write-Output 'Atras: vuelve al inicio'
            }
            else { $failures += 'Atras no vuelve al inicio' }
        }
        else { $failures += 'selector: la foto no aparece' }
    }
    else { $failures += 'no se abre el selector (revisar -Button)' }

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
