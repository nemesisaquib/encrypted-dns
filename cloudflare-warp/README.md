# Cloudflare WARP + Encrypted DNS (`cloudflare-warp`)

Full-PC encrypted tunnel (`warp+doh`) powered by **Cloudflare WARP**, paired with **`dnscrypt-proxy`** and strict browser **DNS-over-HTTPS (DoH)** registry locks across **Google Chrome**, **Brave**, and **Mozilla Firefox**.

> **When to pick this folder:** Pick `cloudflare-warp` if you want **every Windows app, CLI tool, and browser** routed through a single fast Cloudflare tunnel (`warp=on`).  
> If you want **zero Cloudflare**, **no virtual VPN adapter**, and **Antigravity IDE / work apps kept on your direct IP** while hiding normal browser traffic via 3-hop Tor, use [`../zerocloud-opensource/`](../zerocloud-opensource/README.md) instead.

---

## Requirements

- Windows 10 or Windows 11
- **PowerShell as Administrator** (`Win + X` -> Terminal (Admin))
- `winget` (App Installer)

---

## Step-by-Step Installation

```powershell
# Run in Administrator PowerShell from inside cloudflare-warp\
powershell -ExecutionPolicy Bypass -File ".\Enable-AlwaysOnEncryptedDNS.ps1"
powershell -ExecutionPolicy Bypass -File ".\Enable-FullWarpTunnel.ps1"
```

### What Each Script Does

| Script | Action |
| --- | --- |
| [`Enable-AlwaysOnEncryptedDNS.ps1`](./Enable-AlwaysOnEncryptedDNS.ps1) | Locks Chrome, Brave & Firefox (`HKLM:\SOFTWARE\Policies\...`) to strict DoH (`https://cloudflare-dns.com/dns-query`, fallback disabled), installs `dnscrypt-proxy` (`Automatic` service on `127.0.0.1:53`), verifies resolution, and points physical adapters to `127.0.0.1`. |
| [`Enable-FullWarpTunnel.ps1`](./Enable-FullWarpTunnel.ps1) | Installs `Cloudflare.Warp`, sets `CloudflareWARP` to `Automatic`, registers TOS, connects in `warp+doh` mode, launches the tray icon, and checks `warp=on`. |
| [`Disable-WarpTunnel.ps1`](./Disable-WarpTunnel.ps1) | Disconnects the WARP tunnel while keeping encrypted DNS intact. |
| [`Disable-EncryptedDNS.ps1`](./Disable-EncryptedDNS.ps1) | Resets Windows adapters back to automatic router DHCP, removes Chrome/Brave/Firefox DoH locks, and stops `dnscrypt-proxy`. |

---

## Verify It Is Working

1. Visit `https://www.cloudflare.com/cdn-cgi/trace` -> confirm **`warp=on`**.
2. Visit `https://one.one.one.one/help/` -> confirm **Connected to 1.1.1.1: Yes**, **Using DoH: Yes**, **Using DoW: Yes**.
3. Check browser policy pages: `chrome://policy`, `brave://policy`, `about:policies`.
