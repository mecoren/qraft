//! 多窗口共享的壳层状态。
//!
//! 主窗口与 popout 各自是独立的 `QraftShell` Entity，但窗口状态文件与
//! 「已打开 popout」表必须只有一份，否则关闭/恢复会互相覆盖。

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{AnyWindowHandle, App};

use super::window_state::WindowStateStore;

/// popout 关闭后的主窗回写钩子。
pub type PopoutClosedHook = Rc<RefCell<Option<Box<dyn Fn(&mut App)>>>>;

/// 窗口关闭前冲刷工具工作区的钩子。
pub type CloseFlushHook = Rc<RefCell<Option<Box<dyn Fn(&mut App)>>>>;

/// 主窗口与 popout 共享的运行时句柄。
#[derive(Clone)]
pub struct ShellShared {
    pub window_state: Rc<RefCell<WindowStateStore>>,
    pub popouts: Rc<RefCell<HashMap<&'static str, AnyWindowHandle>>>,
    /// popout 窗口关闭后的回写钩子；主窗在构造时注册，用于恢复工具视图。
    /// 用闭包避免 `state` 层直接依赖 `ui::shell` 类型。
    pub popout_closed_hook: PopoutClosedHook,
    /// 窗口关闭前冲刷编辑器工作区；避免最后约 2 秒的编辑丢失。
    pub close_flush_hook: CloseFlushHook,
}

impl ShellShared {
    /// 从指定状态文件加载；测试用临时目录，正式启动用默认数据目录。
    #[allow(dead_code)] // 测试与首次导入路径使用
    pub fn load(path: impl Into<PathBuf>) -> Self {
        Self {
            window_state: Rc::new(RefCell::new(WindowStateStore::load(path))),
            popouts: Rc::new(RefCell::new(HashMap::new())),
            popout_closed_hook: Rc::new(RefCell::new(None)),
            close_flush_hook: Rc::new(RefCell::new(None)),
        }
    }

    /// `%APPDATA%\cn.wait.qraft\.window-state.json`。
    pub fn load_default() -> Self {
        Self::load(WindowStateStore::default_path())
    }
}
