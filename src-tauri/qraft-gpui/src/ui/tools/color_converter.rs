//! 颜色转换（GPUI 视图）：自动 / HEX / RGB / HSL / HSV / CMYK / CSS 名称 /
//! OKLCH 互转 + 最近 CSS 色名 + 取色器。
//!
//! 转换逻辑全部是本地纯函数（无 IPC、无异步），输入变化即时预览；OKLCH
//! 走 `OKLab` 线性矩阵而非近似色卡，保证 oklch→srgb 与浏览器结果一致。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]


use gpui::component::button::{Button, ButtonVariants};
use gpui::component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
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

const FORMAT_LABELS: [&str; 8] = [
    "Auto",
    "HEX",
    "RGB",
    "HSL",
    "HSV / HSB",
    "CMYK",
    "CSS",
    "OKLCH",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ColorFormat {
    Auto,
    Hex,
    Rgb,
    Hsl,
    Hsv,
    Cmyk,
    Css,
    Oklch,
}

impl ColorFormat {
    fn from_label(label: &str) -> Self {
        match label {
            "HEX" => Self::Hex,
            "RGB" => Self::Rgb,
            "HSL" => Self::Hsl,
            "HSV / HSB" => Self::Hsv,
            "CMYK" => Self::Cmyk,
            "CSS" => Self::Css,
            "OKLCH" => Self::Oklch,
            _ => Self::Auto,
        }
    }
}

/// 颜色转换视图。视图本身不缓存转换结果，渲染时按输入与格式即时求值。
pub struct ColorConverterView {
    format: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    input: gpui::Entity<InputState>,
    picker: gpui::Entity<ColorPickerState>,
    _format_sub: Subscription,
    _input_sub: Subscription,
    _picker_sub: Subscription,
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
        let picker = cx.new(|cx| ColorPickerState::new(window, cx));
        // Select / Input 只在自己的实体里维护状态；订阅后重绘 ToolView，
        // 渲染侧才能读到新的格式与输入值。
        let format_sub = cx.subscribe(
            &format,
            |_: &mut ToolView, _, _: &SelectEvent<SearchableVec<&'static str>>, cx| {
                cx.notify();
            },
        );
        let input_sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.color_converter_mut()
                    && let Some(parsed) = parse_color(
                        &view.input.read(cx).value(),
                        view.format(cx),
                    )
                {
                    let picker = view.picker.clone();
                    picker.update(cx, |picker, cx| {
                        picker.set_value(rgba_to_hsla(parsed), window, cx);
                    });
                }
                cx.notify();
            },
        );
        let picker_sub = cx.subscribe_in(
            &picker,
            window,
            |this: &mut ToolView, _, event: &ColorPickerEvent, window, cx| {
                if let ColorPickerEvent::Change(Some(color)) = event
                    && let Some(view) = this.color_converter_mut()
                {
                    let rgba = hsl_to_rgba(
                        f64::from(color.h) * 360.0,
                        f64::from(color.s) * 100.0,
                        f64::from(color.l) * 100.0,
                        f64::from(color.a),
                    );
                    view.input.update(cx, |input, cx| {
                        input.set_value(rgba.to_hex(), window, cx);
                    });
                }
                cx.notify();
            },
        );
        Self {
            format,
            input,
            picker,
            _format_sub: format_sub,
            _input_sub: input_sub,
            _picker_sub: picker_sub,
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
            ("HSV", parsed.to_hsv_string()),
            ("CMYK", parsed.to_cmyk_string()),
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
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .child(Input::new(&self.input).small().w(px(320.)))
                    .child(ColorPicker::new(&self.picker).small())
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
            cx,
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

    /// 转 HSV/HSB（h ∈ [0,360]，s/v ∈ [0,100]），标准算法。
    #[allow(clippy::many_single_char_names, clippy::float_cmp)]
    fn to_hsv(self) -> (f64, f64, f64) {
        let r = f64::from(self.r) / 255.0;
        let g = f64::from(self.g) / 255.0;
        let b = f64::from(self.b) / 255.0;
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let d = max - min;
        let s = if max <= 0.0 { 0.0 } else { d / max };
        let v = max;
        if d.abs() < f64::EPSILON {
            return (0.0, 0.0, v * 100.0);
        }
        let h = if max == r {
            60.0 * (((g - b) / d) % 6.0)
        } else if max == g {
            60.0 * ((b - r) / d + 2.0)
        } else {
            60.0 * ((r - g) / d + 4.0)
        };
        (h.rem_euclid(360.0), s * 100.0, v * 100.0)
    }

    fn to_hsv_string(self) -> String {
        let (h, s, v) = self.to_hsv();
        format!("hsv({h:.0}, {s:.0}%, {v:.0}%)")
    }

    /// 转 CMYK（c/m/y/k ∈ [0,100]，标准印刷换算）。
    #[allow(clippy::many_single_char_names)]
    fn to_cmyk(self) -> (f64, f64, f64, f64) {
        let r = f64::from(self.r) / 255.0;
        let g = f64::from(self.g) / 255.0;
        let b = f64::from(self.b) / 255.0;
        let k = 1.0 - r.max(g).max(b);
        if k >= 1.0 {
            return (0.0, 0.0, 0.0, 100.0);
        }
        let c = (1.0 - r - k) / (1.0 - k);
        let m = (1.0 - g - k) / (1.0 - k);
        let y = (1.0 - b - k) / (1.0 - k);
        (c * 100.0, m * 100.0, y * 100.0, k * 100.0)
    }

    fn to_cmyk_string(self) -> String {
        let (c, m, y, k) = self.to_cmyk();
        format!("cmyk({c:.0}%, {m:.0}%, {y:.0}%, {k:.0}%)")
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

/// `Rgba` → gpui `Hsla`（取色器状态需要 0..1 的 f32 分量）。
#[allow(clippy::cast_possible_truncation)]
fn rgba_to_hsla(color: Rgba) -> gpui::Hsla {
    let (h, s, l) = color.to_hsl();
    gpui::hsla(
        (h / 360.0) as f32,
        (s / 100.0) as f32,
        (l / 100.0) as f32,
        color.a as f32,
    )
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
        ColorFormat::Auto => detect_format(text).and_then(|detected| {
            parse_color(text, detected)
        }),
        ColorFormat::Hex => parse_hex(text),
        ColorFormat::Rgb => parse_rgb(text),
        ColorFormat::Hsl => parse_hsl(text),
        ColorFormat::Hsv => parse_hsv(text),
        ColorFormat::Cmyk => parse_cmyk(text),
        ColorFormat::Css => parse_named_color(text),
        ColorFormat::Oklch => parse_oklch(text),
    }
}

/// 自动嗅探颜色格式（顺序与 Tauri 后端一致）。
fn detect_format(text: &str) -> Option<ColorFormat> {
    let lower = text.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return None;
    }
    if lower.starts_with('#') || lower.chars().all(|c| c.is_ascii_hexdigit()) {
        return Some(ColorFormat::Hex);
    }
    for (prefix, format) in [
        ("rgb(", ColorFormat::Rgb),
        ("rgba(", ColorFormat::Rgb),
        ("hsl(", ColorFormat::Hsl),
        ("hsla(", ColorFormat::Hsl),
        ("hsv(", ColorFormat::Hsv),
        ("hsb(", ColorFormat::Hsv),
        ("cmyk(", ColorFormat::Cmyk),
    ] {
        if lower.starts_with(prefix) {
            return Some(format);
        }
    }
    lower
        .chars()
        .all(|c| c.is_ascii_alphabetic())
        .then_some(ColorFormat::Css)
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

fn parse_hsv(text: &str) -> Option<Rgba> {
    let name = if text.trim().to_ascii_lowercase().starts_with("hsb") {
        "hsb"
    } else {
        "hsv"
    };
    let body = function_body(text, name)?;
    let parts = body.split(',').map(str::trim).collect::<Vec<_>>();
    if parts.len() != 3 {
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
    Some(hsv_to_rgb(hue, percent(parts[1])?, percent(parts[2])?))
}

fn parse_cmyk(text: &str) -> Option<Rgba> {
    let body = function_body(text, "cmyk")?;
    let parts = body.split(',').map(str::trim).collect::<Vec<_>>();
    if parts.len() != 4 {
        return None;
    }
    let percent = |raw: &str| -> Option<f64> {
        let value = raw.trim_end_matches('%').trim().parse::<f64>().ok()?;
        (0.0..=100.0).contains(&value).then_some(value)
    };
    let c = percent(parts[0])? / 100.0;
    let m = percent(parts[1])? / 100.0;
    let y = percent(parts[2])? / 100.0;
    let k = percent(parts[3])? / 100.0;
    let channel = |value: f64| -> u8 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let out = (255.0 * (1.0 - value) * (1.0 - k)).round() as u8;
        out
    };
    Some(Rgba {
        r: channel(c),
        g: channel(m),
        b: channel(y),
        a: Rgba::OPAQUE,
    })
}

/// CSS 命名颜色 → RGBA（精确匹配，大小写不敏感）。
fn parse_named_color(text: &str) -> Option<Rgba> {
    let name = text.trim().to_ascii_lowercase();
    CSS_NAMES
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, hex)| Rgba {
            #[allow(clippy::cast_possible_truncation)]
            r: ((hex >> 16) & 0xff) as u8,
            #[allow(clippy::cast_possible_truncation)]
            g: ((hex >> 8) & 0xff) as u8,
            #[allow(clippy::cast_possible_truncation)]
            b: (hex & 0xff) as u8,
            a: Rgba::OPAQUE,
        })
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

