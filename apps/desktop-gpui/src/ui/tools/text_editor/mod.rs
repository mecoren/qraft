//! 文本编辑器工作区（Tauri `code-editor-workspace` 的 GPUI 实现）。
//!
//! 布局对齐 Tauri：左侧「打开的编辑器 + 文件夹」卡片、右侧「Tab 栏 + 面包屑 +
//! 编辑器 + 状态栏」卡片，中间可拖拽分隔条。每个 Tab 独立持有一个
//! `EditorState`，切换 Tab 不重建编辑器（撤销栈 / 滚动 / 选区按 Tab 保留）。
//!
//! 文件读写全部在本地；编码探测/转换与大文件行窗口读取复用
//! `qraft-runtime::media`。超过 [`MAX_EDIT_BYTES`] 的文件进入只读大文件视图
//! （`large_file.rs`），内容不进内存。

#![allow(
    clippy::too_many_lines,
    clippy::option_if_let_else,
    clippy::redundant_closure_for_method_calls,
    clippy::needless_pass_by_ref_mut
)] // 编辑器工作区是单一视图树，拆函数只为可读性


mod compare;
mod completion;
mod large_file;
mod markdown_preview;
mod model;


mod pickers;
mod render;
mod tree;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gpui::component::input::{InputState, TabSize};
use gpui::component::menu::{PopupMenu, PopupMenuItem};
use gpui::component::resizable::ResizableState;
use gpui::component::ActiveTheme;
use gpui::{
    AnyElement, AppContext as _, Context, HighlightStyle, InteractiveElement, IntoElement,
    ParentElement, ScrollHandle, SharedString, Styled, Subscription, Task, TestSupportExt as _,
    Window, div, px, rgb,
};

use crate::i18n::{self, Lang};
use crate::logic::naming;
use qraft_editor_gpui::{
    CodeEditor, CodeEditorEvent as InputEvent, CodeEditorState as EditorState, EditorCommand,
    RangeDecoration, RangeDecorationCollection, RangeDecorationStyle, SharedEditStack,
    TextDecoration, TextDecorationCollection, apply_fold_candidates, same_text,
};
use crate::ui::tools::ToolView;
use crate::ui::tools::diff::{DiffOptions, DiffResult, compute_diff};
use qraft_runtime::media::text_encoding::{
    decode_text, detect_encoding, encode_text,
};
use qraft_runtime::store::file_history::FileHistoryStore;

use large_file::LargeFileState;
use model::{
    Eol, IndentStyle, LocationEntry, LocationHistory, MAX_EDIT_BYTES, WORKSPACE_MAX_CHARS,
    WorkspaceFile, WorkspaceFold, WorkspaceTab, WorkspaceViewState, convert_eol,
    convert_indent_to_spaces, convert_indent_to_tabs, detect_indent, highlight_language,
    infer_language_from_path, trim_trailing_whitespace,
};
use tree::FolderTree;

/// 对比视图单侧内容上限：超过后不计算 diff，避免 UI 冻结。
const MAX_COMPARE_BYTES: usize = 2 * 1024 * 1024;

/// 参数提示只在中小文档启用：每次输入都要做一遍全文代码区扫描，超大文档直接关闭以免拖慢键入。
const SIGNATURE_HELP_MAX_BYTES: usize = 256 * 1024;

/// 编码快捷选择器的三种入口：仅切换 / 通过编码重新打开 / 通过编码保存。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EncodingMode {
    Change,
    Reopen,
    Save,
}

/// 文本编辑器中 Markdown 标签的三态视图（按标签记忆）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum MarkdownViewMode {
    /// 仅源码编辑。
    #[default]
    Edit,
    /// 左源码右预览。
    Split,
    /// 仅预览。
    Preview,
}

/// 当前打开的浮层（一次只显示一个）。
pub(super) enum Picker {
    Language,
    Encoding { mode: EncodingMode },
    Eol,
    Indent,
    Goto,
    /// 大文件「转到行」输入框。
    LargeGoto,
    /// 二进制文件确认「仍要打开」。
    ForceOpen { path: PathBuf, name: String },
    RenameTab { tab_id: u64 },
    /// F2 重命名符号：`occurrences` 为待替换的全部字节区间（`value()` 口径），按单次撤销应用。
    RenameSymbol {
        original: String,
        occurrences: Vec<Range<usize>>,
    },
    CreateEntry { parent: PathBuf, is_dir: bool },
    RenameEntry { path: PathBuf, name: String, is_dir: bool },
    DeleteEntry { path: PathBuf, name: String, is_dir: bool },
    /// 已选编码待确认「重新打开」：覆盖未保存内容前先确认。
    ConfirmReopen { encoding: String },
    History,
    Conflict { tab_id: u64 },
}

