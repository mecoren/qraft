param(
  [string]$Out = "prd/gpui-migration/evidence/m0-window-light.png",
  [string]$ProcessName = "qraft-gpui"
)

# GPUI 的 Mica/DirectComposition 窗口在部分机器上屏幕拷贝会拿到桌面背景；
# PrintWindow(PW_RENDERFULLCONTENT=2) 能直接抓客户区。失败时回退屏幕拷贝。
if ($PSVersionTable.PSEdition -eq 'Core') {
  Add-Type -AssemblyName System.Drawing.Common
} else {
  Add-Type -AssemblyName System.Drawing
}
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class QraftCapture {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hWnd, IntPtr hdc, uint flags);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);
}
"@

# 先声明 DPI 感知，否则 GetWindowRect/PrintWindow 在 175% 缩放下只拿到
# 虚拟化后的局部区域，截图会被裁切。
[QraftCapture]::SetProcessDPIAware() | Out-Null

$proc = Get-Process -Name $ProcessName -ErrorAction Stop | Select-Object -First 1
$hwnd = $proc.MainWindowHandle
if ($hwnd -eq [IntPtr]::Zero) { throw "process $ProcessName has no main window" }

[QraftCapture]::ShowWindow($hwnd, 9) | Out-Null   # SW_RESTORE
[QraftCapture]::SetForegroundWindow($hwnd) | Out-Null
Start-Sleep -Milliseconds 350

$rect = New-Object QraftCapture+RECT
[QraftCapture]::GetWindowRect($hwnd, [ref]$rect) | Out-Null
$width = [int]($rect.Right - $rect.Left)
$height = [int]($rect.Bottom - $rect.Top)
if ($width -le 0 -or $height -le 0) { throw "invalid window rect ${width}x${height}" }

if (-not [System.IO.Path]::IsPathRooted($Out)) {
  $Out = Join-Path (Split-Path -Parent $PSScriptRoot) $Out
}
$dir = Split-Path -Parent $Out
if ($dir -and -not (Test-Path -LiteralPath $dir)) {
  New-Item -ItemType Directory -Path $dir -Force | Out-Null
}

$bmp = [System.Drawing.Bitmap]::new($width, $height)
$graphics = [System.Drawing.Graphics]::FromImage($bmp)
$hdc = $graphics.GetHdc()
$printed = [QraftCapture]::PrintWindow($hwnd, $hdc, 2)
$graphics.ReleaseHdc($hdc)
if (-not $printed) {
  $graphics.CopyFromScreen($rect.Left, $rect.Top, 0, 0, $bmp.Size)
}
$bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
$graphics.Dispose()
$bmp.Dispose()

Write-Output "captured ${width}x${height} (print=$printed) -> $Out"
