//! 查找与替换。
//!
//! 行为对齐 qraft 现有查找语义与 rscode `editor/find*` 的基础选项：字面量默认
//! 转义，全词使用词边界，正则支持 `$1` / `${name}` 捕获替换。

use std::collections::HashMap;
use std::ops::Range;

use crate::document::TextDocument;
use crate::replace::ReplacePattern;
use crate::selection::Position;

/// 查找选项。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FindOptions {
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
}

/// 一次匹配：字符位置区间 + 按 `\n` 拼接文本的字节区间。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindMatch {
    pub start: Position,
    pub end: Position,
    pub byte_range: Range<usize>,
}

fn compile_pattern(query: &str, options: FindOptions) -> Result<regex::Regex, String> {
    let pattern = if options.regex {
        query.to_string()
    } else {
        let escaped = regex::escape(query);
        if options.whole_word {
            format!(r"\b{escaped}\b")
        } else {
            escaped
        }
    };
    regex::RegexBuilder::new(&pattern)
        .case_insensitive(!options.case_sensitive)
        .build()
        .map_err(|error| error.to_string())
}

/// 在纯文本中查找全部匹配的字节区间（不做行尾归一化，字节偏移与原文一致）。
///
/// # Errors
/// 正则在 [`FindOptions::regex`] 为真且语法非法时返回错误文案。
pub fn find_byte_ranges(
    text: &str,
    query: &str,
    options: FindOptions,
) -> Result<Vec<Range<usize>>, String> {
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let pattern = compile_pattern(query, options)?;
    Ok(pattern
        .find_iter(text)
        .map(|matched| matched.range())
        .collect())
}

/// 在文档中查找全部匹配；`query` 为空返回空列表。
///
/// # Errors
/// 正则在 [`FindOptions::regex`] 为真且语法非法时返回错误文案。
pub fn find_matches(
    document: &TextDocument,
    query: &str,
    options: FindOptions,
) -> Result<Vec<FindMatch>, String> {
    find_matches_limited(document, query, options, usize::MAX)
}

/// 在文档中查找匹配，最多返回 `limit` 条（用于查找浮层限制装饰数量）。
///
/// # Errors
/// 正则在 [`FindOptions::regex`] 为真且语法非法时返回错误文案。
pub fn find_matches_limited(
    document: &TextDocument,
    query: &str,
    options: FindOptions,
    limit: usize,
) -> Result<Vec<FindMatch>, String> {
    if query.is_empty() || limit == 0 {
        return Ok(Vec::new());
    }
    let pattern = compile_pattern(query, options)?;
    let text = document.text_lf();
    let mut matches = Vec::new();
    for matched in pattern.find_iter(&text) {
        matches.push(FindMatch {
            start: document.byte_offset_to_position(matched.start()),
            end: document.byte_offset_to_position(matched.end()),
            byte_range: matched.range(),
        });
        if matches.len() >= limit {
            break;
        }
    }
    Ok(matches)
}

/// 返回全部匹配在文档中的字节区间。
///
/// # Errors
/// 正则非法时返回错误文案。
pub fn find_ranges(
    document: &TextDocument,
    query: &str,
    options: FindOptions,
) -> Result<Vec<Range<usize>>, String> {
    find_matches(document, query, options)
        .map(|matches| matches.into_iter().map(|m| m.byte_range).collect())
}

/// 用字面量替换文本中指定的字节区间。
#[must_use]
pub fn replace_range(text: &str, range: Range<usize>, replacement: &str) -> String {
    if range.start > range.end || range.end > text.len() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + replacement.len());
    out.push_str(&text[..range.start]);
    out.push_str(replacement);
    out.push_str(&text[range.end..]);
    out
}

/// 替换全部匹配，返回替换后的文本与替换次数；替换串按 rscode 替换模式解析。
///
/// # Errors
/// 正则非法时返回错误文案。
pub fn replace_all(
    document: &TextDocument,
    query: &str,
    replacement: &str,
    options: FindOptions,
) -> Result<(String, usize), String> {
    replace_all_with(document, query, replacement, options, false)
}

/// 与 [`replace_all`] 相同，额外支持 `preserveCase`。
///
/// # Errors
/// 正则非法时返回错误文案。
pub fn replace_all_with(
    document: &TextDocument,
    query: &str,
    replacement: &str,
    options: FindOptions,
    preserve_case: bool,
) -> Result<(String, usize), String> {
    if query.is_empty() {
        return Ok((document.text(), 0));
    }
    let text = document.text_lf();
    replace_all_text(&text, query, replacement, options, preserve_case)
}

/// 在给定文本上替换全部匹配（不保留行尾差异）。
///
/// # Errors
/// 正则非法时返回错误文案。
pub fn replace_all_text(
    text: &str,
    query: &str,
    replacement: &str,
    options: FindOptions,
    preserve_case: bool,
) -> Result<(String, usize), String> {
    if query.is_empty() {
        return Ok((text.to_string(), 0));
    }
    let pattern = compile_pattern(query, options)?;
    let parsed = ReplacePattern::parse(replacement);
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0;
    let mut count = 0;
    for caps in pattern.captures_iter(text) {
        let Some(found) = caps.get(0) else {
            continue;
        };
        out.push_str(&text[cursor..found.start()]);
        let (numbered, named) = capture_values(&pattern, &caps);
        out.push_str(&parsed.build(found.as_str(), &numbered, &named, preserve_case));
        cursor = found.end();
        count += 1;
    }
    out.push_str(&text[cursor..]);
    Ok((out, count))
}

