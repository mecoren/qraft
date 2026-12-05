//! 图片转换（GPUI 视图）：解码 → 缩放 → 重编码 → 预览 / 保存。
//!
//! 转换逻辑全部在本地完成（`image` crate），不经后端 IPC：图片是二进制，
//! 塞进 JSON 既无必要也会放大体积。预览把 RGBA 像素交换成 BGRA 后交给
//! GPUI 的 `img` 元素；GPUI 的内部解码路径同样以 BGRA 交给渲染器。
//!
//! `image` 的 WebP 编码器只有无损实现，质量参数只对 JPEG 生效（WebP 回落
//! 到默认无损编码）。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]


use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectState};
use gpui::component::{ActiveTheme, Disableable, IndexPath, Sizable};
use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, Styled, StyledImage, Window, div, img, px,
};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{DynamicImage, ImageFormat, RgbaImage};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 目标格式下拉项；显示名同时作为保存扩展名映射的输入。
const TARGET_FORMATS: [&str; 6] = ["PNG", "JPEG", "WebP", "BMP", "GIF", "TIFF"];
/// JPEG 质量档位（范围 1~100，避免自由输入造成的无效编码）。
const QUALITY_OPTIONS: [&str; 5] = ["60", "75", "85", "92", "100"];
/// 打开文件对话框接受的图片扩展名。
const IMAGE_EXTENSIONS: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"];
/// 单边像素上限，避免手输尺寸触发超大分配。
const MAX_DIMENSION: u32 = 20_000;

/// 目标格式（与 `image::ImageFormat` 解耦，便于映射扩展名与标签）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TargetFormat {
    Png,
    Jpeg,
    Webp,
    Bmp,
    Gif,
    Tiff,
}

impl TargetFormat {
    fn from_label(label: &str) -> Self {
        match label.to_ascii_lowercase().as_str() {
            "jpeg" | "jpg" => Self::Jpeg,
            "webp" => Self::Webp,
            "bmp" => Self::Bmp,
            "gif" => Self::Gif,
            "tiff" | "tif" => Self::Tiff,
            _ => Self::Png,
        }
    }

    const fn image_format(self) -> ImageFormat {
        match self {
            Self::Png => ImageFormat::Png,
            Self::Jpeg => ImageFormat::Jpeg,
            Self::Webp => ImageFormat::WebP,
            Self::Bmp => ImageFormat::Bmp,
            Self::Gif => ImageFormat::Gif,
            Self::Tiff => ImageFormat::Tiff,
        }
    }

    const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
            Self::Webp => "webp",
            Self::Bmp => "bmp",
            Self::Gif => "gif",
            Self::Tiff => "tiff",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Jpeg => "JPEG",
            Self::Webp => "WebP",
            Self::Bmp => "BMP",
            Self::Gif => "GIF",
            Self::Tiff => "TIFF",
        }
    }

    const fn supports_quality(self) -> bool {
        matches!(self, Self::Jpeg | Self::Webp)
    }
}

/// 解码后的源图：保留 RGBA 缓冲，参数变化时无需重新读盘解码。
struct SourceImage {
    name: String,
    bytes_len: usize,
    rgba: RgbaImage,
    format: Option<ImageFormat>,
    preview: Arc<gpui::RenderImage>,
}

/// 一次转换产物（字节 + 预览）。
struct ConvertedImage {
    bytes: Vec<u8>,
    width: u32,
    height: u32,
    format: TargetFormat,
    preview: Arc<gpui::RenderImage>,
}

/// 图片转换工具视图。
pub struct ImageConverterView {
    format: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    quality: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    width: gpui::Entity<InputState>,
    height: gpui::Entity<InputState>,
    source: Option<SourceImage>,
    output: Option<ConvertedImage>,
    error: Option<String>,
    status: Option<String>,
}

