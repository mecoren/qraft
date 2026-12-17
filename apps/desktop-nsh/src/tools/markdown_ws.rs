//! Markdown 工作区：多文档标签、源码 / 分屏 / 预览、大纲联动、5 套排版主题、
//! Mermaid 围栏原生 SVG、KaTeX 公式（nsh-base `math`）、HTML / Markdown 导出与
//! 与 GPUI 同 key 的 `tool_prefs` 持久化。

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use nsh_base::editor::{Editor, EditorApi, EditorSelection, editor};
use nsh_base::text_view::TextViewClasses;
use nsh_base::{h_resizable, resizable_panel};
use nsh_core::element::Rgba;
use nsh_core::{
    element::{FileDropEvent, Interactive, component_ref},
    geometry::{Points, px},
    prelude::*,
};
use serde::{Deserialize, Serialize};

use crate::catalog;
use crate::files;
use crate::i18n::{self, Lang, tr};
use crate::state::{self, ToastKind};
use crate::theme::{self, Theme};
use crate::tokens;
use crate::tools::ui as tool_ui;

const DOCS_PREF_KEY: &str = "markdown_preview_docs_v1";
const UI_PREF_KEY: &str = "markdown_editor_ui_v1";
const MAX_MARKDOWN_BYTES: u64 = 20 * 1024 * 1024;
const OUTLINE_WIDTH_DEFAULT: f32 = 220.0;
const OUTLINE_WIDTH_MIN: f32 = 160.0;
const OUTLINE_WIDTH_MAX: f32 = 420.0;
const FONT_DEFAULT: f32 = 13.0;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static PERSIST_DIRTY: AtomicBool = AtomicBool::new(false);

fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

/// 主区视图模式：分屏（默认）/ 仅源码 / 仅预览。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    Split,
    Source,
    Preview,
}

impl ViewMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Split => "split",
            Self::Source => "source",
            Self::Preview => "preview",
        }
    }

    fn parse(value: &str) -> Self {
        match value {
            "source" => Self::Source,
            "preview" => Self::Preview,
            _ => Self::Split,
        }
    }
}

/// 预览排版主题（与 Tauri / GPUI 同一组 id）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewTheme {
    Qraft,
    Github,
    Newsprint,
    Pixyll,
    Night,
}

impl PreviewTheme {
    const ALL: [Self; 5] = [
        Self::Qraft,
        Self::Github,
        Self::Newsprint,
        Self::Pixyll,
        Self::Night,
    ];

    fn as_str(self) -> &'static str {
        match self {
            Self::Qraft => "qraft",
            Self::Github => "github",
            Self::Newsprint => "newsprint",
            Self::Pixyll => "pixyll",
            Self::Night => "night",
        }
    }

    fn parse(value: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|theme| theme.as_str() == value)
            .unwrap_or(Self::Qraft)
    }

    const fn label_zh(self) -> &'static str {
        match self {
            Self::Qraft => "Qraft",
            Self::Github => "GitHub",
            Self::Newsprint => "报刊",
            Self::Pixyll => "Pixyll",
            Self::Night => "夜间",
        }
    }

    const fn label_en(self) -> &'static str {
        match self {
            Self::Qraft => "Qraft",
            Self::Github => "GitHub",
            Self::Newsprint => "Newsprint",
            Self::Pixyll => "Pixyll",
            Self::Night => "Night",
        }
    }

    fn label(self) -> &'static str {
        i18n::pick(self.label_zh(), self.label_en())
    }
}

/// 大纲条目：标题级别、文本与源码行号（0 基）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OutlineItem {
    pub level: u8,
    pub text: String,
    pub line: u32,
}

/// Markdown 文档标签。
#[derive(Clone, Debug, PartialEq)]
pub struct MdDoc {
    pub id: u64,
    pub title: String,
    pub auto_title: Option<String>,
    pub pinned: bool,
    pub content: String,
    pub saved_content: Option<String>,
    pub path: Option<String>,
    pub mtime_ms: Option<u64>,
}

impl MdDoc {
    fn dirty(&self) -> bool {
        self.saved_content
            .as_deref()
            .is_some_and(|saved| saved != self.content)
    }
}

/// Markdown 工作区状态。
#[derive(Clone, Debug, PartialEq)]
pub struct MdWorkspace {
    pub docs: Vec<MdDoc>,
    pub active: Option<u64>,
    pub mode: ViewMode,
    pub theme: PreviewTheme,
    pub outline_open: bool,
    pub outline_list_open: bool,
    pub outline_width: f32,
    pub close_confirm: Option<u64>,
    pub rename: Option<(u64, String)>,
    pub cursor_line: u32,
    pub cursor_col: u32,
    pub selection_chars: usize,
    pub hydrated: bool,
}

