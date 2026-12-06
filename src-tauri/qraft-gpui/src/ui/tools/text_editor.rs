//! 文本编辑器工作区（M6）：多标签 + 打开/保存/另存 + 查找替换 + 状态栏。
//!
//! GPUI 版按 CAP-01 降级：以 `EditorState` 作为编辑内核，提供基础编辑
//! （输入/撤销/剪贴板），不含 Monaco 的多光标/折叠/LSP/语法高亮。
//! 文件读写全在本地；超过 5MB 的文件只读（大文件窗口化留给后续里程碑）。

use std::collections::HashSet;
use std::path::PathBuf;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Editor, EditorState, Input, InputEvent, InputState};
use gpui::component::{ActiveTheme, Icon, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

const MAX_EDIT_BYTES: usize = 5 * 1024 * 1024;

/// 单个打开的文件标签。
struct EditorTab {
    path: Option<PathBuf>,
    name: String,
    /// 最近一次写入/打开时的内容。
    saved_text: String,
    /// 切走时暂存的编辑草稿。
    draft: String,
    dirty: bool,
    /// 打开/保存时的磁盘 mtime（毫秒）；用于外部修改检测。
    mtime_ms: Option<u64>,
    /// 磁盘内容自打开/保存后被外部修改。
    disk_changed: bool,
    /// 文件已从磁盘消失（外部删除/移动）。
    disk_deleted: bool,
}

/// 文本编辑器视图。
/// 文件树中的一行（已展开目录的扁平投影）。
struct FolderRow {
    path: PathBuf,
    name: String,
    depth: usize,
    is_dir: bool,
    expanded: bool,
}

#[allow(clippy::struct_excessive_bools)] // 查找选项本身就是一组开关
pub struct TextEditorView {
    tabs: Vec<EditorTab>,
    active: usize,
    editor: gpui::Entity<EditorState>,
    find: gpui::Entity<InputState>,
    replace: gpui::Entity<InputState>,
    find_visible: bool,
    /// 查找选项：区分大小写 / 全词 / 正则。
    find_case: bool,
    find_word: bool,
    find_regex: bool,
    sidebar_visible: bool,
    folder: Option<PathBuf>,
    folder_rows: Vec<FolderRow>,
    expanded_dirs: HashSet<PathBuf>,
    pending_close: Option<usize>,
    /// 「全部关闭」触发确认时置位，确认后清空所有标签。
    close_all_pending: bool,
    status: Option<String>,
    error: Option<String>,
    _editor_sub: Subscription,
    /// 2 秒轮询各标签磁盘 mtime，发现外部修改/删除。
    _external_task: gpui::Task<()>,
}

impl TextEditorView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let editor = cx.new(|cx| {
            EditorState::new(window, cx).line_number(true)
                .placeholder(i18n::t(lang, "tools.text_editor.no_open_editors"))
        });
        let find = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.text_editor.large_search_placeholder"))
        });
        let replace = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.text_editor.tree_name_placeholder_file"))
        });
        let editor_sub = cx.subscribe(&editor, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(view) = this.text_editor_mut()
                && let Some(tab) = view.tabs.get_mut(view.active)
            {
                tab.dirty = true;
                view.status = None;
            }
            cx.notify();
        });
        let mut view = Self {
            tabs: Vec::new(),
            active: 0,
            editor,
            find,
            replace,
            find_visible: false,
            find_case: false,
            find_word: false,
            find_regex: false,
            sidebar_visible: true,
            folder: None,
            folder_rows: Vec::new(),
            expanded_dirs: HashSet::new(),
            pending_close: None,
            close_all_pending: false,
            status: None,
            error: None,
            _editor_sub: editor_sub,
            _external_task: cx.spawn_in(window, async move |this, async_cx| loop {
                async_cx
                    .background_executor()
                    .timer(std::time::Duration::from_millis(2000))
                    .await;
                let alive = this
                    .update_in(async_cx, |this, _window, cx| {
                        if let Some(view) = this.text_editor_mut() {
                            view.check_external(cx);
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }),
        };
        if let Ok(folder) = std::env::var("QRAFT_GPUI_EDITOR_FOLDER") {
            let path = PathBuf::from(folder);
            if path.is_dir() {
                view.folder = Some(path.clone());
                view.expanded_dirs.insert(path);
                view.rebuild_folder_rows();
            }
        }
        view
    }

    /// 当前激活 Tab 的编辑器文本（全局搜索的文本模式）。
    pub fn buffer_text(&self, cx: &gpui::App) -> String {
        self.content(cx)
    }

    /// 简单全局替换（文本模式）；返回替换次数并同步到编辑器与 Tab 草稿。
    pub fn replace_buffer_text(
        &mut self,
        needle: &str,
        replacement: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) -> usize {
        let content = self.content(cx);
        let count = content.matches(needle).count();
        if count == 0 {
            return 0;
        }
        let next = content.replace(needle, replacement);
        self.editor
            .update(cx, |state, cx| state.set_value(next.clone(), window, cx));
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.draft.clone_from(&next);
            tab.dirty = true;
        }
        cx.notify();
        count
    }

    /// 按扩展名选择高亮语言；未知扩展名回退纯文本。
    #[allow(clippy::needless_pass_by_ref_mut)]
    fn refresh_language(&mut self, cx: &mut Context<ToolView>) {
        let language = self
            .tabs
            .get(self.active)
            .and_then(|tab| tab.path.as_deref())
            .and_then(|path| path.extension())
            .and_then(|ext| ext.to_str())
            .map_or("text", |ext| match ext.to_ascii_lowercase().as_str() {
                "rs" => "rust",
                "js" | "mjs" | "cjs" => "js",
                "ts" | "mts" | "cts" => "ts",
                "tsx" | "jsx" => "tsx",
                "json" => "json",
                "html" | "htm" => "html",
                "css" => "css",
                "md" | "markdown" | "mdx" => "md",
                "yaml" | "yml" => "yaml",
                "toml" => "toml",
                "xml" | "xsd" | "svg" => "xml",
                "sql" => "sql",
                "py" => "py",
                "sh" | "bash" => "sh",
                "c" | "h" => "c",
                "cc" | "cpp" | "hpp" => "cpp",
                "go" => "go",
                "java" => "java",
                "rb" => "rb",
                "php" => "php",
                "lua" => "lua",
                _ => "text",
            });
        self.editor
            .update(cx, |state, cx| state.set_highlighter(language, cx));
    }

    fn content(&self, cx: &gpui::App) -> String {
        self.editor.read(cx).value().to_string()
    }

    fn is_dirty(&self) -> bool {
        self.tabs.get(self.active).is_some_and(|tab| tab.dirty)
    }

    /// 新建空白标签。
    pub fn new_tab(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.tabs.push(EditorTab {
            path: None,
            name: i18n::t(Lang::ZhCn, "tools.text_editor.new_blank_file").to_string(),
            saved_text: String::new(),
            draft: String::new(),
            dirty: false,
            mtime_ms: None,
            disk_changed: false,
            disk_deleted: false,
        });
        self.active = self.tabs.len() - 1;
        self.editor
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.refresh_language(cx);
        self.error = None;
        self.status = None;
        cx.notify();
    }

    /// 选择文件并读入新标签。
    pub fn open_file(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(path) = rfd::FileDialog::new().pick_file() else {
            return;
        };
        self.open_path(path, window, cx);
    }

    /// 从命令行/文件关联打开一个路径。
    pub fn open_path_external(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.open_path(path, window, cx);
    }

    fn open_path(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<ToolView>) {
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error = Some(i18n::t_with(
                    Lang::ZhCn,
                    "tools.text_editor.err_open_file",
                    &[("message", &error.to_string())],
                ));
                cx.notify();
                return;
            }
        };
        if bytes.len() > MAX_EDIT_BYTES {
            self.error =
                Some(i18n::t(Lang::ZhCn, "tools.text_editor.err_file_too_large").to_string());
            cx.notify();
            return;
        }
        if bytes.iter().take(8192).any(|byte| *byte == 0) {
            self.error = Some(i18n::t(Lang::ZhCn, "tools.text_editor.err_file_binary").to_string());
            cx.notify();
            return;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            self.error =
                Some(i18n::t(Lang::ZhCn, "tools.text_editor.err_file_unsupported").to_string());
            cx.notify();
            return;
        };
        let name = path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        let mtime_ms = file_mtime_ms(&path);
        self.tabs.push(EditorTab {
            path: Some(path),
            name,
            saved_text: text.clone(),
            draft: text.clone(),
            dirty: false,
            mtime_ms,
            disk_changed: false,
            disk_deleted: false,
        });
        self.active = self.tabs.len() - 1;
        self.editor
            .update(cx, |state, cx| state.set_value(text, window, cx));
        self.refresh_language(cx);
        self.error = None;
        self.status = None;
        if std::env::var("QRAFT_GPUI_EDITOR_CONFIRM").is_ok() {
            if let Some(tab) = self.tabs.get_mut(self.active) {
                tab.dirty = true;
            }
            self.pending_close = Some(self.active);
        }
        cx.notify();
    }

    /// 保存当前标签；无路径时转到另存为。
    pub fn save(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let content = self.content(cx);
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        let Some(path) = tab.path.clone() else {
            self.save_as(window, cx);
            return;
        };
        // 打开/上次保存后磁盘被外部改写：先让用户选择覆盖或重新加载。
        if let Some(expected) = tab.mtime_ms
            && file_mtime_ms(&path) != Some(expected)
            && path.exists()
        {
            tab.disk_changed = true;
            cx.notify();
            return;
        }
        let recreated = !path.exists();
        let name = tab.name.clone();
        match std::fs::write(&path, content.as_bytes()) {
            Ok(()) => {
                tab.saved_text.clone_from(&content);
                tab.draft.clone_from(&content);
                tab.dirty = false;
                tab.mtime_ms = file_mtime_ms(&path);
                tab.disk_changed = false;
                tab.disk_deleted = false;
                self.refresh_language(cx);
                self.error = None;
                self.status = Some(i18n::t_with(
                    i18n::current(),
                    if recreated {
                        "tools.text_editor.toast_recreated"
                    } else {
                        "tools.text_editor.toast_saved"
                    },
                    &[("name", &name)],
                ));
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.err_save",
                    &[("message", &error.to_string())],
                ));
            }
        }
        cx.notify();
    }

    /// 外部修改提示中的「覆盖」：忽略 mtime 检查直接写回。
    pub fn overwrite_active(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.mtime_ms = None;
            tab.disk_changed = false;
            tab.disk_deleted = false;
        }
        self.save(window, cx);
    }

    /// 外部修改提示中的「重新加载」：用磁盘内容覆盖编辑器与草稿。
    pub fn reload_active(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        let Some(path) = tab.path.clone() else {
            return;
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => {
                tab.saved_text.clone_from(&text);
                tab.draft.clone_from(&text);
                tab.dirty = false;
                tab.mtime_ms = file_mtime_ms(&path);
                tab.disk_changed = false;
                tab.disk_deleted = false;
                self.editor
                    .update(cx, |state, cx| state.set_value(text, window, cx));
                self.refresh_language(cx);
                self.status = Some(
                    i18n::t(i18n::current(), "tools.text_editor.toast_reloaded").to_string(),
                );
                self.error = None;
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.err_open_file",
                    &[("message", &error.to_string())],
                ));
            }
        }
        cx.notify();
    }

    /// 另存为并更新标签路径。
    pub fn save_as(&mut self, _window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(path) = rfd::FileDialog::new().save_file() else {
            return;
        };
        let content = self.content(cx);
        let saved_path = path.clone();
        match std::fs::write(&path, content.as_bytes()) {
            Ok(()) => {
                let mut saved_name = String::new();
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    tab.name = path.file_name().map_or_else(
                        || path.display().to_string(),
                        |name| name.to_string_lossy().into_owned(),
                    );
                    saved_name.clone_from(&tab.name);
                    tab.path = Some(path);
                    tab.saved_text.clone_from(&content);
                    tab.draft.clone_from(&content);
                    tab.dirty = false;
                    tab.mtime_ms = file_mtime_ms(&saved_path);
                    tab.disk_changed = false;
                    tab.disk_deleted = false;
                }
                self.refresh_language(cx);
                self.error = None;
                self.status = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.toast_saved",
                    &[("name", &saved_name)],
                ));
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    i18n::current(),
                    "tools.text_editor.err_save",
                    &[("message", &error.to_string())],
                ));
            }
        }
        cx.notify();
    }

    fn select_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<ToolView>) {
        if index == self.active || index >= self.tabs.len() {
            return;
        }
        let current = self.content(cx);
        if let Some(tab) = self.tabs.get_mut(self.active) {
            tab.draft = current;
        }
        self.active = index;
        let draft = self
            .tabs
            .get(index)
            .map(|tab| tab.draft.clone())
            .unwrap_or_default();
        self.editor
            .update(cx, |state, cx| state.set_value(draft, window, cx));
        self.refresh_language(cx);
        self.status = None;
        cx.notify();
    }

    fn close_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<ToolView>) {
        let dirty = self.tabs.get(index).is_some_and(|tab| tab.dirty);
        if dirty {
            self.pending_close = Some(index);
            cx.notify();
            return;
        }
        self.force_close_tab(index, window, cx);
    }

    /// 放弃修改直接关闭。
    fn force_close_tab(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        if index >= self.tabs.len() {
            return;
        }
        self.pending_close = None;
        self.tabs.remove(index);
        if self.tabs.is_empty() {
            self.active = 0;
            self.editor
                .update(cx, |state, cx| state.set_value("", window, cx));
        } else {
            self.active = self.active.min(self.tabs.len() - 1);
            let draft = self
                .tabs
                .get(self.active)
                .map(|tab| tab.draft.clone())
                .unwrap_or_default();
            self.editor
                .update(cx, |state, cx| state.set_value(draft, window, cx));
        }
        self.refresh_language(cx);
        self.error = None;
        self.status = None;
        cx.notify();
    }

    /// 打开文件夹并在左侧列出文件树；目录按需展开。
    pub fn open_folder(&mut self, _window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(folder) = rfd::FileDialog::new().pick_folder() else {
            return;
        };
        self.folder = Some(folder.clone());
        self.expanded_dirs.clear();
        self.expanded_dirs.insert(folder);
        self.rebuild_folder_rows();
        self.sidebar_visible = true;
        cx.notify();
    }

    fn rebuild_folder_rows(&mut self) {
        self.folder_rows.clear();
        let Some(folder) = self.folder.clone() else {
            return;
        };
        collect_folder_rows(&folder, 0, &self.expanded_dirs, &mut self.folder_rows);
    }

    fn toggle_folder_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(row) = self.folder_rows.get(index) else {
            return;
        };
        if !row.is_dir {
            let path = row.path.clone();
            self.open_path(path, window, cx);
            return;
        }
        let path = row.path.clone();
        if self.expanded_dirs.contains(&path) {
            self.expanded_dirs.remove(&path);
        } else {
            self.expanded_dirs.insert(path);
        }
        self.rebuild_folder_rows();
        cx.notify();
    }

    fn cancel_pending_close(&mut self, cx: &mut Context<ToolView>) {
        self.pending_close = None;
        cx.notify();
    }

    fn confirm_discard_close(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.close_all_pending {
            self.pending_close = None;
            self.close_all_pending = false;
            self.tabs.clear();
            self.active = 0;
            self.editor
                .update(cx, |state, cx| state.set_value("", window, cx));
            self.status = None;
            self.error = None;
            self.refresh_language(cx);
            cx.notify();
            return;
        }
        if let Some(index) = self.pending_close {
            self.force_close_tab(index, window, cx);
        }
    }

    fn confirm_save_close(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(index) = self.pending_close else {
            return;
        };
        self.select_tab(index, window, cx);
        self.save(window, cx);
        if self.error.is_none() {
            if self.close_all_pending {
                self.pending_close = None;
                self.close_all_pending = false;
                self.tabs.clear();
                self.active = 0;
                self.editor
                    .update(cx, |state, cx| state.set_value("", window, cx));
                self.refresh_language(cx);
                cx.notify();
                return;
            }
            self.force_close_tab(index, window, cx);
        }
    }

    /// 保存全部标签：激活标签用编辑器实时内容，其余用草稿回写。
    pub fn save_all(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let active = self.active;
        let active_content = self.content(cx);
        for index in 0..self.tabs.len() {
            if index == active {
                self.save(window, cx);
                continue;
            }
            let Some(tab) = self.tabs.get_mut(index) else {
                continue;
            };
            if !tab.dirty {
                continue;
            }
            let Some(path) = tab.path.clone() else {
                continue;
            };
            if std::fs::write(&path, tab.draft.as_bytes()).is_ok() {
                tab.saved_text.clone_from(&tab.draft);
                tab.dirty = false;
            }
        }
        if let Some(tab) = self.tabs.get_mut(active) {
            tab.saved_text.clone_from(&active_content);
        }
        cx.notify();
    }

    /// 关闭当前标签（脏标签走确认态）。
    pub fn close_active(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.close_all_pending = false;
        self.close_tab(self.active, window, cx);
    }

    /// 关闭全部标签；存在脏标签时先走一次确认。
    pub fn close_all(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.tabs.is_empty() {
            return;
        }
        if let Some(index) = self.tabs.iter().position(|tab| tab.dirty) {
            self.close_all_pending = true;
            self.pending_close = Some(index);
            cx.notify();
            return;
        }
        self.tabs.clear();
        self.active = 0;
        self.editor
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.status = None;
        self.error = None;
        self.refresh_language(cx);
        cx.notify();
    }

    /// 是否没有任何标签（标题栏菜单推导可用状态）。
    pub const fn tabs_empty(&self) -> bool {
        self.tabs.is_empty()
    }

    /// 左栏是否可见。
    pub const fn sidebar_visible(&self) -> bool {
        self.sidebar_visible
    }

    /// 切换查找栏。
    pub fn toggle_find(&mut self, cx: &mut Context<ToolView>) {
        self.find_visible = !self.find_visible;
        cx.notify();
    }

    pub fn toggle_find_case(&mut self, cx: &mut Context<ToolView>) {
        self.find_case = !self.find_case;
        cx.notify();
    }

    pub fn toggle_find_word(&mut self, cx: &mut Context<ToolView>) {
        self.find_word = !self.find_word;
        cx.notify();
    }

    pub fn toggle_find_regex(&mut self, cx: &mut Context<ToolView>) {
        self.find_regex = !self.find_regex;
        cx.notify();
    }

    const fn find_options(&self) -> FindOptions {
        FindOptions {
            case_sensitive: self.find_case,
            whole_word: self.find_word,
            regex: self.find_regex,
        }
    }

    /// 2 秒轮询：检查所有已打开文件的 mtime，标记外部修改/删除。
    fn check_external(&mut self, cx: &mut Context<ToolView>) {
        let mut changed = false;
        for tab in &mut self.tabs {
            let Some(path) = tab.path.as_ref() else {
                continue;
            };
            match std::fs::metadata(path) {
                Ok(_) => {
                    let mtime = file_mtime_ms(path);
                    if mtime.is_some() && tab.mtime_ms.is_some() && mtime != tab.mtime_ms {
                        tab.disk_changed = true;
                        changed = true;
                    }
                    if tab.disk_deleted {
                        tab.disk_deleted = false;
                        changed = true;
                    }
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    if !tab.disk_deleted {
                        tab.disk_deleted = true;
                        changed = true;
                    }
                }
                Err(_) => {}
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// 跳到下一个/上一个匹配并选中；状态栏显示 `当前/总数`。
    pub fn find_move(&mut self, forward: bool, cx: &mut Context<ToolView>) {
        let needle = self.find.read(cx).value().to_string();
        if needle.is_empty() {
            return;
        }
        let content = self.content(cx);
        let Some(ranges) = find_ranges(&content, &needle, self.find_options()) else {
            self.status = Some(
                i18n::t(i18n::current(), "chrome.search_dialog.invalid_regex").to_string(),
            );
            cx.notify();
            return;
        };
        if ranges.is_empty() {
            self.status =
                Some(i18n::t(i18n::current(), "tools.text_editor.large_search_empty").to_string());
            cx.notify();
            return;
        }
        let current = self.editor.read(cx).selected_range().start;
        let index = if forward {
            ranges
                .iter()
                .position(|range| range.start >= current)
                .unwrap_or(0)
        } else {
            ranges
                .iter()
                .rposition(|range| range.start < current)
                .unwrap_or(ranges.len() - 1)
        };
        let range = ranges[index].clone();
        let line = content
            .chars()
            .take(range.start)
            .filter(|ch| *ch == '\n')
            .count();
        self.editor.update(cx, |state, cx| {
            state.set_selected_range(range, cx);
            let offset = u32::try_from(line).map_or(0., |line| f64::from(line) * 20.);
            state.set_scroll_y_f64(offset, cx);
        });
        self.status = Some(format!("{}/{}", index + 1, ranges.len()));
        cx.notify();
    }

    /// 切换左栏。
    pub fn toggle_sidebar(&mut self, cx: &mut Context<ToolView>) {
        self.sidebar_visible = !self.sidebar_visible;
        cx.notify();
    }

    /// 跨文件替换：当前文档用编辑器内容，其余标签用草稿；命中全部标脏。
    pub fn replace_all(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let needle = self.find.read(cx).value().to_string();
        if needle.is_empty() {
            return;
        }
        let replacement = self.replace.read(cx).value().to_string();
        let options = self.find_options();
        let Some(pattern) = find_pattern(&needle, options) else {
            self.status = Some(
                i18n::t(i18n::current(), "chrome.search_dialog.invalid_regex").to_string(),
            );
            cx.notify();
            return;
        };
        let active_content = self.content(cx);
        let mut total = 0usize;
        for (index, tab) in self.tabs.iter_mut().enumerate() {
            let source = if index == self.active {
                active_content.clone()
            } else {
                tab.draft.clone()
            };
            let hits = pattern.find_iter(&source).count();
            if hits == 0 {
                continue;
            }
            total += hits;
            let replaced = if options.regex {
                pattern.replace_all(&source, replacement.as_str()).into_owned()
            } else {
                pattern
                    .replace_all(&source, regex::NoExpand(&replacement))
                    .into_owned()
            };
            tab.draft.clone_from(&replaced);
            if index == self.active {
                self.editor
                    .update(cx, |state, cx| state.set_value(replaced, window, cx));
            }
            tab.dirty = true;
        }
        self.status = Some(if total == 0 {
            i18n::t(i18n::current(), "tools.text_editor.large_search_empty").to_string()
        } else {
            format!("{total}")
        });
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let dirty = self.is_dirty();
        let content = self.content(cx);
        let byte_count = content.len();
        let readonly = byte_count > MAX_EDIT_BYTES;

        let mut tabs_bar = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(2.))
            .id("editor-tabs")
            .overflow_x_scroll()
            .px(px(8.))
            .py(px(4.))
            .border_b_1()
            .border_color(theme.border);
        let danger = theme.danger;
        for (index, tab) in self.tabs.iter().enumerate() {
            let active = index == self.active;
            let name = if active && dirty {
                format!("{} •", tab.name)
            } else {
                tab.name.clone()
            };
            tabs_bar = tabs_bar.child(
                div()
                    .id(("editor-tab", index))
                    .flex_shrink_0()
                    .h(px(24.))
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .rounded(px(4.))
                    .text_size(px(11.))
                    .when(active, |style| {
                        style.bg(theme.accent).text_color(theme.accent_foreground)
                    })
                    .when(!active, |style| style.text_color(theme.muted_foreground))
                    .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.text_editor_mut() {
                            view.select_tab(index, window, cx);
                        }
                    }))
                    .child(name)
                    .child(
                        div()
                            .id(("editor-tab-close", index))
                            .w(px(14.))
                            .h(px(14.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(3.))
                            .hover(move |style| style.bg(danger))
                            .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                                if let Some(view) = this.text_editor_mut() {
                                    view.close_tab(index, window, cx);
                                }
                            }))
                            .child("×"),
                    ),
            );
        }

        let find_bar = if self.find_visible {
            let case_button = if self.find_case {
                Button::new("editor-find-case").small().primary()
            } else {
                Button::new("editor-find-case").small().ghost()
            };
            let word_button = if self.find_word {
                Button::new("editor-find-word").small().primary()
            } else {
                Button::new("editor-find-word").small().ghost()
            };
            let regex_button = if self.find_regex {
                Button::new("editor-find-regex").small().primary()
            } else {
                Button::new("editor-find-regex").small().ghost()
            };

            div()
                .flex_shrink_0()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(6.))
                .px(px(10.))
                .py(px(4.))
                .border_b_1()
                .border_color(theme.border)
                .child(Input::new(&self.find).small().w(px(170.)))
                .child(
                    case_button
                        .label("Aa")
                        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.toggle_find_case(cx);
                            }
                        })),
                )
                .child(
                    word_button
                        .label("W")
                        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.toggle_find_word(cx);
                            }
                        })),
                )
                .child(
                    regex_button
                        .label(".*")
                        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.toggle_find_regex(cx);
                            }
                        })),
                )
                .child(
                    Button::new("editor-find-prev")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.text_editor.find_prev"))
                        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.find_move(false, cx);
                            }
                        })),
                )
                .child(
                    Button::new("editor-find-next")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.text_editor.find_next"))
                        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.find_move(true, cx);
                            }
                        })),
                )
                .child(Input::new(&self.replace).small().w(px(170.)))
                .child(
                    Button::new("editor-replace")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "chrome.search_dialog.replace_all"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.replace_all(window, cx);
                            }
                        })),
                )
                .into_any_element()
        } else {
            div().into_any_element()
        };

        // 外部修改/删除提示条：覆盖保存或重新加载。
        let external_bar = self
            .tabs
            .get(self.active)
            .and_then(|tab| {
                if tab.disk_deleted {
                    Some((tab.name.clone(), false))
                } else if tab.disk_changed {
                    Some((tab.name.clone(), true))
                } else {
                    None
                }
            })
            .map(|(name, modified)| {
                let hint_key = if modified {
                    "tools.text_editor.external_modified_hint"
                } else {
                    "tools.text_editor.external_deleted_hint"
                };
                let mut bar = div()
                    .flex_shrink_0()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .py(px(5.))
                    .border_b_1()
                    .border_color(theme.border)
                    .bg(theme.warning.opacity(0.12))
                    .text_size(px(12.))
                    .text_color(theme.foreground)
                    .child(
                        Icon::empty()
                            .path(crate::ui::icon_path("triangle-alert"))
                            .size(px(14.))
                            .text_color(theme.warning),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .child(i18n::t_with(
                                i18n::current(),
                                hint_key,
                                &[("title", &name)],
                            )),
                    )
                    .child(
                        Button::new("editor-overwrite")
                            .small()
                            .primary()
                            .label(i18n::t(lang, "tools.text_editor.modified_overwrite"))
                            .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                                if let Some(view) = this.text_editor_mut() {
                                    view.overwrite_active(window, cx);
                                }
                            })),
                    );
                if modified {
                    bar = bar.child(
                        Button::new("editor-reload")
                            .small()
                            .ghost()
                            .label(i18n::t(lang, "tools.text_editor.modified_reload"))
                            .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                                if let Some(view) = this.text_editor_mut() {
                                    view.reload_active(window, cx);
                                }
                            })),
                    );
                }
                bar.into_any_element()
            });

        let editor_body = if self.tabs.is_empty() {
            config::empty_hint(i18n::t(lang, "tools.text_editor.no_open_editors"), cx)
        } else if let Some(error) = self.error.as_ref() {
            config::error_banner(error, cx)
        } else {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(Editor::new(&self.editor).readonly(readonly).h_full().w_full())
                .into_any_element()
        };

        let body = if self.sidebar_visible {
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(editor_sidebar(self, lang, cx))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .min_h_0()
                        .flex()
                        .flex_col()
                        .child(editor_body),
                )
                .into_any_element()
        } else {
            editor_body
        };

        let cursor = self.editor.read(cx).cursor_position();
        let eol = if content.contains("\r\n") { "CRLF" } else { "LF" };
        let status = config::editor_status(
            &content,
            cursor.line.saturating_add(1),
            cursor.character.saturating_add(1),
            2,
            eol,
            cx,
        );

        div()
            .id("text-editor")
            .key_context(crate::state::actions::EDITOR_KEY_CONTEXT)
            .on_action(cx.listener(|this: &mut ToolView, _: &crate::state::actions::EditorNewTab, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.new_tab(window, cx);
                }
            }))
            .on_action(cx.listener(|this: &mut ToolView, _: &crate::state::actions::EditorOpenFile, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.open_file(window, cx);
                }
            }))
            .on_action(cx.listener(|this: &mut ToolView, _: &crate::state::actions::EditorSaveFile, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.save(window, cx);
                }
            }))
            .on_action(cx.listener(|this: &mut ToolView, _: &crate::state::actions::EditorSaveAll, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.save_all(window, cx);
                }
            }))
            .on_action(cx.listener(|this: &mut ToolView, _: &crate::state::actions::EditorCloseTab, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.close_active(window, cx);
                }
            }))
            .on_action(cx.listener(|this: &mut ToolView, _: &crate::state::actions::EditorCloseAll, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.close_all(window, cx);
                }
            }))
            .on_action(cx.listener(|this: &mut ToolView, _: &crate::state::actions::EditorToggleSidebar, _window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.toggle_sidebar(cx);
                }
            }))
            .on_action(cx.listener(|this: &mut ToolView, _: &crate::state::actions::EditorFind, _window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.toggle_find(cx);
                }
            }))
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .when(!self.tabs.is_empty(), |this| this.child(tabs_bar))
            .when_some(external_bar, ParentElement::child)
            .child(find_bar)
            .child(body)
            .child(status)
            .when_some(self.pending_close, |this, index| {
                this.child(confirm_dialog(self, index, lang, cx))
            })
            .into_any_element()
    }
}

