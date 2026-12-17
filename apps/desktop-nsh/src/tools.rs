//! 工具引擎会话：按 toolId 保留输入 / 输出 / 配置，统一执行与历史记录。

#![allow(dead_code)]

pub mod editor_ws;
pub mod handlers;
pub mod markdown_ws;
pub mod office_ws;
pub mod pdf_ws;
pub mod service;
pub mod spec;
pub mod ui;
pub mod view;

use std::collections::{BTreeMap, HashMap};
use std::time::Instant;

use nsh_core::prelude::*;

use crate::state::{self, ToastKind};
use crate::tools::service::ToolService;
use crate::tools::spec::ToolSpec;

#[derive(Clone, Debug, PartialEq)]
pub struct ToolSession {
    pub input: String,
    pub output: String,
    pub error: Option<String>,
    pub params: BTreeMap<String, String>,
    pub running: bool,
    pub elapsed_ms: f64,
}

impl ToolSession {
    fn new(id: &str) -> Self {
        Self {
            input: String::new(),
            output: String::new(),
            error: None,
            params: spec::default_params(id),
            running: false,
            elapsed_ms: 0.0,
        }
    }
}

#[derive(Clone, Default, PartialEq)]
struct Sessions(BTreeMap<String, ToolSession>);

fn sessions_signal() -> Signal<Sessions> {
    global::<Sessions>()
}

fn with_session<R>(id: &str, f: impl FnOnce(&mut ToolSession) -> R) -> R {
    let mut all = sessions_signal().with(|sessions| sessions.clone());
    let session = all
        .0
        .entry(id.to_owned())
        .or_insert_with(|| ToolSession::new(id));
    let out = f(session);
    sessions_signal().set(all);
    out
}

/// 读取工具会话（读取即订阅；缺省返回带默认参数的会话，不写信号）。
pub fn session(id: &str) -> ToolSession {
    sessions_signal().with(|sessions| {
        sessions
            .0
            .get(id)
            .cloned()
            .unwrap_or_else(|| ToolSession::new(id))
    })
}

/// 打开工具时确保会话已创建。
pub fn ensure_session(id: &str) {
    let exists = sessions_signal().with(|sessions| sessions.0.contains_key(id));
    if !exists {
        let mut all = sessions_signal().with(|sessions| sessions.clone());
        all.0.insert(id.to_owned(), ToolSession::new(id));
        sessions_signal().set(all);
    }
}

pub fn set_input(id: &str, value: &str) {
    with_session(id, |session| session.input = value.to_owned());
}

pub fn set_param(id: &str, key: &str, value: &str) {
    with_session(id, |session| {
        session.params.insert(key.to_owned(), value.to_owned());
    });
}

pub fn clear_input(id: &str) {
    with_session(id, |session| {
        session.input.clear();
        session.error = None;
    });
}

pub fn clear_output(id: &str) {
    with_session(id, |session| {
        session.output.clear();
        session.error = None;
        session.elapsed_ms = 0.0;
    });
}

pub fn copy_output(id: &str) {
    let session = session(id);
    let text = session.output;
    if text.is_empty() {
        return;
    }
    drop(set_clipboard_text(text));
    state::toast(ToastKind::Success, crate::i18n::tr("已复制"));
}

/// 执行当前工具会话（同步纯逻辑 / 异步 qraft-core 后端）。
pub fn run(id: &str) {
    let spec = spec::spec(id);
    let current = session(id);
    if spec.needs_input && current.input.trim().is_empty() {
        state::toast(ToastKind::Info, crate::i18n::tr("请输入内容"));
        return;
    }
    if current.running {
        return;
    }
    with_session(id, |session| {
        session.running = true;
        session.error = None;
        session.elapsed_ms = 0.0;
    });

    if spec::is_backend(id) {
        run_backend(id, &spec, &current);
    } else {
        run_pure(id, &current);
    }
}

fn run_pure(id: &str, current: &ToolSession) {
    let started = Instant::now();
    let result = handlers::execute_pure(id, &current.input, &current.params);
    let elapsed = started.elapsed().as_secs_f64() * 1000.0;
    match result {
        Some(Ok(output)) => finish_ok(id, output, elapsed, &current.input),
        Some(Err(error)) => finish_err(id, error),
        None => finish_err(id, "该工具没有注册执行器".to_owned()),
    }
}

