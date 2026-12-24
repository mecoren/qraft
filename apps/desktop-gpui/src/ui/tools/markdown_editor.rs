//! Markdown 编辑器（GPUI）：源码编辑 + 受限实时预览 + 标记插入工具栏。
//!
//! Tauri 版是 `TipTap` 所见即所得；GPUI 没有 JS 运行时，按 CAP-04 的 CAP-B
//! 档交付源码 + 预览。预览支持标题/列表/表格/代码/引用等块；行间/行内公式用
//! RaTeX（KaTeX 移植）栅格化，Mermaid 围栏用纯 Rust 渲染为 SVG 再栅格化，
//! 本地图片按相对 Markdown 文件的路径加载（远程 URL 不联网，显示占位符）。
//! 内联 HTML、TipTap 式所见即所得仍不在范围内。
//!
//! 文件读写沿用文本编辑器的安全口径：打开记录 mtime，保存前发现磁盘变化
//! 先拦截一次，再次保存才覆盖；所有读写在后台线程执行。

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::menu::{ContextMenuExt as _, PopupMenuItem};
use gpui::component::resizable::{ResizableState, h_resizable, resizable_panel};
use gpui::component::scroll::ScrollableElement as _;
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::{ActiveTheme, Icon, IndexPath, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    TestSupportExt as _,
    AnyElement, AppContext as _, Context, Entity, Focusable as _, FontStyle, FontWeight,
    HighlightStyle, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, ParentElement,
    ScrollHandle, SharedString, StatefulInteractiveElement, StrikethroughStyle, Styled,
    StyledImage, StyledText, Subscription, Task, Window, div, img, px, rgb,
};
use qraft_runtime::media::text_encoding::{
    ENCODING_IDS, decode_text, detect_encoding, encode_text,
};
use qraft_runtime::store::config::{ConfigStore as _, JsonConfigStore};
use serde::{Deserialize, Serialize};

use qraft_editor_gpui::{CodeEditor, CodeEditorState, CodeEditorState as EditorState};
use crate::i18n::{self, Lang};
use crate::logic::markdown::{self, Block, InlineRun};
use crate::logic::markdown_ext;
use crate::logic::units::human_bytes;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 预览块解析：剥离 front matter 与内联 HTML/alert 预处理后交给共享解析器。
fn preview_blocks(source: &str, lang: Lang) -> Vec<Block> {
    let (_, body) = markdown_ext::preview_markdown(source, lang);
    markdown::parse_markdown(&body)
}

/// 单文件读取上限（与 Tauri `EDITOR_FILE_MAX_BYTES` 一致）；超过后提示改用文本编辑器的大文件只读视图。
const MAX_BYTES: u64 = 20 * 1024 * 1024;
const MARKDOWN_EXTENSIONS: [&str; 2] = ["md", "markdown"];
/// 文档工作区持久化槽位（与 Tauri `MD_DOCS_CONFIG_KEY` 同槽，双壳共享）。
const DOCS_CONFIG_KEY: &str = "tool_prefs.markdown_preview_docs_v1";
/// 大纲/界面偏好持久化槽位（GPUI 自有；Tauri 存在 localStorage `qraft_markdown_preview_v1`）。
const UI_CONFIG_KEY: &str = "tool_prefs.markdown_editor_ui_v1";
/// 大纲栏默认宽度（与 Tauri `markdownEditorStore.outlineWidth` 一致）。
const OUTLINE_WIDTH_DEFAULT: f32 = 208.0;
/// 大纲栏可拖拽宽度范围。
const OUTLINE_WIDTH_MIN: f32 = 160.0;
const OUTLINE_WIDTH_MAX: f32 = 420.0;
/// 文档工作区写盘防抖窗口。
const PERSIST_DEBOUNCE_MS: u64 = 400;
/// 未命名文档标题最大显示长度。
const TITLE_MAX: usize = 32;
/// 内容派生标题的最小字符数。
const TITLE_MIN_CHARS: usize = 3;

/// 后台读取结果。
struct LoadedDoc {
    path: PathBuf,
    text: String,
    mtime_ms: Option<u64>,
    encoding: String,
}

/// 打开文件失败的结构化原因。
#[derive(Debug)]
enum LoadError {
    TooLarge(String),
    Binary,
    Io(String),
}

/// 行间公式缓存键：公式、字号、DPI、前景色任一变化都会重新栅格化。
#[derive(Clone, PartialEq, Eq, Hash)]
struct MathCacheKey {
    latex: String,
    font_bits: u32,
    dpr_bits: u32,
    color: [u8; 4],
}

/// 已栅格化的公式（逻辑尺寸，单位 px）。
#[derive(Clone)]
struct MathImage {
    image: Arc<gpui::RenderImage>,
    width: f32,
    height: f32,
}

/// Mermaid 图缓存键：源码、主题明暗、DPI。
#[derive(Clone, PartialEq, Eq, Hash)]
struct MermaidCacheKey {
    source: String,
    dark: bool,
    dpr_bits: u32,
}

/// 公式渲染缓存上限；编辑长文档时避免无限增长。
const MATH_CACHE_MAX: usize = 256;
/// 行间公式字号（px/em）。
const MATH_FONT_SIZE: f32 = 16.0;

/// 预览排版主题（与 Tauri `markdownEditorStore.THEME_ITEMS` 同一组 id）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PreviewTheme {
    Qraft,
    Github,
    Newsprint,
    Pixyll,
    Night,
}

impl PreviewTheme {
    const ALL: [Self; 5] = [
        Self::Qraft,
        Self::Github,
        Self::Newsprint,
        Self::Pixyll,
        Self::Night,
    ];

    const fn label_key(self) -> &'static str {
        match self {
            Self::Qraft => "tools.markdown_editor.theme_qraft",
            Self::Github => "tools.markdown_editor.theme_github",
            Self::Newsprint => "tools.markdown_editor.theme_newsprint",
            Self::Pixyll => "tools.markdown_editor.theme_pixyll",
            Self::Night => "tools.markdown_editor.theme_night",
        }
    }

    fn from_label(lang: Lang, label: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|theme| i18n::t(lang, theme.label_key()) == label)
    }
}

/// 主区视图模式：分屏（当前默认）/ 仅源码 / 仅预览。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkdownViewMode {
    Split,
    Source,
    Preview,
}

/// 预览区配色（由 [`PreviewTheme`] 派生，避免排版主题与壳主题耦合）。
#[derive(Clone)]
struct PreviewStyle {
    background: gpui::Hsla,
    foreground: gpui::Hsla,
    muted: gpui::Hsla,
    border: gpui::Hsla,
    accent: gpui::Hsla,
    primary: gpui::Hsla,
    mono: SharedString,
}

impl PreviewStyle {
    fn resolve(theme: PreviewTheme, cx: &gpui::component::Theme) -> Self {
        let mono = cx.mono_font_family.clone();
        if theme == PreviewTheme::Qraft {
            return Self {
                background: cx.background,
                foreground: cx.foreground,
                muted: cx.muted_foreground,
                border: cx.border,
                accent: cx.accent,
                primary: cx.primary,
                mono,
            };
        }
        let (background, foreground, muted, border, accent, primary) = match theme {
            PreviewTheme::Github => (
                0x00FF_FFFF,
                0x001F_2328,
                0x0065_6D76,
                0x00D0_D7DE,
                0x00F6_F8FA,
                0x0009_69DA,
            ),
            PreviewTheme::Newsprint => (
                0x00F5_F2E8,
                0x001B_1B1B,
                0x005B_5B5B,
                0x00D8_D0BD,
                0x00EC_E7D8,
                0x008B_3A1A,
            ),
            PreviewTheme::Pixyll => (
                0x00FF_FFFF,
                0x0033_3333,
                0x0077_7777,
                0x00EE_EEEE,
                0x00F7_F7F7,
                0x0000_88CC,
            ),
            PreviewTheme::Night => (
                0x0016_181D,
                0x00E6_E6E6,
                0x009A_A0A6,
                0x002C_313A,
                0x0023_2730,
                0x007A_A2F7,
            ),
            PreviewTheme::Qraft => unreachable!(),
        };
        Self {
            background: gpui::Hsla::from(rgb(background)),
            foreground: gpui::Hsla::from(rgb(foreground)),
            muted: gpui::Hsla::from(rgb(muted)),
            border: gpui::Hsla::from(rgb(border)),
            accent: gpui::Hsla::from(rgb(accent)),
            primary: gpui::Hsla::from(rgb(primary)),
            mono,
        }
    }
}

/// 大纲条目：标题级别、文本、源码行号（0 基）与预览块下标。
#[derive(Clone, Debug, PartialEq, Eq)]
struct OutlineItem {
    level: u8,
    text: String,
    line: usize,
    block_index: usize,
}

/// 单个 Markdown 文档（Tab）。
#[derive(Clone, Debug)]
struct MdTab {
    id: String,
    title: String,
    auto_title: Option<String>,
    pinned: bool,
    content: String,
    path: Option<PathBuf>,
    mtime_ms: Option<u64>,
    saved_content: String,
    dirty: bool,
    conflict: bool,
    encoding: Option<String>,
}

impl MdTab {
    fn draft(id: String, auto_title: String, content: String) -> Self {
        let derived = derive_md_title(&content);
        let title = derived.unwrap_or_else(|| auto_title.clone());
        let saved_content = if content.is_empty() {
            String::new()
        } else {
            content.clone()
        };
        Self {
            id,
            title,
            auto_title: Some(auto_title),
            pinned: false,
            content,
            path: None,
            mtime_ms: None,
            saved_content,
            dirty: false,
            conflict: false,
            encoding: None,
        }
    }
}

/// Markdown 字数统计（口径与 Tauri `computeStats` 一致）。
#[derive(Clone, Copy, Debug, Default)]
struct MdStats {
    words: usize,
    chars: usize,
    lines: usize,
    minutes: usize,
}

/// 关闭 Tab 的确认请求：未保存文档走 `close-tab` 三选，固定 Tab 走 `close-pinned` 二选。
#[derive(Clone, Debug)]
struct MdCloseRequest {
    id: String,
    pinned: bool,
}

/// 持久化文档形状（字段与 Tauri `MdDoc` 一致，camelCase）。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedDoc {
    #[serde(default)]
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    auto_title: Option<String>,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    encoding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mtime_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    saved_content: Option<String>,
}

/// 持久化文档工作区。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedDocs {
    #[serde(default)]
    docs: Vec<PersistedDoc>,
    #[serde(default)]
    active_doc_id: Option<String>,
}

/// 持久化的大纲/界面偏好（字段与 Tauri `markdownEditorStore` 同名 camelCase）。
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct PersistedUi {
    #[serde(default = "default_outline_width", rename = "outlineWidth")]
    width: f32,
    #[serde(default = "default_true", rename = "outlineOpen")]
    open: bool,
    #[serde(default = "default_true", rename = "outlineListOpen")]
    list_open: bool,
}

impl Default for PersistedUi {
    fn default() -> Self {
        Self {
            width: OUTLINE_WIDTH_DEFAULT,
            open: true,
            list_open: true,
        }
    }
}

const fn default_outline_width() -> f32 {
    OUTLINE_WIDTH_DEFAULT
}

const fn default_true() -> bool {
    true
}

/// 大纲栏宽度夹取到可拖拽范围；非有限值回退默认宽度。
const fn clamp_outline_width(width: f32) -> f32 {
    if width.is_finite() {
        width.clamp(OUTLINE_WIDTH_MIN, OUTLINE_WIDTH_MAX)
    } else {
        OUTLINE_WIDTH_DEFAULT
    }
}

/// 测试环境未显式指定隔离配置时禁用文档工作区持久化，避免读写真实用户配置。
#[allow(clippy::missing_const_for_fn)]
fn markdown_docs_enabled() -> bool {
    #[cfg(test)]
    {
        std::env::var_os("QRAFT_GPUI_MARKDOWN_CONFIG").is_some()
    }
    #[cfg(not(test))]
    {
        true
    }
}

/// 文档工作区配置存储；测试可用 `QRAFT_GPUI_MARKDOWN_CONFIG` 指向隔离文件。
fn markdown_docs_store() -> JsonConfigStore {
    #[cfg(test)]
    {
        if let Some(path) = std::env::var_os("QRAFT_GPUI_MARKDOWN_CONFIG") {
            return JsonConfigStore::new(PathBuf::from(path));
        }
    }
    JsonConfigStore::load()
}

/// Markdown 编辑器视图状态。
#[allow(clippy::struct_excessive_bools)]
pub struct MarkdownEditorView {
    lang: Lang,
    source: gpui::Entity<EditorState>,
    blocks: Vec<Block>,
    front_matter: Vec<markdown_ext::FrontMatterEntry>,
    tabs: Vec<MdTab>,
    active: usize,
    next_tab_seq: u64,
    tabs_scroll: ScrollHandle,
    docs_ready: bool,
    docs_touched: bool,
    docs_task: Option<Task<()>>,
    ui_persist_task: Option<Task<()>>,
    hydrate_task: Option<Task<()>>,
    path: Option<PathBuf>,
    mtime_ms: Option<u64>,
    /// 最近一次已保存/载入的文本；用于判断脏标并避免载入时误标脏。
    baseline: String,
    dirty: bool,
    /// 已检测到磁盘外部修改；保存前需用户选择覆盖 / 重载 / 对比。
    conflict: bool,
    /// 二进制文件被拦截时的路径；错误条提供「仍要打开」入口。
    pending_force_path: Option<PathBuf>,
    status: Option<String>,
    error: Option<String>,
    preview_generation: u64,
    preview_task: Option<Task<()>>,
    load_task: Option<Task<()>>,
    preview_scroll: ScrollHandle,
    preview_theme: PreviewTheme,
    theme_select: gpui::Entity<SelectState<SearchableVec<String>>>,
    view_mode: MarkdownViewMode,
    outline_open: bool,
    outline_list_open: bool,
    outline_resizable: gpui::Entity<ResizableState>,
    outline_width: f32,
    active_outline: Option<usize>,
    /// 关闭确认请求（固定 Tab / 未保存 Tab）。
    pending_close: Option<MdCloseRequest>,
    /// 「保存并关闭」的收尾：保存成功后按 Tab id 关闭。
    close_after_save: Option<String>,
    /// 重命名 Tab 的目标与输入框实体。
    rename_target: Option<String>,
    rename_input: Option<Entity<CodeEditorState>>,
    rename_sub: Option<Subscription>,
    /// 活动文档字数统计（输入 / 切换 / 载入时更新）。
    stats: MdStats,
    last_cursor: (usize, usize),
    last_selection: Option<(usize, usize)>,
    _source_observe: Option<Subscription>,
    _theme_sub: Subscription,
    /// 行间公式栅格化缓存（只在 UI 线程访问，用 `RefCell` 兼容 `&self` 渲染）。
    math_cache: RefCell<HashMap<MathCacheKey, Option<MathImage>>>,
    /// Mermaid SVG 栅格化缓存。
    mermaid_cache: RefCell<HashMap<MermaidCacheKey, Option<Arc<gpui::RenderImage>>>>,
    /// 预览表格单元格内联编辑（表序号、行含表头、列）；None 表示未编辑。
    table_editing: Option<(usize, usize, usize)>,
    table_input: Entity<InputState>,
    /// 预览 HTML 块内联编辑（块序号）；None 表示未编辑。
    html_editing: Option<usize>,
    html_input: Entity<InputState>,
    _input_sub: Subscription,
    _table_sub: Subscription,
    _html_sub: Subscription,
}