/// 文件 mtime（Unix 毫秒）；不可用返回 `None`。
fn file_mtime_ms(path: &std::path::Path) -> Option<u64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    let elapsed = modified.duration_since(std::time::UNIX_EPOCH).ok()?;
    u64::try_from(elapsed.as_millis()).ok()
}

/// 查找选项（区分大小写 / 全词 / 正则）。
#[derive(Clone, Copy)]
struct FindOptions {
    case_sensitive: bool,
    whole_word: bool,
    regex: bool,
}

/// 按选项编译匹配器；字面量走 escape，全词用 `\b` 包裹。
fn find_pattern(needle: &str, options: FindOptions) -> Option<regex::Regex> {
    let pattern = if options.regex {
        needle.to_string()
    } else {
        let escaped = regex::escape(needle);
        if options.whole_word {
            format!(r"\b{escaped}\b")
        } else {
            escaped
        }
    };
    regex::RegexBuilder::new(&pattern)
        .case_insensitive(!options.case_sensitive)
        .build()
        .ok()
}

/// 字节偏移 → 字符偏移映射（编辑器选区使用字符下标）。
fn byte_to_char_map(content: &str) -> Vec<usize> {
    let mut map = vec![0usize; content.len() + 1];
    let mut chars = 0usize;
    for (byte, _) in content.char_indices() {
        map[byte] = chars;
        chars += 1;
    }
    map[content.len()] = chars;
    map
}

