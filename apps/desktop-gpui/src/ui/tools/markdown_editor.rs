//! Markdown 编辑器（GPUI）：源码编辑 + 受限实时预览 + 标记插入工具栏。
//!
//! Tauri 版是 `TipTap` 所见即所得；GPUI 没有 JS 运行时，按 CAP-04 的 CAP-B
//! 档交付源码 + 预览。预览支持标题/列表/表格/代码/引用等块；行间/行内公式用
//! RaTeX（KaTeX 移植）栅格化，Mermaid 围栏用纯 Rust 渲染为 SVG 再栅格化，
//! 本地图片按相对 Markdown 文件的路径加载（远程 URL 不联网，显示占位符）。
//! 内联 HTML、TipTap 式所见即所得仍不在范围内。
//!
//! 文件读写沿用文本编辑器的安全口径：打开记录 mtime，保存前发现磁盘变化
//! 先拦截一次，再次保存才覆盖；所有读写在后台线程执行。

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use gpui::component::input::{EditorState, InputEvent};
use gpui::component::scroll::ScrollableElement as _;
use gpui::component::{ActiveTheme, Icon};
use gpui::{
    TestSupportExt as _,
    AnyElement, AppContext as _, Context, Focusable as _, FontStyle, FontWeight, HighlightStyle,
    InteractiveElement, IntoElement, ParentElement, ScrollHandle, SharedString,
    StatefulInteractiveElement, StrikethroughStyle, Styled, StyledImage, StyledText, Subscription,
    Task, Window, div, img, px,
};

use crate::i18n::{self, Lang};
use crate::logic::markdown::{self, Block, InlineRun};
use crate::logic::units::human_bytes;
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 单文件读取上限；超过后提示改用文本编辑器的大文件只读视图。
const MAX_BYTES: u64 = 8 * 1024 * 1024;
const MARKDOWN_EXTENSIONS: [&str; 2] = ["md", "markdown"];

/// 后台读取结果。
struct LoadedDoc {
    path: PathBuf,
    text: String,
    mtime_ms: Option<u64>,
}

/// 打开文件失败的结构化原因。
enum LoadError {
    TooLarge(u64),
    Binary,
    Io(String),
}

/// 行间公式缓存键：公式、字号、DPI、前景色任一变化都会重新栅格化。
#[derive(Clone, PartialEq, Eq, Hash)]
struct MathCacheKey {
    latex: String,
    font_bits: u32,
    dpr_bits: u32,
    color: [u8; 4],
}

/// 已栅格化的公式（逻辑尺寸，单位 px）。
#[derive(Clone)]
struct MathImage {
    image: Arc<gpui::RenderImage>,
    width: f32,
    height: f32,
}

/// Mermaid 图缓存键：源码、主题明暗、DPI。
#[derive(Clone, PartialEq, Eq, Hash)]
struct MermaidCacheKey {
    source: String,
    dark: bool,
    dpr_bits: u32,
}

/// 公式渲染缓存上限；编辑长文档时避免无限增长。
const MATH_CACHE_MAX: usize = 256;
/// 行间公式字号（px/em）。
const MATH_FONT_SIZE: f32 = 16.0;

/// Markdown 编辑器视图状态。
pub struct MarkdownEditorView {
    lang: Lang,
    source: gpui::Entity<EditorState>,
    blocks: Vec<Block>,
    path: Option<PathBuf>,
    mtime_ms: Option<u64>,
    /// 最近一次已保存/载入的文本；用于判断脏标并避免载入时误标脏。
    baseline: String,
    dirty: bool,
    /// 已检测到磁盘外部修改；第二次保存才覆盖。
    conflict: bool,
    status: Option<String>,
    error: Option<String>,
    preview_generation: u64,
    preview_task: Option<Task<()>>,
    load_task: Option<Task<()>>,
    preview_scroll: ScrollHandle,
    /// 行间公式栅格化缓存（只在 UI 线程访问，用 `RefCell` 兼容 `&self` 渲染）。
    math_cache: RefCell<HashMap<MathCacheKey, Option<MathImage>>>,
    /// Mermaid SVG 栅格化缓存。
    mermaid_cache: RefCell<HashMap<MermaidCacheKey, Option<Arc<gpui::RenderImage>>>>,
    _input_sub: Subscription,
}

