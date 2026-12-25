//! 片段会话：一次插入写下的所有片段占位符、按序号分组、随编辑跟踪并给出每次
//! Tab 移动后的选区。
//!
//! 对应 rscode `editor/snippet_session.rs`（snippetSession.ts `OneSnippet` /
//! `SnippetSession`，Apache-2.0）。变换表按 qraft `SnippetText::transforms`
//! 的口径以跳转点序号为键。

use std::ops::Range;

use crate::config::Indentation;
use crate::cursor::normalize_indentation;
use crate::edit::end_of;
use crate::folding::tracked;
use crate::selection::{Position, Selection};
use crate::snippet::Transform;

/// 一个占位符的范围与元信息。
#[derive(Clone, Debug)]
pub struct Placeholder {
    pub start: Position,
    pub end: Position,
    /// 最终跳转点（`$0`）。
    pub is_final: bool,
    /// 插入时带有文本：折叠后（范围相等）移动时应跳过。
    had_text: bool,
    transform: Option<Transform>,
    /// `_snippetLineLeadingWhitespace`：插入行的缩进，供变换值多行时使用。
    line_indent: String,
}

/// 同一序号在所有片段中的占位符及选项。
#[derive(Debug)]
struct Group {
    placeholders: Vec<Placeholder>,
    choice: Option<Vec<String>>,
}

/// 全部替换按从后往前写出时，各替换文本的起点。
#[must_use]
pub fn starts_after_edits(replaced: &[(Position, Position, &str)]) -> Vec<Position> {
    let mut order: Vec<usize> = (0..replaced.len()).collect();
    order.sort_by_key(|index| std::cmp::Reverse(replaced[*index].0));
    let mut starts: Vec<Position> = replaced.iter().map(|(start, _, _)| *start).collect();
    for (done, &index) in order.iter().enumerate() {
        let (start, end, text) = replaced[index];
        let new_end = end_of(start, text);
        for &later in &order[..done] {
            starts[later] = tracked(starts[later], start, end, new_end, false);
        }
    }
    starts
}

/// 片段会话状态。
#[derive(Debug)]
pub struct SnippetSession {
    groups: Vec<Group>,
    /// `_placeholderGroupsIdx`：首次移动前为空。
    current: Option<usize>,
    /// 插入时的模型替身版本；撤销回该版本即结束会话。
    pub version: u32,
}

/// 一次插入的片段：应用编辑后文本在模型中的起点、文本本身，以及相对文本的
/// 占位符与选项（字符偏移）。
pub struct Inserted<'a> {
    pub start: Position,
    pub text: &'a str,
    pub stops: &'a [(u32, Range<usize>)],
    pub choices: &'a [(u32, Vec<String>)],
    /// 变换，键为跳转点序号。
    pub transforms: &'a [(u32, Transform)],
    pub line_indent: &'a str,
}

