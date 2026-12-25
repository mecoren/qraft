//! 自动闭合：自动补对、选区包裹、闭括号跳过与自动闭合记录（对齐 `auto_closing.rs`）。

use std::sync::Arc;

use crate::config::LanguageConfig;
use crate::edit::{Replace, TextModel, map_offset};
use crate::selection::{Position, Selection};

/// `editor.autoClosingBrackets` / `quotes` / `comments` 的策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoClose {
    Always,
    LanguageDefined,
    BeforeWhitespace,
    Never,
}

impl AutoClose {
    #[must_use]
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("always") => Self::Always,
            Some("beforeWhitespace") => Self::BeforeWhitespace,
            Some("never") => Self::Never,
            _ => Self::LanguageDefined,
        }
    }

    fn closes_before(self, language_defined: &str, next: char) -> bool {
        match self {
            Self::Always => true,
            Self::LanguageDefined => language_defined.contains(next),
            Self::BeforeWhitespace => next == ' ' || next == '\t',
            Self::Never => false,
        }
    }
}

/// 自动闭合时的光标位置上下文。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TokenClass {
    Other,
    String,
    Comment,
    RegEx,
}

/// `StandardAutoClosingPairConditional`。
#[derive(Clone, Debug)]
pub struct Pair {
    pub open: String,
    pub close: String,
    pub not_in: Vec<TokenClass>,
    pub before_text: Option<Arc<regex::Regex>>,
}

impl Pair {
    #[must_use]
    pub fn simple(open: &str, close: &str) -> Self {
        Self {
            open: open.to_string(),
            close: close.to_string(),
            not_in: Vec::new(),
            before_text: None,
        }
    }

    #[must_use]
    pub fn is_ok(&self, token: TokenClass) -> bool {
        !self.not_in.contains(&token)
    }
}

/// 自动闭合选项（`CursorConfiguration` 的相关部分）。
#[derive(Clone, Debug)]
pub struct Options {
    pub brackets: AutoClose,
    pub quotes: AutoClose,
    pub comments: AutoClose,
    pub overtype: String,
    pub surround: String,
    pub word_separators: String,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            brackets: AutoClose::LanguageDefined,
            quotes: AutoClose::LanguageDefined,
            comments: AutoClose::LanguageDefined,
            overtype: "auto".to_string(),
            surround: "languageDefined".to_string(),
            word_separators: crate::word_operations::DEFAULT_WORD_SEPARATORS.to_string(),
        }
    }
}

/// 一个语言的自动闭合/包裹字符对。
#[derive(Clone, Debug, Default)]
pub struct CharacterPairs {
    pub pairs: Vec<Pair>,
    pub surrounding: Vec<(String, String)>,
    auto_close_before: Option<String>,
}

impl CharacterPairs {
    /// 从显式字符对构造。
    #[must_use]
    pub fn new(
        pairs: Vec<Pair>,
        surrounding: Vec<(String, String)>,
        auto_close_before: Option<String>,
    ) -> Self {
        Self {
            pairs,
            surrounding,
            auto_close_before,
        }
    }

    /// 由 Qraft 语言配置生成：括号对 + 非纯文本语言的引号/反引号。
    #[must_use]
    pub fn for_language(language: &LanguageConfig) -> Self {
        let mut pairs: Vec<Pair> = language
            .bracket_pairs
            .iter()
            .map(|pair| Pair::simple(&pair.open, &pair.close))
            .collect();
        let plaintext = matches!(
            language.id.to_ascii_lowercase().as_str(),
            "text" | "plaintext" | "plain"
        );
        if !plaintext {
            for quote in ["\"", "'", "`"] {
                pairs.push(Pair::simple(quote, quote));
            }
        }
        let surrounding = pairs
            .iter()
            .map(|pair| (pair.open.clone(), pair.close.clone()))
            .collect();
        Self {
            pairs,
            surrounding,
            auto_close_before: None,
        }
    }

