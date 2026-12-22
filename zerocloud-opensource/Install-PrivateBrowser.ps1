<#
.SYNOPSIS
    Installs ZeroCloud Browser Router & Tor Engine (3-hop browser-only SOCKS5 anonymity)
    with ZERO system-wide VPN adapters and ZERO impact on Antigravity IDE, games, or system apps.

    - Leaves dnscrypt-proxy active for system-wide encrypted DNS (Quad9 Anonymized DNS).
    - Installs purely into %LOCALAPPDATA%\ZeroCloudBrowser (no UAC needed for daily toggling).
    - Stages ZeroCloudTray (127.0.0.1:19080) with auto-start on login.
    - Also creates an optional isolated "ZeroCloud Private Browser" shortcut on Desktop & Start Menu.
#>

param(
    [string]$SourceDir = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Continue"

$installRoot = Join-Path $env:LOCALAPPDATA "ZeroCloudBrowser"
$torDir = Join-Path $installRoot "tor"
$dataDir = Join-Path $installRoot "data"
$torDataDir = Join-Path $installRoot "tor_data"
$profileDir = Join-Path $installRoot "brave-profile"

Write-Output "[1/4] Staging Tor Expert Bundle into $installRoot..."
New-Item -ItemType Directory -Path $installRoot, $torDir, $dataDir, $torDataDir, $profileDir -Force | Out-Null

$torExeLocal = Join-Path $torDir "tor.exe"
$copiedFromSource = $false
if ($SourceDir -and (Test-Path (Join-Path $SourceDir "tor\tor\tor.exe"))) {
    $torSrc = Join-Path $SourceDir "tor\tor"
    $geoSrc = Join-Path $SourceDir "tor\data"
    Copy-Item "$torSrc\*" $torDir -Recurse -Force
    if (Test-Path (Join-Path $geoSrc "geoip")) { Copy-Item (Join-Path $geoSrc "geoip") (Join-Path $dataDir "geoip") -Force }
    if (Test-Path (Join-Path $geoSrc "geoip6")) { Copy-Item (Join-Path $geoSrc "geoip6") (Join-Path $dataDir "geoip6") -Force }
    $copiedFromSource = $true
}

if (-not $copiedFromSource -and -not (Test-Path $torExeLocal)) {
    Write-Output "[INFO] Downloading official Tor Expert Bundle from torproject.org..."
    $ProgressPreference = "SilentlyContinue"
    $torPage = (Invoke-WebRequest -UseBasicParsing -Uri "https://www.torproject.org/download/tor/" -TimeoutSec 20).Content
    $m = [regex]::Match($torPage, 'https://[^"''\s>]+tor-expert-bundle-windows-x86_64[^"''\s>]+\.tar\.gz')
    if (-not $m.Success) {
        Write-Error "Could not locate Tor Expert Bundle download URL."
        exit 1
    }
    $tmp = Join-Path $env:TEMP "zerocloud-tor-dl"
    New-Item -ItemType Directory -Path $tmp -Force | Out-Null
    Invoke-WebRequest -Uri $m.Value -OutFile "$tmp\tor.tar.gz"
    tar -xzf "$tmp\tor.tar.gz" -C $tmp
    Copy-Item "$tmp\tor\*" $torDir -Recurse -Force
    if (Test-Path "$tmp\data\geoip") { Copy-Item "$tmp\data\geoip" (Join-Path $dataDir "geoip") -Force }
    if (Test-Path "$tmp\data\geoip6") { Copy-Item "$tmp\data\geoip6" (Join-Path $dataDir "geoip6") -Force }
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}

if (-not (Test-Path $torExeLocal)) {
    Write-Error "tor.exe was not found after staging."
    exit 1
}

$browserCandidates = @(
    "$env:ProgramFiles\BraveSoftware\Brave-Browser\Application\brave.exe",
    "${env:ProgramFiles(x86)}\BraveSoftware\Brave-Browser\Application\brave.exe",
    "$env:LOCALAPPDATA\BraveSoftware\Brave-Browser\Application\brave.exe",
    "$env:ProgramFiles\Google\Chrome\Application\chrome.exe",
    "${env:ProgramFiles(x86)}\Google\Chrome\Application\chrome.exe",
    "$env:ProgramFiles\Mozilla Firefox\firefox.exe",
    "${env:ProgramFiles(x86)}\Mozilla Firefox\firefox.exe"
)
$browserExe = $browserCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $browserExe) {
    Write-Error "Could not find Brave, Chrome, or Firefox installed on this PC."
    exit 1
}
Write-Output "[OK] Detected browser: $browserExe"

Write-Output "[2/4] Writing torrc and optional isolated browser launcher..."
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)

