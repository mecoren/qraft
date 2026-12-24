//! TSX ↔ Rust 桥接：JSON 路由分发（工具执行、文件、偏好、PDF/Office/Markdown 工作区）。

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE};
use nsh_core::prelude::blocking;
use qraft_core::StreamEvent;
use qraft_runtime::media::large_file;
use qraft_runtime::store::file_history::FileHistoryStore;
use serde_json::{Value, json};
use tokio_util::sync::CancellationToken;

use crate::catalog::{self, Category};
use crate::files::{self, OpenRequest, SaveRequest};
use crate::i18n::Lang;
use crate::logic::regex_lab;
use crate::tools::spec::{self, OptKind};
use crate::tools::{handlers, service, service::ToolService};
use crate::{file_assoc, fonts, image_preview, ip_lookup, platform, store, workspaces};

/// 启动引导：目录、分类、工具规格、偏好、文件关联与窗口状态。
pub fn bootstrap() -> String {
    let prefs = store::init_store();
    let entries: Vec<Value> = catalog::ENTRIES
        .iter()
        .map(|entry| {
            json!({
                "id": entry.id,
                "nameZh": entry.name_zh,
                "nameEn": entry.name_en,
                "descriptionZh": entry.description_zh,
                "descriptionEn": entry.description_en,
                "category": entry.category.id(),
                "icon": entry.icon,
                "keywords": entry.keywords,
                "special": entry.special,
                "heavy": entry.heavy,
                "popoutSize": entry.popout_size.map(|(width, height)| json!([width, height])),
            })
        })
        .collect();
    let categories: Vec<Value> = Category::ALL
        .iter()
        .map(|category| {
            json!({
                "id": category.id(),
                "labelZh": category.label_zh(),
                "labelEn": category.label_en(),
                "icon": category.icon(),
            })
        })
        .collect();
    let mut specs = serde_json::Map::new();
    for entry in catalog::tools() {
        specs.insert(entry.id.to_owned(), spec_json(entry.id));
    }
    json!({
        "catalog": entries,
        "categories": categories,
        "defaultToolId": catalog::DEFAULT_TOOL_ID,
        "specs": specs,
        "prefs": prefs,
        "fileAssocRegistered": file_assoc::is_registered(),
        "windowState": platform::saved_entry(),
        "markdownUi": workspaces::load_markdown_ui(),
    })
    .to_string()
}

fn choices_json(choices: &[spec::Choice]) -> Vec<Value> {
    choices
        .iter()
        .map(|choice| json!({ "value": choice.value, "zh": choice.zh, "en": choice.en }))
        .collect()
}

/// 单个工具规格 JSON（配置项、输入输出形态与样例）。
fn spec_json(id: &str) -> Value {
    let tool_spec = spec::spec(id);
    let options: Vec<Value> = tool_spec
        .options
        .iter()
        .map(|option| {
            let (kind, placeholder, choices, multiline) = match option.kind {
                OptKind::Text {
                    placeholder,
                    multiline,
                } => ("text", Some(placeholder), Vec::new(), multiline),
                OptKind::Password { placeholder } => {
                    ("password", Some(placeholder), Vec::new(), false)
                }
                OptKind::Seg(choices) => ("seg", None, choices_json(choices), false),
                OptKind::Choice(choices) => ("choice", None, choices_json(choices), false),
                OptKind::Select(choices) => ("select", None, choices_json(choices), false),
                OptKind::Bool => ("bool", None, Vec::new(), false),
            };
            let visible_when = option.visible_when.map(|(key, values)| {
                json!({
                    "key": key,
                    "values": values,
                })
            });
            json!({
                "key": option.key,
                "label": option.label,
                "kind": kind,
                "placeholder": placeholder,
                "multiline": multiline,
                "default": option.default,
                "choices": choices,
                "visibleWhen": visible_when,
            })
        })
        .collect();
    let workspace_kind = match spec::workspace_kind(id) {
        spec::WorkspaceKind::Generic => "generic",
        spec::WorkspaceKind::TextEditor => "text_editor",
        spec::WorkspaceKind::Markdown => "markdown",
        spec::WorkspaceKind::Pdf => "pdf",
        spec::WorkspaceKind::Office => "office",
    };
    let input_kind = match spec::input_kind(id) {
        spec::InputKind::Text => "text",
        spec::InputKind::File => "file",
        spec::InputKind::Folder => "folder",
        spec::InputKind::Image => "image",
        spec::InputKind::None => "none",
    };
    let (filter_name, extensions) = spec::file_filters(id);
    let (sample_input, sample_params) = handlers::sample(id);
    let defaults: serde_json::Map<String, Value> = spec::default_params(id)
        .into_iter()
        .map(|(key, value)| (key, Value::String(value)))
        .collect();
    json!({
        "inputLabel": tool_spec.input_label,
        "outputLabel": tool_spec.output_label,
        "placeholder": tool_spec.placeholder,
        "runLabel": tool_spec.run_label,
        "needsInput": tool_spec.needs_input,
        "live": tool_spec.live,
        "options": options,
        "workspaceKind": workspace_kind,
        "inputKind": input_kind,
        "filterName": filter_name,
        "extensions": extensions,
        "previewsImage": spec::previews_image(id),
        "isBackend": spec::is_backend(id),
        "defaults": defaults,
        "sample": { "input": sample_input, "params": sample_params },
    })
}