#[allow(clippy::needless_pass_by_ref_mut)]
impl MarkdownEditorView {
    /// 创建视图并订阅源码变化。
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let source = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(true)
                .language("md")
                .placeholder(i18n::t(lang, "tools.markdown_editor.editor_placeholder"))
        });
        let input_sub = cx.subscribe_in(
            &source,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                let Some(view) = this.markdown_mut() else {
                    return;
                };
                let text = view.source.read(cx).value().to_string();
                view.dirty = text != view.baseline;
                view.conflict = false;
                view.schedule_preview(window, cx);
                cx.notify();
            },
        );
        let mut view = Self {
            lang,
            source,
            blocks: Vec::new(),
            path: None,
            mtime_ms: None,
            baseline: String::new(),
            dirty: false,
            conflict: false,
            status: None,
            error: None,
            preview_generation: 0,
            preview_task: None,
            load_task: None,
            preview_scroll: ScrollHandle::new(),
            math_cache: RefCell::new(HashMap::new()),
            mermaid_cache: RefCell::new(HashMap::new()),
            _input_sub: input_sub,
        };
        if let Ok(path) = std::env::var("QRAFT_GPUI_MARKDOWN_SAMPLE") {
            view.load_path(Path::new(&path), window, cx);
        }
        view
    }

    /// 打开文件对话框选择 Markdown。
    fn pick_file(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                i18n::t(self.lang, "tools.markdown_editor.menu_open"),
                &MARKDOWN_EXTENSIONS,
            )
            .pick_file();
        if let Some(path) = picked {
            self.load_path(&path, window, cx);
        }
    }

    /// 文件关联/命令行入口。
    pub fn open_document_path(
        &mut self,
        path: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.load_path(path, window, cx);
    }

    /// 后台读取并应用 Markdown 文件；拖放与对话框共用。
    fn load_path(&mut self, path: &Path, window: &mut Window, cx: &mut Context<ToolView>) {
        self.error = None;
        let path = path.to_path_buf();
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move { load_file(&path) })
                .await;
            let _ = this.update_in(async_cx, |this, window, cx| {
                let Some(view) = this.markdown_mut() else {
                    return;
                };
                match result {
                    Ok(doc) => view.apply_doc(doc, window, cx),
                    Err(error) => {
                        view.error = Some(load_error_text(view.lang, &error));
                        cx.notify();
                    }
                }
            });
        }));
    }

    fn apply_doc(&mut self, doc: LoadedDoc, window: &mut Window, cx: &mut Context<ToolView>) {
        self.baseline.clone_from(&doc.text);
        self.source
            .update(cx, |state, cx| state.set_value(&doc.text, window, cx));
        self.blocks = markdown::parse_markdown(&doc.text);
        self.path = Some(doc.path);
        self.mtime_ms = doc.mtime_ms;
        self.dirty = false;
        self.conflict = false;
        self.status = None;
        self.error = None;
        cx.notify();
    }

    /// 150ms 防抖重建预览；连续输入只应用最后一版。
    fn schedule_preview(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.preview_generation = self.preview_generation.wrapping_add(1);
        let generation = self.preview_generation;
        self.preview_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            async_cx
                .background_executor()
                .timer(Duration::from_millis(150))
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.markdown_mut() else {
                    return;
                };
                if view.preview_generation != generation {
                    return;
                }
                let text = view.source.read(cx).value().to_string();
                view.blocks = markdown::parse_markdown(&text);
                cx.notify();
            });
        }));
    }

    /// 新建空白文档（标题栏 File 菜单）。
    pub fn new_document(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.path = None;
        self.mtime_ms = None;
        self.baseline.clear();
        self.dirty = false;
        self.conflict = false;
        self.status = None;
        self.error = None;
        self.blocks.clear();
        self.source
            .update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();
    }

    /// 打开 Markdown 文件（标题栏 File 菜单）。
    pub fn open_file(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.pick_file(window, cx);
    }

    /// 保存当前文档（标题栏 File 菜单）。
    pub fn save_document(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.save(window, cx);
    }

    /// 另存为 Markdown（标题栏 File 菜单）。
    pub fn save_as_document(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.save_as(window, cx);
    }

    /// 关闭当前文档；有未保存修改时保留内容并提示先保存。
    pub fn close_document(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        if self.dirty {
            self.status = Some(
                i18n::t(self.lang, "tools.markdown_editor.unsaved_close_hint")
                    .replace("{{title}}", &self.document_title()),
            );
            cx.notify();
            return;
        }
        self.new_document(window, cx);
    }

    /// 导出独立 HTML 文件（标题栏 File 菜单 / 导出菜单）。
    pub fn export_html(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let source = self.source.read(cx).value().to_string();
        let blocks = markdown::parse_markdown(&source);
        let title = self.document_title();
        let html = markdown::to_html_document(&title, &blocks);
        let name = self.path.as_ref().map_or_else(
            || "untitled.html".to_string(),
            |path| file_name(&path.with_extension("html")),
        );
        let picked = rfd::FileDialog::new()
            .add_filter(
                i18n::t(self.lang, "tools.markdown_editor.export_html"),
                &["html"],
            )
            .set_file_name(name)
            .save_file();
        let Some(path) = picked else {
            return;
        };
        let display = file_name(&path);
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let path_for_write = path.clone();
            let result = async_cx
                .background_executor()
                .spawn(async move { std::fs::write(&path_for_write, html) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.markdown_mut() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        view.status = Some(
                            i18n::t(view.lang, "tools.markdown_editor.toast_exported")
                                .replace("{{name}}", &display),
                        );
                    }
                    Err(error) => {
                        view.error = Some(format!(
                            "{}: {error}",
                            i18n::t(view.lang, "tools.markdown_editor.err_save")
                        ));
                    }
                }
                cx.notify();
            });
        }));
    }

    /// 文档标题：文件名去掉扩展名；未命名文档回退 `untitled`。
    fn document_title(&self) -> String {
        self.path.as_ref().map_or_else(
            || "untitled".to_string(),
            |path| {
                path.file_stem()
                    .map_or_else(|| file_name(path), |stem| stem.to_string_lossy().into_owned())
            },
        )
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let Some(path) = self.path.clone() else {
            self.save_as(window, cx);
            return;
        };
        let text = self.source.read(cx).value().to_string();
        if !self.conflict && self.mtime_ms.is_some() && file_mtime_ms(&path) != self.mtime_ms {
            self.conflict = true;
            self.error = Some(
                i18n::t(self.lang, "tools.markdown_editor.external_modified_hint")
                    .replace("{{title}}", &file_name(&path)),
            );
            cx.notify();
            return;
        }
        self.save_to(path, text, window, cx);
    }

    fn save_as(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let name = self
            .path
            .as_ref()
            .map_or_else(|| "untitled.md".to_string(), |path| file_name(path));
        let picked = rfd::FileDialog::new()
            .add_filter(
                i18n::t(self.lang, "tools.markdown_editor.export_md"),
                &MARKDOWN_EXTENSIONS,
            )
            .set_file_name(name)
            .save_file();
        let Some(path) = picked else {
            return;
        };
        let text = self.source.read(cx).value().to_string();
        self.path = Some(path.clone());
        self.save_to(path, text, window, cx);
    }

    fn save_to(
        &mut self,
        path: PathBuf,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        let saved_text = text.clone();
        let display = file_name(&path);
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let path_for_write = path.clone();
            let result = async_cx
                .background_executor()
                .spawn(async move { std::fs::write(&path_for_write, text) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.markdown_mut() else {
                    return;
                };
                match result {
                    Ok(()) => {
                        view.path = Some(path.clone());
                        view.mtime_ms = file_mtime_ms(&path);
                        view.baseline = saved_text;
                        view.dirty = false;
                        view.conflict = false;
                        view.error = None;
                        view.status = Some(
                            i18n::t(view.lang, "tools.markdown_editor.toast_saved")
                                .replace("{{name}}", &display),
                        );
                    }
                    Err(error) => {
                        view.error = Some(format!(
                            "{}: {error}",
                            i18n::t(view.lang, "tools.markdown_editor.err_save")
                        ));
                    }
                }
                cx.notify();
            });
        }));
    }

    /// 行内标记包裹：有选区包住选区，无选区插入占位文本并全选占位。
    fn wrap_marker(
        &mut self,
        left: &str,
        right: &str,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.source.update(cx, |state, cx| {
            let selected = state.selected_value().to_string();
            let range = state.selected_range();
            let (inserted, selection) = wrap_text(&selected, left, right, placeholder);
            state.replace(inserted, window, cx);
            if let Some((start, end)) = selection {
                state.set_selected_range(range.start + start..range.start + end, cx);
            }
            let handle = state.focus_handle(cx);
            window.focus(&handle, cx);
        });
    }

    /// 行首前缀（标题/引用/列表）；多行选区逐行加前缀。
    fn prefix_marker(&mut self, prefix: &str, window: &mut Window, cx: &mut Context<ToolView>) {
        self.source.update(cx, |state, cx| {
            let text = state.value().to_string();
            let range = state.selected_range();
            let (replace_range, replaced) = prefix_lines_text(&text, &range, prefix);
            state.set_selected_range(replace_range, cx);
            state.replace(replaced, window, cx);
            let handle = state.focus_handle(cx);
            window.focus(&handle, cx);
        });
    }

    /// 插入一段模板并把光标放到末尾（表格）。
    fn insert_template(&mut self, template: String, window: &mut Window, cx: &mut Context<ToolView>) {
        self.source.update(cx, |state, cx| {
            state.replace(template, window, cx);
            let handle = state.focus_handle(cx);
            window.focus(&handle, cx);
        });
    }

    /// 复制当前 Markdown 源码。
    fn copy_source(&self, cx: &mut Context<ToolView>) {
        let text = self.source.read(cx).value().to_string();
        if !text.is_empty() {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    /// 渲染工具页。
    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let dpr = window.scale_factor();
        let toolbar = self.toolbar(lang, cx);

        let title = self.path.as_ref().map_or_else(
            || i18n::t(lang, "tools.markdown_editor.untitled_doc").to_string(),
            |path| file_name(path),
        );
        let input_header = config::pane_header(
            title,
            Vec::new(),
            theme.border,
            theme.popover,
        );
        let input_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(input_header)
            .child(config::code_editor(&self.source, false, 2, cx));

        let mut preview_actions = vec![config::header_action(
            "md-copy-source",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.markdown_mut() {
                    view.copy_source(cx);
                }
            }),
        )];
        if self.dirty {
            preview_actions.push(
                div()
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .px(px(4.))
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child("●")
                    .child(i18n::t(lang, "tools.markdown_editor.dirty_tooltip"))
                    .into_any_element(),
            );
        }
        let preview_header = config::pane_header(
            i18n::t(lang, "tools.markdown_editor.preview_label").to_string(),
            preview_actions,
            theme.border,
            theme.popover,
        );

        let preview_body = if self.blocks.is_empty() {
            config::empty_state(
                "file-text",
                i18n::t(lang, "tools.markdown_editor.empty_hint"),
                cx,
            )
        } else {
            div()
                .id("markdown-preview-body")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&self.preview_scroll)
                .vertical_scrollbar(&self.preview_scroll)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .p(px(18.))
                        .children(
                            self.blocks
                                .iter()
                                .map(|block| render_block(self, block, dpr, cx)),
                        ),
                )
                .into_any_element()
        };
        let preview_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_h_0()
            .child(preview_header)
            .child(preview_body);

        let split = config::split_ratio(
            "markdown-split",
            config::viewport_size(window).0,
            50.0,
            input_pane.into_any_element(),
            preview_pane.into_any_element(),
            cx,
        );

        let mut root = div()
            .id("markdown-editor")
            .test_support()
            .on_drop(config::drop_paths(cx, |this, path, window, cx| {
                if let Some(view) = this.markdown_mut() {
                    view.load_path(&path, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(toolbar);
        if let Some(error) = self.error.as_deref() {
            root = root.child(
                div()
                    .flex_shrink_0()
                    .child(config::error_banner(error, cx)),
            );
        }
        if let Some(status) = self.status.as_deref() {
            root = root.child(
                div()
                    .flex_shrink_0()
                    .px(px(12.))
                    .py(px(4.))
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(status.to_string()),
            );
        }
        root.child(div().flex_1().min_h_0().child(split))
            .child(
                div()
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(theme.border)
                    .px(px(12.))
                    .py(px(4.))
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.markdown_editor.capability_hint")),
            )
            .into_any_element()
    }

    #[allow(clippy::too_many_lines)] // 工具栏按钮多，集中一处便于对齐 Tauri
    fn toolbar(&self, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let foreground = theme.foreground;
        let hover = theme.accent;

        let action = |id: &'static str, icon: &'static str, label: String| {
            let tooltip = label.clone();
            div()
                .id(id)
                .role(gpui::Role::Button)
                .aria_label(label)
                .flex()
                .items_center()
                .justify_center()
                .size(px(26.))
                .rounded(px(4.))
                .text_color(muted)
                .cursor_pointer()
                .hover(move |style| style.bg(hover).text_color(foreground))
                .tooltip(move |window, cx| {
                    crate::ui::tooltip(tooltip.clone()).build(window, cx)
                })
                .child(
                    Icon::empty()
                        .path(crate::ui::icon_path(icon))
                        .size(px(14.)),
                )
        };

        let mut row = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .gap(px(2.))
            .h(px(34.))
            .px(px(8.))
            .border_b_1()
            .border_color(theme.border)
            .child(
                action("md-fmt-bold", "bold", i18n::t(lang, "tools.markdown_editor.fmt_bold").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            let placeholder = i18n::t(view.lang, "tools.markdown_editor.ph_bold").to_string();
                            view.wrap_marker("**", "**", &placeholder, window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-italic", "italic", i18n::t(lang, "tools.markdown_editor.fmt_italic").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            let placeholder = i18n::t(view.lang, "tools.markdown_editor.ph_italic").to_string();
                            view.wrap_marker("*", "*", &placeholder, window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-strike", "strikethrough", i18n::t(lang, "tools.markdown_editor.fmt_strike").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            let placeholder = i18n::t(view.lang, "tools.markdown_editor.ph_strike").to_string();
                            view.wrap_marker("~~", "~~", &placeholder, window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-code", "code", i18n::t(lang, "tools.markdown_editor.fmt_inline_code").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            let placeholder = i18n::t(view.lang, "tools.markdown_editor.ph_code").to_string();
                            view.wrap_marker("`", "`", &placeholder, window, cx);
                        }
                    })),
            )
            .child(divider(muted))
            .child(
                action("md-fmt-h1", "heading-1", i18n::t(lang, "tools.markdown_editor.fmt_h1").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.prefix_marker("# ", window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-h2", "heading-2", i18n::t(lang, "tools.markdown_editor.fmt_h2").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.prefix_marker("## ", window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-quote", "text-quote", i18n::t(lang, "tools.markdown_editor.fmt_quote").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.prefix_marker("> ", window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-bullet", "list", i18n::t(lang, "tools.markdown_editor.fmt_bullet").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.prefix_marker("- ", window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-ordered", "list-ordered", i18n::t(lang, "tools.markdown_editor.fmt_ordered").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.prefix_marker("1. ", window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-task", "list-checks", i18n::t(lang, "tools.markdown_editor.fmt_task").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            view.prefix_marker("- [ ] ", window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-table", "table", i18n::t(lang, "tools.markdown_editor.fmt_table").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            let col_a = i18n::t(view.lang, "tools.markdown_editor.table_col_a").to_string();
                            let col_b = i18n::t(view.lang, "tools.markdown_editor.table_col_b").to_string();
                            let cell = i18n::t(view.lang, "tools.markdown_editor.table_cell").to_string();
                            let template = format!(
                                "| {col_a} | {col_b} |\n| --- | --- |\n| {cell} | {cell} |\n"
                            );
                            view.insert_template(template, window, cx);
                        }
                    })),
            )
            .child(
                action("md-fmt-link", "link", i18n::t(lang, "tools.markdown_editor.fmt_link").to_string())
                    .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                        if let Some(view) = this.markdown_mut() {
                            let placeholder = i18n::t(view.lang, "tools.markdown_editor.link_text").to_string();
                            view.wrap_marker("[", "](https://)", &placeholder, window, cx);
                        }
                    })),
            )
            .child(divider(muted))
            .child(config::header_action(
                "md-open",
                i18n::t(lang, "tools.markdown_editor.menu_open"),
                Some("folder-open"),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.markdown_mut() {
                        view.pick_file(window, cx);
                    }
                }),
            ))
            .child(config::header_action(
                "md-save",
                i18n::t(lang, "tools.markdown_editor.menu_save"),
                Some("save"),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.markdown_mut() {
                        view.save(window, cx);
                    }
                }),
            ))
            .child(config::header_action(
                "md-save-as",
                i18n::t(lang, "tools.markdown_editor.menu_save_as"),
                Some("save-all"),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.markdown_mut() {
                        view.save_as(window, cx);
                    }
                }),
            ));

        row = row.child(div().flex_1());
        if let Some(path) = self.path.as_ref() {
            row = row.child(
                div()
                    .min_w_0()
                    .max_w(px(280.))
                    .truncate()
                    .text_size(px(11.))
                    .text_color(muted)
                    .child(file_name(path)),
            );
        }
        if self.dirty {
            row = row.child(
                div()
                    .ml(px(6.))
                    .size(px(7.))
                    .rounded_full()
                    .bg(theme.primary),
            );
        }
        row.into_any_element()
    }
}

