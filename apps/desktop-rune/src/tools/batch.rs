//! 图片类工具的批量队列（图片转换 / PNG 压缩共用）。
//!
//! 语义对齐 Tauri `image-batch.ts`：队列项只保存文件与执行态，执行器沿用单文件
//! 管线（`media::image_convert` / `media::png_compress`），串行推进、失败项标红
//! 不中断后续项；产物留在内存里，单项另存或保存全部时落盘。

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use serde_json::Value;

use crate::app::QraftApp;
use crate::i18n::bi;
use crate::tools::{self, Preview, media};

/// 单次入队文件上限（避免几十张大图排队把内存拉满）。
pub const BATCH_LIMIT: usize = 50;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchStatus {
    Pending,
    Running,
    Done,
    Error,
}

/// 批量队列中的一项。
#[derive(Clone, Debug)]
pub struct BatchItem {
    pub path: PathBuf,
    pub name: String,
    pub status: BatchStatus,
    pub input_bytes: u64,
    pub output_bytes: u64,
    /// 产物文件名（`done` 后有效）。
    pub output_name: String,
    /// 产物字节（`done` 后有效，保存时落盘）。
    pub output: Option<Vec<u8>>,
    pub error: Option<String>,
}

impl BatchItem {
    fn new(path: PathBuf) -> Self {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let input_bytes = std::fs::metadata(&path).map_or(0, |meta| meta.len());
        Self {
            path,
            name,
            status: BatchStatus::Pending,
            input_bytes,
            output_bytes: 0,
            output_name: String::new(),
            output: None,
            error: None,
        }
    }
}

/// 哪些工具使用批量队列（与 Tauri 图片转换器 / PNG 压缩器同口径）。
pub fn is_batch_tool(tool_id: &str) -> bool {
    matches!(tool_id, "image_converter" | "png_compressor")
}

/// 用一组文件替换队列（多选 / 多文件拖放）；同时清空单文件结果。
pub fn set_paths(app: &mut QraftApp, tool_id: &'static str, paths: Vec<PathBuf>) {
    let paths: Vec<PathBuf> = paths.into_iter().take(BATCH_LIMIT).collect();
    if paths.is_empty() {
        return;
    }
    let state = app.tool_state(tool_id);
    state.batch = paths.iter().cloned().map(BatchItem::new).collect();
    state.batch_token = state.batch_token.wrapping_add(1);
    if let Some(cancel) = state.batch_cancel.take() {
        cancel.store(true, Ordering::Relaxed);
    }
    state.batch_running = false;
    state.file = None;
    state.error = None;
    state.status = None;
    state.output_text.clear();
    state.output = rune::TextEdit::new("");
    state.preview = Preview::None;
    state.preview_pdf_png = None;
    app.prefs.batch_queues.insert(
        tool_id.to_string(),
        paths
            .iter()
            .map(|path| path.display().to_string())
            .collect(),
    );
    app.prefs.save();
}

/// 工具页打开时恢复上次队列（只恢复仍存在的文件，状态回到待处理）。
pub fn restore(app: &mut QraftApp, tool_id: &'static str) {
    let paths = app
        .prefs
        .batch_queues
        .get(tool_id)
        .cloned()
        .unwrap_or_default();
    if paths.is_empty() {
        return;
    }
    let existing: Vec<PathBuf> = paths
        .into_iter()
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .collect();
    if existing.is_empty() {
        app.prefs.batch_queues.remove(tool_id);
        app.prefs.save();
        return;
    }
    let state = app.tool_state(tool_id);
    if !state.batch.is_empty() || state.batch_running {
        return;
    }
    state.batch = existing.into_iter().map(BatchItem::new).collect();
    state.batch_token = state.batch_token.wrapping_add(1);
}

/// 清空队列并取消在途任务（单文件模式接管时调用）。
pub fn reset(app: &mut QraftApp, tool_id: &str) {
    let Some(state) = app.tools.get_mut(tool_id) else {
        return;
    };
    if let Some(cancel) = state.batch_cancel.take() {
        cancel.store(true, Ordering::Relaxed);
    }
    state.batch.clear();
    state.batch_running = false;
    state.batch_token = state.batch_token.wrapping_add(1);
    app.prefs.batch_queues.remove(tool_id);
    app.prefs.save();
}

