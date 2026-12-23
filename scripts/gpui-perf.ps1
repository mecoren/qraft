param(
  [string]$Exe = "apps/desktop-gpui/target/release/qraft-gpui.exe",
  [string]$ProcessName = "qraft-gpui",
  [string]$Arguments = "",
  [int]$Rounds = 3,
  [int]$IdleSeconds = 10,
  [string]$JsonOut = ""
)

# GPUI release 性能口径（与 prd/gpui-migration/evidence/performance-gpui.md 一致）：
# 外部可见时间轮询 MainWindowHandle；first-frame 读 QRAFT_GPUI_STARTUP_TRACE_FILE；
# RSS 取可见后 8s 的 WorkingSet64；空闲 CPU 取随后 IdleSeconds 的单核百分比。
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
if (-not [System.IO.Path]::IsPathRooted($Exe)) {
  $Exe = Join-Path $root $Exe
}
if (-not (Test-Path -LiteralPath $Exe)) {
  throw "missing executable: $Exe"
}

$prefs = Join-Path $env:TEMP "qraft-gpui-perf-prefs.json"
$trace = Join-Path $env:TEMP "qraft-gpui-perf-trace.txt"
$samples = @()

function Get-Median([object[]]$Values) {
  $numbers = @($Values | Where-Object { $null -ne $_ } | ForEach-Object { [double]$_ })
  if ($numbers.Count -eq 0) { return $null }
  $sorted = $numbers | Sort-Object
  $middle = [math]::Floor($sorted.Count / 2)
  if ($sorted.Count % 2 -eq 0) {
    return [math]::Round((($sorted[$middle - 1] + $sorted[$middle]) / 2), 2)
  }
  return [math]::Round($sorted[$middle], 2)
}

$env:QRAFT_APP_IDENTIFIER = "cn.wait.qraft.perf"

for ($round = 1; $round -le $Rounds; $round++) {
  Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | Stop-Process -Force
  # 单实例 mutex 释放有延迟；等上一轮进程完全退出，避免下一轮误判已在运行而立即退出。
  $exitWait = (Get-Date).AddSeconds(5)
  while ((Get-Process -Name $ProcessName -ErrorAction SilentlyContinue) -and (Get-Date) -lt $exitWait) {
    Start-Sleep -Milliseconds 100
  }
  Start-Sleep -Milliseconds 400
  Remove-Item -LiteralPath $trace -ErrorAction SilentlyContinue

  $env:QRAFT_GPUI_PREFS = $prefs
  $env:QRAFT_GPUI_STARTUP_TRACE = "1"
  $env:QRAFT_GPUI_STARTUP_TRACE_FILE = $trace
  $watch = [System.Diagnostics.Stopwatch]::StartNew()
  $process = if ([string]::IsNullOrWhiteSpace($Arguments)) {
    Start-Process -FilePath $Exe -PassThru
  } else {
    Start-Process -FilePath $Exe -ArgumentList $Arguments -PassThru
  }
  $deadline = (Get-Date).AddSeconds(20)
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 20
    $process.Refresh()
    if ($process.HasExited) { throw "process exited early: $($process.ExitCode)" }
    if ($process.MainWindowHandle -ne 0) { break }
  }
  $watch.Stop()
  if ($process.MainWindowHandle -eq 0) { throw "no main window" }
  $external = $watch.ElapsedMilliseconds

  Start-Sleep -Seconds 8
  $process.Refresh()
  $rss = [math]::Round($process.WorkingSet64 / 1MB, 1)

  $cpuStart = $process.TotalProcessorTime.TotalSeconds
  Start-Sleep -Seconds $IdleSeconds
  $process.Refresh()
  $cpuEnd = $process.TotalProcessorTime.TotalSeconds
  $cpu = [math]::Round((($cpuEnd - $cpuStart) / $IdleSeconds) * 100, 2)

  $first = "?"
  $windowOpen = "?"
  $firstFrameMs = $null
  if (Test-Path -LiteralPath $trace) {
    $lines = Get-Content -LiteralPath $trace
    $firstLine = $lines | Where-Object { $_ -match "first-frame" } | Select-Object -Last 1
    $openLine = $lines | Where-Object { $_ -match "window-open" } | Select-Object -Last 1
    if ($firstLine) { $first = $firstLine }
    if ($openLine) { $windowOpen = $openLine }
    if ($first -match "first-frame:\s*(\d+)\s*ms") { $firstFrameMs = [double]$Matches[1] }
  }

  Write-Output ("ROUND {0} external={1}ms rss={2}MB idleCpu={3}% firstFrame={4} windowOpen={5}" -f $round, $external, $rss, $cpu, $first, $windowOpen)
  $samples += [pscustomobject]@{
    round = $round
    externalMs = [double]$external
    firstFrameMs = $firstFrameMs
    rssMb = [double]$rss
    idleCpuPct = [double]$cpu
  }
  Stop-Process -Id $process.Id -Force
  Remove-Item Env:QRAFT_GPUI_STARTUP_TRACE -ErrorAction SilentlyContinue
  Remove-Item Env:QRAFT_GPUI_STARTUP_TRACE_FILE -ErrorAction SilentlyContinue
}

if (-not [string]::IsNullOrWhiteSpace($JsonOut)) {
  $summary = [pscustomobject]@{
    rounds = $samples
    medianStartupMs = Get-Median($samples | ForEach-Object { $_.externalMs })
    medianFirstFrameMs = Get-Median($samples | ForEach-Object { $_.firstFrameMs })
    medianRssMb = Get-Median($samples | ForEach-Object { $_.rssMb })
    medianIdleCpuPct = Get-Median($samples | ForEach-Object { $_.idleCpuPct })
  }
  $outPath = if ([System.IO.Path]::IsPathRooted($JsonOut)) { $JsonOut } else { Join-Path $root $JsonOut }
  $parent = Split-Path -Parent $outPath
  if ($parent -and -not (Test-Path -LiteralPath $parent)) {
    New-Item -ItemType Directory -Force -Path $parent | Out-Null
  }
  $summary | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $outPath -Encoding utf8
  Write-Output ("JSON {0}" -f $outPath)
}
