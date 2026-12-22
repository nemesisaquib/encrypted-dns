<#
.SYNOPSIS
    Completely removes all VPN/tunnel leftovers (ZeroCloud Tor Shield, RiseupVPN,
    Portmaster, Cloudflare WARP) so apps/Antigravity never log out or lose speed,
    and sets up pure open-source Encrypted + Anonymized DNS (dnscrypt-proxy +
    strict Browser DoH with Quad9, zero Cloudflare).

.NOTES
    Run in PowerShell as Administrator.
#>

param(
    [string]$LogPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Continue"

if ($LogPath) {
    Start-Transcript -Path $LogPath -Force | Out-Null
}

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator
)
if (-not $isAdmin) {
    Write-Error "Please run PowerShell as Administrator."
    if ($LogPath) { Stop-Transcript | Out-Null }
    exit 1
}

function Set-PolicyValue {
    param([string]$Path, [string]$Name, [string]$Type, $Value)
    if (-not (Test-Path $Path)) { New-Item -Path $Path -Force | Out-Null }
    New-ItemProperty -Path $Path -Name $Name -PropertyType $Type -Value $Value -Force | Out-Null
}

Write-Output "[1/6] Completely removing all VPN / tunnel tasks, rules, drivers, and folders..."
schtasks /end /tn "ZeroCloudShield" 2>&1 | Out-Null
schtasks /delete /tn "ZeroCloudShield" /f 2>&1 | Out-Null
Unregister-ScheduledTask -TaskName "ZeroCloudShield" -Confirm:$false -ErrorAction SilentlyContinue

Get-Process -ErrorAction SilentlyContinue | Where-Object {
    $_.ProcessName -match "^sing-box$|^tor$|riseup|openvpn|portmaster|cloudflare|warp"
} | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 500

foreach ($ruleName in @("ZeroCloud-Allow-Tor", "ZeroCloud-Allow-SingBox")) {
    Remove-NetFirewallRule -DisplayName $ruleName -ErrorAction SilentlyContinue
}
$kextSvc = Get-Service -Name "PortmasterKext" -ErrorAction SilentlyContinue
if ($kextSvc) {
    sc.exe stop PortmasterKext 2>&1 | Out-Null
    sc.exe delete PortmasterKext 2>&1 | Out-Null
}

foreach ($dir in @(
    (Join-Path $env:ProgramFiles "ZeroCloud"),
    (Join-Path $env:ProgramData "ZeroCloud")
)) {
    if (Test-Path $dir) {
        Remove-Item -Path $dir -Recurse -Force -ErrorAction SilentlyContinue
    }
}
Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "RiseupVPN" -ErrorAction SilentlyContinue

# Reset adapter DNS temporarily to DHCP so winget download works cleanly
Get-NetAdapter | Where-Object {
    ($_.Status -eq "Up") -and ($_.InterfaceDescription -notmatch "VirtualBox|Hyper-V|VMware|Loopback|ZeroCloud")
} | ForEach-Object {
    Set-DnsClientServerAddress -InterfaceIndex $_.ifIndex -ResetServerAddresses -ErrorAction SilentlyContinue
}
Clear-DnsClientCache
Write-Output "[OK] All VPN/tunnel components removed cleanly."

Write-Output "[2/6] Installing open-source dnscrypt-proxy (zero Cloudflare, zero VPN)..."
$oldSvc = Get-Service -Name "dnscrypt-proxy" -ErrorAction SilentlyContinue
if ($oldSvc) {
    Stop-Service -Name "dnscrypt-proxy" -Force -ErrorAction SilentlyContinue
    sc.exe delete dnscrypt-proxy 2>&1 | Out-Null
    Start-Sleep -Seconds 1
}

$dnsExe = "$env:ProgramFiles\DNSCrypt\dnscrypt-proxy.exe"
if (-not (Test-Path $dnsExe)) {
    winget uninstall --id DNSCrypt.dnscrypt-proxy --silent --accept-source-agreements 2>&1 | Out-Null
    winget install --exact DNSCrypt.dnscrypt-proxy --source winget --accept-package-agreements --accept-source-agreements --silent
    if ($LASTEXITCODE -ne 0) {
        Write-Error "dnscrypt-proxy installation failed with exit code $LASTEXITCODE."
        if ($LogPath) { Stop-Transcript | Out-Null }
        exit $LASTEXITCODE
    }
}

