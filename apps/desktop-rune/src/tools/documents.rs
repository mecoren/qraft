//! PDF / Office / Markdown 文档工具：后台解析、页面导航与导出。
//!
//! 解析逻辑与 GPUI 壳共用 `crate::logic::{pdf, office, markdown}`；这里只负责
//! 文件读取、后台线程与 `ToolState` 回写，规则不进入视图。

use std::path::{Path, PathBuf};

use rune::{FileDialogOptions, TextEdit, Tx};

use crate::app::QraftApp;
use crate::i18n::{Lang, bi};
#[cfg(test)]
use crate::logic::markdown;
use crate::logic::{office, pdf, pdf_edit, pdf_form, pdf_overlay};
use crate::tools::ToolState;

/// 已解析的文档。
#[derive(Clone, Debug)]
pub enum LoadedDocument {
    /// PDF 元数据与逐页文本。
    Pdf(pdf::PdfDoc),
    /// `Word` / `Excel` / `PowerPoint` 只读内容。
    Office(office::OfficeDoc),
}

/// Markdown 文件扩展名。
pub const MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown"];
/// PDF 扩展名。
pub const PDF_EXTENSIONS: &[&str] = &["pdf"];
/// Office 扩展名（与 GPUI 工具条一致）。
pub const OFFICE_EXTENSIONS: &[&str] = &[
    "docx", "docm", "xlsx", "xlsm", "xlsb", "ods", "pptx", "pptm", "doc", "xls", "ppt",
];

/// 是否为文档类工具。
#[must_use]
pub fn is_document_tool(tool_id: &str) -> bool {
    matches!(tool_id, "pdf_editor" | "office_editor" | "markdown_editor")
}

/// 按扩展名选择文件关联入口。
#[must_use]
pub fn tool_for_path(path: &Path) -> Option<&'static str> {
    let extension = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())?;
    if PDF_EXTENSIONS.contains(&extension.as_str()) {
        return Some("pdf_editor");
    }
    if OFFICE_EXTENSIONS.contains(&extension.as_str()) {
        return Some("office_editor");
    }
    if MARKDOWN_EXTENSIONS.contains(&extension.as_str()) {
        return Some("markdown_editor");
    }
    None
}

/// 把文件送入对应文档工具；Markdown 同步读取为可编辑文本。
pub fn open_path(app: &mut QraftApp, tool_id: &'static str, path: PathBuf) {
    if tool_id == "markdown_editor" {
        open_markdown(app, path);
    } else {
        load_document(app, tool_id, path);
    }
}

/// 读取 Markdown 文件到输入编辑器。
pub fn open_markdown(app: &mut QraftApp, path: PathBuf) {
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            let mtime = file_mtime(&path);
            let state = app.tools.ensure("markdown_editor");
            state.file = Some(path);
            state.input = TextEdit::new(text.clone());
            state.saved_text = text;
            state.saved_mtime = mtime;
            state.error = None;
            state.status = None;
        }
        Err(error) => {
            let lang = app.lang;
            let state = app.tools.ensure("markdown_editor");
            state.file = Some(path);
            state.error = Some(format!(
                "{}: {error}",
                bi(lang, "无法读取文件", "Failed to open file")
            ));
        }
    }
}

/// Markdown 是否有未保存更改。
pub fn markdown_dirty(app: &QraftApp) -> bool {
    app.tools
        .get("markdown_editor")
        .is_some_and(|state| state.input.text != state.saved_text)
}

/// 放弃 Markdown 草稿并关闭窗口。
pub fn discard_markdown_close(app: &mut QraftApp) {
    app.markdown_close_pending = false;
    app.close_requested = false;
    if let Some(handle) = &app.handle {
        handle.close();
    }
}

/// 取消关闭并保留 Markdown 草稿。
pub fn cancel_markdown_close(app: &mut QraftApp) {
    app.markdown_close_pending = false;
    app.close_requested = false;
}

fn file_mtime(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
}

/// 后台读取并解析 PDF / Office 文件。
pub fn load_document(app: &mut QraftApp, tool_id: &'static str, path: PathBuf) {
    let lang = app.lang;
    let handle = app.handle.clone();
    let extension = path.extension().map_or_else(String::new, |ext| {
        ext.to_string_lossy().to_ascii_lowercase()
    });
    {
        let state = app.tools.ensure(tool_id);
        state.file = Some(path.clone());
        state.document = None;
        state.document_bytes = 0;
        state.document_ext.clone_from(&extension);
        state.page_index = 0;
        state.pdf_page_png = None;
        state.pdf_page_images.clear();
        state.pdf_pending.clear();
        state.pdf_images_version = state.pdf_images_version.wrapping_add(1);
        state.pdf_generation = state.pdf_generation.wrapping_add(1);
        state.pdf_overlays.clear();
        state.pdf_overlay_draft = None;
        state.pdf_range = TextEdit::new("");
        state.pdf_form_fields.clear();
        state.pdf_form_values.clear();
        state.pdf_form_edits.clear();
        state.pdf_edit_status = None;
        state.sheet_index = 0;
        state.slide_index = 0;
        state.office_edit_mode = false;
        state.input = TextEdit::new("");
        state.error = None;
        state.status = None;
        state.running = true;
    }
    let task_path = path;
    let spawned = rune::task::spawn("qraft document load", move || {
        let result = load_for(tool_id, lang, &task_path, &extension);
        if let Some(handle) = handle {
            handle.update(move |app, tx| {
                let app_handle = app.handle.clone();
                let Some(state) = app.tools.get_mut(tool_id) else {
                    return;
                };
                state.running = false;
                match result {
                    Ok((document, bytes_len, extras)) => {
                        let is_pdf = matches!(document, LoadedDocument::Pdf(_));
                        state.pdf_page_sizes = match &document {
                            LoadedDocument::Pdf(doc) => doc.page_sizes.clone(),
                            LoadedDocument::Office(_) => Vec::new(),
                        };
                        state.document = Some(document);
                        state.document_bytes = bytes_len;
                        state.error = None;
                        state.page_index = 0;
                        state.sheet_index = 0;
                        state.slide_index = 0;
                        state.pdf_form_fields = extras.form_fields;
                        state.pdf_form_values = pdf_form::initial_values(&state.pdf_form_fields);
                        state.pdf_form_edits = state
                            .pdf_form_fields
                            .iter()
                            .filter(|field| matches!(field.kind, pdf_form::FieldKind::Text))
                            .map(|field| (field.name.clone(), TextEdit::new(field.value.clone())))
                            .collect();
                        let continuous = state.pdf_continuous && is_pdf;
                        state.pdf_page_images.clear();
                        state.pdf_pending.clear();
                        state.pdf_images_version = state.pdf_images_version.wrapping_add(1);
                        state.pdf_generation = state.pdf_generation.wrapping_add(1);
                        refresh_derived_text(state);
                        if is_pdf
                            && !continuous
                            && let (Some(handle), Some(path)) = (app_handle, state.file.clone())
                        {
                            render_pdf_page_async(&handle, &path, 0, state.pdf_zoom);
                        }
                    }
                    Err(error) => {
                        state.error = Some(error);
                        state.status = None;
                    }
                }
                tx.instant();
            });
        }
    });
    if spawned.is_err()
        && let Some(state) = app.tools.get_mut(tool_id)
    {
        state.running = false;
        state.error = Some(bi(lang, "后台线程启动失败", "failed to start worker").to_string());
    }
}

/// 后台线程里的读取与解析。
/// 文档加载附带的 PDF 表单域（页面尺寸取自 `PdfDoc::page_sizes`）。
#[derive(Default)]
struct LoadedExtras {
    form_fields: Vec<pdf_form::FormField>,
}

fn load_for(
    tool_id: &str,
    lang: Lang,
    path: &Path,
    extension: &str,
) -> Result<(LoadedDocument, usize, LoadedExtras), String> {
    let bytes = std::fs::read(path).map_err(|error| {
        format!(
            "{}: {error}",
            bi(lang, "无法读取文件", "Failed to open file")
        )
    })?;
    let bytes_len = bytes.len();
    let mut extras = LoadedExtras::default();
    let parsed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if tool_id == "pdf_editor" {
            let parsed = load_pdf(&bytes, lang).map(LoadedDocument::Pdf)?;
            extras.form_fields = pdf_form::extract_fields(&bytes).unwrap_or_default();
            Ok(parsed)
        } else {
            load_office(&bytes, extension, lang).map(LoadedDocument::Office)
        }
    }))
    .map_err(|_| bi(lang, "解析器异常", "Parser panicked").to_string())??;
    Ok((parsed, bytes_len, extras))
}

