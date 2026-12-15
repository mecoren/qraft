//! PDF 阅读/编辑（GPUI，CAP-02）：元数据 + 页数 + 逐页文本 + 当前页位图 +
//! 缩放（50%–300%，工具条与 Ctrl/Cmd+滚轮）+ 叠加标注（文本/便签/高亮/删除线）
//! + 按范围提取页/合并多文件。
//!
//! 标注坐标用页内归一化比例，点击预览图放置；写回走 `logic::pdf_overlay`
//! 的增量内容流。解析/重组/保存均在后台线程执行。

use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui::component::ActiveTheme;
use gpui::component::checkbox::Checkbox;
use gpui::component::input::{EditorState, Input, InputEvent, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::tab::{Tab, TabBar};
use gpui::component::{Icon, IndexPath, Sizable as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Bounds, Context, Hsla, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Pixels, RenderImage, StatefulInteractiveElement, Styled,
    StyledImage, Subscription, Task, TestSupportExt as _, Window, canvas, div, px, rgb,
    uniform_list,
};

use crate::i18n::{self, Lang};
use crate::logic::pdf::{self, PdfDoc};
use crate::logic::pdf_edit;
use crate::logic::pdf_form::{self, FieldKind, FormField};
use crate::logic::pdf_overlay::{self, OverlayItem, OverlayKind};
use crate::logic::pdf_render::{self, ImageFormat};
use crate::logic::units::human_bytes;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 缩放范围与步长：与 Tauri `PdfEditor.tsx` 的按钮 / Ctrl+滚轮共用同一契约。
const ZOOM_MIN: f32 = 0.5;
const ZOOM_MAX: f32 = 3.0;
const ZOOM_STEP: f32 = 0.25;

/// 步进缩放：±一个步长并夹在 [`ZOOM_MIN`, `ZOOM_MAX`]，两位小数取整防浮点漂移。
fn zoom_by_step(zoom: f32, direction: i8) -> f32 {
    let next = f32::mul_add(f32::from(direction), ZOOM_STEP, zoom);
    let clamped = next.clamp(ZOOM_MIN, ZOOM_MAX);
    (clamped * 100.0).round() / 100.0
}

/// 滚轮方向 → 缩放步进方向（向上放大，向下缩小）。
fn scroll_zoom_direction(delta: &gpui::ScrollDelta) -> i8 {
    let y = match delta {
        gpui::ScrollDelta::Pixels(point) => point.y.as_f32(),
        gpui::ScrollDelta::Lines(point) | gpui::ScrollDelta::Pages(point) => point.y,
    };
    if y < 0.0 { 1 } else { -1 }
}


/// 标注模式：选择或四类叠加对象。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OverlayMode {
    /// 选择/浏览（点击预览不创建标注）。
    Select,
    /// 文本。
    Text,
    /// 便签。
    Note,
    /// 高亮。
    Highlight,
    /// 删除线。
    Strike,
}

impl OverlayMode {
    /// 工具栏展示顺序（与 Tauri 一致）。
    const ALL: [Self; 5] = [
        Self::Select,
        Self::Text,
        Self::Note,
        Self::Highlight,
        Self::Strike,
    ];

    const fn index(self) -> usize {
        match self {
            Self::Select => 0,
            Self::Text => 1,
            Self::Note => 2,
            Self::Highlight => 3,
            Self::Strike => 4,
        }
    }

    const fn kind(self) -> Option<OverlayKind> {
        match self {
            Self::Select => None,
            Self::Text => Some(OverlayKind::Text),
            Self::Note => Some(OverlayKind::Note),
            Self::Highlight => Some(OverlayKind::Highlight),
            Self::Strike => Some(OverlayKind::Strike),
        }
    }

    const fn label_key(self) -> &'static str {
        match self {
            Self::Select => "tools.pdf_editor.mode_select",
            Self::Text => "tools.pdf_editor.mode_text",
            Self::Note => "tools.pdf_editor.mode_note",
            Self::Highlight => "tools.pdf_editor.mode_highlight",
            Self::Strike => "tools.pdf_editor.mode_strike",
        }
    }

    const fn icon(self) -> &'static str {
        match self {
            Self::Select => "scan-text",
            Self::Text => "type",
            Self::Note => "sticky-note",
            Self::Highlight => "highlighter",
            Self::Strike => "strikethrough",
        }
    }

    const fn from_kind(kind: OverlayKind) -> Self {
        match kind {
            OverlayKind::Text => Self::Text,
            OverlayKind::Note => Self::Note,
            OverlayKind::Highlight => Self::Highlight,
            OverlayKind::Strike => Self::Strike,
        }
    }
}

/// 打开后的 PDF 与其来源信息。
struct LoadedPdf {
    path: PathBuf,
    bytes_len: usize,
    doc: PdfDoc,
    /// `AcroForm` 域（无表单为空）。
    fields: Vec<FormField>,
}

/// 左栏底部面板：标注 / 表单。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SideTab {
    /// 标注对象。
    Overlays,
    /// 表单字段。
    Form,
}

/// PDF 阅读器视图。
pub struct PdfEditorView {
    lang: Lang,
    doc: Option<LoadedPdf>,
    page_index: usize,
    page_text: gpui::Entity<EditorState>,
    /// 提取页/导出图片的页码范围（`1-3,5,8-`，空表示全部）。
    page_range: gpui::Entity<InputState>,
    /// 页面导出格式（PNG/JPEG）。
    page_image_format: gpui::Entity<SelectState<SearchableVec<String>>>,
    /// 页面导出倍率（1×/2×/3×）。
    page_image_scale: gpui::Entity<SelectState<SearchableVec<String>>>,
    /// 当前页位图（纯 Rust hayro 栅格化）；渲染失败时为 None，仅保留文本。
    page_image: Option<Arc<RenderImage>>,
    /// 预览缩放比例（0.5–3.0，25% 步进；标注坐标始终为页内归一化比例）。
    zoom: f32,
    /// 位图渲染序号：缩放/翻页连续触发时只采纳最后一次结果。
    render_seq: u64,
    /// 标注对象（跨页，按创建顺序）。
    overlays: Vec<OverlayItem>,
    /// 标注 id 序号。
    overlay_seq: u64,
    /// 当前标注模式。
    overlay_mode: OverlayMode,
    /// 新建文本/便签标注的文本。
    overlay_text: gpui::Entity<InputState>,
    /// 选中标注的文本编辑框。
    overlay_edit: gpui::Entity<InputState>,
    /// 选中的标注 id。
    selected_overlay: Option<String>,
    /// 预览图区域实际 bounds；点击换算为页内归一化坐标。
    preview_bounds: Rc<Cell<Option<Bounds<Pixels>>>>,
    error: Option<String>,
    status: Option<String>,
    load_task: Option<Task<()>>,
    export_task: Option<Task<()>>,
    render_task: Option<Task<()>>,
    save_task: Option<Task<()>>,
    /// 左栏底部当前面板。
    side_tab: SideTab,
    /// 表单域描述。
    form_fields: Vec<FormField>,
    /// 表单初始值（dirty 判定）。
    form_initial: BTreeMap<String, String>,
    /// 文本域输入框。
    form_inputs: HashMap<String, gpui::Entity<InputState>>,
    /// 单选 / 下拉 / 选项列表。
    form_selects: HashMap<String, gpui::Entity<SelectState<SearchableVec<String>>>>,
    /// 复选框状态。
    form_checks: HashMap<String, bool>,
    test_clicks: u32,
    _subs: Vec<Subscription>,
}

