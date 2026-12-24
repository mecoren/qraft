//! 图片元数据（GPUI 视图）：选择图片 → 左预览 / 右元数据。
//!
//! 元数据走 `logic::image_meta` 的容器级字节直读（PNG chunk / JPEG EXIF /
//! WebP / GIF / BMP 头部），与 Tauri 版 `image-metadata-utils.ts` 同语义；
//! 预览用 `image` crate 解码并交换成 BGRA 交给 GPUI 的 `img` 元素。
//! 两侧互不阻塞：TIFF 等非五种受支持容器仍可预览，右侧展示解析错误。

// 视图分支用 `if let/else` 表达「错误 → 正常」两态更直观，
// `map_or_else` 会把两侧都强制闭包化。
#![allow(clippy::option_if_let_else)]

use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use gpui::component::ActiveTheme;
use gpui::{
    AnyElement, App, Context, ExternalPaths, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, StatefulInteractiveElement, Styled, StyledImage, Task, Window, div, img, px,
};
use image::RgbaImage;

use crate::i18n::{self, Lang};
use crate::logic::image_meta::{self, ImageMetaReport, PngChunk};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 打开文件对话框接受的图片扩展名。
const IMAGE_EXTENSIONS: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "tif", "tiff"];

/// 一次加载的元数据 + 预览缓冲。
struct LoadedImage {
    name: String,
    bytes_len: usize,
    report: ImageMetaReport,
    /// 解码失败时只展示元数据，不影响右侧报告。
    preview: Option<Arc<gpui::RenderImage>>,
}

/// 后台载入结果；预览已换成 BGRA 字节。
struct LoadedMetadata {
    name: String,
    bytes_len: usize,
    report: ImageMetaReport,
    preview: Option<(u32, u32, Vec<u8>)>,
}

/// 读取文件、解析元数据并解码预览（后台线程）。
fn load_metadata_file(path: &Path) -> Result<LoadedMetadata, String> {
    let name = file_name(path);
    let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
    Ok(load_metadata_bytes(name, &bytes))
}

/// 解析元数据并生成 BGRA 预览（后台线程；预览失败不影响元数据）。
fn load_metadata_bytes(name: String, bytes: &[u8]) -> LoadedMetadata {
    let report = image_meta::parse_image_metadata(bytes);
    let preview = decode_preview_bgra(bytes);
    LoadedMetadata {
        name,
        bytes_len: bytes.len(),
        report,
        preview,
    }
}

/// 图片元数据工具视图。
pub struct ImageMetadataView {
    lang: Lang,
    file: Option<LoadedImage>,
    error: Option<String>,
    /// 载入代次与任务：连续拖入多张图只应用最后一次结果。
    load_seq: u64,
    load_task: Option<Task<()>>,
}

