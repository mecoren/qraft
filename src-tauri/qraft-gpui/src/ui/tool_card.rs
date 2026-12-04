//! 工具卡片：欢迎页与扩展页共用。

use gpui::TestSupportExt;
use gpui::component::{ActiveTheme, Icon, IconName};
use gpui::{
    Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};

use crate::catalog::{self, Entry};
use crate::ui::shell::QraftShell;

/// 渲染一张工具卡；点击打开工具，右上角星标切换收藏。
pub fn render(
    shell: &QraftShell,
    entry: &'static Entry,
    cx: &Context<QraftShell>,
) -> impl IntoElement {
    let theme = cx.theme();
    let card = theme.popover;
    let border = theme.border;
    let foreground = theme.foreground;
    let muted = theme.muted_foreground;
    let hover = theme.muted;
    let accent = theme.primary;
    let favorite = shell.is_favorite(entry.id);
    let id = entry.id;

    div()
        .id(SharedString::from(format!("tool-card-{id}")))
        .test_support()
        .w(px(220.))
        .min_h(px(72.))
        .p(px(10.))
        .rounded(px(8.))
        .border_1()
        .border_color(border)
        .bg(card)
        .hover(move |style| style.border_color(accent).bg(hover))
        .on_click(cx.listener(move |this, _, window, cx| this.open_tool(id, window, cx)))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(6.))
                .child(
                    div()
                        .min_w_0()
                        .text_size(px(12.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(foreground)
                        .child(catalog::name(entry, shell.lang())),
                )
                .child(
                    div()
                        .id(SharedString::from(format!("card-favorite-{id}")))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(20.))
                        .rounded(px(4.))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_favorite(id, cx);
                        }))
                        .child(
                            Icon::new(if favorite {
                                IconName::StarFill
                            } else {
                                IconName::Star
                            })
                            .size(px(12.))
                            .text_color(if favorite {
                                accent
                            } else {
                                muted
                            }),
                        ),
                ),
        )
        .child(
            div()
                .mt(px(4.))
                .max_h(px(30.))
                .overflow_hidden()
                .text_size(px(11.))
                .line_height(px(15.))
                .text_color(muted)
                .child(catalog::description(entry, shell.lang())),
        )
}
