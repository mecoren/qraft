//! 密码生成：分组保证 + Fisher-Yates 洗牌 + 熵估算（与 TS 实现同语义）。

use rand::RngCore;
use rand::rngs::OsRng;

const LOWER: &str = "abcdefghijklmnopqrstuvwxyz";
const UPPER: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &str = "0123456789";
pub const SYMBOLS: &str = "!@#$%^&*()-_=+[]{};:,.<>?/";
const AMBIGUOUS: &str = "Il1O0o";

#[allow(clippy::struct_excessive_bools)] // 选项就是四组字符集开关
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PasswordOptions {
    pub length: usize,
    pub lower: bool,
    pub upper: bool,
    pub digits: bool,
    pub symbols: bool,
    pub exclude_ambiguous: bool,
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: 16,
            lower: true,
            upper: true,
            digits: true,
            symbols: false,
            exclude_ambiguous: false,
        }
    }
}

impl PasswordOptions {
    /// 过滤易混淆字符后的实际字符池（生成与熵共用）。
    pub fn effective_pool(self) -> String {
        let mut pool = String::new();
        let groups = self.groups();
        for group in groups {
            pool.push_str(&group);
        }
        pool
    }

    /// 启用且非空的字符组；生成时每组至少取一个字符。
    pub fn groups(self) -> Vec<String> {
        let mut groups = Vec::new();
        for (enabled, chars) in [
            (self.lower, LOWER),
            (self.upper, UPPER),
            (self.digits, DIGITS),
            (self.symbols, SYMBOLS),
        ] {
            if !enabled {
                continue;
            }
            let filtered: String = if self.exclude_ambiguous {
                chars
                    .chars()
                    .filter(|ch| !AMBIGUOUS.contains(*ch))
                    .collect()
            } else {
                chars.to_string()
            };
            if !filtered.is_empty() {
                groups.push(filtered);
            }
        }
        groups
    }

    /// 信息熵（bit）；池为空时返回 0。
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_precision_loss,
        clippy::cast_sign_loss
    )]
    pub fn entropy(self) -> u32 {
        let pool = self.effective_pool().chars().count();
        if pool == 0 {
            return 0;
        }
        (self.length as f64 * (pool as f64).log2()).round() as u32
    }
}

/// 生成一个密码；未选择任何字符组时返回错误键。
pub fn generate(opts: PasswordOptions) -> Result<String, &'static str> {
    let groups = opts.groups();
    if groups.is_empty() {
        return Err("tools.password_generator.error_no_char_type");
    }
    let length = opts.length.clamp(4, 256);
    let mut rng = OsRng;
    let mut chars = Vec::with_capacity(length);
    for group in &groups {
        let group_chars: Vec<char> = group.chars().collect();
        let index = (rng.next_u32() as usize) % group_chars.len();
        chars.push(group_chars[index]);
    }
    let pool: Vec<char> = opts.effective_pool().chars().collect();
    while chars.len() < length {
        let index = (rng.next_u32() as usize) % pool.len();
        chars.push(pool[index]);
    }
    for i in (1..chars.len()).rev() {
        let j = (rng.next_u32() as usize) % (i + 1);
        chars.swap(i, j);
    }
    Ok(chars.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_password_contains_every_selected_group() {
        let opts = PasswordOptions {
            length: 32,
            lower: true,
            upper: true,
            digits: true,
            symbols: true,
            exclude_ambiguous: false,
        };
        let password = generate(opts).unwrap();
        assert_eq!(password.chars().count(), 32);
        for group in opts.groups() {
            assert!(
                password.chars().any(|ch| group.contains(ch)),
                "missing group {group}"
            );
        }
    }

    #[test]
    fn ambiguous_characters_are_excluded() {
        let opts = PasswordOptions {
            length: 64,
            exclude_ambiguous: true,
            digits: true,
            ..PasswordOptions::default()
        };
        let password = generate(opts).unwrap();
        assert!(!password.chars().any(|ch| AMBIGUOUS.contains(ch)));
    }

    #[test]
    fn empty_pool_is_an_error() {
        let opts = PasswordOptions {
            lower: false,
            upper: false,
            digits: false,
            symbols: false,
            ..PasswordOptions::default()
        };
        assert_eq!(
            generate(opts),
            Err("tools.password_generator.error_no_char_type")
        );
        assert_eq!(opts.entropy(), 0);
    }

    #[test]
    fn entropy_uses_filtered_pool() {
        let full = PasswordOptions::default();
        let filtered = PasswordOptions {
            exclude_ambiguous: true,
            ..PasswordOptions::default()
        };
        assert!(filtered.entropy() < full.entropy());
    }
}
