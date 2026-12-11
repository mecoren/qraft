//! 交互状态辅助：键盘焦点环、Tab 移动与 Enter/Space 激活。
//!
//! 与 Argus `frontend/widgets.rs` 的 `focus_ring` 同构：焦点环是绝对定位的
//! 子元素，外扩 3px、2px 描边，不参与布局也不改变命中盒。自定义点击区
//! （工具卡、主题卡等）必须同时提供 `track_focus`、Tab 移动与 Enter/Space
//! 激活，鼠标悬停/按下另由 `.hover()` / `.active()` 表达。

use gpui::{Context, Div, Hsla, KeyDownEvent, Styled, Window, div, px};

/// 焦点环：相对元素外扩 3px 的 2px 描边，圆角比元素大 3px。
///
/// 调用方元素必须是 `relative`，且仅在焦点句柄 `is_focused(window)` 时挂载。
pub fn focus_ring(color: Hsla, radius: f32) -> Div {
    div()
        .absolute()
        .top(px(-3.))
        .left(px(-3.))
        .right(px(-3.))
        .bottom(px(-3.))
        .rounded(px(radius + 3.))
        .border_2()
        .border_color(color)
}

/// 裁剪容器（如带光晕的卡片）内的焦点环：贴住元素内沿，2px 描边。
pub fn focus_ring_inside(color: Hsla, radius: f32) -> Div {
    div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .bottom_0()
        .rounded(px(radius))
        .border_2()
        .border_color(color)
}

/// 行内 Tab / Shift+Tab：在可聚焦元素之间移动（原生按钮的浏览器语义）。
///
/// 返回 `true` 表示事件已处理，调用方应停止后续按键匹配。
pub fn handle_tab<T>(event: &KeyDownEvent, window: &mut Window, cx: &mut Context<T>) -> bool {
    if event.keystroke.key != "tab" {
        return false;
    }
    if event.keystroke.modifiers.shift {
        window.focus_prev(cx);
    } else {
        window.focus_next(cx);
    }
    true
}

/// Enter / Space 激活当前焦点元素（与原生按钮一致）。
pub fn is_activate_key(event: &KeyDownEvent) -> bool {
    matches!(event.keystroke.key.as_str(), "enter" | "space")
}
