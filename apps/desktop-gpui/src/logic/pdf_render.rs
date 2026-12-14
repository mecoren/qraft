//! PDF 页面栅格化（纯 Rust `hayro`）。
//!
//! GPUI 壳不内嵌 PDFium/Chromium；这里复用 desktop-rune 已验证的 hayro 路径，
//! 把指定页渲染成 PNG 字节，UI 再解码成 `RenderImage` 显示。渲染在后台线程执行，
//! 失败只影响预览，不影响 `logic::pdf` 的元数据/文本读取。

use hayro::hayro_interpret::InterpreterSettings;
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

/// 渲染 0-based 页为 PNG；`scale` 为像素倍率（1.0 = 72 DPI）。
///
/// # Errors
///
/// PDF 损坏、页号越界或栅格化失败时返回可读错误。
pub fn render_page_png(bytes: &[u8], index: usize, scale: f32) -> Result<Vec<u8>, String> {
    let pdf = hayro::hayro_syntax::Pdf::new(bytes.to_vec())
        .map_err(|error| format!("pdf render: {error:?}"))?;
    let page = pdf
        .pages()
        .get(index)
        .ok_or_else(|| format!("pdf page {index} is out of range"))?;
    let cache = RenderCache::new();
    let settings = InterpreterSettings::default();
    let rendered = render(
        page,
        &cache,
        &settings,
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    rendered
        .into_png()
        .map_err(|error| format!("pdf png: {error}"))
}

/// 导出图片格式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageFormat {
    /// PNG（无损，保留透明底已铺白）。
    Png,
    /// JPEG（质量 90）。
    Jpeg,
}

impl ImageFormat {
    /// 文件扩展名。
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }
}

/// 页面图片文件名：`<stem>-p<page>.<ext>`。
#[must_use]
pub fn export_file_name(stem: &str, page: u32, format: ImageFormat) -> String {
    format!("{stem}-p{page}.{}", format.extension())
}

/// 一张导出的页面图片。
#[derive(Clone, Debug)]
pub struct RenderedPage {
    /// 1-based 页号。
    pub page: u32,
    /// 编码后的图片字节。
    pub bytes: Vec<u8>,
}

/// 批量渲染指定 1-based 页并编码为 PNG/JPEG。
///
/// # Errors
///
/// PDF 损坏、渲染失败或编码失败时返回可读错误；页号越界由调用方先过滤。
pub fn render_pages(
    bytes: &[u8],
    pages: &[u32],
    scale: f32,
    format: ImageFormat,
) -> Result<Vec<RenderedPage>, String> {
    if pages.is_empty() {
        return Ok(Vec::new());
    }
    let pdf = hayro::hayro_syntax::Pdf::new(bytes.to_vec())
        .map_err(|error| format!("pdf render: {error:?}"))?;
    let cache = RenderCache::new();
    let settings = InterpreterSettings::default();
    let mut out = Vec::with_capacity(pages.len());
    for page_number in pages {
        let index = usize::try_from(page_number.saturating_sub(1))
            .map_err(|_| "page number overflow".to_string())?;
        let page = pdf
            .pages()
            .get(index)
            .ok_or_else(|| format!("pdf page {page_number} is out of range"))?;
        let rendered = render(
            page,
            &cache,
            &settings,
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: scale,
                y_scale: scale,
                bg_color: WHITE,
            },
        );
        let png = rendered
            .into_png()
            .map_err(|error| format!("pdf png: {error}"))?;
        let bytes = match format {
            ImageFormat::Png => png,
            ImageFormat::Jpeg => {
                let decoded = image::load_from_memory_with_format(&png, image::ImageFormat::Png)
                    .map_err(|error| format!("pdf image: {error}"))?;
                let mut encoded = Vec::new();
                let mut jpeg = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut encoded, 90);
                jpeg.encode_image(&decoded.to_rgb8())
                    .map_err(|error| format!("pdf jpeg: {error}"))?;
                encoded
            }
        };
        out.push(RenderedPage {
            page: *page_number,
            bytes,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use lopdf::{Document, Object, Stream, dictionary};

    /// 最小单页 PDF（Helvetica 一行文本）。
    fn fixture() -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages = doc.new_object_id();
        let content = doc.add_object(Stream::new(
            dictionary! {},
            b"BT /F1 18 Tf 72 720 Td (Hello) Tj ET".to_vec(),
        ));
        let font = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
        });
        let resources = doc.add_object(dictionary! { "Font" => dictionary! { "F1" => font } });
        let page = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Contents" => content,
            "Resources" => Object::Reference(resources),
        });
        doc.objects.insert(
            pages,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Kids" => vec![page.into()],
                "Count" => 1,
            }),
        );
        let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
        doc.trailer.set("Root", catalog);
        let mut bytes = Vec::new();
        doc.save_to(&mut bytes).expect("save pdf");
        bytes
    }

    #[test]
    fn renders_page_to_png() {
        let png = render_page_png(&fixture(), 0, 0.5).expect("render");
        assert!(png.starts_with(b"\x89PNG"), "png header");
        assert!(png.len() > 100);
        assert!(render_page_png(&fixture(), 1, 1.0).is_err());
    }

    #[test]
    fn exports_png_and_jpeg_with_dimensions() {
        let png = render_pages(&fixture(), &[1], 1.0, ImageFormat::Png).expect("png");
        assert_eq!(png.len(), 1);
        assert_eq!(png[0].page, 1);
        assert!(png[0].bytes.starts_with(b"\x89PNG"));
        let decoded = image::load_from_memory(&png[0].bytes).expect("decode png");
        assert!(decoded.width() >= 600 && decoded.height() >= 780);

        let jpeg = render_pages(&fixture(), &[1], 0.5, ImageFormat::Jpeg).expect("jpeg");
        assert_eq!(jpeg.len(), 1);
        assert_eq!(&jpeg[0].bytes[..2], &[0xFF, 0xD8], "jpeg header");
        assert_eq!(ImageFormat::Png.extension(), "png");
        assert_eq!(ImageFormat::Jpeg.extension(), "jpg");
    }

    #[test]
    fn empty_page_list_and_out_of_range_are_explicit() {
        assert!(
            render_pages(&fixture(), &[], 1.0, ImageFormat::Png)
                .expect("empty")
                .is_empty()
        );
        assert!(render_pages(&fixture(), &[2], 1.0, ImageFormat::Png).is_err());
    }

    #[test]
    fn export_file_names_are_stable() {
        assert_eq!(export_file_name("doc", 3, ImageFormat::Png), "doc-p3.png");
        assert_eq!(
            export_file_name("doc", 12, ImageFormat::Jpeg),
            "doc-p12.jpg"
        );
    }
}