fn load_pdf(bytes: &[u8], lang: Lang) -> Result<pdf::PdfDoc, String> {
    if bytes.len() as u64 > pdf::MAX_PDF_BYTES {
        return Err(bi(lang, "PDF 超过 20 MB 上限", "PDF exceeds the 20 MB limit").to_string());
    }
    pdf::load_pdf(bytes).map_err(|error| {
        if error == "encrypted" {
            return bi(lang, "PDF 已加密，无法读取", "PDF is encrypted").to_string();
        }
        format!(
            "{}: {error}",
            bi(lang, "PDF 解析失败", "Failed to parse PDF")
        )
    })
}

fn load_office(bytes: &[u8], extension: &str, lang: Lang) -> Result<office::OfficeDoc, String> {
    if bytes.len() as u64 > office::MAX_OFFICE_BYTES {
        return Err(bi(
            lang,
            "文档超过 20 MB 上限",
            "Document exceeds the 20 MB limit",
        )
        .to_string());
    }
    if office::OfficeFormat::from_extension(extension).is_none() {
        return Err(format!(
            "{}: {extension}",
            bi(lang, "不支持的扩展名", "Unsupported extension")
        ));
    }
    office::load_office(bytes, extension).map_err(|error| {
        format!(
            "{}: {error}",
            bi(
                lang,
                "Office 文档解析失败",
                "Failed to parse Office document"
            )
        )
    })
}

/// 按当前索引刷新 PDF 页文本 / Office 复制文本。
pub fn refresh_derived_text(state: &mut ToolState) {
    let text = match state.document.as_ref() {
        Some(LoadedDocument::Pdf(doc)) => {
            state.page_index = state.page_index.min(doc.page_count.saturating_sub(1));
            page_text(doc, state.page_index)
        }
        Some(LoadedDocument::Office(doc)) => office_text(doc, state.sheet_index),
        None => String::new(),
    };
    state.output_text.clone_from(&text);
    state.output = TextEdit::new(text);
}

/// PDF 单页文本；解析失败的页返回可读标记。
#[must_use]
pub fn page_text(doc: &pdf::PdfDoc, index: usize) -> String {
    doc.pages
        .get(index)
        .map_or_else(String::new, |page| match page {
            Ok(text) => text.clone(),
            Err(error) => format!("[page {}] {error}", index + 1),
        })
}

/// Office 当前可复制文本：工作表导出 CSV，其余导出纯文本。
#[must_use]
pub fn office_text(doc: &office::OfficeDoc, sheet_index: usize) -> String {
    match doc {
        office::OfficeDoc::Sheet(workbook) => workbook
            .sheets
            .get(sheet_index)
            .map_or_else(String::new, office::sheet_csv),
        other => office::plain_text(other),
    }
}

/// 切换 PDF 页。
pub fn show_pdf_page(app: &mut QraftApp, index: usize) {
    let handle = app.handle.clone();
    let Some(state) = app.tools.get_mut("pdf_editor") else {
        return;
    };
    state.page_index = index;
    refresh_derived_text(state);
    if state.pdf_continuous {
        return;
    }
    state.pdf_page_png = None;
    let path = state.file.clone();
    let zoom = state.pdf_zoom;
    if let (Some(handle), Some(path)) = (handle, path) {
        render_pdf_page_async(&handle, &path, index, zoom);
    }
}

/// 切换 PDF 渲染缩放并重绘（单页或连续页；连续页清空位图后由可视行按需重渲染）。
pub fn set_pdf_zoom(app: &mut QraftApp, zoom: f32) {
    let (index, continuous) = {
        let Some(state) = app.tools.get_mut("pdf_editor") else {
            return;
        };
        state.pdf_zoom = zoom.clamp(0.5, 4.0);
        (state.page_index, state.pdf_continuous)
    };
    if continuous {
        reset_pdf_continuous(app);
        request_pdf_pages(app, index.saturating_sub(1)..index.saturating_add(2));
    } else {
        show_pdf_page(app, index);
    }
}

/// 单页 / 连续页切换。
pub fn set_pdf_continuous(app: &mut QraftApp, continuous: bool) {
    let index = {
        let Some(state) = app.tools.get_mut("pdf_editor") else {
            return;
        };
        if state.pdf_continuous == continuous {
            return;
        }
        state.pdf_continuous = continuous;
        if !continuous {
            state.pdf_generation = state.pdf_generation.wrapping_add(1);
            state.pdf_page_images.clear();
            state.pdf_pending.clear();
            state.pdf_images_version = state.pdf_images_version.wrapping_add(1);
        }
        state.page_index
    };
    if continuous {
        reset_pdf_continuous(app);
        request_pdf_pages(app, index.saturating_sub(1)..index.saturating_add(2));
    } else {
        show_pdf_page(app, index);
    }
}

/// 作废连续页代次并清空位图（缩放 / 模式切换 / 重载文件）。
fn reset_pdf_continuous(app: &mut QraftApp) {
    let Some(state) = app.tools.get_mut("pdf_editor") else {
        return;
    };
    state.pdf_generation = state.pdf_generation.wrapping_add(1);
    state.pdf_page_images.clear();
    state.pdf_pending.clear();
    state.pdf_images_version = state.pdf_images_version.wrapping_add(1);
}

/// 连续页可视范围：按需渲染可见页，并释放远离视口的页缓存。
///
/// 只保留视口附近 4 页的位图，滚动时内存与可视窗口同阶（对齐 Tauri pdfjs 只渲染可见页）。
/// 返回 `true` 表示位图集合发生变化（视图需要重跑）。
pub fn request_pdf_pages(app: &mut QraftApp, range: std::ops::Range<usize>) -> bool {
    let mut changed = false;
    let mut to_render = Vec::new();
    let (path, zoom, generation) = {
        let Some(state) = app.tools.get_mut("pdf_editor") else {
            return false;
        };
        if !state.pdf_continuous {
            return false;
        }
        let Some(LoadedDocument::Pdf(doc)) = state.document.as_ref() else {
            return false;
        };
        let end = range.end.min(doc.page_count);
        if range.start >= end {
            return false;
        }

        // 释放远离视口的页，连续滚动时内存只与可视窗口同阶。
        let keep_start = range.start.saturating_sub(4);
        let keep_end = end.saturating_add(4);
        let dropped: Vec<usize> = state
            .pdf_page_images
            .keys()
            .copied()
            .filter(|index| *index < keep_start || *index >= keep_end)
            .collect();
        if !dropped.is_empty() {
            for index in dropped {
                state.pdf_page_images.remove(&index);
            }
            state.pdf_images_version = state.pdf_images_version.wrapping_add(1);
            changed = true;
        }

        for index in range.start..end {
            if state.pdf_page_images.contains_key(&index) || state.pdf_pending.contains(&index) {
                continue;
            }
            state.pdf_pending.insert(index);
            to_render.push(index);
        }
        (state.file.clone(), state.pdf_zoom, state.pdf_generation)
    };
    let Some(handle) = app.handle.clone() else {
        mark_pdf_pending_failed(app, &to_render);
        return changed;
    };
    let Some(path) = path else {
        mark_pdf_pending_failed(app, &to_render);
        return changed;
    };
    if !to_render.is_empty() {
        changed = true;
    }
    for index in to_render {
        spawn_pdf_page_render(&handle, &path, index, zoom, generation);
    }
    changed
}

/// 没有后台句柄/路径时，把已登记的待渲染页撤回，下次可见时再试。
fn mark_pdf_pending_failed(app: &mut QraftApp, indices: &[usize]) {
    if let Some(state) = app.tools.get_mut("pdf_editor") {
        for index in indices {
            state.pdf_pending.remove(index);
        }
    }
}

