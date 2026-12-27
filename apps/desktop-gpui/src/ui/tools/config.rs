//! 工具配置栏标准件（`ConfigSection` / `ConfigRow`）。
//!
//! 与仓库前端约定一致：左侧 96px caption 微标签列，右侧控件列占满并允许
//! 换行；行级说明通过 caption 的原生 title 浮层展示（M2 的全局限定浮层）。

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui::component::{ActiveTheme, Icon, Sizable};
use gpui::{
    AnyElement, App, Context, Hsla, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, TestSupportExt, div, px,
};

use std::sync::atomic::{AtomicU32, Ordering};

use crate::catalog;
use crate::i18n::{self, Lang};
use crate::state::actions::SendToTool;
use crate::ui::tools::ToolView;
use qraft_editor_gpui::{
    CodeEditor, CodeEditorState, CodeEditorState as EditorState, CompletionLabels, FindLabels,
};

/// 工具内代码编辑器的全局字号（由设置页 `editor.display.fontSize` 同步）。
///
/// 各工具在 render 期间通过 [`editor_font_size`] 读取，避免每次重绘都读配置文件。
static EDITOR_FONT_SIZE: AtomicU32 = AtomicU32::new(13);

/// 设置页字号落到可读区间；配置损坏（0 / 超大值）时不把编辑器画没。
fn clamp_editor_font_size(size: u32) -> u32 {
    size.clamp(8, 48)
}

/// 更新工具内代码编辑器字号。
pub fn set_editor_font_size(size: u32) {
    EDITOR_FONT_SIZE.store(clamp_editor_font_size(size), Ordering::Relaxed);
}

/// 当前工具内代码编辑器字号。
#[must_use]
pub fn editor_font_size() -> f32 {
    let size = EDITOR_FONT_SIZE.load(Ordering::Relaxed);
    f32::from(u16::try_from(size).unwrap_or(13))
}

/// 内置查找/替换浮层的本地化文案（跟随界面语言）。
#[must_use]
pub fn editor_find_labels(lang: Lang) -> FindLabels {
    FindLabels {
        search: i18n::t(lang, "tools.text_editor.find_title")
            .to_string()
            .into(),
        replace: i18n::t(lang, "tools.text_editor.replace")
            .to_string()
            .into(),
        no_results: i18n::t(lang, "tools.text_editor.large_search_empty")
            .to_string()
            .into(),
        match_count: if lang == Lang::ZhCn {
            "{current} / {total}"
        } else {
            "{current} of {total}"
        }
        .into(),
    }
}

/// 当前界面语言下的内置查找/替换浮层文案。
#[must_use]
pub fn current_editor_find_labels() -> FindLabels {
    editor_find_labels(i18n::current())
}

/// 补全浮层加载/空态文案（跟随界面语言）。
#[must_use]
pub fn editor_completion_labels(lang: Lang) -> CompletionLabels {
    CompletionLabels {
        loading: i18n::t(lang, "tools.text_editor.completion_loading")
            .to_string()
            .into(),
        empty: i18n::t(lang, "tools.text_editor.completion_empty")
            .to_string()
            .into(),
    }
}

/// 当前界面语言下的补全浮层文案。
#[must_use]
pub fn current_editor_completion_labels() -> CompletionLabels {
    editor_completion_labels(i18n::current())
}

/// 当前界面语言下的编辑器右键菜单文案。
#[must_use]
pub fn current_editor_menu_labels() -> qraft_editor_gpui::EditorMenuLabels {
    let lang = i18n::current();
    let text = |key: &'static str| i18n::t(lang, key).to_string().into();
    qraft_editor_gpui::EditorMenuLabels {
        undo: text("chrome.editor_menu.undo"),
        redo: text("chrome.editor_menu.redo"),
        cut: text("chrome.editor_menu.cut"),
        copy: text("chrome.editor_menu.copy"),
        paste: text("chrome.editor_menu.paste"),
        select_all: text("chrome.editor_menu.select_all"),
        find: text("chrome.editor_menu.find"),
        replace: text("chrome.editor_menu.replace"),
        toggle_fold: text("chrome.editor_menu.toggle_fold"),
        fold_all: text("chrome.editor_menu.fold_all"),
        unfold_all: text("chrome.editor_menu.unfold_all"),
        word_wrap: text("chrome.editor_menu.word_wrap"),
    }
}

