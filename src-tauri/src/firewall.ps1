# Embedded at build time. No script is loaded from the portable installation at runtime.
param([string]$Program, [int]$Port, [string]$Mode)
$ErrorActionPreference = 'Stop'
if ($Mode -notin 'apply','check','remove' -or $Port -lt 1024 -or $Port -gt 65535) { exit 1 }

$configure = {
    param($Program, $Port, $Mode)
    $ErrorActionPreference = 'Stop'
    $group = 'Companion Deck (app.legiontouch.remote)'
    $policy = New-Object -ComObject HNetCfg.FwPolicy2
    $prefix = 'Companion Deck - '
    $owned = @{}
    $blocked = $false
    foreach ($rule in $policy.Rules) {
        if ($rule.Grouping -eq $group -and $rule.Name -match '^Companion Deck - (LAN|Hotspot) (TCP|UDP)$') {
            if ($owned.ContainsKey($rule.Name)) { return 16 }
            $owned[$rule.Name] = $rule
        } elseif ($rule.Name -match '^Companion Deck - (LAN|Hotspot) (TCP|UDP)$') {
            return 16
        } elseif ($rule.Enabled -and $rule.Direction -eq 1 -and $rule.Action -eq 0 -and
            $rule.ApplicationName -eq $Program -and ($rule.Profiles -band $policy.CurrentProfileTypes) -and
            $rule.Protocol -in 6,17,256 -and $rule.LocalPorts -in '*',$null,([string]$Port),'7942') {
            $blocked = $true
        }
    }
    if ($Mode -eq 'remove') {
        if (!$owned.Count) { return 0 }
        if (!$apply) { return 10 }
        foreach ($name in $owned.Keys) { $policy.Rules.Remove($name) }
        return 0
    }
    if ($blocked) { return 12 }
    if ($policy.LocalPolicyModifyState -ne 0) { return 15 }

    # ICS uses a manually assigned /24 on a Wi-Fi interface without a gateway.
    # A public upstream adapter, even on the same subnet, must never qualify.
    $scope = [Microsoft.Win32.Registry]::GetValue(
        'HKEY_LOCAL_MACHINE\SYSTEM\CurrentControlSet\Services\SharedAccess\Parameters',
        'ScopeAddress', '192.168.137.1')
    $hotspot = $null
    foreach ($nic in [Net.NetworkInformation.NetworkInterface]::GetAllNetworkInterfaces()) {
        if ($nic.OperationalStatus -ne 'Up' -or $nic.NetworkInterfaceType -ne 'Wireless80211') { continue }
        $props = $nic.GetIPProperties()
        if ($props.GatewayAddresses.Count) { continue }
        foreach ($ip in $props.UnicastAddresses) {
            if ($ip.Address.AddressFamily -eq 'InterNetwork' -and $ip.PrefixOrigin -eq 'Manual' -and
                $ip.Address.ToString() -eq $scope -and $ip.IPv4Mask.ToString() -eq '255.255.255.0') {
                $hotspot = $nic.Name
            }
        }
    }

    if (!$hotspot -and !($policy.CurrentProfileTypes -band 2)) { return 14 }
    $pending = @()
    foreach ($kind in 'LAN','Hotspot') {
        if ($kind -eq 'Hotspot' -and !$hotspot) { continue }
        foreach ($proto in 'TCP','UDP') {
            $new = New-Object -ComObject HNetCfg.FwRule
            $new.Name = $prefix + $kind + ' ' + $proto
            $new.Grouping = $group
            $new.ApplicationName = $Program
            $new.Direction = 1
            $new.Action = 1
            $new.Protocol = if ($proto -eq 'TCP') { 6 } else { 17 }
            $new.LocalPorts = if ($proto -eq 'TCP') { [string]$Port } else { '7942' }
            $new.Profiles = 2
            $new.RemoteAddresses = 'LocalSubnet'
            if ($kind -eq 'Hotspot') {
                $new.Profiles = 2147483647
                $new.Interfaces = [object[]]@($hotspot)
                $new.RemoteAddresses = $scope.Substring(0,$scope.LastIndexOf('.') + 1) + '0/24'
                # Discovery also receives broadcasts, so only constrain TCP to the unicast IP.
                if ($proto -eq 'TCP') { $new.LocalAddresses = $scope }
            }
            $new.Enabled = $true
            $old = $owned[$new.Name]
            $same = $null -ne $old
            foreach ($field in 'ApplicationName','Direction','Action','Protocol','LocalPorts',
                'Profiles','RemoteAddresses','LocalAddresses','Interfaces','Enabled','InterfaceTypes','EdgeTraversal') {
                if ($same -and [string]$old.$field -ne [string]$new.$field) { $same = $false }
            }
            if (!$same) { $pending += $new }
        }
    }
    $stale = @($owned.Values | Where-Object {
        !$hotspot -and $_.Name -like 'Companion Deck - Hotspot *' -and
        ($_.ApplicationName -ne $Program -or ($_.Protocol -eq 6 -and $_.LocalPorts -ne [string]$Port))
    })
    if (!$pending.Count -and !$stale.Count) { return 0 }
    if (!$apply) { return 10 }
    $changed = @()
    try {
        foreach ($old in $stale) {
            $policy.Rules.Remove($old.Name)
            $changed += $old.Name
        }
        foreach ($new in $pending) {
            if ($owned.ContainsKey($new.Name)) { $policy.Rules.Remove($new.Name) }
            $changed += $new.Name
            $policy.Rules.Add($new)
        }
    } catch {
        foreach ($name in $changed) {
            try { $policy.Rules.Remove($name) } catch {}
            if ($owned.ContainsKey($name)) { $policy.Rules.Add($owned[$name]) }
        }
        throw
    }
    return 0
}

$apply = $false
$result = & $configure $Program $Port $Mode
if ($Mode -eq 'check') { exit $result }
if ($result -ne 10) { exit $result }
# Elevate only the embedded rule operation. Keep the host and its input helpers unprivileged.
$units = [int[]]$Program.ToCharArray() -join ','
$safePath = '(-join [char[]]@(' + $units + '))'
$command = '$apply=$true; $configure={' + $configure.ToString() + '}; exit (& $configure ' +
    $safePath + ' ' + $Port + ' ' + $Mode + ')'
$argsLine = '-NoProfile -NonInteractive -Command ' + [char]34 + $command + [char]34
try {
    $process = Start-Process -FilePath (Join-Path $PSHOME 'powershell.exe') -Verb RunAs -WindowStyle Hidden -ArgumentList $argsLine -PassThru -Wait
} catch {
    if ($_.Exception.GetBaseException().NativeErrorCode -eq 1223) { exit 11 }
    throw
}
if ($process.ExitCode -ne 0) { exit $process.ExitCode }
if ((& $configure $Program $Port $Mode) -ne 0) { exit 13 }
exit 0
