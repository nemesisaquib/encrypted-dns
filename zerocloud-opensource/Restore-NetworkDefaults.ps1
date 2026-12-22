<#
.SYNOPSIS
    Restores standard Windows automatic DNS and clears browser DoH policy locks.

.NOTES
    Run in PowerShell as Administrator.
#>

Set-StrictMode -Version Latest
$ErrorActionPreference = "Continue"

$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator
)
if (-not $isAdmin) {
    Write-Error "Please run PowerShell as Administrator and execute this script again."
    exit 1
}

schtasks /end /tn "ZeroCloudShield" 2>&1 | Out-Null
Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -match "^sing-box$|^tor$" } | Stop-Process -Force -ErrorAction SilentlyContinue

foreach ($regPath in @(
    "HKLM:\SOFTWARE\Policies\Google\Chrome",
    "HKLM:\SOFTWARE\Policies\BraveSoftware\Brave"
)) {
    if (Test-Path $regPath) {
        Remove-ItemProperty -Path $regPath -Name "DnsOverHttpsMode" -ErrorAction SilentlyContinue
        Remove-ItemProperty -Path $regPath -Name "DnsOverHttpsTemplates" -ErrorAction SilentlyContinue
        Remove-ItemProperty -Path $regPath -Name "WebRtcIPHandlingPolicy" -ErrorAction SilentlyContinue
        Remove-ItemProperty -Path $regPath -Name "QuicAllowed" -ErrorAction SilentlyContinue
        $proxySub = Join-Path $regPath "ProxySettings"
        if (Test-Path $proxySub) {
            Remove-Item -Path $proxySub -Recurse -Force -ErrorAction SilentlyContinue
        }
    }
}
foreach ($ffKey in @(
    "HKLM:\SOFTWARE\Policies\Mozilla\Firefox\DNSOverHTTPS",
    "HKLM:\SOFTWARE\Policies\Mozilla\Firefox\Proxy"
)) {
    if (Test-Path $ffKey) {
        Remove-Item -Path $ffKey -Recurse -Force -ErrorAction SilentlyContinue
    }
}

Get-NetAdapter | Where-Object {
    ($_.Status -eq "Up") -and ($_.InterfaceDescription -notmatch "VirtualBox|Hyper-V|VMware|Loopback")
} | ForEach-Object {
    Set-DnsClientServerAddress -InterfaceIndex $_.ifIndex -ResetServerAddresses -ErrorAction SilentlyContinue
    Write-Output "[OK] Restored automatic DNS on $($_.Name)"
}

Clear-DnsClientCache
Write-Output "[OK] Network DNS and browser DoH policies restored to Windows defaults."
exit 0