/// 状态栏浮层的键盘可选动作，顺序与 `pickers.rs` 的渲染顺序一致。
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum PickerChoice {
    Language(Option<&'static str>),
    Encoding(String),
    Eol(Eol),
    Indent(Option<IndentStyle>),
    IndentDetect,
    IndentConvert(bool),
    IndentTrim,
}

/// 批量关闭的确认类型。
#[derive(Debug, Clone, Copy)]
pub(super) enum BatchClose {
    Others,
    Right,
    All,
}

/// 关闭确认：单个 Tab / 批量关闭。
#[derive(Debug, Clone, Copy)]
pub(super) enum PendingClose {
    Single { tab_id: u64, pinned: bool },
    Batch { mode: BatchClose, anchor: u64 },
}

/// 一次文件对比（仅会话内有效）：左侧 / 右侧 Tab id。
struct ComparePair {
    id: u64,
    left: u64,
    right: u64,
}

/// 关闭后放入「重开已关闭」栈的快照（最多 10 条）。
struct ClosedTab {
    original_path: Option<PathBuf>,
    title: String,
    auto_title: Option<String>,
    language: String,
    language_auto: bool,
    content: String,
    dirty: bool,
    encoding: String,
}

/// 超过该字节数后，诊断/括号着色改为后台去抖计算，避免大文档按键阻塞 UI 线程。
const ASYNC_ANALYSIS_BYTES: usize = 64 * 1024;
const ANALYSIS_DEBOUNCE_MS: u64 = 120;

/// 编辑器诊断缓存；`dirty` 在每次文本/语言变化时置位，首次访问时重算。
struct AnalysisCache {
    dirty: bool,
    diagnostics: Vec<crate::logic::lang_service::Diagnostic>,
}

impl Default for AnalysisCache {
    fn default() -> Self {
        Self {
            dirty: true,
            diagnostics: Vec::new(),
        }
    }
}

/// 编辑器事件订阅：内容/光标事件 + 滚动等状态变化观察者。
///
/// 观察者只在对应 Tab 是当前活动 Tab 时通知外层重绘，供吸顶滚动与
/// Minimap 跟随编辑器滚动更新，而不会让后台 Tab 的更新触发整页重绘。
enum EditorSub {
    Editor {
        _input: Subscription,
        _notify: Subscription,
    },
    Plain { _subscription: Subscription },
}

/// 单个编辑器 Tab。
#[allow(clippy::struct_excessive_bools)] // 编辑态/磁盘态/固定/换行是独立状态位
pub(super) struct EditorTab {
    pub(super) id: u64,
    pub(super) path: Option<PathBuf>,
    pub(super) title: String,
    /// 未命名 Tab 的原始自动名（untitled-N），清空内容时回退。
    pub(super) auto_title: Option<String>,
    pub(super) language: String,
    pub(super) language_auto: bool,
    /// 最近一次保存/打开时的内容（dirty 判定基线）。
    pub(super) saved_text: String,
    pub(super) dirty: bool,
    pub(super) mtime_ms: Option<u64>,
    pub(super) disk_changed: bool,
    pub(super) disk_deleted: bool,
    pub(super) pinned: bool,
    pub(super) word_wrap: bool,
    pub(super) indent_override: Option<IndentStyle>,
    pub(super) encoding: String,
    large_file: Option<LargeFileState>,
    pub(super) editor: Option<gpui::Entity<EditorState>>,
    /// 括号配对高亮独立集合，避免装饰互相覆盖。
    pub(super) bracket_decorations: Option<RangeDecorationCollection>,
    /// 括号配对着色（按嵌套深度着色所有成对括号）。
    pub(super) bracket_color_decorations: Option<TextDecorationCollection>,
    /// 缩略图 / 吸顶作用域 / 括号配对的分析缓存。
    analysis: RefCell<AnalysisCache>,
    /// Markdown 标签视图模式（按标签记忆；非 Markdown 标签恒为编辑）。
    pub(super) md_view_mode: MarkdownViewMode,
    /// Markdown 预览块缓存（编辑器版本 → 解析块）。
    md_blocks_cache: RefCell<Option<(u32, Rc<Vec<crate::logic::markdown::Block>>)>>,
    /// 最近一次已记入共享撤销栈的内容与选区；用于计算下一次编辑的 `before` 快照。
    last_undo_content: SharedString,
    last_undo_selection: Option<qraft_editor::Selection>,
    _sub: Option<EditorSub>,
}

impl EditorTab {
    const fn is_large(&self) -> bool {
        self.large_file.is_some()
    }

    fn content(&self, cx: &gpui::App) -> String {
        self.content_shared(cx).to_string()
    }

    /// 当前内容（`SharedString` 零拷贝克隆）；只读访问用，避免整篇复制。
    fn content_shared(&self, cx: &gpui::App) -> SharedString {
        self.editor
            .as_ref()
            .map_or_else(SharedString::default, |editor| editor.read(cx).value())
    }

    /// 当前 Markdown 预览块（按编辑器版本缓存，避免每帧重新解析）。
    pub(super) fn markdown_blocks(
        &self,
        cx: &gpui::App,
    ) -> Rc<Vec<crate::logic::markdown::Block>> {
        let Some(editor) = self.editor.as_ref() else {
            return Rc::new(Vec::new());
        };
        let version = editor.read(cx).version();
        if let Some((cached_version, blocks)) = &*self.md_blocks_cache.borrow()
            && *cached_version == version
        {
            return blocks.clone();
        }
        let content = editor.read(cx).value();
        let blocks = Rc::new(crate::logic::markdown::parse_markdown(&content));
        *self.md_blocks_cache.borrow_mut() = Some((version, blocks.clone()));
        blocks
    }

    /// 取缓存的诊断结果；小文档仅在内容/语言变化后的首次访问重算，
    /// 超过异步阈值时保持旧值，等待 120ms 去抖后台任务回写，避免渲染线程同步扫描大文档。
    pub(super) fn cached_diagnostics(
        &self,
        editor: &gpui::Entity<EditorState>,
        cx: &gpui::App,
    ) -> Vec<crate::logic::lang_service::Diagnostic> {
        let mut cache = self.analysis.borrow_mut();
        if cache.dirty {
            let state = editor.read(cx);
            if state.document_byte_len() > ASYNC_ANALYSIS_BYTES {
                return cache.diagnostics.clone();
            }
            let value = state.value();
            cache.diagnostics = if value.len() <= model::EDITOR_ANALYSIS_MAX_BYTES {
                crate::logic::lang_service::diagnostics(&value, Some(&self.language))
            } else {
                Vec::new()
            };
            cache.dirty = false;
        }
        cache.diagnostics.clone()
    }
}

/// 文本编辑器视图。
#[allow(clippy::struct_excessive_bools)] // 查找选项与面板可见性彼此独立
pub struct TextEditorView {
    pub(super) tabs: Vec<EditorTab>,
    pub(super) active: usize,
    next_id: u64,
    pub(super) editor_font_size: f32,
    pub(super) global_indent: IndentStyle,
    pub(super) global_word_wrap: bool,
    pub(super) global_indent_guides: bool,
    pub(super) global_bracket_pair_colorization: bool,
    pub(super) global_sticky_scroll: bool,
    pub(super) global_minimap: bool,
    pub(super) global_hover: bool,
    /// Markdown 预览独立滚动位置。
    pub(super) md_preview_scroll: ScrollHandle,
    /// Tab 栏水平滚动状态与最近一次滚动的活动 Tab id（避免每帧重置用户滚动）。
    pub(super) tabs_scroll: ScrollHandle,
    pub(super) tab_scroll_target: Cell<Option<u64>>,
    /// 查找/替换浮层是否打开（由活动编辑器的内置 find 状态驱动）。
    pub(super) find_visible: bool,
    /// 当前查找状态所属的 Tab id，切换 Tab 时把查询与选项迁移到新 Tab。
    pub(super) find_owner: Option<u64>,
    pub(super) sidebar_visible: bool,
    pub(super) sidebar_width: f32,
    pub(super) resizable: gpui::Entity<ResizableState>,
    pub(super) folder_tree: FolderTree,
    pub(super) picker: Option<Picker>,
    pub(super) picker_input: Option<gpui::Entity<InputState>>,
    pub(super) picker_index: usize,
    pub(super) picker_scroll: ScrollHandle,
    pub(super) picker_focus: gpui::FocusHandle,
    picker_sub: Option<Subscription>,
    /// 编辑器工作区 chrome（标签项/左栏行/状态栏按钮）的稳定键盘焦点句柄。
    chrome_focus: RefCell<HashMap<String, gpui::FocusHandle>>,
    pub(super) pending_close: Option<PendingClose>,
    /// 已建立的文件对比（会话内）。
    compares: Vec<ComparePair>,
    /// 当前展示的对比 id；None 时显示普通编辑器。
    active_compare: Option<u64>,
    /// 左栏多选（Ctrl+点击，最多 2 个）。
    compare_selected: Vec<u64>,
    compare_options: DiffOptions,
    /// 当前对比的缓存结果（激活/内容变化/选项切换时重算）。
    compare_diff: Option<DiffResult>,
    next_compare_id: u64,
    closed_tabs: Vec<ClosedTab>,
    pub(super) history_items: Vec<(String, u64, u64)>,
    pub(super) history_tab_id: Option<u64>,
    /// 历史抽屉的「清空」二次确认态（首次点击变红字确认）。
    pub(super) history_clear_confirm: bool,
    pub(super) status: Option<String>,
    pub(super) error: Option<String>,
    workspace_dirty: bool,
    locations: LocationHistory,
    /// 大文档诊断/括号着色后台去抖任务；新输入或关闭视图时替换/取消。
    analysis_task: Option<Task<()>>,
    /// 跨标签统一撤销栈（所有 Tab 编辑器共享）。
    edit_stack: SharedEditStack,
    last_sample_ms: u64,
    external_task: Option<Task<()>>,
}

/// 编辑器默认配置（`config.json` 的 `editor.display`）。
#[allow(clippy::struct_excessive_bools)]
struct EditorDefaults {
    font_size: f32,
    indent: IndentStyle,
    word_wrap: bool,
    indent_guides: bool,
    bracket_pair_colorization: bool,
    sticky_scroll: bool,
    minimap: bool,
    hover: bool,
}

fn load_editor_defaults() -> EditorDefaults {
    let path = qraft_runtime::paths::config_path();
    let config = std::fs::read_to_string(path)
        .ok()
        .and_then(|raw| serde_json::from_str::<qraft_runtime::store::config::UserConfig>(&raw).ok());
    let Some(config) = config else {
        return EditorDefaults {
            font_size: 13.,
            indent: IndentStyle::default(),
            word_wrap: true,
            indent_guides: true,
            bracket_pair_colorization: true,
            sticky_scroll: true,
            minimap: true,
            hover: false,
        };
    };
    let display = config.editor.display;
    let font_size = if display.font_size == 0 {
        13.
    } else {
        f32::from(u16::try_from(display.font_size).unwrap_or(13))
    };
    let tab_size = if display.tab_size == 0 { 2 } else { display.tab_size as usize };
    EditorDefaults {
        font_size,
        indent: IndentStyle {
            insert_spaces: display.insert_spaces,
            tab_size: tab_size.clamp(1, 8),
        },
        // `editor.display.wordWrap` 缺省值为 true；若整个 editor 段缺失
        // （font_size == 0）也按 Tauri 默认开启处理。
        word_wrap: display.word_wrap || display.font_size == 0,
        indent_guides: display.indentation_guides || display.font_size == 0,
        bracket_pair_colorization: display.bracket_pair_colorization || display.font_size == 0,
        sticky_scroll: display.sticky_scroll || display.font_size == 0,
        minimap: display.minimap || display.font_size == 0,
        // 词级悬浮提示默认关闭：`editor.display.hover` 缺省即为 false。
        hover: display.hover,
    }
}

impl TextEditorView {
    /// 构造编辑器：恢复工作区与后台轮询。
    pub fn new(_lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let defaults = load_editor_defaults();
        let resizable = cx.new(|_| ResizableState::default());
        let mut view = Self {
            tabs: Vec::new(),
            active: 0,
            next_id: 1,
            editor_font_size: defaults.font_size,
            global_indent: defaults.indent,
            global_word_wrap: defaults.word_wrap,
            global_indent_guides: defaults.indent_guides,
            global_bracket_pair_colorization: defaults.bracket_pair_colorization,
            global_sticky_scroll: defaults.sticky_scroll,
            global_minimap: defaults.minimap,
            global_hover: defaults.hover,
            md_preview_scroll: ScrollHandle::new(),
            tabs_scroll: ScrollHandle::new(),
            tab_scroll_target: Cell::new(None),
            find_visible: false,
            find_owner: None,
            sidebar_visible: true,
            sidebar_width: 288.,
            resizable,
            folder_tree: FolderTree::default(),
            picker: None,
            picker_input: None,
            picker_index: 0,
            picker_scroll: ScrollHandle::new(),
            picker_focus: cx.focus_handle(),
            picker_sub: None,
            chrome_focus: RefCell::new(HashMap::new()),
            pending_close: None,
            compares: Vec::new(),
            active_compare: None,
            compare_selected: Vec::new(),
            compare_options: DiffOptions::default(),
            compare_diff: None,
            next_compare_id: 1,
            closed_tabs: Vec::new(),
            history_items: Vec::new(),
            history_clear_confirm: false,
            history_tab_id: None,
            status: None,
            error: None,
            workspace_dirty: false,
            locations: LocationHistory::default(),
            analysis_task: None,
            edit_stack: SharedEditStack::default(),
            last_sample_ms: 0,
            external_task: None,
        };
        view.restore_workspace(window, cx);
        view.start_external_tick(window, cx);
        // 冒烟/截图用钩子：预置查找栏或浮层，避免自动化驱动输入。
        if std::env::var("QRAFT_GPUI_EDITOR_FIND").as_deref() == Ok("1") {
            view.toggle_find(window, cx);
        }
        if std::env::var("QRAFT_GPUI_EDITOR_COMPARE").as_deref() == Ok("1")
            && view.tabs.len() >= 2
        {
            view.compare_selected = vec![view.tabs[0].id, view.tabs[1].id];
            view.create_compare_from_selection(cx);
        }
        match std::env::var("QRAFT_GPUI_EDITOR_PICKER").as_deref() {
            Ok("indent") => view.open_indent_picker(window, cx),
            Ok("eol") => view.open_eol_picker(window, cx),
            Ok("encoding") => view.open_encoding_picker(EncodingMode::Change, window, cx),
            Ok("language") => view.open_language_picker(window, cx),
            Ok("goto") => view.open_goto_picker(window, cx),
            Ok("history") => view.open_history(cx),
            _ => {}
        }
        if let Ok(folder) = std::env::var("QRAFT_GPUI_EDITOR_FOLDER") {
            let path = PathBuf::from(folder);
            if path.is_dir() {
                view.folder_tree.add_root(&path);
                view.sidebar_visible = true;
            }
        }
        view
    }

    const fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub(super) fn active_tab(&self) -> Option<&EditorTab> {
        self.tabs.get(self.active)
    }

    /// 启动编辑器后台节拍（位置采样、大文件进度、外部修改轮询、工作区落盘）。
    ///
    /// 只在编辑器为当前工具时运行；切走后由 `set_active(false)` 取消，
    /// 避免非可驱逐的编辑器实体在后台每 700ms 唤醒前台一次。
    fn start_external_tick(&mut self, window: &Window, cx: &Context<ToolView>) {
        if self.external_task.is_some() {
            return;
        }
        self.external_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let mut tick = 0u32;
            loop {
                async_cx
                    .background_executor()
                    .timer(std::time::Duration::from_millis(700))
                    .await;
                let alive = this
                    .update_in(async_cx, |this, _window, cx| {
                        if let Some(view) = this.text_editor_mut() {
                            view.sample_location(cx);
                            view.poll_large_progress(cx);
                            tick = tick.wrapping_add(1);
                            if tick.is_multiple_of(3) {
                                view.check_external(cx);
                                view.sync_sidebar_width(cx);
                                if view.workspace_dirty {
                                    view.persist_workspace(cx);
                                }
                            }
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        }));
    }

    /// 当前工具切走 / 切回：切走前冲刷未保存的工作区状态，再停止后台节拍。
    pub fn set_active(&mut self, active: bool, window: &Window, cx: &Context<ToolView>) {
        if active {
            self.start_external_tick(window, cx);
        } else {
            if self.workspace_dirty {
                self.persist_workspace(cx);
            }
            self.external_task = None;
        }
    }

    /// 关闭窗口前同步冲刷工作区（把最多 2.1s 的编辑窗口收口）。
    pub fn flush_workspace(&mut self, cx: &mut Context<ToolView>) {
        if self.workspace_dirty {
            self.persist_workspace(cx);
        }
    }

    pub(super) fn active_tab_mut(&mut self) -> Option<&mut EditorTab> {
        self.tabs.get_mut(self.active)
    }

    pub(super) fn tab_index(&self, id: u64) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id == id)
    }

    pub(super) fn tab(&self, id: u64) -> Option<&EditorTab> {
        self.tabs.iter().find(|tab| tab.id == id)
    }

    pub(super) fn tab_mut(&mut self, id: u64) -> Option<&mut EditorTab> {
        self.tabs.iter_mut().find(|tab| tab.id == id)
    }

    /// 按显示顺序（固定 Tab 在前）返回 Tab 下标。
    pub(super) fn display_order(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.tabs.len()).collect();
        order.sort_by_key(|index| !self.tabs[*index].pinned);
        order
    }

    /// 拖拽排序：按显示顺序（固定 Tab 恒在最前）把 `from` 位置的 Tab 移到 `to` 位置，
    /// 并跟随激活项。固定约束与 Tauri `reorderTabs` 一致：固定 Tab 只能在固定区内
    /// 移动，非固定 Tab 不能插入固定区。
    pub(super) fn move_tab(&mut self, from: usize, to: usize, cx: &mut Context<ToolView>) {
        if from == to || from >= self.tabs.len() || to >= self.tabs.len() {
            return;
        }

        let order = self.display_order();
        let Some(from_pos) = order.iter().position(|index| *index == from) else {
            return;
        };
        let Some(to_pos) = order.iter().position(|index| *index == to) else {
            return;
        };

        let dragged_pinned = self.tabs[from].pinned;
        let rest: Vec<usize> = order
            .iter()
            .copied()
            .filter(|index| *index != from)
            .collect();
        let rest_pinned = rest
            .iter()
            .filter(|index| self.tabs[**index].pinned)
            .count();
        let target_rest = rest
            .iter()
            .position(|index| *index == to)
            .unwrap_or_else(|| rest.len().saturating_sub(1));
        // 向后拖落在目标之后，向前拖落在目标之前（沿用原下标语义）。
        let mut insert = if from_pos < to_pos {
            target_rest + 1
        } else {
            target_rest
        };
        insert = if dragged_pinned {
            insert.min(rest_pinned)
        } else {
            insert.max(rest_pinned)
        };
        insert = insert.min(rest.len());

        let active_id = self.tabs.get(self.active).map(|tab| tab.id);
        let mut new_order = rest;
        new_order.insert(insert, from);
        let mut old: Vec<Option<EditorTab>> = self.tabs.drain(..).map(Some).collect();
        self.tabs = new_order
            .into_iter()
            .filter_map(|index| old.get_mut(index).and_then(Option::take))
            .collect();
        if let Some(active_id) = active_id
            && let Some(position) = self.tabs.iter().position(|tab| tab.id == active_id)
        {
            self.active = position;
        }
        self.workspace_dirty = true;
        cx.notify();
    }

    pub(super) fn active_display_position(&self) -> Option<usize> {
        self.display_order()
            .iter()
            .position(|index| *index == self.active)
    }

    /// 当前激活 Tab 的编辑器实体。
    pub(super) fn active_editor(&self) -> Option<&gpui::Entity<EditorState>> {
        self.active_tab().and_then(|tab| tab.editor.as_ref())
    }

    fn active_content(&self, cx: &gpui::App) -> String {
        self.active_tab().map_or_else(String::new, |tab| tab.content(cx))
    }

    fn is_dirty(&self) -> bool {
        self.active_tab().is_some_and(|tab| tab.dirty)
    }

    /// 是否没有任何标签（标题栏菜单据此推导可用状态）。
    pub const fn tabs_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    /// 是否有未保存的标签（Save All 的可用状态）。
    pub fn any_dirty(&self) -> bool {
        self.tabs.iter().any(|tab| tab.dirty)
    }

    /// 左栏是否可见。
    pub const fn sidebar_visible(&self) -> bool {
        self.sidebar_visible
    }

    /// 创建 Tab 专属编辑器实体并订阅内容变化。
    #[allow(clippy::too_many_arguments, clippy::fn_params_excessive_bools)]
    fn build_editor(
        text: &str,
        language: &str,
        word_wrap: bool,
        indent: IndentStyle,
        indent_guides: bool,
        show_minimap: bool,
        show_sticky_scroll: bool,
        hover: bool,
        edit_stack: SharedEditStack,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) -> gpui::Entity<EditorState> {
        let highlight = highlight_language(language);
        let text = text.to_string();
        cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .line_number(true)
                .minimap(show_minimap)
                .sticky_scroll(show_sticky_scroll)
                .shared_edit_stack(edit_stack);
            completion::install(&mut state, language, hover);
            state.set_link_opener(|url| {
                let _ = crate::boot::link::open_external(url);
            });
            state.set_tab_size(
                TabSize {
                    tab_size: indent.tab_size,
                    hard_tabs: !indent.insert_spaces,
                },
                cx,
            );
            state.set_soft_wrap(word_wrap, window, cx);
            state.set_indent_guides(indent_guides, window, cx);
            state.set_highlighter(highlight, cx);
            state.set_value(text, window, cx);
            // syntect 高亮器不提供折叠候选；用 qraft-editor 的缩进规则补一层。
            let text = state.value().to_string();
            apply_fold_candidates(&mut state, &text, indent.tab_size, cx);
            state
        })
    }

    fn subscribe_editor(
        editor: &gpui::Entity<EditorState>,
        id: u64,
        cx: &mut Context<ToolView>,
    ) -> EditorSub {
        let input = cx.subscribe(editor, move |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(view) = this.text_editor_mut()
            {
                view.on_change(id, cx);
            }
            cx.notify();
        });
        let notify = cx.observe(editor, move |this, _editor, cx| {
            if let Some(view) = this.text_editor_mut()
                && view.active_compare.is_none()
                && view.active_tab().is_some_and(|tab| tab.id == id)
            {
                // 滚动/布局变化时刷新吸顶作用域与 Minimap 视口框。
                cx.notify();
            }
        });
        EditorSub::Editor {
            _input: input,
            _notify: notify,
        }
    }

    /// 内容变化：标脏、未命名 Tab 按首行派生标题、刷新查找匹配。
    fn on_change(&mut self, id: u64, cx: &mut Context<ToolView>) {
        let ime_session = self
            .tab(id)
            .and_then(|tab| tab.editor.as_ref())
            .and_then(|editor| editor.update(cx, |state, _| state.take_ime_session()));
        let snapshot = self.tab(id).and_then(|tab| {
            let editor = tab.editor.as_ref()?;
            let state = editor.read(cx);
            Some((
                tab.last_undo_content.clone(),
                state.value(),
                editor.downgrade(),
                tab.last_undo_selection,
                Some(state.primary_selection()),
            ))
        });
        if let Some((before, now, editor, before_selection, after_selection)) = snapshot {
            if self.edit_stack.is_applying() {
                if let Some(tab) = self.tab_mut(id) {
                    tab.last_undo_content = now;
                    tab.last_undo_selection = after_selection;
                }
            } else if !same_text(&now, &before) {
                self.edit_stack.push_with_session(
                    editor,
                    before,
                    now.clone(),
                    before_selection,
                    after_selection,
                    ime_session,
                );
                if let Some(tab) = self.tab_mut(id) {
                    tab.last_undo_content = now;
                    tab.last_undo_selection = after_selection;
                }
            }
        }
        let hover = self.global_hover;
        if let Some(tab) = self.tab_mut(id) {
            tab.dirty = true;
            tab.analysis.get_mut().dirty = true;
            let content = tab.content_shared(cx);
            if tab.path.is_none()
                && let Some(auto_title) = tab.auto_title.clone()
            {
                tab.title = derive_untitled_title(&content).unwrap_or(auto_title);
            }
            if tab.language_auto
                && tab.path.is_none()
                && let Some(language) = model::detect_language_from_content(&content)
                && language != tab.language
                && let Some(editor) = tab.editor.as_ref()
            {
                tab.language = language.to_string();
                editor.update(cx, |state, cx| {
                    state.set_highlighter(highlight_language(language), cx);
                    completion::install(state, language, hover);
                });
            }
        }
        self.status = None;
        self.workspace_dirty = true;
        let large_document = self
            .tab(id)
            .and_then(|tab| tab.editor.as_ref())
            .is_some_and(|editor| editor.read(cx).document_byte_len() > ASYNC_ANALYSIS_BYTES);
        if large_document {
            self.schedule_analysis(id, cx);
        } else {
            self.refresh_tab_bracket_colors(id, cx);
        }
        if self
            .active_compare
            .and_then(|id| self.compare_ids(id))
            .is_some_and(|(left, right)| left == id || right == id)
        {
            self.recompute_compare(cx);
        }
        self.refresh_signature_help(id, cx);
    }

    /// 取或创建 chrome 元素的键盘焦点句柄（同一 key 在会话内稳定复用）。
    pub(super) fn chrome_focus_handle(
        &self,
        key: impl Into<String>,
        cx: &Context<ToolView>,
    ) -> gpui::FocusHandle {
        self.chrome_focus
            .borrow_mut()
            .entry(key.into())
            .or_insert_with(|| cx.focus_handle().tab_stop(true))
            .clone()
    }

    /// 输入变化后刷新参数提示：光标位于可解析的调用参数上下文时显示，否则清除。
    fn refresh_signature_help(&mut self, id: u64, cx: &mut Context<ToolView>) {
        let Some(tab) = self.tab(id) else {
            return;
        };
        let Some(editor) = tab.editor.clone() else {
            return;
        };
        let language = tab.language.clone();
        let (content, cursor) = {
            let state = editor.read(cx);
            (state.value(), state.cursor())
        };
        if content.len() > SIGNATURE_HELP_MAX_BYTES {
            editor.update(cx, |state, cx| state.clear_signature_help(cx));
            return;
        }
        let help = crate::logic::lang_service::signature_help(&content, cursor, Some(&language));
        editor.update(cx, |state, cx| match help {
            Some(help) => state.set_signature_help(
                help.prefix,
                help.parameters,
                help.active_parameter,
                cx,
            ),
            None => state.clear_signature_help(cx),
        });
    }

    /// 清除全部标签页的参数提示浮层（切换标签/关闭兜底）。
    fn clear_signature_help_all(&mut self, cx: &mut Context<ToolView>) {
        for tab in &self.tabs {
            if let Some(editor) = tab.editor.as_ref() {
                editor.update(cx, |state, cx| state.clear_signature_help(cx));
            }
        }
    }

    /// 新建空白标签。
    pub fn new_tab(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let id = self.alloc_id();
        let title = next_untitled_title(&self.tabs);
        let editor = Self::build_editor(
            "",
            "plaintext",
            self.global_word_wrap,
            self.global_indent,
            self.global_indent_guides,
            self.global_minimap,
            self.global_sticky_scroll,
            self.global_hover,
            self.edit_stack.clone(),
            window,
            cx,
        );
        let sub = Self::subscribe_editor(&editor, id, cx);
        let last_undo_content = editor.read(cx).value();
        let last_undo_selection = Some(editor.read(cx).primary_selection());
        self.tabs.push(EditorTab {
            id,
            path: None,
            title: title.clone(),
            auto_title: Some(title),
            language: "plaintext".to_string(),
            language_auto: true,
            saved_text: String::new(),
            dirty: false,
            mtime_ms: None,
            disk_changed: false,
            disk_deleted: false,
            pinned: false,
            word_wrap: self.global_word_wrap,
            indent_override: None,
            encoding: "utf-8".to_string(),
            large_file: None,
            editor: Some(editor),
            bracket_decorations: None,
            bracket_color_decorations: None,
            analysis: RefCell::new(AnalysisCache::default()),
            md_view_mode: MarkdownViewMode::Edit,
            md_blocks_cache: RefCell::new(None),
            last_undo_content,
            last_undo_selection,
            _sub: Some(sub),
        });
        self.refresh_tab_bracket_colors(id, cx);
        self.active = self.tabs.len() - 1;
        self.active_compare = None;
        self.compare_diff = None;
        self.status = None;
        self.error = None;
        self.workspace_dirty = true;
        self.sync_find_after_switch(cx);
        self.focus_active_editor(window, cx);
        cx.notify();
    }

    /// 跨工具 handoff：以新标签承载发来的文本（对齐 Tauri `openDroppedText`）。
    pub fn open_dropped_text(
        &mut self,
        text: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let id = self.alloc_id();
        let title = i18n::t(i18n::current(), "chrome.send_to.dropped_tab_name").to_string();
        let editor = Self::build_editor(
            text,
            "plaintext",
            self.global_word_wrap,
            self.global_indent,
            self.global_indent_guides,
            self.global_minimap && text.len() <= model::MINIMAP_DISABLE_CHARS,
            self.global_sticky_scroll,
            self.global_hover,
            self.edit_stack.clone(),
            window,
            cx,
        );
        let sub = Self::subscribe_editor(&editor, id, cx);
        let last_undo_content = editor.read(cx).value();
        let last_undo_selection = Some(editor.read(cx).primary_selection());
        let dirty = !text.is_empty();
        self.tabs.push(EditorTab {
            id,
            path: None,
            title: title.clone(),
            auto_title: Some(title),
            language: "plaintext".to_string(),
            language_auto: true,
            saved_text: String::new(),
            dirty,
            mtime_ms: None,
            disk_changed: false,
            disk_deleted: false,
            pinned: false,
            word_wrap: self.global_word_wrap,
            indent_override: None,
            encoding: "utf-8".to_string(),
            large_file: None,
            editor: Some(editor),
            bracket_decorations: None,
            bracket_color_decorations: None,
            analysis: RefCell::new(AnalysisCache::default()),
            md_view_mode: MarkdownViewMode::Edit,
            md_blocks_cache: RefCell::new(None),
            last_undo_content,
            last_undo_selection,
            _sub: Some(sub),
        });
        self.refresh_tab_bracket_colors(id, cx);
        self.active = self.tabs.len() - 1;
        self.active_compare = None;
        self.compare_diff = None;
        self.status = None;
        self.error = None;
        self.workspace_dirty = true;
        self.sync_find_after_switch(cx);
        self.focus_active_editor(window, cx);
        cx.notify();
    }

    /// 选择文件并读入新标签。
    pub fn open_file(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(path) = rfd::FileDialog::new().pick_file() else {
            return;
        };
        self.open_path(path, window, cx);
    }

    /// 从命令行/文件关联打开一个路径。
    pub fn open_path_external(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.open_path(path, window, cx);
    }

    /// 打开本地文件：探测编码、二进制判定、去重、创建 Tab。
    fn open_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<ToolView>) {
        self.open_path_inner(path, false, window, cx);
    }

    /// 二进制文件确认后的强制打开（按探测编码有损解码）。
    fn open_path_forced(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.open_path_inner(path, true, window, cx);
    }

    #[allow(clippy::too_many_lines)]
    fn open_path_inner(
        &mut self,
        path: PathBuf,
        force: bool,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let name = file_name_of(&path);
        let size = std::fs::metadata(&path).map_or(0, |meta| meta.len());
        // 同一路径只保留一个 Tab（含大文件 Tab）。
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.path.as_deref() == Some(path.as_path()))
        {
            self.active = index;
            self.active_compare = None;
            self.compare_diff = None;
            self.sync_find_after_switch(cx);
            self.error = None;
            self.status = None;
            cx.notify();
            return;
        }
        if size > MAX_EDIT_BYTES {
            self.open_large_tab(path, name, window, cx);
            return;
        }
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.err_open_named",
                    &[("name", &name), ("message", &error.to_string())],
                ));
                cx.notify();
                return;
            }
        };
        if !force && bytes.iter().take(8192).any(|byte| *byte == 0) {
            self.picker = Some(Picker::ForceOpen {
                path,
                name,
            });
            cx.notify();
            return;
        }
        let encoding = detect_encoding(&bytes).to_string();
        let text = decode_text(&bytes, &encoding);
        let language = infer_language_from_path(&path).to_string();
        let mtime_ms = file_mtime_ms(&path);
        let id = self.alloc_id();
        let editor = Self::build_editor(
            &text,
            &language,
            true,
            self.global_indent,
            self.global_indent_guides,
            self.global_minimap && text.len() <= model::MINIMAP_DISABLE_CHARS,
            self.global_sticky_scroll,
            self.global_hover,
            self.edit_stack.clone(),
            window,
            cx,
        );
        let sub = Self::subscribe_editor(&editor, id, cx);
        let last_undo_content = editor.read(cx).value();
        let last_undo_selection = Some(editor.read(cx).primary_selection());
        self.tabs.push(EditorTab {
            id,
            path: Some(path),
            title: name,
            auto_title: None,
            language,
            language_auto: true,
            saved_text: text.clone(),
            dirty: false,
            mtime_ms,
            disk_changed: false,
            disk_deleted: false,
            pinned: false,
            word_wrap: true,
            indent_override: None,
            encoding,
            large_file: None,
            editor: Some(editor),
            bracket_decorations: None,
            bracket_color_decorations: None,
            analysis: RefCell::new(AnalysisCache::default()),
            md_view_mode: MarkdownViewMode::Edit,
            md_blocks_cache: RefCell::new(None),
            last_undo_content,
            last_undo_selection,
            _sub: Some(sub),
        });
        self.refresh_tab_bracket_colors(id, cx);
        self.active = self.tabs.len() - 1;
        self.active_compare = None;
        self.compare_diff = None;
        self.error = None;
        self.status = None;
        self.workspace_dirty = true;
        self.sync_find_after_switch(cx);
        if std::env::var("QRAFT_GPUI_EDITOR_CONFIRM").is_ok()
            && let Some(tab) = self.active_tab_mut()
        {
            tab.dirty = true;
            let id = tab.id;
            self.pending_close = Some(PendingClose::Single {
                tab_id: id,
                pinned: false,
            });
        }
        self.focus_active_editor(window, cx);
        cx.notify();
    }

    /// 创建大文件只读 Tab 并启动后台行索引扫描。
    fn open_large_tab(
        &mut self,
        path: PathBuf,
        title: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let mut state = LargeFileState::new();
        let placeholder = i18n::t(i18n::current(), "tools.text_editor.large_search_placeholder");
        let search_input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let search_sub = cx.subscribe(&search_input, move |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::PressEnter { .. })
                && let Some(view) = this.text_editor_mut()
            {
                view.start_large_search(cx);
            }
            cx.notify();
        });
        state.search_input = Some(search_input);
        let scan_cancel = state.scan_cancel.clone();
        let progress = state.scan_progress.clone();
        let id = self.alloc_id();
        let tab = EditorTab {
            id,
            path: Some(path.clone()),
            title,
            auto_title: None,
            language: "plaintext".to_string(),
            language_auto: false,
            saved_text: String::new(),
            dirty: false,
            mtime_ms: file_mtime_ms(&path),
            disk_changed: false,
            disk_deleted: false,
            pinned: false,
            word_wrap: false,
            indent_override: None,
            encoding: "utf-8".to_string(),
            large_file: Some(state),
            editor: None,
            bracket_decorations: None,
            bracket_color_decorations: None,
            analysis: RefCell::new(AnalysisCache::default()),
            md_view_mode: MarkdownViewMode::Edit,
            md_blocks_cache: RefCell::new(None),
            last_undo_content: SharedString::default(),
            last_undo_selection: None,
            _sub: Some(EditorSub::Plain { _subscription: search_sub }),
        };
        self.tabs.push(tab);
        self.refresh_tab_bracket_colors(id, cx);
        self.active = self.tabs.len() - 1;
        self.active_compare = None;
        self.compare_diff = None;
        self.status = None;
        self.error = None;
        self.workspace_dirty = true;
        self.sync_find_after_switch(cx);
        large_file::spawn_scan(
            path,
            scan_cancel,
            progress,
            cx.entity().downgrade(),
            window,
            cx,
        );
        cx.notify();
    }

    /// 按扩展名/自动检测刷新 Tab 高亮语言。
    fn refresh_tab_language(&mut self, id: u64, cx: &mut Context<ToolView>) {
        let Some(tab) = self.tab(id) else {
            return;
        };
        if !tab.language_auto {
            return;
        }
        let language = tab.path.as_deref().map_or_else(
            || {
                model::detect_language_from_content(&tab.content(cx))
                    .unwrap_or("plaintext")
                    .to_string()
            },
            |path| infer_language_from_path(path).to_string(),
        );
        let Some(editor) = tab.editor.clone() else {
            return;
        };
        if let Some(tab) = self.tab_mut(id) {
            tab.language.clone_from(&language);
            tab.analysis.get_mut().dirty = true;
        }
        let hover = self.global_hover;
        editor.update(cx, |state, cx| {
            state.set_highlighter(highlight_language(&language), cx);
            completion::install(state, &language, hover);
        });
    }

    /// 保存当前标签；无路径时转到另存为。
    pub fn save(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        if tab.is_large() {
            return;
        }
        let tab_id = tab.id;
        let Some(path) = tab.path.clone() else {
            self.save_as(window, cx);
            return;
        };
        let content = self.active_content(cx);
        let expected = tab.mtime_ms;
        // 打开/上次保存后磁盘被外部改写：先让用户选择覆盖或重新加载。
        if let Some(expected) = expected
            && file_mtime_ms(&path) != Some(expected)
            && path.exists()
        {
            self.picker = Some(Picker::Conflict { tab_id });
            if let Some(tab) = self.tab_mut(tab_id) {
                tab.disk_changed = true;
            }
            cx.notify();
            return;
        }
        self.write_tab(tab_id, &content, &path, window, cx);
    }

    /// 写盘并按 Tab 编码编码；成功后更新基线。
    fn write_tab(
        &mut self,
        tab_id: u64,
        content: &str,
        path: &Path,
        _window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(tab) = self.tab(tab_id) else {
            return;
        };
        let name = tab.title.clone();
        let encoding = tab.encoding.clone();
        let recreated = !path.exists();
        let _ = history_store().snapshot_before_write(&path.to_string_lossy(), unix_now_ms());
        let bytes = match encode_text(content, &encoding) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.err_save",
                    &[("message", &error.to_string())],
                ));
                cx.notify();
                return;
            }
        };
        match std::fs::write(path, bytes) {
            Ok(()) => {
                let mtime = file_mtime_ms(path);
                if let Some(tab) = self.tab_mut(tab_id) {
                    tab.saved_text = content.to_string();
                    tab.dirty = false;
                    tab.mtime_ms = mtime;
                    tab.disk_changed = false;
                    tab.disk_deleted = false;
                }
                self.workspace_dirty = true;
                self.error = None;
                self.status = Some(i18n::t_with(
                    i18n::current(),
                    if recreated {
                        "tools.text_editor.toast_recreated"
                    } else {
                        "tools.text_editor.toast_saved"
                    },
                    &[("name", &name)],
                ));
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.err_save",
                    &[("message", &error.to_string())],
                ));
            }
        }
        cx.notify();
    }

    /// 外部修改提示中的「覆盖」：忽略 mtime 检查直接写回。
    pub fn overwrite_active(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let content = self.active_content(cx);
        let Some(tab) = self.active_tab_mut() else {
            return;
        };
        let id = tab.id;
        tab.mtime_ms = None;
        tab.disk_changed = false;
        tab.disk_deleted = false;
        if let Some(path) = tab.path.clone() {
            self.picker = None;
            self.write_tab(id, &content, &path, window, cx);
        }
    }

    /// 外部修改提示中的「重新加载」：用磁盘内容覆盖编辑器。
    pub fn reload_active(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let Some(path) = tab.path.clone() else {
            return;
        };
        let id = tab.id;
        let encoding = tab.encoding.clone();
        match std::fs::read(&path) {
            Ok(bytes) => {
                let text = decode_text(&bytes, &encoding);
                let mtime = file_mtime_ms(&path);
                if let Some(tab) = self.tab_mut(id) {
                    tab.saved_text.clone_from(&text);
                    tab.dirty = false;
                    tab.mtime_ms = mtime;
                    tab.disk_changed = false;
                    tab.disk_deleted = false;
                    tab.analysis.get_mut().dirty = true;
                    if let Some(editor) = tab.editor.as_ref() {
                        editor.update(cx, |state, cx| state.set_value(text, window, cx));
                    }
                }
                self.picker = None;
                self.refresh_tab_language(id, cx);
                self.refresh_tab_bracket_colors(id, cx);
                self.sync_find_after_switch(cx);
                self.status = Some(
                    i18n::t(i18n::current(), "tools.text_editor.toast_reloaded").to_string(),
                );
                self.error = None;
                self.workspace_dirty = true;
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.err_open_file",
                    &[("message", &error.to_string())],
                ));
            }
        }
        cx.notify();
    }

    /// 重新打开（按选定编码重读磁盘；未保存先确认）。
    fn reopen_with_encoding(
        &mut self,
        encoding: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let Some(path) = tab.path.clone() else {
            return;
        };
        if tab.dirty {
            self.picker = Some(Picker::ConfirmReopen { encoding });
            cx.notify();
            return;
        }
        self.do_reopen_with_encoding(&path, &encoding, window, cx);
    }

    fn do_reopen_with_encoding(
        &mut self,
        path: &Path,
        encoding: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        match std::fs::read(path) {
            Ok(bytes) => {
                let text = decode_text(&bytes, encoding);
                let active = self.active;
                let id = self.tabs[active].id;
                let mtime = file_mtime_ms(path);
                if let Some(tab) = self.tab_mut(id) {
                    tab.encoding = encoding.to_string();
                    tab.saved_text.clone_from(&text);
                    tab.dirty = false;
                    tab.mtime_ms = mtime;
                    tab.disk_changed = false;
                    tab.disk_deleted = false;
                    tab.analysis.get_mut().dirty = true;
                    if let Some(editor) = tab.editor.as_ref() {
                        editor.update(cx, |state, cx| state.set_value(text, window, cx));
                    }
                }
                self.picker = None;
                self.refresh_tab_language(id, cx);
                self.refresh_tab_bracket_colors(id, cx);
                self.sync_find_after_switch(cx);
                self.status = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.toast_reopened",
                    &[("encoding", encoding)],
                ));
                self.error = None;
                self.workspace_dirty = true;
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.err_open_file",
                    &[("message", &error.to_string())],
                ));
            }
        }
        cx.notify();
    }

    /// 按指定编码保存（无路径时走另存为）。
    fn save_with_encoding(
        &mut self,
        encoding: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if let Some(tab) = self.active_tab_mut() {
            tab.encoding = encoding;
        }
        self.save(window, cx);
    }

    /// 另存为并更新标签路径。
    pub fn save_as(&mut self, _window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let tab_id = tab.id;
        let suggested = if tab.path.is_none() {
            let mut name = tab.title.clone();
            if !Path::new(&name).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("txt")) {
                name.push_str(".txt");
            }
            name
        } else {
            tab.title.clone()
        };
        let Some(path) = rfd::FileDialog::new().set_file_name(suggested).save_file() else {
            return;
        };
        let content = self.active_content(cx);
        let encoding = tab.encoding.clone();
        let _ = history_store().snapshot_before_write(&path.to_string_lossy(), unix_now_ms());
        let bytes = match encode_text(&content, &encoding) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.err_save",
                    &[("message", &error.to_string())],
                ));
                cx.notify();
                return;
            }
        };
        match std::fs::write(&path, bytes) {
            Ok(()) => {
                let name = file_name_of(&path);
                let mtime = file_mtime_ms(&path);
                let language = infer_language_from_path(&path).to_string();
                if let Some(tab) = self.tab_mut(tab_id) {
                    tab.path = Some(path);
                    tab.title.clone_from(&name);
                    tab.auto_title = None;
                    tab.saved_text.clone_from(&content);
                    tab.dirty = false;
                    tab.mtime_ms = mtime;
                    tab.disk_changed = false;
                    tab.disk_deleted = false;
                    tab.language_auto = true;
                    tab.language.clone_from(&language);
                }
                self.refresh_tab_language(tab_id, cx);
                self.error = None;
                self.status = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.toast_saved",
                    &[("name", &name)],
                ));
                self.workspace_dirty = true;
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.err_save",
                    &[("message", &error.to_string())],
                ));
            }
        }
        cx.notify();
    }

    /// 保存全部标签（未命名 Tab 逐个弹另存为；冲突时切到该 Tab 并弹三选）。
    pub fn save_all(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let dirty_ids: Vec<u64> = self
            .tabs
            .iter()
            .filter(|tab| tab.dirty && !tab.is_large())
            .map(|tab| tab.id)
            .collect();
        for id in dirty_ids {
            let Some(index) = self.tab_index(id) else {
                continue;
            };
            let has_path = self.tabs[index].path.is_some();
            if !has_path {
                self.active = index;
                self.save_as(window, cx);
                continue;
            }
            let Some(tab) = self.tabs.get(index) else {
                continue;
            };
            let Some(path) = tab.path.clone() else {
                continue;
            };
            let content = tab.content(cx);
            let expected = tab.mtime_ms;
            if let Some(expected) = expected
                && file_mtime_ms(&path) != Some(expected)
                && path.exists()
            {
                self.active = index;
                self.picker = Some(Picker::Conflict { tab_id: id });
                if let Some(tab) = self.tab_mut(id) {
                    tab.disk_changed = true;
                }
                break;
            }
            self.write_tab(id, &content, &path, window, cx);
        }
        cx.notify();
    }

    /// 切换当前 Markdown 标签的视图模式（编辑 / 分屏 / 预览）。
    pub(super) fn set_markdown_view_mode(
        &mut self,
        tab_id: u64,
        mode: MarkdownViewMode,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(index) = self.tab_index(tab_id) else {
            return;
        };
        if self.tabs[index].md_view_mode == mode {
            return;
        }
        self.tabs[index].md_view_mode = mode;
        if mode != MarkdownViewMode::Preview && self.active == index {
            self.focus_active_editor(window, cx);
        }
        cx.notify();
    }

    fn select_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<ToolView>) {
        if index >= self.tabs.len() {
            return;
        }
        if index == self.active && self.active_compare.is_none() {
            return;
        }
        self.active_compare = None;
        self.compare_diff = None;
        self.compare_selected.clear();
        self.record_location(cx);
        self.active = index;
        self.status = None;
        self.error = None;
        self.workspace_dirty = true;
        self.clear_signature_help_all(cx);
        self.refresh_tab_language(self.tabs[index].id, cx);
        self.sync_find_after_switch(cx);
        self.record_location(cx);
        self.focus_active_editor(window, cx);
        cx.notify();
    }

    fn select_tab_id(&mut self, id: u64, window: &mut Window, cx: &mut Context<ToolView>) {
        if let Some(index) = self.tab_index(id) {
            self.select_tab(index, window, cx);
        }
    }

    /// 关闭当前 Tab；脏标签走确认态。
    pub fn close_active(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let id = tab.id;
        self.request_close(id, window, cx);
    }

    /// 关闭指定 Tab（固定/脏标签弹确认）。
    fn request_close(&mut self, id: u64, _window: &Window, cx: &mut Context<ToolView>) {
        let Some(tab) = self.tab(id) else {
            return;
        };
        let pinned = tab.pinned;
        let dirty = tab.dirty;
        if pinned || dirty {
            self.pending_close = Some(PendingClose::Single { tab_id: id, pinned });
            cx.notify();
            return;
        }
        self.force_close(id, cx);
    }

    /// 关闭全部：固定 Tab 保留；存在未保存改动时先确认。
    pub fn close_all(&mut self, _window: &mut Window, cx: &mut Context<ToolView>) {
        if self.tabs.is_empty() {
            return;
        }
        let anchor = self
            .active_tab()
            .map_or_else(|| self.tabs[0].id, |tab| tab.id);
        let has_dirty = self.tabs.iter().any(|tab| tab.dirty && !tab.pinned);
        if has_dirty {
            self.pending_close = Some(PendingClose::Batch {
                mode: BatchClose::All,
                anchor,
            });
            cx.notify();
            return;
        }
        self.close_batch(BatchClose::All, anchor, cx);
    }

    /// 关闭其他/右侧/全部（由右键菜单或 Tab 栏发起）。
    fn close_batch(
        &mut self,
        mode: BatchClose,
        anchor: u64,
        cx: &mut Context<ToolView>,
    ) {
        let Some(anchor_index) = self.tab_index(anchor) else {
            return;
        };
        let targets: Vec<u64> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(index, tab)| {
                if tab.pinned {
                    return false;
                }
                match mode {
                    BatchClose::Others => *index != anchor_index,
                    BatchClose::Right => *index > anchor_index,
                    BatchClose::All => true,
                }
            })
            .map(|(_, tab)| tab.id)
            .collect();
        let has_dirty = targets
            .iter()
            .any(|id| self.tab(*id).is_some_and(|tab| tab.dirty));
        if has_dirty {
            self.pending_close = Some(PendingClose::Batch { mode, anchor });
            cx.notify();
            return;
        }
        self.force_close_many(&targets, anchor, cx);
    }

    /// 关闭所有已保存（无未保存改动）的非固定 Tab。
    fn close_saved(&mut self, _window: &Window, cx: &mut Context<ToolView>) {
        let ids: Vec<u64> = self
            .tabs
            .iter()
            .filter(|tab| !tab.pinned && !tab.dirty)
            .map(|tab| tab.id)
            .collect();
        self.force_close_many(&ids, self.active_tab().map_or(0, |tab| tab.id), cx);
    }

    fn cancel_pending_close(&mut self, cx: &mut Context<ToolView>) {
        self.pending_close = None;
        cx.notify();
    }

    fn confirm_pending_close(&mut self, cx: &mut Context<ToolView>) {
        let Some(pending) = self.pending_close.take() else {
            return;
        };
        match pending {
            PendingClose::Single { tab_id, pinned: _ } => {
                self.force_close(tab_id, cx);
            }
            PendingClose::Batch { mode, anchor } => {
                self.close_batch_now(mode, anchor, cx);
            }
        }
        cx.notify();
    }

    /// 确认「保存并关闭」单个 Tab。
    fn save_and_close_pending(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(PendingClose::Single { tab_id, .. }) = self.pending_close else {
            return;
        };
        let Some(index) = self.tab_index(tab_id) else {
            self.pending_close = None;
            return;
        };
        self.active = index;
        self.save(window, cx);
        if self.error.is_none() && !self.is_dirty() {
            self.pending_close = None;
            self.force_close(tab_id, cx);
        }
        cx.notify();
    }

    fn close_batch_now(
        &mut self,
        mode: BatchClose,
        anchor: u64,
        cx: &mut Context<ToolView>,
    ) {
        let Some(anchor_index) = self.tab_index(anchor) else {
            return;
        };
        let ids: Vec<u64> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(index, tab)| {
                if tab.pinned {
                    return false;
                }
                match mode {
                    BatchClose::Others => *index != anchor_index,
                    BatchClose::Right => *index > anchor_index,
                    BatchClose::All => true,
                }
            })
            .map(|(_, tab)| tab.id)
            .collect();
        self.force_close_many(&ids, anchor, cx);
    }

    fn force_close(&mut self, id: u64, cx: &mut Context<ToolView>) {
        self.force_close_many(&[id], id, cx);
    }

    fn force_close_many(&mut self, ids: &[u64], _anchor: u64, cx: &mut Context<ToolView>) {
        if ids.is_empty() {
            return;
        }
        let mut closed = Vec::new();
        for id in ids {
            let Some(index) = self.tab_index(*id) else {
                continue;
            };
            let tab = &self.tabs[index];
            if !tab.pinned && !tab.is_large() {
                closed.push(ClosedTab {
                    original_path: tab.path.clone(),
                    title: tab.title.clone(),
                    auto_title: tab.auto_title.clone(),
                    language: tab.language.clone(),
                    language_auto: tab.language_auto,
                    content: tab.content(cx),
                    dirty: tab.dirty,
                    encoding: tab.encoding.clone(),
                });
            }
        }
        let active_id = self.active_tab().map(|tab| tab.id);
        for id in ids {
            self.cancel_large_jobs(*id);
            if let Some(index) = self.tab_index(*id) {
                self.tabs.remove(index);
            }
        }
        for tab in closed {
            self.closed_tabs.push(tab);
        }
        while self.closed_tabs.len() > 10 {
            self.closed_tabs.remove(0);
        }
        let open_ids: Vec<u64> = self.tabs.iter().map(|tab| tab.id).collect();
        self.compares
            .retain(|pair| open_ids.contains(&pair.left) && open_ids.contains(&pair.right));
        if self
            .active_compare
            .is_some_and(|id| !self.compares.iter().any(|pair| pair.id == id))
        {
            self.active_compare = None;
            self.compare_diff = None;
        }
        self.compare_selected.retain(|id| open_ids.contains(id));
        self.active = active_id
            .and_then(|id| self.tab_index(id))
            .unwrap_or_else(|| self.active.min(self.tabs.len().saturating_sub(1)));
        self.pending_close = None;
        self.status = None;
        self.error = None;
        self.workspace_dirty = true;
        self.sync_find_after_switch(cx);
        cx.notify();
    }

    /// 重开最近关闭的 Tab（Ctrl+Shift+T）。
    pub fn reopen_closed(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(snapshot) = self.closed_tabs.pop() else {
            return;
        };
        // 同路径/同标题已经打开时只激活。
        if let Some(path) = snapshot.original_path.as_ref()
            && let Some(index) = self
                .tabs
                .iter()
                .position(|tab| tab.path.as_ref() == Some(path))
        {
            self.select_tab(index, window, cx);
            return;
        }
        if snapshot.original_path.is_none()
            && let Some(index) = self
                .tabs
                .iter()
                .position(|tab| tab.title == snapshot.title)
        {
            self.select_tab(index, window, cx);
            return;
        }
        let id = self.alloc_id();
        let indent = self.global_indent;
        let editor = Self::build_editor(
            &snapshot.content,
            &snapshot.language,
            self.global_word_wrap,
            indent,
            self.global_indent_guides,
            self.global_minimap && snapshot.content.len() <= model::MINIMAP_DISABLE_CHARS,
            self.global_sticky_scroll,
            self.global_hover,
            self.edit_stack.clone(),
            window,
            cx,
        );
        let sub = Self::subscribe_editor(&editor, id, cx);
        let last_undo_content = editor.read(cx).value();
        let last_undo_selection = Some(editor.read(cx).primary_selection());
        self.tabs.push(EditorTab {
            id,
            path: snapshot.original_path,
            title: snapshot.title,
            auto_title: snapshot.auto_title,
            language: snapshot.language,
            language_auto: snapshot.language_auto,
            saved_text: if snapshot.dirty {
                String::new()
            } else {
                snapshot.content
            },
            dirty: snapshot.dirty,
            mtime_ms: None,
            disk_changed: false,
            disk_deleted: false,
            pinned: false,
            word_wrap: self.global_word_wrap,
            indent_override: None,
            encoding: snapshot.encoding,
            large_file: None,
            editor: Some(editor),
            bracket_decorations: None,
            bracket_color_decorations: None,
            analysis: RefCell::new(AnalysisCache::default()),
            md_view_mode: MarkdownViewMode::Edit,
            md_blocks_cache: RefCell::new(None),
            last_undo_content,
            last_undo_selection,
            _sub: Some(sub),
        });
        self.refresh_tab_bracket_colors(id, cx);
        self.active = self.tabs.len() - 1;
        self.active_compare = None;
        self.compare_diff = None;
        self.workspace_dirty = true;
        self.sync_find_after_switch(cx);
        cx.notify();
    }

    fn cycle_tab(&mut self, forward: bool, window: &mut Window, cx: &mut Context<ToolView>) {
        let order = self.display_order();
        if order.is_empty() {
            return;
        }
        let Some(position) = self.active_display_position() else {
            return;
        };
        let next = if forward {
            (position + 1) % order.len()
        } else {
            (position + order.len() - 1) % order.len()
        };
        self.select_tab(order[next], window, cx);
    }

    fn jump_to_tab_number(&mut self, number: usize, window: &mut Window, cx: &mut Context<ToolView>) {
        let order = self.display_order();
        if order.is_empty() {
            return;
        }
        let index = order[number.min(order.len()) - 1];
        self.select_tab(index, window, cx);
    }

    /// 打开文件夹并加入多根树。
    pub fn open_folder(&mut self, _window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(folder) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        self.folder_tree.add_root(&folder);
        self.sidebar_visible = true;
        self.workspace_dirty = true;
        cx.notify();
    }

    fn toggle_folder_row(&mut self, path: PathBuf, is_dir: bool, window: &mut Window, cx: &mut Context<ToolView>) {
        if is_dir {
            self.folder_tree.toggle(&path);
            self.workspace_dirty = true;
            cx.notify();
            return;
        }
        self.open_path(path, window, cx);
    }

    /// 切换查找栏：统一走编辑器内置查找浮层；已打开时聚焦查找输入并全选查询。
    pub fn toggle_find(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        editor.update(cx, |state, cx| state.focus_find(false, window, cx));
        self.find_visible = true;
        self.find_owner = self.active_tab().map(|tab| tab.id);
        cx.notify();
    }

    /// 打开展开替换栏并聚焦替换框（Ctrl+H）。
    pub fn open_replace(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        editor.update(cx, |state, cx| state.focus_find(true, window, cx));
        self.find_visible = true;
        self.find_owner = self.active_tab().map(|tab| tab.id);
        cx.notify();
    }

    fn close_find(&mut self, cx: &mut Context<ToolView>) {
        if let Some(editor) = self.active_editor().cloned() {
            editor.update(cx, |state, cx| state.close_find(cx));
        }
        self.find_visible = false;
        self.find_owner = None;
        cx.notify();
    }

    /// Ctrl+D：无选区时选中光标所在单词；已有选区时追加下一个相同文本。
    ///
    /// 直接委托统一编辑器的 `SelectNextOccurrence` 命令，保持与组件内快捷键一致。
    pub(super) fn select_next_occurrence(
        &mut self,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        editor.update(cx, |state, cx| {
            state.execute(EditorCommand::SelectNextOccurrence, window, cx);
        });
        cx.notify();
    }

    /// Ctrl+Shift+L：把当前选区文本的全部出现位置变成多光标。
    pub(super) fn select_all_occurrences(
        &mut self,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        editor.update(cx, |state, cx| {
            state.execute(EditorCommand::SelectAllOccurrences, window, cx);
        });
        cx.notify();
    }

    /// Ctrl+Shift+K：删除活动选区覆盖的整行。
    pub(super) fn delete_line(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        editor.update(cx, |state, cx| {
            state.execute(EditorCommand::DeleteLines, window, cx);
        });
        cx.notify();
    }

    /// Ctrl+Shift+D：复制活动选区覆盖的整行。
    pub(super) fn duplicate_line(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        editor.update(cx, |state, cx| {
            state.execute(EditorCommand::DuplicateLines, window, cx);
        });
        cx.notify();
    }

    /// Alt+↑/↓：把活动行与上一行 / 下一行交换。
    pub(super) fn move_line(
        &mut self,
        up: bool,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        editor.update(cx, |state, cx| {
            let command = if up {
                EditorCommand::MoveLinesUp
            } else {
                EditorCommand::MoveLinesDown
            };
            state.execute(command, window, cx);
        });
        cx.notify();
    }

    /// Ctrl+/：按当前语言的行注释 token 切换整行注释。
    pub(super) fn toggle_comment(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(language) = self.active_tab().map(|tab| tab.language.clone()) else {
            return;
        };
        let Some(token) = model::line_comment_token(&language) else {
            return;
        };
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        editor.update(cx, |state, cx| {
            let text = state.value().to_string();
            let selection = state.selected_range();
            let Some((range, replacement)) =
                model::toggle_line_comments(&text, selection.start, selection.end, token)
            else {
                return;
            };
            let start = range.start;
            let new_len = replacement.len();
            state.set_selected_range(range, cx);
            state.replace(replacement, window, cx);
            state.set_selected_range(start..start + new_len, cx);
        });
        cx.notify();
    }

    /// Ctrl+Shift+[：折叠光标所在行（仅高亮器给出候选时生效）。
    pub(super) fn fold_at_cursor(&mut self, cx: &mut Context<ToolView>) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        let line = usize::try_from(editor.read(cx).cursor_position().line).unwrap_or(usize::MAX);
        editor.update(cx, |state, cx| {
            state.set_folded(line, true, cx);
        });
        cx.notify();
    }

    /// Ctrl+Shift+]：展开光标所在的折叠区域。
    pub(super) fn unfold_at_cursor(&mut self, cx: &mut Context<ToolView>) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        let position = editor.read(cx).cursor_position();
        editor.update(cx, |state, cx| {
            state.unfold_at(position, cx);
        });
        cx.notify();
    }

    /// Ctrl+Alt+[：折叠全部候选区域。
    pub(super) fn fold_all(&mut self, cx: &mut Context<ToolView>) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        editor.update(cx, |state, cx| state.fold_all(cx));
        cx.notify();
    }

    /// Ctrl+Alt+]：展开全部折叠区域。
    pub(super) fn unfold_all(&mut self, cx: &mut Context<ToolView>) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        editor.update(cx, |state, cx| state.unfold_all(cx));
        cx.notify();
    }

    /// 刷新光标处括号配对高亮；无配对时清空。
    pub(super) fn refresh_bracket_highlight(&mut self, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let Some(editor) = tab.editor.clone() else {
            return;
        };
        let (cursor, len) = {
            let state = editor.read(cx);
            (state.cursor(), state.text().len())
        };
        if len > model::BRACKET_SCAN_MAX_BYTES {
            if let Some(collection) = tab.bracket_decorations.clone() {
                collection.clear(cx);
            }
            return;
        }
        let text = editor.read(cx).value();
        let pair = model::matching_bracket(&text, cursor);
        let collection = if let Some(collection) = tab.bracket_decorations.clone() {
            collection
        } else {
            let collection =
                editor.update(cx, |state, cx| state.create_range_decorations_collection(Vec::new(), cx));
            if let Some(tab) = self.active_tab_mut() {
                tab.bracket_decorations = Some(collection.clone());
            }
            collection
        };
        let theme = cx.theme();
        let color = theme.primary.opacity(0.3);
        let decorations = pair.map_or_else(Vec::new, |(open, close)| {
            vec![
                RangeDecoration::new(open..open + 1)
                    .with_style(RangeDecorationStyle::Fill)
                    .with_color(color),
                RangeDecoration::new(close..close + 1)
                    .with_style(RangeDecorationStyle::Fill)
                    .with_color(color),
            ]
        });
        collection.set(decorations, cx);
    }

    /// 切换左栏。
    pub fn toggle_sidebar(&mut self, cx: &mut Context<ToolView>) {
        self.sidebar_visible = !self.sidebar_visible;
        self.workspace_dirty = true;
        cx.notify();
    }

    /// 全局「切换字符命名风格」：作用于选区，无选区时取光标所在单词。
    pub fn naming_cycle(
        &mut self,
        enabled: &[String],
        order: &[String],
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.transform_naming_selection(enabled, order, false, window, cx);
    }

    /// 全局「切换大小写」：作用于选区，无选区时取光标所在单词。
    pub fn naming_toggle(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.transform_naming_selection(&[], &[], true, window, cx);
    }

    fn transform_naming_selection(
        &mut self,
        enabled: &[String],
        order: &[String],
        toggle: bool,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(editor) = self.active_editor().cloned() else {
            self.status = Some(
                i18n::t(i18n::current(), "tools.text_editor.shortcut_needs_selection").to_string(),
            );
            cx.notify();
            return;
        };
        let mut changed = false;
        editor.update(cx, |state, cx| {
            if state.selected_range().is_empty() {
                let full = state.value().to_string();
                let cursor = state.selected_range().start.min(full.len());
                let is_word = |ch: char| ch.is_alphanumeric() || ch == '_';
                let mut start = cursor;
                while start > 0 {
                    let Some(ch) = full[..start].chars().next_back() else {
                        break;
                    };
                    if !is_word(ch) {
                        break;
                    }
                    start -= ch.len_utf8();
                }
                let mut end = cursor;
                for ch in full[end..].chars() {
                    if !is_word(ch) {
                        break;
                    }
                    end += ch.len_utf8();
                }
                if start == end {
                    return;
                }
                state.set_selected_range(start..end, cx);
            }
            let selected = state.selected_text().to_string();
            if selected.is_empty() {
                return;
            }
            let next = if toggle {
                naming::toggle_case(&selected)
            } else {
                naming::cycle_naming_case(&selected, enabled, order)
            };
            if next != selected {
                state.replace(next, window, cx);
                changed = true;
            }
        });
        if !changed {
            self.status = Some(
                i18n::t(i18n::current(), "tools.text_editor.shortcut_needs_selection").to_string(),
            );
        }
        cx.notify();
    }

    /// 切换 Tab 后把旧 Tab 上的查找查询/选项迁移到新编辑器（rscode 的共享
    /// find widget 语义）；旧 Tab 的查找状态随即关闭。
    fn sync_find_after_switch(&mut self, cx: &mut Context<ToolView>) {
        let active_id = self.active_tab().map(|tab| tab.id);
        let owner_id = self.find_owner;
        let Some(owner_id) = owner_id else {
            self.find_visible = false;
            return;
        };
        if Some(owner_id) == active_id {
            let open = self.active_editor().is_some_and(|editor| {
                editor.read(cx).find_snapshot().open
            });
            self.find_visible = open;
            if !open {
                self.find_owner = None;
            }
            return;
        }
        let snapshot = self
            .tab(owner_id)
            .and_then(|tab| tab.editor.clone())
            .map(|editor| editor.read(cx).find_snapshot())
            .filter(|snapshot| snapshot.open);
        if let Some(owner_editor) = self.tab(owner_id).and_then(|tab| tab.editor.clone()) {
            owner_editor.update(cx, |state, cx| state.close_find(cx));
        }
        let Some(snapshot) = snapshot else {
            self.find_visible = false;
            self.find_owner = None;
            return;
        };
        let Some(editor) = self.active_editor().cloned() else {
            self.find_visible = false;
            self.find_owner = None;
            return;
        };
        editor.update(cx, |state, cx| {
            state.open_find(snapshot.replace_mode, cx);
            state.set_find_options(
                snapshot.case_sensitive,
                snapshot.whole_word,
                snapshot.regex,
                snapshot.preserve_case,
                cx,
            );
            state.set_find_replacement(snapshot.replacement.clone(), cx);
            state.set_find_query(snapshot.query.clone(), cx);
        });
        self.find_visible = true;
        self.find_owner = active_id;
        cx.notify();
    }


    /// 所有可编辑 Tab 的 `(id, 标题, 内容)`（全局搜索文本模式）。
    pub fn buffers(&self, cx: &gpui::App) -> Vec<(u64, String, String)> {
        self.tabs
            .iter()
            .filter_map(|tab| {
                tab.editor.as_ref().map(|_| {
                    (tab.id, tab.title.clone(), tab.content(cx))
                })
            })
            .collect()
    }

    /// per-Tab 自动换行开关（文本编辑器「视图」菜单；持久化到工作区）。
    pub fn toggle_active_word_wrap(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab_mut() else {
            return;
        };
        tab.word_wrap = !tab.word_wrap;
        let word_wrap = tab.word_wrap;
        if let Some(editor) = tab.editor.clone() {
            editor.update(cx, |state, cx| state.set_soft_wrap(word_wrap, window, cx));
        }
        self.workspace_dirty = true;
        cx.notify();
    }

    /// 全局编辑器展示项变化：更新默认自动换行 / 缩进，并让没有 per-Tab 覆盖的
    /// 已打开 Tab 立即跟随（与 Tauri 设置页改动对新旧 Tab 的生效方式一致）。
    pub fn set_display_defaults(
        &mut self,
        word_wrap: bool,
        tab_size: usize,
        insert_spaces: bool,
        _window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.global_word_wrap = word_wrap;
        self.global_indent = IndentStyle {
            insert_spaces,
            tab_size: tab_size.clamp(1, 8),
        };
        let indent = self.global_indent;
        for tab in &self.tabs {
            if tab.indent_override.is_some() {
                continue;
            }
            if let Some(editor) = tab.editor.as_ref() {
                editor.update(cx, |state, cx| {
                    state.set_tab_size(
                        TabSize {
                            tab_size: indent.tab_size,
                            hard_tabs: !indent.insert_spaces,
                        },
                        cx,
                    );
                });
            }
        }
        cx.notify();
    }

    /// 运行时切换缩进参考线（设置页「缩进参考线」开关）。
    pub fn set_indent_guides(
        &mut self,
        enabled: bool,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.global_indent_guides = enabled;
        for tab in &self.tabs {
            if let Some(editor) = tab.editor.as_ref() {
                editor.update(cx, |state, cx| state.set_indent_guides(enabled, window, cx));
            }
        }
        cx.notify();
    }

    /// 运行时切换括号配对着色（设置页开关）。
    pub fn set_bracket_pair_colorization(&mut self, enabled: bool, cx: &mut Context<ToolView>) {
        self.global_bracket_pair_colorization = enabled;
        self.refresh_bracket_colorization(cx);
        cx.notify();
    }

    /// 运行时切换吸顶滚动（设置页开关）。
    pub fn set_sticky_scroll(&mut self, enabled: bool, cx: &mut Context<ToolView>) {
        self.global_sticky_scroll = enabled;
        for tab in &self.tabs {
            if let Some(editor) = tab.editor.as_ref() {
                editor.update(cx, |state, cx| state.set_sticky_scroll(enabled, cx));
            }
        }
        cx.notify();
    }

    /// 运行时切换悬浮提示（设置页开关）。
    pub fn set_hover(&mut self, enabled: bool, cx: &mut Context<ToolView>) {
        self.global_hover = enabled;
        for tab in &self.tabs {
            if let Some(editor) = tab.editor.as_ref() {
                let language = tab.language.clone();
                editor.update(cx, |state, cx| {
                    completion::set_hover(state, &language, enabled, cx);
                });
            }
        }
        cx.notify();
    }

    /// 运行时切换 Minimap（设置页开关）。
    pub fn set_minimap(&mut self, enabled: bool, cx: &mut Context<ToolView>) {
        self.global_minimap = enabled;
        for tab in &self.tabs {
            if let Some(editor) = tab.editor.as_ref() {
                let show = enabled && editor.read(cx).document_byte_len() <= model::MINIMAP_DISABLE_CHARS;
                editor.update(cx, |state, cx| state.set_minimap(show, cx));
            }
        }
        cx.notify();
    }

    fn refresh_bracket_colorization(&mut self, cx: &mut Context<ToolView>) {
        let ids: Vec<u64> = self
            .tabs
            .iter()
            .filter(|tab| tab.editor.is_some())
            .map(|tab| tab.id)
            .collect();
        for id in ids {
            self.refresh_tab_bracket_colors(id, cx);
        }
    }

    /// 把分析缓存中的诊断换算为字节范围并注入编辑器组件（用于下划线与概览标记）。
    fn refresh_tab_diagnostics(&mut self, id: u64, cx: &mut Context<ToolView>) {
        let Some(tab) = self.tab(id) else {
            return;
        };
        let Some(editor) = tab.editor.clone() else {
            return;
        };
        let diagnostics = tab.cached_diagnostics(&editor, cx);
        let content = tab.content(cx);
        let language = tab.language.clone();
        let converted = editor_diagnostics(&content, &diagnostics);
        let semantic = editor_semantic_tokens(&content, &language);
        let unicode = editor_unicode_highlights(&content);
        editor.update(cx, |state, cx| {
            if state.diagnostics() != converted.as_slice() {
                state.set_diagnostics(converted, cx);
            }
            if state.semantic_tokens() != semantic.as_slice() {
                state.set_semantic_tokens(semantic, cx);
            }
            if state.unicode_highlights() != unicode.as_slice() {
                state.set_unicode_highlights(unicode, cx);
            }
        });
    }

    /// 按当前文本重算某个 Tab 的括号配对着色装饰集合；大文档交给后台去抖分析。
    fn refresh_tab_bracket_colors(&mut self, id: u64, cx: &mut Context<ToolView>) {
        let large_document = self
            .tab(id)
            .and_then(|tab| tab.editor.as_ref())
            .is_some_and(|editor| editor.read(cx).document_byte_len() > ASYNC_ANALYSIS_BYTES);
        if large_document {
            self.schedule_analysis(id, cx);
            return;
        }
        self.refresh_tab_diagnostics(id, cx);
        let Some(tab) = self.tab(id) else {
            return;
        };
        let Some(editor) = tab.editor.clone() else {
            return;
        };
        let enabled = self.global_bracket_pair_colorization;
        let collection = tab.bracket_color_decorations.clone();
        let spans = if enabled {
            let content = tab.content(cx);
            model::bracket_color_spans(&content)
        } else {
            Vec::new()
        };
        if !enabled && collection.is_none() {
            return;
        }
        let collection = if let Some(collection) = collection {
            collection
        } else {
            let collection = editor.update(cx, |state, cx| {
                state.create_decorations_collection(Vec::new(), cx)
            });
            if let Some(tab) = self.tab_mut(id) {
                tab.bracket_color_decorations = Some(collection.clone());
            }
            collection
        };
        collection.set(bracket_decorations(spans), cx);
    }

    /// 大文档：去抖后在后台重算诊断、语义/Unicode 标记与括号着色，再按版本校验回写。
    fn schedule_analysis(&mut self, id: u64, cx: &mut Context<ToolView>) {
        let Some(tab) = self.tab(id) else {
            return;
        };
        let Some(editor) = tab.editor.clone() else {
            return;
        };
        let content = tab.content(cx);
        let language = tab.language.clone();
        let version = editor.read(cx).version();
        let colorize = self.global_bracket_pair_colorization;
        let weak = cx.weak_entity();
        self.analysis_task = Some(cx.spawn(async move |_, async_cx| {
            async_cx
                .background_executor()
                .timer(std::time::Duration::from_millis(ANALYSIS_DEBOUNCE_MS))
                .await;
            let language_task = language.clone();
            let (diagnostics, converted, semantic, unicode, spans) = async_cx
                .background_spawn(async move {
                    let within_limit = content.len() <= model::EDITOR_ANALYSIS_MAX_BYTES;
                    let diagnostics = if within_limit {
                        crate::logic::lang_service::diagnostics(&content, Some(&language_task))
                    } else {
                        Vec::new()
                    };
                    let converted = if within_limit {
                        editor_diagnostics(&content, &diagnostics)
                    } else {
                        Vec::new()
                    };
                    let semantic = if within_limit {
                        editor_semantic_tokens(&content, &language_task)
                    } else {
                        Vec::new()
                    };
                    let unicode = if within_limit {
                        editor_unicode_highlights(&content)
                    } else {
                        Vec::new()
                    };
                    let spans = if colorize {
                        model::bracket_color_spans(&content)
                    } else {
                        Vec::new()
                    };
                    (diagnostics, converted, semantic, unicode, spans)
                })
                .await;
            let _ = weak.update(async_cx, |tool, cx| {
                let Some(view) = tool.text_editor_mut() else {
                    return;
                };
                let Some(tab) = view.tab(id) else {
                    return;
                };
                if tab.editor.as_ref() != Some(&editor)
                    || editor.read(cx).version() != version
                    || tab.language != language
                {
                    return;
                }
                let enabled = view.global_bracket_pair_colorization;
                let collection = tab.bracket_color_decorations.clone();
                if enabled || collection.is_some() {
                    let collection = collection.unwrap_or_else(|| {
                        let collection = editor.update(cx, |state, cx| {
                            state.create_decorations_collection(Vec::new(), cx)
                        });
                        if let Some(tab) = view.tab_mut(id) {
                            tab.bracket_color_decorations = Some(collection.clone());
                        }
                        collection
                    });
                    collection.set(bracket_decorations(spans), cx);
                }
                if let Some(tab) = view.tab_mut(id) {
                    let mut cache = tab.analysis.borrow_mut();
                    cache.diagnostics = diagnostics;
                    cache.dirty = false;
                }
                editor.update(cx, |state, cx| {
                    if state.diagnostics() != converted.as_slice() {
                        state.set_diagnostics(converted, cx);
                    }
                    if state.semantic_tokens() != semantic.as_slice() {
                        state.set_semantic_tokens(semantic, cx);
                    }
                    if state.unicode_highlights() != unicode.as_slice() {
                        state.set_unicode_highlights(unicode, cx);
                    }
                });
                cx.notify();
            });
        }));
    }

    /// 跳转到全局文本搜索命中，并把查询词写入查找栏高亮全部命中。
    ///
    /// 先切 Tab、再写查找输入与选项，最后按光标位置选中首个命中；
    /// 与 Tauri Monaco decoration 的“全部命中高亮 + 选中首个”语义一致。
    #[allow(clippy::too_many_arguments)]
    pub fn jump_to_search_match(
        &mut self,
        tab_id: u64,
        line: u64,
        query: &str,
        case_sensitive: bool,
        regex: bool,
        whole_word: bool,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(index) = self.tab_index(tab_id) else {
            return;
        };
        self.select_tab(index, window, cx);
        let Some(active_id) = self.tabs.get(index).map(|tab| tab.id) else {
            return;
        };
        self.goto_line_col(usize::try_from(line).unwrap_or(1), 1, cx);
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        editor.update(cx, |state, cx| {
            state.open_find(false, cx);
            state.set_find_options(case_sensitive, whole_word, regex, false, cx);
            state.set_find_query(query, cx);
            state.set_find_input_focused(false, cx);
        });
        self.find_visible = true;
        self.find_owner = Some(active_id);
        cx.notify();
    }


    /// 替换单个 Tab（全局搜索的「替换该文件」）；返回替换次数。
    #[allow(clippy::too_many_arguments, clippy::needless_pass_by_ref_mut)]
    pub fn replace_tab_text(
        &mut self,
        tab_id: u64,
        needle: &str,
        replacement: &str,
        case_sensitive: bool,
        regex_mode: bool,
        whole_word: bool,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) -> usize {
        if needle.is_empty() {
            return 0;
        }
        let mut pattern_text = if regex_mode {
            needle.to_string()
        } else {
            regex::escape(needle)
        };
        if whole_word {
            pattern_text = format!(r"\b(?:{pattern_text})\b");
        }
        let Ok(pattern) = regex::RegexBuilder::new(&pattern_text)
            .case_insensitive(!case_sensitive)
            .build()
        else {
            return 0;
        };
        let Some(tab) = self.tab(tab_id) else {
            return 0;
        };
        let Some(editor) = tab.editor.clone() else {
            return 0;
        };
        let content = tab.content(cx);
        let hits = pattern.find_iter(&content).count();
        if hits == 0 {
            return 0;
        }
        let next = if regex_mode {
            pattern.replace_all(&content, replacement).into_owned()
        } else {
            pattern
                .replace_all(&content, regex::NoExpand(replacement))
                .into_owned()
        };
        editor.update(cx, |state, cx| state.replace_all(next, window, cx));
        if let Some(tab) = self.tab_mut(tab_id) {
            tab.dirty = true;
        }
        self.workspace_dirty = true;
        self.status = Some(format!("{hits}"));
        cx.notify();
        hits
    }

    /// 2 秒轮询：检查所有已打开文件的 mtime，标记外部修改/删除。
    fn check_external(&mut self, cx: &mut Context<ToolView>) {
        let mut changed = false;
        for tab in &mut self.tabs {
            let Some(path) = tab.path.as_ref() else {
                continue;
            };
            match std::fs::metadata(path) {
                Ok(_) => {
                    let mtime = file_mtime_ms(path);
                    if mtime.is_some() && tab.mtime_ms.is_some() && mtime != tab.mtime_ms {
                        tab.disk_changed = true;
                        changed = true;
                    }
                    if tab.disk_deleted {
                        tab.disk_deleted = false;
                        changed = true;
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    if !tab.disk_deleted {
                        tab.disk_deleted = true;
                        changed = true;
                    }
                }
                Err(_) => {}
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// 位置历史采样（700ms 定时器调用；合并规则在 `LocationHistory`）。
    fn sample_location(&mut self, cx: &Context<ToolView>) {
        self.sync_sidebar_width(cx);
        self.record_location_at(cx, unix_now_ms());
    }

    fn record_location(&mut self, cx: &Context<ToolView>) {
        let now = unix_now_ms();
        self.record_location_at(cx, now);
    }

    fn record_location_at(&mut self, cx: &Context<ToolView>, now: u64) {
        if now.saturating_sub(self.last_sample_ms) < 200 && now != 0 {
            return;
        }
        self.last_sample_ms = now;
        let Some(tab) = self.active_tab() else {
            return;
        };
        let Some(editor) = tab.editor.as_ref() else {
            return;
        };
        let cursor = editor.read(cx).cursor_position();
        self.locations.record(LocationEntry {
            tab_id: tab.id,
            line: cursor.line as usize + 1,
            column: cursor.character as usize + 1,
            at_ms: now,
        });
    }

    fn navigate_location(&mut self, forward: bool, _window: &Window, cx: &mut Context<ToolView>) {
        let mut target = if forward {
            self.locations.go_forward()
        } else {
            self.locations.go_back()
        };
        // 目标 Tab 已关闭时丢弃该条，继续尝试下一条。
        for _ in 0..20 {
            let Some(entry) = target.clone() else {
                return;
            };
            let Some(index) = self.tab_index(entry.tab_id) else {
                target = if forward {
                    self.locations.go_forward()
                } else {
                    self.locations.go_back()
                };
                continue;
            };
            self.active = index;
            let Some(tab) = self.tabs.get(index) else {
                return;
            };
            let Some(editor) = tab.editor.clone() else {
                return;
            };
            let content = tab.content(cx);
            let offset = line_column_to_offset(&content, entry.line, entry.column);
            let line_height = editor.read(cx).line_height().map_or(20., f32::from);
            editor.update(cx, |state, cx| {
                state.set_selected_range(offset..offset, cx);
                state.set_scroll_y_f64(
                    f64::from(u32::try_from(entry.line.saturating_sub(1)).unwrap_or(0))
                        * f64::from(line_height),
                    cx,
                );
            });
            self.workspace_dirty = true;
            cx.notify();
            return;
        }
    }

    /// 拖动分隔条后把宽度写回状态（2 秒节流，避免拖动中频繁 notify）。
    fn sync_sidebar_width(&mut self, cx: &gpui::App) {
        let sizes = self.resizable.read(cx).sizes();
        if let Some(width) = sizes.first() {
            let width: f32 = (*width).into();
            if self.sidebar_visible && (width - self.sidebar_width).abs() > 1. {
                self.sidebar_width = width.clamp(180., 1200.);
                self.workspace_dirty = true;
            }
        }
    }

    /// 打开当前文件的历史版本列表。
    pub fn open_history(&mut self, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let Some(path) = tab.path.clone() else {
            return;
        };
        self.history_tab_id = Some(tab.id);
        self.history_items = history_store()
            .list_snapshots(&path.to_string_lossy())
            .into_iter()
            .map(|item| (item.id, item.saved_at_ms, item.original_bytes))
            .collect();
        self.picker = Some(Picker::History);
        self.history_clear_confirm = false;
        cx.notify();
    }

    pub(super) fn close_picker(&mut self, cx: &mut Context<ToolView>) {
        self.picker = None;
        self.picker_input = None;
        self.picker_sub = None;
        self.history_clear_confirm = false;
        cx.notify();
    }

    /// 把某个历史版本读回编辑器（仅改内存草稿，需用户再保存）。
    pub(super) fn restore_history(
        &mut self,
        snapshot_id: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(tab_id) = self.history_tab_id else {
            return;
        };
        let Some(tab) = self.tab(tab_id) else {
            return;
        };
        let Some(path) = tab.path.clone() else {
            return;
        };
        let bytes = match history_store().read_snapshot(&path.to_string_lossy(), snapshot_id) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.history_load_error",
                    &[("message", &error.to_string())],
                ));
                cx.notify();
                return;
            }
        };
        let text = String::from_utf8_lossy(&bytes).into_owned();
        let Some(editor) = tab.editor.clone() else {
            return;
        };
        editor.update(cx, |state, cx| state.replace_all(text, window, cx));
        if let Some(tab) = self.tab_mut(tab_id) {
            tab.dirty = true;
        }
        let index = self.tab_index(tab_id).unwrap_or(self.active);
        self.active = index;
        self.picker = None;
        self.status = Some(
            i18n::t(i18n::current(), "tools.text_editor.history_restore").to_string(),
        );
        self.error = None;
        self.workspace_dirty = true;
        self.sync_find_after_switch(cx);
        cx.notify();
    }

    /// 清空当前文件的历史版本。
    pub(super) fn clear_history(&mut self, cx: &mut Context<ToolView>) {
        let Some(tab_id) = self.history_tab_id else {
            return;
        };
        let Some(tab) = self.tab(tab_id) else {
            return;
        };
        let Some(path) = tab.path.clone() else {
            return;
        };
        if history_store()
            .clear_snapshots(&path.to_string_lossy())
            .is_ok()
        {
            self.history_items.clear();
            self.history_clear_confirm = false;
            self.status =
                Some(i18n::t(i18n::current(), "tools.text_editor.history_cleared").to_string());
        }
        cx.notify();
    }

    /// 左栏 Ctrl+点击：多选 / 取消多选（最多 2 个）。
    pub(super) fn toggle_compare_selection(
        &mut self,
        id: u64,
        window: &Window,
        cx: &mut Context<ToolView>,
    ) {
        if let Some(index) = self.tab_index(id) {
            self.active = index;
            self.active_compare = None;
            self.compare_diff = None;
        }
        if let Some(pos) = self.compare_selected.iter().position(|selected| *selected == id) {
            self.compare_selected.remove(pos);
        } else if self.compare_selected.len() >= 2 {
            self.status = Some(
                i18n::t(i18n::current(), "tools.text_editor.err_max_two_compare").to_string(),
            );
        } else {
            self.compare_selected.push(id);
        }
        self.workspace_dirty = true;
        let _ = window;
        cx.notify();
    }

    /// 用左栏当前多选（必须恰好 2 个）建立对比并展示。
    fn create_compare_from_selection(&mut self, cx: &mut Context<ToolView>) {
        if self.compare_selected.len() != 2 {
            self.status = Some(
                i18n::t(i18n::current(), "tools.text_editor.err_only_two_compare").to_string(),
            );
            cx.notify();
            return;
        }
        let left = self.compare_selected[0];
        let right = self.compare_selected[1];
        if self.tab(left).is_none() || self.tab(right).is_none() {
            self.compare_selected.clear();
            return;
        }
        let id = self.next_compare_id;
        self.next_compare_id += 1;
        self.compares.push(ComparePair { id, left, right });
        self.active_compare = Some(id);
        self.compare_selected.clear();
        self.recompute_compare(cx);
        cx.notify();
    }

    fn compare_ids(&self, id: u64) -> Option<(u64, u64)> {
        self.compares
            .iter()
            .find(|pair| pair.id == id)
            .map(|pair| (pair.left, pair.right))
    }

    pub(super) fn activate_compare(&mut self, id: u64, cx: &mut Context<ToolView>) {
        if self.compare_ids(id).is_some() {
            self.active_compare = Some(id);
            self.recompute_compare(cx);
            cx.notify();
        }
    }

    pub(super) fn close_compare(&mut self, id: u64, cx: &mut Context<ToolView>) {
        self.compares.retain(|pair| pair.id != id);
        if self.active_compare == Some(id) {
            self.active_compare = None;
            self.compare_diff = None;
        }
        cx.notify();
    }

    /// 重算当前对比：两侧内容超过 2MB 时跳过并提示。
    fn recompute_compare(&mut self, cx: &Context<ToolView>) {
        let Some(id) = self.active_compare else {
            return;
        };
        let Some((left_id, right_id)) = self.compare_ids(id) else {
            self.compare_diff = None;
            return;
        };
        let (Some(left), Some(right)) = (self.tab(left_id), self.tab(right_id)) else {
            self.compare_diff = None;
            return;
        };
        if left.is_large() || right.is_large() {
            self.compare_diff = None;
            self.status = Some(
                i18n::t(i18n::current(), "tools.text_editor.err_file_too_large_compare")
                    .to_string(),
            );
            return;
        }
        let left_content = left.content(cx);
        let right_content = right.content(cx);
        if left_content.len() > MAX_COMPARE_BYTES || right_content.len() > MAX_COMPARE_BYTES {
            self.compare_diff = None;
            self.status = Some(
                i18n::t(i18n::current(), "tools.text_compare.degraded_badge").to_string(),
            );
            return;
        }
        self.compare_diff = Some(compute_diff(
            &left_content,
            &right_content,
            self.compare_options,
        ));
    }

    pub(super) fn toggle_compare_option(
        &mut self,
        which: u8,
        cx: &mut Context<ToolView>,
    ) {
        match which {
            0 => self.compare_options.ignore_whitespace = !self.compare_options.ignore_whitespace,
            1 => self.compare_options.ignore_case = !self.compare_options.ignore_case,
            _ => self.compare_options.ignore_eol = !self.compare_options.ignore_eol,
        }
        self.recompute_compare(cx);
        cx.notify();
    }

    pub(super) fn swap_compare(&mut self, cx: &mut Context<ToolView>) {
        let Some(id) = self.active_compare else {
            return;
        };
        if let Some(pair) = self.compares.iter_mut().find(|pair| pair.id == id) {
            std::mem::swap(&mut pair.left, &mut pair.right);
        }
        self.recompute_compare(cx);
        cx.notify();
    }

    pub(super) fn export_compare_patch(&mut self, cx: &mut Context<ToolView>) {
        let Some(diff) = self.compare_diff.as_ref() else {
            self.status = Some(
                i18n::t(i18n::current(), "tools.text_compare.patch_empty_toast").to_string(),
            );
            cx.notify();
            return;
        };
        let Some(id) = self.active_compare else {
            return;
        };
        let Some((left_id, right_id)) = self.compare_ids(id) else {
            return;
        };
        let left_title = self
            .tab(left_id)
            .map_or_else(String::new, |tab| tab.title.clone());
        let right_title = self
            .tab(right_id)
            .map_or_else(String::new, |tab| tab.title.clone());
        let suggested = format!("{left_title}-{right_title}.patch");
        let Some(path) = rfd::FileDialog::new()
            .set_file_name(suggested)
            .save_file()
        else {
            return;
        };
        let patch_text = diff.patch.clone();
        self.status = match std::fs::write(&path, patch_text) {
            Ok(()) => Some(i18n::t_with(
                i18n::current(),
                "tools.text_editor.toast_patch_saved",
                &[("name", &file_name_of(&path))],
            )),
            Err(error) => Some(error.to_string()),
        };
        cx.notify();
    }

    /// 把一段内容作为未命名 Tab 打开（历史版本 / 磁盘快照对比用）。
    fn push_snapshot_tab(
        &mut self,
        title: String,
        content: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) -> u64 {
        let id = self.alloc_id();
        let editor = Self::build_editor(
            &content,
            "plaintext",
            true,
            self.global_indent,
            self.global_indent_guides,
            self.global_minimap && content.len() <= model::MINIMAP_DISABLE_CHARS,
            self.global_sticky_scroll,
            self.global_hover,
            self.edit_stack.clone(),
            window,
            cx,
        );
        let sub = Self::subscribe_editor(&editor, id, cx);
        let last_undo_content = editor.read(cx).value();
        let last_undo_selection = Some(editor.read(cx).primary_selection());
        self.tabs.push(EditorTab {
            id,
            path: None,
            title: title.clone(),
            auto_title: Some(title),
            language: "plaintext".to_string(),
            language_auto: true,
            saved_text: content,
            dirty: false,
            mtime_ms: None,
            disk_changed: false,
            disk_deleted: false,
            pinned: false,
            word_wrap: true,
            indent_override: None,
            encoding: "utf-8".to_string(),
            large_file: None,
            editor: Some(editor),
            bracket_decorations: None,
            bracket_color_decorations: None,
            analysis: RefCell::new(AnalysisCache::default()),
            md_view_mode: MarkdownViewMode::Edit,
            md_blocks_cache: RefCell::new(None),
            last_undo_content,
            last_undo_selection,
            _sub: Some(sub),
        });
        self.refresh_tab_bracket_colors(id, cx);
        self.active = self.tabs.len() - 1;
        self.active_compare = None;
        self.compare_diff = None;
        id
    }

    /// 历史版本「对比当前」：快照作为右侧未命名 Tab，与原 Tab 建立对比。
    pub(super) fn compare_history_snapshot(
        &mut self,
        snapshot_id: &str,
        snapshot_label: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(tab_id) = self.history_tab_id else {
            return;
        };
        let Some(tab) = self.tab(tab_id) else {
            return;
        };
        let Some(path) = tab.path.clone() else {
            return;
        };
        let bytes = match history_store().read_snapshot(&path.to_string_lossy(), snapshot_id) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.history_load_error",
                    &[("message", &error.to_string())],
                ));
                cx.notify();
                return;
            }
        };
        let content = String::from_utf8_lossy(&bytes).into_owned();
        let title = i18n::t_with(
            i18n::current(),
            "tools.text_editor.history_snapshot_title",
            &[("name", &tab.title), ("time", snapshot_label)],
        );
        let snapshot_tab = self.push_snapshot_tab(title, content, window, cx);
        let id = self.next_compare_id;
        self.next_compare_id += 1;
        self.compares.push(ComparePair {
            id,
            left: tab_id,
            right: snapshot_tab,
        });
        self.active_compare = Some(id);
        self.picker = None;
        self.picker_input = None;
        self.picker_sub = None;
        self.recompute_compare(cx);
        cx.notify();
    }

    /// 外部修改冲突「对比」：磁盘内容作为右侧快照 Tab，与当前 Tab 建立对比。
    pub(super) fn compare_conflict(
        &mut self,
        tab_id: u64,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(tab) = self.tab(tab_id) else {
            return;
        };
        let Some(path) = tab.path.clone() else {
            return;
        };
        let encoding = tab.encoding.clone();
        let title = tab.title.clone();
        match std::fs::read(&path) {
            Ok(bytes) => {
                let content = decode_text(&bytes, &encoding);
                let snapshot_title = i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.modified_disk_copy",
                    &[("name", &title)],
                );
                let snapshot_tab =
                    self.push_snapshot_tab(snapshot_title, content, window, cx);
                let id = self.next_compare_id;
                self.next_compare_id += 1;
                self.compares.push(ComparePair {
                    id,
                    left: tab_id,
                    right: snapshot_tab,
                });
                self.active_compare = Some(id);
                self.picker = None;
                self.recompute_compare(cx);
            }
            Err(error) => {
                self.error = Some(error.to_string());
            }
        }
        cx.notify();
    }

    pub(super) fn compare_titles(&self, id: u64) -> (String, String) {
        let Some((left, right)) = self.compare_ids(id) else {
            return (String::new(), String::new());
        };
        (
            self.tab(left)
                .map_or_else(String::new, |tab| tab.title.clone()),
            self.tab(right)
                .map_or_else(String::new, |tab| tab.title.clone()),
        )
    }

    fn dismiss_overlay(&mut self, window: &mut Window, cx: &mut Context<ToolView>) -> bool {
        if self.picker.is_some() {
            self.close_picker(cx);
            self.focus_active_editor(window, cx);
            return true;
        }
        if self.pending_close.is_some() {
            self.pending_close = None;
            cx.notify();
            return true;
        }
        if self
            .active_editor()
            .is_some_and(|editor| editor.read(cx).find_snapshot().open)
        {
            self.close_find(cx);
            return true;
        }
        false
    }

    /// 恢复工作区（`data_dir/editor-workspace.json`）。
    fn restore_workspace(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let path = workspace_path();
        let Ok(raw) = std::fs::read_to_string(&path) else {
            return;
        };
        let Ok(state) = serde_json::from_str::<WorkspaceFile>(&raw) else {
            return;
        };
        let mut view_states = state
            .view_states
            .clone()
            .map(|raw| qraft_editor::ViewStates::from_memento(&raw));
        self.sidebar_visible = state.sidebar_visible;
        if state.sidebar_width >= 180. {
            self.sidebar_width = state.sidebar_width.clamp(180., 1200.);
        }
        let mut folders = state.folders;
        if folders.is_empty()
            && let Some(folder) = state.folder
        {
            folders.push(folder);
        }
        for folder in folders {
            let path = PathBuf::from(folder);
            if path.is_dir() {
                self.folder_tree.add_root(&path);
            }
        }
        self.folder_tree
            .restore_expanded(state.expanded_dirs.into_iter().map(PathBuf::from));
        if state.tabs.is_empty() {
            return;
        }
        let mut seen_paths = std::collections::HashSet::new();
        let mut active_index = state.active;
        for (saved_index, saved) in state.tabs.into_iter().enumerate() {
            let file_path = saved.path.map(PathBuf::from);
            let resource = file_path.as_ref().map_or_else(
                || format!("untitled:{}", saved.title.clone().unwrap_or_default()),
                |path| path.to_string_lossy().into_owned(),
            );
            let memento_view_state = view_states
                .as_mut()
                .and_then(|states| states.load(&resource))
                .and_then(|value| serde_json::from_value::<WorkspaceViewState>(value).ok());
            if let Some(path) = &file_path
                && !seen_paths.insert(path.clone())
            {
                if saved_index < active_index {
                    active_index = active_index.saturating_sub(1);
                }
                continue;
            }
            if saved.large_file {
                let Some(path) = file_path else {
                    continue;
                };
                let title = saved.title.unwrap_or_else(|| file_name_of(&path));
                self.open_large_tab(path, title, window, cx);
                continue;
            }
            let (disk_text, mtime_ms, disk_deleted) = file_path.as_ref().map_or_else(
                || (String::new(), None, false),
                |path| {
                    std::fs::read(path).map_or_else(
                        |_| (String::new(), None, true),
                        |bytes| {
                            let encoding = saved
                                .encoding
                                .clone()
                                .filter(|encoding| {
                                    qraft_runtime::media::text_encoding::is_supported_encoding(
                                        encoding,
                                    )
                                })
                                .unwrap_or_else(|| detect_encoding(&bytes).to_string());
                            (decode_text(&bytes, &encoding), file_mtime_ms(path), false)
                        },
                    )
                },
            );
            let content = if saved.draft.is_empty() {
                disk_text.clone()
            } else {
                saved.draft
            };
            let title = saved.title.unwrap_or_else(|| {
                file_path
                    .as_ref()
                    .map_or_else(|| "untitled".to_string(), |path| file_name_of(path))
            });
            let auto_title = saved.auto_title;
            let language = saved.language.unwrap_or_else(|| {
                file_path
                    .as_deref()
                    .map_or_else(|| "plaintext".to_string(), |path| infer_language_from_path(path).to_string())
            });
            let id = self.alloc_id();
            let indent = saved.indent.unwrap_or(self.global_indent);
            let word_wrap = saved.word_wrap.unwrap_or(true);
            let editor = Self::build_editor(
                &content,
                &language,
                word_wrap,
                indent,
                self.global_indent_guides,
                self.global_minimap && content.len() <= model::MINIMAP_DISABLE_CHARS,
                self.global_sticky_scroll,
                self.global_hover,
                self.edit_stack.clone(),
                window,
                cx,
            );
            let sub = Self::subscribe_editor(&editor, id, cx);
        let last_undo_content = editor.read(cx).value();
        let last_undo_selection = Some(editor.read(cx).primary_selection());
            if let Some(view_state) = memento_view_state.as_ref().or(saved.view_state.as_ref()) {
                let anchor = qraft_editor::Position::new(
                    usize::try_from(view_state.anchor_line).unwrap_or(usize::MAX),
                    usize::try_from(view_state.anchor_column).unwrap_or(usize::MAX),
                );
                let head = qraft_editor::Position::new(
                    usize::try_from(view_state.head_line).unwrap_or(usize::MAX),
                    usize::try_from(view_state.head_column).unwrap_or(usize::MAX),
                );
                let folds: Vec<(usize, usize)> = view_state
                    .folds
                    .iter()
                    .map(|fold| (fold.start as usize, fold.end as usize))
                    .collect();
                editor.update(cx, |state, cx| {
                    state.set_selection_raw(
                        qraft_editor::Selection { anchor, head },
                        cx,
                    );
                    if !folds.is_empty() {
                        state.set_collapsed_folds(&folds, cx);
                    }
                    if view_state.scroll_top.is_finite() {
                        state.set_scroll_y_f64(view_state.scroll_top.max(0.0), cx);
                    }
                });
            }
            self.tabs.push(EditorTab {
                id,
                path: file_path,
                title,
                auto_title,
                language,
                language_auto: saved.language_auto,
                saved_text: disk_text,
                dirty: saved.dirty,
                mtime_ms,
                disk_changed: false,
                disk_deleted,
                pinned: saved.pinned,
                word_wrap,
                indent_override: saved.indent,
                encoding: saved.encoding.unwrap_or_else(|| "utf-8".to_string()),
                large_file: None,
                editor: Some(editor),
                bracket_decorations: None,
            bracket_color_decorations: None,
            analysis: RefCell::new(AnalysisCache::default()),
            md_view_mode: MarkdownViewMode::Edit,
            md_blocks_cache: RefCell::new(None),
                last_undo_content,
                last_undo_selection,
                _sub: Some(sub),
            });
        }
        self.active = active_index.min(self.tabs.len().saturating_sub(1));
        for index in 0..self.tabs.len() {
            let id = self.tabs[index].id;
            self.refresh_tab_language(id, cx);
            self.refresh_tab_bracket_colors(id, cx);
        }
    }

    /// 原子写工作区；活跃 Tab 用编辑器实时内容，其余同样直接读取（每 Tab 独立编辑器）。
    fn persist_workspace(&mut self, cx: &gpui::App) {
        let mut tabs = Vec::with_capacity(self.tabs.len());
        let mut view_states = qraft_editor::ViewStates::default();
        for tab in &self.tabs {
            let content: String = tab.content(cx).chars().take(WORKSPACE_MAX_CHARS).collect();
            let view_state = tab.editor.as_ref().map(|editor| {
                let state = editor.read(cx);
                let selection = state.primary_selection();
                WorkspaceViewState {
                    anchor_line: u32::try_from(selection.anchor.line).unwrap_or(u32::MAX),
                    anchor_column: u32::try_from(selection.anchor.column).unwrap_or(u32::MAX),
                    head_line: u32::try_from(selection.head.line).unwrap_or(u32::MAX),
                    head_column: u32::try_from(selection.head.column).unwrap_or(u32::MAX),
                    scroll_top: (-state.scroll_y_f64()).max(0.0),
                    folds: state
                        .collapsed_folds()
                        .into_iter()
                        .filter_map(|(start, end)| {
                            Some(WorkspaceFold {
                                start: u32::try_from(start).ok()?,
                                end: u32::try_from(end).ok()?,
                            })
                        })
                        .collect(),
                }
            });
            if let Some(view_state) = &view_state {
                let resource = tab.path.as_ref().map_or_else(
                    || format!("untitled:{}", tab.title),
                    |path| path.to_string_lossy().into_owned(),
                );
                if let Ok(value) = serde_json::to_value(view_state) {
                    view_states.save(&resource, value);
                }
            }
            tabs.push(WorkspaceTab {
                path: tab.path.as_ref().map(|path| path.to_string_lossy().into_owned()),
                draft: content,
                dirty: tab.dirty,
                title: Some(tab.title.clone()),
                auto_title: tab.auto_title.clone(),
                pinned: tab.pinned,
                language: Some(tab.language.clone()),
                language_auto: tab.language_auto,
                word_wrap: Some(tab.word_wrap),
                indent: tab.indent_override,
                encoding: Some(tab.encoding.clone()),
                large_file: tab.is_large(),
                view_state,
            });
        }
        let state = WorkspaceFile {
            tabs,
            active: self.active,
            folder: None,
            folders: self
                .folder_tree
                .roots()
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect(),
            expanded_dirs: self
                .folder_tree
                .expanded_dirs()
                .iter()
                .map(|path| path.to_string_lossy().into_owned())
                .collect(),
            sidebar_visible: self.sidebar_visible,
            sidebar_width: self.sidebar_width,
            view_states: Some(view_states.to_memento()),
        };
        let Ok(json) = serde_json::to_vec_pretty(&state) else {
            return;
        };
        let path = workspace_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
        self.workspace_dirty = false;
    }

    /// 应用编码快捷选择（仅切换，等待下次保存）。
    fn set_encoding(&mut self, encoding: String, cx: &mut Context<ToolView>) {
        if let Some(tab) = self.active_tab_mut() {
            tab.encoding = encoding;
            self.workspace_dirty = true;
        }
        self.picker = None;
        cx.notify();
    }

    /// 应用 EOL 切换（转换内容并标脏）。
    fn set_eol(&mut self, target: Eol, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let content = tab.content(cx);
        let next = convert_eol(&content, target);
        if next != content {
            if let Some(editor) = tab.editor.clone() {
                editor.update(cx, |state, cx| state.replace_all(next, window, cx));
            }
            if let Some(tab) = self.active_tab_mut() {
                tab.dirty = true;
            }
            self.workspace_dirty = true;
        }
        self.picker = None;
        cx.notify();
    }

    /// 应用每 Tab 缩进覆盖。
    fn set_indent(&mut self, style: Option<IndentStyle>, _window: &Window, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let indent = style.unwrap_or(self.global_indent);
        if let Some(editor) = tab.editor.clone() {
            editor.update(cx, |state, cx| {
                state.set_tab_size(
                    TabSize {
                        tab_size: indent.tab_size,
                        hard_tabs: !indent.insert_spaces,
                    },
                    cx,
                );
            });
        }
        if let Some(tab) = self.active_tab_mut() {
            tab.indent_override = style;
        }
        self.workspace_dirty = true;
        self.picker = None;
        cx.notify();
    }

    /// 缩进转换（重写内容并标脏）。
    fn convert_indent(&mut self, to_spaces: bool, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let width = tab
            .indent_override
            .unwrap_or(self.global_indent)
            .tab_size;
        let content = tab.content(cx);
        let next = if to_spaces {
            convert_indent_to_spaces(&content, width)
        } else {
            convert_indent_to_tabs(&content, width)
        };
        self.apply_content_rewrite(next, window, cx);
    }

    fn trim_trailing(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let content = self.active_content(cx);
        self.apply_content_rewrite(trim_trailing_whitespace(&content), window, cx);
    }

    fn apply_content_rewrite(
        &mut self,
        next: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        if next == tab.content(cx) {
            self.picker = None;
            return;
        }
        if let Some(editor) = tab.editor.clone() {
            editor.update(cx, |state, cx| state.replace_all(next, window, cx));
        }
        if let Some(tab) = self.active_tab_mut() {
            tab.dirty = true;
        }
        self.workspace_dirty = true;
        self.picker = None;
        cx.notify();
    }

    /// 应用语言选择；`None` 表示恢复自动检测。
    fn set_language(&mut self, language: Option<&str>, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        let id = tab.id;
        let chosen = if let Some(language) = language {
            language.to_string()
        } else {
            tab.path.as_deref().map_or_else(
                || {
                    model::detect_language_from_content(&tab.content(cx))
                        .unwrap_or("plaintext")
                        .to_string()
                },
                |path| infer_language_from_path(path).to_string(),
            )
        };
        let Some(editor) = tab.editor.clone() else {
            return;
        };
        let hover = self.global_hover;
        editor.update(cx, |state, cx| {
            state.set_highlighter(highlight_language(&chosen), cx);
            completion::install(state, &chosen, hover);
        });
        if let Some(tab) = self.tab_mut(id) {
            tab.language = chosen;
            tab.language_auto = language.is_none();
            tab.analysis.get_mut().dirty = true;
        }
        self.refresh_tab_diagnostics(id, cx);
        self.workspace_dirty = true;
        self.picker = None;
        cx.notify();
    }

    /// F2 重命名符号：打开预填原名的输入浮层；非标识符位置给出状态提示。
    pub(super) fn begin_rename_symbol(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(tab) = self.active_tab() else {
            return;
        };
        if tab.is_large() {
            return;
        }
        let language = tab.language.clone();
        let Some(editor) = tab.editor.clone() else {
            return;
        };
        let (content, cursor) = {
            let state = editor.read(cx);
            (state.value(), state.cursor())
        };
        if let Some(plan) =
            crate::logic::lang_service::rename_plan(&content, cursor, Some(&language))
        {
            let original = plan.name;
            self.open_input_picker(
                Picker::RenameSymbol {
                    original: original.clone(),
                    occurrences: plan.occurrences,
                },
                &original,
                window,
                cx,
            );
        } else {
            self.status = Some(
                i18n::t(i18n::current(), "tools.text_editor.rename_symbol_unavailable")
                    .to_string(),
            );
            cx.notify();
        }
    }

    /// F12 转到定义：命中标识符声明时选中定义名并滚动到声明行。
    pub(super) fn goto_definition(&mut self, cx: &mut Context<ToolView>) -> bool {
        let Some(tab) = self.active_tab() else {
            return false;
        };
        if tab.is_large() {
            return false;
        }
        let language = tab.language.clone();
        let content = tab.content(cx);
        let Some(editor) = tab.editor.clone() else {
            return false;
        };
        let offset = editor.read(cx).selected_range().start;
        let Some(definition) =
            crate::logic::lang_service::definition_for(&content, offset, Some(&language))
        else {
            self.status = Some(if matches!(i18n::current(), Lang::EnUs) {
                "No definition found".to_string()
            } else {
                "未找到定义".to_string()
            });
            cx.notify();
            return false;
        };
        let start = line_column_to_offset(&content, definition.line, definition.column);
        let end = (start + definition.name.len()).min(content.len());
        let line_height = editor.read(cx).line_height().map_or(20., f32::from);
        editor.update(cx, |state, cx| {
            state.set_selected_range(start..end, cx);
            state.set_scroll_y_f64(
                f64::from(u32::try_from(definition.line.saturating_sub(1)).unwrap_or(0))
                    * f64::from(line_height),
                cx,
            );
        });
        self.status = Some(format!(
            "{} · {}:{}",
            definition.name, definition.line, definition.column
        ));
        self.picker = None;
        cx.notify();
        true
    }

    /// 跳转到行/列（1-based）。
    fn goto_line_col(&mut self, line: usize, column: usize, cx: &mut Context<ToolView>) {
        let content = self.active_content(cx);
        let offset = line_column_to_offset(&content, line, column);
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        let line_height = editor.read(cx).line_height().map_or(20., f32::from);
        editor.update(cx, |state, cx| {
            state.set_selected_range(offset..offset, cx);
            state.set_scroll_y_f64(
                f64::from(u32::try_from(line.saturating_sub(1)).unwrap_or(0))
                    * f64::from(line_height),
                cx,
            );
        });
        self.picker = None;
        cx.notify();
    }

    /// 确认当前输入型浮层（Enter）。
    fn confirm_picker(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let value = self
            .picker_input
            .as_ref()
            .map(|input| input.read(cx).value().to_string())
            .unwrap_or_default();
        let Some(picker) = self.picker.take() else {
            return;
        };
        match picker {
            Picker::ForceOpen { path, .. } => {
                self.open_path_forced(path, window, cx);
            }
            Picker::Goto => {
                if let Some((line, column)) = parse_goto(&value) {
                    self.goto_line_col(line, column, cx);
                } else {
                    self.status = Some(
                        i18n::t(
                            i18n::current(),
                            "chrome.code_editor.quick_pick_goto_invalid",
                        )
                        .to_string(),
                    );
                    self.picker = Some(Picker::Goto);
                    cx.notify();
                }
            }
            Picker::LargeGoto => {
                if let Ok(line) = value.trim().parse::<u64>() {
                    self.jump_large_to_line(line, cx);
                    self.picker = None;
                    self.picker_input = None;
                    self.picker_sub = None;
                } else {
                    self.status = Some(
                        i18n::t(
                            i18n::current(),
                            "chrome.code_editor.quick_pick_goto_invalid",
                        )
                        .to_string(),
                    );
                    self.picker = Some(Picker::LargeGoto);
                    cx.notify();
                }
            }
            Picker::RenameTab { tab_id } => {
                if let Some(tab) = self.tab_mut(tab_id) {
                    let name = value.trim();
                    if !name.is_empty() {
                        tab.title = name.to_string();
                        tab.auto_title = None;
                        self.workspace_dirty = true;
                    }
                }
                self.picker = None;
                self.picker_input = None;
                cx.notify();
            }
            Picker::RenameSymbol {
                original,
                occurrences,
            } => {
                let new_name = value.trim().to_string();
                let language = self
                    .active_tab()
                    .map(|tab| tab.language.clone())
                    .unwrap_or_default();
                let valid = new_name != original
                    && crate::logic::lang_service::valid_identifier(&new_name, Some(&language));
                if !valid {
                    self.status = Some(
                        i18n::t(i18n::current(), "tools.text_editor.rename_symbol_invalid")
                            .to_string(),
                    );
                    self.picker = Some(Picker::RenameSymbol {
                        original,
                        occurrences,
                    });
                    cx.notify();
                    return;
                }
                let Some(editor) = self.active_tab().and_then(|tab| tab.editor.clone()) else {
                    self.picker = None;
                    self.picker_input = None;
                    self.picker_sub = None;
                    return;
                };
                let count = occurrences.len().to_string();
                let changed = editor.update(cx, |state, cx| {
                    state.replace_byte_ranges(&occurrences, &new_name, cx)
                });
                if changed {
                    self.status = Some(i18n::t_with(
                        i18n::current(),
                        "tools.text_editor.rename_symbol_done",
                        &[("name", &new_name), ("count", &count)],
                    ));
                }
                self.picker = None;
                self.picker_input = None;
                self.picker_sub = None;
                cx.notify();
            }
            Picker::CreateEntry { parent, is_dir } => {
                match tree::create_entry(&self.folder_tree, &parent, &value, is_dir) {
                    Ok(path) => {
                        self.push_file_undo(
                            tree::FileOp::Create {
                                path: path.clone(),
                                is_dir,
                            },
                            cx,
                        );
                        self.folder_tree.expand(&parent);
                        self.folder_tree.prune();
                        self.folder_tree.refresh();
                        self.status = Some(i18n::t_with(
                            i18n::current(),
                            if is_dir {
                                "tools.text_editor.tree_created_folder"
                            } else {
                                "tools.text_editor.tree_created_file"
                            },
                            &[("name", &file_name_of(&path))],
                        ));
                        self.workspace_dirty = true;
                    }
                    Err(error) => {
                        self.error = Some(tree_error_message(&error, "create"));
                    }
                }
                self.picker = None;
                self.picker_input = None;
                cx.notify();
            }
            Picker::RenameEntry { path, name, is_dir } => {
                match tree::rename_entry(&self.folder_tree, &path, &value) {
                    Ok(new_path) => {
                        self.push_file_undo(
                            tree::FileOp::Rename {
                                old: path.clone(),
                                new: new_path.clone(),
                            },
                            cx,
                        );
                        self.retarget_tab_paths(&path, &new_path);
                        self.folder_tree.prune();
                        self.folder_tree.refresh();
                        self.status = Some(i18n::t_with(
                            i18n::current(),
                            "tools.text_editor.tree_renamed",
                            &[("name", &file_name_of(&new_path))],
                        ));
                        self.workspace_dirty = true;
                    }
                    Err(error) => {
                        self.error = Some(tree_error_message(&error, "rename"));
                    }
                }
                let _ = (name, is_dir);
                self.picker = None;
                self.picker_input = None;
                cx.notify();
            }
            Picker::Language => {
                let query = value.trim().to_lowercase();
                let language = if query.is_empty() || query == "auto" {
                    None
                } else {
                    model::LANGUAGES
                        .iter()
                        .find(|spec| {
                            spec.id.to_lowercase() == query
                                || spec.label.to_lowercase() == query
                                || spec.label.to_lowercase().contains(&query)
                        })
                        .map(|spec| spec.id)
                };
                self.set_language(language, cx);
            }
            Picker::ConfirmReopen { encoding } => {
                if let Some(path) = self.active_tab().and_then(|tab| tab.path.clone()) {
                    self.do_reopen_with_encoding(&path, &encoding, window, cx);
                }
            }
            other => {
                self.picker = Some(other);
            }
        }
        if self.picker.is_none() {
            self.focus_active_editor(window, cx);
        }
    }

    /// 重命名后把子树内 Tab 的路径迁移到新路径。
    fn retarget_tab_paths(&mut self, old: &Path, new: &Path) {
        for tab in &mut self.tabs {
            let Some(path) = tab.path.as_ref() else {
                continue;
            };
            if tree::is_under_dir(path, old) {
                let suffix = path.strip_prefix(old).unwrap_or_else(|_| Path::new(""));
                let next = new.join(suffix);
                tab.path = Some(next.clone());
                tab.title = file_name_of(&next);
            }
        }
    }

    /// 把文件操作登记到统一撤销栈（重命名/新建/删除）。
    fn push_file_undo(&mut self, op: tree::FileOp, cx: &mut Context<ToolView>) {
        let weak_undo = cx.weak_entity();
        let op_undo = op.clone();
        let undo: Rc<dyn Fn(&mut gpui::App) -> bool> = Rc::new(move |app| {
            weak_undo
                .update(app, |tool, cx| {
                    tool.text_editor_mut()
                        .is_some_and(|view| view.apply_file_op(&op_undo, true, cx))
                })
                .unwrap_or(false)
        });
        let weak_redo = cx.weak_entity();
        let op_redo = op;
        let redo: Rc<dyn Fn(&mut gpui::App) -> bool> = Rc::new(move |app| {
            weak_redo
                .update(app, |tool, cx| {
                    tool.text_editor_mut()
                        .is_some_and(|view| view.apply_file_op(&op_redo, false, cx))
                })
                .unwrap_or(false)
        });
        self.edit_stack.push_host(undo, redo);
    }

    /// 执行/撤销一个文件操作并刷新树与打开 Tab 的路径。
    fn apply_file_op(
        &mut self,
        op: &tree::FileOp,
        undo: bool,
        cx: &mut Context<ToolView>,
    ) -> bool {
        if let Err(error) = if undo { op.undo() } else { op.redo() } {
            self.error = Some(error);
            cx.notify();
            return false;
        }
        if let tree::FileOp::Rename { old, new } = op {
            let (from, to) = if undo { (new, old) } else { (old, new) };
            self.retarget_tab_paths(from, to);
        }
        self.folder_tree.prune();
        self.folder_tree.refresh();
        self.workspace_dirty = true;
        cx.notify();
        true
    }

    /// 确认删除文件/目录。
    fn confirm_delete_entry(&mut self, cx: &mut Context<ToolView>) {
        let Some(Picker::DeleteEntry { path, name, is_dir }) = self.picker.take() else {
            return;
        };
        let delete_snapshot = tree::delete_snapshot(&path, is_dir);
        match tree::delete_entry(&self.folder_tree, &path, is_dir) {
            Ok(()) => {
                if let Some(op) = delete_snapshot {
                    self.push_file_undo(op, cx);
                }
                if is_dir {
                    let ids: Vec<u64> = self
                        .tabs
                        .iter()
                        .filter(|tab| {
                            tab.path
                                .as_deref()
                                .is_some_and(|tab_path| tree::is_under_dir(tab_path, &path))
                        })
                        .map(|tab| tab.id)
                        .collect();
                    self.force_close_many(&ids, self.active_tab().map_or(0, |tab| tab.id), cx);
                } else {
                    let ids: Vec<u64> = self
                        .tabs
                        .iter()
                        .filter(|tab| tab.path.as_deref() == Some(path.as_path()))
                        .map(|tab| tab.id)
                        .collect();
                    self.force_close_many(&ids, self.active_tab().map_or(0, |tab| tab.id), cx);
                }
                self.folder_tree.prune();
                self.folder_tree.refresh();
                self.status = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.tree_deleted",
                    &[("name", &name)],
                ));
                self.workspace_dirty = true;
            }
            Err(error) => {
                self.error = Some(tree_error_message(&error, "delete"));
            }
        }
        cx.notify();
    }


    /// 状态栏浮层的键盘可选列表，顺序与 `pickers.rs` 的渲染顺序一致。
    fn picker_choices(&self, cx: &Context<ToolView>) -> Vec<PickerChoice> {
        let query = self.picker_input.as_ref().map_or_else(String::new, |input| {
            input.read(cx).value().trim().to_lowercase()
        });
        match self.picker.as_ref() {
            Some(Picker::Language) => {
                let mut choices = Vec::new();
                if query.is_empty() {
                    choices.push(PickerChoice::Language(None));
                }
                choices.extend(
                    model::LANGUAGES
                        .iter()
                        .filter(|spec| model::language_matches(spec, &query))
                        .map(|spec| PickerChoice::Language(Some(spec.id))),
                );
                choices
            }
            Some(Picker::Encoding { .. }) => model::ENCODINGS
                .iter()
                .map(|(id, _)| PickerChoice::Encoding((*id).to_string()))
                .collect(),
            Some(Picker::Eol) => {
                vec![PickerChoice::Eol(Eol::Lf), PickerChoice::Eol(Eol::Crlf)]
            }
            Some(Picker::Indent) => {
                let mut choices = Vec::new();
                let style = self
                    .active_tab()
                    .and_then(|tab| tab.indent_override)
                    .unwrap_or(self.global_indent);
                if self.active_tab().and_then(|tab| tab.indent_override).is_some() {
                    choices.push(PickerChoice::Indent(None));
                }
                for width in [2usize, 4, 8] {
                    choices.push(PickerChoice::Indent(Some(IndentStyle {
                        insert_spaces: true,
                        tab_size: width,
                    })));
                }
                choices.push(PickerChoice::Indent(Some(IndentStyle {
                    insert_spaces: false,
                    tab_size: style.tab_size,
                })));
                choices.push(PickerChoice::IndentDetect);
                choices.push(PickerChoice::IndentConvert(true));
                choices.push(PickerChoice::IndentConvert(false));
                choices.push(PickerChoice::IndentTrim);
                choices
            }
            _ => Vec::new(),
        }
    }

    /// 打开状态栏浮层时把键盘高亮定位到当前值。
    fn sync_picker_index(&mut self, cx: &Context<ToolView>) {
        let choices = self.picker_choices(cx);
        let target = match self.picker.as_ref() {
            Some(Picker::Language) => {
                let tab = self.active_tab();
                let language = tab.map_or("plaintext", |tab| tab.language.as_str());
                let auto = tab.is_some_and(|tab| tab.language_auto);
                Some(PickerChoice::Language(if auto {
                    None
                } else {
                    model::language_spec(language).map(|spec| spec.id)
                }))
            }
            Some(Picker::Encoding { .. }) => {
                let current = self
                    .active_tab()
                    .map_or_else(|| "utf-8".to_string(), |tab| tab.encoding.clone());
                Some(PickerChoice::Encoding(current))
            }
            Some(Picker::Eol) => Some(PickerChoice::Eol(
                self.active_tab()
                    .map_or(Eol::Lf, |tab| Eol::of(&tab.content(cx))),
            )),
            Some(Picker::Indent) => {
                let style = self
                    .active_tab()
                    .and_then(|tab| tab.indent_override)
                    .unwrap_or(self.global_indent);
                Some(PickerChoice::Indent(Some(style)))
            }
            _ => None,
        };
        self.picker_index = target
            .and_then(|target| choices.iter().position(|choice| *choice == target))
            .unwrap_or(0)
            .min(choices.len().saturating_sub(1));
        self.picker_scroll.scroll_to_item(self.picker_index);
    }

    /// 上下移动状态栏浮层的高亮项；不可导航的浮层返回 false。
    pub(super) fn move_picker_selection(
        &mut self,
        step: i8,
        cx: &mut Context<ToolView>,
    ) -> bool {
        let count = self.picker_choices(cx).len();
        if count == 0 {
            return false;
        }
        let next = if step < 0 {
            (self.picker_index + count - 1) % count
        } else {
            (self.picker_index + 1) % count
        };
        self.picker_index = next;
        self.picker_scroll.scroll_to_item(next);
        cx.notify();
        true
    }

    /// Enter：应用状态栏浮层的高亮项；返回 false 表示不是可选列表。
    fn apply_picker_selection(
        &mut self,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) -> bool {
        let choices = self.picker_choices(cx);
        let Some(choice) = choices.get(self.picker_index).cloned() else {
            return false;
        };
        match choice {
            PickerChoice::Language(language) => self.set_language(language, cx),
            PickerChoice::Encoding(encoding) => {
                let Some(Picker::Encoding { mode }) = self.picker.as_ref() else {
                    return false;
                };
                match mode {
                    EncodingMode::Change => self.set_encoding(encoding, cx),
                    EncodingMode::Reopen => self.reopen_with_encoding(encoding, window, cx),
                    EncodingMode::Save => self.save_with_encoding(encoding, window, cx),
                }
            }
            PickerChoice::Eol(eol) => self.set_eol(eol, window, cx),
            PickerChoice::Indent(style) => self.set_indent(style, window, cx),
            PickerChoice::IndentDetect => self.detect_indent_action(window, cx),
            PickerChoice::IndentConvert(to_spaces) => self.convert_indent(to_spaces, window, cx),
            PickerChoice::IndentTrim => self.trim_trailing(window, cx),
        }
        if self.picker.is_none() {
            self.focus_active_editor(window, cx);
        }
        true
    }

    /// 关闭浮层后把焦点还给当前编辑器。
    fn focus_active_editor(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        if let Some(editor) = self.active_editor() {
            editor.update(cx, |state, cx| state.focus(window, cx));
        }
    }

    /// Enter：状态栏浮层应用高亮项，其余浮层沿用原确认逻辑。
    pub(super) fn confirm_picker_key(
        &mut self,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if !self.apply_picker_selection(window, cx) {
            self.confirm_picker(window, cx);
        }
    }

    /// 打开语言选择器。
    fn open_language_picker(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.open_input_picker(Picker::Language, "", window, cx);
    }

    fn open_input_picker(
        &mut self,
        picker: Picker,
        initial: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let lang = i18n::current();
        let placeholder = picker_placeholder(&picker, lang);
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        if !initial.is_empty() {
            let initial = initial.to_string();
            input.update(cx, |state, cx| {
                state.set_value(initial, window, cx);
                state.select_all(window, cx);
            });
        }
        input.update(cx, |state, cx| state.focus(window, cx));
        let sub = cx.subscribe(&input, move |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(view) = this.text_editor_mut()
                && matches!(&view.picker, Some(Picker::Language))
            {
                view.picker_index = 0;
                view.picker_scroll.scroll_to_item(0);
            }
            cx.notify();
        });
        self.picker = Some(picker);
        self.picker_input = Some(input);
        self.picker_sub = Some(sub);
        self.sync_picker_index(cx);
        cx.notify();
    }

    fn open_encoding_picker(
        &mut self,
        mode: EncodingMode,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.picker = Some(Picker::Encoding { mode });
        self.picker_input = None;
        self.picker_sub = None;
        self.sync_picker_index(cx);
        window.focus(&self.picker_focus, cx);
        cx.notify();
    }

    fn open_indent_picker(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.picker = Some(Picker::Indent);
        self.picker_input = None;
        self.picker_sub = None;
        self.sync_picker_index(cx);
        window.focus(&self.picker_focus, cx);
        cx.notify();
    }

    fn open_eol_picker(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.picker = Some(Picker::Eol);
        self.picker_input = None;
        self.picker_sub = None;
        self.sync_picker_index(cx);
        window.focus(&self.picker_focus, cx);
        cx.notify();
    }

    fn open_goto_picker(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let cursor = self
            .active_editor()
            .map(|editor| editor.read(cx).cursor_position())
            .unwrap_or_default();
        let initial = format!("{}:{}", cursor.line.saturating_add(1), cursor.character.saturating_add(1));
        self.open_input_picker(Picker::Goto, &initial, window, cx);
    }

    fn open_rename_tab_picker(&mut self, id: u64, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(tab) = self.tab(id) else {
            return;
        };
        let title = tab.title.clone();
        self.open_input_picker(Picker::RenameTab { tab_id: id }, &title, window, cx);
    }

    fn open_create_entry(
        &mut self,
        parent: PathBuf,
        is_dir: bool,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.open_input_picker(Picker::CreateEntry { parent, is_dir }, "", window, cx);
    }

    fn open_rename_entry(
        &mut self,
        path: PathBuf,
        name: &str,
        is_dir: bool,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.open_input_picker(
            Picker::RenameEntry { path, name: name.to_string(), is_dir },
            name,
            window,
            cx,
        );
    }

    fn open_delete_entry(&mut self, path: PathBuf, name: String, is_dir: bool, cx: &mut Context<ToolView>) {
        self.picker = Some(Picker::DeleteEntry { path, name, is_dir });
        self.picker_input = None;
        self.picker_sub = None;
        cx.notify();
    }

    fn toggle_pin(&mut self, id: u64, cx: &mut Context<ToolView>) {
        if let Some(tab) = self.tab_mut(id) {
            tab.pinned = !tab.pinned;
            self.workspace_dirty = true;
        }
        cx.notify();
    }

    fn save_tab_by_id(&mut self, id: u64, window: &mut Window, cx: &mut Context<ToolView>) {
        if let Some(index) = self.tab_index(id) {
            self.active = index;
            self.save(window, cx);
        }
    }

    const fn select_tab_index(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.active = index;
            self.workspace_dirty = true;
        }
    }

    fn close_folder_root(&mut self, path: &Path, cx: &mut Context<ToolView>) {
        self.folder_tree.remove_root(path);
        self.workspace_dirty = true;
        cx.notify();
    }

    /// 编码选择器内切换「仅切换 / 重新打开 / 保存」模式。
    fn set_picker_encoding_mode(
        &mut self,
        mode: EncodingMode,
        cx: &mut Context<ToolView>,
    ) {
        self.picker = Some(Picker::Encoding { mode });
        cx.notify();
    }

    /// 从内容检测缩进并应用为当前 Tab 覆盖。
    fn detect_indent_action(&mut self, window: &Window, cx: &mut Context<ToolView>) {
        let content = self.active_content(cx);
        if let Some(style) = detect_indent(&content) {
            self.set_indent(Some(style), window, cx);
        } else {
            self.status = Some(
                i18n::t(i18n::current(), "chrome.code_editor.indent_pick_detect_none").to_string(),
            );
            self.picker = None;
            cx.notify();
        }
    }

    fn copy_path(&mut self, path: &Path, cx: &mut Context<ToolView>) {
        match arboard::Clipboard::new().and_then(|mut clipboard| {
            clipboard.set_text(path.to_string_lossy().into_owned())
        }) {
            Ok(()) => {
                self.status = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.toast_path_copied",
                    &[("path", &path.to_string_lossy())],
                ));
            }
            Err(error) => {
                self.error = Some(error.to_string());
            }
        }
        cx.notify();
    }

    fn reveal_in_explorer(&mut self, path: &Path, cx: &mut Context<ToolView>) {
        match reveal_path(path) {
            Ok(()) => {}
            Err(error) => {
                self.error = Some(error);
            }
        }
        cx.notify();
    }
}