/// 统一的代码编辑器元素：跟随设置页字号，可选只读。
pub fn editor(state: &gpui::Entity<EditorState>, readonly: bool) -> AnyElement {
    let editor = CodeEditor::new(state)
        .find_labels(current_editor_find_labels())
        .completion_labels(current_editor_completion_labels())
        .menu_labels(current_editor_menu_labels())
        .h_full()
        .w_full()
        .text_size(px(editor_font_size()));
    if readonly {
        editor.readonly(true).into_any_element()
    } else {
        editor.into_any_element()
    }
}

/// 配置区：扁平区块，顶部 28px「配置 + 行内说明」标题行 + 若干 `config_row`。
///
/// 外框由工具页卡片提供；这里只画标题行下边线与行间分隔线，对齐 Tauri
/// `ConfigSection` 的紧凑标题行变体（h-7 / px-3 / border-b）。
pub fn config_section(
    header_hint: &'static str,
    rows: Vec<AnyElement>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let mut title = div().flex().min_w_0().items_center().gap(px(8.)).child(
        div()
            .flex_shrink_0()
            .text_size(gpui::rems(12.0 / 15.0))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme.foreground)
            .child(i18n::t(i18n::current(), "chrome.config_card.title")),
    );
    if !header_hint.is_empty() {
        title = title.child(
            div()
                .min_w_0()
                .truncate()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(header_hint),
        );
    }

    let mut section = div()
        .id("tool-config-section")
        .flex_shrink_0()
        .flex()
        .flex_col();
    // Tauri `ConfigSection`：没有 headerHint / headerAction 时不渲染标题行，
    // 只有行内容（例如 ListComparer 的参数区）。
    if !header_hint.is_empty() {
        section = section.child(
            div()
                .flex()
                .h(px(28.))
                .items_center()
                .justify_between()
                .gap(px(8.))
                .border_b_1()
                .border_color(theme.border)
                .px(px(12.))
                .child(title),
        );
    }
    section.children(rows)
}

/// 单行配置：caption（96px 微标签列）+ 控件列（占满并换行）。
pub fn config_row(
    caption: &'static str,
    caption_hint: Option<&'static str>,
    control: AnyElement,
    cx: &App,
) -> AnyElement {
    config_row_inner(None, caption, caption_hint, control, cx)
}

/// 带图标的 `config_row`：caption 前缀图标，对齐 Tauri 配置行（如 Binary）。
pub fn config_row_icon(
    icon: &'static str,
    caption: &'static str,
    caption_hint: Option<&'static str>,
    control: AnyElement,
    cx: &App,
) -> AnyElement {
    config_row_inner(Some(icon), caption, caption_hint, control, cx)
}

fn config_row_inner(
    icon: Option<&'static str>,
    caption: &'static str,
    caption_hint: Option<&'static str>,
    control: AnyElement,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let mut label = div()
        .id(caption)
        .flex()
        .w(px(96.))
        .flex_shrink_0()
        .items_center()
        .gap(px(6.));
    if let Some(icon) = icon {
        label = label.child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(14.))
                .text_color(theme.muted_foreground),
        );
    }
    let label = label.child(
        div()
            .min_w_0()
            .truncate()
            .text_size(gpui::rems(12.0 / 15.0))
            .font_weight(gpui::FontWeight::MEDIUM)
            .text_color(theme.muted_foreground)
            .child(caption),
    );
    let label = if let Some(hint) = caption_hint {
        label.tooltip(move |window, cx| crate::ui::tooltip(hint).max_w(px(420.)).build(window, cx))
    } else {
        label
    };

    div()
        .flex()
        .items_center()
        .gap_x(px(16.))
        .gap_y(px(8.))
        .px(px(16.))
        .py(px(10.))
        .border_b_1()
        .border_color(theme.border)
        .child(label)
        .child(
            div()
                .min_w_0()
                .flex_1()
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(8.))
                .child(control),
        )
        .into_any_element()
}

