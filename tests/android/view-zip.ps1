<#
Prueba la vista de un ZIP en un emulador o en el movil, con la app ya instalada: abre con
"Abrir con" un ZIP inventado, busca un nombre, abre cada archivo de dentro (texto, tabla, Excel,
Word, PDF, imagen y otro ZIP) y vuelve con Atras; prueba uno con contrasena, uno enorme y uno
cortado, y mide lo que tardan y ocupan uno de 20.000 entradas y uno con un archivo de 50 MB.
Comprueba en logcat lo que ha hecho; las capturas hay que mirarlas.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\view-zip.ps1 `
      -Serial <serie> -Search x,y -Row x,y -Step <pixeles> [-OutDir <carpeta>]

-Search es la caja de busqueda; -Row, el centro de la primera fila de la lista; -Step, lo que va
de una fila a la siguiente.

Deja en OutDir (por defecto tests\android\out\view-zip-<fecha-hora>) las capturas. El movil es
personal: no se borra su logcat, solo se toca y se captura con la app en primer plano y lo que se
sube se borra al acabar.

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [Parameter(Mandatory = $true)][string]$Search,
    [Parameter(Mandatory = $true)][string]$Row,
    [Parameter(Mandatory = $true)][int]$Step,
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
$type = 'application/zip'

$searchAt = $Search -split ',' | ForEach-Object { [int]$_.Trim() }
$rowAt = $Row -split ',' | ForEach-Object { [int]$_.Trim() }
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path

if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\view-zip-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

# Los archivos de la prueba, todos inventados.
Add-Type -AssemblyName System.IO.Compression
$utf8 = New-Object System.Text.UTF8Encoding $false
$fixtures = Join-Path $root 'tests\fixtures'

function New-Zip([string]$Name, [scriptblock]$Fill) {
    $path = Join-Path $local $Name
    $file = [IO.File]::Create($path)
    $zip = New-Object IO.Compression.ZipArchive($file, [IO.Compression.ZipArchiveMode]::Create)
    try { & $Fill $zip }
    finally { $zip.Dispose(); $file.Dispose() }
    return $path
}

function Add-Bytes($Zip, [string]$Entry, [byte[]]$Bytes) {
    $out = $Zip.CreateEntry($Entry).Open()
    try { $out.Write($Bytes, 0, $Bytes.Length) }
    finally { $out.Dispose() }
}

function Add-Text($Zip, [string]$Entry, [string]$Text) { Add-Bytes $Zip $Entry $utf8.GetBytes($Text) }

function Add-Fixture($Zip, [string]$Entry, [string]$Path) {
    Add-Bytes $Zip $Entry ([IO.File]::ReadAllBytes((Join-Path $fixtures $Path)))
}

$inner = New-Zip 'dentro.zip' { param($zip) Add-Text $zip 'hondo.txt' "muy al fondo`n" }
$innerBytes = [IO.File]::ReadAllBytes($inner)
# En la raiz van primero por nombre y despues, las carpetas: el orden de la lista es el de abajo.
$sample = New-Zip 'prueba.zip' {
    param($zip)
    Add-Text $zip 'a-notas.txt' "hola mundo`nsegunda linea`n"
    Add-Fixture $zip 'b-informe.docx' 'documents\docx\informe-sintetico.docx'
    Add-Fixture $zip 'c-paginas.pdf' 'documents\pdf\tres-paginas.pdf'
    Add-Fixture $zip 'd-foto.png' 'images\png\grande.png'
    Add-Fixture $zip 'e-cuadrante.xlsx' 'data\xlsx\cuadrante-sintetico.xlsx'
    Add-Bytes $zip 'f-otro.zip' $innerBytes
    Add-Text $zip 'datos/turnos.csv' "Nombre;Turno`nBerta Prueba;manana`n"
    Add-Text $zip 'Fotos/verano/playa.txt' "arena`n"
}

# .NET no cifra: se marca como cifrada la unica entrada del directorio central.
$locked = New-Zip 'secreto.zip' { param($zip) Add-Text $zip 'secreto.txt' 'nada' }
$bytes = [IO.File]::ReadAllBytes($locked)
for ($at = 0; $at -lt $bytes.Length - 10; $at++) {
    if ($bytes[$at] -eq 0x50 -and $bytes[$at + 1] -eq 0x4B -and $bytes[$at + 2] -eq 1 -and $bytes[$at + 3] -eq 2) {
        $bytes[$at + 8] = $bytes[$at + 8] -bor 1
    }
}
[IO.File]::WriteAllBytes($locked, $bytes)

