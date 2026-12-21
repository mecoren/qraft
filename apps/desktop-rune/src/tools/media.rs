//! 文件/图像/证书类工具实现（后台线程调用）。

use std::io::Cursor;
use std::path::Path;

use base64::Engine as _;
use image::ImageFormat;
use serde_json::Value;
use sha2::{Digest as _, Sha256};

use crate::i18n::{Lang, bi};
use crate::logic;
use crate::tools::{
    FolderCategoryStat, FolderExtensionStat, FolderLargestFile, FolderReport, FolderSearchFile,
    FolderSearchMatch, FolderSearchReport, FolderTextExtension, FolderTextMetrics, Outcome,
    Preview,
};
use qraft_runtime::net::ip_lookup;

type Values = std::collections::BTreeMap<&'static str, Value>;

fn param_str<'a>(values: &'a Values, key: &str) -> &'a str {
    values.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn param_usize(values: &Values, key: &str) -> usize {
    values
        .get(key)
        .and_then(Value::as_f64)
        .map_or(0, |value| value.max(0.0) as usize)
}

fn param_bool(values: &Values, key: &str) -> bool {
    values.get(key).and_then(Value::as_bool).unwrap_or(false)
}

/// 解析 `#rrggbb` / `#rgb` 背景色；非法值回退白色。
fn parse_background(value: &str) -> [u8; 3] {
    let hex = value.trim().trim_start_matches('#');
    let parse = |text: &str| u8::from_str_radix(text, 16).ok();
    match hex.len() {
        6 => [
            parse(&hex[0..2]).unwrap_or(255),
            parse(&hex[2..4]).unwrap_or(255),
            parse(&hex[4..6]).unwrap_or(255),
        ],
        3 => {
            let expand = |text: &str| {
                let digit = parse(text).unwrap_or(15);
                digit * 16 + digit
            };
            [expand(&hex[0..1]), expand(&hex[1..2]), expand(&hex[2..3])]
        }
        _ => [255, 255, 255],
    }
}

/// 把透明像素按背景色扁平化（JPEG/BMP 无 alpha 通道）。
fn flatten_to_rgb(image: &image::DynamicImage, background: [u8; 3]) -> image::RgbImage {
    let rgba = image.to_rgba8();
    let mut rgb = image::RgbImage::new(rgba.width(), rgba.height());
    for (x, y, pixel) in rgba.enumerate_pixels() {
        let alpha = u16::from(pixel[3]);
        let blend = |channel: u8, bg: u8| -> u8 {
            ((u16::from(channel) * alpha + u16::from(bg) * (255 - alpha)) / 255) as u8
        };
        rgb.put_pixel(
            x,
            y,
            image::Rgb([
                blend(pixel[0], background[0]),
                blend(pixel[1], background[1]),
                blend(pixel[2], background[2]),
            ]),
        );
    }
    rgb
}

#[allow(clippy::unnecessary_wraps)]
fn ok(text: impl Into<String>) -> Result<Outcome, String> {
    Ok(Outcome {
        text: text.into(),
        status: None,
        preview: Preview::None,
    })
}

pub fn read_input(file: Option<&Path>, input: &str) -> Result<Vec<u8>, String> {
    if let Some(path) = file {
        return std::fs::read(path).map_err(|error| format!("read {}: {error}", path.display()));
    }
    if input.trim().is_empty() {
        return Err("choose a file first / 请先选择文件".to_string());
    }
    Ok(input.as_bytes().to_vec())
}

fn file_name(file: Option<&Path>) -> String {
    file.and_then(Path::file_name)
        .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// 图片元数据（PNG/JPEG/WebP/GIF/BMP）。
pub fn image_metadata(file: Option<&Path>, input: &str) -> Result<Outcome, String> {
    let bytes = read_input(file, input)?;
    let report = logic::image_meta::parse_image_metadata(&bytes);
    let labels = logic::image_meta::ReportLabels {
        exif: "EXIF",
        text: "Text",
        chunks: "PNG chunks",
        file_name: "File",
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
    let text = logic::image_meta::report_to_text(
        &report,
        Some(file_name(file).as_str()),
        Some(bytes.len()),
        &labels,
    );
    let status = format!("{} B", bytes.len());
    let name = file_name(file);
    let preview = if name.is_empty() {
        Preview::None
    } else {
        Preview::File {
            bytes,
            name,
            filter: "Image",
            extensions: &["png", "jpg", "jpeg", "webp", "gif", "bmp"],
        }
    };
    Ok(Outcome {
        text,
        status: Some(status),
        preview,
    })
}

/// 图片转码（PNG / JPEG / WebP / BMP），支持等比缩放与透明背景扁平化。
pub fn image_convert(file: Option<&Path>, values: &Values) -> Result<Outcome, String> {
    let bytes = read_input(file, "")?;
    let mut image = image::load_from_memory(&bytes).map_err(|error| error.to_string())?;
    let (source_width, source_height) = (image.width(), image.height());
    let mut target_width = param_usize(values, "width");
    let mut target_height = param_usize(values, "height");
    // 显式宽度/高度优先；未指定时按百分比缩放（默认 100% 保持原尺寸）。
    if target_width == 0 && target_height == 0 {
        let scale = values
            .get("scale")
            .and_then(Value::as_f64)
            .map_or(100.0, |value| value.clamp(10.0, 200.0));
        if (scale - 100.0).abs() > f64::EPSILON {
            target_width = ((f64::from(source_width) * scale / 100.0).round() as usize).max(1);
            target_height = ((f64::from(source_height) * scale / 100.0).round() as usize).max(1);
        }
    }
    if target_width > 0 || target_height > 0 {
        if target_width == 0 {
            target_width = ((f64::from(source_width) * target_height as f64
                / f64::from(source_height))
            .round() as usize)
                .max(1);
        } else if target_height == 0 {
            target_height = ((f64::from(source_height) * target_width as f64
                / f64::from(source_width))
            .round() as usize)
                .max(1);
        }
        image = image.resize_exact(
            u32::try_from(target_width).unwrap_or(source_width),
            u32::try_from(target_height).unwrap_or(source_height),
            image::imageops::FilterType::Lanczos3,
        );
    }
    let (width, height) = (image.width(), image.height());
    let format = param_str(values, "format");
    let quality = param_usize(values, "quality").clamp(1, 100) as u8;
    let background = parse_background(param_str(values, "background"));
    let (encoded, extension, filter, extensions): (
        Vec<u8>,
        &str,
        &'static str,
        &'static [&'static str],
    ) = match format {
        "jpeg" => {
            let rgb = flatten_to_rgb(&image, background);
            let mut cursor = Cursor::new(Vec::new());
            let mut encoder =
                image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, quality);
            encoder
                .encode_image(&rgb)
                .map_err(|error| error.to_string())?;
            (cursor.into_inner(), "jpg", "JPEG image", &["jpg", "jpeg"])
        }
        "webp" => {
            let rgba = image.to_rgba8();
            let mut cursor = Cursor::new(Vec::new());
            let mut encoder = image_webp::WebPEncoder::new(&mut cursor);
            let mut params = image_webp::EncoderParams::default();
            params.use_lossy = true;
            params.lossy_quality = quality;
            encoder.set_params(params);
            encoder
                .encode(rgba.as_raw(), width, height, image_webp::ColorType::Rgba8)
                .map_err(|error| error.to_string())?;
            (cursor.into_inner(), "webp", "WebP image", &["webp"])
        }
        "bmp" => {
            let rgb = flatten_to_rgb(&image, background);
            let mut cursor = Cursor::new(Vec::new());
            rgb.write_to(&mut cursor, ImageFormat::Bmp)
                .map_err(|error| error.to_string())?;
            (cursor.into_inner(), "bmp", "BMP image", &["bmp"])
        }
        _ => {
            let mut cursor = Cursor::new(Vec::new());
            image
                .write_to(&mut cursor, ImageFormat::Png)
                .map_err(|error| error.to_string())?;
            (cursor.into_inner(), "png", "PNG image", &["png"])
        }
    };
    let name = format!("converted.{extension}");
    Ok(Outcome {
        text: format!(
            "{} × {} → {} × {}\n{} B → {} B\nFormat: {extension}",
            source_width,
            source_height,
            width,
            height,
            bytes.len(),
            encoded.len()
        ),
        status: Some(format!("{} B", encoded.len())),
        preview: Preview::File {
            bytes: encoded,
            name,
            filter,
            extensions,
        },
    })
}