fn divider(color: gpui::Hsla) -> AnyElement {
    div()
        .mx(px(4.))
        .h(px(16.))
        .w(px(1.))
        .bg(color.opacity(0.4))
        .into_any_element()
}

/// 渲染单个预览块。
#[allow(clippy::too_many_lines, clippy::cast_precision_loss)] // 图像像素尺寸 < 2^23
fn render_block(
    view: &MarkdownEditorView,
    block: &Block,
    dpr: f32,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let foreground = theme.foreground;
    let muted = theme.muted_foreground;
    let mono = theme.mono_font_family.clone();
    match block {
        Block::Heading { level, runs } => {
            let (size, weight) = match level {
                1 => (24., FontWeight::BOLD),
                2 => (20., FontWeight::BOLD),
                3 => (17., FontWeight::SEMIBOLD),
                4 => (15., FontWeight::SEMIBOLD),
                5 => (14., FontWeight::SEMIBOLD),
                _ => (13., FontWeight::SEMIBOLD),
            };
            inline_element(view, dpr, runs, size, weight, foreground, &mono, cx)
        }
        Block::Paragraph(runs) => {
            inline_element(view, dpr, runs, 13., FontWeight::NORMAL, foreground, &mono, cx)
        }
        Block::Code { language, text } => {
            if language.eq_ignore_ascii_case("mermaid")
                && let Some(image) = mermaid_image(view, text, dpr, cx)
            {
                // SVG 的固有尺寸可能远大于分栏宽度；按比例缩到可视框内，
                // 避免大图撑满预览并压掉后面的块。
                let size = image.size(0);
                let raw_w = size.width.0.max(1) as f32 / dpr;
                let raw_h = size.height.0.max(1) as f32 / dpr;
                let scale = (640.0 / raw_w).min(520.0 / raw_h).min(1.0);
                return div()
                    .flex()
                    .w_full()
                    .justify_center()
                    .p(px(6.))
                    .child(
                        img(image)
                            .w(px(raw_w * scale))
                            .h(px(raw_h * scale))
                            .object_fit(gpui::ObjectFit::Contain)
                            .max_w_full(),
                    )
                    .into_any_element();
            }
            code_block(language, text, cx)
        }
        Block::Quote(inner) => div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .border_l_3()
            .border_color(theme.primary.opacity(0.4))
            .pl(px(12.))
            .children(inner.iter().map(|block| render_block(view, block, dpr, cx)))
            .into_any_element(),
        Block::List {
            ordered,
            start,
            items,
        } => {
            let mut list = div().flex().flex_col().gap(px(4.));
            for (index, item) in items.iter().enumerate() {
                let marker = item.checked.map_or(
                    if *ordered { "" } else { "•" },
                    |checked| if checked { "☑" } else { "☐" },
                );
                let number = if *ordered && item.checked.is_none() {
                    Some(format!("{}", start + index as u64))
                } else {
                    None
                };
                let mut row = div()
                    .flex()
                    .items_start()
                    .gap(px(6.))
                    .text_size(px(13.))
                    .text_color(foreground);
                if let Some(number) = number {
                    row = row.child(
                        div()
                            .flex_shrink_0()
                            .min_w(px(18.))
                            .text_color(muted)
                            .child(number),
                    );
                } else {
                    row = row.child(
                        div()
                            .flex_shrink_0()
                            .min_w(px(18.))
                            .text_color(if item.checked == Some(true) {
                                theme.primary
                            } else {
                                muted
                            })
                            .child(marker),
                    );
                }
                row = row.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .children(item.blocks.iter().map(|block| render_block(view, block, dpr, cx))),
                );
                list = list.child(row);
            }
            list.into_any_element()
        }
        Block::Table(table) => {
            let mut body = div()
                .flex()
                .flex_col()
                .rounded(px(6.))
                .border_1()
                .border_color(theme.border)
                .overflow_hidden();
            if !table.header.is_empty() {
                let mut header = div()
                    .flex()
                    .w_full()
                    .border_b_1()
                    .border_color(theme.border)
                    .bg(theme.accent);
                for cell in &table.header[0] {
                    header = header.child(table_cell(cell, true, cx));
                }
                body = body.child(header);
            }
            for row in &table.rows {
                let mut row_el = div()
                    .flex()
                    .w_full()
                    .border_b_1()
                    .border_color(theme.border);
                for cell in row {
                    row_el = row_el.child(table_cell(cell, false, cx));
                }
                body = body.child(row_el);
            }
            div().overflow_x_scrollbar().child(body).into_any_element()
        }
        Block::Rule => div()
            .h(px(1.))
            .w_full()
            .bg(theme.border)
            .into_any_element(),
        Block::Math { latex } => render_math(view, latex, dpr, cx),
        Block::Html(html) => div()
            .rounded(px(6.))
            .bg(theme.accent)
            .p(px(8.))
            .font_family(mono)
            .text_size(px(11.))
            .text_color(muted)
            .child(html.clone())
            .into_any_element(),
    }
}

