//! 工具执行分发（纯函数，后台线程调用）。
//!
//! 每个工具从这里进入：先取参数，再调用 qraft-core（有 `backend_id` 的工具）
//! 或 `crate::logic` 的同语义纯逻辑。UI 不参与规则。

use std::fmt::Write as _;
use std::io::{Read as _, Write as _};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

use base64::Engine as _;
use base64::engine::general_purpose::{STANDARD, URL_SAFE};
use serde_json::Value;

use crate::i18n::{Lang, bi};
use crate::logic;
use crate::tools::backend;
use crate::tools::media;
use crate::tools::{
    CompareBlock, CompareKind, CompareOutput, CompareRow, DuplicateRow, DuplicateTable,
    FolderReport, Outcome, Preview,
};

type Values = std::collections::BTreeMap<&'static str, Value>;

/// 取消时返回的错误文本；UI 识别后不改写为失败。
pub const CANCELLED: &str = "__qraft_cancelled__";

/// 一次后台执行的取消/进度句柄。
#[derive(Clone, Default)]
pub struct RunControl {
    cancel: Arc<AtomicBool>,
    progress: Arc<AtomicU8>,
}

impl RunControl {
    pub fn new(cancel: Arc<AtomicBool>, progress: Arc<AtomicU8>) -> Self {
        Self { cancel, progress }
    }

    /// 无取消需求的同步调用（测试 / 单次执行）。
    #[cfg(test)]
    pub fn detached() -> Self {
        Self::default()
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn set_progress(&self, percent: u8) {
        self.progress.store(percent.min(100), Ordering::Relaxed);
    }

    /// 当前进度（仅测试用于断言进度推进）。
    #[cfg(test)]
    pub fn progress(&self) -> u8 {
        self.progress.load(Ordering::Relaxed)
    }

    fn ensure_running(&self) -> Result<(), String> {
        if self.cancelled() {
            Err(CANCELLED.to_string())
        } else {
            Ok(())
        }
    }
}

fn param_str<'a>(values: &'a Values, key: &str) -> &'a str {
    values.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn param_bool(values: &Values, key: &str) -> bool {
    values.get(key).and_then(Value::as_bool).unwrap_or(false)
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

/// 执行入口（无取消/进度需求）。
///
/// # Errors
///
/// 输入非法、格式解析失败或工具尚未接入时返回可展示的错误。
#[cfg(test)]
pub fn execute(
    id: &str,
    input: &str,
    values: &Values,
    file: Option<&std::path::Path>,
) -> Result<Outcome, String> {
    execute_controlled(id, input, values, file, Lang::ZhCn, &RunControl::detached())
}

/// 执行入口（测试用）；与后台执行共用同一分发实现。
///
/// # Errors
///
/// 输入非法、格式解析失败或工具尚未接入时返回可展示的错误。
#[cfg(test)]
pub fn execute_controlled(
    id: &str,
    input: &str,
    values: &Values,
    file: Option<&std::path::Path>,
    lang: Lang,
    control: &RunControl,
) -> Result<Outcome, String> {
    execute_with_report(id, input, values, file, lang, control).0
}

/// 执行入口，支持取消与进度回写；同时返回文件夹分析的结构化报告（其它工具为 `None`）。
pub fn execute_with_report(
    id: &str,
    input: &str,
    values: &Values,
    file: Option<&std::path::Path>,
    lang: Lang,
    control: &RunControl,
) -> (Result<Outcome, String>, Option<FolderReport>) {
    if id == "folder_analyzer"
        && let Some(path) = file
    {
        return media::folder_analyze_with_report(Some(path), values, control);
    }
    (
        execute_controlled_inner(id, input, values, file, lang, control),
        None,
    )
}

fn execute_controlled_inner(
    id: &str,
    input: &str,
    values: &Values,
    file: Option<&std::path::Path>,
    lang: Lang,
    control: &RunControl,
) -> Result<Outcome, String> {
    control.ensure_running()?;
    control.set_progress(0);
    let outcome = match id {
        "base64_codec" => base64(input, values, file),
        "gzip_codec" => gzip(input, values, file),
        "html_codec" => html(input, values),
        "jwt_parser" => jwt(input, lang),
        "basic_auth_generator" => basic_auth(input, values),
        "regex_tester" => regex(input, values, param_str(values, "mode"), lang),
        "json_formatter" => json_format(input, values, false, lang),
        // 文本处理工具的转换按钮即时执行，通用执行入口保持输入不变（可被 send-to 预填后查看）。
        "json_minifier" => ok(input),
        "sql_formatter" => sql(input, values),
        "xml_formatter" => xml(input, values),
        "yaml_formatter" => yaml(input, values),
        "toml_formatter" => toml(input, values),
        "hash_calculator" => hash(input, values, file, control),
        "lorem_ipsum" => lorem(values),
        "password_generator" => password(values),
        "qrcode_tool" => qrcode(input, values, file),
        "uuid_generator" => uuid(values),
        "ulid_generator" => ulid(values),
        "nanoid_generator" => nanoid(values),
        "hmac_generator" => hmac(input, values),
        "otp_generator" => otp(input, values),
        "aes_crypto" => aes(input, values),
        "cron_parser" => cron(input, values, lang),
        "ipv4_subnet_calculator" => ipv4(input, values),
        "json_csv_converter" => json_csv(input, values),
        "timestamp_converter" => timestamp(input, values, lang),
        "number_base_converter" => number_base(input, values, lang),
        "json_array_table" => json_array_table(input, values, lang),
        "color_converter" => color(input, values),
        "list_comparer" => list_compare(input, values),
        "duplicate_detector" => duplicates(input, values),
        "text_compare" => text_compare(input, values),
        "image_metadata" => media::image_metadata(file, input),
        "image_converter" => media::image_convert(file, values),
        "png_compressor" => media::png_compress(file, values),
        "folder_analyzer" => media::folder_analyze(file, values, control),
        "certificate_decoder" => media::certificate(file, input),
        "public_key_decoder" => media::public_key(file, input),
        "color_blindness_simulator" => media::color_blindness(file, values),
        "xml_xsd_tester" => media::xsd(input),
        "ip_parser" => media::ip_parser(input, param_bool(values, "geo"), lang),
        "video_to_gif" => media::video_to_gif(file, values),
        "text_editor" => ok(input.to_string()),
        other => Err(format!("unknown tool '{other}'")),
    };
    control.ensure_running()?;
    control.set_progress(100);
    outcome
}

fn base64(input: &str, values: &Values, file: Option<&std::path::Path>) -> Result<Outcome, String> {
    let direction = match param_str(values, "direction") {
        "decode" => "decode",
        _ => "encode",
    };
    let mode = match param_str(values, "mode") {
        "" => "text",
        mode => mode,
    };
    let file_mode = matches!(mode, "file" | "image" | "audio" | "video" | "pdf");
    let engine = if param_bool(values, "url_safe") {
        &URL_SAFE
    } else {
        &STANDARD
    };

    // 文件类编码：选择文件 → 标准 Base64 或 Data URL 前缀。
    if direction == "encode" && file_mode {
        let Some(path) = file else {
            return Err("choose a file to encode".to_string());
        };
        let bytes =
            std::fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))?;
        let encoded = engine.encode(&bytes);
        let text = if param_bool(values, "data_url_prefix") {
            let name = path
                .file_name()
                .and_then(|name| name.to_str())
                .unwrap_or_default();
            format!("data:{};base64,{encoded}", mime_of(name))
        } else {
            encoded
        };
        return Ok(Outcome {
            status: Some(format!("{} B → {} chars", bytes.len(), text.len())),
            text,
            preview: Preview::None,
        });
    }

    // 文件类解码：输入是 Base64 文本，后端校验并嗅探 MIME，结果可预览/另存为。
    if direction == "decode" && file_mode {
        if input.trim().is_empty() {
            return ok("");
        }
        let output = backend::run_text(
            "base64_codec",
            input,
            &[
                ("action", Value::String("decode".to_string())),
                ("mode", Value::String("binary".to_string())),
                ("url_safe", Value::Bool(param_bool(values, "url_safe"))),
                ("strict", Value::Bool(param_bool(values, "strict"))),
            ],
        )?;
        let extra = output
            .extra
            .as_ref()
            .ok_or_else(|| "binary decode returned no payload".to_string())?;
        let encoded = extra
            .get("base64")
            .and_then(Value::as_str)
            .ok_or_else(|| "binary decode payload is missing base64".to_string())?;
        let mime = extra
            .get("mime")
            .and_then(Value::as_str)
            .unwrap_or("application/octet-stream");
        let bytes = STANDARD
            .decode(encoded)
            .or_else(|_| URL_SAFE.decode(encoded))
            .map_err(|error| format!("invalid base64 payload: {error}"))?;
        let extension = mime_extension(mime);
        return Ok(Outcome {
            text: format!("{} B Base64 → {} B file\n{mime}", input.len(), bytes.len()),
            status: Some(format!("{} B · {mime}", bytes.len())),
            preview: Preview::File {
                bytes,
                name: format!("decoded.{extension}"),
                filter: "Decoded file",
                extensions: extension_static(extension),
            },
        });
    }

    // 文本类：URL / CSS / HTML 与 Text 同语义（仅提示不同），Hex 走 hex 模式。
    let rust_mode = match mode {
        "hex" => "hex",
        "ascii" => "ascii",
        "basic_auth" => "basic_auth",
        _ => "text",
    };
    let output = backend::run_text(
        "base64_codec",
        input,
        &[
            ("action", Value::String(direction.to_string())),
            ("mode", Value::String(rust_mode.to_string())),
            ("url_safe", Value::Bool(param_bool(values, "url_safe"))),
            ("strict", Value::Bool(param_bool(values, "strict"))),
            (
                "hex_case",
                Value::String(if param_bool(values, "hex_case_upper") {
                    "upper".to_string()
                } else {
                    "lower".to_string()
                }),
            ),
        ],
    )?;
    let status = output.meta.as_ref().map(|meta| {
        format!(
            "{} B in · {} B out · {} ms",
            meta.input_bytes, meta.output_bytes, meta.duration_ms
        )
    });
    Ok(Outcome {
        text: output.text,
        status,
        preview: Preview::None,
    })
}

/// 扩展名对应的 MIME（文件类编码的 Data URL 前缀）。
fn mime_of(name: &str) -> &'static str {
    let extension = name
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "ico" => "image/x-icon",
        "mp3" => "audio/mpeg",
        "wav" => "audio/wav",
        "ogg" => "audio/ogg",
        "m4a" => "audio/mp4",
        "flac" => "audio/flac",
        "aac" => "audio/aac",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mov" => "video/quicktime",
        "mkv" => "video/x-matroska",
        "avi" => "video/x-msvideo",
        "pdf" => "application/pdf",
        "txt" | "log" => "text/plain",
        "json" => "application/json",
        "csv" => "text/csv",
        "html" => "text/html",
        "css" => "text/css",
        "md" => "text/markdown",
        _ => "application/octet-stream",
    }
}

/// MIME 对应的保存扩展名。
fn mime_extension(mime: &str) -> &'static str {
    match mime {
        "image/png" => "png",
        "image/jpeg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        "image/bmp" => "bmp",
        "image/svg+xml" => "svg",
        "image/x-icon" => "ico",
        "application/pdf" => "pdf",
        "audio/mpeg" => "mp3",
        "audio/wav" => "wav",
        "audio/ogg" => "ogg",
        "video/mp4" => "mp4",
        "video/webm" => "webm",
        _ => "bin",
    }
}

