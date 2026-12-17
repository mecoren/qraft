//! nsh Kit 自绘控件层：只依赖 `nsh-core` 元素与 `nsh-base` 无外观行为底座，
//! 外观取 Qraft 主题令牌（与 GPUI / Tauri 同值），不引入第三方 UI 库。

#![allow(dead_code)]

use std::rc::Rc;

use nsh_base::ButtonElement;
use nsh_core::{
    Checked,
    element::{Input, Rgba, input},
    geometry::px,
    prelude::*,
};

use crate::icons;
use crate::theme::{self, Theme};
use crate::tokens;

/// 当前主题快捷方式。
pub fn theme_now() -> Theme {
    theme::theme()
}

/// 透明背景。
pub fn transparent() -> Rgba {
    Rgba {
        r: 0.0,
        g: 0.0,
        b: 0.0,
        a: 0.0,
    }
}

/// 次级按钮（默认）：控件底 + 细描边。
pub fn button() -> ButtonElement {
    let t = theme_now();
    let hover_bg = t.secondary_hover();
    let press_bg = t.border;
    nsh_base::button()
        .h(px(tokens::CONTROL_HEIGHT))
        .px(px(tokens::SPACE_LG))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(tokens::SPACE_SM))
        .rounded(px(tokens::RADIUS_SM))
        .border_1()
        .border_color(t.border)
        .bg(t.secondary)
        .text_size(px(tokens::FONT_SMALL))
        .font_weight(FontWeight::MEDIUM)
        .text_color(t.secondary_foreground)
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(press_bg))
        .transition_colors()
        .duration(crate::motion::duration(crate::motion::FAST_MS))
}

/// 主按钮：强调色实底。
pub fn primary_button() -> ButtonElement {
    let t = theme_now();
    nsh_base::button()
        .h(px(tokens::CONTROL_HEIGHT))
        .px(px(tokens::SPACE_LG))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(tokens::SPACE_SM))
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
        .duration(crate::motion::duration(crate::motion::FAST_MS))
}

/// 幽灵按钮：透明底，仅 hover / press 反馈。
pub fn ghost_button() -> ButtonElement {
    let t = theme_now();
    let hover_bg = t.muted;
    let press_bg = t.border;
    nsh_base::button()
        .h(px(tokens::CONTROL_HEIGHT))
        .px(px(tokens::SPACE_MD))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(tokens::SPACE_SM))
        .rounded(px(tokens::RADIUS_SM))
        .bg(transparent())
        .text_size(px(tokens::FONT_SMALL))
        .text_color(t.foreground)
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(press_bg))
        .transition_colors()
        .duration(crate::motion::duration(crate::motion::FAST_MS))
}

