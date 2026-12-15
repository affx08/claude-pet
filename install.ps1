# Installs the latest Claude Pet on Windows (per-user, no admin needed).
#   irm https://raw.githubusercontent.com/affx08/claude-pet/main/install.ps1 | iex
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue' # Invoke-WebRequest is very slow with the progress bar on

$repo = 'affx08/claude-pet'
Write-Host '==> Finding the latest release' -ForegroundColor DarkYellow
$release = Invoke-RestMethod "https://api.github.com/repos/$repo/releases/latest" -Headers @{ 'User-Agent' = 'claude-pet-installer' }
$asset = $release.assets | Where-Object { $_.name -like '*_x64-setup.exe' } | Select-Object -First 1
if (-not $asset) { throw 'No Windows installer in the latest release.' }

$setup = Join-Path $env:TEMP $asset.name
Write-Host "==> Downloading $($asset.name)" -ForegroundColor DarkYellow
Invoke-WebRequest $asset.browser_download_url -OutFile $setup -UseBasicParsing

Write-Host '==> Installing' -ForegroundColor DarkYellow
Start-Process $setup -ArgumentList '/S' -Wait # silent NSIS install into your user profile
Remove-Item $setup -ErrorAction SilentlyContinue

$exe = Join-Path $env:LOCALAPPDATA 'Claude Pet\claude-pet.exe'
if (Test-Path $exe) { Start-Process $exe }
Write-Host '==> Done. Right-click Clawd and choose "Connect to Claude Code".' -ForegroundColor DarkYellow
