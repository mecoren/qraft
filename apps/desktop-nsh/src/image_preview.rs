//! 内存图片预览：把工具输出中的 Base64 / data URI 或文件路径解码为 RGBA，
//! 按内容哈希缓存，供 `image(ImageSrc::rgba(..))` 零拷贝重复渲染。

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use nsh_core::element::ImageSrc;

/// 解码后的图片：尺寸 + 直通 RGBA（`width * height * 4` 字节）。
#[derive(Clone)]
pub struct PreviewImage {
    pub width: u32,
    pub height: u32,
    pub pixels: Arc<[u8]>,
    pub encoded_len: usize,
}

impl PreviewImage {
    /// 供 `image()` 元素直接消费的源（尺寸按像素 1:1 作为逻辑点，调用方再约束）。
    pub fn source(&self) -> ImageSrc {
        ImageSrc::rgba(self.width, self.height, Arc::clone(&self.pixels))
    }
}

thread_local! {
    static CACHE: RefCell<HashMap<u64, Option<PreviewImage>>> = RefCell::new(HashMap::new());
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    // FNV-1a：预览缓存键，快速且稳定。
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// 解析工具输出为图片字节：支持 `data:image/...;base64,...`、纯 Base64
/// 与本地文件路径（复杂输出里带说明行时，回退扫描 data URI 与 Base64 片段）。
pub fn decode_preview_output(tool_id: &str, output: &str) -> Option<PreviewImage> {
    let trimmed = output.trim();
    if trimmed.is_empty() {
        return None;
    }
    let bytes = extract_image_bytes(tool_id, trimmed)?;
    let key = hash_bytes(&bytes) ^ (bytes.len() as u64).rotate_left(17);
    CACHE.with(|cache| {
        if let Some(hit) = cache.borrow().get(&key) {
            return hit.clone();
        }
        let decoded = decode_rgba(&bytes).map(|(width, height, pixels)| PreviewImage {
            width,
            height,
            pixels: pixels.into(),
            encoded_len: bytes.len(),
        });
        cache.borrow_mut().insert(key, decoded.clone());
        decoded
    })
}

/// 读取输入（路径或 Base64 / data URI）为预览图；`input` 为空返回 `None`。
#[allow(dead_code)]
pub fn decode_preview_input(input: &str) -> Option<PreviewImage> {
    let bytes = crate::logic::extra::load_bytes(input).ok()?;
    let key = hash_bytes(&bytes) ^ (bytes.len() as u64).rotate_left(17);
    CACHE.with(|cache| {
        if let Some(hit) = cache.borrow().get(&key) {
            return hit.clone();
        }
        let decoded = decode_rgba(&bytes).map(|(width, height, pixels)| PreviewImage {
            width,
            height,
            pixels: pixels.into(),
            encoded_len: bytes.len(),
        });
        cache.borrow_mut().insert(key, decoded.clone());
        decoded
    })
}

fn extract_image_bytes(tool_id: &str, text: &str) -> Option<Vec<u8>> {
    // 1) 文本中显式出现的 data URI。
    if let Some(index) = text.find("data:image/") {
        let rest = &text[index..];
        if let Some((_, body)) = rest.split_once(',') {
            let b64: String = body
                .chars()
                .take_while(|ch| {
                    ch.is_ascii_alphanumeric() || matches!(ch, '+' | '/' | '=' | '-' | '_')
                })
                .collect();
            if let Ok(bytes) = BASE64.decode(b64.as_bytes()) {
                return Some(bytes);
            }
        }
    }
    // 2) PNG 压缩器输出：首行是统计，第二行起是纯 Base64。
    if (tool_id == "png_compressor" || tool_id == "color_blindness_simulator")
        && let Some((_, body)) = text.split_once('\n')
    {
        let cleaned: String = body.chars().filter(|ch| !ch.is_whitespace()).collect();
        if let Ok(bytes) = BASE64.decode(cleaned.as_bytes())
            && (bytes.starts_with(b"\x89PNG") || bytes.starts_with(b"\xff\xd8"))
        {
            return Some(bytes);
        }
    }
    // 3) 纯 Base64 或文件路径。
    if let Ok(bytes) = crate::logic::extra::load_bytes(text)
        && (bytes.starts_with(b"\x89PNG")
            || bytes.starts_with(b"\xff\xd8")
            || bytes.starts_with(b"GIF8")
            || bytes.starts_with(b"BM")
            || bytes.starts_with(b"RIFF"))
    {
        return Some(bytes);
    }
    None
}

fn decode_rgba(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let image = image::load_from_memory(bytes).ok()?;
    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    if width == 0 || height == 0 {
        return None;
    }
    Some((width, height, rgba.into_raw()))
}

/// 输出是否为可预览的图片（供工具面板决定是否展示预览区）。
#[allow(dead_code)]
pub fn has_preview(tool_id: &str, output: &str) -> bool {
    decode_preview_output(tool_id, output).is_some()
}

/// 提取工具输出中的图片字节（供「保存结果」写盘）。
pub fn extract_output_bytes(tool_id: &str, output: &str) -> Option<Vec<u8>> {
    extract_image_bytes(tool_id, output.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_data_uri_preview() {
        let mut buffer = std::io::Cursor::new(Vec::new());
        let image = image::RgbaImage::from_pixel(2, 2, image::Rgba([10, 20, 30, 255]));
        image::DynamicImage::ImageRgba8(image)
            .write_to(&mut buffer, image::ImageFormat::Png)
            .unwrap();
        let uri = format!(
            "尺寸: 2×2\n data:image/png;base64,{}",
            BASE64.encode(buffer.into_inner())
        );
        let preview = decode_preview_output("image_converter", &uri).expect("preview");
        assert_eq!(preview.width, 2);
        assert_eq!(preview.height, 2);
        assert_eq!(preview.pixels.len(), 16);
    }
}
