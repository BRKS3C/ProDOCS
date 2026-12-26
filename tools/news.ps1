<#
Las novedades de una version, sacadas de crates/prodocs-app/novedades.md (las que la app ensena
tras actualizarse): son las notas que publica publish-release.ps1. Un punto por linea.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tools\news.ps1 -Version 0.10.0

Sale con 1 si esa version no tiene apartado.
#>
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Version)

$ErrorActionPreference = 'Continue'
# Sin marca de orden de bytes delante.
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding $false

$file = Join-Path $PSScriptRoot '..\crates\prodocs-app\novedades.md'
$items = New-Object System.Collections.Generic.List[string]
$inside = $false
foreach ($line in [IO.File]::ReadAllLines($file, [Text.Encoding]::UTF8)) {
    if ($line.StartsWith('## ')) {
        $inside = $line.Substring(3).Trim() -eq $Version
    } elseif ($inside -and $line.StartsWith('- ')) {
        $items.Add($line.Trim())
    } elseif ($inside -and $items.Count -gt 0 -and $line.StartsWith(' ') -and $line.Trim()) {
        $items[$items.Count - 1] += ' ' + $line.Trim()
    }
}
if ($items.Count -eq 0) {
    [Console]::Error.WriteLine("novedades.md no tiene apartado para la version $Version")
    exit 1
}
Write-Output $items
exit 0
