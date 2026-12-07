//! 图片元数据（GPUI 视图）：选择图片 → 左预览 / 右元数据。
//!
//! 解码与预览全部在本地完成（`image` crate），不经后端 IPC：图片是二进制，
//! 塞进 JSON 既无必要也会放大体积。元数据取解码结果（格式 / 尺寸 / 通道）
//! 与 PNG IHDR 头（位深 / 颜色类型 / 交错），EXIF 暂不解析、对应行直接省略。
//! 预览把 RGBA 像素交换成 BGRA 后交给 GPUI 的 `img` 元素（与图片转换器同口径）。

// 视图分支用 `if let/else` 表达「错误 → 正常」两态更直观，
// `map_or_else` 会把两侧都强制闭包化。
#![allow(clippy::option_if_let_else)]


use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::{ActiveTheme, Disableable, Sizable};
use gpui::{
    AnyElement, App, Context, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, StatefulInteractiveElement, Styled, StyledImage, Window, div, img, px,
};
use image::{ColorType, ImageFormat, RgbaImage};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 打开文件对话框接受的图片扩展名。
const IMAGE_EXTENSIONS: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"];

/// 一次解码出的元数据 + 预览缓冲。
struct LoadedImage {
    name: String,
    bytes_len: usize,
    format: Option<ImageFormat>,
    width: u32,
    height: u32,
    color_info: Option<String>,
    bit_depth: Option<u32>,
    preview: Arc<gpui::RenderImage>,
}

/// 图片元数据工具视图。
pub struct ImageMetadataView {
    lang: Lang,
    file: Option<LoadedImage>,
    error: Option<String>,
}

impl ImageMetadataView {
    pub const fn new(lang: Lang, _window: &mut Window, _cx: &mut Context<ToolView>) -> Self {
        Self {
            lang,
            file: None,
            error: None,
        }
    }

