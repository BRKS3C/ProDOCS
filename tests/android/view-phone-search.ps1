<#
Prueba "Buscar en todo el telefono" en un emulador o en el movil, con la app ya instalada: sin
permiso ensena el boton y explica para que es; con el, encuentra archivos inventados (y reales,
si se dan) por su nombre y por su extension, abre cada uno, edita y guarda uno, lo vuelve a abrir
desde "Recientes" y ve los que aparecen al volver a la app. Comprueba en logcat lo que ha hecho;
las capturas hay que mirarlas.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tests\android\view-phone-search.ps1 `
      -Serial <serie> -Search x,y -Clear x,y -Offer x,y -Continue x,y -Row x,y `
      -Line x,y -Done x,y -Save x,y [-RealDir <carpeta>] [-OutDir <carpeta>]

  -Search    la caja de busqueda, en el inicio
  -Clear     la X que la borra
  -Offer     "Buscar en todo el telefono"
  -Continue  "Continuar", en el aviso que explica el permiso
  -Row       el centro del primer resultado de "En el telefono", sin recientes encima
  -Line      el centro de la primera fila de un archivo abierto
  -Done      "Listo", en el editor
  -Save      "Guardar", en el archivo con cambios
  -RealDir   una carpeta con archivos reales, cada uno en su subcarpeta

El movil es personal: los archivos de la prueba van a Download/prodocs-pruebas con nombres
"prodocs-prueba-...", solo se busca eso y solo se captura con esa busqueda puesta, para no
recoger los suyos; ningun nombre va a logcat, el permiso se deja como estaba y lo que se sube se
borra al acabar. Lo que se abre queda en "Recientes" de la app, como al abrirlo a mano. En un
emulador, la app se borra antes para empezar de cero.

Sale con 1 si no se hacen todas las comprobaciones o si alguna falla.
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Serial,
    [Parameter(Mandatory = $true)][string]$Search,
    [Parameter(Mandatory = $true)][string]$Clear,
    [Parameter(Mandatory = $true)][string]$Offer,
    [Parameter(Mandatory = $true)][string]$Continue,
    [Parameter(Mandatory = $true)][string]$Row,
    [Parameter(Mandatory = $true)][string]$Line,
    [Parameter(Mandatory = $true)][string]$Done,
    [Parameter(Mandatory = $true)][string]$Save,
    [string]$RealDir,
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
$emulator = $Serial -like 'emulator-*'

function Get-Point([string]$Text) { $Text -split ',' | ForEach-Object { [int]$_.Trim() } }
$searchAt = Get-Point $Search
$clearAt = Get-Point $Clear
$offerAt = Get-Point $Offer
$continueAt = Get-Point $Continue
$rowAt = Get-Point $Row
$lineAt = Get-Point $Line
$doneAt = Get-Point $Done
$saveAt = Get-Point $Save

$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..\..')).Path
if (-not $OutDir) { $OutDir = Join-Path $PSScriptRoot ('out\view-phone-search-' + (Get-Date -Format 'yyyyMMdd-HHmmss')) }
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$local = Join-Path $OutDir 'archivos'
New-Item -ItemType Directory -Force -Path $local | Out-Null

# Que dice la app al abrir cada tipo.
$opened = @{
    txt = 'vista preparada'; csv = 'tabla preparada'; xlsx = 'libro preparado'; xls = 'libro preparado'
    docx = 'documento preparado'; pdf = 'PDF preparado'; zip = 'ZIP preparado'
    jpg = 'imagen preparada'; png = 'imagen preparada'
}

# Los archivos: nombre en el telefono y de donde sale. El de la carpeta honda lleva la suya.
# Llevan numeros y no palabras: el emulador autocorrige lo que teclea adb como de un teclado
# fisico ("-notas" quedaba en " not as"). Con el teclado en pantalla no pasa.
$fixtures = Join-Path $root 'tests\fixtures'
$utf8 = New-Object System.Text.UTF8Encoding $false
$note = Join-Path $local 'notas.txt'
[IO.File]::WriteAllBytes($note, $utf8.GetBytes("uno`r`ndos`r`ntres`r`n"))
$files = @(
    @{ Name = 'prodocs-prueba-01.txt'; Path = $note }
    @{ Name = 'prodocs-prueba-02.xlsx'; Path = Join-Path $fixtures 'data\xlsx\cuadrante-sintetico.xlsx' }
    @{ Name = 'prodocs-prueba-03.csv'; Path = Join-Path $fixtures 'data\csv\precios-windows-1252.csv' }
    @{ Name = 'prodocs-prueba-04.docx'; Path = Join-Path $fixtures 'documents\docx\informe-sintetico.docx' }
    @{ Name = 'prodocs-prueba-05.pdf'; Path = Join-Path $fixtures 'documents\pdf\tres-paginas.pdf' }
    @{ Name = 'prodocs-prueba-06.png'; Path = Join-Path $fixtures 'images\png\colores.png' }
    @{ Name = 'prodocs-carpeta/dentro/prodocs-prueba-07.txt'; Path = $note }
)
if ($RealDir) {
    $next = 11
    foreach ($real in Get-ChildItem -LiteralPath $RealDir -Recurse -File | Sort-Object FullName) {
        $extension = $real.Extension.TrimStart('.').ToLower()
        $files += @{ Name = "prodocs-prueba-$next.$extension"; Path = $real.FullName }
        $next++
    }
}