impl Default for MdWorkspace {
    fn default() -> Self {
        Self {
            docs: Vec::new(),
            active: None,
            mode: ViewMode::Split,
            theme: PreviewTheme::Qraft,
            outline_open: true,
            outline_list_open: true,
            outline_width: OUTLINE_WIDTH_DEFAULT,
            close_confirm: None,
            rename: None,
            cursor_line: 0,
            cursor_col: 0,
            selection_chars: 0,
            hydrated: false,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PersistedDoc {
    #[serde(default)]
    id: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    auto_title: Option<String>,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    encoding: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    mtime_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    saved_content: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct PersistedDocs {
    #[serde(default)]
    docs: Vec<PersistedDoc>,
    #[serde(default)]
    active_doc_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedUi {
    #[serde(default = "default_outline_width", rename = "outlineWidth")]
    width: f32,
    #[serde(default = "default_true", rename = "outlineOpen")]
    open: bool,
    #[serde(default = "default_true", rename = "outlineListOpen")]
    list_open: bool,
}

impl Default for PersistedUi {
    fn default() -> Self {
        Self {
            width: OUTLINE_WIDTH_DEFAULT,
            open: true,
            list_open: true,
        }
    }
}

const fn default_outline_width() -> f32 {
    OUTLINE_WIDTH_DEFAULT
}

const fn default_true() -> bool {
    true
}

fn signal() -> Signal<MdWorkspace> {
    global::<MdWorkspace>()
}

/// 当前工作区快照（读取即订阅）。
pub fn state() -> MdWorkspace {
    signal().with(Clone::clone)
}

fn update(f: impl FnOnce(&mut MdWorkspace)) {
    let mut next = state();
    f(&mut next);
    signal().set(next);
}

fn clamp_outline_width(width: f32) -> f32 {
    if width.is_finite() {
        width.clamp(OUTLINE_WIDTH_MIN, OUTLINE_WIDTH_MAX)
    } else {
        OUTLINE_WIDTH_DEFAULT
    }
}

fn touch_docs() {
    PERSIST_DIRTY.store(true, Ordering::Relaxed);
}

fn persist_ui_now() {
    let ws = state();
    state::save_tool_pref(
        UI_PREF_KEY,
        &PersistedUi {
            width: clamp_outline_width(ws.outline_width),
            open: ws.outline_open,
            list_open: ws.outline_list_open,
        },
    );
}

fn persist_docs_now() {
    let ws = state();
    let docs = ws
        .docs
        .iter()
        .map(|doc| PersistedDoc {
            id: doc.id.to_string(),
            title: doc.title.clone(),
            auto_title: doc.auto_title.clone(),
            pinned: doc.pinned,
            content: doc.content.clone(),
            path: doc.path.clone(),
            encoding: Some("utf-8".to_owned()),
            mtime_ms: doc.mtime_ms,
            saved_content: doc.saved_content.clone(),
        })
        .collect();
    let pref = PersistedDocs {
        docs,
        active_doc_id: ws.active.map(|id| id.to_string()),
    };
    state::save_tool_pref(DOCS_PREF_KEY, &pref);
}

fn flush_persist() {
    if PERSIST_DIRTY.swap(false, Ordering::Relaxed) {
        persist_docs_now();
    }
}

fn sample_doc(id: u64, lang: Lang) -> MdDoc {
    let (title, content) = match lang {
        Lang::EnUs => (
            "Welcome.md",
            "# Qraft Markdown\n\nA **local-first** Markdown workspace built on NSH 0.10.\n\n## Features\n\n- Multi-document tabs with outline\n- Source / split / preview modes\n- Five typography themes\n- Native KaTeX math: $E = mc^2$\n\n> Tip: drop a `.md` file anywhere into the window to open it.\n\n```rust\nfn main() {\n    println!(\"Hello, Qraft\");\n}\n```\n\n| Feature | Status |\n| --- | --- |\n| Preview | Ready |\n| Export | HTML / MD |\n",
        ),
        Lang::ZhCn => (
            "欢迎.md",
            "# Qraft Markdown\n\n基于 NSH 0.10 的**本地优先** Markdown 工作区。\n\n## 功能\n\n- 多文档标签与大纲联动\n- 源码 / 分屏 / 预览三种视图\n- 5 套排版主题\n- 原生 KaTeX 公式：$E = mc^2$\n\n> 提示：把 `.md` 文件拖进窗口即可打开。\n\n```rust\nfn main() {\n    println!(\"Hello, Qraft\");\n}\n```\n\n| 功能 | 状态 |\n| --- | --- |\n| 预览 | 就绪 |\n| 导出 | HTML / MD |\n",
        ),
    };
    MdDoc {
        id,
        title: title.to_owned(),
        auto_title: Some(title.to_owned()),
        pinned: false,
        content: content.to_owned(),
        saved_content: Some(content.to_owned()),
        path: None,
        mtime_ms: None,
    }
}

fn ensure_init() {
    static TIMER: Once = Once::new();
    TIMER.call_once(|| {
        nsh_core::element::set_interval(Duration::from_millis(800), flush_persist);
    });
    if state().hydrated {
        return;
    }
    let docs_pref: Option<PersistedDocs> = state::load_tool_pref(DOCS_PREF_KEY);
    let ui_pref: Option<PersistedUi> = state::load_tool_pref(UI_PREF_KEY);
    update(|ws| {
        ws.hydrated = true;
        if let Some(ui) = ui_pref {
            ws.outline_width = clamp_outline_width(ui.width);
            ws.outline_open = ui.open;
            ws.outline_list_open = ui.list_open;
        }
        if let Some(pref) = docs_pref {
            ws.docs = pref
                .docs
                .into_iter()
                .map(|doc| MdDoc {
                    id: doc.id.parse::<u64>().unwrap_or_else(|_| next_id()),
                    title: doc.title,
                    auto_title: doc.auto_title,
                    pinned: doc.pinned,
                    content: doc.content,
                    saved_content: doc.saved_content,
                    path: doc.path,
                    mtime_ms: doc.mtime_ms,
                })
                .collect();
            ws.active = pref
                .active_doc_id
                .and_then(|id| id.parse::<u64>().ok())
                .filter(|id| ws.docs.iter().any(|doc| doc.id == *id))
                .or_else(|| ws.docs.first().map(|doc| doc.id));
        }
        if ws.docs.is_empty() {
            let id = next_id();
            ws.docs.push(sample_doc(id, i18n::current()));
            ws.active = Some(id);
        }
    });
}

/// 打开本地 Markdown 文件（已打开则激活）。
pub fn open_path(path: PathBuf) {
    match files::read_text(&path, MAX_MARKDOWN_BYTES) {
        Ok(content) => {
            let path_text = path.display().to_string();
            let existing = state()
                .docs
                .iter()
                .find(|doc| doc.path.as_deref() == Some(path_text.as_str()))
                .map(|doc| doc.id);
            if let Some(id) = existing {
                update(|ws| {
                    ws.active = Some(id);
                    ws.close_confirm = None;
                });
                return;
            }
            let id = next_id();
            let title = files::file_title(&path);
            let mtime = std::fs::metadata(&path)
                .ok()
                .and_then(|meta| meta.modified().ok())
                .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|duration| u64::try_from(duration.as_millis()).unwrap_or(0));
            update(|ws| {
                ws.docs.push(MdDoc {
                    id,
                    title,
                    auto_title: None,
                    pinned: false,
                    saved_content: Some(content.clone()),
                    content,
                    path: Some(path_text),
                    mtime_ms: mtime,
                });
                ws.active = Some(id);
                ws.close_confirm = None;
            });
            touch_docs();
            persist_docs_now();
        }
        Err(error) => state::toast(ToastKind::Error, error),
    }
}

fn active_doc() -> Option<MdDoc> {
    let ws = state();
    let active = ws.active?;
    ws.docs.iter().find(|doc| doc.id == active).cloned()
}

fn active_content() -> String {
    active_doc().map_or_else(String::new, |doc| doc.content)
}

fn set_active_content(text: String) {
    let ws = state();
    if ws
        .active
        .and_then(|id| ws.docs.iter().find(|doc| doc.id == id))
        .is_some_and(|doc| doc.content == text)
    {
        return;
    }
    update(|ws| {
        if let Some(id) = ws.active
            && let Some(doc) = ws.docs.iter_mut().find(|doc| doc.id == id)
        {
            doc.content = text;
        }
    });
    touch_docs();
}

/// 新建空白标签。
pub fn new_tab() {
    let id = next_id();
    let title = i18n::tr("未命名.md").to_owned();
    update(|ws| {
        ws.docs.push(MdDoc {
            id,
            title: title.clone(),
            auto_title: Some(title),
            pinned: false,
            content: String::new(),
            saved_content: Some(String::new()),
            path: None,
            mtime_ms: None,
        });
        ws.active = Some(id);
        ws.close_confirm = None;
    });
    touch_docs();
    persist_docs_now();
}

/// 切换标签。
pub fn select_tab(id: u64) {
    update(|ws| {
        if ws.docs.iter().any(|doc| doc.id == id) {
            ws.active = Some(id);
            ws.close_confirm = None;
        }
    });
}

/// 请求关闭：脏文档进入确认条。
pub fn request_close(id: u64) {
    let dirty = state()
        .docs
        .iter()
        .find(|doc| doc.id == id)
        .is_some_and(MdDoc::dirty);
    if dirty {
        update(|ws| ws.close_confirm = Some(id));
    } else {
        close_now(id);
    }
}

/// 立即关闭标签；空工作区自动补一份示例草稿。
pub fn close_now(id: u64) {
    update(|ws| {
        ws.docs.retain(|doc| doc.id != id);
        ws.close_confirm = None;
        if ws.docs.is_empty() {
            let new_id = next_id();
            ws.docs.push(sample_doc(new_id, i18n::current()));
            ws.active = Some(new_id);
        } else if ws.active == Some(id) {
            ws.active = ws.docs.last().map(|doc| doc.id);
        }
    });
    touch_docs();
    persist_docs_now();
}

fn save_dialog_name(doc: &MdDoc) -> String {
    if doc.title.ends_with(".md") || doc.title.ends_with(".markdown") {
        doc.title.clone()
    } else {
        format!("{}.md", doc.title)
    }
}

/// 保存当前标签；无路径时另存为。
pub fn save_active() {
    let Some(doc) = active_doc() else {
        return;
    };
    if let Some(path) = doc.path.as_deref().map(PathBuf::from) {
        save_to(doc.id, path);
    } else {
        save_as(doc.id);
    }
}

/// 另存当前标签。
pub fn save_as(id: u64) {
    let Some(doc) = state().docs.into_iter().find(|doc| doc.id == id) else {
        return;
    };
    let name = save_dialog_name(&doc);
    let close_after = state().close_confirm == Some(id);
    files::save_file(&name, "Markdown", &["md", "markdown"], move |path| {
        let path = files::ensure_extension(path, "md");
        if close_after {
            save_to_and_close(id, path);
        } else {
            save_to(id, path);
        }
    });
}

/// 保存指定标签到路径。
pub fn save_to(id: u64, path: PathBuf) {
    let Some(doc) = state().docs.into_iter().find(|doc| doc.id == id) else {
        return;
    };
    match files::write_bytes(&path, doc.content.as_bytes()) {
        Ok(()) => {
            let path_text = path.display().to_string();
            let title = files::file_title(&path);
            update(|ws| {
                if let Some(doc) = ws.docs.iter_mut().find(|doc| doc.id == id) {
                    doc.path = Some(path_text);
                    doc.title = title;
                    doc.saved_content = Some(doc.content.clone());
                }
            });
            state::toast(ToastKind::Success, tr("已保存"));
            touch_docs();
            persist_docs_now();
        }
        Err(error) => state::toast(ToastKind::Error, error),
    }
}

fn save_to_and_close(id: u64, path: PathBuf) {
    let Some(doc) = state().docs.into_iter().find(|doc| doc.id == id) else {
        return;
    };
    match files::write_bytes(&path, doc.content.as_bytes()) {
        Ok(()) => {
            close_now(id);
            state::toast(ToastKind::Success, tr("已保存"));
        }
        Err(error) => state::toast(ToastKind::Error, error),
    }
}

/// 提取标题大纲（跳过围栏代码块；ATX 标题 `#`..`######`）。
pub fn outline_items(source: &str) -> Vec<OutlineItem> {
    let mut items = Vec::new();
    let mut fence: Option<(char, usize)> = None;
    for (index, line) in source.lines().enumerate() {
        let trimmed = line.trim_start();
        let indent = line.len() - trimmed.len();
        let fence_char = trimmed.chars().next().filter(|ch| *ch == '`' || *ch == '~');
        if let Some(ch) = fence_char {
            let count = trimmed.chars().take_while(|c| *c == ch).count();
            if count >= 3 {
                match fence {
                    Some((open, open_count)) if open == ch && count >= open_count => fence = None,
                    None => fence = Some((ch, count)),
                    _ => {}
                }
                continue;
            }
        }
        if fence.is_some() || indent > 3 {
            continue;
        }
        let hashes = trimmed.chars().take_while(|ch| *ch == '#').count();
        if !(1..=6).contains(&hashes) {
            continue;
        }
        let rest = &trimmed[hashes..];
        if !rest.is_empty() && !rest.starts_with(' ') && !rest.starts_with('\t') {
            continue;
        }
        let text = rest.trim().trim_end_matches('#').trim();
        if text.is_empty() {
            continue;
        }
        let Ok(line_number) = u32::try_from(index) else {
            continue;
        };
        items.push(OutlineItem {
            level: u8::try_from(hashes).unwrap_or(1),
            text: text.to_owned(),
            line: line_number,
        });
    }
    items
}

/// (字符数, 词数, 行数, 阅读分钟)。
pub fn document_stats(source: &str) -> (usize, usize, usize, usize) {
    let chars = source.chars().count();
    let mut words = 0_usize;
    let mut cjk = 0_usize;
    let mut in_word = false;
    for ch in source.chars() {
        let is_cjk = matches!(
            ch as u32,
            0x4E00..=0x9FFF | 0x3400..=0x4DBF | 0x3040..=0x30FF | 0xAC00..=0xD7AF
        );
        if is_cjk {
            cjk += 1;
            in_word = false;
        } else if ch.is_alphanumeric() || ch == '_' {
            if !in_word {
                words += 1;
                in_word = true;
            }
        } else {
            in_word = false;
        }
    }
    let total_words = words + cjk;
    let minutes = total_words.div_ceil(200).max(1);
    (chars, total_words, source.lines().count(), minutes)
}

/* ------------------------------- Mermaid 预处理 ------------------------------- */

thread_local! {
    static MERMAID_CACHE: RefCell<HashMap<(u64, bool), String>> = RefCell::new(HashMap::new());
}

fn hash_str(source: &str) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in source.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

fn svg_data_uri(svg: &str) -> String {
    let mut uri = String::with_capacity(svg.len() + 24);
    uri.push_str("data:image/svg+xml,");
    for byte in svg.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            uri.push(char::from(byte));
        } else {
            uri.push_str(&format!("%{byte:02X}"));
        }
    }
    uri
}

/// 把 ` ```mermaid ` 围栏替换为内联 SVG 图片（markdown image data URI）。
pub fn preview_markdown(source: &str, dark: bool) -> String {
    if !source.contains("```mermaid") && !source.contains("~~~mermaid") {
        return source.to_owned();
    }
    let key = (hash_str(source), dark);
    if let Some(cached) = MERMAID_CACHE.with(|cache| cache.borrow().get(&key).cloned()) {
        return cached;
    }
    let mut out = String::with_capacity(source.len());
    let mut lines = source.lines().peekable();
    while let Some(line) = lines.next() {
        let trimmed = line.trim_start();
        let marker = if trimmed.starts_with("```mermaid") {
            Some("```")
        } else if trimmed.starts_with("~~~mermaid") {
            Some("~~~")
        } else {
            None
        };
        let Some(marker) = marker else {
            out.push_str(line);
            out.push('\n');
            continue;
        };
        let mut body = String::new();
        let mut closed = false;
        for next in lines.by_ref() {
            if next.trim_start().starts_with(marker) {
                closed = true;
                break;
            }
            body.push_str(next);
            body.push('\n');
        }
        let svg = if closed {
            let theme = if dark {
                mermaid_svg::Theme::dark()
            } else {
                mermaid_svg::Theme::default()
            };
            mermaid_svg::render_with(&body, &theme).ok()
        } else {
            None
        };
        if let Some(svg) = svg {
            out.push_str("![mermaid](");
            out.push_str(&svg_data_uri(&svg));
            out.push_str(")\n");
        } else {
            out.push_str(line);
            out.push('\n');
            out.push_str(&body);
            if closed {
                out.push_str(marker);
                out.push('\n');
            }
        }
    }
    MERMAID_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() > 16 {
            cache.clear();
        }
        cache.insert(key, out.clone());
    });
    out
}

