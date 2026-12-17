//! 文本编辑器工作区：多文档标签、nsh-base 语法高亮编辑器、本地文件读写、
//! 查找替换、软换行、字号档位与行/列状态栏（对齐 GPUI 文本编辑器主路径）。

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use nsh_base::editor::{Editor, EditorApi, EditorCommand, EditorSearch, EditorSelection, editor};
use nsh_base::{h_resizable, resizable_panel};
use nsh_core::{
    element::{FileDropEvent, Interactive, component_ref},
    geometry::{Points, px},
    prelude::*,
};
use serde::{Deserialize, Serialize};

use crate::catalog;
use crate::files;
use crate::i18n::{self, tr};
use crate::state::{self, ToastKind};
use crate::theme::{self, Theme};
use crate::tokens;
use crate::tools::ui as tool_ui;

/// 单个文档读取上限（与 GPUI `EDITOR_FILE_MAX_BYTES` 对齐 20 MB）。
pub const MAX_EDITOR_BYTES: u64 = 20 * 1024 * 1024;
const FONT_MIN: f32 = 10.0;
const FONT_MAX: f32 = 24.0;
const FONT_DEFAULT: f32 = 13.0;
const SIDEBAR_MIN: f32 = 140.0;
const SIDEBAR_MAX: f32 = 360.0;
const SIDEBAR_DEFAULT: f32 = 200.0;
const WORKSPACE_MAX_CHARS: usize = 200_000;

static NEXT_ID: AtomicU64 = AtomicU64::new(1);
static PERSIST_DIRTY: AtomicBool = AtomicBool::new(false);

const fn default_true() -> bool {
    true
}

fn next_id() -> u64 {
    NEXT_ID.fetch_add(1, Ordering::Relaxed)
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        })
}

/// 编辑器文档（工作区在内存中保留每个标签的文本与保存基线）。
#[derive(Clone, Debug, PartialEq)]
pub struct EditorDoc {
    pub id: u64,
    pub path: Option<PathBuf>,
    pub title: String,
    pub language: String,
    pub content: String,
    pub saved_content: String,
    pub saved_at_ms: u64,
    pub cursor_line: u32,
    pub cursor_col: u32,
    pub selection_chars: usize,
}

impl EditorDoc {
    fn dirty(&self) -> bool {
        self.content != self.saved_content
    }
}

/// 文本编辑器工作区状态。
#[derive(Clone, Debug, PartialEq)]
pub struct EditorWorkspace {
    pub docs: Vec<EditorDoc>,
    pub active: u64,
    pub wrap: bool,
    pub font_size: f32,
    pub find_open: bool,
    pub find_query: String,
    pub replace_query: String,
    pub match_count: u32,
    pub close_confirm: Option<u64>,
    pub sidebar_open: bool,
    pub sidebar_width: f32,
    pub hydrated: bool,
}

impl Default for EditorWorkspace {
    fn default() -> Self {
        Self {
            docs: Vec::new(),
            active: 0,
            wrap: false,
            font_size: FONT_DEFAULT,
            find_open: false,
            find_query: String::new(),
            replace_query: String::new(),
            match_count: 0,
            close_confirm: None,
            sidebar_open: true,
            sidebar_width: SIDEBAR_DEFAULT,
            hydrated: false,
        }
    }
}

fn signal() -> Signal<EditorWorkspace> {
    global::<EditorWorkspace>()
}

/// 当前工作区快照（读取即订阅）。
pub fn state() -> EditorWorkspace {
    signal().with(Clone::clone)
}

fn update(f: impl FnOnce(&mut EditorWorkspace)) {
    let mut next = state();
    f(&mut next);
    signal().set(next);
}

/// GPUI 兼容：`data_dir/editor-workspace.json` 的单个标签结构。
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceTab {
    #[serde(default)]
    path: Option<String>,
    #[serde(default)]
    draft: String,
    #[serde(default)]
    dirty: bool,
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    auto_title: Option<String>,
    #[serde(default)]
    pinned: bool,
    #[serde(default)]
    language: Option<String>,
    #[serde(default = "default_true")]
    language_auto: bool,
    #[serde(default)]
    word_wrap: Option<bool>,
    #[serde(default)]
    indent: Option<serde_json::Value>,
    #[serde(default)]
    encoding: Option<String>,
    #[serde(default)]
    large_file: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    saved_content: Option<String>,
}

