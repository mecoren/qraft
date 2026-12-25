//! 问题标记的模型装饰：把 `Marker`（1 基 UTF-16 行列）映射为编辑器中的
//! 0 基字符位置范围，并随编辑跟踪。
//!
//! 对应 rscode `editor/marker_decorations.rs`（markerDecorationsService.ts，Apache-2.0）。

use std::ops::Range;
use std::sync::Arc;

use crate::edit::end_of;
use crate::folding::tracked;
use crate::markers::{DEPRECATED, HINT, Marker, UNNECESSARY};
use crate::selection::Position;

/// `MarkerDecorations.MAX_MARKER_DECORATIONS_LIMIT`。
pub const MAX_MARKER_DECORATIONS: usize = 5000;

/// 一条标记及其在模型中跟踪的范围（0 基字符位置）。
#[derive(Clone, Debug, PartialEq)]
pub struct MarkerDecoration {
    pub marker: Arc<Marker>,
    pub start: Position,
    pub end: Position,
}

/// `MarkerDecorations.update`：按 `Arc` 身份比较标记，仍存在的保留已跟踪范围，
/// 新增的按 `decoration_range` 生成；超过上限时截断。返回是否有变化。
pub fn update_markers(
    existing: &mut Vec<MarkerDecoration>,
    markers: &[Arc<Marker>],
    lines: &[String],
    word_at: &dyn Fn(Position) -> Option<Range<usize>>,
) -> bool {
    let before = existing.len();
    existing.retain(|decoration| {
        markers
            .iter()
            .any(|marker| Arc::ptr_eq(marker, &decoration.marker))
    });
    let removed = before != existing.len();
    let mut added = false;
    for marker in markers {
        if existing
            .iter()
            .any(|decoration| Arc::ptr_eq(&decoration.marker, marker))
        {
            continue;
        }
        let (start, end) = decoration_range(lines, marker, word_at);
        existing.push(MarkerDecoration {
            marker: marker.clone(),
            start,
            end,
        });
        added = true;
    }
    existing.truncate(MAX_MARKER_DECORATIONS);
    removed || added
}

/// `TrackedRangeStickiness.NeverGrowsWhenTypingAtEdges`：`start..end` 被替换为
/// 结束于 `text` 末尾的文本后，标记范围的新位置。
pub fn track_markers(
    decorations: &mut [MarkerDecoration],
    start: Position,
    end: Position,
    text: &str,
) {
    let new_end = end_of(start, text);
    for decoration in decorations {
        decoration.start = tracked(decoration.start, start, end, new_end, false);
        decoration.end = tracked(decoration.end, start, end, new_end, true).max(decoration.start);
    }
}

/// `_createDecorationRange`：hint 未带 tag 时首行宽 2 列；空范围扩展到所在单词
/// （除非位于行尾/行尾空白）；整行（endColumn 为 `Number.MAX_VALUE`）从首个
/// 非空白字符开始。
#[must_use]
pub fn decoration_range(
    lines: &[String],
    marker: &Marker,
    word_at: &dyn Fn(Position) -> Option<Range<usize>>,
) -> (Position, Position) {
    let (mut end_line, mut end_column) = (marker.end_line, marker.end_column);
    if marker.severity == HINT && !marker.has_tag(UNNECESSARY) && !marker.has_tag(DEPRECATED) {
        (end_line, end_column) = (marker.start_line, marker.start_column + 2);
    }
    let start = validate(lines, marker.start_line, marker.start_column);
    let end = validate(lines, end_line, end_column).max(start);
    let Some(line) = lines.get(start.line) else {
        return (start, end);
    };
    if start == end {
        let chars: Vec<char> = line.chars().collect();
        let last_non_whitespace = chars
            .iter()
            .rposition(|c| *c != ' ' && *c != '\t')
            .map_or(chars.len(), |index| index + 1);
        if last_non_whitespace == 0 || end.column >= last_non_whitespace {
            return (start, end);
        }
        return match word_at(start) {
            Some(word) => (
                Position::new(start.line, word.start),
                Position::new(start.line, word.end),
            ),
            None => (start, end),
        };
    }
    let first_line = marker.start_line.max(1) - 1;
    if marker.end_column == usize::MAX
        && marker.start_column == 1
        && start.line == end.line
        && first_line == start.line
    {
        let first_non_whitespace = line
            .chars()
            .position(|c| c != ' ' && c != '\t')
            .unwrap_or(0);
        if first_non_whitespace < end.column {
            return (Position::new(start.line, first_non_whitespace), end);
        }
    }
    (start, end)
}