$bomb = New-Zip 'bomba.zip' {
    param($zip)
    $out = $zip.CreateEntry('bomba.txt').Open()
    try {
        $block = New-Object byte[] (1MB)
        for ($n = 0; $n -lt 300; $n++) { $out.Write($block, 0, $block.Length) }
    }
    finally { $out.Dispose() }
}

$broken = Join-Path $local 'cortado.zip'
$whole = [IO.File]::ReadAllBytes($sample)
[IO.File]::WriteAllBytes($broken, $whole[0..([int]($whole.Length / 2))])

$many = New-Zip 'muchos.zip' {
    param($zip)
    for ($n = 0; $n -lt 20000; $n++) { Add-Text $zip ("carpeta/persona-{0:d5}.txt" -f $n) "$n`n" }
}

$big = New-Zip 'gordo.zip' {
    param($zip)
    $out = $zip.CreateEntry('grande.txt').Open()
    try {
        $line = $utf8.GetBytes(("linea de un archivo grande de prueba " * 2) + "`n")
        for ($n = 0; $n -lt 700000; $n++) { $out.Write($line, 0, $line.Length) }
    }
    finally { $out.Dispose() }
}

$failures = @()
# Comprobaciones hechas: si no son todas, la prueba no vale aunque nada haya fallado.
$script:checks = 0
$expectedChecks = 17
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

