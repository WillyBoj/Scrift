# Builds the Windows installer on this PC and publishes it as a release of
# github.com/WillyBoj/Scrift, with the signed update file (latest.json)
# that installed copies look for. Nothing runs on GitHub's machines.
#
# Once, before the first release:
#   winget install GitHub.cli        then reopen PowerShell
#   gh auth login                    sign in to GitHub
#
# Each release (from the repository folder):
#   1. Raise the version in app/src-tauri/tauri.conf.json, app/package.json
#      and app/src-tauri/Cargo.toml, commit and push.
#   2. .\scripts\release.ps1 -Key C:\path\to\scrift-update.key
#
# -Key is the update signing key file (no password). Installed copies only
# accept updates signed with it. Add -BuildOnly to make the installer
# without publishing anything.

param(
  [Parameter(Mandatory = $true)][string]$Key,
  [switch]$BuildOnly
)
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

$version = (Get-Content app/src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
$tag = "v$version"
Write-Host "Scrift $version" -ForegroundColor Cyan

# Check before the long build, so a mistake shows up at once.
if (-not (Test-Path $Key)) { throw "Key file not found: $Key" }
if (-not $BuildOnly) {
  if (-not (Get-Command gh -ErrorAction SilentlyContinue)) { throw "GitHub CLI missing: winget install GitHub.cli, then gh auth login" }
  gh auth status *> $null
  if ($LASTEXITCODE -ne 0) { throw "Not signed in to GitHub: run gh auth login" }
  if (git status --porcelain) { throw "Uncommitted changes: commit them first, so the release matches the code on GitHub" }
  git fetch -q origin main
  if ((git rev-parse HEAD) -ne (git rev-parse origin/main)) { throw "This commit is not on GitHub's main yet: git push first" }
  gh release view $tag *> $null
  if ($LASTEXITCODE -eq 0) { throw "Release $tag already exists: raise the version first" }
}

# Build. The key signs the installer for the updater (a .sig file next to it).
$env:TAURI_SIGNING_PRIVATE_KEY = (Resolve-Path $Key).Path
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""
Push-Location app
try {
  npm ci
  if ($LASTEXITCODE -ne 0) { throw "npm ci failed" }
  npm run tauri build
  if ($LASTEXITCODE -ne 0) { throw "Build failed" }
} finally {
  Pop-Location
  Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
}

$nsis = "target/release/bundle/nsis"
$exeName = "Scrift_${version}_x64-setup.exe"
$exe = Join-Path $nsis $exeName
$sig = "$exe.sig"
if (-not (Test-Path $exe)) { throw "Installer not found: $exe" }
if (-not (Test-Path $sig)) { throw "Signature not found: $sig (was the key right?)" }
Write-Host "Installer: $exe" -ForegroundColor Green
if ($BuildOnly) { return }

# The update file installed copies download from the latest release.
$url = "https://github.com/WillyBoj/Scrift/releases/download/$tag/$exeName"
$entry = @{ signature = (Get-Content $sig -Raw).Trim(); url = $url }
$latest = [ordered]@{
  version   = $version
  notes     = "Scrift $version"
  pub_date  = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
  platforms = [ordered]@{ "windows-x86_64" = $entry; "windows-x86_64-nsis" = $entry }
}
$json = Join-Path (Resolve-Path $nsis).Path "latest.json"
# UTF-8 without a byte order mark: the updater reads plain JSON.
[IO.File]::WriteAllText($json, ($latest | ConvertTo-Json -Depth 5))

$notes = @"
Download **$exeName** below and run it. It installs for your user only (no administrator rights needed).
Windows may say "Windows protected your PC" the first time: click **More info → Run anyway**.
Installed copies update themselves; Scrift offers new versions when it starts.
"@
gh release create $tag $exe $json --target main --title "Scrift $tag" --notes $notes
if ($LASTEXITCODE -ne 0) { throw "Publishing failed" }
Write-Host "Published: https://github.com/WillyBoj/Scrift/releases/tag/$tag" -ForegroundColor Green
