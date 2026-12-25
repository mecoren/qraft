//! 光标撤销/重做历史：记录不改变文本的光标移动。
//!
//! 对应 rscode `editor/cursor_undo.rs` 的 `CursorUndoRedoController`：每次
//! 光标 / 选区变化前压入旧状态，`cursor_undo` / `cursor_redo` 在栈间移动。

use crate::selection::Selection;

/// 与 rscode `cursor_undo.rs` 一致的栈深度上限。
const MAX_STATES: usize = 50;

/// 视图无关的光标移动历史。
#[derive(Clone, Debug, Default)]
pub struct CursorHistory {
    undo: Vec<Vec<Selection>>,
    redo: Vec<Vec<Selection>>,
}

impl CursorHistory {
    /// 记录一次替换前的选区；与上一状态相同则忽略。
    pub fn record(&mut self, previous: Vec<Selection>) {
        if self.undo.last().is_some_and(|last| *last == previous) {
            return;
        }
        self.undo.push(previous);
        self.redo.clear();
        if self.undo.len() > MAX_STATES {
            self.undo.remove(0);
        }
    }

    /// 文本编辑与模型切换后清空。
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }

    /// 回到上一个光标状态；返回应恢复的选区。
    pub fn undo(&mut self, current: Vec<Selection>) -> Option<Vec<Selection>> {
        let previous = self.undo.pop()?;
        self.redo.push(current);
        Some(previous)
    }

    /// 前进到下一个光标状态；返回应恢复的选区。
    pub fn redo(&mut self, current: Vec<Selection>) -> Option<Vec<Selection>> {
        let next = self.redo.pop()?;
        self.undo.push(current);
        Some(next)
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// 已记录的撤销状态数。
    #[must_use]
    pub fn len(&self) -> usize {
        self.undo.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.undo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::Position;

    fn caret(column: usize) -> Vec<Selection> {
        vec![Selection::caret(Position::new(0, column))]
    }

    #[test]
    fn undo_steps_back_and_redo_steps_forward() {
        let mut history = CursorHistory::default();
        history.record(caret(0));
        history.record(caret(1));
        assert_eq!(history.undo(caret(2)), Some(caret(1)));
        assert_eq!(history.undo(caret(1)), Some(caret(0)));
        assert!(!history.can_undo());
        assert_eq!(history.redo(caret(0)), Some(caret(1)));
        assert_eq!(history.redo(caret(1)), Some(caret(2)));
        assert!(!history.can_redo());
    }

    #[test]
    fn new_move_drops_redo_and_duplicate_record_is_ignored() {
        let mut history = CursorHistory::default();
        history.record(caret(0));
        history.record(caret(1));
        assert_eq!(history.undo(caret(2)), Some(caret(1)));
        history.record(caret(1));
        assert_eq!(history.len(), 2);
        assert!(!history.can_redo());
    }

    #[test]
    fn history_is_bounded() {
        let mut history = CursorHistory::default();
        for column in 0..80 {
            history.record(caret(column));
        }
        assert_eq!(history.len(), MAX_STATES);
    }
}
