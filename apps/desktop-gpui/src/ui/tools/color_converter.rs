//! 颜色转换（GPUI 视图）：自动 / HEX / RGB / HSL / HSV / CMYK / CSS 名称互转
//! + 明暗梯度 + 最近 CSS 色名 + 取色器。
//!
//! 转换逻辑全部是本地纯函数（无 IPC、无异步），输入变化即时预览；结果区
//! 与 Tauri 版一致：左侧色样 / 梯度 / 逐项取值，右侧完整输出编辑框。

// gpui 事件处理器统一使用 `&mut Context` 签名（与仓库现有工具一致），
// 即便个别分支只读；视图分支用 `if let/else` 表达错误/正常两态更直观。
#![allow(clippy::needless_pass_by_ref_mut, clippy::option_if_let_else)]

use gpui::component::color_picker::{ColorPicker, ColorPickerEvent, ColorPickerState};
use gpui::component::input::{Input, InputEvent, InputState};
use gpui::component::searchable_list::SearchableVec;
use gpui::component::select::{Select, SelectEvent, SelectState};
use gpui::component::{ActiveTheme, IndexPath, Sizable};
use gpui::{
    AnyElement, App, AppContext as _, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Subscription, Window, div, px,
};

use qraft_editor_gpui::CodeEditorState as EditorState;
use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::config;

/// 输入格式（顺序即下拉项顺序，与 Tauri `FORMAT_OPTIONS` 一致）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ColorFormat {
    Auto,
    Hex,
    Rgb,
    Hsl,
    Hsv,
    Cmyk,
    Css,
}

impl ColorFormat {
    const ALL: [Self; 7] = [
        Self::Auto,
        Self::Hex,
        Self::Rgb,
        Self::Hsl,
        Self::Hsv,
        Self::Cmyk,
        Self::Css,
    ];

    const fn from_index(index: usize) -> Self {
        let last = Self::ALL.len() - 1;
        Self::ALL[if index > last { last } else { index }]
    }

    const fn label_key(self) -> &'static str {
        match self {
            Self::Auto => "tools.color_converter.format_auto",
            Self::Hex => "tools.color_converter.format_hex",
            Self::Rgb => "tools.color_converter.format_rgb",
            Self::Hsl => "tools.color_converter.format_hsl",
            Self::Hsv => "tools.color_converter.format_hsv",
            Self::Cmyk => "tools.color_converter.format_cmyk",
            Self::Css => "tools.color_converter.format_name",
        }
    }
}

/// 颜色转换视图。视图本身不缓存转换结果，渲染时按输入与格式即时求值。
pub struct ColorConverterView {
    format: gpui::Entity<SelectState<SearchableVec<&'static str>>>,
    input: gpui::Entity<InputState>,
    /// 右侧完整输出（只读编辑框），随输入 / 取色即时重算。
    output: gpui::Entity<EditorState>,
    picker: gpui::Entity<ColorPickerState>,
    _format_sub: Subscription,
    _input_sub: Subscription,
    _picker_sub: Subscription,
}