fn run_backend(id: &str, _spec: &ToolSpec, current: &ToolSession) {
    let Some(service) = ToolService::global() else {
        finish_err(id, "工具运行时创建失败".to_owned());
        return;
    };
    let params = spec::build_params(id, &current.params);
    let input = if id == "folder_analyzer" {
        service::input_path(
            current.input.trim().to_owned(),
            params.into_iter().collect(),
        )
    } else {
        service::input_text(
            current.input.clone(),
            params.into_iter().collect::<HashMap<_, _>>(),
        )
    };
    let id_owned = id.to_owned();
    let input_text = current.input.clone();
    let started = Instant::now();
    match service.execute(id, input) {
        Ok(rx) => {
            spawn(async move {
                let result = rx.await;
                let elapsed = started.elapsed().as_secs_f64() * 1000.0;
                match result {
                    Ok(Ok(output)) => finish_ok(&id_owned, output.text, elapsed, &input_text),
                    Ok(Err(error)) => finish_err(&id_owned, error.to_string()),
                    Err(error) => finish_err(&id_owned, format!("执行通道中断: {error}")),
                }
            });
        }
        Err(error) => finish_err(id, error.to_string()),
    }
}

fn finish_ok(id: &str, output: String, elapsed_ms: f64, input: &str) {
    with_session(id, |session| {
        session.running = false;
        session.error = None;
        session.output = output.clone();
        session.elapsed_ms = elapsed_ms;
    });
    if let Some(service) = ToolService::global() {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        service.record_history(id, input, &output, elapsed_ms.round() as u64);
    }
    state::notify_history();
}

fn finish_err(id: &str, error: String) {
    with_session(id, |session| {
        session.running = false;
        session.error = Some(error);
    });
}

/* ------------------------------- 快捷键 ------------------------------- */

pub fn shortcut_clear_input() {
    if let Some(entry) = state::current_entry() {
        clear_input(entry.id);
    }
}

pub fn shortcut_execute() {
    if let Some(entry) = state::current_entry() {
        run(entry.id);
    }
}

pub fn shortcut_copy_output() {
    if let Some(entry) = state::current_entry() {
        copy_output(entry.id);
    }
}

/// Ctrl+S：按当前工具保存活动文档 / 导出结果。
pub fn shortcut_save() {
    let Some(entry) = state::current_entry() else {
        return;
    };
    match entry.id {
        "text_editor" => editor_ws::save_active(),
        "markdown_editor" => markdown_ws::save_active(),
        "pdf_editor" => pdf_ws::save_active(),
        "office_editor" => office_ws::save_active(),
        _ => save_output(entry.id),
    }
}

/// Ctrl+O：按当前工具弹出打开文件对话框。
pub fn shortcut_open_file() {
    let Some(entry) = state::current_entry() else {
        return;
    };
    match entry.id {
        "text_editor" => crate::files::choose_files("打开文件", "文件", &[], true, |paths| {
            for path in paths {
                editor_ws::open_path(path);
            }
        }),
        "markdown_editor" => crate::files::choose_files(
            "打开文件",
            "Markdown",
            &["md", "markdown"],
            true,
            |paths| {
                for path in paths {
                    markdown_ws::open_path(path);
                }
            },
        ),
        "pdf_editor" => crate::files::choose_files("打开文件", "PDF", &["pdf"], true, |paths| {
            for path in paths {
                pdf_ws::open_path(path);
            }
        }),
        "office_editor" => crate::files::choose_files(
            "打开文件",
            "Office",
            &[
                "docx", "docm", "doc", "xlsx", "xlsm", "xls", "xlsb", "ods", "pptx", "pptm", "ppt",
            ],
            true,
            |paths| {
                for path in paths {
                    office_ws::open_path(path);
                }
            },
        ),
        _ => view::pick_input_file(entry.id),
    }
}

/* ------------------------------- 文件与通用动作 ------------------------------- */

/// 字节数可读格式（B / KB / MB）。
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= MB {
        format!("{:.2} MB", bytes as f64 / MB)
    } else if bytes as f64 >= KB {
        format!("{:.1} KB", bytes as f64 / KB)
    } else {
        format!("{bytes} B")
    }
}

/// 填入当前工具样例并执行一次（工具栏「样例」）。
pub fn fill_sample(id: &str) {
    ensure_session(id);
    let (input, params) = handlers::sample(id);
    set_input(id, &input);
    for (key, value) in params {
        set_param(id, &key, &value);
    }
    run(id);
}

/// 按扩展名把本地文件载入当前通用工具（图片 / 文件夹 / 文本）。
pub fn load_input_file(id: &str, path: std::path::PathBuf) {
    ensure_session(id);
    if path.is_dir() {
        set_input(id, &path.display().to_string());
        run(id);
        return;
    }
    let kind = spec::input_kind(id);
    match kind {
        spec::InputKind::Folder => {
            set_input(id, &path.display().to_string());
            run(id);
        }
        spec::InputKind::File | spec::InputKind::Image => {
            set_input(id, &path.display().to_string());
            run(id);
        }
        spec::InputKind::Text => match crate::files::read_text(&path, 20 * 1024 * 1024) {
            Ok(text) => {
                set_input(id, &text);
                run(id);
            }
            Err(error) => state::toast(ToastKind::Error, error),
        },
    }
}

