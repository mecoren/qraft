//! 缩进检测、转换、缩进参考线与尾随空白清理。
//!
//! `guess_indentation` / `indent_guides` / `active_indent_guide` 直接移植自
//! rscode `editor.rs` 与 `editor/indentation.rs`（Apache-2.0）。

use crate::config::Indentation;

/// 从行文本猜测缩进风格。默认值作为无法判断时的回退。
#[must_use]
pub fn guess_indentation(lines: &[String], default: Indentation) -> Indentation {
    const ALLOWED_TAB_SIZE_GUESSES: [usize; 7] = [2, 4, 6, 8, 3, 5, 7];
    const MAX_ALLOWED_TAB_SIZE_GUESS: usize = 8;
    let (mut lines_with_tabs, mut lines_with_spaces) = (0, 0);
    let mut previous_line: Vec<u16> = Vec::new();
    let mut previous_indentation = 0;
    let mut spaces_diff_count = [0usize; 9];
    for line in lines.iter().take(10_000) {
        let line: Vec<u16> = line.encode_utf16().collect();
        let Some(indentation) = line
            .iter()
            .position(|&c| c != u16::from(b' ') && c != u16::from(b'\t'))
        else {
            continue;
        };
        let tabs = line[..indentation]
            .iter()
            .filter(|&&c| c == u16::from(b'\t'))
            .count();
        if tabs > 0 {
            lines_with_tabs += 1;
        } else if indentation > 1 {
            lines_with_spaces += 1;
        }
        let diff = spaces_diff(&previous_line, previous_indentation, &line, indentation);
        if diff.looks_like_alignment && !(default.insert_spaces && default.tab_size == diff.spaces)
        {
            continue;
        }
        if diff.spaces <= MAX_ALLOWED_TAB_SIZE_GUESS {
            spaces_diff_count[diff.spaces] += 1;
        }
        previous_line = line;
        previous_indentation = indentation;
    }

    let insert_spaces = if lines_with_tabs == lines_with_spaces {
        default.insert_spaces
    } else {
        lines_with_tabs < lines_with_spaces
    };
    let mut tab_size = default.tab_size;
    if insert_spaces {
        let mut best_score = 0;
        for size in ALLOWED_TAB_SIZE_GUESSES {
            if spaces_diff_count[size] > best_score {
                best_score = spaces_diff_count[size];
                tab_size = size;
            }
        }
        if tab_size == 4
            && spaces_diff_count[4] > 0
            && spaces_diff_count[2] > 0
            && spaces_diff_count[2] * 3 >= spaces_diff_count[4] * 2
        {
            tab_size = 2;
        }
    }
    Indentation {
        tab_size,
        indent_size: None,
        insert_spaces,
    }
}

struct SpacesDiff {
    spaces: usize,
    looks_like_alignment: bool,
}

fn spaces_diff(a: &[u16], a_length: usize, b: &[u16], b_length: usize) -> SpacesDiff {
    let none = SpacesDiff {
        spaces: 0,
        looks_like_alignment: false,
    };
    let space = u16::from(b' ');
    let common = a[..a_length]
        .iter()
        .zip(&b[..b_length])
        .take_while(|(x, y)| x == y)
        .count();
    let count = |slice: &[u16]| {
        (
            slice.iter().filter(|&&c| c == space).count(),
            slice.iter().filter(|&&c| c != space).count(),
        )
    };
    let (a_spaces, a_tabs) = count(&a[common..a_length]);
    let (b_spaces, b_tabs) = count(&b[common..b_length]);
    if (a_spaces > 0 && a_tabs > 0) || (b_spaces > 0 && b_tabs > 0) {
        return none;
    }
    let tabs_diff = a_tabs.abs_diff(b_tabs);
    let spaces = a_spaces.abs_diff(b_spaces);
    if tabs_diff == 0 {
        let looks_like_alignment = spaces > 0
            && b_spaces >= 1
            && b_spaces - 1 < a.len()
            && b_spaces < b.len()
            && b[b_spaces] != space
            && a[b_spaces - 1] == space
            && a.last() == Some(&u16::from(b','));
        return SpacesDiff {
            spaces,
            looks_like_alignment,
        };
    }
    if spaces % tabs_diff == 0 {
        return SpacesDiff {
            spaces: spaces / tabs_diff,
            looks_like_alignment: false,
        };
    }
    none
}

/// 从文本检测缩进；没有任何缩进信息时返回 `None`。
#[must_use]
pub fn detect_indentation(text: &str) -> Option<Indentation> {
    let lines: Vec<String> = text.lines().take(10_000).map(str::to_string).collect();
    let has_indented = lines.iter().any(|line| {
        let trimmed = line.trim_start_matches([' ', '\t']);
        !trimmed.is_empty() && trimmed.len() != line.len()
    });
    if !has_indented {
        return None;
    }
    Some(guess_indentation(&lines, Indentation::default()))
}

