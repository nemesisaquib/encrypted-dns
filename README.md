# Always-On Encrypted Internet & DNS Privacy for Windows

Hide your browsing history, DNS lookups, and destination websites from your **Wi-Fi router, network admin, and ISP** across **all browsers and Windows apps** — without needing Private/Incognito tabs and **persisting automatically after every reboot**.

---

## How It Works (2-Layer Encryption)

Many guides only turn on Encrypted DNS (DoH). **Encrypted DNS alone is not enough** because your Wi-Fi router can still see **destination IP addresses** and **TLS SNI website hostnames** in plain sight.

This toolkit enforces **two layers together**:

1. **Layer 1 — Strict Encrypted DNS (`Enable-AlwaysOnEncryptedDNS.ps1`)**
   - Locks **Google Chrome**, **Brave**, and **Mozilla Firefox** via Windows Registry policies (`HKLM:\SOFTWARE\Policies\...`) to strict **DNS-over-HTTPS (`https://cloudflare-dns.com/dns-query`)** with **plaintext fallback disabled**.
   - Installs **`dnscrypt-proxy`** (`winget install DNSCrypt.dnscrypt-proxy`) as an `Automatic` Windows service on `127.0.0.1:53` and points active Windows network adapters to `127.0.0.1` once verified.
2. **Layer 2 — Always-On Full Encrypted Tunnel (`Enable-FullWarpTunnel.ps1`)**
   - Installs **Cloudflare WARP** (`winget install Cloudflare.Warp`), sets the `CloudflareWARP` Windows service to **Automatic** at boot, registers the client, and connects in **`warp+doh` mode**.
   - Routes **all browser & app traffic + DNS** inside an encrypted tunnel, so your Wi-Fi router/ISP only sees encrypted packets to Cloudflare's edge — **never the websites you open or search**.

---

## Requirements

- **Windows 10 or Windows 11**
- **Administrator PowerShell**
- **`winget`** (built into Windows 10/11 App Installer)

---

## Step-by-Step Setup

### 1. Download or Clone This Repository

```powershell
git clone https://github.com/nemesisaquib/encrypted-dns.git
cd encrypted-dns
```

### 2. Open PowerShell as Administrator

Press `Win + X` → select **Terminal (Admin)** or **Windows PowerShell (Admin)**.

### 3. Enable Layer 1 — Always-On Encrypted DNS

```powershell
powershell -ExecutionPolicy Bypass -File ".\Enable-AlwaysOnEncryptedDNS.ps1"
```

