$ErrorActionPreference = 'Stop'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
try {
    Add-Type -Path (Join-Path $PSScriptRoot 'WindowsGamepad.cs')
    [WindowsGamepad]::Run((Join-Path $PSScriptRoot 'ViGEmClient.dll'))
} catch {
    [Console]::WriteLine('ERR The Windows gamepad helper could not start.')
    [Console]::Error.WriteLine($_.Exception.GetBaseException().Message)
}