/// PNG 压缩：无损走 oxipng，有损走中位切分调色板量化。
pub fn png_compress(file: Option<&Path>, values: &Values) -> Result<Outcome, String> {
    let bytes = read_input(file, "")?;
    if param_str(values, "mode") == "lossy" {
        let colors = param_usize(values, "colors").clamp(2, 255) as u8;
        let dither = param_bool(values, "dither");
        let (optimized, used) = logic::png_quant::compress_lossy(&bytes, colors, dither)?;
        let saved = bytes.len().saturating_sub(optimized.len());
        let percent = if bytes.is_empty() {
            0.0
        } else {
            saved as f64 / bytes.len() as f64 * 100.0
        };
        return Ok(Outcome {
            text: format!(
                "Mode: lossy\nColors: {used}\nOriginal: {} B\nOptimized: {} B\nSaved: {} B ({percent:.1}%)",
                bytes.len(),
                optimized.len(),
                saved
            ),
            status: Some(format!("-{percent:.1}%")),
            preview: Preview::File {
                bytes: optimized,
                name: "optimized.png".to_string(),
                filter: "PNG image",
                extensions: &["png"],
            },
        });
    }
    let level = param_usize(values, "level").clamp(1, 6) as u8;
    let optimized = oxipng::optimize_from_memory(&bytes, &oxipng::Options::from_preset(level))
        .map_err(|error| error.to_string())?;
    let saved = bytes.len().saturating_sub(optimized.len());
    let percent = if bytes.is_empty() {
        0.0
    } else {
        saved as f64 / bytes.len() as f64 * 100.0
    };
    Ok(Outcome {
        text: format!(
            "Mode: lossless\nOriginal: {} B\nOptimized: {} B\nSaved: {} B ({percent:.1}%)",
            bytes.len(),
            optimized.len(),
            saved
        ),
        status: Some(format!("-{percent:.1}%")),
        preview: Preview::File {
            bytes: optimized,
            name: "optimized.png".to_string(),
            filter: "PNG image",
            extensions: &["png"],
        },
    })
}

/// 文件夹/文件分析：scan（统计）/ search（内容搜索）/ file（单文件解析）。
pub fn folder_analyze(
    file: Option<&Path>,
    values: &Values,
    control: &crate::tools::run::RunControl,
) -> Result<Outcome, String> {
    folder_analyze_with_report(file, values, control).0
}

/// 同 [`folder_analyze`]，同时返回扫描/搜索的结构化报告（文件模式无报告）。
pub fn folder_analyze_with_report(
    file: Option<&Path>,
    values: &Values,
    control: &crate::tools::run::RunControl,
) -> (Result<Outcome, String>, Option<FolderReport>) {
    let Some(root) = file else {
        return (
            Err("choose a folder first / 请先选择文件夹".to_string()),
            None,
        );
    };
    match param_str(values, "mode") {
        "file" => folder_inspect(root, values),
        "search" => match folder_search(root, values, control) {
            Ok((outcome, report)) => (Ok(outcome), Some(report)),
            Err(error) => (Err(error), None),
        },
        _ => match folder_scan(root, values, control) {
            Ok((outcome, report)) => (Ok(outcome), Some(report)),
            Err(error) => (Err(error), None),
        },
    }
}

/// 采样前 8 KB 是否含 NUL 字节（文本指标跳过二进制）。
fn looks_binary(bytes: &[u8]) -> bool {
    bytes.iter().take(8192).any(|byte| *byte == 0)
}

/// 是否隐藏条目：点前缀或 Windows 隐藏属性（`include_hidden` 关闭时跳过）。
fn is_hidden_entry(entry: &walkdir::DirEntry) -> bool {
    if entry.file_name().to_string_lossy().starts_with('.') {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        if let Ok(metadata) = entry.metadata() {
            // FILE_ATTRIBUTE_HIDDEN = 0x2
            return metadata.file_attributes() & 0x2 != 0;
        }
    }
    false
}

/// 预扫描条目数：进度百分比估算；每 4096 项检查一次取消。
fn count_entries(
    root: &Path,
    depth: usize,
    control: &crate::tools::run::RunControl,
    filter: impl Fn(&walkdir::DirEntry) -> bool,
) -> Result<usize, String> {
    let mut count = 0usize;
    for (index, entry) in walkdir::WalkDir::new(root)
        .max_depth(depth)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .enumerate()
    {
        if index.is_multiple_of(4096) && control.cancelled() {
            return Err(crate::tools::run::CANCELLED.to_string());
        }
        if filter(&entry) {
            count += 1;
        }
    }
    Ok(count.max(1))
}