/// 单个 run 的 StyledText（含行内公式的段落按 run 拆分渲染）。
fn single_run_text(
    run: &InlineRun,
    color: gpui::Hsla,
    theme: &gpui::component::Theme,
    mono: &SharedString,
) -> StyledText {
    let len = run.text.len();
    let mut styled = StyledText::new(run.text.clone());
    if run.bold || run.italic || run.strike || run.code || run.link.is_some() {
        let style = HighlightStyle {
            color: run.link.as_ref().map(|_| theme.primary).or(Some(color)),
            font_weight: run.bold.then_some(FontWeight::BOLD),
            font_style: run.italic.then_some(FontStyle::Italic),
            background_color: run.code.then_some(theme.accent),
            strikethrough: run.strike.then_some(StrikethroughStyle {
                thickness: px(1.),
                color: Some(theme.muted_foreground),
            }),
            ..HighlightStyle::default()
        };
        styled = styled.with_highlights(vec![(0..len, style)]);
    }
    if run.code {
        styled = styled.with_font_family_overrides(vec![(0..len, mono.clone())]);
    }
    styled
}

/// 行内图片：仅本地路径（相对 Markdown 文件）或 `file://`；远程 URL 不联网。
fn image_element(
    view: &MarkdownEditorView,
    source: &str,
    alt: &str,
    size: f32,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let Some(path) = resolve_image_source(view.path.as_deref(), source) else {
        return image_placeholder(source, alt, size, theme);
    };
    if !path.is_file() {
        return image_placeholder(source, alt, size, theme);
    }
    div()
        .flex()
        .items_center()
        .py(px(2.))
        .child(
            img(path)
                .max_w(px(640.))
                .max_h(px(360.))
                .object_fit(gpui::ObjectFit::Contain)
                .rounded(px(4.)),
        )
        .into_any_element()
}

