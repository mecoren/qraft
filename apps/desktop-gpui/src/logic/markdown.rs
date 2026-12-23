//! Markdown 受限预览的纯解析层。
//!
//! GPUI 没有 JS 运行时，不能复用 Tauri 的 TipTap/ProseMirror。这里把
//! `pulldown-cmark` 的事件流整理成块模型，UI 只负责把块画成 GPUI 元素；
//! 行内/行间公式与 Mermaid 围栏在 UI 层用原生引擎渲染，本地图片按相对路径
//! 加载；行内 HTML 只认白名单标签（加粗/斜体/删除线/代码/链接/换行），
//! 脚本、样式与未知标签一律丢弃，不执行也不渲染原始 HTML。
//!
//! 支持的块：标题、段落、强调/删除线/行内代码/链接、围栏与缩进代码块、
//! 引用、有序/无序/任务列表（可嵌套）、GFM 表格、分隔线、行间公式、HTML 块。

use pulldown_cmark::{CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// 一段行内文本及其样式。相同样式的相邻文本会合并，减少渲染 run 数量。
#[allow(clippy::struct_excessive_bools)] // 样式位就是五个独立布尔语义
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InlineRun {
    /// 文本内容。
    pub text: String,
    /// 加粗。
    pub bold: bool,
    /// 斜体。
    pub italic: bool,
    /// 删除线。
    pub strike: bool,
    /// 行内代码。
    pub code: bool,
    /// 行内公式 LaTeX 源码；普通文本为 `None`。
    pub math: Option<String>,
    /// 图片目标（本地路径或 `file://`）；普通文本为 `None`。
    pub image: Option<String>,
    /// 图片 `=WxH` 尺寸语法（Typora 风格；缺省侧为 `None`）。
    pub image_size: Option<ImageSize>,
    /// 链接目标；普通文本为 `None`。
    pub link: Option<String>,
}

/// 图片 title 中的 `=WxH` 尺寸约束（Tauri `parseImageSizeTitle` 同语义）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ImageSize {
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// 列表项：`checked` 为 `Some` 时是任务列表。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListItem {
    /// 任务列表勾选状态。
    pub checked: Option<bool>,
    /// 列表项内的块（支持嵌套列表）。
    pub blocks: Vec<Block>,
}

/// GFM 表格：表头与正文行都按纯文本单元格保存（预览不对单元格做行内样式）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TableBlock {
    /// 表头行。
    pub header: Vec<Vec<String>>,
    /// 正文行。
    pub rows: Vec<Vec<String>>,
}

/// 预览块模型。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Block {
    /// 标题（1–6 级）。
    Heading {
        /// 级别。
        level: u8,
        /// 行内内容。
        runs: Vec<InlineRun>,
    },
    /// 普通段落。
    Paragraph(Vec<InlineRun>),
    /// 代码块。
    Code {
        /// 围栏语言；缩进代码块为空。
        language: String,
        /// 原文。
        text: String,
    },
    /// 引用块。
    Quote(Vec<Self>),
    /// 列表。
    List {
        /// 是否有序。
        ordered: bool,
        /// 有序列表起始序号。
        start: u64,
        /// 列表项。
        items: Vec<ListItem>,
    },
    /// GFM 表格。
    Table(TableBlock),
    /// 分隔线。
    Rule,
    /// 行间数学公式（`$$…$$`）；UI 用 `RaTeX` 渲染，失败时回退源码。
    Math {
        /// LaTeX 源码（不含定界符）。
        latex: String,
    },
    /// HTML 块；预览按源码文本显示。
    Html(String),
}

/// 解析 Markdown 源码为预览块。
#[must_use]
pub fn parse_markdown(source: &str) -> Vec<Block> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_TASKLISTS);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_MATH);
    options.insert(Options::ENABLE_FOOTNOTES);
    let parser = Parser::new_ext(source, options);
    let mut builder = Builder::default();
    for event in parser {
        builder.handle(event);
    }
    builder.finish()
}

#[derive(Clone, Copy)]
enum InlineKind {
    Paragraph,
    Heading(u8),
}

#[derive(Default)]
struct StyleState {
    bold: usize,
    italic: usize,
    strike: usize,
    code: usize,
    link: Option<String>,
}