/// 错误条：破坏性边框 + 可换行文本。
pub fn error_banner(message: &str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .id("tool-error-banner")
        .mx(px(12.))
        .my(px(6.))
        .p(px(8.))
        .rounded(px(6.))
        .border_1()
        .border_color(theme.danger)
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.danger)
        .child(message.to_string())
        .into_any_element()
}

/// 标准「编辑框」面板：26px 标题栏 + 内容区。
///
/// 与 Tauri 版的结果面板同构：外壳 `h_full + flex_col + min_h_0`，
/// 内容区 `flex_1 + min_h_0` 承担滚动/伸缩，避免长内容撑破分栏。
pub fn text_pane(
    title: String,
    actions: Vec<AnyElement>,
    body: AnyElement,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .h_full()
        .w_full()
        .min_h_0()
        .overflow_hidden()
        .child(pane_header(title, actions, theme.border, theme.popover))
        .child(body)
        .into_any_element()
}

/// 文本框内容与 1 基光标位置，供状态栏渲染。
pub struct TextCursor {
    /// 当前文本（共享句柄，避免每帧复制整篇文本）。
    pub text: gpui::SharedString,
    /// 1 基行号。
    pub line: u32,
    /// 1 基列号。
    pub column: u32,
    /// 当前文本的字符数（按文本缓存）。
    pub chars: usize,
    /// 当前文本是否使用 CRLF 行尾（按文本缓存）。
    pub crlf: bool,
}

struct TextMetricsEntry {
    text: gpui::SharedString,
    chars: usize,
    crlf: bool,
}

thread_local! {
    static TEXT_METRICS_CACHE: std::cell::RefCell<Vec<TextMetricsEntry>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// 按文本内容缓存字符数与 CRLF 标记；同一文本重复渲染时 O(1)。
///
/// 只按堆分配后的 `(ptr, len)` 命中缓存：短文本用内联存储时指针不共享，
/// 会退化为每次重算（成本可忽略），不会误用旧值。
pub fn text_metrics(text: &gpui::SharedString) -> (usize, bool) {
    TEXT_METRICS_CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        let pointer = text.as_ptr();
        let len = text.len();
        if let Some(entry) = cache
            .iter()
            .find(|entry| entry.text.as_ptr() == pointer && entry.text.len() == len)
        {
            return (entry.chars, entry.crlf);
        }
        let chars = text.chars().count();
        let crlf = text.contains("\r\n");
        if cache.len() >= 16 {
            cache.remove(0);
        }
        cache.push(TextMetricsEntry {
            text: text.clone(),
            chars,
            crlf,
        });
        (chars, crlf)
    })
}

/// 读取文本框内容与光标位置（`cursor_position` 为 0 基，这里转 1 基）。
pub fn text_cursor(state: &gpui::Entity<CodeEditorState>, cx: &App) -> TextCursor {
    code_cursor(state, cx)
}

/// 读取代码编辑器内容与光标位置（`cursor_position` 为 0 基，这里转 1 基）。
pub fn code_cursor(state: &gpui::Entity<EditorState>, cx: &App) -> TextCursor {
    let input = state.read(cx);
    let text = input.value();
    let (chars, crlf) = text_metrics(&text);
    let position = input.cursor_position();
    TextCursor {
        text,
        line: position.line + 1,
        column: position.character + 1,
        chars,
        crlf,
    }
}

