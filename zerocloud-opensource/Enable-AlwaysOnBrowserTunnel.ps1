<#
.SYNOPSIS
    Makes normal Brave, Google Chrome, and Mozilla Firefox windows ALWAYS route through
    ZeroCloud's local 3-hop router (127.0.0.1:19080 -> Tor 127.0.0.1:19050),
    without adding any Windows VPN adapter or touching Antigravity IDE.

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

Write-Output "[1/4] Verifying ZeroCloudTray SOCKS5 router is listening on 127.0.0.1:19080..."
$routerUp = $false
try {
    $tcp = New-Object System.Net.Sockets.TcpClient
    $ar = $tcp.BeginConnect("127.0.0.1", 19080, $null, $null)
    $routerUp = $ar.AsyncWaitHandle.WaitOne(500, $false) -and $tcp.Connected
    $tcp.Close()
} catch {}

if (-not $routerUp) {
    Write-Error "ZeroCloudTray (127.0.0.1:19080) must be running before locking browser proxy policies."
    if ($LogPath) { Stop-Transcript | Out-Null }
    exit 1
}
Write-Output "[OK] ZeroCloudTray router active on 127.0.0.1:19080."

Write-Output "[2/4] Configuring Brave & Google Chrome always-on browser proxy policies..."
foreach ($base in @(
    "HKLM:\SOFTWARE\Policies\BraveSoftware\Brave",
    "HKLM:\SOFTWARE\Policies\Google\Chrome"
)) {
    $proxySub = Join-Path $base "ProxySettings"
    Set-PolicyValue -Path $proxySub -Name "ProxyMode" -Type "String" -Value "fixed_servers"
    Set-PolicyValue -Path $proxySub -Name "ProxyServer" -Type "String" -Value "socks5://127.0.0.1:19080"
    Set-PolicyValue -Path $proxySub -Name "ProxyBypassList" -Type "String" -Value "localhost,127.0.0.1"

    # Also block WebRTC non-proxied UDP & QUIC HTTP/3 leaks, and route DNS cleanly inside SOCKS5
    Set-PolicyValue -Path $base -Name "WebRtcIPHandlingPolicy" -Type "String" -Value "disable_non_proxied_udp"
    Set-PolicyValue -Path $base -Name "QuicAllowed" -Type "DWord" -Value 0
    Set-PolicyValue -Path $base -Name "DnsOverHttpsMode" -Type "String" -Value "off"
    Remove-ItemProperty -Path $base -Name "DnsOverHttpsTemplates" -ErrorAction SilentlyContinue
}
Write-Output "[OK] Brave & Chrome normal windows now route through 127.0.0.1:19080."

Write-Output "[3/4] Configuring Mozilla Firefox always-on SOCKS5 + remote DNS policy..."
$ffProxy = "HKLM:\SOFTWARE\Policies\Mozilla\Firefox\Proxy"
Set-PolicyValue -Path $ffProxy -Name "Mode" -Type "String" -Value "manual"
Set-PolicyValue -Path $ffProxy -Name "SOCKSProxy" -Type "String" -Value "127.0.0.1:19080"
Set-PolicyValue -Path $ffProxy -Name "SOCKSVersion" -Type "DWord" -Value 5
Set-PolicyValue -Path $ffProxy -Name "UseProxyForDNS" -Type "DWord" -Value 1
Set-PolicyValue -Path $ffProxy -Name "Locked" -Type "DWord" -Value 1

$ffDoh = "HKLM:\SOFTWARE\Policies\Mozilla\Firefox\DNSOverHTTPS"
Set-PolicyValue -Path $ffDoh -Name "Enabled" -Type "DWord" -Value 0
Set-PolicyValue -Path $ffDoh -Name "Locked" -Type "DWord" -Value 1
Write-Output "[OK] Firefox normal windows now route through 127.0.0.1:19080."

Write-Output "[4/4] Done! Normal browser windows use 3-hop tunnel; Antigravity IDE stays direct."
if ($LogPath) {
    Stop-Transcript | Out-Null
}
exit 0
