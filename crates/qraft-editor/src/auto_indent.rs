//! 自动缩进：回车缩进、重新缩进与粘贴缩进（对齐 `auto_indent.rs` 的核心行为）。

use crate::config::{Indentation, IndentationRules, LanguageConfig};
use crate::cursor;
use crate::edit::{Replace, TextModel};
use crate::selection::{Position, Selection};

/// `EditorAutoIndentStrategy`，按上游顺序比较。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strategy {
    None,
    Keep,
    Brackets,
    Advanced,
    #[default]
    Full,
}

impl Strategy {
    #[must_use]
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("none") => Self::None,
            Some("keep") => Self::Keep,
            Some("brackets") => Self::Brackets,
            Some("advanced") => Self::Advanced,
            _ => Self::Full,
        }
    }
}

/// 一次回车动作的缩进类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndentAction {
    None,
    Indent,
    IndentOutdent,
    Outdent,
}

/// `CompleteEnterAction`：动作、追加文本、移除字符数与保留缩进。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompleteEnterAction {
    pub indent: IndentAction,
    pub append_text: String,
    pub remove_text: usize,
    pub indentation: String,
}

fn leading_whitespace(line: &str) -> &str {
    let end = line
        .find(|c: char| c != ' ' && c != '\t')
        .unwrap_or(line.len());
    &line[..end]
}

fn regex_matches(pattern: Option<&String>, text: &str) -> bool {
    pattern
        .is_some_and(|pattern| regex::Regex::new(pattern).is_ok_and(|regex| regex.is_match(text)))
}

fn dedent_one(indent: &str, indentation: Indentation) -> String {
    let visible =
        cursor::visible_column_from_column(indent, indent.chars().count(), indentation.tab_size);
    cursor::shifted_indent(visible, indentation, true)
}

fn opener_increases(text: &str, strategy: Strategy, rules: &IndentationRules) -> bool {
    if strategy == Strategy::None || strategy == Strategy::Keep {
        return false;
    }
    let trimmed = text.trim_end();
    let bracket = trimmed
        .chars()
        .last()
        .is_some_and(|ch| matches!(ch, '{' | '[' | '('));
    let advanced = strategy >= Strategy::Advanced
        && (regex_matches(rules.increase_pattern.as_ref(), trimmed)
            || regex_matches(rules.indent_next_line_pattern.as_ref(), text));
    bracket || advanced
}

fn closer_decreases(text: &str, strategy: Strategy, rules: &IndentationRules) -> bool {
    if strategy == Strategy::None || strategy == Strategy::Keep {
        return false;
    }
    let trimmed = text.trim_start();
    let bracket = trimmed
        .chars()
        .next()
        .is_some_and(|ch| matches!(ch, '}' | ']' | ')'));
    let advanced =
        strategy >= Strategy::Advanced && regex_matches(rules.decrease_pattern.as_ref(), trimmed);
    bracket || advanced
}

fn line_indent_for(
    line: &str,
    prefix: &str,
    suffix: &str,
    language: &LanguageConfig,
    indentation: Indentation,
    strategy: Strategy,
) -> String {
    if strategy == Strategy::None {
        return String::new();
    }
    let base = leading_whitespace(line).to_string();
    if strategy == Strategy::Keep {
        return base;
    }
    let mut indent = base;
    let increase = opener_increases(prefix, strategy, &language.indentation);
    let decrease = closer_decreases(suffix, strategy, &language.indentation);
    if increase {
        indent.push_str(&indentation.unit());
    }
    if decrease {
        indent = dedent_one(&indent, indentation);
    }
    indent
}

impl TextModel {
    /// 回车：按语言规则自动缩进；光标位于成对括号之间时展开为三行。
    pub fn insert_newline_auto(&mut self, strategy: Strategy) -> bool {
        if self.selections.is_empty() {
            return false;
        }
        let language = self.document().language.clone();
        let indentation = self.document().indentation;
        let unit = indentation.unit();

        if self.selections.len() == 1 {
            let selection = self.primary_selection();
            let (start, end) = (selection.start(), selection.end());
            if start.line == end.line {
                let line = self.document.line(start.line).to_string();
                let chars: Vec<char> = line.chars().collect();
                let prefix: String = chars[..start.column.min(chars.len())].iter().collect();
                let suffix: String = chars[end.column.min(chars.len())..].iter().collect();
                let open = prefix.trim_end().chars().last();
                let close = suffix.chars().next();
                let is_pair = open.zip(close).is_some_and(|(open, close)| {
                    language
                        .bracket_pairs
                        .iter()
                        .any(|pair| pair.open.chars().eq([open]) && pair.close.chars().eq([close]))
                });
                if is_pair && strategy >= Strategy::Brackets {
                    let base = leading_whitespace(&line).to_string();
                    let inner = format!("{base}{unit}");
                    let inserted = format!("\n{inner}\n{base}");
                    let caret = Position::new(start.line + 1, inner.chars().count());
                    self.apply_edits_selecting(
                        vec![Replace::new(start, end, inserted)],
                        vec![Selection::caret(caret)],
                    );
                    return true;
                }
            }
        }

        let mut texts = Vec::with_capacity(self.selections.len());
        for selection in self.selections.clone() {
            let (start, end) = (selection.start(), selection.end());
            let start_line = self.document.line(start.line).to_string();
            let end_line = self.document.line(end.line).to_string();
            let start_chars: Vec<char> = start_line.chars().collect();
            let end_chars: Vec<char> = end_line.chars().collect();
            let prefix: String = start_chars[..start.column.min(start_chars.len())]
                .iter()
                .collect();
            let suffix: String = end_chars[end.column.min(end_chars.len())..]
                .iter()
                .collect();
            let indent = line_indent_for(
                &start_line,
                &prefix,
                &suffix,
                &language,
                indentation,
                strategy,
            );
            texts.push(format!("\n{indent}"));
        }
        self.insert_per_selection(&texts)
    }

