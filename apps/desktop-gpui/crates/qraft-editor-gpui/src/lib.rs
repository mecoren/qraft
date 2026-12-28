//! 统一代码编辑器组件（独立渲染层）。
//!
//! 对外提供 qraft 唯一的 [`CodeEditor`] 元素与 [`CodeEditorState`] 状态；文档、撤销栈
//! 与语法 token 缓存由 [`EditorModel`] 共享，多个视图只维护各自的选区、滚动、装饰与
//! 焦点。文本绘制、光标/选区、滚动、IME 与剪贴板全部由本模块自行实现，不再委托
//! gpui-base 的 `EditorState`。
//!
//! 模型算法移植自 rscode（Apache-2.0，Copyright (c) 2026 - present Artur Rok）与
//! Visual Studio Code（MIT，Copyright (c) 2015 - present Microsoft Corporation）。

#![allow(
    dead_code,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_possible_wrap,
    clippy::cast_sign_loss,
    clippy::too_many_lines,
    clippy::similar_names,
    clippy::redundant_pub_crate,
    clippy::option_if_let_else,
    clippy::redundant_closure_for_method_calls,
    clippy::redundant_clone,
    clippy::branches_sharing_code,
    clippy::needless_pass_by_ref_mut,
    clippy::uninlined_format_args,
    clippy::needless_range_loop,
    clippy::single_match_else,
    clippy::match_same_arms,
    clippy::useless_let_if_seq,
    clippy::items_after_statements,
    clippy::struct_excessive_bools,
    clippy::missing_const_for_fn,
    clippy::must_use_candidate,
    clippy::module_name_repetitions,
    clippy::suboptimal_flops,
    clippy::needless_pass_by_value,
    clippy::literal_string_with_formatting_args,
    clippy::return_self_not_must_use,
    clippy::bool_to_int_with_if,
    clippy::used_underscore_binding
)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]

mod command;
mod cursor_blink;
mod cursor_glide;
mod edit_stack;
mod find;
mod find_view;
mod input;
mod middle_scroll;
pub mod model;
mod overlays;
mod render;
mod smooth_scroll;
mod syntax;
mod tabs;
mod types;
mod zoom;

use std::cell::{Ref, RefCell};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{Hash as _, Hasher as _};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

use gpui::component::input::{FoldRange, Lsp, Rope, TabSize};
use gpui::component::menu::PopupMenu;
use gpui::{
    App, AppContext as _, Bounds, Context, Entity, EventEmitter, FocusHandle, Hsla, IntoElement,
    Pixels, Point, RenderOnce, Size, StyleRefinement, Styled, Subscription, Task, Window, px, size,
};
use lsp_types::{
    CompletionContext, CompletionItem, CompletionResponse, CompletionTriggerKind, Hover,
    HoverContents, MarkedString,
};
use qraft_editor::{
    CursorHistory, DecorationType as RichDecorationType, FoldRange as ModelFoldRange, FoldingModel,
    InjectedText, InjectedTextSet, Position as ModelPosition, Selection, SnippetSession,
    TextDecoration as RichDecoration, TextModel, WrappingIndent, decorations_from_options,
    expand_snippet,
};

pub use command::{EditorCommand, command_for_keystroke};
pub use cursor_blink::CursorBlinkStyle;
pub use edit_stack::{SharedEditStack, same_text};
pub use find::{FindLabels, FindSnapshot};
pub use model::EditorModel;
pub use tabs::EditorTab;
pub use types::{
    InputEvent, InputEvent as CodeEditorEvent, IntoEditorPosition, Position, RangeDecoration,
    RangeDecorationCollection, RangeDecorationStyle, TextDecoration, TextDecorationCollection,
};

/// 编辑器外观覆盖项；未设置的字段沿用宿主 `gpui::component::Theme`。
#[derive(Clone, Debug, Default)]
pub struct EditorTheme {
    pub font_family: Option<gpui::SharedString>,
    pub font_size: Option<Pixels>,
    pub background: Option<Hsla>,
    pub foreground: Option<Hsla>,
    pub muted_foreground: Option<Hsla>,
    pub border: Option<Hsla>,
    pub popover: Option<Hsla>,
    pub primary: Option<Hsla>,
    pub warning: Option<Hsla>,
    pub danger: Option<Hsla>,
}

/// 编辑器右键菜单文案（宿主本地化；未提供时使用英文默认值）。
#[derive(Clone, Debug)]
pub struct EditorMenuLabels {
    pub undo: gpui::SharedString,
    pub redo: gpui::SharedString,
    pub cut: gpui::SharedString,
    pub copy: gpui::SharedString,
    pub paste: gpui::SharedString,
    pub select_all: gpui::SharedString,
    pub find: gpui::SharedString,
    pub replace: gpui::SharedString,
    pub toggle_fold: gpui::SharedString,
    pub fold_all: gpui::SharedString,
    pub unfold_all: gpui::SharedString,
    pub word_wrap: gpui::SharedString,
}

impl Default for EditorMenuLabels {
    fn default() -> Self {
        let text = |value: &'static str| gpui::SharedString::new_static(value);
        Self {
            undo: text("Undo"),
            redo: text("Redo"),
            cut: text("Cut"),
            copy: text("Copy"),
            paste: text("Paste"),
            select_all: text("Select All"),
            find: text("Find"),
            replace: text("Replace"),
            toggle_fold: text("Toggle Fold"),
            fold_all: text("Fold All"),
            unfold_all: text("Unfold All"),
            word_wrap: text("Toggle Word Wrap"),
        }
    }
}

/// 宿主追加编辑器右键菜单项（例如 JSON 格式化器的格式化/排序动作）。
pub type EditorMenuExtender = Rc<dyn Fn(PopupMenu, &mut Window, &mut App) -> PopupMenu + 'static>;

/// 按文档版本缓存的缩进层级（避免每帧全量扫描所有行）。
struct IndentGuidesCache {
    version: u32,
    tab_size: usize,
    indent_size: usize,
    levels: Rc<Vec<usize>>,
}

/// 括号匹配缓存项：(版本, 行, 列, 语言签名, 结果)。
type BracketMatchCache = (u32, usize, usize, u64, Option<qraft_editor::BracketMatch>);
/// 吸顶作用域回退缓存项：(版本, 顶部行, tab 宽, 头部行)。
type StickyFallbackCache = (u32, usize, usize, Vec<usize>);

/// 视图渲染所需的布局度量；由渲染层在 prepaint 阶段写回。
#[derive(Clone, Copy, Debug)]
pub(crate) struct EditorFrame {
    /// 文本区左上角（窗口坐标，已包含行号槽）。
    pub(crate) text_origin: Point<Pixels>,
    /// 文本视口尺寸（不含行号槽）。
    pub(crate) viewport: Size<Pixels>,
    pub(crate) char_width: Pixels,
    pub(crate) line_height: Pixels,
    pub(crate) gutter_width: Pixels,
    /// 当前元素整体边界（窗口坐标），用于鼠标与 IME 定位。
    pub(crate) bounds: Bounds<Pixels>,
}

impl Default for EditorFrame {
    fn default() -> Self {
        Self {
            text_origin: Point::default(),
            viewport: size(px(800.), px(600.)),
            char_width: px(8.),
            line_height: px(20.),
            gutter_width: px(40.),
            bounds: Bounds::default(),
        }
    }
}

/// 补全弹层文案（宿主可按界面语言本地化）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompletionLabels {
    pub loading: gpui::SharedString,
    pub empty: gpui::SharedString,
}

impl Default for CompletionLabels {
    fn default() -> Self {
        Self {
            loading: gpui::SharedString::new_static("Loading suggestions…"),
            empty: gpui::SharedString::new_static("No suggestions"),
        }
    }
}

/// 补全弹层状态。
pub(crate) struct CompletionPopup {
    pub(crate) items: Vec<CompletionItem>,
    pub(crate) selected: usize,
    pub(crate) loading: bool,
}

/// 折行后的一行视图：模型行 + 该段覆盖的字符列范围。
#[derive(Clone, Debug)]
pub(crate) struct WrapRow {
    pub(crate) model_line: usize,
    pub(crate) start_col: usize,
    pub(crate) end_col: usize,
    pub(crate) first: bool,
    /// 续行缩进列数（`WrappingIndent`）。
    pub(crate) indent_cols: usize,
}

#[derive(Default)]
struct WrapCache {
    key: (u32, usize, usize, bool, u64, u8),
    rows: Vec<WrapRow>,
    /// 折行计算只依赖的行宽/缩进/开关；变化时清空逐行缓存。
    metrics: (usize, usize, bool, WrappingIndent),
    /// 每个模型行的折行结果缓存（行文本 + 共享段范围），未变行不重算。
    lines: Vec<(String, Rc<Vec<Range<usize>>>)>,
}

/// 若自 `old_version` 以来的编辑都只落在同一模型行且未改变行数，返回该行号。
fn single_changed_line(text: &TextModel, old_version: u32) -> Option<usize> {
    let edits = text.edits_since(old_version)?;
    let mut line = None;
    for (start, end, new_end) in edits {
        if start.line != end.line || start.line != new_end.line {
            return None;
        }
        if line.is_some_and(|previous| previous != start.line) {
            return None;
        }
        line = Some(start.line);
    }
    line
}

/// 在按 `model_line` 排序的折行表中定位模型位置（二分模型行 + 段内顺序查找）。
/// 与旧线性扫描语义一致：位置越界或模型行被折叠隐藏时回退最后一行。
fn view_row_index(rows: &[WrapRow], position: ModelPosition) -> usize {
    if rows.is_empty() {
        return 0;
    }
    let first = rows.partition_point(|row| row.model_line < position.line);
    if first >= rows.len() || rows[first].model_line != position.line {
        return rows.len() - 1;
    }
    let end = rows.partition_point(|row| row.model_line <= position.line);
    for (offset, row) in rows[first..end].iter().enumerate() {
        if row.start_col <= position.column && position.column < row.end_col {
            return first + offset;
        }
    }
    end - 1
}

/// 选区相同文本的其余命中高亮缓存（键：版本 + 主选区起止位置）。
#[derive(Default)]
pub(crate) struct SelectionHighlightCache {
    key: Option<(u32, usize, usize, usize, usize)>,
    ranges: Rc<Vec<Range<usize>>>,
}

/// 光标绘制样式（对齐 `editor.cursorStyle`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorStyle {
    #[default]
    Line,
    Block,
    Underline,
    LineThin,
    BlockOutline,
    UnderlineThin,
}

impl CursorStyle {
    #[must_use]
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("block") => Self::Block,
            Some("underline") => Self::Underline,
            Some("line-thin") => Self::LineThin,
            Some("block-outline") => Self::BlockOutline,
            Some("underline-thin") => Self::UnderlineThin,
            _ => Self::Line,
        }
    }

    #[must_use]
    pub const fn is_block(self) -> bool {
        matches!(self, Self::Block | Self::BlockOutline)
    }

    #[must_use]
    pub const fn is_underline(self) -> bool {
        matches!(self, Self::Underline | Self::UnderlineThin)
    }

    #[must_use]
    pub const fn is_thin(self) -> bool {
        matches!(self, Self::LineThin | Self::UnderlineThin)
    }
}

/// 空白字符可视化模式（对齐 `editor.renderWhitespace`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WhitespaceMode {
    #[default]
    None,
    Boundary,
    Selection,
    Trailing,
    All,
}

impl WhitespaceMode {
    #[must_use]
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("boundary") => Self::Boundary,
            Some("selection") => Self::Selection,
            Some("trailing") => Self::Trailing,
            Some("all") => Self::All,
            _ => Self::None,
        }
    }
}

/// 编辑器视图选项集合；对应 Monaco 的 `IEditorOptions` 常用子集。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorOptions {
    pub line_numbers: bool,
    pub soft_wrap: bool,
    pub wrapping_indent: WrappingIndent,
    pub indent_guides: bool,
    pub minimap: bool,
    pub sticky_scroll: bool,
    pub scrollbars: bool,
    pub render_whitespace: bool,
    pub render_control_characters: bool,
    pub whitespace_mode: WhitespaceMode,
    pub selection_highlight: bool,
    pub cursor_style: CursorStyle,
    pub cursor_blinking: CursorBlinkStyle,
    pub color_decorators: bool,
    pub rounded_selection: bool,
    pub highlight_active_indent_guide: bool,
    pub line_height_ratio: f32,
    pub mouse_wheel_zoom: bool,
    pub smooth_scrolling: bool,
    pub semantic_highlighting: bool,
    pub unicode_highlight: bool,
    pub scroll_on_middle_click: bool,
    pub multi_cursor_modifier: MultiCursorModifier,
    pub drag_and_drop: bool,
    pub selection_highlight_max_length: usize,
    pub scroll_beyond_last_line: bool,
    pub single_line: bool,
    pub read_only: bool,
}

impl Default for EditorOptions {
    fn default() -> Self {
        Self {
            line_numbers: true,
            soft_wrap: false,
            wrapping_indent: WrappingIndent::Same,
            indent_guides: true,
            minimap: false,
            sticky_scroll: false,
            scrollbars: true,
            render_whitespace: false,
            render_control_characters: false,
            whitespace_mode: WhitespaceMode::None,
            selection_highlight: true,
            cursor_style: CursorStyle::Line,
            cursor_blinking: CursorBlinkStyle::Blink,
            color_decorators: true,
            rounded_selection: true,
            highlight_active_indent_guide: true,
            line_height_ratio: 1.5,
            mouse_wheel_zoom: false,
            smooth_scrolling: false,
            semantic_highlighting: true,
            unicode_highlight: true,
            scroll_on_middle_click: false,
            multi_cursor_modifier: MultiCursorModifier::Alt,
            drag_and_drop: true,
            selection_highlight_max_length: 200,
            scroll_beyond_last_line: true,
            single_line: false,
            read_only: false,
        }
    }
}

/// 诊断严重级别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Error,
    Warning,
    Information,
    Hint,
}

/// 一条诊断（字节范围 + 严重级别 + 文案），宿主可注入后在编辑器中显示下划线。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub range: Range<usize>,
    pub severity: DiagnosticSeverity,
    pub message: String,
}

/// hover 浮层状态。
pub(crate) struct HoverPopup {
    pub(crate) text: String,
    pub(crate) line: usize,
    pub(crate) column: usize,
}

/// 参数提示浮层状态（Monaco `ParameterHintsWidget` 对齐）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SignatureHelpPopup {
    pub(crate) prefix: String,
    pub(crate) parameters: Vec<String>,
    pub(crate) active_parameter: usize,
}

/// 内联幽灵文本（inline completion 建议），在光标处半透明绘制。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GhostText {
    pub line: usize,
    pub column: usize,
    pub text: String,
}

/// 多光标修饰键（`editor.multiCursorModifier`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MultiCursorModifier {
    #[default]
    Alt,
    CtrlCmd,
}

/// 长任务进度条状态（延迟显示；只由最新 reporter 隐藏）。
struct EditorProgress {
    shown_at: std::time::Instant,
    reporter: u64,
}

/// 语义高亮 token（字节范围 + 词法类别），由宿主语言服务注入。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SemanticToken {
    pub range: Range<usize>,
    pub kind: qraft_editor::TokenKind,
}

/// minimap 采样缓存：(版本, 采样行数, 视图行数, 折叠签名, 是否启用语法着色, 采样数据, 纹理)。
pub(crate) type MinimapCacheEntry = (
    u32,
    usize,
    usize,
    u64,
    bool,
    Vec<overlays::MinimapRow>,
    Option<Arc<gpui::RenderImage>>,
);

type LinkOpener = Rc<dyn Fn(&str)>;

/// 一行内 `before` 富装饰的布局偏移：整行前缀 + 非整行内联内容盒。
#[derive(Clone, Debug, Default)]
pub(crate) struct RowShiftLayout {
    /// 整行 `before` 的宽度（仅折行首段生效）。
    pub(crate) whole_line: f32,
    /// `(模型列, 像素宽度)`，按列升序；列 c 的内容盒插在字符 c 之前。
    pub(crate) atoms: Vec<(usize, f32)>,
}

impl RowShiftLayout {
    /// 列 `column` 边界（光标/选区端点）相对原始布局的偏移。
    pub(crate) fn shift_before(&self, column: usize) -> f32 {
        self.whole_line
            + self
                .atoms
                .iter()
                .filter(|(atom_column, _)| *atom_column < column)
                .map(|(_, width)| *width)
                .sum::<f32>()
    }

    /// 列 `column` 处内联内容盒的总宽度（同列多个盒子累加）。
    pub(crate) fn width_at(&self, column: usize) -> f32 {
        self.atoms
            .iter()
            .filter(|(atom_column, _)| *atom_column == column)
            .map(|(_, width)| *width)
            .sum()
    }

    /// 整行总偏移（整行前缀 + 所有内联盒子）。
    pub(crate) fn total(&self) -> f32 {
        self.whole_line + self.atoms.iter().map(|(_, width)| *width).sum::<f32>()
    }
}

pub(crate) type LineRankMap = Rc<HashMap<usize, u8>>;
type SeverityCache = Option<(u32, u64, LineRankMap, LineRankMap)>;
pub(crate) type DiagnosticSpan = (ModelPosition, ModelPosition, DiagnosticSeverity);
pub(crate) type DiagnosticLineMap = Rc<HashMap<usize, Vec<DiagnosticSpan>>>;
type DiagnosticLineCache = Option<(u32, u64, DiagnosticLineMap)>;
type MinimapMarksCache = Option<(u32, u64, usize, u64, HashMap<usize, Rc<Vec<(usize, u8)>>>)>;
type OverviewDecorationsCache = Option<(u32, u64, usize, Rc<Vec<(usize, Hsla)>>)>;
type FindMarksCache = Option<(
    u64,
    Option<usize>,
    usize,
    u64,
    usize,
    bool,
    HashMap<usize, Rc<Vec<(usize, u8)>>>,
)>;

#[derive(Default)]
pub(crate) struct LinkCache {
    pub(crate) version: u32,
    pub(crate) lines: HashMap<usize, Rc<Vec<qraft_editor::Link>>>,
}

/// 可复用编辑器状态。
pub struct CodeEditorState {
    /// 共享文档模型。
    pub(crate) model: EditorModel,
    /// 每个视图自己的选区；索引 0 为主光标。
    pub(crate) selections: Vec<Selection>,
    /// 不改变文本的光标移动历史（Ctrl+U）。
    pub(crate) cursor_history: CursorHistory,
    pub(crate) focus_handle: FocusHandle,
    /// 编辑器是否聚焦；光标动画任务只在此状态运行。
    cursor_blink_focused: bool,
    /// 焦点订阅（失焦停闪烁、聚焦重启），随状态存活。
    _focus_subscriptions: Vec<Subscription>,
    pub(crate) placeholder: gpui::SharedString,
    pub(crate) line_numbers: bool,
    pub(crate) soft_wrap: bool,
    pub(crate) wrapping_indent: WrappingIndent,
    pub(crate) indent_guides: bool,
    pub(crate) read_only: bool,
    /// `CodeEditor::readonly(true)` 在本次渲染期的覆盖；不改写宿主设置。
    pub(crate) builder_readonly: bool,
    pub(crate) disabled: bool,
    pub(crate) lsp: Lsp,
    pub(crate) folding: FoldingModel,
    pub(crate) scroll_top: Pixels,
    pub(crate) scroll_left: Pixels,
    pub(crate) frame: EditorFrame,
    pub(crate) range_decorations: BTreeMap<usize, Vec<RangeDecoration>>,
    pub(crate) text_decorations: BTreeMap<usize, Vec<TextDecoration>>,
    /// 工具注入的匹配高亮（字节范围 → 背景色），如正则测试器的匹配结果。
    pub(crate) match_highlights: Vec<(Range<usize>, Hsla)>,
    next_decoration_id: usize,
    /// IME 组合区间，UTF-16 偏移（完整文档）。
    pub(crate) ime_marked: Option<Range<usize>>,
    ime_session_counter: u64,
    ime_active_session: Option<u64>,
    ime_change_session: Option<u64>,
    /// 鼠标拖拽选区时的锚点（主光标）。
    pub(crate) drag_anchor: Option<ModelPosition>,
    /// 双击/三击后拖拽扩选记录：(起始词/行范围, 当时生成的选区)。
    pub(crate) word_select_start: Option<((ModelPosition, ModelPosition), Selection)>,
    pub(crate) line_select_start: Option<((ModelPosition, ModelPosition), Selection)>,
    /// Shift+Alt 列选择拖拽标记（值为当前指针位置）。
    pub(crate) column_anchor: Option<ModelPosition>,
    /// 选中文本内部按下后等待拖放的候选选区。
    pub(crate) drag_text_selection: Option<Selection>,
    pub(crate) drag_text_origin: Option<ModelPosition>,
    pub(crate) drag_text_moved: bool,
    /// 行号槽拖拽选行的起始行。
    pub(crate) gutter_select_start: Option<usize>,
    /// 当前片段的 tab stop 会话。
    pub(crate) snippet_session: Option<SnippetSession>,
    /// 按行保存的注入文本（inlay hint / 幽灵文本）。
    pub(crate) injected_by_line: BTreeMap<usize, InjectedTextSet>,
    /// 已测量的“行高是否由渲染层初始化”标记。
    pub(crate) measured: bool,
    /// 单行模式：Enter 只触发 `PressEnter` 事件，不插入换行。
    pub(crate) single_line: bool,
    /// 补全弹层；`None` 表示未展开。
    pub(crate) completion: Option<CompletionPopup>,
    /// 补全请求代次：过期响应不得覆盖较新的补全请求。
    completion_request: u64,
    /// hover 浮层与最近一次 hover 请求位置。
    pub(crate) hover: Option<HoverPopup>,
    hover_position: Option<ModelPosition>,
    hover_task: Option<Task<()>>,
    /// 参数提示浮层；`None` 表示未显示。
    pub(crate) signature_help: Option<SignatureHelpPopup>,
    /// 内联幽灵文本（inline completion 建议）。
    pub(crate) ghost_text: Option<GhostText>,
    /// 宿主注入的诊断标记。
    pub(crate) diagnostics: Vec<Diagnostic>,
    /// 诊断/标记行级别缓存代次（setter 变更时递增）。
    severity_epoch: u64,
    /// `(version, epoch, 诊断行级别, marker 行级别)` 缓存；避免每帧重扫全部诊断/标记。
    severity_cache: RefCell<SeverityCache>,
    /// minimap 概览标记桶缓存（版本/代次/视图行数/折叠代次 → 各桶数结果）。
    minimap_marks_cache: RefCell<MinimapMarksCache>,
    /// 查找命中标记桶缓存（修订/当前项/视图行数/折叠/折行宽度 → 各桶数结果）。
    find_marks_cache: RefCell<FindMarksCache>,
    /// 诊断按行分桶缓存（版本/代次 → 行 → 位置与严重级别），避免每帧遍历全部诊断。
    diagnostic_line_cache: RefCell<DiagnosticLineCache>,
    /// 滚动条概览范围装饰桶缓存（模型版本 / 装饰代次 / 行数 → 每桶颜色）。
    overview_decorations_cache: RefCell<OverviewDecorationsCache>,
    /// 范围装饰集合代次（增删改时递增，用于概览缓存失效）。
    decoration_revision: u64,
    /// 宿主注入的问题标记装饰（1 基行列，随编辑跟踪）。
    pub(crate) marker_decorations: Vec<qraft_editor::MarkerDecoration>,
    /// 工作区共享的跨标签文本撤销栈；`None` 时使用模型本地撤销。
    pub(crate) shared_edit_stack: Option<SharedEditStack>,
    /// 宿主注入的语义高亮 token。
    pub(crate) semantic_tokens: Vec<SemanticToken>,
    pub(crate) semantic_highlighting: bool,
    pub(crate) unicode_highlights: Vec<Range<usize>>,
    pub(crate) unicode_highlight: bool,
    /// 视图已同步到的模型版本，用于共享模型多视图按编辑日志移动光标。
    pub(crate) seen_version: u32,
    /// 内置查找/替换栏状态。
    pub(crate) find: find::FindState,
    /// Smart select 扩选栈。
    pub(crate) smart_select: Option<command::SmartSelectState>,
    /// 是否在右侧绘制 minimap。
    pub(crate) show_minimap: bool,
    /// 是否绘制吸顶作用域标题。
    pub(crate) sticky_scroll: bool,
    /// 是否显示滚动条。
    pub(crate) show_scrollbars: bool,
    /// 是否把空格/制表符显示为可见符号。
    pub(crate) render_whitespace: bool,
    /// 是否把控制字符显示为可见符号（`editor.renderControlCharacters`）。
    pub(crate) render_control_characters: bool,
    pub(crate) whitespace_mode: WhitespaceMode,
    pub(crate) cursor_style: CursorStyle,
    pub(crate) cursor_blinking: CursorBlinkStyle,
    /// 光标移动平滑插值（80ms，`editor.cursorSmoothCaretAnimation`）。
    pub(crate) cursor_smooth_caret_animation: bool,
    pub(crate) cursor_glide: RefCell<cursor_glide::CursorGlide>,
    /// 是否绘制行内颜色字面量的色块装饰器。
    pub(crate) color_decorators: bool,
    /// 富装饰类型定义（扩展 `createTextEditorDecorationType`）。
    pub(crate) rich_decoration_types: BTreeMap<String, RichDecorationType>,
    /// 富装饰实例（按类型 key 覆盖）。
    pub(crate) rich_decorations: Vec<RichDecoration>,
    /// 一行内 `before` 富装饰的布局偏移（按 `(模型行, 是否折行首段)` 缓存，供渲染与鼠标命中复用）。
    pub(crate) before_shifts: RefCell<HashMap<(usize, bool), RowShiftLayout>>,
    /// 宿主注入的链接打开回调（仅接收已通过协议白名单的 http/https URL）。
    link_opener: Option<LinkOpener>,
    /// Ctrl/Cmd 修饰键状态，用于绘制链接下划线。
    pub(crate) link_modifier_down: bool,
    /// 按文档版本缓存的可见行 URL 扫描结果。
    pub(crate) link_cache: RefCell<LinkCache>,
    next_decoration_order: usize,
    cursor_blink_started: std::time::Instant,
    cursor_blink_hidden: bool,
    cursor_blink_task: Option<Task<()>>,
    /// 按文档版本缓存的区块标题（`#region` / `MARK:`）。
    pub(crate) section_headers_cache: RefCell<Option<(u32, Rc<Vec<qraft_editor::SectionHeader>>)>>,
    /// 按文档版本缓存的 minimap 采样行。
    pub(crate) minimap_cache: RefCell<Option<MinimapCacheEntry>>,
    /// 最近一次编辑时间：编辑后短窗口内延后 minimap 重建，避免逐键全量重绘画布。
    minimap_refresh_at: Option<std::time::Instant>,
    /// 缩进参考线层级缓存（版本 / tab / 缩进步长）。
    indent_guides_cache: RefCell<Option<IndentGuidesCache>>,
    /// 括号匹配缓存：(版本, 行, 列, 语言签名) → 匹配结果。
    bracket_match_cache: RefCell<Option<BracketMatchCache>>,
    /// 无区块标题时吸顶作用域的缩进回退缓存：(版本, 顶部行, tab 宽) → 头部行。
    sticky_fallback_cache: RefCell<Option<StickyFallbackCache>>,
    pub(crate) rounded_selection: bool,
    pub(crate) highlight_active_indent_guide: bool,
    pub(crate) line_height_ratio: f32,
    pub(crate) mouse_wheel_zoom: bool,
    pub(crate) column_selection_mode: bool,
    pub(crate) zoom: zoom::EditorZoom,
    pub(crate) smooth_scrolling: bool,
    smooth_scroll_task: Option<Task<()>>,
    pub(crate) scroll_on_middle_click: bool,
    pub(crate) multi_cursor_modifier: MultiCursorModifier,
    pub(crate) drag_and_drop: bool,
    pub(crate) selection_highlight_max_length: usize,
    pub(crate) scroll_beyond_last_line: bool,
    pub(crate) middle_scroll: Option<middle_scroll::MiddleScroll>,
    middle_scroll_task: Option<Task<()>>,
    progress: Option<EditorProgress>,
    next_progress_reporter: u64,
    progress_task: Option<Task<()>>,
    /// 行间视图空白区（view zones）。
    pub(crate) view_zones: qraft_editor::ViewZones,
    /// 是否自动高亮与当前选区相同的其余文本（Monaco `selectionHighlight`）。
    pub(crate) selection_highlight: bool,
    selection_highlights: RefCell<SelectionHighlightCache>,
    /// 正在后台分词的（版本、语言、缩进），避免重复调度。
    tokenize_inflight: Option<(u32, String, usize)>,
    /// 已同步到本视图的模型折叠代次。
    folding_generation: u64,
    wrap_cache: RefCell<WrapCache>,
    max_line_columns_cache: RefCell<Option<(u32, usize, usize)>>,
    /// 按模型版本缓存的文档指标（字符数 / 字节数 / 行尾），避免状态栏每帧整篇扫描。
    document_metrics_cache: RefCell<Option<DocumentMetrics>>,
}

