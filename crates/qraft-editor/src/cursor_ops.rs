//! 模型层光标命令：移动、按词移动/删除、多光标与列选择（对齐 `edit.rs` / `multicursor.rs`）。

use crate::cursor;
use crate::edit::{EditKind, Replace, TextModel};
use crate::folding;
use crate::selection::{Position, Selection};
use crate::word_operations::{self, WordClassifier, WordNavigation};

/// 列选择的两个活动角（可见列）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnSelectData {
    pub from_line: usize,
    pub from_visible: usize,
    pub to_line: usize,
    pub to_visible: usize,
}

impl TextModel {
    fn leftover(&self, index: usize) -> (isize, isize) {
        self.leftovers.get(index).copied().unwrap_or((0, 0))
    }

    /// 写入选区与每个光标的上下移动目标列，并按上游规则归一化重叠选区。
    pub fn set_cursor_states(
        &mut self,
        mut selections: Vec<Selection>,
        mut leftovers: Vec<(isize, isize)>,
    ) {
        if selections.is_empty() {
            selections.push(Selection::caret(Position::default()));
        }
        for selection in &mut selections {
            selection.anchor = crate::selection::clamp_position(&self.document, selection.anchor);
            selection.head = crate::selection::clamp_position(&self.document, selection.head);
        }
        let mut last_added = if selections.len() > self.selections.len() {
            selections.len() - 1
        } else {
            self.last_added_selection.min(selections.len() - 1)
        };
        for index in crate::selection::normalize_selections(&mut selections, &mut last_added) {
            if index < leftovers.len() {
                leftovers.remove(index);
            }
        }
        leftovers.truncate(selections.len());
        leftovers.resize(selections.len(), (0, 0));
        self.last_added_selection = last_added;
        self.selections = selections;
        self.leftovers = leftovers;
        self.last_edit_kind = EditKind::Other;
    }

    fn move_cursors(
        &mut self,
        select: bool,
        mut step: impl FnMut(&[String], Selection, isize) -> (Position, isize),
    ) {
        let hidden = self.folding.hidden_ranges();
        let mut leftovers = Vec::with_capacity(self.selections.len());
        let mut selections = Vec::with_capacity(self.selections.len());
        for (index, &selection) in self.selections.iter().enumerate() {
            let (anchor_leftover, head_leftover) = self.leftover(index);
            let (head, leftover) = step(&self.document.lines, selection, head_leftover);
            let head =
                folding::shown_position(&self.document.lines, &hidden, head, head > selection.head);
            selections.push(selection.moved(head, select));
            leftovers.push((if select { anchor_leftover } else { leftover }, leftover));
        }
        self.set_cursor_states(selections, leftovers);
    }

    /// 点击 / API 定位：只保留主光标并移动到 `head`。
    pub fn move_to(&mut self, head: Position, select: bool) {
        let selection = self.primary_selection().moved(head, select);
        self.set_cursor_states(vec![selection], vec![(0, 0)]);
    }

    /// `cursorLeft`/`cursorRight`：有选区且不按住 Shift 时先折叠到选区起点/终点。
    pub fn move_horizontally(&mut self, right: bool, select: bool) {
        let mut selections = Vec::with_capacity(self.selections.len());
        for &selection in &self.selections {
            let next = match (select || selection.is_empty(), right) {
                (true, false) => {
                    selection.moved(cursor::left(&self.document.lines, selection.head), select)
                }
                (true, true) => {
                    selection.moved(cursor::right(&self.document.lines, selection.head), select)
                }
                (false, false) => Selection::caret(selection.start()),
                (false, true) => Selection::caret(selection.end()),
            };
            selections.push(next);
        }
        let leftovers = vec![(0, 0); selections.len()];
        self.set_cursor_states(selections, leftovers);
    }