fn extension_static(extension: &'static str) -> &'static [&'static str] {
    match extension {
        "png" => &["png"],
        "jpg" => &["jpg", "jpeg"],
        "gif" => &["gif"],
        "webp" => &["webp"],
        "bmp" => &["bmp"],
        "svg" => &["svg"],
        "ico" => &["ico"],
        "pdf" => &["pdf"],
        "mp3" => &["mp3"],
        "wav" => &["wav"],
        "ogg" => &["ogg"],
        "mp4" => &["mp4"],
        "webm" => &["webm"],
        _ => &[],
    }
}

fn gzip(input: &str, values: &Values, file: Option<&std::path::Path>) -> Result<Outcome, String> {
    use flate2::Compression;
    use flate2::read::GzDecoder;
    use flate2::write::GzEncoder;

    // 文件通道：压缩 → .gz；解压 → 原始字节（文本可直接预览/另存）。
    if let Some(path) = file {
        let bytes =
            std::fs::read(path).map_err(|error| format!("read {}: {error}", path.display()))?;
        if bytes.is_empty() {
            return Err("file is empty".to_string());
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("file");
        if param_str(values, "direction") == "decompress" {
            let mut decoder = GzDecoder::new(bytes.as_slice());
            let mut raw = Vec::new();
            decoder
                .read_to_end(&mut raw)
                .map_err(|error| format!("gzip decode failed: {error}"))?;
            let target = name
                .strip_suffix(".gz")
                .or_else(|| name.strip_suffix(".GZ"))
                .unwrap_or(name);
            return Ok(Outcome {
                text: format!("{} B → {} B", bytes.len(), raw.len()),
                status: Some(format!("{} → {}", bytes.len(), raw.len())),
                preview: Preview::File {
                    bytes: raw,
                    name: target.to_string(),
                    filter: "Decompressed file",
                    extensions: &[],
                },
            });
        }
        let level = param_usize(values, "level").clamp(1, 9) as u32;
        let mut encoder = GzEncoder::new(Vec::new(), Compression::new(level));
        encoder
            .write_all(&bytes)
            .map_err(|error| error.to_string())?;
        let compressed = encoder.finish().map_err(|error| error.to_string())?;
        return Ok(Outcome {
            text: format!("{} B → {} B", bytes.len(), compressed.len()),
            status: Some(format!("{} B → {} B", bytes.len(), compressed.len())),
            preview: Preview::File {
                bytes: compressed,
                name: format!("{name}.gz"),
                filter: "GZip archive",
                extensions: &["gz"],
            },
        });
    }

    if input.is_empty() {
        return ok("");
    }
    if param_str(values, "direction") == "decompress" {
        let bytes = STANDARD
            .decode(input.trim())
            .or_else(|_| URL_SAFE.decode(input.trim()))
            .map_err(|error| format!("invalid base64: {error}"))?;
        let mut decoder = GzDecoder::new(bytes.as_slice());
        let mut out = String::new();
        decoder
            .read_to_string(&mut out)
            .map_err(|error| format!("gzip decode failed: {error}"))?;
        return ok(out);
    }
    let level = param_usize(values, "level").clamp(1, 9) as u32;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::new(level));
    encoder
        .write_all(input.as_bytes())
        .map_err(|error| error.to_string())?;
    let bytes = encoder.finish().map_err(|error| error.to_string())?;
    Ok(Outcome {
        status: Some(format!("{} B → {} B", input.len(), bytes.len())),
        text: STANDARD.encode(bytes),
        preview: Preview::None,
    })
}

fn html(input: &str, values: &Values) -> Result<Outcome, String> {
    if param_str(values, "direction") == "decode" {
        return ok(logic::html_codec::decode(input));
    }
    let mode = match param_str(values, "mode") {
        "non-ascii" => logic::html_codec::Mode::NonAscii,
        "all" => logic::html_codec::Mode::All,
        _ => logic::html_codec::Mode::Minimal,
    };
    ok(logic::html_codec::encode(input, mode))
}

/// JWT 解码：后端给出 header/payload/signature，再按 `exp`/`nbf`/`iat`
/// 追加有效期状态与本地时间（对齐 Tauri `JwtParser` 的状态徽章与时间行）。
fn jwt(input: &str, lang: Lang) -> Result<Outcome, String> {
    if input.trim().is_empty() {
        return ok("");
    }
    let output = backend::run_text("jwt_parser", input, &[])?;
    let mut outcome = ok(output.text)?;
    let Some(payload) = output.extra.as_ref().and_then(|extra| extra.get("payload")) else {
        return Ok(outcome);
    };
    let claim = |key: &str| {
        payload.get(key).and_then(|value| {
            value.as_i64().or_else(|| {
                value
                    .as_f64()
                    .filter(|number| number.is_finite())
                    .map(|number| number as i64)
            })
        })
    };
    let now = chrono::Utc::now().timestamp();
    let issued = claim("iat");
    let not_before = claim("nbf");
    let expires = claim("exp");
    let status = if expires.is_none() && not_before.is_none() {
        None
    } else if expires.is_some_and(|at| now > at) {
        Some(bi(lang, "已过期", "Expired"))
    } else if not_before.is_some_and(|at| now < at) {
        Some(bi(lang, "尚未生效", "Not yet valid"))
    } else {
        Some(bi(lang, "有效", "Valid"))
    };
    let mut summary = Vec::new();
    if let Some(label) = status {
        summary.push(format!("{}: {label}", bi(lang, "状态", "Status")));
        outcome.status = Some(label.to_string());
    }
    for (key, zh, en, timestamp) in [
        ("iat", "签发时间", "Issued at", issued),
        ("nbf", "生效时间", "Not before", not_before),
        ("exp", "过期时间", "Expires at", expires),
    ] {
        if let Some(at) = timestamp
            && let Some(local) = chrono::DateTime::from_timestamp(at, 0)
                .map(|date| date.with_timezone(&chrono::Local))
        {
            summary.push(format!(
                "{key} ({}): {}",
                bi(lang, zh, en),
                local.format("%Y-%m-%d %H:%M:%S")
            ));
        }
    }
    if !summary.is_empty() {
        outcome.text = format!("{}\n\n{}", summary.join("\n"), outcome.text);
    }
    Ok(outcome)
}

fn basic_auth(input: &str, values: &Values) -> Result<Outcome, String> {
    if param_str(values, "direction") == "decode" {
        let source = {
            let typed = input.trim();
            if typed.is_empty() {
                param_str(values, "encoded").trim()
            } else {
                typed
            }
        };
        if source.is_empty() {
            return ok("");
        }
        let decoded = logic::basic_auth::decode(source).map_err(str::to_string)?;
        return ok(format!("{}\n{}", decoded.user, decoded.password));
    }
    let username = param_str(values, "username");
    let password = param_str(values, "password");
    let (user, password) = if username.is_empty() && password.is_empty() {
        input
            .split_once(':')
            .ok_or_else(|| "input must be 'user:password'".to_string())?
    } else {
        (username, password)
    };
    ok(logic::basic_auth::encode(user, password))
}

#[allow(clippy::format_push_string)]
fn regex(input: &str, values: &Values, mode: &str, lang: Lang) -> Result<Outcome, String> {
    let pattern = param_str(values, "pattern");
    let flags = regex_flags(values);
    if mode == "reference" {
        return Ok(Outcome {
            text: logic::regex_reference::render(input, lang),
            status: Some(bi(lang, "快速参考", "Quick reference").to_string()),
            preview: Preview::None,
        });
    }
    if pattern.is_empty() {
        return Err("pattern must not be empty".to_string());
    }
    if mode == "explain" {
        return regex_explain(pattern, &flags, lang);
    }
    if mode == "tests" {
        return regex_tests(input, pattern, &flags, lang);
    }
    if mode == "debug" {
        return regex_debug(input, pattern, &flags, lang);
    }
    if mode == "replace" {
        let replacement = param_str(values, "replacement");
        let regex = build_regex(pattern, &flags)?;
        return ok(regex.replace_all(input, replacement).to_string());
    }
    if input.len() > 1024 * 1024 {
        return Err("input is larger than 1 MiB; narrow it before testing".to_string());
    }
    let regex = build_regex(pattern, &flags)?;
    let count = regex.find_iter(input).count();
    let mut out = String::new();
    out.push_str(&format!(
        "Pattern: /{pattern}/{flags}   {count} {}\n\n",
        if count == 1 { "match" } else { "matches" }
    ));
    if count > 0 {
        out.push_str("#    position      line:col   match                          captures\n");
        out.push_str(
            "---  ------------  --------  -----------------------------  --------------\n",
        );
        for (index, caps) in regex.captures_iter(input).enumerate() {
            if index >= 500 {
                out.push_str(&format!("... {} more matches\n", count - 500));
                break;
            }
            let Some(full) = caps.get(0) else {
                continue;
            };
            let (line, column) = line_col(input, full.start());
            let matched = one_line(full.as_str(), 60);
            let mut groups = Vec::new();
            for group_index in 1..caps.len() {
                let Some(value) = caps.get(group_index) else {
                    continue;
                };
                let name = regex
                    .capture_names()
                    .nth(group_index)
                    .flatten()
                    .map_or_else(|| group_index.to_string(), ToString::to_string);
                groups.push(format!("{name}={}", one_line(value.as_str(), 24)));
            }
            out.push_str(&format!(
                "{:<3}  {:<12}  {:<8}  {:<29}  {}\n",
                index + 1,
                format!("{}..{}", full.start(), full.end()),
                format!("{line}:{column}"),
                matched,
                groups.join("; ")
            ));
        }
    } else {
        out.push_str("No matches.\n");
    }
    let codegen = param_str(values, "codegen");
    if !codegen.is_empty() && codegen != "none" {
        out.push_str("\n\n");
        out.push_str(&regex_snippet(codegen, pattern, &flags));
        out.push('\n');
    }
    Ok(Outcome {
        text: out,
        status: Some(format!("{count} matches")),
        preview: Preview::None,
    })
}

/// 调试器模式：逐位置回放匹配/失败步骤（复用共享 `regex_debug_inner`，最多输出 500 步）。
#[allow(clippy::format_push_string)]
fn regex_debug(input: &str, pattern: &str, flags: &str, lang: Lang) -> Result<Outcome, String> {
    if input.len() > 1024 * 1024 {
        return Err("input is larger than 1 MiB; narrow it before testing".to_string());
    }
    let debug = logic::regex_lab::regex_debug_inner(pattern, flags, input);
    if !debug.ok {
        return Err(debug.compile_error.map_or_else(
            || "invalid regex".to_string(),
            |error| format!("{}: {}", error.title, error.message),
        ));
    }
    let mut out = format!(
        "Pattern: /{pattern}/{flags}   {} {}\n\n",
        debug.steps.len(),
        bi(lang, "步", "steps")
    );
    for (index, step) in debug.steps.iter().take(500).enumerate() {
        match step.outcome.as_str() {
            "match" => {
                let _ = writeln!(
                    out,
                    "{:>3}. @{} match → {} ({} @{})",
                    index + 1,
                    step.start,
                    step.matched_text.as_deref().unwrap_or(""),
                    bi(lang, "到", "to"),
                    step.end.unwrap_or(0)
                );
            }
            "skip" => {
                let _ = writeln!(
                    out,
                    "{:>3}. @{} {}",
                    index + 1,
                    step.start,
                    bi(lang, "跳过", "skip")
                );
            }
            _ => {
                let _ = writeln!(
                    out,
                    "{:>3}. @{} {}",
                    index + 1,
                    step.start,
                    bi(lang, "失败", "fail")
                );
            }
        }
    }
    if debug.steps.len() > 500 {
        let _ = writeln!(
            out,
            "... {} {}",
            debug.steps.len() - 500,
            bi(lang, "步未显示", "more steps")
        );
    }
    Ok(Outcome {
        text: out,
        status: Some(format!("{} steps", debug.steps.len())),
        preview: Preview::None,
    })
}

fn regex_flags(values: &Values) -> String {
    let mut flags = String::new();
    if param_bool(values, "ignore_case") {
        flags.push('i');
    }
    if param_bool(values, "multiline") {
        flags.push('m');
    }
    if param_bool(values, "dotall") {
        flags.push('s');
    }
    if param_bool(values, "extended") {
        flags.push('x');
    }
    if param_bool(values, "swap_greed") {
        flags.push('U');
    }
    if param_bool(values, "crlf") {
        flags.push('R');
    }
    flags
}

/// 解释模式：逐 token 树，缩进展示嵌套分组/重复体。
#[allow(clippy::format_push_string)]
fn regex_explain(pattern: &str, flags: &str, lang: Lang) -> Result<Outcome, String> {
    let live = logic::regex_lab::regex_live_inner(&logic::regex_lab::RegexLiveInput {
        pattern: pattern.to_string(),
        flags: flags.to_string(),
        test_text: String::new(),
        substitution: String::new(),
    });
    if !live.ok {
        return Err(live.compile_error.map_or_else(
            || "invalid regex".to_string(),
            |error| format!("{}: {}", error.title, error.message),
        ));
    }
    let mut out = format!(
        "Pattern: /{pattern}/{flags}\n{}:\n\n",
        bi(lang, "解释", "Explanation")
    );
    for node in &live.explain {
        push_explain(&mut out, node, 0);
    }
    Ok(Outcome {
        text: out,
        status: Some(format!("{} tokens", live.explain.len())),
        preview: Preview::None,
    })
}

#[allow(clippy::format_push_string)]
fn push_explain(out: &mut String, node: &logic::regex_lab::RegexExplainNode, depth: usize) {
    out.push_str(&format!(
        "{}{}  {}\n",
        "  ".repeat(depth),
        node.token,
        node.title
    ));
    if !node.description.is_empty() {
        out.push_str(&format!("{}  {}\n", "  ".repeat(depth), node.description));
    }
    for child in &node.children {
        push_explain(out, child, depth + 1);
    }
}

/// 单测模式：输入每行一个用例。
///
/// - `text`：期望匹配；
/// - `!text`：期望不匹配；
/// - `text => expected`：期望整体匹配文本严格等于 `expected`。
#[allow(clippy::format_push_string)]
fn regex_tests(input: &str, pattern: &str, flags: &str, lang: Lang) -> Result<Outcome, String> {
    let cases = parse_regex_cases(input)?;
    if cases.is_empty() {
        return Err(bi(
            lang,
            "单测模式需要每行一个用例：文本 / !文本 / 文本 => 期望",
            "Tests mode expects one case per line: text / !text / text => expected",
        )
        .to_string());
    }
    let result = logic::regex_lab::regex_tests_inner(pattern, flags, &cases);
    if !result.ok {
        return Err(result.compile_error.map_or_else(
            || "invalid regex".to_string(),
            |error| format!("{}: {}", error.title, error.message),
        ));
    }
    let mut out = format!(
        "Pattern: /{pattern}/{flags}\n{}: {} passed / {} failed\n\n",
        bi(lang, "单元测试", "Unit tests"),
        result.passed,
        result.failed
    );
    for case in &result.results {
        out.push_str(&format!(
            "[{}] {}",
            if case.passed { "PASS" } else { "FAIL" },
            case.description
        ));
        if !case.reason.is_empty() {
            out.push_str(&format!(" — {}", case.reason));
        }
        out.push('\n');
    }
    Ok(Outcome {
        text: out,
        status: Some(format!(
            "{} passed / {} failed",
            result.passed, result.failed
        )),
        preview: Preview::None,
    })
}

fn parse_regex_cases(input: &str) -> Result<Vec<logic::regex_lab::RegexTestCase>, String> {
    let mut cases = Vec::new();
    for (index, line) in input.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (negated, rest) = line
            .strip_prefix('!')
            .map_or((false, line), |rest| (true, rest.trim_start()));
        let (text, expected) = rest
            .split_once("=>")
            .map_or((rest, None), |(text, expected)| {
                (text.trim(), Some(expected.trim().to_string()))
            });
        if text.is_empty() {
            return Err(format!("case {}: empty test text", index + 1));
        }
        cases.push(logic::regex_lab::RegexTestCase {
            description: line.to_string(),
            text: text.to_string(),
            should_match: !negated,
            expected_match: expected,
            expected_groups: Vec::new(),
        });
    }
    Ok(cases)
}

