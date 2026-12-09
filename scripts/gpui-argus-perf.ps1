param(
  [Parameter(Mandatory = $true)][string]$Exe,
  [Parameter(Mandatory = $true)][string]$ProcessName,
  [string]$Arguments = "",
  [int]$Rounds = 3,
  [int]$IdleSeconds = 10
)

# 通用 GPUI 程序性能口径（用于 Argus 同机对照）：
# external = 轮询 MainWindowHandle 到可见的墙钟时间；
# RSS = 可见后 8s 的 WorkingSet64；idleCpu = 随后 IdleSeconds 的单核百分比。
$ErrorActionPreference = "Stop"
if (-not (Test-Path -LiteralPath $Exe)) {
  throw "missing executable: $Exe"
}

$exeInfo = Get-Item -LiteralPath $Exe
Write-Output ("EXE {0} size={1}MB version={2}" -f $exeInfo.Name, [math]::Round($exeInfo.Length / 1MB, 1), $exeInfo.VersionInfo.FileVersion)

for ($round = 1; $round -le $Rounds; $round++) {
  Get-Process -Name $ProcessName -ErrorAction SilentlyContinue | Stop-Process -Force
  Start-Sleep -Milliseconds 400

  $watch = [System.Diagnostics.Stopwatch]::StartNew()
  $process = if ([string]::IsNullOrWhiteSpace($Arguments)) {
    Start-Process -FilePath $Exe -PassThru
  } else {
    Start-Process -FilePath $Exe -ArgumentList $Arguments -PassThru
  }
  $deadline = (Get-Date).AddSeconds(30)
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

  Write-Output ("ROUND {0} external={1}ms rss={2}MB idleCpu={3}%" -f $round, $external, $rss, $cpu)
  Stop-Process -Id $process.Id -Force
  Start-Sleep -Milliseconds 400
}