    /// `cursorUp`/`cursorDown` / PageUp/PageDown：保留可见目标列，跳过折叠隐藏行。
    pub fn move_vertically(&mut self, down: bool, select: bool, count: usize) {
        let tab_size = self.document.indentation.tab_size;
        let hidden = self.folding.hidden_ranges();
        let lines = &self.document.lines;
        let mut selections = Vec::with_capacity(self.selections.len());
        let mut leftovers = Vec::with_capacity(self.selections.len());
        for (index, &selection) in self.selections.iter().enumerate() {
            let (anchor_leftover, head_leftover) = self.leftover(index);
            let (from, mut leftover) = if select || selection.is_empty() {
                (selection.head, head_leftover)
            } else if down {
                (selection.end(), 0)
            } else {
                (selection.start(), 0)
            };
            let mut position = from;
            for _ in 0..count.max(1) {
                let (next, next_leftover) =
                    cursor::vertical(lines, &hidden, position, leftover, down, tab_size);
                if next == position {
                    break;
                }
                position = next;
                leftover = next_leftover;
            }
            selections.push(selection.moved(position, select));
            leftovers.push((if select { anchor_leftover } else { leftover }, leftover));
        }
        self.set_cursor_states(selections, leftovers);
    }

    /// `cursorWordLeft`/`cursorWordRight` 等词移动。
    pub fn move_word(
        &mut self,
        classifier: &WordClassifier,
        navigation: WordNavigation,
        right: bool,
        select: bool,
    ) {
        let has_multicursor = self.selections.len() > 1;
        self.move_cursors(select, |lines, selection, _| {
            let head = if right {
                word_operations::move_word_right(classifier, lines, selection.head, navigation)
            } else {
                word_operations::move_word_left(
                    classifier,
                    lines,
                    selection.head,
                    navigation,
                    has_multicursor,
                )
            };
            (head, 0)
        });
    }

    /// `cursorWordPartLeft`/`cursorWordPartRight`。
    pub fn move_word_part(&mut self, classifier: &WordClassifier, right: bool, select: bool) {
        let has_multicursor = self.selections.len() > 1;
        self.move_cursors(select, |lines, selection, _| {
            let head = if right {
                word_operations::move_word_part_right(classifier, lines, selection.head)
            } else {
                word_operations::move_word_part_left(
                    classifier,
                    lines,
                    selection.head,
                    has_multicursor,
                )
            };
            (head, 0)
        });
    }

    /// `cursorHome`/`cursorEnd`：Home 在首个非空白列行与列 0 之间切换。
    pub fn move_to_line_edge(&mut self, end: bool, select: bool) {
        self.move_cursors(select, |lines, selection, _| {
            let head = if end {
                cursor::line_end(lines, selection.head)
            } else {
                cursor::line_start(lines, selection.head)
            };
            (head, 0)
        });
    }

    /// `cursorLineStart`/`cursorLineEnd`：始终到模型行首/行尾，不做 Home 切换。
    pub fn move_to_model_line_edge(&mut self, end: bool, select: bool) {
        self.move_cursors(select, |lines, selection, _| {
            let head = if end {
                cursor::line_end(lines, selection.head)
            } else {
                Position::new(selection.head.line, 0)
            };
            (head, 0)
        });
    }

    /// `cursorTop`/`cursorBottom`：只移动主光标到文档首/尾可见位置。
    pub fn move_to_document_edge(&mut self, end: bool, select: bool) {
        let hidden = self.folding.hidden_ranges();
        let last_line = folding::last_shown_line(self.document.lines.len(), &hidden);
        let head = if end {
            Position::new(last_line, self.document.line_len(last_line))
        } else {
            Position::default()
        };
        self.move_to(head, select);
    }

    /// `expandLineSelection`：每个选区扩展到整行（含下一行行首或文末）。
    pub fn expand_line_selection(&mut self) {
        let last_line = self.document.lines.len().saturating_sub(1);
        let selections: Vec<Selection> = self
            .selections
            .iter()
            .map(|selection| {
                let end = selection.end().line;
                let head = if end == last_line {
                    self.document.last_position()
                } else {
                    Position::new(end + 1, 0)
                };
                Selection {
                    anchor: Position::new(selection.start().line, 0),
                    head,
                }
            })
            .collect();
        self.set_selections(selections);
    }

    fn delete_ranges(&mut self, ranges: Vec<(Position, Position)>) -> bool {
        let edits: Vec<Replace> = ranges
            .into_iter()
            .filter(|(start, end)| start < end)
            .map(|(start, end)| Replace::new(start, end, String::new()))
            .collect();
        if edits.is_empty() {
            return false;
        }
        self.apply_edits(edits);
        true
    }

    /// `deleteAllLeft`。
    pub fn delete_all_left(&mut self) -> bool {
        let lines = &self.document.lines;
        let ranges = self
            .selections
            .iter()
            .map(|&selection| cursor::delete_all_left_range(lines, selection))
            .collect();
        self.delete_ranges(ranges)
    }