/// 每行的缩进层级，空行取周围行的层级。
#[must_use]
pub fn indent_guides(
    lines: &[String],
    tab_size: usize,
    indent_size: usize,
    off_side: bool,
) -> Vec<usize> {
    let indent_size = indent_size.max(1);
    let mut levels = Vec::with_capacity(lines.len());
    let mut previous_indent = None;
    for (index, line) in lines.iter().enumerate() {
        let Some(indent) = indent_level(line, tab_size) else {
            continue;
        };
        let level = indent.div_ceil(indent_size);
        if levels.len() < index {
            let blank_level = match previous_indent {
                Some(above) if above < indent => 1 + above / indent_size,
                Some(above) if above == indent || off_side => level,
                Some(_) => 1 + indent / indent_size,
                None => 0,
            };
            levels.resize(index, blank_level);
        }
        levels.push(level);
        previous_indent = Some(indent);
    }
    levels.resize(lines.len(), 0);
    levels
}

/// `computeIndentLevel`：行的缩进列数，纯空白行为 `None`。
fn indent_level(line: &str, tab_size: usize) -> Option<usize> {
    let tab_size = tab_size.max(1);
    let mut indent = 0;
    for &byte in line.as_bytes() {
        match byte {
            b' ' => indent += 1,
            b'\t' => indent = indent - indent % tab_size + tab_size,
            // 任何非空白字节（含 UTF-8 多字节首字节）都表示缩进结束。
            _ => return Some(indent),
        }
    }
    None
}

/// 光标所在行对应的活动缩进参考线（0 基闭区间与层级）。
#[must_use]
pub fn active_indent_guide(
    levels: &[usize],
    line: usize,
) -> (std::ops::RangeInclusive<usize>, usize) {
    active_indent_range(levels.len(), line, |index| levels[index])
}

/// 不分配整篇缩进层级表的活动缩进参考线：按光标附近按需解析行缩进，
/// 避免每次编辑都为 10 万行文档重建整张 `levels` 表。
#[must_use]
pub fn active_indent_guide_for_lines(
    lines: &[String],
    tab_size: usize,
    indent_size: usize,
    line: usize,
    off_side: bool,
) -> (std::ops::RangeInclusive<usize>, usize) {
    let indent_size = indent_size.max(1);
    active_indent_range(lines.len(), line, |index| {
        if let Some(indent) = indent_level(&lines[index], tab_size) {
            return indent.div_ceil(indent_size);
        }
        let Some(above) = (0..index)
            .rev()
            .find_map(|i| indent_level(&lines[i], tab_size))
        else {
            return 0;
        };
        let Some(indent) = (index + 1..lines.len()).find_map(|i| indent_level(&lines[i], tab_size))
        else {
            return 0;
        };
        let level = indent.div_ceil(indent_size);
        if above < indent {
            1 + above / indent_size
        } else if above == indent || off_side {
            level
        } else {
            1 + indent / indent_size
        }
    })
}

fn active_indent_range(
    len: usize,
    line: usize,
    mut level_at: impl FnMut(usize) -> usize,
) -> (std::ops::RangeInclusive<usize>, usize) {
    if len == 0 {
        return (0..=0, 0);
    }
    let line = line.min(len - 1);
    let initial = level_at(line);
    let (mut start, mut end, indent, up, down) =
        if line + 1 < len && level_at(line + 1) == initial + 1 {
            (line + 1, line + 1, initial + 1, false, true)
        } else if line > 0 && level_at(line - 1) == initial + 1 {
            (line - 1, line - 1, initial + 1, true, false)
        } else if initial == 0 {
            return (line..=line, 0);
        } else {
            (line, line, initial, true, true)
        };
    while up && start > 0 && level_at(start - 1) >= indent {
        start -= 1;
    }
    while down && end + 1 < len && level_at(end + 1) >= indent {
        end += 1;
    }
    (start..=end, indent)
}

/// 将整段文本的前导空白在空格与 Tab 间转换。
#[must_use]
pub fn convert_indentation(text: &str, to_spaces: bool, tab_size: usize) -> String {
    let tab_size = tab_size.max(1);
    let mut out = String::with_capacity(text.len());
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        out.push_str(&convert_line_indentation(line, to_spaces, tab_size));
    }
    out
}

/// 转换单行前导缩进。
#[must_use]
pub fn convert_line_indentation(line: &str, to_spaces: bool, tab_size: usize) -> String {
    let tab_size = tab_size.max(1);
    let indentation_end = line.find(|c| c != ' ' && c != '\t').unwrap_or(line.len());
    if indentation_end == 0 {
        return line.to_string();
    }
    let (indentation, rest) = line.split_at(indentation_end);
    let spaces = " ".repeat(tab_size);
    let converted = if to_spaces {
        indentation.replace('\t', &spaces)
    } else {
        indentation.replace(&spaces, "\t")
    };
    format!("{converted}{rest}")
}

