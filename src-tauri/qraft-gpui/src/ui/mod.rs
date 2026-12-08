//! 壳层视图与共享绘制件。

use gpui::SharedString;

pub mod about;
pub mod extensions;
pub mod history;
pub mod motion;
pub mod overlays;
pub mod regions;
pub mod root_plugin;
pub mod search_dialog;
pub mod settings;
pub mod shell;
pub mod sidebar;
pub mod titlebar;
pub mod tool_card;
pub mod tool_panel;
pub mod tools;
pub mod welcome;

/// Lucide 图标路径（gpui-kit 内置资产，名字为 kebab-case）。
pub fn icon_path(name: &str) -> SharedString {
    format!("icons/{name}.svg").into()
}
