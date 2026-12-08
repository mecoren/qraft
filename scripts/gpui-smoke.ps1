param(
  [string]$Exe = "src-tauri/target/release/qraft-gpui.exe",
  [int]$TimeoutSeconds = 12
)

# 43 工具 release 冒烟：逐个以 QRAFT_GPUI_TOOL=<id> 启动，等待主窗口句柄后退出。
# 单实例互斥：每个工具启动前先结束上一轮进程；prefs 指向临时文件，避免污染用户偏好。
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
if (-not [System.IO.Path]::IsPathRooted($Exe)) {
  $Exe = Join-Path $root $Exe
}
if (-not (Test-Path -LiteralPath $Exe)) {
  throw "missing executable: $Exe"
}

$catalog = Join-Path $root "src-tauri/qraft-gpui/src/catalog/generated.rs"
$cut = @("pdf_editor", "office_editor", "markdown_editor", "extensions", "settings")
$ids = Select-String -Path $catalog -Pattern 'id: "([a-z0-9_]+)"' |
  ForEach-Object { $_.Matches[0].Groups[1].Value } |
  Where-Object { $cut -notcontains $_ } |
  Select-Object -Unique

$prefs = Join-Path $env:TEMP "qraft-gpui-smoke-prefs.json"
$fail = 0
$total = 0

foreach ($id in $ids) {
  $total += 1
  Get-Process -Name qraft-gpui -ErrorAction SilentlyContinue | Stop-Process -Force
  # 等旧进程完全退出再启动下一个：单实例 mutex 释放有延迟，固定 sleep 会让
  # 下一个工具误判「已在运行」而立即退出（表现为随机 FAIL）。
  $wait = (Get-Date).AddSeconds(5)
  while ((Get-Process -Name qraft-gpui -ErrorAction SilentlyContinue) -and (Get-Date) -lt $wait) {
    Start-Sleep -Milliseconds 50
  }
  $env:QRAFT_GPUI_TOOL = $id
  $env:QRAFT_GPUI_PREFS = $prefs
  $process = Start-Process -FilePath $Exe -PassThru
  $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
  $ok = $false
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 200
    $process.Refresh()
    if ($process.HasExited) { break }
    if ($process.MainWindowHandle -ne 0) { $ok = $true; break }
  }
  if ($ok) {
    Write-Output ("PASS {0}" -f $id)
  } else {
    $fail += 1
    Write-Output ("FAIL {0} (exited={1})" -f $id, $process.HasExited)
  }
  if (-not $process.HasExited) { Stop-Process -Id $process.Id -Force }
  Remove-Item Env:QRAFT_GPUI_TOOL -ErrorAction SilentlyContinue
  Remove-Item Env:QRAFT_GPUI_PREFS -ErrorAction SilentlyContinue
}

Write-Output ("TOTAL {0} FAIL {1}" -f $total, $fail)
if ($fail -ne 0) { exit 1 }
