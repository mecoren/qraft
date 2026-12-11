//! 文本编辑器工作区：多标签、打开/保存、语法高亮与查找替换。
//!
//! 活动标签的正文始终存放在 `ToolState` 的 `input`（`TextArea` 直接编辑它），
//! 非活动标签存放在这里；切换/关闭标签时把活动正文写回快照，避免双缓冲不一致。

use std::path::{Path, PathBuf};

use rune::{FileDialogOptions, TextEdit, Tx};
use rune_kit::syntax::Highlighter;

use crate::app::QraftApp;
use crate::i18n::bi;

/// 一个打开的文件标签。
pub struct EditorTab {
    pub path: Option<PathBuf>,
    pub name: String,
    /// 非活动标签的快照正文；活动标签以 `ToolState::input` 为准。
    pub text: String,
    /// 最近一次保存的正文，用于脏标记。
    pub saved: String,
}

impl EditorTab {
    fn untitled(index: usize, lang: crate::i18n::Lang) -> Self {
        Self {
            path: None,
            name: format!("{} {index}", bi(lang, "未命名", "Untitled")),
            text: String::new(),
            saved: String::new(),
        }
    }

    pub fn dirty(&self, active_text: Option<&str>) -> bool {
        active_text.map_or(self.text.as_str(), |text| text) != self.saved
    }
}

/// 查找/替换选项。
// 选项各自独立组合，拆枚举只会让状态切换更啰嗦。
#[allow(clippy::struct_excessive_bools)]
pub struct FindOptions {
    pub open: bool,
    pub query: TextEdit,
    pub replace: TextEdit,
    pub case_sensitive: bool,
    pub whole_word: bool,
    pub regex: bool,
    pub show_replace: bool,
}

impl Default for FindOptions {
    fn default() -> Self {
        Self {
            open: false,
            query: TextEdit::new(""),
            replace: TextEdit::new(""),
            case_sensitive: false,
            whole_word: false,
            regex: false,
            show_replace: false,
        }
    }
}

/// 编辑器工作区。
pub struct EditorWorkspace {
    pub tabs: Vec<EditorTab>,
    pub active: usize,
    /// 启动时是否已从 prefs 恢复过标签。
    pub restored: bool,
    pub find: FindOptions,
    pub highlighter: Highlighter,
}

impl Default for EditorWorkspace {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active: 0,
            restored: false,
            find: FindOptions::default(),
            highlighter: Highlighter::builtin(),
        }
    }
}

impl EditorWorkspace {
    pub fn active_tab(&self) -> Option<&EditorTab> {
        self.tabs.get(self.active)
    }

    /// 把活动正文写回当前标签快照。
    pub fn stash(&mut self, text: &str) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.text = text.to_string();
        }
    }
}

/// 首次进入工具时恢复上次打开的标签；没有则建一个未命名标签。
pub fn ensure_restored(app: &mut QraftApp) {
    if app.editor.restored {
        return;
    }
    app.editor.restored = true;
    let paths = app.prefs.editor_tabs.clone();
    let mut restored = Vec::new();
    for path in &paths {
        if let Ok(text) = std::fs::read_to_string(path) {
            restored.push((PathBuf::from(path), text));
        }
    }
    if restored.is_empty() {
        new_tab(app);
        return;
    }
    for (path, text) in restored {
        app.editor.tabs.push(tab_for_path(path, text, app.lang));
    }
    app.editor.active = app.prefs.editor_active.min(app.editor.tabs.len() - 1);
    let text = app.editor.tabs[app.editor.active].text.clone();
    let path = app.editor.tabs[app.editor.active].path.clone();
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new(text);
    state.file = path;
}

fn tab_for_path(path: PathBuf, text: String, _lang: crate::i18n::Lang) -> EditorTab {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    EditorTab {
        saved: text.clone(),
        path: Some(path),
        name,
        text,
    }
}

/// 打开（或聚焦已打开的）文件标签。
pub fn open_path(app: &mut QraftApp, path: PathBuf, text: String) {
    stash_active(app);
    if let Some(index) = app
        .editor
        .tabs
        .iter()
        .position(|tab| tab.path.as_deref() == Some(path.as_path()))
    {
        app.editor.active = index;
        let text = app.editor.tabs[index].text.clone();
        let path = app.editor.tabs[index].path.clone();
        let state = app.tool_state("text_editor");
        state.input = TextEdit::new(text);
        state.file = path;
        sync_prefs(app);
        return;
    }
    app.editor
        .tabs
        .push(tab_for_path(path, text.clone(), app.lang));
    app.editor.active = app.editor.tabs.len() - 1;
    let path = app.editor.tabs[app.editor.active].path.clone();
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new(text);
    state.file = path;
    sync_prefs(app);
}

