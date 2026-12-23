//! Markdown ↔ `rune-edit` 富文本模型的转换（Rune 壳所见即所得模式）。
//!
//! 支持：标题 H1–H6、段落、引用、无序/有序/任务列表（含嵌套）、围栏代码块（保留语言）、
//! 分隔线、粗体/斜体/删除线/行内代码/链接、图片（原子 pill）、行内/行间公式（原子 pill）、
//! GFM 表格（结构化行内编辑：`▦ 表头` / `▥ 数据行`，单元格以 ` │ ` 分隔）与 HTML 块
//! （编码为带 `qraft-html` 语言标记的可编辑代码块，写回时还原为原始 HTML 块）。

use std::collections::BTreeSet;
use std::fmt::Write as _;

use rune::{Block, HtmlOptions, HtmlPill, IMAGE_FALLBACK_LABEL, Mark, MarkRange, TextEdit};

use crate::logic::markdown::Block as MdBlock;

/// 表格表头行前缀（富文本模式内的可编辑表格编码）。
pub const TABLE_HEADER_PREFIX: &str = "▦ ";
/// 表格数据行前缀（富文本模式内的可编辑表格编码）。
pub const TABLE_ROW_PREFIX: &str = "▥ ";
/// 表格单元格分隔符（富文本模式内的可编辑表格编码）。
pub const TABLE_CELL_SEPARATOR: &str = " │ ";
/// 任务清单勾选 / 未勾选字形（列表项首部编码）。
pub const TASK_CHECKED: &str = "☑";
/// 任务清单未勾选字形。
pub const TASK_UNCHECKED: &str = "☐";
/// 图片 pill id 前缀（后接 Markdown 图片目标）。
pub const IMAGE_PILL_PREFIX: &str = "img:";
/// 行内公式 pill id 前缀（后接 LaTeX 源码）。
pub const INLINE_MATH_PILL_PREFIX: &str = "math:";
/// 行间公式 pill id 前缀（后接 LaTeX 源码）。
pub const DISPLAY_MATH_PILL_PREFIX: &str = "dmath:";
/// HTML 块在富文本模型中的代码块语言标记（写回 Markdown 时还原为原始 HTML 块）。
pub const HTML_BLOCK_LANG: &str = "qraft-html";

/// Rich 模式转换结果：富文本模型 + 按出现顺序的代码围栏语言。
pub struct RichDoc {
    pub edit: TextEdit,
    pub code_langs: Vec<String>,
}

/// Markdown 源码 → 富文本模型（HTML 块编码为可编辑 `qraft-html` 代码块）。
#[must_use]
pub fn markdown_to_rich(source: &str) -> RichDoc {
    let blocks = crate::logic::markdown::parse_markdown(source);
    let mut code_langs = Vec::new();
    collect_code_langs(&blocks, &mut code_langs);
    let html = blocks_to_rich_html(&blocks);
    let options = HtmlOptions::new().import_images(|src, alt| {
        Some(HtmlPill::from_alt(format!("{IMAGE_PILL_PREFIX}{src}"), alt))
    });
    let edit = TextEdit::from_html_with(&html, options);
    RichDoc { edit, code_langs }
}

fn collect_code_langs(blocks: &[MdBlock], out: &mut Vec<String>) {
    for block in blocks {
        match block {
            MdBlock::Code { language, .. } => out.push(language.clone()),
            MdBlock::Html(_) => out.push(HTML_BLOCK_LANG.to_string()),
            MdBlock::Quote(inner) => collect_code_langs(inner, out),
            MdBlock::List { items, .. } => {
                for item in items {
                    collect_code_langs(&item.blocks, out);
                }
            }
            _ => {}
        }
    }
}

