#Requires -Version 5.1
<#
.SYNOPSIS
  生成/对比 GPUI / Rune / NSH 的固定视觉矩阵（welcome / editor / pdf 等 × 2 宽度）。

.DESCRIPTION
  页面：welcome / editor / pdf（NSH 追加 markdown / office / settings / palette / about）；
  宽度：100%（1200×800）与 80%（960×640）。
  - Rune 走 headless `--snap`（debug 构建带 tooling；可执行文件缺失时先构建）。
  - GPUI 走 release 窗口 + `gpui-capture.ps1`（PrintWindow 客户区）并隔离 prefs。
  - NSH 走 release 窗口 + `QRAFT_NSH_ROUTE` / `QRAFT_NSH_WINDOW_SIZE` + 隔离 prefs/config/workspace。
  - 传入 -Baseline 时调用 `check-visual-rmse.ps1` 做非文本区域 RMSE 对比（-IgnoreRect 文本密度掩码）。
  - -PromoteBaseline 把本次矩阵复制为基线（截图不入库，仅本地/固定 runner 证据）。

.EXAMPLE
  powershell -NoProfile -File scripts/run-visual-matrix.ps1 -Shell all -PromoteBaseline
  powershell -NoProfile -File scripts/run-visual-matrix.ps1 -Shell all -Baseline dist/visual/baseline
