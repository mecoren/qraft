//! Qraft Native Shell（nsh 0.9）入口。
//!
//! 独立 Cargo workspace；启动顺序与 Tauri / GPUI 对齐：
//! CLI 冒烟 → 主题 / 语言恢复 → nsh `run_app` → 主窗口。

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used, clippy::panic))]
// nsh 元素树与主题计算大量使用像素/颜色浮点与单字母数学变量；这些 pedantic
// 风格项不构成缺陷，集中放行，保持 all / 正确性类 clippy 严格 deny。
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::suboptimal_flops,
    clippy::many_single_char_names,
    clippy::missing_const_for_fn,
    clippy::manual_midpoint,
    clippy::match_same_arms,
    clippy::doc_markdown,
    clippy::too_many_lines,
    clippy::option_if_let_else,
    clippy::needless_pass_by_value,
    clippy::map_unwrap_or,
    clippy::redundant_closure_for_method_calls,
    clippy::similar_names,
    clippy::items_after_statements,
    clippy::uninlined_format_args,
    clippy::used_underscore_binding,
    clippy::wildcard_imports,
    clippy::single_match_else,
    clippy::struct_excessive_bools,
    clippy::fn_params_excessive_bools,
    clippy::too_many_arguments,
    clippy::float_cmp,
    clippy::manual_let_else,
    clippy::let_and_return
)]

mod catalog;
mod i18n;
mod motion;
mod theme;
mod tokens;

use std::io::Write as _;

use nsh_core::{
    desktop::WindowAttributes,
    element::desktop::window,
    geometry::{px, size},
    prelude::*,
};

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
            px(tokens::WINDOW_DEFAULT_WIDTH),
            px(tokens::WINDOW_DEFAULT_HEIGHT),
        ))
        .attributes(attributes())
        .content(|| {
            i18n::set_language_flag(i18n::Lang::ZhCn);
            let theme = theme::theme();
            view()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(px(tokens::SPACE_LG))
                .bg(theme.background)
                .text_color(theme.foreground)
                .font_family(tokens::FONT_SANS_FAMILY)
                .text_size(px(tokens::FONT_BODY))
                .child(
                    text("Qraft")
                        .text_size(px(tokens::FONT_DISPLAY))
                        .font_weight(FontWeight::BOLD),
                )
                .child(text(format!(
                    "Native Shell 0.9 · {} tools · v{}",
                    catalog::tools().count(),
                    env!("CARGO_PKG_VERSION")
                )))
        })
}

fn attributes() -> WindowAttributes {
    let mut attributes = WindowAttributes::default();
    attributes.min_size = Some(Some(size(
        px(tokens::WINDOW_MIN_WIDTH),
        px(tokens::WINDOW_MIN_HEIGHT),
    )));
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
    Some(i32::from(tool_count != 46))
}

#[cfg(target_os = "windows")]
fn main() -> impl std::process::Termination {
    if let Some(code) = list_tools() {
        std::process::exit(code);
    }
    if let Some(code) = smoke() {
        std::process::exit(code);
    }
    use nsh_platform_windows as platform;
    platform::run_app(
        platform::AppSource::Rust(platform::Root::of::<App>()),
        platform::AppOptions {
            title: "Qraft".to_owned(),
            app_id: "cn.wait.qraft.nsh".to_owned(),
            size: (
                tokens::WINDOW_DEFAULT_WIDTH as i32,
                tokens::WINDOW_DEFAULT_HEIGHT as i32,
            ),
            single_instance: true,
            ..Default::default()
        },
    )
}

#[cfg(not(target_os = "windows"))]
fn main() {
    if let Some(code) = list_tools() {
        std::process::exit(code);
    }
    if let Some(code) = smoke() {
        std::process::exit(code);
    }
    let _ = std::io::stdout().write_all(b"desktop-nsh currently builds on Windows\n");
}