/// 富文本专用 HTML 生成：在共享解析模型上补足任务勾选字形、公式/图片 pill 与表格行编码，
/// 保证 `rune-edit` 的 HTML 解析器可无损还原。
#[allow(clippy::format_push_string)]
fn blocks_to_rich_html(blocks: &[MdBlock]) -> String {
    let mut out = String::new();
    for (index, block) in blocks.iter().enumerate() {
        if matches!(block, MdBlock::Html(_))
            && index > 0
            && matches!(blocks[index - 1], MdBlock::Code { .. })
        {
            // 连续 `<pre>` 会被富文本模型合并为同一代码块，插入空段落保留边界。
            out.push_str("<p></p>\n");
        }
        match block {
            MdBlock::Heading { level, runs } => {
                let _ = writeln!(out, "<h{level}>{}</h{level}>", inline_html(runs));
            }
            MdBlock::Paragraph(runs) => {
                let _ = writeln!(out, "<p>{}</p>", inline_html(runs));
            }
            MdBlock::Code { language, text } => {
                let class = if language.is_empty() {
                    String::new()
                } else {
                    format!(" class=\"language-{}\"", escape_html(language))
                };
                let _ = writeln!(out, "<pre><code{class}>{}</code></pre>", escape_html(text));
            }
            MdBlock::Quote(inner) => {
                let _ = writeln!(
                    out,
                    "<blockquote>{}</blockquote>",
                    blocks_to_rich_html(inner)
                );
            }
            MdBlock::List {
                ordered,
                start,
                items,
            } => {
                let tag = if *ordered { "ol" } else { "ul" };
                if *ordered && *start > 1 {
                    let _ = writeln!(out, "<ol start=\"{start}\">");
                } else {
                    let _ = writeln!(out, "<{tag}>");
                }
                for item in items {
                    out.push_str("<li>");
                    let checked = item.checked;
                    let mut first = true;
                    for inner in &item.blocks {
                        match (first, checked, inner) {
                            (true, Some(flag), MdBlock::Paragraph(runs)) => {
                                let glyph = if flag { TASK_CHECKED } else { TASK_UNCHECKED };
                                let _ = write!(out, "<p>{glyph} {}</p>\n", inline_html(runs));
                            }
                            (true, Some(flag), other) => {
                                let glyph = if flag { TASK_CHECKED } else { TASK_UNCHECKED };
                                let _ = write!(out, "<p>{glyph} </p>\n");
                                out.push_str(&single_block_html(other));
                            }
                            (_, _, other) => out.push_str(&single_block_html(other)),
                        }
                        first = false;
                    }
                    out.push_str("</li>\n");
                }
                let _ = writeln!(out, "</{tag}>");
            }
            MdBlock::Table(table) => {
                let header = table
                    .header
                    .first()
                    .map(|row| row.join(TABLE_CELL_SEPARATOR))
                    .unwrap_or_default();
                let _ = writeln!(
                    out,
                    "<p>{}{}</p>",
                    TABLE_HEADER_PREFIX,
                    escape_html(&header)
                );
                for row in &table.rows {
                    let line = row.join(TABLE_CELL_SEPARATOR);
                    let _ = writeln!(out, "<p>{}{}</p>", TABLE_ROW_PREFIX, escape_html(&line));
                }
            }
            MdBlock::Rule => out.push_str("<hr>\n"),
            MdBlock::Math { latex } => {
                let label = format!("$${latex}$$");
                let id = format!("{DISPLAY_MATH_PILL_PREFIX}{latex}");
                let _ = writeln!(
                    out,
                    "<p><span data-pill=\"{}\">{}</span></p>",
                    escape_html(&id),
                    escape_html(&label)
                );
            }
            MdBlock::Html(html) => {
                let _ = writeln!(
                    out,
                    "<pre><code class=\"language-{HTML_BLOCK_LANG}\">{}</code></pre>",
                    escape_html(html)
                );
                if blocks
                    .get(index + 1)
                    .is_some_and(|next| matches!(next, MdBlock::Code { .. } | MdBlock::Html(_)))
                {
                    out.push_str("<p></p>\n");
                }
            }
        }
    }
    out
}

#[allow(clippy::format_push_string)]
fn single_block_html(block: &MdBlock) -> String {
    match block {
        MdBlock::Paragraph(runs) => format!("<p>{}</p>\n", inline_html(runs)),
        MdBlock::List { .. } | MdBlock::Quote(_) | MdBlock::Table(_) => {
            blocks_to_rich_html(std::slice::from_ref(block))
        }
        other => blocks_to_rich_html(std::slice::from_ref(other)),
    }
}