/// 返回所有匹配的字符区间；正则非法时返回 `None`。
fn find_ranges(
    content: &str,
    needle: &str,
    options: FindOptions,
) -> Option<Vec<std::ops::Range<usize>>> {
    let pattern = find_pattern(needle, options)?;
    let map = byte_to_char_map(content);
    Some(
        pattern
            .find_iter(content)
            .map(|matched| map[matched.start()]..map[matched.end()])
            .collect(),
    )
}

/// 递归收集目录（目录在前、按名称排序；单层最多 500 项）。
fn collect_folder_rows(
    dir: &std::path::Path,
    depth: usize,
    expanded: &HashSet<PathBuf>,
    rows: &mut Vec<FolderRow>,
) {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<(PathBuf, String, bool)> = read_dir
        .filter_map(Result::ok)
        .take(500)
        .map(|entry| {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = path.is_dir();
            (path, name, is_dir)
        })
        .collect();
    entries.sort_by(|left, right| {
        right
            .2
            .cmp(&left.2)
            .then_with(|| left.1.to_lowercase().cmp(&right.1.to_lowercase()))
    });
    for (path, name, is_dir) in entries {
        let is_expanded = is_dir && expanded.contains(&path);
        rows.push(FolderRow {
            path: path.clone(),
            name,
            depth,
            is_dir,
            expanded: is_expanded,
        });
        if is_expanded {
            collect_folder_rows(&path, depth + 1, expanded, rows);
        }
    }
}

