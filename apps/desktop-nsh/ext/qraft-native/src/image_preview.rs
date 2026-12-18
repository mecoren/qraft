//! 内存图片预览：把工具输出中的 Base64 / data URI 或文件路径解码为图片信息，
//! 按内容哈希缓存；TSX 用 `<Image src={dataUri} />` 零拷贝展示。

use std::cell::RefCell;
use std::collections::HashMap;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::Serialize;

/// 解码后的图片预览：尺寸、原始字节数与可供 `<Image>` 使用的 data URI。
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewImage {
    pub width: u32,
    pub height: u32,
    pub encoded_len: usize,
    pub data_uri: String,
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

fn mime_of(bytes: &[u8]) -> &'static str {
    if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(b"\xff\xd8") {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.starts_with(b"BM") {
        "image/bmp"
    } else if bytes.starts_with(b"RIFF") {
        "image/webp"
    } else {
        "image/png"
    }
}

/// 解析工具输出为图片预览：支持 `data:image/...;base64,...`、纯 Base64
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
        let decoded = image::load_from_memory(&bytes)
            .ok()
            .map(|image| {
                let rgba = image.to_rgba8();
                let (width, height) = rgba.dimensions();
                (width, height)
            })
            .filter(|(width, height)| *width > 0 && *height > 0)
            .map(|(width, height)| PreviewImage {
                width,
                height,
                encoded_len: bytes.len(),
                data_uri: format!("data:{};base64,{}", mime_of(&bytes), BASE64.encode(&bytes)),
            });
        cache.borrow_mut().insert(key, decoded.clone());
        if cache.borrow().len() > 16 {
            cache.borrow_mut().clear();
        }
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

/// 提取工具输出中的图片字节（供「保存结果」写盘与预览）。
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
        assert!(preview.data_uri.starts_with("data:image/png;base64,"));
    }
}
