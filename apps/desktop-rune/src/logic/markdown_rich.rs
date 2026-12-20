//! Markdown ↔ `rune-edit` 富文本模型的基础双向转换（Rune 壳基础所见即所得模式）。
//!
//! 支持：标题 H1–H6、段落、引用、无序/有序列表（含嵌套）、围栏代码块（保留语言）、分隔线、
//! 粗体/斜体/删除线/行内代码/链接。表格、行内/行间公式、图片、HTML 块与任务列表显式返回
//! `RichUnsupported`，由 UI 回退源码/分屏并提示，不做有损静默转换。

use std::collections::BTreeSet;
use std::fmt::Write as _;

use rune::{Block, Mark, MarkRange, TextEdit};

use crate::i18n::{Lang, bi};
use crate::logic::markdown::Block as MdBlock;

/// Rich 模式暂不支持、需要诚实回退的 Markdown 特性。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RichUnsupported {
    Table,
    Math,
    Image,
    TaskList,
    Html,
}

impl RichUnsupported {
    /// 当前语言的回退原因文案。
    #[must_use]
    pub const fn label(self, lang: Lang) -> &'static str {
        match self {
            Self::Table => bi(
                lang,
                "表格（请用源码/分屏编辑）",
                "tables (use source/split)",
            ),
            Self::Math => bi(
                lang,
                "数学公式（请用源码/分屏编辑）",
                "math formulas (use source/split)",
            ),
            Self::Image => bi(
                lang,
                "图片（请用源码/分屏编辑）",
                "images (use source/split)",
            ),
            Self::TaskList => bi(
                lang,
                "任务列表（请用源码/分屏编辑）",
                "task lists (use source/split)",
            ),
            Self::Html => bi(
                lang,
                "HTML 块（请用源码/分屏编辑）",
                "HTML blocks (use source/split)",
            ),
        }
    }
}

/// Rich 模式转换结果：富文本模型 + 按出现顺序的代码围栏语言。
pub struct RichDoc {
    pub edit: TextEdit,
    pub code_langs: Vec<String>,
}

/// Markdown 源码 → 富文本模型；含不支持特性时返回原因，不丢数据。
///
/// # Errors
///
/// 源码包含表格、公式、图片、任务列表或 HTML 块时返回 [`RichUnsupported`]。
pub fn markdown_to_rich(source: &str) -> Result<RichDoc, RichUnsupported> {
    let blocks = crate::logic::markdown::parse_markdown(source);
    validate_blocks(&blocks)?;
    let mut code_langs = Vec::new();
    collect_code_langs(&blocks, &mut code_langs);
    let html = crate::logic::markdown::to_html_fragment(&blocks);
    let edit = TextEdit::from_html_with_color(&html);
    Ok(RichDoc { edit, code_langs })
}

fn validate_blocks(blocks: &[MdBlock]) -> Result<(), RichUnsupported> {
    for block in blocks {
        match block {
            MdBlock::Table(_) => return Err(RichUnsupported::Table),
            MdBlock::Math { .. } => return Err(RichUnsupported::Math),
            MdBlock::Html(_) => return Err(RichUnsupported::Html),
            MdBlock::Heading { runs, .. } | MdBlock::Paragraph(runs) => {
                if runs.iter().any(|run| run.image.is_some()) {
                    return Err(RichUnsupported::Image);
                }
                if runs.iter().any(|run| run.math.is_some()) {
                    return Err(RichUnsupported::Math);
                }
            }
            MdBlock::List { items, .. } => {
                for item in items {
                    if item.checked.is_some() {
                        return Err(RichUnsupported::TaskList);
                    }
                    validate_blocks(&item.blocks)?;
                }
            }
            MdBlock::Quote(inner) => validate_blocks(inner)?,
            MdBlock::Code { .. } | MdBlock::Rule => {}
        }
    }
    Ok(())
}

fn collect_code_langs(blocks: &[MdBlock], out: &mut Vec<String>) {
    for block in blocks {
        match block {
            MdBlock::Code { language, .. } => out.push(language.clone()),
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
                let body = lines.join("\n");
                let fence = if body.contains("```") { "````" } else { "```" };
                ensure_blank(&mut out);
                let _ = writeln!(out, "{fence}{language}");
                out.push_str(&body);
                if !out.ends_with('\n') {
                    out.push('\n');
                }
                let _ = writeln!(out, "{fence}");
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
                    out.push_str(&render_inline(text, item.range, marks));
                    out.push('\n');
                }
            }
            Block::Paragraph => {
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

fn escape_plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        if matches!(ch, '\\' | '`' | '*' | '_' | '~' | '[' | ']') {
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
        let doc = markdown_to_rich(source).expect("supported doc");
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
    fn rich_rejects_unsupported_features() {
        assert_eq!(
            markdown_to_rich("| a | b |\n| - | - |\n| 1 | 2 |\n").err(),
            Some(RichUnsupported::Table)
        );
        assert_eq!(
            markdown_to_rich("$$\nx^2\n$$\n").err(),
            Some(RichUnsupported::Math)
        );
        assert_eq!(
            markdown_to_rich("![alt](a.png)\n").err(),
            Some(RichUnsupported::Image)
        );
        assert_eq!(
            markdown_to_rich("- [ ] todo\n").err(),
            Some(RichUnsupported::TaskList)
        );
        assert_eq!(
            markdown_to_rich("<div>raw</div>\n").err(),
            Some(RichUnsupported::Html)
        );
    }

    #[test]
    fn rich_serializes_live_edits() {
        let mut doc = markdown_to_rich("para\n").expect("doc");
        doc.edit.set_selection(1, 3);
        doc.edit.toggle_mark(Mark::Bold);
        assert!(!doc.edit.marks().is_empty(), "mark should apply");
        let out = rich_to_markdown(&doc.edit, &doc.code_langs);
        assert!(out.contains("p**ar**a"), "{out}");
        let mut doc = markdown_to_rich("para\n").expect("doc");
        doc.edit.set_block(Block::Heading(2));
        assert!(rich_to_markdown(&doc.edit, &doc.code_langs).contains("## para"));
    }
}