/// 代码编辑器：行号 + 文本区 + 底部状态栏；用于需要 range decoration 的编辑面板。
pub fn code_editor(
    state: &gpui::Entity<EditorState>,
    readonly: bool,
    tab_size: usize,
    cx: &App,
) -> AnyElement {
    let cursor = code_cursor(state, cx);
    let eol = if cursor.crlf { "CRLF" } else { "LF" };
    let editor = editor(state, readonly);
    div()
        .flex()
        .flex_col()
        .h_full()
        .w_full()
        .min_h_0()
        .child(div().flex_1().min_h_0().w_full().child(editor))
        .child(editor_status_metrics(
            cursor.chars,
            cursor.line,
            cursor.column,
            tab_size,
            eol,
            cx,
        ))
        .into_any_element()
}

/// 文本框编辑器：文本区 + 底部状态栏，统一使用独立 `CodeEditor` 渲染层。
pub fn text_editor(
    state: &gpui::Entity<CodeEditorState>,
    readonly: bool,
    tab_size: usize,
    cx: &App,
) -> AnyElement {
    let cursor = text_cursor(state, cx);
    let eol = if cursor.crlf { "CRLF" } else { "LF" };
    let textarea = CodeEditor::new(state)
        .find_labels(current_editor_find_labels())
        .menu_labels(current_editor_menu_labels())
        .h_full()
        .w_full();
    let textarea = if readonly {
        textarea.readonly(true).into_any_element()
    } else {
        textarea.into_any_element()
    };
    div()
        .flex()
        .flex_col()
        .h_full()
        .w_full()
        .min_h_0()
        .child(div().flex_1().min_h_0().w_full().child(textarea))
        .child(editor_status_metrics(
            cursor.chars,
            cursor.line,
            cursor.column,
            tab_size,
            eol,
            cx,
        ))
        .into_any_element()
}

/// 带底部状态栏的编辑框（字符数 / 行数 / 缩进 / `EOL`），对齐 Tauri `CodeEditor`。
pub fn editor_pane(
    title: String,
    actions: Vec<AnyElement>,
    body: AnyElement,
    status: AnyElement,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .h_full()
        .w_full()
        .min_h_0()
        .overflow_hidden()
        .child(pane_header(title, actions, theme.border, theme.popover))
        .child(body)
        .child(status)
        .into_any_element()
}

/// 编辑器状态栏：字符数 / 行列 / 缩进 / EOL（右对齐，对齐 Tauri `CodeEditor`）。
///
/// 字符数由调用方提供（`text_metrics` / `code_cursor` 按文本缓存），避免每帧重扫全文。
pub fn editor_status_metrics(
    chars: usize,
    line: u32,
    column: u32,
    tab_size: usize,
    eol: &str,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let lang = i18n::current();
    let chars_text = chars.to_string();
    let line_text = line.to_string();
    let column_text = column.to_string();
    let indent_text = tab_size.to_string();
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(8.))
        .h(px(22.))
        .px(px(8.))
        .border_t_1()
        .border_color(theme.input)
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.muted_foreground)
        .child(i18n::t_with(
            lang,
            "chrome.code_editor.char_count",
            &[("count", &chars_text)],
        ))
        .child(i18n::t_with(
            lang,
            "chrome.code_editor.status_pos",
            &[("line", &line_text), ("column", &column_text)],
        ))
        .child(i18n::t_with(
            lang,
            "chrome.code_editor.indent_label",
            &[("size", &indent_text)],
        ))
        .child(eol.to_string())
        .into_any_element()
}

/// 左右等分栏（与仓库工具主区契约一致：字符串百分比不是像素）。
///
/// 面板宽度按窗口可视宽度动态取半，最小 180px，避免窄窗口挤压。
pub fn split_half(
    id: &'static str,
    viewport_width: f32,
    left: AnyElement,
    right: AnyElement,
    cx: &App,
) -> AnyElement {
    let half = ((viewport_width - 300.) / 2.).max(180.);
    let border = cx.theme().border;
    gpui::component::h_resizable(id)
        .child(
            gpui::component::resizable_panel().size(px(half)).child(
                div()
                    .h_full()
                    .w_full()
                    .min_w_0()
                    .border_r_1()
                    .border_color(border)
                    .child(left),
            ),
        )
        .child(
            gpui::component::resizable_panel().size(px(half)).child(
                div()
                    .h_full()
                    .w_full()
                    .min_w_0()
                    .border_l_1()
                    .border_color(border)
                    .child(right),
            ),
        )
        .into_any_element()
}

