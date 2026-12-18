//! PDF 工作区：多文档标签、hayro 页面栅格化、50–300% 缩放与适合宽度、
//! 翻页、AcroForm 表单编辑、叠加标注、页面提取 / 合并 / 页面图片导出。

use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use nsh_core::{
    element::{FileDropEvent, Interactive},
    geometry::px,
    prelude::*,
};

use crate::catalog;
use crate::files;
use crate::i18n::tr;
use crate::logic::pdf::{PdfDoc, PdfInfo};
use crate::logic::pdf_form::{self, FieldKind, FormField};
use crate::logic::pdf_overlay::{self, OverlayItem, OverlayKind};
use crate::state::{self, ToastKind};
use crate::theme::{self, Theme};
use crate::tokens;
use crate::tools::ui as tool_ui;

const MAX_PDF_BYTES: u64 = 100 * 1024 * 1024;
const ZOOM_MIN: u16 = 50;
const ZOOM_MAX: u16 = 300;
const ZOOM_STEP: u16 = 25;
const SIDE_WIDTH: f32 = 320.0;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

type RenderKey = (u64, u32, u16);
type RenderedPixels = (u32, u32, Arc<[u8]>);

thread_local! {
    /// 已渲染页面位图缓存：key = (文档 id, 0 基页号, 缩放百分比)。
    static RENDERED: RefCell<HashMap<RenderKey, RenderedPixels>> =
        RefCell::new(HashMap::new());
    /// 文档字节存储（不进入信号状态，避免大缓冲参与克隆与相等比较）。
    static BYTES: RefCell<HashMap<u64, Arc<Vec<u8>>>> = RefCell::new(HashMap::new());
}

fn store_bytes(id: u64, bytes: Vec<u8>) -> usize {
    let len = bytes.len();
    BYTES.with(|store| {
        store.borrow_mut().insert(id, Arc::new(bytes));
    });
    len
}

fn bytes_of(id: u64) -> Option<Arc<Vec<u8>>> {
    BYTES.with(|store| store.borrow().get(&id).cloned())
}

fn drop_bytes(id: u64) {
    BYTES.with(|store| {
        store.borrow_mut().remove(&id);
    });
}

