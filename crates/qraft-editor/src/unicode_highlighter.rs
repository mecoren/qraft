//! Unicode 高亮（`unicodeTextModelHighlighter.ts`）：易混淆字符与不可见字符检测。
//!
//! 移植自 rscode `editor/unicode_highlighter.rs`（Apache-2.0），使用同一份
//! `unicode_data.json` 数据表；词上下文用 qraft 的词边界分类器近似上游
//! `DEFAULT_WORD_REGEXP`。

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use crate::folding::tracked;
use crate::word_operations::{WordClassifier, word_at_position};
use crate::{Position, TextModel};

/// `UnicodeHighlighterOptions`（`allowedLocales` 已解析为具体语言列表）。
#[allow(clippy::struct_excessive_bools)]
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct UnicodeHighlighterOptions {
    pub non_basic_ascii: bool,
    pub ambiguous_characters: bool,
    pub invisible_characters: bool,
    pub include_comments: bool,
    pub include_strings: bool,
    pub allowed_code_points: Vec<char>,
    pub allowed_locales: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HighlightReason {
    NonBasicAscii,
    Invisible,
    Ambiguous,
}

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct UnicodeHighlights {
    /// 每个高亮字符的起止位置。
    pub ranges: Vec<(Position, Position)>,
    pub has_more: bool,
    pub ambiguous_character_count: usize,
    pub invisible_character_count: usize,
    pub non_basic_ascii_character_count: usize,
}

impl UnicodeHighlights {
    /// 按模型自 `version` 以来的编辑移动高亮范围；编辑日志覆盖不到时返回 `None`。
    pub fn moved(&self, model: &TextModel, version: u32) -> Option<Self> {
        let mut ranges = self.ranges.clone();
        for (start, end, new_end) in model.edits_since(version)? {
            for (range_start, range_end) in &mut ranges {
                *range_start = tracked(*range_start, start, end, new_end, false);
                *range_end = tracked(*range_end, start, end, new_end, true);
            }
        }
        Some(Self {
            ranges,
            has_more: self.has_more,
            ambiguous_character_count: self.ambiguous_character_count,
            invisible_character_count: self.invisible_character_count,
            non_basic_ascii_character_count: self.non_basic_ascii_character_count,
        })
    }
}

/// 高亮结果上限；超过后 `has_more` 为真。
const MAX_RESULT_LENGTH: usize = 1000;

struct UnicodeData {
    ambiguous: HashMap<String, Vec<u32>>,
    invisible: HashSet<u32>,
}

static DATA: LazyLock<UnicodeData> = LazyLock::new(|| {
    let value: serde_json::Value =
        serde_json::from_str(include_str!("unicode_data.json")).unwrap_or(serde_json::Value::Null);
    let numbers = |value: Option<&serde_json::Value>| {
        value
            .and_then(serde_json::Value::as_array)
            .map_or_else(Vec::new, |array| {
                array
                    .iter()
                    .filter_map(serde_json::Value::as_u64)
                    .map(|n| n as u32)
                    .collect::<Vec<_>>()
            })
    };
    let ambiguous = value
        .get("ambiguous")
        .and_then(serde_json::Value::as_object)
        .map_or_else(HashMap::new, |object| {
            object
                .iter()
                .map(|(locale, pairs)| (locale.clone(), numbers(Some(pairs))))
                .collect()
        });
    UnicodeData {
        ambiguous,
        invisible: numbers(value.get("invisible")).into_iter().collect(),
    }
});

fn pairs_to_map(pairs: &[u32]) -> HashMap<u32, u32> {
    pairs.chunks(2).map(|pair| (pair[0], pair[1])).collect()
}

/// `strings.ts` `AmbiguousCharacters.getInstance`：`_common` 合并各 locale 共有项，
/// 无匹配 locale 时用 `_default`。
pub fn ambiguous_characters(locales: &[String]) -> HashMap<u32, u32> {
    let data = &DATA.ambiguous;
    let mut filtered: Vec<&str> = locales
        .iter()
        .map(String::as_str)
        .filter(|locale| !locale.starts_with('_') && data.contains_key(*locale))
        .collect();
    if filtered.is_empty() {
        filtered = vec!["_default"];
    }
    let mut language_specific: Option<HashMap<u32, u32>> = None;
    for locale in filtered {
        let map = pairs_to_map(&data[locale]);
        language_specific = Some(match language_specific {
            None => map,
            Some(previous) => previous
                .into_iter()
                .filter(|(key, _)| map.contains_key(key))
                .collect(),
        });
    }
    let mut map = pairs_to_map(&data["_common"]);
    map.extend(language_specific.unwrap_or_default());
    map
}

/// 使 `c` 不再歧义的候选 locale 列表。
pub fn not_ambiguous_in_locales(c: char, allowed_locales: &[String]) -> Vec<String> {
    let mut result = Vec::new();
    for locale in DATA
        .ambiguous
        .keys()
        .filter(|locale| !locale.starts_with('_'))
    {
        let mut locales = allowed_locales.to_vec();
        locales.push(locale.clone());
        if !ambiguous_characters(&locales).contains_key(&(c as u32)) {
            result.push(locale.clone());
        }
    }
    result.sort();
    result
}

pub fn is_invisible_character(c: char) -> bool {
    DATA.invisible.contains(&(c as u32))
}

fn is_allowed_invisible_character(c: char) -> bool {
    matches!(c, ' ' | '\n' | '\t')
}

/// `strings.ts` `isBasicASCII`。
fn is_basic_ascii(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r' | '\x20'..='\x7E')
}

/// `CodePointHighlighter`。
pub struct CodePointHighlighter<'a> {
    options: &'a UnicodeHighlighterOptions,
    pub ambiguous: HashMap<u32, u32>,
}

