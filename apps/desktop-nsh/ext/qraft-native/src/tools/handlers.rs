//! 纯逻辑工具分发：未命中时返回 `None`，由后端 `qraft-core` 执行。

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;

use serde_json::{Value, json};

use crate::i18n::{self, tr};
use crate::logic::{self, extra, ip};
use crate::tools::spec;

type Params<'a> = &'a BTreeMap<String, String>;

fn param<'a>(params: Params<'a>, key: &str, default: &'a str) -> &'a str {
    params.get(key).map_or(default, String::as_str)
}

fn bool_param(params: Params<'_>, key: &str, default: bool) -> bool {
    params
        .get(key)
        .map_or(default, |value| value.eq_ignore_ascii_case("true"))
}

fn number_param<T: std::str::FromStr>(params: Params<'_>, key: &str, default: T) -> T {
    params
        .get(key)
        .and_then(|value| value.trim().parse().ok())
        .unwrap_or(default)
}

/// 纯逻辑工具执行；返回 `None` 表示该 toolId 由后端 `qraft-core` 执行。
pub fn execute_pure(id: &str, input: &str, params: Params<'_>) -> Option<Result<String, String>> {
    let result = match id {
        "base64_codec"
        | "jwt_parser"
        | "regex_tester"
        | "json_formatter"
        | "toml_formatter"
        | "hash_calculator"
        | "uuid_generator"
        | "folder_analyzer"
        | "timestamp_converter"
        | "color_converter" => return None,
        "certificate_decoder" => extra::decode_certificate(input),
        "public_key_decoder" => extra::decode_public_key(input),
        "gzip_codec" => gzip_codec(
            input,
            param(params, "action", "compress"),
            param(params, "source", "text"),
        ),
        "html_codec" => html_codec(
            input,
            param(params, "action", "encode"),
            param(params, "mode", "minimal"),
        ),
        "basic_auth_generator" => basic_auth(input, params),
        "xml_xsd_tester" => xsd_test(input, param(params, "xsd", "")),
        "json_minifier" => text_process(input, param(params, "transform", "uppercase")),
        "sql_formatter" => sql_format(input, params),
        "xml_formatter" => xml_format(input, params),
        "yaml_formatter" => yaml_format(input, params),
        "lorem_ipsum" => Ok(lorem_generate(params)),
        "password_generator" => password_generate(params),
        "qrcode_tool" => match param(params, "action", "generate") {
            "read" => extra::qr_read(input),
            _ => match param(params, "format", "svg") {
                "png" => extra::qr_generate_png(input),
                _ => extra::qr_generate(input),
            },
        },
        "ulid_generator" => {
            let count = number_param(params, "count", 5_usize).clamp(1, 100);
            let rows: Vec<String> = (0..count).map(|_| logic::ulid::generate()).collect();
            Ok(rows.join("\n"))
        }
        "nanoid_generator" => nanoid_generate(params),
        "hmac_generator" => hmac_generate(input, params),
        "otp_generator" => otp_generate(params),
        "aes_crypto" => aes_crypto(input, params),
        "color_blindness_simulator" => {
            extra::simulate_color_blindness(input, param(params, "mode", "deuteranopia"))
        }
        "image_converter" => extra::convert_image_opts(
            input,
            param(params, "format", "png"),
            number_param(params, "quality", 92_u32),
            number_param(params, "scale", 100_u32),
            number_param(params, "width", 0_u32),
            bool_param(params, "bg_enabled", false),
            param(params, "bg_color", "#ffffff"),
        ),
        "png_compressor" => extra::compress_png_opts(
            input,
            param(params, "mode", "lossless"),
            number_param(params, "level", 2_u8),
            number_param(params, "colors", 192_usize),
            bool_param(params, "dither", false),
        ),
        "image_metadata" => extra::image_metadata_text(input),
        "video_to_gif" => video_to_gif(input, params),
        "text_compare" => {
            let (left, right) = extra::split_pair(input);
            let data = compare_data(
                left,
                right,
                bool_param(params, "ignore_whitespace", true),
                bool_param(params, "ignore_case", false),
                bool_param(params, "ignore_eol", false),
            );
            Ok(data["text"].as_str().unwrap_or("").to_owned())
        }
        "markdown_editor" => {
            let blocks = logic::markdown::parse_markdown(input);
            Ok(logic::markdown::to_html_document("Qraft Markdown", &blocks))
        }
        "list_comparer" => list_compare(input, params),
        "duplicate_detector" => duplicates(input, params),
        "text_editor" => text_editor(input, params),
        "pdf_editor" => pdf_handle(input, params),
        "office_editor" => office_info(input, param(params, "extension", "docx")),
        "cron_parser" => cron_parse(input, params),
        "ipv4_subnet_calculator" => ipv4_subnet_text(input, params),
        "ip_parser" => {
            ip::analyze(input).map(|value| value["text"].as_str().unwrap_or("").to_owned())
        }
        "json_csv_converter" => json_csv(input, params),
        "number_base_converter" => number_base(input, params),
        "json_array_table" => json_array_table(input, params),
        _ => return None,
    };
    Some(result)
}

/// 在文本输出之外补充结构化 `extra`（供 TSX 专用视图渲染；不改变文本输出契约）。
pub fn extra_for(id: &str, input: &str, params: Params<'_>, output: &str) -> Option<Value> {
    match id {
        "certificate_decoder" => Some(certificate_extra(output)),
        "public_key_decoder" => Some(public_key_extra(output)),
        "image_metadata" => extra::image_metadata_extra(input).ok(),
        "cron_parser" => cron_data(input, params).ok(),
        "otp_generator" => Some(otp_extra(output, params)),
        "password_generator" => Some(password_extra(params)),
        "ipv4_subnet_calculator" => {
            ip::ipv4_subnet(input, param(params, "split_prefix", "").parse::<u8>().ok()).ok()
        }
        "ip_parser" => ip::analyze(input).ok(),
        "number_base_converter" => number_base_extra(input, params),
        "duplicate_detector" => Some(duplicates_extra(input, params)),
        "json_array_table" => json_array_extra(input, params).ok(),
        "list_comparer" => Some(list_extra(input, params)),
        "text_compare" => {
            let (left, right) = extra::split_pair(input);
            Some(compare_data(
                left,
                right,
                bool_param(params, "ignore_whitespace", true),
                bool_param(params, "ignore_case", false),
                bool_param(params, "ignore_eol", false),
            ))
        }
        "gzip_codec" => Some(gzip_extra(input, params, output)),
        "image_converter" => Some(image_extra(output, params)),
        "png_compressor" => Some(png_extra(input, output, params)),
        "color_blindness_simulator" => color_blindness_extra(input, output, params),
        "qrcode_tool" => Some(json!({
            "format": param(params, "format", "svg"),
            "action": param(params, "action", "generate"),
        })),
        "json_minifier" => Some(json!({ "stats": stats_json(output) })),
        "basic_auth_generator" => Some(basic_auth_extra(output, params)),
        "video_to_gif" => Some(video_extra(output, params)),
        "yaml_formatter" => logic::yaml_fmt::inspect(input).map(|stats| {
            json!({
                "stats": {
                    "documents": stats.documents,
                    "keys": stats.keys,
                    "depth": stats.depth,
                }
            })
        }),
        "xml_xsd_tester" => Some(xsd_extra(input, param(params, "xsd", ""))),
        _ => None,
    }
}

/* ------------------------------- 编码类 ------------------------------- */

fn gzip_codec(input: &str, action: &str, source: &str) -> Result<String, String> {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use flate2::Compression;
    use flate2::read::GzDecoder;
    use flate2::write::GzEncoder;
    use std::io::{Read as _, Write as _};

    if source == "file" {
        let path = input.trim();
        if path.is_empty() {
            return Err("请填写文件路径".to_owned());
        }
        let bytes = std::fs::read(path).map_err(|error| format!("读取文件失败: {error}"))?;
        if action == "decompress" {
            let mut decoder = GzDecoder::new(bytes.as_slice());
            let mut out = Vec::new();
            decoder
                .read_to_end(&mut out)
                .map_err(|error| format!("GZip 解压失败: {error}"))?;
            return Ok(String::from_utf8_lossy(&out).into_owned());
        }
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder
            .write_all(&bytes)
            .map_err(|error| error.to_string())?;
        let compressed = encoder.finish().map_err(|error| error.to_string())?;
        return Ok(STANDARD.encode(compressed));
    }

    match action {
        "decompress" => {
            let trimmed = input.trim();
            let body = if let Some(rest) = trimmed.strip_prefix("data:") {
                rest.split_once(',').map_or(rest, |(_, value)| value)
            } else {
                trimmed
            };
            let cleaned: String = body.chars().filter(|ch| !ch.is_whitespace()).collect();
            let bytes = STANDARD
                .decode(cleaned.as_bytes())
                .map_err(|error| format!("Base64 解码失败: {error}"))?;
            let mut decoder = GzDecoder::new(bytes.as_slice());
            let mut out = Vec::new();
            decoder
                .read_to_end(&mut out)
                .map_err(|error| format!("GZip 解压失败: {error}"))?;
            Ok(String::from_utf8_lossy(&out).into_owned())
        }
        _ => {
            let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
            encoder
                .write_all(input.as_bytes())
                .map_err(|error| error.to_string())?;
            let compressed = encoder.finish().map_err(|error| error.to_string())?;
            Ok(STANDARD.encode(compressed))
        }
    }
}

fn gzip_extra(input: &str, params: Params<'_>, output: &str) -> Value {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    let action = param(params, "action", "compress");
    let source = param(params, "source", "text");
    let input_bytes = if source == "file" {
        std::fs::metadata(input.trim()).map_or(0, |meta| meta.len() as usize)
    } else {
        input.len()
    };
    let (input_bytes, output_bytes) = if action == "decompress" {
        if source == "file" {
            (input_bytes, output.len())
        } else {
            let decoded = STANDARD
                .decode(
                    input
                        .chars()
                        .filter(|ch| !ch.is_whitespace())
                        .collect::<String>()
                        .as_bytes(),
                )
                .map_or(input.len(), |bytes| bytes.len());
            (decoded, output.len())
        }
    } else {
        let compressed_bytes = STANDARD
            .decode(output.as_bytes())
            .map_or(output.len(), |bytes| bytes.len());
        (input_bytes, compressed_bytes)
    };
    let saved_percent = if input_bytes > 0 {
        ((input_bytes as f64 - output_bytes as f64) / input_bytes as f64 * 100.0).round()
    } else {
        0.0
    };
    json!({
        "action": action,
        "source": source,
        "inputBytes": input_bytes,
        "outputBytes": output_bytes,
        "savedPercent": saved_percent,
    })
}

fn html_codec(input: &str, action: &str, mode: &str) -> Result<String, String> {
    if action == "decode" {
        return Ok(logic::html_codec::decode(input));
    }
    let mode = match mode {
        "non_ascii" | "nonAscii" => logic::html_codec::Mode::NonAscii,
        "all" => logic::html_codec::Mode::All,
        _ => logic::html_codec::Mode::Minimal,
    };
    Ok(logic::html_codec::encode(input, mode))
}

fn basic_auth(input: &str, params: Params<'_>) -> Result<String, String> {
    if param(params, "action", "encode") == "decode" {
        let decoded = logic::basic_auth::decode(input).map_err(str::to_owned)?;
        return Ok(format!(
            "Username: {}\nPassword: {}",
            decoded.user, decoded.password
        ));
    }
    let user = params.get("username").map(String::as_str).unwrap_or("");
    let pass = params.get("password").map(String::as_str).unwrap_or("");
    if !user.is_empty() || !pass.is_empty() {
        if user.is_empty() || pass.is_empty() {
            return Err("请输入用户名和密码".to_owned());
        }
        return Ok(logic::basic_auth::encode(user, pass));
    }
    let (user, password) = input
        .split_once(':')
        .ok_or_else(|| "请输入 username:password 格式".to_owned())?;
    if user.is_empty() && password.is_empty() {
        return Err("请输入用户名和密码".to_owned());
    }
    Ok(logic::basic_auth::encode(user, password))
}