    /// `deleteAllRight`。
    pub fn delete_all_right(&mut self) -> bool {
        let lines = &self.document.lines;
        let ranges = self
            .selections
            .iter()
            .map(|&selection| cursor::delete_all_right_range(lines, selection))
            .collect();
        self.delete_ranges(ranges)
    }

    /// `deleteInsideWord`。
    pub fn delete_inside_word(&mut self, only_word: bool) -> bool {
        let classifier = WordClassifier::default();
        let lines = self.document.lines.clone();
        let ranges = self
            .selections
            .iter()
            .map(|&selection| {
                word_operations::delete_inside_word(&classifier, &lines, selection, only_word)
            })
            .collect();
        self.delete_ranges(ranges)
    }

    /// `deleteWordPartLeft`。
    pub fn delete_word_part_left(&mut self) -> bool {
        let classifier = WordClassifier::default();
        let lines = self.document.lines.clone();
        let ranges = self
            .selections
            .iter()
            .filter_map(|&selection| {
                word_operations::delete_word_part_left(&classifier, &lines, selection, true)
            })
            .collect();
        self.delete_ranges(ranges)
    }

    /// `deleteWordPartRight`。
    pub fn delete_word_part_right(&mut self) -> bool {
        let classifier = WordClassifier::default();
        let lines = self.document.lines.clone();
        let ranges = self
            .selections
            .iter()
            .map(|&selection| {
                word_operations::delete_word_part_right(&classifier, &lines, selection, true)
            })
            .collect();
        self.delete_ranges(ranges)
    }

    /// `insertCursorAbove`/`insertCursorBelow`：每个光标复制到相邻可见行。
    pub fn insert_cursors_vertically(&mut self, down: bool) -> Option<Position> {
        let tab_size = self.document.indentation.tab_size;
        let hidden = self.folding.hidden_ranges();
        let lines = &self.document.lines;
        let mut selections = Vec::new();
        let mut leftovers = Vec::new();
        for (index, &selection) in self.selections.iter().enumerate() {
            let (anchor_leftover, head_leftover) = self.leftover(index);
            let (anchor, anchor_after) = cursor::translate(
                lines,
                &hidden,
                selection.anchor,
                anchor_leftover,
                down,
                tab_size,
            );
            let (head, head_after) = cursor::translate(
                lines,
                &hidden,
                selection.head,
                head_leftover,
                down,
                tab_size,
            );
            selections.extend([selection, Selection { anchor, head }]);
            leftovers.extend([(anchor_leftover, head_leftover), (anchor_after, head_after)]);
        }
        self.set_cursor_states(selections, leftovers);
        let heads = self.selections.iter().map(|selection| selection.head);
        if down { heads.max() } else { heads.min() }
    }

    /// `insertCursorAtEndOfEachLineSelected`：选区跨越的每行行尾放一个光标。
    pub fn insert_cursors_at_line_ends(&mut self) -> bool {
        let mut carets = Vec::new();
        for selection in self
            .selections
            .iter()
            .filter(|selection| !selection.is_empty())
        {
            let (start, end) = (selection.start(), selection.end());
            for line in start.line..end.line {
                carets.push(Selection::caret(Position::new(
                    line,
                    self.document.line_len(line),
                )));
            }
            if end.column > 0 {
                carets.push(Selection::caret(end));
            }
        }
        if carets.is_empty() {
            return false;
        }
        self.set_selections(carets);
        true
    }

    /// `addCursorsToBottom`/`addCursorsToTop`：主选区所在列铺到首/尾行。
    pub fn add_cursors_to_edge(&mut self, bottom: bool) -> bool {
        let primary = self.primary_selection();
        let (start, end) = (primary.start(), primary.end());
        let line_count = self.document.lines.len();
        let lines: Vec<usize> = if bottom {
            (start.line.min(line_count.saturating_sub(1))..line_count).collect()
        } else {
            (0..=start.line.min(line_count.saturating_sub(1)))
                .rev()
                .collect()
        };
        let selections = lines
            .into_iter()
            .map(|line| {
                let len = self.document.line_len(line);
                Selection {
                    anchor: Position::new(line, start.column.min(len)),
                    head: Position::new(line, end.column.min(len)),
                }
            })
            .collect();
        self.set_selections(selections);
        true
    }