fn string_map(value: Option<&Value>) -> BTreeMap<String, String> {
    value
        .and_then(Value::as_object)
        .map(|map| {
            map.iter()
                .filter_map(|(key, value)| {
                    value.as_str().map(|text| (key.clone(), text.to_owned()))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// 单次工具执行的统一结果：文本输出 + 结构化 extra（含告警）。
struct RunOutcome {
    text: String,
    extra: Value,
    alerts: Vec<String>,
}

fn merge_alerts(extra: Value, alerts: Vec<String>) -> Value {
    if alerts.is_empty() {
        return extra;
    }
    match extra {
        Value::Object(mut map) => {
            map.insert("alerts".to_owned(), json!(alerts));
            Value::Object(map)
        }
        Value::Null => json!({ "alerts": alerts }),
        other => json!({ "value": other, "alerts": alerts }),
    }
}

async fn run_backend(
    id: &str,
    input: &str,
    params: &BTreeMap<String, String>,
) -> Result<RunOutcome, String> {
    let Some(service) = ToolService::global() else {
        return Err("工具运行时创建失败".to_owned());
    };
    let json_params = spec::build_params(id, params);
    let map: HashMap<String, Value> = json_params.into_iter().collect();
    let use_path = id == "folder_analyzer"
        || (id == "hash_calculator" && params.get("source").map(String::as_str) == Some("file"));
    let tool_input = if use_path {
        service::input_path(input.trim().to_owned(), map)
    } else {
        service::input_text(input.to_owned(), map)
    };
    let rx = service
        .execute(id, tool_input)
        .map_err(|error| error.to_string())?;
    match rx.await {
        Ok(Ok(output)) => {
            let alerts: Vec<String> = output.alerts.iter().map(|a| a.message.clone()).collect();
            let mut extra = merge_alerts(output.extra.unwrap_or(Value::Null), alerts.clone());
            if let Some(meta) = output.meta {
                let meta_json = json!({
                    "durationMs": meta.duration_ms,
                    "inputBytes": meta.input_bytes,
                    "outputBytes": meta.output_bytes,
                });
                extra = match extra {
                    Value::Object(mut map) => {
                        map.insert("meta".to_owned(), meta_json);
                        Value::Object(map)
                    }
                    other => json!({ "meta": meta_json, "value": other }),
                };
            }
            Ok(RunOutcome {
                text: output.text,
                extra,
                alerts,
            })
        }
        Ok(Err(error)) => Err(error.to_string()),
        Err(error) => Err(format!("执行通道中断: {error}")),
    }
}

/// 嗅探 Base64 文件模式的 MIME（扩展名优先，其次魔数）。
fn guess_mime(path: &str, bytes: &[u8]) -> &'static str {
    let ext = Path::new(path)
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "png" => return "image/png",
        "jpg" | "jpeg" => return "image/jpeg",
        "gif" => return "image/gif",
        "webp" => return "image/webp",
        "bmp" => return "image/bmp",
        "svg" => return "image/svg+xml",
        "pdf" => return "application/pdf",
        "mp3" => return "audio/mpeg",
        "wav" => return "audio/wav",
        "ogg" => return "audio/ogg",
        "mp4" | "m4v" => return "video/mp4",
        "webm" => return "video/webm",
        _ => {}
    }
    if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(b"\xff\xd8") {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        "image/webp"
    } else if bytes.starts_with(b"%PDF") {
        "application/pdf"
    } else {
        "application/octet-stream"
    }
}

/// Base64 扩展执行：模式映射 + 文件编码通道。
async fn run_base64(input: &str, params: &BTreeMap<String, String>) -> Result<RunOutcome, String> {
    let action = params.get("action").map_or("decode", String::as_str);
    let mode = params.get("mode").map_or("text", String::as_str);
    let fileish = matches!(
        mode,
        "binary" | "file" | "image" | "audio" | "video" | "pdf"
    );
    if action == "encode" && fileish {
        let path = input.trim();
        let bytes = std::fs::read(path).map_err(|error| format!("读取文件失败: {error}"))?;
        let url_safe = params.get("url_safe").is_some_and(|value| value == "true");
        let encoded = if url_safe {
            URL_SAFE.encode(&bytes)
        } else {
            STANDARD.encode(&bytes)
        };
        let data_url = params
            .get("data_url")
            .is_none_or(|value| !value.eq_ignore_ascii_case("false"));
        let mime = guess_mime(path, &bytes);
        let text = if data_url {
            format!("data:{mime};base64,{encoded}")
        } else {
            encoded
        };
        return Ok(RunOutcome {
            text,
            extra: json!({
                "bytes": bytes.len(),
                "mime": mime,
                "dataUrl": data_url,
            }),
            alerts: Vec::new(),
        });
    }
    let mut mapped = params.clone();
    let target = match mode {
        "url" | "css" | "html" => "text",
        "file" | "image" | "audio" | "video" | "pdf" => "binary",
        other => other,
    };
    mapped.insert("mode".to_owned(), target.to_owned());
    run_backend("base64_codec", input, &mapped).await
}

async fn run_tool(body: &Value) -> Result<Value, String> {
    let id = body
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let input = body
        .get("input")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned();
    let params = string_map(body.get("params"));
    let started = Instant::now();
    let json_extended = id == "json_formatter";
    let result: Result<RunOutcome, String> = if id == "base64_codec" {
        run_base64(&input, &params).await
    } else if json_extended {
        let input_clone = input.clone();
        let params_clone = params.clone();
        match blocking(move || handlers::json_process(&input_clone, &params_clone)).await {
            Ok(Ok((text, extra))) => Ok(RunOutcome {
                text,
                extra,
                alerts: Vec::new(),
            }),
            Ok(Err(error)) => Err(error),
            Err(error) => Err(format!("执行中断: {error}")),
        }
    } else if spec::is_backend(&id) {
        run_backend(&id, &input, &params).await
    } else {
        let id_clone = id.clone();
        let input_clone = input.clone();
        let params_clone = params.clone();
        match blocking(move || handlers::execute_pure(&id_clone, &input_clone, &params_clone)).await
        {
            Ok(Some(Ok(text))) => {
                let extra = handlers::extra_for(&id, &input, &params, &text);
                let alerts = extra
                    .as_ref()
                    .and_then(|value| value.get("alerts"))
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                Ok(RunOutcome {
                    text,
                    extra: extra.unwrap_or(Value::Null),
                    alerts,
                })
            }
            Ok(Some(Err(error))) => Err(error),
            Ok(None) => Err("该工具没有注册执行器".to_owned()),
            Err(error) => Err(format!("执行中断: {error}")),
        }
    };
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    match result {
        Ok(outcome) => {
            if let Some(service) = ToolService::global() {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                service.record_history(&id, &input, &outcome.text, elapsed_ms.round() as u64);
            }
            Ok(json!({
                "ok": true,
                "output": outcome.text,
                "error": null,
                "elapsedMs": elapsed_ms,
                "extra": outcome.extra,
                "alerts": outcome.alerts,
            }))
        }
        Err(error) => Ok(json!({
            "ok": false,
            "output": "",
            "error": error,
            "elapsedMs": elapsed_ms,
            "extra": null,
            "alerts": [],
        })),
    }
}

/// 逐工具执行样例（`tools.smoke` 路由与 Rust 测试共用）。
pub fn smoke_tools() -> Value {
    let mut total = 0_usize;
    let mut passed = 0_usize;
    let mut failed: Vec<Value> = Vec::new();
    let service = ToolService::global();
    for entry in catalog::tools() {
        total += 1;
        let (input, params) = handlers::sample(entry.id);
        let spec_value = spec::spec(entry.id);
        if spec_value.needs_input && input.trim().is_empty() {
            failed.push(json!({ "id": entry.id, "error": "no sample input" }));
            continue;
        }
        let result: Result<String, String> = if spec::is_backend(entry.id) {
            let Some(service) = service else {
                failed.push(json!({ "id": entry.id, "error": "no tool runtime" }));
                continue;
            };
            let json_params = spec::build_params(entry.id, &params);
            let map: HashMap<String, Value> = json_params.into_iter().collect();
            let tool_input = if entry.id == "folder_analyzer" {
                service::input_path(input.trim().to_owned(), map)
            } else {
                service::input_text(input, map)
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
            Err(error) => failed.push(json!({ "id": entry.id, "error": error })),
        }
    }
    json!({ "total": total, "pass": passed, "fail": total - passed, "failed": failed })
}

fn json_string(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".to_owned())
}

fn body_str<'a>(body: &'a Value, key: &str) -> &'a str {
    body.get(key).and_then(Value::as_str).unwrap_or("")
}

fn body_u64(body: &Value, key: &str) -> u64 {
    body.get(key).and_then(Value::as_u64).unwrap_or(0)
}

/* ------------------------------- 编辑器语言服务 ------------------------------- */

fn utf16_to_byte(text: &str, offset: usize) -> usize {
    let mut units = 0_usize;
    for (byte, ch) in text.char_indices() {
        if units >= offset {
            return byte;
        }
        units += ch.len_utf16();
    }
    text.len()
}

fn symbol_json(symbol: &crate::logic::lang_service::DocumentSymbol) -> Value {
    json!({
        "name": symbol.name,
        "kind": symbol.kind.label(),
        "line": symbol.line,
        "column": symbol.column,
    })
}

/// 编辑器语言服务（同步小请求，不经异步路由线程池）：符号 / 定义 / 语义补全 / 诊断 / hover。
fn lang_service_value(body: &Value) -> Value {
    use crate::logic::lang_service::{
        DiagnosticSeverity, definition_for, diagnostics, document_symbols, identifier_at,
        semantic_completions,
    };
    let action = body_str(body, "action");
    let text = body_str(body, "text");
    let language = body.get("language").and_then(Value::as_str);
    let offset = utf16_to_byte(text, usize::try_from(body_u64(body, "offset")).unwrap_or(0));
    match action {
        "analyze" => {
            let symbols: Vec<Value> = document_symbols(text, language)
                .iter()
                .map(symbol_json)
                .collect();
            let diagnostics: Vec<Value> = diagnostics(text, language)
                .into_iter()
                .map(|diag| {
                    json!({
                        "line": diag.line,
                        "column": diag.column,
                        "message": diag.message,
                        "severity": match diag.severity {
                            DiagnosticSeverity::Error => "error",
                            DiagnosticSeverity::Warning => "warning",
                        },
                    })
                })
                .collect();
            json!({ "symbols": symbols, "diagnostics": diagnostics })
        }
        "symbols" => {
            let symbols: Vec<Value> = document_symbols(text, language)
                .iter()
                .map(symbol_json)
                .collect();
            json!({ "symbols": symbols })
        }
        "diagnostics" => {
            let items: Vec<Value> = diagnostics(text, language)
                .into_iter()
                .map(|diag| {
                    json!({
                        "line": diag.line,
                        "column": diag.column,
                        "message": diag.message,
                        "severity": match diag.severity {
                            DiagnosticSeverity::Error => "error",
                            DiagnosticSeverity::Warning => "warning",
                        },
                    })
                })
                .collect();
            json!({ "diagnostics": items })
        }
        "definition" => {
            let found = definition_for(text, offset, language);
            json!({ "definition": found.as_ref().map(symbol_json) })
        }
        "completions" => {
            let limit = usize::try_from(body_u64(body, "limit"))
                .unwrap_or(50)
                .clamp(1, 200);
            let symbols = document_symbols(text, language);
            let items: Vec<Value> = semantic_completions(text, offset, language, limit)
                .into_iter()
                .map(|name| {
                    let kind = symbols
                        .iter()
                        .find(|symbol| symbol.name == name)
                        .map_or("keyword", |symbol| symbol.kind.label());
                    json!({ "label": name, "kind": kind })
                })
                .collect();
            json!({ "items": items })
        }
        "hover" => {
            let Some((_, _, name)) = identifier_at(text, offset) else {
                return json!({ "hover": null });
            };
            let symbol = document_symbols(text, language)
                .into_iter()
                .find(|symbol| symbol.name == name);
            let def = definition_for(text, offset, language);
            let info = symbol.as_ref().or(def.as_ref());
            let references = text.matches(name).count();
            json!({
                "hover": {
                    "name": name,
                    "kind": info.map_or("text", |item| item.kind.label()),
                    "line": info.map_or(0, |item| item.line),
                    "column": info.map_or(0, |item| item.column),
                    "references": references,
                }
            })
        }
        _ => json!({ "error": "unknown action" }),
    }
}

/// 同步语言服务入口：`request` 为 JSON 字符串，返回 JSON 字符串。
#[must_use]
pub fn lang_service(request: &str) -> String {
    let value: Value = serde_json::from_str(request).unwrap_or_else(|_| json!({}));
    lang_service_value(&value).to_string()
}

fn file_mtime_ms(path: &Path) -> u64 {
    std::fs::metadata(path)
        .ok()
        .and_then(|meta| meta.modified().ok())
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(0)
        })
}

