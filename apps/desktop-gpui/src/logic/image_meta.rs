//! 图片元数据解析（与 TS `image-metadata-utils.ts` 同语义）。
//!
//! 容器级字节直读：PNG / JPEG / WebP / GIF / BMP 的头部与元数据段，不做像素
//! 解码，因此任意大图片也只扫头部与元数据段。JPEG APP1 与 WebP EXIF chunk
//! 共用 TIFF/EXIF 读取器，只解析 IFD0 + ExifSubIFD（0x8769），GPS 不处理；
//! PNG 的 `zTXt` / `iTXt` 文本在此用 flate2 解压，不依赖浏览器能力。

// 纯函数库：返回值全部由调用方消费，无需逐函数标 `#[must_use]`；
// 单格式解析是一条线性字节流程，集中在一个函数里比拆成多段更好读；
// `ImageMetaReport` / `ImageFormat` 沿用移植前的命名，与模块名前缀重复属预期。
#![allow(
    clippy::must_use_candidate,
    clippy::too_many_lines,
    clippy::module_name_repetitions,
    clippy::chunks_exact_to_as_chunks // 3 字节调色板条目用 chunks_exact 更直观
)]

use std::collections::HashSet;
use std::io::Read as _;

use flate2::read::ZlibDecoder;

/// PNG chunk 表上限（超出后停止扫描并标记截断）。
const MAX_PNG_CHUNKS: usize = 200;
/// IFD 条目数防御上限。
const MAX_IFD_ENTRIES: u16 = 512;
/// TIFF 值条目数防御上限。
const MAX_TIFF_VALUE_COUNT: u32 = 1024;

/// 容器格式。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ImageFormat {
    Png,
    Jpeg,
    Webp,
    Gif,
    Bmp,
    #[default]
    Unknown,
}

/// PNG 文本 chunk（`tEXt` / `zTXt` / `iTXt`）解出的键值条目。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PngTextEntry {
    pub keyword: String,
    pub text: String,
    /// `zTXt` 或 `iTXt` 压缩条目标记。
    pub compressed: bool,
    /// `iTXt` 语言标签。
    pub language: Option<String>,
}

/// EXIF 单条目；`name` 为规范英文字段名，不进 i18n。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExifEntry {
    pub tag: String,
    pub name: String,
    pub value: String,
}

/// PNG chunk 清单条目。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PngChunk {
    pub kind: String,
    pub bytes: usize,
}

/// 一张图片的元数据报告；解析失败时 `error` 非空，其余字段为兜底空值。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImageMetaReport {
    pub format: ImageFormat,
    pub format_label: String,
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub bit_depth: Option<u32>,
    pub color_info: Option<String>,
    pub interlaced: Option<bool>,
    pub frame_count: Option<u32>,
    pub animate: Option<bool>,
    pub transparency: Option<bool>,
    pub dpi: Option<u32>,
    pub background_color: Option<String>,
    pub exif: Vec<ExifEntry>,
    pub text_entries: Vec<PngTextEntry>,
    pub png_chunks: Vec<PngChunk>,
    /// chunk 表达到 200 条上限后仍有后续 chunk。
    pub chunks_truncated: bool,
    pub error: Option<String>,
}

/// 复制报告用的标签注入；文案全部由 UI 传入 i18n 结果。
#[derive(Debug, Clone, Copy)]
pub struct ReportLabels<'a> {
    pub exif: &'a str,
    pub text: &'a str,
    pub chunks: &'a str,
    pub file_name: &'a str,
    pub file_size: &'a str,
    pub format: &'a str,
    pub dimensions: &'a str,
    pub bit_depth: &'a str,
    pub color: &'a str,
    pub dpi: &'a str,
    pub interlaced: &'a str,
    pub transparency: &'a str,
    pub frames: &'a str,
    pub background: &'a str,
    pub error: &'a str,
}

/// 解析图片字节为元数据报告；不识别 / 截断的输入返回带 `error` 的报告。
pub fn parse_image_metadata(bytes: &[u8]) -> ImageMetaReport {
    if bytes.len() < 8 {
        return empty_report("文件过小或不是受支持的图片格式");
    }
    if bytes.get(..4) == Some(b"\x89PNG".as_slice()) {
        return parse_png(bytes);
    }
    if bytes.get(..2) == Some(b"\xFF\xD8".as_slice()) {
        return parse_jpeg(bytes);
    }
    if bytes.get(..4) == Some(b"RIFF".as_slice()) && bytes.get(8..12) == Some(b"WEBP".as_slice()) {
        return parse_webp(bytes);
    }
    if bytes
        .get(..6)
        .is_some_and(|magic| magic == b"GIF87a".as_slice() || magic == b"GIF89a".as_slice())
    {
        return parse_gif(bytes);
    }
    if bytes.get(..2) == Some(b"BM".as_slice()) {
        return parse_bmp(bytes);
    }
    empty_report("不是受支持的图片格式(支持 PNG / JPEG / WebP / GIF / BMP)")
}

/// 报告 → 纯文本（复制动作用），逐行 `Label: value`，格式与 TS `reportToText` 一致。
pub fn report_to_text(
    report: &ImageMetaReport,
    file_name: Option<&str>,
    file_size: Option<usize>,
    labels: &ReportLabels<'_>,
) -> String {
    let mut lines = Vec::new();

    if let Some(name) = file_name.filter(|name| !name.is_empty()) {
        lines.push(format!("{}: {name}", labels.file_name));
    }
    if let Some(size) = file_size {
        lines.push(format!("{}: {size} B", labels.file_size));
    }
    if report.format != ImageFormat::Unknown && !report.format_label.is_empty() {
        lines.push(format!("{}: {}", labels.format, report.format_label));
    }
    if let (Some(width), Some(height)) = (report.width, report.height) {
        lines.push(format!("{}: {width} × {height}", labels.dimensions));
    }
    if let Some(bit_depth) = report.bit_depth {
        lines.push(format!("{}: {bit_depth}", labels.bit_depth));
    }
    if let Some(color) = report
        .color_info
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        lines.push(format!("{}: {color}", labels.color));
    }
    if let Some(dpi) = report.dpi {
        lines.push(format!("{}: {dpi}", labels.dpi));
    }
    if let Some(interlaced) = report.interlaced {
        lines.push(format!("{}: {interlaced}", labels.interlaced));
    }
    if let Some(transparency) = report.transparency {
        lines.push(format!("{}: {transparency}", labels.transparency));
    }
    if let Some(frames) = report.frame_count {
        lines.push(format!("{}: {frames}", labels.frames));
    }
    if let Some(background) = report
        .background_color
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        lines.push(format!("{}: {background}", labels.background));
    }
    if let Some(error) = report.error.as_deref().filter(|value| !value.is_empty()) {
        lines.push(format!("{}: {error}", labels.error));
    }

    if !report.exif.is_empty() {
        lines.push(String::new());
        lines.push(format!("{}:", labels.exif));
        for entry in &report.exif {
            lines.push(format!("{}: {}", entry.name, entry.value));
        }
    }
    if !report.text_entries.is_empty() {
        lines.push(String::new());
        lines.push(format!("{}:", labels.text));
        for entry in &report.text_entries {
            lines.push(format!("{}: {}", entry.keyword, entry.text));
        }
    }
    if !report.png_chunks.is_empty() {
        lines.push(String::new());
        lines.push(format!("{}:", labels.chunks));
        for chunk in &report.png_chunks {
            lines.push(format!("{}: {} B", chunk.kind, chunk.bytes));
        }
    }

    lines.join("\n")
}

