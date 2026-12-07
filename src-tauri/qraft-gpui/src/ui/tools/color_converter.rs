//! 颜色转换（GPUI 视图）：HEX / RGB / HSL / OKLCH 互转 + 最近 CSS 色名。
//!
//! 转换逻辑全部是本地纯函数（无 IPC、无异步），输入变化即时预览；OKLCH
//! 走 `OKLab` 线性矩阵而非近似色卡，保证 oklch→srgb 与浏览器结果一致。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]


use gpui::component::button::{Button, ButtonVariants};
use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

const FORMAT_LABELS: [&str; 4] = ["HEX", "RGB", "HSL", "OKLCH"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ColorFormat {
    Hex,
    Rgb,
    Hsl,
    Oklch,
}

impl ColorFormat {
    fn from_label(label: &str) -> Self {
        match label {
            "RGB" => Self::Rgb,
            "HSL" => Self::Hsl,
            "OKLCH" => Self::Oklch,
            _ => Self::Hex,
        }
    }
}

/// 颜色转换视图。视图本身不缓存转换结果，渲染时按输入与格式即时求值。
pub struct ColorConverterView {
    format: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    input: gpui::Entity<InputState>,
    _format_sub: Subscription,
    _input_sub: Subscription,
}

impl ColorConverterView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let format = cx.new(|cx| {
            SelectState::new(
                SearchableVec::new(FORMAT_LABELS.to_vec()),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.color_converter.input_placeholder"))
        });
        // Select / Input 只在自己的实体里维护状态；订阅后重绘 ToolView，
        // 渲染侧才能读到新的格式与输入值。
        let format_sub = cx.subscribe(
            &format,
            |_: &mut ToolView, _, _: &SelectEvent<SearchableVec<&'static str>>, cx| {
                cx.notify();
            },
        );
        let input_sub = cx.subscribe(&input, |_: &mut ToolView, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            format,
            input,
            _format_sub: format_sub,
            _input_sub: input_sub,
        }
    }

    fn format(&self, cx: &App) -> ColorFormat {
        self.format
            .read(cx)
            .selected_value()
            .copied()
            .map_or(ColorFormat::Hex, ColorFormat::from_label)
    }

    fn input_text(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }

    /// 当前输入的颜色；空白输入与非法输入都返回 `None`。
    fn parsed(&self, cx: &App) -> Option<Rgba> {
        let text = self.input_text(cx);
        parse_color(&text, self.format(cx))
    }

    fn result_lines(parsed: Rgba) -> Vec<(&'static str, String)> {
        vec![
            ("HEX", parsed.to_hex()),
            ("RGB", parsed.to_rgb_string()),
            ("HSL", parsed.to_hsl_string()),
            ("OKLCH", parsed.to_oklch_string()),
        ]
    }

    fn copy_all(&self, lang: Lang, cx: &mut Context<ToolView>) {
        let Some(parsed) = self.parsed(cx) else {
            return;
        };
        let mut text = String::new();
        for (label, value) in Self::result_lines(parsed) {
            text.push_str(label);
            text.push_str(": ");
            text.push_str(&value);
            text.push('\n');
        }
        text.push_str(i18n::t(lang, "tools.color_converter.nearest_name"));
        text.push_str(": ");
        text.push_str(parsed.nearest_name());
        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
    }

    #[allow(clippy::too_many_lines)] // 单一视图树
    pub fn render(&self, lang: Lang, window: &Window, cx: &Context<ToolView>) -> AnyElement {
        let theme = cx.theme();
        let format = self.format(cx);
        let text = self.input_text(cx);
        let parsed = parse_color(&text, format);

        let rows = vec![
            config::config_row(
                i18n::t(lang, "tools.color_converter.caption_format"),
                Some(i18n::t(lang, "tools.color_converter.input_format_hint")),
                Select::new(&self.format)
                    .small()
                    .w(px(120.))
                    .into_any_element(),
                cx,
            ),
            config::config_row(
                i18n::t(lang, "tools.color_converter.color_value"),
                Some(i18n::t(lang, "tools.color_converter.color_value_hint")),
                Input::new(&self.input)
                    .small()
                    .w(px(320.))
                    .into_any_element(),
                cx,
            ),
        ];

        let preview_body = parsed.map_or_else(
            || config::empty_hint(i18n::t(lang, "tools.color_converter.no_color_sample"), cx),
            |color| {
                let hex = color.to_hex();
                let swatch = div()
                    .size(px(160.))
                    .rounded(px(8.))
                    .border_1()
                    .border_color(theme.border)
                    .bg(gpui::rgba(color.packed()));
                let sample = i18n::t_with(
                    lang,
                    "tools.color_converter.color_sample",
                    &[("value", hex.as_str())],
                );
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap(px(10.))
                            .child(swatch)
                            .child(
                                div()
                                    .text_size(px(12.))
                                    .text_color(theme.muted_foreground)
                                    .child(sample),
                            ),
                    )
                    .into_any_element()
            },
        );
        let preview_pane = config::text_pane(
            i18n::t(lang, "tools.color_converter.preview").to_string(),
            Vec::new(),
            preview_body,
            cx,
        );

        let actions = vec![
            Button::new("color-copy-all")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.color_converter.copy"))
                .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.color_converter_mut() {
                        view.copy_all(lang, cx);
                    }
                }))
                .into_any_element(),
        ];
        let result_body = if text.trim().is_empty() {
            config::empty_hint(
                i18n::t(lang, "tools.color_converter.output_placeholder"),
                cx,
            )
        } else if let Some(parsed) = parsed {
            let mut rows = Self::result_lines(parsed)
                .into_iter()
                .map(|(label, value)| result_row(label, &value, cx))
                .collect::<Vec<_>>();
            rows.push(result_row(
                i18n::t(lang, "tools.color_converter.nearest_name"),
                parsed.nearest_name(),
                cx,
            ));
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .id("color-converter-result")
                .overflow_y_scroll()
                .gap(px(6.))
                .p(px(12.))
                .children(rows)
                .into_any_element()
        } else {
            config::error_banner(i18n::t(lang, "tools.color_converter.color_value_hint"), cx)
        };
        let result_pane = config::text_pane(
            i18n::t(lang, "tools.color_converter.result_title").to_string(),
            actions,
            result_body,
            cx,
        );

        let split = config::split_half(
            "color-converter-split",
            crate::ui::tools::config::viewport_size(window).0,
            preview_pane,
            result_pane,
        );

        div()
            .id("color-converter")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .child(config::config_section(
                i18n::t(lang, "tools.color_converter.section_hint"),
                rows,
                cx,
            ))
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

