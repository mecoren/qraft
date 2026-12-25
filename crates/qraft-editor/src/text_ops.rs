//! 行列编辑操作：移动/复制/删除/合并行、按词删除与大小写转换。
//!
//! 行为参考 rscode `editor/lines_operations.rs` 与 `editor/word_operations.rs`，
//! 以 [`TextModel`] 的批量替换与撤销栈实现，可在多光标下工作。

use crate::document::TextDocument;
use crate::edit::{Replace, TextModel};
use crate::selection::{Position, Selection};
use crate::word_operations::{self, WordClassifier, WordNavigation};

/// 大小写/命名风格转换（对齐 rscode `linesOperations` 的 CaseTransform 子集）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CaseTransform {
    Upper,
    Lower,
    Title,
    Snake,
    Camel,
    Pascal,
    Kebab,
}

impl TextModel {
    /// 把选中行（没有选中内容时为光标所在行）整体上移或下移一行。
    /// 已是首行/末行时返回 `false`。
    pub fn move_lines(&mut self, down: bool) -> bool {
        let spans = merged_line_spans(self.document(), self.selections());
        let Some((first, last)) = spans.first().copied() else {
            return false;
        };
        let line_count = self.document().line_count();
        let block: Vec<String> = self.document().lines()[first..=last].to_vec();
        let block_text = block.join("\n");
        let mut selections = self.selections().to_vec();
        if down {
            if last + 1 >= line_count {
                return false;
            }
            let next = self.document().line(last + 1).to_string();
            let replacement = format!("{next}\n{block_text}");
            let start = Position::new(first, 0);
            let end = Position::new(last + 1, self.document().line_len(last + 1));
            for selection in &mut selections {
                selection.anchor.line = (selection.anchor.line + 1).min(line_count - 1);
                selection.head.line = (selection.head.line + 1).min(line_count - 1);
            }
            self.apply_edits_selecting(vec![Replace::new(start, end, replacement)], selections);
        } else {
            if first == 0 {
                return false;
            }
            let previous = self.document().line(first - 1).to_string();
            let replacement = format!("{block_text}\n{previous}");
            let start = Position::new(first - 1, 0);
            let end = Position::new(last, self.document().line_len(last));
            for selection in &mut selections {
                selection.anchor.line = selection.anchor.line.saturating_sub(1);
                selection.head.line = selection.head.line.saturating_sub(1);
            }
            self.apply_edits_selecting(vec![Replace::new(start, end, replacement)], selections);
        }
        true
    }

    /// 在文档末尾补一个行尾符；选区保持不变。
    pub fn insert_final_new_line(&mut self) -> bool {
        let last = self.document.line_count().saturating_sub(1);
        let end = Position::new(last, self.document.line_len(last));
        let eol = self.document.eol.as_str().to_string();
        let selections = self.selections.clone();
        let applied = self.apply_edits_selecting(vec![Replace::new(end, end, eol)], selections);
        !applied.is_empty()
    }

    /// 向下复制选中行（没有选中内容时复制当前行），选区落到新副本并返回 `true`。
    pub fn duplicate_lines(&mut self) -> bool {
        let spans = merged_line_spans(self.document(), self.selections());
        let Some((first, last)) = spans.first().copied() else {
            return false;
        };
        let block: Vec<String> = self.document().lines()[first..=last].to_vec();
        let block_text = block.join("\n");
        let line_count = self.document().line_len(last);
        let start = Position::new(last, line_count);
        let insert = format!("\n{block_text}");
        let mut selections = self.selections().to_vec();
        let shift = last - first + 1;
        for selection in &mut selections {
            selection.anchor.line += shift;
            selection.head.line += shift;
        }
        self.apply_edits_selecting(vec![Replace::new(start, start, insert)], selections);
        true
    }

    /// 删除选中行（没有选中内容时删除光标所在行），返回是否发生变更。
    pub fn delete_lines(&mut self) -> bool {
        crate::line_ops::delete_lines_multi(self)
    }