/// 左侧「打开的编辑器」+ 文件树。
#[allow(clippy::too_many_lines)]
fn editor_sidebar(
    view: &TextEditorView,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let mut list = div().flex().flex_col().gap(px(1.)).py(px(4.));
    for (index, tab) in view.tabs.iter().enumerate() {
        let active = index == view.active;
        list = list.child(
            div()
                .id(gpui::SharedString::from(format!("editor-side-tab-{index}")))
                .flex()
                .items_center()
                .gap(px(4.))
                .h(px(24.))
                .px(px(6.))
                .rounded(px(4.))
                .text_size(px(11.))
                .when(active, |this| this.bg(theme.accent))
                .text_color(if active {
                    theme.accent_foreground
                } else {
                    theme.foreground
                })
                .hover(move |style| style.bg(theme.secondary))
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.select_tab(index, window, cx);
                    }
                }))
                .child(if tab.dirty { "●" } else { " " })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(tab.name.clone()),
                )
                .child(
                    div()
                        .id(gpui::SharedString::from(format!("editor-side-close-{index}")))
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(px(14.))
                        .rounded(px(3.))
                        .hover(move |style| style.bg(theme.danger))
                        .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.close_tab(index, window, cx);
                            }
                        }))
                        .child("×"),
                ),
        );
    }

    let mut tree = div().flex().flex_col().gap(px(1.)).py(px(4.));
    if let Some(folder) = view.folder.as_ref() {
        tree = tree.child(
            div()
                .px(px(6.))
                .py(px(3.))
                .text_size(px(10.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(theme.muted_foreground)
                .child(
                    folder
                        .file_name()
                        .map_or_else(|| folder.display().to_string(), |name| {
                            name.to_string_lossy().into_owned()
                        }),
                ),
        );
        for (index, row) in view.folder_rows.iter().enumerate() {
            tree = tree.child(
                div()
                    .id(gpui::SharedString::from(format!("editor-folder-row-{index}")))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .h(px(22.))
                    .pl(px(12.0_f32.mul_add(f32::from(u16::try_from(row.depth).unwrap_or(0)), 6.)))
                    .pr(px(6.))
                    .rounded(px(4.))
                    .text_size(px(11.))
                    .text_color(theme.foreground)
                    .hover(move |style| style.bg(theme.secondary))
                    .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.text_editor_mut() {
                            view.toggle_folder_row(index, window, cx);
                        }
                    }))
                    .child(if row.is_dir {
                        if row.expanded { "▾" } else { "▸" }
                    } else {
                        " "
                    })
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(row.name.clone()),
                    ),
            );
        }
    }

    div()
        .id("editor-sidebar")
        .w(px(200.))
        .flex_shrink_0()
        .h_full()
        .min_h_0()
        .overflow_y_scroll()
        .border_r_1()
        .border_color(theme.border)
        .bg(theme.background)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .p(px(6.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .px(px(2.))
                        .py(px(2.))
                        .text_size(px(10.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(theme.muted_foreground)
                        .child(i18n::t(lang, "tools.text_editor.sidebar_open_editors"))
                        .child(
                            div()
                                .id("editor-sidebar-new")
                                .flex()
                                .items_center()
                                .justify_center()
                                .size(px(16.))
                                .rounded(px(3.))
                                .hover(move |style| style.bg(theme.secondary))
                                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                                    if let Some(view) = this.text_editor_mut() {
                                        view.new_tab(window, cx);
                                    }
                                }))
                                .child("+"),
                        ),
                )
                .child(list)
                .when(view.folder.is_some(), |this| {
                    this.child(
                        div()
                            .mt(px(6.))
                            .border_t_1()
                            .border_color(theme.border)
                            .child(tree),
                    )
                }),
        )
        .into_any_element()
}

