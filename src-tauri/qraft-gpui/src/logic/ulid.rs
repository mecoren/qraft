//! ULID：48bit 毫秒时间戳 + 80bit 随机，Crockford Base32（26 字符）。

use rand::RngCore;
use rand::rngs::OsRng;
use std::time::{SystemTime, UNIX_EPOCH};

const ENCODING: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// 生成 ULID；`now_ms` 由调用方注入（测试可控）。
pub fn generate_at(now_ms: u64) -> String {
    let mut output = [b'0'; 26];
    let mut time = now_ms;
    for index in (0..10).rev() {
        output[index] = ENCODING[(time & 31) as usize];
        time /= 32;
    }
    let mut random = [0_u8; 16];
    OsRng.fill_bytes(&mut random);
    for (offset, byte) in random.iter().enumerate() {
        output[10 + offset] = ENCODING[(byte & 31) as usize];
    }
    String::from_utf8(output.to_vec()).unwrap_or_default()
}

pub fn generate() -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
        });
    generate_at(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ulid_has_26_crockford_characters() {
        let ulid = generate_at(1_700_000_000_000);
        assert_eq!(ulid.len(), 26);
        assert!(ulid.chars().all(|ch| ENCODING.contains(&(ch as u8))));
    }

    #[test]
    fn timestamp_prefix_encodes_time() {
        assert!(generate_at(0).starts_with("0000000000"));
        let later = generate_at(1_700_000_000_000);
        assert!(later.as_str() > "0000000000");
    }

    #[test]
    fn ids_differ() {
        assert_ne!(generate(), generate());
    }
}