/// 解析「行」或「行:列」。
fn parse_goto(value: &str) -> Option<(usize, usize)> {
    let value = value.trim().replace('：', ":");
    let mut parts = value.split(':');
    let line = parts.next()?.trim().parse::<usize>().ok()?;
    if line == 0 {
        return None;
    }
    let column = parts
        .next()
        .and_then(|part| part.trim().parse::<usize>().ok())
        .unwrap_or(1)
        .max(1);
    Some((line, column))
}

/// 行/列（1-based）转字节偏移。
fn line_column_to_offset(content: &str, line: usize, column: usize) -> usize {
    let mut current_line = 1usize;
    let mut offset = 0usize;
    for (index, ch) in content.char_indices() {
        if current_line >= line {
            break;
        }
        if ch == '\n' {
            current_line += 1;
            offset = index + 1;
        }
    }
    let line_end = content[offset..]
        .find('\n')
        .map_or(content.len(), |index| offset + index);
    for (current_column, (index, _)) in (1usize..).zip(content[offset..line_end].char_indices()) {
        if current_column >= column {
            return offset + index;
        }
    }
    line_end
}

/// 派生未命名 Tab 标题：首个非空行，超过 3 字符才使用，截断 32 字符。
fn derive_untitled_title(content: &str) -> Option<String> {
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.chars().count() <= 3 {
            return None;
        }
        let mut title: String = trimmed.chars().take(32).collect();
        if trimmed.chars().count() > 32 {
            title.push('…');
        }
        return Some(title);
    }
    None
}

