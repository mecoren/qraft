//! PDF 阅读/编辑（GPUI，CAP-02）：多文档标签（同路径复用、关闭确认、合并全部、
//! 提取为新标签、每文档编辑态）+ 元数据/页数/逐页文本/当前页位图 + 缩放
//! （50%–300%，工具条与 Ctrl/Cmd+滚轮）+ 叠加标注（文本/便签/高亮/删除线）。
//!
//! 标注坐标用页内归一化比例，点击预览图放置；写回走 `logic::pdf_overlay`
//! 的增量内容流。标签会话只存内存，不跨进程持久化；解析/重组/保存均在后台
//! 线程执行。

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui::component::ActiveTheme;
use gpui::component::button::Button;
use gpui::component::checkbox::Checkbox;
use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::{Icon, IndexPath, Sizable as _};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Bounds, Context, Hsla, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Pixels, RenderImage, StatefulInteractiveElement, Styled,
    ScrollHandle, SharedString, StyledImage, Subscription, Task, TestSupportExt as _, Window,
    canvas, div, px, rgb,
};

use qraft_editor_gpui::CodeEditorState as EditorState;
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
/// 连续页视口里单页基准宽度（逻辑 px，乘 zoom 得到槽宽）。
const PAGE_BASE_WIDTH: f32 = 560.0;
/// 页与页之间的间距。
const PAGE_GAP: f32 = 16.0;
/// 页容器四周内边距。
const PAGE_PADDING: f32 = 16.0;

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

/// 路径比较：分隔符与大小写不敏感（Windows 同一文件可能两种写法）。
fn same_pdf_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().replace('/', "\\").to_lowercase()
        == b.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// 由路径派生标签标题：文件名超过 40 字符截断。
fn title_from_pdf_path(path: &Path) -> String {
    let name = path
        .file_name()
        .map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
    truncate_title(&name)
}

