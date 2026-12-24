//! 公钥解析（GPUI 视图）：本地解析 PEM / Base64 DER 公钥与私钥。
//!
//! 支持 SPKI 公钥、PKCS#8 私钥、传统 PKCS#1 RSA 私钥与 SEC1 EC 私钥。
//! Tauri 版经 `@peculiar/asn1-schema` 解析；GPUI 版内置最小 DER 读取器，
//! 私钥永不出本机。

// 视图分支用 `if let/else` 表达「错误 → 正常」两态更直观，
// `map_or_else` 会把两侧都强制闭包化。
#![allow(clippy::option_if_let_else)]


use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{InputEvent};
use gpui::component::{ActiveTheme, Sizable};
use gpui::{
    AnyElement, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};
use sha2::{Digest as _, Sha256};

use qraft_editor_gpui::CodeEditorState;
use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

const OID_RSA: &str = "1.2.840.113549.1.1.1";
const OID_EC: &str = "1.2.840.10045.2.1";
const OID_ED25519: &str = "1.3.101.112";
const OID_ED448: &str = "1.3.101.113";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum KeyKind {
    Public,
    Private,
}

impl KeyKind {
    const fn i18n_key(self) -> &'static str {
        match self {
            Self::Public => "tools.public_key_decoder.kind_public",
            Self::Private => "tools.public_key_decoder.kind_private",
        }
    }
}

struct RsaInfo {
    modulus_hex: String,
    exponent: String,
}

struct EcInfo {
    curve: String,
    point_hex: String,
}

struct KeyReport {
    kind: KeyKind,
    algorithm: String,
    key_size: usize,
    oid: String,
    rsa: Option<RsaInfo>,
    ec: Option<EcInfo>,
    raw_hex: Option<String>,
    has_public: bool,
    fingerprint: String,
    data_size: usize,
    pem: String,
}

/// 公钥报告导出语料（对齐 Tauri `reportToText`）：键值文本，供标题栏复制。
fn report_to_text(report: &KeyReport) -> String {
    let kind = match report.kind {
        KeyKind::Public => "public",
        KeyKind::Private => "private",
    };
    let mut lines = vec![
        format!("Kind: {kind}"),
        format!("Algorithm: {}", report.algorithm),
        format!("Key Size: {} bits", report.key_size),
    ];
    if let Some(rsa) = report.rsa.as_ref() {
        lines.push(format!("Modulus (hex): {}", rsa.modulus_hex));
        lines.push(format!("Exponent: {}", rsa.exponent));
    }
    if let Some(ec) = report.ec.as_ref() {
        lines.push(format!("Curve: {}", ec.curve));
        if !ec.point_hex.is_empty() {
            lines.push(format!("Public Point (hex): {}", ec.point_hex));
        }
    }
    if let Some(raw) = report.raw_hex.as_ref() {
        lines.push(format!("Key (hex): {raw}"));
    }
    lines.push(format!("SHA-256 Fingerprint: {}", report.fingerprint));
    lines.push(format!("SPKI/PKCS#8 Size: {} bytes", report.data_size));
    lines.join("\n")
}

/// 公钥解析视图。
pub struct PublicKeyDecoderView {
    input: gpui::Entity<CodeEditorState>,
    report: Option<KeyReport>,
    error: Option<String>,
    _input_sub: Subscription,
}

impl PublicKeyDecoderView {
    /// 跨工具 handoff：写入待解析的 PEM 文本。
    pub fn set_handoff_text(
        &mut self,
        text: String,
        window: &mut Window,
        cx: &mut Context<ToolView>,
    ) {
        self.input
            .update(cx, |state, cx| state.set_value(text, window, cx));
        self.parse(cx);
    }

