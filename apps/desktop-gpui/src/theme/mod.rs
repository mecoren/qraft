//! Linear 设计语言 token（iter3）：暗色为规范原始值，亮色为同一语言的白昼调校。
//!
//! 暗色：暖黑画布 `#0E0E10`、表面 `#161618/#1D1D20`、7% 白发丝线、三档 ink、
//! indigo `#5E6AD2`（仅选中态与唯一主按钮）。亮色：纸白画布 `#F7F8FA`、白色面板、
//! `#EFF0F3` 抬升面、7% 墨色发丝线。Deep Sea / Twilight / Emerald Night 与
//! Custom 使用 `generated.rs`（与 Tauri `globals.css` 同源）的色相预设；旧调色板 ID
//! 继续兼容持久化值，System 按系统亮暗解析。

#![allow(dead_code)]

mod generated;

use generated::ColorSpec;
use gpui::{Hsla, Rgba};

/// 调色板 ID，与前端 `data-palette` 一致；System 跟随系统，Obsidian / Daylight
/// 使用 Linear 规范色值，Deep Sea / Twilight / Emerald Night / Custom 使用生成物预设。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PaletteId {
    /// 跟随系统亮暗（Windows 应用主题）。
    System,
    Obsidian,
    DeepSea,
    Twilight,
    EmeraldNight,
    #[default]
    Daylight,
    Custom,
}

impl PaletteId {
    /// 设置页历史顺序；界面只展示 System / 亮色 / 暗色三档。
    pub const ALL: [Self; 7] = [
        Self::System,
        Self::Obsidian,
        Self::DeepSea,
        Self::Twilight,
        Self::EmeraldNight,
        Self::Daylight,
        Self::Custom,
    ];

    /// 与 localStorage `color_palette` / 设置页一致的字符串。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Obsidian => "obsidian",
            Self::DeepSea => "deep-sea",
            Self::Twilight => "twilight",
            Self::EmeraldNight => "emerald-night",
            Self::Daylight => "daylight",
            Self::Custom => "custom",
        }
    }

    /// 从持久化值解析；未知值回退 daylight。
    pub fn from_str(value: &str) -> Self {
        match value {
            "system" => Self::System,
            "obsidian" => Self::Obsidian,
            "deep-sea" => Self::DeepSea,
            "twilight" => Self::Twilight,
            "emerald-night" => Self::EmeraldNight,
            "custom" => Self::Custom,
            _ => Self::Daylight,
        }
    }

    pub const fn is_dark(self) -> bool {
        // System 由调用方先经 `resolve` 解析；这里保守返回亮色。
        !matches!(self, Self::System | Self::Daylight)
    }

    /// 把「跟随系统」解析成固定调色板；其余原样返回。
    pub const fn resolve(self, system_dark: bool) -> Self {
        match self {
            Self::System => {
                if system_dark {
                    Self::Obsidian
                } else {
                    Self::Daylight
                }
            }
            other => other,
        }
    }
}

/// 一套 Linear 颜色 token。
#[derive(Clone, Copy, Debug)]
struct LinearPalette {
    light: bool,
    canvas: Hsla,
    surface_1: Hsla,
    surface_2: Hsla,
    hairline: Hsla,
    ink: Hsla,
    ink_2: Hsla,
    ink_3: Hsla,
    accent: Hsla,
    accent_ink: Hsla,
    urgent: Hsla,
    warn: Hsla,
    ok: Hsla,
    hover: Hsla,
    selected: Hsla,
    pressed: Hsla,
    on_accent: Hsla,
}

fn rgb(hex: u32) -> Hsla {
    gpui::rgb(hex).into()
}

fn srgb_gamma(value: f32) -> f32 {
    let value = value.clamp(0., 1.);
    if value <= 0.003_130_8 {
        12.92 * value
    } else {
        1.055_f32.mul_add(value.powf(1.0 / 2.4), -0.055)
    }
}