/// 删除每行行尾空白，保留行尾换行。
#[must_use]
pub fn trim_trailing_whitespace(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            out.push('\n');
        }
        out.push_str(line.trim_end_matches([' ', '\t']));
    }
    out
}

/// 在 `line` 末尾回车后，应插入到新行的缩进。
///
/// 在上一行缩进基础上额外缩进一层的情形：以 `{` / `[` / `(` 或语言块起始符号
/// `:` 结尾；输入右括号时减少一层由调用方通过 `dedent_for_closing` 处理。
#[must_use]
pub fn indent_for_new_line(line: &str, indentation: Indentation) -> String {
    let trimmed_end = line.trim_end();
    let base: String = line
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    let opens_block = trimmed_end.ends_with(['{', '[', '(', ':']);
    if opens_block {
        format!("{base}{}", indentation.unit())
    } else {
        base
    }
}

/// 输入闭括号/`}` 时当前行应回退的缩进层级（返回新的前导空白）。
#[must_use]
pub fn dedent_for_closing(line_before_cursor: &str, indentation: Indentation) -> Option<String> {
    let trimmed = line_before_cursor.trim();
    if !matches!(trimmed.chars().next_back(), Some('}' | ']' | ')')) {
        return None;
    }
    let indent: String = line_before_cursor
        .chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .collect();
    let unit = indentation.unit();
    if indent.len() >= unit.len() && indent.ends_with(&unit) {
        Some(indent[..indent.len() - unit.len()].to_string())
    } else {
        Some(indent)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guesses_spaces_and_tabs() {
        let spaces: Vec<String> = [
            "if a {",
            "    one();",
            "    if b {",
            "        two();",
            "    }",
            "}",
        ]
        .iter()
        .map(|line| (*line).to_string())
        .collect();
        let guess = guess_indentation(&spaces, Indentation::default());
        assert!(guess.insert_spaces);
        assert_eq!(guess.tab_size, 4);

        let tabs: Vec<String> = ["if a {", "\tone();", "\tif b {", "\t\ttwo();", "\t}", "}"]
            .iter()
            .map(|line| (*line).to_string())
            .collect();
        let guess = guess_indentation(&tabs, Indentation::default());
        assert!(!guess.insert_spaces);
    }

    #[test]
    fn converts_between_spaces_and_tabs() {
        let text = "if a {\n    one();\n\t}\n";
        assert_eq!(
            convert_indentation(text, false, 4),
            "if a {\n\tone();\n\t}\n"
        );
        assert_eq!(convert_indentation("a\n\tb\n", true, 4), "a\n    b\n");
    }

    #[test]
    fn indent_guides_assign_levels() {
        let lines: Vec<String> = ["a", "  b", "", "  c", "    d"]
            .iter()
            .map(|line| (*line).to_string())
            .collect();
        assert_eq!(indent_guides(&lines, 4, 2, false), vec![0, 1, 1, 1, 2]);
    }

    #[test]
    fn lazy_active_indent_matches_precomputed_levels() {
        let docs = [
            vec![
                "fn main() {",
                "    let x = 1;",
                "",
                "    if x > 0 {",
                "        run();",
                "    }",
                "}",
            ],
            vec!["", "a", "    b", "", "", "  c", "", "d", ""],
            vec!["\tif a {", "\t\tb();", "\t}"],
        ];
        for lines in docs {
            let lines: Vec<String> = lines.into_iter().map(str::to_string).collect();
            for off_side in [false, true] {
                let levels = indent_guides(&lines, 4, 2, off_side);
                for line in 0..=lines.len() {
                    assert_eq!(
                        active_indent_guide_for_lines(&lines, 4, 2, line, off_side),
                        active_indent_guide(&levels, line),
                        "line {line} off_side={off_side} lines={lines:?}"
                    );
                }
            }
        }
        assert_eq!(
            active_indent_guide_for_lines(&[], 4, 2, 0, false),
            (0..=0, 0)
        );
    }

    #[test]
    fn trims_only_trailing_whitespace() {
        assert_eq!(trim_trailing_whitespace("a  \n\t b \t\n"), "a\n\t b\n");
    }

    #[test]
    fn auto_indent_after_block_opener() {
        let indent = Indentation {
            tab_size: 2,
            indent_size: None,
            insert_spaces: true,
        };
        assert_eq!(indent_for_new_line("  fn x() {", indent), "    ");
        assert_eq!(indent_for_new_line("  let x = 1;", indent), "  ");
        assert_eq!(dedent_for_closing("    }", indent).as_deref(), Some("  "));
    }
}