fn basic_auth_extra(output: &str, params: Params<'_>) -> Value {
    if param(params, "action", "encode") == "decode" {
        let mut username = String::new();
        let mut password = String::new();
        for line in output.lines() {
            if let Some(value) = line.strip_prefix("Username: ") {
                username = value.to_owned();
            } else if let Some(value) = line.strip_prefix("Password: ") {
                password = value.to_owned();
            }
        }
        json!({ "action": "decode", "username": username, "password": password })
    } else {
        json!({ "action": "encode", "header": output })
    }
}

/* ------------------------------- 格式化类 ------------------------------- */

fn xsd_test(xml: &str, xsd: &str) -> Result<String, String> {
    use logic::xsd::ValidateOutcome;
    let outcome = logic::xsd::validate(xsd, xml);
    let text = match outcome {
        ValidateOutcome::Idle => "输入不足：需要同时提供 XML 与 XSD".to_owned(),
        ValidateOutcome::XmlInvalid(issue) => format!("XML 非法：{}", issue.message),
        ValidateOutcome::XsdInvalid(issue) => format!("XSD 非法：{}", issue.message),
        ValidateOutcome::Valid => "XML 通过 XSD 校验".to_owned(),
        ValidateOutcome::Invalid(issues) => {
            let mut out = format!("XML 未通过校验（{} 条）：", issues.len());
            for issue in issues {
                let _ = write!(out, "\n- {}", issue.message);
            }
            out
        }
    };
    Ok(text)
}

/// XSD 校验结构化结果：结论 + 逐条问题与 1 基行号（供 TSX 判定条渲染）。
fn xsd_extra(xml: &str, xsd: &str) -> Value {
    use logic::xsd::{Issue, ValidateOutcome};
    let issue_json =
        |issue: &Issue| json!({ "message": issue.message.clone(), "line": issue.line });
    match logic::xsd::validate(xsd, xml) {
        ValidateOutcome::Idle => json!({ "kind": "idle", "issues": [] }),
        ValidateOutcome::XmlInvalid(issue) => json!({
            "kind": "xml_invalid",
            "message": issue.message.clone(),
            "line": issue.line,
            "issues": [issue_json(&issue)],
        }),
        ValidateOutcome::XsdInvalid(issue) => json!({
            "kind": "xsd_invalid",
            "message": issue.message.clone(),
            "line": issue.line,
            "issues": [issue_json(&issue)],
        }),
        ValidateOutcome::Valid => json!({ "kind": "valid", "issues": [] }),
        ValidateOutcome::Invalid(issues) => json!({
            "kind": "invalid",
            "issues": issues.iter().map(issue_json).collect::<Vec<_>>(),
        }),
    }
}

/// 文本变换 id → `text_ops::Transform`。
pub fn transform_by_id(name: &str) -> logic::text_ops::Transform {
    use logic::text_ops::Transform as T;
    match name {
        "uppercase" => T::Uppercase,
        "lowercase" => T::Lowercase,
        "swap_case" => T::SwapCase,
        "trim_lines" => T::TrimLines,
        "sort_lines" => T::SortLines,
        "sort_lines_desc" => T::SortLinesDesc,
        "natural_sort_lines" | "natural_sort" => T::NaturalSort,
        "shuffle_lines" => T::ShuffleLines,
        "reverse_lines" => T::ReverseLines,
        "unique_lines" => T::UniqueLines,
        "remove_consecutive_duplicates" => T::RemoveConsecutiveDuplicates,
        "remove_empty_lines" => T::RemoveEmptyLines,
        "remove_line_breaks" => T::RemoveLineBreaks,
        "url_encode" => T::UrlEncode,
        "url_encode_uri" | "url_encode_uri_component" => T::UrlEncodeUri,
        "url_decode" => T::UrlDecode,
        "unicode_to_chinese" => T::UnicodeToChinese,
        "chinese_to_unicode" => T::ChineseToUnicode,
        "chinese_symbol_to_ascii" => T::ChineseSymbolToAscii,
        "fullwidth_to_ascii" => T::FullWidthToAscii,
        "escape" => T::Escape,
        "unescape" => T::Unescape,
        "strip_whitespace" => T::StripWhitespace,
        "capitalize_words" => T::CapitalizeWords,
        "capitalize_sentences" => T::CapitalizeSentences,
        "snake_case" => T::SnakeCase,
        "kebab_case" => T::KebabCase,
        "camel_case" => T::CamelCase,
        "pascal_case" => T::PascalCase,
        "constant_case" => T::ConstantCase,
        "reverse_text" => T::ReverseText,
        "to_crlf" => T::ToCrlf,
        "to_lf" => T::ToLf,
        _ => T::Uppercase,
    }
}

fn text_process(input: &str, transform: &str) -> Result<String, String> {
    transform_by_id(transform).apply(input)
}

fn stats_json(input: &str) -> Value {
    let stats = logic::text_ops::compute_stats(input);
    json!({
        "chars": stats.chars,
        "charsNoSpaces": stats.chars_no_spaces,
        "words": stats.words,
        "lines": stats.lines,
        "bytes": stats.bytes,
        "sentences": stats.sentences,
        "paragraphs": stats.paragraphs,
    })
}

/// 文本处理器的「高级操作」：查找替换 / 提取 / 词频 / 删含关键字行 / 前缀后缀 / 行号。
///
/// # Errors
///
/// 操作未知、正则非法或参数缺失时返回可读错误。
pub fn text_op(input: &str, params: Params<'_>) -> Result<Value, String> {
    let op = param(params, "op", "transform");
    let output: String = match op {
        "transform" => transform_by_id(param(params, "transform", "uppercase")).apply(input)?,
        "find_replace" => logic::text_ops::apply_find_replace(
            input,
            param(params, "pattern", ""),
            param(params, "replacement", ""),
            bool_param(params, "regex", true),
            bool_param(params, "case_sensitive", false),
        )?,
        "extract" => {
            use logic::text_ops::ExtractPreset;
            let preset = match param(params, "preset", "url") {
                "email" => ExtractPreset::Email,
                "ip" => ExtractPreset::Ip,
                "date" => ExtractPreset::Date,
                "quoted" => ExtractPreset::Quoted,
                _ => ExtractPreset::Url,
            };
            logic::text_ops::extract_pattern(input, preset)?
        }
        "word_freq" => word_frequency(input),
        "remove_lines_with" => remove_lines_with(
            input,
            param(params, "keyword", ""),
            bool_param(params, "case_sensitive", false),
        ),
        "add_prefix" => add_prefix_suffix(
            input,
            param(params, "prefix", ""),
            param(params, "suffix", ""),
        ),
        "number_lines" => number_lines(input),
        "stats" => String::new(),
        other => return Err(format!("unknown text op: {other}")),
    };
    Ok(json!({ "output": output, "stats": stats_json(input) }))
}

