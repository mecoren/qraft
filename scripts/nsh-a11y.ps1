param(
  [string]$Exe = "dist/nsh/Qraft/Qraft.exe",
  [int]$TimeoutSeconds = 20,
  [string]$JsonOut = ""
)

# NSH UIA 树自动走查（非 NVDA）：
# 通过 Windows UIAutomationClient 读取 NSH Windows runtime 暴露的真实 UIA 树，
# 验证启动页标题栏菜单/侧栏/主区域可读名称与交互控件命名；隔离 QRAFT_NSH_* 数据路径，
# 不触碰用户数据。注意：UIA 树通过不等于 NVDA 朗读或中文 IME 真机通过，外部 gate 仍单列。
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
if (-not [System.IO.Path]::IsPathRooted($Exe)) {
  $Exe = Join-Path $root $Exe
}
if (-not (Test-Path -LiteralPath $Exe)) {
  throw "missing executable: $Exe (run the NSH release package first)"
}

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes

$dir = Join-Path $env:TEMP ("qraft-nsh-a11y-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $dir | Out-Null
foreach ($name in "prefs.json", "config.json", "workspace.json") {
  Set-Content -LiteralPath (Join-Path $dir $name) -Value "{}" -Encoding utf8
}

$processName = [System.IO.Path]::GetFileNameWithoutExtension($Exe)
Get-Process -Name $processName -ErrorAction SilentlyContinue | Stop-Process -Force
$wait = (Get-Date).AddSeconds(5)
while ((Get-Process -Name $processName -ErrorAction SilentlyContinue) -and (Get-Date) -lt $wait) {
  Start-Sleep -Milliseconds 50
}
Start-Sleep -Milliseconds 300

$env:QRAFT_NSH_PREFS = Join-Path $dir "prefs.json"
$env:QRAFT_NSH_CONFIG = Join-Path $dir "config.json"
$env:QRAFT_NSH_WORKSPACE = Join-Path $dir "workspace.json"
$env:QRAFT_APP_IDENTIFIER = "cn.wait.qraft.a11y"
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
  $treeDeadline = (Get-Date).AddSeconds(15)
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
  if ($null -eq $window) { throw "UIA window not found for process" }
  if ($nodes.Count -lt 10) { throw "UIA tree has too few nodes: $($nodes.Count)" }

  $names = @()
  $interactive = 0
  $unnamedInteractive = @()
  $interactiveTypes = @(
    "ControlType.Button",
    "ControlType.Edit",
    "ControlType.TabItem",
    "ControlType.CheckBox",
    "ControlType.ComboBox",
    "ControlType.Slider",
    "ControlType.MenuItem"
  )
  foreach ($node in $nodes) {
    $current = $node.Current
    $name = $current.Name
    if ($name) { $names += $name }
    $type = $current.ControlType.ProgrammaticName
    if ($interactiveTypes -contains $type) {
      $interactive += 1
      if ([string]::IsNullOrWhiteSpace($name)) {
        $unnamedInteractive += "${type}:$($current.AutomationId)"
      }
    }
  }

  $hasMenu = $names -contains "应用菜单"
  $hasNav = $names -contains "主导航"
  $hasTools = $names -contains "所有工具"
  $hasEditor = $names -contains "文本编辑器"
  $hasSettings = $names -contains "设置"
  $hasAbout = $names -contains "关于"

  if (-not $hasMenu) { $failures += "missing titlebar menubar label 应用菜单" }
  if (-not $hasNav) { $failures += "missing sidebar navigation label 主导航" }
  if (-not $hasTools) { $failures += "missing sidebar row 所有工具" }
  if (-not $hasEditor) { $failures += "missing sidebar row 文本编辑器" }
  if (-not $hasSettings) { $failures += "missing 设置 control" }
  if (-not $hasAbout) { $failures += "missing 关于 control" }
  if ($unnamedInteractive.Count -gt 0) {
    $failures += "unnamed interactive controls: $($unnamedInteractive.Count)"
  }

  $stats = [ordered]@{
    exe = $Exe
    hwnd = $process.MainWindowHandle
    nodeCount = $nodes.Count
    interactiveCount = $interactive
    unnamedInteractive = $unnamedInteractive.Count
    menubarLabel = $hasMenu
    navLabel = $hasNav
    sidebarRows = $hasTools -and $hasEditor
    settingsAbout = $hasSettings -and $hasAbout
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
  Remove-Item Env:QRAFT_NSH_PREFS, Env:QRAFT_NSH_CONFIG, Env:QRAFT_NSH_WORKSPACE, Env:QRAFT_APP_IDENTIFIER -ErrorAction SilentlyContinue
  Remove-Item -LiteralPath $dir -Recurse -Force -ErrorAction SilentlyContinue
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
