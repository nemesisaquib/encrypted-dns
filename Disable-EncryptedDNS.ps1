<#
.SYNOPSIS
    Reverts Windows adapter DNS back to automatic (DHCP) and removes browser DoH locks.

.NOTES
    Run in PowerShell as Administrator.
#>

$ErrorActionPreference = "Stop"

$isAdmin = ([Security.Principal.WindowsPrincipal] [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator
)
if (-not $isAdmin) {
    Write-Error "Please run PowerShell as Administrator and execute this script again."
    exit 1
}

Get-NetAdapter | Where-Object {
    $_.InterfaceDescription -notmatch 'VirtualBox|Hyper-V|VMware|Loopback'
} | ForEach-Object {
    Set-DnsClientServerAddress -InterfaceIndex $_.ifIndex -ResetServerAddresses -ErrorAction SilentlyContinue
    Write-Host "Reset adapter $($_.Name) DNS to automatic (DHCP)"
}

foreach ($path in @("HKLM:\SOFTWARE\Policies\Google\Chrome", "HKLM:\SOFTWARE\Policies\BraveSoftware\Brave")) {
    Remove-ItemProperty -Path $path -Name "DnsOverHttpsMode" -ErrorAction SilentlyContinue
    Remove-ItemProperty -Path $path -Name "DnsOverHttpsTemplates" -ErrorAction SilentlyContinue
}
Remove-Item "HKLM:\SOFTWARE\Policies\Mozilla\Firefox\DNSOverHTTPS" -Recurse -Force -ErrorAction SilentlyContinue

$svc = Get-Service -Name "dnscrypt-proxy" -ErrorAction SilentlyContinue
if ($svc) {
    Stop-Service -Name "dnscrypt-proxy" -Force -ErrorAction SilentlyContinue
    Set-Service -Name "dnscrypt-proxy" -StartupType Manual -ErrorAction SilentlyContinue
}

Clear-DnsClientCache
Write-Host "Reverted DNS to router DHCP and cleared browser DoH locks." -ForegroundColor Green