fn image_placeholder(
    source: &str,
    alt: &str,
    size: f32,
    theme: &gpui::component::Theme,
) -> AnyElement {
    let label = if alt.is_empty() { source } else { alt };
    div()
        .rounded(px(4.))
        .bg(theme.accent)
        .px(px(6.))
        .py(px(2.))
        .text_size(px(size * 0.85))
        .text_color(theme.muted_foreground)
        .child(format!("[图片: {label}] {source}"))
        .into_any_element()
}

/// 解析图片源：相对路径基于 Markdown 文件目录；远程/`data:` 一律拒绝。
fn resolve_image_source(base: Option<&Path>, source: &str) -> Option<PathBuf> {
    let source = source.trim();
    if source.is_empty()
        || source.starts_with("http://")
        || source.starts_with("https://")
        || source.starts_with("data:")
    {
        return None;
    }
    let raw = source.strip_prefix("file://").unwrap_or(source);
    // Windows 的 file:///C:/... 去掉前导斜杠后再按绝对路径处理。
    let raw = if cfg!(windows) {
        raw.strip_prefix('/')
            .filter(|rest| rest.as_bytes().get(1) == Some(&b':'))
            .unwrap_or(raw)
    } else {
        raw
    };
    let path = PathBuf::from(raw);
    if path.is_absolute() {
        return Some(path);
    }
    Some(base?.parent()?.join(path))
}