#[allow(clippy::needless_pass_by_ref_mut)]
impl MarkdownEditorView {
    /// 创建视图并订阅源码变化。
    #[allow(clippy::too_many_lines)]
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let source = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(true)
                .language("md")
                .placeholder(i18n::t(lang, "tools.markdown_editor.editor_placeholder"))
        });
        let input_sub = cx.subscribe_in(
            &source,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                let Some(view) = this.markdown_mut() else {
                    return;
                };
                let text = view.source.read(cx).value().to_string();
                view.apply_active_text(text);
                view.schedule_preview(window, cx);
                view.touch_docs(cx);
                cx.notify();
            },
        );
        let source_observe = cx.observe(&source, |this: &mut ToolView, _, cx| {
            let Some(view) = this.markdown_mut() else {
                return;
            };
            let (cursor, selection) = view.read_cursor_selection(cx);
            if cursor != view.last_cursor || selection != view.last_selection {
                view.last_cursor = cursor;
                view.last_selection = selection;
                cx.notify();
            }
        });
        let theme_labels: Vec<String> = PreviewTheme::ALL
            .iter()
            .map(|theme| i18n::t(lang, theme.label_key()).to_string())
            .collect();
        let theme_select = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(theme_labels),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let theme_sub = cx.subscribe(
            &theme_select,
            |this: &mut ToolView, _, event: &SelectEvent<SearchableVec<String>>, cx| {
                let SelectEvent::Confirm(Some(label)) = event else {
                    return;
                };
                let Some(view) = this.markdown_mut() else {
                    return;
                };
                if let Some(theme) = PreviewTheme::from_label(view.lang, label) {
                    view.preview_theme = theme;
                }
                cx.notify();
            },
        );
        let table_input = cx.new(|cx| InputState::new(window, cx));
        let table_sub = cx.subscribe_in(
            &table_input,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. })
                    && let Some(view) = this.markdown_mut()
                {
                    view.commit_table_edit(window, cx);
                }
            },
        );
        let html_input = cx.new(|cx| InputState::new(window, cx));
        let html_sub = cx.subscribe_in(
            &html_input,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. })
                    && let Some(view) = this.markdown_mut()
                {
                    view.commit_html_edit(window, cx);
                }
            },
        );
        let mut view = Self {
            lang,
            source,
            blocks: Vec::new(),
            front_matter: Vec::new(),
            tabs: vec![MdTab::draft(
                new_tab_id(1),
                "md-1".to_string(),
                String::new(),
            )],
            active: 0,
            next_tab_seq: 2,
            tabs_scroll: ScrollHandle::new(),
            docs_ready: false,
            docs_touched: false,
            docs_task: None,
            ui_persist_task: None,
            hydrate_task: None,
            path: None,
            mtime_ms: None,
            baseline: String::new(),
            dirty: false,
            conflict: false,
            pending_force_path: None,
            status: None,
            error: None,
            preview_generation: 0,
            preview_task: None,
            load_task: None,
            preview_scroll: ScrollHandle::new(),
            preview_theme: PreviewTheme::Qraft,
            theme_select,
            view_mode: MarkdownViewMode::Split,
            outline_open: true,
            outline_list_open: true,
            outline_resizable: cx.new(|_| ResizableState::default()),
            outline_width: OUTLINE_WIDTH_DEFAULT,
            active_outline: None,
            pending_close: None,
            close_after_save: None,
            rename_target: None,
            rename_input: None,
            rename_sub: None,
            stats: compute_stats(""),
            last_cursor: (1, 1),
            last_selection: None,
            _source_observe: Some(source_observe),
            _theme_sub: theme_sub,
            math_cache: RefCell::new(HashMap::new()),
            mermaid_cache: RefCell::new(HashMap::new()),
            table_editing: None,
            table_input,
            html_editing: None,
            html_input,
            _input_sub: input_sub,
            _table_sub: table_sub,
            _html_sub: html_sub,
        };
        view.spawn_hydrate(window, cx);
        if let Ok(path) = std::env::var("QRAFT_GPUI_MARKDOWN_SAMPLE") {
            view.docs_touched = true;
            view.load_path(Path::new(&path), window, cx);
        }
        view
    }

    /// 切换语言后更新视图内缓存的文案（编辑器占位、主题下拉），保留文档与编辑态。
    pub fn relocalize(
        &mut self,
        lang: Lang,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.lang = lang;
        let labels: Vec<String> = PreviewTheme::ALL
            .iter()
            .map(|theme| i18n::t(lang, theme.label_key()).to_string())
            .collect();
        let selected = PreviewTheme::ALL
            .iter()
            .position(|theme| *theme == self.preview_theme)
            .unwrap_or(0);
        self.theme_select.update(cx, |state, cx| {
            state.set_items(SearchableVec::new(labels), window, cx);
            state.set_selected_index(Some(IndexPath::default().row(selected)), window, cx);
        });
        self.source.update(cx, |state, cx| {
            state.set_placeholder(
                i18n::t(lang, "tools.markdown_editor.editor_placeholder"),
                window,
                cx,
            );
        });
        cx.notify();
    }

    /// 打开文件对话框选择 Markdown。
    fn pick_file(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                i18n::t(self.lang, "tools.markdown_editor.menu_open"),
                &MARKDOWN_EXTENSIONS,
            )
            .pick_file();
        if let Some(path) = picked {
            self.load_path(&path, window, cx);
        }
    }

    /// 文件关联/命令行入口。
    pub fn open_document_path(
        &mut self,
        path: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.load_path(path, window, cx);
    }

    /// 后台读取并应用 Markdown 文件；拖放与对话框共用。
    fn load_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<ToolView>) {
        self.error = None;
        self.pending_force_path = None;
        let path = path.to_path_buf();
        let error_path = path.clone();
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move { load_file(&path) })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.markdown_mut() else {
                    return;
                };
                match result {
                    Ok(doc) => view.apply_doc(doc, window, cx),
                    Err(error) => {
                        if matches!(error, LoadError::Binary) {
                            view.pending_force_path = Some(error_path);
                        }
                        view.error = Some(load_error_text(view.lang, &error));
                        cx.notify();
                    }
                }
            });
        }));
    }

    /// 「仍要打开」：跳过二进制检查，按编码有损解码后载入文档。
    pub fn force_open_path(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.error = None;
        self.pending_force_path = None;
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move { load_file_with_mode(&path, true) })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.markdown_mut() else {
                    return;
                };
                match result {
                    Ok(doc) => view.apply_doc(doc, window, cx),
                    Err(error) => {
                        view.error = Some(load_error_text(view.lang, &error));
                        cx.notify();
                    }
                }
            });
        }));
    }

    fn apply_doc(&mut self, doc: LoadedDoc, window: &mut Window, cx: &mut Context<ToolView>) {
        self.sync_active_tab(cx);
        let existing = self
            .tabs
            .iter()
            .position(|tab| tab.path.as_deref().is_some_and(|path| same_path(path, &doc.path)));
        let reuse_empty =
            existing.is_none() && self.tabs.get(self.active).is_some_and(|tab| {
                tab.path.is_none() && !tab.dirty && tab.content.is_empty()
            });
        let index = if let Some(index) = existing {
            index
        } else if reuse_empty {
            self.active
        } else {
            let seq = self.next_tab_seq;
            self.next_tab_seq += 1;
            self.tabs.push(MdTab {
                id: new_tab_id(seq),
                title: file_name(&doc.path),
                auto_title: None,
                pinned: false,
                content: String::new(),
                path: Some(doc.path.clone()),
                mtime_ms: doc.mtime_ms,
                saved_content: String::new(),
                dirty: false,
                conflict: false,
                encoding: None,
            });
            self.tabs.len() - 1
        };
        if let Some(tab) = self.tabs.get_mut(index) {
            tab.path = Some(doc.path.clone());
            tab.title = file_name(&doc.path);
            tab.auto_title = None;
            tab.content.clone_from(&doc.text);
            tab.saved_content.clone_from(&doc.text);
            tab.mtime_ms = doc.mtime_ms;
            tab.dirty = false;
            tab.conflict = false;
            tab.encoding = Some(doc.encoding);
        }
        self.active = index;
        self.path = Some(doc.path);
        self.mtime_ms = doc.mtime_ms;
        self.baseline.clone_from(&doc.text);
        self.set_preview_source(&doc.text);
        self.stats = compute_stats(&doc.text);
        self.source
            .update(cx, |state, cx| state.set_value(&doc.text, window, cx));
        let (cursor, selection) = self.read_cursor_selection(cx);
        self.last_cursor = cursor;
        self.last_selection = selection;
        self.pending_close = None;
        self.rename_target = None;
        self.rename_input = None;
        self.rename_sub = None;
        self.dirty = false;
        self.conflict = false;
        self.pending_force_path = None;
        self.status = None;
        self.error = None;
        self.active_outline = None;
        self.table_editing = None;
        self.html_editing = None;
        self.preview_scroll
            .set_offset(gpui::point(px(0.), px(0.)));
        self.scroll_active_tab_into_view();
        self.touch_docs(cx);
        cx.notify();
    }

    /// 当前活动文档的 Tab 记录。
    fn active_tab(&self) -> Option<&MdTab> {
        self.tabs.get(self.active)
    }

    /// 重建预览块与 front matter：剥离 YAML front matter、白名单内联 HTML 与
    /// GitHub alerts 后交给共享解析器。
    fn set_preview_source(&mut self, source: &str) {
        let (front_matter, body) = markdown_ext::preview_markdown(source, self.lang);
        self.front_matter = front_matter.unwrap_or_default();
        self.blocks = markdown::parse_markdown(&body);
    }

    /// 预览任务框点击：按任务序号回写源码并刷新预览。
    fn toggle_preview_task(
        &mut self,
        ordinal: usize,
        checked: bool,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let text = self.source.read(cx).value().to_string();
        let Some(next) = markdown_ext::toggle_task_by_ordinal(&text, ordinal, checked) else {
            return;
        };
        self.source
            .update(cx, |state, cx| state.set_value(next.clone(), window, cx));
        self.set_preview_source(&next);
        self.apply_active_text(next);
        self.touch_docs(cx);
        self.schedule_preview(window, cx);
        cx.notify();
    }

    /// 预览表格单元格点击：把复用输入框移入该格并聚焦。
    fn begin_table_edit(
        &mut self,
        table: usize,
        row: usize,
        col: usize,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if self.table_editing.is_some() {
            self.commit_table_edit(window, cx);
        }
        let text = self.source.read(cx).value().to_string();
        let value = markdown_ext::table_cell_text(&text, table, row, col).unwrap_or_default();
        self.table_editing = Some((table, row, col));
        self.table_input.update(cx, |state, cx| {
            state.set_value(value, window, cx);
            state.select_all(window, cx);
        });
        let handle = self.table_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// 提交表格单元格编辑：按表格序号/行列回写 Markdown 源码并刷新预览。
    fn commit_table_edit(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some((table, row, col)) = self.table_editing.take() else {
            return;
        };
        let value = self.table_input.read(cx).value().to_string();
        let text = self.source.read(cx).value().to_string();
        if let Some(next) = markdown_ext::replace_table_cell(&text, table, row, col, &value)
            && next != text
        {
            self.source
                .update(cx, |state, cx| state.set_value(next.clone(), window, cx));
            self.set_preview_source(&next);
            self.apply_active_text(next);
            self.touch_docs(cx);
            self.schedule_preview(window, cx);
        }
        cx.notify();
    }

    /// 预览 HTML 块点击：把复用输入框移入该块并聚焦。
    fn begin_html_edit(
        &mut self,
        ordinal: usize,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if self.html_editing.is_some() {
            self.commit_html_edit(window, cx);
        }
        let text = self.source.read(cx).value().to_string();
        let value = markdown_ext::html_block_text(&text, ordinal).unwrap_or_default();
        self.html_editing = Some(ordinal);
        self.html_input.update(cx, |state, cx| {
            state.set_value(value, window, cx);
            state.select_all(window, cx);
        });
        let handle = self.html_input.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    /// 提交 HTML 块编辑：按块序号回写 Markdown 源码并刷新预览。
    fn commit_html_edit(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(ordinal) = self.html_editing.take() else {
            return;
        };
        let value = self.html_input.read(cx).value().to_string();
        let text = self.source.read(cx).value().to_string();
        if let Some(next) = markdown_ext::replace_html_block(&text, ordinal, &value)
            && next != text
        {
            self.source
                .update(cx, |state, cx| state.set_value(next.clone(), window, cx));
            self.set_preview_source(&next);
            self.apply_active_text(next);
            self.touch_docs(cx);
            self.schedule_preview(window, cx);
        }
        cx.notify();
    }

    /// Tab 显示顺序：固定 Tab 在前，其余按创建顺序。
    fn display_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.tabs.len()).collect();
        order.sort_by_key(|index| (!self.tabs[*index].pinned, *index));
        order
    }

    fn scroll_active_tab_into_view(&self) {
        if let Some(position) = self
            .display_order()
            .iter()
            .position(|index| *index == self.active)
        {
            self.tabs_scroll.scroll_to_item(position);
        }
    }

    /// 读取源码编辑器的光标与选区（1-based 行列；选区为字节区间）。
    fn read_cursor_selection(
        &self,
        cx: &Context<ToolView>,
    ) -> ((usize, usize), Option<(usize, usize)>) {
        let state = self.source.read(cx);
        let position = state.cursor_position();
        let range = state.selected_range();
        let selection = (!range.is_empty()).then_some((range.start, range.end));
        (
            (position.line as usize + 1, position.character as usize + 1),
            selection,
        )
    }

    /// 输入变化同步到当前 Tab 记录（标题 / 脏标 / 草稿内容 / 统计）。
    fn apply_active_text(&mut self, text: String) {
        self.dirty = text != self.baseline;
        self.conflict = false;
        self.stats = compute_stats(&text);
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.content = text;
            tab.dirty = self.dirty;
            tab.conflict = false;
            if tab.path.is_none()
                && let Some(auto_title) = tab.auto_title.clone()
            {
                tab.title = derive_md_title(&tab.content).unwrap_or(auto_title);
            }
        }
    }

    /// 把活动编辑器实时内容与元数据写回 Tab 记录。
    fn sync_active_tab(&mut self, cx: &gpui::App) {
        let text = self.source.read(cx).value().to_string();
        let conflict = self.conflict;
        self.apply_active_text(text);
        self.conflict = conflict;
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.path.clone_from(&self.path);
            tab.mtime_ms = self.mtime_ms;
            tab.saved_content.clone_from(&self.baseline);
            tab.dirty = self.dirty;
            tab.conflict = self.conflict;
            if let Some(path) = &self.path {
                tab.title = file_name(path);
                tab.auto_title = None;
            }
        }
    }

    /// 把指定 Tab 载入编辑器与视图字段（调用方保证原活动 Tab 已同步）。
    fn activate_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(tab) = self.tabs.get(index).cloned() else {
            return;
        };
        self.active = index;
        self.path.clone_from(&tab.path);
        self.mtime_ms = tab.mtime_ms;
        self.baseline.clone_from(&tab.saved_content);
        self.dirty = tab.content != tab.saved_content;
        self.conflict = tab.conflict;
        self.set_preview_source(&tab.content);
        self.stats = compute_stats(&tab.content);
        self.source
            .update(cx, |state, cx| state.set_value(&tab.content, window, cx));
        let (cursor, selection) = self.read_cursor_selection(cx);
        self.last_cursor = cursor;
        self.last_selection = selection;
        self.status = None;
        self.error = None;
        self.active_outline = None;
        self.table_editing = None;
        self.html_editing = None;
        self.preview_scroll
            .set_offset(gpui::point(px(0.), px(0.)));
        self.scroll_active_tab_into_view();
        cx.notify();
    }

    fn select_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<ToolView>) {
        if index >= self.tabs.len() || index == self.active {
            return;
        }
        self.sync_active_tab(cx);
        self.pending_close = None;
        self.rename_target = None;
        self.rename_input = None;
        self.rename_sub = None;
        self.activate_tab(index, window, cx);
    }

    /// 按文档 id 切换 Tab。
    pub fn select_tab_id(&mut self, id: &str, window: &mut Window, cx: &mut Context<ToolView>) {
        if let Some(index) = self.tabs.iter().position(|tab| tab.id == id) {
            self.select_tab(index, window, cx);
        }
    }

    /// 新建空白 Markdown 文档 Tab。
    pub fn new_tab(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.sync_active_tab(cx);
        let seq = self.next_tab_seq;
        self.next_tab_seq += 1;
        let auto_title = format!("md-{seq}");
        self.tabs
            .push(MdTab::draft(new_tab_id(seq), auto_title, String::new()));
        let index = self.tabs.len() - 1;
        self.pending_close = None;
        self.activate_tab(index, window, cx);
        self.touch_docs(cx);
    }

    /// 新建空白文档（标题栏 File 菜单）。
    pub fn new_document(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.new_tab(window, cx);
    }

    /// 请求关闭 Tab：固定 Tab 弹二选确认；未保存 Tab 弹三选确认；干净 Tab 直接关闭。
    pub fn request_close_tab_id(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.sync_active_tab(cx);
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == id).cloned() else {
            return;
        };
        if tab.pinned || tab.dirty {
            self.pending_close = Some(MdCloseRequest {
                id: id.to_string(),
                pinned: tab.pinned,
            });
            self.rename_target = None;
            self.rename_input = None;
            self.rename_sub = None;
            cx.notify();
            return;
        }
        self.pending_close = None;
        self.close_now(id, window, cx);
    }

    /// 实际移除 Tab；移除最后一个后补一个空白草稿。
    fn close_now(&mut self, id: &str, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(index) = self.tabs.iter().position(|tab| tab.id == id) else {
            return;
        };
        let was_active = index == self.active;
        self.tabs.remove(index);
        self.pending_close = None;
        if self.tabs.is_empty() {
            let seq = self.next_tab_seq;
            self.next_tab_seq += 1;
            let auto_title = format!("md-{seq}");
            self.tabs
                .push(MdTab::draft(new_tab_id(seq), auto_title, String::new()));
            self.activate_tab(0, window, cx);
        } else if was_active {
            let next = index.min(self.tabs.len() - 1);
            self.activate_tab(next, window, cx);
        } else {
            if index < self.active {
                self.active -= 1;
            }
            self.scroll_active_tab_into_view();
        }
        self.touch_docs(cx);
        cx.notify();
    }

    /// 关闭确认「保存并关闭」：保存成功后按 Tab id 收起文档。
    pub fn confirm_close_save(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(req) = self.pending_close.take() else {
            return;
        };
        if req.pinned {
            return;
        }
        let Some(index) = self.tabs.iter().position(|tab| tab.id == req.id) else {
            return;
        };
        if index != self.active {
            self.sync_active_tab(cx);
            self.activate_tab(index, window, cx);
        }
        let has_path = self.path.is_some();
        self.close_after_save = Some(req.id);
        if has_path {
            self.save(window, cx);
        } else {
            self.save_as(window, cx);
        }
        cx.notify();
    }

    /// 关闭确认「不保存」/ 固定 Tab「关闭」。
    pub fn confirm_close_discard(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(req) = self.pending_close.take() else {
            return;
        };
        self.close_now(&req.id, window, cx);
    }

    /// 取消关闭确认。
    pub fn cancel_close(&mut self, cx: &mut Context<ToolView>) {
        self.pending_close = None;
        cx.notify();
    }

    /// 打开重命名 Tab 输入条。
    fn start_rename(&mut self, id: &str, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(tab) = self.tabs.iter().find(|tab| tab.id == id) else {
            return;
        };
        let title = tab.title.clone();
        let input = cx.new(|cx| CodeEditorState::new(window, cx).line_number(false).language("text").single_line(true).default_value(title));
        let sub = cx.subscribe(
            &input,
            |_this: &mut ToolView, _: Entity<CodeEditorState>, event: &InputEvent, cx| {
                if !matches!(event, InputEvent::PressEnter { .. }) {
                    return;
                }
                let weak = cx.entity().downgrade();
                cx.spawn(async move |_, cx| {
                    let _ = weak.update(cx, |this, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.confirm_rename(cx);
                        }
                    });
                })
                .detach();
            },
        );
        self.pending_close = None;
        self.rename_target = Some(id.to_string());
        self.rename_input = Some(input);
        self.rename_sub = Some(sub);
        cx.notify();
    }

    /// 确认重命名：清除 `auto_title`，后续内容变化不再派生标题。
    fn confirm_rename(&mut self, cx: &mut Context<ToolView>) {
        let Some(input) = self.rename_input.clone() else {
            return;
        };
        let title = input.read(cx).value().trim().to_string();
        if !title.is_empty()
            && let Some(id) = self.rename_target.clone()
            && let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id)
        {
            tab.title = title;
            tab.auto_title = None;
            self.touch_docs(cx);
        }
        self.rename_target = None;
        self.rename_input = None;
        self.rename_sub = None;
        cx.notify();
    }

    /// 取消重命名。
    fn cancel_rename(&mut self, cx: &mut Context<ToolView>) {
        self.rename_target = None;
        self.rename_input = None;
        self.rename_sub = None;
        cx.notify();
    }

    /// 切换固定态（固定 Tab 始终排在 Tab 栏最前）。
    pub fn toggle_pin(&mut self, id: &str, cx: &mut Context<ToolView>) {
        self.sync_active_tab(cx);
        if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
            tab.pinned = !tab.pinned;
        }
        self.scroll_active_tab_into_view();
        self.touch_docs(cx);
        cx.notify();
    }

    /// 150ms 防抖重建预览；连续输入只应用最后一版。
    fn schedule_preview(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.preview_generation = self.preview_generation.wrapping_add(1);
        let generation = self.preview_generation;
        self.preview_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            async_cx
                .background_executor()
                .timer(Duration::from_millis(150))
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.markdown_mut() else {
                    return;
                };
                if view.preview_generation != generation {
                    return;
                }
                let text = view.source.read(cx).value().to_string();
                view.set_preview_source(&text);
                cx.notify();
            });
        }));
    }

    /// 打开 Markdown 文件（标题栏 File 菜单）。
    pub fn open_file(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.pick_file(window, cx);
    }

    /// 保存当前文档（标题栏 File 菜单）。
    pub fn save_document(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.save(window, cx);
    }

    /// 另存为 Markdown（标题栏 File 菜单）。
    pub fn save_as_document(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.save_as(window, cx);
    }

    /// 关闭当前文档（走与标签关闭一致的确认流程）。
    pub fn close_document(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(id) = self.tabs.get(self.active).map(|tab| tab.id.clone()) else {
            return;
        };
        self.request_close_tab_id(&id, window, cx);
    }

    /// 记录文档工作区已改动；hydrate 完成后防抖写盘。
    fn touch_docs(&mut self, cx: &Context<ToolView>) {
        self.docs_touched = true;
        if self.docs_ready {
            self.schedule_docs_persist(cx);
        }
    }

    /// 防抖持久化大纲/界面偏好到配置槽位。
    fn schedule_ui_persist(&mut self, cx: &Context<ToolView>) {
        if !markdown_docs_enabled() {
            return;
        }
        self.ui_persist_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(PERSIST_DEBOUNCE_MS))
                .await;
            let value = this
                .update(cx, |this, _cx| {
                    this.markdown_mut().and_then(|view| {
                        serde_json::to_value(PersistedUi {
                            width: view.outline_width,
                            open: view.outline_open,
                            list_open: view.outline_list_open,
                        })
                        .ok()
                    })
                })
                .ok()
                .flatten();
            if let Some(value) = value {
                let _ = markdown_docs_store().set(UI_CONFIG_KEY, value).await;
            }
        }));
    }

    /// 防抖持久化文档工作区到 `config.json` 的共享槽位。
    fn schedule_docs_persist(&mut self, cx: &Context<ToolView>) {
        if !self.docs_ready || !markdown_docs_enabled() {
            return;
        }
        self.docs_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(PERSIST_DEBOUNCE_MS))
                .await;
            let value = this
                .update(cx, |this, cx| {
                    this.markdown_mut().and_then(|view| {
                        view.sync_active_tab(cx);
                        serde_json::to_value(view.snapshot_workspace()).ok()
                    })
                })
                .ok()
                .flatten();
            if let Some(value) = value {
                let _ = markdown_docs_store().set(DOCS_CONFIG_KEY, value).await;
            }
        }));
    }

    /// 启动时从共享配置还原文档工作区；用户已操作时保留现状并补写盘。
    fn spawn_hydrate(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        if !markdown_docs_enabled() {
            self.docs_ready = true;
            return;
        }
        self.hydrate_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let store = markdown_docs_store();
            let value = store.get(DOCS_CONFIG_KEY).await.ok().flatten();
            let ui = store.get(UI_CONFIG_KEY).await.ok().flatten();
            let _ = this.update_in(async_cx, |this, window, cx| {
                if let Some(view) = this.markdown_mut() {
                    view.apply_ui_prefs(ui, window, cx);
                    view.apply_hydration(value, window, cx);
                }
            });
        }));
    }

    /// 还原大纲宽度与显隐偏好；宽度夹取后同步到分栏状态。
    fn apply_ui_prefs(
        &mut self,
        raw: Option<serde_json::Value>,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(raw) = raw else {
            return;
        };
        let Ok(prefs) = serde_json::from_value::<PersistedUi>(raw) else {
            return;
        };
        self.outline_width = clamp_outline_width(prefs.width);
        self.outline_open = prefs.open;
        self.outline_list_open = prefs.list_open;
        let width = self.outline_width;
        let resizable = self.outline_resizable.clone();
        resizable.update(cx, |state, cx| {
            if state.sizes().len() >= 2 {
                state.resize_panel(0, px(width), window, cx);
            }
        });
        cx.notify();
    }

    fn apply_hydration(
        &mut self,
        raw: Option<serde_json::Value>,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if self.docs_ready {
            return;
        }
        self.docs_ready = true;
        if self.docs_touched {
            self.schedule_docs_persist(cx);
            return;
        }
        let Some(raw) = raw else {
            self.maybe_inject_sample(window, cx);
            return;
        };
        let Ok(workspace) = serde_json::from_value::<PersistedDocs>(raw) else {
            self.maybe_inject_sample(window, cx);
            return;
        };
        let mut seen = HashSet::new();
        let mut tabs = Vec::new();
        for doc in workspace.docs {
            if doc.id.is_empty() || doc.title.is_empty() || !seen.insert(doc.id.clone()) {
                continue;
            }
            let path = doc.path.filter(|path| !path.is_empty()).map(PathBuf::from);
            let saved_content = if path.is_some() {
                doc.saved_content.unwrap_or_else(|| doc.content.clone())
            } else {
                doc.content.clone()
            };
            let dirty = doc.content != saved_content;
            let encoding = doc
                .encoding
                .or_else(|| path.is_some().then(|| "utf-8".to_string()));
            tabs.push(MdTab {
                id: doc.id,
                title: doc.title,
                auto_title: doc.auto_title,
                pinned: doc.pinned,
                content: doc.content,
                path,
                mtime_ms: doc.mtime_ms,
                saved_content,
                dirty,
                conflict: false,
                encoding,
            });
        }
        if tabs.is_empty() {
            self.maybe_inject_sample(window, cx);
            return;
        }
        let mut max_seq = 0u64;
        for tab in &tabs {
            for name in [Some(tab.title.as_str()), tab.auto_title.as_deref()]
                .into_iter()
                .flatten()
            {
                if let Some(number) = name
                    .strip_prefix("md-")
                    .and_then(|rest| rest.parse::<u64>().ok())
                {
                    max_seq = max_seq.max(number);
                }
            }
        }
        self.next_tab_seq = max_seq + 1;
        let active_id = workspace.active_doc_id;
        self.tabs = tabs;
        self.active = active_id
            .and_then(|id| self.tabs.iter().position(|tab| tab.id == id))
            .unwrap_or(0);
        self.activate_tab(self.active, window, cx);
    }

    /// 首次使用（无持久化草稿且未注入文件）时把示例文档填入当前空白草稿。
    fn maybe_inject_sample(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.docs_touched {
            return;
        }
        let can_inject = self.active_tab().is_some_and(|tab| {
            tab.path.is_none() && !tab.dirty && tab.content.is_empty()
        });
        if !can_inject {
            return;
        }
        let sample = sample_markdown(self.lang);
        self.baseline = String::new();
        self.dirty = true;
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.content = sample.to_string();
            tab.saved_content = String::new();
            tab.dirty = true;
            if let Some(auto) = tab.auto_title.clone() {
                tab.title = derive_md_title(sample).unwrap_or(auto);
            }
        }
        self.set_preview_source(sample);
        self.stats = compute_stats(sample);
        self.source
            .update(cx, |state, cx| state.set_value(sample.to_string(), window, cx));
        let (cursor, selection) = self.read_cursor_selection(cx);
        self.last_cursor = cursor;
        self.last_selection = selection;
        self.active_outline = None;
        self.touch_docs(cx);
        cx.notify();
    }

    fn snapshot_workspace(&self) -> PersistedDocs {
        let docs = self
            .tabs
            .iter()
            .map(|tab| {
                let has_path = tab.path.is_some();
                PersistedDoc {
                    id: tab.id.clone(),
                    title: tab.title.clone(),
                    auto_title: tab.auto_title.clone(),
                    pinned: tab.pinned,
                    content: tab.content.clone(),
                    path: tab
                        .path
                        .as_ref()
                        .map(|path| path.to_string_lossy().into_owned()),
                    encoding: has_path
                        .then(|| tab.encoding.clone().unwrap_or_else(|| "utf-8".to_string())),
                    mtime_ms: tab.mtime_ms,
                    saved_content: has_path.then(|| tab.saved_content.clone()),
                }
            })
            .collect();
        PersistedDocs {
            docs,
            active_doc_id: self
                .tabs
                .get(self.active)
                .map(|tab| tab.id.clone()),
        }
    }

    /// 导出独立 HTML 文件（标题栏 File 菜单 / 导出菜单）。
    pub fn export_html(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let source = self.source.read(cx).value().to_string();
        let blocks = preview_blocks(&source, self.lang);
        let title = self.document_title();
        let html = markdown::to_html_document(&title, &blocks);
        let name = self.path.as_ref().map_or_else(
            || "untitled.html".to_string(),
            |path| file_name(&path.with_extension("html")),
        );
        let picked = rfd::FileDialog::new()
            .add_filter(
                i18n::t(self.lang, "tools.markdown_editor.export_html"),
                &["html"],
            )
            .set_file_name(name)
            .save_file();
        let Some(path) = picked else {
            return;
        };
        let display = file_name(&path);
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let path_for_write = path.clone();
            let result = async_cx
                .background_executor()
                .spawn(async move { std::fs::write(&path_for_write, html) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.markdown_mut() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        view.status = Some(
                            i18n::t(view.lang, "tools.markdown_editor.toast_exported")
                                .replace("{{name}}", &display),
                        );
                    }
                    Err(error) => {
                        view.error = Some(format!(
                            "{}: {error}",
                            i18n::t(view.lang, "tools.markdown_editor.err_save")
                        ));
                    }
                }
                cx.notify();
            });
        }));
    }

    /// 导出一份独立 Markdown 文件（另存副本）。
    pub fn export_markdown(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let source = self.source.read(cx).value().to_string();
        let name = self
            .path
            .as_ref()
            .map_or_else(|| "untitled.md".to_string(), |path| file_name(path));
        let picked = rfd::FileDialog::new()
            .add_filter(
                i18n::t(self.lang, "tools.markdown_editor.export_md"),
                &MARKDOWN_EXTENSIONS,
            )
            .set_file_name(name)
            .save_file();
        let Some(path) = picked else {
            return;
        };
        let display = file_name(&path);
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let path_for_write = path.clone();
            let result = async_cx
                .background_executor()
                .spawn(async move { std::fs::write(&path_for_write, source) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.markdown_mut() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        view.status = Some(
                            i18n::t(view.lang, "tools.markdown_editor.toast_exported")
                                .replace("{{name}}", &display),
                        );
                    }
                    Err(error) => {
                        view.error = Some(format!(
                            "{}: {error}",
                            i18n::t(view.lang, "tools.markdown_editor.err_save")
                        ));
                    }
                }
                cx.notify();
            });
        }));
    }

    /// 当前文档大纲（按标题块顺序，附带源码行号与预览块下标）。
    fn outline_items(&self, cx: &gpui::App) -> Vec<OutlineItem> {
        let source = self.source.read(cx).value();
        outline_from_blocks(&self.blocks, &source)
    }

    /// 点击大纲项：预览滚到对应块、源码光标跳到标题行。
    fn jump_to_outline(&mut self, index: usize, window: &mut Window, cx: &mut Context<ToolView>) {
        let items = self.outline_items(cx);
        let Some(item) = items.get(index).cloned() else {
            return;
        };
        self.active_outline = Some(index);
        let front_matter_offset = usize::from(!self.front_matter.is_empty());
        self.preview_scroll
            .scroll_to_item(item.block_index + front_matter_offset);
        let text = self.source.read(cx).value().to_string();
        let offset = line_start_offset(&text, item.line);
        let line_height = self.source.read(cx).line_height().map_or(20., f32::from);
        self.source.update(cx, |state, cx| {
            state.set_selected_range(offset..offset, cx);
            state.set_scroll_y_f64(
                f64::from(u32::try_from(item.line).unwrap_or(0)) * f64::from(line_height),
                cx,
            );
        });
        let handle = self.source.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    fn toggle_outline(&mut self, cx: &mut Context<ToolView>) {
        self.outline_open = !self.outline_open;
        self.schedule_ui_persist(cx);
        cx.notify();
    }

    fn toggle_outline_list(&mut self, cx: &mut Context<ToolView>) {
        self.outline_list_open = !self.outline_list_open;
        self.schedule_ui_persist(cx);
        cx.notify();
    }

    fn set_view_mode(&mut self, mode: MarkdownViewMode, cx: &mut Context<ToolView>) {
        self.view_mode = mode;
        cx.notify();
    }

    /// 文档标题：文件名去掉扩展名；未命名文档回退 `untitled`。
    fn document_title(&self) -> String {
        self.path.as_ref().map_or_else(
            || "untitled".to_string(),
            |path| {
                path.file_stem()
                    .map_or_else(|| file_name(path), |stem| stem.to_string_lossy().into_owned())
            },
        )
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(path) = self.path.clone() else {
            self.save_as(window, cx);
            return;
        };
        let text = self.source.read(cx).value().to_string();
        if self.mtime_ms.is_some() && file_mtime_ms(&path) != self.mtime_ms {
            self.conflict = true;
            self.close_after_save = None;
            self.error = None;
            if let Some(tab) = self.tabs.get_mut(self.active) {
                tab.conflict = true;
            }
            cx.notify();
            return;
        }
        self.conflict = false;
        let encoding = self
            .active_tab()
            .and_then(|tab| tab.encoding.clone())
            .unwrap_or_else(|| "utf-8".to_string());
        self.save_to(path, text, encoding, window, cx);
    }

    /// 冲突处理「覆盖保存」：丢弃磁盘外部改动，以当前编辑内容写盘。
    pub fn confirm_conflict_overwrite(
        &mut self,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(path) = self.path.clone() else {
            return;
        };
        let text = self.source.read(cx).value().to_string();
        let encoding = self
            .active_tab()
            .and_then(|tab| tab.encoding.clone())
            .unwrap_or_else(|| "utf-8".to_string());
        self.conflict = false;
        self.error = None;
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.conflict = false;
        }
        self.mtime_ms = file_mtime_ms(&path);
        self.save_to(path, text, encoding, window, cx);
    }

    /// 冲突处理「重新加载」：丢弃本地未保存改动，以磁盘内容覆盖编辑器。
    pub fn reload_conflict_disk(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(path) = self.path.clone() else {
            return;
        };
        self.conflict = false;
        self.error = None;
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.conflict = false;
        }
        self.load_path(&path, window, cx);
    }

    /// 冲突处理「对比磁盘副本」：把磁盘最新内容开成新的草稿 Tab，供与当前编辑对照。
    pub fn compare_conflict_disk(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(path) = self.path.clone() else {
            return;
        };
        let name = self
            .active_tab()
            .map_or_else(|| file_name(&path), |tab| tab.title.clone());
        let snapshot_title = i18n::t_with(
            self.lang,
            "tools.markdown_editor.modified_disk_copy",
            &[("name", &name)],
        );
        self.conflict = false;
        self.error = None;
        cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move { load_file(&path) })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.markdown_mut() else {
                    return;
                };
                match result {
                    Ok(doc) => {
                        view.sync_active_tab(cx);
                        let seq = view.next_tab_seq;
                        view.next_tab_seq += 1;
                        let content = format!("{snapshot_title}\n\n{}", doc.text);
                        let saved_content = content.clone();
                        let mut tab = MdTab::draft(
                            new_tab_id(seq),
                            format!("md-{seq}"),
                            content,
                        );
                        tab.title = snapshot_title;
                        tab.auto_title = None;
                        tab.saved_content = saved_content;
                        tab.dirty = false;
                        view.tabs.push(tab);
                        let index = view.tabs.len() - 1;
                        view.activate_tab(index, window, cx);
                        view.touch_docs(cx);
                    }
                    Err(error) => {
                        view.error = Some(load_error_text(view.lang, &error));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// 关闭冲突提示条，保留当前编辑与脏标。
    pub fn cancel_conflict(&mut self, cx: &mut Context<ToolView>) {
        self.conflict = false;
        self.error = None;
        cx.notify();
    }

    fn save_as(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let name = self
            .path
            .as_ref()
            .map_or_else(|| "untitled.md".to_string(), |path| file_name(path));
        let picked = rfd::FileDialog::new()
            .add_filter(
                i18n::t(self.lang, "tools.markdown_editor.export_md"),
                &MARKDOWN_EXTENSIONS,
            )
            .set_file_name(name)
            .save_file();
        let Some(path) = picked else {
            self.close_after_save = None;
            return;
        };
        let text = self.source.read(cx).value().to_string();
        let encoding = self
            .active_tab()
            .and_then(|tab| tab.encoding.clone())
            .unwrap_or_else(|| "utf-8".to_string());
        self.save_to(path, text, encoding, window, cx);
    }

    fn save_to(
        &mut self,
        path: PathBuf,
        text: String,
        encoding: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let saved_text = text;
        let saved_encoding = encoding;
        let display = file_name(&path);
        let target_id = self.active_tab().map(|tab| tab.id.clone());
        let bytes = match encode_text(&saved_text, &saved_encoding) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.close_after_save = None;
                self.error = Some(format!(
                    "{}: {error}",
                    i18n::t(self.lang, "tools.markdown_editor.err_save")
                ));
                cx.notify();
                return;
            }
        };
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let path_for_write = path.clone();
            let result = async_cx
                .background_executor()
                .spawn(async move { std::fs::write(&path_for_write, bytes) })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.markdown_mut() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        let mtime = file_mtime_ms(&path);
                        let title = file_name(&path);
                        if let Some(tab_id) = target_id.as_deref()
                            && let Some(tab) = view.tabs.iter_mut().find(|tab| tab.id == tab_id)
                        {
                            tab.path = Some(path.clone());
                            tab.title.clone_from(&title);
                            tab.auto_title = None;
                            tab.mtime_ms = mtime;
                            tab.saved_content.clone_from(&saved_text);
                            tab.content.clone_from(&saved_text);
                            tab.dirty = false;
                            tab.conflict = false;
                            tab.encoding = Some(saved_encoding.clone());
                        }
                        let still_active = target_id
                            .as_deref()
                            .is_some_and(|tab_id| view.active_tab().is_some_and(|tab| tab.id == tab_id));
                        if still_active {
                            view.path = Some(path);
                            view.mtime_ms = mtime;
                            view.baseline.clone_from(&saved_text);
                            view.dirty = false;
                            view.conflict = false;
                            view.error = None;
                        }
                        view.status = Some(
                            i18n::t(view.lang, "tools.markdown_editor.toast_saved")
                                .replace("{{name}}", &display),
                        );
                        view.touch_docs(cx);
                        if view.close_after_save.as_deref() == target_id.as_deref()
                            && let Some(tab_id) = view.close_after_save.take()
                        {
                            view.close_now(&tab_id, window, cx);
                        }
                    }
                    Err(error) => {
                        view.close_after_save = None;
                        view.error = Some(format!(
                            "{}: {error}",
                            i18n::t(view.lang, "tools.markdown_editor.err_save")
                        ));
                    }
                }
                cx.notify();
            });
        }));
    }

    /// 行内标记包裹：有选区包住选区，无选区插入占位文本并全选占位。
    fn wrap_marker(
        &mut self,
        left: &str,
        right: &str,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.source.update(cx, |state, cx| {
            let selected = state.selected_value().to_string();
            let range = state.selected_range();
            let (inserted, selection) = wrap_text(&selected, left, right, placeholder);
            state.replace(inserted, window, cx);
            if let Some((start, end)) = selection {
                state.set_selected_range(range.start + start..range.start + end, cx);
            }
            let handle = state.focus_handle(cx);
            window.focus(&handle, cx);
        });
    }

    /// 行首前缀（标题/引用/列表）；多行选区逐行加前缀。
    fn prefix_marker(&mut self, prefix: &str, window: &mut Window, cx: &mut Context<ToolView>) {
        self.source.update(cx, |state, cx| {
            let text = state.value().to_string();
            let range = state.selected_range();
            let (replace_range, replaced) = prefix_lines_text(&text, &range, prefix);
            state.set_selected_range(replace_range, cx);
            state.replace(replaced, window, cx);
            let handle = state.focus_handle(cx);
            window.focus(&handle, cx);
        });
    }

    /// 插入一段模板并把光标放到末尾（表格）。
    fn insert_template(&mut self, template: String, window: &mut Window, cx: &mut Context<ToolView>) {
        self.source.update(cx, |state, cx| {
            state.replace(template, window, cx);
            let handle = state.focus_handle(cx);
            window.focus(&handle, cx);
        });
    }

    /// 在当前选区替换插入 Markdown 片段并把焦点还给源码编辑器。
    fn insert_markdown_snippet(
        &mut self,
        snippet: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.source.update(cx, |state, cx| {
            state.replace(snippet.to_string(), window, cx);
            let handle = state.focus_handle(cx);
            window.focus(&handle, cx);
        });
    }

    /// 粘贴截图：剪贴板含位图时落盘为共享资产并插入 `mdasset:` 引用，返回是否已处理。
    fn insert_clipboard_image_if_any(
        &mut self,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) -> bool {
        let Some(rgba) = config::clipboard_rgba() else {
            return false;
        };
        let Some(bytes) = config::rgba_to_png(&rgba) else {
            self.error = Some(format!(
                "{}: image encode failed",
                i18n::t(self.lang, "tools.markdown_editor.err_open_file")
            ));
            cx.notify();
            return true;
        };
        self.insert_image_asset_bytes(&bytes, "png", window, cx);
        true
    }

    /// 拖入/选择图片文件：读取字节落盘为共享资产并插入引用，返回是否已处理。
    fn insert_image_file(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) -> bool {
        let ext = path
            .extension()
            .and_then(|ext| ext.to_str())
            .map(str::to_ascii_lowercase);
        let Some(ext) = ext.filter(|ext| {
            matches!(
                ext.as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "tif" | "tiff"
            )
        }) else {
            return false;
        };
        match std::fs::read(path) {
            Ok(bytes) if bytes.len() <= 16 * 1024 * 1024 => {
                self.insert_image_asset_bytes(&bytes, &ext, window, cx);
            }
            Ok(_) => {
                self.error = Some(format!(
                    "{}: image too large (max 16MB)",
                    i18n::t(self.lang, "tools.markdown_editor.err_open_file")
                ));
                cx.notify();
            }
            Err(error) => {
                self.error = Some(format!(
                    "{}: {error}",
                    i18n::t(self.lang, "tools.markdown_editor.err_open_file")
                ));
                cx.notify();
            }
        }
        true
    }

    fn insert_image_asset_bytes(
        &mut self,
        bytes: &[u8],
        ext: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        match save_markdown_asset(bytes, ext) {
            Ok(name) => {
                let snippet = format!("![image](mdasset:{name})");
                self.insert_markdown_snippet(&snippet, window, cx);
            }
            Err(error) => {
                self.error = Some(format!(
                    "{}: {error}",
                    i18n::t(self.lang, "tools.markdown_editor.err_open_file")
                ));
                cx.notify();
            }
        }
    }

    /// Markdown 编辑器快捷键：文件动作走 GPUI action，格式与图片粘贴在此拦截。
    fn handle_editor_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) -> bool {
        let modifiers = &event.keystroke.modifiers;
        if !(modifiers.control || modifiers.platform) {
            return false;
        }
        let key = event.keystroke.key.to_ascii_lowercase();
        if key == "v" && !modifiers.alt && !modifiers.shift {
            return self.insert_clipboard_image_if_any(window, cx);
        }
        if modifiers.alt && !modifiers.shift && matches!(key.as_str(), "1" | "2") {
            let prefix = if key == "1" { "# " } else { "## " };
            self.prefix_marker(prefix, window, cx);
            return true;
        }
        if modifiers.shift && !modifiers.alt {
            if key == "x" {
                let placeholder = i18n::t(self.lang, "tools.markdown_editor.ph_strike").to_string();
                self.wrap_marker("~~", "~~", &placeholder, window, cx);
                return true;
            }
            return false;
        }
        if modifiers.alt {
            return false;
        }
        match key.as_str() {
            "b" => {
                let placeholder = i18n::t(self.lang, "tools.markdown_editor.ph_bold").to_string();
                self.wrap_marker("**", "**", &placeholder, window, cx);
                true
            }
            "i" => {
                let placeholder = i18n::t(self.lang, "tools.markdown_editor.ph_italic").to_string();
                self.wrap_marker("*", "*", &placeholder, window, cx);
                true
            }
            "e" => {
                let placeholder = i18n::t(self.lang, "tools.markdown_editor.ph_code").to_string();
                self.wrap_marker("`", "`", &placeholder, window, cx);
                true
            }
            _ => false,
        }
    }

    /// 复制当前 Markdown 源码。
    fn copy_source(&self, cx: &mut Context<ToolView>) {
        let text = self.source.read(cx).value().to_string();
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    /// 复制富文本（HTML + 纯文本回退）到系统剪贴板。
    pub fn copy_rich(&mut self, cx: &mut Context<ToolView>) {
        let source = self.source.read(cx).value().to_string();
        let blocks = preview_blocks(&source, self.lang);
        let html = markdown::to_html_fragment(&blocks);
        match arboard::Clipboard::new().and_then(|mut clipboard| {
            clipboard.set_html(html, Some(source))
        }) {
            Ok(()) => {
                self.status = Some(
                    i18n::t(self.lang, "tools.markdown_editor.toast_rich_ok").to_string(),
                );
            }
            Err(error) => {
                self.status = Some(format!(
                    "{}: {error}",
                    i18n::t(self.lang, "tools.markdown_editor.toast_copy_failed")
                ));
            }
        }
        cx.notify();
    }

    /// 复制 HTML 源码到剪贴板。
    pub fn copy_html_source(&mut self, cx: &mut Context<ToolView>) {
        let source = self.source.read(cx).value().to_string();
        let blocks = preview_blocks(&source, self.lang);
        let html = markdown::to_html_fragment(&blocks);
        match arboard::Clipboard::new().and_then(|mut clipboard| clipboard.set_text(html)) {
            Ok(()) => {
                self.status = Some(
                    i18n::t(self.lang, "tools.markdown_editor.toast_html_ok").to_string(),
                );
            }
            Err(error) => {
                self.status = Some(format!(
                    "{}: {error}",
                    i18n::t(self.lang, "tools.markdown_editor.toast_copy_failed")
                ));
            }
        }
        cx.notify();
    }

    /// 渲染工具页。
    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let dpr = window.scale_factor();
        let style = PreviewStyle::resolve(self.preview_theme, theme);
        let toolbar = self.toolbar(lang, cx);

        // 源码窗不挂 CodeEditor 自带状态栏：底部由 Markdown 状态栏统一展示行列/选区/统计。
        let input_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(config::editor(&self.source, false));

        let mut preview_actions = vec![config::header_action(
            "md-copy-source",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.markdown_mut() {
                    view.copy_source(cx);
                }
            }),
        )];
        if self.dirty {
            preview_actions.push(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .px(px(4.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child("●")
                    .child(i18n::t(lang, "tools.markdown_editor.dirty_tooltip"))
                    .into_any_element(),
            );
        }
        let preview_header = config::pane_header(
            i18n::t(lang, "tools.markdown_editor.preview_label").to_string(),
            preview_actions,
            theme.border,
            theme.popover,
        );

        let preview_body = if self.blocks.is_empty() {
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .bg(style.background)
                .child(config::empty_state(
                    "file-text",
                    i18n::t(lang, "tools.markdown_editor.empty_hint"),
                    cx,
                ))
                .into_any_element()
        } else {
            // 滚动容器的直接子元素是 front matter 卡片 + 预览块，大纲跳转按块下标
            // 加上 front matter 偏移执行 scroll_to_item。
            let task_counter = Cell::new(0_usize);
            let table_counter = Cell::new(0_usize);
            let html_counter = Cell::new(0_usize);
            let code_counter = Cell::new(0_usize);
            let mut body = div()
                .id("markdown-preview-body")
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .gap(px(10.))
                .overflow_y_scroll()
                .track_scroll(&self.preview_scroll)
                .vertical_scrollbar(&self.preview_scroll)
                .bg(style.background)
                .text_color(style.foreground)
                .p(px(18.));
            if !self.front_matter.is_empty() {
                let mut card = div()
                    .id("md-front-matter")
                    .test_support()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(14.))
                    .gap_y(px(4.))
                    .p(px(10.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(style.border)
                    .bg(style.accent)
                    .text_size(gpui::rems(12.0 / 15.0));
                for entry in &self.front_matter {
                    card = card.child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(6.))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .text_color(style.muted)
                                    .child(format!("{}:", entry.key)),
                            )
                            .child(div().text_color(style.foreground).child(entry.value.clone())),
                    );
                }
                body = body.child(card.into_any_element());
            }
            body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .children(
                        self.blocks
                            .iter()
                            .map(|block| {
                                render_block(
                                    self,
                                    block,
                                    dpr,
                                    &style,
                                    &task_counter,
                                    &table_counter,
                                    &html_counter,
                                    &code_counter,
                                    cx,
                                )
                            }),
                    ),
            )
            .into_any_element()
        };
        let preview_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(preview_header)
            .child(preview_body);

        let content = match self.view_mode {
            MarkdownViewMode::Split => config::split_ratio(
                "markdown-split",
                config::viewport_size(window).0,
                50.0,
                input_pane.into_any_element(),
                preview_pane.into_any_element(),
                cx,
            ),
            MarkdownViewMode::Source => input_pane.into_any_element(),
            MarkdownViewMode::Preview => preview_pane.into_any_element(),
        };

        let mut main = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(self.tabs_bar(lang, cx));
        if let Some(bar) = self.rename_bar(lang, cx) {
            main = main.child(bar);
        }
        if let Some(bar) = self.close_confirm_bar(lang, cx) {
            main = main.child(bar);
        }
        if let Some(bar) = self.conflict_bar(lang, cx) {
            main = main.child(bar);
        }
        let path_label = self.path.as_ref().map_or_else(
            || {
                self.active_tab().map_or_else(
                    || i18n::t(lang, "tools.markdown_editor.untitled_doc").to_string(),
                    |tab| tab.title.clone(),
                )
            },
            |path| {
                path.components()
                    .map(|part| part.as_os_str().to_string_lossy().into_owned())
                    .collect::<Vec<_>>()
                    .join(" › ")
            },
        );
        main = main
            .child(
                div()
                    .id("md-path-bar")
                    .test_support()
                    .flex()
                    .h(px(26.))
                    .flex_shrink_0()
                    .items_center()
                    .overflow_hidden()
                    .border_b_1()
                    .border_color(theme.input)
                    .px(px(8.))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .pl(px(4.))
                            .text_size(gpui::rems(12.0 / 15.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(theme.foreground)
                            .child(path_label),
                    ),
            )
            .child(toolbar);
        if let Some(error) = self.error.as_deref() {
            main = main.child(
                div()
                    .flex_shrink_0()
                    .child(config::error_banner(error, cx)),
            );
        }
        if let Some(path) = self.pending_force_path.clone() {
            main = main.child(
                div()
                    .id("md-open-anyway-bar")
                    .test_support()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .px(px(12.))
                    .pb(px(4.))
                    .child(
                        Button::new("md-open-anyway")
                            .small()
                            .outline()
                            .label(i18n::t(lang, "tools.markdown_editor.open_anyway"))
                            .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                                if let Some(view) = this.markdown_mut() {
                                    view.force_open_path(path.clone(), window, cx);
                                }
                            })),
                    ),
            );
        }
        if let Some(status) = self.status.as_deref() {
            main = main.child(
                div()
                    .flex_shrink_0()
                    .px(px(12.))
                    .py(px(4.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(status.to_string()),
            );
        }
        main = main
            .child(div().flex_1().min_h_0().child(content))
            .child(self.status_bar(lang, cx));

        let workspace = if self.outline_open {
            h_resizable("md-outline-split")
                .with_state(&self.outline_resizable)
                .on_resize(cx.listener(
                    |this: &mut ToolView,
                     state: &Entity<ResizableState>,
                     _window,
                     cx| {
                        let Some(view) = this.markdown_mut() else {
                            return;
                        };
                        let Some(width) = state.read(cx).sizes().first().map(|width| f32::from(*width))
                        else {
                            return;
                        };
                        let width = clamp_outline_width(width);
                        if (view.outline_width - width).abs() < 0.5 {
                            return;
                        }
                        view.outline_width = width;
                        view.schedule_ui_persist(cx);
                        cx.notify();
                    },
                ))
                .child(
                    resizable_panel()
                        .size(px(self.outline_width))
                        .size_range(px(OUTLINE_WIDTH_MIN)..px(OUTLINE_WIDTH_MAX))
                        .child(
                            div()
                                .h_full()
                                .w_full()
                                .min_h_0()
                                .pr(px(2.))
                                .child(self.outline_panel(lang, cx)),
                        ),
                )
                .child(resizable_panel().child(main))
                .into_any_element()
        } else {
            main.into_any_element()
        };

        div()
            .id("markdown-editor")
            .test_support()
            .key_context(crate::state::actions::EDITOR_KEY_CONTEXT)
            .on_action(
                cx.listener(|this: &mut ToolView, _: &crate::state::actions::EditorNewTab, window, cx| {
                    this.markdown_new_document(window, cx);
                }),
            )
            .on_action(
                cx.listener(|this: &mut ToolView, _: &crate::state::actions::EditorOpenFile, window, cx| {
                    this.markdown_open_file(window, cx);
                }),
            )
            .on_action(
                cx.listener(|this: &mut ToolView, _: &crate::state::actions::EditorSaveFile, window, cx| {
                    this.markdown_save(window, cx);
                }),
            )
            .on_action(
                cx.listener(|this: &mut ToolView, _: &crate::state::actions::EditorSaveAll, window, cx| {
                    this.markdown_save_as(window, cx);
                }),
            )
            .on_action(
                cx.listener(|this: &mut ToolView, _: &crate::state::actions::EditorCloseTab, window, cx| {
                    this.markdown_close(window, cx);
                }),
            )
            .capture_key_down(cx.listener(|this: &mut ToolView, event: &KeyDownEvent, window, cx| {
                if let Some(view) = this.markdown_mut()
                    && view.handle_editor_key(event, window, cx)
                {
                    cx.stop_propagation();
                }
            }))
            .on_drop(config::drop_paths(cx, |this, path, window, cx| {
                if let Some(view) = this.markdown_mut() {
                    if view.insert_image_file(&path, window, cx) {
                        return;
                    }
                    view.load_path(&path, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(workspace),
            )
            .into_any_element()
    }

    /// Tauri 同款状态栏：左为光标行列（预览模式显示当前章节），右为选区统计、字数、编码与大小。
    #[allow(clippy::too_many_lines, clippy::option_if_let_else)]
    fn status_bar(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let content = self.source.read(cx).value();
        let stats = self.stats;
        let (cursor, selection_range) = self.read_cursor_selection(cx);
        let selection = selection_range.and_then(|(start, end)| {
            content.get(start..end).map(|slice| {
                let stats = compute_stats(slice);
                (stats.words, stats.chars)
            })
        });
        let encoding = self
            .active_tab()
            .and_then(|tab| tab.encoding.as_deref())
            .map_or("UTF-8", encoding_label)
            .to_string();
        let size = human_bytes(u64::try_from(content.len()).unwrap_or(u64::MAX));
        let summary = i18n::t_with(
            lang,
            "tools.markdown_editor.status_summary",
            &[
                ("words", &stats.words.to_string()),
                ("chars", &stats.chars.to_string()),
                ("lines", &stats.lines.to_string()),
            ],
        );
        let summary = if stats.minutes > 0 {
            format!(
                "{} · {}",
                summary,
                i18n::t_with(
                    lang,
                    "tools.markdown_editor.reading_time",
                    &[("minutes", &stats.minutes.to_string())],
                )
            )
        } else {
            summary
        };

        let left = if self.view_mode == MarkdownViewMode::Preview {
            let section = self.active_outline.and_then(|index| {
                self.outline_items(cx)
                    .get(index)
                    .map(|item| item.text.clone())
            });
            match section {
                Some(text) => div()
                    .id("md-status-section")
                    .test_support()
                    .min_w_0()
                    .truncate()
                    .whitespace_nowrap()
                    .child(text)
                    .into_any_element(),
                None => div().into_any_element(),
            }
        } else {
            div()
                .id("md-status-cursor")
                .test_support()
                .whitespace_nowrap()
                .child(i18n::t_with(
                    lang,
                    "tools.markdown_editor.status_cursor",
                    &[
                        ("line", &cursor.0.to_string()),
                        ("column", &cursor.1.to_string()),
                    ],
                ))
                .into_any_element()
        };

        let encoding_tip = i18n::t(lang, "tools.markdown_editor.status_encoding_title").to_string();
        let size_tip = i18n::t(lang, "tools.markdown_editor.status_size_title").to_string();
        let hint = i18n::t(lang, "tools.markdown_editor.capability_hint").to_string();
        let mut right = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(8.));
        if let Some((words, chars)) = selection {
            right = right.child(
                div()
                    .id("md-status-selection")
                    .test_support()
                    .whitespace_nowrap()
                    .child(i18n::t_with(
                        lang,
                        "tools.markdown_editor.status_selection",
                        &[("words", &words.to_string()), ("chars", &chars.to_string())],
                    )),
            );
        }
        right = right
            .child(
                div()
                    .id("md-stats-words")
                    .test_support()
                    .whitespace_nowrap()
                    .child(summary),
            )
            .child(
                div()
                    .id("md-status-encoding")
                    .test_support()
                    .whitespace_nowrap()
                    .rounded(px(6.))
                    .px(px(4.))
                    .py(px(1.))
                    .tooltip(move |window, cx| {
                        crate::ui::tooltip(encoding_tip.clone()).build(window, cx)
                    })
                    .child(encoding),
            )
            .child(
                div()
                    .id("md-status-size")
                    .test_support()
                    .whitespace_nowrap()
                    .tooltip(move |window, cx| {
                        crate::ui::tooltip(size_tip.clone()).build(window, cx)
                    })
                    .child(size),
            )
            .child(
                div()
                    .id("md-capability-hint")
                    .test_support()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(16.))
                    .rounded(px(6.))
                    .text_color(theme.muted_foreground)
                    .hover({
                        let hover = theme.accent;
                        let foreground = theme.foreground;
                        move |style| style.bg(hover).text_color(foreground)
                    })
                    .tooltip(move |window, cx| {
                        crate::ui::tooltip(hint.clone()).build(window, cx)
                    })
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path("info"))
                            .size(px(12.)),
                    ),
            );

        div()
            .id("md-statusbar")
            .test_support()
            .flex()
            .h(px(22.))
            .flex_shrink_0()
            .items_center()
            .gap(px(4.))
            .border_t_1()
            .border_color(theme.input)
            .px(px(8.))
            .text_size(gpui::rems(12.0 / 15.0))
            .text_color(theme.muted_foreground)
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .flex_1()
                    .items_center()
                    .gap(px(8.))
                    .child(left),
            )
            .child(right)
            .into_any_element()
    }

    /// 关闭确认条：未保存文档提供「取消 / 不保存 / 保存」，固定 Tab 提供「取消 / 关闭」。
    #[allow(clippy::too_many_lines)]
    fn close_confirm_bar(&self, lang: Lang, cx: &Context<ToolView>) -> Option<AnyElement> {
        let req = self.pending_close.as_ref()?;
        let tab = self.tabs.iter().find(|tab| tab.id == req.id)?;
        let pinned = req.pinned;
        let title = tab.title.clone();
        let theme = cx.theme();
        let heading = if pinned {
            i18n::t_with(
                lang,
                "tools.text_editor.unsaved_title_pinned",
                &[("title", &title)],
            )
        } else {
            i18n::t_with(
                lang,
                "tools.text_editor.unsaved_title_single",
                &[("title", &title)],
            )
        };
        let desc = i18n::t(
            lang,
            if pinned {
                "tools.text_editor.unsaved_desc_pinned"
            } else {
                "tools.text_editor.unsaved_desc_loss"
            },
        )
        .to_string();
        let discard_label = if pinned {
            i18n::t(lang, "tools.text_editor.close")
        } else {
            i18n::t(lang, "tools.text_editor.unsaved_discard")
        };

        let mut buttons = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(6.))
            .child(
                div()
                    .id("md-doc-close-cancel")
                    .test_support()
                    .child(
                        Button::new("md-close-cancel")
                            .small()
                            .ghost()
                            .label(i18n::t(lang, "tools.text_editor.cancel"))
                            .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                                if let Some(view) = this.markdown_mut() {
                                    view.cancel_close(cx);
                                }
                            })),
                    ),
            )
            .child(
                div()
                    .id("md-doc-close-discard")
                    .test_support()
                    .child(
                        Button::new("md-close-discard")
                            .small()
                            .secondary()
                            .label(discard_label)
                            .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                                if let Some(view) = this.markdown_mut() {
                                    view.confirm_close_discard(window, cx);
                                }
                            })),
                    ),
            );
        if !pinned {
            buttons = buttons.child(
                div()
                    .id("md-doc-close-save")
                    .test_support()
                    .child(
                        Button::new("md-close-save")
                            .small()
                            .primary()
                            .label(i18n::t(lang, "tools.text_editor.save"))
                            .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                                if let Some(view) = this.markdown_mut() {
                                    view.confirm_close_save(window, cx);
                                }
                            })),
                    ),
            );
        }

        Some(
            div()
                .id("md-doc-close-dialog")
                .test_support()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(12.))
                .py(px(6.))
                .border_b_1()
                .border_color(theme.border)
                .bg(theme.muted)
                .child(
                    div()
                        .flex()
                        .min_w_0()
                        .flex_1()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .truncate()
                                .text_size(gpui::rems(12.0 / 15.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(theme.foreground)
                                .child(heading),
                        )
                        .child(
                            div()
                                .truncate()
                                .text_size(gpui::rems(12.0 / 15.0))
                                .text_color(theme.muted_foreground)
                                .child(desc),
                        ),
                )
                .child(buttons)
                .into_any_element(),
        )
    }

    /// 外部修改冲突条：覆盖 / 对比磁盘快照 / 重新加载 / 取消。
    fn conflict_bar(&self, lang: Lang, cx: &Context<ToolView>) -> Option<AnyElement> {
        if !self.conflict {
            return None;
        }
        let theme = cx.theme();
        let name = self
            .path
            .as_ref()
            .map_or_else(|| "untitled.md".to_string(), |path| file_name(path));
        let desc = i18n::t_with(
            lang,
            "tools.text_editor.modified_desc",
            &[("name", &name)],
        );
        let button = |id: &'static str,
                      label: &'static str,
                      on_click: fn(&mut ToolView, &mut Window, &mut Context<ToolView>)| {
            div().id(id).test_support().child(
                Button::new(gpui::SharedString::from(format!("{id}-btn")))
                    .small()
                    .label(label)
                    .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                        on_click(this, window, cx);
                    })),
            )
        };
        Some(
            div()
                .id("md-conflict-bar")
                .test_support()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(12.))
                .py(px(6.))
                .border_b_1()
                .border_color(theme.warning.opacity(0.5))
                .bg(theme.warning.opacity(0.1))
                .child(
                    div()
                        .flex()
                        .min_w_0()
                        .flex_1()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .text_size(gpui::rems(12.0 / 15.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(theme.foreground)
                                .child(i18n::t(lang, "tools.text_editor.modified_title")),
                        )
                        .child(
                            div()
                                .text_size(gpui::rems(11.0 / 15.0))
                                .text_color(theme.muted_foreground)
                                .child(desc),
                        ),
                )
                .child(button(
                    "md-conflict-cancel",
                    i18n::t(lang, "tools.text_editor.cancel"),
                    |this, _, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.cancel_conflict(cx);
                        }
                    },
                ))
                .child(button(
                    "md-conflict-reload",
                    i18n::t(lang, "tools.text_editor.modified_reload"),
                    |this, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.reload_conflict_disk(window, cx);
                        }
                    },
                ))
                .child(button(
                    "md-conflict-compare",
                    i18n::t(lang, "tools.text_editor.modified_compare"),
                    |this, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.compare_conflict_disk(window, cx);
                        }
                    },
                ))
                .child(div().id("md-conflict-overwrite").test_support().child(
                    Button::new("md-conflict-overwrite-btn")
                        .small()
                        .primary()
                        .label(i18n::t(lang, "tools.text_editor.modified_overwrite"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.markdown_mut() {
                                view.confirm_conflict_overwrite(window, cx);
                            }
                        })),
                ))
                .into_any_element(),
        )
    }

    /// 重命名 Tab 条：单行输入框 + 确定 / 取消。
    fn rename_bar(&self, lang: Lang, cx: &Context<ToolView>) -> Option<AnyElement> {
        let target = self.rename_target.as_ref()?;
        let input = self.rename_input.as_ref()?;
        let theme = cx.theme();
        if !self.tabs.iter().any(|tab| tab.id == *target) {
            return None;
        }
        Some(
            div()
                .id("md-doc-rename-dialog")
                .test_support()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(12.))
                .py(px(6.))
                .border_b_1()
                .border_color(theme.border)
                .bg(theme.muted)
                .child(
                    div()
                        .flex_shrink_0()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.markdown_editor.rename_dialog_title")),
                )
                .child(
                    div()
                        .id("md-doc-rename-input")
                        .test_support()
                        .w(px(260.))
                        .h(px(28.))
                        .child(CodeEditor::new(input).h_full().w_full()),
                )
                .child(
                    div()
                        .id("md-doc-rename-confirm")
                        .test_support()
                        .child(
                            Button::new("md-rename-confirm")
                                .small()
                                .primary()
                                .label(i18n::t(lang, "chrome.common.confirm"))
                                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                                    if let Some(view) = this.markdown_mut() {
                                        view.confirm_rename(cx);
                                    }
                                })),
                        ),
                )
                .child(
                    div()
                        .id("md-doc-rename-cancel")
                        .test_support()
                        .child(
                            Button::new("md-rename-cancel")
                                .small()
                                .ghost()
                                .label(i18n::t(lang, "chrome.common.cancel"))
                                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                                    if let Some(view) = this.markdown_mut() {
                                        view.cancel_rename(cx);
                                    }
                                })),
                        ),
                )
                .into_any_element(),
        )
    }

    /// 多文档 Tab 栏：固定优先排序、脏点、关闭、新建。
    #[allow(clippy::too_many_lines)]
    fn tabs_bar(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let mut scroll = div()
            .id("md-doc-tab-scroll")
            .flex()
            .h_full()
            .flex_1()
            .min_w_0()
            .items_center()
            .gap(px(1.))
            .overflow_x_scroll()
            .track_scroll(&self.tabs_scroll)
            .px(px(2.));
        for index in self.display_order() {
            let tab = &self.tabs[index];
            let active = index == self.active;
            let tab_id = tab.id.clone();
            let select_id = tab_id.clone();
            let close_id = tab_id.clone();
            let middle_id = tab_id.clone();
            let pin_id = tab_id.clone();
            let menu_activate_id = tab_id.clone();
            let menu_pin_id = tab_id.clone();
            let menu_rename_id = tab_id.clone();
            let menu_close_id = tab_id.clone();
            let menu_entity = cx.entity();
            let pinned = tab.pinned;
            let dirty = tab.dirty;
            let title = tab.title.clone();
            let pin_label = if pinned {
                i18n::t(lang, "tools.markdown_editor.tab_unpin").to_string()
            } else {
                i18n::t(lang, "tools.markdown_editor.tab_pin").to_string()
            };
            let menu_pin_label = pin_label.clone();
            let close_label = i18n::t_with(
                lang,
                "tools.markdown_editor.close_tab_aria",
                &[("title", &title)],
            );
            let mut item = div()
                .id(SharedString::from(format!("md-tab-{tab_id}")))
                .test_support()
                .relative()
                .flex_shrink_0()
                .h_full()
                .min_w(px(110.))
                .max_w(px(200.))
                .flex()
                .items_center()
                .gap(px(5.))
                .px(px(8.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(if active {
                    theme.foreground
                } else {
                    theme.muted_foreground
                })
                .when(active, |this| this.bg(theme.popover))
                .when(!active, |this| {
                    let hover = theme.accent;
                    this.hover(move |style| style.bg(hover))
                })
                .cursor_pointer()
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.markdown_mut() {
                        view.select_tab_id(&select_id, window, cx);
                    }
                }))
                .on_mouse_down(
                    MouseButton::Middle,
                    cx.listener(move |this: &mut ToolView, _, window, cx| {
                        cx.stop_propagation();
                        if let Some(view) = this.markdown_mut() {
                            view.request_close_tab_id(&middle_id, window, cx);
                        }
                    }),
                )
                .context_menu(crate::ui::gated_context_menu(move |menu, _window, _cx| {
                    let activate_entity = menu_entity.clone();
                    let activate_id = menu_activate_id.clone();
                    let pin_entity = menu_entity.clone();
                    let pin_id = menu_pin_id.clone();
                    let rename_entity = menu_entity.clone();
                    let rename_id = menu_rename_id.clone();
                    let close_entity = menu_entity.clone();
                    let close_id = menu_close_id.clone();
                    menu.item(
                        tab_menu_item(
                            "md-tab-menu-activate",
                            i18n::t(lang, "tools.markdown_editor.tab_activate").to_string(),
                        )
                        .on_click(move |_, window, cx| {
                            activate_entity.update(cx, |this, cx| {
                                if let Some(view) = this.markdown_mut() {
                                    view.select_tab_id(&activate_id, window, cx);
                                }
                            });
                        }),
                    )
                    .item(
                        tab_menu_item("md-tab-menu-pin", menu_pin_label.clone())
                            .checked(pinned)
                            .on_click(move |_, _, cx| {
                                pin_entity.update(cx, |this, cx| {
                                    if let Some(view) = this.markdown_mut() {
                                        view.toggle_pin(&pin_id, cx);
                                    }
                                });
                            }),
                    )
                    .item(
                        tab_menu_item(
                            "md-tab-menu-rename",
                            i18n::t(lang, "tools.markdown_editor.tab_rename").to_string(),
                        )
                        .on_click(move |_, window, cx| {
                            rename_entity.update(cx, |this, cx| {
                                if let Some(view) = this.markdown_mut() {
                                    view.start_rename(&rename_id, window, cx);
                                }
                            });
                        }),
                    )
                    .separator()
                    .item(
                        tab_menu_item(
                            "md-tab-menu-close",
                            i18n::t(lang, "tools.markdown_editor.close").to_string(),
                        )
                        .on_click(move |_, window, cx| {
                            close_entity.update(cx, |this, cx| {
                                if let Some(view) = this.markdown_mut() {
                                    view.request_close_tab_id(&close_id, window, cx);
                                }
                            });
                        }),
                    )
                }))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(if pinned {
                            "pin"
                        } else {
                            "file-text"
                        }))
                        .size(px(12.))
                        .text_color(if pinned {
                            theme.primary
                        } else {
                            theme.muted_foreground
                        }),
                )
                .child(div().min_w_0().flex_1().truncate().child(title))
                .child(
                    div()
                        .id(SharedString::from(format!("md-tab-pin-{pin_id}")))
                        .test_support()
                        .flex()
                        .flex_shrink_0()
                        .items_center()
                        .justify_center()
                        .size(px(16.))
                        .rounded(px(6.))
                        .text_color(if pinned {
                            theme.primary
                        } else {
                            theme.muted_foreground
                        })
                        .hover({
                            let hover = theme.accent;
                            let foreground = theme.foreground;
                            move |style| style.bg(hover).text_color(foreground)
                        })
                        .tooltip(move |window, cx| {
                            crate::ui::tooltip(pin_label.clone()).build(window, cx)
                        })
                        .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                            cx.stop_propagation();
                            if let Some(view) = this.markdown_mut() {
                                view.toggle_pin(&pin_id, cx);
                            }
                        }))
                        .child(
                            Icon::empty()
                                .path(crate::ui::icon_path("pin"))
                                .size(px(11.)),
                        ),
                );
            if dirty {
                item = item.child(
                    div()
                        .flex_shrink_0()
                        .size(px(6.))
                        .rounded_full()
                        .bg(theme.primary),
                );
            }
            item = item.child(
                div()
                    .id(SharedString::from(format!("md-tab-close-{tab_id}")))
                    .test_support()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .size(px(15.))
                    .rounded(px(6.))
                    .text_color(theme.muted_foreground)
                    .hover({
                        let danger = theme.danger;
                        let foreground = theme.danger_foreground;
                        move |style| style.bg(danger).text_color(foreground)
                    })
                    .tooltip(move |window, cx| {
                        crate::ui::tooltip(close_label.clone()).build(window, cx)
                    })
                    .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                        cx.stop_propagation();
                        if let Some(view) = this.markdown_mut() {
                            view.request_close_tab_id(&close_id, window, cx);
                        }
                    }))
                    .child("×"),
            );
            if active {
                item = item.child(
                    div()
                        .absolute()
                        .bottom_0()
                        .left_0()
                        .right_0()
                        .h(px(2.))
                        .bg(theme.primary),
                );
            }
            scroll = scroll.child(item);
        }
        let new_label = i18n::t(lang, "tools.markdown_editor.new_doc").to_string();
        let new_tooltip = new_label.clone();
        div()
            .id("md-doc-tabs")
            .test_support()
            .flex()
            .h(px(28.))
            .flex_shrink_0()
            .items_center()
            .border_b_1()
            .border_color(theme.border)
            .bg(theme.background)
            .child(scroll)
            .child(
                div()
                    .id("md-new-tab")
                    .test_support()
                    .role(gpui::Role::Button)
                    .aria_label(new_label)
                    .flex()
                    .h_full()
                    .w(px(28.))
                    .flex_shrink_0()
                    .items_center()
                    .justify_center()
                    .border_l_1()
                    .border_color(theme.border)
                    .text_color(theme.muted_foreground)
                    .cursor_pointer()
                    .hover({
                        let hover = theme.accent;
                        let foreground = theme.foreground;
                        move |style| style.bg(hover).text_color(foreground)
                    })
                    .tooltip(move |window, cx| {
                        crate::ui::tooltip(new_tooltip.clone()).build(window, cx)
                    })
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.new_tab(window, cx);
                        }
                    }))
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path("plus"))
                            .size(px(13.)),
                    ),
            )
            .into_any_element()
    }

    /// 左侧大纲卡：头部折叠列表，条目按标题级别缩进。
    #[allow(clippy::too_many_lines)]
    fn outline_panel(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let items = self.outline_items(cx);
        let mut card = div()
            .id("md-outline-panel")
            .test_support()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .overflow_hidden()
            .rounded(px(6.))
            .border_1()
            .border_color(theme.sidebar_border)
            .bg(theme.sidebar)
            .text_color(theme.sidebar_foreground);

        let collapse_icon = if self.outline_list_open {
            "chevron-down"
        } else {
            "chevron-right"
        };
        card = card.child(
            div()
                .id("md-outline-collapse")
                .flex()
                .h(px(28.))
                .flex_shrink_0()
                .items_center()
                .gap(px(4.))
                .border_b_1()
                .border_color(theme.sidebar_border)
                .px(px(10.))
                .cursor_pointer()
                .hover({
                    let hover = theme.sidebar_accent;
                    move |style| style.bg(hover)
                })
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.markdown_mut() {
                        view.toggle_outline_list(cx);
                    }
                }))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(collapse_icon))
                        .size(px(12.))
                        .text_color(theme.muted_foreground),
                )
                .child(
                    div()
                        .min_w_0()
                        .flex_1()
                        .truncate()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.markdown_editor.outline_title")),
                )
                .child(
                    div()
                        .flex_shrink_0()
                        .rounded(px(6.))
                        .bg(theme.sidebar_primary.opacity(0.15))
                        .px(px(5.))
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.sidebar_primary)
                        .child(items.len().to_string()),
                ),
        );

        if self.outline_list_open {
            let body = if items.is_empty() {
                div()
                    .id("md-outline-empty")
                    .test_support()
                    .px(px(12.))
                    .py(px(8.))
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.markdown_editor.outline_empty"))
                    .into_any_element()
            } else {
                let mut list = div().flex().flex_col().gap(px(1.)).p(px(6.));
                for (index, item) in items.iter().enumerate() {
                    let active = self.active_outline == Some(index);
                    let indent = f32::from(item.level.saturating_sub(1)) * 10.;
                    let text = item.text.clone();
                    list = list.child(
                        div()
                            .id(SharedString::from(format!("md-outline-item-{index}")))
                            .test_support()
                            .flex()
                            .h(px(26.))
                            .w_full()
                            .items_center()
                            .rounded(px(6.))
                            .pl(px(6. + indent))
                            .pr(px(6.))
                            .text_size(gpui::rems(12.0 / 15.0))
                            .text_color(if active {
                                theme.sidebar_primary
                            } else {
                                theme.sidebar_foreground
                            })
                            .when(active, |this| {
                                this.bg(theme.sidebar_primary.opacity(0.15))
                            })
                            .when(!active, |this| {
                                let hover = theme.sidebar_accent;
                                this.hover(move |style| style.bg(hover))
                            })
                            .cursor_pointer()
                            .child(div().min_w_0().flex_1().truncate().child(text))
                            .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                                if let Some(view) = this.markdown_mut() {
                                    view.jump_to_outline(index, window, cx);
                                }
                            })),
                    );
                }
                list.into_any_element()
            };
            card = card.child(
                div()
                    .id("md-outline-list")
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(body),
            );
        }
        card.into_any_element()
    }

    #[allow(clippy::too_many_lines)] // 工具栏按钮多，集中一处便于对齐 Tauri
    fn toolbar(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let foreground = theme.foreground;
        let hover = theme.accent;

        let action = |id: &'static str, icon: &'static str, label: String| {
            let tooltip = label.clone();
            div()
                .id(id)
                .role(gpui::Role::Button)
                .aria_label(label)
                .flex()
                .items_center()
                .justify_center()
                .size(px(26.))
                .rounded(px(6.))
                .text_color(muted)
                .cursor_pointer()
                .hover(move |style| style.bg(hover).text_color(foreground))
                .tooltip(move |window, cx| {
                    crate::ui::tooltip(tooltip.clone()).build(window, cx)
                })
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(icon))
                        .size(px(14.)),
                )
        };

        let mode_button =
            |id: &'static str, icon: &'static str, mode: MarkdownViewMode, label_key: &'static str| {
                let label = i18n::t(lang, label_key).to_string();
                let tooltip = label.clone();
                let selected = self.view_mode == mode;
                div()
                    .id(id)
                    .test_support()
                    .role(gpui::Role::Button)
                    .aria_label(label)
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(px(26.))
                    .rounded(px(6.))
                    .text_color(if selected { foreground } else { muted })
                    .when(selected, |this| this.bg(theme.accent))
                    .cursor_pointer()
                    .hover(move |style| style.bg(hover).text_color(foreground))
                    .tooltip(move |window, cx| {
                        crate::ui::tooltip(tooltip.clone()).build(window, cx)
                    })
                    .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.set_view_mode(mode, cx);
                        }
                    }))
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path(icon))
                            .size(px(14.)),
                    )
            };

        let outline_label = i18n::t(lang, "tools.markdown_editor.outline_toggle").to_string();
        let outline_tooltip = outline_label.clone();
        let outline_selected = self.outline_open;
        let outline_button = div()
            .id("md-outline-toggle")
            .test_support()
            .role(gpui::Role::Button)
            .aria_label(outline_label)
            .flex()
            .items_center()
            .justify_center()
            .size(px(26.))
            .rounded(px(6.))
            .text_color(if outline_selected { foreground } else { muted })
            .when(outline_selected, |this| this.bg(theme.accent))
            .cursor_pointer()
            .hover(move |style| style.bg(hover).text_color(foreground))
            .tooltip(move |window, cx| {
                crate::ui::tooltip(outline_tooltip.clone()).build(window, cx)
            })
            .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.markdown_mut() {
                    view.toggle_outline(cx);
                }
            }))
            .child(
                Icon::empty()
                    .path(crate::ui::icon_path("list"))
                    .size(px(14.)),
            );

        let mut row = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(2.))
            .h(px(34.))
            .px(px(8.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                action("md-fmt-bold", "bold", i18n::t(lang, "tools.markdown_editor.fmt_bold").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            let placeholder = i18n::t(view.lang, "tools.markdown_editor.ph_bold").to_string();
                            view.wrap_marker("**", "**", &placeholder, window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-italic", "italic", i18n::t(lang, "tools.markdown_editor.fmt_italic").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            let placeholder = i18n::t(view.lang, "tools.markdown_editor.ph_italic").to_string();
                            view.wrap_marker("*", "*", &placeholder, window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-strike", "strikethrough", i18n::t(lang, "tools.markdown_editor.fmt_strike").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            let placeholder = i18n::t(view.lang, "tools.markdown_editor.ph_strike").to_string();
                            view.wrap_marker("~~", "~~", &placeholder, window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-code", "code", i18n::t(lang, "tools.markdown_editor.fmt_inline_code").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            let placeholder = i18n::t(view.lang, "tools.markdown_editor.ph_code").to_string();
                            view.wrap_marker("`", "`", &placeholder, window, cx);
                        }
                    })),
            )
            .child(divider(muted))
            .child(
                action("md-fmt-h1", "heading-1", i18n::t(lang, "tools.markdown_editor.fmt_h1").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.prefix_marker("# ", window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-h2", "heading-2", i18n::t(lang, "tools.markdown_editor.fmt_h2").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.prefix_marker("## ", window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-quote", "text-quote", i18n::t(lang, "tools.markdown_editor.fmt_quote").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.prefix_marker("> ", window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-bullet", "list", i18n::t(lang, "tools.markdown_editor.fmt_bullet").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.prefix_marker("- ", window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-ordered", "list-ordered", i18n::t(lang, "tools.markdown_editor.fmt_ordered").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.prefix_marker("1. ", window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-task", "list-checks", i18n::t(lang, "tools.markdown_editor.fmt_task").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.prefix_marker("- [ ] ", window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-table", "table", i18n::t(lang, "tools.markdown_editor.fmt_table").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            let col_a = i18n::t(view.lang, "tools.markdown_editor.table_col_a").to_string();
                            let col_b = i18n::t(view.lang, "tools.markdown_editor.table_col_b").to_string();
                            let cell = i18n::t(view.lang, "tools.markdown_editor.table_cell").to_string();
                            let template = format!(
                                "| {col_a} | {col_b} |\n| --- | --- |\n| {cell} | {cell} |\n"
                            );
                            view.insert_template(template, window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-link", "link", i18n::t(lang, "tools.markdown_editor.fmt_link").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            let placeholder = i18n::t(view.lang, "tools.markdown_editor.link_text").to_string();
                            view.wrap_marker("[", "](https://)", &placeholder, window, cx);
                        }
                    })),
            )
            .child(divider(muted))
            .child(mode_button(
                "md-view-split",
                "columns-2",
                MarkdownViewMode::Split,
                "tools.markdown_editor.view_split",
            ))
            .child(mode_button(
                "md-view-source",
                "file-code",
                MarkdownViewMode::Source,
                "tools.markdown_editor.view_edit",
            ))
            .child(mode_button(
                "md-view-preview",
                "eye",
                MarkdownViewMode::Preview,
                "tools.markdown_editor.view_preview",
            ))
            .child(outline_button)
            .child(
                div()
                    .id("md-theme-select")
                    .test_support()
                    .w(px(124.))
                    .flex_shrink_0()
                    .child(
                        Select::new(&self.theme_select)
                            .small()
                            .accessibility_label(i18n::t(
                                lang,
                                "tools.markdown_editor.theme_select_aria",
                            )),
                    ),
            )
            .child(divider(muted))
            .child(
                div()
                    .id("md-copy-rich")
                    .test_support()
                    .child(config::header_action(
                        "md-copy-rich-button",
                        i18n::t(lang, "tools.markdown_editor.copy_rich"),
                        Some("copy"),
                        cx,
                        cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.markdown_mut() {
                                view.copy_rich(cx);
                            }
                        }),
                    )),
            );

        row = row.child(div().flex_1());
        row.into_any_element()
    }
}

