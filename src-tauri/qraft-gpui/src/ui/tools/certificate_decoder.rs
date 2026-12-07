//! 证书解码（GPUI 视图）：本地解析 PEM / Base64 DER / HEX 证书。
//!
//! Tauri 版经 `@peculiar/x509` 解析；GPUI 版不引入 X.509 依赖，内置最小
//! DER 读取器解析证书骨架（版本 / 序列号 / 主体 / 颁发者 / 有效期 / SAN /
//! 指纹 / 公钥算法），只做展示，不做签名校验。

// 视图分支用 `if let/else` 表达「错误 → 正常」两态更直观，
// `map_or_else` 会把两侧都强制闭包化。
#![allow(clippy::option_if_let_else)]


use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use chrono::{NaiveDate, NaiveTime, Utc};
use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{TextareaState};
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Window, div, px,
};
use num_bigint::BigUint;
use sha1::Sha1;
use sha2::{Digest as _, Sha256};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 解析后的证书摘要字段。
struct CertificateReport {
    version: String,
    serial: String,
    subject: String,
    issuer: String,
    not_before: String,
    not_after: String,
    not_before_ts: i64,
    not_after_ts: i64,
    signature_algorithm: String,
    public_key: String,
    sans: Vec<String>,
    sha1: String,
    sha256: String,
    pem: String,
}

/// 证书解码视图。
pub struct CertificateDecoderView {
    input: gpui::Entity<TextareaState>,
    report: Option<CertificateReport>,
    error: Option<String>,
}

impl CertificateDecoderView {
    /// 跨工具 handoff：写入待解析的 PEM 文本。
    pub fn set_handoff_text(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.input
            .update(cx, |state, cx| state.set_value(text, window, cx));
        self.report = None;
        self.error = None;
        cx.notify();
    }

    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let input = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.certificate_decoder.title_input"))
        });
        Self {
            input,
            report: None,
            error: None,
        }
    }

    /// 解析输入框中的证书；空输入清空结果。
    fn parse(&mut self, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.report = None;
            self.error = None;
            cx.notify();
            return;
        }
        match parse_certificate_input(&text) {
            Ok(report) => {
                self.report = Some(report);
                self.error = None;
            }
            Err(detail) => {
                self.report = None;
                self.error = Some(format!(
                    "{}\n{detail}",
                    i18n::t(i18n::current(), "tools.certificate_decoder.error_parse_failed")
                ));
            }
        }
        cx.notify();
    }

    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let actions = vec![config::header_action_disabled(
            "cert-parse",
            i18n::t(lang, "tools.certificate_decoder.btn_parse"),
            Some("play"),
            false,
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.certificate_mut() {
                    view.parse(cx);
                }
            }),
        )];

        let input_body = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(config::text_editor(&self.input, false, 2, cx))
            .into_any_element();
        let input_pane = config::text_pane(
            i18n::t(lang, "tools.certificate_decoder.title_input").to_string(),
            actions,
            input_body,
            cx,
        );

        let copy_pem = config::header_action(
            "cert-copy-pem",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.certificate_mut()
                    && let Some(report) = view.report.as_ref()
                {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(report.pem.clone()));
                }
            }),
        );

        let output_body = if let Some(error) = self.error.as_ref() {
            div()
                .flex_1()
                .min_h_0()
                .child(config::error_banner(error, cx))
                .into_any_element()
        } else if let Some(report) = self.report.as_ref() {
            report_body(report, lang, cx)
        } else {
            div()
                .flex_1()
                .min_h_0()
                .child(config::empty_hint(
                    i18n::t(lang, "tools.certificate_decoder.empty_hint"),
                    cx,
                ))
                .into_any_element()
        };

        let output_pane = config::text_pane(
            i18n::t(lang, "tools.certificate_decoder.title_output").to_string(),
            vec![copy_pem],
            output_body,
            cx,
        );

        let split = config::split_half(
            "certificate-decoder-split",
            crate::ui::tools::config::viewport_size(window).0,
            input_pane,
            output_pane,
        );

        div()
            .id("certificate-decoder")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

