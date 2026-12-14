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
}
