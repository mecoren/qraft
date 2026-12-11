param(
  [string]$Exe = "apps/desktop-gpui/target/release/qraft-gpui.exe",
  [string]$ProcessName = "qraft-gpui",
  [string]$Arguments = "",
  [int]$Rounds = 3,
  [int]$IdleSeconds = 10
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

for ($round = 1; $round -le $Rounds; $round++) {
  Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | Stop-Process -Force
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
  if (Test-Path -LiteralPath $trace) {
    $lines = Get-Content -LiteralPath $trace
    $firstLine = $lines | Where-Object { $_ -match "first-frame" } | Select-Object -Last 1
    $openLine = $lines | Where-Object { $_ -match "window-open" } | Select-Object -Last 1
    if ($firstLine) { $first = $firstLine }
    if ($openLine) { $windowOpen = $openLine }
  }

  Write-Output ("ROUND {0} external={1}ms rss={2}MB idleCpu={3}% firstFrame={4} windowOpen={5}" -f $round, $external, $rss, $cpu, $first, $windowOpen)
  Stop-Process -Id $process.Id -Force
  Remove-Item Env:QRAFT_GPUI_STARTUP_TRACE -ErrorAction SilentlyContinue
  Remove-Item Env:QRAFT_GPUI_STARTUP_TRACE_FILE -ErrorAction SilentlyContinue
}
