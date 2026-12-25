//! 编辑器对外类型：事件、位置、范围/文本装饰与集合句柄。
//!
//! 装饰类型与 gpui-base 的公开接口同名同形，调用方不需要重写构造代码；
//! 集合改为绑定到本模块的 [`CodeEditorState`]，由独立渲染层读取。

use std::ops::Range;

use gpui::{App, HighlightStyle, Hsla, WeakEntity};

use super::CodeEditorState;

/// 编辑器事件沿用 gpui-base 的事件类型，现有工具订阅无需改动。
pub use gpui::component::input::InputEvent;

/// 接受本模块或 gpui-base 的光标位置（工具里的 `Position` 来自 gpui 组件）。
pub trait IntoEditorPosition {
    fn into_editor_position(self) -> qraft_editor::Position;
}

impl IntoEditorPosition for Position {
    fn into_editor_position(self) -> qraft_editor::Position {
        self.into()
    }
}

impl IntoEditorPosition for gpui::component::input::Position {
    fn into_editor_position(self) -> qraft_editor::Position {
        qraft_editor::Position::new(
            usize::try_from(self.line).unwrap_or(usize::MAX),
            usize::try_from(self.character).unwrap_or(usize::MAX),
        )
    }
}

/// 0 基光标位置；字段名与 gpui-base 的 LSP 风格位置一致。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Position {
    pub line: u32,
    pub character: u32,
}

impl From<qraft_editor::Position> for Position {
    fn from(position: qraft_editor::Position) -> Self {
        Self {
            line: u32::try_from(position.line).unwrap_or(u32::MAX),
            character: u32::try_from(position.column).unwrap_or(u32::MAX),
        }
    }
}

impl From<Position> for qraft_editor::Position {
    fn from(position: Position) -> Self {
        Self::new(
            usize::try_from(position.line).unwrap_or(usize::MAX),
            usize::try_from(position.character).unwrap_or(usize::MAX),
        )
    }
}

/// 几何范围装饰样式。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RangeDecorationStyle {
    /// 连续选区式填充。
    Fill,
    /// 连续一像素边框。
    #[default]
    Frame,
}

/// 一个 UTF-8 字节范围上的几何装饰。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RangeDecoration {
    range: Range<usize>,
    style: RangeDecorationStyle,
    color: Option<Hsla>,
}

impl RangeDecoration {
    #[must_use]
    pub fn new(range: Range<usize>) -> Self {
        Self {
            range,
            style: RangeDecorationStyle::default(),
            color: None,
        }
    }

    #[must_use]
    pub fn range(&self) -> &Range<usize> {
        &self.range
    }

    #[must_use]
    pub const fn style(&self) -> RangeDecorationStyle {
        self.style
    }

    #[must_use]
    pub const fn color(&self) -> Option<Hsla> {
        self.color
    }

    pub(crate) fn set_range(&mut self, range: Range<usize>) {
        self.range = range;
    }

    #[must_use]
    pub fn with_style(mut self, style: RangeDecorationStyle) -> Self {
        self.style = style;
        self
    }

    #[must_use]
    pub fn with_color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

/// 一个 UTF-8 字节范围上的文本高亮装饰。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TextDecoration {
    range: Range<usize>,
    style: HighlightStyle,
}

impl TextDecoration {
    #[must_use]
    pub fn new(range: Range<usize>, style: HighlightStyle) -> Self {
        Self { range, style }
    }

    #[must_use]
    pub fn range(&self) -> &Range<usize> {
        &self.range
    }

    #[must_use]
    pub fn style(&self) -> &HighlightStyle {
        &self.style
    }

    pub(crate) fn set_range(&mut self, range: Range<usize>) {
        self.range = range;
    }
}

/// 范围装饰集合句柄；克隆共享同一份集合。
#[derive(Clone)]
pub struct RangeDecorationCollection {
    state: WeakEntity<CodeEditorState>,
    id: usize,
}

impl RangeDecorationCollection {
    pub(crate) fn new(state: WeakEntity<CodeEditorState>, id: usize) -> Self {
        Self { state, id }
    }

    pub fn set(&self, decorations: Vec<RangeDecoration>, cx: &mut App) {
        let _ = self.state.update(cx, |state, cx| {
            state.set_range_decorations(self.id, decorations, false);
            cx.notify();
        });
    }

    pub fn append(&self, decorations: Vec<RangeDecoration>, cx: &mut App) {
        let _ = self.state.update(cx, |state, cx| {
            state.set_range_decorations(self.id, decorations, true);
            cx.notify();
        });
    }

    pub fn clear(&self, cx: &mut App) {
        self.set(Vec::new(), cx);
    }

    pub fn dispose(&self, cx: &mut App) {
        let _ = self.state.update(cx, |state, cx| {
            state.remove_range_decorations(self.id);
            cx.notify();
        });
    }

    #[must_use]
    pub fn get_ranges(&self, cx: &App) -> Vec<Range<usize>> {
        self.state
            .read_with(cx, |state, _| state.range_decorations(self.id))
            .unwrap_or_default()
            .into_iter()
            .map(|decoration| decoration.range().clone())
            .collect()
    }
}

/// 文本高亮装饰集合句柄；克隆共享同一份集合。
#[derive(Clone)]
pub struct TextDecorationCollection {
    state: WeakEntity<CodeEditorState>,
    id: usize,
}

impl TextDecorationCollection {
    pub(crate) fn new(state: WeakEntity<CodeEditorState>, id: usize) -> Self {
        Self { state, id }
    }

    pub fn set(&self, decorations: Vec<TextDecoration>, cx: &mut App) {
        let _ = self.state.update(cx, |state, cx| {
            state.set_text_decorations(self.id, decorations, false);
            cx.notify();
        });
    }

    pub fn append(&self, decorations: Vec<TextDecoration>, cx: &mut App) {
        let _ = self.state.update(cx, |state, cx| {
            state.set_text_decorations(self.id, decorations, true);
            cx.notify();
        });
    }

    pub fn clear(&self, cx: &mut App) {
        self.set(Vec::new(), cx);
    }

    pub fn dispose(&self, cx: &mut App) {
        let _ = self.state.update(cx, |state, cx| {
            state.remove_text_decorations(self.id);
            cx.notify();
        });
    }

    #[must_use]
    pub fn get_ranges(&self, cx: &App) -> Vec<Range<usize>> {
        self.state
            .read_with(cx, |state, _| state.text_decorations(self.id))
            .unwrap_or_default()
            .into_iter()
            .map(|decoration| decoration.range().clone())
            .collect()
    }
}
