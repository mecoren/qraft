//! 工具卡片：欢迎页与扩展页共用，视觉对齐 Tauri `ToolCard`。
//!
//! 左侧 44px 图标盒（primary/10 底 + primary 图标），右侧名称 + 两行描述。
//! 与 Tauri 一致：卡片本身不显示收藏星标（收藏在侧栏右键菜单操作），
//! hover 只改变边框与底色，不做位移动画（Argus 的 hover 语义）。

use gpui::TestSupportExt;
use gpui::component::{ActiveTheme, Icon};
use gpui::{
    Context, InteractiveElement, IntoElement, LiveTransformValue, PaintTransform, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, div, point, px,
};

use crate::catalog::{self, Entry};
use crate::ui::shell::QraftShell;

/// 渲染一张工具卡；点击打开工具。
pub fn render(
    shell: &QraftShell,
    entry: &'static Entry,
    width: f32,
    cx: &Context<QraftShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    let card = theme.popover;
    let border = theme.border;
    let foreground = theme.foreground;
    let muted = theme.muted_foreground;
    let primary = theme.primary;
    let hover = theme.muted;
    let id = entry.id;
    let card_shadow = crate::theme::card_shadow(card);
    let hover_shadow = crate::theme::card_shadow_hover(card);
    let hover_border = primary.opacity(0.3);

    div()
        .id(SharedString::from(format!("tool-card-{id}")))
        .test_support()
        .role(gpui::Role::Button)
        .aria_label(catalog::name(entry, shell.lang()))
        .w(px(width))
        .h(px(72.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(12.))
        .p(px(12.))
        .rounded(px(12.))
        .border_1()
        .border_color(border)
        .bg(card.opacity(0.9))
        .shadow(card_shadow)
        .hover(move |mut style| {
            // Tauri 卡片 hover 上浮 2px；GPUI 用 paint transform 表达同一终态
            //（无 CSS transition，悬停瞬间到位）。
            style.paint_transform = Some(PaintTransform(LiveTransformValue {
                offset: point(px(0.), px(-2.)),
                ..Default::default()
            }));
            style
                .border_color(hover_border)
                .bg(hover)
                .shadow(hover_shadow)
        })
        .on_click(cx.listener(move |this, _, window, cx| this.open_tool(id, window, cx)))
        .child(
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .size(px(44.))
                .rounded(px(8.))
                .bg(primary.opacity(0.1))
                .border_1()
                .border_color(primary.opacity(0.16))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(entry.icon))
                        .size(px(20.))
                        .text_color(primary),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .text_size(px(13.))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(foreground)
                        .whitespace_nowrap()
                        .truncate()
                        .child(catalog::name(entry, shell.lang())),
                )
                .child(
                    div()
                        .max_h(px(32.))
                        .overflow_hidden()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(muted)
                        .child(catalog::description(entry, shell.lang())),
                ),
        )
}