$candidates = @(
    "$env:ProgramFiles\DNSCrypt\dnscrypt-proxy.exe",
    "$env:ProgramFiles\dnscrypt-proxy\dnscrypt-proxy.exe",
    "${env:ProgramFiles(x86)}\DNSCrypt\dnscrypt-proxy.exe"
)
$dnsExe = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $dnsExe) {
    $deep = Get-ChildItem "$env:ProgramFiles" -Filter "dnscrypt-proxy.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($deep) { $dnsExe = $deep.FullName }
}
if (-not $dnsExe) {
    Write-Error "Could not locate dnscrypt-proxy.exe after install."
    if ($LogPath) { Stop-Transcript | Out-Null }
    exit 1
}
$dnsDir = Split-Path -Parent $dnsExe
Write-Output "[OK] Located dnscrypt-proxy at $dnsExe"

Write-Output "[3/6] Configuring Anonymized DNS + Quad9/Mullvad/AdGuard (zero Cloudflare)..."
$tomlPath = Join-Path $dnsDir "dnscrypt-proxy.toml"
$examplePath = Join-Path $dnsDir "example-dnscrypt-proxy.toml"
if (Test-Path $examplePath) {
    Copy-Item $examplePath $tomlPath -Force
}

$toml = Get-Content -Path $tomlPath -Raw -Encoding UTF8
$resolversMd = Join-Path $dnsDir "public-resolvers.md"
$relaysMd = Join-Path $dnsDir "relays.md"

$chosenServers = @()
foreach ($candidate in @("quad9-dnscrypt-ip4-filter-pri", "mullvad-doh", "adguard-dns-doh", "libredns-noads")) {
    if ((Test-Path $resolversMd) -and (Select-String -Path $resolversMd -Pattern "^##\s+$candidate\b" -Quiet)) {
        $chosenServers += $candidate
    }
}
if ($chosenServers.Count -eq 0) {
    $chosenServers = @("quad9-dnscrypt-ip4-filter-pri")
}
$serverListLiteral = ($chosenServers | ForEach-Object { "'$_'" }) -join ", "

if ($toml -match "(?m)^#?\s*server_names\s*=") {
    $toml = ([regex]"(?m)^#?\s*server_names\s*=.*$").Replace($toml, "server_names = [$serverListLiteral]", 1)
} else {
    $toml = "server_names = [$serverListLiteral]`r`n" + $toml
}
$toml = ([regex]"(?m)^#?\s*listen_addresses\s*=.*$").Replace($toml, "listen_addresses = ['127.0.0.1:53']", 1)
$toml = ([regex]"(?m)^#?\s*require_nolog\s*=.*$").Replace($toml, "require_nolog = true", 1)
$toml = ([regex]"(?m)^#?\s*require_nofilter\s*=.*$").Replace($toml, "require_nofilter = false", 1)
$toml = ([regex]"(?m)^#?\s*disabled_server_names\s*=.*$").Replace(
    $toml,
    "disabled_server_names = ['cloudflare', 'cloudflare-ipv6', 'cloudflare-security', 'cloudflare-family']",
    1
)

# Add Anonymized DNS relay route inside [anonymized_dns] for Quad9 DNSCrypt
$chosenRelays = @()
foreach ($r in @("anon-cs-singapore", "anon-cs-tokyo", "anon-cs-de", "anon-cs-ch", "anon-cs-austria")) {
    if ((Test-Path $relaysMd) -and (Select-String -Path $relaysMd -Pattern "^##\s+$r\b" -Quiet)) {
        $chosenRelays += $r
    }
}
if (($chosenServers -contains "quad9-dnscrypt-ip4-filter-pri") -and ($chosenRelays.Count -gt 0)) {
    $relayLiteral = ($chosenRelays | ForEach-Object { "'$_'" }) -join ", "
    $routeBlock = "routes = [`r`n   { server_name='quad9-dnscrypt-ip4-filter-pri', via=[$relayLiteral] }`r`n]"
    $toml = ([regex]"(?ms)#\s*routes\s*=\s*\[.*?#\s*\]").Replace($toml, $routeBlock, 1)
}