impl ColorConverterView {
    pub fn new(lang: Lang, window: &mut Window, cx: &mut Context<ToolView>) -> Self {
        let format = cx.new(|cx| {
            let labels = ColorFormat::ALL
                .iter()
                .map(|format| i18n::t(lang, format.label_key()))
                .collect::<Vec<_>>();
            SelectState::new(
                SearchableVec::new(labels),
                Some(IndexPath::default().row(0)),
                window,
                cx,
            )
        });
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(i18n::t(lang, "tools.color_converter.input_placeholder"))
        });
        let output = cx.new(|cx| {
            EditorState::new(window, cx)
                .line_number(true)
                .language("text")
                .placeholder(i18n::t(lang, "tools.color_converter.output_placeholder"))
        });
        let picker = cx.new(|cx| ColorPickerState::new(window, cx));
        // Select / Input 只在自己的实体里维护状态；订阅后重绘 ToolView，
        // 渲染侧才能读到新的格式与输入值。
        let format_sub = cx.subscribe_in(
            &format,
            window,
            |this: &mut ToolView, _, _: &SelectEvent<SearchableVec<&'static str>>, window, cx| {
                if let Some(view) = this.color_converter_mut() {
                    view.sync_output(window, cx);
                }
                cx.notify();
            },
        );
        let input_sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut ToolView, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::Change)
                    && let Some(view) = this.color_converter_mut()
                {
                    if let Some(parsed) = parse_color(&view.input.read(cx).value(), view.format(cx))
                    {
                        let picker = view.picker.clone();
                        picker.update(cx, |picker, cx| {
                            picker.set_value(rgba_to_hsla(parsed), window, cx);
                        });
                    }
                    view.sync_output(window, cx);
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
                    view.sync_output(window, cx);
                }
                cx.notify();
            },
        );
        Self {
            format,
            input,
            output,
            picker,
            _format_sub: format_sub,
            _input_sub: input_sub,
            _picker_sub: picker_sub,
        }
    }

    fn format(&self, cx: &App) -> ColorFormat {
        self.format
            .read(cx)
            .selected_index(cx)
            .map_or(ColorFormat::Auto, |index| {
                ColorFormat::from_index(index.row)
            })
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
        ]
    }

    /// 完整输出文本（右侧只读编辑框展示，也是「复制全部」的内容）。
    fn compose_output(parsed: Rgba, lang: Lang) -> String {
        let mut text = String::new();
        for (label, value) in Self::result_lines(parsed) {
            text.push_str(label);
            text.push_str(": ");
            text.push_str(&value);
            text.push('\n');
        }
        if !parsed.is_opaque() {
            text.push_str("Alpha: ");
            text.push_str(&format_alpha(parsed.a));
            text.push('\n');
        }
        if let Some(exact) = parsed.exact_name() {
            text.push_str(i18n::t(lang, "tools.color_converter.exact_name"));
            text.push_str(": ");
            text.push_str(exact);
            text.push('\n');
        }
        text.push_str(i18n::t(lang, "tools.color_converter.nearest_name"));
        text.push_str(": ");
        text.push_str(parsed.nearest_name());
        text
    }

    /// 输入 / 取色变化后同步右侧输出编辑框。
    fn sync_output(&self, window: &mut Window, cx: &mut Context<ToolView>) {
        let text = self.parsed(cx).map_or_else(String::new, |parsed| {
            Self::compose_output(parsed, i18n::current())
        });
        self.output
            .update(cx, |state, cx| state.set_value(&text, window, cx));
    }

    fn copy_all(&self, lang: Lang, cx: &mut Context<ToolView>) {
        let Some(parsed) = self.parsed(cx) else {
            return;
        };
        let text = Self::compose_output(parsed, lang);
        crate::ui::toast_bus::copy(text, cx);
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
                    .w(px(160.))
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
                    .child(
                        div()
                            .flex_shrink_0()
                            .size(px(24.))
                            .rounded(px(6.))
                            .border_1()
                            .border_color(theme.border)
                            .overflow_hidden()
                            .child(ColorPicker::new(&self.picker).small()),
                    )
                    .into_any_element(),
                cx,
            ),
        ];

        // 左半区：预览卡（64px 色样 + 明暗梯度）+ 取值卡（逐项复制）。
        let swatch = div()
            .relative()
            .h(px(64.))
            .w_full()
            .rounded(px(6.))
            .border_1()
            .border_color(theme.border)
            .overflow_hidden()
            .child(checkerboard(cx))
            .child(
                div()
                    .absolute()
                    .top(px(0.))
                    .left(px(0.))
                    .size_full()
                    .bg(parsed.map_or_else(gpui::transparent_black, |color| {
                        gpui::rgba(color.packed()).into()
                    })),
            );
        let mut preview_card = div()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .p(px(12.))
            .child(
                div()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(theme.muted_foreground)
                    .child(i18n::t(lang, "tools.color_converter.preview")),
            )
            .child(swatch);
        if let Some(color) = parsed {
            let shades = shade_scale(color)
                .into_iter()
                .map(|shade| {
                    div()
                        .flex_1()
                        .h_full()
                        .bg(gpui::rgba(shade.packed()))
                        .into_any_element()
                })
                .collect::<Vec<_>>();
            preview_card = preview_card.child(
                div()
                    .id("color-converter-shades")
                    .flex()
                    .h(px(24.))
                    .w_full()
                    .overflow_hidden()
                    .rounded(px(6.))
                    .border_1()
                    .border_color(theme.border)
                    .children(shades),
            );
        }

        let name_label = i18n::t(lang, "tools.color_converter.nearest_name");
        let name_value = parsed.map(|color| {
            let note = if color.is_opaque() {
                String::new()
            } else {
                // 与 Tauri 一致：取整百分比标注透明度
                format!(" ({}%)", (color.a * 100.0).round())
            };
            format!("{}{note}", color.nearest_name())
        });
        let value_rows = vec![
            value_row("HEX", parsed.map(Rgba::to_hex), "color-copy-hex", lang, cx),
            value_row(
                "RGB",
                parsed.map(Rgba::to_rgb_string),
                "color-copy-rgb",
                lang,
                cx,
            ),
            value_row(
                "HSL",
                parsed.map(Rgba::to_hsl_string),
                "color-copy-hsl",
                lang,
                cx,
            ),
            value_row(
                "HSV",
                parsed.map(Rgba::to_hsv_string),
                "color-copy-hsv",
                lang,
                cx,
            ),
            value_row(
                "CMYK",
                parsed.map(Rgba::to_cmyk_string),
                "color-copy-cmyk",
                lang,
                cx,
            ),
            value_row(name_label, name_value, "color-copy-name", lang, cx),
        ];
        let values_card = div()
            .id("color-converter-values")
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(8.))
            .rounded(px(6.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .p(px(12.))
            .children(value_rows);
        let left_pane = div()
            .flex()
            .flex_col()
            .h_full()
            .w_full()
            .min_w_0()
            .min_h_0()
            .gap(px(12.))
            .p(px(12.))
            .child(preview_card)
            .child(values_card);

        // 右半区：完整输出（只读编辑框），复制动作只在有结果时启用。
        let actions = if parsed.is_some() {
            vec![config::header_action(
                "color-copy-all",
                i18n::t(lang, "tools.color_converter.copy"),
                Some("copy"),
                cx,
                cx.listener(move |this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.color_converter_mut() {
                        view.copy_all(lang, cx);
                    }
                }),
            )]
        } else {
            Vec::new()
        };
        let result_pane = config::text_pane(
            i18n::t(lang, "tools.color_converter.result_title").to_string(),
            actions,
            config::code_editor(&self.output, true, 2, cx),
            cx,
        );

        let split = config::split_half(
            "color-converter-split",
            crate::ui::tools::config::viewport_size(window).0,
            left_pane.into_any_element(),
            result_pane,
            cx,
        );

        let error = (!text.trim().is_empty() && parsed.is_none()).then(|| {
            config::error_banner(i18n::t(lang, "tools.color_converter.color_value_hint"), cx)
        });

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
            .children(error)
            .child(div().flex_1().min_h_0().child(split))
            .into_any_element()
    }
}

