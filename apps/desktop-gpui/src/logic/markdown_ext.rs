//! Markdown 扩展预处理（Rune 壳本地）：front matter 属性表、GitHub alerts 与任务清单勾选回写。
//!
//! rune-kit `Markdown` 仅启用 tables/strike/tasks；这里在不改上游的前提下做纯文本预处理，
//! 保持偏移映射可回溯到原始源码，供预览与 Rich 模式共用。

use crate::i18n::Lang;

const fn bi(lang: Lang, zh: &'static str, en: &'static str) -> &'static str {
    match lang {
        Lang::ZhCn => zh,
        Lang::EnUs => en,
    }
}

/// front matter 一条键值（只做一级 `key: value` 宽容提取，与 Tauri `stripFrontMatter` 同口径）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FrontMatterEntry {
    pub key: String,
    pub value: String,
}

/// 剥离首部 YAML front matter；返回（属性条目，正文切片）。未闭合时原样返回。
#[must_use]
pub fn split_front_matter(source: &str) -> (Option<Vec<FrontMatterEntry>>, &str) {
    let Some(first) = source.split_inclusive('\n').next() else {
        return (None, source);
    };
    if first.trim() != "---" {
        return (None, source);
    }
    let mut entries = Vec::new();
    let mut consumed = first.len();
    for line in source[first.len()..].split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed == "---" || trimmed == "..." {
            let body_start = consumed + line.len();
            return (Some(entries), &source[body_start..]);
        }
        if let Some((key, value)) = trimmed.split_once(':') {
            let key = key.trim();
            if !key.is_empty() && !key.starts_with('#') && !key.starts_with('-') {
                let value = value
                    .trim()
                    .trim_matches('"')
                    .trim_matches('\'')
                    .to_string();
                entries.push(FrontMatterEntry {
                    key: key.to_string(),
                    value,
                });
            }
        }
        consumed += line.len();
    }
    (None, source)
}

/// 把 `> [!NOTE]` 一类 GitHub alert 首行转成 `> **标签**`（runes-kit 支持 blockquote + 粗体）。
#[must_use]
pub fn transform_alerts(source: &str, lang: Lang) -> String {
    let mut out = String::with_capacity(source.len() + 32);
    let mut fence: Option<&'static str> = None;
    for line in source.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if let Some(marker) = fence {
            out.push_str(line);
            if trimmed.starts_with(marker) {
                fence = None;
            }
            continue;
        }
        if trimmed.starts_with("```") {
            fence = Some("```");
            out.push_str(line);
            continue;
        }
        if trimmed.starts_with("~~~") {
            fence = Some("~~~");
            out.push_str(line);
            continue;
        }
        let lower = line.to_ascii_lowercase();
        let mut replaced = false;
        for (tag, zh, en) in [
            ("note", "注意", "Note"),
            ("tip", "提示", "Tip"),
            ("important", "重要", "Important"),
            ("warning", "警告", "Warning"),
            ("caution", "小心", "Caution"),
        ] {
            let needle = format!("[!{tag}]");
            if let Some(pos) = lower.find(&needle) {
                out.push_str(&line[..pos]);
                out.push_str("**");
                out.push_str(bi(lang, zh, en));
                out.push_str("**");
                out.push_str(&line[pos + needle.len()..]);
                replaced = true;
                break;
            }
        }
        if !replaced {
            out.push_str(line);
        }
    }
    out
}

/// 预览预处理：剥离 front matter → 白名单内联 HTML 转换 → GitHub alert 标签化。
#[must_use]
pub fn preview_markdown(source: &str, lang: Lang) -> (Option<Vec<FrontMatterEntry>>, String) {
    let (front_matter, body) = split_front_matter(source);
    let converted = crate::logic::html::inline_html_to_markdown(body);
    (front_matter, transform_alerts(&converted, lang))
}

/// 列出源码中 GFM 任务清单 `[` 的字节偏移（跳过围栏代码；支持引用与有序/无序列表）。
#[must_use]
pub fn task_marker_offsets(source: &str) -> Vec<usize> {
    let mut offsets = Vec::new();
    let mut byte = 0_usize;
    let mut fence: Option<&'static str> = None;
    for line in source.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if let Some(marker) = fence {
            if trimmed.starts_with(marker) {
                fence = None;
            }
            byte += line.len();
            continue;
        }
        if trimmed.starts_with("```") {
            fence = Some("```");
            byte += line.len();
            continue;
        }
        if trimmed.starts_with("~~~") {
            fence = Some("~~~");
            byte += line.len();
            continue;
        }
        let mut rest = trimmed;
        while let Some(after) = rest.strip_prefix('>') {
            rest = after.trim_start();
        }
        let marker_len =
            if rest.starts_with("- ") || rest.starts_with("* ") || rest.starts_with("+ ") {
                2
            } else {
                let digits = rest.chars().take_while(char::is_ascii_digit).count();
                if digits > 0
                    && rest
                        .as_bytes()
                        .get(digits)
                        .is_some_and(|byte| *byte == b'.' || *byte == b')')
                    && rest.as_bytes().get(digits + 1) == Some(&b' ')
                {
                    digits + 2
                } else {
                    0
                }
            };
        if marker_len > 0 {
            let tail = &rest[marker_len..];
            let marker = tail.as_bytes();
            if marker.len() >= 3
                && marker[0] == b'['
                && marker[2] == b']'
                && matches!(marker[1], b' ' | b'x' | b'X' | b'~')
            {
                let prefix = line.len() - rest.len();
                offsets.push(byte + prefix + marker_len);
            }
        }
        byte += line.len();
    }
    offsets
}