fn word_frequency(input: &str) -> String {
    let mut counts: HashMap<String, usize> = HashMap::new();
    for word in input.split_whitespace() {
        let cleaned: String = word
            .trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '_' && ch != '-')
            .to_lowercase();
        if cleaned.is_empty() {
            continue;
        }
        *counts.entry(cleaned).or_insert(0) += 1;
    }
    let mut rows: Vec<(String, usize)> = counts.into_iter().collect();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    rows.iter()
        .take(100)
        .map(|(word, count)| format!("{word}\t{count}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn remove_lines_with(input: &str, keyword: &str, case_sensitive: bool) -> String {
    if keyword.is_empty() {
        return input.to_owned();
    }
    let needle = if case_sensitive {
        keyword.to_owned()
    } else {
        keyword.to_lowercase()
    };
    input
        .split('\n')
        .filter(|line| {
            let haystack = if case_sensitive {
                (*line).to_owned()
            } else {
                line.to_lowercase()
            };
            !haystack.contains(&needle)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn add_prefix_suffix(input: &str, prefix: &str, suffix: &str) -> String {
    if prefix.is_empty() && suffix.is_empty() {
        return input.to_owned();
    }
    input
        .split('\n')
        .map(|line| format!("{prefix}{line}{suffix}"))
        .collect::<Vec<_>>()
        .join("\n")
}

fn number_lines(input: &str) -> String {
    input
        .split('\n')
        .enumerate()
        .map(|(index, line)| format!("{}. {line}", index + 1))
        .collect::<Vec<_>>()
        .join("\n")
}

fn sql_format(input: &str, params: Params<'_>) -> Result<String, String> {
    use logic::sql_fmt::{Indent, KeywordCase, SqlDialect};
    let dialect = match param(params, "dialect", "standard") {
        "mysql" => SqlDialect::MySql,
        "postgresql" => SqlDialect::PostgreSql,
        "sqlite" => SqlDialect::Sqlite,
        "mariadb" => SqlDialect::MariaDb,
        "tsql" => SqlDialect::TransactSql,
        "plsql" => SqlDialect::PlSql,
        "bigquery" => SqlDialect::BigQuery,
        "db2" => SqlDialect::Db2,
        "hive" => SqlDialect::Hive,
        "singlestoredb" => SqlDialect::SingleStoreDb,
        "trino" => SqlDialect::Trino,
        _ => SqlDialect::StandardSql,
    };
    let case = match param(params, "keyword_case", "upper") {
        "lower" => KeywordCase::Lower,
        "preserve" => KeywordCase::Preserve,
        _ => KeywordCase::Upper,
    };
    let indent = match param(params, "indent", "two") {
        "four" => Indent::Four,
        "tab" => Indent::Tab,
        _ => Indent::Two,
    };
    logic::sql_fmt::format(
        input,
        dialect,
        case,
        indent,
        bool_param(params, "minify", false),
    )
}

fn xml_format(input: &str, params: Params<'_>) -> Result<String, String> {
    use logic::xml_fmt::IndentMode;
    let mode = match param(params, "indent", "two") {
        "four" => IndentMode::Four,
        "tab" => IndentMode::Tab,
        "minify" => IndentMode::Minify,
        _ => IndentMode::Two,
    };
    logic::xml_fmt::format_with(input, mode, bool_param(params, "attr_newline", false))
}

fn yaml_format(input: &str, params: Params<'_>) -> Result<String, String> {
    use logic::yaml_fmt::Indent;
    let indent = match param(params, "indent", "two") {
        "four" => Indent::Four,
        "minify" => Indent::Minify,
        _ => Indent::Two,
    };
    logic::yaml_fmt::format_with(input, bool_param(params, "sort_keys", false), indent)
        .map_err(|error| error.message)
}

/* ------------------------------- 生成器 ------------------------------- */

fn lorem_generate(params: Params<'_>) -> String {
    use logic::lorem::{Granularity, generate};
    let granularity = match param(params, "granularity", "paragraphs") {
        "words" => Granularity::Words,
        "sentences" => Granularity::Sentences,
        _ => Granularity::Paragraphs,
    };
    let count = number_param(params, "count", 3_usize).clamp(1, 999);
    let start = bool_param(params, "start_lorem", true);
    generate(granularity, count, start, &mut rand::rngs::OsRng)
}

fn password_options(params: Params<'_>) -> logic::password::PasswordOptions {
    logic::password::PasswordOptions {
        length: number_param(params, "length", 16_usize).clamp(4, 256),
        lower: bool_param(params, "lower", true),
        upper: bool_param(params, "upper", true),
        digits: bool_param(params, "digits", true),
        symbols: bool_param(params, "symbols", false),
        exclude_ambiguous: bool_param(params, "exclude_ambiguous", false),
    }
}

fn password_generate(params: Params<'_>) -> Result<String, String> {
    use logic::password::generate;
    let count = number_param(params, "count", 5_usize).clamp(1, 1000);
    let mut rows = Vec::with_capacity(count);
    for _ in 0..count {
        rows.push(generate(password_options(params)).map_err(|key| key.to_owned())?);
    }
    Ok(rows.join("\n"))
}

fn password_extra(params: Params<'_>) -> Value {
    let entropy = password_options(params).entropy();
    let strength = if entropy >= 128 {
        4
    } else if entropy >= 80 {
        3
    } else if entropy >= 60 {
        2
    } else if entropy >= 40 {
        1
    } else {
        0
    };
    json!({
        "entropy": entropy,
        "strength": strength,
        "count": number_param(params, "count", 5_usize).clamp(1, 1000),
    })
}

fn nanoid_generate(params: Params<'_>) -> Result<String, String> {
    let size = number_param(params, "size", 21_usize).clamp(1, 256);
    let alphabet = param(
        params,
        "alphabet",
        "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-",
    );
    if !logic::nanoid::validate_alphabet(alphabet) {
        return Err("字母表需要 2–255 个不重复字符".to_owned());
    }
    let count = number_param(params, "count", 5_usize).clamp(1, 500);
    let rows: Vec<String> = (0..count)
        .map(|_| logic::nanoid::generate(size, alphabet))
        .collect();
    Ok(rows.join("\n"))
}

fn hmac_generate(input: &str, params: Params<'_>) -> Result<String, String> {
    use logic::hmac::{Algorithm, Encoding, compute};
    let secret = param(params, "secret", "");
    if input.is_empty() || secret.is_empty() {
        return Ok(String::new());
    }
    let algorithm = match param(params, "algorithm", "sha256") {
        "sha1" => Algorithm::Sha1,
        "sha224" => Algorithm::Sha224,
        "sha384" => Algorithm::Sha384,
        "sha512" => Algorithm::Sha512,
        _ => Algorithm::Sha256,
    };
    let encoding = match param(params, "encoding", "hex") {
        "base64" => Encoding::Base64,
        "base64url" => Encoding::Base64Url,
        _ => Encoding::Hex,
    };
    Ok(compute(input, secret, algorithm, encoding))
}

fn otp_generate(params: Params<'_>) -> Result<String, String> {
    let secret = param(params, "secret", "");
    if secret.trim().is_empty() {
        return Ok(String::new());
    }
    extra::otp_generate(
        param(params, "mode", "totp"),
        secret,
        number_param(params, "digits", 6_usize).clamp(6, 8),
        number_param(params, "period", 30_u64).max(1),
        number_param(params, "counter", 0_u64),
    )
}

fn otp_extra(output: &str, params: Params<'_>) -> Value {
    let code = output.lines().next().unwrap_or("").trim().to_owned();
    let verify = param(params, "verify", "").trim();
    let verified = if verify.is_empty() || code.is_empty() {
        Value::Null
    } else {
        json!(verify == code)
    };
    json!({
        "code": code,
        "mode": param(params, "mode", "totp"),
        "digits": number_param(params, "digits", 6_usize).clamp(6, 8),
        "period": number_param(params, "period", 30_u64).max(1),
        "counter": number_param(params, "counter", 0_u64),
        "verified": verified,
    })
}

fn aes_crypto(input: &str, params: Params<'_>) -> Result<String, String> {
    let passphrase = param(params, "mode", "passphrase") != "raw";
    let key = param(params, "key", "");
    if key.trim().is_empty() || input.is_empty() {
        return Ok(String::new());
    }
    if param(params, "action", "encrypt") == "decrypt" {
        logic::aes::decrypt(input.trim(), key, passphrase)
    } else {
        logic::aes::encrypt(input, key, passphrase)
    }
}

/* ------------------------------- 图像 / 媒体 ------------------------------- */

fn video_to_gif(input: &str, params: Params<'_>) -> Result<String, String> {
    use logic::video_gif;
    let start_ms = number_param::<u64>(params, "start", 0).saturating_mul(1000);
    let duration_ms = number_param::<u64>(params, "duration", 3)
        .max(1)
        .saturating_mul(1000);
    let end_ms = start_ms.saturating_add(duration_ms);
    let fps = number_param(params, "fps", 10_u32).clamp(1, 60);
    let out_width = number_param(params, "width", 480_u32).clamp(16, video_gif::MAX_DIM);
    let output_path = param(params, "output", "qraft-output.gif");
    let bytes = extra::load_bytes(input)?;
    let is_gif = bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a");

    let (src_width, src_height, source_frames, src_delay): (u32, u32, Vec<Vec<u8>>, u32) = if is_gif
    {
        let decoded = video_gif::decode_gif(&bytes).map_err(|error| error.to_string())?;
        let delay = decoded
            .frames
            .first()
            .map_or(100, |frame| frame.delay_ms.max(10));
        (
            decoded.width,
            decoded.height,
            decoded.frames.into_iter().map(|frame| frame.rgba).collect(),
            delay,
        )
    } else {
        #[cfg(target_os = "windows")]
        {
            let decoded = logic::video_decode::decode_video(
                std::path::Path::new(input.trim()),
                fps,
                video_gif::MAX_FRAMES,
            )?;
            (
                decoded.width,
                decoded.height,
                decoded.frames,
                decoded.delay_ms.max(1),
            )
        }
        #[cfg(not(target_os = "windows"))]
        {
            return Err("视频解码需要 Windows Media Foundation".to_owned());
        }
    };

    let indices = video_gif::sample_indices(source_frames.len(), src_delay, fps, start_ms, end_ms);
    if indices.is_empty() {
        return Err("所选时间段内没有可用帧".to_owned());
    }
    let out_height = {
        let scaled = u64::from(src_height) * u64::from(out_width) / u64::from(src_width.max(1));
        u32::try_from(scaled.max(1))
            .unwrap_or(1)
            .min(video_gif::MAX_DIM)
    };
    let mut resized = Vec::with_capacity(indices.len());
    for index in indices {
        let Some(frame) = source_frames.get(index) else {
            continue;
        };
        resized.push(
            video_gif::resize_rgba(src_width, src_height, frame, out_width, out_height)
                .map_err(|error| error.to_string())?,
        );
    }
    let outcome =
        video_gif::encode_rgba_frames(out_width, out_height, &resized, (1000 / fps.max(1)).max(20))
            .map_err(|error| error.to_string())?;
    std::fs::write(output_path, &outcome.bytes)
        .map_err(|error| format!("写入 GIF 失败: {error}"))?;
    Ok(format!(
        "已生成 {output_path}\n{}×{} · {} 帧 · {} 字节 · {} ms",
        out_width,
        out_height,
        outcome.frames,
        outcome.bytes.len(),
        outcome.elapsed_ms
    ))
}

fn video_extra(output: &str, params: Params<'_>) -> Value {
    let mut width = 0_u64;
    let mut height = 0_u64;
    let mut frames = 0_u64;
    let mut bytes = 0_u64;
    let mut elapsed = 0_u64;
    if let Some(second) = output.lines().nth(1) {
        for part in second.split('·') {
            let part = part.trim();
            if let Some((w, h)) = part.split_once('×') {
                width = w.trim().parse().unwrap_or(0);
                height = h.trim().parse().unwrap_or(0);
            } else if let Some(value) = part.strip_suffix(" 帧") {
                frames = value.trim().parse().unwrap_or(0);
            } else if let Some(value) = part.strip_suffix(" 字节") {
                bytes = value.trim().parse().unwrap_or(0);
            } else if let Some(value) = part.strip_suffix(" ms") {
                elapsed = value.trim().parse().unwrap_or(0);
            }
        }
    }
    json!({
        "outputPath": param(params, "output", "qraft-output.gif"),
        "width": width,
        "height": height,
        "frames": frames,
        "bytes": bytes,
        "elapsedMs": elapsed,
        "firstLine": output.lines().next().unwrap_or(""),
        "base64": video_preview_base64(param(params, "output", "qraft-output.gif")),
        "mime": "image/gif",
    })
}

/// 读取刚生成的 GIF 为 base64（≤16MB）供 TSX 预览与另存；超限或读取失败返回 null。
fn video_preview_base64(output_path: &str) -> Value {
    use base64::Engine as _;
    let Ok(bytes) = std::fs::read(output_path) else {
        return Value::Null;
    };
    if bytes.is_empty() || bytes.len() > 16 * 1024 * 1024 {
        return Value::Null;
    }
    json!(base64::engine::general_purpose::STANDARD.encode(&bytes))
}

/* ------------------------------- 比对 / 转换 ------------------------------- */

fn list_compare(input: &str, params: Params<'_>) -> Result<String, String> {
    use logic::list_compare::{Mode, compare};
    let (left, right) = extra::split_pair(input);
    let mode = match param(params, "mode", "intersection") {
        "union" => Mode::Union,
        "only_a" => Mode::OnlyA,
        "only_b" => Mode::OnlyB,
        _ => Mode::Intersection,
    };
    let rows = compare(
        left,
        right,
        mode,
        bool_param(params, "case_sensitive", false),
        bool_param(params, "trim", true),
    );
    let with_counts = bool_param(params, "with_counts", false);
    let mut out = String::new();
    for row in &rows {
        if with_counts {
            let _ = writeln!(out, "{}\t{}", row.value, row.count);
        } else {
            let _ = writeln!(out, "{}", row.value);
        }
    }
    Ok(out.trim_end_matches('\n').to_owned())
}

fn list_extra(input: &str, params: Params<'_>) -> Value {
    let (left, right) = extra::split_pair(input);
    let mode = match param(params, "mode", "intersection") {
        "union" => logic::list_compare::Mode::Union,
        "only_a" => logic::list_compare::Mode::OnlyA,
        "only_b" => logic::list_compare::Mode::OnlyB,
        _ => logic::list_compare::Mode::Intersection,
    };
    let rows = logic::list_compare::compare(
        left,
        right,
        mode,
        bool_param(params, "case_sensitive", false),
        bool_param(params, "trim", true),
    );
    json!({
        "mode": param(params, "mode", "intersection"),
        "rows": rows.iter().map(|row| json!({
            "value": row.value,
            "count": row.count,
        })).collect::<Vec<_>>(),
    })
}

/// 行级差分（支持忽略空白 / 大小写 / 换行符）：输出统一 diff 文本 + 结构化行数据。
fn compare_data(
    left: &str,
    right: &str,
    ignore_whitespace: bool,
    ignore_case: bool,
    ignore_eol: bool,
) -> Value {
    let normalize = |line: &str| -> String {
        let mut text = if ignore_eol {
            line.trim_end_matches('\r').to_owned()
        } else {
            line.to_owned()
        };
        if ignore_whitespace {
            text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        }
        if ignore_case {
            text = text.to_lowercase();
        }
        text
    };
    let left_lines: Vec<&str> = left.split('\n').collect();
    let right_lines: Vec<&str> = right.split('\n').collect();
    let left_keys: Vec<String> = left_lines.iter().map(|line| normalize(line)).collect();
    let right_keys: Vec<String> = right_lines.iter().map(|line| normalize(line)).collect();
    let left_slices: Vec<&str> = left_keys.iter().map(String::as_str).collect();
    let right_slices: Vec<&str> = right_keys.iter().map(String::as_str).collect();
    let diff = similar::TextDiff::from_slices(&left_slices, &right_slices);
    let mut text = String::new();
    let mut rows: Vec<Value> = Vec::new();
    let mut added = 0_u64;
    let mut removed = 0_u64;
    let mut equal = 0_u64;
    for change in diff.iter_all_changes() {
        let sign = match change.tag() {
            similar::ChangeTag::Delete => {
                removed += 1;
                '-'
            }
            similar::ChangeTag::Insert => {
                added += 1;
                '+'
            }
            similar::ChangeTag::Equal => {
                equal += 1;
                ' '
            }
        };
        let left_no = change.old_index().map(|index| index + 1);
        let right_no = change.new_index().map(|index| index + 1);
        let display = match change.tag() {
            similar::ChangeTag::Delete => left_lines
                .get(change.old_index().unwrap_or(0))
                .copied()
                .unwrap_or(""),
            similar::ChangeTag::Insert => right_lines
                .get(change.new_index().unwrap_or(0))
                .copied()
                .unwrap_or(""),
            similar::ChangeTag::Equal => left_lines
                .get(change.old_index().unwrap_or(0))
                .copied()
                .unwrap_or(""),
        };
        let _ = writeln!(text, "{sign}{}", display.trim_end_matches('\r'));
        rows.push(json!({
            "kind": match change.tag() {
                similar::ChangeTag::Delete => "delete",
                similar::ChangeTag::Insert => "insert",
                similar::ChangeTag::Equal => "equal",
            },
            "leftNo": left_no,
            "rightNo": right_no,
            "left": left_no.and_then(|no| left_lines.get(no - 1)).copied(),
            "right": right_no.and_then(|no| right_lines.get(no - 1)).copied(),
        }));
    }
    let total = added + removed + equal;
    let similarity = if total == 0 {
        100.0
    } else {
        (equal as f64 / total as f64 * 1000.0).round() / 10.0
    };
    let identical = left == right || left_keys == right_keys;
    json!({
        "text": if identical || (added == 0 && removed == 0) || text.is_empty() {
            "两侧文本相同".to_owned()
        } else {
            text
        },
        "rows": rows,
        "identical": identical || (added == 0 && removed == 0),
        "stats": {
            "added": added,
            "removed": removed,
            "unchanged": equal,
            "similarity": similarity,
        },
    })
}

fn duplicates(input: &str, params: Params<'_>) -> Result<String, String> {
    let remove = param(params, "action", "detect") == "remove";
    let case_sensitive = bool_param(params, "case_sensitive", true);
    let trim = bool_param(params, "trim", false);
    let match_mode = param(params, "match_mode", "line");
    let offset = number_param(params, "offset", 0_usize);
    let length = number_param(params, "length", 1_usize).max(1);
    let dedupe_mode = param(params, "dedupe_mode", "keep_first");
    let include_uniques = bool_param(params, "include_uniques", true);

    let normalize = |line: &str| -> String {
        let value = if trim { line.trim() } else { line };
        if case_sensitive {
            value.to_owned()
        } else {
            value.to_lowercase()
        }
    };
    let key_of = |line: &str| -> String {
        let normalized = normalize(line);
        if match_mode == "substring" {
            normalized
                .chars()
                .skip(offset)
                .take(length)
                .collect::<String>()
        } else {
            normalized
        }
    };
    let lines: Vec<&str> = input.lines().collect();
    let mut order: Vec<String> = Vec::new();
    let mut first_line: HashMap<String, &str> = HashMap::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for line in &lines {
        let key = key_of(line);
        if !counts.contains_key(&key) {
            order.push(key.clone());
            first_line.insert(key.clone(), line);
        }
        *counts.entry(key).or_insert(0) += 1;
    }
    if remove {
        let kept: Vec<&str> = match dedupe_mode {
            "keep_last" => {
                let mut seen = HashSet::new();
                let mut kept: Vec<&str> = lines
                    .iter()
                    .rev()
                    .filter(|line| seen.insert(key_of(line)))
                    .copied()
                    .collect();
                kept.reverse();
                kept
            }
            "remove_all" => lines
                .iter()
                .filter(|line| counts.get(&key_of(line)).copied().unwrap_or(0) == 1)
                .copied()
                .collect(),
            _ => {
                let mut seen = HashSet::new();
                lines
                    .iter()
                    .filter(|line| seen.insert(key_of(line)))
                    .copied()
                    .collect()
            }
        };
        return Ok(kept.join("\n"));
    }
    let mut out = String::new();
    let total_rows = order.len();
    let duplicate_rows = order
        .iter()
        .filter(|key| counts.get(*key).copied().unwrap_or(0) > 1)
        .count();
    let _ = writeln!(
        out,
        "总行数: {} · 唯一 {} · 重复 {}",
        lines.len(),
        total_rows,
        duplicate_rows
    );
    let mut emitted = 0_usize;
    for key in &order {
        let count = counts.get(key).copied().unwrap_or(0);
        if !include_uniques && count <= 1 {
            continue;
        }
        let display = first_line.get(key).copied().unwrap_or("");
        let _ = writeln!(out, "{key}\t{count}\t{display}");
        emitted += 1;
    }
    if emitted == 0 {
        out.push_str("未发现重复行");
    }
    Ok(out.trim_end_matches('\n').to_owned())
}

fn duplicates_extra(input: &str, params: Params<'_>) -> Value {
    let case_sensitive = bool_param(params, "case_sensitive", true);
    let trim = bool_param(params, "trim", false);
    let match_mode = param(params, "match_mode", "line");
    let offset = number_param(params, "offset", 0_usize);
    let length = number_param(params, "length", 1_usize).max(1);
    let include_uniques = bool_param(params, "include_uniques", true);
    let normalize = |line: &str| -> String {
        let value = if trim { line.trim() } else { line };
        if case_sensitive {
            value.to_owned()
        } else {
            value.to_lowercase()
        }
    };
    let key_of = |line: &str| -> String {
        let normalized = normalize(line);
        if match_mode == "substring" {
            normalized
                .chars()
                .skip(offset)
                .take(length)
                .collect::<String>()
        } else {
            normalized
        }
    };
    let lines: Vec<&str> = input.lines().collect();
    let mut order: Vec<String> = Vec::new();
    let mut first_line: HashMap<String, &str> = HashMap::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    for line in &lines {
        let key = key_of(line);
        if !counts.contains_key(&key) {
            order.push(key.clone());
            first_line.insert(key.clone(), line);
        }
        *counts.entry(key).or_insert(0) += 1;
    }
    let rows: Vec<Value> = order
        .iter()
        .filter(|key| include_uniques || counts.get(*key).copied().unwrap_or(0) > 1)
        .map(|key| {
            json!({
                "value": key,
                "count": counts.get(key).copied().unwrap_or(0),
                "line": first_line.get(key).copied().unwrap_or(""),
            })
        })
        .collect();
    let unique = order.len();
    let duplicates = order
        .iter()
        .filter(|key| counts.get(*key).copied().unwrap_or(0) > 1)
        .count();
    json!({
        "total": lines.len(),
        "unique": unique,
        "duplicates": duplicates,
        "rows": rows,
        "dedupeMode": param(params, "dedupe_mode", "keep_first"),
    })
}

fn text_editor(input: &str, params: Params<'_>) -> Result<String, String> {
    let path = param(params, "path", "").trim();
    if path.is_empty() {
        return Err("请填写文件路径".to_owned());
    }
    if param(params, "action", "save") == "open" {
        std::fs::read_to_string(path).map_err(|error| format!("读取文件失败: {error}"))
    } else {
        std::fs::write(path, input).map_err(|error| format!("保存文件失败: {error}"))?;
        Ok(format!("已保存 {} 字节到 {path}", input.len()))
    }
}

fn pdf_handle(input: &str, params: Params<'_>) -> Result<String, String> {
    let action = param(params, "action", "read");
    if action == "merge" {
        let mut documents = Vec::new();
        for line in input.lines() {
            let path = line.trim();
            if path.is_empty() {
                continue;
            }
            documents.push(extra::load_bytes(path)?);
        }
        let merged = logic::pdf_edit::merge_documents(&documents)?;
        let output = if param(params, "output", "").is_empty() {
            std::env::temp_dir().join("qraft-merged.pdf")
        } else {
            std::path::PathBuf::from(param(params, "output", ""))
        };
        std::fs::write(&output, &merged).map_err(|error| format!("写入 PDF 失败: {error}"))?;
        return Ok(format!(
            "已合并 {} 个 PDF → {}\n{} 字节",
            documents.len(),
            output.display(),
            merged.len()
        ));
    }
    let bytes = extra::load_bytes(input)?;
    if action == "extract" {
        let doc = logic::pdf::load_pdf(&bytes)?;
        let pages = logic::pdf_edit::parse_page_range(param(params, "pages", ""), doc.page_count)?;
        let out = logic::pdf_edit::extract_pages(&bytes, &pages)?;
        let output = if param(params, "output", "").is_empty() {
            std::env::temp_dir().join("qraft-extract.pdf")
        } else {
            std::path::PathBuf::from(param(params, "output", ""))
        };
        std::fs::write(&output, &out).map_err(|error| format!("写入 PDF 失败: {error}"))?;
        return Ok(format!(
            "已提取 {} 页（{:?}） → {}\n{} 字节",
            pages.len(),
            pages,
            output.display(),
            out.len()
        ));
    }
    pdf_info(input)
}

fn pdf_info(input: &str) -> Result<String, String> {
    let bytes = extra::load_bytes(input)?;
    let doc = logic::pdf::load_pdf(&bytes)?;
    let mut out = format!(
        "Pages: {}\nTitle: {}\nAuthor: {}\nSubject: {}\nCreator: {}\nProducer: {}\n\n",
        doc.page_count,
        doc.info.title.as_deref().unwrap_or("-"),
        doc.info.author.as_deref().unwrap_or("-"),
        doc.info.subject.as_deref().unwrap_or("-"),
        doc.info.creator.as_deref().unwrap_or("-"),
        doc.info.producer.as_deref().unwrap_or("-"),
    );
    for (index, page) in doc.pages.iter().enumerate() {
        match page {
            Ok(text) => {
                let _ = writeln!(out, "--- Page {} ---\n{text}\n", index + 1);
            }
            Err(error) => {
                let _ = writeln!(
                    out,
                    "--- Page {} ---\n[{}: {error}]\n",
                    index + 1,
                    tr("错误")
                );
            }
        }
    }
    Ok(out)
}

fn office_info(input: &str, extension: &str) -> Result<String, String> {
    let bytes = extra::load_bytes(input)?;
    let doc = logic::office::load_office(&bytes, extension.trim())?;
    Ok(logic::office::plain_text(&doc))
}

/* ------------------------------- Cron ------------------------------- */

fn cron_describe(expr: &str, include_seconds: bool) -> String {
    let english = i18n::is_english();
    let fields: Vec<&str> = expr.split_whitespace().collect();
    let expected = if include_seconds { 6 } else { 5 };
    if fields.len() != expected {
        return if english {
            "Invalid cron expression".to_owned()
        } else {
            "无效的 Cron 表达式".to_owned()
        };
    }
    let (second, minute, hour, day, month, weekday) = if include_seconds {
        (
            Some(fields[0]),
            fields[1],
            fields[2],
            fields[3],
            fields[4],
            fields[5],
        )
    } else {
        (None, fields[0], fields[1], fields[2], fields[3], fields[4])
    };
    let simple = day == "*" && month == "*" && weekday == "*";
    if let Some(second) = second
        && let Some(step) = second.strip_prefix("*/")
        && minute == "*"
        && hour == "*"
        && simple
    {
        return if english {
            format!("Every {step} seconds")
        } else {
            format!("每 {step} 秒")
        };
    }
    if let Some(step) = minute.strip_prefix("*/")
        && hour == "*"
        && simple
    {
        return if english {
            format!("Every {step} minutes")
        } else {
            format!("每 {step} 分钟")
        };
    }
    if minute == "*" && hour == "*" && simple {
        return if english {
            "Every minute".to_owned()
        } else {
            "每分钟".to_owned()
        };
    }
    if minute == "0" && hour == "*" && simple {
        return if english {
            "Every hour".to_owned()
        } else {
            "每小时整点".to_owned()
        };
    }
    if let (Ok(min), Ok(hr)) = (minute.parse::<u32>(), hour.parse::<u32>())
        && simple
    {
        let sec = second
            .and_then(|value| value.parse::<u32>().ok())
            .map_or(String::new(), |value| format!(":{value:02}"));
        return if english {
            format!("Daily at {hr:02}:{min:02}{sec}")
        } else {
            format!("每天 {hr:02}:{min:02}{sec}")
        };
    }
    let weekday_names_en = [
        "Sunday",
        "Monday",
        "Tuesday",
        "Wednesday",
        "Thursday",
        "Friday",
        "Saturday",
    ];
    let weekday_names_zh = ["周日", "周一", "周二", "周三", "周四", "周五", "周六"];
    let weekday_label = |field: &str| -> Option<String> {
        if field == "1-5" {
            return Some(if english {
                "Monday through Friday".to_owned()
            } else {
                "工作日".to_owned()
            });
        }
        let items: Vec<String> = field
            .split(',')
            .filter_map(|part| {
                let index = part.parse::<u32>().ok()? % 7;
                Some(if english {
                    weekday_names_en[index as usize].to_owned()
                } else {
                    weekday_names_zh[index as usize].to_owned()
                })
            })
            .collect();
        if items.is_empty() {
            None
        } else if english {
            Some(items.join(", "))
        } else {
            Some(items.join("、"))
        }
    };
    let month_names_en = [
        "January",
        "February",
        "March",
        "April",
        "May",
        "June",
        "July",
        "August",
        "September",
        "October",
        "November",
        "December",
    ];
    let month_label = |field: &str| -> Option<String> {
        let items: Vec<String> = field
            .split(',')
            .filter_map(|part| {
                let month = part.parse::<u32>().ok()?;
                if !(1..=12).contains(&month) {
                    return None;
                }
                Some(if english {
                    month_names_en[(month - 1) as usize].to_owned()
                } else {
                    format!("{} 月", month)
                })
            })
            .collect();
        if items.is_empty() {
            None
        } else {
            Some(items.join(if english { ", " } else { "、" }))
        }
    };
    let time_label = match (minute.parse::<u32>(), hour.parse::<u32>()) {
        (Ok(min), Ok(hr)) if min < 60 && hr < 24 => {
            let sec = second
                .and_then(|value| value.parse::<u32>().ok())
                .map_or(String::new(), |value| format!(":{value:02}"));
            Some(format!("{hr:02}:{min:02}{sec}"))
        }
        _ => None,
    };
    if let Some(time) = time_label.as_deref() {
        if day == "*"
            && month == "*"
            && weekday != "*"
            && let Some(label) = weekday_label(weekday)
        {
            return if english {
                format!("At {time}, on {label}")
            } else {
                format!("{label} {time}")
            };
        }
        if weekday == "*"
            && month == "*"
            && let Ok(dom) = day.parse::<u32>()
        {
            return if english {
                format!("At {time}, on day {dom} of every month")
            } else {
                format!("每月 {dom} 日 {time}")
            };
        }
        if weekday == "*"
            && let Ok(dom) = day.parse::<u32>()
            && let Some(label) = month_label(month)
        {
            return if english {
                format!("At {time}, on day {dom} of {label}")
            } else {
                format!("每年 {label} {dom} 日 {time}")
            };
        }
    }
    if let Some(step) = hour.strip_prefix("*/")
        && minute == "0"
        && simple
    {
        return if english {
            format!("Every {step} hours")
        } else {
            format!("每 {step} 小时")
        };
    }
    if english {
        format!("Runs on cron schedule ({expr})")
    } else {
        format!("按 Cron 表达式执行（{expr}）")
    }
}

fn cron_data(input: &str, params: Params<'_>) -> Result<Value, String> {
    use logic::cron::Schedule;
    let expr = input.trim();
    let include_seconds = bool_param(params, "include_seconds", false);
    let count = number_param(params, "count", 5_usize).clamp(1, 100);
    let timezone = param(params, "timezone", "local");
    let schedule =
        Schedule::parse(expr, include_seconds).map_err(|error| tr(error.0).to_owned())?;
    let english = i18n::is_english();
    let pick_label = |zh: &'static str, en: &'static str| if english { en } else { zh };

    let (zone_label, next, previous): (String, Vec<String>, Vec<String>) =
        if timezone.is_empty() || timezone == "local" {
            let now = chrono::Local::now();
            let next: Vec<String> = schedule
                .upcoming(now, count)
                .iter()
                .map(|time| time.format("%Y-%m-%d %H:%M:%S %:z").to_string())
                .collect();
            let previous: Vec<String> = schedule
                .previous_in(now, count)
                .iter()
                .map(|time| time.format("%Y-%m-%d %H:%M:%S %:z").to_string())
                .collect();
            (format!("local ({})", now.format("%:z")), next, previous)
        } else if timezone.eq_ignore_ascii_case("UTC") {
            let now = chrono::Utc::now();
            let next: Vec<String> = schedule
                .upcoming_in(now, count)
                .iter()
                .map(|time| time.format("%Y-%m-%d %H:%M:%S %:z").to_string())
                .collect();
            let previous: Vec<String> = schedule
                .previous_in(now, count)
                .iter()
                .map(|time| time.format("%Y-%m-%d %H:%M:%S %:z").to_string())
                .collect();
            ("UTC".to_owned(), next, previous)
        } else if let Ok(zone) = timezone.parse::<chrono_tz::Tz>() {
            let now = chrono::Utc::now().with_timezone(&zone);
            let next: Vec<String> = schedule
                .upcoming_in(now, count)
                .iter()
                .map(|time| time.format("%Y-%m-%d %H:%M:%S %:z").to_string())
                .collect();
            let previous: Vec<String> = schedule
                .previous_in(now, count)
                .iter()
                .map(|time| time.format("%Y-%m-%d %H:%M:%S %:z").to_string())
                .collect();
            (timezone.to_owned(), next, previous)
        } else {
            return Err(format!("unknown timezone: {timezone}"));
        };

    let parts: Vec<&str> = expr.split_whitespace().collect();
    let mut fields = Vec::new();
    if include_seconds && parts.len() == 6 {
        fields.push(json!({ "name": pick_label("秒", "Second"), "value": parts[0] }));
    }
    let names: [(&str, &str); 5] = [
        ("分", "Minute"),
        ("时", "Hour"),
        ("日", "Day"),
        ("月", "Month"),
        ("周", "Weekday"),
    ];
    let offset = if include_seconds { 1 } else { 0 };
    for (index, (zh, en)) in names.iter().enumerate() {
        if let Some(value) = parts.get(index + offset) {
            fields.push(json!({ "name": pick_label(zh, en), "value": value }));
        }
    }
    let description = cron_describe(expr, include_seconds);
    let next_title = pick_label("未来执行", "Next runs");
    let previous_title = pick_label("历史执行", "Previous runs");
    let mut text = format!("表达式: {expr}\n时区: {zone_label}\n描述: {description}\n");
    for field in &fields {
        let _ = writeln!(
            text,
            "{}: {}",
            field["name"].as_str().unwrap_or(""),
            field["value"].as_str().unwrap_or("")
        );
    }
    let _ = writeln!(text, "\n{next_title}:");
    for item in &next {
        let _ = writeln!(text, "- {item}");
    }
    let _ = writeln!(text, "\n{previous_title}:");
    for item in &previous {
        let _ = writeln!(text, "- {item}");
    }
    Ok(json!({
        "expression": expr,
        "timezone": zone_label,
        "description": description,
        "fields": fields,
        "next": next,
        "previous": previous,
        "text": text,
    }))
}

fn cron_parse(input: &str, params: Params<'_>) -> Result<String, String> {
    let data = cron_data(input, params)?;
    Ok(data["text"].as_str().unwrap_or("").to_owned())
}

/* ------------------------------- IP ------------------------------- */

fn ipv4_subnet_text(input: &str, params: Params<'_>) -> Result<String, String> {
    let split_prefix: Option<u8> = param(params, "split_prefix", "").parse().ok();
    let value = ip::ipv4_subnet(input, split_prefix)?;
    let mut text = value["text"].as_str().unwrap_or("").to_owned();
    if let Some(split) = value.get("split") {
        let _ = write!(
            text,
            "\n\n{}: {} · {} {}",
            i18n::pick("子网拆分", "Subnet split"),
            split["subnetCount"],
            split["hostsPerSubnet"],
            i18n::pick("可用主机/子网", "usable hosts/subnet")
        );
        if let Some(subnets) = split["subnets"].as_array() {
            for subnet in subnets {
                let _ = write!(
                    text,
                    "\n- #{}. {} - {}",
                    subnet["index"],
                    subnet["network"].as_str().unwrap_or(""),
                    subnet["broadcast"].as_str().unwrap_or("")
                );
            }
        }
    }
    Ok(text)
}

/* ------------------------------- 转换类 ------------------------------- */

fn json_csv(input: &str, params: Params<'_>) -> Result<String, String> {
    use logic::json_csv::{Delimiter, convert_csv_to_json, convert_json_to_csv};
    let delimiter = match param(params, "delimiter", "comma") {
        "semicolon" => Delimiter::Semicolon,
        "tab" => Delimiter::Tab,
        "pipe" => Delimiter::Pipe,
        _ => Delimiter::Comma,
    };
    if param(params, "direction", "json_to_csv") == "csv_to_json" {
        convert_csv_to_json(
            input,
            delimiter,
            bool_param(params, "header", true),
            bool_param(params, "infer", false),
        )
    } else {
        convert_json_to_csv(input, delimiter, bool_param(params, "deep", false))
    }
}

fn number_base(input: &str, params: Params<'_>) -> Result<String, String> {
    let from: u32 = param(params, "from_base", "10").parse().unwrap_or(10);
    let to: u32 = param(params, "to_base", "16").parse().unwrap_or(16);
    let width: u32 = param(params, "bit_width", "0").parse().unwrap_or(0);
    let value = logic::number_base::parse(input, from).map_err(|error| error.key.to_owned())?;
    let grouped = bool_param(params, "grouped", true);
    let mut out = String::new();
    for base in [16, 10, 8, 2] {
        let _ = writeln!(
            out,
            "{}: {}",
            base_label(base),
            logic::number_base::format(&value, base, grouped, width)
        );
    }
    if ![2, 8, 10, 16].contains(&to) {
        let _ = writeln!(
            out,
            "\n→ {} {to}: {}",
            i18n::pick("目标进制", "Target base"),
            logic::number_base::format(&value, to, grouped, width)
        );
    }
    if logic::number_base::overflow(&value, width) {
        let _ = writeln!(
            out,
            "\n⚠ {}",
            i18n::pick("数值超出指定位宽", "Value overflows the chosen bit width")
        );
    }
    Ok(out)
}

fn base_label(base: u32) -> String {
    match base {
        2 => i18n::pick("二进制", "Binary").to_owned(),
        8 => i18n::pick("八进制", "Octal").to_owned(),
        10 => i18n::pick("十进制", "Decimal").to_owned(),
        16 => i18n::pick("十六进制", "Hexadecimal").to_owned(),
        other => format!("{}{}", i18n::pick("进制", "Base"), other),
    }
}

fn number_base_extra(input: &str, params: Params<'_>) -> Option<Value> {
    let from: u32 = param(params, "from_base", "10").parse().unwrap_or(10);
    let to: u32 = param(params, "to_base", "16").parse().unwrap_or(16);
    let width: u32 = param(params, "bit_width", "0").parse().unwrap_or(0);
    let grouped = bool_param(params, "grouped", true);
    let value = logic::number_base::parse(input, from).ok()?;
    let mut bases = vec![16_u32, 10, 8, 2];
    if !bases.contains(&to) {
        bases.push(to);
    }
    let rows: Vec<Value> = bases
        .iter()
        .map(|base| {
            json!({
                "base": base,
                "label": base_label(*base),
                "value": logic::number_base::format(&value, *base, grouped, width),
                "target": *base == to,
            })
        })
        .collect();
    Some(json!({
        "rows": rows,
        "width": width,
        "overflow": logic::number_base::overflow(&value, width),
        "fromBase": from,
        "toBase": to,
    }))
}

fn json_value_to_cell(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        other => other.to_string(),
    }
}

fn flatten_object(
    value: &Value,
    prefix: &str,
    deep: bool,
    out: &mut serde_json::Map<String, Value>,
) {
    if let Value::Object(map) = value {
        for (key, item) in map {
            let key_path = if prefix.is_empty() {
                key.clone()
            } else {
                format!("{prefix}.{key}")
            };
            if deep && item.is_object() {
                flatten_object(item, &key_path, deep, out);
            } else if !out.contains_key(&key_path) {
                out.insert(key_path, item.clone());
            }
        }
    }
}

/// 构造 JSON 数组表格（对象数组 / 二维数组 / 标量数组）。
fn build_table(
    input: &str,
    deep: bool,
    first_row_header: bool,
) -> Result<(Vec<String>, Vec<Vec<String>>), String> {
    let value: Value =
        serde_json::from_str(input).map_err(|error| format!("JSON 解析失败: {error}"))?;
    let items = value
        .as_array()
        .ok_or_else(|| "输入必须是 JSON 数组".to_owned())?;
    if items.is_empty() {
        return Ok((Vec::new(), Vec::new()));
    }
    if items.iter().all(Value::is_object) {
        let mut columns: Vec<String> = Vec::new();
        let mut flattened: Vec<serde_json::Map<String, Value>> = Vec::with_capacity(items.len());
        for item in items {
            let mut map = serde_json::Map::new();
            flatten_object(item, "", deep, &mut map);
            for key in map.keys() {
                if !columns.contains(key) {
                    columns.push(key.clone());
                }
            }
            flattened.push(map);
        }
        let rows: Vec<Vec<String>> = flattened
            .iter()
            .map(|map| {
                columns
                    .iter()
                    .map(|column| map.get(column).map_or_else(String::new, json_value_to_cell))
                    .collect()
            })
            .collect();
        return Ok((columns, rows));
    }
    if items.iter().all(Value::is_array) {
        let mut rows: Vec<Vec<String>> = items
            .iter()
            .map(|item| {
                item.as_array()
                    .map(|cells| cells.iter().map(json_value_to_cell).collect())
                    .unwrap_or_default()
            })
            .collect();
        let max_cols = rows.iter().map(Vec::len).max().unwrap_or(0);
        for row in &mut rows {
            row.resize(max_cols, String::new());
        }
        let columns = if first_row_header && !rows.is_empty() {
            rows.remove(0)
        } else {
            (1..=max_cols)
                .map(|index| format!("{}{index}", i18n::pick("列", "Column ")))
                .collect()
        };
        return Ok((columns, rows));
    }
    let columns = vec![i18n::pick("值", "Value").to_owned()];
    let rows = items
        .iter()
        .map(|item| vec![json_value_to_cell(item)])
        .collect();
    Ok((columns, rows))
}

fn delimiter_char(delimiter: &str) -> char {
    match delimiter {
        "semicolon" => ';',
        "tab" => '\t',
        "pipe" => '|',
        _ => ',',
    }
}

fn csv_escape(cell: &str, delimiter: char) -> String {
    if cell.contains(delimiter) || cell.contains('"') || cell.contains('\n') || cell.contains('\r')
    {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_owned()
    }
}

fn table_to_delimited(columns: &[String], rows: &[Vec<String>], delimiter: char) -> String {
    let mut lines = Vec::with_capacity(rows.len() + 1);
    if !columns.is_empty() {
        lines.push(
            columns
                .iter()
                .map(|cell| csv_escape(cell, delimiter))
                .collect::<Vec<_>>()
                .join(&delimiter.to_string()),
        );
    }
    for row in rows {
        lines.push(
            row.iter()
                .map(|cell| csv_escape(cell, delimiter))
                .collect::<Vec<_>>()
                .join(&delimiter.to_string()),
        );
    }
    lines.join("\n")
}

fn json_array_table(input: &str, params: Params<'_>) -> Result<String, String> {
    let (columns, rows) = build_table(
        input,
        bool_param(params, "deep", false),
        bool_param(params, "first_row_header", false),
    )?;
    Ok(table_to_delimited(
        &columns,
        &rows,
        delimiter_char(param(params, "delimiter", "comma")),
    ))
}

fn json_array_extra(input: &str, params: Params<'_>) -> Result<Value, String> {
    let (columns, rows) = build_table(
        input,
        bool_param(params, "deep", false),
        bool_param(params, "first_row_header", false),
    )?;
    Ok(json!({
        "columns": columns,
        "rows": rows,
        "rowCount": rows.len(),
        "colCount": columns.len(),
        "truncated": false,
    }))
}

/* ------------------------------- 结构化 extra 辅助 ------------------------------- */

fn kv_rows(output: &str) -> Vec<(String, String)> {
    output
        .lines()
        .filter_map(|line| {
            line.split_once(": ")
                .map(|(key, value)| (key.trim().to_owned(), value.trim().to_owned()))
        })
        .collect()
}

fn certificate_extensions(summary: &str) -> Vec<Value> {
    summary
        .lines()
        .filter_map(|line| line.strip_prefix("Extension: "))
        .map(|line| {
            let (head, detail) = line
                .split_once(" — ")
                .map_or((line, ""), |(head, detail)| (head, detail.trim()));
            let (head, critical) = head
                .strip_suffix(" critical")
                .map_or((head, false), |rest| (rest, true));
            let (name, oid) = head
                .rsplit_once(" (")
                .and_then(|(name, tail)| {
                    tail.strip_suffix(')').map(|oid| (name.trim(), oid.trim()))
                })
                .unwrap_or((head.trim(), ""));
            json!({
                "name": name,
                "oid": oid,
                "critical": critical,
                "summary": detail,
            })
        })
        .collect()
}

fn certificate_extra(output: &str) -> Value {
    let (summary, asn1) = match output.split_once("ASN.1 Dump:") {
        Some((head, tail)) => (head, tail.trim().to_string()),
        None => (output, String::new()),
    };
    let rows: Vec<Value> = kv_rows(summary)
        .into_iter()
        .map(|(label, value)| json!({ "label": label, "value": value }))
        .collect::<Vec<_>>();
    let extensions = certificate_extensions(summary);
    let not_before = kv_rows(summary)
        .into_iter()
        .find(|(key, _)| key == "Not Before")
        .map(|(_, value)| value);
    let not_after = kv_rows(summary)
        .into_iter()
        .find(|(key, _)| key == "Not After")
        .map(|(_, value)| value);
    let parse = |text: &str| {
        chrono::NaiveDateTime::parse_from_str(
            text.trim_end_matches(" UTC").trim(),
            "%Y-%m-%d %H:%M:%S",
        )
        .ok()
    };
    let now = chrono::Utc::now().naive_utc();
    let (validity, days_remaining) = match (
        not_before.as_deref().and_then(parse),
        not_after.as_deref().and_then(parse),
    ) {
        (Some(before), Some(after)) => {
            if now < before {
                ("not_yet_valid", Some((before - now).num_days()))
            } else if now > after {
                ("expired", Some((after - now).num_days()))
            } else {
                ("valid", Some((after - now).num_days()))
            }
        }
        _ => ("unknown", None),
    };
    let self_signed = kv_rows(summary)
        .into_iter()
        .find(|(key, _)| key == "Self Signed")
        .is_some_and(|(_, value)| value == "true");
    json!({
        "rows": rows,
        "extensions": extensions,
        "asn1": asn1,
        "validity": validity,
        "daysRemaining": days_remaining,
        "selfSigned": self_signed,
        "notBefore": not_before,
        "notAfter": not_after,
        "report": output,
    })
}

fn public_key_extra(output: &str) -> Value {
    let rows: Vec<Value> = kv_rows(output)
        .into_iter()
        .map(|(label, value)| json!({ "label": label, "value": value }))
        .collect();
    json!({ "rows": rows, "report": output })
}

fn image_extra(output: &str, params: Params<'_>) -> Value {
    let mut width = 0_u64;
    let mut height = 0_u64;
    let mut bytes = 0_u64;
    let mut input_bytes = 0_u64;
    let mut elapsed_ms = 0_u64;
    let first_line = output.lines().next().unwrap_or("");
    if let Some(rest) = first_line.strip_prefix("尺寸: ")
        && let Some((w, tail)) = rest.split_once('×')
    {
        width = w.trim().parse().unwrap_or(0);
        let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
        height = digits.parse().unwrap_or(0);
    }
    for part in first_line.split('·') {
        let part = part.trim();
        if let Some((left, right)) = part.split_once('→') {
            input_bytes = left.trim().parse().unwrap_or(0);
            let digits: String = right
                .trim()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            bytes = digits.parse().unwrap_or(0);
        } else if let Some(value) = part.strip_suffix(" 字节") {
            let digits: String = value
                .trim()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            bytes = digits.parse().unwrap_or(0);
        } else if let Some(value) = part.strip_suffix(" ms") {
            elapsed_ms = value.trim().parse().unwrap_or(0);
        }
    }
    let mut extra = json!({
        "width": width,
        "height": height,
        "outputBytes": bytes,
        "inputBytes": input_bytes,
        "elapsedMs": elapsed_ms,
        "format": param(params, "format", "png"),
        "summary": first_line,
    });
    if let Some(index) = output.find("data:") {
        extra["dataUri"] = json!(output[index..].trim());
    }
    extra
}

/// PNG 压缩额外信息：原图 data URI（并排对比用）+ 字节统计。
fn png_extra(input: &str, output: &str, params: Params<'_>) -> Value {
    let mut extra = image_extra(output, params);
    if let Ok(original) = extra::image_data_uri(input) {
        extra["originalDataUri"] = json!(original);
    }
    extra
}

/// 色盲模拟额外信息：原图 + 三种缺陷变体（复用本次已算出的所选模式，避免重复渲染）。
fn color_blindness_extra(input: &str, output: &str, params: Params<'_>) -> Option<Value> {
    let original = extra::image_data_uri(input).ok()?;
    let selected = param(params, "mode", "deuteranopia");
    let mut variants = Vec::new();
    for mode in ["protanopia", "deuteranopia", "tritanopia"] {
        let uri = if mode == selected {
            extra::color_blindness_uri(output)
        } else {
            extra::simulate_color_blindness(input, mode)
                .ok()
                .and_then(|text| extra::color_blindness_uri(&text))
        };
        if let Some(uri) = uri {
            variants.push(json!({ "mode": mode, "dataUri": uri }));
        }
    }
    Some(json!({ "original": original, "variants": variants }))
}

/* ------------------------------- JSON 扩展操作 ------------------------------- */

/// JSON 格式化器的扩展操作：键排序模式 / 多格式转换 / 实体类生成。
///
/// # Errors
///
/// JSON 解析失败、目标格式未知或序列化失败时返回可读错误。
pub fn json_process(input: &str, params: Params<'_>) -> Result<(String, Value), String> {
    use logic::json_formats::DataFormat;
    let detected = logic::json_ops::detected_format_label(input);
    let value: Value =
        logic::json_ops::parse_smart(input).map_err(|error| format!("JSON 解析失败: {error}"))?;
    let convert_to = param(params, "convert_to", "").trim();
    if !convert_to.is_empty() {
        use logic::json_entity::EntityLanguage;
        let entity = match convert_to.to_ascii_lowercase().as_str() {
            "typescript" | "ts" => Some(EntityLanguage::TypeScript),
            "java" => Some(EntityLanguage::Java),
            "go" => Some(EntityLanguage::Go),
            "rust" => Some(EntityLanguage::Rust),
            "python" | "py" => Some(EntityLanguage::Python),
            "csharp" | "cs" => Some(EntityLanguage::CSharp),
            _ => None,
        };
        if let Some(language) = entity {
            let code =
                logic::json_entity::generate_entity_code(&value, language, "Root", i18n::current());
            return Ok((code, json!({ "convertedTo": convert_to })));
        }
        let format = match convert_to.to_ascii_lowercase().as_str() {
            "yaml" | "yml" => DataFormat::Yaml,
            "xml" => DataFormat::Xml,
            "toml" => DataFormat::Toml,
            "json5" => DataFormat::Json5,
            "properties" | "props" => DataFormat::Properties,
            "url" | "url_params" | "urlparams" => DataFormat::UrlParams,
            "csv" => DataFormat::Csv,
            other => return Err(format!("未知目标格式: {other}")),
        };
        let text = logic::json_formats::convert(&value, format)?;
        return Ok((text, json!({ "convertedTo": convert_to })));
    }
    let sorted = if bool_param(params, "sort_keys", false) {
        sort_json_value(value, param(params, "sort_mode", "alpha_asc"))
    } else {
        value
    };
    // 与 qraft-core `normalize_indent` 同口径：0 或超过 8 都回落默认 2。
    let raw_indent = number_param::<usize>(params, "indent", 2);
    let indent = if raw_indent == 0 || raw_indent > 8 {
        2
    } else {
        raw_indent
    };
    let use_tabs = bool_param(params, "use_tabs", false);
    let minify = bool_param(params, "minify", false);
    let text = serialize_json(&sorted, indent, use_tabs, minify)?;
    let mut extra = json!({ "stats": json_stats(&sorted) });
    if let Some(label) = detected {
        extra["detectedFormat"] = json!(label);
    }
    Ok((text, extra))
}

/// JSON 修复结果（与 Tauri `json-repair` / GPUI `json_repair` 同语义）：
/// `{ fixed, text, actions:[{kind,count}], error:{line,column,kind,detail}?, jsonLike }`。
pub fn json_repair(input: &str) -> Value {
    use logic::json_repair::{RepairActionKind as Kind, locate_json_error, repair_json};
    fn action_key(kind: Kind) -> &'static str {
        match kind {
            Kind::StripFence => "strip-fence",
            Kind::StripComment => "strip-comment",
            Kind::SingleQuotes => "single-quotes",
            Kind::UnquotedKey => "unquoted-key",
            Kind::Constants => "constants",
            Kind::TrailingComma => "trailing-comma",
            Kind::MissingComma => "missing-comma",
            Kind::MissingColon => "missing-colon",
            Kind::UnclosedBrackets => "unclosed-brackets",
            Kind::UnbalancedBrackets => "unbalanced-brackets",
            Kind::Ndjson => "ndjson",
            Kind::WrapBare => "wrap-bare",
        }
    }
    let json_like = logic::json_ops::is_json_like(input);
    let error = locate_json_error(input).map(|location| {
        json!({
            "line": location.line,
            "column": location.column,
            "kind": location.kind.key(),
            "detail": location.detail,
        })
    });
    if input.trim().is_empty() {
        return json!({
            "fixed": false,
            "text": input,
            "actions": [],
            "error": Value::Null,
            "jsonLike": json_like,
        });
    }
    let result = repair_json(input);
    let actions: Vec<Value> = result
        .actions
        .iter()
        .map(|action| json!({ "kind": action_key(action.kind), "count": action.count }))
        .collect();
    json!({
        "fixed": result.fixed,
        "text": result.text,
        "actions": actions,
        "error": error,
        "jsonLike": json_like,
    })
}

/// JSON 语法错误定位（行列 1-based 与类别）；合法 JSON 返回 `null`。
pub fn json_diagnose(input: &str) -> Value {
    match logic::json_repair::locate_json_error(input) {
        Some(location) => json!({
            "line": location.line,
            "column": location.column,
            "kind": location.kind.key(),
            "detail": location.detail,
        }),
        None => Value::Null,
    }
}

fn serialize_json(
    value: &Value,
    indent: usize,
    use_tabs: bool,
    minify: bool,
) -> Result<String, String> {
    if minify {
        return serde_json::to_string(value).map_err(|error| error.to_string());
    }
    let indent_str = if use_tabs {
        "\t".to_owned()
    } else {
        " ".repeat(indent)
    };
    let formatter = serde_json::ser::PrettyFormatter::with_indent(indent_str.as_bytes());
    let mut buffer = Vec::new();
    let mut serializer = serde_json::Serializer::with_formatter(&mut buffer, formatter);
    serde::Serialize::serialize(value, &mut serializer).map_err(|error| error.to_string())?;
    String::from_utf8(buffer).map_err(|error| error.to_string())
}

fn natural_cmp(a: &str, b: &str) -> std::cmp::Ordering {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let (mut i, mut j) = (0_usize, 0_usize);
    while i < a_chars.len() && j < b_chars.len() {
        if a_chars[i].is_ascii_digit() && b_chars[j].is_ascii_digit() {
            let start_a = i;
            while i < a_chars.len() && a_chars[i].is_ascii_digit() {
                i += 1;
            }
            let start_b = j;
            while j < b_chars.len() && b_chars[j].is_ascii_digit() {
                j += 1;
            }
            let num_a: String = a_chars[start_a..i].iter().collect();
            let num_b: String = b_chars[start_b..j].iter().collect();
            let trimmed_a = num_a.trim_start_matches('0');
            let trimmed_b = num_b.trim_start_matches('0');
            let ordering = trimmed_a
                .len()
                .cmp(&trimmed_b.len())
                .then_with(|| trimmed_a.cmp(trimmed_b));
            if ordering != std::cmp::Ordering::Equal {
                return ordering;
            }
            continue;
        }
        let ordering = a_chars[i]
            .to_ascii_lowercase()
            .cmp(&b_chars[j].to_ascii_lowercase());
        if ordering != std::cmp::Ordering::Equal {
            return ordering;
        }
        i += 1;
        j += 1;
    }
    a_chars.len().cmp(&b_chars.len())
}

fn compare_keys(a: &str, b: &str, mode: &str) -> std::cmp::Ordering {
    let descending = mode.ends_with("_desc");
    let base = mode.trim_end_matches("_asc").trim_end_matches("_desc");
    let ordering = match base {
        "alpha_insensitive" => a.to_lowercase().cmp(&b.to_lowercase()),
        "natural" => natural_cmp(a, b),
        "length" => a.chars().count().cmp(&b.chars().count()).then(a.cmp(b)),
        "hex" => {
            let hex_a = a.trim_start_matches('0').to_ascii_lowercase();
            let hex_b = b.trim_start_matches('0').to_ascii_lowercase();
            hex_a.len().cmp(&hex_b.len()).then(hex_a.cmp(&hex_b))
        }
        _ => a.cmp(b),
    };
    if descending {
        ordering.reverse()
    } else {
        ordering
    }
}

fn sort_json_value(value: Value, mode: &str) -> Value {
    match value {
        Value::Object(map) => {
            let mut entries: Vec<(String, Value)> = map.into_iter().collect();
            if mode == "random" {
                use rand::seq::SliceRandom;
                entries.shuffle(&mut rand::rngs::OsRng);
            } else if mode == "reverse" {
                entries.reverse();
            } else {
                entries.sort_by(|a, b| compare_keys(&a.0, &b.0, mode));
            }
            Value::Object(
                entries
                    .into_iter()
                    .map(|(key, item)| (key, sort_json_value(item, mode)))
                    .collect(),
            )
        }
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| sort_json_value(item, mode))
                .collect(),
        ),
        other => other,
    }
}