#[allow(clippy::needless_pass_by_ref_mut)]
impl PdfEditorView {
    /// 创建视图。
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let page_text = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(false)
                .language("text")
        });
        let page_range = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.pdf_editor.pages_extract_hint"))
        });
        let page_image_format = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec!["PNG".to_string(), "JPEG".to_string()]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let page_image_scale = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(vec![
                    "1×".to_string(),
                    "2×".to_string(),
                    "3×".to_string(),
                ]),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let overlay_text = cx.new(|cx| {
            InputState::new(window, cx).placeholder(i18n::t(lang, "tools.pdf_editor.text_placeholder"))
        });
        let overlay_edit = cx.new(|cx| InputState::new(window, cx));
        let edit_sub = cx.subscribe_in(
            &overlay_edit,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                let value = view.overlay_edit.read(cx).value().to_string();
                if let Some(id) = view.selected_overlay.clone()
                    && let Some(item) = view.overlays.iter_mut().find(|item| item.id == id)
                    && matches!(item.kind, OverlayKind::Text | OverlayKind::Note)
                    && item.text != value
                {
                    item.text = value;
                    cx.notify();
                }
                let _ = window;
            },
        );
        let mut view = Self {
            lang,
            doc: None,
            page_index: 0,
            page_text,
            page_range,
            page_image_format,
            page_image_scale,
            overlay_text,
            overlay_edit,
            overlays: Vec::new(),
            overlay_seq: 0,
            overlay_mode: OverlayMode::Select,
            selected_overlay: None,
            preview_bounds: Rc::new(Cell::new(None)),
            error: None,
            status: None,
            load_task: None,
            export_task: None,
            page_image: None,
            zoom: 1.0,
            render_seq: 0,
            render_task: None,
            save_task: None,
            side_tab: SideTab::Overlays,
            form_fields: Vec::new(),
            form_initial: BTreeMap::new(),
            form_inputs: HashMap::new(),
            form_selects: HashMap::new(),
            form_checks: HashMap::new(),
            test_clicks: 0,
            _subs: vec![edit_sub],
        };
        if let Ok(path) = std::env::var("QRAFT_GPUI_PDF_SAMPLE") {
            view.load_path(Path::new(&path), window, cx);
        }
        view
    }

    /// 测试：同步载入示例 PDF（跳过文件对话框与后台任务）。
    #[cfg(test)]
    pub(crate) fn test_load_path(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let bytes = std::fs::read(path).expect("read sample pdf");
        let doc = pdf::load_pdf(&bytes).expect("parse sample pdf");
        let fields = pdf_form::extract_fields(&bytes).unwrap_or_default();
        self.apply_doc(
            LoadedPdf {
                path: path.to_path_buf(),
                bytes_len: bytes.len(),
                doc,
                fields,
            },
            window,
            cx,
        );
    }

    /// 测试：切到文本模式并写入待放置文本。
    #[cfg(test)]
    pub(crate) fn test_arm_text(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.overlay_mode = OverlayMode::Text;
        self.overlay_text
            .update(cx, |state, cx| state.set_value(text, window, cx));
    }

    /// 测试：标注数量。
    #[cfg(test)]
    pub(crate) const fn test_overlay_count(&self) -> usize {
        self.overlays.len()
    }

    /// 测试：首条标注（页号, x, y, 文本）。
    #[cfg(test)]
    pub(crate) fn test_first_overlay(&self) -> Option<(u32, f32, f32, String)> {
        self.overlays
            .first()
            .map(|item| (item.page, item.x, item.y, item.text.clone()))
    }

    /// 测试：预览缩放比例。
    #[cfg(test)]
    pub(crate) const fn test_zoom(&self) -> f32 {
        self.zoom
    }

    /// 测试：按步进调整缩放（绕开按钮点击）。
    #[cfg(test)]
    pub(crate) fn test_adjust_zoom(
        &mut self,
        direction: i8,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.adjust_zoom(direction, window, cx);
    }

    /// 测试：预览 bounds（x, y, w, h），用于断言 canvas 已捕获布局。
    #[cfg(test)]
    pub(crate) fn test_preview_bounds(&self) -> Option<(f32, f32, f32, f32)> {
        self.preview_bounds.get().map(|bounds| {
            (
                bounds.origin.x.as_f32(),
                bounds.origin.y.as_f32(),
                bounds.size.width.as_f32(),
                bounds.size.height.as_f32(),
            )
        })
    }

    /// 测试：模式/待放置文本/状态，用于定位点击未生效的原因。
    #[cfg(test)]
    pub(crate) fn test_ready(&self, cx: &gpui::App) -> (bool, String, Option<String>) {
        (
            matches!(self.overlay_mode, OverlayMode::Text),
            self.overlay_text.read(cx).value().to_string(),
            self.status.clone(),
        )
    }

    /// 测试：预览点击次数。
    #[cfg(test)]
    pub(crate) const fn test_clicks(&self) -> u32 {
        self.test_clicks
    }

    /// 测试：表单域数量。
    #[cfg(test)]
    pub(crate) const fn test_form_count(&self) -> usize {
        self.form_fields.len()
    }

    /// 测试：切到表单页签。
    #[cfg(test)]
    pub(crate) const fn test_show_form(&mut self) {
        self.side_tab = SideTab::Form;
    }

    /// 测试：改写文本域。
    #[cfg(test)]
    pub(crate) fn test_set_form_text(
        &mut self,
        name: &str,
        value: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if let Some(input) = self.form_inputs.get(name).cloned() {
            input.update(cx, |state, cx| state.set_value(value, window, cx));
        }
    }

    /// 测试：改写复选框。
    #[cfg(test)]
    pub(crate) fn test_set_form_check(&mut self, name: &str, checked: bool) {
        self.form_checks.insert(name.to_string(), checked);
    }

    /// 测试：同步保存（绕过后台任务，验证写盘 + 状态重置）。
    #[cfg(test)]
    pub(crate) fn test_save_sync(
        &mut self,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let path = self.doc.as_ref().expect("doc").path.clone();
        let bytes = std::fs::read(&path).expect("read pdf");
        let values = self.changed_form_values(cx);
        let bytes = if values.is_empty() {
            bytes
        } else {
            pdf_form::apply_values(&bytes, &values)
                .expect("apply forms")
                .bytes
        };
        let outcome = pdf_overlay::apply_overlays(&bytes, &self.overlays).expect("apply overlays");
        std::fs::write(&path, &outcome.bytes).expect("write pdf");
        let doc = pdf::load_pdf(&outcome.bytes).expect("reload pdf");
        let fields = pdf_form::extract_fields(&outcome.bytes).unwrap_or_default();
        self.form_fields = fields.clone();
        self.rebuild_form_widgets(window, cx);
        self.doc = Some(LoadedPdf {
            path,
            bytes_len: outcome.bytes.len(),
            doc,
            fields,
        });
        self.overlays.clear();
        self.selected_overlay = None;
        self.status = Some(i18n::t(self.lang, "tools.pdf_editor.saved").to_string());
        let page = self
            .page_index
            .min(self.doc.as_ref().map_or(0, |doc| doc.doc.page_count.saturating_sub(1)));
        self.show_page(page, window, cx);
        cx.notify();
    }

    fn pick_file(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let picked = rfd::FileDialog::new()
            .add_filter(i18n::t(self.lang, "tools.pdf_editor.open"), &["pdf"])
            .pick_file();
        if let Some(path) = picked {
            self.load_path(&path, window, cx);
        }
    }

    /// 文件关联/命令行入口。
    pub fn open_document_path(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.load_path(path, window, cx);
    }

    fn load_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<ToolView>) {
        self.error = None;
        let path = path.to_path_buf();
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
                    let doc = std::panic::catch_unwind(|| pdf::load_pdf(&bytes))
                        .map_err(|_| "PDF parser panicked".to_string())??;
                    let fields = pdf_form::extract_fields(&bytes).unwrap_or_default();
                    Ok::<_, String>(LoadedPdf {
                        path,
                        bytes_len: bytes.len(),
                        doc,
                        fields,
                    })
                })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                match result {
                    Ok(loaded) => view.apply_doc(loaded, window, cx),
                    Err(error) => {
                        view.error = Some(load_error_text(view.lang, &error));
                        cx.notify();
                    }
                }
            });
        }));
    }

    fn apply_doc(&mut self, loaded: LoadedPdf, window: &mut Window, cx: &mut Context<ToolView>) {
        self.form_fields.clone_from(&loaded.fields);
        self.rebuild_form_widgets(window, cx);
        self.doc = Some(loaded);
        self.page_index = 0;
        self.zoom = 1.0;
        self.page_image = None;
        self.render_seq = self.render_seq.wrapping_add(1);
        self.error = None;
        self.status = None;
        self.show_page(0, window, cx);
        cx.notify();
    }

    /// 按当前表单域重建输入控件与初始值。
    fn rebuild_form_widgets(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.form_inputs.clear();
        self.form_selects.clear();
        self.form_checks.clear();
        self.form_initial = pdf_form::initial_values(&self.form_fields);
        for field in &self.form_fields {
            match field.kind {
                FieldKind::Text => {
                    let input = cx.new(|cx| InputState::new(window, cx));
                    input.update(cx, |state, cx| {
                        state.set_value(field.value.clone(), window, cx);
                    });
                    self.form_inputs.insert(field.name.clone(), input);
                }
                FieldKind::Checkbox => {
                    self.form_checks
                        .insert(field.name.clone(), field.checked == Some(true));
                }
                FieldKind::Radio | FieldKind::Dropdown | FieldKind::OptionList
                    if !field.options.is_empty() =>
                {
                    let selected = field
                        .options
                        .iter()
                        .position(|option| *option == field.value)
                        .map(|row| IndexPath::default().row(row));
                    let options = field.options.clone();
                    let select = cx.new(|cx| {
                        SelectState::new(SearchableVec::new(options), selected, window, cx)
                    });
                    self.form_selects.insert(field.name.clone(), select);
                }
                _ => {}
            }
        }
    }

    /// 当前表单面板值（复选 `true`/`false`，按钮域不参与）。
    fn form_values(&self, cx: &gpui::App) -> BTreeMap<String, String> {
        let mut values = BTreeMap::new();
        for field in &self.form_fields {
            let value = match field.kind {
                FieldKind::Button | FieldKind::Signature => continue,
                FieldKind::Checkbox => {
                    if self.form_checks.get(&field.name).copied().unwrap_or(false) {
                        "true".to_string()
                    } else {
                        "false".to_string()
                    }
                }
                FieldKind::Text => self
                    .form_inputs
                    .get(&field.name)
                    .map_or_else(|| field.value.clone(), |input| input.read(cx).value().to_string()),
                FieldKind::Radio | FieldKind::Dropdown | FieldKind::OptionList => self
                    .form_selects
                    .get(&field.name)
                    .and_then(|select| select.read(cx).selected_index(cx))
                    .and_then(|index| field.options.get(index.row).cloned())
                    .unwrap_or_default(),
            };
            values.insert(field.name.clone(), value);
        }
        values
    }

    /// 表单是否有未保存修改。
    fn form_dirty(&self, cx: &gpui::App) -> bool {
        pdf_form::has_changed(&self.form_fields, &self.form_values(cx))
    }

    /// 只保留相对初始值发生变化的域；未触碰的下拉/单选不写回，避免清空原值。
    fn changed_form_values(&self, cx: &gpui::App) -> BTreeMap<String, String> {
        self.form_values(cx)
            .into_iter()
            .filter(|(key, value)| {
                self.form_initial
                    .get(key)
                    .is_some_and(|initial| initial != value)
            })
            .collect()
    }

    fn show_page(&mut self, index: usize, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        if index >= doc.doc.page_count {
            return;
        }
        self.page_index = index;
        self.page_image = None;
        let text = self.page_text(index);
        self.page_text
            .update(cx, |state, cx| state.set_value(text, window, cx));
        self.render_page(window, cx);
        cx.notify();
    }

    /// 调整缩放并重渲染位图；按钮与 Ctrl/Cmd+滚轮共用。
    fn adjust_zoom(&mut self, direction: i8, window: &mut Window, cx: &mut Context<ToolView>) {
        let next = zoom_by_step(self.zoom, direction);
        if (next - self.zoom).abs() < f32::EPSILON {
            return;
        }
        self.zoom = next;
        self.render_page(window, cx);
        cx.notify();
    }

    /// 后台栅格化当前页；页号或缩放变化后旧任务结果按序号丢弃。
    fn render_page(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            self.page_image = None;
            return;
        };
        let index = self.page_index;
        let path = doc.path.clone();
        // 放大后提高栅格化倍率，但夹在上限，避免 3× 预览生成超大位图。
        let scale = f32::mul_add(self.zoom, 1.5, 0.0).clamp(0.75, 3.0);
        self.render_seq = self.render_seq.wrapping_add(1);
        let seq = self.render_seq;
        self.render_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
                    pdf_render::render_page_png(&bytes, index, scale)
                })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                if view.page_index != index || view.render_seq != seq {
                    return;
                }
                match result {
                    Ok(png) => {
                        view.page_image = render_image(&png);
                        view.status = None;
                    }
                    Err(error) => {
                        view.page_image = None;
                        view.status = Some(error);
                    }
                }
                cx.notify();
            });
        }));
    }

    /// 保存生成的 PDF：弹另存为对话框，后台写盘后回填状态条。
    fn save_generated_pdf(
        &mut self,
        bytes: Vec<u8>,
        default_name: String,
        status: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let picked = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name(default_name)
            .save_file();
        let Some(path) = picked else {
            return;
        };
        self.export_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let write_path = path.clone();
            let result = async_cx
                .background_executor()
                .spawn(async move { std::fs::write(&write_path, bytes) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        view.status = Some(status);
                        view.error = None;
                    }
                    Err(error) => {
                        view.error = Some(i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.pages_op_failed",
                            &[("message", &error.to_string())],
                        ));
                    }
                }
                cx.notify();
            });
        }));
    }


    /// 按页码范围把页面导出为 PNG/JPEG，写入用户选择的目录。
    fn export_pages_as_images(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            self.error = Some(i18n::t(self.lang, "tools.pdf_editor.no_doc").to_string());
            cx.notify();
            return;
        };
        let page_count = doc.doc.page_count;
        let input = self.page_range.read(cx).value().to_string();
        let pages = if input.trim().is_empty() {
            (1..=u32::try_from(page_count).unwrap_or(0)).collect::<Vec<_>>()
        } else {
            let Ok(pages) = pdf_edit::parse_page_range(&input, page_count) else {
                self.error = Some(
                    i18n::t(self.lang, "tools.pdf_editor.pages_range_invalid").to_string(),
                );
                cx.notify();
                return;
            };
            pages
        };
        if pages.is_empty() {
            self.status = Some(i18n::t(self.lang, "tools.pdf_editor.pages_export_none").to_string());
            cx.notify();
            return;
        }
        let format = match self
            .page_image_format
            .read(cx)
            .selected_index(cx)
            .map_or(0, |index| index.row)
        {
            0 => ImageFormat::Png,
            _ => ImageFormat::Jpeg,
        };
        let scale = match self
            .page_image_scale
            .read(cx)
            .selected_index(cx)
            .map_or(0, |index| index.row)
        {
            0 => 1.0,
            1 => 2.0,
            _ => 3.0,
        };
        let stem = doc.path.file_stem().map_or_else(
            || "document".to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let folder = rfd::FileDialog::new().pick_folder();
        let Some(folder) = folder else {
            return;
        };
        let path = doc.path.clone();
        self.error = None;
        self.export_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
                    let rendered = pdf_render::render_pages(&bytes, &pages, scale, format)?;
                    for page in &rendered {
                        let name = pdf_render::export_file_name(&stem, page.page, format);
                        std::fs::write(folder.join(name), &page.bytes)
                            .map_err(|error| error.to_string())?;
                    }
                    Ok::<_, String>(rendered.len())
                })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                match result {
                    Ok(count) => {
                        view.status = Some(i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.pages_export_done",
                            &[("count", &count.to_string())],
                        ));
                        view.error = None;
                    }
                    Err(error) => {
                        view.error = Some(i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.pages_op_failed",
                            &[("message", &error)],
                        ));
                    }
                }
                cx.notify();
            });
        }));
    }

    /// 按页码范围提取页为新 PDF。
    fn extract_range(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            self.status = Some(i18n::t(self.lang, "tools.pdf_editor.pages_empty_doc").to_string());
            cx.notify();
            return;
        };
        let page_count = doc.doc.page_count;
        let input = self.page_range.read(cx).value().to_string();
        let Ok(pages) = pdf_edit::parse_page_range(&input, page_count) else {
            self.error =
                Some(i18n::t(self.lang, "tools.pdf_editor.pages_range_invalid").to_string());
            cx.notify();
            return;
        };
        let source = doc.path.clone();
        let stem = doc.path.file_stem().map_or_else(
            || "document".to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let selected = pages.clone();
        self.export_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let bytes = std::fs::read(&source).map_err(|error| error.to_string())?;
                    pdf_edit::extract_pages(&bytes, &selected)
                })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                match result {
                    Ok(bytes) => {
                        let status = i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.pages_extract_done",
                            &[("pages", &pages.len().to_string())],
                        );
                        view.save_generated_pdf(
                            bytes,
                            format!("{stem}-pages.pdf"),
                            status,
                            window,
                            cx,
                        );
                    }
                    Err(error) => {
                        view.error = Some(i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.pages_op_failed",
                            &[("message", &error)],
                        ));
                        cx.notify();
                    }
                }
            });
        }));
    }

    /// 选择多份 PDF，与当前文档按选择顺序合并。
    fn merge_files(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            self.status = Some(i18n::t(self.lang, "tools.pdf_editor.pages_empty_doc").to_string());
            cx.notify();
            return;
        };
        let current = doc.path.clone();
        let stem = doc.path.file_stem().map_or_else(
            || "document".to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let picked = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .pick_files();
        let Some(paths) = picked else {
            return;
        };
        if paths.is_empty() {
            return;
        }
        let count = paths.len() + 1;
        self.export_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let mut documents = Vec::with_capacity(paths.len() + 1);
                    documents.push(std::fs::read(&current).map_err(|error| error.to_string())?);
                    for path in &paths {
                        documents.push(std::fs::read(path).map_err(|error| error.to_string())?);
                    }
                    pdf_edit::merge_documents(&documents)
                })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                match result {
                    Ok(bytes) => {
                        let status = i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.merge_done",
                            &[("count", &count.to_string())],
                        );
                        view.save_generated_pdf(
                            bytes,
                            format!("{stem}-merged.pdf"),
                            status,
                            window,
                            cx,
                        );
                    }
                    Err(error) => {
                        view.error = Some(i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.merge_failed",
                            &[("message", &error)],
                        ));
                        cx.notify();
                    }
                }
            });
        }));
    }

    fn page_text(&self, index: usize) -> String {
        let Some(doc) = self.doc.as_ref() else {
            return i18n::t(self.lang, "tools.pdf_editor.no_doc").to_string();
        };
        match doc.doc.pages.get(index) {
            Some(Ok(text)) if !text.is_empty() => text.clone(),
            Some(Ok(_)) => i18n::t(self.lang, "tools.pdf_editor.page_empty").to_string(),
            Some(Err(error)) => i18n::t_with(
                self.lang,
                "tools.pdf_editor.page_error",
                &[("message", error)],
            ),
            None => String::new(),
        }
    }

    fn copy_page(&self, cx: &mut Context<ToolView>) {
        if self.doc.is_none() {
            return;
        }
        let text = self.page_text.read(cx).value().to_string();
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    /// 在预览图上放置一条标注（坐标换算为页内归一化比例）。
    fn place_overlay(
        &mut self,
        position: gpui::Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.test_clicks += 1;
        let Some(kind) = self.overlay_mode.kind() else {
            return;
        };
        let Some(bounds) = self.preview_bounds.get() else {
            return;
        };
        let width = bounds.size.width.as_f32();
        let height = bounds.size.height.as_f32();
        if width <= 0.0 || height <= 0.0 {
            return;
        }
        let x = (position.x.as_f32() - bounds.origin.x.as_f32()) / width;
        let y = (position.y.as_f32() - bounds.origin.y.as_f32()) / height;
        if !(0.0..=1.0).contains(&x) || !(0.0..=1.0).contains(&y) {
            return;
        }
        let text = if matches!(kind, OverlayKind::Text | OverlayKind::Note) {
            self.overlay_text.read(cx).value().to_string()
        } else {
            String::new()
        };
        if matches!(kind, OverlayKind::Text | OverlayKind::Note) && text.trim().is_empty() {
            self.status = Some(i18n::t(self.lang, "tools.pdf_editor.text_prompt").to_string());
            cx.notify();
            return;
        }
        self.overlay_seq += 1;
        let id = format!("ov{}", self.overlay_seq);
        let item = OverlayItem {
            text: text.clone(),
            ..OverlayItem::new(
                id.clone(),
                kind,
                u32::try_from(self.page_index + 1).unwrap_or(u32::MAX),
                x.clamp(0.0, 0.98),
                y.clamp(0.0, 0.98),
            )
        };
        self.overlays.push(item);
        self.selected_overlay = Some(id);
        self.status = None;
        let edit_text = if matches!(kind, OverlayKind::Text | OverlayKind::Note) {
            text
        } else {
            String::new()
        };
        self.overlay_edit
            .update(cx, |state, cx| state.set_value(edit_text, window, cx));
        cx.notify();
    }

    /// 选中标注；文本/便签同步到编辑框。
    fn select_overlay(&mut self, id: String, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self
            .overlays
            .iter()
            .find(|item| item.id == id)
            .filter(|item| matches!(item.kind, OverlayKind::Text | OverlayKind::Note))
            .map_or_else(String::new, |item| item.text.clone());
        self.selected_overlay = Some(id);
        self.overlay_edit
            .update(cx, |state, cx| state.set_value(text, window, cx));
        cx.notify();
    }

    /// 删除标注并清空选中态。
    fn remove_overlay(&mut self, id: &str, window: &mut Window, cx: &mut Context<ToolView>) {
        self.overlays.retain(|item| item.id != id);
        if self.selected_overlay.as_deref() == Some(id) {
            self.selected_overlay = None;
            self.overlay_edit
                .update(cx, |state, cx| state.set_value("", window, cx));
        }
        cx.notify();
    }

    /// 把标注写入原文件：后台叠加内容流 → 写盘 → 重新解析并清空列表。
    fn save_edits(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            self.error = Some(i18n::t(self.lang, "tools.pdf_editor.no_doc").to_string());
            cx.notify();
            return;
        };
        let values = self.changed_form_values(cx);
        let form_dirty = !values.is_empty();
        if self.overlays.is_empty() && !form_dirty {
            self.status = Some(i18n::t(self.lang, "tools.pdf_editor.no_overlays").to_string());
            cx.notify();
            return;
        }
        let path = doc.path.clone();
        let read_path = path.clone();
        let items = self.overlays.clone();
        self.error = None;
        self.save_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let bytes = std::fs::read(&read_path).map_err(|error| error.to_string())?;
                    let (bytes, form_errors) = if form_dirty {
                        let outcome = pdf_form::apply_values(&bytes, &values)?;
                        (outcome.bytes, outcome.errors)
                    } else {
                        (bytes, Vec::new())
                    };
                    let (bytes, overlay_errors) = if items.is_empty() {
                        (bytes, Vec::new())
                    } else {
                        let outcome = pdf_overlay::apply_overlays(&bytes, &items)?;
                        (outcome.bytes, outcome.errors)
                    };
                    std::fs::write(&read_path, &bytes).map_err(|error| error.to_string())?;
                    let doc = pdf::load_pdf(&bytes)?;
                    let fields = pdf_form::extract_fields(&bytes).unwrap_or_default();
                    Ok::<_, String>((doc, fields, bytes.len(), form_errors, overlay_errors))
                })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                match result {
                    Ok((doc, fields, bytes_len, form_errors, overlay_errors)) => {
                        view.form_fields.clone_from(&fields);
                        view.rebuild_form_widgets(window, cx);
                        view.doc = Some(LoadedPdf {
                            path,
                            bytes_len,
                            doc,
                            fields,
                        });
                        view.overlays.clear();
                        view.selected_overlay = None;
                        view.overlay_edit
                            .update(cx, |state, cx| state.set_value("", window, cx));
                        let page_count = view.doc.as_ref().map_or(0, |doc| doc.doc.page_count);
                        let page = view.page_index.min(page_count.saturating_sub(1));
                        view.show_page(page, window, cx);
                        let mut messages = Vec::new();
                        if !form_errors.is_empty() {
                            messages.push(i18n::t_with(
                                view.lang,
                                "tools.pdf_editor.partial_form_save",
                                &[("errors", &form_errors.len().to_string())],
                            ));
                        }
                        if !overlay_errors.is_empty() {
                            messages.push(i18n::t_with(
                                view.lang,
                                "tools.pdf_editor.partial_overlay_save",
                                &[("errors", &overlay_errors.len().to_string())],
                            ));
                        }
                        view.status = Some(if messages.is_empty() {
                            i18n::t(view.lang, "tools.pdf_editor.saved").to_string()
                        } else {
                            messages.join(" · ")
                        });
                        view.error = None;
                    }
                    Err(error) => {
                        view.error = Some(i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.pages_op_failed",
                            &[("message", &error)],
                        ));
                    }
                }
                cx.notify();
            });
        }));
    }

    fn export_text(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            self.error = Some(i18n::t(self.lang, "tools.pdf_editor.no_doc").to_string());
            cx.notify();
            return;
        };
        let text = pdf::export_text(&doc.doc);
        let default_name = doc.path.file_stem().map_or_else(
            || "document".to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let picked = rfd::FileDialog::new()
            .add_filter("Text", &["txt"])
            .set_file_name(format!("{default_name}.txt"))
            .save_file();
        let Some(path) = picked else {
            return;
        };
        let display = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        self.export_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let write_path = path.clone();
            let result = async_cx
                .background_executor()
                .spawn(async move { std::fs::write(&write_path, text) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        view.status = Some(i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.export_done",
                            &[("name", &display)],
                        ));
                        view.error = None;
                    }
                    Err(error) => {
                        view.error = Some(format!(
                            "{}: {error}",
                            i18n::t(view.lang, "tools.pdf_editor.export_failed")
                        ));
                    }
                }
                // 保持当前页文本不变，仅刷新状态条。
                cx.notify();
            });
        }));
    }

    /// 渲染工具页。
    #[allow(clippy::too_many_lines, clippy::option_if_let_else)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let toolbar = self.toolbar(lang, cx);

        let body = if let Some(doc) = self.doc.as_ref() {
            let page_list = self.page_list(cx);
            let page_pane = config::text_pane(
                i18n::t(lang, "tools.pdf_editor.title_pages").to_string(),
                Vec::new(),
                page_list,
                cx,
            );
            let side_pane = self.side_panel(lang, cx);
            let left_pane = div()
                .flex()
                .flex_col()
                .h_full()
                .min_h_0()
                .w_full()
                .child(div().flex_1().min_h_0().child(page_pane))
                .child(
                    div()
                        .flex_shrink_0()
                        .h(px(230.))
                        .border_t_1()
                        .border_color(theme.border)
                        .child(side_pane),
                )
                .into_any_element();
            let text_pane = config::text_pane(
                i18n::t_with(
                    lang,
                    "tools.pdf_editor.page_indicator",
                    &[
                        ("current", &(self.page_index + 1).to_string()),
                        ("total", &doc.doc.page_count.to_string()),
                    ],
                ),
                Vec::new(),
                {
                    let mut content = div().flex().flex_col().flex_1().min_h_0().w_full();
                    content = content.child(self.preview(doc, lang, cx));
                    content
                        .child(
                            div()
                                .flex_1()
                                .min_h_0()
                                .w_full()
                                .child(config::editor(&self.page_text, true)),
                        )
                        .into_any_element()
                },
                cx,
            );
            let split = config::split_ratio(
                "pdf-split",
                config::viewport_size(window).0,
                26.0,
                left_pane,
                text_pane,
                cx,
            );
            let meta = metadata_strip(doc, self.page_index, lang, cx);
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(meta)
                .child(div().flex_1().min_h_0().child(split))
                .into_any_element()
        } else {
            config::empty_state(
                "file-text",
                i18n::t(lang, "tools.pdf_editor.empty_title"),
                cx,
            )
        };

        let page_ops = self.doc.is_some().then(|| {
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(6.))
                .h(px(38.))
                .px(px(8.))
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.pdf_editor.pages_section")),
                )
                .child(div().w(px(180.)).child(Input::new(&self.page_range)))
                .child(config::header_action(
                    "pdf-extract",
                    i18n::t(lang, "tools.pdf_editor.pages_extract"),
                    None,
                    cx,
                    cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.pdf_mut() {
                            view.extract_range(window, cx);
                        }
                    }),
                ))
                .child(config::header_action(
                    "pdf-merge",
                    i18n::t(lang, "tools.pdf_editor.merge_files"),
                    None,
                    cx,
                    cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.pdf_mut() {
                            view.merge_files(window, cx);
                        }
                    }),
                ))
                .child(
                    div()
                        .w(px(1.))
                        .h(px(18.))
                        .bg(theme.border),
                )
                .child(
                    div()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.pdf_editor.pages_to_images")),
                )
                .child(
                    div()
                        .w(px(76.))
                        .child(Select::new(&self.page_image_format).small()),
                )
                .child(
                    div()
                        .w(px(60.))
                        .child(Select::new(&self.page_image_scale).small()),
                )
                .child(
                    div()
                        .id("pdf-export-images")
                        .test_support()
                        .child(config::header_action(
                            "pdf-export-images-button",
                            i18n::t(lang, "tools.pdf_editor.pages_export_images"),
                            Some("image-down"),
                            cx,
                            cx.listener(|this: &mut ToolView, _, window, cx| {
                                if let Some(view) = this.pdf_mut() {
                                    view.export_pages_as_images(window, cx);
                                }
                            }),
                        )),
                )
                .into_any_element()
        });

        let mut root = div()
            .id("pdf-editor")
            .test_support()
            .on_drop(config::drop_paths(cx, |this, path, window, cx| {
                if let Some(view) = this.pdf_mut() {
                    view.load_path(&path, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(toolbar);
        if let Some(page_ops) = page_ops {
            root = root.child(page_ops);
        }
        if self.doc.is_some() {
            root = root.child(self.annotation_bar(lang, cx));
        }
        if let Some(error) = self.error.as_deref() {
            root = root.child(div().flex_shrink_0().child(config::error_banner(error, cx)));
        }
        if let Some(status) = self.status.as_deref() {
            root = root.child(
                div()
                    .flex_shrink_0()
                    .px(px(12.))
                    .py(px(4.))
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(status.to_string()),
            );
        }
        root.child(body)
            .child(
                div()
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(theme.border)
                    .px(px(12.))
                    .py(px(4.))
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.pdf_editor.editor_hint")),
            )
            .into_any_element()
    }

    fn toolbar(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let has_doc = self.doc.is_some();
        let page_count = self.doc.as_ref().map_or(0, |doc| doc.doc.page_count);
        let can_prev = has_doc && self.page_index > 0;
        let can_next = has_doc && self.page_index + 1 < page_count;
        let indicator = if has_doc {
            i18n::t_with(
                lang,
                "tools.pdf_editor.page_indicator",
                &[
                    ("current", &(self.page_index + 1).to_string()),
                    ("total", &page_count.to_string()),
                ],
            )
        } else {
            i18n::t(lang, "tools.pdf_editor.no_doc").to_string()
        };

        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(2.))
            .h(px(34.))
            .px(px(8.))
            .border_b_1()
            .border_color(theme.border)
            .child(config::header_action(
                "pdf-open",
                i18n::t(lang, "tools.pdf_editor.open"),
                Some("folder-open"),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.pdf_mut() {
                        view.pick_file(window, cx);
                    }
                }),
            ))
            .child(config::header_action_disabled(
                "pdf-prev",
                i18n::t(lang, "tools.office_editor.prev_slide"),
                Some("chevron-left"),
                !can_prev,
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.pdf_mut() {
                        let next = view.page_index.saturating_sub(1);
                        view.show_page(next, window, cx);
                    }
                }),
            ))
            .child(config::header_action_disabled(
                "pdf-next",
                i18n::t(lang, "tools.office_editor.next_slide"),
                Some("chevron-right"),
                !can_next,
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.pdf_mut() {
                        let next = view.page_index + 1;
                        view.show_page(next, window, cx);
                    }
                }),
            ))
            .child(config::header_action_disabled(
                "pdf-copy",
                i18n::t(lang, "tools.pdf_editor.copy_page"),
                Some("copy"),
                !has_doc,
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.pdf_mut() {
                        view.copy_page(cx);
                    }
                }),
            ))
            .child(config::header_action_disabled(
                "pdf-export",
                i18n::t(lang, "tools.pdf_editor.export_text"),
                Some("download"),
                !has_doc,
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.pdf_mut() {
                        view.export_text(window, cx);
                    }
                }),
            ))
            .child(div().flex_1())
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(indicator),
            )
            .child(div().w(px(8.)))
            .child(self.zoom_controls(lang, cx))
            .into_any_element()
    }

    /// 缩放控件：缩小 / 百分比 / 放大（26px 图标按钮，与 Tauri 同序）。
    fn zoom_controls(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let has_doc = self.doc.is_some();
        div()
            .flex()
            .items_center()
            .child(zoom_button(
                "pdf-zoom-out",
                "minus",
                i18n::t(lang, "tools.pdf_editor.zoom_out_aria"),
                !has_doc || self.zoom <= ZOOM_MIN + f32::EPSILON,
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.pdf_mut() {
                        view.adjust_zoom(-1, window, cx);
                    }
                }),
            ))
            .child(
                div()
                    .id("pdf-zoom-value")
                    .test_support()
                    .flex()
                    .h(px(26.))
                    .w(px(44.))
                    .items_center()
                    .justify_center()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(format!("{:.0}%", (self.zoom * 100.0).round())),
            )
            .child(zoom_button(
                "pdf-zoom-in",
                "plus",
                i18n::t(lang, "tools.pdf_editor.zoom_in_aria"),
                !has_doc || self.zoom >= ZOOM_MAX - f32::EPSILON,
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.pdf_mut() {
                        view.adjust_zoom(1, window, cx);
                    }
                }),
            ))
            .into_any_element()
    }

    fn page_list(&self, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let accent = theme.accent;
        let accent_foreground = theme.accent_foreground;
        let muted = theme.muted_foreground;
        let entity = cx.entity().downgrade();
        let selected = self.page_index;
        let count = self.doc.as_ref().map_or(0, |doc| doc.doc.page_count);
        let list = uniform_list("pdf-page-list", count, move |range, _, _| {
            range
                .map(|index| {
                    let weak = entity.clone();
                    let active = index == selected;
                    div()
                        .id(gpui::SharedString::from(format!("pdf-page-{index}")))
                        .flex()
                        .items_center()
                        .h(px(28.))
                        .w_full()
                        .px(px(10.))
                        .text_size(px(12.))
                        .text_color(if active { accent_foreground } else { muted })
                        .when(active, |this| this.bg(accent))
                        .hover(move |style| style.bg(accent))
                        .on_click(move |_, window, cx| {
                            let _ = weak.update(cx, |this, cx| {
                                if let Some(view) = this.pdf_mut() {
                                    view.show_page(index, window, cx);
                                }
                            });
                        })
                        .child((index + 1).to_string())
                        .into_any_element()
                })
                .collect::<Vec<_>>()
        })
        .h_full()
        .w_full();
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(list)
            .into_any_element()
    }

    /// 当前页预览：按 zoom 缩放，点击放置标注，chip 覆盖层显示标注位置。
    fn preview(&self, doc: &LoadedPdf, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let (page_width, page_height) = doc
            .doc
            .page_sizes
            .get(self.page_index)
            .copied()
            .unwrap_or((595., 842.));
        let mut height = 320.0_f32;
        let mut width = height * (page_width / page_height);
        if width > 560.0 {
            width = 560.0;
            height = width * (page_height / page_width);
        }
        let width = (width * self.zoom).max(80.0);
        let height = (height * self.zoom).max(80.0);
        let bounds_cell = self.preview_bounds.clone();
        let chips = self.overlay_chips(width, height, lang, cx);
        let image = self.page_image.clone();
        let weak = cx.entity().downgrade();
        let zoomed = self.zoom > 1.0;
        div()
            .id("pdf-preview-scroll")
            .test_support()
            .flex()
            .w_full()
            .h(px(332.))
            .border_b_1()
            .border_color(theme.border)
            .overflow_scroll()
            .on_scroll(move |event, window, cx| {
                if !(event.modifiers.control || event.modifiers.platform) {
                    return;
                }
                let direction = scroll_zoom_direction(&event.delta);
                let _ = weak.update(cx, |this, cx| {
                    if let Some(view) = this.pdf_mut() {
                        view.adjust_zoom(direction, window, cx);
                    }
                });
            })
            .child(
                div()
                    .flex()
                    .min_w_full()
                    .min_h_full()
                    .when(!zoomed, |this| {
                        this.items_center().justify_center()
                    })
                    .when(zoomed, |this| {
                        this.items_start().justify_start().p(px(8.))
                    })
                    .child(
                div()
                    .id("pdf-preview")
                    .test_support()
                    .relative()
                    .w(px(width))
                    .h(px(height))
                    .border_1()
                    .border_color(theme.border)
                    .overflow_hidden()
                    .cursor_pointer()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(
                            |this: &mut ToolView,
                             event: &gpui::MouseDownEvent,
                             window,
                             cx| {
                                if let Some(view) = this.pdf_mut() {
                                    view.place_overlay(event.position, window, cx);
                                }
                            },
                        ),
                    )
                    .children(image.map(|image| {
                        gpui::img(image)
                            .w_full()
                            .h_full()
                            .object_fit(gpui::ObjectFit::Fill)
                            .into_any_element()
                    }))
                    .child(
                        canvas(
                            move |rect, _, _| bounds_cell.set(Some(rect)),
                            |_, (), _, _| {},
                        )
                        .absolute()
                        .size_full(),
                    )
                    .children(chips),
                )
            )
            .into_any_element()
    }

    /// 当前页的标注 chip（高亮/删除线为半透明色块，文本/便签为彩色标签）。
    fn overlay_chips(
        &self,
        width: f32,
        height: f32,
        lang: Lang,
        cx: &Context<ToolView>,
    ) -> Vec<AnyElement> {
        let theme = cx.theme();
        let page = u32::try_from(self.page_index + 1).unwrap_or(u32::MAX);
        self.overlays
            .iter()
            .filter(|item| item.page == page)
            .map(|item| {
                let selected = self.selected_overlay.as_deref() == Some(item.id.as_str());
                let color = overlay_color(item);
                let id = item.id.clone();
                let row_id = id.clone();
                let select = cx.listener(
                    move |this: &mut ToolView, _: &gpui::MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        if let Some(view) = this.pdf_mut() {
                            view.select_overlay(row_id.clone(), window, cx);
                        }
                    },
                );
                match item.kind {
                    OverlayKind::Highlight | OverlayKind::Strike => {
                        let box_width = item.width.unwrap_or(0.2) * width;
                        let box_height = item.height.unwrap_or(0.03) * height;
                        let strike = item.kind == OverlayKind::Strike;
                        let top = if strike {
                            f32::mul_add(item.y, height, box_height / 2.0)
                        } else {
                            item.y * height
                        };
                        div()
                            .id(gpui::SharedString::from(format!("pdf-chip-{id}")))
                            .test_support()
                            .absolute()
                            .left(px(item.x * width))
                            .top(px(top))
                            .w(px(box_width.max(2.0)))
                            .h(px(if strike {
                                (box_height * 0.08).max(2.0)
                            } else {
                                box_height.max(2.0)
                            }))
                            .bg(color.opacity(if strike { 0.85 } else { 0.35 }))
                            .when(selected, |this| {
                                this.border_1().border_color(theme.primary)
                            })
                            .on_mouse_down(MouseButton::Left, select)
                            .into_any_element()
                    }
                    OverlayKind::Text | OverlayKind::Note => {
                        let label = if item.text.trim().is_empty() {
                            i18n::t(lang, OverlayMode::from_kind(item.kind).label_key()).to_string()
                        } else {
                            item.text.clone()
                        };
                        // 字号随预览宽等比（Tauri `cqw` 口径），zoom 后标注不至于缩成小点。
                        let font = (item.font_size.unwrap_or(0.02) * width).clamp(8.0, 32.0);
                        div()
                            .id(gpui::SharedString::from(format!("pdf-chip-{id}")))
                            .test_support()
                            .absolute()
                            .left(px(item.x * width))
                            .top(px(item.y * height))
                            .max_w(px(f32::mul_add(item.x, -width, width).max(48.0)))
                            .truncate()
                            .rounded_sm()
                            .px(px((font * 0.35).clamp(2.0, 6.0)))
                            .py(px((font * 0.1).clamp(1.0, 2.0)))
                            .text_size(px(font))
                            .text_color(gpui::white())
                            .bg(color.opacity(0.92))
                            .when(selected, |this| {
                                this.border_1().border_color(theme.primary)
                            })
                            .on_mouse_down(MouseButton::Left, select)
                            .child(label)
                            .into_any_element()
                    }
                }
            })
            .collect()
    }

    /// 标注列表：选中/删除；选中文本或便签时在底部编辑正文。
    #[allow(clippy::too_many_lines)] // 单一列表视图
    fn overlay_list(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        if self.overlays.is_empty() {
            return div()
                .flex()
                .flex_1()
                .min_h_0()
                .items_center()
                .justify_center()
                .px(px(10.))
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "tools.pdf_editor.no_overlays"))
                .into_any_element();
        }
        let mut rows = Vec::new();
        for item in &self.overlays {
            let selected = self.selected_overlay.as_deref() == Some(item.id.as_str());
            let label = if item.text.trim().is_empty() {
                i18n::t(lang, OverlayMode::from_kind(item.kind).label_key()).to_string()
            } else {
                item.text.clone()
            };
            let page = item.page.to_string();
            let select_id = item.id.clone();
            let remove_id = item.id.clone();
            rows.push(
                div()
                    .id(gpui::SharedString::from(format!("pdf-overlay-{}", item.id)))
                    .test_support()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .h(px(26.))
                    .w_full()
                    .px(px(8.))
                    .text_size(px(11.))
                    .text_color(if selected {
                        theme.accent_foreground
                    } else {
                        theme.foreground
                    })
                    .when(selected, |this| this.bg(theme.accent))
                    .cursor_pointer()
                    .on_click(cx.listener(
                        move |this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.pdf_mut() {
                                view.select_overlay(select_id.clone(), window, cx);
                            }
                        },
                    ))
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path(OverlayMode::from_kind(item.kind).icon()))
                            .size(px(12.)),
                    )
                    .child(div().w(px(20.)).child(format!("P{page}")))
                    .child(div().flex_1().min_w_0().truncate().child(label))
                    .child(
                        div()
                            .id(gpui::SharedString::from(format!(
                                "pdf-overlay-remove-{remove_id}"
                            )))
                            .flex()
                            .size(px(18.))
                            .items_center()
                            .justify_center()
                            .rounded_sm()
                            .cursor_pointer()
                            .hover(move |style| style.bg(theme.danger.opacity(0.2)))
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(
                                    move |this: &mut ToolView, _, window, cx| {
                                        cx.stop_propagation();
                                        if let Some(view) = this.pdf_mut() {
                                            view.remove_overlay(&remove_id, window, cx);
                                        }
                                    },
                                ),
                            )
                            .child(
                                Icon::empty()
                                    .path(crate::ui::icon_path("x"))
                                    .size(px(11.)),
                            ),
                    )
                    .into_any_element(),
            );
        }
        let mut body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .id("pdf-overlay-list")
                    .overflow_y_scroll()
                    .children(rows),
            );
        let selected_is_text = self.selected_overlay.as_deref().is_some_and(|id| {
            self.overlays
                .iter()
                .any(|item| item.id == id && matches!(item.kind, OverlayKind::Text | OverlayKind::Note))
        });
        if selected_is_text {
            body = body.child(
                div()
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(theme.border)
                    .px(px(8.))
                    .py(px(4.))
                    .child(Input::new(&self.overlay_edit)),
            );
        }
        body.into_any_element()
    }

    /// 左栏底部面板：标注 / 表单两个页签。
    fn side_panel(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let overlay_tab = format!(
            "{} ({})",
            i18n::t(lang, "tools.pdf_editor.overlay_section"),
            self.overlays.len()
        );
        let form_tab = format!(
            "{} ({})",
            i18n::t(lang, "tools.pdf_editor.form_section"),
            self.form_fields.len()
        );
        let tabs = TabBar::new("pdf-side-tab")
            .small()
            .segmented()
            .selected_index(usize::from(self.side_tab == SideTab::Form))
            .on_click(cx.listener(
                |this: &mut ToolView, index: &usize, _, cx| {
                    if let Some(view) = this.pdf_mut() {
                        view.side_tab = if *index == 0 {
                            SideTab::Overlays
                        } else {
                            SideTab::Form
                        };
                    }
                    cx.notify();
                },
            ))
            .child(Tab::new().label(overlay_tab))
            .child(Tab::new().label(form_tab));
        let body = match self.side_tab {
            SideTab::Overlays => self.overlay_list(lang, cx),
            SideTab::Form => self.form_list(lang, cx),
        };
        config::text_pane(
            i18n::t(lang, "tools.pdf_editor.side_panel").to_string(),
            vec![tabs.into_any_element()],
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(
                    div()
                        .flex_shrink_0()
                        .h(px(1.))
                        .bg(theme.border),
                )
                .child(body)
                .into_any_element(),
            cx,
        )
    }

    /// 表单字段面板：文本 / 复选 / 单选 / 下拉 / 选项列表；只读域仅展示值。
    #[allow(clippy::too_many_lines)] // 单一列表视图
    fn form_list(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        if self.form_fields.is_empty() {
            return div()
                .flex()
                .flex_1()
                .min_h_0()
                .items_center()
                .justify_center()
                .px(px(10.))
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "tools.pdf_editor.no_form"))
                .into_any_element();
        }
        let mut rows = Vec::new();
        for field in &self.form_fields {
            let control: AnyElement = if field.read_only {
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .px(px(6.))
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(if field.value.is_empty() {
                        i18n::t(lang, "tools.pdf_editor.form_edit_hint").to_string()
                    } else {
                        field.value.clone()
                    })
                    .into_any_element()
            } else {
                match field.kind {
                    FieldKind::Button | FieldKind::Signature => div()
                        .text_size(px(11.))
                        .text_color(theme.muted_foreground)
                        .child("—")
                        .into_any_element(),
                    FieldKind::Text => self.form_inputs.get(&field.name).map_or_else(
                        || div().into_any_element(),
                        |input| Input::new(input).into_any_element(),
                    ),
                    FieldKind::Checkbox => {
                        let name = field.name.clone();
                        let checked = self.form_checks.get(&field.name).copied().unwrap_or(false);
                        Checkbox::new(gpui::SharedString::from(format!("pdf-form-{name}")))
                            .checked(checked)
                            .on_click(cx.listener(
                                move |this: &mut ToolView, checked: &bool, _, cx| {
                                    if let Some(view) = this.pdf_mut() {
                                        view.form_checks.insert(name.clone(), *checked);
                                    }
                                    cx.notify();
                                },
                            ))
                            .into_any_element()
                    }
                    FieldKind::Radio | FieldKind::Dropdown | FieldKind::OptionList => self
                        .form_selects
                        .get(&field.name)
                        .map_or_else(
                            || div().into_any_element(),
                            |select| Select::new(select).small().into_any_element(),
                        ),
                }
            };
            rows.push(
                div()
                    .id(gpui::SharedString::from(format!(
                        "pdf-form-row-{}",
                        field.name
                    )))
                    .test_support()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_h(px(28.))
                    .w_full()
                    .px(px(8.))
                    .child(
                        div()
                            .w(px(84.))
                            .flex_shrink_0()
                            .truncate()
                            .text_size(px(11.))
                            .text_color(theme.muted_foreground)
                            .child(field.label.clone()),
                    )
                    .child(div().flex_1().min_w_0().child(control))
                    .into_any_element(),
            );
        }
        div()
            .id("pdf-form-list")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .overflow_y_scroll()
            .children(rows)
            .into_any_element()
    }

    /// 标注工具条：模式分段、文本输入、计数与保存。
    fn annotation_bar(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let mut tabs = TabBar::new("pdf-overlay-mode")
            .small()
            .segmented()
            .selected_index(self.overlay_mode.index())
            .on_click(cx.listener(|this: &mut ToolView, index: &usize, _, cx| {
                if let Some(view) = this.pdf_mut() {
                    view.overlay_mode = OverlayMode::ALL[(*index).min(OverlayMode::ALL.len() - 1)];
                }
                cx.notify();
            }));
        for mode in OverlayMode::ALL {
            tabs = tabs.child(
                Tab::new()
                    .prefix(
                        div().mr(px(4.)).child(
                            Icon::empty()
                                .path(crate::ui::icon_path(mode.icon()))
                                .size(px(13.)),
                        ),
                    )
                    .label(i18n::t(lang, mode.label_key())),
            );
        }
        let text_input = matches!(self.overlay_mode, OverlayMode::Text | OverlayMode::Note).then(|| {
            div()
                .w(px(200.))
                .child(Input::new(&self.overlay_text))
                .into_any_element()
        });
        let count = self.overlays.len();
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(6.))
            .h(px(38.))
            .px(px(8.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.pdf_editor.overlay_section")),
            )
            .child(tabs)
            .children(text_input)
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(format!("({count})")),
            )
            .child(config::header_action_disabled(
                "pdf-save-overlays",
                i18n::t(lang, "tools.pdf_editor.save"),
                Some("save"),
                self.overlays.is_empty() && !self.form_dirty(cx),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.pdf_mut() {
                        view.save_edits(window, cx);
                    }
                }),
            ))
            .into_any_element()
    }
}