/// 左右非等比分栏（对应 Tauri `defaultSize` 百分比）。
///
/// 与 `split_half` 同一分栏契约：缝两侧各画 1px 边框。
pub fn split_ratio(
    id: &'static str,
    viewport_width: f32,
    left_percent: f32,
    left: AnyElement,
    right: AnyElement,
    cx: &App,
) -> AnyElement {
    let available = (viewport_width - 300.).max(360.);
    let left_width = available * left_percent / 100.;
    let right_width = (available - left_width).max(120.);
    let border = cx.theme().border;
    gpui::component::h_resizable(id)
        .child(
            gpui::component::resizable_panel()
                .size(px(left_width))
                .child(
                    div()
                        .h_full()
                        .w_full()
                        .min_w_0()
                        .border_r_1()
                        .border_color(border)
                        .child(left),
                ),
        )
        .child(
            gpui::component::resizable_panel()
                .size(px(right_width))
                .child(
                    div()
                        .h_full()
                        .w_full()
                        .min_w_0()
                        .border_l_1()
                        .border_color(border)
                        .child(right),
                ),
        )
        .into_any_element()
}

/// 三栏分栏（正则 40/36/24、列表比较 34/33/33 等）。
pub fn split_three(
    id: &'static str,
    viewport_width: f32,
    percents: [f32; 3],
    panes: [AnyElement; 3],
    cx: &App,
) -> AnyElement {
    let available = (viewport_width - 300.).max(480.);
    let total = percents[0] + percents[1] + percents[2];
    let border = cx.theme().border;
    let mut widths = [0.; 3];
    for (index, percent) in percents.iter().enumerate() {
        widths[index] = (available * percent / total).max(120.);
    }
    let [first, second, third] = panes;
    gpui::component::h_resizable(id)
        .child(
            gpui::component::resizable_panel()
                .size(px(widths[0]))
                .child(
                    div()
                        .h_full()
                        .w_full()
                        .min_w_0()
                        .border_r_1()
                        .border_color(border)
                        .child(first),
                ),
        )
        .child(
            gpui::component::resizable_panel()
                .size(px(widths[1]))
                .child(
                    div()
                        .h_full()
                        .w_full()
                        .min_w_0()
                        .border_l_1()
                        .border_r_1()
                        .border_color(border)
                        .child(second),
                ),
        )
        .child(
            gpui::component::resizable_panel()
                .size(px(widths[2]))
                .child(
                    div()
                        .h_full()
                        .w_full()
                        .min_w_0()
                        .border_l_1()
                        .border_color(border)
                        .child(third),
                ),
        )
        .into_any_element()
}
///
/// GPUI 的 `on_drop` 回调只拿得到 `&mut App`，所以这里捕获当前工具实体，
/// 再用 `Entity::update` 回投到 `ToolView`；取第一个路径（多选由工具自行处理）。
pub fn drop_paths(
    cx: &Context<ToolView>,
    on_path: impl Fn(&mut ToolView, std::path::PathBuf, &mut gpui::Window, &mut Context<ToolView>)
    + 'static,
) -> impl Fn(&gpui::ExternalPaths, &mut gpui::Window, &mut gpui::App) + 'static {
    let entity = cx.entity();
    move |paths, window, cx| {
        let Some(path) = paths.paths().first().cloned() else {
            return;
        };
        entity.update(cx, |this, cx| {
            on_path(this, path, window, cx);
            cx.notify();
        });
    }
}

/// 读取系统剪贴板中的图片（RGBA）；没有图片或剪贴板不可用时返回 `None`。
pub fn clipboard_rgba() -> Option<image::RgbaImage> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    let image = clipboard.get_image().ok()?;
    image::RgbaImage::from_raw(
        u32::try_from(image.width).ok()?,
        u32::try_from(image.height).ok()?,
        image.bytes.into_owned(),
    )
}

