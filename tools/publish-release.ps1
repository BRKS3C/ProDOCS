<#
Publica la version de Cargo.toml como release de GitHub: compila el APK de arm64-v8a firmado
con la clave propia, comprueba la firma, la version y que no lleve rutas del PC, calcula su
SHA-256 y crea la release vX.Y.Z con el APK y THIRD_PARTY_NOTICES.md. Despues descarga el APK
sin iniciar sesion y comprueba que es el mismo.

Uso (en main, limpio y subido):
  powershell -NoProfile -ExecutionPolicy Bypass -File tools\publish-release.ps1

Falla, sin publicar nada, si la version ya esta publicada, si no es mayor que todas las
publicadas, si no tiene sus novedades o si falta la clave propia. El texto de la release sale de
release-notes.md y lo que cambia, del apartado de la version en novedades.md (news.ps1).
#>
[CmdletBinding()]
param()

# 'Continue': con 'Stop', el stderr de un programa nativo redirigido se vuelve fatal en 5.1.
$ErrorActionPreference = 'Continue'
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8

$repo = 'BRKS3C/ProDOCS'
$asset = 'ProDOCS.apk'
# Huella SHA-256 del certificado de todas las versiones publicadas. Es publica (va en cada APK).
# Con otra clave, Android no instalaria la version nueva encima de la que ya hay.
$certificate = 'e2d923ef59cc3906b0d9e953061eeb634ba150d05881d2951febb55ccec7adff'

function Assert-Success([string]$Step) {
    if ($LASTEXITCODE -ne 0) { throw "Fallo en $Step (codigo $LASTEXITCODE)" }
}

$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$app = Join-Path $root 'crates\prodocs-app'
if (-not (Test-Path -LiteralPath (Join-Path $env:USERPROFILE '.prodocs\release.keystore'))) {
    throw "Falta la clave de firma en %USERPROFILE%\.prodocs\ (ver SKILLS.md, 'Publicar una version')"
}

# 1. Se publica lo que hay en main en GitHub, ni mas ni menos.
$branch = "$(git -C $root rev-parse --abbrev-ref HEAD)"
if ($branch -ne 'main') { throw "Se publica desde main, y estas en $branch" }
if (git -C $root status --porcelain) { throw "Hay cambios sin guardar en un commit" }
git -C $root fetch --quiet origin main
Assert-Success 'git fetch'
$commit = "$(git -C $root rev-parse HEAD)"
if ($commit -ne "$(git -C $root rev-parse origin/main)") { throw "main no esta igual que origin/main" }

# 2. Una version nueva y mayor que todas las publicadas.
$versionName, $versionCode = "$(& (Join-Path $PSScriptRoot 'version.ps1') -CrateDir $app)" -split ' '
Assert-Success 'version.ps1'
$tag = "v$versionName"
$published = @(gh release list -R $repo --limit 1000 --json tagName --jq '.[].tagName')
Assert-Success 'gh release list'
$published += @(git -C $root ls-remote --tags origin | ForEach-Object { ($_ -split 'refs/tags/')[1] })
Assert-Success 'git ls-remote'
if ($published -contains $tag) { throw "La version $versionName ya esta publicada ($tag)" }
foreach ($other in $published) {
    if ($other -match '^v(\d+\.\d+\.\d+)$' -and [version]$Matches[1] -gt [version]$versionName) {
        throw "Ya hay publicada una version mayor ($other): sube la de Cargo.toml"
    }
}

$notes = @(& (Join-Path $PSScriptRoot 'news.ps1') -Version $versionName)
Assert-Success 'news.ps1'

# 3. El APK, compilado ahora. build-apk.ps1 falla si lleva rutas de este PC.
$apk = Join-Path $app "target\apk\$asset"
& (Join-Path $PSScriptRoot 'build-apk.ps1') -CrateDir $app -Abi arm64-v8a -Out $apk
if (git -C $root status --porcelain) { throw "Al compilar ha cambiado algo (Cargo.lock?): guardalo en un commit" }

$buildTools = (Get-ChildItem -LiteralPath (Join-Path $env:ANDROID_HOME 'build-tools') -Directory |
        Sort-Object { [version]($_.Name -replace '-.*$', '') } | Select-Object -Last 1).FullName
$signature = & (Join-Path $buildTools 'apksigner.bat') verify --print-certs $apk
Assert-Success 'apksigner verify'
if (-not ($signature -match "certificate SHA-256 digest: $certificate")) {
    throw "El APK no va firmado con la clave de siempre: no se publica"
}
$badging = & (Join-Path $buildTools 'aapt2.exe') dump badging $apk
if (-not ($badging -match "^package: name='app\.prodocs' versionCode='$versionCode' versionName='$([regex]::Escape($versionName))'")) {
    throw "El APK no lleva la version $versionName ($versionCode)"
}
$hash = (Get-FileHash -LiteralPath $apk -Algorithm SHA256).Hash.ToLowerInvariant()
$size = (Get-Item -LiteralPath $apk).Length

# 4. La release, con su etiqueta en el commit compilado.
$text = [IO.File]::ReadAllText((Join-Path $PSScriptRoot 'release-notes.md'))
$text = $text.Replace('{version}', $versionName).Replace('{notes}', ($notes -join "`n")).Replace('{sha256}', $hash)
$text = ($text -replace "(\r?\n){3,}", "`n`n").Trim()
$textFile = Join-Path $app 'target\apk\release-notes.md'
[IO.File]::WriteAllText($textFile, $text)
gh release create $tag $apk (Join-Path $root 'THIRD_PARTY_NOTICES.md') -R $repo --target $commit `
    --title "ProDOCS $versionName" --notes-file $textFile --latest
Assert-Success 'gh release create'

# 5. Lo publicado es lo compilado, y se descarga sin iniciar sesion.
$download = Join-Path $app 'target\apk\descargado.apk'
# La barra de progreso de PowerShell 5.1 frena mucho las descargas.
$ProgressPreference = 'SilentlyContinue'
Invoke-WebRequest -Uri "https://github.com/$repo/releases/latest/download/$asset" -OutFile $download -UseBasicParsing
if ((Get-FileHash -LiteralPath $download -Algorithm SHA256).Hash.ToLowerInvariant() -ne $hash) {
    throw "Lo que se descarga de $tag no es el APK compilado: revisa la release"
}
Remove-Item -LiteralPath $download -Force -Confirm:$false

Write-Output "Publicada $tag ($versionCode): $size bytes, SHA-256 $hash"
Write-Output "https://github.com/$repo/releases/tag/$tag"
