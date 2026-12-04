//! 工具配置栏标准件（`ConfigSection` / `ConfigRow`）。
//!
//! 与仓库前端约定一致：左侧 96px caption 微标签列，右侧控件列占满并允许
//! 换行；行级说明通过 caption 的原生 title 浮层展示（M2 的全局限定浮层）。

use gpui::component::ActiveTheme;
use gpui::{
    AnyElement, App, Hsla, InteractiveElement, IntoElement, ParentElement, Styled, div, px,
};

/// 配置区容器：顶部一行「配置」+ 右侧说明，下面是若干 `config_row`。
pub fn config_section(
    header_hint: &'static str,
    rows: Vec<AnyElement>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let mut container = div()
        .id("tool-config-section")
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .px(px(12.))
        .py(px(8.))
        .border_b_1()
        .border_color(theme.border);

    if !header_hint.is_empty() {
        container = container.child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .h(px(22.))
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child("配置")
                .child(header_hint),
        );
    }

    container.children(rows)
}

/// 单行配置：caption（96px）+ 控件列。
pub fn config_row(
    caption: &'static str,
    caption_hint: Option<&'static str>,
    control: AnyElement,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let caption_color = theme.muted_foreground;
    // captionHint 在 M2 接入全局 title 浮层；M3 先只渲染 caption，避免挤压控件列。
    let _ = caption_hint;
    let label = div()
        .w(px(96.))
        .flex_shrink_0()
        .h(px(20.))
        .text_size(px(11.))
        .text_color(caption_color)
        .child(caption);

    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(12.))
        .gap_y(px(6.))
        .child(label)
        .child(
            div()
                .flex_1()
                .min_w(px(120.))
                .flex()
                .items_center()
                .gap(px(6.))
                .child(control),
        )
        .into_any_element()
}

/// 错误条：破坏性边框 + 可换行文本。
pub fn error_banner(message: &str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .id("tool-error-banner")
        .mx(px(12.))
        .my(px(6.))
        .p(px(8.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.danger)
        .text_size(px(11.))
        .text_color(theme.danger)
        .child(message.to_string())
        .into_any_element()
}

/// 面板标题栏（26px），与证书解码器等结果面板同构。
pub fn pane_header(
    title: String,
    actions: Vec<AnyElement>,
    border: Hsla,
    background: Hsla,
) -> AnyElement {
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .h(px(26.))
        .px(px(8.))
        .border_b_1()
        .border_color(border)
        .bg(background)
        .child(
            div()
                .min_w_0()
                .flex_1()
                .truncate()
                .text_size(px(11.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(title),
        )
        .children(actions)
        .into_any_element()
}