fn next_untitled_title(tabs: &[EditorTab]) -> String {
    let mut max = 0usize;
    for tab in tabs {
        for name in [Some(tab.title.as_str()), tab.auto_title.as_deref()] {
            if let Some(name) = name
                && let Some(rest) = name.strip_prefix("untitled-")
                && let Ok(number) = rest.parse::<usize>()
            {
                max = max.max(number);
            }
        }
    }
    format!("untitled-{}", max + 1)
}

fn file_name_of(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// 文件 mtime（Unix 毫秒）；不可用返回 `None`。
fn file_mtime_ms(path: &Path) -> Option<u64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    let elapsed = modified.duration_since(std::time::UNIX_EPOCH).ok()?;
    u64::try_from(elapsed.as_millis()).ok()
}

fn unix_now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .and_then(|elapsed| u64::try_from(elapsed.as_millis()).ok())
        .unwrap_or(0)
}

/// 与 Tauri 共用 `data_dir/file-history`（覆盖保存前快照 20 版）。
fn history_store() -> FileHistoryStore {
    FileHistoryStore::new(qraft_runtime::paths::data_dir().join("file-history"))
}

fn workspace_path() -> PathBuf {
    // 测试可注入工作区路径，避免无头用例读写用户数据目录。
    if let Ok(path) = std::env::var("QRAFT_GPUI_EDITOR_WORKSPACE") {
        return PathBuf::from(path);
    }
    // 用例并行执行时，一个用例的 remove_var 可能落在另一个用例的保存节拍之前；
    // 测试构建绝不回退到真实 `data_dir`，只落在临时目录。
    #[cfg(test)]
    {
        std::env::temp_dir().join("qraft-gpui-editor-workspace-test.json")
    }
    #[cfg(not(test))]
    {
        qraft_runtime::paths::data_dir().join("editor-workspace.json")
    }
}

