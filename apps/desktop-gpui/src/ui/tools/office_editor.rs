//! Office 阅读器（GPUI）：多文档标签（同路径复用刷新、关闭激活相邻、每文档编辑态）
//! + 解析视图（Word 版式还原 / 接头表列宽合并单元格）。
//!
//! xlsx 以表格展示，单元格可编辑并导出为 xlsx（截断的大表保持只读），docx
//! 按 `logic::office_layout` 还原标题/对齐/缩进/间距/字符样式/表格跨列底纹/嵌入图片，
//! 同时保留逐段编辑另存 DOCX；pptx 提取文本大纲；旧格式显示转换指引。

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::component::{ActiveTheme, Icon};
use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::scroll::ScrollableElement as _;
use gpui::component::Sizable as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, Focusable as _, FontStyle, FontWeight, HighlightStyle,
    InteractiveElement, IntoElement, ObjectFit, ParentElement, SharedString,
    StatefulInteractiveElement, StrikethroughStyle, Styled, StyledImage as _, StyledText,
    Subscription, Task, TestSupportExt as _, UnderlineStyle, Window, div, img, px, uniform_list,
};

use qraft_editor_gpui::CodeEditorState as EditorState;
use crate::i18n::{self, Lang};
use crate::logic::office::{
    self, MAX_OFFICE_BYTES, OfficeDoc, OfficeFormat, SheetData, SlidesDoc, WordBlock, WordDoc,
};
use crate::logic::office_edit;
use crate::logic::office_export;
use crate::logic::office_layout::{
    self, Alignment, LayoutBlock, LayoutParagraph, OfficeLayout, Run, SheetLayout, WordLayout,
};
use crate::logic::units::human_bytes;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

const OFFICE_EXTENSIONS: [&str; 11] = [
    "docx", "docm", "xlsx", "xlsm", "xlsb", "ods", "pptx", "pptm", "doc", "xls", "ppt",
];

struct LoadedOffice {
    path: PathBuf,
    extension: String,
    bytes_len: usize,
    doc: OfficeDoc,
    layout: Option<OfficeLayout>,
    word_images: HashMap<String, Arc<gpui::RenderImage>>,
    /// 幻灯片图片解码结果（与每页 `Slide.images` 下标对齐，解码失败为 `None`）。
    slide_images: Vec<Vec<Option<Arc<gpui::RenderImage>>>>,
}

/// 单张图片字节 → GPUI 纹理。
fn decode_image(bytes: &[u8]) -> Option<Arc<gpui::RenderImage>> {
    let decoded = image::load_from_memory(bytes).ok()?;
    let frame = image::Frame::new(decoded.to_rgba8());
    Some(Arc::new(gpui::RenderImage::new(vec![frame])))
}

/// 把版式模型里的嵌入图片解码为 GPUI 纹理（后台线程执行，避免渲染时反复解码）。
fn decode_word_images(layout: Option<&OfficeLayout>) -> HashMap<String, Arc<gpui::RenderImage>> {
    let mut images = HashMap::new();
    let Some(word) = layout.and_then(|layout| layout.word.as_ref()) else {
        return images;
    };
    for (key, image) in &word.images {
        if let Some(decoded) = decode_image(&image.bytes) {
            images.insert(key.clone(), decoded);
        }
    }
    images
}

/// 解码各页幻灯片嵌入图片。
fn decode_slide_images(doc: &OfficeDoc) -> Vec<Vec<Option<Arc<gpui::RenderImage>>>> {
    let OfficeDoc::Slides(slides) = doc else {
        return Vec::new();
    };
    slides
        .slides
        .iter()
        .map(|slide| {
            slide
                .images
                .iter()
                .map(|image| decode_image(&image.bytes))
                .collect()
        })
        .collect()
}

/// 非激活标签的完整工作区快照（文档、编辑矩阵、Word 编辑文本实体）。
struct OfficeSnapshot {
    doc: LoadedOffice,
    sheet_index: usize,
    slide_index: usize,
    word_editing: bool,
    word_editor: Option<gpui::Entity<EditorState>>,
    edit_sheets: HashMap<usize, Vec<Vec<String>>>,
}

/// 会话内的 Office 标签。
struct OfficeTab {
    id: u64,
    title: String,
    path: PathBuf,
    size: usize,
    icon: &'static str,
    /// 激活标签的 `state` 为 `None`；非激活标签持有快照。
    state: Option<OfficeSnapshot>,
}

enum OfficeError {
    TooLarge(u64),
    Unsupported(String),
    Parse(String),
}

/// 路径比较：分隔符与大小写不敏感（Windows 同一文件可能两种写法）。
fn same_office_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().replace('/', "\\").to_lowercase()
        == b.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// 由路径派生标签标题：文件名超过 40 字符截断。
fn title_from_office_path(path: &Path) -> String {
    let name = path
        .file_name()
        .map_or_else(|| path.display().to_string(), |name| name.to_string_lossy().into_owned());
    let mut chars = name.chars();
    let head: String = chars.by_ref().take(40).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

const fn office_icon(doc: &OfficeDoc) -> &'static str {
    match doc {
        OfficeDoc::Word(_) | OfficeDoc::Legacy(_) => "file-text",
        OfficeDoc::Sheet(_) => "file-spreadsheet",
        OfficeDoc::Slides(_) => "presentation",
    }
}

/// 标签栏右端的 28px「打开」按钮。
fn office_tab_open_button(lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let hover_bg = theme.accent;
    div()
        .id("office-open-more")
        .test_support()
        .role(gpui::Role::Button)
        .aria_label(i18n::t(lang, "tools.office_editor.open"))
        .flex()
        .size(px(28.))
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .text_color(muted)
        .cursor_pointer()
        .hover(move |style| style.bg(hover_bg))
        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
            if let Some(view) = this.office_mut() {
                view.pick_file(window, cx);
            }
        }))
        .child(
            Icon::empty()
                .path(crate::ui::icon_path("folder-open"))
                .size(px(14.))
                .text_color(muted),
        )
        .into_any_element()
}

/// Office 阅读器视图。
pub struct OfficeEditorView {
    lang: Lang,
    doc: Option<LoadedOffice>,
    sheet_index: usize,
    slide_index: usize,
    /// Word 文本编辑模式：每行一个段落，保存时保留原段落样式。
    word_editing: bool,
    word_editor: Option<gpui::Entity<EditorState>>,
    /// xlsx 可编辑矩阵（按工作表索引）；首格落格时才克隆原表。
    edit_sheets: HashMap<usize, Vec<Vec<String>>>,
    /// 正在编辑的单元格（行、列）；None 表示不在编辑。
    editing_cell: Option<(usize, usize)>,
    /// 单元格内联编辑框（单个实体复用，随编辑位置移动）。
    cell_input: gpui::Entity<InputState>,
    /// 会话内标签；`active_tab` 指向当前工作区。
    tabs: Vec<OfficeTab>,
    active_tab: Option<u64>,
    next_tab_id: u64,
    /// 标签与关闭按钮的焦点句柄（key: `(tab_id, is_close)`）。
    tab_focus: RefCell<HashMap<(u64, bool), gpui::FocusHandle>>,
    /// 标签栏横向滚动句柄与上次自动滚入的激活标签。
    tabs_scroll: gpui::ScrollHandle,
    tab_scroll_target: Cell<Option<u64>>,
    error: Option<String>,
    status: Option<String>,
    load_task: Option<Task<()>>,
    export_task: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

#[allow(clippy::needless_pass_by_ref_mut)]
impl OfficeEditorView {
    /// 切换语言后更新视图语言字段，保留已打开文档与编辑态。
    pub fn relocalize(
        &mut self,
        lang: Lang,
        _window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.lang = lang;
        cx.notify();
    }