/// 结果区：状态行 + 各字段分节。
#[allow(clippy::too_many_lines)] // 单一报告布局
fn report_body(report: &CertificateReport, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let now = Utc::now().timestamp();
    let (status_key, status_color, days_left) = if now < report.not_before_ts {
        (
            "tools.certificate_decoder.status_not_yet_valid",
            theme.warning,
            None,
        )
    } else if now > report.not_after_ts {
        (
            "tools.certificate_decoder.status_expired",
            theme.danger,
            None,
        )
    } else {
        (
            "tools.certificate_decoder.status_valid",
            theme.success,
            Some((report.not_after_ts - now + 86_399) / 86_400),
        )
    };
    let status_row = div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap(px(12.))
        .text_size(px(11.))
        .child(
            div()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(status_color)
                .child(i18n::t(lang, status_key)),
        )
        .children(days_left.map(|days| {
            let days = days.to_string();
            div().text_color(theme.muted_foreground).child(i18n::t_with(
                lang,
                "tools.certificate_decoder.field_days_left",
                &[("days", days.as_str())],
            ))
        }));

    let mut scroll = div()
        .id("certificate-output-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .gap(px(12.))
        .p(px(12.))
        .child(status_row);

    scroll = scroll.child(section(
        i18n::t(lang, "tools.certificate_decoder.section_basic"),
        vec![
            field_row(
                i18n::t(lang, "tools.certificate_decoder.label_subject"),
                &report.subject,
                false,
                cx,
            ),
            field_row(
                i18n::t(lang, "tools.certificate_decoder.label_issuer"),
                &report.issuer,
                false,
                cx,
            ),
            field_row(
                i18n::t(lang, "tools.certificate_decoder.label_serial"),
                &report.serial,
                true,
                cx,
            ),
            field_row(
                i18n::t(lang, "tools.certificate_decoder.label_version"),
                &report.version,
                false,
                cx,
            ),
        ],
        cx,
    ));

    scroll = scroll.child(section(
        i18n::t(lang, "tools.certificate_decoder.section_validity"),
        vec![
            field_row(
                i18n::t(lang, "tools.certificate_decoder.label_not_before"),
                &report.not_before,
                true,
                cx,
            ),
            field_row(
                i18n::t(lang, "tools.certificate_decoder.label_not_after"),
                &report.not_after,
                true,
                cx,
            ),
        ],
        cx,
    ));

    scroll = scroll.child(section(
        i18n::t(lang, "tools.certificate_decoder.section_signature"),
        vec![
            field_row(
                i18n::t(lang, "tools.certificate_decoder.label_signature_algorithm"),
                &report.signature_algorithm,
                false,
                cx,
            ),
            field_row(
                i18n::t(lang, "tools.certificate_decoder.label_public_key_algorithm"),
                &report.public_key,
                false,
                cx,
            ),
        ],
        cx,
    ));

    scroll = scroll.child(section(
        i18n::t(lang, "tools.certificate_decoder.section_fingerprints"),
        vec![
            fingerprint_row(
                "SHA-1",
                &report.sha1,
                "cert-copy-sha1",
                |report| report.sha1.as_str(),
                lang,
                cx,
            ),
            fingerprint_row(
                "SHA-256",
                &report.sha256,
                "cert-copy-sha256",
                |report| report.sha256.as_str(),
                lang,
                cx,
            ),
        ],
        cx,
    ));

    if !report.sans.is_empty() {
        scroll = scroll.child(section(
            i18n::t(lang, "tools.certificate_decoder.section_extensions"),
            report
                .sans
                .iter()
                .map(|san| {
                    div()
                        .text_size(px(11.))
                        .font_family(theme.mono_font_family.clone())
                        .text_color(theme.foreground)
                        .child(san.clone())
                        .into_any_element()
                })
                .collect(),
            cx,
        ));
    }

    scroll.into_any_element()
}

/// 分节标题 + 字段行。
fn section(title: &str, rows: Vec<AnyElement>, cx: &gpui::App) -> AnyElement {
    let theme = cx.theme();
    let mut container = div().flex().flex_col().gap(px(2.)).child(
        div()
            .text_size(px(12.))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme.foreground)
            .child(title.to_string()),
    );
    for row in rows {
        container = container.child(row);
    }
    container.into_any_element()
}

/// 键值行：96px 标签列 + 可换行值列。
fn field_row(label: &str, value: &str, mono: bool, cx: &gpui::App) -> AnyElement {
    let theme = cx.theme();
    let value_element = div()
        .flex_1()
        .min_w_0()
        .text_size(px(12.))
        .text_color(theme.foreground)
        .child(value.to_string());
    let value_element = if mono {
        value_element
            .font_family(theme.mono_font_family.clone())
            .text_size(px(11.))
    } else {
        value_element
    };
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .py(px(2.))
        .child(
            div()
                .w(px(96.))
                .flex_shrink_0()
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(label.to_string()),
        )
        .child(value_element)
        .into_any_element()
}