/// 后台渲染连续页中的一页；完成后写回位图并按代次丢弃过期结果。
fn spawn_pdf_page_render(
    handle: &rune::AppHandle<QraftApp>,
    path: &Path,
    index: usize,
    zoom: f32,
    generation: u64,
) {
    let worker = handle.clone();
    let path = path.to_path_buf();
    let spawned = rune::task::spawn("qraft pdf continuous page", move || {
        let rendered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            render_pdf_page(&path, index, zoom)
        }));
        worker.update(move |app, tx| {
            let Some(state) = app.tools.get_mut("pdf_editor") else {
                return;
            };
            if state.pdf_generation != generation {
                return;
            }
            state.pdf_pending.remove(&index);
            match rendered {
                Ok(Ok(png)) => {
                    if state.pdf_continuous {
                        state.pdf_page_images.insert(index, png);
                        state.pdf_images_version = state.pdf_images_version.wrapping_add(1);
                    }
                }
                Ok(Err(error)) => state.status = Some(error),
                Err(_) => state.status = Some("pdf render panicked".to_string()),
            }
            tx.instant();
        });
    });
    if spawned.is_err() {
        handle.update(move |app: &mut QraftApp, _tx| {
            if let Some(state) = app.tools.get_mut("pdf_editor") {
                state.pdf_pending.remove(&index);
                state.status = Some("page render worker failed to start".to_string());
            }
        });
    }
}

/// 导出当前页位图为 PNG。
pub fn export_pdf_page(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    let Some(bytes) = state.pdf_page_png.clone() else {
        app.notify_error(
            bi(app.lang, "页面尚未渲染", "Page is not rendered yet").to_string(),
            String::new(),
        );
        return;
    };
    let default_name = state.file.as_ref().map_or_else(
        || format!("page-{}.png", state.page_index + 1),
        |path| {
            path.file_stem().map_or_else(
                || format!("page-{}.png", state.page_index + 1),
                |stem| format!("{}-p{}.png", stem.to_string_lossy(), state.page_index + 1),
            )
        },
    );
    let options = FileDialogOptions {
        title: bi(app.lang, "导出页面图片", "Export page image").to_string(),
        file_name: Some(default_name),
        ..FileDialogOptions::default()
    }
    .filter("PNG", &["png"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(path)) = result else {
            return;
        };
        if let Err(error) = std::fs::write(&path, &bytes) {
            app.notify_error(
                bi(app.lang, "导出失败", "Export failed").to_string(),
                error.to_string(),
            );
        } else {
            app.notify(
                bi(app.lang, "已导出", "Exported").to_string(),
                path.display().to_string(),
            );
        }
    });
}

/// 后台栅格化 PDF 当前页（纯 Rust `hayro`，不引入 `PDFium`）。
fn render_pdf_page_async(handle: &rune::AppHandle<QraftApp>, path: &Path, index: usize, zoom: f32) {
    let worker = handle.clone();
    let path = path.to_path_buf();
    let spawned = rune::task::spawn("qraft pdf page render", move || {
        let rendered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            render_pdf_page(&path, index, zoom)
        }));
        worker.update(move |app, tx| {
            let Some(state) = app.tools.get_mut("pdf_editor") else {
                return;
            };
            if state.page_index != index {
                return;
            }
            match rendered {
                Ok(Ok(png)) => {
                    state.pdf_page_png = Some(png);
                    state.status = None;
                }
                Ok(Err(error)) => {
                    state.pdf_page_png = None;
                    state.status = Some(error);
                }
                Err(_) => {
                    state.pdf_page_png = None;
                    state.status = Some("pdf render panicked".to_string());
                }
            }
            tx.instant();
        });
    });
    if spawned.is_err() {
        handle.update(|app: &mut QraftApp, _tx| {
            if let Some(state) = app.tools.get_mut("pdf_editor") {
                state.status = Some("page render worker failed to start".to_string());
            }
        });
    }
}

fn render_pdf_page(path: &Path, index: usize, zoom: f32) -> Result<Vec<u8>, String> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::vello_cpu::color::palette::css::WHITE;
    use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => return Err(format!("pdf read: {error}")),
    };
    let pdf = match hayro::hayro_syntax::Pdf::new(bytes) {
        Ok(pdf) => pdf,
        Err(error) => return Err(format!("pdf render: {error:?}")),
    };
    let Some(page) = pdf.pages().get(index) else {
        return Err(format!("pdf page {index} is out of range"));
    };
    let cache = RenderCache::new();
    let settings = InterpreterSettings::default();
    let rendered = render(
        page,
        &cache,
        &settings,
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: zoom,
            y_scale: zoom,
            bg_color: WHITE,
        },
    );
    rendered
        .into_png()
        .map_err(|error| format!("pdf png: {error}"))
}

/// 当前表单值（文本输入优先，未编辑的用载入值）。
fn pdf_form_values(app: &QraftApp) -> std::collections::BTreeMap<String, String> {
    let Some(state) = app.tools.get("pdf_editor") else {
        return std::collections::BTreeMap::new();
    };
    let mut values = state.pdf_form_values.clone();
    for (name, edit) in &state.pdf_form_edits {
        values.insert(name.clone(), edit.text.clone());
    }
    values
}

/// 提取当前页为新 PDF（拆分）。
pub fn split_pdf_current_page(app: &mut QraftApp, tx: &mut Tx) {
    let lang = app.lang;
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    let Some(path) = state.file.clone() else {
        app.notify_error(
            bi(lang, "拆分失败", "Split failed").to_string(),
            bi(lang, "请先打开 PDF", "Open a PDF first").to_string(),
        );
        return;
    };
    let page = u32::try_from(state.page_index + 1).unwrap_or(1);
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(
                bi(lang, "拆分失败", "Split failed").to_string(),
                error.to_string(),
            );
            return;
        }
    };
    let split = match pdf_edit::extract_pages(&bytes, &[page]) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(bi(lang, "拆分失败", "Split failed").to_string(), error);
            return;
        }
    };
    let stem = path.file_stem().map_or_else(
        || "document".to_string(),
        |stem| stem.to_string_lossy().to_string(),
    );
    let options = FileDialogOptions {
        title: bi(lang, "提取页为新 PDF", "Extract page as PDF").to_string(),
        file_name: Some(format!("{stem}-p{page}.pdf")),
        ..FileDialogOptions::default()
    }
    .filter("PDF document", &["pdf"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(out_path)) = result else {
            return;
        };
        match std::fs::write(&out_path, &split) {
            Ok(()) => app.notify(
                bi(lang, "已提取", "Extracted").to_string(),
                out_path.display().to_string(),
            ),
            Err(error) => app.notify_error(
                bi(lang, "写入失败", "Write failed").to_string(),
                error.to_string(),
            ),
        }
    });
}

/// 按页码范围提取页为新 PDF（空范围表示全部页；`1-3,5,8-`）。
pub fn extract_pdf_pages(app: &mut QraftApp, tx: &mut Tx) {
    let lang = app.lang;
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    let Some(path) = state.file.clone() else {
        app.notify_error(
            bi(lang, "提取失败", "Extract failed").to_string(),
            bi(lang, "请先打开 PDF", "Open a PDF first").to_string(),
        );
        return;
    };
    let Some(LoadedDocument::Pdf(doc)) = state.document.as_ref() else {
        return;
    };
    let page_count = doc.page_count;
    let Ok(pages) = pdf_edit::parse_page_range(&state.pdf_range.text, page_count) else {
        app.notify_error(
            bi(lang, "页码范围无效", "Invalid page range").to_string(),
            bi(lang, "示例：1-3,5,8-", "Example: 1-3,5,8-").to_string(),
        );
        return;
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(
                bi(lang, "提取失败", "Extract failed").to_string(),
                error.to_string(),
            );
            return;
        }
    };
    let extracted = match pdf_edit::extract_pages(&bytes, &pages) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(bi(lang, "提取失败", "Extract failed").to_string(), error);
            return;
        }
    };
    let stem = path.file_stem().map_or_else(
        || "document".to_string(),
        |stem| stem.to_string_lossy().to_string(),
    );
    let options = FileDialogOptions {
        title: bi(lang, "提取页为新 PDF", "Extract pages as PDF").to_string(),
        file_name: Some(format!("{stem}-pages.pdf")),
        ..FileDialogOptions::default()
    }
    .filter("PDF document", &["pdf"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(out_path)) = result else {
            return;
        };
        match std::fs::write(&out_path, &extracted) {
            Ok(()) => app.notify(
                bi(lang, "已提取", "Extracted").to_string(),
                out_path.display().to_string(),
            ),
            Err(error) => app.notify_error(
                bi(lang, "写入失败", "Write failed").to_string(),
                error.to_string(),
            ),
        }
    });
}

