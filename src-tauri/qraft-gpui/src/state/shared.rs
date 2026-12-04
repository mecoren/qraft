//! 多窗口共享的壳层状态。
//!
//! 主窗口与 popout 各自是独立的 `QraftShell` Entity，但窗口状态文件与
//! 「已打开 popout」表必须只有一份，否则关闭/恢复会互相覆盖。

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::AnyWindowHandle;

use super::window_state::WindowStateStore;

/// 主窗口与 popout 共享的运行时句柄。
#[derive(Clone)]
pub struct ShellShared {
    pub window_state: Rc<RefCell<WindowStateStore>>,
    pub popouts: Rc<RefCell<HashMap<&'static str, AnyWindowHandle>>>,
}

impl ShellShared {
    /// 从指定状态文件加载；测试用临时目录，正式启动用默认数据目录。
    #[allow(dead_code)] // 测试与首次导入路径使用
    pub fn load(path: impl Into<PathBuf>) -> Self {
        Self {
            window_state: Rc::new(RefCell::new(WindowStateStore::load(path))),
            popouts: Rc::new(RefCell::new(HashMap::new())),
        }
    }

    /// `%APPDATA%\cn.wait.qraft\.window-state.json`。
    pub fn load_default() -> Self {
        Self::load(WindowStateStore::default_path())
    }
}