/// scan：目录数、文件数、总大小、分类/扩展名占比、文本指标与最大文件。
fn folder_scan(
    root: &Path,
    values: &Values,
    control: &crate::tools::run::RunControl,
) -> Result<(Outcome, FolderReport), String> {
    use std::collections::BTreeMap;
    let started = std::time::Instant::now();
    let depth = param_usize(values, "depth").clamp(1, 64);
    let mode = param_str(values, "categories");
    let mut files = 0_u64;
    let mut dirs = 0_u64;
    let mut total = 0_u64;
    let mut categories = BTreeMap::<&'static str, (u64, u64)>::new();
    let mut by_extension = BTreeMap::<String, (u64, u64)>::new();
    let mut text_by_ext = BTreeMap::<String, (u64, u64, u64)>::new();
    let mut files_analyzed = 0_u64;
    let mut files_skipped_large = 0_u64;
    let mut files_skipped_binary = 0_u64;
    let mut text_lines = 0_u64;
    let mut text_words = 0_u64;
    let mut text_chars = 0_u64;
    let mut largest: Vec<(u64, std::path::PathBuf)> = Vec::new();
    let include_hidden = param_bool(values, "include_hidden");
    // 先估算条目总数，进度条按已处理条目推进（大目录不再恒为 0%）。
    let estimated = count_entries(root, depth, control, |entry| {
        include_hidden || entry.depth() == 0 || !is_hidden_entry(entry)
    })?;
    let walker = walkdir::WalkDir::new(root)
        .max_depth(depth)
        .follow_links(false);
    for (index, entry) in walker
        .into_iter()
        .filter_entry(|entry| include_hidden || entry.depth() == 0 || !is_hidden_entry(entry))
        .filter_map(Result::ok)
        .enumerate()
    {
        if index.is_multiple_of(8) {
            if control.cancelled() {
                return Err(crate::tools::run::CANCELLED.to_string());
            }
            control.set_progress(((index * 100) / estimated).min(99) as u8);
        }
        let is_dir = entry.file_type().is_dir();
        if is_dir {
            if entry.depth() > 0 {
                dirs += 1;
            }
            continue;
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        let size = metadata.len();
        files += 1;
        total += size;
        let category = category_of(entry.path());
        let bucket = categories.entry(category).or_insert((0, 0));
        bucket.0 += 1;
        bucket.1 += size;
        let ext = entry
            .path()
            .extension()
            .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        let ext_bucket = by_extension.entry(ext.clone()).or_insert((0, 0));
        ext_bucket.0 += 1;
        ext_bucket.1 += size;
        if size > 2 * 1024 * 1024 {
            files_skipped_large += 1;
        } else if let Ok(bytes) = std::fs::read(entry.path()) {
            if looks_binary(&bytes) {
                files_skipped_binary += 1;
            } else {
                let text = String::from_utf8_lossy(&bytes);
                let lines_count = text.lines().count() as u64;
                let words_count = text.split_whitespace().count() as u64;
                let chars_count = text.chars().count() as u64;
                files_analyzed += 1;
                text_lines += lines_count;
                text_words += words_count;
                text_chars += chars_count;
                let text_bucket = text_by_ext.entry(ext).or_insert((0, 0, 0));
                text_bucket.0 += 1;
                text_bucket.1 += lines_count;
                text_bucket.2 += words_count;
            }
        }
        largest.push((size, entry.path().to_path_buf()));
    }
    largest.sort_by_key(|entry| std::cmp::Reverse(entry.0));
    let mut lines = vec![
        format!("Root: {}", root.display()),
        format!("Files: {files}"),
        format!("Directories: {dirs}"),
        format!("Total: {}", format_bytes(total)),
        String::new(),
        "By category:".to_string(),
    ];
    for (name, (count, bytes)) in &categories {
        if mode == "code" && *name != "Code" {
            continue;
        }
        if mode == "data" && *name != "Data" {
            continue;
        }
        lines.push(format!(
            "  {name:<10} {:>6} files  {:>10}  ({:.1}%)",
            count,
            format_bytes(*bytes),
            if total == 0 {
                0.0
            } else {
                *bytes as f64 / total as f64 * 100.0
            }
        ));
    }
    lines.push(String::new());
    lines.push("Largest files:".to_string());
    for (size, path) in largest.iter().take(20) {
        lines.push(format!(
            "  {:>10}  {}",
            format_bytes(*size),
            path.strip_prefix(root).unwrap_or(path).display()
        ));
    }
    let mut category_stats: Vec<FolderCategoryStat> = categories
        .iter()
        .map(|(name, (count, bytes))| FolderCategoryStat {
            category: (*name).to_string(),
            files: *count,
            bytes: *bytes,
        })
        .collect();
    category_stats.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.category.cmp(&b.category)));
    let mut extension_stats: Vec<FolderExtensionStat> = by_extension
        .into_iter()
        .map(|(ext, (count, bytes))| FolderExtensionStat {
            ext,
            files: count,
            bytes,
        })
        .collect();
    extension_stats.sort_by(|a, b| b.bytes.cmp(&a.bytes).then(a.ext.cmp(&b.ext)));
    let text_extensions: Vec<FolderTextExtension> = text_by_ext
        .into_iter()
        .map(|(ext, (count, lines, words))| FolderTextExtension {
            ext,
            files: count,
            lines,
            words,
        })
        .collect();
    let report = FolderReport {
        mode: "scan".to_string(),
        root: root.display().to_string(),
        total_files: files,
        total_dirs: dirs,
        total_bytes: total,
        elapsed_ms: started.elapsed().as_millis() as u64,
        by_category: category_stats,
        by_extension: extension_stats,
        text_metrics: FolderTextMetrics {
            files_analyzed,
            files_skipped_large,
            files_skipped_binary,
            lines: text_lines,
            words: text_words,
            chars: text_chars,
            by_extension: text_extensions,
        },
        largest_files: largest
            .iter()
            .take(20)
            .map(|(size, path)| FolderLargestFile {
                path: path
                    .strip_prefix(root)
                    .unwrap_or(path)
                    .display()
                    .to_string(),
                bytes: *size,
            })
            .collect(),
        search: None,
        file: None,
    };
    Ok((
        Outcome {
            text: lines.join("\n"),
            status: Some(format!("{files} files · {}", format_bytes(total))),
            preview: Preview::None,
        },
        report,
    ))
}

/// search：跨文本文件内容搜索（普通串/正则，按文件分组返回命中）。
fn folder_search(
    root: &Path,
    values: &Values,
    control: &crate::tools::run::RunControl,
) -> Result<(Outcome, FolderReport), String> {
    let started = std::time::Instant::now();
    let pattern = param_str(values, "pattern");
    if pattern.trim().is_empty() {
        return Err("search pattern must not be empty / 搜索内容不能为空".to_string());
    }
    let is_regex = param_bool(values, "is_regex");
    let case_insensitive = param_bool(values, "case_insensitive");
    let escaped;
    let expression = if is_regex {
        pattern
    } else {
        escaped = regex::escape(pattern);
        &escaped
    };
    let mut builder = regex::RegexBuilder::new(expression);
    builder.case_insensitive(case_insensitive);
    let matcher = builder
        .build()
        .map_err(|error| format!("regex compile error: {error}"))?;
    let extensions: Vec<String> = param_str(values, "extensions")
        .split(',')
        .map(|value| value.trim().trim_start_matches('.').to_ascii_lowercase())
        .filter(|value| !value.is_empty())
        .collect();
    let depth = param_usize(values, "depth").clamp(1, 64);
    let include_hidden = param_bool(values, "include_hidden");
    // 先估算候选文件数（扩展名过滤同扫描口径），进度按已扫描文件推进。
    let estimated = count_entries(root, depth, control, |entry| {
        (include_hidden || entry.depth() == 0 || !is_hidden_entry(entry))
            && entry.file_type().is_file()
            && (extensions.is_empty()
                || entry.path().extension().is_some_and(|extension| {
                    extensions
                        .iter()
                        .any(|allowed| extension.to_string_lossy().eq_ignore_ascii_case(allowed))
                }))
    })?;
    let mut hits = Vec::new();
    let mut results: Vec<FolderSearchFile> = Vec::new();
    let mut files_with_matches = 0usize;
    let mut files_scanned = 0usize;
    let mut files_skipped_large = 0usize;
    'walker: for entry in walkdir::WalkDir::new(root)
        .max_depth(depth)
        .follow_links(false)
        .into_iter()
        .filter_entry(|entry| include_hidden || entry.depth() == 0 || !is_hidden_entry(entry))
        .filter_map(Result::ok)
    {
        if control.cancelled() {
            return Err(crate::tools::run::CANCELLED.to_string());
        }
        if !entry.file_type().is_file() {
            continue;
        }
        files_scanned += 1;
        if files_scanned.is_multiple_of(8) {
            control.set_progress(((files_scanned * 100) / estimated).min(99) as u8);
        }
        if !extensions.is_empty()
            && !entry.path().extension().is_some_and(|extension| {
                extensions
                    .iter()
                    .any(|allowed| extension.to_string_lossy().eq_ignore_ascii_case(allowed))
            })
        {
            continue;
        }
        let Ok(metadata) = entry.metadata() else {
            continue;
        };
        if metadata.len() > 2 * 1024 * 1024 {
            files_skipped_large += 1;
            continue;
        }
        let Ok(text) = std::fs::read_to_string(entry.path()) else {
            continue;
        };
        let relative = entry
            .path()
            .strip_prefix(root)
            .unwrap_or_else(|_| entry.path())
            .display()
            .to_string();
        let mut file_matches: Vec<FolderSearchMatch> = Vec::new();
        let mut counted = false;
        for (line_index, line) in text.lines().enumerate() {
            for found in matcher.find_iter(line) {
                if !counted {
                    files_with_matches += 1;
                    counted = true;
                }
                let column = line[..found.start()].chars().count() + 1;
                let preview = line.trim().to_string();
                hits.push(format!(
                    "{relative}:{}:{}: {preview}",
                    line_index + 1,
                    column
                ));
                file_matches.push(FolderSearchMatch {
                    line: line_index + 1,
                    column,
                    preview,
                });
                if hits.len() >= 200 {
                    results.push(FolderSearchFile {
                        path: relative,
                        match_count: file_matches.len(),
                        matches: file_matches,
                    });
                    break 'walker;
                }
            }
        }
        if !file_matches.is_empty() {
            results.push(FolderSearchFile {
                path: relative,
                match_count: file_matches.len(),
                matches: file_matches,
            });
        }
    }
    let match_count = hits.len();
    let mut lines = vec![
        format!("Root: {}", root.display()),
        format!("Pattern: {pattern}"),
        format!("Matches: {match_count} in {files_with_matches} files ({files_scanned} scanned)"),
        String::new(),
    ];
    lines.extend(hits);
    let report = FolderReport {
        mode: "search".to_string(),
        root: root.display().to_string(),
        elapsed_ms: started.elapsed().as_millis() as u64,
        search: Some(FolderSearchReport {
            pattern: pattern.to_string(),
            is_regex,
            case_insensitive,
            total_matches: match_count,
            files_with_matches,
            files_scanned,
            files_skipped_large,
            results,
        }),
        ..FolderReport::default()
    };
    Ok((
        Outcome {
            status: Some(format!("{match_count} matches")),
            text: lines.join("\n"),
            preview: Preview::None,
        },
        report,
    ))
}