/// 指纹行：值 + 复制按钮（点击时从视图取当前报告，避免闭包持有快照）。
fn fingerprint_row(
    label: &str,
    value: &str,
    id: &'static str,
    field: fn(&CertificateReport) -> &str,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let value_element = div()
        .flex_1()
        .min_w_0()
        .text_size(px(11.))
        .font_family(theme.mono_font_family.clone())
        .text_color(theme.foreground)
        .child(value.to_string());
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .py(px(2.))
        .child(
            div()
                .w(px(96.))
                .flex_shrink_0()
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(label.to_string()),
        )
        .child(value_element)
        .child(
            Button::new(id)
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.certificate_mut()
                        && let Some(report) = view.report.as_ref()
                    {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                            field(report).to_string(),
                        ));
                    }
                }))
                .into_any_element(),
        )
        .into_any_element()
}

// ---------------------------------------------------------------------------
// 最小 DER 读取器
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Tlv<'a> {
    tag: u8,
    value: &'a [u8],
}

struct DerReader<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> DerReader<'a> {
    const fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, pos: 0 }
    }

    const fn is_empty(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek_tag(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    /// 读取一个 TLV；多字节标签与不定长编码直接拒绝。
    fn read_tlv(&mut self) -> Result<Tlv<'a>, String> {
        let tag = *self
            .bytes
            .get(self.pos)
            .ok_or_else(|| "unexpected end of DER".to_string())?;
        self.pos += 1;
        if tag & 0x1F == 0x1F {
            return Err("multi-byte DER tags are not supported".into());
        }
        let first = *self
            .bytes
            .get(self.pos)
            .ok_or_else(|| "truncated DER length".to_string())?;
        self.pos += 1;
        let length = if first & 0x80 == 0 {
            usize::from(first)
        } else {
            let count = usize::from(first & 0x7F);
            if count == 0 {
                return Err("indefinite DER lengths are not supported".into());
            }
            if count > 4 {
                return Err("DER length is too large".into());
            }
            let end = self.pos + count;
            let length_bytes = self
                .bytes
                .get(self.pos..end)
                .ok_or_else(|| "truncated DER length".to_string())?;
            self.pos = end;
            let mut length = 0usize;
            for &byte in length_bytes {
                length = (length << 8) | usize::from(byte);
            }
            length
        };
        let end = self
            .pos
            .checked_add(length)
            .ok_or_else(|| "DER length overflow".to_string())?;
        let value = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| "truncated DER value".to_string())?;
        self.pos = end;
        Ok(Tlv { tag, value })
    }

    fn read_expected(&mut self, tag: u8) -> Result<&'a [u8], String> {
        let tlv = self.read_tlv()?;
        if tlv.tag != tag {
            return Err(format!(
                "unexpected DER tag {:#04X} (expected {tag:#04X})",
                tlv.tag
            ));
        }
        Ok(tlv.value)
    }

    fn read_sequence(&mut self) -> Result<Self, String> {
        Ok(Self::new(self.read_expected(0x30)?))
    }

    fn read_set(&mut self) -> Result<Self, String> {
        Ok(Self::new(self.read_expected(0x31)?))
    }

    fn read_oid(&mut self) -> Result<String, String> {
        decode_oid(self.read_expected(0x06)?)
    }

    fn read_integer(&mut self) -> Result<&'a [u8], String> {
        let value = self.read_expected(0x02)?;
        if value.is_empty() {
            return Err("empty DER integer".into());
        }
        Ok(value)
    }

    fn read_bit_string(&mut self) -> Result<&'a [u8], String> {
        let value = self.read_expected(0x03)?;
        let (unused, rest) = value
            .split_first()
            .ok_or_else(|| "empty DER bit string".to_string())?;
        if *unused > 7 {
            return Err("invalid DER bit string padding".into());
        }
        Ok(rest)
    }

}

/// 解码 OID 各段（base-128 拼接；首段拆分出前两个弧）。
fn decode_oid(bytes: &[u8]) -> Result<String, String> {
    let mut arcs = Vec::new();
    let mut value = 0u64;
    for &byte in bytes {
        value = value
            .checked_shl(7)
            .and_then(|value| value.checked_add(u64::from(byte & 0x7F)))
            .ok_or_else(|| "OID component overflow".to_string())?;
        if byte & 0x80 == 0 {
            arcs.push(value);
            value = 0;
        }
    }
    if !bytes.is_empty() && bytes.last().is_some_and(|byte| byte & 0x80 != 0) {
        return Err("truncated OID".into());
    }
    let first = *arcs.first().ok_or_else(|| "empty OID".to_string())?;
    let (root, second) = match first {
        0..=39 => (0, first),
        40..=79 => (1, first - 40),
        _ => (2, first - 80),
    };
    let mut parts = vec![root.to_string(), second.to_string()];
    parts.extend(arcs[1..].iter().map(u64::to_string));
    Ok(parts.join("."))
}