fn picker_placeholder(picker: &Picker, lang: Lang) -> String {
    match picker {
        Picker::Language => {
            i18n::t(lang, "tools.text_editor.picker_search_placeholder").to_string()
        }
        Picker::Goto => {
            i18n::t(lang, "chrome.code_editor.quick_pick_goto_placeholder").to_string()
        }
        Picker::LargeGoto => i18n::t(lang, "tools.text_editor.large_goto_title").to_string(),
        Picker::RenameTab { .. } | Picker::RenameEntry { .. } => {
            i18n::t(lang, "tools.text_editor.rename").to_string()
        }
        Picker::RenameSymbol { .. } => {
            i18n::t(lang, "tools.text_editor.rename_symbol_placeholder").to_string()
        }
        Picker::CreateEntry { is_dir, .. } => i18n::t(
            lang,
            if *is_dir {
                "tools.text_editor.tree_name_placeholder_folder"
            } else {
                "tools.text_editor.tree_name_placeholder_file"
            },
        )
        .to_string(),
        // ForceOpen / Eol / Indent / Encoding / History / Conflict 无输入框。
        _ => String::new(),
    }
}

fn tree_error_message(error: &str, kind: &str) -> String {
    let lang = i18n::current();
    match error {
        "ERR_ALREADY_EXISTS" => {
            i18n::t(lang, "tools.text_editor.tree_err_exists").to_string()
        }
        "ERR_DIR_NOT_EMPTY" => {
            i18n::t(lang, "tools.text_editor.tree_err_dir_not_empty").to_string()
        }
        "ERR_EMPTY_NAME" => i18n::t(lang, "tools.text_editor.tree_err_empty_name").to_string(),
        "ERR_OUTSIDE_ROOT" => {
            i18n::t(lang, "tools.text_editor.tree_err_outside_root").to_string()
        }
        "ERR_NO_PARENT" => i18n::t(lang, "tools.text_editor.tree_err_no_parent").to_string(),
        _ => i18n::t_with(
            lang,
            match kind {
                "create" => "tools.text_editor.tree_err_create",
                "rename" => "tools.text_editor.tree_err_rename",
                _ => "tools.text_editor.tree_err_delete",
            },
            &[("name", error)],
        ),
    }
}