/// 从核心工具 `mode=file` 的 `extra` 解析结构化单文件报告。
fn parse_file_report(extra: &Value) -> Option<crate::tools::FolderFileReport> {
    let text = |key: &str| extra.get(key).and_then(Value::as_str).map(str::to_string);
    let number = |key: &str| extra.get(key).and_then(Value::as_u64);
    Some(crate::tools::FolderFileReport {
        path: text("path")?,
        category: text("category").unwrap_or_else(|| "other".to_string()),
        magic: text("magic"),
        size_bytes: number("size_bytes")?,
        is_text: extra
            .get("is_text")
            .and_then(Value::as_bool)
            .unwrap_or(false),
        encoding: text("encoding"),
        lines: number("lines"),
        words: number("words"),
        chars: number("chars"),
        sha256: text("sha256")?,
        preview: extra
            .get("preview")
            .and_then(Value::as_array)
            .map(|lines| {
                lines
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default(),
    })
}

/// file：单文件解析（魔数/编码/行字数/SHA-256，复用 qraft-core 实现）。
fn folder_inspect(path: &Path, values: &Values) -> (Result<Outcome, String>, Option<FolderReport>) {
    if !path.is_file() {
        return (
            Err("file mode requires a single file / 单文件模式需要选择文件".to_string()),
            None,
        );
    }
    let mut params = std::collections::HashMap::new();
    params.insert("mode".to_string(), Value::String("file".to_string()));
    params.insert(
        "include_hidden".to_string(),
        Value::Bool(param_bool(values, "include_hidden")),
    );
    let output = match crate::tools::backend::run(
        "folder_analyzer",
        None,
        Some(&path.display().to_string()),
        params,
    ) {
        Ok(output) => output,
        Err(error) => return (Err(error), None),
    };
    let file_report = output.extra.as_ref().and_then(parse_file_report);
    let mut text = output.text;
    if let Some(extra) = &output.extra {
        text.push_str("\n\n");
        text.push_str(&serde_json::to_string_pretty(extra).unwrap_or_else(|_| extra.to_string()));
    }
    let size = std::fs::metadata(path).map_or(0, |meta| meta.len());
    let report = file_report.map(|file| FolderReport {
        mode: "file".to_string(),
        root: path.display().to_string(),
        file: Some(file),
        ..FolderReport::default()
    });
    (
        Ok(Outcome {
            text,
            status: Some(format!("{size} B")),
            preview: Preview::None,
        }),
        report,
    )
}

fn category_of(path: &Path) -> &'static str {
    let extension = path
        .extension()
        .map(|extension| extension.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    match extension.as_str() {
        "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "go" | "java" | "c" | "h" | "cpp" | "cs"
        | "html" | "css" | "scss" => "Code",
        "json" | "yaml" | "yml" | "toml" | "xml" | "csv" | "sql" | "db" | "sqlite" => "Data",
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "svg" | "mp4" | "mov" | "webm"
        | "mp3" | "wav" => "Media",
        "md" | "txt" | "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" => "Docs",
        _ => "Other",
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.2} {}", UNITS[unit])
    }
}

/// X.509 证书解码（PEM/DER）。
pub fn certificate(file: Option<&Path>, input: &str) -> Result<Outcome, String> {
    let bytes = read_input(file, input)?;
    let (der, label) = pem_or_der(&bytes)?;
    let (_, certificate) = x509_parser::parse_x509_certificate(&der)
        .map_err(|error| format!("certificate parse failed: {error}"))?;
    let fingerprint = Sha256::digest(&der);
    let fingerprint = fingerprint
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(":");
    let mut lines = vec![
        format!("PEM label: {label}"),
        format!("Subject: {}", certificate.subject()),
        format!("Issuer: {}", certificate.issuer()),
        format!("Serial: {}", certificate.raw_serial_as_string()),
        format!("Version: v{}", certificate.version().0 + 1),
        format!(
            "Not before: {}",
            certificate.validity().not_before.to_datetime()
        ),
        format!(
            "Not after:  {}",
            certificate.validity().not_after.to_datetime()
        ),
        format!(
            "Signature:  {}",
            certificate.signature_algorithm.algorithm.to_id_string()
        ),
        format!(
            "Public key: {} ({} bits)",
            certificate.public_key().algorithm.algorithm.to_id_string(),
            certificate.public_key().subject_public_key.data.len() * 8
        ),
        format!("SHA-256:    {fingerprint}"),
    ];
    if let Ok(Some(san)) = certificate.subject_alternative_name() {
        for name in &san.value.general_names {
            lines.push(format!("SAN: {name}"));
        }
    }
    Ok(Outcome {
        text: lines.join("\n"),
        status: Some(format!("{} B DER", der.len())),
        preview: Preview::None,
    })
}

/// 公钥解码（SPKI 公钥，或 PKCS#8 / PKCS#1 / SEC1 私钥元数据；不输出私钥材料）。
pub fn public_key(file: Option<&Path>, input: &str) -> Result<Outcome, String> {
    use x509_parser::prelude::*;
    use x509_parser::x509::SubjectPublicKeyInfo;

    let bytes = read_input(file, input)?;
    let (der, label) = pem_or_der(&bytes)?;
    let fingerprint = Sha256::digest(&der);
    let fingerprint = fingerprint
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(":");
    let (_, spki) = match SubjectPublicKeyInfo::from_der(&der) {
        Ok(parsed) => parsed,
        Err(spki_error) => {
            let private = parse_private_key(&der, &label).map_err(|private_error| {
                format!("public key parse failed: {spki_error}; {private_error}")
            })?;
            let lines = [
                format!("PEM label: {label}"),
                format!("Key kind: Private key ({})", private.format),
                format!("Algorithm: {}", private.algorithm),
                format!("Key type: {}", private.kind),
                format!("Key size: {} bits", private.bits),
                format!("SHA-256: {fingerprint}"),
            ];
            return Ok(Outcome {
                text: lines.join("\n"),
                status: Some(format!("{} B DER", der.len())),
                preview: Preview::None,
            });
        }
    };
    let algorithm = spki.algorithm.algorithm.to_id_string();
    let rsa = algorithm == "1.2.840.113549.1.1.1";
    let ec = algorithm == "1.2.840.10045.2.1";
    let bits = if rsa {
        rsa_modulus_bits(spki.subject_public_key.data.as_ref())
            .unwrap_or(spki.subject_public_key.data.len() * 8)
    } else {
        spki.subject_public_key.data.len() * 8
    };
    let lines = vec![
        format!("PEM label: {label}"),
        "Key kind: Public key (SPKI)".to_string(),
        format!("Algorithm: {algorithm}"),
        format!("Key size: {bits} bits"),
        format!("RSA: {rsa}"),
        format!("EC: {ec}"),
        format!("SHA-256: {fingerprint}"),
        String::new(),
        "DER (base64):".to_string(),
        base64::engine::general_purpose::STANDARD.encode(&der),
    ];
    Ok(Outcome {
        text: lines.join("\n"),
        status: Some(format!("{} B DER", der.len())),
        preview: Preview::None,
    })
}

struct PrivateKeyMeta {
    format: &'static str,
    algorithm: String,
    kind: &'static str,
    bits: usize,
}

fn parse_private_key(der: &[u8], label: &str) -> Result<PrivateKeyMeta, String> {
    let upper = label.trim().to_ascii_uppercase();
    if upper.contains("ENCRYPTED") {
        return Err("encrypted private keys are not supported".to_string());
    }
    if upper.contains("RSA PRIVATE KEY") {
        return parse_pkcs1(der, "PKCS#1");
    }
    if upper.contains("EC PRIVATE KEY") {
        return parse_sec1(der, "SEC1");
    }
    if upper != "PRIVATE KEY" && !upper.starts_with("DER") {
        return Err(format!("unsupported PEM label: {label}"));
    }
    let children =
        sequence_children(der).ok_or_else(|| "private key is not a DER sequence".to_string())?;
    if children.len() >= 3
        && children[0].0 == 0x02
        && children[1].0 == 0x30
        && children[2].0 == 0x04
    {
        let (algorithm, kind) = parse_algorithm_oid(children[1].1);
        let inner = children[2].1;
        let bits = match kind {
            "RSA" => pkcs1_bits(inner).unwrap_or(inner.len() * 8),
            "EC" => sec1_bits(inner).unwrap_or(inner.len() * 8),
            "Ed25519" | "Ed448" => octet_bits(inner),
            _ => inner.len() * 8,
        };
        return Ok(PrivateKeyMeta {
            format: "PKCS#8",
            algorithm,
            kind,
            bits,
        });
    }
    if children.len() >= 9
        && children[0].0 == 0x02
        && children[1].0 == 0x02
        && children[2].0 == 0x02
    {
        return parse_pkcs1(der, "PKCS#1");
    }
    if children.len() >= 2 && children[0].0 == 0x02 && children[1].0 == 0x04 {
        return parse_sec1(der, "SEC1");
    }
    Err("unsupported or malformed private key".to_string())
}

fn parse_pkcs1(der: &[u8], format: &'static str) -> Result<PrivateKeyMeta, String> {
    let children =
        sequence_children(der).ok_or_else(|| "PKCS#1 key is not a DER sequence".to_string())?;
    if children.len() < 2 || children[0].0 != 0x02 || children[1].0 != 0x02 {
        return Err("PKCS#1 private key missing version/modulus".to_string());
    }
    let bits = unsigned_bits(children[1].1).unwrap_or(children[1].1.len() * 8);
    Ok(PrivateKeyMeta {
        format,
        algorithm: "1.2.840.113549.1.1.1".to_string(),
        kind: "RSA",
        bits,
    })
}

fn parse_sec1(der: &[u8], format: &'static str) -> Result<PrivateKeyMeta, String> {
    let children =
        sequence_children(der).ok_or_else(|| "EC key is not a DER sequence".to_string())?;
    if children.len() < 2 || children[0].0 != 0x02 || children[1].0 != 0x04 {
        return Err("SEC1 private key missing version/privateKey".to_string());
    }
    Ok(PrivateKeyMeta {
        format,
        algorithm: "1.2.840.10045.2.1".to_string(),
        kind: "EC",
        bits: children[1].1.len() * 8,
    })
}

fn pkcs1_bits(der: &[u8]) -> Option<usize> {
    let children = sequence_children(der)?;
    if children.len() < 2 || children[0].0 != 0x02 || children[1].0 != 0x02 {
        return None;
    }
    unsigned_bits(children[1].1)
}

fn sec1_bits(der: &[u8]) -> Option<usize> {
    let children = sequence_children(der)?;
    if children.len() < 2 || children[0].0 != 0x02 || children[1].0 != 0x04 {
        return None;
    }
    Some(children[1].1.len() * 8)
}

fn octet_bits(inner: &[u8]) -> usize {
    read_tlv(inner, 0, 0x04).map_or(inner.len() * 8, |(_, len)| len * 8)
}

fn parse_algorithm_oid(algorithm: &[u8]) -> (String, &'static str) {
    let Some((start, len)) = read_tlv(algorithm, 0, 0x06) else {
        return ("unknown".to_string(), "Unknown");
    };
    let oid = &algorithm[start..start + len];
    match oid {
        [0x2a, 0x86, 0x48, 0x86, 0xf7, 0x0d, 0x01, 0x01, 0x01] => {
            ("1.2.840.113549.1.1.1".to_string(), "RSA")
        }
        [0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01] => ("1.2.840.10045.2.1".to_string(), "EC"),
        [0x2b, 0x65, 0x70] => ("1.3.101.112".to_string(), "Ed25519"),
        [0x2b, 0x65, 0x71] => ("1.3.101.113".to_string(), "Ed448"),
        _ => (hex::encode(oid), "Unknown"),
    }
}

fn unsigned_bits(bytes: &[u8]) -> Option<usize> {
    let first = bytes.iter().position(|&byte| byte != 0)?;
    let leading = bytes[first].leading_zeros() as usize;
    Some((bytes.len() - first) * 8 - leading)
}

fn read_tlv_any(data: &[u8], pos: usize) -> Option<(u8, usize, usize)> {
    let tag = *data.get(pos)?;
    let first = *data.get(pos + 1)?;
    let (len_start, len) = if first & 0x80 == 0 {
        (pos + 2, first as usize)
    } else {
        let count = (first & 0x7f) as usize;
        if count == 0 || count > 4 {
            return None;
        }
        let mut len = 0_usize;
        for offset in 0..count {
            len = (len << 8) | usize::from(*data.get(pos + 2 + offset)?);
        }
        (pos + 2 + count, len)
    };
    let end = len_start.checked_add(len)?;
    (end <= data.len()).then_some((tag, len_start, len))
}

fn read_tlv(data: &[u8], pos: usize, tag: u8) -> Option<(usize, usize)> {
    let (found, start, len) = read_tlv_any(data, pos)?;
    (found == tag).then_some((start, len))
}

fn sequence_children(der: &[u8]) -> Option<Vec<(u8, &[u8])>> {
    let (start, len) = read_tlv(der, 0, 0x30)?;
    tlv_children(&der[start..start + len])
}

fn tlv_children(data: &[u8]) -> Option<Vec<(u8, &[u8])>> {
    let mut children = Vec::new();
    let mut pos = 0;
    while pos < data.len() {
        let (tag, start, len) = read_tlv_any(data, pos)?;
        children.push((tag, &data[start..start + len]));
        pos = start + len;
    }
    Some(children)
}

/// RSA 公钥 DER 中模数的位数（SPKI 的 BIT STRING 内容）。
fn rsa_modulus_bits(der: &[u8]) -> Option<usize> {
    let (sequence_start, _) = read_tlv(der, 0, 0x30)?;
    let (modulus_start, modulus_len) = read_tlv(der, sequence_start, 0x02)?;
    unsigned_bits(&der[modulus_start..modulus_start + modulus_len])
}

fn pem_or_der(bytes: &[u8]) -> Result<(Vec<u8>, String), String> {
    let trimmed = bytes.trim_ascii_start();
    if trimmed.starts_with(b"-----BEGIN") {
        let (_, pem) =
            x509_parser::pem::parse_x509_pem(trimmed).map_err(|error| error.to_string())?;
        let label = pem.label.clone();
        return Ok((pem.contents, label));
    }
    if let Ok(text) = std::str::from_utf8(bytes) {
        let trimmed = text.trim();
        if !trimmed.is_empty() {
            let hex_clean: String = trimmed
                .strip_prefix("0x")
                .or_else(|| trimmed.strip_prefix("0X"))
                .unwrap_or(trimmed)
                .chars()
                .filter(|ch| !ch.is_whitespace() && *ch != ':')
                .collect();
            if hex_clean.len() >= 2
                && hex_clean.len().is_multiple_of(2)
                && hex_clean.chars().all(|ch| ch.is_ascii_hexdigit())
                && let Ok(decoded) = hex::decode(&hex_clean)
                && decoded.first() == Some(&0x30)
            {
                return Ok((decoded, "DER (hex)".to_string()));
            }
            let base64_clean: String = trimmed.chars().filter(|ch| !ch.is_whitespace()).collect();
            if base64_clean.len() >= 4
                && base64_clean
                    .chars()
                    .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '/' | '='))
                && let Ok(decoded) =
                    base64::engine::general_purpose::STANDARD.decode(base64_clean.as_bytes())
                && decoded.first() == Some(&0x30)
            {
                return Ok((decoded, "DER (base64)".to_string()));
            }
        }
    }
    Ok((bytes.to_vec(), "DER".to_string()))
}
/// XML / XSD 校验：输入以单独一行 `---` 分隔（XML 在前，XSD 在后）。
pub fn xsd(combined: &str) -> Result<Outcome, String> {
    use logic::xsd::ValidateOutcome;
    let Some((xml, xsd)) = combined.split_once("\n---\n") else {
        return Err("provide XML and XSD separated by a line containing ---".to_string());
    };
    let outcome = logic::xsd::validate(xsd, xml);
    let text = match outcome {
        ValidateOutcome::Idle => "Not enough input to validate.".to_string(),
        ValidateOutcome::Valid => "Valid: XML conforms to the XSD.".to_string(),
        ValidateOutcome::XmlInvalid(issue) => format!("XML invalid: {}", format_issue(&issue)),
        ValidateOutcome::XsdInvalid(issue) => format!("XSD invalid: {}", format_issue(&issue)),
        ValidateOutcome::Invalid(issues) => {
            let mut lines = vec![format!("Invalid: {} issue(s)", issues.len())];
            for issue in issues {
                lines.push(format!("- {}", format_issue(&issue)));
            }
            lines.join("\n")
        }
    };
    ok(text)
}

