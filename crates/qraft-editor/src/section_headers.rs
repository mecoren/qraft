//! 代码区块标题查找：`#region` 折叠标记与 `MARK:` 注释，供 minimap 标签与吸顶标题使用。
//!
//! 对应 rscode `editor/section_headers.rs`（findSectionHeaders.ts，Apache-2.0）。
//! 原实现依赖 onig 正则；此处改用 `regex` crate，保留相同的行为与边界测试。

use regex::{Regex, RegexBuilder};

use crate::edit::TextModel;
use crate::folding::tracked;
use crate::selection::Position;

/// findSectionHeaders.ts `CHUNK_SIZE` 与 `MAX_SECTION_LINES`：标题最多跨 5 行，
/// 以 95 行步长滑窗匹配，保证跨块标题不被漏掉。
const CHUNK_SIZE: usize = 100;
const MAX_SECTION_LINES: usize = 5;

/// `editor.minimap.markSectionHeaderRegex` 默认值。
pub const MARK_SECTION_HEADER_REGEX: &str = r"\bMARK:\s*(?<separator>\-?)\s*(?<label>.*)$";

/// 折叠起始标记正则（`foldingRules.markers.start`），用于从 `#region` 行取标题。
pub struct RegionMarkers {
    regex: Regex,
    label_group: Option<usize>,
    region_byte: Option<u8>,
    requires_region: bool,
}

impl RegionMarkers {
    /// 以 `pattern` 与 JavaScript 风格 `flags` 编译；仅 `i` 影响单行匹配。
    #[must_use]
    pub fn new(pattern: &str, flags: &str) -> Option<Self> {
        let regex = RegexBuilder::new(pattern)
            .case_insensitive(flags.contains('i'))
            .multi_line(true)
            .build()
            .ok()?;
        let label_group = regex.capture_names().position(|name| name == Some("label"));
        let region_byte = match pattern {
            r"^\s*//\s*#?region\b" | r"^\s*//\s*#region\b" => Some(b'/'),
            r"^\s*#region\b" | r"^\s*#\s*region\b" | r"^\s*#\s*pragma\s+region\b" => Some(b'#'),
            _ => None,
        };
        // 仅对确知必须包含字面量 `region` 的默认模式启用快速预筛；自定义模式仍走正则。
        let requires_region = matches!(
            pattern,
            r"^\s*//\s*#?region"
                | r"^\s*//\s*#region"
                | r"^\s*#region"
                | r"^\s*#\s*region"
                | r"^\s*#\s*pragma\s+region"
                | r"^\s*(?://|#)\s*#?region"
        );
        Some(Self {
            regex,
            label_group,
            region_byte,
            requires_region,
        })
    }

    fn label_group(&self) -> Option<usize> {
        self.label_group
    }
}

/// 区块标题查找选项。
pub struct FindOptions<'a> {
    /// 折叠规则起始标记及其 flags；`None` 表示不查找 region 标题。
    pub region_start: Option<&'a RegionMarkers>,
    /// 开启 `showMarkSectionHeaders` 时的 `markSectionHeaderRegex`。
    pub mark_regex: Option<&'a str>,
    /// 行注释起止符：只从块注释内的 MARK 标题剥离结束符。
    pub block_comment: Option<(&'a str, &'a str)>,
}

/// 一条区块标题，位置为 0 基行与字符列。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionHeader {
    pub start: Position,
    pub end: Position,
    pub text: String,
    pub has_separator_line: bool,
    /// MARK 标题只在捕获文本位于注释中时显示。
    pub should_be_in_comments: bool,
}

/// 在 `lines` 中查找 region 标题与 MARK 标题。
#[must_use]
pub fn find_section_headers(lines: &[String], options: &FindOptions<'_>) -> Vec<SectionHeader> {
    let mut headers = Vec::new();
    if let Some(start) = options.region_start {
        headers.extend(collect_region_headers(lines, start));
    }
    if let Some(pattern) = options.mark_regex {
        headers.extend(collect_mark_headers(lines, pattern, options.block_comment));
    }
    headers
}