/// 行内公式栅格化：按（公式 / 字号 / DPI / 前景色）缓存，失败返回 `None`。
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn math_image(
    view: &MarkdownEditorView,
    latex: &str,
    font_size: f32,
    dpr: f32,
    cx: &Context<ToolView>,
) -> Option<MathImage> {
    let color = cx.theme().foreground;
    let rgba: gpui::Rgba = color.into();
    let key = MathCacheKey {
        latex: latex.to_string(),
        font_bits: font_size.to_bits(),
        dpr_bits: dpr.to_bits(),
        color: [
            (rgba.r * 255.0).round() as u8,
            (rgba.g * 255.0).round() as u8,
            (rgba.b * 255.0).round() as u8,
            (rgba.a * 255.0).round() as u8,
        ],
    };
    let mut cache = view.math_cache.borrow_mut();
    if cache.len() >= MATH_CACHE_MAX && !cache.contains_key(&key) {
        cache.clear();
    }
    cache
        .entry(key)
        .or_insert_with(|| {
            ratex_gpui::render::render_latex(latex, font_size, dpr, color).map(|rendered| {
                MathImage {
                    image: rendered.image,
                    width: rendered.width,
                    height: rendered.height,
                }
            })
        })
        .clone()
}

/// 行间公式：按（公式 / 字号 / DPI / 前景色）缓存栅格化结果；失败回退源码。
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn render_math(
    view: &MarkdownEditorView,
    latex: &str,
    dpr: f32,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();

    math_image(view, latex, MATH_FONT_SIZE, dpr, cx).map_or_else(
        || {
            div()
                .rounded(px(6.))
                .bg(theme.accent)
                .p(px(8.))
                .font_family(theme.mono_font_family.clone())
                .text_size(px(12.))
                .text_color(theme.muted_foreground)
                .child(format!("$$\n{latex}\n$$"))
                .into_any_element()
        },
        |math| {
            div()
                .flex()
                .w_full()
                .justify_center()
                .py(px(4.))
                .child(
                    img(math.image)
                        .w(px(math.width))
                        .h(px(math.height))
                        .max_w_full(),
                )
                .into_any_element()
        },
    )
}

/// 代码块外观（Mermaid 渲染失败时也复用它显示源码）。
fn code_block(language: &str, text: &str, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let mut block = div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .rounded(px(6.))
        .bg(theme.accent)
        .p(px(10.))
        .font_family(theme.mono_font_family.clone())
        .text_size(px(12.))
        .text_color(theme.foreground);
    if !language.is_empty() {
        block = block.child(
            div()
                .text_size(px(10.))
                .text_color(theme.muted_foreground)
                .child(language.to_uppercase()),
        );
    }
    block
        .child(StyledText::new(text.to_string()))
        .into_any_element()
}

