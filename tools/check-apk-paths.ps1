<#
Falla si un APK lleva dentro el nombre de usuario de Windows o la carpeta del proyecto. Mira
el contenido de cada archivo del APK, ya descomprimido: la libreria nativa, classes.dex y los
recursos. Lo usa build-apk.ps1 con cada APK que crea.

Uso:
  powershell -NoProfile -ExecutionPolicy Bypass -File tools\check-apk-paths.ps1 -Apk <ruta.apk>

No escribe lo que encuentra (llevaria el nombre de usuario): solo en que archivo y cuantas veces.
#>
[CmdletBinding()]
param([Parameter(Mandatory = $true)][string]$Apk)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.IO.Compression, System.IO.Compression.FileSystem

# Latin-1 convierte cada byte en un caracter: asi se busca en binario como en un texto.
$latin1 = [System.Text.Encoding]::GetEncoding(28591)
$root = (Resolve-Path -LiteralPath (Join-Path $PSScriptRoot '..')).Path
$texts = @($env:USERNAME, (Split-Path $env:USERPROFILE -Leaf), $root, ($root -replace '\\', '/')) |
    Where-Object { $_ } | Sort-Object -Unique
$needles = foreach ($text in $texts) {
    foreach ($encoding in [System.Text.Encoding]::UTF8, [System.Text.Encoding]::Unicode) {
        $latin1.GetString($encoding.GetBytes($text))
    }
}

$found = @()
$zip = [System.IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $Apk).Path)
try {
    foreach ($entry in $zip.Entries) {
        $stream = $entry.Open()
        $memory = New-Object System.IO.MemoryStream
        try { $stream.CopyTo($memory) } finally { $stream.Dispose() }
        $content = $latin1.GetString($memory.ToArray())
        $count = 0
        foreach ($needle in $needles) {
            $at = $content.IndexOf($needle, [StringComparison]::OrdinalIgnoreCase)
            while ($at -ge 0) {
                $count++
                $at = $content.IndexOf($needle, $at + $needle.Length, [StringComparison]::OrdinalIgnoreCase)
            }
        }
        if ($count -gt 0) { $found += "$($entry.FullName): $count" }
    }
}
finally {
    $zip.Dispose()
}

if ($found) {
    Write-Output "El APK lleva rutas de este PC (archivo: apariciones): $($found -join '; ')"
    exit 1
}
Write-Output "APK sin rutas de este PC"
exit 0
