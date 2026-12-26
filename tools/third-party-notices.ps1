<#
Escribe THIRD_PARTY_NOTICES.md: los avisos y licencias de todo lo que acaba en el APK. Hay que
ejecutarlo al cambiar las dependencias o la version de Rust (un test falla si falta una crate).

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tools\third-party-notices.ps1 [-Fetch]

Junta:
  - las crates de Rust, con cargo-about (cargo install cargo-about --locked --features cli);
  - la biblioteca estandar de Rust, de los avisos que trae la propia instalacion;
  - la licencia de Slint, de su crate;
  - Skia y las bibliotecas que compila dentro, de tools\notices\native\. Se descargan solas, de
    la version exacta que usa Skia, cuando cambia skia-bindings (o con -Fetch).
El texto fijo esta en tools\notices\notices.md.
#>
[CmdletBinding()]
param([switch]$Fetch)

$ErrorActionPreference = 'Continue'

$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$notices = Join-Path $PSScriptRoot 'notices'
$native = Join-Path $notices 'native'
$utf8 = New-Object System.Text.UTF8Encoding $false

function Assert-Success([string]$Step) {
    if ($LASTEXITCODE -ne 0) { throw "Fallo en $Step (codigo $LASTEXITCODE)" }
}

function Read-Utf8([string]$Path) {
    [System.IO.File]::ReadAllText($Path, $utf8) -replace "`r`n", "`n"
}

# Las descargas se guardan tal cual llegan, byte a byte, salvo los finales de linea.
function Get-Bytes([string]$Url) {
    $response = Invoke-WebRequest -Uri $Url -UseBasicParsing -UserAgent 'generic-client' -ErrorAction Stop
    , $response.RawContentStream.ToArray()
}

function Save-Text([string]$Name, [byte[]]$Bytes) {
    $text = $utf8.GetString($Bytes) -replace "`r`n", "`n"
    [System.IO.File]::WriteAllText((Join-Path $native $Name), $text.TrimEnd() + "`n", $utf8)
}

$lock = Read-Utf8 (Join-Path $root 'Cargo.lock')
if ($lock -notmatch 'name = "skia-bindings"\nversion = "([^"]+)"') { throw 'No esta skia-bindings en Cargo.lock' }
$skiaVersion = $Matches[1]

# --- Skia y lo que lleva dentro -------------------------------------------------------------

$versionFile = Join-Path $native 'VERSION'
$fetched = if (Test-Path -LiteralPath $versionFile) { (Read-Utf8 $versionFile).Trim() } else { '' }
if ($Fetch -or $fetched -ne "skia-bindings $skiaVersion") {
    New-Item -ItemType Directory -Force -Path $native | Out-Null
    $api = "https://api.github.com/repos/rust-skia/rust-skia/contents/skia-bindings/skia?ref=$skiaVersion"
    $commit = (Invoke-RestMethod -Uri $api -UserAgent 'generic-client' -ErrorAction Stop).sha
    $skia = "https://raw.githubusercontent.com/rust-skia/skia/$commit"
    $deps = $utf8.GetString((Get-Bytes "$skia/DEPS"))

    Save-Text 'skia.txt' (Get-Bytes "$skia/LICENSE")
    Save-Text 'skcms.txt' (Get-Bytes "$skia/modules/skcms/LICENSE")

    # Carpeta en DEPS, archivo dentro de su repositorio y nombre con el que se guarda.
    $files = @(
        @('freetype', 'LICENSE.TXT', 'freetype-LICENSE.txt'),
        @('freetype', 'docs/FTL.TXT', 'freetype-FTL.txt'),
        @('libjpeg-turbo', 'LICENSE.md', 'libjpeg-turbo-LICENSE.txt'),
        @('libjpeg-turbo', 'README.ijg', 'libjpeg-turbo-README.ijg.txt'),
        @('libpng', 'LICENSE', 'libpng.txt'),
        @('zlib', 'LICENSE', 'zlib.txt'),
        @('expat', 'expat/COPYING', 'expat.txt'),
        @('wuffs', 'LICENSE', 'wuffs.txt'),
        @('vulkanmemoryallocator', 'LICENSE.txt', 'vulkanmemoryallocator.txt')
    )
    foreach ($file in $files) {
        $pattern = '"third_party/externals/' + [regex]::Escape($file[0]) + '"\s*:\s*"([^"@]+)@([0-9a-f]+)"'
        if ($deps -notmatch $pattern) { throw "DEPS de Skia no declara $($file[0])" }
        # Los repositorios de Google entregan el archivo en base64.
        $encoded = $utf8.GetString((Get-Bytes "$($Matches[1])/+/$($Matches[2])/$($file[1])?format=TEXT"))
        Save-Text $file[2] ([Convert]::FromBase64String($encoded))
    }

    Save-Text 'libcxx.txt' (Get-Bytes 'https://raw.githubusercontent.com/llvm/llvm-project/main/libcxx/LICENSE.TXT')

    # cpu-features no tiene archivo de licencia: es el comentario con el que empieza.
    $source = Read-Utf8 (Join-Path $env:ANDROID_NDK_HOME 'sources\android\cpufeatures\cpu-features.c')
    if ($source -notmatch '(?s)^\s*/\*(.*?)\*/') { throw 'cpu-features.c ha cambiado de forma' }
    Save-Text 'cpu-features.txt' $utf8.GetBytes(($Matches[1] -replace '(?m)^ ?\*( |$)', '').Trim())

    [System.IO.File]::WriteAllText($versionFile, "skia-bindings $skiaVersion`n", $utf8)
}