    /// 创建视图。
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let cell_input = cx.new(|cx| InputState::new(window, cx));
        let cell_sub = cx.subscribe_in(
            &cell_input,
            window,
            |this: &mut ToolView, _, event: &InputEvent, _window, cx| {
                let Some(view) = this.office_mut() else {
                    return;
                };
                if matches!(event, InputEvent::Change) {
                    let value = view.cell_input.read(cx).value().to_string();
                    if let Some((row, col)) = view.editing_cell {
                        view.set_cell(row, col, value);
                    }
                    cx.notify();
                } else if matches!(event, InputEvent::PressEnter { .. }) {
                    view.editing_cell = None;
                    cx.notify();
                }
            },
        );
        let mut view = Self {
            lang,
            doc: None,
            sheet_index: 0,
            slide_index: 0,
            word_editing: false,
            word_editor: None,
            edit_sheets: HashMap::new(),
            editing_cell: None,
            cell_input,
            tabs: Vec::new(),
            active_tab: None,
            next_tab_id: 1,
            tab_focus: RefCell::new(HashMap::new()),
            tabs_scroll: gpui::ScrollHandle::new(),
            tab_scroll_target: Cell::new(None),
            error: None,
            status: None,
            load_task: None,
            export_task: None,
            _subs: vec![cell_sub],
        };
        if let Ok(path) = std::env::var("QRAFT_GPUI_OFFICE_SAMPLE") {
            view.load_path(Path::new(&path), window, cx);
        }
        view
    }

