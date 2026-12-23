//! 窗口背景与平台能力探测。
//!
//! Windows 的 Mica 依赖 `DWMWA_SYSTEMBACKDROP_TYPE`（Windows 11 22H2 / build 22621
//! 起）。在 build 22000 上请求 Mica 会留下未填充的透明表面，因此与 Argus 同口径
//! 先探测系统版本，不满足时回退不透明背景。

use gpui::{Hsla, WindowBackgroundAppearance};

/// 系统高对比配色（Windows Contrast Themes / forced-colors）。
#[derive(Clone, Copy, Debug)]
pub struct SystemContrast {
    pub window: Hsla,
    pub text: Hsla,
    pub highlight: Hsla,
    pub highlight_text: Hsla,
    pub disabled: Hsla,
    pub button: Hsla,
    pub button_text: Hsla,
    pub link: Hsla,
}

fn rgb_hex(value: u32) -> Hsla {
    gpui::rgb(value).into()
}

/// 高对比预设：供测试 / 截图强制进入高对比外观，不修改整机主题。
pub fn contrast_preset(name: &str) -> Option<SystemContrast> {
    let (window, text, highlight, highlight_text, disabled, button, button_text, link) =
        match name.to_ascii_lowercase().as_str() {
            "black" | "night-sky" | "nightsky" => (
                0x0000_0000,
                0x00FF_FFFF,
                0x00D6_B4FD,
                0x002B_2B2B,
                0x00A6_A6A6,
                0x0000_0000,
                0x00FF_FFFF,
                0x0080_80FF,
            ),
            "aquatic" => (
                0x0020_2020,
                0x00FF_FFFF,
                0x008E_E3F0,
                0x0026_3B50,
                0x00A6_A6A6,
                0x0020_2020,
                0x00FF_FFFF,
                0x0075_E9FC,
            ),
            "desert" => (
                0x00FF_FAEF,
                0x003D_3D3D,
                0x0090_3909,
                0x00FF_F5E3,
                0x006D_6D6D,
                0x00FF_FAEF,
                0x003D_3D3D,
                0x001C_5E75,
            ),
            "dusk" => (
                0x002D_3236,
                0x00FF_FFFF,
                0x00A1_BFDE,
                0x0021_2D3B,
                0x00A6_A6A6,
                0x002D_3236,
                0x00FF_FFFF,
                0x0070_EBDE,
            ),
            _ => return None,
        };
    Some(SystemContrast {
        window: rgb_hex(window),
        text: rgb_hex(text),
        highlight: rgb_hex(highlight),
        highlight_text: rgb_hex(highlight_text),
        disabled: rgb_hex(disabled),
        button: rgb_hex(button),
        button_text: rgb_hex(button_text),
        link: rgb_hex(link),
    })
}

/// 读取当前系统高对比配色；未开启高对比时返回 `None`。
pub fn system_contrast() -> Option<SystemContrast> {
    if let Ok(name) = std::env::var("QRAFT_GPUI_HIGH_CONTRAST")
        && let Some(preset) = contrast_preset(&name)
    {
        return Some(preset);
    }
    #[cfg(windows)]
    {
        use windows_sys::Win32::Graphics::Gdi::GetSysColor;
        use windows_sys::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            SPI_GETHIGHCONTRAST, SystemParametersInfoW,
        };

        let mut contrast = HIGHCONTRASTW {
            cbSize: u32::try_from(std::mem::size_of::<HIGHCONTRASTW>()).unwrap_or(0),
            dwFlags: 0,
            lpszDefaultScheme: std::ptr::null_mut(),
        };
        // SAFETY: SPI_GETHIGHCONTRAST fills the HIGHCONTRASTW whose size `cbSize` reports.
        let read = unsafe {
            SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                contrast.cbSize,
                (&raw mut contrast).cast(),
                0,
            )
        } != 0;
        if read && contrast.dwFlags & HCF_HIGHCONTRASTON != 0 {
            let color = |index: i32| {
                // SAFETY: GetSysColor is a read-only query for a standard COLOR_* index.
                let packed = unsafe { GetSysColor(index) };
                let rgb =
                    (packed & 0xff) << 16 | ((packed >> 8) & 0xff) << 8 | ((packed >> 16) & 0xff);
                rgb_hex(rgb)
            };
            return Some(SystemContrast {
                window: color(5),
                text: color(8),
                highlight: color(13),
                highlight_text: color(14),
                disabled: color(17),
                button: color(15),
                button_text: color(18),
                link: color(26),
            });
        }
    }
    None
}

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

