#Requires -Version 5.1
<#
.SYNOPSIS
  Qraft Rune Windows NSIS installer packaging (unsigned).

.DESCRIPTION
  The Windows release job calls this after cargo build --release; the portable
  zip remains the default shape. The installer only writes HKCU (shortcuts,
  uninstall entry, OpenWithProgids) and never changes the default file
  association. Output name matches the three-shell asset convention:
  Qraft-<version>-Windows-<arch>-Rune-Setup.exe, alongside a .sha256 file.
  The binary's VERSIONINFO is checked against -Version to reject a stale exe.
  Output is unsigned; code signing/notarization are out of scope.

.EXAMPLE
  powershell -File scripts/package-installer.ps1 -Version 0.3.8 -DryRun
  powershell -File scripts/package-installer.ps1 -Version 0.3.8 -Arch Amd64
  powershell -File scripts/package-installer.ps1 -Makensis C:/Users/A/AppData/Local/tauri/NSIS/makensis.exe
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

$App = Split-Path -Parent $PSScriptRoot
$Root = Split-Path -Parent (Split-Path -Parent $App)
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
  $Exe = Join-Path $App 'target/release/qraft-rune.exe'
}
if (-not (Test-Path -LiteralPath $Exe)) {
  if ($DryRun) {
    $Exe = [System.IO.Path]::GetFullPath($Exe)
  } else {
    throw "Rune executable not found: $Exe; run cargo build --release first"
  }
} else {
  $Exe = (Resolve-Path -LiteralPath $Exe).Path
  $fileVersion = (Get-Item -LiteralPath $Exe).VersionInfo.FileVersion
  if ($fileVersion -ne $Version) {
    throw "exe version $fileVersion does not match $Version; rebuild with cargo build --release"
  }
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
$OutFile = Join-Path $OutDir "Qraft-$Version-Windows-$Arch-Rune-Setup.exe"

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
  } else {
    $tauriNsis = Join-Path $env:LOCALAPPDATA 'tauri/NSIS/makensis.exe'
    if (Test-Path -LiteralPath $tauriNsis) {
      $MakeNsisPath = $tauriNsis
    } elseif (-not $DryRun) {
      throw 'makensis not found. Install NSIS 3, pass -Makensis <path>, or use the portable zip.'
    }
  }
}

$Nsi = Join-Path $App 'scripts/installer.nsi'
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
$checksum = "$($hash.Hash.ToLower())  $(Split-Path -Leaf $OutFile)"
Set-Content -LiteralPath "$OutFile.sha256" -Value $checksum -NoNewline -Encoding ASCII
Write-Host ("Installer: {0} ({1:N1} MB)" -f $OutFile, ((Get-Item -LiteralPath $OutFile).Length / 1MB))
Write-Host "SHA256: $($hash.Hash)"