#[cfg(test)]
impl TextEditorView {
    /// 无头测试：查找栏是否可见（读取活动编辑器内置 find 状态）。
    pub fn test_find_visible(&self, cx: &gpui::App) -> bool {
        self.active_editor()
            .is_some_and(|editor| editor.read(cx).find_snapshot().open)
    }

    /// 无头测试：Tab 数。
    pub fn test_tab_count(&self) -> usize {
        self.tabs.len()
    }

    /// 无头测试：打开缩进浮层。
    pub fn test_open_indent_picker(
        &mut self,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.open_indent_picker(window, cx);
    }

    /// 无头测试：当前 Tab 的自动换行开关。
    pub fn test_word_wrap(&self) -> Option<bool> {
        self.active_tab().map(|tab| tab.word_wrap)
    }

    /// 无头测试：全局编辑器展示默认值（换行, `insert_spaces`, `tab_size`）。
    pub const fn test_global_display(&self) -> (bool, bool, usize) {
        (
            self.global_word_wrap,
            self.global_indent.insert_spaces,
            self.global_indent.tab_size,
        )
    }

    /// 无头测试：当前 Tab 的缩进覆盖（`insert_spaces`、`tab_size`）。
    pub fn test_indent(&self) -> Option<(bool, usize)> {
        self.active_tab()
            .and_then(|tab| tab.indent_override)
            .map(|style| (style.insert_spaces, style.tab_size))
    }