# --- Crates ----------------------------------------------------------------------------------

$temporary = Join-Path ([System.IO.Path]::GetTempPath()) "prodocs-crates-$PID.md"
Push-Location -LiteralPath $root
try {
    cargo about generate -m crates/prodocs-app/Cargo.toml -c tools/notices/about.toml --locked --fail -o $temporary tools/notices/about.hbs
    Assert-Success 'cargo about'
    $metadata = cargo metadata --locked --format-version 1 --filter-platform aarch64-linux-android | ConvertFrom-Json
    Assert-Success 'cargo metadata'
}
finally {
    Pop-Location
}
# Algunas crates no traen su archivo de licencia y sale el texto generico: sus autores van
# encima.
$crates = (Read-Utf8 $temporary) -replace 'Copyright \(c\) <year> <copyright holders>', 'Copyright (c) de los autores de estas crates'
Remove-Item -LiteralPath $temporary -Force -Confirm:$false

$slint = $metadata.packages | Where-Object name -eq 'slint' | Select-Object -First 1
$slintLicense = Read-Utf8 (Join-Path (Split-Path $slint.manifest_path) 'LICENSES\LicenseRef-Slint-Royalty-free-2.0.md')

# Lo que llevan dentro las crates de PDF con licencia propia, que cargo-about no ve.
function Read-Asset([string]$Crate, [string]$File) {
    $package = $metadata.packages | Where-Object name -eq $Crate | Select-Object -First 1
    if (-not $package) { throw "No esta $Crate en Cargo.lock" }
    Read-Utf8 (Join-Path (Split-Path $package.manifest_path) $File)
}
$foxit = Read-Asset 'hayro-font' 'assets\LICENSE_FOXIT'
$cmap = Read-Asset 'hayro-cmap' 'assets\LICENSE.txt'

# --- Biblioteca estandar de Rust --------------------------------------------------------------

$sysroot = (rustc --print sysroot).Trim()
$rustVersion = (rustc --version).Split(' ')[1]
$library = Join-Path $sysroot 'lib\rustlib\src\rust\library'
# Que crates externas lleva dentro en Android (cargo solo deja mirarlo con RUSTC_BOOTSTRAP).
$previousBootstrap = $env:RUSTC_BOOTSTRAP
$env:RUSTC_BOOTSTRAP = '1'
Push-Location -LiteralPath $library
try {
    $tree = cargo tree --locked -p std --target aarch64-linux-android --features 'panic-unwind,backtrace' -e 'normal,no-proc-macro' --prefix none --format '{p}'
    Assert-Success 'cargo tree de la biblioteca estandar (hace falta el componente rust-src)'
}
finally {
    Pop-Location
    $env:RUSTC_BOOTSTRAP = $previousBootstrap
}
# Las de la propia Rust llevan la ruta entre parentesis.
$external = $tree | Where-Object { $_ -notmatch '\(.:\\|\(/' } |
    ForEach-Object { if ($_ -match '^(\S+) v(\S+)') { "$($Matches[1])-$($Matches[2])" } } |
    Sort-Object -Unique