impl<'a> CodePointHighlighter<'a> {
    pub fn new(options: &'a UnicodeHighlighterOptions) -> Self {
        Self {
            options,
            ambiguous: ambiguous_characters(&options.allowed_locales),
        }
    }

    fn is_candidate(&self, c: char) -> bool {
        if self.options.non_basic_ascii {
            return !is_basic_ascii(c);
        }
        if self.options.allowed_code_points.contains(&c) {
            return false;
        }
        (self.options.invisible_characters
            && is_invisible_character(c)
            && !is_allowed_invisible_character(c))
            || (self.options.ambiguous_characters && self.ambiguous.contains_key(&(c as u32)))
    }

    /// 返回该字符需要高亮的原因。
    pub fn reason(&self, c: char, word_context: Option<&str>) -> Option<HighlightReason> {
        if self.options.allowed_code_points.contains(&c) {
            return None;
        }
        if self.options.non_basic_ascii {
            return Some(HighlightReason::NonBasicAscii);
        }
        let mut has_basic_ascii = false;
        let mut has_non_confusable_non_basic_ascii = false;
        for word_char in word_context.unwrap_or_default().chars() {
            let basic = is_basic_ascii(word_char);
            has_basic_ascii |= basic;
            if !basic
                && !self.ambiguous.contains_key(&(word_char as u32))
                && !is_invisible_character(word_char)
            {
                has_non_confusable_non_basic_ascii = true;
            }
        }
        if !has_basic_ascii && has_non_confusable_non_basic_ascii {
            return None;
        }
        if self.options.invisible_characters
            && !is_allowed_invisible_character(c)
            && is_invisible_character(c)
        {
            return Some(HighlightReason::Invisible);
        }
        if self.options.ambiguous_characters && self.ambiguous.contains_key(&(c as u32)) {
            return Some(HighlightReason::Ambiguous);
        }
        None
    }
}

/// 在若干行文本中计算 Unicode 高亮；`first_line` 为 `lines[0]` 对应的 0 基行号。
pub fn compute_unicode_highlights(
    lines: &[String],
    first_line: usize,
    options: &UnicodeHighlighterOptions,
) -> UnicodeHighlights {
    let highlighter = CodePointHighlighter::new(options);
    let classifier = WordClassifier::default();
    let mut result = UnicodeHighlights::default();
    for (index, line) in lines.iter().enumerate() {
        if line.bytes().all(|byte| is_basic_ascii(char::from(byte))) {
            continue;
        }
        for (column, c) in line.chars().enumerate() {
            if !highlighter.is_candidate(c) {
                continue;
            }
            let word = word_at_position(&classifier, line, column)
                .filter(|word| word.end > column)
                .map(|word| {
                    line.chars()
                        .skip(word.start)
                        .take(word.len())
                        .collect::<String>()
                });
            let Some(reason) = highlighter.reason(c, word.as_deref()) else {
                continue;
            };
            match reason {
                HighlightReason::Ambiguous => result.ambiguous_character_count += 1,
                HighlightReason::Invisible => result.invisible_character_count += 1,
                HighlightReason::NonBasicAscii => result.non_basic_ascii_character_count += 1,
            }
            if result.ranges.len() >= MAX_RESULT_LENGTH {
                result.has_more = true;
                return result;
            }
            let line = first_line + index;
            result
                .ranges
                .push((Position::new(line, column), Position::new(line, column + 1)));
        }
    }
    result
}

#[cfg(test)]
mod tests {
    #![allow(clippy::assert_is_empty)]
    use super::*;

    fn options() -> UnicodeHighlighterOptions {
        UnicodeHighlighterOptions {
            ambiguous_characters: true,
            invisible_characters: true,
            ..Default::default()
        }
    }

    fn ranges(result: &UnicodeHighlights) -> Vec<String> {
        result
            .ranges
            .iter()
            .map(|(start, end)| {
                format!(
                    "[{},{} -> {},{}]",
                    start.line + 1,
                    start.column + 1,
                    end.line + 1,
                    end.column + 1
                )
            })
            .collect()
    }