    /// `focusNextCursor`/`focusPreviousCursor`：轮换主光标。
    pub fn focus_next_cursor(&mut self, next: bool) -> Option<Position> {
        let mut selections = self.selections.clone();
        if selections.len() < 2 {
            return Some(self.primary_selection().head);
        }
        if next {
            selections.rotate_left(1);
        } else {
            selections.rotate_right(1);
        }
        self.set_cursor_states(selections, self.leftovers.clone());
        let head = self.primary_selection().head;
        Some(head)
    }

    /// `removeSecondaryCursors`：只留主光标。
    pub fn remove_secondary_cursors(&mut self) -> bool {
        if self.selections.len() < 2 {
            return false;
        }
        let primary = self.primary_selection();
        self.set_cursor_states(vec![primary], vec![(0, 0)]);
        true
    }

    /// `cancelSelection`：主选区折叠到 head。
    pub fn cancel_selection(&mut self) -> bool {
        if self.selections.iter().all(Selection::is_empty) {
            return false;
        }
        let head = self.primary_selection().head;
        self.set_cursor_states(vec![Selection::caret(head)], vec![(0, 0)]);
        true
    }

    /// `createCursor`（Alt+点击）：在 `position` 增加光标，或在多光标时移除包含它的光标。
    pub fn toggle_cursor(&mut self, position: Position) {
        let mut selections = self.selections.clone();
        let holding = selections
            .iter()
            .position(|selection| selection.start() <= position && position <= selection.end());
        match holding {
            Some(index) if selections.len() > 1 => {
                selections.remove(index);
            }
            _ => selections.push(Selection::caret(position)),
        }
        self.set_cursor_states(selections, Vec::new());
    }

    /// 当前选区仍是最近一次列选择的结果。
    #[must_use]
    pub fn is_column_selection(&self) -> bool {
        self.column_select
            .as_ref()
            .is_some_and(|(_, selections)| *selections == self.selections)
    }

    /// `getCursorColumnSelectData`。
    #[must_use]
    pub fn column_select_data(&self) -> ColumnSelectData {
        if let Some((data, selections)) = &self.column_select
            && *selections == self.selections
        {
            return *data;
        }
        let tab_size = self.document.indentation.tab_size;
        let Selection { anchor, head } = self.primary_selection();
        let visible = |position: Position| {
            cursor::visible_column_from_column(
                self.document.line(position.line),
                position.column,
                tab_size,
            )
        };
        ColumnSelectData {
            from_line: anchor.line,
            from_visible: visible(anchor),
            to_line: head.line,
            to_visible: visible(head),
        }
    }

    /// `ColumnSelection.columnSelect`：每行生成一个可见列区间选区；全空时退化为各行行尾光标。
    pub fn column_select(&mut self, data: ColumnSelectData) -> Option<Position> {
        let ColumnSelectData {
            from_line,
            from_visible,
            to_line,
            to_visible,
        } = data;
        let line_count = self.document.lines.len();
        let from_line = from_line.min(line_count.saturating_sub(1));
        let to_line = to_line.min(line_count.saturating_sub(1));
        let tab_size = self.document.indentation.tab_size;
        let reversed = from_line > to_line;
        let lines: Vec<usize> = if reversed {
            (to_line..=from_line).rev().collect()
        } else {
            (from_line..=to_line).collect()
        };
        let mut selections = Vec::new();
        for &line in &lines {
            let text = self.document.line(line);
            let start = cursor::column_from_visible(text, from_visible, tab_size);
            let end = cursor::column_from_visible(text, to_visible, tab_size);
            let (visible_start, visible_end) = (
                cursor::visible_column_from_column(text, start, tab_size),
                cursor::visible_column_from_column(text, end, tab_size),
            );
            if from_visible < to_visible
                && (visible_start > to_visible || visible_end < from_visible)
            {
                continue;
            }
            if from_visible > to_visible
                && (visible_end > from_visible || visible_start < to_visible)
            {
                continue;
            }
            selections.push(Selection {
                anchor: Position::new(line, start),
                head: Position::new(line, end),
            });
        }
        if selections.is_empty() {
            selections = lines
                .iter()
                .map(|&line| Selection::caret(Position::new(line, self.document.line_len(line))))
                .collect();
        }
        self.set_selections(selections);
        self.column_select = Some((data, self.selections.clone()));
        let heads = self.selections.iter().map(|selection| selection.head);
        if reversed { heads.min() } else { heads.max() }
    }

