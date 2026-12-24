param(
  [string]$Exe = "apps/desktop-gpui/target/release/qraft-gpui.exe",
  [int]$TimeoutSeconds = 20,
  [string]$JsonOut = ""
)

# GPUI UIA 树自动走查（非 NVDA）：
# 通过 Windows UIAutomationClient 挂接 AccessKit Windows adapter，验证启动页
# 侧栏/标题栏/主区域存在可读名称与角色；隔离 identifier/prefs，不触碰用户数据。
# 注意：UIA 树通过不等于 NVDA 朗读或中文 IME 真机通过，清单仍单列外部 gate。
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
if (-not [System.IO.Path]::IsPathRooted($Exe)) {
  $Exe = Join-Path $root $Exe
}
if (-not (Test-Path -LiteralPath $Exe)) {
  throw "missing executable: $Exe"
}

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$dir = Join-Path $env:TEMP ("qraft-gpui-a11y-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$prefs = Join-Path $dir "prefs.json"
$prefsJson = @'
{
  "version": 1,
  "language": "zh-CN",
  "palette": "daylight",
  "themeMode": "light",
  "favorites": ["base64_codec"],
  "recents": ["base64_codec", "json_formatter"],
  "updatedAt": 1999999999999,
  "source": "gpui"
}
'@
[System.IO.File]::WriteAllText($prefs, $prefsJson, (New-Object System.Text.UTF8Encoding($false)))

Get-Process -Name qraft-gpui -ErrorAction SilentlyContinue | Stop-Process -Force
$wait = (Get-Date).AddSeconds(5)
while ((Get-Process -Name qraft-gpui -ErrorAction SilentlyContinue) -and (Get-Date) -lt $wait) {
  Start-Sleep -Milliseconds 50
}
Start-Sleep -Milliseconds 300

$env:QRAFT_APP_IDENTIFIER = "cn.wait.qraft.a11y"
$env:QRAFT_GPUI_PREFS = $prefs
$env:QRAFT_GPUI_WINDOW_SIZE = "1200x800"
$process = Start-Process -FilePath $Exe -PassThru

$failures = @()
$stats = [ordered]@{}
try {
  $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
  while ((Get-Date) -lt $deadline) {
    Start-Sleep -Milliseconds 50
    $process.Refresh()
    if ($process.HasExited) { throw "process exited early: $($process.ExitCode)" }
    if ($process.MainWindowHandle -ne 0) { break }
  }
  if ($process.MainWindowHandle -eq 0) { throw "main window not found" }

  $rootElement = [System.Windows.Automation.AutomationElement]::RootElement
  $condition = New-Object System.Windows.Automation.PropertyCondition(
    [System.Windows.Automation.AutomationElement]::ProcessIdProperty,
    $process.Id
  )
  $window = $null
  $nodes = @()
  $treeDeadline = (Get-Date).AddSeconds(20)
  while ((Get-Date) -lt $treeDeadline) {
    Start-Sleep -Milliseconds 300
    $candidates = @($rootElement.FindAll(
      [System.Windows.Automation.TreeScope]::Children,
      $condition
    ))
    foreach ($candidate in $candidates) {
      if ($candidate.Current.ControlType.ProgrammaticName -ne "ControlType.Window") { continue }
      $found = @($candidate.FindAll(
        [System.Windows.Automation.TreeScope]::Descendants,
        [System.Windows.Automation.Condition]::TrueCondition
      ))
      if ($found.Count -ge 10) {
        $window = $candidate
        $nodes = $found
        break
      }
    }
    if ($nodes.Count -ge 10) { break }
  }
  if ($null -eq $window) { throw "UIA tree has too few nodes: 0" }
  if ($nodes.Count -lt 10) { throw "UIA tree has too few nodes: $($nodes.Count)" }

  $names = @()
  $interactive = 0
  $unnamedInteractive = @()
  foreach ($node in $nodes) {
    $current = $node.Current
    $name = $current.Name
    if ($name) { $names += $name }
    $type = $current.ControlType.ProgrammaticName
    if (@("ControlType.Button", "ControlType.Edit", "ControlType.TabItem") -contains $type) {
      $interactive += 1
      if ([string]::IsNullOrWhiteSpace($name)) {
        $unnamedInteractive += $type
      }
    }
  }

  $hasNav = $names -contains "工具导航"
  $hasTools = $names -contains "所有工具"
  $hasEditor = $names -contains "文本编辑器"
  $hasSettings = $names -contains "设置"
  $hasAbout = $names -contains "关于"
  $hasMinimize = $names -contains "最小化"
  $hasMaximize = $names -contains "最大化"
  # 欢迎页最近 / 收藏 / 所有工具会重复出现同一工具卡；修复重复 a11y 节点 ID 后
  # 三处卡片都应保留在真实 UIA 树中（Base64 还有侧栏收藏行，共 4 个节点；
  # JSON 出现在最近 + 所有工具，共 2 个节点）。
  $base64Cards = @($nodes | Where-Object { $_.Current.Name -eq "Base64 转换器" }).Count
  $jsonCards = @($nodes | Where-Object { $_.Current.Name -eq "JSON 格式化器" }).Count

  if (-not $hasNav) { $failures += "missing sidebar navigation label 工具导航" }
  if (-not $hasTools) { $failures += "missing sidebar row 所有工具" }
  if (-not $hasEditor) { $failures += "missing sidebar row 文本编辑器" }
  if (-not $hasSettings) { $failures += "missing 设置 control" }
  if (-not $hasAbout) { $failures += "missing 关于 control" }
  if (-not $hasMinimize) { $failures += "missing 最小化 titlebar control" }
  if (-not $hasMaximize) { $failures += "missing 最大化 titlebar control" }
  if ($base64Cards -lt 3) { $failures += "expected 3 Base64 tool-card nodes (recent/favorite/all), got $base64Cards" }
  if ($jsonCards -lt 2) { $failures += "expected 2 JSON tool-card nodes (recent/all), got $jsonCards" }

  $stats = [ordered]@{
    exe = $Exe
    hwnd = $process.MainWindowHandle
    nodeCount = $nodes.Count
    interactiveCount = $interactive
    unnamedInteractive = $unnamedInteractive.Count
    navLabel = $hasNav
    titlebarLabels = $hasMinimize -and $hasMaximize
    base64Cards = $base64Cards
    jsonCards = $jsonCards
    nodes = @(
      $nodes | ForEach-Object {
        $c = $_.Current
        [ordered]@{
          type = $c.ControlType.ProgrammaticName
          name = $c.Name
          automationId = $c.AutomationId
          enabled = $c.IsEnabled
          focusable = $c.IsKeyboardFocusable
        }
      }
    )
  }
} catch {
  $failures += $_.Exception.Message
} finally {
  if (-not $process.HasExited) { Stop-Process -Id $process.Id -Force }
  Remove-Item Env:QRAFT_APP_IDENTIFIER, Env:QRAFT_GPUI_PREFS, Env:QRAFT_GPUI_WINDOW_SIZE -ErrorAction SilentlyContinue
}

$result = [ordered]@{
  protocol = "UIA-tree-only (not NVDA/IME)"
  measuredAt = (Get-Date).ToUniversalTime().ToString("o")
  passed = ($failures.Count -eq 0)
  failures = $failures
  stats = $stats
}
if ($JsonOut) {
  $outPath = if ([System.IO.Path]::IsPathRooted($JsonOut)) { $JsonOut } else { Join-Path $root $JsonOut }
  $parent = Split-Path -Parent $outPath
  if ($parent -and -not (Test-Path -LiteralPath $parent)) {
    New-Item -ItemType Directory -Force -Path $parent | Out-Null
  }
  $result | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $outPath -Encoding utf8
}

Write-Output ("nodes={0} interactive={1} unnamedInteractive={2} passed={3}" -f `
  $stats.nodeCount, $stats.interactiveCount, $stats.unnamedInteractive, $result.passed)
if ($failures.Count -gt 0) {
  foreach ($failure in $failures) { Write-Error $failure }
  exit 1
}