/// 保存当前工具输出为本地文件（系统保存对话框）。
pub fn save_output(id: &str) {
    let session = session(id);
    if session.output.is_empty() {
        state::toast(ToastKind::Info, crate::i18n::tr("没有可保存的输出"));
        return;
    }
    let (exts, name) = match id {
        "image_converter" => (&["png", "jpg", "jpeg", "webp", "bmp"][..], "output.png"),
        "png_compressor" | "color_blindness_simulator" => (&["png"][..], "output.png"),
        "qrcode_tool" => (&["svg", "txt"][..], "qrcode.svg"),
        "video_to_gif" => (&["gif"][..], "output.gif"),
        _ => (&[] as &[&str], "output.txt"),
    };
    let bytes = crate::image_preview::extract_output_bytes(id, &session.output)
        .unwrap_or_else(|| session.output.into_bytes());
    let default_name = if name == "output.png" && id == "image_converter" {
        match session.params.get("format").map(String::as_str) {
            Some("jpeg") => "output.jpg",
            Some("webp") => "output.webp",
            Some("bmp") => "output.bmp",
            _ => "output.png",
        }
    } else {
        name
    };
    crate::files::save_file(default_name, "文件", exts, move |path| {
        match crate::files::write_bytes(&path, &bytes) {
            Ok(()) => state::toast(ToastKind::Success, crate::i18n::tr("已保存")),
            Err(error) => state::toast(ToastKind::Error, error),
        }
    });
}

/// 打开本地文件：按扩展名路由到默认工具并载入工作区。
pub fn open_external_path(path: std::path::PathBuf) {
    let tool_id = crate::files::tool_for_path(&path);
    state::open_tool(tool_id);
    match tool_id {
        "text_editor" => editor_ws::open_path(path),
        "markdown_editor" => markdown_ws::open_path(path),
        "pdf_editor" => pdf_ws::open_path(path),
        "office_editor" => office_ws::open_path(path),
        "image_metadata" => load_input_file("image_metadata", path),
        _ => load_input_file(tool_id, path),
    }
}

/* ------------------------------- 冒烟 ------------------------------- */

/// `--smoke-tools`：逐工具执行样例，输出 `TOTAL <n> PASS <p> FAIL <f>`。
#[cfg(target_os = "windows")]
pub fn smoke_tools() -> i32 {
    use std::io::Write as _;
    let mut total = 0_usize;
    let mut passed = 0_usize;
    let mut failed = Vec::new();
    let service = ToolService::global();
    for entry in crate::catalog::tools() {
        total += 1;
        let (input, params) = handlers::sample(entry.id);
        let spec = spec::spec(entry.id);
        if spec.needs_input && input.trim().is_empty() {
            failed.push((entry.id, "no sample input".to_owned()));
            continue;
        }
        let result: Result<String, String> = if spec::is_backend(entry.id) {
            let Some(service) = service else {
                failed.push((entry.id, "no tool runtime".to_owned()));
                continue;
            };
            let json_params = spec::build_params(entry.id, &params);
            let tool_input = if entry.id == "folder_analyzer" {
                service::input_path(input.trim().to_owned(), json_params.into_iter().collect())
            } else {
                service::input_text(input, json_params.into_iter().collect::<HashMap<_, _>>())
            };
            match service.execute(entry.id, tool_input) {
                Ok(rx) => match rx.blocking_recv() {
                    Ok(Ok(output)) => Ok(output.text),
                    Ok(Err(error)) => Err(error.to_string()),
                    Err(error) => Err(format!("channel closed: {error}")),
                },
                Err(error) => Err(error.to_string()),
            }
        } else {
            match handlers::execute_pure(entry.id, &input, &params) {
                Some(result) => result,
                None => Err("unregistered pure tool".to_owned()),
            }
        };
        match result {
            Ok(_) => passed += 1,
            Err(error) => failed.push((entry.id, error)),
        }
    }
    let mut out = format!("TOTAL {total} PASS {passed} FAIL {}\n", failed.len());
    for (id, error) in &failed {
        out.push_str(&format!("FAIL {id}: {error}\n"));
    }
    let _ = std::fs::create_dir_all("target");
    let _ = std::fs::write("target/smoke-tools.txt", &out);
    let _ = std::io::stdout().write_all(out.as_bytes());
    i32::from(!failed.is_empty())
}

#[cfg(not(target_os = "windows"))]
pub fn smoke_tools() -> i32 {
    0
}
