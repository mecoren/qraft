//! NanoID：拒绝采样消除模偏差（与 nanoid 官方算法同语义）。

use rand::RngCore;
use rand::rngs::OsRng;

pub const DEFAULT_ALPHABET: &str =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789_-";
pub const DEFAULT_SIZE: usize = 21;

/// 校验字母表：2..=255 且无重复字符。
pub fn validate_alphabet(alphabet: &str) -> bool {
    let count = alphabet.chars().count();
    if !(2..=255).contains(&count) {
        return false;
    }
    let mut chars: Vec<char> = alphabet.chars().collect();
    chars.sort_unstable();
    chars.dedup();
    chars.len() == count
}

/// 生成一个 `NanoID`；非法参数回退默认值（与 TS 实现一致）。
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss
)]
pub fn generate(size: usize, alphabet: &str) -> String {
    let len = if size == 0 { DEFAULT_SIZE } else { size };
    let chars: Vec<char> = if validate_alphabet(alphabet) {
        alphabet.chars().collect()
    } else {
        DEFAULT_ALPHABET.chars().collect()
    };
    let mask = (2_u32 << (chars.len() as u32 - 1).ilog2().saturating_sub(0)) - 1;
    let step = (1.6 * f64::from(mask) * len as f64 / chars.len() as f64).ceil() as usize;
    let mut rng = OsRng;
    let mut output = String::with_capacity(len);
    let mut bytes = vec![0_u8; step.max(1)];
    while output.chars().count() < len {
        rng.fill_bytes(&mut bytes);
        for byte in &bytes {
            if output.chars().count() >= len {
                break;
            }
            let index = u32::from(*byte) & mask;
            if (index as usize) < chars.len() {
                output.push(chars[index as usize]);
            }
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_id_has_requested_length_and_alphabet() {
        let id = generate(DEFAULT_SIZE, DEFAULT_ALPHABET);
        assert_eq!(id.chars().count(), DEFAULT_SIZE);
        assert!(id.chars().all(|ch| DEFAULT_ALPHABET.contains(ch)));
    }

    #[test]
    fn custom_alphabet_is_respected() {
        let id = generate(32, "ab");
        assert_eq!(id.chars().count(), 32);
        assert!(id.chars().all(|ch| ch == 'a' || ch == 'b'));
    }

    #[test]
    fn invalid_alphabet_falls_back() {
        assert!(!validate_alphabet("aa"));
        assert!(!validate_alphabet("a"));
        let id = generate(8, "aa");
        assert_eq!(id.chars().count(), 8);
        assert!(id.chars().all(|ch| DEFAULT_ALPHABET.contains(ch)));
    }
}
