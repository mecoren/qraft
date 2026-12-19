#Requires -Version 5.1
<#
.SYNOPSIS
  三壳同协议性能基线：Tauri / GPUI / Rune 各 3 轮取中位数。

.DESCRIPTION
  统一口径（不再混用“外部可见 / 首帧 / 首视图”）：
    - externalMs   : 进程 Start → MainWindowHandle 非零的墙钟时间（三壳相同）；
    - firstFrameMs : 应用自报首帧，仅 GPUI/Rune 有启动埋点；Tauri 记 null；
    - rssTreeMb    : 主窗口可见 8s 后，根进程 + 全部后代的 WorkingSet 合计；
    - idleCpuPct   : 随后 IdleSeconds 内整棵进程树的 CPU 增量 / 墙钟（单核口径）；
    - exe/installer/zip : 构建产物体积，缺失记 null。
  Tauri 的 WebView2 子进程按父子关系归入进程树；GPUI/Rune 通常只有单进程。

.EXAMPLE
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts/three-shell-perf.ps1 -Shell all
  powershell -NoProfile -ExecutionPolicy Bypass -File scripts/three-shell-perf.ps1 -Shell gpui -Rounds 3
#>
param(
  [ValidateSet('all', 'tauri', 'gpui', 'rune')]
  [string]$Shell = 'all',
  [string]$TauriExe = 'apps/desktop-tauri/src-tauri/target/release/qraft.exe',
  [string]$GpuiExe = 'apps/desktop-gpui/target/release/qraft-gpui.exe',
  [string]$RuneExe = '',
  [int]$Rounds = 3,
  [int]$IdleSeconds = 10,
  [double]$MaxSystemLoadPct = 0,
  [string]$JsonOut = 'dist/three-shell-perf.json'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot

function Get-SystemLoadPct {
  $samples = @(Get-CimInstance Win32_Processor | ForEach-Object { [double]$_.LoadPercentage })
  if ($samples.Count -eq 0) { return $null }
  return [math]::Round(($samples | Measure-Object -Average).Average, 1)
}

function Resolve-RepoPath([string]$Path) {
  if ([string]::IsNullOrWhiteSpace($Path)) { return $null }
  if ([System.IO.Path]::IsPathRooted($Path)) { return $Path }
  return (Join-Path $root $Path)
}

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

function Get-NewestFile([string]$Pattern) {
  $files = @(Get-ChildItem -Path (Join-Path $root $Pattern) -File -ErrorAction SilentlyContinue |
    Sort-Object LastWriteTime -Descending)
  if ($files.Count -eq 0) { return $null }
  return $files[0].FullName
}

function Get-SizeMb([string]$Path) {
  if ([string]::IsNullOrWhiteSpace($Path) -or -not (Test-Path -LiteralPath $Path)) { return $null }
  return [math]::Round((Get-Item -LiteralPath $Path).Length / 1MB, 2)
}

function Get-TreeProcessIds([int]$RootId) {
  $all = @(Get-CimInstance Win32_Process -ErrorAction SilentlyContinue |
    Select-Object ProcessId, ParentProcessId)
  $ids = [System.Collections.Generic.List[int]]::new()
  $ids.Add($RootId)
  $changed = $true
  while ($changed) {
    $changed = $false
    foreach ($item in $all) {
      $parentId = [int]$item.ParentProcessId
      $processId = [int]$item.ProcessId
      if ($ids.Contains($parentId) -and -not $ids.Contains($processId)) {
        $ids.Add($processId)
        $changed = $true
      }
    }
  }
  return $ids.ToArray()
}

function Get-TreeSnapshot([int]$RootId) {
  $ids = Get-TreeProcessIds $RootId
  $workingSet = [uint64]0
  $cpuSeconds = 0.0
  $count = 0
  foreach ($id in $ids) {
    $process = Get-Process -Id $id -ErrorAction SilentlyContinue
    if ($null -eq $process) { continue }
    $workingSet += [uint64]$process.WorkingSet64
    $cpuSeconds += $process.TotalProcessorTime.TotalSeconds
    $count += 1
  }
  return [pscustomobject]@{
    processCount = $count
    workingSetBytes = $workingSet
    cpuSeconds = $cpuSeconds
  }
}

function Stop-QraftProcess([string]$Name) {
  $processes = @(Get-Process -Name $Name -ErrorAction SilentlyContinue)
  # 先正常关窗，让 Rune release_instance / 壳层落盘退出；强杀会让下一轮等单实例锁。
  foreach ($process in $processes) {
    try { $process.CloseMainWindow() | Out-Null } catch { }
  }
  foreach ($process in $processes) {
    if (-not $process.HasExited) {
      try { $process.WaitForExit(3000) | Out-Null } catch { }
    }
    if (-not $process.HasExited) {
      Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
      try { $process.WaitForExit(3000) | Out-Null } catch { }
    }
  }
  Start-Sleep -Milliseconds 800
}

function Invoke-ShellRounds {
  param(
    [string]$Name,
    [string]$Exe,
    [string]$ProcessName,
    [hashtable]$Environment,
    [string]$TraceFile,
    [string]$TraceEnvKey,
    [string]$FirstFramePattern
  )

  $exePath = Resolve-RepoPath $Exe
  if (-not (Test-Path -LiteralPath $exePath)) {
    throw "$Name executable missing: $exePath"
  }

  $samples = @()
  for ($round = 1; $round -le $Rounds; $round++) {
    Stop-QraftProcess $ProcessName

    # 每轮独立 trace，避免上一进程未完全退出时文件锁导致首帧行静默丢失。
    $roundTrace = $TraceFile
    if ($TraceFile) {
      $traceDir = Split-Path -Parent $TraceFile
      $traceExt = [System.IO.Path]::GetExtension($TraceFile)
      $traceBase = [System.IO.Path]::GetFileNameWithoutExtension($TraceFile)
      $roundTrace = Join-Path $traceDir ("{0}-r{1}{2}" -f $traceBase, $round, $traceExt)
      if (Test-Path -LiteralPath $roundTrace) {
        Remove-Item -LiteralPath $roundTrace -Force
      }
    }

    foreach ($key in $Environment.Keys) {
      Set-Item -Path "Env:$key" -Value $Environment[$key]
    }
    if ($TraceEnvKey) {
      Set-Item -Path "Env:$TraceEnvKey" -Value $roundTrace
    }

    $watch = [System.Diagnostics.Stopwatch]::StartNew()
    $process = Start-Process -FilePath $exePath -PassThru
    $deadline = (Get-Date).AddSeconds(30)
    while ((Get-Date) -lt $deadline) {
      Start-Sleep -Milliseconds 20
      $process.Refresh()
      if ($process.HasExited) { throw "$Name exited early (code=$($process.ExitCode))" }
      if ($process.MainWindowHandle -ne 0) { break }
    }
    $watch.Stop()
    if ($process.MainWindowHandle -eq 0) { throw "$Name no main window within 30s" }
    $externalMs = $watch.ElapsedMilliseconds

    Start-Sleep -Seconds 8
    $settled = Get-TreeSnapshot $process.Id
    $rssMb = [math]::Round($settled.workingSetBytes / 1MB, 2)

    $cpuStart = (Get-TreeSnapshot $process.Id).cpuSeconds
    $cpuWatch = [System.Diagnostics.Stopwatch]::StartNew()
    Start-Sleep -Seconds $IdleSeconds
    $cpuWatch.Stop()
    $cpuEnd = (Get-TreeSnapshot $process.Id).cpuSeconds
    $idleCpuPct = 0.0
    if ($cpuWatch.ElapsedMilliseconds -gt 0) {
      $idleCpuPct = [math]::Round(
        (($cpuEnd - $cpuStart) / ($cpuWatch.ElapsedMilliseconds / 1000.0)) * 100, 2)
    }

    $firstFrameMs = $null
    if ($roundTrace -and (Test-Path -LiteralPath $roundTrace)) {
      $match = Select-String -LiteralPath $roundTrace -Pattern $FirstFramePattern |
        Select-Object -Last 1
      if ($match -and $match.Matches.Count -gt 0) {
        $firstFrameMs = [double]$match.Matches[0].Groups[1].Value
      }
    }

    Write-Host ("[{0}] round {1}: external={2}ms firstFrame={3} rssTree={4}MB idleCpu={5}% procs={6}" -f `
      $Name, $round, $externalMs,
      $(if ($null -eq $firstFrameMs) { 'n/a' } else { "$firstFrameMs" }),
      $rssMb, $idleCpuPct, $settled.processCount)

    $samples += [pscustomobject]@{
      round = $round
      externalMs = [double]$externalMs
      firstFrameMs = $firstFrameMs
      rssTreeMb = [double]$rssMb
      idleCpuPct = [double]$idleCpuPct
      processCount = [int]$settled.processCount
    }

    Stop-QraftProcess $ProcessName
    foreach ($key in $Environment.Keys) {
      Remove-Item -Path "Env:$key" -ErrorAction SilentlyContinue
    }
  }

  return [pscustomobject]@{
    shell = $Name
    exe = $exePath
    exeMb = Get-SizeMb $exePath
    rounds = $samples
    medianExternalMs = Get-Median ($samples | ForEach-Object { $_.externalMs })
    medianFirstFrameMs = Get-Median ($samples | ForEach-Object { $_.firstFrameMs })
    medianRssTreeMb = Get-Median ($samples | ForEach-Object { $_.rssTreeMb })
    medianIdleCpuPct = Get-Median ($samples | ForEach-Object { $_.idleCpuPct })
  }
}

# Rune 没有本地 target 产物时，从最新便携 zip 解到固定目录复用。
$resolvedRuneExe = Resolve-RepoPath $RuneExe
if ([string]::IsNullOrWhiteSpace($resolvedRuneExe) -or -not (Test-Path -LiteralPath $resolvedRuneExe)) {
  $candidate = Join-Path $root 'apps/desktop-rune/target/release/qraft-rune.exe'
  if (Test-Path -LiteralPath $candidate) {
    $resolvedRuneExe = $candidate
  } else {
    $zip = Get-NewestFile 'dist/Qraft-*-Rune-Portable.zip'
    if ($zip) {
      $extractDir = Join-Path $root 'dist/three-shell-perf/rune'
      if (-not (Test-Path -LiteralPath $extractDir)) {
        New-Item -ItemType Directory -Force -Path $extractDir | Out-Null
      }
      Expand-Archive -LiteralPath $zip -DestinationPath $extractDir -Force
      $resolvedRuneExe = (Get-ChildItem -Path $extractDir -Filter 'qraft-rune.exe' -Recurse -File |
        Select-Object -First 1).FullName
    }
  }
}

$temp = [System.IO.Path]::GetTempPath()
$loadBefore = Get-SystemLoadPct
$results = @()

if ($Shell -eq 'all' -or $Shell -eq 'tauri') {
  $results += Invoke-ShellRounds `
    -Name 'tauri' `
    -Exe $TauriExe `
    -ProcessName 'qraft' `
    -Environment @{ QRAFT_APP_IDENTIFIER = 'cn.wait.qraft.perf' } `
    -TraceFile '' `
    -FirstFramePattern ''
}

if ($Shell -eq 'all' -or $Shell -eq 'gpui') {
  $results += Invoke-ShellRounds `
    -Name 'gpui' `
    -Exe $GpuiExe `
    -ProcessName 'qraft-gpui' `
    -Environment @{
      QRAFT_GPUI_PREFS = (Join-Path $temp 'qraft-gpui-perf-prefs.json')
      QRAFT_GPUI_STARTUP_TRACE = '1'
      QRAFT_GPUI_STARTUP_TRACE_FILE = (Join-Path $temp 'qraft-gpui-perf-trace.txt')
    } `
    -TraceFile (Join-Path $temp 'qraft-gpui-perf-trace.txt') `
    -TraceEnvKey 'QRAFT_GPUI_STARTUP_TRACE_FILE' `
    -FirstFramePattern 'first-frame:\s*(\d+)\s*ms'
}

if ($Shell -eq 'all' -or $Shell -eq 'rune') {
  if (-not $resolvedRuneExe -or -not (Test-Path -LiteralPath $resolvedRuneExe)) {
    Write-Warning 'Rune executable not found; skip rune.'
  } else {
    $runeData = Join-Path $temp 'qraft-rune-perf-data'
    $runeTrace = Join-Path $temp 'qraft-rune-perf-start.log'
    New-Item -ItemType Directory -Force -Path $runeData | Out-Null
    $results += Invoke-ShellRounds `
      -Name 'rune' `
      -Exe $resolvedRuneExe `
      -ProcessName 'qraft-rune' `
      -Environment @{
        QRAFT_RUNE_DATA_DIR = $runeData
        QRAFT_RUNE_TIMING = '1'
        QRAFT_RUNE_TIMING_FILE = $runeTrace
      } `
      -TraceFile $runeTrace `
      -TraceEnvKey 'QRAFT_RUNE_TIMING_FILE' `
      -FirstFramePattern 'first (?:frame presented|view) at\s*([0-9.]+)\s*ms'
  }
}

$artifacts = [pscustomobject]@{
  tauriInstallerMb = Get-SizeMb (Get-NewestFile 'apps/desktop-tauri/src-tauri/target/release/bundle/nsis/*.exe')
  gpuiInstallerMb = Get-SizeMb (Get-NewestFile 'dist/gpui-installer-r*/*.exe')
  gpuiZipMb = Get-SizeMb (Get-NewestFile 'dist/gpui-portable-*.zip')
  runeInstallerMb = Get-SizeMb (Get-NewestFile 'dist/*Rune*Setup*.exe')
  runeZipMb = Get-SizeMb (Get-NewestFile 'dist/Qraft-*-Rune-Portable.zip')
}

$loadAfter = Get-SystemLoadPct

$summary = [pscustomobject]@{
  protocol = 'process->MainWindowHandle; tree WorkingSet after 8s; tree CPU over idle window'
  measuredAt = (Get-Date).ToString('yyyy-MM-dd HH:mm:ss')
  machine = "$env:COMPUTERNAME / $((Get-CimInstance Win32_Processor | Select-Object -First 1).Name) / $([math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB, 1))GB"
  rounds = $Rounds
  idleSeconds = $IdleSeconds
  systemLoadBeforePct = $loadBefore
  systemLoadAfterPct = $loadAfter
  shells = $results
  artifacts = $artifacts
}

$outPath = Resolve-RepoPath $JsonOut
$parent = Split-Path -Parent $outPath
if ($parent -and -not (Test-Path -LiteralPath $parent)) {
  New-Item -ItemType Directory -Force -Path $parent | Out-Null
}
$summary | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $outPath -Encoding utf8
Write-Output ("JSON {0}" -f $outPath)

Write-Output ''
Write-Output '| shell | externalMs | firstFrameMs | rssTreeMb | idleCpuPct | exeMb |'
Write-Output '| --- | ---: | ---: | ---: | ---: | ---: |'
foreach ($item in $results) {
  Write-Output ("| {0} | {1} | {2} | {3} | {4} | {5} |" -f `
    $item.shell, $item.medianExternalMs,
    $(if ($null -eq $item.medianFirstFrameMs) { 'n/a' } else { $item.medianFirstFrameMs }),
    $item.medianRssTreeMb, $item.medianIdleCpuPct, $item.exeMb)
}
Write-Output ''
Write-Output ("artifacts: tauri installer={0}MB · gpui installer={1}MB zip={2}MB · rune installer={3}MB zip={4}MB" -f `
  $artifacts.tauriInstallerMb, $artifacts.gpuiInstallerMb, $artifacts.gpuiZipMb,
  $artifacts.runeInstallerMb, $artifacts.runeZipMb)
Write-Output ("system load (LoadPercentage): before={0}% after={1}% (threshold {2}%)" -f `
  $(if ($null -eq $loadBefore) { 'n/a' } else { $loadBefore }),
  $(if ($null -eq $loadAfter) { 'n/a' } else { $loadAfter }), $MaxSystemLoadPct)
if ($MaxSystemLoadPct -gt 0 -and (
    ($null -ne $loadBefore -and $loadBefore -gt $MaxSystemLoadPct) -or
    ($null -ne $loadAfter -and $loadAfter -gt $MaxSystemLoadPct))) {
  Write-Warning "系统负载超过空载阈值 $MaxSystemLoadPct%：读数仅作参考，不作为空载基线"
  exit 2
}