#[derive(Clone, Debug, PartialEq)]
pub struct PdfTab {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub title: String,
    pub bytes_len: usize,
    pub info: PdfInfo,
    pub page_count: usize,
    pub page_sizes: Vec<(f32, f32)>,
    pub current_page: usize,
    pub zoom: u16,
    pub fields: Vec<FormField>,
    pub values: BTreeMap<String, String>,
    pub overlays: Vec<OverlayItem>,
    pub rendered_key: Option<RenderKey>,
    pub render_size: Option<(u32, u32)>,
    pub rendering: Option<RenderKey>,
    pub render_error: Option<String>,
    pub modified: bool,
    pub view_mode: PdfViewMode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PdfViewMode {
    Viewer,
    Text,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PdfWorkspace {
    pub tabs: Vec<PdfTab>,
    pub active: Option<u64>,
    pub extract_range: String,
    pub overlay_kind: OverlayKindLite,
    pub overlay_text: String,
    pub overlay_x: String,
    pub overlay_y: String,
    pub overlay_width: String,
    pub overlay_height: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OverlayKindLite {
    Text,
    Note,
    Highlight,
    Strike,
}

impl OverlayKindLite {
    fn to_kind(self) -> OverlayKind {
        match self {
            Self::Text => OverlayKind::Text,
            Self::Note => OverlayKind::Note,
            Self::Highlight => OverlayKind::Highlight,
            Self::Strike => OverlayKind::Strike,
        }
    }
}

impl Default for PdfWorkspace {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active: None,
            extract_range: String::new(),
            overlay_kind: OverlayKindLite::Text,
            overlay_text: String::new(),
            overlay_x: "0.1".to_owned(),
            overlay_y: "0.1".to_owned(),
            overlay_width: "0.2".to_owned(),
            overlay_height: "0.03".to_owned(),
        }
    }
}

fn signal() -> Signal<PdfWorkspace> {
    global::<PdfWorkspace>()
}

pub fn state() -> PdfWorkspace {
    signal().with(Clone::clone)
}

fn update(f: impl FnOnce(&mut PdfWorkspace)) {
    let mut next = state();
    f(&mut next);
    signal().set(next);
}

/// 缩放百分比夹取到 50–300。
pub fn clamp_zoom(zoom: u16) -> u16 {
    zoom.clamp(ZOOM_MIN, ZOOM_MAX)
}

/// 适合宽度缩放（页面 MediaBox 宽 pt → 目标逻辑宽）。
pub fn fit_width_zoom(page_width_pt: f32, available_width: f32) -> u16 {
    if page_width_pt <= 0.0 || available_width <= 0.0 {
        return 100;
    }
    let ratio = available_width / page_width_pt * 100.0;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let zoom = ratio.round() as i32;
    clamp_zoom(u16::try_from(zoom.clamp(i32::from(ZOOM_MIN), i32::from(ZOOM_MAX))).unwrap_or(100))
}

/// 打开本地 PDF（多标签；同路径激活已有标签）。
pub fn open_path(path: PathBuf) {
    let path_text = path.display().to_string();
    let existing = state()
        .tabs
        .iter()
        .find(|tab| {
            tab.path
                .as_ref()
                .is_some_and(|p| p.display().to_string() == path_text)
        })
        .map(|tab| tab.id);
    if let Some(id) = existing {
        update(|ws| ws.active = Some(id));
        return;
    }
    match open_tab_from_path(path) {
        Ok(loaded) => {
            let id = loaded.id;
            let bytes_len = store_bytes(id, loaded.bytes);
            update(|ws| {
                ws.tabs.push(PdfTab {
                    id,
                    path: loaded.path,
                    title: loaded.title,
                    bytes_len,
                    info: loaded.info,
                    page_count: loaded.page_count,
                    page_sizes: loaded.page_sizes,
                    current_page: 0,
                    zoom: 100,
                    fields: loaded.fields,
                    values: loaded.values,
                    overlays: loaded.overlays,
                    rendered_key: None,
                    render_size: None,
                    rendering: None,
                    render_error: None,
                    modified: false,
                    view_mode: PdfViewMode::Viewer,
                });
                ws.active = Some(id);
            });
        }
        Err(error) => state::toast(ToastKind::Error, error),
    }
}

struct LoadedPdf {
    id: u64,
    path: Option<PathBuf>,
    title: String,
    bytes: Vec<u8>,
    info: PdfInfo,
    page_count: usize,
    page_sizes: Vec<(f32, f32)>,
    fields: Vec<FormField>,
    values: BTreeMap<String, String>,
    overlays: Vec<OverlayItem>,
}

fn load_pdf_tab(bytes: Vec<u8>, path: Option<PathBuf>, title: String) -> Result<LoadedPdf, String> {
    let doc: PdfDoc = crate::logic::pdf::load_pdf(&bytes)?;
    let fields = pdf_form::extract_fields(&bytes).unwrap_or_default();
    let values = pdf_form::initial_values(&fields);
    Ok(LoadedPdf {
        id: next_id(),
        path,
        title,
        bytes,
        info: doc.info,
        page_count: doc.page_count,
        page_sizes: doc.page_sizes,
        fields,
        values,
        overlays: Vec::new(),
    })
}

fn open_tab_from_path(path: PathBuf) -> Result<LoadedPdf, String> {
    let bytes = files::read_bytes(&path, MAX_PDF_BYTES)?;
    load_pdf_tab(bytes, Some(path.clone()), files::file_title(&path))
}

/// 120 ms 周期检查：当前活动 PDF 标签的页/缩放变化后启动渲染任务。
///
/// 由 `state::init` 注册的 interval 回调驱动（拥有持久 owner），
/// 避免在渲染作用域内 `spawn` 导致任务随响应式 owner 回收而取消。
pub fn tick() {
    if crate::state::shell().current_tool.as_deref() != Some("pdf_editor") {
        return;
    }
    let Some(id) = state().active else {
        return;
    };
    let Some(tab) = state().tabs.iter().find(|tab| tab.id == id).cloned() else {
        return;
    };
    let key: RenderKey = (id, u32::try_from(tab.current_page).unwrap_or(0), tab.zoom);
    if tab.rendered_key == Some(key) || tab.rendering == Some(key) {
        return;
    }
    if RENDERED.with(|cache| cache.borrow().contains_key(&key)) {
        let size = RENDERED.with(|cache| {
            cache
                .borrow()
                .get(&key)
                .map(|(width, height, _)| (*width, *height))
        });
        update(|ws| {
            if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == id) {
                tab.rendered_key = Some(key);
                tab.render_size = size;
                tab.rendering = None;
                tab.render_error = None;
            }
        });
        return;
    }
    let Some(bytes) = bytes_of(id) else {
        return;
    };
    update(|ws| {
        if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.rendering = Some(key);
            tab.render_error = None;
        }
    });
    let scale = f32::from(tab.zoom) / 100.0;
    let page_index = tab.current_page;
    let Some(service) = crate::tools::service::ToolService::global() else {
        update(|ws| {
            if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == id) {
                tab.rendering = None;
                tab.render_error = Some("渲染运行时不可用".to_owned());
            }
        });
        return;
    };
    let rx = service.run_blocking(move || -> Result<(u32, u32, Vec<u8>), String> {
        let png = crate::logic::pdf_render::render_page_png(bytes.as_slice(), page_index, scale)?;
        let image =
            image::load_from_memory(&png).map_err(|error| format!("图片解码失败: {error}"))?;
        let rgba = image.to_rgba8();
        let (width, height) = rgba.dimensions();
        Ok((width, height, rgba.into_raw()))
    });
    spawn(async move {
        let outcome = rx.await;
        match outcome {
            Ok(Ok(Ok((width, height, raw)))) => {
                let pixels = Arc::<[u8]>::from(raw);
                RENDERED.with(|cache| {
                    let mut cache = cache.borrow_mut();
                    if cache.len() > 48 {
                        cache.clear();
                    }
                    cache.insert(key, (width, height, pixels));
                });
                update(|ws| {
                    if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == id)
                        && tab.rendering == Some(key)
                    {
                        tab.rendered_key = Some(key);
                        tab.render_size = Some((width, height));
                        tab.rendering = None;
                        tab.render_error = None;
                    }
                });
            }
            Ok(Ok(Err(error))) | Ok(Err(error)) => {
                update(|ws| {
                    if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == id) {
                        tab.rendering = None;
                        tab.render_error = Some(error);
                    }
                });
            }
            Err(error) => {
                update(|ws| {
                    if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == id) {
                        tab.rendering = None;
                        tab.render_error = Some(format!("渲染任务中断: {error}"));
                    }
                });
            }
        }
    });
}

