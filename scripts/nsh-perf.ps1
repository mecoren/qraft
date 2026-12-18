# desktop-nsh release 性能采样（启动 / RSS / 空闲 CPU，3 轮默认）。
#
# 用法（默认采样 dist/nsh/Qraft/Qraft.exe，环境隔离到 cn.wait.qraft.perf）：
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/nsh-perf.ps1
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/nsh-perf.ps1 -Rounds 3 -Out dist/nsh-perf.json
#   ... -Enforce   # 超出 budget 时退出 1
param(
  [int]$Rounds = 3,
  [int]$IdleSeconds = 3,
  [string]$Exe = "",
  [string]$Out = "dist/nsh-perf.json",
  [string]$Route = "welcome",
  [switch]$Enforce,
  [double]$MaxStartupMs = 550,
  [double]$MaxRssMb = 100,
  [double]$MaxIdleCpuPct = 1.0
)

$ErrorActionPreference = 'Stop'
$RepoRoot = Split-Path -Parent $PSScriptRoot
if (-not $Exe) {
  $Exe = Join-Path $RepoRoot 'dist/nsh/Qraft/Qraft.exe'
}
if (-not (Test-Path -LiteralPath $Exe)) {
  throw "release package exe not found: $Exe (run nsh package + package-windows.mjs first)"
}
$Exe = (Resolve-Path -LiteralPath $Exe).Path
$ProcessName = [System.IO.Path]::GetFileNameWithoutExtension($Exe)
if (-not (Test-Path -LiteralPath (Split-Path -Parent $Out))) {
  New-Item -ItemType Directory -Path (Split-Path -Parent $Out) -Force | Out-Null
}

if (-not $env:QRAFT_APP_IDENTIFIER) { $env:QRAFT_APP_IDENTIFIER = 'cn.wait.qraft.perf' }
$PerfDir = Join-Path $env:TEMP 'qraft-nsh-perf'
New-Item -ItemType Directory -Path $PerfDir -Force | Out-Null
foreach ($name in 'prefs.json', 'config.json', 'workspace.json') {
  $path = Join-Path $PerfDir $name
  if (-not (Test-Path -LiteralPath $path)) { Set-Content -LiteralPath $path -Value '{}' }
}
$env:QRAFT_NSH_PREFS = Join-Path $PerfDir 'prefs.json'
$env:QRAFT_NSH_CONFIG = Join-Path $PerfDir 'config.json'
$env:QRAFT_NSH_WORKSPACE = Join-Path $PerfDir 'workspace.json'

Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300

$samples = @()
for ($i = 1; $i -le $Rounds; $i++) {
  $env:QRAFT_NSH_ROUTE = $Route
  $started = [System.Diagnostics.Stopwatch]::StartNew()
  $psi = New-Object System.Diagnostics.ProcessStartInfo
  $psi.FileName = $Exe
  $psi.UseShellExecute = $true
  $proc = [System.Diagnostics.Process]::Start($psi)
  $hwnd = [IntPtr]::Zero
  while ($started.Elapsed.TotalMilliseconds -lt 15000) {
    try { $proc.Refresh() } catch { break }
    if ($proc.HasExited) { break }
    if ($proc.MainWindowHandle -ne [IntPtr]::Zero) { $hwnd = $proc.MainWindowHandle; break }
    Start-Sleep -Milliseconds 5
  }
  $startupMs = [math]::Round($started.Elapsed.TotalMilliseconds, 1)
  if ($hwnd -eq [IntPtr]::Zero) {
    Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | Stop-Process -Force
    throw "window did not appear in round $i"
  }
  Start-Sleep -Milliseconds 1500
  $proc.Refresh()
  $rssMb = [math]::Round($proc.WorkingSet64 / 1MB, 2)
  $cpuBefore = $proc.TotalProcessorTime.TotalMilliseconds
  Start-Sleep -Seconds $IdleSeconds
  $proc.Refresh()
  $cpuDelta = $proc.TotalProcessorTime.TotalMilliseconds - $cpuBefore
  $cpuPct = [math]::Round(($cpuDelta / ($IdleSeconds * 1000 * [Environment]::ProcessorCount)) * 100, 3)
  $samples += [pscustomobject]@{
    round = $i
    startupMs = $startupMs
    rssMb = $rssMb
    idleCpuPct = $cpuPct
  }
  Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep -Milliseconds 400
}

function Get-Median([double[]]$Values) {
  $sorted = $Values | Sort-Object
  $mid = [math]::Floor($sorted.Count / 2)
  if ($sorted.Count % 2 -eq 0) { return ($sorted[$mid - 1] + $sorted[$mid]) / 2 }
  return $sorted[$mid]
}

$medianStartup = Get-Median ($samples | ForEach-Object { $_.startupMs })
$medianRss = Get-Median ($samples | ForEach-Object { $_.rssMb })
$medianCpu = Get-Median ($samples | ForEach-Object { $_.idleCpuPct })
$report = [ordered]@{
  exe = $Exe
  exeMb = [math]::Round((Get-Item -LiteralPath $Exe).Length / 1MB, 2)
  route = $Route
  rounds = $samples
  medianStartupMs = $medianStartup
  medianRssMb = $medianRss
  medianIdleCpuPct = $medianCpu
  budget = @{ startupMs = $MaxStartupMs; rssMb = $MaxRssMb; idleCpuPct = $MaxIdleCpuPct }
}
$report | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $Out -Encoding UTF8
$report | ConvertTo-Json -Depth 6

$failures = @()
if ($medianStartup -gt $MaxStartupMs) { $failures += "startup ${medianStartup}ms > ${MaxStartupMs}ms" }
if ($medianRss -gt $MaxRssMb) { $failures += "rss ${medianRss}MB > ${MaxRssMb}MB" }
if ($medianCpu -gt $MaxIdleCpuPct) { $failures += "idleCpu ${medianCpu}% > ${MaxIdleCpuPct}%" }
if ($failures.Count -gt 0) {
  Write-Host ("BUDGET_FAIL: " + ($failures -join '; '))
  if ($Enforce) { exit 1 }
} else {
  Write-Host 'BUDGET_OK'
}