    /// 计算某一行应有的缩进并重排 `start_line..=end_line`。
    pub fn reindent_lines(
        &mut self,
        start_line: usize,
        end_line: usize,
        strategy: Strategy,
    ) -> bool {
        if strategy == Strategy::None {
            return false;
        }
        let language = self.document().language.clone();
        let indentation = self.document().indentation;
        let lines = self.document().lines.clone();
        let end_line = end_line.min(lines.len().saturating_sub(1));
        let mut edits = Vec::new();
        for line in start_line..=end_line {
            if lines[line].trim().is_empty() {
                continue;
            }
            let desired = if line == 0 || strategy == Strategy::Keep {
                if line == 0 {
                    String::new()
                } else {
                    leading_whitespace(&lines[line]).to_string()
                }
            } else {
                let previous = (0..line)
                    .rev()
                    .find(|&above| !lines[above].trim().is_empty());
                let Some(previous) = previous else {
                    continue;
                };
                let prev_indent = leading_whitespace(&lines[previous]).to_string();
                let mut indent =
                    if opener_increases(&lines[previous], strategy, &language.indentation) {
                        format!("{prev_indent}{}", indentation.unit())
                    } else {
                        prev_indent
                    };
                if closer_decreases(&lines[line], strategy, &language.indentation) {
                    indent = dedent_one(&indent, indentation);
                }
                indent
            };
            let current = leading_whitespace(&lines[line]);
            if current != desired {
                edits.push(Replace::new(
                    Position::new(line, 0),
                    Position::new(line, current.chars().count()),
                    desired,
                ));
            }
        }
        if edits.is_empty() {
            return false;
        }
        self.apply_edits_tracked(edits);
        true
    }

    /// `reindentLines` / `reindentSelectedLines`：重排选区覆盖的行。
    pub fn reindent_selected_lines(&mut self, strategy: Strategy) -> bool {
        let mut lines: Vec<usize> = self
            .selections
            .iter()
            .flat_map(|selection| cursor::shift_lines(*selection))
            .collect();
        if lines.is_empty() {
            return false;
        }
        lines.sort_unstable();
        lines.dedup();
        let (first, last) = (lines[0], lines[lines.len() - 1]);
        self.reindent_lines(first, last, strategy)
    }

    /// 给即将输入的闭括号做电击缩进（当前行只有空白也不影响重排）。
    pub fn dedent_current_line(&mut self) -> bool {
        let indentation = self.document().indentation;
        let lines = self.document().lines.clone();
        let mut edits = Vec::new();
        let mut seen = Vec::new();
        for selection in &self.selections {
            let line = selection.head.line.min(lines.len().saturating_sub(1));
            if seen.contains(&line) {
                continue;
            }
            seen.push(line);
            let current = leading_whitespace(&lines[line]).to_string();
            if current.is_empty() {
                continue;
            }
            let desired = dedent_one(&current, indentation);
            if desired != current {
                edits.push(Replace::new(
                    Position::new(line, 0),
                    Position::new(line, current.chars().count()),
                    desired,
                ));
            }
        }
        if edits.is_empty() {
            return false;
        }
        self.apply_edits_tracked(edits);
        true
    }

    /// 粘贴文本：多行时按目标行缩进重排后续行（`autoIndentOnPaste`）。
    pub fn paste_with_auto_indent(&mut self, text: &str, strategy: Strategy) -> bool {
        if self.selections.is_empty() {
            return false;
        }
        let normalized = text.replace("\r\n", "\n").replace('\r', "\n");
        let mut texts = Vec::with_capacity(self.selections.len());
        for selection in &self.selections {
            let adjusted = if strategy >= Strategy::Advanced && normalized.contains('\n') {
                let line = self.document().line(selection.start().line).to_string();
                let target_base = leading_whitespace(&line).to_string();
                let source_lines: Vec<&str> = normalized.split('\n').collect();
                let source_base = source_lines
                    .iter()
                    .find(|line| !line.trim().is_empty())
                    .map_or("", |line| leading_whitespace(line));
                let mut rebuilt = Vec::with_capacity(source_lines.len());
                for (index, source_line) in source_lines.iter().enumerate() {
                    if index == 0 {
                        rebuilt.push((*source_line).to_string());
                        continue;
                    }
                    if source_line.trim().is_empty() {
                        rebuilt.push(String::new());
                        continue;
                    }
                    let relative = source_line.strip_prefix(source_base).unwrap_or(source_line);
                    rebuilt.push(format!("{target_base}{relative}"));
                }
                rebuilt.join("\n")
            } else {
                normalized.clone()
            };
            texts.push(adjusted);
        }
        self.insert_per_selection(&texts)
    }

