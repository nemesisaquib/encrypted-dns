# Always-On Encrypted Internet & DNS Privacy for Windows

Hide the websites you visit, videos you watch, and DNS lookups from your **Wi-Fi router, network admin, and ISP** on Windows 10/11 — persisting automatically across reboots.

This repository gives you **two separate toolkits** organized into folders so you can pick the approach that fits your workflow:

1. **[`./zerocloud-opensource/`](./zerocloud-opensource/README.md)** *(Recommended if you use Antigravity IDE / developer tools or want 0% Cloudflare)* — **100% Open-Source Browser Anonymity + Encrypted System DNS**:
   - Routes **every normal Brave, Chrome, and Firefox window** through a **3-hop anonymous Tor network** via a tiny native Rust tray router (~3 MB RAM, `127.0.0.1:19080`).
   - **Zero system-wide VPN / virtual Ethernet adapter:** Antigravity IDE, Windows updates, and games stay on your fast direct connection (no VPN logouts!) while system DNS stays encrypted through **`dnscrypt-proxy` (Quad9 via Anonymized DNS relays, Cloudflare disabled)**.
   - **1-click Tray Toggle (no UAC prompts):** Switch browsers between **3-Hop Tor (`CONNECTED`)** and **Direct (`PAUSED`)** anytime from the Windows system tray.

2. **[`./cloudflare-warp/`](./cloudflare-warp/README.md)** — **Cloudflare WARP Full-PC Encrypted Tunnel (`warp+doh`) + Browser DoH**:
   - Installs **Cloudflare WARP** (`CloudflareWARP` Windows service) + **`dnscrypt-proxy`** + Chrome/Brave/Firefox strict DoH policies.
   - Encrypts **all** apps and browsers through Cloudflare's edge (adds a virtual tunnel adapter in Task Manager; may log out certain geo-sensitive/anti-VPN desktop apps).

---

## Which Option Should You Choose?

| Feature | [`zerocloud-opensource/`](./zerocloud-opensource/) *(New)* | [`cloudflare-warp/`](./cloudflare-warp/) *(Classic)* |
| --- | --- | --- |
| **Provider / Trust Model** | 100% Open-Source (`Tor` + `dnscrypt-proxy` + `Quad9` Anonymized DNS; **Zero Cloudflare**) | Cloudflare Edge (`1.1.1.1` / `warp+doh`) |
| **Hides websites & videos from Wi-Fi / ISP?** | **Yes** — across all normal Chrome, Brave & Firefox windows (3-hop encrypted Tor) | **Yes** — across all browsers and Windows apps |
| **Requires Private/Incognito tabs?** | **No** — works automatically in everyday normal browser windows | **No** — works automatically in normal windows |
| **Virtual VPN / 3rd Ethernet Adapter?** | **No** — zero virtual network drivers (Task Manager keeps only real adapters) | **Yes** — installs Cloudflare WARP virtual tunnel adapter |
| **Keeps Antigravity IDE / work apps logged in?** | **Yes** — non-browser apps stay direct on your real IP with encrypted DNS | May trigger VPN logouts or captchas on some apps |
| **DNS Encryption** | `dnscrypt-proxy` -> Quad9 + Anonymized DNS relays (`127.0.0.1:53`) | Cloudflare DoH + `dnscrypt-proxy` (`127.0.0.1:53`) |
| **Leak Protections** | Browser WebRTC UDP, QUIC & direct DoH blocked while proxied | Strict browser DoH (`Fallback = 0`) + full TUN tunnel |
| **1-Click ON/OFF Control** | **ZeroCloudTray** (~3 MB RAM Rust tray popup, no UAC to pause/resume) | Cloudflare WARP tray client or `Disable-WarpTunnel.ps1` |
| **Auto-Start After Reboot** | **Yes** (`dnscrypt-proxy` service + `HKCU\...\Run\ZeroCloudTray` + `HKLM` policies) | **Yes** (`CloudflareWARP` + `dnscrypt-proxy` services + `HKLM` policies) |

---

## Folder Structure

