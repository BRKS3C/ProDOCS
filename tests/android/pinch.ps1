# Dos dedos de verdad en una pantalla tactil virtual ("uinput"), como los de zoom.ps1. Se carga
# con ". (Join-Path $PSScriptRoot 'pinch.ps1')" y usa $adb, $Serial y $appPattern del guion.

# Dos dedos en horizontal alrededor de un punto, que pasan de estar a $From pixeles a $To. El
# movil tiene que estar de pie y $Width x $Height ser el tamano de su pantalla.
function Send-Pinch([int]$CenterX, [int]$CenterY, [int]$From, [int]$To, [int]$Width, [int]$Height, [string]$OutDir) {
    $resumed = "$(@(& $adb -s $Serial shell dumpsys activity activities) -match 'ResumedActivity' | Select-Object -First 1)"
    if ($resumed -notmatch $appPattern) { throw 'ProDOCS no esta en primer plano: no se toca la pantalla' }
    $axis = {
        param($code, $maximum)
        @{ code = $code; info = @{ value = 0; minimum = 0; maximum = $maximum; fuzz = 0; flat = 0; resolution = 0 } }
    }
    $commands = @(
        @{
            id = 1; command = 'register'; name = 'ProDOCS test touch'; vid = 6353; pid = 11; bus = 'usb'
            configuration = @(
                @{ type = 'UI_SET_EVBIT'; data = @('EV_KEY', 'EV_ABS') }
                @{ type = 'UI_SET_KEYBIT'; data = @('BTN_TOUCH') }
                @{ type = 'UI_SET_ABSBIT'; data = @('ABS_MT_SLOT', 'ABS_MT_TRACKING_ID', 'ABS_MT_POSITION_X', 'ABS_MT_POSITION_Y') }
                @{ type = 'UI_SET_PROPBIT'; data = @('INPUT_PROP_DIRECT') }
            )
            abs_info = @(
                (& $axis 'ABS_MT_SLOT' 1), (& $axis 'ABS_MT_TRACKING_ID' 65535),
                (& $axis 'ABS_MT_POSITION_X' ($Width - 1)), (& $axis 'ABS_MT_POSITION_Y' ($Height - 1))
            )
        }
        # Lo que tarda Android en dar de alta la pantalla.
        @{ id = 1; command = 'delay'; duration = 1500 }
    )
    $inject = {
        param([object[]]$events)
        @{ id = 1; command = 'inject'; events = @($events) + @('EV_SYN', 'SYN_REPORT', 0) }
    }
    $fingers = {
        param($distance)
        foreach ($finger in 0, 1) {
            $side = if ($finger -eq 0) { -1 } else { 1 }
            'EV_ABS', 'ABS_MT_SLOT', $finger
            'EV_ABS', 'ABS_MT_POSITION_X', ([int]($CenterX + $side * $distance / 2))
            'EV_ABS', 'ABS_MT_POSITION_Y', $CenterY
        }
    }
    $down = @('EV_ABS', 'ABS_MT_SLOT', 0, 'EV_ABS', 'ABS_MT_TRACKING_ID', 1,
        'EV_ABS', 'ABS_MT_SLOT', 1, 'EV_ABS', 'ABS_MT_TRACKING_ID', 2) + @(& $fingers $From)
    $commands += & $inject ($down + @('EV_KEY', 'BTN_TOUCH', 1))
    $steps = 30
    foreach ($step in 1..$steps) {
        $commands += @{ id = 1; command = 'delay'; duration = 16 }
        $commands += & $inject @(& $fingers ($From + ($To - $From) * $step / $steps))
    }
    $commands += @{ id = 1; command = 'delay'; duration = 16 }
    $commands += & $inject @('EV_ABS', 'ABS_MT_SLOT', 0, 'EV_ABS', 'ABS_MT_TRACKING_ID', -1,
        'EV_ABS', 'ABS_MT_SLOT', 1, 'EV_ABS', 'ABS_MT_TRACKING_ID', -1, 'EV_KEY', 'BTN_TOUCH', 0)
    $commands += @{ id = 1; command = 'delay'; duration = 300 }

    $local = Join-Path $OutDir 'pinch.json'
    $remote = '/data/local/tmp/prodocs-pinch.json'
    $json = $commands | ForEach-Object { ConvertTo-Json -InputObject $_ -Depth 6 -Compress }
    [IO.File]::WriteAllText($local, (($json -join "`n") + "`n"))
    & $adb -s $Serial push $local $remote 2>&1 | Out-Null
    Remove-Item -LiteralPath $local
    $result = & $adb -s $Serial shell uinput $remote 2>&1
    $code = $LASTEXITCODE
    & $adb -s $Serial shell rm $remote
    if ($code -ne 0 -or $result) { throw "uinput: $($result -join ' | ')" }
}
