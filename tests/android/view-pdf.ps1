<#
Prueba la vista de PDF en un emulador o en el movil, con la app ya instalada: abre con "Abrir con"
los PDF inventados de tests\fixtures, los recorre, los amplia con dos dedos, busca en ellos con la
lupa, abre uno con contrasena y mide lo que tarda y ocupa uno de 300 paginas.
Comprueba en logcat lo que ha hecho y en las capturas que cada pagina se ve (cada una lleva un
bloque de su color); las capturas hay que mirarlas.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\view-pdf.ps1 `
      -Serial <serie> -Lens x,y [-OutDir <carpeta>]

-Lens es el sitio de la lupa, arriba a la derecha (en ProDOCS_API37, 986,205; en el nubia,
1008,182).

El movil tiene que estar de pie. Deja en OutDir (por defecto tests\android\out\view-pdf-<fecha-hora>)
las capturas. El movil es personal: no se borra su logcat, solo se toca y se captura con la app en
primer plano y lo que se sube se borra al acabar.

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [Parameter(Mandatory = $true)][string]$Lens,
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
$package = 'app.prodocs'
$activity = "$package/.MainActivity"
$appPattern = [regex]::Escape($package) + '/'
$remoteDir = '/storage/emulated/0/Download/prodocs-pruebas'
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\view-pdf-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

if ("$(& $adb -s $Serial shell wm size)" -notmatch '(\d+)x(\d+)') { Write-Output 'FALLO: sin tamano de pantalla'; exit 1 }
$width, $height = [int]$Matches[1], [int]$Matches[2]
$midX, $midY = [int]($width / 2), [int]($height / 2)
$lensX, $lensY = $Lens -split ',' | ForEach-Object { [int]$_.Trim() }

# Los archivos de la prueba, todos inventados.
$fixtures = Join-Path $root 'tests\fixtures\documents\pdf'
$three = 'tres-paginas.pdf'
$locked = 'con-contrasena.pdf'
$large = 'grande.pdf'
$searchable = 'busqueda.pdf'
$textless = 'sin-texto.pdf'
foreach ($name in $three, $locked, $searchable, $textless) {
    Copy-Item -LiteralPath (Join-Path $fixtures $name) -Destination (Join-Path $local $name)
}
Push-Location -LiteralPath $root
try { cargo run -q -p prodocs-tests --example pdf_fixtures -- grande (Join-Path $local $large) | Out-Null }
finally { Pop-Location }

$failures = @()
# Comprobaciones hechas: si no son todas, la prueba no vale aunque nada haya fallado.
$script:checks = 0
$expectedChecks = 14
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

function Save-Screen([string]$Name) {
    if ((Get-Resumed) -notmatch $appPattern) {
        $script:failures += "$Name : la app no esta en primer plano"
        return
    }
    & $adb -s $Serial shell screencap -p /sdcard/prodocs-screen.png
    & $adb -s $Serial pull /sdcard/prodocs-screen.png (Join-Path $OutDir "$Name.png") 2>&1 | Out-Null
    & $adb -s $Serial shell rm /sdcard/prodocs-screen.png
}

# Cuantos puntos de una captura son exactamente de ese color (mirando uno de cada 8 por lado).
function Get-Pixels([string]$Name, [int]$R, [int]$G, [int]$B) {
    Add-Type -AssemblyName System.Drawing
    $path = Join-Path $OutDir "$Name.png"
    if (-not (Test-Path -LiteralPath $path)) { return 0 }
    $image = New-Object System.Drawing.Bitmap $path
    try {
        $count = 0
        for ($y = 0; $y -lt $image.Height; $y += 8) {
            for ($x = 0; $x -lt $image.Width; $x += 8) {
                $pixel = $image.GetPixel($x, $y)
                if ($pixel.R -eq $R -and $pixel.G -eq $G -and $pixel.B -eq $B) { $count++ }
            }
        }
        return $count
    }
    finally { $image.Dispose() }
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
    & $adb -s $Serial shell am start -W --activity-clear-task -a android.intent.action.VIEW -d $uri -t application/pdf `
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