    /// 把当前行与下一行合并（去掉换行，按需保留一个空格）。
    pub fn join_lines(&mut self) -> bool {
        let Some(selection) = self.selections().first().copied() else {
            return false;
        };
        let line = selection.end().line;
        let line_count = self.document().line_count();
        if line + 1 >= line_count {
            return false;
        }
        let next = self.document().line(line + 1).to_string();
        let current = self.document().line(line).to_string();
        let trimmed_next = next.trim_start();
        let leading = next.chars().count() - trimmed_next.chars().count();
        let separator = if trimmed_next.is_empty()
            || current.ends_with([' ', '\t'])
            || current.ends_with('(')
            || current.ends_with('[')
            || current.ends_with('{')
            || trimmed_next.starts_with([')', ']', '}', ',', ';'])
        {
            ""
        } else {
            " "
        };
        let start = Position::new(line, current.chars().count());
        let end = Position::new(line + 1, leading);
        self.apply_edits_selecting(
            vec![Replace::new(start, end, separator.to_string())],
            vec![Selection::caret(Position::new(
                line,
                current.chars().count() + separator.len(),
            ))],
        );
        true
    }

    /// 按词删除光标左侧内容（Ctrl+Backspace）；多光标各自生效。
    pub fn delete_word_left(&mut self) -> bool {
        let classifier = WordClassifier::default();
        let ranges: Vec<(Position, Position)> = {
            let document = self.document();
            self.selections()
                .iter()
                .filter_map(|selection| {
                    word_operations::delete_word_left_range(
                        &classifier,
                        &document.lines,
                        *selection,
                        WordNavigation::WordStart,
                        true,
                    )
                })
                .collect()
        };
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

    /// 按词删除光标右侧内容（Ctrl+Delete）。
    pub fn delete_word_right(&mut self) -> bool {
        let classifier = WordClassifier::default();
        let ranges: Vec<(Position, Position)> = {
            let document = self.document();
            self.selections()
                .iter()
                .filter_map(|selection| {
                    word_operations::delete_word_right_range(
                        &classifier,
                        &document.lines,
                        *selection,
                        WordNavigation::WordEnd,
                        true,
                    )
                })
                .collect()
        };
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

    /// 对选区应用大小写/命名风格转换；空选区转换光标所在词（对齐上游 `AbstractCaseAction`）。
    pub fn transform_case(&mut self, transform: CaseTransform) -> bool {
        let document = self.document();
        let classifier = WordClassifier::default();
        let mut edits: Vec<Replace> = Vec::new();
        for selection in self.selections() {
            let (start, end) = if selection.is_empty() {
                let Some(range) = word_operations::word_at_position(
                    &classifier,
                    document.line(selection.head.line),
                    selection.head.column,
                ) else {
                    continue;
                };
                (
                    Position::new(selection.head.line, range.start),
                    Position::new(selection.head.line, range.end),
                )
            } else {
                (selection.start(), selection.end())
            };
            let text = text_between(document, start, end);
            let transformed = transform_text(&text, transform);
            if transformed != text {
                edits.push(Replace::new(start, end, transformed));
            }
        }
        if edits.is_empty() {
            return false;
        }
        edits.sort_by_key(|edit| (edit.start, edit.end));
        self.apply_edits(edits);
        true
    }

    /// 把每个光标/选区扩展到整行（含行尾）。
    pub fn select_lines(&mut self) {
        let selections: Vec<Selection> = self
            .selections()
            .iter()
            .map(|selection| {
                let start_line = selection.start().line;
                let end = selection.end();
                let end_line = if end.column == 0 && end.line > start_line {
                    end.line - 1
                } else {
                    end.line
                };
                let line_len = self.document().line_len(end_line);
                Selection {
                    anchor: Position::new(start_line, 0),
                    head: Position::new(end_line, line_len),
                }
            })
            .collect();
        self.set_selections(selections);
    }
}

/// 选区覆盖的行区间（合并重叠与相邻，0 基闭区间）。
fn merged_line_spans(document: &TextDocument, selections: &[Selection]) -> Vec<(usize, usize)> {
    let last_line = document.line_count().saturating_sub(1);
    let mut spans: Vec<(usize, usize)> = selections
        .iter()
        .map(|selection| {
            let start = selection.start().line.min(last_line);
            let end_pos = selection.end();
            let end = if end_pos.column == 0 && end_pos.line > start {
                end_pos.line - 1
            } else {
                end_pos.line
            };
            (start, end.min(last_line).max(start))
        })
        .collect();
    spans.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (start, end) in spans {
        if let Some(last) = merged.last_mut()
            && start <= last.1 + 1
        {
            last.1 = last.1.max(end);
            continue;
        }
        merged.push((start, end));
    }
    merged
}

fn text_between(document: &TextDocument, start: Position, end: Position) -> String {
    let mut out = String::new();
    for line in start.line..=end.line.min(document.line_count().saturating_sub(1)) {
        let text = document.line(line);
        if line == start.line && line == end.line {
            let chars: Vec<char> = text.chars().collect();
            let a = start.column.min(chars.len());
            let b = end.column.min(chars.len()).max(a);
            out.extend(&chars[a..b]);
            break;
        }
        if line == start.line {
            let chars: Vec<char> = text.chars().collect();
            out.extend(&chars[start.column.min(chars.len())..]);
            out.push('\n');
        } else if line == end.line {
            let chars: Vec<char> = text.chars().collect();
            out.extend(&chars[..end.column.min(chars.len())]);
        } else {
            out.push_str(text);
            out.push('\n');
        }
    }
    out
}

/// 光标左侧一次按词删除的起点。
#[must_use]
pub fn word_delete_left(document: &TextDocument, position: Position) -> Position {
    let classifier = WordClassifier::default();
    word_operations::delete_word_left_range(
        &classifier,
        &document.lines,
        Selection::caret(position),
        WordNavigation::WordStart,
        true,
    )
    .map_or(position, |(start, _)| start)
}

/// 光标右侧一次按词删除的终点。
#[must_use]
pub fn word_delete_right(document: &TextDocument, position: Position) -> Position {
    let classifier = WordClassifier::default();
    word_operations::delete_word_right_range(
        &classifier,
        &document.lines,
        Selection::caret(position),
        WordNavigation::WordEnd,
        true,
    )
    .map_or(position, |(_, end)| end)
}

/// 应用大小写/命名转换（对齐 rscode `lines_operations.rs` 的 `modify_case`）。
#[must_use]
#[allow(clippy::expect_used, clippy::missing_panics_doc)]
pub fn transform_text(text: &str, transform: CaseTransform) -> String {
    use std::sync::LazyLock;
    static TITLE_BOUNDARY: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"(?m)(^|[^\p{L}\p{N}']|((^|\P{L})'))\p{L}").expect("valid")
    });
    static CASE_BOUNDARY: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(\p{Ll})(\p{Lu})").expect("valid"));
    static SNAKE_SINGLE_LETTERS: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(\p{Lu}|\p{N})(\p{Lu})(\p{Ll})").expect("valid"));
    static KEBAB_SINGLE_LETTERS: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(\p{Lu}|\p{N})(\p{Lu}\p{Ll})").expect("valid"));
    static UNDERSCORE_BOUNDARY: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(\S)(_)(\S)").expect("valid"));
    static SINGLE_LINE_WORD_BOUNDARY: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"[_\s-]+").expect("valid"));
    static MULTI_LINE_WORD_BOUNDARY: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"[_-]+").expect("valid"));
    static VALID_WORD_START: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?m)^(\p{Lu}[^\p{Lu}])").expect("valid"));
    static PASCAL_WORD_BOUNDARY: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"[_ \t-]").expect("valid"));
    static UPPER_CASE_WORD: LazyLock<regex::Regex> =
        LazyLock::new(|| regex::Regex::new(r"(?m)^\p{Lu}+$").expect("valid"));
    match transform {
        CaseTransform::Upper => text.to_uppercase(),
        CaseTransform::Lower => text.to_lowercase(),
        CaseTransform::Title => TITLE_BOUNDARY
            .replace_all(&text.to_lowercase(), |captures: &regex::Captures| {
                captures[0].to_uppercase()
            })
            .into_owned(),
        CaseTransform::Snake => {
            let text = CASE_BOUNDARY.replace_all(text, "${1}_${2}");
            SNAKE_SINGLE_LETTERS
                .replace_all(&text, "${1}_${2}${3}")
                .to_lowercase()
        }
        CaseTransform::Camel => {
            let boundary = if text.contains(['\r', '\n']) {
                &MULTI_LINE_WORD_BOUNDARY
            } else {
                &SINGLE_LINE_WORD_BOUNDARY
            };
            let mut words = boundary.split(text);
            let first = words.next().expect("split gives a first piece");
            let mut camel = VALID_WORD_START
                .replace_all(first, |captures: &regex::Captures| {
                    captures[0].to_lowercase()
                })
                .into_owned();
            for word in words {
                camel.push_str(&upper_first(word));
            }
            camel
        }
        CaseTransform::Pascal => {
            let mut pascal = String::new();
            for piece in text.split_inclusive('.') {
                for word in PASCAL_WORD_BOUNDARY.split(piece) {
                    let normalized = upper_first(word);
                    let all_caps =
                        normalized.chars().count() > 1 && UPPER_CASE_WORD.is_match(&normalized);
                    if all_caps {
                        let mut chars = normalized.chars();
                        if let Some(first) = chars.next() {
                            pascal.push(first);
                            pascal.push_str(&chars.as_str().to_lowercase());
                        }
                    } else {
                        pascal.push_str(&normalized);
                    }
                }
            }
            pascal
        }
        CaseTransform::Kebab => {
            let text = UNDERSCORE_BOUNDARY.replace_all(text, "${1}-${3}");
            let text = CASE_BOUNDARY.replace_all(&text, "${1}-${2}");
            KEBAB_SINGLE_LETTERS
                .replace_all(&text, "${1}-${2}")
                .to_lowercase()
        }
    }
}

