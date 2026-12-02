<#
.SYNOPSIS
  Builds Tenant Toolkit from this folder and installs it for the current Windows user.

.DESCRIPTION
  For testing local changes before you release them. Normal installs and
  updates come from GitHub releases (see scripts\release.ps1); this script
  doesn't change the version number.

    1. builds an optimised release and a Windows installer,
    2. copies the installer to .\dist,
    3. closes the app if it's open, installs over the old copy, and starts it again.

  No admin rights are needed: it installs to %LOCALAPPDATA%\Tenant Toolkit.
  Settings, saved sign-ins and the activity log are kept.

.PARAMETER BuildOnly
  Build the installer into .\dist but don't install it.

.EXAMPLE
  .\scripts\install.ps1
#>
[CmdletBinding()]
param([switch]$BuildOnly)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $root

function Step($text) { Write-Host "`n==> $text" -ForegroundColor Cyan }

# --- tools ---------------------------------------------------------------
$cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
if (-not (Test-Path $cargo)) {
    $found = Get-Command cargo -ErrorAction SilentlyContinue
    if (-not $found) { throw 'Rust is not installed. Install it from https://rustup.rs and run this again.' }
    $cargo = $found.Source
}
# Keep build output out of OneDrive.
if (-not $env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR = Join-Path $env:LOCALAPPDATA 'tenant-toolkit-target' }

& $cargo tauri --version *> $null
if ($LASTEXITCODE -ne 0) {
    Step 'Installing the Tauri CLI (one-off, takes a few minutes)'
    & $cargo install tauri-cli --version '^2' --locked
    if ($LASTEXITCODE -ne 0) { throw 'Could not install the Tauri CLI.' }
}

# Update signatures: use the release key if this PC has it, otherwise skip them
# (a local build doesn't need to be updatable from GitHub).
$keyFile = Join-Path $env:USERPROFILE '.tauri\tenant-toolkit.key'
$extra = @()
if (Test-Path $keyFile) {
    $env:TAURI_SIGNING_PRIVATE_KEY = (Get-Content -LiteralPath $keyFile -Raw).Trim()
    $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ''
} else {
    $extra = @('--config', '{"bundle":{"createUpdaterArtifacts":false}}')
}

$version = [regex]::Match((Get-Content -LiteralPath (Join-Path $root 'Cargo.toml') -Raw), '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value

# --- build ---------------------------------------------------------------
Step "Building v$version (first build takes several minutes)"
& $cargo tauri build --bundles nsis @extra
if ($LASTEXITCODE -ne 0) { throw 'The build failed; see the output above.' }

$bundleDir = Join-Path $env:CARGO_TARGET_DIR 'release\bundle\nsis'
$installer = Get-ChildItem -LiteralPath $bundleDir -Filter "*_${version}_*-setup.exe" | Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $installer) { throw "Built, but no installer for version $version was found in $bundleDir." }

$dist = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $dist | Out-Null
Get-ChildItem -LiteralPath $dist -Filter '*-setup.exe' | Where-Object { $_.Name -ne $installer.Name } | Remove-Item -Force
Copy-Item -LiteralPath $installer.FullName -Destination $dist -Force
Write-Host "Installer: $(Join-Path $dist $installer.Name)"

if ($BuildOnly) { Write-Host "`nDone." -ForegroundColor Green; return }

# --- install -------------------------------------------------------------
Step 'Installing'
$running = Get-Process -ErrorAction SilentlyContinue | Where-Object { $_.ProcessName -in @('tenant-toolkit', 'Tenant Toolkit') }
if ($running) {
    Write-Host 'Closing the running app...'
    $running | Stop-Process -Force
    Start-Sleep -Seconds 1
}
$p = Start-Process -FilePath $installer.FullName -ArgumentList '/S' -Wait -PassThru
if ($p.ExitCode -ne 0) { throw "The installer exited with code $($p.ExitCode)." }

$exe = Join-Path $env:LOCALAPPDATA 'Tenant Toolkit\tenant-toolkit.exe'
if (Test-Path $exe) { Start-Process -FilePath $exe }
Write-Host "`nTenant Toolkit $version is installed and running." -ForegroundColor Green