    pub fn new(_lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let input = cx.new(|cx| {
            CodeEditorState::new(window, cx).line_number(false).language("text").placeholder(
                "-----BEGIN PUBLIC KEY-----\n...\n-----END PUBLIC KEY-----",
            )
        });
        let input_sub =
            cx.subscribe(&input, |this: &mut ToolView, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.public_key_mut()
                {
                    view.parse(cx);
                }
            });
        Self {
            input,
            report: None,
            error: None,
            _input_sub: input_sub,
        }
    }

    /// 解析输入框中的公钥/私钥；空输入清空结果。
    fn parse(&mut self, cx: &mut Context<ToolView>) {
        let text = self.input.read(cx).value().to_string();
        if text.trim().is_empty() {
            self.report = None;
            self.error = None;
            cx.notify();
            return;
        }
        match parse_key_input(&text) {
            Ok(report) => {
                self.report = Some(report);
                self.error = None;
            }
            Err(detail) => {
                self.report = None;
                self.error = Some(format!(
                    "{}\n{detail}",
                    i18n::t(i18n::current(), "tools.public_key_decoder.error_parse_failed")
                ));
            }
        }
        cx.notify();
    }

    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let actions = Vec::new();

        let input_body = div()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(config::text_editor(&self.input, false, 2, cx))
            .into_any_element();
        let input_pane = config::text_pane(
            i18n::t(lang, "tools.public_key_decoder.title_input").to_string(),
            actions,
            input_body,
            cx,
        );

        let copy_report = config::header_action(
            "pk-copy-pem",
            i18n::t(lang, "chrome.copy"),
            Some("copy"),
            cx,
            cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.public_key_mut()
                    && let Some(report) = view.report.as_ref()
                {
                    crate::ui::toast_bus::copy(report_to_text(report), cx);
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
            config::empty_state(
                "key-round",
                i18n::t(lang, "tools.public_key_decoder.empty_hint"),
                cx,
            )
        };

        let output_pane = config::text_pane(
            i18n::t(lang, "tools.public_key_decoder.title_output").to_string(),
            vec![copy_report],
            output_body,
            cx,
        );

        let split = config::split_half(
            "public-key-decoder-split",
            crate::ui::tools::config::viewport_size(window).0,
            input_pane,
            output_pane,
            cx,
        );

        div()
            .id("public-key-decoder")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

/// 结果区：种类徽章 + 各字段分节。
#[allow(clippy::too_many_lines)] // 单一报告布局
fn report_body(report: &KeyReport, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let mut scroll = div()
        .id("public-key-output-scroll")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .gap(px(12.))
        .p(px(12.));

    scroll = scroll.child(
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .px(px(6.))
                    .py(px(2.))
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(theme.popover)
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.foreground)
                    .child(i18n::t(lang, report.kind.i18n_key())),
            )
            .child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(theme.muted_foreground)
                    .child(format!("{} · {} bits", report.algorithm, report.key_size)),
            ),
    );

    let mut basic_rows = vec![
        field_row(
            i18n::t(lang, "tools.public_key_decoder.label_algorithm"),
            &report.algorithm,
            false,
            None,
            lang,
            cx,
        ),
        field_row(
            i18n::t(lang, "tools.public_key_decoder.label_key_size"),
            &format!("{} bits", report.key_size),
            false,
            None,
            lang,
            cx,
        ),
        field_row(
            i18n::t(lang, "tools.public_key_decoder.label_oid"),
            &report.oid,
            true,
            None,
            lang,
            cx,
        ),
        field_row(
            i18n::t(lang, "tools.public_key_decoder.label_size"),
            &format!("{} bytes", report.data_size),
            false,
            None,
            lang,
            cx,
        ),
    ];
    if report.kind == KeyKind::Private {
        basic_rows.push(field_row(
            i18n::t(lang, "tools.public_key_decoder.label_has_pub"),
            i18n::t(
                lang,
                if report.has_public {
                    "tools.public_key_decoder.value_yes"
                } else {
                    "tools.public_key_decoder.value_no"
                },
            ),
            false,
            None,
            lang,
            cx,
        ));
    }
    scroll = scroll.child(section(
        i18n::t(lang, "tools.public_key_decoder.section_basic"),
        basic_rows,
        cx,
    ));

    if let Some(rsa) = report.rsa.as_ref() {
        scroll = scroll.child(section(
            i18n::t(lang, "tools.public_key_decoder.section_rsa"),
            vec![
                field_row(
                    i18n::t(lang, "tools.public_key_decoder.label_exponent"),
                    &rsa.exponent,
                    true,
                    Some("pk-copy-exponent"),
                    lang,
                    cx,
                ),
                field_row(
                    i18n::t(lang, "tools.public_key_decoder.label_modulus"),
                    &rsa.modulus_hex,
                    true,
                    Some("pk-copy-modulus"),
                    lang,
                    cx,
                ),
            ],
            cx,
        ));
    }

    if let Some(ec) = report.ec.as_ref() {
        let mut ec_rows = vec![field_row(
            i18n::t(lang, "tools.public_key_decoder.label_curve"),
            &ec.curve,
            false,
            None,
            lang,
            cx,
        )];
        if !ec.point_hex.is_empty() {
            ec_rows.push(field_row(
                i18n::t(lang, "tools.public_key_decoder.label_point"),
                &ec.point_hex,
                true,
                Some("pk-copy-point"),
                lang,
                cx,
            ));
        }
        scroll = scroll.child(section(
            i18n::t(lang, "tools.public_key_decoder.section_ec"),
            ec_rows,
            cx,
        ));
    }

    if let Some(raw) = report.raw_hex.as_ref() {
        scroll = scroll.child(section(
            i18n::t(lang, "tools.public_key_decoder.section_ed25519"),
            vec![field_row(
                i18n::t(lang, "tools.public_key_decoder.label_raw"),
                raw,
                true,
                Some("pk-copy-raw"),
                lang,
                cx,
            )],
            cx,
        ));
    }

    scroll = scroll.child(section(
        i18n::t(lang, "tools.public_key_decoder.section_fingerprint"),
        vec![fingerprint_row(
            "SHA-256",
            &report.fingerprint,
            "pk-copy-sha256",
            lang,
            cx,
        )],
        cx,
    ));

    scroll = scroll.child(field_row(
        "PEM",
        &report.pem,
        true,
        Some("pk-copy-pem"),
        lang,
        cx,
    ));

    scroll.into_any_element()
}