/// 1-based 行号与列号（列按字符计）。
fn line_col(text: &str, offset: usize) -> (usize, usize) {
    let before = &text[..offset.min(text.len())];
    let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
    let column = before.rfind('\n').map_or_else(
        || before.chars().count(),
        |index| before[index + 1..].chars().count(),
    ) + 1;
    (line, column)
}

/// 单行展示：换行/制表转义并按字符截断。
fn one_line(text: &str, limit: usize) -> String {
    let mut flat = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\n' => flat.push_str("\\n"),
            '\r' => flat.push_str("\\r"),
            '\t' => flat.push_str("\\t"),
            _ => flat.push(ch),
        }
    }
    if flat.chars().count() > limit {
        let mut truncated: String = flat.chars().take(limit).collect();
        truncated.push('…');
        return truncated;
    }
    flat
}

/// 生成 Rust / JavaScript / Python 的正则调用片段。
fn regex_snippet(language: &str, pattern: &str, flags: &str) -> String {
    let literal = serde_json::to_string(pattern).unwrap_or_else(|_| format!("\"{pattern}\""));
    match language {
        "rust" => format!(
            "// Rust (regex crate)\nlet re = regex::RegexBuilder::new({literal})\n    .case_insensitive({})\n    .multi_line({})\n    .dot_matches_new_line({})\n    .ignore_whitespace({})\n    .swap_greed({})\n    .crlf({})\n    .build()?;\nfor caps in re.captures_iter(input) {{\n    println!(\"{{:?}}\", caps.get(0).map(|m| m.as_str()));\n}}",
            flags.contains('i'),
            flags.contains('m'),
            flags.contains('s'),
            flags.contains('x'),
            flags.contains('U'),
            flags.contains('R')
        ),
        "javascript" => format!(
            "// JavaScript (x flag is not supported)\nconst re = new RegExp({literal}, \"{}{}{}\");\nfor (const match of input.matchAll(re)) {{\n  console.log(match[0]);\n}}",
            if flags.contains('i') { "i" } else { "" },
            if flags.contains('m') { "m" } else { "" },
            if flags.contains('s') { "s" } else { "" }
        ),
        "python" => {
            let mut py_flags = Vec::new();
            if flags.contains('i') {
                py_flags.push("re.IGNORECASE");
            }
            if flags.contains('m') {
                py_flags.push("re.MULTILINE");
            }
            if flags.contains('s') {
                py_flags.push("re.DOTALL");
            }
            if flags.contains('x') {
                py_flags.push("re.VERBOSE");
            }
            let flags = if py_flags.is_empty() {
                "0".to_string()
            } else {
                py_flags.join(" | ")
            };
            format!(
                "# Python\nimport re\npattern = re.compile({literal}, {flags})\nfor match in pattern.finditer(text):\n    print(match.group(0))"
            )
        }
        "java" => {
            logic::regex_lab::codegen_inner(
                logic::regex_lab::CodegenLanguage::Java,
                pattern,
                flags,
                None,
            )
            .code
        }
        "csharp" => {
            logic::regex_lab::codegen_inner(
                logic::regex_lab::CodegenLanguage::Csharp,
                pattern,
                flags,
                None,
            )
            .code
        }
        "go" => {
            logic::regex_lab::codegen_inner(
                logic::regex_lab::CodegenLanguage::Go,
                pattern,
                flags,
                None,
            )
            .code
        }
        _ => String::new(),
    }
}

fn build_regex(pattern: &str, flags: &str) -> Result<regex::Regex, String> {
    let mut builder = regex::RegexBuilder::new(pattern);
    builder.case_insensitive(flags.contains('i'));
    builder.multi_line(flags.contains('m'));
    builder.dot_matches_new_line(flags.contains('s'));
    builder.ignore_whitespace(flags.contains('x'));
    builder.swap_greed(flags.contains('U'));
    builder.crlf(flags.contains('R'));
    builder
        .build()
        .map_err(|error| format!("regex compile error: {error}"))
}

fn json_format(input: &str, values: &Values, minify: bool, lang: Lang) -> Result<Outcome, String> {
    if input.trim().is_empty() {
        return ok("");
    }
    let parse = || {
        crate::logic::json_ops::parse_smart(input).map_err(|error| {
            format!(
                "{}: {error}",
                bi(lang, "JSON 解析失败", "JSON parse failed")
            )
        })
    };
    let target = param_str(values, "target");
    if !target.is_empty() && target != "none" {
        use crate::logic::json_formats::{DataFormat, convert};
        let format = match target {
            "yaml" => DataFormat::Yaml,
            "xml" => DataFormat::Xml,
            "toml" => DataFormat::Toml,
            "json5" => DataFormat::Json5,
            "properties" => DataFormat::Properties,
            "url" => DataFormat::UrlParams,
            "csv" => DataFormat::Csv,
            other => {
                return Err(format!(
                    "{}: {other}",
                    bi(lang, "未知目标格式", "Unknown target format")
                ));
            }
        };
        let value = parse()?;
        let text = convert(&value, format)
            .map_err(|key| crate::i18n::lookup(lang, &key).map_or(key, str::to_string))?;
        return Ok(Outcome {
            status: Some(format!("→ {target}")),
            text,
            preview: Preview::None,
        });
    }
    let entity = param_str(values, "entity");
    if !entity.is_empty() && entity != "none" {
        use crate::logic::json_entity::{EntityLanguage, generate_entity_code};
        let language = match entity {
            "typescript" => EntityLanguage::TypeScript,
            "java" => EntityLanguage::Java,
            "go" => EntityLanguage::Go,
            "rust" => EntityLanguage::Rust,
            "python" => EntityLanguage::Python,
            "csharp" => EntityLanguage::CSharp,
            other => {
                return Err(format!(
                    "{}: {other}",
                    bi(lang, "未知实体语言", "Unknown entity language")
                ));
            }
        };
        let value = parse()?;
        let code = generate_entity_code(&value, language, "Root", lang);
        return Ok(Outcome {
            status: Some(format!("generated {entity}")),
            text: code,
            preview: Preview::None,
        });
    }
    let query = param_str(values, "jsonpath").trim();
    if !query.is_empty() {
        let value = parse()?;
        let (result, status) = if param_str(values, "engine") == "jmespath" {
            let compiled = jmespath::compile(query).map_err(|error| {
                format!(
                    "{}: {error}",
                    bi(lang, "JMESPath 表达式错误", "Invalid JMESPath expression")
                )
            })?;
            let found = compiled.search(&value).map_err(|error| {
                format!(
                    "{}: {error}",
                    bi(lang, "JMESPath 表达式错误", "Invalid JMESPath expression")
                )
            })?;
            let variable: &jmespath::Variable = &found;
            let result = serde_json::to_value(variable).unwrap_or(Value::Null);
            let count = result.as_array().map_or(1, Vec::len);
            (result, format!("JMESPath {count} results"))
        } else {
            use jsonpath_rust::JsonPath as _;
            let found = value.query(query).map_err(|error| {
                format!(
                    "{}: {error}",
                    bi(lang, "JSONPath 表达式错误", "Invalid JSONPath expression")
                )
            })?;
            let result = Value::Array(found.into_iter().cloned().collect());
            let count = result.as_array().map_or(0, Vec::len);
            (result, format!("JSONPath {count} results"))
        };
        let text = serde_json::to_string_pretty(&result).map_err(|error| {
            format!(
                "{}: {error}",
                bi(lang, "JSON 序列化失败", "JSON serialization failed")
            )
        })?;
        return Ok(Outcome {
            status: Some(status),
            text,
            preview: Preview::None,
        });
    }
    // 与 Tauri `parseSmart` 同口径：非 JSON 输入（JSON5 / XML / URL / Properties /
    // YAML / TOML）先转成 JSON，再交给格式化后端；键排序也在值上递归应用。
    let sort = param_str(values, "sort");
    let mut extras = Vec::new();
    if let Some(label) = crate::logic::json_ops::detected_format_label(input) {
        extras.push(label.to_string());
    } else if crate::logic::json_ops::looks_like_escaped_json(input) {
        extras.push("escaped".to_string());
    }
    let sort_mode = json_sort_mode(sort);
    let strict = serde_json::from_str::<serde::de::IgnoredAny>(input).is_ok();
    let prepared = if !strict || sort_mode.is_some() {
        let mut value = parse()?;
        if let Some((mode, descending)) = sort_mode {
            value = crate::logic::json_ops::sort_json_keys_by(&value, mode, descending);
            extras.push(format!("sort {sort}"));
        }
        Some(serde_json::to_string(&value).map_err(|error| {
            format!(
                "{}: {error}",
                bi(lang, "JSON 序列化失败", "JSON serialization failed")
            )
        })?)
    } else {
        None
    };
    let format_input = prepared.as_deref().unwrap_or(input);
    let indent = param_str(values, "indent");
    let use_tabs = indent == "tab";
    let indent_value = if use_tabs {
        2
    } else {
        indent.parse::<u32>().unwrap_or(2)
    };
    let mut params = vec![
        ("indent", Value::from(indent_value)),
        ("use_tabs", Value::Bool(use_tabs)),
    ];
    if minify || param_bool(values, "minify") {
        params.push(("minify", Value::Bool(true)));
    }
    let output = backend::run_text("json_formatter", format_input, &params)?;
    let mut status = output.meta.as_ref().map(|meta| {
        format!(
            "{} B → {} B · {} ms",
            meta.input_bytes, meta.output_bytes, meta.duration_ms
        )
    });
    if let Some(stats) = output.extra.as_ref().and_then(|extra| extra.get("stats")) {
        let keys = stats.get("keys").and_then(Value::as_u64).unwrap_or(0);
        let depth = stats.get("maxDepth").and_then(Value::as_u64).unwrap_or(0);
        status = Some(status.map_or_else(
            || format!("{keys} keys · depth {depth}"),
            |status| format!("{status} · {keys} keys · depth {depth}"),
        ));
    }
    if !extras.is_empty() {
        let prefix = extras.join(" · ");
        status =
            Some(status.map_or_else(|| prefix.clone(), |status| format!("{prefix} · {status}")));
    }
    Ok(Outcome {
        text: output.text,
        status,
        preview: Preview::None,
    })
}

