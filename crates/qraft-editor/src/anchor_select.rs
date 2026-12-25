//! 选区锚点（`anchorSelect.ts`）：可回跳的独立锚点与从锚点扩选。
//!
//! 移植自 rscode `editor/anchor_select.rs`（Apache-2.0）。锚点按
//! `NeverGrowsWhenTypingAtEdges` 语义随编辑移动，直到被用于扩选或清除。

use crate::document::TextDocument;
use crate::edit::{end_of, text_between};
use crate::folding::tracked;
use crate::{Position, Selection, TextModel};

impl TextModel {
    /// 把锚点移到主光标位置。
    pub fn set_selection_anchor(&mut self) {
        self.selection_anchor = Some(self.primary_selection().head);
    }

    /// 跳转到锚点（单光标）。
    pub fn go_to_selection_anchor(&mut self) {
        if let Some(anchor) = self.selection_anchor {
            self.set_selections(vec![Selection::caret(anchor)]);
        }
    }

    /// 从锚点到主光标扩选，随后清除锚点。
    pub fn select_from_anchor_to_cursor(&mut self) {
        if let Some(anchor) = self.selection_anchor.take() {
            let head = self.primary_selection().head;
            self.set_selections(vec![Selection { anchor, head }]);
        }
    }

    /// 取消选区锚点。
    pub fn clear_selection_anchor(&mut self) {
        self.selection_anchor = None;
    }

    /// 当前选区锚点。
    #[must_use]
    pub const fn selection_anchor(&self) -> Option<Position> {
        self.selection_anchor
    }
}

/// 折叠锚点在一次替换后的位置：替换范围内保留相对偏移，否则按 `tracked` 移动。
pub(super) fn anchor_after_edit(
    anchor: Position,
    document: &TextDocument,
    start: Position,
    end: Position,
    text: &str,
) -> Position {
    if start < anchor && anchor < end {
        let offset = text_between(document, start, anchor).chars().count();
        if offset < text.chars().count() {
            let prefix: String = text.chars().take(offset).collect();
            return end_of(start, &prefix);
        }
    }
    tracked(anchor, start, end, end_of(start, text), false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(
        anchor: (usize, usize),
        start: (usize, usize),
        end: (usize, usize),
        text: &str,
    ) -> (usize, usize) {
        let document = TextDocument::from_text("hello world\nsecond");
        let position = anchor_after_edit(
            Position::new(anchor.0, anchor.1),
            &document,
            Position::new(start.0, start.1),
            Position::new(end.0, end.1),
            text,
        );
        (position.line, position.column)
    }

    #[test]
    fn anchor_never_grows_when_typing_at_edges() {
        assert_eq!(moved((0, 5), (0, 5), (0, 5), "ab"), (0, 7));
        assert_eq!(moved((0, 5), (0, 0), (0, 0), "a\nb"), (1, 6));
        assert_eq!(moved((0, 5), (0, 6), (0, 6), "x"), (0, 5));
        assert_eq!(moved((0, 5), (0, 5), (0, 8), ""), (0, 5));
        assert_eq!(moved((0, 5), (0, 2), (0, 8), ""), (0, 2));
        assert_eq!(moved((0, 5), (0, 2), (0, 8), "abcdef"), (0, 5));
        assert_eq!(moved((0, 5), (0, 2), (0, 8), "ab"), (0, 4));
        assert_eq!(moved((1, 0), (0, 9), (1, 3), "abcdef"), (0, 12));
    }

    #[test]
    fn anchor_commands_set_jump_and_select() {
        let mut model = TextModel::new("hello\nworld");
        model.set_selections(vec![Selection::caret(Position::new(0, 2))]);
        model.set_selection_anchor();
        assert_eq!(model.selection_anchor(), Some(Position::new(0, 2)));
        model.set_selections(vec![Selection::caret(Position::new(1, 3))]);
        model.set_selection_anchor();
        model.go_to_selection_anchor();
        assert_eq!(
            model.primary_selection(),
            Selection::caret(Position::new(1, 3))
        );
        model.set_selections(vec![Selection::caret(Position::new(0, 1))]);
        model.select_from_anchor_to_cursor();
        assert_eq!(
            model.primary_selection(),
            Selection {
                anchor: Position::new(1, 3),
                head: Position::new(0, 1),
            }
        );
        assert_eq!(model.selection_anchor(), None);
        model.set_selection_anchor();
        model.clear_selection_anchor();
        assert_eq!(model.selection_anchor(), None);
    }
}