fn section(title: &str, rows: Vec<AnyElement>, cx: &gpui::App) -> AnyElement {
    let theme = cx.theme();
    let mut container = div().flex().flex_col().gap(px(2.)).child(
        div()
            .text_size(gpui::rems(12.0 / 15.0))
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(theme.foreground)
            .child(title.to_string()),
    );
    for row in rows {
        container = container.child(row);
    }
    container.into_any_element()
}

fn field_row(
    label: &str,
    value: &str,
    mono: bool,
    copy_id: Option<&'static str>,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let display = if copy_id.is_some() && mono {
        wrap_hex_for_display(value)
    } else {
        value.to_string()
    };
    let value_element = div()
        .flex_1()
        .min_w_0()
        .whitespace_normal()
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.foreground)
        .child(display);
    let value_element = if mono {
        value_element
            .font_family(theme.mono_font_family.clone())
            .text_size(gpui::rems(12.0 / 15.0))
    } else {
        value_element
    };
    let mut row = div()
        .flex()
        .items_start()
        .gap(px(12.))
        .py(px(2.))
        .child(
            div()
                .w(px(96.))
                .flex_shrink_0()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(label.to_string()),
        )
        .child(value_element);
    if let Some(id) = copy_id {
        let value = value.to_string();
        row = row.child(
            Button::new(id)
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(move |_this: &mut ToolView, _, _, cx| {
                    crate::ui::toast_bus::copy(value.clone(), cx);
                }))
                .into_any_element(),
        );
    }
    row.into_any_element()
}

/// 长十六进制展示：每 64 字符断行，避免单行溢出把复制按钮挤出可视区；复制仍用完整原值。
fn wrap_hex_for_display(value: &str) -> String {
    if value.len() <= 96 {
        return value.to_string();
    }
    let chars: Vec<char> = value.chars().collect();
    let mut out = String::with_capacity(value.len() + chars.len() / 64);
    for (index, chunk) in chars.chunks(64).enumerate() {
        if index > 0 {
            out.push('\n');
        }
        out.extend(chunk);
    }
    out
}

