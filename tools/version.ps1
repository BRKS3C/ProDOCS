<#
La version de la app, que se escribe solo en Cargo.toml: el nombre (X.Y.Z) y el numero de
Android (mayor*10000 + menor*100 + parche). Android solo instala una version encima de otra si
su numero es mayor.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tools\version.ps1 -CrateDir <carpeta>
  o, para una version dada en vez de la del crate: -Version 0.2.0

Escribe "<nombre> <numero>". Sale con 1 si la version no vale.
#>
[CmdletBinding()]
param(
    [string]$CrateDir,
    [string]$Version
)

$ErrorActionPreference = 'Continue'

function Stop-Version([string]$Message) {
    [Console]::Error.WriteLine($Message)
    exit 1
}

if (-not $Version) {
    if (-not $CrateDir) { Stop-Version "Falta -CrateDir o -Version" }
    $manifest = Join-Path (Resolve-Path -LiteralPath $CrateDir -ErrorAction Stop).Path 'Cargo.toml'
    $json = cargo metadata --no-deps --format-version 1 --manifest-path $manifest
    if ($LASTEXITCODE -ne 0) { Stop-Version "cargo metadata ha fallado" }
    $package = ($json | ConvertFrom-Json).packages | Where-Object { $_.manifest_path -eq $manifest }
    if (-not $package) { Stop-Version "No hay ningun paquete en $manifest" }
    $Version = $package.version
}

# Dos cifras como mucho en menor y en parche: con tres, el numero dejaria de crecer.
if ($Version -notmatch '^(0|[1-9]\d{0,4})\.(0|[1-9]\d?)\.(0|[1-9]\d?)$') {
    Stop-Version "La version '$Version' no vale: se escribe X.Y.Z, con Y y Z de 0 a 99"
}
$code = [int]$Matches[1] * 10000 + [int]$Matches[2] * 100 + [int]$Matches[3]
if ($code -lt 1) { Stop-Version "La version 0.0.0 no vale: el numero de Android empieza en 1" }
Write-Output "$Version $code"