/// 选择多份 PDF 并按顺序合并为一份。
pub fn merge_pdf_files(app: &mut QraftApp, tx: &mut Tx) {
    let lang = app.lang;
    let options = FileDialogOptions {
        title: bi(lang, "选择要合并的 PDF", "Choose PDFs to merge").to_string(),
        ..FileDialogOptions::default()
    }
    .filter("PDF document", &["pdf"]);
    tx.open_files(options, move |app: &mut QraftApp, result, tx| {
        let Ok(Some(paths)) = result else {
            return;
        };
        if paths.len() < 2 {
            app.notify_error(
                bi(lang, "合并失败", "Merge failed").to_string(),
                bi(lang, "至少选择两份 PDF", "Choose at least two PDFs").to_string(),
            );
            return;
        }
        let mut documents = Vec::with_capacity(paths.len());
        for path in &paths {
            match std::fs::read(path) {
                Ok(bytes) => documents.push(bytes),
                Err(error) => {
                    app.notify_error(
                        bi(lang, "合并失败", "Merge failed").to_string(),
                        format!("{}: {error}", path.display()),
                    );
                    return;
                }
            }
        }
        let merged = match pdf_edit::merge_documents(&documents) {
            Ok(bytes) => bytes,
            Err(error) => {
                app.notify_error(bi(lang, "合并失败", "Merge failed").to_string(), error);
                return;
            }
        };
        let options = FileDialogOptions {
            title: bi(lang, "保存合并结果", "Save merged PDF").to_string(),
            file_name: Some("merged.pdf".to_string()),
            ..FileDialogOptions::default()
        }
        .filter("PDF document", &["pdf"]);
        tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
            let Ok(Some(out_path)) = result else {
                return;
            };
            match std::fs::write(&out_path, &merged) {
                Ok(()) => app.notify(
                    bi(lang, "已合并", "Merged").to_string(),
                    out_path.display().to_string(),
                ),
                Err(error) => app.notify_error(
                    bi(lang, "写入失败", "Write failed").to_string(),
                    error.to_string(),
                ),
            }
        });
    });
}

/// 保存 PDF：有路径直接覆盖，无路径弹另存为。
fn write_pdf(app: &mut QraftApp, tx: &mut Tx, bytes: Vec<u8>, saved_label: &'static str) {
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    let Some(path) = state.file.clone() else {
        let lang = app.lang;
        let options = rune::FileDialogOptions {
            title: bi(lang, "另存为 PDF", "Save PDF as").to_string(),
            file_name: Some("edited.pdf".to_string()),
            ..rune::FileDialogOptions::default()
        }
        .filter("PDF document", &["pdf"]);
        tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
            let Ok(Some(path)) = result else {
                return;
            };
            match std::fs::write(&path, &bytes) {
                Ok(()) => {
                    app.tool_state("pdf_editor").file = Some(path.clone());
                    app.tool_state("pdf_editor").pdf_edit_status = None;
                    app.notify(
                        bi(app.lang, "已保存", "Saved").to_string(),
                        path.display().to_string(),
                    );
                    let index = app
                        .tools
                        .get("pdf_editor")
                        .map_or(0, |state| state.page_index);
                    show_pdf_page(app, index);
                }
                Err(error) => app.notify_error(
                    bi(app.lang, "保存失败", "Save failed").to_string(),
                    error.to_string(),
                ),
            }
        });
        return;
    };
    match std::fs::write(&path, &bytes) {
        Ok(()) => {
            let bytes_len = bytes.len();
            app.tool_state("pdf_editor").document_bytes = bytes_len;
            app.tool_state("pdf_editor").pdf_edit_status = None;
            app.notify(
                bi(app.lang, saved_label, "Saved").to_string(),
                path.display().to_string(),
            );
            // 写入内容流/表单后重渲染当前页，预览立刻反映落盘结果。
            let index = app
                .tools
                .get("pdf_editor")
                .map_or(0, |state| state.page_index);
            show_pdf_page(app, index);
        }
        Err(error) => app.notify_error(
            bi(app.lang, "保存失败", "Save failed").to_string(),
            error.to_string(),
        ),
    }
}

/// 保存 PDF 表单值（写 `/V` + `NeedAppearances`）。
///
/// 只提交相对载入值发生变化的域（对齐 GPUI `changed_form_values`），避免未触碰的
/// 下拉/单选把原值清空；写入后按新字节刷新表单面板的初始值。
pub fn save_pdf_form(app: &mut QraftApp, tx: &mut Tx) {
    let values = pdf_form_values(app);
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    let initial = pdf_form::initial_values(&state.pdf_form_fields);
    let changed: std::collections::BTreeMap<String, String> = values
        .into_iter()
        .filter(|(name, value)| initial.get(name).is_some_and(|base| base != value))
        .collect();
    if changed.is_empty() {
        return;
    }
    let Some(path) = state.file.clone() else {
        app.notify_error(
            bi(app.lang, "请先打开 PDF", "Open a PDF first").to_string(),
            String::new(),
        );
        return;
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(
                bi(app.lang, "读取失败", "Read failed").to_string(),
                error.to_string(),
            );
            return;
        }
    };
    match pdf_form::apply_values(&bytes, &changed) {
        Ok(outcome) => {
            if let Some(state) = app.tools.get_mut("pdf_editor") {
                refresh_form_state(state, &outcome.bytes);
                state.pdf_edit_status =
                    (!outcome.errors.is_empty()).then(|| outcome.errors.join("; "));
            }
            write_pdf(app, tx, outcome.bytes, "表单已保存");
        }
        Err(error) => {
            if let Some(state) = app.tools.get_mut("pdf_editor") {
                state.pdf_edit_status = Some(error.clone());
            }
            app.notify_error(
                bi(app.lang, "表单写入失败", "Form save failed").to_string(),
                error,
            );
        }
    }
}

/// 按 PDF 字节重建表单面板的域、初始值与文本输入模型。
fn refresh_form_state(state: &mut ToolState, bytes: &[u8]) {
    state.pdf_form_fields = pdf_form::extract_fields(bytes).unwrap_or_default();
    state.pdf_form_values = pdf_form::initial_values(&state.pdf_form_fields);
    state.pdf_form_edits = state
        .pdf_form_fields
        .iter()
        .filter(|field| matches!(field.kind, pdf_form::FieldKind::Text))
        .map(|field| (field.name.clone(), TextEdit::new(field.value.clone())))
        .collect();
}

/// 把已放置标注写入 PDF 页面内容流。
pub fn write_pdf_overlays(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    if state.pdf_overlays.is_empty() {
        return;
    }
    let overlays = state.pdf_overlays.clone();
    let Some(path) = state.file.clone() else {
        app.notify_error(
            bi(app.lang, "请先打开 PDF", "Open a PDF first").to_string(),
            String::new(),
        );
        return;
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(
                bi(app.lang, "读取失败", "Read failed").to_string(),
                error.to_string(),
            );
            return;
        }
    };
    match pdf_overlay::apply_overlays(&bytes, &overlays) {
        Ok(outcome) => {
            if let Some(state) = app.tools.get_mut("pdf_editor") {
                state.pdf_overlays.clear();
                state.pdf_overlay_draft = None;
                state.pdf_edit_status =
                    (!outcome.errors.is_empty()).then(|| outcome.errors.join("; "));
            }
            write_pdf(app, tx, outcome.bytes, "标注已写入");
        }
        Err(error) => {
            if let Some(state) = app.tools.get_mut("pdf_editor") {
                state.pdf_edit_status = Some(error.clone());
            }
            app.notify_error(
                bi(app.lang, "标注写入失败", "Overlay save failed").to_string(),
                error,
            );
        }
    }
}