/* ------------------------------- 大文件流式查看任务 ------------------------------- */

/// 单个大文件索引扫描 / 全文搜索任务：取消令牌 + 进度计数。
struct LargeTask {
    token: CancellationToken,
    scanned: AtomicU64,
    total: AtomicU64,
}

fn large_tasks() -> &'static Mutex<HashMap<String, Arc<LargeTask>>> {
    static TASKS: OnceLock<Mutex<HashMap<String, Arc<LargeTask>>>> = OnceLock::new();
    TASKS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn register_large_task(scan_id: &str) -> Arc<LargeTask> {
    let task = Arc::new(LargeTask {
        token: CancellationToken::new(),
        scanned: AtomicU64::new(0),
        total: AtomicU64::new(0),
    });
    if !scan_id.is_empty()
        && let Ok(mut map) = large_tasks().lock()
    {
        map.insert(scan_id.to_owned(), task.clone());
    }
    task
}

fn unregister_large_task(scan_id: &str) {
    if !scan_id.is_empty()
        && let Ok(mut map) = large_tasks().lock()
    {
        map.remove(scan_id);
    }
}

/* ------------------------------- 文件夹分析流式任务 ------------------------------- */

/// 一次文件夹分析（scan / search）流式执行任务：取消令牌 + 进度 + 终态结果。
struct FolderTask {
    token: CancellationToken,
    processed: AtomicU64,
    message: Mutex<String>,
    result: Mutex<Option<Result<Value, String>>>,
    done: AtomicBool,
}

fn folder_tasks() -> &'static Mutex<HashMap<String, Arc<FolderTask>>> {
    static TASKS: OnceLock<Mutex<HashMap<String, Arc<FolderTask>>>> = OnceLock::new();
    TASKS.get_or_init(|| Mutex::new(HashMap::new()))
}

/* ------------------------------- 文件哈希流式任务 ------------------------------- */

/// 一次文件哈希流式执行任务：取消令牌 + 字节进度 + 终态结果（64KB 分块，恒定内存）。
struct HashTask {
    token: CancellationToken,
    processed: AtomicU64,
    total: AtomicU64,
    percent: AtomicU64,
    result: Mutex<Option<Result<Value, String>>>,
    done: AtomicBool,
}

fn hash_tasks() -> &'static Mutex<HashMap<String, Arc<HashTask>>> {
    static TASKS: OnceLock<Mutex<HashMap<String, Arc<HashTask>>>> = OnceLock::new();
    TASKS.get_or_init(|| Mutex::new(HashMap::new()))
}

/// 本地文件历史存储（与 Tauri/GPUI 共用 app 数据目录下 `file-history/`）。
fn history_store() -> FileHistoryStore {
    FileHistoryStore::new(qraft_runtime::paths::AppPaths::resolve().file_history_dir())
}

/// 覆盖写盘前把磁盘旧内容快照进本地历史；失败不阻塞写主链路。
fn snapshot_before_overwrite(path: &str) {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|duration| u64::try_from(duration.as_millis()).ok())
        .unwrap_or(0);
    let _ = history_store().snapshot_before_write(path, now_ms);
}

/* ------------------------------- 文件树操作 ------------------------------- */

fn read_dir_entries(path: &str) -> Result<Vec<Value>, String> {
    let mut entries: Vec<(bool, String, String)> = Vec::new();
    for entry in std::fs::read_dir(path).map_err(|error| format!("读取目录失败: {error}"))? {
        let Ok(entry) = entry else {
            continue;
        };
        let entry_path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let is_dir = entry.file_type().map(|kind| kind.is_dir()).unwrap_or(false);
        entries.push((is_dir, name, entry_path.display().to_string()));
    }
    entries.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase()))
    });
    Ok(entries
        .into_iter()
        .map(|(is_dir, name, path)| json!({"name": name, "path": path, "isDir": is_dir}))
        .collect())
}

fn create_entry(path: &str, kind: &str) -> Result<String, String> {
    let target = Path::new(path);
    if target.exists() {
        return Err("同名文件或文件夹已存在".to_owned());
    }
    if kind == "dir" {
        std::fs::create_dir_all(target).map_err(|error| format!("创建文件夹失败: {error}"))?;
    } else {
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|error| format!("创建目录失败: {error}"))?;
        }
        std::fs::File::create(target).map_err(|error| format!("创建文件失败: {error}"))?;
    }
    Ok(target.display().to_string())
}

fn rename_entry(path: &str, new_name: &str) -> Result<String, String> {
    let name = new_name.trim();
    if name.is_empty() || name == "." || name == ".." || name.contains('/') || name.contains('\\') {
        return Err("文件名无效".to_owned());
    }
    let source = Path::new(path);
    let parent = source
        .parent()
        .ok_or_else(|| "无法重命名根目录".to_owned())?;
    let target = parent.join(name);
    if target.exists() {
        return Err("同名文件或文件夹已存在".to_owned());
    }
    std::fs::rename(source, &target).map_err(|error| format!("重命名失败: {error}"))?;
    Ok(target.display().to_string())
}

fn delete_entry(path: &str) -> Result<(), String> {
    let target = Path::new(path);
    let metadata = std::fs::metadata(target).map_err(|error| format!("读取目标失败: {error}"))?;
    if metadata.is_dir() {
        std::fs::remove_dir_all(target).map_err(|error| format!("删除文件夹失败: {error}"))?;
    } else {
        std::fs::remove_file(target).map_err(|error| format!("删除文件失败: {error}"))?;
    }
    Ok(())
}

