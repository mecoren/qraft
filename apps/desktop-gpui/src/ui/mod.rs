//! 壳层视图与共享绘制件。

use gpui::SharedString;
use gpui::component::menu::PopupMenu;
use gpui::component::tooltip::TooltipDefaults;

pub mod about;
pub mod caption;
pub mod extensions;
pub mod history;
pub mod icon_motion;
pub mod interaction;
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

/// 菜单打开期间 Tooltip 的显示延迟。
///
/// Argus 在菜单打开时不让 hover 提示盖在菜单上（`frontend/menus.rs::in_the_way`）；
/// gpui-component 的提示统一经 `TooltipOverlay` 的显示延迟调度，因此把全局
/// `show_delay` 临时拉长即可，关闭后恢复默认 500ms。
const MENU_TOOLTIP_DELAY: std::time::Duration = std::time::Duration::from_secs(3600);

/// 当前打开的菜单（右键菜单按深度计数，下拉菜单只有一个）。
#[derive(Default)]
struct MenuPresence {
    context_menus: usize,
    dropdown_open: bool,
}

impl gpui::Global for MenuPresence {}

/// 右键菜单构建闭包的包装：打开时抑制 Tooltip，菜单实体释放时恢复。
pub fn gated_context_menu<F>(
    build: F,
) -> impl Fn(PopupMenu, &mut gpui::Window, &mut gpui::Context<PopupMenu>) -> PopupMenu + 'static
where
    F: Fn(PopupMenu, &mut gpui::Window, &mut gpui::Context<PopupMenu>) -> PopupMenu + 'static,
{
    move |menu, window, cx| {
        context_menu_open_changed(true, cx);

        // 菜单关闭以 `DismissEvent` 为准（Esc / 点击外部）；实体被替换或窗口关闭
        // 时 `on_release` 兜底。两者用一次性标记去重：dismiss 后实体仍被
        // `ContextMenu` 持有到下次打开，释放回调可能晚到。
        let closed = std::rc::Rc::new(std::cell::Cell::new(false));
        let dismiss_closed = closed.clone();
        let entity = cx.entity();
        let dismiss_sub = window.subscribe(&entity, cx, move |_, _: &gpui::DismissEvent, _, cx| {
            if !dismiss_closed.replace(true) {
                context_menu_open_changed(false, cx);
            }
        });
        let release_sub = cx.on_release(move |_, cx| {
            if !closed.replace(true) {
                context_menu_open_changed(false, cx);
            }
        });
        // 订阅只覆盖菜单生命周期；泄漏一个小注册，避免新增全局实体清理表。
        std::mem::forget(dismiss_sub);
        std::mem::forget(release_sub);
        build(menu, window, cx)
    }
}

/// 右键菜单开合：按深度计数，嵌套菜单全部关闭后才恢复 Tooltip。
pub fn context_menu_open_changed(open: bool, cx: &mut gpui::App) {
    {
        let presence = cx.default_global::<MenuPresence>();
        presence.context_menus = if open {
            presence.context_menus.saturating_add(1)
        } else {
            presence.context_menus.saturating_sub(1)
        };
    }
    sync_tooltip_delay(cx);
}

/// 下拉菜单开合（同一时刻只有一个）。
pub fn dropdown_menu_open_changed(open: bool, cx: &mut gpui::App) {
    cx.default_global::<MenuPresence>().dropdown_open = open;
    sync_tooltip_delay(cx);
}

/// 按「是否有菜单打开」切换全局 Tooltip 显示延迟。
fn sync_tooltip_delay(cx: &mut gpui::App) {
    let suppress = {
        let presence = cx.default_global::<MenuPresence>();
        presence.context_menus > 0 || presence.dropdown_open
    };
    let defaults = TooltipDefaults::global(cx);
    let delay = if suppress {
        MENU_TOOLTIP_DELAY
    } else {
        TooltipDefaults::new().show_delay()
    };
    if defaults.show_delay() != delay {
        defaults.with_show_delay(delay).install(cx);
    }
}

/// Lucide 图标路径（gpui-kit 内置资产，名字为 kebab-case）。
pub fn icon_path(name: &str) -> SharedString {
    format!("icons/{name}.svg").into()
}

/// 标准悬浮提示：12px（Tauri `TooltipContent` 的 `text-xs`），长文本在
/// 420px 处换行；无投影、行高 4/3（Argus 系统提示同档，避免 NVIDIA 合成
/// 场景在 Mica 上出现光晕）。
pub fn tooltip(text: impl Into<gpui::component::text::Text>) -> gpui::component::tooltip::Tooltip {
    use gpui::Styled as _;

    gpui::component::tooltip::Tooltip::new(text)
        .text_size(gpui::px(12.))
        .line_height(gpui::relative(4. / 3.))
        .max_w(gpui::px(420.))
        .shadow_none()
}

/// 键帽样式：命令面板 / 全局搜索底部提示与 Tauri `kbd` 同形。
pub fn kbd_chip(label: &'static str, theme: &gpui::component::Theme) -> gpui::AnyElement {
    use gpui::{IntoElement, ParentElement, Styled, div, px};

    div()
        .px(px(6.))
        .py(px(2.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.secondary)
        .text_size(gpui::rems(11.0 / 15.0))
        .child(label)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{MENU_TOOLTIP_DELAY, context_menu_open_changed, dropdown_menu_open_changed};
    use gpui::component::tooltip::TooltipDefaults;

    #[gpui::test]
    fn menus_suppress_tooltips_until_all_close(cx: &gpui::TestAppContext) {
        cx.update(|cx| {
            gpui::init(cx);
            let base = TooltipDefaults::global(cx).show_delay();

            dropdown_menu_open_changed(true, cx);
            assert_eq!(TooltipDefaults::global(cx).show_delay(), MENU_TOOLTIP_DELAY);
            dropdown_menu_open_changed(false, cx);
            assert_eq!(TooltipDefaults::global(cx).show_delay(), base);

            // 右键菜单按深度计数：嵌套菜单全部关闭才恢复。
            context_menu_open_changed(true, cx);
            context_menu_open_changed(true, cx);
            assert_eq!(TooltipDefaults::global(cx).show_delay(), MENU_TOOLTIP_DELAY);
            context_menu_open_changed(false, cx);
            assert_eq!(TooltipDefaults::global(cx).show_delay(), MENU_TOOLTIP_DELAY);
            context_menu_open_changed(false, cx);
            assert_eq!(TooltipDefaults::global(cx).show_delay(), base);
        });
    }
}
