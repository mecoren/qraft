//! UI 模块：壳层、页面与浮层。
//!
//! 所有渲染函数只读 `&QraftApp`，交互通过 `on_press*` 改状态；主题与 kit
//! 每帧派生后以引用传入，避免全局可变主题。

pub mod about;
pub mod documents;
pub mod extensions;
pub mod history;
pub mod palette;
pub mod search;
pub mod settings;
pub mod sidebar;
pub mod titlebar;
pub mod toast;
pub mod tool_panel;
pub mod welcome;

use rune::{Color, El, Icon, Shadow, Spring, TextStyle};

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

/// 常用字号/字重（与 Tauri Tailwind 档位对齐）。
pub const HERO: TextStyle = TextStyle::new(26.0, 700.0);
pub const H2: TextStyle = TextStyle::new(16.0, 600.0);
pub const TITLE: TextStyle = TextStyle::new(14.0, 600.0);
pub const BODY: TextStyle = TextStyle::new(13.0, 400.0);
pub const BODY_MEDIUM: TextStyle = TextStyle::new(13.0, 500.0);
pub const LABEL: TextStyle = TextStyle::new(12.0, 500.0);
pub const SMALL: TextStyle = TextStyle::new(11.5, 400.0);
pub const SMALL_MEDIUM: TextStyle = TextStyle::new(11.5, 500.0);
pub const NUMBER: TextStyle = TextStyle::new(18.0, 600.0);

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

/// 面板标题（11.5 / 600，muted）。
pub fn section_label(text: &str, theme: &Theme) -> El {
    rune::text(text.to_string())
        .font(SMALL_MEDIUM)
        .color(theme.muted_foreground)
}

/// 带数量的分组标题：图标 + 名称 + 数量。
pub fn group_header(
    icon: &'static Icon,
    label: &str,
    count: usize,
    theme: &Theme,
    accent: Color,
) -> El {
    rune::row()
        .items_center()
        .gap(6.0)
        .child(glyph(icon, 14.0, accent))
        .child(
            rune::text(label.to_string())
                .font(TextStyle::new(12.5, 600.0))
                .color(theme.foreground),
        )
        .child(
            rune::text(count.to_string())
                .font(SMALL)
                .color(theme.muted_foreground),
        )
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

/// 弹层阴影集合。
pub fn toast_shadow() -> Shadow {
    Shadow {
        x: 0.0,
        y: 8.0,
        blur: 24.0,
        spread: 0.0,
        color: Color::BLACK.alpha(0.16),
        inset: false,
    }
}

/// 工具/页面是否处于激活态的高亮底色。
pub fn active_fill(theme: &Theme) -> Color {
    theme.primary.alpha(if theme.light { 0.1 } else { 0.16 })
}

/// 统一的浮层遮罩。
pub fn scrim(theme: &Theme) -> Color {
    Color::BLACK.alpha(if theme.light { 0.28 } else { 0.45 })
}