/// `validatePosition`：1 基行与 UTF-16 列校验到模型内。
#[must_use]
pub fn validate(lines: &[String], line: usize, column: usize) -> Position {
    if lines.is_empty() {
        return Position::default();
    }
    if line > lines.len() {
        let last = lines.len() - 1;
        return Position::new(last, lines[last].chars().count());
    }
    let line = line.max(1) - 1;
    Position::new(line, char_column(&lines[line], column.max(1) - 1))
}

/// UTF-16 列到字符列。
fn char_column(line: &str, column: usize) -> usize {
    let mut units = 0usize;
    for (index, ch) in line.chars().enumerate() {
        if units >= column {
            return index;
        }
        units += ch.len_utf16();
    }
    line.chars().count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::TextDocument;
    use crate::markers::{ERROR, UNNECESSARY};
    use serde_json::json;

    fn marker(severity: u8, range: [usize; 4], tags: &[u8]) -> Arc<Marker> {
        let [start_line, start_column, end_line, end_column] = range;
        let data = json!({
            "severity": severity,
            "message": "m",
            "startLineNumber": start_line,
            "startColumn": start_column,
            "endLineNumber": end_line,
            "endColumn": end_column,
            "tags": tags,
        });
        Arc::new(Marker::new("o", "file:///a", &data).expect("valid marker"))
    }

    fn range(lines: &[&str], marker: &Marker) -> ((usize, usize), (usize, usize)) {
        let owned: Vec<String> = lines.iter().map(|line| (*line).to_string()).collect();
        let document = TextDocument::from_text(&owned.join("\n"));
        let word_at = |position: Position| document.word_at(position);
        let (start, end) = decoration_range(&owned, marker, &word_at);
        ((start.line, start.column), (end.line, end.column))
    }

    #[test]
    fn a_hint_is_two_columns_on_its_first_line() {
        let hint = marker(HINT, [1, 3, 2, 4], &[]);
        assert_eq!(range(&["let value = 1;", "x"], &hint), ((0, 2), (0, 4)));
        let unnecessary = marker(HINT, [1, 3, 2, 2], &[UNNECESSARY]);
        assert_eq!(
            range(&["let value = 1;", "x"], &unnecessary),
            ((0, 2), (1, 1))
        );
    }

    #[test]
    fn an_empty_range_grows_to_the_word_unless_at_the_line_end() {
        let lines = ["let value = 1;  "];
        assert_eq!(
            range(&lines, &marker(ERROR, [1, 7, 1, 7], &[])),
            ((0, 4), (0, 9))
        );
        assert_eq!(
            range(&lines, &marker(ERROR, [1, 14, 1, 14], &[])),
            ((0, 12), (0, 13))
        );
        assert_eq!(
            range(&lines, &marker(ERROR, [1, 15, 1, 15], &[])),
            ((0, 14), (0, 14))
        );
        assert_eq!(
            range(&[""], &marker(ERROR, [1, 1, 1, 1], &[])),
            ((0, 0), (0, 0))
        );
    }

    #[test]
    fn a_whole_line_marker_starts_at_the_first_non_whitespace() {
        let data = json!({ "severity": ERROR, "message": "m", "startLineNumber": 1, "startColumn": 1, "endLineNumber": 1, "endColumn": f64::MAX });
        let whole_line = Marker::new("o", "file:///a", &data).expect("valid marker");
        assert_eq!(range(&["    return;"], &whole_line), ((0, 4), (0, 11)));
    }

    #[test]
    fn utf16_columns_and_lines_past_the_end_are_validated() {
        assert_eq!(
            range(&["a😀b"], &marker(ERROR, [1, 4, 1, 5], &[])),
            ((0, 2), (0, 3))
        );
        assert_eq!(
            range(&["ab"], &marker(ERROR, [1, 1, 9, 1], &[])),
            ((0, 0), (0, 2))
        );
    }

    #[test]
    fn markers_update_by_identity_and_track_edits() {
        let lines = vec!["let value = 1;".to_string()];
        let document = TextDocument::from_text(&lines[0]);
        let word_at = |position: Position| document.word_at(position);
        let first = marker(ERROR, [1, 5, 1, 10], &[]);
        let mut decorations = Vec::new();
        assert!(update_markers(
            &mut decorations,
            std::slice::from_ref(&first),
            &lines,
            &word_at
        ));
        assert_eq!(
            (decorations[0].start, decorations[0].end),
            (Position::new(0, 4), Position::new(0, 9))
        );
        assert!(!update_markers(
            &mut decorations,
            std::slice::from_ref(&first),
            &lines,
            &word_at
        ));
        track_markers(
            &mut decorations,
            Position::new(0, 0),
            Position::new(0, 0),
            "// ",
        );
        assert_eq!(decorations[0].start, Position::new(0, 7));
        assert_eq!(decorations[0].end, Position::new(0, 12));
        assert!(update_markers(&mut decorations, &[], &lines, &word_at));
        assert_eq!(decorations.len(), 0);
    }
}