fn set_page(id: u64, page: usize) {
    update(|ws| {
        if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == id)
            && page < tab.page_count
        {
            tab.current_page = page;
            tab.render_error = None;
        }
    });
}

fn adjust_zoom(id: u64, delta: i16) {
    update(|ws| {
        if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == id) {
            let next = i32::from(tab.zoom) + i32::from(delta) * i32::from(ZOOM_STEP);
            let clamped = next.clamp(i32::from(ZOOM_MIN), i32::from(ZOOM_MAX));
            tab.zoom = u16::try_from(clamped).unwrap_or(100);
            tab.render_error = None;
        }
    });
}

fn set_zoom(id: u64, zoom: u16) {
    update(|ws| {
        if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.zoom = clamp_zoom(zoom);
            tab.render_error = None;
        }
    });
}

fn fit_width(id: u64) {
    let Some(tab) = state().tabs.iter().find(|tab| tab.id == id).cloned() else {
        return;
    };
    let page_width = tab
        .page_sizes
        .get(tab.current_page)
        .map_or(595.0, |(width, _)| *width);
    let available = (state::content_width() - SIDE_WIDTH - 64.0).max(240.0);
    let zoom = fit_width_zoom(page_width, available);
    set_zoom(id, zoom);
}

fn close_tab(id: u64) {
    drop_bytes(id);
    RENDERED.with(|cache| cache.borrow_mut().retain(|key, _| key.0 != id));
    update(|ws| {
        ws.tabs.retain(|tab| tab.id != id);
        if ws.active == Some(id) {
            ws.active = ws.tabs.last().map(|tab| tab.id);
        }
    });
}

fn set_form_value(name: &str, value: String) {
    update(|ws| {
        if let Some(id) = ws.active
            && let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == id)
        {
            tab.values.insert(name.to_owned(), value);
            tab.modified = true;
        }
    });
}

fn add_overlay() {
    let ws = state();
    let Some(id) = ws.active else {
        return;
    };
    let Some(tab) = ws.tabs.iter().find(|tab| tab.id == id) else {
        return;
    };
    let parse = |value: &str, fallback: f32| -> f32 {
        value
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|v| v.is_finite())
            .unwrap_or(fallback)
    };
    let x = parse(&ws.overlay_x, 0.1).clamp(0.0, 0.95);
    let y = parse(&ws.overlay_y, 0.1).clamp(0.0, 0.95);
    let width = parse(&ws.overlay_width, 0.2).clamp(0.01, 1.0);
    let height = parse(&ws.overlay_height, 0.03).clamp(0.005, 1.0);
    let kind = ws.overlay_kind.to_kind();
    let text = ws.overlay_text.trim().to_owned();
    if matches!(kind, OverlayKind::Text | OverlayKind::Note) && text.is_empty() {
        state::toast(ToastKind::Info, tr("请输入标注文本"));
        return;
    }
    let mut item = OverlayItem::new(
        format!("ov-{}", next_id()),
        kind,
        u32::try_from(tab.current_page + 1).unwrap_or(1),
        x,
        y,
    );
    item.text = text;
    item.width = Some(width);
    item.height = Some(height);
    if matches!(kind, OverlayKind::Text | OverlayKind::Note) {
        item.font_size = Some(0.02);
    }
    update(|ws| {
        if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.overlays.push(item);
            tab.modified = true;
        }
    });
}

fn remove_overlay(overlay_id: &str) {
    update(|ws| {
        if let Some(id) = ws.active
            && let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == id)
        {
            tab.overlays.retain(|item| item.id != overlay_id);
            tab.modified = true;
        }
    });
}

fn collect_bytes(tab: &PdfTab, bytes: &[u8]) -> Result<(Vec<u8>, Vec<String>), String> {
    let mut out = bytes.to_vec();
    let mut errors = Vec::new();
    if pdf_form::has_changed(&tab.fields, &tab.values) {
        let outcome = pdf_form::apply_values(&out, &tab.values)?;
        out = outcome.bytes;
        errors.extend(outcome.errors);
    }
    if !tab.overlays.is_empty() {
        let outcome = pdf_overlay::apply_overlays(&out, &tab.overlays)?;
        out = outcome.bytes;
        errors.extend(outcome.errors);
    }
    Ok((out, errors))
}

fn save_tab(id: u64) {
    let Some(tab) = state().tabs.iter().find(|tab| tab.id == id).cloned() else {
        return;
    };
    if let Some(path) = tab.path.clone() {
        write_tab_to(id, path);
    } else {
        save_tab_as(id);
    }
}

fn save_tab_as(id: u64) {
    let Some(tab) = state().tabs.iter().find(|tab| tab.id == id).cloned() else {
        return;
    };
    let name = tab.title.clone();
    files::save_file(&name, "PDF", &["pdf"], move |path| {
        let path = files::ensure_extension(path, "pdf");
        write_tab_to(id, path);
    });
}

