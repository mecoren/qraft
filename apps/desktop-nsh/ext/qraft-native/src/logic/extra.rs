//! nsh 工具补充纯逻辑：OTP、证书/密钥最小解析、文本差异、重复行、图片与二维码。
//!
//! 其余通用算法复用 `apps/desktop-gpui/src/logic` 与 Rune `text_ops` 单一源；
//! 这里只安放 GPUI 视图里内联、无法直接以 `#[path]` 复用的纯函数。

use std::fmt::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use hmac::{Hmac, Mac};
use image::{DynamicImage, GenericImageView, ImageFormat, Rgba};
use sha1::Sha1;
use sha2::{Digest, Sha256};

/* ------------------------------- OTP ------------------------------- */

pub fn base32_decode(input: &str) -> Result<Vec<u8>, String> {
    let mut buffer: u64 = 0;
    let mut bits = 0_u32;
    let mut out = Vec::new();
    for ch in input
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '=' && *ch != '-')
    {
        let value = match ch.to_ascii_uppercase() {
            'A'..='Z' => ch.to_ascii_uppercase() as u8 - b'A',
            '2'..='7' => ch.to_ascii_uppercase() as u8 - b'2' + 26,
            _ => return Err(format!("invalid Base32 character: {ch}")),
        };
        buffer = (buffer << 5) | u64::from(value);
        bits += 5;
        if bits >= 8 {
            bits -= 8;
            out.push(((buffer >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

/// RFC 4226 HOTP（HMAC-SHA1 动态截断）。
pub fn hotp(secret: &[u8], counter: u64, digits: usize) -> String {
    let digits = digits.clamp(6, 8);
    let Ok(mut mac) = <Hmac<Sha1> as Mac>::new_from_slice(secret) else {
        return String::new();
    };
    mac.update(&counter.to_be_bytes());
    let hash = mac.finalize().into_bytes();
    let offset = usize::from(hash[19] & 0x0f);
    let binary = (u32::from(hash[offset] & 0x7f) << 24)
        | (u32::from(hash[offset + 1]) << 16)
        | (u32::from(hash[offset + 2]) << 8)
        | u32::from(hash[offset + 3]);
    let modulo = 10_u32.pow(digits as u32);
    format!("{:0width$}", binary % modulo, width = digits)
}

/// RFC 6238 TOTP。
pub fn totp(secret: &[u8], unix_secs: u64, period: u64, digits: usize) -> String {
    hotp(secret, unix_secs / period.max(1), digits)
}

pub fn unix_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| duration.as_secs())
}

pub fn otp_generate(
    mode: &str,
    secret: &str,
    digits: usize,
    period: u64,
    counter: u64,
) -> Result<String, String> {
    let key = base32_decode(secret)?;
    if key.is_empty() {
        return Err("secret is empty".to_owned());
    }
    let code = if mode == "hotp" {
        hotp(&key, counter, digits)
    } else {
        totp(&key, unix_seconds(), period, digits)
    };
    if mode == "hotp" {
        return Ok(format!("{code}\nCounter: {counter}"));
    }
    let remaining = period.max(1) - (unix_seconds() % period.max(1));
    Ok(format!(
        "{code}\nPeriod: {period}s · Remaining: {remaining}s"
    ))
}

/* ------------------------------- 证书 / 密钥 ------------------------------- */

fn decode_pem_or_der(raw: &str) -> Result<(String, Vec<u8>), String> {
    let trimmed = raw.trim();
    if let Some((header, body)) = trimmed
        .split_once("-----BEGIN ")
        .and_then(|(_, rest)| rest.split_once("-----"))
    {
        let label = header.trim().to_owned();
        let rest = body
            .split_once("-----END ")
            .map_or(body, |(content, _)| content);
        let b64: String = rest.chars().filter(|ch| !ch.is_whitespace()).collect();
        let der = BASE64
            .decode(b64.as_bytes())
            .map_err(|error| format!("PEM Base64 decode failed: {error}"))?;
        return Ok((label, der));
    }
    let compact: String = trimmed
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != ':')
        .collect();
    if compact.len() >= 2
        && compact.len().is_multiple_of(2)
        && compact.chars().all(|ch| ch.is_ascii_hexdigit())
    {
        let bytes = (0..compact.len())
            .step_by(2)
            .map(|index| u8::from_str_radix(&compact[index..index + 2], 16))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())?;
        return Ok(("DER".to_owned(), bytes));
    }
    let der = BASE64
        .decode(compact.as_bytes())
        .map_err(|error| format!("Base64/Hex decode failed: {error}"))?;
    Ok(("DER".to_owned(), der))
}

fn tlv(bytes: &[u8], cursor: &mut usize) -> Result<(u8, usize, usize), String> {
    let start = *cursor;
    if start >= bytes.len() {
        return Err("unexpected end of DER".to_owned());
    }
    let tag = bytes[start];
    *cursor += 1;
    if *cursor >= bytes.len() {
        return Err("unexpected end of DER length".to_owned());
    }
    let first = bytes[*cursor];
    *cursor += 1;
    let len = if first & 0x80 == 0 {
        usize::from(first)
    } else {
        let count = usize::from(first & 0x7f);
        if count == 0 || count > 4 || *cursor + count > bytes.len() {
            return Err("invalid DER length".to_owned());
        }
        let mut value = 0_usize;
        for _ in 0..count {
            value = (value << 8) | usize::from(bytes[*cursor]);
            *cursor += 1;
        }
        value
    };
    let value_start = *cursor;
    let value_end = value_start
        .checked_add(len)
        .filter(|end| *end <= bytes.len())
        .ok_or_else(|| "truncated DER value".to_owned())?;
    *cursor = value_end;
    Ok((tag, value_start, value_end))
}

fn der_oid(bytes: &[u8]) -> String {
    if bytes.is_empty() {
        return String::new();
    }
    let mut out = Vec::new();
    let first = u32::from(bytes[0]);
    out.push((first / 40).to_string());
    out.push((first % 40).to_string());
    let mut value = 0_u32;
    for byte in &bytes[1..] {
        value = (value << 7) | u32::from(byte & 0x7f);
        if byte & 0x80 == 0 {
            out.push(value.to_string());
            value = 0;
        }
    }
    out.join(".")
}

fn der_string(tag: u8, bytes: &[u8]) -> String {
    if tag == 0x1e {
        let mut units = Vec::new();
        for chunk in bytes.chunks_exact(2) {
            units.push(u16::from_be_bytes([chunk[0], chunk[1]]));
        }
        return String::from_utf16_lossy(&units);
    }
    String::from_utf8_lossy(bytes).into_owned()
}

fn der_time(tag: u8, bytes: &[u8]) -> String {
    let raw = String::from_utf8_lossy(bytes);
    if tag == 0x17 && raw.len() >= 12 {
        let yy: u32 = raw[0..2].parse().unwrap_or(0);
        let year = if yy >= 50 { 1900 + yy } else { 2000 + yy };
        return format!(
            "{year:04}-{}-{} {}:{}:{} UTC",
            &raw[2..4],
            &raw[4..6],
            &raw[6..8],
            &raw[8..10],
            &raw[10..12]
        );
    }
    if raw.len() >= 14 {
        return format!(
            "{}-{}-{} {}:{}:{} UTC",
            &raw[0..4],
            &raw[4..6],
            &raw[6..8],
            &raw[8..10],
            &raw[10..12],
            &raw[12..14]
        );
    }
    raw.into_owned()
}

fn hex_colon(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<Vec<_>>()
        .join(":")
}

fn hex_plain(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// X.509 证书最小解码：版本 / 序列号 / 颁发者 / 主体 / 有效期 / 公钥算法 /
/// 指纹；不做签名校验（与 GPUI 版同口径）。
pub fn decode_certificate(raw: &str) -> Result<String, String> {
    let (label, der) = decode_pem_or_der(raw)?;
    let mut cursor = 0_usize;
    let (tag, start, end) = tlv(&der, &mut cursor)?;
    if tag != 0x30 {
        return Err("certificate is not a DER SEQUENCE".to_owned());
    }
    let inner = start;
    let (tbs_tag, tbs_start, tbs_end_candidate) = {
        let mut c = inner;
        tlv(&der[..end], &mut c)?
    };
    let tbs_end = tbs_end_candidate;
    if tbs_tag != 0x30 {
        return Err("certificate tbsCertificate is not a SEQUENCE".to_owned());
    }
    let mut c = tbs_start;
    let mut version = "v1".to_owned();
    let mut serial_hex = String::new();
    let mut issuer = String::new();
    let mut subject = String::new();
    let mut not_before = String::new();
    let mut not_after = String::new();
    let mut sig_alg = String::new();
    let mut pub_alg = String::new();

    // 可选 [0] EXPLICIT version
    let peek = der.get(c).copied().unwrap_or(0);
    if peek == 0xa0 {
        let mut vc = c;
        let (_, vs, ve) = tlv(&der[..tbs_end], &mut vc)?;
        let mut v2 = vs;
        let (_, is, ie) = tlv(&der[..ve], &mut v2)?;
        let num = der[is..ie].last().copied().unwrap_or(0);
        version = format!("v{}", u32::from(num) + 1);
        c = vc;
    }
    // serial
    if let Ok((tag, s, e)) = tlv(&der[..tbs_end], &mut c) {
        if tag == 0x02 {
            serial_hex = hex_plain(&der[s..e]);
        } else {
            c = s;
        }
    }
    // signature algorithm
    if let Ok((0x30, s, e)) = tlv(&der[..tbs_end], &mut c) {
        let mut ac = s;
        if let Ok((0x06, os, oe)) = tlv(&der[..e], &mut ac) {
            sig_alg = der_oid(&der[os..oe]);
        }
        c = e;
    }
    // issuer
    if let Ok((0x30, s, e)) = tlv(&der[..tbs_end], &mut c) {
        issuer = name_from_der(&der[s..e]);
        c = e;
    }
    // validity
    if let Ok((0x30, s, e)) = tlv(&der[..tbs_end], &mut c) {
        let mut vc = s;
        if let Ok((t, vs, ve)) = tlv(&der[..e], &mut vc) {
            not_before = der_time(t, &der[vs..ve]);
        }
        if let Ok((t, vs, ve)) = tlv(&der[..e], &mut vc) {
            not_after = der_time(t, &der[vs..ve]);
        }
        c = e;
    }
    // subject
    if let Ok((0x30, s, e)) = tlv(&der[..tbs_end], &mut c) {
        subject = name_from_der(&der[s..e]);
        c = e;
    }
    // subjectPublicKeyInfo
    if let Ok((0x30, s, e)) = tlv(&der[..tbs_end], &mut c) {
        let mut pc = s;
        if let Ok((0x30, as_, ae)) = tlv(&der[..e], &mut pc) {
            let mut oc = as_;
            if let Ok((0x06, os, oe)) = tlv(&der[..ae], &mut oc) {
                pub_alg = der_oid(&der[os..oe]);
            }
        }
        c = e;
    }
    let extensions = parse_certificate_extensions(&der, tbs_end, c);
    let _ = (tbs_end_candidate, inner);

    let sha256 = Sha256::digest(&der);
    let sha1 = Sha1::digest(&der);
    let mut out = String::new();
    let _ = writeln!(out, "Format: PEM ({label}) / DER {} bytes", der.len());
    let _ = writeln!(out, "Version: {version}");
    let _ = writeln!(out, "Serial: {serial_hex}");
    let _ = writeln!(out, "Signature Algorithm OID: {sig_alg}");
    let _ = writeln!(out, "Public Key Algorithm OID: {pub_alg}");
    let _ = writeln!(out, "Subject: {subject}");
    let _ = writeln!(out, "Issuer: {issuer}");
    let _ = writeln!(out, "Not Before: {not_before}");
    let _ = writeln!(out, "Not After: {not_after}");
    let _ = writeln!(out, "Self Signed: {}", subject == issuer);
    let _ = writeln!(out, "SHA-1: {}", hex_colon(&sha1));
    let _ = writeln!(out, "SHA-256: {}", hex_colon(&sha256));
    let _ = writeln!(out, "Extensions: {}", extensions.len());
    for line in &extensions {
        let _ = writeln!(out, "Extension: {line}");
    }
    let mut asn1 = Vec::new();
    dump_asn1(&der, 0, der.len(), 0, &mut asn1);
    let _ = writeln!(out, "ASN.1 Dump:");
    for line in asn1.iter().take(240) {
        let _ = writeln!(out, "  {line}");
    }
    Ok(out)
}

fn name_from_der(bytes: &[u8]) -> String {
    let mut cursor = 0_usize;
    let mut parts = Vec::new();
    while cursor < bytes.len() {
        let Ok((0x31, set_start, set_end)) = tlv(bytes, &mut cursor) else {
            break;
        };
        let mut sc = set_start;
        while sc < set_end {
            let Ok((0x30, seq_start, seq_end)) = tlv(&bytes[..set_end], &mut sc) else {
                break;
            };
            let mut ic = seq_start;
            let Ok((0x06, os, oe)) = tlv(&bytes[..seq_end], &mut ic) else {
                continue;
            };
            let oid = der_oid(&bytes[os..oe]);
            let label = match oid.as_str() {
                "2.5.4.3" => "CN",
                "2.5.4.6" => "C",
                "2.5.4.7" => "L",
                "2.5.4.8" => "ST",
                "2.5.4.10" => "O",
                "2.5.4.11" => "OU",
                _ => oid.as_str(),
            };
            if let Ok((tag, vs, ve)) = tlv(&bytes[..seq_end], &mut ic) {
                let value = der_string(tag, &bytes[vs..ve]);
                parts.push(format!("{label}={value}"));
            }
        }
    }
    parts.join(", ")
}

/* ------------------------------- 证书扩展 / ASN.1 ------------------------------- */

fn first_tlv(bytes: &[u8]) -> Result<(u8, usize, usize), String> {
    let mut cursor = 0_usize;
    tlv(bytes, &mut cursor)
}

fn parse_certificate_extensions(der: &[u8], tbs_end: usize, mut cursor: usize) -> Vec<String> {
    let mut lines = Vec::new();
    while cursor < tbs_end {
        let Ok((tag, s, e)) = tlv(&der[..tbs_end], &mut cursor) else {
            break;
        };
        if tag != 0xa3 {
            continue;
        }
        let mut ec = s;
        let Ok((0x30, seq_s, seq_e)) = tlv(&der[..e], &mut ec) else {
            continue;
        };
        let mut xc = seq_s;
        while xc < seq_e {
            let Ok((0x30, xs, xe)) = tlv(&der[..seq_e], &mut xc) else {
                break;
            };
            let mut ic = xs;
            let Ok((0x06, os, oe)) = tlv(&der[..xe], &mut ic) else {
                continue;
            };
            let oid = der_oid(&der[os..oe]);
            let mut critical = false;
            let mut value: Vec<u8> = Vec::new();
            while ic < xe {
                match tlv(&der[..xe], &mut ic) {
                    Ok((0x01, bs, be)) => {
                        critical = der[bs..be].first().copied().unwrap_or(0) != 0;
                    }
                    Ok((0x04, vs, ve)) => value = der[vs..ve].to_vec(),
                    _ => {}
                }
            }
            let name = extension_name(&oid);
            let summary = extension_summary(&oid, &value);
            let crit = if critical { " critical" } else { "" };
            if summary.is_empty() {
                lines.push(format!("{name} ({oid}){crit}"));
            } else {
                lines.push(format!("{name} ({oid}){crit} — {summary}"));
            }
        }
    }
    lines
}

fn extension_name(oid: &str) -> &'static str {
    match oid {
        "2.5.29.14" => "subjectKeyIdentifier",
        "2.5.29.15" => "keyUsage",
        "2.5.29.17" => "subjectAltName",
        "2.5.29.18" => "issuerAltName",
        "2.5.29.19" => "basicConstraints",
        "2.5.29.31" => "cRLDistributionPoints",
        "2.5.29.32" => "certificatePolicies",
        "2.5.29.35" => "authorityKeyIdentifier",
        "2.5.29.37" => "extKeyUsage",
        _ => "extension",
    }
}

fn extension_summary(oid: &str, value: &[u8]) -> String {
    match oid {
        "2.5.29.19" => basic_constraints_summary(value),
        "2.5.29.15" => key_usage_summary(value),
        "2.5.29.37" => ext_key_usage_summary(value),
        "2.5.29.17" | "2.5.29.18" => general_names_summary(value),
        "2.5.29.14" => match first_tlv(value) {
            Ok((0x04, s, e)) => hex_colon(&value[s..e]),
            _ => String::new(),
        },
        "2.5.29.35" => {
            let Ok((0x30, s, e)) = first_tlv(value) else {
                return String::new();
            };
            let mut c = s;
            while c < e {
                match tlv(&value[..e], &mut c) {
                    Ok((0x80, ks, ke)) => return hex_colon(&value[ks..ke]),
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
            String::new()
        }
        "2.5.29.32" => policy_oids_summary(value),
        "2.5.29.31" => uri_summary(value),
        _ => String::new(),
    }
}

fn basic_constraints_summary(value: &[u8]) -> String {
    let Ok((0x30, s, e)) = first_tlv(value) else {
        return String::new();
    };
    let mut c = s;
    let mut ca = false;
    let mut path_len: Option<u64> = None;
    while c < e {
        match tlv(&value[..e], &mut c) {
            Ok((0x01, bs, be)) => {
                ca = value[bs..be].first().copied().unwrap_or(0) != 0;
            }
            Ok((0x02, is, ie)) => path_len = integer_value(&value[is..ie]),
            Ok(_) => {}
            Err(_) => break,
        }
    }
    let mut out = format!("CA={}", if ca { "TRUE" } else { "FALSE" });
    if let Some(len) = path_len {
        let _ = write!(out, ", pathLen={len}");
    }
    out
}

fn key_usage_summary(value: &[u8]) -> String {
    let Ok((0x03, s, e)) = first_tlv(value) else {
        return String::new();
    };
    let Some(bits) = value[s..e].get(1..) else {
        return String::new();
    };
    const NAMES: [&str; 9] = [
        "digitalSignature",
        "nonRepudiation",
        "keyEncipherment",
        "dataEncipherment",
        "keyAgreement",
        "keyCertSign",
        "cRLSign",
        "encipherOnly",
        "decipherOnly",
    ];
    let mut out = Vec::new();
    for (bit, name) in NAMES.iter().enumerate() {
        let byte = bits.get(bit / 8).copied().unwrap_or(0);
        if byte & (0x80 >> (bit % 8)) != 0 {
            out.push(*name);
        }
    }
    out.join(", ")
}

fn ext_key_usage_summary(value: &[u8]) -> String {
    let Ok((0x30, s, e)) = first_tlv(value) else {
        return String::new();
    };
    let mut c = s;
    let mut parts = Vec::new();
    while c < e {
        let Ok((0x06, os, oe)) = tlv(&value[..e], &mut c) else {
            break;
        };
        let oid = der_oid(&value[os..oe]);
        let name = match oid.as_str() {
            "1.3.6.1.5.5.7.3.1" => "serverAuth",
            "1.3.6.1.5.5.7.3.2" => "clientAuth",
            "1.3.6.1.5.5.7.3.3" => "codeSigning",
            "1.3.6.1.5.5.7.3.4" => "emailProtection",
            "1.3.6.1.5.5.7.3.8" => "timeStamping",
            "1.3.6.1.5.5.7.3.9" => "OCSPSigning",
            _ => oid.as_str(),
        };
        parts.push(format!("{name} ({oid})"));
    }
    parts.join(", ")
}

fn general_names_summary(value: &[u8]) -> String {
    let Ok((0x30, s, e)) = first_tlv(value) else {
        return String::new();
    };
    let mut c = s;
    let mut parts = Vec::new();
    while c < e {
        match tlv(&value[..e], &mut c) {
            Ok((tag @ (0x81 | 0x82 | 0x86), gs, ge)) => {
                let _ = tag;
                parts.push(String::from_utf8_lossy(&value[gs..ge]).into_owned());
            }
            Ok((0x87, gs, ge)) => parts.push(ip_string(&value[gs..ge])),
            Ok((tag, gs, ge)) => {
                parts.push(format!(
                    "[0x{tag:02x}] {}",
                    truncated_hex(&value[gs..ge], 16)
                ));
            }
            Err(_) => break,
        }
    }
    parts.join(", ")
}

fn ip_string(bytes: &[u8]) -> String {
    match bytes.len() {
        4 => format!("{}.{}.{}.{}", bytes[0], bytes[1], bytes[2], bytes[3]),
        16 => bytes
            .chunks(2)
            .map(|chunk| format!("{:x}{:02x}", chunk[0], chunk[1]))
            .collect::<Vec<_>>()
            .join(":"),
        _ => hex_colon(bytes),
    }
}

fn policy_oids_summary(value: &[u8]) -> String {
    let Ok((0x30, s, e)) = first_tlv(value) else {
        return String::new();
    };
    let mut c = s;
    let mut parts = Vec::new();
    while c < e {
        let Ok((0x30, ps, pe)) = tlv(&value[..e], &mut c) else {
            break;
        };
        if let Ok((0x06, os, oe)) = first_tlv(&value[ps..pe]) {
            parts.push(der_oid(&value[os..oe]));
        }
    }
    parts.join(", ")
}

fn collect_uris(bytes: &[u8], out: &mut Vec<String>) {
    let mut c = 0_usize;
    while c < bytes.len() {
        let Ok((tag, s, e)) = tlv(bytes, &mut c) else {
            break;
        };
        if tag == 0x86 {
            out.push(String::from_utf8_lossy(&bytes[s..e]).into_owned());
        } else if tag & 0x20 != 0 {
            collect_uris(&bytes[s..e], out);
        }
    }
}

fn uri_summary(value: &[u8]) -> String {
    let mut uris = Vec::new();
    collect_uris(value, &mut uris);
    uris.join(", ")
}

fn asn1_tag_name(tag: u8) -> String {
    match tag {
        0x30 => "SEQUENCE".into(),
        0x31 => "SET".into(),
        0x01 => "BOOLEAN".into(),
        0x02 => "INTEGER".into(),
        0x03 => "BIT STRING".into(),
        0x04 => "OCTET STRING".into(),
        0x05 => "NULL".into(),
        0x06 => "OBJECT IDENTIFIER".into(),
        0x0c => "UTF8String".into(),
        0x13 => "PrintableString".into(),
        0x14 => "T61String".into(),
        0x16 => "IA5String".into(),
        0x17 => "UTCTime".into(),
        0x18 => "GeneralizedTime".into(),
        0x80..=0xbf => format!("[context {}]", tag & 0x1f),
        _ => format!("tag 0x{tag:02x}"),
    }
}

fn dump_asn1(der: &[u8], start: usize, end: usize, depth: usize, out: &mut Vec<String>) {
    if depth > 10 || out.len() >= 220 {
        return;
    }
    let mut c = start;
    while c < end && out.len() < 220 {
        let Ok((tag, s, e)) = tlv(&der[..end], &mut c) else {
            break;
        };
        let indent = "  ".repeat(depth);
        let constructed = tag & 0x20 != 0;
        let detail = if constructed {
            String::new()
        } else {
            match tag {
                0x06 => format!(" {}", der_oid(&der[s..e])),
                0x03 => format!(" {} bits", der[s..e].get(1..).unwrap_or_default().len() * 8),
                0x0c | 0x13 | 0x14 | 0x16 | 0x17 | 0x18 => format!(
                    " {}",
                    truncated_text(&String::from_utf8_lossy(&der[s..e]), 48)
                ),
                0x02 | 0x04 => format!(" {}", truncated_hex(&der[s..e], 16)),
                _ if der[s..e].is_empty() => String::new(),
                _ => format!(" {}", truncated_hex(&der[s..e], 12)),
            }
        };
        out.push(format!(
            "{indent}{} ({} B){detail}",
            asn1_tag_name(tag),
            e - s
        ));
        if constructed {
            dump_asn1(der, s, e, depth + 1, out);
        }
    }
}

fn truncated_hex(bytes: &[u8], limit: usize) -> String {
    if bytes.len() <= limit {
        hex_plain(bytes)
    } else {
        format!("{}…", hex_plain(&bytes[..limit]))
    }
}

fn truncated_text(text: &str, limit: usize) -> String {
    let collected: String = text.chars().take(limit).collect();
    if text.chars().count() > limit {
        format!("{collected}…")
    } else {
        collected
    }
}

fn integer_value(bytes: &[u8]) -> Option<u64> {
    let mut value: u64 = 0;
    for &byte in bytes {
        value = value.checked_mul(256)?.checked_add(u64::from(byte))?;
    }
    Some(value)
}

/* ------------------------------- 公钥 / 私钥参数 ------------------------------- */

#[derive(Default)]
struct KeyDetails {
    algorithm: String,
    curve_oid: String,
    bit_len: usize,
    params: Vec<(&'static str, String)>,
}

fn bit_length_bytes(bytes: &[u8]) -> usize {
    let Some(start) = bytes.iter().position(|byte| *byte != 0) else {
        return 0;
    };
    (bytes.len() - start - 1) * 8 + (8 - bytes[start].leading_zeros() as usize)
}

fn curve_name(oid: &str) -> &'static str {
    match oid {
        "1.2.840.10045.3.1.7" => "prime256v1 (P-256)",
        "1.3.132.0.34" => "secp384r1 (P-384)",
        "1.3.132.0.35" => "secp521r1 (P-521)",
        "1.3.132.0.10" => "secp256k1",
        _ => "unknown curve",
    }
}

fn parse_rsa_seq(der: &[u8], has_version: bool) -> Option<(Vec<u8>, Vec<u8>)> {
    let (tag, s, e) = first_tlv(der).ok()?;
    if tag != 0x30 {
        return None;
    }
    let mut c = s;
    if has_version {
        let (vtag, _, _) = tlv(&der[..e], &mut c).ok()?;
        if vtag != 0x02 {
            return None;
        }
    }
    let (mtag, ms, me) = tlv(&der[..e], &mut c).ok()?;
    if mtag != 0x02 {
        return None;
    }
    let (etag, es, ee) = tlv(&der[..e], &mut c).ok()?;
    if etag != 0x02 {
        return None;
    }
    Some((der[ms..me].to_vec(), der[es..ee].to_vec()))
}

fn fill_rsa_params(modulus: &[u8], exponent: &[u8], params: &mut Vec<(&'static str, String)>) {
    params.push((
        "RSA Key Size",
        format!("{} bits", bit_length_bytes(modulus)),
    ));
    if let Some(exp) = integer_value(exponent) {
        params.push(("RSA Exponent", exp.to_string()));
    }
    params.push(("RSA Modulus", truncated_hex(modulus, 64)));
}

fn fill_key_params(algorithm: &str, curve_oid: &str, key_bytes: &[u8], details: &mut KeyDetails) {
    match algorithm {
        "1.2.840.113549.1.1.1" => {
            if let Some((modulus, exponent)) = parse_rsa_seq(key_bytes, false) {
                fill_rsa_params(&modulus, &exponent, &mut details.params);
            }
        }
        "1.2.840.10045.2.1" => {
            if !curve_oid.is_empty() {
                details
                    .params
                    .push(("Curve", format!("{} ({curve_oid})", curve_name(curve_oid))));
            }
            if key_bytes.first() == Some(&0x04) && key_bytes.len() > 1 {
                let half = (key_bytes.len() - 1) / 2;
                details
                    .params
                    .push(("EC Point Format", "uncompressed (0x04)".into()));
                details
                    .params
                    .push(("EC Public X", truncated_hex(&key_bytes[1..1 + half], 32)));
                details
                    .params
                    .push(("EC Public Y", truncated_hex(&key_bytes[1 + half..], 32)));
            } else if !key_bytes.is_empty() {
                details
                    .params
                    .push(("EC Public Point", truncated_hex(key_bytes, 32)));
            }
        }
        "1.3.101.112" | "1.3.101.113" => {
            details
                .params
                .push(("Raw Key Bytes", truncated_hex(key_bytes, 64)));
            details
                .params
                .push(("Raw Key Size", format!("{} bits", key_bytes.len() * 8)));
        }
        _ => {}
    }
}

fn parse_private_key_details(
    label: &str,
    der: &[u8],
    start: usize,
    end: usize,
    details: &mut KeyDetails,
) {
    if label.contains("ENCRYPTED") {
        details
            .params
            .push(("Info", "encrypted private key (passphrase required)".into()));
        return;
    }
    if label.contains("RSA PRIVATE KEY") {
        details.algorithm = "1.2.840.113549.1.1.1".to_owned();
        if let Some((modulus, exponent)) = parse_rsa_seq(&der[start..end], true) {
            fill_rsa_params(&modulus, &exponent, &mut details.params);
        }
        return;
    }
    if label.contains("EC PRIVATE KEY") {
        details.algorithm = "1.2.840.10045.2.1".to_owned();
        let mut c = start;
        let _ = tlv(&der[..end], &mut c);
        if let Ok((0x04, vs, ve)) = tlv(&der[..end], &mut c) {
            details.bit_len = der[vs..ve].len() * 8;
            details
                .params
                .push(("Private Key", truncated_hex(&der[vs..ve], 48)));
        }
        while c < end {
            match tlv(&der[..end], &mut c) {
                Ok((0xa0, ps, pe)) => {
                    if let Ok((0x06, os, oe)) = first_tlv(&der[ps..pe]) {
                        details.curve_oid = der_oid(&der[os..oe]);
                    }
                }
                Ok((0xa1, ps, pe)) => {
                    if let Ok((0x03, bs, be)) = first_tlv(&der[ps..pe]) {
                        let point = der[bs..be].get(1..).unwrap_or_default();
                        details
                            .params
                            .push(("EC Public Point", truncated_hex(point, 48)));
                    }
                }
                Ok(_) => {}
                Err(_) => break,
            }
        }
        if !details.curve_oid.is_empty() {
            details.params.insert(
                0,
                (
                    "Curve",
                    format!("{} ({})", curve_name(&details.curve_oid), details.curve_oid),
                ),
            );
        }
        return;
    }
    // PKCS#8 PrivateKeyInfo
    let mut c = start;
    let _ = tlv(&der[..end], &mut c);
    if let Ok((0x30, as_, ae)) = tlv(&der[..end], &mut c) {
        let mut ac = as_;
        if let Ok((0x06, os, oe)) = tlv(&der[..ae], &mut ac) {
            details.algorithm = der_oid(&der[os..oe]);
        }
        if let Ok((0x06, os, oe)) = tlv(&der[..ae], &mut ac) {
            details.curve_oid = der_oid(&der[os..oe]);
        }
    }
    if let Ok((0x04, vs, ve)) = tlv(&der[..end], &mut c) {
        let inner = &der[vs..ve];
        details.bit_len = inner.len() * 8;
        if details.algorithm == "1.2.840.113549.1.1.1" {
            if let Some((modulus, exponent)) = parse_rsa_seq(inner, true) {
                fill_rsa_params(&modulus, &exponent, &mut details.params);
            }
        } else if details.algorithm == "1.2.840.10045.2.1" {
            if !details.curve_oid.is_empty() {
                details.params.push((
                    "Curve",
                    format!("{} ({})", curve_name(&details.curve_oid), details.curve_oid),
                ));
            }
            if let Ok((0x30, is, ie)) = first_tlv(inner) {
                let mut pc = is;
                let _ = tlv(&inner[..ie], &mut pc);
                if let Ok((0x04, ps, pe)) = tlv(&inner[..ie], &mut pc) {
                    details
                        .params
                        .push(("Private Key", truncated_hex(&inner[ps..pe], 48)));
                }
            }
        } else if details.algorithm == "1.3.101.112" || details.algorithm == "1.3.101.113" {
            if let Ok((0x04, ks, ke)) = first_tlv(inner) {
                details
                    .params
                    .push(("Private Key", truncated_hex(&inner[ks..ke], 48)));
            } else {
                details
                    .params
                    .push(("Private Key", truncated_hex(inner, 48)));
            }
        }
    }
}

fn parse_key_details(label: &str, der: &[u8], start: usize, end: usize) -> KeyDetails {
    let mut details = KeyDetails::default();
    if label.contains("PRIVATE KEY") {
        parse_private_key_details(label, der, start, end, &mut details);
        return details;
    }
    if label.contains("RSA PUBLIC KEY") {
        details.algorithm = "1.2.840.113549.1.1.1".to_owned();
        if let Some((modulus, exponent)) = parse_rsa_seq(&der[start..end], false) {
            fill_rsa_params(&modulus, &exponent, &mut details.params);
        }
        return details;
    }
    let mut c = start;
    if let Ok((0x30, as_, ae)) = tlv(&der[..end], &mut c) {
        let mut ac = as_;
        if let Ok((0x06, os, oe)) = tlv(&der[..ae], &mut ac) {
            details.algorithm = der_oid(&der[os..oe]);
        }
        if let Ok((0x06, os, oe)) = tlv(&der[..ae], &mut ac) {
            details.curve_oid = der_oid(&der[os..oe]);
        }
    }
    if let Ok((0x03, bs, be)) = tlv(&der[..end], &mut c) {
        let key_bytes = der[bs..be].get(1..).unwrap_or_default();
        details.bit_len = key_bytes.len() * 8;
        let algorithm = details.algorithm.clone();
        let curve_oid = details.curve_oid.clone();
        fill_key_params(&algorithm, &curve_oid, key_bytes, &mut details);
    }
    details
}

/// 公钥 / 私钥 PEM 解析：算法 OID、参数（RSA 模数/指数、EC 曲线/点、Ed25519 原始字节）、
/// 位数 / 长度与 SHA-256 指纹。
pub fn decode_public_key(raw: &str) -> Result<String, String> {
    let (label, der) = decode_pem_or_der(raw)?;
    let derived = if label.contains("PUBLIC KEY") {
        "Public Key"
    } else if label.contains("PRIVATE KEY") {
        "Private Key"
    } else if label.contains("CERTIFICATE") {
        "Certificate"
    } else {
        "Key"
    };
    let mut cursor = 0_usize;
    let (tag, start, end) = tlv(&der, &mut cursor)?;
    let details = if tag == 0x30 {
        parse_key_details(&label, &der, start, end)
    } else {
        KeyDetails::default()
    };
    let alg_name = match details.algorithm.as_str() {
        "1.2.840.113549.1.1.1" => "RSA",
        "1.2.840.10045.2.1" => "EC",
        "1.3.101.112" => "Ed25519",
        "1.3.101.113" => "Ed448",
        _ => "Unknown",
    };
    let sha256 = Sha256::digest(&der);
    let mut out = String::new();
    let _ = writeln!(out, "Kind: {derived}");
    let _ = writeln!(out, "PEM Label: {label}");
    let _ = writeln!(out, "Algorithm: {alg_name} ({})", details.algorithm);
    if details.bit_len > 0 {
        let _ = writeln!(out, "Encoded Key Size: {} bits", details.bit_len);
    }
    for (name, value) in &details.params {
        let _ = writeln!(out, "{name}: {value}");
    }
    let _ = writeln!(out, "DER Size: {} bytes", der.len());
    let _ = writeln!(out, "SHA-256 Fingerprint: {}", hex_colon(&sha256));
    Ok(out)
}

/* ------------------------------- 文本差异 / 重复行 ------------------------------- */

pub fn split_pair(input: &str) -> (&str, &str) {
    if let Some((left, right)) = input.split_once("\n---\n") {
        (left, right)
    } else if let Some((left, right)) = input.split_once("\n===\n") {
        (left, right)
    } else {
        (input, "")
    }
}

/// 统一 diff 风格输出。
pub fn text_diff(left: &str, right: &str) -> String {
    let diff = similar::TextDiff::from_lines(left, right);
    let mut out = String::new();
    for change in diff.iter_all_changes() {
        let sign = match change.tag() {
            similar::ChangeTag::Delete => '-',
            similar::ChangeTag::Insert => '+',
            similar::ChangeTag::Equal => ' ',
        };
        let _ = writeln!(out, "{sign}{}", change.value().trim_end_matches('\n'));
    }
    if out.is_empty() {
        "两侧文本相同".to_owned()
    } else {
        out
    }
}

pub fn duplicates_detect(input: &str, remove: bool, case_sensitive: bool, trim: bool) -> String {
    let normalize = |line: &str| {
        let value = if trim { line.trim() } else { line };
        if case_sensitive {
            value.to_owned()
        } else {
            value.to_lowercase()
        }
    };
    let lines: Vec<&str> = input.lines().collect();
    let mut seen = std::collections::HashSet::new();
    let mut unique = Vec::new();
    let mut duplicates = Vec::new();
    for line in &lines {
        let key = normalize(line);
        if seen.insert(key) {
            unique.push(*line);
        } else {
            duplicates.push(*line);
        }
    }
    if remove {
        unique.join("\n")
    } else if duplicates.is_empty() {
        format!("未发现重复行\n总行数: {}", lines.len())
    } else {
        format!(
            "重复行（{} 条）:\n{}\n\n去重后剩余 {} / {} 行",
            duplicates.len(),
            duplicates.join("\n"),
            unique.len(),
            lines.len()
        )
    }
}

/* ------------------------------- 图片 / 二维码 ------------------------------- */

/// 输入为文件路径或 Base64 图片字节。
pub fn load_bytes(input: &str) -> Result<Vec<u8>, String> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err("输入为空".to_owned());
    }
    if let Some(data) = trimmed.strip_prefix("data:") {
        let b64 = data.split_once(',').map_or(data, |(_, body)| body);
        return BASE64
            .decode(b64.trim().as_bytes())
            .map_err(|error| format!("Base64 解码失败: {error}"));
    }
    let path = std::path::Path::new(trimmed);
    if path.is_file() {
        return std::fs::read(path).map_err(|error| format!("读取文件失败: {error}"));
    }
    BASE64
        .decode(trimmed.replace(['\r', '\n'], "").as_bytes())
        .map_err(|error| format!("无法读取文件，也不是合法 Base64: {error}"))
}

pub fn encode_png_base64(image: &DynamicImage) -> Result<String, String> {
    let mut buffer = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut buffer, ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(format!(
        "data:image/png;base64,{}",
        BASE64.encode(buffer.into_inner())
    ))
}

fn srgb_to_linear(value: f64) -> f64 {
    let v = value.clamp(0.0, 1.0);
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(value: f64) -> u8 {
    let v = value.clamp(0.0, 1.0);
    let out = if v <= 0.003_130_8 {
        12.92 * v
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    };
    (out * 255.0 + 0.5).clamp(0.0, 255.0) as u8
}

fn deficiency_matrix(mode: &str) -> [[f64; 3]; 3] {
    match mode {
        "protanopia" => [
            [0.112_38, 0.887_62, 0.0],
            [0.112_38, 0.887_62, 0.0],
            [0.004_01, -0.004_01, 1.0],
        ],
        "tritanopia" => [
            [1.0, 0.144_61, -0.144_61],
            [0.0, 0.859_24, 0.140_76],
            [0.0, 0.859_24, 0.140_76],
        ],
        "achromatopsia" => [
            [0.2126, 0.7152, 0.0722],
            [0.2126, 0.7152, 0.0722],
            [0.2126, 0.7152, 0.0722],
        ],
        _ => [
            [0.292_75, 0.707_25, 0.0],
            [0.292_75, 0.707_25, 0.0],
            [-0.022_34, 0.022_34, 1.0],
        ],
    }
}

pub fn simulate_color_blindness(input: &str, mode: &str) -> Result<String, String> {
    let bytes = load_bytes(input)?;
    let image =
        image::load_from_memory(&bytes).map_err(|error| format!("图片解码失败: {error}"))?;
    let (width, height) = image.dimensions();
    let matrix = deficiency_matrix(mode);
    let mut output = image.to_rgba8();
    for pixel in output.pixels_mut() {
        let r = srgb_to_linear(f64::from(pixel[0]) / 255.0);
        let g = srgb_to_linear(f64::from(pixel[1]) / 255.0);
        let b = srgb_to_linear(f64::from(pixel[2]) / 255.0);
        let nr = matrix[0][0] * r + matrix[0][1] * g + matrix[0][2] * b;
        let ng = matrix[1][0] * r + matrix[1][1] * g + matrix[1][2] * b;
        let nb = matrix[2][0] * r + matrix[2][1] * g + matrix[2][2] * b;
        *pixel = Rgba([
            linear_to_srgb(nr),
            linear_to_srgb(ng),
            linear_to_srgb(nb),
            pixel[3],
        ]);
    }
    Ok(format!(
        "尺寸: {width}×{height}\n{}",
        encode_png_base64(&DynamicImage::ImageRgba8(output))?
    ))
}

/// 把图片输入（文件路径 / Base64 / data URI）封装为原始字节的 data URI（对比预览用）。
pub fn image_data_uri(input: &str) -> Result<String, String> {
    let bytes = load_bytes(input)?;
    let mime = if bytes.starts_with(b"\x89PNG") {
        "image/png"
    } else if bytes.starts_with(b"\xff\xd8") {
        "image/jpeg"
    } else if bytes.starts_with(b"GIF8") {
        "image/gif"
    } else if bytes.starts_with(b"RIFF") {
        "image/webp"
    } else if bytes.starts_with(b"BM") {
        "image/bmp"
    } else {
        "application/octet-stream"
    };
    Ok(format!("data:{mime};base64,{}", BASE64.encode(&bytes)))
}

/// 从 `simulate_color_blindness` 输出中取回 data URI。
pub fn color_blindness_uri(output: &str) -> Option<String> {
    output
        .lines()
        .find(|line| line.starts_with("data:image/"))
        .map(str::to_owned)
}

pub fn convert_image(input: &str, format: &str, quality: u32) -> Result<String, String> {
    convert_image_opts(input, format, quality, 100, 0, true, "#ffffff")
}

/// 图片转换：格式 / 质量 / 缩放（百分比或指定宽度）/ 透明背景合成。
#[allow(clippy::too_many_arguments)]
pub fn convert_image_opts(
    input: &str,
    format: &str,
    quality: u32,
    scale: u32,
    width: u32,
    bg_enabled: bool,
    bg_color: &str,
) -> Result<String, String> {
    let bytes = load_bytes(input)?;
    let image =
        image::load_from_memory(&bytes).map_err(|error| format!("图片解码失败: {error}"))?;
    let (src_w, src_h) = image.dimensions();
    let (target_w, target_h) = if width > 0 {
        let ratio = f64::from(width) / f64::from(src_w.max(1));
        (width, ((f64::from(src_h) * ratio).round() as u32).max(1))
    } else {
        let pct = scale.clamp(10, 200);
        if pct == 100 {
            (src_w, src_h)
        } else {
            (
                u32::try_from((u64::from(src_w) * u64::from(pct)) / 100)
                    .unwrap_or(src_w)
                    .max(1),
                u32::try_from((u64::from(src_h) * u64::from(pct)) / 100)
                    .unwrap_or(src_h)
                    .max(1),
            )
        }
    };
    let resized = if (target_w, target_h) == (src_w, src_h) {
        image
    } else {
        image.resize_exact(target_w, target_h, image::imageops::FilterType::Lanczos3)
    };
    let mut buffer = std::io::Cursor::new(Vec::new());
    let mime = match format {
        "jpeg" | "jpg" => {
            // JPEG 不支持透明：按背景色合成（默认白色）。
            let (r, g, b) = parse_hex_rgb(bg_color).unwrap_or((255, 255, 255));
            let _ = bg_enabled;
            let rgb = flatten_rgb(&resized.to_rgba8(), r, g, b);
            let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(
                &mut buffer,
                quality.clamp(10, 100) as u8,
            );
            DynamicImage::ImageRgb8(rgb)
                .write_with_encoder(encoder)
                .map_err(|error| error.to_string())?;
            "image/jpeg"
        }
        "webp" => {
            let encoded = if bg_enabled {
                let (r, g, b) = parse_hex_rgb(bg_color).unwrap_or((255, 255, 255));
                DynamicImage::ImageRgb8(flatten_rgb(&resized.to_rgba8(), r, g, b))
            } else {
                DynamicImage::ImageRgba8(resized.to_rgba8())
            };
            encoded
                .write_to(&mut buffer, ImageFormat::WebP)
                .map_err(|error| error.to_string())?;
            "image/webp"
        }
        "bmp" => {
            let encoded = if bg_enabled {
                let (r, g, b) = parse_hex_rgb(bg_color).unwrap_or((255, 255, 255));
                DynamicImage::ImageRgb8(flatten_rgb(&resized.to_rgba8(), r, g, b))
            } else {
                DynamicImage::ImageRgba8(resized.to_rgba8())
            };
            encoded
                .write_to(&mut buffer, ImageFormat::Bmp)
                .map_err(|error| error.to_string())?;
            "image/bmp"
        }
        _ => {
            DynamicImage::ImageRgba8(resized.to_rgba8())
                .write_to(&mut buffer, ImageFormat::Png)
                .map_err(|error| error.to_string())?;
            "image/png"
        }
    };
    Ok(format!(
        "尺寸: {target_w}×{target_h} · 格式: {format} · {} 字节\n data:{mime};base64,{}",
        buffer.get_ref().len(),
        BASE64.encode(buffer.into_inner())
    ))
}

fn parse_hex_rgb(value: &str) -> Option<(u8, u8, u8)> {
    let hex = value.trim().trim_start_matches('#');
    let full = if hex.len() == 3 {
        hex.chars().flat_map(|ch| [ch, ch]).collect::<String>()
    } else {
        hex.to_owned()
    };
    if full.len() < 6 || !full[..6].chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&full[0..2], 16).ok()?;
    let g = u8::from_str_radix(&full[2..4], 16).ok()?;
    let b = u8::from_str_radix(&full[4..6], 16).ok()?;
    Some((r, g, b))
}

fn flatten_rgb(image: &image::RgbaImage, bg_r: u8, bg_g: u8, bg_b: u8) -> image::RgbImage {
    let mut out = image::RgbImage::new(image.width(), image.height());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    for (x, y, pixel) in image.enumerate_pixels() {
        let alpha = f64::from(pixel[3]) / 255.0;
        let mix = |fg: u8, bg: u8| -> u8 {
            ((f64::from(fg) * alpha) + (f64::from(bg) * (1.0 - alpha))).round() as u8
        };
        out.put_pixel(
            x,
            y,
            image::Rgb([
                mix(pixel[0], bg_r),
                mix(pixel[1], bg_g),
                mix(pixel[2], bg_b),
            ]),
        );
    }
    out
}

/// PNG 压缩：无损（可调 oxipng 级别）或有损（调色板量化 + 可选抖动）。
pub fn compress_png_opts(
    input: &str,
    mode: &str,
    level: u8,
    colors: usize,
    dither: bool,
) -> Result<String, String> {
    let bytes = load_bytes(input)?;
    let started = std::time::Instant::now();
    if mode != "lossy" {
        let preset = match level {
            0..=1 => 1,
            2..=3 => 2,
            4..=5 => 4,
            _ => 6,
        };
        let options = oxipng::Options::from_preset(preset);
        let optimized = oxipng::optimize_from_memory(&bytes, &options)
            .map_err(|error| format!("PNG 优化失败: {error}"))?;
        return Ok(format!(
            "无损优化: {} → {} 字节 · {} ms\n{}",
            bytes.len(),
            optimized.len(),
            started.elapsed().as_millis(),
            BASE64.encode(&optimized)
        ));
    }
    let image =
        image::load_from_memory(&bytes).map_err(|error| format!("图片解码失败: {error}"))?;
    let rgba = image.to_rgba8();
    let palette_count = colors.clamp(2, 255);
    let rgb_pixels: Vec<u8> = rgba
        .pixels()
        .flat_map(|pixel| [pixel[0], pixel[1], pixel[2]])
        .collect();
    let quantizer = color_quant::NeuQuant::new(10, palette_count, &rgb_pixels);
    let palette: Vec<[u8; 3]> = quantizer
        .color_map_rgb()
        .chunks_exact(3)
        .map(|chunk| [chunk[0], chunk[1], chunk[2]])
        .collect();
    let width = rgba.width() as usize;
    let height = rgba.height() as usize;
    let mut mapped = vec![0_u8; width * height * 3];
    if dither {
        let mut err = vec![[0_i32; 3]; width + 2];
        for y in 0..height {
            let mut next_err = vec![[0_i32; 3]; width + 2];
            for x in 0..width {
                let pixel = rgba.get_pixel(x as u32, y as u32);
                let src = [
                    i32::from(pixel[0]) + err[x + 1][0] / 16,
                    i32::from(pixel[1]) + err[x + 1][1] / 16,
                    i32::from(pixel[2]) + err[x + 1][2] / 16,
                ];
                let nearest = nearest_color(&palette, src);
                let chosen = palette[nearest];
                let offset = (y * width + x) * 3;
                mapped[offset] = chosen[0];
                mapped[offset + 1] = chosen[1];
                mapped[offset + 2] = chosen[2];
                let diff = [
                    src[0] - i32::from(chosen[0]),
                    src[1] - i32::from(chosen[1]),
                    src[2] - i32::from(chosen[2]),
                ];
                for (slot, weight) in [(x + 2, 7_i32), (x, 3), (x + 1, 5)] {
                    if slot < width {
                        for channel in 0..3 {
                            next_err[slot][channel] += (diff[channel] * weight) / 16;
                        }
                    }
                }
            }
            err = next_err;
        }
    } else {
        for (index, pixel) in rgba.pixels().enumerate() {
            let nearest = nearest_color(
                &palette,
                [
                    i32::from(pixel[0]),
                    i32::from(pixel[1]),
                    i32::from(pixel[2]),
                ],
            );
            let chosen = palette[nearest];
            let offset = index * 3;
            mapped[offset] = chosen[0];
            mapped[offset + 1] = chosen[1];
            mapped[offset + 2] = chosen[2];
        }
    }
    let mut buffer = std::io::Cursor::new(Vec::new());
    let encoder = png::Encoder::new(&mut buffer, rgba.width(), rgba.height());
    let mut encoder = encoder;
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().map_err(|error| error.to_string())?;
    writer
        .write_image_data(&mapped)
        .map_err(|error| error.to_string())?;
    drop(writer);
    let compressed = buffer.into_inner();
    Ok(format!(
        "有损量化（{} 色）: {} → {} 字节 · {} ms\n{}",
        palette_count,
        bytes.len(),
        compressed.len(),
        started.elapsed().as_millis(),
        BASE64.encode(&compressed)
    ))
}

fn nearest_color(palette: &[[u8; 3]], target: [i32; 3]) -> usize {
    let mut best = 0_usize;
    let mut best_distance = i32::MAX;
    for (index, color) in palette.iter().enumerate() {
        let dr = i32::from(color[0]) - target[0];
        let dg = i32::from(color[1]) - target[1];
        let db = i32::from(color[2]) - target[2];
        let distance = dr * dr + dg * dg + db * db;
        if distance < best_distance {
            best_distance = distance;
            best = index;
        }
    }
    best
}

/// 兼容旧入口：lossless = true/false。
pub fn compress_png(input: &str, lossless: bool) -> Result<String, String> {
    if lossless {
        compress_png_opts(input, "lossless", 2, 192, false)
    } else {
        compress_png_opts(input, "lossy", 2, 192, false)
    }
}

pub fn image_metadata_text(input: &str) -> Result<String, String> {
    let bytes = load_bytes(input)?;
    let report = crate::logic::image_meta::parse_image_metadata(&bytes);
    let labels = crate::logic::image_meta::ReportLabels {
        exif: "EXIF",
        text: "文本",
        chunks: "Chunk",
        file_name: "文件",
        file_size: "大小",
        format: "格式",
        dimensions: "尺寸",
        bit_depth: "位深",
        color: "颜色",
        dpi: "DPI",
        interlaced: "交错",
        transparency: "透明",
        frames: "帧数",
        background: "背景",
        error: "错误",
    };
    Ok(crate::logic::image_meta::report_to_text(
        &report,
        None,
        Some(bytes.len()),
        &labels,
    ))
}

/// 图片元数据结构化 extra（TSX 专用视图渲染与本地化报告复制）。
pub fn image_metadata_extra(input: &str) -> Result<serde_json::Value, String> {
    use serde_json::json;
    let bytes = load_bytes(input)?;
    let report = crate::logic::image_meta::parse_image_metadata(&bytes);
    let format = match report.format {
        crate::logic::image_meta::ImageFormat::Png => "png",
        crate::logic::image_meta::ImageFormat::Jpeg => "jpeg",
        crate::logic::image_meta::ImageFormat::Webp => "webp",
        crate::logic::image_meta::ImageFormat::Gif => "gif",
        crate::logic::image_meta::ImageFormat::Bmp => "bmp",
        crate::logic::image_meta::ImageFormat::Unknown => "unknown",
    };
    Ok(json!({
        "fileSize": bytes.len(),
        "format": format,
        "formatLabel": report.format_label,
        "width": report.width,
        "height": report.height,
        "bitDepth": report.bit_depth,
        "colorInfo": report.color_info,
        "interlaced": report.interlaced,
        "frameCount": report.frame_count,
        "animate": report.animate,
        "transparency": report.transparency,
        "dpi": report.dpi,
        "backgroundColor": report.background_color,
        "exif": report.exif.iter().map(|entry| json!({
            "tag": entry.tag,
            "name": entry.name,
            "value": entry.value,
        })).collect::<Vec<_>>(),
        "textEntries": report.text_entries.iter().map(|entry| json!({
            "keyword": entry.keyword,
            "text": entry.text,
            "compressed": entry.compressed,
            "language": entry.language,
        })).collect::<Vec<_>>(),
        "pngChunks": report.png_chunks.iter().map(|chunk| json!({
            "type": chunk.kind,
            "bytes": chunk.bytes,
        })).collect::<Vec<_>>(),
        "chunksTruncated": report.chunks_truncated,
        "error": report.error,
    }))
}

pub fn qr_generate(text: &str) -> Result<String, String> {
    let code = qrcode::QrCode::new(text.as_bytes()).map_err(|error| error.to_string())?;
    let width = code.width();
    let quiet = 2_usize;
    let size = width + quiet * 2;
    let mut path = String::new();
    for y in 0..width {
        for x in 0..width {
            if code[(x, y)] == qrcode::Color::Dark {
                let px = x + quiet;
                let py = y + quiet;
                let _ = write!(path, "M{px} {py}h1v1h-1z");
            }
        }
    }
    Ok(format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {size} {size}\" shape-rendering=\"crispEdges\"><rect width=\"100%\" height=\"100%\" fill=\"#ffffff\"/><path d=\"{path}\" fill=\"#000000\"/></svg>"
    ))
}

/// 生成二维码 PNG（data URI；边距 4 模块，模块放大 12px，便于导出打印）。
pub fn qr_generate_png(text: &str) -> Result<String, String> {
    let code = qrcode::QrCode::new(text.as_bytes()).map_err(|error| error.to_string())?;
    let width = code.width();
    let quiet = 4_usize;
    let scale = 12_usize;
    let size = (width + quiet * 2) * scale;
    let mut img = image::RgbaImage::from_pixel(
        u32::try_from(size).unwrap_or(256),
        u32::try_from(size).unwrap_or(256),
        Rgba([255, 255, 255, 255]),
    );
    for y in 0..width {
        for x in 0..width {
            if code[(x, y)] == qrcode::Color::Dark {
                let origin_x = (x + quiet) * scale;
                let origin_y = (y + quiet) * scale;
                for dy in 0..scale {
                    for dx in 0..scale {
                        let px = u32::try_from(origin_x + dx).unwrap_or(0);
                        let py = u32::try_from(origin_y + dy).unwrap_or(0);
                        if px < img.width() && py < img.height() {
                            img.put_pixel(px, py, Rgba([0, 0, 0, 255]));
                        }
                    }
                }
            }
        }
    }
    let mut buffer = std::io::Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img)
        .write_to(&mut buffer, ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(format!(
        "data:image/png;base64,{}",
        BASE64.encode(buffer.into_inner())
    ))
}

pub fn qr_read(input: &str) -> Result<String, String> {
    let bytes = load_bytes(input)?;
    let image =
        image::load_from_memory(&bytes).map_err(|error| format!("图片解码失败: {error}"))?;
    let gray = image.to_luma8();
    let mut prepared = rqrr::PreparedImage::prepare(gray);
    let grids = prepared.detect_grids();
    if grids.is_empty() {
        return Err("未在图片中识别到二维码".to_owned());
    }
    let mut out = String::new();
    for grid in grids {
        let (_meta, content) = grid.decode().map_err(|error| error.to_string())?;
        out.push_str(&content);
        out.push('\n');
    }
    Ok(out.trim_end().to_owned())
}

/* ------------------------------- 冒烟用 DER 构造 ------------------------------- */

fn der_push_len(out: &mut Vec<u8>, len: usize) {
    if len < 0x80 {
        out.push(len as u8);
        return;
    }
    let bytes = len.to_be_bytes();
    let start = bytes
        .iter()
        .position(|byte| *byte != 0)
        .unwrap_or(bytes.len() - 1);
    let count = bytes.len() - start;
    out.push(0x80 | count as u8);
    out.extend_from_slice(&bytes[start..]);
}

fn der_tlv(tag: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![tag];
    der_push_len(&mut out, content.len());
    out.extend_from_slice(content);
    out
}

fn encode_oid(parts: &[u32]) -> Vec<u8> {
    let mut content = Vec::new();
    if let Some((first, rest)) = parts.split_first() {
        let second = rest.first().copied().unwrap_or(0);
        content.push((first * 40 + second) as u8);
        for part in rest.iter().skip(1) {
            let mut bytes = Vec::new();
            let mut value = *part;
            loop {
                bytes.push((value & 0x7f) as u8);
                value >>= 7;
                if value == 0 {
                    break;
                }
            }
            bytes.reverse();
            for (index, byte) in bytes.iter().enumerate() {
                let last = index + 1 == bytes.len();
                content.push(if last { *byte } else { *byte | 0x80 });
            }
        }
    }
    der_tlv(0x06, &content)
}

fn der_seq(items: &[Vec<u8>]) -> Vec<u8> {
    let mut content = Vec::new();
    for item in items {
        content.extend_from_slice(item);
    }
    der_tlv(0x30, &content)
}

fn der_name() -> Vec<u8> {
    let atv = der_seq(&[encode_oid(&[2, 5, 4, 3]), der_tlv(0x0c, b"qraft.local")]);
    der_seq(&[der_tlv(0x31, &atv)])
}

fn der_algorithm() -> Vec<u8> {
    der_seq(&[
        encode_oid(&[1, 2, 840, 113549, 1, 1, 11]),
        der_tlv(0x05, &[]),
    ])
}

fn der_spki() -> Vec<u8> {
    let rsa = der_seq(&[
        encode_oid(&[1, 2, 840, 113549, 1, 1, 1]),
        der_tlv(0x05, &[]),
    ]);
    let mut modulus_content = vec![0x00_u8, 0x80_u8];
    modulus_content.extend((1_u8..32).map(|i| i.wrapping_mul(7)));
    let modulus = der_tlv(0x02, &modulus_content);
    let exponent = der_tlv(0x02, &[0x01, 0x00, 0x01]);
    let public_key = der_seq(&[modulus, exponent]);
    let mut key_bits = vec![0x00_u8];
    key_bits.extend_from_slice(&public_key);
    der_seq(&[rsa, der_tlv(0x03, &key_bits)])
}

fn pem_wrap(label: &str, der: &[u8]) -> String {
    let encoded = BASE64.encode(der);
    let mut out = format!("-----BEGIN {label}-----\n");
    for chunk in encoded.as_bytes().chunks(64) {
        out.push_str(&String::from_utf8_lossy(chunk));
        out.push('\n');
    }
    let _ = writeln!(out, "-----END {label}-----");
    out
}

/// 冒烟用最小 DER 自签证书（不用于真实签名校验）。
pub fn sample_certificate_pem() -> String {
    let version = der_tlv(0xa0, &der_tlv(0x02, &[2]));
    let serial = der_tlv(0x02, &[1]);
    let sig_alg = der_algorithm();
    let issuer = der_name();
    let validity = der_seq(&[
        der_tlv(0x17, b"250101000000Z"),
        der_tlv(0x17, b"270101000000Z"),
    ]);
    let subject = der_name();
    let spki = der_spki();
    let basic_constraints = der_seq(&[
        encode_oid(&[2, 5, 29, 19]),
        der_tlv(0x01, &[0xff]),
        der_tlv(0x04, &der_seq(&[der_tlv(0x01, &[0xff])])),
    ]);
    let san = der_seq(&[
        encode_oid(&[2, 5, 29, 17]),
        der_tlv(
            0x04,
            &der_seq(&[
                der_tlv(0x82, b"qraft.local"),
                der_tlv(0x87, &[127, 0, 0, 1]),
            ]),
        ),
    ]);
    let extensions = der_tlv(0xa3, &der_seq(&[basic_constraints, san]));
    let tbs = der_seq(&[
        version,
        serial,
        sig_alg.clone(),
        issuer,
        validity,
        subject,
        spki,
        extensions,
    ]);
    let cert = der_seq(&[tbs, sig_alg, der_tlv(0x03, &[0x00, 0x01, 0x02, 0x03])]);
    pem_wrap("CERTIFICATE", &cert)
}

/// 冒烟用最小 DER SPKI 公钥。
pub fn sample_public_key_pem() -> String {
    pem_wrap("PUBLIC KEY", &der_spki())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::RgbaImage;

    #[test]
    fn totp_matches_rfc6238() {
        let key = base32_decode("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap();
        assert_eq!(totp(&key, 59, 30, 8), "94287082");
    }

    #[test]
    fn certificate_dump_lists_extensions_and_asn1() {
        let out = decode_certificate(&sample_certificate_pem()).unwrap();
        assert!(out.contains("Extensions: 2"), "{out}");
        assert!(
            out.contains("basicConstraints (2.5.29.19) critical — CA=TRUE"),
            "{out}"
        );
        assert!(
            out.contains("subjectAltName (2.5.29.17) — qraft.local, 127.0.0.1"),
            "{out}"
        );
        assert!(out.contains("ASN.1 Dump:"), "{out}");
        assert!(out.contains("SEQUENCE"), "{out}");
    }

    #[test]
    fn public_key_dump_reports_rsa_parameters() {
        let out = decode_public_key(&sample_public_key_pem()).unwrap();
        assert!(out.contains("Algorithm: RSA"), "{out}");
        assert!(out.contains("RSA Exponent: 65537"), "{out}");
        assert!(out.contains("RSA Key Size: 256 bits"), "{out}");
        assert!(out.contains("RSA Modulus:"), "{out}");
    }

    #[test]
    fn image_data_uri_and_color_blindness_uri_keep_png_payload() {
        let img = DynamicImage::ImageRgba8(RgbaImage::from_pixel(2, 2, Rgba([200, 40, 40, 255])));
        let uri = encode_png_base64(&img).unwrap();
        let original = image_data_uri(&uri).unwrap();
        assert!(original.starts_with("data:image/png;base64,"));
        let sim = simulate_color_blindness(&uri, "protanopia").unwrap();
        assert!(
            color_blindness_uri(&sim)
                .is_some_and(|value| value.starts_with("data:image/png;base64,"))
        );
        assert_ne!(color_blindness_uri(&sim).unwrap(), original);
    }

    #[test]
    fn qr_generates_and_reads_back() {
        let svg = qr_generate("https://example.com").unwrap();
        assert!(svg.contains("<svg"));
        let code = qrcode::QrCode::new(b"hello qraft").unwrap();
        let mut img = RgbaImage::from_pixel(200, 200, Rgba([255, 255, 255, 255]));
        let scale = 6;
        for y in 0..code.width() {
            for x in 0..code.width() {
                if code[(x, y)] == qrcode::Color::Dark {
                    for dy in 0..scale {
                        for dx in 0..scale {
                            let px = 12 + x * scale + dx;
                            let py = 12 + y * scale + dy;
                            if px < 200 && py < 200 {
                                img.put_pixel(px as u32, py as u32, Rgba([0, 0, 0, 255]));
                            }
                        }
                    }
                }
            }
        }
        let mut buffer = std::io::Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(img)
            .write_to(&mut buffer, ImageFormat::Png)
            .unwrap();
        let b64 = BASE64.encode(buffer.into_inner());
        assert_eq!(qr_read(&b64).unwrap(), "hello qraft");
    }

    #[test]
    fn diff_marks_changes() {
        let out = text_diff("a\nb", "a\nc");
        assert!(out.contains("-b"));
        assert!(out.contains("+c"));
    }

    #[test]
    fn duplicates_behave() {
        assert!(duplicates_detect("a\na\nb", false, true, false).contains("重复行"));
        assert_eq!(duplicates_detect("a\na\nb", true, true, false), "a\nb");
    }
}
