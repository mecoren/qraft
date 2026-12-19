#Requires -Version 5.1
<#
.SYNOPSIS
  desktop-nsh Windows NSIS installer packaging (unsigned, TSX 混合壳).
.DESCRIPTION
  Installs the nsh package directory (Qraft.exe + nsh\ runtime/bundle) under
  %LOCALAPPDATA%\Qraft NSH and registers HKCU OpenWith entries for 40 extensions.
#>
param(
  [string]$Version,
  [string]$Arch = 'Amd64',
  [string]$PackageDir = "",
  [string]$OutDir = "",
  [string]$Makensis = "",
  [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
$AppRoot = Split-Path -Parent $PSScriptRoot
$RepoRoot = Split-Path -Parent (Split-Path -Parent $AppRoot)

if (-not $Version) {
  $Version = (Get-Content -LiteralPath (Join-Path $RepoRoot 'apps/desktop-tauri/package.json') -Raw |
    ConvertFrom-Json).version
}
if ($Version -notmatch '^\d+\.\d+\.\d+([-.][0-9A-Za-z.-]+)?$') {
  throw "Version must be SemVer (got: $Version)"
}
if ($Arch -notin @('Amd64', 'Arm64')) {
  throw "Arch must be Amd64 or Arm64 (got: $Arch)"
}
if (-not $PackageDir) {
  $PackageDir = Join-Path $AppRoot '.nsh/out/Qraft'
}
if (-not (Test-Path -LiteralPath $PackageDir)) {
  if ($DryRun) {
    $PackageDir = [System.IO.Path]::GetFullPath($PackageDir)
  } else {
    throw "nsh package directory not found: $PackageDir; run nsh package --target windows --out .nsh/out first"
  }
} else {
  $PackageDir = (Resolve-Path -LiteralPath $PackageDir).Path
}
if (-not $DryRun -and -not (Test-Path -LiteralPath (Join-Path $PackageDir 'Qraft.exe'))) {
  throw "Qraft.exe not found in package directory: $PackageDir"
}
$Icon = Join-Path $RepoRoot 'apps/desktop-tauri/src-tauri/icons/icon.ico'
if (-not (Test-Path -LiteralPath $Icon)) {
  throw "Installer icon not found: $Icon"
}
if (-not $OutDir) {
  $OutDir = Join-Path $RepoRoot 'dist/nsh'
}
if (-not (Test-Path -LiteralPath $OutDir)) {
  New-Item -ItemType Directory -Path $OutDir | Out-Null
}
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$OutFile = Join-Path $OutDir "Qraft-NSH-$Version-Windows-$Arch-Setup.exe"

$MakeNsisPath = ''
if ($Makensis) {
  if (-not (Test-Path -LiteralPath $Makensis)) { throw "makensis not found: $Makensis" }
  $MakeNsisPath = (Resolve-Path -LiteralPath $Makensis).Path
} else {
  $makeNsis = Get-Command makensis -ErrorAction SilentlyContinue
  if ($makeNsis) {
    $MakeNsisPath = $makeNsis.Source
  } elseif (-not $DryRun) {
    throw 'makensis not found. Install NSIS 3, pass -Makensis <path>, or use the portable zip.'
  }
}

$Nsi = Join-Path $PSScriptRoot 'nsh-installer.nsi'
$Arguments = @(
  "/DAPP_VERSION=$Version",
  "/DAPP_DIR=$PackageDir",
  "/DAPP_ICON=$Icon",
  "/DOUT_FILE=$OutFile",
  $Nsi
)
Write-Host "Version: $Version"
Write-Host "PackageDir: $PackageDir"
Write-Host "Output: $OutFile"
Write-Host 'Note: output is unsigned; only HKCU OpenWith entries, shortcuts and uninstall entry.'

if ($DryRun) {
  Write-Host "DryRun: makensis $($Arguments -join ' ')"
  exit 0
}

& $MakeNsisPath @Arguments
if ($LASTEXITCODE -ne 0) { throw "makensis exited with $LASTEXITCODE" }
if (-not (Test-Path -LiteralPath $OutFile)) { throw "Installer was not generated: $OutFile" }
$hash = Get-FileHash -Algorithm SHA256 -LiteralPath $OutFile
Write-Host ("Installer: {0} ({1:N1} MB)" -f $OutFile, ((Get-Item $OutFile).Length / 1MB))
Write-Host "SHA256: $($hash.Hash)"
