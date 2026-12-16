//! 设计令牌：Qraft 前端 / GPUI / Argus 共用几何，不在页面硬编码控件尺寸。
//!
//! 布局值来自 `apps/desktop/src/styles/globals.css` 与 GPUI `ui/{shell,titlebar,sidebar}`；
//! 交互 / 动效节拍来自 Argus `theme.json` 与 `ui/motion.rs`。

#![allow(dead_code)]

// 间距（4px 节奏）。
pub const SPACE_XXS: f32 = 2.;
pub const SPACE_XS: f32 = 4.;
pub const SPACE_SM: f32 = 6.;
pub const SPACE_MD: f32 = 8.;
pub const SPACE_LG: f32 = 12.;
pub const SPACE_XL: f32 = 16.;
pub const SPACE_XXL: f32 = 24.;
pub const SPACE_XXXL: f32 = 32.;

// 圆角阶梯：4 / 6 / 8 / 12 / 16 / pill。
pub const RADIUS_XS: f32 = 4.;
pub const RADIUS_SM: f32 = 6.;
pub const RADIUS_MD: f32 = 8.;
pub const RADIUS_LG: f32 = 12.;
pub const RADIUS_XL: f32 = 16.;
pub const RADIUS_PILL: f32 = 999.;

// Qraft 壳层几何（与 GPUI 同步）。
pub const WINDOW_DEFAULT_WIDTH: f32 = 1200.;
pub const WINDOW_DEFAULT_HEIGHT: f32 = 800.;
pub const WINDOW_MIN_WIDTH: f32 = 720.;
pub const WINDOW_MIN_HEIGHT: f32 = 480.;
pub const TITLEBAR_HEIGHT: f32 = 32.;
pub const WINDOW_CONTROL_WIDTH: f32 = 46.;
pub const WINDOW_CONTROL_HEIGHT: f32 = 32.;
pub const SIDEBAR_WIDTH: f32 = 224.;
pub const SIDEBAR_COLLAPSED: f32 = 56.;
pub const SIDEBAR_ROW_HEIGHT: f32 = 32.;

// 控件尺寸。
pub const CONTROL_HEIGHT: f32 = 32.;
pub const CONTROL_SMALL: f32 = 24.;
pub const ROW_HEIGHT: f32 = 30.;
pub const HEADER_HEIGHT: f32 = 34.;
pub const TOOLBAR_ACTION_SIZE: f32 = 28.;
pub const TOOL_CARD_HEIGHT: f32 = 72.;
pub const TOOL_CARD_ICON: f32 = 44.;
pub const TOOL_ICON_BOX: f32 = 44.;
pub const MENU_ROW_HEIGHT: f32 = 30.;
pub const MENU_MIN_WIDTH: f32 = 220.;
pub const PALETTE_WIDTH: f32 = 560.;
pub const OVERLAY_MARGIN: f32 = 16.;

// 面板内边距（与 Tauri ToolPanel 一致：px-3 pt-2 pb-3）。
pub const TOOL_PANEL_PX: f32 = 12.;
pub const TOOL_PANEL_PT: f32 = 8.;
pub const TOOL_PANEL_PB: f32 = 12.;

// 字号阶梯。
pub const FONT_MICRO: f32 = 10.;
pub const FONT_CAPTION: f32 = 11.;
pub const FONT_SMALL: f32 = 12.;
pub const FONT_BODY: f32 = 13.;
pub const FONT_SUBTITLE: f32 = 14.;
pub const FONT_TITLE: f32 = 16.;
pub const FONT_PAGE: f32 = 20.;
pub const FONT_HERO: f32 = 26.;
pub const FONT_DISPLAY: f32 = 34.;

// 图标。
pub const ICON_XS: f32 = 12.;
pub const ICON_SM: f32 = 14.;
pub const ICON_MD: f32 = 16.;
pub const ICON_LG: f32 = 20.;
pub const ICON_XL: f32 = 24.;
pub const ICON_HERO: f32 = 40.;

// 字体族（与 GPUI 系统字体栈同源；中文回退由平台处理）。
pub const FONT_SANS_FAMILY: &str = "Segoe UI Variable Text";
pub const FONT_DISPLAY_FAMILY: &str = "Segoe UI Variable Display";
pub const FONT_MONO_FAMILY: &str = "Cascadia Mono";

// 欢迎页网格：`repeat(auto-fill, minmax(220px, 1fr))` 的等价常量。
pub const TOOL_CARD_MIN_WIDTH: f32 = 220.;
pub const TOOL_CARD_GAP: f32 = 12.;
pub const WELCOME_PADDING_X: f32 = 20.;

/// 欢迎页在给定内容宽度下的列数与卡宽（与 GPUI `ui/welcome.rs` 同口径）。
pub fn welcome_grid(content_width: f32) -> (u16, f32) {
    let width = content_width.max(TOOL_CARD_MIN_WIDTH);
    let columns =
        (((width + TOOL_CARD_GAP) / (TOOL_CARD_MIN_WIDTH + TOOL_CARD_GAP)).floor() as u16).max(1);
    let card_width = (width - TOOL_CARD_GAP * f32::from(columns - 1)) / f32::from(columns);
    (columns, card_width)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spacing_is_four_pixel_rhythm() {
        assert_eq!(SPACE_XXL, 6. * SPACE_XS);
    }

    #[test]
    fn welcome_grid_matches_gpui_card_width() {
        let (columns, width) = welcome_grid(936.);
        assert_eq!(columns, 4);
        assert!((width - 225.).abs() < 0.01);
    }

    #[test]
    fn window_geometry_matches_gpui() {
        assert_eq!((WINDOW_DEFAULT_WIDTH, WINDOW_DEFAULT_HEIGHT), (1200., 800.));
        assert_eq!(
            (TITLEBAR_HEIGHT, SIDEBAR_WIDTH, SIDEBAR_COLLAPSED),
            (32., 224., 56.)
        );
    }
}