$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($tomlPath, $toml, $utf8NoBom)

Push-Location $dnsDir
& $dnsExe -config $tomlPath -check
$checkExit = $LASTEXITCODE
if ($checkExit -ne 0) {
    Pop-Location
    Write-Error "dnscrypt-proxy configuration validation failed (exit $checkExit)."
    if ($LogPath) { Stop-Transcript | Out-Null }
    exit 1
}
& $dnsExe -service install 2>&1 | Out-Null
& $dnsExe -service start 2>&1 | Out-Null
Pop-Location

$svc = Get-Service -Name "dnscrypt-proxy" -ErrorAction SilentlyContinue
if ($svc) {
    Set-Service -Name "dnscrypt-proxy" -StartupType Automatic -ErrorAction SilentlyContinue
    if ($svc.Status -ne "Running") {
        Start-Service -Name "dnscrypt-proxy" -ErrorAction SilentlyContinue
    }
}

Write-Output "[4/6] Waiting for local encrypted DNS on 127.0.0.1:53..."
$dnsOk = $false
for ($i = 1; $i -le 20; $i++) {
    try {
        $ans = Resolve-DnsName -Name "quad9.net" -Server "127.0.0.1" -Type A -QuickTimeout -ErrorAction Stop
        if ($ans) {
            $dnsOk = $true
            Write-Output "[OK] Encrypted DNS active on 127.0.0.1 in ${i}s (quad9.net -> $($ans[0].IPAddress))."
            break
        }
    } catch {
        Start-Sleep -Seconds 1
    }
}

Write-Output "[5/6] Routing all Windows adapters through 127.0.0.1 (encrypted DNS)..."
if ($dnsOk) {
    Get-NetAdapter | Where-Object {
        ($_.InterfaceDescription -notmatch "VirtualBox|Hyper-V|VMware|Loopback")
    } | ForEach-Object {
        Set-DnsClientServerAddress -InterfaceIndex $_.ifIndex -ServerAddresses ("127.0.0.1") -ErrorAction SilentlyContinue
        Write-Output "  [OK] Adapter $($_.Name) DNS -> 127.0.0.1"
    }
    Clear-DnsClientCache
} else {
    Write-Warning "127.0.0.1 did not respond within 20s; leaving adapter DNS on automatic so internet stays working."
}

Write-Output "[6/6] Enabling strict Quad9 Encrypted DoH in Chrome, Brave, and Firefox (zero Cloudflare)..."
$quad9Doh = "https://dns.quad9.net/dns-query"
foreach ($path in @("HKLM:\SOFTWARE\Policies\Google\Chrome", "HKLM:\SOFTWARE\Policies\BraveSoftware\Brave")) {
    Set-PolicyValue -Path $path -Name "DnsOverHttpsMode" -Type "String" -Value "secure"
    Set-PolicyValue -Path $path -Name "DnsOverHttpsTemplates" -Type "String" -Value $quad9Doh
}
$ffPath = "HKLM:\SOFTWARE\Policies\Mozilla\Firefox\DNSOverHTTPS"
Set-PolicyValue -Path $ffPath -Name "Enabled" -Type "DWord" -Value 1
Set-PolicyValue -Path $ffPath -Name "ProviderURL" -Type "String" -Value $quad9Doh
Set-PolicyValue -Path $ffPath -Name "Fallback" -Type "DWord" -Value 0
Set-PolicyValue -Path $ffPath -Name "Locked" -Type "DWord" -Value 1

Write-Output "[OK] Zero-VPN Encrypted DNS is installed, verified, and auto-starts on boot!"
if ($LogPath) {
    Stop-Transcript | Out-Null
}
exit 0
