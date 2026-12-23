param(
  [string]$Exe = "apps/desktop-gpui/target/release/qraft-gpui.exe",
  [int]$Cycles = 2,
  [string]$Tools = "text_editor,json_formatter,base64_codec,markdown_editor,pdf_editor,office_editor,regex_tester,image_converter,qrcode_tool,hash_calculator,sql_formatter,text_compare",
  [string]$JsonOut = "dist/gpui-long-session.json"
)

# GPUI 长会话 RSS 探针：同一 release 进程内按 900ms 节拍循环打开 12 个工具
# （shell 的 QRAFT_GPUI_CYCLE_TOOLS 证据钩子），每步记录 WorkingSet64；
# 验证 LRU 缓存淘汰后 RSS 有界。隔离 identifier/prefs，不触碰用户数据。
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
if (-not [System.IO.Path]::IsPathRooted($Exe)) { $Exe = Join-Path $root $Exe }
if (-not (Test-Path -LiteralPath $Exe)) { throw "missing executable: $Exe" }

$dir = Join-Path $env:TEMP ("qraft-gpui-long-session-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$prefs = Join-Path $dir "prefs.json"
$trace = Join-Path $dir "cycles.txt"

Get-Process -Name qraft-gpui -ErrorAction SilentlyContinue | Stop-Process -Force
$wait = (Get-Date).AddSeconds(5)
while ((Get-Process -Name qraft-gpui -ErrorAction SilentlyContinue) -and (Get-Date) -lt $wait) {
  Start-Sleep -Milliseconds 50
}
Start-Sleep -Milliseconds 300

$env:QRAFT_APP_IDENTIFIER = "cn.wait.qraft.longsession"
$env:QRAFT_GPUI_PREFS = $prefs
$env:QRAFT_GPUI_WINDOW_SIZE = "1200x800"
$env:QRAFT_GPUI_CYCLE_TOOLS = $Tools
$env:QRAFT_GPUI_SESSION_TRACE_FILE = $trace
$process = Start-Process -FilePath $Exe -PassThru

$totalSteps = $Cycles * @($Tools.Split(",") | Where-Object { $_.Trim() }).Count
$samples = @()
$failures = @()
try {
  $deadline = (Get-Date).AddSeconds(20)
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 50
    $process.Refresh()
    if ($process.HasExited) { throw "process exited early: $($process.ExitCode)" }
    if ($process.MainWindowHandle -ne 0) { break }
  }
  if ($process.MainWindowHandle -eq 0) { throw "main window not found" }

  Start-Sleep -Milliseconds 800
  $process.Refresh()
  $baseline = [math]::Round($process.WorkingSet64 / 1MB, 2)
  $endAt = (Get-Date).AddSeconds(($totalSteps * 0.9) + 25)
  $lastCount = 0
  while ((Get-Date) -lt $endAt) {
    Start-Sleep -Milliseconds 900
    $process.Refresh()
    if ($process.HasExited) { throw "process exited during long session" }
    $rss = [math]::Round($process.WorkingSet64 / 1MB, 2)
    $lines = @()
    if (Test-Path -LiteralPath $trace) {
      $lines = @([System.IO.File]::ReadAllLines($trace) | Where-Object { $_ -match '^cycle ' })
    }
    $lastLine = if ($lines.Count -gt 0) { [string]$lines[-1] } else { "" }
    if ($lines.Count -ne $lastCount -or $lines.Count -ge $totalSteps) {
      $samples += [pscustomobject]@{
        trace = $lastLine
        completed = $lines.Count
        rssMb = $rss
      }
      $lastCount = $lines.Count
    }
    if ($lines.Count -ge $totalSteps) { break }
  }
  if ($lastCount -lt $totalSteps) {
    $failures += "long session did not complete all cycles ($lastCount/$totalSteps)"
  }
  $process.Refresh()
  $final = [math]::Round($process.WorkingSet64 / 1MB, 2)
  $peak = if ($samples.Count -gt 0) { [math]::Round(($samples | Measure-Object -Property rssMb -Maximum).Maximum, 2) } else { $final }
  $growthPct = if ($baseline -gt 0) { [math]::Round((($final - $baseline) / $baseline) * 100, 1) } else { 0 }
  $toolCount = @($Tools.Split(",") | Where-Object { $_.Trim() }).Count
  $warmSample = $samples | Where-Object { $_.completed -ge $toolCount } | Select-Object -First 1
  $steadyBaseline = if ($warmSample) { [double]$warmSample.rssMb } else { $baseline }
  $steadyGrowthPct = if ($steadyBaseline -gt 0) { [math]::Round((($final - $steadyBaseline) / $steadyBaseline) * 100, 1) } else { 0 }
  if ($steadyGrowthPct -gt 20) {
    $failures += "steady-state RSS grew $steadyGrowthPct% (>20%) from $steadyBaseline MB to $final MB"
  }
  if ($final -gt 180) { $failures += "final RSS $final MB exceeds 180 MB bounded-session guard" }
  if ($peak -gt 180) { $failures += "peak RSS $peak MB exceeds 180 MB bounded-session guard" }
} catch {
  $failures += $_.Exception.Message
  $baseline = 0
  $final = 0
  $peak = 0
  $growthPct = 0
  $steadyBaseline = 0
  $steadyGrowthPct = 0
} finally {
  if (-not $process.HasExited) { Stop-Process -Id $process.Id -Force }
  Remove-Item Env:QRAFT_APP_IDENTIFIER, Env:QRAFT_GPUI_PREFS, Env:QRAFT_GPUI_WINDOW_SIZE, Env:QRAFT_GPUI_CYCLE_TOOLS, Env:QRAFT_GPUI_SESSION_TRACE_FILE -ErrorAction SilentlyContinue
}

$result = [ordered]@{
  measuredAt = (Get-Date).ToUniversalTime().ToString("o")
  exe = $Exe
  cycles = $Cycles
  tools = @($Tools.Split(",") | ForEach-Object { $_.Trim() } | Where-Object { $_ })
  completedSteps = $lastCount
  totalSteps = $totalSteps
  baselineRssMb = $baseline
  steadyBaselineRssMb = $steadyBaseline
  finalRssMb = $final
  peakRssMb = $peak
  growthPct = $growthPct
  steadyGrowthPct = $steadyGrowthPct
  passed = ($failures.Count -eq 0)
  failures = $failures
  samples = $samples
}
$outPath = if ([System.IO.Path]::IsPathRooted($JsonOut)) { $JsonOut } else { Join-Path $root $JsonOut }
$parent = Split-Path -Parent $outPath
if ($parent -and -not (Test-Path -LiteralPath $parent)) {
  New-Item -ItemType Directory -Force -Path $parent | Out-Null
}
$result | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $outPath -Encoding utf8

Write-Output ("steps={0}/{1} baseline={2}MB steady={3}MB final={4}MB peak={5}MB coldGrowth={6}% steadyGrowth={7}% passed={8}" -f `
  $lastCount, $totalSteps, $baseline, $steadyBaseline, $final, $peak, $growthPct, $steadyGrowthPct, $result.passed)
if ($failures.Count -gt 0) {
  foreach ($failure in $failures) { Write-Error $failure }
  exit 1
}
