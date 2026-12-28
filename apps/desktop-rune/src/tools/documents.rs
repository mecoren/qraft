//! PDF / Office / Markdown 文档工具：后台解析、页面导航与导出。
//!
//! 解析逻辑与 GPUI 壳共用 `crate::logic::{pdf, office, markdown}`；这里只负责
//! 文件读取、后台线程与 `ToolState` 回写，规则不进入视图。

use std::path::{Path, PathBuf};

use rune::{FileDialogOptions, TextEdit, Tx};

use crate::app::QraftApp;
use crate::i18n::{Lang, bi};
#[cfg(test)]
use crate::logic::markdown;
use crate::logic::{office, pdf, pdf_edit, pdf_form, pdf_overlay};
use crate::tools::ToolState;

/// 已解析的文档。
#[derive(Clone, Debug)]
pub enum LoadedDocument {
    /// PDF 元数据与逐页文本。
    Pdf(pdf::PdfDoc),
    /// `Word` / `Excel` / `PowerPoint` 只读内容。
    Office(office::OfficeDoc),
}

/// 会话内 PDF 标签的完整工作区快照。
#[derive(Clone, Debug)]
pub struct PdfTab {
    pub title: String,
    pub path: Option<PathBuf>,
    pub bytes: Vec<u8>,
    pub doc: pdf::PdfDoc,
    pub page_index: usize,
    pub zoom: f32,
    pub continuous: bool,
    pub form_fields: Vec<pdf_form::FormField>,
    pub form_values: std::collections::BTreeMap<String, String>,
    pub form_edits: std::collections::BTreeMap<String, TextEdit>,
    pub overlays: Vec<pdf_overlay::OverlayItem>,
    pub overlay_seq: u64,
    pub side_tab: usize,
    pub range: String,
    pub edit_status: Option<String>,
    pub dirty: bool,
}

/// 会话内 Office 标签的完整工作区快照。
#[derive(Clone, Debug)]
pub struct OfficeTab {
    pub title: String,
    pub path: Option<PathBuf>,
    pub bytes: Vec<u8>,
    pub ext: String,
    pub doc: office::OfficeDoc,
    pub layout: Option<crate::logic::office_layout::OfficeLayout>,
    pub sheet_index: usize,
    pub slide_index: usize,
    pub edit_sheets: std::collections::BTreeMap<usize, Vec<Vec<String>>>,
    pub office_edit_mode: bool,
    pub input: String,
    pub error: Option<String>,
    pub status: Option<String>,
}

/// Markdown 主区视图模式（源码 / 分屏 / 预览 / 基础所见即所得）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkdownViewMode {
    Edit,
    #[default]
    Split,
    Preview,
    Rich,
}

impl MarkdownViewMode {
    pub const fn id(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Split => "split",
            Self::Preview => "preview",
            Self::Rich => "rich",
        }
    }

    pub fn from_id(value: &str) -> Self {
        match value {
            "edit" => Self::Edit,
            "preview" => Self::Preview,
            "rich" => Self::Rich,
            _ => Self::Split,
        }
    }
}

/// Markdown 预览排版主题（与 Tauri `THEME_ITEMS` / GPUI `PreviewTheme` 同组 id）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarkdownTheme {
    #[default]
    Qraft,
    Github,
    Newsprint,
    Pixyll,
    Night,
}

impl MarkdownTheme {
    pub const ALL: [Self; 5] = [
        Self::Qraft,
        Self::Github,
        Self::Newsprint,
        Self::Pixyll,
        Self::Night,
    ];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Qraft => "qraft",
            Self::Github => "github",
            Self::Newsprint => "newsprint",
            Self::Pixyll => "pixyll",
            Self::Night => "night",
        }
    }

    pub fn from_id(value: &str) -> Self {
        match value {
            "github" => Self::Github,
            "newsprint" => Self::Newsprint,
            "pixyll" => Self::Pixyll,
            "night" => Self::Night,
            _ => Self::Qraft,
        }
    }

    /// Night 主题固定深色，其余主题跟随选项自身配色。
    pub const fn is_dark(self) -> bool {
        matches!(self, Self::Night)
    }
}

/// 会话内 Markdown 文档标签的完整快照（含当前标签；切换/关闭前先写回活动字段）。
#[derive(Clone, Debug)]
pub struct MarkdownTab {
    pub id: u64,
    pub title: String,
    /// 自动标题（`md-N`）；手动重命名后清空。
    pub auto_title: Option<String>,
    pub pinned: bool,
    pub path: Option<PathBuf>,
    pub text: TextEdit,
    pub saved_text: String,
    /// 打开/保存时磁盘 mtime（Unix 毫秒）。
    pub saved_mtime: Option<u64>,
    /// 打开时的文本编码标识（`qraft_runtime::media::text_encoding` 的 9 项之一）。
    pub encoding: String,
}

impl MarkdownTab {
    pub fn dirty(&self) -> bool {
        self.text.text != self.saved_text
    }
}

/// Markdown 大纲条目（ATX 标题，跳过围栏代码块）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkdownOutlineItem {
    pub level: u8,
    pub text: String,
    /// 0 基源码行号。
    pub line: usize,
}

/// Markdown 字数统计（口径与 Tauri `computeStats` 一致：CJK 逐字、拉丁按词、250 词/分钟）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarkdownStats {
    pub words: usize,
    pub chars: usize,
    pub lines: usize,
    pub minutes: usize,
}

/// 文件 mtime（Unix 毫秒）。
fn file_mtime_ms(path: &Path) -> Option<u64> {
    std::fs::metadata(path)
        .and_then(|metadata| metadata.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| u64::try_from(duration.as_millis()).unwrap_or(u64::MAX))
}

/// 从内容派生标签标题：优先首个 Markdown 标题行，否则首个非空行；
/// 超过 3 个字符才采用，超过 32 字符截断加省略号（对齐 Tauri `deriveMdTitle`）。
pub fn derive_markdown_title(content: &str) -> Option<String> {
    const TITLE_MAX: usize = 32;
    const TITLE_MIN_CHARS: usize = 3;
    for line in content.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
        let candidate = if (1..=6).contains(&hashes) {
            let rest = &trimmed[hashes..];
            if rest.starts_with(' ') || rest.starts_with('\t') {
                rest.trim()
            } else {
                trimmed
            }
        } else {
            trimmed
        };
        if candidate.is_empty() {
            continue;
        }
        let length = candidate.chars().count();
        if length <= TITLE_MIN_CHARS {
            return None;
        }
        if length > TITLE_MAX {
            let mut title: String = candidate.chars().take(TITLE_MAX).collect();
            title.push('…');
            return Some(title);
        }
        return Some(candidate.to_string());
    }
    None
}

/// Markdown 字数统计（与 Tauri/GPUI 同口径）。
pub fn compute_markdown_stats(source: &str) -> MarkdownStats {
    let chars = source.chars().count();
    let lines = if source.is_empty() {
        1
    } else {
        source.split('\n').count()
    };
    if source.trim().is_empty() {
        return MarkdownStats {
            words: 0,
            chars: 0,
            lines,
            minutes: 0,
        };
    }
    let cjk = source
        .chars()
        .filter(|ch| {
            matches!(
                *ch as u32,
                0x4E00..=0x9FFF | 0x3040..=0x30FF | 0xAC00..=0xD7AF
            )
        })
        .count();
    let latin = source
        .chars()
        .fold((false, 0_usize), |(in_word, count), ch| {
            let starts = ch.is_ascii_alphanumeric();
            let continues = starts || matches!(ch, '\'' | '’' | '_' | '-');
            if !in_word && starts {
                (true, count + 1)
            } else if in_word && !continues {
                (false, count)
            } else {
                (in_word, count)
            }
        })
        .1;
    let words = cjk + latin;
    let minutes = if words == 0 { 0 } else { words.div_ceil(250) };
    MarkdownStats {
        words,
        chars,
        lines,
        minutes,
    }
}

/// Markdown 派生指标缓存（大纲与字数统计）；键为标签 id、文本修订号与长度。
#[derive(Clone, Debug, Default)]
pub struct MarkdownDerived {
    pub key: Option<(u64, u64, usize)>,
    pub outline: Vec<MarkdownOutlineItem>,
    pub stats: MarkdownStats,
}

fn refresh_markdown_derived(state: &ToolState) {
    let active_id = state
        .markdown_tabs
        .get(
            state
                .markdown_active_tab
                .min(state.markdown_tabs.len().saturating_sub(1)),
        )
        .map_or(0, |tab| tab.id);
    let key = (
        active_id,
        state.input.content_revision(),
        state.input.text.len(),
    );
    let mut cache = state.markdown_derived.borrow_mut();
    if cache.key != Some(key) {
        cache.outline = markdown_outline(&state.input.text);
        cache.stats = compute_markdown_stats(&state.input.text);
        cache.key = Some(key);
    }
}

/// 显式失效 Markdown 派生缓存（替换 `TextEdit` 实例而非经编辑修订时调用）。
pub fn invalidate_markdown_derived(state: &mut ToolState) {
    state.markdown_derived.get_mut().key = None;
}

/// 缓存版大纲（供 UI 每帧读取，文本未变时不重复解析）。
pub fn markdown_outline_cached(state: &ToolState) -> Vec<MarkdownOutlineItem> {
    refresh_markdown_derived(state);
    state.markdown_derived.borrow().outline.clone()
}

/// 缓存版字数统计。
pub fn markdown_stats_cached(state: &ToolState) -> MarkdownStats {
    refresh_markdown_derived(state);
    state.markdown_derived.borrow().stats
}

/// 缓存版大纲条目文本（仅克隆单个标题，供状态栏当前章节显示）。
pub fn markdown_outline_section(state: &ToolState, index: usize) -> Option<String> {
    refresh_markdown_derived(state);
    state
        .markdown_derived
        .borrow()
        .outline
        .get(index)
        .map(|item| item.text.clone())
}

/// 扫描源码中的 ATX 标题（跳过围栏代码块），返回大纲条目。
pub fn markdown_outline(source: &str) -> Vec<MarkdownOutlineItem> {
    let mut items = Vec::new();
    let mut fence: Option<String> = None;
    let (_, body) = crate::logic::markdown_ext::split_front_matter(source);
    let line_offset = source[..source.len() - body.len()].matches('\n').count();
    for (line_no, raw) in body.lines().enumerate() {
        let line_no = line_no + line_offset;
        let trimmed = raw.trim_start();
        if let Some(marker) = fence.as_deref() {
            if trimmed.starts_with(marker) && trimmed[marker.len()..].trim().is_empty() {
                fence = None;
            }
            continue;
        }
        for marker in ["```", "~~~"] {
            if trimmed.starts_with(marker) {
                fence = Some(marker.to_string());
                break;
            }
        }
        if fence.is_some() {
            continue;
        }
        let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
        if !(1..=6).contains(&hashes) {
            continue;
        }
        let rest = &trimmed[hashes..];
        if !rest.starts_with(' ') && !rest.starts_with('\t') {
            continue;
        }
        let text = rest.trim().trim_end_matches('#').trim();
        if text.is_empty() {
            continue;
        }
        items.push(MarkdownOutlineItem {
            level: u8::try_from(hashes).unwrap_or(6),
            text: text.to_string(),
            line: line_no,
        });
    }
    items
}

/// 0 基行号 → 字节偏移。
pub fn line_start_offset(text: &str, line: usize) -> usize {
    if line == 0 {
        return 0;
    }
    text.char_indices()
        .filter(|(_, ch)| *ch == '\n')
        .nth(line - 1)
        .map_or(text.len(), |(index, _)| index + 1)
}

/// 首次使用的示例文档（与 Tauri `getSampleMarkdown` / GPUI 同文）。
pub const fn markdown_sample(lang: Lang) -> &'static str {
    match lang {
        Lang::ZhCn => MARKDOWN_SAMPLE_ZH,
        Lang::EnUs => MARKDOWN_SAMPLE_EN,
    }
}

const MARKDOWN_SAMPLE_ZH: &str = r"# Qraft Markdown 预览

> 参考 Typora 排版设计的增强型预览:代码高亮、数学公式、图表、大纲导航一应俱全。

[toc]

## 基础排版

支持 **加粗**、*斜体*、~~删除线~~、`行内代码`,以及 [链接](https://example.com)。
上标 x^2^ 与下标 H~2~O 也已就绪。

## 任务列表

- [x] 支持 GFM 任务列表
- [ ] 待办事项可以勾选展示

## 表格

| 特性     | 状态 | 备注           |
| -------- | ---- | -------------- |
| 代码高亮 | ✅   | highlight.js   |
| 数学公式 | ✅   | KaTeX          |
| 图表     | ✅   | Mermaid        |

## 代码块

```typescript
interface User {
  name: string;
  age?: number;
}

const greet = (user: User): string => `Hello, ${user.name}!`;
```

## 数学公式

行内公式 $E = mc^2$,块级公式:

$$
\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}
$$

## 图表

```mermaid
graph LR
  A[Markdown] --> B{渲染引擎}
  B --> C[HTML]
  B --> D[Mermaid SVG]
```

## 脚注

Qraft 是一个本地优先的开发者工具箱[^1]。

[^1]: 数据完全保存在本地,详见项目 README。
";

const MARKDOWN_SAMPLE_EN: &str = r"# Qraft Markdown Preview

> An enhanced preview inspired by Typora's layout: code highlighting, math,
> diagrams and outline navigation out of the box.

[toc]

## Basic formatting

Supports **bold**, *italic*, ~~strikethrough~~, `inline code`,
and [links](https://example.com). Superscript x^2^ and subscript H~2~O work too.

## Task list

- [x] GFM task lists
- [ ] Checkboxes toggle in the preview

## Table

| Feature    | Status | Notes        |
| ---------- | ------ | ------------ |
| Highlight  | ✅     | highlight.js |
| Math       | ✅     | KaTeX        |
| Diagrams   | ✅     | Mermaid      |

## Code block

```typescript
interface User {
  name: string;
  age?: number;
}

const greet = (user: User): string => `Hello, ${user.name}!`;
```

## Math

Inline $E = mc^2$ and display:

$$
\int_{-\infty}^{\infty} e^{-x^2}\,dx = \sqrt{\pi}
$$

## Diagram

```mermaid
graph LR
  A[Markdown] --> B{Renderer}
  B --> C[HTML]
  B --> D[Mermaid SVG]
```

## Footnotes

Qraft is a local-first developer toolbox[^1].

[^1]: All data stays on your device; see the project README.
";

/// 文件标题：取文件名，无路径时用 `document.pdf`。
pub fn pdf_title(path: Option<&Path>) -> String {
    path.and_then(Path::file_name).map_or_else(
        || "document.pdf".to_string(),
        |name| name.to_string_lossy().to_string(),
    )
}

/// Office 文件标题：取文件名，超过 40 字符截断（对齐 GPUI/Tauri 标签）。
pub fn office_title(path: Option<&Path>) -> String {
    let name = path.and_then(Path::file_name).map_or_else(
        || "document".to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let mut chars = name.chars();
    let head: String = chars.by_ref().take(40).collect();
    if chars.next().is_some() {
        format!("{head}…")
    } else {
        head
    }
}

/// 同路径判定：Windows 分隔符与大小写等价。
pub fn same_pdf_path(a: &Path, b: &Path) -> bool {
    let normalize = |path: &Path| {
        path.to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase()
    };
    normalize(a) == normalize(b)
}

/// 读取活动 PDF 字节：优先内存快照，兼容测试/旧路径单独设置。
fn active_pdf_bytes(state: &ToolState) -> Result<Vec<u8>, String> {
    if !state.pdf_bytes.is_empty() {
        return Ok(state.pdf_bytes.clone());
    }
    let path = state
        .file
        .as_ref()
        .ok_or_else(|| "no PDF bytes or path".to_string())?;
    std::fs::read(path).map_err(|error| error.to_string())
}

/// 活动 PDF 是否存在未保存表单/标注改动。
pub fn pdf_dirty(state: &ToolState) -> bool {
    if !state.pdf_overlays.is_empty() {
        return true;
    }
    let mut values = state.pdf_form_values.clone();
    for (name, edit) in &state.pdf_form_edits {
        values.insert(name.clone(), edit.text.clone());
    }
    pdf_form::has_changed(&state.pdf_form_fields, &values)
}

/// 把活动 PDF 工作区写回当前标签快照。
fn stash_active_pdf(state: &mut ToolState) {
    let Some(LoadedDocument::Pdf(doc)) = state.document.clone() else {
        return;
    };
    let index = state.active_pdf_tab;
    if index >= state.pdf_tabs.len() {
        return;
    }
    let dirty = pdf_dirty(state);
    let tab = &mut state.pdf_tabs[index];
    tab.path.clone_from(&state.file);
    tab.bytes.clone_from(&state.pdf_bytes);
    tab.doc = doc;
    tab.page_index = state.page_index;
    tab.zoom = state.pdf_zoom;
    tab.continuous = state.pdf_continuous;
    tab.form_fields.clone_from(&state.pdf_form_fields);
    tab.form_values.clone_from(&state.pdf_form_values);
    tab.form_edits.clone_from(&state.pdf_form_edits);
    tab.overlays.clone_from(&state.pdf_overlays);
    tab.overlay_seq = state.pdf_overlay_seq;
    tab.side_tab = state.pdf_side_tab;
    tab.range.clone_from(&state.pdf_range.text);
    tab.edit_status.clone_from(&state.pdf_edit_status);
    tab.dirty = dirty;
}

/// 把指定标签快照恢复到活动字段，返回应显示的页码。
fn restore_pdf_tab(state: &mut ToolState, index: usize) -> usize {
    let tab = state.pdf_tabs[index].clone();
    let page_count = tab.doc.page_count.max(1);
    let page = tab.page_index.min(page_count - 1);

    state.active_pdf_tab = index;
    state.file.clone_from(&tab.path);
    state.pdf_bytes = tab.bytes;
    state.document_bytes = state.pdf_bytes.len();
    state.document_ext = "pdf".to_string();
    state.document = Some(LoadedDocument::Pdf(tab.doc.clone()));
    state.page_index = page;
    state.pdf_zoom = tab.zoom;
    state.pdf_continuous = tab.continuous;
    state.pdf_page_png = None;
    state.pdf_page_images.clear();
    state.pdf_pending.clear();
    state.pdf_images_version = state.pdf_images_version.wrapping_add(1);
    state.pdf_generation = state.pdf_generation.wrapping_add(1);
    state.pdf_page_sizes.clone_from(&tab.doc.page_sizes);
    state.pdf_form_fields = tab.form_fields;
    state.pdf_form_values = tab.form_values;
    state.pdf_form_edits = tab.form_edits;
    state.pdf_side_tab = tab.side_tab;
    state.pdf_overlays = tab.overlays;
    state.pdf_overlay_draft = None;
    state.pdf_overlay_seq = tab.overlay_seq;
    state.pdf_range = TextEdit::new(tab.range);
    state.pdf_edit_status = tab.edit_status;
    state.pdf_close_confirm = None;
    state.error = None;
    refresh_derived_text(state);
    page
}

/// 创建/替换一个 PDF 标签并激活。
fn install_pdf_tab(
    state: &mut ToolState,
    title: String,
    path: Option<PathBuf>,
    bytes: Vec<u8>,
    doc: pdf::PdfDoc,
    fields: Vec<pdf_form::FormField>,
) {
    if !state.pdf_tabs.is_empty() {
        stash_active_pdf(state);
    }
    let form_values = pdf_form::initial_values(&fields);
    let form_edits = fields
        .iter()
        .filter(|field| matches!(field.kind, pdf_form::FieldKind::Text))
        .map(|field| (field.name.clone(), TextEdit::new(field.value.clone())))
        .collect();
    let existing = path.as_deref().and_then(|candidate| {
        state.pdf_tabs.iter().position(|tab| {
            tab.path
                .as_deref()
                .is_some_and(|open| same_pdf_path(open, candidate))
        })
    });
    let tab = PdfTab {
        title,
        path,
        bytes,
        doc,
        page_index: 0,
        zoom: 1.5,
        continuous: state.pdf_continuous,
        form_fields: fields,
        form_values,
        form_edits,
        overlays: Vec::new(),
        overlay_seq: 0,
        side_tab: 0,
        range: String::new(),
        edit_status: None,
        dirty: false,
    };
    let index = if let Some(index) = existing {
        state.pdf_tabs[index] = tab;
        index
    } else {
        state.pdf_tabs.push(tab);
        state.pdf_tabs.len() - 1
    };
    restore_pdf_tab(state, index);
}

/// 从内存字节打开 PDF 为新标签；同路径复用并刷新。
///
/// # Errors
///
/// 超过大小上限、加密或解析失败时返回可读错误，不改变现有标签。
pub fn open_pdf_bytes(
    app: &mut QraftApp,
    title: String,
    path: Option<PathBuf>,
    bytes: Vec<u8>,
) -> Result<(), String> {
    let lang = app.lang;
    let doc = load_pdf(&bytes, lang)?;
    let fields = pdf_form::extract_fields(&bytes).unwrap_or_default();
    let (page, continuous) = {
        let state = app.tool_state("pdf_editor");
        install_pdf_tab(state, title, path, bytes, doc, fields);
        (state.page_index, state.pdf_continuous)
    };
    if continuous {
        reset_pdf_continuous(app);
        request_pdf_pages(app, page.saturating_sub(1)..page.saturating_add(2));
    } else {
        show_pdf_page(app, page);
    }
    Ok(())
}

/// 切换 PDF 标签：保存当前快照，恢复目标标签并触发渲染。
pub fn switch_pdf_tab(app: &mut QraftApp, index: usize) {
    let switched = {
        let Some(state) = app.tools.get_mut("pdf_editor") else {
            return;
        };
        if index >= state.pdf_tabs.len() || index == state.active_pdf_tab {
            return;
        }
        stash_active_pdf(state);
        state.pdf_close_confirm = None;
        let page = restore_pdf_tab(state, index);
        (page, state.pdf_continuous)
    };
    let (page, continuous) = switched;
    if continuous {
        reset_pdf_continuous(app);
        request_pdf_pages(app, page.saturating_sub(1)..page.saturating_add(2));
    } else {
        show_pdf_page(app, page);
    }
}

/// 循环切换 PDF 标签（Ctrl+Tab / Ctrl+Shift+Tab）；返回新标签下标。
pub fn cycle_pdf_tab(app: &mut QraftApp, forward: bool) -> Option<usize> {
    let state = app.tools.get("pdf_editor")?;
    let len = state.pdf_tabs.len();
    if len < 2 {
        return None;
    }
    let current = state.active_pdf_tab.min(len - 1);
    let next = if forward {
        (current + 1) % len
    } else {
        (current + len - 1) % len
    };
    switch_pdf_tab(app, next);
    Some(next)
}

/// 清除活动 PDF 工作区（最后一个标签关闭后）。
fn clear_pdf_workspace(state: &mut ToolState) {
    state.file = None;
    state.document = None;
    state.pdf_bytes.clear();
    state.document_bytes = 0;
    state.page_index = 0;
    state.pdf_page_png = None;
    state.pdf_page_images.clear();
    state.pdf_pending.clear();
    state.pdf_images_version = state.pdf_images_version.wrapping_add(1);
    state.pdf_generation = state.pdf_generation.wrapping_add(1);
    state.pdf_page_sizes.clear();
    state.pdf_form_fields.clear();
    state.pdf_form_values.clear();
    state.pdf_form_edits.clear();
    state.pdf_overlays.clear();
    state.pdf_overlay_draft = None;
    state.pdf_overlay_seq = 0;
    state.pdf_range = TextEdit::new("");
    state.pdf_edit_status = None;
    state.pdf_close_confirm = None;
    state.active_pdf_tab = 0;
    state.error = None;
    state.status = None;
}

/// 立即关闭指定标签（不询问）；活动标签关闭后激活相邻标签。
fn close_pdf_tab_now(app: &mut QraftApp, index: usize) {
    let next = {
        let Some(state) = app.tools.get_mut("pdf_editor") else {
            return;
        };
        if index >= state.pdf_tabs.len() {
            return;
        }
        let active = state.active_pdf_tab;
        let was_active = index == active;
        if was_active {
            stash_active_pdf(state);
        }
        state.pdf_close_confirm = None;
        state.pdf_tabs.remove(index);
        if state.pdf_tabs.is_empty() {
            clear_pdf_workspace(state);
            None
        } else {
            let next = if was_active {
                index.min(state.pdf_tabs.len() - 1)
            } else if active > index {
                active - 1
            } else {
                active
            };
            if was_active {
                let page = restore_pdf_tab(state, next);
                Some((page, state.pdf_continuous))
            } else {
                state.active_pdf_tab = next;
                None
            }
        }
    };
    if let Some((page, continuous)) = next {
        if continuous {
            reset_pdf_continuous(app);
            request_pdf_pages(app, page.saturating_sub(1)..page.saturating_add(2));
        } else {
            show_pdf_page(app, page);
        }
    }
}

/// 请求关闭标签：脏标签进入确认态，干净标签直接关闭。
pub fn request_close_pdf_tab(app: &mut QraftApp, index: usize) {
    let dirty = {
        let Some(state) = app.tools.get("pdf_editor") else {
            return;
        };
        if index >= state.pdf_tabs.len() {
            return;
        }
        if index == state.active_pdf_tab {
            pdf_dirty(state)
        } else {
            state.pdf_tabs[index].dirty
        }
    };
    if dirty {
        app.tool_state("pdf_editor").pdf_close_confirm = Some(index);
    } else {
        close_pdf_tab_now(app, index);
    }
}

/// 取消关闭确认。
pub fn cancel_pdf_close(app: &mut QraftApp) {
    app.tool_state("pdf_editor").pdf_close_confirm = None;
}

/// 放弃修改并关闭待确认标签。
pub fn discard_pdf_close(app: &mut QraftApp) {
    let Some(index) = app.tool_state("pdf_editor").pdf_close_confirm else {
        return;
    };
    close_pdf_tab_now(app, index);
}

/// 把活动 Office 工作区写回当前标签快照。
fn stash_active_office(state: &mut ToolState) {
    let Some(LoadedDocument::Office(doc)) = state.document.clone() else {
        return;
    };
    let index = state.active_office_tab;
    if index >= state.office_tabs.len() {
        return;
    }
    let tab = &mut state.office_tabs[index];
    tab.path.clone_from(&state.file);
    tab.bytes.clone_from(&state.office_bytes);
    tab.ext.clone_from(&state.document_ext);
    tab.doc = doc;
    tab.layout.clone_from(&state.office_layout);
    tab.sheet_index = state.sheet_index;
    tab.slide_index = state.slide_index;
    tab.edit_sheets.clone_from(&state.edit_sheets);
    tab.office_edit_mode = state.office_edit_mode;
    tab.input.clone_from(&state.input.text);
    tab.error.clone_from(&state.error);
    tab.status.clone_from(&state.status);
}

/// 把指定 Office 标签快照恢复到活动字段。
fn restore_office_tab(state: &mut ToolState, index: usize) {
    let tab = state.office_tabs[index].clone();
    state.active_office_tab = index;
    state.file.clone_from(&tab.path);
    state.office_bytes = tab.bytes;
    state.document_bytes = state.office_bytes.len();
    state.document_ext = tab.ext;
    state.document = Some(LoadedDocument::Office(tab.doc));
    state.office_layout = tab.layout;
    state.page_index = 0;
    state.sheet_index = tab.sheet_index;
    state.slide_index = tab.slide_index;
    state.edit_sheets = tab.edit_sheets;
    state.cell_edit = None;
    state.office_edit_mode = tab.office_edit_mode;
    state.input = TextEdit::new(tab.input);
    state.error = tab.error;
    state.status = tab.status;
    refresh_derived_text(state);
}

/// 创建/替换一个 Office 标签并激活；同路径复用并刷新。
fn install_office_tab(
    state: &mut ToolState,
    title: String,
    path: Option<PathBuf>,
    bytes: Vec<u8>,
    ext: String,
    doc: office::OfficeDoc,
) {
    if !state.office_tabs.is_empty() {
        stash_active_office(state);
    }
    let existing = path.as_deref().and_then(|candidate| {
        state.office_tabs.iter().position(|tab| {
            tab.path
                .as_deref()
                .is_some_and(|open| same_pdf_path(open, candidate))
        })
    });
    let layout = crate::logic::office_layout::parse_office_layout(&bytes, &ext);
    let tab = OfficeTab {
        title,
        path,
        bytes,
        ext,
        doc,
        layout,
        sheet_index: 0,
        slide_index: 0,
        edit_sheets: std::collections::BTreeMap::new(),
        office_edit_mode: false,
        input: String::new(),
        error: None,
        status: None,
    };
    let index = if let Some(index) = existing {
        state.office_tabs[index] = tab;
        index
    } else {
        state.office_tabs.push(tab);
        state.office_tabs.len() - 1
    };
    restore_office_tab(state, index);
}

/// 切换 Office 标签：保存当前快照并恢复目标标签。
pub fn switch_office_tab(app: &mut QraftApp, index: usize) {
    let Some(state) = app.tools.get_mut("office_editor") else {
        return;
    };
    if index >= state.office_tabs.len() || index == state.active_office_tab {
        return;
    }
    stash_active_office(state);
    restore_office_tab(state, index);
}

/// 循环切换 Office 标签（Ctrl+Tab / Ctrl+Shift+Tab）；返回新标签下标。
pub fn cycle_office_tab(app: &mut QraftApp, forward: bool) -> Option<usize> {
    let state = app.tools.get("office_editor")?;
    let len = state.office_tabs.len();
    if len < 2 {
        return None;
    }
    let current = state.active_office_tab.min(len - 1);
    let next = if forward {
        (current + 1) % len
    } else {
        (current + len - 1) % len
    };
    switch_office_tab(app, next);
    Some(next)
}

/// 清除活动 Office 工作区（最后一个标签关闭后）。
fn clear_office_workspace(state: &mut ToolState) {
    state.file = None;
    state.office_bytes.clear();
    state.office_layout = None;
    state.document = None;
    state.document_bytes = 0;
    state.document_ext.clear();
    state.sheet_index = 0;
    state.slide_index = 0;
    state.edit_sheets.clear();
    state.cell_edit = None;
    state.office_edit_mode = false;
    state.input = TextEdit::new("");
    state.output = TextEdit::new("");
    state.output_text.clear();
    state.error = None;
    state.status = None;
    state.active_office_tab = 0;
}

/// 关闭 Office 标签；活动标签关闭后激活相邻标签。
pub fn close_office_tab(app: &mut QraftApp, index: usize) {
    let Some(state) = app.tools.get_mut("office_editor") else {
        return;
    };
    if index >= state.office_tabs.len() {
        return;
    }
    let active = state.active_office_tab;
    let was_active = index == active;
    if was_active {
        stash_active_office(state);
    }
    state.office_tabs.remove(index);
    if state.office_tabs.is_empty() {
        clear_office_workspace(state);
        return;
    }
    let next = if was_active {
        index.min(state.office_tabs.len() - 1)
    } else if active > index {
        active - 1
    } else {
        active
    };
    if was_active {
        restore_office_tab(state, next);
    } else {
        state.active_office_tab = next;
    }
}

/// Markdown 文件扩展名。
pub const MARKDOWN_EXTENSIONS: &[&str] = &["md", "markdown", "mdx"];
/// PDF 扩展名。
pub const PDF_EXTENSIONS: &[&str] = &["pdf"];
/// Office 扩展名（与 GPUI 工具条一致）。
pub const OFFICE_EXTENSIONS: &[&str] = &[
    "docx", "docm", "xlsx", "xlsm", "xlsb", "ods", "pptx", "pptm", "doc", "xls", "ppt",
];

/// 是否为文档类工具。
#[must_use]
pub fn is_document_tool(tool_id: &str) -> bool {
    matches!(tool_id, "pdf_editor" | "office_editor" | "markdown_editor")
}

/// 按扩展名选择文件关联入口。
#[must_use]
pub fn tool_for_path(path: &Path) -> Option<&'static str> {
    let extension = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())?;
    if PDF_EXTENSIONS.contains(&extension.as_str()) {
        return Some("pdf_editor");
    }
    if OFFICE_EXTENSIONS.contains(&extension.as_str()) {
        return Some("office_editor");
    }
    if MARKDOWN_EXTENSIONS.contains(&extension.as_str()) {
        return Some("markdown_editor");
    }
    None
}