fn workspace_path() -> PathBuf {
    if let Ok(path) = std::env::var("QRAFT_NSH_WORKSPACE") {
        return PathBuf::from(path);
    }
    qraft_runtime::paths::data_dir().join("editor-workspace.json")
}

fn persistence_enabled() -> bool {
    if cfg!(test) {
        std::env::var_os("QRAFT_NSH_WORKSPACE").is_some()
    } else {
        true
    }
}

fn clamp_sidebar_width(width: f32) -> f32 {
    if width.is_finite() {
        width.clamp(SIDEBAR_MIN, SIDEBAR_MAX)
    } else {
        SIDEBAR_DEFAULT
    }
}

fn touch_persist() {
    PERSIST_DIRTY.store(true, Ordering::Relaxed);
}

/// 合并写回工作区 JSON：只更新 `tabs` / `active` / `sidebarVisible` /
/// `sidebarWidth`，保留 GPUI 写入的 `folders` 等其它字段。
fn persist_now() {
    if !persistence_enabled() {
        return;
    }
    let ws = state();
    let tabs: Vec<WorkspaceTab> = ws
        .docs
        .iter()
        .map(|doc| WorkspaceTab {
            path: doc.path.as_ref().map(|path| path.display().to_string()),
            draft: doc.content.chars().take(WORKSPACE_MAX_CHARS).collect(),
            dirty: doc.dirty(),
            title: Some(doc.title.clone()),
            auto_title: None,
            pinned: false,
            language: Some(doc.language.clone()),
            language_auto: false,
            word_wrap: Some(ws.wrap),
            indent: None,
            encoding: Some("utf-8".to_owned()),
            large_file: false,
            saved_content: Some(doc.saved_content.clone()),
        })
        .collect();
    let active_index = ws
        .docs
        .iter()
        .position(|doc| doc.id == ws.active)
        .unwrap_or(0);
    let path = workspace_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut root: serde_json::Value = std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_else(|| serde_json::json!({}));
    let Some(object) = root.as_object_mut() else {
        return;
    };
    if let Ok(tabs_value) = serde_json::to_value(&tabs) {
        object.insert("tabs".to_owned(), tabs_value);
    }
    object.insert("active".to_owned(), serde_json::json!(active_index));
    object.insert(
        "sidebarVisible".to_owned(),
        serde_json::json!(ws.sidebar_open),
    );
    object.insert(
        "sidebarWidth".to_owned(),
        serde_json::json!(ws.sidebar_width),
    );
    if let Ok(json) = serde_json::to_string_pretty(&root) {
        let tmp = path.with_extension("json.tmp");
        if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, &path).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

fn flush_persist() {
    if PERSIST_DIRTY.swap(false, Ordering::Relaxed) {
        persist_now();
    }
}

fn hydrate_workspace() {
    let path = workspace_path();
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return;
    };
    let Ok(root) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return;
    };
    let tabs: Vec<WorkspaceTab> = root
        .get("tabs")
        .cloned()
        .and_then(|value| serde_json::from_value(value).ok())
        .unwrap_or_default();
    let active_index = root
        .get("active")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(0);
    let sidebar_open = root
        .get("sidebarVisible")
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true);
    let sidebar_width = clamp_sidebar_width(
        root.get("sidebarWidth")
            .and_then(serde_json::Value::as_f64)
            .map_or(SIDEBAR_DEFAULT, |value| value as f32),
    );
    let mut docs: Vec<EditorDoc> = Vec::new();
    for tab in tabs {
        let id = next_id();
        let path = tab.path.map(PathBuf::from);
        let title = tab
            .title
            .clone()
            .or_else(|| tab.auto_title.clone())
            .or_else(|| path.as_ref().map(|path| files::file_title(path)))
            .unwrap_or_else(|| i18n::tr("未命名.txt").to_owned());
        let language = tab
            .language
            .filter(|value| !value.is_empty() && value != "plaintext")
            .or_else(|| path.as_ref().map(|path| language_for_path(path).to_owned()))
            .unwrap_or_else(|| "plaintext".to_owned());
        let drafted = tab.draft;
        let saved_content = tab.saved_content.unwrap_or_else(|| {
            if tab.dirty {
                String::new()
            } else {
                drafted.clone()
            }
        });
        docs.push(EditorDoc {
            id,
            path,
            title,
            language,
            content: drafted,
            saved_content,
            saved_at_ms: 0,
            cursor_line: 0,
            cursor_col: 0,
            selection_chars: 0,
        });
    }
    update(|ws| {
        ws.sidebar_open = sidebar_open;
        ws.sidebar_width = sidebar_width;
        if !docs.is_empty() {
            ws.active = docs
                .get(
                    usize::try_from(active_index)
                        .unwrap_or(0)
                        .min(docs.len() - 1),
                )
                .map_or(docs[0].id, |doc| doc.id);
            ws.docs = docs;
        }
    });
}