/// JSON 键排序字段值 → (`json_ops` 排序模式, 是否降序)；`none` / 未知值不排序。
fn json_sort_mode(value: &str) -> Option<(crate::logic::json_ops::SortMode, bool)> {
    use crate::logic::json_ops::SortMode;
    Some(match value {
        "alpha_asc" => (SortMode::Alpha, false),
        "alpha_desc" => (SortMode::Alpha, true),
        "alpha_insensitive_asc" => (SortMode::AlphaInsensitive, false),
        "alpha_insensitive_desc" => (SortMode::AlphaInsensitive, true),
        "natural_asc" => (SortMode::Natural, false),
        "natural_desc" => (SortMode::Natural, true),
        "length_asc" => (SortMode::Length, false),
        "length_desc" => (SortMode::Length, true),
        "hex_asc" => (SortMode::Hex, false),
        "hex_desc" => (SortMode::Hex, true),
        "reverse" => (SortMode::Reverse, false),
        "random" => (SortMode::Random, false),
        _ => return None,
    })
}

/// JSON 快捷动作：任意文本 → JSON 字符串字面量（写入输出框，输入不变）。
pub fn json_escape(input: &str) -> String {
    crate::logic::json_ops::escape_json_string(input)
}

/// JSON 快捷动作：转义字符串 → 原始文本（写入输出框，输入不变）。
///
/// # Errors
///
/// 输入不是合法的转义字符串时返回解析错误。
pub fn json_unescape(input: &str) -> Result<String, String> {
    crate::logic::json_ops::unescape_json_string(input)
}

/// JSON 快捷动作：展开字符串叶子里的 JSON 文本。
///
/// 返回 `(2 空格缩进的 JSON, 展开次数)`；次数为 0 时调用方不应改写输入。
///
/// # Errors
///
/// 输入无法按任意支持格式解析时返回错误。
pub fn json_expand_nested(input: &str) -> Result<(String, usize), String> {
    let value = crate::logic::json_ops::parse_smart(input)?;
    let (value, count) = crate::logic::json_ops::expand_nested_json(&value);
    let text = serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?;
    Ok((text, count))
}

/// JSON 快捷动作：时间戳 ↔ 日期文本批量互转。
///
/// 返回 `(2 空格缩进的 JSON, 转换次数)`；次数为 0 时调用方不应改写输入。
///
/// # Errors
///
/// 输入无法按任意支持格式解析时返回错误。
pub fn json_convert_timestamps(input: &str, to_date: bool) -> Result<(String, usize), String> {
    let value = crate::logic::json_ops::parse_smart(input)?;
    let (value, count) = if to_date {
        crate::logic::json_ops::timestamps_to_dates(&value)
    } else {
        crate::logic::json_ops::dates_to_timestamps(&value)
    };
    let text = serde_json::to_string_pretty(&value).map_err(|error| error.to_string())?;
    Ok((text, count))
}

fn sql(input: &str, values: &Values) -> Result<Outcome, String> {
    use logic::sql_fmt::{Indent, KeywordCase, SqlDialect};
    let dialect = match param_str(values, "dialect") {
        "mysql" => SqlDialect::MySql,
        "postgresql" => SqlDialect::PostgreSql,
        "sqlite" => SqlDialect::Sqlite,
        "mariadb" => SqlDialect::MariaDb,
        "tsql" => SqlDialect::TransactSql,
        "plsql" => SqlDialect::PlSql,
        "bigquery" => SqlDialect::BigQuery,
        "db2" => SqlDialect::Db2,
        "hive" => SqlDialect::Hive,
        "singlestore" => SqlDialect::SingleStoreDb,
        "trino" => SqlDialect::Trino,
        _ => SqlDialect::StandardSql,
    };
    let indent = match param_str(values, "indent") {
        "4" => Indent::Four,
        "tab" => Indent::Tab,
        _ => Indent::Two,
    };
    let case = match param_str(values, "case") {
        "lower" => KeywordCase::Lower,
        "preserve" => KeywordCase::Preserve,
        _ => KeywordCase::Upper,
    };
    let out = logic::sql_fmt::format(input, dialect, case, indent, param_bool(values, "minify"))?;
    ok(out)
}

fn xml(input: &str, values: &Values) -> Result<Outcome, String> {
    use logic::xml_fmt::IndentMode;
    let mode = match param_str(values, "indent") {
        "4" => IndentMode::Four,
        "tab" => IndentMode::Tab,
        _ => IndentMode::Two,
    };
    let mode = if param_bool(values, "minify") {
        IndentMode::Minify
    } else {
        mode
    };
    let out = logic::xml_fmt::format_with(input, mode, param_bool(values, "attributes"))?;
    ok(out)
}

#[allow(clippy::format_push_string)]
fn yaml(input: &str, values: &Values) -> Result<Outcome, String> {
    use logic::yaml_fmt::Indent;
    let indent = match param_str(values, "indent") {
        "4" => Indent::Four,
        "minify" | "tab" => Indent::Minify,
        _ => Indent::Two,
    };
    let out = logic::yaml_fmt::format_with(input, param_bool(values, "sort_keys"), indent)
        .map_err(|error| {
            if let Some(line) = error.line {
                format!("{} (line {line})", error.message)
            } else {
                error.message
            }
        })?;
    if param_bool(values, "split_documents") {
        let docs: Vec<&str> = out.split("\n---\n").collect();
        if docs.len() > 1 {
            let mut joined = String::new();
            for (index, doc) in docs.iter().enumerate() {
                if index > 0 {
                    joined.push_str(&format!("\n// ---- document {} ----\n", index + 1));
                }
                joined.push_str(doc);
            }
            return ok(joined);
        }
    }
    ok(out)
}

fn toml(input: &str, values: &Values) -> Result<Outcome, String> {
    if input.trim().is_empty() {
        return ok("");
    }
    let indent: u32 = if param_str(values, "indent") == "4" {
        4
    } else {
        2
    };
    let output = backend::run_text(
        "toml_formatter",
        input,
        &[
            ("indent", Value::from(indent)),
            (
                "align_entries",
                Value::Bool(param_bool(values, "align_entries")),
            ),
            (
                "reorder_keys",
                Value::Bool(param_bool(values, "reorder_keys")),
            ),
        ],
    )?;
    ok(output.text)
}

fn hash(
    input: &str,
    values: &Values,
    file: Option<&std::path::Path>,
    control: &RunControl,
) -> Result<Outcome, String> {
    let encoding = param_str(values, "encoding");
    let uppercase = param_bool(values, "uppercase");
    let source = param_str(values, "source");
    let use_file = source == "file" || (source.is_empty() && file.is_some());

    if use_file {
        let path = file.ok_or_else(|| "choose a file first".to_string())?;
        return hash_file(path, encoding, uppercase, control);
    }

    let mut lines = Vec::new();
    for algorithm in ["md5", "sha1", "sha256", "sha512", "blake3"] {
        let output = backend::run_text(
            "hash_calculator",
            input,
            &[("algorithm", Value::String(algorithm.to_string()))],
        )?;
        let mut value = output.text;
        if encoding == "base64" {
            let bytes = hex::decode(&value).map_err(|error| error.to_string())?;
            value = STANDARD.encode(bytes);
        } else if uppercase {
            value = value.to_uppercase();
        }
        lines.push(format!("{}  {}", algorithm.to_uppercase(), value));
    }
    Ok(Outcome {
        text: lines.join("\n"),
        status: Some(format!("{} B · 5 algorithms", input.len())),
        preview: Preview::None,
    })
}

/// 单次读取文件，同时更新五种哈希，按块回写进度并响应取消。
fn hash_file(
    path: &std::path::Path,
    encoding: &str,
    uppercase: bool,
    control: &RunControl,
) -> Result<Outcome, String> {
    use md5::Md5;
    use sha1::Sha1;
    use sha2::{Digest as _, Sha256, Sha512};

    let started = std::time::Instant::now();
    let mut file =
        std::fs::File::open(path).map_err(|error| format!("read {}: {error}", path.display()))?;
    let total = file.metadata().map_or(0, |meta| meta.len());
    if total == 0 {
        return Err("file is empty".to_string());
    }
    let mut md5 = Md5::new();
    let mut sha1 = Sha1::new();
    let mut sha256 = Sha256::new();
    let mut sha512 = Sha512::new();
    let mut blake3 = blake3::Hasher::new();
    let mut buffer = vec![0_u8; 1024 * 1024];
    let mut read = 0_u64;
    loop {
        if control.cancelled() {
            return Err(CANCELLED.to_string());
        }
        let count = file
            .read(&mut buffer)
            .map_err(|error| format!("read {}: {error}", path.display()))?;
        if count == 0 {
            break;
        }
        let chunk = &buffer[..count];
        md5.update(chunk);
        sha1.update(chunk);
        sha256.update(chunk);
        sha512.update(chunk);
        blake3.update(chunk);
        read += count as u64;
        control.set_progress(((read.saturating_mul(100)) / total).min(99) as u8);
    }
    if read == 0 {
        return Err("file is empty".to_string());
    }

    let values = [
        ("MD5", hex::encode(md5.finalize())),
        ("SHA1", hex::encode(sha1.finalize())),
        ("SHA256", hex::encode(sha256.finalize())),
        ("SHA512", hex::encode(sha512.finalize())),
        ("BLAKE3", blake3.finalize().to_hex().to_string()),
    ];
    let mut lines = Vec::with_capacity(values.len());
    for (algorithm, value) in values {
        let value = if encoding == "base64" {
            let bytes = hex::decode(&value).map_err(|error| error.to_string())?;
            STANDARD.encode(bytes)
        } else if uppercase {
            value.to_uppercase()
        } else {
            value
        };
        lines.push(format!("{algorithm}  {value}"));
    }
    control.set_progress(100);
    Ok(Outcome {
        text: lines.join("\n"),
        status: Some(format!(
            "{} B · {} ms",
            total,
            started.elapsed().as_millis()
        )),
        preview: Preview::None,
    })
}

fn lorem(values: &Values) -> Result<Outcome, String> {
    use logic::lorem::Granularity;
    let granularity = match param_str(values, "kind") {
        "words" => Granularity::Words,
        "sentences" => Granularity::Sentences,
        _ => Granularity::Paragraphs,
    };
    let count = param_usize(values, "count").clamp(1, 999);
    ok(logic::lorem::generate_with_os(
        granularity,
        count,
        param_bool(values, "start_lorem"),
    ))
}