/// 按任务标记出现顺序切换源码中的第 `ordinal` 个任务框（0 基）。
///
/// 预览渲染按块顺序遍历任务项，与 [`task_marker_offsets`] 的源码顺序一致。
#[must_use]
pub fn toggle_task_by_ordinal(source: &str, ordinal: usize, checked: bool) -> Option<String> {
    let offsets = task_marker_offsets(source);
    let offset = *offsets.get(ordinal)?;
    let index = offset + 1;
    let mut bytes = source.as_bytes().to_vec();
    if index >= bytes.len() {
        return None;
    }
    bytes[index] = if checked { b'x' } else { b' ' };
    String::from_utf8(bytes).ok()
}

/// 表格单元格在源码中的字节区间（不含周围空白）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableCellSpan {
    pub start: usize,
    pub end: usize,
}

/// 一张 GFM 表格的源码位置（`rows[0]` 为表头，不含分隔行）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TableSpan {
    pub rows: Vec<Vec<TableCellSpan>>,
}

/// 切分一行表格单元格，返回每格内容（已去首尾空白）的字节区间。
fn split_table_cells(line: &str) -> Vec<(usize, usize)> {
    let bytes = line.as_bytes();
    let mut pipes = Vec::new();
    let mut backslashes = 0_usize;
    for (index, &byte) in bytes.iter().enumerate() {
        if byte == b'\\' {
            backslashes += 1;
            continue;
        }
        if byte == b'|' && backslashes.is_multiple_of(2) {
            pipes.push(index);
        }
        backslashes = 0;
    }
    if pipes.is_empty() {
        return Vec::new();
    }
    let trimmed_start = line.len() - line.trim_start().len();
    let trimmed_end = line.trim_end().len();
    if trimmed_start >= trimmed_end {
        return Vec::new();
    }
    let starts_with_pipe = bytes.get(trimmed_start) == Some(&b'|');
    let mut raw = Vec::new();
    let mut start = if starts_with_pipe {
        trimmed_start + 1
    } else {
        trimmed_start
    };
    for &pipe in &pipes {
        if pipe < start {
            continue;
        }
        raw.push((start, pipe));
        start = pipe + 1;
    }
    if start < trimmed_end {
        raw.push((start, trimmed_end));
    }
    raw.into_iter()
        .map(|(start, end)| {
            let segment = &line[start..end];
            let content_start = start + (segment.len() - segment.trim_start().len());
            let content_end = end - (segment.len() - segment.trim_end().len());
            (content_start, content_end.max(content_start))
        })
        .collect()
}

fn is_table_delimiter(line: &str) -> bool {
    let cells = split_table_cells(line);
    !cells.is_empty()
        && cells.iter().all(|(start, end)| {
            let text = line[*start..*end].trim();
            let text = text.trim_start_matches(':').trim_end_matches(':');
            !text.is_empty() && text.chars().all(|ch| ch == '-')
        })
}

/// 扫描源码中的 GFM 表格（跳过围栏代码），按出现顺序返回表格与单元格区间。
#[must_use]
pub fn table_spans(source: &str) -> Vec<TableSpan> {
    let mut lines: Vec<(usize, &str)> = Vec::new();
    let mut fence: Option<&'static str> = None;
    let mut byte = 0_usize;
    for line in source.split_inclusive('\n') {
        let logical = line.strip_suffix('\n').unwrap_or(line);
        let logical = logical.strip_suffix('\r').unwrap_or(logical);
        let trimmed = logical.trim_start();
        if let Some(marker) = fence {
            if trimmed.starts_with(marker) {
                fence = None;
            }
            byte += line.len();
            continue;
        }
        if trimmed.starts_with("```") {
            fence = Some("```");
            byte += line.len();
            continue;
        }
        if trimmed.starts_with("~~~") {
            fence = Some("~~~");
            byte += line.len();
            continue;
        }
        lines.push((byte, logical));
        byte += line.len();
    }

    let mut tables = Vec::new();
    let mut index = 0_usize;
    while index + 1 < lines.len() {
        let (header_offset, header_line) = lines[index];
        let (_, delimiter_line) = lines[index + 1];
        if !header_line.contains('|') || !is_table_delimiter(delimiter_line) {
            index += 1;
            continue;
        }
        let mut rows = Vec::new();
        let header_cells = split_table_cells(header_line)
            .into_iter()
            .map(|(start, end)| TableCellSpan {
                start: header_offset + start,
                end: header_offset + end,
            })
            .collect::<Vec<_>>();
        if header_cells.is_empty() {
            index += 1;
            continue;
        }
        rows.push(header_cells);
        let mut row_index = index + 2;
        while row_index < lines.len() {
            let (offset, line) = lines[row_index];
            if line.trim().is_empty() || !line.contains('|') {
                break;
            }
            let cells = split_table_cells(line)
                .into_iter()
                .map(|(start, end)| TableCellSpan {
                    start: offset + start,
                    end: offset + end,
                })
                .collect::<Vec<_>>();
            if cells.is_empty() {
                break;
            }
            rows.push(cells);
            row_index += 1;
        }
        tables.push(TableSpan { rows });
        index = row_index;
    }
    tables
}