    fn auto_close_before(&self, quotes: bool) -> &str {
        match &self.auto_close_before {
            Some(chars) => chars,
            None if quotes => ";:.,=}])> \n\t",
            None => "'\"`;:.,=}])> \n\t",
        }
    }
}

/// 一次自动闭合插入的闭符号范围；后续可据此做 overtype / delete pair。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AutoClosedAction {
    pub characters: Vec<(Position, Position)>,
    pub enclosing: Vec<(Position, Position)>,
}

fn is_quote(ch: char) -> bool {
    matches!(ch, '\'' | '"' | '`')
}

fn is_word_char(ch: char, separators: &str) -> bool {
    !ch.is_whitespace() && !separators.contains(ch)
}

/// `_isBeforeClosingBrace`: 光标后紧邻闭括号且不是开括号。
fn is_before_closing_brace(pairs: &[Pair], after: &str) -> bool {
    let starts = |token: &str| !token.is_empty() && after.starts_with(token);
    !pairs.iter().any(|pair| starts(&pair.open)) && pairs.iter().any(|pair| starts(&pair.close))
}

fn find_pair_open<'a>(
    pairs: &'a [Pair],
    lines: &[String],
    positions: &[Position],
    ch: char,
) -> Option<(&'a Pair, Vec<(usize, Position)>)> {
    let mut result: Option<(&Pair, Vec<(usize, Position)>)> = None;
    for candidate in pairs.iter().filter(|pair| pair.open.ends_with(ch)) {
        let open_len = candidate.open.chars().count();
        if result
            .as_ref()
            .is_some_and(|(result, _)| open_len <= result.open.chars().count())
        {
            continue;
        }
        let mut matched = Vec::new();
        let mut completes_all = true;
        for &position in positions {
            let line = &lines[position.line];
            let chars: Vec<char> = line.chars().collect();
            let column = position.column.min(chars.len());
            let before: String = chars[..column].iter().collect();
            if open_len == 1 {
                if candidate.open.starts_with(ch) {
                    if let Some(regex) = &candidate.before_text
                        && regex.find(&format!("{before}{ch}")).is_none()
                    {
                        completes_all = false;
                        break;
                    }
                    matched.push((column, position));
                } else {
                    completes_all = false;
                    break;
                }
            } else {
                let start = column.saturating_sub(open_len - 1);
                let typed: String = chars[start..column].iter().chain([&ch]).collect();
                if typed != candidate.open {
                    completes_all = false;
                    break;
                }
                if let Some(regex) = &candidate.before_text
                    && regex.find(&format!("{before}{ch}")).is_none()
                {
                    completes_all = false;
                    break;
                }
                matched.push((column, position));
            }
        }
        if completes_all {
            result = Some((candidate, matched));
        }
    }
    result
}

/// `_findContainedAutoClosingPair`：如 `(*` 中的 `(` 与 `)`。
fn contained_pair<'a>(pairs: &'a [Pair], pair: &Pair) -> Option<&'a Pair> {
    if pair.open.chars().count() <= 1 {
        return None;
    }
    let last = pair.close.chars().last()?;
    let mut result: Option<&Pair> = None;
    for candidate in pairs
        .iter()
        .filter(|candidate| candidate.close.ends_with(last))
    {
        if candidate.open != pair.open
            && pair.open.contains(&candidate.open)
            && pair.close.ends_with(&candidate.close)
            && result.is_none_or(|result| candidate.open.len() > result.open.len())
        {
            result = Some(candidate);
        }
    }
    result
}

impl TextModel {
    /// 当前记录的自动闭合字符起始位置（供 `autoClosingOvertype: "auto"` 与删除配对判断）。
    #[must_use]
    pub fn auto_closed_characters(&self) -> Vec<Position> {
        self.auto_closed
            .iter()
            .flat_map(|action| action.characters.iter().map(|&(start, _)| start))
            .collect()
    }

    pub fn clear_auto_closed(&mut self) {
        self.auto_closed.clear();
    }

    fn auto_closed_contains(&self, position: Position) -> bool {
        self.auto_closed.iter().any(|action| {
            action
                .characters
                .iter()
                .any(|&(start, _)| start == position)
        })
    }