/// OKLCH → 线性 sRGB → Hsla（与 Tauri CSS `oklch()` 的视觉色一致）。
#[allow(clippy::many_single_char_names, clippy::suboptimal_flops)]
fn oklch_to_hsla(l: f32, c: f32, h: f32, a: f32) -> Hsla {
    let hue = h.to_radians();
    let (sin, cos) = hue.sin_cos();
    let a_lab = c * cos;
    let b_lab = c * sin;

    let l_ = l + 0.396_337_78 * a_lab + 0.215_803_76 * b_lab;
    let m_ = l - 0.105_561_346 * a_lab - 0.063_854_17 * b_lab;
    let s_ = l - 0.089_484_18 * a_lab - 1.291_485_5 * b_lab;
    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let linear_r = 4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_94 * s3;
    let linear_g = -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_4 * s3;
    let linear_b = -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3;

    let rgba = Rgba {
        r: srgb_gamma(linear_r),
        g: srgb_gamma(linear_g),
        b: srgb_gamma(linear_b),
        a: a.clamp(0., 1.),
    };
    Hsla::from(rgba)
}

fn spec_to_hsla(spec: ColorSpec) -> Hsla {
    match spec {
        ColorSpec::Oklch(l, c, h, a) => oklch_to_hsla(l, c, h, a),
        ColorSpec::Rgba(value) => {
            let r = u8::try_from((value >> 24) & 0xFF).unwrap_or(0);
            let g = u8::try_from((value >> 16) & 0xFF).unwrap_or(0);
            let b = u8::try_from((value >> 8) & 0xFF).unwrap_or(0);
            let a = u8::try_from(value & 0xFF).unwrap_or(255);
            Hsla::from(Rgba {
                r: f32::from(r) / 255.,
                g: f32::from(g) / 255.,
                b: f32::from(b) / 255.,
                a: f32::from(a) / 255.,
            })
        }
    }
}

fn generated_palette(palette: PaletteId) -> Option<&'static [(&'static str, ColorSpec)]> {
    match palette {
        PaletteId::DeepSea => Some(generated::DEEP_SEA),
        PaletteId::Twilight => Some(generated::TWILIGHT),
        PaletteId::EmeraldNight => Some(generated::EMERALD_NIGHT),
        PaletteId::Custom => Some(generated::CUSTOM),
        _ => None,
    }
}

/// 生成调色板的 `ColorSpec → Hsla` 预计算结果（每调色板一次，避免每调用做
/// OKLCH 三角/幂运算与线性查表）。
fn generated_hsla(
    palette: PaletteId,
) -> Option<&'static std::collections::HashMap<&'static str, Hsla>> {
    use std::collections::HashMap;
    use std::sync::OnceLock;

    static DEEP_SEA: OnceLock<HashMap<&'static str, Hsla>> = OnceLock::new();
    static TWILIGHT: OnceLock<HashMap<&'static str, Hsla>> = OnceLock::new();
    static EMERALD_NIGHT: OnceLock<HashMap<&'static str, Hsla>> = OnceLock::new();
    static CUSTOM: OnceLock<HashMap<&'static str, Hsla>> = OnceLock::new();
    let slot = match palette {
        PaletteId::DeepSea => &DEEP_SEA,
        PaletteId::Twilight => &TWILIGHT,
        PaletteId::EmeraldNight => &EMERALD_NIGHT,
        PaletteId::Custom => &CUSTOM,
        _ => return None,
    };
    Some(slot.get_or_init(|| {
        generated_palette(palette)
            .unwrap_or(&[])
            .iter()
            .map(|(key, spec)| (*key, spec_to_hsla(*spec)))
            .collect()
    }))
}

fn spec_color(palette: PaletteId, name: &str) -> Option<Hsla> {
    generated_hsla(palette)?.get(name).copied()
}