impl ImageMetadataView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let mut view = Self {
            lang,
            file: None,
            error: None,
            load_seq: 0,
            load_task: None,
        };
        // 证据/截图钩子：启动即载入指定路径的图片。
        if let Ok(path) = std::env::var("QRAFT_GPUI_IMAGE_SAMPLE") {
            view.load_path(std::path::Path::new(&path), window, cx);
        }
        view
    }

    /// 选择图片并解析；读取失败时清空旧的预览与元数据。
    fn pick_file(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        let picked = rfd::FileDialog::new()
            .add_filter(
                i18n::t(self.lang, "tools.image_metadata.open_file"),
                &IMAGE_EXTENSIONS,
            )
            .pick_file();
        let Some(path) = picked else {
            return;
        };
        self.load_path(&path, window, cx);
    }

    /// 从指定路径读取图片（拖放与文件对话框共用）；读盘/解析/预览在后台线程。
    #[allow(clippy::needless_pass_by_ref_mut)] // `spawn_in` 语义需要窗口句柄引用
    pub fn load_path(
        &mut self,
        path: &std::path::Path,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.load_seq = self.load_seq.wrapping_add(1);
        let seq = self.load_seq;
        let path = path.to_path_buf();
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async move { load_metadata_file(&path) })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.image_metadata_mut() else {
                    return;
                };
                if view.load_seq != seq {
                    return;
                }
                match result {
                    Ok(loaded) => view.apply_loaded_metadata(loaded, cx),
                    Err(message) => {
                        view.file = None;
                        view.error = Some(error_text(view.lang, &message));
                        cx.notify();
                    }
                }
            });
        }));
    }

    /// 应用后台载入结果：预览纹理在 UI 线程创建，解码失败仍保留元数据。
    fn apply_loaded_metadata(&mut self, loaded: LoadedMetadata, cx: &mut Context<ToolView>) {
        let preview = loaded.preview.and_then(|(width, height, bytes)| {
            let frame = RgbaImage::from_raw(width, height, bytes)?;
            Some(Arc::new(gpui::RenderImage::new(vec![image::Frame::new(
                frame,
            )])))
        });
        self.file = Some(LoadedImage {
            name: loaded.name,
            bytes_len: loaded.bytes_len,
            report: loaded.report,
            preview,
        });
        self.error = None;
        cx.notify();
    }

    /// 从剪贴板载入图片（编码/解析/预览全部在后台线程）。
    #[allow(clippy::needless_pass_by_ref_mut)]
    pub fn load_clipboard(&mut self, window: &mut Window, cx: &mut Context<ToolView>) {
        self.load_seq = self.load_seq.wrapping_add(1);
        let seq = self.load_seq;
        self.load_task = Some(cx.spawn_in(window, async move |this, async_cx| {
            let result = async_cx
                .background_executor()
                .spawn(async {
                    let rgba = config::clipboard_rgba()?;
                    let bytes = config::rgba_to_png(&rgba)?;
                    Some(load_metadata_bytes("clipboard.png".to_string(), &bytes))
                })
                .await;
            let _ = this.update_in(async_cx, |this, _window, cx| {
                let Some(view) = this.image_metadata_mut() else {
                    return;
                };
                if view.load_seq != seq {
                    return;
                }
                if let Some(loaded) = result {
                    view.apply_loaded_metadata(loaded, cx);
                } else {
                    view.error = Some(error_text(view.lang, "clipboard has no image"));
                    cx.notify();
                }
            });
        }));
    }

    fn clear(&mut self, cx: &mut Context<ToolView>) {
        self.file = None;
        self.error = None;
        cx.notify();
    }

    /// 构造复制报告文本；没有加载文件时返回 `None`。
    fn report_text(&self, lang: Lang) -> Option<String> {
        let file = self.file.as_ref()?;
        Some(image_meta::report_to_text(
            &file.report,
            Some(file.name.as_str()),
            Some(file.bytes_len),
            &report_labels(lang),
        ))
    }

    /// 把当前报告写入系统剪贴板。
    #[allow(clippy::needless_pass_by_ref_mut)] // 剪贴板写入经 Context 的 &mut 通道
    fn copy_report(&self, lang: Lang, cx: &mut Context<ToolView>) {
        if let Some(text) = self.report_text(lang) {
            crate::ui::toast_bus::copy(text, cx);
        }
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let preview_actions = vec![
            config::header_action(
                "image-metadata-open",
                i18n::t(lang, "tools.image_metadata.open_file"),
                Some("folder-open"),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.image_metadata_mut() {
                        view.pick_file(window, cx);
                    }
                }),
            ),
            config::header_action(
                "image-metadata-paste",
                i18n::t(lang, "chrome.paste_image"),
                Some("clipboard"),
                cx,
                cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.image_metadata_mut() {
                        view.load_clipboard(window, cx);
                    }
                }),
            ),
            config::header_action_disabled(
                "image-metadata-clear",
                i18n::t(lang, "tools.image_metadata.clear"),
                Some("x"),
                self.file.is_none(),
                cx,
                cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.image_metadata_mut() {
                        view.clear(cx);
                    }
                }),
            ),
        ];

        let preview = self.file.as_ref().and_then(|file| file.preview.as_ref());
        let preview_inner: AnyElement = match preview {
            Some(preview) => preview_area(preview),
            None => config::empty_state(
                "file-image",
                i18n::t(lang, "tools.image_metadata.dropzone_hint"),
                cx,
            ),
        };
        let highlight = cx.theme().accent;
        let preview_body = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .w_full()
            .drag_over::<ExternalPaths>(move |style, _paths, _window, _cx| style.bg(highlight))
            .child(preview_inner)
            .into_any_element();
        let preview_pane = config::text_pane(
            i18n::t(lang, "tools.image_metadata.title_preview").to_string(),
            preview_actions,
            preview_body,
            cx,
        );

        let mut output_actions: Vec<AnyElement> = Vec::new();
        if self.file.is_some() {
            output_actions.push(config::header_action(
                "image-metadata-copy-report",
                i18n::t(lang, "tools.image_metadata.copy_report"),
                Some("copy"),
                cx,
                cx.listener(move |this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.image_metadata_mut() {
                        view.copy_report(lang, cx);
                    }
                }),
            ));
        }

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
            if let Some(error) = file.report.error.as_ref() {
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(config::error_banner(error, cx))
                    .into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .id("image-metadata-scroll")
                    .overflow_y_scroll()
                    .child(metadata_body(file, lang, cx))
                    .into_any_element()
            }
        } else {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .child(config::empty_state(
                    "circle-alert",
                    i18n::t(lang, "tools.image_metadata.empty_hint"),
                    cx,
                ))
                .into_any_element()
        };
        let output_pane = config::text_pane(
            i18n::t(lang, "tools.image_metadata.title_output").to_string(),
            output_actions,
            output_body,
            cx,
        );

        let split = config::split_ratio(
            "image-metadata-split",
            crate::ui::tools::config::viewport_size(window).0,
            45.0,
            preview_pane,
            output_pane,
            cx,
        );

        div()
            .id("image-metadata")
            .on_drop(config::drop_paths(cx, move |this, path, window, cx| {
                if let Some(view) = this.image_metadata_mut() {
                    view.load_path(&path, window, cx);
                }
            }))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