fn password(values: &Values) -> Result<Outcome, String> {
    use logic::password::{PasswordOptions, generate};
    let mut options = PasswordOptions {
        length: param_usize(values, "length").clamp(4, 256),
        lower: param_bool(values, "lowercase"),
        upper: param_bool(values, "uppercase"),
        digits: param_bool(values, "digits"),
        symbols: param_bool(values, "symbols"),
        exclude_ambiguous: param_bool(values, "exclude_ambiguous"),
    };
    if !options.lower && !options.upper && !options.digits && !options.symbols {
        options.lower = true;
    }
    let count = param_usize(values, "count").clamp(1, 1000);
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        out.push(generate(options).map_err(str::to_string)?);
    }
    Ok(Outcome {
        text: out.join("\n"),
        status: Some(format!(
            "{} chars · {} bit",
            options.length,
            options.entropy()
        )),
        preview: Preview::None,
    })
}

/// 生成二维码 SVG（矢量导出，静区与 GPUI 版一致固定 2 模块）。
pub fn qr_svg(input: &str, values: &Values) -> Result<String, String> {
    use qrcode::EcLevel;
    use qrcode::QrCode;
    use std::fmt::Write as _;

    if input.is_empty() {
        return Err("empty input".to_string());
    }
    let ec = match param_str(values, "ec") {
        "L" => EcLevel::L,
        "Q" => EcLevel::Q,
        "H" => EcLevel::H,
        _ => EcLevel::M,
    };
    let code = QrCode::with_error_correction_level(input.as_bytes(), ec)
        .map_err(|error| error.to_string())?;
    let modules = code.width();
    let quiet = 2;
    let size = modules + quiet * 2;
    let colors = code.to_colors();
    let mut path = String::new();
    for y in 0..modules {
        for x in 0..modules {
            if colors[y * modules + x] == qrcode::Color::Dark {
                write!(path, "M{} {}h1v1h-1z", x + quiet, y + quiet)
                    .map_err(|error| error.to_string())?;
            }
        }
    }
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {size} {size}\" shape-rendering=\"crispEdges\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/><path d=\"{path}\" fill=\"#000000\"/></svg>"
    ))
}

fn qrcode(input: &str, values: &Values, file: Option<&std::path::Path>) -> Result<Outcome, String> {
    use qrcode::EcLevel;
    use qrcode::QrCode;

    if param_str(values, "mode") == "scan" {
        let Some(path) = file else {
            return Err("choose a QR image to scan".to_string());
        };
        let image =
            image::open(path).map_err(|error| format!("read {}: {error}", path.display()))?;
        let (width, height) = (image.width(), image.height());
        let mut prepared = rqrr::PreparedImage::prepare(image.to_luma8());
        let grids = prepared.detect_grids();
        let Some(grid) = grids.first() else {
            return Err("no QR code found in image".to_string());
        };
        let (_meta, content) = grid
            .decode()
            .map_err(|error| format!("QR decode failed: {error}"))?;
        return Ok(Outcome {
            text: content,
            status: Some(format!("{width} × {height} px")),
            preview: Preview::None,
        });
    }

    if input.is_empty() {
        return ok("");
    }
    let ec = match param_str(values, "ec") {
        "L" => EcLevel::L,
        "Q" => EcLevel::Q,
        "H" => EcLevel::H,
        _ => EcLevel::M,
    };
    let code = QrCode::with_error_correction_level(input.as_bytes(), ec)
        .map_err(|error| error.to_string())?;
    let modules = code.width();
    let margin = param_usize(values, "margin").min(16);
    let target = param_usize(values, "size").clamp(64, 1024);
    let cells = modules + margin * 2;
    let scale = (target / cells).max(2) as u32;
    let side = cells as u32 * scale;
    let mut pixels = vec![255_u8; side as usize * side as usize * 4];
    let colors = code.to_colors();
    for y in 0..modules {
        for x in 0..modules {
            if colors[y * modules + x] != qrcode::Color::Dark {
                continue;
            }
            let px = (x + margin) as u32 * scale;
            let py = (y + margin) as u32 * scale;
            for dy in 0..scale {
                for dx in 0..scale {
                    let offset = (((py + dy) * side + px + dx) * 4) as usize;
                    pixels[offset..offset + 4].copy_from_slice(&[0, 0, 0, 255]);
                }
            }
        }
    }
    let image = image::RgbaImage::from_raw(side, side, pixels)
        .ok_or_else(|| "QR image buffer size mismatch".to_string())?;
    let mut cursor = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut cursor, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    let bytes = cursor.into_inner();
    Ok(Outcome {
        text: format!(
            "{modules} × {modules} modules\nEC: {}\n{side} × {side} px\n{} B",
            param_str(values, "ec"),
            bytes.len()
        ),
        status: Some(format!("{modules} modules · {} B", bytes.len())),
        preview: Preview::File {
            bytes,
            name: "qrcode.png".to_string(),
            filter: "PNG image",
            extensions: &["png"],
        },
    })
}

fn uuid(values: &Values) -> Result<Outcome, String> {
    let count = param_usize(values, "count").clamp(1, 1000);
    let version = param_str(values, "version").to_string();
    let output = backend::run_text(
        "uuid_generator",
        "",
        &[
            ("version", Value::String(version)),
            ("count", Value::from(count)),
            ("uppercase", Value::Bool(param_bool(values, "uppercase"))),
            // 连字符默认开启；缺省参数（旧调用）保持 36 字符格式。
            (
                "hyphens",
                Value::Bool(
                    values
                        .get("hyphens")
                        .and_then(Value::as_bool)
                        .unwrap_or(true),
                ),
            ),
        ],
    )?;
    ok(output.text)
}

fn ulid(values: &Values) -> Result<Outcome, String> {
    let count = param_usize(values, "count").clamp(1, 1000);
    let out: Vec<String> = (0..count).map(|_| logic::ulid::generate()).collect();
    ok(out.join("\n"))
}

fn nanoid(values: &Values) -> Result<Outcome, String> {
    let size = param_usize(values, "size").clamp(2, 255);
    let count = param_usize(values, "count").clamp(1, 1000);
    let custom = param_str(values, "alphabet");
    let alphabet = if custom.is_empty() {
        logic::nanoid::DEFAULT_ALPHABET
    } else {
        custom
    };
    let out: Vec<String> = (0..count)
        .map(|_| logic::nanoid::generate(size, alphabet))
        .collect();
    ok(out.join("\n"))
}

fn hmac(input: &str, values: &Values) -> Result<Outcome, String> {
    use logic::hmac::{Algorithm, Encoding, compute};
    let algorithm = match param_str(values, "algorithm") {
        "sha1" => Algorithm::Sha1,
        "sha512" => Algorithm::Sha512,
        "sha224" => Algorithm::Sha224,
        "sha384" => Algorithm::Sha384,
        _ => Algorithm::Sha256,
    };
    let encoding = match param_str(values, "encoding") {
        "base64" => Encoding::Base64,
        "base64url" => Encoding::Base64Url,
        _ => Encoding::Hex,
    };
    let secret = param_str(values, "secret");
    ok(compute(input, secret, algorithm, encoding))
}

fn otp(input: &str, values: &Values) -> Result<Outcome, String> {
    let secret = {
        let typed = input.trim();
        if typed.is_empty() {
            param_str(values, "secret").trim()
        } else {
            typed
        }
    }
    .replace(' ', "");
    let key = base32_decode(&secret)?;
    let digits = param_usize(values, "digits").clamp(6, 8);
    let period = param_usize(values, "period").clamp(10, 120) as u64;
    let mode = param_str(values, "mode");
    let counter = if mode == "hotp" {
        param_usize(values, "counter") as u64
    } else {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs());
        now / period
    };
    let code = hotp(&key, counter, digits);
    if param_bool(values, "verify") {
        let candidate = param_str(values, "code").trim();
        let matched = constant_time_eq(code.as_bytes(), candidate.as_bytes());
        return Ok(Outcome {
            text: code,
            status: Some(if matched { "verified" } else { "mismatch" }.to_string()),
            preview: Preview::None,
        });
    }
    let status = if mode == "hotp" {
        Some(format!("HOTP counter {counter}"))
    } else {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |duration| duration.as_secs());
        Some(format!("expires in {}s", period - now % period))
    };
    Ok(Outcome {
        text: code,
        status,
        preview: Preview::None,
    })
}

/// 常数时间比较（长度公开，逐字节 XOR 累积），避免按前缀提前返回。
fn constant_time_eq(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter()
        .zip(right)
        .fold(0_u8, |acc, (a, b)| acc | (a ^ b))
        == 0
}

fn hotp(key: &[u8], counter: u64, digits: usize) -> String {
    use hmac::{Hmac, Mac};
    use sha1::Sha1;
    let Ok(mut mac) = <Hmac<Sha1> as Mac>::new_from_slice(key) else {
        return String::new();
    };
    mac.update(&counter.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = (digest[19] & 0x0f) as usize;
    let binary = ((u32::from(digest[offset]) & 0x7f) << 24)
        | (u32::from(digest[offset + 1]) << 16)
        | (u32::from(digest[offset + 2]) << 8)
        | u32::from(digest[offset + 3]);
    let code = binary % 10u32.pow(digits as u32);
    format!("{code:0digits$}")
}

fn base32_decode(input: &str) -> Result<Vec<u8>, String> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
    let mut bits = 0_u64;
    let mut bit_count = 0_u32;
    let mut out = Vec::new();
    for byte in input.bytes() {
        if byte == b'=' {
            break;
        }
        let value = ALPHABET
            .iter()
            .position(|candidate| *candidate == byte.to_ascii_uppercase())
            .ok_or_else(|| "secret is not valid base32".to_string())? as u64;
        bits = (bits << 5) | value;
        bit_count += 5;
        if bit_count >= 8 {
            bit_count -= 8;
            out.push(((bits >> bit_count) & 0xff) as u8);
        }
    }
    Ok(out)
}

fn aes(input: &str, values: &Values) -> Result<Outcome, String> {
    let key = param_str(values, "key");
    let use_passphrase = param_str(values, "key_mode") != "raw";
    let result = if param_str(values, "direction") == "decrypt" {
        logic::aes::decrypt(input.trim(), key, use_passphrase)?
    } else {
        logic::aes::encrypt(input, key, use_passphrase)?
    };
    ok(result)
}

fn cron(input: &str, values: &Values, lang: Lang) -> Result<Outcome, String> {
    use chrono::Local;
    use chrono_tz::Tz;
    let count = param_usize(values, "count").clamp(1, 100);
    let expression = input.trim();
    if expression.is_empty() {
        return ok("");
    }
    let include_seconds = param_bool(values, "include_seconds");
    let schedule = logic::cron::Schedule::parse(expression, include_seconds).map_err(|error| {
        match error.0 {
            "tools.cron_parser.error_five_parts_required" => bi(
                lang,
                "标准 Cron 表达式应为 5 段(分 时 日 月 周)",
                "A standard cron expression must have 5 fields (minute hour day month weekday)",
            )
            .to_string(),
            "tools.cron_parser.error_seconds_required" => bi(
                lang,
                "包含秒的 Cron 表达式应为 6 段",
                "A cron expression with seconds must have 6 fields",
            )
            .to_string(),
            _ => bi(lang, "Cron 表达式无效", "Invalid cron expression").to_string(),
        }
    })?;
    let timezone = param_str(values, "timezone").trim();
    let now = Local::now();
    let description = logic::cron_describe::describe(expression, include_seconds, lang);
    let mut lines = vec![
        format!("Cron: {expression}"),
        format!("{}: {description}", bi(lang, "自然语言描述", "Description")),
        String::new(),
        format!("{}:", bi(lang, "接下来", "Next runs")),
    ];
    if timezone.is_empty() {
        for time in schedule.upcoming(now, count) {
            lines.push(time.format("%Y-%m-%d %H:%M:%S %:z").to_string());
        }
        lines.push(String::new());
        lines.push(format!("{}:", bi(lang, "上次执行", "Previous runs")));
        for time in schedule.previous_in(Local::now(), count) {
            lines.push(time.format("%Y-%m-%d %H:%M:%S %:z").to_string());
        }
    } else {
        let tz: Tz = timezone
            .parse()
            .map_err(|_| format!("unknown time zone: {timezone}"))?;
        let aware = now.with_timezone(&tz);
        for time in schedule.upcoming_in(aware, count) {
            lines.push(format!("{} ({})", time.format("%Y-%m-%d %H:%M:%S %:z"), tz));
        }
        lines.push(String::new());
        lines.push(format!("{}:", bi(lang, "上次执行", "Previous runs")));
        for time in schedule.previous_in(aware, count) {
            lines.push(format!("{} ({})", time.format("%Y-%m-%d %H:%M:%S %:z"), tz));
        }
    }
    ok(lines.join("\n"))
}