/// 读取第 `table` 张表第 `row` 行（0 为表头）第 `col` 列的源码文本。
#[must_use]
pub fn table_cell_text(source: &str, table: usize, row: usize, col: usize) -> Option<String> {
    let spans = table_spans(source);
    let cell = spans.get(table)?.rows.get(row)?.get(col)?;
    source.get(cell.start..cell.end).map(ToString::to_string)
}

/// 替换第 `table` 张表第 `row` 行第 `col` 列；保留原表格对齐与换行风格。
#[must_use]
pub fn replace_table_cell(
    source: &str,
    table: usize,
    row: usize,
    col: usize,
    value: &str,
) -> Option<String> {
    let spans = table_spans(source);
    let cell = spans.get(table)?.rows.get(row)?.get(col)?;
    let mut replacement = value.replace(['\r', '\n'], " ").replace('|', "\\|");
    replacement = replacement.trim().to_string();
    let mut out = String::with_capacity(source.len() + replacement.len());
    out.push_str(&source[..cell.start]);
    out.push_str(&replacement);
    out.push_str(&source[cell.end..]);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn front_matter_splits_and_keeps_body() {
        let source = "---
title: \"Qraft\"
tags: [a, b]
---
# Body
";
        let (entries, body) = split_front_matter(source);
        let entries = entries.expect("front matter");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].key, "title");
        assert_eq!(entries[0].value, "Qraft");
        assert_eq!(
            body,
            "# Body
"
        );
        assert!(
            split_front_matter(
                "# no fm
"
            )
            .0
            .is_none()
        );
        assert!(
            split_front_matter(
                "---
title: x
"
            )
            .0
            .is_none()
        );
    }

    #[test]
    fn alerts_transform_bilingual_and_skip_code() {
        let source = "> [!NOTE]
> body

```
> [!WARNING]
```
";
        let zh = transform_alerts(source, Lang::ZhCn);
        assert!(zh.contains("> **注意**"));
        assert!(zh.contains("> [!WARNING]"), "code fence untouched");
        let en = transform_alerts(
            "> [!tip] hi
",
            Lang::EnUs,
        );
        assert_eq!(
            en,
            "> **Tip** hi
"
        );
    }

    #[test]
    fn preview_strips_front_matter_and_converts_html_and_alerts() {
        let (entries, preview) = preview_markdown(
            "---
title: Demo
---
# H
<b>x</b>
> [!NOTE]
",
            Lang::EnUs,
        );
        assert_eq!(entries.expect("entries").len(), 1);
        assert!(preview.contains("# H"));
        assert!(preview.contains("**x**"));
        assert!(preview.contains("> **Note**"));
        assert!(!preview.contains("title: Demo"));
    }

    #[test]
    fn task_markers_toggle_by_ordinal_and_skip_fences() {
        let source = "```
- [ ] fenced
```
- [ ] one
  - [x] sub
";
        let offsets = task_marker_offsets(source);
        assert_eq!(offsets.len(), 2);
        let next = toggle_task_by_ordinal(source, 0, true).expect("toggle");
        assert!(next.contains("- [x] one"));
        let back = toggle_task_by_ordinal(&next, 1, false).expect("untoggle sub");
        assert!(back.contains("- [ ] sub"));
    }

    #[test]
    fn table_spans_and_replace_cell_preserve_aliases_and_crlf() {
        let source = "| A | B |\r\n| :- | -: |\r\n| one | two \\| pipe |\r\n\r\n```
| X | Y |
| - | - |
```\r\n";
        let spans = table_spans(source);
        assert_eq!(spans.len(), 1, "fenced table ignored");
        assert_eq!(spans[0].rows.len(), 2);
        assert_eq!(table_cell_text(source, 0, 0, 1).as_deref(), Some("B"));
        assert_eq!(
            table_cell_text(source, 0, 1, 1).as_deref(),
            Some("two \\| pipe")
        );
        let next = replace_table_cell(source, 0, 1, 0, "x|y\rz").expect("replace");
        assert!(next.contains("| x\\|y z | two \\| pipe |\r\n"));
        assert!(next.contains("| :- | -: |\r\n"), "alignment row untouched");
        assert!(next.contains("| X | Y |"), "fenced table untouched");
        assert!(replace_table_cell(source, 1, 0, 0, "x").is_none());
    }
}