/// 把 RGBA 缓冲编码为 PNG 字节（供只接收文件字节的工具复用剪贴板图片）。
pub fn rgba_to_png(rgba: &image::RgbaImage) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    image::DynamicImage::ImageRgba8(rgba.clone())
        .write_to(
            &mut std::io::Cursor::new(&mut bytes),
            image::ImageFormat::Png,
        )
        .ok()?;
    Some(bytes)
}

/// 双向居中的空态提示（承载容器必须带 `min_h_0 + flex_1`）。
pub fn empty_hint(text: &'static str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_1()
        .min_h_0()
        .items_center()
        .justify_center()
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.muted_foreground)
        // 长提示限定宽度并换行，避免溢出面板边界。
        .child(
            div()
                .w_full()
                .max_w(px(520.))
                .px(px(24.))
                .text_center()
                .child(text),
        )
        .into_any_element()
}

/// 带图标的双向居中空态（对齐 Tauri 空态：32px 图标 + 12px 提示）。
pub fn empty_state(icon: &'static str, text: &'static str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_1()
        .min_h_0()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .child(
            gpui::component::Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(32.))
                .text_color(theme.muted_foreground),
        )
        .child(
            div()
                .max_w(px(520.))
                .px(px(24.))
                .text_center()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(text),
        )
        .into_any_element()
}

/// 面板标题栏内的文字 / 图标动作按钮（对齐 Tauri 的 HeaderAction：26px 高、
/// 12px 文字、明文按钮，非实心主按钮）。
pub fn header_action(
    id: &'static str,
    label: impl Into<gpui::SharedString>,
    icon: Option<&'static str>,
    cx: &App,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let hover_bg = theme.accent;
    let press_bg = theme.secondary_active;
    let label = label.into();

    div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label.clone())
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(26.))
        .rounded(px(6.))
        .px(px(6.))
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(muted)
        .cursor_pointer()
        // 仅底色变化：hover 原地填充，不重绘整个 ToolView（工具栏有多处动作）。
        .hover(move |style| style.bg(hover_bg))
        .active(move |style| style.bg(press_bg))
        .children(icon.map(|name| {
            Icon::empty()
                .path(crate::ui::icon_path(name))
                .size(px(14.))
                .text_color(muted)
        }))
        .child(label)
        .on_click(on_click)
        .test_support()
        .into_any_element()
}

/// 带禁用态的标题栏动作：禁用时半透明且不响应点击。
pub fn header_action_disabled(
    id: &'static str,
    label: impl Into<gpui::SharedString>,
    icon: Option<&'static str>,
    disabled: bool,
    cx: &App,
    on_click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    let muted = theme.muted_foreground;
    let hover_bg = theme.accent;
    let press_bg = theme.secondary_active;
    let label = label.into();

    let mut action = div()
        .id(id)
        .role(gpui::Role::Button)
        .aria_label(label.clone())
        .test_support()
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(26.))
        .rounded(px(6.))
        .px(px(6.))
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(muted)
        .children(icon.map(|name| {
            Icon::empty()
                .path(crate::ui::icon_path(name))
                .size(px(14.))
                .text_color(muted)
        }))
        .child(label);

    if disabled {
        action = action.opacity(0.5);
    } else {
        action = action
            .cursor_pointer()
            .hover(move |style| style.bg(hover_bg))
            .active(move |style| style.bg(press_bg))
            .on_click(on_click);
    }

    action.into_any_element()
}

/// 「发送到」目标清单（与 Tauri `send-to-menu.tsx` 一致；文本比较单列两侧）。
const SEND_TARGETS: [&str; 5] = [
    crate::catalog::DEFAULT_TOOL_ID,
    "json_formatter",
    "base64_codec",
    "hash_calculator",
    "json_minifier",
];

