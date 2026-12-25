//! 编辑器内拖放选中文本，对齐 `dragAndDropCommand.ts` 与 `dnd.ts` 的选区释放语义。
//!
//! 移植自 rscode `editor/drag_and_drop.rs`（Apache-2.0）。

use crate::edit::{Replace, text_between};
use crate::{Position, Selection, TextModel};

/// 位置是否落在选区闭区间内（边界计入）。
#[must_use]
pub fn contains(selection: Selection, position: Position) -> bool {
    selection.start() <= position && position <= selection.end()
}

impl TextModel {
    /// 指针所在且唯一包含该位置的选区（多选区重叠时返回 `None`）。
    #[must_use]
    pub fn dragged_selection_at(&self, position: Position) -> Option<Selection> {
        let mut containing = self
            .selections
            .iter()
            .filter(|selection| contains(**selection, position));
        let first = containing.next().copied()?;
        if containing.next().is_some() {
            return None;
        }
        Some(first)
    }

    /// 在选区上按下后未拖动就松开：Shift 扩展主选区到该位置，否则把包含该位置的选区折叠到该点。
    pub fn release_press_on_selection(&mut self, position: Position, shift: bool) {
        let selections = if shift {
            vec![Selection {
                anchor: self.primary_selection().anchor,
                head: position,
            }]
        } else {
            self.selections
                .iter()
                .map(|&selection| {
                    if contains(selection, position) {
                        Selection::caret(position)
                    } else {
                        selection
                    }
                })
                .collect()
        };
        self.set_selections(selections);
    }

    /// 把被拖动的文本移动（或 `copy` 时复制）到 `target`；只保留主光标并选中落点文本。
    pub fn drop_dragged_text(&mut self, dragged: Selection, target: Position, copy: bool) -> bool {
        if dragged.is_empty() {
            return false;
        }
        self.selections.truncate(1);
        let text = text_between(&self.document, dragged.start(), dragged.end());
        let mut edits = Vec::new();
        if !copy {
            edits.push(Replace::new(dragged.start(), dragged.end(), String::new()));
        }
        edits.push(Replace::new(target, target, text));
        let selection = target_selection(dragged, target, copy);
        let applied = self.apply_edits_selecting(edits, vec![selection]);
        !applied.is_empty()
    }
}

/// 落点文本应选中的范围（按编辑前坐标计算）。
fn target_selection(dragged: Selection, target: Position, copy: bool) -> Selection {
    let (start, end) = (dragged.start(), dragged.end());
    let one_line = start.line == end.line;
    let end_column = |from: usize| {
        if one_line {
            from + end.column - start.column
        } else {
            end.column
        }
    };
    if contains(dragged, target) && !(copy && (target == end || target == start)) {
        return dragged;
    }
    let at = |line, column| Position::new(line, column);
    let selection = |anchor, head| Selection { anchor, head };
    if copy {
        return selection(
            target,
            at(
                end.line - start.line + target.line,
                end_column(target.column),
            ),
        );
    }
    if target.line > end.line {
        return selection(
            at(target.line - end.line + start.line, target.column),
            at(target.line, end_column(target.column)),
        );
    }
    if target.line < end.line {
        return selection(
            target,
            at(
                target.line + end.line - start.line,
                end_column(target.column),
            ),
        );
    }
    if end.column <= target.column {
        let head_column = if one_line { target.column } else { end.column };
        return selection(
            at(
                target.line - end.line + start.line,
                target.column - end.column + start.column,
            ),
            at(target.line, head_column),
        );
    }
    selection(
        at(target.line - end.line + start.line, target.column),
        at(target.line, target.column + end.column - start.column),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drop(
        text: &str,
        dragged: ((usize, usize), (usize, usize)),
        target: (usize, usize),
        copy: bool,
    ) -> (String, Selection) {
        let mut model = TextModel::new(text);
        let dragged = Selection {
            anchor: Position::new(dragged.0.0, dragged.0.1),
            head: Position::new(dragged.1.0, dragged.1.1),
        };
        model.set_selections(vec![dragged]);
        assert!(model.drop_dragged_text(dragged, Position::new(target.0, target.1), copy));
        (model.text(), model.selections()[0])
    }

    fn selection(anchor: (usize, usize), head: (usize, usize)) -> Selection {
        Selection {
            anchor: Position::new(anchor.0, anchor.1),
            head: Position::new(head.0, head.1),
        }
    }

    #[test]
    fn drop_moves_text_and_selects_it_where_it_lands() {
        assert_eq!(
            drop("Port notes for", ((0, 5), (0, 10)), (0, 14), false),
            ("Port  fornotes".into(), selection((0, 9), (0, 14)))
        );
        assert_eq!(
            drop("Port notes for", ((0, 5), (0, 10)), (0, 0), false),
            ("notesPort  for".into(), selection((0, 0), (0, 5)))
        );
        assert_eq!(
            drop("ab cd\nxyz", ((0, 3), (0, 5)), (1, 1), false),
            ("ab \nxcdyz".into(), selection((1, 1), (1, 3)))
        );
        assert_eq!(
            drop("xyz\nab cd", ((1, 0), (1, 2)), (0, 3), false),
            ("xyzab\n cd".into(), selection((0, 3), (0, 5)))
        );
        assert_eq!(
            drop("ab\ncd\nef", ((0, 1), (1, 1)), (2, 2), false),
            ("ad\nefb\nc".into(), selection((1, 2), (2, 1)))
        );
    }

    #[test]
    fn copy_drop_keeps_text_and_may_land_beside_it() {
        assert_eq!(
            drop("ab cd", ((0, 3), (0, 5)), (0, 0), true),
            ("cdab cd".into(), selection((0, 0), (0, 2)))
        );
        assert_eq!(
            drop("ab cd", ((0, 3), (0, 5)), (0, 5), true),
            ("ab cdcd".into(), selection((0, 5), (0, 7)))
        );
    }

    #[test]
    fn press_released_on_selection_collapses_it_there() {
        let mut model = TextModel::new("ab cd");
        model.set_selections(vec![selection((0, 0), (0, 2)), selection((0, 3), (0, 5))]);
        assert_eq!(
            model.dragged_selection_at(Position::new(0, 4)),
            Some(selection((0, 3), (0, 5)))
        );
        model.release_press_on_selection(Position::new(0, 4), false);
        assert_eq!(
            model.selections(),
            &[
                selection((0, 0), (0, 2)),
                Selection::caret(Position::new(0, 4))
            ]
        );
        model.release_press_on_selection(Position::new(0, 5), true);
        assert_eq!(model.selections(), &[selection((0, 0), (0, 5))]);
    }
}