    /// 选择图片并解析；解码失败时清空旧的预览与元数据。
    fn pick_file(&mut self, cx: &mut Context<ToolView>) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                i18n::t(self.lang, "tools.image_metadata.open_file"),
                &IMAGE_EXTENSIONS,
            )
            .pick_file();
        let Some(path) = picked else {
            return;
        };
        self.load_path(&path, cx);
    }

    /// 从指定路径读取图片（拖放与文件对话框共用）。
    pub fn load_path(&mut self, path: &std::path::Path, cx: &mut Context<ToolView>) {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                self.file = None;
                self.error = Some(error_text(self.lang, &error.to_string()));
                cx.notify();
                return;
            }
        };
        match inspect_image(&bytes) {
            Ok(report) => {
                self.file = Some(LoadedImage {
                    name: file_name(path),
                    bytes_len: bytes.len(),
                    format: report.format,
                    width: report.width,
                    height: report.height,
                    color_info: report.color_info,
                    bit_depth: report.bit_depth,
                    preview: render_preview(&report.rgba),
                });
                self.error = None;
            }
            Err(message) => {
                self.file = None;
                self.error = Some(error_text(self.lang, &message));
            }
        }
        cx.notify();
    }

    /// 从剪贴板载入图片（编码为 PNG 后复用解析路径）。
    pub fn load_clipboard(&mut self, cx: &mut Context<ToolView>) {
        let Some(rgba) = config::clipboard_rgba() else {
            self.error = Some(error_text(self.lang, "clipboard has no image"));
            cx.notify();
            return;
        };
        let Some(bytes) = config::rgba_to_png(&rgba) else {
            self.error = Some(error_text(self.lang, "failed to encode clipboard image"));
            cx.notify();
            return;
        };
        let path = std::env::temp_dir().join("qraft-clipboard.png");
        if std::fs::write(&path, &bytes).is_err() {
            cx.notify();
            return;
        }
        self.load_path(&path, cx);
        let _ = std::fs::remove_file(path);
    }

    fn clear(&mut self, cx: &mut Context<ToolView>) {
        self.file = None;
        self.error = None;
        cx.notify();
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let file_actions = div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(
                Button::new("image-metadata-pick")
                    .small()
                    .primary()
                    .label(i18n::t(lang, "tools.image_metadata.open_file"))
                    .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.image_metadata_mut() {
                            view.pick_file(cx);
                        }
                    })),
            )
            .child(
                Button::new("image-metadata-paste")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "chrome.paste_image"))
                    .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.image_metadata_mut() {
                            view.load_clipboard(cx);
                        }
                    })),
            )
            .child(
                Button::new("image-metadata-clear")
                    .small()
                    .ghost()
                    .label(i18n::t(lang, "tools.image_metadata.clear"))
                    .disabled(self.file.is_none())
                    .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                        if let Some(view) = this.image_metadata_mut() {
                            view.clear(cx);
                        }
                    })),
            );
        let rows = vec![config::config_row(
            i18n::t(lang, "tools.image_metadata.title_preview"),
            None,
            file_actions.into_any_element(),
            cx,
        )];

        let preview_body = self.file.as_ref().map_or_else(
            || {
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .child(config::empty_hint(
                        i18n::t(lang, "tools.image_metadata.empty_hint"),
                        cx,
                    ))
                    .into_any_element()
            },
            |file| preview_area(&file.preview),
        );
        let preview_pane = config::text_pane(
            i18n::t(lang, "tools.image_metadata.title_preview").to_string(),
            Vec::new(),
            preview_body,
            cx,
        );

        let output_body: AnyElement = if let Some(error) = self.error.as_ref() {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .w_full()
                .child(config::error_banner(error, cx))
                .into_any_element()
        } else if let Some(file) = self.file.as_ref() {
            div()
                .flex_1()
                .min_h_0()
                .w_full()
                .id("image-metadata-scroll")
                .overflow_y_scroll()
                .child(metadata_body(file, lang, cx))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(config::empty_hint(
                    i18n::t(lang, "tools.image_metadata.empty_hint"),
                    cx,
                ))
                .into_any_element()
        };
        let output_pane = config::text_pane(
            i18n::t(lang, "tools.image_metadata.title_output").to_string(),
            Vec::new(),
            output_body,
            cx,
        );

        let split = config::split_half(
            "image-metadata-split",
            crate::ui::tools::config::viewport_size(window).0,
            preview_pane,
            output_pane,
        );

        div()
            .id("image-metadata")
            .on_drop(config::drop_paths(cx, move |this, path, _window, cx| {
                if let Some(view) = this.image_metadata_mut() {
                    view.load_path(&path, cx);
                }
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section("", rows, cx))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

/// 解码结果：RGBA 缓冲 + 尺寸 / 颜色 / 位深。
struct ImageReport {
    format: Option<ImageFormat>,
    width: u32,
    height: u32,
    color_info: Option<String>,
    bit_depth: Option<u32>,
    rgba: RgbaImage,
}

/// PNG IHDR 中的头部字段（位深 / 颜色类型在解码结果里已丢失）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PngHeader {
    width: u32,
    height: u32,
    bit_depth: u32,
    color_type: u8,
}

/// 按魔数嗅探格式并解码为 RGBA8；元数据尽量从头部读，避免再解码一次。
fn inspect_image(bytes: &[u8]) -> Result<ImageReport, String> {
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| error.to_string())?;
    let format = reader.format();
    let decoded = reader.decode().map_err(|error| error.to_string())?;
    let color = decoded.color();

    let png_header = if format == Some(ImageFormat::Png) {
        parse_png_header(bytes)
    } else {
        None
    };
    let (color_info, bit_depth) = png_header.map_or_else(
        || {
            (
                Some(color_label(color).to_string()),
                Some(color_bit_depth(color)),
            )
        },
        |header| {
            (
                png_color_label(header.color_type).map(str::to_string),
                Some(header.bit_depth),
            )
        },
    );

    Ok(ImageReport {
        format,
        width: decoded.width(),
        height: decoded.height(),
        color_info,
        bit_depth,
        rgba: decoded.to_rgba8(),
    })
}

