//! NSH 便携版文件关联（HKCU，仅用户级，可撤销）。
//!
//! Tauri 安装版由 NSIS 写注册表；NSH 便携版在「设置 → 常规」与安装器中
//! 提供显式注册 / 撤销入口。只写 `HKCU\Software\Classes` 下本应用自己的
//! `ProgID`、`Applications\qraft-nsh.exe` 与各扩展名的 `OpenWithProgids` 值，
//! 不抢占系统默认打开方式、不写 `HKLM`、不改用户已有默认程序。
#![allow(dead_code)]

/// 本应用在「打开方式」中的 `ProgID`。
const PROG_ID: &str = "Qraft.Nsh";
/// 可执行文件名（`Applications` 键名）：打包后为 `Qraft.exe`，开发构建为 `qraft-nsh.exe`。
fn app_exe() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|path| {
            path.file_name()
                .and_then(std::ffi::OsStr::to_str)
                .map(str::to_ascii_lowercase)
        })
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "qraft-nsh.exe".to_owned())
}
/// 与 `tauri.conf.json` `bundle.fileAssociations` 的扩展名保持一致（26 组 / 40 项）。
const EXTENSIONS: &[&str] = &[
    "txt", "json", "md", "markdown", "csv", "pdf", "docx", "docm", "doc", "xlsx", "xlsm", "xls",
    "pptx", "pptm", "ppt", "log", "xml", "yaml", "yml", "toml", "ini", "conf", "env", "js", "ts",
    "jsx", "tsx", "py", "rs", "go", "java", "c", "h", "cpp", "hpp", "sh", "bash", "sql", "vue",
    "svelte",
];