fn contains_ascii_case_insensitive(haystack: &str, needle: &[u8]) -> bool {
    let bytes = haystack.as_bytes();
    let Some((&first, rest)) = needle.split_first() else {
        return true;
    };
    let mut start = 0usize;
    while start + needle.len() <= bytes.len() {
        let Some(offset) = bytes[start..]
            .iter()
            .position(|byte| byte.eq_ignore_ascii_case(&first))
        else {
            return false;
        };
        let index = start + offset;
        if index + needle.len() <= bytes.len()
            && bytes[index + 1..index + needle.len()].eq_ignore_ascii_case(rest)
        {
            return true;
        }
        start = index + 1;
    }
    false
}

fn collect_region_headers(lines: &[String], markers: &RegionMarkers) -> Vec<SectionHeader> {
    let label = markers.label_group();
    let mut headers = Vec::new();
    for (line, content) in lines.iter().enumerate() {
        if markers
            .region_byte
            .is_some_and(|byte| !content.as_bytes().contains(&byte))
        {
            continue;
        }
        // 区域标记必须含字面量 `region`；按 `r/R` 定位候选，避免对全部行跑正则。
        if markers.requires_region && !contains_ascii_case_insensitive(content, b"region") {
            continue;
        }
        let Some(captures) = markers.regex.captures(content) else {
            continue;
        };
        let Some(whole) = captures.get(0) else {
            continue;
        };
        let (label_start, label_end) = label.and_then(|index| captures.get(index)).map_or_else(
            || (whole.end(), content.len()),
            |group| (group.start(), group.end()),
        );
        if label_end <= label_start {
            continue;
        }
        let (text, has_separator_line) = header_text(&content[label_start..label_end]);
        if !text.is_empty() || has_separator_line {
            let column = |offset: usize| content[..offset].chars().count();
            headers.push(SectionHeader {
                start: Position::new(line, column(label_start)),
                end: Position::new(line, column(label_end)),
                text,
                has_separator_line,
                should_be_in_comments: false,
            });
        }
    }
    headers
}

fn collect_mark_headers(
    lines: &[String],
    pattern: &str,
    block_comment: Option<(&str, &str)>,
) -> Vec<SectionHeader> {
    let mut headers: Vec<SectionHeader> = Vec::new();
    if pattern.trim().is_empty() {
        return headers;
    }
    let Ok(regex) = RegexBuilder::new(pattern)
        .multi_line(true)
        .dot_matches_new_line(is_multiline_regex_source(pattern))
        .build()
    else {
        return headers;
    };
    if leads_to_endless_loop(&regex, pattern) {
        return headers;
    }
    let group_index = |name: &str| regex.capture_names().position(|group| group == Some(name));
    let (separator_group, label_group) = (group_index("separator"), group_index("label"));
    for start_line in (0..lines.len()).step_by(CHUNK_SIZE - MAX_SECTION_LINES) {
        let end_line = (start_line + CHUNK_SIZE).min(lines.len());
        let chunk = &lines[start_line..end_line];
        // 默认模式要求同一行出现字面量 `MARK:`，跨行标签也一样。
        if pattern == MARK_SECTION_HEADER_REGEX && !chunk.iter().any(|line| line.contains("MARK:"))
        {
            continue;
        }
        let text = chunk.join("\n");
        for captures in regex.captures_iter(&text) {
            let Some(whole) = captures.get(0) else {
                continue;
            };
            let (match_start, match_end) = (whole.start(), whole.end());
            let preceding = &text[..match_start];
            let line = start_line + preceding.matches('\n').count();
            let matched = &text[match_start..match_end];
            let match_lines: Vec<&str> = matched.split('\n').collect();
            let line_start = preceding.rfind('\n').map_or(0, |index| index + 1);
            let start_column = text[line_start..match_start].chars().count();
            let end = match match_lines.len() {
                1 => Position::new(line, start_column + matched.chars().count()),
                height => Position::new(line + height - 1, match_lines[height - 1].chars().count()),
            };
            let separator_range = separator_group
                .and_then(|index| captures.get(index))
                .map(|group| (group.start(), group.end()));
            let label_range = label_group
                .and_then(|index| captures.get(index))
                .map(|group| (group.start(), group.end()));
            let mut label =
                label_range.map_or(String::new(), |(start, end)| text[start..end].to_string());
            let mut separator =
                separator_range.map_or(String::new(), |(start, end)| text[start..end].to_string());
            if let Some((comment_start, comment_end)) = block_comment {
                let captures_start = separator_range
                    .map_or(usize::MAX, |range| range.0)
                    .min(label_range.map_or(usize::MAX, |range| range.0))
                    .min(match_end);
                let captures_line_start = text[..captures_start]
                    .rfind('\n')
                    .map_or(0, |index| index + 1);
                if is_inside_block_comment(
                    &text[captures_line_start..captures_start],
                    comment_start,
                    comment_end,
                ) {
                    let contiguous = matches!(
                        (separator_range, label_range),
                        (Some(separator), Some(label)) if separator.1 == label.0
                    );
                    (label, separator) =
                        strip_block_comment_end(&label, &separator, comment_end, contiguous);
                }
            }
            let header = SectionHeader {
                start: Position::new(line, start_column),
                end,
                has_separator_line: !separator.is_empty(),
                text: label,
                should_be_in_comments: true,
            };
            if (!header.text.is_empty() || header.has_separator_line)
                && headers
                    .last()
                    .is_none_or(|last| last.end.line < header.start.line)
            {
                headers.push(header);
            }
        }
    }
    headers
}

