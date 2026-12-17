param([string]$ActionBase64)

$ErrorActionPreference = 'Stop'
[Console]::InputEncoding = [Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
Add-Type -Path (Join-Path $PSScriptRoot 'WindowsInput.cs')
$script:BrightnessChecked = [DateTime]::MinValue
$script:BrightnessValue = $null

function Read-Brightness {
    try {
        Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightness -ErrorAction Stop |
            Where-Object Active | Select-Object -First 1
    } catch {
        return $null
    }
}

function Invoke-LegionTouchAction([string]$line) {
    $request = $null
    try {
        $request = ConvertFrom-Json -InputObject $line
        $data = $request.action
        $result = $null
        switch ($data.type) {
            'state' {
                $audio = $null
                try { $audio = [WindowsInput]::Audio($null, $false) } catch {}
                if (([DateTime]::UtcNow - $script:BrightnessChecked).TotalSeconds -ge 15) {
                    $brightness = Read-Brightness
                    $script:BrightnessValue = if ($brightness) { [int]$brightness.CurrentBrightness } else { $null }
                    $script:BrightnessChecked = [DateTime]::UtcNow
                }
                $result = @{
                    audio = $audio
                    brightness = $script:BrightnessValue
                    capsLock = [WindowsInput]::CapsLock()
                }
            }
            'key' {
                if ($data.context) { [WindowsInput]::RequireForeground([string]$data.context) }
                [WindowsInput]::Parse([string]$data.keys).Send()
            }
            'macro' {
                # Parse every step before sending any input.
                $sequence = @($data.steps | ForEach-Object { [WindowsInput]::Parse([string]$_) })
                foreach ($step in $sequence) {
                    if ($data.context) { [WindowsInput]::RequireForeground([string]$data.context) }
                    $step.Send()
                    Start-Sleep -Milliseconds 110
                }
            }
            'media' { [WindowsInput]::Parse([string]$data.command).Send() }
            'mouse' {
                foreach ($sample in $data.events) {
                    [WindowsInput]::SendMouse([int]$sample[0], [int]$sample[1], [int]$sample[2], [int]$sample[3])
                }
            }
            'volume' { $result = [WindowsInput]::Audio([int]$data.value, $false) }
            'mute' { $result = [WindowsInput]::Audio($null, $true) }
            'brightness' {
                $monitor = Read-Brightness
                if (-not $monitor) { throw 'The host has no display with Windows brightness control.' }
                $method = Get-CimInstance -Namespace root/WMI -ClassName WmiMonitorBrightnessMethods |
                    Where-Object InstanceName -EQ $monitor.InstanceName | Select-Object -First 1
                if (-not $method) { throw 'The host display does not expose brightness control.' }
                $response = Invoke-CimMethod -InputObject $method -MethodName WmiSetBrightness -Arguments @{
                    Timeout = [uint32]1; Brightness = [byte]$data.value
                }
                if ($response.ReturnValue -ne 0) { throw 'Windows could not change the display brightness.' }
                $script:BrightnessValue = [int]$data.value
                $result = @{ brightness = [int]$data.value }
            }
            'launch' {
                $process = New-Object System.Diagnostics.ProcessStartInfo
                $process.FileName = [string]$data.executable
                $process.UseShellExecute = $false
                [void][System.Diagnostics.Process]::Start($process)
            }
            default { throw 'Unknown Windows action.' }
        }
        [Console]::WriteLine((ConvertTo-Json -InputObject @{ id = $request.id; ok = $true; result = $result } -Compress -Depth 5))
    } catch {
        [Console]::WriteLine((ConvertTo-Json -InputObject @{ id = $request.id; ok = $false; error = $_.Exception.GetBaseException().Message } -Compress))
    }
}

if ($ActionBase64) {
    $actionJson = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($ActionBase64))
    Invoke-LegionTouchAction $actionJson
} else {
    while ($null -ne ($line = [Console]::ReadLine())) {
        Invoke-LegionTouchAction $line
    }
}
