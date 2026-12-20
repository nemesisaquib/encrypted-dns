<#
.SYNOPSIS
    Disconnects Cloudflare WARP tunnel (keeps Encrypted DNS intact).
#>

$candidates = @(
    "$env:ProgramFiles\Cloudflare\Cloudflare WARP\warp-cli.exe",
    "$env:ProgramFiles\Cloudflare\Cloudflare One\warp-cli.exe"
)
$warpCli = $candidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $warpCli) {
    $deep = Get-ChildItem "$env:ProgramFiles\Cloudflare" -Filter "warp-cli.exe" -Recurse -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($deep) { $warpCli = $deep.FullName }
}
if ($warpCli) {
    & $warpCli --accept-tos disconnect
    & $warpCli --accept-tos status
} else {
    Write-Host "Cloudflare WARP CLI not found."
}