/// 输出区「发送到…」菜单：把当前输出作为另一工具的输入。
///
/// 目标清单与 Tauri `send-to-menu.tsx` 一致（文本编辑器 / JSON 格式化器 /
/// Base64 / 哈希 / 文本处理器 / 文本比较两侧）；工具视图不持有 shell，
/// 通过 [`SendToTool`] action 冒泡到根节点执行切换与预填。
pub fn send_to_menu(
    id: &'static str,
    text: &str,
    current_tool_id: &'static str,
    _cx: &App,
) -> Option<AnyElement> {
    if text.is_empty() {
        return None;
    }
    let lang = i18n::current();
    let menu_text = text.to_string();

    let trigger = Button::new(id)
        .small()
        .ghost()
        .text_size(gpui::rems(12.0 / 15.0))
        .icon(
            Icon::empty()
                .path(crate::ui::icon_path("forward"))
                .size(px(14.)),
        )
        .label(i18n::t(lang, "chrome.send_to.send_to"))
        .tooltip(i18n::t(lang, "chrome.send_to.send_aria"))
        .dropdown_menu(move |mut menu, _window, _cx| {
            let name = |tool_id: &str| {
                catalog::find(tool_id).map_or_else(
                    || tool_id.to_string(),
                    |entry| catalog::name(entry, lang).to_string(),
                )
            };
            for target in SEND_TARGETS {
                if target == current_tool_id {
                    continue;
                }
                let label = name(target);
                let text = menu_text.clone();
                menu = menu.item(PopupMenuItem::new(label).on_click(move |_, window, cx| {
                    window.dispatch_action(
                        Box::new(SendToTool {
                            tool_id: target.into(),
                            text: text.clone().into(),
                            side: 0,
                        }),
                        cx,
                    );
                }));
            }
            if current_tool_id != "text_compare" {
                let compare = name("text_compare");
                let sides = [
                    ("original", i18n::t(lang, "chrome.send_to.side_original")),
                    ("modified", i18n::t(lang, "chrome.send_to.side_modified")),
                ];
                for (index, (_, side_label)) in sides.into_iter().enumerate() {
                    let text = menu_text.clone();
                    let item_label = format!("{compare} · {side_label}");
                    menu = menu.item(PopupMenuItem::new(item_label).on_click(
                        move |_, window, cx| {
                            window.dispatch_action(
                                Box::new(SendToTool {
                                    tool_id: "text_compare".into(),
                                    text: text.clone().into(),
                                    side: u8::from(index == 0),
                                }),
                                cx,
                            );
                        },
                    ));
                }
            }
            menu
        })
        .on_open_change(|open, _window, cx| crate::ui::dropdown_menu_open_changed(*open, cx));

    Some(trigger.into_any_element())
}

/// 面板标题栏（26px），与证书解码器等结果面板同构。
pub fn pane_header(
    title: String,
    actions: Vec<AnyElement>,
    border: Hsla,
    background: Hsla,
) -> AnyElement {
    div()
        .flex_shrink_0()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(px(8.))
        // 标准字号下保持 26px 单行；字号档位放大 + 窄窗口时动作换行，不把标题挤没。
        .min_h(px(26.))
        .px(px(8.))
        .border_b_1()
        .border_color(border)
        .bg(background)
        .child(
            div()
                .min_w(px(32.))
                .flex_1()
                .truncate()
                .pl(px(4.))
                .text_size(gpui::rems(12.0 / 15.0))
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(title),
        )
        .children(actions)
        .into_any_element()
}

/// 与 [`drop_paths`] 等价，但把拖入的一批路径整体交给回调（批量入口使用）。
pub fn drop_paths_all(
    cx: &Context<ToolView>,
    on_paths: impl Fn(&mut ToolView, Vec<std::path::PathBuf>, &mut gpui::Window, &mut Context<ToolView>)
    + 'static,
) -> impl Fn(&gpui::ExternalPaths, &mut gpui::Window, &mut gpui::App) + 'static {
    let entity = cx.entity();
    move |paths, window, cx| {
        let paths = paths.paths().to_vec();
        if paths.is_empty() {
            return;
        }
        entity.update(cx, |this, cx| {
            on_paths(this, paths, window, cx);
            cx.notify();
        });
    }
}