impl ImageConverterView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let format = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(TARGET_FORMATS.to_vec()),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let quality = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(QUALITY_OPTIONS.to_vec()),
                Some(IndexPath::default().row(3)),
                window,
                cx,
            )
        });
        let width = cx.new(|cx| InputState::new(window, cx).placeholder("W"));
        let height = cx.new(|cx| InputState::new(window, cx).placeholder("H"));

        let mut view = Self {
            format,
            quality,
            width,
            height,
            source: None,
            output: None,
            error: None,
            status: None,
        };
        if std::env::var("QRAFT_GPUI_PASTE_IMAGE").is_ok() {
            view.load_clipboard(lang, cx);
        }
        view
    }

    fn selected_format(&self, cx: &App) -> TargetFormat {
        TargetFormat::from_label(
            self.format
                .read(cx)
                .selected_value()
                .copied()
                .unwrap_or("PNG"),
        )
    }

    fn quality_value(&self, cx: &App) -> u8 {
        self.quality
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or("92")
            .parse::<u8>()
            .unwrap_or(92)
            .clamp(1, 100)
    }

    /// 读取宽 / 高输入；空、非法或 0 均视为「保持原值」。
    fn requested_dimensions(&self, cx: &App) -> (u32, u32) {
        let parse = |state: &gpui::Entity<InputState>| {
            state
                .read(cx)
                .value()
                .trim()
                .parse::<u32>()
                .unwrap_or(0)
                .min(MAX_DIMENSION)
        };
        (parse(&self.width), parse(&self.height))
    }

    /// 打开文件并按当前参数生成首轮预览。
    fn pick_file(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                i18n::t(lang, "tools.image_converter.only_image_files"),
                &IMAGE_EXTENSIONS,
            )
            .pick_file();
        let Some(path) = picked else {
            return;
        };
        self.load_path(&path, lang, cx);
    }

    /// 从指定路径载入图片（拖放与文件对话框共用）。
    pub fn load_path(&mut self, path: &std::path::Path, lang: Lang, cx: &mut Context<ToolView>) {
        let name = file_name(path);
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.error = Some(format!(
                    "{}: {error}",
                    i18n::t(lang, "tools.image_converter.error_image_load")
                ));
                cx.notify();
                return;
            }
        };
        match decode_source(&bytes) {
            Ok(decoded) => {
                self.source = Some(SourceImage {
                    name,
                    bytes_len: bytes.len(),
                    preview: render_preview(&decoded.rgba),
                    rgba: decoded.rgba,
                    format: decoded.format,
                });
                self.output = None;
                self.error = None;
                self.status = None;
                self.convert(lang, cx);
            }
            Err(message) => {
                self.source = None;
                self.output = None;
                self.error = Some(format!(
                    "{}: {message}",
                    i18n::t(lang, "tools.image_converter.error_decode")
                ));
                cx.notify();
            }
        }
    }

    /// 从剪贴板载入图片（图片转换器支持任意常见位图）。
    pub fn load_clipboard(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        let Some(rgba) = config::clipboard_rgba() else {
            self.error = Some(i18n::t(lang, "tools.image_converter.error_image_load").to_string());
            cx.notify();
            return;
        };
        self.source = Some(SourceImage {
            name: "clipboard.png".to_string(),
            bytes_len: rgba.as_raw().len(),
            preview: render_preview(&rgba),
            rgba,
            format: Some(image::ImageFormat::Png),
        });
        self.output = None;
        self.error = None;
        self.status = None;
        self.convert(lang, cx);
    }

    /// 按当前格式 / 质量 / 尺寸重新编码并刷新右侧预览。
    fn convert(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        let Some(source) = self.source.as_ref() else {
            return;
        };
        let (requested_w, requested_h) = self.requested_dimensions(cx);
        let (w, h) = target_dimensions(
            source.rgba.width(),
            source.rgba.height(),
            requested_w,
            requested_h,
        );
        let rgba = resize_to(&source.rgba, w, h);
        let format = self.selected_format(cx);
        self.status = None;
        match encode_image(&rgba, format, self.quality_value(cx)) {
            Ok(bytes) => {
                self.output = Some(ConvertedImage {
                    bytes,
                    width: w,
                    height: h,
                    format,
                    preview: render_preview(&rgba),
                });
                self.error = None;
                self.status = None;
            }
            Err(message) => {
                self.output = None;
                self.error = Some(format!(
                    "{}: {message}",
                    i18n::t(lang, "tools.image_converter.error_convert_unsupported")
                ));
            }
        }
        cx.notify();
    }

    /// 先按当前参数重转，再把产物保存到用户选择的路径。
    fn save(&mut self, lang: Lang, cx: &mut Context<ToolView>) {
        self.convert(lang, cx);
        let Some(output) = self.output.take() else {
            return;
        };
        let stem = self
            .source
            .as_ref()
            .and_then(|source| Path::new(&source.name).file_stem())
            .map_or_else(
                || "converted".to_string(),
                |stem| stem.to_string_lossy().into_owned(),
            );
        let default_name = format!("{stem}.{}", output.format.extension());
        let picked = rfd::FileDialog::new()
            .set_file_name(&default_name)
            .add_filter(output.format.label(), &[output.format.extension()])
            .save_file();
        let Some(path) = picked else {
            self.output = Some(output);
            return;
        };
        match std::fs::write(&path, &output.bytes) {
            Ok(()) => {
                self.status = Some(i18n::t_with(
                    lang,
                    "tools.image_converter.exported_with_size",
                    &[
                        ("format", output.format.label()),
                        ("size", &format_bytes(output.bytes.len())),
                    ],
                ));
                self.error = None;
            }
            Err(error) => {
                self.error = Some(format!(
                    "{}: {error}",
                    i18n::t(lang, "tools.image_converter.error_convert_unsupported")
                ));
            }
        }
        self.output = Some(output);
        cx.notify();
    }

    fn clear(&mut self, cx: &mut Context<ToolView>) {
        self.source = None;
        self.output = None;
        self.error = None;
        self.status = None;
        cx.notify();
    }

    fn copy_size(&self, cx: &mut Context<ToolView>) {
        let Some(output) = self.output.as_ref() else {
            return;
        };
        let value = format!(
            "{}×{} · {}",
            output.width,
            output.height,
            format_bytes(output.bytes.len())
        );
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(value));
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let selected = self.selected_format(cx);

        let mut rows = vec![config::config_row(
            i18n::t(lang, "tools.image_converter.caption_format"),
            None,
            Select::new(&self.format)
                .small()
                .w(px(120.))
                .into_any_element(),
            cx,
        )];

        if selected.supports_quality() {
            rows.push(config::config_row(
                i18n::t(lang, "tools.image_converter.label_quality"),
                Some(i18n::t(lang, "tools.image_converter.hint_quality")),
                Select::new(&self.quality)
                    .small()
                    .w(px(96.))
                    .into_any_element(),
                cx,
            ));
        }

        let dimensions = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(Input::new(&self.width).small().w(px(96.)))
            .child(
                div()
                    .text_size(px(11.))
                    .text_color(theme.muted_foreground)
                    .child("×"),
            )
            .child(Input::new(&self.height).small().w(px(96.)));
        rows.push(config::config_row(
            i18n::t(lang, "tools.image_converter.label_exact_width"),
            Some(i18n::t(lang, "tools.image_converter.hint_exact_width")),
            dimensions.into_any_element(),
            cx,
        ));

        let file_actions = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                Button::new("image-converter-pick")
                    .small()
                    .primary()
                    .label(i18n::t(lang, "tools.image_converter.choose_image"))
                    .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.image_converter_mut() {
                            view.pick_file(lang, cx);
                        }
                    })),
            )
            .child(
                Button::new("image-converter-paste")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "chrome.paste_image"))
                    .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.image_converter_mut() {
                            view.load_clipboard(lang, cx);
                        }
                    })),
            )
            .child(
                Button::new("image-converter-clear")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "tools.image_converter.clear"))
                    .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.image_converter_mut() {
                            view.clear(cx);
                        }
                    })),
            );
        rows.push(config::config_row(
            i18n::t(lang, "tools.image_converter.section_image"),
            Some(i18n::t(lang, "tools.image_converter.only_image_files")),
            file_actions.into_any_element(),
            cx,
        ));

        let left_body = self.source.as_ref().map_or_else(
            || config::empty_hint(i18n::t(lang, "tools.image_converter.dropzone_hint"), cx),
            |source| {
                let format_label = source
                    .format
                    .and_then(|format| format.extensions_str().first().copied())
                    .map_or_else(|| "?".to_string(), str::to_uppercase);
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(preview_area(&source.preview))
                    .child(info_bar(
                        format!(
                            "{} · {}×{} · {} · {}",
                            source.name,
                            source.rgba.width(),
                            source.rgba.height(),
                            format_bytes(source.bytes_len),
                            format_label
                        ),
                        cx,
                    ))
                    .into_any_element()
            },
        );
        let left_pane = config::text_pane(
            i18n::t(lang, "tools.image_converter.section_image").to_string(),
            Vec::new(),
            left_body,
            cx,
        );

        let actions = vec![
            Button::new("image-converter-preview")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.image_converter.output_preview"))
                .disabled(self.source.is_none())
                .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.image_converter_mut() {
                        view.convert(lang, cx);
                    }
                }))
                .into_any_element(),
            Button::new("image-converter-save")
                .small()
                .primary()
                .label(i18n::t(lang, "tools.image_converter.convert_export"))
                .disabled(self.source.is_none())
                .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.image_converter_mut() {
                        view.save(lang, cx);
                    }
                }))
                .into_any_element(),
            Button::new("image-converter-copy")
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .disabled(self.output.is_none())
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.image_converter_mut() {
                        view.copy_size(cx);
                    }
                }))
                .into_any_element(),
        ];

        let mut right_body = div().flex().flex_col().flex_1().min_h_0().w_full();
        if let Some(error) = self.error.as_ref() {
            right_body = right_body.child(config::error_banner(error, cx));
        }
        if let Some(output) = self.output.as_ref() {
            right_body = right_body
                .child(preview_area(&output.preview))
                .child(info_bar(
                    format!(
                        "{} · {}×{} · {}",
                        output.format.label(),
                        output.width,
                        output.height,
                        format_bytes(output.bytes.len())
                    ),
                    cx,
                ));
        } else if self.error.is_none() {
            right_body = right_body.child(config::empty_hint(
                i18n::t(lang, "tools.image_converter.output_preview"),
                cx,
            ));
        }
        if let Some(status) = self.status.as_ref() {
            right_body = right_body.child(info_bar(status.clone(), cx));
        }
        let right_pane = config::text_pane(
            i18n::t(lang, "tools.image_converter.output_preview").to_string(),
            actions,
            right_body.into_any_element(),
            cx,
        );

        let split = config::split_half(
            "image-converter-split",
            window.viewport_size().width.as_f32(),
            left_pane,
            right_pane,
        );

        div()
            .id("image-converter")
            .on_drop(config::drop_paths(cx, move |this, path, _window, cx| {
                if let Some(view) = this.image_converter_mut() {
                    view.load_path(&path, lang, cx);
                }
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.image_converter.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

/// 解码结果：RGBA 缓冲 + 嗅探出的原始格式。
struct DecodedSource {
    rgba: RgbaImage,
    format: Option<ImageFormat>,
}

/// 按魔数嗅探格式并解码为 RGBA8。
fn decode_source(bytes: &[u8]) -> Result<DecodedSource, String> {
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    let format = reader.format();
    let decoded = reader.decode().map_err(|error| error.to_string())?;
    Ok(DecodedSource {
        rgba: decoded.to_rgba8(),
        format,
    })
}

/// 计算输出尺寸：宽 / 高任一为 0 时按纵横比补齐，两者都为 0 保持原尺寸。
fn target_dimensions(width: u32, height: u32, requested_w: u32, requested_h: u32) -> (u32, u32) {
    if width == 0 || height == 0 {
        return (width.max(1), height.max(1));
    }
    let scale = |value: u32, base: u32, other: u32| {
        let scaled = u64::from(value) * u64::from(other) / u64::from(base);
        u32::try_from(scaled.max(1)).unwrap_or(u32::MAX)
    };
    match (requested_w, requested_h) {
        (0, 0) => (width, height),
        (w, 0) => (w.max(1), scale(w.max(1), width, height)),
        (0, h) => (scale(h.max(1), height, width), h.max(1)),
        (w, h) => (w.max(1), h.max(1)),
    }
}

/// 尺寸变化才重采样，避免无谓的 Lanczos 开销。
fn resize_to(rgba: &RgbaImage, width: u32, height: u32) -> RgbaImage {
    if rgba.width() == width && rgba.height() == height {
        return rgba.clone();
    }
    image::imageops::resize(rgba, width, height, FilterType::Lanczos3)
}

/// 按目标格式编码；JPEG 走质量参数，WebP 回落为无损。
fn encode_image(rgba: &RgbaImage, format: TargetFormat, quality: u8) -> Result<Vec<u8>, String> {
    let mut cursor = Cursor::new(Vec::new());
    let dynamic = DynamicImage::ImageRgba8(rgba.clone());
    match format {
        TargetFormat::Jpeg => {
            let mut encoder = JpegEncoder::new_with_quality(&mut cursor, quality.clamp(1, 100));
            encoder
                .encode_image(&dynamic)
                .map_err(|error| error.to_string())?;
        }
        TargetFormat::Webp => {
            // image 的 WebP 编码器仅支持无损输出，quality 在此不生效。
            dynamic
                .write_to(&mut cursor, ImageFormat::WebP)
                .map_err(|error| error.to_string())?;
        }
        other => dynamic
            .write_to(&mut cursor, other.image_format())
            .map_err(|error| error.to_string())?,
    }
    Ok(cursor.into_inner())
}

/// GPUI 的 `RenderImage` 采样 BGRA；把 `image` 的 RGBA 交换 R/B 后交给渲染器。
fn render_preview(rgba: &RgbaImage) -> Arc<gpui::RenderImage> {
    let mut buffer = rgba.clone();
    for pixel in buffer.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Arc::new(gpui::RenderImage::new(vec![image::Frame::new(buffer)]))
}

/// 预览区：撑满面板并按 Contain 缩放。
fn preview_area(preview: &Arc<gpui::RenderImage>) -> AnyElement {
    div()
        .flex_1()
        .min_h_0()
        .w_full()
        .p(px(12.))
        .flex()
        .items_center()
        .justify_center()
        .child(
            img(preview.clone())
                .max_w_full()
                .max_h_full()
                .object_fit(ObjectFit::Contain),
        )
        .into_any_element()
}

/// 底部信息条（尺寸 / 体积等只读状态）。
fn info_bar(text: String, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex_shrink_0()
        .w_full()
        .border_t_1()
        .border_color(theme.border)
        .px(px(8.))
        .py(px(4.))
        .truncate()
        .text_size(px(11.))
        .text_color(theme.muted_foreground)
        .child(text)
        .into_any_element()
}

/// 体积展示（保留一位小数）。
#[allow(clippy::cast_precision_loss)] // 展示用途，无需精确到字节
fn format_bytes(bytes: usize) -> String {
    let bytes = bytes as f64;
    if bytes < 1024.0 {
        format!("{bytes:.0} B")
    } else if bytes < 1024.0 * 1024.0 {
        format!("{:.1} KB", bytes / 1024.0)
    } else if bytes < 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} MB", bytes / (1024.0 * 1024.0))
    } else {
        format!("{:.2} GB", bytes / (1024.0 * 1024.0 * 1024.0))
    }
}

/// 取文件名；异常路径回落到占位名。
fn file_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || "image".to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
}

