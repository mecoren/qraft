# desktop-nsh 长会话稳定性采样（第 61 轮 P6）。
#
# 通过 QRAFT_NSH_SMOKE_CYCLE 触发应用按目录顺序循环打开全部 46 工具，
# 在固定间隔采样 RSS，输出起始 / 峰值 / 结束与增长百分比；-Enforce 时超阈值退出 1。
#
# 用法：
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/nsh-long-session.ps1
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts/nsh-long-session.ps1 -Rounds 2 -SampleSeconds 18 -Enforce
param(
  [int]$Rounds = 2,
  [int]$SampleSeconds = 18,
  [string]$Exe = "",
  [string]$Out = "dist/nsh-long-session.json",
  [double]$MaxGrowthPct = 30,
  [double]$MaxGrowthMb = 25,
  [switch]$Enforce
)

$ErrorActionPreference = 'Stop'
$RepoRoot = Split-Path -Parent $PSScriptRoot
if (-not $Exe) { $Exe = Join-Path $RepoRoot 'dist/nsh/Qraft/Qraft.exe' }
if (-not (Test-Path -LiteralPath $Exe)) {
  throw "release package exe not found: $Exe (run nsh package + package-windows.mjs first)"
}
$Exe = (Resolve-Path -LiteralPath $Exe).Path
$ProcessName = [System.IO.Path]::GetFileNameWithoutExtension($Exe)
if (-not (Test-Path -LiteralPath (Split-Path -Parent $Out))) {
  New-Item -ItemType Directory -Path (Split-Path -Parent $Out) -Force | Out-Null
}

if (-not $env:QRAFT_APP_IDENTIFIER) { $env:QRAFT_APP_IDENTIFIER = 'cn.wait.qraft.perf' }
$PerfDir = Join-Path $env:TEMP 'qraft-nsh-long-session'
New-Item -ItemType Directory -Path $PerfDir -Force | Out-Null
foreach ($name in 'prefs.json', 'config.json', 'workspace.json') {
  $path = Join-Path $PerfDir $name
  if (-not (Test-Path -LiteralPath $path)) { Set-Content -LiteralPath $path -Value '{}' }
}
$env:QRAFT_NSH_PREFS = Join-Path $PerfDir 'prefs.json'
$env:QRAFT_NSH_CONFIG = Join-Path $PerfDir 'config.json'
$env:QRAFT_NSH_WORKSPACE = Join-Path $PerfDir 'workspace.json'
$env:QRAFT_NSH_ROUTE = 'welcome'
$env:QRAFT_NSH_SMOKE_CYCLE = [string]$Rounds

Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300

$psi = New-Object System.Diagnostics.ProcessStartInfo
$psi.FileName = $Exe
$psi.UseShellExecute = $true
$started = [System.Diagnostics.Stopwatch]::StartNew()
$proc = [System.Diagnostics.Process]::Start($psi)
$deadline = (Get-Date).AddSeconds(30)
while ((Get-Date) -lt $deadline) {
  try { $proc.Refresh() } catch { break }
  if ($proc.HasExited) { throw "NSH exited early ($($proc.ExitCode))" }
  if ($proc.MainWindowHandle -ne [IntPtr]::Zero) { break }
  Start-Sleep -Milliseconds 50
}
if ($proc.MainWindowHandle -eq [IntPtr]::Zero) {
  Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | Stop-Process -Force
  throw 'NSH main window did not appear'
}
Start-Sleep -Milliseconds 800
$proc.Refresh()
$samples = @()
$startMb = [math]::Round($proc.WorkingSet64 / 1MB, 2)
$peakMb = $startMb
$ticks = [int]($SampleSeconds * 2)
for ($i = 0; $i -le $ticks; $i++) {
  try { $proc.Refresh() } catch { break }
  if ($proc.HasExited) { break }
  $rssMb = [math]::Round($proc.WorkingSet64 / 1MB, 2)
  if ($rssMb -gt $peakMb) { $peakMb = $rssMb }
  $samples += [pscustomobject]@{ ms = [int]$started.Elapsed.TotalMilliseconds; rssMb = $rssMb }
  Start-Sleep -Milliseconds 500
}
$endMb = if ($samples.Count -gt 0) { $samples[$samples.Count - 1].rssMb } else { $startMb }
Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Milliseconds 300
Remove-Item Env:QRAFT_NSH_SMOKE_CYCLE -ErrorAction SilentlyContinue

