//! AES-256-GCM 文本加解密（自包含 Base64 信封）。
//!
//! 信封布局与前端一致：`base64(iv(12) + [salt(16)] + ciphertext+tag(16))`；
//! 口令模式用 PBKDF2-SHA256 100,000 次派生，原始密钥模式必须是 256-bit。

use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Nonce};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use rand::RngCore;
use rand::rngs::OsRng;

const IV_BYTES: usize = 12;
const SALT_BYTES: usize = 16;
const TAG_BYTES: usize = 16;
const PBKDF2_ITERATIONS: u32 = 100_000;

/// base64 / base64url 解码（容忍无填充）。
pub fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let normalized = input.trim().replace('-', "+").replace('_', "/");
    let padding = (4 - normalized.len() % 4) % 4;
    let padded = format!("{normalized}{}", "=".repeat(padding));
    STANDARD.decode(padded).map_err(|error| error.to_string())
}

/// 解析 256-bit 原始密钥：hex（64 字符）或 base64（44 字符）。
pub fn parse_raw_key(input: &str) -> Result<[u8; 32], String> {
    let trimmed = input.trim();
    let bytes =
        if trimmed.chars().all(|ch| ch.is_ascii_hexdigit()) && trimmed.len().is_multiple_of(2) {
            hex_decode(trimmed)?
        } else {
            decode_base64(trimmed)?
        };
    bytes
        .try_into()
        .map_err(|_| "key must be 256-bit (64 hex chars or 44 base64 chars)".to_string())
}

fn hex_decode(input: &str) -> Result<Vec<u8>, String> {
    (0..input.len())
        .step_by(2)
        .map(|index| {
            u8::from_str_radix(&input[index..index + 2], 16).map_err(|error| error.to_string())
        })
        .collect()
}

fn derive_key(passphrase: &str, salt: &[u8]) -> [u8; 32] {
    let mut key = [0_u8; 32];
    pbkdf2::pbkdf2_hmac::<sha2::Sha256>(passphrase.as_bytes(), salt, PBKDF2_ITERATIONS, &mut key);
    key
}

fn cipher(key: &[u8; 32]) -> Result<Aes256Gcm, String> {
    Aes256Gcm::new_from_slice(key).map_err(|error| error.to_string())
}

pub fn encrypt(plaintext: &str, key_source: &str, use_passphrase: bool) -> Result<String, String> {
    if key_source.is_empty() {
        return Err("empty key".to_string());
    }
    let mut iv = [0_u8; IV_BYTES];
    OsRng.fill_bytes(&mut iv);
    let mut salt = [0_u8; SALT_BYTES];
    let key = if use_passphrase {
        OsRng.fill_bytes(&mut salt);
        derive_key(key_source, &salt)
    } else {
        parse_raw_key(key_source)?
    };
    let encrypted = cipher(&key)?
        .encrypt(Nonce::from_slice(&iv), plaintext.as_bytes())
        .map_err(|error| error.to_string())?;
    let mut envelope = Vec::with_capacity(IV_BYTES + SALT_BYTES + encrypted.len());
    envelope.extend_from_slice(&iv);
    if use_passphrase {
        envelope.extend_from_slice(&salt);
    }
    envelope.extend_from_slice(&encrypted);
    Ok(STANDARD.encode(envelope))
}

pub fn decrypt(
    envelope_text: &str,
    key_source: &str,
    use_passphrase: bool,
) -> Result<String, String> {
    if key_source.is_empty() {
        return Err("empty key".to_string());
    }
    let envelope = decode_base64(envelope_text)?;
    if envelope.len() < IV_BYTES + TAG_BYTES {
        return Err("ciphertext too short".to_string());
    }
    let iv = &envelope[..IV_BYTES];
    let (salt, ciphertext) = if use_passphrase {
        if envelope.len() < IV_BYTES + SALT_BYTES + TAG_BYTES {
            return Err("ciphertext too short for passphrase mode".to_string());
        }
        (
            Some(&envelope[IV_BYTES..IV_BYTES + SALT_BYTES]),
            &envelope[IV_BYTES + SALT_BYTES..],
        )
    } else {
        (None, &envelope[IV_BYTES..])
    };
    let key = match salt {
        Some(salt) => derive_key(key_source, salt),
        None => parse_raw_key(key_source)?,
    };
    let plaintext = cipher(&key)?
        .decrypt(Nonce::from_slice(iv), ciphertext)
        .map_err(|_| "decryption failed: key mismatch".to_string())?;
    String::from_utf8(plaintext).map_err(|error| error.to_string())
}

/// 供调用方生成随机 256-bit hex 密钥。
#[cfg(test)]
pub fn random_key_hex() -> String {
    use std::fmt::Write as _;
    let mut key = [0_u8; 32];
    OsRng.fill_bytes(&mut key);
    key.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn passphrase_roundtrip() {
        let envelope = encrypt("hello 世界", "secret", true).unwrap();
        assert_eq!(decrypt(&envelope, "secret", true).unwrap(), "hello 世界");
    }

    #[test]
    fn raw_key_roundtrip_hex_and_base64() {
        let key = random_key_hex();
        let envelope = encrypt("payload", &key, false).unwrap();
        assert_eq!(decrypt(&envelope, &key, false).unwrap(), "payload");
        let bytes = hex_decode(&key).unwrap();
        let b64 = STANDARD.encode(bytes);
        assert_eq!(decrypt(&envelope, &b64, false).unwrap(), "payload");
    }

    #[test]
    fn wrong_key_fails() {
        let envelope = encrypt("payload", "right", true).unwrap();
        assert!(decrypt(&envelope, "wrong", true).is_err());
    }

    #[test]
    fn rejects_short_or_invalid_envelopes() {
        assert!(decrypt("AAAA", "k", false).is_err());
        assert!(encrypt("x", "", false).is_err());
    }
}
