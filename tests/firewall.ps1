# Run in Windows PowerShell. Exercise real INetFwRule objects against an in-memory collection.
$ErrorActionPreference = 'Stop'
$source = Get-Content -Raw (Join-Path $PSScriptRoot '../src-tauri/src/firewall.ps1')
$body = $source.Substring(0, $source.IndexOf('$apply = $false'))
$body = $body.Replace('New-Object -ComObject HNetCfg.FwPolicy2', '$testPolicy')
$body = $body.Replace('[Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces()', '$testAdapters')
$body = $body.Replace('$hotspot = $null', '$scope = ''192.168.137.1''; $hotspot = $null')
if ($body.Contains('HNetCfg.FwPolicy2')) { throw 'Real firewall policy must never be used in this test' }
$run = [scriptblock]::Create($body + [Environment]::NewLine + '& $configure $Program $Port $Mode')
$rules = New-Object Collections.ArrayList
Add-Member -InputObject $rules -MemberType ScriptMethod -Name Remove -Value { param($name)
    $match = $this | Where-Object Name -eq $name
    if ($match) { $this.RemoveAt($this.IndexOf($match)) }
} -Force
$testPolicy = [pscustomobject]@{ Rules=$rules; CurrentProfileTypes=2; LocalPolicyModifyState=0 }
$testAdapters = @()
$path = 'C:\Program Files\O''Brien\CompanionDeck.exe'
function Assert-Result($expect, $port=7449, $mode='apply') {
    $items = @(& $run $path $port $mode)
    if ($items[-1] -ne $expect) { throw "Expected $expect, got $items" }
}
$apply = $false
Assert-Result 10
$apply = $true
Assert-Result 0
if ($rules.Count -ne 2 -or ($rules | Where-Object { $_.Profiles -ne 2 -or $_.RemoteAddresses -ne 'LocalSubnet' })) { throw 'LAN scope' }
$apply = $false
Assert-Result 0
Assert-Result 10 7555
$apply = $true
Assert-Result 0 7555
if ($rules.Count -ne 2 -or ($rules | Where-Object Protocol -eq 6).LocalPorts -ne '7555') { throw 'Port refresh' }
$testPolicy.CurrentProfileTypes = 4
Assert-Result 14
$alias = ([Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces() | Where-Object { $_.OperationalStatus -eq 'Up' -and $_.NetworkInterfaceType -ne 'Loopback' } | Select-Object -First 1).Name
$nic = [pscustomobject]@{Name=$alias;OperationalStatus='Up';NetworkInterfaceType='Wireless80211'}
$nic | Add-Member ScriptMethod GetIPProperties {
    [pscustomobject]@{GatewayAddresses=@();UnicastAddresses=@([pscustomobject]@{
        Address=[ipaddress]'192.168.137.1';PrefixOrigin='Manual';IPv4Mask=[ipaddress]'255.255.255.0'
    })}
}
$testAdapters = @($nic)
Assert-Result 0
$extra = @($rules | Where-Object Profiles -ne 2)
if ($extra.Count -ne 2 -or ($extra | Where-Object { $_.Interfaces[0] -ne $alias -or $_.RemoteAddresses -ne '192.168.137.0/255.255.255.0' })) { throw 'Hotspot scope' }
$apply = $false
Assert-Result 0
$path = 'C:\Moved\CompanionDeck.exe'
Assert-Result 10
$apply = $true
Assert-Result 0
if ($rules.Count -ne 4 -or ($rules | Where-Object ApplicationName -ne $path)) { throw 'Path refresh' }
$block = New-Object -ComObject HNetCfg.FwRule
$block.Name = 'Unrelated policy'
$block.ApplicationName = $path
$block.Enabled = $true
$block.Action = 0
$block.Direction = 1
$block.Protocol = 6
$block.LocalPorts = '*'
[void]$rules.Add($block)
Assert-Result 12
Assert-Result 0 7449 remove
if ($rules.Count -ne 1 -or $rules[0].Name -ne $block.Name) { throw 'Cleanup changed unrelated rules' }
'Firewall tests passed'