/// WCAG 2.x 相对亮度（sRGB 线性化）。
#[allow(clippy::cast_precision_loss)]
fn relative_luminance(color: Hsla) -> f64 {
    let rgba = Rgba::from(color);
    let channel = |value: f32| {
        let value = f64::from(value.clamp(0., 1.));
        if value <= 0.040_45 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126_f64.mul_add(
        channel(rgba.r),
        0.7152_f64.mul_add(channel(rgba.g), 0.0722 * channel(rgba.b)),
    )
}

/// WCAG 两色相对对比度（1..=21）。
#[allow(clippy::cast_possible_truncation)]
pub fn relative_contrast(a: Hsla, b: Hsla) -> f32 {
    let la = relative_luminance(a);
    let lb = relative_luminance(b);
    ((la.max(lb) + 0.05) / (la.min(lb) + 0.05)) as f32
}

/// sRGB 合成：把 `fg` 以 `alpha` 叠到不透明 `bg` 上。
fn blend_over(bg: Hsla, fg: Hsla, alpha: f32) -> Hsla {
    let bg = Rgba::from(bg);
    let fg = Rgba::from(fg);
    let alpha = (fg.a * alpha).clamp(0., 1.);
    let mix = |a: f32, b: f32| (b - a).mul_add(alpha, a);
    Hsla::from(Rgba {
        r: mix(bg.r, fg.r),
        g: mix(bg.g, fg.g),
        b: mix(bg.b, fg.b),
        a: 1.,
    })
}

/// 焦点环：以 90% 不透明度叠在画布上仍达到 WCAG 2.4.11 的 3:1 对比度；
/// 低对比强调色自动向近白混入。
pub fn accessible_focus_ring(accent: Hsla, canvas: Hsla) -> Hsla {
    if relative_contrast(blend_over(canvas, accent, 0.9), canvas) >= 3.0 {
        return accent;
    }
    let light = rgb(0xFA_FA_FB);
    for step in 1_u8..=10 {
        let candidate = mix_color(accent, light, f32::from(step) * 0.08);
        if relative_contrast(blend_over(canvas, candidate, 0.9), canvas) >= 3.0 {
            return candidate;
        }
    }
    light
}

/// 主按钮前景：在近白与近黑中选择与主色对比度更高者（WCAG AA 4.5:1）。
pub fn primary_foreground_for(accent: Hsla) -> Hsla {
    let light = rgb(0xFA_FA_FB);
    let dark = rgb(0x0E_0E_10);
    if relative_contrast(accent, light) >= relative_contrast(accent, dark) {
        light
    } else {
        dark
    }
}

fn linear_palette(palette: PaletteId) -> LinearPalette {
    let light = palette == PaletteId::Daylight;
    if light {
        let ink = rgb(0x1C_1C_1F);
        LinearPalette {
            light,
            canvas: rgb(0xF7_F8_FA),
            surface_1: rgb(0xFF_FF_FF),
            surface_2: rgb(0xEF_F0_F3),
            hairline: ink.opacity(0.07),
            ink,
            ink_2: rgb(0x5E_5F_67),
            ink_3: rgb(0x73_75_7F),
            accent: rgb(0x5E_6A_D2),
            accent_ink: rgb(0x4F_5B_C4),
            urgent: rgb(0xD1_4A_20),
            warn: rgb(0xB7_79_1F),
            ok: rgb(0x17_8F_5F),
            hover: ink.opacity(0.05),
            selected: ink.opacity(0.08),
            pressed: ink.opacity(0.12),
            on_accent: rgb(0xFA_FA_FB),
        }
    } else {
        let white = gpui::white();
        LinearPalette {
            light,
            canvas: rgb(0x0E_0E_10),
            surface_1: rgb(0x16_16_18),
            surface_2: rgb(0x1D_1D_20),
            hairline: white.opacity(0.07),
            ink: rgb(0xED_ED_EF),
            ink_2: rgb(0xA0_A0_A8),
            ink_3: rgb(0x75_75_7D),
            accent: rgb(0x5E_6A_D2),
            accent_ink: rgb(0x8F_98_F5),
            urgent: rgb(0xF2_78_4B),
            warn: rgb(0xF0_BF_4C),
            ok: rgb(0x4C_B7_82),
            hover: white.opacity(0.05),
            selected: white.opacity(0.08),
            pressed: white.opacity(0.12),
            on_accent: rgb(0xED_ED_EF),
        }
    }
}

fn generated_token(palette: PaletteId, name: &str) -> Option<Hsla> {
    let canvas = spec_color(palette, "background")?;
    let primary = spec_color(palette, "primary").unwrap_or_else(|| rgb(0x5E_6A_D2));
    let ink = spec_color(palette, "foreground").unwrap_or_else(|| rgb(0xED_ED_EF));
    let muted = spec_color(palette, "muted-foreground").unwrap_or(ink);
    let color =
        match name {
            "background" | "page" => canvas,
            "sidebar" => spec_color(palette, "sidebar").unwrap_or(canvas),
            "editor-gutter-bg" => spec_color(palette, "editor-gutter-bg").unwrap_or(canvas),
            "foreground"
            | "card-foreground"
            | "popover-foreground"
            | "secondary-foreground"
            | "accent-foreground"
            | "sidebar-accent-foreground"
            | "sidebar-foreground" => ink,
            "card" | "surface-1" => spec_color(palette, "card").unwrap_or(canvas),
            "popover" => spec_color(palette, "popover").unwrap_or(canvas),
            "muted" => spec_color(palette, "muted").unwrap_or(canvas),
            "secondary" | "surface-2" => spec_color(palette, "secondary").unwrap_or(canvas),
            "list-active" => spec_color(palette, "sidebar-accent").unwrap_or(primary),
            "primary" | "sidebar-primary" => primary,
            "primary-foreground" | "sidebar-primary-foreground" => primary_foreground_for(primary),
            "ring" => accessible_focus_ring(primary, canvas),
            "muted-foreground" => muted,
            "ink-3" => spec_color(palette, "editor-gutter-fg")
                .or_else(|| spec_color(palette, "muted-foreground"))
                .unwrap_or(ink),
            "editor-gutter-fg" => spec_color(palette, "editor-gutter-fg").unwrap_or(muted),
            "accent" | "hover" => {
                spec_color(palette, "accent").unwrap_or_else(|| ink.opacity(0.05))
            }
            "border" => spec_color(palette, "border").unwrap_or_else(|| ink.opacity(0.10)),
            "input" => spec_color(palette, "input").unwrap_or_else(|| ink.opacity(0.15)),
            "sidebar-border" => {
                spec_color(palette, "sidebar-border").unwrap_or_else(|| ink.opacity(0.10))
            }
            "destructive" => spec_color(palette, "destructive").unwrap_or_else(|| rgb(0xF2_78_4B)),
            "destructive-foreground" => {
                spec_color(palette, "destructive-foreground").unwrap_or_else(|| rgb(0xFA_FA_FB))
            }
            "warning" => spec_color(palette, "warning").unwrap_or_else(|| rgb(0xF0_BF_4C)),
            "success" => spec_color(palette, "success").unwrap_or_else(|| rgb(0x4C_B7_82)),
            "info" => spec_color(palette, "info").unwrap_or(primary),
            "sidebar-accent" | "selected" => {
                spec_color(palette, "sidebar-accent").unwrap_or_else(|| primary.opacity(0.18))
            }
            "pressed" => ink.opacity(0.12),
            "card-glow" => spec_color(palette, "card-glow").unwrap_or_else(gpui::transparent_black),
            "scrollbar-slider-bg" => {
                spec_color(palette, "scrollbar-slider-bg").unwrap_or_else(|| ink.opacity(0.14))
            }
            "scrollbar-slider-hover-bg" => spec_color(palette, "scrollbar-slider-hover-bg")
                .unwrap_or_else(|| ink.opacity(0.22)),
            "scrollbar-slider-active-bg" => spec_color(palette, "scrollbar-slider-active-bg")
                .unwrap_or_else(|| ink.opacity(0.30)),
            "diff-add-line" => spec_color(palette, "diff-add-line")
                .unwrap_or_else(|| rgb(0x4C_B7_82).opacity(0.12)),
            "diff-add-emph" => spec_color(palette, "diff-add-emph")
                .unwrap_or_else(|| rgb(0x4C_B7_82).opacity(0.12)),
            "diff-remove-line" => spec_color(palette, "diff-remove-line")
                .unwrap_or_else(|| rgb(0xF2_78_4B).opacity(0.12)),
            "diff-remove-emph" => spec_color(palette, "diff-remove-emph")
                .unwrap_or_else(|| rgb(0xF2_78_4B).opacity(0.12)),
            "editor-selection-bg" => {
                spec_color(palette, "editor-selection-bg").unwrap_or_else(|| primary.opacity(0.24))
            }
            "editor-line-highlight-bg" => {
                spec_color(palette, "editor-line-highlight-bg").unwrap_or_else(|| ink.opacity(0.04))
            }
            "editor-inactive-selection-bg" => spec_color(palette, "editor-inactive-selection-bg")
                .unwrap_or_else(|| ink.opacity(0.06)),
            "editor-bracket-match-bg" => spec_color(palette, "editor-bracket-match-bg")
                .unwrap_or_else(|| primary.opacity(0.16)),
            _ => return None,
        };
    Some(color)
}

/// 查一个颜色 token；不存在返回 None。
pub fn token(palette: PaletteId, name: &str) -> Option<Hsla> {
    if generated_palette(palette).is_some() {
        return generated_token(palette, name);
    }
    let p = linear_palette(palette);
    let color = match name {
        "background" | "page" | "sidebar" | "editor-gutter-bg" => p.canvas,
        "foreground"
        | "card-foreground"
        | "secondary-foreground"
        | "accent-foreground"
        | "sidebar-accent-foreground" => p.ink,
        "card" | "popover" | "muted" | "surface-1" => p.surface_1,
        "secondary" | "surface-2" | "list-active" => p.surface_2,
        "primary" | "sidebar-primary" => p.accent,
        "ring" => accessible_focus_ring(p.accent, p.canvas),
        "primary-foreground" | "sidebar-primary-foreground" => primary_foreground_for(p.accent),
        "muted-foreground" | "sidebar-foreground" => p.ink_2,
        "ink-3" | "editor-gutter-fg" => p.ink_3,
        "accent" | "hover" => p.hover,
        "border" | "input" | "sidebar-border" => p.hairline,
        "destructive" | "destructive-foreground" => p.urgent,
        "warning" => p.warn,
        "success" => p.ok,
        "info" => p.accent_ink,
        "sidebar-accent" | "selected" => p.selected,
        "pressed" => p.pressed,
        "card-glow" => gpui::transparent_black(),
        "scrollbar-slider-bg" => p.ink.opacity(0.14),
        "scrollbar-slider-hover-bg" => p.ink.opacity(0.22),
        "scrollbar-slider-active-bg" => p.ink.opacity(0.30),
        "diff-add-line" | "diff-add-emph" => p.ok.opacity(0.12),
        "diff-remove-line" | "diff-remove-emph" => p.urgent.opacity(0.12),
        "editor-selection-bg" => p.accent.opacity(0.24),
        "editor-line-highlight-bg" => p.ink.opacity(0.04),
        "editor-inactive-selection-bg" => p.ink.opacity(0.06),
        "editor-bracket-match-bg" => p.accent.opacity(0.16),
        _ => return None,
    };
    Some(color)
}

/// 按当前画布取 token（界面层只有 `cx.theme().background`，拿不到真实调色板）。
///
/// 生成物预设的 `background` 明度/色相各不相同：取与传入背景 HSV 距离最近的
/// 预设即可还原出正确的 tinted token，不依赖全局可变状态。
#[allow(clippy::suboptimal_flops)]
pub fn token_for(background: Hsla, name: &str) -> Option<Hsla> {
    let candidates = [
        PaletteId::Obsidian,
        PaletteId::DeepSea,
        PaletteId::Twilight,
        PaletteId::EmeraldNight,
        PaletteId::Daylight,
        PaletteId::Custom,
    ];
    let distance = |candidate: PaletteId| -> f32 {
        let Some(canvas) = token(candidate, "background") else {
            return f32::MAX;
        };
        let mut hue_delta = (canvas.h - background.h).abs();
        if hue_delta > 0.5 {
            hue_delta = 1.0 - hue_delta;
        }
        (canvas.l - background.l).powi(2) * 4.0
            + (canvas.s - background.s).powi(2)
            + hue_delta.powi(2) * 0.25
            + (canvas.a - background.a).powi(2)
    };
    let resolved = candidates
        .into_iter()
        .min_by(|left, right| distance(*left).total_cmp(&distance(*right)))
        .unwrap_or(PaletteId::Daylight);
    token(resolved, name)
}

/// 线性 token 的分层透明度；画布保持不透明，避免 Mica 破坏精确色值。
pub fn layer_alpha(_palette: PaletteId, name: &str) -> Option<f32> {
    match name {
        "layer-base" | "layer-content" => Some(1.0),
        _ => None,
    }
}

/// Linear 扁平表面：卡片不投射阴影，只有浮起的玻璃保留投影。
pub const fn card_shadow(_background: Hsla) -> Vec<gpui::BoxShadow> {
    Vec::new()
}

/// 卡片悬停同样保持扁平，仅改变表面明度与发丝描边。
pub const fn card_shadow_hover(_background: Hsla) -> Vec<gpui::BoxShadow> {
    Vec::new()
}

/// 卡片悬停过渡：零层阴影。
pub const fn card_shadow_at(_background: Hsla, _t: f32) -> Vec<gpui::BoxShadow> {
    Vec::new()
}

/// 在两种颜色之间插值（色相走最短弧），用于悬停过渡的描边色。
///
/// `t=0` / `t=1` 直接返回端点本身，避免浮点误差让过渡结束态与 token 不一致。
pub fn mix_color(from: Hsla, to: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0., 1.);
    if t <= 0. {
        return from;
    }
    if t >= 1. {
        return to;
    }

    let mut hue_delta = to.h - from.h;
    if hue_delta.abs() > 0.5 {
        hue_delta -= hue_delta.signum();
    }

    Hsla {
        h: hue_delta.mul_add(t, from.h).rem_euclid(1.),
        s: (to.s - from.s).mul_add(t, from.s),
        l: (to.l - from.l).mul_add(t, from.l),
        a: (to.a - from.a).mul_add(t, from.a),
    }
}

