//! UI 模块：壳层、页面与浮层。
//!
//! 所有渲染函数只读 `&QraftApp`，交互通过 `on_press*` 改状态；主题与 kit
//! 每帧派生后以引用传入，避免全局可变主题。

pub mod about;
pub mod about_data;
pub mod about_deps;
pub mod documents;
pub mod editor_close;
pub mod editor_history;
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

/// 浮层表面在标题栏下方区域内的最大高度：扣除 32px 自绘标题栏与上下各 16px 留白，
/// 避免窗口高度较小时浮层盖住标题栏与窗控。
pub fn overlay_max_height(window_height: f32) -> f32 {
    (window_height - TITLEBAR_HEIGHT - 32.0).max(0.0)
}

use std::sync::atomic::{AtomicI32, Ordering};

static FONT_WEIGHT_DELTA: AtomicI32 = AtomicI32::new(0);

/// 字重档位 → 相对常规 400 的全局偏移（light −100 / regular 0 / medium +100 /
/// semibold +200 / bold +300）；`text_style` 在重建时应用并夹取到 300–800。
pub fn set_font_weight(weight: &str) {
    let delta = match weight {
        "light" => -100,
        "medium" => 100,
        "semibold" => 200,
        "bold" => 300,
        _ => 0,
    };
    FONT_WEIGHT_DELTA.store(delta, Ordering::Relaxed);
}

fn text_style(size: f32, weight: f32, line_height: f32) -> TextStyle {
    let delta = FONT_WEIGHT_DELTA.load(Ordering::Relaxed) as f32;
    let weight = (weight + delta).clamp(300.0, 800.0);
    TextStyle::new(size, weight).lh(line_height)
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
        .padding(10.0, 6.0)
        .font(small())
        .max_width(Some(396.0))
        .gap(6.0)
        .on_focus(true)
}

/// Linear 排版层级：page-title 26 medium / -0.4 tracking；title 15 semibold；
/// body 15 regular 行距 +5；meta 12–13 medium；code 11 mono（仅 ASCII）。
pub fn hero() -> TextStyle {
    text_style(26.0, 500.0, 32.0).tracking(-0.4)
}
/// 一屏一个的大数字：40–44 medium + 表格数字。
#[allow(dead_code)]
pub fn stat() -> TextStyle {
    text_style(42.0, 500.0, 48.0).features("'tnum' 1")
}
pub fn h2() -> TextStyle {
    text_style(15.0, 600.0, 20.0)
}
pub fn title() -> TextStyle {
    text_style(15.0, 600.0, 20.0)
}
pub fn body() -> TextStyle {
    text_style(15.0, 400.0, 20.0)
}
/// 列表行副标题：14 regular · 行距 +5。
pub fn subtitle() -> TextStyle {
    text_style(14.0, 400.0, 19.0)
}
pub fn body_medium() -> TextStyle {
    text_style(15.0, 500.0, 20.0)
}
pub fn label() -> TextStyle {
    text_style(13.0, 500.0, 18.0)
}
pub fn small() -> TextStyle {
    text_style(12.0, 400.0, 16.0)
}
pub fn small_medium() -> TextStyle {
    text_style(12.0, 500.0, 16.0)
}
/// SF Mono 11：只用于纯 ASCII 编号、轴刻度与短标识。
pub fn code() -> TextStyle {
    text_style(11.0, 400.0, 16.0).mono()
}

/// 图标元素。
pub fn glyph(icon: &'static Icon, size: f32, color: Color) -> El {
    rune::icon(icon, size).color(color)
}

/// 页面头部：32px 图标盒 + 26pt 页标题 + 一行副标题（历史 / 扩展等独立页面共用）。
pub fn page_header(icon: &'static Icon, title: &str, subtitle: &str, theme: &Theme) -> El {
    rune::row()
        .items_center()
        .gap(12.0)
        .child(icon_box(icon, 32.0, 16.0, theme.surface_2, theme.ink_2))
        .child(
            rune::col()
                .gap(2.0)
                .child(
                    rune::text(title.to_string())
                        .font(hero())
                        .color(theme.foreground),
                )
                .child(
                    rune::text(subtitle.to_string())
                        .font(body())
                        .color(theme.muted_foreground),
                ),
        )
}

/// 图标盒（32/36 尺寸，圆角，淡色底）。
pub fn icon_box(icon: &'static Icon, size: f32, glyph_size: f32, bg: Color, fg: Color) -> El {
    rune::el()
        .size(size, size)
        .radius(7.0)
        .center()
        .fill(bg)
        .child(glyph(icon, glyph_size, fg))
}

/// 数据面板：surface-1、14pt 圆角、7% 发丝描边；扁平无投影。
pub fn card(theme: &Theme, _radius: f32) -> El {
    rune::col()
        .radius(14.0)
        .fill(theme.card)
        .border(1.0, theme.border)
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
        .h(20.0)
        .px(5.0)
        .center()
        .radius(6.0)
        .fill(theme.secondary)
        .border(1.0, theme.border)
        .child(
            rune::text(label.to_string())
                .font(code())
                .color(theme.muted_foreground),
        )
}

/// 列表/按钮的 hover 填充：取主题 hover token（亮暗自动反转，避免亮色下硬编码白色失效）。
pub fn hover_fill(theme: &Theme) -> Color {
    theme.accent
}

/// 列表/按钮的按压填充：亮色用墨色、暗色用白色，强度略高于 hover。
pub fn press_fill(theme: &Theme) -> Color {
    theme
        .foreground
        .alpha(if theme.light { 0.10 } else { 0.12 })
}

/// 激活/选中行的高亮底色：与侧栏选中态同源（亮色 8% 墨色、暗色 8% 白色）。
pub fn active_fill(theme: &Theme) -> Color {
    theme.sidebar_accent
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

/// 统一的浮层遮罩：亮色 28% / 暗色 45%，与主题 kit 的 scrim 同口径。
pub fn scrim(theme: &Theme) -> Color {
    Color::BLACK.alpha(if theme.light { 0.28 } else { 0.45 })
}

#[cfg(test)]
mod tests {
    use super::{active_fill, hover_fill, press_fill, scroll_style};
    use crate::theme::{PaletteId, Theme};

    #[test]
    fn scroll_style_matches_qraft_css_metrics() {
        let theme = Theme::build(PaletteId::Daylight, false, None);
        let style = scroll_style(&theme.kit(), &theme);
        // Qraft globals.css: 10px strip, 6px thumb (2px clear border), 28px minimum.
        assert_eq!(style.strip(), 10.0);
    }

    #[test]
    fn interaction_fills_follow_theme_in_light_and_dark() {
        let light = Theme::build(PaletteId::Daylight, false, None);
        let dark = Theme::build(PaletteId::Obsidian, true, None);
        assert_eq!(hover_fill(&light), light.accent);
        assert_eq!(active_fill(&light), light.sidebar_accent);
        assert_eq!(active_fill(&dark), dark.sidebar_accent);
        // Light active fill must not be the old hard-coded white overlay.
        assert_ne!(
            active_fill(&light),
            rune::Color::WHITE.alpha(0.08),
            "light active row should use theme ink, not white fill"
        );
        assert_ne!(press_fill(&light), press_fill(&dark));
    }
}