fn write_tab_to(id: u64, path: PathBuf) {
    let Some(tab) = state().tabs.iter().find(|tab| tab.id == id).cloned() else {
        return;
    };
    let Some(bytes) = bytes_of(id) else {
        return;
    };
    let (final_bytes, errors) = match collect_bytes(&tab, bytes.as_slice()) {
        Ok(outcome) => outcome,
        Err(error) => {
            state::toast(ToastKind::Error, error);
            return;
        }
    };
    if let Err(error) = files::write_bytes(&path, &final_bytes) {
        state::toast(ToastKind::Error, error);
        return;
    }
    let fields = pdf_form::extract_fields(&final_bytes).unwrap_or_default();
    let values = pdf_form::initial_values(&fields);
    let page_count =
        crate::logic::pdf::load_pdf(&final_bytes).map_or(tab.page_count, |doc| doc.page_count);
    let title = files::file_title(&path);
    let bytes_len = store_bytes(id, final_bytes);
    RENDERED.with(|cache| cache.borrow_mut().retain(|key, _| key.0 != id));
    update(|ws| {
        if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.path = Some(path.clone());
            tab.title = title;
            tab.bytes_len = bytes_len;
            tab.fields = fields;
            tab.values = values;
            tab.overlays.clear();
            tab.modified = false;
            tab.page_count = page_count.max(1);
            tab.rendered_key = None;
            tab.rendering = None;
            if tab.current_page >= tab.page_count {
                tab.current_page = tab.page_count - 1;
            }
        }
    });
    let message = if errors.is_empty() {
        tr("已保存").to_owned()
    } else {
        format!("{}: {}", tr("已保存"), errors.join("; "))
    };
    state::toast(ToastKind::Success, message);
}

fn extract_pages_range(id: u64) {
    let ws = state();
    let Some(tab) = ws.tabs.iter().find(|tab| tab.id == id).cloned() else {
        return;
    };
    let Some(bytes) = bytes_of(id) else {
        return;
    };
    let range = ws.extract_range.trim().to_owned();
    let pages = match crate::logic::pdf_edit::parse_page_range(&range, tab.page_count) {
        Ok(pages) => pages,
        Err(error) => {
            state::toast(ToastKind::Error, error);
            return;
        }
    };
    match crate::logic::pdf_edit::extract_pages(bytes.as_slice(), &pages) {
        Ok(out) => {
            let name = format!("{}.pdf", tab.title.trim_end_matches(".pdf"));
            files::save_file(&name, "PDF", &["pdf"], move |path| {
                let path = files::ensure_extension(path, "pdf");
                match files::write_bytes(&path, &out) {
                    Ok(()) => state::toast(ToastKind::Success, tr("已保存")),
                    Err(error) => state::toast(ToastKind::Error, error),
                }
            });
        }
        Err(error) => state::toast(ToastKind::Error, error),
    }
}

fn merge_files() {
    files::choose_files("打开文件", "PDF", &["pdf"], true, |paths| {
        if paths.len() < 2 {
            state::toast(ToastKind::Info, tr("请选择至少两个 PDF 文件"));
            return;
        }
        let mut documents = Vec::new();
        for path in paths {
            match files::read_bytes(&path, MAX_PDF_BYTES) {
                Ok(bytes) => documents.push(bytes),
                Err(error) => {
                    state::toast(ToastKind::Error, error);
                    return;
                }
            }
        }
        match crate::logic::pdf_edit::merge_documents(&documents) {
            Ok(merged) => {
                files::save_file("merged.pdf", "PDF", &["pdf"], move |path| {
                    let path = files::ensure_extension(path, "pdf");
                    match files::write_bytes(&path, &merged) {
                        Ok(()) => state::toast(ToastKind::Success, tr("已保存")),
                        Err(error) => state::toast(ToastKind::Error, error),
                    }
                });
            }
            Err(error) => state::toast(ToastKind::Error, error),
        }
    });
}

fn export_page_image(id: u64) {
    let ws = state();
    let Some(tab) = ws.tabs.iter().find(|tab| tab.id == id).cloned() else {
        return;
    };
    let Some(bytes) = bytes_of(id) else {
        return;
    };
    let page = u32::try_from(tab.current_page + 1).unwrap_or(1);
    let scale = f32::from(tab.zoom) / 100.0;
    let name = format!("{}-p{page}.png", tab.title.trim_end_matches(".pdf"));
    match crate::logic::pdf_render::render_pages(
        bytes.as_slice(),
        &[page],
        scale,
        crate::logic::pdf_render::ImageFormat::Png,
    ) {
        Ok(pages) => {
            if let Some(rendered) = pages.into_iter().next() {
                files::save_file(&name, "PNG", &["png"], move |path| {
                    let path = files::ensure_extension(path, "png");
                    match files::write_bytes(&path, &rendered.bytes) {
                        Ok(()) => state::toast(ToastKind::Success, tr("已保存")),
                        Err(error) => state::toast(ToastKind::Error, error),
                    }
                });
            }
        }
        Err(error) => state::toast(ToastKind::Error, error),
    }
}

fn copy_text(id: u64) {
    let Some(bytes) = bytes_of(id) else {
        return;
    };
    match crate::logic::pdf::load_pdf(bytes.as_slice()) {
        Ok(doc) => {
            let text = crate::logic::pdf::export_text(&doc);
            drop(nsh_core::element::set_clipboard_text(text));
            state::toast(ToastKind::Success, tr("已复制"));
        }
        Err(error) => state::toast(ToastKind::Error, error),
    }
}

fn export_text(id: u64) {
    let Some(bytes) = bytes_of(id) else {
        return;
    };
    match crate::logic::pdf::load_pdf(bytes.as_slice()) {
        Ok(doc) => {
            let text = crate::logic::pdf::export_text(&doc);
            let title = state()
                .tabs
                .iter()
                .find(|tab| tab.id == id)
                .map_or_else(|| "document".to_owned(), |tab| tab.title.clone());
            let name = format!("{}.txt", title.trim_end_matches(".pdf"));
            files::save_file(
                &name,
                "文本",
                &["txt"],
                move |path| match files::write_bytes(&path, text.as_bytes()) {
                    Ok(()) => state::toast(ToastKind::Success, tr("已保存")),
                    Err(error) => state::toast(ToastKind::Error, error),
                },
            );
        }
        Err(error) => state::toast(ToastKind::Error, error),
    }
}