/// 取值行：60px 标签 + 等宽值 + 逐项复制（与 Tauri 的 60px/1fr/auto 栅格一致）。
fn value_row(
    label: &str,
    value: Option<String>,
    copy_id: &'static str,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let mut row = div()
        .flex()
        .items_center()
        .gap(px(12.))
        .child(
            div()
                .w(px(60.))
                .flex_shrink_0()
                .text_size(gpui::rems(12.0 / 15.0))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(theme.foreground)
                .child(label.to_string()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(theme.mono_font_family.clone())
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.foreground)
                .child(value.clone().unwrap_or_else(|| "—".to_string())),
        );
    if let Some(value) = value {
        row = row.child(config::header_action(
            copy_id,
            i18n::t(lang, "tools.color_converter.copy"),
            Some("copy"),
            cx,
            move |_, _, cx| {
                crate::ui::toast_bus::copy(value.clone(), cx);
            },
        ));
    }
    row.into_any_element()
}

/// 明暗梯度：5 阶变暗 + 原色 + 5 阶变亮（顺序与 Tauri `shadeScale` 一致）。
fn shade_scale(color: Rgba) -> Vec<Rgba> {
    let mix = |target: u8, ratio: f64| color.mixed_with(target, ratio);
    let mut shades = (1..=5)
        .rev()
        .map(|step| mix(0, f64::from(step) / 6.0))
        .collect::<Vec<_>>();
    shades.push(Rgba {
        a: Rgba::OPAQUE,
        ..color
    });
    shades.extend((1..=5).map(|step| mix(255, f64::from(step) / 6.0)));
    shades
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

    /// 与黑 / 白按比例混合（明暗梯度用），结果不透明。
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn mixed_with(self, target: u8, ratio: f64) -> Self {
        let mix = |channel: u8| -> u8 {
            let mixed = f64::from(channel)
                .mul_add(1.0 - ratio, f64::from(target) * ratio)
                .round();
            // 0..=255 内的浮点结果，截断不会越界
            mixed as u8
        };
        Self {
            r: mix(self.r),
            g: mix(self.g),
            b: mix(self.b),
            a: Self::OPAQUE,
        }
    }

    /// 与 CSS 命名颜色完全一致时返回名称（与 `qraft-core` 同口径）。
    fn exact_name(self) -> Option<&'static str> {
        let target = (u32::from(self.r) << 16) | (u32::from(self.g) << 8) | u32::from(self.b);
        CSS_NAMES
            .iter()
            .find(|(_, hex)| *hex == target)
            .map(|(name, _)| *name)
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

/// 8×8 透明棋盘格（半透明色样背景，替代 Tauri 的 CSS 棋盘格）。
fn checkerboard(cx: &App) -> AnyElement {
    let theme = cx.theme();
    let mut grid = div()
        .absolute()
        .top(px(0.))
        .left(px(0.))
        .size_full()
        .flex()
        .flex_col();
    for row in 0..8 {
        let mut line = div().flex().flex_1();
        for col in 0..8 {
            let dark = (row + col) % 2 == 0;
            line = line.child(div().flex_1().bg(if dark {
                theme.muted
            } else {
                theme.background
            }));
        }
        grid = grid.child(line);
    }
    grid.into_any_element()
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

fn parse_color(text: &str, format: ColorFormat) -> Option<Rgba> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    match format {
        ColorFormat::Auto => detect_format(text).and_then(|detected| parse_color(text, detected)),
        ColorFormat::Hex => parse_hex(text),
        ColorFormat::Rgb => parse_rgb(text),
        ColorFormat::Hsl => parse_hsl(text),
        ColorFormat::Hsv => parse_hsv(text),
        ColorFormat::Cmyk => parse_cmyk(text),
        ColorFormat::Css => parse_named_color(text),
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

/// CSS 命名颜色表（CSS Color Module Level 4 全部关键字，小写）。
/// 六个十六进制位按 RGB 语义读，分隔符反而破坏可读性。
#[allow(clippy::unreadable_literal)]
const CSS_NAMES: &[(&str, u32)] = &[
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
    ("transparent", 0x000000),
    ("turquoise", 0x40e0d0),
    ("violet", 0xee82ee),
    ("wheat", 0xf5deb3),
    ("white", 0xffffff),
    ("whitesmoke", 0xf5f5f5),
    ("yellow", 0xffff00),
    ("yellowgreen", 0x9acd32),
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
            ("tomato", ColorFormat::Hex),
        ] {
            assert!(parse_color(input, format).is_none(), "{input}");
        }
    }

    #[test]
    fn shade_scale_runs_dark_to_light_with_original_in_middle() {
        let color = parse_color("#ff0000", ColorFormat::Hex).unwrap();
        let shades = shade_scale(color);
        assert_eq!(shades.len(), 11);
        assert_eq!((shades[5].r, shades[5].g, shades[5].b), (255, 0, 0));
        assert_eq!((shades[0].r, shades[0].g, shades[0].b), (42, 0, 0));
        assert_eq!((shades[10].r, shades[10].g, shades[10].b), (255, 213, 213));
    }

    #[test]
    fn nearest_name_picks_closest_css_color() {
        let tomato = parse_color("#ff6347", ColorFormat::Hex).unwrap();
        assert_eq!(tomato.nearest_name(), "tomato");
        let near_white = parse_color("#fefefe", ColorFormat::Hex).unwrap();
        assert_eq!(near_white.nearest_name(), "white");
    }
}