fn fingerprint_row(
    label: &str,
    value: &str,
    id: &'static str,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let value_element = div()
        .flex_1()
        .min_w_0()
        .text_size(gpui::rems(12.0 / 15.0))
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
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(label.to_string()),
        )
        .child(value_element)
        .child(
            Button::new(id)
                .small()
                .ghost()
                .label(i18n::t(lang, "chrome.copy"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.public_key_mut()
                        && let Some(report) = view.report.as_ref()
                    {
                        crate::ui::toast_bus::copy(report.fingerprint.clone(), cx);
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

    fn read_octet_string(&mut self) -> Result<&'a [u8], String> {
        self.read_expected(0x04)
    }
}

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

fn integer_decimal(bytes: &[u8]) -> String {
    let trimmed = trim_leading_zeros(bytes);
    num_bigint::BigUint::from_bytes_be(trimmed).to_str_radix(10)
}

fn trim_leading_zeros(bytes: &[u8]) -> &[u8] {
    match bytes.iter().position(|&byte| byte != 0) {
        Some(index) => &bytes[index..],
        None => &[],
    }
}

fn bit_length(bytes: &[u8]) -> usize {
    let trimmed = trim_leading_zeros(bytes);
    let Some(&first) = trimmed.first() else {
        return 0;
    };
    (trimmed.len() - 1) * 8 + 8 - usize::try_from(first.leading_zeros()).unwrap_or(0)
}

fn hex_plain(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02X}");
    }
    out
}

fn hex_lower(bytes: &[u8]) -> String {
    use std::fmt::Write as _;

    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        let _ = write!(out, "{byte:02x}");
    }
    out
}

// ---------------------------------------------------------------------------
// PEM / HEX 输入解码
// ---------------------------------------------------------------------------

struct PemInput {
    label: String,
    der: Vec<u8>,
}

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
// SPKI / PKCS#8 / PKCS#1 / SEC1
// ---------------------------------------------------------------------------

struct KeyDetails {
    label: &'static str,
    kind: KeyKind,
    algorithm: String,
    key_size: usize,
    oid: String,
    rsa: Option<RsaInfo>,
    ec: Option<EcInfo>,
    raw_hex: Option<String>,
    has_public: bool,
}

impl KeyDetails {
    fn new(oid: &str, algorithm: &str, key_size: usize) -> Self {
        Self {
            label: "PUBLIC KEY",
            kind: KeyKind::Public,
            algorithm: algorithm.to_string(),
            key_size,
            oid: oid.to_string(),
            rsa: None,
            ec: None,
            raw_hex: None,
            has_public: false,
        }
    }
}

fn parse_key_input(raw: &str) -> Result<KeyReport, String> {
    let input = decode_pem_or_der(raw)?;
    let details = match input.label.as_str() {
        "PUBLIC KEY" => parse_spki(&input.der)?,
        "PRIVATE KEY" => parse_pkcs8(&input.der)?,
        "RSA PRIVATE KEY" => parse_pkcs1(&input.der)?,
        "EC PRIVATE KEY" => parse_sec1(&input.der)?,
        _ => parse_any(&input.der)?,
    };
    let fingerprint = Sha256::digest(&input.der);
    Ok(KeyReport {
        kind: details.kind,
        algorithm: details.algorithm,
        key_size: details.key_size,
        oid: details.oid,
        rsa: details.rsa,
        ec: details.ec,
        raw_hex: details.raw_hex,
        has_public: details.has_public,
        fingerprint: hex_lower(fingerprint.as_slice()),
        data_size: input.der.len(),
        pem: wrap_pem(details.label, &input.der),
    })
}

fn parse_any(der: &[u8]) -> Result<KeyDetails, String> {
    parse_spki(der)
        .or_else(|_| parse_pkcs8(der))
        .or_else(|_| parse_pkcs1(der))
        .or_else(|_| parse_sec1(der))
        .map_err(|_| "unsupported key structure".to_string())
}

fn parse_spki(der: &[u8]) -> Result<KeyDetails, String> {
    let mut reader = DerReader::new(der);
    let mut spki = reader.read_sequence()?;
    let mut algorithm = spki.read_sequence()?;
    let oid = algorithm.read_oid()?;
    let parameters = if algorithm.is_empty() {
        None
    } else {
        Some(algorithm.read_tlv()?)
    };
    let key_bits = spki.read_bit_string()?;
    let mut details = describe_public_key(&oid, parameters, key_bits)?;
    details.kind = KeyKind::Public;
    details.label = "PUBLIC KEY";
    details.has_public = true;
    Ok(details)
}

