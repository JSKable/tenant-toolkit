<#
.SYNOPSIS
  Publishes a new version of Tenant Toolkit through GitHub.

.DESCRIPTION
  Bumps the version in Cargo.toml (patch by default), commits everything,
  tags it vX.Y.Z and pushes. GitHub Actions then builds the Windows and Linux
  installers and publishes them as a release; everyone's installed app is
  offered the update within a few hours (or straight away via Settings >
  Check for updates).

.PARAMETER Version
  Release this exact version, e.g. 1.0.0. Default: next patch version.

.PARAMETER Minor
  Bump the minor version instead (0.1.7 -> 0.2.0).

.PARAMETER Message
  Commit message. Default: "Release vX.Y.Z".

.EXAMPLE
  .\scripts\release.ps1
.EXAMPLE
  .\scripts\release.ps1 -Minor -Message "Add message trace"
#>
[CmdletBinding()]
param(
    [string]$Version,
    [switch]$Minor,
    [string]$Message
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $root

function Invoke-Git { & git @args; if ($LASTEXITCODE -ne 0) { throw "git $($args -join ' ') failed" } }

if (-not (Get-Command git -ErrorAction SilentlyContinue)) { throw 'Git is not installed.' }
$branch = (& git rev-parse --abbrev-ref HEAD).Trim()
& git fetch --quiet --tags origin
$behind = (& git rev-list --count "HEAD..origin/$branch" 2>$null)
if ($behind -and [int]$behind -gt 0) { throw "Your copy is $behind commit(s) behind GitHub. Run 'git pull' first." }

# --- version
$tomlPath = Join-Path $root 'Cargo.toml'
$utf8 = New-Object System.Text.UTF8Encoding($false)
$toml = [IO.File]::ReadAllText($tomlPath, $utf8)
$pattern = '(?m)^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"'
$m = [regex]::Match($toml, $pattern)
if (-not $m.Success) { throw 'Could not find the version in Cargo.toml.' }
$current = '{0}.{1}.{2}' -f $m.Groups[1].Value, $m.Groups[2].Value, $m.Groups[3].Value
if ($Version) {
    if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Version must look like 1.2.3 (got '$Version')." }
    $new = $Version
} elseif ($Minor) {
    $new = '{0}.{1}.0' -f $m.Groups[1].Value, ([int]$m.Groups[2].Value + 1)
} else {
    $new = '{0}.{1}.{2}' -f $m.Groups[1].Value, $m.Groups[2].Value, ([int]$m.Groups[3].Value + 1)
}
if (& git tag --list "v$new") { throw "Tag v$new already exists. Choose another version." }

if ($new -ne $current) {
    $updated = ([regex]$pattern).Replace($toml, "version = `"$new`"", 1)
    [IO.File]::WriteAllText($tomlPath, $updated, $utf8)
    # Keep Cargo.lock in step with the new version.
    $cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
    if (-not (Test-Path $cargo)) { $cargo = 'cargo' }
    & $cargo update --workspace --offline --quiet 2>$null
}
Write-Host "Releasing v$new (was v$current)" -ForegroundColor Cyan

# --- commit, tag, push
Invoke-Git add -A
& git diff --cached --quiet
if ($LASTEXITCODE -ne 0) {
    Invoke-Git commit -m $(if ($Message) { $Message } else { "Release v$new" })
}
Invoke-Git tag -a "v$new" -m "Tenant Toolkit v$new"
Invoke-Git push origin $branch
Invoke-Git push origin "v$new"

$remote = (& git remote get-url origin).Trim() -replace '\.git$', ''
Write-Host "`nPushed v$new. GitHub is building the installers now (about 10 minutes):" -ForegroundColor Green
Write-Host "  $remote/actions"
Write-Host "When it finishes, the release appears at $remote/releases and installed apps are offered the update."