/// 新建空白标签。
pub fn new_tab(app: &mut QraftApp) {
    stash_active(app);
    let index = app.editor.tabs.len() + 1;
    app.editor.tabs.push(EditorTab::untitled(index, app.lang));
    app.editor.active = app.editor.tabs.len() - 1;
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new("");
    state.file = None;
    sync_prefs(app);
}

/// 切换活动标签。
pub fn switch(app: &mut QraftApp, index: usize) {
    if index >= app.editor.tabs.len() || index == app.editor.active {
        return;
    }
    stash_active(app);
    app.editor.active = index;
    let text = app.editor.tabs[index].text.clone();
    let path = app.editor.tabs[index].path.clone();
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new(text);
    state.file = path;
    sync_prefs(app);
}

/// 关闭标签；返回是否仍有标签（不存在时 false）。
pub fn close_tab(app: &mut QraftApp, index: usize) -> bool {
    if index >= app.editor.tabs.len() {
        return !app.editor.tabs.is_empty();
    }
    app.editor.tabs.remove(index);
    if app.editor.tabs.is_empty() {
        new_tab(app);
        return false;
    }
    if app.editor.active >= index {
        app.editor.active = app.editor.active.saturating_sub(1);
    }
    app.editor.active = app.editor.active.min(app.editor.tabs.len() - 1);
    let text = app.editor.tabs[app.editor.active].text.clone();
    let path = app.editor.tabs[app.editor.active].path.clone();
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new(text);
    state.file = path;
    sync_prefs(app);
    true
}

/// 当前活动标签的正文（以 `ToolState` 为准）。
pub fn current_text(app: &QraftApp) -> String {
    app.tools
        .get("text_editor")
        .map_or_else(String::new, |state| state.input.text.clone())
}

/// 保存活动标签；无路径时弹出另存为。
pub fn save_active(app: &mut QraftApp, tx: &mut Tx) {
    let text = current_text(app);
    let path = app.editor.active_tab().and_then(|tab| tab.path.clone());
    if let Some(path) = path {
        if let Err(error) = std::fs::write(&path, &text) {
            app.notify_error(
                bi(app.lang, "保存失败", "Save failed").to_string(),
                error.to_string(),
            );
            return;
        }
        if let Some(tab) = app.editor.tabs.get_mut(app.editor.active) {
            tab.saved.clone_from(&text);
        }
        app.notify(
            bi(app.lang, "已保存", "Saved").to_string(),
            path.display().to_string(),
        );
        return;
    }
    let options = FileDialogOptions {
        title: bi(app.lang, "保存文本文件", "Save text file").to_string(),
        file_name: Some("untitled.txt".to_string()),
        ..FileDialogOptions::default()
    }
    .filter("Text", &["txt", "md", "json", "yaml", "toml", "xml", "rs"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        if let Ok(Some(path)) = result {
            let text = current_text(app);
            if let Err(error) = std::fs::write(&path, &text) {
                app.notify_error(
                    bi(app.lang, "保存失败", "Save failed").to_string(),
                    error.to_string(),
                );
                return;
            }
            if let Some(tab) = app.editor.tabs.get_mut(app.editor.active) {
                tab.path = Some(path.clone());
                tab.name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                tab.saved = text;
            }
            sync_prefs(app);
            app.notify(
                bi(app.lang, "已保存", "Saved").to_string(),
                path.display().to_string(),
            );
        }
    });
}

/// 另存为：始终弹窗。
pub fn save_as(app: &QraftApp, tx: &mut Tx) {
    let options = FileDialogOptions {
        title: bi(app.lang, "另存为", "Save as").to_string(),
        file_name: Some("untitled.txt".to_string()),
        ..FileDialogOptions::default()
    }
    .filter("Text", &["txt", "md", "json", "yaml", "toml", "xml", "rs"]);
    tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
        if let Ok(Some(path)) = result {
            let text = current_text(app);
            if let Err(error) = std::fs::write(&path, &text) {
                app.notify_error(
                    bi(app.lang, "保存失败", "Save failed").to_string(),
                    error.to_string(),
                );
                return;
            }
            if let Some(tab) = app.editor.tabs.get_mut(app.editor.active) {
                tab.path = Some(path.clone());
                tab.name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                tab.saved = text;
            }
            sync_prefs(app);
        }
    });
}

