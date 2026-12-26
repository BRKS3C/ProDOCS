<#
Compila una libreria Rust para Android y la empaqueta en un APK firmado, sin Gradle: cargo-ndk,
aapt2, javac y d8 (si hay Java), jar, zipalign y apksigner.

La version (versionName y versionCode) sale del Cargo.toml (version.ps1). Se firma con la clave
propia de las versiones publicadas (%USERPROFILE%\.prodocs\) si existe, para que lo que se prueba
se pueda instalar encima de lo publicado; si no, con la de depuracion.

La carpeta del crate necesita Cargo.toml (crate-type cdylib) y AndroidManifest.xml, y puede
tener res\ con recursos de Android y java\ con las clases Java que necesite. El nombre de la
libreria sale del meta-data android.app.lib_name, y el API minimo, de uses-sdk.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tools\build-apk.ps1 -CrateDir <carpeta>
  Opcional: -Abi x86_64,arm64-v8a  -Out <ruta.apk>  -Fast

-Fast compila con el perfil "dev-apk" (mucho antes, para probar; por defecto solo arm64-v8a).
Lo que se fusiona, se mide y se publica se compila sin -Fast.

Deja el APK en <carpeta>\target\apk\<libreria>.apk y escribe esa ruta como ultima linea.
Las rutas de este PC no quedan dentro: se sustituyen al compilar y, si alguna se cuela, el APK
se borra y el guion falla (check-apk-paths.ps1).
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$CrateDir,
    [string[]]$Abi = @('x86_64'),
    [string]$Out,
    [switch]$Fast
)

# 'Continue': con 'Stop', el stderr de un programa nativo redirigido se vuelve fatal en 5.1.
$ErrorActionPreference = 'Continue'

function Assert-Success([string]$Step) {
    if ($LASTEXITCODE -ne 0) { throw "Fallo en $Step (codigo $LASTEXITCODE)" }
}

function Get-LatestDirectory([string]$Parent) {
    $dirs = Get-ChildItem -LiteralPath $Parent -Directory -ErrorAction Stop
    $dirs | Sort-Object { [version]($_.Name -replace '^android-', '' -replace '^(\d+)$', '$1.0' -replace '-.*$', '') } |
        Select-Object -Last 1
}

foreach ($name in 'ANDROID_HOME', 'ANDROID_NDK_HOME', 'JAVA_HOME') {
    if (-not [Environment]::GetEnvironmentVariable($name)) { throw "Falta la variable $name" }
}

# Con "powershell -File", "-Abi x86_64,arm64-v8a" llega como un solo texto.
$Abi = @($Abi -split ',' | ForEach-Object { $_.Trim() } | Where-Object { $_ })
# Para probar deprisa basta con la arquitectura del movil.
if ($Fast -and -not $PSBoundParameters.ContainsKey('Abi')) { $Abi = @('arm64-v8a') }
# El @() de fuera importa: sin el, "--release" solo seria un texto y "@" lo partiria en letras.
$profileArgs = @(if ($Fast) { '--profile', 'dev-apk' } else { '--release' })

$CrateDir = (Resolve-Path -LiteralPath $CrateDir -ErrorAction Stop).Path
$manifest = Join-Path $CrateDir 'AndroidManifest.xml'
[xml]$xml = Get-Content -LiteralPath $manifest -Raw -ErrorAction Stop
$androidNs = 'http://schemas.android.com/apk/res/android'
$libName = $xml.manifest.application.activity.'meta-data' |
    Where-Object { $_.GetAttribute('name', $androidNs) -eq 'android.app.lib_name' } |
    ForEach-Object { $_.GetAttribute('value', $androidNs) } |
    Select-Object -First 1
if (-not $libName) { throw "El manifiesto no declara android.app.lib_name" }
$minSdk = $xml.manifest.'uses-sdk'.GetAttribute('minSdkVersion', $androidNs)
if (-not $minSdk) { throw "El manifiesto no declara minSdkVersion" }

$versionLine = & (Join-Path $PSScriptRoot 'version.ps1') -CrateDir $CrateDir
Assert-Success 'version.ps1'
$versionName, $versionCode = "$versionLine" -split ' '

$buildTools = (Get-LatestDirectory (Join-Path $env:ANDROID_HOME 'build-tools')).FullName
$androidJar = Join-Path (Get-LatestDirectory (Join-Path $env:ANDROID_HOME 'platforms')).FullName 'android.jar'
# Slint compila su ayudante Java con android-build, que no entiende las plataformas con version
# menor ("android-37.2"): se le dice cual es el android.jar.
$env:ANDROID_JAR = $androidJar

$work = Join-Path $CrateDir 'target\apk'
$staging = Join-Path $work 'staging'
if (Test-Path -LiteralPath $staging) { Remove-Item -LiteralPath $staging -Recurse -Force -Confirm:$false }
New-Item -ItemType Directory -Force -Path (Join-Path $staging 'lib') | Out-Null
if (-not $Out) { $Out = Join-Path $work "$libName.apk" }
$unaligned = Join-Path $work "$libName-unaligned.apk"
$aligned = Join-Path $work "$libName-aligned.apk"

# Los mensajes de error de Rust llevan la ruta del archivo que los lanza, y con ella el nombre
# de usuario de Windows: se cambian al compilar. Si varias coinciden, vale la ultima.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$rustupHome = if ($env:RUSTUP_HOME) { $env:RUSTUP_HOME } else { Join-Path $env:USERPROFILE '.rustup' }
$project = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$flags = @(
    "--remap-path-prefix=$env:USERPROFILE=home"
    "--remap-path-prefix=$cargoHome=cargo"
    "--remap-path-prefix=$rustupHome=rustup"
    "--remap-path-prefix=$project=prodocs"
)
# Separadas por el caracter 0x1F, para que valgan las rutas con espacios.
$previousFlags = $env:CARGO_ENCODED_RUSTFLAGS
$env:CARGO_ENCODED_RUSTFLAGS = (@($previousFlags) + $flags | Where-Object { $_ }) -join [char]0x1f

