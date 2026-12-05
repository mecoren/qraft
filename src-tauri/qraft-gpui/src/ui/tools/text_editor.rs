//! 文本编辑器工作区（M6）：多标签 + 打开/保存/另存 + 查找替换 + 状态栏。
//!
//! GPUI 版按 CAP-01 降级：以 `EditorState` 作为编辑内核，提供基础编辑
//! （输入/撤销/剪贴板），不含 Monaco 的多光标/折叠/LSP/语法高亮。
//! 文件读写全在本地；超过 5MB 的文件只读（大文件窗口化留给后续里程碑）。

use std::path::PathBuf;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Editor, EditorState, Input, InputEvent, InputState};
use gpui::component::{ActiveTheme, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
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
}

/// 文本编辑器视图。
pub struct TextEditorView {
    tabs: Vec<EditorTab>,
    active: usize,
    editor: gpui::Entity<EditorState>,
    find: gpui::Entity<InputState>,
    replace: gpui::Entity<InputState>,
    find_visible: bool,
    status: Option<String>,
    error: Option<String>,
    _editor_sub: Subscription,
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
        Self {
            tabs: Vec::new(),
            active: 0,
            editor,
            find,
            replace,
            find_visible: false,
            status: None,
            error: None,
            _editor_sub: editor_sub,
        }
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
        self.tabs.push(EditorTab {
            path: Some(path),
            name,
            saved_text: text.clone(),
            draft: text.clone(),
            dirty: false,
        });
        self.active = self.tabs.len() - 1;
        self.editor
            .update(cx, |state, cx| state.set_value(text, window, cx));
        self.refresh_language(cx);
        self.error = None;
        self.status = None;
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
        match std::fs::write(&path, content.as_bytes()) {
            Ok(()) => {
                tab.saved_text.clone_from(&content);
                tab.draft.clone_from(&content);
                tab.dirty = false;
                self.refresh_language(cx);
                self.error = None;
                self.status = Some(i18n::t(Lang::ZhCn, "tools.text_editor.toast_saved").to_string());
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    Lang::ZhCn,
                    "tools.text_editor.err_save",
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
        match std::fs::write(&path, content.as_bytes()) {
            Ok(()) => {
                if let Some(tab) = self.tabs.get_mut(self.active) {
                    tab.name = path.file_name().map_or_else(
                        || path.display().to_string(),
                        |name| name.to_string_lossy().into_owned(),
                    );
                    tab.path = Some(path);
                    tab.saved_text.clone_from(&content);
                    tab.draft.clone_from(&content);
                    tab.dirty = false;
                }
                self.refresh_language(cx);
                self.error = None;
                self.status = Some(i18n::t(Lang::ZhCn, "tools.text_editor.toast_saved").to_string());
            }
            Err(error) => {
                self.error = Some(i18n::t_with(
                    Lang::ZhCn,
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
            self.status =
                Some(i18n::t(Lang::ZhCn, "tools.text_editor.unsaved_title_single").to_string());
            cx.notify();
            return;
        }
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

    /// 全部替换（查找栏的「替换全部」）。
    pub fn replace_all(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let needle = self.find.read(cx).value().to_string();
        if needle.is_empty() {
            return;
        }
        let replacement = self.replace.read(cx).value().to_string();
        let content = self.content(cx);
        let hits = content.matches(&needle).count();
        if hits == 0 {
            self.status =
                Some(i18n::t(Lang::ZhCn, "tools.text_editor.large_search_empty").to_string());
            cx.notify();
            return;
        }
        let replaced = content.replace(&needle, &replacement);
        self.editor
            .update(cx, |state, cx| state.set_value(replaced, window, cx));
        self.status = Some(format!("{hits}"));
        cx.notify();
    }

    /// 统计命中次数（只读，不改文本）。
    pub fn count_hits(&mut self, cx: &mut Context<ToolView>) {
        let needle = self.find.read(cx).value().to_string();
        if needle.is_empty() {
            return;
        }
        let hits = self.content(cx).matches(&needle).count();
        self.status = Some(if hits == 0 {
            i18n::t(Lang::ZhCn, "tools.text_editor.large_search_empty").to_string()
        } else {
            format!("{hits}")
        });
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, _window: &Window, cx: &Context<ToolView>) -> gpui::AnyElement {
        let theme = cx.theme();
        let dirty = self.is_dirty();
        let content = self.content(cx);
        let line_count = if content.is_empty() {
            0
        } else {
            content.lines().count()
        };
        let byte_count = content.len();
        let readonly = byte_count > MAX_EDIT_BYTES;

        let menu = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .gap(px(4.))
            .px(px(10.))
            .py(px(6.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                Button::new("editor-new")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "tools.text_editor.menu_new"))
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.text_editor_mut() {
                            view.new_tab(window, cx);
                        }
                    })),
            )
            .child(
                Button::new("editor-open")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "tools.text_editor.menu_open"))
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.text_editor_mut() {
                            view.open_file(window, cx);
                        }
                    })),
            )
            .child(
                Button::new("editor-save")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "tools.text_editor.save"))
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.text_editor_mut() {
                            view.save(window, cx);
                        }
                    })),
            )
            .child(
                Button::new("editor-find")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "tools.text_editor.large_search_title"))
                    .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.text_editor_mut() {
                            view.find_visible = !view.find_visible;
                        }
                        cx.notify();
                    })),
            );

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
            div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.))
                .px(px(10.))
                .py(px(4.))
                .border_b_1()
                .border_color(theme.border)
                .child(Input::new(&self.find).small().w(px(180.)))
                .child(Input::new(&self.replace).small().w(px(180.)))
                .child(
                    Button::new("editor-count")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.text_editor.large_search_title"))
                        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.count_hits(cx);
                            }
                        })),
                )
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

        let body = if self.tabs.is_empty() {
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

        let status = div()
            .flex_shrink_0()
            .flex()
            .items_center()
            .justify_between()
            .px(px(10.))
            .py(px(2.))
            .border_t_1()
            .border_color(theme.border)
            .text_size(px(10.))
            .text_color(theme.muted_foreground)
            .child(self.status.clone().unwrap_or_else(|| {
                self.tabs.get(self.active).and_then(|tab| tab.path.as_ref()).map_or_else(
                    String::new,
                    |path| path.display().to_string(),
                )
            }))
            .child(format!("{line_count} lines · {byte_count} bytes"));

        div()
            .id("text-editor")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(menu)
            .when(!self.tabs.is_empty(), |this| this.child(tabs_bar))
            .child(find_bar)
            .child(body)
            .child(status)
            .into_any_element()
    }
}