/// 解析失败时的兜底报告。
fn empty_report(error: &str) -> ImageMetaReport {
    ImageMetaReport {
        format_label: "-".to_string(),
        error: Some(error.to_string()),
        ..ImageMetaReport::default()
    }
}

/// 已识别格式的空报告骨架。
fn base_report(format: ImageFormat, format_label: &str) -> ImageMetaReport {
    ImageMetaReport {
        format,
        format_label: format_label.to_string(),
        ..ImageMetaReport::default()
    }
}

// ---------------------------------------------------------------------------
// 基础读取
// ---------------------------------------------------------------------------

fn bytes_at(bytes: &[u8], offset: usize, length: usize) -> Option<&[u8]> {
    let end = offset.checked_add(length)?;
    bytes.get(offset..end)
}

fn u16_at(bytes: &[u8], offset: usize, little_endian: bool) -> Option<u16> {
    let array: [u8; 2] = bytes_at(bytes, offset, 2)?.try_into().ok()?;
    Some(if little_endian {
        u16::from_le_bytes(array)
    } else {
        u16::from_be_bytes(array)
    })
}

fn u32_at(bytes: &[u8], offset: usize, little_endian: bool) -> Option<u32> {
    let array: [u8; 4] = bytes_at(bytes, offset, 4)?.try_into().ok()?;
    Some(if little_endian {
        u32::from_le_bytes(array)
    } else {
        u32::from_be_bytes(array)
    })
}

fn i32_at(bytes: &[u8], offset: usize, little_endian: bool) -> Option<i32> {
    let array: [u8; 4] = bytes_at(bytes, offset, 4)?.try_into().ok()?;
    Some(if little_endian {
        i32::from_le_bytes(array)
    } else {
        i32::from_be_bytes(array)
    })
}

/// 按 Latin-1 逐字节映射（与 TS 的 `String.fromCharCode` 口径一致）。
fn ascii(bytes: &[u8], start: usize, end: usize) -> String {
    let end = end.min(bytes.len());
    bytes.get(start..end).map_or_else(String::new, |slice| {
        slice.iter().map(|&byte| char::from(byte)).collect()
    })
}

/// 按 UTF-8 解码，非法序列替换为 U+FFFD（与 `TextDecoder` 一致）。
fn utf8_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn find_nul_from(bytes: &[u8], from: usize) -> usize {
    bytes
        .get(from..)
        .and_then(|rest| rest.iter().position(|&byte| byte == 0))
        .map_or(bytes.len(), |index| from + index)
}

fn find_nul(bytes: &[u8]) -> usize {
    find_nul_from(bytes, 0)
}

/// zlib 解压；数据损坏时返回 `None`，由调用方回退为占位文案。
fn inflate_zlib(data: &[u8]) -> Option<Vec<u8>> {
    let mut decoder = ZlibDecoder::new(data);
    let mut output = Vec::new();
    decoder.read_to_end(&mut output).ok()?;
    Some(output)
}

// ---------------------------------------------------------------------------
// PNG
// ---------------------------------------------------------------------------