if (-not $external) { throw 'No se han encontrado las dependencias de la biblioteca estandar' }

$docs = Join-Path $sysroot 'share\doc\rust'
$intro = Read-Utf8 (Join-Path $notices 'rust-std.md')
# Titulares de su propio codigo, tal como los nombran sus avisos. Lo de Fuchsia no se compila
# para Android.
$html = Read-Utf8 (Join-Path $docs 'COPYRIGHT-library.html')
$inTree = $html.Substring(0, $html.IndexOf('<h3>'))
$copyrights = ([regex]::Matches($inTree, '(?s)Copyright:</b>\s*(.*?)</p>') |
    ForEach-Object { [System.Net.WebUtility]::HtmlDecode($_.Groups[1].Value).Trim() } |
    Where-Object { $_ -notmatch 'Fuchsia' } | Sort-Object -Unique |
    ForEach-Object { "* $_" }) -join "`n"
if (-not $copyrights) { throw 'Los avisos de Rust han cambiado de forma' }
$std = New-Object System.Text.StringBuilder
[void]$std.Append($intro.Replace('{{rust-version}}', $rustVersion).Replace('{{copyrights}}', $copyrights).Replace('{{mit}}', (Read-Utf8 (Join-Path $docs 'licenses\MIT.txt')).Trim().Replace('<year> <copyright holders>', 'The Rust Project Developers')).Replace('{{unicode}}', (Read-Utf8 (Join-Path $docs 'licenses\Unicode-3.0.txt')).Trim()).TrimEnd())
# rust-src trae el codigo de esas crates, con sus licencias.
foreach ($name in $external) {
    $folder = Join-Path $library "vendor\$name"
    $manifest = Read-Utf8 (Join-Path $folder 'Cargo.toml')
    if ($manifest -notmatch '(?m)^license = "([^"]+)"') { throw "$name no declara licencia" }
    $license = $Matches[1]
    # Si se puede usar con la MIT, basta con su texto.
    $files = @(Get-ChildItem -LiteralPath $folder -File -Filter 'LICENSE-MIT*')
    if ($files.Count -eq 0) { $files = @(Get-ChildItem -LiteralPath $folder -File | Where-Object Name -match '^(LICENSE|COPYING|NOTICE)') }
    if ($files.Count -eq 0) { throw "$name no trae su licencia" }
    [void]$std.Append("`n`n### $name`n`nLicencia: $license")
    foreach ($file in $files) {
        [void]$std.Append("`n`n````````" + "`n" + (Read-Utf8 $file.FullName).Trim("`n") + "`n" + "````````")
    }
}

# --- Todo junto ------------------------------------------------------------------------------

$result = Read-Utf8 (Join-Path $notices 'notices.md')
$result = [regex]::Replace($result, '\{\{file:([^}]+)\}\}', { param($m) (Read-Utf8 (Join-Path $notices $m.Groups[1].Value)).Trim("`n") })
$result = $result.Replace('{{slint-license}}', $slintLicense.Trim()).Replace('{{skia-version}}', $skiaVersion).Replace('{{rust-std}}', $std.ToString()).Replace('{{crates}}', $crates.Trim()).Replace('{{foxit-license}}', $foxit.Trim()).Replace('{{cmap-license}}', $cmap.Trim())
[System.IO.File]::WriteAllText((Join-Path $root 'THIRD_PARTY_NOTICES.md'), ($result -replace "`r`n", "`n").TrimEnd() + "`n", $utf8)
Write-Output "THIRD_PARTY_NOTICES.md escrito (skia-bindings $skiaVersion, Rust $rustVersion)"