$torrcPath = Join-Path $installRoot "torrc"
$torLogPath = Join-Path $installRoot "tor.log"
$torrc = @"
SocksPort 127.0.0.1:19050
ClientOnly 1
DataDirectory $torDataDir
GeoIPFile $dataDir\geoip
GeoIPv6File $dataDir\geoip6
Log notice file $torLogPath
"@
[System.IO.File]::WriteAllText($torrcPath, $torrc, $utf8NoBom)

& $torExeLocal --verify-config -f $torrcPath 2>&1 | Out-Null
if ($LASTEXITCODE -ne 0) {
    Write-Error "torrc validation failed!"
    exit 1
}

$launcherPath = Join-Path $installRoot "Launch-PrivateBrowser.ps1"
$launcherTemplate = @'
Set-StrictMode -Version Latest
$ErrorActionPreference = "Continue"

$root = "__INSTALL_ROOT__"
$torExe = Join-Path $root "tor\tor.exe"
$torrc = Join-Path $root "torrc"
$torLog = Join-Path $root "tor.log"
$profileDir = Join-Path $root "brave-profile"
$browserExe = "__BROWSER_EXE__"

function Test-TorPort {
    try {
        $c = New-Object System.Net.Sockets.TcpClient
        $ar = $c.BeginConnect("127.0.0.1", 19050, $null, $null)
        $ok = $ar.AsyncWaitHandle.WaitOne(200, $false) -and $c.Connected
        $c.Close()
        return $ok
    } catch {
        return $false
    }
}

$torProc = $null
$startedTorHere = $false
if (-not (Test-TorPort)) {
    if (Test-Path $torLog) { Remove-Item $torLog -Force -ErrorAction SilentlyContinue }
    $startedTorHere = $true

    Add-Type -AssemblyName System.Windows.Forms
    Add-Type -AssemblyName System.Drawing
    $form = New-Object System.Windows.Forms.Form
    $form.FormBorderStyle = "None"
    $form.StartPosition = "CenterScreen"
    $form.Size = New-Object System.Drawing.Size(340, 84)
    $form.BackColor = [System.Drawing.Color]::FromArgb(27, 25, 24)
    $form.TopMost = $true
    $form.ShowInTaskbar = $false

    $lbl = New-Object System.Windows.Forms.Label
    $lbl.Dock = "Fill"
    $lbl.TextAlign = "MiddleCenter"
    $lbl.ForeColor = [System.Drawing.Color]::FromArgb(245, 244, 242)
    $lbl.Font = New-Object System.Drawing.Font("Segoe UI", 10, [System.Drawing.FontStyle]::Bold)
    $lbl.Text = "ZeroCloud Private Browser`nConnecting 3-hop encrypted circuit..."
    $form.Controls.Add($lbl)
    $form.Show()
    [System.Windows.Forms.Application]::DoEvents()

    $torProc = Start-Process -FilePath $torExe -ArgumentList @("-f", $torrc) -WorkingDirectory $root -PassThru -WindowStyle Hidden

    $ready = $false
    for ($i = 1; $i -le 45; $i++) {
        [System.Windows.Forms.Application]::DoEvents()
        if ($torProc.HasExited) { break }
        if ((Test-TorPort) -and (Test-Path $torLog) -and (Select-String -Path $torLog -Pattern "Bootstrapped 100%" -Quiet)) {
            $ready = $true
            break
        }
        Start-Sleep -Milliseconds 500
    }
    $form.Close()
    $form.Dispose()

    if (-not $ready) {
        [System.Windows.Forms.MessageBox]::Show("Could not connect to Tor relays. Check your internet connection and try again.", "ZeroCloud Private Browser") | Out-Null
        if ($torProc -and (-not $torProc.HasExited)) { Stop-Process -Id $torProc.Id -Force -ErrorAction SilentlyContinue }
        exit 1
    }
}

$argsList = @(
    "`"--user-data-dir=$profileDir`"",
    "--no-first-run",
    "--no-default-browser-check",
    "--proxy-server=socks5://127.0.0.1:19050",
    '"--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE 127.0.0.1"',
    "--force-webrtc-ip-handling-policy=disable_non_proxied_udp",
    "--disable-quic",
    "https://check.torproject.org/"
)

Start-Process -FilePath $browserExe -ArgumentList $argsList | Out-Null
Start-Sleep -Seconds 2

if ($startedTorHere -and (-not (Get-Process -Name "zerocloud-tray" -ErrorAction SilentlyContinue))) {
    while ($true) {
        $alive = Get-CimInstance Win32_Process -Filter "Name='brave.exe' OR Name='chrome.exe'" -ErrorAction SilentlyContinue |
            Where-Object { $_.CommandLine -match "ZeroCloudBrowser" }
        if (-not $alive) { break }
        Start-Sleep -Seconds 2
    }

    Get-CimInstance Win32_Process -Filter "Name='tor.exe'" -ErrorAction SilentlyContinue |
        Where-Object { $_.CommandLine -match "ZeroCloudBrowser" } |
        ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
}
'@
$launcherCode = $launcherTemplate.Replace("__INSTALL_ROOT__", $installRoot).Replace("__BROWSER_EXE__", $browserExe)
[System.IO.File]::WriteAllText($launcherPath, $launcherCode, $utf8NoBom)

$vbsPath = Join-Path $installRoot "ZeroCloudPrivateBrowser.vbs"
$vbsContent = "CreateObject(`"WScript.Shell`").Run `"powershell.exe -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File `"`"$launcherPath`"`"`", 0, False`r`n"
[System.IO.File]::WriteAllText($vbsPath, $vbsContent, $utf8NoBom)

