//! 进制转换：2..=36 任意精度、位宽零填充/二补码、分组格式。
//!
//! 语义与 TS `NumberBaseConverter.tsx` 的 `parseInBase` / `formatInBase` 一致。

use num_bigint::{BigInt, Sign};
use num_traits::{One, Signed, Zero};

pub const BASES: &[u32] = &[16, 10, 8, 2];

#[derive(Debug, PartialEq, Eq)]
pub struct ParseError {
    pub key: &'static str,
    pub base: u32,
}

impl ParseError {
    pub const fn empty() -> Self {
        Self {
            key: "tools.number_base_converter.error_empty_input",
            base: 0,
        }
    }

    pub const fn invalid(base: u32) -> Self {
        Self {
            key: "tools.number_base_converter.error_invalid_digit",
            base,
        }
    }
}

/// 解析任意进制数字；允许空白、`_`、`,` 分隔与正负号。
pub fn parse(input: &str, base: u32) -> Result<BigInt, ParseError> {
    if !(2..=36).contains(&base) {
        return Err(ParseError::invalid(base));
    }
    let mut text: String = input
        .trim()
        .chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '_' && *ch != ',')
        .collect();
    if text.is_empty() {
        return Err(ParseError::empty());
    }
    let negative = text.starts_with('-');
    if negative || text.starts_with('+') {
        text.remove(0);
    }
    let prefix = match base {
        2 => Some("0b"),
        8 => Some("0o"),
        16 => Some("0x"),
        _ => None,
    };
    if let Some(prefix) = prefix
        && text.to_ascii_lowercase().starts_with(prefix)
    {
        text.drain(..2);
    }
    if text.is_empty() {
        return Err(ParseError::empty());
    }

    let big_base = BigInt::from(base);
    let mut value = BigInt::zero();
    for ch in text.chars() {
        let digit = ch.to_digit(36).ok_or_else(|| ParseError::invalid(base))?;
        if digit >= base {
            return Err(ParseError::invalid(base));
        }
        value = value * &big_base + BigInt::from(digit);
    }
    Ok(if negative { -value } else { value })
}

/// 按位宽与进制格式化；`width = 0` 表示不限。
pub fn format(value: &BigInt, base: u32, grouped: bool, width: u32) -> String {
    let negative = value.sign() == Sign::Minus;
    let limit = if width > 0 {
        Some(BigInt::one() << width)
    } else {
        None
    };
    let use_twos = width > 0 && base != 10 && negative;
    let magnitude = if use_twos {
        let modulus = BigInt::one() << width;
        ((value % &modulus) + &modulus) % &modulus
    } else {
        value.abs()
    };

    let mut digits = magnitude.to_str_radix(base);
    if base == 16 {
        digits = digits.to_uppercase();
    }
    if let Some(limit) = &limit
        && base != 10
        && magnitude < *limit
    {
        let count = digit_count(base, width);
        if digits.len() < count {
            digits = format!("{}{}", "0".repeat(count - digits.len()), digits);
        }
    }
    if grouped {
        digits = group(&digits, base);
    }
    let sign = negative && !use_twos;
    if sign { format!("-{digits}") } else { digits }
}

/// 正值是否超出位宽（用于 UI 提示）。
pub fn overflow(value: &BigInt, width: u32) -> bool {
    width > 0 && value.sign() != Sign::Minus && *value >= (BigInt::one() << width)
}

fn digit_count(base: u32, width: u32) -> usize {
    let limit = BigInt::one() << width;
    let mut capacity = BigInt::from(base);
    let mut count = 1;
    while capacity < limit {
        capacity *= base;
        count += 1;
    }
    count
}

fn group(digits: &str, base: u32) -> String {
    let (size, separator) = if base == 10 { (3, ",") } else { (4, " ") };
    let chars: Vec<char> = digits.chars().collect();
    let mut chunks = Vec::new();
    let mut end = chars.len();
    while end > 0 {
        let start = end.saturating_sub(size);
        chunks.push(chars[start..end].iter().collect::<String>());
        end = start;
    }
    chunks.reverse();
    chunks.join(separator)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn big(value: i64) -> BigInt {
        BigInt::from(value)
    }

    #[test]
    fn parses_bases_and_prefixes() {
        assert_eq!(parse("255", 10).unwrap(), big(255));
        assert_eq!(parse("0xFF", 16).unwrap(), big(255));
        assert_eq!(parse("ff", 16).unwrap(), big(255));
        assert_eq!(parse("0b1010", 2).unwrap(), big(10));
        assert_eq!(parse("0o17", 8).unwrap(), big(15));
        assert_eq!(parse("zz", 36).unwrap(), big(1295));
        assert_eq!(parse("-hello", 36).unwrap(), big(-29_234_652));
    }

    #[test]
    fn parses_separators_and_signs() {
        assert_eq!(parse("12_345,678", 10).unwrap(), big(12_345_678));
        assert_eq!(parse("1 2345 6789", 10).unwrap(), big(123_456_789));
        assert_eq!(parse("+42", 10).unwrap(), big(42));
    }

    #[test]
    fn invalid_inputs_report_keys() {
        assert_eq!(parse("", 10).unwrap_err().key, ParseError::empty().key);
        assert_eq!(parse("2", 2).unwrap_err().base, 2);
        assert_eq!(parse("g", 16).unwrap_err().base, 16);
        assert_eq!(parse("1", 1).unwrap_err().base, 1);
    }

    #[test]
    fn formats_grouping_and_padding() {
        assert_eq!(format(&big(1_234_567), 10, true, 0), "1,234,567");
        assert_eq!(format(&big(255), 16, true, 0), "FF");
        assert_eq!(format(&big(255), 16, true, 16), "00FF");
        assert_eq!(format(&big(23), 2, true, 0), "1 0111");
    }

    #[test]
    fn formats_twos_complement_and_overflow() {
        assert_eq!(format(&big(42), 2, false, 8), "00101010");
        assert_eq!(format(&big(42), 16, false, 16), "002A");
        assert_eq!(format(&big(-1), 2, false, 8), "11111111");
        assert_eq!(format(&big(-1), 16, false, 32), "FFFFFFFF");
        assert_eq!(format(&big(-2), 8, false, 8), "376");
        assert_eq!(format(&big(-1), 10, false, 8), "-1");
        assert_eq!(format(&big(300), 16, false, 8), "12C");
        assert_eq!(format(&big(300), 10, false, 8), "300");
        assert!(overflow(&big(300), 8));
        assert!(!overflow(&big(255), 8));
    }
}