/* ------------------------------- 渲染 ------------------------------- */

pub fn render(entry: &'static catalog::Entry) -> AnyElement {
    let t = theme::theme();
    let ws = state();
    let active_tab = ws
        .active
        .and_then(|id| ws.tabs.iter().find(|tab| tab.id == id).cloned());

    let card = crate::ui::kit::card()
        .flex_1()
        .min_h(px(0.))
        .on_file_drop(move |event: &FileDropEvent| {
            if let Some(path) = files::dropped_paths(event).into_iter().next() {
                if files::tool_accepts_file("pdf_editor", &path) {
                    open_path(path);
                } else {
                    files::open_path(path);
                }
            }
        })
        .child(tool_ui::header(entry, &t, None));

    let Some(tab) = active_tab else {
        let empty = card
            .child(
                view()
                    .flex_1()
                    .min_h(px(0.))
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .p(px(tokens::SPACE_XXL))
                    .child(
                        view()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(tokens::SPACE_MD))
                            .child(crate::icons::icon(
                                "file-text",
                                tokens::ICON_HERO,
                                t.muted_foreground,
                            ))
                            .child(
                                text(tr("打开 PDF 文件"))
                                    .text_size(px(tokens::FONT_BODY))
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(t.foreground),
                            )
                            .child(
                                text(tr(
                                    "支持多文档标签、页面渲染、表单与标注；也可将文件拖入窗口",
                                ))
                                .text_size(px(tokens::FONT_SMALL))
                                .text_color(t.muted_foreground),
                            )
                            .child(
                                view()
                                    .flex()
                                    .items_center()
                                    .gap(px(tokens::SPACE_MD))
                                    .child(
                                        tool_ui::primary_action(
                                            tr("打开文件"),
                                            Some("folder-open"),
                                            &t,
                                        )
                                        .on_press(open_picker),
                                    )
                                    .child(
                                        tool_ui::action_button(tr("合并 PDF"), Some("package"), &t)
                                            .on_press(merge_files),
                                    ),
                            ),
                    ),
            )
            .child(tool_ui::status_bar(
                tr("未打开文档").to_owned(),
                "NSH 0.10 · hayro".to_owned(),
                &t,
            ));
        return empty.into_element();
    };
    let id = tab.id;

    let tabs: Vec<tool_ui::TabItem> = ws
        .tabs
        .iter()
        .map(|tab| tool_ui::TabItem {
            id: tab.id,
            title: format!("{}{}", tab.title, if tab.modified { " •" } else { "" }),
            dirty: false,
        })
        .collect();
    let select = Rc::new(|id: u64| {
        update(|ws| ws.active = Some(id));
    });
    let close = Rc::new(close_tab);
    let tab_strip = tool_ui::tab_strip(&tabs, id, select, Some(close), &t);

    let zoom_label = format!("{}%", tab.zoom);
    let page_label = format!("{} / {}", tab.current_page + 1, tab.page_count.max(1));
    let toolbar = tool_ui::toolbar()
        .child(tool_ui::action_button(tr("打开"), Some("folder-open"), &t).on_press(open_picker))
        .child(tool_ui::action_button(tr("保存"), Some("save"), &t).on_press(move || save_tab(id)))
        .child(tool_ui::action_button(tr("另存为"), None, &t).on_press(move || save_tab_as(id)))
        .child(view().w(px(tokens::SPACE_SM)))
        .child(tool_ui::action_button(tr("缩小"), None, &t).on_press(move || adjust_zoom(id, -1)))
        .child(
            text(zoom_label.clone())
                .w(px(44.))
                .text_size(px(tokens::FONT_SMALL))
                .font_family(tokens::FONT_MONO_FAMILY)
                .text_color(t.foreground),
        )
        .child(tool_ui::action_button(tr("放大"), None, &t).on_press(move || adjust_zoom(id, 1)))
        .child(tool_ui::action_button(tr("适合宽度"), None, &t).on_press(move || fit_width(id)))
        .child(view().w(px(tokens::SPACE_SM)))
        .child(
            tool_ui::action_button(tr("上一页"), Some("chevron-up"), &t).on_press(move || {
                let page = state()
                    .tabs
                    .iter()
                    .find(|tab| tab.id == id)
                    .map_or(0, |tab| tab.current_page.saturating_sub(1));
                set_page(id, page);
            }),
        )
        .child(
            text(page_label)
                .text_size(px(tokens::FONT_SMALL))
                .font_family(tokens::FONT_MONO_FAMILY)
                .text_color(t.foreground),
        )
        .child(
            tool_ui::action_button(tr("下一页"), Some("chevron-down"), &t).on_press(move || {
                let (page, count) = state()
                    .tabs
                    .iter()
                    .find(|tab| tab.id == id)
                    .map_or((0, 1), |tab| (tab.current_page + 1, tab.page_count));
                set_page(id, page.min(count.saturating_sub(1)));
            }),
        )
        .child(view().flex_1())
        .child(crate::ui::kit::segmented(
            &[("viewer", tr("页面")), ("text", tr("文本"))],
            match tab.view_mode {
                PdfViewMode::Viewer => "viewer",
                PdfViewMode::Text => "text",
            },
            move |value| {
                let mode = if value == "text" {
                    PdfViewMode::Text
                } else {
                    PdfViewMode::Viewer
                };
                update(|ws| {
                    if let Some(tab) = ws.tabs.iter_mut().find(|tab| tab.id == id) {
                        tab.view_mode = mode;
                    }
                });
            },
        ));

    let viewer = pdf_viewer(&tab, id, &t);
    let side = pdf_side_panel(&tab, &t);
    let body = view()
        .flex_1()
        .min_h(px(0.))
        .w_full()
        .flex()
        .child(viewer)
        .child(
            view()
                .w(px(SIDE_WIDTH))
                .h_full()
                .flex_shrink_0()
                .border_l_1()
                .border_l_color(t.border)
                .bg(t.card)
                .child(scroll().flex_1().min_h(px(0.)).child(side)),
        );

    let left = format!(
        "{} · {} {} · {} · {}{}",
        tab.title,
        tab.page_count,
        tr("页"),
        crate::tools::format_bytes(tab.bytes_len as u64),
        zoom_label,
        if tab.modified {
            format!(" · {}", tr("未保存"))
        } else {
            String::new()
        }
    );
    let right = format!(
        "{}{} · {}{}",
        tab.fields.len(),
        tr("表单域"),
        tab.overlays.len(),
        tr("标注")
    );

    card.child(tab_strip)
        .child(toolbar)
        .child(body)
        .child(tool_ui::status_bar(left, right, &t))
        .into_element()
}