/* ------------------------------- 导出 / 复制 ------------------------------- */

fn html_document(doc: &MdDoc) -> String {
    let blocks = crate::logic::markdown::parse_markdown(&doc.content);
    crate::logic::markdown::to_html_document(&doc.title, &blocks)
}

fn copy_html() {
    let Some(doc) = active_doc() else {
        return;
    };
    let html = html_document(&doc);
    drop(nsh_core::element::set_clipboard_text(html));
    state::toast(ToastKind::Success, tr("已复制 HTML"));
}

fn export_html() {
    let Some(doc) = active_doc() else {
        return;
    };
    let html = html_document(&doc);
    files::save_file(
        &format!("{}.html", doc.title),
        "HTML",
        &["html"],
        move |path| {
            let path = files::ensure_extension(path, "html");
            match files::write_bytes(&path, html.as_bytes()) {
                Ok(()) => state::toast(ToastKind::Success, tr("已导出 HTML")),
                Err(error) => state::toast(ToastKind::Error, error),
            }
        },
    );
}

fn export_markdown() {
    let Some(doc) = active_doc() else {
        return;
    };
    let content = doc.content.clone();
    files::save_file(
        &save_dialog_name(&doc),
        "Markdown",
        &["md", "markdown"],
        move |path| {
            let path = files::ensure_extension(path, "md");
            match files::write_bytes(&path, content.as_bytes()) {
                Ok(()) => state::toast(ToastKind::Success, tr("已导出 Markdown")),
                Err(error) => state::toast(ToastKind::Error, error),
            }
        },
    );
}