fn divider(color: gpui::Hsla) -> AnyElement {
    div()
        .mx(px(4.))
        .h(px(16.))
        .w(px(1.))
        .bg(color.opacity(0.4))
        .into_any_element()
}

/// 标签右键菜单项：保留 `test_support` 观察点，便于无头测试按 id 定位点击。
fn tab_menu_item(id: &'static str, label: String) -> PopupMenuItem {
    PopupMenuItem::element(move |_, _| {
        div()
            .id(id)
            .test_support()
            .w_full()
            .child(label.clone())
    })
}

/// 渲染单个预览块。
#[allow(
    clippy::too_many_arguments,
    clippy::too_many_lines,
    clippy::cast_precision_loss
)] // 图像像素尺寸 < 2^23
fn render_block(
    view: &MarkdownEditorView,
    block: &Block,
    dpr: f32,
    style: &PreviewStyle,
    tasks: &Cell<usize>,
    tables: &Cell<usize>,
    htmls: &Cell<usize>,
    codes: &Cell<usize>,
    cx: &Context<ToolView>,
) -> AnyElement {
    let foreground = style.foreground;
    let muted = style.muted;
    let mono = style.mono.clone();
    match block {
        Block::Heading { level, runs } => {
            let (size, weight) = match level {
                1 => (24., FontWeight::BOLD),
                2 => (20., FontWeight::BOLD),
                3 => (17., FontWeight::SEMIBOLD),
                4 => (15., FontWeight::SEMIBOLD),
                5 => (14., FontWeight::SEMIBOLD),
                _ => (13., FontWeight::SEMIBOLD),
            };
            inline_element(view, dpr, runs, size, weight, foreground, style, cx)
        }
        Block::Paragraph(runs) => {
            inline_element(view, dpr, runs, 13., FontWeight::NORMAL, foreground, style, cx)
        }
        Block::Code { language, text } => {
            if language.eq_ignore_ascii_case("mermaid")
                && let Some(image) = mermaid_image(view, text, dpr, style.background.l < 0.5)
            {
                // SVG 的固有尺寸可能远大于分栏宽度；按比例缩到可视框内，
                // 避免大图撑满预览并压掉后面的块。
                let size = image.size(0);
                let raw_w = size.width.0.max(1) as f32 / dpr;
                let raw_h = size.height.0.max(1) as f32 / dpr;
                let scale = (640.0 / raw_w).min(520.0 / raw_h).min(1.0);
                return div()
                    .flex()
                    .w_full()
                    .justify_center()
                    .p(px(6.))
                    .child(
                        img(image)
                            .w(px(raw_w * scale))
                            .h(px(raw_h * scale))
                            .object_fit(gpui::ObjectFit::Contain)
                            .max_w_full(),
                    )
                    .into_any_element();
            }
            let index = codes.get();
            codes.set(index + 1);
            code_block(language, text, style, index, cx)
        }
        Block::Quote(inner) => div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .border_l_3()
            .border_color(style.primary.opacity(0.4))
            .pl(px(12.))
            .children(
                inner
                    .iter()
                    .map(|block| render_block(view, block, dpr, style, tasks, tables, htmls, codes, cx)),
            )
            .into_any_element(),
        Block::List {
            ordered,
            start,
            items,
        } => {
            let mut list = div().flex().flex_col().gap(px(4.));
            for (index, item) in items.iter().enumerate() {
                let marker = item.checked.map_or(
                    if *ordered { "" } else { "•" },
                    |checked| if checked { "☑" } else { "☐" },
                );
                let number = if *ordered && item.checked.is_none() {
                    Some(format!("{}", start + index as u64))
                } else {
                    None
                };
                let mut row = div()
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .text_size(gpui::rems(1.0))
                    .text_color(foreground);
                if let Some(number) = number {
                    row = row.child(
                        div()
                            .flex_shrink_0()
                            .min_w(px(18.))
                            .text_color(muted)
                            .child(number),
                    );
                } else if let Some(checked) = item.checked {
                    let ordinal = tasks.get();
                    tasks.set(ordinal + 1);
                    let hover_bg = style.accent;
                    row = row.child(
                        div()
                            .id(SharedString::from(format!("md-task-{ordinal}")))
                            .test_support()
                            .role(gpui::Role::Button)
                            .aria_label(if checked {
                                i18n::t(view.lang, "tools.markdown_editor.uncheck_task")
                            } else {
                                i18n::t(view.lang, "tools.markdown_editor.check_task")
                            })
                            .flex_shrink_0()
                            .min_w(px(18.))
                            .text_color(if checked { style.primary } else { muted })
                            .cursor_pointer()
                            .hover(move |s| s.bg(hover_bg))
                            .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                                if let Some(view) = this.markdown_mut() {
                                    view.toggle_preview_task(ordinal, !checked, window, cx);
                                }
                            }))
                            .child(marker),
                    );
                } else {
                    row = row.child(
                        div()
                            .flex_shrink_0()
                            .min_w(px(18.))
                            .text_color(muted)
                            .child(marker),
                    );
                }
                row = row.child(div().flex().flex_col().gap(px(4.)).children(
                    item.blocks
                        .iter()
                        .map(|block| render_block(view, block, dpr, style, tasks, tables, htmls, codes, cx)),
                ));
                list = list.child(row);
            }
            list.into_any_element()
        }
        Block::Table(table) => {
            let table_index = tables.get();
            tables.set(table_index + 1);
            let mut body = div()
                .flex()
                .flex_col()
                .rounded(px(6.))
                .border_1()
                .border_color(style.border)
                .overflow_hidden();
            if !table.header.is_empty() {
                let mut header = div()
                    .flex()
                    .w_full()
                    .border_b_1()
                    .border_color(style.border)
                    .bg(style.accent);
                for (col, cell) in table.header[0].iter().enumerate() {
                    header = header.child(table_cell(
                        view,
                        table_index,
                        0,
                        col,
                        cell,
                        true,
                        style,
                        cx,
                    ));
                }
                body = body.child(header);
            }
            for (row_index, row) in table.rows.iter().enumerate() {
                let mut row_el = div()
                    .flex()
                    .w_full()
                    .border_b_1()
                    .border_color(style.border);
                for (col, cell) in row.iter().enumerate() {
                    row_el = row_el.child(table_cell(
                        view,
                        table_index,
                        row_index + 1,
                        col,
                        cell,
                        false,
                        style,
                        cx,
                    ));
                }
                body = body.child(row_el);
            }
            div().overflow_x_scrollbar().child(body).into_any_element()
        }
        Block::Rule => div()
            .h(px(1.))
            .w_full()
            .bg(style.border)
            .into_any_element(),
        Block::Math { latex } => render_math(view, latex, dpr, style, cx),
        Block::Html(html) => {
            let ordinal = htmls.get();
            htmls.set(ordinal + 1);
            let editing = view.html_editing == Some(ordinal);
            let accent = style.accent;
            let block_el = div()
                .id(SharedString::from(format!("md-html-{ordinal}")))
                .test_support()
                .w_full()
                .rounded(px(6.))
                .bg(style.accent)
                .p(px(8.))
                .font_family(mono)
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(muted);
            if editing {
                block_el
                    .child(
                        div()
                            .id("md-html-editor")
                            .test_support()
                            .w_full()
                            .child(
                                Input::new(&view.html_input)
                                    .small()
                                    .appearance(false)
                                    .cleanable(false),
                            ),
                    )
                    .into_any_element()
            } else {
                block_el
                    .cursor_pointer()
                    .hover(move |this| this.bg(accent))
                    .on_click(cx.listener(
                        move |this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.markdown_mut() {
                                view.begin_html_edit(ordinal, window, cx);
                            }
                        },
                    ))
                    .child(html.clone())
                    .into_any_element()
            }
        }
    }
}