/// 把文件送入对应文档工具；Markdown 同步读取为可编辑文本。
pub fn open_path(app: &mut QraftApp, tool_id: &'static str, path: PathBuf) {
    if tool_id == "markdown_editor" {
        open_markdown(app, path);
    } else {
        load_document(app, tool_id, path);
    }
}

/// Markdown 文件名标题（标签显示名）。
fn markdown_file_title(path: &Path) -> String {
    path.file_name().map_or_else(
        || "untitled.md".to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// 分配下一个 Markdown 文档 id。
fn alloc_markdown_id(state: &mut ToolState) -> u64 {
    let id = state.markdown_next_id.max(1);
    state.markdown_next_id = id.saturating_add(1);
    id
}

/// 创建空白 Markdown 草稿标签并激活返回下标。
fn push_markdown_draft(state: &mut ToolState, content: String, saved: String) -> usize {
    let id = alloc_markdown_id(state);
    let auto = format!("md-{id}");
    let title = derive_markdown_title(&content).unwrap_or_else(|| auto.clone());
    state.markdown_tabs.push(MarkdownTab {
        id,
        title,
        auto_title: Some(auto),
        pinned: false,
        path: None,
        text: TextEdit::new(content),
        saved_text: saved,
        saved_mtime: None,
        encoding: "utf-8".to_string(),
    });
    state.markdown_tabs.len() - 1
}

/// Rich 模式输入模型的固定键名（`state.texts`）。
const MARKDOWN_RICH_KEY: &str = "markdown_rich";

/// 把 Rich 模型序列化回 Markdown 源文本（仅当当前视图为 Rich 且模型归属活动标签）。
fn sync_markdown_rich_text(state: &mut ToolState) {
    if state.markdown_view_mode != MarkdownViewMode::Rich {
        return;
    }
    let active_id = state
        .markdown_tabs
        .get(state.markdown_active_tab)
        .map(|tab| tab.id);
    if state.markdown_rich_tab != active_id {
        return;
    }
    let Some(rich) = state.texts.get(MARKDOWN_RICH_KEY) else {
        return;
    };
    let markdown = crate::logic::markdown_rich::rich_to_markdown(rich, &state.markdown_rich_langs);
    if state.input.text != markdown {
        state.input = TextEdit::new(markdown);
        invalidate_markdown_derived(state);
    }
}

/// 从当前 Markdown 源构建 Rich 模型。
fn build_markdown_rich(state: &mut ToolState) {
    let doc = crate::logic::markdown_rich::markdown_to_rich(&state.input.text);
    state.texts.insert(MARKDOWN_RICH_KEY, doc.edit);
    state.markdown_rich_langs = doc.code_langs;
    state.markdown_rich_tab = state
        .markdown_tabs
        .get(state.markdown_active_tab)
        .map(|tab| tab.id);
}

/// 标签切换/打开/关闭后如有必要重建 Rich 模型。
fn refresh_markdown_rich_after_tab_change(state: &mut ToolState) {
    if state.markdown_view_mode != MarkdownViewMode::Rich {
        return;
    }
    build_markdown_rich(state);
}

/// Rich 编辑回调：实时把富文本同步回 Markdown 源并写回活动标签快照。
pub fn sync_markdown_rich_on_change(app: &mut QraftApp) {
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return;
    };
    sync_markdown_rich_text(state);
    stash_active_markdown_raw(state);
}

/// Rich 模式切换内联标记（粗体/斜体/删除线/行内代码）。
pub fn markdown_rich_toggle_mark(app: &mut QraftApp, mark: rune::Mark) {
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return;
    };
    if state.markdown_view_mode != MarkdownViewMode::Rich {
        return;
    }
    if let Some(rich) = state.texts.get_mut(MARKDOWN_RICH_KEY) {
        rich.toggle_mark(mark);
    }
    sync_markdown_rich_text(state);
    stash_active_markdown_raw(state);
}

/// Rich 模式切换段落块（标题/引用/列表/代码块/分隔线/正文）。
pub fn markdown_rich_toggle_block(app: &mut QraftApp, block: rune::Block) {
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return;
    };
    if state.markdown_view_mode != MarkdownViewMode::Rich {
        return;
    }
    if let Some(rich) = state.texts.get_mut(MARKDOWN_RICH_KEY) {
        rich.toggle_block(block);
    }
    sync_markdown_rich_text(state);
    stash_active_markdown_raw(state);
}

/// Rich 模式切换当前列表段落的任务勾选状态；非列表段落或模型未加载时返回 `false`。
#[allow(clippy::option_if_let_else)]
pub fn markdown_rich_toggle_task(app: &mut QraftApp) -> bool {
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return false;
    };
    if state.markdown_view_mode != MarkdownViewMode::Rich {
        return false;
    }
    let Some(rich) = state.texts.get_mut(MARKDOWN_RICH_KEY) else {
        return false;
    };
    let caret = rich.focus.min(rich.text.len());
    let Some(paragraph) = rich
        .paragraphs()
        .into_iter()
        .find(|paragraph| paragraph.range.start <= caret && caret <= paragraph.range.end)
    else {
        return false;
    };
    if !matches!(
        paragraph.block,
        rune::Block::Bullet(_) | rune::Block::Numbered(_)
    ) {
        return false;
    }
    let range = paragraph.range;
    let raw = rich.text.get(range.clone()).unwrap_or("");
    let checked_glyph = crate::logic::markdown_rich::TASK_CHECKED;
    let unchecked_glyph = crate::logic::markdown_rich::TASK_UNCHECKED;
    let (replace_len, replacement) = if let Some(rest) = raw.strip_prefix(checked_glyph) {
        let space = rest.starts_with(' ');
        (
            checked_glyph.len() + usize::from(space),
            if space {
                format!("{unchecked_glyph} ")
            } else {
                unchecked_glyph.to_string()
            },
        )
    } else if let Some(rest) = raw.strip_prefix(unchecked_glyph) {
        let space = rest.starts_with(' ');
        (
            unchecked_glyph.len() + usize::from(space),
            if space {
                format!("{checked_glyph} ")
            } else {
                checked_glyph.to_string()
            },
        )
    } else {
        (0, format!("{unchecked_glyph} "))
    };
    rich.set_selection(range.start, range.start + replace_len);
    rich.insert(&replacement);
    if replace_len == 0 {
        rich.set_caret(range.start + replacement.len());
    }
    sync_markdown_rich_text(state);
    stash_active_markdown_raw(state);
    true
}

/// Rich 工具栏：当前选区是否带某内联标记。
pub fn markdown_rich_has_mark(state: &ToolState, mark: &rune::Mark) -> bool {
    state
        .texts
        .get(MARKDOWN_RICH_KEY)
        .is_some_and(|rich| rich.has_mark(mark))
}

/// Rich 工具栏：当前段块。
pub fn markdown_rich_active_block(state: &ToolState) -> rune::Block {
    state
        .texts
        .get(MARKDOWN_RICH_KEY)
        .map_or(rune::Block::Paragraph, rune::TextEdit::active_block)
}

/// 把活动 Markdown 字段写回当前标签快照（含 Rich 模型 → Markdown 同步）。
fn stash_active_markdown(state: &mut ToolState) {
    sync_markdown_rich_text(state);
    stash_active_markdown_raw(state);
}

fn stash_active_markdown_raw(state: &mut ToolState) {
    if state.markdown_tabs.is_empty() {
        let index = push_markdown_draft(state, state.input.text.clone(), state.saved_text.clone());
        if let Some(tab) = state.markdown_tabs.get_mut(index) {
            tab.path.clone_from(&state.file);
            tab.saved_mtime = state.saved_mtime;
        }
        state.markdown_active_tab = index;
        return;
    }
    let index = state
        .markdown_active_tab
        .min(state.markdown_tabs.len().saturating_sub(1));
    let text = state.input.clone();
    let file = state.file.clone();
    let saved_text = state.saved_text.clone();
    let saved_mtime = state.saved_mtime;
    let derived = derive_markdown_title(&text.text);
    let tab = &mut state.markdown_tabs[index];
    tab.path = file;
    tab.text = text;
    tab.saved_text = saved_text;
    tab.saved_mtime = saved_mtime;
    if tab.auto_title.is_some() {
        if let Some(title) = derived {
            tab.title = title;
        } else if let Some(auto) = &tab.auto_title {
            tab.title.clone_from(auto);
        }
    } else if tab.title.is_empty()
        && let Some(path) = &tab.path
    {
        tab.title = markdown_file_title(path);
    }
    state.markdown_active_tab = index;
}

/// 把指定标签快照恢复到活动字段。
fn restore_markdown_tab(state: &mut ToolState, index: usize) {
    let Some(tab) = state.markdown_tabs.get(index).cloned() else {
        return;
    };
    state.markdown_active_tab = index;
    state.file = tab.path;
    state.input = tab.text;
    invalidate_markdown_derived(state);
    state.saved_text = tab.saved_text;
    state.saved_mtime = tab.saved_mtime;
    state.error = None;
    state.status = None;
    state.markdown_close_confirm = None;
    state.markdown_rename = None;
    state.markdown_active_outline = None;
}

/// 确保 Markdown 工作区已从 `prefs.json` 水合；首次使用注入示例文档。
pub fn ensure_markdown_loaded(app: &mut QraftApp) {
    let lang = app.lang;
    let state = app.tools.ensure("markdown_editor");
    if state.markdown_loaded {
        return;
    }
    state.markdown_loaded = true;
    let prefs = app.prefs.markdown_workspace.clone();
    state.markdown_view_mode = MarkdownViewMode::from_id(&prefs.view_mode);
    state.markdown_theme = MarkdownTheme::from_id(&prefs.theme);
    state.markdown_narrow = prefs.content_width != "adaptive";
    state.markdown_outline_open = prefs.outline_open;
    state.markdown_outline_list_open = prefs.outline_list_open;
    if prefs.docs.is_empty() {
        let sample = markdown_sample(lang).to_string();
        let index = push_markdown_draft(state, sample, String::new());
        restore_markdown_tab(state, index);
    } else {
        let mut tabs = Vec::new();
        let mut next_id = 1_u64;
        for doc in prefs.docs {
            let id = if doc.id == 0 { next_id } else { doc.id };
            next_id = next_id.max(id.saturating_add(1));
            let path = doc.path.filter(|path| !path.is_empty()).map(PathBuf::from);
            let saved_text = doc.saved_content.unwrap_or_else(|| doc.content.clone());
            let title = if doc.title.is_empty() {
                derive_markdown_title(&doc.content).unwrap_or_else(|| format!("md-{id}"))
            } else {
                doc.title
            };
            tabs.push(MarkdownTab {
                id,
                title,
                auto_title: doc.auto_title,
                pinned: doc.pinned,
                path,
                text: TextEdit::new(doc.content),
                saved_text,
                saved_mtime: doc.mtime_ms,
                encoding: doc.encoding.unwrap_or_else(|| "utf-8".to_string()),
            });
        }
        state.markdown_tabs = tabs;
        state.markdown_next_id = next_id;
        let active = prefs
            .active_doc_id
            .and_then(|id| state.markdown_tabs.iter().position(|tab| tab.id == id))
            .unwrap_or(0);
        restore_markdown_tab(state, active);
    }
    refresh_markdown_rich_after_tab_change(state);
}

/// 把当前工作区写入 `prefs.json#markdownWorkspace`（保留其它已发布字段）。
pub fn persist_markdown_workspace(app: &mut QraftApp) {
    let snapshot = {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        if !state.markdown_loaded {
            return;
        }
        stash_active_markdown(state);
        let active_id = state
            .markdown_tabs
            .get(state.markdown_active_tab)
            .map(|tab| tab.id);
        let docs = state
            .markdown_tabs
            .iter()
            .map(|tab| crate::prefs::MarkdownDocPrefs {
                id: tab.id,
                title: tab.title.clone(),
                auto_title: tab.auto_title.clone(),
                pinned: tab.pinned,
                content: tab.text.text.clone(),
                path: tab.path.as_ref().map(|path| path.display().to_string()),
                saved_content: tab.path.as_ref().map(|_| tab.saved_text.clone()),
                mtime_ms: tab.saved_mtime,
                encoding: Some(tab.encoding.clone()),
            })
            .collect();
        state.markdown_persist_fingerprint = markdown_fingerprint(state);
        state.markdown_last_persist = Some(std::time::Instant::now());
        crate::prefs::MarkdownWorkspacePrefs {
            view_mode: state.markdown_view_mode.id().to_string(),
            theme: state.markdown_theme.id().to_string(),
            content_width: if state.markdown_narrow {
                "narrow"
            } else {
                "adaptive"
            }
            .to_string(),
            outline_open: state.markdown_outline_open,
            outline_list_open: state.markdown_outline_list_open,
            docs,
            active_doc_id: active_id,
        }
    };
    app.prefs.markdown_workspace = snapshot;
    app.prefs.save();
}

/// 工作区指纹（用于轮询自动持久化的节流比较）。
fn markdown_fingerprint(state: &ToolState) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    state.markdown_view_mode.id().hash(&mut hasher);
    state.markdown_theme.id().hash(&mut hasher);
    state.markdown_narrow.hash(&mut hasher);
    state.markdown_outline_open.hash(&mut hasher);
    state.markdown_outline_list_open.hash(&mut hasher);
    state.markdown_active_tab.hash(&mut hasher);
    let active = state
        .markdown_active_tab
        .min(state.markdown_tabs.len().saturating_sub(1));
    for (index, tab) in state.markdown_tabs.iter().enumerate() {
        let text = if index == active {
            state.input.text.as_str()
        } else {
            tab.text.text.as_str()
        };
        tab.id.hash(&mut hasher);
        tab.title.hash(&mut hasher);
        tab.pinned.hash(&mut hasher);
        tab.path.hash(&mut hasher);
        text.hash(&mut hasher);
        tab.saved_text.hash(&mut hasher);
    }
    hasher.finish()
}

/// 每帧轮询：Markdown 工作区有未落盘改动时按 800ms 节流写盘。
pub fn poll_markdown_autosave(app: &mut QraftApp) -> bool {
    // 无头场景（--snap/--tree）只读渲染，不把临时场景写入真实偏好。
    if rune::is_headless() {
        return false;
    }
    let now = std::time::Instant::now();
    let dirty = {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return false;
        };
        if !state.markdown_loaded {
            return false;
        }
        if state
            .markdown_last_persist
            .is_some_and(|last| now.duration_since(last) < std::time::Duration::from_millis(800))
        {
            return false;
        }
        let dirty = markdown_fingerprint(state) != state.markdown_persist_fingerprint;
        if !dirty {
            // 干净态也推进节拍：空闲时不每帧对全文重算指纹（仅在 800ms 窗口后检查一次）。
            state.markdown_last_persist = Some(now);
        }
        dirty
    };
    if !dirty {
        return false;
    }
    persist_markdown_workspace(app);
    true
}

/// 每帧轮询：按 2s 节流检查有路径 Markdown 标签的磁盘内容变化，标记外部修改。
pub fn poll_markdown_external(app: &mut QraftApp) -> bool {
    if rune::is_headless() {
        return false;
    }
    let now = std::time::Instant::now();
    let snapshot = {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return false;
        };
        if !state.markdown_loaded {
            return false;
        }
        if state
            .markdown_mtime_checked
            .is_some_and(|last| now.duration_since(last) < std::time::Duration::from_secs(2))
        {
            return false;
        }
        state.markdown_mtime_checked = Some(now);
        let active = state
            .markdown_active_tab
            .min(state.markdown_tabs.len().saturating_sub(1));
        state
            .markdown_tabs
            .iter()
            .enumerate()
            .filter_map(|(index, tab)| {
                let path = tab.path.clone()?;
                let saved = if index == active {
                    state.saved_text.clone()
                } else {
                    tab.saved_text.clone()
                };
                Some((
                    index,
                    tab.id,
                    path,
                    tab.saved_mtime,
                    saved,
                    index == active,
                    state.markdown_external.contains(&tab.id),
                ))
            })
            .collect::<Vec<_>>()
    };
    let mut results = Vec::new();
    for (index, id, path, expected, saved, active, flagged) in snapshot {
        let mtime = file_mtime_ms(&path);
        if mtime == expected && flagged {
            continue;
        }
        let changed = if mtime == expected && !flagged {
            false
        } else {
            let metadata_len = std::fs::metadata(&path).map_or(0, |meta| meta.len());
            if metadata_len > 8 * 1024 * 1024 {
                mtime != expected
            } else {
                read_markdown_disk(&path).map_or(true, |(disk, _)| disk != saved)
            }
        };
        results.push((index, id, mtime, changed, active));
    }
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return false;
    };
    let mut changed_ui = false;
    for (index, id, mtime, changed, active) in results {
        if changed {
            changed_ui |= state.markdown_external.insert(id);
        } else {
            changed_ui |= state.markdown_external.remove(&id);
            if let Some(tab) = state.markdown_tabs.get_mut(index) {
                tab.saved_mtime = mtime;
            }
            if active {
                state.saved_mtime = mtime;
            }
        }
    }
    changed_ui
}

/// 重新从磁盘载入指定 Markdown 标签（放弃该标签内存草稿并清除外部修改/冲突态）。
pub fn markdown_reload_external(app: &mut QraftApp, tab_id: u64) -> bool {
    let lang = app.lang;
    let target = {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return false;
        };
        if let Some(index) = state.markdown_tabs.iter().position(|tab| tab.id == tab_id) {
            stash_active_markdown(state);
            Some((index, state.markdown_tabs[index].path.clone()))
        } else {
            None
        }
    };
    let Some((index, Some(path))) = target else {
        return false;
    };
    let (disk, encoding) = match read_markdown_disk(&path) {
        Ok(loaded) => loaded,
        Err(error) => {
            let message = format!("{}: {error}", bi(lang, "无法重新载入", "Cannot reload"));
            if let Some(state) = app.tools.get_mut("markdown_editor") {
                state.error = Some(message.clone());
            }
            app.notify_error(
                bi(lang, "无法重新载入", "Cannot reload").to_string(),
                message,
            );
            return false;
        }
    };
    let mtime = file_mtime_ms(&path);
    {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return false;
        };
        let active = state
            .markdown_active_tab
            .min(state.markdown_tabs.len().saturating_sub(1));
        {
            let Some(tab) = state.markdown_tabs.get_mut(index) else {
                return false;
            };
            tab.text = TextEdit::new(disk.clone());
            tab.saved_text.clone_from(&disk);
            tab.saved_mtime = mtime;
            tab.encoding.clone_from(&encoding);
        }
        if index == active {
            state.input = TextEdit::new(disk.clone());
            invalidate_markdown_derived(state);
            state.saved_text = disk;
            state.saved_mtime = mtime;
            state.file = Some(path.clone());
            state.error = None;
            state.markdown_active_outline = None;
        }
        state.markdown_external.remove(&tab_id);
        if state.markdown_conflict == Some(tab_id) {
            state.markdown_conflict = None;
        }
        state.markdown_close_after_save = None;
        if index == active {
            refresh_markdown_rich_after_tab_change(state);
        }
    };
    app.markdown_close_pending = false;
    app.close_requested = false;
    persist_markdown_workspace(app);
    app.notify(
        bi(lang, "已重新载入", "Reloaded").to_string(),
        path.display().to_string(),
    );
    true
}