    /// 输入开括号/引号时的自动闭合（仅空选区）。
    ///
    /// `token_type_at` 给出光标前一个字符所在的 token 类别，用于跳过 `notIn` 字符串/注释。
    pub fn auto_closing_open_type(
        &mut self,
        ch: char,
        options: &Options,
        pairs: &CharacterPairs,
        token_type_at: impl Fn(Position) -> TokenClass,
    ) -> bool {
        if self
            .selections
            .iter()
            .any(|selection| !selection.is_empty())
        {
            return false;
        }
        let lines = &self.document.lines;
        let positions: Vec<Position> = self
            .selections
            .iter()
            .map(|selection| selection.head)
            .collect();
        let Some((pair, matched)) = find_pair_open(&pairs.pairs, lines, &positions, ch) else {
            return false;
        };
        let strategy = if is_quote(ch) {
            options.quotes
        } else {
            options.brackets
        };
        if strategy == AutoClose::Never {
            return false;
        }
        let contained_close =
            contained_pair(&pairs.pairs, pair).map_or("", |contained| contained.close.as_str());
        let mut contained_present = true;
        for &(column, position) in &matched {
            let text = &lines[position.line];
            let chars: Vec<char> = text.chars().collect();
            let after: String = chars[column.min(chars.len())..].iter().collect();
            if !after.starts_with(contained_close) {
                contained_present = false;
            }
            if let Some(next) = chars.get(column).copied()
                && !is_before_closing_brace(&pairs.pairs, &after)
                && !strategy.closes_before(pairs.auto_close_before(is_quote(ch)), next)
            {
                return false;
            }
            // `'` / `"` 不紧跟词字符自动闭合。
            if pairs
                .pairs
                .iter()
                .any(|candidate| candidate.open.chars().count() == 1 && candidate.open == pair.open)
                && is_quote(ch)
                && strategy != AutoClose::Always
                && column > 0
                && is_word_char(chars[column - 1], &options.word_separators)
            {
                return false;
            }
            let before = if column > 0 {
                Position::new(position.line, column - 1)
            } else {
                position
            };
            let token = token_type_at(before);
            if !pair.is_ok(token) {
                return false;
            }
        }
        let close = if contained_present && !contained_close.is_empty() {
            pair.close
                .strip_suffix(contained_close)
                .unwrap_or(&pair.close)
                .to_string()
        } else {
            pair.close.clone()
        };
        // 单字符才在此处理；多字符开标记由 GPUI 调用方保证输入序列一致。
        if pair.open.chars().count() != 1 {
            return false;
        }
        let inserted_open = ch.to_string();
        let close_len = close.chars().count();
        let before = self.selections.clone();
        let texts: Vec<String> = (0..before.len())
            .map(|_| format!("{inserted_open}{close}"))
            .collect();
        if !self.insert_per_selection(&texts) {
            return false;
        }
        let mut selections = self.selections.clone();
        for selection in &mut selections {
            selection.anchor.column = selection.anchor.column.saturating_sub(close_len);
            selection.head = selection.anchor;
        }
        let mut action = AutoClosedAction::default();
        for selection in &selections {
            let caret = selection.head;
            let end = Position::new(caret.line, caret.column + close_len);
            action.characters.push((caret, end));
            action.enclosing.push((
                Position::new(caret.line, caret.column.saturating_sub(1)),
                end,
            ));
        }
        self.apply_selections(selections);
        self.auto_closed.push(action);
        true
    }