/* ------------------------------- 主题色 ------------------------------- */

#[derive(Clone, Copy)]
struct PreviewPalette {
    background: Rgba,
    foreground: Rgba,
    muted: Rgba,
    border: Rgba,
    surface: Rgba,
    primary: Rgba,
}

fn rgba(hex: u32) -> Rgba {
    Rgba {
        r: f32::from((hex >> 16) as u8) / 255.0,
        g: f32::from((hex >> 8) as u8) / 255.0,
        b: f32::from((hex & 0xff) as u8) / 255.0,
        a: 1.0,
    }
}

fn hex_of(color: Rgba) -> String {
    let to_byte = |value: f32| -> u8 { (value.clamp(0.0, 1.0) * 255.0).round() as u8 };
    format!(
        "#{:02X}{:02X}{:02X}",
        to_byte(color.r),
        to_byte(color.g),
        to_byte(color.b)
    )
}

fn preview_palette(theme: PreviewTheme, t: &Theme) -> PreviewPalette {
    match theme {
        PreviewTheme::Qraft => PreviewPalette {
            background: t.background,
            foreground: t.foreground,
            muted: t.muted_foreground,
            border: t.border,
            surface: t.muted,
            primary: t.primary,
        },
        PreviewTheme::Github => PreviewPalette {
            background: rgba(0x00FF_FFFF),
            foreground: rgba(0x001F_2328),
            muted: rgba(0x0065_6D76),
            border: rgba(0x00D0_D7DE),
            surface: rgba(0x00F6_F8FA),
            primary: rgba(0x0009_69DA),
        },
        PreviewTheme::Newsprint => PreviewPalette {
            background: rgba(0x00F5_F2E8),
            foreground: rgba(0x001B_1B1B),
            muted: rgba(0x005B_5B5B),
            border: rgba(0x00D8_D0BD),
            surface: rgba(0x00EC_E7D8),
            primary: rgba(0x008B_3A1A),
        },
        PreviewTheme::Pixyll => PreviewPalette {
            background: rgba(0x00FF_FFFF),
            foreground: rgba(0x0033_3333),
            muted: rgba(0x0077_7777),
            border: rgba(0x00EE_EEEE),
            surface: rgba(0x00F7_F7F7),
            primary: rgba(0x0000_88CC),
        },
        PreviewTheme::Night => PreviewPalette {
            background: rgba(0x0016_181D),
            foreground: rgba(0x00E6_E6E6),
            muted: rgba(0x009A_A0A6),
            border: rgba(0x002C_313A),
            surface: rgba(0x0023_2730),
            primary: rgba(0x007A_A2F7),
        },
    }
}