/// 保存当前活动文档（Ctrl+S）。
pub fn save_active() {
    if let Some(id) = state().active {
        save_tab(id);
    }
}

fn open_picker() {
    files::choose_files("打开文件", "PDF", &["pdf"], true, |paths| {
        for path in paths {
            open_path(path);
        }
    });
}

fn pdf_viewer(tab: &PdfTab, id: u64, t: &Theme) -> AnyElement {
    if tab.view_mode == PdfViewMode::Text {
        let text = bytes_of(id)
            .and_then(|bytes| crate::logic::pdf::load_pdf(bytes.as_slice()).ok())
            .map(|doc| crate::logic::pdf::export_text(&doc))
            .unwrap_or_else(|| tr("无法读取文本").to_owned());
        return view()
            .flex_1()
            .min_h(px(0.))
            .h_full()
            .w_full()
            .p(px(tokens::SPACE_LG))
            .child(
                crate::ui::kit::output_area()
                    .w_full()
                    .h_full()
                    .flex_1()
                    .value(text),
            )
            .into_element();
    }

    let page_width_pt = tab
        .page_sizes
        .get(tab.current_page)
        .map_or(595.0, |(width, _)| *width);
    let page_height_pt = tab
        .page_sizes
        .get(tab.current_page)
        .map_or(842.0, |(_, height)| *height);
    let scale = f32::from(tab.zoom) / 100.0;
    let display_w = (page_width_pt * scale).max(64.0);
    let display_h = (page_height_pt * scale).max(64.0);
    let max_w = (state::content_width() - SIDE_WIDTH - 64.0).max(200.0);
    let fitted_w = display_w.min(max_w);
    let fitted_h = display_h * (fitted_w / display_w);

    let current_key: RenderKey = (id, u32::try_from(tab.current_page).unwrap_or(0), tab.zoom);
    let content: AnyElement = if let (Some(key), Some((width, height))) = (
        tab.rendered_key.filter(|key| *key == current_key),
        tab.render_size,
    ) {
        let pixels = RENDERED.with(|cache| {
            cache
                .borrow()
                .get(&key)
                .map(|(_, _, pixels)| Arc::clone(pixels))
        });
        match pixels {
            Some(pixels) => {
                nsh_core::element::image(nsh_core::element::ImageSrc::rgba(width, height, pixels))
                    .w(px(fitted_w))
                    .h(px(fitted_h))
                    .shadow_md()
                    .rounded(px(2.))
                    .into_element()
            }
            None => placeholder_box(fitted_w, fitted_h, tr("渲染中…"), t, false),
        }
    } else if let Some(error) = &tab.render_error {
        placeholder_box(
            fitted_w,
            fitted_h,
            &format!("{}: {error}", tr("错误")),
            t,
            true,
        )
    } else {
        placeholder_box(fitted_w, fitted_h, tr("渲染中…"), t, false)
    };

    view()
        .flex_1()
        .min_h(px(0.))
        .h_full()
        .w_full()
        .bg(t.muted)
        .child(
            scroll().flex_1().min_h(px(0.)).w_full().h_full().child(
                view()
                    .w_full()
                    .min_h(percentage(1.0))
                    .flex()
                    .items_start()
                    .justify_center()
                    .p(px(tokens::SPACE_XL))
                    .child(content),
            ),
        )
        .into_element()
}

fn placeholder_box(width: f32, height: f32, message: &str, t: &Theme, error: bool) -> AnyElement {
    view()
        .w(px(width))
        .h(px(height))
        .flex()
        .items_center()
        .justify_center()
        .p(px(tokens::SPACE_LG))
        .bg(t.card)
        .child(
            text(message.to_owned())
                .text_size(px(tokens::FONT_SMALL))
                .text_color(if error {
                    t.destructive
                } else {
                    t.muted_foreground
                }),
        )
        .into_element()
}