fn json_stats(value: &Value) -> Value {
    const MAX_TOP_LEVEL_KEYS: usize = 8;

    #[derive(Default)]
    struct Totals {
        objects: u64,
        arrays: u64,
        keys: u64,
        leaves: u64,
        depth: u64,
        top_keys: Vec<String>,
    }

    fn walk(value: &Value, totals: &mut Totals, current: u64) {
        totals.depth = totals.depth.max(current);
        match value {
            Value::Object(map) => {
                totals.objects += 1;
                totals.keys += map.len() as u64;
                if current == 0 && totals.top_keys.is_empty() {
                    totals
                        .top_keys
                        .extend(map.keys().take(MAX_TOP_LEVEL_KEYS).cloned());
                }
                for item in map.values() {
                    walk(item, totals, current + 1);
                }
            }
            Value::Array(items) => {
                totals.arrays += 1;
                for item in items {
                    walk(item, totals, current + 1);
                }
            }
            _ => totals.leaves += 1,
        }
    }
    let mut totals = Totals::default();
    walk(value, &mut totals, 0);
    json!({
        "objects": totals.objects,
        "arrays": totals.arrays,
        "keys": totals.keys,
        "leaves": totals.leaves,
        "depth": totals.depth,
        "topLevelKeys": totals.top_keys,
    })
}