    /// 计算在 `start..end` 插入回车时应追加的缩进（供视图层交互使用）。
    #[must_use]
    pub fn enter_indent(
        &self,
        start: Position,
        end: Position,
        strategy: Strategy,
    ) -> CompleteEnterAction {
        let language = &self.document().language;
        let indentation = self.document().indentation;
        let start_line = self.document.line(start.line).to_string();
        let end_line = self.document.line(end.line).to_string();
        let start_chars: Vec<char> = start_line.chars().collect();
        let end_chars: Vec<char> = end_line.chars().collect();
        let prefix: String = start_chars[..start.column.min(start_chars.len())]
            .iter()
            .collect();
        let suffix: String = end_chars[end.column.min(end_chars.len())..]
            .iter()
            .collect();
        let indent = line_indent_for(
            &start_line,
            &prefix,
            &suffix,
            language,
            indentation,
            strategy,
        );
        let action = if indent == leading_whitespace(&start_line) {
            IndentAction::None
        } else {
            IndentAction::Indent
        };
        CompleteEnterAction {
            indent: action,
            append_text: String::new(),
            remove_text: 0,
            indentation: indent,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::LanguageConfig;

    fn model(text: &str, language: &str) -> TextModel {
        TextModel::with_config(
            text,
            LanguageConfig::for_id(language),
            Indentation::default(),
            None,
        )
    }

    #[test]
    fn enter_after_brace_indents_and_before_close_dedents() {
        let mut m = model("  if x {", "rust");
        m.set_selection(Selection::caret(Position::new(0, 8)));
        assert!(m.insert_newline_auto(Strategy::Full));
        assert_eq!(m.text(), "  if x {\n      ");
        assert_eq!(m.primary_selection().head, Position::new(1, 6));

        let mut m = model("  if x {", "rust");
        m.set_selection(Selection::caret(Position::new(0, 8)));
        let action = m.enter_indent(Position::new(0, 8), Position::new(0, 8), Strategy::Full);
        assert_eq!(action.indentation, "      ");

        let mut m = model("  if x {}", "rust");
        m.set_selection(Selection::caret(Position::new(0, 8)));
        assert!(m.insert_newline_auto(Strategy::Full));
        assert_eq!(m.text(), "  if x {\n      \n  }");
        assert_eq!(m.primary_selection().head, Position::new(1, 6));
    }

    #[test]
    fn python_colon_and_clause_rules_apply() {
        let mut m = model("if ok:", "python");
        m.set_selection(Selection::caret(Position::new(0, 6)));
        assert!(m.insert_newline_auto(Strategy::Full));
        assert_eq!(m.text(), "if ok:\n    ");
        assert_eq!(m.primary_selection().head, Position::new(1, 4));

        let mut m = model("    x", "python");
        m.set_selection(Selection::caret(Position::new(0, 5)));
        assert!(m.insert_newline_auto(Strategy::Full));
        assert_eq!(m.text(), "    x\n    ");

        let mut m = model("if ok:\n    x\n  else:\n", "python");
        assert!(m.reindent_lines(2, 2, Strategy::Full));
        assert_eq!(m.text(), "if ok:\n    x\nelse:\n");
    }

    #[test]
    fn reindent_selected_lines_uses_previous_line_and_closers() {
        let mut m = model("fn a() {\nx;\n}", "rust");
        m.set_selection(Selection {
            anchor: Position::new(1, 0),
            head: Position::new(2, 1),
        });
        assert!(m.reindent_selected_lines(Strategy::Full));
        assert_eq!(m.text(), "fn a() {\n    x;\n}");
    }

    #[test]
    fn keep_and_none_strategies() {
        let mut m = model("  a", "rust");
        m.set_selection(Selection::caret(Position::new(0, 3)));
        assert!(m.insert_newline_auto(Strategy::None));
        assert_eq!(m.text(), "  a\n");
        let mut m = model("  a", "rust");
        m.set_selection(Selection::caret(Position::new(0, 3)));
        assert!(m.insert_newline_auto(Strategy::Keep));
        assert_eq!(m.text(), "  a\n  ");
    }

    #[test]
    fn paste_reindents_following_lines() {
        let mut m = model("    x", "rust");
        m.set_selection(Selection::caret(Position::new(0, 5)));
        assert!(m.paste_with_auto_indent("one\ntwo\n  three", Strategy::Full));
        assert_eq!(m.text(), "    xone\n    two\n      three");
    }

    #[test]
    fn dedent_current_line_removes_one_level() {
        let mut m = model("    }", "rust");
        m.set_selection(Selection::caret(Position::new(0, 4)));
        assert!(m.dedent_current_line());
        assert_eq!(m.text(), "}");
    }
}