# 1. Libreria nativa, una por ABI, en staging\lib\<abi>\
$targets = @()
foreach ($a in $Abi) { $targets += '-t'; $targets += $a }
# cargo-ndk busca Cargo.toml en la carpeta actual, aunque se le pase --manifest-path.
Push-Location -LiteralPath $CrateDir
try {
    cargo ndk @targets -P $minSdk -o (Join-Path $staging 'lib') build @profileArgs
    Assert-Success 'cargo ndk build'
}
finally {
    Pop-Location
    $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
}
foreach ($a in $Abi) {
    $so = Join-Path $staging "lib\$a\lib$libName.so"
    if (-not (Test-Path -LiteralPath $so)) { throw "No se ha generado $so" }
}

# 2. APK con el manifiesto y los recursos (res\, si los hay) compilados y las librerias sin
# comprimir
$resources = @()
$resDir = Join-Path $CrateDir 'res'
if (Test-Path -LiteralPath $resDir) {
    $compiled = Join-Path $work 'res.zip'
    & (Join-Path $buildTools 'aapt2.exe') compile --dir $resDir -o $compiled
    Assert-Success 'aapt2 compile'
    $resources += $compiled
}
& (Join-Path $buildTools 'aapt2.exe') link -o $unaligned -I $androidJar --manifest $manifest `
    --version-name $versionName --version-code $versionCode --replace-version @resources
Assert-Success 'aapt2 link'
& (Join-Path $env:JAVA_HOME 'bin\jar.exe') --update --file $unaligned --no-manifest --no-compress -C $staging lib
Assert-Success 'jar'

# Clases Java propias (java\), si las hay: a bytecode y despues a classes.dex.
$javaDir = Join-Path $CrateDir 'java'
if (Test-Path -LiteralPath $javaDir) {
    $classes = Join-Path $work 'classes'
    $dex = Join-Path $work 'dex'
    foreach ($dir in $classes, $dex) {
        if (Test-Path -LiteralPath $dir) { Remove-Item -LiteralPath $dir -Recurse -Force -Confirm:$false }
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
    }
    $sources = @(Get-ChildItem -LiteralPath $javaDir -Recurse -File -Filter '*.java' | ForEach-Object FullName)
    & (Join-Path $env:JAVA_HOME 'bin\javac.exe') -encoding UTF-8 --release 17 -classpath $androidJar -d $classes @sources
    Assert-Success 'javac'
    $compiledClasses = @(Get-ChildItem -LiteralPath $classes -Recurse -File -Filter '*.class' | ForEach-Object FullName)
    & (Join-Path $buildTools 'd8.bat') --release --min-api $minSdk --lib $androidJar --output $dex @compiledClasses
    Assert-Success 'd8'
    & (Join-Path $env:JAVA_HOME 'bin\jar.exe') --update --file $unaligned --no-manifest -C $dex classes.dex
    Assert-Success 'jar (dex)'
}

# 3. Alineado a paginas de 16 KB y firma
& (Join-Path $buildTools 'zipalign.exe') -P 16 -f 4 $unaligned $aligned
Assert-Success 'zipalign'

$releaseDir = Join-Path $env:USERPROFILE '.prodocs'
$releaseKey = Join-Path $releaseDir 'release.keystore'
if (Test-Path -LiteralPath $releaseKey) {
    $releasePassword = Join-Path $releaseDir 'release.password'
    if (-not (Test-Path -LiteralPath $releasePassword)) { throw "Falta la contrasena de la clave: $releasePassword" }
    # En PKCS12 la clave lleva la misma contrasena que el almacen.
    $signing = @('--ks', $releaseKey, '--ks-key-alias', 'prodocs', '--ks-pass', "file:$releasePassword")
}
else {
    $keystore = Join-Path $env:USERPROFILE '.android\debug.keystore'
    if (-not (Test-Path -LiteralPath $keystore)) {
        # Clave de depuracion estandar de Android: publica y solo para pruebas.
        New-Item -ItemType Directory -Force -Path (Split-Path $keystore) | Out-Null
        & (Join-Path $env:JAVA_HOME 'bin\keytool.exe') -genkeypair -keystore $keystore -storepass android `
            -alias androiddebugkey -keypass android -keyalg RSA -keysize 2048 -validity 10000 `
            -dname 'CN=Android Debug,O=Android,C=US'
        Assert-Success 'keytool'
    }
    $signing = @('--ks', $keystore, '--ks-key-alias', 'androiddebugkey', '--ks-pass', 'pass:android',
        '--key-pass', 'pass:android')
}

$apksigner = Join-Path $buildTools 'apksigner.bat'
& $apksigner sign @signing --out $Out $aligned
Assert-Success 'apksigner sign'
& $apksigner verify $Out
Assert-Success 'apksigner verify'
& (Join-Path $buildTools 'zipalign.exe') -c -P 16 4 $Out
Assert-Success 'zipalign -c'

Remove-Item -LiteralPath $unaligned, $aligned -Force -Confirm:$false

# 4. Nada del PC dentro
& (Join-Path $PSScriptRoot 'check-apk-paths.ps1') -Apk $Out
if ($LASTEXITCODE -ne 0) {
    Remove-Item -LiteralPath $Out -Force -Confirm:$false
    throw "El APK se ha borrado: llevaba rutas de este PC"
}
$size = (Get-Item -LiteralPath $Out).Length
Write-Output "APK: $size bytes, ABI $($Abi -join ', '), version $versionName ($versionCode)"
Write-Output $Out