/// 计算指定字节区间上一次匹配的替换文本（用于单个替换）。
///
/// # Errors
/// 正则非法或区间无效时返回错误文案。
pub fn replace_match_text(
    text: &str,
    range: Range<usize>,
    query: &str,
    replacement: &str,
    options: FindOptions,
    preserve_case: bool,
) -> Result<String, String> {
    if range.start > range.end || range.end > text.len() {
        return Err("invalid match range".to_string());
    }
    let pattern = compile_pattern(query, options)?;
    let parsed = ReplacePattern::parse(replacement);
    let whole = text.get(range.clone()).unwrap_or_default();
    if let Some(caps) = pattern.captures_at(text, range.start)
        && caps.get(0).is_some_and(|found| found.range() == range)
    {
        let (numbered, named) = capture_values(&pattern, &caps);
        return Ok(parsed.build(whole, &numbered, &named, preserve_case));
    }
    Ok(parsed.build(whole, &[], &HashMap::new(), preserve_case))
}

fn capture_values(
    pattern: &regex::Regex,
    caps: &regex::Captures<'_>,
) -> (Vec<String>, HashMap<String, String>) {
    let mut numbered = vec![String::new()];
    numbered.extend((1..caps.len()).map(|index| {
        caps.get(index)
            .map_or_else(String::new, |matched| matched.as_str().to_string())
    }));
    let named = pattern
        .capture_names()
        .flatten()
        .filter_map(|name| {
            caps.name(name)
                .map(|matched| (name.to_string(), matched.as_str().to_string()))
        })
        .collect();
    (numbered, named)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn literal_case_and_whole_word() {
        let document = TextDocument::from_text("foo Foo food foo.");
        let matches = find_matches(
            &document,
            "foo",
            FindOptions {
                case_sensitive: true,
                whole_word: true,
                regex: false,
            },
        )
        .unwrap();
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[0].start, Position::new(0, 0));
        assert_eq!(matches[1].end, Position::new(0, 16));
    }

    #[test]
    fn regex_replace_expands_captures() {
        let document = TextDocument::from_text("a1 b22");
        let (replaced, count) = replace_all(
            &document,
            r"([a-z])(\d+)",
            "$2-$1",
            FindOptions {
                case_sensitive: true,
                whole_word: false,
                regex: true,
            },
        )
        .unwrap();
        assert_eq!(count, 2);
        assert_eq!(replaced, "1-a 22-b");
    }

    #[test]
    fn invalid_regex_reports_error() {
        let document = TextDocument::from_text("x");
        assert!(
            find_matches(
                &document,
                "(",
                FindOptions {
                    regex: true,
                    ..FindOptions::default()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn multi_line_matches_report_positions() {
        let document = TextDocument::from_text("alpha\nbeta alpha");
        let matches = find_matches(&document, "alpha", FindOptions::default()).unwrap();
        assert_eq!(matches.len(), 2);
        assert_eq!(matches[1].start, Position::new(1, 5));
        assert_eq!(matches[1].end, Position::new(1, 10));
    }

    #[test]
    fn byte_ranges_match_original_text_with_crlf() {
        let text = "a\r\nfoo";
        let ranges = find_byte_ranges(text, "foo", FindOptions::default()).unwrap();
        assert_eq!(ranges, vec![3..6]);
    }

    #[test]
    fn replacement_pattern_handles_case_preserve_and_escapes() {
        let document = TextDocument::from_text("foo Foo FOO");
        let (replaced, count) = replace_all_with(
            &document,
            "foo",
            "bar",
            FindOptions {
                case_sensitive: false,
                whole_word: false,
                regex: false,
            },
            true,
        )
        .unwrap();
        assert_eq!(count, 3);
        assert_eq!(replaced, "bar Bar BAR");

        let document = TextDocument::from_text("a1 b22");
        let (replaced, count) = replace_all(
            &document,
            r"(?P<letter>[a-z])(?P<num>\d+)",
            "${num}-\\U${letter}",
            FindOptions {
                case_sensitive: true,
                whole_word: false,
                regex: true,
            },
        )
        .unwrap();
        assert_eq!(count, 2);
        assert_eq!(replaced, "1-A 22-B");
    }

    #[test]
    fn limited_find_stops_at_limit_for_common_queries() {
        let document = TextDocument::from_text(&"a ".repeat(50_000));
        let matches = find_matches_limited(&document, "a", FindOptions::default(), 100).unwrap();
        assert_eq!(matches.len(), 100);
        assert_eq!(matches[99].byte_range, 198..199);
    }

    #[test]
    fn single_match_replacement_matches_regex_groups() {
        let text = "name = value";
        assert!(
            replace_match_text(
                text,
                0..99,
                r"(\w+) = (\w+)",
                "$2 -> $1",
                FindOptions {
                    case_sensitive: true,
                    whole_word: false,
                    regex: true,
                },
                false,
            )
            .is_err()
        );
        let expanded = replace_match_text(
            text,
            0..text.len(),
            r"(\w+) = (\w+)",
            "$2 -> $1",
            FindOptions {
                case_sensitive: true,
                whole_word: false,
                regex: true,
            },
            false,
        )
        .unwrap();
        assert_eq!(expanded, "value -> name");
    }
}
