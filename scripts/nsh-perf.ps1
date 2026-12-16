# desktop-nsh release 性能采样（启动 / RSS / 空闲 CPU，3 轮默认）。
#
# 用法：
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
  $Exe = Join-Path $RepoRoot 'apps/desktop-nsh/target/release/qraft-nsh.exe'
}
if (-not (Test-Path -LiteralPath $Exe)) {
  throw "release exe not found: $Exe (run cargo build --release --locked first)"
}
$Exe = (Resolve-Path -LiteralPath $Exe).Path
if (-not (Test-Path -LiteralPath (Split-Path -Parent $Out))) {
  New-Item -ItemType Directory -Path (Split-Path -Parent $Out) -Force | Out-Null
}

Get-Process -Name qraft-nsh -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300

$rounds = @()
for ($i = 1; $i -le $Rounds; $i++) {
  $env:QRAFT_NSH_ROUTE = $Route
  $env:QRAFT_NSH_PREFS = Join-Path $env:TEMP "qraft-nsh-perf-prefs.json"
  $started = [System.Diagnostics.Stopwatch]::StartNew()
  $proc = Start-Process -FilePath $Exe -PassThru
  $hwnd = [IntPtr]::Zero
  while ($started.Elapsed.TotalMilliseconds -lt 15000) {
    $p = Get-Process -Id $proc.Id -ErrorAction SilentlyContinue
    if ($p -and $p.MainWindowHandle -ne 0) { $hwnd = $p.MainWindowHandle; break }
    Start-Sleep -Milliseconds 10
  }
  $startupMs = [math]::Round($started.Elapsed.TotalMilliseconds, 1)
  if ($hwnd -eq [IntPtr]::Zero) {
    Get-Process -Name qraft-nsh -ErrorAction SilentlyContinue | Stop-Process -Force
    throw "window did not appear in round $i"
  }
  Start-Sleep -Milliseconds 1500
  $p = Get-Process -Id $proc.Id -ErrorAction Stop
  $rssMb = [math]::Round($p.WorkingSet64 / 1MB, 2)
  $cpuBefore = $p.TotalProcessorTime.TotalMilliseconds
  Start-Sleep -Seconds $IdleSeconds
  $p.Refresh()
  $cpuDelta = $p.TotalProcessorTime.TotalMilliseconds - $cpuBefore
  $cpuPct = [math]::Round(($cpuDelta / ($IdleSeconds * 1000 * [Environment]::ProcessorCount)) * 100, 3)
  $rounds += [pscustomobject]@{
    round = $i
    startupMs = $startupMs
    rssMb = $rssMb
    idleCpuPct = $cpuPct
  }
  Get-Process -Name qraft-nsh -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep -Milliseconds 400
}

function Get-Median([double[]]$Values) {
  $sorted = $Values | Sort-Object
  $mid = [math]::Floor($sorted.Count / 2)
  if ($sorted.Count % 2 -eq 0) { return ($sorted[$mid - 1] + $sorted[$mid]) / 2 }
  return $sorted[$mid]
}

$medianStartup = Get-Median ($rounds | ForEach-Object { $_.startupMs })
$medianRss = Get-Median ($rounds | ForEach-Object { $_.rssMb })
$medianCpu = Get-Median ($rounds | ForEach-Object { $_.idleCpuPct })
$report = [ordered]@{
  exe = $Exe
  exeMb = [math]::Round((Get-Item -LiteralPath $Exe).Length / 1MB, 2)
  route = $Route
  rounds = $rounds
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