#[allow(clippy::format_push_string)]
fn inline_html(runs: &[crate::logic::markdown::InlineRun]) -> String {
    let mut out = String::new();
    for run in runs {
        if let Some(src) = run.image.as_ref() {
            let _ = write!(
                out,
                "<img src=\"{}\" alt=\"{}\">",
                escape_html(src),
                escape_html(&run.text)
            );
            continue;
        }
        if let Some(latex) = run.math.as_ref() {
            let id = format!("{INLINE_MATH_PILL_PREFIX}{latex}");
            let label = format!("${latex}$");
            let _ = write!(
                out,
                "<span data-pill=\"{}\">{}</span>",
                escape_html(&id),
                escape_html(&label)
            );
            continue;
        }
        let mut text = escape_html(&run.text);
        if run.code {
            text = format!("<code>{text}</code>");
        }
        if run.bold {
            text = format!("<strong>{text}</strong>");
        }
        if run.italic {
            text = format!("<em>{text}</em>");
        }
        if run.strike {
            text = format!("<del>{text}</del>");
        }
        if let Some(link) = run.link.as_ref() {
            let _ = write!(out, "<a href=\"{}\">{text}</a>", escape_html(link));
            continue;
        }
        out.push_str(&text);
    }
    out
}

fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

/// 富文本模型 → Markdown 源码（代码围栏语言按 `code_langs` 顺序回填）。
#[must_use]
pub fn rich_to_markdown(edit: &TextEdit, code_langs: &[String]) -> String {
    let text = &edit.text;
    let paragraphs = edit.paragraphs();
    let marks = edit.marks();
    let mut out = String::with_capacity(text.len() + 32);
    let mut code_index = 0_usize;
    let mut index = 0_usize;
    while index < paragraphs.len() {
        let paragraph = &paragraphs[index];
        match paragraph.block {
            Block::Code => {
                let mut lines = Vec::new();
                while index < paragraphs.len() && paragraphs[index].block == Block::Code {
                    let range = paragraphs[index].range.clone();
                    lines.push(text.get(range).unwrap_or(""));
                    index += 1;
                }
                let language = code_langs.get(code_index).map_or("", String::as_str);
                code_index += 1;
                let body = lines.join(
                    "
",
                );
                ensure_blank(&mut out);
                if language == HTML_BLOCK_LANG {
                    // HTML 块：还原为原始 HTML 块，不写代码围栏。
                    out.push_str(&body);
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                } else {
                    let fence = if body.contains("```") { "````" } else { "```" };
                    let _ = writeln!(out, "{fence}{language}");
                    out.push_str(&body);
                    if !out.ends_with('\n') {
                        out.push('\n');
                    }
                    let _ = writeln!(out, "{fence}");
                }
            }
            Block::Rule => {
                ensure_blank(&mut out);
                out.push_str("---\n");
                index += 1;
            }
            Block::Heading(level) => {
                ensure_blank(&mut out);
                for _ in 0..level.clamp(1, 6) {
                    out.push('#');
                }
                out.push(' ');
                out.push_str(&render_inline(text, paragraph.range.clone(), marks));
                out.push('\n');
                index += 1;
            }
            Block::Quote => {
                ensure_blank(&mut out);
                while index < paragraphs.len() && paragraphs[index].block == Block::Quote {
                    let range = paragraphs[index].range.clone();
                    out.push_str("> ");
                    out.push_str(&render_inline(text, range, marks));
                    out.push('\n');
                    index += 1;
                }
            }
            Block::Bullet(_) | Block::Numbered(_) => {
                ensure_blank(&mut out);
                let mut group = Vec::new();
                while index < paragraphs.len()
                    && matches!(
                        paragraphs[index].block,
                        Block::Bullet(_) | Block::Numbered(_)
                    )
                {
                    group.push(paragraphs[index].clone());
                    index += 1;
                }
                for item in group {
                    let item_level = match item.block {
                        Block::Bullet(l) | Block::Numbered(l) => usize::from(l.min(3)),
                        _ => 0,
                    };
                    let marker = if matches!(item.block, Block::Numbered(_)) {
                        "1. "
                    } else {
                        "- "
                    };
                    for _ in 0..item_level {
                        out.push_str("  ");
                    }
                    out.push_str(marker);
                    let raw = text.get(item.range.clone()).unwrap_or("");
                    let (task, content_start) = task_prefix(raw, item.range.start);
                    if let Some(checked) = task {
                        out.push_str(if checked { "[x] " } else { "[ ] " });
                    }
                    let content_end = item.range.end;
                    let content_range = content_start..content_end;
                    out.push_str(&render_inline(text, content_range, marks));
                    out.push('\n');
                }
            }
            Block::Paragraph => {
                // 表格行编码：`▦ ` 表头 + 连续 `▥ ` 数据行 → 还原 GFM 表格。
                if is_table_header(text, paragraph.range.clone()) {
                    let header_range = paragraph.range.clone();
                    ensure_blank(&mut out);
                    out.push_str(&render_table(text, header_range, &paragraphs, &mut index));
                    continue;
                }
                // 行间公式：整段只含一个 `dmath:` pill 时还原 `$$ … $$`。
                if let Some(latex) = display_math_only(text, paragraph.range.clone(), marks) {
                    ensure_blank(&mut out);
                    out.push_str("$$\n");
                    out.push_str(latex.trim());
                    out.push_str("\n$$\n");
                    index += 1;
                    continue;
                }
                let rendered = render_inline(text, paragraph.range.clone(), marks);
                if rendered.trim().is_empty() {
                    if !out.is_empty() && !out.ends_with("\n\n") {
                        out.push('\n');
                    }
                } else if paragraph.soft_break && out.ends_with('\n') && !out.ends_with("\n\n") {
                    out.pop();
                    out.push_str("  \n");
                    out.push_str(&rendered);
                    out.push('\n');
                } else {
                    ensure_blank(&mut out);
                    out.push_str(&rendered);
                    out.push('\n');
                }
                index += 1;
            }
        }
    }
    out.trim_end().to_string()
}