    /// 无头测试：当前浮层是否打开及其键盘高亮下标。
    pub fn test_picker_index(&self) -> Option<usize> {
        self.picker.as_ref().map(|_| self.picker_index)
    }

    /// 无头测试：打开语言浮层。
    pub fn test_open_language_picker(
        &mut self,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.open_language_picker(window, cx);
    }

    /// 无头测试：当前 Tab 的语言 id。
    pub fn test_language(&self) -> Option<String> {
        self.active_tab().map(|tab| tab.language.clone())
    }

    /// 无头测试：写入已知缩进，避免依赖用户 `config.json`。
    pub fn test_set_indent(
        &mut self,
        insert_spaces: bool,
        tab_size: usize,
        window: &Window,
        cx: &mut Context<ToolView>,
    ) {
        self.set_indent(Some(IndentStyle { insert_spaces, tab_size }), window, cx);
    }

    /// 无头测试：直接写入内容并把光标放到指定字节偏移。
    pub fn test_set_text_cursor(
        &mut self,
        text: &str,
        offset: usize,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        let Some(id) = self.active_tab().map(|tab| tab.id) else {
            return;
        };
        if let Some(tab) = self.tab_mut(id) {
            tab.analysis.get_mut().dirty = true;
        }
        editor.update(cx, |state, cx| {
            state.set_value(text.to_string(), window, cx);
            let text = state.value().to_string();
            apply_fold_candidates(state, &text, 4, cx);
            state.set_selected_range(offset..offset, cx);
        });
        let (snapshot, selection) = {
            let state = editor.read(cx);
            (state.value(), state.primary_selection())
        };
        if let Some(tab) = self.tab_mut(id) {
            tab.last_undo_content = snapshot;
            tab.last_undo_selection = Some(selection);
        }
        self.refresh_tab_bracket_colors(id, cx);
    }

