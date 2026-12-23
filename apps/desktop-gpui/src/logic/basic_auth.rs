//! Basic Auth：`user:password` ↔ `Basic <base64>`（RFC 7617）。

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

/// 生成 `Basic <base64>`；UTF-8 用户名/密码都支持。
pub fn encode(user: &str, password: &str) -> String {
    let raw = format!("{user}:{password}");
    format!("Basic {}", STANDARD.encode(raw.as_bytes()))
}

#[derive(Debug, PartialEq, Eq)]
pub struct Decoded {
    pub user: String,
    pub password: String,
}

/// 剥去大小写不敏感、任意空白的 `Basic` 认证方案前缀。
fn strip_basic_scheme(input: &str) -> Option<&str> {
    let scheme = input.get(..5)?;
    if !scheme.eq_ignore_ascii_case("basic") {
        return None;
    }
    let rest = &input[5..];
    let first = rest.chars().next()?;
    if !first.is_whitespace() {
        return None;
    }
    let value = rest.trim_start();
    (!value.is_empty()).then_some(value)
}

/// 解码 Authorization 头、裸 base64 或明文 `user:password`。
pub fn decode(input: &str) -> Result<Decoded, &'static str> {
    let trimmed = input.trim();
    let value = strip_basic_scheme(trimmed).unwrap_or(trimmed);

    let decoded = if value.contains(':') {
        value.to_string()
    } else {
        let cleaned: String = value.chars().filter(|ch| !ch.is_whitespace()).collect();
        let padding = (4 - cleaned.len() % 4) % 4;
        let padded = format!("{cleaned}{}", "=".repeat(padding));
        let bytes = STANDARD
            .decode(padded.as_bytes())
            .map_err(|_| "invalid base64")?;
        String::from_utf8_lossy(&bytes).into_owned()
    };

    let (user, password) = decoded
        .split_once(':')
        .ok_or("decoded value has no user:password separator")?;
    Ok(Decoded {
        user: user.to_string(),
        password: password.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_uses_basic_prefix() {
        assert_eq!(encode("user", "pass"), "Basic dXNlcjpwYXNz");
    }

    #[test]
    fn decode_accepts_header_base64_and_plaintext() {
        let expected = Decoded {
            user: "user".into(),
            password: "pass".into(),
        };
        assert_eq!(decode("Basic dXNlcjpwYXNz").unwrap(), expected);
        assert_eq!(decode("BASIC dXNlcjpwYXNz").unwrap(), expected);
        assert_eq!(decode("Basic\tdXNlcjpwYXNz").unwrap(), expected);
        assert_eq!(decode("dXNlcjpwYXNz").unwrap(), expected);
        let plain = decode("user:pass").unwrap();
        assert_eq!(plain.user, "user");
        assert_eq!(plain.password, "pass");
    }

    #[test]
    fn decode_rejects_invalid() {
        assert!(decode("!!!").is_err());
        assert!(decode("Basic dXNlcg==").is_err());
    }
}