fn upper_first(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[allow(unused_imports)]
    use crate::selection::{move_left, move_right};

    fn model(text: &str) -> TextModel {
        TextModel::new(text)
    }

    #[test]
    fn moves_and_duplicates_lines_with_selection() {
        let mut m = model("a\nb\nc");
        m.set_selection(Selection::caret(Position::new(1, 0)));
        assert!(m.move_lines(false));
        assert_eq!(m.text(), "b\na\nc");
        assert_eq!(m.primary_selection().head.line, 0);
        assert!(m.move_lines(true));
        assert_eq!(m.text(), "a\nb\nc");
        assert_eq!(m.primary_selection().head.line, 1);
        assert!(m.duplicate_lines());
        assert_eq!(m.text(), "a\nb\nb\nc");
        assert_eq!(m.primary_selection().head.line, 2);
    }

    #[test]
    fn move_lines_stops_at_edges() {
        let mut m = model("a\nb");
        m.set_selection(Selection::caret(Position::new(0, 0)));
        assert!(!m.move_lines(false));
        m.set_selection(Selection::caret(Position::new(1, 0)));
        assert!(!m.move_lines(true));
    }

    #[test]
    fn deletes_and_joins_lines() {
        let mut m = model("one\ntwo\nthree");
        m.set_selection(Selection::caret(Position::new(1, 0)));
        assert!(m.delete_lines());
        assert_eq!(m.text(), "one\nthree");
        m.set_selection(Selection::caret(Position::new(0, 0)));
        assert!(m.join_lines());
        assert_eq!(m.text(), "one three");
    }

    #[test]
    fn word_delete_removes_previous_word() {
        let mut m = model("hello world");
        m.set_selection(Selection::caret(Position::new(0, 11)));
        assert!(m.delete_word_left());
        assert_eq!(m.text(), "hello ");
        m.set_selection(Selection::caret(Position::new(0, 0)));
        assert!(m.delete_word_right());
        assert_eq!(m.text(), " ");
    }

    #[test]
    fn transforms_case_and_identifiers() {
        let mut m = model("hello world");
        m.set_selection(Selection {
            anchor: Position::new(0, 0),
            head: Position::new(0, 11),
        });
        assert!(m.transform_case(CaseTransform::Pascal));
        assert_eq!(m.text(), "HelloWorld");
        assert_eq!(
            transform_text("helloWorld", CaseTransform::Snake),
            "hello_world"
        );
        assert_eq!(
            transform_text("helloWorld", CaseTransform::Kebab),
            "hello-world"
        );
        assert_eq!(
            transform_text("hello_world", CaseTransform::Camel),
            "helloWorld"
        );
    }

    #[test]
    fn typing_coalesces_until_undo() {
        let mut m = model("");
        m.insert("a");
        m.insert("b");
        m.insert("c");
        assert_eq!(m.text(), "abc");
        assert!(m.undo());
        assert_eq!(m.text(), "");
        assert!(m.redo());
        assert_eq!(m.text(), "abc");
    }

    #[test]
    fn folding_generation_only_changes_for_structure_edits() {
        let mut m = model(
            "fn a() {
    x
}",
        );
        let generation = m.folding_generation();
        m.set_selection(Selection::caret(Position::new(1, 5)));
        m.insert("y");
        assert_eq!(m.folding_generation(), generation);
        m.insert(
            "
    z",
        );
        assert_ne!(m.folding_generation(), generation);
    }

    #[test]
    fn edit_reports_first_changed_line() {
        let mut m = model("a\nb\nc");
        m.set_selection(Selection::caret(Position::new(2, 0)));
        m.insert("x");
        assert_eq!(m.last_edit_line(), 2);
    }
}