fn pdf_side_panel(tab: &PdfTab, t: &Theme) -> AnyElement {
    let id = tab.id;
    let mut panel = view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_MD))
        .p(px(tokens::SPACE_LG));

    panel = panel.child(
        view()
            .flex()
            .flex_col()
            .gap(px(tokens::SPACE_XS))
            .p(px(tokens::SPACE_MD))
            .rounded(px(tokens::RADIUS_MD))
            .border_1()
            .border_color(t.border)
            .bg(t.muted)
            .child(
                text(tab.title.clone())
                    .text_size(px(tokens::FONT_SMALL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.foreground)
                    .truncate(),
            )
            .child(
                text(format!(
                    "{} {} · {} · {}",
                    tab.page_count,
                    tr("页"),
                    crate::tools::format_bytes(tab.bytes_len as u64),
                    tab.info.title.as_deref().unwrap_or("-")
                ))
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(t.muted_foreground),
            )
            .children(tab.info.author.clone().map(|author| {
                text(format!("{}: {author}", tr("作者")))
                    .text_size(px(tokens::FONT_CAPTION))
                    .text_color(t.muted_foreground)
            })),
    );

    panel = panel.child(
        view()
            .flex()
            .flex_col()
            .gap(px(tokens::SPACE_SM))
            .p(px(tokens::SPACE_MD))
            .rounded(px(tokens::RADIUS_MD))
            .border_1()
            .border_color(t.border)
            .child(
                text(tr("页面操作"))
                    .text_size(px(tokens::FONT_CAPTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.muted_foreground),
            )
            .child(
                view()
                    .flex()
                    .items_center()
                    .gap(px(tokens::SPACE_SM))
                    .child(
                        crate::ui::kit::small_text_field()
                            .flex_1()
                            .value(move || state().extract_range)
                            .on_change(|value: &str| {
                                update(|ws| ws.extract_range = value.to_owned());
                            })
                            .placeholder(tr("页码范围，如 1-3,5")),
                    )
                    .child(
                        tool_ui::action_button(tr("提取"), None, t)
                            .on_press(move || extract_pages_range(id)),
                    ),
            )
            .child(
                view()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap(px(tokens::SPACE_SM))
                    .child(tool_ui::action_button(tr("合并 PDF"), None, t).on_press(merge_files))
                    .child(
                        tool_ui::action_button(tr("导出当前页 PNG"), None, t)
                            .on_press(move || export_page_image(id)),
                    )
                    .child(
                        tool_ui::action_button(tr("复制全文"), None, t)
                            .on_press(move || copy_text(id)),
                    )
                    .child(
                        tool_ui::action_button(tr("导出文本"), None, t)
                            .on_press(move || export_text(id)),
                    ),
            ),
    );

    if !tab.fields.is_empty() {
        let mut form = view()
            .flex()
            .flex_col()
            .gap(px(tokens::SPACE_SM))
            .p(px(tokens::SPACE_MD))
            .rounded(px(tokens::RADIUS_MD))
            .border_1()
            .border_color(t.border)
            .child(
                text(format!("{} ({})", tr("表单"), tab.fields.len()))
                    .text_size(px(tokens::FONT_CAPTION))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.muted_foreground),
            );
        for field in &tab.fields {
            form = form.child(form_field_row(tab, field, t));
        }
        panel = panel.child(form);
    }

    let mut annotations = view()
        .flex()
        .flex_col()
        .gap(px(tokens::SPACE_SM))
        .p(px(tokens::SPACE_MD))
        .rounded(px(tokens::RADIUS_MD))
        .border_1()
        .border_color(t.border)
        .child(
            text(format!("{} ({})", tr("标注"), tab.overlays.len()))
                .text_size(px(tokens::FONT_CAPTION))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.muted_foreground),
        )
        .child(dynamic(|| {
            let ws = state();
            let current = match ws.overlay_kind {
                OverlayKindLite::Text => "text",
                OverlayKindLite::Note => "note",
                OverlayKindLite::Highlight => "highlight",
                OverlayKindLite::Strike => "strike",
            };
            crate::ui::kit::segmented(
                &[
                    ("text", tr("文本")),
                    ("note", tr("便签")),
                    ("highlight", tr("高亮")),
                    ("strike", tr("删除线")),
                ],
                current,
                move |value| {
                    let kind = match value {
                        "note" => OverlayKindLite::Note,
                        "highlight" => OverlayKindLite::Highlight,
                        "strike" => OverlayKindLite::Strike,
                        _ => OverlayKindLite::Text,
                    };
                    update(|ws| ws.overlay_kind = kind);
                },
            )
            .into_element()
        }))
        .child(
            crate::ui::kit::small_text_field()
                .w_full()
                .value(move || state().overlay_text)
                .on_change(|value: &str| update(|ws| ws.overlay_text = value.to_owned()))
                .placeholder(tr("标注文本")),
        )
        .child(
            view()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(tokens::SPACE_SM))
                .child(
                    crate::ui::kit::small_text_field()
                        .w(px(54.))
                        .value(move || state().overlay_x)
                        .on_change(|value: &str| update(|ws| ws.overlay_x = value.to_owned()))
                        .placeholder("x"),
                )
                .child(
                    crate::ui::kit::small_text_field()
                        .w(px(54.))
                        .value(move || state().overlay_y)
                        .on_change(|value: &str| update(|ws| ws.overlay_y = value.to_owned()))
                        .placeholder("y"),
                )
                .child(
                    crate::ui::kit::small_text_field()
                        .w(px(54.))
                        .value(move || state().overlay_width)
                        .on_change(|value: &str| {
                            update(|ws| ws.overlay_width = value.to_owned());
                        })
                        .placeholder("w"),
                )
                .child(
                    crate::ui::kit::small_text_field()
                        .w(px(54.))
                        .value(move || state().overlay_height)
                        .on_change(|value: &str| {
                            update(|ws| ws.overlay_height = value.to_owned());
                        })
                        .placeholder("h"),
                )
                .child(tool_ui::action_button(tr("添加"), Some("plus"), t).on_press(add_overlay)),
        );
    for item in &tab.overlays {
        let overlay_id = item.id.clone();
        let kind_label = match item.kind {
            OverlayKind::Text => tr("文本"),
            OverlayKind::Note => tr("便签"),
            OverlayKind::Highlight => tr("高亮"),
            OverlayKind::Strike => tr("删除线"),
        };
        annotations = annotations.child(
            view()
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_SM))
                .child(
                    text(format!("p{} · {kind_label} · {}", item.page, item.text))
                        .flex_1()
                        .min_w(px(0.))
                        .text_size(px(tokens::FONT_CAPTION))
                        .text_color(t.foreground)
                        .truncate(),
                )
                .child(
                    tool_ui::action_button(tr("删除"), None, t)
                        .on_press(move || remove_overlay(&overlay_id)),
                ),
        );
    }
    panel = panel.child(annotations);
    panel.into_element()
}

