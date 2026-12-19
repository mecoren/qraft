#Requires -Version 5.1
<#
.SYNOPSIS
  GPUI Windows NSIS installer packaging (unsigned).

.DESCRIPTION
  Windows release jobs call this after cargo build --release; the portable
  zip/tar.gz remains the default shape for other platforms. The installer only
  writes HKCU (shortcuts, uninstall entry, OpenWithProgids) and never changes
  the default file association. Output is unsigned; code signing/notarization
  are out of scope.

.EXAMPLE
  powershell -File scripts/package-gpui-installer.ps1 -Version 0.3.8 -DryRun
  powershell -File scripts/package-gpui-installer.ps1 -Version 0.3.8 -Arch Arm64
  powershell -File scripts/package-gpui-installer.ps1 -Makensis C:/NSIS/makensis.exe
#>
param(
  [string]$Version,
  [string]$Arch = 'Amd64',
  [string]$Exe = "",
  [string]$OutDir = "",
  [string]$Makensis = "",
  [switch]$DryRun
)

$ErrorActionPreference = 'Stop'

$Root = Split-Path -Parent $PSScriptRoot
if (-not $Version) {
  $packageJson = Get-Content -LiteralPath (Join-Path $Root 'apps/desktop-tauri/package.json') -Raw |
    ConvertFrom-Json
  $Version = $packageJson.version
}
if ($Version -notmatch '^\d+\.\d+\.\d+$') {
  throw "Version must be x.y.z (got: $Version)"
}
if ($Arch -notin @('Amd64', 'Arm64')) {
  throw "Arch must be Amd64 or Arm64 (got: $Arch)"
}

if (-not $Exe) {
  $Exe = Join-Path $Root 'apps/desktop-gpui/target/release/qraft-gpui.exe'
}
if (-not (Test-Path -LiteralPath $Exe)) {
  if ($DryRun) {
    $Exe = [System.IO.Path]::GetFullPath($Exe)
  } else {
    throw "GPUI executable not found: $Exe; run cargo build --release first"
  }
} else {
  $Exe = (Resolve-Path -LiteralPath $Exe).Path
}

$Icon = Join-Path $Root 'apps/desktop-tauri/src-tauri/icons/icon.ico'
if (-not (Test-Path -LiteralPath $Icon)) {
  throw "Installer icon not found: $Icon"
}

if (-not $OutDir) {
  $OutDir = Join-Path $Root 'dist'
}
if (-not (Test-Path -LiteralPath $OutDir)) {
  New-Item -ItemType Directory -Path $OutDir | Out-Null
}
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$OutFile = Join-Path $OutDir "Qraft-GPUI-$Version-Windows-$Arch-Setup.exe"

$MakeNsisPath = ''
if ($Makensis) {
  if (-not (Test-Path -LiteralPath $Makensis)) {
    throw "makensis not found: $Makensis"
  }
  $MakeNsisPath = (Resolve-Path -LiteralPath $Makensis).Path
} else {
  $makeNsis = Get-Command makensis -ErrorAction SilentlyContinue
  if ($makeNsis) {
    $MakeNsisPath = $makeNsis.Source
  } elseif (-not $DryRun) {
    throw 'makensis not found. Install NSIS 3, pass -Makensis <path>, or use the portable zips.'
  }
}

$Nsi = Join-Path $Root 'scripts/gpui-installer.nsi'
$Arguments = @(
  "/DAPP_VERSION=$Version",
  "/DAPP_EXE=$Exe",
  "/DAPP_ICON=$Icon",
  "/DOUT_FILE=$OutFile",
  $Nsi
)

Write-Host "Version: $Version"
Write-Host "Architecture: $Arch"
Write-Host "Executable: $Exe"
Write-Host "Icon: $Icon"
Write-Host "Output: $OutFile"
Write-Host "makensis: $(if ($MakeNsisPath) { $MakeNsisPath } else { '<not installed>' })"
Write-Host 'Note: output is unsigned; file associations use HKCU OpenWithProgids only.'

if ($DryRun) {
  Write-Host "DryRun: makensis $($Arguments -join ' ')"
  exit 0
}

& $MakeNsisPath @Arguments
if ($LASTEXITCODE -ne 0) {
  throw "makensis exited with $LASTEXITCODE"
}
if (-not (Test-Path -LiteralPath $OutFile)) {
  throw "Installer was not generated: $OutFile"
}

$hash = Get-FileHash -Algorithm SHA256 -LiteralPath $OutFile
Write-Host ("Installer: {0} ({1:N1} MB)" -f $OutFile, ((Get-Item $OutFile).Length / 1MB))
Write-Host "SHA256: $($hash.Hash)"