/// strings.ts `regExpLeadsToEndlessLoop`：能匹配空串的模式会原地死循环。
fn leads_to_endless_loop(regex: &Regex, pattern: &str) -> bool {
    if matches!(pattern, "^" | "^$" | "$" | r"^\s*$") {
        return false;
    }
    regex.find("").is_some()
}

/// textModelSearch.ts `isMultilineRegexSource`：含换行或 `\n` / `\r` / `\W`。
fn is_multiline_regex_source(pattern: &str) -> bool {
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        match c {
            '\n' => return true,
            '\\' => match chars.next() {
                Some('n' | 'r' | 'W') => return true,
                Some(_) => {}
                None => break,
            },
            _ => {}
        }
    }
    false
}

fn is_inside_block_comment(line_prefix: &str, start_token: &str, end_token: &str) -> bool {
    let mut open = false;
    let mut offset = 0;
    while offset < line_prefix.len() {
        let token = if open { end_token } else { start_token };
        let Some(index) = line_prefix[offset..].find(token) else {
            break;
        };
        open = !open;
        offset += index + token.len();
    }
    open
}

fn strip_block_comment_end(
    label: &str,
    separator: &str,
    end_token: &str,
    contiguous: bool,
) -> (String, String) {
    let trimmed = label.trim_end();
    if let Some(stripped) = trimmed.strip_suffix(end_token) {
        return (stripped.trim_end().to_string(), separator.to_string());
    }
    let combined = format!("{separator}{trimmed}");
    if contiguous
        && trimmed.chars().count() < end_token.chars().count()
        && let Some(remaining) = combined.strip_suffix(end_token)
    {
        let separator = if remaining.trim().is_empty() {
            ""
        } else {
            remaining
        };
        return (String::new(), separator.to_string());
    }
    (label.to_string(), separator.to_string())
}

/// `getHeaderText`：去首尾空白，前导 `-` 表示绘制分隔线，两端 `-` 都去掉。
fn header_text(text: &str) -> (String, bool) {
    let text = text.trim();
    (text.trim_matches('-').to_string(), text.starts_with('-'))
}

