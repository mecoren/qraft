//! 系统字体枚举（Windows 字体注册表；与 NSH `qraft-native::fonts` 同口径）。
//!
//! 仅读取已安装字体族名用于设置页下拉；非 Windows 或读取失败返回空列表，
//! 由调用方回退到内置常用字体。结果进程内缓存，避免每帧枚举注册表。

use std::collections::BTreeSet;
use std::sync::OnceLock;

static CACHE: OnceLock<Vec<String>> = OnceLock::new();

/// 列出系统已安装字体族（排重、排序）。
pub fn list_system_fonts() -> Vec<String> {
    CACHE.get_or_init(enumerate).clone()
}

/// 字体族名是否像等宽字体（用于代码字体筛选）。
pub fn is_monospace_family(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [
        "mono",
        "code",
        "consolas",
        "courier",
        "cascadia",
        "hack",
        "inconsolata",
        "menlo",
        "monaco",
        "source code",
        "fira",
        "jetbrains",
        "ubuntu mono",
        "anonymous",
        "terminus",
        "等宽",
        "fixedsys",
        "lucida console",
    ]
    .iter()
    .any(|needle| lower.contains(needle))
}

#[cfg(target_os = "windows")]
fn enumerate() -> Vec<String> {
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, REG_SZ, RegCloseKey, RegEnumValueW,
        RegOpenKeyExW,
    };
    use windows::core::PWSTR;

    const FONTS_KEY: &str = "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Fonts";
    let mut key = HKEY::default();
    let wide: Vec<u16> = FONTS_KEY.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: 路径为 NUL 结尾 UTF-16；成功返回的句柄在函数尾关闭。
    let status = unsafe {
        RegOpenKeyExW(
            HKEY_LOCAL_MACHINE,
            windows::core::PCWSTR(wide.as_ptr()),
            None,
            KEY_READ | KEY_WOW64_64KEY,
            &raw mut key,
        )
    };
    if status != ERROR_SUCCESS {
        return Vec::new();
    }

    let mut families = BTreeSet::new();
    for index in 0..4096_u32 {
        let mut name_buf = [0_u16; 512];
        let mut name_len = name_buf.len() as u32;
        let mut value_type = 0_u32;
        let mut data_buf = [0_u8; 2048];
        let mut data_len = data_buf.len() as u32;
        // SAFETY: 两个缓冲区容量与长度参数一致；仅读取名字与类型。
        let result = unsafe {
            RegEnumValueW(
                key,
                index,
                Some(PWSTR(name_buf.as_mut_ptr())),
                &raw mut name_len,
                None,
                Some(&raw mut value_type),
                Some(data_buf.as_mut_ptr()),
                Some(&raw mut data_len),
            )
        };
        if result != ERROR_SUCCESS {
            break;
        }
        if value_type != REG_SZ.0 {
            continue;
        }
        let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
        let family = normalize_font_name(&name);
        if !family.is_empty() {
            families.insert(family);
        }
    }
    // SAFETY: key 由 RegOpenKeyExW 成功打开且只关闭一次。
    unsafe {
        let _ = RegCloseKey(key);
    }
    families.into_iter().collect()
}

#[cfg(not(target_os = "windows"))]
fn enumerate() -> Vec<String> {
    Vec::new()
}

/// 去掉注册表值名里的 `(TrueType)` / `(OpenType)` 后缀与组合名里的次要家族。
fn normalize_font_name(name: &str) -> String {
    let trimmed = name.trim();
    let base = trimmed
        .split_once(" (")
        .map_or(trimmed, |(head, _)| head)
        .trim();
    if base.is_empty() {
        return String::new();
    }
    base.split(" & ").next().unwrap_or(base).trim().to_owned()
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
    fn detects_monospace_family_names() {
        assert!(is_monospace_family("Cascadia Code"));
        assert!(is_monospace_family("JetBrains Mono"));
        assert!(is_monospace_family("Consolas"));
        assert!(!is_monospace_family("Segoe UI"));
    }

    #[test]
    fn enumerates_sorted_unique_families() {
        let fonts = list_system_fonts();
        let mut sorted = fonts.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(fonts, sorted);
        #[cfg(target_os = "windows")]
        assert!(!fonts.is_empty(), "Windows 应能枚举到至少一个系统字体");
    }
}