/// gpui 的 SVG 栅格化器（系统字体表只加载一次）。
fn svg_renderer() -> &'static gpui::SvgRenderer {
    static RENDERER: std::sync::OnceLock<gpui::SvgRenderer> = std::sync::OnceLock::new();
    RENDERER.get_or_init(|| {
        gpui::SvgRenderer::new(Arc::new(gpui::assets::AllAssets))
    })
}

/// Mermaid 围栏 → SVG（纯 Rust 渲染）→ RenderImage；按源码/明暗/DPI 缓存。
fn mermaid_image(
    view: &MarkdownEditorView,
    source: &str,
    dpr: f32,
    cx: &Context<ToolView>,
) -> Option<Arc<gpui::RenderImage>> {
    let dark = cx.theme().background.l < 0.5;
    let key = MermaidCacheKey {
        source: source.to_string(),
        dark,
        dpr_bits: dpr.to_bits(),
    };
    let mut cache = view.mermaid_cache.borrow_mut();
    if cache.len() >= MATH_CACHE_MAX && !cache.contains_key(&key) {
        cache.clear();
    }
    cache
        .entry(key)
        .or_insert_with(|| {
            let theme = if dark {
                mermaid_svg::Theme::dark()
            } else {
                mermaid_svg::Theme::default()
            };
            mermaid_svg::render_with(source, &theme)
                .ok()
                .and_then(|svg| svg_renderer().render_single_frame(svg.as_bytes(), dpr).ok())
        })
        .clone()
}

fn table_cell(text: &str, header: bool, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex_1()
        .min_w(px(72.))
        .px(px(8.))
        .py(px(4.))
        .text_size(px(12.))
        .font_weight(if header {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        })
        .text_color(theme.foreground)
        .child(text.to_string())
        .into_any_element()
}

/// 行内文本：用 `StyledText` 的 run 高亮表达加粗/斜体/删除线/行内代码/链接。
#[allow(clippy::too_many_arguments)] // 文本样式沿调用点传入，拆结构体反而增加样板
fn inline_element(
    view: &MarkdownEditorView,
    dpr: f32,
    runs: &[InlineRun],
    size: f32,
    weight: FontWeight,
    color: gpui::Hsla,
    mono: &SharedString,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();

    // 含行内公式时用 flex-wrap 行承载“文本 run + 公式图片”；普通段落仍走
    // StyledText 单元素，避免改变原有换行与字距。
    if runs.iter().any(|run| run.math.is_some() || run.image.is_some()) {
        let mut row = div().flex().flex_wrap().items_center();
        for run in runs {
            if let Some(source) = run.image.as_deref() {
                row = row.child(image_element(view, source, &run.text, size, cx));
            } else if let Some(latex) = run.math.as_deref() {
                if let Some(math) = math_image(view, latex, size, dpr, cx) {
                    row = row.child(
                        img(math.image)
                            .flex_shrink_0()
                            .w(px(math.width))
                            .h(px(math.height)),
                    );
                } else {
                    row = row.child(
                        div()
                            .font_family(mono.clone())
                            .text_size(px(size * 0.95))
                            .text_color(theme.muted_foreground)
                            .child(format!("${latex}$")),
                    );
                }
            } else {
                row = row.child(
                    div()
                        .text_size(px(size))
                        .font_weight(weight)
                        .text_color(color)
                        .line_height(px(size * 1.5))
                        .child(single_run_text(run, color, theme, mono)),
                );
            }
        }
        return row.into_any_element();
    }

    let text: String = runs.iter().map(|run| run.text.as_str()).collect();
    let mut highlights = Vec::new();
    let mut mono_overrides = Vec::new();
    let mut offset = 0;
    for run in runs {
        let start = offset;
        offset += run.text.len();
        if start == offset {
            continue;
        }
        if run.bold
            || run.italic
            || run.strike
            || run.code
            || run.link.is_some()
        {
            let style = HighlightStyle {
                color: run.link.as_ref().map(|_| theme.primary),
                font_weight: run.bold.then_some(FontWeight::BOLD),
                font_style: run.italic.then_some(FontStyle::Italic),
                background_color: run.code.then_some(theme.accent),
                strikethrough: run.strike.then_some(StrikethroughStyle {
                    thickness: px(1.),
                    color: Some(theme.muted_foreground),
                }),
                ..HighlightStyle::default()
            };
            highlights.push((start..offset, style));
        }
        if run.code {
            mono_overrides.push((start..offset, mono.clone()));
        }
    }
    let mut styled = StyledText::new(text);
    if !highlights.is_empty() {
        styled = styled.with_highlights(highlights);
    }
    if !mono_overrides.is_empty() {
        styled = styled.with_font_family_overrides(mono_overrides);
    }
    div()
        .text_size(px(size))
        .font_weight(weight)
        .text_color(color)
        .line_height(px(size * 1.5))
        .child(styled)
        .into_any_element()
}

/// 行内包裹的纯函数：返回插入文本与需要选中的占位区（相对插入起点）。
fn wrap_text(selected: &str, left: &str, right: &str, placeholder: &str) -> (String, Option<(usize, usize)>) {
    if selected.is_empty() {
        let inserted = format!("{left}{placeholder}{right}");
        let start = left.len();
        let end = start + placeholder.len();
        (inserted, Some((start, end)))
    } else {
        (format!("{left}{selected}{right}"), None)
    }
}