/// 标题经过模型版本 `version` 之后的编辑后移动到的位置；编辑日志已覆盖不到时返回 `None`。
#[must_use]
pub fn moved_section_headers(
    headers: &[SectionHeader],
    model: &TextModel,
    version: u32,
) -> Option<Vec<SectionHeader>> {
    let edits: Vec<(Position, Position, Position)> = model.edits_since(version)?.collect();
    let mut headers = headers.to_vec();
    for (start, end, new_end) in edits {
        for header in &mut headers {
            // intervalTree.ts `nodeAcceptEdit`：编辑覆盖整个区间时折叠到编辑起点。
            (header.start, header.end) = if start <= header.start && header.end <= end {
                (start, start)
            } else {
                (
                    tracked(header.start, start, end, new_end, false),
                    tracked(header.end, start, end, new_end, false),
                )
            };
        }
    }
    Some(headers)
}

/// 包住 `top_line` 的区块标题（按起始行升序，最多 `max_count` 个），供吸顶滚动显示。
#[must_use]
pub fn enclosing_section_headers(
    headers: &[SectionHeader],
    scope_end: impl Fn(&SectionHeader) -> usize,
    top_line: usize,
    max_count: usize,
) -> Vec<SectionHeader> {
    if max_count == 0 {
        return Vec::new();
    }
    let mut scopes: Vec<SectionHeader> = headers
        .iter()
        .filter(|header| header.start.line < top_line && top_line <= scope_end(header))
        .cloned()
        .collect();
    scopes.sort_by_key(|header| header.start.line);
    if scopes.len() > max_count {
        scopes.drain(0..scopes.len() - max_count);
    }
    scopes
}