/// 在当前页放置一条标注（归一化坐标）。
pub fn add_pdf_overlay(
    app: &mut QraftApp,
    kind: pdf_overlay::OverlayKind,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) {
    let Some(state) = app.tools.get_mut("pdf_editor") else {
        return;
    };
    let page = u32::try_from(state.page_index + 1).unwrap_or(1);
    let page_width = state
        .pdf_page_sizes
        .get(state.page_index)
        .map_or(612.0, |size| size.0)
        .max(1.0);
    let text = state.pdf_overlay_text.text.clone();
    let clamped = |value: f32| value.clamp(0.0, 1.0);
    let width = width.clamp(0.01, 1.0 - clamped(x));
    let height = height.clamp(0.01, 1.0 - clamped(y));
    state.pdf_overlay_seq = state.pdf_overlay_seq.wrapping_add(1);
    let id = format!("mark-{}", state.pdf_overlay_seq);
    let mut item = pdf_overlay::OverlayItem::new(id, kind, page, clamped(x), clamped(y));
    item.text = text;
    item.width = Some(width);
    item.height = Some(height);
    // 共享逻辑以“相对页宽”的字号写入（pt = font_size × 页宽），这里保持 14pt。
    item.font_size = Some((14.0 / page_width).clamp(0.001, 0.5));
    item.color = Some(kind.default_color().to_string());
    state.pdf_overlays.push(item);
    state.pdf_edit_status = None;
}

/// 删除一条标注。
pub fn remove_pdf_overlay(app: &mut QraftApp, index: usize) {
    if let Some(state) = app.tools.get_mut("pdf_editor")
        && index < state.pdf_overlays.len()
    {
        state.pdf_overlays.remove(index);
    }
}

/// 切换工作表。
pub fn show_sheet(app: &mut QraftApp, index: usize) {
    let Some(state) = app.tools.get_mut("office_editor") else {
        return;
    };
    state.sheet_index = index;
    refresh_derived_text(state);
}

/// 复制 PDF 当前页。
pub fn copy_pdf_page(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    let text = page_text_from_state(state);
    if !text.is_empty() {
        let label = bi(app.lang, "当前页", "Current page").to_string();
        app.copy_with_toast(tx, &text, label);
    }
}

/// 复制 Office 当前内容。
pub fn copy_office(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("office_editor") else {
        return;
    };
    if state.output_text.is_empty() {
        return;
    }
    let label = bi(app.lang, "文档内容", "Document text").to_string();
    let text = state.output_text.clone();
    app.copy_with_toast(tx, &text, label);
}

/// 复制 Markdown 源码。
pub fn copy_markdown(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("markdown_editor") else {
        return;
    };
    if state.input.text.is_empty() {
        return;
    }
    let label = bi(app.lang, "Markdown 源码", "Markdown source").to_string();
    let text = state.input.text.clone();
    app.copy_with_toast(tx, &text, label);
}

fn page_text_from_state(state: &ToolState) -> String {
    let Some(LoadedDocument::Pdf(doc)) = state.document.as_ref() else {
        return String::new();
    };
    page_text(doc, state.page_index)
}

/// 导出 PDF 全文为 `.txt`。
#[allow(clippy::needless_pass_by_ref_mut)] // 与工具条 `on_press` 回调签名一致
pub fn export_pdf(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    let Some(LoadedDocument::Pdf(doc)) = state.document.as_ref() else {
        return;
    };
    let text = pdf::export_text(doc);
    let default_name = state.file.as_ref().map_or_else(
        || "document.txt".to_string(),
        |path| {
            path.file_stem().map_or_else(
                || "document".to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            ) + ".txt"
        },
    );
    let options = FileDialogOptions {
        title: bi(app.lang, "导出 PDF 文本", "Export PDF text").to_string(),
        file_name: Some(default_name),
        ..FileDialogOptions::default()
    }
    .filter("Text", &["txt"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(path)) = result else {
            return;
        };
        if let Err(error) = std::fs::write(&path, &text) {
            app.notify_error(
                bi(app.lang, "导出失败", "Export failed").to_string(),
                error.to_string(),
            );
        } else {
            app.notify(
                bi(app.lang, "已导出", "Exported").to_string(),
                path.display().to_string(),
            );
        }
    });
}

/// 导出 Office 当前工作表 CSV 或全文文本。
#[allow(clippy::needless_pass_by_ref_mut)] // 与工具条 `on_press` 回调签名一致
/// 仅导出当前工作表为 CSV（与 xlsx 导出并列）。
pub fn export_office_csv(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("office_editor") else {
        return;
    };
    let Some(LoadedDocument::Office(doc)) = state.document.as_ref() else {
        return;
    };
    if !matches!(doc, office::OfficeDoc::Sheet(_)) {
        return;
    }
    let text = office_text(doc, state.sheet_index);
    let stem = state.file.as_ref().map_or_else(
        || "sheet".to_string(),
        |path| {
            path.file_stem().map_or_else(
                || "sheet".to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            )
        },
    );
    let options = FileDialogOptions {
        title: bi(app.lang, "导出当前工作表 CSV", "Export sheet as CSV").to_string(),
        file_name: Some(format!("{stem}.csv")),
        ..FileDialogOptions::default()
    }
    .filter("CSV", &["csv"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(path)) = result else {
            return;
        };
        if let Err(error) = std::fs::write(&path, &text) {
            app.notify_error(
                bi(app.lang, "导出失败", "Export failed").to_string(),
                error.to_string(),
            );
        } else {
            app.notify(
                bi(app.lang, "已导出", "Exported").to_string(),
                path.display().to_string(),
            );
        }
    });
}

/// 切换 Word 文本编辑：从原 docx 提取真实段落，写入 `state.input`（每行一段）。
pub fn toggle_office_edit(app: &mut QraftApp) {
    let Some(state) = app.tools.get_mut("office_editor") else {
        return;
    };
    if state.office_edit_mode {
        state.office_edit_mode = false;
        state.status = None;
        return;
    }
    let Some(LoadedDocument::Office(office::OfficeDoc::Word(_))) = state.document.as_ref() else {
        return;
    };
    if !state.input.text.is_empty() {
        state.office_edit_mode = true;
        state.status = Some(
            bi(
                app.lang,
                "每行一个段落；保存时保留原段落样式",
                "One paragraph per line; original paragraph styles are preserved",
            )
            .to_string(),
        );
        return;
    }
    let Some(path) = state.file.clone() else {
        return;
    };
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            state.error = Some(format!(
                "{}: {error}",
                bi(app.lang, "DOCX 编辑失败", "DOCX edit failed")
            ));
            return;
        }
    };
    match crate::logic::office_edit::extract_docx_paragraphs(&bytes) {
        Ok(paragraphs) => {
            state.input = TextEdit::new(paragraphs.join("\n"));
            state.office_edit_mode = true;
            state.error = None;
            state.status = Some(
                bi(
                    app.lang,
                    "每行一个段落；保存时保留原段落样式",
                    "One paragraph per line; original paragraph styles are preserved",
                )
                .to_string(),
            );
        }
        Err(error) => {
            state.error = Some(format!(
                "{}: {error}",
                bi(app.lang, "DOCX 编辑失败", "DOCX edit failed")
            ));
        }
    }
}

/// 把 `state.input` 的段落文本写回为新的 docx（保留 pPr/首个 rPr）。
pub fn save_office_docx(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("office_editor") else {
        return;
    };
    let Some(path) = state.file.clone() else {
        return;
    };
    let text = state.input.text.clone();
    let stem = path.file_stem().map_or_else(
        || "document".to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let bytes = match std::fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(
                bi(app.lang, "保存失败", "Save failed").to_string(),
                error.to_string(),
            );
            return;
        }
    };
    let paragraphs = text.lines().map(ToString::to_string).collect::<Vec<_>>();
    let rewritten = match crate::logic::office_edit::rewrite_docx_paragraphs(&bytes, &paragraphs) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(bi(app.lang, "保存失败", "Save failed").to_string(), error);
            return;
        }
    };
    let options = FileDialogOptions {
        title: bi(app.lang, "保存 DOCX", "Save DOCX").to_string(),
        file_name: Some(format!("{stem}-edited.docx")),
        ..FileDialogOptions::default()
    }
    .filter("Word document", &["docx"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(out_path)) = result else {
            return;
        };
        match std::fs::write(&out_path, &rewritten) {
            Ok(()) => {
                app.tool_state("office_editor").office_edit_mode = false;
                app.notify(
                    bi(app.lang, "已保存 DOCX", "DOCX saved").to_string(),
                    out_path.display().to_string(),
                );
            }
            Err(error) => app.notify_error(
                bi(app.lang, "保存失败", "Save failed").to_string(),
                error.to_string(),
            ),
        }
    });
}