    /// 无头测试：活动 Tab 的文本。
    pub fn test_active_text(&self, cx: &gpui::App) -> String {
        self.active_content(cx)
    }

    /// 无头测试：通过编辑器输入触发真实的 Change 事件（用于后台分析调度）。
    pub fn test_insert_text(&mut self, text: &str, cx: &mut Context<ToolView>) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        editor.update(cx, |state, cx| state.insert_text(text, cx));
    }

    /// 无头测试：活动 Tab 的后台分析缓存是否仍待回写。
    pub fn test_analysis_dirty(&self) -> bool {
        self.active_tab()
            .is_some_and(|tab| tab.analysis.borrow().dirty)
    }

    /// 无头测试：直接关闭当前 Tab（跳过确认态）。
    pub fn test_force_close_active(&mut self, cx: &mut Context<ToolView>) {
        let Some(id) = self.active_tab().map(|tab| tab.id) else {
            return;
        };
        self.force_close(id, cx);
    }

    /// 无头测试：活动选区。
    pub fn test_active_selection(&self, cx: &gpui::App) -> Option<Range<usize>> {
        self.active_editor()
            .map(|editor| editor.read(cx).selected_range())
    }

    /// 无头测试：切换活动 Markdown 标签视图模式（`edit` / `split` / `preview`）。
    pub fn test_set_markdown_mode(
        &mut self,
        mode: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let Some(id) = self.active_tab().map(|tab| tab.id) else {
            return;
        };
        let mode = match mode {
            "split" => MarkdownViewMode::Split,
            "preview" => MarkdownViewMode::Preview,
            _ => MarkdownViewMode::Edit,
        };
        self.set_markdown_view_mode(id, mode, window, cx);
    }

    /// 无头测试：活动 Tab 的 Markdown 视图模式。
    pub fn test_markdown_mode(&self) -> &'static str {
        match self.active_tab().map(|tab| tab.md_view_mode) {
            Some(MarkdownViewMode::Split) => "split",
            Some(MarkdownViewMode::Preview) => "preview",
            _ => "edit",
        }
    }

    /// 无头测试：活动 Tab 已解析的 Markdown 预览块数。
    pub fn test_markdown_block_count(&self, cx: &gpui::App) -> usize {
        self.active_tab()
            .map_or(0, |tab| tab.markdown_blocks(cx).len())
    }

    /// 无头测试：固定活动 Tab 的语言（跳过内容嗅探）。
    pub fn test_set_language(&mut self, language: &str) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.language = language.to_string();
            tab.language_auto = false;
            tab.analysis.get_mut().dirty = true;
        }
    }

    /// 无头测试：触发 F12 转到定义，返回是否命中。
    pub fn test_goto_definition(&mut self, cx: &mut Context<ToolView>) -> bool {
        self.goto_definition(cx)
    }

    /// 无头测试：当前是否打开重命名符号浮层。
    pub fn test_rename_symbol_picker(&self) -> bool {
        matches!(self.picker, Some(Picker::RenameSymbol { .. }))
    }

    /// 无头测试：chrome 元素焦点句柄（供键盘可达性测试）。
    pub fn test_chrome_focus(&self, key: &str, cx: &Context<ToolView>) -> gpui::FocusHandle {
        self.chrome_focus_handle(key, cx)
    }

    /// 无头测试：当前重命名输入框内容。
    pub fn test_picker_input_value(&self, cx: &gpui::App) -> Option<String> {
        self.picker_input
            .as_ref()
            .map(|input| input.read(cx).value().to_string())
    }

    /// 无头测试：写入重命名输入框内容。
    pub fn test_set_picker_input(
        &mut self,
        value: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if let Some(input) = self.picker_input.as_ref() {
            input.update(cx, |state, cx| {
                state.set_value(value.to_string(), window, cx);
            });
        }
    }

    /// 无头测试：确认当前输入型浮层（Enter）。
    pub fn test_confirm_picker(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.confirm_picker(window, cx);
    }

    /// 无头测试：活动编辑器参数提示快照。
    pub fn test_signature_help(&self, cx: &gpui::App) -> Option<(String, Vec<String>, usize)> {
        self.active_editor()
            .and_then(|editor| editor.read(cx).signature_help_snapshot())
    }

    /// 无头测试：活动 Tab 的诊断数量（复用渲染缓存）。
    pub fn test_diagnostics(&self, cx: &gpui::App) -> usize {
        self.active_tab()
            .and_then(|tab| {
                tab.editor
                    .as_ref()
                    .map(|editor| tab.cached_diagnostics(editor, cx).len())
            })
            .unwrap_or(0)
    }

    /// 无头测试：折叠全部候选区域。
    pub fn test_fold_all(&mut self, cx: &mut Context<ToolView>) {
        self.fold_all(cx);
    }

    /// 无头测试：当前活动编辑器的折叠候选数。
    pub fn test_fold_candidates(&self, cx: &gpui::App) -> usize {
        self.active_editor()
            .map_or(0, |editor| editor.read(cx).fold_candidates().len())
    }

    /// 无头测试：读取活动编辑器当前纵向滚动偏移。
    pub fn test_scroll_y(&self, cx: &gpui::App) -> f64 {
        self.active_editor()
            .map_or(0.0, |editor| editor.read(cx).scroll_y_f64())
    }

    /// 无头测试：直接设置活动编辑器纵向滚动偏移（负值向上）。
    pub fn test_scroll_active_y(&mut self, y: f64, cx: &mut Context<ToolView>) {
        let Some(editor) = self.active_editor().cloned() else {
            return;
        };
        editor.update(cx, |state, cx| state.set_scroll_y_f64(y, cx));
        cx.notify();
    }

    /// 无头测试：当前 Tab 括号配对着色装饰的字符区间数。
    pub fn test_bracket_color_count(&self, cx: &gpui::App) -> usize {
        self.active_tab()
            .and_then(|tab| tab.bracket_color_decorations.as_ref())
            .map_or(0, |collection| collection.get_ranges(cx).len())
    }

    /// 无头测试：按内部存储顺序返回 Tab id。
    pub fn test_tab_ids(&self) -> Vec<u64> {
        self.tabs.iter().map(|tab| tab.id).collect()
    }

    /// 无头测试：按显示顺序（固定 Tab 在前）返回 Tab id。
    pub fn test_display_tab_ids(&self) -> Vec<u64> {
        self.display_order()
            .into_iter()
            .map(|index| self.tabs[index].id)
            .collect()
    }

    /// 无头测试：拖拽排序。
    pub fn test_move_tab(&mut self, from: usize, to: usize, cx: &mut Context<ToolView>) {
        self.move_tab(from, to, cx);
    }

    /// 无头测试：固定/取消固定第 `index` 个 Tab。
    pub fn test_toggle_pin(&mut self, index: usize, cx: &mut Context<ToolView>) {
        let Some(id) = self.tabs.get(index).map(|tab| tab.id) else {
            return;
        };
        self.toggle_pin(id, cx);
    }

    /// 无头测试：激活第 `index` 个 Tab。
    pub fn test_select_tab(&mut self, index: usize) {
        self.select_tab_index(index);
    }

    /// 无头测试：当前激活 Tab 下标。
    pub const fn test_active_index(&self) -> usize {
        self.active
    }
}

#[cfg(windows)]
fn reveal_path(path: &Path) -> Result<(), String> {
    std::process::Command::new("explorer")
        .arg("/select,")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(target_os = "macos")]
fn reveal_path(path: &Path) -> Result<(), String> {
    std::process::Command::new("open")
        .arg("-R")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn reveal_path(path: &Path) -> Result<(), String> {
    let parent = path.parent().unwrap_or(path);
    std::process::Command::new("xdg-open")
        .arg(parent)
        .spawn()
        .map(|_| ())
        .map_err(|error| error.to_string())
}

#[cfg(not(any(windows, unix)))]
fn reveal_path(_path: &Path) -> Result<(), String> {
    Err("reveal in file manager is unsupported on this platform".to_string())
}


/// 渲染整个工作区（实现在 `render.rs`）。
impl TextEditorView {
    #[allow(clippy::too_many_lines)]
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        render::render(self, lang, window, cx)
    }
}

/// 把语言服务诊断（0 基行列）换算为编辑器字节范围与严重级别。
fn editor_diagnostics(
    content: &str,
    diagnostics: &[crate::logic::lang_service::Diagnostic],
) -> Vec<qraft_editor_gpui::Diagnostic> {
    use crate::logic::lang_service::DiagnosticSeverity as AppSeverity;
    use qraft_editor_gpui::{Diagnostic as EditorDiagnostic, DiagnosticSeverity as EditorSeverity};

    let document = qraft_editor::TextDocument::from_text(content);
    let eol = document.eol;
    let line_count = document.line_count().max(1);
    let byte_len = document.byte_len();
    diagnostics
        .iter()
        .filter_map(|diagnostic| {
            let line = diagnostic.line.min(line_count - 1);
            let line_len = document.line_len(line);
            let mut column = diagnostic.column.min(line_len);
            let mut end_column = column.saturating_add(1).min(line_len);
            if end_column <= column && column > 0 {
                column -= 1;
                end_column = column + 1;
            }
            if end_column <= column {
                return None;
            }
            let start = document.position_to_byte_with_eol(
                qraft_editor::Position::new(line, column),
                eol,
            );
            let end = document
                .position_to_byte_with_eol(
                    qraft_editor::Position::new(line, end_column),
                    eol,
                )
                .min(byte_len);
            let severity = match diagnostic.severity {
                AppSeverity::Error => EditorSeverity::Error,
                AppSeverity::Warning => EditorSeverity::Warning,
            };
            (end > start).then(|| EditorDiagnostic {
                range: start..end,
                severity,
                message: diagnostic.message.clone(),
            })
        })
        .collect()
}

/// 用内建文档符号生成语义高亮 token（函数/类型/常量/变量/键）。
fn editor_semantic_tokens(
    content: &str,
    language: &str,
) -> Vec<qraft_editor_gpui::SemanticToken> {
    use crate::logic::lang_service::SymbolKind;
    use qraft_editor::TokenKind;
    use qraft_editor_gpui::SemanticToken;

    let document = qraft_editor::TextDocument::from_text(content);
    let eol = document.eol;
    let line_count = document.line_count().max(1);
    let byte_len = document.byte_len();
    crate::logic::lang_service::document_symbols(content, Some(language))
        .into_iter()
        .filter_map(|symbol| {
            let line = symbol.line.saturating_sub(1);
            if line >= line_count {
                return None;
            }
            let line_len = document.line_len(line);
            let column = symbol.column.saturating_sub(1).min(line_len);
            let end_column = column
                .saturating_add(symbol.name.chars().count())
                .min(line_len);
            if end_column <= column {
                return None;
            }
            let start = document.position_to_byte_with_eol(
                qraft_editor::Position::new(line, column),
                eol,
            );
            let end = document
                .position_to_byte_with_eol(
                    qraft_editor::Position::new(line, end_column),
                    eol,
                )
                .min(byte_len);
            if end <= start {
                return None;
            }
            let kind = match symbol.kind {
                SymbolKind::Function => TokenKind::Function,
                SymbolKind::Type | SymbolKind::Module | SymbolKind::Heading => TokenKind::Type,
                SymbolKind::Constant => TokenKind::Constant,
                SymbolKind::Variable => TokenKind::Variable,
                SymbolKind::Key => TokenKind::Attribute,
            };
            Some(SemanticToken {
                range: start..end,
                kind,
            })
        })
        .collect()
}

/// 计算易混淆/不可见 Unicode 字符的字节高亮范围。
fn editor_unicode_highlights(content: &str) -> Vec<Range<usize>> {
    if content.len() > model::EDITOR_ANALYSIS_MAX_BYTES {
        return Vec::new();
    }
    let document = qraft_editor::TextDocument::from_text(content);
    let eol = document.eol;
    let options = qraft_editor::unicode_highlighter::UnicodeHighlighterOptions {
        ambiguous_characters: true,
        invisible_characters: true,
        ..Default::default()
    };
    let highlights =
        qraft_editor::unicode_highlighter::compute_unicode_highlights(&document.lines, 0, &options);
    highlights
        .ranges
        .into_iter()
        .filter_map(|(start, end)| {
            let start = document.position_to_byte_with_eol(start, eol);
            let end = document.position_to_byte_with_eol(end, eol);
            (end > start).then_some(start..end)
        })
        .collect()
}

/// 括号配对着色：按嵌套深度循环 6 种在明暗主题下都可辨的颜色。
fn bracket_depth_color(depth: usize) -> gpui::Hsla {
    const COLORS: [u32; 6] = [
        0x4F_8F_DC,
        0xD9_7A_28,
        0x3F_9F_5A,
        0xA8_55_F7,
        0x1F_9A_B5,
        0xD1_4D_4D,
    ];
    gpui::Hsla::from(rgb(COLORS[depth % COLORS.len()]))
}

/// 括号配对区间 → 编辑器文本装饰（按嵌套深度着色）。
fn bracket_decorations(spans: Vec<model::BracketSpan>) -> Vec<TextDecoration> {
    spans
        .into_iter()
        .flat_map(|span| {
            let style = HighlightStyle {
                color: Some(bracket_depth_color(span.depth)),
                ..HighlightStyle::default()
            };
            [
                TextDecoration::new(span.start..span.start + 1, style),
                TextDecoration::new(span.end..span.end + 1, style),
            ]
        })
        .collect()
}

/// 编辑器需要调用编辑器组件的 `Editor`（供 render 使用）。
pub(super) fn editor_element(
    tab: &EditorTab,
    font_size: f32,
    entity: &gpui::Entity<ToolView>,
) -> AnyElement {
    let Some(editor) = tab.editor.as_ref() else {
        return div().into_any_element();
    };
    let entity = entity.clone();
    CodeEditor::new(editor)
        .find_labels(crate::ui::tools::config::current_editor_find_labels())
        .completion_labels(crate::ui::tools::config::current_editor_completion_labels())
        .menu_labels(crate::ui::tools::config::current_editor_menu_labels())
        .context_menu_extender(Rc::new(move |menu, _window, _cx| {
            editor_context_menu(menu, &entity)
        }))
        .h_full()
        .w_full()
        .text_size(px(font_size))
        .into_any_element()
}

/// 文本编辑器右键菜单追加项：命名风格循环与大小写切换（对齐 Tauri 编辑器菜单）。
fn editor_context_menu(
    mut menu: PopupMenu,
    entity: &gpui::Entity<ToolView>,
) -> PopupMenu {
    let lang = i18n::current();
    let enabled: Vec<String> = naming::DEFAULT_ENABLED
        .iter()
        .map(|value| (*value).to_string())
        .collect();
    let order: Vec<String> = naming::DEFAULT_ORDER
        .iter()
        .map(|value| (*value).to_string())
        .collect();
    menu = menu
        .separator()
        .item(context_menu_item(
            "editor-menu-rename-symbol",
            i18n::t(lang, "tools.text_editor.rename_symbol").to_string(),
            entity.clone(),
            |this, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.begin_rename_symbol(window, cx);
                }
            },
        ))
        .item(context_menu_item(
            "editor-menu-naming-case",
            i18n::t(lang, "tools.text_editor.ctx_naming_case").to_string(),
            entity.clone(),
            move |this, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.naming_cycle(&enabled, &order, window, cx);
                }
            },
        ))
        .item(context_menu_item(
            "editor-menu-toggle-case",
            i18n::t(lang, "tools.text_editor.ctx_toggle_case").to_string(),
            entity.clone(),
            move |this, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.naming_toggle(window, cx);
                }
            },
        ));
    menu
}

fn context_menu_item(
    id: &'static str,
    label: String,
    entity: gpui::Entity<ToolView>,
    action: impl Fn(&mut ToolView, &mut Window, &mut Context<ToolView>) + 'static,
) -> PopupMenuItem {
    PopupMenuItem::element(move |_, _cx| {
        div()
            .id(id)
            .test_support()
            .w_full()
            .child(label.clone())
            .into_any_element()
    })
    .on_click(move |_, window, cx| {
        entity.update(cx, |this, cx| action(this, window, cx));
    })
}