fn stash_active(app: &mut QraftApp) {
    let text = current_text(app);
    app.editor.stash(&text);
}

fn sync_prefs(app: &mut QraftApp) {
    app.prefs.editor_tabs = app
        .editor
        .tabs
        .iter()
        .filter_map(|tab| tab.path.as_ref().map(|path| path.display().to_string()))
        .collect();
    app.prefs.editor_active = app.editor.active;
    app.prefs.save();
}

/// 当前查找匹配器；空查询返回 `None`，非法正则返回错误。
pub fn matcher(app: &QraftApp) -> Result<Option<regex::Regex>, String> {
    let query = app.editor.find.query.text.trim();
    if query.is_empty() {
        return Ok(None);
    }
    let mut pattern = if app.editor.find.regex {
        query.to_string()
    } else {
        regex::escape(query)
    };
    if app.editor.find.whole_word {
        pattern = format!(r"\b(?:{pattern})\b");
    }
    regex::RegexBuilder::new(&pattern)
        .case_insensitive(!app.editor.find.case_sensitive)
        .build()
        .map(Some)
        .map_err(|error| error.to_string())
}

/// 全部匹配范围。
pub fn matches(app: &QraftApp) -> Result<Vec<(usize, usize)>, String> {
    let Some(matcher) = matcher(app)? else {
        return Ok(Vec::new());
    };
    Ok(matcher
        .find_iter(&current_text(app))
        .map(|found| (found.start(), found.end()))
        .collect())
}

/// 跳到下一个 / 上一个匹配并选中。
pub fn find_step(app: &mut QraftApp, forward: bool) {
    let Ok(ranges) = matches(app) else {
        return;
    };
    if ranges.is_empty() {
        return;
    }
    let state = app.tool_state("text_editor");
    let caret = state.input.focus.min(state.input.text.len());
    let index = if forward {
        ranges
            .iter()
            .position(|&(start, _)| start >= caret)
            .unwrap_or(0)
    } else {
        ranges
            .iter()
            .rposition(|&(_, end)| end <= caret)
            .unwrap_or(ranges.len() - 1)
    };
    let (start, end) = ranges[index];
    state.input.anchor = start;
    state.input.focus = end;
    state.input.focused = true;
}

/// 替换当前选中（不是匹配则先跳到下一个）；返回替换次数。
pub fn replace_current(app: &mut QraftApp) -> usize {
    let Ok(Some(matcher)) = matcher(app) else {
        return 0;
    };
    let replacement = app.editor.find.replace.text.clone();
    let state = app.tool_state("text_editor");
    let (start, end) = (
        state.input.anchor.min(state.input.focus),
        state.input.anchor.max(state.input.focus),
    );
    let selected = state.input.text.get(start..end).unwrap_or("");
    if !selected.is_empty() && matcher.is_match(selected) {
        let mut next = String::with_capacity(state.input.text.len());
        next.push_str(&state.input.text[..start]);
        next.push_str(&replacement);
        next.push_str(&state.input.text[end..]);
        state.input = TextEdit::new(next);
        state.input.anchor = start + replacement.len();
        state.input.focus = state.input.anchor;
        state.input.focused = true;
        return 1;
    }
    find_step(app, true);
    0
}

/// 替换全部匹配；返回替换次数。
pub fn replace_all(app: &mut QraftApp) -> usize {
    let Ok(Some(matcher)) = matcher(app) else {
        return 0;
    };
    let replacement = app.editor.find.replace.text.clone();
    let text = current_text(app);
    let count = matcher.find_iter(&text).count();
    if count == 0 {
        return 0;
    }
    let next = matcher
        .replace_all(&text, regex::NoExpand(&replacement))
        .into_owned();
    app.tool_state("text_editor").input = TextEdit::new(next);
    count
}

/// 按扩展名取语法高亮语言（rune-kit 的命名）。
pub fn language_for(path: Option<&Path>) -> Option<&'static str> {
    rune_kit::syntax::lang_for_path(path?.to_str()?)
}