/* ------------------------------- 渲染 ------------------------------- */

/// 渲染 Markdown 工作区。
pub fn render(entry: &'static catalog::Entry) -> AnyElement {
    ensure_init();
    let t = theme::theme();
    let ws = state();
    let doc = active_doc().unwrap_or_else(|| sample_doc(0, i18n::current()));
    let ed = component_ref::<Editor>();

    let tabs: Vec<tool_ui::TabItem> = ws
        .docs
        .iter()
        .map(|doc| tool_ui::TabItem {
            id: doc.id,
            title: doc.title.clone(),
            dirty: doc.dirty(),
        })
        .collect();
    let active_id = ws.active.unwrap_or(0);
    let select_tab = Rc::new(select_tab);
    let close_tab = Rc::new(request_close);
    let tab_strip = tool_ui::tab_strip(&tabs, active_id, select_tab, Some(close_tab), &t);

    let mode_options = [
        ("source", tr("源码")),
        ("split", tr("分屏")),
        ("preview", tr("预览")),
    ];
    let mut toolbar = tool_ui::toolbar()
        .child(tool_ui::action_button(tr("新建"), Some("file-plus"), &t).on_press(new_tab))
        .child(
            tool_ui::action_button(tr("打开"), Some("folder-open"), &t).on_press(|| {
                files::choose_files(
                    "打开文件",
                    "Markdown",
                    &["md", "markdown"],
                    true,
                    |paths| {
                        for path in paths {
                            open_path(path);
                        }
                    },
                );
            }),
        )
        .child(tool_ui::action_button(tr("保存"), Some("save"), &t).on_press(save_active))
        .child(tool_ui::action_button(tr("另存为"), None, &t).on_press(|| {
            if let Some(doc) = active_doc() {
                save_as(doc.id);
            }
        }))
        .child(tool_ui::action_button(tr("重命名"), None, &t).on_press(|| {
            if let Some(doc) = active_doc() {
                update(|ws| ws.rename = Some((doc.id, doc.title.clone())));
            }
        }))
        .child(crate::ui::kit::segmented(
            &mode_options,
            ws.mode.as_str(),
            |value| {
                let mode = ViewMode::parse(value);
                update(|ws| ws.mode = mode);
                persist_ui_now();
            },
        ))
        .child(
            tool_ui::action_button(
                if ws.outline_open {
                    tr("隐藏大纲")
                } else {
                    tr("显示大纲")
                },
                None,
                &t,
            )
            .on_press(|| {
                update(|ws| ws.outline_open = !ws.outline_open);
                persist_ui_now();
            }),
        )
        .child(view().flex_1());
    for theme in PreviewTheme::ALL {
        let active = theme == ws.theme;
        let label = theme.label().to_owned();
        let hover = t.muted;
        let bg = if active {
            t.card
        } else {
            crate::ui::kit::transparent()
        };
        let fg = if active {
            t.primary
        } else {
            t.muted_foreground
        };
        let border = if active {
            t.primary
        } else {
            crate::ui::kit::transparent()
        };
        toolbar = toolbar.child(
            nsh_base::button()
                .h(px(26.))
                .px(px(7.))
                .flex()
                .items_center()
                .rounded(px(tokens::RADIUS_SM))
                .border_1()
                .border_color(border)
                .bg(bg)
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(fg)
                .hover(move |s| s.bg(hover))
                .on_press(move || {
                    update(|ws| ws.theme = theme);
                    persist_ui_now();
                })
                .child(text(label)),
        );
    }

    let dark_preview = match ws.theme {
        PreviewTheme::Night => true,
        PreviewTheme::Github | PreviewTheme::Newsprint | PreviewTheme::Pixyll => false,
        PreviewTheme::Qraft => t.dark,
    };
    let palette = preview_palette(ws.theme, &t);
    let fg_class = format!("text-[{}]", hex_of(palette.foreground));
    let muted_class = format!("text-[{}]", hex_of(palette.muted));
    let primary_class = format!("text-[{}]", hex_of(palette.primary));
    let panel_class = format!("bg-[{}]", hex_of(palette.surface));
    let classes = TextViewClasses {
        root: Some(fg_class.clone().into()),
        code_block: Some(panel_class.clone().into()),
        code_block_code: Some(fg_class.clone().into()),
        blockquote: Some(muted_class.clone().into()),
        link: Some(primary_class.clone().into()),
        table: Some(format!("border-[{}]", hex_of(palette.border)).into()),
        ..Default::default()
    };

    let workspace_area: AnyElement = if ws.mode == ViewMode::Split {
        let source_w = ((state::content_width() - 520.0) / 2.0).max(200.0);
        h_resizable()
            .handle_class("w-[2px] bg-transparent")
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(
                resizable_panel()
                    .size(px(source_w))
                    .min_size(px(200.))
                    .child(source_view(&doc, &ed, &t)),
            )
            .child(resizable_panel().child(preview_view(&doc, &classes, palette, dark_preview, &t)))
            .into_element()
    } else if ws.mode == ViewMode::Source {
        source_view(&doc, &ed, &t)
    } else {
        preview_view(&doc, &classes, palette, dark_preview, &t)
    };

    let editor_area: AnyElement = if ws.outline_open {
        let outline_w = clamp_outline_width(ws.outline_width);
        h_resizable()
            .handle_class("w-[2px] bg-transparent")
            .on_resize(move |sizes: &Vec<Points>| {
                if let Some(first) = sizes.first() {
                    let width = clamp_outline_width(first.0);
                    if (width - state().outline_width).abs() > 1.0 {
                        update(|ws| ws.outline_width = width);
                        persist_ui_now();
                    }
                }
            })
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(
                resizable_panel()
                    .size(px(outline_w))
                    .min_size(px(OUTLINE_WIDTH_MIN))
                    .child(outline_panel(&doc, &t, &ed)),
            )
            .child(resizable_panel().child(workspace_area))
            .into_element()
    } else {
        workspace_area
    };

    let mut card = crate::ui::kit::card()
        .flex_1()
        .min_h(px(0.))
        .on_file_drop(move |event: &FileDropEvent| {
            if let Some(path) = files::dropped_paths(event).into_iter().next() {
                if files::tool_accepts_file("markdown_editor", &path) {
                    open_path(path);
                } else {
                    files::open_path(path);
                }
            }
        })
        .child(tool_ui::header(entry, &t, None))
        .child(tab_strip)
        .child(toolbar);

    if let Some((_, value)) = &ws.rename {
        let _ = value;
        card = card.child(rename_bar(&ws, &t));
    }
    if let Some(close_id) = ws.close_confirm {
        card = card.child(close_confirm_bar(close_id, &ws, &t));
    }

    let (chars, words, lines, minutes) = document_stats(&doc.content);
    let left = format!(
        "Ln {}.{} · {} {} · {} {} · {} {} · {} {}",
        ws.cursor_line + 1,
        ws.cursor_col + 1,
        words,
        if i18n::is_english() { "words" } else { "词" },
        chars,
        tr("字符"),
        lines,
        tr("行"),
        minutes,
        tr("分钟阅读")
    );
    let headings = outline_items(&doc.content).len();
    let saved = if doc.dirty() {
        tr("未保存").to_owned()
    } else {
        tr("已保存").to_owned()
    };
    let right = format!(
        "{} {} · {} · UTF-8 · {}",
        headings,
        tr("标题"),
        crate::tools::format_bytes(doc.content.len() as u64),
        saved
    );

    card.child(
        view()
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .flex()
            .child(editor_area),
    )
    .child(tool_ui::status_bar(left, right, &t))
    .into_element()
}