/// 进入单元格编辑：选中行列并把当前值放进 `texts["cell_edit"]`。
pub fn begin_sheet_cell_edit(app: &mut QraftApp, row: usize, column: usize, value: String) {
    let lang = app.lang;
    let state = app.tools.ensure("office_editor");
    let truncated = match state.document.as_ref() {
        Some(LoadedDocument::Office(office::OfficeDoc::Sheet(workbook))) => workbook
            .sheets
            .get(state.sheet_index)
            .is_none_or(|sheet| sheet.truncated),
        _ => true,
    };
    if truncated {
        state.cell_edit = None;
        state.status = Some(
            bi(
                lang,
                "工作表超过解析上限，仅可查看，不能编辑",
                "Sheet exceeds the parsed limit; it is read-only",
            )
            .to_string(),
        );
        return;
    }
    state.cell_edit = Some((row, column));
    state.texts.insert("cell_edit", TextEdit::new(value));
    state.status = Some(
        bi(
            app.lang,
            "修改后点「应用」；保存 XLSX 时写入新文件",
            "Edit, then Apply; Save XLSX writes a new file",
        )
        .to_string(),
    );
}

/// 把编辑框内容写进覆盖层（不立即落盘）。
pub fn commit_sheet_cell_edit(app: &mut QraftApp, _tx: &mut Tx) {
    let state = app.tools.ensure("office_editor");
    let Some((row, column)) = state.cell_edit else {
        return;
    };
    let value = state
        .texts
        .get("cell_edit")
        .map_or_else(String::new, |edit| edit.text.clone());
    let Some(LoadedDocument::Office(office::OfficeDoc::Sheet(workbook))) = state.document.as_ref()
    else {
        state.cell_edit = None;
        return;
    };
    let Some(sheet) = workbook.sheets.get(state.sheet_index).cloned() else {
        state.cell_edit = None;
        return;
    };
    let sheet_index = state.sheet_index;
    crate::logic::office_export::set_sheet_cell(
        &mut state.edit_sheets,
        &sheet,
        sheet_index,
        row,
        column,
        value,
    );
    state.cell_edit = None;
    state.status = Some(
        bi(
            app.lang,
            "单元格已修改（未保存）",
            "Cell edited (not saved)",
        )
        .to_string(),
    );
}

/// 放弃当前单元格编辑。
pub fn cancel_sheet_cell_edit(app: &mut QraftApp, _tx: &mut Tx) {
    app.tools.ensure("office_editor").cell_edit = None;
}

/// 把编辑后的工作簿另存为 `<stem>-edited.xlsx`，成功后更新当前文档并清空覆盖层。
pub fn save_office_xlsx(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("office_editor") else {
        return;
    };
    let Some(path) = state.file.clone() else {
        return;
    };
    let Some(LoadedDocument::Office(office::OfficeDoc::Sheet(workbook))) = state.document.as_ref()
    else {
        return;
    };
    let merged = crate::logic::office_export::merged_workbook(workbook, &state.edit_sheets);
    let bytes = match crate::logic::office_export::workbook_to_xlsx(&merged) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(bi(app.lang, "保存失败", "Save failed").to_string(), error);
            return;
        }
    };
    let stem = path.file_stem().map_or_else(
        || "workbook".to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let options = FileDialogOptions {
        title: bi(app.lang, "保存 XLSX", "Save XLSX").to_string(),
        file_name: Some(format!("{stem}-edited.xlsx")),
        ..FileDialogOptions::default()
    }
    .filter("Excel workbook", &["xlsx"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(out_path)) = result else {
            return;
        };
        match std::fs::write(&out_path, &bytes) {
            Ok(()) => {
                let state = app.tools.ensure("office_editor");
                state.document = Some(LoadedDocument::Office(office::OfficeDoc::Sheet(merged)));
                state.edit_sheets.clear();
                state.cell_edit = None;
                app.notify(
                    bi(app.lang, "已保存 XLSX", "XLSX saved").to_string(),
                    out_path.display().to_string(),
                );
            }
            Err(error) => app.notify_error(
                bi(app.lang, "保存失败", "Save failed").to_string(),
                error.to_string(),
            ),
        }
    });
}

/// 导出 Office 文档：Word → docx、工作表 → xlsx，其余 → txt。
pub fn export_office(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("office_editor") else {
        return;
    };
    let Some(LoadedDocument::Office(doc)) = state.document.as_ref() else {
        return;
    };
    let (extension, bytes) = match doc {
        office::OfficeDoc::Sheet(workbook) => {
            let merged = crate::logic::office_export::merged_workbook(workbook, &state.edit_sheets);
            match crate::logic::office_export::workbook_to_xlsx(&merged) {
                Ok(bytes) => ("xlsx", bytes),
                Err(error) => {
                    app.notify_error(bi(app.lang, "导出失败", "Export failed").to_string(), error);
                    return;
                }
            }
        }
        office::OfficeDoc::Word(word) => {
            match crate::logic::office_export::word_to_docx(&word.blocks) {
                Ok(bytes) => ("docx", bytes),
                Err(error) => {
                    app.notify_error(bi(app.lang, "导出失败", "Export failed").to_string(), error);
                    return;
                }
            }
        }
        other => ("txt", office::plain_text(other).into_bytes()),
    };
    let stem = state.file.as_ref().map_or_else(
        || "document".to_string(),
        |path| {
            path.file_stem().map_or_else(
                || "document".to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            )
        },
    );
    let filter = if extension == "xlsx" {
        "Excel workbook"
    } else if extension == "docx" {
        "Word document"
    } else {
        "Text"
    };
    let options = FileDialogOptions {
        title: bi(app.lang, "导出文档内容", "Export document").to_string(),
        file_name: Some(format!("{stem}.{extension}")),
        ..FileDialogOptions::default()
    }
    .filter(filter, &[extension]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(path)) = result else {
            return;
        };
        if let Err(error) = std::fs::write(&path, &bytes) {
            app.notify_error(
                bi(app.lang, "导出失败", "Export failed").to_string(),
                error.to_string(),
            );
        } else {
            app.notify(
                bi(app.lang, "已导出", "Exported").to_string(),
                path.display().to_string(),
            );
        }
    });
}

/// 保存 Markdown；无路径或「另存为」时先弹保存对话框。
pub fn save_markdown(app: &mut QraftApp, tx: &mut Tx, save_as: bool) {
    let Some(state) = app.tools.get("markdown_editor") else {
        return;
    };
    let text = state.input.text.clone();
    let current = state.file.clone();
    if !save_as && let Some(path) = current {
        write_markdown(app, path, text);
        return;
    }
    let default_name = state.file.as_ref().map_or_else(
        || "untitled.md".to_string(),
        |path| {
            path.file_name().map_or_else(
                || "untitled.md".to_string(),
                |name| name.to_string_lossy().into_owned(),
            )
        },
    );
    let options = FileDialogOptions {
        title: bi(app.lang, "保存 Markdown", "Save Markdown").to_string(),
        file_name: Some(default_name),
        ..FileDialogOptions::default()
    }
    .filter("Markdown", MARKDOWN_EXTENSIONS);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(path)) = result else {
            return;
        };
        write_markdown(app, path, text);
    });
}