/// DER INTEGER 按无符号大端解读为十进制字符串（去掉符号前导零）。
fn integer_decimal(bytes: &[u8]) -> String {
    let trimmed = trim_leading_zeros(bytes);
    BigUint::from_bytes_be(trimmed).to_str_radix(10)
}

fn integer_u64(bytes: &[u8]) -> Option<u64> {
    bytes.iter().try_fold(0u64, |value, &byte| {
        value.checked_mul(256)?.checked_add(u64::from(byte))
    })
}

fn trim_leading_zeros(bytes: &[u8]) -> &[u8] {
    match bytes.iter().position(|&byte| byte != 0) {
        Some(index) => &bytes[index..],
        None => &[],
    }
}

/// 去除前导零后的有效位数。
fn bit_length(bytes: &[u8]) -> usize {
    let trimmed = trim_leading_zeros(bytes);
    let Some(&first) = trimmed.first() else {
        return 0;
    };
    (trimmed.len() - 1) * 8 + 8 - usize::try_from(first.leading_zeros()).unwrap_or(0)
}

fn hex_colon(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02X}"))
        .collect::<Vec<_>>()
        .join(":")
}

// ---------------------------------------------------------------------------
// PEM / HEX 输入解码
// ---------------------------------------------------------------------------

struct PemInput {
    label: String,
    der: Vec<u8>,
}

/// 接受 PEM、裸 Base64 DER 或 HEX；PEM 体对空白与换行不敏感。
fn decode_pem_or_der(raw: &str) -> Result<PemInput, String> {
    let text = raw.trim().trim_matches(|ch| matches!(ch, '"' | '\'' | '`'));
    if text.is_empty() {
        return Err("input is empty".into());
    }
    if let Some((label, body)) = split_pem(text)? {
        let cleaned: String = body.chars().filter(|ch| !ch.is_whitespace()).collect();
        let der = BASE64_STANDARD
            .decode(cleaned.as_bytes())
            .map_err(|error| format!("invalid PEM base64: {error}"))?;
        return Ok(PemInput { label, der });
    }
    let compact: String = text
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != ':')
        .collect();
    if compact.is_empty() {
        return Err("input is empty".into());
    }
    let is_hex =
        compact.len().is_multiple_of(2) && compact.bytes().all(|byte| byte.is_ascii_hexdigit());
    let der = if is_hex {
        decode_hex(&compact)?
    } else {
        BASE64_STANDARD
            .decode(compact.as_bytes())
            .map_err(|error| format!("invalid base64: {error}"))?
    };
    Ok(PemInput {
        label: String::new(),
        der,
    })
}

fn split_pem(text: &str) -> Result<Option<(String, &str)>, String> {
    let Some(begin) = text.find("-----BEGIN ") else {
        return Ok(None);
    };
    let after_begin = &text[begin + "-----BEGIN ".len()..];
    let Some(label_end) = after_begin.find("-----") else {
        return Err("malformed PEM header".into());
    };
    let label = after_begin[..label_end].trim().to_string();
    let body = &after_begin[label_end + "-----".len()..];
    let Some(end) = body.find("-----END ") else {
        return Err("PEM footer is missing".into());
    };
    Ok(Some((label, &body[..end])))
}

fn decode_hex(text: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(text.len() / 2);
    for pair in text.as_bytes().as_chunks::<2>().0 {
        let high = char::from(pair[0])
            .to_digit(16)
            .ok_or_else(|| "invalid hex input".to_string())?;
        let low = char::from(pair[1])
            .to_digit(16)
            .ok_or_else(|| "invalid hex input".to_string())?;
        out.push(u8::try_from(high * 16 + low).map_err(|_| "invalid hex input".to_string())?);
    }
    Ok(out)
}

fn wrap_pem(label: &str, der: &[u8]) -> String {
    use std::fmt::Write as _;

    let encoded = BASE64_STANDARD.encode(der);
    let mut out = format!("-----BEGIN {label}-----\n");
    for chunk in encoded.as_bytes().chunks(64) {
        out.push_str(&String::from_utf8_lossy(chunk));
        out.push('\n');
    }
    let _ = writeln!(out, "-----END {label}-----");
    out
}

// ---------------------------------------------------------------------------
// X.509 / X.509 时间
// ---------------------------------------------------------------------------

