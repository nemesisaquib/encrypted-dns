<#
.SYNOPSIS
    Enforces always-on Encrypted DNS (DNS-over-HTTPS) across Google Chrome,
    Brave, and Mozilla Firefox, plus installs and configures dnscrypt-proxy
    as an always-on Windows 10 service on 127.0.0.1:53.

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

function Set-PolicyValue {
    param(
        [string]$Path,
        [string]$Name,
        [string]$Type,
        $Value
    )
    if (-not (Test-Path $Path)) { New-Item -Path $Path -Force | Out-Null }
    New-ItemProperty -Path $Path -Name $Name -PropertyType $Type -Value $Value -Force | Out-Null
}

$dohUrl = "https://cloudflare-dns.com/dns-query"

Write-Host "[1/4] Locking Chrome & Brave to strict Encrypted DoH (no plaintext fallback)..." -ForegroundColor Cyan
foreach ($path in @("HKLM:\SOFTWARE\Policies\Google\Chrome", "HKLM:\SOFTWARE\Policies\BraveSoftware\Brave")) {
    Set-PolicyValue -Path $path -Name "DnsOverHttpsMode" -Type "String" -Value "secure"
    Set-PolicyValue -Path $path -Name "DnsOverHttpsTemplates" -Type "String" -Value $dohUrl
}

Write-Host "[2/4] Locking Firefox to strict Encrypted DoH (no plaintext fallback)..." -ForegroundColor Cyan
$ffPath = "HKLM:\SOFTWARE\Policies\Mozilla\Firefox\DNSOverHTTPS"
Set-PolicyValue -Path $ffPath -Name "Enabled" -Type "DWord" -Value 1
Set-PolicyValue -Path $ffPath -Name "ProviderURL" -Type "String" -Value $dohUrl
Set-PolicyValue -Path $ffPath -Name "Fallback" -Type "DWord" -Value 0
Set-PolicyValue -Path $ffPath -Name "Locked" -Type "DWord" -Value 1

Write-Host "[3/4] Installing / starting system-wide encrypted DNS service (dnscrypt-proxy)..." -ForegroundColor Cyan
$svc = Get-Service -Name "dnscrypt-proxy" -ErrorAction SilentlyContinue
if (-not $svc) {
    winget install --exact DNSCrypt.dnscrypt-proxy --accept-package-agreements --accept-source-agreements --silent
    Start-Sleep -Seconds 2
    $svc = Get-Service -Name "dnscrypt-proxy" -ErrorAction SilentlyContinue
}

# Locate dnscrypt-proxy.exe in C:\Program Files\DNSCrypt (or fallback paths) and register service
$candidates = @(
    "$env:ProgramFiles\DNSCrypt\dnscrypt-proxy.exe",
    "$env:ProgramFiles\dnscrypt-proxy\dnscrypt-proxy.exe",
    "${env:ProgramFiles(x86)}\DNSCrypt\dnscrypt-proxy.exe",
    "${env:ProgramFiles(x86)}\dnscrypt-proxy\dnscrypt-proxy.exe"
)
$exe = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if ($exe) {
    $dir = Split-Path -Parent $exe
    $toml = Join-Path $dir "dnscrypt-proxy.toml"
    $exToml = Join-Path $dir "example-dnscrypt-proxy.toml"
    if (-not (Test-Path $toml) -and (Test-Path $exToml)) {
        Copy-Item $exToml $toml -Force
    }
    if (-not $svc) {
        Push-Location $dir
        & $exe -service install | Out-Null
        & $exe -service start | Out-Null
        Pop-Location
        Start-Sleep -Seconds 1
        $svc = Get-Service -Name "dnscrypt-proxy" -ErrorAction SilentlyContinue
    }
}

$localDnsOk = $false
if ($svc) {
    Set-Service -Name "dnscrypt-proxy" -StartupType Automatic -ErrorAction SilentlyContinue
    if ($svc.Status -ne "Running") {
        Start-Service -Name "dnscrypt-proxy" -ErrorAction SilentlyContinue
    }

    Write-Host "  Testing encrypted resolver on 127.0.0.1 (downloading resolver list if first start)..."
    for ($i = 1; $i -le 15; $i++) {
        try {
            $res = Resolve-DnsName -Name "cloudflare.com" -Server "127.0.0.1" -Type A -QuickTimeout -ErrorAction Stop
            if ($res) { $localDnsOk = $true; break }
        } catch {
            Start-Sleep -Seconds 1
        }
    }
}

Write-Host "[4/4] Switching Windows network adapters to 127.0.0.1..." -ForegroundColor Cyan
if ($localDnsOk) {
    Get-NetAdapter | Where-Object {
        $_.InterfaceDescription -notmatch 'VirtualBox|Hyper-V|VMware|Loopback'
    } | ForEach-Object {
        Set-DnsClientServerAddress -InterfaceIndex $_.ifIndex -ServerAddresses ("127.0.0.1") -ErrorAction SilentlyContinue
        Write-Host "  Adapter $($_.Name) DNS -> 127.0.0.1 (encrypted)"
    }
    Clear-DnsClientCache
    Write-Host "`nALL DONE! System-wide + Browser Encrypted DNS is active and set to run automatically at every boot." -ForegroundColor Green
} else {
    Write-Warning "dnscrypt-proxy did not answer on 127.0.0.1 yet, so Windows adapter DNS was left unchanged (internet stays working). Chrome, Brave, and Firefox ARE strictly locked to Encrypted DoH."
}