    /// `cursorColumnSelectLeft`/`Right`。
    pub fn column_select_horizontally(&mut self, right: bool) -> Option<Position> {
        let mut data = self.column_select_data();
        if !right {
            data.to_visible = data.to_visible.saturating_sub(1);
            return self.column_select(data);
        }
        let tab_size = self.document.indentation.tab_size;
        let max_visible = (data.from_line.min(data.to_line)
            ..=data
                .from_line
                .max(data.to_line)
                .min(self.document.lines.len().saturating_sub(1)))
            .map(|line| {
                let text = self.document.line(line);
                cursor::visible_column_from_column(text, text.chars().count(), tab_size)
            })
            .max()
            .unwrap_or(0);
        if data.to_visible < max_visible {
            data.to_visible += 1;
        }
        self.column_select(data)
    }

    /// `cursorColumnSelectUp`/`Down` 及翻页形式。
    pub fn column_select_vertically(&mut self, down: bool, count: usize) -> Option<Position> {
        let mut data = self.column_select_data();
        let last = self.document.lines.len().saturating_sub(1);
        data.to_line = if down {
            (data.to_line + count).min(last)
        } else {
            data.to_line.saturating_sub(count)
        };
        self.column_select(data)
    }

    /// 列选择模式开关切换。
    pub fn column_selection_mode_changed(&mut self, on: bool) -> Option<Position> {
        if on {
            self.column_select = None;
            let data = self.column_select_data();
            return self.column_select(data);
        }
        let data = self.column_select_data();
        let tab_size = self.document.indentation.tab_size;
        let position = |line: usize, visible: usize| {
            Position::new(
                line,
                cursor::column_from_visible(self.document.line(line), visible, tab_size),
            )
        };
        let selection = Selection {
            anchor: position(data.from_line, data.from_visible),
            head: position(data.to_line, data.to_visible),
        };
        self.set_selections(vec![selection]);
        None
    }

    /// 鼠标触发的列选择（Shift+Alt+点击/拖拽）。
    pub fn column_select_to_pointer(
        &mut self,
        line: usize,
        visible: usize,
        extend: bool,
    ) -> Option<Position> {
        let (from_line, from_visible) = if extend {
            let data = self.column_select_data();
            (data.from_line, data.from_visible)
        } else {
            (line, visible)
        };
        self.column_select(ColumnSelectData {
            from_line,
            from_visible,
            to_line: line,
            to_visible: visible,
        })
    }