fn parse_certificate_input(raw: &str) -> Result<CertificateReport, String> {
    let input = decode_pem_or_der(raw)?;
    if !input.label.is_empty() && input.label != "CERTIFICATE" {
        let label = input.label.as_str();
        return Err(format!("unexpected PEM label: {label}"));
    }
    let mut report = parse_certificate(&input.der)?;
    report.pem = wrap_pem("CERTIFICATE", &input.der);
    Ok(report)
}

fn parse_certificate(der: &[u8]) -> Result<CertificateReport, String> {
    let mut outer = DerReader::new(der);
    let mut certificate = outer.read_sequence()?;
    let mut tbs = certificate.read_sequence()?;
    let mut signature_algorithm = certificate.read_sequence()?;
    let signature_oid = signature_algorithm.read_oid()?;
    let _signature_value = certificate.read_bit_string()?;

    let version = if tbs.peek_tag() == Some(0xA0) {
        let explicit = tbs.read_expected(0xA0)?;
        let mut version_reader = DerReader::new(explicit);
        let number = integer_u64(version_reader.read_integer()?).unwrap_or(0);
        format!("v{}", number.saturating_add(1))
    } else {
        "v1".to_string()
    };
    let serial = integer_decimal(tbs.read_integer()?);

    let _tbs_signature = tbs.read_sequence()?;
    let issuer = parse_name(&mut tbs)?;
    let mut validity = tbs.read_sequence()?;
    let not_before = parse_time_value(&mut validity)?;
    let not_after = parse_time_value(&mut validity)?;
    let subject = parse_name(&mut tbs)?;

    let mut spki = tbs.read_sequence()?;
    let mut spki_algorithm = spki.read_sequence()?;
    let key_oid = spki_algorithm.read_oid()?;
    let key_parameters = if spki_algorithm.is_empty() {
        None
    } else {
        Some(spki_algorithm.read_tlv()?)
    };
    let key_bits = spki.read_bit_string()?;
    let public_key = describe_public_key(&key_oid, key_parameters, key_bits)?;

    let mut sans = Vec::new();
    while !tbs.is_empty() {
        let tlv = tbs.read_tlv()?;
        if tlv.tag == 0xA3 {
            sans = parse_sans(tlv.value)?;
        }
    }

    let sha1 = Sha1::digest(der);
    let sha256 = Sha256::digest(der);

    Ok(CertificateReport {
        version,
        serial,
        subject,
        issuer,
        not_before: not_before.text,
        not_after: not_after.text,
        not_before_ts: not_before.timestamp,
        not_after_ts: not_after.timestamp,
        signature_algorithm: signature_algorithm_name(&signature_oid),
        public_key,
        sans,
        sha1: hex_colon(sha1.as_slice()),
        sha256: hex_colon(sha256.as_slice()),
        pem: String::new(),
    })
}

fn parse_name(reader: &mut DerReader<'_>) -> Result<String, String> {
    let mut name = reader.read_sequence()?;
    let mut parts = Vec::new();
    while !name.is_empty() {
        let mut rdn = name.read_set()?;
        while !rdn.is_empty() {
            let mut attribute = rdn.read_sequence()?;
            let oid = attribute.read_oid()?;
            let tlv = attribute.read_tlv()?;
            let value = string_value(tlv.tag, tlv.value);
            let label = attribute_label(&oid);
            parts.push(format!("{label}={value}"));
        }
    }
    Ok(parts.join(", "))
}

fn string_value(tag: u8, value: &[u8]) -> String {
    if tag == 0x1E {
        let units: Vec<u16> = value
            .as_chunks::<2>()
            .0
            .iter()
            .map(|pair| u16::from_be_bytes(*pair))
            .collect();
        return String::from_utf16_lossy(&units).trim().to_string();
    }
    String::from_utf8_lossy(value).trim().to_string()
}

fn attribute_label(oid: &str) -> String {
    match oid {
        "2.5.4.3" => "CN",
        "2.5.4.6" => "C",
        "2.5.4.7" => "L",
        "2.5.4.8" => "ST",
        "2.5.4.10" => "O",
        "2.5.4.11" => "OU",
        "1.2.840.113549.1.9.1" => "emailAddress",
        _ => oid,
    }
    .to_string()
}

struct DerTime {
    text: String,
    timestamp: i64,
}

fn parse_time_value(reader: &mut DerReader<'_>) -> Result<DerTime, String> {
    let tlv = reader.read_tlv()?;
    parse_time(tlv.tag, tlv.value)
}

