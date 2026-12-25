# Toques, gestos y teclas solo si en primer plano esta ProDOCS o el selector de archivos: el
# movil es personal y, si la app se cierra o entra una llamada, no se toca otra cosa.
# Se carga con ". (Join-Path $PSScriptRoot 'input.ps1')" y usa $adb y $Serial del guion.
function Send-Input {
    $resumed = "$(@(& $adb -s $Serial shell dumpsys activity activities) -match 'ResumedActivity' | Select-Object -First 1)"
    if ($resumed -notmatch 'app\.prodocs/|documentsui') {
        throw 'ProDOCS no esta en primer plano: no se toca la pantalla'
    }
    & $adb -s $Serial shell input @args
}