/// 28×28 图标按钮。
pub fn icon_button(label: impl Into<SharedString>, icon: &'static str) -> ButtonElement {
    let t = theme_now();
    let label = label.into();
    let hover_bg = t.muted;
    let press_bg = t.border;
    nsh_base::button()
        .w(px(tokens::TOOLBAR_ACTION_SIZE))
        .h(px(tokens::TOOLBAR_ACTION_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(tokens::RADIUS_SM))
        .bg(transparent())
        .accessibility_label(label)
        .hover(move |s| s.bg(hover_bg))
        .active(move |s| s.bg(press_bg))
        .transition_colors()
        .duration(crate::motion::duration(crate::motion::FAST_MS))
        .child(icons::adaptive(icon, tokens::ICON_MD, || {
            theme::theme().muted_foreground
        }))
}

/// 单行输入框（32 px，契合 Qraft 控件高度）。
pub fn text_field() -> Input {
    let t = theme_now();
    input()
        .h(px(tokens::CONTROL_HEIGHT))
        .px(px(10.))
        .rounded(px(tokens::RADIUS_SM))
        .border_1()
        .border_color(t.input)
        .bg(t.card)
        .text_size(px(tokens::FONT_SMALL))
        .text_color(t.foreground)
        .placeholder_color(t.muted_foreground)
        .caret_color(t.primary)
}

/// 紧凑输入框（28 px，配置栏 / 设置页密度）。
pub fn small_text_field() -> Input {
    text_field().h(px(28.))
}

/// 多行输入 / 输出编辑器（等宽，等宽数字，适合编码与文本工具）。
pub fn code_area() -> Input {
    let t = theme_now();
    input()
        .multiline(true)
        .w_full()
        .min_h(px(120.))
        .p(px(10.))
        .rounded(px(tokens::RADIUS_SM))
        .border_1()
        .border_color(t.input)
        .bg(t.card)
        .font_family(crate::state::font_mono_family())
        .text_size(px(tokens::FONT_SMALL))
        .text_color(t.foreground)
        .placeholder_color(t.muted_foreground)
        .caret_color(t.primary)
}

/// 只读多行输出（仍可选中 / 复制）。
pub fn output_area() -> Input {
    code_area().readonly(true)
}

/// 卡片面（圆角 12，与 Tauri `rounded-xl` 工具外壳一致）。
pub fn card() -> nsh_core::element::View {
    let t = theme_now();
    view()
        .flex()
        .flex_col()
        .rounded(px(tokens::RADIUS_LG))
        .border_1()
        .border_color(t.border)
        .bg(t.card)
        .overflow_hidden()
}

/// 内层小卡片（圆角 8）。
pub fn sub_card() -> nsh_core::element::View {
    let t = theme_now();
    view()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_MD))
        .p(px(tokens::SPACE_LG))
        .rounded(px(tokens::RADIUS_MD))
        .border_1()
        .border_color(t.border)
        .bg(t.card)
}

/// 弹层卡片（圆角 12，阴影，最大宽高）。
pub fn dialog_card(width: f32) -> nsh_core::element::View {
    let t = theme_now();
    view()
        .w(px(width))
        .max_w(percentage(0.92))
        .max_h(percentage(0.88))
        .flex()
        .flex_col()
        .rounded(px(tokens::RADIUS_LG))
        .border_1()
        .border_color(t.border)
        .bg(t.popover)
        .overflow_hidden()
        .shadow_2xl()
}

/// 1px 分隔线。
pub fn divider() -> impl IntoElement {
    let t = theme_now();
    view().h(px(1.)).w_full().flex_shrink_0().bg(t.border)
}

/// 小标题（14 px semibold）。
pub fn section_title(title: impl Into<SharedString>) -> impl IntoElement {
    let t = theme_now();
    text(title.into())
        .text_size(px(tokens::FONT_SUBTITLE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.foreground)
}

/// 胶囊标签变体。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BadgeVariant {
    #[default]
    Default,
    Primary,
    Secondary,
    Destructive,
}

/// 胶囊标签。
pub fn badge(label: impl Into<SharedString>, variant: BadgeVariant) -> impl IntoElement {
    let t = theme_now();
    let (bg, fg) = match variant {
        BadgeVariant::Default => (t.muted, t.muted_foreground),
        BadgeVariant::Primary => (theme::mix(t.card, t.primary, 0.14), t.primary),
        BadgeVariant::Secondary => (t.secondary, t.secondary_foreground),
        BadgeVariant::Destructive => (theme::mix(t.card, t.destructive, 0.14), t.destructive),
    };
    view()
        .h(px(20.))
        .px(px(7.))
        .flex()
        .items_center()
        .rounded(px(tokens::RADIUS_PILL))
        .bg(bg)
        .text_color(fg)
        .text_size(px(tokens::FONT_CAPTION))
        .font_weight(FontWeight::MEDIUM)
        .child(text(label.into()))
}