# Comprobaciones hechas: si no son todas, la prueba no vale aunque nada haya fallado.
$script:checks = 0
$script:failures = @()
$savedTags = @{}
foreach ($tag in 'ProDOCS', 'RustStdoutStderr', 'DEBUG', 'libc') {
    $savedTags[$tag] = "$(& $adb -s $Serial shell getprop log.tag.$tag)".Trim()
    & $adb -s $Serial shell setprop log.tag.$tag VERBOSE
}
$apiLevel = [int]"$(& $adb -s $Serial shell getprop ro.build.version.sdk)".Trim()
$storagePermissions = 'android.permission.READ_EXTERNAL_STORAGE', 'android.permission.WRITE_EXTERNAL_STORAGE'

# Si la app tiene ya el permiso, para dejarlo como estaba.
function Get-Access {
    if ($apiLevel -ge 30) {
        return [bool](@(& $adb -s $Serial shell appops get --uid $package MANAGE_EXTERNAL_STORAGE) -match 'MANAGE_EXTERNAL_STORAGE: allow')
    }
    return [bool](@(& $adb -s $Serial shell dumpsys package $package) -match 'READ_EXTERNAL_STORAGE: granted=true')
}
function Set-Access([bool]$Allowed) {
    if ($apiLevel -ge 30) {
        $mode = 'default'
        if ($Allowed) { $mode = 'allow' }
        & $adb -s $Serial shell appops set --uid $package MANAGE_EXTERNAL_STORAGE $mode
    }
    else {
        $verb = 'revoke'
        if ($Allowed) { $verb = 'grant' }
        foreach ($permission in $storagePermissions) { & $adb -s $Serial shell pm $verb $package $permission }
    }
}

function Get-Since {
    "$(& $adb -s $Serial shell date +%s.%N)".Trim() -replace '(\.\d{3})\d*$', '$1'
}

# Espera a que el registro de la app diga algo y devuelve sus lineas.
function Wait-Log([string]$Since, [string]$Expect, [int]$Seconds = 60) {
    $timer = [Diagnostics.Stopwatch]::StartNew()
    do {
        Start-Sleep -Milliseconds 700
        $lines = @(& $adb -s $Serial logcat -d -v time -T $Since -s ProDOCS:V RustStdoutStderr:V DEBUG:F)
    } until (($lines -match $Expect) -or $timer.Elapsed.TotalSeconds -gt $Seconds)
    # La pantalla se pinta un momento despues de escribir el registro.
    Start-Sleep -Seconds 2
    return $lines
}

function Expect-Log([string]$Since, [string]$Expect, [string]$What, [int]$Seconds = 60) {
    $lines = Wait-Log $Since $Expect $Seconds
    $found = $lines -match $Expect | Select-Object -First 1
    if ($found) {
        $script:checks++
        # Sin la hora, el proceso y el modulo del registro.
        $said = $found -replace '^.*ProDOCS[^:]*: (\S+: )?', ''
        Write-Host "$What : $said"
    }
    else { $script:failures += "$What : no llega '$Expect' ($($lines -join ' | '))" }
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

function Tap([int[]]$At, [int]$Seconds = 1) {
    Send-Input tap $At[0] $At[1]
    Start-Sleep -Seconds $Seconds
}

function Send-Back([int]$Seconds = 2) {
    Send-Input keyevent KEYCODE_BACK
    Start-Sleep -Seconds $Seconds
}

# Escribe en la caja, ya vacia, y cierra el teclado. Un espacio se escribe "%s".
function Type-Search([string]$Text) {
    Tap $searchAt 2
    Send-Input text $Text
    Start-Sleep -Seconds 1
    Send-Input keyevent KEYCODE_ENTER
    Start-Sleep -Seconds 1
}

function Start-App([switch]$Fresh) {
    $since = Get-Since
    if ($Fresh) { & $adb -s $Serial shell am force-stop $package }
    & $adb -s $Serial shell am start -W -a android.intent.action.MAIN -c android.intent.category.LAUNCHER -n $activity | Out-Null
    Start-Sleep -Seconds 4
    return $since
}

# Cuantos archivos del telefono se llaman asi, contados aparte: puede haber alguno de antes. Solo
# salen los de la prueba.
function Get-Count([string]$Pattern) {
    @(& $adb -s $Serial shell "find /storage/emulated/0 -type f -iname '$Pattern' -not -path '*/.*' 2>/dev/null").Count
}

function Publish-File([string]$Name, [string]$Path) {
    & $adb -s $Serial push $Path "$remoteDir/$Name" 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) { $script:failures += "no se ha podido subir $Name" }
}