fn form_field_row(tab: &PdfTab, field: &FormField, t: &Theme) -> AnyElement {
    let name = field.name.clone();
    let value = tab.values.get(&name).cloned().unwrap_or_default();
    let control: AnyElement = match field.kind {
        FieldKind::Text => {
            if field.read_only {
                label_value(&value, t)
            } else {
                let name_value = name.clone();
                let name_change = name.clone();
                crate::ui::kit::small_text_field()
                    .w_full()
                    .value(move || form_value(&name_value))
                    .on_change(move |next: &str| set_form_value(&name_change, next.to_owned()))
                    .into_element()
            }
        }
        FieldKind::Checkbox => {
            let checked = value == "true";
            if field.read_only {
                label_value(if checked { "✓" } else { "—" }, t)
            } else {
                let name = name.clone();
                crate::ui::kit::switch(checked, field.label.clone(), move |enabled| {
                    set_form_value(&name, if enabled { "true" } else { "false" }.to_owned());
                })
                .into_element()
            }
        }
        FieldKind::Radio | FieldKind::Dropdown | FieldKind::OptionList => {
            if field.read_only {
                label_value(&value, t)
            } else {
                let mut row = view().flex().flex_wrap().gap(px(tokens::SPACE_XS));
                for option in field.options.clone() {
                    let selected = value == option;
                    let name = name.clone();
                    let option_value = option.clone();
                    let bg = if selected {
                        t.secondary
                    } else {
                        crate::ui::kit::transparent()
                    };
                    let fg = if selected { t.foreground } else { t.ink_2 };
                    row = row.child(
                        nsh_base::button()
                            .h(px(24.))
                            .px(px(7.))
                            .flex()
                            .items_center()
                            .rounded(px(tokens::RADIUS_SM))
                            .border_1()
                            .border_color(if selected {
                                t.card_hover_border()
                            } else {
                                t.border
                            })
                            .bg(bg)
                            .text_size(px(tokens::FONT_CAPTION))
                            .text_color(fg)
                            .on_press(move || {
                                set_form_value(&name, option_value.clone());
                            })
                            .child(text(option)),
                    );
                }
                row.into_element()
            }
        }
        FieldKind::Button | FieldKind::Signature => {
            label_value(&format!("[{}]", kind_label(field.kind)), t)
        }
    };
    view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(3.))
        .child(
            text(field.label.clone())
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(t.muted_foreground),
        )
        .child(control)
        .into_element()
}

fn form_value(name: &str) -> String {
    let ws = state();
    ws.active
        .and_then(|id| ws.tabs.iter().find(|tab| tab.id == id))
        .and_then(|tab| tab.values.get(name).cloned())
        .unwrap_or_default()
}

fn label_value(value: &str, t: &Theme) -> AnyElement {
    text(value.to_owned())
        .text_size(px(tokens::FONT_SMALL))
        .text_color(t.foreground)
        .into_element()
}

const fn kind_label(kind: FieldKind) -> &'static str {
    match kind {
        FieldKind::Text => "Text",
        FieldKind::Checkbox => "Checkbox",
        FieldKind::Radio => "Radio",
        FieldKind::Dropdown => "Dropdown",
        FieldKind::OptionList => "List",
        FieldKind::Button => "Button",
        FieldKind::Signature => "Signature",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zoom_is_clamped() {
        assert_eq!(clamp_zoom(10), 50);
        assert_eq!(clamp_zoom(500), 300);
        assert_eq!(clamp_zoom(150), 150);
    }

    #[test]
    fn fit_width_scales_with_page_width() {
        assert_eq!(fit_width_zoom(595.0, 595.0), 100);
        assert_eq!(fit_width_zoom(595.0, 297.5), 50);
        assert_eq!(fit_width_zoom(0.0, 500.0), 100);
    }

    #[test]
    fn renders_sample_pdf_to_pixels() {
        let path =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/fixtures/sample.pdf");
        let bytes = std::fs::read(path).expect("sample pdf");
        let png = crate::logic::pdf_render::render_page_png(&bytes, 0, 1.0).expect("render");
        let image = image::load_from_memory(&png).expect("decode png");
        assert!(image.width() > 0 && image.height() > 0);
    }

    #[test]
    fn overlay_kind_maps_to_logic_kind() {
        assert_eq!(OverlayKindLite::Highlight.to_kind(), OverlayKind::Highlight);
    }
}