fn ipv4(input: &str, values: &Values) -> Result<Outcome, String> {
    let prefix = param_usize(values, "prefix").min(32);
    let base = input.trim();
    let expression = if base.contains('/') {
        base.to_string()
    } else {
        format!("{base}/{prefix}")
    };
    let info = logic::ipv4::parse_cidr(&expression)
        .ok_or_else(|| "invalid IPv4 address or prefix".to_string())?;
    let mut lines = vec![
        format!("Address:      {}", logic::ipv4::to_ip(info.ip)),
        format!("Prefix:       /{}", info.prefix),
        format!("Network:      {}", logic::ipv4::to_ip(info.network)),
        format!("Netmask:      {}", logic::ipv4::to_ip(info.netmask)),
        format!("Wildcard:     {}", logic::ipv4::to_ip(info.wildcard)),
        format!("Broadcast:    {}", logic::ipv4::to_ip(info.broadcast)),
        format!(
            "Host range:   {} – {}",
            logic::ipv4::to_ip(info.first_host),
            logic::ipv4::to_ip(info.last_host)
        ),
        format!("Total:        {}", info.total_addrs),
        format!("Usable hosts: {}", info.usable_hosts),
        format!("Binary:       {}", logic::ipv4::to_binary(info.ip)),
        format!("Binary mask:  {}", logic::ipv4::to_binary(info.netmask)),
        format!("Class:        {}", ipv4_class(info.ip)),
        format!("Scope:        {}", ipv4_scope(info.ip)),
    ];
    if param_bool(values, "show_hosts") && info.usable_hosts <= 256 {
        lines.push(String::new());
        lines.push("Hosts:".to_string());
        for host in info.first_host..=info.last_host {
            lines.push(logic::ipv4::to_ip(host));
        }
    }
    let split_prefix = param_usize(values, "split_prefix");
    let base_prefix = u32::from(info.prefix);
    if base_prefix < 32 && split_prefix > base_prefix as usize && split_prefix <= 32 {
        let new_prefix = split_prefix as u32;
        let step = 1_u64 << (32 - new_prefix);
        let total = 1_u64 << (new_prefix - base_prefix);
        let usable = if new_prefix >= 31 { step } else { step - 2 };
        let base = u64::from(info.network);
        let limit = total.min(64);
        lines.push(String::new());
        lines.push(format!(
            "Subnets: {total} × /{new_prefix} ({usable} usable hosts each)"
        ));
        for index in 0..limit {
            let network = base + index * step;
            let broadcast = network + step - 1;
            let first_host = if new_prefix >= 31 {
                network
            } else {
                network + 1
            };
            let last_host = if new_prefix >= 31 {
                broadcast
            } else {
                broadcast - 1
            };
            lines.push(format!(
                "  {}/{new_prefix}  {} – {}",
                logic::ipv4::to_ip(network as u32),
                logic::ipv4::to_ip(first_host as u32),
                logic::ipv4::to_ip(last_host as u32),
            ));
        }
        if total > limit {
            lines.push(format!("  ... +{} more", total - limit));
        }
    }
    ok(lines.join("\n"))
}

/// IPv4 地址类别（按首字节，A–E）。
fn ipv4_class(ip: u32) -> &'static str {
    match ip >> 24 {
        0..=127 => "A",
        128..=191 => "B",
        192..=223 => "C",
        224..=239 => "D (multicast)",
        _ => "E (reserved)",
    }
}

/// IPv4 地址作用域（私有/回环/链路本地/CGNAT/组播/保留/文档/公网）。
fn ipv4_scope(ip: u32) -> &'static str {
    let first = ip >> 24;
    let in_range = |network: u32, prefix: u32| {
        let mask = if prefix == 0 {
            0
        } else {
            u32::MAX << (32 - prefix)
        };
        (ip & mask) == (network & mask)
    };
    if in_range(0x0A00_0000, 8) || in_range(0xAC10_0000, 12) || in_range(0xC0A8_0000, 16) {
        "private"
    } else if in_range(0x7F00_0000, 8) {
        "loopback"
    } else if in_range(0xA9FE_0000, 16) {
        "link-local"
    } else if in_range(0x6440_0000, 10) {
        "carrier-grade NAT"
    } else if in_range(0xE000_0000, 4) {
        "multicast"
    } else if in_range(0xF000_0000, 4) {
        "reserved"
    } else if in_range(0xC000_0200, 24)
        || in_range(0xC633_6400, 24)
        || in_range(0xCB00_7100, 24)
        || in_range(0xC612_0000, 15)
    {
        "documentation / benchmark"
    } else if first == 0 {
        "this network"
    } else {
        "public"
    }
}

fn json_csv(input: &str, values: &Values) -> Result<Outcome, String> {
    use logic::json_csv::{Delimiter, convert_csv_to_json, convert_json_to_csv};
    let delimiter = match param_str(values, "delimiter") {
        ";" => Delimiter::Semicolon,
        "\\t" | "\t" => Delimiter::Tab,
        "|" => Delimiter::Pipe,
        _ => Delimiter::Comma,
    };
    if param_str(values, "direction") == "csv_to_json" {
        let headers = values
            .get("headers")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let infer = values.get("infer").and_then(Value::as_bool).unwrap_or(true);
        let value = convert_csv_to_json(input, delimiter, headers, infer)?;
        return ok(value);
    }
    ok(convert_json_to_csv(
        input,
        delimiter,
        param_bool(values, "deep_flatten"),
    )?)
}

fn timestamp(input: &str, values: &Values, lang: Lang) -> Result<Outcome, String> {
    use chrono::{Local, NaiveDateTime, TimeZone};
    use chrono_tz::Tz;
    if input.trim().is_empty() {
        return ok("");
    }
    let timezone = param_str(values, "timezone").trim();
    if param_str(values, "direction") == "to_ts" {
        let naive = NaiveDateTime::parse_from_str(input.trim(), "%Y-%m-%d %H:%M:%S")
            .or_else(|_| NaiveDateTime::parse_from_str(input.trim(), "%Y-%m-%dT%H:%M:%S"))
            .map_err(|error| format!("invalid date/time: {error}"))?;
        let seconds = if timezone.is_empty() {
            Local
                .from_local_datetime(&naive)
                .single()
                .map_or(0, |time| time.timestamp())
        } else {
            let tz: Tz = timezone
                .parse()
                .map_err(|_| format!("unknown time zone: {timezone}"))?;
            tz.from_local_datetime(&naive)
                .single()
                .map_or(0, |time| time.timestamp())
        };
        return ok(format!(
            "{}: {seconds}\n{}: {}",
            bi(lang, "Unix 秒", "Unix (seconds)"),
            bi(lang, "Unix 毫秒", "Unix (millis)"),
            seconds * 1000
        ));
    }
    let unit = param_str(values, "unit");
    let raw: i64 = input
        .trim()
        .parse()
        .map_err(|_| "timestamp must be an integer".to_string())?;
    let seconds = match unit {
        "s" => raw,
        "us" => raw / 1_000_000,
        _ => raw / 1_000,
    };
    let timezone = if timezone.is_empty() {
        "local".to_string()
    } else {
        timezone.to_string()
    };
    let params = vec![("timezone", Value::String(timezone.clone()))];
    let output = backend::run_text("timestamp_converter", &seconds.to_string(), &params)?;
    let text = timestamp_rows(output.extra.as_ref(), &timezone, lang).unwrap_or(output.text);
    Ok(Outcome {
        text,
        status: None,
        preview: Preview::None,
    })
}

/// 后端 `extra` → 本地化结果行；字段缺失时返回 `None` 回退后端英文汇总。
fn timestamp_rows(extra: Option<&Value>, timezone: &str, lang: Lang) -> Option<String> {
    let extra = extra?;
    let number = |key: &str| extra.get(key).and_then(Value::as_i64);
    let text = |key: &str| extra.get(key).and_then(Value::as_str).map(str::to_string);
    let unix_seconds = number("unix_seconds")?;
    let unix_millis = number("unix_millis")?;
    let iso = text("iso8601")?;
    let local = text("local")?;
    let offset = text("utc_offset")?;
    let local_label = if timezone.eq_ignore_ascii_case("local") {
        bi(lang, "本地时间", "Local time").to_string()
    } else {
        format!("{} ({timezone})", bi(lang, "本地时间", "Local time"))
    };
    let mut lines = vec![
        format!("{}: {unix_seconds}", bi(lang, "Unix 秒", "Unix (seconds)")),
        format!("{}: {unix_millis}", bi(lang, "Unix 毫秒", "Unix (millis)")),
        format!("{}: {iso}", bi(lang, "ISO 8601", "ISO 8601")),
        format!("{local_label}: {local}"),
        format!("{}: {offset}", bi(lang, "UTC 偏移", "UTC offset")),
    ];
    if let Some(index) = number("unix_millis")
        .and_then(|millis| local_weekday_index(millis, timezone))
        .or_else(|| number("weekday_index"))
    {
        lines.push(format!(
            "{}: {}",
            bi(lang, "星期", "Weekday"),
            weekday_name(index, lang)
        ));
    }
    if let Some(day) = number("day_of_year") {
        lines.push(format!("{}: {day}", bi(lang, "年内第几天", "Day of year")));
    }
    if let Some(week) = number("iso_week") {
        lines.push(format!("{}: {week}", bi(lang, "ISO 周号", "ISO week")));
    }
    if let Some(seconds) = number("relative_seconds") {
        lines.push(format!(
            "{}: {}",
            bi(lang, "相对时间", "Relative"),
            relative_time(-seconds, lang)
        ));
    }
    Some(lines.join("\n"))
}

/// 选定时区下的 ISO 星期（1=周一 … 7=周日）；固定偏移等无法解析时区返回 `None`。
fn local_weekday_index(millis: i64, timezone: &str) -> Option<i64> {
    use chrono::{Datelike, Local, TimeZone};
    let weekday = if timezone.eq_ignore_ascii_case("local") {
        Local.timestamp_millis_opt(millis).single()?.weekday()
    } else {
        timezone
            .parse::<chrono_tz::Tz>()
            .ok()?
            .timestamp_millis_opt(millis)
            .single()?
            .weekday()
    };
    Some(i64::from(weekday.num_days_from_monday()) + 1)
}

/// ISO 星期序号（1=周一 … 7=周日）→ 本地化名称。
fn weekday_name(index: i64, lang: Lang) -> &'static str {
    const ZH: [&str; 7] = [
        "星期一",
        "星期二",
        "星期三",
        "星期四",
        "星期五",
        "星期六",
        "星期日",
    ];
    const EN: [&str; 7] = [
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
        "Sunday",
    ];
    let slot = usize::try_from(index - 1).unwrap_or(0).min(6);
    if lang.is_zh() { ZH[slot] } else { EN[slot] }
}