# Abre con "Abrir con" y espera a que la app diga lo que se pide.
function Open-With([string]$Name, [string]$Expect) {
    $found = $script:rows | Where-Object { $_.EndsWith("/prodocs-pruebas/$Name") } | Select-Object -First 1
    if (-not $found -or $found -notmatch '_id=(\d+)') { $script:failures += "$Name : Android no lo ha indexado"; return $null }
    $uri = "content://media/external/file/$($Matches[1])"
    $since = Get-Since
    & $adb -s $Serial shell am start -W --activity-clear-task -a android.intent.action.VIEW -d $uri -t $type `
        --grant-read-uri-permission -n $activity | Out-Null
    $lines = Wait-Log $since "$Expect|no se puede abrir"
    if (-not ($lines -match $Expect)) { $script:failures += "$Name : no llega '$Expect' ($($lines -join ' | '))"; return $null }
    return $lines
}

function Get-Match($Lines, [string]$Pattern) {
    $found = $Lines -match $Pattern | Select-Object -First 1
    if ($found -match $Pattern) { return $Matches[1] }
    return '?'
}

# Toca la fila que hace $Index de la lista y espera a la linea del registro. $Down es lo que un
# aviso encima de la lista la empuja.
function Open-Row([int]$Index, [string]$Expect, [string]$What, [int]$Seconds = 60, [int]$Down = 0) {
    $since = Get-Since
    Send-Input tap $rowAt[0] ($rowAt[1] + $Index * $Step + $Down)
    $lines = Wait-Log $since $Expect $Seconds
    if ($lines -match $Expect) { $script:checks++; Write-Host $What; return $lines }
    $script:failures += "$What : no llega '$Expect' ($($lines -join ' | '))"
    return $lines
}

function Send-Back([int]$Seconds = 2) {
    Send-Input keyevent KEYCODE_BACK
    Start-Sleep -Seconds $Seconds
}

$started = Get-Since
try {
    & $adb -s $Serial shell am force-stop $package
    & $adb -s $Serial shell mkdir -p $remoteDir
    foreach ($path in $sample, $locked, $bomb, $broken, $many, $big) {
        $name = Split-Path $path -Leaf
        & $adb -s $Serial push $path "$remoteDir/$name" 2>&1 | Out-Null
        & $adb -s $Serial shell "content call --uri content://media --method scan_file --arg '$remoteDir/$name'" | Out-Null
    }
    # \`" : PowerShell 5.1 se come las comillas de los argumentos si no van escapadas asi.
    $script:rows = & $adb -s $Serial shell "content query --uri content://media/external/file --projection _id:_data --where \`"_data LIKE '%/prodocs-pruebas/%'\`""

    # 1. La lista, la busqueda y cada archivo de dentro.
    $lines = Open-With 'prueba.zip' 'ZIP preparado: 8 entradas'
    if ($lines) {
        $script:checks++
        Write-Output "Lista: en $(Get-Match $lines 'entradas en (\d+) ms') ms"
        Save-Screen '1-lista'

        $since = Get-Since
        Send-Input tap $searchAt[0] $searchAt[1]
        Start-Sleep -Seconds 2
        Send-Input text 'playa'
        $lines = Wait-Log $since 'en el ZIP: 1 entradas' 30
        if ($lines -match 'en el ZIP: 1 entradas') { $script:checks++; Write-Output 'Buscar: solo playa.txt' }
        else { $failures += "buscar: no queda una ($($lines -join ' | '))" }
        Save-Screen '2-busqueda'
        $lines = Open-Row 0 'entrada del ZIP sacada' 'Abrir lo encontrado'
        Save-Screen '3-playa'
        Send-Back
        Save-Screen '4-vuelta-con-busqueda'
        # Atras quita la busqueda (si el teclado sigue puesto, el primero solo lo cierra).
        $since = Get-Since
        Send-Back 1
        if (-not ((Wait-Log $since 'en el ZIP: 8 entradas' 6) -match 'en el ZIP: 8 entradas')) { Send-Back }
        Save-Screen '5-sin-busqueda'

        $names = 'texto', 'word', 'pdf', 'imagen', 'excel'
        for ($index = 0; $index -lt $names.Count; $index++) {
            $lines = Open-Row $index 'entrada del ZIP sacada' "Abrir $($names[$index])"
            Start-Sleep -Seconds 2
            Save-Screen "6-$($index)-$($names[$index])"
            Send-Back 3
        }

        # Tocar una linea de dentro dice que solo se puede ver.
        $null = Open-Row 0 'entrada del ZIP sacada' 'Abrir texto para tocarlo'
        $since = Get-Since
        Send-Input tap $rowAt[0] $rowAt[1]
        $lines = Wait-Log $since 'de solo lectura' 15
        if ($lines -match 'de solo lectura') { $script:checks++; Write-Output 'Tocar una linea: solo lectura' }
        else { $failures += "tocar linea: no dice nada ($($lines -join ' | '))" }
        Save-Screen '7-aviso-linea'
        Send-Back
        Send-Back

        # Un ZIP dentro de otro: se ve su lista y Atras sube.
        $lines = Open-Row 5 'entrada del ZIP sacada' 'Abrir el ZIP de dentro'
        Save-Screen '8-zip-dentro'
        Send-Back
        Save-Screen '9-vuelta-al-de-fuera'
    }

    # 2. Con contrasena, enorme y cortado.
    $lines = Open-With 'secreto.zip' 'ZIP preparado: 1 entradas'
    if ($lines) {
        $lines = Open-Row 0 'no se puede sacar del ZIP: Encrypted' 'Con contrasena: lo dice' -Down ([int]($Step * 0.6))
        Save-Screen '10-contrasena'
    }
    $lines = Open-With 'bomba.zip' 'ZIP preparado: 1 entradas'
    if ($lines) {
        $lines = Open-Row 0 'no se puede sacar del ZIP: TooLarge' 'Enorme: lo dice'
        Write-Output "Enorme: memoria $(Get-Memory)"
        Save-Screen '11-enorme'
    }
    $lines = Open-With 'cortado.zip' 'vista preparada'
    if ($lines) { $script:checks++; Write-Output 'Cortado: se ve como bytes'; Save-Screen '12-cortado' }

    # 3. 20.000 entradas y un archivo de 50 MB.
    & $adb -s $Serial shell am force-stop $package
    $lines = Open-With 'muchos.zip' 'ZIP preparado: 20000 entradas'
    if ($lines) {
        $script:checks++
        Write-Output "20.000: en $(Get-Match $lines 'entradas en (\d+) ms') ms, memoria $(Get-Memory)"
        Save-Screen '13-muchos'
        $since = Get-Since
        Send-Input tap $searchAt[0] $searchAt[1]
        Start-Sleep -Seconds 2
        Send-Input text 'persona-19999'
        $lines = Wait-Log $since 'en el ZIP: 1 entradas' 60
        $times = @($lines -match 'en el ZIP: \d+ entradas' | ForEach-Object { if ($_ -match 'en ([\d.]+) ms') { [double]$Matches[1] } })
        if ($times.Count -gt 0) {
            $script:checks++
            Write-Output "20.000: la letra mas lenta $(($times | Measure-Object -Maximum).Maximum) ms, memoria $(Get-Memory)"
        }
        else { $failures += "20.000: no busca ($($lines -join ' | '))" }
        Save-Screen '14-muchos-busqueda'
    }
    & $adb -s $Serial shell am force-stop $package
    $lines = Open-With 'gordo.zip' 'ZIP preparado: 1 entradas'
    if ($lines) {
        $lines = Open-Row 0 'entrada del ZIP sacada' 'Sacar 50 MB' 120
        Start-Sleep -Seconds 3
        Write-Output "50 MB: $(Get-Match $lines 'sacada: (\d+) bytes') bytes en $(Get-Match $lines 'bytes en (\d+) ms') ms, memoria $(Get-Memory)"
        Save-Screen '15-grande'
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