    /// 输入闭符号时跳过后面的自动闭合闭符号（type-over），不修改文本。
    pub fn auto_closing_overtype(
        &mut self,
        ch: char,
        options: &Options,
        pairs: &CharacterPairs,
    ) -> bool {
        if options.overtype == "never" || self.selections.is_empty() {
            return false;
        }
        let closes_single_char =
            |pair: &Pair| pair.open.chars().count() == 1 && pair.close.chars().eq([ch]);
        if !pairs.pairs.iter().any(closes_single_char) {
            return false;
        }
        let all_match = self.selections.iter().all(|selection| {
            let position = selection.head;
            let line = self.document.line(position.line);
            let chars: Vec<char> = line.chars().collect();
            let column = position.column.min(chars.len());
            let after_backslash = column > 1 && chars.get(column - 1) == Some(&'\\');
            selection.is_empty()
                && chars.get(column) == Some(&ch)
                && !(after_backslash && is_quote(ch))
                && (options.overtype != "auto" || self.auto_closed_contains(position))
        });
        if !all_match {
            return false;
        }
        let selections: Vec<Selection> = self
            .selections
            .iter()
            .map(|selection| {
                let head = Position::new(selection.head.line, selection.head.column + 1);
                Selection::caret(head)
            })
            .collect();
        self.set_selections(selections);
        true
    }

    /// 用开符号包裹非空选区；保留选区内的文本并被包裹。
    pub fn surround_selection(
        &mut self,
        ch: char,
        options: &Options,
        pairs: &CharacterPairs,
    ) -> bool {
        let allowed = if is_quote(ch) {
            matches!(options.surround.as_str(), "quotes" | "languageDefined")
        } else {
            matches!(options.surround.as_str(), "brackets" | "languageDefined")
        };
        if !allowed {
            return false;
        }
        let Some((_, close)) = pairs
            .surrounding
            .iter()
            .rev()
            .find(|(open, _)| open.chars().eq([ch]))
        else {
            return false;
        };
        let close = close.clone();
        for selection in &self.selections {
            let (start, end) = (selection.start(), selection.end());
            if selection.is_empty() {
                return false;
            }
            let selected = crate::edit::text_between(&self.document, start, end);
            if selected.chars().all(|c| c == ' ' || c == '\t') {
                return false;
            }
            let mut chars = selected.chars();
            if is_quote(ch)
                && start.line == end.line
                && chars.next().is_some_and(is_quote)
                && chars.next().is_none()
            {
                return false;
            }
        }
        let mut offset_edits: Vec<(usize, usize, usize)> = Vec::new();
        let mut position_edits = Vec::new();
        let document = self.document.clone();
        let selections = self.selections.clone();
        let mut selection_offsets = Vec::new();
        for selection in &selections {
            let start = document.position_to_offset(selection.start());
            let end = document.position_to_offset(selection.end());
            position_edits.push(Replace::new(
                selection.start(),
                selection.start(),
                ch.to_string(),
            ));
            position_edits.push(Replace::new(
                selection.end(),
                selection.end(),
                close.clone(),
            ));
            offset_edits.push((start, start, 1));
            offset_edits.push((end, end, close.chars().count()));
            selection_offsets.push((selection.anchor, selection.head));
        }
        offset_edits.sort_by_key(|(start, end, _)| (*start, *end));
        let offsets: Vec<(usize, usize)> = selection_offsets
            .iter()
            .map(|(anchor, head)| {
                let anchor = document.position_to_offset(*anchor);
                let head = document.position_to_offset(*head);
                (
                    map_offset(anchor, &offset_edits, false),
                    map_offset(head, &offset_edits, true),
                )
            })
            .collect();
        self.apply_edits_with_offsets(position_edits, offsets);
        true
    }

    /// 删除光标位于自动闭合字符对之间时的一次删除所需范围。
    pub fn auto_closing_pair_delete_range(
        &self,
        position: Position,
    ) -> Option<(Position, Position)> {
        if position.column == 0 {
            return None;
        }
        let line = self.document.line(position.line);
        let chars: Vec<char> = line.chars().collect();
        if position.column >= chars.len() {
            return None;
        }
        let (before, after) = (chars[position.column - 1], chars[position.column]);
        let pairs = CharacterPairs::for_language(&self.document.language);
        let matches = pairs
            .pairs
            .iter()
            .any(|pair| pair.open.chars().eq([before]) && pair.close.chars().eq([after]));
        (matches && self.auto_closed_contains(position)).then(|| {
            (
                Position::new(position.line, position.column - 1),
                Position::new(position.line, position.column + 1),
            )
        })
    }

