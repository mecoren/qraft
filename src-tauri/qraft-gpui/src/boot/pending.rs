//! 启动参数里的待打开文件队列。
//!
//! 文件关联/命令行（以及后续单实例转发）都会在窗口建立前写入这里；
//! `QraftShell` 首次构造时取走并路由到文本编辑器。

use std::path::PathBuf;
use std::sync::Mutex;

static PENDING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// 把命令行中的文件路径加入队列（只接受存在的文件）。
pub fn push_args(args: impl IntoIterator<Item = String>) {
    let mut pending = PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    for arg in args {
        let path = PathBuf::from(&arg);
        if path.is_file() {
            pending.push(path);
        }
    }
}

/// 取走全部待打开文件。
pub fn take() -> Vec<PathBuf> {
    let mut pending = PENDING
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    std::mem::take(&mut *pending)
}