/// HSV → RGB（h ∈ [0,360]，s/v ∈ [0,100]），标准算法。
#[allow(
    clippy::many_single_char_names,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss
)]
fn hsv_to_rgb(h: f64, s: f64, v: f64) -> Rgba {
    let s = s / 100.0;
    let v = v / 100.0;
    let c = v * s;
    let h_norm = h / 60.0;
    let x = c * (1.0 - (h_norm.rem_euclid(2.0) - 1.0).abs());
    let (r1, g1, b1) = match h_norm as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    Rgba {
        r: ((r1 + m) * 255.0).round() as u8,
        g: ((g1 + m) * 255.0).round() as u8,
        b: ((b1 + m) * 255.0).round() as u8,
        a: Rgba::OPAQUE,
    }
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

/// CSS 命名颜色表（CSS Color Module Level 4 全部关键字，小写）。
/// 六个十六进制位按 RGB 语义读，分隔符反而破坏可读性。
#[allow(clippy::unreadable_literal)]
const CSS_NAMES: &[(&str, u32)] = &[
("aliceblue", 0xf0f8ff), ("antiquewhite", 0xfaebd7), ("aqua", 0x00ffff),
    ("aquamarine", 0x7fffd4), ("azure", 0xf0ffff), ("beige", 0xf5f5dc),
    ("bisque", 0xffe4c4), ("black", 0x000000), ("blanchedalmond", 0xffebcd),
    ("blue", 0x0000ff), ("blueviolet", 0x8a2be2), ("brown", 0xa52a2a),
    ("burlywood", 0xdeb887), ("cadetblue", 0x5f9ea0), ("chartreuse", 0x7fff00),
    ("chocolate", 0xd2691e), ("coral", 0xff7f50), ("cornflowerblue", 0x6495ed),
    ("cornsilk", 0xfff8dc), ("crimson", 0xdc143c), ("cyan", 0x00ffff),
    ("darkblue", 0x00008b), ("darkcyan", 0x008b8b), ("darkgoldenrod", 0xb8860b),
    ("darkgray", 0xa9a9a9), ("darkgreen", 0x006400), ("darkgrey", 0xa9a9a9),
    ("darkkhaki", 0xbdb76b), ("darkmagenta", 0x8b008b), ("darkolivegreen", 0x556b2f),
    ("darkorange", 0xff8c00), ("darkorchid", 0x9932cc), ("darkred", 0x8b0000),
    ("darksalmon", 0xe9967a), ("darkseagreen", 0x8fbc8f), ("darkslateblue", 0x483d8b),
    ("darkslategray", 0x2f4f4f), ("darkslategrey", 0x2f4f4f), ("darkturquoise", 0x00ced1),
    ("darkviolet", 0x9400d3), ("deeppink", 0xff1493), ("deepskyblue", 0x00bfff),
    ("dimgray", 0x696969), ("dimgrey", 0x696969), ("dodgerblue", 0x1e90ff),
    ("firebrick", 0xb22222), ("floralwhite", 0xfffaf0), ("forestgreen", 0x228b22),
    ("fuchsia", 0xff00ff), ("gainsboro", 0xdcdcdc), ("ghostwhite", 0xf8f8ff),
    ("gold", 0xffd700), ("goldenrod", 0xdaa520), ("gray", 0x808080),
    ("green", 0x008000), ("greenyellow", 0xadff2f), ("grey", 0x808080),
    ("honeydew", 0xf0fff0), ("hotpink", 0xff69b4), ("indianred", 0xcd5c5c),
    ("indigo", 0x4b0082), ("ivory", 0xfffff0), ("khaki", 0xf0e68c),
    ("lavender", 0xe6e6fa), ("lavenderblush", 0xfff0f5), ("lawngreen", 0x7cfc00),
    ("lemonchiffon", 0xfffacd), ("lightblue", 0xadd8e6), ("lightcoral", 0xf08080),
    ("lightcyan", 0xe0ffff), ("lightgoldenrodyellow", 0xfafad2), ("lightgray", 0xd3d3d3),
    ("lightgreen", 0x90ee90), ("lightgrey", 0xd3d3d3), ("lightpink", 0xffb6c1),
    ("lightsalmon", 0xffa07a), ("lightseagreen", 0x20b2aa), ("lightskyblue", 0x87cefa),
    ("lightslategray", 0x778899), ("lightslategrey", 0x778899), ("lightsteelblue", 0xb0c4de),
    ("lightyellow", 0xffffe0), ("lime", 0x00ff00), ("limegreen", 0x32cd32),
    ("linen", 0xfaf0e6), ("magenta", 0xff00ff), ("maroon", 0x800000),
    ("mediumaquamarine", 0x66cdaa), ("mediumblue", 0x0000cd), ("mediumorchid", 0xba55d3),
    ("mediumpurple", 0x9370db), ("mediumseagreen", 0x3cb371), ("mediumslateblue", 0x7b68ee),
    ("mediumspringgreen", 0x00fa9a), ("mediumturquoise", 0x48d1cc), ("mediumvioletred", 0xc71585),
    ("midnightblue", 0x191970), ("mintcream", 0xf5fffa), ("mistyrose", 0xffe4e1),
    ("moccasin", 0xffe4b5), ("navajowhite", 0xffdead), ("navy", 0x000080),
    ("oldlace", 0xfdf5e6), ("olive", 0x808000), ("olivedrab", 0x6b8e23),
    ("orange", 0xffa500), ("orangered", 0xff4500), ("orchid", 0xda70d6),
    ("palegoldenrod", 0xeee8aa), ("palegreen", 0x98fb98), ("paleturquoise", 0xafeeee),
    ("palevioletred", 0xdb7093), ("papayawhip", 0xffefd5), ("peachpuff", 0xffdab9),
    ("peru", 0xcd853f), ("pink", 0xffc0cb), ("plum", 0xdda0dd),
    ("powderblue", 0xb0e0e6), ("purple", 0x800080), ("rebeccapurple", 0x663399),
    ("red", 0xff0000), ("rosybrown", 0xbc8f8f), ("royalblue", 0x4169e1),
    ("saddlebrown", 0x8b4513), ("salmon", 0xfa8072), ("sandybrown", 0xf4a460),
    ("seagreen", 0x2e8b57), ("seashell", 0xfff5ee), ("sienna", 0xa0522d),
    ("silver", 0xc0c0c0), ("skyblue", 0x87ceeb), ("slateblue", 0x6a5acd),
    ("slategray", 0x708090), ("slategrey", 0x708090), ("snow", 0xfffafa),
    ("springgreen", 0x00ff7f), ("steelblue", 0x4682b4), ("tan", 0xd2b48c),
    ("teal", 0x008080), ("thistle", 0xd8bfd8), ("tomato", 0xff6347),
    ("transparent", 0x000000), ("turquoise", 0x40e0d0), ("violet", 0xee82ee),
    ("wheat", 0xf5deb3), ("white", 0xffffff), ("whitesmoke", 0xf5f5f5),
    ("yellow", 0xffff00), ("yellowgreen", 0x9acd32),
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
    fn hsv_and_cmyk_parse_and_format() {
        let red = parse_color("hsv(0, 100%, 100%)", ColorFormat::Hsv).unwrap();
        assert_eq!(rgb_hex(red), (255, 0, 0));
        assert_eq!(red.to_hsv_string(), "hsv(0, 100%, 100%)");

        let cyan = parse_color("cmyk(100%, 0%, 0%, 0%)", ColorFormat::Cmyk).unwrap();
        assert_eq!(rgb_hex(cyan), (0, 255, 255));
        assert_eq!(cyan.to_cmyk_string(), "cmyk(100%, 0%, 0%, 0%)");

        let black = parse_color("cmyk(0%, 0%, 0%, 100%)", ColorFormat::Cmyk).unwrap();
        assert_eq!(rgb_hex(black), (0, 0, 0));
    }

    #[test]
    fn css_names_and_auto_detection() {
        let tomato = parse_color("tomato", ColorFormat::Css).unwrap();
        assert_eq!(rgb_hex(tomato), (255, 99, 71));
        assert_eq!(
            rgb_hex(parse_color("RebeccaPurple", ColorFormat::Css).unwrap()),
            (102, 51, 153)
        );

        assert_eq!(
            rgb_hex(parse_color("#ff5733", ColorFormat::Auto).unwrap()),
            (255, 87, 51)
        );
        assert_eq!(
            rgb_hex(parse_color("hsl(0, 100%, 50%)", ColorFormat::Auto).unwrap()),
            (255, 0, 0)
        );
        assert_eq!(
            rgb_hex(parse_color("hsv(120, 100%, 100%)", ColorFormat::Auto).unwrap()),
            (0, 255, 0)
        );
        assert!(parse_color("not-a-color", ColorFormat::Auto).is_none());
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