fn format_issue(issue: &logic::xsd::Issue) -> String {
    issue.line.map_or_else(
        || issue.message.clone(),
        |line| format!("{} (line {line})", issue.message),
    )
}

/// IP 地址/子网解析与分类（离线）：支持 IPv4/IPv6 与 CIDR 前缀。
///
/// `geo` 为 true 时在离线结果后追加 ip-api.com 归属地查询（显式开关，
/// 只在用户勾选后触发；失败保留离线结果并显示错误行）。
pub fn ip_parser(input: &str, geo: bool, lang: Lang) -> Result<Outcome, String> {
    use std::net::IpAddr;
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return ok("");
    }
    let (address_text, prefix_text) = trimmed
        .split_once('/')
        .map_or((trimmed, None), |(address, prefix)| (address, Some(prefix)));
    let address: IpAddr = address_text
        .parse()
        .map_err(|_| "not a valid IPv4/IPv6 address".to_string())?;
    let max_prefix = if address.is_ipv4() { 32 } else { 128 };
    let prefix: u8 = match prefix_text {
        Some(text) => text
            .parse::<u8>()
            .map_err(|_| "invalid prefix length".to_string())?,
        None => max_prefix,
    };
    if prefix > max_prefix {
        return Err(format!("prefix length must be 0-{max_prefix}"));
    }
    let mut lines = vec![
        format!("Address: {address}"),
        format!(
            "Version: {}",
            if address.is_ipv4() { "IPv4" } else { "IPv6" }
        ),
        format!("Prefix: /{prefix}"),
    ];
    match address {
        IpAddr::V4(v4) => ipv4_analysis(&mut lines, v4, prefix),
        IpAddr::V6(v6) => ipv6_analysis(&mut lines, v6, prefix),
    }
    if geo {
        append_geolocation(&mut lines, address_text, lang);
    }
    Ok(Outcome {
        text: lines.join("\n"),
        status: Some(trimmed.to_string()),
        preview: Preview::None,
    })
}