#[cfg(windows)]
mod imp {
    use std::path::Path;

    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
        RegCreateKeyExW, RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW,
        RegSetValueExW,
    };
    use windows::core::PCWSTR;

    use super::{EXTENSIONS, PROG_ID, app_exe};

    /// UTF-16 + NUL；只在本模块内作为 PCWSTR 的临时缓冲。
    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// 打开的注册表键；Drop 时关闭。
    struct RegKey(HKEY);

    impl Drop for RegKey {
        fn drop(&mut self) {
            // SAFETY: 句柄由 RegCreateKeyExW / RegOpenKeyExW 打开，且只关闭一次。
            unsafe {
                let _ = RegCloseKey(self.0);
            }
        }
    }

    fn create_key(sub_key: &str) -> Result<RegKey, String> {
        let path = wide(sub_key);
        let mut key = HKEY::default();
        // SAFETY: 路径是 NUL 结尾的 UTF-16 缓冲，输出句柄在成功后由 RegKey 关闭。
        let status = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(path.as_ptr()),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &raw mut key,
                None,
            )
        };
        if status == ERROR_SUCCESS {
            Ok(RegKey(key))
        } else {
            Err(format!("RegCreateKeyExW({sub_key}) failed: {status:?}"))
        }
    }

    fn set_sz(key: &RegKey, name: Option<&str>, value: &str) -> Result<(), String> {
        let name_buffer = name.map(wide);
        let name_ptr = name_buffer
            .as_ref()
            .map_or(PCWSTR::null(), |name| PCWSTR(name.as_ptr()));
        // REG_SZ 数据按 UTF-16LE 字节序列写入，含结尾 NUL。
        let mut data = Vec::with_capacity(value.len() * 2 + 2);
        for unit in value.encode_utf16().chain(std::iter::once(0)) {
            data.extend_from_slice(&unit.to_le_bytes());
        }
        // SAFETY: 数据缓冲在调用期间有效；长度由 SDK 从 slice 推导。
        let status = unsafe { RegSetValueExW(key.0, name_ptr, None, REG_SZ, Some(&data)) };
        if status == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("RegSetValueExW failed: {status:?}"))
        }
    }

    fn delete_value(key: &RegKey, name: &str) {
        let name = wide(name);
        // SAFETY: 只删除指定值；值不存在时返回错误，忽略即可。
        unsafe {
            let _ = RegDeleteValueW(key.0, PCWSTR(name.as_ptr()));
        }
    }

    fn open_key(sub_key: &str) -> Option<RegKey> {
        let path = wide(sub_key);
        let mut key = HKEY::default();
        // SAFETY: 路径 NUL 结尾；成功后由 RegKey 关闭。
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                PCWSTR(path.as_ptr()),
                None,
                KEY_READ,
                &raw mut key,
            )
        };
        (status == ERROR_SUCCESS).then_some(RegKey(key))
    }

    fn value_exists(sub_key: &str, name: &str) -> bool {
        let Some(key) = open_key(sub_key) else {
            return false;
        };
        let name = wide(name);
        // SAFETY: 只查询类型/大小；空数据缓冲区合法。
        let status =
            unsafe { RegQueryValueExW(key.0, PCWSTR(name.as_ptr()), None, None, None, None) };
        status == ERROR_SUCCESS
    }

    fn delete_tree(sub_key: &str) {
        let path = wide(sub_key);
        // SAFETY: 只删除 HKCU 下本应用自己的键；不存在时返回错误，忽略。
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(path.as_ptr()));
        }
    }

    fn command_line(exe: &Path) -> String {
        format!("\"{}\" \"%1\"", exe.display())
    }

    #[allow(clippy::cast_possible_wrap)] // SHCNE_ASSOCCHANGED 是 2^27，i32 安全
    fn notify_shell() {
        // SAFETY: 通知 Explorer 刷新关联缓存；无参数、无返回值。
        unsafe {
            windows_sys::Win32::UI::Shell::SHChangeNotify(
                windows_sys::Win32::UI::Shell::SHCNE_ASSOCCHANGED as i32,
                windows_sys::Win32::UI::Shell::SHCNF_IDLIST,
                std::ptr::null(),
                std::ptr::null(),
            );
        }
    }

    pub fn is_registered() -> bool {
        value_exists(
            &format!(
                r"Software\Classes\Applications\{}\shell\open\command",
                app_exe()
            ),
            "",
        )
    }

    pub fn register(exe: &Path) -> Result<(), String> {
        let command = command_line(exe);
        let icon = format!("{},0", exe.display());

        let prog = create_key(&format!(r"Software\Classes\{PROG_ID}"))?;
        set_sz(&prog, None, "Qraft document (NSH)")?;
        let prog_icon = create_key(&format!(r"Software\Classes\{PROG_ID}\DefaultIcon"))?;
        set_sz(&prog_icon, None, &icon)?;
        let prog_command = create_key(&format!(r"Software\Classes\{PROG_ID}\shell\open\command"))?;
        set_sz(&prog_command, None, &command)?;

        let exe_name = app_exe();
        let app = create_key(&format!(
            r"Software\Classes\Applications\{exe_name}\shell\open\command"
        ))?;
        set_sz(&app, None, &command)?;
        let app_icon = create_key(&format!(
            r"Software\Classes\Applications\{exe_name}\DefaultIcon"
        ))?;
        set_sz(&app_icon, None, &icon)?;
        let supported = create_key(&format!(
            r"Software\Classes\Applications\{exe_name}\SupportedTypes"
        ))?;
        for ext in EXTENSIONS {
            set_sz(&supported, Some(&format!(".{ext}")), "")?;
        }

        for ext in EXTENSIONS {
            let open_with = create_key(&format!(r"Software\Classes\.{ext}\OpenWithProgids"))?;
            set_sz(&open_with, Some(PROG_ID), "")?;
        }

        notify_shell();
        Ok(())
    }

    #[allow(clippy::unnecessary_wraps)] // 与 register 保持同一失败语义
    pub fn unregister() -> Result<(), String> {
        delete_tree(&format!(r"Software\Classes\{PROG_ID}"));
        let exe_name = app_exe();
        delete_tree(&format!(r"Software\Classes\Applications\{exe_name}"));
        for ext in EXTENSIONS {
            if let Some(key) = open_key(&format!(r"Software\Classes\.{ext}\OpenWithProgids")) {
                delete_value(&key, PROG_ID);
            }
        }
        notify_shell();
        Ok(())
    }
}

#[cfg(windows)]
pub use imp::{is_registered, register, unregister};

#[cfg(not(windows))]
pub fn is_registered() -> bool {
    false
}

/// 非 Windows 平台不支持文件关联注册。
///
/// # Errors
///
/// 总是返回「不支持」错误。
#[cfg(not(windows))]
pub fn register(_exe: &std::path::Path) -> Result<(), String> {
    Err("file associations are only supported on Windows".to_string())
}

/// 非 Windows 平台不支持文件关联注册。
///
/// # Errors
///
/// 总是返回「不支持」错误。
#[cfg(not(windows))]
pub fn unregister() -> Result<(), String> {
    Err("file associations are only supported on Windows".to_string())
}

#[cfg(test)]
mod tests {
    use super::EXTENSIONS;

    #[test]
    fn extensions_match_tauri_file_associations() {
        assert_eq!(EXTENSIONS.len(), 40);
        let mut seen = std::collections::HashSet::new();
        for ext in EXTENSIONS {
            assert!(seen.insert(*ext), "duplicate extension: {ext}");
            assert!(
                !ext.starts_with('.'),
                "extension must not include dot: {ext}"
            );
        }
    }
}
