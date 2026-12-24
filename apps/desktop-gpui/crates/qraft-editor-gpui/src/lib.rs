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
mod find;
mod find_view;
mod input;
pub mod model;
mod overlays;
mod render;
mod syntax;
mod tabs;
mod types;

use std::cell::{Ref, RefCell};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, HashSet};
use std::hash::{Hash as _, Hasher as _};
use std::ops::Range;
use std::rc::Rc;

use gpui::component::input::{FoldRange, Lsp, Rope, TabSize};
use gpui::{
    App, AppContext as _, Bounds, Context, Entity, EventEmitter, FocusHandle, Hsla, IntoElement,
    Pixels, Point, RenderOnce, Size, StyleRefinement, Styled, Task, Window, px, size,
};
use lsp_types::{CompletionContext, CompletionItem, CompletionResponse, CompletionTriggerKind};
use qraft_editor::{
    FoldRange as ModelFoldRange, FoldingModel, InjectedText, InjectedTextSet,
    Position as ModelPosition, Selection, SnippetSession, TextModel, column_selections,
    expand_snippet,
};

pub use command::{EditorCommand, command_for_keystroke};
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

/// 补全弹层状态。
pub(crate) struct CompletionPopup {
    pub(crate) items: Vec<CompletionItem>,
    pub(crate) selected: usize,
}

/// 折行后的一行视图：模型行 + 该段覆盖的字符列范围。
#[derive(Clone, Debug)]
pub(crate) struct WrapRow {
    pub(crate) model_line: usize,
    pub(crate) start_col: usize,
    pub(crate) end_col: usize,
    pub(crate) first: bool,
}

#[derive(Default)]
struct WrapCache {
    key: (u32, usize, usize, bool, u64),
    rows: Vec<WrapRow>,
    /// 折行计算只依赖的行宽/缩进/开关；变化时清空逐行缓存。
    metrics: (usize, usize, bool),
    /// 每个模型行的折行结果缓存（行文本 + 段范围），未变行不重算。
    lines: Vec<(String, Vec<Range<usize>>)>,
}

/// 选区相同文本的其余命中高亮缓存（键：版本 + 主选区起止位置）。
#[derive(Default)]
pub(crate) struct SelectionHighlightCache {
    key: Option<(u32, usize, usize, usize, usize)>,
    ranges: Rc<Vec<Range<usize>>>,
}

/// 编辑器视图选项集合；对应 Monaco 的 `IEditorOptions` 常用子集。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorOptions {
    pub line_numbers: bool,
    pub soft_wrap: bool,
    pub indent_guides: bool,
    pub minimap: bool,
    pub sticky_scroll: bool,
    pub scrollbars: bool,
    pub render_whitespace: bool,
    pub selection_highlight: bool,
    pub single_line: bool,
    pub read_only: bool,
}

impl Default for EditorOptions {
    fn default() -> Self {
        Self {
            line_numbers: true,
            soft_wrap: false,
            indent_guides: true,
            minimap: false,
            sticky_scroll: false,
            scrollbars: true,
            render_whitespace: false,
            selection_highlight: true,
            single_line: false,
            read_only: false,
        }
    }
}