# El tiempo mas largo de los dibujos de unas lineas del registro.
function Get-Slowest($Lines) {
    $times = @($Lines -match 'dibujada.* en \d+ ms' | ForEach-Object { if ($_ -match 'en (\d+) ms') { [int]$Matches[1] } })
    if ($times.Count -eq 0) { return '?' }
    return "$(($times | Measure-Object -Maximum).Maximum) ms ($($times.Count) dibujos)"
}

function Send-Scroll([int]$Times, [switch]$Down) {
    foreach ($swipe in 1..$Times) {
        if ($Down) { Send-Input swipe $midX ([int]($height * 0.3)) $midX ([int]($height * 0.8)) 120 }
        else { Send-Input swipe $midX ([int]($height * 0.8)) $midX ([int]($height * 0.3)) 120 }
    }
    Start-Sleep -Seconds 2
}

# Pellizca alrededor de (x, y) y espera a que la app diga la escala. Devuelve las lineas del
# registro desde entonces.
function Get-AfterPinch([int]$From, [int]$To, [string]$Expect, [int]$X = $midX, [int]$Y = $midY) {
    $since = Get-Since
    Send-Pinch $X $Y $From $To $width $height $OutDir
    Wait-Log $since $Expect 20 | Out-Null
    Start-Sleep -Seconds 1
    return @(& $adb -s $Serial logcat -d -v time -T $since -s ProDOCS:V)
}

# Lo oscuro de una captura por debajo de la barra de arriba y por encima del teclado.
function Get-Ink([string]$Name) {
    Add-Type -AssemblyName System.Drawing
    $path = Join-Path $OutDir "$Name.png"
    if (-not (Test-Path -LiteralPath $path)) { return 0 }
    $image = New-Object System.Drawing.Bitmap $path
    try {
        $count = 0
        for ($y = [int]($image.Height * 0.18); $y -lt [int]($image.Height * 0.55); $y += 4) {
            for ($x = 0; $x -lt $image.Width; $x += 4) {
                $pixel = $image.GetPixel($x, $y)
                if ($pixel.R -lt 90 -and $pixel.G -lt 90 -and $pixel.B -lt 90) { $count++ }
            }
        }
        return $count
    }
    finally { $image.Dispose() }
}

# Escribe en la caja ya abierta y espera a lo que la app diga de ello.
function Get-AfterTyping([string]$Words, [string]$Expect, [int]$Seconds = 90) {
    $since = Get-Since
    Send-Input text $Words
    return Wait-Log $since $Expect $Seconds
}

# Toca la lupa y da tiempo a que salga la caja con el teclado.
function Open-Search {
    Send-Input tap $lensX $lensY
    Start-Sleep -Seconds 2
}

# Atras, hasta que la app diga que se ha dejado de buscar: el primero puede quedarse el teclado.
function Close-Search {
    $since = Get-Since
    foreach ($try in 1..2) {
        Send-Input keyevent 4
        $lines = Wait-Log $since 'PDF b.squeda: fin' 6
        if ($lines -match 'PDF b.squeda: fin') { return $true }
    }
    return $false
}