/// UTCTime（YYMMDDHHMMSSZ，<50 → 20xx）与 GeneralizedTime（YYYYMMDDHHMMSSZ）。
fn parse_time(tag: u8, value: &[u8]) -> Result<DerTime, String> {
    let raw = std::str::from_utf8(value).map_err(|_| "invalid ASN.1 time".to_string())?;
    let digits: Vec<u8> = raw.bytes().filter(u8::is_ascii_digit).collect();
    let year_len = match tag {
        0x17 => 2,
        0x18 => 4,
        _ => return Err(format!("unsupported time tag {tag:#04X}")),
    };
    if digits.len() < year_len + 8 {
        return Err("truncated ASN.1 time".into());
    }
    let year = number(&digits[..year_len]);
    let year = if year_len == 2 {
        if year < 50 { 2000 + year } else { 1900 + year }
    } else {
        year
    };
    let month = number(&digits[year_len..year_len + 2]);
    let day = number(&digits[year_len + 2..year_len + 4]);
    let hour = number(&digits[year_len + 4..year_len + 6]);
    let minute = number(&digits[year_len + 6..year_len + 8]);
    let second = if digits.len() >= year_len + 10 {
        number(&digits[year_len + 8..year_len + 10])
    } else {
        0
    };

    let year_i32 = i32::try_from(year).map_err(|_| "invalid year in certificate".to_string())?;
    let date = NaiveDate::from_ymd_opt(year_i32, month, day)
        .ok_or_else(|| "invalid date in certificate".to_string())?;
    let time = NaiveTime::from_hms_opt(hour, minute, second)
        .ok_or_else(|| "invalid time in certificate".to_string())?;
    let timestamp = date.and_time(time).and_utc().timestamp();
    Ok(DerTime {
        text: format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02}:{second:02} UTC"),
        timestamp,
    })
}

fn number(bytes: &[u8]) -> u32 {
    bytes
        .iter()
        .fold(0u32, |value, &byte| value * 10 + u32::from(byte) - 0x30)
}

fn parse_sans(explicit: &[u8]) -> Result<Vec<String>, String> {
    let mut extensions = DerReader::new(explicit).read_sequence()?;
    while !extensions.is_empty() {
        let mut extension = extensions.read_sequence()?;
        let oid = extension.read_oid()?;
        let mut value = None;
        while !extension.is_empty() {
            let tlv = extension.read_tlv()?;
            if tlv.tag == 0x04 {
                value = Some(tlv.value);
            }
        }
        if oid == "2.5.29.17" {
            let value = value.ok_or_else(|| "SAN extension is empty".to_string())?;
            return parse_general_names(value);
        }
    }
    Ok(Vec::new())
}

fn parse_general_names(value: &[u8]) -> Result<Vec<String>, String> {
    let mut names = DerReader::new(value).read_sequence()?;
    let mut out = Vec::new();
    while !names.is_empty() {
        let tlv = names.read_tlv()?;
        match tlv.tag {
            0x81 => out.push(format!(
                "email: {}",
                String::from_utf8_lossy(tlv.value).trim()
            )),
            0x82 => out.push(format!(
                "DNS: {}",
                String::from_utf8_lossy(tlv.value).trim()
            )),
            0x86 => out.push(format!(
                "URI: {}",
                String::from_utf8_lossy(tlv.value).trim()
            )),
            0x87 => out.push(format!("IP: {}", format_ip_address(tlv.value)?)),
            _ => {}
        }
    }
    Ok(out)
}

fn format_ip_address(bytes: &[u8]) -> Result<String, String> {
    match bytes.len() {
        4 => Ok(std::net::Ipv4Addr::new(bytes[0], bytes[1], bytes[2], bytes[3]).to_string()),
        16 => {
            let array = <[u8; 16]>::try_from(bytes)
                .map_err(|_| "invalid IPv6 address length".to_string())?;
            Ok(std::net::Ipv6Addr::from(array).to_string())
        }
        _ => Err(format!("unsupported IP address length {}", bytes.len())),
    }
}

fn describe_public_key(
    oid: &str,
    parameters: Option<Tlv<'_>>,
    key_bits: &[u8],
) -> Result<String, String> {
    match oid {
        "1.2.840.113549.1.1.1" => {
            let mut reader = DerReader::new(key_bits);
            let mut rsa = reader.read_sequence()?;
            let modulus = rsa.read_integer()?;
            let _exponent = rsa.read_integer()?;
            Ok(format!("RSA {} bits", bit_length(modulus)))
        }
        "1.2.840.10045.2.1" => {
            let curve = match parameters {
                Some(Tlv { tag: 0x06, value }) => decode_oid(value)?,
                _ => String::new(),
            };
            let (label, bits) = curve_info(&curve);
            if bits == 0 {
                Ok(format!("EC {label}"))
            } else {
                Ok(format!("EC {label} ({bits} bits)"))
            }
        }
        "1.3.101.112" => Ok("Ed25519 (253 bits)".into()),
        "1.3.101.113" => Ok("Ed448 (456 bits)".into()),
        _ => Ok(format!("{oid} ({} bytes)", key_bits.len())),
    }
}