/// 结果行：96px caption + 等宽值（与 IP 解析结果网格同构）。
fn result_row(label: &str, value: &str, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .child(
            div()
                .w(px(96.))
                .flex_shrink_0()
                .text_size(px(11.))
                .text_color(theme.muted_foreground)
                .child(label.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(12.))
                .font_family(theme.mono_font_family.clone())
                .child(value.to_string()),
        )
        .into_any_element()
}

// ============================================================
// 纯颜色逻辑
// ============================================================

#[derive(Clone, Copy, Debug, PartialEq)]
struct Rgba {
    r: u8,
    g: u8,
    b: u8,
    a: f64,
}

impl Rgba {
    const OPAQUE: f64 = 1.0;

    fn is_opaque(self) -> bool {
        (self.a - Self::OPAQUE).abs() < 1e-9
    }

    /// 打包成 gpui 的 `rgba(0xAARRGGBB)` 位型。
    fn packed(self) -> u32 {
        (u32::from(self.r) << 24)
            | (u32::from(self.g) << 16)
            | (u32::from(self.b) << 8)
            | u32::from(self.alpha_byte())
    }

    fn alpha_byte(self) -> u8 {
        // clamp 后值域 0..=255，round 的截断不会越界
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let value = (self.a.clamp(0.0, 1.0) * 255.0).round() as u8;
        value
    }