/// 串行执行队列里的待处理/失败项；逐项回写状态。
pub fn run(app: &mut QraftApp, tool_id: &'static str) {
    let handle = app.handle.clone();
    let Some(state) = app.tools.get_mut(tool_id) else {
        return;
    };
    if state.batch_running {
        return;
    }
    let mut jobs = Vec::new();
    for (index, item) in state.batch.iter_mut().enumerate() {
        if matches!(item.status, BatchStatus::Pending | BatchStatus::Error) {
            item.status = BatchStatus::Pending;
            item.error = None;
            jobs.push((index, item.path.clone()));
        }
    }
    if jobs.is_empty() {
        return;
    }
    let values = state.snapshot_values();
    let token = state.batch_token;
    let cancel = Arc::new(AtomicBool::new(false));
    state.batch_cancel = Some(Arc::clone(&cancel));
    state.batch_running = true;
    let Some(handle) = handle else {
        state.batch_running = false;
        state.batch_cancel = None;
        return;
    };
    let spawned = rune::task::spawn("qraft image batch", move || {
        for (index, path) in jobs {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            handle.update(move |app: &mut QraftApp, tx| {
                if let Some(state) = app.tools.get_mut(tool_id)
                    && state.batch_token == token
                    && let Some(item) = state.batch.get_mut(index)
                {
                    item.status = BatchStatus::Running;
                    tx.instant();
                }
            });

            let rendered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                run_one(tool_id, &path, &values)
            }));
            let result = rendered.unwrap_or_else(|_| Err("batch item panicked".to_string()));

            handle.update(move |app: &mut QraftApp, tx| {
                if let Some(state) = app.tools.get_mut(tool_id)
                    && state.batch_token == token
                    && let Some(item) = state.batch.get_mut(index)
                {
                    match result {
                        Ok((bytes, name)) => {
                            item.status = BatchStatus::Done;
                            item.output_bytes = bytes.len() as u64;
                            item.output_name = name;
                            item.output = Some(bytes);
                            item.error = None;
                        }
                        Err(error) => {
                            item.status = BatchStatus::Error;
                            item.output = None;
                            item.error = Some(error);
                        }
                    }
                    tx.instant();
                }
            });
        }
        handle.update(move |app: &mut QraftApp, tx| {
            if let Some(state) = app.tools.get_mut(tool_id)
                && state.batch_token == token
            {
                state.batch_running = false;
                state.batch_cancel = None;
                tx.instant();
            }
        });
    });
    if spawned.is_err()
        && let Some(state) = app.tools.get_mut(tool_id)
    {
        state.batch_running = false;
        state.batch_cancel = None;
    }
}

/// 单项执行：复用单文件管线，返回产物字节与产物文件名。
fn run_one(
    tool_id: &str,
    path: &Path,
    values: &std::collections::BTreeMap<&'static str, Value>,
) -> Result<(Vec<u8>, String), String> {
    let outcome = match tool_id {
        "image_converter" => media::image_convert(Some(path), values)?,
        _ => media::png_compress(Some(path), values)?,
    };
    let Preview::File { bytes, .. } = outcome.preview else {
        return Err("no file output".to_string());
    };
    let name = output_name(tool_id, path, values, &outcome.text);
    Ok((bytes, name))
}

/// 产物命名（对齐 Tauri：PNG 压缩 `.min.png` / `.q.png`，转换器按目标格式 + 缩放尺寸后缀）。
fn output_name(
    tool_id: &str,
    path: &Path,
    values: &std::collections::BTreeMap<&'static str, Value>,
    summary: &str,
) -> String {
    let stem = path.file_stem().map_or_else(
        || "image".to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    if tool_id == "png_compressor" {
        let suffix = if values.get("mode").and_then(Value::as_str) == Some("lossy") {
            ".q.png"
        } else {
            ".min.png"
        };
        return format!("{stem}{suffix}");
    }
    let extension = match values.get("format").and_then(Value::as_str) {
        Some("jpeg") => "jpg",
        Some("webp") => "webp",
        Some("bmp") => "bmp",
        _ => "png",
    };
    let suffix = scale_suffix(summary).unwrap_or_default();
    format!("{stem}{suffix}.{extension}")
}

/// 从 `W × H → W × H` 摘要里提取缩放过时的 `-WxH` 后缀。
fn scale_suffix(summary: &str) -> Option<String> {
    let line = summary.lines().next()?;
    let (source, target) = line.split_once('→')?;
    let source = parse_size(source)?;
    let target = parse_size(target)?;
    (source != target).then(|| format!("-{}x{}", target.0, target.1))
}

fn parse_size(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.split_once('×')?;
    let width = width.trim().parse().ok()?;
    let height = height.trim().parse().ok()?;
    Some((width, height))
}

/// 单项另存为（保存对话框预填产物名）。
pub fn save_item(app: &QraftApp, tx: &mut rune::Tx, tool_id: &str, index: usize) {
    let Some(state) = app.tools.get(tool_id) else {
        return;
    };
    let Some(item) = state.batch.get(index) else {
        return;
    };
    let Some(bytes) = item.output.clone() else {
        return;
    };
    let name = item.output_name.clone();
    let lang = app.lang;
    let extensions = save_filter(tool_id, state);
    let mut options = rune::FileDialogOptions {
        title: bi(lang, "保存产物", "Save output").to_string(),
        file_name: Some(name),
        ..rune::FileDialogOptions::default()
    };
    options = options.filter(extensions.0, extensions.1);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        if let Ok(Some(path)) = result {
            match std::fs::write(&path, &bytes) {
                Ok(()) => app.notify(
                    bi(app.lang, "已保存", "Saved").to_string(),
                    path.display().to_string(),
                ),
                Err(error) => app.notify_error(
                    bi(app.lang, "保存失败", "Save failed").to_string(),
                    error.to_string(),
                ),
            }
        }
    });
}

