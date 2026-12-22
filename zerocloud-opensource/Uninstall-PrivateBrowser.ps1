<#
.SYNOPSIS
    Completely removes ZeroCloud Private Browser shortcuts, isolated profile, and Tor proxy files.
    Leaves dnscrypt-proxy encrypted DNS untouched.
#>

Set-StrictMode -Version Latest
$ErrorActionPreference = "Continue"

Stop-Process -Name "zerocloud-tray" -Force -ErrorAction SilentlyContinue
Remove-ItemProperty -Path "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run" -Name "ZeroCloudTray" -ErrorAction SilentlyContinue

Get-CimInstance Win32_Process -ErrorAction SilentlyContinue |
    Where-Object { $_.CommandLine -match "ZeroCloudBrowser" } |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }

Start-Sleep -Seconds 1

foreach ($lnk in @(
    (Join-Path ([Environment]::GetFolderPath("Desktop")) "ZeroCloud Private Browser.lnk"),
    (Join-Path ([Environment]::GetFolderPath("Programs")) "ZeroCloud Private Browser.lnk")
)) {
    if (Test-Path $lnk) { Remove-Item $lnk -Force -ErrorAction SilentlyContinue }
}

$root = Join-Path $env:LOCALAPPDATA "ZeroCloudBrowser"
if (Test-Path $root) {
    Remove-Item $root -Recurse -Force -ErrorAction SilentlyContinue
}

Write-Output "[OK] ZeroCloud Private Browser cleanly uninstalled."
exit 0