    fn to_hex(self) -> String {
        let base = format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b);
        if self.is_opaque() {
            base
        } else {
            format!("{base}{:02x}", self.alpha_byte())
        }
    }

    fn to_rgb_string(self) -> String {
        if self.is_opaque() {
            format!("rgb({}, {}, {})", self.r, self.g, self.b)
        } else {
            format!(
                "rgba({}, {}, {}, {})",
                self.r,
                self.g,
                self.b,
                format_alpha(self.a)
            )
        }
    }

    #[allow(clippy::many_single_char_names)] // HSL 公式的标准变量名
    fn to_hsl(self) -> (f64, f64, f64) {
        let r = f64::from(self.r) / 255.0;
        let g = f64::from(self.g) / 255.0;
        let b = f64::from(self.b) / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let l = f64::midpoint(max, min);
        if (max - min).abs() < f64::EPSILON {
            return (0.0, 0.0, l * 100.0);
        }
        let d = max - min;
        let s = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        let h = if (max - r).abs() < f64::EPSILON {
            ((g - b) / d).rem_euclid(6.0)
        } else if (max - g).abs() < f64::EPSILON {
            (b - r) / d + 2.0
        } else {
            (r - g) / d + 4.0
        };
        (h * 60.0, s * 100.0, l * 100.0)
    }

    fn to_hsl_string(self) -> String {
        let (h, s, l) = self.to_hsl();
        if self.is_opaque() {
            format!("hsl({h:.0}, {s:.0}%, {l:.0}%)")
        } else {
            format!("hsla({h:.0}, {s:.0}%, {l:.0}%, {})", format_alpha(self.a))
        }
    }

    #[allow(clippy::many_single_char_names)] // OKLab 公式的标准变量名
    fn to_oklch(self) -> (f64, f64, f64) {
        let r = srgb_to_linear(f64::from(self.r) / 255.0);
        let g = srgb_to_linear(f64::from(self.g) / 255.0);
        let b = srgb_to_linear(f64::from(self.b) / 255.0);
        let l = 0.412_221_470_8_f64.mul_add(r, 0.536_332_536_3_f64.mul_add(g, 0.051_445_992_9 * b));
        let m = 0.211_903_498_2_f64.mul_add(r, 0.680_699_545_1_f64.mul_add(g, 0.107_396_956_6 * b));
        let s = 0.088_302_461_9_f64.mul_add(r, 0.281_718_837_6_f64.mul_add(g, 0.629_978_700_5 * b));
        let l_ = l.cbrt();
        let m_ = m.cbrt();
        let s_ = s.cbrt();
        let ok_l =
            0.210_454_255_3_f64.mul_add(l_, 0.793_617_785_0_f64.mul_add(m_, -0.004_072_046_8 * s_));
        let ok_a = 1.977_998_495_1_f64
            .mul_add(l_, (-2.428_592_205_0_f64).mul_add(m_, 0.450_593_709_9 * s_));
        let ok_b =
            0.025_904_037_1_f64.mul_add(l_, 0.782_771_766_2_f64.mul_add(m_, -0.808_675_766_0 * s_));
        let chroma = ok_a.hypot(ok_b);
        let hue = ok_b.atan2(ok_a).to_degrees().rem_euclid(360.0);
        (ok_l, chroma, if chroma < 1e-6 { 0.0 } else { hue })
    }

    fn to_oklch_string(self) -> String {
        let (l, c, h) = self.to_oklch();
        if self.is_opaque() {
            format!("oklch({l:.3} {c:.3} {h:.1})")
        } else {
            format!("oklch({l:.3} {c:.3} {h:.1} / {})", format_alpha(self.a))
        }
    }

    /// 最近 CSS 命名颜色（欧氏距离最小，并列取表中靠前者）。
    #[allow(clippy::cast_possible_truncation)] // & 0xff 后必在 u8 值域
    fn nearest_name(self) -> &'static str {
        let mut best = "black";
        let mut best_dist = i32::MAX;
        for (name, hex) in CSS_NAMES {
            let nr = i32::from(((hex >> 16) & 0xff) as u8);
            let ng = i32::from(((hex >> 8) & 0xff) as u8);
            let nb = i32::from((hex & 0xff) as u8);
            let dr = i32::from(self.r) - nr;
            let dg = i32::from(self.g) - ng;
            let db = i32::from(self.b) - nb;
            let dist = dr * dr + dg * dg + db * db;
            if dist < best_dist {
                best_dist = dist;
                best = name;
            }
        }
        best
    }
}

