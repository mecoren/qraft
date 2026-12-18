//! 系统字体枚举：读取 Windows 字体注册表（与 Tauri font-kit 枚举口径对齐的轻量实现）。
//!
//! 返回排重、排序后的字体族名列表；非 Windows 或读取失败返回空列表（UI 回退系统默认）。

use std::collections::BTreeSet;
use std::sync::OnceLock;

static CACHE: OnceLock<Vec<String>> = OnceLock::new();

/// 列出系统已安装字体族（显示名与 CSS `font-family` 同口径，通常是家族名）。
pub fn list_system_fonts() -> Vec<String> {
    CACHE.get_or_init(enumerate).clone()
}

#[cfg(target_os = "windows")]
fn enumerate() -> Vec<String> {
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, REG_SZ, RegCloseKey, RegEnumValueW,
        RegOpenKeyExW,
    };

    const FONTS_KEY: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts";
    let mut key: HKEY = std::ptr::null_mut();
    let wide: Vec<u16> = FONTS_KEY.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: 传入合法的空终止 UTF-16 路径与输出句柄指针；返回码决定后续是否使用句柄。
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            wide.as_ptr(),
            0,
            KEY_READ | KEY_WOW64_64KEY,
            &mut key,
        )
    };
    if status != 0 {
        return Vec::new();
    }

    let mut families = BTreeSet::new();
    for index in 0..4096_u32 {
        let mut name_buf = [0_u16; 512];
        let mut name_len = name_buf.len() as u32;
        let mut value_type: u32 = 0;
        let mut data_buf = [0_u8; 2048];
        let mut data_len = data_buf.len() as u32;
        // SAFETY: 缓冲区容量与长度参数一致；仅在返回 0 时解析名字与数据。
        let result = unsafe {
            RegEnumValueW(
                key,
                index,
                name_buf.as_mut_ptr(),
                &mut name_len,
                std::ptr::null_mut(),
                &mut value_type,
                data_buf.as_mut_ptr(),
                &mut data_len,
            )
        };
        if result != 0 {
            break;
        }
        if value_type != REG_SZ {
            continue;
        }
        let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
        let family = normalize_font_name(&name);
        if !family.is_empty() {
            families.insert(family);
        }
    }
    // SAFETY: key 由 RegOpenKeyExW 成功返回，关闭一次。
    unsafe {
        RegCloseKey(key);
    }
    families.into_iter().collect()
}

/// 去掉注册表值名中的 `(TrueType)` / `(OpenType)` 等后缀与 ` & Bold` 等字重组合里的次要名。
fn normalize_font_name(name: &str) -> String {
    let trimmed = name.trim();
    let base = trimmed
        .split_once(" (")
        .map_or(trimmed, |(head, _)| head)
        .trim();
    if base.is_empty() {
        return String::new();
    }
    // 组合字体名（如 "Arial & Arial Bold"）取第一个家族名。
    base.split(" & ").next().unwrap_or(base).trim().to_owned()
}

#[cfg(not(target_os = "windows"))]
fn enumerate() -> Vec<String> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_registry_value_names() {
        assert_eq!(normalize_font_name("Segoe UI (TrueType)"), "Segoe UI");
        assert_eq!(
            normalize_font_name("Arial & Arial Bold (TrueType)"),
            "Arial"
        );
        assert_eq!(normalize_font_name("  "), "");
    }

    #[test]
    fn enumerates_sorted_unique_families() {
        let fonts = list_system_fonts();
        let mut sorted = fonts.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(fonts, sorted);
    }
}
