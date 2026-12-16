//! Qraft 主题：7 套前端调色板 + 明暗/系统 + 自定义强调色。
//!
//! 色值真相源是 `apps/desktop/src/styles/globals.css`，经
//! `scripts/gen-gpui-theme.mjs` 生成的 `apps/desktop-gpui/src/theme/generated.rs`
//! 通过 `#[path]` 直接复用；这里只做 OKLCH → sRGB 解析与运行期语义映射，
//! 不维护第二份色表。

#![allow(dead_code)]

use nsh_core::{element::Rgba, prelude::*};

#[path = "../../desktop-gpui/src/theme/generated.rs"]
mod generated;

use generated::ColorSpec;

/// 与前端 `data-palette` / GPUI `PaletteId` 同值的调色板标识。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PaletteId {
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
    pub const ALL: [Self; 7] = [
        Self::System,
        Self::Obsidian,
        Self::DeepSea,
        Self::Twilight,
        Self::EmeraldNight,
        Self::Daylight,
        Self::Custom,
    ];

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

    pub fn parse(value: &str) -> Self {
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

    pub const fn is_dark(self, system_dark: bool) -> bool {
        match self {
            Self::System => system_dark,
            Self::Daylight => false,
            Self::Custom => true,
            _ => true,
        }
    }

    fn table(self) -> &'static [(&'static str, ColorSpec)] {
        match self {
            // System 解析成固定调色板后取表；调用方保证不会直接传入 System。
            Self::System | Self::Daylight => generated::DAYLIGHT,
            Self::Obsidian => generated::OBSIDIAN,
            Self::DeepSea => generated::DEEP_SEA,
            Self::Twilight => generated::TWILIGHT,
            Self::EmeraldNight => generated::EMERALD_NIGHT,
            Self::Custom => generated::CUSTOM,
        }
    }

    fn layers(self) -> &'static [(&'static str, f32)] {
        match self {
            Self::System | Self::Daylight => generated::DAYLIGHT_LAYERS,
            Self::Obsidian => generated::OBSIDIAN_LAYERS,
            Self::DeepSea => generated::DEEP_SEA_LAYERS,
            Self::Twilight => generated::TWILIGHT_LAYERS,
            Self::EmeraldNight => generated::EMERALD_NIGHT_LAYERS,
            Self::Custom => generated::CUSTOM_LAYERS,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::System => "跟随系统",
            Self::Obsidian => "曜石黑",
            Self::DeepSea => "深海蓝",
            Self::Twilight => "暮光紫",
            Self::EmeraldNight => "翡翠夜",
            Self::Daylight => "日间",
            Self::Custom => "自定义",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Obsidian => "Obsidian",
            Self::DeepSea => "Deep Sea",
            Self::Twilight => "Twilight",
            Self::EmeraldNight => "Emerald Night",
            Self::Daylight => "Daylight",
            Self::Custom => "Custom",
        }
    }
}

/// 一套已解析的颜色与分层透明度。
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub background: Rgba,
    pub foreground: Rgba,
    pub card: Rgba,
    pub popover: Rgba,
    pub primary: Rgba,
    pub primary_foreground: Rgba,
    pub secondary: Rgba,
    pub secondary_foreground: Rgba,
    pub muted: Rgba,
    pub muted_foreground: Rgba,
    pub accent: Rgba,
    pub accent_foreground: Rgba,
    pub border: Rgba,
    pub input: Rgba,
    pub ring: Rgba,
    pub destructive: Rgba,
    pub destructive_foreground: Rgba,
    pub warning: Rgba,
    pub success: Rgba,
    pub sidebar: Rgba,
    pub sidebar_foreground: Rgba,
    pub sidebar_accent: Rgba,
    pub sidebar_accent_foreground: Rgba,
    pub sidebar_border: Rgba,
    pub sidebar_primary: Rgba,
    pub sidebar_primary_foreground: Rgba,
    pub card_glow: Rgba,
    pub layer_base: f32,
    pub layer_content: f32,
}

impl Default for Theme {
    fn default() -> Self {
        Self::resolve(PaletteId::Daylight, false, None)
    }
}