/// 追加归属地查询；网络失败只增加一行错误，不影响离线解析结果。
fn append_geolocation(lines: &mut Vec<String>, ip: &str, lang: Lang) {
    lines.push(String::new());
    lines.push(
        bi(
            lang,
            "归属地（ip-api.com，仅发送待查 IP）",
            "Geolocation (ip-api.com, queried IP only)",
        )
        .to_string(),
    );
    let data = match ip_lookup::lookup(Some(ip)) {
        Ok(data) => data,
        Err(error) => {
            lines.push(format!(
                "{}: {error}",
                bi(lang, "查询失败", "Lookup failed")
            ));
            return;
        }
    };
    push_field(lines, "IP", data.query_ip.as_deref());
    let country = data.country.as_deref().map(|country| {
        data.country_code
            .as_deref()
            .map_or_else(|| country.to_string(), |code| format!("{country} ({code})"))
    });
    push_field(lines, bi(lang, "国家/地区", "Country"), country.as_deref());
    push_field(lines, bi(lang, "区域", "Region"), data.region.as_deref());
    push_field(lines, bi(lang, "城市", "City"), data.city.as_deref());
    push_field(
        lines,
        bi(lang, "运营商", "Organization"),
        data.org_isp.as_deref(),
    );
    if let Some(asn) = data.asn_number {
        let org = data.asn_org.as_deref().unwrap_or_default();
        lines.push(format!("ASN: AS{asn} {org}").trim_end().to_string());
    }
    push_field(
        lines,
        bi(lang, "网络类型", "Network type"),
        Some(data.network_type.as_str()),
    );
    push_field(
        lines,
        bi(lang, "时区", "Time zone"),
        data.timezone_display.as_deref(),
    );
    push_field(
        lines,
        bi(lang, "邮编", "Postal code"),
        data.postal_code.as_deref(),
    );
    if let (Some(lat), Some(lon)) = (data.latitude, data.longitude) {
        lines.push(format!("Latitude/Longitude: {lat:.4}, {lon:.4}"));
    }
    if data.mobile || data.proxy || data.hosting {
        lines.push(format!(
            "Mobile: {} | Proxy: {} | Hosting: {}",
            data.mobile, data.proxy, data.hosting
        ));
    }
}

fn push_field(lines: &mut Vec<String>, label: &str, value: Option<&str>) {
    if let Some(value) = value.filter(|value| !value.is_empty()) {
        lines.push(format!("{label}: {value}"));
    }
}