/// 解码预览；容器格式不受支持或解码失败时返回 `None`。
/// 解码预览并交换 R/B（后台线程）；返回 `(宽, 高, BGRA 字节)`。
fn decode_preview_bgra(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let reader = image::ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let decoded = reader.decode().ok()?;
    let rgba = decoded.to_rgba8();
    let (width, height) = rgba.dimensions();
    let mut buffer = rgba.into_raw();
    for pixel in buffer.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Some((width, height, buffer))
}

/// 复制报告的 i18n 标签集合。
fn report_labels(lang: Lang) -> image_meta::ReportLabels<'static> {
    image_meta::ReportLabels {
        exif: i18n::t(lang, "tools.image_metadata.section_exif"),
        text: i18n::t(lang, "tools.image_metadata.section_text"),
        chunks: i18n::t(lang, "tools.image_metadata.section_chunks"),
        file_name: i18n::t(lang, "tools.image_metadata.label_file_name"),
        file_size: i18n::t(lang, "tools.image_metadata.label_file_size"),
        format: i18n::t(lang, "tools.image_metadata.label_format"),
        dimensions: i18n::t(lang, "tools.image_metadata.label_dimensions"),
        bit_depth: i18n::t(lang, "tools.image_metadata.label_bit_depth"),
        color: i18n::t(lang, "tools.image_metadata.label_color"),
        dpi: i18n::t(lang, "tools.image_metadata.label_dpi"),
        interlaced: i18n::t(lang, "tools.image_metadata.label_interlaced"),
        transparency: i18n::t(lang, "tools.image_metadata.label_transparency"),
        frames: i18n::t(lang, "tools.image_metadata.label_frames"),
        background: i18n::t(lang, "tools.image_metadata.label_background"),
        error: i18n::t(lang, "tools.image_metadata.label_error"),
    }
}