/// 当前窗口的输入法是否处于合成（未上屏）状态。
///
/// GPUI 的 action 分发早于元素级 `key_down`，拼音输入中的字母会命中全局
/// 快捷键。在 `App::intercept_keystrokes` 里调用本函数即可在合成期间阻止
/// action 分发，而上屏后的普通按键不受影响。
#[cfg(windows)]
pub fn is_ime_composing(window: &gpui::Window) -> bool {
    use raw_window_handle::RawWindowHandle;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Input::Ime::{
        GCS_COMPSTR, ImmGetCompositionStringW, ImmGetContext, ImmReleaseContext,
    };

    let Ok(handle) = raw_window_handle::HasWindowHandle::window_handle(window) else {
        return false;
    };
    let RawWindowHandle::Win32(win32) = handle.as_raw() else {
        return false;
    };
    let hwnd = HWND(win32.hwnd.get() as *mut core::ffi::c_void);

    // SAFETY: hwnd 属于当前 GPUI 窗口；IMM 只读取该窗口的输入上下文，
    // 查完长度立即释放，不保留 HIMC。
    let context = unsafe { ImmGetContext(hwnd) };
    if context.0.is_null() {
        return false;
    }
    let length = unsafe { ImmGetCompositionStringW(context, GCS_COMPSTR, None, 0) };
    let _ = unsafe { ImmReleaseContext(hwnd, context) };
    composition_length_is_active(length)
}

#[cfg(not(windows))]
pub fn is_ime_composing(_window: &gpui::Window) -> bool {
    false
}

/// 合成字符串长度（UTF-16 字节数）> 0 表示正在合成；抽成纯函数便于单测。
#[cfg_attr(not(any(windows, test)), allow(dead_code))] // 非 Windows 不做 IMM 探测
const fn composition_length_is_active(length: i32) -> bool {
    length > 0
}

/// 枚举系统已安装字体族（DirectWrite，按名称去重后排序）。
///
/// 与 Tauri `list_system_fonts` 同源实现；约 100ms 量级，必须在
/// `background_executor` 线程调用，不得阻塞 UI。
#[cfg(windows)]
#[cfg_attr(test, allow(dead_code))] // 生产路径在 `ensure_fonts_loaded`；测试用同步 gpui 字体表
pub fn installed_font_families() -> Vec<String> {
    use std::collections::HashSet;

    use windows::Win32::Graphics::DirectWrite::{
        DWRITE_FACTORY_TYPE_SHARED, DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection,
    };

    let Ok(factory) =
        (unsafe { DWriteCreateFactory::<IDWriteFactory>(DWRITE_FACTORY_TYPE_SHARED) })
    else {
        return Vec::new();
    };
    let mut collection: Option<IDWriteFontCollection> = None;
    // SAFETY: factory 是本进程共享工厂；collection 写入成功时由 DirectWrite 持有。
    if unsafe { factory.GetSystemFontCollection(&raw mut collection, false) }.is_err() {
        return Vec::new();
    }
    let Some(collection) = collection else {
        return Vec::new();
    };

    let count = unsafe { collection.GetFontFamilyCount() };
    let mut families = Vec::with_capacity(usize::try_from(count).unwrap_or(0));
    let mut seen = HashSet::new();
    for index in 0..count {
        let Ok(family) = (unsafe { collection.GetFontFamily(index) }) else {
            continue;
        };
        let Ok(names) = (unsafe { family.GetFamilyNames() }) else {
            continue;
        };
        let name = read_first_family_name(&names);
        if !name.is_empty() && seen.insert(name.to_lowercase()) {
            families.push(name);
        }
    }
    families.sort_by_key(|name| name.to_lowercase());
    families
}

