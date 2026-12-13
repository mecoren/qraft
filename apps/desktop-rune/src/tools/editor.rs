//! 文本编辑器工作区：多标签、打开/保存、语法高亮与查找替换。
//!
//! 活动标签的正文始终存放在 `ToolState` 的 `input`（`TextArea` 直接编辑它），
//! 非活动标签存放在这里；切换/关闭标签时把活动正文写回快照，避免双缓冲不一致。

use std::path::{Path, PathBuf};

use rune::{FileDialogOptions, TextEdit, Tx};
use rune_kit::syntax::Highlighter;

use crate::app::QraftApp;
use crate::i18n::bi;
use crate::tools::editor_tree::FolderTree;

/// 一个打开的文件标签。
pub struct EditorTab {
    pub path: Option<PathBuf>,
    pub name: String,
    /// 非活动标签的快照正文；活动标签以 `ToolState::input` 为准。
    pub text: String,
    /// 最近一次保存的正文，用于脏标记。
    pub saved: String,
    /// 上次读/写磁盘时的 mtime（外部修改探测基准）。
    pub mtime: Option<std::time::SystemTime>,
}

impl EditorTab {
    fn untitled(index: usize, lang: crate::i18n::Lang) -> Self {
        Self {
            path: None,
            name: format!("{} {index}", bi(lang, "未命名", "Untitled")),
            text: String::new(),
            saved: String::new(),
            mtime: None,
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
    /// 左栏文件夹树（多根、懒加载）。
    pub tree: FolderTree,
    /// 等待确认保存的关闭请求（标签下标）。
    pub pending_close: Option<usize>,
    /// 活动文件在磁盘上被修改时待处理的路径。
    pub external_change: Option<PathBuf>,
    /// 上次 mtime 轮询时间（2s 节流）。
    pub mtime_checked: Option<std::time::Instant>,
    /// 「全部标签」下拉是否展开。
    pub tabs_menu_open: bool,
}

impl Default for EditorWorkspace {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            active: 0,
            restored: false,
            find: FindOptions::default(),
            highlighter: Highlighter::builtin(),
            tree: FolderTree::default(),
            pending_close: None,
            external_change: None,
            mtime_checked: None,
            tabs_menu_open: false,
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
    restore_tree(app);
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

/// 从 prefs 恢复文件夹根与展开集合。
fn restore_tree(app: &mut QraftApp) {
    for folder in app.prefs.editor_folders.clone() {
        app.editor.tree.add_root(Path::new(&folder));
    }
    let expanded = app.prefs.editor_expanded.iter().map(PathBuf::from);
    app.editor.tree.restore_expanded(expanded);
    app.editor.tree.refresh();
}

/// 打开文件夹：加入左栏树，根目录展开并预读一层。
pub fn open_folder(app: &QraftApp, tx: &mut Tx) {
    let options = FileDialogOptions {
        title: bi(app.lang, "打开文件夹", "Open folder").to_string(),
        ..FileDialogOptions::default()
    };
    tx.open_folder(
        options,
        |app: &mut QraftApp, result: rune::FileDialogResult, _tx: &mut Tx| {
            if let Ok(Some(path)) = result {
                add_root(app, &path);
            }
        },
    );
}

fn add_root(app: &mut QraftApp, path: &Path) {
    app.editor.tree.add_root(path);
    sync_tree_prefs(app);
}

/// 关闭一个文件夹根（已打开的标签不受影响）。
pub fn close_root(app: &mut QraftApp, path: &Path) {
    app.editor.tree.remove_root(path);
    sync_tree_prefs(app);
}

/// 点击树行：目录切换展开；文件在编辑器标签中打开。
pub fn toggle_row(app: &mut QraftApp, path: PathBuf, is_dir: bool) {
    if is_dir {
        app.editor.tree.toggle(&path);
        sync_tree_prefs(app);
        return;
    }
    match std::fs::read_to_string(&path) {
        Ok(text) => open_path(app, path, text),
        Err(error) => app.notify_error(
            bi(app.lang, "无法打开文件", "Cannot open file").to_string(),
            error.to_string(),
        ),
    }
}

/// 把文件夹根与展开集合写回 prefs。
fn sync_tree_prefs(app: &mut QraftApp) {
    app.prefs.editor_folders = app
        .editor
        .tree
        .roots()
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    app.prefs.editor_expanded = app
        .editor
        .tree
        .expanded_dirs()
        .iter()
        .map(|path| path.display().to_string())
        .collect();
    app.prefs.save();
}

/// 树内输入模态的三种用途。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreePromptKind {
    NewFile,
    NewFolder,
    Rename,
}

/// 新建 / 重命名的输入状态。
pub struct TreePrompt {
    /// 模态是否打开；关闭时保留输入内容不影响渲染。
    pub open: bool,
    pub kind: TreePromptKind,
    /// 新建时的父目录 / 重命名时的父目录缓存。
    pub parent: PathBuf,
    /// 重命名的原始路径。
    pub target: Option<PathBuf>,
    pub input: TextEdit,
    pub error: Option<String>,
}

impl Default for TreePrompt {
    fn default() -> Self {
        Self {
            open: false,
            kind: TreePromptKind::NewFile,
            parent: PathBuf::new(),
            target: None,
            input: TextEdit::new(""),
            error: None,
        }
    }
}

/// 打开「新建文件 / 新建文件夹」输入框（右键菜单入口）。
pub fn begin_create(app: &mut QraftApp, parent: PathBuf, is_dir: bool, tx: &mut Tx) {
    app.editor.tree.expand(&parent);
    let kind = if is_dir {
        TreePromptKind::NewFolder
    } else {
        TreePromptKind::NewFile
    };
    app.tree_prompt = TreePrompt {
        open: true,
        kind,
        parent,
        target: None,
        input: TextEdit::new(""),
        error: None,
    };
    tx.focus_when_shown("tree-prompt-input", true);
}

/// 打开「重命名」输入框，预填当前名称并选中。
pub fn begin_rename(app: &mut QraftApp, path: PathBuf, tx: &mut Tx) {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let mut input = TextEdit::new(&name);
    input.set_selection(0, name.len());
    app.tree_prompt = TreePrompt {
        open: true,
        kind: TreePromptKind::Rename,
        parent: path.parent().unwrap_or_else(|| Path::new("")).to_path_buf(),
        target: Some(path),
        input,
        error: None,
    };
    tx.focus_when_shown("tree-prompt-input", true);
}

/// 确认输入：新建并打开文件 / 创建目录 / 重命名（含打开标签的路径迁移）。
pub fn confirm_prompt(app: &mut QraftApp) {
    if !app.tree_prompt.open {
        return;
    }
    let name = app.tree_prompt.input.text.trim().to_string();
    if name.is_empty() {
        app.tree_prompt.error =
            Some(bi(app.lang, "名称不能为空", "Name cannot be empty").to_string());
        return;
    }
    let kind = app.tree_prompt.kind;
    let parent = app.tree_prompt.parent.clone();
    let target = app.tree_prompt.target.clone();
    let result = match kind {
        TreePromptKind::NewFile | TreePromptKind::NewFolder => {
            let is_dir = kind == TreePromptKind::NewFolder;
            crate::tools::editor_tree::create_entry(&app.editor.tree, &parent, &name, is_dir).map(
                |path| {
                    app.editor.tree.expand(&parent);
                    if !is_dir {
                        open_path(app, path, String::new());
                    }
                },
            )
        }
        TreePromptKind::Rename => {
            let Some(old) = target else {
                return;
            };
            crate::tools::editor_tree::rename_entry(&app.editor.tree, &old, &name).map(|new| {
                retarget_tabs(app, &old, &new);
                app.editor.tree.retarget(&old, &new);
                app.editor.tree.prune();
            })
        }
    };
    match result {
        Ok(()) => {
            app.editor.tree.refresh();
            sync_tree_prefs(app);
            app.tree_prompt.open = false;
            app.tree_prompt.error = None;
        }
        Err(error) => {
            app.tree_prompt.error = Some(tree_error(app.lang, &error));
        }
    }
}

/// 取消输入模态。
pub fn cancel_prompt(app: &mut QraftApp) {
    app.tree_prompt.open = false;
}

/// 请求删除条目（弹确认框）。
pub fn request_delete(app: &mut QraftApp, path: PathBuf, is_dir: bool) {
    app.tree_delete = Some((path, is_dir));
}

/// 确认删除；非空目录返回错误提示，不递归删除。
pub fn confirm_delete(app: &mut QraftApp) {
    let Some((path, is_dir)) = app.tree_delete.take() else {
        return;
    };
    match crate::tools::editor_tree::delete_entry(&app.editor.tree, &path, is_dir) {
        Ok(()) => {
            app.editor.tree.prune();
            app.editor.tree.refresh();
            sync_tree_prefs(app);
        }
        Err(error) => app.notify_error(
            bi(app.lang, "删除失败", "Delete failed").to_string(),
            tree_error(app.lang, &error),
        ),
    }
}

/// 取消删除。
pub fn cancel_delete(app: &mut QraftApp) {
    app.tree_delete = None;
}

/// 重命名后把打开标签的路径从旧前缀迁到新前缀。
fn retarget_tabs(app: &mut QraftApp, old: &Path, new: &Path) {
    let mut active_path = None;
    for (index, tab) in app.editor.tabs.iter_mut().enumerate() {
        let Some(path) = tab.path.clone() else {
            continue;
        };
        let next = if path == old {
            Some(new.to_path_buf())
        } else {
            path.strip_prefix(old)
                .ok()
                .map(|relative| new.join(relative))
        };
        let Some(next) = next else {
            continue;
        };
        tab.path = Some(next.clone());
        tab.name = next.file_name().map_or_else(
            || next.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        if index == app.editor.active {
            active_path = Some(next);
        }
    }
    if let Some(path) = active_path {
        app.tool_state("text_editor").file = Some(path);
    }
}

/// 把树操作的错误码转成用户可读文案。
fn tree_error(lang: crate::i18n::Lang, error: &str) -> String {
    match error {
        "ERR_ALREADY_EXISTS" => bi(
            lang,
            "同名文件或文件夹已存在",
            "A file or folder with that name already exists",
        ),
        "ERR_DIR_NOT_EMPTY" => bi(
            lang,
            "文件夹不为空，无法删除",
            "The folder is not empty and cannot be deleted",
        ),
        "ERR_EMPTY_NAME" => bi(lang, "名称不能为空", "Name cannot be empty"),
        "ERR_INVALID_NAME" => bi(
            lang,
            "名称不能包含路径分隔符",
            "Name cannot contain path separators",
        ),
        "ERR_OUTSIDE_ROOT" => bi(
            lang,
            "目标不在已打开的文件夹内",
            "The target is outside the open folder",
        ),
        "ERR_NO_PARENT" => bi(lang, "无法定位父目录", "Cannot locate the parent folder"),
        _ => error,
    }
    .to_string()
}

fn tab_for_path(path: PathBuf, text: String, _lang: crate::i18n::Lang) -> EditorTab {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
    let mtime = file_mtime(&path);
    EditorTab {
        saved: text.clone(),
        path: Some(path),
        name,
        text,
        mtime,
    }
}

/// 读取文件 mtime（失败返回 `None`，外部修改探测随即跳过该文件）。
fn file_mtime(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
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
        app.editor.external_change = None;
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

/// 标签达到该数量时显示「全部标签」下拉。
///
/// 声明式布局读不到标签条的实际宽度，因此用数量阈值作为确定性判据；
/// 下拉是横向滚动的补充入口，不替代原有标签条。
pub const TAB_OVERFLOW_THRESHOLD: usize = 6;

/// 是否显示「全部标签」下拉。
#[must_use]
pub fn tab_overflow_visible(count: usize) -> bool {
    count >= TAB_OVERFLOW_THRESHOLD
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
    app.editor.external_change = None;
    let text = app.editor.tabs[index].text.clone();
    let path = app.editor.tabs[index].path.clone();
    let state = app.tool_state("text_editor");
    state.input = TextEdit::new(text);
    state.file = path;
    sync_prefs(app);
}

/// 第一个有未保存修改的标签（窗口关闭流程逐个确认）。
pub fn first_dirty_tab(app: &QraftApp) -> Option<usize> {
    let active_text = app
        .tools
        .get("text_editor")
        .map(|state| state.input.text.as_str());
    app.editor
        .tabs
        .iter()
        .enumerate()
        .find(|(index, tab)| {
            tab.dirty(if *index == app.editor.active {
                active_text
            } else {
                None
            })
        })
        .map(|(index, _)| index)
}

/// 窗口关闭流程：继续提示下一个脏标签，全部处理完后关闭窗口。
fn advance_close_request(app: &mut QraftApp) {
    if !app.close_requested {
        return;
    }
    if let Some(index) = first_dirty_tab(app) {
        app.editor.pending_close = Some(index);
        return;
    }
    app.close_requested = false;
    if let Some(handle) = &app.handle {
        handle.close();
    }
}

/// 关闭标签前检查脏状态：干净则立即关闭，脏则挂起等待确认。
///
/// 返回 `true` 表示已关闭；`false` 表示等待确认或下标无效。
pub fn request_close(app: &mut QraftApp, index: usize) -> bool {
    if index >= app.editor.tabs.len() {
        return false;
    }
    let active_text = if index == app.editor.active {
        Some(current_text(app))
    } else {
        None
    };
    let dirty = app.editor.tabs[index].dirty(active_text.as_deref());
    if dirty {
        app.editor.pending_close = Some(index);
        return false;
    }
    close_tab(app, index);
    advance_close_request(app);
    true
}

/// 保存并关闭挂起的标签；无路径时先弹「另存为」。
pub fn save_and_close(app: &mut QraftApp, tx: &mut Tx) {
    let Some(index) = app.editor.pending_close.take() else {
        return;
    };
    if index >= app.editor.tabs.len() {
        return;
    }
    let active = index == app.editor.active;
    let text = if active {
        current_text(app)
    } else {
        app.editor.tabs[index].text.clone()
    };
    if let Some(path) = app.editor.tabs[index].path.clone() {
        if let Some(conflict) = save_conflict(app, index) {
            app.editor.pending_close = Some(index);
            app.editor.external_change = Some(conflict);
            app.notify_error(
                bi(app.lang, "保存被阻止", "Save blocked").to_string(),
                bi(
                    app.lang,
                    "文件已在磁盘上修改：请先重新加载，或取消关闭后点「忽略」",
                    "File changed on disk: reload first, or cancel and choose Ignore",
                )
                .to_string(),
            );
            return;
        }
        if let Err(error) = std::fs::write(&path, &text) {
            app.editor.pending_close = Some(index);
            app.notify_error(
                bi(app.lang, "保存失败", "Save failed").to_string(),
                error.to_string(),
            );
            return;
        }
        if let Some(tab) = app.editor.tabs.get_mut(index) {
            tab.saved = text;
            tab.mtime = file_mtime(&path);
        }
        close_tab(app, index);
        advance_close_request(app);
        return;
    }
    let suggested = app.editor.tabs[index].name.clone();
    let options = FileDialogOptions {
        title: bi(app.lang, "保存文本文件", "Save text file").to_string(),
        file_name: Some(suggested),
        ..FileDialogOptions::default()
    }
    .filter("Text", &["txt", "md", "json", "yaml", "toml", "xml", "rs"]);
    tx.save_file(
        options,
        move |app: &mut QraftApp, result: rune::FileDialogResult, _tx: &mut Tx| {
            let Ok(Some(path)) = result else {
                app.editor.pending_close = Some(index);
                return;
            };
            if index >= app.editor.tabs.len() {
                return;
            }
            if let Err(error) = std::fs::write(&path, &text) {
                app.editor.pending_close = Some(index);
                app.notify_error(
                    bi(app.lang, "保存失败", "Save failed").to_string(),
                    error.to_string(),
                );
                return;
            }
            if let Some(tab) = app.editor.tabs.get_mut(index) {
                tab.path = Some(path.clone());
                tab.name = path.file_name().map_or_else(
                    || path.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                tab.saved = text;
                tab.mtime = file_mtime(&path);
            }
            close_tab(app, index);
            advance_close_request(app);
        },
    );
}

/// 放弃修改并关闭挂起的标签。
pub fn discard_close(app: &mut QraftApp) {
    let Some(index) = app.editor.pending_close.take() else {
        return;
    };
    close_tab(app, index);
    advance_close_request(app);
}

/// 取消关闭（保留草稿）。
pub fn cancel_close(app: &mut QraftApp) {
    app.close_requested = false;
    app.editor.pending_close = None;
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

/// 保存前冲突校验：磁盘内容已被外部改写（或删除）时返回冲突路径。
///
/// 只比较内容：仅 mtime 变化（touch / 保存事件）不算冲突，由调用方刷新基准。
fn save_conflict(app: &QraftApp, index: usize) -> Option<PathBuf> {
    let tab = app.editor.tabs.get(index)?;
    let path = tab.path.clone()?;
    let expected = tab.mtime?;
    let current = file_mtime(&path);
    if current == Some(expected) {
        return None;
    }
    match std::fs::read_to_string(&path) {
        Ok(disk) if disk != tab.saved => Some(path),
        Ok(_) => None,
        Err(_) => Some(path),
    }
}

/// 保存活动标签；无路径时弹出另存为。
pub fn save_active(app: &mut QraftApp, tx: &mut Tx) {
    let text = current_text(app);
    let path = app.editor.active_tab().and_then(|tab| tab.path.clone());
    if let Some(path) = path {
        if let Some(conflict) = save_conflict(app, app.editor.active) {
            app.editor.external_change = Some(conflict);
            app.notify_error(
                bi(app.lang, "保存被阻止", "Save blocked").to_string(),
                bi(
                    app.lang,
                    "文件已在磁盘上修改：请先重新加载，或点「忽略」后再保存覆盖",
                    "File changed on disk: reload first, or Ignore and save again to overwrite",
                )
                .to_string(),
            );
            return;
        }
        if let Err(error) = std::fs::write(&path, &text) {
            app.notify_error(
                bi(app.lang, "保存失败", "Save failed").to_string(),
                error.to_string(),
            );
            return;
        }
        if let Some(tab) = app.editor.tabs.get_mut(app.editor.active) {
            tab.saved.clone_from(&text);
            tab.mtime = file_mtime(&path);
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
                tab.mtime = file_mtime(&path);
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
                tab.mtime = file_mtime(&path);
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

/// 字节偏移对齐到字符边界（输入来自指针命中或外部调用时防御越界）。
fn char_boundary(text: &str, offset: usize) -> usize {
    let mut offset = offset.min(text.len());
    while offset > 0 && !text.is_char_boundary(offset) {
        offset -= 1;
    }
    offset
}

/// 词字符：字母 / 数字 / 下划线（CJK 由 `is_alphanumeric` 覆盖）。
fn is_word_char(ch: char) -> bool {
    ch.is_alphanumeric() || ch == '_'
}

/// 光标所在词（或光标旁的单个字符）的字节区间。
#[must_use]
pub fn word_range_at(text: &str, offset: usize) -> std::ops::Range<usize> {
    let offset = char_boundary(text, offset);
    let after = text[offset..].chars().next();
    let before = text[..offset].chars().next_back();

    if after.is_some_and(is_word_char) || before.is_some_and(is_word_char) {
        let mut start = offset;
        while let Some(ch) = text[..start].chars().next_back() {
            if !is_word_char(ch) {
                break;
            }
            start -= ch.len_utf8();
        }
        let mut end = offset;
        while let Some(ch) = text[end..].chars().next() {
            if !is_word_char(ch) {
                break;
            }
            end += ch.len_utf8();
        }
        return start..end;
    }

    match (after, before) {
        (Some(ch), _) => offset..offset + ch.len_utf8(),
        (None, Some(ch)) => offset - ch.len_utf8()..offset,
        (None, None) => offset..offset,
    }
}

/// 文本中某个片段的全部非重叠匹配，最多 `limit` 条。
#[must_use]
pub fn occurrence_ranges(text: &str, needle: &str, limit: usize) -> Vec<std::ops::Range<usize>> {
    if needle.is_empty() || limit == 0 {
        return Vec::new();
    }
    let mut ranges = Vec::new();
    for (start, _) in text.match_indices(needle) {
        ranges.push(start..start + needle.len());
        if ranges.len() >= limit {
            break;
        }
    }
    ranges
}

/// 包含 `start..end` 中所有字符的整行区间（行尾换行符一并包含）。
///
/// 选区结束在下一行行首时，不把下一行算进来；最后一行没有换行时区间到
/// 文本末尾。删除 / 复制 / 移动 / 注释共用这一口径。
#[must_use]
pub fn line_block_range(text: &str, start: usize, end: usize) -> std::ops::Range<usize> {
    let start = char_boundary(text, start);
    let end = char_boundary(text, end.max(start));
    let block_start = text[..start].rfind('\n').map_or(0, |index| index + 1);
    let last = if end > start { end - 1 } else { end };
    let block_end = text[last..]
        .find('\n')
        .map_or(text.len(), |index| last + index + 1);
    block_start..block_end
}

/// 把活动行块与上一行 / 下一行交换。
///
/// 返回 `(被替换区间, 替换文本, 交换后光标在替换文本内的偏移)`。最后一行
/// 没有换行时按“交换行内容”补一个换行，避免把两行粘成一行。
#[must_use]
pub fn move_line_block(
    text: &str,
    offset: usize,
    up: bool,
) -> Option<(std::ops::Range<usize>, String, usize)> {
    let offset = char_boundary(text, offset);
    let block = line_block_range(text, offset, offset);
    if block.is_empty() {
        return None;
    }
    let block_text = &text[block.clone()];
    let relative = offset - block.start;

    if up {
        if block.start == 0 {
            return None;
        }
        let prev_start = text[..block.start - 1]
            .rfind('\n')
            .map_or(0, |index| index + 1);
        let prev_text = &text[prev_start..block.start];
        let swapped = if block_text.ends_with('\n') {
            format!("{block_text}{prev_text}")
        } else {
            let prev_body = prev_text.strip_suffix('\n').unwrap_or(prev_text);
            format!("{block_text}\n{prev_body}")
        };
        Some((prev_start..block.end, swapped, relative))
    } else {
        if block.end >= text.len() {
            return None;
        }
        let next_end = text[block.end..]
            .find('\n')
            .map_or(text.len(), |index| block.end + index + 1);
        let next_text = &text[block.end..next_end];
        let (swapped, cursor) = if next_text.ends_with('\n') {
            (
                format!("{next_text}{block_text}"),
                next_text.len() + relative,
            )
        } else {
            let block_body = block_text.strip_suffix('\n')?;
            (
                format!("{next_text}\n{block_body}"),
                next_text.len() + 1 + relative,
            )
        };
        Some((block.start..next_end, swapped, cursor))
    }
}

/// 行注释 token（按编辑器语言 id）；没有行注释语法的语言返回 `None`。
#[must_use]
pub fn line_comment_token(language: &str) -> Option<&'static str> {
    Some(match language {
        "rust" | "javascript" | "typescript" | "c" | "cpp" | "csharp" | "java" | "go" | "swift"
        | "kotlin" | "dart" | "php" | "scala" | "objective-c" | "fsharp" | "proto" | "pascal"
        | "graphql" | "hcl" => "//",
        "python" | "ruby" | "shell" | "perl" | "r" | "toml" | "yaml" | "dockerfile"
        | "powershell" | "julia" | "elixir" => "#",
        "sql" | "lua" => "--",
        "ini" | "clojure" => ";",
        "vb" => "'",
        "bat" => "REM",
        _ => return None,
    })
}

/// 切换整行注释：全部已注释时去掉 token，否则给每个非空行加 token。
///
/// 返回 `(原行块区间, 替换文本)`；替换后调用方按新文本长度重设选区。
#[must_use]
pub fn toggle_line_comments(
    text: &str,
    start: usize,
    end: usize,
    token: &str,
) -> Option<(std::ops::Range<usize>, String)> {
    if token.is_empty() {
        return None;
    }
    let block = line_block_range(text, start, end);
    let block_text = &text[block.clone()];
    if block_text.trim().is_empty() {
        return None;
    }

    let mut all_commented = true;
    for line in block_text.split_inclusive('\n') {
        let body = line.strip_suffix('\n').unwrap_or(line);
        let rest = body.trim_start();
        if rest.trim().is_empty() {
            continue;
        }
        if !rest.starts_with(token) {
            all_commented = false;
            break;
        }
    }

    let mut out = String::with_capacity(block_text.len() + 8);
    for line in block_text.split_inclusive('\n') {
        let (body, newline) = line
            .strip_suffix('\n')
            .map_or((line, ""), |body| (body, "\n"));
        let leading = body.len() - body.trim_start().len();
        if body.trim().is_empty() {
            out.push_str(line);
        } else if all_commented {
            let rest = &body[leading..];
            if let Some(after_token) = rest.strip_prefix(token) {
                out.push_str(&body[..leading]);
                out.push_str(after_token.strip_prefix(' ').unwrap_or(after_token));
            } else {
                out.push_str(body);
            }
            out.push_str(newline);
        } else {
            out.push_str(&body[..leading]);
            out.push_str(token);
            out.push(' ');
            out.push_str(&body[leading..]);
            out.push_str(newline);
        }
    }
    Some((block, out))
}

/// 选中全部出现（`Ctrl+Shift+L`）：无选区时先选词，最多 `10_000` 处。
pub fn select_all_occurrences(edit: &mut TextEdit) -> bool {
    let (start, end) = edit.range();
    let (start, end) = if start == end {
        let word = word_range_at(&edit.text, start);
        (word.start, word.end)
    } else {
        (start, end)
    };
    if start == end {
        return false;
    }
    let needle = edit.text[start..end].to_string();
    let ranges = occurrence_ranges(&edit.text, &needle, 10_000);
    if ranges.is_empty() {
        return false;
    }
    edit.clear_extra_carets();
    edit.set_selection(ranges[0].start, ranges[0].end);
    for range in &ranges[1..] {
        edit.add_selection(range.start, range.end);
    }
    edit.focused = true;
    true
}

/// 删除活动行块（`Ctrl+Shift+K`）。
pub fn delete_line(edit: &mut TextEdit) -> bool {
    let (start, end) = edit.range();
    let block = line_block_range(&edit.text, start, end);
    if block.is_empty() {
        return false;
    }
    edit.clear_extra_carets();
    edit.set_selection(block.start, block.end);
    edit.insert("");
    let at = block.start.min(edit.text.len());
    edit.set_caret(at);
    edit.focused = true;
    true
}

/// 复制活动行块（`Ctrl+Shift+D`）；最后一行没有换行时补一个换行，避免粘连。
pub fn duplicate_line(edit: &mut TextEdit) -> bool {
    let (start, end) = edit.range();
    let block = line_block_range(&edit.text, start, end);
    if block.is_empty() {
        return false;
    }
    let block_text = edit.text[block.clone()].to_string();
    let relative = start - block.start;
    let (inserted, cursor) = if block_text.ends_with('\n') {
        (
            format!("{block_text}{block_text}"),
            block_text.len() + relative,
        )
    } else {
        (
            format!("{block_text}\n{block_text}"),
            block_text.len() + 1 + relative,
        )
    };
    edit.clear_extra_carets();
    edit.set_selection(block.start, block.end);
    edit.insert(&inserted);
    let at = (block.start + cursor).min(edit.text.len());
    edit.set_caret(at);
    edit.focused = true;
    true
}

/// 上移 / 下移活动行块（`Alt+↑/↓`）。
pub fn move_line(edit: &mut TextEdit, up: bool) -> bool {
    let (start, end) = edit.range();
    let Some((block, swapped, cursor)) = move_line_block(&edit.text, start, up) else {
        return false;
    };
    let selection = end - start;
    edit.clear_extra_carets();
    edit.set_selection(block.start, block.end);
    edit.insert(&swapped);
    let at = (block.start + cursor).min(edit.text.len());
    edit.set_selection(at, (at + selection).min(edit.text.len()));
    edit.focused = true;
    true
}

/// 切换活动行块注释（`Ctrl+/`）。
pub fn toggle_comment(edit: &mut TextEdit, language: &str) -> bool {
    let Some(token) = line_comment_token(language) else {
        return false;
    };
    let (start, end) = edit.range();
    let Some((block, replaced)) = toggle_line_comments(&edit.text, start, end, token) else {
        return false;
    };
    let relative = start.saturating_sub(block.start).min(replaced.len());
    edit.clear_extra_carets();
    edit.set_selection(block.start, block.end);
    edit.insert(&replaced);
    let at = (block.start + relative).min(edit.text.len());
    edit.set_caret(at);
    edit.focused = true;
    true
}

/// 每 2s 轮询活动文件 mtime；磁盘内容与上次保存不同则挂起提示。
///
/// 返回 `true` 表示状态变化需要重绘。仅在编辑器工具激活时调用。
pub fn poll_external(app: &mut QraftApp) -> bool {
    let now = std::time::Instant::now();
    if app
        .editor
        .mtime_checked
        .is_some_and(|last| now.duration_since(last) < std::time::Duration::from_secs(2))
    {
        return false;
    }
    app.editor.mtime_checked = Some(now);
    let mut changed = false;
    for index in 0..app.editor.tabs.len() {
        let Some(path) = app.editor.tabs[index].path.clone() else {
            continue;
        };
        let Some(expected) = app.editor.tabs[index].mtime else {
            continue;
        };
        let mtime = file_mtime(&path);
        if mtime == Some(expected) {
            continue;
        }
        let saved = app.editor.tabs[index].saved.clone();
        match std::fs::read_to_string(&path) {
            Ok(disk) if disk == saved => {
                // 只有时间戳变化（touch / 保存事件）：接受新 mtime，不打扰用户。
                app.editor.tabs[index].mtime = mtime;
            }
            // 内容变化或文件被删除：按外部变化提示（重新加载会给出可读错误）。
            _ => {
                if app.editor.external_change.as_deref() != Some(path.as_path()) {
                    app.editor.external_change = Some(path);
                    changed = true;
                }
            }
        }
    }
    changed
}

/// 用磁盘内容重新加载外部修改的文件（放弃该标签的内存草稿）。
pub fn reload_external(app: &mut QraftApp) {
    let Some(path) = app.editor.external_change.take() else {
        return;
    };
    let Some(index) = app
        .editor
        .tabs
        .iter()
        .position(|tab| tab.path.as_deref() == Some(path.as_path()))
    else {
        return;
    };
    if index != app.editor.active {
        switch(app, index);
    }
    match std::fs::read_to_string(&path) {
        Ok(text) => {
            if let Some(tab) = app.editor.tabs.get_mut(index) {
                tab.text.clone_from(&text);
                tab.saved.clone_from(&text);
                tab.mtime = file_mtime(&path);
            }
            let state = app.tool_state("text_editor");
            state.input = TextEdit::new(text);
            state.file = Some(path);
        }
        Err(error) => app.notify_error(
            bi(app.lang, "无法重新加载", "Cannot reload").to_string(),
            error.to_string(),
        ),
    }
}

/// 忽略磁盘变化：把该标签的当前 mtime 记为基准，不再提示。
pub fn ignore_external(app: &mut QraftApp) {
    let Some(path) = app.editor.external_change.take() else {
        return;
    };
    if let Some(index) = app
        .editor
        .tabs
        .iter()
        .position(|tab| tab.path.as_deref() == Some(path.as_path()))
    {
        app.editor.tabs[index].mtime = file_mtime(&path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_overflow_appears_from_six_tabs() {
        assert!(!tab_overflow_visible(0));
        assert!(!tab_overflow_visible(5));
        assert!(tab_overflow_visible(6));
        assert!(tab_overflow_visible(12));
    }

    #[test]
    fn word_range_prefers_word_under_caret() {
        let text = "alpha beta gamma";
        assert_eq!(word_range_at(text, 0), 0..5);
        assert_eq!(word_range_at(text, 2), 0..5);
        assert_eq!(
            word_range_at(text, 5),
            0..5,
            "cursor at word end stays in word"
        );
        assert_eq!(word_range_at(text, 6), 6..10);
        assert_eq!(word_range_at(text, 10), 6..10);
    }

    #[test]
    fn word_range_handles_cjk_and_punctuation() {
        assert_eq!(word_range_at("中文测试", 1), 0..12);
        assert_eq!(word_range_at("a, b", 1), 0..1);
        assert_eq!(word_range_at("", 0), 0..0);
    }

    #[test]
    fn occurrence_ranges_are_non_overlapping_and_limited() {
        let text = "aa aa aa";
        let ranges = occurrence_ranges(text, "aa", 10);
        assert_eq!(ranges, vec![0..2, 3..5, 6..8]);
        assert_eq!(occurrence_ranges(text, "aa", 2).len(), 2);
        assert_eq!(
            occurrence_ranges(text, "", 10),
            Vec::<std::ops::Range<usize>>::new()
        );
    }

    #[test]
    fn line_block_range_covers_whole_lines() {
        let text = "one\ntwo\nthree";
        assert_eq!(line_block_range(text, 0, 0), 0..4);
        assert_eq!(line_block_range(text, 5, 5), 4..8);
        assert_eq!(line_block_range(text, 9, 9), 8..13);
        assert_eq!(
            line_block_range(text, 0, 4),
            0..4,
            "a selection ending at the next line start stays on the first line"
        );
        assert_eq!(line_block_range("one\n", 4, 4), 4..4);
    }

    #[test]
    fn save_conflict_detects_external_rewrite_only() {
        let dir = std::env::temp_dir().join(format!(
            "qraft-rune-save-conflict-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |duration| duration.as_nanos())
        ));
        std::fs::create_dir_all(&dir).expect("temp dir");
        let path = dir.join("main.rs");
        std::fs::write(&path, "original").expect("write");
        let mut app = crate::app::QraftApp::default();
        app.editor.tabs.push(EditorTab {
            path: Some(path.clone()),
            name: "main.rs".to_string(),
            text: "original".to_string(),
            saved: "original".to_string(),
            mtime: Some(std::time::UNIX_EPOCH),
        });
        // 外部改写：内容与上次保存不同 → 冲突。
        std::fs::write(&path, "external").expect("rewrite");
        assert_eq!(save_conflict(&app, 0), Some(path));
        // 仅时间戳变化（内容仍是上次保存的）→ 不算冲突。
        app.editor.tabs[0].saved = "external".to_string();
        assert_eq!(save_conflict(&app, 0), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn move_line_block_swaps_adjacent_lines() {
        let text = "one\ntwo\nthree\n";
        let (range, swapped, cursor) = move_line_block(text, 4, true).unwrap();
        assert_eq!(range, 0..8);
        assert_eq!(swapped, "two\none\n");
        assert_eq!(cursor, 0);

        let (range, swapped, cursor) = move_line_block(text, 4, false).unwrap();
        assert_eq!(range, 4..14);
        assert_eq!(swapped, "three\ntwo\n");
        assert_eq!(cursor, 6);

        assert!(move_line_block(text, 0, true).is_none());
        assert!(move_line_block(text, 14, false).is_none());
    }

    #[test]
    fn move_line_block_keeps_last_line_from_merging() {
        let text = "one\ntwo";
        let (_, swapped, _) = move_line_block(text, 4, true).unwrap();
        assert_eq!(swapped, "two\none");

        let (_, swapped, cursor) = move_line_block(text, 0, false).unwrap();
        assert_eq!(swapped, "two\none");
        assert_eq!(cursor, 4);
    }

    #[test]
    fn toggle_line_comments_adds_and_removes_prefix() {
        let text = "  one\n\n  two\n";
        let (_, added) = toggle_line_comments(text, 0, text.len(), "//").unwrap();
        assert_eq!(added, "  // one\n\n  // two\n");
        let (_, removed) = toggle_line_comments(&added, 0, added.len(), "//").unwrap();
        assert_eq!(removed, "  one\n\n  two\n");
        assert!(toggle_line_comments("   \n", 0, 4, "//").is_none());
    }

    #[test]
    fn comment_tokens_cover_common_languages() {
        assert_eq!(line_comment_token("rust"), Some("//"));
        assert_eq!(line_comment_token("python"), Some("#"));
        assert_eq!(line_comment_token("sql"), Some("--"));
        assert_eq!(line_comment_token("toml"), Some("#"));
        assert_eq!(line_comment_token("markdown"), None);
    }

    #[test]
    fn select_all_occurrences_makes_one_caret_per_match() {
        let mut edit = TextEdit::new("foo bar foo baz foo");
        edit.set_selection(0, 3);
        assert!(select_all_occurrences(&mut edit));
        assert_eq!(edit.carets().len(), 3);
    }

    #[test]
    fn select_all_occurrences_selects_word_first() {
        let mut edit = TextEdit::new("alpha beta alpha");
        edit.set_caret(2);
        assert!(select_all_occurrences(&mut edit));
        assert_eq!(edit.carets().len(), 2);
    }

    #[test]
    fn delete_duplicate_move_and_comment_edit_text() {
        let mut edit = TextEdit::new("one\ntwo\nthree\n");
        edit.set_caret(4);
        assert!(duplicate_line(&mut edit));
        assert_eq!(edit.text, "one\ntwo\ntwo\nthree\n");

        let mut edit = TextEdit::new("one\ntwo\nthree\n");
        edit.set_caret(4);
        assert!(delete_line(&mut edit));
        assert_eq!(edit.text, "one\nthree\n");

        let mut edit = TextEdit::new("one\ntwo\nthree\n");
        edit.set_caret(4);
        assert!(move_line(&mut edit, true));
        assert_eq!(edit.text, "two\none\nthree\n");

        let mut edit = TextEdit::new("fn main() {}\n");
        edit.set_caret(0);
        assert!(toggle_comment(&mut edit, "rust"));
        assert_eq!(edit.text, "// fn main() {}\n");
        assert!(toggle_comment(&mut edit, "rust"));
        assert_eq!(edit.text, "fn main() {}\n");
        assert!(!toggle_comment(&mut edit, "markdown"));
    }

    #[test]
    fn editor_commands_keep_undo_history() {
        let mut edit = TextEdit::new("one\ntwo\n");
        edit.set_caret(0);
        assert!(delete_line(&mut edit));
        assert!(edit.has_history());
    }
}