fn parse_png(bytes: &[u8]) -> ImageMetaReport {
    let mut report = base_report(ImageFormat::Png, "PNG");
    let mut chunks = Vec::new();
    let mut texts = Vec::new();
    let mut palette: Vec<(u8, u8, u8)> = Vec::new();
    let mut png_color_type = 0u8;
    let mut pos = 8;

    while pos + 8 <= bytes.len() {
        let length = u32_at(bytes, pos, false).unwrap_or(0);
        let length_usize = usize::try_from(length).unwrap_or(usize::MAX);
        let kind = ascii(bytes, pos + 4, pos + 8);

        if length_usize > bytes.len() - pos - 8 {
            // chunk 长度越界：头部已解析的部分仍可用。
            report.error = Some("PNG 数据截断(chunk 越界)".to_string());
            break;
        }
        if chunks.len() >= MAX_PNG_CHUNKS {
            report.chunks_truncated = true;
            break;
        }

        chunks.push(PngChunk {
            kind: kind.clone(),
            bytes: length_usize,
        });
        let data = bytes
            .get(pos + 8..pos + 8 + length_usize)
            .unwrap_or_default();

        match kind.as_str() {
            "IHDR" if length >= 13 => {
                let width = u32_at(data, 0, false).unwrap_or(0);
                let height = u32_at(data, 4, false).unwrap_or(0);
                report.width = Some(i64::from(width));
                report.height = Some(i64::from(height));
                report.bit_depth = data.get(8).map(|&value| u32::from(value));
                let color_type = data.get(9).copied().unwrap_or(0);
                png_color_type = color_type;
                report.color_info = Some(
                    png_color_name(color_type)
                        .map_or_else(|| format!("Unknown ({color_type})"), str::to_string),
                );
                report.interlaced = data.get(12).map(|&value| value == 1);
                report.transparency = Some(matches!(color_type, 4 | 6));
            }
            "PLTE" => {
                for entry in data.chunks_exact(3) {
                    palette.push((entry[0], entry[1], entry[2]));
                }
            }
            "tRNS" => {
                // 存在 tRNS 即表示有透明色（调色板 / 灰度 / 真彩三种含义）。
                report.transparency = Some(true);
            }
            "acTL" if length >= 4 => {
                // APNG 动画控制块：前 4 字节是总帧数。
                let frames = u32_at(data, 0, false).unwrap_or(0);
                report.frame_count = Some(frames);
                report.animate = Some(frames > 1);
            }
            "bKGD" => {
                report.background_color = png_background_color(data, png_color_type, &palette);
            }
            "pHYs" if length >= 9 => {
                let pixels_per_meter = u32_at(data, 0, false).unwrap_or(0);
                if data.get(8) == Some(&1) && pixels_per_meter > 0 {
                    // 0.0254 = 254 / 10000，整数四舍五入避免浮点。
                    let dpi = (u64::from(pixels_per_meter) * 254 + 5_000) / 10_000;
                    report.dpi = u32::try_from(dpi).ok();
                }
            }
            "tEXt" => {
                let nul = find_nul(data);
                texts.push(PngTextEntry {
                    keyword: ascii(data, 0, nul),
                    text: ascii(data, nul.saturating_add(1), data.len()),
                    compressed: false,
                    language: None,
                });
            }
            "zTXt" => {
                let nul = find_nul(data);
                let payload = data.get(nul.saturating_add(1)..).unwrap_or_default();
                let method_ok = payload.first() == Some(&0);
                let text = if method_ok {
                    inflate_zlib(&payload[1..]).map_or_else(
                        || "(compressed)".to_string(),
                        |decompressed| utf8_text(&decompressed),
                    )
                } else {
                    "(compressed)".to_string()
                };
                texts.push(PngTextEntry {
                    keyword: ascii(data, 0, nul),
                    text,
                    compressed: true,
                    language: None,
                });
            }
            "iTXt" => {
                let nul = find_nul(data);
                let rest = data.get(nul.saturating_add(1)..).unwrap_or_default();
                if rest.len() >= 2 {
                    let compressed = rest[0] == 1;
                    let language_end = find_nul_from(rest, 2);
                    let language = ascii(rest, 2, language_end);
                    let translated_end = find_nul_from(rest, language_end.saturating_add(1));
                    let body = rest
                        .get(translated_end.saturating_add(1)..)
                        .unwrap_or_default();
                    let text = if compressed {
                        inflate_zlib(body).map_or_else(
                            || "(compressed)".to_string(),
                            |decompressed| utf8_text(&decompressed),
                        )
                    } else {
                        utf8_text(body)
                    };
                    texts.push(PngTextEntry {
                        keyword: ascii(data, 0, nul),
                        text,
                        compressed,
                        language: (!language.is_empty()).then_some(language),
                    });
                }
            }
            _ => {}
        }

        let is_iend = kind == "IEND";
        pos += 12 + length_usize;
        if is_iend {
            break;
        }
    }

    if report.width.is_none() && report.error.is_none() {
        report.error = Some("PNG IHDR 缺失或损坏".to_string());
    }
    report.png_chunks = chunks;
    report.text_entries = texts;
    report
}

/// PNG 颜色类型码 → 展示名。
const fn png_color_name(color_type: u8) -> Option<&'static str> {
    match color_type {
        0 => Some("Grayscale"),
        2 => Some("RGB"),
        3 => Some("Indexed"),
        4 => Some("Grayscale + Alpha"),
        6 => Some("RGBA"),
        _ => None,
    }
}

