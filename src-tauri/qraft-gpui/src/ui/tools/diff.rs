//! 行级 diff 引擎与对齐行渲染（文本比较工具与编辑器对比视图共用）。

#![allow(clippy::option_if_let_else)]

use gpui::component::ActiveTheme;
use gpui::{
    AnyElement, App, Hsla, IntoElement, ParentElement, SharedString, Styled, div, px,
    transparent_black,
};
use similar::{Algorithm, ChangeTag, DiffOp, TextDiff};

/// 差异行高度（`uniform_list` 要求逐行等高）。
pub(super) const ROW_HEIGHT: f32 = 20.;
/// 行号槽宽度。
pub(super) const GUTTER_WIDTH: f32 = 40.;

/// 比较选项（与 Tauri 版三个 ignore 开关一一对应）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct DiffOptions {
    pub ignore_whitespace: bool,
    pub ignore_case: bool,
    pub ignore_eol: bool,
}

/// 差异统计：新增 / 删除 / 未变更行数。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct DiffStats {
    pub added: usize,
    pub removed: usize,
    pub unchanged: usize,
}

/// 差异行类型：决定两侧背景色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RowKind {
    Equal,
    Delete,
    Insert,
    Replace,
}

/// 单侧单元格：行号（1-based）、展示文本与差异标签。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DiffCell {
    pub line_no: usize,
    pub text: String,
    pub tag: ChangeTag,
}

/// 对齐后的差异行：Equal 两侧都有，Delete 仅左，Insert 仅右，
/// Replace 为替换块内左右配对行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DiffRow {
    pub left: Option<DiffCell>,
    pub right: Option<DiffCell>,
    pub kind: RowKind,
}

/// 一次比较的完整结果。
pub(super) struct DiffResult {
    pub rows: Vec<DiffRow>,
    pub stats: DiffStats,
    pub patch: String,
}

/// 按 `similar` 的行切分口径（`\r\n`、`\n`、孤立 `\r` 均为行终止符）切出展示行；
/// 行尾终止符不进入展示文本，行数与 `TextDiff::diff_lines` 的 token 数一致。
fn split_lines(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut lines = Vec::new();
    let mut start = 0;
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'\r' => {
                lines.push(text[start..index].to_string());
                index += 1;
                if index < bytes.len() && bytes[index] == b'\n' {
                    index += 1;
                }
                start = index;
            }
            b'\n' => {
                lines.push(text[start..index].to_string());
                index += 1;
                start = index;
            }
            _ => index += 1,
        }
    }

    if start < bytes.len() {
        lines.push(text[start..].to_string());
    }
    lines
}

/// 规范化待比较文本：逐行裁剪 / 小写化，并按选项决定 CRLF 是否保留。
/// 保留行终止符结构，使 `similar` 切出的 token 数与 `split_lines` 一致。
fn normalize_for_compare(text: &str, options: DiffOptions) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut start = 0;
    let mut index = 0;

    while index < bytes.len() {
        let (end, terminator_len, crlf) = match bytes[index] {
            b'\r' if index + 1 < bytes.len() && bytes[index + 1] == b'\n' => (index, 2, true),
            b'\r' | b'\n' => (index, 1, false),
            _ => {
                index += 1;
                continue;
            }
        };
        push_compare_line(&mut out, &text[start..end], Some(crlf), options);
        index += terminator_len;
        start = index;
    }

    if start < bytes.len() {
        push_compare_line(&mut out, &text[start..], None, options);
    }
    out
}

/// 追加一行规范化内容与终止符；忽略 EOL 时统一写 `\n`。
fn push_compare_line(out: &mut String, line: &str, crlf: Option<bool>, options: DiffOptions) {
    let line = if options.ignore_whitespace {
        line.trim_end()
    } else {
        line
    };
    if options.ignore_case {
        out.push_str(&line.to_lowercase());
    } else {
        out.push_str(line);
    }
    match crlf {
        Some(true) if !options.ignore_eol => out.push_str("\r\n"),
        Some(_) => out.push('\n'),
        None => {}
    }
}

/// 构造单侧单元格（越界兜底为空文本，正常输入不会触发）。
fn make_cell(lines: &[String], index: usize, tag: ChangeTag) -> DiffCell {
    DiffCell {
        line_no: index + 1,
        text: lines.get(index).cloned().unwrap_or_default(),
        tag,
    }
}

