//! 单实例锁（跨平台）。
//!
//! Windows 用命名 mutex（与 Tauri `single-instance` 插件同思路，但后缀必须是
//! `-gpui-sim`，否则两壳互斥、只能开一个）；macOS/Linux 用配置文件目录里的
//! 文件锁（`fs2` 的 `flock`/`fcntl`），进程退出由内核释放，崩溃不会留下
//! 需要手工清理的“死锁文件”。
//!
//! 第二实例的文件参数统一经 `boot::forward` 队列转交给首实例，与平台无关；
//! 把已有窗口提到前台需要各平台窗口管理器集成（macOS `NSRunningApplication` /
//! Linux D-Bus），未实现时只记录日志，不阻断启动。

#[cfg(windows)]
mod imp {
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
}

#[cfg(not(windows))]
mod imp {
    use std::fs::{File, OpenOptions};
    use std::io::Write as _;
    use std::path::PathBuf;

    use fs2::FileExt as _;

    /// 文件锁路径（配置目录下，与 `prefs.json` 同目录）。
    fn lock_path() -> PathBuf {
        qraft_runtime::paths::config_dir().join("gpui-instance.lock")
    }

    /// 持有排他文件锁直到进程退出；文件无法打开时为 `None`（降级为无锁）。
    pub struct SingleInstance {
        _file: Option<File>,
    }

    impl SingleInstance {
        /// 尝试取得实例锁；已有实例持有锁时返回 `None`。
        ///
        /// 打开或加锁失败时按“无锁”继续启动：单实例是体验优化，
        /// 文件系统异常不应让应用打不开。
        pub fn acquire() -> Option<Self> {
            let path = lock_path();
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let mut file = match OpenOptions::new()
                .create(true)
                .read(true)
                .write(true)
                .truncate(false)
                .open(&path)
            {
                Ok(file) => file,
                Err(error) => {
                    tracing::warn!(?error, "failed to open single-instance lock; continuing");
                    return Some(Self { _file: None });
                }
            };
            if file.try_lock_exclusive().is_err() {
                return None;
            }
            // 写入 PID 便于诊断；失败不影响锁本身。
            let _ = file.set_len(0);
            let _ = writeln!(file, "{}", std::process::id());
            Some(Self { _file: Some(file) })
        }

        /// 已有实例：文件参数已由 `forward` 队列转交。
        pub fn notify_already_running() {
            tracing::info!("another qraft-gpui instance is running; file arguments were forwarded");
        }
    }
}

pub use imp::SingleInstance;