#[derive(Default)]
struct ListBuilder {
    ordered: bool,
    start: u64,
    items: Vec<ListItem>,
}

#[derive(Default)]
struct TableBuilder {
    header: Vec<Vec<String>>,
    rows: Vec<Vec<String>>,
    in_header: bool,
    row: Vec<String>,
    cell: String,
}

struct Builder {
    dests: Vec<Vec<Block>>,
    lists: Vec<ListBuilder>,
    inline: Option<InlineKind>,
    runs: Vec<InlineRun>,
    style: StyleState,
    code: Option<(String, String)>,
    html: Option<String>,
    /// 处于 `<script>` / `<style>` 内时丢弃其中的文本。
    html_skip: Option<String>,
    image: Option<(String, String, String)>,
    table: Option<TableBuilder>,
    pending_task: Option<bool>,
}

impl Default for Builder {
    fn default() -> Self {
        Self {
            dests: vec![Vec::new()],
            lists: Vec::new(),
            inline: None,
            runs: Vec::new(),
            style: StyleState::default(),
            code: None,
            html: None,
            html_skip: None,
            image: None,
            table: None,
            pending_task: None,
        }
    }
}

impl Builder {
    #[allow(clippy::too_many_lines)] // 事件状态机集中在一处更易核对
    fn handle(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.text(&text),
            Event::Code(text) => {
                if let Some(table) = self.table.as_mut() {
                    table.cell.push_str(&text);
                    return;
                }
                self.ensure_inline();
                self.push_run(InlineRun {
                    text: text.to_string(),
                    code: true,
                    ..InlineRun::default()
                });
            }
            Event::InlineMath(text) => {
                self.ensure_inline();
                self.push_run(InlineRun {
                    text: format!("${text}$"),
                    math: Some(text.to_string()),
                    bold: self.style.bold > 0,
                    italic: self.style.italic > 0,
                    strike: self.style.strike > 0,
                    link: self.style.link.clone(),
                    ..InlineRun::default()
                });
            }
            Event::DisplayMath(text) => {
                self.flush_inline();
                self.push_block(Block::Math {
                    latex: text.to_string(),
                });
            }
            Event::Html(text) => {
                if let Some(html) = self.html.as_mut() {
                    html.push_str(&text);
                } else {
                    self.ensure_inline();
                    self.push_plain(&text);
                }
            }
            Event::InlineHtml(text) => self.inline_html(&text),
            Event::SoftBreak => {
                self.ensure_inline();
                self.push_plain(" ");
            }
            Event::HardBreak => {
                self.ensure_inline();
                self.push_plain("\n");
            }
            Event::Rule => {
                self.flush_inline();
                self.push_block(Block::Rule);
            }
            Event::FootnoteReference(label) => {
                self.ensure_inline();
                self.push_plain(&format!("[^{label}]"));
            }
            Event::TaskListMarker(checked) => self.pending_task = Some(checked),
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => self.begin_inline(InlineKind::Paragraph),
            Tag::Heading { level, .. } => {
                self.begin_inline(InlineKind::Heading(heading_level(level)));
            }
            Tag::BlockQuote(_) | Tag::Item => {
                self.flush_inline();
                self.dests.push(Vec::new());
            }
            Tag::CodeBlock(kind) => {
                self.flush_inline();
                let language = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split_whitespace()
                        .next()
                        .map_or_else(String::new, ToString::to_string),
                    CodeBlockKind::Indented => String::new(),
                };
                self.code = Some((language, String::new()));
            }
            Tag::HtmlBlock => {
                self.flush_inline();
                self.html = Some(String::new());
            }
            Tag::List(start) => {
                self.flush_inline();
                self.lists.push(ListBuilder {
                    ordered: start.is_some(),
                    start: start.unwrap_or(1),
                    items: Vec::new(),
                });
            }
            Tag::Table(_) => {
                self.flush_inline();
                self.table = Some(TableBuilder::default());
            }
            Tag::TableHead => {
                if let Some(table) = self.table.as_mut() {
                    table.in_header = true;
                    table.row.clear();
                }
            }
            Tag::TableRow => {
                if let Some(table) = self.table.as_mut() {
                    table.row.clear();
                }
            }
            Tag::TableCell => {
                if let Some(table) = self.table.as_mut() {
                    table.cell.clear();
                }
            }
            Tag::Emphasis => self.style.italic += 1,
            Tag::Image {
                dest_url, title, ..
            } => {
                self.image = Some((dest_url.to_string(), title.to_string(), String::new()));
            }
            Tag::Strong => self.style.bold += 1,
            Tag::Strikethrough => self.style.strike += 1,
            Tag::Link { dest_url, .. } => self.style.link = Some(dest_url.to_string()),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::Heading(_) => self.flush_inline(),
            TagEnd::BlockQuote(_) => {
                self.flush_inline();
                if let Some(blocks) = self.pop_dest() {
                    self.push_block(Block::Quote(blocks));
                }
            }
            TagEnd::CodeBlock => {
                if let Some((language, text)) = self.code.take() {
                    self.push_block(Block::Code { language, text });
                }
            }
            TagEnd::HtmlBlock => {
                if let Some(html) = self.html.take() {
                    self.push_block(Block::Html(html));
                }
            }
            TagEnd::List(_) => {
                self.flush_inline();
                if let Some(list) = self.lists.pop() {
                    self.push_block(Block::List {
                        ordered: list.ordered,
                        start: list.start,
                        items: list.items,
                    });
                }
            }
            TagEnd::Item => {
                self.flush_inline();
                let blocks = self.pop_dest().unwrap_or_default();
                let checked = self.pending_task.take();
                if let Some(list) = self.lists.last_mut() {
                    list.items.push(ListItem { checked, blocks });
                }
            }
            TagEnd::Table => {
                if let Some(table) = self.table.take() {
                    self.push_block(Block::Table(TableBlock {
                        header: table.header,
                        rows: table.rows,
                    }));
                }
            }
            TagEnd::TableHead => {
                if let Some(table) = self.table.as_mut() {
                    // GFM 表头没有 TableRow 包装：单元格直接挂在 TableHead 下。
                    let row = std::mem::take(&mut table.row);
                    if !row.is_empty() {
                        table.header.push(row);
                    }
                    table.in_header = false;
                }
            }
            TagEnd::TableRow => {
                if let Some(table) = self.table.as_mut() {
                    let row = std::mem::take(&mut table.row);
                    if !row.is_empty() {
                        if table.in_header {
                            table.header.push(row);
                        } else {
                            table.rows.push(row);
                        }
                    }
                }
            }
            TagEnd::TableCell => {
                if let Some(table) = self.table.as_mut() {
                    let cell = table.cell.trim().to_string();
                    table.row.push(cell);
                }
            }
            TagEnd::Image => {
                if let Some((dest, title, alt)) = self.image.take() {
                    self.ensure_inline();
                    self.push_run(InlineRun {
                        text: alt,
                        image: Some(dest),
                        image_size: parse_image_size_title(&title),
                        ..InlineRun::default()
                    });
                }
            }
            TagEnd::Emphasis => {
                self.style.italic = self.style.italic.saturating_sub(1);
            }
            TagEnd::Strong => self.style.bold = self.style.bold.saturating_sub(1),
            TagEnd::Strikethrough => self.style.strike = self.style.strike.saturating_sub(1),
            TagEnd::Link => self.style.link = None,
            _ => {}
        }
    }

    /// 行内 HTML 白名单：只把安全标签映射为原生文本样式，其余标签丢弃。
    ///
    /// 不追求完整 HTML 解析：`pulldown-cmark` 已把行内标签拆成独立事件，
    /// 这里只处理标签边界与 `href` 白名单，避免引入 DOM/HTML 渲染器。
    fn inline_html(&mut self, html: &str) {
        if self.html_skip.is_some() {
            if let Some(tag) = html_tag_name(html)
                && html.trim_start().starts_with("</")
                && self
                    .html_skip
                    .as_deref()
                    .is_some_and(|skip| skip.eq_ignore_ascii_case(&tag))
            {
                self.html_skip = None;
            }
            return;
        }

        let mut rest = html;
        while let Some(start) = rest.find('<') {
            if start > 0 && self.html_skip.is_none() {
                self.ensure_inline();
                self.push_plain(&rest[..start]);
            }
            let Some(offset) = rest[start..].find('>') else {
                break;
            };
            let tag = &rest[start + 1..start + offset];
            self.apply_html_tag(tag);
            rest = &rest[start + offset + 1..];
        }
        if !rest.is_empty() && self.html_skip.is_none() {
            self.ensure_inline();
            self.push_plain(rest);
        }
    }

    fn apply_html_tag(&mut self, raw: &str) {
        let raw = raw.trim();
        if raw.is_empty() || raw.starts_with('!') || raw.starts_with('?') {
            return;
        }
        let closing = raw.starts_with('/');
        let body = raw.trim_start_matches('/').trim_start();
        let Some(tag) = html_tag_name(body) else {
            return;
        };
        let tag = tag.to_ascii_lowercase();
        if closing {
            match tag.as_str() {
                "b" | "strong" => self.style.bold = self.style.bold.saturating_sub(1),
                "i" | "em" => self.style.italic = self.style.italic.saturating_sub(1),
                "s" | "del" | "strike" => {
                    self.style.strike = self.style.strike.saturating_sub(1);
                }
                "code" => self.style.code = self.style.code.saturating_sub(1),
                "a" => self.style.link = None,
                "script" | "style" => self.html_skip = None,
                _ => {}
            }
            return;
        }

        match tag.as_str() {
            "b" | "strong" => self.style.bold += 1,
            "i" | "em" => self.style.italic += 1,
            "s" | "del" | "strike" => self.style.strike += 1,
            "code" => self.style.code += 1,
            "a" => {
                self.style.link = html_attr(body, "href").and_then(|href| safe_href(&href));
            }
            "br" => {
                self.ensure_inline();
                self.push_plain("\n");
            }
            "script" | "style" => self.html_skip = Some(tag),
            // 透明容器只丢标签；其余未知标签按源码文本保留，既不执行也不吞内容。
            "span" | "p" | "div" | "u" | "mark" | "sup" | "sub" | "small" | "big" | "font"
            | "center" | "section" | "article" | "header" | "footer" => {}
            _ => {
                self.ensure_inline();
                self.push_plain(&format!("<{raw}>"));
            }
        }
    }

    fn text(&mut self, text: &str) {
        if self.html_skip.is_some() {
            return;
        }
        if let Some((_, _, alt)) = self.image.as_mut() {
            alt.push_str(text);
            return;
        }
        if let Some((_, code)) = self.code.as_mut() {
            code.push_str(text);
            return;
        }
        if let Some(html) = self.html.as_mut() {
            html.push_str(text);
            return;
        }
        if let Some(table) = self.table.as_mut() {
            table.cell.push_str(text);
            return;
        }
        self.ensure_inline();
        self.push_plain(text);
    }

    fn begin_inline(&mut self, kind: InlineKind) {
        if self.inline.is_some() {
            self.flush_inline();
        }
        self.inline = Some(kind);
        self.runs.clear();
    }

    const fn ensure_inline(&mut self) {
        if self.inline.is_none() {
            self.inline = Some(InlineKind::Paragraph);
        }
    }

    fn push_plain(&mut self, text: &str) {
        self.push_run(InlineRun {
            text: text.to_string(),
            bold: self.style.bold > 0,
            italic: self.style.italic > 0,
            strike: self.style.strike > 0,
            code: self.style.code > 0,
            math: None,
            image: None,
            image_size: None,
            link: self.style.link.clone(),
        });
    }

    fn push_run(&mut self, run: InlineRun) {
        if run.text.is_empty() && run.image.is_none() {
            return;
        }
        if let Some(last) = self.runs.last_mut()
            && last.math.is_none()
            && run.math.is_none()
            && last.image.is_none()
            && run.image.is_none()
            && last.bold == run.bold
            && last.italic == run.italic
            && last.strike == run.strike
            && last.code == run.code
            && last.link == run.link
        {
            last.text.push_str(&run.text);
            return;
        }
        self.runs.push(run);
    }

    fn flush_inline(&mut self) {
        let Some(kind) = self.inline.take() else {
            return;
        };
        let runs = std::mem::take(&mut self.runs);
        if runs.is_empty() {
            return;
        }
        match kind {
            InlineKind::Paragraph => self.push_block(Block::Paragraph(runs)),
            InlineKind::Heading(level) => self.push_block(Block::Heading { level, runs }),
        }
    }

    fn push_block(&mut self, block: Block) {
        if let Some(dest) = self.dests.last_mut() {
            dest.push(block);
        }
    }

    fn pop_dest(&mut self) -> Option<Vec<Block>> {
        if self.dests.len() <= 1 {
            return None;
        }
        self.dests.pop()
    }

    fn finish(mut self) -> Vec<Block> {
        self.flush_inline();
        while self.dests.len() > 1 {
            if let Some(blocks) = self.pop_dest() {
                self.push_block(Block::Quote(blocks));
            }
        }
        self.dests.pop().unwrap_or_default()
    }
}