/// 分节容器：标题 + 字段行。
fn section(title: &str, rows: Vec<AnyElement>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let mut container = div().flex().flex_col().gap(px(2.)).child(
        div()
            .text_size(gpui::rems(12.0 / 15.0))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme.foreground)
            .child(title.to_string()),
    );
    for row in rows {
        container = container.child(row);
    }
    container.into_any_element()
}

/// 标签 / 值行：160px 标签列（对齐 Tauri `w-40`）+ 可换行的值列。
fn field_row(label: &str, value: String, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .py(px(2.))
        .child(
            div()
                .flex_shrink_0()
                .w(px(160.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(label.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.foreground)
                .child(value),
        )
        .into_any_element()
}

/// 布尔值展示为 i18n 的「是 / 否」。
fn yes_no(lang: Lang, value: bool) -> String {
    i18n::t(
        lang,
        if value {
            "tools.image_metadata.value_yes"
        } else {
            "tools.image_metadata.value_no"
        },
    )
    .to_string()
}

/// 元数据列表：文件 / 结构 / EXIF / 文本条目 / Chunk 表。
#[allow(clippy::too_many_lines)] // 单一报告布局
fn metadata_body(file: &LoadedImage, lang: Lang, cx: &App) -> AnyElement {
    let report = &file.report;
    let mut body = div()
        .flex()
        .flex_col()
        .gap(px(12.))
        .p(px(12.))
        .child(section(
            i18n::t(lang, "tools.image_metadata.section_file"),
            vec![
                field_row(
                    i18n::t(lang, "tools.image_metadata.label_file_name"),
                    file.name.clone(),
                    cx,
                ),
                field_row(
                    i18n::t(lang, "tools.image_metadata.label_file_size"),
                    format_bytes(file.bytes_len),
                    cx,
                ),
                field_row(
                    i18n::t(lang, "tools.image_metadata.label_format"),
                    report.format_label.clone(),
                    cx,
                ),
            ],
            cx,
        ));

    let mut structure_rows = Vec::new();
    if let (Some(width), Some(height)) = (report.width, report.height) {
        structure_rows.push(field_row(
            i18n::t(lang, "tools.image_metadata.label_dimensions"),
            format!("{width} × {height}"),
            cx,
        ));
    }
    if let Some(bit_depth) = report.bit_depth {
        structure_rows.push(field_row(
            i18n::t(lang, "tools.image_metadata.label_bit_depth"),
            bit_depth.to_string(),
            cx,
        ));
    }
    if let Some(color_info) = report.color_info.as_ref() {
        structure_rows.push(field_row(
            i18n::t(lang, "tools.image_metadata.label_color"),
            color_info.clone(),
            cx,
        ));
    }
    if let Some(dpi) = report.dpi {
        structure_rows.push(field_row(
            i18n::t(lang, "tools.image_metadata.label_dpi"),
            dpi.to_string(),
            cx,
        ));
    }
    if let Some(interlaced) = report.interlaced {
        structure_rows.push(field_row(
            i18n::t(lang, "tools.image_metadata.label_interlaced"),
            yes_no(lang, interlaced),
            cx,
        ));
    }
    if let Some(transparency) = report.transparency {
        structure_rows.push(field_row(
            i18n::t(lang, "tools.image_metadata.label_transparency"),
            yes_no(lang, transparency),
            cx,
        ));
    }
    if let Some(frames) = report.frame_count {
        let value = if report.animate == Some(true) {
            format!(
                "{frames} ({})",
                i18n::t(lang, "tools.image_metadata.value_animated")
            )
        } else {
            frames.to_string()
        };
        structure_rows.push(field_row(
            i18n::t(lang, "tools.image_metadata.label_frames"),
            value,
            cx,
        ));
    }
    if let Some(background) = report.background_color.as_ref() {
        structure_rows.push(field_row(
            i18n::t(lang, "tools.image_metadata.label_background"),
            background.clone(),
            cx,
        ));
    }
    body = body.child(section(
        i18n::t(lang, "tools.image_metadata.section_structure"),
        structure_rows,
        cx,
    ));

    if !report.exif.is_empty() {
        let rows: Vec<AnyElement> = report
            .exif
            .iter()
            .map(|entry| field_row(&entry.name, entry.value.clone(), cx))
            .collect();
        body = body.child(section(
            i18n::t(lang, "tools.image_metadata.section_exif"),
            rows,
            cx,
        ));
    }

    if !report.text_entries.is_empty() {
        let rows: Vec<AnyElement> = report
            .text_entries
            .iter()
            .map(|entry| {
                let value = if entry.compressed {
                    format!("{} (zlib)", entry.text)
                } else {
                    entry.text.clone()
                };
                field_row(&entry.keyword, value, cx)
            })
            .collect();
        body = body.child(section(
            i18n::t(lang, "tools.image_metadata.section_text"),
            rows,
            cx,
        ));
    }

    if !report.png_chunks.is_empty() {
        let mut rows = vec![chunk_table(&report.png_chunks, lang, cx)];
        if report.chunks_truncated {
            let count = report.png_chunks.len().to_string();
            rows.push(note_line(
                i18n::t_with(
                    lang,
                    "tools.image_metadata.chunk_truncated",
                    &[("count", count.as_str())],
                ),
                cx,
            ));
        }
        body = body.child(section(
            i18n::t(lang, "tools.image_metadata.section_chunks"),
            rows,
            cx,
        ));
    }

    body.into_any_element()
}

/// Chunk 表：两列（类型 / 字节数），行间细下边线。
fn chunk_table(chunks: &[PngChunk], lang: Lang, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let mono = theme.mono_font_family.clone();
    let mut table = div().flex().flex_col().w_full().max_w(px(420.)).child(
        div()
            .flex()
            .border_b_1()
            .border_color(theme.border)
            .py(px(2.))
            .child(
                div()
                    .w(px(160.))
                    .flex_shrink_0()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.image_metadata.chunk_type")),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.image_metadata.chunk_size")),
            ),
    );
    for chunk in chunks {
        table = table.child(
            div()
                .flex()
                .border_b_1()
                .border_color(theme.border)
                .py(px(2.))
                .child(
                    div()
                        .w(px(160.))
                        .flex_shrink_0()
                        .font_family(mono.clone())
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.foreground)
                        .child(chunk.kind.clone()),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_size(gpui::rems(12.0 / 15.0))
                        .text_color(theme.foreground)
                        .child(format_bytes(chunk.bytes)),
                ),
        );
    }
    table.into_any_element()
}