fn describe_public_key(
    oid: &str,
    parameters: Option<Tlv<'_>>,
    key_bits: &[u8],
) -> Result<KeyDetails, String> {
    match oid {
        OID_RSA => {
            let mut reader = DerReader::new(key_bits);
            let mut rsa = reader.read_sequence()?;
            let modulus = rsa.read_integer()?;
            let exponent = rsa.read_integer()?;
            let mut details = KeyDetails::new(OID_RSA, "RSA", bit_length(modulus));
            details.rsa = Some(RsaInfo {
                modulus_hex: hex_plain(trim_leading_zeros(modulus)),
                exponent: integer_decimal(exponent),
            });
            Ok(details)
        }
        OID_EC => {
            let curve = match parameters {
                Some(Tlv { tag: 0x06, value }) => decode_oid(value)?,
                _ => String::new(),
            };
            let (curve_name, curve_bits) = curve_info(&curve);
            let point_bits = ((key_bits.len().saturating_sub(1)) / 2) * 8;
            let key_size = if curve_bits == 0 {
                point_bits
            } else {
                curve_bits
            };
            let mut details = KeyDetails::new(OID_EC, "EC", key_size);
            details.ec = Some(EcInfo {
                curve: curve_name,
                point_hex: hex_plain(key_bits),
            });
            Ok(details)
        }
        OID_ED25519 => {
            let mut details = KeyDetails::new(OID_ED25519, "Ed25519", 253);
            details.raw_hex = Some(hex_plain(key_bits));
            Ok(details)
        }
        OID_ED448 => {
            let mut details = KeyDetails::new(OID_ED448, "Ed448", 456);
            details.raw_hex = Some(hex_plain(key_bits));
            Ok(details)
        }
        _ => Err(format!("unsupported key algorithm OID: {oid}")),
    }
}

fn parse_pkcs8(der: &[u8]) -> Result<KeyDetails, String> {
    let mut reader = DerReader::new(der);
    let mut info = reader.read_sequence()?;
    let _version = info.read_integer()?;
    let mut algorithm = info.read_sequence()?;
    let oid = algorithm.read_oid()?;
    let parameters = if algorithm.is_empty() {
        None
    } else {
        Some(algorithm.read_tlv()?)
    };
    let inner = info.read_octet_string()?;
    let mut details = match oid.as_str() {
        OID_RSA => parse_pkcs1_body(inner)?,
        OID_EC => parse_sec1_body(inner, parameters)?,
        OID_ED25519 | OID_ED448 => {
            let (algorithm, key_size) = if oid == OID_ED25519 {
                ("Ed25519", 253)
            } else {
                ("Ed448", 456)
            };
            let raw = unwrap_octet_string(inner);
            let mut details = KeyDetails::new(&oid, algorithm, key_size);
            details.raw_hex = Some(hex_plain(raw));
            details
        }
        _ => return Err(format!("unsupported key algorithm OID: {oid}")),
    };
    details.kind = KeyKind::Private;
    details.label = "PRIVATE KEY";
    Ok(details)
}

fn parse_pkcs1(der: &[u8]) -> Result<KeyDetails, String> {
    let mut details = parse_pkcs1_body(der)?;
    details.kind = KeyKind::Private;
    details.label = "RSA PRIVATE KEY";
    Ok(details)
}

fn parse_pkcs1_body(bytes: &[u8]) -> Result<KeyDetails, String> {
    let mut reader = DerReader::new(bytes);
    let mut key = reader.read_sequence()?;
    let _version = key.read_integer()?;
    let modulus = key.read_integer()?;
    let exponent = key.read_integer()?;
    let mut details = KeyDetails::new(OID_RSA, "RSA", bit_length(modulus));
    details.kind = KeyKind::Private;
    details.has_public = true;
    details.rsa = Some(RsaInfo {
        modulus_hex: hex_plain(trim_leading_zeros(modulus)),
        exponent: integer_decimal(exponent),
    });
    Ok(details)
}

fn parse_sec1(der: &[u8]) -> Result<KeyDetails, String> {
    let mut details = parse_sec1_body(der, None)?;
    details.kind = KeyKind::Private;
    details.label = "EC PRIVATE KEY";
    Ok(details)
}