fn curve_info(oid: &str) -> (String, usize) {
    match oid {
        "1.2.840.10045.3.1.7" => ("P-256 (secp256r1)".into(), 256),
        "1.3.132.0.34" => ("P-384 (secp384r1)".into(), 384),
        "1.3.132.0.35" => ("P-521 (secp521r1)".into(), 521),
        "1.3.132.0.10" => ("secp256k1".into(), 256),
        _ => (oid.to_string(), 0),
    }
}

fn signature_algorithm_name(oid: &str) -> String {
    let name = match oid {
        "1.2.840.113549.1.1.5" => "sha1WithRSAEncryption",
        "1.2.840.113549.1.1.10" => "rsassaPss",
        "1.2.840.113549.1.1.11" => "sha256WithRSAEncryption",
        "1.2.840.113549.1.1.12" => "sha384WithRSAEncryption",
        "1.2.840.113549.1.1.13" => "sha512WithRSAEncryption",
        "1.2.840.10045.4.3.2" => "ecdsa-with-SHA256",
        "1.2.840.10045.4.3.3" => "ecdsa-with-SHA384",
        "1.2.840.10045.4.3.4" => "ecdsa-with-SHA512",
        "1.3.101.112" => "Ed25519",
        "1.3.101.113" => "Ed448",
        _ => return oid.to_string(),
    };
    format!("{name} ({oid})")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex_plain(bytes: &[u8]) -> String {
        use std::fmt::Write as _;

        let mut out = String::with_capacity(bytes.len() * 2);
        for byte in bytes {
            let _ = write!(out, "{byte:02X}");
        }
        out
    }

    fn tlv(tag: u8, value: &[u8]) -> Vec<u8> {
        let mut out = vec![tag];
        let length = value.len();
        if length < 0x80 {
            out.push(u8::try_from(length).unwrap());
        } else {
            let bytes = length.to_be_bytes();
            let first = bytes.iter().position(|&byte| byte != 0).unwrap();
            out.push(0x80 | u8::try_from(bytes.len() - first).unwrap());
            out.extend_from_slice(&bytes[first..]);
        }
        out.extend_from_slice(value);
        out
    }

    fn constructed(tag: u8, children: &[Vec<u8>]) -> Vec<u8> {
        let mut body = Vec::new();
        for child in children {
            body.extend_from_slice(child);
        }
        tlv(tag, &body)
    }

    fn sequence(children: &[Vec<u8>]) -> Vec<u8> {
        constructed(0x30, children)
    }

    fn set(children: &[Vec<u8>]) -> Vec<u8> {
        constructed(0x31, children)
    }

    fn encode_base128(mut value: u64, out: &mut Vec<u8>) {
        let mut bytes = vec![u8::try_from(value & 0x7F).unwrap()];
        value >>= 7;
        while value > 0 {
            bytes.push(u8::try_from(value & 0x7F).unwrap() | 0x80);
            value >>= 7;
        }
        bytes.reverse();
        out.extend_from_slice(&bytes);
    }

    fn oid(arcs: &[u64]) -> Vec<u8> {
        let mut body = Vec::new();
        encode_base128(arcs[0] * 40 + arcs[1], &mut body);
        for &arc in &arcs[2..] {
            encode_base128(arc, &mut body);
        }
        tlv(0x06, &body)
    }

    fn integer(bytes: &[u8]) -> Vec<u8> {
        tlv(0x02, bytes)
    }

    fn utf8(value: &str) -> Vec<u8> {
        tlv(0x0C, value.as_bytes())
    }

    fn utc_time(value: &str) -> Vec<u8> {
        tlv(0x17, value.as_bytes())
    }

    fn octet_string(bytes: &[u8]) -> Vec<u8> {
        tlv(0x04, bytes)
    }

    fn bit_string(bytes: &[u8]) -> Vec<u8> {
        let mut body = vec![0];
        body.extend_from_slice(bytes);
        tlv(0x03, &body)
    }

    fn name(cn: &str) -> Vec<u8> {
        sequence(&[set(&[sequence(&[oid(&[2, 5, 4, 3]), utf8(cn)])])])
    }

    fn algorithm(oid_arcs: &[u64]) -> Vec<u8> {
        sequence(&[oid(oid_arcs), tlv(0x05, &[])])
    }

    fn minimal_certificate() -> Vec<u8> {
        let tbs = sequence(&[
            tlv(0xA0, &integer(&[2])),
            integer(&[0x01, 0x23]),
            algorithm(&[1, 2, 840, 113_549, 1, 1, 11]),
            name("Test CA"),
            sequence(&[utc_time("250101000000Z"), utc_time("350101000000Z")]),
            name("example.com"),
            sequence(&[
                algorithm(&[1, 2, 840, 113_549, 1, 1, 1]),
                bit_string(&sequence(&[
                    integer(&[0x00, 0x80]),
                    integer(&[0x01, 0x00, 0x01]),
                ])),
            ]),
            tlv(
                0xA3,
                &sequence(&[sequence(&[
                    oid(&[2, 5, 29, 17]),
                    octet_string(&sequence(&[tlv(0x82, b"example.com")])),
                ])]),
            ),
        ]);
        sequence(&[
            tbs,
            algorithm(&[1, 2, 840, 113_549, 1, 1, 11]),
            bit_string(&[0xAB, 0xCD]),
        ])
    }

    #[test]
    fn decodes_oid_arcs() {
        assert_eq!(decode_oid(&[0x55, 0x1D, 0x11]).unwrap(), "2.5.29.17");
        assert_eq!(
            decode_oid(&[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x0B]).unwrap(),
            "1.2.840.113549.1.1.11"
        );
        assert!(decode_oid(&[]).is_err());
    }

    #[test]
    fn parses_utc_and_generalized_time() {
        let utc = parse_time(0x17, b"491231235959Z").unwrap();
        assert_eq!(utc.text, "2049-12-31 23:59:59 UTC");

        let utc_1950 = parse_time(0x17, b"500101000000Z").unwrap();
        assert_eq!(utc_1950.text, "1950-01-01 00:00:00 UTC");

        let general = parse_time(0x18, b"20500101000000Z").unwrap();
        assert_eq!(general.text, "2050-01-01 00:00:00 UTC");

        assert!(parse_time(0x17, b"50010100Z").is_err());
    }

    #[test]
    fn strips_pem_armor_and_decodes_base64() {
        let der = minimal_certificate();
        let pem = wrap_pem("CERTIFICATE", &der);
        let parsed = decode_pem_or_der(&pem).unwrap();
        assert_eq!(parsed.label, "CERTIFICATE");
        assert_eq!(parsed.der, der);

        let spaced = pem.replace('\n', "\r\n  ");
        assert_eq!(decode_pem_or_der(&spaced).unwrap().der, der);

        assert_eq!(decode_pem_or_der(&hex_plain(&der)).unwrap().der, der);
    }

    #[test]
    fn parses_minimal_certificate_fields() {
        let der = minimal_certificate();
        let report = parse_certificate_input(&wrap_pem("CERTIFICATE", &der)).unwrap();
        assert_eq!(report.version, "v3");
        assert_eq!(report.serial, "291");
        assert_eq!(report.subject, "CN=example.com");
        assert_eq!(report.issuer, "CN=Test CA");
        assert_eq!(report.not_before, "2025-01-01 00:00:00 UTC");
        assert_eq!(report.not_after, "2035-01-01 00:00:00 UTC");
        assert_eq!(
            report.signature_algorithm,
            "sha256WithRSAEncryption (1.2.840.113549.1.1.11)"
        );
        assert_eq!(report.public_key, "RSA 8 bits");
        assert_eq!(report.sans, vec!["DNS: example.com".to_string()]);
        assert_eq!(report.pem, wrap_pem("CERTIFICATE", &der));
    }

    #[test]
    fn fingerprints_are_deterministic() {
        let der = minimal_certificate();
        let first = parse_certificate_input(&wrap_pem("CERTIFICATE", &der)).unwrap();
        let second = parse_certificate_input(&wrap_pem("CERTIFICATE", &der)).unwrap();
        assert_eq!(first.sha256, second.sha256);
        assert_eq!(first.sha1, second.sha1);
        assert_eq!(first.sha256.split(':').count(), 32);
        assert_eq!(first.sha1.split(':').count(), 20);
        assert_eq!(first.sha256, hex_colon(&Sha256::digest(&der)));
    }

    #[test]
    fn reports_malformed_input() {
        assert!(parse_certificate_input("").is_err());
        assert!(parse_certificate_input("not a certificate").is_err());
        assert!(parse_certificate_input("-----BEGIN CERTIFICATE-----\nAAAA\n").is_err());
    }

    #[test]
    fn parses_ip_san_entries() {
        let names = sequence(&[tlv(0x87, &[192, 168, 1, 1])]);
        assert_eq!(
            parse_general_names(&names).unwrap(),
            vec!["IP: 192.168.1.1"]
        );
    }
}
