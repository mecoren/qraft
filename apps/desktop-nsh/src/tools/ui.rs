//! 工作区共享控件：工具头、文档标签条、紧凑工具按钮与状态栏。
//!
//! 这些控件统一使用 Qraft 设计令牌与 167 ms 过渡；编辑器 / Markdown / PDF /
//! Office 工作区共用，避免各写一套风格漂移的标题栏。

use std::rc::Rc;

use nsh_base::ButtonElement;
use nsh_core::{geometry::px, prelude::*};

use crate::catalog;
use crate::i18n::tr;
use crate::icons;
use crate::motion;
use crate::state;
use crate::theme::{self, Theme};
use crate::tokens;

/// 工具页头部：图标 + 名称 / 描述 + 收藏 + 弹出窗口 + 调用方附加动作。
pub fn header(entry: &'static catalog::Entry, t: &Theme, extra: Option<AnyElement>) -> AnyElement {
    let icon_bg = t.surface_2;
    let mut right = view()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_XS))
        .child(
            nsh_base::button()
                .w(px(30.))
                .h(px(30.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(tokens::RADIUS_SM))
                .hover(move |s| s.bg(t.accent))
                .accessibility_label(tr("收藏 / 取消收藏"))
                .on_press(move || state::toggle_favorite(entry.id))
                .child(icons::adaptive("star", tokens::ICON_MD, move || {
                    if state::is_favorite(entry.id) {
                        theme::theme().primary
                    } else {
                        theme::theme().muted_foreground
                    }
                })),
        );
    if let Some(extra) = extra {
        right = right.child(extra);
    }
    right = right.child(
        nsh_base::button()
            .w(px(30.))
            .h(px(30.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(tokens::RADIUS_SM))
            .hover(move |s| s.bg(t.accent))
            .accessibility_label(tr("在新窗口打开"))
            .on_press(move || crate::ui::shell::open_popout_tool(entry.id))
            .child(icons::icon(
                "external-link",
                tokens::ICON_MD,
                t.muted_foreground,
            )),
    );
    view()
        .h(px(48.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_MD))
        .px(px(tokens::SPACE_LG))
        .border_b_1()
        .border_b_color(t.border)
        .child(
            view()
                .flex()
                .items_center()
                .justify_center()
                .w(px(28.))
                .h(px(28.))
                .flex_shrink_0()
                .rounded(px(tokens::RADIUS_MD))
                .border_1()
                .border_color(t.border)
                .bg(icon_bg)
                .child(icons::icon(entry.icon, 15., t.ink_2)),
        )
        .child(
            view()
                .flex_1()
                .min_w(px(0.))
                .flex()
                .flex_col()
                .gap(px(1.))
                .child(
                    text(catalog::display_name(entry))
                        .text_size(px(tokens::FONT_BODY))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.foreground),
                )
                .child(
                    text(catalog::display_description(entry))
                        .text_size(px(tokens::FONT_CAPTION))
                        .text_color(t.muted_foreground)
                        .truncate(),
                ),
        )
        .child(right)
        .into_element()
}

/// 文档标签信息。
#[derive(Clone, Debug, PartialEq)]
pub struct TabItem {
    pub id: u64,
    pub title: String,
    pub dirty: bool,
}