fn parse_sec1_body(bytes: &[u8], parameters: Option<Tlv<'_>>) -> Result<KeyDetails, String> {
    let mut reader = DerReader::new(bytes);
    let mut key = reader.read_sequence()?;
    let _version = key.read_integer()?;
    let scalar = key.read_octet_string()?;
    let mut curve_oid = match parameters {
        Some(Tlv { tag: 0x06, value }) => decode_oid(value).ok(),
        _ => None,
    };
    let mut point_hex = String::new();
    while !key.is_empty() {
        let tlv = key.read_tlv()?;
        match tlv.tag {
            0xA0 => {
                let mut inner = DerReader::new(tlv.value);
                curve_oid = Some(inner.read_oid()?);
            }
            0xA1 => {
                let mut inner = DerReader::new(tlv.value);
                point_hex = hex_plain(inner.read_bit_string()?);
            }
            _ => {}
        }
    }
    let curve = curve_oid.unwrap_or_default();
    let (curve_name, curve_bits) = curve_info(&curve);
    let key_size = if curve_bits == 0 {
        scalar.len() * 8
    } else {
        curve_bits
    };
    let mut details = KeyDetails::new(OID_EC, "EC", key_size);
    details.kind = KeyKind::Private;
    details.has_public = !point_hex.is_empty();
    details.ec = Some(EcInfo {
        curve: curve_name,
        point_hex,
    });
    Ok(details)
}

