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
pub mod toast_bus;
pub mod tool_card;
pub mod tool_panel;
pub mod tools;
pub mod welcome;

/// Lucide 图标路径（gpui-kit 内置资产，名字为 kebab-case）。
pub fn icon_path(name: &str) -> SharedString {
    format!("icons/{name}.svg").into()
}

/// 键帽样式：命令面板 / 全局搜索底部提示与 Tauri `kbd` 同形。
pub fn kbd_chip(label: &'static str, theme: &gpui::component::Theme) -> gpui::AnyElement {
    use gpui::{IntoElement, ParentElement, Styled, div, px};

    div()
        .px(px(6.))
        .py(px(2.))
        .rounded(px(4.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.muted)
        .text_size(px(10.))
        .child(label)
        .into_any_element()
}