/// 开关控件（40×22 轨道 + 16 px 滑块，167 ms）。
pub fn switch(
    checked: bool,
    label: impl Into<SharedString>,
    on_change: impl Fn(bool) + 'static,
) -> impl IntoElement {
    let t = theme_now();
    let label = label.into();
    let handle = Rc::new(on_change);
    let press = handle.clone();
    view()
        .accessible(true)
        .w(px(40.))
        .h(px(22.))
        .p(px(3.))
        .flex()
        .items_center()
        .rounded(px(tokens::RADIUS_PILL))
        .bg(if checked { t.primary } else { t.border })
        .role(AccessibilityRole::Switch)
        .label(label)
        .accessibility_state(move || AccessibilityState {
            checked: Some(if checked {
                Checked::True
            } else {
                Checked::False
            }),
            ..AccessibilityState::default()
        })
        .transition_colors()
        .duration(crate::motion::duration(crate::motion::FAST_MS))
        .on_press(move || press(!checked))
        .child(
            view()
                .w(px(16.))
                .h(px(16.))
                .rounded(px(tokens::RADIUS_PILL))
                .bg(Rgba {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 1.0,
                })
                .shadow_sm()
                .ml(px(if checked { 18. } else { 0. })),
        )
}

/// 设置页偏好行：标题 + 说明 + 右侧控件。
pub fn preference_row(
    title: &'static str,
    summary: Option<&'static str>,
    control: impl IntoElement,
) -> impl IntoElement {
    let t = theme_now();
    let mut labels = view()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            text(title)
                .text_size(px(tokens::FONT_SMALL))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.foreground),
        );
    if let Some(summary) = summary {
        labels = labels.child(
            text(summary)
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(t.muted_foreground),
        );
    }
    view()
        .w_full()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(tokens::SPACE_LG))
        .py(px(tokens::SPACE_MD))
        .px(px(tokens::SPACE_MD))
        .rounded(px(tokens::RADIUS_SM))
        .child(labels)
        .child(control)
}

/// 分段控件（二选一 / 多选一切换；对齐 AGENTS 的 ConfigRow 分段标准）。
pub fn segmented(
    options: &[(&'static str, &'static str)],
    selected: &str,
    on_select: impl Fn(&'static str) + 'static,
) -> impl IntoElement {
    let t = theme_now();
    let callback = Rc::new(on_select);
    let selected = selected.to_owned();
    let mut row = view()
        .h(px(tokens::CONTROL_HEIGHT))
        .p(px(2.))
        .flex()
        .items_center()
        .gap(px(2.))
        .rounded(px(tokens::RADIUS_SM))
        .border_1()
        .border_color(t.border)
        .bg(t.muted);
    for (value, label) in options {
        let active = *value == selected.as_str();
        let callback = callback.clone();
        let value = *value;
        row = row.child(
            nsh_base::button()
                .h(px(26.))
                .px(px(10.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(tokens::RADIUS_XS))
                .bg(if active { t.card } else { transparent() })
                .text_size(px(tokens::FONT_SMALL))
                .font_weight(if active {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(if active {
                    t.foreground
                } else {
                    t.muted_foreground
                })
                .hover(move |s| s.bg(t.card))
                .on_press(move || callback(value))
                .child(text(*label)),
        );
    }
    row
}

/// 空态：水平 + 垂直双向居中（普通 div + flex，避免 ScrollArea 高度塌缩）。
pub fn empty_state(
    icon: &'static str,
    title: impl Into<SharedString>,
    hint: Option<String>,
) -> impl IntoElement {
    let t = theme_now();
    let mut content = view()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(tokens::SPACE_MD))
        .child(icons::adaptive(icon, 32., || {
            theme::theme().muted_foreground
        }))
        .child(
            text(title.into())
                .text_size(px(tokens::FONT_BODY))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.foreground),
        );
    if let Some(hint) = hint {
        content = content.child(
            text(hint)
                .text_size(px(tokens::FONT_SMALL))
                .text_color(t.muted_foreground),
        );
    }
    view()
        .min_h_0()
        .flex_1()
        .w_full()
        .flex()
        .items_center()
        .justify_center()
        .p(px(tokens::SPACE_XXL))
        .child(content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transparent_has_zero_alpha() {
        assert_eq!(transparent().a, 0.0);
    }
}