$started = Get-Since
try {
    & $adb -s $Serial shell am force-stop $package
    & $adb -s $Serial shell mkdir -p $remoteDir
    foreach ($name in $three, $locked, $large, $searchable, $textless) {
        & $adb -s $Serial push (Join-Path $local $name) "$remoteDir/$name" 2>&1 | Out-Null
        & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/$name'" | Out-Null
    }
    # \`" : PowerShell 5.1 se come las comillas de los argumentos si no van escapadas asi.
    $script:rows = & $adb -s $Serial shell "content query --uri content://media/external/file --projection _id:_data --where \`"_data LIKE '%/prodocs-pruebas/%'\`""

    # 1. Se abre y se dibujan las paginas que se ven.
    $lines = Open-With $three 'gina 2 dibujada'
    if ($lines) {
        Save-Screen '1-tres-paginas'
        # La primera pagina lleva un bloque rojo y la segunda, uno azul.
        $red = Get-Pixels '1-tres-paginas' 255 0 0
        $blue = Get-Pixels '1-tres-paginas' 0 0 255
        if (($lines -match 'PDF preparado: 3 p') -and $red -gt 200 -and $blue -gt 100) {
            $script:checks++
            Write-Output "Tres paginas: preparado en $(Get-Match $lines 'ginas en (\d+) ms') ms, tipo $(Get-Match $lines 'tipo ([\w./+-]+)'), el dibujo mas lento $(Get-Slowest $lines)"
        }
        else { $failures += "tres paginas: no es lo esperado, rojo $red y azul $blue ($($lines -join ' | '))" }

        # 2. Al desplazarse hasta el final se ve la tercera, con su bloque verde. La app la dibuja
        # antes de que se vea, asi que el registro no dice nada al llegar.
        Send-Scroll 3
        Save-Screen '2-final'
        $green = Get-Pixels '2-final' 0 255 0
        if ($green -gt 100) { $script:checks++; Write-Output 'Desplazar: se ve la tercera pagina' }
        else { $failures += "desplazar: no se ve la tercera (verde $green)" }
        Send-Scroll 4 -Down

        # 3. Separando dos dedos sobre el titulo se amplia y se dibuja con detalle.
        $lines = Get-AfterPinch 200 700 'detalle' $midX ([int]($height * 0.19))
        $zoom = [int](Get-Match ($lines -match 'PDF al') 'PDF al (\d+) %')
        if ($zoom -gt 150 -and ($lines -match 'dibujada \(detalle\)')) {
            $script:checks++
            Write-Output "Ampliar: $zoom %, el detalle mas lento $(Get-Slowest ($lines -match 'detalle')), memoria $(Get-Memory)"
        }
        else { $failures += "ampliar: $zoom % ($($lines -join ' | '))" }
        Save-Screen '3-ampliada'

        # 4. Juntando los dedos vuelve al ancho de la pantalla y no menos.
        $lines = Get-AfterPinch 900 150 'PDF al 100 %'
        if ($lines -match 'PDF al 100 %') { $script:checks++; Write-Output 'Reducir: vuelve al 100 %' }
        else { $failures += "reducir: no vuelve al 100 % ($($lines -join ' | '))" }
        Save-Screen '4-al-100'
    }

    # 5. Con contrasena: se ve como bytes y dice por que.
    $lines = Open-With $locked 'vista preparada'
    if ($lines) { $script:checks++; Write-Output 'Con contrasena: se ve como bytes'; Save-Screen '5-contrasena' }

    # 6 a 8. Uno grande: tiempo, memoria, desplazar y ampliar.
    & $adb -s $Serial shell am force-stop $package
    $lines = Open-With $large 'gina 2 dibujada'
    if ($lines) {
        if ($lines -match 'PDF preparado: 300 p') {
            $script:checks++
            Write-Output "Grande: $((Get-Item -LiteralPath (Join-Path $local $large)).Length) bytes, leer $(Get-Match $lines 'bytes en (\d+) ms') ms, preparar $(Get-Match $lines 'ginas en (\d+) ms') ms, memoria $(Get-Memory)"
        }
        else { $failures += "grande: no es lo esperado ($($lines -join ' | '))" }
        Save-Screen '6-grande'
        $since = Get-Since
        Send-Scroll 25
        $lines = @(& $adb -s $Serial logcat -d -v time -T $since -s ProDOCS:V)
        $last = @($lines -match 'gina \d+ dibujada' | ForEach-Object { if ($_ -match 'gina (\d+) dibujada') { [int]$Matches[1] } } | Measure-Object -Maximum).Maximum
        if ($last -gt 10) {
            $script:checks++
            Write-Output "Grande desplazado hasta la pagina $last : el dibujo mas lento $(Get-Slowest $lines), memoria $(Get-Memory)"
        }
        else { $failures += "grande: no avanza ($last)" }
        Save-Screen '7-grande-desplazado'
        $lines = Get-AfterPinch 150 900 'detalle'
        $zoom = [int](Get-Match ($lines -match 'PDF al') 'PDF al (\d+) %')
        Send-Scroll 4
        if ($zoom -gt 150) {
            $script:checks++
            Write-Output "Grande al $zoom %: el dibujo mas lento $(Get-Slowest $lines), memoria $(Get-Memory)"
        }
        else { $failures += "grande: no se amplia ($zoom %)" }
        Save-Screen '8-grande-ampliado'
    }

    # 9 a 11. Buscar: lo que coincide, lo que no esta y volver.
    & $adb -s $Serial shell am force-stop $package
    $lines = Open-With $searchable 'gina 2 dibujada'
    if ($lines) {
        Save-Screen '9-antes-de-buscar'
        Open-Search
        $lines = Get-AfterTyping 'gloria' 'PDF b.squeda: [1-9]'
        if ($lines -match 'PDF b.squeda: [1-9]\d* franjas en 1 de 4 p') {
            Start-Sleep -Seconds 2
            Save-Screen '10-encontrado'
            $ink = Get-Ink '10-encontrado'
            if ($ink -gt 100) { $script:checks++; Write-Output 'Buscar: se ve solo lo que coincide de la pagina 1' }
            else { $failures += "buscar: no se ve nada escrito ($ink)" }
        }
        else { $failures += "buscar: no llega lo encontrado ($($lines -join ' | '))" }
        $lines = Get-AfterTyping 'zzz' 'PDF b.squeda: 0 franjas'
        if ($lines -match 'PDF b.squeda: 0 franjas en 0 de 4') {
            $script:checks++
            Write-Output 'Buscar lo que no esta: sin coincidencias'
            Save-Screen '11-sin-coincidencias'
        }
        else { $failures += "buscar lo que no esta ($($lines -join ' | '))" }
        if (Close-Search) {
            Start-Sleep -Seconds 2
            Save-Screen '12-de-vuelta'
            $script:checks++
            Write-Output 'Atras: vuelve a las paginas'
        }
        else { $failures += 'buscar: Atras no vuelve a las paginas' }
    }

    # 12. Un escaneo lo dice.
    & $adb -s $Serial shell am force-stop $package
    $lines = Open-With $textless 'gina 1 dibujada'
    if ($lines) {
        Open-Search
        $lines = Get-AfterTyping 'a' 'PDF b.squeda: 0 franjas'
        if ($lines -match 'PDF b.squeda: 0 franjas en 0 de 2 p.ginas, 2 sin texto') {
            $script:checks++
            Write-Output 'Sin texto: lo dice'
            Start-Sleep -Seconds 1
            Save-Screen '13-sin-texto'
        }
        else { $failures += "sin texto ($($lines -join ' | '))" }
    }

    # 13 y 14. En el grande: cuanto tarda en leerse y que se desplaza por lo encontrado.
    & $adb -s $Serial shell am force-stop $package
    $lines = Open-With $large 'gina 2 dibujada'
    if ($lines) {
        Open-Search
        $lines = Get-AfterTyping 'cuadrante' 'PDF b.squeda: \d+ franjas' 120
        if ($lines -match 'PDF b.squeda: \d+ franjas en 240 de 300 p') {
            $script:checks++
            Write-Output "Buscar en el grande: texto leido en $(Get-Match ($lines -match 'ginas le') 'en (\d+) ms') ms, memoria $(Get-Memory)"
            Start-Sleep -Seconds 2
            Save-Screen '14-grande-buscado'
            $since = Get-Since
            # Por encima del teclado, que sigue puesto.
            foreach ($swipe in 1..8) {
                Send-Input swipe $midX ([int]($height * 0.58)) $midX ([int]($height * 0.28)) 120
            }
            Start-Sleep -Seconds 2
            $lines = @(& $adb -s $Serial logcat -d -v time -T $since -s ProDOCS:V)
            if ($lines -match 'dibujada') {
                $script:checks++
                Write-Output "Desplazar lo encontrado: el dibujo mas lento $(Get-Slowest $lines), memoria $(Get-Memory)"
                Save-Screen '15-grande-buscado-desplazado'
            }
            else { $failures += 'buscar en el grande: al desplazar no se dibuja nada' }
        }
        else { $failures += "buscar en el grande ($($lines -join ' | '))" }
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