/// 缩放工具条的图标按钮（26px 方形，与 Tauri `size-6` 同档）。
fn zoom_button(
    id: &'static str,
    icon: &'static str,
    label: impl Into<gpui::SharedString>,
    disabled: bool,
    cx: &gpui::App,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let hover_bg = theme.accent;
    let press_bg = theme.secondary_active;
    let label = label.into();

    let mut button = div()
        .id(id)
        .test_support()
        .role(gpui::Role::Button)
        .aria_label(label)
        .flex()
        .size(px(26.))
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .text_color(muted)
        .child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(14.))
                .text_color(muted),
        );

    if disabled {
        button = button.opacity(0.5);
    } else {
        button = button
            .cursor_pointer()
            .hover_fills_in_place()
            .hover(move |style| style.bg(hover_bg))
            .active(move |style| style.bg(press_bg))
            .on_click(on_click);
    }

    button.into_any_element()
}

/// 标注颜色 → gpui `Hsla`（缺省按类型默认色）。
fn overlay_color(item: &OverlayItem) -> Hsla {
    let hex = item
        .color
        .as_deref()
        .unwrap_or_else(|| item.kind.default_color())
        .trim()
        .trim_start_matches('#');
    let raw = u32::from_str_radix(hex, 16).unwrap_or(0);
    Hsla::from(rgb(raw))
}

