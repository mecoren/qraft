//! CSS 颜色解析与行内颜色装饰器扫描。
//!
//! 解析部分移植自 rscode `workbench/editor_view/css_color.rs`（Apache-2.0）：
//! hex（#rgb/#rgba/#rrggbb/#rrggbbaa）、rgb()/rgba()、hsl()/hsla() 的逗号与空格
//! 语法、命名颜色与 transparent；`color_decorators` 扫描一行里的显式颜色字面量。

#![allow(
    clippy::unreadable_literal,
    clippy::many_single_char_names,
    clippy::suboptimal_flops,
    clippy::cast_lossless,
    clippy::assert_is_empty
)]

use std::ops::Range;

/// 解析后的 RGBA 颜色（各通道 0..1）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Rgba {
    /// 转 `#rrggbb` 字符串（忽略 alpha）。
    #[must_use]
    pub fn to_hex(self) -> String {
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        format!(
            "#{:02x}{:02x}{:02x}",
            channel(self.r),
            channel(self.g),
            channel(self.b)
        )
    }
}

fn parse_hex(css: &str) -> Option<Rgba> {
    let hex = css.strip_prefix('#')?;
    if hex.is_empty() || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let channel = |start: usize, len: usize| -> Option<f32> {
        let part = hex.get(start..start + len)?;
        let value = u32::from_str_radix(part, 16).ok()?;
        let value = if len == 1 { value * 17 } else { value };
        Some(value as f32 / 255.0)
    };
    match hex.len() {
        3 => Some(Rgba {
            r: channel(0, 1)?,
            g: channel(1, 1)?,
            b: channel(2, 1)?,
            a: 1.0,
        }),
        4 => Some(Rgba {
            r: channel(0, 1)?,
            g: channel(1, 1)?,
            b: channel(2, 1)?,
            a: channel(3, 1)?,
        }),
        6 => Some(Rgba {
            r: channel(0, 2)?,
            g: channel(2, 2)?,
            b: channel(4, 2)?,
            a: 1.0,
        }),
        8 => Some(Rgba {
            r: channel(0, 2)?,
            g: channel(2, 2)?,
            b: channel(4, 2)?,
            a: channel(6, 2)?,
        }),
        _ => None,
    }
}

fn from_hsla(h: f64, s: f64, l: f64, a: f64) -> Rgba {
    let hue = |p: f64, q: f64, mut t: f64| {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        match t {
            _ if t < 1.0 / 6.0 => p + (q - p) * 6.0 * t,
            _ if t < 1.0 / 2.0 => q,
            _ if t < 2.0 / 3.0 => p + (q - p) * (2.0 / 3.0 - t) * 6.0,
            _ => p,
        }
    };
    let h = h.clamp(0.0, 360.0).trunc() / 360.0;
    let (r, g, b) = if s == 0.0 {
        (l, l, l)
    } else {
        let q = if l < 0.5 {
            l * (1.0 + s)
        } else {
            l + s - l * s
        };
        let p = 2.0 * l - q;
        (
            hue(p, q, h + 1.0 / 3.0),
            hue(p, q, h),
            hue(p, q, h - 1.0 / 3.0),
        )
    };
    let byte = |value: f64| (value * 255.0).round() as f32 / 255.0;
    Rgba {
        r: byte(r),
        g: byte(g),
        b: byte(b),
        a: a as f32,
    }
}

pub fn css_color(css: &str) -> Option<Rgba> {
    let css = css.trim();
    if css.starts_with('#') {
        return parse_hex(css);
    }
    let lower = css.to_ascii_lowercase();
    if let Some((function, arguments)) = lower.strip_suffix(')').and_then(|css| css.split_once('('))
    {
        let (channels, alpha) = arguments_of(arguments)?;
        let alpha = match alpha {
            Some(alpha) => number(alpha, 1.)?.clamp(0., 1.),
            None => 1.,
        };
        return match (function.trim(), &channels[..]) {
            ("rgb" | "rgba", [r, g, b]) => Some(Rgba {
                r: number(r, 255.)?.clamp(0., 255.) / 255.,
                g: number(g, 255.)?.clamp(0., 255.) / 255.,
                b: number(b, 255.)?.clamp(0., 255.) / 255.,
                a: alpha,
            }),
            ("hsl" | "hsla", [h, s, l]) => Some(from_hsla(
                hue(h)? as f64,
                percent(s)? as f64,
                percent(l)? as f64,
                alpha as f64,
            )),
            _ => None,
        };
    }
    if lower == "transparent" {
        return Some(Rgba {
            r: 0.,
            g: 0.,
            b: 0.,
            a: 0.,
        });
    }
    let index = NAMED_COLORS
        .binary_search_by_key(&lower.as_str(), |(name, _)| name)
        .ok()?;
    let rgb = NAMED_COLORS[index].1;
    Some(Rgba {
        r: (rgb >> 16) as f32 / 255.,
        g: ((rgb >> 8) & 0xff) as f32 / 255.,
        b: (rgb & 0xff) as f32 / 255.,
        a: 1.,
    })
}