    /// Tab / Shift+Tab：按缩进档位增加或减少选中行缩进。
    pub fn indent_lines(&mut self, unshift: bool) -> bool {
        let indentation = self.document.indentation;
        let mut lines: Vec<usize> = self
            .selections
            .iter()
            .flat_map(|selection| cursor::shift_lines(*selection))
            .collect();
        lines.sort_unstable();
        lines.dedup();
        let mut edits = Vec::new();
        for line in lines {
            let text = self.document.line(line).to_string();
            let Some((indent_end, indent)) =
                cursor::shift_line_edit(&text, indentation, unshift, false, 0)
            else {
                continue;
            };
            let current: String = text.chars().take(indent_end).collect();
            if current != indent {
                edits.push(Replace::new(
                    Position::new(line, 0),
                    Position::new(line, indent_end),
                    indent,
                ));
            }
        }
        if edits.is_empty() {
            return false;
        }
        self.apply_edits_tracked(edits);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caret(line: usize, column: usize) -> Selection {
        Selection::caret(Position::new(line, column))
    }

    #[test]
    fn horizontal_move_collapses_selection_and_respects_folds() {
        let mut model = TextModel::new("abc");
        model.set_selections(vec![Selection {
            anchor: Position::new(0, 0),
            head: Position::new(0, 3),
        }]);
        model.move_horizontally(false, false);
        assert_eq!(model.primary_selection(), caret(0, 0));
        model.set_selections(vec![Selection {
            anchor: Position::new(0, 0),
            head: Position::new(0, 3),
        }]);
        model.move_horizontally(true, false);
        assert_eq!(model.primary_selection(), caret(0, 3));
    }

    #[test]
    fn vertical_move_keeps_target_column_through_short_line() {
        let mut model = TextModel::new("abcdef\nab\nabcdef");
        model.set_selection(caret(0, 5));
        model.move_vertically(true, false, 1);
        assert_eq!(model.primary_selection(), caret(1, 2));
        model.move_vertically(true, false, 1);
        assert_eq!(model.primary_selection(), caret(2, 5));
    }

    #[test]
    fn vertical_move_skips_folded_lines() {
        let mut model = TextModel::new("a\nb\nc\nd\ne");
        model.folding.update(
            vec![crate::folding::FoldRange {
                collapsed: true,
                ..crate::folding::FoldRange::new(0, 2)
            }],
            5,
        );
        model.set_selection(caret(0, 0));
        model.move_vertically(true, false, 1);
        assert_eq!(model.primary_selection(), caret(3, 0));
    }

    #[test]
    fn word_moves_and_word_parts_work_through_model() {
        let mut model = TextModel::new("foo bar_baz");
        model.set_selection(caret(0, 0));
        let classifier = WordClassifier::default();
        model.move_word(&classifier, WordNavigation::WordStart, true, false);
        assert_eq!(model.primary_selection().head, Position::new(0, 4));
        model.move_word_part(&classifier, true, false);
        assert_eq!(model.primary_selection().head, Position::new(0, 7));
        model.move_word_part(&classifier, true, false);
        assert_eq!(model.primary_selection().head, Position::new(0, 11));
        model.move_word(&classifier, WordNavigation::WordStart, false, true);
        assert_eq!(model.primary_selection().anchor, Position::new(0, 11));
        assert!(model.primary_selection().head < Position::new(0, 11));
    }

    #[test]
    fn smart_home_end_and_document_edges() {
        let mut model = TextModel::new("  abc\n   def");
        model.set_selection(caret(0, 4));
        model.move_to_line_edge(false, false);
        assert_eq!(model.primary_selection().head, Position::new(0, 2));
        model.move_to_line_edge(false, false);
        assert_eq!(model.primary_selection().head, Position::new(0, 0));
        model.move_to_document_edge(true, false);
        assert_eq!(model.primary_selection().head, Position::new(1, 6));
        model.move_to_document_edge(false, false);
        assert_eq!(model.primary_selection().head, Position::new(0, 0));
    }

    #[test]
    fn add_cursor_above_below_and_focus_cycle() {
        let mut model = TextModel::new("aaaa\nbb\ncccc");
        model.set_selection(caret(2, 3));
        model.insert_cursors_vertically(false);
        assert_eq!(model.selections().len(), 2);
        assert_eq!(model.selections()[1], caret(1, 2));
        assert_eq!(model.selections()[0], caret(2, 3));
        let before = model.primary_selection();
        model.focus_next_cursor(true);
        assert_ne!(model.primary_selection(), before);
        assert!(model.remove_secondary_cursors());
        assert_eq!(model.selections().len(), 1);
    }

    #[test]
    fn column_select_generates_one_selection_per_covered_line() {
        let mut model = TextModel::new("abcdef\nab\nabcdef");
        model.set_selection(caret(0, 1));
        model.column_select_horizontally(true);
        model.column_select_horizontally(true);
        model.column_select_vertically(true, 1);
        let selections = model.selections();
        assert_eq!(selections.len(), 2);
        assert_eq!(
            selections[0],
            Selection {
                anchor: Position::new(0, 1),
                head: Position::new(0, 3)
            }
        );
        assert!(model.is_column_selection());
    }

    #[test]
    fn tab_and_shift_tab_shift_selected_lines() {
        let mut model = TextModel::new("a\nb");
        model.set_selection(Selection {
            anchor: Position::new(0, 0),
            head: Position::new(1, 1),
        });
        assert!(model.indent_lines(false));
        assert_eq!(model.text(), "    a\n    b");
        assert!(model.indent_lines(true));
        assert_eq!(model.text(), "a\nb");
    }

    #[test]
    fn delete_words_and_line_ends() {
        let mut model = TextModel::new("hello world  again");
        model.set_selection(caret(0, 18));
        assert!(model.delete_word_part_left());
        assert_eq!(model.text(), "hello world  ");
        model.set_selection(caret(0, 0));
        assert!(model.delete_word_part_right());
        assert_eq!(model.text(), " world  ");
        model.set_selection(caret(0, 3));
        assert!(model.delete_all_left());
        assert_eq!(model.text(), "rld  ");
        model.set_selection(caret(0, 0));
        assert!(model.delete_all_right());
        assert_eq!(model.text(), "");
    }
}