fn format_alpha(a: f64) -> String {
    let rounded = (a * 1000.0).round() / 1000.0;
    if (rounded - rounded.trunc()).abs() < 1e-9 {
        format!("{rounded:.0}")
    } else {
        format!("{rounded}")
    }
}

fn srgb_to_linear(value: f64) -> f64 {
    if value <= 0.040_45 {
        value / 12.92
    } else {
        ((value + 0.055) / 1.055).powf(2.4)
    }
}

#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
fn linear_to_srgb_byte(value: f64) -> u8 {
    let c = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        value.powf(1.0 / 2.4).mul_add(1.055, -0.055)
    };
    // c 已 clamp 到 0..=1，乘 255 后 round 不会越界
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let byte = (c.clamp(0.0, 1.0) * 255.0).round() as u8;
    byte
}

fn parse_color(text: &str, format: ColorFormat) -> Option<Rgba> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    match format {
        ColorFormat::Hex => parse_hex(text),
        ColorFormat::Rgb => parse_rgb(text),
        ColorFormat::Hsl => parse_hsl(text),
        ColorFormat::Oklch => parse_oklch(text),
    }
}

fn parse_hex(text: &str) -> Option<Rgba> {
    let digits = text.trim().trim_start_matches('#').to_ascii_lowercase();
    if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let expand = |index: usize| -> Option<u8> {
        let ch = digits.as_bytes().get(index).copied()?;
        let pair = [ch, ch];
        u8::from_str_radix(std::str::from_utf8(&pair).ok()?, 16).ok()
    };
    let pair =
        |index: usize| -> Option<u8> { u8::from_str_radix(digits.get(index..index + 2)?, 16).ok() };
    let (r, g, b, a) = match digits.len() {
        3 => (expand(0)?, expand(1)?, expand(2)?, 255),
        4 => (expand(0)?, expand(1)?, expand(2)?, expand(3)?),
        6 => (pair(0)?, pair(2)?, pair(4)?, 255),
        8 => (pair(0)?, pair(2)?, pair(4)?, pair(6)?),
        _ => return None,
    };
    Some(Rgba {
        r,
        g,
        b,
        a: f64::from(a) / 255.0,
    })
}

/// 取出 `func(...)` 的括号内文本（函数名大小写不敏感）。
fn function_body<'a>(text: &'a str, func: &str) -> Option<&'a str> {
    let trimmed = text.trim();
    let prefix_len = func.len();
    let prefix = trimmed.get(..prefix_len)?;
    if !prefix.eq_ignore_ascii_case(func) {
        return None;
    }
    let rest = trimmed.get(prefix_len..)?.trim_start();
    let inner = rest.strip_prefix('(')?.strip_suffix(')')?.trim();
    if inner.is_empty() { None } else { Some(inner) }
}