/// IPv4 地址 + 前缀 → 子网字段（网络/广播/可用主机/PTR/分类）。
fn ipv4_analysis(lines: &mut Vec<String>, address: std::net::Ipv4Addr, prefix: u8) {
    let octets = address.octets();
    let bits = u32::from(address);
    let shift = 32 - u32::from(prefix);
    let mask = if shift == 32 { 0 } else { u32::MAX << shift };
    let network = bits & mask;
    let broadcast = network | !mask;
    let total = 1u64 << shift;
    let (first_host, last_host, usable) = match prefix {
        32 => (network, network, 1),
        31 => (network, broadcast, 2),
        _ => (network + 1, broadcast - 1, total.saturating_sub(2)),
    };
    let network_addr = std::net::Ipv4Addr::from(network);
    lines.push(format!("Integer: {bits}"));
    lines.push(format!("Hex: 0x{bits:08X}"));
    lines.push(format!(
        "Binary: {:08b}.{:08b}.{:08b}.{:08b}",
        octets[0], octets[1], octets[2], octets[3]
    ));
    lines.push(format!("CIDR: {network_addr}/{prefix}"));
    lines.push(format!("Netmask: {}", std::net::Ipv4Addr::from(mask)));
    lines.push(format!("Wildcard: {}", std::net::Ipv4Addr::from(!mask)));
    lines.push(format!("Network: {network_addr}"));
    lines.push(format!(
        "Broadcast: {}",
        std::net::Ipv4Addr::from(broadcast)
    ));
    lines.push(format!(
        "Host range: {} - {}",
        std::net::Ipv4Addr::from(first_host),
        std::net::Ipv4Addr::from(last_host)
    ));
    lines.push(format!("Usable hosts: {usable}"));
    lines.push(format!("Total addresses: {total}"));
    lines.push(format!(
        "PTR: {}.{}.{}.{}.in-addr.arpa",
        octets[3], octets[2], octets[1], octets[0]
    ));
    lines.push(format!("Private: {}", address.is_private()));
    lines.push(format!("Loopback: {}", address.is_loopback()));
    lines.push(format!("Link-local: {}", address.is_link_local()));
    lines.push(format!("Multicast: {}", address.is_multicast()));
    lines.push(format!("Broadcast address: {}", address.is_broadcast()));
    lines.push(format!("Documentation: {}", address.is_documentation()));
    let class = match octets[0] {
        0..=127 => "A",
        128..=191 => "B",
        192..=223 => "C",
        224..=239 => "D (multicast)",
        _ => "E (reserved)",
    };
    lines.push(format!("Class: {class}"));
}

/// IPv6 地址 + 前缀 → 网络/末地址/总数/PTR/完全展开/作用域。
fn ipv6_analysis(lines: &mut Vec<String>, address: std::net::Ipv6Addr, prefix: u8) {
    let bits = u128::from(address);
    let shift = 128 - u32::from(prefix);
    let mask = if shift == 128 { 0 } else { u128::MAX << shift };
    let network = bits & mask;
    let last = network | !mask;
    let network_addr = std::net::Ipv6Addr::from(network);
    let last_addr = std::net::Ipv6Addr::from(last);
    // 2^128 无法装进 u128；/0 单独给出十进制文本（与 Tauri BigInt 一致）。
    let total = if shift == 128 {
        "340282366920938463463374607431768211456".to_string()
    } else {
        (1u128 << shift).to_string()
    };
    let segments = address.segments();
    let full = segments
        .iter()
        .map(|segment| format!("{segment:04x}"))
        .collect::<Vec<_>>()
        .join(":");
    let mut ptr = String::new();
    for segment in segments.iter().rev() {
        for nibble in (0..4).rev() {
            ptr.push(
                char::from_digit(u32::from((segment >> (nibble * 4)) & 0xF), 16).unwrap_or('0'),
            );
            ptr.push('.');
        }
    }
    ptr.push_str("ip6.arpa");
    lines.push(format!("Compressed: {address}"));
    lines.push(format!("Full: {full}"));
    lines.push(format!("CIDR: {network_addr}/{prefix}"));
    lines.push(format!("Network: {network_addr}"));
    lines.push(format!("Last address: {last_addr}"));
    lines.push(format!("Total addresses: {total}"));
    lines.push(format!("PTR: {ptr}"));
    lines.push(format!("Segments: {segments:?}"));
    lines.push(format!("Loopback: {}", address.is_loopback()));
    lines.push(format!("Multicast: {}", address.is_multicast()));
    lines.push(format!("Unspecified: {}", address.is_unspecified()));
    let first = segments[0];
    lines.push(format!("Link-local: {}", first & 0xffc0 == 0xfe80));
    lines.push(format!("Unique local: {}", first & 0xfe00 == 0xfc00));
    if let Some(v4) = address.to_ipv4_mapped() {
        lines.push(format!("IPv4-mapped: {v4}"));
    }
}