/// The three channels and the alpha of `1, 2, 3, 0.5`, `1 2 3 / 50%` or `1 2 3`.
fn arguments_of(arguments: &str) -> Option<(Vec<&str>, Option<&str>)> {
    let (channels, alpha) = match arguments.split_once('/') {
        Some((channels, alpha)) => (channels, Some(alpha.trim())),
        None => (arguments, None),
    };
    let mut channels: Vec<&str> = if channels.contains(',') {
        channels.split(',').map(str::trim).collect()
    } else {
        channels.split_whitespace().collect()
    };
    if alpha.is_none() && channels.len() == 4 {
        let alpha = channels.pop();
        return Some((channels, alpha));
    }
    (channels.len() == 3).then_some((channels, alpha))
}

/// A number, a percentage being of `whole`.
fn number(value: &str, whole: f32) -> Option<f32> {
    let number = match value.strip_suffix('%') {
        Some(percent) => percent.trim().parse::<f32>().ok()? / 100. * whole,
        None => value.trim().parse().ok()?,
    };
    number.is_finite().then_some(number)
}

fn percent(value: &str) -> Option<f32> {
    let value = value.strip_suffix('%').unwrap_or(value);
    Some(
        (value
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|value| value.is_finite())?
            / 100.)
            .clamp(0., 1.),
    )
}

/// A hue in degrees, from `deg`, `turn`, `rad`, `grad` or a plain number.
fn hue(value: &str) -> Option<f32> {
    let (number, factor) = [
        ("deg", 1.),
        ("grad", 0.9),
        ("rad", 180. / std::f32::consts::PI),
        ("turn", 360.),
    ]
    .iter()
    .find_map(|(unit, factor)| value.strip_suffix(unit).map(|number| (number, *factor)))
    .unwrap_or((value, 1.));
    Some(
        (number
            .trim()
            .parse::<f32>()
            .ok()
            .filter(|number| number.is_finite())?
            * factor)
            .rem_euclid(360.),
    )
}