fn parse_alpha(raw: &str) -> Option<f64> {
    let raw = raw.trim();
    let value = if let Some(percent) = raw.strip_suffix('%') {
        percent.trim().parse::<f64>().ok()? / 100.0
    } else {
        raw.parse::<f64>().ok()?
    };
    (0.0..=1.0).contains(&value).then_some(value)
}

fn parse_rgb(text: &str) -> Option<Rgba> {
    let name = if text.trim().to_ascii_lowercase().starts_with("rgba") {
        "rgba"
    } else {
        "rgb"
    };
    let body = function_body(text, name)?;
    let parts = body.split(',').map(str::trim).collect::<Vec<_>>();
    if parts.len() != 3 && parts.len() != 4 {
        return None;
    }
    let channel = |raw: &str| -> Option<u8> { raw.parse::<u8>().ok() };
    let a = if parts.len() == 4 {
        parse_alpha(parts[3])?
    } else {
        Rgba::OPAQUE
    };
    Some(Rgba {
        r: channel(parts[0])?,
        g: channel(parts[1])?,
        b: channel(parts[2])?,
        a,
    })
}

fn parse_hsl(text: &str) -> Option<Rgba> {
    let name = if text.trim().to_ascii_lowercase().starts_with("hsla") {
        "hsla"
    } else {
        "hsl"
    };
    let body = function_body(text, name)?;
    let parts = body.split(',').map(str::trim).collect::<Vec<_>>();
    if parts.len() != 3 && parts.len() != 4 {
        return None;
    }
    let hue = parts[0]
        .trim_end_matches("deg")
        .trim_end_matches("DEG")
        .parse::<f64>()
        .ok()?;
    if !(0.0..=360.0).contains(&hue) {
        return None;
    }
    let percent = |raw: &str| -> Option<f64> {
        let value = raw.trim_end_matches('%').trim().parse::<f64>().ok()?;
        (0.0..=100.0).contains(&value).then_some(value)
    };
    let a = if parts.len() == 4 {
        parse_alpha(parts[3])?
    } else {
        Rgba::OPAQUE
    };
    Some(hsl_to_rgba(hue, percent(parts[1])?, percent(parts[2])?, a))
}

fn parse_oklch(text: &str) -> Option<Rgba> {
    let body = function_body(text, "oklch")?;
    let (main, alpha) = body.split_once('/').map_or((body, None), |(main, alpha)| {
        (main.trim(), Some(alpha.trim()))
    });
    let parts = main
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>();
    if parts.len() != 3 {
        return None;
    }
    let lightness = if let Some(percent) = parts[0].strip_suffix('%') {
        percent.trim().parse::<f64>().ok()? / 100.0
    } else {
        parts[0].parse::<f64>().ok()?
    };
    if !(0.0..=1.0).contains(&lightness) {
        return None;
    }
    let chroma = if let Some(percent) = parts[1].strip_suffix('%') {
        percent.trim().parse::<f64>().ok()? / 100.0 * 0.4
    } else {
        parts[1].parse::<f64>().ok()?
    };
    if !(0.0..=0.5).contains(&chroma) {
        return None;
    }
    let hue = parts[2]
        .trim_end_matches("deg")
        .trim()
        .parse::<f64>()
        .ok()?;
    if !(0.0..=360.0).contains(&hue) {
        return None;
    }
    let a = alpha.map_or(Some(Rgba::OPAQUE), parse_alpha)?;
    Some(oklch_to_rgba(lightness, chroma, hue, a))
}