```text
encrypted-dns/
├── README.md                          # Master overview, comparison, all scenarios & AI prompts
├── cloudflare-warp/                   # Option 1: Cloudflare WARP + DoH full-PC tunnel
│   ├── README.md
│   ├── Enable-AlwaysOnEncryptedDNS.ps1
│   ├── Enable-FullWarpTunnel.ps1
│   ├── Disable-WarpTunnel.ps1
│   └── Disable-EncryptedDNS.ps1
└── zerocloud-opensource/              # Option 2: Open-Source 3-Hop Browser Router + Anonymized DNS
    ├── README.md
    ├── Install-NoVpnEncryptedDNS.ps1
    ├── Install-PrivateBrowser.ps1
    ├── Enable-AlwaysOnBrowserTunnel.ps1
    ├── Verify-ZeroCloudStatus.ps1
    ├── Restore-NetworkDefaults.ps1
    ├── Uninstall-PrivateBrowser.ps1
    └── tray/                          # Native Rust Win32 tray + SOCKS5 router (127.0.0.1:19080)
        ├── Cargo.toml
        ├── Cargo.lock
        └── src/main.rs
```

---

## Quick Start

First, clone the repository:

```powershell
git clone https://github.com/nemesisaquib/encrypted-dns.git
cd encrypted-dns
```

Open **Windows PowerShell / Terminal as Administrator** (`Win + X` -> **Terminal (Admin)**), then follow **either** Option A or Option B below (never run both full tunnels simultaneously).

---

### Option A: Open-Source ZeroCloud (`zerocloud-opensource/`)

Best for **hiding all websites & video watching in normal Brave/Chrome/Firefox from your Wi-Fi router/ISP**, with **zero Cloudflare** and **zero VPN adapter** so **Antigravity IDE stays logged in**.