#[cfg(test)]
#[allow(clippy::cast_possible_truncation)]
mod tests {
    use super::*;

    fn sample_png(width: u32, height: u32) -> Vec<u8> {
        let image = RgbaImage::from_fn(width, height, |x, y| {
            image::Rgba([(x * 8) as u8, (y * 8) as u8, 128, 255])
        });
        let mut cursor = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(image)
            .write_to(&mut cursor, ImageFormat::Png)
            .expect("encode sample png");
        cursor.into_inner()
    }

    #[test]
    fn decodes_png_and_encodes_jpeg() {
        let png = sample_png(8, 4);
        let source = decode_source(&png).expect("decode png");
        assert_eq!(source.rgba.dimensions(), (8, 4));

        let jpeg = encode_image(&source.rgba, TargetFormat::Jpeg, 90).expect("encode jpeg");
        assert_eq!(&jpeg[..3], &[0xFF, 0xD8, 0xFF]);
        assert_eq!(&jpeg[jpeg.len() - 2..], &[0xFF, 0xD9]);
    }

    #[test]
    fn resize_keeps_aspect_when_one_dimension_is_zero() {
        assert_eq!(target_dimensions(400, 200, 100, 0), (100, 50));
        assert_eq!(target_dimensions(400, 200, 0, 50), (100, 50));
        assert_eq!(target_dimensions(400, 200, 0, 0), (400, 200));
        assert_eq!(target_dimensions(400, 200, 300, 300), (300, 300));

        let source = decode_source(&sample_png(40, 20)).expect("decode png");
        let resized = resize_to(&source.rgba, 100, 50);
        assert_eq!(resized.dimensions(), (100, 50));
    }

    #[test]
    fn invalid_file_is_error() {
        assert!(decode_source(b"definitely not an image").is_err());
    }

    #[test]
    fn png_round_trip_keeps_dimensions() {
        let png = sample_png(16, 8);
        let source = decode_source(&png).expect("decode png");
        let encoded = encode_image(&source.rgba, TargetFormat::Png, 92).expect("encode png");
        let decoded = decode_source(&encoded).expect("decode re-encoded png");
        assert_eq!(decoded.rgba.dimensions(), (16, 8));
    }
}