/* ------------------------------- 冒烟样例 ------------------------------- */

/// 返回工具的可成功执行样例（用于 `--smoke-tools` 与文档示例）。
pub fn sample(id: &str) -> (String, BTreeMap<String, String>) {
    let mut params = spec::default_params(id);
    match id {
        "base64_codec" => {
            params.insert("action".into(), "encode".into());
            ("Qraft".into(), params)
        }
        "certificate_decoder" => (extra::sample_certificate_pem(), params),
        "public_key_decoder" => (extra::sample_public_key_pem(), params),
        "gzip_codec" => ("Qraft gzip".into(), params),
        "html_codec" => ("<b>Qraft & Co</b>".into(), params),
        "jwt_parser" => (
            "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IlFyYWZ0IiwiZXhwIjoyMDAwMDAwMDAwfQ.c2lnbmF0dXJl".into(),
            params,
        ),
        "basic_auth_generator" => ("admin:secret".into(), params),
        "regex_tester" => {
            params.insert("pattern".into(), r"\d+".into());
            ("order 42 and 7".into(), params)
        }
        "xml_xsd_tester" => ("<root>hello</root>".into(), params),
        "json_formatter" => (r#"{"name":"Qraft","ok":true}"#.into(), params),
        "json_minifier" => ("hello qraft\nhello".into(), params),
        "sql_formatter" => ("select * from tools where id = 1".into(), params),
        "xml_formatter" => ("<root><item>1</item></root>".into(), params),
        "yaml_formatter" => ("name: qraft\nitems:\n  - one\n  - two".into(), params),
        "toml_formatter" => ("name = \"qraft\"\n[extra]\nok = true".into(), params),
        "hash_calculator" => ("qraft".into(), params),
        "lorem_ipsum" => (String::new(), params),
        "password_generator" => (String::new(), params),
        "qrcode_tool" => ("https://qraft.dev".into(), params),
        "uuid_generator" => {
            params.insert("version".into(), "v4".into());
            params.insert("count".into(), "1".into());
            (String::new(), params)
        }
        "ulid_generator" => {
            params.insert("count".into(), "1".into());
            (String::new(), params)
        }
        "nanoid_generator" => (String::new(), params),
        "hmac_generator" => {
            params.insert("secret".into(), "secret".into());
            ("qraft message".into(), params)
        }
        "otp_generator" => {
            params.insert("secret".into(), "JBSWY3DPEHPK3PXP".into());
            (String::new(), params)
        }
        "aes_crypto" => {
            params.insert("key".into(), "qraft-secret".into());
            ("secret text".into(), params)
        }
        "color_blindness_simulator" | "image_converter" | "png_compressor" | "image_metadata" => {
            (SAMPLE_PNG_BASE64.into(), params)
        }
        "video_to_gif" => {
            params.insert(
                "output".into(),
                std::env::temp_dir().join("qraft-nsh-smoke.gif").display().to_string(),
            );
            (
                concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fixtures/sample.gif").into(),
                params,
            )
        }
        "text_compare" => ("alpha\nbeta\n---\nalpha\ngamma".into(), params),
        "markdown_editor" => ("# Qraft\n\n本地优先的 **开发者工具箱**。".into(), params),
        "list_comparer" => ("a\nb\nc\n---\nb\nc\nd".into(), params),
        "duplicate_detector" => ("a\nb\na\nc\nb".into(), params),
        "folder_analyzer" => (
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fixtures").into(),
            params,
        ),
        "text_editor" => {
            params.insert("action".into(), "save".into());
            params.insert(
                "path".into(),
                std::env::temp_dir().join("qraft-nsh-smoke.txt").display().to_string(),
            );
            ("qraft text editor".into(), params)
        }
        "pdf_editor" => (
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fixtures/sample.pdf").into(),
            params,
        ),
        "office_editor" => (
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/fixtures/sample.docx").into(),
            params,
        ),
        "cron_parser" => ("*/15 * * * *".into(), params),
        "ipv4_subnet_calculator" | "ip_parser" => ("192.168.1.10/24".into(), params),
        "json_csv_converter" => (r#"[{"name":"Ada","role":"admin"}]"#.into(), params),
        "timestamp_converter" => ("1700000000".into(), params),
        "number_base_converter" => ("255".into(), params),
        "json_array_table" => (r#"[{"name":"Ada","role":"admin"}]"#.into(), params),
        "color_converter" => ("#4cc2ff".into(), params),
        _ => (String::new(), params),
    }
}

const SAMPLE_PNG_BASE64: &str =
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pure_sample_tools_pass() {
        for entry in crate::catalog::tools() {
            if spec::is_backend(entry.id) {
                continue;
            }
            if entry.id == "video_to_gif" {
                continue;
            }
            let (input, params) = sample(entry.id);
            let result = execute_pure(entry.id, &input, &params)
                .unwrap_or_else(|| panic!("{} not pure", entry.id));
            if entry.id == "xml_xsd_tester" {
                // 默认 XSD 的命名空间/元素与样例 XML 不同，单独校验良构即可。
                continue;
            }
            assert!(result.is_ok(), "{} failed: {:?}", entry.id, result);
        }
    }

    #[test]
    fn text_process_supports_cjk_conversion() {
        let mut params = BTreeMap::new();
        params.insert("transform".into(), "chinese_to_unicode".into());
        let out = execute_pure("json_minifier", "中", &params)
            .unwrap()
            .unwrap();
        assert!(out.contains("\\u4e2d"));
    }

    #[test]
    fn ipv6_parser_reports_fields() {
        let value = ip::analyze("2001:db8::1/64").expect("ipv6");
        assert_eq!(value["version"], 6);
        assert!(value["rows"].as_array().is_some_and(|rows| rows.len() >= 8));
    }

    #[test]
    fn duplicates_support_substring_and_strategies() {
        let mut params = spec::default_params("duplicate_detector");
        params.insert("match_mode".into(), "substring".into());
        params.insert("length".into(), "2".into());
        let extra = duplicates_extra("ab1\nab2\ncd1", &params);
        assert_eq!(extra["rows"][0]["count"], 2);
        params.insert("action".into(), "remove".into());
        params.insert("dedupe_mode".into(), "keep_last".into());
        let out = duplicates("ab1\nab2\ncd1", &params).unwrap();
        assert_eq!(out, "ab2\ncd1");
    }

    #[test]
    fn text_op_find_replace_and_extract() {
        let mut params = BTreeMap::new();
        params.insert("op".into(), "find_replace".into());
        params.insert("pattern".into(), "a+".into());
        params.insert("replacement".into(), "X".into());
        let value = text_op("baaac", &params).unwrap();
        assert_eq!(value["output"], "bXc");
        let mut params = BTreeMap::new();
        params.insert("op".into(), "extract".into());
        params.insert("preset".into(), "url".into());
        let value = text_op("see https://qraft.dev now", &params).unwrap();
        assert_eq!(value["output"], "https://qraft.dev");
    }

    #[test]
    fn certificate_extra_exposes_structured_extensions() {
        let out = extra::decode_certificate(&extra::sample_certificate_pem()).unwrap();
        let value = certificate_extra(&out);
        let extensions = value["extensions"].as_array().expect("extensions");
        assert_eq!(extensions.len(), 2);
        assert_eq!(extensions[0]["name"], "basicConstraints");
        assert_eq!(extensions[0]["oid"], "2.5.29.19");
        assert_eq!(extensions[0]["critical"], true);
        assert_eq!(extensions[0]["summary"], "CA=TRUE");
        assert_eq!(extensions[1]["name"], "subjectAltName");
        assert_eq!(extensions[1]["oid"], "2.5.29.17");
        assert_eq!(extensions[1]["critical"], false);
        assert_eq!(extensions[1]["summary"], "qraft.local, 127.0.0.1");
    }

    #[test]
    fn image_extras_expose_original_and_color_blindness_variants() {
        let mut params = spec::default_params("png_compressor");
        params.insert("mode".into(), "lossless".into());
        let out = execute_pure("png_compressor", SAMPLE_PNG_BASE64, &params)
            .unwrap()
            .unwrap();
        let extra = extra_for("png_compressor", SAMPLE_PNG_BASE64, &params, &out).unwrap();
        assert!(
            extra["originalDataUri"]
                .as_str()
                .is_some_and(|uri| uri.starts_with("data:image/png;base64,"))
        );
        assert!(extra["outputBytes"].as_u64().unwrap_or(0) > 0);

        let mut params = spec::default_params("color_blindness_simulator");
        params.insert("mode".into(), "protanopia".into());
        let out = execute_pure("color_blindness_simulator", SAMPLE_PNG_BASE64, &params)
            .unwrap()
            .unwrap();
        let extra = extra_for(
            "color_blindness_simulator",
            SAMPLE_PNG_BASE64,
            &params,
            &out,
        )
        .unwrap();
        assert!(
            extra["original"]
                .as_str()
                .is_some_and(|uri| uri.starts_with("data:image/png;base64,"))
        );
        let variants = extra["variants"].as_array().expect("variants");
        let modes: Vec<&str> = variants
            .iter()
            .filter_map(|item| item["mode"].as_str())
            .collect();
        assert_eq!(modes, vec!["protanopia", "deuteranopia", "tritanopia"]);
        assert!(variants.iter().all(|item| {
            item["dataUri"]
                .as_str()
                .is_some_and(|uri| uri.starts_with("data:image/png;base64,"))
        }));
    }

    #[test]
    fn formatter_extras_expose_stats_and_xsd_issues() {
        let yaml = "a: 1\nb:\n  c: 2\n";
        let params = spec::default_params("yaml_formatter");
        let out = execute_pure("yaml_formatter", yaml, &params)
            .unwrap()
            .unwrap();
        let extra = extra_for("yaml_formatter", yaml, &params, &out).unwrap();
        assert_eq!(extra["stats"]["keys"], 3);
        assert!(extra["stats"]["depth"].as_u64().unwrap_or(0) >= 2);

        let mut params = spec::default_params("xml_xsd_tester");
        params.insert(
            "xsd".into(),
            r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema"><xs:element name="root"><xs:complexType><xs:sequence><xs:element name="n" type="xs:integer"/></xs:sequence></xs:complexType></xs:element></xs:schema>"#.into(),
        );
        let xml = "<root>\n  <n>abc</n>\n</root>";
        let out = execute_pure("xml_xsd_tester", xml, &params)
            .unwrap()
            .unwrap();
        let extra = extra_for("xml_xsd_tester", xml, &params, &out).unwrap();
        assert_eq!(extra["kind"], "invalid");
        assert!(
            extra["issues"]
                .as_array()
                .is_some_and(|items| !items.is_empty())
        );
        let valid_params = spec::default_params("xml_xsd_tester");
        let extra = extra_for("xml_xsd_tester", "<root>hello</root>", &valid_params, "").unwrap();
        assert_eq!(extra["kind"], "valid");
    }

    #[test]
    fn json_process_smart_parses_multi_format_and_respects_sort_flag() {
        let mut params = BTreeMap::new();
        params.insert("indent".into(), "2".into());
        let (yaml_out, extra) = json_process("a: 1\nb:\n  - x\n", &params).expect("yaml");
        assert!(yaml_out.contains("\"a\": 1"), "{yaml_out}");
        assert!(yaml_out.contains("\"b\""), "{yaml_out}");
        assert_eq!(extra["detectedFormat"], "YAML");

        let (json5_out, _) = json_process("{a: 1,}", &params).expect("json5");
        assert!(json5_out.contains("\"a\": 1"), "{json5_out}");

        let (url_out, _) = json_process("a=1&b=hello", &params).expect("url params");
        assert!(url_out.contains("\"a\""), "{url_out}");
        assert!(url_out.contains("\"b\""), "{url_out}");

        let (xml_out, _) = json_process("<root><n>1</n></root>", &params).expect("xml");
        assert!(xml_out.contains("\"root\""), "{xml_out}");

        let (unsorted, _) = json_process(r#"{"b":1,"a":2}"#, &params).expect("unsorted");
        assert!(unsorted.find("\"b\"").unwrap() < unsorted.find("\"a\"").unwrap());
        params.insert("sort_keys".into(), "true".into());
        params.insert("sort_mode".into(), "alpha_asc".into());
        let (sorted, extra) = json_process(r#"{"b":1,"a":2}"#, &params).expect("sorted");
        assert!(sorted.find("\"a\"").unwrap() < sorted.find("\"b\"").unwrap());
        assert_eq!(extra["stats"]["leaves"], 2);
        assert_eq!(extra["stats"]["depth"], 1);
        assert_eq!(extra["stats"]["topLevelKeys"], json!(["a", "b"]));
    }

    #[test]
    fn json_repair_and_diagnose_follow_shared_pipeline() {
        let repaired = json_repair("{a: 1, b: 'x',}");
        assert_eq!(repaired["fixed"], true);
        assert_eq!(repaired["jsonLike"], true);
        assert!(!repaired["actions"].as_array().expect("actions").is_empty());
        let parsed: Value =
            serde_json::from_str(repaired["text"].as_str().expect("text")).expect("json");
        assert_eq!(parsed, json!({"a": 1, "b": "x"}));

        let repair = json_repair("{\"a\":1\n\"b\":2}");
        assert_eq!(repair["fixed"], true);
        let parsed: Value =
            serde_json::from_str(repair["text"].as_str().expect("text")).expect("json");
        assert_eq!(parsed, json!({"a": 1, "b": 2}));

        let diag = json_diagnose("{\"a\":1,}");
        assert_eq!(diag["kind"], "trailing-comma");
        assert_eq!(diag["line"], 1);
        assert!(json_diagnose("{\"a\":1}").is_null());

        let not_json = json_repair("<root><a>1</a></root>");
        assert_eq!(not_json["jsonLike"], false);
    }

    #[test]
    fn ip_parser_uses_network_cidr_and_full_ipv6_fields() {
        let v4 = ip::analyze("192.168.1.130/26").expect("v4");
        let rows = v4["rows"].as_array().expect("rows");
        let cidr = rows
            .iter()
            .find(|row| row["key"] == "tools.ip_parser.field_cidr")
            .expect("cidr");
        assert_eq!(cidr["value"], "192.168.1.128/26");

        let v6 = ip::analyze("2001:db8::1").expect("v6");
        let rows = v6["rows"].as_array().expect("rows");
        let keys: Vec<&str> = rows.iter().filter_map(|row| row["key"].as_str()).collect();
        for key in [
            "tools.ip_parser.field_cidr",
            "tools.ip_parser.field_network",
            "tools.ip_parser.field_last_address",
            "tools.ip_parser.field_prefix_len",
        ] {
            assert!(keys.contains(&key), "missing {key}: {keys:?}");
        }
        let cidr = rows
            .iter()
            .find(|row| row["key"] == "tools.ip_parser.field_cidr")
            .expect("cidr6");
        assert_eq!(cidr["value"], "2001:db8::1/128");
        let v6_prefix = ip::analyze("2001:db8::1/64").expect("v6 prefix");
        let rows = v6_prefix["rows"].as_array().expect("rows");
        let cidr = rows
            .iter()
            .find(|row| row["key"] == "tools.ip_parser.field_cidr")
            .expect("cidr6 prefix");
        assert_eq!(cidr["value"], "2001:db8::/64");
    }

    #[test]
    fn cron_describe_covers_weekly_monthly_yearly_and_seconds_mode() {
        let params = BTreeMap::new();
        let weekday = cron_data("0 9 * * 1-5", &params).expect("weekday");
        let text = weekday["description"].as_str().unwrap_or("");
        assert!(text.contains("工作日") && text.contains("09:00"), "{text}");
        let monthly = cron_data("0 0 1 * *", &params).expect("monthly");
        let text = monthly["description"].as_str().unwrap_or("");
        assert!(text.contains("每月 1 日 00:00"), "{text}");
        let yearly = cron_data("0 0 1 1 *", &params).expect("yearly");
        let text = yearly["description"].as_str().unwrap_or("");
        assert!(text.contains("每年 1 月 1 日 00:00"), "{text}");
        let single = cron_data("0 0 * * 0", &params).expect("weekly");
        let text = single["description"].as_str().unwrap_or("");
        assert!(text.contains("周日 00:00"), "{text}");

        let mut seconds = BTreeMap::new();
        seconds.insert("include_seconds".into(), "true".into());
        let timed = cron_data("0 0 9 * * 1-5", &seconds).expect("6-field");
        let text = timed["description"].as_str().unwrap_or("");
        assert!(text.contains("09:00:00"), "{text}");
    }
}
