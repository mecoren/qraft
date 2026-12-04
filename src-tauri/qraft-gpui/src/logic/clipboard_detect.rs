//! 剪贴板内容 → 建议工具（Smart Detection）。
//!
//! 与 `src/lib/clipboard-detect.ts` 同语义：纯启发式、零网络、零副作用，
//! 最多返回 3 条；高置信格式（PEM/JWT/时间戳/哈希）排在前面。

use base64::Engine as _;

const MAX_INPUT_CHARS: usize = 65_536;
const MAX_RESULTS: usize = 3;

/// 一条命中建议：工具 id + 原因 i18n 键。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Detection {
    pub tool_id: &'static str,
    pub reason: &'static str,
}

/// 对剪贴板原文做类型探测。
pub fn detect(raw: &str) -> Vec<Detection> {
    let text = raw.trim();
    if text.is_empty() || text.chars().count() > MAX_INPUT_CHARS {
        return Vec::new();
    }

    let mut results = Vec::new();
    if text.starts_with("-----BEGIN CERTIFICATE-----") {
        results.push(Detection {
            tool_id: "certificate_decoder",
            reason: "chrome.detect.reason_pem",
        });
    }
    if text.starts_with("-----BEGIN PUBLIC KEY-----")
        || text.starts_with("-----BEGIN RSA PUBLIC KEY-----")
        || text.starts_with("-----BEGIN PRIVATE KEY-----")
        || text.starts_with("-----BEGIN RSA PRIVATE KEY-----")
    {
        results.push(Detection {
            tool_id: "public_key_decoder",
            reason: "chrome.detect.reason_key_pem",
        });
    }
    if looks_like_jwt(text) {
        results.push(Detection {
            tool_id: "jwt_parser",
            reason: "chrome.detect.reason_jwt",
        });
    }
    if looks_like_timestamp(text) {
        results.push(Detection {
            tool_id: "timestamp_converter",
            reason: "chrome.detect.reason_timestamp",
        });
    }
    if looks_like_hash(text) {
        results.push(Detection {
            tool_id: "hash_calculator",
            reason: "chrome.detect.reason_hash",
        });
    }
    if looks_like_url(text) {
        results.push(Detection {
            tool_id: "qrcode_tool",
            reason: "chrome.detect.reason_url",
        });
    }
    if looks_like_json(text) {
        results.push(Detection {
            tool_id: "json_formatter",
            reason: "chrome.detect.reason_json",
        });
    }
    if looks_like_base64(text) {
        results.push(Detection {
            tool_id: "base64_codec",
            reason: "chrome.detect.reason_base64",
        });
    }
    if looks_like_url_encoded(text) {
        results.push(Detection {
            tool_id: "json_minifier",
            reason: "chrome.detect.reason_url_encoded",
        });
    }

    // 高置信格式优先；stable sort 保持组内原始顺序。
    results.sort_by_key(|detection| {
        !matches!(
            detection.tool_id,
            "certificate_decoder"
                | "public_key_decoder"
                | "jwt_parser"
                | "timestamp_converter"
                | "hash_calculator"
        )
    });
    results.truncate(MAX_RESULTS);
    results
}

fn looks_like_jwt(text: &str) -> bool {
    if !text.starts_with("eyJ") {
        return false;
    }
    let parts: Vec<&str> = text.split('.').collect();
    if parts.len() != 3 {
        return false;
    }
    parts.iter().all(|part| {
        part.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    })
}

fn looks_like_base64(text: &str) -> bool {
    let trimmed = text.trim_end_matches('=');
    if trimmed.len() < 20 || !text.len().is_multiple_of(4) {
        return false;
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '/')
    {
        return false;
    }
    base64::engine::general_purpose::STANDARD
        .decode(text)
        .is_ok_and(|bytes| bytes.len() >= 8)
}

fn looks_like_url_encoded(text: &str) -> bool {
    text.as_bytes()
        .windows(3)
        .filter(|window| {
            window[0] == b'%' && window[1].is_ascii_hexdigit() && window[2].is_ascii_hexdigit()
        })
        .count()
        >= 2
}

fn looks_like_json(text: &str) -> bool {
    let bytes = text.as_bytes();
    matches!(bytes.first(), Some(b'{' | b'['))
        && matches!(bytes.last(), Some(b'}' | b']'))
        && serde_json::from_str::<serde_json::Value>(text).is_ok()
}

fn looks_like_url(text: &str) -> bool {
    if text.chars().any(char::is_whitespace) {
        return false;
    }
    let Some(rest) = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))
    else {
        return false;
    };
    !rest.is_empty()
}

fn looks_like_timestamp(text: &str) -> bool {
    let digits = text.len();
    text.chars().all(|c| c.is_ascii_digit()) && (digits == 10 || digits == 13)
}

fn looks_like_hash(text: &str) -> bool {
    if !text.chars().all(|c| c.is_ascii_hexdigit()) {
        return false;
    }
    matches!(text.len(), 32 | 40 | 56 | 64 | 96 | 128)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(raw: &str) -> Vec<&'static str> {
        detect(raw).into_iter().map(|d| d.tool_id).collect()
    }

    #[test]
    fn detects_json_first_for_object() {
        let result = detect(r#"{"a":1}"#);
        assert_eq!(result[0].tool_id, "json_formatter");
        assert_eq!(result[0].reason, "chrome.detect.reason_json");
    }

    #[test]
    fn detects_jwt() {
        let token = "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxIn0.c2ln";
        assert!(ids(token).contains(&"jwt_parser"));
    }

    #[test]
    fn detects_timestamp_and_hash_but_not_both() {
        assert_eq!(ids("1700000000"), vec!["timestamp_converter"]);
        // 纯 hex 摘要同时也满足宽松 Base64 判定（与 TS 版一致），高置信项排第一。
        assert_eq!(
            ids("d41d8cd98f00b204e9800998ecf8427e")[0],
            "hash_calculator"
        );
    }

    #[test]
    fn detects_pem_and_public_key() {
        let cert = "-----BEGIN CERTIFICATE-----\nMIIB\n-----END CERTIFICATE-----";
        assert_eq!(ids(cert), vec!["certificate_decoder"]);
        let key = "-----BEGIN PUBLIC KEY-----\nMIIB\n-----END PUBLIC KEY-----";
        assert_eq!(ids(key), vec!["public_key_decoder"]);
    }

    #[test]
    fn ignores_plain_text_and_empty() {
        assert_eq!(detect("hello world").len(), 0);
        assert_eq!(detect("   ").len(), 0);
    }

    #[test]
    fn caps_results_at_three() {
        let json_base64 = r#"{"a":1}"#;
        assert!(detect(json_base64).len() <= MAX_RESULTS);
    }
}