/// 保存全部已完成的产物：选择目标目录后逐个写盘（同名时追加序号，避免覆盖）。
pub fn save_all(app: &QraftApp, tx: &mut rune::Tx, tool_id: &str) {
    let Some(state) = app.tools.get(tool_id) else {
        return;
    };
    let items: Vec<(String, Vec<u8>)> = state
        .batch
        .iter()
        .filter_map(|item| {
            item.output
                .clone()
                .map(|bytes| (item.output_name.clone(), bytes))
        })
        .collect();
    if items.is_empty() {
        return;
    }
    let lang = app.lang;
    let options = rune::FileDialogOptions {
        title: bi(lang, "选择保存目录", "Choose output folder").to_string(),
        ..rune::FileDialogOptions::default()
    };
    tx.open_folder(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(dir)) = result else {
            return;
        };
        let mut saved = 0_usize;
        let mut failures = 0_usize;
        for (name, bytes) in &items {
            let path = unique_path(&dir, name);
            match std::fs::write(&path, bytes) {
                Ok(()) => saved += 1,
                Err(_) => failures += 1,
            }
        }
        if failures > 0 {
            app.notify_error(
                bi(app.lang, "部分保存失败", "Some files failed").to_string(),
                format!("{saved} / {}", items.len()),
            );
        } else {
            app.notify(
                bi(app.lang, "已保存全部", "Saved all").to_string(),
                format!("{saved} files → {}", dir.display()),
            );
        }
    });
}

