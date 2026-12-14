//! UI 模块：壳层、页面与浮层。
//!
//! 所有渲染函数只读 `&QraftApp`，交互通过 `on_press*` 改状态；主题与 kit
//! 每帧派生后以引用传入，避免全局可变主题。

pub mod about;
pub mod about_data;
pub mod documents;
pub mod editor_close;
pub mod editor_large;
pub mod extensions;
pub mod history;
pub mod palette;
pub mod search;
pub mod settings;
pub mod sidebar;
pub mod titlebar;
pub mod toast;
pub mod tool_panel;
pub mod tree_dialog;
pub mod update_modal;
pub mod welcome;

use std::sync::atomic::{AtomicU16, Ordering};

use rune::{Color, El, Icon, Spring, TextStyle};

use crate::theme::Theme;

/// 标题栏高度（与 Tauri/GPUI 版一致）。
pub const TITLEBAR_HEIGHT: f32 = 32.0;
/// 侧栏展开宽度。
pub const SIDEBAR_WIDTH: f32 = 224.0;
/// 侧栏折叠宽度。
pub const SIDEBAR_COLLAPSED: f32 = 56.0;
/// 侧栏行高。
pub const ROW_HEIGHT: f32 = 32.0;
/// Windows 窗控宽度（rune 自绘）。
pub const CAPTION_WIDTH: f32 = 46.0;
/// 三段窗控总宽。
pub const CAPTION_INSET: f32 = CAPTION_WIDTH * 3.0;

/// 全局字重档位（300–700），由 `QraftApp::prefs.font_weight` 每帧同步。
static FONT_WEIGHT: AtomicU16 = AtomicU16::new(400);

/// 设置界面字重；映射到 `TextStyle` 的基准偏移。
pub fn set_font_weight(weight: &str) {
    let value = match weight {
        "light" => 300,
        "medium" => 500,
        "semibold" => 600,
        "bold" => 700,
        _ => 400,
    };
    FONT_WEIGHT.store(value, Ordering::Relaxed);
}

fn weighted(base: f32) -> f32 {
    let target = f32::from(FONT_WEIGHT.load(Ordering::Relaxed));
    (base + target - 400.0).clamp(200.0, 900.0)
}

fn text_style(size: f32, weight: f32, line_height: f32) -> TextStyle {
    TextStyle::new(size, weighted(weight)).lh(line_height)
}

/// 全局悬浮提示外观：与 Tauri `TooltipContent`（实心 `bg-popover` / `border` /
/// 6px 圆角 / 12×6 内边距 / 12px 字号）及 GPUI `tooltip()`（420px 换行、
/// 6px 间距）同口径；阴影与动画维持 Argus 的「hover 面无阴影、无动画」。
///
/// `max_width` 约束文本内容宽，外框再加左右各 12px 内边距，所以取 396 让
/// 可见提示框整体在 420px 处换行（GPUI `max_w` 是含内边距的外框口径）。
pub fn help_look(theme: &Theme) -> rune::HelpLook {
    rune::HelpLook::system(!theme.light)
        .fill(theme.popover)
        .ink(theme.foreground)
        .ring(1.0, theme.border)
        .radius(6.0)
        .padding(12.0, 6.0)
        .font(TextStyle::new(12.0, 400.0).lh(16.0))
        .max_width(Some(396.0))
        .gap(6.0)
        .on_focus(true)
}

/// 常用字号/字重（与 Tauri Tailwind 档位对齐）；字重跟随设置偏移。
pub fn hero() -> TextStyle {
    text_style(26.0, 700.0, 36.4)
}
pub fn h2() -> TextStyle {
    text_style(16.0, 600.0, 22.4)
}
pub fn title() -> TextStyle {
    text_style(14.0, 600.0, 19.6)
}
pub fn body() -> TextStyle {
    text_style(13.0, 400.0, 18.2)
}
pub fn body_medium() -> TextStyle {
    text_style(13.0, 500.0, 18.2)
}
pub fn label() -> TextStyle {
    text_style(12.0, 500.0, 16.8)
}
pub fn small() -> TextStyle {
    text_style(11.5, 400.0, 16.1)
}
pub fn small_medium() -> TextStyle {
    text_style(11.5, 500.0, 16.1)
}

/// 图标元素。
pub fn glyph(icon: &'static Icon, size: f32, color: Color) -> El {
    rune::icon(icon, size).color(color)
}

/// 图标盒（32/36 尺寸，圆角，淡色底）。
pub fn icon_box(icon: &'static Icon, size: f32, glyph_size: f32, bg: Color, fg: Color) -> El {
    rune::el()
        .size(size, size)
        .radius(size * 0.24)
        .center()
        .fill(bg)
        .child(glyph(icon, glyph_size, fg))
}

/// 卡片表面：填充、1px 边框、圆角与 `--shadow-card`。
pub fn card(theme: &Theme, radius: f32) -> El {
    let mut el = rune::col()
        .radius(radius)
        .fill(theme.card)
        .border(1.0, theme.border);
    for shadow in theme.card_shadow() {
        el = el.box_shadow(shadow);
    }
    el
}

/// 普通可交互行的 hover/press 反馈（不改变布局）。
pub fn interactive_row(el: El, theme: &Theme, radius: f32) -> El {
    el.radius(radius)
        .hover(theme.foreground.alpha(0.05))
        .press(theme.foreground.alpha(0.09))
        .hover_motion(Spring::new(0.12, 0.0), Spring::new(0.16, 0.0))
}

/// 只读键帽。
pub fn keycap(label: &str, theme: &Theme) -> El {
    rune::el()
        .h(18.0)
        .px(5.0)
        .center()
        .radius(4.0)
        .fill(theme.muted)
        .border(1.0, theme.border)
        .child(
            rune::text(label.to_string())
                .font(TextStyle::new(10.5, 500.0))
                .color(theme.muted_foreground),
        )
}

/// 工具/页面是否处于激活态的高亮底色。
pub fn active_fill(theme: &Theme) -> Color {
    theme.primary.alpha(if theme.light { 0.1 } else { 0.16 })
}

/// 统一滚动条：Qraft CSS 口径（10px 槽 / 6px 拇指 / 2px 透明边框 / 最短 28px），
/// 颜色三态取自主题（12% / 20% / 27% 前景色）。Qraft 的拇指宽度恒定、只变色，
/// 与 Argus 的悬浮加宽不同，这里跟随 Qraft。
pub fn scroll_style(kit: &rune_kit::Kit, theme: &Theme) -> rune_kit::ScrollBarStyle {
    rune_kit::ScrollBarStyle::from_kit(kit)
        .webkit_parts(10.0, 2.0, 0.0)
        .always_visible()
        .min_thumb(28.0)
        .thumb(theme.scrollbar_slider)
        .thumb_hover(theme.foreground.alpha(0.2))
        .thumb_press(theme.foreground.alpha(0.27))
}

/// 统一的浮层遮罩。
pub fn scrim(theme: &Theme) -> Color {
    Color::BLACK.alpha(if theme.light { 0.28 } else { 0.45 })
}

#[cfg(test)]
mod tests {
    use super::scroll_style;
    use crate::theme::{PaletteId, Theme};

    #[test]
    fn scroll_style_matches_qraft_css_metrics() {
        let theme = Theme::build(PaletteId::Daylight, false, None);
        let style = scroll_style(&theme.kit(), &theme);
        // Qraft globals.css: 10px strip, 6px thumb (2px clear border), 28px minimum.
        assert_eq!(style.strip(), 10.0);
    }
}