#[cfg(not(windows))]
#[allow(dead_code)] // 非 Windows 生产路径改用 gpui 字体表
pub fn installed_font_families() -> Vec<String> {
    Vec::new()
}

/// 读取 `IDWriteLocalizedStrings` 的首条名称（DirectWrite 的 en-us/系统默认）。
#[cfg(windows)]
#[cfg_attr(test, allow(dead_code))] // 仅供 installed_font_families
fn read_first_family_name(
    names: &windows::Win32::Graphics::DirectWrite::IDWriteLocalizedStrings,
) -> String {
    let count = unsafe { names.GetCount() };
    if count == 0 {
        return String::new();
    }
    let length = unsafe { names.GetStringLength(0).unwrap_or(0) };
    if length == 0 {
        return String::new();
    }
    let mut buffer = vec![0u16; usize::try_from(length + 1).unwrap_or(0)];
    let _ = unsafe { names.GetString(0, &mut buffer) };
    String::from_utf16_lossy(&buffer[..usize::try_from(length).unwrap_or(0)])
}

/// Windows 是否通过 `--opaque-window` / 环境变量要求不透明窗（Mica 不可用的回退）。
#[cfg(windows)]
fn windows_opaque_window_requested() -> bool {
    std::env::args_os()
        .skip(1)
        .any(|arg| arg == "--opaque-window")
        || [
            "ARGUS_GPUI_OPAQUE_WINDOW",
            "GPUI_DISABLE_DIRECT_COMPOSITION",
        ]
        .iter()
        .any(|key| std::env::var(key).is_ok_and(|value| value == "1" || value == "true"))
}

/// 主窗与 popout 统一的窗口背景。
///
/// Windows 在 `--opaque-window`（`windows_opaque_window_requested`）或系统不支持
/// Mica 时回退不透明；macOS/Linux 没有 Mica，统一用不透明背景，避免把
/// `MicaBackdrop` 传给不支持的平台层。
pub fn window_background() -> WindowBackgroundAppearance {
    #[cfg(windows)]
    {
        if windows_opaque_window_requested() {
            return WindowBackgroundAppearance::Opaque;
        }
        if !supports_system_backdrop(os_build()) {
            return WindowBackgroundAppearance::Opaque;
        }
        WindowBackgroundAppearance::MicaBackdrop
    }
    #[cfg(not(windows))]
    {
        WindowBackgroundAppearance::Opaque
    }
}

/// Mica 是否需要 Windows 11 22H2 及以上（build 22621）。
///
/// 纯函数，便于在任意平台单测阈值；`None` 表示无法取得版本号，按不支持处理。
#[cfg_attr(not(any(windows, test)), allow(dead_code))] // 非 Windows 生产路径不查 Mica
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
#[allow(dead_code)] // 非 Windows 没有 Mica，保留同签名便于平台分支阅读
fn os_build() -> Option<u32> {
    None
}

#[cfg(test)]
mod tests {
    use super::{composition_length_is_active, supports_system_backdrop};

    #[test]
    fn mica_requires_windows_11_22h2() {
        assert!(!supports_system_backdrop(None));
        assert!(!supports_system_backdrop(Some(19045)));
        assert!(!supports_system_backdrop(Some(22000)));
        assert!(supports_system_backdrop(Some(22621)));
        assert!(supports_system_backdrop(Some(26100)));
    }

    #[test]
    fn ime_composition_length_maps_to_active() {
        assert!(!composition_length_is_active(0));
        assert!(!composition_length_is_active(-1));
        assert!(composition_length_is_active(2));
    }

    #[test]
    fn contrast_presets_cover_system_palette() {
        let night = super::contrast_preset("night-sky").expect("night sky preset");
        assert_eq!(night.window, gpui::rgb(0x0000_0000).into());
        assert_eq!(night.text, gpui::rgb(0x00FF_FFFF).into());
        assert_eq!(night.highlight, gpui::rgb(0x00D6_B4FD).into());
        assert!(super::contrast_preset("unknown").is_none());
    }
}
