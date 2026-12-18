//! TSX ↔ Rust 桥接：JSON 路由分发（工具执行、文件、偏好、PDF/Office/Markdown 工作区）。

use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::time::Instant;

use nsh_core::prelude::blocking;
use serde_json::{Value, json};

use crate::catalog::{self, Category};
use crate::files::{self, OpenRequest, SaveRequest};
use crate::i18n::Lang;
use crate::tools::spec::{self, OptKind};
use crate::tools::{handlers, service, service::ToolService};
use crate::{file_assoc, image_preview, platform, store, workspaces};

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
            let (kind, placeholder, choices) = match option.kind {
                OptKind::Text { placeholder } => ("text", Some(placeholder), Vec::new()),
                OptKind::Seg(choices) => ("seg", None, choices_json(choices)),
                OptKind::Choice(choices) => ("choice", None, choices_json(choices)),
                OptKind::Bool => ("bool", None, Vec::new()),
            };
            json!({
                "key": option.key,
                "label": option.label,
                "kind": kind,
                "placeholder": placeholder,
                "default": option.default,
                "choices": choices,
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

async fn run_backend(
    id: &str,
    input: &str,
    params: &BTreeMap<String, String>,
) -> Result<String, String> {
    let Some(service) = ToolService::global() else {
        return Err("工具运行时创建失败".to_owned());
    };
    let json_params = spec::build_params(id, params);
    let map: HashMap<String, Value> = json_params.into_iter().collect();
    let tool_input = if id == "folder_analyzer" {
        service::input_path(input.trim().to_owned(), map)
    } else {
        service::input_text(input.to_owned(), map)
    };
    let rx = service
        .execute(id, tool_input)
        .map_err(|error| error.to_string())?;
    match rx.await {
        Ok(Ok(output)) => Ok(output.text),
        Ok(Err(error)) => Err(error.to_string()),
        Err(error) => Err(format!("执行通道中断: {error}")),
    }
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
    let result: Result<String, String> = if spec::is_backend(&id) {
        run_backend(&id, &input, &params).await
    } else {
        let id_clone = id.clone();
        let input_clone = input.clone();
        let params_clone = params.clone();
        match blocking(move || handlers::execute_pure(&id_clone, &input_clone, &params_clone)).await
        {
            Ok(Some(result)) => result,
            Ok(None) => Err("该工具没有注册执行器".to_owned()),
            Err(error) => Err(format!("执行中断: {error}")),
        }
    };
    let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
    match result {
        Ok(output) => {
            if let Some(service) = ToolService::global() {
                #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
                service.record_history(&id, &input, &output, elapsed_ms.round() as u64);
            }
            Ok(json!({
                "ok": true,
                "output": output,
                "error": null,
                "elapsedMs": elapsed_ms,
            }))
        }
        Err(error) => Ok(json!({
            "ok": false,
            "output": "",
            "error": error,
            "elapsedMs": elapsed_ms,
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
            files::write_bytes(Path::new(path), content.as_bytes())?;
            Ok(json!({ "bytes": content.len() }).to_string())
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
        "pdf.export_png" => {
            let tab_id = body_u64(&body_value, "tabId");
            let page = u32::try_from(body_u64(&body_value, "page")).unwrap_or(1);
            let zoom = u16::try_from(body_u64(&body_value, "zoom")).unwrap_or(100);
            let path = body_str(&body_value, "path").to_owned();
            blocking(move || workspaces::pdf_export_page_png(tab_id, page, zoom, Path::new(&path)))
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
    fn unknown_route_is_rejected() {
        let error = futures::executor::block_on(request("nope".to_owned(), "{}".to_owned()))
            .expect_err("unknown route");
        assert!(error.contains("未知路由"));
    }
}
