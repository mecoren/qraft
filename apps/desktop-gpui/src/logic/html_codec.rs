//! HTML 文本编码/解码（与 TS `html-codec-utils.ts` 同语义）。
//!
//! - minimal：仅 `& < > " '`
//! - nonAscii：minimal + 所有非 ASCII 字符转数字实体
//! - all：命名实体优先，其余非空白字符全部转数字实体

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Minimal,
    NonAscii,
    All,
}

const NAMED: &[(&str, char)] = &[
    ("amp", '&'),
    ("lt", '<'),
    ("gt", '>'),
    ("quot", '"'),
    ("apos", '\''),
    ("nbsp", '\u{00a0}'),
    ("copy", '\u{00a9}'),
    ("reg", '\u{00ae}'),
    ("trade", '\u{2122}'),
    ("hellip", '\u{2026}'),
    ("mdash", '\u{2014}'),
    ("ndash", '\u{2013}'),
    ("lsquo", '\u{2018}'),
    ("rsquo", '\u{2019}'),
    ("ldquo", '\u{201c}'),
    ("rdquo", '\u{201d}'),
    ("bull", '\u{2022}'),
    ("dagger", '\u{2020}'),
    ("permil", '\u{2030}'),
    ("larr", '\u{2190}'),
    ("uarr", '\u{2191}'),
    ("rarr", '\u{2192}'),
    ("darr", '\u{2193}'),
    ("harr", '\u{2194}'),
    ("infin", '\u{221e}'),
    ("ne", '\u{2260}'),
    ("le", '\u{2264}'),
    ("ge", '\u{2265}'),
    ("plusmn", '\u{00b1}'),
    ("times", '\u{00d7}'),
    ("divide", '\u{00f7}'),
    ("deg", '\u{00b0}'),
    ("micro", '\u{00b5}'),
    ("para", '\u{00b6}'),
    ("sect", '\u{00a7}'),
    ("middot", '\u{00b7}'),
    ("laquo", '\u{00ab}'),
    ("raquo", '\u{00bb}'),
    ("frac12", '\u{00bd}'),
    ("frac14", '\u{00bc}'),
    ("frac34", '\u{00be}'),
    ("sup1", '\u{00b9}'),
    ("sup2", '\u{00b2}'),
    ("sup3", '\u{00b3}'),
    ("euro", '\u{20ac}'),
    ("pound", '\u{00a3}'),
    ("yen", '\u{00a5}'),
    ("cent", '\u{00a2}'),
    ("iexcl", '\u{00a1}'),
    ("iquest", '\u{00bf}'),
    ("szlig", '\u{00df}'),
    ("agrave", '\u{00e0}'),
    ("aacute", '\u{00e1}'),
    ("eacute", '\u{00e9}'),
    ("egrave", '\u{00e8}'),
    ("ugrave", '\u{00f9}'),
    ("uacute", '\u{00fa}'),
    ("ccedil", '\u{00e7}'),
    ("auml", '\u{00e4}'),
    ("ouml", '\u{00f6}'),
    ("uuml", '\u{00fc}'),
    ("Alpha", '\u{0391}'),
    ("Beta", '\u{0392}'),
    ("Gamma", '\u{0393}'),
    ("Delta", '\u{0394}'),
    ("Omega", '\u{03a9}'),
    ("alpha", '\u{03b1}'),
    ("beta", '\u{03b2}'),
    ("gamma", '\u{03b3}'),
    ("delta", '\u{03b4}'),
    ("omega", '\u{03c9}'),
    ("pi", '\u{03c0}'),
];

fn named_entity(ch: char) -> Option<&'static str> {
    NAMED
        .iter()
        .find_map(|(name, value)| (*value == ch).then_some(*name))
}

fn numeric_entity(ch: char) -> String {
    let cp = ch as u32;
    if cp > 0xffff {
        format!("&#x{cp:X};")
    } else {
        format!("&#{cp};")
    }
}

pub fn encode(input: &str, mode: Mode) -> String {
    let mut output = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#39;"),
            _ => match mode {
                Mode::Minimal => output.push(ch),
                Mode::NonAscii => {
                    if ch.is_ascii() {
                        output.push(ch);
                    } else {
                        output.push_str(&numeric_entity(ch));
                    }
                }
                Mode::All => {
                    if ch.is_ascii_whitespace() {
                        output.push(ch);
                    } else if let Some(name) = named_entity(ch) {
                        output.push('&');
                        output.push_str(name);
                        output.push(';');
                    } else {
                        output.push_str(&numeric_entity(ch));
                    }
                }
            },
        }
    }
    output
}

pub fn decode(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut output = String::with_capacity(input.len());
    let mut index = 0;
    while index < chars.len() {
        if chars[index] != '&' {
            output.push(chars[index]);
            index += 1;
            continue;
        }
        let start = index;
        let mut end = index + 1;
        while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '#') {
            end += 1;
        }
        if end == index + 1 {
            output.push('&');
            index += 1;
            continue;
        }
        let terminated = end < chars.len() && chars[end] == ';';
        let body: String = chars[index + 1..end].iter().collect();
        let replacement = body
            .strip_prefix("#x")
            .or_else(|| body.strip_prefix("#X"))
            .map_or_else(
                || {
                    body.strip_prefix('#').map_or_else(
                        || {
                            NAMED
                                .iter()
                                .find_map(|(name, value)| (*name == body).then_some(*value))
                        },
                        |decimal| decimal.parse::<u32>().ok().and_then(char::from_u32),
                    )
                },
                |hex| u32::from_str_radix(hex, 16).ok().and_then(char::from_u32),
            );
        match replacement {
            Some(ch) => {
                output.push(ch);
                index = if terminated { end + 1 } else { end };
            }
            None if body.starts_with('#') => {
                output.push('\u{fffd}');
                index = if terminated { end + 1 } else { end };
            }
            None => {
                output.push_str(&chars[start..end].iter().collect::<String>());
                index = end;
            }
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimal_escapes_only_required_characters() {
        assert_eq!(
            encode("<a href=\"x\">&'</a>", Mode::Minimal),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;&lt;/a&gt;"
        );
    }

    #[test]
    fn non_ascii_output_is_pure_ascii() {
        let encoded = encode("中文 café", Mode::NonAscii);
        assert!(encoded.is_ascii());
        assert_eq!(decode(&encoded), "中文 café");
    }

    #[test]
    fn all_mode_uses_named_entities_when_available() {
        let encoded = encode("©€A", Mode::All);
        assert!(encoded.contains("&copy;"));
        assert!(encoded.contains("&euro;"));
        assert!(encoded.contains("&#65;"));
    }

    #[test]
    fn decode_supports_numeric_and_named_entities() {
        assert_eq!(decode("A&#66;&#x43;&amp;&copy;"), "ABC&©");
        assert_eq!(decode("&unknown;"), "&unknown;");
        assert_eq!(decode("&#xD800;"), "\u{fffd}");
    }

    #[test]
    fn greek_entities_decode_and_nbsp_escapes_in_all_mode() {
        assert_eq!(decode("&Alpha;&beta;&pi;&Omega;"), "ΑβπΩ");
        assert_eq!(encode("a\u{00a0}b", Mode::All), "&#97;&nbsp;&#98;");
        assert_eq!(decode("a&nbsp;b"), "a\u{00a0}b");
    }

    #[test]
    fn minimal_roundtrips() {
        let text = "a & b < c > d \"e\" 'f'";
        assert_eq!(decode(&encode(text, Mode::Minimal)), text);
    }
}
