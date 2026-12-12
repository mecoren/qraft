//! 外部链接打开（Windows `ShellExecuteW` / macOS `open` / Linux `xdg-open`）。
//!
//! 与 Tauri `app_open_external` 同一语义：只打开 `https://` / `http://` 链接，
//! 其余 scheme 一律拒绝，避免被网页内容诱导执行本地程序。

/// 打开外部 URL；非 http(s) 或调用失败返回 false。
pub fn open_external(url: &str) -> bool {
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return false;
    }
    #[cfg(windows)]
    {
        use std::ffi::OsStr;
        use std::os::windows::ffi::OsStrExt as _;
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let operation: Vec<u16> = OsStr::new("open")
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let target: Vec<u16> = OsStr::new(url)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        // SAFETY: 两个 UTF-16 缓冲都以 NUL 结尾，窗口/目录/参数按文档传空。
        let result = unsafe {
            ShellExecuteW(
                std::ptr::null_mut(),
                operation.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                SW_SHOWNORMAL,
            )
        };
        // ShellExecuteW 返回 > 32 表示成功。
        result as isize > 32
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open").arg(url).spawn().is_ok()
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(url)
            .spawn()
            .is_ok()
    }
    #[cfg(not(any(windows, unix)))]
    {
        false
    }
}