/// 浮层投影：设置 / 关于 / 模态（只给浮起玻璃）。
pub fn overlay_shadow() -> Vec<gpui::BoxShadow> {
    vec![
        gpui::BoxShadow::new(gpui::px(0.), gpui::px(16.), gpui::black().opacity(0.42))
            .blur_radius(gpui::px(40.))
            .spread_radius(gpui::px(-12.)),
    ]
}

/// 浮层投影：命令面板 / 全局搜索。
pub fn palette_shadow() -> Vec<gpui::BoxShadow> {
    vec![
        gpui::BoxShadow::new(gpui::px(0.), gpui::px(12.), gpui::black().opacity(0.38))
            .blur_radius(gpui::px(28.))
            .spread_radius(gpui::px(-10.)),
    ]
}

/// 把系统高对比配色应用到 gpui-component Theme（含颜色与遗留 tokens）。
pub fn apply_high_contrast(
    t: &mut gpui::component::Theme,
    contrast: &crate::platform::SystemContrast,
) {
    let c = contrast;
    t.background = c.window;
    t.foreground = c.text;
    t.popover = c.window;
    t.popover_foreground = c.text;
    t.primary = c.highlight;
    t.primary_foreground = c.highlight_text;
    t.button_primary = c.highlight;
    t.button_primary_hover = c.highlight;
    t.button_primary_active = c.highlight;
    t.button_primary_foreground = c.highlight_text;
    t.secondary = c.button;
    t.secondary_foreground = c.button_text;
    t.muted = c.button;
    t.muted_foreground = c.disabled;
    t.accent = c.highlight;
    t.accent_foreground = c.highlight_text;
    t.border = c.text;
    t.input = c.text;
    t.ring = c.highlight;
    t.danger = c.link;
    t.danger_foreground = c.window;
    t.success = c.text;
    t.warning = c.text;
    t.info = c.link;
    t.sidebar = c.window;
    t.sidebar_foreground = c.text;
    t.sidebar_accent = c.highlight;
    t.sidebar_accent_foreground = c.highlight_text;
    t.sidebar_border = c.text;
    t.sidebar_primary = c.highlight;
    t.sidebar_primary_foreground = c.highlight_text;
    t.title_bar = c.window;
    t.title_bar_border = c.text;
    t.scrollbar = c.text;
    t.secondary_hover = c.highlight;
    t.secondary_active = c.highlight;
    t.list_hover = c.highlight;
    t.list_active = c.highlight;
    t.list_active_border = c.text;
    t.caret = c.text;
    t.selection = c.highlight;

    t.tokens.background = c.window.into();
    t.tokens.foreground = c.text.into();
    t.tokens.popover = c.window.into();
    t.tokens.popover_foreground = c.text.into();
    t.tokens.primary = c.highlight.into();
    t.tokens.primary_foreground = c.highlight_text.into();
    t.tokens.button_primary = c.highlight.into();
    t.tokens.button_primary_foreground = c.highlight_text.into();
    t.tokens.secondary = c.button.into();
    t.tokens.secondary_foreground = c.button_text.into();
    t.tokens.muted = c.button.into();
    t.tokens.muted_foreground = c.disabled.into();
    t.tokens.accent = c.highlight.into();
    t.tokens.accent_foreground = c.highlight_text.into();
    t.tokens.border = c.text.into();
    t.tokens.input = c.text.into();
    t.tokens.ring = c.highlight.into();
    t.tokens.danger = c.link.into();
    t.tokens.danger_foreground = c.window.into();
    t.tokens.success = c.text.into();
    t.tokens.warning = c.text.into();
    t.tokens.info = c.link.into();
    t.tokens.sidebar = c.window.into();
    t.tokens.sidebar_foreground = c.text.into();
    t.tokens.sidebar_accent = c.highlight.into();
    t.tokens.sidebar_accent_foreground = c.highlight_text.into();
    t.tokens.sidebar_border = c.text.into();
    t.tokens.sidebar_primary = c.highlight.into();
    t.tokens.sidebar_primary_foreground = c.highlight_text.into();
    t.tokens.title_bar = c.window.into();
    t.tokens.title_bar_border = c.text.into();
    t.tokens.scrollbar = c.text.into();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_dark_matches_spec_exactly() {
        let dark = linear_palette(PaletteId::Obsidian);
        assert!(!dark.light);
        assert_eq!(dark.canvas, rgb(0x0E_0E_10));
        assert_eq!(dark.surface_1, rgb(0x16_16_18));
        assert_eq!(dark.surface_2, rgb(0x1D_1D_20));
        assert!((dark.hairline.a - 0.07).abs() < 0.001);
        assert_eq!(dark.ink, rgb(0xED_ED_EF));
        assert_eq!(dark.ink_2, rgb(0xA0_A0_A8));
        assert_eq!(dark.ink_3, rgb(0x75_75_7D));
        assert_eq!(dark.accent, rgb(0x5E_6A_D2));
        assert_eq!(dark.accent_ink, rgb(0x8F_98_F5));
        assert_eq!(dark.urgent, rgb(0xF2_78_4B));
        assert_eq!(dark.warn, rgb(0xF0_BF_4C));
        assert_eq!(dark.ok, rgb(0x4C_B7_82));
    }

    #[test]
    fn linear_light_is_retuned_for_paper() {
        let light = linear_palette(PaletteId::Daylight);
        assert!(light.light);
        assert_eq!(light.canvas, rgb(0xF7_F8_FA));
        assert_eq!(light.surface_1, rgb(0xFF_FF_FF));
        assert_eq!(light.surface_2, rgb(0xEF_F0_F3));
        assert_eq!(light.ink, rgb(0x1C_1C_1F));
        assert_eq!(light.ink_2, rgb(0x5E_5F_67));
        assert_eq!(light.ink_3, rgb(0x73_75_7F));
        assert_eq!(light.accent_ink, rgb(0x4F_5B_C4));
    }

    #[test]
    fn system_resolves_to_linear_light_or_dark() {
        assert_eq!(PaletteId::System.resolve(false), PaletteId::Daylight);
        assert_eq!(PaletteId::System.resolve(true), PaletteId::Obsidian);
    }

    #[test]
    fn high_contrast_theme_uses_system_colors_and_meets_wcag() {
        let contrast = crate::platform::contrast_preset("night-sky").expect("night sky");
        let mut theme = gpui::component::Theme::default();
        apply_high_contrast(&mut theme, &contrast);
        assert_eq!(theme.background, contrast.window);
        assert_eq!(theme.foreground, contrast.text);
        assert_eq!(theme.border, contrast.text);
        assert_eq!(theme.primary, contrast.highlight);
        assert_eq!(theme.primary_foreground, contrast.highlight_text);
        assert_eq!(theme.sidebar, contrast.window);
        assert_eq!(theme.tokens.border.color, contrast.text);
        assert!(relative_contrast(theme.foreground, theme.background) >= 7.0);
        assert!(relative_contrast(theme.primary, theme.primary_foreground) >= 4.5);
        assert!(relative_contrast(theme.ring, theme.background) >= 3.0);
    }

    #[test]
    fn preset_palettes_are_distinct_and_tinted() {
        let obsidian = token(PaletteId::Obsidian, "background").expect("obsidian");
        for palette_id in [
            PaletteId::DeepSea,
            PaletteId::Twilight,
            PaletteId::EmeraldNight,
            PaletteId::Custom,
        ] {
            let color = token(palette_id, "background").expect("background");
            assert_ne!(
                color, obsidian,
                "{palette_id:?} should not collapse to Linear dark"
            );
        }
        assert_eq!(
            token(PaletteId::Daylight, "background").expect("background"),
            rgb(0xF7_F8_FA)
        );
    }

    #[test]
    fn all_palettes_meet_wcag_contrast_and_focus_ring_thresholds() {
        let custom_accents = [
            rgb(0x3B_82_F6),
            rgb(0x0A_0B_0C),
            rgb(0xFA_FA_FB),
            rgb(0xFF_00_AA),
        ];
        for palette_id in [
            PaletteId::Obsidian,
            PaletteId::Daylight,
            PaletteId::DeepSea,
            PaletteId::Twilight,
            PaletteId::EmeraldNight,
            PaletteId::Custom,
        ] {
            assert_palette_contrast(palette_id);
        }
        for accent in custom_accents {
            let foreground = primary_foreground_for(accent);
            assert!(
                relative_contrast(accent, foreground) >= 4.5,
                "custom accent {accent:?} primary foreground contrast"
            );
            let canvas = token(PaletteId::Obsidian, "background").expect("canvas");
            let ring = accessible_focus_ring(accent, canvas);
            assert!(
                relative_contrast(blend_over(canvas, ring, 0.9), canvas) >= 3.0,
                "custom accent {accent:?} focus ring contrast"
            );
        }
    }

    fn assert_palette_contrast(palette_id: PaletteId) {
        let canvas = token(palette_id, "background").expect("canvas");
        let foreground = token(palette_id, "foreground").expect("foreground");
        let muted = token(palette_id, "muted-foreground").expect("muted");
        let primary = token(palette_id, "primary").expect("primary");
        let primary_fg = token(palette_id, "primary-foreground").expect("primary-fg");
        let ring = token(palette_id, "ring").expect("ring");

        assert!(
            relative_contrast(foreground, canvas) >= 7.0,
            "{palette_id:?} foreground contrast {:.2}",
            relative_contrast(foreground, canvas)
        );
        assert!(
            relative_contrast(muted, canvas) >= 4.5,
            "{palette_id:?} muted contrast {:.2}",
            relative_contrast(muted, canvas)
        );
        assert!(
            relative_contrast(primary, primary_fg) >= 4.5,
            "{palette_id:?} primary contrast {:.2}",
            relative_contrast(primary, primary_fg)
        );
        for status in ["destructive", "success", "warning"] {
            let color = token(palette_id, status).expect("status token");
            assert!(
                relative_contrast(color, canvas) >= 3.0,
                "{palette_id:?} {status} contrast {:.2}",
                relative_contrast(color, canvas)
            );
        }
        assert!(
            relative_contrast(blend_over(canvas, ring, 0.9), canvas) >= 3.0,
            "{palette_id:?} focus ring contrast {:.2}",
            relative_contrast(blend_over(canvas, ring, 0.9), canvas)
        );
    }

    #[test]
    fn token_lookup_covers_core_semantics() {
        assert_eq!(token(PaletteId::Obsidian, "primary"), Some(rgb(0x5E_6A_D2)));
        assert_eq!(token(PaletteId::Obsidian, "sidebar"), Some(rgb(0x0E_0E_10)));
        assert_eq!(layer_alpha(PaletteId::Obsidian, "layer-base"), Some(1.0));
        assert!(layer_alpha(PaletteId::Obsidian, "missing").is_none());
        assert!(token(PaletteId::Obsidian, "not-a-token").is_none());
    }

    #[test]
    fn palette_ids_roundtrip() {
        for palette_id in PaletteId::ALL {
            assert_eq!(PaletteId::from_str(palette_id.as_str()), palette_id);
        }
        assert_eq!(PaletteId::from_str("unknown"), PaletteId::Daylight);
    }

    #[test]
    fn surfaces_are_flat() {
        for background in [gpui::white(), gpui::black()] {
            assert_eq!(card_shadow(background), Vec::new());
            assert_eq!(card_shadow_hover(background), Vec::new());
            assert_eq!(card_shadow_at(background, 0.5), Vec::new());
        }
    }

    #[test]
    fn color_mix_hits_both_endpoints() {
        let from = token(PaletteId::Daylight, "border").expect("border");
        let to = token(PaletteId::Obsidian, "primary").expect("primary");
        assert_eq!(mix_color(from, to, 0.), from);
        assert_eq!(mix_color(from, to, 1.), to);

        let mid = mix_color(from, to, 0.5);
        assert!((mid.a - f32::midpoint(from.a, to.a)).abs() < 1e-6);
        assert!((mid.l - f32::midpoint(from.l, to.l)).abs() < 1e-6);
    }

    #[test]
    fn color_mix_takes_the_short_hue_arc() {
        let from = Hsla {
            h: 0.9,
            s: 0.5,
            l: 0.5,
            a: 1.,
        };
        let to = Hsla {
            h: 0.1,
            s: 0.5,
            l: 0.5,
            a: 1.,
        };
        let mid = mix_color(from, to, 0.5);
        assert!(
            (mid.h - 0.0).abs() < 1e-6 || (mid.h - 1.0).abs() < 1e-6,
            "hue must cross 0, got {}",
            mid.h
        );
    }
}
