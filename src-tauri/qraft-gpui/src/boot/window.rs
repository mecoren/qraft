//! 主窗口创建。
//!
//! 1200×800、最小 800×600、居中；隐藏系统标题栏并用 32px 自绘标题栏。
//! Windows 11 上使用 Mica 背景，其余平台回退不透明背景（GPUI 平台层自动处理）。

use anyhow::Result;
use gpui::{
    App, AppContext, Bounds, TitlebarOptions, WindowBackgroundAppearance, WindowBounds, WindowKind,
    WindowOptions, px, size,
};

use crate::ui::shell::QraftShell;

/// Qraft 主窗口默认尺寸（与 `tauri.conf.json` 的 main window 对齐）。
const WINDOW_WIDTH: f32 = 1200.;
const WINDOW_HEIGHT: f32 = 800.;
const MIN_WIDTH: f32 = 800.;
const MIN_HEIGHT: f32 = 600.;

/// 打开主窗口；失败时由调用方记录并退出。
///
/// # Errors
///
/// 平台窗口创建失败时返回底层错误。
pub fn open_main_window(cx: &mut App) -> Result<()> {
    let bounds = Bounds::centered(None, size(px(WINDOW_WIDTH), px(WINDOW_HEIGHT)), cx);

    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: Some("Qraft".into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        // 自定义标题栏拖拽由 `WindowControlArea::Drag` 承担；macOS 需要 AppKit
        // 知道标题栏归应用所有，否则双击最大化会执行两次。
        app_owns_titlebar_drag: true,
        window_background: WindowBackgroundAppearance::MicaBackdrop,
        window_min_size: Some(size(px(MIN_WIDTH), px(MIN_HEIGHT))),
        kind: WindowKind::Normal,
        ..Default::default()
    };

    gpui::open_window(options, cx, |_, cx| cx.new(QraftShell::new))?;
    Ok(())
}