$hadAccess = $false
$started = Get-Since
try {
    & $adb -s $Serial shell am force-stop $package
    if ($emulator) { & $adb -s $Serial shell pm clear $package | Out-Null }
    $hadAccess = Get-Access
    Set-Access $false
    & $adb -s $Serial shell rm -rf $remoteDir
    & $adb -s $Serial shell mkdir -p "$remoteDir/prodocs-carpeta/dentro"
    foreach ($file in $files) { Publish-File $file.Name $file.Path }
    $count = Get-Count '*prodocs-prueba*'
    $textCount = Get-Count '*prodocs-prueba*.txt'
    # Tras actualizarse, la app ensena las novedades: Atras las cierra (o sale, si no estaban).
    $null = Start-App -Fresh
    Send-Input keyevent KEYCODE_BACK
    Start-Sleep -Seconds 2

    # 1. Sin permiso: nada se recorre, y el boton explica para que es.
    $since = Start-App -Fresh
    Type-Search 'prodocs-prueba'
    Save-Screen '1-sin-permiso'
    $lines = @(& $adb -s $Serial logcat -d -v time -T $since -s ProDOCS:V)
    if ($lines -match 'recorrido|en el tel') { $script:failures += "sin permiso se busca ($($lines -join ' | '))" }
    else { $script:checks++; Write-Output 'Sin permiso: no se recorre nada' }
    Tap $offerAt 2
    Save-Screen '2-explicacion'
    $since = Get-Since
    Tap $continueAt 4
    $front = Get-Resumed
    if ($front -match 'com\.android\.settings|permissioncontroller|packageinstaller') {
        $script:checks++; Write-Output "Continuar: se abre $(($front -split ' ') -match '/' | Select-Object -First 1)"
        & $adb -s $Serial shell screencap -p /sdcard/prodocs-screen.png
        & $adb -s $Serial pull /sdcard/prodocs-screen.png (Join-Path $OutDir '3-permiso.png') 2>&1 | Out-Null
        & $adb -s $Serial shell rm /sdcard/prodocs-screen.png
        Set-Access $true
        # Atras en la pantalla de Android, solo tras comprobar que sigue delante.
        if ((Get-Resumed) -match 'com\.android\.settings|permissioncontroller|packageinstaller') {
            & $adb -s $Serial shell input keyevent KEYCODE_BACK
        }
    }
    else {
        $script:failures += "continuar: no se abre nada de Android ($front)"
        Set-Access $true
    }

    # 2. Con permiso: se recorre al volver y lo escrito sigue puesto.
    Expect-Log $since 'recorrido: \d+ archivos' 'Recorrido'
    Expect-Log $since "en el tel.fono: $count archivos" "Por el nombre, $count" 20
    Save-Screen '4-resultados'

    # 3. Por la extension, junto con el nombre.
    Tap $clearAt 1
    $since = Get-Since
    Send-Input text 'prodocs-prueba%s.txt'
    Start-Sleep -Seconds 1
    Send-Input keyevent KEYCODE_ENTER
    Expect-Log $since "en el tel.fono: $textCount archivos" "Por la extension, $textCount" 20
    Save-Screen '5-extension'
    Tap $clearAt 1
    Send-Input keyevent KEYCODE_ENTER
    Start-Sleep -Seconds 1

    # 4. Cada uno se abre con su vista, y Atras vuelve a los resultados.
    $number = 0
    foreach ($file in $files) {
        $leaf = Split-Path $file.Name -Leaf
        $stem = [IO.Path]::GetFileNameWithoutExtension($leaf)
        $extension = [IO.Path]::GetExtension($leaf).TrimStart('.')
        $number++
        Type-Search $stem
        $since = Get-Since
        Tap $rowAt 1
        Expect-Log $since "$($opened[$extension])|no se puede abrir" "Abrir $leaf" 90
        $lines = @(& $adb -s $Serial logcat -d -v time -T $since -s ProDOCS:V)
        if ($lines -match 'no se puede abrir') { $script:failures += "$leaf : no se abre" }
        Save-Screen "6-$number-$extension"
        Send-Back 3
        if ($number -eq 1) { Save-Screen '7-vuelta-con-la-busqueda' }
        Tap $clearAt 1
        Send-Input keyevent KEYCODE_ENTER
        Start-Sleep -Seconds 1
    }

    # 5. Editar y guardar uno encontrado, y compararlo byte a byte.
    $since = Start-App -Fresh
    Expect-Log $since 'recorrido: \d+ archivos' 'Al abrir la app se recorre'
    Type-Search 'prodocs-prueba-07'
    # Ya es un reciente: el del telefono queda debajo.
    $since = Get-Since
    Tap $rowAt 1
    Expect-Log $since 'vista preparada' 'Abierto desde Recientes, por su ruta'
    Tap $lineAt 3
    Send-Input keyevent KEYCODE_MOVE_END
    Send-Input text 'X'
    Start-Sleep -Seconds 1
    Tap $doneAt 2
    $since = Get-Since
    Tap $saveAt 2
    Expect-Log $since 'archivo guardado|no se puede guardar' 'Guardar'
    $read = Join-Path $local 'leido.txt'
    & $adb -s $Serial pull "$remoteDir/prodocs-carpeta/dentro/prodocs-prueba-07.txt" $read 2>&1 | Out-Null
    $expected = $utf8.GetBytes("unoX`r`ndos`r`ntres`r`n")
    if ((Test-Path -LiteralPath $read) -and [Convert]::ToBase64String([IO.File]::ReadAllBytes($read)) -eq [Convert]::ToBase64String($expected)) {
        $script:checks++; Write-Output 'Guardado byte a byte como se esperaba'
    }
    else { $script:failures += 'lo guardado no es lo esperado' }
    Save-Screen '8-guardado'
    Send-Back 3

    # 6. Lo que aparece mientras la app esta en segundo plano sale al volver.
    Tap $clearAt 1
    Send-Input keyevent KEYCODE_ENTER
    Start-Sleep -Seconds 1
    Type-Search 'prodocs-prueba-99'
    Send-Input keyevent KEYCODE_HOME
    Start-Sleep -Seconds 2
    Publish-File 'prodocs-prueba-99.txt' $note
    $since = Start-App
    Expect-Log $since 'en el tel.fono: 1 archivos' 'Al volver sale lo nuevo' 30
    Save-Screen '9-al-volver'

    if (-not "$(& $adb -s $Serial shell pidof $package)".Trim()) { $script:failures += 'la app no esta en marcha' }
    # Solo desde que empieza la prueba y solo el paquete exacto. No se guarda: el movil es personal.
    $escaped = [regex]::Escape($package)
    $crash = & $adb -s $Serial logcat -b crash -d -T $started
    if ($crash -match ">>> $escaped <<<|Process: $escaped,") { $script:failures += 'la app se ha cerrado por un fallo' }
    $anr = & $adb -s $Serial logcat -d -T $started -s ActivityManager:E
    if ($anr -match "ANR in $escaped") { $script:failures += 'la app no responde (ANR)' }
    # Ningun nombre de la prueba en el registro.
    $lines = @(& $adb -s $Serial logcat -d -v time -T $started -s ProDOCS:V RustStdoutStderr:V)
    if ($lines -match 'prodocs-prueba') { $script:failures += 'hay nombres de archivos en el registro' }
    else { $script:checks++; Write-Output 'Ningun nombre en el registro' }
}
catch {
    $script:failures += "error del guion: $_"
}
finally {
    & $adb -s $Serial shell am force-stop $package
    Set-Access $hadAccess
    & $adb -s $Serial shell rm -rf $remoteDir
    foreach ($tag in @($savedTags.Keys)) {
        & $adb -s $Serial shell "setprop log.tag.$tag '$($savedTags[$tag])'"
    }
    Remove-Item -Recurse -Force -LiteralPath $local
}

$expectedChecks = 11 + $files.Count
if ($script:checks -ne $expectedChecks) { $script:failures += "comprobaciones: $($script:checks) de $expectedChecks" }
Write-Output "Capturas: $OutDir"
if ($script:failures) {
    foreach ($failure in $script:failures) { Write-Output "FALLO: $failure" }
    exit 1
}
Write-Output 'OK'
exit 0