/// CSS Color Module Level 4 named colors, sorted by name.
const NAMED_COLORS: [(&str, u32); 148] = [
    ("aliceblue", 0xf0f8ff),
    ("antiquewhite", 0xfaebd7),
    ("aqua", 0x00ffff),
    ("aquamarine", 0x7fffd4),
    ("azure", 0xf0ffff),
    ("beige", 0xf5f5dc),
    ("bisque", 0xffe4c4),
    ("black", 0x000000),
    ("blanchedalmond", 0xffebcd),
    ("blue", 0x0000ff),
    ("blueviolet", 0x8a2be2),
    ("brown", 0xa52a2a),
    ("burlywood", 0xdeb887),
    ("cadetblue", 0x5f9ea0),
    ("chartreuse", 0x7fff00),
    ("chocolate", 0xd2691e),
    ("coral", 0xff7f50),
    ("cornflowerblue", 0x6495ed),
    ("cornsilk", 0xfff8dc),
    ("crimson", 0xdc143c),
    ("cyan", 0x00ffff),
    ("darkblue", 0x00008b),
    ("darkcyan", 0x008b8b),
    ("darkgoldenrod", 0xb8860b),
    ("darkgray", 0xa9a9a9),
    ("darkgreen", 0x006400),
    ("darkgrey", 0xa9a9a9),
    ("darkkhaki", 0xbdb76b),
    ("darkmagenta", 0x8b008b),
    ("darkolivegreen", 0x556b2f),
    ("darkorange", 0xff8c00),
    ("darkorchid", 0x9932cc),
    ("darkred", 0x8b0000),
    ("darksalmon", 0xe9967a),
    ("darkseagreen", 0x8fbc8f),
    ("darkslateblue", 0x483d8b),
    ("darkslategray", 0x2f4f4f),
    ("darkslategrey", 0x2f4f4f),
    ("darkturquoise", 0x00ced1),
    ("darkviolet", 0x9400d3),
    ("deeppink", 0xff1493),
    ("deepskyblue", 0x00bfff),
    ("dimgray", 0x696969),
    ("dimgrey", 0x696969),
    ("dodgerblue", 0x1e90ff),
    ("firebrick", 0xb22222),
    ("floralwhite", 0xfffaf0),
    ("forestgreen", 0x228b22),
    ("fuchsia", 0xff00ff),
    ("gainsboro", 0xdcdcdc),
    ("ghostwhite", 0xf8f8ff),
    ("gold", 0xffd700),
    ("goldenrod", 0xdaa520),
    ("gray", 0x808080),
    ("green", 0x008000),
    ("greenyellow", 0xadff2f),
    ("grey", 0x808080),
    ("honeydew", 0xf0fff0),
    ("hotpink", 0xff69b4),
    ("indianred", 0xcd5c5c),
    ("indigo", 0x4b0082),
    ("ivory", 0xfffff0),
    ("khaki", 0xf0e68c),
    ("lavender", 0xe6e6fa),
    ("lavenderblush", 0xfff0f5),
    ("lawngreen", 0x7cfc00),
    ("lemonchiffon", 0xfffacd),
    ("lightblue", 0xadd8e6),
    ("lightcoral", 0xf08080),
    ("lightcyan", 0xe0ffff),
    ("lightgoldenrodyellow", 0xfafad2),
    ("lightgray", 0xd3d3d3),
    ("lightgreen", 0x90ee90),
    ("lightgrey", 0xd3d3d3),
    ("lightpink", 0xffb6c1),
    ("lightsalmon", 0xffa07a),
    ("lightseagreen", 0x20b2aa),
    ("lightskyblue", 0x87cefa),
    ("lightslategray", 0x778899),
    ("lightslategrey", 0x778899),
    ("lightsteelblue", 0xb0c4de),
    ("lightyellow", 0xffffe0),
    ("lime", 0x00ff00),
    ("limegreen", 0x32cd32),
    ("linen", 0xfaf0e6),
    ("magenta", 0xff00ff),
    ("maroon", 0x800000),
    ("mediumaquamarine", 0x66cdaa),
    ("mediumblue", 0x0000cd),
    ("mediumorchid", 0xba55d3),
    ("mediumpurple", 0x9370db),
    ("mediumseagreen", 0x3cb371),
    ("mediumslateblue", 0x7b68ee),
    ("mediumspringgreen", 0x00fa9a),
    ("mediumturquoise", 0x48d1cc),
    ("mediumvioletred", 0xc71585),
    ("midnightblue", 0x191970),
    ("mintcream", 0xf5fffa),
    ("mistyrose", 0xffe4e1),
    ("moccasin", 0xffe4b5),
    ("navajowhite", 0xffdead),
    ("navy", 0x000080),
    ("oldlace", 0xfdf5e6),
    ("olive", 0x808000),
    ("olivedrab", 0x6b8e23),
    ("orange", 0xffa500),
    ("orangered", 0xff4500),
    ("orchid", 0xda70d6),
    ("palegoldenrod", 0xeee8aa),
    ("palegreen", 0x98fb98),
    ("paleturquoise", 0xafeeee),
    ("palevioletred", 0xdb7093),
    ("papayawhip", 0xffefd5),
    ("peachpuff", 0xffdab9),
    ("peru", 0xcd853f),
    ("pink", 0xffc0cb),
    ("plum", 0xdda0dd),
    ("powderblue", 0xb0e0e6),
    ("purple", 0x800080),
    ("rebeccapurple", 0x663399),
    ("red", 0xff0000),
    ("rosybrown", 0xbc8f8f),
    ("royalblue", 0x4169e1),
    ("saddlebrown", 0x8b4513),
    ("salmon", 0xfa8072),
    ("sandybrown", 0xf4a460),
    ("seagreen", 0x2e8b57),
    ("seashell", 0xfff5ee),
    ("sienna", 0xa0522d),
    ("silver", 0xc0c0c0),
    ("skyblue", 0x87ceeb),
    ("slateblue", 0x6a5acd),
    ("slategray", 0x708090),
    ("slategrey", 0x708090),
    ("snow", 0xfffafa),
    ("springgreen", 0x00ff7f),
    ("steelblue", 0x4682b4),
    ("tan", 0xd2b48c),
    ("teal", 0x008080),
    ("thistle", 0xd8bfd8),
    ("tomato", 0xff6347),
    ("turquoise", 0x40e0d0),
    ("violet", 0xee82ee),
    ("wheat", 0xf5deb3),
    ("white", 0xffffff),
    ("whitesmoke", 0xf5f5f5),
    ("yellow", 0xffff00),
    ("yellowgreen", 0x9acd32),
];

/// 一行中识别到的颜色字面量（字符列范围）。
#[derive(Clone, Debug, PartialEq)]
pub struct ColorDecorator {
    pub range: Range<usize>,
    pub color: Rgba,
    pub text: String,
}