fn untitled_doc(id: u64) -> EditorDoc {
    EditorDoc {
        id,
        path: None,
        title: i18n::tr("未命名.txt").to_owned(),
        language: "plaintext".to_owned(),
        content: String::new(),
        saved_content: String::new(),
        saved_at_ms: 0,
        cursor_line: 0,
        cursor_col: 0,
        selection_chars: 0,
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
    update(|ws| ws.hydrated = true);
    hydrate_workspace();
    if !state().docs.is_empty() {
        return;
    }
    let id = next_id();
    update(|ws| {
        ws.docs.push(untitled_doc(id));
        ws.active = id;
    });
}

/// 按路径 / 扩展名推断编辑器语言名。
pub fn language_for_path(path: &Path) -> &'static str {
    if let Some(name) = path.file_name().and_then(std::ffi::OsStr::to_str) {
        let lower = name.to_ascii_lowercase();
        if lower == "dockerfile" {
            return "dockerfile";
        }
        if lower == "makefile" {
            return "makefile";
        }
    }
    match files::extension_of(path).as_str() {
        "rs" => "rust",
        "ts" => "typescript",
        "tsx" => "tsx",
        "js" | "mjs" | "cjs" => "javascript",
        "jsx" => "jsx",
        "py" => "python",
        "go" => "go",
        "java" => "java",
        "c" | "h" => "c",
        "cpp" | "cc" | "cxx" | "hpp" | "hh" => "cpp",
        "cs" => "csharp",
        "rb" => "ruby",
        "php" => "php",
        "swift" => "swift",
        "kt" => "kotlin",
        "lua" => "lua",
        "json" => "json",
        "toml" => "toml",
        "yaml" | "yml" => "yaml",
        "xml" => "xml",
        "html" | "htm" => "html",
        "css" | "scss" => "css",
        "vue" => "vue",
        "svelte" => "svelte",
        "md" | "markdown" => "markdown",
        "sh" | "bash" | "zsh" => "bash",
        "sql" => "sql",
        "ini" | "conf" | "env" => "ini",
        _ => "plaintext",
    }
}

/// 打开本地文件到新标签（已打开则激活）。
pub fn open_path(path: PathBuf) {
    match files::read_text(&path, MAX_EDITOR_BYTES) {
        Ok(content) => {
            let existing = state()
                .docs
                .iter()
                .find(|doc| doc.path.as_deref() == Some(path.as_path()))
                .map(|doc| doc.id);
            if let Some(id) = existing {
                update(|ws| {
                    ws.active = id;
                    ws.close_confirm = None;
                });
                return;
            }
            let id = next_id();
            let title = files::file_title(&path);
            let language = language_for_path(&path).to_owned();
            update(|ws| {
                ws.docs.push(EditorDoc {
                    id,
                    path: Some(path.clone()),
                    title,
                    language,
                    saved_content: content.clone(),
                    content,
                    saved_at_ms: now_ms(),
                    cursor_line: 0,
                    cursor_col: 0,
                    selection_chars: 0,
                });
                ws.active = id;
                ws.close_confirm = None;
            });
            touch_persist();
            persist_now();
        }
        Err(error) => state::toast(ToastKind::Error, error),
    }
}

/// 新建空白标签。
pub fn new_tab() {
    let id = next_id();
    update(|ws| {
        ws.docs.push(untitled_doc(id));
        ws.active = id;
        ws.close_confirm = None;
    });
    touch_persist();
    persist_now();
}

/// 切换标签。
pub fn select_tab(id: u64) {
    update(|ws| {
        if ws.docs.iter().any(|doc| doc.id == id) {
            ws.active = id;
            ws.close_confirm = None;
        }
    });
    persist_now();
}

