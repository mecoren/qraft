//! Qraft GPUI 壳入口。
//!
//! 启动顺序（与 Tauri 壳的 `main` 对齐）：
//! 日志 → 数据目录 → 单实例 → 主题/i18n → `application().run` → `open_window`。
//! 单实例与数据目录在 M0 先留占位，M1/M8 接入真实实现。

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// 测试里允许 unwrap/expect/panic：断言失败就该中止用例；生产代码仍受
// workspace 的 warn 约束。
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

#[cfg(windows)]
mod boot;
#[cfg(windows)]
mod catalog;
#[cfg(windows)]
mod i18n;
#[cfg(windows)]
mod state;
#[cfg(windows)]
mod theme;
#[cfg(windows)]
mod ui;

#[cfg(windows)]
fn main() {
    boot::logging::init();

    match boot::data_dir::AppData::init() {
        Ok(data) => {
            tracing::info!(
                config = %data.config_path().display(),
                history = %data.history_path().display(),
                "qraft data paths ready"
            );
        }
        Err(error) => tracing::warn!(?error, "failed to prepare data directories"),
    }

    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(|cx| {
            gpui::init(cx);
            apply_theme_mode(cx);

            if let Err(error) = boot::window::open_main_window(cx) {
                tracing::error!(?error, "failed to open main window");
                cx.quit();
            }
        });
}

/// M0 的亮/暗证据开关；M1 接入 config.json + prefs.json 后由设置页驱动。
#[cfg(windows)]
fn apply_theme_mode(cx: &mut gpui::App) {
    let mode = match std::env::var("QRAFT_GPUI_THEME").as_deref() {
        Ok("dark") => gpui::component::ThemeMode::Dark,
        // gpui-component 0.11 只有 Light/Dark；system 在 M1 由窗口外观事件解析。
        _ => gpui::component::ThemeMode::Light,
    };
    gpui::component::Theme::change(mode, None, cx);
}

/// 非 Windows 平台 stub：M8 再按平台补真实后端。此处保证 workspace 与 CI
/// 在 Linux/macOS 上可编译，不链接 GPUI/Vulkan。
#[cfg(not(windows))]
fn main() {
    eprintln!("qraft-gpui: Windows-first build; this platform is a stub until M8.");
}
