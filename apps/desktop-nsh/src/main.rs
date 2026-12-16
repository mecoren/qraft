//! Qraft Native Shell（nsh 0.9）入口。
//!
//! 独立 Cargo workspace；启动顺序与 Tauri / GPUI 对齐：
//! CLI 冒烟 → 偏好 / 主题 / 语言恢复 → nsh `run_app` → 主窗口。

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
// nsh 元素树 / 主题 / 工具逻辑的 pedantic、nursery 风格项不构成缺陷，集中
// 放行；all 与 unwrap/expect/panic 等正确性 lint 仍由 Cargo 配置严格约束。
#![allow(
    clippy::pedantic,
    clippy::nursery,
    clippy::redundant_closure,
    clippy::explicit_counter_loop,
    clippy::semicolon_if_nothing_returned,
    clippy::redundant_closure_for_method_calls
)]

mod catalog;
mod i18n;
mod icons;
mod logic;
mod motion;
mod state;
mod theme;
mod tokens;
mod tools;
mod ui;

use std::io::Write as _;

use nsh_core::{
    desktop::WindowAttributes,
    element::desktop::window,
    geometry::{px, size},
    prelude::*,
};

/// nsh 0.9 Windows 在 175% 系统缩放下按物理像素初始化主窗口；为保持 1200×800
/// 逻辑设计尺寸与 Qraft 其他壳一致，这里先声明 per-monitor DPI aware，再按
/// 系统 DPI 把逻辑尺寸换算为物理像素并收敛到当前屏幕内。
fn window_scale() -> f32 {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::HiDpi::{
            DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForSystem,
            SetProcessDpiAwarenessContext,
        };
        // SAFETY: 进程启动早期、窗口创建前设置 DPI 感知；失败时按 96 DPI 处理。
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let dpi = GetDpiForSystem();
            if dpi >= 96 {
                return dpi as f32 / 96.0;
            }
        }
        1.0
    }
    #[cfg(not(target_os = "windows"))]
    {
        1.0
    }
}

fn window_width_px() -> i32 {
    (tokens::WINDOW_DEFAULT_WIDTH * window_scale()).round() as i32
}

fn window_height_px() -> i32 {
    #[cfg(target_os = "windows")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CYSCREEN};
        // SAFETY: 只读系统度量。
        let screen_h = unsafe { GetSystemMetrics(SM_CYSCREEN) };
        let max_logical = if screen_h > 0 {
            (screen_h as f32 / window_scale() - 24.0).max(tokens::WINDOW_MIN_HEIGHT)
        } else {
            tokens::WINDOW_DEFAULT_HEIGHT
        };
        (tokens::WINDOW_DEFAULT_HEIGHT.min(max_logical) * window_scale()).round() as i32
    }
    #[cfg(not(target_os = "windows"))]
    {
        tokens::WINDOW_DEFAULT_HEIGHT as i32
    }
}

/// 应用原生模块：注册根组件与主题 token 源。
#[native_module("qraft/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
    registry.tokens_from(|_| nsh_base::tokens_of(None).map(|tokens| (tokens, Vec::new())));
}

#[component]
pub fn App() -> impl IntoElement {
    window()
        .id("main")
        .title("Qraft")
        .default_size(size(
            px(window_width_px() as f32),
            px(window_height_px() as f32),
        ))
        .attributes(attributes())
        .content(|| {
            state::init();
            ui::shell::register_shortcuts();
            view().flex().child(ui::shell::app_root())
        })
}

fn attributes() -> WindowAttributes {
    let mut attributes = WindowAttributes::default();
    attributes.min_size = Some(Some(size(
        px(tokens::WINDOW_MIN_WIDTH),
        px(tokens::WINDOW_MIN_HEIGHT),
    )));
    attributes.title_bar = Some(ui::shell::window_title_bar());
    attributes
}

/// `--list-tools`：每行输出一个工具 id，供脚本核对目录一致性。
fn list_tools() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) != Some("--list-tools") {
        return None;
    }
    let mut stdout = std::io::stdout().lock();
    for entry in catalog::tools() {
        let _ = writeln!(stdout, "{}", entry.id);
    }
    Some(0)
}

/// `--version`：输出版本号。
fn version() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) != Some("--version") {
        return None;
    }
    let _ = writeln!(std::io::stdout(), "{}", env!("CARGO_PKG_VERSION"));
    Some(0)
}

/// `--smoke`：无窗口服务层自检，输出目录 / 主题 / 引擎摘要并落盘。
fn smoke() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) != Some("--smoke") {
        return None;
    }
    let tool_count = catalog::tools().count();
    let entry_count = catalog::ENTRIES.len();
    let registry = qraft_core::ToolRegistry::global();
    let backend_ids: Vec<&str> = registry.list().iter().map(|meta| meta.id).collect();
    let report = format!(
        "ok=true version={} catalog={} tools={} backend={} backend_ids={}\n",
        env!("CARGO_PKG_VERSION"),
        entry_count,
        tool_count,
        backend_ids.len(),
        backend_ids.join(",")
    );
    let _ = std::fs::create_dir_all("target");
    let _ = std::fs::write("target/smoke.txt", &report);
    let _ = std::io::stdout().write_all(report.as_bytes());
    Some(if tool_count == 46 { 0 } else { 1 })
}

#[cfg(target_os = "windows")]
fn main() -> impl std::process::Termination {
    for check in [version, list_tools, smoke] {
        if let Some(code) = check() {
            std::process::exit(code);
        }
    }
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--smoke-tools") {
        std::process::exit(tools::smoke_tools());
    }
    use nsh_platform_windows as platform;
    platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<App>()),
        platform::AppOptions {
            title: "Qraft".to_owned(),
            app_id: "cn.wait.qraft.nsh".to_owned(),
            size: (window_width_px(), window_height_px()),
            single_instance: true,
            ..Default::default()
        },
    )
}

#[cfg(not(target_os = "windows"))]
fn main() {
    for check in [version, list_tools, smoke] {
        if let Some(code) = check() {
            std::process::exit(code);
        }
    }
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("--smoke-tools") {
        std::process::exit(tools::smoke_tools());
    }
    let _ = std::io::stdout().write_all(b"desktop-nsh currently builds on Windows\n");
}