/// 保留本地内容，接受当前磁盘 mtime 作为新基准（不再提示该次外部修改）。
pub fn markdown_keep_local(app: &mut QraftApp, tab_id: u64) {
    {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        let Some(index) = state.markdown_tabs.iter().position(|tab| tab.id == tab_id) else {
            return;
        };
        let mtime = state.markdown_tabs[index]
            .path
            .as_ref()
            .and_then(|path| file_mtime_ms(path));
        let active = state
            .markdown_active_tab
            .min(state.markdown_tabs.len().saturating_sub(1));
        if let Some(tab) = state.markdown_tabs.get_mut(index) {
            tab.saved_mtime = mtime;
        }
        if index == active {
            state.saved_mtime = mtime;
        }
        state.markdown_external.remove(&tab_id);
        if state.markdown_conflict == Some(tab_id) {
            state.markdown_conflict = None;
        }
    }
    persist_markdown_workspace(app);
}

/// 取消保存冲突处理：关闭冲突条并结束挂起的保存/关闭流程。
pub fn cancel_markdown_conflict(app: &mut QraftApp) {
    if let Some(state) = app.tools.get_mut("markdown_editor") {
        state.markdown_conflict = None;
        state.markdown_close_after_save = None;
    }
    app.markdown_close_pending = false;
    app.close_requested = false;
}

/// 冲突条「覆盖保存」：忽略磁盘基准，直接写入当前活动正文。
pub fn markdown_overwrite_conflict(app: &mut QraftApp, tx: &mut Tx) {
    let target = {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        let Some(tab_id) = state.markdown_conflict else {
            return;
        };
        stash_active_markdown(state);
        let Some(index) = state.markdown_tabs.iter().position(|tab| tab.id == tab_id) else {
            state.markdown_conflict = None;
            return;
        };
        (
            tab_id,
            state.markdown_tabs[index].path.clone(),
            state.markdown_tabs[index].text.text.clone(),
        )
    };
    let (tab_id, Some(path), text) = target else {
        cancel_markdown_conflict(app);
        return;
    };
    let _ = write_markdown_file(app, path, text, tab_id, tx, true);
}

/// 活动标签的显示标题（活动标签按当前正文实时派生自动标题）。
pub fn markdown_tab_display_title(state: &ToolState, index: usize) -> String {
    let Some(tab) = state.markdown_tabs.get(index) else {
        return "untitled.md".to_string();
    };
    if index
        == state
            .markdown_active_tab
            .min(state.markdown_tabs.len().saturating_sub(1))
        && tab.auto_title.is_some()
    {
        return derive_markdown_title(&state.input.text)
            .or_else(|| tab.auto_title.clone())
            .unwrap_or_else(|| tab.title.clone());
    }
    tab.title.clone()
}

/// 标签显示顺序：固定标签在前，其余按创建顺序。
pub fn markdown_display_order(state: &ToolState) -> Vec<usize> {
    let mut order: Vec<usize> = (0..state.markdown_tabs.len()).collect();
    order.sort_by_key(|index| (!state.markdown_tabs[*index].pinned, *index));
    order
}

/// 读取磁盘 Markdown 文件并按探测编码解码；非 UTF-16 且含 NUL 的二进制文件拒绝。
fn read_markdown_disk(path: &Path) -> std::io::Result<(String, String)> {
    let bytes = std::fs::read(path)?;
    let encoding = qraft_runtime::media::text_encoding::detect_encoding(&bytes);
    if !matches!(encoding, "utf-16le" | "utf-16be") && bytes.contains(&0) {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "binary file",
        ));
    }
    let text = qraft_runtime::media::text_encoding::decode_text(&bytes, encoding);
    Ok((text, encoding.to_string()))
}

/// 读取 Markdown 文件到输入编辑器（多文档标签；同路径复用刷新）。
pub fn open_markdown(app: &mut QraftApp, path: PathBuf) {
    ensure_markdown_loaded(app);
    match read_markdown_disk(&path) {
        Ok((text, encoding)) => {
            let mtime = file_mtime_ms(&path);
            let title = markdown_file_title(&path);
            {
                let state = app.tools.ensure("markdown_editor");
                stash_active_markdown(state);
                let existing = state.markdown_tabs.iter().position(|tab| {
                    tab.path
                        .as_deref()
                        .is_some_and(|open| same_pdf_path(open, &path))
                });
                let pinned = existing.is_some_and(|index| state.markdown_tabs[index].pinned);
                let id = if let Some(index) = existing {
                    state.markdown_tabs[index].id
                } else {
                    alloc_markdown_id(state)
                };
                let tab = MarkdownTab {
                    id,
                    title,
                    auto_title: None,
                    pinned,
                    path: Some(path),
                    text: TextEdit::new(text.clone()),
                    saved_text: text,
                    saved_mtime: mtime,
                    encoding,
                };
                let index = if let Some(index) = existing {
                    state.markdown_tabs[index] = tab;
                    index
                } else {
                    state.markdown_tabs.push(tab);
                    state.markdown_tabs.len() - 1
                };
                restore_markdown_tab(state, index);
                state.error = None;
                state.status = None;
                refresh_markdown_rich_after_tab_change(state);
            }
            persist_markdown_workspace(app);
        }
        Err(error) => {
            let lang = app.lang;
            let state = app.tools.ensure("markdown_editor");
            state.file = Some(path);
            state.error = Some(format!(
                "{}: {error}",
                bi(lang, "无法读取文件", "Failed to open file")
            ));
        }
    }
}

/// Markdown 是否有未保存更改（任意标签；包含尚未写回标签的活动正文）。
pub fn markdown_dirty(app: &QraftApp) -> bool {
    let Some(state) = app.tools.get("markdown_editor") else {
        return false;
    };
    if state.markdown_tabs.is_empty() {
        return state.input.text != state.saved_text;
    }
    let active = state
        .markdown_active_tab
        .min(state.markdown_tabs.len().saturating_sub(1));
    state.markdown_tabs.iter().enumerate().any(|(index, tab)| {
        if index == active {
            state.input.text != state.saved_text
        } else {
            tab.dirty()
        }
    })
}

/// 放弃 Markdown 草稿并关闭窗口。
pub fn discard_markdown_close(app: &mut QraftApp) {
    app.markdown_close_pending = false;
    app.close_requested = false;
    if let Some(handle) = &app.handle {
        handle.close();
    }
}

/// 取消关闭并保留 Markdown 草稿。
pub fn cancel_markdown_close(app: &mut QraftApp) {
    app.markdown_close_pending = false;
    app.close_requested = false;
}

/// 新建空白 Markdown 文档标签（不再清空当前标签）。
pub fn new_markdown(app: &mut QraftApp) {
    ensure_markdown_loaded(app);
    {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        stash_active_markdown(state);
        let index = push_markdown_draft(state, String::new(), String::new());
        restore_markdown_tab(state, index);
        refresh_markdown_rich_after_tab_change(state);
    }
    persist_markdown_workspace(app);
}

/// 切换 Markdown 标签：保存当前快照并恢复目标标签。
pub fn switch_markdown_tab(app: &mut QraftApp, index: usize) {
    {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        if index >= state.markdown_tabs.len() {
            return;
        }
        let active = state
            .markdown_active_tab
            .min(state.markdown_tabs.len().saturating_sub(1));
        if index == active {
            return;
        }
        stash_active_markdown(state);
        restore_markdown_tab(state, index);
        refresh_markdown_rich_after_tab_change(state);
    }
    persist_markdown_workspace(app);
}

/// 循环切换 Markdown 标签（Ctrl+Tab / Ctrl+Shift+Tab）；返回新标签下标。
pub fn cycle_markdown_tab(app: &mut QraftApp, forward: bool) -> Option<usize> {
    let order = {
        let state = app.tools.get("markdown_editor")?;
        let order = markdown_display_order(state);
        if order.len() < 2 {
            return None;
        }
        let active = state
            .markdown_active_tab
            .min(state.markdown_tabs.len().saturating_sub(1));
        let position = order.iter().position(|index| *index == active)?;
        let next = if forward {
            (position + 1) % order.len()
        } else {
            (position + order.len() - 1) % order.len()
        };
        order[next]
    };
    switch_markdown_tab(app, order);
    Some(order)
}

/// 请求关闭 Markdown 标签：固定或脏标签弹确认条，干净标签直接关闭。
pub fn request_close_markdown_tab(app: &mut QraftApp, index: usize) {
    ensure_markdown_loaded(app);
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return;
    };
    if index >= state.markdown_tabs.len() {
        return;
    }
    stash_active_markdown(state);
    let active = state
        .markdown_active_tab
        .min(state.markdown_tabs.len().saturating_sub(1));
    if index != active {
        restore_markdown_tab(state, index);
        stash_active_markdown(state);
        restore_markdown_tab(state, active);
        refresh_markdown_rich_after_tab_change(state);
    }
    let pinned = state.markdown_tabs[index].pinned;
    let dirty = state.markdown_tabs[index].dirty();
    if pinned || dirty {
        state.markdown_close_confirm = Some(index);
        state.markdown_rename = None;
        return;
    }
    close_markdown_tab_now(app, index);
}

/// 实际移除标签；移除最后一个后补一个空白草稿。
fn close_markdown_tab_now(app: &mut QraftApp, index: usize) {
    {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        if index >= state.markdown_tabs.len() {
            return;
        }
        stash_active_markdown(state);
        let active = state
            .markdown_active_tab
            .min(state.markdown_tabs.len().saturating_sub(1));
        let was_active = index == active;
        state.markdown_tabs.remove(index);
        state.markdown_close_confirm = None;
        state.markdown_rename = None;
        if state.markdown_tabs.is_empty() {
            let blank = push_markdown_draft(state, String::new(), String::new());
            restore_markdown_tab(state, blank);
            refresh_markdown_rich_after_tab_change(state);
        } else if was_active {
            let next = index.min(state.markdown_tabs.len() - 1);
            restore_markdown_tab(state, next);
            refresh_markdown_rich_after_tab_change(state);
        } else if index < active {
            state.markdown_active_tab = active.saturating_sub(1);
        }
        state.markdown_loaded = true;
    }
    persist_markdown_workspace(app);
}

/// 取消关闭标签确认。
pub fn cancel_markdown_tab_close(app: &mut QraftApp) {
    if let Some(state) = app.tools.get_mut("markdown_editor") {
        state.markdown_close_confirm = None;
    }
}

/// 确认关闭：「不保存」或固定标签「关闭」直接移除标签。
pub fn discard_markdown_close_tab(app: &mut QraftApp) {
    let index = app
        .tools
        .get_mut("markdown_editor")
        .and_then(|state| state.markdown_close_confirm.take());
    if let Some(index) = index {
        close_markdown_tab_now(app, index);
    }
}

/// 确认关闭：「保存并关闭」先写盘（无路径时弹另存为），成功后收起标签。
pub fn save_and_close_markdown_tab(app: &mut QraftApp, tx: &mut Tx) {
    ensure_markdown_loaded(app);
    let ready = {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        let Some(index) = state.markdown_close_confirm.take() else {
            return;
        };
        if index >= state.markdown_tabs.len() {
            return;
        }
        stash_active_markdown(state);
        if state.markdown_tabs[index].pinned {
            return;
        }
        let active = state
            .markdown_active_tab
            .min(state.markdown_tabs.len().saturating_sub(1));
        if index != active {
            restore_markdown_tab(state, index);
        }
        let id = state.markdown_tabs[index].id;
        state.markdown_close_after_save = Some(id);
        true
    };
    if ready {
        save_markdown(app, tx, false);
    }
}

/// 关闭 Markdown 当前文档（标题栏菜单/快捷键）：等价于请求关闭活动标签。
pub fn close_markdown(app: &mut QraftApp) {
    ensure_markdown_loaded(app);
    let index = app
        .tools
        .get("markdown_editor")
        .map_or(0, |state| state.markdown_active_tab);
    request_close_markdown_tab(app, index);
}

/// 清空当前 Markdown 文档正文（Ctrl+L），保留标签与其它文档。
pub fn clear_markdown_active(app: &mut QraftApp) {
    {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        let index = state
            .markdown_active_tab
            .min(state.markdown_tabs.len().saturating_sub(1));
        state.input = TextEdit::new("");
        invalidate_markdown_derived(state);
        state.file = None;
        state.saved_text.clear();
        state.saved_mtime = None;
        state.error = None;
        state.status = None;
        state.markdown_active_outline = None;
        if let Some(tab) = state.markdown_tabs.get_mut(index) {
            tab.path = None;
            tab.saved_text.clear();
            tab.saved_mtime = None;
            tab.text = TextEdit::new("");
            if tab.auto_title.is_none() {
                tab.auto_title = Some(format!("md-{}", tab.id));
            }
            tab.title = tab.auto_title.clone().unwrap_or_else(|| tab.title.clone());
        }
    }
    persist_markdown_workspace(app);
}

/// 切换固定状态；固定标签排序到最前。
pub fn toggle_markdown_pin(app: &mut QraftApp, index: usize) {
    {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        if index >= state.markdown_tabs.len() {
            return;
        }
        stash_active_markdown(state);
        state.markdown_tabs[index].pinned = !state.markdown_tabs[index].pinned;
    }
    persist_markdown_workspace(app);
}

/// 打开标签重命名输入条。
pub fn start_markdown_rename(app: &mut QraftApp, index: usize) {
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return;
    };
    if index >= state.markdown_tabs.len() {
        return;
    }
    let title = markdown_tab_display_title(state, index);
    state.markdown_close_confirm = None;
    state.markdown_rename = Some((index, TextEdit::new(title)));
}

/// 确认重命名：写入手动标题并清除自动命名标记。
pub fn confirm_markdown_rename(app: &mut QraftApp) {
    {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        let Some((index, edit)) = state.markdown_rename.take() else {
            return;
        };
        let title = edit.text.trim().to_string();
        if !title.is_empty()
            && let Some(tab) = state.markdown_tabs.get_mut(index)
        {
            tab.title = title;
            tab.auto_title = None;
        }
    }
    persist_markdown_workspace(app);
}

/// 取消重命名。
pub fn cancel_markdown_rename(app: &mut QraftApp) {
    if let Some(state) = app.tools.get_mut("markdown_editor") {
        state.markdown_rename = None;
    }
}

/// 设置主区视图模式并持久化；进入 Rich 时构建富文本模型。
pub fn set_markdown_view_mode(app: &mut QraftApp, mode: MarkdownViewMode) {
    {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        if mode == MarkdownViewMode::Rich {
            if state.markdown_view_mode == MarkdownViewMode::Rich {
                return;
            }
            stash_active_markdown_raw(state);
            build_markdown_rich(state);
            state.markdown_view_mode = MarkdownViewMode::Rich;
        } else {
            sync_markdown_rich_text(state);
            stash_active_markdown_raw(state);
            state.markdown_view_mode = mode;
            state.texts.remove(MARKDOWN_RICH_KEY);
            state.markdown_rich_langs.clear();
            state.markdown_rich_tab = None;
        }
    }
    persist_markdown_workspace(app);
}

/// 预览任务清单点击：把勾选状态回写源码（按预览第 n 个任务标记映射回原源码）。
pub fn toggle_markdown_task(app: &mut QraftApp, preview_offset: usize, checked: bool) {
    {
        let lang = app.lang;
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        let source = state.input.text.clone();
        let (_, preview) = crate::logic::markdown_ext::preview_markdown(&source, lang);
        let Some(next) = crate::logic::markdown_ext::toggle_task_marker(
            &source,
            &preview,
            preview_offset,
            checked,
        ) else {
            return;
        };
        if next != source {
            state.input.replace_text_recorded(next);
            stash_active_markdown_raw(state);
        }
    }
    persist_markdown_workspace(app);
}

/// 设置预览排版主题并持久化。
pub fn set_markdown_theme(app: &mut QraftApp, theme: MarkdownTheme) {
    if let Some(state) = app.tools.get_mut("markdown_editor") {
        state.markdown_theme = theme;
    }
    persist_markdown_workspace(app);
}

/// Markdown 图片资产目录（剪贴板/拖入图片，`mdasset:` 引用指向此处）。
#[must_use]
pub fn markdown_assets_dir() -> PathBuf {
    crate::prefs::data_dir().join("markdown-assets")
}

/// 资产名合法性：只允许 ASCII 字母数字与 `._-`，禁止路径分隔/隐藏文件/`..`。
fn valid_markdown_asset_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 80
        && !name.starts_with('.')
        && !name.contains("..")
        && name
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_'))
}

/// 写入图片资产并在光标处插入 `![](mdasset:name)` 引用。
pub fn insert_markdown_asset(app: &mut QraftApp, bytes: &[u8], extension: &str) -> Option<String> {
    let raw_ext = extension.trim_start_matches('.').to_ascii_lowercase();
    let ext = if !raw_ext.is_empty()
        && raw_ext.len() <= 5
        && raw_ext.chars().all(|ch| ch.is_ascii_alphanumeric())
    {
        raw_ext
    } else {
        "png".to_string()
    };
    let dir = markdown_assets_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| duration.as_millis());
    let mut name = format!("image-{stamp}.{ext}");
    let mut suffix = 1_u32;
    while dir.join(&name).exists() {
        name = format!("image-{stamp}-{suffix}.{ext}");
        suffix = suffix.saturating_add(1);
    }
    std::fs::write(dir.join(&name), bytes).ok()?;
    let reference = format!("mdasset:{name}");
    markdown_insert(app, &format!("![image]({reference})\n"));
    Some(reference)
}

/// 是否为可插入 Markdown 的图片路径。
pub fn is_markdown_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp"
            )
        })
}

/// 读取本地图片文件并插入为 Markdown 资产。
pub fn insert_markdown_image_file(app: &mut QraftApp, path: &Path) -> bool {
    if !is_markdown_image_path(path) {
        return false;
    }
    let Ok(bytes) = std::fs::read(path) else {
        return false;
    };
    let ext = path
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or("png");
    insert_markdown_asset(app, &bytes, ext).is_some()
}

/// 解析 Markdown 图片源为本地路径：接受本地相对/绝对路径、`file://` 与 `mdasset:`。
///
/// 远程 `http(s)`/`data:`/`mailto:` 一律返回 `None`（预览按 alt 文本展示，不联网，
/// 保持本地优先）；相对路径相对当前文档目录解析，无路径文档返回 `None`。
pub fn markdown_image_path(src: &str, base_dir: Option<&Path>) -> Option<PathBuf> {
    let trimmed = src.trim();
    if trimmed.is_empty() {
        return None;
    }
    if let Some(name) = trimmed.strip_prefix("mdasset:") {
        return valid_markdown_asset_name(name).then(|| markdown_assets_dir().join(name));
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://")
        || lower.starts_with("https://")
        || lower.starts_with("//")
        || lower.starts_with("data:")
        || lower.starts_with("mailto:")
    {
        return None;
    }
    let raw = trimmed.strip_prefix("file://").unwrap_or(trimmed);
    let decoded = percent_decode(raw);
    let path = PathBuf::from(&decoded);
    if path.is_absolute() {
        Some(path)
    } else {
        base_dir.map(|dir| dir.join(path))
    }
}

/// 解码路径中的 `%XX` 转义（非法序列保持原样）。
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(hi), Some(lo)) = (
                (bytes[index + 1] as char).to_digit(16),
                (bytes[index + 2] as char).to_digit(16),
            )
        {
            out.push((hi * 16 + lo) as u8);
            index += 3;
            continue;
        }
        out.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// 切换预览内容宽度（窄栏居中 ↔ 自适应铺满）并持久化。
pub fn toggle_markdown_content_width(app: &mut QraftApp) {
    if let Some(state) = app.tools.get_mut("markdown_editor") {
        state.markdown_narrow = !state.markdown_narrow;
    }
    persist_markdown_workspace(app);
}

/// 切换大纲栏显隐并持久化。
pub fn toggle_markdown_outline(app: &mut QraftApp) {
    if let Some(state) = app.tools.get_mut("markdown_editor") {
        state.markdown_outline_open = !state.markdown_outline_open;
    }
    persist_markdown_workspace(app);
}

/// 切换大纲列表折叠状态并持久化。
pub fn toggle_markdown_outline_list(app: &mut QraftApp) {
    if let Some(state) = app.tools.get_mut("markdown_editor") {
        state.markdown_outline_list_open = !state.markdown_outline_list_open;
    }
    persist_markdown_workspace(app);
}

/// 点击大纲项：源码光标跳到标题行；Rich 模式定位到对应标题段落。
pub fn jump_markdown_outline(app: &mut QraftApp, index: usize) {
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return;
    };
    let items = markdown_outline(&state.input.text);
    let Some(item) = items.get(index) else {
        return;
    };
    if state.markdown_view_mode == MarkdownViewMode::Rich
        && let Some(rich) = state.texts.get_mut(MARKDOWN_RICH_KEY)
    {
        let heading = rich
            .paragraphs()
            .into_iter()
            .filter(|paragraph| paragraph.block.is_heading())
            .nth(index);
        if let Some(paragraph) = heading {
            let offset = paragraph.range.start.min(rich.text.len());
            rich.set_selection(offset, offset);
            state.markdown_active_outline = Some(index);
            return;
        }
    }
    let offset = line_start_offset(&state.input.text, item.line);
    state.input.set_selection(offset, offset);
    state.markdown_active_outline = Some(index);
}

/// 后台读取并解析 PDF / Office 文件。
pub fn load_document(app: &mut QraftApp, tool_id: &'static str, path: PathBuf) {
    let lang = app.lang;
    let handle = app.handle.clone();
    let extension = path.extension().map_or_else(String::new, |ext| {
        ext.to_string_lossy().to_ascii_lowercase()
    });
    let is_pdf_tool = tool_id == "pdf_editor";
    let is_office_tool = tool_id == "office_editor";
    {
        let state = app.tools.ensure(tool_id);
        if is_pdf_tool {
            // 加载新标签时保留当前活动文档，成功后由 `install_pdf_tab` 统一快照/切换。
            state.running = true;
            state.error = None;
            state.status = None;
            state.document_ext = "pdf".to_string();
        } else if is_office_tool {
            // Office 多文档同样保留当前文档，成功后由 `install_office_tab` 快照/切换。
            state.running = true;
            state.error = None;
            state.status = None;
        } else {
            state.file = Some(path.clone());
            state.document = None;
            state.document_bytes = 0;
            state.document_ext.clone_from(&extension);
            state.page_index = 0;
            state.pdf_page_png = None;
            state.pdf_page_images.clear();
            state.pdf_pending.clear();
            state.pdf_images_version = state.pdf_images_version.wrapping_add(1);
            state.pdf_generation = state.pdf_generation.wrapping_add(1);
            state.pdf_overlays.clear();
            state.pdf_overlay_draft = None;
            state.pdf_range = TextEdit::new("");
            state.pdf_form_fields.clear();
            state.pdf_form_values.clear();
            state.pdf_form_edits.clear();
            state.pdf_edit_status = None;
            state.sheet_index = 0;
            state.slide_index = 0;
            state.office_edit_mode = false;
            state.input = TextEdit::new("");
            state.error = None;
            state.status = None;
            state.running = true;
        }
    }
    let task_path = path;
    let path_for_cb = task_path.clone();
    let extension_for_cb = extension.clone();
    let spawned = rune::task::spawn("qraft document load", move || {
        let result = load_for(tool_id, lang, &task_path, &extension);
        if let Some(handle) = handle {
            handle.update(move |app, tx| {
                let pdf_render = {
                    let Some(state) = app.tools.get_mut(tool_id) else {
                        return;
                    };
                    state.running = false;
                    match result {
                        Ok((LoadedDocument::Pdf(doc), bytes, extras)) if is_pdf_tool => {
                            install_pdf_tab(
                                state,
                                pdf_title(Some(&path_for_cb)),
                                Some(path_for_cb),
                                bytes,
                                doc,
                                extras.form_fields,
                            );
                            state.error = None;
                            tx.scroll_into_view(format!("pdf-tab-{}", state.active_pdf_tab));
                            Some((state.page_index, state.pdf_continuous))
                        }
                        Ok((LoadedDocument::Office(doc), bytes, _)) if is_office_tool => {
                            install_office_tab(
                                state,
                                office_title(Some(&path_for_cb)),
                                Some(path_for_cb),
                                bytes,
                                extension_for_cb,
                                doc,
                            );
                            state.error = None;
                            tx.scroll_into_view(format!("office-tab-{}", state.active_office_tab));
                            None
                        }
                        Ok((document, bytes, extras)) => {
                            state.document_bytes = bytes.len();
                            let layout = matches!(document, LoadedDocument::Office(_))
                                .then(|| {
                                    crate::logic::office_layout::parse_office_layout(
                                        &bytes,
                                        &state.document_ext,
                                    )
                                })
                                .flatten();
                            state.office_layout = layout;
                            state.document = Some(document);
                            state.error = None;
                            state.page_index = 0;
                            state.sheet_index = 0;
                            state.slide_index = 0;
                            state.pdf_form_fields = extras.form_fields;
                            state.pdf_form_values =
                                pdf_form::initial_values(&state.pdf_form_fields);
                            state.pdf_form_edits = state
                                .pdf_form_fields
                                .iter()
                                .filter(|field| matches!(field.kind, pdf_form::FieldKind::Text))
                                .map(|field| {
                                    (field.name.clone(), TextEdit::new(field.value.clone()))
                                })
                                .collect();
                            state.pdf_page_images.clear();
                            state.pdf_pending.clear();
                            state.pdf_images_version = state.pdf_images_version.wrapping_add(1);
                            state.pdf_generation = state.pdf_generation.wrapping_add(1);
                            refresh_derived_text(state);
                            None
                        }
                        Err(error) => {
                            state.error = Some(error);
                            state.status = None;
                            None
                        }
                    }
                };
                if let Some((page, continuous)) = pdf_render {
                    if continuous {
                        reset_pdf_continuous(app);
                        request_pdf_pages(app, page.saturating_sub(1)..page.saturating_add(2));
                    } else {
                        show_pdf_page(app, page);
                    }
                }
                tx.instant();
            });
        }
    });
    if spawned.is_err()
        && let Some(state) = app.tools.get_mut(tool_id)
    {
        state.running = false;
        state.error = Some(bi(lang, "后台线程启动失败", "failed to start worker").to_string());
    }
}

