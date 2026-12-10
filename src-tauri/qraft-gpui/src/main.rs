//! Qraft GPUI 壳入口。
//!
//! 启动顺序（与 Tauri 壳的 `main` 对齐）：
//! 日志 → 数据目录 → 单实例 → 主题/i18n → `application().run` → `open_window`。

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
// 测试里允许 unwrap/expect/panic：断言失败就该中止用例；生产代码仍受
// workspace 的 warn 约束。
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]

#[cfg(windows)]
mod about;
#[cfg(windows)]
mod assets;
#[cfg(windows)]
mod boot;
#[cfg(windows)]
mod catalog;
#[cfg(windows)]
mod i18n;
#[cfg(windows)]
mod logic;
#[cfg(windows)]
mod platform;
#[cfg(windows)]
mod service;
#[cfg(windows)]
mod state;
#[cfg(windows)]
mod theme;
#[cfg(windows)]
mod ui;

#[cfg(windows)]
fn main() {
    boot::startup::init();
    boot::logging::init();
    boot::startup::mark("logging");
    // 文件关联/命令行：路径在窗口建立前入队，由 QraftShell 首次构造时取走。
    let args: Vec<String> = std::env::args().skip(1).collect();
    boot::pending::push_args(args.clone());

    boot::startup::mark("args");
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

    boot::startup::mark("data-dir");
    // 单实例：已有 GPUI 实例时提示并退出。mutex 用 `-gpui` 后缀，与 Tauri
    // 的 `-sim` 互不干扰（两壳可同时运行）。
    let Some(_instance) = boot::single_instance::SingleInstance::acquire() else {
        // 已有实例：把文件参数转发给它的轮询队列，再聚焦并提示。
        boot::forward::push(&args);
        boot::single_instance::SingleInstance::notify_already_running();
        return;
    };

    boot::startup::mark("single-instance");
    gpui::application()
        .with_assets(assets::QraftAssets)
        .run(|cx| {
            gpui::init(cx);
            ui::root_plugin::install(cx);
            state::actions::init(cx);
            // IME 合成期间拦截按键：GPUI 的 action 分发早于元素 key_down，
            // 拼音字母会误触全局快捷键；上屏后的按键不受影响。
            let _ime_guard = cx.intercept_keystrokes(|_, window, cx| {
                if platform::is_ime_composing(window) {
                    cx.stop_propagation();
                }
            });
            boot::startup::mark("app-init");

            if let Err(error) = boot::window::open_main_window(cx) {
                tracing::error!(?error, "failed to open main window");
                cx.quit();
            }
            boot::startup::mark("window-open");
        });
}

/// 非 Windows 平台 stub：M8 再按平台补真实后端。此处保证 workspace 与 CI
/// 在 Linux/macOS 上可编译，不链接 GPUI/Vulkan。
#[cfg(not(windows))]
fn main() {
    eprintln!("qraft-gpui: Windows-first build; this platform is a stub until M8.");
}