> **Build prerequisite:** `Install-PrivateBrowser.ps1` builds `zerocloud-tray.exe` from [`./zerocloud-opensource/tray`](./zerocloud-opensource/tray) if [`cargo` (Rust)](https://rustup.rs/) is installed, or downloads a prebuilt binary from Releases if available. Install Rust first via `winget install Rustlang.Rustup` if building from source.

Run these 3 scripts in order in **Administrator PowerShell**:

```powershell
cd .\zerocloud-opensource

# 1. Remove Cloudflare/VPN leftovers & install dnscrypt-proxy (Quad9 Anonymized DNS, 127.0.0.1:53)
powershell -ExecutionPolicy Bypass -File ".\Install-NoVpnEncryptedDNS.ps1"

# 2. Download official Tor Expert Bundle & build/stage ZeroCloudTray (127.0.0.1:19080)
powershell -ExecutionPolicy Bypass -File ".\Install-PrivateBrowser.ps1"

# 3. Lock normal Brave, Chrome & Firefox windows to 127.0.0.1:19080 (+ WebRTC/QUIC/DoH leak guards)
powershell -ExecutionPolicy Bypass -File ".\Enable-AlwaysOnBrowserTunnel.ps1"

# 4. Verify DNS, policies, direct IP & 3-hop Tor exit IP
powershell -ExecutionPolicy Bypass -File ".\Verify-ZeroCloudStatus.ps1"
```

**Important first-run step:** If Brave, Chrome, or Firefox was already open before Step 3, **close and reopen that browser once** (or click **Reload policies** on `brave://policy` / `chrome://policy` / `about:policies`). Then visit `https://check.torproject.org` in a normal tab — you should see **"Congratulations. This browser is configured to use Tor."**

---

### Option B: Cloudflare WARP + Encrypted DNS (`cloudflare-warp/`)

Best if you want **Cloudflare WARP (`warp+doh`)** encrypting **every Windows app + browser** through a full virtual tunnel.

Run in **Administrator PowerShell**:

```powershell
cd .\cloudflare-warp

# 1. Strict browser DoH policies + dnscrypt-proxy on 127.0.0.1:53
powershell -ExecutionPolicy Bypass -File ".\Enable-AlwaysOnEncryptedDNS.ps1"

# 2. Install Cloudflare WARP, enable boot auto-start & connect warp+doh
powershell -ExecutionPolicy Bypass -File ".\Enable-FullWarpTunnel.ps1"
```

Verify at `https://www.cloudflare.com/cdn-cgi/trace` (`warp=on`) and `https://one.one.one.one/help/`.

---

## How ZeroCloud Works Under the Hood

Why does normal VPN software break Antigravity IDE or slow down system tools, while `zerocloud-opensource` does not?

```text
  +-----------------------------------+        +------------------------------------------+
  | Brave / Chrome / Firefox (Normal) |        | Antigravity IDE, Games, System Updates   |
  |  - Policy: socks5://127.0.0.1:19080        |  - No proxy lock (Direct ISP connection) |
  |  - WebRTC UDP / QUIC / DoH blocked|        |  - DNS -> 127.0.0.1:53 (dnscrypt-proxy)  |
  +-----------------+-----------------+        +--------------------+---------------------+
                    |                                               |
                    v                                               |
  +-----------------------------------+                             |
  | ZeroCloudTray.exe (127.0.0.1:19080)                             |
  |  - Win32 Rust Tray (~3 MB RAM)    |                             |
  |  - Toggle ON  -> Tor (19050)      |                             |
  |  - Toggle OFF -> Direct + DNS:53  |                             |
  +-----------------+-----------------+                             |
                    | (when ON)                                     |
                    v                                               v
  +-----------------------------------+        +------------------------------------------+
  | Tor Expert Bundle (127.0.0.1:19050|        | dnscrypt-proxy (127.0.0.1:53)            |
  |  - 3-Hop Onion Routing            |        |  - Quad9 DNSCrypt via Anonymized Relays  |
  +-----------------+-----------------+        +--------------------+---------------------+
                    |                                               |
                    +-----------------------+-----------------------+
                                            |
                                            v
                         Real Ethernet / Wi-Fi Adapter (2 real adapters, 0 fake VPN NIC)
                         Router/ISP sees encrypted Tor relay packets + anonymized DNS — NOT sites!
```

1. **Zero UAC Toggle Design:** Writing to `HKLM:\SOFTWARE\Policies\...` requires Administrator UAC elevation, and `HKCU:\SOFTWARE\Policies` is ACL-blocked on many Windows machines. By locking browsers once to `127.0.0.1:19080` and putting the **Tor-vs-Direct switch** inside user-space `zerocloud-tray.exe`, pausing or resuming takes **1 click with zero UAC prompts**.
2. **Fail-Closed Privacy Guard:** When `Enable-AlwaysOnBrowserTunnel.ps1` is active, browsers will not silently fall back to unencrypted direct browsing if `zerocloud-tray.exe` is terminated — protecting against accidental leaks. Use the tray's **Pause Browser Tunnel** button for direct access, or run `Restore-NetworkDefaults.ps1` to remove the browser policy cleanly.
3. **Why Task Manager Shows Only Your Real Ethernet Adapters:** Unlike Cloudflare WARP or OpenVPN/WireGuard, ZeroCloud never installs a Wintun/TUN virtual network adapter.

---

## All Modes & Scenarios (Enable / Pause / Switch / Uninstall)

| Scenario | What To Do | What Happens to Browsers | What Happens to System / IDE |
| --- | --- | --- | --- |
| **Always-On Browser Privacy (Default)** | Run ZeroCloud Steps 1–3; tray status = **CONNECTED** | All normal tabs in Brave/Chrome/Firefox go through **3-hop Tor** (`IsTor: true`) | Direct ISP IP (`dnscrypt-proxy` Quad9 Anonymized DNS) |
| **Pause Tunnel Temporarily (No UAC)** | Click tray icon -> **Pause Browser Tunnel (Switch Direct)** | Normal browsers connect directly for full speed; **DNS still encrypted via `dnscrypt-proxy`** | Direct ISP IP + Encrypted DNS |
| **Turn Tunnel Back ON (No UAC)** | Click tray icon -> **Turn Browser Tunnel ON (3-Hop Privacy)** | Tor restarts cleanly and normal tabs return to 3-hop privacy | Unchanged (stays direct, no logout) |
| **Want Encrypted DNS Only (No Tor)** | Run `Install-NoVpnEncryptedDNS.ps1` **only** (or pause/run `Restore-NetworkDefaults.ps1` + Step 1) | Direct speed + strict **Quad9 DoH** (`Fallback = off`) | Direct ISP IP + Quad9 Anonymized DNS (`127.0.0.1:53`) |
| **Want Full-PC VPN Tunnel (Cloudflare)** | Run `Restore-NetworkDefaults.ps1` + `Uninstall-PrivateBrowser.ps1`, then run [`./cloudflare-warp/`](./cloudflare-warp/) scripts | Full WARP tunnel (`warp=on`) | Full WARP tunnel (all apps routed through Cloudflare) |
| **Temporarily Disconnect Cloudflare VPN** | Run `.\cloudflare-warp\Disable-WarpTunnel.ps1` | Direct + browser DoH | Direct + `dnscrypt-proxy` |
| **Switching Back from Cloudflare to ZeroCloud** | Just run `.\zerocloud-opensource\Install-NoVpnEncryptedDNS.ps1` | Cleans up WARP & switches to Quad9 Anonymized DNS | Removes WARP tunnel adapter & restores Antigravity direct routing |
| **Full Uninstall & Default Windows Network** | Run `.\zerocloud-opensource\Restore-NetworkDefaults.ps1` (Admin), then `.\zerocloud-opensource\Uninstall-PrivateBrowser.ps1` | All Chrome/Brave/Firefox proxy/DoH policies removed; normal DHCP | Router DHCP restored; tray & Tor files completely removed |

---

## Troubleshooting

1. **Brave / Chrome still shows my real IP after enabling ZeroCloud:**
   - Already-running browser processes cache startup policies until restarted or reloaded. Close all windows of Brave/Chrome/Firefox completely (check System Tray for background Brave/Chrome icons) and reopen, or open `brave://policy` / `chrome://policy` and click **Reload policies**.
2. **Websites fail to load ("Proxy server isn't responding"):**
   - ZeroCloud's fail-closed browser lock prevents leaks if `zerocloud-tray.exe` was exited manually. Re-open `%LOCALAPPDATA%\ZeroCloudBrowser\zerocloud-tray.exe` (or run `.\zerocloud-opensource\Restore-NetworkDefaults.ps1` in Admin PowerShell to remove the proxy policy).
3. **Windows taskbar shows a globe / "No internet access" icon while pages load fine:**
   - Cosmetic Windows NCSI quirk when `127.0.0.1` handles system DNS. Verify real connectivity with `.\zerocloud-opensource\Verify-ZeroCloudStatus.ps1`.
4. **Slow video buffering while 3-hop Tor is active:**
   - 3-hop onion routing trades raw bandwidth for anonymity. For heavy 4K streaming on trusted sites where DNS privacy is enough, click **Pause Browser Tunnel (Switch Direct)** in the tray, then click **Turn Browser Tunnel ON** again afterward.

---

## Honest Privacy Scope

- **ZeroCloud Open-Source:**
  - **Hidden from:** Your Wi-Fi router logs, local network admins, public hotspots, ISP DNS/SNI inspection, and Cloudflare.
  - **Visible to:** Normal ISP traffic counters still see encrypted Tor bandwidth volume; logging into personal accounts still identifies you to that destination website; non-browser apps stay on your direct IP by design.
- **Cloudflare WARP:**
  - **Hidden from:** Wi-Fi router, local network, ISP across all apps.
  - **Visible to:** Cloudflare operates the tunnel edge and DNS resolver.

---

## Install Using an AI Agent (Antigravity, Claude Code, Gemini CLI)

### Option A Prompt — Open-Source ZeroCloud (Recommended, Keeps Antigravity Logged In)

```text
Clone https://github.com/nemesisaquib/encrypted-dns.git, inspect the scripts inside zerocloud-opensource/, and set up the Open-Source ZeroCloud stack (Install-NoVpnEncryptedDNS.ps1, Install-PrivateBrowser.ps1, Enable-AlwaysOnBrowserTunnel.ps1) on my Windows PC so normal Brave, Chrome, and Firefox windows route through 3-hop Tor while keeping Antigravity IDE and system apps direct with dnscrypt-proxy Quad9 Anonymized DNS. Prompt me or elevate cleanly for Administrator steps, then run Verify-ZeroCloudStatus.ps1 and show me the verified Direct IP, Tor Exit IP, and process RAM.
```

### Option B Prompt — Cloudflare WARP Full Tunnel

```text
Clone https://github.com/nemesisaquib/encrypted-dns.git, review the scripts inside cloudflare-warp/, and set up both Always-On Encrypted DNS (Enable-AlwaysOnEncryptedDNS.ps1) and Full Encrypted WARP Tunnel (Enable-FullWarpTunnel.ps1) on my Windows PC so it persists after reboot. Run Administrator steps cleanly, then verify warp=on and confirm Chrome/Brave/Firefox DoH policies are active.
```
