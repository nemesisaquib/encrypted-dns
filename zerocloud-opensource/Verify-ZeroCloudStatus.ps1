<#
.SYNOPSIS
    Audits the active ZeroCloud privacy stack: confirms zero Cloudflare processes,
    confirms zero system-wide VPN adapters, checks dnscrypt-proxy + adapter DNS,
    verifies Chrome/Brave/Firefox always-on 3-hop policies, and tests live Direct vs Tor IPs.
#>

Set-StrictMode -Version Latest
$ErrorActionPreference = "Continue"

Write-Output "=== ZeroCloud Privacy Stack Verification ==="

# 1. Cloudflare & unwanted system-wide VPN adapter check
$cfProcs = Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -match "cloudflare|warp" }
if ($cfProcs) {
    Write-Output "[WARN] Cloudflare processes still running:"
    $cfProcs | Select-Object Id, ProcessName, @{n='PM_MB';e={[math]::Round($_.PrivateMemorySize64/1MB,2)}} | Format-Table -AutoSize
} else {
    Write-Output "[OK] Zero Cloudflare / WARP processes running."
}

$vpnProcs = Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -match "^sing-box$|riseup|openvpn" }
if ($vpnProcs) {
    Write-Output "[WARN] System-wide VPN processes still running:"
    $vpnProcs | Select-Object Id, ProcessName | Format-Table -AutoSize
} else {
    Write-Output "[OK] Zero system-wide VPN processes running (Antigravity IDE stays direct, no logouts)."
}

# 2. Encrypted DNS & Adapter check
$dnsSvc = Get-Service -Name "dnscrypt-proxy" -ErrorAction SilentlyContinue
if ($dnsSvc) {
    Write-Output "[INFO] Service dnscrypt-proxy: $($dnsSvc.Status) (StartType=$($dnsSvc.StartType))"
} else {
    Write-Output "[WARN] dnscrypt-proxy service not found."
}

Get-DnsClientServerAddress -AddressFamily IPv4 | Where-Object {
    ($_.InterfaceAlias -match "^Ethernet$|^WiFi$") -or ($_.ServerAddresses -contains "127.0.0.1")
} | ForEach-Object {
    Write-Output "[INFO] Adapter $($_.InterfaceAlias) DNS: $($_.ServerAddresses -join ', ')"
}

# 3. RAM usage of privacy processes
$privProcs = Get-Process -ErrorAction SilentlyContinue | Where-Object {
    $_.ProcessName -match "dnscrypt-proxy|^tor$|^zerocloud-tray$"
}
if ($privProcs) {
    Write-Output "[INFO] Active privacy process memory (Private MB):"
    $privProcs | Select-Object Id, ProcessName, @{n='PM_MB';e={[math]::Round($_.PrivateMemorySize64/1MB,2)}} | Format-Table -AutoSize
}

# 4. Browser always-on proxy & leak-protection policy check
foreach ($base in @(
    "HKLM:\SOFTWARE\Policies\Google\Chrome",
    "HKLM:\SOFTWARE\Policies\BraveSoftware\Brave"
)) {
    $proxySub = Join-Path $base "ProxySettings"
    if (Test-Path $proxySub) {
        $ps = Get-ItemProperty $proxySub
        if (($ps.ProxyMode -eq "fixed_servers") -and ($ps.ProxyServer -match "127\.0\.0\.1:19080")) {
            Write-Output "[OK] Always-on browser 3-hop proxy policy active on $base ($($ps.ProxyServer))"
        } else {
            Write-Output "[WARN] Unexpected ProxySettings on $base"
        }
    } else {
        Write-Output "[INFO] Direct mode (no ProxySettings lock) on $base"
    }
}
$ffProxy = "HKLM:\SOFTWARE\Policies\Mozilla\Firefox\Proxy"
if (Test-Path $ffProxy) {
    $fp = Get-ItemProperty $ffProxy
    if (($fp.Mode -eq "manual") -and ($fp.SOCKSProxy -match "127\.0\.0\.1:19080")) {
        Write-Output "[OK] Always-on Firefox 3-hop proxy policy active ($($fp.SOCKSProxy), UseProxyForDNS=$($fp.UseProxyForDNS))"
    }
} else {
    Write-Output "[INFO] Direct mode (no Firefox Proxy lock)"
}

# 5. Live DNS (127.0.0.1 + system), Direct System IP, & Browser Router (19080) Tor Exit Check
try {
    $dnsLocal = Resolve-DnsName -Name "quad9.net" -Server "127.0.0.1" -Type A -QuickTimeout -ErrorAction Stop | Select-Object -First 1
    Write-Output "[OK] Encrypted local DNS (127.0.0.1) working (quad9.net -> $($dnsLocal.IPAddress))."
} catch {
    Write-Output "[!] Local encrypted DNS (127.0.0.1) failed: $_"
}

try {
    $dnsTest = Resolve-DnsName -Name "example.com" -Type A -QuickTimeout -ErrorAction Stop | Select-Object -First 1
    Write-Output "[OK] System DNS resolution working (example.com -> $($dnsTest.IPAddress))."
} catch {
    Write-Output "[!] System DNS resolution failed: $_"
}

try {
    $sysIp = Invoke-RestMethod -Uri "https://ipinfo.io/json" -TimeoutSec 8 -ErrorAction Stop
    Write-Output "[OK] System / Antigravity IDE direct IP: $($sysIp.ip) ($($sysIp.city), $($sysIp.country))"
} catch {
    Write-Output "[WARN] System IP check failed: $_"
}

$routerJson = curl.exe -s --max-time 12 --socks5-hostname 127.0.0.1:19080 https://check.torproject.org/api/ip 2>$null
if ($routerJson -match '"IsTor":true') {
    Write-Output "[OK] Browser 3-hop router (127.0.0.1:19080) hidden exit verified: $routerJson"
} elseif ($routerJson) {
    Write-Output "[INFO] Browser router (127.0.0.1:19080) paused / direct mode: $routerJson"
} else {
    Write-Output "[WARN] Browser router 127.0.0.1:19080 did not respond (is ZeroCloudTray running?)."
}
