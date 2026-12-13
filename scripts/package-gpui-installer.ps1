#Requires -Version 5.1
<#
.SYNOPSIS
  Optional GPUI Windows NSIS installer packaging (manual, not in default release).

.DESCRIPTION
  The supported GPUI release shape remains the portable zip/tar.gz. Use this
  script only when an installer is explicitly requested. The output is unsigned;
  code signing/notarization are out of scope.

.EXAMPLE
  powershell -File scripts/package-gpui-installer.ps1 -Version 0.3.8 -DryRun
  powershell -File scripts/package-gpui-installer.ps1 -Version 0.3.8
#>
param(
  [string]$Version,
  [string]$Exe = "",
  [string]$OutDir = "",
  [switch]$DryRun
)

$ErrorActionPreference = 'Stop'

$Root = Split-Path -Parent $PSScriptRoot
if (-not $Version) {
  $packageJson = Get-Content -LiteralPath (Join-Path $Root 'apps/desktop/package.json') -Raw |
    ConvertFrom-Json
  $Version = $packageJson.version
}
if ($Version -notmatch '^\d+\.\d+\.\d+$') {
  throw "Version must be x.y.z (got: $Version)"
}

if (-not $Exe) {
  $Exe = Join-Path $Root 'apps/desktop-gpui/target/release/qraft-gpui.exe'
}
if (-not (Test-Path -LiteralPath $Exe)) {
  throw "GPUI executable not found: $Exe; run cargo build --release first"
}
$Exe = (Resolve-Path -LiteralPath $Exe).Path

if (-not $OutDir) {
  $OutDir = Join-Path $Root 'dist'
}
if (-not (Test-Path -LiteralPath $OutDir)) {
  New-Item -ItemType Directory -Path $OutDir | Out-Null
}
$OutDir = (Resolve-Path -LiteralPath $OutDir).Path
$OutFile = Join-Path $OutDir "Qraft-GPUI-$Version-Windows-Amd64-Setup.exe"

$MakeNsis = Get-Command makensis -ErrorAction SilentlyContinue
if (-not $MakeNsis -and -not $DryRun) {
  throw 'makensis not found. Install NSIS 3 and add it to PATH, or keep using the portable zip/tar.gz.'
}

$Nsi = Join-Path $Root 'scripts/gpui-installer.nsi'
$Arguments = @(
  "/DAPP_VERSION=$Version",
  "/DAPP_EXE=$Exe",
  "/DOUT_FILE=$OutFile",
  $Nsi
)

Write-Host "Version: $Version"
Write-Host "Executable: $Exe"
Write-Host "Output: $OutFile"
Write-Host "makensis: $(if ($MakeNsis) { $MakeNsis.Source } else { '<not installed>' })"
Write-Host 'Note: output is unsigned; the default GPUI release shape is portable archives.'

if ($DryRun) {
  Write-Host "DryRun: makensis $($Arguments -join ' ')"
  exit 0
}

& $MakeNsis.Source @Arguments
if ($LASTEXITCODE -ne 0) {
  throw "makensis exited with $LASTEXITCODE"
}
if (-not (Test-Path -LiteralPath $OutFile)) {
  throw "Installer was not generated: $OutFile"
}

$hash = Get-FileHash -Algorithm SHA256 -LiteralPath $OutFile
Write-Host ("Installer: {0} ({1:N1} MB)" -f $OutFile, ((Get-Item $OutFile).Length / 1MB))
Write-Host "SHA256: $($hash.Hash)"