/// 未保存关闭确认（放弃 / 保存并关闭 / 取消）。
fn confirm_dialog(
    view: &TextEditorView,
    index: usize,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let name = view
        .tabs
        .get(index)
        .map_or_else(String::new, |tab| tab.name.clone());
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::hsla(0., 0., 0., 0.35))
        .child(
            div()
                .id("editor-close-confirm")
                .w(px(420.))
                .flex()
                .flex_col()
                .gap(px(10.))
                .p(px(16.))
                .rounded(px(10.))
                .border_1()
                .border_color(theme.border)
                .bg(theme.popover)
                .child(
                    div()
                        .text_size(px(14.))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .child(i18n::t_with(
                            lang,
                            "tools.text_editor.unsaved_title_single",
                            &[("title", &name)],
                        )),
                )
                .child(
                    div()
                        .text_size(px(12.))
                        .text_color(theme.muted_foreground)
                        .child(name),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(6.))
                        .child(
                            Button::new("editor-close-cancel")
                                .small()
                                .ghost()
                                .label(i18n::t(lang, "tools.text_editor.cancel"))
                                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                                    if let Some(view) = this.text_editor_mut() {
                                        view.cancel_pending_close(cx);
                                    }
                                })),
                        )
                        .child(
                            Button::new("editor-close-discard")
                                .small()
                                .secondary()
                                .label(i18n::t(lang, "tools.text_editor.discard_changes"))
                                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                                    if let Some(view) = this.text_editor_mut() {
                                        view.confirm_discard_close(window, cx);
                                    }
                                })),
                        )
                        .child(
                            Button::new("editor-close-save")
                                .small()
                                .primary()
                                .label(i18n::t(lang, "tools.text_editor.save"))
                                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                                    if let Some(view) = this.text_editor_mut() {
                                        view.confirm_save_close(window, cx);
                                    }
                                })),
                        ),
                ),
        )
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::{FindOptions, find_ranges};

    fn options() -> FindOptions {
        FindOptions {
            case_sensitive: false,
            whole_word: false,
            regex: false,
        }
    }

    #[test]
    fn literal_search_is_case_insensitive_by_default() {
        let ranges = find_ranges("Hello hello HELLO", "hello", options()).unwrap();
        assert_eq!(ranges, vec![0..5, 6..11, 12..17]);
    }

    #[test]
    fn case_sensitive_and_whole_word_filter_matches() {
        let case = FindOptions {
            case_sensitive: true,
            ..options()
        };
        assert_eq!(
            find_ranges("Hello hello", "hello", case).unwrap(),
            vec![6..11]
        );

        let word = FindOptions {
            whole_word: true,
            ..options()
        };
        assert_eq!(
            find_ranges("cat category cat", "cat", word).unwrap(),
            vec![0..3, 13..16]
        );
    }

    #[test]
    fn regex_supports_groups_and_invalid_pattern_is_none() {
        let regex = FindOptions {
            regex: true,
            ..options()
        };
        assert_eq!(
            find_ranges("a1 b22", r"\d+", regex).unwrap(),
            vec![1..2, 4..6]
        );
        assert!(find_ranges("abc", "(", regex).is_none());
    }

    #[test]
    fn char_offsets_survive_multibyte_text() {
        let ranges = find_ranges("中文匹配中文", "匹配", options()).unwrap();
        assert_eq!(ranges, vec![2..4]);
    }
}