/// 逐行加前缀的纯函数：返回被替换的范围与新文本。
fn prefix_lines_text(
    text: &str,
    range: &std::ops::Range<usize>,
    prefix: &str,
) -> (std::ops::Range<usize>, String) {
    let start = text
        .get(..range.start)
        .and_then(|before| before.rfind('\n'))
        .map_or(0, |index| index + 1);
    let end_offset = range.end.min(text.len());
    let end = text
        .get(end_offset..)
        .and_then(|after| after.find('\n'))
        .map_or(end_offset, |index| end_offset + index);
    let Some(slice) = text.get(start..end) else {
        return (range.clone(), text.to_string());
    };
    let mut replaced = String::new();
    for (index, line) in slice.split('\n').enumerate() {
        if index > 0 {
            replaced.push('\n');
        }
        if !line.is_empty() {
            replaced.push_str(prefix);
        }
        replaced.push_str(line);
    }
    (start..end, replaced)
}

fn load_file(path: &Path) -> Result<LoadedDoc, LoadError> {
    let metadata = std::fs::metadata(path).map_err(|error| LoadError::Io(error.to_string()))?;
    if metadata.len() > MAX_BYTES {
        return Err(LoadError::TooLarge(metadata.len()));
    }
    let bytes = std::fs::read(path).map_err(|error| LoadError::Io(error.to_string()))?;
    if bytes.contains(&0) {
        return Err(LoadError::Binary);
    }
    Ok(LoadedDoc {
        path: path.to_path_buf(),
        text: String::from_utf8_lossy(&bytes).into_owned(),
        mtime_ms: file_mtime_ms(path),
    })
}

fn load_error_text(lang: Lang, error: &LoadError) -> String {
    match error {
        LoadError::TooLarge(size) => i18n::t_with(
            lang,
            "tools.markdown_editor.err_file_too_large",
            &[("name", &human_bytes(*size))],
        ),
        LoadError::Binary => i18n::t(lang, "tools.markdown_editor.err_file_binary").to_string(),
        LoadError::Io(message) => format!(
            "{}: {message}",
            i18n::t(lang, "tools.markdown_editor.err_open_file")
        ),
    }
}

fn file_mtime_ms(path: &Path) -> Option<u64> {
    let modified = std::fs::metadata(path).ok()?.modified().ok()?;
    modified
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|duration| u64::try_from(duration.as_millis()).unwrap_or(u64::MAX))
}

fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{MATH_FONT_SIZE, prefix_lines_text, resolve_image_source, wrap_text};

    #[test]
    fn resolves_local_image_and_rejects_remote() {
        let base = Path::new("docs/readme.md");
        assert_eq!(
            resolve_image_source(Some(base), "img/a.png"),
            Some(PathBuf::from("docs/img/a.png"))
        );
        assert_eq!(resolve_image_source(Some(base), "https://x/y.png"), None);
        assert_eq!(resolve_image_source(None, "img/a.png"), None);
    }

    #[test]
    fn display_math_rasterizes_and_invalid_latex_falls_back() {
        let rendered = ratex_gpui::render::render_latex(
            r"\frac{1}{2}",
            MATH_FONT_SIZE,
            1.0,
            gpui::black(),
        )
        .expect("valid LaTeX should rasterize");
        assert!(rendered.width > 0.0, "width={}", rendered.width);
        assert!(rendered.height > 0.0, "height={}", rendered.height);
        assert!(
            ratex_gpui::render::render_latex(r"\frac{1}{", MATH_FONT_SIZE, 1.0, gpui::black())
                .is_none(),
            "invalid LaTeX must fall back to source"
        );
    }

    #[test]
    fn mermaid_flowchart_renders_to_raster_image() {
        let svg = mermaid_svg::render("graph TD\n    A[Start] --> B[End]\n")
            .expect("valid Mermaid should produce SVG");
        assert!(svg.starts_with("<svg"));
        let image = super::svg_renderer()
            .render_single_frame(svg.as_bytes(), 1.0)
            .expect("SVG should rasterize");
        assert!(image.size(0).width.0 > 0, "{:?}", image.size(0));
        assert!(image.size(0).height.0 > 0, "{:?}", image.size(0));
    }

    #[test]
    fn wrap_without_selection_selects_placeholder() {
        let (text, selection) = wrap_text("", "**", "**", "加粗文字");
        assert_eq!(text, "**加粗文字**");
        assert_eq!(selection, Some((2, 2 + "加粗文字".len())));
    }

    #[test]
    fn wrap_with_selection_keeps_text() {
        let (text, selection) = wrap_text("已有", "*", "*", "斜体");
        assert_eq!(text, "*已有*");
        assert_eq!(selection, None);
    }

    #[test]
    fn prefix_lines_covers_whole_lines() {
        let text = "一\n二\n三";
        let (range, replaced) = prefix_lines_text(text, &(4..7), "- ");
        assert_eq!(range, 4..7);
        assert_eq!(replaced, "- 二");
    }

    #[test]
    fn prefix_lines_at_document_start() {
        let text = "标题\n正文";
        let (range, replaced) = prefix_lines_text(text, &(0..0), "# ");
        assert_eq!(range, 0..6);
        assert_eq!(replaced, "# 标题");
    }

    #[test]
    fn prefix_lines_skips_empty_lines() {
        let text = "a\n\nb";
        let (_, replaced) = prefix_lines_text(text, &(0..4), "> ");
        assert_eq!(replaced, "> a\n\n> b");
    }
}