/// 单个 run 的 StyledText（含行内公式的段落按 run 拆分渲染）。
fn single_run_text(run: &InlineRun, color: gpui::Hsla, style: &PreviewStyle) -> StyledText {
    let len = run.text.len();
    let mut styled = StyledText::new(run.text.clone());
    if run.bold || run.italic || run.strike || run.code || run.link.is_some() {
        let highlight = HighlightStyle {
            color: run.link.as_ref().map(|_| style.primary).or(Some(color)),
            font_weight: run.bold.then_some(FontWeight::BOLD),
            font_style: run.italic.then_some(FontStyle::Italic),
            background_color: run.code.then_some(style.accent),
            strikethrough: run.strike.then_some(StrikethroughStyle {
                thickness: px(1.),
                color: Some(style.muted),
            }),
            ..HighlightStyle::default()
        };
        styled = styled.with_highlights(vec![(0..len, highlight)]);
    }
    if run.code {
        styled = styled.with_font_family_overrides(vec![(0..len, style.mono.clone())]);
    }
    styled
}

/// 行内图片：仅本地路径（相对 Markdown 文件）或 `file://`；远程 URL 不联网。
/// `image_size` 来自 Typora `=WxH` 语法，按请求尺寸渲染并受 640×360 视图框约束。
#[allow(clippy::too_many_arguments)]
fn image_element(
    view: &MarkdownEditorView,
    source: &str,
    alt: &str,
    size: f32,
    style: &PreviewStyle,
    image_size: Option<crate::logic::markdown::ImageSize>,
    cx: &Context<ToolView>,
) -> AnyElement {
    let _ = cx;
    let Some(path) = resolve_image_source(view.path.as_deref(), source) else {
        return image_placeholder(source, alt, size, style);
    };
    if !path.is_file() {
        return image_placeholder(source, alt, size, style);
    }
    let mut image = img(path)
        .max_w(px(640.))
        .max_h(px(360.))
        .object_fit(gpui::ObjectFit::Contain)
        .rounded(px(6.));
    if let Some(size) = image_size {
        if let Some(width) = size.width {
            image = image.w(px(f32::from(u16::try_from(width).unwrap_or(u16::MAX))));
        }
        if let Some(height) = size.height {
            image = image.h(px(f32::from(u16::try_from(height).unwrap_or(u16::MAX))));
        }
    }
    div()
        .flex()
        .items_center()
        .py(px(2.))
        .child(image)
        .into_any_element()
}

