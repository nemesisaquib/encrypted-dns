<#
.SYNOPSIS
    Installs Cloudflare WARP (1.1.1.1 full encrypted tunnel) and connects it in
    always-on warp+doh mode so your Wi-Fi router and ISP cannot see any websites
    or destination IPs from any browser or app on Windows.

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

function Find-WarpCli {
    $candidates = @(
        "$env:ProgramFiles\Cloudflare\Cloudflare WARP\warp-cli.exe",
        "$env:ProgramFiles\Cloudflare\Cloudflare One\warp-cli.exe",
        "${env:ProgramFiles(x86)}\Cloudflare\Cloudflare WARP\warp-cli.exe"
    )
    $found = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
    if ($found) { return $found }
    $deep = Get-ChildItem "$env:ProgramFiles\Cloudflare" -Filter "warp-cli.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($deep) { return $deep.FullName }
    return $null
}

Write-Host "[1/4] Checking / installing Cloudflare WARP..." -ForegroundColor Cyan
$warpCli = Find-WarpCli
if (-not $warpCli) {
    winget install --exact Cloudflare.Warp --accept-package-agreements --accept-source-agreements --silent
    Start-Sleep -Seconds 3
    $warpCli = Find-WarpCli
}

if (-not $warpCli) {
    Write-Error "Cloudflare WARP CLI (warp-cli.exe) was not found after install."
    exit 1
}

Write-Host "[2/4] Ensuring CloudflareWARP service is running & Automatic at boot..." -ForegroundColor Cyan
$svc = Get-Service -Name "CloudflareWARP" -ErrorAction SilentlyContinue
if ($svc) {
    Set-Service -Name "CloudflareWARP" -StartupType Automatic -ErrorAction SilentlyContinue
    if ($svc.Status -ne "Running") {
        Start-Service -Name "CloudflareWARP" -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 2
    }
}

Write-Host "[3/4] Registering client & enabling full encrypted warp+doh tunnel..." -ForegroundColor Cyan
$ErrorActionPreference = "Continue"
& $warpCli --accept-tos registration show *> $null
if ($LASTEXITCODE -ne 0) {
    & $warpCli --accept-tos registration new
}
& $warpCli --accept-tos mode warp+doh
& $warpCli --accept-tos connect
$ErrorActionPreference = "Stop"

# Launch tray app if not already running so user has system tray toggle
$gui = Join-Path (Split-Path -Parent $warpCli) "Cloudflare WARP.exe"
if ((Test-Path $gui) -and -not (Get-Process -Name "Cloudflare WARP" -ErrorAction SilentlyContinue)) {
    Start-Process $gui | Out-Null
}

Write-Host "[4/4] Verifying encrypted tunnel status (waiting up to 12s)..." -ForegroundColor Cyan
$warpOn = $false
for ($i = 1; $i -le 12; $i++) {
    try {
        $trace = (Invoke-WebRequest -Uri "https://www.cloudflare.com/cdn-cgi/trace" -UseBasicParsing -TimeoutSec 4).Content
        if ($trace -match "warp=on") {
            $warpOn = $true
            break
        }
    } catch { }
    Start-Sleep -Seconds 1
}

& $warpCli --accept-tos status
if ($warpOn) {
    Write-Host "`nVERIFIED: warp=on! All browsers & apps are now encrypted end-to-end against your Wi-Fi router & ISP." -ForegroundColor Green
} else {
    Write-Warning "WARP installed & connect requested, but trace did not report warp=on yet. Check the Cloudflare WARP tray icon and toggle it ON."
}