/// 按文件扩展名选语法高亮语言名（与文本编辑器语言表的 highlight 字段一致）。
pub fn highlight_for_path(path: &std::path::Path) -> &'static str {
    let ext = path
        .extension()
        .map(|ext| ext.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match ext.as_str() {
        "json" | "jsonc" | "json5" => "json",
        "yaml" | "yml" => "yaml",
        "toml" => "toml",
        "xml" | "svg" | "xsd" | "xsl" => "xml",
        "html" | "htm" => "html",
        "css" | "scss" | "less" => "css",
        "js" | "jsx" | "mjs" | "cjs" => "js",
        "ts" | "tsx" | "mts" | "cts" => "ts",
        "md" | "markdown" => "md",
        "rs" => "rust",
        "py" | "pyw" => "py",
        "sql" => "sql",
        "sh" | "bash" | "zsh" => "sh",
        "diff" | "patch" => "diff",
        "ini" | "conf" | "cfg" | "properties" => "ini",
        _ => "text",
    }
}

/// 窗口视口尺寸（GPUI `viewport_size` 已是逻辑像素，与布局 `px` 同单位）。
pub fn viewport_size(window: &gpui::Window) -> (f32, f32) {
    let size = window.viewport_size();
    (size.width.as_f32(), size.height.as_f32())
}

#[cfg(test)]
mod tests {
    use super::{clamp_editor_font_size, editor_find_labels, text_metrics};
    use crate::i18n::Lang;

    #[test]
    fn editor_font_size_clamps_corrupt_config_values() {
        assert_eq!(clamp_editor_font_size(0), 8);
        assert_eq!(clamp_editor_font_size(7), 8);
        assert_eq!(clamp_editor_font_size(13), 13);
        assert_eq!(clamp_editor_font_size(48), 48);
        assert_eq!(clamp_editor_font_size(100), 48);
    }

    #[test]
    fn text_metrics_reports_chars_and_crlf_without_stale_cache() {
        let long_crlf: gpui::SharedString = "hello\r\nworld".repeat(10).into();
        let (chars, crlf) = text_metrics(&long_crlf);
        assert_eq!(chars, long_crlf.chars().count());
        assert!(crlf);
        assert_eq!(text_metrics(&long_crlf), (chars, crlf));

        let long_lf: gpui::SharedString = "hello\nworld!!".repeat(10).into();
        let (chars_lf, crlf_lf) = text_metrics(&long_lf);
        assert_eq!(chars_lf, long_lf.chars().count());
        assert!(!crlf_lf);
        assert_ne!(chars, chars_lf);
    }

    #[test]
    #[ignore = "perf probe: 手动运行记录前后耗时"]
    fn text_metrics_cache_probe() {
        let text: gpui::SharedString = "hello world\n\n你好世界。再见！".repeat(60_000).into();
        let calls = 100;
        let start = std::time::Instant::now();
        for _ in 0..calls {
            std::hint::black_box(super::text_metrics(&text));
        }
        let cached = start.elapsed();
        let start = std::time::Instant::now();
        for _ in 0..calls {
            std::hint::black_box((text.chars().count(), text.contains("\r\n")));
        }
        let scanned = start.elapsed();
        eprintln!("text_metrics_cache_probe: {calls} calls cached={cached:?} scan={scanned:?}");
        assert!(cached <= scanned);
    }

    #[test]
    fn editor_find_labels_follow_language() {
        let zh = editor_find_labels(Lang::ZhCn);
        assert_eq!(zh.search.as_ref(), "查找");
        assert_eq!(zh.replace.as_ref(), "替换");
        assert_eq!(zh.no_results.as_ref(), "无匹配");
        assert_eq!(zh.match_count.as_ref(), "{current} / {total}");

        let en = editor_find_labels(Lang::EnUs);
        assert_eq!(en.search.as_ref(), "Find");
        assert_eq!(en.replace.as_ref(), "Replace");
        assert_eq!(en.no_results.as_ref(), "No matches");
        assert_eq!(en.match_count.as_ref(), "{current} of {total}");
    }
}
