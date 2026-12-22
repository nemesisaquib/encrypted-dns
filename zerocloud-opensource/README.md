# ZeroCloud Open-Source (`zerocloud-opensource`)

**Always-On 3-Hop Browser Privacy + Quad9 Anonymized System DNS — with Zero Cloudflare and Zero System-Wide VPN Adapter.**

Designed so your **everyday normal Brave, Chrome, and Firefox windows** hide every visited website and video stream from your **Wi-Fi router and ISP**, while **Antigravity IDE, games, and system apps stay direct** on your normal ISP IP (no VPN logouts, no 3rd fake Ethernet card in Task Manager).

---

## Components

1. **System DNS Privacy ([`Install-NoVpnEncryptedDNS.ps1`](./Install-NoVpnEncryptedDNS.ps1)):**
   - Cleans out Cloudflare WARP, Sing-Box, RiseupVPN, and Portmaster leftovers.
   - Installs **`dnscrypt-proxy`** as an `Automatic` Windows service listening on `127.0.0.1:53`.
   - Uses **Quad9 (`quad9-dnscrypt-ip4-filter-pri`) routed via Anonymized DNS relays** (Singapore, Tokyo, Germany, Switzerland, Austria) plus `adguard-dns-doh` / `libredns-noads`, with Cloudflare explicitly listed in `disabled_server_names`.
   - Configures Windows Wi-Fi/Ethernet adapters to `127.0.0.1` once verified.

2. **Local Tor + Rust Tray Router ([`Install-PrivateBrowser.ps1`](./Install-PrivateBrowser.ps1) & [`./tray`](./tray)):**
   - Stages official **Tor Expert Bundle** (`tor.exe`, `ClientOnly 1` on `127.0.0.1:19050`) inside `%LOCALAPPDATA%\ZeroCloudBrowser`.
   - Builds/stages **`zerocloud-tray.exe`** (~3 MB Private Memory native Win32 Rust tray app):
     - Runs an always-on local SOCKS5 router on **`127.0.0.1:19080`**.
     - Auto-starts on Windows login via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run\ZeroCloudTray`.
     - Provides a dark flyout window showing **Normal Browsers** (`CONNECTED` + hidden Tor exit IP, or `PAUSED`), **System Apps & Antigravity IDE** (`PROTECTED` + Quad9 Anonymized DNS), live RAM readout, **`Auto-Start: ON/OFF`**, and a 1-click **`Pause Browser Tunnel (Switch Direct)`** / **`Turn Browser Tunnel ON`** toggle **with zero UAC prompts**.
   - Also creates an optional isolated **"ZeroCloud Private Browser"** shortcut if you ever want a separate clean browser profile.

3. **Always-On Normal Browser Lock ([`Enable-AlwaysOnBrowserTunnel.ps1`](./Enable-AlwaysOnBrowserTunnel.ps1)):**
   - Locks normal **Brave**, **Google Chrome**, and **Mozilla Firefox** policies (`HKLM:\SOFTWARE\Policies\...`) to `socks5://127.0.0.1:19080` (with Firefox `UseProxyForDNS = 1`).
   - Disables WebRTC non-proxied UDP (`disable_non_proxied_udp`), QUIC HTTP/3 (`QuicAllowed = 0`), and browser DoH (`DnsOverHttpsMode = off` / Firefox `DNSOverHTTPS\Enabled = 0`) so all browser DNS and traffic go strictly inside the SOCKS5 tunnel rather than leaking around it.

---

## Step-by-Step Setup

### Prerequisites
- Windows 10 / 11 + `winget`
- [Rust (`rustup`)](https://rustup.rs/) if building `zerocloud-tray.exe` from [`./tray`](./tray) (`winget install Rustlang.Rustup`)

### Install (PowerShell as Administrator)

```powershell
powershell -ExecutionPolicy Bypass -File ".\Install-NoVpnEncryptedDNS.ps1"
powershell -ExecutionPolicy Bypass -File ".\Install-PrivateBrowser.ps1"
powershell -ExecutionPolicy Bypass -File ".\Enable-AlwaysOnBrowserTunnel.ps1"
powershell -ExecutionPolicy Bypass -File ".\Verify-ZeroCloudStatus.ps1"
```

After Step 3, restart Brave/Chrome/Firefox once if already open, then visit `https://check.torproject.org` in a normal tab.

---

## Daily Usage & Toggling (VPN ON vs. Paused vs. Reverted)

- **Turn Tunnel OFF temporarily (1 click, no Admin/UAC):** Click the shield icon in the Windows tray -> **`Pause Browser Tunnel (Switch Direct)`**. Browsers connect directly at full speed while still resolving DNS through `dnscrypt-proxy` (`127.0.0.1:53`).
- **Turn Tunnel ON again (1 click, no Admin/UAC):** Click the shield icon -> **`Turn Browser Tunnel ON (3-Hop Privacy)`**.
- **Check live status from terminal:**
  ```powershell
  powershell -ExecutionPolicy Bypass -File ".\Verify-ZeroCloudStatus.ps1"
  ```
- **Remove all browser locks & return to standard Windows DHCP DNS (Admin):**
  ```powershell
  powershell -ExecutionPolicy Bypass -File ".\Restore-NetworkDefaults.ps1"
  ```
- **Fully uninstall tray, Tor files & shortcuts:**
  ```powershell
  powershell -ExecutionPolicy Bypass -File ".\Uninstall-PrivateBrowser.ps1"
  ```

---

## Building & Testing `zerocloud-tray` Manually

```powershell
cd .\tray
cargo test
cargo build --release
```
Output binary: `tray\target\release\zerocloud-tray.exe` (pure Win32 API via `windows = "0.58"`, `opt-level = "z"`, LTO, stripped).