    fn pick_file(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                i18n::t(self.lang, "tools.office_editor.open"),
                &OFFICE_EXTENSIONS,
            )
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
                    let size = std::fs::metadata(&path)
                        .map_err(|error| OfficeError::Parse(error.to_string()))?
                        .len();
                    if size > MAX_OFFICE_BYTES {
                        return Err(OfficeError::TooLarge(size));
                    }
                    let bytes = std::fs::read(&path)
                        .map_err(|error| OfficeError::Parse(error.to_string()))?;
                    if bytes.len() as u64 > MAX_OFFICE_BYTES {
                        return Err(OfficeError::TooLarge(bytes.len() as u64));
                    }
                    let extension = path.extension().map_or_else(String::new, |ext| {
                        ext.to_string_lossy().to_ascii_lowercase()
                    });
                    if OfficeFormat::from_extension(&extension).is_none() {
                        return Err(OfficeError::Unsupported(extension));
                    }
                    let doc = std::panic::catch_unwind(|| office::load_office(&bytes, &extension))
                        .map_err(|_| OfficeError::Parse("Office parser panicked".to_string()))?
                        .map_err(OfficeError::Parse)?;
                    let layout =
                        std::panic::catch_unwind(|| office_layout::parse_office_layout(&bytes, &extension))
                            .ok()
                            .flatten();
                    let word_images = decode_word_images(layout.as_ref());
                    let slide_images = decode_slide_images(&doc);
                    Ok::<_, OfficeError>(LoadedOffice {
                        path,
                        extension,
                        bytes_len: bytes.len(),
                        doc,
                        layout,
                        word_images,
                        slide_images,
                    })
                })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.office_mut() else {
                    return;
                };
                match result {
                    Ok(loaded) => view.open_loaded(loaded, cx),
                    Err(error) => {
                        view.error = Some(error_text(view.lang, &error));
                        cx.notify();
                    }
                }
            });
        }));
    }

    /// 同步打开已解析文档：同路径复用并刷新字节，否则追加并激活新标签。
    fn open_loaded(&mut self, loaded: LoadedOffice, cx: &mut Context<ToolView>) {
        if let Some(existing_id) = self
            .tabs
            .iter()
            .find(|tab| same_office_path(&tab.path, &loaded.path))
            .map(|tab| tab.id)
        {
            if self.active_tab != Some(existing_id) {
                self.snapshot_active();
                self.active_tab = Some(existing_id);
            }
            if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == existing_id) {
                tab.state = None;
                tab.path.clone_from(&loaded.path);
                tab.size = loaded.bytes_len;
                tab.icon = office_icon(&loaded.doc);
            }
            self.apply_doc(loaded, cx);
            return;
        }
        self.snapshot_active();
        let id = self.next_tab_id;
        self.next_tab_id = self.next_tab_id.wrapping_add(1);
        let title = title_from_office_path(&loaded.path);
        let size = loaded.bytes_len;
        let icon = office_icon(&loaded.doc);
        let path = loaded.path.clone();
        self.tabs.push(OfficeTab {
            id,
            title,
            path,
            size,
            icon,
            state: None,
        });
        self.active_tab = Some(id);
        self.apply_doc(loaded, cx);
    }

    /// 把当前工作区存入激活标签快照并清空活动字段。
    fn snapshot_active(&mut self) {
        let Some(id) = self.active_tab else {
            return;
        };
        let Some(doc) = self.doc.take() else {
            return;
        };
        let path = doc.path.clone();
        let size = doc.bytes_len;
        let icon = office_icon(&doc.doc);
        let snapshot = OfficeSnapshot {
            doc,
            sheet_index: self.sheet_index,
            slide_index: self.slide_index,
            word_editing: self.word_editing,
            word_editor: self.word_editor.take(),
            edit_sheets: std::mem::take(&mut self.edit_sheets),
        };
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.state = Some(snapshot);
            tab.path = path;
            tab.size = size;
            tab.icon = icon;
        }
        self.sheet_index = 0;
        self.slide_index = 0;
        self.word_editing = false;
        self.editing_cell = None;
        self.status = None;
        self.error = None;
    }

    /// 切换到指定标签（切换前保存当前标签的编辑态）。
    fn activate_tab(&mut self, id: u64, cx: &mut Context<ToolView>) {
        if self.active_tab == Some(id) || !self.tabs.iter().any(|tab| tab.id == id) {
            return;
        }
        self.snapshot_active();
        self.restore_tab(id, cx);
        cx.notify();
    }

    fn restore_tab(&mut self, id: u64, cx: &mut Context<ToolView>) {
        let Some(snapshot) = self
            .tabs
            .iter_mut()
            .find(|tab| tab.id == id)
            .and_then(|tab| tab.state.take())
        else {
            return;
        };
        self.active_tab = Some(id);
        self.doc = Some(snapshot.doc);
        self.sheet_index = snapshot.sheet_index;
        self.slide_index = snapshot.slide_index;
        self.word_editing = snapshot.word_editing;
        self.word_editor = snapshot.word_editor;
        self.edit_sheets = snapshot.edit_sheets;
        self.editing_cell = None;
        self.error = None;
        self.status = None;
        cx.notify();
    }

    /// 关闭标签；关闭激活标签后激活相邻标签。
    fn close_tab(&mut self, id: u64, cx: &mut Context<ToolView>) {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let was_active = self.active_tab == Some(id);
        if was_active {
            self.active_tab = None;
            self.clear_workspace();
        }
        self.tab_focus
            .borrow_mut()
            .retain(|(tab_id, _), _| *tab_id != id);
        self.tabs.remove(index);
        if was_active && !self.tabs.is_empty() {
            let next = index.min(self.tabs.len() - 1);
            let next_id = self.tabs[next].id;
            self.restore_tab(next_id, cx);
        }
        cx.notify();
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

    fn clear_workspace(&mut self) {
        self.doc = None;
        self.sheet_index = 0;
        self.slide_index = 0;
        self.word_editing = false;
        self.word_editor = None;
        self.edit_sheets.clear();
        self.editing_cell = None;
        self.error = None;
        self.status = None;
    }

    fn apply_doc(&mut self, loaded: LoadedOffice, cx: &mut Context<ToolView>) {
        self.doc = Some(loaded);
        self.sheet_index = 0;
        self.slide_index = 0;
        self.word_editing = false;
        self.word_editor = None;
        self.edit_sheets.clear();
        self.editing_cell = None;
        self.error = None;
        self.status = None;
        if let Some(id) = self.active_tab
            && let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id)
            && let Some(doc) = self.doc.as_ref()
        {
            tab.state = None;
            tab.path.clone_from(&doc.path);
            tab.size = doc.bytes_len;
            tab.icon = office_icon(&doc.doc);
        }
        cx.notify();
    }

    /// 当前工作表展示/导出的行数据：优先使用编辑矩阵。
    fn effective_rows<'a>(&'a self, sheet_index: usize, sheet: &'a SheetData) -> &'a [Vec<String>] {
        self.edit_sheets
            .get(&sheet_index)
            .map_or_else(|| sheet.rows.as_slice(), Vec::as_slice)
    }

    /// 写入单元格：首次编辑时克隆整表，短行按需补空列。
    fn set_cell(&mut self, row: usize, col: usize, value: String) {
        let Some(sheet) = self.doc.as_ref().and_then(|doc| match &doc.doc {
            OfficeDoc::Sheet(workbook) => workbook.sheets.get(self.sheet_index),
            _ => None,
        }) else {
            return;
        };
        let rows = self
            .edit_sheets
            .entry(self.sheet_index)
            .or_insert_with(|| sheet.rows.clone());
        let Some(target) = rows.get_mut(row) else {
            return;
        };
        if col >= target.len() {
            target.resize(col + 1, String::new());
        }
        if target[col] != value {
            target[col] = value;
        }
    }

    /// 点击单元格：把复用输入框移到该格并获得焦点。
    fn begin_cell_edit(
        &mut self,
        row: usize,
        col: usize,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let value = self
            .doc
            .as_ref()
            .and_then(|doc| match &doc.doc {
                OfficeDoc::Sheet(workbook) => workbook.sheets.get(self.sheet_index),
                _ => None,
            })
            .and_then(|sheet| {
                self.effective_rows(self.sheet_index, sheet)
                    .get(row)
                    .and_then(|cells| cells.get(col))
                    .cloned()
            })
            .unwrap_or_default();
        self.editing_cell = Some((row, col));
        self.cell_input.update(cx, |state, cx| {
            state.set_value(value, window, cx);
            state.select_all(window, cx);
        });
        let handle = self.cell_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    fn copy_text(&self, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        let text = office::plain_text(&doc.doc);
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    fn export_text(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            self.error = Some(i18n::t(self.lang, "tools.office_editor.no_doc").to_string());
            cx.notify();
            return;
        };
        let (extension, text) = match &doc.doc {
            OfficeDoc::Sheet(workbook) => (
                "csv",
                workbook
                    .sheets
                    .get(self.sheet_index)
                    .map_or_else(String::new, |sheet| {
                        let mut sheet = sheet.clone();
                        if let Some(rows) = self.edit_sheets.get(&self.sheet_index) {
                            sheet.rows.clone_from(rows);
                        }
                        office::sheet_csv(&sheet)
                    }),
            ),
            other => ("txt", office::plain_text(other)),
        };
        let stem = doc.path.file_stem().map_or_else(
            || "document".to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let picked = rfd::FileDialog::new()
            .add_filter(extension.to_uppercase(), &[extension])
            .set_file_name(format!("{stem}.{extension}"))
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
                let Some(view) = this.office_mut() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        view.status = Some(i18n::t_with(
                            view.lang,
                            "tools.office_editor.export_done",
                            &[("name", &display)],
                        ));
                        view.error = None;
                    }
                    Err(error) => {
                        view.error = Some(format!(
                            "{}: {error}",
                            i18n::t(view.lang, "tools.office_editor.export_failed")
                        ));
                    }
                }
                cx.notify();
            });
        }));
    }

    fn is_word(&self) -> bool {
        matches!(
            self.doc.as_ref().map(|doc| &doc.doc),
            Some(OfficeDoc::Word(_))
        )
    }

    fn is_sheet(&self) -> bool {
        matches!(
            self.doc.as_ref().map(|doc| &doc.doc),
            Some(OfficeDoc::Sheet(_))
        )
    }

    /// 把当前工作簿（含单元格编辑）导出为 xlsx 新文件（不覆盖原文件）。
    fn export_xlsx(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(doc) = self.doc.as_ref() else {
            self.error = Some(i18n::t(self.lang, "tools.office_editor.no_doc").to_string());
            cx.notify();
            return;
        };
        let OfficeDoc::Sheet(workbook) = &doc.doc else {
            return;
        };
        let workbook = merge_edits(workbook, &self.edit_sheets);
        let bytes = match office_export::workbook_to_xlsx(&workbook) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error = Some(format!(
                    "{}: {error}",
                    i18n::t(self.lang, "tools.office_editor.export_failed")
                ));
                cx.notify();
                return;
            }
        };
        let stem = doc.path.file_stem().map_or_else(
            || "document".to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let picked = rfd::FileDialog::new()
            .add_filter("Excel", &["xlsx"])
            .set_file_name(format!("{stem}.xlsx"))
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
                .spawn(async move { std::fs::write(&write_path, bytes) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.office_mut() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        view.status = Some(i18n::t_with(
                            view.lang,
                            "tools.office_editor.export_done",
                            &[("name", &display)],
                        ));
                        view.error = None;
                    }
                    Err(error) => {
                        view.error = Some(format!(
                            "{}: {error}",
                            i18n::t(view.lang, "tools.office_editor.export_failed")
                        ));
                    }
                }
                cx.notify();
            });
        }));
    }

    /// 进入 Word 文本编辑：从原 docx 提取真实段落，每行一个段落。
    fn toggle_word_edit(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.word_editing {
            self.word_editing = false;
            self.status = None;
            cx.notify();
            return;
        }
        let Some(doc) = self.doc.as_ref() else {
            return;
        };
        if !matches!(&doc.doc, OfficeDoc::Word(_)) {
            return;
        }
        if self.word_editor.is_some() {
            self.word_editing = true;
            self.status =
                Some(i18n::t(self.lang, "tools.office_editor.edit_paragraphs_hint").to_string());
            cx.notify();
            return;
        }
        let path = doc.path.clone();
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error = Some(format!(
                    "{}: {error}",
                    i18n::t(self.lang, "tools.office_editor.docx_edit_failed")
                ));
                cx.notify();
                return;
            }
        };
        let paragraphs = match office_edit::extract_docx_paragraphs(&bytes) {
            Ok(paragraphs) => paragraphs,
            Err(error) => {
                self.error = Some(format!(
                    "{}: {error}",
                    i18n::t(self.lang, "tools.office_editor.docx_edit_failed")
                ));
                cx.notify();
                return;
            }
        };
        let text = paragraphs.join("\n");
        let editor = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .line_number(false)
                .language("text");
            state.set_value(text, window, cx);
            state
        });
        self.word_editor = Some(editor);
        self.word_editing = true;
        self.error = None;
        self.status =
            Some(i18n::t(self.lang, "tools.office_editor.edit_paragraphs_hint").to_string());
        cx.notify();
    }

    /// 保存为新的 docx；保留原段落 pPr/首个 rPr，只替换文本。
    fn save_word_docx(&mut self, cx: &mut Context<ToolView>) {
        let (Some(editor), Some(doc)) = (self.word_editor.as_ref(), self.doc.as_ref()) else {
            return;
        };
        let text = editor.read(cx).value().to_string();
        let path = doc.path.clone();
        let stem = path.file_stem().map_or_else(
            || "document".to_string(),
            |stem| stem.to_string_lossy().into_owned(),
        );
        let picked = rfd::FileDialog::new()
            .add_filter("Word", &["docx"])
            .set_file_name(format!("{stem}-edited.docx"))
            .save_file();
        let Some(out_path) = picked else {
            return;
        };
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error = Some(format!(
                    "{}: {error}",
                    i18n::t(self.lang, "tools.office_editor.docx_edit_failed")
                ));
                cx.notify();
                return;
            }
        };
        let paragraphs = text.lines().map(ToString::to_string).collect::<Vec<_>>();
        match office_edit::rewrite_docx_paragraphs(&bytes, &paragraphs) {
            Ok(rewritten) => match std::fs::write(&out_path, rewritten) {
                Ok(()) => {
                    self.status = Some(format!(
                        "{}: {}",
                        i18n::t(self.lang, "tools.office_editor.docx_saved"),
                        out_path.display()
                    ));
                    self.error = None;
                }
                Err(error) => {
                    self.error = Some(format!(
                        "{}: {error}",
                        i18n::t(self.lang, "tools.office_editor.docx_edit_failed")
                    ));
                }
            },
            Err(error) => {
                self.error = Some(format!(
                    "{}: {error}",
                    i18n::t(self.lang, "tools.office_editor.docx_edit_failed")
                ));
            }
        }
        cx.notify();
    }

    /// 多文档标签栏（28px）：kind 图标、标题、关闭、打开。
    #[allow(clippy::too_many_lines)] // 单一标签栏视图树
    fn tab_bar(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let mut scroll = div()
            .id("office-doc-tabs-scroll")
            .track_scroll(&self.tabs_scroll)
            .role(gpui::Role::TabList)
            .aria_label(i18n::t(lang, "tools.office_editor.tabs_aria"))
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
            let tab_id = tab.id;
            let close_id = tab.id;
            let title = tab.title.clone();
            let close_label =
                i18n::t_with(lang, "tools.office_editor.close_tab_aria", &[("title", &title)]);
            let focus = self.tab_focus_handle(tab.id, false, cx);
            let close_focus = self.tab_focus_handle(tab.id, true, cx);
            let click_focus = focus.clone();
            let tooltip_title = format!(
                "{} · {}",
                title,
                human_bytes(u64::try_from(tab.size).unwrap_or(u64::MAX))
            );
            let group = gpui::SharedString::from(format!("office-tab-{}", tab.id));
            let close_group = group.clone();
            let mut item = div()
                .id(gpui::SharedString::from(format!("office-doc-tab-{index}")))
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
                            if let Some(view) = this.office_mut() {
                                view.activate_tab(tab_id, cx);
                            }
                        }
                    },
                ))
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    window.focus(&click_focus, cx);
                    if let Some(view) = this.office_mut() {
                        view.activate_tab(tab_id, cx);
                    }
                }))
                .tooltip(move |window, cx| {
                    crate::ui::tooltip(tooltip_title.clone()).build(window, cx)
                })
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(tab.icon))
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
                        .child(
                            div()
                                .id(gpui::SharedString::from(format!(
                                    "office-doc-tab-close-{index}"
                                )))
                                .test_support()
                                .role(gpui::Role::Button)
                                .aria_label(close_label)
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
                                            if let Some(view) = this.office_mut() {
                                                view.close_tab(close_id, cx);
                                            }
                                        }
                                    },
                                ))
                                .hover(move |style| {
                                    style.bg(theme.danger).text_color(theme.danger_foreground)
                                })
                                .on_click(cx.listener(
                                    move |this: &mut ToolView, _, _, cx| {
                                        cx.stop_propagation();
                                        if let Some(view) = this.office_mut() {
                                            view.close_tab(close_id, cx);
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
        let open_button = office_tab_open_button(lang, cx);
        div()
            .id("office-doc-tabs")
            .test_support()
            .flex()
            .flex_shrink_0()
            .h(px(28.))
            .items_stretch()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(scroll)
            .child(open_button)
            .into_any_element()
    }

    /// 渲染工具页。
    #[allow(clippy::too_many_lines, clippy::option_if_let_else)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let toolbar = self.toolbar(lang, cx);
        let tab_bar = self.tab_bar(lang, window, cx);
        let word_layout = self
            .doc
            .as_ref()
            .and_then(|doc| doc.layout.as_ref())
            .and_then(|layout| layout.word.as_ref());
        let word_images = self.doc.as_ref().map(|doc| &doc.word_images);
        let body = match self.doc.as_ref().map(|doc| &doc.doc) {
            Some(OfficeDoc::Word(word)) => {
                if self.word_editing {
                    if let Some(editor) = self.word_editor.as_ref() {
                        div()
                            .flex_1()
                            .min_h_0()
                            .w_full()
                            .child(config::editor(editor, true))
                            .into_any_element()
                    } else {
                        word_body(word, word_layout, word_images, lang, cx)
                    }
                } else {
                    word_body(word, word_layout, word_images, lang, cx)
                }
            }
            Some(OfficeDoc::Sheet(workbook)) => self.sheet_body(workbook, lang, window, cx),
            Some(OfficeDoc::Slides(slides)) => self.slides_body(slides, lang, window, cx),
            Some(OfficeDoc::Legacy(extension)) => legacy_body(extension, lang, cx),
            None => config::empty_state(
                "file-spreadsheet",
                i18n::t(lang, "tools.office_editor.empty_title"),
                cx,
            ),
        };

        let mut root = div()
            .id("office-editor")
            .test_support()
            .on_drop(config::drop_paths(cx, |this, path, window, cx| {
                if let Some(view) = this.office_mut() {
                    view.load_path(&path, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(tab_bar)
            .child(toolbar);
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
        root.child(div().flex_1().min_h_0().child(body))
            .child(
                div()
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(theme.border)
                    .px(px(12.))
                    .py(px(4.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.office_editor.readonly_title")),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)] // 单行工具栏：每个动作一个 child
    fn toolbar(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let has_doc = self.doc.is_some();
        let format = self
            .doc
            .as_ref()
            .map_or_else(String::new, |doc| doc.extension.to_uppercase());
        let size = self.doc.as_ref().map_or(0, |doc| doc.bytes_len);
        let is_word = self.is_word();
        let is_sheet = self.is_sheet();
        let edit_label = if self.word_editing {
            i18n::t(lang, "tools.office_editor.exit_edit")
        } else {
            i18n::t(lang, "tools.office_editor.edit_text")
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
                "office-open",
                i18n::t(lang, "tools.office_editor.open"),
                Some("folder-open"),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.office_mut() {
                        view.pick_file(window, cx);
                    }
                }),
            ))
            .child(config::header_action_disabled(
                "office-copy",
                i18n::t(lang, "tools.office_editor.copy_text"),
                Some("copy"),
                !has_doc,
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.office_mut() {
                        view.copy_text(cx);
                    }
                }),
            ))
            .child(config::header_action_disabled(
                "office-export",
                i18n::t(lang, "tools.office_editor.export_text"),
                Some("download"),
                !has_doc,
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.office_mut() {
                        view.export_text(window, cx);
                    }
                }),
            ))
            .when(is_sheet, |this| {
                this.child(config::header_action_disabled(
                    "office-export-xlsx",
                    i18n::t(lang, "tools.office_editor.export_xlsx"),
                    Some("file-spreadsheet"),
                    !has_doc,
                    cx,
                    cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.office_mut() {
                            view.export_xlsx(window, cx);
                        }
                    }),
                ))
            })
            .when(is_word, |this| {
                this.child(config::header_action(
                    "office-edit-text",
                    edit_label,
                    None,
                    cx,
                    cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.office_mut() {
                            view.toggle_word_edit(window, cx);
                        }
                    }),
                ))
            })
            .when(is_word && self.word_editing, |this| {
                this.child(config::header_action(
                    "office-save-docx",
                    i18n::t(lang, "tools.office_editor.save_docx"),
                    Some("save"),
                    cx,
                    cx.listener(|this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.office_mut() {
                            view.save_word_docx(cx);
                        }
                    }),
                ))
            })
            .child(div().flex_1())
            .when(has_doc, |this| {
                this.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(format)
                        .child(human_bytes(u64::try_from(size).unwrap_or(u64::MAX))),
                )
            })
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)] // 单一工作表视图树
    fn sheet_body(
        &self,
        workbook: &office::Workbook,
        lang: Lang,
        window: &Window,
        cx: &Context<ToolView>,
    ) -> AnyElement {
        let theme = cx.theme();
        if workbook.sheets.is_empty() {
            return config::empty_state(
                "file-spreadsheet",
                i18n::t(lang, "tools.office_editor.sheet_empty"),
                cx,
            );
        }
        let index = self.sheet_index.min(workbook.sheets.len() - 1);
        let sheet = &workbook.sheets[index];
        let accent = theme.accent;
        let tabs = workbook.sheets.iter().enumerate().fold(
            div()
                .flex()
                .items_center()
                .gap(px(4.))
                .px(px(8.))
                .py(px(6.)),
            |row, (i, sheet)| {
                row.child(
                    div()
                        .id(SharedString::from(format!("office-sheet-{i}")))
                        .role(gpui::Role::Button)
                        .aria_label(sheet.name.clone())
                        .px(px(8.))
                        .py(px(2.))
                        .rounded(px(6.))
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(if i == index {
                            theme.accent_foreground
                        } else {
                            theme.muted_foreground
                        })
                        .when(i == index, |this| this.bg(theme.accent))
                        .hover(move |style| style.bg(accent))
                        .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.office_mut() {
                                view.sheet_index = i;
                                view.editing_cell = None;
                                cx.notify();
                            }
                        }))
                        .child(sheet.name.clone()),
                )
            },
        );
        let stats = i18n::t_with(
            lang,
            "tools.office_editor.sheet_stats",
            &[
                ("rows", &sheet.rows.len().to_string()),
                ("cols", &sheet.total_cols.to_string()),
            ],
        );
        let truncated = sheet.truncated.then(|| {
            i18n::t_with(
                lang,
                "tools.office_editor.sheet_truncated",
                &[
                    ("rows", &office::MAX_SHEET_ROWS.to_string()),
                    ("cols", &office::MAX_SHEET_COLS.to_string()),
                ],
            )
        });
        let edited = self
            .edit_sheets
            .contains_key(&index)
            .then(|| i18n::t(lang, "tools.office_editor.edited_hint").to_string());
        let editable = !sheet.truncated;
        let rows = self.effective_rows(index, sheet).to_vec();
        let layout = self
            .doc
            .as_ref()
            .and_then(|doc| doc.layout.as_ref())
            .and_then(|layout| layout.sheets.get(index));
        let table = sheet_table(
            rows,
            editable,
            self.editing_cell,
            &self.cell_input,
            layout,
            lang,
            window,
            cx,
        );
        let mut info = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .px(px(8.))
            .py(px(4.))
            .text_size(gpui::rems(12.0 / 15.0))
            .text_color(theme.muted_foreground)
            .child(stats);
        if let Some(truncated) = truncated {
            info = info.child(truncated);
        }
        if let Some(edited) = edited {
            info = info.child(edited);
        }
        let mut column = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(
                div()
                    .flex_shrink_0()
                    .border_b_1()
                    .border_color(theme.border)
                    .child(tabs),
            )
            .child(info)
            .child(div().flex_1().min_h_0().child(table));
        if workbook.truncated {
            column = column.child(
                div()
                    .flex_shrink_0()
                    .px(px(8.))
                    .py(px(4.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t_with(
                        lang,
                        "tools.office_editor.slides_truncated",
                        &[("count", &office::MAX_SHEETS.to_string())],
                    )),
            );
        }
        column.into_any_element()
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    fn slides_body(
        &self,
        slides: &SlidesDoc,
        lang: Lang,
        window: &Window,
        cx: &Context<ToolView>,
    ) -> AnyElement {
        let theme = cx.theme();
        if slides.slides.is_empty() {
            return config::empty_state(
                "presentation",
                i18n::t(lang, "tools.office_editor.slide_empty"),
                cx,
            );
        }
        let index = self.slide_index.min(slides.slides.len() - 1);
        let slide = &slides.slides[index];
        let decoded_images = self
            .doc
            .as_ref()
            .and_then(|doc| doc.slide_images.get(index));
        let accent = theme.accent;
        let accent_foreground = theme.accent_foreground;
        let muted = theme.muted_foreground;
        let entity = cx.entity().downgrade();
        let list = uniform_list(
            "office-slide-list",
            slides.slides.len(),
            move |range, _, _| {
                range
                    .map(|i| {
                        let weak = entity.clone();
                        let active = i == index;
                        div()
                            .id(SharedString::from(format!("office-slide-{i}")))
                            .flex()
                            .items_center()
                            .h(px(28.))
                            .w_full()
                            .px(px(10.))
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(if active { accent_foreground } else { muted })
                            .when(active, |this| this.bg(accent))
                            .hover(move |style| style.bg(accent))
                            .on_click(move |_, _, cx| {
                                let _ = weak.update(cx, |this, cx| {
                                    if let Some(view) = this.office_mut() {
                                        view.slide_index = i;
                                        cx.notify();
                                    }
                                });
                            })
                            .child(format!("{}", i + 1))
                            .into_any_element()
                    })
                    .collect::<Vec<_>>()
            },
        )
        .h_full()
        .w_full();
        let left = config::text_pane(
            i18n::t(lang, "tools.office_editor.title_slides").to_string(),
            Vec::new(),
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(list)
                .into_any_element(),
            cx,
        );
        let mut right_body = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .p(px(18.))
            .text_size(gpui::rems(1.0))
            .text_color(theme.foreground);
        if !slide.title.is_empty() {
            right_body = right_body.child(
                div()
                    .text_size(gpui::rems(18.0 / 15.0))
                    .font_weight(gpui::FontWeight::BOLD)
                    .child(slide.title.clone()),
            );
        }
        for line in &slide.lines {
            right_body = right_body.child(
                div()
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .child("•")
                    .child(line.clone()),
            );
        }
        for (image_index, image) in slide.images.iter().enumerate() {
            let Some(Some(decoded)) = decoded_images.and_then(|images| images.get(image_index)) else {
                continue;
            };
            let alt = if image.alt.trim().is_empty() {
                i18n::t(lang, "tools.office_editor.slide_image_alt").to_string()
            } else {
                image.alt.clone()
            };
            right_body = right_body.child(
                div()
                    .id(SharedString::from(format!("office-slide-image-{image_index}")))
                    .test_support()
                    .role(gpui::Role::Image)
                    .aria_label(alt)
                    .w_full()
                    .max_w(px(640.))
                    .h(px(300.))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(theme.border)
                    .overflow_hidden()
                    .child(
                        img(decoded.clone())
                            .size_full()
                            .object_fit(ObjectFit::Contain),
                    ),
            );
        }
        let right = config::text_pane(
            i18n::t_with(
                lang,
                "tools.office_editor.slide_indicator",
                &[
                    ("current", &(index + 1).to_string()),
                    ("total", &slides.slides.len().to_string()),
                ],
            ),
            Vec::new(),
            div()
                .id("office-slides-text")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .child(right_body)
                .into_any_element(),
            cx,
        );
        let split = config::split_ratio(
            "office-slides-split",
            config::viewport_size(window).0,
            22.0,
            left,
            right,
            cx,
        );
        let mut body = div().flex().flex_col().flex_1().min_h_0().child(split);
        if slides.truncated {
            body = body.child(
                div()
                    .flex_shrink_0()
                    .px(px(8.))
                    .py(px(4.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t_with(
                        lang,
                        "tools.office_editor.slides_truncated",
                        &[("count", &office::MAX_SLIDES.to_string())],
                    )),
            );
        }
        body.into_any_element()
    }

    /// 测试：同步载入 Office 文件（跳过文件对话框与后台任务）。
    #[cfg(test)]
    pub(crate) fn test_load_path(&mut self, path: &Path, cx: &mut Context<ToolView>) {
        let bytes = std::fs::read(path).expect("read office sample");
        let extension = path.extension().map_or_else(String::new, |ext| {
            ext.to_string_lossy().to_ascii_lowercase()
        });
        let doc = office::load_office(&bytes, &extension).expect("parse office sample");
        let layout = office_layout::parse_office_layout(&bytes, &extension);
        let word_images = decode_word_images(layout.as_ref());
        let slide_images = decode_slide_images(&doc);
        self.open_loaded(
            LoadedOffice {
                path: path.to_path_buf(),
                extension,
                bytes_len: bytes.len(),
                doc,
                layout,
                word_images,
                slide_images,
            },
            cx,
        );
    }

    /// 测试：当前标签列表标题。
    #[cfg(test)]
    pub(crate) fn test_tabs(&self) -> Vec<String> {
        self.tabs.iter().map(|tab| tab.title.clone()).collect()
    }

    /// 测试：当前激活标签下标。
    #[cfg(test)]
    pub(crate) fn test_active_tab(&self) -> Option<usize> {
        let active = self.active_tab?;
        self.tabs.iter().position(|tab| tab.id == active)
    }

    /// 测试：标签栏当前横向滚动偏移（负值表示向右滚动）。
    #[cfg(test)]
    pub(crate) fn test_tabs_scroll_x(&self) -> f32 {
        self.tabs_scroll.offset().x.as_f32()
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

    /// 测试：当前表指定单元格的展示值（含编辑矩阵）。
    #[cfg(test)]
    pub(crate) fn test_cell_value(&self, row: usize, col: usize) -> Option<String> {
        let sheet = self.doc.as_ref().and_then(|doc| match &doc.doc {
            OfficeDoc::Sheet(workbook) => workbook.sheets.get(self.sheet_index),
            _ => None,
        })?;
        self.effective_rows(self.sheet_index, sheet)
            .get(row)
            .and_then(|cells| cells.get(col))
            .cloned()
    }

    /// 测试：当前编辑单元格。
    #[cfg(test)]
    pub(crate) const fn test_editing_cell(&self) -> Option<(usize, usize)> {
        self.editing_cell
    }

    /// 测试：把含编辑的工作簿导出到指定路径（绕开另存为对话框）。
    #[cfg(test)]
    pub(crate) fn test_export_xlsx_to(&self, path: &Path) {
        let Some(doc) = self.doc.as_ref() else {
            panic!("office doc");
        };
        let OfficeDoc::Sheet(workbook) = &doc.doc else {
            panic!("sheet doc");
        };
        let workbook = merge_edits(workbook, &self.edit_sheets);
        let bytes = office_export::workbook_to_xlsx(&workbook).expect("export xlsx");
        std::fs::write(path, bytes).expect("write xlsx");
    }
}

/// 把单元格编辑矩阵合并进工作簿副本（未编辑的表保持原样）。
fn merge_edits(
    workbook: &office::Workbook,
    edits: &HashMap<usize, Vec<Vec<String>>>,
) -> office::Workbook {
    let mut merged = workbook.clone();
    for (index, rows) in edits {
        if let Some(sheet) = merged.sheets.get_mut(*index) {
            sheet.rows.clone_from(rows);
        }
    }
    merged
}

#[allow(
    clippy::cast_precision_loss,
    clippy::too_many_lines,
    clippy::too_many_arguments
)] // 单一表格视图树
fn sheet_table(
    rows: Vec<Vec<String>>,
    editable: bool,
    editing_cell: Option<(usize, usize)>,
    cell_input: &gpui::Entity<InputState>,
    layout: Option<&SheetLayout>,
    lang: Lang,
    window: &Window,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    if rows.is_empty() {
        return config::empty_state(
            "file-spreadsheet",
            i18n::t(lang, "tools.office_editor.sheet_empty"),
            cx,
        );
    }
    let border = theme.border;
    let muted = theme.muted_foreground;
    let active = theme.accent;
    let cols = rows.iter().map(Vec::len).max().unwrap_or(0).max(1);
    let widths: Vec<f32> = (0..cols)
        .map(|col| {
            layout
                .and_then(|layout| layout.col_widths.get(col))
                .map_or(110.0, |chars| (chars.mul_add(7.2, 14.0)).clamp(48.0, 320.0))
        })
        .collect();
    let merges = layout.map_or_else(Vec::new, |layout| layout.merges.clone());
    let content_width = widths.iter().sum::<f32>() + 48.0;
    // `Scrollable` 的内容高度是 auto；给内部一个确定高度，uniform_list 的
    // `h_full` 才有底可依，否则数据行会整片空白（表头仍在）。
    let table_height = (config::viewport_size(window).1 - 250.0).max(160.0);
    let header = div()
        .flex()
        .h(px(24.))
        .w_full()
        .border_b_1()
        .border_color(border)
        .bg(theme.accent)
        .child(
            div()
                .w(px(48.))
                .flex_shrink_0()
                .px(px(6.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(muted),
        )
        .children((0..cols).map(|col| {
            div()
                .w(px(widths[col]))
                .flex_shrink_0()
                .px(px(6.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(muted)
                .child(column_letter(col))
                .into_any_element()
        }));
    let row_count = rows.len();
    let entity = cx.entity().downgrade();
    let input = cell_input.clone();
    let list = uniform_list("office-sheet-rows", row_count, move |range, _, _| {
        range
            .map(|index| {
                let row = &rows[index];
                let mut element = div()
                    .flex()
                    .h(px(24.))
                    .w_full()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .child(
                        div()
                            .w(px(48.))
                            .flex_shrink_0()
                            .px(px(6.))
                            .border_b_1()
                            .border_color(border)
                            .text_color(muted)
                            .child((index + 1).to_string()),
                    );
                let mut col = 0_usize;
                while col < cols {
                    let merge = merges.iter().find(|range| range.contains(index, col));
                    if let Some(range) = merge
                        && (range.row != index || range.col != col)
                    {
                        col += 1;
                        continue;
                    }
                    let span = merge.map_or(1, |range| range.col_span.max(1));
                    let width: f32 = widths[col..(col + span).min(cols)].iter().sum();
                    // 跨行合并按整块高度绘制，溢出的高度覆盖后续已跳过单元格的行。
                    let row_span = merge.map_or(1, |range| range.row_span.max(1));
                    let row_span = row_span.min(row_count - index);
                    let height = 24.0 * row_span as f32;
                    let value = row.get(col).cloned().unwrap_or_default();
                    if editing_cell == Some((index, col)) {
                        element = element.child(
                            div()
                                .id(SharedString::from(format!("office-cell-{index}-{col}")))
                                .test_support()
                                .flex()
                                .h(px(height))
                                .w(px(width))
                                .flex_shrink_0()
                                .items_center()
                                .px(px(2.))
                                .border_b_1()
                                .border_color(border)
                                .child(
                                    div()
                                        .id("office-cell-editor")
                                        .test_support()
                                        .w_full()
                                        .child(
                                            Input::new(&input)
                                                .small()
                                                .appearance(false)
                                                .cleanable(false)
                                                .h(px((height - 2.0).max(22.))),
                                        ),
                                ),
                        );
                    } else {
                        let weak = entity.clone();
                        element = element.child(
                            div()
                                .id(SharedString::from(format!("office-cell-{index}-{col}")))
                                .test_support()
                                .flex()
                                .h(px(height))
                                .w(px(width))
                                .flex_shrink_0()
                                .items_center()
                                .px(px(6.))
                                .border_b_1()
                                .border_color(border)
                                .truncate()
                                .when(editable, |this| {
                                    this.cursor(gpui::CursorStyle::IBeam)
                                        .hover(move |style| style.bg(active))
                                        .on_click(move |_, window, cx| {
                                            let _ = weak.update(cx, |this, cx| {
                                                if let Some(view) = this.office_mut() {
                                                    view.begin_cell_edit(index, col, window, cx);
                                                }
                                            });
                                        })
                                })
                                .child(value),
                        );
                    }
                    col += span;
                }
                element.into_any_element()
            })
            .collect::<Vec<_>>()
    })
    .h_full()
    .w(px(content_width));
    div()
        .flex()
        .flex_1()
        .min_h_0()
        .overflow_x_scrollbar()
        .child(
            div()
                .flex()
                .flex_col()
                .h(px(table_height))
                .w(px(content_width))
                .child(header)
                .child(div().flex_1().min_h_0().child(list)),
        )
        .into_any_element()
}

fn column_letter(index: usize) -> String {
    let mut value = index + 1;
    let mut letters = String::new();
    while value > 0 {
        let digit = (value - 1) % 26;
        letters.insert(0, char::from(b'A' + u8::try_from(digit).unwrap_or(0)));
        value = (value - 1) / 26;
    }
    letters
}

fn word_body(
    word: &WordDoc,
    layout: Option<&WordLayout>,
    images: Option<&HashMap<String, Arc<gpui::RenderImage>>>,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    if let Some(layout) = layout
        && !layout.blocks.is_empty()
    {
        return word_layout_body(layout, images, lang, cx);
    }
    let theme = cx.theme();
    let mut body = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .p(px(18.))
        .text_color(theme.foreground);
    for block in &word.blocks {
        match block {
            WordBlock::Heading { level, text } => {
                let size = match level {
                    1 => 24.,
                    2 => 20.,
                    3 => 17.,
                    4 => 15.,
                    _ => 14.,
                };
                body = body.child(
                    div()
                        .text_size(px(size))
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(text.clone()),
                );
            }
            WordBlock::Paragraph(text) => {
                body = body.child(div().text_size(gpui::rems(1.0)).child(text.clone()));
            }
            WordBlock::ListItem(text) => {
                body = body.child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(6.))
                        .text_size(gpui::rems(1.0))
                        .child("•")
                        .child(text.clone()),
                );
            }
            WordBlock::Table(rows) => {
                let mut table = div()
                    .flex()
                    .flex_col()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .overflow_hidden();
                for row in rows {
                    let mut row_el = div()
                        .flex()
                        .w_full()
                        .border_b_1()
                        .border_color(theme.border);
                    for cell in row {
                        row_el = row_el.child(
                            div()
                                .flex_1()
                                .min_w(px(64.))
                                .px(px(8.))
                                .py(px(4.))
                                .text_size(gpui::rems(12.0 / 15.0))
                                .child(cell.clone()),
                        );
                    }
                    table = table.child(row_el);
                }
                body = body.child(table);
            }
        }
    }
    if word.truncated {
        body = body.child(
            div()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(i18n::t_with(
                    lang,
                    "tools.office_editor.word_truncated",
                    &[("count", &office::MAX_WORD_BLOCKS.to_string())],
                )),
        );
    }
    div()
        .id("office-word")
        .flex()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .child(body)
        .into_any_element()
}

/// Word 版式渲染：标题/对齐/缩进/段间距/字符样式/表格跨列底纹/嵌入图片。
#[allow(clippy::too_many_lines, clippy::cast_precision_loss)]
fn word_layout_body(
    layout: &WordLayout,
    images: Option<&HashMap<String, Arc<gpui::RenderImage>>>,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let page_bg = if theme.background.l > 0.5 {
        gpui::white()
    } else {
        theme.popover
    };
    let mut page = div()
        .id("office-word-layout-page")
        .test_support()
        .role(gpui::Role::Document)
        .aria_label(if matches!(lang, Lang::EnUs) {
            "Word document layout"
        } else {
            "Word 文档版式"
        })
        .flex()
        .flex_col()
        .gap(px(2.))
        .w_full()
        .max_w(px(860.))
        .p(px(28.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border)
        .bg(page_bg)
        .text_color(theme.foreground);
    for (index, block) in layout.blocks.iter().enumerate() {
        let block_el = match block {
            LayoutBlock::Paragraph(paragraph) => {
                let content = word_layout_paragraph(paragraph, images, cx);
                let tag = if paragraph.level > 0 {
                    "office-word-heading"
                } else {
                    "office-word-paragraph"
                };
                let element = div()
                    .id(SharedString::from(format!("{tag}-{index}")))
                    .test_support()
                    .when(paragraph.level > 0, |this| this.role(gpui::Role::Heading))
                    .child(content);
                div()
                    .id(SharedString::from(format!("office-word-block-{index}")))
                    .test_support()
                    .w_full()
                    .child(element)
                    .into_any_element()
            }
            LayoutBlock::Table { rows } => word_layout_table(rows, images, cx)
                .id(SharedString::from(format!("office-word-block-{index}")))
                .test_support()
                .into_any_element(),
        };
        page = page.child(block_el);
    }
    if layout.truncated {
        page = page.child(
            div()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(i18n::t_with(
                    lang,
                    "tools.office_editor.word_truncated",
                    &[("count", &office::MAX_WORD_BLOCKS.to_string())],
                )),
        );
    }
    div()
        .id("office-word")
        .flex()
        .flex_1()
        .min_h_0()
        .justify_center()
        .overflow_y_scroll()
        .p(px(12.))
        .child(page)
        .into_any_element()
}

#[allow(clippy::cast_precision_loss, clippy::too_many_lines)]
fn word_layout_paragraph(
    paragraph: &LayoutParagraph,
    images: Option<&HashMap<String, Arc<gpui::RenderImage>>>,
    cx: &Context<ToolView>,
) -> gpui::Div {
    let theme = cx.theme();
    let (default_size, default_weight) = match paragraph.level {
        1 => (24., FontWeight::SEMIBOLD),
        2 => (20., FontWeight::SEMIBOLD),
        3 => (17., FontWeight::SEMIBOLD),
        4 => (15., FontWeight::SEMIBOLD),
        5 | 6 => (14.5, FontWeight::SEMIBOLD),
        _ => (14., FontWeight::NORMAL),
    };
    let before = (paragraph.space_before_twips as f32 / 15.0).clamp(0., 48.);
    let after = (paragraph.space_after_twips as f32 / 15.0).clamp(0., 48.);
    let indent = (paragraph.indent_left_twips as f32 / 15.0).clamp(0., 220.)
        + if paragraph.list { 12. } else { 0. };
    let align = paragraph.align;
    let visible_images: Vec<&Run> = paragraph
        .runs
        .iter()
        .filter(|run| {
            run.image
                .as_deref()
                .is_some_and(|key| images.is_some_and(|map| map.contains_key(key)))
        })
        .collect();
    let text_runs: Vec<&Run> = paragraph
        .runs
        .iter()
        .filter(|run| !visible_images.iter().any(|shown| std::ptr::eq(*shown, *run)))
        .collect();

    let mut content = div().w_full();
    if text_runs.is_empty() && visible_images.is_empty() {
        content = content.child(div().h(px(4.)));
    } else {
        content = content
            .flex()
            .flex_col()
            .gap(px(6.))
            .when(matches!(align, Alignment::Center), |this| {
                this.items_center()
            })
            .when(matches!(align, Alignment::Right), |this| {
                this.items_end()
            });
        for image_run in visible_images {
            let Some(key) = image_run.image.as_deref() else {
                continue;
            };
            let Some(image) = images.and_then(|map| map.get(key)) else {
                continue;
            };
            let width = image_run
                .image_width_pt
                .map_or(360., |pt| (pt * 1.2).clamp(40., 720.));
            let height = image_run
                .image_height_pt
                .map_or(width * 0.62, |pt| (pt * 1.2).clamp(24., 900.));
            content = content.child(
                div()
                    .id(SharedString::from(format!("office-word-image-{key}")))
                    .test_support()
                    .w(px(width))
                    .h(px(height))
                    .rounded(px(4.))
                    .border_1()
                    .border_color(theme.border)
                    .overflow_hidden()
                    .child(
                        img(image.clone())
                            .size_full()
                            .object_fit(ObjectFit::Contain),
                    ),
            );
        }
        if !text_runs.is_empty() {
            content = content.child(word_runs_element(
                &text_runs,
                default_size,
                default_weight,
                align,
                cx,
            ));
        }
    }

    if paragraph.list {
        content = div()
            .flex()
            .w_full()
            .items_start()
            .gap(px(8.))
            .child(
                div()
                    .text_size(px(default_size))
                    .text_color(theme.muted_foreground)
                    .child("•"),
            )
            .child(div().flex_1().min_w_0().child(content));
    }

    div()
        .w_full()
        .pl(px(indent))
        .pt(px(before))
        .pb(px((after + 6.).max(4.)))
        .child(content)
}

/// 段落内文字 runs：同字号合并为单个 `StyledText`，混合字号按 run 分块保留行内流向。
#[allow(clippy::cast_precision_loss)]
fn word_runs_element(
    runs: &[&Run],
    default_size: f32,
    default_weight: FontWeight,
    align: Alignment,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let run_size = |run: &Run| {
        run.style.size_half_points.map_or(default_size, |half_points| {
            (f32::from(half_points) / 2. * 1.25).clamp(9., 48.)
        })
    };
    let uniform = runs
        .iter()
        .all(|run| (run_size(run) - default_size).abs() < 0.01);
    let justify = |element: gpui::Div| match align {
        Alignment::Center => element.justify_center(),
        Alignment::Right => element.justify_end(),
        Alignment::Justify => element.justify_between(),
        Alignment::Left => element.justify_start(),
    };
    if uniform {
        let mut text = String::new();
        let mut highlights = Vec::new();
        for run in runs {
            let start = text.len();
            text.push_str(&run.text);
            let end = text.len();
            if start >= end {
                continue;
            }
            if let Some(style) = word_highlight(run, default_weight, theme.foreground) {
                highlights.push((start..end, style));
            }
        }
        let styled = StyledText::new(text).with_highlights(highlights);
        return justify(
            div()
                .w_full()
                .text_size(px(default_size))
                .line_height(px(default_size * 1.45))
                .child(styled),
        )
        .into_any_element();
    }
    let mut row = justify(div().flex().w_full().flex_wrap().items_baseline());
    for run in runs {
        if run.text.is_empty() {
            continue;
        }
        let size = run_size(run);
        let styled = StyledText::new(run.text.clone());
        let styled = if let Some(style) = word_highlight(run, default_weight, theme.foreground) {
            let len = run.text.len();
            styled.with_highlights(vec![(0..len, style)])
        } else {
            styled
        };
        row = row.child(
            div()
                .text_size(px(size))
                .line_height(px(size * 1.45))
                .child(styled),
        );
    }
    row.into_any_element()
}

fn word_highlight(
    run: &Run,
    default_weight: FontWeight,
    default_color: gpui::Hsla,
) -> Option<HighlightStyle> {
    if !run.style.bold
        && !run.style.italic
        && !run.style.underline
        && !run.style.strike
        && run.style.color.is_none()
        && run.style.highlight.is_none()
    {
        return None;
    }
    let color = run
        .style
        .color
        .as_deref()
        .and_then(office_hex_color)
        .unwrap_or(default_color);
    let weight = if run.style.bold {
        if default_weight == FontWeight::SEMIBOLD || default_weight == FontWeight::BOLD {
            Some(FontWeight::BOLD)
        } else {
            Some(FontWeight::SEMIBOLD)
        }
    } else {
        None
    };
    Some(HighlightStyle {
        color: Some(color),
        font_weight: weight,
        font_style: run.style.italic.then_some(FontStyle::Italic),
        background_color: run
            .style
            .highlight
            .as_deref()
            .and_then(office_hex_color),
        underline: run.style.underline.then_some(UnderlineStyle {
            thickness: px(1.),
            color: Some(color),
            wavy: false,
        }),
        strikethrough: run.style.strike.then_some(StrikethroughStyle {
            thickness: px(1.),
            color: Some(color),
        }),
        ..HighlightStyle::default()
    })
}

fn office_hex_color(value: &str) -> Option<gpui::Hsla> {
    let raw = value.trim().trim_start_matches('#');
    if raw.len() != 6 || !raw.chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(raw, 16).ok().map(|hex| gpui::rgb(hex).into())
}

fn word_layout_table(
    rows: &[Vec<office_layout::LayoutCell>],
    images: Option<&HashMap<String, Arc<gpui::RenderImage>>>,
    cx: &Context<ToolView>,
) -> gpui::Div {
    let theme = cx.theme();
    let mut table = div().w_full().pb(px(10.));
    for (row_index, row_cells) in rows.iter().enumerate() {
        let mut line = div().flex().w_full().items_stretch();
        for (column, cell) in row_cells.iter().enumerate() {
            let mut cell_el = div()
                .id(SharedString::from(format!(
                    "office-word-cell-{row_index}-{column}"
                )))
                .test_support()
                .flex_grow(f32::from(cell.span.max(1)))
                .min_w(px(70.))
                .flex()
                .flex_col()
                .gap(px(4.))
                .px(px(8.))
                .py(px(6.))
                .border_1()
                .border_color(theme.border);
            if let Some(shading) = cell.shading.as_deref().and_then(office_hex_color) {
                cell_el = cell_el.bg(shading).text_color(gpui::black());
            } else if row_index == 0 {
                cell_el = cell_el.bg(theme.secondary);
            }
            for paragraph in &cell.paragraphs {
                cell_el = cell_el.child(word_layout_paragraph(paragraph, images, cx));
            }
            line = line.child(cell_el);
        }
        table = table.child(line);
    }
    table
}

fn legacy_body(extension: &str, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(8.))
                .max_w(px(560.))
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .p(px(20.))
                .child(
                    div()
                        .text_size(gpui::rems(1.0))
                        .font_weight(gpui::FontWeight::BOLD)
                        .child(i18n::t(lang, "tools.office_editor.legacy_title")),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.office_editor.legacy_desc")),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(format!(".{extension}")),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .child(i18n::t(lang, "tools.office_editor.legacy_step1")),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .child(i18n::t(lang, "tools.office_editor.legacy_step2")),
                )
                .child(
                    div()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .child(i18n::t(lang, "tools.office_editor.legacy_step3")),
                ),
        )
        .into_any_element()
}

fn error_text(lang: Lang, error: &OfficeError) -> String {
    match error {
        OfficeError::TooLarge(size) => i18n::t_with(
            lang,
            "tools.office_editor.err_file_too_large",
            &[
                ("size", &human_bytes(*size)),
                ("max", &human_bytes(MAX_OFFICE_BYTES)),
            ],
        ),
        OfficeError::Unsupported(extension) => i18n::t_with(
            lang,
            "tools.office_editor.unsupported",
            &[("ext", extension)],
        ),
        OfficeError::Parse(message) => i18n::t_with(
            lang,
            "tools.office_editor.load_error",
            &[("message", message)],
        ),
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::merge_edits;
    use crate::logic::office::{self, OfficeDoc, SheetData, Workbook};
    use crate::logic::office_export;

    fn workbook() -> Workbook {
        Workbook {
            sheets: vec![
                SheetData {
                    name: "One".to_string(),
                    rows: vec![vec!["a".to_string(), "b".to_string()]],
                    total_rows: 1,
                    total_cols: 2,
                    truncated: false,
                },
                SheetData {
                    name: "Two".to_string(),
                    rows: vec![vec!["keep".to_string()]],
                    total_rows: 1,
                    total_cols: 1,
                    truncated: false,
                },
            ],
            truncated: false,
        }
    }

    #[test]
    fn merged_edits_only_touch_edited_sheet() {
        let original = workbook();
        let mut edits = HashMap::new();
        edits.insert(0, vec![vec!["edited".to_string(), "2".to_string()]]);
        let merged = merge_edits(&original, &edits);
        assert_eq!(merged.sheets[0].rows[0], vec!["edited", "2"]);
        assert_eq!(merged.sheets[1].rows[0], vec!["keep"]);
        // 原工作簿不被就地改写。
        assert_eq!(original.sheets[0].rows[0], vec!["a", "b"]);

        let bytes = office_export::workbook_to_xlsx(&merged).expect("export");
        let OfficeDoc::Sheet(roundtrip) = office::load_office(&bytes, "xlsx").expect("reload")
        else {
            panic!("xlsx should parse as a workbook");
        };
        assert_eq!(roundtrip.sheets.len(), 2, "导出保留全部工作表");
        assert_eq!(roundtrip.sheets[0].rows[0], vec!["edited", "2"]);
        assert_eq!(roundtrip.sheets[1].rows[0], vec!["keep"]);
    }

    #[test]
    fn short_rows_keep_edited_columns() {
        let mut edit = vec![vec!["a".to_string()]];
        if let Some(row) = edit.first_mut() {
            row.resize(3, String::new());
            row[2] = "c".to_string();
        }
        let mut edits = HashMap::new();
        edits.insert(0, edit);
        let merged = merge_edits(&workbook(), &edits);
        assert_eq!(merged.sheets[0].rows[0], vec!["a", "", "c"]);
    }
}
