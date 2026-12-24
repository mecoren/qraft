//! 非常规行终止符（U+2028 LINE SEPARATOR / U+2029 PARAGRAPH SEPARATOR）。
//!
//! 对应 rscode `editor/unusual_line_terminators.rs` 与 VS Code
//! `textModel.ts removeUnusualLineTerminators`：这类字符会伪装成普通空格，
//! 可能隐藏代码结构，编辑器提供检测与一键删除能力。

use crate::document::TextDocument;
use crate::edit::{Replace, TextModel};
use crate::selection::Position;

/// 是否为 LINE SEPARATOR 或 PARAGRAPH SEPARATOR。
#[must_use]
pub const fn is_unusual_line_terminator(ch: char) -> bool {
    matches!(ch, '\u{2028}' | '\u{2029}')
}

/// 文档中是否含有非常规行终止符。
#[must_use]
pub fn has_unusual_line_terminators(lines: &[String]) -> bool {
    lines
        .iter()
        .any(|line| line.chars().any(is_unusual_line_terminator))
}

/// 删除文档中全部非常规行终止符，返回是否发生修改。
impl TextModel {
    /// 文档是否含有非常规行终止符。
    #[must_use]
    pub fn has_unusual_line_terminators(&self) -> bool {
        has_unusual_line_terminators(self.document().lines())
    }

    /// 删除全部 U+2028 / U+2029，作为一步可撤销编辑写回。
    pub fn remove_unusual_line_terminators(&mut self) -> bool {
        remove_from_model(self)
    }
}

/// 删除文档中的所有非常规行终止符（`TextModel` 辅助实现，保持借用边界简单）。
pub fn remove_from_model(model: &mut TextModel) -> bool {
    let mut edits = Vec::new();
    for (line, text) in model.document().lines().iter().enumerate() {
        for (column, ch) in text.chars().enumerate() {
            if is_unusual_line_terminator(ch) {
                edits.push(Replace::new(
                    Position::new(line, column),
                    Position::new(line, column + 1),
                    String::new(),
                ));
            }
        }
    }
    if edits.is_empty() {
        return false;
    }
    model.apply_edits(edits);
    true
}

/// 从纯文本中删除非常规行终止符（无撤销栈场景使用）。
#[must_use]
pub fn strip_unusual_line_terminators(text: &str) -> String {
    text.chars()
        .filter(|ch| !is_unusual_line_terminator(*ch))
        .collect()
}

/// 统计文档中非常规行终止符数量。
#[must_use]
pub fn count_unusual_line_terminators(document: &TextDocument) -> usize {
    document
        .lines()
        .iter()
        .map(|line| {
            line.chars()
                .filter(|ch| is_unusual_line_terminator(*ch))
                .count()
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::selection::Selection;

    #[test]
    fn removes_every_ls_and_ps_and_undo_restores() {
        let mut model = TextModel::new("a\u{2028}b\u{2029}c\nplain\n\u{2029}");
        assert!(model.has_unusual_line_terminators());
        model.set_selection(Selection::caret(Position::new(0, 4)));
        assert!(model.remove_unusual_line_terminators());
        assert_eq!(model.text(), "abc\nplain\n");
        assert!(!model.has_unusual_line_terminators());
        assert!(model.undo());
        assert_eq!(model.text(), "a\u{2028}b\u{2029}c\nplain\n\u{2029}");
        assert!(model.has_unusual_line_terminators());
    }

    #[test]
    fn strip_and_count_helpers() {
        let text = "a\u{2028}b\u{2029}c";
        assert_eq!(strip_unusual_line_terminators(text), "abc");
        let document = TextDocument::from_text(text);
        assert_eq!(count_unusual_line_terminators(&document), 2);
        assert!(!has_unusual_line_terminators(&["plain".to_string()]));
    }
}