/// PNG 字节 → gpui `RenderImage`（BGRA 字节序；与 Base64/图片工具同口径）。
fn render_image(png: &[u8]) -> Option<Arc<RenderImage>> {
    let mut buffer = image::load_from_memory(png).ok()?.to_rgba8();
    for pixel in buffer.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buffer)])))
}

fn metadata_strip(
    doc: &LoadedPdf,
    page_index: usize,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let mut items = vec![
        i18n::t_with(
            lang,
            "tools.pdf_editor.meta_pages",
            &[("count", &doc.doc.page_count.to_string())],
        ),
        i18n::t_with(
            lang,
            "tools.pdf_editor.meta_size",
            &[("size", &human_bytes(doc.bytes_len as u64))],
        ),
    ];
    if let Some((width, height)) = doc.doc.page_sizes.get(page_index) {
        items.push(format!("{width:.0} × {height:.0} pt"));
    }
    if let Some(title) = doc.doc.info.title.clone() {
        items.push(title);
    }
    if let Some(author) = doc.doc.info.author.clone() {
        items.push(author);
    }
    div()
        .flex()
        .flex_shrink_0()
        .flex_wrap()
        .items_center()
        .gap_x(px(14.))
        .gap_y(px(2.))
        .px(px(12.))
        .py(px(6.))
        .border_b_1()
        .border_color(theme.border)
        .text_size(px(11.))
        .text_color(theme.muted_foreground)
        .children(items.into_iter().map(|item| {
            div()
                .max_w(px(360.))
                .truncate()
                .child(item)
                .into_any_element()
        }))
        .into_any_element()
}