/// 异步路由入口：全部跨端请求走 JSON 字符串，返回值同样为 JSON。
///
/// # Errors
///
/// 路由未知、参数非法或底层操作失败时返回可读错误。
#[allow(clippy::too_many_lines)]
pub async fn request(route: String, body: String) -> Result<String, String> {
    let body_value: Value = if body.trim().is_empty() {
        json!({})
    } else {
        serde_json::from_str(&body).map_err(|error| format!("请求体不是 JSON: {error}"))?
    };
    match route.as_str() {
        "editor.language" => Ok(lang_service_value(&body_value).to_string()),
        "tools.run" => Ok(run_tool(&body_value).await?.to_string()),
        "tools.smoke" => {
            let value = blocking(smoke_tools)
                .await
                .map_err(|error| format!("冒烟任务中断: {error}"))?;
            Ok(value.to_string())
        }
        "tools.preview" => {
            let preview = image_preview::decode_preview_output(
                body_str(&body_value, "id"),
                body_str(&body_value, "output"),
            );
            Ok(serde_json::to_string(&preview).unwrap_or_else(|_| "null".to_owned()))
        }
        "tools.save" => {
            let id = body_str(&body_value, "id");
            let output = body_str(&body_value, "output");
            let path = body_str(&body_value, "path");
            let bytes = image_preview::extract_output_bytes(id, output)
                .unwrap_or_else(|| output.as_bytes().to_vec());
            files::write_bytes(Path::new(path), &bytes)?;
            Ok("{}".to_owned())
        }
        "shell.update_prefs" => {
            store::update_prefs(&body_value)?;
            Ok("{}".to_owned())
        }
        "shell.clear_history" => {
            store::clear_history()?;
            Ok("{}".to_owned())
        }
        "shell.history" => {
            let limit = usize::try_from(body_u64(&body_value, "limit")).unwrap_or(200);
            Ok(Value::Array(store::history_rows(limit)).to_string())
        }
        "shell.check_update" => {
            let current = body_str(&body_value, "currentVersion").to_owned();
            let outcome = blocking(move || store::fetch_update_manifest(&current))
                .await
                .map_err(|error| format!("更新检查中断: {error}"))?;
            let value = match outcome {
                Ok(Some((version, notes))) => {
                    json!({ "status": "available", "version": version, "notes": notes })
                }
                Ok(None) => json!({ "status": "latest" }),
                Err(message) => json!({ "status": "error", "message": message }),
            };
            Ok(value.to_string())
        }
        "shell.file_assoc" => match body_str(&body_value, "action") {
            "register" => {
                let exe = std::env::current_exe().map_err(|error| error.to_string())?;
                file_assoc::register(&exe)?;
                Ok(json!({ "ok": true, "registered": true }).to_string())
            }
            "unregister" => {
                file_assoc::unregister()?;
                Ok(json!({ "ok": true, "registered": false }).to_string())
            }
            _ => Ok(json!({ "registered": file_assoc::is_registered() }).to_string()),
        },
        "files.pick" => {
            let request: OpenRequest =
                serde_json::from_value(body_value).map_err(|error| error.to_string())?;
            let picked = files::choose_files(request).await?;
            let paths: Vec<String> = picked
                .unwrap_or_default()
                .into_iter()
                .map(|path| path.display().to_string())
                .collect();
            Ok(json!(paths).to_string())
        }
        "files.pick_folder" => {
            let title = body_str(&body_value, "title").to_owned();
            let picked = files::choose_folder(&title).await?;
            Ok(match picked {
                Some(path) => json_string(&path.display().to_string()),
                None => "null".to_owned(),
            })
        }
        "files.pick_save" => {
            let request: SaveRequest =
                serde_json::from_value(body_value).map_err(|error| error.to_string())?;
            let picked = files::save_file(request).await?;
            Ok(match picked {
                Some(path) => json_string(&path.display().to_string()),
                None => "null".to_owned(),
            })
        }
        "files.resolve_drop" => {
            let uris: Vec<String> = body_value
                .get("uris")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let paths: Vec<String> = files::dropped_paths(&uris)
                .into_iter()
                .map(|path| path.display().to_string())
                .collect();
            Ok(json!(paths).to_string())
        }
        "files.read_text" => {
            let path = body_str(&body_value, "path");
            let max_bytes = body_u64(&body_value, "maxBytes");
            let max_bytes = if max_bytes == 0 {
                workspaces::MAX_EDITOR_BYTES
            } else {
                max_bytes
            };
            let file = Path::new(path);
            let mtime_ms = std::fs::metadata(file)
                .ok()
                .and_then(|meta| meta.modified().ok())
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map_or(0, |duration| {
                    u64::try_from(duration.as_millis()).unwrap_or(0)
                });
            let content = files::read_text(file, max_bytes)?;
            Ok(json!({
                "content": content,
                "bytes": content.len(),
                "mtimeMs": mtime_ms,
            })
            .to_string())
        }
        "files.write_text" => {
            let path = body_str(&body_value, "path");
            let content = body_str(&body_value, "content");
            snapshot_before_overwrite(path);
            files::write_bytes(Path::new(path), content.as_bytes())?;
            Ok(json!({ "bytes": content.len() }).to_string())
        }
        "files.history_list" => {
            let path = body_str(&body_value, "path");
            let snapshots = history_store().list_snapshots(path);
            serde_json::to_string(&snapshots).map_err(|error| error.to_string())
        }
        "files.history_read" => {
            let path = body_str(&body_value, "path").to_owned();
            let id = body_str(&body_value, "id").to_owned();
            let bytes = history_store()
                .read_snapshot(&path, &id)
                .map_err(|error| format!("读取历史快照失败: {error}"))?;
            let encoding = qraft_runtime::media::text_encoding::detect_encoding(&bytes).to_owned();
            let content = qraft_runtime::media::text_encoding::decode_text(&bytes, &encoding);
            Ok(json!({
                "id": id,
                "content": content,
                "encoding": encoding,
                "bytes": bytes.len(),
            })
            .to_string())
        }
        "files.history_clear" => {
            let path = body_str(&body_value, "path");
            history_store()
                .clear_snapshots(path)
                .map_err(|error| format!("清空历史快照失败: {error}"))?;
            Ok("{}".to_owned())
        }
        "files.read_dir" => {
            let entries = read_dir_entries(body_str(&body_value, "path"))?;
            Ok(Value::Array(entries).to_string())
        }
        "files.create_entry" => {
            let path = create_entry(body_str(&body_value, "path"), body_str(&body_value, "kind"))?;
            Ok(json_string(&path))
        }
        "files.rename_entry" => {
            let path = rename_entry(
                body_str(&body_value, "path"),
                body_str(&body_value, "newName"),
            )?;
            Ok(json_string(&path))
        }
        "files.delete_entry" => {
            delete_entry(body_str(&body_value, "path"))?;
            Ok("{}".to_owned())
        }
        "files.reveal_entry" => {
            let path = body_str(&body_value, "path");
            #[cfg(target_os = "windows")]
            {
                use std::os::windows::process::CommandExt as _;
                let _ = std::process::Command::new("explorer")
                    .arg(format!("/select,{path}"))
                    .creation_flags(0x0800_0000)
                    .spawn();
            }
            #[cfg(not(target_os = "windows"))]
            {
                let _ = path;
            }
            Ok("{}".to_owned())
        }
        "large_file.info" => {
            let path = body_str(&body_value, "path").to_owned();
            let scan_id = body_str(&body_value, "scanId").to_owned();
            let task = register_large_task(&scan_id);
            let worker = task.clone();
            let result = blocking(move || -> Result<String, String> {
                let progress_worker = worker.clone();
                let on_progress = move |scanned: u64, total: u64| {
                    progress_worker.scanned.store(scanned, Ordering::Relaxed);
                    progress_worker.total.store(total, Ordering::Relaxed);
                };
                let info = large_file::scan_large_file(&path, &on_progress, &worker.token)
                    .map_err(|error| error.to_string())?;
                serde_json::to_string(&info).map_err(|error| error.to_string())
            })
            .await
            .map_err(|error| format!("大文件索引中断: {error}"))?;
            unregister_large_task(&scan_id);
            result
        }
        "large_file.lines" => {
            let path = body_str(&body_value, "path").to_owned();
            let encoding = body_str(&body_value, "encoding").to_owned();
            let anchor_offset = body_u64(&body_value, "anchorOffset");
            let anchor_line = body_u64(&body_value, "anchorLine");
            let target_line = body_u64(&body_value, "targetLine");
            let max_lines = body_u64(&body_value, "maxLines").max(1);
            blocking(move || -> Result<String, String> {
                let encoding = if encoding.trim().is_empty() {
                    None
                } else {
                    Some(encoding.as_str())
                };
                let window = large_file::read_file_lines(
                    &path,
                    encoding,
                    anchor_offset,
                    anchor_line,
                    target_line,
                    max_lines,
                )
                .map_err(|error| error.to_string())?;
                serde_json::to_string(&window).map_err(|error| error.to_string())
            })
            .await
            .map_err(|error| format!("读取大文件行窗口中断: {error}"))?
        }
        "large_file.search" => {
            let path = body_str(&body_value, "path").to_owned();
            let needle = body_str(&body_value, "needle").to_owned();
            let case_sensitive = body_value
                .get("caseSensitive")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let max_hits =
                usize::try_from(body_u64(&body_value, "maxHits").clamp(1, 1000)).unwrap_or(100);
            let scan_id = body_str(&body_value, "scanId").to_owned();
            let task = register_large_task(&scan_id);
            let worker = task.clone();
            let result = blocking(move || -> Result<String, String> {
                let progress_worker = worker.clone();
                let on_progress = move |scanned: u64, total: u64| {
                    progress_worker.scanned.store(scanned, Ordering::Relaxed);
                    progress_worker.total.store(total, Ordering::Relaxed);
                };
                let found = large_file::search_large_file(
                    &path,
                    &needle,
                    case_sensitive,
                    max_hits,
                    &on_progress,
                    &worker.token,
                )
                .map_err(|error| error.to_string())?;
                serde_json::to_string(&found).map_err(|error| error.to_string())
            })
            .await
            .map_err(|error| format!("大文件搜索中断: {error}"))?;
            unregister_large_task(&scan_id);
            result
        }
        "large_file.cancel" => {
            let scan_id = body_str(&body_value, "scanId");
            let cancelled = large_tasks().lock().ok().is_some_and(|map| {
                map.get(scan_id).is_some_and(|task| {
                    task.token.cancel();
                    true
                })
            });
            Ok(json!({ "cancelled": cancelled }).to_string())
        }
        "large_file.progress" => {
            let scan_id = body_str(&body_value, "scanId");
            let value = large_tasks()
                .lock()
                .ok()
                .and_then(|map| {
                    map.get(scan_id).map(|task| {
                        json!({
                            "scanned": task.scanned.load(Ordering::Relaxed),
                            "total": task.total.load(Ordering::Relaxed),
                        })
                    })
                })
                .unwrap_or(Value::Null);
            Ok(value.to_string())
        }
        "files.read_text_encoded" => {
            let path = body_str(&body_value, "path").to_owned();
            let max_bytes = body_u64(&body_value, "maxBytes");
            let max_bytes = if max_bytes == 0 {
                workspaces::MAX_EDITOR_BYTES
            } else {
                max_bytes
            };
            let requested = body_str(&body_value, "encoding").to_owned();
            let allow_lossy = body_value
                .get("allowLossy")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let result = blocking(move || -> Result<String, String> {
                let file = Path::new(&path);
                let bytes = files::read_bytes(file, max_bytes)?;
                if !allow_lossy && files::looks_binary(&bytes) {
                    return Err(format!(
                        "ERR_BINARY_FILE: {}",
                        crate::i18n::tr("检测到二进制文件，可能无法按文本正常显示")
                    ));
                }
                let encoding = if requested.is_empty() || requested == "auto" {
                    qraft_runtime::media::text_encoding::detect_encoding(&bytes).to_owned()
                } else if qraft_runtime::media::text_encoding::is_supported_encoding(&requested) {
                    requested
                } else {
                    return Err(format!("不支持的编码: {requested}"));
                };
                let content = qraft_runtime::media::text_encoding::decode_text(&bytes, &encoding);
                Ok(json!({
                    "content": content,
                    "bytes": bytes.len(),
                    "mtimeMs": file_mtime_ms(file),
                    "encoding": encoding,
                })
                .to_string())
            })
            .await
            .map_err(|error| format!("读取任务中断: {error}"))??;
            Ok(result)
        }
        "files.write_text_encoded" => {
            let path = body_str(&body_value, "path").to_owned();
            let content = body_str(&body_value, "content").to_owned();
            let encoding = body_str(&body_value, "encoding").to_owned();
            let encoding = if encoding.is_empty() {
                "utf-8".to_owned()
            } else {
                encoding
            };
            let expected = body_u64(&body_value, "expectedMtimeMs");
            let force = body_value
                .get("force")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let result = blocking(move || -> Result<String, String> {
                let file = Path::new(&path);
                if !force && expected > 0 {
                    let current = file_mtime_ms(file);
                    if current != expected {
                        return Err(format!(
                            "ERR_FILE_MODIFIED: 文件已被外部修改（磁盘 {current}，基准 {expected}）"
                        ));
                    }
                }
                let bytes = qraft_runtime::media::text_encoding::encode_text(&content, &encoding)
                    .map_err(|error| error.to_string())?;
                snapshot_before_overwrite(&path);
                files::write_bytes(file, &bytes)?;
                Ok(json!({
                    "bytes": bytes.len(),
                    "mtimeMs": file_mtime_ms(file),
                })
                .to_string())
            })
            .await
            .map_err(|error| format!("写入任务中断: {error}"))??;
            Ok(result)
        }
        "files.stat" => {
            let path = Path::new(body_str(&body_value, "path"));
            let meta = std::fs::metadata(path).ok();
            Ok(json!({
                "exists": meta.is_some(),
                "mtimeMs": file_mtime_ms(path),
                "bytes": meta.map_or(0, |value| value.len()),
            })
            .to_string())
        }
        "files.stat_many" => {
            let paths: Vec<String> = body_value
                .get("paths")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let result = blocking(move || {
                paths
                    .into_iter()
                    .map(|item| {
                        let path = Path::new(&item);
                        let meta = std::fs::metadata(path).ok();
                        json!({
                            "exists": meta.is_some(),
                            "mtimeMs": file_mtime_ms(path),
                            "bytes": meta.map_or(0, |value| value.len()),
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .await
            .map_err(|error| format!("文件状态任务中断: {error}"))?;
            Ok(Value::Array(result).to_string())
        }
        "editor.load" => Ok(workspaces::load_editor_workspace().to_string()),
        "editor.save" => {
            workspaces::save_editor_workspace(&body_value)?;
            Ok("{}".to_owned())
        }
        "markdown.mermaid" => {
            let source = body_str(&body_value, "source");
            let dark = body_value
                .get("dark")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let rendered = workspaces::mermaid_render(source, dark);
            Ok(serde_json::to_string(&rendered).unwrap_or_else(|_| "null".to_owned()))
        }
        "markdown.html" => {
            let title = body_str(&body_value, "title");
            let source = body_str(&body_value, "source");
            Ok(json_string(&workspaces::markdown_html(title, source)))
        }
        "markdown.save_ui" => {
            let ui = body_value.get("ui").unwrap_or(&body_value);
            workspaces::save_markdown_ui(ui);
            Ok("{}".to_owned())
        }
        "markdown.save_image" => {
            let base64 = body_str(&body_value, "base64");
            let ext = body_str(&body_value, "ext");
            let name = workspaces::markdown_save_image(base64, ext)?;
            Ok(json_string(&name))
        }
        "markdown.read_image" => {
            let name = body_str(&body_value, "name");
            let base64 = workspaces::markdown_read_image(name)?;
            Ok(json_string(&base64))
        }
        "prefs.load_tool" => {
            let key = body_str(&body_value, "key");
            Ok(match store::load_tool_pref(key) {
                Some(value) => value.to_string(),
                None => "null".to_owned(),
            })
        }
        "prefs.save_tool" => {
            let key = body_str(&body_value, "key");
            let value = body_value.get("value").cloned().unwrap_or(Value::Null);
            store::save_tool_pref(key, &value);
            Ok("{}".to_owned())
        }
        "pdf.open" => {
            let path = body_str(&body_value, "path");
            Ok(workspaces::pdf_open(Path::new(path))?.to_string())
        }
        "pdf.render" => {
            let tab_id = body_u64(&body_value, "tabId");
            let page = u32::try_from(body_u64(&body_value, "page")).unwrap_or(0);
            let zoom = u16::try_from(body_u64(&body_value, "zoom")).unwrap_or(100);
            let result = blocking(move || workspaces::pdf_render(tab_id, page, zoom))
                .await
                .map_err(|error| format!("渲染任务中断: {error}"))??;
            Ok(result.to_string())
        }
        "pdf.text" => {
            let tab_id = body_u64(&body_value, "tabId");
            let text = blocking(move || workspaces::pdf_text(tab_id))
                .await
                .map_err(|error| format!("读取任务中断: {error}"))??;
            Ok(json_string(&text))
        }
        "pdf.save" => {
            let tab_id = body_u64(&body_value, "tabId");
            let path = body_str(&body_value, "path").to_owned();
            let values: BTreeMap<String, String> = string_map(body_value.get("values"));
            let overlays = serde_json::from_value::<Vec<workspaces::OverlayDto>>(
                body_value
                    .get("overlays")
                    .cloned()
                    .unwrap_or_else(|| json!([])),
            )
            .map_err(|error| format!("标注参数非法: {error}"))?;
            let result = blocking(move || {
                workspaces::pdf_save(tab_id, Path::new(&path), &values, &overlays)
            })
            .await
            .map_err(|error| format!("保存任务中断: {error}"))??;
            Ok(result.to_string())
        }
        "pdf.extract" => {
            let tab_id = body_u64(&body_value, "tabId");
            let range = body_str(&body_value, "range").to_owned();
            let path = body_str(&body_value, "path").to_owned();
            blocking(move || workspaces::pdf_extract(tab_id, &range, Path::new(&path)))
                .await
                .map_err(|error| format!("提取任务中断: {error}"))??;
            Ok("{}".to_owned())
        }
        "pdf.merge" => {
            let paths: Vec<String> = body_value
                .get("paths")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_owned)
                        .collect()
                })
                .unwrap_or_default();
            let path = body_str(&body_value, "path").to_owned();
            blocking(move || workspaces::pdf_merge(&paths, Path::new(&path)))
                .await
                .map_err(|error| format!("合并任务中断: {error}"))??;
            Ok("{}".to_owned())
        }
        "pdf.merge_tabs" => {
            let tab_ids: Vec<u64> = body_value
                .get("tabIds")
                .and_then(Value::as_array)
                .map(|items| items.iter().filter_map(Value::as_u64).collect())
                .unwrap_or_default();
            let path = body_str(&body_value, "path").to_owned();
            blocking(move || workspaces::pdf_merge_tabs(&tab_ids, Path::new(&path)))
                .await
                .map_err(|error| format!("合并任务中断: {error}"))??;
            Ok("{}".to_owned())
        }
        "pdf.export_png" => {
            let tab_id = body_u64(&body_value, "tabId");
            let page = u32::try_from(body_u64(&body_value, "page")).unwrap_or(1);
            let zoom = u16::try_from(body_u64(&body_value, "zoom")).unwrap_or(100);
            let format = body_str(&body_value, "format").to_owned();
            let path = body_str(&body_value, "path").to_owned();
            blocking(move || {
                workspaces::pdf_export_page(tab_id, page, zoom, &format, Path::new(&path))
            })
            .await
            .map_err(|error| format!("导出任务中断: {error}"))??;
            Ok("{}".to_owned())
        }
        "pdf.export_text" => {
            let tab_id = body_u64(&body_value, "tabId");
            let path = body_str(&body_value, "path").to_owned();
            blocking(move || workspaces::pdf_export_text(tab_id, Path::new(&path)))
                .await
                .map_err(|error| format!("导出任务中断: {error}"))??;
            Ok("{}".to_owned())
        }
        "pdf.close" => {
            workspaces::pdf_close(body_u64(&body_value, "tabId"));
            Ok("{}".to_owned())
        }
        "office.open" => {
            let path = body_str(&body_value, "path");
            Ok(workspaces::office_open(Path::new(path))?.to_string())
        }
        "office.save" => {
            let tab_id = body_u64(&body_value, "tabId");
            let path = body_str(&body_value, "path").to_owned();
            let data: workspaces::OfficeDataDto =
                serde_json::from_value(body_value.get("data").cloned().unwrap_or(Value::Null))
                    .map_err(|error| format!("文档数据非法: {error}"))?;
            let result = blocking(move || workspaces::office_save(tab_id, Path::new(&path), &data))
                .await
                .map_err(|error| format!("保存任务中断: {error}"))??;
            Ok(result.to_string())
        }
        "office.plain_text" => {
            let tab_id = body_u64(&body_value, "tabId");
            let data: workspaces::OfficeDataDto =
                serde_json::from_value(body_value.get("data").cloned().unwrap_or(Value::Null))
                    .map_err(|error| format!("文档数据非法: {error}"))?;
            let text = blocking(move || workspaces::office_plain_text(tab_id, &data))
                .await
                .map_err(|error| format!("导出任务中断: {error}"))?;
            Ok(json_string(&text))
        }
        "office.sheet_csv" => {
            let truncated = body_value
                .get("truncated")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let sheets: Vec<workspaces::SheetDto> = serde_json::from_value(
                body_value
                    .get("sheets")
                    .cloned()
                    .unwrap_or_else(|| json!([])),
            )
            .map_err(|error| format!("工作表数据非法: {error}"))?;
            let sheet_index = usize::try_from(body_u64(&body_value, "sheetIndex")).unwrap_or(0);
            let csv = workspaces::office_sheet_csv(truncated, &sheets, sheet_index)?;
            Ok(json_string(&csv))
        }
        "office.close" => {
            workspaces::office_close(body_u64(&body_value, "tabId"));
            Ok("{}".to_owned())
        }
        "shell.fonts" => {
            let fonts = blocking(fonts::list_system_fonts)
                .await
                .map_err(|error| format!("字体枚举中断: {error}"))?;
            Ok(json!(fonts).to_string())
        }
        "shell.reset_prefs" => {
            store::reset_prefs_section(body_str(&body_value, "section"))?;
            Ok("{}".to_owned())
        }
        "ip.lookup" => {
            let ip = body_value
                .get("ip")
                .and_then(Value::as_str)
                .map(str::to_owned);
            let data = blocking(move || ip_lookup::lookup(ip.as_deref()))
                .await
                .map_err(|error| format!("归属地查询中断: {error}"))??;
            Ok(data.to_string())
        }
        "json.query" => {
            let doc = body_str(&body_value, "doc").to_owned();
            let expression = body_str(&body_value, "expression").to_owned();
            let engine =
                crate::logic::json_query::QueryEngine::parse(body_str(&body_value, "engine"));
            let output = blocking(move || -> Result<String, String> {
                let parsed: Value = serde_json::from_str(&doc)
                    .map_err(|error| format!("JSON 解析失败: {error}"))?;
                let value = match crate::logic::json_query::run_query(&parsed, engine, &expression)
                {
                    Ok(result) => json!({ "ok": true, "result": result }),
                    Err(error) => json!({ "ok": false, "error": error }),
                };
                Ok(value.to_string())
            })
            .await
            .map_err(|error| format!("JSON 查询中断: {error}"))??;
            Ok(output)
        }
        "json.repair" => {
            let input = body_str(&body_value, "input").to_owned();
            let result = blocking(move || handlers::json_repair(&input))
                .await
                .map_err(|error| format!("JSON 修复中断: {error}"))?;
            Ok(result.to_string())
        }
        "json.diagnose" => {
            let input = body_str(&body_value, "input").to_owned();
            let result = blocking(move || handlers::json_diagnose(&input))
                .await
                .map_err(|error| format!("JSON 诊断中断: {error}"))?;
            Ok(result.to_string())
        }
        "regex.live" => {
            let input: regex_lab::RegexLiveInput = serde_json::from_value(body_value)
                .map_err(|error| format!("正则参数非法: {error}"))?;
            let output = blocking(move || regex_lab::regex_live_inner(&input))
                .await
                .map_err(|error| format!("正则计算中断: {error}"))?;
            serde_json::to_string(&output).map_err(|error| error.to_string())
        }
        "regex.tests" => {
            let pattern = body_str(&body_value, "pattern").to_owned();
            let flags = body_str(&body_value, "flags").to_owned();
            let cases: Vec<regex_lab::RegexTestCase> = serde_json::from_value(
                body_value
                    .get("cases")
                    .cloned()
                    .unwrap_or_else(|| json!([])),
            )
            .map_err(|error| format!("测试用例非法: {error}"))?;
            let output = blocking(move || regex_lab::regex_tests_inner(&pattern, &flags, &cases))
                .await
                .map_err(|error| format!("测试中断: {error}"))?;
            serde_json::to_string(&output).map_err(|error| error.to_string())
        }
        "regex.codegen" => {
            let language: regex_lab::CodegenLanguage =
                serde_json::from_value(json!(body_str(&body_value, "language")))
                    .map_err(|error| format!("代码生成语言非法: {error}"))?;
            let pattern = body_str(&body_value, "pattern").to_owned();
            let flags = body_str(&body_value, "flags").to_owned();
            let substitution = body_value
                .get("substitution")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
                .map(str::to_owned);
            let output = blocking(move || {
                regex_lab::codegen_inner(language, &pattern, &flags, substitution.as_deref())
            })
            .await
            .map_err(|error| format!("代码生成中断: {error}"))?;
            serde_json::to_string(&output).map_err(|error| error.to_string())
        }
        "regex.debug" => {
            let pattern = body_str(&body_value, "pattern").to_owned();
            let flags = body_str(&body_value, "flags").to_owned();
            let text = body_str(&body_value, "text").to_owned();
            let output = blocking(move || regex_lab::regex_debug_inner(&pattern, &flags, &text))
                .await
                .map_err(|error| format!("调试回放中断: {error}"))?;
            serde_json::to_string(&output).map_err(|error| error.to_string())
        }
        "text.op" => {
            let input = body_str(&body_value, "input").to_owned();
            let params = string_map(body_value.get("params"));
            let value = blocking(move || handlers::text_op(&input, &params))
                .await
                .map_err(|error| format!("文本处理中断: {error}"))??;
            Ok(value.to_string())
        }
        "files.save_base64" => {
            let path = body_str(&body_value, "path");
            let data = body_str(&body_value, "data").trim();
            let body = if let Some(rest) = data.strip_prefix("data:") {
                rest.split_once(',').map_or(rest, |(_, value)| value)
            } else {
                data
            };
            let cleaned: String = body.chars().filter(|ch| !ch.is_whitespace()).collect();
            let bytes = STANDARD
                .decode(cleaned.as_bytes())
                .or_else(|_| URL_SAFE.decode(cleaned.as_bytes()))
                .map_err(|error| format!("Base64 解码失败: {error}"))?;
            files::write_bytes(Path::new(path), &bytes)?;
            Ok(json!({ "bytes": bytes.len() }).to_string())
        }
        "folder.start" => {
            let path = body_str(&body_value, "path").trim().to_owned();
            if path.is_empty() {
                return Err("请填写文件夹路径".to_owned());
            }
            let params = string_map(body_value.get("params"));
            let requested_id = body_str(&body_value, "scanId").to_owned();
            let scan_id = if requested_id.is_empty() {
                let millis = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()
                    .map_or(0, |duration| duration.as_millis());
                format!("folder-{millis}")
            } else {
                requested_id
            };
            let task = Arc::new(FolderTask {
                token: CancellationToken::new(),
                processed: AtomicU64::new(0),
                message: Mutex::new(String::new()),
                result: Mutex::new(None),
                done: AtomicBool::new(false),
            });
            if let Ok(mut map) = folder_tasks().lock() {
                map.insert(scan_id.clone(), task.clone());
            }
            let service = ToolService::global().ok_or_else(|| "工具运行时创建失败".to_owned())?;
            let json_params = spec::build_params("folder_analyzer", &params);
            let map: HashMap<String, Value> = json_params.into_iter().collect();
            let input = service::input_path(path.clone(), map);
            let worker = task.clone();
            let history_input = path;
            let started = Instant::now();
            let outcome = service.execute_stream(
                "folder_analyzer",
                input,
                task.token.clone(),
                move |event| match event {
                    Ok(StreamEvent::Progress {
                        processed, message, ..
                    }) => {
                        worker.processed.store(processed, Ordering::Relaxed);
                        if let Ok(mut guard) = worker.message.lock() {
                            *guard = message;
                        }
                    }
                    Ok(StreamEvent::Chunk { .. }) => {}
                    Ok(StreamEvent::Done { output }) => {
                        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
                        let alerts: Vec<String> =
                            output.alerts.iter().map(|a| a.message.clone()).collect();
                        let extra = output.extra.unwrap_or(Value::Null);
                        let value = json!({
                            "ok": true,
                            "output": output.text,
                            "error": null,
                            "elapsedMs": elapsed,
                            "extra": extra,
                            "alerts": alerts,
                        });
                        if let Ok(mut guard) = worker.result.lock() {
                            *guard = Some(Ok(value));
                        }
                        worker.done.store(true, Ordering::Relaxed);
                        if let Some(service) = ToolService::global() {
                            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                            service.record_history(
                                "folder_analyzer",
                                &history_input,
                                &output.text,
                                elapsed.round() as u64,
                            );
                        }
                    }
                    Ok(StreamEvent::Error { error }) | Err(error) => {
                        if let Ok(mut guard) = worker.result.lock() {
                            *guard = Some(Err(error.to_string()));
                        }
                        worker.done.store(true, Ordering::Relaxed);
                    }
                },
            );
            if let Err(error) = outcome {
                if let Ok(mut map) = folder_tasks().lock() {
                    map.remove(&scan_id);
                }
                return Err(error.to_string());
            }
            Ok(json!({ "scanId": scan_id }).to_string())
        }
        "folder.poll" => {
            let scan_id = body_str(&body_value, "scanId");
            let task = folder_tasks()
                .lock()
                .ok()
                .and_then(|map| map.get(scan_id).cloned());
            let Some(task) = task else {
                return Ok("null".to_owned());
            };
            let processed = task.processed.load(Ordering::Relaxed);
            let message = task.message.lock().map(|m| m.clone()).unwrap_or_default();
            if task.done.load(Ordering::Relaxed) {
                let result = task.result.lock().ok().and_then(|mut guard| guard.take());
                if let Ok(mut map) = folder_tasks().lock() {
                    map.remove(scan_id);
                }
                let value = match result {
                    Some(Ok(payload)) => json!({
                        "done": true,
                        "processed": processed,
                        "message": message,
                        "result": payload,
                    }),
                    Some(Err(error)) => json!({
                        "done": true,
                        "processed": processed,
                        "message": message,
                        "error": error,
                    }),
                    None => json!({
                        "done": true,
                        "processed": processed,
                        "message": message,
                        "error": "分析结果丢失",
                    }),
                };
                return Ok(value.to_string());
            }
            Ok(json!({
                "done": false,
                "processed": processed,
                "message": message,
            })
            .to_string())
        }
        "folder.cancel" => {
            let scan_id = body_str(&body_value, "scanId");
            let cancelled = folder_tasks().lock().ok().is_some_and(|map| {
                map.get(scan_id).is_some_and(|task| {
                    task.token.cancel();
                    true
                })
            });
            Ok(json!({ "cancelled": cancelled }).to_string())
        }
        "hash.start" => {
            let path = body_str(&body_value, "path").trim().to_owned();
            if path.is_empty() {
                return Err("请填写文件路径".to_owned());
            }
            let params = string_map(body_value.get("params"));
            let requested_id = body_str(&body_value, "scanId").to_owned();
            let scan_id = if requested_id.is_empty() {
                let millis = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .ok()
                    .map_or(0, |duration| duration.as_millis());
                format!("hash-{millis}")
            } else {
                requested_id
            };
            let task = Arc::new(HashTask {
                token: CancellationToken::new(),
                processed: AtomicU64::new(0),
                total: AtomicU64::new(0),
                percent: AtomicU64::new(0),
                result: Mutex::new(None),
                done: AtomicBool::new(false),
            });
            if let Ok(mut map) = hash_tasks().lock() {
                map.insert(scan_id.clone(), task.clone());
            }
            let service = ToolService::global().ok_or_else(|| "工具运行时创建失败".to_owned())?;
            let json_params = spec::build_params("hash_calculator", &params);
            let map: HashMap<String, Value> = json_params.into_iter().collect();
            let input = service::input_path(path.clone(), map);
            let worker = task.clone();
            let started = Instant::now();
            let outcome = service.execute_stream(
                "hash_calculator",
                input,
                task.token.clone(),
                move |event| match event {
                    Ok(StreamEvent::Progress {
                        processed,
                        total,
                        percent,
                        ..
                    }) => {
                        worker.processed.store(processed, Ordering::Relaxed);
                        worker.total.store(total, Ordering::Relaxed);
                        worker.percent.store(u64::from(percent), Ordering::Relaxed);
                    }
                    Ok(StreamEvent::Chunk { .. }) => {}
                    Ok(StreamEvent::Done { output }) => {
                        let elapsed = started.elapsed().as_secs_f64() * 1000.0;
                        let alerts: Vec<String> =
                            output.alerts.iter().map(|a| a.message.clone()).collect();
                        let extra = output.extra.unwrap_or(Value::Null);
                        let value = json!({
                            "ok": true,
                            "output": output.text,
                            "error": null,
                            "elapsedMs": elapsed,
                            "extra": extra,
                            "alerts": alerts,
                        });
                        if let Ok(mut guard) = worker.result.lock() {
                            *guard = Some(Ok(value));
                        }
                        worker.done.store(true, Ordering::Relaxed);
                        // 单元测试不落历史（避免未设 QRAFT_APP_IDENTIFIER 时写入真实数据目录）。
                        #[cfg(not(test))]
                        if let Some(service) = ToolService::global() {
                            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                            service.record_history(
                                "hash_calculator",
                                &path,
                                &output.text,
                                elapsed.round() as u64,
                            );
                        }
                    }
                    Ok(StreamEvent::Error { error }) | Err(error) => {
                        if let Ok(mut guard) = worker.result.lock() {
                            *guard = Some(Err(error.to_string()));
                        }
                        worker.done.store(true, Ordering::Relaxed);
                    }
                },
            );
            if let Err(error) = outcome {
                if let Ok(mut map) = hash_tasks().lock() {
                    map.remove(&scan_id);
                }
                return Err(error.to_string());
            }
            Ok(json!({ "scanId": scan_id }).to_string())
        }
        "hash.poll" => {
            let scan_id = body_str(&body_value, "scanId");
            let task = hash_tasks()
                .lock()
                .ok()
                .and_then(|map| map.get(scan_id).cloned());
            let Some(task) = task else {
                return Ok("null".to_owned());
            };
            let processed = task.processed.load(Ordering::Relaxed);
            let total = task.total.load(Ordering::Relaxed);
            let percent = task.percent.load(Ordering::Relaxed);
            if task.done.load(Ordering::Relaxed) {
                let result = task.result.lock().ok().and_then(|mut guard| guard.take());
                if let Ok(mut map) = hash_tasks().lock() {
                    map.remove(scan_id);
                }
                let value = match result {
                    Some(Ok(payload)) => json!({
                        "done": true,
                        "processed": processed,
                        "total": total,
                        "percent": percent,
                        "result": payload,
                    }),
                    Some(Err(error)) => json!({
                        "done": true,
                        "processed": processed,
                        "total": total,
                        "percent": percent,
                        "error": error,
                    }),
                    None => json!({
                        "done": true,
                        "processed": processed,
                        "total": total,
                        "percent": percent,
                        "error": "哈希结果丢失",
                    }),
                };
                return Ok(value.to_string());
            }
            Ok(json!({
                "done": false,
                "processed": processed,
                "total": total,
                "percent": percent,
            })
            .to_string())
        }
        "hash.cancel" => {
            let scan_id = body_str(&body_value, "scanId");
            let cancelled = hash_tasks().lock().ok().is_some_and(|map| {
                map.get(scan_id).is_some_and(|task| {
                    task.token.cancel();
                    true
                })
            });
            Ok(json!({ "cancelled": cancelled }).to_string())
        }
        "platform.save_window_state" => {
            let snapshot: platform::WindowSnapshot =
                serde_json::from_value(body_value).map_err(|error| error.to_string())?;
            platform::save_snapshot(snapshot)?;
            Ok("{}".to_owned())
        }
        other => Err(format!("未知路由: {other}")),
    }
}

/// 同步路由小工具：语言名推断。
pub fn language_for_path(path: &str) -> String {
    workspaces::language_for_path(Path::new(path)).to_owned()
}

/// 同步路由小工具：设置语言。
pub fn set_language(lang: &str) {
    crate::i18n::set_language_flag(Lang::parse(lang));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bootstrap_contains_catalog_and_specs() {
        let value: Value = serde_json::from_str(&bootstrap()).expect("bootstrap json");
        assert_eq!(
            value["catalog"].as_array().map(Vec::len),
            Some(catalog::ENTRIES.len())
        );
        assert_eq!(value["categories"].as_array().map(Vec::len), Some(8));
        assert_eq!(
            value["specs"].as_object().map(serde_json::Map::len),
            Some(46)
        );
        assert!(value["specs"]["base64_codec"]["options"].is_array());
        assert_eq!(value["defaultToolId"], "text_editor");
    }

    #[test]
    fn tool_specs_include_samples_and_defaults() {
        for entry in catalog::tools() {
            let spec = spec_json(entry.id);
            assert!(spec["inputLabel"].is_string(), "{}", entry.id);
            assert!(spec["sample"]["params"].is_object(), "{}", entry.id);
            assert!(
                spec["options"].as_array().is_some_and(|options| {
                    options.len() == spec::default_params(entry.id).len()
                }),
                "{}",
                entry.id
            );
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn all_46_tools_pass_smoke_samples() {
        let report = smoke_tools();
        assert_eq!(report["total"], 46);
        assert_eq!(report["pass"], 46, "failed: {}", report["failed"]);
        assert_eq!(report["fail"], 0);
    }

    #[test]
    fn hash_stream_reports_progress_and_cancel() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("payload.bin");
        std::fs::write(&path, vec![0xab_u8; 256 * 1024]).expect("write payload");
        let started = futures::executor::block_on(request(
            "hash.start".to_owned(),
            json!({
                "path": path.display().to_string(),
                "params": { "algorithm": "sha256" }
            })
            .to_string(),
        ))
        .expect("hash.start");
        let scan_id = serde_json::from_str::<Value>(&started).expect("json")["scanId"]
            .as_str()
            .expect("scanId")
            .to_owned();
        let mut finished = None;
        for _ in 0..600 {
            let raw = futures::executor::block_on(request(
                "hash.poll".to_owned(),
                json!({ "scanId": scan_id }).to_string(),
            ))
            .expect("hash.poll");
            let value: Value = serde_json::from_str(&raw).expect("poll json");
            if value["done"].as_bool() == Some(true) {
                finished = Some(value);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let value = finished.expect("hash task should finish");
        let output = value["result"]["output"].as_str().unwrap_or("");
        assert_eq!(output.len(), 64, "sha256 hex: {output}");
        assert_eq!(value["total"].as_u64(), Some(256 * 1024));

        // 立即取消也要能拿到终态（已取消或恰好完成均合法）。
        let started = futures::executor::block_on(request(
            "hash.start".to_owned(),
            json!({
                "path": path.display().to_string(),
                "params": { "algorithm": "md5" }
            })
            .to_string(),
        ))
        .expect("hash.start 2");
        let scan_id = serde_json::from_str::<Value>(&started).expect("json")["scanId"]
            .as_str()
            .expect("scanId")
            .to_owned();
        let cancel_raw = futures::executor::block_on(request(
            "hash.cancel".to_owned(),
            json!({ "scanId": scan_id }).to_string(),
        ))
        .expect("hash.cancel");
        let cancelled: Value = serde_json::from_str(&cancel_raw).expect("cancel json");
        assert_eq!(cancelled["cancelled"].as_bool(), Some(true));
        let mut done = false;
        for _ in 0..600 {
            let raw = futures::executor::block_on(request(
                "hash.poll".to_owned(),
                json!({ "scanId": scan_id }).to_string(),
            ))
            .expect("hash.poll 2");
            let value: Value = serde_json::from_str(&raw).expect("poll json 2");
            if value["done"].as_bool() == Some(true) {
                done = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(done, "cancelled hash task should reach a terminal state");
    }

    #[test]
    fn unknown_route_is_rejected() {
        let error = futures::executor::block_on(request("nope".to_owned(), "{}".to_owned()))
            .expect_err("unknown route");
        assert!(error.contains("未知路由"));
    }

    #[test]
    fn folder_operations_roundtrip() {
        let dir = tempfile::tempdir().expect("tempdir");
        let base = dir.path().display().to_string();
        let file = create_entry(&format!("{base}/a.txt"), "file").expect("create file");
        let folder = create_entry(&format!("{base}/sub"), "dir").expect("create dir");
        let entries = read_dir_entries(&base).expect("read dir");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0]["isDir"], true);
        assert_eq!(entries[1]["name"], "a.txt");
        let renamed = rename_entry(&file, "b.txt").expect("rename");
        assert!(renamed.ends_with("b.txt"));
        assert!(rename_entry(&renamed, "../escape").is_err());
        delete_entry(&renamed).expect("delete file");
        delete_entry(&folder).expect("delete dir");
        assert!(read_dir_entries(&base).expect("read dir").is_empty());
    }

    #[test]
    fn large_file_helpers_work_on_temp_file() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("sample.txt");
        std::fs::write(&path, "one\ntwo\nthree\n").expect("write");
        let info = large_file::scan_large_file(
            &path.display().to_string(),
            &|_, _| {},
            &CancellationToken::new(),
        )
        .expect("scan");
        assert_eq!(info.line_count, 3);
        let window =
            large_file::read_file_lines(&path.display().to_string(), Some("utf-8"), 0, 1, 2, 2)
                .expect("window");
        assert_eq!(window.start_line, 2);
        assert_eq!(window.lines, vec!["two".to_owned(), "three".to_owned()]);
        let found = large_file::search_large_file(
            &path.display().to_string(),
            "TWO",
            false,
            10,
            &|_, _| {},
            &CancellationToken::new(),
        )
        .expect("search");
        assert_eq!(found.hits.len(), 1);
        assert_eq!(found.hits[0].line, 2);
    }
}