    #[test]
    fn compute_unicode_highlights_168068() {
        let lines = ["", "\tFor\u{a0}å\u{a0}gi\u{a0}et\u{a0}eksempel", ""].map(String::from);
        let result = compute_unicode_highlights(&lines, 0, &options());
        assert_eq!(
            ranges(&result),
            [
                "[2,5 -> 2,6]",
                "[2,7 -> 2,8]",
                "[2,10 -> 2,11]",
                "[2,13 -> 2,14]"
            ]
        );
        assert_eq!(
            (
                result.ambiguous_character_count,
                result.invisible_character_count,
                result.non_basic_ascii_character_count,
                result.has_more
            ),
            (0, 4, 0, false)
        );
    }

    #[test]
    fn ambiguous_characters_depend_on_the_word_and_the_locales() {
        let result = compute_unicode_highlights(&["let vаlue = 1;".into()], 0, &options());
        assert_eq!(
            (ranges(&result), result.ambiguous_character_count),
            (vec!["[1,6 -> 1,7]".to_string()], 1)
        );
        assert!(
            compute_unicode_highlights(&["привет мир".into()], 0, &options())
                .ranges
                .is_empty()
        );
        let russian = UnicodeHighlighterOptions {
            allowed_locales: vec!["ru".into()],
            ..options()
        };
        assert!(
            compute_unicode_highlights(&["let vаlue = 1;".into()], 0, &russian)
                .ranges
                .is_empty()
        );
        let allowed = UnicodeHighlighterOptions {
            allowed_code_points: vec!['а'],
            ..options()
        };
        assert!(
            compute_unicode_highlights(&["let vаlue = 1;".into()], 0, &allowed)
                .ranges
                .is_empty()
        );
    }

    #[test]
    fn ascii_controls_still_reach_the_unicode_highlighter() {
        let all = UnicodeHighlighterOptions {
            non_basic_ascii: true,
            ..options()
        };
        let result =
            compute_unicode_highlights(&["\t ordinary text".into(), "x\x00\x7f".into()], 5, &all);
        assert_eq!(ranges(&result), ["[7,2 -> 7,3]", "[7,3 -> 7,4]"]);
    }

    #[test]
    fn non_basic_ascii_marks_every_other_character_and_stops_at_the_cap() {
        let all = UnicodeHighlighterOptions {
            non_basic_ascii: true,
            ..options()
        };
        let result = compute_unicode_highlights(&["é\tx\u{200b}".into()], 0, &all);
        assert_eq!(
            (ranges(&result), result.non_basic_ascii_character_count),
            (
                vec!["[1,1 -> 1,2]".to_string(), "[1,4 -> 1,5]".to_string()],
                2
            )
        );
        let result = compute_unicode_highlights(&["\u{200b}".repeat(1001)], 0, &options());
        assert_eq!(
            (
                result.ranges.len(),
                result.invisible_character_count,
                result.has_more
            ),
            (1000, 1001, true)
        );
    }

    #[test]
    fn matches_whole_code_points_when_highlighting_non_basic_ascii() {
        let allowed = UnicodeHighlighterOptions {
            non_basic_ascii: true,
            include_comments: true,
            include_strings: true,
            allowed_code_points: vec!['\u{1D448}', '\u{1D703}', '\u{2018}', '\u{B0}'],
            ..options()
        };
        let lines = ["𝑈", "𝑈a", "𝑈𝜃", "‘°", "𝑈😀😀"].map(String::from);
        let result = compute_unicode_highlights(&lines, 0, &allowed);
        assert_eq!(
            (
                ranges(&result),
                result.non_basic_ascii_character_count,
                result.ambiguous_character_count,
                result.invisible_character_count
            ),
            (
                vec!["[5,2 -> 5,3]".to_string(), "[5,3 -> 5,4]".to_string()],
                2,
                0,
                0
            )
        );
    }

    #[test]
    fn matches_supplementary_ambiguous_characters_once() {
        let allowed = UnicodeHighlighterOptions {
            invisible_characters: false,
            include_comments: true,
            include_strings: true,
            allowed_code_points: vec!['\u{1D448}'],
            ..options()
        };
        let result = compute_unicode_highlights(&["a𝑈𝐀b".into()], 0, &allowed);
        assert_eq!(
            (ranges(&result), result.ambiguous_character_count),
            (vec!["[1,3 -> 1,4]".to_string()], 1)
        );
    }

    #[test]
    fn highlights_move_with_edits() {
        let mut model = TextModel::new("let vаlue = 1;");
        let version = model.version();
        let line = model.document().line(0).to_string();
        let highlights = compute_unicode_highlights(&[line], 0, &options());
        assert_eq!(highlights.ranges.len(), 1);
        model.set_selection(crate::Selection::caret(Position::new(0, 0)));
        model.insert("// ");
        let moved = highlights.moved(&model, version).expect("log");
        assert_eq!(moved.ranges[0].0, Position::new(0, 8));
    }
}