impl Theme {
    /// 解析固定调色板；System 按 `system_dark` 落到 Obsidian / Daylight。
    pub fn resolve(palette: PaletteId, system_dark: bool, custom_accent: Option<&str>) -> Self {
        let palette = match palette {
            PaletteId::System => {
                if system_dark {
                    PaletteId::Obsidian
                } else {
                    PaletteId::Daylight
                }
            }
            other => other,
        };
        let dark = palette.is_dark(system_dark);
        let lookup = |name: &str| -> Rgba {
            if palette == PaletteId::Custom
                && let Some(accent) = custom_accent.and_then(parse_hex_color)
                && matches!(
                    name,
                    "primary" | "ring" | "sidebar-primary" | "sidebar-ring"
                )
            {
                return accent;
            }
            let table = palette.table();
            table
                .binary_search_by(|(key, _)| key.cmp(&name))
                .ok()
                .map_or_else(
                    || Rgba {
                        r: 0.5,
                        g: 0.5,
                        b: 0.5,
                        a: 1.0,
                    },
                    |index| resolve_spec(table[index].1),
                )
        };
        let layer = |name: &str| -> f32 {
            palette
                .layers()
                .iter()
                .find(|(key, _)| *key == name)
                .map_or(1.0, |(_, value)| *value)
        };

        let mut theme = Self {
            dark,
            background: lookup("background"),
            foreground: lookup("foreground"),
            card: lookup("card"),
            popover: lookup("popover"),
            primary: lookup("primary"),
            primary_foreground: lookup("primary-foreground"),
            secondary: lookup("secondary"),
            secondary_foreground: lookup("secondary-foreground"),
            muted: lookup("muted"),
            muted_foreground: lookup("muted-foreground"),
            accent: lookup("accent"),
            accent_foreground: lookup("accent-foreground"),
            border: lookup("border"),
            input: lookup("input"),
            ring: lookup("ring"),
            destructive: lookup("destructive"),
            destructive_foreground: lookup("destructive-foreground"),
            warning: lookup("warning"),
            success: lookup("success"),
            sidebar: lookup("sidebar"),
            sidebar_foreground: lookup("sidebar-foreground"),
            sidebar_accent: lookup("sidebar-accent"),
            sidebar_accent_foreground: lookup("sidebar-accent-foreground"),
            sidebar_border: lookup("sidebar-border"),
            sidebar_primary: lookup("sidebar-primary"),
            sidebar_primary_foreground: lookup("sidebar-primary-foreground"),
            card_glow: lookup("card-glow"),
            layer_base: layer("layer-base"),
            layer_content: layer("layer-content"),
        };
        // Custom 调色板：强调色统一覆盖主色与侧栏主色，保持可读前景。
        if palette == PaletteId::Custom
            && let Some(accent) = custom_accent.and_then(parse_hex_color)
        {
            theme.primary = accent;
            theme.ring = accent;
            theme.sidebar_primary = accent;
            theme.sidebar_accent = mix(theme.sidebar, accent, 0.22);
            theme.sidebar_accent_foreground = theme.sidebar_foreground;
        }
        theme
    }

    pub fn opacity(color: Rgba, alpha: f32) -> Rgba {
        Rgba {
            a: (color.a * alpha).clamp(0.0, 1.0),
            ..color
        }
    }

    /// 次级悬停面：`secondary` 上叠 8% 前景。
    pub fn secondary_hover(&self) -> Rgba {
        mix(self.secondary, self.foreground, 0.08)
    }

    /// 工具卡悬停描边：`primary` 30%。
    pub fn card_hover_border(&self) -> Rgba {
        Self::opacity(self.primary, 0.30)
    }
}

fn lookup_spec(table: &'static [(&'static str, ColorSpec)], name: &str) -> Option<ColorSpec> {
    table
        .binary_search_by(|(key, _)| key.cmp(&name))
        .ok()
        .map(|index| table[index].1)
}

/// 主题状态全局单例。切换主题/明暗/强调色后整棵树按修订号重建。
#[derive(Clone, Debug, Default, PartialEq)]
struct ThemeState(Theme);

fn theme_state() -> Signal<ThemeState> {
    global::<ThemeState>()
}

/// 当前主题（读取即订阅）。
pub fn theme() -> Theme {
    theme_state().with(|state| state.0.clone())
}

/// 设置主题并刷新界面。
pub fn set_theme(palette: PaletteId, system_dark: bool, custom_accent: Option<&str>) {
    let resolved = Theme::resolve(palette, system_dark, custom_accent);
    theme_state().set(ThemeState(resolved));
}

/// 解析 `ColorSpec`（OKLCH 走 OKLab → linear sRGB → sRGB）。
pub fn resolve_spec(spec: ColorSpec) -> Rgba {
    match spec {
        ColorSpec::Oklch(l, c, h, a) => oklch_to_rgba(l, c, h, a),
        ColorSpec::Rgba(value) => Rgba {
            r: ((value >> 24) & 0xff) as f32 / 255.0,
            g: ((value >> 16) & 0xff) as f32 / 255.0,
            b: ((value >> 8) & 0xff) as f32 / 255.0,
            a: (value & 0xff) as f32 / 255.0,
        },
    }
}