/// 解析 PNG 签名后的首个 IHDR chunk；非 PNG 或数据截断返回 `None`。
fn parse_png_header(bytes: &[u8]) -> Option<PngHeader> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    if bytes.get(..8)? != SIGNATURE.as_slice() || bytes.get(12..16)? != b"IHDR".as_slice() {
        return None;
    }
    let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
    let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
    Some(PngHeader {
        width,
        height,
        bit_depth: u32::from(*bytes.get(24)?),
        color_type: *bytes.get(25)?,
    })
}

/// PNG 颜色类型码 → 展示名（与 Tauri 版取同一组英文技术名）。
const fn png_color_label(color_type: u8) -> Option<&'static str> {
    match color_type {
        0 => Some("Grayscale"),
        2 => Some("RGB"),
        3 => Some("Indexed"),
        4 => Some("Grayscale + Alpha"),
        6 => Some("RGBA"),
        _ => None,
    }
}

/// 解码器报告的颜色类型 → 展示名。
const fn color_label(color: ColorType) -> &'static str {
    match color {
        ColorType::L8 | ColorType::L16 => "Grayscale",
        ColorType::La8 | ColorType::La16 => "Grayscale + Alpha",
        ColorType::Rgb8 | ColorType::Rgb16 | ColorType::Rgb32F => "RGB",
        ColorType::Rgba8 | ColorType::Rgba16 | ColorType::Rgba32F => "RGBA",
        _ => "Unknown",
    }
}

/// 颜色类型对应的通道位深。
const fn color_bit_depth(color: ColorType) -> u32 {
    match color {
        ColorType::L16 | ColorType::La16 | ColorType::Rgb16 | ColorType::Rgba16 => 16,
        ColorType::Rgb32F | ColorType::Rgba32F => 32,
        _ => 8,
    }
}

/// 格式展示名；未识别时为 `?`。
const fn format_label(format: Option<ImageFormat>) -> &'static str {
    match format {
        Some(ImageFormat::Png) => "PNG",
        Some(ImageFormat::Jpeg) => "JPEG",
        Some(ImageFormat::WebP) => "WebP",
        Some(ImageFormat::Gif) => "GIF",
        Some(ImageFormat::Bmp) => "BMP",
        Some(ImageFormat::Tiff) => "TIFF",
        Some(ImageFormat::Tga) => "TGA",
        Some(ImageFormat::Dds) => "DDS",
        Some(ImageFormat::Ico) => "ICO",
        Some(ImageFormat::Hdr) => "HDR",
        Some(ImageFormat::OpenExr) => "OpenEXR",
        Some(ImageFormat::Farbfeld) => "Farbfeld",
        Some(ImageFormat::Avif) => "AVIF",
        Some(ImageFormat::Qoi) => "QOI",
        Some(ImageFormat::Pnm) => "PNM",
        _ => "?",
    }
}

/// 结果区的分节标题。
fn section_title(text: &'static str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .mt(px(10.))
        .mb(px(2.))
        .text_size(px(11.))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(theme.foreground)
        .child(text)
        .into_any_element()
}

/// 标签 / 值行：96px 标签列 + 可换行的值列。
fn field_row(label: &'static str, value: String, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .py(px(1.))
        .child(
            div()
                .flex_shrink_0()
                .w(px(96.))
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(label),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.))
                .text_color(theme.foreground)
                .child(value),
        )
        .into_any_element()
}