/// 计算对齐差异行、统计与统一格式补丁。
///
/// 对齐规则：Equal 逐行两侧配对；Delete 仅左；Insert 仅右；Replace 块内
/// 前 `min(old_len, new_len)` 行左右配对，余量为纯删 / 纯增。
pub(super) fn compute_diff(old: &str, new: &str, options: DiffOptions) -> DiffResult {
    let old_cmp = normalize_for_compare(old, options);
    let new_cmp = normalize_for_compare(new, options);
    let old_lines = split_lines(old);
    let new_lines = split_lines(new);
    let diff = TextDiff::configure()
        .algorithm(Algorithm::Myers)
        .diff_lines(&old_cmp, &new_cmp);

    let mut rows = Vec::new();
    let mut stats = DiffStats::default();

    for op in diff.ops() {
        match *op {
            DiffOp::Equal {
                old_index,
                new_index,
                len,
            } => {
                stats.unchanged += len;
                for offset in 0..len {
                    rows.push(DiffRow {
                        left: Some(make_cell(&old_lines, old_index + offset, ChangeTag::Equal)),
                        right: Some(make_cell(&new_lines, new_index + offset, ChangeTag::Equal)),
                        kind: RowKind::Equal,
                    });
                }
            }
            DiffOp::Delete {
                old_index, old_len, ..
            } => {
                stats.removed += old_len;
                for offset in 0..old_len {
                    rows.push(DiffRow {
                        left: Some(make_cell(&old_lines, old_index + offset, ChangeTag::Delete)),
                        right: None,
                        kind: RowKind::Delete,
                    });
                }
            }
            DiffOp::Insert {
                new_index, new_len, ..
            } => {
                stats.added += new_len;
                for offset in 0..new_len {
                    rows.push(DiffRow {
                        left: None,
                        right: Some(make_cell(&new_lines, new_index + offset, ChangeTag::Insert)),
                        kind: RowKind::Insert,
                    });
                }
            }
            DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                stats.removed += old_len;
                stats.added += new_len;
                let paired = old_len.min(new_len);
                for offset in 0..paired {
                    rows.push(DiffRow {
                        left: Some(make_cell(&old_lines, old_index + offset, ChangeTag::Delete)),
                        right: Some(make_cell(&new_lines, new_index + offset, ChangeTag::Insert)),
                        kind: RowKind::Replace,
                    });
                }
                for offset in paired..old_len {
                    rows.push(DiffRow {
                        left: Some(make_cell(&old_lines, old_index + offset, ChangeTag::Delete)),
                        right: None,
                        kind: RowKind::Delete,
                    });
                }
                for offset in paired..new_len {
                    rows.push(DiffRow {
                        left: None,
                        right: Some(make_cell(&new_lines, new_index + offset, ChangeTag::Insert)),
                        kind: RowKind::Insert,
                    });
                }
            }
        }
    }

    let patch = diff
        .unified_diff()
        .header("original", "modified")
        .to_string();

    DiffResult { rows, stats, patch }
}

/// 差异行渲染调色板（主题 token 转成具体的 Hsla，便于闭包捕获）。
pub(super) struct RowPalette {
    pub delete_bg: Hsla,
    pub insert_bg: Hsla,
    pub empty_bg: Hsla,
    pub foreground: Hsla,
    pub muted_foreground: Hsla,
    pub danger: Hsla,
    pub success: Hsla,
    pub border: Hsla,
    pub mono: SharedString,
}

impl RowPalette {
    pub fn new(cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            delete_bg: theme.danger.opacity(0.14),
            insert_bg: theme.success.opacity(0.14),
            empty_bg: theme.muted.opacity(0.3),
            foreground: theme.foreground,
            muted_foreground: theme.muted_foreground,
            danger: theme.danger,
            success: theme.success,
            border: theme.border,
            mono: theme.mono_font_family.clone(),
        }
    }
}

/// 渲染一条对齐差异行：左右等宽两列，中间 1px 分隔线。
pub(super) fn render_row(row: &DiffRow, palette: &RowPalette) -> AnyElement {
    let left_bg = if row.left.is_none() {
        palette.empty_bg
    } else if matches!(row.kind, RowKind::Delete | RowKind::Replace) {
        palette.delete_bg
    } else {
        transparent_black()
    };
    let right_bg = if row.right.is_none() {
        palette.empty_bg
    } else if matches!(row.kind, RowKind::Insert | RowKind::Replace) {
        palette.insert_bg
    } else {
        transparent_black()
    };

    div()
        .flex()
        .items_center()
        .h(px(ROW_HEIGHT))
        .w_full()
        .min_w_0()
        .child(render_cell(row.left.as_ref(), left_bg, palette))
        .child(div().w(px(1.)).h_full().bg(palette.border.opacity(0.5)))
        .child(render_cell(row.right.as_ref(), right_bg, palette))
        .into_any_element()
}