impl SnippetSession {
    /// 由本次插入的片段建立会话。
    #[must_use]
    pub fn new(snippets: &[Inserted<'_>], version: u32) -> Self {
        Self {
            groups: groups(snippets),
            current: None,
            version,
        }
    }

    /// `merge`：当当前组的每个占位符都各获得一个嵌套占位符（顺序一致）时，
    /// 用嵌套片段替换当前组，其 `$0` 变为普通跳转点。
    pub fn merge(&mut self, nested: &[Inserted<'_>]) -> bool {
        let Some(current) = self.current else {
            return false;
        };
        let Some(group) = self.groups.get(current) else {
            return false;
        };
        if nested.len() != group.placeholders.len() {
            return false;
        }
        let nested_groups = groups(nested).into_iter().map(|group| Group {
            placeholders: group
                .placeholders
                .into_iter()
                .map(|placeholder| Placeholder {
                    is_final: false,
                    ..placeholder
                })
                .collect(),
            ..group
        });
        self.groups.splice(current..=current, nested_groups);
        true
    }

    /// 是否还有占位符。
    #[must_use]
    pub fn has_placeholder(&self) -> bool {
        !self.groups.is_empty()
    }

    /// `move` 第一步：离开当前组时，带变换的占位符给出替换编辑（多行按插入行缩进）。
    #[must_use]
    pub fn transform_edits(
        &self,
        lines: &[String],
        indentation: Indentation,
    ) -> Vec<(Position, Position, String)> {
        let Some(current) = self.current else {
            return Vec::new();
        };
        let Some(group) = self.groups.get(current) else {
            return Vec::new();
        };
        let mut edits = Vec::new();
        for placeholder in &group.placeholders {
            let Some(transform) = &placeholder.transform else {
                continue;
            };
            let value = transform.resolve(&text_between_lines(
                lines,
                placeholder.start,
                placeholder.end,
            ));
            let normalized = value.replace("\r\n", "\n").replace('\r', "\n");
            let mut value_lines = normalized.split('\n');
            let mut text = value_lines.next().unwrap_or_default().to_owned();
            for line in value_lines {
                text.push('\n');
                text.push_str(&normalize_indentation(
                    &format!("{}{line}", placeholder.line_indent),
                    indentation,
                ));
            }
            edits.push((placeholder.start, placeholder.end, text));
        }
        edits
    }

    /// 移动到下一个 / 上一个跳转点；返回该组占位符对应的选区。
    pub fn move_to(&mut self, forward: bool) -> Vec<Selection> {
        let can_move = match (forward, self.current) {
            (true, current) => current.is_none_or(|current| current + 1 < self.groups.len()),
            (false, current) => current.is_some_and(|current| current > 0),
        };
        if !can_move {
            return self.selections();
        }
        let next = match (forward, self.current) {
            (true, None) => 0,
            (true, Some(current)) => current + 1,
            (false, Some(current)) => current - 1,
            (false, None) => return self.selections(),
        };
        self.current = Some(next);
        let collapsed = self.groups.get(next).is_some_and(|group| {
            group
                .placeholders
                .iter()
                .any(|placeholder| placeholder.had_text && placeholder.start == placeholder.end)
        });
        if collapsed && !self.is_at_last() && (forward || !self.is_at_first()) {
            return self.move_to(forward);
        }
        self.selections()
    }

    /// 当前组中每个占位符的选区（anchor 为起点、head 为终点）。
    #[must_use]
    pub fn selections(&self) -> Vec<Selection> {
        let Some(current) = self.current else {
            return Vec::new();
        };
        let Some(group) = self.groups.get(current) else {
            return Vec::new();
        };
        group
            .placeholders
            .iter()
            .map(|placeholder| Selection {
                anchor: placeholder.start,
                head: placeholder.end,
            })
            .collect()
    }

    /// 是否位于首个跳转点（或尚未移动）。
    #[must_use]
    pub fn is_at_first(&self) -> bool {
        self.current.is_none_or(|current| current == 0)
    }

    /// 是否位于最后一个跳转点。
    #[must_use]
    pub fn is_at_last(&self) -> bool {
        self.current
            .is_some_and(|current| current + 1 == self.groups.len())
    }

    /// `isSelectionWithinPlaceholders`：每个选区都落在当前组的某个占位符内。
    #[must_use]
    pub fn selections_within(&self, selections: &[Selection]) -> bool {
        let Some(current) = self.current else {
            return false;
        };
        let Some(group) = self.groups.get(current) else {
            return false;
        };
        selections.len() >= group.placeholders.len().min(1)
            && selections.iter().all(|selection| {
                group.placeholders.iter().any(|placeholder| {
                    placeholder.start <= selection.start() && selection.end() <= placeholder.end
                })
            })
    }

    /// `activeChoice`：当前组的选项及首个范围。
    #[must_use]
    pub fn active_choice(&self) -> Option<(&[String], Position, Position)> {
        let group = self.groups.get(self.current?)?;
        let placeholder = group.placeholders.first()?;
        Some((group.choice.as_deref()?, placeholder.start, placeholder.end))
    }

    /// 所有待绘制的占位符及其是否属于当前组。
    pub fn placeholders(&self) -> impl Iterator<Item = (&Placeholder, bool)> {
        self.groups
            .iter()
            .enumerate()
            .flat_map(move |(index, group)| {
                group
                    .placeholders
                    .iter()
                    .map(move |placeholder| (placeholder, Some(index) == self.current))
            })
    }

    /// 把 `start..end` 替换为 `text` 后跟踪各占位符：当前组（非最终跳转点）在两端
    /// 输入时扩张，其余与 `$0` 不扩张。
    pub fn track(&mut self, start: Position, end: Position, text: &str) {
        let new_end = end_of(start, text);
        for (index, group) in self.groups.iter_mut().enumerate() {
            let grows = Some(index) == self.current;
            for placeholder in &mut group.placeholders {
                let grows = grows && !placeholder.is_final;
                placeholder.start = tracked(placeholder.start, start, end, new_end, grows);
                placeholder.end =
                    tracked(placeholder.end, start, end, new_end, !grows).max(placeholder.start);
            }
        }
    }
}

/// 从行数组取 `start..end` 之间的文本，跨行以换行符连接。
fn text_between_lines(lines: &[String], start: Position, end: Position) -> String {
    if end < start || start.line >= lines.len() {
        return String::new();
    }
    let end_line = end.line.min(lines.len().saturating_sub(1));
    if start.line == end_line {
        let chars: Vec<char> = lines[start.line].chars().collect();
        let from = start.column.min(chars.len());
        let to = end.column.min(chars.len()).max(from);
        return chars[from..to].iter().collect();
    }
    let mut text = String::new();
    text.extend(lines[start.line].chars().skip(start.column));
    for line in &lines[start.line + 1..end_line] {
        text.push('\n');
        text.push_str(line);
    }
    text.push('\n');
    if let Some(last) = lines.get(end_line) {
        text.extend(last.chars().take(end.column));
    }
    text
}

/// `groupBy(placeholders, Placeholder.compareByIndex)`：序号升序，`$0` 排最后。
fn groups(snippets: &[Inserted<'_>]) -> Vec<Group> {
    let mut indexes: Vec<u32> = snippets
        .iter()
        .flat_map(|snippet| snippet.stops.iter().map(|(index, _)| *index))
        .collect();
    indexes.sort_by_key(|index| if *index == 0 { u32::MAX } else { *index });
    indexes.dedup();
    indexes
        .into_iter()
        .map(|index| {
            let mut placeholders = Vec::new();
            let mut choice = None;
            for snippet in snippets {
                let position = |chars: usize| {
                    let prefix: String = snippet.text.chars().take(chars).collect();
                    end_of(snippet.start, &prefix)
                };
                for (_, (stop_index, range)) in snippet
                    .stops
                    .iter()
                    .enumerate()
                    .filter(|(_, (stop, _))| *stop == index)
                {
                    let transform = snippet
                        .transforms
                        .iter()
                        .find(|(transformed, _)| transformed == stop_index)
                        .map(|(_, transform)| transform.clone());
                    let line_indent = snippet.line_indent.to_owned();
                    placeholders.push(Placeholder {
                        start: position(range.start),
                        end: position(range.end),
                        is_final: index == 0,
                        had_text: !range.is_empty(),
                        transform,
                        line_indent,
                    });
                }
                choice = choice.or_else(|| {
                    snippet
                        .choices
                        .iter()
                        .find(|(stop, _)| *stop == index)
                        .map(|(_, options)| options.clone())
                });
            }
            Group {
                placeholders,
                choice,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn session(text: &str, stops: &[(u32, Range<usize>)]) -> SnippetSession {
        let snippet = Inserted {
            start: Position::new(0, 0),
            text,
            stops,
            choices: &[],
            transforms: &[],
            line_indent: "",
        };
        SnippetSession::new(&[snippet], 1)
    }

    fn ranges(selections: &[Selection]) -> Vec<(usize, usize)> {
        selections
            .iter()
            .map(|selection| (selection.start().column, selection.end().column))
            .collect()
    }

    #[test]
    fn moves_go_through_the_indexes_then_the_final_tab_stop() {
        let mut session = session("a two one", &[(2, 2..5), (1, 6..9), (0, 9..9)]);
        assert_eq!(ranges(&session.move_to(true)), [(6, 9)]);
        assert!(session.is_at_first() && !session.is_at_last());
        assert_eq!(ranges(&session.move_to(true)), [(2, 5)]);
        assert_eq!(ranges(&session.move_to(false)), [(6, 9)]);
        session.move_to(true);
        assert_eq!(ranges(&session.move_to(true)), [(9, 9)]);
        assert!(session.is_at_last());
    }

    #[test]
    fn the_current_placeholder_grows_when_typing_at_its_edges() {
        let mut session = session("f(x, y)", &[(1, 2..3), (2, 5..6), (0, 7..7)]);
        session.move_to(true);
        session.track(Position::new(0, 2), Position::new(0, 3), "");
        session.track(Position::new(0, 2), Position::new(0, 2), "abc");
        assert_eq!(ranges(&session.selections()), [(2, 5)]);
        assert_eq!(ranges(&session.move_to(true)), [(7, 8)]);
        assert!(session.selections_within(&[Selection::caret(Position::new(0, 8))]));
        assert!(!session.selections_within(&[Selection::caret(Position::new(0, 1))]));
    }

    #[test]
    fn a_collapsed_placeholder_is_skipped() {
        let mut session = session("x y", &[(1, 0..1), (2, 2..3), (0, 3..3)]);
        session.move_to(true);
        session.track(Position::new(0, 2), Position::new(0, 3), "");
        assert_eq!(ranges(&session.move_to(true)), [(2, 2)]);
        assert!(session.is_at_last());
    }

    #[test]
    fn a_group_spans_every_copy() {
        let stops = [(1, 0..1), (0, 1..1)];
        let copies = [
            Inserted {
                start: Position::new(0, 0),
                text: "a",
                stops: &stops,
                choices: &[],
                transforms: &[],
                line_indent: "",
            },
            Inserted {
                start: Position::new(1, 2),
                text: "a",
                stops: &stops,
                choices: &[],
                transforms: &[],
                line_indent: "",
            },
        ];
        let mut session = SnippetSession::new(&copies, 1);
        let selections = session.move_to(true);
        assert_eq!(
            selections
                .iter()
                .map(|selection| (selection.start().line, selection.start().column))
                .collect::<Vec<_>>(),
            [(0, 0), (1, 2)]
        );
    }

    #[test]
    fn leaving_a_transformed_placeholder_gives_its_edit() {
        let snippet = crate::snippet::expand("${1/foo/bar/}$0", |_| None);
        let inserted = Inserted {
            start: Position::new(0, 0),
            text: &snippet.text,
            stops: &snippet.stops,
            choices: &[],
            transforms: &snippet.transforms,
            line_indent: "",
        };
        let mut session = SnippetSession::new(&[inserted], 1);
        session.move_to(true);
        session.track(Position::new(0, 0), Position::new(0, 0), "foo");
        let indentation = Indentation {
            tab_size: 4,
            indent_size: None,
            insert_spaces: true,
        };
        assert_eq!(
            session.transform_edits(&["foo".to_owned()], indentation),
            [(Position::new(0, 0), Position::new(0, 3), "bar".to_owned())]
        );
    }

    #[test]
    fn a_nested_snippet_takes_the_current_placeholders_place() {
        let mut session = session("( )", &[(1, 1..2), (2, 2..2), (0, 3..3)]);
        session.move_to(true);
        let stops = [(1, 0..1), (0, 2..2)];
        let nested = Inserted {
            start: Position::new(0, 1),
            text: "x;",
            stops: &stops,
            choices: &[],
            transforms: &[],
            line_indent: "",
        };
        assert!(session.merge(&[nested]));
        assert_eq!(ranges(&session.selections()), [(1, 2)]);
        assert_eq!(ranges(&session.move_to(true)), [(3, 3)]);
        assert!(
            !session
                .placeholders()
                .any(|(placeholder, current)| current && placeholder.is_final),
            "the nested $0 is an ordinary stop"
        );
        assert_eq!(ranges(&session.move_to(true)), [(2, 2)]);
    }

    #[test]
    fn starts_after_edits_shift_later_replacements() {
        let replaced = [
            (Position::new(0, 0), Position::new(0, 1), "x"),
            (Position::new(0, 1), Position::new(0, 2), "yz"),
        ];
        let starts = starts_after_edits(&replaced);
        assert_eq!(starts[0], Position::new(0, 0));
        assert_eq!(starts[1], Position::new(0, 1));
    }
}