/// 色盲模拟：按类型应用 3×3 颜色矩阵并输出 PNG。
pub fn color_blindness(file: Option<&Path>, values: &Values) -> Result<Outcome, String> {
    let bytes = read_input(file, "")?;
    let mut image = image::load_from_memory(&bytes)
        .map_err(|error| error.to_string())?
        .to_rgba8();
    let kind = param_str(values, "type");
    let matrix: [[f32; 3]; 3] = match kind {
        "protanopia" => [
            [0.567, 0.433, 0.0],
            [0.558, 0.442, 0.0],
            [0.0, 0.242, 0.758],
        ],
        "tritanopia" => [[0.95, 0.05, 0.0], [0.0, 0.433, 0.567], [0.0, 0.475, 0.525]],
        "achromatopsia" => [
            [0.299, 0.587, 0.114],
            [0.299, 0.587, 0.114],
            [0.299, 0.587, 0.114],
        ],
        _ => [[0.625, 0.375, 0.0], [0.7, 0.3, 0.0], [0.0, 0.3, 0.7]],
    };
    for pixel in image.pixels_mut() {
        let [r, g, b, a] = pixel.0;
        let (r, g, b) = (f32::from(r), f32::from(g), f32::from(b));
        let convert = |row: [f32; 3]| {
            row[0]
                .mul_add(r, row[1].mul_add(g, row[2] * b))
                .clamp(0.0, 255.0) as u8
        };
        pixel.0 = [
            convert(matrix[0]),
            convert(matrix[1]),
            convert(matrix[2]),
            a,
        ];
    }
    let mut cursor = Cursor::new(Vec::new());
    image
        .write_to(&mut cursor, ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    let encoded = cursor.into_inner();
    Ok(Outcome {
        text: format!(
            "{} × {}\nSimulation: {kind}\n{} B",
            image.width(),
            image.height(),
            encoded.len()
        ),
        status: Some(format!("{kind} · {} B", encoded.len())),
        preview: Preview::File {
            bytes: encoded,
            name: format!("{kind}.png"),
            filter: "PNG image",
            extensions: &["png"],
        },
    })
}

/// 视频转 GIF（Windows Media Foundation 解码 + 联合调色板编码）。
#[cfg(windows)]
pub fn video_to_gif(file: Option<&Path>, values: &Values) -> Result<Outcome, String> {
    let path = file.ok_or_else(|| "choose a video first / 请先选择视频".to_string())?;
    let fps = param_usize(values, "fps").clamp(1, 30) as u32;
    let width = param_usize(values, "width").clamp(64, 1920) as u32;
    let start = values
        .get("start")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        .max(0.0);
    let duration = values
        .get("duration")
        .and_then(Value::as_f64)
        .unwrap_or(5.0)
        .clamp(0.1, 60.0);
    let start_frames = (start * f64::from(fps)).round() as usize;
    let wanted = (duration * f64::from(fps)).round().max(1.0) as usize;
    let max_frames = (start_frames + wanted).clamp(1, logic::gif_codec::MAX_FRAMES);
    let decoded = logic::video_decode::decode_video(path, fps, max_frames)?;
    let from = start_frames.min(decoded.frames.len());
    let to = (from + wanted).min(decoded.frames.len());
    let selected = &decoded.frames[from..to];
    if selected.is_empty() {
        return Err("no frames decoded in the selected range".to_string());
    }
    let out_height = (u64::from(width) * u64::from(decoded.height)
        / u64::from(decoded.width.max(1)))
    .max(2) as u32;
    let mut frames = Vec::with_capacity(selected.len());
    for frame in selected {
        frames.push(
            logic::gif_codec::resize_rgba(decoded.width, decoded.height, frame, width, out_height)
                .map_err(|error| error.to_string())?,
        );
    }
    let encoded =
        logic::gif_codec::encode_rgba_frames(width, out_height, &frames, decoded.delay_ms)
            .map_err(|error| error.to_string())?;
    Ok(Outcome {
        text: format!(
            "{} × {}\n{} frames · {} colors\n{} B\n{} ms",
            width,
            out_height,
            encoded.frames,
            encoded.colors_used,
            encoded.bytes.len(),
            encoded.elapsed_ms
        ),
        status: Some(format!(
            "{} frames · {} B",
            encoded.frames,
            encoded.bytes.len()
        )),
        preview: Preview::File {
            bytes: encoded.bytes,
            name: "output.gif".to_string(),
            filter: "GIF image",
            extensions: &["gif"],
        },
    })
}

/// 非 Windows：Media Foundation 不可用。
#[cfg(not(windows))]
pub fn video_to_gif(_file: Option<&Path>, _values: &Values) -> Result<Outcome, String> {
    Err("video decoding uses Windows Media Foundation".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 4×2 PNG：左列红色不透明，右列绿色半透明。
    fn tiny_png(path: &Path) {
        let mut rgba = Vec::new();
        for _ in 0..2 {
            rgba.extend_from_slice(&[200, 10, 10, 255]);
            rgba.extend_from_slice(&[10, 200, 10, 128]);
            rgba.extend_from_slice(&[200, 10, 10, 255]);
            rgba.extend_from_slice(&[10, 200, 10, 128]);
        }
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, 4, 2);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().expect("header");
            writer.write_image_data(&rgba).expect("data");
            writer.finish().expect("finish");
        }
        std::fs::write(path, out).expect("write png");
    }

    #[test]
    fn image_convert_resizes_and_flattens_background() {
        let dir =
            std::env::temp_dir().join(format!("qraft-rune-image-convert-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("in.png");
        tiny_png(&path);
        let values = Values::from([
            ("format", Value::from("jpeg")),
            ("width", Value::from(2)),
            ("height", Value::from(0)),
            ("background", Value::from("#ff0000")),
            ("quality", Value::from(90)),
        ]);
        let outcome = image_convert(Some(&path), &values).expect("convert");
        assert!(outcome.text.contains("4 × 2 → 2 × 1"), "{}", outcome.text);
        assert!(matches!(outcome.preview, Preview::File { .. }));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn image_convert_scales_by_percent_and_prefers_explicit_size() {
        let dir =
            std::env::temp_dir().join(format!("qraft-rune-image-scale-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("in.png");
        tiny_png(&path);
        let scaled = image_convert(
            Some(&path),
            &Values::from([
                ("format", Value::from("png")),
                ("scale", Value::from(50.0)),
                ("width", Value::from(0)),
                ("height", Value::from(0)),
                ("quality", Value::from(90)),
                ("background", Value::from("#ffffff")),
            ]),
        )
        .expect("scale");
        assert!(scaled.text.contains("4 × 2 → 2 × 1"), "{}", scaled.text);
        let explicit = image_convert(
            Some(&path),
            &Values::from([
                ("format", Value::from("png")),
                ("scale", Value::from(50.0)),
                ("width", Value::from(4)),
                ("height", Value::from(0)),
                ("quality", Value::from(90)),
                ("background", Value::from("#ffffff")),
            ]),
        )
        .expect("explicit width");
        assert!(explicit.text.contains("4 × 2 → 4 × 2"), "{}", explicit.text);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn folder_search_reports_matches() {
        let dir =
            std::env::temp_dir().join(format!("qraft-rune-folder-search-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(
            dir.join("a.txt"),
            "hello world
second line
",
        )
        .expect("a");
        std::fs::write(
            dir.join("b.rs"),
            "// hello rust
",
        )
        .expect("b");
        let values = Values::from([
            ("mode", Value::from("search")),
            ("pattern", Value::from("hello")),
            ("is_regex", Value::from(false)),
            ("case_insensitive", Value::from(true)),
            ("extensions", Value::from("")),
            ("depth", Value::from(8)),
        ]);
        let outcome = folder_analyze(
            Some(&dir),
            &values,
            &crate::tools::run::RunControl::detached(),
        )
        .expect("search");
        assert!(outcome.text.contains("a.txt:1:1"), "{}", outcome.text);
        assert!(outcome.text.contains("b.rs:1:4"), "{}", outcome.text);
        assert_eq!(outcome.status.as_deref(), Some("2 matches"));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn folder_inspect_returns_structured_report_for_text_file() {
        let dir =
            std::env::temp_dir().join(format!("qraft-rune-folder-inspect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("sample.rs");
        std::fs::write(&path, "fn main() {}\n").expect("file");
        let values = Values::from([
            ("mode", Value::from("file")),
            ("include_hidden", Value::from(false)),
        ]);
        let (outcome, report) = folder_analyze_with_report(
            Some(&path),
            &values,
            &crate::tools::run::RunControl::detached(),
        );
        let outcome = outcome.expect("inspect");
        assert!(outcome.text.contains("sample.rs"), "{}", outcome.text);
        let report = report.expect("structured report");
        assert_eq!(report.mode, "file");
        let file = report.file.expect("file report");
        assert!(file.path.ends_with("sample.rs"), "{}", file.path);
        assert_eq!(file.category, "code");
        assert!(file.is_text);
        assert_eq!(file.lines, Some(1));
        assert_eq!(file.sha256.len(), 64);
        assert!(file.preview.iter().any(|line| line.contains("fn main")));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn folder_search_advances_progress() {
        let dir =
            std::env::temp_dir().join(format!("qraft-rune-folder-progress-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        for index in 0..20 {
            std::fs::write(
                dir.join(format!("f{index}.txt")),
                "needle
",
            )
            .expect("file");
        }
        let values = Values::from([
            ("mode", Value::from("search")),
            ("pattern", Value::from("needle")),
            ("is_regex", Value::from(false)),
            ("case_insensitive", Value::from(true)),
            ("extensions", Value::from("txt")),
            ("depth", Value::from(2)),
        ]);
        let control = crate::tools::run::RunControl::detached();
        let outcome = folder_analyze(Some(&dir), &values, &control).expect("search");
        assert_eq!(outcome.status.as_deref(), Some("20 matches"));
        assert!(
            control.progress() > 0,
            "progress should advance while scanning, got {}",
            control.progress()
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn folder_file_mode_inspects_single_file() {
        let dir =
            std::env::temp_dir().join(format!("qraft-rune-folder-file-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("main.rs");
        std::fs::write(
            &path,
            "fn main() {}
",
        )
        .expect("write");
        let values = Values::from([("mode", Value::from("file"))]);
        let outcome = folder_analyze(
            Some(&path),
            &values,
            &crate::tools::run::RunControl::detached(),
        )
        .expect("inspect");
        assert!(outcome.text.contains("main.rs"), "{}", outcome.text);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn png_lossy_reports_colors() {
        let dir = std::env::temp_dir().join(format!("qraft-rune-png-lossy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let path = dir.join("in.png");
        tiny_png(&path);
        let values = Values::from([
            ("mode", Value::from("lossy")),
            ("colors", Value::from(16)),
            ("dither", Value::from(false)),
        ]);
        let outcome = png_compress(Some(&path), &values).expect("compress");
        assert!(outcome.text.contains("Mode: lossy"));
        assert!(outcome.text.contains("Colors: 2"), "{}", outcome.text);
        let _ = std::fs::remove_dir_all(dir);
    }
}