/// 距当前秒差 → 本地化的相对时间（与 Tauri `Intl.RelativeTimeFormat` 同口径）。
///
/// `seconds` 为 `Intl` 语义（过去为负）；后端 `relative_seconds` 是
/// `now - target`（过去为正），调用方先取反。
fn relative_time(seconds: i64, lang: Lang) -> String {
    const YEAR: u64 = 31_557_600; // 365.25 天
    const MONTH: u64 = 2_592_000; // 30 天
    const WEEK: u64 = 604_800;
    if seconds == 0 {
        return bi(lang, "现在", "now").to_string();
    }
    let abs = seconds.unsigned_abs();
    let (unit_seconds, unit_zh, unit_en) = if abs >= YEAR {
        (YEAR as f64, "年", "year")
    } else if abs >= MONTH {
        (MONTH as f64, "个月", "month")
    } else if abs >= WEEK {
        (WEEK as f64, "周", "week")
    } else if abs >= 86_400 {
        (86_400.0, "天", "day")
    } else if abs >= 3_600 {
        (3_600.0, "小时", "hour")
    } else if abs >= 60 {
        (60.0, "分钟", "minute")
    } else {
        (1.0, "秒", "second")
    };
    #[allow(clippy::cast_possible_truncation)]
    let value = (seconds as f64 / unit_seconds).round() as i64;
    if value == 0 {
        return bi(lang, "现在", "now").to_string();
    }
    let past = value < 0;
    if value.unsigned_abs() == 1 {
        let special = match (unit_en, past) {
            ("day", true) => Some(("昨天", "yesterday")),
            ("day", false) => Some(("明天", "tomorrow")),
            ("week", true) => Some(("上周", "last week")),
            ("week", false) => Some(("下周", "next week")),
            ("month", true) => Some(("上个月", "last month")),
            ("month", false) => Some(("下个月", "next month")),
            ("year", true) => Some(("去年", "last year")),
            ("year", false) => Some(("明年", "next year")),
            _ => None,
        };
        if let Some((zh, en)) = special {
            return bi(lang, zh, en).to_string();
        }
    }
    let magnitude = value.unsigned_abs();
    if lang.is_zh() {
        if past {
            format!("{magnitude}{unit_zh}前")
        } else {
            format!("{magnitude}{unit_zh}后")
        }
    } else {
        let plural = if magnitude == 1 { "" } else { "s" };
        if past {
            format!("{magnitude} {unit_en}{plural} ago")
        } else {
            format!("in {magnitude} {unit_en}{plural}")
        }
    }
}

fn number_base(input: &str, values: &Values, lang: Lang) -> Result<Outcome, String> {
    let from = u32::try_from(param_usize(values, "from").clamp(2, 36)).unwrap_or(10);
    let grouped = param_bool(values, "group");
    let uppercase = param_bool(values, "uppercase");
    let width = u32::try_from(param_usize(values, "width").min(64)).unwrap_or(0);
    let value = logic::number_base::parse(input.trim(), from).map_err(|error| match error.key {
        "tools.number_base_converter.error_empty_input" => {
            bi(lang, "空输入", "Empty input").to_string()
        }
        _ if lang.is_zh() => format!("不是有效的 {} 进制数", error.base),
        _ => format!("Not a valid base-{} number", error.base),
    })?;
    let render = |base: u32| {
        let formatted = logic::number_base::format(&value, base, grouped, width);
        if uppercase {
            formatted.to_uppercase()
        } else {
            formatted
        }
    };
    let target = param_str(values, "to");
    if target == "all" {
        let lines: Vec<String> = (2..=36)
            .map(|base| format!("{base:>2}: {}", render(base)))
            .collect();
        return Ok(Outcome {
            text: lines.join("\n"),
            status: Some("2–36".to_string()),
            preview: Preview::None,
        });
    }
    let to: u32 = target.parse().unwrap_or(16);
    let status =
        logic::number_base::overflow(&value, width).then(|| format!("value exceeds {width} bit"));
    Ok(Outcome {
        text: render(to),
        status,
        preview: Preview::None,
    })
}

fn json_array_table(input: &str, values: &Values, lang: Lang) -> Result<Outcome, String> {
    let value: Value =
        serde_json::from_str(input).map_err(|error| format!("invalid JSON: {error}"))?;
    let Value::Array(items) = value else {
        return Err("input must be a JSON array".to_string());
    };
    if items.is_empty() {
        return ok("");
    }
    let deep = param_bool(values, "deep_flatten");
    let first_row_header = param_bool(values, "first_row_header");
    let cell = |value: &Value| match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Object(_) | Value::Array(_) => value.to_string(),
        other => other.to_string(),
    };
    let mut columns: Vec<String> = Vec::new();
    let mut rows: Vec<Vec<String>> = Vec::new();
    if items.iter().all(Value::is_array) {
        let matrix: Vec<Vec<String>> = items
            .iter()
            .map(|row| {
                row.as_array()
                    .map_or_else(Vec::new, |cells| cells.iter().map(cell).collect::<Vec<_>>())
            })
            .collect();
        let width = matrix.iter().map(Vec::len).max().unwrap_or(0);
        if first_row_header && matrix.len() > 1 {
            columns = (0..width)
                .map(|index| {
                    matrix[0]
                        .get(index)
                        .filter(|header| !header.is_empty())
                        .cloned()
                        .unwrap_or_else(|| format!("{} {}", bi(lang, "列", "Column"), index + 1))
                })
                .collect();
            rows = matrix[1..]
                .iter()
                .map(|row| {
                    (0..width)
                        .map(|index| row.get(index).cloned().unwrap_or_default())
                        .collect()
                })
                .collect();
        } else {
            columns = (0..width)
                .map(|index| format!("{} {}", bi(lang, "列", "Column"), index + 1))
                .collect();
            rows = matrix
                .iter()
                .map(|row| {
                    (0..width)
                        .map(|index| row.get(index).cloned().unwrap_or_default())
                        .collect()
                })
                .collect();
        }
    } else {
        let flattened: Vec<Value> = items
            .iter()
            .map(|item| {
                if item.is_object() {
                    if deep {
                        logic::json_csv::flatten(item, true)
                    } else {
                        item.clone()
                    }
                } else {
                    item.clone()
                }
            })
            .collect();
        let mut has_scalar = false;
        for (index, item) in items.iter().enumerate() {
            if item.is_object() {
                if let Value::Object(map) = &flattened[index] {
                    for key in map.keys() {
                        if !columns.contains(key) {
                            columns.push(key.clone());
                        }
                    }
                }
            } else {
                has_scalar = true;
            }
        }
        if has_scalar && !columns.contains(&"value".to_string()) {
            columns.push("value".to_string());
        }
        if columns.is_empty() {
            return ok("");
        }
        for (index, item) in items.iter().enumerate() {
            let row = if item.is_object() {
                let Some(Value::Object(map)) = flattened.get(index) else {
                    continue;
                };
                columns
                    .iter()
                    .map(|column| map.get(column).map_or_else(String::new, cell))
                    .collect()
            } else {
                columns
                    .iter()
                    .map(|column| {
                        if column == "value" {
                            cell(item)
                        } else {
                            String::new()
                        }
                    })
                    .collect()
            };
            rows.push(row);
        }
    }
    if columns.is_empty() {
        return ok("");
    }
    let sort_column = param_str(values, "sort_column").trim();
    let descending = param_str(values, "sort_order") == "desc";
    if !sort_column.is_empty()
        && let Some(column) = columns
            .iter()
            .position(|name| name.eq_ignore_ascii_case(sort_column))
    {
        rows.sort_by(|left, right| {
            let a = left.get(column).map_or("", String::as_str);
            let b = right.get(column).map_or("", String::as_str);
            // 空值始终排在末尾，升降序都保持可预期。
            let a_empty = a.trim().is_empty();
            let b_empty = b.trim().is_empty();
            if a_empty != b_empty {
                return if a_empty {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Less
                };
            }
            let order = table_cell_cmp(a, b);
            if descending { order.reverse() } else { order }
        });
    }

    let format = param_str(values, "format");
    let text = match format {
        "csv" => table_rows_to_delimited(&columns, &rows, ','),
        "tsv" => table_rows_to_delimited(&columns, &rows, '\t'),
        _ => table_rows_to_markdown(&columns, &rows),
    };
    let mut status = format!("{} rows · {} columns", rows.len(), columns.len());
    if !sort_column.is_empty()
        && columns
            .iter()
            .any(|name| name.eq_ignore_ascii_case(sort_column))
    {
        let _ = write!(
            status,
            " · {} {sort_column} {}",
            bi(lang, "按", "by"),
            if descending {
                bi(lang, "降序", "desc")
            } else {
                bi(lang, "升序", "asc")
            }
        );
    }
    Ok(Outcome {
        text,
        status: Some(status),
        preview: Preview::None,
    })
}

/// 表格单元格排序：两侧都是数字时按数值比较，否则不区分大小写按字典序。
fn table_cell_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let (a, b) = (a.trim(), b.trim());
    match (a.parse::<f64>(), b.parse::<f64>()) {
        (Ok(x), Ok(y)) => x.partial_cmp(&y).unwrap_or(std::cmp::Ordering::Equal),
        _ => a.to_lowercase().cmp(&b.to_lowercase()),
    }
}

fn table_rows_to_markdown(columns: &[String], rows: &[Vec<String>]) -> String {
    let escape = |text: &str| text.replace('|', "\\|").replace('\n', " ");
    let mut lines = Vec::new();
    lines.push(format!(
        "| {} |",
        columns
            .iter()
            .map(|column| escape(column))
            .collect::<Vec<_>>()
            .join(" | ")
    ));
    lines.push(format!(
        "| {} |",
        columns
            .iter()
            .map(|_| "---")
            .collect::<Vec<_>>()
            .join(" | ")
    ));
    for row in rows {
        let cells = row.iter().map(|cell| escape(cell)).collect::<Vec<_>>();
        lines.push(format!("| {} |", cells.join(" | ")));
    }
    lines.join("\n")
}

fn table_rows_to_delimited(columns: &[String], rows: &[Vec<String>], delimiter: char) -> String {
    let cell = |value: &str| {
        if delimiter == ',' {
            if value.contains([',', '"', '\n', '\r']) {
                return format!("\"{}\"", value.replace('"', "\"\""));
            }
            value.to_string()
        } else {
            value.replace(['\t', '\n', '\r'], " ")
        }
    };
    let mut lines = Vec::with_capacity(rows.len() + 1);
    lines.push(
        columns
            .iter()
            .map(|column| cell(column))
            .collect::<Vec<_>>()
            .join(&delimiter.to_string()),
    );
    for row in rows {
        lines.push(
            row.iter()
                .map(|value| cell(value))
                .collect::<Vec<_>>()
                .join(&delimiter.to_string()),
        );
    }
    lines.join("\n")
}

fn color(input: &str, values: &Values) -> Result<Outcome, String> {
    let from = match param_str(values, "format") {
        "hex" => "hex",
        "rgb" => "rgb",
        "hsl" => "hsl",
        "hsv" => "hsv",
        "cmyk" => "cmyk",
        "name" => "name",
        _ => "auto",
    };
    let output = backend::run_text(
        "color_converter",
        input,
        &[("from_format", Value::String(from.to_string()))],
    )?;
    let hex = output
        .extra
        .as_ref()
        .and_then(|extra| extra.get("hex"))
        .and_then(Value::as_str)
        .and_then(rune::theme::hex);
    Ok(Outcome {
        text: output.text,
        status: None,
        preview: hex.map_or(Preview::None, Preview::Color),
    })
}