fn image_placeholder(source: &str, alt: &str, size: f32, style: &PreviewStyle) -> AnyElement {
    let label = if alt.is_empty() { source } else { alt };
    let placeholder = i18n::t_with(
        i18n::current(),
        "tools.markdown_editor.image_placeholder",
        &[("label", label), ("source", source)],
    );
    div()
        .rounded(px(6.))
        .bg(style.accent)
        .px(px(6.))
        .py(px(2.))
        .text_size(px(size * 0.85))
        .text_color(style.muted)
        .child(placeholder)
        .into_any_element()
}

/// 解析图片源：`mdasset:` 指向共享资产目录；相对路径基于 Markdown 文件目录；
/// 远程 / `data:` 一律拒绝。
fn resolve_image_source(base: Option<&Path>, source: &str) -> Option<PathBuf> {
    let source = source.trim();
    if let Some(name) = source.strip_prefix("mdasset:") {
        return valid_asset_name(name).then(|| markdown_assets_dir().join(name));
    }
    if source.is_empty()
        || source.starts_with("http://")
        || source.starts_with("https://")
        || source.starts_with("data:")
    {
        return None;
    }
    let raw = source.strip_prefix("file://").unwrap_or(source);
    // Windows 的 file:///C:/... 去掉前导斜杠后再按绝对路径处理。
    let raw = if cfg!(windows) {
        raw.strip_prefix('/')
            .filter(|rest| rest.as_bytes().get(1) == Some(&b':'))
            .unwrap_or(raw)
    } else {
        raw
    };
    let path = PathBuf::from(raw);
    if path.is_absolute() {
        return Some(path);
    }
    Some(base?.parent()?.join(path))
}