/// 后台线程里的读取与解析。
/// 文档加载附带的 PDF 表单域（页面尺寸取自 `PdfDoc::page_sizes`）。
#[derive(Default)]
struct LoadedExtras {
    form_fields: Vec<pdf_form::FormField>,
}

fn load_for(
    tool_id: &str,
    lang: Lang,
    path: &Path,
    extension: &str,
) -> Result<(LoadedDocument, Vec<u8>, LoadedExtras), String> {
    let bytes = std::fs::read(path).map_err(|error| {
        format!(
            "{}: {error}",
            bi(lang, "无法读取文件", "Failed to open file")
        )
    })?;
    let mut extras = LoadedExtras::default();
    let parsed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if tool_id == "pdf_editor" {
            let parsed = load_pdf(&bytes, lang).map(LoadedDocument::Pdf)?;
            extras.form_fields = pdf_form::extract_fields(&bytes).unwrap_or_default();
            Ok(parsed)
        } else {
            load_office(&bytes, extension, lang).map(LoadedDocument::Office)
        }
    }))
    .map_err(|_| bi(lang, "解析器异常", "Parser panicked").to_string())??;
    Ok((parsed, bytes, extras))
}

fn load_pdf(bytes: &[u8], lang: Lang) -> Result<pdf::PdfDoc, String> {
    if bytes.len() as u64 > pdf::MAX_PDF_BYTES {
        return Err(bi(lang, "PDF 超过 20 MB 上限", "PDF exceeds the 20 MB limit").to_string());
    }
    pdf::load_pdf(bytes).map_err(|error| {
        if error == "encrypted" {
            return bi(lang, "PDF 已加密，无法读取", "PDF is encrypted").to_string();
        }
        format!(
            "{}: {error}",
            bi(lang, "PDF 解析失败", "Failed to parse PDF")
        )
    })
}

fn load_office(bytes: &[u8], extension: &str, lang: Lang) -> Result<office::OfficeDoc, String> {
    if bytes.len() as u64 > office::MAX_OFFICE_BYTES {
        return Err(bi(
            lang,
            "文档超过 20 MB 上限",
            "Document exceeds the 20 MB limit",
        )
        .to_string());
    }
    if office::OfficeFormat::from_extension(extension).is_none() {
        return Err(format!(
            "{}: {extension}",
            bi(lang, "不支持的扩展名", "Unsupported extension")
        ));
    }
    office::load_office(bytes, extension).map_err(|error| {
        format!(
            "{}: {error}",
            bi(
                lang,
                "Office 文档解析失败",
                "Failed to parse Office document"
            )
        )
    })
}

/// 按当前索引刷新 PDF 页文本 / Office 复制文本。
pub fn refresh_derived_text(state: &mut ToolState) {
    let text = match state.document.as_ref() {
        Some(LoadedDocument::Pdf(doc)) => {
            state.page_index = state.page_index.min(doc.page_count.saturating_sub(1));
            page_text(doc, state.page_index)
        }
        Some(LoadedDocument::Office(doc)) => office_text(doc, state.sheet_index),
        None => String::new(),
    };
    state.output_text.clone_from(&text);
    state.output = TextEdit::new(text);
}

/// PDF 单页文本；解析失败的页返回可读标记。
#[must_use]
pub fn page_text(doc: &pdf::PdfDoc, index: usize) -> String {
    doc.pages
        .get(index)
        .map_or_else(String::new, |page| match page {
            Ok(text) => text.clone(),
            Err(error) => format!("[page {}] {error}", index + 1),
        })
}

/// Office 当前可复制文本：工作表导出 CSV，其余导出纯文本。
#[must_use]
pub fn office_text(doc: &office::OfficeDoc, sheet_index: usize) -> String {
    match doc {
        office::OfficeDoc::Sheet(workbook) => workbook
            .sheets
            .get(sheet_index)
            .map_or_else(String::new, office::sheet_csv),
        other => office::plain_text(other),
    }
}

/// 切换 PDF 页。
pub fn show_pdf_page(app: &mut QraftApp, index: usize) {
    let handle = app.handle.clone();
    let Some(state) = app.tools.get_mut("pdf_editor") else {
        return;
    };
    state.page_index = index;
    refresh_derived_text(state);
    if state.pdf_continuous {
        return;
    }
    state.pdf_page_png = None;
    let bytes = state.pdf_bytes.clone();
    let zoom = state.pdf_zoom;
    if let Some(handle) = handle
        && !bytes.is_empty()
    {
        render_pdf_page_async(&handle, &bytes, index, zoom);
    }
}

/// PDF 全文搜索命中。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfSearchHit {
    pub page: usize,
    pub snippet: String,
}

/// 跨页全文搜索（大小写不敏感，最多 100 条，片段以命中为中心约 60 字符）。
#[must_use]
pub fn pdf_search_hits(doc: &pdf::PdfDoc, query: &str) -> Vec<PdfSearchHit> {
    let query = query.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let Ok(pattern) = regex::RegexBuilder::new(&regex::escape(query))
        .case_insensitive(true)
        .build()
    else {
        return Vec::new();
    };
    let mut hits = Vec::new();
    for (page, text) in doc.pages.iter().enumerate() {
        let Ok(text) = text else {
            continue;
        };
        for found in pattern.find_iter(text) {
            if hits.len() >= 100 {
                return hits;
            }
            let mut start = found.start().saturating_sub(30);
            while start < text.len() && !text.is_char_boundary(start) {
                start += 1;
            }
            let mut end = found.end().saturating_add(30).min(text.len());
            while end > start && !text.is_char_boundary(end) {
                end -= 1;
            }
            let snippet = text[start..end]
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            hits.push(PdfSearchHit { page, snippet });
        }
    }
    hits
}

/// 连续页滚动时同步当前页（只更新页码与派生文本，不触发单页重渲染）。
pub fn sync_pdf_visible_page(app: &mut QraftApp, index: usize) -> bool {
    let Some(state) = app.tools.get_mut("pdf_editor") else {
        return false;
    };
    if state.page_index == index {
        return false;
    }
    let page_count = match state.document.as_ref() {
        Some(LoadedDocument::Pdf(doc)) => doc.page_count,
        _ => return false,
    };
    if page_count == 0 {
        return false;
    }
    state.page_index = index.min(page_count - 1);
    refresh_derived_text(state);
    true
}

/// 按 25% 步进缩放（50%–300%）。
pub fn step_pdf_zoom(app: &mut QraftApp, delta: f32) {
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    let next = (state.pdf_zoom + delta).clamp(0.5, 3.0);
    set_pdf_zoom(app, next);
}

/// 切换 PDF 渲染缩放并重绘（单页或连续页；连续页清空位图后由可视行按需重渲染）。
pub fn set_pdf_zoom(app: &mut QraftApp, zoom: f32) {
    let (index, continuous) = {
        let Some(state) = app.tools.get_mut("pdf_editor") else {
            return;
        };
        state.pdf_zoom = zoom.clamp(0.5, 4.0);
        (state.page_index, state.pdf_continuous)
    };
    if continuous {
        reset_pdf_continuous(app);
        request_pdf_pages(app, index.saturating_sub(1)..index.saturating_add(2));
    } else {
        show_pdf_page(app, index);
    }
}

/// 单页 / 连续页切换。
pub fn set_pdf_continuous(app: &mut QraftApp, continuous: bool) {
    let index = {
        let Some(state) = app.tools.get_mut("pdf_editor") else {
            return;
        };
        if state.pdf_continuous == continuous {
            return;
        }
        state.pdf_continuous = continuous;
        if !continuous {
            state.pdf_generation = state.pdf_generation.wrapping_add(1);
            state.pdf_page_images.clear();
            state.pdf_pending.clear();
            state.pdf_images_version = state.pdf_images_version.wrapping_add(1);
        }
        state.page_index
    };
    if continuous {
        reset_pdf_continuous(app);
        request_pdf_pages(app, index.saturating_sub(1)..index.saturating_add(2));
    } else {
        show_pdf_page(app, index);
    }
}

/// 作废连续页代次并清空位图（缩放 / 模式切换 / 重载文件）。
fn reset_pdf_continuous(app: &mut QraftApp) {
    let Some(state) = app.tools.get_mut("pdf_editor") else {
        return;
    };
    state.pdf_generation = state.pdf_generation.wrapping_add(1);
    state.pdf_page_images.clear();
    state.pdf_pending.clear();
    state.pdf_images_version = state.pdf_images_version.wrapping_add(1);
}

/// 连续页可视范围：按需渲染可见页，并释放远离视口的页缓存。
///
/// 只保留视口附近 4 页的位图，滚动时内存与可视窗口同阶（对齐 Tauri pdfjs 只渲染可见页）。
/// 返回 `true` 表示位图集合发生变化（视图需要重跑）。
pub fn request_pdf_pages(app: &mut QraftApp, range: std::ops::Range<usize>) -> bool {
    let mut changed = false;
    let mut to_render = Vec::new();
    let (bytes, zoom, generation) = {
        let Some(state) = app.tools.get_mut("pdf_editor") else {
            return false;
        };
        if !state.pdf_continuous {
            return false;
        }
        let Some(LoadedDocument::Pdf(doc)) = state.document.as_ref() else {
            return false;
        };
        let end = range.end.min(doc.page_count);
        if range.start >= end {
            return false;
        }

        // 释放远离视口的页，连续滚动时内存只与可视窗口同阶。
        let keep_start = range.start.saturating_sub(4);
        let keep_end = end.saturating_add(4);
        let dropped: Vec<usize> = state
            .pdf_page_images
            .keys()
            .copied()
            .filter(|index| *index < keep_start || *index >= keep_end)
            .collect();
        if !dropped.is_empty() {
            for index in dropped {
                state.pdf_page_images.remove(&index);
            }
            state.pdf_images_version = state.pdf_images_version.wrapping_add(1);
            changed = true;
        }

        for index in range.start..end {
            if state.pdf_page_images.contains_key(&index) || state.pdf_pending.contains(&index) {
                continue;
            }
            state.pdf_pending.insert(index);
            to_render.push(index);
        }
        (
            state.pdf_bytes.clone(),
            state.pdf_zoom,
            state.pdf_generation,
        )
    };
    let Some(handle) = app.handle.clone() else {
        mark_pdf_pending_failed(app, &to_render);
        return changed;
    };
    if bytes.is_empty() {
        mark_pdf_pending_failed(app, &to_render);
        return changed;
    }
    if !to_render.is_empty() {
        changed = true;
    }
    for index in to_render {
        spawn_pdf_page_render(&handle, &bytes, index, zoom, generation);
    }
    changed
}

/// 没有后台句柄/字节时，把已登记的待渲染页撤回，下次可见时再试。
fn mark_pdf_pending_failed(app: &mut QraftApp, indices: &[usize]) {
    if let Some(state) = app.tools.get_mut("pdf_editor") {
        for index in indices {
            state.pdf_pending.remove(index);
        }
    }
}

/// 后台渲染连续页中的一页；完成后写回位图并按代次丢弃过期结果。
fn spawn_pdf_page_render(
    handle: &rune::AppHandle<QraftApp>,
    bytes: &[u8],
    index: usize,
    zoom: f32,
    generation: u64,
) {
    let worker = handle.clone();
    let data = bytes.to_vec();
    let spawned = rune::task::spawn("qraft pdf continuous page", move || {
        let rendered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            render_pdf_page_bytes(&data, index, zoom)
        }));
        worker.update(move |app, tx| {
            let Some(state) = app.tools.get_mut("pdf_editor") else {
                return;
            };
            if state.pdf_generation != generation {
                return;
            }
            state.pdf_pending.remove(&index);
            match rendered {
                Ok(Ok(png)) => {
                    if state.pdf_continuous {
                        state.pdf_page_images.insert(index, png);
                        state.pdf_images_version = state.pdf_images_version.wrapping_add(1);
                    }
                }
                Ok(Err(error)) => state.status = Some(error),
                Err(_) => state.status = Some("pdf render panicked".to_string()),
            }
            tx.instant();
        });
    });
    if spawned.is_err() {
        handle.update(move |app: &mut QraftApp, _tx| {
            if let Some(state) = app.tools.get_mut("pdf_editor") {
                state.pdf_pending.remove(&index);
                state.status = Some("page render worker failed to start".to_string());
            }
        });
    }
}

/// 导出当前页位图为 PNG。
pub fn export_pdf_page(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    let Some(bytes) = state.pdf_page_png.clone() else {
        app.notify_error(
            bi(app.lang, "页面尚未渲染", "Page is not rendered yet").to_string(),
            String::new(),
        );
        return;
    };
    let default_name = state.file.as_ref().map_or_else(
        || format!("page-{}.png", state.page_index + 1),
        |path| {
            path.file_stem().map_or_else(
                || format!("page-{}.png", state.page_index + 1),
                |stem| format!("{}-p{}.png", stem.to_string_lossy(), state.page_index + 1),
            )
        },
    );
    let options = FileDialogOptions {
        title: bi(app.lang, "导出页面图片", "Export page image").to_string(),
        file_name: Some(default_name),
        ..FileDialogOptions::default()
    }
    .filter("PNG", &["png"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(path)) = result else {
            return;
        };
        if let Err(error) = std::fs::write(&path, &bytes) {
            app.notify_error(
                bi(app.lang, "导出失败", "Export failed").to_string(),
                error.to_string(),
            );
        } else {
            app.notify(
                bi(app.lang, "已导出", "Exported").to_string(),
                path.display().to_string(),
            );
        }
    });
}

/// 后台栅格化 PDF 当前页（纯 Rust `hayro`，不引入 `PDFium`）。
fn render_pdf_page_async(
    handle: &rune::AppHandle<QraftApp>,
    bytes: &[u8],
    index: usize,
    zoom: f32,
) {
    let worker = handle.clone();
    let data = bytes.to_vec();
    let spawned = rune::task::spawn("qraft pdf page render", move || {
        let rendered = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            render_pdf_page_bytes(&data, index, zoom)
        }));
        worker.update(move |app, tx| {
            let Some(state) = app.tools.get_mut("pdf_editor") else {
                return;
            };
            if state.page_index != index {
                return;
            }
            match rendered {
                Ok(Ok(png)) => {
                    state.pdf_page_png = Some(png);
                    state.status = None;
                }
                Ok(Err(error)) => {
                    state.pdf_page_png = None;
                    state.status = Some(error);
                }
                Err(_) => {
                    state.pdf_page_png = None;
                    state.status = Some("pdf render panicked".to_string());
                }
            }
            tx.instant();
        });
    });
    if spawned.is_err() {
        handle.update(|app: &mut QraftApp, _tx| {
            if let Some(state) = app.tools.get_mut("pdf_editor") {
                state.status = Some("page render worker failed to start".to_string());
            }
        });
    }
}

#[cfg(test)]
fn render_pdf_page(path: &Path, index: usize, zoom: f32) -> Result<Vec<u8>, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("pdf read: {error}"))?;
    render_pdf_page_bytes(&bytes, index, zoom)
}

/// 工具输出 PDF 的首页预览位图（PNG）；解析/渲染失败返回 `None`。
#[must_use]
pub fn render_pdf_preview(bytes: &[u8]) -> Option<Vec<u8>> {
    render_pdf_page_bytes(bytes, 0, 1.0).ok()
}

fn render_pdf_page_bytes(bytes: &[u8], index: usize, zoom: f32) -> Result<Vec<u8>, String> {
    use hayro::hayro_interpret::InterpreterSettings;
    use hayro::vello_cpu::color::palette::css::WHITE;
    use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

    let pdf = match hayro::hayro_syntax::Pdf::new(bytes.to_vec()) {
        Ok(pdf) => pdf,
        Err(error) => return Err(format!("pdf render: {error:?}")),
    };
    let Some(page) = pdf.pages().get(index) else {
        return Err(format!("pdf page {index} is out of range"));
    };
    let cache = RenderCache::new();
    let settings = InterpreterSettings::default();
    let rendered = render(
        page,
        &cache,
        &settings,
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: zoom,
            y_scale: zoom,
            bg_color: WHITE,
        },
    );
    rendered
        .into_png()
        .map_err(|error| format!("pdf png: {error}"))
}

/// 当前表单值（文本输入优先，未编辑的用载入值）。
fn pdf_form_values(app: &QraftApp) -> std::collections::BTreeMap<String, String> {
    let Some(state) = app.tools.get("pdf_editor") else {
        return std::collections::BTreeMap::new();
    };
    let mut values = state.pdf_form_values.clone();
    for (name, edit) in &state.pdf_form_edits {
        values.insert(name.clone(), edit.text.clone());
    }
    values
}

/// 提取当前页为新 PDF（拆分）。
pub fn split_pdf_current_page(app: &mut QraftApp, tx: &mut Tx) {
    let lang = app.lang;
    let (lang, page, bytes, stem) = {
        let Some(state) = app.tools.get("pdf_editor") else {
            return;
        };
        let page = u32::try_from(state.page_index + 1).unwrap_or(1);
        let bytes = match active_pdf_bytes(state) {
            Ok(bytes) if !bytes.is_empty() => bytes,
            _ => {
                app.notify_error(
                    bi(lang, "拆分失败", "Split failed").to_string(),
                    bi(lang, "请先打开 PDF", "Open a PDF first").to_string(),
                );
                return;
            }
        };
        let stem = state.file.as_ref().map_or_else(
            || "document".to_string(),
            |path| {
                path.file_stem().map_or_else(
                    || "document".to_string(),
                    |stem| stem.to_string_lossy().to_string(),
                )
            },
        );
        (app.lang, page, bytes, stem)
    };
    let split = match pdf_edit::extract_pages(&bytes, &[page]) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(bi(lang, "拆分失败", "Split failed").to_string(), error);
            return;
        }
    };
    let options = FileDialogOptions {
        title: bi(lang, "提取页为新 PDF", "Extract page as PDF").to_string(),
        file_name: Some(format!("{stem}-p{page}.pdf")),
        ..FileDialogOptions::default()
    }
    .filter("PDF document", &["pdf"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(out_path)) = result else {
            return;
        };
        match std::fs::write(&out_path, &split) {
            Ok(()) => app.notify(
                bi(lang, "已提取", "Extracted").to_string(),
                out_path.display().to_string(),
            ),
            Err(error) => app.notify_error(
                bi(lang, "写入失败", "Write failed").to_string(),
                error.to_string(),
            ),
        }
    });
}

/// 按页码范围提取页为新 PDF（空范围表示全部页；`1-3,5,8-`）。
pub fn extract_pdf_pages(app: &mut QraftApp, _tx: &mut Tx) {
    extract_pdf_pages_to_tab(app);
}

/// 按页码范围提取页并无路径新标签。
fn extract_pdf_pages_to_tab(app: &mut QraftApp) {
    let lang = app.lang;
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    let Some(LoadedDocument::Pdf(doc)) = state.document.as_ref() else {
        return;
    };
    let page_count = doc.page_count;
    let Ok(pages) = pdf_edit::parse_page_range(&state.pdf_range.text, page_count) else {
        app.notify_error(
            bi(lang, "页码范围无效", "Invalid page range").to_string(),
            bi(lang, "示例：1-3,5,8-", "Example: 1-3,5,8-").to_string(),
        );
        return;
    };
    let bytes = match active_pdf_bytes(state) {
        Ok(bytes) if !bytes.is_empty() => bytes,
        _ => {
            app.notify_error(
                bi(lang, "提取失败", "Extract failed").to_string(),
                bi(lang, "请先打开 PDF", "Open a PDF first").to_string(),
            );
            return;
        }
    };
    let stem = state.file.as_ref().map_or_else(
        || "document".to_string(),
        |path| {
            path.file_stem().map_or_else(
                || "document".to_string(),
                |stem| stem.to_string_lossy().to_string(),
            )
        },
    );
    let extracted = match pdf_edit::extract_pages(&bytes, &pages) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(bi(lang, "提取失败", "Extract failed").to_string(), error);
            return;
        }
    };
    let title = format!("{stem}-pages.pdf");
    match open_pdf_bytes(app, title, None, extracted) {
        Ok(()) => app.notify(
            bi(lang, "已提取为标签", "Extracted to tab").to_string(),
            format!("{} {}", pages.len(), bi(lang, "页", "pages")),
        ),
        Err(error) => app.notify_error(bi(lang, "提取失败", "Extract failed").to_string(), error),
    }
}

/// 选择多份 PDF 并按顺序合并为一份。
pub fn merge_pdf_files(app: &mut QraftApp, tx: &mut Tx) {
    let lang = app.lang;
    let options = FileDialogOptions {
        title: bi(lang, "选择要合并的 PDF", "Choose PDFs to merge").to_string(),
        ..FileDialogOptions::default()
    }
    .filter("PDF document", &["pdf"]);
    tx.open_files(options, move |app: &mut QraftApp, result, tx| {
        let Ok(Some(paths)) = result else {
            return;
        };
        if paths.len() < 2 {
            app.notify_error(
                bi(lang, "合并失败", "Merge failed").to_string(),
                bi(lang, "至少选择两份 PDF", "Choose at least two PDFs").to_string(),
            );
            return;
        }
        let mut documents = Vec::with_capacity(paths.len());
        for path in &paths {
            match std::fs::read(path) {
                Ok(bytes) => documents.push(bytes),
                Err(error) => {
                    app.notify_error(
                        bi(lang, "合并失败", "Merge failed").to_string(),
                        format!("{}: {error}", path.display()),
                    );
                    return;
                }
            }
        }
        let merged = match pdf_edit::merge_documents(&documents) {
            Ok(bytes) => bytes,
            Err(error) => {
                app.notify_error(bi(lang, "合并失败", "Merge failed").to_string(), error);
                return;
            }
        };
        let options = FileDialogOptions {
            title: bi(lang, "保存合并结果", "Save merged PDF").to_string(),
            file_name: Some("merged.pdf".to_string()),
            ..FileDialogOptions::default()
        }
        .filter("PDF document", &["pdf"]);
        tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
            let Ok(Some(out_path)) = result else {
                return;
            };
            match std::fs::write(&out_path, &merged) {
                Ok(()) => app.notify(
                    bi(lang, "已合并", "Merged").to_string(),
                    out_path.display().to_string(),
                ),
                Err(error) => app.notify_error(
                    bi(lang, "写入失败", "Write failed").to_string(),
                    error.to_string(),
                ),
            }
        });
    });
}

/// 合并全部标签（按标签顺序）为无路径新标签。
pub fn merge_pdf_tabs(app: &mut QraftApp) {
    let lang = app.lang;
    let documents = {
        let state = app.tool_state("pdf_editor");
        if state.pdf_tabs.len() < 2 {
            app.notify_error(
                bi(lang, "合并失败", "Merge failed").to_string(),
                bi(lang, "至少打开两份 PDF", "Open at least two PDFs").to_string(),
            );
            return;
        }
        stash_active_pdf(state);
        state
            .pdf_tabs
            .iter()
            .map(|tab| tab.bytes.clone())
            .filter(|bytes| !bytes.is_empty())
            .collect::<Vec<_>>()
    };
    if documents.len() < 2 {
        app.notify_error(
            bi(lang, "合并失败", "Merge failed").to_string(),
            bi(lang, "至少打开两份 PDF", "Open at least two PDFs").to_string(),
        );
        return;
    }
    let count = documents.len();
    match pdf_edit::merge_documents(&documents) {
        Ok(bytes) => {
            let title = "merged.pdf".to_string();
            match open_pdf_bytes(app, title, None, bytes) {
                Ok(()) => app.notify(
                    bi(lang, "已合并为标签", "Merged to tab").to_string(),
                    format!("{count} PDF"),
                ),
                Err(error) => {
                    app.notify_error(bi(lang, "合并失败", "Merge failed").to_string(), error);
                }
            }
        }
        Err(error) => app.notify_error(bi(lang, "合并失败", "Merge failed").to_string(), error),
    }
}