    /// Backspace 位于自动闭合的空字符对中间时一次删除两侧符号。
    pub fn delete_auto_closed_pair(&mut self) -> bool {
        if self.selections.is_empty() {
            return false;
        }
        let mut edits = Vec::with_capacity(self.selections.len());
        for selection in &self.selections {
            if !selection.is_empty() {
                return false;
            }
            let Some((start, end)) = self.auto_closing_pair_delete_range(selection.head) else {
                return false;
            };
            edits.push(Replace::new(start, end, String::new()));
        }
        if edits.is_empty() {
            return false;
        }
        self.apply_edits(edits);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Indentation;

    fn rust_model(text: &str) -> TextModel {
        TextModel::with_config(
            text,
            LanguageConfig::for_id("rust"),
            Indentation::default(),
            None,
        )
    }

    #[test]
    fn open_char_inserts_pair_and_caret_between() {
        let mut model = rust_model("");
        let pairs = CharacterPairs::for_language(&model.document().language);
        let options = Options::default();
        assert!(model.auto_closing_open_type('(', &options, &pairs, |_| TokenClass::Other));
        assert_eq!(model.text(), "()");
        assert_eq!(model.primary_selection().head, Position::new(0, 1));
        assert_eq!(model.auto_closed_characters(), vec![Position::new(0, 1)]);
    }

    #[test]
    fn closing_char_overtypes_after_auto_close() {
        let mut model = rust_model("");
        let pairs = CharacterPairs::for_language(&model.document().language);
        let options = Options::default();
        assert!(model.auto_closing_open_type('(', &options, &pairs, |_| TokenClass::Other));
        assert!(model.auto_closing_overtype(')', &options, &pairs));
        assert_eq!(model.text(), "()");
        assert_eq!(model.primary_selection().head, Position::new(0, 2));
        assert!(!model.auto_closing_overtype(')', &options, &pairs));
    }

    #[test]
    fn quote_does_not_auto_close_after_word_character() {
        let mut model = rust_model("foo");
        model.set_selection(Selection::caret(Position::new(0, 3)));
        let pairs = CharacterPairs::for_language(&model.document().language);
        let options = Options::default();
        assert!(!model.auto_closing_open_type('"', &options, &pairs, |_| TokenClass::Other));
        assert_eq!(model.text(), "foo");
    }

    #[test]
    fn not_in_token_class_skips_auto_closing() {
        let mut model = rust_model("");
        let mut pairs = CharacterPairs::for_language(&model.document().language);
        let quote = pairs
            .pairs
            .iter_mut()
            .find(|pair| pair.open == "\"")
            .expect("quote pair");
        quote.not_in.push(TokenClass::String);
        let options = Options::default();
        assert!(!model.auto_closing_open_type('"', &options, &pairs, |_| TokenClass::String));
        assert!(model.auto_closing_open_type('"', &options, &pairs, |_| TokenClass::Other));
    }

    #[test]
    fn surround_selection_wraps_and_keeps_inner_text_selected() {
        let mut model = rust_model("word");
        model.set_selection(Selection {
            anchor: Position::new(0, 0),
            head: Position::new(0, 4),
        });
        let pairs = CharacterPairs::for_language(&model.document().language);
        let options = Options::default();
        assert!(model.surround_selection('(', &options, &pairs));
        assert_eq!(model.text(), "(word)");
        assert_eq!(model.primary_selection().start(), Position::new(0, 1));
        assert_eq!(model.primary_selection().end(), Position::new(0, 5));
    }

    #[test]
    fn pair_delete_range_detects_auto_closed_pair() {
        let mut model = rust_model("");
        let pairs = CharacterPairs::for_language(&model.document().language);
        let options = Options::default();
        assert!(model.auto_closing_open_type('(', &options, &pairs, |_| TokenClass::Other));
        assert_eq!(
            model.auto_closing_pair_delete_range(Position::new(0, 1)),
            Some((Position::new(0, 0), Position::new(0, 2)))
        );
    }
}