$growthMb = [math]::Round($endMb - $startMb, 2)
$growthPct = if ($startMb -gt 0) { [math]::Round(($growthMb / $startMb) * 100, 2) } else { 0 }
# 预热窗口：首轮 46 工具挂载会一次性抬升常驻集（chunk/字体/渲染缓存），
# 长会话稳定性看预热后的稳态增长与尾部波动（最后 25% 采样极差）。
$warmupMs = [int]([math]::Max(6000, [int]($SampleSeconds * 1000 * 0.6)))
$steadySamples = @($samples | Where-Object { $_.ms -ge $warmupMs })
if ($steadySamples.Count -eq 0) { $steadySamples = @($samples | Select-Object -Last 1) }
$steadyStart = $steadySamples[0].rssMb
$steadyGrowthMb = [math]::Round($endMb - $steadyStart, 2)
$steadyGrowthPct = if ($steadyStart -gt 0) { [math]::Round(($steadyGrowthMb / $steadyStart) * 100, 2) } else { 0 }
$tailCount = [math]::Max(1, [int][math]::Ceiling($samples.Count / 4))
$tailSamples = @($samples | Select-Object -Last $tailCount)
$tailRange = if ($tailSamples.Count -gt 1) {
  [math]::Round((($tailSamples | Measure-Object rssMb -Maximum).Maximum) - (($tailSamples | Measure-Object rssMb -Minimum).Minimum), 2)
} else { 0 }
$maxTailRangeMb = 5
$budgetOk = ($steadyGrowthPct -le $MaxGrowthPct) -and ($steadyGrowthMb -le $MaxGrowthMb) -and ($tailRange -le $maxTailRangeMb)
$report = [ordered]@{
  exe = $Exe
  exeMb = [math]::Round((Get-Item -LiteralPath $Exe).Length / 1MB, 2)
  rounds = $Rounds
  sampleSeconds = $SampleSeconds
  sampleCount = $samples.Count
  startRssMb = $startMb
  peakRssMb = $peakMb
  endRssMb = $endMb
  warmupMs = $warmupMs
  steadyStartRssMb = $steadyStart
  steadyGrowthMb = $steadyGrowthMb
  steadyGrowthPct = $steadyGrowthPct
  tailRangeMb = $tailRange
  maxTailRangeMb = $maxTailRangeMb
  startToEndGrowthMb = $growthMb
  startToEndGrowthPct = $growthPct
  maxGrowthMb = $MaxGrowthMb
  maxGrowthPct = $MaxGrowthPct
  budgetOk = $budgetOk
  samples = $samples
}
$report | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $Out -Encoding UTF8
Write-Output ("NSH long session: rounds={0} samples={1} start={2}MB peak={3}MB steadyStart={4}MB end={5}MB steadyGrowth={6}MB ({7}%) tailRange={8}MB -> {9}" -f `
  $Rounds, $samples.Count, $startMb, $peakMb, $steadyStart, $endMb, $steadyGrowthMb, $steadyGrowthPct, $tailRange, $Out)
if (-not $budgetOk) {
  if ($Enforce) { throw "NSH long session growth exceeded budget (steady ${steadyGrowthMb}MB / ${steadyGrowthPct}%, tail range ${tailRange}MB)" }
  Write-Warning "NSH long session growth exceeded budget (steady ${steadyGrowthMb}MB / ${steadyGrowthPct}%, tail range ${tailRange}MB)"
}