/// 应用当前表单/标注改动到活动字节（用于保存并关闭）。
fn build_saved_pdf_bytes(app: &QraftApp) -> Result<Vec<u8>, String> {
    let Some(state) = app.tools.get("pdf_editor") else {
        return Err("no PDF state".to_string());
    };
    let mut bytes = active_pdf_bytes(state)?;
    let mut values = state.pdf_form_values.clone();
    for (name, edit) in &state.pdf_form_edits {
        values.insert(name.clone(), edit.text.clone());
    }
    let initial = pdf_form::initial_values(&state.pdf_form_fields);
    let changed: std::collections::BTreeMap<String, String> = values
        .into_iter()
        .filter(|(name, value)| initial.get(name).is_some_and(|base| base != value))
        .collect();
    if !changed.is_empty() {
        let outcome = pdf_form::apply_values(&bytes, &changed)?;
        if !outcome.errors.is_empty() {
            return Err(outcome.errors.join("; "));
        }
        bytes = outcome.bytes;
    }
    if !state.pdf_overlays.is_empty() {
        let outcome = pdf_overlay::apply_overlays(&bytes, &state.pdf_overlays)?;
        if !outcome.errors.is_empty() {
            return Err(outcome.errors.join("; "));
        }
        bytes = outcome.bytes;
    }
    Ok(bytes)
}

/// 保存并关闭待确认的脏标签；无路径标签先另存为。
pub fn save_and_close_pdf_tab(app: &mut QraftApp, tx: &mut Tx) {
    let lang = app.lang;
    let Some(index) = app.tool_state("pdf_editor").pdf_close_confirm else {
        return;
    };
    if index != app.tool_state("pdf_editor").active_pdf_tab {
        switch_pdf_tab(app, index);
        app.tool_state("pdf_editor").pdf_close_confirm = Some(index);
    }
    let bytes = match build_saved_pdf_bytes(app) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(bi(lang, "保存失败", "Save failed").to_string(), error);
            return;
        }
    };
    let path = app.tool_state("pdf_editor").file.clone();
    if let Some(path) = path {
        if let Err(error) = std::fs::write(&path, &bytes) {
            app.notify_error(
                bi(lang, "保存失败", "Save failed").to_string(),
                error.to_string(),
            );
            return;
        }
        {
            let state = app.tool_state("pdf_editor");
            state.file = Some(path.clone());
            state.pdf_bytes = bytes;
            state.document_bytes = state.pdf_bytes.len();
            state.pdf_edit_status = None;
            stash_active_pdf(state);
        }
        close_pdf_tab_now(app, index);
        app.notify(
            bi(lang, "已保存", "Saved").to_string(),
            path.display().to_string(),
        );
        return;
    }
    let options = FileDialogOptions {
        title: bi(lang, "另存为 PDF", "Save PDF as").to_string(),
        file_name: Some("edited.pdf".to_string()),
        ..FileDialogOptions::default()
    }
    .filter("PDF document", &["pdf"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(path)) = result else {
            return;
        };
        if let Err(error) = std::fs::write(&path, &bytes) {
            app.notify_error(
                bi(app.lang, "保存失败", "Save failed").to_string(),
                error.to_string(),
            );
            return;
        }
        {
            let state = app.tool_state("pdf_editor");
            state.file = Some(path.clone());
            state.pdf_bytes = bytes;
            state.document_bytes = state.pdf_bytes.len();
            state.pdf_edit_status = None;
            stash_active_pdf(state);
        }
        close_pdf_tab_now(app, index);
        app.notify(
            bi(app.lang, "已保存", "Saved").to_string(),
            path.display().to_string(),
        );
    });
}

/// 保存 PDF：有路径直接覆盖，无路径弹另存为。
fn write_pdf(app: &mut QraftApp, tx: &mut Tx, bytes: Vec<u8>, saved_label: &'static str) {
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    let Some(path) = state.file.clone() else {
        let lang = app.lang;
        let options = rune::FileDialogOptions {
            title: bi(lang, "另存为 PDF", "Save PDF as").to_string(),
            file_name: Some("edited.pdf".to_string()),
            ..rune::FileDialogOptions::default()
        }
        .filter("PDF document", &["pdf"]);
        tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
            let Ok(Some(path)) = result else {
                return;
            };
            match std::fs::write(&path, &bytes) {
                Ok(()) => {
                    {
                        let state = app.tool_state("pdf_editor");
                        state.file = Some(path.clone());
                        state.pdf_bytes = bytes;
                        state.document_bytes = state.pdf_bytes.len();
                        state.pdf_edit_status = None;
                        stash_active_pdf(state);
                    }
                    app.notify(
                        bi(app.lang, "已保存", "Saved").to_string(),
                        path.display().to_string(),
                    );
                    let index = app
                        .tools
                        .get("pdf_editor")
                        .map_or(0, |state| state.page_index);
                    show_pdf_page(app, index);
                }
                Err(error) => app.notify_error(
                    bi(app.lang, "保存失败", "Save failed").to_string(),
                    error.to_string(),
                ),
            }
        });
        return;
    };
    match std::fs::write(&path, &bytes) {
        Ok(()) => {
            {
                let state = app.tool_state("pdf_editor");
                state.pdf_bytes = bytes;
                state.document_bytes = state.pdf_bytes.len();
                state.pdf_edit_status = None;
                stash_active_pdf(state);
            }
            app.notify(saved_label.to_string(), path.display().to_string());
            // 写入内容流/表单后重渲染当前页，预览立刻反映落盘结果。
            let index = app
                .tools
                .get("pdf_editor")
                .map_or(0, |state| state.page_index);
            show_pdf_page(app, index);
        }
        Err(error) => app.notify_error(
            bi(app.lang, "保存失败", "Save failed").to_string(),
            error.to_string(),
        ),
    }
}

/// 保存 PDF 表单值（写 `/V` + `NeedAppearances`）。
///
/// 只提交相对载入值发生变化的域（对齐 GPUI `changed_form_values`），避免未触碰的
/// 下拉/单选把原值清空；写入后按新字节刷新表单面板的初始值。
pub fn save_pdf_form(app: &mut QraftApp, tx: &mut Tx) {
    let values = pdf_form_values(app);
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    let initial = pdf_form::initial_values(&state.pdf_form_fields);
    let changed: std::collections::BTreeMap<String, String> = values
        .into_iter()
        .filter(|(name, value)| initial.get(name).is_some_and(|base| base != value))
        .collect();
    if changed.is_empty() {
        return;
    }
    let bytes = match active_pdf_bytes(state) {
        Ok(bytes) if !bytes.is_empty() => bytes,
        _ => {
            app.notify_error(
                bi(app.lang, "读取失败", "Read failed").to_string(),
                String::new(),
            );
            return;
        }
    };
    match pdf_form::apply_values(&bytes, &changed) {
        Ok(outcome) => {
            if let Some(state) = app.tools.get_mut("pdf_editor") {
                refresh_form_state(state, &outcome.bytes);
                state.pdf_edit_status =
                    (!outcome.errors.is_empty()).then(|| outcome.errors.join("; "));
            }
            let label = bi(app.lang, "表单已保存", "Form saved");
            write_pdf(app, tx, outcome.bytes, label);
        }
        Err(error) => {
            if let Some(state) = app.tools.get_mut("pdf_editor") {
                state.pdf_edit_status = Some(error.clone());
            }
            app.notify_error(
                bi(app.lang, "表单写入失败", "Form save failed").to_string(),
                error,
            );
        }
    }
}

/// 按 PDF 字节重建表单面板的域、初始值与文本输入模型。
fn refresh_form_state(state: &mut ToolState, bytes: &[u8]) {
    state.pdf_form_fields = pdf_form::extract_fields(bytes).unwrap_or_default();
    state.pdf_form_values = pdf_form::initial_values(&state.pdf_form_fields);
    state.pdf_form_edits = state
        .pdf_form_fields
        .iter()
        .filter(|field| matches!(field.kind, pdf_form::FieldKind::Text))
        .map(|field| (field.name.clone(), TextEdit::new(field.value.clone())))
        .collect();
}

/// 把已放置标注写入 PDF 页面内容流。
pub fn write_pdf_overlays(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    if state.pdf_overlays.is_empty() {
        return;
    }
    let overlays = state.pdf_overlays.clone();
    let bytes = match active_pdf_bytes(state) {
        Ok(bytes) if !bytes.is_empty() => bytes,
        _ => {
            app.notify_error(
                bi(app.lang, "读取失败", "Read failed").to_string(),
                String::new(),
            );
            return;
        }
    };
    match pdf_overlay::apply_overlays(&bytes, &overlays) {
        Ok(outcome) => {
            if let Some(state) = app.tools.get_mut("pdf_editor") {
                state.pdf_overlays.clear();
                state.pdf_overlay_draft = None;
                state.pdf_edit_status =
                    (!outcome.errors.is_empty()).then(|| outcome.errors.join("; "));
            }
            let label = bi(app.lang, "标注已写入", "Annotations written");
            write_pdf(app, tx, outcome.bytes, label);
        }
        Err(error) => {
            if let Some(state) = app.tools.get_mut("pdf_editor") {
                state.pdf_edit_status = Some(error.clone());
            }
            app.notify_error(
                bi(app.lang, "标注写入失败", "Overlay save failed").to_string(),
                error,
            );
        }
    }
}

/// 在当前页放置一条标注（归一化坐标）。
pub fn add_pdf_overlay(
    app: &mut QraftApp,
    kind: pdf_overlay::OverlayKind,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) {
    let Some(state) = app.tools.get_mut("pdf_editor") else {
        return;
    };
    let page = u32::try_from(state.page_index + 1).unwrap_or(1);
    let page_width = state
        .pdf_page_sizes
        .get(state.page_index)
        .map_or(612.0, |size| size.0)
        .max(1.0);
    let text = state.pdf_overlay_text.text.clone();
    let clamped = |value: f32| value.clamp(0.0, 1.0);
    let width = width.clamp(0.01, 1.0 - clamped(x));
    let height = height.clamp(0.01, 1.0 - clamped(y));
    state.pdf_overlay_seq = state.pdf_overlay_seq.wrapping_add(1);
    let id = format!("mark-{}", state.pdf_overlay_seq);
    let mut item = pdf_overlay::OverlayItem::new(id, kind, page, clamped(x), clamped(y));
    item.text = text;
    item.width = Some(width);
    item.height = Some(height);
    // 共享逻辑以“相对页宽”的字号写入（pt = font_size × 页宽），这里保持 14pt。
    item.font_size = Some((14.0 / page_width).clamp(0.001, 0.5));
    item.color = Some(kind.default_color().to_string());
    state.pdf_overlays.push(item);
    state.pdf_edit_status = None;
}

/// 删除一条标注。
pub fn remove_pdf_overlay(app: &mut QraftApp, index: usize) {
    if let Some(state) = app.tools.get_mut("pdf_editor")
        && index < state.pdf_overlays.len()
    {
        state.pdf_overlays.remove(index);
    }
}

/// 切换工作表。
pub fn show_sheet(app: &mut QraftApp, index: usize) {
    let Some(state) = app.tools.get_mut("office_editor") else {
        return;
    };
    state.sheet_index = index;
    refresh_derived_text(state);
}

/// 复制 PDF 当前页。
pub fn copy_pdf_page(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    let text = page_text_from_state(state);
    if !text.is_empty() {
        let label = bi(app.lang, "当前页", "Current page").to_string();
        app.copy_with_toast(tx, &text, label);
    }
}

/// 复制 Office 当前内容。
pub fn copy_office(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("office_editor") else {
        return;
    };
    if state.output_text.is_empty() {
        return;
    }
    let label = bi(app.lang, "文档内容", "Document text").to_string();
    let text = state.output_text.clone();
    app.copy_with_toast(tx, &text, label);
}

/// 复制 Markdown 源码。
pub fn copy_markdown(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("markdown_editor") else {
        return;
    };
    if state.input.text.is_empty() {
        return;
    }
    let label = bi(app.lang, "Markdown 源码", "Markdown source").to_string();
    let text = state.input.text.clone();
    app.copy_with_toast(tx, &text, label);
}

/// 复制 Markdown 富文本（plain 去标签文本 + HTML 片段）。
pub fn copy_markdown_rich(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("markdown_editor") else {
        return;
    };
    if state.input.text.trim().is_empty() {
        return;
    }
    let html = markdown_html_fragment(&state.input.text);
    if html.trim().is_empty() {
        return;
    }
    let plain = html_to_plain(&html);
    tx.copy_rich(rune::ClipboardContent::new(plain).with_html(html));
    app.notify(
        bi(app.lang, "已复制富文本", "Rich text copied").to_string(),
        bi(
            app.lang,
            "可直接粘贴到富文本编辑器",
            "Paste into any rich-text editor",
        )
        .to_string(),
    );
}

/// 复制 Markdown 渲染后的 HTML 源码（纯文本）。
pub fn copy_markdown_html_source(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("markdown_editor") else {
        return;
    };
    if state.input.text.trim().is_empty() {
        return;
    }
    let html = markdown_html_fragment(&state.input.text);
    let label = bi(app.lang, "HTML 源码", "HTML source").to_string();
    app.copy_with_toast(tx, &html, label);
}

fn page_text_from_state(state: &ToolState) -> String {
    let Some(LoadedDocument::Pdf(doc)) = state.document.as_ref() else {
        return String::new();
    };
    page_text(doc, state.page_index)
}

/// 导出 PDF 全文为 `.txt`。
#[allow(clippy::needless_pass_by_ref_mut)] // 与工具条 `on_press` 回调签名一致
pub fn export_pdf(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("pdf_editor") else {
        return;
    };
    let Some(LoadedDocument::Pdf(doc)) = state.document.as_ref() else {
        return;
    };
    let text = pdf::export_text(doc);
    let default_name = state.file.as_ref().map_or_else(
        || "document.txt".to_string(),
        |path| {
            path.file_stem().map_or_else(
                || "document".to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            ) + ".txt"
        },
    );
    let options = FileDialogOptions {
        title: bi(app.lang, "导出 PDF 文本", "Export PDF text").to_string(),
        file_name: Some(default_name),
        ..FileDialogOptions::default()
    }
    .filter("Text", &["txt"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(path)) = result else {
            return;
        };
        if let Err(error) = std::fs::write(&path, &text) {
            app.notify_error(
                bi(app.lang, "导出失败", "Export failed").to_string(),
                error.to_string(),
            );
        } else {
            app.notify(
                bi(app.lang, "已导出", "Exported").to_string(),
                path.display().to_string(),
            );
        }
    });
}

/// 导出 Office 当前工作表 CSV 或全文文本。
#[allow(clippy::needless_pass_by_ref_mut)] // 与工具条 `on_press` 回调签名一致
/// 仅导出当前工作表为 CSV（与 xlsx 导出并列）。
pub fn export_office_csv(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("office_editor") else {
        return;
    };
    let Some(LoadedDocument::Office(doc)) = state.document.as_ref() else {
        return;
    };
    if !matches!(doc, office::OfficeDoc::Sheet(_)) {
        return;
    }
    let text = office_text(doc, state.sheet_index);
    let stem = state.file.as_ref().map_or_else(
        || "sheet".to_string(),
        |path| {
            path.file_stem().map_or_else(
                || "sheet".to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            )
        },
    );
    let options = FileDialogOptions {
        title: bi(app.lang, "导出当前工作表 CSV", "Export sheet as CSV").to_string(),
        file_name: Some(format!("{stem}.csv")),
        ..FileDialogOptions::default()
    }
    .filter("CSV", &["csv"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(path)) = result else {
            return;
        };
        if let Err(error) = std::fs::write(&path, &text) {
            app.notify_error(
                bi(app.lang, "导出失败", "Export failed").to_string(),
                error.to_string(),
            );
        } else {
            app.notify(
                bi(app.lang, "已导出", "Exported").to_string(),
                path.display().to_string(),
            );
        }
    });
}

/// 切换 Word 文本编辑：从原 docx 提取真实段落，写入 `state.input`（每行一段）。
pub fn toggle_office_edit(app: &mut QraftApp) {
    let Some(state) = app.tools.get_mut("office_editor") else {
        return;
    };
    if state.office_edit_mode {
        state.office_edit_mode = false;
        state.status = None;
        return;
    }
    let Some(LoadedDocument::Office(office::OfficeDoc::Word(_))) = state.document.as_ref() else {
        return;
    };
    if !state.input.text.is_empty() {
        state.office_edit_mode = true;
        state.status = Some(
            bi(
                app.lang,
                "每行一个段落；保存时保留原段落样式",
                "One paragraph per line; original paragraph styles are preserved",
            )
            .to_string(),
        );
        return;
    }
    let bytes = if state.office_bytes.is_empty() {
        let Some(path) = state.file.clone() else {
            return;
        };
        match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                state.error = Some(format!(
                    "{}: {error}",
                    bi(app.lang, "DOCX 编辑失败", "DOCX edit failed")
                ));
                return;
            }
        }
    } else {
        state.office_bytes.clone()
    };
    match crate::logic::office_edit::extract_docx_paragraphs(&bytes) {
        Ok(paragraphs) => {
            state.input = TextEdit::new(paragraphs.join("\n"));
            state.office_edit_mode = true;
            state.error = None;
            state.status = Some(
                bi(
                    app.lang,
                    "每行一个段落；保存时保留原段落样式",
                    "One paragraph per line; original paragraph styles are preserved",
                )
                .to_string(),
            );
        }
        Err(error) => {
            state.error = Some(format!(
                "{}: {error}",
                bi(app.lang, "DOCX 编辑失败", "DOCX edit failed")
            ));
        }
    }
}

/// 把 `state.input` 的段落文本写回为新的 docx（保留 pPr/首个 rPr）。
pub fn save_office_docx(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("office_editor") else {
        return;
    };
    let text = state.input.text.clone();
    let stem = state.file.as_ref().map_or_else(
        || "document".to_string(),
        |path| {
            path.file_stem().map_or_else(
                || "document".to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            )
        },
    );
    let bytes = if state.office_bytes.is_empty() {
        let Some(path) = state.file.as_ref() else {
            return;
        };
        match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                app.notify_error(
                    bi(app.lang, "保存失败", "Save failed").to_string(),
                    error.to_string(),
                );
                return;
            }
        }
    } else {
        state.office_bytes.clone()
    };
    let paragraphs = text.lines().map(ToString::to_string).collect::<Vec<_>>();
    let rewritten = match crate::logic::office_edit::rewrite_docx_paragraphs(&bytes, &paragraphs) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(bi(app.lang, "保存失败", "Save failed").to_string(), error);
            return;
        }
    };
    let options = FileDialogOptions {
        title: bi(app.lang, "保存 DOCX", "Save DOCX").to_string(),
        file_name: Some(format!("{stem}-edited.docx")),
        ..FileDialogOptions::default()
    }
    .filter("Word document", &["docx"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(out_path)) = result else {
            return;
        };
        match std::fs::write(&out_path, &rewritten) {
            Ok(()) => {
                let state = app.tool_state("office_editor");
                state.office_edit_mode = false;
                if let Ok(doc) = office::load_office(&rewritten, "docx") {
                    state.document = Some(LoadedDocument::Office(doc));
                }
                state.office_layout =
                    crate::logic::office_layout::parse_office_layout(&rewritten, "docx");
                state.office_bytes = rewritten;
                app.notify(
                    bi(app.lang, "已保存 DOCX", "DOCX saved").to_string(),
                    out_path.display().to_string(),
                );
            }
            Err(error) => app.notify_error(
                bi(app.lang, "保存失败", "Save failed").to_string(),
                error.to_string(),
            ),
        }
    });
}

/// 进入单元格编辑：选中行列并把当前值放进 `texts["cell_edit"]`。
pub fn begin_sheet_cell_edit(app: &mut QraftApp, row: usize, column: usize, value: String) {
    let lang = app.lang;
    let state = app.tools.ensure("office_editor");
    let truncated = match state.document.as_ref() {
        Some(LoadedDocument::Office(office::OfficeDoc::Sheet(workbook))) => workbook
            .sheets
            .get(state.sheet_index)
            .is_none_or(|sheet| sheet.truncated),
        _ => true,
    };
    if truncated {
        state.cell_edit = None;
        state.status = Some(
            bi(
                lang,
                "工作表超过解析上限，仅可查看，不能编辑",
                "Sheet exceeds the parsed limit; it is read-only",
            )
            .to_string(),
        );
        return;
    }
    state.cell_edit = Some((row, column));
    state.texts.insert("cell_edit", TextEdit::new(value));
    state.status = Some(
        bi(
            app.lang,
            "修改后点「应用」；保存 XLSX 时写入新文件",
            "Edit, then Apply; Save XLSX writes a new file",
        )
        .to_string(),
    );
}

/// 把编辑框内容写进覆盖层（不立即落盘）。
pub fn commit_sheet_cell_edit(app: &mut QraftApp, _tx: &mut Tx) {
    let state = app.tools.ensure("office_editor");
    let Some((row, column)) = state.cell_edit else {
        return;
    };
    let value = state
        .texts
        .get("cell_edit")
        .map_or_else(String::new, |edit| edit.text.clone());
    let Some(LoadedDocument::Office(office::OfficeDoc::Sheet(workbook))) = state.document.as_ref()
    else {
        state.cell_edit = None;
        return;
    };
    let Some(sheet) = workbook.sheets.get(state.sheet_index).cloned() else {
        state.cell_edit = None;
        return;
    };
    let sheet_index = state.sheet_index;
    crate::logic::office_export::set_sheet_cell(
        &mut state.edit_sheets,
        &sheet,
        sheet_index,
        row,
        column,
        value,
    );
    state.cell_edit = None;
    state.status = Some(
        bi(
            app.lang,
            "单元格已修改（未保存）",
            "Cell edited (not saved)",
        )
        .to_string(),
    );
}

/// 放弃当前单元格编辑。
pub fn cancel_sheet_cell_edit(app: &mut QraftApp, _tx: &mut Tx) {
    app.tools.ensure("office_editor").cell_edit = None;
}

/// 把编辑后的工作簿另存为 `<stem>-edited.xlsx`，成功后更新当前文档并清空覆盖层。
pub fn save_office_xlsx(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("office_editor") else {
        return;
    };
    let Some(path) = state.file.clone() else {
        return;
    };
    let Some(LoadedDocument::Office(office::OfficeDoc::Sheet(workbook))) = state.document.as_ref()
    else {
        return;
    };
    let merged = crate::logic::office_export::merged_workbook(workbook, &state.edit_sheets);
    let bytes = match crate::logic::office_export::workbook_to_xlsx(&merged) {
        Ok(bytes) => bytes,
        Err(error) => {
            app.notify_error(bi(app.lang, "保存失败", "Save failed").to_string(), error);
            return;
        }
    };
    let stem = path.file_stem().map_or_else(
        || "workbook".to_string(),
        |stem| stem.to_string_lossy().into_owned(),
    );
    let options = FileDialogOptions {
        title: bi(app.lang, "保存 XLSX", "Save XLSX").to_string(),
        file_name: Some(format!("{stem}-edited.xlsx")),
        ..FileDialogOptions::default()
    }
    .filter("Excel workbook", &["xlsx"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(out_path)) = result else {
            return;
        };
        match std::fs::write(&out_path, &bytes) {
            Ok(()) => {
                let state = app.tools.ensure("office_editor");
                let layout = crate::logic::office_layout::parse_office_layout(&bytes, "xlsx");
                state.document = Some(LoadedDocument::Office(office::OfficeDoc::Sheet(merged)));
                state.document_bytes = bytes.len();
                state.office_layout = layout;
                state.office_bytes = bytes;
                state.edit_sheets.clear();
                state.cell_edit = None;
                app.notify(
                    bi(app.lang, "已保存 XLSX", "XLSX saved").to_string(),
                    out_path.display().to_string(),
                );
            }
            Err(error) => app.notify_error(
                bi(app.lang, "保存失败", "Save failed").to_string(),
                error.to_string(),
            ),
        }
    });
}

/// 导出 Office 文档：Word → docx、工作表 → xlsx，其余 → txt。
pub fn export_office(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("office_editor") else {
        return;
    };
    let Some(LoadedDocument::Office(doc)) = state.document.as_ref() else {
        return;
    };
    let (extension, bytes) = match doc {
        office::OfficeDoc::Sheet(workbook) => {
            let merged = crate::logic::office_export::merged_workbook(workbook, &state.edit_sheets);
            match crate::logic::office_export::workbook_to_xlsx(&merged) {
                Ok(bytes) => ("xlsx", bytes),
                Err(error) => {
                    app.notify_error(bi(app.lang, "导出失败", "Export failed").to_string(), error);
                    return;
                }
            }
        }
        office::OfficeDoc::Word(word) => {
            let bytes = if state.office_bytes.is_empty() {
                match crate::logic::office_export::word_to_docx(&word.blocks) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        app.notify_error(
                            bi(app.lang, "导出失败", "Export failed").to_string(),
                            error,
                        );
                        return;
                    }
                }
            } else if state.office_edit_mode {
                let paragraphs = state
                    .input
                    .text
                    .lines()
                    .map(ToString::to_string)
                    .collect::<Vec<_>>();
                match crate::logic::office_edit::rewrite_docx_paragraphs(
                    &state.office_bytes,
                    &paragraphs,
                ) {
                    Ok(bytes) => bytes,
                    Err(error) => {
                        app.notify_error(
                            bi(app.lang, "导出失败", "Export failed").to_string(),
                            error,
                        );
                        return;
                    }
                }
            } else {
                // 未编辑时原样导出原 DOCX，保留样式、图片、表格与版式结构。
                state.office_bytes.clone()
            };
            ("docx", bytes)
        }
        other => ("txt", office::plain_text(other).into_bytes()),
    };
    let stem = state.file.as_ref().map_or_else(
        || "document".to_string(),
        |path| {
            path.file_stem().map_or_else(
                || "document".to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            )
        },
    );
    let filter = if extension == "xlsx" {
        "Excel workbook"
    } else if extension == "docx" {
        "Word document"
    } else {
        "Text"
    };
    let options = FileDialogOptions {
        title: bi(app.lang, "导出文档内容", "Export document").to_string(),
        file_name: Some(format!("{stem}.{extension}")),
        ..FileDialogOptions::default()
    }
    .filter(filter, &[extension]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(path)) = result else {
            return;
        };
        if let Err(error) = std::fs::write(&path, &bytes) {
            app.notify_error(
                bi(app.lang, "导出失败", "Export failed").to_string(),
                error.to_string(),
            );
        } else {
            app.notify(
                bi(app.lang, "已导出", "Exported").to_string(),
                path.display().to_string(),
            );
        }
    });
}