/// 目标目录内不覆盖已有文件：`name (2).ext`、`name (3).ext`…
fn unique_path(dir: &Path, name: &str) -> PathBuf {
    let candidate = dir.join(name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(name);
    let stem = path.file_stem().map_or_else(
        || name.to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let extension = path.extension().map_or_else(String::new, |extension| {
        extension.to_string_lossy().into_owned()
    });
    for counter in 2..10_000 {
        let name = if extension.is_empty() {
            format!("{stem} ({counter})")
        } else {
            format!("{stem} ({counter}).{extension}")
        };
        let candidate = dir.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    dir.join(name)
}

/// 保存对话框过滤器（转换器按目标格式，压缩器固定 PNG）。
fn save_filter(
    tool_id: &str,
    state: &crate::tools::ToolState,
) -> (&'static str, &'static [&'static str]) {
    if tool_id == "png_compressor" {
        return ("PNG image", &["png"]);
    }
    match state.str_value("format") {
        "jpeg" => ("JPEG image", &["jpg", "jpeg"]),
        "webp" => ("WebP image", &["webp"]),
        "bmp" => ("BMP image", &["bmp"]),
        _ => ("PNG image", &["png"]),
    }
}

/// 取消正在运行的批量任务（工具页取消按钮复用）。
pub fn cancel(app: &mut QraftApp, tool_id: &str) {
    let Some(state) = app.tools.get_mut(tool_id) else {
        return;
    };
    if let Some(cancel) = state.batch_cancel.take() {
        cancel.store(true, Ordering::Relaxed);
    }
    state.batch_running = false;
}

/// 队列统计（已完成的输入/产物字节合计）。
pub fn summary(state: &crate::tools::ToolState) -> (usize, usize, i64) {
    let mut done = 0;
    let mut errors = 0;
    let mut saved = 0_i64;
    for item in &state.batch {
        match item.status {
            BatchStatus::Done => {
                done += 1;
                saved += i64::try_from(item.input_bytes).unwrap_or(0)
                    - i64::try_from(item.output_bytes).unwrap_or(0);
            }
            BatchStatus::Error => errors += 1,
            _ => {}
        }
    }
    (done, errors, saved)
}

/// 批量工具页是否可用（供 UI 复用单文件执行入口时判断）。
pub fn has_queue(app: &QraftApp, tool_id: &str) -> bool {
    app.tools
        .get(tool_id)
        .is_some_and(|state| !state.batch.is_empty())
}

/// 执行入口分派：队列非空走批量，否则走单文件。
pub fn execute_or_single(app: &mut QraftApp, tool_id: &'static str) {
    if has_queue(app, tool_id) {
        run(app, tool_id);
    } else {
        tools::execute_current(app);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_png(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "qraft-rune-batch-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join(name);
        let mut image = image::RgbaImage::new(4, 4);
        for (x, y, pixel) in image.enumerate_pixels_mut() {
            *pixel = image::Rgba([(x * 40) as u8, (y * 40) as u8, 128, 255]);
        }
        image.save(&path).expect("write png");
        path
    }

    #[test]
    fn converter_batch_item_produces_named_output() {
        let path = temp_png("input.png");
        let values = crate::tools::ToolState::new("image_converter").snapshot_values();
        let (bytes, name) = run_one("image_converter", &path, &values).expect("batch item");
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
        assert_eq!(name, "input.png");
    }

    #[test]
    fn png_batch_item_uses_min_suffix() {
        let path = temp_png("photo.png");
        let values = crate::tools::ToolState::new("png_compressor").snapshot_values();
        let (bytes, name) = run_one("png_compressor", &path, &values).expect("batch item");
        assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']));
        assert_eq!(name, "photo.min.png");
    }

    #[test]
    fn batch_queue_roundtrips_through_prefs() {
        let first = temp_png("persist-a.png");
        let second = temp_png("persist-b.png");
        let mut app = crate::app::QraftApp::default();
        app.open_tool("image_converter");
        set_paths(
            &mut app,
            "image_converter",
            vec![first.clone(), second.clone()],
        );
        assert_eq!(
            app.prefs.batch_queues["image_converter"].len(),
            2,
            "paths persisted to prefs"
        );

        // 内存中传递偏好，避免进程级测试目录竞态。
        let snapshot = app.prefs.clone();
        let mut restored = crate::app::QraftApp {
            prefs: snapshot,
            ..crate::app::QraftApp::default()
        };
        restored.open_tool("image_converter");
        let state = restored.tools.get("image_converter").expect("state");
        assert_eq!(state.batch.len(), 2);
        assert!(
            state
                .batch
                .iter()
                .all(|item| item.status == BatchStatus::Pending)
        );

        reset(&mut restored, "image_converter");
        assert!(
            !restored.prefs.batch_queues.contains_key("image_converter"),
            "clearing the queue drops the persisted paths"
        );

        let _ = std::fs::remove_file(&first);
        let _ = std::fs::remove_file(&second);
    }

    #[test]
    fn batch_restore_prunes_missing_files() {
        let kept = temp_png("kept.png");
        let mut app = crate::app::QraftApp::default();
        app.prefs.batch_queues.insert(
            "image_converter".to_string(),
            vec![
                kept.display().to_string(),
                "C:/definitely/missing.png".to_string(),
            ],
        );
        restore(&mut app, "image_converter");
        let state = app.tools.get("image_converter").expect("state");
        assert_eq!(state.batch.len(), 1);
        assert_eq!(state.batch[0].path, kept);
        let _ = std::fs::remove_file(&kept);
    }

    #[test]
    fn scale_suffix_only_when_dimensions_change() {
        assert_eq!(scale_suffix("4 × 4 → 2 × 2\n").as_deref(), Some("-2x2"));
        assert_eq!(scale_suffix("4 × 4 → 4 × 4\n"), None);
        assert_eq!(scale_suffix("not a size"), None);
    }

    #[test]
    fn unique_path_avoids_overwriting() {
        let dir = std::env::temp_dir().join(format!("qraft-rune-unique-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(dir.join("a.png"), b"x").expect("write");
        let next = unique_path(&dir, "a.png");
        assert_eq!(
            next.file_name().and_then(|name| name.to_str()),
            Some("a (2).png")
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