#[allow(
    clippy::many_single_char_names,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn hsl_to_rgba(h: f64, s: f64, l: f64, a: f64) -> Rgba {
    let s = s / 100.0;
    let l = l / 100.0;
    if s <= f64::EPSILON {
        let v = (l * 255.0).round() as u8;
        return Rgba {
            r: v,
            g: v,
            b: v,
            a,
        };
    }
    let q = if l < 0.5 {
        l * (1.0 + s)
    } else {
        l.mul_add(-s, l + s)
    };
    let p = 2.0f64.mul_add(l, -q);
    let hue_to_rgb = |p: f64, q: f64, mut t: f64| -> f64 {
        if t < 0.0 {
            t += 1.0;
        }
        if t > 1.0 {
            t -= 1.0;
        }
        if t < 1.0 / 6.0 {
            return ((q - p) * 6.0).mul_add(t, p);
        }
        if t < 0.5 {
            return q;
        }
        if t < 2.0 / 3.0 {
            return ((q - p) * (2.0 / 3.0 - t)).mul_add(6.0, p);
        }
        p
    };
    let h_norm = h / 360.0;
    let r = hue_to_rgb(p, q, h_norm + 1.0 / 3.0);
    let g = hue_to_rgb(p, q, h_norm);
    let b = hue_to_rgb(p, q, h_norm - 1.0 / 3.0);
    Rgba {
        r: (r * 255.0).round() as u8,
        g: (g * 255.0).round() as u8,
        b: (b * 255.0).round() as u8,
        a,
    }
}

/// OKLCH → sRGB，走 `OKLab` 标准矩阵（<https://bottosson.github.io/posts/oklab/>）。
#[allow(clippy::many_single_char_names)] // OKLab 公式的标准变量名
fn oklch_to_rgba(l: f64, c: f64, h: f64, a: f64) -> Rgba {
    let hue = h.to_radians();
    let ok_a = c * hue.cos();
    let ok_b = c * hue.sin();
    let l_ = 0.396_337_777_4_f64.mul_add(ok_a, 0.215_803_757_3_f64.mul_add(ok_b, l));
    let m_ = (-0.105_561_345_8_f64).mul_add(ok_a, (-0.063_854_172_8_f64).mul_add(ok_b, l));
    let s_ = (-0.089_484_177_5_f64).mul_add(ok_a, (-1.291_485_548_0_f64).mul_add(ok_b, l));
    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;
    let r =
        4.076_741_662_1_f64.mul_add(l3, (-3.307_711_591_3_f64).mul_add(m3, 0.230_969_929_2 * s3));
    let g =
        (-1.268_438_004_6_f64).mul_add(l3, 2.609_757_401_1_f64.mul_add(m3, -0.341_319_396_5 * s3));
    let b = (-0.004_196_086_3_f64)
        .mul_add(l3, (-0.703_418_614_7_f64).mul_add(m3, 1.707_614_701_0 * s3));
    Rgba {
        r: linear_to_srgb_byte(r),
        g: linear_to_srgb_byte(g),
        b: linear_to_srgb_byte(b),
        a,
    }
}

