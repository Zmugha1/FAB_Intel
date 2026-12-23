# Builds the install package on the builder's computer: the FAB Intel installer, her setup and her
# answers file, in one folder outside this repo, ready for a USB drive.
#
#   powershell -ExecutionPolicy Bypass -File .\scripts\package-fab.ps1 -Answers <answers.toml> -Scope <scope.toml> -Out D:\FAB_Intel_Install
param(
    [Parameter(Mandatory = $true)][string]$Answers,
    [Parameter(Mandatory = $true)][string]$Scope,
    [Parameter(Mandatory = $true)][string]$Out
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$setup = Join-Path $Out "setup"
& (Join-Path $PSScriptRoot "fab-hub.ps1") -Answers $Answers -Scope $Scope -Setup $setup -Fresh -NoRun
if ($LASTEXITCODE -ne 0) { exit 1 }
Set-Location $root
npm run build
if ($LASTEXITCODE -ne 0) { exit 1 }
npx tauri build --bundles msi
if ($LASTEXITCODE -ne 0) { exit 1 }
$msi = Get-ChildItem -Path (Join-Path $root "src-tauri\target\release\bundle\msi") -Filter "*.msi" | Sort-Object LastWriteTime -Descending | Select-Object -First 1
Copy-Item $msi.FullName $Out -Force
Copy-Item $Answers (Join-Path $Out "fab_intel_answers.toml") -Force
Copy-Item (Join-Path $PSScriptRoot "install-fab.ps1") $Out -Force
Copy-Item (Join-Path $PSScriptRoot "trust-fab.ps1") $Out -Force
Copy-Item (Join-Path $root "CONNECTIONS.md") $Out -Force
Write-Host "Package ready in $Out" -ForegroundColor Green
Get-ChildItem $Out | Select-Object Name, Length