/// 资产目录：与 Tauri `app_data_dir/markdown_assets` 同路径、同命名白名单。
fn markdown_assets_dir() -> PathBuf {
    #[cfg(test)]
    if let Some(dir) = std::env::var_os("QRAFT_GPUI_MARKDOWN_ASSETS") {
        return PathBuf::from(dir);
    }
    qraft_runtime::paths::data_dir().join("markdown_assets")
}

/// 资产文件名白名单：仅 ASCII 字母数字与 `. _ -`，禁止 `..` 与路径分隔符。
fn valid_asset_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 128
        && !name.contains("..")
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

/// 写入一张图片资产并返回文件名（`img-<时间戳>-<随机>.<ext>`）。
fn save_markdown_asset(bytes: &[u8], ext: &str) -> Result<String, String> {
    let dir = markdown_assets_dir();
    std::fs::create_dir_all(&dir).map_err(|error| error.to_string())?;
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis());
    let mut attempts = 0_u32;
    loop {
        let random = rand::random::<u32>();
        let name = format!("img-{millis:x}-{random:08x}.{ext}");
        if !dir.join(&name).exists() {
            std::fs::write(dir.join(&name), bytes).map_err(|error| error.to_string())?;
            return Ok(name);
        }
        attempts += 1;
        if attempts > 8 {
            return Err("asset name collision".to_string());
        }
    }
}