fn write_markdown(app: &mut QraftApp, path: PathBuf, text: String) {
    let lang = app.lang;
    let display = path.display().to_string();

    // 保存前校验磁盘 mtime：外部改写时拒绝覆盖，避免静默丢别人的改动。
    let conflict = {
        let Some(state) = app.tools.get("markdown_editor") else {
            return;
        };
        path.exists()
            && state.saved_mtime.is_some_and(|expected| {
                file_mtime(&path).is_some_and(|current| current != expected)
            })
            && std::fs::read_to_string(&path).is_ok_and(|disk| disk != state.saved_text)
    };
    if conflict {
        if let Some(state) = app.tools.get_mut("markdown_editor") {
            state.error = Some(bi(
                lang,
                "文件已在磁盘上修改，保存已取消；请重新打开文件载入最新内容",
                "File changed on disk; save cancelled. Reopen the file to load the latest content.",
            )
            .to_string());
        }
        app.markdown_close_pending = false;
        app.close_requested = false;
        return;
    }

    let outcome = {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        match std::fs::write(&path, &text) {
            Ok(()) => {
                let mtime = file_mtime(&path);
                state.file = Some(path);
                state.saved_text = text;
                state.saved_mtime = mtime;
                state.error = None;
                Ok(())
            }
            Err(error) => {
                state.error = Some(format!("{}: {error}", bi(lang, "保存失败", "Save failed")));
                Err(error.to_string())
            }
        }
    };
    match outcome {
        Ok(()) => {
            app.notify(bi(lang, "已保存", "Saved").to_string(), display);
            if app.markdown_close_pending {
                crate::tools::documents::discard_markdown_close(app);
            }
        }
        Err(error) => app.notify_error(bi(lang, "保存失败", "Save failed").to_string(), error),
    }
}

/// 新建 Markdown 文档；有未保存修改时拒绝清空，避免静默丢稿。
pub fn new_markdown(app: &mut QraftApp) {
    if markdown_dirty(app) {
        app.notify_error(
            bi(app.lang, "有未保存的修改", "Unsaved changes").to_string(),
            bi(
                app.lang,
                "请先保存或另存为，再新建文档",
                "Save or Save As before creating a new document",
            )
            .to_string(),
        );
        return;
    }
    if let Some(state) = app.tools.get_mut("markdown_editor") {
        state.input = TextEdit::new("");
        state.output = TextEdit::new("");
        state.output_text.clear();
        state.file = None;
        state.saved_text.clear();
        state.saved_mtime = None;
        state.error = None;
        state.status = None;
    }
}

/// 关闭 Markdown 文档：有未保存修改时拒绝，否则清空并回到欢迎页。
pub fn close_markdown(app: &mut QraftApp) {
    if markdown_dirty(app) {
        app.notify_error(
            bi(app.lang, "有未保存的修改", "Unsaved changes").to_string(),
            bi(
                app.lang,
                "请先保存或另存为，再关闭文档",
                "Save or Save As before closing the document",
            )
            .to_string(),
        );
        return;
    }
    new_markdown(app);
    app.open_page(crate::app::Page::Welcome);
}

/// 导出 Markdown 为独立 HTML 文件（表格/删除线/任务列表/脚注开启）。
#[allow(clippy::needless_pass_by_ref_mut)] // 与工具条 `on_press` 回调签名一致
pub fn export_markdown_html(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("markdown_editor") else {
        return;
    };
    let source = state.input.text.clone();
    let default_name = state.file.as_ref().map_or_else(
        || "untitled.html".to_string(),
        |path| {
            path.file_stem().map_or_else(
                || "untitled".to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            ) + ".html"
        },
    );
    let mut options = pulldown_cmark::Options::empty();
    options.insert(pulldown_cmark::Options::ENABLE_TABLES);
    options.insert(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
    options.insert(pulldown_cmark::Options::ENABLE_TASKLISTS);
    options.insert(pulldown_cmark::Options::ENABLE_FOOTNOTES);
    let parser = pulldown_cmark::Parser::new_ext(&source, options);
    let mut body = String::with_capacity(source.len() + 256);
    pulldown_cmark::html::push_html(&mut body, parser);
    let html = format!(
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<style>\nbody{{max-width:860px;margin:2rem auto;padding:0 1rem;font:16px/1.7 system-ui,sans-serif;color:#1f2328;}}\npre{{overflow:auto;padding:1rem;background:#f6f8fa;border-radius:6px;}}\ncode{{font-family:ui-monospace,Consolas,monospace;}}\ntable{{border-collapse:collapse;}}td,th{{border:1px solid #d0d7de;padding:.35rem .6rem;}}\nblockquote{{margin:0;padding-left:1rem;border-left:4px solid #d0d7de;color:#57606a;}}\n</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
        title = default_name.trim_end_matches(".html"),
        body = body
    );
    let options = FileDialogOptions {
        title: bi(app.lang, "导出 Markdown HTML", "Export Markdown HTML").to_string(),
        file_name: Some(default_name),
        ..FileDialogOptions::default()
    }
    .filter("HTML", &["html"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(path)) = result else {
            return;
        };
        if let Err(error) = std::fs::write(&path, &html) {
            app.notify_error(
                bi(app.lang, "导出失败", "Export failed").to_string(),
                error.to_string(),
            );
        } else {
            app.notify(
                bi(app.lang, "已导出", "Exported").to_string(),
                path.display().to_string(),
            );
        }
    });
}

/// 解析 Markdown 预览块（仅测试使用；视图改由 rune-kit Markdown 渲染）。
#[cfg(test)]
#[must_use]
pub fn markdown_blocks(source: &str) -> Vec<markdown::Block> {
    markdown::parse_markdown(source)
}

/// 用左右标记包住选区；无选区时插入占位文本并选中占位。
pub fn markdown_wrap(app: &mut QraftApp, left: &str, right: &str, placeholder: &str) {
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return;
    };
    let edit = &mut state.input;
    let start = edit.anchor.min(edit.focus).min(edit.text.len());
    let end = edit.anchor.max(edit.focus).min(edit.text.len());
    let start = boundary(&edit.text, start);
    let end = boundary(&edit.text, end);
    let selected = edit.text.get(start..end).unwrap_or_default().to_string();
    let (inserted, selection) = wrap_text(&selected, left, right, placeholder);
    edit.text.replace_range(start..end, &inserted);
    edit.anchor = start + selection.0;
    edit.focus = start + selection.1;
}

/// 给选区覆盖的每一行加前缀；无选区时只处理光标所在行。
pub fn markdown_prefix(app: &mut QraftApp, prefix: &str) {
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return;
    };
    let edit = &mut state.input;
    let start = boundary(&edit.text, edit.anchor.min(edit.focus).min(edit.text.len()));
    let end = boundary(&edit.text, edit.anchor.max(edit.focus).min(edit.text.len()));
    let line_start = edit.text[..start].rfind('\n').map_or(0, |index| index + 1);
    let line_end = edit.text[end..]
        .find('\n')
        .map_or(edit.text.len(), |index| end + index);
    let segment = edit.text[line_start..line_end].to_string();
    let cursor_line = start - line_start;
    let lines: Vec<&str> = segment.split('\n').collect();
    let mut inserted = String::new();
    let mut cursor_shift = 0;
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            inserted.push('\n');
        }
        if line.is_empty() && lines.len() > 1 {
            continue;
        }
        if index <= cursor_line {
            cursor_shift += prefix.len();
        }
        inserted.push_str(prefix);
        inserted.push_str(line);
    }
    edit.text.replace_range(line_start..line_end, &inserted);
    edit.anchor = line_start + cursor_line + cursor_shift;
    edit.focus = edit.anchor;
}

/// 在光标处插入模板。
pub fn markdown_insert(app: &mut QraftApp, template: &str) {
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return;
    };
    let edit = &mut state.input;
    let at = boundary(&edit.text, edit.focus.min(edit.text.len()));
    edit.text.insert_str(at, template);
    edit.anchor = at + template.len();
    edit.focus = edit.anchor;
}

fn wrap_text(
    selected: &str,
    left: &str,
    right: &str,
    placeholder: &str,
) -> (String, (usize, usize)) {
    if selected.is_empty() {
        let inserted = format!("{left}{placeholder}{right}");
        let start = left.len();
        return (inserted, (start, start + placeholder.len()));
    }
    let inserted = format!("{left}{selected}{right}");
    let start = left.len();
    (inserted, (start, start + selected.len()))
}