fn list_compare(input: &str, values: &Values) -> Result<Outcome, String> {
    use logic::list_compare::Mode;
    let mode = match param_str(values, "mode") {
        "union" => Mode::Union,
        "only_a" => Mode::OnlyA,
        "only_b" => Mode::OnlyB,
        _ => Mode::Intersection,
    };
    // The second list is appended after a line containing only `---` by the UI.
    let (a, b) = input
        .split_once("\n---\n")
        .ok_or_else(|| "separate the two lists with a line containing ---".to_string())?;
    let ignore_case = values
        .get("ignore_case")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let rows = logic::list_compare::compare(a, b, mode, !ignore_case, param_bool(values, "trim"));
    let with_counts = param_bool(values, "with_counts");
    let text = rows
        .iter()
        .map(|row| {
            if with_counts {
                format!("{}\t{}", row.value, row.count)
            } else {
                row.value.clone()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    Ok(Outcome {
        status: Some(format!("{} rows", rows.len())),
        text,
        preview: Preview::None,
    })
}

/// 重复检测的分组结果（去重与结果表共用同一套分组/保留规则）。
struct DuplicateAnalysis<'a> {
    lines: Vec<&'a str>,
    /// `(key, 展示值, 出现行下标)`，按首次出现顺序排列。
    groups: Vec<(String, String, Vec<usize>)>,
    /// 去重后保留的行下标（升序）。
    kept: Vec<usize>,
    /// 参与统计的行数（已跳过空行，含子串模式下无 key 的行）。
    counted: usize,
    duplicate_lines: usize,
    removed: usize,
}

fn analyze_duplicates<'a>(input: &'a str, values: &Values) -> DuplicateAnalysis<'a> {
    use std::collections::HashMap;
    let ignore_case = param_bool(values, "ignore_case");
    let trim = param_bool(values, "trim");
    let keep_empty = param_bool(values, "keep_empty");
    let substring = param_str(values, "mode") == "substring";
    let offset = param_usize(values, "offset");
    let length = param_usize(values, "length").max(1);
    let strategy = param_str(values, "strategy");
    let lines: Vec<&str> = input.split('\n').collect();
    let mut groups: Vec<(String, String, Vec<usize>)> = Vec::new();
    let mut slots: HashMap<String, usize> = HashMap::new();
    let mut orphan = Vec::new();
    let mut counted = 0_usize;
    for (index, line) in lines.iter().enumerate() {
        let raw = if trim { line.trim() } else { *line };
        if raw.is_empty() && !keep_empty {
            continue;
        }
        counted += 1;
        let key = if substring {
            // 代理对安全：按字符而非字节切片。
            let chars: Vec<char> = raw.chars().collect();
            let start = offset.min(chars.len());
            let end = start.saturating_add(length).min(chars.len());
            chars[start..end].iter().collect::<String>()
        } else {
            raw.to_string()
        };
        if key.is_empty() {
            orphan.push(index);
            continue;
        }
        let key = if ignore_case { key.to_lowercase() } else { key };
        if let Some(slot) = slots.get(&key) {
            groups[*slot].2.push(index);
        } else {
            slots.insert(key.clone(), groups.len());
            groups.push((key, raw.to_string(), vec![index]));
        }
    }

    let mut keep = vec![false; lines.len()];
    for index in &orphan {
        keep[*index] = true;
    }
    let mut duplicate_lines = 0_usize;
    for (_, _, indexes) in &groups {
        if indexes.len() == 1 {
            keep[indexes[0]] = true;
            continue;
        }
        duplicate_lines += indexes.len();
        match strategy {
            "remove_all" => {}
            "keep_last" => {
                if let Some(&last) = indexes.last() {
                    keep[last] = true;
                }
            }
            _ => keep[indexes[0]] = true,
        }
    }
    let kept: Vec<usize> = (0..lines.len()).filter(|index| keep[*index]).collect();
    let removed = duplicate_lines.saturating_sub(
        groups
            .iter()
            .filter(|(_, _, indexes)| indexes.len() > 1)
            .filter(|_| strategy != "remove_all")
            .count(),
    );
    DuplicateAnalysis {
        lines,
        groups,
        kept,
        counted,
        duplicate_lines,
        removed,
    }
}

#[allow(clippy::unnecessary_wraps)]
fn duplicates(input: &str, values: &Values) -> Result<Outcome, String> {
    let analysis = analyze_duplicates(input, values);
    let text = analysis
        .kept
        .iter()
        .map(|index| analysis.lines[*index])
        .collect::<Vec<_>>()
        .join("\n");
    Ok(Outcome {
        status: Some(format!(
            "{} lines · {} duplicated · {} removed",
            analysis.lines.len(),
            analysis.duplicate_lines,
            analysis.removed
        )),
        text,
        preview: Preview::None,
    })
}

/// 重复检测结果表：值/数量行、总计/不重复/重复三档统计与去重正文。
/// `stat_unique` 关闭时只列重复项（数量 ≥ 2），统计仍按全部行计算。
#[must_use]
pub fn build_duplicates(input: &str, values: &Values) -> DuplicateTable {
    let analysis = analyze_duplicates(input, values);
    let include_unique = values
        .get("stat_unique")
        .and_then(Value::as_bool)
        .unwrap_or(true);
    let mut rows = Vec::new();
    let mut unique = 0_usize;
    let mut duplicated = 0_usize;
    for (_, display, indexes) in &analysis.groups {
        if indexes.len() == 1 {
            unique += 1;
        } else {
            duplicated += indexes.len();
        }
        if include_unique || indexes.len() > 1 {
            rows.push(DuplicateRow {
                value: display.clone(),
                count: indexes.len(),
            });
        }
    }
    let deduped = analysis
        .kept
        .iter()
        .map(|index| analysis.lines[*index])
        .collect::<Vec<_>>()
        .join("\n");
    DuplicateTable {
        rows,
        total: analysis.counted,
        unique,
        duplicated,
        include_unique,
        deduped,
    }
}

/// 双栏比较最大行数；超过后退回统一 diff 文本（避免每帧构建上万行元素）。
const COMPARE_ROW_LIMIT: usize = 4000;

/// 文本比较：输出带符号的统一 diff 文本；双栏数据由 `build_compare` 单独提供。
fn text_compare(input: &str, values: &Values) -> Result<Outcome, String> {
    use similar::{ChangeTag, TextDiff};
    let (a, b) = split_compare_input(input)?;
    let (a, b) = normalize_compare(&a, &b, values);
    let diff = TextDiff::from_lines(&a, &b);
    let mut out = String::new();
    let mut added = 0;
    let mut removed = 0;
    for change in diff.iter_all_changes() {
        let sign = match change.tag() {
            ChangeTag::Insert => {
                added += 1;
                "+"
            }
            ChangeTag::Delete => {
                removed += 1;
                "-"
            }
            ChangeTag::Equal => " ",
        };
        out.push_str(sign);
        out.push_str(change.value());
        if !change.value().ends_with('\n') {
            out.push('\n');
        }
    }
    Ok(Outcome {
        status: Some(format!("+{added} -{removed}")),
        text: out,
        preview: Preview::None,
    })
}

fn split_compare_input(input: &str) -> Result<(String, String), String> {
    let (a, b) = input
        .split_once("\n---\n")
        .ok_or_else(|| "separate the two texts with a line containing ---".to_string())?;
    Ok((a.to_string(), b.to_string()))
}

fn normalize_eol(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

fn normalize_compare(a: &str, b: &str, values: &Values) -> (String, String) {
    let (a, b) = if param_bool(values, "ignore_eol") {
        (normalize_eol(a), normalize_eol(b))
    } else {
        (a.to_string(), b.to_string())
    };
    let (a, b) = if param_bool(values, "ignore_whitespace") {
        (normalize_ws(&a), normalize_ws(&b))
    } else {
        (a, b)
    };
    if param_bool(values, "ignore_case") {
        (a.to_lowercase(), b.to_lowercase())
    } else {
        (a, b)
    }
}

/// 为文本比较构建双栏行与差异块（执行线程调用，结果与输出一起回写）。
pub fn build_compare(input: &str, values: &Values) -> Option<CompareOutput> {
    use similar::TextDiff;
    let (a, b) = split_compare_input(input).ok()?;
    let (a_cmp, b_cmp) = normalize_compare(&a, &b, values);
    let diff = TextDiff::from_lines(&a_cmp, &b_cmp);
    let degraded = diff.old_slices().len() + diff.new_slices().len() > COMPARE_ROW_LIMIT;
    let (rows, blocks) = if degraded {
        (Vec::new(), Vec::new())
    } else {
        compare_rows(&diff)
    };
    Some(CompareOutput {
        rows,
        blocks,
        current: 0,
        similarity: diff.ratio(),
        degraded,
        original: a,
        modified: b,
    })
}

/// 把 `similar` 的 diff ops 展开成左右对齐的行，并记录差异块。
fn compare_rows(diff: &similar::TextDiff<'_, '_, '_, str>) -> (Vec<CompareRow>, Vec<CompareBlock>) {
    use similar::DiffOp;
    let old = diff.old_slices();
    let new = diff.new_slices();
    let clean = |line: &str| line.trim_end_matches(['\n', '\r']).to_string();
    let mut rows = Vec::new();
    let mut blocks: Vec<CompareBlock> = Vec::new();
    let push_block = |first: usize, last: usize, blocks: &mut Vec<CompareBlock>| {
        if first > last {
            return;
        }
        if let Some(previous) = blocks.last_mut()
            && first <= previous.last + 1
        {
            previous.last = last;
            return;
        }
        blocks.push(CompareBlock {
            first,
            last,
            orig_start: None,
            orig_end: None,
            mod_start: None,
            mod_end: None,
        });
    };
    for op in diff.ops() {
        let block_start = rows.len();
        match *op {
            DiffOp::Equal {
                old_index,
                new_index,
                len,
            } => {
                for offset in 0..len {
                    rows.push(CompareRow {
                        left_no: Some(old_index + offset + 1),
                        left: clean(old[old_index + offset]),
                        right_no: Some(new_index + offset + 1),
                        right: clean(new[new_index + offset]),
                        kind: CompareKind::Equal,
                    });
                }
            }
            DiffOp::Delete {
                old_index, old_len, ..
            } => {
                for offset in 0..old_len {
                    rows.push(CompareRow {
                        left_no: Some(old_index + offset + 1),
                        left: clean(old[old_index + offset]),
                        right_no: None,
                        right: String::new(),
                        kind: CompareKind::Delete,
                    });
                }
                push_block(block_start, rows.len().saturating_sub(1), &mut blocks);
            }
            DiffOp::Insert {
                new_index, new_len, ..
            } => {
                for offset in 0..new_len {
                    rows.push(CompareRow {
                        left_no: None,
                        left: String::new(),
                        right_no: Some(new_index + offset + 1),
                        right: clean(new[new_index + offset]),
                        kind: CompareKind::Insert,
                    });
                }
                push_block(block_start, rows.len().saturating_sub(1), &mut blocks);
            }
            DiffOp::Replace {
                old_index,
                old_len,
                new_index,
                new_len,
            } => {
                for offset in 0..old_len.max(new_len) {
                    let left = (offset < old_len)
                        .then(|| (Some(old_index + offset + 1), clean(old[old_index + offset])));
                    let right = (offset < new_len)
                        .then(|| (Some(new_index + offset + 1), clean(new[new_index + offset])));
                    rows.push(CompareRow {
                        left_no: left.as_ref().and_then(|(no, _)| *no),
                        left: left.map_or_else(String::new, |(_, text)| text),
                        right_no: right.as_ref().and_then(|(no, _)| *no),
                        right: right.map_or_else(String::new, |(_, text)| text),
                        kind: CompareKind::Replace,
                    });
                }
                push_block(block_start, rows.len().saturating_sub(1), &mut blocks);
            }
        }
    }
    for block in &mut blocks {
        let slice = &rows[block.first..=block.last.min(rows.len().saturating_sub(1))];
        let orig: Vec<usize> = slice.iter().filter_map(|row| row.left_no).collect();
        let modified: Vec<usize> = slice.iter().filter_map(|row| row.right_no).collect();
        block.orig_start = orig.first().copied();
        block.orig_end = orig.last().copied();
        block.mod_start = modified.first().copied();
        block.mod_end = modified.last().copied();
    }
    (rows, blocks)
}

/// F7 / Shift+F7：在不同块之间移动（不依赖 UI，滚动由调用方处理）。
pub fn compare_step(app: &mut crate::app::QraftApp, forward: bool) -> Option<usize> {
    let state = app.tools.get_mut("text_compare")?;
    let compare = state.compare.as_mut()?;
    if compare.blocks.is_empty() {
        return None;
    }
    let count = compare.blocks.len();
    compare.current = if forward {
        (compare.current + 1) % count
    } else {
        (compare.current + count - 1) % count
    };
    Some(compare.blocks[compare.current].first)
}

/// 生成可保存的 unified patch（UI 另存为用）。
pub fn compare_patch(app: &crate::app::QraftApp) -> String {
    use similar::TextDiff;
    let Some(state) = app.tools.get("text_compare") else {
        return String::new();
    };
    let Some(compare) = state.compare.as_ref() else {
        return state.output_text.clone();
    };
    let diff = TextDiff::from_lines(&compare.original, &compare.modified);
    let mut patch = diff.unified_diff();
    patch.header("original", "modified");
    patch.to_string()
}

/// 忽略空白：按行折叠连续空格（保留换行，避免行级 diff 退化成一整行）。
fn normalize_ws(text: &str) -> String {
    text.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
}