What this does:
- Sets `DnsOverHttpsMode = "secure"` and `DnsOverHttpsTemplates = "https://cloudflare-dns.com/dns-query"` for Chrome and Brave.
- Enables `DNSOverHTTPS` with `Fallback = 0` and `Locked = 1` for Firefox.
- Installs and starts `dnscrypt-proxy` (`StartupType = Automatic`).
- Tests `127.0.0.1` DNS resolution and switches non-virtual adapters to `127.0.0.1` if active (leaving adapters untouched if `dnscrypt-proxy` isn't ready yet so your internet never breaks).

### 4. Enable Layer 2 — Full Encrypted Tunnel (`warp+doh`)

```powershell
powershell -ExecutionPolicy Bypass -File ".\Enable-FullWarpTunnel.ps1"
```

What this does:
- Installs **Cloudflare WARP** if not already installed.
- Sets `CloudflareWARP` service to `Automatic` startup so protection stays active across restarts.
- Registers TOS, switches mode to `warp+doh`, connects, launches the tray icon, and verifies `warp=on` via `https://www.cloudflare.com/cdn-cgi/trace`.

---

## Verify It Is Working

1. **Check the tunnel trace in PowerShell or your browser:**
   Open `https://www.cloudflare.com/cdn-cgi/trace` — look for:
   ```text
   warp=on
   ```
2. **Check Cloudflare's DNS & connection tester:**
   Open `https://one.one.one.one/help/` — confirm:
   - **Connected to 1.1.1.1:** `Yes`
   - **Using DNS over HTTPS (DoH):** `Yes`
   - **Using DNS over WARP:** `Yes` (when WARP tunnel is connected)
3. **Browser policy check (optional):**
   - Chrome: `chrome://policy`
   - Brave: `brave://policy`
   - Firefox: `about:policies`

---

## Troubleshooting

### Windows taskbar shows a "No internet access" globe icon while websites still load
This is a common cosmetic Windows Network Connectivity Status Indicator (NCSI) quirk when local DNS (`127.0.0.1`) or an encrypted tunnel intercepts Microsoft's `msftconnecttest` probe:
- Your internet and encryption are still working fine (confirm at `https://www.cloudflare.com/cdn-cgi/trace`).
- If `dnscrypt-proxy` didn't answer on `127.0.0.1` during Layer 1, WARP's own `warp+doh` mode already handles encrypted DNS.

---

## How to Pause or Revert Completely

### Temporarily disconnect the WARP tunnel (keeps Encrypted DNS policies):
```powershell
powershell -ExecutionPolicy Bypass -File ".\Disable-WarpTunnel.ps1"
```

### Revert Windows DNS & remove browser DoH policies:
*(Run in PowerShell as Administrator)*
```powershell
powershell -ExecutionPolicy Bypass -File ".\Disable-EncryptedDNS.ps1"
```
This resets Windows adapters back to router DHCP, removes the Chrome/Brave/Firefox DoH registry policies, and stops `dnscrypt-proxy`.

---

## Honest Privacy Scope

- **Hidden from:** Your Wi-Fi router logs, local network admins, public Wi-Fi hotspots, and ISP DNS/SNI snooping.
- **Not hidden from:**
  - The tunnel endpoint provider (**Cloudflare** routes the encrypted tunnel).
  - Websites you log into (accounts, cookies, browser fingerprinting still identify you to the site itself).
  - If you need multi-hop anonymity against exit observation, use **Tor Browser** instead.

---

## Install Using an AI Agent (Antigravity, Claude Code, Gemini)

If you use an AI coding agent (**Antigravity**, **Claude Code**, **Gemini CLI**, etc.), you can let the agent inspect, install, and verify everything for you automatically.

### Copy-Paste Prompt for Your AI Agent

```text
Clone https://github.com/nemesisaquib/encrypted-dns.git, review the PowerShell scripts in the repo, and set up both Always-On Encrypted DNS (Enable-AlwaysOnEncryptedDNS.ps1) and Full Encrypted WARP Tunnel (Enable-FullWarpTunnel.ps1) on my Windows PC so it persists after reboot. Run any steps requiring Administrator privileges cleanly (or prompt me to run them in an Admin PowerShell if UAC is required), then verify warp=on and confirm Chrome/Brave/Firefox DoH policies are active.
```

### Guidelines for the AI Agent

When executing this setup on behalf of a user:
1. **Read before running:** Inspect `Enable-AlwaysOnEncryptedDNS.ps1` and `Enable-FullWarpTunnel.ps1` first and summarize the registry (`HKLM:\SOFTWARE\Policies\...`) and Windows service changes (`dnscrypt-proxy`, `CloudflareWARP`) before executing.
2. **Administrator privileges:** Both scripts require an elevated **Administrator** PowerShell (they write to `HKLM:\` policies, configure network adapter DNS, and install `Automatic` Windows services). If your current shell is non-admin, either request elevation cleanly or give the user the exact 2 commands to paste into **PowerShell (Admin)**.
3. **Execution order:**
   - Run `Enable-AlwaysOnEncryptedDNS.ps1` first (browser DoH policies + `dnscrypt-proxy` on `127.0.0.1:53`).
   - Run `Enable-FullWarpTunnel.ps1` second (installs Cloudflare WARP, connects in `warp+doh` mode, enables boot persistence).
4. **Post-install verification:** Confirm `https://www.cloudflare.com/cdn-cgi/trace` reports `warp=on`, check `Get-Service dnscrypt-proxy, CloudflareWARP`, and report exact verified status to the user.
5. **Rollback support:** Remember `Disable-WarpTunnel.ps1` and `Disable-EncryptedDNS.ps1` are included if the user ever wants to pause or revert to router DHCP.

---

## Files Included

| Script | Purpose |
| --- | --- |
| `Enable-AlwaysOnEncryptedDNS.ps1` | Locks Chrome/Brave/Firefox to strict DoH + installs `dnscrypt-proxy` service |
| `Enable-FullWarpTunnel.ps1` | Installs Cloudflare WARP, sets auto-start, connects in `warp+doh`, verifies `warp=on` |
| `Disable-WarpTunnel.ps1` | Disconnects WARP tunnel while keeping DNS settings |
| `Disable-EncryptedDNS.ps1` | Resets adapters to DHCP, removes browser DoH policies, stops `dnscrypt-proxy` |