/// 行内公式栅格化：按（公式 / 字号 / DPI / 前景色）缓存，失败返回 `None`。
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn math_image(
    view: &MarkdownEditorView,
    latex: &str,
    font_size: f32,
    dpr: f32,
    style: &PreviewStyle,
) -> Option<MathImage> {
    let color = style.foreground;
    let rgba: gpui::Rgba = color.into();
    let key = MathCacheKey {
        latex: latex.to_string(),
        font_bits: font_size.to_bits(),
        dpr_bits: dpr.to_bits(),
        color: [
            (rgba.r * 255.0).round() as u8,
            (rgba.g * 255.0).round() as u8,
            (rgba.b * 255.0).round() as u8,
            (rgba.a * 255.0).round() as u8,
        ],
    };
    let mut cache = view.math_cache.borrow_mut();
    if cache.len() >= MATH_CACHE_MAX && !cache.contains_key(&key) {
        cache.clear();
    }
    cache
        .entry(key)
        .or_insert_with(|| {
            ratex_gpui::render::render_latex(latex, font_size, dpr, color).map(|rendered| {
                MathImage {
                    image: rendered.image,
                    width: rendered.width,
                    height: rendered.height,
                }
            })
        })
        .clone()
}

/// 行间公式：按（公式 / 字号 / DPI / 前景色）缓存栅格化结果；失败回退源码。
fn render_math(
    view: &MarkdownEditorView,
    latex: &str,
    dpr: f32,
    style: &PreviewStyle,
    cx: &Context<ToolView>,
) -> AnyElement {
    let _ = cx;
    math_image(view, latex, MATH_FONT_SIZE, dpr, style).map_or_else(
        || {
            div()
                .rounded(px(6.))
                .bg(style.accent)
                .p(px(8.))
                .font_family(style.mono.clone())
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(style.muted)
                .child(format!("$$\n{latex}\n$$"))
                .into_any_element()
        },
        |math| {
            div()
                .flex()
                .w_full()
                .justify_center()
                .py(px(4.))
                .child(
                    img(math.image)
                        .w(px(math.width))
                        .h(px(math.height))
                        .max_w_full(),
                )
                .into_any_element()
        },
    )
}

/// 代码块外观（Mermaid 渲染失败时也复用它显示源码）；标题行带语言与复制按钮。
fn code_block(
    language: &str,
    text: &str,
    style: &PreviewStyle,
    index: usize,
    cx: &Context<ToolView>,
) -> AnyElement {
    let copy_text = text.to_string();
    let copy_label = i18n::t(i18n::current(), "chrome.copy");
    let chip_hover_bg = style.border;
    let chip_text = style.foreground;
    let header = div()
        .flex()
        .items_center()
        .justify_between()
        .gap(px(8.))
        .child(
            div()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(style.muted)
                .child(language.to_uppercase()),
        )
        .child(
            div()
                .id(gpui::SharedString::from(format!("md-code-copy-{index}")))
                .test_support()
                .role(gpui::Role::Button)
                .aria_label(copy_label)
                .flex()
                .items_center()
                .gap(px(4.))
                .rounded(px(4.))
                .px(px(4.))
                .py(px(1.))
                .cursor_pointer()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(style.muted)
                .hover(move |this| this.bg(chip_hover_bg).text_color(chip_text))
                .on_click(cx.listener(move |_: &mut ToolView, _, _, cx| {
                    cx.stop_propagation();
                    crate::ui::toast_bus::copy(copy_text.clone(), cx);
                }))
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path("copy"))
                        .size(px(12.)),
                )
                .child(copy_label),
        );
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .rounded(px(6.))
        .bg(style.accent)
        .p(px(10.))
        .font_family(style.mono.clone())
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(style.foreground)
        .child(header)
        .child(StyledText::new(text.to_string()))
        .into_any_element()
}

/// gpui 的 SVG 栅格化器（系统字体表只加载一次）。
fn svg_renderer() -> &'static gpui::SvgRenderer {
    static RENDERER: std::sync::OnceLock<gpui::SvgRenderer> = std::sync::OnceLock::new();
    RENDERER.get_or_init(|| {
        gpui::SvgRenderer::new(Arc::new(gpui::assets::AllAssets))
    })
}

/// Mermaid 围栏 → SVG（纯 Rust 渲染）→ RenderImage；按源码/明暗/DPI 缓存。
fn mermaid_image(
    view: &MarkdownEditorView,
    source: &str,
    dpr: f32,
    dark: bool,
) -> Option<Arc<gpui::RenderImage>> {
    let key = MermaidCacheKey {
        source: source.to_string(),
        dark,
        dpr_bits: dpr.to_bits(),
    };
    let mut cache = view.mermaid_cache.borrow_mut();
    if cache.len() >= MATH_CACHE_MAX && !cache.contains_key(&key) {
        cache.clear();
    }
    cache
        .entry(key)
        .or_insert_with(|| {
            let theme = if dark {
                mermaid_svg::Theme::dark()
            } else {
                mermaid_svg::Theme::default()
            };
            mermaid_svg::render_with(source, &theme)
                .ok()
                .and_then(|svg| svg_renderer().render_single_frame(svg.as_bytes(), dpr).ok())
        })
        .clone()
}

#[allow(clippy::too_many_arguments)]
fn table_cell(
    view: &MarkdownEditorView,
    table: usize,
    row: usize,
    col: usize,
    text: &str,
    header: bool,
    style: &PreviewStyle,
    cx: &Context<ToolView>,
) -> AnyElement {
    let editing = view.table_editing == Some((table, row, col));
    let accent = style.accent;
    let cell = div()
        .id(SharedString::from(format!("md-table-{table}-{row}-{col}")))
        .test_support()
        .flex_1()
        .min_w(px(72.))
        .px(px(8.))
        .py(px(4.))
        .text_size(gpui::rems(12.0 / 15.0))
        .font_weight(if header {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(style.foreground);
    if editing {
        return cell
            .child(
                div()
                    .id("md-table-editor")
                    .test_support()
                    .w_full()
                    .child(
                        Input::new(&view.table_input)
                            .small()
                            .appearance(false)
                            .cleanable(false),
                    ),
            )
            .into_any_element();
    }
    cell.cursor_pointer()
        .hover(move |this| this.bg(accent))
        .on_click(cx.listener(
            move |this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.markdown_mut() {
                    view.begin_table_edit(table, row, col, window, cx);
                }
            },
        ))
        .child(text.to_string())
        .into_any_element()
}

/// 行内文本：用 `StyledText` 的 run 高亮表达加粗/斜体/删除线/行内代码/链接。
#[allow(clippy::too_many_arguments)] // 文本样式沿调用点传入，拆结构体反而增加样板
fn inline_element(
    view: &MarkdownEditorView,
    dpr: f32,
    runs: &[InlineRun],
    size: f32,
    weight: FontWeight,
    color: gpui::Hsla,
    style: &PreviewStyle,
    cx: &Context<ToolView>,
) -> AnyElement {
    // 含行内公式时用 flex-wrap 行承载“文本 run + 公式图片”；普通段落仍走
    // StyledText 单元素，避免改变原有换行与字距。
    if runs.iter().any(|run| run.math.is_some() || run.image.is_some()) {
        let mut row = div().flex().flex_wrap().items_center();
        for run in runs {
            if let Some(source) = run.image.as_deref() {
                row = row.child(image_element(
                    view,
                    source,
                    &run.text,
                    size,
                    style,
                    run.image_size,
                    cx,
                ));
            } else if let Some(latex) = run.math.as_deref() {
                if let Some(math) = math_image(view, latex, size, dpr, style) {
                    row = row.child(
                        img(math.image)
                            .flex_shrink_0()
                            .w(px(math.width))
                            .h(px(math.height)),
                    );
                } else {
                    row = row.child(
                        div()
                            .font_family(style.mono.clone())
                            .text_size(px(size * 0.95))
                            .text_color(style.muted)
                            .child(format!("${latex}$")),
                    );
                }
            } else {
                row = row.child(
                    div()
                        .text_size(px(size))
                        .font_weight(weight)
                        .text_color(color)
                        .line_height(px(size * 1.5))
                        .child(single_run_text(run, color, style)),
                );
            }
        }
        return row.into_any_element();
    }

    let text: String = runs.iter().map(|run| run.text.as_str()).collect();
    let mut highlights = Vec::new();
    let mut mono_overrides = Vec::new();
    let mut offset = 0;
    for run in runs {
        let start = offset;
        offset += run.text.len();
        if start == offset {
            continue;
        }
        if run.bold
            || run.italic
            || run.strike
            || run.code
            || run.link.is_some()
        {
            let highlight = HighlightStyle {
                color: run.link.as_ref().map(|_| style.primary),
                font_weight: run.bold.then_some(FontWeight::BOLD),
                font_style: run.italic.then_some(FontStyle::Italic),
                background_color: run.code.then_some(style.accent),
                strikethrough: run.strike.then_some(StrikethroughStyle {
                    thickness: px(1.),
                    color: Some(style.muted),
                }),
                ..HighlightStyle::default()
            };
            highlights.push((start..offset, highlight));
        }
        if run.code {
            mono_overrides.push((start..offset, style.mono.clone()));
        }
    }
    let mut styled = StyledText::new(text);
    if !highlights.is_empty() {
        styled = styled.with_highlights(highlights);
    }
    if !mono_overrides.is_empty() {
        styled = styled.with_font_family_overrides(mono_overrides);
    }
    div()
        .text_size(px(size))
        .font_weight(weight)
        .text_color(color)
        .line_height(px(size * 1.5))
        .child(styled)
        .into_any_element()
}

/// 行内包裹的纯函数：返回插入文本与需要选中的占位区（相对插入起点）。
fn wrap_text(selected: &str, left: &str, right: &str, placeholder: &str) -> (String, Option<(usize, usize)>) {
    if selected.is_empty() {
        let inserted = format!("{left}{placeholder}{right}");
        let start = left.len();
        let end = start + placeholder.len();
        (inserted, Some((start, end)))
    } else {
        (format!("{left}{selected}{right}"), None)
    }
}

/// 逐行加前缀的纯函数：返回被替换的范围与新文本。
fn prefix_lines_text(
    text: &str,
    range: &std::ops::Range<usize>,
    prefix: &str,
) -> (std::ops::Range<usize>, String) {
    let start = text
        .get(..range.start)
        .and_then(|before| before.rfind('\n'))
        .map_or(0, |index| index + 1);
    let end_offset = range.end.min(text.len());
    let end = text
        .get(end_offset..)
        .and_then(|after| after.find('\n'))
        .map_or(end_offset, |index| end_offset + index);
    let Some(slice) = text.get(start..end) else {
        return (range.clone(), text.to_string());
    };
    let mut replaced = String::new();
    for (index, line) in slice.split('\n').enumerate() {
        if index > 0 {
            replaced.push('\n');
        }
        if !line.is_empty() {
            replaced.push_str(prefix);
        }
        replaced.push_str(line);
    }
    (start..end, replaced)
}

fn load_file(path: &Path) -> Result<LoadedDoc, LoadError> {
    load_file_with_mode(path, false)
}

fn load_file_with_mode(path: &Path, force_binary: bool) -> Result<LoadedDoc, LoadError> {
    let metadata = std::fs::metadata(path).map_err(|error| LoadError::Io(error.to_string()))?;
    if metadata.len() > MAX_BYTES {
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        return Err(LoadError::TooLarge(name));
    }
    let bytes = std::fs::read(path).map_err(|error| LoadError::Io(error.to_string()))?;
    let encoding = detect_encoding(&bytes);
    let is_utf16 = matches!(encoding, "utf-16le" | "utf-16be");
    if !force_binary && !is_utf16 && bytes.contains(&0) {
        return Err(LoadError::Binary);
    }
    Ok(LoadedDoc {
        path: path.to_path_buf(),
        text: decode_text(&bytes, encoding),
        mtime_ms: file_mtime_ms(path),
        encoding: encoding.to_string(),
    })
}

/// 编码标识 → 状态栏显示名（与 Tauri `TEXT_ENCODINGS` 对齐；未知标识回退 UTF-8）。
fn encoding_label(id: &str) -> &str {
    ENCODING_IDS
        .iter()
        .find_map(|(known, label)| (*known == id).then_some(*label))
        .unwrap_or("UTF-8")
}

fn load_error_text(lang: Lang, error: &LoadError) -> String {
    match error {
        LoadError::TooLarge(name) => i18n::t_with(
            lang,
            "tools.markdown_editor.err_file_too_large",
            &[("name", name)],
        ),
        LoadError::Binary => i18n::t(lang, "tools.markdown_editor.err_file_binary").to_string(),
        LoadError::Io(message) => format!(
            "{}: {message}",
            i18n::t(lang, "tools.markdown_editor.err_open_file")
        ),
    }
}

fn file_mtime_ms(path: &Path) -> Option<u64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    modified
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| u64::try_from(duration.as_millis()).unwrap_or(u64::MAX))
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// 当前 Unix 毫秒时间戳。
fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map_or(0, |duration| u64::try_from(duration.as_millis()).unwrap_or(u64::MAX))
}

/// 生成跨会话唯一的文档 id（Tauri 侧是 UUID，这里避免引入额外依赖）。
fn new_tab_id(seq: u64) -> String {
    format!("md-{}-{seq}", now_millis())
}

/// 路径比较：分隔符与大小写不敏感（Windows 同一文件可能两种写法）。
fn same_path(a: &Path, b: &Path) -> bool {
    a.to_string_lossy().replace('/', "\\").to_lowercase()
        == b.to_string_lossy().replace('/', "\\").to_lowercase()
}

/// 从内容派生 Tab 标题：优先首个 Markdown 标题，否则首个非空行；
/// 首行超过 3 个字符才采用，超过 32 字符截断加省略号。
fn derive_md_title(content: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
        let candidate = if (1..=6).contains(&hashes) {
            let rest = &trimmed[hashes..];
            if rest.starts_with(' ') || rest.starts_with('\t') {
                rest.trim()
            } else {
                trimmed
            }
        } else {
            trimmed
        };
        if candidate.is_empty() {
            continue;
        }
        let length = candidate.chars().count();
        if length <= TITLE_MIN_CHARS {
            return None;
        }
        if length > TITLE_MAX {
            let mut title: String = candidate.chars().take(TITLE_MAX).collect();
            title.push('…');
            return Some(title);
        }
        return Some(candidate.to_string());
    }
    None
}

/// 字数统计口径与 Tauri `computeStats` 一致（CJK 逐字、拉丁按词、250 词/分钟）。
fn compute_stats(source: &str) -> MdStats {
    let chars = source.chars().count();
    let lines = if source.is_empty() {
        1
    } else {
        source.split('\n').count()
    };
    if source.trim().is_empty() {
        return MdStats {
            words: 0,
            chars: 0,
            lines,
            minutes: 0,
        };
    }
    let cjk = source
        .chars()
        .filter(|ch| {
            matches!(
                *ch as u32,
                0x4E00..=0x9FFF | 0x3040..=0x30FF | 0xAC00..=0xD7AF
            )
        })
        .count();
    let latin = source
        .chars()
        .fold((false, 0usize), |(in_word, count), ch| {
            let starts = ch.is_ascii_alphanumeric();
            let continues = starts || matches!(ch, '\'' | '’' | '_' | '-');
            if !in_word && starts {
                (true, count + 1)
            } else if in_word && !continues {
                (false, count)
            } else {
                (in_word, count)
            }
        })
        .1;
    let words = cjk + latin;
    let minutes = if words == 0 { 0 } else { words.div_ceil(250) };
    MdStats {
        words,
        chars,
        lines,
        minutes,
    }
}

/// 首次使用（无持久化草稿）时注入的示例文档，与 Tauri `getSampleMarkdown` 同文。
const fn sample_markdown(lang: Lang) -> &'static str {
    match lang {
        Lang::ZhCn => SAMPLE_MARKDOWN_ZH,
        Lang::EnUs => SAMPLE_MARKDOWN_EN,
    }
}

const SAMPLE_MARKDOWN_ZH: &str = r"# Qraft Markdown 预览

> 参考 Typora 排版设计的增强型预览:代码高亮、数学公式、图表、大纲导航一应俱全。

[toc]

