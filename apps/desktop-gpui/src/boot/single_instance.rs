//! Windows 单实例锁。
//!
//! Tauri 的 `single-instance` 插件用 `{identifier}-sim` 命名 mutex（见
//! `tauri-plugin-single-instance-2.4.5/src/windows.rs:66-80`）。GPUI 壳必须用
//! 不同的后缀，否则两壳互斥、只能开一个；这里固定 `cn.wait.qraft-gpui-sim`。
//!
//! M1 只做「已有实例则提示并退出」。把已有窗口提到前台需要跨进程消息，
//! 与 Tauri 插件同级的实现放到 M8。

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, FindWindowW, IsIconic, SW_RESTORE, SW_SHOW,
    SetForegroundWindow, ShowWindow,
};

/// GPUI 壳专用 mutex 名。不要与 Tauri 的 `{identifier}-sim` 相同。
pub const MUTEX_NAME: &str = "cn.wait.qraft-gpui-sim";

/// 持有命名 mutex 直到进程退出。
pub struct SingleInstance {
    handle: HANDLE,
}

impl SingleInstance {
    /// 尝试取得实例锁；已有实例运行时返回 `None`。
    ///
    /// 创建 mutex 失败时返回一个空壳（`handle` 为空），不阻断启动：
    /// 单实例是体验优化，不是安全边界。
    pub fn acquire() -> Option<Self> {
        let name = wide(MUTEX_NAME);
        // SAFETY: name 是以 NUL 结尾的合法 UTF-16 缓冲；所有权标志交由系统管理。
        let handle = unsafe { CreateMutexW(std::ptr::null(), 1, name.as_ptr()) };
        if handle.is_null() {
            tracing::warn!("failed to create single-instance mutex");
            return Some(Self {
                handle: std::ptr::null_mut(),
            });
        }

        // SAFETY: GetLastError 无参数、无副作用。
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            // SAFETY: handle 由本函数创建，尚未交给其他所有者。
            unsafe { CloseHandle(handle) };
            return None;
        }

        Some(Self { handle })
    }

    /// 聚焦已有主窗口（Tauri 单实例插件的同款行为）。
    pub fn notify_already_running() {
        let title = wide("Qraft");
        // SAFETY: 标题以 NUL 结尾；句柄为空表示按标题查找。
        let window = unsafe { FindWindowW(std::ptr::null(), title.as_ptr()) };
        if !window.is_null() {
            // SAFETY: 句柄来自 FindWindowW；只还原最小化窗口，最大化窗口保持原状。
            unsafe {
                if IsIconic(window) != 0 {
                    ShowWindow(window, SW_RESTORE);
                } else {
                    ShowWindow(window, SW_SHOW);
                }
                AllowSetForegroundWindow(ASFW_ANY);
                SetForegroundWindow(window);
            }
        }
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            // SAFETY: handle 由 Self 独占，Drop 只会执行一次。
            unsafe { CloseHandle(self.handle) };
        }
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}