/// 从标签体（可能带属性）取标签名；只接受 ASCII 字母数字。
fn html_tag_name(raw: &str) -> Option<String> {
    let name: String = raw
        .trim_start()
        .chars()
        .take_while(|c: &char| c.is_ascii_alphanumeric())
        .collect();
    (!name.is_empty()).then_some(name)
}

/// 取标签属性值，支持单/双引号与无引号形式；属性名大小写不敏感。
fn html_attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let index = lower.find(&format!("{name}="))?;
    let rest = tag[index + name.len() + 1..].trim_start();
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        let end = rest[1..].find(quote)?;
        return Some(rest[1..=end].to_string());
    }
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '>')
        .unwrap_or(rest.len());
    Some(rest[..end].to_string())
}

/// 链接协议白名单：只放行 http(s)、mailto 与页内锚点。
fn safe_href(raw: &str) -> Option<String> {
    let href = raw.trim();
    let lower = href.to_ascii_lowercase();
    (lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("mailto:")
        || lower.starts_with('#'))
    .then(|| href.to_string())
}

const fn heading_level(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

/// 把解析后的块模型导出为 HTML 片段（剪贴板富文本 / 复制 HTML 源码使用）。
#[must_use]
#[allow(clippy::format_push_string)]
pub fn to_html_fragment(blocks: &[Block]) -> String {
    blocks_html(blocks)
}

/// 把解析后的块模型导出为独立 HTML 文档（供「导出 HTML」使用）。
///
/// 只做静态排版，不引入 KaTeX/Mermaid 的运行时；公式与 Mermaid 围栏按源码
/// 文本输出，避免导出文件依赖网络或额外脚本。
#[must_use]
#[allow(clippy::format_push_string)]
pub fn to_html_document(title: &str, blocks: &[Block]) -> String {
    format!(
        "<!doctype html>\n<html lang=\"zh-CN\"><head><meta charset=\"utf-8\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>{}</title><style>{}</style></head><body><main class=\"markdown-body\">{}\
         </main></body></html>\n",
        escape_html(title),
        EXPORT_CSS,
        blocks_html(blocks)
    )
}

const EXPORT_CSS: &str = "\
body{margin:0;background:#fff;color:#1f2328;font:16px/1.7 -apple-system,BlinkMacSystemFont,'Segoe UI',sans-serif}\
.markdown-body{max-width:860px;margin:0 auto;padding:40px 24px}\
h1,h2{border-bottom:1px solid #d8dee4;padding-bottom:.3em}\
code{background:#f0f2f5;border-radius:4px;padding:.15em .35em;font-family:ui-monospace,Consolas,monospace}\
pre{background:#f6f8fa;border-radius:6px;padding:16px;overflow:auto}\
pre code{background:none;padding:0}\
blockquote{margin:0;padding:0 1em;color:#59636e;border-left:4px solid #d8dee4}\
table{border-collapse:collapse;width:100%}\
th,td{border:1px solid #d8dee4;padding:6px 10px;text-align:left}\
th{background:#f6f8fa}\
img{max-width:100%}\
hr{border:0;border-top:1px solid #d8dee4;margin:24px 0}";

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

#[allow(clippy::format_push_string)]
fn inline_html(runs: &[InlineRun]) -> String {
    let mut out = String::new();
    for run in runs {
        if let Some(source) = run.image.as_ref() {
            out.push_str(&format!(
                "<img src=\"{}\" alt=\"{}\" style=\"max-width:100%\">",
                escape_html(source),
                escape_html(&run.text)
            ));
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
            text = format!(
                "<a href=\"{}\" rel=\"noreferrer noopener\">{text}</a>",
                escape_html(link)
            );
        }
        out.push_str(&text);
    }
    out
}

#[allow(clippy::format_push_string)]
fn blocks_html(blocks: &[Block]) -> String {
    let mut out = String::new();
    for block in blocks {
        match block {
            Block::Heading { level, runs } => {
                out.push_str(&format!("<h{level}>{}</h{level}>\n", inline_html(runs)));
            }
            Block::Paragraph(runs) => {
                out.push_str(&format!("<p>{}</p>\n", inline_html(runs)));
            }
            Block::Code { language, text } => {
                let class = if language.is_empty() {
                    String::new()
                } else {
                    format!(" class=\"language-{}\"", escape_html(language))
                };
                out.push_str(&format!(
                    "<pre><code{class}>{}</code></pre>\n",
                    escape_html(text)
                ));
            }
            Block::Quote(inner) => {
                out.push_str(&format!(
                    "<blockquote>\n{}</blockquote>\n",
                    blocks_html(inner)
                ));
            }
            Block::List {
                ordered,
                start,
                items,
            } => {
                let tag = if *ordered { "ol" } else { "ul" };
                if *ordered && *start > 1 {
                    out.push_str(&format!("<ol start=\"{start}\">\n"));
                } else {
                    out.push_str(&format!("<{tag}>\n"));
                }
                for item in items {
                    out.push_str("<li>");
                    if let Some(checked) = item.checked {
                        out.push_str("<input type=\"checkbox\" disabled");
                        if checked {
                            out.push_str(" checked");
                        }
                        out.push_str("> ");
                    }
                    out.push_str(&blocks_html(&item.blocks));
                    out.push_str("</li>\n");
                }
                out.push_str(&format!("</{tag}>\n"));
            }
            Block::Table(table) => {
                out.push_str("<table>\n<thead><tr>");
                for cell in &table.header {
                    out.push_str(&format!("<th>{}</th>", escape_html(&cell.join(" "))));
                }
                out.push_str("</tr></thead>\n<tbody>\n");
                for row in &table.rows {
                    out.push_str("<tr>");
                    for cell in row {
                        out.push_str(&format!("<td>{}</td>", escape_html(cell)));
                    }
                    out.push_str("</tr>\n");
                }
                out.push_str("</tbody></table>\n");
            }
            Block::Rule => out.push_str("<hr>\n"),
            Block::Math { latex } => {
                out.push_str(&format!(
                    "<pre class=\"math\"><code>{}</code></pre>\n",
                    escape_html(latex)
                ));
            }
            Block::Html(html) => {
                out.push_str(&format!("<pre><code>{}</code></pre>\n", escape_html(html)));
            }
        }
    }
    out
}

/// 解析图片 title 末尾的 `=WxH`（Typora 语法）：两侧可只写其一，未知侧为 `None`。
fn parse_image_size_title(title: &str) -> Option<ImageSize> {
    let trimmed = title.trim();
    let eq = trimmed.rfind('=')?;
    let suffix = trimmed[eq + 1..].trim();
    let (width_raw, height_raw) = suffix.split_once(['x', 'X'])?;
    let width_raw = width_raw.trim();
    let height_raw = height_raw.trim();
    let parse = |raw: &str| -> Option<Option<u32>> {
        if raw.is_empty() {
            return Some(None);
        }
        raw.parse::<u32>().ok().filter(|value| *value > 0).map(Some)
    };
    let width = parse(width_raw)?;
    let height = parse(height_raw)?;
    (width.is_some() || height.is_some()).then_some(ImageSize { width, height })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inline(text: &str) -> InlineRun {
        InlineRun {
            text: text.to_string(),
            ..InlineRun::default()
        }
    }

    #[test]
    fn parses_image_size_title_variants() {
        assert_eq!(
            parse_image_size_title("=300x200"),
            Some(ImageSize {
                width: Some(300),
                height: Some(200)
            })
        );
        assert_eq!(
            parse_image_size_title("caption = 300x"),
            Some(ImageSize {
                width: Some(300),
                height: None
            })
        );
        assert_eq!(parse_image_size_title("x200"), None);
        assert_eq!(
            parse_image_size_title("=x200"),
            Some(ImageSize {
                width: None,
                height: Some(200)
            })
        );
        assert_eq!(parse_image_size_title("plain title"), None);
        assert_eq!(parse_image_size_title("=0x10"), None);
        let blocks = parse_markdown("![alt](img.png \"=300x200\")");
        let Block::Paragraph(runs) = &blocks[0] else {
            panic!("expected paragraph");
        };
        assert_eq!(runs[0].image.as_deref(), Some("img.png"));
        assert_eq!(
            runs[0].image_size,
            Some(ImageSize {
                width: Some(300),
                height: Some(200)
            })
        );
    }

    #[test]
    fn parses_headings_and_paragraphs() {
        let blocks = parse_markdown("# 标题\n\n正文");
        assert_eq!(blocks.len(), 2);
        assert!(matches!(blocks[0], Block::Heading { level: 1, .. }));
        assert!(matches!(&blocks[1], Block::Paragraph(runs) if runs[0].text == "正文"));
    }

    #[test]
    fn parses_inline_styles() {
        let blocks = parse_markdown("**粗** *斜* ~~删~~ `码` [链](https://example.com)");
        let Block::Paragraph(runs) = &blocks[0] else {
            panic!("paragraph");
        };
        assert!(runs.iter().any(|run| run.bold && run.text == "粗"));
        assert!(runs.iter().any(|run| run.italic && run.text == "斜"));
        assert!(runs.iter().any(|run| run.strike && run.text == "删"));
        assert!(runs.iter().any(|run| run.code && run.text == "码"));
        assert!(
            runs.iter()
                .any(|run| run.link.as_deref() == Some("https://example.com"))
        );
    }

    #[test]
    fn parses_inline_image_as_run() {
        let blocks = parse_markdown("前 ![图](img/demo.png) 后");
        let Block::Paragraph(runs) = &blocks[0] else {
            panic!("paragraph");
        };
        assert!(
            runs.iter()
                .any(|run| { run.image.as_deref() == Some("img/demo.png") && run.text == "图" })
        );
    }

    #[test]
    fn parses_inline_math_as_run() {
        let blocks = parse_markdown("前 $x^2$ 后");
        let Block::Paragraph(runs) = &blocks[0] else {
            panic!("paragraph");
        };
        assert!(runs.iter().any(|run| run.math.as_deref() == Some("x^2")));
        assert_eq!(runs.iter().filter(|run| run.math.is_none()).count(), 2);
    }

    #[test]
    fn parses_lists_and_nested_items() {
        let blocks = parse_markdown("1. 第一\n2. 第二\n   - 子项\n");
        let Block::List {
            ordered,
            start,
            items,
        } = &blocks[0]
        else {
            panic!("list");
        };
        assert!(*ordered);
        assert_eq!(*start, 1);
        assert_eq!(items.len(), 2);
        let nested = items[1]
            .blocks
            .iter()
            .find_map(|block| match block {
                Block::List { items, .. } => Some(items),
                _ => None,
            })
            .expect("nested list");
        assert_eq!(nested.len(), 1);
    }

    #[test]
    fn parses_task_lists() {
        let blocks = parse_markdown("- [x] 完成\n- [ ] 待办\n");
        let Block::List { items, .. } = &blocks[0] else {
            panic!("list");
        };
        assert_eq!(items[0].checked, Some(true));
        assert_eq!(items[1].checked, Some(false));
    }

    #[test]
    fn parses_fenced_code_block() {
        let blocks = parse_markdown("```rust\nfn main() {}\n```\n");
        let Block::Code { language, text } = &blocks[0] else {
            panic!("code");
        };
        assert_eq!(language, "rust");
        assert_eq!(text, "fn main() {}\n");
    }

    #[test]
    fn parses_tables() {
        let blocks = parse_markdown("| A | B |\n| - | - |\n| 1 | 2 |\n");
        let Block::Table(table) = &blocks[0] else {
            panic!("table");
        };
        assert_eq!(table.header, vec![vec!["A".to_string(), "B".to_string()]]);
        assert_eq!(table.rows, vec![vec!["1".to_string(), "2".to_string()]]);
    }

    #[test]
    fn parses_quote_and_rule() {
        let blocks = parse_markdown("> 引用\n\n---\n");
        let Block::Quote(inner) = &blocks[0] else {
            panic!("quote");
        };
        assert!(matches!(&inner[0], Block::Paragraph(runs) if runs[0].text == "引用"));
        assert!(matches!(blocks[1], Block::Rule));
    }

    #[test]
    fn renders_whitelisted_inline_html_and_drops_scripts() {
        let blocks = parse_markdown(
            "普通 <b>粗体</b> <i>斜体</i> <code>x</code> <a href=\"https://example.com\">链接</a>",
        );
        let Block::Paragraph(runs) = &blocks[0] else {
            panic!("paragraph");
        };
        let text: String = runs.iter().map(|run| run.text.as_str()).collect();
        assert!(text.contains("粗体"));
        assert!(text.contains("斜体"));
        assert!(!text.contains("<b>"), "{text}");
        assert!(runs.iter().any(|run| run.bold && run.text.contains("粗体")));
        assert!(
            runs.iter()
                .any(|run| run.italic && run.text.contains("斜体"))
        );
        assert!(runs.iter().any(|run| run.code && run.text.contains('x')));
        assert!(
            runs.iter()
                .any(|run| run.link.as_deref() == Some("https://example.com"))
        );

        let blocks = parse_markdown("上一行<br>下一行");
        let Block::Paragraph(runs) = &blocks[0] else {
            panic!("paragraph");
        };
        let text: String = runs.iter().map(|run| run.text.as_str()).collect();
        assert!(text.contains('\n'), "{text}");
        assert!(text.contains("下一行"), "{text}");
    }

    #[test]
    fn script_block_stays_inert_source_text() {
        let blocks = parse_markdown("<script>alert(1)</script>");
        assert!(
            matches!(&blocks[0], Block::Html(html) if html.contains("alert(1)")),
            "{blocks:#?}"
        );
    }

    #[test]
    fn rejects_javascript_and_unknown_tags() {
        let blocks = parse_markdown(
            "<a href=\"javascript:alert(1)\">危险</a><iframe src=\"https://evil\">框</iframe>",
        );
        let Block::Paragraph(runs) = &blocks[0] else {
            panic!("paragraph");
        };
        assert!(runs.iter().all(|run| run.link.is_none()));
        let text: String = runs.iter().map(|run| run.text.as_str()).collect();
        assert!(text.contains("危险"));
        assert!(text.contains("框"));
        assert!(!text.contains("javascript"));
    }

    #[test]
    fn parses_display_and_inline_math() {
        let blocks = parse_markdown("$$\n\\frac{1}{2}\n$$\n\n行内 $x^2$ 保留源码\n");
        assert!(matches!(&blocks[0], Block::Math { latex } if latex.contains("\\frac{1}{2}")));
        assert!(
            matches!(&blocks[1], Block::Paragraph(runs) if runs.iter().any(|run| run.text.contains("$x^2$") && run.math.as_deref() == Some("x^2")))
        );
    }

    #[test]
    fn joins_soft_breaks_with_space() {
        let blocks = parse_markdown("第一行\n第二行\n");
        assert!(matches!(&blocks[0], Block::Paragraph(runs) if runs[0].text == "第一行 第二行"));
    }

    #[test]
    fn empty_input_has_no_blocks() {
        assert!(matches!(parse_markdown("").as_slice(), []));
        assert!(matches!(parse_markdown("   ").as_slice(), []));
    }

    #[test]
    fn exports_html_document_with_escaped_text() {
        let blocks = parse_markdown(
            "# 标题

**粗体** & <tag>
",
        );
        let html = to_html_document("文档", &blocks);
        assert!(html.starts_with("<!doctype html>"));
        assert!(html.contains("<h1>标题</h1>"));
        assert!(html.contains("<strong>粗体</strong> &amp; &lt;tag&gt;"));
        assert!(html.contains("<title>文档</title>"));
    }

    #[test]
    fn merges_adjacent_runs() {
        let blocks = parse_markdown("普通**粗体**普通");
        let Block::Paragraph(runs) = &blocks[0] else {
            panic!("paragraph");
        };
        assert_eq!(runs.len(), 3);
        assert_eq!(runs[0], inline("普通"));
        assert_eq!(runs[1].text, "粗体");
        assert_eq!(runs[2], inline("普通"));
    }
}
