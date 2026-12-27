//! 工具列表行：欢迎页与扩展页共用。
//!
//! Linear 规范 5.3：`[图标 28 r7] 名称(15 semibold) / 副标题(14 ink-2 单行)`，
//! 无分割线、无卡片、无折线、无光晕；hover 仅以 5% 白（亮色 5% 墨）原地填充。

use gpui::TestSupportExt;
use gpui::component::ActiveTheme;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, InteractiveElement, IntoElement, KeyDownEvent, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::catalog::{self, Entry};
use crate::theme;
use crate::ui::interaction;
use crate::ui::shell::QraftShell;

/// 渲染一行工具；点击或 Enter/Space 打开工具。
#[allow(clippy::too_many_lines)]
pub fn render(
    shell: &QraftShell,
    entry: &'static Entry,
    width: f32,
    section: &'static str,
    window: &Window,
    cx: &Context<QraftShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    let foreground = theme.foreground;
    let ink_2 = theme.muted_foreground;
    let surface_2 = theme.secondary;
    let hover_bg = theme.accent;
    let selected_bg = theme::token_for(theme.background, "selected").unwrap_or(hover_bg);
    let focus_color = theme.primary;
    let id = entry.id;
    // 同一工具可同时出现在最近 / 收藏 / 所有工具三区；卡片 ID 与焦点键按分区区分，
    // 否则同一帧出现重复的全局 ElementId（debug 触发 AccessKit 重复节点断言，
    // release 静默丢失可访问节点）并让两处卡片共用同一焦点。
    let card_key = if section.is_empty() {
        format!("tool-card-{id}")
    } else {
        format!("tool-card-{section}-{id}")
    };
    let focus = shell.row_focus(card_key.clone(), cx);

    div()
        .id(SharedString::from(card_key))
        .test_support()
        .role(gpui::Role::Button)
        .aria_label(catalog::name(entry, shell.lang()))
        .track_focus(&focus)
        .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
            if interaction::handle_tab(event, window, cx) {
                return;
            }
            if interaction::is_activate_key(event) {
                this.open_tool(id, window, cx);
            }
        }))
        .on_hover(cx.listener(move |this, hovered: &bool, _window, cx| {
            this.set_hovered_card(id, entry.icon, *hovered, cx);
        }))
        .w(px(width))
        .h(px(48.))
        .min_w_0()
        .flex_shrink_0()
        .relative()
        .flex()
        .items_center()
        .gap(px(12.))
        .px(px(8.))
        .rounded(px(8.))
        .cursor_pointer()
        .bg(gpui::transparent_black())
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(selected_bg))
        .when(focus.is_focused(window), |this| {
            this.child(interaction::focus_ring_inside(focus_color.opacity(0.6), 8.))
        })
        .on_click(cx.listener(move |this, _, window, cx| this.open_tool(id, window, cx)))
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .size(px(28.))
                .rounded(px(7.))
                .bg(surface_2)
                .child(crate::ui::icon_motion::moving_icon(
                    shell.card_icon_play(id),
                    entry.icon,
                    15.0,
                    ink_2,
                    cfg!(test) || cx.reduce_motion(),
                    id,
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    div()
                        .text_size(gpui::rems(1.0))
                        .line_height(px(20.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(foreground)
                        .whitespace_nowrap()
                        .truncate()
                        .child(catalog::name(entry, shell.lang())),
                )
                .child(
                    div()
                        .text_size(gpui::rems(14.0 / 15.0))
                        .line_height(px(19.))
                        .text_color(ink_2)
                        .whitespace_nowrap()
                        .truncate()
                        .child(catalog::description(entry, shell.lang())),
                ),
        )
}