/// 请求关闭标签：脏文档先进入确认条。
pub fn request_close(id: u64) {
    let dirty = state()
        .docs
        .iter()
        .find(|doc| doc.id == id)
        .is_some_and(|doc| doc.dirty());
    if dirty {
        update(|ws| ws.close_confirm = Some(id));
    } else {
        close_now(id);
    }
}

/// 立即关闭标签（丢弃未保存修改）。
pub fn close_now(id: u64) {
    update(|ws| {
        ws.docs.retain(|doc| doc.id != id);
        ws.close_confirm = None;
        if ws.docs.is_empty() {
            let new_id = next_id();
            ws.docs.push(untitled_doc(new_id));
            ws.active = new_id;
        } else if ws.active == id {
            ws.active = ws.docs.last().map_or(0, |doc| doc.id);
        }
    });
    touch_persist();
    persist_now();
}

fn save_dialog_title(doc: &EditorDoc) -> String {
    doc.path
        .as_ref()
        .and_then(|path| path.file_name())
        .and_then(std::ffi::OsStr::to_str)
        .map_or_else(|| doc.title.clone(), str::to_owned)
}

/// 保存当前标签；无路径时弹出另存为对话框。
pub fn save_active() {
    let ws = state();
    let Some(doc) = ws.docs.iter().find(|doc| doc.id == ws.active).cloned() else {
        return;
    };
    if let Some(path) = doc.path {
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
    let name = save_dialog_title(&doc);
    let close_after = state().close_confirm == Some(id);
    files::save_file(&name, "文件", &[], move |path| {
        if close_after {
            save_to_and_close(id, path);
        } else {
            save_to(id, path);
        }
    });
}

/// 保存指定标签到路径（成功写盘后更新保存基线）。
pub fn save_to(id: u64, path: PathBuf) {
    let Some(doc) = state().docs.into_iter().find(|doc| doc.id == id) else {
        return;
    };
    match files::write_bytes(&path, doc.content.as_bytes()) {
        Ok(()) => {
            let should_close = state().close_confirm == Some(id);
            update(|ws| {
                if let Some(doc) = ws.docs.iter_mut().find(|doc| doc.id == id) {
                    doc.path = Some(path.clone());
                    doc.title = files::file_title(&path);
                    doc.language = language_for_path(&path).to_owned();
                    doc.saved_content = doc.content.clone();
                    doc.saved_at_ms = now_ms();
                }
            });
            touch_persist();
            persist_now();
            if should_close {
                close_now(id);
            }
            state::toast(ToastKind::Success, tr("已保存"));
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

fn active_content() -> String {
    let ws = state();
    ws.docs
        .iter()
        .find(|doc| doc.id == ws.active)
        .map_or_else(String::new, |doc| doc.content.clone())
}

fn set_content(text: String) {
    let ws = state();
    if ws
        .docs
        .iter()
        .find(|doc| doc.id == ws.active)
        .is_some_and(|doc| doc.content == text)
    {
        return;
    }
    update(|ws| {
        if let Some(doc) = ws.docs.iter_mut().find(|doc| doc.id == ws.active) {
            doc.content = text;
        }
    });
    touch_persist();
}

fn set_cursor(line: u32, col: u32, selection_chars: usize) {
    let ws = state();
    let changed = ws
        .docs
        .iter()
        .find(|doc| doc.id == ws.active)
        .is_some_and(|doc| doc.cursor_line != line || doc.cursor_col != col);
    if !changed && selection_chars == 0 {
        // 光标行/列未变且无选区时无需重渲染。
        let same_sel = ws
            .docs
            .iter()
            .find(|doc| doc.id == ws.active)
            .is_some_and(|doc| doc.selection_chars == 0);
        if same_sel {
            return;
        }
    }
    update(|ws| {
        if let Some(doc) = ws.docs.iter_mut().find(|doc| doc.id == ws.active) {
            doc.cursor_line = line;
            doc.cursor_col = col;
            doc.selection_chars = selection_chars;
        }
    });
}

fn set_find_query(query: &str) {
    update(|ws| ws.find_query = query.to_owned());
}

fn set_replace_query(query: &str) {
    update(|ws| ws.replace_query = query.to_owned());
}

fn toggle_find() {
    update(|ws| {
        ws.find_open = !ws.find_open;
        if !ws.find_open {
            ws.find_query.clear();
        }
    });
}

fn adjust_font(delta: f32) {
    update(|ws| ws.font_size = (ws.font_size + delta).clamp(FONT_MIN, FONT_MAX));
}

fn toggle_wrap() {
    update(|ws| ws.wrap = !ws.wrap);
}

fn toggle_editor_sidebar() {
    update(|ws| ws.sidebar_open = !ws.sidebar_open);
    persist_now();
}

fn copy_active() {
    let text = active_content();
    if text.is_empty() {
        return;
    }
    drop(nsh_core::element::set_clipboard_text(text));
    state::toast(ToastKind::Success, tr("已复制"));
}

/// 渲染文本编辑器工作区。
pub fn render(entry: &'static catalog::Entry) -> AnyElement {
    ensure_init();
    let t = theme::theme();
    let ws = state();
    let doc = ws
        .docs
        .iter()
        .find(|doc| doc.id == ws.active)
        .cloned()
        .unwrap_or_else(|| untitled_doc(ws.active));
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
    let select_tab = Rc::new(select_tab);
    let close_tab = Rc::new(request_close);
    let tab_strip = tool_ui::tab_strip(&tabs, ws.active, select_tab, Some(close_tab), &t);

    let toolbar = tool_ui::toolbar()
        .child(
            tool_ui::action_button(tr("打开的编辑器"), Some("list"), &t)
                .on_press(toggle_editor_sidebar),
        )
        .child(tool_ui::action_button(tr("新建"), Some("file-plus"), &t).on_press(new_tab))
        .child(
            tool_ui::action_button(tr("打开"), Some("folder-open"), &t).on_press(|| {
                files::choose_files("打开文件", "文件", &[], true, |paths| {
                    for path in paths {
                        open_path(path);
                    }
                });
            }),
        )
        .child(tool_ui::action_button(tr("保存"), Some("save"), &t).on_press(save_active))
        .child(tool_ui::action_button(tr("另存为"), None, &t).on_press(|| {
            let ws = state();
            save_as(ws.active);
        }))
        .child(tool_ui::action_button(tr("查找替换"), Some("search"), &t).on_press(toggle_find))
        .child(tool_ui::action_button(tr("自动换行"), None, &t).on_press(toggle_wrap))
        .child(tool_ui::action_button(tr("字号 -"), None, &t).on_press(|| adjust_font(-1.0)))
        .child(tool_ui::action_button(tr("字号 +"), None, &t).on_press(|| adjust_font(1.0)))
        .child(tool_ui::action_button(tr("复制"), Some("copy"), &t).on_press(copy_active))
        .child(view().flex_1())
        .child(
            text(format!("{} px", ws.font_size.round() as i32))
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(t.muted_foreground)
                .font_family(tokens::FONT_MONO_FAMILY),
        );

    let mut card = crate::ui::kit::card()
        .flex_1()
        .min_h(px(0.))
        .on_file_drop(move |event: &FileDropEvent| {
            if let Some(path) = files::dropped_paths(event).into_iter().next() {
                if files::tool_accepts_file("text_editor", &path) {
                    open_path(path);
                } else {
                    files::open_path(path);
                }
            }
        })
        .child(tool_ui::header(entry, &t, None))
        .child(tab_strip)
        .child(toolbar);

    if ws.find_open {
        card = card.child(find_bar(&ws, &ed, &t));
    }
    if let Some(close_id) = ws.close_confirm {
        card = card.child(close_confirm_bar(close_id, &ws, &t));
    }

    let language_label = doc.language.clone();
    let size = crate::tools::format_bytes(doc.content.len() as u64);
    let left = if doc.selection_chars > 0 {
        format!(
            "Ln {}.{} · {} {} · {} {}",
            doc.cursor_line + 1,
            doc.cursor_col + 1,
            doc.selection_chars,
            tr("已选"),
            doc.content.len(),
            tr("字节")
        )
    } else {
        format!(
            "Ln {}.{} · {} {} · {} {}",
            doc.cursor_line + 1,
            doc.cursor_col + 1,
            doc.content.chars().count(),
            tr("字符"),
            doc.content.lines().count(),
            tr("行")
        )
    };
    let saved = if doc.dirty() {
        tr("未保存").to_owned()
    } else if doc.saved_at_ms > 0 {
        tr("已保存").to_owned()
    } else {
        tr("就绪").to_owned()
    };
    let right = format!("UTF-8 · LF · {language_label} · {size} · {saved}");

    let editor_area: AnyElement = editor_pane(&doc, &ed, &ws);
    let body: AnyElement = if ws.sidebar_open {
        let width = clamp_sidebar_width(ws.sidebar_width);
        h_resizable()
            .handle_class("w-[2px] bg-transparent")
            .on_resize(move |sizes: &Vec<Points>| {
                if let Some(first) = sizes.first() {
                    let width = clamp_sidebar_width(first.0);
                    if (width - state().sidebar_width).abs() > 1.0 {
                        update(|ws| ws.sidebar_width = width);
                        persist_now();
                    }
                }
            })
            .flex_1()
            .min_h(px(0.))
            .w_full()
            .child(
                resizable_panel()
                    .size(px(width))
                    .min_size(px(SIDEBAR_MIN))
                    .child(editor_sidebar(&ws, &t)),
            )
            .child(resizable_panel().child(editor_area))
            .into_element()
    } else {
        editor_area
    };

    card.child(view().flex_1().min_h(px(0.)).w_full().flex().child(body))
        .child(tool_ui::status_bar(left, right, &t))
        .into_element()
}

fn editor_pane(
    doc: &EditorDoc,
    ed: &nsh_core::element::ComponentRef<Editor>,
    ws: &EditorWorkspace,
) -> AnyElement {
    let language = doc.language.clone();
    let font_size = ws.font_size;
    let wrap = ws.wrap;
    let find_open = ws.find_open;
    let query = ws.find_query.trim().to_owned();
    let search = move || {
        let ws = state();
        if ws.find_open && !ws.find_query.trim().is_empty() {
            let _ = (&find_open, &query);
            Some(EditorSearch::new(ws.find_query.clone()))
        } else {
            None
        }
    };
    let editor_element = editor()
        .language(Some(SharedString::from(language)))
        .value(move || SharedString::from(active_content()))
        .font_size(Points(font_size))
        .line_height(Points((font_size + 7.0).max(18.0)))
        .soft_wrap(wrap)
        .search(search)
        .read_only(false)
        .on_change(move |text: &SharedString| set_content(text.to_string()))
        .on_selection_change(move |selections: &Vec<EditorSelection>| {
            let Some(primary) = selections.last() else {
                return;
            };
            let chars = selections
                .iter()
                .map(|selection| {
                    if selection.anchor.line == selection.head.line {
                        selection.head.column.abs_diff(selection.anchor.column) as usize
                    } else {
                        0
                    }
                })
                .sum();
            set_cursor(primary.head.line, primary.head.column, chars);
        })
        .on_search_change(move |result: &nsh_base::editor::EditorSearchResult| {
            let count = result.count;
            if state().match_count != count {
                update(|ws| ws.match_count = count);
            }
        })
        .component_ref(ed)
        .size_full();
    view()
        .flex_1()
        .min_h(px(0.))
        .min_w(px(0.))
        .w_full()
        .test_id("editor-workspace")
        .child(editor_element)
        .into_element()
}

fn editor_sidebar(ws: &EditorWorkspace, t: &Theme) -> AnyElement {
    let mut list = view()
        .w_full()
        .flex()
        .flex_col()
        .gap(px(1.))
        .p(px(tokens::SPACE_SM));
    if ws.docs.is_empty() {
        list = list.child(
            text(tr("无打开的编辑器"))
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(t.muted_foreground)
                .px(px(tokens::SPACE_SM))
                .py(px(tokens::SPACE_MD)),
        );
    }
    for doc in &ws.docs {
        let active = doc.id == ws.active;
        let id = doc.id;
        let dirty = doc.dirty();
        let title = doc.title.clone();
        let bg = if active {
            theme::mix(t.card, t.primary, 0.12)
        } else {
            crate::ui::kit::transparent()
        };
        let fg = if active {
            t.foreground
        } else {
            t.muted_foreground
        };
        let mut row = view()
            .w_full()
            .h(px(28.))
            .flex()
            .items_center()
            .gap(px(tokens::SPACE_XS))
            .rounded(px(tokens::RADIUS_SM))
            .bg(bg)
            .hover(move |s| s.bg(t.muted))
            .transition_colors()
            .duration(crate::motion::duration(crate::motion::FAST_MS));
        row = row.child(
            nsh_base::button()
                .flex_1()
                .min_w(px(0.))
                .h(px(28.))
                .px(px(tokens::SPACE_SM))
                .flex()
                .items_center()
                .gap(px(tokens::SPACE_XS))
                .rounded(px(tokens::RADIUS_SM))
                .bg(crate::ui::kit::transparent())
                .text_size(px(tokens::FONT_SMALL))
                .text_color(fg)
                .on_press(move || select_tab(id))
                .child(
                    text(title)
                        .text_size(px(tokens::FONT_SMALL))
                        .text_color(fg)
                        .truncate(),
                )
                .child(if dirty {
                    view()
                        .w(px(6.))
                        .h(px(6.))
                        .rounded(px(tokens::RADIUS_PILL))
                        .bg(t.primary)
                        .flex_shrink_0()
                        .into_element()
                } else {
                    view().into_element()
                }),
        );
        row = row.child(
            tool_ui::action_button(tr("关闭"), Some("x"), t)
                .h(px(22.))
                .px(px(4.))
                .on_press(move || request_close(id)),
        );
        list = list.child(row);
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
                    text(tr("打开的编辑器"))
                        .text_size(px(tokens::FONT_CAPTION))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.muted_foreground),
                )
                .child(
                    text(ws.docs.len().to_string())
                        .text_size(px(tokens::FONT_CAPTION))
                        .text_color(t.muted_foreground),
                ),
        )
        .child(scroll().flex_1().min_h(px(0.)).child(list))
        .into_element()
}

fn find_bar(
    ws: &EditorWorkspace,
    ed: &nsh_core::element::ComponentRef<Editor>,
    t: &Theme,
) -> AnyElement {
    let ed_find = *ed;
    let ed_prev = *ed;
    let ed_replace = *ed;
    let ed_all = *ed;
    let count = if ws.find_query.trim().is_empty() {
        String::new()
    } else {
        format!("{} {}", ws.match_count, tr("匹配"))
    };
    let region = view()
        .h(px(38.))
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
                .w(px(200.))
                .value(move || state().find_query)
                .on_change(set_find_query)
                .placeholder(tr("查找")),
        )
        .child(
            crate::ui::kit::small_text_field()
                .w(px(180.))
                .value(move || state().replace_query)
                .on_change(set_replace_query)
                .placeholder(tr("替换为")),
        )
        .child(
            tool_ui::action_button(tr("上一个"), None, t).on_press(move || {
                if let Some(api) = ed_prev.api::<EditorApi>() {
                    api.run(EditorCommand::FindPrevious);
                }
            }),
        )
        .child(
            tool_ui::action_button(tr("下一个"), None, t).on_press(move || {
                if let Some(api) = ed_find.api::<EditorApi>() {
                    api.run(EditorCommand::FindNext);
                }
            }),
        )
        .child(
            tool_ui::action_button(tr("替换"), None, t).on_press(move || {
                if let Some(api) = ed_replace.api::<EditorApi>() {
                    let text = state().replace_query;
                    api.replace(text);
                }
            }),
        )
        .child(
            tool_ui::action_button(tr("全部替换"), None, t).on_press(move || {
                if let Some(api) = ed_all.api::<EditorApi>() {
                    let text = state().replace_query;
                    let outcome = api.replace_all(text);
                    state::toast(
                        ToastKind::Success,
                        crate::i18n::tr_fmt("已替换 {{count}} 处", &[&outcome.count.to_string()]),
                    );
                }
            }),
        )
        .child(
            text(count)
                .text_size(px(tokens::FONT_CAPTION))
                .text_color(t.muted_foreground)
                .font_family(tokens::FONT_MONO_FAMILY),
        )
        .child(view().flex_1())
        .child(tool_ui::action_button(tr("关闭"), Some("x"), t).on_press(toggle_find));
    region.into_element()
}

fn close_confirm_bar(id: u64, ws: &EditorWorkspace, t: &Theme) -> AnyElement {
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
                if let Some(path) = doc.path {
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
    fn workspace_tab_deserializes_camel_case() {
        let raw = r#"{"path":"C:/a.txt","draft":"hello","dirty":true,"title":"a.txt","languageAuto":true,"wordWrap":false}"#;
        let tab: WorkspaceTab = serde_json::from_str(raw).expect("tab");
        assert_eq!(tab.draft, "hello");
        assert!(tab.dirty);
        assert_eq!(tab.title.as_deref(), Some("a.txt"));
        assert!(tab.language_auto);
    }
}
