//! 工具配置栏标准件（`ConfigSection` / `ConfigRow`）。
//!
//! 与仓库前端约定一致：左侧 96px caption 微标签列，右侧控件列占满并允许
//! 换行；行级说明通过 caption 的原生 title 浮层展示（M2 的全局限定浮层）。

use gpui::component::ActiveTheme;
use gpui::{
    AnyElement, App, Context, Hsla, InteractiveElement, IntoElement, ParentElement, Styled, div, px,
};

use crate::ui::tools::ToolView;

/// 配置区容器：顶部一行「配置」+ 右侧说明，下面是若干 `config_row`。
pub fn config_section(
    header_hint: &'static str,
    rows: Vec<AnyElement>,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    let mut container = div()
        .id("tool-config-section")
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap(px(6.))
        .mx(px(12.))
        .mt(px(12.))
        .mb(px(6.))
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover);

    let mut header = div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(24.))
        .text_size(px(11.))
        .text_color(theme.muted_foreground)
        .child("配置");
    if !header_hint.is_empty() {
        header = header.child(header_hint);
    }
    container = container.child(header);

    container.children(rows)
}

/// 单行配置：caption（96px）+ 控件列。
pub fn config_row(
    caption: &'static str,
    caption_hint: Option<&'static str>,
    control: AnyElement,
    cx: &App,
) -> AnyElement {
    let theme = cx.theme();
    let caption_color = theme.muted_foreground;
    // captionHint 在 M2 接入全局 title 浮层；M3 先只渲染 caption，避免挤压控件列。
    let _ = caption_hint;
    let label = div()
        .w(px(96.))
        .flex_shrink_0()
        .h(px(20.))
        .text_size(px(11.))
        .text_color(caption_color)
        .child(caption);

    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_x(px(12.))
        .gap_y(px(6.))
        .child(label)
        .child(
            div()
                .flex_1()
                .min_w(px(120.))
                .flex()
                .items_center()
                .gap(px(6.))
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
        .text_size(px(11.))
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

/// 编辑器状态栏：字符 / 行数 / 缩进 / EOL。
pub fn editor_status(text: &str, tab_size: usize, eol: &str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let chars = text.chars().count();
    let lines = if text.is_empty() {
        1
    } else {
        text.lines().count().max(1)
    };
    div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_end()
        .gap(px(10.))
        .h(px(22.))
        .px(px(8.))
        .border_t_1()
        .border_color(theme.border)
        .text_size(px(10.))
        .text_color(theme.muted_foreground)
        .child(format!("{chars} 字符"))
        .child(format!("{lines} 行"))
        .child(format!("空格:{tab_size}"))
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
) -> AnyElement {
    let half = ((viewport_width - 300.) / 2.).max(180.);
    gpui::component::h_resizable(id)
        .child(
            gpui::component::resizable_panel()
                .size(px(half))
                .child(left),
        )
        .child(
            gpui::component::resizable_panel()
                .size(px(half))
                .child(right),
        )
        .into_any_element()
}

/// 把 OS 拖放的文件路径转成工具事件。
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
        .text_size(px(12.))
        .text_color(theme.muted_foreground)
        .child(text)
        .into_any_element()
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
        .items_center()
        .justify_between()
        .gap(px(8.))
        .h(px(26.))
        .px(px(8.))
        .border_b_1()
        .border_color(border)
        .bg(background)
        .child(
            div()
                .min_w_0()
                .flex_1()
                .truncate()
                .text_size(px(11.))
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(title),
        )
        .children(actions)
        .into_any_element()
}