/// minimap.ts `_fitSectionHeader`：超宽标签保留首尾，中间替换为省略号。
#[must_use]
pub fn fit_section_header(text: &str, max_width: f64, measure: impl Fn(&str) -> f64) -> String {
    let ellipsis = "…";
    let width = measure(text);
    let ellipsis_width = measure(ellipsis);
    if text.is_empty() || width <= max_width || width <= ellipsis_width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let average_char_width = width / chars.len() as f64;
    let max_char_count =
        (((max_width - ellipsis_width) / average_char_width).floor() as isize - 1).max(0) as usize;
    let mut half = max_char_count.div_ceil(2);
    while half > 0 && chars[half - 1].is_whitespace() {
        half -= 1;
    }
    let tail = max_char_count - half;
    let start: String = chars[..half].iter().collect();
    let end: String = chars[chars.len() - tail.min(chars.len())..]
        .iter()
        .collect();
    format!("{start}{ellipsis}{end}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|line| (*line).to_string()).collect()
    }

    fn marks(model: &[String], pattern: &str) -> Vec<SectionHeader> {
        find_section_headers(
            model,
            &FindOptions {
                region_start: None,
                mark_regex: Some(pattern),
                block_comment: None,
            },
        )
    }

    fn summary(headers: &[SectionHeader]) -> Vec<(&str, usize, usize)> {
        headers
            .iter()
            .map(|header| {
                (
                    header.text.as_str(),
                    header.start.line + 1,
                    header.end.line + 1,
                )
            })
            .collect()
    }

    const BANNER: &str = r"^// =+\n^// (?<label>[^\n]+?)\n^// =+$";
    const DASHED_BANNER: &str = r"^// [-=]+\n^// (?<label>[^\n]+?)\n^// [-=]+$";

    #[test]
    fn enclosing_headers_follow_the_scrolled_line_and_cap_to_the_innermost() {
        let model = lines(&[
            "// #region Outer",
            "fn outer() {",
            "    // #region Inner",
            "    let x = 1;",
            "    // #endregion",
            "}",
            "// #endregion",
        ]);
        let markers = RegionMarkers::new(r"^\s*//\s*#?region\b", "").expect("valid marker");
        let headers = find_section_headers(
            &model,
            &FindOptions {
                region_start: Some(&markers),
                mark_regex: None,
                block_comment: None,
            },
        );
        let scope_end = |header: &SectionHeader| match header.text.as_str() {
            "Outer" => 6,
            "Inner" => 4,
            _ => header.end.line,
        };
        assert_eq!(
            enclosing_section_headers(&headers, scope_end, 0, 3).len(),
            0
        );
        let inside = enclosing_section_headers(&headers, scope_end, 3, 3);
        assert_eq!(
            inside.iter().map(|h| h.text.as_str()).collect::<Vec<_>>(),
            ["Outer", "Inner"]
        );
        let innermost = enclosing_section_headers(&headers, scope_end, 3, 1);
        assert_eq!(innermost[0].text, "Inner");
    }

    #[test]
    fn a_wide_label_keeps_its_ends_around_an_ellipsis_split_after_no_whitespace() {
        let measure = |text: &str| text.chars().count() as f64;
        assert_eq!(fit_section_header("abcdefghij", 10., measure), "abcdefghij");
        assert_eq!(fit_section_header("abcdefghij", 6., measure), "ab…ij");
        assert_eq!(fit_section_header("a cdefghij", 6., measure), "a…hij");
    }

    #[test]
    fn skipping_empty_chunks_keeps_overlaps_offsets_and_custom_markers() {
        let mut model = vec![String::from("let x = 1;"); 301];
        model[195] = "// MARK: First".into();
        model[300] = "// MARK: Last".into();
        assert_eq!(
            summary(&marks(&model, MARK_SECTION_HEADER_REGEX)),
            [("First", 196, 196), ("Last", 301, 301)]
        );
        model[0] = "// TODO Setup".into();
        assert_eq!(
            summary(&marks(&model, r"TODO (?<label>.*)$")),
            [("Setup", 1, 1)]
        );
    }

    #[test]
    fn region_filter_keeps_flags_alternatives_and_unicode_indentation() {
        let model = lines(&[
            "plain",
            "\u{2003}// #REGION Title",
            "begin Alternate",
            "# region Other",
        ]);
        let find = |pattern| {
            let markers = RegionMarkers::new(pattern, "i").expect("valid marker");
            collect_region_headers(&model, &markers)
        };
        assert_eq!(summary(&find(r"^\s*//\s*#?region\b")), [("Title", 2, 2)]);
        assert_eq!(
            summary(&find(r"^\s*//\s*#?region\b|^begin")),
            [("Title", 2, 2), ("Alternate", 3, 3)]
        );
        assert_eq!(summary(&find(r"^\s*#\s*region\b")), [("Other", 4, 4)]);
    }

    #[test]
    fn finds_simple_section_headers() {
        let model = lines(&[
            "regular line",
            "MARK: My Section",
            "another line",
            "MARK: Another Section",
            "last line",
        ]);
        assert_eq!(
            summary(&marks(&model, r"MARK:\s*(?<label>.*)$")),
            [("My Section", 2, 2), ("Another Section", 4, 4)]
        );
    }

    #[test]
    fn finds_section_headers_with_separators() {
        let model = lines(&[
            "regular line",
            "MARK: -My Section",
            "another line",
            "MARK: - Another Section",
            "last line",
        ]);
        let headers = marks(&model, r"MARK:\s*(?<separator>-?)\s*(?<label>.*)$");
        assert_eq!(
            headers
                .iter()
                .map(|header| (header.text.as_str(), header.has_separator_line))
                .collect::<Vec<_>>(),
            [("My Section", true), ("Another Section", true)]
        );
    }

    #[test]
    fn finds_multi_line_section_headers_with_separators() {
        let model = lines(&[
            "regular line",
            "// ==========",
            "// My Section",
            "// ==========",
            "code...",
            "// ==========",
            "// Another Section",
            "// ==========",
            "more code...",
        ]);
        assert_eq!(
            summary(&marks(&model, BANNER)),
            [("My Section", 2, 4), ("Another Section", 6, 8)]
        );
    }

    #[test]
    fn handles_overlapping_and_consecutive_multi_line_section_headers() {
        let model = lines(&[
            "// ==========",
            "// Section 1",
            "// ==========",
            "// ==========",
            "// Section 2",
            "// ==========",
        ]);
        assert_eq!(
            summary(&marks(&model, BANNER)),
            [("Section 1", 1, 3), ("Section 2", 4, 6)]
        );
    }

    #[test]
    fn handles_section_headers_at_chunk_boundaries() {
        let mut model: Vec<String> = (0..150).map(|i| format!("line {i}")).collect();
        for (index, line) in [
            "// ==========",
            "// Section 1",
            "// ==========",
            "// ==========",
            "// Section 2",
            "// ==========",
        ]
        .iter()
        .enumerate()
        {
            model[97 + index] = (*line).to_string();
        }
        assert_eq!(
            summary(&marks(&model, BANNER)),
            [("Section 1", 98, 100), ("Section 2", 101, 103)]
        );
    }

    #[test]
    fn handles_empty_and_whitespace_only_regex_without_infinite_loop() {
        let model = lines(&["line 1", "line 2", "line 3"]);
        assert_eq!(marks(&model, ""), []);
        assert_eq!(marks(&model, "   "), []);
    }

    #[test]
    fn handles_nested_separators() {
        let model = lines(&[
            "// ==============",
            "// Major Section",
            "// ==============",
            "",
            "// ----------",
            "// Subsection",
            "// ----------",
        ]);
        assert_eq!(
            summary(&marks(&model, DASHED_BANNER))
                .iter()
                .map(|header| header.0)
                .collect::<Vec<_>>(),
            ["Major Section", "Subsection"]
        );
    }

    #[test]
    fn handles_overlapping_section_headers_without_duplicates() {
        let model = lines(&[
            "// ==========",
            "// Section 1",
            "// ==========",
            "// Section 2",
            "// ==========",
            "// ==========",
            "// Section 3",
            "// ===========",
        ]);
        assert_eq!(
            summary(&marks(&model, BANNER)),
            [("Section 1", 1, 3), ("Section 3", 6, 8)]
        );
    }

    #[test]
    fn handles_partially_overlapping_multiline_section_headers() {
        let model = lines(&[
            "// ================",
            "// Major Section 1",
            "// ================",
            "// --------",
            "// Subsection 1.1",
            "// --------",
            "// ================",
            "// Major Section 2",
            "// ================",
        ]);
        assert_eq!(
            summary(&marks(&model, DASHED_BANNER)),
            [
                ("Major Section 1", 1, 3),
                ("Subsection 1.1", 4, 6),
                ("Major Section 2", 7, 9)
            ]
        );
    }

    fn with_comments(
        model: &[String],
        pattern: &str,
        comment: (&str, &str),
    ) -> Vec<(usize, String, bool)> {
        find_section_headers(
            model,
            &FindOptions {
                region_start: None,
                mark_regex: Some(pattern),
                block_comment: Some(comment),
            },
        )
        .into_iter()
        .map(|header| {
            (
                header.start.line + 1,
                header.text,
                header.has_separator_line,
            )
        })
        .collect()
    }

    fn expected(headers: &[(usize, &str, bool)]) -> Vec<(usize, String, bool)> {
        headers
            .iter()
            .map(|&(line, text, separator)| (line, text.to_string(), separator))
            .collect()
    }

    #[test]
    fn strips_the_block_comment_end_token_from_mark_section_header_labels() {
        let model = lines(&[
            "<!-- MARK: Html Section -->",
            "/* MARK: - C Section */",
            "<!-- MARK: Spaced Section   -->   ",
            "<!-- MARK: -->",
            "<!-- MARK: - -->",
            "// MARK: Line Comment Section */ trailing",
            "// MARK: Regex /foo.*/",
            "/* closed */ // MARK: After Closed Comment */",
        ]);
        assert_eq!(
            with_comments(&model, MARK_SECTION_HEADER_REGEX, ("<!--", "-->")),
            expected(&[
                (1, "Html Section", false),
                (2, "C Section */", true),
                (3, "Spaced Section", false),
                (5, "", true),
                (6, "Line Comment Section */ trailing", false),
                (7, "Regex /foo.*/", false),
                (8, "After Closed Comment */", false),
            ])
        );
        assert_eq!(
            with_comments(&model, MARK_SECTION_HEADER_REGEX, ("/*", "*/")),
            expected(&[
                (1, "Html Section -->", false),
                (2, "C Section", true),
                (3, "Spaced Section   -->   ", false),
                (4, "->", true),
                (5, "-->", true),
                (6, "Line Comment Section */ trailing", false),
                (7, "Regex /foo.*/", false),
                (8, "After Closed Comment */", false),
            ])
        );
    }

    #[test]
    fn keeps_the_separator_when_the_block_comment_end_token_is_split_across_the_separator_and_the_label()
     {
        let model = lines(&["<!-- MARK: - -->", "<!-- MARK: -->"]);
        assert_eq!(
            with_comments(
                &model,
                r"\bMARK:\s*(?<separator>[- ]*)\s*(?<label>.*)$",
                ("<!--", "-->")
            ),
            expected(&[(1, "", true)])
        );
    }

    #[test]
    fn determines_the_block_comment_context_from_the_captured_text() {
        let model = lines(&["<!-- MARK: Section -->", "<!-- MARK: - -> -->"]);
        let comment = ("<!--", "-->");
        let texts = |pattern: &str| {
            with_comments(&model, pattern, comment)
                .into_iter()
                .map(|(_, text, separator)| (text, separator))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            texts(r"^<!--\s*MARK:\s*(?<label>.*)$"),
            [("Section".to_string(), false), ("- ->".to_string(), false)]
        );
        assert_eq!(
            texts(r"\bMARK:\s*(?<separator>-?)\s*(?<label>.*?)\s*-->$"),
            [("Section".to_string(), false), ("->".to_string(), true)]
        );
    }

    #[test]
    fn supports_identical_block_comment_start_and_end_tokens() {
        let model = lines(&[
            r#"""" MARK: Doc Section """"#,
            r#""""closed""" # MARK: Quote """"#,
        ]);
        let texts: Vec<String> =
            with_comments(&model, MARK_SECTION_HEADER_REGEX, (r#"""""#, r#"""""#))
                .into_iter()
                .map(|header| header.1)
                .collect();
        assert_eq!(texts, ["Doc Section", r#"Quote """"#]);
    }

    #[test]
    fn keeps_mark_section_header_labels_without_block_comment_tokens_unchanged() {
        let model = lines(&["<!-- MARK: Html Section -->"]);
        assert_eq!(
            summary(&marks(&model, MARK_SECTION_HEADER_REGEX))[0].0,
            "Html Section -->"
        );
        assert_eq!(
            with_comments(&model, r"\bMARK:\s*(?<label>\w+ \w+)", ("<!--", "-->"))[0].1,
            "Html Section"
        );
    }

    #[test]
    fn takes_region_section_header_labels_from_the_label_group_of_the_folding_start_marker() {
        let regions = |model: &[&str], start: &str| {
            let markers = RegionMarkers::new(start, "").expect("valid marker");
            find_section_headers(
                &lines(model),
                &FindOptions {
                    region_start: Some(&markers),
                    mark_regex: None,
                    block_comment: None,
                },
            )
            .into_iter()
            .map(|header| {
                (
                    header.text,
                    header.start.line + 1,
                    header.start.column + 1,
                    header.end.column + 1,
                )
            })
            .collect::<Vec<_>>()
        };
        let html = regions(
            &[
                "<!-- #region Html Section -->",
                "<!-- #region -->",
                "  <!--#region Indented-->",
            ],
            r"^\s*<!--\s*#?region\b\s*(?<label>.*?)\s*-->",
        );
        assert_eq!(
            html,
            [
                ("Html Section".to_string(), 1, 14, 26),
                ("Indented".to_string(), 3, 15, 23)
            ]
        );
        let css = regions(
            &["/* #region Css Section */", "/* #region */"],
            r"^\s*\/\*\s*#region\b\s*(?<label>.*?)\s*\*\/",
        );
        assert_eq!(css, [("Css Section".to_string(), 1, 12, 23)]);
        let typescript = regions(
            &["// #region Ts Section", "// #region"],
            r"^\s*//\s*#?region\b",
        );
        assert_eq!(typescript, [("Ts Section".to_string(), 1, 11, 22)]);
    }
}