/// 识别列表项首部的任务勾选字形，返回（勾选状态，正文起始字节）。
fn task_prefix(raw: &str, base: usize) -> (Option<bool>, usize) {
    if let Some(rest) = raw.strip_prefix(TASK_CHECKED) {
        let skip = TASK_CHECKED.len() + usize::from(rest.starts_with(' '));
        return (Some(true), base + skip);
    }
    if let Some(rest) = raw.strip_prefix(TASK_UNCHECKED) {
        let skip = TASK_UNCHECKED.len() + usize::from(rest.starts_with(' '));
        return (Some(false), base + skip);
    }
    (None, base)
}

fn is_table_header(text: &str, range: std::ops::Range<usize>) -> bool {
    text.get(range)
        .is_some_and(|raw| raw.starts_with(TABLE_HEADER_PREFIX))
}

/// 把 `▦` 表头段落 + 连续 `▥` 数据行段落序列化为 GFM 表格，并推进 `index`。
fn render_table(
    text: &str,
    header_range: std::ops::Range<usize>,
    paragraphs: &[rune::ParagraphInfo],
    index: &mut usize,
) -> String {
    let header_raw = text.get(header_range).unwrap_or("");
    let header = split_table_row(header_raw, TABLE_HEADER_PREFIX);
    let mut rows = Vec::new();
    let mut cursor = *index + 1;
    while let Some(next) = paragraphs.get(cursor) {
        if next.block != Block::Paragraph {
            break;
        }
        let Some(raw) = text.get(next.range.clone()) else {
            break;
        };
        if !raw.starts_with(TABLE_ROW_PREFIX) {
            break;
        }
        rows.push(split_table_row(raw, TABLE_ROW_PREFIX));
        cursor += 1;
    }
    *index = cursor;
    let mut out = String::new();
    ensure_blank(&mut out);
    out.push_str("| ");
    out.push_str(
        &header
            .iter()
            .map(|cell| escape_table_cell(cell))
            .collect::<Vec<_>>()
            .join(" | "),
    );
    out.push_str(" |\n| ");
    out.push_str(&vec!["---"; header.len().max(1)].join(" | "));
    out.push_str(" |\n");
    for row in rows {
        out.push_str("| ");
        out.push_str(
            &row.iter()
                .map(|cell| escape_table_cell(cell))
                .collect::<Vec<_>>()
                .join(" | "),
        );
        out.push_str(" |\n");
    }
    out
}

fn split_table_row(raw: &str, prefix: &str) -> Vec<String> {
    raw.trim()
        .strip_prefix(prefix)
        .unwrap_or_else(|| raw.trim())
        .split(TABLE_CELL_SEPARATOR)
        .map(|cell| cell.trim().to_string())
        .collect()
}