/// 文档派生指标快照；`version` 与模型版本对齐，用于失效判断。
#[derive(Clone, Copy)]
struct DocumentMetrics {
    version: u32,
    char_count: usize,
    byte_len: usize,
    eol: qraft_editor::Eol,
}

impl EventEmitter<InputEvent> for CodeEditorState {}

impl CodeEditorState {
    /// 创建带独立模型的编辑器状态。
    #[must_use]
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self::from_model(EditorModel::new("", "text"), window, cx)
    }

    /// 绑定一个共享模型（Monaco 式多视图）。
    #[must_use]
    pub fn from_model(model: EditorModel, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut folding = FoldingModel::default();
        let folding_generation;
        let seen_version;
        {
            let inner = model.borrow();
            folding.update(
                inner.text.folding().regions.ranges().to_vec(),
                inner.text.document().line_count(),
            );
            folding_generation = inner.text.folding_generation();
            seen_version = inner.text.version();
        }
        model.register_view(cx.weak_entity());
        let mut state = Self {
            model,
            selections: vec![Selection::caret(ModelPosition::default())],
            cursor_history: CursorHistory::default(),
            focus_handle: cx.focus_handle(),
            cursor_blink_focused: false,
            _focus_subscriptions: Vec::new(),
            placeholder: gpui::SharedString::default(),
            line_numbers: true,
            soft_wrap: false,
            wrapping_indent: WrappingIndent::Same,
            indent_guides: true,
            read_only: false,
            builder_readonly: false,
            disabled: false,
            lsp: Lsp::default(),
            folding,
            scroll_top: px(0.),
            scroll_left: px(0.),
            frame: EditorFrame::default(),
            range_decorations: BTreeMap::new(),
            text_decorations: BTreeMap::new(),
            match_highlights: Vec::new(),
            next_decoration_id: 0,
            ime_marked: None,
            ime_session_counter: 0,
            ime_active_session: None,
            ime_change_session: None,
            drag_anchor: None,
            word_select_start: None,
            line_select_start: None,
            column_anchor: None,
            drag_text_selection: None,
            drag_text_origin: None,
            drag_text_moved: false,
            gutter_select_start: None,
            snippet_session: None,
            injected_by_line: BTreeMap::new(),
            measured: false,
            single_line: false,
            completion: None,
            completion_request: 0,
            hover: None,
            hover_position: None,
            hover_task: None,
            signature_help: None,
            ghost_text: None,
            diagnostics: Vec::new(),
            severity_epoch: 0,
            severity_cache: RefCell::new(None),
            minimap_marks_cache: RefCell::new(None),
            find_marks_cache: RefCell::new(None),
            diagnostic_line_cache: RefCell::new(None),
            overview_decorations_cache: RefCell::new(None),
            decoration_revision: 0,
            marker_decorations: Vec::new(),
            shared_edit_stack: None,
            semantic_tokens: Vec::new(),
            semantic_highlighting: true,
            unicode_highlights: Vec::new(),
            unicode_highlight: true,
            seen_version,
            find: find::FindState::default(),
            smart_select: None,
            show_minimap: false,
            sticky_scroll: false,
            show_scrollbars: true,
            render_whitespace: false,
            render_control_characters: false,
            whitespace_mode: WhitespaceMode::None,
            cursor_style: CursorStyle::Line,
            cursor_blinking: CursorBlinkStyle::Blink,
            cursor_smooth_caret_animation: true,
            cursor_glide: RefCell::new(cursor_glide::CursorGlide::default()),
            color_decorators: true,
            rich_decoration_types: BTreeMap::new(),
            rich_decorations: Vec::new(),
            before_shifts: RefCell::new(HashMap::new()),
            link_opener: None,
            link_modifier_down: false,
            link_cache: RefCell::new(LinkCache::default()),
            next_decoration_order: 0,
            cursor_blink_started: std::time::Instant::now(),
            cursor_blink_hidden: false,
            cursor_blink_task: None,
            section_headers_cache: RefCell::new(None),
            minimap_cache: RefCell::new(None),
            minimap_refresh_at: None,
            indent_guides_cache: RefCell::new(None),
            bracket_match_cache: RefCell::new(None),
            sticky_fallback_cache: RefCell::new(None),
            rounded_selection: true,
            highlight_active_indent_guide: true,
            line_height_ratio: 1.5,
            mouse_wheel_zoom: false,
            column_selection_mode: false,
            zoom: zoom::EditorZoom::default(),
            smooth_scrolling: false,
            smooth_scroll_task: None,
            scroll_on_middle_click: false,
            multi_cursor_modifier: MultiCursorModifier::Alt,
            drag_and_drop: true,
            selection_highlight_max_length: 200,
            scroll_beyond_last_line: true,
            middle_scroll: None,
            middle_scroll_task: None,
            progress: None,
            next_progress_reporter: 0,
            progress_task: None,
            view_zones: qraft_editor::ViewZones::default(),
            selection_highlight: true,
            selection_highlights: RefCell::new(SelectionHighlightCache::default()),
            tokenize_inflight: None,
            folding_generation,
            wrap_cache: RefCell::new(WrapCache::default()),
            max_line_columns_cache: RefCell::new(None),
            document_metrics_cache: RefCell::new(None),
        };
        let focus_in = cx.on_focus_in(&state.focus_handle, window, |state, _window, cx| {
            if !state.cursor_blink_focused {
                state.cursor_blink_focused = true;
                state.restart_cursor_blink(cx);
                cx.notify();
            }
        });
        let focus_out =
            cx.on_focus_out(&state.focus_handle, window, |state, _event, _window, cx| {
                if state.cursor_blink_focused {
                    state.cursor_blink_focused = false;
                    state.cursor_blink_task = None;
                    state.cursor_blink_hidden = false;
                    cx.notify();
                }
            });
        state._focus_subscriptions = vec![focus_in, focus_out];
        state
    }

    /// 返回底层共享模型句柄。
    #[must_use]
    pub fn model(&self) -> EditorModel {
        self.model.clone()
    }

    /// 行号是否显示。
    pub fn line_number(mut self, line_numbers: bool) -> Self {
        self.line_numbers = line_numbers;
        self
    }

    /// 是否显示右侧 minimap。
    pub const fn minimap(mut self, show: bool) -> Self {
        self.show_minimap = show;
        self
    }

    /// 是否显示吸顶作用域标题。
    pub const fn sticky_scroll(mut self, show: bool) -> Self {
        self.sticky_scroll = show;
        self
    }

    /// 是否显示滚动条。
    pub const fn scrollbars(mut self, show: bool) -> Self {
        self.show_scrollbars = show;
        self
    }

    /// 绑定工作区共享的跨标签撤销栈。
    pub fn shared_edit_stack(mut self, stack: SharedEditStack) -> Self {
        self.shared_edit_stack = Some(stack);
        self
    }

    /// 是否显示空白字符。
    pub const fn render_whitespace(mut self, show: bool) -> Self {
        self.render_whitespace = show;
        self
    }

    /// 是否高亮与当前选区相同的其余文本。
    pub const fn selection_highlight(mut self, show: bool) -> Self {
        self.selection_highlight = show;
        self
    }

    /// 读取当前视图选项。
    #[must_use]
    pub const fn options(&self) -> EditorOptions {
        EditorOptions {
            line_numbers: self.line_numbers,
            soft_wrap: self.soft_wrap,
            wrapping_indent: self.wrapping_indent,
            indent_guides: self.indent_guides,
            minimap: self.show_minimap,
            sticky_scroll: self.sticky_scroll,
            scrollbars: self.show_scrollbars,
            render_whitespace: self.render_whitespace,
            render_control_characters: self.render_control_characters,
            whitespace_mode: self.whitespace_mode,
            selection_highlight: self.selection_highlight,
            cursor_style: self.cursor_style,
            cursor_blinking: self.cursor_blinking,
            color_decorators: self.color_decorators,
            rounded_selection: self.rounded_selection,
            highlight_active_indent_guide: self.highlight_active_indent_guide,
            line_height_ratio: self.line_height_ratio,
            mouse_wheel_zoom: self.mouse_wheel_zoom,
            smooth_scrolling: self.smooth_scrolling,
            semantic_highlighting: self.semantic_highlighting,
            unicode_highlight: self.unicode_highlight,
            scroll_on_middle_click: self.scroll_on_middle_click,
            multi_cursor_modifier: self.multi_cursor_modifier,
            drag_and_drop: self.drag_and_drop,
            selection_highlight_max_length: self.selection_highlight_max_length,
            scroll_beyond_last_line: self.scroll_beyond_last_line,
            single_line: self.single_line,
            read_only: self.read_only,
        }
    }

    /// 一次性应用视图选项。
    pub fn set_options(&mut self, options: EditorOptions, cx: &mut Context<Self>) {
        self.line_numbers = options.line_numbers;
        self.soft_wrap = options.soft_wrap;
        self.wrapping_indent = options.wrapping_indent;
        self.indent_guides = options.indent_guides;
        self.show_minimap = options.minimap;
        self.sticky_scroll = options.sticky_scroll;
        self.show_scrollbars = options.scrollbars;
        self.render_whitespace = options.render_whitespace;
        self.render_control_characters = options.render_control_characters;
        self.whitespace_mode = options.whitespace_mode;
        self.selection_highlight = options.selection_highlight;
        self.cursor_style = options.cursor_style;
        self.cursor_blinking = options.cursor_blinking;
        self.color_decorators = options.color_decorators;
        self.rounded_selection = options.rounded_selection;
        self.highlight_active_indent_guide = options.highlight_active_indent_guide;
        self.line_height_ratio = if options.line_height_ratio > 0.0 {
            options.line_height_ratio
        } else {
            1.5
        };
        self.mouse_wheel_zoom = options.mouse_wheel_zoom;
        self.smooth_scrolling = options.smooth_scrolling;
        self.semantic_highlighting = options.semantic_highlighting;
        self.unicode_highlight = options.unicode_highlight;
        self.scroll_on_middle_click = options.scroll_on_middle_click;
        self.multi_cursor_modifier = options.multi_cursor_modifier;
        self.drag_and_drop = options.drag_and_drop;
        self.selection_highlight_max_length = options.selection_highlight_max_length;
        self.scroll_beyond_last_line = options.scroll_beyond_last_line;
        self.single_line = options.single_line;
        self.read_only = options.read_only;
        self.restart_cursor_blink(cx);
        if self.soft_wrap {
            self.scroll_left = px(0.);
        }
        self.clamp_scroll();
        cx.notify();
    }

    /// 单行模式（用于重命名/标题等内联输入框）。
    pub const fn single_line(mut self, single: bool) -> Self {
        self.single_line = single;
        self
    }

    /// 设置逻辑语言（同时更新语法高亮与注释规则）。
    pub fn language(self, language: impl Into<gpui::SharedString>) -> Self {
        let language = language.into();
        self.model.set_language(language.as_ref());
        self.model.set_syntax(language.as_ref());
        self
    }

    /// 占位文本。
    pub fn placeholder(mut self, placeholder: impl Into<gpui::SharedString>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// 初始内容（构造期使用，不记录撤销）。
    pub fn default_value(mut self, value: impl Into<gpui::SharedString>) -> Self {
        let value = value.into();
        self.reset_text_without_events(value.as_ref());
        self
    }

    fn reset_text_without_events(&mut self, text: &str) {
        let mut inner = self.model.borrow_mut();
        let eol = qraft_editor::Eol::of(text);
        inner.text.document_mut().eol = eol;
        inner.text.reset(text);
        inner.tokens = syntax::SyntaxCache::default();
        inner.tokens_ready_once = false;
        let version = inner.text.version();
        drop(inner);
        self.seen_version = version;
        self.selections = vec![Selection::caret(ModelPosition::default())];
        self.scroll_top = px(0.);
        self.scroll_left = px(0.);
        self.ime_marked = None;
        self.refresh_folding();
    }

    // ============================================================
    // 文本与选区 API（与现有工具调用兼容）
    // ============================================================

    #[must_use]
    pub fn value(&self) -> gpui::SharedString {
        self.model.value()
    }

    #[must_use]
    pub fn text(&self) -> gpui::SharedString {
        self.model.value()
    }

    #[must_use]
    pub fn version(&self) -> u32 {
        self.model.version()
    }

    /// 当前文档字节长度（按模型版本缓存，不复制文本）。
    #[must_use]
    pub fn document_byte_len(&self) -> usize {
        self.document_metrics().byte_len
    }

    /// 当前文档字符数（Unicode 标量，按当前行尾口径与 `value().chars().count()` 等价；
    /// 按模型版本缓存，复用行首偏移索引）。
    #[must_use]
    pub fn document_char_count(&self) -> usize {
        self.document_metrics().char_count
    }

    /// 当前文档行尾（不复制文本）。
    #[must_use]
    pub fn document_eol(&self) -> qraft_editor::Eol {
        self.document_metrics().eol
    }

    fn document_metrics(&self) -> DocumentMetrics {
        let version = self.model.version();
        if let Some(cached) = *self.document_metrics_cache.borrow()
            && cached.version == version
        {
            return cached;
        }
        let metrics = {
            let inner = self.model.borrow();
            let document = inner.text.document();
            // `char_len()` 按归一化后的 LF 统计行尾；CRLF 文档每个换行多一个 `\r` 字符，
            // 补回后与状态栏旧口径 `value().chars().count()` 完全一致。
            let crlf_extra = if document.eol == qraft_editor::Eol::Crlf {
                document.line_count().saturating_sub(1)
            } else {
                0
            };
            DocumentMetrics {
                version,
                char_count: document.char_len() + crlf_extra,
                byte_len: document.cached_byte_len(),
                eol: document.eol,
            }
        };
        *self.document_metrics_cache.borrow_mut() = Some(metrics);
        metrics
    }

    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.model.is_dirty()
    }

    pub fn mark_saved(&mut self) {
        self.model.mark_saved();
    }

    /// 程序化替换全文：静默、清空撤销与选区并回到顶部（对应 gpui-base `set_value`）。
    pub fn set_value(
        &mut self,
        value: impl Into<gpui::SharedString>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let value = value.into();
        self.reset_text_without_events(value.as_ref());
        let me = cx.entity();
        self.notify_other_views(cx, None, Some(me.entity_id()), true);
        self.maybe_schedule_tokenize(cx);
        cx.notify();
    }

    /// 可撤销地替换全文并重置选区（对应 gpui-base `replace_all`）。
    pub fn replace_all(
        &mut self,
        value: impl Into<gpui::SharedString>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_read_only() || self.disabled {
            return;
        }
        let value = value.into();
        {
            let mut inner = self.model.borrow_mut();
            let eol = qraft_editor::Eol::of(value.as_ref());
            inner.text.document_mut().eol = eol;
            inner.text.set_text(value.as_ref());
            inner
                .text
                .set_selection(Selection::caret(ModelPosition::default()));
        }
        self.selections = vec![Selection::caret(ModelPosition::default())];
        self.scroll_top = px(0.);
        self.scroll_left = px(0.);
        self.after_model_changed(cx, true);
    }

    /// 用给定替换文本批量替换 `value()`/`cursor()` 口径的字节区间（重命名符号等），
    /// 全部变更合并为单个撤销步骤；区间非法或只读时不修改并返回 `false`。
    pub fn replace_byte_ranges(
        &mut self,
        ranges: &[Range<usize>],
        replacement: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        if ranges.is_empty() || self.is_read_only() || self.disabled {
            return false;
        }
        let (applied, selections) = {
            let mut inner = self.model.borrow_mut();
            let eol = inner.text.eol();
            let edits: Vec<qraft_editor::Replace> = {
                let document = inner.text.document();
                let byte_len = document.cached_byte_len();
                ranges
                    .iter()
                    .filter(|range| range.start < range.end && range.end <= byte_len)
                    .map(|range| {
                        let start = document.byte_offset_to_position_with_eol(range.start, eol);
                        let end = document.byte_offset_to_position_with_eol(range.end, eol);
                        qraft_editor::Replace::new(start, end, replacement)
                    })
                    .collect()
            };
            if edits.is_empty() {
                return false;
            }
            inner.text.set_selections_for_edit(self.selections.clone());
            let applied = inner.text.apply_edits(edits);
            (applied, inner.text.selections().to_vec())
        };
        if applied.is_empty() {
            return false;
        }
        self.selections = selections;
        self.clamp_selections();
        self.after_model_changed(cx, true);
        true
    }

    /// 用给定文本替换当前选区（可撤销）。
    pub fn replace(
        &mut self,
        text: impl Into<gpui::SharedString>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_read_only() || self.disabled {
            return;
        }
        let text = text.into();
        self.edit_text(cx, |model| model.insert(text.as_ref()));
    }

    /// 复制当前选区/空光标整行（对齐 `getPlainTextToCopy`）。
    pub fn clipboard_copy_text(
        &mut self,
        empty_selection_clipboard: bool,
    ) -> qraft_editor::CopiedText {
        let mut inner = self.model.borrow_mut();
        inner.text.set_selections_for_edit(self.selections.clone());
        inner.text.copy_text(empty_selection_clipboard)
    }

    /// 粘贴文本：列块粘贴、多光标分发、自动缩进与普通粘贴。
    pub fn paste_text(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        if self.is_read_only() || self.disabled {
            return false;
        }
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let is_column = {
            let mut inner = self.model.borrow_mut();
            inner.text.set_selections_for_edit(self.selections.clone());
            inner.text.is_column_selection()
        };
        let changed = if is_column && normalized.contains('\n') {
            let tab_size = self.model.tab_size();
            self.model_op(cx, |model| {
                model.paste_column_block(&normalized, tab_size, false)
            })
        } else if self.selections.len() > 1 {
            let lines: Vec<String> = normalized.split('\n').map(str::to_string).collect();
            if lines.len() == self.selections.len() {
                self.model_op(cx, |model| model.insert_per_selection(&lines))
            } else {
                self.model_op(cx, |model| {
                    model
                        .paste_with_auto_indent(&normalized, qraft_editor::AutoIndentStrategy::Full)
                })
            }
        } else if self.single_line && normalized.contains('\n') {
            let filtered = normalized.replace(['\n', '\r'], "");
            self.insert_text(&filtered, cx);
            true
        } else {
            self.model_op(cx, |model| {
                model.paste_with_auto_indent(&normalized, qraft_editor::AutoIndentStrategy::Full)
            })
        };
        if changed {
            input::reveal_caret(self, cx);
        }
        changed
    }

    /// 在当前选区插入文本（可撤销）。
    pub fn insert_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.is_read_only() || self.disabled {
            return;
        }
        if self.single_line && text.contains(['\n', '\r']) {
            let filtered = text.replace(['\n', '\r'], "");
            self.edit_text(cx, |model| model.insert(&filtered));
        } else {
            self.edit_text(cx, |model| model.insert(text));
        }
    }

    pub fn backspace(&mut self, cx: &mut Context<Self>) {
        if self.is_read_only() || self.disabled {
            return;
        }
        self.edit_text(cx, TextModel::backspace);
    }

    pub fn delete_forward(&mut self, cx: &mut Context<Self>) {
        if self.is_read_only() || self.disabled {
            return;
        }
        self.edit_text(cx, TextModel::delete_forward);
    }

    /// 文档是否含有非常规行终止符（U+2028 / U+2029）。
    #[must_use]
    pub fn has_unusual_line_terminators(&self) -> bool {
        self.model.borrow().text.has_unusual_line_terminators()
    }

    /// 删除全部非常规行终止符，作为一步可撤销编辑。
    pub fn remove_unusual_line_terminators(&mut self, cx: &mut Context<Self>) -> bool {
        self.model_op(cx, TextModel::remove_unusual_line_terminators)
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) {
        if self.is_read_only() || self.disabled {
            return;
        }
        if let Some(stack) = self.shared_edit_stack.clone()
            && !stack.is_applying()
            && stack.undo(self, cx)
        {
            return;
        }
        let (before, changed) = {
            let mut inner = self.model.borrow_mut();
            inner.text.set_selections_for_edit(self.selections.clone());
            let changed = inner.text.undo();
            (inner.text.selections().to_vec(), changed)
        };
        if changed {
            self.selections = before;
            self.after_model_changed(cx, true);
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if self.is_read_only() || self.disabled {
            return;
        }
        if let Some(stack) = self.shared_edit_stack.clone()
            && !stack.is_applying()
            && stack.redo(self, cx)
        {
            return;
        }
        let (after, changed) = {
            let mut inner = self.model.borrow_mut();
            inner.text.set_selections_for_edit(self.selections.clone());
            let changed = inner.text.redo();
            (inner.text.selections().to_vec(), changed)
        };
        if changed {
            self.selections = after;
            self.after_model_changed(cx, true);
        }
    }

    /// 共享撤销栈回写文本：替换内容、重置选区并同步全部视图（不记录本地撤销）。
    pub(crate) fn apply_shared_undo_text(
        &mut self,
        text: &str,
        selection: Option<Selection>,
        cx: &mut Context<Self>,
    ) {
        if self.is_read_only() || self.disabled {
            return;
        }
        {
            let mut inner = self.model.borrow_mut();
            if inner.text.text() == text {
                return;
            }
            inner.text.replace_text_preserving_history(text);
        }
        self.selections =
            vec![selection.unwrap_or_else(|| Selection::caret(ModelPosition::default()))];
        self.clamp_selections();
        self.after_model_changed(cx, true);
    }

    fn edit_text(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut TextModel)) {
        let selections = {
            let mut inner = self.model.borrow_mut();
            inner.text.set_selections_for_edit(self.selections.clone());
            edit(&mut inner.text);
            inner.text.selections().to_vec()
        };
        self.selections = selections;
        self.after_model_changed(cx, true);
    }

    /// 光标撤销（Ctrl+U）：回到上一次只移动光标前的选区。
    pub fn cursor_undo(&mut self, cx: &mut Context<Self>) -> bool {
        let current = self.selections.clone();
        let Some(previous) = self.cursor_history.undo(current) else {
            return false;
        };
        self.selections = previous;
        self.normalize_state_selections();
        input::reveal_caret(self, cx);
        cx.notify();
        true
    }

    /// 光标重做（Ctrl+Shift+U）。
    pub fn cursor_redo(&mut self, cx: &mut Context<Self>) -> bool {
        let current = self.selections.clone();
        let Some(next) = self.cursor_history.redo(current) else {
            return false;
        };
        self.selections = next;
        self.normalize_state_selections();
        input::reveal_caret(self, cx);
        cx.notify();
        true
    }

    /// 在模型上执行光标命令并把结果同步回视图，同时记录光标撤销历史。
    pub(crate) fn cursor_model_op(
        &mut self,
        cx: &mut Context<Self>,
        op: impl FnOnce(&mut TextModel),
    ) -> bool {
        let before = self.selections.clone();
        let after = {
            let mut inner = self.model.borrow_mut();
            inner.text.set_selections_for_edit(before.clone());
            op(&mut inner.text);
            inner.text.selections().to_vec()
        };
        if after == before {
            return false;
        }
        self.cursor_history.record(before);
        self.selections = after;
        self.normalize_state_selections();
        self.restart_cursor_blink(cx);
        input::reveal_caret(self, cx);
        cx.notify();
        true
    }

    /// 在模型上执行返回是否变更的操作，并同步选区与视图。
    pub(crate) fn model_op(
        &mut self,
        cx: &mut Context<Self>,
        op: impl FnOnce(&mut TextModel) -> bool,
    ) -> bool {
        if !self.editable() {
            return false;
        }
        let (changed, selections) = {
            let mut inner = self.model.borrow_mut();
            inner.text.set_selections_for_edit(self.selections.clone());
            let changed = op(&mut inner.text);
            (changed, inner.text.selections().to_vec())
        };
        if changed {
            self.selections = selections;
            self.clamp_selections();
            self.after_model_changed(cx, true);
        }
        changed
    }

    /// 归一化当前视图选区（合并重叠）。
    pub(crate) fn normalize_state_selections(&mut self) {
        if self.selections.is_empty() {
            self.selections
                .push(Selection::caret(ModelPosition::default()));
            return;
        }
        let mut selections = std::mem::take(&mut self.selections);
        let mut last_added = selections.len().saturating_sub(1);
        qraft_editor::normalize_selections(&mut selections, &mut last_added);
        self.selections = selections;
        self.clamp_selections();
    }

    /// 单个选区对应的文本（供复制/查找使用）。
    pub(crate) fn selection_text(&self, selection: Selection) -> String {
        let inner = self.model.borrow();
        let document = inner.text.document();
        let text = document.text_lf_cached();
        let start = char_to_byte_offset(&text, document.position_to_offset(selection.start()));
        let end = char_to_byte_offset(&text, document.position_to_offset(selection.end()));
        text.get(start..end).unwrap_or_default().to_string()
    }

    /// 大文档在后台预分词全文；普通按键编辑保留已有增量缓存，不触发后台任务。
    pub(crate) fn maybe_schedule_tokenize(&mut self, cx: &mut Context<Self>) {
        let line_count = self.model.line_count();
        if line_count < 512 || !self.model.needs_background_tokenize() {
            return;
        }
        let (version, language, tab_size, lines) = self.model.tokenize_snapshot();
        let key = (version, language.clone(), tab_size);
        if self.tokenize_inflight.as_ref() == Some(&key) {
            return;
        }
        self.tokenize_inflight = Some(key);
        let model = self.model.clone();
        let language_for_task = language.clone();
        let weak = cx.weak_entity();
        let my_id = weak.entity_id();
        cx.spawn(async move |_, async_cx| {
            let doc = async_cx
                .background_spawn(async move {
                    syntax::tokenize_document(&lines, &language_for_task, tab_size, |line| {
                        model::expand_tabs(line, tab_size)
                    })
                })
                .await;
            let adopted = model.adopt_background_tokens(version, &language, tab_size, doc);
            let _ = weak.update(async_cx, |state, cx| {
                state.tokenize_inflight = None;
                if adopted {
                    let views = state.model.views();
                    for view in views {
                        // 当前视图已在本 update 租约内，重入更新会 panic；只通知其它共享视图。
                        if view.entity_id() == my_id {
                            continue;
                        }
                        let _ = view.update(cx, |_view_state, cx| cx.notify());
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// 按模型编辑日志把本视图选区移动到新版本（其他视图编辑后的同步）。
    pub(crate) fn sync_view_with_model(&mut self) {
        let (version, edits, byte_edits, byte_len) = {
            let inner = self.model.borrow();
            let version = inner.text.version();
            let edits = inner
                .text
                .edits_since(self.seen_version)
                .map(|edits| edits.collect::<Vec<_>>());
            let byte_edits = inner
                .text
                .byte_edits_since(self.seen_version)
                .map(|edits| edits.collect::<Vec<_>>());
            let byte_len = inner.text.document().byte_len();
            (version, edits, byte_edits, byte_len)
        };
        if version == self.seen_version {
            return;
        }
        if let Some(edits) = &edits {
            let mut selections = self.selections.clone();
            for &(start, end, new_end) in edits {
                for selection in &mut selections {
                    selection.anchor =
                        qraft_editor::tracked(selection.anchor, start, end, new_end, false);
                    selection.head =
                        qraft_editor::tracked(selection.head, start, end, new_end, false);
                }
            }
            self.selections = selections;
        }
        self.track_injected_texts(edits.as_deref());
        self.track_view_zones(edits.as_deref());
        self.track_decorations_with_edits(byte_edits.as_deref(), byte_len);
        self.clamp_selections();
        self.seen_version = version;
    }

    /// 按编辑日志移动按行存储的注入文本；日志不可用时仅夹到文档边界。
    fn track_injected_texts(
        &mut self,
        edits: Option<&[(ModelPosition, ModelPosition, ModelPosition)]>,
    ) {
        if self.injected_by_line.is_empty() {
            return;
        }
        let mut moved = Vec::new();
        for set in self.injected_by_line.values() {
            for injected in set.entries() {
                let mut position = ModelPosition::new(injected.line, injected.column);
                if let Some(edits) = edits {
                    for &(start, end, new_end) in edits {
                        position = qraft_editor::tracked(position, start, end, new_end, false);
                    }
                }
                let mut injected = injected.clone();
                injected.line = position.line;
                injected.column = position.column;
                moved.push(injected);
            }
        }
        let line_lengths: Vec<usize> = {
            let inner = self.model.borrow();
            inner
                .text
                .document()
                .lines()
                .iter()
                .map(|line| line.chars().count())
                .collect()
        };
        self.injected_by_line.clear();
        let last_line = line_lengths.len().saturating_sub(1);
        for mut injected in moved {
            let line = injected.line.min(last_line);
            let max_column = line_lengths.get(line).copied().unwrap_or(0);
            injected.line = line;
            injected.column = injected.column.min(max_column);
            self.injected_by_line
                .entry(line)
                .or_default()
                .push(injected);
        }
    }

    /// 按编辑日志移动视图空白区锚点。
    fn track_view_zones(
        &mut self,
        edits: Option<&[(ModelPosition, ModelPosition, ModelPosition)]>,
    ) {
        if let Some(edits) = edits {
            for &(start, end, new_end) in edits {
                self.view_zones.track_edit(start, end, new_end);
            }
        }
    }

    /// 按编辑日志移动问题标记装饰范围（`NeverGrowsWhenTypingAtEdges`）。
    fn track_marker_decorations(
        &mut self,
        edits: Option<&[(ModelPosition, ModelPosition, ModelPosition)]>,
    ) {
        let Some(edits) = edits else {
            return;
        };
        for &(start, end, new_end) in edits {
            for decoration in &mut self.marker_decorations {
                decoration.start =
                    qraft_editor::folding::tracked(decoration.start, start, end, new_end, false);
                decoration.end =
                    qraft_editor::folding::tracked(decoration.end, start, end, new_end, true)
                        .max(decoration.start);
            }
        }
    }

    /// 添加行后视图空白区（`after_line` 为 `None` 时位于第一行之上）。
    pub fn add_view_zone(
        &mut self,
        after_line: Option<usize>,
        height: f32,
        cx: &mut Context<Self>,
    ) -> u32 {
        let id = self
            .view_zones
            .add(after_line.map(|line| ModelPosition::new(line, 0)), height);
        self.clamp_scroll();
        cx.notify();
        id
    }

    /// 在指定行上方添加视图空白区。
    pub fn add_view_zone_before(
        &mut self,
        line: usize,
        height: f32,
        cx: &mut Context<Self>,
    ) -> u32 {
        let id = self.view_zones.add_before(line, height);
        self.clamp_scroll();
        cx.notify();
        id
    }

    /// 移除视图空白区。
    pub fn remove_view_zone(&mut self, id: u32, cx: &mut Context<Self>) {
        self.view_zones.remove(id);
        self.clamp_scroll();
        cx.notify();
    }

    /// 当前视图空白区。
    #[must_use]
    pub fn view_zones(&self) -> &[qraft_editor::ViewZone] {
        self.view_zones.zones()
    }

    /// 按字节编辑日志移动范围/文本装饰与匹配高亮；无日志时仅夹到文档边界。
    fn track_decorations_with_edits(
        &mut self,
        edits: Option<&[(usize, usize, usize)]>,
        byte_len: usize,
    ) {
        let track = |range: &Range<usize>| {
            let mut start = range.start.min(byte_len);
            let mut end = range.end.min(byte_len);
            if let Some(edits) = edits {
                for &(edit_start, edit_end, new_end) in edits {
                    start = qraft_editor::track_offset(start, edit_start, edit_end, new_end, true);
                    end = qraft_editor::track_offset(end, edit_start, edit_end, new_end, false);
                }
            }
            start = start.min(byte_len);
            end = end.min(byte_len);
            if start > end {
                start = end;
            }
            start..end
        };
        for decorations in self.range_decorations.values_mut() {
            for decoration in decorations {
                let range = track(decoration.range());
                decoration.set_range(range);
            }
        }
        for decorations in self.text_decorations.values_mut() {
            for decoration in decorations {
                let range = track(decoration.range());
                decoration.set_range(range);
            }
        }
        for (range, _) in &mut self.match_highlights {
            *range = track(range);
        }
        for token in &mut self.semantic_tokens {
            token.range = track(&token.range);
        }
        for range in &mut self.unicode_highlights {
            *range = track(range);
        }
        if let Some(scope) = &mut self.find.scope {
            *scope = track(scope);
        }
    }

    fn after_model_changed(&mut self, cx: &mut Context<Self>, emit_change: bool) {
        self.cursor_history.clear();
        self.ghost_text = None;
        self.restart_cursor_blink(cx);
        {
            let inner = self.model.borrow();
            let byte_edits = inner
                .text
                .byte_edits_since(self.seen_version)
                .map(|edits| edits.collect::<Vec<_>>());
            let position_edits = inner
                .text
                .edits_since(self.seen_version)
                .map(|edits| edits.collect::<Vec<_>>());
            let byte_len = inner.text.document().byte_len();
            drop(inner);
            self.track_injected_texts(position_edits.as_deref());
            self.track_view_zones(position_edits.as_deref());
            self.track_marker_decorations(position_edits.as_deref());
            self.track_decorations_with_edits(byte_edits.as_deref(), byte_len);
        }
        self.refresh_folding();
        self.smart_select = None;
        if self.find.open {
            self.recompute_find(cx);
        }
        let me = cx.entity();
        let my_id = me.entity_id();
        let views = self.model.views();
        for view in views {
            if view.entity_id() == my_id {
                continue;
            }
            let _ = view.update(cx, |state, cx| {
                state.cursor_history.clear();
                state.ghost_text = None;
                state.sync_view_with_model();
                state.refresh_folding();
                state.smart_select = None;
                if state.find.open {
                    state.recompute_find(cx);
                }
                if emit_change {
                    cx.emit(InputEvent::Change);
                }
                cx.notify();
            });
        }
        if emit_change {
            cx.emit(InputEvent::Change);
        }
        self.seen_version = self.model.version();
        self.maybe_schedule_tokenize(cx);
        self.minimap_refresh_at = Some(std::time::Instant::now());
        cx.notify();
    }

    fn notify_other_views(
        &mut self,
        cx: &mut Context<Self>,
        _skip: Option<gpui::EntityId>,
        current: Option<gpui::EntityId>,
        emit_change: bool,
    ) {
        let views = self.model.views();
        for view in views {
            if current.is_some_and(|id| view.entity_id() == id) {
                continue;
            }
            let _ = view.update(cx, |state, cx| {
                state.sync_view_with_model();
                state.ghost_text = None;
                state.refresh_folding();
                if emit_change {
                    cx.emit(InputEvent::Change);
                }
                cx.notify();
            });
        }
    }

    pub(crate) fn clamp_selections(&mut self) {
        let inner = self.model.borrow();
        let document = inner.text.document();
        for selection in &mut self.selections {
            selection.anchor = qraft_editor::selection::clamp_position(document, selection.anchor);
            selection.head = qraft_editor::selection::clamp_position(document, selection.head);
        }
        if self.selections.is_empty() {
            self.selections
                .push(Selection::caret(ModelPosition::default()));
        }
    }

    #[must_use]
    pub fn selections(&self) -> &[Selection] {
        &self.selections
    }

    #[must_use]
    pub fn primary_selection(&self) -> Selection {
        self.selections
            .first()
            .copied()
            .unwrap_or_else(|| Selection::caret(ModelPosition::default()))
    }

    pub fn set_selections_raw(&mut self, mut selections: Vec<Selection>, cx: &mut Context<Self>) {
        if selections.is_empty() {
            selections.push(Selection::caret(ModelPosition::default()));
        }
        let inner = self.model.borrow();
        let document = inner.text.document();
        for selection in &mut selections {
            selection.anchor = qraft_editor::selection::clamp_position(document, selection.anchor);
            selection.head = qraft_editor::selection::clamp_position(document, selection.head);
        }
        drop(inner);
        let mut last_added = selections.len() - 1;
        qraft_editor::normalize_selections(&mut selections, &mut last_added);
        self.selections = selections;
        cx.notify();
    }

    /// 设置单个选区（char 位置）。
    pub fn set_selection_raw(&mut self, selection: Selection, cx: &mut Context<Self>) {
        self.set_selections_raw(vec![selection], cx);
    }

    /// 按 UTF-8 字节范围设置选区（与 gpui-base 调用约定一致）。
    pub fn set_selected_range(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        let start = self.model.byte_offset_to_position(range.start);
        let end = self.model.byte_offset_to_position(range.end);
        self.selections = vec![Selection {
            anchor: start,
            head: end,
        }];
        cx.notify();
    }

    #[must_use]
    pub fn selected_range(&self) -> Range<usize> {
        self.model.selection_byte_range(self.primary_selection())
    }

    #[must_use]
    pub fn selected_text(&self) -> gpui::SharedString {
        let range = self.selected_range();
        let value = self.model.value();
        value.get(range).unwrap_or_default().to_string().into()
    }

    #[must_use]
    pub fn cursor(&self) -> usize {
        let head = self.primary_selection().head;
        self.model.position_to_byte(head)
    }

    #[must_use]
    pub fn cursor_position(&self) -> Position {
        Position::from(self.primary_selection().head)
    }

    pub fn set_cursor_position(
        &mut self,
        position: impl types::IntoEditorPosition,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let position = position.into_editor_position();
        self.set_selection_raw(Selection::caret(position), cx);
        self.focus(window, cx);
    }

    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        let end = self.model.borrow().text.document().last_position();
        self.selections = vec![Selection {
            anchor: ModelPosition::default(),
            head: end,
        }];
        cx.notify();
    }

    pub fn add_selection(&mut self, range: Range<usize>, cx: &mut Context<Self>) {
        let start = self.model.byte_offset_to_position(range.start);
        let end = self.model.byte_offset_to_position(range.end);
        self.selections.push(Selection {
            anchor: start,
            head: end,
        });
        let mut selections = std::mem::take(&mut self.selections);
        let mut last_added = selections.len() - 1;
        qraft_editor::normalize_selections(&mut selections, &mut last_added);
        self.selections = selections;
        cx.notify();
    }

    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_handle.focus(window, cx);
        cx.notify();
    }

    #[must_use]
    pub fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }

    pub fn set_readonly(&mut self, read_only: bool, cx: &mut Context<Self>) {
        self.read_only = read_only;
        cx.notify();
    }

    pub fn set_disabled(&mut self, disabled: bool, cx: &mut Context<Self>) {
        self.disabled = disabled;
        cx.notify();
    }

    pub fn set_placeholder(
        &mut self,
        placeholder: impl Into<gpui::SharedString>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.placeholder = placeholder.into();
        cx.notify();
    }

    /// 已选中的文本（与 `selected_text` 同义，兼容现有调用）。
    #[must_use]
    pub fn selected_value(&self) -> gpui::SharedString {
        self.selected_text()
    }

    pub fn set_soft_wrap(&mut self, wrap: bool, _window: &mut Window, cx: &mut Context<Self>) {
        self.soft_wrap = wrap;
        if wrap {
            self.scroll_left = px(0.);
        }
        cx.notify();
    }

    /// 设置软换行续行缩进（`editor.wrappingIndent`）。
    pub fn set_wrapping_indent(&mut self, indent: WrappingIndent, cx: &mut Context<Self>) {
        self.wrapping_indent = indent;
        cx.notify();
    }

    pub fn set_indent_guides(&mut self, show: bool, _window: &mut Window, cx: &mut Context<Self>) {
        self.indent_guides = show;
        cx.notify();
    }

    pub fn set_minimap(&mut self, show: bool, cx: &mut Context<Self>) {
        self.show_minimap = show;
        cx.notify();
    }

    pub fn set_sticky_scroll(&mut self, show: bool, cx: &mut Context<Self>) {
        self.sticky_scroll = show;
        cx.notify();
    }

    pub fn set_scrollbars(&mut self, show: bool, cx: &mut Context<Self>) {
        self.show_scrollbars = show;
        cx.notify();
    }

    pub fn set_render_whitespace(&mut self, show: bool, cx: &mut Context<Self>) {
        self.render_whitespace = show;
        self.whitespace_mode = if show {
            WhitespaceMode::All
        } else {
            WhitespaceMode::None
        };
        cx.notify();
    }

    /// 设置空白字符可视化模式（`none` / `boundary` / `selection` / `trailing` / `all`）。
    pub fn set_whitespace_mode(&mut self, mode: WhitespaceMode, cx: &mut Context<Self>) {
        self.whitespace_mode = mode;
        self.render_whitespace = mode != WhitespaceMode::None;
        cx.notify();
    }

    pub fn set_cursor_style(&mut self, style: CursorStyle, cx: &mut Context<Self>) {
        self.cursor_style = style;
        cx.notify();
    }

    /// 设置光标闪烁样式（`editor.cursorBlinking`）。
    pub fn set_cursor_blinking(&mut self, style: CursorBlinkStyle, cx: &mut Context<Self>) {
        self.cursor_blinking = style;
        self.restart_cursor_blink(cx);
        cx.notify();
    }

    /// 是否开启光标移动的 80ms 平滑插值（`editor.cursorSmoothCaretAnimation`）。
    pub fn set_cursor_smooth_caret_animation(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.cursor_smooth_caret_animation = enabled;
        cx.notify();
    }

    /// 是否把控制字符渲染为可见符号（`editor.renderControlCharacters`）。
    pub fn set_render_control_characters(&mut self, show: bool, cx: &mut Context<Self>) {
        self.render_control_characters = show;
        cx.notify();
    }

    /// 是否绘制行内颜色字面量的色块装饰器。
    pub fn set_color_decorators(&mut self, show: bool, cx: &mut Context<Self>) {
        self.color_decorators = show;
        cx.notify();
    }

    /// 当前文档版本对应的缩进层级与缩进步长（按版本缓存，避免每帧全量扫描）。
    pub(crate) fn indent_levels(&self) -> (Rc<Vec<usize>>, usize) {
        let (version, tab_size, indent_size) = {
            let model = self.model.borrow();
            let document = model.text.document();
            (
                model.text.version(),
                document.indentation.tab_size,
                document.indentation.indent_size(),
            )
        };
        if let Some(cache) = &*self.indent_guides_cache.borrow()
            && cache.version == version
            && cache.tab_size == tab_size
            && cache.indent_size == indent_size
        {
            return (cache.levels.clone(), cache.indent_size);
        }
        let levels = {
            let model = self.model.borrow();
            let document = model.text.document();
            Rc::new(qraft_editor::indent_guides(
                document.lines(),
                document.indentation.tab_size,
                document.indentation.indent_size(),
                false,
            ))
        };
        *self.indent_guides_cache.borrow_mut() = Some(IndentGuidesCache {
            version,
            tab_size,
            indent_size,
            levels: levels.clone(),
        });
        (levels, indent_size)
    }

    /// 渲染热路径的活动缩进参考线：按光标附近按需解析，避免每次编辑重建整张层级表。
    pub(crate) fn active_indent_guide(&self) -> ((std::ops::RangeInclusive<usize>, usize), usize) {
        let model = self.model.borrow();
        let document = model.text.document();
        let indent_size = document.indentation.indent_size().max(1);
        let guide = qraft_editor::active_indent_guide_for_lines(
            document.lines(),
            document.indentation.tab_size,
            indent_size,
            self.primary_selection().head.line,
            false,
        );
        (guide, indent_size)
    }

    /// 主光标处的括号匹配（按版本与光标位置缓存）。
    pub(crate) fn bracket_match(&self) -> Option<qraft_editor::BracketMatch> {
        let (version, head, language_hash) = {
            let inner = self.model.borrow();
            let head = self.primary_selection().head;
            let mut hasher = DefaultHasher::new();
            inner.language.hash(&mut hasher);
            inner
                .text
                .document()
                .language
                .bracket_pairs
                .len()
                .hash(&mut hasher);
            (inner.text.version(), head, hasher.finish())
        };
        if let Some((cached_version, line, column, cached_language, result)) =
            &*self.bracket_match_cache.borrow()
            && *cached_version == version
            && *line == head.line
            && *column == head.column
            && *cached_language == language_hash
        {
            return *result;
        }
        let result = {
            let inner = self.model.borrow();
            let document = inner.text.document();
            qraft_editor::matching_bracket(document, head, &document.language.bracket_pairs)
        };
        *self.bracket_match_cache.borrow_mut() =
            Some((version, head.line, head.column, language_hash, result));
        result
    }

    /// 无区块标题时按缩进回退的吸顶作用域头部（按版本与顶部行缓存）。
    pub(crate) fn sticky_scope_headers(&self, top_line: usize) -> Vec<usize> {
        let (version, tab_size) = {
            let model = self.model.borrow();
            (model.text.version(), model.tab_size)
        };
        if let Some((cached_version, cached_top, cached_tab, headers)) =
            &*self.sticky_fallback_cache.borrow()
            && *cached_version == version
            && *cached_top == top_line
            && *cached_tab == tab_size
        {
            return headers.clone();
        }
        let headers = {
            let model = self.model.borrow();
            qraft_editor::sticky_scope_headers(model.text.document().lines(), top_line, 3)
        };
        *self.sticky_fallback_cache.borrow_mut() =
            Some((version, top_line, tab_size, headers.clone()));
        headers
    }

    /// 当前文档版本对应的区块标题（`#region` / `MARK:`），按版本缓存。
    pub(crate) fn section_headers(&self) -> Rc<Vec<qraft_editor::SectionHeader>> {
        let version = self.model.version();
        if let Some((cached_version, headers)) = &*self.section_headers_cache.borrow()
            && *cached_version == version
        {
            return headers.clone();
        }
        let headers = {
            let inner = self.model.borrow();
            let document = inner.text.document();
            let region = qraft_editor::RegionMarkers::new(r"^\s*(?://|#)\s*#?region\b", "i");
            let options = qraft_editor::section_headers::FindOptions {
                region_start: region.as_ref(),
                mark_regex: Some(qraft_editor::MARK_SECTION_HEADER_REGEX),
                block_comment: None,
            };
            Rc::new(qraft_editor::find_section_headers(
                document.lines(),
                &options,
            ))
        };
        *self.section_headers_cache.borrow_mut() = Some((version, headers.clone()));
        headers
    }

    /// 吸顶标题用的区块标题：编辑去抖窗口内沿用旧缓存，避免每次击键全量扫描 10 万行。
    pub(crate) fn section_headers_deferred(&self) -> Rc<Vec<qraft_editor::SectionHeader>> {
        let version = self.model.version();
        if let Some((cached_version, headers)) = &*self.section_headers_cache.borrow()
            && *cached_version == version
        {
            return headers.clone();
        }
        if self.minimap_refresh_deferred() {
            return self
                .section_headers_cache
                .borrow()
                .as_ref()
                .map_or_else(|| Rc::new(Vec::new()), |(_, headers)| headers.clone());
        }
        self.section_headers()
    }

    /// 重置光标闪烁计时并启动对应的闪烁 / 动画任务。
    pub(crate) fn restart_cursor_blink(&mut self, cx: &mut Context<Self>) {
        self.cursor_blink_started = std::time::Instant::now();
        self.cursor_blink_hidden = false;
        if !cursor_blink::should_animate_cursor(
            self.cursor_blinking,
            self.cursor_blink_focused,
            self.is_read_only(),
            self.disabled,
        ) {
            self.cursor_blink_task = None;
            return;
        }
        let weak = cx.weak_entity();
        self.cursor_blink_task = match self.cursor_blinking {
            CursorBlinkStyle::Blink => Some(cx.spawn(async move |_, async_cx| {
                loop {
                    async_cx
                        .background_executor()
                        .timer(cursor_blink::BLINK_INTERVAL)
                        .await;
                    let keep = weak
                        .update(async_cx, |state, cx| {
                            if state.cursor_blinking != CursorBlinkStyle::Blink
                                || !cursor_blink::should_animate_cursor(
                                    state.cursor_blinking,
                                    state.cursor_blink_focused,
                                    state.is_read_only(),
                                    state.disabled,
                                )
                            {
                                return false;
                            }
                            state.cursor_blink_hidden = !state.cursor_blink_hidden;
                            cx.notify();
                            true
                        })
                        .unwrap_or(false);
                    if !keep {
                        break;
                    }
                }
            })),
            style if style.is_animated() => Some(cx.spawn(async move |_, async_cx| {
                loop {
                    async_cx
                        .background_executor()
                        .timer(std::time::Duration::from_millis(16))
                        .await;
                    let keep = weak
                        .update(async_cx, |state, cx| {
                            if !state.cursor_blinking.is_animated()
                                || !cursor_blink::should_animate_cursor(
                                    state.cursor_blinking,
                                    state.cursor_blink_focused,
                                    state.is_read_only(),
                                    state.disabled,
                                )
                            {
                                return false;
                            }
                            cx.notify();
                            state.cursor_blink_started.elapsed() < cursor_blink::ANIMATION_TOTAL
                        })
                        .unwrap_or(false);
                    if !keep {
                        break;
                    }
                }
            })),
            _ => None,
        };
    }

    /// 当前帧的光标外观：闪烁隐藏或平滑/相位/展开动画。
    pub(crate) fn cursor_look(&self, focused: bool) -> cursor_blink::CursorLook {
        if !focused || self.is_read_only() || self.disabled {
            return cursor_blink::SOLID;
        }
        match self.cursor_blinking {
            CursorBlinkStyle::Blink => {
                if self.cursor_blink_hidden {
                    cursor_blink::CursorLook {
                        opacity: 0.0,
                        scale_y: 1.0,
                    }
                } else {
                    cursor_blink::SOLID
                }
            }
            CursorBlinkStyle::Solid => cursor_blink::SOLID,
            style => cursor_blink::animated_look(style, self.cursor_blink_started.elapsed()),
        }
    }

    pub fn set_rounded_selection(&mut self, rounded: bool, cx: &mut Context<Self>) {
        self.rounded_selection = rounded;
        cx.notify();
    }

    pub fn set_line_height_ratio(&mut self, ratio: f32, cx: &mut Context<Self>) {
        if ratio > 0.0 && ratio.is_finite() {
            self.line_height_ratio = ratio;
            self.clamp_scroll();
            cx.notify();
        }
    }

    /// 是否启用 Ctrl+滚轮缩放（`editor.mouseWheelZoom`）。
    pub fn set_mouse_wheel_zoom(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.mouse_wheel_zoom = enabled;
        cx.notify();
    }

    /// 是否启用平滑滚动（`editor.smoothScrolling`）。
    pub fn set_smooth_scrolling(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.smooth_scrolling = enabled;
        if !enabled {
            self.smooth_scroll_task = None;
        }
        cx.notify();
    }

    /// 设置多光标修饰键（`editor.multiCursorModifier`）。
    pub fn set_multi_cursor_modifier(
        &mut self,
        modifier: MultiCursorModifier,
        cx: &mut Context<Self>,
    ) {
        self.multi_cursor_modifier = modifier;
        cx.notify();
    }

    /// 是否允许拖动选中文本（`editor.dragAndDrop`）。
    pub fn set_drag_and_drop(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.drag_and_drop = enabled;
        cx.notify();
    }

    /// 选区同词高亮的最大选区长度（`editor.selectionHighlightMaxLength`）。
    pub fn set_selection_highlight_max_length(&mut self, length: usize, cx: &mut Context<Self>) {
        self.selection_highlight_max_length = length;
        cx.notify();
    }

    /// 是否允许滚动越过最后一行（`editor.scrollBeyondLastLine`）。
    pub fn set_scroll_beyond_last_line(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.scroll_beyond_last_line = enabled;
        self.clamp_scroll();
        cx.notify();
    }

    /// 是否启用中键自动滚动（`editor.scrollOnMiddleClick`）。
    pub fn set_scroll_on_middle_click(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.scroll_on_middle_click = enabled;
        if !enabled {
            self.end_middle_scroll(cx);
        }
        cx.notify();
    }

    /// 中键按下：启动滚动会话并每 16ms 推进一帧。
    pub(crate) fn start_middle_scroll(
        &mut self,
        origin: Point<Pixels>,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.scroll_on_middle_click {
            return false;
        }
        self.middle_scroll = Some(middle_scroll::MiddleScroll::new(origin));
        self.middle_scroll_task = Some(cx.spawn(async move |weak, async_cx| {
            loop {
                async_cx
                    .background_executor()
                    .timer(std::time::Duration::from_millis(16))
                    .await;
                let keep = weak
                    .update(async_cx, |state, cx| {
                        let Some(session) = state.middle_scroll.as_mut() else {
                            return false;
                        };
                        let (dx, dy) = session.frame_delta();
                        if dx != 0. || dy != 0. {
                            let top = (f32::from(state.scroll_top) + dy).max(0.0);
                            let left = if state.soft_wrap {
                                0.0
                            } else {
                                (f32::from(state.scroll_left) + dx).max(0.0)
                            };
                            state.scroll_top = px(top);
                            state.scroll_left = px(left);
                            state.clamp_scroll();
                            cx.notify();
                        }
                        true
                    })
                    .unwrap_or(false);
                if !keep {
                    break;
                }
            }
        }));
        cx.notify();
        true
    }

    pub(crate) fn update_middle_scroll_mouse(&mut self, position: Point<Pixels>) {
        if let Some(session) = self.middle_scroll.as_mut() {
            session.set_mouse(position);
        }
    }

    pub(crate) fn end_middle_scroll(&mut self, cx: &mut Context<Self>) {
        if self.middle_scroll.take().is_some() {
            self.middle_scroll_task = None;
            cx.notify();
        }
    }

    /// 显示编辑器顶部进度条；`delay` 后可见，返回 reporter 标识供 [`Self::hide_progress`] 使用。
    pub fn show_progress(&mut self, delay: std::time::Duration, cx: &mut Context<Self>) -> u64 {
        self.next_progress_reporter = self.next_progress_reporter.wrapping_add(1).max(1);
        let reporter = self.next_progress_reporter;
        let now = std::time::Instant::now();
        let shown_at = match self.progress.as_ref() {
            Some(progress) if progress.shown_at <= now => progress.shown_at,
            _ => now + delay,
        };
        self.progress = Some(EditorProgress { shown_at, reporter });
        if shown_at > now {
            let wait = shown_at.saturating_duration_since(now);
            self.progress_task = Some(cx.spawn(async move |weak, async_cx| {
                async_cx.background_executor().timer(wait).await;
                let _ = weak.update(async_cx, |_state, cx| cx.notify());
            }));
        } else {
            self.progress_task = None;
        }
        cx.notify();
        reporter
    }

    /// 结束进度条；仅当前最新 reporter 生效。
    pub fn hide_progress(&mut self, reporter: u64, cx: &mut Context<Self>) {
        if self
            .progress
            .as_ref()
            .is_some_and(|progress| progress.reporter == reporter)
        {
            self.progress = None;
            self.progress_task = None;
            cx.notify();
        }
    }

    pub(crate) fn progress_visible(&self) -> bool {
        self.progress
            .as_ref()
            .is_some_and(|progress| progress.shown_at <= std::time::Instant::now())
    }

    /// 当前缩放级别（-5..20）。
    #[must_use]
    pub fn zoom_level(&self) -> f32 {
        self.zoom.level()
    }

    /// 字号与行高的缩放因子。
    #[must_use]
    pub fn zoom_multiplier(&self) -> f32 {
        self.zoom.multiplier()
    }

    /// 设置缩放级别；返回是否变化。
    pub fn set_zoom_level(&mut self, level: f32, cx: &mut Context<Self>) -> bool {
        let changed = self.zoom.set_level(level);
        if changed {
            self.clamp_scroll();
            cx.notify();
        }
        changed
    }

    /// 放大一级（Ctrl+=）。
    pub fn zoom_in(&mut self, cx: &mut Context<Self>) -> bool {
        self.set_zoom_level(self.zoom.level() + 1., cx)
    }

    /// 缩小一级（Ctrl+-）。
    pub fn zoom_out(&mut self, cx: &mut Context<Self>) -> bool {
        self.set_zoom_level(self.zoom.level() - 1., cx)
    }

    /// 重置缩放（Ctrl+0）。
    pub fn reset_zoom(&mut self, cx: &mut Context<Self>) -> bool {
        self.set_zoom_level(0., cx)
    }

    /// 处理滚轮缩放事件；返回是否已缩放（缩放时调用方跳过滚动）。
    pub(crate) fn zoom_wheel(
        &mut self,
        delta_y: f32,
        physical_wheel: bool,
        has_zoom_modifiers: bool,
        now: std::time::Instant,
        cx: &mut Context<Self>,
    ) -> bool {
        let zoomed = self
            .zoom
            .wheel(delta_y, physical_wheel, has_zoom_modifiers, now);
        if zoomed {
            self.clamp_scroll();
            cx.notify();
        }
        zoomed
    }

    pub fn set_highlighter(&mut self, name: impl Into<gpui::SharedString>, cx: &mut Context<Self>) {
        let name = name.into();
        self.model.set_syntax(name.as_ref());
        self.after_model_changed(cx, false);
    }

    pub fn set_tab_size(&mut self, tab_size: TabSize, cx: &mut Context<Self>) {
        self.model
            .set_tab_size(tab_size.tab_size, tab_size.hard_tabs);
        self.after_model_changed(cx, false);
    }

    pub fn set_language_name(&mut self, language: &str, cx: &mut Context<Self>) {
        self.model.set_language(language);
        self.model.set_syntax(language);
        self.after_model_changed(cx, false);
    }

    /// 静默更新逻辑语言（由补全安装等调用方使用，不触发视图刷新）。
    pub fn set_language_silent(&mut self, language: &str) {
        self.model.set_language(language);
    }

    /// 供补全/hover 提供器挂载。
    pub fn lsp_mut(&mut self) -> &mut Lsp {
        &mut self.lsp
    }

    // ============================================================
    // 滚动
    // ============================================================

    #[must_use]
    pub fn line_height(&self) -> Option<Pixels> {
        self.measured.then_some(self.frame.line_height)
    }

    /// 纵向滚动偏移（与 gpui-base 一致：向下为负）。
    #[must_use]
    pub fn scroll_y_f64(&self) -> f64 {
        -f64::from(f32::from(self.scroll_top))
    }

    /// 设置纵向滚动偏移（向下为正或负都按向下处理，兼容历史调用）。
    pub fn set_scroll_y_f64(&mut self, y: f64, cx: &mut Context<Self>) {
        self.scroll_top = px(y.abs() as f32);
        self.clamp_scroll();
        cx.notify();
    }

    pub fn set_scroll_y_f(&mut self, y: f32, cx: &mut Context<Self>) {
        self.set_scroll_y_f64(f64::from(y), cx);
    }

    pub(crate) fn max_scroll_top(&self) -> Pixels {
        let rows = self.view_line_count() as f32;
        let lines = self.frame.line_height * rows + px(self.view_zones.total_height());
        let content = if self.scroll_beyond_last_line {
            let extra = (self.frame.viewport.height - self.frame.line_height).max(px(0.));
            self.frame.viewport.height.max(lines + extra)
        } else {
            lines
        };
        (content - self.frame.viewport.height).max(px(0.))
    }

    pub(crate) fn max_scroll_left(&self) -> Pixels {
        if self.soft_wrap {
            return px(0.);
        }
        let content = self.frame.char_width * self.max_line_columns() as f32;
        (content - self.frame.viewport.width).max(px(0.))
    }

    /// 滚动到目标位置；启用平滑滚动时启动动画，否则立即生效。
    pub(crate) fn scroll_to_smooth(&mut self, top: f32, left: f32, cx: &mut Context<Self>) {
        let top = top.clamp(0.0, f32::from(self.max_scroll_top()));
        let left = left.clamp(0.0, f32::from(self.max_scroll_left()));
        if !self.smooth_scrolling {
            self.smooth_scroll_task = None;
            self.scroll_top = px(top);
            self.scroll_left = px(left);
            self.clamp_scroll();
            cx.notify();
            return;
        }
        let from = (f32::from(self.scroll_top), f32::from(self.scroll_left));
        let viewport = (
            f32::from(self.frame.viewport.height).max(1.0),
            f32::from(self.frame.viewport.width).max(1.0),
        );
        let animation = smooth_scroll::SmoothScroll::start(
            from,
            (top, left),
            viewport,
            std::time::Instant::now(),
        );
        self.smooth_scroll_task = Some(cx.spawn(async move |weak, async_cx| {
            loop {
                async_cx
                    .background_executor()
                    .timer(std::time::Duration::from_millis(16))
                    .await;
                let (top, left, done) = animation.tick(std::time::Instant::now());
                let updated = weak.update(async_cx, |state, cx| {
                    state.scroll_top = px(top);
                    state.scroll_left = px(left);
                    cx.notify();
                });
                if updated.is_err() || done {
                    break;
                }
            }
        }));
    }

    /// 缓存文档最大显示列数，用于水平滚动条；单步编辑只增量放宽缓存，避免每次击键全量扫描。
    pub(crate) fn max_line_columns(&self) -> usize {
        let (version, tab_size) = {
            let inner = self.model.borrow();
            (inner.text.version(), inner.tab_size)
        };
        let cached = *self.max_line_columns_cache.borrow();
        if let Some((cached_version, cached_tab, columns)) = cached {
            if cached_version == version && cached_tab == tab_size {
                return columns;
            }
            if cached_tab == tab_size && version == cached_version.wrapping_add(1) {
                let inner = self.model.borrow();
                let changed_line = inner.text.last_edit_line();
                let line = inner.text.document().line(changed_line);
                let width = qraft_editor::line_visible_column(line, line.chars().count(), tab_size);
                let columns = columns.max(width);
                drop(inner);
                *self.max_line_columns_cache.borrow_mut() = Some((version, tab_size, columns));
                return columns;
            }
        }
        let columns = {
            let inner = self.model.borrow();
            inner
                .text
                .document()
                .lines()
                .iter()
                .map(|line| qraft_editor::line_visible_column(line, line.chars().count(), tab_size))
                .max()
                .unwrap_or(0)
        };
        *self.max_line_columns_cache.borrow_mut() = Some((version, tab_size, columns));
        columns
    }

    pub(crate) fn width_cols(&self) -> usize {
        (f32::from(self.frame.viewport.width) / f32::from(self.frame.char_width).max(1.0))
            .floor()
            .max(1.0) as usize
    }

    pub(crate) fn view_line_count(&self) -> usize {
        if self.soft_wrap {
            self.wrap_rows(self.width_cols()).len()
        } else {
            self.folding.view_line_count()
        }
    }

    /// 当前折行/折叠后的视图行；按版本、宽度、Tab 与折叠状态缓存。
    pub(crate) fn wrap_rows(&self, width_cols: usize) -> Ref<'_, Vec<WrapRow>> {
        let width_cols = width_cols.max(1);
        let mut fold_hash = DefaultHasher::new();
        for range in self.folding.regions.ranges() {
            if range.collapsed {
                range.start.hash(&mut fold_hash);
                range.end.hash(&mut fold_hash);
            }
        }
        let fold_sig = fold_hash.finish();
        let version = self.model.version();
        let tab_size = self.model.tab_size();
        let key = (
            version,
            tab_size,
            width_cols,
            self.soft_wrap,
            fold_sig,
            self.wrapping_indent as u8,
        );
        {
            let mut cache = self.wrap_cache.borrow_mut();
            if cache.key != key {
                let inner = self.model.borrow();
                let document = inner.text.document();
                let metrics = (tab_size, width_cols, self.soft_wrap, self.wrapping_indent);
                if cache.metrics != metrics {
                    cache.metrics = metrics;
                    cache.lines.clear();
                }
                let old_key = cache.key;
                let same_shape = old_key.1 == tab_size
                    && old_key.2 == width_cols
                    && old_key.3 == self.soft_wrap
                    && old_key.4 == fold_sig
                    && old_key.5 == self.wrapping_indent as u8;
                let incremental_line =
                    if self.soft_wrap && same_shape && cache.lines.len() == document.line_count() {
                        single_changed_line(&inner.text, old_key.0)
                    } else {
                        None
                    };
                if let Some(line) = incremental_line {
                    let text = document.line(line);
                    let cont = self.wrapping_indent.continuation_columns(tab_size, text);
                    let entry = &mut cache.lines[line];
                    if entry.0 != text || entry.1.is_empty() {
                        entry.0.clear();
                        entry.0.push_str(text);
                        entry.1 = Rc::new(qraft_editor::wrap_line_with_indent(
                            text, width_cols, tab_size, cont,
                        ));
                    }
                    let segments = entry.1.clone();
                    let new_rows: Vec<WrapRow> = segments
                        .iter()
                        .cloned()
                        .enumerate()
                        .map(|(index, range)| WrapRow {
                            model_line: line,
                            start_col: range.start,
                            end_col: range.end,
                            first: index == 0,
                            indent_cols: if index == 0 { 0 } else { cont },
                        })
                        .collect();
                    let start_row = cache.rows.partition_point(|row| row.model_line < line);
                    let end_row = cache.rows.partition_point(|row| row.model_line <= line);
                    if start_row < end_row {
                        cache.rows.splice(start_row..end_row, new_rows);
                    }
                    cache.key = key;
                } else {
                    cache.lines.resize_with(document.line_count(), || {
                        (String::new(), Rc::new(Vec::new()))
                    });
                    let mut rows = Vec::new();
                    if self.soft_wrap {
                        for view_line in 0..self.folding.view_line_count() {
                            let model_line = self.folding.model_line(view_line);
                            let text = document.line(model_line);
                            let cont = self.wrapping_indent.continuation_columns(tab_size, text);
                            let segments = {
                                let entry = &mut cache.lines[model_line];
                                if entry.0 != text || entry.1.is_empty() {
                                    entry.0.clear();
                                    entry.0.push_str(text);
                                    entry.1 = Rc::new(qraft_editor::wrap_line_with_indent(
                                        text, width_cols, tab_size, cont,
                                    ));
                                }
                                entry.1.clone()
                            };
                            for (index, range) in segments.iter().cloned().enumerate() {
                                rows.push(WrapRow {
                                    model_line,
                                    start_col: range.start,
                                    end_col: range.end,
                                    first: index == 0,
                                    indent_cols: if index == 0 { 0 } else { cont },
                                });
                            }
                        }
                    } else {
                        for view_line in 0..self.folding.view_line_count() {
                            let model_line = self.folding.model_line(view_line);
                            rows.push(WrapRow {
                                model_line,
                                start_col: 0,
                                end_col: document.line_len(model_line),
                                first: true,
                                indent_cols: 0,
                            });
                        }
                    }
                    cache.rows = rows;
                    cache.key = key;
                }
            }
        }
        Ref::map(self.wrap_cache.borrow(), |cache| &cache.rows)
    }

    /// 模型位置对应的视图行下标。
    pub(crate) fn view_row_of(&self, position: ModelPosition) -> usize {
        let rows = self.wrap_rows(self.width_cols());
        view_row_index(&rows, position)
    }

    /// 指定位置对应的视图行（无折行时为折叠映射）。
    pub(crate) fn view_line_for_position(&self, position: ModelPosition) -> usize {
        if self.soft_wrap {
            self.view_row_of(position)
        } else {
            self.folding.view_line(position.line)
        }
    }

    pub(crate) fn clamp_scroll(&mut self) {
        let max_top = self.max_scroll_top();
        self.scroll_top = self.scroll_top.clamp(px(0.), max_top);
        self.scroll_left = self.scroll_left.max(px(0.));
    }

    /// Minimap 点击/拖拽：`fraction` 为缩略图纵向 0..1 比例。
    pub(crate) fn scroll_minimap_to(&mut self, fraction: f32, cx: &mut Context<Self>) {
        let view_lines = self.view_line_count().max(1);
        let line_height = f32::from(self.frame.line_height).max(1.0);
        let viewport_height = f32::from(self.frame.viewport.height).max(1.0);
        let window = qraft_editor::minimap::viewport_window(
            f32::from(self.scroll_top),
            line_height,
            viewport_height,
            view_lines,
        );
        let target = qraft_editor::minimap::scroll_top_at(
            fraction,
            line_height,
            viewport_height,
            view_lines,
            &window,
        );
        self.scroll_top = px(target.max(0.0));
        self.clamp_scroll();
        cx.notify();
    }

    pub(crate) fn scroll_to_line(&mut self, line: usize, cx: &mut Context<Self>) {
        let view_line = self.view_line_for_position(ModelPosition::new(line, 0));
        let top = self.frame.line_height * view_line as f32
            + px(self.view_zones.offset_before_line(line));
        let height = self.frame.viewport.height;
        if top < self.scroll_top {
            self.scroll_top = top;
        } else if top + self.frame.line_height > self.scroll_top + height {
            self.scroll_top = top + self.frame.line_height - height;
        }
        self.clamp_scroll();
        cx.notify();
    }

    // ============================================================
    // 折叠
    // ============================================================

    pub(crate) fn refresh_folding(&mut self) {
        let (ranges, line_count, collapsed, generation) = {
            let inner = self.model.borrow();
            let generation = inner.text.folding_generation();
            if generation == self.folding_generation {
                return;
            }
            // 复用模型层在编辑时已计算好的折叠区间，避免每帧/每次编辑重复扫描全文。
            let ranges = inner.text.folding().regions.ranges().to_vec();
            let line_count = inner.text.document().line_count();
            let collapsed: HashSet<(usize, usize)> = self
                .folding
                .regions
                .ranges()
                .iter()
                .filter(|range| range.collapsed)
                .map(|range| (range.start, range.end))
                .collect();
            (ranges, line_count, collapsed, generation)
        };
        self.folding.update(ranges, line_count);
        for index in 0..self.folding.regions.len() {
            let range = &self.folding.regions.ranges()[index];
            if collapsed.contains(&(range.start, range.end)) {
                self.folding.set_collapsed(index, true);
            }
        }
        self.folding_generation = generation;
    }

    pub fn apply_highlighter_fold_candidates(
        &mut self,
        folds: Vec<FoldRange>,
        cx: &mut Context<Self>,
    ) {
        let ranges: Vec<ModelFoldRange> = folds
            .into_iter()
            .map(|fold| ModelFoldRange::new(fold.start_line, fold.end_line))
            .collect();
        let line_count = self.model.line_count();
        self.folding.update(ranges, line_count);
        self.folding_generation = self.model.borrow().text.folding_generation();
        cx.notify();
    }

    pub fn fold_all(&mut self, cx: &mut Context<Self>) {
        self.folding.collapse_all();
        self.clamp_selections();
        self.clamp_scroll();
        cx.notify();
    }

    pub fn unfold_all(&mut self, cx: &mut Context<Self>) {
        self.folding.expand_all();
        self.clamp_scroll();
        cx.notify();
    }

    pub fn set_folded(&mut self, line: usize, folded: bool, cx: &mut Context<Self>) {
        let index = self
            .folding
            .fold_starting_at(line)
            .or_else(|| self.folding.regions.find_range(line));
        if let Some(index) = index {
            self.folding.set_collapsed(index, folded);
            self.clamp_selections();
            self.clamp_scroll();
            cx.notify();
        }
    }

    pub fn unfold_at(&mut self, position: Position, cx: &mut Context<Self>) {
        let line = usize::try_from(position.line).unwrap_or(usize::MAX);
        if let Some(index) = self.folding.regions.find_range(line) {
            self.folding.set_collapsed(index, false);
            self.clamp_scroll();
            cx.notify();
        }
    }

    /// 当前已折叠的区间（0 基闭区间），供工作区视图状态持久化。
    #[must_use]
    pub fn collapsed_folds(&self) -> Vec<(usize, usize)> {
        self.folding
            .regions
            .ranges()
            .iter()
            .filter(|range| range.collapsed)
            .map(|range| (range.start, range.end))
            .collect()
    }

    /// 按保存的区间恢复折叠状态：只折叠与 `folds` 中 `(start, end)` 匹配的区间，其余展开。
    pub fn set_collapsed_folds(&mut self, folds: &[(usize, usize)], cx: &mut Context<Self>) {
        let targets: Vec<(usize, bool)> = self
            .folding
            .regions
            .ranges()
            .iter()
            .enumerate()
            .map(|(index, range)| {
                (
                    index,
                    folds
                        .iter()
                        .any(|&(start, end)| start == range.start && end == range.end),
                )
            })
            .collect();
        let mut changed = false;
        for (index, collapsed) in targets {
            if self.folding.regions.is_collapsed(index) != collapsed {
                self.folding.set_collapsed(index, collapsed);
                changed = true;
            }
        }
        if changed {
            self.clamp_selections();
            self.clamp_scroll();
            cx.notify();
        }
    }

    #[must_use]
    pub fn fold_candidates(&self) -> Vec<FoldRange> {
        self.folding
            .regions
            .ranges()
            .iter()
            .map(|range| FoldRange::new(range.start, range.end))
            .collect()
    }

    /// 注册或替换一个富装饰类型（选项为 rscode `IDecorationRenderOptions` JSON）。
    pub fn define_decoration_type(
        &mut self,
        key: impl Into<String>,
        options: serde_json::Value,
        cx: &mut Context<Self>,
    ) {
        let order = self.next_decoration_order;
        self.next_decoration_order = self.next_decoration_order.saturating_add(1);
        self.rich_decoration_types
            .insert(key.into(), RichDecorationType::new(&options, order));
        cx.notify();
    }

    /// 设置某个富装饰类型的实例范围（`IDecorationOptions` 数组，1 基行列）。
    pub fn set_rich_decorations(
        &mut self,
        key: &str,
        options: &serde_json::Value,
        cx: &mut Context<Self>,
    ) {
        let mut decorations = decorations_from_options(key, options);
        if let Some(kind) = self.rich_decoration_types.get(key) {
            let style = kind.style(true);
            for decoration in &mut decorations {
                decoration.stickiness = kind.stickiness;
                decoration.is_whole_line = style.is_whole_line;
                decoration.hides_text = style.hides_text;
            }
        }
        self.rich_decorations.retain(|existing| existing.key != key);
        self.rich_decorations.extend(decorations);
        cx.notify();
    }

    /// 清除某个富装饰类型的实例与类型定义。
    pub fn clear_rich_decorations(&mut self, key: &str, cx: &mut Context<Self>) {
        self.rich_decorations
            .retain(|decoration| decoration.key != key);
        self.rich_decoration_types.remove(key);
        cx.notify();
    }

    // ============================================================
    // 装饰
    // ============================================================

    fn alloc_decoration_id(&mut self) -> usize {
        let id = self.next_decoration_id;
        self.next_decoration_id = self.next_decoration_id.wrapping_add(1);
        id
    }

    pub fn create_range_decorations_collection(
        &mut self,
        decorations: Vec<RangeDecoration>,
        cx: &mut Context<Self>,
    ) -> RangeDecorationCollection {
        let id = self.alloc_decoration_id();
        if !decorations.is_empty() {
            self.range_decorations.insert(id, decorations);
            self.decoration_revision = self.decoration_revision.wrapping_add(1);
        }
        RangeDecorationCollection::new(cx.weak_entity(), id)
    }

    pub fn create_decorations_collection(
        &mut self,
        decorations: Vec<TextDecoration>,
        cx: &mut Context<Self>,
    ) -> TextDecorationCollection {
        let id = self.alloc_decoration_id();
        if !decorations.is_empty() {
            self.text_decorations.insert(id, decorations);
        }
        TextDecorationCollection::new(cx.weak_entity(), id)
    }

    pub(crate) fn set_range_decorations(
        &mut self,
        id: usize,
        decorations: Vec<RangeDecoration>,
        append: bool,
    ) {
        if append {
            self.range_decorations
                .entry(id)
                .or_default()
                .extend(decorations);
        } else {
            self.range_decorations.insert(id, decorations);
        }
        self.decoration_revision = self.decoration_revision.wrapping_add(1);
    }

    pub(crate) fn remove_range_decorations(&mut self, id: usize) {
        self.range_decorations.remove(&id);
        self.decoration_revision = self.decoration_revision.wrapping_add(1);
    }

    #[must_use]
    pub(crate) fn range_decorations(&self, id: usize) -> Vec<RangeDecoration> {
        self.range_decorations.get(&id).cloned().unwrap_or_default()
    }

    pub(crate) fn set_text_decorations(
        &mut self,
        id: usize,
        decorations: Vec<TextDecoration>,
        append: bool,
    ) {
        if append {
            self.text_decorations
                .entry(id)
                .or_default()
                .extend(decorations);
        } else {
            self.text_decorations.insert(id, decorations);
        }
    }

    pub(crate) fn remove_text_decorations(&mut self, id: usize) {
        self.text_decorations.remove(&id);
    }

    /// 设置匹配高亮背景（如正则匹配列表与当前悬停项）。
    pub fn set_match_highlights(
        &mut self,
        highlights: Vec<(Range<usize>, Hsla)>,
        cx: &mut Context<Self>,
    ) {
        self.match_highlights = highlights;
        cx.notify();
    }

    /// 插入片段并开启 tab stop 会话（Tab / Shift+Tab 在占位符间移动）。
    pub fn insert_snippet(&mut self, template: &str, cx: &mut Context<Self>) {
        if !self.editable() {
            return;
        }
        let snippet = expand_snippet(template, |_| None);
        let base = {
            let selection = self.primary_selection();
            self.model
                .borrow()
                .text
                .document()
                .position_to_offset(selection.start())
        };
        if !snippet.text.is_empty() {
            self.edit_text(cx, |model| model.insert(&snippet.text));
        }
        let base = if snippet.text.is_empty() { 0 } else { base };
        let selection = Selection {
            anchor: offset_to_position(self, base + snippet.selection.start),
            head: offset_to_position(self, base + snippet.selection.end),
        };
        self.selections = vec![selection];
        let session = SnippetSession::new(&snippet, base);
        self.snippet_session = (!snippet.stops.is_empty()).then_some(session);
        cx.notify();
    }

    /// 结束片段会话。
    pub fn end_snippet(&mut self) {
        self.snippet_session = None;
    }

    /// 设置注入文本；渲染层按行展示并在列换算时计入宽度。
    pub fn set_injected_texts(&mut self, texts: Vec<InjectedText>, cx: &mut Context<Self>) {
        self.injected_by_line.clear();
        for injected in texts {
            self.injected_by_line
                .entry(injected.line)
                .or_default()
                .push(injected);
        }
        cx.notify();
    }

    /// 清空当前视图中选中的片段占位符并选中下一个。
    pub(crate) fn snippet_next(&mut self) -> bool {
        let Some(session) = self.snippet_session.as_mut() else {
            return false;
        };
        let Some(range) = session.next_stop() else {
            self.snippet_session = None;
            return true;
        };
        let (start, end) = (range.start, range.end);
        self.selections = vec![Selection {
            anchor: offset_to_position(self, start),
            head: offset_to_position(self, end),
        }];
        true
    }

    pub(crate) fn snippet_previous(&mut self) -> bool {
        let Some(session) = self.snippet_session.as_mut() else {
            return false;
        };
        let Some(range) = session.previous_stop() else {
            return true;
        };
        let (start, end) = (range.start, range.end);
        self.selections = vec![Selection {
            anchor: offset_to_position(self, start),
            head: offset_to_position(self, end),
        }];
        true
    }

    /// 按列选择范围（Alt 拖拽）更新每行选区。
    pub(crate) fn update_column_selection(&mut self, to: ModelPosition) {
        let Some(anchor) = self.column_anchor else {
            return;
        };
        let (tab_size, from_line, to_line) = {
            let inner = self.model.borrow();
            let line_count = inner.text.document().line_count();
            (
                inner.tab_size,
                anchor.line.min(line_count.saturating_sub(1)),
                to.line.min(line_count.saturating_sub(1)),
            )
        };
        let (from_visible, to_visible) = {
            let inner = self.model.borrow();
            let document = inner.text.document();
            (
                qraft_editor::cursor::visible_column_from_column(
                    document.line(from_line),
                    anchor.column,
                    tab_size,
                ),
                qraft_editor::cursor::visible_column_from_column(
                    document.line(to_line),
                    to.column,
                    tab_size,
                ),
            )
        };
        let data = qraft_editor::ColumnSelectData {
            from_line,
            from_visible,
            to_line,
            to_visible,
        };
        let selections = {
            let mut inner = self.model.borrow_mut();
            inner.text.set_selections_for_edit(self.selections.clone());
            inner.text.column_select(data);
            inner.text.selections().to_vec()
        };
        if !selections.is_empty() {
            self.selections = selections;
            self.normalize_state_selections();
        }
    }

    /// 设置诊断标记（字节范围）。
    pub fn set_diagnostics(&mut self, diagnostics: Vec<Diagnostic>, cx: &mut Context<Self>) {
        self.severity_epoch = self.severity_epoch.wrapping_add(1);
        self.diagnostics = diagnostics;
        cx.notify();
    }

    /// 当前诊断列表。
    #[must_use]
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// 设置问题标记（1 基行列）；装饰范围随编辑日志跟踪。
    pub fn set_markers(&mut self, markers: &[Arc<qraft_editor::Marker>], cx: &mut Context<Self>) {
        self.severity_epoch = self.severity_epoch.wrapping_add(1);
        let changed = {
            let inner = self.model.borrow();
            let lines = inner.text.document().lines();
            qraft_editor::update_markers(
                &mut self.marker_decorations,
                markers,
                lines,
                &|position| word_range_at(lines, position),
            )
        };
        if changed {
            cx.notify();
        }
    }

    /// 取走最近一次编辑所属的 IME 组合会话 id（非 IME 编辑为 `None`）。
    pub fn take_ime_session(&mut self) -> Option<u64> {
        self.ime_change_session.take()
    }

    /// 设置链接打开回调（仅接收通过 http/https 白名单校验的 URL）。
    pub fn set_link_opener(&mut self, opener: impl Fn(&str) + 'static) {
        self.link_opener = Some(Rc::new(opener));
    }

    pub(crate) fn open_link(&self, url: &str) {
        if let Some(opener) = &self.link_opener {
            opener(url);
        }
    }

    /// 当前行 `before` 富装饰的总布局宽度（整行前缀 + 内联内容盒）。
    pub(crate) fn before_shift(&self, line: usize, first: bool) -> f32 {
        self.row_shift_layout(line, first).total()
    }

    pub(crate) fn row_shift_layout(&self, line: usize, first: bool) -> RowShiftLayout {
        self.before_shifts
            .borrow()
            .get(&(line, first))
            .cloned()
            .unwrap_or_default()
    }

    /// 按（文档版本、诊断/标记代次）缓存的行级别映射；供 gutter 与行背景渲染复用。
    pub(crate) fn line_severity_maps(&self) -> (LineRankMap, LineRankMap) {
        let version = self.version();
        if let Some((cached_version, cached_epoch, diagnostics, markers)) =
            &*self.severity_cache.borrow()
            && *cached_version == version
            && *cached_epoch == self.severity_epoch
        {
            return (diagnostics.clone(), markers.clone());
        }
        let diagnostics = {
            let inner = self.model.borrow();
            Rc::new(crate::render::diagnostic_line_severities(
                &self.diagnostics,
                inner.text.document(),
            ))
        };
        let markers = Rc::new(crate::render::marker_line_severities(
            &self.marker_decorations,
        ));
        *self.severity_cache.borrow_mut() = Some((
            version,
            self.severity_epoch,
            diagnostics.clone(),
            markers.clone(),
        ));
        (diagnostics, markers)
    }

    /// minimap 重建是否在编辑后的短去抖窗口内，可先沿用旧画布。
    pub(crate) fn minimap_refresh_deferred(&self) -> bool {
        self.minimap_refresh_at
            .is_some_and(|at| at.elapsed() < std::time::Duration::from_millis(120))
    }

    /// 诊断按行分桶（版本 / 诊断代次缓存）；供渲染层只处理可视行。
    pub(crate) fn diagnostic_spans_by_line(&self) -> DiagnosticLineMap {
        let version = self.version();
        if let Some((cached_version, cached_epoch, map)) = &*self.diagnostic_line_cache.borrow()
            && *cached_version == version
            && *cached_epoch == self.severity_epoch
        {
            return map.clone();
        }
        let map = {
            let inner = self.model.borrow();
            let document = inner.text.document();
            let eol = inner.text.eol();
            let mut map: HashMap<usize, Vec<(ModelPosition, ModelPosition, DiagnosticSeverity)>> =
                HashMap::new();
            let line_count = document.line_count().max(1);
            for diagnostic in &self.diagnostics {
                let range = &diagnostic.range;
                if range.start > range.end {
                    continue;
                }
                let start = document.byte_offset_to_position_with_eol(range.start, eol);
                let end = document.byte_offset_to_position_with_eol(range.end, eol);
                let last = end
                    .line
                    .min(line_count.saturating_sub(1))
                    .min(start.line.saturating_add(500));
                for line in start.line..=last {
                    map.entry(line)
                        .or_default()
                        .push((start, end, diagnostic.severity));
                }
            }
            map
        };
        let map = Rc::new(map);
        *self.diagnostic_line_cache.borrow_mut() =
            Some((version, self.severity_epoch, map.clone()));
        map
    }

    /// 滚动条概览上的范围装饰：按行桶聚合为每桶一种颜色，按模型版本 / 装饰代次 /
    /// 行数缓存，避免每帧对全部 range decoration 做位置换算并逐个绘制 quad。
    pub(crate) fn overview_decorations(&self, rows: usize) -> Rc<Vec<(usize, Hsla)>> {
        let rows = rows.max(1);
        let version = self.version();
        {
            let cache = self.overview_decorations_cache.borrow();
            if let Some((cached_version, cached_revision, cached_rows, marks)) = &*cache
                && *cached_version == version
                && *cached_revision == self.decoration_revision
                && *cached_rows == rows
            {
                return Rc::clone(marks);
            }
        }
        let inner = self.model.borrow();
        let document = inner.text.document();
        let eol = inner.text.eol();
        let line_count = document.line_count().max(1);
        let mut buckets: HashMap<usize, Hsla> = HashMap::new();
        for decoration in self.range_decorations.values().flatten() {
            let Some(color) = decoration.color() else {
                continue;
            };
            let range = decoration.range();
            let start = document.byte_offset_to_position_with_eol(range.start, eol);
            let end = document.byte_offset_to_position_with_eol(range.end, eol);
            let first = (start.line.saturating_mul(rows) / line_count).min(rows - 1);
            let end_line = (end.line + 1).min(line_count);
            let last = ((end_line.saturating_mul(rows).saturating_sub(1) / line_count)
                .min(rows - 1))
            .max(first);
            for bucket in first..=last {
                buckets.insert(bucket, color);
            }
        }
        let mut marks: Vec<(usize, Hsla)> = buckets.into_iter().collect();
        marks.sort_by_key(|(bucket, _)| *bucket);
        let marks = Rc::new(marks);
        *self.overview_decorations_cache.borrow_mut() =
            Some((version, self.decoration_revision, rows, Rc::clone(&marks)));
        marks
    }

    /// minimap 概览标记：把诊断/marker 行级别合并后按 minimap 行桶聚合，
    /// 每桶只保留最严重 rank，避免每帧为每个诊断/marker 各画一个 quad。
    /// 同一版本下不同桶数（minimap 与 overview ruler）各自缓存，避免互相冲刷。
    pub(crate) fn minimap_marks(&self, rows: usize) -> Rc<Vec<(usize, u8)>> {
        let rows = rows.max(1);
        let version = self.version();
        let total = self.view_line_count().max(1);
        let fold_generation = self.folding_generation;
        {
            let cache = self.minimap_marks_cache.borrow();
            if let Some((cached_version, cached_epoch, cached_total, cached_fold, buckets)) =
                &*cache
                && *cached_version == version
                && *cached_epoch == self.severity_epoch
                && *cached_total == total
                && *cached_fold == fold_generation
                && let Some(marks) = buckets.get(&rows)
            {
                return marks.clone();
            }
        }
        let (diagnostics, markers) = self.line_severity_maps();
        let mut buckets = vec![u8::MAX; rows];
        for (line, rank) in diagnostics.iter().chain(markers.iter()) {
            let view_line = if self.soft_wrap {
                self.view_line_for_position(ModelPosition::new(*line, 0))
            } else {
                self.folding.view_line(*line)
            };
            let bucket = (view_line.saturating_mul(rows) / total).min(rows - 1);
            buckets[bucket] = buckets[bucket].min(*rank);
        }
        let marks: Rc<Vec<(usize, u8)>> = Rc::new(
            buckets
                .into_iter()
                .enumerate()
                .filter(|(_, rank)| *rank != u8::MAX)
                .collect(),
        );
        let mut cache = self.minimap_marks_cache.borrow_mut();
        let same_key = matches!(
            &*cache,
            Some((cached_version, cached_epoch, cached_total, cached_fold, _))
                if *cached_version == version
                    && *cached_epoch == self.severity_epoch
                    && *cached_total == total
                    && *cached_fold == fold_generation
        );
        if same_key {
            if let Some((_, _, _, _, map)) = &mut *cache {
                map.insert(rows, marks.clone());
            }
        } else {
            let mut map = HashMap::new();
            map.insert(rows, marks.clone());
            *cache = Some((version, self.severity_epoch, total, fold_generation, map));
        }
        marks
    }

    /// 查找命中标记桶：按当前视图行与桶数聚合，每桶只保留「当前项 / 普通命中」。
    /// 缓存按匹配修订号、当前项、视图行数、折叠代次、折行宽度失效，避免每帧遍历
    /// 最多 19999 条匹配并逐条线性查找视图行。
    pub(crate) fn find_marks(&self, rows: usize) -> Rc<Vec<(usize, u8)>> {
        if !self.find.open || self.find.matches.is_empty() {
            return Rc::new(Vec::new());
        }
        let rows = rows.max(1);
        let total = self.view_line_count().max(1);
        let fold_generation = self.folding_generation;
        let width_cols = self.width_cols();
        let key = (
            self.find.revision,
            self.find.current,
            total,
            fold_generation,
            width_cols,
            self.soft_wrap,
        );
        {
            let cache = self.find_marks_cache.borrow();
            if let Some((
                revision,
                current,
                cached_total,
                cached_fold,
                cached_width,
                cached_wrap,
                buckets,
            )) = &*cache
                && (
                    *revision,
                    *current,
                    *cached_total,
                    *cached_fold,
                    *cached_width,
                    *cached_wrap,
                ) == key
                && let Some(marks) = buckets.get(&rows)
            {
                return marks.clone();
            }
        }
        let mut buckets: Vec<Option<u8>> = vec![None; rows];
        let wrap_rows = self.soft_wrap.then(|| self.wrap_rows(width_cols));
        for (index, matched) in self.find.matches.iter().enumerate() {
            let view_line = wrap_rows.as_deref().map_or_else(
                || self.folding.view_line(matched.start.line),
                |rows| view_row_index(rows, matched.start),
            );
            let bucket = (view_line.saturating_mul(rows) / total).min(rows - 1);
            let rank = u8::from(self.find.current == Some(index));
            let slot = buckets[bucket].get_or_insert(rank);
            *slot = (*slot).max(rank);
        }
        let marks: Rc<Vec<(usize, u8)>> = Rc::new(
            buckets
                .into_iter()
                .enumerate()
                .filter_map(|(bucket, rank)| rank.map(|rank| (bucket, rank)))
                .collect(),
        );
        let mut cache = self.find_marks_cache.borrow_mut();
        let same_key = matches!(
            &*cache,
            Some((revision, current, cached_total, cached_fold, cached_width, cached_wrap, _))
                if (*revision, *current, *cached_total, *cached_fold, *cached_width, *cached_wrap)
                    == key
        );
        if same_key {
            if let Some((_, _, _, _, _, _, map)) = &mut *cache {
                map.insert(rows, marks.clone());
            }
        } else {
            let mut map = HashMap::new();
            map.insert(rows, marks.clone());
            *cache = Some((key.0, key.1, key.2, key.3, key.4, key.5, map));
        }
        marks
    }

    /// 按文档版本缓存单行链接扫描结果；只扫描被请求的可见行。
    pub(crate) fn links_for_line(&self, line: usize) -> Rc<Vec<qraft_editor::Link>> {
        let version = self.version();
        let mut cache = self.link_cache.borrow_mut();
        if cache.version != version {
            cache.version = version;
            cache.lines.clear();
        }
        if let Some(links) = cache.lines.get(&line) {
            return links.clone();
        }
        let text = self.model.line(line);
        let links = Rc::new(qraft_editor::compute_links_in_line(&text, line + 1));
        cache.lines.insert(line, links.clone());
        links
    }

    /// 位置 `column` 处的可打开链接。
    pub(crate) fn link_at(&self, line: usize, column: usize) -> Option<qraft_editor::Link> {
        self.links_for_line(line)
            .iter()
            .find(|link| link.is_openable() && link.char_range().contains(&column))
            .cloned()
    }

    /// 当前问题标记装饰。
    #[must_use]
    pub fn marker_decorations(&self) -> &[qraft_editor::MarkerDecoration] {
        &self.marker_decorations
    }

    /// 设置语义高亮 token（字节范围）。
    pub fn set_semantic_tokens(&mut self, tokens: Vec<SemanticToken>, cx: &mut Context<Self>) {
        self.semantic_tokens = tokens;
        cx.notify();
    }

    /// 当前语义高亮 token。
    #[must_use]
    pub fn semantic_tokens(&self) -> &[SemanticToken] {
        &self.semantic_tokens
    }

    /// 清除语义高亮 token。
    pub fn clear_semantic_tokens(&mut self, cx: &mut Context<Self>) {
        if !self.semantic_tokens.is_empty() {
            self.semantic_tokens.clear();
            cx.notify();
        }
    }

    /// 设置 Unicode 警告高亮（易混淆/不可见字符的字节范围）。
    pub fn set_unicode_highlights(&mut self, ranges: Vec<Range<usize>>, cx: &mut Context<Self>) {
        self.unicode_highlights = ranges;
        cx.notify();
    }

    /// 当前 Unicode 警告高亮范围。
    #[must_use]
    pub fn unicode_highlights(&self) -> &[Range<usize>] {
        &self.unicode_highlights
    }

    /// 是否显示 Unicode 警告高亮（`editor.unicodeHighlight`）。
    pub fn set_unicode_highlight(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.unicode_highlight = enabled;
        cx.notify();
    }

    /// 请求光标所在位置的 hover（由 `lsp.hover_provider` 提供）。
    pub fn request_hover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let position = self.primary_selection().head;
        self.request_hover_at(position, window, cx);
    }

    /// 请求指定位置的 hover。
    pub fn request_hover_at(
        &mut self,
        position: ModelPosition,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(provider) = self.lsp.hover_provider.clone() else {
            if self.hover.take().is_some() {
                cx.notify();
            }
            return;
        };
        if self.hover_position == Some(position) {
            return;
        }
        self.hover_position = Some(position);
        let offset = {
            let inner = self.model.borrow();
            let document = inner.text.document();
            document.position_to_byte_with_eol(position, inner.text.eol())
        };
        let full = self.model.value();
        let rope = Rope::from(full.as_ref());
        let task = provider.hover(&rope, offset, window, cx);
        let weak = cx.weak_entity();
        self.hover_task = Some(cx.spawn(async move |_, async_cx| {
            let result = task.await;
            let _ = weak.update(async_cx, |state, cx| {
                let Ok(hover) = result else {
                    state.hover = None;
                    cx.notify();
                    return;
                };
                state.hover = hover.map(|hover| HoverPopup {
                    text: hover_text(&hover),
                    line: position.line,
                    column: position.column,
                });
                cx.notify();
            });
        }));
    }

    /// 关闭 hover 浮层。
    pub fn clear_hover(&mut self, cx: &mut Context<Self>) {
        self.hover_position = None;
        if self.hover.take().is_some() {
            cx.notify();
        }
    }

    /// 设置参数提示浮层：`prefix` 为括号前签名（如 `fn greet`），`parameters` 为参数标签，
    /// `active_parameter` 为当前活动参数序号（0 基，越界时夹到末位）。
    pub fn set_signature_help(
        &mut self,
        prefix: impl Into<String>,
        parameters: Vec<String>,
        active_parameter: usize,
        cx: &mut Context<Self>,
    ) {
        let active_parameter = if parameters.is_empty() {
            0
        } else {
            active_parameter.min(parameters.len() - 1)
        };
        let popup = SignatureHelpPopup {
            prefix: prefix.into(),
            parameters,
            active_parameter,
        };
        if self.signature_help.as_ref() != Some(&popup) {
            self.signature_help = Some(popup);
            cx.notify();
        }
    }

    /// 关闭参数提示浮层。
    pub fn clear_signature_help(&mut self, cx: &mut Context<Self>) {
        if self.signature_help.take().is_some() {
            cx.notify();
        }
    }

    /// 当前参数提示快照：`(签名前缀, 参数列表, 活动参数序号)`。
    #[must_use]
    pub fn signature_help_snapshot(&self) -> Option<(String, Vec<String>, usize)> {
        self.signature_help.as_ref().map(|popup| {
            (
                popup.prefix.clone(),
                popup.parameters.clone(),
                popup.active_parameter,
            )
        })
    }

    /// 在指定位置设置内联幽灵文本（inline completion 建议）；空文本等同清除。
    pub fn set_ghost_text_at(
        &mut self,
        position: ModelPosition,
        text: impl Into<String>,
        cx: &mut Context<Self>,
    ) {
        let text = text.into();
        self.ghost_text = (!text.is_empty()).then_some(GhostText {
            line: position.line,
            column: position.column,
            text,
        });
        cx.notify();
    }

    /// 在主光标位置设置幽灵文本。
    pub fn set_ghost_text(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        let position = self.primary_selection().head;
        self.set_ghost_text_at(position, text, cx);
    }

    /// 当前幽灵文本。
    #[must_use]
    pub fn ghost_text(&self) -> Option<&GhostText> {
        self.ghost_text.as_ref()
    }

    /// 清除幽灵文本。
    pub fn clear_ghost_text(&mut self, cx: &mut Context<Self>) {
        if self.ghost_text.take().is_some() {
            cx.notify();
        }
    }

    /// 接受幽灵文本：仅在主光标为空选区且仍位于建议位置时插入。
    pub fn accept_ghost_text(&mut self, cx: &mut Context<Self>) -> bool {
        if self.is_read_only() || self.disabled {
            return false;
        }
        let Some(ghost) = self.ghost_text.clone() else {
            return false;
        };
        let primary = self.primary_selection();
        let position = ModelPosition::new(ghost.line, ghost.column);
        if !primary.is_empty() || primary.head != position {
            self.clear_ghost_text(cx);
            return false;
        }
        self.edit_text(cx, |model| model.insert(&ghost.text));
        true
    }

    // ============================================================
    // 补全
    // ============================================================

    /// 在用户输入后询问补全提供器并异步显示候选。
    pub(crate) fn request_completion(
        &mut self,
        inserted: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_read_only() || self.disabled || self.single_line {
            return;
        }
        let Some(provider) = self.lsp.completion_provider.clone() else {
            return;
        };
        if inserted.is_empty() {
            return;
        }
        let offset = self.cursor();
        if !provider.is_completion_trigger(offset, inserted, cx) {
            return;
        }
        let full = self.model.value();
        let rope = Rope::from(full.as_ref());
        let context = CompletionContext {
            trigger_kind: CompletionTriggerKind::INVOKED,
            trigger_character: None,
        };
        self.completion_request = self.completion_request.wrapping_add(1);
        let request = self.completion_request;
        self.completion = Some(CompletionPopup {
            items: Vec::new(),
            selected: 0,
            loading: true,
        });
        cx.notify();
        let task: Task<anyhow::Result<CompletionResponse>> =
            provider.completions(&rope, offset, context, window, cx);
        let weak = cx.weak_entity();
        cx.spawn(async move |_, async_cx| {
            let result = task.await;
            let _ = weak.update(async_cx, |state, cx| {
                if state.completion_request != request {
                    return;
                }
                let Ok(response) = result else {
                    if state.completion.take().is_some() {
                        cx.notify();
                    }
                    return;
                };
                let items = match response {
                    CompletionResponse::Array(items) => items,
                    CompletionResponse::List(list) => list.items,
                };
                state.completion = Some(CompletionPopup {
                    items,
                    selected: 0,
                    loading: false,
                });
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn completion_move(&mut self, delta: isize, cx: &mut Context<Self>) -> bool {
        let Some(popup) = self.completion.as_mut() else {
            return false;
        };
        if popup.loading || popup.items.is_empty() {
            return false;
        }
        let len = popup.items.len() as isize;
        popup.selected = ((popup.selected as isize + delta).rem_euclid(len)) as usize;
        cx.notify();
        true
    }

    /// 接受当前补全项：在光标处插入其 `insert_text`（提供器约定为已输入前缀后的后缀）。
    pub(crate) fn accept_completion(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(popup) = self.completion.as_ref() else {
            return false;
        };
        if popup.loading {
            return false;
        }
        if popup.items.is_empty() {
            self.completion = None;
            cx.notify();
            return true;
        }
        let Some(popup) = self.completion.take() else {
            return false;
        };
        let Some(item) = popup
            .items
            .get(popup.selected.min(popup.items.len().saturating_sub(1)))
        else {
            cx.notify();
            return true;
        };
        let text = item
            .insert_text
            .clone()
            .unwrap_or_else(|| item.label.clone());
        if !text.is_empty() && self.editable() {
            self.edit_text(cx, |model| model.insert(&text));
        } else {
            cx.notify();
        }
        true
    }

    pub(crate) fn close_completion(&mut self, cx: &mut Context<Self>) {
        self.completion_request = self.completion_request.wrapping_add(1);
        if self.completion.take().is_some() {
            cx.notify();
        }
    }

    #[must_use]
    pub(crate) fn text_decorations(&self, id: usize) -> Vec<TextDecoration> {
        self.text_decorations.get(&id).cloned().unwrap_or_default()
    }

    // ============================================================
    // 供渲染层读取的汇总
    // ============================================================

    /// 所有范围装饰（按集合顺序拼接）。
    pub(crate) fn all_range_decorations(&self) -> Vec<RangeDecoration> {
        self.range_decorations.values().flatten().cloned().collect()
    }

    /// 所有文本装饰（按集合顺序拼接）。
    pub(crate) fn all_text_decorations(&self) -> Vec<TextDecoration> {
        self.text_decorations.values().flatten().cloned().collect()
    }

    pub(crate) fn set_frame(&mut self, frame: EditorFrame) -> bool {
        let changed = frame.viewport.width != self.frame.viewport.width
            || frame.viewport.height != self.frame.viewport.height
            || frame.char_width != self.frame.char_width
            || frame.line_height != self.frame.line_height
            || frame.gutter_width != self.frame.gutter_width
            || frame.text_origin != self.frame.text_origin
            || frame.bounds != self.frame.bounds
            || !self.measured;
        self.frame = frame;
        self.measured = true;
        if changed {
            self.clamp_scroll();
        }
        changed
    }

    /// 与当前选区相同的其余文本区间（字节范围，最多 999 条，与 rscode
    /// selectionHighlighter 一致：仅单行选区、长度 ≤200、超大数据集跳过）。
    pub(crate) fn selection_highlights(&self) -> Rc<Vec<Range<usize>>> {
        if !self.selection_highlight || self.find.open || self.selections.len() != 1 {
            return Rc::new(Vec::new());
        }
        let selection = self.primary_selection();
        if selection.is_empty() || selection.start().line != selection.end().line {
            return Rc::new(Vec::new());
        }
        let start = selection.start();
        let end = selection.end();
        let key = (
            self.model.version(),
            start.line,
            start.column,
            end.line,
            end.column,
        );
        {
            let cache = self.selection_highlights.borrow();
            if cache.key == Some(key) {
                return cache.ranges.clone();
            }
        }
        let mut highlights = Vec::new();
        {
            let inner = self.model.borrow();
            let document = inner.text.document();
            if document.line_count() <= 300_000 {
                let line = document.line(start.line);
                let needle: String = line
                    .chars()
                    .skip(start.column)
                    .take(end.column.saturating_sub(start.column))
                    .collect();
                if !needle.trim().is_empty()
                    && needle.chars().count() <= self.selection_highlight_max_length
                {
                    let options = qraft_editor::FindOptions {
                        case_sensitive: true,
                        whole_word: false,
                        regex: false,
                    };
                    if let Ok(matches) =
                        qraft_editor::find_matches_limited(document, &needle, options, 1000)
                    {
                        let selected: Vec<Range<usize>> = self
                            .selections
                            .iter()
                            .filter(|item| !item.is_empty())
                            .map(|item| {
                                document
                                    .position_to_byte_with_eol(item.start(), qraft_editor::Eol::Lf)
                                    ..document.position_to_byte_with_eol(
                                        item.end(),
                                        qraft_editor::Eol::Lf,
                                    )
                            })
                            .collect();
                        for found in matches {
                            if selected.iter().any(|range| {
                                range.start < found.byte_range.end
                                    && found.byte_range.start < range.end
                            }) {
                                continue;
                            }
                            highlights.push(found.byte_range);
                            if highlights.len() >= 999 {
                                break;
                            }
                        }
                    }
                }
            }
        }
        let ranges = Rc::new(highlights);
        let mut cache = self.selection_highlights.borrow_mut();
        cache.key = Some(key);
        cache.ranges = ranges.clone();
        ranges
    }

    pub(crate) fn is_read_only(&self) -> bool {
        self.read_only || self.builder_readonly
    }

    pub(crate) fn editable(&self) -> bool {
        !self.is_read_only() && !self.disabled
    }
}

/// 可复用的代码编辑器元素。
///
/// 渲染完全由本组件自行完成（可见行虚拟化、选区/光标、滚动、语法高亮）。
#[derive(IntoElement)]
pub struct CodeEditor {
    state: Entity<CodeEditorState>,
    style: StyleRefinement,
    readonly: bool,
    font_size: Option<Pixels>,
    theme: Option<EditorTheme>,
    find_labels: Option<FindLabels>,
    completion_labels: Option<CompletionLabels>,
    menu_labels: Option<EditorMenuLabels>,
    menu_extender: Option<EditorMenuExtender>,
}

impl CodeEditor {
    /// 绑定一个编辑器状态。
    pub fn new(state: &Entity<CodeEditorState>) -> Self {
        Self {
            state: state.clone(),
            style: StyleRefinement::default(),
            readonly: false,
            font_size: None,
            theme: None,
            find_labels: None,
            completion_labels: None,
            menu_labels: None,
            menu_extender: None,
        }
    }

    /// 只读模式仍可聚焦、选择、复制，只拒绝修改。
    pub const fn readonly(mut self, readonly: bool) -> Self {
        self.readonly = readonly;
        self
    }

    /// 编辑器字号；默认为主题等宽字号。
    pub const fn text_size(mut self, size: Pixels) -> Self {
        self.font_size = Some(size);
        self
    }

    /// 覆盖编辑器外观（颜色 / 字体）；未设置的字段沿用全局主题。
    pub fn theme(mut self, theme: EditorTheme) -> Self {
        self.theme = Some(theme);
        self
    }

    /// 渲染期覆盖内置查找/替换浮层文案（宿主本地化）；默认沿用状态上的文案。
    pub fn find_labels(mut self, labels: FindLabels) -> Self {
        self.find_labels = Some(labels);
        self
    }

    /// 渲染期覆盖补全浮层加载/空态文案（宿主本地化）。
    pub fn completion_labels(mut self, labels: CompletionLabels) -> Self {
        self.completion_labels = Some(labels);
        self
    }

    /// 渲染期覆盖右键菜单文案（宿主本地化）。
    pub fn menu_labels(mut self, labels: EditorMenuLabels) -> Self {
        self.menu_labels = Some(labels);
        self
    }

    /// 宿主追加右键菜单项（在默认编辑命令之后调用）。
    pub fn context_menu_extender(mut self, extender: EditorMenuExtender) -> Self {
        self.menu_extender = Some(extender);
        self
    }
}

impl Styled for CodeEditor {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl RenderOnce for CodeEditor {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        render::render_editor(self, window, cx)
    }
}

type CodeEditorParts = (
    Entity<CodeEditorState>,
    StyleRefinement,
    bool,
    Option<Pixels>,
    Option<EditorTheme>,
    Option<FindLabels>,
    Option<CompletionLabels>,
    Option<EditorMenuLabels>,
    Option<EditorMenuExtender>,
);

impl CodeEditor {
    pub(crate) fn into_parts(self) -> CodeEditorParts {
        (
            self.state,
            self.style,
            self.readonly,
            self.font_size,
            self.theme,
            self.find_labels,
            self.completion_labels,
            self.menu_labels,
            self.menu_extender,
        )
    }
}

/// 字符偏移转文档位置（片段会话使用当前行尾）。
pub(crate) fn offset_to_position(state: &CodeEditorState, char_offset: usize) -> ModelPosition {
    let inner = state.model.borrow();
    inner.text.document().offset_to_position(char_offset)
}

/// 把一行按显示列贪心折行，返回每段的字符列范围。
fn wrap_line(line: &str, tab_size: usize, width_cols: usize) -> Vec<(usize, usize)> {
    let tab_size = tab_size.max(1);
    let width_cols = width_cols.max(1);
    let mut rows = Vec::new();
    let mut start_col = 0usize;
    let mut column = 0usize;
    let mut width = 0usize;
    for ch in line.chars() {
        let char_width = if ch == '\t' {
            tab_size - column % tab_size
        } else {
            1
        };
        if width > 0 && width + char_width > width_cols {
            rows.push((start_col, column));
            start_col = column;
            width = 0;
        }
        column += 1;
        width += char_width;
    }
    rows.push((start_col, column));
    rows
}

/// 从纯文本计算折叠候选（0 基闭区间）。
#[must_use]
pub fn fold_candidates(text: &str, tab_size: usize) -> Vec<FoldRange> {
    let document = qraft_editor::TextDocument::from_text(text);
    qraft_editor::compute_fold_ranges(document.lines(), tab_size.max(1), None)
        .into_iter()
        .map(|range| FoldRange::new(range.start, range.end))
        .collect()
}

/// 用 `qraft-editor` 计算并应用折叠候选。
pub fn apply_fold_candidates(
    state: &mut CodeEditorState,
    text: &str,
    tab_size: usize,
    cx: &mut Context<CodeEditorState>,
) {
    let folds = fold_candidates(text, tab_size);
    state.apply_highlighter_fold_candidates(folds, cx);
}

/// 用内置模型检测缩进；没有可判断样本时返回 `None`。
#[must_use]
pub fn detect_indentation(text: &str) -> Option<qraft_editor::Indentation> {
    qraft_editor::detect_indentation(text)
}

fn marked_string_text(value: &MarkedString) -> String {
    match value {
        MarkedString::String(text) => text.clone(),
        MarkedString::LanguageString(value) => value.value.clone(),
    }
}

fn hover_text(hover: &Hover) -> String {
    match &hover.contents {
        HoverContents::Scalar(value) => marked_string_text(value),
        HoverContents::Array(values) => values
            .iter()
            .map(marked_string_text)
            .collect::<Vec<_>>()
            .join(
                "
",
            ),
        HoverContents::Markup(markup) => markup.value.clone(),
    }
}

fn char_to_byte_offset(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte, _)| byte)
}

/// 标记空范围扩词时使用的简单标识符范围（char 列）。
fn word_range_at(lines: &[String], position: ModelPosition) -> Option<Range<usize>> {
    let line = lines.get(position.line)?;
    let chars: Vec<char> = line.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let column = position.column;
    let probe = if column < chars.len() && is_word(chars[column]) {
        column
    } else if column > 0 && is_word(chars[column - 1]) {
        column - 1
    } else {
        return None;
    };
    let mut start = probe;
    while start > 0 && is_word(chars[start - 1]) {
        start -= 1;
    }
    let mut end = probe + 1;
    while end < chars.len() && is_word(chars[end]) {
        end += 1;
    }
    Some(start..end)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use gpui::test::TestWindowExt as _;
    use gpui::{
        AnyWindowHandle, EntityInputHandler as _, ParentElement, Render, Styled, TestAppContext,
        div, px, size,
    };

    use super::*;

    struct EditorHost {
        state: Entity<CodeEditorState>,
    }

    impl Render for EditorHost {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(CodeEditor::new(&self.state).h(px(200.)))
        }
    }

    struct ReadonlyHost {
        state: Entity<CodeEditorState>,
    }

    impl Render for ReadonlyHost {
        fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
            div()
                .size_full()
                .child(CodeEditor::new(&self.state).readonly(true).h(px(200.)))
        }
    }

    #[test]
    fn wrap_line_splits_by_display_columns() {
        assert_eq!(wrap_line("abcdef", 4, 4), vec![(0, 4), (4, 6)]);
        assert_eq!(wrap_line("", 4, 4), vec![(0, 0)]);
        assert_eq!(wrap_line("a\tb", 4, 4), vec![(0, 2), (2, 3)]);
        assert_eq!(wrap_line("a\tb", 4, 3), vec![(0, 1), (1, 2), (2, 3)]);
    }

    #[gpui::test]
    fn shared_edit_stack_undoes_and_redoes_another_editor(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let stack = SharedEditStack::default();
        let slot = Rc::new(RefCell::new(None));
        let slot_in = slot.clone();
        let stack_in = stack.clone();
        let handle = cx.open_window(size(px(420.), px(240.)), move |window, cx| {
            let a = cx.new(|cx| {
                CodeEditorState::new(window, cx)
                    .line_number(true)
                    .shared_edit_stack(stack_in.clone())
            });
            let b = cx.new(|cx| {
                CodeEditorState::new(window, cx)
                    .line_number(true)
                    .shared_edit_stack(stack_in.clone())
            });
            a.update(cx, |a, cx| a.set_value("old", window, cx));
            b.update(cx, |b, cx| b.set_value("other", window, cx));
            *slot_in.borrow_mut() = Some((a.clone(), b.clone()));
            gpui::base::Root::new(cx.new(|_| EditorHost { state: b }), window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let (a, b) = slot.borrow().clone().expect("editors");
        let _ = cx.update_window(any, |_, window, cx| {
            let before_selection = Selection::caret(ModelPosition::new(0, 1));
            let after_selection = Selection::caret(ModelPosition::new(0, 3));
            a.update(cx, |a, cx| a.set_value("new", window, cx));
            stack.push(
                a.downgrade(),
                "old".to_string(),
                "new".to_string(),
                Some(before_selection),
                Some(after_selection),
            );
            b.update(cx, |b, cx| {
                b.undo(cx);
            });
            assert_eq!(a.read(cx).value().as_ref(), "old");
            assert_eq!(a.read(cx).primary_selection(), before_selection);
            b.update(cx, |b, cx| {
                b.redo(cx);
            });
            assert_eq!(a.read(cx).value().as_ref(), "new");
            assert_eq!(a.read(cx).primary_selection(), after_selection);

            a.update(cx, |a, cx| a.set_value("ab", window, cx));
            stack.push(
                a.downgrade(),
                "a".to_string(),
                "ab".to_string(),
                Some(Selection::caret(ModelPosition::new(0, 1))),
                Some(Selection::caret(ModelPosition::new(0, 2))),
            );
            a.update(cx, |a, cx| a.set_value("abc", window, cx));
            stack.push(
                a.downgrade(),
                "ab".to_string(),
                "abc".to_string(),
                Some(Selection::caret(ModelPosition::new(0, 2))),
                Some(Selection::caret(ModelPosition::new(0, 3))),
            );
            b.update(cx, |b, cx| {
                b.undo(cx);
            });
            assert_eq!(a.read(cx).value().as_ref(), "a");
            assert_eq!(
                a.read(cx).primary_selection(),
                Selection::caret(ModelPosition::new(0, 1))
            );
        });
    }

    #[gpui::test]
    fn before_decoration_reserves_inline_layout_width(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(420.), px(240.)), move |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_value("let x = 1;", window, cx);
                state.define_decoration_type(
                    "blame",
                    serde_json::json!({
                        "isWholeLine": true,
                        "before": { "contentText": "Ada " },
                    }),
                    cx,
                );
                state.set_rich_decorations(
                    "blame",
                    &serde_json::json!([{
                        "range": {
                            "startLineNumber": 1,
                            "startColumn": 1,
                            "endLineNumber": 1,
                            "endColumn": 1
                        }
                    }]),
                    cx,
                );
            });
            *slot.borrow_mut() = Some(state.clone());
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert!(state.read(cx).before_shift(0, true) > 0.0);
        });
    }

    #[gpui::test]
    fn wrap_rows_incrementally_updates_single_line_edits(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let window = cx.open_window(size(px(420.), px(240.)), |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_soft_wrap(true, window, cx);
                state.set_value("abcdefghij\nb", window, cx);
                let rows_before = state
                    .wrap_rows(5)
                    .iter()
                    .filter(|row| row.model_line == 0)
                    .count();
                assert_eq!(rows_before, 2);

                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 0)), cx);
                state.insert_text("xy", cx);
                let rows_after = state
                    .wrap_rows(5)
                    .iter()
                    .filter(|row| row.model_line == 0)
                    .count();
                assert_eq!(rows_after, 3);
                assert_eq!(
                    state
                        .wrap_rows(5)
                        .iter()
                        .filter(|row| row.model_line == 1)
                        .count(),
                    1
                );

                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 0)), cx);
                state.insert_text("z\n", cx);
                let rows = state.wrap_rows(5);
                assert!(rows.iter().any(|row| row.model_line == 2));
            });
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let _ = window;
    }

    #[test]
    fn view_row_index_matches_linear_semantics_with_binary_search() {
        let row = |model_line, start_col, end_col| WrapRow {
            model_line,
            start_col,
            end_col,
            first: start_col == 0,
            indent_cols: 0,
        };
        let rows = vec![
            row(0, 0, 4),
            row(0, 4, 6),
            row(1, 0, 3),
            row(4, 0, 2),
            row(4, 2, 5),
        ];
        assert_eq!(view_row_index(&rows, ModelPosition::new(0, 0)), 0);
        assert_eq!(view_row_index(&rows, ModelPosition::new(0, 3)), 0);
        assert_eq!(view_row_index(&rows, ModelPosition::new(0, 4)), 1);
        assert_eq!(view_row_index(&rows, ModelPosition::new(0, 6)), 1);
        assert_eq!(view_row_index(&rows, ModelPosition::new(1, 2)), 2);
        assert_eq!(view_row_index(&rows, ModelPosition::new(4, 3)), 4);
        // 隐藏/越界模型行与旧线性扫描一致回退末行。
        assert_eq!(view_row_index(&rows, ModelPosition::new(2, 0)), 4);
        assert_eq!(view_row_index(&rows, ModelPosition::new(9, 0)), 4);
        assert_eq!(view_row_index(&[], ModelPosition::new(0, 0)), 0);
    }

    #[gpui::test]
    fn find_and_minimap_marks_cache_multiple_bucket_resolutions(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(420.), px(240.)), move |window, cx| {
            let state = cx.new(|cx| {
                let mut state = CodeEditorState::new(window, cx);
                state.set_value("foo\n".repeat(30), window, cx);
                state
            });
            *slot.borrow_mut() = Some(state.clone());
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            state.update(cx, |state, cx| {
                state.open_find(false, cx);
                state.set_find_query("foo", cx);
                assert_eq!(state.find.matches.len(), 30);

                let fine = state.find_marks(8);
                let coarse = state.find_marks(4);
                assert!(!fine.is_empty() && !coarse.is_empty());
                assert!(Rc::ptr_eq(&fine, &state.find_marks(8)));
                assert!(Rc::ptr_eq(&coarse, &state.find_marks(4)));
                assert!(
                    fine.iter().any(|(_, rank)| *rank == 1),
                    "当前命中应标为 rank 1"
                );

                // 当前项变化不重算匹配，但桶缓存应随之失效。
                state.find.current = Some(29);
                let moved = state.find_marks(8);
                assert!(!Rc::ptr_eq(&fine, &moved));

                // minimap 与 overview 使用不同桶数时，两份缓存共存而不是互相冲刷。
                state.set_diagnostics(
                    vec![Diagnostic {
                        range: 0..3,
                        severity: DiagnosticSeverity::Error,
                        message: "error".to_string(),
                    }],
                    cx,
                );
                let ten = state.minimap_marks(10);
                let twenty = state.minimap_marks(20);
                assert!(!ten.is_empty() && !twenty.is_empty());
                assert!(Rc::ptr_eq(&ten, &state.minimap_marks(10)));
                assert!(Rc::ptr_eq(&twenty, &state.minimap_marks(20)));
            });
        });
    }

    #[gpui::test]
    fn builder_readonly_blocks_edits_after_render(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(480.), px(320.)), move |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_value("abc", window, cx);
            });
            *slot.borrow_mut() = Some(state.clone());
            let view = cx.new(|_| ReadonlyHost { state });
            gpui::base::Root::new(view, window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
        });
        let state = state_slot.borrow().clone().expect("state");
        let _ = cx.update_window(any, |_, window, cx| {
            state.update(cx, |state, cx| {
                assert!(!state.editable());
                state.insert_text("x", cx);
                state.backspace(cx);
                state.replace_text_in_range(None, "y", window, cx);
                assert_eq!(state.value().as_ref(), "abc");
            });
        });
    }

    #[gpui::test]
    fn find_replace_commands_and_smart_select(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(480.), px(320.)), move |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_value(
                    "foo bar foo
baz foo",
                    window,
                    cx,
                );
                state.open_find(false, cx);
                state.set_find_query("foo", cx);
                assert_eq!(state.find_snapshot().match_count, 3);
                state.find_step(true, cx);
                assert_eq!(state.selected_text().as_ref(), "foo");
                state.find_step(true, cx);
                assert_eq!(state.primary_selection().start(), ModelPosition::new(0, 8));

                state.open_find(true, cx);
                state.find.focus = super::find::FindFocus::Replacement;
                state.set_find_replacement("qux", cx);
                state.replace_all_find(cx);
                assert_eq!(
                    state.value().as_ref(),
                    "qux bar qux
baz qux"
                );
                state.close_find(cx);

                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 0)), cx);
                assert!(state.execute(EditorCommand::DuplicateLines, window, cx));
                assert_eq!(
                    state.value().as_ref(),
                    "qux bar qux
qux bar qux
baz qux"
                );

                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 1)), cx);
                assert!(state.execute(EditorCommand::ExpandSelection, window, cx));
                let word = state.primary_selection();
                assert_eq!(word.start(), ModelPosition::new(0, 0));
                assert_eq!(word.end(), ModelPosition::new(0, 3));
                assert!(state.execute(EditorCommand::ExpandSelection, window, cx));
                assert!(state.primary_selection().end() > word.end());
                assert!(state.execute(EditorCommand::ShrinkSelection, window, cx));
                assert_eq!(state.primary_selection(), word);

                state.set_value("let a = a + a;", window, cx);
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 4)), cx);
                state.execute(EditorCommand::SelectNextOccurrence, window, cx);
                assert_eq!(state.selections.len(), 1);
                assert_eq!(state.selected_text().as_ref(), "a");
                state.execute(EditorCommand::SelectNextOccurrence, window, cx);
                assert_eq!(state.selections.len(), 2);

                assert!(!state.execute(EditorCommand::MoveLinesDown, window, cx));
                state.set_value(
                    "one
two", window, cx,
                );
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 0)), cx);
                assert!(state.execute(EditorCommand::MoveLinesDown, window, cx));
                assert_eq!(
                    state.value().as_ref(),
                    "two
one"
                );
            });
            *slot.borrow_mut() = Some(state.clone());
            let view = cx.new(|_| EditorHost { state });
            gpui::base::Root::new(view, window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");
        let _ = cx.update_window(any, |_, window, cx| {
            state.update(cx, |state, cx| {
                state.set_minimap(true, cx);
                state.set_sticky_scroll(true, cx);
                state.set_render_whitespace(true, cx);
            });
            window.draw(cx).clear(cx);
        });
    }

    #[gpui::test]
    fn find_preserve_case_regex_and_single_replace(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(480.), px(320.)), move |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_value("foo Foo FOO", window, cx);
                state.open_find(true, cx);
                state.set_find_query("foo", cx);
                state.toggle_find_option(3, cx);
                assert!(state.find_snapshot().preserve_case);
                state.set_find_replacement("bar", cx);
                state.replace_all_find(cx);
                assert_eq!(state.value().as_ref(), "bar Bar BAR");

                state.set_value("x1 y22", window, cx);
                state.open_find(true, cx);
                state.set_find_options(true, false, true, false, cx);
                state.set_find_query(r"(?P<letter>[a-z])(?P<num>\d+)", cx);
                state.set_find_replacement("${num}-\\U${letter}", cx);
                assert_eq!(state.find_snapshot().match_count, 2);
                state.replace_all_find(cx);
                assert_eq!(state.value().as_ref(), "1-X 22-Y");

                state.set_value("one one one", window, cx);
                state.open_find(true, cx);
                state.set_find_options(false, false, false, false, cx);
                state.set_find_query("one", cx);
                state.set_find_replacement("two", cx);
                state.find_step(true, cx);
                state.replace_current_find(cx);
                assert_eq!(state.value().as_ref(), "two one one");
                state.replace_all_find(cx);
                assert_eq!(state.value().as_ref(), "two two two");

                state.set_value("foo foo foo", window, cx);
                state.set_selection_raw(
                    Selection {
                        anchor: ModelPosition::new(0, 4),
                        head: ModelPosition::new(0, 7),
                    },
                    cx,
                );
                state.open_find(false, cx);
                state.set_find_options(false, false, false, false, cx);
                state.set_find_query("foo", cx);
                assert_eq!(state.find_snapshot().match_count, 3);
                state.toggle_find_in_selection(cx);
                assert!(state.find_snapshot().in_selection);
                assert_eq!(state.find_snapshot().match_count, 1);
                state.set_find_replacement("bar", cx);
                state.replace_all_find(cx);
                assert_eq!(state.value().as_ref(), "foo bar foo");
                state.toggle_find_in_selection(cx);
                assert!(!state.find_snapshot().in_selection);

                state.set_value("a one b one c", window, cx);
                state.set_selection_raw(
                    Selection {
                        anchor: ModelPosition::new(0, 2),
                        head: ModelPosition::new(0, 5),
                    },
                    cx,
                );
                state.open_find(false, cx);
                state.set_find_query("one", cx);
                state.toggle_find_in_selection(cx);
                assert_eq!(state.find_snapshot().match_count, 1);
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 0)), cx);
                state.insert_text("x ", cx);
                assert_eq!(state.find_snapshot().match_count, 1);
                state.set_find_replacement("X", cx);
                state.replace_all_find(cx);
                assert_eq!(state.value().as_ref(), "x a X b one c");

                state.close_find(cx);
                assert!(!state.find_snapshot().open);
            });
            *slot.borrow_mut() = Some(state.clone());
            let view = cx.new(|_| EditorHost { state });
            gpui::base::Root::new(view, window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");
        let _ = cx.update_window(any, |_, window, cx| {
            state.update(cx, |state, cx| {
                state.open_find(true, cx);
                state.set_find_query("foo", cx);
                state.set_find_replacement("bar", cx);
                state.find.focus = super::find::FindFocus::Replacement;
            });
            window.draw(cx).clear(cx);
        });
    }

    #[gpui::test]
    fn auto_close_surrounds_selection_and_deletes_pairs(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let window = cx.open_window(size(px(320.), px(200.)), |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_language_name("rust", cx);
                state.set_value("word", window, cx);
                state.select_all(cx);
                state.replace_text_in_range(None, "(", window, cx);
                assert_eq!(state.value().as_ref(), "(word)");
                assert_eq!(state.selected_text().as_ref(), "word");

                state.set_value("a", window, cx);
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 0)), cx);
                state.replace_text_in_range(None, "(", window, cx);
                assert_eq!(state.value().as_ref(), "(a");

                state.set_value("", window, cx);
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 0)), cx);
                state.replace_text_in_range(None, "(", window, cx);
                assert_eq!(state.value().as_ref(), "()");
                state.replace_text_in_range(None, "\"", window, cx);
                assert_eq!(state.value().as_ref(), "(\"\")");
                assert_eq!(state.cursor_position().character, 2);
                assert!(super::input::try_delete_pair(state, cx));
                assert_eq!(state.value().as_ref(), "()");
                assert_eq!(state.cursor_position().character, 1);
                assert!(super::input::try_delete_pair(state, cx));
                assert_eq!(state.value().as_ref(), "");

                state.set_value("foo bar foo baz foo", window, cx);
                state.set_selection_raw(
                    Selection {
                        anchor: ModelPosition::new(0, 0),
                        head: ModelPosition::new(0, 3),
                    },
                    cx,
                );
                assert_eq!(state.selection_highlights().as_slice(), &[8..11, 16..19]);
                let options = EditorOptions {
                    selection_highlight: false,
                    ..state.options()
                };
                state.set_options(options, cx);
                assert!(state.selection_highlights().is_empty());
            });
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let _ = window;
    }

    #[gpui::test]
    fn enter_between_brackets_indents_and_places_closing_brace(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let window = cx.open_window(size(px(320.), px(200.)), |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_language_name("rust", cx);
                state.set_value("fn f() {}", window, cx);
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 8)), cx);
                super::input::insert_newline(state, false, cx);
                assert_eq!(state.value().as_ref(), "fn f() {\n    \n}");
                assert_eq!(state.primary_selection().head, ModelPosition::new(1, 4));

                state.set_value("  if x {}", window, cx);
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 8)), cx);
                super::input::insert_newline(state, false, cx);
                assert_eq!(state.value().as_ref(), "  if x {\n      \n  }");
                assert_eq!(state.primary_selection().head, ModelPosition::new(1, 6));

                state.set_value("foo bar", window, cx);
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 3)), cx);
                super::input::insert_newline(state, false, cx);
                assert_eq!(state.value().as_ref(), "foo\n bar");
                assert_eq!(state.primary_selection().head, ModelPosition::new(1, 0));
            });
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let _ = window;
    }

    #[gpui::test]
    fn shared_model_syncs_views_and_snippet_selection(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(480.), px(320.)), move |window, cx| {
            let model = EditorModel::new("abc", "rust");
            let left = cx.new(|cx| CodeEditorState::from_model(model.clone(), window, cx));
            let right = cx.new(|cx| CodeEditorState::from_model(model, window, cx));
            left.update(cx, |state, cx| {
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 1)), cx);
                state.insert_text("X", cx);
            });
            assert_eq!(right.read(cx).value().as_ref(), "aXbc");
            left.update(cx, |state, cx| {
                state.insert_snippet("fn ${1:name}()", cx);
                let value = state.value();
                assert_eq!(value.as_ref(), "aXfn name()bc");
                let selected = &value.as_ref()[state.selected_range()];
                assert_eq!(selected, "name");
                assert!(state.snippet_session.is_some());
            });
            assert_eq!(right.read(cx).value().as_ref(), "aXfn name()bc");

            // 自动闭合、闭括号跳过与 Alt 列选择。
            let extra = cx.new(|cx| CodeEditorState::new(window, cx));
            extra.update(cx, |state, cx| {
                state.set_language_name("rust", cx);
                state.replace_text_in_range(None, "(", window, cx);
                assert_eq!(state.value().as_ref(), "()");
                assert_eq!(state.cursor_position().character, 1);
                state.replace_text_in_range(None, ")", window, cx);
                assert_eq!(state.value().as_ref(), "()");
                assert_eq!(state.cursor_position().character, 2);
                state.set_value(
                    "abc
def", window, cx,
                );
                state.column_anchor = Some(ModelPosition::new(0, 1));
                state.update_column_selection(ModelPosition::new(1, 2));
                assert_eq!(state.selections.len(), 2);
            });

            *slot.borrow_mut() = Some(left.clone());
            let view = cx.new(|_| EditorHost { state: left });
            gpui::base::Root::new(view, window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");
        let _ = cx.update_window(any, |_, window, cx| {
            state.update(cx, |state, cx| {
                state.set_injected_texts(vec![qraft_editor::InjectedText::new(0, 1, "hint")], cx);
            });
            window.draw(cx).clear(cx);
            let value = state.read(cx).value();
            assert_eq!(value.as_ref(), "aXfn name()bc");
        });
    }

    #[gpui::test]
    fn decorations_follow_edits_in_self_and_other_views(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let _window = cx.open_window(size(px(480.), px(320.)), |window, cx| {
            let model = EditorModel::new("abc", "rust");
            let left = cx.new(|cx| CodeEditorState::from_model(model.clone(), window, cx));
            let right = cx.new(|cx| CodeEditorState::from_model(model, window, cx));
            left.update(cx, |state, cx| {
                state.create_range_decorations_collection(vec![RangeDecoration::new(1..2)], cx);
                state.create_decorations_collection(
                    vec![TextDecoration::new(1..2, gpui::HighlightStyle::default())],
                    cx,
                );
            });
            right.update(cx, |state, cx| {
                state.create_range_decorations_collection(vec![RangeDecoration::new(1..2)], cx);
                state.set_injected_texts(vec![qraft_editor::InjectedText::new(0, 1, "hint")], cx);
                state.set_semantic_tokens(
                    vec![SemanticToken {
                        range: 1..2,
                        kind: qraft_editor::TokenKind::Function,
                    }],
                    cx,
                );
            });
            left.update(cx, |state, cx| {
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 1)), cx);
                state.insert_text("X", cx);
            });
            let left_state = left.read(cx);
            assert_eq!(left_state.value().as_ref(), "aXbc");
            assert_eq!(left_state.all_range_decorations()[0].range(), &(1..3));
            assert_eq!(left_state.all_text_decorations()[0].range(), &(1..3));
            let right_state = right.read(cx);
            assert_eq!(right_state.all_range_decorations()[0].range(), &(1..3));
            let injected = &right_state.injected_by_line[&0].entries()[0];
            assert_eq!((injected.line, injected.column), (0, 2));
            assert_eq!(right_state.semantic_tokens()[0].range, 1..3);
            left.update(cx, |state, cx| {
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 0)), cx);
                state.insert_text("\n", cx);
            });
            let injected = &right.read(cx).injected_by_line[&1].entries()[0];
            assert_eq!((injected.line, injected.column), (1, 2));
            gpui::base::Root::new(
                cx.new(|_| EditorHost {
                    state: left.clone(),
                }),
                window,
                cx,
            )
        });
    }

    #[gpui::test]
    fn cursor_ops_history_multicursor_and_column_commands(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let _window = cx.open_window(size(px(360.), px(220.)), |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_value(
                    "alpha beta
ab
alpha beta",
                    window,
                    cx,
                );
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 5)), cx);
                state.cursor_model_op(cx, |model| model.move_vertically(true, false, 1));
                assert_eq!(
                    state.primary_selection().head,
                    ModelPosition::new(1, 2),
                    "short line keeps the desired column"
                );
                state.cursor_model_op(cx, |model| model.move_vertically(true, false, 1));
                assert_eq!(
                    state.primary_selection().head,
                    ModelPosition::new(2, 5),
                    "next move restores the desired column"
                );
                assert!(state.cursor_undo(cx));
                assert_eq!(state.primary_selection().head, ModelPosition::new(1, 2));
                assert!(state.cursor_redo(cx));
                assert_eq!(state.primary_selection().head, ModelPosition::new(2, 5));

                // 智能 Home / End 与 Ctrl+Home / Ctrl+End。
                state.set_value(
                    "    let x = 1;
  tail",
                    window,
                    cx,
                );
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 12)), cx);
                state.cursor_model_op(cx, |model| model.move_to_line_edge(false, false));
                assert_eq!(state.primary_selection().head, ModelPosition::new(0, 4));
                state.cursor_model_op(cx, |model| model.move_to_line_edge(false, false));
                assert_eq!(state.primary_selection().head, ModelPosition::new(0, 0));
                state.cursor_model_op(cx, |model| model.move_to_document_edge(false, false));
                state.cursor_model_op(cx, |model| model.move_to_document_edge(true, false));
                assert_eq!(state.primary_selection().head, ModelPosition::new(1, 6));

                // Ctrl+Alt+Up/Down 添加光标、轮换主光标与 Escape 收敛。
                state.set_value(
                    "alpha beta
ab
alpha beta",
                    window,
                    cx,
                );
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 3)), cx);
                assert!(state.execute(EditorCommand::AddCursorBelow, window, cx));
                assert_eq!(state.selections.len(), 2);
                assert_eq!(
                    state.selections[1],
                    Selection::caret(ModelPosition::new(1, 2))
                );
                assert!(state.execute(EditorCommand::FocusNextCursor, window, cx));
                assert_eq!(state.primary_selection().head, ModelPosition::new(1, 2));
                assert!(state.execute(EditorCommand::RemoveSecondaryCursors, window, cx));
                assert_eq!(state.selections.len(), 1);
                state.set_selection_raw(
                    Selection {
                        anchor: ModelPosition::new(0, 0),
                        head: ModelPosition::new(0, 3),
                    },
                    cx,
                );
                assert!(state.execute(EditorCommand::CancelSelection, window, cx));
                assert_eq!(
                    state.primary_selection(),
                    Selection::caret(ModelPosition::new(0, 3))
                );

                // Ctrl+Shift+Alt 列选择。
                state.set_value(
                    "abcdef
ab
abcdef",
                    window,
                    cx,
                );
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 1)), cx);
                assert!(state.execute(EditorCommand::ColumnSelectRight, window, cx));
                assert!(state.execute(EditorCommand::ColumnSelectRight, window, cx));
                assert!(state.execute(EditorCommand::ColumnSelectDown, window, cx));
                assert_eq!(state.selections.len(), 2);
                assert_eq!(
                    state.selections[1],
                    Selection {
                        anchor: ModelPosition::new(1, 1),
                        head: ModelPosition::new(1, 2),
                    }
                );

                // 连续输入合并为一步撤销（模型层 EditKind 分组在 GPUI 编辑路径生效）。
                let extra = cx.new(|cx| CodeEditorState::new(window, cx));
                extra.update(cx, |state, cx| {
                    state.set_value("", window, cx);
                    state.insert_text("a", cx);
                    state.insert_text("b", cx);
                    state.insert_text("c", cx);
                    assert_eq!(state.value().as_ref(), "abc");
                    state.undo(cx);
                    assert_eq!(state.value().as_ref(), "");
                    state.redo(cx);
                    assert_eq!(state.value().as_ref(), "abc");
                });
            });
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
    }

    struct TestHoverProvider;

    impl gpui::component::input::HoverProvider for TestHoverProvider {
        fn hover(
            &self,
            _text: &Rope,
            _offset: usize,
            _window: &mut Window,
            _cx: &mut gpui::App,
        ) -> Task<anyhow::Result<Option<Hover>>> {
            Task::ready(Ok(Some(Hover {
                contents: HoverContents::Markup(lsp_types::MarkupContent {
                    kind: lsp_types::MarkupKind::Markdown,
                    value: "**word**".to_string(),
                }),
                range: None,
            })))
        }
    }

    #[gpui::test]
    fn hover_popup_and_ghost_text_accept(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(480.), px(320.)), move |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_value("fn main() {}", window, cx);
                state.lsp_mut().hover_provider = Some(Rc::new(TestHoverProvider));
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 3)), cx);
                state.request_hover(window, cx);
            });
            *slot.borrow_mut() = Some(state.clone());
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");
        cx.run_until_parked();
        let _ = cx.update_window(any, |_, window, cx| {
            let hover = state
                .read(cx)
                .hover
                .as_ref()
                .map(|hover| hover.text.clone())
                .expect("hover popup");
            assert!(hover.contains("word"));
            state.update(cx, |state, cx| {
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 12)), cx);
                state.set_ghost_text(" // done", cx);
                assert_eq!(
                    state.ghost_text().map(|ghost| ghost.text.as_str()),
                    Some(" // done")
                );
                assert!(state.accept_ghost_text(cx));
                assert_eq!(state.value().as_ref(), "fn main() {} // done");
                assert!(state.ghost_text().is_none());
            });
            let _ = window;
        });
    }

    #[gpui::test]
    fn view_zones_add_track_and_extend_scroll(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let _window = cx.open_window(size(px(480.), px(320.)), |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_value("a\nb\nc\nd", window, cx);
                state.frame.viewport = size(px(80.), px(40.));
                let before = state.max_scroll_top();
                let id = state.add_view_zone(Some(1), 40.0, cx);
                assert_eq!(state.view_zones().len(), 1);
                assert_eq!(
                    state.max_scroll_top(),
                    before + px(40.0),
                    "view zone 应扩展滚动范围"
                );
                assert_eq!(state.view_zones.offset_before_line(3), 40.0);
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 0)), cx);
                state.insert_text("\n", cx);
                assert_eq!(
                    state.view_zones()[0].anchor,
                    Some(ModelPosition::new(2, 0)),
                    "view zone 锚点随换行下移"
                );
                state.remove_view_zone(id, cx);
                assert_eq!(state.view_zones().len(), 0);
                assert_eq!(
                    state.max_scroll_top(),
                    before + state.frame.line_height,
                    "移除后仅剩新增一行的滚动高度"
                );
            });
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
    }

    #[gpui::test]
    fn progress_indicator_lifecycle(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let _window = cx.open_window(size(px(480.), px(320.)), |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                assert!(!state.progress_visible());
                let first = state.show_progress(std::time::Duration::ZERO, cx);
                assert!(state.progress_visible());
                let second = state.show_progress(std::time::Duration::ZERO, cx);
                assert_ne!(first, second);
                state.hide_progress(first, cx);
                assert!(state.progress_visible(), "旧 reporter 不应隐藏最新进度");
                state.hide_progress(second, cx);
                assert!(!state.progress_visible());
            });
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
    }

    #[gpui::test]
    fn selection_anchor_commands(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let _window = cx.open_window(size(px(480.), px(320.)), |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_value(
                    "hello
world",
                    window,
                    cx,
                );
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 2)), cx);
                assert!(state.execute(EditorCommand::SetSelectionAnchor, window, cx));
                state.set_selection_raw(Selection::caret(ModelPosition::new(1, 3)), cx);
                assert!(state.execute(EditorCommand::GoToSelectionAnchor, window, cx));
                assert_eq!(
                    state.primary_selection(),
                    Selection::caret(ModelPosition::new(0, 2))
                );
                state.set_selection_raw(Selection::caret(ModelPosition::new(1, 3)), cx);
                assert!(state.execute(EditorCommand::SelectFromAnchorToCursor, window, cx));
                assert_eq!(
                    state.primary_selection(),
                    Selection {
                        anchor: ModelPosition::new(0, 2),
                        head: ModelPosition::new(1, 3),
                    }
                );
                assert_eq!(state.model.borrow().text.selection_anchor(), None);
                assert!(state.execute(EditorCommand::SetSelectionAnchor, window, cx));
                assert!(state.execute(EditorCommand::CancelSelectionAnchor, window, cx));
                assert_eq!(state.model.borrow().text.selection_anchor(), None);
            });
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
    }

    #[gpui::test]
    fn find_match_multicursor_commands_add_previous_move_and_select_highlights(
        cx: &mut TestAppContext,
    ) {
        cx.update(gpui::init);
        let window = cx.open_window(size(px(420.), px(240.)), |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_value("foo bar foo baz foo\n", window, cx);
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 1)), cx);
                assert!(state.execute(EditorCommand::MoveSelectionToNextFindMatch, window, cx));
                assert_eq!(
                    state.primary_selection(),
                    Selection {
                        anchor: ModelPosition::new(0, 0),
                        head: ModelPosition::new(0, 3),
                    }
                );
                assert!(state.execute(EditorCommand::MoveSelectionToNextFindMatch, window, cx));
                assert_eq!(
                    state.primary_selection(),
                    Selection {
                        anchor: ModelPosition::new(0, 8),
                        head: ModelPosition::new(0, 11),
                    }
                );
                assert!(state.execute(EditorCommand::MoveSelectionToPreviousFindMatch, window, cx));
                assert_eq!(
                    state.primary_selection(),
                    Selection {
                        anchor: ModelPosition::new(0, 0),
                        head: ModelPosition::new(0, 3),
                    }
                );
                assert!(state.execute(EditorCommand::AddSelectionToPreviousFindMatch, window, cx));
                assert_eq!(state.selections.len(), 2);
                assert!(state.selections.contains(&Selection {
                    anchor: ModelPosition::new(0, 16),
                    head: ModelPosition::new(0, 19),
                }));
                assert!(state.execute(EditorCommand::SelectHighlights, window, cx));
                assert_eq!(state.selections.len(), 3);
            });
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let _ = window;
    }

    #[gpui::test]
    fn collapsed_folds_round_trip_through_workspace_state(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let window = cx.open_window(size(px(420.), px(240.)), |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_language_name("rust", cx);
                state.set_value(
                    "fn main() {
    let x = 1;
    let y = 2;
}
",
                    window,
                    cx,
                );
                assert_eq!(state.collapsed_folds().len(), 0);
                let fold = (0, 2);
                state.set_collapsed_folds(&[fold], cx);
                assert_eq!(state.collapsed_folds(), vec![fold]);
                // 未知区间不会误折叠任何既有区间。
                state.set_collapsed_folds(&[(9, 12)], cx);
                assert_eq!(state.collapsed_folds().len(), 0);
            });
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let _ = window;
    }

    #[gpui::test]
    fn markers_convert_from_utf16_and_track_edits(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let window = cx.open_window(size(px(420.), px(240.)), |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_value("let abc = 1;", window, cx);
                let marker = Arc::new(
                    qraft_editor::Marker::new(
                        "owner",
                        "file:///a",
                        &serde_json::json!({
                            "severity": qraft_editor::markers::WARNING,
                            "message": "warn",
                            "startLineNumber": 1,
                            "startColumn": 5,
                            "endLineNumber": 1,
                            "endColumn": 8,
                        }),
                    )
                    .expect("marker"),
                );
                state.set_markers(std::slice::from_ref(&marker), cx);
                assert_eq!(state.marker_decorations().len(), 1);
                assert_eq!(
                    state.marker_decorations()[0].start,
                    ModelPosition::new(0, 4)
                );
                assert_eq!(state.marker_decorations()[0].end, ModelPosition::new(0, 7));

                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 0)), cx);
                state.insert_text("x ", cx);
                assert_eq!(
                    state.marker_decorations()[0].start,
                    ModelPosition::new(0, 6)
                );
                assert_eq!(state.marker_decorations()[0].end, ModelPosition::new(0, 9));
            });
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let _ = window;
    }

    #[gpui::test]
    fn rich_decorations_define_set_and_clear(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let window = cx.open_window(size(px(420.), px(240.)), |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.define_decoration_type(
                    "blame",
                    serde_json::json!({
                        "isWholeLine": true,
                        "backgroundColor": "#11223344",
                        "textDecoration": "none; display: none",
                        "before": { "contentText": "▸ " },
                        "after": { "contentText": " (main)" },
                    }),
                    cx,
                );
                state.set_rich_decorations(
                    "blame",
                    &serde_json::json!([{
                        "range": {
                            "startLineNumber": 1,
                            "startColumn": 1,
                            "endLineNumber": 1,
                            "endColumn": 1
                        },
                        "renderOptions": { "after": { "contentText": " (main)" } }
                    }]),
                    cx,
                );
                assert_eq!(state.rich_decorations.len(), 1);
                assert!(state.rich_decorations[0].is_whole_line);
                assert!(state.rich_decorations[0].hides_text);
                assert_eq!(state.rich_decorations[0].start, ModelPosition::new(0, 0));
                let kind = state.rich_decoration_types.get("blame").expect("kind");
                assert!(kind.style(true).hides_text);
                assert!(kind.style(true).before.is_some());
                state.clear_rich_decorations("blame", cx);
                assert_eq!(state.rich_decorations.len(), 0);
                assert!(!state.rich_decoration_types.contains_key("blame"));
            });
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let _ = window;
    }

    #[gpui::test]
    fn render_caches_reuse_until_version_or_cursor_changes(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let window = cx.open_window(size(px(420.), px(240.)), |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_language_name("rust", cx);
                state.set_value(
                    "// #region Demo\nfn main() {\n    let x = (1 + 2);\n}\n// #endregion\n",
                    window,
                    cx,
                );
                state.set_selection_raw(Selection::caret(ModelPosition::new(2, 12)), cx);
                let (levels, size) = state.indent_levels();
                let (cached, cached_size) = state.indent_levels();
                assert!(Rc::ptr_eq(&levels, &cached));
                assert_eq!(size, cached_size);
                let headers = state.section_headers();
                let cached_headers = state.section_headers();
                assert!(Rc::ptr_eq(&headers, &cached_headers));
                let pair = state.bracket_match().expect("matching bracket");
                assert_eq!(pair.open.line, 2);
                state.set_selection_raw(Selection::caret(ModelPosition::new(2, 14)), cx);
                assert_eq!(state.bracket_match(), None);
                state.insert_text("a", cx);
                let (after_edit, _) = state.indent_levels();
                assert!(!Rc::ptr_eq(&levels, &after_edit));
                let headers_after_edit = state.section_headers();
                assert!(!Rc::ptr_eq(&headers, &headers_after_edit));
            });
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let _ = window;
    }

    #[gpui::test]
    fn folding_commands_cover_markers_comments_levels_and_selection(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let window = cx.open_window(size(px(480.), px(320.)), |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_language_name("rust", cx);
                state.set_value(
                    "fn main() {\n    let x = 1;\n    let y = 2;\n}\n/* block\n * comment\n */\n// #region Demo\nfn demo() {\n    let z = 3;\n}\n// #endregion\n",
                    window,
                    cx,
                );
                state.set_selection_raw(Selection::caret(ModelPosition::new(1, 4)), cx);
                assert!(state.execute(EditorCommand::FoldAllExcept, window, cx));
                let region = state
                    .folding
                    .regions
                    .ranges()
                    .iter()
                    .position(|range| range.kind.as_deref() == Some("region"))
                    .expect("region range");
                assert!(state.folding.is_collapsed(region));
                assert!(
                    state
                        .folding
                        .regions
                        .ranges()
                        .iter()
                        .filter(|range| range.start <= 1 && 1 <= range.end)
                        .all(|range| !range.collapsed)
                );

                assert!(state.execute(EditorCommand::UnfoldAllMarkerRegions, window, cx));
                assert!(state.execute(EditorCommand::FoldAllMarkerRegions, window, cx));
                assert!(state.folding.is_collapsed(region));
                assert!(state.execute(EditorCommand::UnfoldAllMarkerRegions, window, cx));

                assert!(state.execute(EditorCommand::FoldAllBlockComments, window, cx));
                let comment = state
                    .folding
                    .regions
                    .ranges()
                    .iter()
                    .position(|range| range.kind.as_deref() == Some("comment"))
                    .expect("comment range");
                assert!(state.folding.is_collapsed(comment));

                assert!(state.execute(EditorCommand::UnfoldAll, window, cx));
                assert!(state.execute(EditorCommand::FoldLevel(1), window, cx));
                assert!(state.folding.regions.ranges().iter().any(|range| range.collapsed));
                assert!(!state.execute(EditorCommand::FoldLevel(0), window, cx));

                assert!(state.execute(EditorCommand::UnfoldAll, window, cx));
                state.set_selection_raw(
                    Selection {
                        anchor: ModelPosition::new(9, 0),
                        head: ModelPosition::new(10, 1),
                    },
                    cx,
                );
                assert!(state.execute(
                    EditorCommand::CreateFoldingRangeFromSelection,
                    window,
                    cx
                ));
                {
                    let manual = state
                        .folding
                        .regions
                        .ranges()
                        .iter()
                        .find(|range| range.start == 9 && range.end == 10)
                        .expect("manual range");
                    assert_eq!(manual.source, qraft_editor::FoldSource::UserDefined);
                    assert!(manual.collapsed);
                }
                assert_eq!(
                    state.primary_selection(),
                    Selection::caret(ModelPosition::new(9, 0))
                );
                assert!(state.execute(EditorCommand::RemoveManualFoldingRanges, window, cx));
                assert!(
                    state
                        .folding
                        .regions
                        .ranges()
                        .iter()
                        .all(|range| range.source != qraft_editor::FoldSource::UserDefined)
                );
            });
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let _ = window;
    }

    #[gpui::test]
    fn inline_before_decoration_pushes_text_and_hit_test(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(420.), px(240.)), move |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_value("abcdef", window, cx);
                state.set_smooth_scrolling(false, cx);
                state.define_decoration_type(
                    "inline-tag",
                    serde_json::json!({
                        "before": { "contentText": "[tag] " },
                    }),
                    cx,
                );
                state.set_rich_decorations(
                    "inline-tag",
                    &serde_json::json!([{
                        "range": {
                            "startLineNumber": 1,
                            "startColumn": 3,
                            "endLineNumber": 1,
                            "endColumn": 4
                        }
                    }]),
                    cx,
                );
            });
            *slot.borrow_mut() = Some(state.clone());
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            let read = state.read(cx);
            let layout = read.row_shift_layout(0, true);
            assert_eq!(layout.atoms.len(), 1);
            assert_eq!(layout.atoms[0].0, 2);
            let atom_width = layout.atoms[0].1;
            assert!(atom_width > 0.0);
            let frame = read.frame;
            let y = frame.text_origin.y + frame.line_height * 0.5;
            let inside_atom = gpui::Point::new(
                frame.text_origin.x + frame.char_width * 2.0 + px(atom_width * 0.5),
                y,
            );
            assert_eq!(
                input::position_for_point(read, inside_atom),
                ModelPosition::new(0, 2)
            );
            let on_char_c = gpui::Point::new(
                frame.text_origin.x
                    + frame.char_width * 2.0
                    + px(atom_width)
                    + frame.char_width * 0.5,
                y,
            );
            assert_eq!(
                input::position_for_point(read, on_char_c),
                ModelPosition::new(0, 2)
            );
            let on_char_d = gpui::Point::new(
                frame.text_origin.x
                    + frame.char_width * 2.0
                    + px(atom_width)
                    + frame.char_width * 1.5,
                y,
            );
            assert_eq!(
                input::position_for_point(read, on_char_d),
                ModelPosition::new(0, 3)
            );
        });
    }

    #[gpui::test]
    fn links_open_on_modifier_click_and_invalidate_cache(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(420.), px(240.)), move |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_value("see https://example.com now", window, cx);
            });
            *slot.borrow_mut() = Some(state.clone());
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");
        let opened = Rc::new(RefCell::new(None));
        let opened_in = opened.clone();
        cx.update(|cx| {
            state.update(cx, |state, _| {
                state.set_link_opener(move |url| {
                    *opened_in.borrow_mut() = Some(url.to_string());
                });
                assert_eq!(state.links_for_line(0).len(), 1);
                assert!(state.link_at(0, 5).is_some());
                assert!(input::open_link_at(
                    state,
                    ModelPosition::new(0, 5),
                    true,
                    false,
                    1
                ));
                assert!(!input::open_link_at(
                    state,
                    ModelPosition::new(0, 5),
                    false,
                    false,
                    1
                ));
            });
        });
        assert_eq!(opened.borrow().as_deref(), Some("https://example.com"));
        let _ = cx.update_window(any, |_, window, cx| {
            state.update(cx, |state, cx| {
                state.set_value("mail ada@example.com", window, cx);
                assert_eq!(state.links_for_line(0).len(), 1);
                assert!(input::open_link_at(
                    state,
                    ModelPosition::new(0, 8),
                    true,
                    false,
                    1
                ));
            });
        });
        assert_eq!(opened.borrow().as_deref(), Some("mailto:ada@example.com"));
        let _ = cx.update_window(any, |_, window, cx| {
            state.update(cx, |state, cx| {
                state.set_value("no link", window, cx);
                assert!(state.links_for_line(0).is_empty());
            });
        });
    }

    #[gpui::test]
    fn background_tokenize_completion_does_not_reenter_current_view(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let source = (0..700)
            .map(|index| format!("fn value_{index}() -> usize {{ {index} }}"))
            .collect::<Vec<_>>()
            .join("\n");
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(420.), px(240.)), move |window, cx| {
            let state = cx.new(|cx| {
                let mut state = CodeEditorState::new(window, cx).line_number(true);
                state.set_language_name("rust", cx);
                state.set_value(source, window, cx);
                state
            });
            *slot.borrow_mut() = Some(state.clone());
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");
        for _ in 0..8 {
            cx.run_until_parked();
        }
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            {
                let state = state.read(cx);
                assert!(state.tokenize_inflight.is_none(), "后台预分词应已完成");
                assert!(
                    !state.model.line_tokens_shared(0).tokens.is_empty(),
                    "预分词结果应写入共享模型"
                );
            }
            state.update(cx, |state, cx| {
                state.set_selection_raw(Selection::caret(ModelPosition::new(10, 0)), cx);
                state.insert_text("x", cx);
                assert!(
                    state.tokenize_inflight.is_none(),
                    "普通编辑不应重新调度全文后台分词"
                );
                assert!(!state.model.needs_background_tokenize());
                let _ = state.model.line_tokens_shared(11);
                let cached = state.model.borrow().tokens.cached_lines();
                assert!(
                    cached >= 690,
                    "编辑行之前的前缀与收敛后的旧后缀都应保留，实际缓存 {cached} 行"
                );
            });
        });
    }

    struct DelayedCompletionProvider {
        items: Vec<CompletionItem>,
        delay_ms: u64,
    }

    impl gpui::component::input::CompletionProvider for DelayedCompletionProvider {
        fn completions(
            &self,
            _text: &Rope,
            _offset: usize,
            _trigger: CompletionContext,
            _window: &mut Window,
            cx: &mut App,
        ) -> Task<anyhow::Result<CompletionResponse>> {
            let executor = cx.background_executor().clone();
            let timer_executor = executor.clone();
            let items = self.items.clone();
            let delay = std::time::Duration::from_millis(self.delay_ms);
            executor.spawn(async move {
                timer_executor.timer(delay).await;
                Ok(CompletionResponse::Array(items))
            })
        }

        fn is_completion_trigger(&self, _offset: usize, _new_text: &str, _cx: &mut App) -> bool {
            true
        }
    }

    fn completion_item(label: &str) -> CompletionItem {
        CompletionItem {
            label: label.to_string(),
            insert_text: Some("tion".to_string()),
            kind: Some(lsp_types::CompletionItemKind::FUNCTION),
            ..CompletionItem::default()
        }
    }

    #[gpui::test]
    fn completion_popup_shows_loading_items_and_empty_state(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(420.), px(240.)), move |window, cx| {
            let state = cx.new(|cx| {
                let mut state = CodeEditorState::new(window, cx);
                state.set_value("fn ", window, cx);
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 3)), cx);
                state.lsp_mut().completion_provider = Some(Rc::new(DelayedCompletionProvider {
                    items: vec![completion_item("function")],
                    delay_ms: 50,
                }));
                state
            });
            *slot.borrow_mut() = Some(state.clone());
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");

        let _ = cx.update_window(any, |_, window, cx| {
            state.update(cx, |state, cx| state.request_completion("n", window, cx));
            assert!(
                state
                    .read(cx)
                    .completion
                    .as_ref()
                    .is_some_and(|p| p.loading)
            );
            window.draw(cx).clear(cx);
            let loading_bounds = window
                .try_find("editor-completion-popup")
                .expect("popup")
                .bounds();
            assert!(window.try_find("editor-completion-loading").is_some());
            assert!(loading_bounds.origin.x >= px(4.));
            assert!(loading_bounds.origin.x + loading_bounds.size.width <= px(420.));
            assert!(loading_bounds.origin.y + loading_bounds.size.height <= px(240.));
            state.update(cx, |state, cx| {
                assert!(!state.completion_move(1, cx), "加载中不应移动选中项");
            });
        });

        cx.executor()
            .advance_clock(std::time::Duration::from_millis(60));
        cx.run_until_parked();
        let _ = cx.update_window(any, |_, window, cx| {
            let popup = state.read(cx).completion.as_ref().expect("popup").loading;
            assert!(!popup, "到点后加载态应结束");
            window.draw(cx).clear(cx);
            assert!(window.try_find("editor-completion-loading").is_none());
            assert!(window.try_find("editor-completion-popup").is_some());
        });

        // 空结果保留空态提示，而不是静默消失。
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            state.update(cx, |state, cx| {
                state.lsp_mut().completion_provider = Some(Rc::new(DelayedCompletionProvider {
                    items: Vec::new(),
                    delay_ms: 30,
                }));
                state.request_completion("u", window, cx);
            });
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(40));
        cx.run_until_parked();
        let _ = cx.update_window(any, |_, window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("editor-completion-empty").is_some());
        });

        // 关闭后过期的异步响应不得重新弹出。
        let _ = cx.update_window(any, |_, window, cx| {
            state.update(cx, |state, cx| {
                state.lsp_mut().completion_provider = Some(Rc::new(DelayedCompletionProvider {
                    items: vec![completion_item("stale")],
                    delay_ms: 50,
                }));
                state.request_completion("s", window, cx);
                state.close_completion(cx);
            });
        });
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(60));
        cx.run_until_parked();
        cx.update(|cx| {
            assert!(
                state.read(cx).completion.is_none(),
                "关闭后过期响应应被丢弃"
            );
        });
    }

    #[gpui::test]
    fn hover_popup_clamps_to_viewport_and_exposes_stable_id(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(420.), px(240.)), move |window, cx| {
            let state = cx.new(|cx| {
                let mut state = CodeEditorState::new(window, cx);
                state.set_value("line\n".repeat(80), window, cx);
                state.hover = Some(HoverPopup {
                    text: "documentation\n".repeat(20),
                    line: 60,
                    column: 0,
                });
                state
            });
            *slot.borrow_mut() = Some(state.clone());
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");
        let _ = cx.update_window(any, |_, window, cx| {
            state.update(cx, |_, cx| cx.notify());
            window.draw(cx).clear(cx);
            let bounds = window
                .try_find("editor-hover-popup")
                .expect("hover popup")
                .bounds();
            assert!(bounds.origin.x >= px(4.));
            assert!(bounds.origin.y >= px(4.));
            assert!(bounds.origin.x + bounds.size.width <= px(420.));
            assert!(bounds.origin.y + bounds.size.height <= px(240.));
        });
    }

    #[gpui::test]
    fn signature_help_popup_renders_clamps_and_clears(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(420.), px(240.)), move |window, cx| {
            let state = cx.new(|cx| {
                let mut state = CodeEditorState::new(window, cx);
                state.set_value("line\n".repeat(80), window, cx);
                state
            });
            *slot.borrow_mut() = Some(state.clone());
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");
        let _ = cx.update_window(any, |_, window, cx| {
            state.update(cx, |state, cx| {
                state.set_selected_range(0..0, cx);
                state.set_signature_help(
                    "fn greet",
                    vec!["name: &str".to_string(), "times: usize".to_string()],
                    1,
                    cx,
                );
            });
            window.draw(cx).clear(cx);
            assert_eq!(
                state.read(cx).signature_help_snapshot(),
                Some((
                    "fn greet".to_string(),
                    vec!["name: &str".to_string(), "times: usize".to_string()],
                    1
                ))
            );
            let bounds = window
                .try_find("editor-signature-help")
                .expect("signature help popup")
                .bounds();
            assert!(bounds.origin.x >= px(4.));
            assert!(bounds.origin.y >= px(4.));
            assert!(bounds.origin.x + bounds.size.width <= px(420.));
            assert!(bounds.origin.y + bounds.size.height <= px(240.));
            state.update(cx, |state, cx| state.clear_signature_help(cx));
            window.draw(cx).clear(cx);
            assert!(state.read(cx).signature_help_snapshot().is_none());
            assert!(window.try_find("editor-signature-help").is_none());
        });
    }

    #[gpui::test]
    fn replace_byte_ranges_applies_rename_as_single_undo_step(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(420.), px(240.)), move |window, cx| {
            let state = cx.new(|cx| {
                let mut state = CodeEditorState::new(window, cx);
                state.set_value(
                    "fn total() {}\nfn main() { total(); total(); }\n",
                    window,
                    cx,
                );
                state
            });
            *slot.borrow_mut() = Some(state.clone());
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");
        let _ = cx.update_window(any, |_, window, cx| {
            let text = state.read(cx).value().to_string();
            let ranges: Vec<Range<usize>> =
                text.match_indices("total").map(|(i, _)| i..i + 5).collect();
            assert_eq!(ranges.len(), 3);
            let changed = state.update(cx, |state, cx| {
                state.replace_byte_ranges(&ranges, "sum", cx)
            });
            assert!(changed);
            assert_eq!(
                state.read(cx).value().as_ref(),
                "fn sum() {}\nfn main() { sum(); sum(); }\n"
            );
            state.update(cx, |state, cx| state.undo(cx));
            assert_eq!(
                state.read(cx).value().as_ref(),
                "fn total() {}\nfn main() { total(); total(); }\n",
                "一次撤销应恢复全部替换"
            );
            let invalid_ranges: Vec<Range<usize>> = std::iter::once(0..9999).collect();
            let invalid = state.update(cx, |state, cx| {
                state.replace_byte_ranges(&invalid_ranges, "x", cx)
            });
            assert!(!invalid, "越界区间不应修改文档");
            let _ = window;
        });
    }

    #[gpui::test]
    fn ime_composition_session_coalesces_into_one_undo_step(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let stack = SharedEditStack::default();
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let stack_in = stack.clone();
        let handle = cx.open_window(size(px(420.), px(240.)), move |window, cx| {
            let state =
                cx.new(|cx| CodeEditorState::new(window, cx).shared_edit_stack(stack_in.clone()));
            stack_in.push_with_session(
                state.downgrade(),
                String::new(),
                "你".to_string(),
                None,
                None,
                Some(7),
            );
            stack_in.push_with_session(
                state.downgrade(),
                "你".to_string(),
                "你好".to_string(),
                None,
                None,
                Some(7),
            );
            stack_in.push_with_session(
                state.downgrade(),
                "你好".to_string(),
                "你好！".to_string(),
                None,
                None,
                Some(7),
            );
            stack_in.push_with_session(
                state.downgrade(),
                "你好！".to_string(),
                "你好！a".to_string(),
                None,
                None,
                Some(8),
            );
            *slot.borrow_mut() = Some(state.clone());
            gpui::base::Root::new(cx.new(|_| EditorHost { state }), window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");
        let _ = cx.update_window(any, |_, window, cx| {
            state.update(cx, |state, cx| {
                state.set_value("你好！a", window, cx);
                assert!(stack.undo(state, cx));
                assert_eq!(state.value().as_ref(), "你好！");
                assert!(stack.undo(state, cx));
                assert_eq!(state.value().as_ref(), "");
                assert!(stack.redo(state, cx));
                assert_eq!(state.value().as_ref(), "你好！");
            });
        });
    }

    #[gpui::test]
    fn overview_decorations_cache_buckets_and_invalidates(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let _window = cx.open_window(size(px(480.), px(320.)), |window, cx| {
            let state = cx.new(|cx| {
                let mut state = CodeEditorState::new(window, cx);
                state.set_value(
                    "line0\nline1\nline2\nline3\nline4\nline5\nline6\nline7",
                    window,
                    cx,
                );
                state
            });
            state.update(cx, |state, cx| {
                state.create_range_decorations_collection(
                    vec![
                        RangeDecoration::new(0..4).with_color(gpui::red()),
                        RangeDecoration::new(42..46).with_color(gpui::blue()),
                    ],
                    cx,
                );
            });
            let first = state.read(cx).overview_decorations(8);
            let second = state.read(cx).overview_decorations(8);
            assert!(Rc::ptr_eq(&first, &second));
            assert_eq!(first.len(), 2);
            assert_eq!(first[0].0, 0);
            assert_eq!(first[1].0, 7);

            state.update(cx, |state, cx| {
                state.create_range_decorations_collection(
                    vec![RangeDecoration::new(18..22).with_color(gpui::green())],
                    cx,
                );
            });
            let updated = state.read(cx).overview_decorations(8);
            assert!(!Rc::ptr_eq(&first, &updated));
            assert_eq!(
                updated
                    .iter()
                    .map(|(bucket, _)| *bucket)
                    .collect::<Vec<_>>(),
                vec![0, 3, 7]
            );
            let view = cx.new(|_| EditorHost {
                state: state.clone(),
            });
            gpui::base::Root::new(view, window, cx)
        });
    }

    #[gpui::test]
    fn editor_context_menu_select_all_and_word_wrap(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let state_slot = Rc::new(RefCell::new(None));
        let slot = state_slot.clone();
        let handle = cx.open_window(size(px(480.), px(640.)), move |window, cx| {
            let state = cx.new(|cx| {
                let mut state = CodeEditorState::new(window, cx);
                state.set_value("alpha beta", window, cx);
                state
            });
            *slot.borrow_mut() = Some(state.clone());
            let view = cx.new(|_| EditorHost { state });
            gpui::base::Root::new(view, window, cx)
        });
        let any: AnyWindowHandle = handle.into();
        let state = state_slot.borrow().clone().expect("state");
        let mut visual = gpui::VisualTestContext::from_window(any, cx);
        let click_point = gpui::point(px(200.), px(40.));
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
        });

        let open_menu = |visual: &mut gpui::VisualTestContext| {
            visual.simulate_mouse_down(
                click_point,
                gpui::MouseButton::Right,
                gpui::Modifiers::default(),
            );
            visual.simulate_mouse_up(
                click_point,
                gpui::MouseButton::Right,
                gpui::Modifiers::default(),
            );
            visual.run_until_parked();
        };

        open_menu(&mut visual);
        let select_all = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(window.try_find("editor-menu-undo").is_some());
            assert!(window.try_find("editor-menu-copy").is_some());
            assert!(window.try_find("editor-menu-find").is_some());
            assert!(window.try_find("editor-menu-word-wrap").is_some());
            window
                .try_find("editor-menu-select-all")
                .expect("select all item")
                .bounds()
                .center()
        });
        visual.simulate_click(select_all, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert_eq!(state.read(cx).selected_text().as_ref(), "alpha beta");
        });

        open_menu(&mut visual);
        let word_wrap = visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            window
                .try_find("editor-menu-word-wrap")
                .expect("word wrap item")
                .bounds()
                .center()
        });
        visual.simulate_click(word_wrap, gpui::Modifiers::default());
        visual.run_until_parked();
        visual.update(|window, cx| {
            window.draw(cx).clear(cx);
            assert!(
                state.read(cx).soft_wrap,
                "toggle word wrap should enable soft wrap"
            );
        });
    }

    #[gpui::test]
    fn model_value_reuses_cache_until_text_changes(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let _window = cx.open_window(size(px(480.), px(320.)), |window, cx| {
            let model =
                EditorModel::new("hello world this is a long document text for cache", "text");
            let state = cx.new(|cx| CodeEditorState::from_model(model.clone(), window, cx));
            let first = model.value();
            let second = model.value();
            assert_eq!(first.as_ptr(), second.as_ptr());
            assert_eq!(
                first.as_ref(),
                "hello world this is a long document text for cache"
            );
            state.update(cx, |state, cx| {
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 1)), cx);
                state.insert_text("X", cx);
            });
            let edited = model.value();
            assert_eq!(
                edited.as_ref(),
                "hXello world this is a long document text for cache"
            );
            assert_ne!(first.as_ptr(), edited.as_ptr());
            assert_eq!(edited.as_ptr(), model.value().as_ptr());
            let view = cx.new(|_| EditorHost {
                state: state.clone(),
            });
            gpui::base::Root::new(view, window, cx)
        });
    }

    #[test]
    #[ignore = "perf probe: 手动运行记录前后耗时"]
    fn model_value_cache_probe() {
        let source = "fn main() { println!(\"hello\"); }\n".repeat(60_000);
        let model = EditorModel::new(&source, "rust");
        let calls = 100;
        let start = std::time::Instant::now();
        for _ in 0..calls {
            std::hint::black_box(model.value());
        }
        let cached = start.elapsed();
        let start = std::time::Instant::now();
        for _ in 0..calls {
            std::hint::black_box(model.text());
        }
        let copied = start.elapsed();
        eprintln!("model_value_cache_probe: {calls} calls cached={cached:?} copy={copied:?}");
        assert!(cached <= copied);
    }

    #[gpui::test]
    fn document_metrics_cache_tracks_edits(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let _window = cx.open_window(size(px(480.), px(320.)), |window, cx| {
            let state = cx.new(|cx| CodeEditorState::new(window, cx));
            state.update(cx, |state, cx| {
                state.set_value("a\r\n你好\r\n", window, cx);
                assert_eq!(state.document_char_count(), 7);
                assert_eq!(state.document_byte_len(), "a\r\n你好\r\n".len());
                assert_eq!(state.document_eol(), qraft_editor::Eol::Crlf);
                let version = state.version();
                assert_eq!(state.document_char_count(), 7);
                assert_eq!(state.version(), version);
                state.set_value("plain\n", window, cx);
                assert_eq!(state.document_char_count(), 6);
                assert_eq!(state.document_eol(), qraft_editor::Eol::Lf);
                assert_eq!(state.document_byte_len(), "plain\n".len());
            });
            gpui::base::Root::new(
                cx.new(|_| EditorHost {
                    state: state.clone(),
                }),
                window,
                cx,
            )
        });
    }

    #[test]
    #[ignore = "perf probe: 手动运行记录前后耗时"]
    fn document_metrics_probe() {
        let source = "fn main() { println!(\"hello\"); }\n".repeat(60_000);
        let model = EditorModel::new(&source, "rust");
        let calls = 100;
        let old_start = std::time::Instant::now();
        for _ in 0..calls {
            let document = model.borrow();
            let document = document.text.document();
            let value = model.value().to_string();
            std::hint::black_box((
                value.chars().count(),
                value.contains("\r\n"),
                value.len(),
                document.line_count(),
            ));
        }
        let old = old_start.elapsed();
        let new_start = std::time::Instant::now();
        for _ in 0..calls {
            let document = model.borrow();
            let document = document.text.document();
            std::hint::black_box((
                document.char_len(),
                document.eol,
                document.cached_byte_len(),
                document.line_count(),
            ));
        }
        let new = new_start.elapsed();
        eprintln!("document_metrics_probe: {calls} calls old={old:?} indexed={new:?}");
    }
}