/// Markdown 渲染为 HTML 片段（表格/删除线/任务列表/脚注开启；内联 HTML 先按白名单转换）。
fn markdown_html_fragment(source: &str) -> String {
    let converted = crate::logic::html::inline_html_to_markdown(source);
    let mut options = pulldown_cmark::Options::empty();
    options.insert(pulldown_cmark::Options::ENABLE_TABLES);
    options.insert(pulldown_cmark::Options::ENABLE_STRIKETHROUGH);
    options.insert(pulldown_cmark::Options::ENABLE_TASKLISTS);
    options.insert(pulldown_cmark::Options::ENABLE_FOOTNOTES);
    let parser = pulldown_cmark::Parser::new_ext(&converted, options);
    let mut html = String::with_capacity(source.len() + 256);
    pulldown_cmark::html::push_html(&mut html, parser);
    html
}

/// 去除 HTML 标签的纯文本近似（剪贴板 plain 部分，对齐 Tauri `writeClipboardRichText`）。
fn html_to_plain(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => {
                in_tag = false;
                if !out.ends_with(' ') {
                    out.push(' ');
                }
            }
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 保存 Markdown；无路径或「另存为」时先弹保存对话框。
pub fn save_markdown(app: &mut QraftApp, tx: &mut Tx, save_as: bool) {
    ensure_markdown_loaded(app);
    let target = {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        stash_active_markdown(state);
        let index = state
            .markdown_active_tab
            .min(state.markdown_tabs.len().saturating_sub(1));
        let Some(tab) = state.markdown_tabs.get(index) else {
            return;
        };
        (tab.id, state.input.text.clone(), tab.path.clone())
    };
    let (tab_id, text, current) = target;
    if !save_as && let Some(path) = current {
        let _ = write_markdown_file(app, path, text, tab_id, tx, false);
        return;
    }
    let default_name = current.as_ref().map_or_else(
        || "untitled.md".to_string(),
        |path| {
            path.file_name().map_or_else(
                || "untitled.md".to_string(),
                |name| name.to_string_lossy().into_owned(),
            )
        },
    );
    let options = FileDialogOptions {
        title: bi(app.lang, "保存 Markdown", "Save Markdown").to_string(),
        file_name: Some(default_name),
        ..FileDialogOptions::default()
    }
    .filter("Markdown", MARKDOWN_EXTENSIONS);
    tx.save_file(options, move |app: &mut QraftApp, result, tx| {
        let Ok(Some(path)) = result else {
            if let Some(state) = app.tools.get_mut("markdown_editor") {
                state.markdown_close_after_save = None;
            }
            return;
        };
        let _ = write_markdown_file(app, path, text, tab_id, tx, false);
    });
}

/// 写入指定标签对应的磁盘文件；成功后处理「保存并关闭」或窗口关闭后续。
/// `force` 为 true 时跳过 mtime 冲突校验（冲突条「覆盖保存」）。
fn write_markdown_file(
    app: &mut QraftApp,
    path: PathBuf,
    text: String,
    tab_id: u64,
    tx: &mut Tx,
    force: bool,
) -> bool {
    let lang = app.lang;
    let display = path.display().to_string();
    let Some(tab_index) = app
        .tools
        .get("markdown_editor")
        .and_then(|state| state.markdown_tabs.iter().position(|tab| tab.id == tab_id))
    else {
        return false;
    };

    // 保存前校验磁盘 mtime：外部改写时拒绝覆盖，避免静默丢别人的改动。
    let conflict = {
        let Some(state) = app.tools.get("markdown_editor") else {
            return false;
        };
        let tab = &state.markdown_tabs[tab_index];
        path.exists()
            && tab.saved_mtime.is_some_and(|expected| {
                file_mtime_ms(&path).is_some_and(|current| current != expected)
            })
            && read_markdown_disk(&path).is_ok_and(|(disk, _)| disk != tab.saved_text)
    };
    if conflict && !force {
        if let Some(state) = app.tools.get_mut("markdown_editor") {
            state.markdown_conflict = Some(tab_id);
            state.error = None;
        }
        return false;
    }

    let encoding = app
        .tools
        .get("markdown_editor")
        .and_then(|state| state.markdown_tabs.get(tab_index))
        .map_or_else(|| "utf-8".to_string(), |tab| tab.encoding.clone());
    let bytes = match qraft_runtime::media::text_encoding::encode_text(&text, &encoding) {
        Ok(bytes) => bytes,
        Err(error) => {
            if let Some(state) = app.tools.get_mut("markdown_editor") {
                state.error = Some(format!("{}: {error}", bi(lang, "保存失败", "Save failed")));
                state.markdown_close_after_save = None;
            }
            return false;
        }
    };
    let written = std::fs::write(&path, &bytes);
    let saved = {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return false;
        };
        match written {
            Ok(()) => {
                let mtime = file_mtime_ms(&path);
                let title = markdown_file_title(&path);
                let active = state
                    .markdown_active_tab
                    .min(state.markdown_tabs.len().saturating_sub(1));
                {
                    let tab = &mut state.markdown_tabs[tab_index];
                    tab.path = Some(path.clone());
                    tab.saved_text.clone_from(&text);
                    tab.saved_mtime = mtime;
                    tab.title = title;
                    tab.auto_title = None;
                }
                if tab_index == active {
                    state.file = Some(path);
                    state.saved_text = text;
                    state.saved_mtime = mtime;
                    state.error = None;
                }
                state.markdown_external.remove(&tab_id);
                if state.markdown_conflict == Some(tab_id) {
                    state.markdown_conflict = None;
                }
                true
            }
            Err(error) => {
                state.error = Some(format!("{}: {error}", bi(lang, "保存失败", "Save failed")));
                state.markdown_close_after_save = None;
                false
            }
        }
    };
    if !saved {
        return false;
    }
    app.notify(bi(lang, "已保存", "Saved").to_string(), display);
    persist_markdown_workspace(app);

    let close_tab = app.tools.get_mut("markdown_editor").and_then(|state| {
        if state.markdown_close_after_save == Some(tab_id) {
            state.markdown_close_after_save = None;
            Some(tab_id)
        } else {
            None
        }
    });
    if let Some(id) = close_tab {
        if let Some(index) = app
            .tools
            .get("markdown_editor")
            .and_then(|state| state.markdown_tabs.iter().position(|tab| tab.id == id))
        {
            close_markdown_tab_now(app, index);
        }
    } else if app.markdown_close_pending {
        continue_markdown_close_save(app, tx);
    }
    true
}

/// 保存全部有路径的脏 Markdown 标签（Ctrl+Shift+S）；未命名草稿不弹另存为。
pub fn save_all_markdown(app: &mut QraftApp, tx: &mut Tx) {
    ensure_markdown_loaded(app);
    let path_tabs: Vec<(u64, PathBuf, String)> = {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        stash_active_markdown(state);
        state
            .markdown_tabs
            .iter()
            .filter_map(|tab| {
                if !tab.dirty() {
                    return None;
                }
                let path = tab.path.clone()?;
                Some((tab.id, path, tab.text.text.clone()))
            })
            .collect()
    };
    let pending = app.markdown_close_pending;
    app.markdown_close_pending = false;
    let mut saved_count = 0_usize;
    for (id, path, text) in path_tabs {
        if write_markdown_file(app, path, text, id, tx, false) {
            saved_count += 1;
        } else {
            app.markdown_close_pending = pending;
            return;
        }
    }
    app.markdown_close_pending = pending;
    if saved_count > 0 {
        app.notify(
            bi(app.lang, "已保存全部", "Saved all").to_string(),
            format!("{} {}", saved_count, bi(app.lang, "个文档", "documents")),
        );
    }
}

/// 窗口关闭流程：为未绑定路径的脏标签逐个弹另存为；全部保存后关闭窗口。
pub fn continue_markdown_close_save(app: &mut QraftApp, tx: &mut Tx) {
    ensure_markdown_loaded(app);
    let target = {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return;
        };
        stash_active_markdown(state);
        (0..state.markdown_tabs.len()).find(|index| {
            let tab = &state.markdown_tabs[*index];
            tab.dirty() && tab.path.is_none()
        })
    };
    let Some(index) = target else {
        discard_markdown_close(app);
        return;
    };
    let active = app
        .tools
        .get("markdown_editor")
        .map_or(index, |state| state.markdown_active_tab);
    if active != index {
        switch_markdown_tab(app, index);
    }
    save_markdown(app, tx, true);
}

/// 窗口关闭「保存并关闭」：先保存全部有路径的脏标签，再逐个另存为未命名草稿。
pub fn save_all_markdown_and_close(app: &mut QraftApp, tx: &mut Tx) {
    ensure_markdown_loaded(app);
    let path_tabs: Vec<(u64, PathBuf, String)> = {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            discard_markdown_close(app);
            return;
        };
        stash_active_markdown(state);
        state
            .markdown_tabs
            .iter()
            .filter_map(|tab| {
                if !tab.dirty() {
                    return None;
                }
                let path = tab.path.clone()?;
                Some((tab.id, path, tab.text.text.clone()))
            })
            .collect()
    };
    let pending = app.markdown_close_pending;
    app.markdown_close_pending = false;
    for (id, path, text) in path_tabs {
        if !write_markdown_file(app, path, text, id, tx, false) {
            app.markdown_close_pending = pending;
            return;
        }
    }
    app.markdown_close_pending = pending;
    let has_untitled = app.tools.get("markdown_editor").is_some_and(|state| {
        state
            .markdown_tabs
            .iter()
            .any(|tab| tab.dirty() && tab.path.is_none())
    });
    if has_untitled {
        continue_markdown_close_save(app, tx);
    } else {
        discard_markdown_close(app);
    }
}

/// 导出 Markdown 为独立 HTML 文件（表格/删除线/任务列表/脚注开启）。
#[allow(clippy::needless_pass_by_ref_mut)] // 与工具条 `on_press` 回调签名一致
pub fn export_markdown_html(app: &mut QraftApp, tx: &mut Tx) {
    let Some(state) = app.tools.get("markdown_editor") else {
        return;
    };
    let source = state.input.text.clone();
    let default_name = state.file.as_ref().map_or_else(
        || "untitled.html".to_string(),
        |path| {
            path.file_stem().map_or_else(
                || "untitled".to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            ) + ".html"
        },
    );
    let body = markdown_html_fragment(&source);
    let html = format!(
        "<!doctype html>\n<html>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>{title}</title>\n<style>\nbody{{max-width:860px;margin:2rem auto;padding:0 1rem;font:16px/1.7 system-ui,sans-serif;color:#1f2328;}}\npre{{overflow:auto;padding:1rem;background:#f6f8fa;border-radius:6px;}}\ncode{{font-family:ui-monospace,Consolas,monospace;}}\ntable{{border-collapse:collapse;}}td,th{{border:1px solid #d0d7de;padding:.35rem .6rem;}}\nblockquote{{margin:0;padding-left:1rem;border-left:4px solid #d0d7de;color:#57606a;}}\n</style>\n</head>\n<body>\n{body}</body>\n</html>\n",
        title = default_name.trim_end_matches(".html"),
        body = body
    );
    let options = FileDialogOptions {
        title: bi(app.lang, "导出 Markdown HTML", "Export Markdown HTML").to_string(),
        file_name: Some(default_name),
        ..FileDialogOptions::default()
    }
    .filter("HTML", &["html"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        let Ok(Some(path)) = result else {
            return;
        };
        if let Err(error) = std::fs::write(&path, &html) {
            app.notify_error(
                bi(app.lang, "导出失败", "Export failed").to_string(),
                error.to_string(),
            );
        } else {
            app.notify(
                bi(app.lang, "已导出", "Exported").to_string(),
                path.display().to_string(),
            );
        }
    });
}

/// Markdown 源码查找匹配器；空查询返回 `None`，非法正则返回错误。
pub fn markdown_matcher(state: &ToolState) -> Result<Option<regex::Regex>, String> {
    let query = state.markdown_find.query.text.trim();
    if query.is_empty() {
        return Ok(None);
    }
    let mut pattern = if state.markdown_find.regex {
        query.to_string()
    } else {
        regex::escape(query)
    };
    if state.markdown_find.whole_word {
        pattern = format!(r"\b(?:{pattern})\b");
    }
    regex::RegexBuilder::new(&pattern)
        .case_insensitive(!state.markdown_find.case_sensitive)
        .build()
        .map(Some)
        .map_err(|error| error.to_string())
}

/// Markdown 源码全部查找命中（字节范围）。
pub fn markdown_find_matches(state: &ToolState) -> Result<Vec<(usize, usize)>, String> {
    let Some(matcher) = markdown_matcher(state)? else {
        return Ok(Vec::new());
    };
    Ok(matcher
        .find_iter(&state.input.text)
        .map(|found| (found.start(), found.end()))
        .collect())
}

/// 打开 Markdown 查找条；富文本模式切到分屏（预览模式保留在预览内高亮命中）。
pub fn open_markdown_find(app: &mut QraftApp) {
    let should_split = app
        .tools
        .get("markdown_editor")
        .is_some_and(|state| matches!(state.markdown_view_mode, MarkdownViewMode::Rich));
    if should_split {
        set_markdown_view_mode(app, MarkdownViewMode::Split);
    }
    if let Some(state) = app.tools.get_mut("markdown_editor") {
        state.markdown_find.open = true;
    }
}

/// 预览内查找高亮：按预览源码计算渲染命中（源码范围组, 是否当前命中）。
///
/// 普通/整词/大小写模式复用 `rune-kit` 渲染文本查找（跨行内样式仍可命中），
/// 正则与整词走源码正则扫描后经 `Markdown::highlights` 的 `SpanMap` 映射到渲染文本；
/// 当前命中序号由源码选区在 `markdown_find_matches` 中的位置推导。
pub fn markdown_preview_find_highlights(
    state: &ToolState,
    preview_source: &str,
) -> Vec<(Vec<(usize, usize)>, bool)> {
    if !state.markdown_find.open {
        return Vec::new();
    }
    let query = state.markdown_find.query.text.trim();
    if query.is_empty() {
        return Vec::new();
    }
    let source_ranges = match markdown_find_matches(state) {
        Ok(ranges) if !ranges.is_empty() => ranges,
        _ => return Vec::new(),
    };
    let active_index = if state.input.anchor == state.input.focus {
        None
    } else {
        let selection = (
            state.input.anchor.min(state.input.focus),
            state.input.anchor.max(state.input.focus),
        );
        source_ranges.iter().position(|range| *range == selection)
    };
    let mut groups: Vec<Vec<(usize, usize)>> = Vec::new();
    if state.markdown_find.regex || state.markdown_find.whole_word {
        let mut pattern = if state.markdown_find.regex {
            query.to_string()
        } else {
            regex::escape(query)
        };
        if state.markdown_find.whole_word {
            pattern = format!(r"\b(?:{pattern})\b");
        }
        let Ok(matcher) = regex::RegexBuilder::new(&pattern)
            .case_insensitive(!state.markdown_find.case_sensitive)
            .build()
        else {
            return Vec::new();
        };
        for found in matcher.find_iter(preview_source) {
            if found.start() < found.end() {
                groups.push(vec![(found.start(), found.end())]);
            }
        }
    } else {
        let case = if state.markdown_find.case_sensitive {
            rune_kit::Case::Sensitive
        } else {
            rune_kit::Case::Insensitive
        };
        for group in rune_kit::markdown::find(preview_source, query, case) {
            let ranges: Vec<(usize, usize)> = group
                .into_iter()
                .filter(|range| range.start < range.end)
                .map(|range| (range.start, range.end))
                .collect();
            if !ranges.is_empty() {
                groups.push(ranges);
            }
        }
    }
    let active_index = active_index.filter(|index| *index < groups.len());
    groups
        .into_iter()
        .enumerate()
        .map(|(index, ranges)| (ranges, active_index == Some(index)))
        .collect()
}

/// 关闭 Markdown 源码查找条。
pub fn close_markdown_find(app: &mut QraftApp) {
    if let Some(state) = app.tools.get_mut("markdown_editor") {
        state.markdown_find.open = false;
    }
}

/// 下一个 / 上一个命中在区间列表中的下标；当前选区正好命中时按环步进。
fn next_match_index(
    ranges: &[(usize, usize)],
    selection: Option<(usize, usize)>,
    caret: usize,
    forward: bool,
) -> usize {
    if let Some(selected) = selection
        && let Some(index) = ranges.iter().position(|range| *range == selected)
    {
        return if forward {
            (index + 1) % ranges.len()
        } else {
            (index + ranges.len() - 1) % ranges.len()
        };
    }
    if forward {
        ranges
            .iter()
            .position(|&(start, _)| start >= caret)
            .unwrap_or(0)
    } else {
        ranges
            .iter()
            .rposition(|&(_, end)| end <= caret)
            .unwrap_or(ranges.len() - 1)
    }
}

/// 跳到下一个 / 上一个 Markdown 源码命中并选中（预览/富文本自动切分屏）。
pub fn markdown_find_step(app: &mut QraftApp, forward: bool) {
    let (ranges, selection, caret) = {
        let Some(state) = app.tools.get("markdown_editor") else {
            return;
        };
        match markdown_find_matches(state) {
            Ok(ranges) if !ranges.is_empty() => {
                let selection = if state.input.anchor == state.input.focus {
                    None
                } else {
                    Some((
                        state.input.anchor.min(state.input.focus),
                        state.input.anchor.max(state.input.focus),
                    ))
                };
                (ranges, selection, state.input.focus)
            }
            _ => return,
        }
    };
    let index = next_match_index(&ranges, selection, caret, forward);
    let (start, end) = ranges[index];
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return;
    };
    state.input.set_selection(start, end);
    state.input.focused = true;
    state.markdown_active_outline = None;
}

/// 替换当前选区（必须正好是一个命中；否则先跳到下一个命中）。
pub fn markdown_replace_current(app: &mut QraftApp) -> usize {
    let prepared = {
        let Some(state) = app.tools.get("markdown_editor") else {
            return 0;
        };
        let Ok(Some(matcher)) = markdown_matcher(state) else {
            return 0;
        };
        let Ok(ranges) = markdown_find_matches(state) else {
            return 0;
        };
        let selection = (
            state.input.anchor.min(state.input.focus),
            state.input.anchor.max(state.input.focus),
        );
        if state.input.anchor == state.input.focus || !ranges.contains(&selection) {
            None
        } else {
            let selected = state.input.text.get(selection.0..selection.1).unwrap_or("");
            let replacement = state.markdown_find.replace.text.clone();
            let inserted = if state.markdown_find.regex {
                matcher.replace(selected, replacement.as_str()).into_owned()
            } else {
                replacement
            };
            let mut next = String::with_capacity(
                state.input.text.len() + inserted.len().saturating_sub(selected.len()),
            );
            next.push_str(&state.input.text[..selection.0]);
            next.push_str(&inserted);
            next.push_str(&state.input.text[selection.1..]);
            Some((next, selection.0 + inserted.len()))
        }
    };
    let Some((next, caret)) = prepared else {
        markdown_find_step(app, true);
        return 0;
    };
    {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return 0;
        };
        state.input.replace_text_recorded(next);
        state.input.set_selection(caret, caret);
        state.input.focused = true;
        state.markdown_active_outline = None;
        stash_active_markdown_raw(state);
    }
    persist_markdown_workspace(app);
    1
}

/// 替换 Markdown 源码全部命中；正则模式支持 `$1`/`${name}` 捕获组。
pub fn markdown_replace_all(app: &mut QraftApp) -> usize {
    let prepared = {
        let Some(state) = app.tools.get("markdown_editor") else {
            return 0;
        };
        let Ok(Some(matcher)) = markdown_matcher(state) else {
            return 0;
        };
        let text = state.input.text.clone();
        let count = matcher.find_iter(&text).count();
        if count == 0 {
            return 0;
        }
        let replacement = state.markdown_find.replace.text.clone();
        let next = if state.markdown_find.regex {
            matcher
                .replace_all(&text, replacement.as_str())
                .into_owned()
        } else {
            matcher
                .replace_all(&text, regex::NoExpand(&replacement))
                .into_owned()
        };
        (next, count)
    };
    let (next, count) = prepared;
    {
        let Some(state) = app.tools.get_mut("markdown_editor") else {
            return 0;
        };
        state.input.replace_text_recorded(next);
        state.input.set_selection(0, 0);
        state.markdown_active_outline = None;
        stash_active_markdown_raw(state);
    }
    persist_markdown_workspace(app);
    count
}

/// 解析 Markdown 预览块（仅测试使用；视图改由 rune-kit Markdown 渲染）。
#[cfg(test)]
#[must_use]
pub fn markdown_blocks(source: &str) -> Vec<markdown::Block> {
    markdown::parse_markdown(source)
}

/// 用左右标记包住选区；无选区时插入占位文本并选中占位。
pub fn markdown_wrap(app: &mut QraftApp, left: &str, right: &str, placeholder: &str) {
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return;
    };
    let edit = &mut state.input;
    let start = edit.anchor.min(edit.focus).min(edit.text.len());
    let end = edit.anchor.max(edit.focus).min(edit.text.len());
    let start = boundary(&edit.text, start);
    let end = boundary(&edit.text, end);
    let selected = edit.text.get(start..end).unwrap_or_default().to_string();
    let (inserted, selection) = wrap_text(&selected, left, right, placeholder);
    let mut next = edit.text.clone();
    next.replace_range(start..end, &inserted);
    edit.replace_text_recorded(next);
    edit.set_selection(start + selection.0, start + selection.1);
    edit.focused = true;
}

/// 给选区覆盖的每一行加前缀；无选区时只处理光标所在行。
pub fn markdown_prefix(app: &mut QraftApp, prefix: &str) {
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return;
    };
    let edit = &mut state.input;
    let start = boundary(&edit.text, edit.anchor.min(edit.focus).min(edit.text.len()));
    let end = boundary(&edit.text, edit.anchor.max(edit.focus).min(edit.text.len()));
    let line_start = edit.text[..start].rfind('\n').map_or(0, |index| index + 1);
    let line_end = edit.text[end..]
        .find('\n')
        .map_or(edit.text.len(), |index| end + index);
    let segment = edit.text[line_start..line_end].to_string();
    let cursor_line = start - line_start;
    let lines: Vec<&str> = segment.split('\n').collect();
    let mut inserted = String::new();
    let mut cursor_shift = 0;
    for (index, line) in lines.iter().enumerate() {
        if index > 0 {
            inserted.push('\n');
        }
        if line.is_empty() && lines.len() > 1 {
            continue;
        }
        if index <= cursor_line {
            cursor_shift += prefix.len();
        }
        inserted.push_str(prefix);
        inserted.push_str(line);
    }
    let mut next = edit.text.clone();
    next.replace_range(line_start..line_end, &inserted);
    edit.replace_text_recorded(next);
    let caret = line_start + cursor_line + cursor_shift;
    edit.set_selection(caret, caret);
    edit.focused = true;
}

/// 在光标处插入模板。
pub fn markdown_insert(app: &mut QraftApp, template: &str) {
    let Some(state) = app.tools.get_mut("markdown_editor") else {
        return;
    };
    let edit = &mut state.input;
    let at = boundary(&edit.text, edit.focus.min(edit.text.len()));
    let mut next = edit.text.clone();
    next.insert_str(at, template);
    edit.replace_text_recorded(next);
    let caret = at + template.len();
    edit.set_selection(caret, caret);
    edit.focused = true;
}

fn wrap_text(
    selected: &str,
    left: &str,
    right: &str,
    placeholder: &str,
) -> (String, (usize, usize)) {
    if selected.is_empty() {
        let inserted = format!("{left}{placeholder}{right}");
        let start = left.len();
        return (inserted, (start, start + placeholder.len()));
    }
    let inserted = format!("{left}{selected}{right}");
    let start = left.len();
    (inserted, (start, start + selected.len()))
}