/// 精简版 CSS 命名颜色表（够用的常见色，最近色计算用）。
/// 六个十六进制位按 RGB 语义读，分隔符反而破坏可读性。
#[allow(clippy::unreadable_literal)]
const CSS_NAMES: &[(&str, u32)] = &[
    ("black", 0x000000),
    ("silver", 0xc0c0c0),
    ("gray", 0x808080),
    ("white", 0xffffff),
    ("maroon", 0x800000),
    ("red", 0xff0000),
    ("purple", 0x800080),
    ("fuchsia", 0xff00ff),
    ("green", 0x008000),
    ("lime", 0x00ff00),
    ("olive", 0x808000),
    ("yellow", 0xffff00),
    ("navy", 0x000080),
    ("blue", 0x0000ff),
    ("teal", 0x008080),
    ("aqua", 0x00ffff),
    ("orange", 0xffa500),
    ("gold", 0xffd700),
    ("pink", 0xffc0cb),
    ("brown", 0xa52a2a),
    ("coral", 0xff7f50),
    ("tomato", 0xff6347),
    ("salmon", 0xfa8072),
    ("crimson", 0xdc143c),
    ("indigo", 0x4b0082),
    ("violet", 0xee82ee),
    ("khaki", 0xf0e68c),
    ("beige", 0xf5f5dc),
    ("ivory", 0xfffff0),
    ("lavender", 0xe6e6fa),
    ("tan", 0xd2b48c),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb_hex(color: Rgba) -> (u8, u8, u8) {
        (color.r, color.g, color.b)
    }

    #[test]
    fn hex_parses_to_rgb() {
        let color = parse_color("#ff5733", ColorFormat::Hex).unwrap();
        assert_eq!(rgb_hex(color), (255, 87, 51));
        assert!(color.is_opaque());

        let short = parse_color("#f53", ColorFormat::Hex).unwrap();
        assert_eq!(rgb_hex(short), (255, 85, 51));

        let alpha = parse_color("#ff573380", ColorFormat::Hex).unwrap();
        assert!((alpha.a - 128.0 / 255.0).abs() < 1e-9);
        assert_eq!(alpha.alpha_byte(), 128);
    }

    #[test]
    fn rgb_prints_hex() {
        let color = parse_color("rgb(255, 87, 51)", ColorFormat::Rgb).unwrap();
        assert_eq!(color.to_hex(), "#ff5733");
        assert_eq!(color.to_rgb_string(), "rgb(255, 87, 51)");

        let alpha = parse_color("rgba(255, 87, 51, 0.5)", ColorFormat::Rgb).unwrap();
        assert_eq!(alpha.to_hex(), "#ff573380");
        assert_eq!(alpha.to_rgb_string(), "rgba(255, 87, 51, 0.5)");
    }

    #[test]
    fn hsl_roundtrip() {
        let color = parse_color("hsl(11, 100%, 60%)", ColorFormat::Hsl).unwrap();
        assert_eq!(rgb_hex(color), (255, 88, 51));
        assert_eq!(color.to_hsl_string(), "hsl(11, 100%, 60%)");

        let gray = parse_color("hsl(0, 0%, 50%)", ColorFormat::Hsl).unwrap();
        assert_eq!(rgb_hex(gray), (128, 128, 128));
    }

    #[test]
    fn oklch_converts_white_black_red() {
        let white = parse_color("oklch(1 0 0)", ColorFormat::Oklch).unwrap();
        assert_eq!(rgb_hex(white), (255, 255, 255));

        let black = parse_color("oklch(0 0 0)", ColorFormat::Oklch).unwrap();
        assert_eq!(rgb_hex(black), (0, 0, 0));

        let red = parse_color("oklch(0.628 0.2577 29.23)", ColorFormat::Oklch).unwrap();
        assert!(red.r > 245, "{red:?}");
        assert!(red.g < 15, "{red:?}");
        assert!(red.b < 15, "{red:?}");

        let roundtrip = red.to_oklch_string();
        assert!(roundtrip.starts_with("oklch(0."), "{roundtrip}");
    }

    #[test]
    fn invalid_inputs_return_none() {
        for (input, format) in [
            ("", ColorFormat::Hex),
            ("#12", ColorFormat::Hex),
            ("rgb(1, 2)", ColorFormat::Rgb),
            ("rgb(300, 0, 0)", ColorFormat::Rgb),
            ("hsl(400, 50%, 50%)", ColorFormat::Hsl),
            ("hsl(120, 120%, 50%)", ColorFormat::Hsl),
            ("oklch(nope 0 0)", ColorFormat::Oklch),
            ("oklch(2 0 0)", ColorFormat::Oklch),
            ("tomato", ColorFormat::Hex),
        ] {
            assert!(parse_color(input, format).is_none(), "{input}");
        }
    }

    #[test]
    fn nearest_name_picks_closest_css_color() {
        let tomato = parse_color("#ff6347", ColorFormat::Hex).unwrap();
        assert_eq!(tomato.nearest_name(), "tomato");
        let near_white = parse_color("#fefefe", ColorFormat::Hex).unwrap();
        assert_eq!(near_white.nearest_name(), "white");
    }
}