/// UTF-8 边界校正：光标索引来自编辑器，正常情况已在边界上。
fn boundary(text: &str, mut index: usize) -> usize {
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_dirty_tracks_saved_text() {
        let mut app = crate::app::QraftApp::default();
        let state = app.tools.ensure("markdown_editor");
        state.input = TextEdit::new("draft");
        state.saved_text = "draft".to_string();
        assert!(!markdown_dirty(&app));
        app.tool_state("markdown_editor").input = TextEdit::new("changed");
        assert!(markdown_dirty(&app));
    }

    #[test]
    fn routes_extensions_to_tools() {
        assert_eq!(tool_for_path(Path::new("a.PDF")), Some("pdf_editor"));
        assert_eq!(tool_for_path(Path::new("book.xlsx")), Some("office_editor"));
        assert_eq!(
            tool_for_path(Path::new("notes.md")),
            Some("markdown_editor")
        );
        assert_eq!(tool_for_path(Path::new("main.rs")), None);
    }

    #[test]
    fn rejects_oversized_pdf() {
        let oversized = vec![0; usize::try_from(pdf::MAX_PDF_BYTES).unwrap() + 1];
        assert!(load_pdf(&oversized, Lang::ZhCn).is_err());
    }

    #[test]
    fn wraps_and_prefixes_plain_text() {
        let (text, selection) = wrap_text("abc", "**", "**", "bold");
        assert_eq!(text, "**abc**");
        assert_eq!(selection, (2, 5));

        let (text, selection) = wrap_text("", "**", "**", "bold");
        assert_eq!(text, "**bold**");
        assert_eq!(selection, (2, 6));
    }

    #[test]
    fn markdown_blocks_parse() {
        let blocks = markdown_blocks("# 标题\n\n正文");
        assert_eq!(blocks.len(), 2);
    }

    /// 构造一页的最小 PDF（多个用例共用的夹具）。
    fn minimal_pdf_bytes() -> Vec<u8> {
        use lopdf::{Document, Object, Stream, dictionary};

        let mut doc = Document::with_version("1.5");
        let root_pages = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let content_id = doc.add_object(Stream::new(
            dictionary! {},
            b"BT /F1 18 Tf 72 720 Td (Hello PDF) Tj ET".to_vec(),
        ));
        let first_page = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => root_pages,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Contents" => content_id,
            "Resources" => resources_id,
        });
        doc.objects.insert(
            root_pages,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![first_page.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => root_pages,
        });
        doc.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save pdf");
        bytes
    }

    #[test]
    fn loads_minimal_pdf() {
        let bytes = minimal_pdf_bytes();

        let doc = load_pdf(&bytes, Lang::ZhCn).expect("load pdf");
        assert_eq!(doc.page_count, 1);
        assert_eq!(doc.pages.len(), 1);

        let path = std::env::temp_dir().join(format!(
            "qraft-rune-pdf-render-{}-{}.pdf",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        std::fs::write(&path, &bytes).expect("write pdf");
        let png = render_pdf_page(&path, 0, 1.5).expect("render page");
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn pdf_continuous_mode_renders_virtual_rows() {
        let mut app = crate::app::QraftApp::default();
        app.current_tool = Some("pdf_editor");
        app.page = crate::app::Page::Tool;
        let doc = load_pdf(&minimal_pdf_bytes(), Lang::ZhCn).expect("pdf");
        let state = app.tool_state("pdf_editor");
        state.document = Some(LoadedDocument::Pdf(doc));
        state.pdf_continuous = true;

        let mut runtime = rune::Runtime::new(
            app,
            crate::app::view,
            (1200.0, 800.0),
            rune::Env::new(false, 1.0),
        );
        runtime.frame(0.0);
        assert!(
            runtime.find("pdf-continuous-rows").is_some(),
            "continuous PDF view did not render"
        );
    }

    #[test]
    fn pdf_continuous_toggle_resets_page_cache() {
        let mut app = crate::app::QraftApp::default();
        {
            let state = app.tool_state("pdf_editor");
            state.pdf_zoom = 2.0;
            state.pdf_page_images.insert(0, vec![1, 2, 3]);
        }
        set_pdf_continuous(&mut app, true);
        let state = app.tools.get("pdf_editor").expect("pdf state");
        assert!(state.pdf_continuous);
        assert!(state.pdf_page_images.is_empty());
        assert_eq!(state.pdf_zoom, 2.0);
        set_pdf_continuous(&mut app, false);
        let state = app.tools.get("pdf_editor").expect("pdf state");
        assert!(!state.pdf_continuous);
        assert!(state.pdf_page_images.is_empty());
    }

    #[test]
    fn office_legacy_returns_conversion_hint() {
        let doc = load_office(b"old", "doc", Lang::ZhCn).expect("legacy");
        assert!(matches!(doc, office::OfficeDoc::Legacy(ref ext) if ext == "doc"));
        assert!(office_text(&doc, 0).contains("doc"));
    }

    /// 带文本、复选与签名域的最小 `AcroForm` PDF。
    fn pdf_form_fixture() -> Vec<u8> {
        use lopdf::{Document, Object, dictionary, text_string};

        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let on_id = doc.add_object(dictionary! { "Type" => "XObject" });
        let off_id = doc.add_object(dictionary! { "Type" => "XObject" });
        let text_id = doc.add_object(dictionary! {
            "FT" => "Tx",
            "T" => text_string("name"),
            "V" => text_string("Alice"),
        });
        let checkbox_id = doc.add_object(dictionary! {
            "FT" => "Btn",
            "T" => text_string("agree"),
            "V" => "Yes",
            "AP" => dictionary! {
                "N" => dictionary! { "Yes" => on_id, "Off" => off_id },
            },
        });
        let signature_id = doc.add_object(dictionary! {
            "FT" => "Sig",
            "T" => text_string("signature"),
        });
        let acro_id = doc.add_object(dictionary! {
            "Fields" => vec![text_id.into(), checkbox_id.into(), signature_id.into()],
        });
        let leaf_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![leaf_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
            "AcroForm" => acro_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save form pdf");
        bytes
    }

    #[test]
    fn pdf_form_state_uses_shared_model_and_signature_is_read_only() {
        let bytes = pdf_form_fixture();
        let mut state = ToolState::new("pdf_editor");
        refresh_form_state(&mut state, &bytes);

        assert_eq!(state.pdf_form_fields.len(), 3);
        let signature = state
            .pdf_form_fields
            .iter()
            .find(|field| field.name == "signature")
            .expect("signature field");
        assert_eq!(signature.kind, pdf_form::FieldKind::Signature);
        assert!(signature.read_only, "签名域必须只读");
        assert!(!state.pdf_form_values.contains_key("signature"));
        assert_eq!(
            state.pdf_form_values.get("agree").map(String::as_str),
            Some("true")
        );
        assert!(state.pdf_form_edits.contains_key("name"));
        assert!(!state.pdf_form_edits.contains_key("agree"));

        assert!(!pdf_form::has_changed(
            &state.pdf_form_fields,
            &state.pdf_form_values
        ));
        let untouched =
            pdf_form::apply_values(&bytes, &std::collections::BTreeMap::new()).expect("apply");
        assert_eq!(untouched.errors, Vec::<String>::new());
        assert_eq!(untouched.bytes, bytes);

        assert_eq!(pdf_edit::parse_page_range("1", 1).expect("range"), vec![1]);
        assert!(pdf_edit::parse_page_range("2", 1).is_err());
    }

    #[test]
    fn truncated_sheet_rejects_cell_edit() {
        let mut app = crate::app::QraftApp::default();
        let truncated_sheet = office::SheetData {
            name: "Data".to_string(),
            rows: vec![vec!["a".to_string()]],
            total_rows: 5000,
            total_cols: 1,
            truncated: true,
        };
        app.tool_state("office_editor").document = Some(LoadedDocument::Office(
            office::OfficeDoc::Sheet(office::Workbook {
                sheets: vec![truncated_sheet],
                truncated: false,
            }),
        ));
        begin_sheet_cell_edit(&mut app, 0, 0, "a".to_string());
        let state = app.tools.get("office_editor").expect("office state");
        assert!(state.cell_edit.is_none(), "截断表不得进入单元格编辑");
        assert!(state.status.is_some());

        let editable_sheet = office::SheetData {
            name: "Ok".to_string(),
            rows: vec![vec!["a".to_string()]],
            total_rows: 1,
            total_cols: 1,
            truncated: false,
        };
        app.tool_state("office_editor").document = Some(LoadedDocument::Office(
            office::OfficeDoc::Sheet(office::Workbook {
                sheets: vec![editable_sheet],
                truncated: false,
            }),
        ));
        begin_sheet_cell_edit(&mut app, 0, 0, "a".to_string());
        assert!(
            app.tools
                .get("office_editor")
                .and_then(|state| state.cell_edit)
                .is_some()
        );
    }
}
