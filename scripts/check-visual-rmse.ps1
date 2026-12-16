#Requires -Version 5.1
<#
.SYNOPSIS
  视觉回归 RMSE 门禁：对比基线/当前截图，超阈值失败。

.DESCRIPTION
  基线截图按仓库约定不入库（`.gitignore` 排除 `prd/gpui-migration/baseline/*.png`），
  因此本脚本在 CI 只跑 `-SelfTest` 验证算法；真实对比在本地或自托管 runner 上执行：

    powershell -File scripts/check-visual-rmse.ps1 `
      -Baseline prd/gpui-migration/baseline `
      -Current dist/gpui-capture `
      -IgnoreRect "0,0,1280,120","0,600,1280,120" `
      -MaxRmsePct 2.5

  `-IgnoreRect` 用于排除文本密集区域（工具条/正文），只对非文本区域计算 RMSE。
  两图尺寸必须一致；目录按相对路径配对，当前图缺失即失败。

.EXAMPLE
  powershell -File scripts/check-visual-rmse.ps1 -SelfTest
#>
param(
  [string]$Baseline = '',
  [string]$Current = '',
  [double]$MaxRmsePct = 2.5,
  [string[]]$IgnoreRect = @(),
  [string]$JsonOut = '',
  [switch]$SelfTest
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
if (-not ('QraftRmse' -as [type])) {
  Add-Type @"
using System;
public static class QraftRmse {
  public static double Measure(byte[] a, byte[] b, int stride, int width, int height, int[] rects) {
    double sum = 0.0;
    long count = 0;
    int rectCount = rects.Length / 4;
    for (int y = 0; y < height; y++) {
      for (int x = 0; x < width; x++) {
        bool skip = false;
        for (int r = 0; r < rectCount; r++) {
          int rx = rects[r * 4], ry = rects[r * 4 + 1];
          int rw = rects[r * 4 + 2], rh = rects[r * 4 + 3];
          if (x >= rx && x < rx + rw && y >= ry && y < ry + rh) { skip = true; break; }
        }
        if (skip) continue;
        int offset = y * stride + x * 4;
        int dr = (int)a[offset] - (int)b[offset];
        int dg = (int)a[offset + 1] - (int)b[offset + 1];
        int db = (int)a[offset + 2] - (int)b[offset + 2];
        sum += dr * dr + dg * dg + db * db;
        count += 3;
      }
    }
    if (count == 0) throw new InvalidOperationException("empty pixel set");
    return Math.Sqrt(sum / count) / 255.0 * 100.0;
  }
}
"@
}

function Get-PixelBuffer([string]$Path) {
  $bitmap = [System.Drawing.Bitmap]::new($Path)
  try {
    $rect = [System.Drawing.Rectangle]::new(0, 0, $bitmap.Width, $bitmap.Height)
    $data = $bitmap.LockBits(
      $rect,
      [System.Drawing.Imaging.ImageLockMode]::ReadOnly,
      [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    try {
      $bytes = New-Object byte[] ($data.Stride * $bitmap.Height)
      [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $bytes, 0, $bytes.Length)
      return [pscustomobject]@{
        width = $bitmap.Width
        height = $bitmap.Height
        stride = $data.Stride
        bytes = $bytes
      }
    }
    finally {
      $bitmap.UnlockBits($data)
    }
  }
  finally {
    $bitmap.Dispose()
  }
}

function Convert-Rect([string]$Text) {
  $parts = $Text.Split(',') | ForEach-Object { [int]$_.Trim() }
  if ($parts.Count -ne 4) { throw "非法 -IgnoreRect：$Text（需要 x,y,w,h）" }
  return [pscustomobject]@{ x = $parts[0]; y = $parts[1]; w = $parts[2]; h = $parts[3] }
}

function Test-InRect([int]$X, [int]$Y, [object[]]$Rects) {
  foreach ($rect in $Rects) {
    if ($X -ge $rect.x -and $X -lt ($rect.x + $rect.w) -and
        $Y -ge $rect.y -and $Y -lt ($rect.y + $rect.h)) {
      return $true
    }
  }
  return $false
}

function Measure-Rmse([object]$BaselineBuffer, [object]$CurrentBuffer, [object[]]$Rects) {
  if ($BaselineBuffer.width -ne $CurrentBuffer.width -or
      $BaselineBuffer.height -ne $CurrentBuffer.height) {
    throw ("尺寸不一致：{0}x{1} vs {2}x{3}" -f `
      $BaselineBuffer.width, $BaselineBuffer.height, $CurrentBuffer.width, $CurrentBuffer.height)
  }
  $flat = [System.Collections.Generic.List[int]]::new()
  foreach ($rect in $Rects) {
    $flat.Add([int]$rect.x)
    $flat.Add([int]$rect.y)
    $flat.Add([int]$rect.w)
    $flat.Add([int]$rect.h)
  }
  try {
    $value = [QraftRmse]::Measure(
      $BaselineBuffer.bytes,
      $CurrentBuffer.bytes,
      $BaselineBuffer.stride,
      $BaselineBuffer.width,
      $BaselineBuffer.height,
      $flat.ToArray())
  }
  catch [System.InvalidOperationException] {
    throw '所有像素都被 -IgnoreRect 排除，无法计算 RMSE'
  }
  return [math]::Round($value, 4)
}

function Invoke-SelfTest {
  $temp = Join-Path ([System.IO.Path]::GetTempPath()) ("qraft-rmse-" + [guid]::NewGuid())
  $baselineDir = Join-Path $temp 'baseline'
  $currentDir = Join-Path $temp 'current'
  New-Item -ItemType Directory -Force -Path $baselineDir, $currentDir | Out-Null
  try {
    foreach ($pair in @(
        @{ name = 'same'; paint = $false },
        @{ name = 'diff'; paint = $true }
      )) {
      foreach ($dir in @($baselineDir, $currentDir)) {
        $bitmap = [System.Drawing.Bitmap]::new(64, 64)
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        $graphics.Clear([System.Drawing.Color]::Black)
        if ($pair.paint -and $dir -eq $currentDir) {
          $graphics.FillRectangle([System.Drawing.Brushes]::White, 10, 10, 4, 4)
        }
        $graphics.Dispose()
        $bitmap.Save((Join-Path $dir ($pair.name + '.png')), [System.Drawing.Imaging.ImageFormat]::Png)
        $bitmap.Dispose()
      }
    }

    $same = Measure-Rmse `
      (Get-PixelBuffer (Join-Path $baselineDir 'same.png')) `
      (Get-PixelBuffer (Join-Path $currentDir 'same.png')) @()
    $diff = Measure-Rmse `
      (Get-PixelBuffer (Join-Path $baselineDir 'diff.png')) `
      (Get-PixelBuffer (Join-Path $currentDir 'diff.png')) @()
    $masked = Measure-Rmse `
      (Get-PixelBuffer (Join-Path $baselineDir 'diff.png')) `
      (Get-PixelBuffer (Join-Path $currentDir 'diff.png')) `
      @(Convert-Rect '10,10,4,4')

    if ($same -ne 0) { throw "相同图 RMSE 应为 0，实际 $same" }
    if ($diff -le 0) { throw "差异图 RMSE 应大于 0，实际 $diff" }
    if ($masked -ne 0) { throw "忽略差异区域后 RMSE 应为 0，实际 $masked" }
    Write-Host ("SELFTEST PASS same={0}% diff={1}% masked={2}%" -f $same, $diff, $masked)
    return $true
  }
  finally {
    Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
  }
}

if ($SelfTest) {
  $null = Invoke-SelfTest
  exit 0
}

if ([string]::IsNullOrWhiteSpace($Baseline) -or [string]::IsNullOrWhiteSpace($Current)) {
  throw '需要 -Baseline 与 -Current（或使用 -SelfTest）'
}
$baselineRoot = (Resolve-Path -LiteralPath $Baseline).Path
$currentRoot = (Resolve-Path -LiteralPath $Current).Path
$rects = @($IgnoreRect | ForEach-Object { Convert-Rect $_ })

$files = @(Get-ChildItem -LiteralPath $baselineRoot -Filter '*.png' -Recurse -File)
if ($files.Count -eq 0) { throw "基线目录没有 PNG：$baselineRoot" }

$results = @()
$failed = $false
foreach ($file in $files) {
  $relative = $file.FullName.Substring($baselineRoot.Length).TrimStart('\', '/')
  $currentPath = Join-Path $currentRoot $relative
  if (-not (Test-Path -LiteralPath $currentPath)) {
    Write-Output ("MISS {0}" -f $relative)
    $failed = $true
    continue
  }
  $rmse = Measure-Rmse (Get-PixelBuffer $file.FullName) (Get-PixelBuffer $currentPath) $rects
  $pass = $rmse -le $MaxRmsePct
  if (-not $pass) { $failed = $true }
  Write-Output ("{0} {1} rmse={2}% (max {3}%)" -f `
    $(if ($pass) { 'PASS' } else { 'FAIL' }), $relative, $rmse, $MaxRmsePct)
  $results += [pscustomobject]@{ file = $relative; rmsePct = $rmse; pass = $pass }
}

if (-not [string]::IsNullOrWhiteSpace($JsonOut)) {
  $json = [pscustomobject]@{
    maxRmsePct = $MaxRmsePct
    ignoreRects = $IgnoreRect
    passed = -not $failed
    files = $results
  }
  $json | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $JsonOut -Encoding utf8
  Write-Output ("JSON {0}" -f $JsonOut)
}

if ($failed) { exit 1 }
Write-Output '视觉回归 RMSE：全部通过'