Write-Output "[3/4] Creating Desktop & Start Menu shortcuts (optional isolated profile)..."
$wsh = New-Object -ComObject WScript.Shell
$shortcutLocations = @(
    (Join-Path ([Environment]::GetFolderPath("Desktop")) "ZeroCloud Private Browser.lnk"),
    (Join-Path ([Environment]::GetFolderPath("Programs")) "ZeroCloud Private Browser.lnk")
)
foreach ($lnkPath in $shortcutLocations) {
    $sc = $wsh.CreateShortcut($lnkPath)
    $sc.TargetPath = "wscript.exe"
    $sc.Arguments = "`"$vbsPath`""
    $sc.WorkingDirectory = $installRoot
    $sc.IconLocation = "$browserExe,0"
    $sc.Description = "Private 3-hop browser (hides websites from Wi-Fi without touching Antigravity or Windows)"
    $sc.Save()
    Write-Output "  [OK] Created shortcut: $lnkPath"
}

Write-Output "[4/4] Building/Staging ZeroCloud Tray router (127.0.0.1:19080)..."
$trayTarget = Join-Path $installRoot "zerocloud-tray.exe"
$trayCandidates = @(
    (Join-Path $PSScriptRoot "zerocloud-tray.exe"),
    (Join-Path $PSScriptRoot "bin\zerocloud-tray.exe"),
    (Join-Path $PSScriptRoot "tray\target\release\zerocloud-tray.exe")
)
$trayBuilt = $trayCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1

if (-not $trayBuilt) {
    $cargoCmd = Get-Command "cargo" -ErrorAction SilentlyContinue
    $cargoToml = Join-Path $PSScriptRoot "tray\Cargo.toml"
    if ($cargoCmd -and (Test-Path $cargoToml)) {
        Write-Output "  [INFO] Building zerocloud-tray.exe from Rust source..."
        Push-Location (Join-Path $PSScriptRoot "tray")
        cargo build --release
        Pop-Location
        $releaseExe = Join-Path $PSScriptRoot "tray\target\release\zerocloud-tray.exe"
        if (Test-Path $releaseExe) { $trayBuilt = $releaseExe }
    }
}

if (-not $trayBuilt) {
    Write-Output "  [INFO] Attempting to download prebuilt zerocloud-tray.exe from GitHub Releases..."
    try {
        Invoke-WebRequest -UseBasicParsing -Uri "https://github.com/nemesisaquib/encrypted-dns/releases/latest/download/zerocloud-tray.exe" -OutFile $trayTarget -TimeoutSec 20
        if ((Test-Path $trayTarget) -and ((Get-Item $trayTarget).Length -gt 50000)) {
            $trayBuilt = $trayTarget
        }
    } catch {}
}

if ($trayBuilt) {
    Stop-Process -Name "zerocloud-tray" -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 300
    if ($trayBuilt -ne $trayTarget) {
        Copy-Item $trayBuilt $trayTarget -Force
    }
    $runKey = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
    if (-not (Test-Path $runKey)) { New-Item -Path $runKey -Force | Out-Null }
    New-ItemProperty -Path $runKey -Name "ZeroCloudTray" -PropertyType String -Value "`"$trayTarget`"" -Force | Out-Null
    Start-Process -FilePath "explorer.exe" -ArgumentList $trayTarget -ErrorAction SilentlyContinue
    Write-Output "  [OK] ZeroCloudTray staged and auto-started (127.0.0.1:19080)."
} else {
    Write-Warning "zerocloud-tray.exe could not be found or built. Install Rust (rustup.rs) and re-run this script to enable the tray router (127.0.0.1:19080)."
}

$t = $null; $e = $null
$null = [System.Management.Automation.Language.Parser]::ParseFile($launcherPath, [ref]$t, [ref]$e)
if ($e.Count -gt 0) {
    Write-Error ($e | Out-String)
    exit 1
}

Write-Output "[OK] ZeroCloud Tor Browser Router installed cleanly!"
exit 0