/// OKLCH → sRGB；越界通道裁剪到 [0, 1]。
pub fn oklch_to_rgba(l: f32, c: f32, h_deg: f32, alpha: f32) -> Rgba {
    let h = h_deg.to_radians();
    let a = c * h.cos();
    let b = c * h.sin();

    let l_ = l + 0.396_337_78 * a + 0.215_803_76 * b;
    let m_ = l - 0.105_561_346 * a - 0.063_854_17 * b;
    let s_ = l - 0.089_484_18 * a - 1.291_485_5 * b;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let r_lin = 4.076_741_7 * l3 - 3.307_711_6 * m3 + 0.230_969_93 * s3;
    let g_lin = -1.268_438 * l3 + 2.609_757_4 * m3 - 0.341_319_4 * s3;
    let b_lin = -0.004_196_086_3 * l3 - 0.703_418_6 * m3 + 1.707_614_7 * s3;

    Rgba {
        r: gamma_encode(r_lin),
        g: gamma_encode(g_lin),
        b: gamma_encode(b_lin),
        a: alpha.clamp(0.0, 1.0),
    }
}

fn gamma_encode(value: f32) -> f32 {
    let value = value.clamp(0.0, 1.0);
    if value <= 0.003_130_8 {
        12.92 * value
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    }
}

/// 解析 `#rrggbb` / `#rgb`。
pub fn parse_hex_color(value: &str) -> Option<Rgba> {
    let hex = value.trim().trim_start_matches('#');
    let (r, g, b) = match hex.len() {
        3 => {
            let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
            let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
            let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
            (r, g, b)
        }
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            (r, g, b)
        }
        _ => return None,
    };
    Some(Rgba {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
        a: 1.0,
    })
}

/// `base` 上叠 `overlay` 的 `alpha`（source-over，sRGB）。
pub fn mix(base: Rgba, overlay: Rgba, alpha: f32) -> Rgba {
    let alpha = alpha.clamp(0.0, 1.0) * overlay.a;
    let out_a = alpha + base.a * (1.0 - alpha);
    if out_a <= f32::EPSILON {
        return Rgba {
            r: 0.0,
            g: 0.0,
            b: 0.0,
            a: 0.0,
        };
    }
    Rgba {
        r: (overlay.r * alpha + base.r * base.a * (1.0 - alpha)) / out_a,
        g: (overlay.g * alpha + base.g * base.a * (1.0 - alpha)) / out_a,
        b: (overlay.b * alpha + base.b * base.a * (1.0 - alpha)) / out_a,
        a: out_a,
    }
}

/// 当前外观是否为深色（用于 `nsh/base` 与自绘层一致）。
pub fn is_dark() -> bool {
    theme().dark
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daylight_and_obsidian_resolve_distinct_backgrounds() {
        let light = Theme::resolve(PaletteId::Daylight, false, None);
        let dark = Theme::resolve(PaletteId::Obsidian, false, None);
        assert!(!light.dark);
        assert!(dark.dark);
        assert!(light.background.r > 0.8);
        assert!(dark.background.r < 0.3);
    }

    #[test]
    fn system_follows_system_dark() {
        let light = Theme::resolve(PaletteId::System, false, None);
        let dark = Theme::resolve(PaletteId::System, true, None);
        assert!(!light.dark);
        assert!(dark.dark);
        assert_ne!(light.background, dark.background);
    }

    #[test]
    fn custom_accent_overrides_primary_and_ring() {
        let theme = Theme::resolve(PaletteId::Custom, false, Some("#12ab34"));
        let accent = parse_hex_color("#12ab34").unwrap();
        assert_eq!(theme.primary, accent);
        assert_eq!(theme.ring, accent);
        assert_eq!(theme.sidebar_primary, accent);
    }

    #[test]
    fn oklch_white_is_white() {
        let white = oklch_to_rgba(1.0, 0.0, 0.0, 1.0);
        assert!((white.r - 1.0).abs() < 0.01);
        assert!((white.g - 1.0).abs() < 0.01);
        assert!((white.b - 1.0).abs() < 0.01);
    }

    #[test]
    fn invalid_hex_is_rejected() {
        assert!(parse_hex_color("#xyz").is_none());
        assert!(parse_hex_color("").is_none());
        assert!(parse_hex_color("#fff").is_some());
    }
}