fn source_view(doc: &MdDoc, ed: &nsh_core::element::ComponentRef<Editor>, t: &Theme) -> AnyElement {
    let font_size = FONT_DEFAULT;
    let ed_bold = *ed;
    let ed_italic = *ed;
    let ed_code = *ed;
    let ed_quote = *ed;
    let panel = view()
        .flex_1()
        .min_h(px(0.))
        .min_w(px(0.))
        .h_full()
        .w_full()
        .flex()
        .flex_col()
        .border_r_1()
        .border_r_color(t.border)
        .child(
            view()
                .h(px(28.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_b_color(t.input)
                .px(px(tokens::SPACE_SM))
                .child(
                    text(tr("Markdown 源码"))
                        .text_size(px(tokens::FONT_CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.muted_foreground),
                )
                .child(
                    view()
                        .flex()
                        .items_center()
                        .gap(px(tokens::SPACE_XS))
                        .child(
                            tool_ui::action_button(tr("加粗"), None, t)
                                .h(px(22.))
                                .on_press(move || wrap_with(&ed_bold, "**", "**")),
                        )
                        .child(
                            tool_ui::action_button(tr("斜体"), None, t)
                                .h(px(22.))
                                .on_press(move || wrap_with(&ed_italic, "*", "*")),
                        )
                        .child(
                            tool_ui::action_button(tr("代码"), None, t)
                                .h(px(22.))
                                .on_press(move || wrap_with(&ed_code, "`", "`")),
                        )
                        .child(
                            tool_ui::action_button(tr("引用"), None, t)
                                .h(px(22.))
                                .on_press(move || insert_with(&ed_quote, "> ")),
                        ),
                ),
        )
        .child(
            view()
                .flex_1()
                .min_h(px(0.))
                .w_full()
                .test_id("markdown-source")
                .child(
                    editor()
                        .language(Some(SharedString::from("markdown")))
                        .value(move || SharedString::from(active_content()))
                        .font_size(Points(font_size))
                        .line_height(Points(font_size + 7.0))
                        .soft_wrap(true)
                        .read_only(false)
                        .on_change(move |text: &SharedString| {
                            set_active_content(text.to_string());
                        })
                        .on_selection_change(move |selections: &Vec<EditorSelection>| {
                            let Some(primary) = selections.last() else {
                                return;
                            };
                            let chars = selections
                                .iter()
                                .map(|selection| {
                                    if selection.anchor.line == selection.head.line {
                                        selection.head.column.abs_diff(selection.anchor.column)
                                            as usize
                                    } else {
                                        0
                                    }
                                })
                                .sum();
                            let ws = state();
                            if ws.cursor_line != primary.head.line
                                || ws.cursor_col != primary.head.column
                                || ws.selection_chars != chars
                            {
                                update(|ws| {
                                    ws.cursor_line = primary.head.line;
                                    ws.cursor_col = primary.head.column;
                                    ws.selection_chars = chars;
                                });
                            }
                        })
                        .component_ref(ed)
                        .size_full(),
                ),
        );
    let _ = doc;
    panel.into_element()
}

fn preview_view(
    doc: &MdDoc,
    classes: &TextViewClasses,
    palette: PreviewPalette,
    dark: bool,
    t: &Theme,
) -> AnyElement {
    let _ = doc;
    let _ = palette;
    let _ = dark;
    let _ = t;
    view()
        .flex_1()
        .min_h(px(0.))
        .min_w(px(0.))
        .h_full()
        .w_full()
        .flex()
        .flex_col()
        .bg(palette.background)
        .child(
            view()
                .h(px(28.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_b_color(palette.border)
                .px(px(tokens::SPACE_SM))
                .child(
                    text(tr("预览"))
                        .text_size(px(tokens::FONT_CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.muted),
                )
                .child(
                    view()
                        .flex()
                        .items_center()
                        .gap(px(tokens::SPACE_XS))
                        .child(
                            tool_ui::action_button(tr("复制 HTML"), Some("copy"), t)
                                .h(px(22.))
                                .on_press(copy_html),
                        )
                        .child(
                            tool_ui::action_button(tr("导出 HTML"), None, t)
                                .h(px(22.))
                                .on_press(export_html),
                        )
                        .child(
                            tool_ui::action_button(tr("导出 Markdown"), None, t)
                                .h(px(22.))
                                .on_press(export_markdown),
                        ),
                ),
        )
        .child(
            view()
                .flex_1()
                .min_h(px(0.))
                .w_full()
                .test_id("markdown-preview")
                .child(
                    scroll().flex_1().min_h(px(0.)).child(
                        view().w_full().p(px(16.)).child(
                            nsh_base::text_view()
                                .markdown(SharedString::from(preview_markdown(&doc.content, dark)))
                                .selectable(true)
                                .classes(classes.clone()),
                        ),
                    ),
                ),
        )
        .into_element()
}

fn outline_panel(
    doc: &MdDoc,
    t: &Theme,
    ed: &nsh_core::element::ComponentRef<Editor>,
) -> AnyElement {
    let items = outline_items(&doc.content);
    let mut list = view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(1.))
        .p(px(tokens::SPACE_SM));
    if items.is_empty() {
        list = list.child(
            text(tr("暂无标题"))
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(t.muted_foreground)
                .px(px(tokens::SPACE_SM))
                .py(px(tokens::SPACE_MD)),
        );
    } else {
        for item in items {
            let line = item.line;
            let mode = state().mode;
            let ed = *ed;
            let indent = f32::from(item.level.saturating_sub(1)) * 10.0;
            let hover = t.muted;
            let fg = if item.level <= 1 {
                t.foreground
            } else {
                t.muted_foreground
            };
            list = list.child(
                nsh_base::button()
                    .w_full()
                    .h(px(26.))
                    .pl(px(indent + 6.))
                    .pr(px(tokens::SPACE_SM))
                    .flex()
                    .items_center()
                    .rounded(px(tokens::RADIUS_XS))
                    .bg(crate::ui::kit::transparent())
                    .text_size(px(tokens::FONT_SMALL))
                    .font_weight(if item.level <= 1 {
                        FontWeight::MEDIUM
                    } else {
                        FontWeight::NORMAL
                    })
                    .text_color(fg)
                    .hover(move |s| s.bg(hover))
                    .on_press(move || {
                        if mode == ViewMode::Preview {
                            update(|ws| ws.mode = ViewMode::Split);
                            persist_ui_now();
                            return;
                        }
                        if let Some(api) = ed.api::<EditorApi>() {
                            api.go_to_line(line);
                        }
                    })
                    .child(
                        text(item.text)
                            .text_size(px(tokens::FONT_SMALL))
                            .text_color(fg)
                            .truncate(),
                    ),
            );
        }
    }
    view()
        .w_full()
        .h_full()
        .min_h(px(0.))
        .flex()
        .flex_col()
        .border_r_1()
        .border_r_color(t.border)
        .bg(t.card)
        .child(
            view()
                .h(px(28.))
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_b_color(t.input)
                .px(px(tokens::SPACE_SM))
                .child(
                    text(tr("大纲"))
                        .text_size(px(tokens::FONT_CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.muted_foreground),
                )
                .child(
                    text(items_len(&doc.content).to_string())
                        .text_size(px(tokens::FONT_CAPTION))
                        .text_color(t.muted_foreground),
                ),
        )
        .child(scroll().flex_1().min_h(px(0.)).child(list))
        .into_element()
}

fn items_len(content: &str) -> usize {
    outline_items(content).len()
}

fn wrap_selection(ed: &nsh_core::element::ComponentRef<Editor>, left: &str, right: &str) {
    wrap_with(ed, left, right);
}

fn wrap_with(ed: &nsh_core::element::ComponentRef<Editor>, left: &str, right: &str) {
    if let Some(api) = ed.api::<EditorApi>() {
        let selected = api.selected_text();
        api.insert(format!("{left}{selected}{right}"));
    }
}

fn insert_text(ed: &nsh_core::element::ComponentRef<Editor>, text: &str) {
    insert_with(ed, text);
}

fn insert_with(ed: &nsh_core::element::ComponentRef<Editor>, text: &str) {
    if let Some(api) = ed.api::<EditorApi>() {
        api.insert(text.to_owned());
    }
}

fn rename_bar(ws: &MdWorkspace, t: &Theme) -> AnyElement {
    let Some((id, _value)) = ws.rename.clone() else {
        return view().into_element();
    };
    view()
        .h(px(40.))
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_SM))
        .px(px(tokens::SPACE_LG))
        .border_b_1()
        .border_b_color(t.border)
        .bg(t.muted)
        .child(
            crate::ui::kit::small_text_field()
                .flex_1()
                .value(move || {
                    state()
                        .rename
                        .as_ref()
                        .map_or(String::new(), |(_, value)| value.clone())
                })
                .on_change(move |next: &str| {
                    update(|ws| ws.rename = Some((id, next.to_owned())));
                })
                .placeholder(tr("文档名称")),
        )
        .child(
            tool_ui::primary_action(tr("确定"), None, t).on_press(move || {
                let Some((id, title)) = state().rename.clone() else {
                    return;
                };
                let title = title.trim().to_owned();
                if !title.is_empty() {
                    update(|ws| {
                        if let Some(doc) = ws.docs.iter_mut().find(|doc| doc.id == id) {
                            doc.title = title;
                            doc.auto_title = None;
                        }
                        ws.rename = None;
                    });
                    touch_docs();
                    persist_docs_now();
                }
            }),
        )
        .child(tool_ui::action_button(tr("取消"), None, t).on_press(|| {
            update(|ws| ws.rename = None);
        }))
        .into_element()
}

fn close_confirm_bar(id: u64, ws: &MdWorkspace, t: &Theme) -> AnyElement {
    let title = ws
        .docs
        .iter()
        .find(|doc| doc.id == id)
        .map_or_else(String::new, |doc| doc.title.clone());
    let label = crate::i18n::tr_fmt("是否保存对 {{count}} 的更改？", &[&title]);
    view()
        .h(px(40.))
        .flex_shrink_0()
        .w_full()
        .flex()
        .items_center()
        .gap(px(tokens::SPACE_MD))
        .px(px(tokens::SPACE_LG))
        .border_b_1()
        .border_b_color(t.border)
        .bg(theme::mix(t.card, t.primary, 0.08))
        .child(
            text(label)
                .flex_1()
                .text_size(px(tokens::FONT_SMALL))
                .text_color(t.foreground)
                .truncate(),
        )
        .child(
            tool_ui::primary_action(tr("保存并关闭"), None, t).on_press(move || {
                let Some(doc) = state().docs.into_iter().find(|doc| doc.id == id) else {
                    return;
                };
                if let Some(path) = doc.path.as_deref().map(PathBuf::from) {
                    save_to_and_close(id, path);
                } else {
                    save_as(id);
                }
            }),
        )
        .child(tool_ui::action_button(tr("不保存"), None, t).on_press(move || close_now(id)))
        .child(tool_ui::action_button(tr("取消"), None, t).on_press(|| {
            update(|ws| ws.close_confirm = None);
        }))
        .into_element()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outline_skips_fences_and_keeps_levels() {
        let source = "# Title\n\n```rust\n# not heading\n```\n\n## Section\ntext\n### Deep ###\n";
        let items = outline_items(source);
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].level, 1);
        assert_eq!(items[0].text, "Title");
        assert_eq!(items[1].line, 6);
        assert_eq!(items[2].text, "Deep");
    }

    #[test]
    fn document_stats_counts_cjk_and_latin() {
        let (chars, words, lines, minutes) = document_stats("你好 world\nsecond line");
        assert_eq!(chars, 20);
        assert_eq!(words, 5);
        assert_eq!(lines, 2);
        assert_eq!(minutes, 1);
    }

    #[test]
    fn mermaid_fence_becomes_svg_image() {
        let source = "Before\n\n```mermaid\ngraph TD\n  A --> B\n```\n\nAfter";
        let out = preview_markdown(source, false);
        assert!(out.contains("![mermaid](data:image/svg+xml,"));
        assert!(out.contains("Before"));
        assert!(out.contains("After"));
        assert!(!out.contains("```mermaid"));
    }

    #[test]
    fn preview_theme_ids_roundtrip() {
        for theme in PreviewTheme::ALL {
            assert_eq!(PreviewTheme::parse(theme.as_str()), theme);
        }
        assert_eq!(ViewMode::parse("source"), ViewMode::Source);
    }

    #[test]
    fn view_mode_labels_roundtrip() {
        assert_eq!(ViewMode::parse(ViewMode::Split.as_str()), ViewMode::Split);
    }
}