## 基础排版

支持 **加粗**、*斜体*、~~删除线~~、`行内代码`,以及 [链接](https://example.com)。
上标 x^2^ 与下标 H~2~O 也已就绪。

## 任务列表

- [x] 支持 GFM 任务列表
- [ ] 待办事项可以勾选展示

## 表格

| 特性     | 状态 | 备注           |
| -------- | ---- | -------------- |
| 代码高亮 | ✅   | highlight.js   |
| 数学公式 | ✅   | KaTeX          |
| 图表     | ✅   | Mermaid        |

## 代码块

```typescript
interface User {
  name: string;
  age?: number;
}

const greet = (user: User): string => `Hello, ${user.name}!`;
```

## 数学公式

行内公式 $E = mc^2$,块级公式:

$$
\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}
$$

## 图表

```mermaid
graph LR
  A[Markdown] --> B{渲染引擎}
  B --> C[HTML]
  B --> D[Mermaid SVG]
```

## 脚注

Qraft 是一个本地优先的开发者工具箱[^1]。

[^1]: 数据完全保存在本地,详见项目 README。
";

const SAMPLE_MARKDOWN_EN: &str = r"# Qraft Markdown Preview

> An enhanced preview inspired by Typora's layout: code highlighting, math,
> diagrams and outline navigation out of the box.

[toc]

## Basic formatting

Supports **bold**, *italic*, ~~strikethrough~~, `inline code`,
and [links](https://example.com).
Superscript x^2^ and subscript H~2~O are ready too.

## Task list

- [x] GFM task lists supported
- [ ] Todos can be checked off

## Table

| Feature        | Status | Note         |
| -------------- | ------ | ------------ |
| Code highlight | ✅     | highlight.js |
| Math           | ✅     | KaTeX        |
| Diagrams       | ✅     | Mermaid      |

## Code block

```typescript
interface User {
  name: string;
  age?: number;
}

const greet = (user: User): string => `Hello, ${user.name}!`;
```

## Math

Inline math $E = mc^2$, block math:

$$
\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}
$$

## Diagrams

```mermaid
graph LR
  A[Markdown] --> B{Render engine}
  B --> C[HTML]
  B --> D[Mermaid SVG]
```

## Footnotes

Qraft is a local-first developer toolbox[^1].

[^1]: All data stays on your device; see the project README.
";

/// 从解析后的标题块生成大纲，并与源码中的 ATX 标题行配对得到行号。
fn outline_from_blocks(blocks: &[Block], source: &str) -> Vec<OutlineItem> {
    let source_headings = source_heading_lines(source);
    let mut items = Vec::new();
    let mut cursor = 0usize;
    for (block_index, block) in blocks.iter().enumerate() {
        let Block::Heading { level, runs } = block else {
            continue;
        };
        let text: String = runs.iter().map(|run| run.text.as_str()).collect();
        let matched = source_headings
            .iter()
            .enumerate()
            .skip(cursor)
            .find(|(_, (source_level, source_text, _))| {
                *source_level == *level && *source_text == text
            });
        let (line, next_cursor) = if let Some((index, (_, _, line))) = matched {
            (*line, index + 1)
        } else {
            let line = source_headings.get(cursor).map_or(0, |heading| heading.2);
            (line, (cursor + 1).min(source_headings.len()))
        };
        cursor = next_cursor;
        items.push(OutlineItem {
            level: *level,
            text,
            line,
            block_index,
        });
    }
    items
}

/// 扫描源码中的 ATX 标题（`# ` 开头），返回 `(level, text, 0-based line)`。
fn source_heading_lines(source: &str) -> Vec<(u8, String, usize)> {
    let mut headings = Vec::new();
    for (line_no, raw) in source.lines().enumerate() {
        let trimmed = raw.trim_start();
        let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
        if !(1..=6).contains(&hashes) {
            continue;
        }
        let rest = &trimmed[hashes..];
        if !rest.starts_with(' ') && !rest.starts_with('\t') {
            continue;
        }
        let text = rest.trim().trim_end_matches('#').trim();
        if text.is_empty() {
            continue;
        }
        headings.push((u8::try_from(hashes).unwrap_or(6), text.to_string(), line_no));
    }
    headings
}

/// 0-based 行号 → 字节偏移。
fn line_start_offset(text: &str, line: usize) -> usize {
    if line == 0 {
        return 0;
    }
    text.char_indices()
        .filter(|(_, ch)| *ch == '\n')
        .nth(line - 1)
        .map_or(text.len(), |(index, _)| index + 1)
}

#[cfg(test)]
impl MarkdownEditorView {
    /// 无头测试：直接设置活动文档内容并同步 Tab 记录。
    pub fn test_set_document(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.source
            .update(cx, |state, cx| state.set_value(text.to_string(), window, cx));
        self.baseline = text.to_string();
        self.dirty = false;
        self.conflict = false;
        self.set_preview_source(text);
        self.active_outline = None;
        self.apply_active_text(text.to_string());
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.saved_content = text.to_string();
            tab.dirty = false;
            tab.conflict = false;
        }
        self.sync_active_tab(cx);
        cx.notify();
    }

    /// 无头测试：模拟用户输入（标脏并重建预览）。
    pub fn test_type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<ToolView>) {
        self.source
            .update(cx, |state, cx| state.set_value(text.to_string(), window, cx));
        self.set_preview_source(text);
        self.apply_active_text(text.to_string());
        self.touch_docs(cx);
        cx.notify();
    }

    /// 无头测试：Tab 列表快照 `(id, title, pinned, dirty)`。
    pub fn test_tabs(&self) -> Vec<(String, String, bool, bool)> {
        self.tabs
            .iter()
            .map(|tab| {
                (
                    tab.id.clone(),
                    tab.title.clone(),
                    tab.pinned,
                    tab.dirty,
                )
            })
            .collect()
    }

    /// 无头测试：Tab 显示顺序的 id 列表。
    pub fn test_display_ids(&self) -> Vec<String> {
        self.display_order()
            .into_iter()
            .filter_map(|index| self.tabs.get(index).map(|tab| tab.id.clone()))
            .collect()
    }

    pub const fn test_active(&self) -> usize {
        self.active
    }

    pub fn test_close_active(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.close_document(window, cx);
    }

    pub fn test_set_outline_open(&mut self, open: bool, cx: &mut Context<ToolView>) {
        self.outline_open = open;
        cx.notify();
    }

    /// 无头测试：应用持久化的界面偏好（大纲宽度夹取与显隐）。
    pub fn test_apply_ui_prefs(
        &mut self,
        raw: serde_json::Value,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.apply_ui_prefs(Some(raw), window, cx);
    }

    /// 无头测试：大纲宽度、显隐与列表展开状态。
    pub const fn test_outline_prefs(&self) -> (f32, bool, bool) {
        (self.outline_width, self.outline_open, self.outline_list_open)
    }

    pub fn test_outline(&self, cx: &gpui::App) -> Vec<(u8, String, usize)> {
        self.outline_items(cx)
            .into_iter()
            .map(|item| (item.level, item.text, item.line))
            .collect()
    }

    pub fn test_active_outline(&self) -> Option<usize> {
        self.active_outline
    }

    pub fn test_cursor_offset(&self, cx: &gpui::App) -> usize {
        self.source.read(cx).selected_range().start
    }

    pub fn test_set_theme(&mut self, index: usize, cx: &mut Context<ToolView>) {
        self.preview_theme = PreviewTheme::ALL
            .get(index)
            .copied()
            .unwrap_or(PreviewTheme::Qraft);
        cx.notify();
    }

    pub fn test_set_rename_input(
        &self,
        value: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if let Some(input) = self.rename_input.clone() {
            input.update(cx, |state, cx| {
                state.set_value(value.to_string(), window, cx);
            });
        }
    }

    /// 无头测试：触发首次使用示例文档注入。
    pub fn test_inject_sample(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.maybe_inject_sample(window, cx);
    }

    pub fn test_set_selection(&self, range: std::ops::Range<usize>, cx: &mut Context<ToolView>) {
        self.source
            .update(cx, |state, cx| state.set_selected_range(range, cx));
        cx.notify();
    }

    pub fn test_stats(&self) -> (usize, usize, usize, usize) {
        (
            self.stats.words,
            self.stats.chars,
            self.stats.lines,
            self.stats.minutes,
        )
    }

    pub fn test_document_text(&self, cx: &gpui::App) -> String {
        self.source.read(cx).value().to_string()
    }

    pub const fn test_dirty(&self) -> bool {
        self.dirty
    }

    pub fn test_save(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.save(window, cx);
    }

    pub const fn test_conflict(&self) -> bool {
        self.conflict
    }

    pub const fn test_lang(&self) -> Lang {
        self.lang
    }

    /// 无头测试：把当前文档绑定到磁盘路径（不实际写盘）。
    pub fn test_bind_path(&mut self, path: &Path, cx: &mut Context<ToolView>) {        let text = self.source.read(cx).value().to_string();
        self.path = Some(path.to_path_buf());
        self.mtime_ms = file_mtime_ms(path);
        self.baseline = text.clone();
        self.dirty = false;
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.path = Some(path.to_path_buf());
            tab.title = file_name(path);
            tab.auto_title = None;
            tab.mtime_ms = self.mtime_ms;
            tab.saved_content = text;
            tab.dirty = false;
            tab.encoding = Some("utf-8".to_string());
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{
        MATH_FONT_SIZE, prefix_lines_text, resolve_image_source, valid_asset_name, wrap_text,
    };

    #[test]
    fn resolves_local_image_and_rejects_remote() {
        let base = Path::new("docs/readme.md");
        assert_eq!(
            resolve_image_source(Some(base), "img/a.png"),
            Some(PathBuf::from("docs/img/a.png"))
        );
        assert_eq!(resolve_image_source(Some(base), "https://x/y.png"), None);
        assert_eq!(resolve_image_source(None, "img/a.png"), None);
        let asset = resolve_image_source(None, "mdasset:img-abc.png").expect("mdasset path");
        assert!(asset.ends_with("markdown_assets/img-abc.png"), "{asset:?}");
        assert_eq!(resolve_image_source(None, "mdasset:../escape.png"), None);
        assert!(valid_asset_name("img-1.png"));
        assert!(!valid_asset_name("img/1.png"));
    }

    #[test]
    fn load_file_preserves_legacy_encodings_and_handles_utf16_bom() {
        let dir = tempfile::tempdir().expect("tempdir");
        let path = dir.path().join("legacy.md");
        let bytes = qraft_runtime::media::text_encoding::encode_text("# 中文标题\n", "gb18030")
            .expect("encode gb18030");
        std::fs::write(&path, bytes).expect("write gb18030");
        let doc = super::load_file(&path).expect("load gb18030");
        assert_eq!(doc.encoding, "gb18030");
        assert_eq!(doc.text, "# 中文标题\n");

        let utf16 = dir.path().join("utf16.md");
        let bytes = qraft_runtime::media::text_encoding::encode_text("hello 世界", "utf-16le")
            .expect("encode utf16");
        std::fs::write(&utf16, bytes).expect("write utf16");
        let doc = super::load_file(&utf16).expect("load utf16");
        assert_eq!(doc.encoding, "utf-16le");
        assert_eq!(doc.text, "hello 世界");

        let binary = dir.path().join("binary.md");
        std::fs::write(&binary, [0_u8, 1, 2, 3]).expect("write binary");
        assert!(matches!(
            super::load_file(&binary),
            Err(super::LoadError::Binary)
        ));
        let forced = super::load_file_with_mode(&binary, true).expect("force load binary");
        assert_eq!(forced.text.chars().count(), 4);
    }

    #[test]
    fn display_math_rasterizes_and_invalid_latex_falls_back() {
        let rendered = ratex_gpui::render::render_latex(
            r"\frac{1}{2}",
            MATH_FONT_SIZE,
            1.0,
            gpui::black(),
        )
        .expect("valid LaTeX should rasterize");
        assert!(rendered.width > 0.0, "width={}", rendered.width);
        assert!(rendered.height > 0.0, "height={}", rendered.height);
        assert!(
            ratex_gpui::render::render_latex(r"\frac{1}{", MATH_FONT_SIZE, 1.0, gpui::black())
                .is_none(),
            "invalid LaTeX must fall back to source"
        );
    }

    #[test]
    fn mermaid_flowchart_renders_to_raster_image() {
        let svg = mermaid_svg::render("graph TD\n    A[Start] --> B[End]\n")
            .expect("valid Mermaid should produce SVG");
        assert!(svg.starts_with("<svg"));
        let image = super::svg_renderer()
            .render_single_frame(svg.as_bytes(), 1.0)
            .expect("SVG should rasterize");
        assert!(image.size(0).width.0 > 0, "{:?}", image.size(0));
        assert!(image.size(0).height.0 > 0, "{:?}", image.size(0));
    }

    #[test]
    fn wrap_without_selection_selects_placeholder() {
        let (text, selection) = wrap_text("", "**", "**", "加粗文字");
        assert_eq!(text, "**加粗文字**");
        assert_eq!(selection, Some((2, 2 + "加粗文字".len())));
    }

    #[test]
    fn wrap_with_selection_keeps_text() {
        let (text, selection) = wrap_text("已有", "*", "*", "斜体");
        assert_eq!(text, "*已有*");
        assert_eq!(selection, None);
    }

    #[test]
    fn prefix_lines_covers_whole_lines() {
        let text = "一\n二\n三";
        let (range, replaced) = prefix_lines_text(text, &(4..7), "- ");
        assert_eq!(range, 4..7);
        assert_eq!(replaced, "- 二");
    }

    #[test]
    fn prefix_lines_at_document_start() {
        let text = "标题\n正文";
        let (range, replaced) = prefix_lines_text(text, &(0..0), "# ");
        assert_eq!(range, 0..6);
        assert_eq!(replaced, "# 标题");
    }

    #[test]
    fn prefix_lines_skips_empty_lines() {
        let text = "a\n\nb";
        let (_, replaced) = prefix_lines_text(text, &(0..4), "> ");
        assert_eq!(replaced, "> a\n\n> b");
    }

    #[test]
    fn outline_maps_headings_to_source_lines_and_block_indices() {
        let source = "# Title\n\npara\n\n## Part A\n\ntext\n### Deep\n";
        let blocks = crate::logic::markdown::parse_markdown(source);
        let items = super::outline_from_blocks(&blocks, source);
        let summary: Vec<(u8, &str, usize, usize)> = items
            .iter()
            .map(|item| (item.level, item.text.as_str(), item.line, item.block_index))
            .collect();
        assert_eq!(
            summary,
            vec![
                (1, "Title", 0, 0),
                (2, "Part A", 4, 2),
                (3, "Deep", 7, 4),
            ]
        );
        assert_eq!(super::line_start_offset(source, 4), 15);
    }

    #[test]
    fn derive_title_prefers_heading_and_truncates() {
        assert_eq!(
            super::derive_md_title("# 项目标题\nbody").as_deref(),
            Some("项目标题")
        );
        assert_eq!(super::derive_md_title("abc"), None);
        let long = "x".repeat(40);
        let title = super::derive_md_title(&long).expect("long title");
        assert_eq!(title.chars().count(), 33);
        assert!(title.ends_with('…'));
    }

    #[test]
    fn persisted_docs_match_tauri_camel_case_contract() {
        let raw = serde_json::json!({
            "docs": [{
                "id": "doc-1",
                "title": "Doc",
                "autoTitle": "md-1",
                "pinned": true,
                "content": "# Hello",
                "path": "docs/readme.md",
                "encoding": "utf-8",
                "mtimeMs": 1234,
                "savedContent": "# Hello"
            }],
            "activeDocId": "doc-1"
        });
        let workspace: super::PersistedDocs =
            serde_json::from_value(raw).expect("tauri docs payload");
        assert_eq!(workspace.active_doc_id.as_deref(), Some("doc-1"));
        let doc = &workspace.docs[0];
        assert_eq!(doc.auto_title.as_deref(), Some("md-1"));
        assert_eq!(doc.mtime_ms, Some(1234));
        assert_eq!(doc.saved_content.as_deref(), Some("# Hello"));
        let value = serde_json::to_value(&workspace).expect("serialize");
        assert!(value.get("activeDocId").is_some());
        assert!(value["docs"][0].get("mtimeMs").is_some());
    }

    #[test]
    fn compute_stats_matches_tauri_word_count_rules() {
        let stats = super::compute_stats("中文 test\nsecond line");
        assert_eq!(stats.words, 5, "中文逐字 2 + test/second/line 三个拉丁词");
        assert_eq!(stats.chars, "中文 test\nsecond line".chars().count());
        assert_eq!(stats.lines, 2);
        assert_eq!(stats.minutes, 1);
        let empty = super::compute_stats("   \n  ");
        assert_eq!(empty.words, 0);
        assert_eq!(empty.chars, 0);
        assert_eq!(empty.lines, 2);
        let empty_lines = super::compute_stats("");
        assert_eq!(empty_lines.lines, 1);
        let long = super::compute_stats(&"词".repeat(600));
        assert_eq!(long.minutes, 3);
    }

    #[test]
    fn sample_markdown_is_localized_and_non_empty() {
        let zh = super::sample_markdown(crate::i18n::Lang::ZhCn);
        let en = super::sample_markdown(crate::i18n::Lang::EnUs);
        assert!(zh.starts_with("# Qraft Markdown 预览"));
        assert!(en.starts_with("# Qraft Markdown Preview"));
        assert!(zh.contains("```mermaid"));
        assert!(en.contains("```mermaid"));
    }

    #[test]
    fn ui_prefs_match_tauri_camel_case_and_clamp() {
        let prefs: super::PersistedUi = serde_json::from_value(serde_json::json!({
            "outlineWidth": 512.0,
            "outlineOpen": false,
            "outlineListOpen": true
        }))
        .expect("tauri ui prefs payload");
        assert_eq!(prefs.width, 512.0);
        assert!(!prefs.open);
        assert!(prefs.list_open);

        assert_eq!(super::clamp_outline_width(512.0), super::OUTLINE_WIDTH_MAX);
        assert_eq!(super::clamp_outline_width(10.0), super::OUTLINE_WIDTH_MIN);
        assert_eq!(
            super::clamp_outline_width(f32::NAN),
            super::OUTLINE_WIDTH_DEFAULT
        );

        let partial: super::PersistedUi =
            serde_json::from_value(serde_json::json!({})).expect("defaults");
        assert_eq!(partial.width, super::OUTLINE_WIDTH_DEFAULT);
        assert!(partial.open);
        assert!(partial.list_open);
        let value = serde_json::to_value(partial).expect("serialize");
        assert!(value.get("outlineWidth").is_some());
        assert!(value.get("outlineListOpen").is_some());
    }
}
