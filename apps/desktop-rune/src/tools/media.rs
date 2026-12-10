//! 文件/图像/证书类工具实现（后台线程调用）。

use std::io::Cursor;
use std::path::Path;

use base64::Engine as _;
use image::ImageFormat;
use serde_json::Value;
use sha2::{Digest as _, Sha256};

use crate::logic;
use crate::tools::{Outcome, Preview};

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
    Ok(Outcome {
        text,
        status: Some(format!("{} B", bytes.len())),
        preview: Preview::None,
    })
}

/// 图片转码（PNG / JPEG / WebP / BMP）。
pub fn image_convert(file: Option<&Path>, values: &Values) -> Result<Outcome, String> {
    let bytes = read_input(file, "")?;
    let image = image::load_from_memory(&bytes).map_err(|error| error.to_string())?;
    let (width, height) = (image.width(), image.height());
    let format = param_str(values, "format");
    let quality = param_usize(values, "quality").clamp(1, 100) as u8;
    let (encoded, extension, filter, extensions): (
        Vec<u8>,
        &str,
        &'static str,
        &'static [&'static str],
    ) = match format {
        "jpeg" => {
            let rgb = image.to_rgb8();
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
            let mut cursor = Cursor::new(Vec::new());
            image
                .write_to(&mut cursor, ImageFormat::Bmp)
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
            "{} × {}\n{} B → {} B\nFormat: {extension}",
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

/// PNG 无损压缩（oxipng）。
pub fn png_compress(file: Option<&Path>, values: &Values) -> Result<Outcome, String> {
    let bytes = read_input(file, "")?;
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
            "Original: {} B\nOptimized: {} B\nSaved: {} B ({percent:.1}%)",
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

/// 文件夹分析：目录数、文件数、总大小、分类占比与最大文件。
pub fn folder_analyze(file: Option<&Path>, values: &Values) -> Result<Outcome, String> {
    let root = file.ok_or_else(|| "choose a folder first / 请先选择文件夹".to_string())?;
    let depth = param_usize(values, "depth").clamp(1, 64);
    let mode = param_str(values, "mode");
    let mut files = 0_u64;
    let mut dirs = 0_u64;
    let mut total = 0_u64;
    let mut categories = std::collections::BTreeMap::<&'static str, (u64, u64)>::new();
    let mut largest: Vec<(u64, std::path::PathBuf)> = Vec::new();
    let walker = walkdir::WalkDir::new(root)
        .max_depth(depth)
        .follow_links(false);
    for entry in walker.into_iter().filter_map(Result::ok) {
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
    Ok(Outcome {
        text: lines.join("\n"),
        status: Some(format!("{files} files · {}", format_bytes(total))),
        preview: Preview::Rows(vec![
            ("Files".to_string(), files.to_string()),
            ("Directories".to_string(), dirs.to_string()),
            ("Total".to_string(), format_bytes(total)),
        ]),
    })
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

fn format_bytes(bytes: u64) -> String {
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

/// 公钥解码（PEM SPKI）。
pub fn public_key(file: Option<&Path>, input: &str) -> Result<Outcome, String> {
    use x509_parser::prelude::*;
    use x509_parser::x509::SubjectPublicKeyInfo;

    let bytes = read_input(file, input)?;
    let (der, label) = pem_or_der(&bytes)?;
    let (_, spki) = SubjectPublicKeyInfo::from_der(&der)
        .map_err(|error| format!("public key parse failed: {error}"))?;
    let fingerprint = Sha256::digest(&der);
    let fingerprint = fingerprint
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(":");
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

/// RSA 公钥 DER 中模数的位数（SPKI 的 BIT STRING 内容）。
fn rsa_modulus_bits(der: &[u8]) -> Option<usize> {
    fn read_tlv(data: &[u8], pos: usize, tag: u8) -> Option<(usize, usize)> {
        if *data.get(pos)? != tag {
            return None;
        }
        let first = *data.get(pos + 1)?;
        if first & 0x80 == 0 {
            return Some((pos + 2, first as usize));
        }
        let count = (first & 0x7f) as usize;
        let mut length = 0_usize;
        for offset in 0..count {
            length = (length << 8) | usize::from(*data.get(pos + 2 + offset)?);
        }
        Some((pos + 2 + count, length))
    }

    let (sequence_start, _) = read_tlv(der, 0, 0x30)?;
    let (modulus_start, modulus_len) = read_tlv(der, sequence_start, 0x02)?;
    let modulus = der.get(modulus_start..modulus_start + modulus_len)?;
    let first_non_zero = modulus.iter().position(|byte| *byte != 0)?;
    let significant = &modulus[first_non_zero..];
    let top = *significant.first()?;
    Some((significant.len() - 1) * 8 + (8 - top.leading_zeros() as usize))
}

/// PEM → DER；无 PEM 头时按原始 DER 处理。
fn pem_or_der(bytes: &[u8]) -> Result<(Vec<u8>, String), String> {
    if bytes.starts_with(b"-----BEGIN") {
        let (_, pem) =
            x509_parser::pem::parse_x509_pem(bytes).map_err(|error| error.to_string())?;
        let label = pem.label.clone();
        Ok((pem.contents, label))
    } else {
        Ok((bytes.to_vec(), "DER".to_string()))
    }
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

/// IP 地址解析与分类（离线）。
pub fn ip_parser(input: &str) -> Result<Outcome, String> {
    use std::net::IpAddr;
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return ok("");
    }
    let address: IpAddr = trimmed
        .parse()
        .map_err(|_| "not a valid IPv4/IPv6 address".to_string())?;
    let mut lines = vec![
        format!("Address: {address}"),
        format!(
            "Version: {}",
            if address.is_ipv4() { "IPv4" } else { "IPv6" }
        ),
    ];
    match address {
        IpAddr::V4(v4) => {
            let octets = v4.octets();
            lines.push(format!("Integer: {}", u32::from(v4)));
            lines.push(format!("Hex: 0x{:08X}", u32::from(v4)));
            lines.push(format!(
                "Binary: {:08b}.{:08b}.{:08b}.{:08b}",
                octets[0], octets[1], octets[2], octets[3]
            ));
            lines.push(format!("Private: {}", v4.is_private()));
            lines.push(format!("Loopback: {}", v4.is_loopback()));
            lines.push(format!("Link-local: {}", v4.is_link_local()));
            lines.push(format!("Multicast: {}", v4.is_multicast()));
            lines.push(format!("Broadcast: {}", v4.is_broadcast()));
            lines.push(format!("Documentation: {}", v4.is_documentation()));
            let class = match octets[0] {
                0..=127 => "A",
                128..=191 => "B",
                192..=223 => "C",
                224..=239 => "D (multicast)",
                _ => "E (reserved)",
            };
            lines.push(format!("Class: {class}"));
        }
        IpAddr::V6(v6) => {
            lines.push(format!("Compressed: {v6}"));
            lines.push(format!("Segments: {:?}", v6.segments()));
            lines.push(format!("Loopback: {}", v6.is_loopback()));
            lines.push(format!("Multicast: {}", v6.is_multicast()));
            if let Some(v4) = v6.to_ipv4_mapped() {
                lines.push(format!("IPv4-mapped: {v4}"));
            }
        }
    }
    Ok(Outcome {
        text: lines.join("\n"),
        status: Some(trimmed.to_string()),
        preview: Preview::None,
    })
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
