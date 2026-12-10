//! 窗口背景与平台能力探测。
//!
//! Windows 的 Mica 依赖 `DWMWA_SYSTEMBACKDROP_TYPE`（Windows 11 22H2 / build 22621
//! 起）。在 build 22000 上请求 Mica 会留下未填充的透明表面，因此与 Argus 同口径
//! 先探测系统版本，不满足时回退不透明背景。

use gpui::WindowBackgroundAppearance;

/// 让 Mica 背景跟随应用调色板（而不是系统明暗）。
///
/// GPUI 的 Windows 层只按系统外观设置 DWM 暗色；显式选 Obsidian/DeepSea 等
/// 暗色调色板时，半透明结构层下面仍是亮的 Mica。这里按解析后的调色板同步
/// `DWMWA_USE_IMMERSIVE_DARK_MODE`（与 Argus 同口径）。
#[cfg(windows)]
pub fn apply_window_dark_mode(window: &gpui::Window, dark: bool) {
    use raw_window_handle::RawWindowHandle;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
    use windows::core::BOOL;

    let Ok(handle) = raw_window_handle::HasWindowHandle::window_handle(window) else {
        return;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(win32.hwnd.get() as *mut core::ffi::c_void);
    let value = BOOL::from(dark);
    // SAFETY: hwnd 属于当前 GPUI 窗口；DWM 只读取一个 BOOL。
    let _ = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&raw const value).cast(),
            u32::try_from(std::mem::size_of::<BOOL>()).unwrap_or(4),
        )
    };
}

#[cfg(not(windows))]
pub fn apply_window_dark_mode(_window: &gpui::Window, _dark: bool) {}

/// 主窗与 popout 统一的窗口背景。
///
/// `--opaque-window`（`windows_opaque_window_requested`）下强制不透明，供无合成
/// 环境与测试使用；其余平台保持既有行为，由 GPUI 平台层自行降级。
pub fn window_background() -> WindowBackgroundAppearance {
    if gpui::windows_opaque_window_requested() {
        return WindowBackgroundAppearance::Opaque;
    }
    if cfg!(windows) && !supports_system_backdrop(os_build()) {
        return WindowBackgroundAppearance::Opaque;
    }
    WindowBackgroundAppearance::MicaBackdrop
}

/// Mica 是否需要 Windows 11 22H2 及以上（build 22621）。
///
/// 纯函数，便于在任意平台单测阈值；`None` 表示无法取得版本号，按不支持处理。
fn supports_system_backdrop(build: Option<u32>) -> bool {
    build.is_some_and(|build| build >= 22621)
}

#[cfg(windows)]
fn os_build() -> Option<u32> {
    use windows::Win32::Foundation::NTSTATUS;
    use windows::Win32::System::SystemInformation::OSVERSIONINFOW;

    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn RtlGetVersion(info: *mut OSVERSIONINFOW) -> NTSTATUS;
    }

    let size = u32::try_from(std::mem::size_of::<OSVERSIONINFOW>()).unwrap_or(0);
    let mut info = OSVERSIONINFOW {
        dwOSVersionInfoSize: size,
        ..Default::default()
    };
    // SAFETY: `info` 是正确大小、可写的 OSVERSIONINFOW；RtlGetVersion 只写该结构。
    let status = unsafe { RtlGetVersion(&raw mut info) };
    status.is_ok().then_some(info.dwBuildNumber)
}

#[cfg(not(windows))]
fn os_build() -> Option<u32> {
    None
}

#[cfg(test)]
mod tests {
    use super::supports_system_backdrop;

    #[test]
    fn mica_requires_windows_11_22h2() {
        assert!(!supports_system_backdrop(None));
        assert!(!supports_system_backdrop(Some(19045)));
        assert!(!supports_system_backdrop(Some(22000)));
        assert!(supports_system_backdrop(Some(22621)));
        assert!(supports_system_backdrop(Some(26100)));
    }
}
