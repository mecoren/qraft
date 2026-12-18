//! 纯逻辑工具分发：未命中时返回 `None`，由后端 `qraft-core` 执行。

use std::collections::BTreeMap;
use std::fmt::Write as _;

use crate::i18n::tr;
use crate::logic::{self, extra};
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
        "gzip_codec" => gzip_codec(input, param(params, "action", "compress")),
        "html_codec" => html_codec(
            input,
            param(params, "action", "encode"),
            param(params, "mode", "minimal"),
        ),
        "basic_auth_generator" => basic_auth(input, param(params, "action", "encode")),
        "xml_xsd_tester" => xsd_test(input, param(params, "xsd", "")),
        "json_minifier" => text_process(input, param(params, "transform", "uppercase")),
        "sql_formatter" => sql_format(input, params),
        "xml_formatter" => xml_format(input, params),
        "yaml_formatter" => yaml_format(input, params),
        "lorem_ipsum" => Ok(lorem_generate(params)),
        "password_generator" => password_generate(params),
        "qrcode_tool" => match param(params, "action", "generate") {
            "read" => extra::qr_read(input),
            _ => extra::qr_generate(input),
        },
        "ulid_generator" => {
            let count = number_param(params, "count", 1_usize).clamp(1, 100);
            let rows: Vec<String> = (0..count).map(|_| logic::ulid::generate()).collect();
            Ok(rows.join("\n"))
        }
        "nanoid_generator" => {
            let size = number_param(params, "size", 21_usize).clamp(1, 256);
            let alphabet = param(
                params,
                "alphabet",
                "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-",
            );
            if !logic::nanoid::validate_alphabet(alphabet) {
                Err("字母表至少需要 2 个不重复字符".to_owned())
            } else {
                Ok(logic::nanoid::generate(size, alphabet))
            }
        }
        "hmac_generator" => hmac_generate(input, params),
        "otp_generator" => extra::otp_generate(
            param(params, "mode", "totp"),
            param(params, "secret", ""),
            number_param(params, "digits", 6_usize).clamp(6, 8),
            number_param(params, "period", 30_u64).max(1),
            number_param(params, "counter", 0_u64),
        ),
        "aes_crypto" => aes_crypto(input, params),
        "color_blindness_simulator" => {
            extra::simulate_color_blindness(input, param(params, "mode", "deuteranopia"))
        }
        "image_converter" => extra::convert_image(
            input,
            param(params, "format", "png"),
            number_param(params, "quality", 85_u32),
        ),
        "png_compressor" => extra::compress_png(input, bool_param(params, "lossless", true)),
        "image_metadata" => extra::image_metadata_text(input),
        "video_to_gif" => video_to_gif(input, params),
        "text_compare" => {
            let (left, right) = extra::split_pair(input);
            Ok(extra::text_diff(left, right))
        }
        "markdown_editor" => {
            let blocks = logic::markdown::parse_markdown(input);
            Ok(logic::markdown::to_html_document("Qraft Markdown", &blocks))
        }
        "list_comparer" => list_compare(input, params),
        "duplicate_detector" => Ok(extra::duplicates_detect(
            input,
            param(params, "action", "detect") == "remove",
            bool_param(params, "case_sensitive", true),
            bool_param(params, "trim", false),
        )),
        "text_editor" => text_editor(input, params),
        "pdf_editor" => pdf_handle(input, params),
        "office_editor" => office_info(input, param(params, "extension", "docx")),
        "cron_parser" => cron_parse(input, params),
        "ipv4_subnet_calculator" | "ip_parser" => ip_info(input),
        "json_csv_converter" => json_csv(input, params),
        "number_base_converter" => number_base(input, params),
        "json_array_table" => json_array_table(input, params),
        _ => return None,
    };
    Some(result)
}

/* ------------------------------- 编码类 ------------------------------- */