fn truncate_title(name: &str) -> String {
    let mut chars = name.chars();
    let head: String = chars.by_ref().take(40).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

/// 页码范围展示（1-3,5 形式），用于提取产物标签标题。
fn format_page_list(pages: &[u32]) -> String {
    let mut parts = Vec::new();
    let mut index = 0;
    while index < pages.len() {
        let start = pages[index];
        let mut end = start;
        while index + 1 < pages.len() && pages[index + 1] == end + 1 {
            index += 1;
            end = pages[index];
        }
        parts.push(if start == end {
            start.to_string()
        } else {
            format!("{start}-{end}")
        });
        index += 1;
    }
    parts.join(",")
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

/// 打开后的 PDF 与其来源信息（`path == None` 表示提取/合并生成的内存文档）。
#[derive(Clone)]
struct LoadedPdf {
    path: Option<PathBuf>,
    bytes: Arc<Vec<u8>>,
    bytes_len: usize,
    doc: PdfDoc,
    /// `AcroForm` 域（无表单为空）。
    fields: Vec<FormField>,
}

/// PDF 打开失败原因（过大走本地化 size/max 提示，其余走原始错误）。
enum PdfLoadError {
    TooLarge(u64),
    Message(String),
}

/// 非激活标签的完整工作区快照：切换标签再回来时恢复编辑态与输入值。
struct PdfWorkspaceState {
    doc: LoadedPdf,
    page_index: usize,
    zoom: f32,
    overlays: Vec<OverlayItem>,
    overlay_seq: u64,
    overlay_mode: OverlayMode,
    overlay_text: String,
    selected_overlay: Option<String>,
    form_values: BTreeMap<String, String>,
    status: Option<String>,
    error: Option<String>,
}

/// 会话内的 PDF 标签。
struct PdfTab {
    id: u64,
    title: String,
    path: Option<PathBuf>,
    dirty: bool,
    /// 激活标签的 `state` 为 `None`，工作区由视图字段承载；非激活标签持有快照。
    state: Option<PdfWorkspaceState>,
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
    /// 每页已栅格化位图缓存（纯 Rust hayro；仅保留视口附近页）。
    page_images: HashMap<usize, Arc<RenderImage>>,
    /// 正在后台栅格化的页号（防重复排队）。
    pending_pages: HashSet<usize>,
    /// 连续滚动视口句柄（可见页虚拟化与当前页判定）。
    viewer_scroll: ScrollHandle,
    /// 各页 slot 的屏幕 bounds（点击放置标注按所在页换算坐标）。
    page_bounds: Rc<RefCell<HashMap<usize, Bounds<Pixels>>>>,
    /// 预览缩放比例（0.5–3.0，25% 步进；标注坐标始终为页内归一化比例）。
    zoom: f32,
    /// 位图渲染代次：缩放/切页/换文档后旧任务结果按序号丢弃。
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
    error: Option<String>,
    status: Option<String>,
    load_task: Option<Task<()>>,
    export_task: Option<Task<()>>,
    save_task: Option<Task<()>>,
    /// 左栏底部当前面板。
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
    /// 会话内标签；`active_tab` 指向当前工作区对应的标签。
    tabs: Vec<PdfTab>,
    active_tab: Option<u64>,
    next_tab_id: u64,
    /// 待确认关闭的脏标签。
    close_confirm: Option<u64>,
    /// 「保存并关闭」在保存成功后要关闭的标签。
    pending_close_after_save: Option<u64>,
    /// 合并全部标签进行中（防重复触发）。
    merge_busy: bool,
    /// 保存进行中（防止并发保存/切换竞态）。
    saving: bool,
    /// 标签与关闭按钮的焦点句柄（key: `(tab_id, is_close)`；实现 Tab 遍历与键盘激活）。
    tab_focus: RefCell<HashMap<(u64, bool), gpui::FocusHandle>>,
    /// 标签栏横向滚动句柄与上次自动滚入的激活标签。
    tabs_scroll: gpui::ScrollHandle,
    tab_scroll_target: Cell<Option<u64>>,
    test_clicks: u32,
    _subs: Vec<Subscription>,
}

#[allow(clippy::needless_pass_by_ref_mut)]
impl PdfEditorView {
    /// 切换语言后更新缓存文案，保留已打开文档与编辑态。
    pub fn relocalize(
        &mut self,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.lang = lang;
        self.page_range.update(cx, |state, cx| {
            state.set_placeholder(
                i18n::t(lang, "tools.pdf_editor.pages_extract_hint"),
                window,
                cx,
            );
        });
        self.overlay_text.update(cx, |state, cx| {
            state.set_placeholder(
                i18n::t(lang, "tools.pdf_editor.text_placeholder"),
                window,
                cx,
            );
        });
        cx.notify();
    }

    /// 创建视图。
    #[allow(clippy::too_many_lines)]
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
            error: None,
            status: None,
            load_task: None,
            export_task: None,
            page_images: HashMap::new(),
            pending_pages: HashSet::new(),
            viewer_scroll: ScrollHandle::new(),
            page_bounds: Rc::new(RefCell::new(HashMap::new())),
            zoom: 1.0,
            render_seq: 0,
            save_task: None,
            form_fields: Vec::new(),
            form_initial: BTreeMap::new(),
            form_inputs: HashMap::new(),
            form_selects: HashMap::new(),
            form_checks: HashMap::new(),
            tabs: Vec::new(),
            active_tab: None,
            next_tab_id: 1,
            close_confirm: None,
            pending_close_after_save: None,
            merge_busy: false,
            saving: false,
            tab_focus: RefCell::new(HashMap::new()),
            tabs_scroll: gpui::ScrollHandle::new(),
            tab_scroll_target: Cell::new(None),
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
        self.open_loaded(
            LoadedPdf {
                path: Some(path.to_path_buf()),
                bytes: Arc::new(bytes.clone()),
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
        self.page_bounds.borrow().get(&self.page_index).map(|bounds| {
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
        let doc = self.doc.as_ref().expect("doc");
        let path = doc.path.clone();
        let bytes = doc.bytes.as_ref().clone();
        let values = self.changed_form_values(cx);
        let bytes = if values.is_empty() {
            bytes
        } else {
            pdf_form::apply_values(&bytes, &values)
                .expect("apply forms")
                .bytes
        };
        let outcome = pdf_overlay::apply_overlays(&bytes, &self.overlays).expect("apply overlays");
        if let Some(path) = path.as_ref() {
            std::fs::write(path, &outcome.bytes).expect("write pdf");
        }
        let doc = pdf::load_pdf(&outcome.bytes).expect("reload pdf");
        let fields = pdf_form::extract_fields(&outcome.bytes).unwrap_or_default();
        self.form_fields = fields.clone();
        self.rebuild_form_widgets(window, cx);
        self.overlay_edit
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.doc = Some(LoadedPdf {
            path,
            bytes: Arc::new(outcome.bytes.clone()),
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

    /// 测试：当前活动文档页面的文本（验证切换标签后内容跟随）。
    #[cfg(test)]
    pub(crate) fn test_page_text(&self, cx: &gpui::App) -> String {
        self.page_text.read(cx).value().to_string()
    }

    /// 测试：当前标签列表（标题、是否有路径）。
    #[cfg(test)]
    pub(crate) fn test_tabs(&self) -> Vec<(String, bool)> {
        self.tabs
            .iter()
            .map(|tab| (tab.title.clone(), tab.path.is_some()))
            .collect()
    }

    /// 测试：当前激活文档页数。
    #[cfg(test)]
    pub(crate) fn test_active_page_count(&self) -> usize {
        self.doc.as_ref().map_or(0, |doc| doc.doc.page_count)
    }

    /// 测试：执行提取（绕开页面操作栏按钮）。
    #[cfg(test)]
    pub(crate) fn test_extract(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.page_range
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.extract_range(window, cx);
    }

    /// 测试：当前激活标签下标。
    #[cfg(test)]
    pub(crate) fn test_active_tab(&self) -> Option<usize> {
        let active = self.active_tab?;
        self.tabs.iter().position(|tab| tab.id == active)
    }

    /// 测试：同步打开文件为新标签/复用已有标签。
    #[cfg(test)]
    pub(crate) fn test_open_path(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let bytes = std::fs::read(path).expect("read sample pdf");
        let doc = pdf::load_pdf(&bytes).expect("parse sample pdf");
        let fields = pdf_form::extract_fields(&bytes).unwrap_or_default();
        let bytes_len = bytes.len();
        self.open_loaded(
            LoadedPdf {
                path: Some(path.to_path_buf()),
                bytes: Arc::new(bytes),
                bytes_len,
                doc,
                fields,
            },
            window,
            cx,
        );
    }

    /// 测试：当前标签是否存在未保存修改（不依赖 UI 焦点）。
    #[cfg(test)]
    pub(crate) fn test_active_dirty(&self, cx: &gpui::App) -> bool {
        self.active_tab
            .is_some_and(|id| self.tab_dirty(id, cx))
    }

    /// 测试：标签栏当前横向滚动偏移（负值表示向右滚动）。
    #[cfg(test)]
    pub(crate) fn test_tabs_scroll_x(&self) -> f32 {
        self.tabs_scroll.offset().x.as_f32()
    }

    /// 测试：把预览滚动到指定页顶部并刷新当前页/虚拟化窗口。
    #[cfg(test)]
    pub(crate) fn test_scroll_to_page(
        &mut self,
        page: usize,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if let Some(doc) = self.doc.as_ref() {
            let (_, _, tops, _) = self.page_layout(doc);
            let y = tops.get(page).copied().unwrap_or(0.0);
            self.viewer_scroll.set_offset(gpui::point(px(0.), px(-y)));
            self.handle_viewer_scroll(window, cx);
        }
    }

    /// 测试：当前页下标。
    #[cfg(test)]
    pub(crate) const fn test_page_index(&self) -> usize {
        self.page_index
    }

    /// 测试：当前渲染的可见页范围。
    #[cfg(test)]
    pub(crate) fn test_visible_pages(&self) -> (usize, usize) {
        let Some(doc) = self.doc.as_ref() else {
            return (0, 0);
        };
        let (_, heights, tops, _) = self.page_layout(doc);
        self.visible_page_range(&tops, &heights)
    }

    /// 测试：已缓存的页位图数量。
    #[cfg(test)]
    pub(crate) fn test_cached_page_images(&self) -> usize {
        self.page_images.len()
    }

    /// 测试：把键盘焦点放到指定标签的标题区。
    #[cfg(test)]
    pub(crate) fn test_focus_tab(
        &self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if let Some(id) = self.tabs.get(index).map(|tab| tab.id) {
            let focus = self.tab_focus_handle(id, false, cx);
            window.focus(&focus, cx);
        }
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
        if self.saving {
            return;
        }
        self.error = None;
        let path = path.to_path_buf();
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let size = std::fs::metadata(&path)
                        .map_err(|error| PdfLoadError::Message(error.to_string()))?
                        .len();
                    if size > pdf::MAX_PDF_BYTES {
                        return Err(PdfLoadError::TooLarge(size));
                    }
                    let bytes = std::fs::read(&path)
                        .map_err(|error| PdfLoadError::Message(error.to_string()))?;
                    let doc = std::panic::catch_unwind(|| pdf::load_pdf(&bytes))
                        .map_err(|_| PdfLoadError::Message("PDF parser panicked".to_string()))?
                        .map_err(|error| {
                            if error == "file too large" {
                                PdfLoadError::TooLarge(size.max(bytes.len() as u64))
                            } else {
                                PdfLoadError::Message(error)
                            }
                        })?;
                    let fields = pdf_form::extract_fields(&bytes).unwrap_or_default();
                    let bytes_len = bytes.len();
                    Ok::<_, PdfLoadError>(LoadedPdf {
                        path: Some(path),
                        bytes: Arc::new(bytes),
                        bytes_len,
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
                    Ok(loaded) => view.open_loaded(loaded, window, cx),
                    Err(error) => {
                        view.error = Some(load_error_text(view.lang, &error));
                        cx.notify();
                    }
                }
            });
        }));
    }

    /// 同步打开已解析文档：同路径复用标签并刷新字节，否则追加并激活。
    fn open_loaded(
        &mut self,
        loaded: LoadedPdf,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if self.saving {
            return;
        }
        if let Some(path) = loaded.path.clone()
            && let Some(existing_id) = self
                .tabs
                .iter()
                .find(|tab| {
                    tab.path
                        .as_deref()
                        .is_some_and(|open| same_pdf_path(open, &path))
                })
                .map(|tab| tab.id)
        {
            if self.active_tab != Some(existing_id) {
                self.snapshot_active(cx);
                self.active_tab = Some(existing_id);
            }
            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == existing_id) {
                tab.state = None;
                tab.dirty = false;
                tab.path.clone_from(&loaded.path);
            }
            self.apply_doc(loaded, window, cx);
            return;
        }
        let title = loaded
            .path
            .as_deref()
            .map_or_else(|| "document.pdf".to_string(), title_from_pdf_path);
        self.add_loaded_tab(title, loaded, window, cx);
    }

    fn add_loaded_tab(
        &mut self,
        title: String,
        loaded: LoadedPdf,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.snapshot_active(cx);
        let id = self.next_tab_id;
        self.next_tab_id = self.next_tab_id.wrapping_add(1);
        self.tabs.push(PdfTab {
            id,
            title,
            path: loaded.path.clone(),
            dirty: false,
            state: None,
        });
        self.active_tab = Some(id);
        self.apply_doc(loaded, window, cx);
    }

    /// 把当前激活工作区存入标签快照并清空活动字段。
    fn snapshot_active(&mut self, cx: &gpui::App) {
        let Some(id) = self.active_tab.take() else {
            return;
        };
        let Some(doc) = self.doc.take() else {
            return;
        };
        let form_values = self.form_values(cx);
        let dirty =
            !self.overlays.is_empty() || pdf_form::has_changed(&self.form_fields, &form_values);
        let path = doc.path.clone();
        let state = PdfWorkspaceState {
            doc,
            page_index: self.page_index,
            zoom: self.zoom,
            overlays: std::mem::take(&mut self.overlays),
            overlay_seq: self.overlay_seq,
            overlay_mode: self.overlay_mode,
            overlay_text: self.overlay_text.read(cx).value().to_string(),
            selected_overlay: self.selected_overlay.take(),
            form_values,
            status: self.status.take(),
            error: self.error.take(),
        };
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.state = Some(state);
            tab.dirty = dirty;
            tab.path = path;
        }
        self.form_fields.clear();
        self.form_inputs.clear();
        self.form_selects.clear();
        self.form_checks.clear();
        self.form_initial.clear();
        self.clear_page_cache();
        self.viewer_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.page_index = 0;
        self.zoom = 1.0;
        self.overlay_seq = 0;
        self.overlay_mode = OverlayMode::Select;
    }

    /// 切换到指定标签；保存/合并进行中忽略。
    fn activate_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.active_tab == Some(id) || self.saving {
            return;
        }
        if !self.tabs.iter().any(|tab| tab.id == id) {
            return;
        }
        self.close_confirm = None;
        self.snapshot_active(cx);
        self.restore_tab_by_id(id, window, cx);
        cx.notify();
    }

    fn restore_tab_by_id(&mut self, id: u64, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(state) = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == id)
            .and_then(|tab| tab.state.take())
        else {
            return;
        };
        self.active_tab = Some(id);
        self.doc = Some(state.doc);
        if let Some(doc) = self.doc.as_ref() {
            self.form_fields.clone_from(&doc.fields);
        }
        self.rebuild_form_widgets_with_values(window, cx, Some(&state.form_values));
        self.page_index = state.page_index;
        self.zoom = state.zoom;
        self.overlays = state.overlays;
        self.overlay_seq = state.overlay_seq;
        self.overlay_mode = state.overlay_mode;
        self.selected_overlay = state.selected_overlay;
        self.status = state.status;
        self.error = state.error;
        self.clear_page_cache();
        self.viewer_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.overlay_text
            .update(cx, |input, cx| input.set_value(state.overlay_text, window, cx));
        let edit_text = self
            .selected_overlay
            .as_deref()
            .and_then(|id| {
                self.overlays
                    .iter()
                    .find(|item| item.id == id)
                    .filter(|item| matches!(item.kind, OverlayKind::Text | OverlayKind::Note))
            })
            .map_or_else(String::new, |item| item.text.clone());
        self.overlay_edit
            .update(cx, |input, cx| input.set_value(edit_text, window, cx));
        let page = self.page_index;
        self.show_page(page, window, cx);
    }

    /// 请求关闭标签：脏标签先弹确认条，干净标签直接关闭。
    fn request_close_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.saving {
            return;
        }
        if self.tab_dirty(id, cx) {
            self.close_confirm = Some(id);
            cx.notify();
        } else {
            self.close_tab(id, window, cx);
        }
    }

    fn tab_dirty(&self, id: u64, cx: &gpui::App) -> bool {
        if self.active_tab == Some(id) {
            !self.overlays.is_empty()
                || pdf_form::has_changed(&self.form_fields, &self.form_values(cx))
        } else {
            self.tabs
                .iter()
                .find(|tab| tab.id == id)
                .is_some_and(|tab| tab.dirty)
        }
    }

    fn tab_focus_handle(
        &self,
        id: u64,
        is_close: bool,
        cx: &Context<ToolView>,
    ) -> gpui::FocusHandle {
        self.tab_focus
            .borrow_mut()
            .entry((id, is_close))
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    fn close_tab(&mut self, id: u64, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.saving {
            return;
        }
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let was_active = self.active_tab == Some(id);
        if self.close_confirm == Some(id) {
            self.close_confirm = None;
        }
        self.tab_focus
            .borrow_mut()
            .retain(|(tab_id, _), _| *tab_id != id);
        if was_active {
            self.active_tab = None;
            self.clear_workspace(window, cx);
        }
        self.tabs.remove(index);
        if was_active && !self.tabs.is_empty() {
            let next = index.min(self.tabs.len() - 1);
            let next_id = self.tabs[next].id;
            self.restore_tab_by_id(next_id, window, cx);
        }
        cx.notify();
    }

    fn cancel_close_confirm(&mut self, cx: &mut Context<ToolView>) {
        self.close_confirm = None;
        cx.notify();
    }

    fn discard_close_confirm(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(id) = self.close_confirm else {
            return;
        };
        self.close_tab(id, window, cx);
    }

    /// 「保存并关闭」：先切到目标标签（非激活也保留其编辑态），保存成功后关闭。
    fn save_and_close_confirm(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(id) = self.close_confirm else {
            return;
        };
        if self.saving {
            return;
        }
        if self.active_tab != Some(id) {
            self.activate_tab(id, window, cx);
        }
        if self.active_tab != Some(id) {
            self.close_confirm = None;
            cx.notify();
            return;
        }
        self.save_edits_then(window, cx, Some(id));
    }

    fn clear_workspace(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.doc = None;
        self.form_fields.clear();
        self.form_inputs.clear();
        self.form_selects.clear();
        self.form_checks.clear();
        self.form_initial.clear();
        self.overlays.clear();
        self.selected_overlay = None;
        self.overlay_seq = 0;
        self.overlay_mode = OverlayMode::Select;
        self.page_index = 0;
        self.zoom = 1.0;
        self.clear_page_cache();
        self.viewer_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.error = None;
        self.status = None;
        self.overlay_text
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.overlay_edit
            .update(cx, |input, cx| input.set_value("", window, cx));
    }

    /// 打开内存字节生成的新标签（提取/合并产物；无路径，保存走另存为）。
    fn open_bytes_tab(
        &mut self,
        title: String,
        bytes: Vec<u8>,
        success_status: Option<String>,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let parse_bytes = Arc::new(bytes);
        self.export_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let doc = std::panic::catch_unwind(|| pdf::load_pdf(&parse_bytes))
                        .map_err(|_| "PDF parser panicked".to_string())??;
                    let fields = pdf_form::extract_fields(&parse_bytes).unwrap_or_default();
                    let bytes_len = parse_bytes.len();
                    Ok::<_, String>(LoadedPdf {
                        path: None,
                        bytes: parse_bytes,
                        bytes_len,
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
                    Ok(loaded) => {
                        view.add_loaded_tab(title, loaded, window, cx);
                        if let Some(status) = success_status {
                            view.status = Some(status);
                        }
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

    /// 合并全部标签（按 Tab 顺序）为新内存标签。
    fn merge_all_tabs(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.saving || self.merge_busy {
            return;
        }
        if self.tabs.len() < 2 {
            self.status = Some(i18n::t(self.lang, "tools.pdf_editor.merge_need_two").to_string());
            cx.notify();
            return;
        }
        let mut documents = Vec::with_capacity(self.tabs.len());
        for tab in &self.tabs {
            if self.active_tab == Some(tab.id) {
                if let Some(doc) = self.doc.as_ref() {
                    documents.push(doc.bytes.as_ref().clone());
                }
            } else if let Some(state) = tab.state.as_ref() {
                documents.push(state.doc.bytes.as_ref().clone());
            }
        }
        let count = documents.len();
        if count < 2 {
            self.status = Some(i18n::t(self.lang, "tools.pdf_editor.merge_need_two").to_string());
            cx.notify();
            return;
        }
        self.merge_busy = true;
        self.error = None;
        self.export_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move { pdf_edit::merge_documents(&documents) })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                view.merge_busy = false;
                match result {
                    Ok(bytes) => {
                        let title = i18n::t(view.lang, "tools.pdf_editor.merge_title").to_string();
                        let status = i18n::t_with(
                            view.lang,
                            "tools.pdf_editor.merge_done",
                            &[("count", &count.to_string())],
                        );
                        view.open_bytes_tab(title, bytes, Some(status), window, cx);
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
        cx.notify();
    }

    fn apply_doc(&mut self, loaded: LoadedPdf, window: &mut Window, cx: &mut Context<ToolView>) {
        self.doc = Some(loaded);
        if let Some(doc) = self.doc.as_ref() {
            self.form_fields.clone_from(&doc.fields);
        }
        self.rebuild_form_widgets_with_values(window, cx, None);
        self.page_index = 0;
        self.zoom = 1.0;
        self.clear_page_cache();
        self.viewer_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.overlays.clear();
        self.overlay_seq = 0;
        self.overlay_mode = OverlayMode::Select;
        self.selected_overlay = None;
        self.error = None;
        self.status = None;
        self.overlay_text
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.overlay_edit
            .update(cx, |input, cx| input.set_value("", window, cx));
        if let Some(id) = self.active_tab
            && let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id)
        {
            tab.state = None;
            tab.dirty = false;
            tab.path = self.doc.as_ref().and_then(|doc| doc.path.clone());
        }
        self.show_page(0, window, cx);
        cx.notify();
    }

    /// 按当前表单域重建输入控件与初始值。
    #[cfg(test)]
    fn rebuild_form_widgets(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.rebuild_form_widgets_with_values(window, cx, None);
    }

    /// 按当前表单域重建输入控件；`saved` 给出时恢复标签切换前的值。
    fn rebuild_form_widgets_with_values(
        &mut self,
        window: &mut Window,
        cx: &mut Context<ToolView>,
        saved: Option<&BTreeMap<String, String>>,
    ) {
        self.form_inputs.clear();
        self.form_selects.clear();
        self.form_checks.clear();
        self.form_initial = pdf_form::initial_values(&self.form_fields);
        for field in &self.form_fields {
            let value = saved
                .and_then(|values| values.get(&field.name).cloned())
                .or_else(|| self.form_initial.get(&field.name).cloned())
                .unwrap_or_else(|| field.value.clone());
            match field.kind {
                FieldKind::Text => {
                    let input = cx.new(|cx| InputState::new(window, cx));
                    input.update(cx, |state, cx| {
                        state.set_value(value.clone(), window, cx);
                    });
                    self.form_inputs.insert(field.name.clone(), input);
                }
                FieldKind::Checkbox => {
                    self.form_checks.insert(field.name.clone(), value == "true");
                }
                FieldKind::Radio | FieldKind::Dropdown | FieldKind::OptionList
                    if !field.options.is_empty() =>
                {
                    let selected = field
                        .options
                        .iter()
                        .position(|option| *option == value)
                        .or_else(|| field.options.iter().position(|option| *option == field.value))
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

    /// 清空页位图缓存并推进渲染代次（缩放 / 换文档 / 切标签时调用）。
    fn clear_page_cache(&mut self) {
        self.page_images.clear();
        self.pending_pages.clear();
        self.page_bounds.borrow_mut().clear();
        self.render_seq = self.render_seq.wrapping_add(1);
    }

    /// 连续页布局：`(槽宽, 每页高度, 每页顶偏移, 内容总高)`。
    fn page_layout(&self, doc: &LoadedPdf) -> (f32, Vec<f32>, Vec<f32>, f32) {
        let count = doc.doc.page_count;
        let width = (PAGE_BASE_WIDTH * self.zoom).max(80.0);
        let mut heights = Vec::with_capacity(count);
        let mut tops = Vec::with_capacity(count);
        let mut y = PAGE_PADDING;
        for index in 0..count {
            let (page_width, page_height) = doc
                .doc
                .page_sizes
                .get(index)
                .copied()
                .unwrap_or((595., 842.));
            let ratio = if page_width > 0.0 {
                page_height / page_width
            } else {
                1.414
            };
            let height = (width * ratio).max(80.0);
            tops.push(y);
            heights.push(height);
            y += height + PAGE_GAP;
        }
        let total = if count == 0 {
            0.0
        } else {
            (y - PAGE_GAP + PAGE_PADDING).max(0.0)
        };
        (width, heights, tops, total)
    }

    /// 视口可见页范围（含 ±1 屏预载；屏幕外页不建立绘制节点）。
    fn visible_page_range(&self, tops: &[f32], heights: &[f32]) -> (usize, usize) {
        let count = tops.len();
        if count == 0 {
            return (0, 0);
        }
        let viewport = self.viewer_scroll.bounds().size.height.as_f32();
        let viewport = if viewport > 1.0 { viewport } else { 900.0 };
        let offset = (-self.viewer_scroll.offset().y.as_f32()).max(0.0);
        let top = (offset - viewport).max(0.0);
        let bottom = f32::mul_add(viewport, 2.0, offset);
        let mut start = count;
        let mut end = 0;
        for index in 0..count {
            let page_top = tops[index];
            let page_bottom = page_top + heights[index];
            if page_bottom < top {
                continue;
            }
            if page_top > bottom {
                break;
            }
            start = start.min(index);
            end = end.max(index + 1);
        }
        if start >= end {
            let current = self.page_index.min(count - 1);
            return (current, current + 1);
        }
        (start, end)
    }

    /// 滚动后更新当前页（视口中线落在哪页）、页文本与虚拟化窗口。
    fn handle_viewer_scroll(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let (_, heights, tops, _) = self.page_layout(doc);
        let viewport = self.viewer_scroll.bounds().size.height.as_f32();
        let offset = (-self.viewer_scroll.offset().y.as_f32()).max(0.0);
        let center = offset + viewport.max(1.0) / 2.0;
        let mut current = self.page_index;
        for (index, top) in tops.iter().enumerate() {
            if center >= *top && center < top + heights[index] {
                current = index;
                break;
            }
        }
        if current != self.page_index {
            self.page_index = current;
            let text = self.page_text(current);
            self.page_text
                .update(cx, |state, cx| state.set_value(text, window, cx));
        }
        self.ensure_pages_rendered(window, cx);
        self.evict_offscreen_pages();
        cx.notify();
    }

    /// 只保留可见窗口内的页位图，滚出视口的位图释放内存。
    fn evict_offscreen_pages(&mut self) {
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let (_, heights, tops, _) = self.page_layout(doc);
        let (start, end) = self.visible_page_range(&tops, &heights);
        let stale: Vec<usize> = self
            .page_images
            .keys()
            .copied()
            .filter(|index| *index < start || *index >= end)
            .collect();
        for index in stale {
            self.page_images.remove(&index);
        }
    }

    /// 后台栅格化可见页；缩放/换文档后旧任务结果按代次丢弃。
    fn ensure_pages_rendered(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let (_, heights, tops, _) = self.page_layout(doc);
        let (start, end) = self.visible_page_range(&tops, &heights);
        let bytes = doc.bytes.clone();
        let seq = self.render_seq;
        let scale = f32::mul_add(self.zoom, 1.5, 0.0).clamp(0.75, 3.0);
        for index in start..end {
            if self.page_images.contains_key(&index) || self.pending_pages.contains(&index) {
                continue;
            }
            self.pending_pages.insert(index);
            let bytes = bytes.clone();
            cx.spawn_in(window, async move |this, async_cx| {
                let result = async_cx
                    .background_executor()
                    .spawn(async move {
                        pdf_render::render_page_png(bytes.as_ref(), index, scale)
                    })
                    .await;
                let _ = this.update_in(async_cx, |this, _window, cx| {
                    let Some(view) = this.pdf_mut() else {
                        return;
                    };
                    if view.render_seq != seq {
                        return;
                    }
                    view.pending_pages.remove(&index);
                    match result {
                        Ok(png) => {
                            if let Some(image) = render_image(&png) {
                                view.page_images.insert(index, image);
                            }
                        }
                        Err(error) => {
                            view.status = Some(error);
                        }
                    }
                    view.evict_offscreen_pages();
                    cx.notify();
                });
            })
            .detach();
        }
    }

    fn show_page(&mut self, index: usize, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        if index >= doc.doc.page_count {
            return;
        }
        self.page_index = index;
        let text = self.page_text(index);
        self.page_text
            .update(cx, |state, cx| state.set_value(text, window, cx));
        self.ensure_pages_rendered(window, cx);
        cx.notify();
    }

    /// 调整缩放并重渲染可见页；按钮与 Ctrl/Cmd+滚轮共用。
    fn adjust_zoom(&mut self, direction: i8, window: &mut Window, cx: &mut Context<ToolView>) {
        let next = zoom_by_step(self.zoom, direction);
        if (next - self.zoom).abs() < f32::EPSILON {
            return;
        }
        self.zoom = next;
        self.clear_page_cache();
        self.ensure_pages_rendered(window, cx);
        cx.notify();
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
        let stem = doc
            .path
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(
                || "document".to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            );
        let folder = rfd::FileDialog::new().pick_folder();
        let Some(folder) = folder else {
            return;
        };
        let bytes = doc.bytes.clone();
        self.error = None;
        self.export_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let rendered =
                        pdf_render::render_pages(bytes.as_ref(), &pages, scale, format)?;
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

    /// 按页码范围提取页为新 PDF，产物以无路径新标签承载（原标签不动）。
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
        let source = doc.bytes.clone();
        let stem = doc
            .path
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(
                || "document".to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            );
        let title = format!("{stem}-{}.pdf", format_page_list(&pages));
        let selected_count = pages.len();
        self.export_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    pdf_edit::extract_pages(source.as_ref(), &pages)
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
                            &[("pages", &selected_count.to_string())],
                        );
                        view.open_bytes_tab(title, bytes, Some(status), window, cx);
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
        let current = doc.bytes.clone();
        let stem = doc
            .path
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(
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
                    documents.push(current.as_ref().clone());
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

    /// 在指定页 slot 上放置一条标注（坐标换算为页内归一化比例）。
    fn place_overlay(
        &mut self,
        page: usize,
        position: gpui::Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.test_clicks += 1;
        let Some(kind) = self.overlay_mode.kind() else {
            return;
        };
        let Some(bounds) = self.page_bounds.borrow().get(&page).copied() else {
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
                u32::try_from(page + 1).unwrap_or(u32::MAX),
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

    /// 保存当前标签的标注与表单：有路径覆盖写回，无路径走另存为。
    fn save_edits(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.save_edits_then(window, cx, None);
    }

    /// 保存；`close_after` 给出时保存成功后关闭该标签（「保存并关闭」）。
    #[allow(clippy::too_many_lines)] // 单条保存链路，拆分会割裂错误/状态回填顺序
    fn save_edits_then(
        &mut self,
        window: &mut Window,
        cx: &mut Context<ToolView>,
        close_after: Option<u64>,
    ) {
        if self.saving || self.merge_busy {
            return;
        }
        let Some(doc) = self.doc.as_ref() else {
            self.error = Some(i18n::t(self.lang, "tools.pdf_editor.no_doc").to_string());
            cx.notify();
            return;
        };
        let values = self.changed_form_values(cx);
        let form_dirty = !values.is_empty();
        if self.overlays.is_empty() && !form_dirty {
            self.pending_close_after_save = None;
            self.status = Some(i18n::t(self.lang, "tools.pdf_editor.no_overlays").to_string());
            cx.notify();
            return;
        }
        let source_path = doc.path.clone();
        let source = doc.bytes.clone();
        let tab_title = self
            .tabs
            .iter()
            .find(|tab| Some(tab.id) == self.active_tab)
            .map_or_else(|| "document.pdf".to_string(), |tab| tab.title.clone());
        let items = self.overlays.clone();
        let target_path = if let Some(path) = source_path {
            path
        } else {
            let Some(picked) = rfd::FileDialog::new()
                .add_filter("PDF", &["pdf"])
                .set_file_name(tab_title)
                .save_file()
            else {
                self.pending_close_after_save = None;
                return;
            };
            picked
        };
        let write_path = target_path.clone();
        self.saving = true;
        self.pending_close_after_save = close_after;
        self.error = None;
        self.save_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move {
                    let bytes = source.as_ref().clone();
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
                    std::fs::write(&write_path, &bytes).map_err(|error| error.to_string())?;
                    let doc = pdf::load_pdf(&bytes)?;
                    let fields = pdf_form::extract_fields(&bytes).unwrap_or_default();
                    Ok::<_, String>((
                        Arc::new(bytes),
                        doc,
                        fields,
                        form_errors,
                        overlay_errors,
                    ))
                })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.pdf_mut() else {
                    return;
                };
                view.saving = false;
                let pending_close = view.pending_close_after_save.take();
                match result {
                    Ok((bytes, doc, fields, form_errors, overlay_errors)) => {
                        let bytes_len = bytes.len();
                        view.doc = Some(LoadedPdf {
                            path: Some(target_path.clone()),
                            bytes,
                            bytes_len,
                            doc,
                            fields,
                        });
                        if let Some(doc) = view.doc.as_ref() {
                            view.form_fields.clone_from(&doc.fields);
                        }
                        view.rebuild_form_widgets_with_values(window, cx, None);
                        if let Some(id) = view.active_tab
                            && let Some(tab) = view.tabs.iter_mut().find(|tab| tab.id == id)
                        {
                            tab.path = Some(target_path);
                            tab.dirty = false;
                        }
                        view.overlays.clear();
                        view.overlay_seq = 0;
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
                        if let Some(id) = pending_close
                            && view.active_tab == Some(id)
                        {
                            view.close_tab(id, window, cx);
                        }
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
        cx.notify();
    }

    fn export_text(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            self.error = Some(i18n::t(self.lang, "tools.pdf_editor.no_doc").to_string());
            cx.notify();
            return;
        };
        let text = pdf::export_text(&doc.doc);
        let default_name = doc
            .path
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(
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

    /// 多文档标签栏（28px）：文件图标、标题、dirty 圆点/关闭、合并全部、打开。
    #[allow(clippy::too_many_lines)] // 单一标签栏视图树
    fn tab_bar(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let mut scroll = div()
            .id("pdf-doc-tabs-scroll")
            .track_scroll(&self.tabs_scroll)
            .role(gpui::Role::TabList)
            .aria_label(i18n::t(lang, "tools.pdf_editor.tabs_aria"))
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .items_stretch()
            .overflow_x_scroll();
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| Some(tab.id) == self.active_tab)
        {
            if self.tab_scroll_target.get() != self.active_tab {
                self.tabs_scroll.scroll_to_item(index);
                self.tab_scroll_target.set(self.active_tab);
            }
        } else {
            self.tab_scroll_target.set(None);
        }
        for (index, tab) in self.tabs.iter().enumerate() {
            let active = self.active_tab == Some(tab.id);
            let dirty = self.tab_dirty(tab.id, cx);
            let tab_id = tab.id;
            let close_id = tab.id;
            let title = tab.title.clone();
            let close_label =
                i18n::t_with(lang, "tools.pdf_editor.close_tab_aria", &[("title", &title)]);
            let focus = self.tab_focus_handle(tab.id, false, cx);
            let close_focus = self.tab_focus_handle(tab.id, true, cx);
            let click_focus = focus.clone();
            let tooltip_title = title.clone();
            let group = gpui::SharedString::from(format!("pdf-tab-{}", tab.id));
            let dot_group = group.clone();
            let close_group = group.clone();
            let mut item = div()
                .id(gpui::SharedString::from(format!("pdf-doc-tab-{index}")))
                .test_support()
                .role(gpui::Role::Tab)
                .aria_selected(active)
                .aria_label(title.clone())
                .group(group)
                .relative()
                .flex()
                .flex_shrink_0()
                .items_center()
                .gap(px(6.))
                .min_w(px(120.))
                .max_w(px(208.))
                .h_full()
                .px(px(12.))
                .border_r_1()
                .border_color(theme.border)
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(if active {
                    theme.foreground
                } else {
                    theme.muted_foreground
                })
                .when(active, |this| this.bg(theme.popover))
                .when(!active, |this| {
                    this.bg(theme.background)
                        .hover(move |style| style.bg(theme.accent))
                })
                .cursor_pointer()
                .track_focus(&focus)
                .on_key_down(cx.listener(
                    move |this: &mut ToolView, event: &gpui::KeyDownEvent, window, cx| {
                        if crate::ui::interaction::handle_tab(event, window, cx) {
                            return;
                        }
                        if crate::ui::interaction::is_activate_key(event) {
                            cx.stop_propagation();
                            if let Some(view) = this.pdf_mut() {
                                view.activate_tab(tab_id, window, cx);
                            }
                        }
                    },
                ))
                .on_mouse_down(
                    MouseButton::Middle,
                    cx.listener(move |this: &mut ToolView, _, window, cx| {
                        cx.stop_propagation();
                        if let Some(view) = this.pdf_mut() {
                            view.request_close_tab(close_id, window, cx);
                        }
                    }),
                )
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    window.focus(&click_focus, cx);
                    if let Some(view) = this.pdf_mut() {
                        view.activate_tab(tab_id, window, cx);
                    }
                }))
                .tooltip(move |window, cx| {
                    crate::ui::tooltip(tooltip_title.clone()).build(window, cx)
                })
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path("file-text"))
                        .size(px(14.))
                        .text_color(if active {
                            theme.primary
                        } else {
                            theme.muted_foreground.opacity(0.7)
                        }),
                )
                .child(div().min_w_0().flex_1().truncate().child(title))
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .size(px(16.))
                        .when(dirty, |this| {
                            this.child(
                                div()
                                    .id(gpui::SharedString::from(format!(
                                        "pdf-doc-tab-dirty-{index}"
                                    )))
                                    .test_support()
                                    .size(px(8.))
                                    .rounded_full()
                                    .bg(theme.primary)
                                    .group_hover(dot_group, |style| style.opacity(0.0)),
                            )
                        })
                        .child(
                            div()
                                .id(gpui::SharedString::from(format!(
                                    "pdf-doc-tab-close-{index}"
                                )))
                                .test_support()
                                .role(gpui::Role::Button)
                                .aria_label(close_label)
                                .absolute()
                                .size(px(16.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(px(6.))
                                .text_color(theme.muted_foreground)
                                .opacity(0.0)
                                .group_hover(close_group, |style| style.opacity(1.0))
                                .track_focus(&close_focus)
                                .when(close_focus.is_focused(window), |this| {
                                    this.opacity(1.0).border_1().border_color(theme.primary)
                                })
                                .on_key_down(cx.listener(
                                    move |this: &mut ToolView,
                                          event: &gpui::KeyDownEvent,
                                          window,
                                          cx| {
                                        if crate::ui::interaction::handle_tab(event, window, cx) {
                                            return;
                                        }
                                        if crate::ui::interaction::is_activate_key(event) {
                                            cx.stop_propagation();
                                            if let Some(view) = this.pdf_mut() {
                                                view.request_close_tab(close_id, window, cx);
                                            }
                                        }
                                    },
                                ))
                                .hover(move |style| {
                                    style.bg(theme.danger).text_color(theme.danger_foreground)
                                })
                                .on_click(cx.listener(
                                    move |this: &mut ToolView, _, window, cx| {
                                        cx.stop_propagation();
                                        if let Some(view) = this.pdf_mut() {
                                            view.request_close_tab(close_id, window, cx);
                                        }
                                    },
                                ))
                                .child(
                                    Icon::empty()
                                        .path(crate::ui::icon_path("x"))
                                        .size(px(12.)),
                                ),
                        ),
                );
            if active {
                item = item.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(px(3.))
                        .bg(theme.primary),
                );
            }
            item = item.when(focus.is_focused(window), |this| {
                this.child(crate::ui::interaction::focus_ring_inside(
                    theme.primary.opacity(0.6),
                    0.0,
                ))
            });
            scroll = scroll.child(item);
        }
        let merge_disabled = self.tabs.len() < 2 || self.merge_busy;
        let labeled = self.tabs.is_empty();
        let merge_button = tab_icon_button(
            "pdf-merge-all",
            "combine",
            i18n::t(lang, "tools.pdf_editor.merge"),
            merge_disabled,
            labeled,
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.pdf_mut() {
                    view.merge_all_tabs(window, cx);
                }
            }),
        );
        let open_button = tab_icon_button(
            "pdf-open-more",
            "folder-open",
            i18n::t(lang, "tools.pdf_editor.open"),
            false,
            labeled,
            cx,
            cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.pdf_mut() {
                    view.pick_file(window, cx);
                }
            }),
        );
        div()
            .id("pdf-doc-tabs")
            .test_support()
            .flex()
            .flex_shrink_0()
            .h(px(28.))
            .items_stretch()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(scroll)
            .child(merge_button)
            .child(open_button)
            .into_any_element()
    }

    /// 脏标签关闭确认浮层：取消 / 不保存关闭 / 保存并关闭。
    #[allow(clippy::too_many_lines)] // 单一浮层视图树
    fn close_confirm_overlay(&self, lang: Lang, cx: &Context<ToolView>) -> Option<AnyElement> {
        let id = self.close_confirm?;
        let tab = self.tabs.iter().find(|tab| tab.id == id)?;
        let theme = cx.theme();
        let title = i18n::t_with(
            lang,
            "tools.pdf_editor.close_confirm_title",
            &[("title", &tab.title)],
        );
        let saving = self.saving;
        let hover_bg = theme.accent;
        let tint_del = theme.danger.opacity(0.1);
        let ink_del = theme.danger;
        let fill_ok = theme.primary;
        let ink_ok = theme.primary_foreground;
        Some(
            div()
                .id("pdf-close-confirm-layer")
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .child(
                    div()
                        .id("pdf-close-confirm-backdrop")
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this: &mut ToolView, _, _, cx| {
                                if let Some(view) = this.pdf_mut() {
                                    view.cancel_close_confirm(cx);
                                }
                            }),
                        ),
                )
                .child(
                    div()
                        .id("pdf-doc-close-dialog")
                        .test_support()
                        .absolute()
                        .top(px(30.))
                        .right(px(8.))
                        .w(px(240.))
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .rounded(px(6.))
                        .border_1()
                        .border_color(theme.border)
                        .bg(theme.popover)
                        .shadow(crate::theme::palette_shadow())
                        .p(px(12.))
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .child(
                            div()
                                .text_size(gpui::rems(12.0 / 15.0))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(gpui::rems(12.0 / 15.0))
                                .text_color(theme.muted_foreground)
                                .child(i18n::t(lang, "tools.pdf_editor.close_confirm_desc")),
                        )
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap(px(4.))
                                .pt(px(6.))
                                .child(
                                    div()
                                        .id("pdf-doc-close-dialog-cancel")
                                        .test_support()
                                        .role(gpui::Role::Button)
                                        .flex()
                                        .h(px(28.))
                                        .items_center()
                                        .rounded(px(6.))
                                        .border_1()
                                        .border_color(theme.border)
                                        .px(px(10.))
                                        .text_size(gpui::rems(12.0 / 15.0))
                                        .text_color(theme.foreground)
                                        .cursor_pointer()
                                        .hover(move |style| style.bg(hover_bg))
                                        .on_click(cx.listener(
                                            |this: &mut ToolView, _, _, cx| {
                                                if let Some(view) = this.pdf_mut() {
                                                    view.cancel_close_confirm(cx);
                                                }
                                            },
                                        ))
                                        .child(i18n::t(lang, "tools.pdf_editor.cancel")),
                                )
                                .child(
                                    div()
                                        .id("pdf-doc-close-dialog-discard")
                                        .test_support()
                                        .role(gpui::Role::Button)
                                        .flex()
                                        .h(px(28.))
                                        .items_center()
                                        .rounded(px(6.))
                                        .px(px(10.))
                                        .text_size(gpui::rems(12.0 / 15.0))
                                        .text_color(ink_del)
                                        .when(!saving, |this| {
                                            this.cursor_pointer().hover(move |style| {
                                                style
                                                    .bg(tint_del)
                                                    .text_color(ink_del)
                                            })
                                        })
                                        .when(saving, |this| this.opacity(0.5))
                                        .on_click(cx.listener(
                                            move |this: &mut ToolView, _, window, cx| {
                                                if let Some(view) = this.pdf_mut() {
                                                    view.discard_close_confirm(window, cx);
                                                }
                                            },
                                        ))
                                        .child(i18n::t(
                                            lang,
                                            "tools.pdf_editor.unsaved_discard",
                                        )),
                                )
                                .child(
                                    div()
                                        .id("pdf-doc-close-dialog-save")
                                        .test_support()
                                        .role(gpui::Role::Button)
                                        .flex()
                                        .h(px(28.))
                                        .items_center()
                                        .rounded(px(6.))
                                        .bg(fill_ok)
                                        .px(px(10.))
                                        .text_size(gpui::rems(12.0 / 15.0))
                                        .text_color(ink_ok)
                                        .when(!saving, |this| {
                                            this.cursor_pointer().hover(move |style| {
                                                style.bg(fill_ok.opacity(0.9))
                                            })
                                        })
                                        .when(saving, |this| this.opacity(0.5))
                                        .on_click(cx.listener(
                                            move |this: &mut ToolView, _, window, cx| {
                                                if let Some(view) = this.pdf_mut() {
                                                    view.save_and_close_confirm(window, cx);
                                                }
                                            },
                                        ))
                                        .child(i18n::t(
                                            lang,
                                            "tools.pdf_editor.unsaved_save_close",
                                        )),
                                ),
                        ),
                )
                .into_any_element(),
        )
    }

    /// 渲染工具页。
    #[allow(clippy::too_many_lines, clippy::option_if_let_else)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let tab_bar = self.tab_bar(lang, window, cx);

        let body = if let Some(doc) = self.doc.as_ref() {
            let viewer = self.viewer(doc, lang, cx);
            let sidebar = self.sidebar(lang, cx);
            config::split_ratio(
                "pdf-split",
                config::viewport_size(window).0,
                68.0,
                viewer,
                sidebar,
                cx,
            )
        } else {
            Self::empty_state(lang, cx)
        };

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
            .relative()
            .child(tab_bar);
        if let Some(error) = self.error.as_deref() {
            root = root.child(div().flex_shrink_0().child(config::error_banner(error, cx)));
        }
        if let Some(status) = self.status.as_deref() {
            root = root.child(
                div()
                    .flex_shrink_0()
                    .px(px(12.))
                    .py(px(4.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(status.to_string()),
            );
        }
        root = root.child(div().flex().flex_1().min_h_0().child(body));
        if let Some(overlay) = self.close_confirm_overlay(lang, cx) {
            root = root.child(overlay);
        }
        root.into_any_element()
    }

    /// 空态：图标、标题、描述与打开按钮（对齐 Tauri `EmptyState`）。
    fn empty_state(lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let open_label = i18n::t(lang, "tools.pdf_editor.open").to_string();
        div()
            .flex()
            .flex_1()
            .h_full()
            .w_full()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(16.))
            .p(px(32.))
            .child(
                Icon::empty()
                    .path(crate::ui::icon_path("file-text"))
                    .size(px(48.))
                    .text_color(theme.muted_foreground),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.))
                    .child(
                        div()
                            .text_size(gpui::rems(14.0 / 15.0))
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(theme.foreground)
                            .child(i18n::t(lang, "tools.pdf_editor.empty_title")),
                    )
                    .child(
                        div()
                            .max_w(px(420.))
                            .text_center()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(i18n::t(lang, "tools.pdf_editor.empty_desc")),
                    ),
            )
            .child(
                div()
                    .id("pdf-open-first")
                    .test_support()
                    .child(
                        Button::new("pdf-open-first-button")
                            .small()
                            .outline()
                            .icon(
                                Icon::empty()
                                    .path(crate::ui::icon_path("folder-open"))
                                    .size(px(14.)),
                            )
                            .label(open_label)
                            .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                                if let Some(view) = this.pdf_mut() {
                                    view.pick_file(window, cx);
                                }
                            })),
                    ),
            )
            .into_any_element()
    }

    /// 左侧渲染视图：顶部工具条 + 可连续滚动的多页虚拟化视口。
    #[allow(clippy::too_many_lines)]
    fn viewer(&self, doc: &LoadedPdf, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let toolbar = self.viewer_toolbar(doc, lang, cx);
        let (slot_width, heights, tops, total_height) = self.page_layout(doc);
        let (start, end) = self.visible_page_range(&tops, &heights);
        let page_bounds = self.page_bounds.clone();
        let weak = cx.entity().downgrade();
        let mut slots = Vec::new();
        for index in start..end {
            let height = heights[index];
            let top = tops[index];
            let image = self.page_images.get(&index).cloned();
            let chips = self.overlay_chips(index, slot_width, height, lang, cx);
            let bounds_cell = page_bounds.clone();
            let active = index == self.page_index;
            let page_id = if active {
                SharedString::from("pdf-preview")
            } else {
                SharedString::from(format!("pdf-page-{index}"))
            };
            let page_box = div()
                .id(page_id)
                .test_support()
                .relative()
                .w(px(slot_width))
                .h(px(height))
                .flex_shrink_0()
                .border_1()
                .border_color(theme.border)
                .bg(gpui::white())
                .overflow_hidden()
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(
                        move |this: &mut ToolView,
                              event: &gpui::MouseDownEvent,
                              window,
                              cx| {
                            if let Some(view) = this.pdf_mut() {
                                view.place_overlay(index, event.position, window, cx);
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
                        move |rect, _, _| {
                            bounds_cell.borrow_mut().insert(index, rect);
                        },
                        |_, (), _, _| {},
                    )
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full(),
                )
                .children(chips);
            slots.push(
                div()
                    .id(SharedString::from(format!("pdf-page-slot-{index}")))
                    .test_support()
                    .absolute()
                    .top(px(top))
                    .left_0()
                    .right_0()
                    .flex()
                    .justify_center()
                    .child(page_box)
                    .into_any_element(),
            );
        }
        let content = div()
            .relative()
            .w_full()
            .min_w(px(PAGE_PADDING.mul_add(2.0, slot_width)))
            .h(px(total_height))
            .children(slots);
        let zoom_weak = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .h_full()
            .min_h_0()
            .w_full()
            .child(toolbar)
            .child(
                div()
                    .id("pdf-preview-scroll")
                    .test_support()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_scroll()
                    .track_scroll(&self.viewer_scroll)
                    .bg(theme.muted.opacity(0.35))
                    .on_scroll(move |event, window, cx| {
                        if event.modifiers.control || event.modifiers.platform {
                            let direction = scroll_zoom_direction(&event.delta);
                            let _ = zoom_weak.update(cx, |this, cx| {
                                if let Some(view) = this.pdf_mut() {
                                    view.adjust_zoom(direction, window, cx);
                                }
                            });
                            return;
                        }
                        let _ = weak.update(cx, |this, cx| {
                            if let Some(view) = this.pdf_mut() {
                                view.handle_viewer_scroll(window, cx);
                            }
                        });
                    })
                    .child(content),
            )
            .into_any_element()
    }

    /// 工具条：左侧模式分段 + 文本输入，右侧保存 / 页码（大小 · 当前/总页数）/ 缩放。
    #[allow(clippy::too_many_lines)]
    fn viewer_toolbar(&self, doc: &LoadedPdf, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let mode_ids = ["select", "text", "note", "highlight", "strike"];
        let mut tabs = div()
            .id("pdf-overlay-mode")
            .test_support()
            .role(gpui::Role::Group)
            .aria_label(i18n::t(lang, "tools.pdf_editor.mode_group_aria"))
            .flex()
            .flex_shrink_0()
            .items_center()
            .overflow_hidden()
            .rounded(px(6.))
            .border_1()
            .border_color(theme.border);
        for mode in OverlayMode::ALL {
            let selected = self.overlay_mode == mode;
            let label = i18n::t(lang, mode.label_key()).to_string();
            let id = mode_ids.get(mode.index()).copied().unwrap_or("select");
            tabs = tabs.child(
                div()
                    .id(SharedString::from(format!("pdf-mode-{id}")))
                    .test_support()
                    .role(gpui::Role::Button)
                    .aria_label(label.clone())
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .px(px(8.))
                    .py(px(2.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .cursor_pointer()
                    .text_color(if selected {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    })
                    .when(selected, |this| this.bg(theme.accent))
                    .hover({
                        let hover = theme.accent;
                        let foreground = theme.foreground;
                        move |style| style.bg(hover).text_color(foreground)
                    })
                    .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.pdf_mut() {
                            view.overlay_mode = mode;
                        }
                        cx.notify();
                    }))
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path(mode.icon()))
                            .size(px(14.)),
                    )
                    .child(label),
            );
        }
        let text_input =
            matches!(self.overlay_mode, OverlayMode::Text | OverlayMode::Note).then(|| {
                div()
                    .w(px(224.))
                    .child(Input::new(&self.overlay_text))
                    .into_any_element()
            });
        let size = human_bytes(doc.bytes_len as u64);
        let indicator = if doc.doc.page_count > 0 {
            format!(
                "{size} · {}/{}",
                self.page_index + 1,
                doc.doc.page_count
            )
        } else {
            format!("{size} · …")
        };
        let mut indicator_tip = i18n::t_with(
            lang,
            "tools.pdf_editor.file_meta_aria",
            &[("size", &size)],
        );
        if let Some(title) = doc.doc.info.title.as_deref().filter(|title| !title.is_empty()) {
            indicator_tip = format!("{indicator_tip} · {title}");
        }
        if let Some(author) = doc.doc.info.author.as_deref().filter(|author| !author.is_empty()) {
            indicator_tip = format!("{indicator_tip} · {author}");
        }
        let save_label = if doc.path.is_some() {
            i18n::t(lang, "tools.pdf_editor.save")
        } else {
            i18n::t(lang, "tools.pdf_editor.save_as")
        };
        let dirty = !self.overlays.is_empty() || self.form_dirty(cx);

        div()
            .flex()
            .flex_shrink_0()
            .flex_wrap()
            .items_center()
            .gap_x(px(8.))
            .gap_y(px(4.))
            .px(px(6.))
            .py(px(4.))
            .border_b_1()
            .border_color(theme.border)
            .child(tabs)
            .children(text_input)
            .child(div().flex_1())
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap(px(8.))
                    .child(
                        div()
                            .id("pdf-save")
                            .test_support()
                            .child(config::header_action_disabled(
                                "pdf-save-button",
                                save_label,
                                Some("save"),
                                !dirty || self.saving,
                                cx,
                                cx.listener(|this: &mut ToolView, _, window, cx| {
                                    if let Some(view) = this.pdf_mut() {
                                        view.save_edits(window, cx);
                                    }
                                }),
                            )),
                    )
                    .child(
                        div()
                            .id("pdf-page-indicator")
                            .test_support()
                            .whitespace_nowrap()
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .tooltip(move |window, cx| {
                                crate::ui::tooltip(indicator_tip.clone()).build(window, cx)
                            })
                            .child(indicator),
                    )
                    .child(self.zoom_controls(lang, cx)),
            )
            .into_any_element()
    }

    /// 缩放控件：缩小 / 百分比 / 放大（26px 图标按钮，与 Tauri 同序）。
    fn zoom_controls(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let has_doc = self.doc.is_some();
        div()
            .flex()
            .flex_shrink_0()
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
                    .text_size(gpui::rems(12.0 / 15.0))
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

    /// 右侧栏：表单字段、标注对象、页面操作三个分区，整栏纵向滚动。
    fn sidebar(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        div()
            .id("pdf-sidebar")
            .test_support()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .overflow_y_scroll()
            .bg(theme.background)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(16.))
                    .p(px(12.))
                    .child(self.form_list(lang, cx))
                    .child(self.overlay_list(lang, cx))
                    .child(self.pages_section(lang, cx)),
            )
            .into_any_element()
    }

    /// 分区标题行：图标 + 标题 + 可选计数徽标。
    fn section_heading(
        icon: &'static str,
        title: String,
        count: Option<String>,
        cx: &Context<ToolView>,
    ) -> AnyElement {
        let theme = cx.theme();
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .text_size(gpui::rems(12.0 / 15.0))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme.muted_foreground)
            .child(
                Icon::empty()
                    .path(crate::ui::icon_path(icon))
                    .size(px(14.)),
            )
            .child(title)
            .children(count.map(|count| {
                div()
                    .font_weight(gpui::FontWeight::NORMAL)
                    .child(count)
                    .into_any_element()
            }))
            .into_any_element()
    }

    /// 页面操作：页码范围、提取为新 PDF、导出图片；保留复制本页/导出全文动作。
    #[allow(clippy::too_many_lines)]
    fn pages_section(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let page_count = self.doc.as_ref().map_or(0, |doc| doc.doc.page_count);
        let count = (page_count > 0).then(|| format!("({page_count}P)"));
        let can_ops = self.doc.is_some();
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(Self::section_heading(
                "file-output",
                i18n::t(lang, "tools.pdf_editor.pages_section").to_string(),
                count,
                cx,
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .h(px(28.))
                            .child(Input::new(&self.page_range)),
                    )
                    .child(
                        div()
                            .id("pdf-extract-pages")
                            .test_support()
                            .child(
                                Button::new("pdf-extract-pages-button")
                                    .small()
                                    .outline()
                                    .w_full()
                                    .icon(
                                        Icon::empty()
                                            .path(crate::ui::icon_path("file-text"))
                                            .size(px(14.)),
                                    )
                                    .label(i18n::t(lang, "tools.pdf_editor.pages_extract"))
                                    .on_click(cx.listener(
                                        |this: &mut ToolView, _, window, cx| {
                                            if let Some(view) = this.pdf_mut() {
                                                view.extract_range(window, cx);
                                            }
                                        },
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .id("pdf-merge-files")
                            .test_support()
                            .child(
                                Button::new("pdf-merge-files-button")
                                    .small()
                                    .outline()
                                    .w_full()
                                    .icon(
                                        Icon::empty()
                                            .path(crate::ui::icon_path("combine"))
                                            .size(px(14.)),
                                    )
                                    .label(i18n::t(lang, "tools.pdf_editor.merge_files"))
                                    .on_click(cx.listener(
                                        |this: &mut ToolView, _, window, cx| {
                                            if let Some(view) = this.pdf_mut() {
                                                view.merge_files(window, cx);
                                            }
                                        },
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .pt(px(4.))
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(
                                Icon::empty()
                                    .path(crate::ui::icon_path("images"))
                                    .size(px(14.)),
                            )
                            .child(
                                div()
                                    .pl(px(2.))
                                    .child(i18n::t(lang, "tools.pdf_editor.pages_to_images")),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .w(px(80.))
                                    .child(Select::new(&self.page_image_format).small()),
                            )
                            .child(
                                div()
                                    .w(px(80.))
                                    .child(Select::new(&self.page_image_scale).small()),
                            )
                            .child(div().flex_1())
                            .child(
                                div()
                                    .id("pdf-export-images")
                                    .test_support()
                                    .child(
                                        Button::new("pdf-export-images-button")
                                            .small()
                                            .outline()
                                            .icon(
                                                Icon::empty()
                                                    .path(crate::ui::icon_path("download"))
                                                    .size(px(14.)),
                                            )
                                            .label(i18n::t(
                                                lang,
                                                "tools.pdf_editor.pages_export_images",
                                            ))
                                            .on_click(cx.listener(
                                                |this: &mut ToolView, _, window, cx| {
                                                    if let Some(view) = this.pdf_mut() {
                                                        view.export_pages_as_images(window, cx);
                                                    }
                                                },
                                            )),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .id("pdf-copy")
                                    .test_support()
                                    .child(config::header_action(
                                        "pdf-copy-button",
                                        i18n::t(lang, "tools.pdf_editor.copy_page"),
                                        Some("copy"),
                                        cx,
                                        cx.listener(|this: &mut ToolView, _, _, cx| {
                                            if let Some(view) = this.pdf_mut() {
                                                view.copy_page(cx);
                                            }
                                        }),
                                    )),
                            )
                            .child(
                                div()
                                    .id("pdf-export")
                                    .test_support()
                                    .child(config::header_action(
                                        "pdf-export-button",
                                        i18n::t(lang, "tools.pdf_editor.export_text"),
                                        Some("download"),
                                        cx,
                                        cx.listener(|this: &mut ToolView, _, window, cx| {
                                            if let Some(view) = this.pdf_mut() {
                                                view.export_text(window, cx);
                                            }
                                        }),
                                    )),
                            ),
                    ),
            )
            .when(!can_ops, |this| this) // 文档不存在时工具条整体在空态分支不渲染
            .into_any_element()
    }

    /// 当前页的标注 chip（高亮/删除线为半透明色块，文本/便签为彩色标签）。
    #[allow(clippy::too_many_lines)]
    fn overlay_chips(
        &self,
        page_index: usize,
        width: f32,
        height: f32,
        lang: Lang,
        cx: &Context<ToolView>,
    ) -> Vec<AnyElement> {
        let theme = cx.theme();
        let page = u32::try_from(page_index + 1).unwrap_or(u32::MAX);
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
    #[allow(clippy::too_many_lines)]
    fn overlay_list(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let count = (!self.overlays.is_empty()).then(|| format!("({})", self.overlays.len()));
        let mut section = div().flex().flex_col().gap(px(8.)).child(Self::section_heading(
            "message-square",
            i18n::t(lang, "tools.pdf_editor.overlay_section").to_string(),
            count,
            cx,
        ));
        if self.overlays.is_empty() {
            return section
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.pdf_editor.no_overlays")),
                )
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
                    .rounded(px(6.))
                    .border_1()
                    .border_color(if selected {
                        theme.primary
                    } else {
                        theme.border
                    })
                    .when(selected, |this| this.bg(theme.accent))
                    .px(px(8.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(if selected {
                        theme.accent_foreground
                    } else {
                        theme.foreground
                    })
                    .cursor_pointer()
                    .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.pdf_mut() {
                            view.select_overlay(select_id.clone(), window, cx);
                        }
                    }))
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
                                cx.listener(move |this: &mut ToolView, _, window, cx| {
                                    cx.stop_propagation();
                                    if let Some(view) = this.pdf_mut() {
                                        view.remove_overlay(&remove_id, window, cx);
                                    }
                                }),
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
        section = section.child(div().flex().flex_col().gap(px(4.)).children(rows));
        let selected_is_text = self.selected_overlay.as_deref().is_some_and(|id| {
            self.overlays.iter().any(|item| {
                item.id == id && matches!(item.kind, OverlayKind::Text | OverlayKind::Note)
            })
        });
        if selected_is_text {
            section = section.child(
                div()
                    .min_h(px(64.))
                    .child(Input::new(&self.overlay_edit)),
            );
        }
        section.into_any_element()
    }

    /// 表单字段分区：文本 / 复选 / 单选 / 下拉 / 选项列表；只读域仅展示值。
    #[allow(clippy::too_many_lines)]
    fn form_list(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let count =
            (!self.form_fields.is_empty()).then(|| format!("({})", self.form_fields.len()));
        let section = div().flex().flex_col().gap(px(8.)).child(Self::section_heading(
            "sigma",
            i18n::t(lang, "tools.pdf_editor.form_section").to_string(),
            count,
            cx,
        ));
        if self.form_fields.is_empty() {
            return section
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.pdf_editor.no_form")),
                )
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
                    .text_size(gpui::rems(12.0 / 15.0))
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
                        .text_size(gpui::rems(12.0 / 15.0))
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
                            .on_click(cx.listener(move |this: &mut ToolView, checked: &bool, _, cx| {
                                if let Some(view) = this.pdf_mut() {
                                    view.form_checks.insert(name.clone(), *checked);
                                }
                                cx.notify();
                            }))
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
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(theme.muted_foreground)
                            .child(field.label.clone()),
                    )
                    .child(div().flex_1().min_w_0().child(control))
                    .into_any_element(),
            );
        }
        section
            .child(div().flex().flex_col().gap(px(2.)).children(rows))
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
        .rounded(px(6.))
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
            .hover(move |style| style.bg(hover_bg))
            .active(move |style| style.bg(press_bg))
            .on_click(on_click);
    }

    button.into_any_element()
}

/// 标签栏右端的 28px 动作按钮（合并全部 / 打开）。
///
/// 有文档时保持 Tauri 同款纯图标；空态（无标签）时附带文字标签，
/// 让无可参照标签页的工具栏按钮保持可读。
fn tab_icon_button(
    id: &'static str,
    icon: &'static str,
    label: impl Into<gpui::SharedString>,
    disabled: bool,
    labeled: bool,
    cx: &gpui::App,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let hover_bg = theme.accent;
    let label = label.into();
    let tooltip_label = label.clone();
    let mut button = div()
        .id(id)
        .test_support()
        .role(gpui::Role::Button)
        .aria_label(label.clone())
        .flex()
        .h(px(28.))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .text_color(muted);
    if labeled {
        button = button
            .gap(px(4.))
            .px(px(8.))
            .text_size(gpui::rems(12.0 / 15.0))
            .child(
                Icon::empty()
                    .path(crate::ui::icon_path(icon))
                    .size(px(14.))
                    .text_color(muted),
            )
            .child(label);
    } else {
        button = button.size(px(28.)).child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(14.))
                .text_color(muted),
        );
    }
    if disabled {
        button = button.opacity(0.5);
    } else {
        button = button
            .cursor_pointer()
            .hover(move |style| style.bg(hover_bg))
            .on_click(on_click);
    }
    button
        .tooltip(move |window, cx| crate::ui::tooltip(tooltip_label.clone()).build(window, cx))
        .into_any_element()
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

fn load_error_text(lang: Lang, error: &PdfLoadError) -> String {
    match error {
        PdfLoadError::TooLarge(size) => i18n::t_with(
            lang,
            "tools.pdf_editor.err_file_too_large",
            &[
                ("size", &human_bytes(*size)),
                ("max", &human_bytes(pdf::MAX_PDF_BYTES)),
            ],
        ),
        PdfLoadError::Message(message) if message == "encrypted" => {
            i18n::t(lang, "tools.pdf_editor.encrypted").to_string()
        }
        PdfLoadError::Message(message) => {
            i18n::t_with(lang, "tools.pdf_editor.load_error", &[("message", message)])
        }
    }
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
        // 20 次 1.25 步进后回到上界/下界，数值是精确两位小数。
        let zoom = (0..5).fold(1.0, |zoom, _| zoom_by_step(zoom, 1));
        assert!((zoom - 2.25).abs() < f32::EPSILON, "zoom={zoom}");
    }

    #[test]
    fn load_error_text_localizes_too_large_and_encrypted() {
        let zh = super::load_error_text(
            crate::i18n::Lang::ZhCn,
            &super::PdfLoadError::TooLarge(120 * 1024 * 1024),
        );
        assert!(zh.contains("120 MB"), "zh={zh}");
        assert!(zh.contains("100 MB"), "zh={zh}");

        let encrypted = super::load_error_text(
            crate::i18n::Lang::EnUs,
            &super::PdfLoadError::Message("encrypted".to_string()),
        );
        assert!(
            encrypted.to_lowercase().contains("password")
                || encrypted.to_lowercase().contains("encrypted"),
            "en={encrypted}"
        );
    }

    #[test]
    fn pdf_size_limit_matches_tauri_contract() {
        assert_eq!(super::pdf::MAX_PDF_BYTES, 100 * 1024 * 1024);
    }
}