/// `bKGD` chunk → 展示色；索引色优先用 `PLTE` 解析成十六进制。
fn png_background_color(data: &[u8], color_type: u8, palette: &[(u8, u8, u8)]) -> Option<String> {
    match color_type {
        3 => {
            let index = usize::from(*data.first()?);
            Some(palette.get(index).map_or_else(
                || format!("Index {index}"),
                |&(red, green, blue)| format!("#{red:02x}{green:02x}{blue:02x}"),
            ))
        }
        0 | 4 => {
            let bytes: [u8; 2] = data.get(..2)?.try_into().ok()?;
            let gray = u16::from_be_bytes(bytes) >> 8;
            Some(format!("#{gray:02x}{gray:02x}{gray:02x}"))
        }
        2 | 6 => {
            let bytes: [u8; 6] = data.get(..6)?.try_into().ok()?;
            let red = u16::from_be_bytes([bytes[0], bytes[1]]) >> 8;
            let green = u16::from_be_bytes([bytes[2], bytes[3]]) >> 8;
            let blue = u16::from_be_bytes([bytes[4], bytes[5]]) >> 8;
            Some(format!("#{red:02x}{green:02x}{blue:02x}"))
        }
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// JPEG
// ---------------------------------------------------------------------------

fn parse_jpeg(bytes: &[u8]) -> ImageMetaReport {
    let mut report = base_report(ImageFormat::Jpeg, "JPEG");
    let mut pos = 2;

    while pos + 4 <= bytes.len() {
        if bytes[pos] != 0xFF {
            report.error = Some("JPEG 段结构损坏(非 marker 对齐)".to_string());
            break;
        }
        let marker = bytes[pos + 1];

        // 无长度字段的 marker：填充字节 / SOI / RSTn / TEM。
        if marker == 0xD8 || (0xD0..=0xD7).contains(&marker) || marker == 0x01 {
            pos += 2;
            continue;
        }
        if marker == 0xD9 {
            break;
        }

        let segment_length = usize::from(u16_at(bytes, pos + 2, false).unwrap_or(0));
        if segment_length < 2 || pos + 2 + segment_length > bytes.len() {
            if report.error.is_none() {
                report.error = Some("JPEG 数据截断".to_string());
            }
            break;
        }
        let segment = bytes
            .get(pos + 4..pos + 2 + segment_length)
            .unwrap_or_default();

        // APP0 JFIF 密度（单位：1=DPI，2=点/厘米）。
        if marker == 0xE0 && segment.len() >= 14 && segment.get(..5) == Some(b"JFIF\0".as_slice()) {
            let unit = segment[7];
            let density = u16::from_be_bytes([segment[8], segment[9]]);
            if density > 0 {
                match unit {
                    1 => report.dpi = Some(u32::from(density)),
                    2 => {
                        report.dpi = u32::try_from((u64::from(density) * 254 + 50) / 100).ok();
                    }
                    _ => {}
                }
            }
        }

        // APP1 EXIF 段损坏不致命：保留已解析部分。
        if marker == 0xE1
            && segment.len() > 6
            && segment.get(..6) == Some(b"Exif\0\0".as_slice())
            && let Ok(entries) = parse_tiff(&segment[6..])
        {
            report.exif.extend(entries);
        }

        if is_sof_marker(marker) && segment.len() >= 6 {
            let precision = segment[0];
            let height = u16::from_be_bytes([segment[1], segment[2]]);
            let width = u16::from_be_bytes([segment[3], segment[4]]);
            let components = segment[5];
            report.width = Some(i64::from(width));
            report.height = Some(i64::from(height));
            report.bit_depth = Some(u32::from(precision));
            report.color_info = Some(format!("{components} 分量"));
        }

        // SOS 起是熵编码字节流，不再有段结构。
        if marker == 0xDA {
            break;
        }
        pos += 2 + segment_length;
    }

    if report.width.is_none() && report.error.is_none() {
        report.error = Some("未找到 JPEG 帧头(SOF)".to_string());
    }
    report
}

/// SOF0/1/2/3/5/6/7/9/10/13/14/15：帧头 marker（排除 DHT 的 0xC4）。
const fn is_sof_marker(marker: u8) -> bool {
    matches!(marker, 0xC0..=0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF)
}

// ---------------------------------------------------------------------------
// TIFF / EXIF（JPEG APP1 与 WebP EXIF chunk 共用）
// ---------------------------------------------------------------------------

fn parse_tiff(tiff: &[u8]) -> Result<Vec<ExifEntry>, String> {
    if tiff.len() < 8 {
        return Err("TIFF 头过短".to_string());
    }
    let endian = tiff.get(..2).unwrap_or_default();
    let little_endian = if endian == b"II".as_slice() {
        true
    } else if endian == b"MM".as_slice() {
        false
    } else {
        return Err("TIFF 端序标记非法".to_string());
    };
    let ifd0_offset = usize::try_from(u32_at(tiff, 4, little_endian).unwrap_or(0)).unwrap_or(0);

    let mut entries = Vec::new();
    let mut visited = HashSet::new();
    read_ifd(
        tiff,
        little_endian,
        ifd0_offset,
        0,
        &mut visited,
        &mut entries,
    );
    Ok(entries)
}

/// 读取一个 IFD；只递归 `ExifSubIFD` 指针，偏移只处理一次以防环。
fn read_ifd(
    tiff: &[u8],
    little_endian: bool,
    ifd_offset: usize,
    depth: u8,
    visited: &mut HashSet<usize>,
    entries: &mut Vec<ExifEntry>,
) {
    if depth > 2
        || visited.contains(&ifd_offset)
        || ifd_offset.checked_add(2).is_none_or(|end| end > tiff.len())
    {
        return;
    }
    let Some(count) = u16_at(tiff, ifd_offset, little_endian) else {
        return;
    };
    if count > MAX_IFD_ENTRIES {
        return;
    }
    visited.insert(ifd_offset);

    for index in 0..usize::from(count) {
        let Some(base) = ifd_offset.checked_add(2) else {
            return;
        };
        let Some(relative) = index.checked_mul(12) else {
            return;
        };
        let Some(entry_offset) = base.checked_add(relative) else {
            return;
        };
        let Some(entry) = bytes_at(tiff, entry_offset, 12) else {
            return;
        };
        let Some(tag) = u16_at(entry, 0, little_endian) else {
            return;
        };
        let Some(kind) = u16_at(entry, 2, little_endian) else {
            return;
        };
        let Some(value_count) = u32_at(entry, 4, little_endian) else {
            return;
        };

        if tag == 0x8769 && kind == 4 && value_count == 1 {
            let pointer =
                usize::try_from(u32_at(entry, 8, little_endian).unwrap_or(0)).unwrap_or(0);
            read_ifd(tiff, little_endian, pointer, depth + 1, visited, entries);
            continue;
        }

        let Some(name) = exif_tag_name(tag) else {
            continue;
        };
        if value_count == 0 {
            continue;
        }
        if let Some(value) = render_tiff_value(
            tiff,
            little_endian,
            kind,
            value_count,
            tag,
            entry_offset + 8,
        ) {
            entries.push(ExifEntry {
                tag: format!("0x{tag:04x}"),
                name: name.to_string(),
                value,
            });
        }
    }
}

/// TIFF 条目值渲染：按类型取数并转字符串，未知类型返回 `None`。
fn render_tiff_value(
    tiff: &[u8],
    little_endian: bool,
    kind: u16,
    count: u32,
    tag: u16,
    value_field_offset: usize,
) -> Option<String> {
    let unit_size = match kind {
        1 | 2 | 7 => 1usize,
        3 => 2,
        4 | 9 => 4,
        5 => 8,
        _ => return None,
    };
    if count > MAX_TIFF_VALUE_COUNT {
        return None;
    }
    let count_usize = usize::try_from(count).ok()?;
    let total = unit_size.checked_mul(count_usize)?;

    // 值区总字节数 ≤ 4 内联，否则 value field 是相对 TIFF 起点的偏移。
    let data_offset = if total <= 4 {
        value_field_offset
    } else {
        let pointer = usize::try_from(u32_at(tiff, value_field_offset, little_endian)?).ok()?;
        if pointer.checked_add(total)? > tiff.len() {
            return None;
        }
        pointer
    };

    match kind {
        2 => {
            let end = data_offset.checked_add(count_usize)?.min(tiff.len());
            let slice = tiff.get(data_offset..end)?;
            let nul = slice
                .iter()
                .position(|&byte| byte == 0)
                .unwrap_or(slice.len());
            Some(utf8_text(&slice[..nul]))
        }
        3 => {
            let value = u16_at(tiff, data_offset, little_endian)?;
            if count_usize == 2 {
                let second = u16_at(tiff, data_offset + 2, little_endian)?;
                Some(format!("{value}/{second}"))
            } else {
                let text = if tag == 0x0112 {
                    orientation_name(value)
                        .map_or_else(|| value.to_string(), |name| format!("{value} ({name})"))
                } else {
                    value.to_string()
                };
                Some(text)
            }
        }
        4 => {
            if count_usize == 2 {
                let numerator = u32_at(tiff, data_offset, little_endian)?;
                let denominator = u32_at(tiff, data_offset + 4, little_endian)?;
                Some(format!("{numerator}/{denominator}"))
            } else {
                Some(u32_at(tiff, data_offset, little_endian)?.to_string())
            }
        }
        5 => {
            let numerator = u32_at(tiff, data_offset, little_endian)?;
            let denominator = u32_at(tiff, data_offset + 4, little_endian)?;
            Some(format!("{numerator}/{denominator}"))
        }
        7 => {
            let end = data_offset.checked_add(count_usize)?.min(tiff.len());
            Some(utf8_text(tiff.get(data_offset..end)?))
        }
        1 => {
            if count_usize == 1 {
                Some(tiff.get(data_offset).copied()?.to_string())
            } else {
                Some(format!("{count} bytes"))
            }
        }
        9 => Some(i32_at(tiff, data_offset, little_endian)?.to_string()),
        _ => None,
    }
}

/// EXIF 常见 tag 白名单（规范英文名即展示名，不进 i18n）。
const fn exif_tag_name(tag: u16) -> Option<&'static str> {
    match tag {
        0x010E => Some("ImageDescription"),
        0x010F => Some("Make"),
        0x0110 => Some("Model"),
        0x0112 => Some("Orientation"),
        0x011A => Some("XResolution"),
        0x011B => Some("YResolution"),
        0x0128 => Some("ResolutionUnit"),
        0x0131 => Some("Software"),
        0x0132 => Some("DateTime"),
        0x013B => Some("Artist"),
        0x8298 => Some("Copyright"),
        0x829A => Some("ExposureTime"),
        0x829D => Some("FNumber"),
        0x8827 => Some("ISOSpeedRatings"),
        0x9000 => Some("ExifVersion"),
        0x9003 => Some("DateTimeOriginal"),
        0x9004 => Some("DateTimeDigitized"),
        0x9201 => Some("ShutterSpeedValue"),
        0x9202 => Some("ApertureValue"),
        0x9204 => Some("ExposureBiasValue"),
        0x9207 => Some("MeteringMode"),
        0x9209 => Some("Flash"),
        0x920A => Some("FocalLength"),
        0xA002 => Some("PixelXDimension"),
        0xA003 => Some("PixelYDimension"),
        0xA432 => Some("ISO"),
        0xA433 => Some("ISOSpeed"),
        0xA434 => Some("ISOSpeedLatitudeyyy"),
        _ => None,
    }
}

/// Orientation 值 → 人类可读旋转描述（值保留原数字前缀）。
const fn orientation_name(value: u16) -> Option<&'static str> {
    match value {
        1 => Some("Normal"),
        2 => Some("Mirror horizontal"),
        3 => Some("Rotate 180"),
        4 => Some("Mirror vertical"),
        5 => Some("Mirror horizontal + rotate 270"),
        6 => Some("Rotate 90 CW"),
        7 => Some("Mirror horizontal + rotate 90"),
        8 => Some("Rotate 270 CW"),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// WebP
// ---------------------------------------------------------------------------

fn parse_webp(bytes: &[u8]) -> ImageMetaReport {
    let mut report = base_report(ImageFormat::Webp, "WebP");
    let riff_size = u32_at(bytes, 4, true).unwrap_or(0);
    let end = bytes.len().min(
        12usize
            .saturating_add(usize::try_from(riff_size).unwrap_or(usize::MAX))
            .saturating_add(4),
    );
    let mut pos = 12;
    let mut saw_image_chunk = false;

    while pos + 8 <= bytes.len() && pos + 8 <= end.saturating_add(7) {
        let fourcc = ascii(bytes, pos, pos + 4);
        let length = u32_at(bytes, pos + 4, true).unwrap_or(0);
        let length_usize = usize::try_from(length).unwrap_or(usize::MAX);
        if length_usize > bytes.len() - pos - 8 {
            if report.error.is_none() {
                report.error = Some("WebP 数据截断(chunk 越界)".to_string());
            }
            break;
        }
        let data = bytes
            .get(pos + 8..pos + 8 + length_usize)
            .unwrap_or_default();

        match fourcc.as_str() {
            "VP8 " => {
                // 有损：帧 tag(3B) + sync 9d012a(3B) + 尺寸 4B（LE32 bits0-13 宽 / bits16-29 高）。
                if data.len() >= 10
                    && data
                        .get(3..6)
                        .is_some_and(|sync| sync == b"\x9d\x01\x2a".as_slice())
                {
                    let value = u32_at(data, 6, true).unwrap_or(0);
                    report.width = Some(i64::from(value & 0x3FFF));
                    report.height = Some(i64::from((value >> 16) & 0x3FFF));
                    saw_image_chunk = true;
                }
            }
            "VP8L" => {
                // 无损：首字节 sig 0x2F + LE32(低 14 位宽 | 高 14 位高 | alpha 1 | version 3)。
                if data.len() >= 5 && data[0] == 0x2F {
                    let value = u32_at(data, 1, true).unwrap_or(0);
                    report.width = Some(i64::from((value & 0x3FFF) + 1));
                    report.height = Some(i64::from(((value >> 14) & 0x3FFF) + 1));
                    report.transparency = Some(((value >> 28) & 1) == 1);
                    saw_image_chunk = true;
                }
            }
            "VP8X" => {
                // 扩展格式：canvas 尺寸 = 3×24-bit LE（各减 1）。
                if data.len() >= 10 {
                    let width = 1
                        + (u32::from(data[4])
                            | (u32::from(data[5]) << 8)
                            | (u32::from(data[6]) << 16));
                    let height = 1
                        + (u32::from(data[7])
                            | (u32::from(data[8]) << 8)
                            | (u32::from(data[9]) << 16));
                    if !saw_image_chunk {
                        report.width = Some(i64::from(width));
                        report.height = Some(i64::from(height));
                    }
                    if data[0] & 0x10 != 0 {
                        report.transparency = Some(true);
                    }
                }
            }
            "EXIF" => {
                if let Ok(entries) = parse_tiff(data) {
                    report.exif.extend(entries);
                }
            }
            "ANMF" => {
                report.frame_count = Some(report.frame_count.unwrap_or(0) + 1);
                report.animate = Some(true);
            }
            _ => {}
        }

        // chunk 数据按偶数字节对齐：奇数长度补 1。
        pos += 8 + length_usize + (length_usize % 2);
    }

    if report.width.is_none() && report.error.is_none() {
        report.error = Some("未找到 WebP 图像数据(VP8/VP8L/VP8X)".to_string());
    }
    report
}

// ---------------------------------------------------------------------------
// GIF
// ---------------------------------------------------------------------------

fn parse_gif(bytes: &[u8]) -> ImageMetaReport {
    let mut report = base_report(ImageFormat::Gif, "GIF");
    if bytes.len() < 13 {
        report.error = Some("GIF 头截断".to_string());
        return report;
    }

    let width = u16_at(bytes, 6, true).unwrap_or(0);
    let height = u16_at(bytes, 8, true).unwrap_or(0);
    report.width = Some(i64::from(width));
    report.height = Some(i64::from(height));

    let flags = bytes[10];
    let global_color_table = if flags & 0x80 != 0 {
        2u32 << (flags & 0x07)
    } else {
        0
    };
    let background_index = bytes[11];
    let table_size = usize::try_from(global_color_table).unwrap_or(0);
    let background_offset = 13 + usize::from(background_index) * 3;
    if table_size > 0
        && global_color_table > u32::from(background_index)
        && background_offset + 3 <= bytes.len()
    {
        let red = bytes[background_offset];
        let green = bytes[background_offset + 1];
        let blue = bytes[background_offset + 2];
        report.background_color = Some(format!(
            "#{:06x}",
            (u32::from(red) << 16) | (u32::from(green) << 8) | u32::from(blue)
        ));
    }

    report.interlaced = None;
    report.frame_count = Some(0);
    let mut gce_transparent = false;
    let mut pos = 13 + table_size * 3;

    while pos < bytes.len() {
        match bytes[pos] {
            0x21 => {
                // 扩展：block id(1) + 长度前缀子块串。
                let label = bytes.get(pos + 1).copied();
                pos += 2;
                if label == Some(0xF9)
                    && bytes.get(pos) == Some(&4)
                    && bytes.get(pos + 1).is_some_and(|byte| byte & 1 == 1)
                {
                    gce_transparent = true;
                }
                while pos < bytes.len() && bytes[pos] != 0 {
                    pos += 1 + usize::from(bytes[pos]);
                }
                pos += 1;
            }
            0x2C => {
                report.frame_count = Some(report.frame_count.unwrap_or(0) + 1);
                if pos + 10 > bytes.len() {
                    break;
                }
                let descriptor_flags = bytes[pos + 9];
                pos += 10;
                if descriptor_flags & 0x80 != 0 {
                    // 局部色表：2 << (flags & 7) 个条目，每个 3 字节。
                    pos += 3 * (2usize << (descriptor_flags & 0x07));
                }
                if pos < bytes.len() {
                    pos += 1;
                    while pos < bytes.len() && bytes[pos] != 0 {
                        pos += 1 + usize::from(bytes[pos]);
                    }
                    pos += 1;
                } else {
                    report.error = Some("GIF 数据截断".to_string());
                    break;
                }
            }
            // 0x3B 结束符与未知块：无法安全前进，终止扫描（已得头部信息）。
            _ => break,
        }
    }

    report.animate = Some(report.frame_count.unwrap_or(0) > 1);
    report.transparency = Some(gce_transparent);
    report.color_info = Some(if global_color_table > 0 {
        format!("全局色表 {global_color_table} 色")
    } else {
        "无全局色表".to_string()
    });
    report.error = if width == 0 || height == 0 {
        Some("GIF 尺寸为 0".to_string())
    } else {
        None
    };
    report
}

// ---------------------------------------------------------------------------
// BMP
// ---------------------------------------------------------------------------

fn parse_bmp(bytes: &[u8]) -> ImageMetaReport {
    let mut report = base_report(ImageFormat::Bmp, "BMP");
    if bytes.len() < 54 {
        report.error = Some("BMP 头截断".to_string());
        return report;
    }

    let dib_size = u32_at(bytes, 14, true).unwrap_or(0);
    if dib_size < 40 {
        // BITMAPCOREHEADER(12B) 不支持本工具范围。
        report.error = Some(format!("不支持的 DIB 头大小({dib_size})"));
        return report;
    }

    let width = i32_at(bytes, 18, true).unwrap_or(0);
    let raw_height = i32_at(bytes, 22, true).unwrap_or(0);
    let bit_depth = u16_at(bytes, 28, true).unwrap_or(0);
    let compression = u32_at(bytes, 30, true).unwrap_or(0);

    report.width = Some(i64::from(width));
    report.height = Some(i64::from(raw_height).abs());
    report.bit_depth = Some(u32::from(bit_depth));
    let compression_name = bmp_compression_name(compression)
        .map_or_else(|| format!("Unknown ({compression})"), str::to_string);
    report.color_info = Some(format!(
        "{compression_name} · {}",
        if raw_height < 0 {
            "自顶向下"
        } else {
            "自底向上"
        }
    ));
    report
}

/// BMP 压缩方式码 → 展示名。
const fn bmp_compression_name(compression: u32) -> Option<&'static str> {
    match compression {
        0 => Some("BI_RGB"),
        1 => Some("BI_RLE8"),
        2 => Some("BI_RLE4"),
        3 => Some("BI_BITFIELDS"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use flate2::Compression;
    use flate2::write::ZlibEncoder;

    use super::*;

    fn png_chunk(kind: [u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(&u32::try_from(data.len()).unwrap().to_be_bytes());
        out.extend_from_slice(&kind);
        out.extend_from_slice(data);
        out.extend_from_slice(&[0; 4]); // CRC 不参与解析
        out
    }

    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(data).unwrap();
        encoder.finish().unwrap()
    }

    fn png_sample() -> Vec<u8> {
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&16u32.to_be_bytes());
        ihdr.extend_from_slice(&8u32.to_be_bytes());
        ihdr.extend_from_slice(&[8, 6, 0, 0, 0]);

        let mut phys = Vec::new();
        phys.extend_from_slice(&3780u32.to_be_bytes());
        phys.extend_from_slice(&3780u32.to_be_bytes());
        phys.push(1);

        let text = b"Software\0ZCode".to_vec();

        let mut ztxt = b"Comment\0".to_vec();
        ztxt.push(0);
        ztxt.extend_from_slice(&zlib("压缩文本".as_bytes()));

        let mut itxt = b"Title\0".to_vec();
        itxt.extend_from_slice(&[0, 0]);
        itxt.extend_from_slice(b"en\0");
        itxt.push(0);
        itxt.extend_from_slice(b"Hello");

        let mut bkgd = Vec::new();
        bkgd.extend_from_slice(&[0xFF, 0xFF, 0x00, 0x00, 0x00, 0x00]);
        let mut actl = Vec::new();
        actl.extend_from_slice(&3u32.to_be_bytes());
        actl.extend_from_slice(&0u32.to_be_bytes());

        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&png_chunk(*b"IHDR", &ihdr));
        png.extend_from_slice(&png_chunk(*b"pHYs", &phys));
        png.extend_from_slice(&png_chunk(*b"tEXt", &text));
        png.extend_from_slice(&png_chunk(*b"zTXt", &ztxt));
        png.extend_from_slice(&png_chunk(*b"iTXt", &itxt));
        png.extend_from_slice(&png_chunk(*b"bKGD", &bkgd));
        png.extend_from_slice(&png_chunk(*b"acTL", &actl));
        png.extend_from_slice(&png_chunk(*b"tRNS", &[]));
        png.extend_from_slice(&png_chunk(*b"IEND", &[]));
        png
    }

    #[test]
    fn parses_png_header_text_and_chunks() {
        let report = parse_image_metadata(&png_sample());

        assert_eq!(report.format, ImageFormat::Png);
        assert_eq!(report.format_label, "PNG");
        assert_eq!(report.width, Some(16));
        assert_eq!(report.height, Some(8));
        assert_eq!(report.bit_depth, Some(8));
        assert_eq!(report.color_info.as_deref(), Some("RGBA"));
        assert_eq!(report.interlaced, Some(false));
        assert_eq!(report.transparency, Some(true));
        assert_eq!(report.dpi, Some(96));
        assert_eq!(report.frame_count, Some(3));
        assert_eq!(report.animate, Some(true));
        assert_eq!(report.background_color.as_deref(), Some("#ff0000"));
        assert!(report.error.is_none());
        assert_eq!(report.png_chunks.len(), 9);
        assert_eq!(report.png_chunks[0].kind, "IHDR");
        assert_eq!(report.png_chunks[8].kind, "IEND");

        assert_eq!(report.text_entries.len(), 3);
        assert_eq!(report.text_entries[0].keyword, "Software");
        assert_eq!(report.text_entries[0].text, "ZCode");
        assert!(!report.text_entries[0].compressed);
        assert_eq!(report.text_entries[1].keyword, "Comment");
        assert_eq!(report.text_entries[1].text, "压缩文本");
        assert!(report.text_entries[1].compressed);
        assert_eq!(report.text_entries[2].keyword, "Title");
        assert_eq!(report.text_entries[2].text, "Hello");
        assert_eq!(report.text_entries[2].language.as_deref(), Some("en"));
    }

    #[test]
    fn marks_png_chunk_table_truncation() {
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        for _ in 0..MAX_PNG_CHUNKS + 5 {
            png.extend_from_slice(&png_chunk(*b"tEXt", b"a\0b"));
        }

        let report = parse_image_metadata(&png);
        assert_eq!(report.png_chunks.len(), MAX_PNG_CHUNKS);
        assert!(report.chunks_truncated);
        assert_eq!(report.error.as_deref(), Some("PNG IHDR 缺失或损坏"));
    }

    fn tiff_entry(out: &mut Vec<u8>, tag: u16, kind: u16, count: u32, value: [u8; 4]) {
        out.extend_from_slice(&tag.to_le_bytes());
        out.extend_from_slice(&kind.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&value);
    }

    fn tiff_sample() -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(b"II");
        out.extend_from_slice(&42u16.to_le_bytes());
        out.extend_from_slice(&8u32.to_le_bytes());

        // IFD0：4 条目，表尾 next-IFD 偏移。
        out.extend_from_slice(&4u16.to_le_bytes());
        tiff_entry(&mut out, 0x010F, 2, 6, 62u32.to_le_bytes()); // Make
        tiff_entry(&mut out, 0x0110, 2, 7, 68u32.to_le_bytes()); // Model
        tiff_entry(&mut out, 0x0112, 3, 1, [6, 0, 0, 0]); // Orientation
        tiff_entry(&mut out, 0x8769, 4, 1, 76u32.to_le_bytes()); // ExifSubIFD
        out.extend_from_slice(&0u32.to_le_bytes());

        out.extend_from_slice(b"Canon\0");
        out.extend_from_slice(b"EOS 5D\0");
        out.push(0); // 对齐

        // ExifSubIFD：5 条目。
        out.extend_from_slice(&5u16.to_le_bytes());
        tiff_entry(&mut out, 0x829A, 5, 1, 142u32.to_le_bytes()); // ExposureTime
        tiff_entry(&mut out, 0x829D, 5, 1, 150u32.to_le_bytes()); // FNumber
        tiff_entry(&mut out, 0x8827, 3, 1, [0x90, 0x01, 0, 0]); // ISOSpeedRatings = 400
        tiff_entry(&mut out, 0x9003, 2, 20, 158u32.to_le_bytes()); // DateTimeOriginal
        tiff_entry(&mut out, 0xA002, 4, 1, [16, 0, 0, 0]); // PixelXDimension
        out.extend_from_slice(&0u32.to_le_bytes());

        out.extend_from_slice(&1u32.to_le_bytes());
        out.extend_from_slice(&250u32.to_le_bytes());
        out.extend_from_slice(&28u32.to_le_bytes());
        out.extend_from_slice(&10u32.to_le_bytes());
        out.extend_from_slice(b"2024:01:02 03:04:05\0");
        out
    }

    fn jpeg_sample() -> Vec<u8> {
        let mut app1 = b"Exif\0\0".to_vec();
        app1.extend_from_slice(&tiff_sample());

        let mut jfif = b"JFIF\0".to_vec();
        jfif.extend_from_slice(&[1, 1]);
        jfif.push(1); // dots per inch
        jfif.extend_from_slice(&300u16.to_be_bytes());
        jfif.extend_from_slice(&300u16.to_be_bytes());
        jfif.extend_from_slice(&[0, 0]);

        let mut sof = vec![8];
        sof.extend_from_slice(&8u16.to_be_bytes());
        sof.extend_from_slice(&16u16.to_be_bytes());
        sof.push(3);
        sof.extend_from_slice(&[1, 0x11, 0, 2, 0x11, 0, 3, 0x11, 0]);

        let mut jpeg = vec![0xFF, 0xD8];
        jpeg.extend_from_slice(&[0xFF, 0xE0]);
        jpeg.extend_from_slice(&u16::try_from(jfif.len() + 2).unwrap().to_be_bytes());
        jpeg.extend_from_slice(&jfif);
        jpeg.extend_from_slice(&[0xFF, 0xE1]);
        jpeg.extend_from_slice(&u16::try_from(app1.len() + 2).unwrap().to_be_bytes());
        jpeg.extend_from_slice(&app1);
        jpeg.extend_from_slice(&[0xFF, 0xC0]);
        jpeg.extend_from_slice(&u16::try_from(sof.len() + 2).unwrap().to_be_bytes());
        jpeg.extend_from_slice(&sof);
        jpeg.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x02, 0xFF, 0xD9]);
        jpeg
    }

    fn exif_value<'a>(report: &'a ImageMetaReport, name: &str) -> Option<&'a str> {
        report
            .exif
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| entry.value.as_str())
    }

    #[test]
    fn parses_jpeg_sof_jfif_and_exif() {
        let report = parse_image_metadata(&jpeg_sample());

        assert_eq!(report.format, ImageFormat::Jpeg);
        assert_eq!(report.format_label, "JPEG");
        assert_eq!(report.width, Some(16));
        assert_eq!(report.height, Some(8));
        assert_eq!(report.bit_depth, Some(8));
        assert_eq!(report.color_info.as_deref(), Some("3 分量"));
        assert_eq!(report.dpi, Some(300));
        assert!(report.error.is_none());

        assert_eq!(exif_value(&report, "Make"), Some("Canon"));
        assert_eq!(exif_value(&report, "Model"), Some("EOS 5D"));
        assert_eq!(exif_value(&report, "Orientation"), Some("6 (Rotate 90 CW)"));
        assert_eq!(exif_value(&report, "ExposureTime"), Some("1/250"));
        assert_eq!(exif_value(&report, "FNumber"), Some("28/10"));
        assert_eq!(exif_value(&report, "ISOSpeedRatings"), Some("400"));
        assert_eq!(
            exif_value(&report, "DateTimeOriginal"),
            Some("2024:01:02 03:04:05")
        );
        assert_eq!(exif_value(&report, "PixelXDimension"), Some("16"));
        // ExifSubIFD 条目紧跟在 IFD0 指针条目之后。
        let names: Vec<&str> = report
            .exif
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(
            names,
            vec![
                "Make",
                "Model",
                "Orientation",
                "ExposureTime",
                "FNumber",
                "ISOSpeedRatings",
                "DateTimeOriginal",
                "PixelXDimension"
            ]
        );
    }

    fn webp_sample(width: u32, height: u32, alpha: bool) -> Vec<u8> {
        let mut value = (width - 1) | ((height - 1) << 14);
        if alpha {
            value |= 1 << 28;
        }
        let mut data = vec![0x2F];
        data.extend_from_slice(&value.to_le_bytes());

        let mut chunk = b"VP8L".to_vec();
        chunk.extend_from_slice(&u32::try_from(data.len()).unwrap().to_le_bytes());
        chunk.extend_from_slice(&data);
        if data.len() % 2 == 1 {
            chunk.push(0);
        }

        let mut body = b"WEBP".to_vec();
        body.extend_from_slice(&chunk);

        let mut out = b"RIFF".to_vec();
        out.extend_from_slice(&u32::try_from(body.len()).unwrap().to_le_bytes());
        out.extend_from_slice(&body);
        out
    }

    #[test]
    fn parses_webp_lossless_dimensions() {
        let report = parse_image_metadata(&webp_sample(16, 8, true));

        assert_eq!(report.format, ImageFormat::Webp);
        assert_eq!(report.format_label, "WebP");
        assert_eq!(report.width, Some(16));
        assert_eq!(report.height, Some(8));
        assert_eq!(report.transparency, Some(true));
        assert!(report.error.is_none());
    }

    fn gif_sample() -> Vec<u8> {
        let mut gif = b"GIF89a".to_vec();
        gif.extend_from_slice(&4u16.to_le_bytes());
        gif.extend_from_slice(&3u16.to_le_bytes());
        gif.push(0x80 | 0x01); // 全局色表，2 << 1 = 4 色
        gif.push(0);
        gif.push(0);
        gif.extend_from_slice(&[
            0xFF, 0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0xFF, 0xFF, 0xFF, 0xFF,
        ]);
        gif.push(0x2C);
        gif.extend_from_slice(&[0, 0, 0, 0, 4, 0, 3, 0, 0]);
        gif.push(2);
        gif.push(2);
        gif.extend_from_slice(&[0x4C, 0x01]);
        gif.push(0);
        gif.push(0x3B);
        gif
    }

    #[test]
    fn parses_gif_header_and_background() {
        let report = parse_image_metadata(&gif_sample());

        assert_eq!(report.format, ImageFormat::Gif);
        assert_eq!(report.width, Some(4));
        assert_eq!(report.height, Some(3));
        assert_eq!(report.background_color.as_deref(), Some("#ff0000"));
        assert_eq!(report.color_info.as_deref(), Some("全局色表 4 色"));
        assert_eq!(report.frame_count, Some(1));
        assert_eq!(report.animate, Some(false));
        assert_eq!(report.transparency, Some(false));
        assert!(report.error.is_none());
    }

    fn bmp_sample() -> Vec<u8> {
        let mut bmp = vec![0u8; 54];
        bmp[0] = b'B';
        bmp[1] = b'M';
        bmp[2..6].copy_from_slice(&54u32.to_le_bytes());
        bmp[10..14].copy_from_slice(&54u32.to_le_bytes());
        bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
        bmp[18..22].copy_from_slice(&7i32.to_le_bytes());
        bmp[22..26].copy_from_slice(&(-3i32).to_le_bytes());
        bmp[26..28].copy_from_slice(&1u16.to_le_bytes());
        bmp[28..30].copy_from_slice(&24u16.to_le_bytes());
        bmp[30..34].copy_from_slice(&0u32.to_le_bytes());
        bmp
    }

    #[test]
    fn parses_bmp_dimensions_and_compression() {
        let report = parse_image_metadata(&bmp_sample());

        assert_eq!(report.format, ImageFormat::Bmp);
        assert_eq!(report.width, Some(7));
        assert_eq!(report.height, Some(3));
        assert_eq!(report.bit_depth, Some(24));
        assert_eq!(report.color_info.as_deref(), Some("BI_RGB · 自顶向下"));
        assert!(report.error.is_none());
    }

    #[test]
    fn rejects_unsupported_or_tiny_input() {
        let report = parse_image_metadata(b"definitely not an image");
        assert_eq!(report.format, ImageFormat::Unknown);
        assert_eq!(
            report.error.as_deref(),
            Some("不是受支持的图片格式(支持 PNG / JPEG / WebP / GIF / BMP)")
        );

        let tiny = parse_image_metadata(b"PNG");
        assert!(tiny.error.as_deref().unwrap().contains("文件过小"));
    }

    #[test]
    fn report_to_text_matches_ts_layout() {
        let report = parse_image_metadata(&png_sample());
        let labels = ReportLabels {
            exif: "EXIF",
            text: "Text entries",
            chunks: "Chunk list",
            file_name: "Name",
            file_size: "Size",
            format: "Format",
            dimensions: "Dimensions",
            bit_depth: "Bit depth",
            color: "Color",
            dpi: "DPI",
            interlaced: "Interlaced",
            transparency: "Transparency",
            frames: "Frames",
            background: "Background",
            error: "Error",
        };
        let text = report_to_text(&report, Some("a.png"), Some(2048), &labels);

        assert!(text.starts_with("Name: a.png\nSize: 2048 B\nFormat: PNG"));
        assert!(text.contains("Dimensions: 16 × 8"));
        assert!(text.contains("Interlaced: false"));
        assert!(text.contains("\n\nText entries:\nSoftware: ZCode"));
        assert!(text.contains("\n\nChunk list:\nIHDR: 13 B"));
    }
}