fn escape_table_cell(cell: &str) -> String {
    cell.replace('|', "\\|").replace('\n', " ")
}

/// 整段仅为单个 `dmath:` pill 时返回 LaTeX 源码。
fn display_math_only(
    text: &str,
    range: std::ops::Range<usize>,
    marks: &[MarkRange],
) -> Option<String> {
    let pills: Vec<&MarkRange> = marks
        .iter()
        .filter(
            |mark| matches!(&mark.mark, Mark::Pill(id) if id.starts_with(DISPLAY_MATH_PILL_PREFIX)),
        )
        .filter(|mark| mark.start >= range.start && mark.end <= range.end)
        .collect();
    if pills.len() != 1 {
        return None;
    }
    let pill = pills[0];
    let before = text.get(range.start..pill.start)?.trim();
    let after = text.get(pill.end..range.end)?.trim();
    if !before.is_empty() || !after.is_empty() {
        return None;
    }
    let Mark::Pill(id) = &pill.mark else {
        return None;
    };
    let latex = id.strip_prefix(DISPLAY_MATH_PILL_PREFIX)?;
    (!latex.is_empty()).then(|| latex.to_string())
}

fn ensure_blank(out: &mut String) {
    if out.is_empty() || out.ends_with("\n\n") {
        return;
    }
    if out.ends_with('\n') {
        out.push('\n');
    } else {
        out.push_str("\n\n");
    }
}

fn render_inline(text: &str, range: std::ops::Range<usize>, marks: &[MarkRange]) -> String {
    if range.start >= range.end {
        return String::new();
    }
    let start = range.start.min(text.len());
    let end = range.end.min(text.len());
    let line_marks: Vec<&MarkRange> = marks
        .iter()
        .filter(|mark| mark.start < end && mark.end > start)
        .collect();
    let mut bounds = BTreeSet::new();
    bounds.insert(start);
    bounds.insert(end);
    for mark in &line_marks {
        bounds.insert(mark.start.clamp(start, end));
        bounds.insert(mark.end.clamp(start, end));
    }
    let bounds: Vec<usize> = bounds.into_iter().collect();
    let mut out = String::new();
    for pair in bounds.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a >= b {
            continue;
        }
        let Some(raw) = text.get(a..b) else {
            continue;
        };
        // 原子 pill（图片 / 行内 / 行间公式）：按 id 还原 Markdown 语义，跳过常规样式包装。
        if let Some(pill) = line_marks
            .iter()
            .find(|mark| matches!(mark.mark.pill_id(), Some(_)) && mark.start <= a && mark.end >= b)
            .map(|mark| &mark.mark)
            && let Some(id) = pill.pill_id()
        {
            out.push_str(&pill_markdown(id, raw));
            continue;
        }
        let mut bold = false;
        let mut italic = false;
        let mut strike = false;
        let mut code = false;
        let mut link: Option<&str> = None;
        for mark in &line_marks {
            if mark.start <= a && mark.end >= b {
                match &mark.mark {
                    Mark::Bold => bold = true,
                    Mark::Italic => italic = true,
                    Mark::Strike => strike = true,
                    Mark::Code => code = true,
                    Mark::Link(url) => link = Some(url.as_str()),
                    _ => {}
                }
            }
        }
        let mut piece = if code {
            if raw.contains('`') {
                format!("`` {raw} ``")
            } else {
                format!("`{raw}`")
            }
        } else {
            escape_plain(raw)
        };
        if bold {
            piece = format!("**{piece}**");
        }
        if italic {
            piece = format!("*{piece}*");
        }
        if strike {
            piece = format!("~~{piece}~~");
        }
        if let Some(url) = link {
            piece = format!("[{piece}]({url})");
        }
        out.push_str(&piece);
    }
    out
}

fn pill_markdown(id: &str, label: &str) -> String {
    if let Some(src) = id.strip_prefix(IMAGE_PILL_PREFIX) {
        let alt = if label == IMAGE_FALLBACK_LABEL {
            ""
        } else {
            label
        };
        return format!("![{alt}]({src})");
    }
    if let Some(latex) = id.strip_prefix(INLINE_MATH_PILL_PREFIX) {
        return format!("${latex}$");
    }
    if let Some(latex) = id.strip_prefix(DISPLAY_MATH_PILL_PREFIX) {
        return format!("$${latex}$$");
    }
    label.to_string()
}