fn load_error_text(lang: Lang, error: &str) -> String {
    if error == "encrypted" {
        return i18n::t(lang, "tools.pdf_editor.encrypted").to_string();
    }
    i18n::t_with(lang, "tools.pdf_editor.load_error", &[("message", error)])
}

#[cfg(test)]
mod tests {
    use super::{ZOOM_MAX, ZOOM_MIN, scroll_zoom_direction, zoom_by_step};
    use gpui::{Point, ScrollDelta, px};

    #[test]
    fn zoom_steps_clamp_and_round() {
        assert!((zoom_by_step(1.0, 1) - 1.25).abs() < f32::EPSILON);
        assert!((zoom_by_step(1.25, -1) - 1.0).abs() < f32::EPSILON);
        // 上界与下界：连续步进不越界，也不出现 2.9999998 之类的浮点尾巴。
        let mut zoom = 1.0;
        for _ in 0..20 {
            zoom = zoom_by_step(zoom, 1);
        }
        assert!((zoom - ZOOM_MAX).abs() < f32::EPSILON, "zoom={zoom}");
        for _ in 0..20 {
            zoom = zoom_by_step(zoom, -1);
        }
        assert!((zoom - ZOOM_MIN).abs() < f32::EPSILON, "zoom={zoom}");
        assert!((zoom_by_step(ZOOM_MIN, -1) - ZOOM_MIN).abs() < f32::EPSILON);
        assert!((zoom_by_step(ZOOM_MAX, 1) - ZOOM_MAX).abs() < f32::EPSILON);
    }

    #[test]
    fn wheel_direction_and_precision_are_stable() {
        assert_eq!(
            scroll_zoom_direction(&ScrollDelta::Lines(Point::new(0.0, -1.0))),
            1
        );
        assert_eq!(
            scroll_zoom_direction(&ScrollDelta::Lines(Point::new(0.0, 1.0))),
            -1
        );
        assert_eq!(
            scroll_zoom_direction(&ScrollDelta::Pixels(Point::new(px(0.), px(-12.)))),
            1
        );
        assert_eq!(
            scroll_zoom_direction(&ScrollDelta::Pages(Point::new(0.0, 1.0))),
            -1
        );
        // 20 次 1.25 步进后回到上界/下界，数值是精确两位小数。
        let zoom = (0..5).fold(1.0, |zoom, _| zoom_by_step(zoom, 1));
        assert!((zoom - 2.25).abs() < f32::EPSILON, "zoom={zoom}");
    }
}