/// 文档标签条：点击切换、可选关闭按钮、脏标记圆点。
pub fn tab_strip(
    tabs: &[TabItem],
    active: u64,
    on_select: Rc<dyn Fn(u64)>,
    on_close: Option<Rc<dyn Fn(u64)>>,
    t: &Theme,
) -> AnyElement {
    let mut row = view()
        .h(px(34.))
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_XXS))
        .px(px(tokens::SPACE_MD))
        .border_b_1()
        .border_b_color(t.border)
        .bg(t.muted);
    for tab in tabs {
        let selected = tab.id == active;
        let bg = if selected {
            t.sidebar_accent
        } else {
            kit_transparent()
        };
        let fg = if selected {
            t.foreground
        } else {
            t.muted_foreground
        };
        let id = tab.id;
        let select = Rc::clone(&on_select);
        let mut item = view()
            .h(px(28.))
            .min_w(px(0.))
            .max_w(px(220.))
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_XS))
            .rounded(px(tokens::RADIUS_SM))
            .border_1()
            .border_color(if selected {
                t.card_hover_border()
            } else {
                kit_transparent()
            })
            .bg(bg)
            .text_color(fg)
            .role(AccessibilityRole::Button)
            .label(tab.title.clone())
            .hover(move |s| s.bg(t.accent))
            .transition_colors()
            .duration(motion::duration(motion::FAST_MS));
        item = item.on_press(move || select(id));
        let mut label_row = view()
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_XS))
            .pl(px(tokens::SPACE_SM))
            .pr(px(if on_close.is_some() {
                2.
            } else {
                tokens::SPACE_SM
            }))
            .min_w(px(0.))
            .child(
                text(tab.title.clone())
                    .text_size(px(tokens::FONT_SMALL))
                    .font_weight(if selected {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(fg)
                    .truncate(),
            );
        if tab.dirty {
            label_row = label_row.child(
                view()
                    .w(px(6.))
                    .h(px(6.))
                    .rounded(px(tokens::RADIUS_PILL))
                    .bg(t.primary)
                    .flex_shrink_0(),
            );
        }
        item = item.child(label_row);
        if let Some(close) = &on_close {
            let close = Rc::clone(close);
            let close_button = nsh_base::button()
                .w(px(20.))
                .h(px(20.))
                .mr(px(4.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(tokens::RADIUS_XS))
                .bg(kit_transparent())
                .hover(move |s| s.bg(t.accent))
                .accessibility_label(tr("关闭"))
                .on_press(move || close(id))
                .child(icons::icon("x", tokens::ICON_XS, t.muted_foreground));
            item = item.child(close_button);
        }
        row = row.child(item);
    }
    row.into_element()
}

fn kit_transparent() -> nsh_core::element::Rgba {
    nsh_core::element::Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    }
}

/// 紧凑工具按钮（28 px 高，图标 14 px + 文本 12 px）。
pub fn action_button(
    label: impl Into<SharedString>,
    icon: Option<&'static str>,
    t: &Theme,
) -> ButtonElement {
    let label: SharedString = label.into();
    let hover = t.accent;
    let press = t.secondary;
    let mut button = nsh_base::button()
        .h(px(28.))
        .px(px(8.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(tokens::SPACE_XS))
        .rounded(px(tokens::RADIUS_SM))
        .bg(kit_transparent())
        .text_size(px(tokens::FONT_SMALL))
        .text_color(t.foreground)
        .hover(move |s| s.bg(hover))
        .active(move |s| s.bg(press))
        .transition_colors()
        .duration(motion::duration(motion::FAST_MS));
    if let Some(icon) = icon {
        button = button.child(icons::icon(icon, tokens::ICON_SM, t.muted_foreground));
    }
    button.child(text(label))
}

/// 强调主按钮（28 px 高）。
pub fn primary_action(
    label: impl Into<SharedString>,
    icon: Option<&'static str>,
    t: &Theme,
) -> ButtonElement {
    let label: SharedString = label.into();
    let mut button = nsh_base::button()
        .h(px(28.))
        .px(px(10.))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(tokens::SPACE_XS))
        .rounded(px(tokens::RADIUS_SM))
        .border_1()
        .border_color(t.primary)
        .bg(t.primary)
        .text_size(px(tokens::FONT_SMALL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.primary_foreground)
        .hover(move |s| s.opacity(0.92))
        .active(move |s| s.opacity(0.84))
        .transition_colors()
        .duration(motion::duration(motion::FAST_MS));
    if let Some(icon) = icon {
        button = button.child(icons::icon(icon, tokens::ICON_SM, t.primary_foreground));
    }
    button.child(text(label))
}

/// 工作区工具栏容器（40 px 高）。
pub fn toolbar() -> nsh_core::element::View {
    let t = theme::theme();
    view()
        .h(px(40.))
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_XS))
        .px(px(tokens::SPACE_LG))
        .border_b_1()
        .border_b_color(t.border)
}

/// 底部状态栏（26 px 高，等宽数字）。
pub fn status_bar(left: String, right: String, t: &Theme) -> AnyElement {
    view()
        .h(px(26.))
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(tokens::SPACE_MD))
        .px(px(tokens::SPACE_LG))
        .border_t_1()
        .border_t_color(t.border)
        .bg(t.card)
        .child(
            text(left)
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(t.muted_foreground)
                .font_family(crate::state::font_mono_family())
                .truncate(),
        )
        .child(
            text(right)
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(t.muted_foreground)
                .font_family(crate::state::font_mono_family())
                .truncate(),
        )
        .into_element()
}

/// 文件选择过滤器的分组标签。
pub fn filter_name(extensions: &[&'static str]) -> String {
    match extensions {
        ["md", "markdown"] => "Markdown".to_owned(),
        ["pdf"] => "PDF".to_owned(),
        ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"] => "Image".to_owned(),
        [one] => one.to_ascii_uppercase(),
        _ => "File".to_owned(),
    }
}