fn escape_plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(ch, '\\' | '`' | '*' | '_' | '~' | '[' | ']' | '$') {
            out.push('\\');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rich_roundtrips_supported_blocks() {
        let source = "# Title\n\nHello **bold** and *italic* ~~gone~~ `code` [site](https://qraft.dev).\n\n- one\n- two\n\n> quote line\n\n```rust\nfn main() {}\n```\n\n---\n";
        let doc = markdown_to_rich(source);
        assert_eq!(doc.code_langs, vec!["rust".to_string()]);
        let out = rich_to_markdown(&doc.edit, &doc.code_langs);
        assert!(out.contains("# Title"), "{out}");
        assert!(out.contains("**bold**"), "{out}");
        assert!(out.contains("*italic*"), "{out}");
        assert!(out.contains("~~gone~~"), "{out}");
        assert!(out.contains("`code`"), "{out}");
        assert!(out.contains("[site](https://qraft.dev)"), "{out}");
        assert!(out.contains("- one"), "{out}");
        assert!(out.contains("> quote line"), "{out}");
        assert!(out.contains("```rust"), "{out}");
        assert!(out.contains("fn main() {}"), "{out}");
        assert!(out.contains("\n---"), "{out}");
    }

    #[test]
    fn rich_supports_tasks_images_math_and_tables() {
        let source = "- [ ] todo\n- [x] done\n\n![shot](img/a.png)\n\nInline $x^2$ math.\n\n$$\na+b\n$$\n\n| Name | Age |\n| --- | --- |\n| Ada | 36 |\n";
        let doc = markdown_to_rich(source);
        let out = rich_to_markdown(&doc.edit, &doc.code_langs);
        assert!(out.contains("- [ ] todo"), "{out}");
        assert!(out.contains("- [x] done"), "{out}");
        assert!(out.contains("![shot](img/a.png)"), "{out}");
        assert!(out.contains("$x^2$"), "{out}");
        assert!(out.contains("$$\na+b\n$$"), "{out}");
        assert!(out.contains("| Name | Age |"), "{out}");
        assert!(out.contains("| --- | --- |"), "{out}");
        assert!(out.contains("| Ada | 36 |"), "{out}");
        // 原子 pill 应存在于富文本模型中（图片 1 + 行内公式 1 + 行间公式 1）。
        assert_eq!(doc.edit.pills().count(), 3);
    }

    #[test]
    fn rich_edits_html_blocks_and_roundtrips() {
        let source = "<div class=\"box\">raw</div>\n\n```rust\nfn main() {}\n```\n";
        let doc = markdown_to_rich(source);
        assert_eq!(
            doc.code_langs,
            vec![HTML_BLOCK_LANG.to_string(), "rust".to_string()]
        );
        assert!(
            doc.edit
                .paragraphs()
                .iter()
                .any(|paragraph| paragraph.block == Block::Code)
        );
        let out = rich_to_markdown(&doc.edit, &doc.code_langs);
        assert!(out.contains("<div class=\"box\">raw</div>"), "{out}");
        assert!(!out.contains(HTML_BLOCK_LANG), "{out}");
        assert!(out.contains("```rust"), "{out}");
        let table_doc = markdown_to_rich("| a | b |\n| - | - |\n| 1 | 2 |\n");
        assert!(table_doc.edit.text.contains("▦"));
    }

    #[test]
    fn rich_serializes_live_edits() {
        let mut doc = markdown_to_rich("para\n");
        doc.edit.set_selection(1, 3);
        doc.edit.toggle_mark(Mark::Bold);
        assert!(!doc.edit.marks().is_empty(), "mark should apply");
        let out = rich_to_markdown(&doc.edit, &doc.code_langs);
        assert!(out.contains("p**ar**a"), "{out}");
        let mut doc = markdown_to_rich("para\n");
        doc.edit.set_block(Block::Heading(2));
        assert!(rich_to_markdown(&doc.edit, &doc.code_langs).contains("## para"));
    }

    #[test]
    fn rich_task_prefix_toggle_roundtrips() {
        let raw = format!("{TASK_UNCHECKED} pay bill");
        let (checked, start) = task_prefix(&raw, 0);
        assert_eq!(checked, Some(false));
        assert_eq!(&raw[start..], "pay bill");
    }
}