/// 扫描一行中的 `#hex`、`rgb()/rgba()`、`hsl()/hsla()` 颜色字面量，最多返回 16 个。
/// 命名颜色不扫描，避免把普通标识符误判为颜色。
#[must_use]
pub fn color_decorators(line: &str) -> Vec<ColorDecorator> {
    let chars: Vec<char> = line.chars().collect();
    let is_word = |c: char| c.is_alphanumeric() || c == '_' || c == '-';
    let mut result = Vec::new();
    let mut index = 0;
    while index < chars.len() {
        let ch = chars[index];
        if ch == '#' && (index == 0 || !is_word(chars[index - 1])) {
            let mut hex_len = 0;
            while index + 1 + hex_len < chars.len()
                && hex_len < 8
                && chars[index + 1 + hex_len].is_ascii_hexdigit()
            {
                hex_len += 1;
            }
            let mut matched_end = None;
            for take in [8usize, 6, 4, 3] {
                if take <= hex_len {
                    let end = index + 1 + take;
                    let after_ok = end >= chars.len() || !is_word(chars[end]);
                    if after_ok {
                        let text: String = chars[index..end].iter().collect();
                        if let Some(color) = parse_hex(&text) {
                            result.push(ColorDecorator {
                                range: index..end,
                                color,
                                text,
                            });
                            matched_end = Some(end);
                            break;
                        }
                    }
                }
            }
            if let Some(end) = matched_end {
                index = end;
                if result.len() >= 16 {
                    break;
                }
                continue;
            }
        }
        if ch.is_ascii_alphabetic() && (index == 0 || !is_word(chars[index - 1])) {
            let prefix: String = chars[index..].iter().take(5).collect();
            let lower = prefix.to_ascii_lowercase();
            let prefix_len = if lower.starts_with("rgba(") || lower.starts_with("hsla(") {
                5
            } else if lower.starts_with("rgb(") || lower.starts_with("hsl(") {
                4
            } else {
                0
            };
            if prefix_len > 0 {
                let mut end = index + prefix_len;
                let mut depth = 1i32;
                while end < chars.len() && end - index < 64 {
                    match chars[end] {
                        '(' => depth += 1,
                        ')' => {
                            depth -= 1;
                            if depth == 0 {
                                end += 1;
                                break;
                            }
                        }
                        _ => {}
                    }
                    end += 1;
                }
                if depth == 0 {
                    let text: String = chars[index..end].iter().collect();
                    if let Some(color) = css_color(&text) {
                        result.push(ColorDecorator {
                            range: index..end,
                            color,
                            text,
                        });
                        index = end;
                        if result.len() >= 16 {
                            break;
                        }
                        continue;
                    }
                }
            }
        }
        index += 1;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn css_colors_parse() {
        assert_eq!(css_color("rgba(255, 0, 0, 0.5)").unwrap().a, 0.5);
        assert_eq!(css_color("#00ff00").unwrap().g, 1.0);
        assert_eq!(css_color("transparent").unwrap().a, 0.0);
        assert!(NAMED_COLORS.is_sorted_by_key(|(name, _)| *name));
        assert_eq!(
            css_color("Gold"),
            Some(Rgba {
                r: 1.0,
                g: 215.0 / 255.0,
                b: 0.0,
                a: 1.0
            })
        );
        let green = css_color("rgb(63 185 80 / 40%)").unwrap();
        assert_eq!((green.g, green.a), (185.0 / 255.0, 0.4));
        assert_eq!(css_color("hsl(280, 60%, 40%)"), parse_hex("#7a29a3"));
        assert_eq!(css_color("hsla(280deg 60% 40% / 0.5)").unwrap().a, 0.5);
        assert!(css_color("var(--vscode-editor-background)").is_none());
        assert!(css_color("notacolor").is_none());
        assert!(
            css_color("rgb(nan, 0, 0)").is_none()
                && css_color("hsl(inf, 0%, 0%)").is_none()
                && css_color("rgb(0 0 0 / nan)").is_none()
        );
        assert_eq!(parse_hex("#abc").unwrap().to_hex(), "#aabbcc");
        assert_eq!(parse_hex("#ff000080").unwrap().a, 128.0 / 255.0);
    }

    #[test]
    fn scans_color_literals_with_char_ranges() {
        let line = "let a = #3fb950; let b = rgba(1, 2, 3, 0.5); // #fff";
        let found = color_decorators(line);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].text, "#3fb950");
        assert_eq!(found[0].range, 8..15);
        assert_eq!(found[1].text, "rgba(1, 2, 3, 0.5)");
        let chars: Vec<char> = line.chars().collect();
        let second: String = chars[found[1].range.clone()].iter().collect();
        assert_eq!(second, found[1].text);
        assert_eq!(found[2].text, "#fff");
        assert!(
            !color_decorators("let color_name = redish;")
                .iter()
                .any(|c| c.text == "red")
        );
        assert!(color_decorators("#gggg").is_empty());
    }
}