#>
param(
  [ValidateSet('gpui', 'rune', 'nsh', 'all')]
  [string]$Shell = 'all',
  [string]$OutDir = 'dist/visual/current',
  [string]$Baseline = '',
  [switch]$PromoteBaseline,
  [double]$MaxRmsePct = 2.5,
  [string[]]$IgnoreRect = @('0,0,2000,120'),
  [string]$GpuiExe = 'apps/desktop-gpui/target/release/qraft-gpui.exe',
  [string]$RuneExe = 'apps/desktop-rune/target/debug/qraft-rune.exe',
  [string]$NshExe = 'dist/nsh/Qraft/Qraft.exe'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
function Resolve-RepoPath([string]$Path) {
  if ([System.IO.Path]::IsPathRooted($Path)) { return $Path }
  return (Join-Path $root $Path)
}
$outRoot = Resolve-RepoPath $OutDir
New-Item -ItemType Directory -Force -Path $outRoot | Out-Null

$fixtureDir = Join-Path $root 'dist/visual/fixtures'
New-Item -ItemType Directory -Force -Path $fixtureDir | Out-Null
$pdfFixture = Join-Path $fixtureDir 'visual-sample.pdf'

function New-VisualPdf([string]$Path) {
  $stream = 'BT /F1 24 Tf 72 700 Td (Qraft visual sample) Tj ET'
  $streamBytes = [System.Text.Encoding]::ASCII.GetByteCount($stream)
  $objects = @(
    '<< /Type /Catalog /Pages 2 0 R >>',
    '<< /Type /Pages /Kids [3 0 R] /Count 1 >>',
    '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>',
    ("<< /Length {0} >>`nstream`n{1}`nendstream" -f $streamBytes, $stream),
    '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>'
  )
  $sb = [System.Text.StringBuilder]::new()
  [void]$sb.Append("%PDF-1.4`n")
  $offsets = @()
  for ($i = 0; $i -lt $objects.Count; $i++) {
    $offsets += [System.Text.Encoding]::ASCII.GetByteCount($sb.ToString())
    [void]$sb.Append(("{0} 0 obj`n{1}`nendobj`n" -f ($i + 1), $objects[$i]))
  }
  $xref = [System.Text.Encoding]::ASCII.GetByteCount($sb.ToString())
  [void]$sb.Append("xref`n0 $($objects.Count + 1)`n0000000000 65535 f `n")
  foreach ($offset in $offsets) {
    [void]$sb.Append(("{0:D10} 00000 n `n" -f $offset))
  }
  [void]$sb.Append("trailer`n<< /Size $($objects.Count + 1) /Root 1 0 R >>`nstartxref`n$xref`n%%EOF`n")
  [System.IO.File]::WriteAllText($Path, $sb.ToString(), [System.Text.Encoding]::ASCII)
}
New-VisualPdf $pdfFixture

$txtFixture = Join-Path $fixtureDir 'visual-sample.txt'
[System.IO.File]::WriteAllText($txtFixture, "fn main() {`n    let total = (1 + 2) * 3;`n    println!(`"total = {total}`");`n}`n", [System.Text.Encoding]::UTF8)
$mdFixture = Join-Path $fixtureDir 'visual-sample.md'
[System.IO.File]::WriteAllText($mdFixture, "# Qraft Visual Sample`n`n- **Markdown** preview`n- Mermaid / KaTeX ready`n`n``````rust`nfn main() {}`n```````n", [System.Text.Encoding]::UTF8)

$scenes = @(
  @{ name = 'welcome'; gpuiTool = $null; gpuiPdf = $false; runeScene = 'welcome' },
  @{ name = 'editor'; gpuiTool = 'text_editor'; gpuiPdf = $false; runeScene = 'editor' },
  @{ name = 'pdf'; gpuiTool = 'pdf_editor'; gpuiPdf = $true; runeScene = 'pdf' }
)
$nshScenes = @(
  @{ name = 'welcome'; route = 'welcome'; fixture = $null },
  @{ name = 'editor'; route = 'text_editor'; fixture = 'editor' },
  @{ name = 'markdown'; route = 'markdown_editor'; fixture = 'markdown' },
  @{ name = 'pdf'; route = 'pdf_editor'; fixture = 'pdf' },
  @{ name = 'office'; route = 'office_editor'; fixture = 'office' },
  @{ name = 'settings'; route = 'settings'; fixture = $null },
  @{ name = 'palette'; route = 'palette'; fixture = $null },
  @{ name = 'about'; route = 'about'; fixture = $null }
)
$widths = @(
  @{ label = '100'; width = 1200; height = 800 },
  @{ label = '80'; width = 960; height = 640 }
)

function Invoke-RuneMatrix {
  $exe = Resolve-RepoPath $RuneExe
  if (-not (Test-Path -LiteralPath $exe)) {
    Write-Host "Rune debug exe missing, building: $exe"
    Push-Location (Join-Path $root 'apps/desktop-rune')
    try {
      & cargo build --bin qraft-rune
      if ($LASTEXITCODE -ne 0) { throw 'cargo build --bin qraft-rune failed' }
    }
    finally { Pop-Location }
  }
  foreach ($scene in $scenes) {
    foreach ($size in $widths) {
      $out = Join-Path $outRoot ("rune-{0}-{1}.png" -f $scene.name, $size.label)
      $env:QRAFT_RUNE_SNAP_SIZE = "{0}x{1}" -f $size.width, $size.height
      if ($scene.gpuiPdf) { $env:QRAFT_RUNE_PDF_SAMPLE = $pdfFixture }
      else { Remove-Item Env:QRAFT_RUNE_PDF_SAMPLE -ErrorAction SilentlyContinue }
      Push-Location $root
      try {
        $runeArgs = @('--snap', $out, '--scene', $scene.runeScene)
        if ($scene.gpuiPdf) { $runeArgs += @('--at', '2', '--settle') }
        else { $runeArgs += @('--frames', '2') }
        & $exe @runeArgs | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "Rune capture failed: $($scene.name)/$($size.label)" }
      }
      finally { Pop-Location }
      if (-not (Test-Path -LiteralPath $out)) { throw "Missing capture: $out" }
      Write-Host ("captured {0}" -f $out)
    }
  }
  Remove-Item Env:QRAFT_RUNE_SNAP_SIZE -ErrorAction SilentlyContinue
  Remove-Item Env:QRAFT_RUNE_PDF_SAMPLE -ErrorAction SilentlyContinue
}

function Invoke-GpuiMatrix {
  $exe = Resolve-RepoPath $GpuiExe
  if (-not (Test-Path -LiteralPath $exe)) { throw "GPUI release exe missing: $exe" }
  $processName = [System.IO.Path]::GetFileNameWithoutExtension($exe)
  $captureScript = Join-Path $PSScriptRoot 'gpui-capture.ps1'
  if (-not ('QraftVisualWin32' -as [type])) {
    Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class QraftVisualWin32 {
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr hWnd, int x, int y, int w, int h, bool repaint);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
}
"@
  }
  [QraftVisualWin32]::SetProcessDPIAware() | Out-Null
  foreach ($scene in $scenes) {
    foreach ($size in $widths) {
      $out = Join-Path $outRoot ("gpui-{0}-{1}.png" -f $scene.name, $size.label)
      $prefs = Join-Path $fixtureDir ("gpui-prefs-{0}-{1}.json" -f $scene.name, $size.label)
      Remove-Item -LiteralPath $prefs -Force -ErrorAction SilentlyContinue
      $env:QRAFT_APP_IDENTIFIER = 'cn.wait.qraft.visual'
      $env:QRAFT_GPUI_PREFS = $prefs
      $env:QRAFT_GPUI_THEME = 'light'
      $env:QRAFT_GPUI_WINDOW_SIZE = "{0}x{1}" -f $size.width, $size.height
      if ($scene.gpuiTool) { $env:QRAFT_GPUI_TOOL = $scene.gpuiTool }
      else { Remove-Item Env:QRAFT_GPUI_TOOL -ErrorAction SilentlyContinue }
      if ($scene.gpuiPdf) { $env:QRAFT_GPUI_PDF_SAMPLE = $pdfFixture }
      else { Remove-Item Env:QRAFT_GPUI_PDF_SAMPLE -ErrorAction SilentlyContinue }
      $process = Start-Process -FilePath $exe -PassThru
      try {
        $deadline = (Get-Date).AddSeconds(30)
        while ((Get-Date) -lt $deadline) {
          Start-Sleep -Milliseconds 100
          $process.Refresh()
          if ($process.HasExited) { throw "GPUI exited early ($($process.ExitCode))" }
          if ($process.MainWindowHandle -ne 0) { break }
        }
        if ($process.MainWindowHandle -eq 0) { throw "GPUI no main window ($($scene.name)/$($size.label))" }
        Start-Sleep -Milliseconds 1500
        & $captureScript -Out $out -ProcessName $processName | Out-Null
      }
      finally {
        if (-not $process.HasExited) {
          try { $process.CloseMainWindow() | Out-Null } catch { }
          if (-not $process.WaitForExit(3000)) { Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue }
        }
        Remove-Item Env:QRAFT_APP_IDENTIFIER, Env:QRAFT_GPUI_PREFS, Env:QRAFT_GPUI_THEME, Env:QRAFT_GPUI_TOOL, Env:QRAFT_GPUI_PDF_SAMPLE, Env:QRAFT_GPUI_WINDOW_SIZE -ErrorAction SilentlyContinue
        Remove-Item -LiteralPath $prefs -Force -ErrorAction SilentlyContinue
      }
      if (-not (Test-Path -LiteralPath $out)) { throw "Missing capture: $out" }
      Write-Host ("captured {0}" -f $out)
    }
  }
}

function Invoke-NshMatrix {
  $exe = Resolve-RepoPath $NshExe
  if (-not (Test-Path -LiteralPath $exe)) {
    throw "NSH release exe missing: $exe (run nsh package + package-windows.mjs first)"
  }
  $processName = [System.IO.Path]::GetFileNameWithoutExtension($exe)
  $captureScript = Join-Path $PSScriptRoot 'gpui-capture.ps1'
  $fixtures = @{
    editor = $txtFixture
    markdown = $mdFixture
    pdf = $pdfFixture
    office = (Join-Path $root 'apps/desktop-nsh/assets/fixtures/sample.docx')
  }
  # 视觉矩阵专用隔离数据目录（显式测试目录，逐轮清空避免共享快照/最近使用漂移）。
  $visualDataDir = Join-Path $env:APPDATA 'cn.wait.qraft.visual'
  if ($visualDataDir -notlike '*\cn.wait.qraft.visual') { throw "unexpected visual data dir: $visualDataDir" }
  if (Test-Path -LiteralPath $visualDataDir) { Remove-Item -LiteralPath $visualDataDir -Recurse -Force }
  $utf8NoBom = New-Object System.Text.UTF8Encoding($false)
  foreach ($scene in $nshScenes) {
    foreach ($size in $widths) {
      $out = Join-Path $outRoot ("nsh-{0}-{1}.png" -f $scene.name, $size.label)
      $prefs = Join-Path $fixtureDir ("nsh-prefs-{0}-{1}.json" -f $scene.name, $size.label)
      $config = Join-Path $fixtureDir ("nsh-config-{0}-{1}.json" -f $scene.name, $size.label)
      $workspace = Join-Path $fixtureDir ("nsh-workspace-{0}-{1}.json" -f $scene.name, $size.label)
      $prefsJson = '{"version":1,"language":"zh-CN","palette":"daylight","themeMode":"light","sidebarCollapsed":false,"favorites":[],"recents":[],"expandedCategories":[],"smartDetection":false,"updatedAt":4102444800000,"source":"visual"}'
      [System.IO.File]::WriteAllText($prefs, $prefsJson, $utf8NoBom)
      [System.IO.File]::WriteAllText($config, '{}', $utf8NoBom)
      [System.IO.File]::WriteAllText($workspace, '{}', $utf8NoBom)
      Get-Process -Name $processName -ErrorAction SilentlyContinue | Stop-Process -Force
      Start-Sleep -Milliseconds 250
      $env:QRAFT_APP_IDENTIFIER = 'cn.wait.qraft.visual'
      $env:QRAFT_NSH_PREFS = $prefs
      $env:QRAFT_NSH_CONFIG = $config
      $env:QRAFT_NSH_WORKSPACE = $workspace
      $env:QRAFT_NSH_ROUTE = $scene.route
      $env:QRAFT_NSH_WINDOW_SIZE = "{0}x{1}" -f $size.width, $size.height
      Remove-Item Env:QRAFT_NSH_SAMPLE -ErrorAction SilentlyContinue
      $argList = @()
      if ($scene.fixture) { $argList += @('--open', $fixtures[$scene.fixture]) }
      if ($argList.Count -gt 0) {
        $process = Start-Process -FilePath $exe -ArgumentList $argList -PassThru
      } else {
        $process = Start-Process -FilePath $exe -PassThru
      }
      try {
        $deadline = (Get-Date).AddSeconds(30)
        while ((Get-Date) -lt $deadline) {
          Start-Sleep -Milliseconds 100
          $process.Refresh()
          if ($process.HasExited) { throw "NSH exited early ($($process.ExitCode))" }
          if ($process.MainWindowHandle -ne 0) { break }
        }
        if ($process.MainWindowHandle -eq 0) { throw "NSH no main window ($($scene.name)/$($size.label))" }
        Start-Sleep -Milliseconds 1400
        & $captureScript -Out $out -ProcessName $processName | Out-Null
      }
      finally {
        if (-not $process.HasExited) {
          try { $process.CloseMainWindow() | Out-Null } catch { }
          if (-not $process.WaitForExit(3000)) { Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue }
        }
        Get-Process -Name $processName -ErrorAction SilentlyContinue | Stop-Process -Force
        Start-Sleep -Milliseconds 250
        Remove-Item Env:QRAFT_APP_IDENTIFIER, Env:QRAFT_NSH_PREFS, Env:QRAFT_NSH_CONFIG, Env:QRAFT_NSH_WORKSPACE, Env:QRAFT_NSH_ROUTE, Env:QRAFT_NSH_WINDOW_SIZE -ErrorAction SilentlyContinue
      }
      if (-not (Test-Path -LiteralPath $out)) { throw "Missing capture: $out" }
      if ((Get-Item -LiteralPath $out).Length -lt 4096) { throw "Empty capture: $out" }
      Write-Host ("captured {0} ({1} bytes)" -f $out, (Get-Item -LiteralPath $out).Length)
    }
  }
}

if ($Shell -eq 'all' -or $Shell -eq 'rune') { Invoke-RuneMatrix }
if ($Shell -eq 'all' -or $Shell -eq 'gpui') { Invoke-GpuiMatrix }
if ($Shell -eq 'all' -or $Shell -eq 'nsh') { Invoke-NshMatrix }

if ($PromoteBaseline) {
  if ([string]::IsNullOrWhiteSpace($Baseline)) { $Baseline = 'dist/visual/baseline' }
  $baselineRoot = Resolve-RepoPath $Baseline
  Remove-Item -LiteralPath $baselineRoot -Recurse -Force -ErrorAction SilentlyContinue
  New-Item -ItemType Directory -Force -Path $baselineRoot | Out-Null
  Get-ChildItem -LiteralPath $outRoot -Filter '*.png' -File | Copy-Item -Destination $baselineRoot
  Write-Host ("promoted {0} PNG files -> {1}" -f (Get-ChildItem -LiteralPath $baselineRoot -Filter '*.png').Count, $baselineRoot)
}

if (-not [string]::IsNullOrWhiteSpace($Baseline)) {
  $baselineRoot = Resolve-RepoPath $Baseline
  $rmseJson = Join-Path $outRoot 'rmse.json'
  $rmseArgs = @(
    '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File',
    (Join-Path $PSScriptRoot 'check-visual-rmse.ps1'),
    '-Baseline', $baselineRoot, '-Current', $outRoot, '-MaxRmsePct', $MaxRmsePct,
    '-IgnoreRect', ($IgnoreRect -join ','), '-JsonOut', $rmseJson
  )
  & powershell @rmseArgs
  if ($LASTEXITCODE -ne 0) { throw 'visual RMSE gate failed' }
}