fn unwrap_octet_string(bytes: &[u8]) -> &[u8] {
    if bytes.first() == Some(&0x04) {
        let mut reader = DerReader::new(bytes);
        if let Ok(value) = reader.read_octet_string() {
            return value;
        }
    }
    bytes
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

#[cfg(test)]
mod tests {
    use super::*;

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

    fn octet_string(bytes: &[u8]) -> Vec<u8> {
        tlv(0x04, bytes)
    }

    fn bit_string(bytes: &[u8]) -> Vec<u8> {
        let mut body = vec![0];
        body.extend_from_slice(bytes);
        tlv(0x03, &body)
    }

    fn rsa_spki(modulus: &[u8], exponent: &[u8]) -> Vec<u8> {
        sequence(&[
            sequence(&[oid(&[1, 2, 840, 113_549, 1, 1, 1]), tlv(0x05, &[])]),
            bit_string(&sequence(&[integer(modulus), integer(exponent)])),
        ])
    }

    #[test]
    fn parses_rsa_spki() {
        let der = rsa_spki(&[0x00, 0xC0, 0xFF, 0xEE], &[0x01, 0x00, 0x01]);
        let report = parse_key_input(&wrap_pem("PUBLIC KEY", &der)).unwrap();
        assert_eq!(report.kind, KeyKind::Public);
        assert_eq!(report.algorithm, "RSA");
        assert_eq!(report.key_size, 24);
        assert_eq!(report.oid, OID_RSA);
        let rsa = report.rsa.as_ref().unwrap();
        assert_eq!(rsa.modulus_hex, "C0FFEE");
        assert_eq!(rsa.exponent, "65537");
        assert_eq!(report.pem, wrap_pem("PUBLIC KEY", &der));
        assert_eq!(report.fingerprint.len(), 64);
        assert!(report.fingerprint.chars().all(|ch| ch.is_ascii_hexdigit()));
    }

    #[test]
    fn exports_report_text() {
        let der = rsa_spki(&[0x00, 0xC0, 0xFF, 0xEE], &[0x01, 0x00, 0x01]);
        let report = parse_key_input(&wrap_pem("PUBLIC KEY", &der)).unwrap();
        let text = report_to_text(&report);

        assert!(text.starts_with("Kind: public\nAlgorithm: RSA\nKey Size: 24 bits"));
        assert!(text.contains("Modulus (hex): C0FFEE"));
        assert!(text.contains("Exponent: 65537"));
        assert!(text.contains("SHA-256 Fingerprint: "));
        assert!(text.ends_with(&format!("SPKI/PKCS#8 Size: {} bytes", der.len())));
    }

    #[test]
    fn parses_ed25519_spki() {
        let raw = [7u8; 32];
        let der = sequence(&[sequence(&[oid(&[1, 3, 101, 112])]), bit_string(&raw)]);
        let report = parse_key_input(&wrap_pem("PUBLIC KEY", &der)).unwrap();
        assert_eq!(report.kind, KeyKind::Public);
        assert_eq!(report.algorithm, "Ed25519");
        assert_eq!(report.key_size, 253);
        let expected = hex_plain(&raw);
        assert_eq!(report.raw_hex.as_deref(), Some(expected.as_str()));
    }

    #[test]
    fn parses_ec_spki() {
        let point = [0x04u8; 65];
        let der = sequence(&[
            sequence(&[
                oid(&[1, 2, 840, 10045, 2, 1]),
                oid(&[1, 2, 840, 10045, 3, 1, 7]),
            ]),
            bit_string(&point),
        ]);
        let report = parse_key_input(&wrap_pem("PUBLIC KEY", &der)).unwrap();
        assert_eq!(report.algorithm, "EC");
        assert_eq!(report.key_size, 256);
        let ec = report.ec.as_ref().unwrap();
        assert_eq!(ec.curve, "P-256 (secp256r1)");
        assert_eq!(ec.point_hex.len(), 130);
    }

    #[test]
    fn unwraps_pkcs8_rsa_private_key() {
        let pkcs1 = sequence(&[
            integer(&[0]),
            integer(&[0x00, 0xC0, 0xFF, 0xEE]),
            integer(&[0x01, 0x00, 0x01]),
            integer(&[1]),
            integer(&[1]),
            integer(&[1]),
            integer(&[1]),
            integer(&[1]),
            integer(&[1]),
        ]);
        let der = sequence(&[
            integer(&[0]),
            sequence(&[oid(&[1, 2, 840, 113_549, 1, 1, 1]), tlv(0x05, &[])]),
            octet_string(&pkcs1),
        ]);
        let report = parse_key_input(&wrap_pem("PRIVATE KEY", &der)).unwrap();
        assert_eq!(report.kind, KeyKind::Private);
        assert_eq!(report.algorithm, "RSA");
        assert_eq!(report.key_size, 24);
        let rsa = report.rsa.as_ref().unwrap();
        assert_eq!(rsa.modulus_hex, "C0FFEE");
        assert_eq!(rsa.exponent, "65537");
        assert!(report.has_public);
        assert_eq!(report.data_size, der.len());
    }

    #[test]
    fn unwraps_pkcs8_ed25519_private_key() {
        let raw = [9u8; 32];
        let der = sequence(&[
            integer(&[0]),
            sequence(&[oid(&[1, 3, 101, 112])]),
            octet_string(&octet_string(&raw)),
        ]);
        let report = parse_key_input(&wrap_pem("PRIVATE KEY", &der)).unwrap();
        assert_eq!(report.kind, KeyKind::Private);
        assert_eq!(report.algorithm, "Ed25519");
        let expected = hex_plain(&raw);
        assert_eq!(report.raw_hex.as_deref(), Some(expected.as_str()));
        assert!(!report.has_public);
    }

    #[test]
    fn accepts_hex_and_base64_der() {
        let der = rsa_spki(&[0x00, 0xC0, 0xFF, 0xEE], &[0x01, 0x00, 0x01]);
        let from_hex = parse_key_input(&hex_plain(&der)).unwrap();
        assert_eq!(from_hex.algorithm, "RSA");
        let base64 = BASE64_STANDARD.encode(&der);
        let from_base64 = parse_key_input(&base64).unwrap();
        assert_eq!(from_base64.algorithm, "RSA");
        assert_eq!(from_base64.fingerprint, from_hex.fingerprint);
    }

    #[test]
    fn wraps_long_hex_values_without_truncating() {
        let value = "AB".repeat(80);
        let wrapped = wrap_hex_for_display(&value);
        assert_eq!(wrapped.replace('\n', ""), value);
        assert_eq!(wrapped.lines().count(), 3);
        assert!(wrapped.lines().all(|line| line.chars().count() <= 64));
        assert_eq!(wrap_hex_for_display("AB"), "AB");
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse_key_input("").is_err());
        assert!(parse_key_input("not a key").is_err());
        assert!(
            parse_key_input("-----BEGIN PUBLIC KEY-----\nAAAA\n-----END PUBLIC KEY-----\n")
                .is_err()
        );
    }
}