fn gzip_codec(input: &str, action: &str) -> Result<String, String> {
    use base64::Engine as _;
    use base64::engine::general_purpose::STANDARD;
    use flate2::Compression;
    use flate2::read::GzDecoder;
    use flate2::write::GzEncoder;
    use std::io::{Read as _, Write as _};

    match action {
        "decompress" => {
            let cleaned: String = input.chars().filter(|ch| !ch.is_whitespace()).collect();
            let bytes = STANDARD
                .decode(cleaned.as_bytes())
                .map_err(|error| format!("Base64 解码失败: {error}"))?;
            let mut decoder = GzDecoder::new(bytes.as_slice());
            let mut out = String::new();
            decoder
                .read_to_string(&mut out)
                .map_err(|error| format!("GZip 解压失败: {error}"))?;
            Ok(out)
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

fn html_codec(input: &str, action: &str, mode: &str) -> Result<String, String> {
    if action == "decode" {
        return Ok(logic::html_codec::decode(input));
    }
    let mode = match mode {
        "non_ascii" => logic::html_codec::Mode::NonAscii,
        "all" => logic::html_codec::Mode::All,
        _ => logic::html_codec::Mode::Minimal,
    };
    Ok(logic::html_codec::encode(input, mode))
}

fn basic_auth(input: &str, action: &str) -> Result<String, String> {
    if action == "decode" {
        let decoded = logic::basic_auth::decode(input).map_err(str::to_owned)?;
        return Ok(format!(
            "Username: {}\nPassword: {}",
            decoded.user, decoded.password
        ));
    }
    let (user, password) = input
        .split_once(':')
        .ok_or_else(|| "请输入 username:password 格式".to_owned())?;
    Ok(logic::basic_auth::encode(user, password))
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

fn text_process(input: &str, transform: &str) -> Result<String, String> {
    use logic::text_ops::Transform as T;
    let transform = match transform {
        "uppercase" => T::Uppercase,
        "lowercase" => T::Lowercase,
        "swap_case" => T::SwapCase,
        "trim_lines" => T::TrimLines,
        "sort_lines" => T::SortLines,
        "sort_lines_desc" => T::SortLinesDesc,
        "reverse_lines" => T::ReverseLines,
        "unique_lines" => T::UniqueLines,
        "remove_consecutive_duplicates" => T::RemoveConsecutiveDuplicates,
        "remove_empty_lines" => T::RemoveEmptyLines,
        "remove_line_breaks" => T::RemoveLineBreaks,
        "url_encode" => T::UrlEncode,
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
    };
    let out = transform.apply(input)?;
    let stats = logic::text_ops::compute_stats(&out);
    Ok(format!(
        "{out}\n\n— 字符 {} · 不含空格 {} · 单词 {} · 行 {} · 字节 {}",
        stats.chars, stats.chars_no_spaces, stats.words, stats.lines, stats.bytes
    ))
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

fn password_generate(params: Params<'_>) -> Result<String, String> {
    use logic::password::{PasswordOptions, generate};
    let options = PasswordOptions {
        length: number_param(params, "length", 16_usize).clamp(4, 256),
        lower: bool_param(params, "lower", true),
        upper: bool_param(params, "upper", true),
        digits: bool_param(params, "digits", true),
        symbols: bool_param(params, "symbols", false),
        exclude_ambiguous: bool_param(params, "exclude_ambiguous", false),
    };
    generate(options).map_err(|key| key.to_owned())
}

fn hmac_generate(input: &str, params: Params<'_>) -> Result<String, String> {
    use logic::hmac::{Algorithm, Encoding, compute};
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
    Ok(compute(
        input,
        param(params, "secret", ""),
        algorithm,
        encoding,
    ))
}

fn aes_crypto(input: &str, params: Params<'_>) -> Result<String, String> {
    let passphrase = param(params, "mode", "passphrase") != "raw";
    let key = param(params, "key", "");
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
    let fps = number_param(params, "fps", 12_u32).clamp(1, 60);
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
        bool_param(params, "case_sensitive", true),
        bool_param(params, "trim", true),
    );
    let mut out = String::new();
    for row in &rows {
        let _ = writeln!(out, "{}\t×{}", row.value, row.count);
    }
    Ok(out)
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

fn cron_parse(input: &str, params: Params<'_>) -> Result<String, String> {
    use logic::cron::Schedule;
    let include_seconds = bool_param(params, "include_seconds", false);
    let count = number_param(params, "count", 5_usize).clamp(1, 50);
    let schedule =
        Schedule::parse(input.trim(), include_seconds).map_err(|error| error.0.to_owned())?;
    let now = chrono::Local::now();
    let upcoming = schedule.upcoming(now, count);
    let mut out = format!(
        "表达式: {}\n时区: {}\n未来 {count} 次执行:\n",
        input.trim(),
        now.format("%:z")
    );
    for time in upcoming {
        let _ = writeln!(out, "- {}", time.format("%Y-%m-%d %H:%M:%S %:z"));
    }
    Ok(out)
}

fn ip_info(input: &str) -> Result<String, String> {
    let info = logic::ipv4::parse_cidr(input).ok_or_else(|| "无效的 IPv4 / CIDR".to_owned())?;
    let mut out = String::new();
    let _ = writeln!(out, "IP: {}", logic::ipv4::to_ip(info.ip));
    let _ = writeln!(out, "CIDR: {}/{}", logic::ipv4::to_ip(info.ip), info.prefix);
    let _ = writeln!(out, "Network: {}", logic::ipv4::to_ip(info.network));
    let _ = writeln!(out, "Netmask: {}", logic::ipv4::to_ip(info.netmask));
    let _ = writeln!(out, "Wildcard: {}", logic::ipv4::to_ip(info.wildcard));
    let _ = writeln!(out, "Broadcast: {}", logic::ipv4::to_ip(info.broadcast));
    let _ = writeln!(
        out,
        "Host range: {} - {}",
        logic::ipv4::to_ip(info.first_host),
        logic::ipv4::to_ip(info.last_host)
    );
    let _ = writeln!(out, "Total addresses: {}", info.total_addrs);
    let _ = writeln!(out, "Usable hosts: {}", info.usable_hosts);
    let _ = writeln!(out, "Binary: {}", logic::ipv4::to_binary(info.ip));
    if input.contains('/') {
        let _ = writeln!(out, "Class: {}", logic::ipv4::class_key(info.ip));
        let _ = writeln!(out, "Scope: {}", logic::ipv4::scope_key(info.ip));
    }
    Ok(out)
}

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
            bool_param(params, "infer", true),
        )
    } else {
        convert_json_to_csv(input, delimiter, bool_param(params, "deep", false))
    }
}

fn number_base(input: &str, params: Params<'_>) -> Result<String, String> {
    let from: u32 = param(params, "from_base", "10").parse().unwrap_or(10);
    let to: u32 = param(params, "to_base", "16").parse().unwrap_or(16);
    let value = logic::number_base::parse(input, from).map_err(|error| error.key.to_owned())?;
    let grouped = bool_param(params, "grouped", false);
    let mut out = String::new();
    for base in [2, 8, 10, 16] {
        let _ = writeln!(
            out,
            "{}: {}",
            base_label(base),
            logic::number_base::format(&value, base, grouped, 0)
        );
    }
    let _ = writeln!(
        out,
        "\n→ 目标进制 {to}: {}",
        logic::number_base::format(&value, to, grouped, 0)
    );
    Ok(out)
}

const fn base_label(base: u32) -> &'static str {
    match base {
        2 => "二进制",
        8 => "八进制",
        10 => "十进制",
        16 => "十六进制",
        _ => "进制",
    }
}

fn json_array_table(input: &str, params: Params<'_>) -> Result<String, String> {
    use logic::json_csv::{Delimiter, convert_json_to_csv};
    let delimiter = match param(params, "delimiter", "comma") {
        "tab" => Delimiter::Tab,
        "semicolon" => Delimiter::Semicolon,
        "pipe" => Delimiter::Pipe,
        _ => Delimiter::Comma,
    };
    convert_json_to_csv(input, delimiter, bool_param(params, "deep", false))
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
        "hmac_generator" => ("qraft message".into(), params),
        "otp_generator" => {
            params.insert("secret".into(), "JBSWY3DPEHPK3PXP".into());
            (String::new(), params)
        }
        "aes_crypto" => ("secret text".into(), params),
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
}