/// 可复用编辑器状态。
pub struct CodeEditorState {
    /// 共享文档模型。
    pub(crate) model: EditorModel,
    /// 每个视图自己的选区；索引 0 为主光标。
    pub(crate) selections: Vec<Selection>,
    pub(crate) focus_handle: FocusHandle,
    pub(crate) placeholder: gpui::SharedString,
    pub(crate) line_numbers: bool,
    pub(crate) soft_wrap: bool,
    pub(crate) indent_guides: bool,
    pub(crate) read_only: bool,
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
    /// 鼠标拖拽选区时的锚点（主光标）。
    pub(crate) drag_anchor: Option<ModelPosition>,
    /// Alt 列选择拖拽锚点。
    pub(crate) column_anchor: Option<ModelPosition>,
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
    /// 是否自动高亮与当前选区相同的其余文本（Monaco `selectionHighlight`）。
    pub(crate) selection_highlight: bool,
    selection_highlights: RefCell<SelectionHighlightCache>,
    /// 正在后台分词的（版本、语言、缩进），避免重复调度。
    tokenize_inflight: Option<(u32, String, usize)>,
    /// 已同步到本视图的模型折叠代次。
    folding_generation: u64,
    wrap_cache: RefCell<WrapCache>,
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
    pub fn from_model(model: EditorModel, _window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut folding = FoldingModel::default();
        let folding_generation;
        {
            let inner = model.borrow();
            folding.update(
                inner.text.folding().regions.ranges().to_vec(),
                inner.text.document().line_count(),
            );
            folding_generation = inner.text.folding_generation();
        }
        model.register_view(cx.weak_entity());
        Self {
            model,
            selections: vec![Selection::caret(ModelPosition::default())],
            focus_handle: cx.focus_handle(),
            placeholder: gpui::SharedString::default(),
            line_numbers: true,
            soft_wrap: false,
            indent_guides: true,
            read_only: false,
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
            drag_anchor: None,
            column_anchor: None,
            snippet_session: None,
            injected_by_line: BTreeMap::new(),
            measured: false,
            single_line: false,
            completion: None,
            find: find::FindState::default(),
            smart_select: None,
            show_minimap: false,
            sticky_scroll: false,
            show_scrollbars: true,
            render_whitespace: false,
            selection_highlight: true,
            selection_highlights: RefCell::new(SelectionHighlightCache::default()),
            tokenize_inflight: None,
            folding_generation,
            wrap_cache: RefCell::new(WrapCache::default()),
        }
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
            indent_guides: self.indent_guides,
            minimap: self.show_minimap,
            sticky_scroll: self.sticky_scroll,
            scrollbars: self.show_scrollbars,
            render_whitespace: self.render_whitespace,
            selection_highlight: self.selection_highlight,
            single_line: self.single_line,
            read_only: self.read_only,
        }
    }

    /// 一次性应用视图选项。
    pub fn set_options(&mut self, options: EditorOptions, cx: &mut Context<Self>) {
        self.line_numbers = options.line_numbers;
        self.soft_wrap = options.soft_wrap;
        self.indent_guides = options.indent_guides;
        self.show_minimap = options.minimap;
        self.sticky_scroll = options.sticky_scroll;
        self.show_scrollbars = options.scrollbars;
        self.render_whitespace = options.render_whitespace;
        self.selection_highlight = options.selection_highlight;
        self.single_line = options.single_line;
        self.read_only = options.read_only;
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
        drop(inner);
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

    /// 用给定文本替换当前选区（可撤销）。
    pub fn replace(
        &mut self,
        text: impl Into<gpui::SharedString>,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.read_only || self.disabled {
            return;
        }
        let text = text.into();
        self.edit_text(cx, |model| model.insert(text.as_ref()));
    }

    /// 在当前选区插入文本（可撤销）。
    pub fn insert_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if self.read_only || self.disabled {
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
        if self.read_only || self.disabled {
            return;
        }
        self.edit_text(cx, TextModel::backspace);
    }

    pub fn delete_forward(&mut self, cx: &mut Context<Self>) {
        if self.read_only || self.disabled {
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
        if self.read_only || self.disabled {
            return;
        }
        let (before, changed) = {
            let mut inner = self.model.borrow_mut();
            inner.text.set_selections(self.selections.clone());
            let changed = inner.text.undo();
            (inner.text.selections().to_vec(), changed)
        };
        if changed {
            self.selections = before;
            self.after_model_changed(cx, true);
        }
    }

    pub fn redo(&mut self, cx: &mut Context<Self>) {
        if self.read_only || self.disabled {
            return;
        }
        let (after, changed) = {
            let mut inner = self.model.borrow_mut();
            inner.text.set_selections(self.selections.clone());
            let changed = inner.text.redo();
            (inner.text.selections().to_vec(), changed)
        };
        if changed {
            self.selections = after;
            self.after_model_changed(cx, true);
        }
    }

    fn edit_text(&mut self, cx: &mut Context<Self>, edit: impl FnOnce(&mut TextModel)) {
        let selections = {
            let mut inner = self.model.borrow_mut();
            inner.text.set_selections(self.selections.clone());
            edit(&mut inner.text);
            inner.text.selections().to_vec()
        };
        self.selections = selections;
        self.after_model_changed(cx, true);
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
            inner.text.set_selections(self.selections.clone());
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
        let text = document.text_lf();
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
                        let _ = view.update(cx, |_view_state, cx| cx.notify());
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn after_model_changed(&mut self, cx: &mut Context<Self>, emit_change: bool) {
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
                state.clamp_selections();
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
        self.maybe_schedule_tokenize(cx);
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
                state.clamp_selections();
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
        cx.notify();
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
        let total = self.frame.line_height * rows;
        (total - self.frame.viewport.height).max(px(0.))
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
        let key = (version, tab_size, width_cols, self.soft_wrap, fold_sig);
        {
            let mut cache = self.wrap_cache.borrow_mut();
            if cache.key != key {
                let inner = self.model.borrow();
                let document = inner.text.document();
                let metrics = (tab_size, width_cols, self.soft_wrap);
                if cache.metrics != metrics {
                    cache.metrics = metrics;
                    cache.lines.clear();
                }
                cache
                    .lines
                    .resize_with(document.line_count(), || (String::new(), Vec::new()));
                let mut rows = Vec::new();
                if self.soft_wrap {
                    for view_line in 0..self.folding.view_line_count() {
                        let model_line = self.folding.model_line(view_line);
                        let text = document.line(model_line);
                        let segments = {
                            let entry = &mut cache.lines[model_line];
                            if entry.0 != text || entry.1.is_empty() {
                                entry.0.clear();
                                entry.0.push_str(text);
                                entry.1 = qraft_editor::wrap_line(text, width_cols, tab_size);
                            }
                            entry.1.clone()
                        };
                        for (index, range) in segments.into_iter().enumerate() {
                            rows.push(WrapRow {
                                model_line,
                                start_col: range.start,
                                end_col: range.end,
                                first: index == 0,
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
                        });
                    }
                }
                cache.rows = rows;
                cache.key = key;
            }
        }
        Ref::map(self.wrap_cache.borrow(), |cache| &cache.rows)
    }

    /// 模型位置对应的视图行下标。
    pub(crate) fn view_row_of(&self, position: ModelPosition) -> usize {
        let rows = self.wrap_rows(self.width_cols());
        let mut fallback = rows.len().saturating_sub(1);
        for (index, row) in rows.iter().enumerate() {
            if row.model_line != position.line {
                continue;
            }
            if row.start_col <= position.column && position.column < row.end_col {
                return index;
            }
            fallback = index;
        }
        fallback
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

    pub(crate) fn scroll_to_line(&mut self, line: usize) {
        let top = self.frame.line_height * line as f32;
        let height = self.frame.viewport.height;
        if top < self.scroll_top {
            self.scroll_top = top;
        } else if top + self.frame.line_height > self.scroll_top + height {
            self.scroll_top = top + self.frame.line_height - height;
        }
        self.clamp_scroll();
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

    #[must_use]
    pub fn fold_candidates(&self) -> Vec<FoldRange> {
        self.folding
            .regions
            .ranges()
            .iter()
            .map(|range| FoldRange::new(range.start, range.end))
            .collect()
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
    }

    pub(crate) fn remove_range_decorations(&mut self, id: usize) {
        self.range_decorations.remove(&id);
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
        let inner = self.model.borrow();
        let selections = column_selections(inner.text.document(), anchor, to, inner.tab_size);
        drop(inner);
        if !selections.is_empty() {
            self.selections = selections;
        }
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
        if self.read_only || self.disabled || self.single_line {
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
        let task: Task<anyhow::Result<CompletionResponse>> =
            provider.completions(&rope, offset, context, window, cx);
        let weak = cx.weak_entity();
        cx.spawn(async move |_, async_cx| {
            let result = task.await;
            let _ = weak.update(async_cx, |state, cx| {
                let Ok(response) = result else { return };
                let items = match response {
                    CompletionResponse::Array(items) => items,
                    CompletionResponse::List(list) => list.items,
                };
                if items.is_empty() {
                    state.completion = None;
                } else {
                    state.completion = Some(CompletionPopup { items, selected: 0 });
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn completion_move(&mut self, delta: isize, cx: &mut Context<Self>) -> bool {
        let Some(popup) = self.completion.as_mut() else {
            return false;
        };
        if popup.items.is_empty() {
            return false;
        }
        let len = popup.items.len() as isize;
        popup.selected = ((popup.selected as isize + delta).rem_euclid(len)) as usize;
        cx.notify();
        true
    }

    /// 接受当前补全项：在光标处插入其 `insert_text`（提供器约定为已输入前缀后的后缀）。
    pub(crate) fn accept_completion(&mut self, cx: &mut Context<Self>) -> bool {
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
                if !needle.trim().is_empty() && needle.chars().count() <= 200 {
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

    pub(crate) fn editable(&self) -> bool {
        !self.read_only && !self.disabled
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

impl CodeEditor {
    pub(crate) fn into_parts(
        self,
    ) -> (
        Entity<CodeEditorState>,
        StyleRefinement,
        bool,
        Option<Pixels>,
        Option<EditorTheme>,
        Option<FindLabels>,
    ) {
        (
            self.state,
            self.style,
            self.readonly,
            self.font_size,
            self.theme,
            self.find_labels,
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

fn char_to_byte_offset(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte, _)| byte)
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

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

    #[test]
    fn wrap_line_splits_by_display_columns() {
        assert_eq!(wrap_line("abcdef", 4, 4), vec![(0, 4), (4, 6)]);
        assert_eq!(wrap_line("", 4, 4), vec![(0, 0)]);
        assert_eq!(wrap_line("a\tb", 4, 4), vec![(0, 2), (2, 3)]);
        assert_eq!(wrap_line("a\tb", 4, 3), vec![(0, 1), (1, 2), (2, 3)]);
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

                state.set_value("(\"\")", window, cx);
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 2)), cx);
                assert!(super::input::try_delete_pair(state, cx));
                assert_eq!(state.value().as_ref(), "()");

                state.set_value("()", window, cx);
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 1)), cx);
                assert!(super::input::try_delete_pair(state, cx));
                assert_eq!(state.value().as_ref(), "");

                state.set_value("", window, cx);
                state.set_selection_raw(Selection::caret(ModelPosition::new(0, 0)), cx);
                state.replace_text_in_range(None, "(", window, cx);
                assert_eq!(state.value().as_ref(), "()");
                state.replace_text_in_range(None, "\"", window, cx);
                assert_eq!(state.value().as_ref(), "(\"\")");
                assert_eq!(state.cursor_position().character, 2);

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
}