/// 元数据列表：文件 / 结构两节；空字段整行省略。
fn metadata_body(file: &LoadedImage, lang: Lang, cx: &App) -> AnyElement {
    let mut body = div()
        .flex()
        .flex_col()
        .p(px(12.))
        .child(section_title(
            i18n::t(lang, "tools.image_metadata.section_file"),
            cx,
        ))
        .child(field_row(
            i18n::t(lang, "tools.image_metadata.label_file_name"),
            file.name.clone(),
            cx,
        ))
        .child(field_row(
            i18n::t(lang, "tools.image_metadata.label_file_size"),
            format_bytes(file.bytes_len),
            cx,
        ))
        .child(field_row(
            i18n::t(lang, "tools.image_metadata.label_format"),
            format_label(file.format).to_string(),
            cx,
        ))
        .child(section_title(
            i18n::t(lang, "tools.image_metadata.section_structure"),
            cx,
        ))
        .child(field_row(
            i18n::t(lang, "tools.image_metadata.label_dimensions"),
            format!("{} × {}", file.width, file.height),
            cx,
        ));

    if let Some(bit_depth) = file.bit_depth {
        body = body.child(field_row(
            i18n::t(lang, "tools.image_metadata.label_bit_depth"),
            bit_depth.to_string(),
            cx,
        ));
    }
    if let Some(color_info) = file.color_info.as_ref() {
        body = body.child(field_row(
            i18n::t(lang, "tools.image_metadata.label_color"),
            color_info.clone(),
            cx,
        ));
    }
    body.into_any_element()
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

/// GPUI 的 `RenderImage` 采样 BGRA；把 `image` 的 RGBA 交换 R/B 后交给渲染器。
fn render_preview(rgba: &RgbaImage) -> Arc<gpui::RenderImage> {
    let mut buffer = rgba.clone();
    for pixel in buffer.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Arc::new(gpui::RenderImage::new(vec![image::Frame::new(buffer)]))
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

/// 错误文案（错误标题键 + 解析器原文）。
fn error_text(lang: Lang, message: &str) -> String {
    format!(
        "{}: {message}",
        i18n::t(lang, "tools.image_metadata.label_error")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_png(width: u32, height: u32) -> Vec<u8> {
        let image = RgbaImage::from_fn(width, height, |_, _| image::Rgba([10, 20, 30, 255]));
        let mut cursor = Cursor::new(Vec::new());
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut cursor, ImageFormat::Png)
            .expect("encode sample png");
        cursor.into_inner()
    }

    #[test]
    fn png_header_reports_dimensions_depth_and_color() {
        let png = sample_png(7, 3);
        let header = parse_png_header(&png).expect("parse png header");
        assert_eq!(header.width, 7);
        assert_eq!(header.height, 3);
        assert_eq!(header.bit_depth, 8);
        assert_eq!(header.color_type, 6);
        assert_eq!(png_color_label(header.color_type), Some("RGBA"));
    }

    #[test]
    fn png_header_rejects_non_png_bytes() {
        assert!(parse_png_header(b"definitely not a png").is_none());
        assert!(parse_png_header(&sample_png(2, 2)[..20]).is_none());
    }

    #[test]
    fn inspect_extracts_format_dimensions_and_color() {
        let png = sample_png(9, 5);
        let report = inspect_image(&png).expect("inspect png");
        assert_eq!(report.format, Some(ImageFormat::Png));
        assert_eq!(report.width, 9);
        assert_eq!(report.height, 5);
        assert_eq!(report.bit_depth, Some(8));
        assert_eq!(report.color_info.as_deref(), Some("RGBA"));
        assert_eq!(report.rgba.dimensions(), (9, 5));
    }

    #[test]
    fn inspect_rejects_non_image_bytes() {
        assert!(inspect_image(b"definitely not an image").is_err());
    }

    #[test]
    fn format_labels_cover_common_formats() {
        assert_eq!(format_label(Some(ImageFormat::Png)), "PNG");
        assert_eq!(format_label(Some(ImageFormat::Jpeg)), "JPEG");
        assert_eq!(format_label(Some(ImageFormat::WebP)), "WebP");
        assert_eq!(format_label(None), "?");
    }

    #[test]
    fn bytes_are_formatted_with_binary_units() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(3 * 1024 * 1024), "3.0 MB");
    }
}
