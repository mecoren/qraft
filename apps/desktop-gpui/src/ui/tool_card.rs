//! 工具卡片：欢迎页与扩展页共用，视觉对齐 Tauri `ToolCard`。
//!
//! 左侧 44px 图标盒（primary/10 底 + primary 图标），右侧名称 + 两行描述。
//! 与 Tauri 一致：卡片本身不显示收藏星标（收藏在侧栏右键菜单操作）。
//! hover 工艺对齐 `tool-card.tsx`：整卡上浮 2px、边框转 primary/30、阴影加深、
//! 左上角 card-glow 光晕淡入、图标盒放大 5%，200ms `cubic-bezier(0.4,0,0.2,1)`
//! 过渡；壳层按绝对时间插值并只刷新缓存的 Content 区域。

use gpui::TestSupportExt;
use gpui::component::ActiveTheme;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    Context, InteractiveElement, IntoElement, KeyDownEvent, LiveTransformValue, ParentElement,
    SharedString, StatefulInteractiveElement, Styled, Window, div, point, px,
};

use crate::catalog::{self, Entry};
use crate::ui::interaction;
use crate::ui::shell::QraftShell;

/// 渲染一张工具卡；点击或 Enter/Space 打开工具。
#[allow(clippy::too_many_lines)]
pub fn render(
    shell: &QraftShell,
    entry: &'static Entry,
    width: f32,
    window: &Window,
    cx: &Context<QraftShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    let card = theme.popover;
    let border = theme.border;
    let foreground = theme.foreground;
    let muted = theme.muted_foreground;
    let primary = theme.primary;
    let id = entry.id;
    let focus = shell.row_focus(format!("tool-card-{id}"), cx);
    // Tauri `transition-all 200ms cubic-bezier(0.4,0,0.2,1)` 的 GPUI 等价：
    // 壳层按绝对时间插值，工具卡每次渲染取当前进度。
    let hover = shell.card_hover_value(id);
    let hover_border = primary.opacity(0.3);
    let border_color = crate::theme::mix_color(border, hover_border, hover);
    let shadow = crate::theme::card_shadow_at(card, hover);
    // `--card-glow`:亮色 4% 黑、暗色 6% 白（foreground 即当前主题的前景色）。
    let glow = foreground.opacity(if theme.background.l < 0.5 { 0.06 } else { 0.04 });
    let icon_scale = 0.05_f32.mul_add(hover, 1.);

    div()
        .id(SharedString::from(format!("tool-card-{id}")))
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
        .h(px(72.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(12.))
        .p(px(12.))
        .rounded(px(12.))
        .border_1()
        .border_color(border_color)
        .bg(card.opacity(0.9))
        .shadow(shadow)
        .relative()
        .overflow_hidden()
        .when(focus.is_focused(window), |this| {
            this.child(interaction::focus_ring_inside(primary.opacity(0.6), 12.))
        })
        .when(hover > 0., move |this| {
            this.paint_transform(LiveTransformValue {
                offset: point(px(0.), px(-2. * hover)),
                ..Default::default()
            })
        })
        .on_click(cx.listener(move |this, _, window, cx| this.open_tool(id, window, cx)))
        .child(
            // `radial-gradient(120px 80px at 10% 0%)` 的椭圆近似：一块 120×80 的
            // 椭圆只露出左上四分之一，用大模糊半径替代径向渐变，并随 hover 淡入。
            div()
                .absolute()
                .left(px(-38.))
                .top(px(-40.))
                .w(px(120.))
                .h(px(80.))
                .rounded(px(60.))
                .shadow(vec![
                    gpui::BoxShadow::new(px(0.), px(0.), glow)
                        .blur_radius(px(18.))
                        .spread_radius(px(6.)),
                ])
                .opacity(hover),
        )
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
                .when(hover > 0., move |this| {
                    this.paint_transform(LiveTransformValue {
                        scale_x: icon_scale,
                        scale_y: icon_scale,
                        ..Default::default()
                    })
                })
                .child(crate::ui::icon_motion::moving_icon(
                    shell.card_icon_play(id),
                    entry.icon,
                    20.,
                    primary,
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
                        .line_clamp(2)
                        .text_ellipsis()
                        .text_size(px(12.))
                        .line_height(px(16.))
                        .text_color(muted)
                        .child(catalog::description(entry, shell.lang())),
                ),
        )
}