/// UTF-8 边界校正：光标索引来自编辑器，正常情况已在边界上。
fn boundary(text: &str, mut index: usize) -> usize {
    while index > 0 && !text.is_char_boundary(index) {
        index -= 1;
    }
    index
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_dirty_tracks_saved_text() {
        let mut app = crate::app::QraftApp::default();
        let state = app.tools.ensure("markdown_editor");
        state.input = TextEdit::new("draft");
        state.saved_text = "draft".to_string();
        assert!(!markdown_dirty(&app));
        app.tool_state("markdown_editor").input = TextEdit::new("changed");
        assert!(markdown_dirty(&app));
    }

    #[test]
    fn routes_extensions_to_tools() {
        assert_eq!(tool_for_path(Path::new("a.PDF")), Some("pdf_editor"));
        assert_eq!(tool_for_path(Path::new("book.xlsx")), Some("office_editor"));
        assert_eq!(
            tool_for_path(Path::new("notes.md")),
            Some("markdown_editor")
        );
        assert_eq!(tool_for_path(Path::new("main.rs")), None);
    }

    #[test]
    fn rejects_oversized_pdf() {
        let oversized = vec![0; usize::try_from(pdf::MAX_PDF_BYTES).unwrap() + 1];
        assert!(load_pdf(&oversized, Lang::ZhCn).is_err());
    }

    #[test]
    fn wraps_and_prefixes_plain_text() {
        let (text, selection) = wrap_text("abc", "**", "**", "bold");
        assert_eq!(text, "**abc**");
        assert_eq!(selection, (2, 5));

        let (text, selection) = wrap_text("", "**", "**", "bold");
        assert_eq!(text, "**bold**");
        assert_eq!(selection, (2, 6));
    }

    #[test]
    fn markdown_blocks_parse() {
        let blocks = markdown_blocks("# 标题\n\n正文");
        assert_eq!(blocks.len(), 2);
    }

    /// 构造一页的最小 PDF（多个用例共用的夹具）。
    fn minimal_pdf_bytes() -> Vec<u8> {
        multipage_pdf_bytes(1)
    }

    /// 构造指定页数的最小 PDF（各页共享字体与内容流）。
    fn multipage_pdf_bytes(page_count: usize) -> Vec<u8> {
        use lopdf::{Document, Object, Stream, dictionary};

        let mut doc = Document::with_version("1.5");
        let root_pages = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! { "F1" => font_id },
        });
        let content_id = doc.add_object(Stream::new(
            dictionary! {},
            b"BT /F1 18 Tf 72 720 Td (Hello PDF) Tj ET".to_vec(),
        ));
        let mut kids = Vec::with_capacity(page_count);
        for _ in 0..page_count {
            let page = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => root_pages,
                "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
                "Contents" => content_id,
                "Resources" => resources_id,
            });
            kids.push(page.into());
        }
        doc.objects.insert(
            root_pages,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => kids,
                "Count" => page_count as i64,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => root_pages,
        });
        doc.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save pdf");
        bytes
    }

    #[test]
    fn loads_minimal_pdf() {
        let bytes = minimal_pdf_bytes();

        let doc = load_pdf(&bytes, Lang::ZhCn).expect("load pdf");
        assert_eq!(doc.page_count, 1);
        assert_eq!(doc.pages.len(), 1);

        let path = std::env::temp_dir().join(format!(
            "qraft-rune-pdf-render-{}-{}.pdf",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        std::fs::write(&path, &bytes).expect("write pdf");
        let png = render_pdf_page(&path, 0, 1.5).expect("render page");
        assert!(png.starts_with(&[0x89, b'P', b'N', b'G']));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn pdf_continuous_mode_renders_virtual_rows() {
        let mut app = crate::app::QraftApp::default();
        app.current_tool = Some("pdf_editor");
        app.page = crate::app::Page::Tool;
        let doc = load_pdf(&minimal_pdf_bytes(), Lang::ZhCn).expect("pdf");
        let state = app.tool_state("pdf_editor");
        state.document = Some(LoadedDocument::Pdf(doc));
        state.pdf_continuous = true;

        let mut runtime = rune::Runtime::new(
            app,
            crate::app::view,
            (1200.0, 800.0),
            rune::Env::new(false, 1.0),
        );
        runtime.frame(0.0);
        assert!(
            runtime.find("pdf-continuous-rows").is_some(),
            "continuous PDF view did not render"
        );
    }

    #[test]
    fn pdf_continuous_virtual_rows_mount_bounded_window() {
        let mut app = crate::app::QraftApp::default();
        app.current_tool = Some("pdf_editor");
        app.page = crate::app::Page::Tool;
        let doc = load_pdf(&multipage_pdf_bytes(60), Lang::ZhCn).expect("pdf");
        assert_eq!(doc.page_count, 60);
        let state = app.tool_state("pdf_editor");
        state.document = Some(LoadedDocument::Pdf(doc));
        state.pdf_continuous = true;

        let mut runtime = rune::Runtime::new(
            app,
            crate::app::view,
            (1200.0, 800.0),
            rune::Env::new(false, 1.0),
        );
        runtime.frame(0.0);
        assert!(runtime.find("pdf-continuous-rows").is_some());
        let keys: Vec<String> = runtime
            .elements()
            .into_iter()
            .filter_map(|el| el.key)
            .filter(|key| {
                key.strip_prefix("pdf-page-").is_some_and(|rest| {
                    !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_digit())
                })
            })
            .collect();
        let mounted = keys.len();
        assert!(
            mounted > 0 && mounted < 20,
            "continuous PDF should mount only visible rows out of 60, got {mounted}: {keys:?}"
        );
        assert!(
            runtime.find("pdf-page-59").is_none(),
            "far page row must stay unmounted until scrolled into view"
        );
    }

    #[test]
    fn multipage_pdf_fixture_helper_builds_requested_pages() {
        let one = load_pdf(&multipage_pdf_bytes(1), Lang::ZhCn).expect("one-page pdf");
        let three = load_pdf(&multipage_pdf_bytes(3), Lang::ZhCn).expect("three-page pdf");
        assert_eq!(one.page_count, 1);
        assert_eq!(three.page_count, 3);
    }

    #[test]
    fn pdf_continuous_toggle_resets_page_cache() {
        let mut app = crate::app::QraftApp::default();
        {
            let state = app.tool_state("pdf_editor");
            state.pdf_zoom = 2.0;
            state.pdf_page_images.insert(0, vec![1, 2, 3]);
        }
        set_pdf_continuous(&mut app, true);
        let state = app.tools.get("pdf_editor").expect("pdf state");
        assert!(state.pdf_continuous);
        assert!(state.pdf_page_images.is_empty());
        assert_eq!(state.pdf_zoom, 2.0);
        set_pdf_continuous(&mut app, false);
        let state = app.tools.get("pdf_editor").expect("pdf state");
        assert!(!state.pdf_continuous);
        assert!(state.pdf_page_images.is_empty());
    }

    #[test]
    fn pdf_tabs_switch_preserves_state_and_reuses_same_path() {
        let mut app = crate::app::QraftApp::default();
        app.current_tool = Some("pdf_editor");
        app.page = crate::app::Page::Tool;
        let bytes = minimal_pdf_bytes();
        open_pdf_bytes(
            &mut app,
            "a.pdf".to_string(),
            Some(PathBuf::from("a.pdf")),
            bytes.clone(),
        )
        .expect("open first");
        {
            let state = app.tool_state("pdf_editor");
            state.pdf_zoom = 2.0;
            state.pdf_range = TextEdit::new("1");
        }
        add_pdf_overlay(
            &mut app,
            pdf_overlay::OverlayKind::Highlight,
            0.1,
            0.1,
            0.2,
            0.05,
        );
        open_pdf_bytes(
            &mut app,
            "b.pdf".to_string(),
            Some(PathBuf::from("b.pdf")),
            bytes.clone(),
        )
        .expect("open second");
        {
            let state = app.tool_state("pdf_editor");
            assert_eq!(state.pdf_tabs.len(), 2);
            assert_eq!(state.active_pdf_tab, 1);
            assert_eq!(state.pdf_zoom, 1.5);
            state.pdf_zoom = 0.75;
        }

        switch_pdf_tab(&mut app, 0);
        {
            let state = app.tool_state("pdf_editor");
            assert_eq!(state.active_pdf_tab, 0);
            assert!((state.pdf_zoom - 2.0).abs() < f32::EPSILON);
            assert_eq!(state.pdf_range.text, "1");
            assert_eq!(state.pdf_overlays.len(), 1);
            assert!(pdf_dirty(state));
        }

        // 同路径重新打开：复用标签并刷新为新解析状态，不新增第三个标签。
        open_pdf_bytes(
            &mut app,
            "a.pdf".to_string(),
            Some(PathBuf::from("A.PDF")),
            bytes,
        )
        .expect("reopen same path");
        {
            let state = app.tool_state("pdf_editor");
            assert_eq!(state.pdf_tabs.len(), 2);
            assert_eq!(state.active_pdf_tab, 0);
            assert!((state.pdf_zoom - 1.5).abs() < f32::EPSILON);
            assert_eq!(state.pdf_overlays, Vec::new());
            assert!(!pdf_dirty(state));
        }
    }

    #[test]
    fn pdf_dirty_close_requires_confirmation_and_cancel_keeps_tab() {
        let mut app = crate::app::QraftApp::default();
        app.current_tool = Some("pdf_editor");
        app.page = crate::app::Page::Tool;
        let bytes = minimal_pdf_bytes();
        open_pdf_bytes(&mut app, "a.pdf".to_string(), None, bytes.clone()).expect("a");
        open_pdf_bytes(&mut app, "b.pdf".to_string(), None, bytes).expect("b");
        add_pdf_overlay(
            &mut app,
            pdf_overlay::OverlayKind::Text,
            0.1,
            0.1,
            0.2,
            0.05,
        );

        request_close_pdf_tab(&mut app, 1);
        assert_eq!(app.tool_state("pdf_editor").pdf_close_confirm, Some(1));
        assert_eq!(app.tool_state("pdf_editor").pdf_tabs.len(), 2);
        cancel_pdf_close(&mut app);
        assert_eq!(app.tool_state("pdf_editor").pdf_close_confirm, None);
        assert_eq!(app.tool_state("pdf_editor").pdf_tabs.len(), 2);

        request_close_pdf_tab(&mut app, 1);
        discard_pdf_close(&mut app);
        let state = app.tool_state("pdf_editor");
        assert_eq!(state.pdf_tabs.len(), 1);
        assert_eq!(state.active_pdf_tab, 0);
        assert_eq!(state.pdf_tabs[0].title, "a.pdf");
        assert!(state.document.is_some());
    }

    #[test]
    fn pdf_cycle_tab_wraps_between_open_documents() {
        let mut app = crate::app::QraftApp::default();
        app.current_tool = Some("pdf_editor");
        app.page = crate::app::Page::Tool;
        let bytes = minimal_pdf_bytes();
        open_pdf_bytes(&mut app, "a.pdf".to_string(), None, bytes.clone()).expect("a");
        open_pdf_bytes(&mut app, "b.pdf".to_string(), None, bytes).expect("b");
        assert_eq!(cycle_pdf_tab(&mut app, true), Some(0));
        assert_eq!(app.tool_state("pdf_editor").active_pdf_tab, 0);
        assert_eq!(cycle_pdf_tab(&mut app, false), Some(1));
        assert_eq!(app.tool_state("pdf_editor").active_pdf_tab, 1);
    }

    #[test]
    fn pdf_extract_and_merge_open_memory_tabs() {
        let mut app = crate::app::QraftApp::default();
        app.current_tool = Some("pdf_editor");
        app.page = crate::app::Page::Tool;
        let bytes = minimal_pdf_bytes();
        open_pdf_bytes(&mut app, "a.pdf".to_string(), None, bytes.clone()).expect("a");
        open_pdf_bytes(&mut app, "b.pdf".to_string(), None, bytes).expect("b");

        merge_pdf_tabs(&mut app);
        {
            let state = app.tool_state("pdf_editor");
            assert_eq!(state.pdf_tabs.len(), 3);
            let tab = &state.pdf_tabs[state.active_pdf_tab];
            assert_eq!(tab.title, "merged.pdf");
            assert!(tab.path.is_none());
            assert_eq!(tab.doc.page_count, 2);
        }

        app.tool_state("pdf_editor").pdf_range = TextEdit::new("1");
        extract_pdf_pages_to_tab(&mut app);
        let state = app.tool_state("pdf_editor");
        assert_eq!(state.pdf_tabs.len(), 4);
        let tab = &state.pdf_tabs[state.active_pdf_tab];
        assert_eq!(tab.title, "document-pages.pdf");
        assert!(tab.path.is_none());
        assert_eq!(tab.doc.page_count, 1);
    }

    #[test]
    fn pdf_tabs_strip_renders_in_headless_view() {
        let mut app = crate::app::QraftApp::default();
        app.current_tool = Some("pdf_editor");
        app.page = crate::app::Page::Tool;
        let bytes = minimal_pdf_bytes();
        open_pdf_bytes(&mut app, "a.pdf".to_string(), None, bytes.clone()).expect("a");
        open_pdf_bytes(&mut app, "b.pdf".to_string(), None, bytes).expect("b");
        app.tool_state("pdf_editor").pdf_close_confirm = Some(1);
        let mut runtime = rune::Runtime::new(
            app,
            crate::app::view,
            (1200.0, 800.0),
            rune::Env::new(false, 1.0),
        );
        runtime.frame(0.0);
        assert!(runtime.find("pdf-tab-0").is_some());
        assert!(runtime.find("pdf-tab-1").is_some());
        assert!(runtime.find("pdf-merge-tabs").is_some());
        assert!(runtime.find("pdf-close-confirm").is_some());
        assert!(runtime.find("pdf-close-save").is_some());
    }

    #[test]
    fn office_tabs_switch_preserves_state_and_reuses_same_path() {
        let mut app = crate::app::QraftApp::default();
        app.current_tool = Some("office_editor");
        app.page = crate::app::Page::Tool;
        let sheet = office::OfficeDoc::Sheet(office::Workbook {
            sheets: vec![office::SheetData {
                name: "Data".to_string(),
                rows: vec![vec!["a".to_string()]],
                total_rows: 1,
                total_cols: 1,
                truncated: false,
            }],
            truncated: false,
        });
        {
            let state = app.tool_state("office_editor");
            install_office_tab(
                state,
                "a.xlsx".to_string(),
                Some(PathBuf::from("a.xlsx")),
                vec![1, 2, 3],
                "xlsx".to_string(),
                sheet.clone(),
            );
            state
                .edit_sheets
                .insert(0, vec![vec!["edited".to_string()]]);
            state.status = Some("dirty".to_string());
        }
        {
            let state = app.tool_state("office_editor");
            install_office_tab(
                state,
                "b.xlsx".to_string(),
                Some(PathBuf::from("b.xlsx")),
                vec![4, 5],
                "xlsx".to_string(),
                sheet.clone(),
            );
            assert_eq!(state.office_tabs.len(), 2);
            assert_eq!(state.active_office_tab, 1);
            assert!(state.edit_sheets.is_empty());
            assert_eq!(state.document_bytes, 2);
            state
                .edit_sheets
                .insert(0, vec![vec!["b-edit".to_string()]]);
        }

        assert_eq!(cycle_office_tab(&mut app, true), Some(0));
        {
            let state = app.tool_state("office_editor");
            assert_eq!(state.active_office_tab, 0);
            assert_eq!(state.edit_sheets[&0][0][0], "edited");
            assert_eq!(state.office_tabs[1].edit_sheets[&0][0][0], "b-edit");
            assert_eq!(state.status.as_deref(), Some("dirty"));
        }
        // 同路径（大小写等价）重新打开：复用标签并刷新，不新增第三个标签。
        {
            let state = app.tool_state("office_editor");
            install_office_tab(
                state,
                "a.xlsx".to_string(),
                Some(PathBuf::from("A.XLSX")),
                vec![9],
                "xlsx".to_string(),
                sheet,
            );
            assert_eq!(state.office_tabs.len(), 2);
            assert_eq!(state.active_office_tab, 0);
            assert!(state.edit_sheets.is_empty());
            assert_eq!(state.document_bytes, 1);
        }
    }

    #[test]
    fn office_tab_close_activates_neighbor_and_clears_last() {
        let mut app = crate::app::QraftApp::default();
        app.current_tool = Some("office_editor");
        app.page = crate::app::Page::Tool;
        let sheet = office::OfficeDoc::Sheet(office::Workbook {
            sheets: vec![office::SheetData {
                name: "Data".to_string(),
                rows: vec![vec!["a".to_string()]],
                total_rows: 1,
                total_cols: 1,
                truncated: false,
            }],
            truncated: false,
        });
        {
            let state = app.tool_state("office_editor");
            install_office_tab(
                state,
                "a.xlsx".to_string(),
                Some(PathBuf::from("a.xlsx")),
                vec![1],
                "xlsx".to_string(),
                sheet.clone(),
            );
            install_office_tab(
                state,
                "b.xlsx".to_string(),
                Some(PathBuf::from("b.xlsx")),
                vec![2],
                "xlsx".to_string(),
                sheet,
            );
            state
                .edit_sheets
                .insert(0, vec![vec!["b-edit".to_string()]]);
        }
        close_office_tab(&mut app, 0);
        {
            let state = app.tool_state("office_editor");
            assert_eq!(state.office_tabs.len(), 1);
            assert_eq!(state.office_tabs[0].title, "b.xlsx");
            assert_eq!(state.active_office_tab, 0);
            assert_eq!(state.edit_sheets[&0][0][0], "b-edit");
            assert!(state.document.is_some());
        }
        close_office_tab(&mut app, 0);
        let state = app.tool_state("office_editor");
        assert!(state.office_tabs.is_empty());
        assert!(state.document.is_none());
        assert!(state.edit_sheets.is_empty());
        assert_eq!(state.active_office_tab, 0);
    }

    #[test]
    fn office_tabs_strip_renders_in_headless_view() {
        let mut app = crate::app::QraftApp::default();
        app.current_tool = Some("office_editor");
        app.page = crate::app::Page::Tool;
        let sheet = office::OfficeDoc::Sheet(office::Workbook {
            sheets: vec![office::SheetData {
                name: "Data".to_string(),
                rows: vec![vec!["a".to_string()]],
                total_rows: 1,
                total_cols: 1,
                truncated: false,
            }],
            truncated: false,
        });
        {
            let state = app.tool_state("office_editor");
            install_office_tab(
                state,
                "a.xlsx".to_string(),
                Some(PathBuf::from("a.xlsx")),
                vec![1],
                "xlsx".to_string(),
                sheet.clone(),
            );
            install_office_tab(
                state,
                "b.xlsx".to_string(),
                Some(PathBuf::from("b.xlsx")),
                vec![2],
                "xlsx".to_string(),
                sheet,
            );
        }
        let mut runtime = rune::Runtime::new(
            app,
            crate::app::view,
            (1200.0, 800.0),
            rune::Env::new(false, 1.0),
        );
        runtime.frame(0.0);
        assert!(runtime.find("office-doc-tabs").is_some());
        assert!(runtime.find("office-tab-0").is_some());
        assert!(runtime.find("office-tab-1").is_some());
        assert!(runtime.find("office-tab-close-0").is_some());
        assert!(runtime.find("office-open-more").is_some());
        let tab = runtime
            .elements()
            .into_iter()
            .find(|el| el.key.as_deref() == Some("office-tab-0"))
            .expect("office tab geometry");
        assert!(
            (120.0..=210.0).contains(&tab.rect[2]),
            "office tab width should fit strip cell: {:?}",
            tab.rect
        );
    }

    #[test]
    fn office_tab_close_and_switch_clicks_keep_active_index() {
        let mut app = crate::app::QraftApp::default();
        app.current_tool = Some("office_editor");
        app.page = crate::app::Page::Tool;
        let sheet = office::OfficeDoc::Sheet(office::Workbook {
            sheets: vec![office::SheetData {
                name: "Data".to_string(),
                rows: vec![vec!["a".to_string()]],
                total_rows: 1,
                total_cols: 1,
                truncated: false,
            }],
            truncated: false,
        });
        {
            let state = app.tool_state("office_editor");
            for (index, title) in ["a.xlsx", "b.xlsx", "c.xlsx"].iter().enumerate() {
                install_office_tab(
                    state,
                    (*title).to_string(),
                    Some(PathBuf::from(title)),
                    vec![index as u8],
                    "xlsx".to_string(),
                    sheet.clone(),
                );
            }
            assert_eq!(state.active_office_tab, 2);
        }
        let mut runtime = rune::Runtime::new(
            app,
            crate::app::view,
            (1200.0, 800.0),
            rune::Env::new(false, 1.0),
        );
        runtime.frame(0.0);
        // 关闭非激活标签：不得同时触发父标签的切换（仍停留在 c）。
        runtime.click("office-tab-close-0");
        runtime.frame(0.0);
        runtime.update(|app, _| {
            let state = app.tool_state("office_editor");
            assert_eq!(state.office_tabs.len(), 2);
            assert_eq!(state.office_tabs[0].title, "b.xlsx");
            assert_eq!(state.office_tabs[1].title, "c.xlsx");
            assert_eq!(state.active_office_tab, 1);
            assert_eq!(state.office_tabs[state.active_office_tab].title, "c.xlsx");
        });
        runtime.click("office-tab-0");
        runtime.frame(0.0);
        runtime.update(|app, _| {
            let state = app.tool_state("office_editor");
            assert_eq!(state.active_office_tab, 0);
            assert_eq!(state.office_tabs[state.active_office_tab].title, "b.xlsx");
        });
    }

    #[test]
    fn office_legacy_returns_conversion_hint() {
        let doc = load_office(b"old", "doc", Lang::ZhCn).expect("legacy");
        assert!(matches!(doc, office::OfficeDoc::Legacy(ref ext) if ext == "doc"));
        assert!(office_text(&doc, 0).contains("doc"));
    }

    /// 带文本、复选与签名域的最小 `AcroForm` PDF。
    fn pdf_form_fixture() -> Vec<u8> {
        use lopdf::{Document, Object, dictionary, text_string};

        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let on_id = doc.add_object(dictionary! { "Type" => "XObject" });
        let off_id = doc.add_object(dictionary! { "Type" => "XObject" });
        let text_id = doc.add_object(dictionary! {
            "FT" => "Tx",
            "T" => text_string("name"),
            "V" => text_string("Alice"),
        });
        let checkbox_id = doc.add_object(dictionary! {
            "FT" => "Btn",
            "T" => text_string("agree"),
            "V" => "Yes",
            "AP" => dictionary! {
                "N" => dictionary! { "Yes" => on_id, "Off" => off_id },
            },
        });
        let signature_id = doc.add_object(dictionary! {
            "FT" => "Sig",
            "T" => text_string("signature"),
        });
        let acro_id = doc.add_object(dictionary! {
            "Fields" => vec![text_id.into(), checkbox_id.into(), signature_id.into()],
        });
        let leaf_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        });
        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![leaf_id.into()],
                "Count" => 1,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
            "AcroForm" => acro_id,
        });
        doc.trailer.set("Root", catalog_id);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save form pdf");
        bytes
    }

    #[test]
    fn pdf_form_state_uses_shared_model_and_signature_is_read_only() {
        let bytes = pdf_form_fixture();
        let mut state = ToolState::new("pdf_editor");
        refresh_form_state(&mut state, &bytes);

        assert_eq!(state.pdf_form_fields.len(), 3);
        let signature = state
            .pdf_form_fields
            .iter()
            .find(|field| field.name == "signature")
            .expect("signature field");
        assert_eq!(signature.kind, pdf_form::FieldKind::Signature);
        assert!(signature.read_only, "签名域必须只读");
        assert!(!state.pdf_form_values.contains_key("signature"));
        assert_eq!(
            state.pdf_form_values.get("agree").map(String::as_str),
            Some("true")
        );
        assert!(state.pdf_form_edits.contains_key("name"));
        assert!(!state.pdf_form_edits.contains_key("agree"));

        assert!(!pdf_form::has_changed(
            &state.pdf_form_fields,
            &state.pdf_form_values
        ));
        let untouched =
            pdf_form::apply_values(&bytes, &std::collections::BTreeMap::new()).expect("apply");
        assert_eq!(untouched.errors, Vec::<String>::new());
        assert_eq!(untouched.bytes, bytes);

        assert_eq!(pdf_edit::parse_page_range("1", 1).expect("range"), vec![1]);
        assert!(pdf_edit::parse_page_range("2", 1).is_err());
    }

    #[test]
    fn truncated_sheet_rejects_cell_edit() {
        let mut app = crate::app::QraftApp::default();
        let truncated_sheet = office::SheetData {
            name: "Data".to_string(),
            rows: vec![vec!["a".to_string()]],
            total_rows: 5000,
            total_cols: 1,
            truncated: true,
        };
        app.tool_state("office_editor").document = Some(LoadedDocument::Office(
            office::OfficeDoc::Sheet(office::Workbook {
                sheets: vec![truncated_sheet],
                truncated: false,
            }),
        ));
        begin_sheet_cell_edit(&mut app, 0, 0, "a".to_string());
        let state = app.tools.get("office_editor").expect("office state");
        assert!(state.cell_edit.is_none(), "截断表不得进入单元格编辑");
        assert!(state.status.is_some());

        let editable_sheet = office::SheetData {
            name: "Ok".to_string(),
            rows: vec![vec!["a".to_string()]],
            total_rows: 1,
            total_cols: 1,
            truncated: false,
        };
        app.tool_state("office_editor").document = Some(LoadedDocument::Office(
            office::OfficeDoc::Sheet(office::Workbook {
                sheets: vec![editable_sheet],
                truncated: false,
            }),
        ));
        begin_sheet_cell_edit(&mut app, 0, 0, "a".to_string());
        assert!(
            app.tools
                .get("office_editor")
                .and_then(|state| state.cell_edit)
                .is_some()
        );
    }

    fn markdown_app() -> (QraftApp, crate::prefs::TempDataDir) {
        let dir = crate::prefs::TempDataDir::new("md");
        crate::prefs::set_test_data_dir(dir.path().to_path_buf());
        let app = QraftApp {
            prefs: crate::prefs::Prefs::default(),
            ..QraftApp::default()
        };
        (app, dir)
    }

    #[test]
    fn markdown_tabs_create_switch_pin_and_close() {
        let (mut app, _dir) = markdown_app();
        app.open_tool("markdown_editor");
        {
            let state = app.tool_state("markdown_editor");
            assert_eq!(state.markdown_tabs.len(), 1);
            assert!(state.input.text.contains("Qraft Markdown"));
            assert!(state.markdown_tabs[0].dirty(), "示例文档默认未保存");
        }
        new_markdown(&mut app);
        assert_eq!(app.tool_state("markdown_editor").markdown_tabs.len(), 2);
        app.tool_state("markdown_editor").input = TextEdit::new("# Second");
        switch_markdown_tab(&mut app, 0);
        assert!(
            app.tool_state("markdown_editor")
                .input
                .text
                .starts_with("# Qraft Markdown")
        );
        toggle_markdown_pin(&mut app, 1);
        assert_eq!(
            markdown_display_order(app.tool_state("markdown_editor"))[0],
            1
        );
        assert_eq!(cycle_markdown_tab(&mut app, true), Some(1));
        assert_eq!(app.tool_state("markdown_editor").markdown_active_tab, 1);
        assert!(
            app.tool_state("markdown_editor")
                .input
                .text
                .contains("Second")
        );
        request_close_markdown_tab(&mut app, 1);
        assert_eq!(
            app.tool_state("markdown_editor").markdown_close_confirm,
            Some(1)
        );
        discard_markdown_close_tab(&mut app);
        assert_eq!(app.tool_state("markdown_editor").markdown_tabs.len(), 1);
        assert_eq!(app.tool_state("markdown_editor").markdown_active_tab, 0);
        assert!(
            app.tool_state("markdown_editor")
                .input
                .text
                .starts_with("# Qraft Markdown")
        );
    }

    #[test]
    fn markdown_open_reuses_same_path_and_saves_before_close() {
        let (mut app, dir) = markdown_app();
        let path = dir.path().join("note.md");
        std::fs::write(&path, "# File\n\nhello\n").expect("write md");
        open_markdown(&mut app, path.clone());
        {
            let state = app.tool_state("markdown_editor");
            assert_eq!(state.markdown_tabs.len(), 2, "示例文档 + 打开文件");
            assert_eq!(state.file.as_deref(), Some(path.as_path()));
            assert_eq!(
                state.markdown_tabs[state.markdown_active_tab].title,
                "note.md"
            );
            assert!(!state.markdown_tabs[state.markdown_active_tab].dirty());
        }
        app.tool_state("markdown_editor").input = TextEdit::new("# File\n\nchanged\n");
        assert!(markdown_dirty(&app));

        std::fs::write(&path, "# File\n\nrefreshed\n").expect("rewrite md");
        open_markdown(&mut app, path.clone());
        {
            let state = app.tool_state("markdown_editor");
            assert_eq!(state.markdown_tabs.len(), 2, "同路径复用标签");
            assert_eq!(state.input.text, "# File\n\nrefreshed\n");
        }

        app.tool_state("markdown_editor").input = TextEdit::new("updated");
        let active = app.tool_state("markdown_editor").markdown_active_tab;
        request_close_markdown_tab(&mut app, active);
        assert!(
            app.tool_state("markdown_editor")
                .markdown_close_confirm
                .is_some()
        );
        let mut tx = Tx::default();
        save_and_close_markdown_tab(&mut app, &mut tx);
        assert_eq!(std::fs::read_to_string(&path).expect("read md"), "updated");
        assert_eq!(app.tool_state("markdown_editor").markdown_tabs.len(), 1);
        assert_eq!(app.tool_state("markdown_editor").file, None);
    }

    #[test]
    fn markdown_outline_title_and_stats() {
        let source = "# Top\n\n```rust\n## not heading\n```\n\n## Sub\n### Deep\n";
        let outline = markdown_outline(source);
        assert_eq!(outline.len(), 3);
        assert_eq!(
            (outline[0].level, outline[0].text.as_str(), outline[0].line),
            (1, "Top", 0)
        );
        assert_eq!(
            (outline[1].level, outline[1].text.as_str(), outline[1].line),
            (2, "Sub", 6)
        );
        assert_eq!(outline[2].line, 7);
        assert_eq!(
            derive_markdown_title("# Abc def\n"),
            Some("Abc def".to_string())
        );
        assert_eq!(
            derive_markdown_title("second line\nmore"),
            Some("second line".to_string())
        );
        assert_eq!(derive_markdown_title("ab\nsecond line"), None);
        assert_eq!(derive_markdown_title(""), None);
        let stats = compute_markdown_stats("你好 world\n");
        assert_eq!(stats.words, 3);
        assert_eq!(stats.chars, 9);
        assert_eq!(stats.lines, 2);
        assert_eq!(stats.minutes, 1);
    }

    #[test]
    fn markdown_workspace_hydrates_and_persists() {
        let (mut app, _dir) = markdown_app();
        app.prefs.markdown_workspace = crate::prefs::MarkdownWorkspacePrefs {
            view_mode: "preview".to_string(),
            theme: "night".to_string(),
            content_width: "adaptive".to_string(),
            outline_open: false,
            outline_list_open: true,
            docs: vec![
                crate::prefs::MarkdownDocPrefs {
                    id: 7,
                    title: "One".to_string(),
                    auto_title: None,
                    pinned: true,
                    content: "one".to_string(),
                    path: Some("C:/x/one.md".to_string()),
                    saved_content: Some("one".to_string()),
                    mtime_ms: Some(42),
                    encoding: Some("utf-8".to_string()),
                },
                crate::prefs::MarkdownDocPrefs {
                    id: 9,
                    title: "Two".to_string(),
                    auto_title: Some("md-2".to_string()),
                    pinned: false,
                    content: "two".to_string(),
                    path: None,
                    saved_content: None,
                    mtime_ms: None,
                    encoding: None,
                },
            ],
            active_doc_id: Some(9),
        };
        ensure_markdown_loaded(&mut app);
        {
            let state = app.tool_state("markdown_editor");
            assert_eq!(state.markdown_tabs.len(), 2);
            assert_eq!(state.markdown_active_tab, 1);
            assert_eq!(state.input.text, "two");
            assert_eq!(state.markdown_view_mode, MarkdownViewMode::Preview);
            assert_eq!(state.markdown_theme, MarkdownTheme::Night);
            assert!(!state.markdown_narrow);
            assert!(!state.markdown_outline_open);
            assert!(state.markdown_tabs[0].pinned);
            assert_eq!(state.markdown_tabs[0].saved_mtime, Some(42));
            assert_eq!(state.markdown_next_id, 10);
        }
        assert!(!markdown_dirty(&app));
        persist_markdown_workspace(&mut app);
        assert_eq!(app.prefs.markdown_workspace.view_mode, "preview");
        assert_eq!(app.prefs.markdown_workspace.theme, "night");
        assert_eq!(app.prefs.markdown_workspace.content_width, "adaptive");
        assert_eq!(app.prefs.markdown_workspace.active_doc_id, Some(9));
        assert_eq!(app.prefs.markdown_workspace.docs.len(), 2);
        assert_eq!(app.prefs.markdown_workspace.docs[0].mtime_ms, Some(42));
    }

    #[test]
    fn markdown_autosave_clean_check_advances_throttle_without_scanning() {
        let (mut app, _dir) = markdown_app();
        app.open_tool("markdown_editor");
        {
            let state = app.tool_state("markdown_editor");
            state.markdown_last_persist = Some(
                std::time::Instant::now()
                    .checked_sub(std::time::Duration::from_secs(1))
                    .expect("instant in the past"),
            );
            state.markdown_persist_fingerprint = markdown_fingerprint(state);
        }
        assert!(!poll_markdown_autosave(&mut app));
        let last = app
            .tool_state("markdown_editor")
            .markdown_last_persist
            .expect("clean check should advance throttle");
        assert!(last.elapsed() < std::time::Duration::from_secs(1));
        // 窗口内再次轮询直接返回。
        assert!(!poll_markdown_autosave(&mut app));
    }

    #[test]
    fn markdown_content_width_toggles_and_persists() {
        let (mut app, _dir) = markdown_app();
        app.open_tool("markdown_editor");
        assert!(app.tool_state("markdown_editor").markdown_narrow);
        toggle_markdown_content_width(&mut app);
        assert!(!app.tool_state("markdown_editor").markdown_narrow);
        assert_eq!(app.prefs.markdown_workspace.content_width, "adaptive");
        toggle_markdown_content_width(&mut app);
        assert!(app.tool_state("markdown_editor").markdown_narrow);
        assert_eq!(app.prefs.markdown_workspace.content_width, "narrow");
    }

    #[test]
    fn markdown_image_path_resolves_local_only() {
        let base = Path::new("docs/assets");
        assert_eq!(
            markdown_image_path("img/a.png", Some(base)),
            Some(PathBuf::from("docs/assets/img/a.png"))
        );
        assert_eq!(
            markdown_image_path("a%20b.png", Some(base)),
            Some(PathBuf::from("docs/assets/a b.png"))
        );
        assert_eq!(markdown_image_path("img/a.png", None), None);
        assert_eq!(
            markdown_image_path("https://example.com/a.png", Some(base)),
            None
        );
        assert_eq!(
            markdown_image_path("http://example.com/a.png", Some(base)),
            None
        );
        assert_eq!(
            markdown_image_path("//cdn.example.com/a.png", Some(base)),
            None
        );
        assert_eq!(
            markdown_image_path("data:image/png;base64,AAAA", Some(base)),
            None
        );
        assert!(
            markdown_image_path("mdasset:image-1.png", None)
                .is_some_and(|path| path.ends_with("markdown-assets/image-1.png"))
        );
        assert_eq!(markdown_image_path("mdasset:../evil.png", None), None);
        assert_eq!(markdown_image_path("mdasset:.hidden", None), None);
        let absolute = std::env::temp_dir().join("qraft-md-image.png");
        let absolute_text = absolute.to_string_lossy().into_owned();
        assert_eq!(
            markdown_image_path(&absolute_text, None),
            Some(absolute.clone())
        );
        let file_url = format!("file://{}", absolute_text.replace('\\', "/"));
        assert_eq!(markdown_image_path(&file_url, None), Some(absolute));
    }

    #[test]
    fn markdown_html_fragment_drops_scripts() {
        let html = markdown_html_fragment("# T\n\n<script>alert(1)</script>\n<b>bold</b>\n");
        assert!(!html.contains("<script"));
        assert!(html.contains("bold"));
        assert_eq!(html_to_plain("<p>Hello <b>world</b></p>"), "Hello world");
    }

    #[test]
    fn pdf_search_hits_follow_pages_and_keep_cjk_boundaries() {
        let doc = pdf::PdfDoc {
            page_count: 2,
            info: pdf::PdfInfo::default(),
            pages: vec![
                Ok("第一页 Alpha beta".to_string()),
                Ok("gamma ALPHA 第二页".to_string()),
            ],
            page_sizes: vec![(595.0, 842.0); 2],
        };
        let hits = pdf_search_hits(&doc, "alpha");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].page, 0);
        assert!(hits[0].snippet.contains("Alpha"));
        assert_eq!(hits[1].page, 1);
        assert_eq!(pdf_search_hits(&doc, "   "), Vec::<PdfSearchHit>::new());
        assert_eq!(pdf_search_hits(&doc, "不存在"), Vec::<PdfSearchHit>::new());
    }

    #[test]
    fn pdf_zoom_step_clamps_to_25_percent_range() {
        let (mut app, _dir) = markdown_app();
        app.tool_state("pdf_editor").pdf_zoom = 1.0;
        step_pdf_zoom(&mut app, 0.25);
        assert!((app.tool_state("pdf_editor").pdf_zoom - 1.25).abs() < 0.01);
        app.tool_state("pdf_editor").pdf_zoom = 2.9;
        step_pdf_zoom(&mut app, 0.25);
        assert!((app.tool_state("pdf_editor").pdf_zoom - 3.0).abs() < 0.01);
        app.tool_state("pdf_editor").pdf_zoom = 0.6;
        step_pdf_zoom(&mut app, -0.5);
        assert!((app.tool_state("pdf_editor").pdf_zoom - 0.5).abs() < 0.01);
    }

    #[test]
    fn markdown_find_matches_step_replace_and_supports_regex_captures() {
        let (mut app, _dir) = markdown_app();
        app.open_tool("markdown_editor");
        {
            let state = app.tool_state("markdown_editor");
            state.input = TextEdit::new("alpha alpha\nBeta alpha");
            state.saved_text = state.input.text.clone();
            state.markdown_find.open = true;
            state.markdown_find.query = TextEdit::new("alpha");
            state.markdown_find.replace = TextEdit::new("X");
        }
        let ranges = markdown_find_matches(app.tool_state("markdown_editor")).expect("valid query");
        assert_eq!(ranges, vec![(0, 5), (6, 11), (17, 22)]);
        let ranges = ranges.as_slice();
        assert_eq!(next_match_index(ranges, None, 0, true), 0);
        assert_eq!(next_match_index(ranges, Some((0, 5)), 5, true), 1);
        assert_eq!(next_match_index(ranges, Some((0, 5)), 5, false), 2);
        assert_eq!(next_match_index(ranges, Some((17, 22)), 22, true), 0);

        markdown_find_step(&mut app, true);
        assert_eq!(app.tool_state("markdown_editor").input.selected(), "alpha");
        markdown_find_step(&mut app, true);
        assert_eq!(app.tool_state("markdown_editor").input.range(), (6, 11));
        assert_eq!(markdown_replace_current(&mut app), 1);
        assert_eq!(
            app.tool_state("markdown_editor").input.text,
            "alpha X\nBeta alpha"
        );

        {
            let state = app.tool_state("markdown_editor");
            state.markdown_find.query = TextEdit::new(r"(\w+) (\w+)");
            state.markdown_find.replace = TextEdit::new("$2-$1");
            state.markdown_find.regex = true;
        }
        assert_eq!(markdown_replace_all(&mut app), 2);
        assert_eq!(
            app.tool_state("markdown_editor").input.text,
            "X-alpha\nalpha-Beta"
        );

        // 整词 + 区分大小写只命中完整单词。
        {
            let state = app.tool_state("markdown_editor");
            state.markdown_find.query = TextEdit::new("ALPHA");
            state.markdown_find.regex = false;
            state.markdown_find.whole_word = true;
            state.markdown_find.case_sensitive = true;
        }
        assert_eq!(
            markdown_find_matches(app.tool_state("markdown_editor")).expect("valid query"),
            Vec::<(usize, usize)>::new()
        );
        {
            let state = app.tool_state("markdown_editor");
            state.markdown_find.query = TextEdit::new("alpha");
            state.markdown_find.case_sensitive = false;
        }
        assert_eq!(
            markdown_find_matches(app.tool_state("markdown_editor"))
                .expect("valid query")
                .len(),
            2
        );
    }

    #[test]
    fn markdown_derived_cache_reuses_and_invalidates_on_revision() {
        let (mut app, _dir) = markdown_app();
        app.open_tool("markdown_editor");
        {
            let state = app.tool_state("markdown_editor");
            state.input = TextEdit::new("# Alpha\nbeta gamma\n");
            invalidate_markdown_derived(state);
        }
        let outline = markdown_outline_cached(app.tool_state("markdown_editor"));
        assert_eq!(outline.len(), 1);
        assert_eq!(outline[0].text, "Alpha");
        let stats = markdown_stats_cached(app.tool_state("markdown_editor"));
        assert_eq!(stats.words, 3);
        let key = app
            .tool_state("markdown_editor")
            .markdown_derived
            .borrow()
            .key;
        assert!(key.is_some());
        // 同修订重复读取保持同一缓存键。
        let _ = markdown_outline_cached(app.tool_state("markdown_editor"));
        assert_eq!(
            app.tool_state("markdown_editor")
                .markdown_derived
                .borrow()
                .key,
            key
        );
        // 同长度改写也必须因 TextEdit 修订号变化而刷新缓存。
        app.tool_state("markdown_editor")
            .input
            .replace_text_recorded("# Gamma\nbeta gamma\n");
        let outline = markdown_outline_cached(app.tool_state("markdown_editor"));
        assert_eq!(outline[0].text, "Gamma");
        assert_ne!(
            app.tool_state("markdown_editor")
                .markdown_derived
                .borrow()
                .key,
            key
        );
    }

    #[test]
    fn markdown_open_find_keeps_preview_and_switches_rich_to_split() {
        let (mut app, _dir) = markdown_app();
        app.open_tool("markdown_editor");
        set_markdown_view_mode(&mut app, MarkdownViewMode::Preview);
        open_markdown_find(&mut app);
        let state = app.tool_state("markdown_editor");
        assert!(state.markdown_find.open);
        assert_eq!(state.markdown_view_mode, MarkdownViewMode::Preview);
        close_markdown_find(&mut app);
        assert!(!app.tool_state("markdown_editor").markdown_find.open);

        set_markdown_view_mode(&mut app, MarkdownViewMode::Rich);
        open_markdown_find(&mut app);
        let state = app.tool_state("markdown_editor");
        assert!(state.markdown_find.open);
        assert_eq!(state.markdown_view_mode, MarkdownViewMode::Split);
    }

    #[test]
    fn markdown_preview_find_highlights_render_matches_and_current() {
        let (mut app, _dir) = markdown_app();
        app.open_tool("markdown_editor");
        let state = app.tool_state("markdown_editor");
        state.markdown_find.open = true;
        state.markdown_find.query = TextEdit::new("alpha");
        state.input = TextEdit::new("# alpha beta\nalpha **alpha**\n");
        let (_, preview) =
            crate::logic::markdown_ext::preview_markdown(&state.input.text, Lang::default());
        let highlights = markdown_preview_find_highlights(state, &preview);
        assert_eq!(highlights.len(), 3, "三处 alpha 均应命中：{highlights:?}");
        assert!(highlights.iter().all(|(ranges, _)| !ranges.is_empty()));

        // 选中源码中的第二个命中后，预览高亮应标记对应项为当前命中。
        let state = app.tool_state("markdown_editor");
        let ranges = markdown_find_matches(state).expect("matches");
        let (start, end) = ranges[1];
        let state = app.tool_state("markdown_editor");
        state.input.set_selection(start, end);
        let highlights = markdown_preview_find_highlights(state, &preview);
        assert_eq!(highlights.iter().position(|(_, active)| *active), Some(1));

        // 正则与整词模式走预览源码正则高亮。
        let state = app.tool_state("markdown_editor");
        state.markdown_find.query = TextEdit::new("alph.");
        state.markdown_find.regex = true;
        state.markdown_find.whole_word = false;
        let state = app.tool_state("markdown_editor");
        state.input.set_selection(0, 0);
        let highlights = markdown_preview_find_highlights(state, &preview);
        assert_ne!(highlights.len(), 0);
    }

    fn markdown_linked_tab(app: &mut QraftApp, path: &Path, text: &str) {
        app.open_tool("markdown_editor");
        let mtime = file_mtime_ms(path);
        let state = app.tool_state("markdown_editor");
        state.markdown_tabs = vec![MarkdownTab {
            id: 1,
            title: "doc.md".to_string(),
            auto_title: None,
            pinned: false,
            path: Some(path.to_path_buf()),
            text: TextEdit::new(text),
            saved_text: text.to_string(),
            saved_mtime: mtime,
            encoding: "utf-8".to_string(),
        }];
        state.markdown_active_tab = 0;
        state.markdown_next_id = 2;
        state.input = TextEdit::new(text);
        state.saved_text = text.to_string();
        state.saved_mtime = mtime;
        state.file = Some(path.to_path_buf());
        state.markdown_mtime_checked = None;
    }

    #[test]
    fn markdown_external_poll_reload_and_keep_local() {
        let (mut app, dir) = markdown_app();
        let path = dir.path().join("external.md");
        std::fs::write(&path, "one").expect("write fixture");
        markdown_linked_tab(&mut app, &path, "one");

        std::fs::write(&path, "two").expect("external edit");
        assert!(poll_markdown_external(&mut app));
        assert!(
            app.tool_state("markdown_editor")
                .markdown_external
                .contains(&1)
        );
        assert!(markdown_reload_external(&mut app, 1));
        {
            let state = app.tool_state("markdown_editor");
            assert_eq!(state.input.text, "two");
            assert_eq!(state.saved_text, "two");
            assert!(state.markdown_external.is_empty());
            assert_eq!(state.markdown_tabs[0].saved_text, "two");
        }

        std::fs::write(&path, "three").expect("external edit 2");
        app.tool_state("markdown_editor").markdown_mtime_checked = None;
        assert!(poll_markdown_external(&mut app));
        app.tool_state("markdown_editor").input = TextEdit::new("local edit");
        markdown_keep_local(&mut app, 1);
        let state = app.tool_state("markdown_editor");
        assert!(state.markdown_external.is_empty());
        assert_eq!(state.input.text, "local edit");
        assert_eq!(state.saved_mtime, file_mtime_ms(&path));
        assert_ne!(state.input.text, state.saved_text);
    }

    #[test]
    fn markdown_save_conflict_overwrites_or_reloads() {
        let (mut app, dir) = markdown_app();
        let path = dir.path().join("conflict.md");
        std::fs::write(&path, "base").expect("write fixture");
        markdown_linked_tab(&mut app, &path, "base");
        std::fs::write(&path, "disk edit").expect("external edit");
        {
            let state = app.tool_state("markdown_editor");
            state.input = TextEdit::new("local edit");
            state.markdown_tabs[0].text = TextEdit::new("local edit");
            state.saved_mtime = Some(0);
            state.markdown_tabs[0].saved_mtime = Some(0);
        }
        let mut tx = Tx::default();
        save_markdown(&mut app, &mut tx, false);
        assert_eq!(app.tool_state("markdown_editor").markdown_conflict, Some(1));
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "disk edit");

        markdown_overwrite_conflict(&mut app, &mut tx);
        assert_eq!(app.tool_state("markdown_editor").markdown_conflict, None);
        assert_eq!(std::fs::read_to_string(&path).expect("read"), "local edit");

        // 再次外部改写后触发冲突，选择重新载入会用磁盘内容替换内存草稿。
        std::fs::write(&path, "disk again").expect("external edit 2");
        {
            let state = app.tool_state("markdown_editor");
            state.input = TextEdit::new("local again");
            state.saved_mtime = Some(0);
            state.markdown_tabs[0].saved_mtime = Some(0);
        }
        save_markdown(&mut app, &mut tx, false);
        assert_eq!(app.tool_state("markdown_editor").markdown_conflict, Some(1));
        assert!(markdown_reload_external(&mut app, 1));
        let state = app.tool_state("markdown_editor");
        assert_eq!(state.markdown_conflict, None);
        assert_eq!(state.input.text, "disk again");
    }

    #[test]
    fn markdown_preserves_legacy_encodings_and_handles_utf16_bom() {
        use qraft_runtime::media::text_encoding::{decode_text, encode_text};
        let (mut app, dir) = markdown_app();
        let path = dir.path().join("legacy.md");
        let text = "# 中文标题\n\n正文\n";
        let bytes = encode_text(text, "gb18030").expect("encode gb18030");
        std::fs::write(&path, &bytes).expect("write gb18030 fixture");
        open_markdown(&mut app, path.clone());
        {
            let state = app.tool_state("markdown_editor");
            let tab = state
                .markdown_tabs
                .iter()
                .find(|tab| tab.path.as_deref() == Some(path.as_path()))
                .expect("gb18030 tab");
            assert_eq!(tab.encoding, "gb18030");
            assert_eq!(tab.text.text, text);
            assert_eq!(state.input.text, text);
        }
        let next = "# 中文标题\n\n修改后的正文\n";
        {
            let state = app.tool_state("markdown_editor");
            state.input = TextEdit::new(next);
            let index = state
                .markdown_tabs
                .iter()
                .position(|tab| tab.path.as_deref() == Some(path.as_path()))
                .expect("active gb18030 tab");
            state.markdown_tabs[index].text = TextEdit::new(next);
            state.markdown_active_tab = index;
        }
        let mut tx = Tx::default();
        save_markdown(&mut app, &mut tx, false);
        let saved = std::fs::read(&path).expect("read saved");
        assert_eq!(
            saved,
            encode_text(next, "gb18030").expect("expected encoding")
        );
        assert_eq!(decode_text(&saved, "gb18030"), next);

        let utf16_path = dir.path().join("utf16.md");
        let utf16_bytes = encode_text("hello 世界\n", "utf-16le").expect("encode utf16");
        std::fs::write(&utf16_path, &utf16_bytes).expect("write utf16 fixture");
        open_markdown(&mut app, utf16_path.clone());
        let state = app.tool_state("markdown_editor");
        let tab = state
            .markdown_tabs
            .iter()
            .find(|tab| tab.path.as_deref() == Some(utf16_path.as_path()))
            .expect("utf16 tab");
        assert_eq!(tab.encoding, "utf-16le");
        assert_eq!(tab.text.text, "hello 世界\n");

        let binary_path = dir.path().join("binary.md");
        std::fs::write(&binary_path, [0_u8, 1, 2, 0, 255]).expect("write binary");
        open_markdown(&mut app, binary_path.clone());
        assert!(
            !app.tool_state("markdown_editor")
                .markdown_tabs
                .iter()
                .any(|tab| tab.path.as_deref() == Some(binary_path.as_path())),
            "non-UTF-16 binary file must be rejected"
        );
    }
}