/// 结果区脚注（chunk 表截断提示）。
fn note_line(text: String, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.muted_foreground)
        .child(text)
        .into_any_element()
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
/// 体积展示（与 Tauri `formatBytes` 同口径）。
fn format_bytes(bytes: usize) -> String {
    crate::logic::units::human_bytes(bytes as u64)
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
    use image::ImageFormat;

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
    fn preview_decodes_supported_image() {
        assert!(decode_preview_bgra(&sample_png(4, 2)).is_some());
        assert!(decode_preview_bgra(b"definitely not an image").is_none());
    }

    #[test]
    fn bytes_are_formatted_with_tauri_display_rules() {
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(300 * 1024), "300 KB");
        assert_eq!(format_bytes(3 * 1024 * 1024), "3.0 MB");
    }

    #[test]
    fn report_text_starts_with_file_fields() {
        let view = ImageMetadataView {
            lang: Lang::ZhCn,
            file: Some(LoadedImage {
                name: "sample.png".to_string(),
                bytes_len: 123,
                report: image_meta::parse_image_metadata(&sample_png(3, 2)),
                preview: None,
            }),
            error: None,
            load_seq: 0,
            load_task: None,
        };
        let text = view.report_text(Lang::ZhCn).expect("report text");
        assert!(text.starts_with("名称: sample.png\n大小: 123 B\n格式: PNG\n"));
        assert!(text.contains("尺寸: 3 × 2"));
    }
}