/// 渲染单侧单元格：40px 行号槽 + 等宽单行文本（超宽省略）。
fn render_cell(cell: Option<&DiffCell>, background: Hsla, palette: &RowPalette) -> AnyElement {
    let mut container = div()
        .flex()
        .items_center()
        .flex_1()
        .min_w_0()
        .h_full()
        .overflow_hidden()
        .bg(background);

    if let Some(cell) = cell {
        let gutter_color = match cell.tag {
            ChangeTag::Delete => palette.danger,
            ChangeTag::Insert => palette.success,
            ChangeTag::Equal => palette.muted_foreground,
        };
        container = container
            .child(
                div()
                    .w(px(GUTTER_WIDTH))
                    .flex_shrink_0()
                    .pr(px(6.))
                    .text_right()
                    .text_size(px(10.))
                    .font_family(palette.mono.clone())
                    .text_color(gutter_color)
                    .child(cell.line_no.to_string()),
            )
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .text_size(px(12.))
                    .font_family(palette.mono.clone())
                    .text_color(palette.foreground)
                    .child(cell.text.clone()),
            );
    }

    container.into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equal_inputs_pair_every_line() {
        let result = compute_diff("a\nb", "a\nb", DiffOptions::default());
        assert_eq!(result.rows.len(), 2);
        assert!(result.rows.iter().all(|row| row.kind == RowKind::Equal));
        assert_eq!(result.stats.unchanged, 2);
        assert_eq!(result.stats.added, 0);
        assert_eq!(result.stats.removed, 0);
    }

    #[test]
    fn replace_rows_align_left_and_right() {
        let result = compute_diff("a\nb\nc", "a\nB\nc", DiffOptions::default());
        assert_eq!(result.rows.len(), 3);
        let row = &result.rows[1];
        assert_eq!(row.kind, RowKind::Replace);
        assert_eq!(row.left.as_ref().map(|cell| cell.text.as_str()), Some("b"));
        assert_eq!(row.right.as_ref().map(|cell| cell.text.as_str()), Some("B"));
        assert_eq!(row.left.as_ref().map(|cell| cell.line_no), Some(2));
        assert_eq!(row.right.as_ref().map(|cell| cell.line_no), Some(2));
        assert_eq!(result.stats.added, 1);
        assert_eq!(result.stats.removed, 1);
        assert_eq!(result.stats.unchanged, 2);
    }

    #[test]
    fn insert_aligned_right_only() {
        let result = compute_diff("a\nc", "a\nb\nc", DiffOptions::default());
        assert_eq!(result.rows.len(), 3);
        let row = &result.rows[1];
        assert_eq!(row.kind, RowKind::Insert);
        assert!(row.left.is_none());
        assert_eq!(row.right.as_ref().map(|cell| cell.text.as_str()), Some("b"));
        assert_eq!(result.stats.added, 1);
        assert_eq!(result.stats.removed, 0);
    }

    #[test]
    fn delete_aligned_left_only() {
        let result = compute_diff("a\nb\nc", "a\nc", DiffOptions::default());
        assert_eq!(result.rows.len(), 3);
        let row = &result.rows[1];
        assert_eq!(row.kind, RowKind::Delete);
        assert!(row.right.is_none());
        assert_eq!(row.left.as_ref().map(|cell| cell.text.as_str()), Some("b"));
        assert_eq!(result.stats.removed, 1);
        assert_eq!(result.stats.added, 0);
    }

    #[test]
    fn ignore_case_makes_case_only_change_equal() {
        let options = DiffOptions {
            ignore_case: true,
            ..DiffOptions::default()
        };
        let result = compute_diff("Hello\nWorld", "hello\nworld", options);
        assert!(result.rows.iter().all(|row| row.kind == RowKind::Equal));
        assert_eq!(result.stats.added, 0);
        assert_eq!(result.stats.removed, 0);
    }

    #[test]
    fn ignore_whitespace_makes_trailing_space_change_equal() {
        let options = DiffOptions {
            ignore_whitespace: true,
            ..DiffOptions::default()
        };
        let result = compute_diff("a  \nb", "a\nb", options);
        assert!(result.rows.iter().all(|row| row.kind == RowKind::Equal));
        assert_eq!(result.stats.added, 0);
        assert_eq!(result.stats.removed, 0);
    }

    #[test]
    fn ignore_eol_normalizes_crlf() {
        let strict = compute_diff("a\r\nb", "a\nb", DiffOptions::default());
        assert!(strict.rows.iter().any(|row| row.kind != RowKind::Equal));
        assert_eq!(strict.stats.added, 1);
        assert_eq!(strict.stats.removed, 1);

        let relaxed = DiffOptions {
            ignore_eol: true,
            ..DiffOptions::default()
        };
        let result = compute_diff("a\r\nb", "a\nb", relaxed);
        assert!(result.rows.iter().all(|row| row.kind == RowKind::Equal));
        assert_eq!(result.stats.added, 0);
        assert_eq!(result.stats.removed, 0);
    }

    #[test]
    fn unified_patch_contains_markers() {
        let result = compute_diff("a\nb", "a\nc", DiffOptions::default());
        assert!(result.patch.contains("--- original"));
        assert!(result.patch.contains("+++ modified"));
        assert!(result.patch.contains("@@"));
        assert!(result.patch.contains("-b"));
        assert!(result.patch.contains("+c"));
    }
}
