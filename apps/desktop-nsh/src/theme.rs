//! Linear 设计语言 → NSH 主题 token（暗色为规范原值，亮色为白昼调校）。
//!
//! 暗色：暖黑画布 `#0E0E10`、表面 `#161618/#1D1D20`、7% 白发丝线、三档 ink、
//! indigo `#5E6AD2`（仅选中态与唯一主按钮）。亮色：纸白画布 `#F7F8FA`、白色面板、
//! `#EFF0F3` 抬升面、7% 墨色发丝线。旧调色板 ID 保留用于持久化兼容，统一落到
//! Linear 暗色 / 亮色。

#![allow(dead_code)]

use nsh_core::{element::Rgba, prelude::*};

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

    pub const fn is_dark(self, _system_dark: bool) -> bool {
        !matches!(self, Self::Daylight)
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::System => "跟随系统",
            Self::Obsidian => "暗色",
            Self::DeepSea => "深海蓝",
            Self::Twilight => "暮光紫",
            Self::EmeraldNight => "翡翠夜",
            Self::Daylight => "亮色",
            Self::Custom => "自定义",
        }
    }

    pub const fn label_en(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Obsidian => "Dark",
            Self::DeepSea => "Deep Sea",
            Self::Twilight => "Twilight",
            Self::EmeraldNight => "Emerald Night",
            Self::Daylight => "Light",
            Self::Custom => "Custom",
        }
    }
}

/// 一套已解析的 Linear 颜色与分层透明度。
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
    /// Linear 语义扩展：三档 ink / 抬升表面 / 强调文本。
    pub ink_2: Rgba,
    pub ink_3: Rgba,
    pub surface_2: Rgba,
    pub accent_ink: Rgba,
}

impl Default for Theme {
    fn default() -> Self {
        Self::resolve(PaletteId::Obsidian, true, None)
    }
}

fn rgb(hex: u32) -> Rgba {
    #[allow(clippy::cast_precision_loss)]
    let channel = |shift: u32| ((hex >> shift) & 0xff) as f32 / 255.0;
    Rgba {
        r: channel(16),
        g: channel(8),
        b: channel(0),
        a: 1.0,
    }
}

fn with_alpha(color: Rgba, alpha: f32) -> Rgba {
    Rgba {
        a: alpha.clamp(0.0, 1.0),
        ..color
    }
}

impl Theme {
    /// 解析外观；System 跟随系统，Daylight 为 Linear 亮色，其余落到 Linear 暗色。
    pub fn resolve(palette: PaletteId, system_dark: bool, _custom_accent: Option<&str>) -> Self {
        let palette = palette.resolve(system_dark);
        let dark = palette.is_dark(system_dark);
        if dark {
            let ink = rgb(0xED_ED_EF);
            let white = rgb(0xFF_FF_FF);
            let hairline = with_alpha(white, 0.07);
            let accent = rgb(0x5E_6A_D2);
            Self {
                dark,
                background: rgb(0x0E_0E_10),
                foreground: ink,
                card: rgb(0x16_16_18),
                popover: rgb(0x16_16_18),
                primary: accent,
                primary_foreground: ink,
                secondary: rgb(0x1D_1D_20),
                secondary_foreground: ink,
                muted: rgb(0x16_16_18),
                muted_foreground: rgb(0xA0_A0_A8),
                accent: with_alpha(white, 0.05),
                accent_foreground: ink,
                border: hairline,
                input: hairline,
                ring: accent,
                destructive: rgb(0xF2_78_4B),
                destructive_foreground: ink,
                warning: rgb(0xF0_BF_4C),
                success: rgb(0x4C_B7_82),
                sidebar: rgb(0x0E_0E_10),
                sidebar_foreground: ink,
                sidebar_accent: with_alpha(white, 0.08),
                sidebar_accent_foreground: ink,
                sidebar_border: hairline,
                sidebar_primary: accent,
                sidebar_primary_foreground: ink,
                card_glow: Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                },
                layer_base: 1.0,
                layer_content: 1.0,
                ink_2: rgb(0xA0_A0_A8),
                ink_3: rgb(0x75_75_7D),
                surface_2: rgb(0x1D_1D_20),
                accent_ink: rgb(0x8F_98_F5),
            }
        } else {
            let ink = rgb(0x1C_1C_1F);
            let hairline = with_alpha(rgb(0x0E_0E_10), 0.07);
            let accent = rgb(0x5E_6A_D2);
            Self {
                dark,
                background: rgb(0xF7_F8_FA),
                foreground: ink,
                card: rgb(0xFF_FF_FF),
                popover: rgb(0xFF_FF_FF),
                primary: accent,
                primary_foreground: rgb(0xFA_FA_FB),
                secondary: rgb(0xEF_F0_F3),
                secondary_foreground: ink,
                muted: rgb(0xEF_F0_F3),
                muted_foreground: rgb(0x5E_5F_67),
                accent: with_alpha(ink, 0.05),
                accent_foreground: ink,
                border: hairline,
                input: hairline,
                ring: accent,
                destructive: rgb(0xD1_4A_20),
                destructive_foreground: ink,
                warning: rgb(0xB7_79_1F),
                success: rgb(0x17_8F_5F),
                sidebar: rgb(0xF7_F8_FA),
                sidebar_foreground: ink,
                sidebar_accent: with_alpha(ink, 0.08),
                sidebar_accent_foreground: ink,
                sidebar_border: hairline,
                sidebar_primary: accent,
                sidebar_primary_foreground: rgb(0xFA_FA_FB),
                card_glow: Rgba {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.0,
                },
                layer_base: 1.0,
                layer_content: 1.0,
                ink_2: rgb(0x5E_5F_67),
                ink_3: rgb(0x73_75_7F),
                surface_2: rgb(0xEF_F0_F3),
                accent_ink: rgb(0x4F_5B_C4),
            }
        }
    }

    pub fn opacity(color: Rgba, alpha: f32) -> Rgba {
        Rgba {
            a: (color.a * alpha).clamp(0.0, 1.0),
            ..color
        }
    }

    /// 次级悬停面：surface-2 上叠 5% 前景。
    pub fn secondary_hover(&self) -> Rgba {
        mix(self.secondary, self.foreground, 0.05)
    }

    /// 工具行悬停描边：hairline 过渡到 ink 14%。
    pub fn card_hover_border(&self) -> Rgba {
        mix(self.border, self.foreground, 0.14)
    }

    pub const fn is_light(&self) -> bool {
        !self.dark
    }
}

/// 主题状态全局单例。切换主题/明暗后整棵树按修订号重建。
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

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.002
    }

    #[test]
    fn linear_dark_matches_spec_exactly() {
        let theme = Theme::resolve(PaletteId::Obsidian, false, None);
        assert!(theme.dark);
        assert!(close(theme.background.r, 14.0 / 255.0));
        assert!(close(theme.background.g, 14.0 / 255.0));
        assert!(close(theme.background.b, 16.0 / 255.0));
        assert!(close(theme.card.r, 0.086));
        assert!(close(theme.primary.r, 0.369));
        assert!(close(theme.border.a, 0.07));
        assert!(close(theme.ink_2.r, 0.627));
        assert!(close(theme.ink_3.r, 0.459));
    }

    #[test]
    fn linear_light_is_retuned_for_paper() {
        let theme = Theme::resolve(PaletteId::Daylight, false, None);
        assert!(!theme.dark);
        assert!(theme.background.r > 0.95);
        assert!(theme.card.r > 0.99);
        assert!(close(theme.border.a, 0.07));
        assert!(close(theme.ink_3.r, 0.451));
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
    fn legacy_palettes_stay_linear_dark() {
        for palette in [
            PaletteId::Obsidian,
            PaletteId::DeepSea,
            PaletteId::Twilight,
            PaletteId::EmeraldNight,
            PaletteId::Custom,
        ] {
            let theme = Theme::resolve(palette, false, None);
            assert!(theme.dark);
            assert!(close(theme.background.r, 0.055));
        }
    }

    #[test]
    fn accent_never_takes_custom_value() {
        let theme = Theme::resolve(PaletteId::Custom, false, Some("#12ab34"));
        assert_eq!(theme.primary, rgb(0x5E_6A_D2));
        assert!(close(theme.primary.g, 0.416));
    }

    #[test]
    fn invalid_hex_is_rejected() {
        assert!(parse_hex_color("#xyz").is_none());
        assert!(parse_hex_color("").is_none());
        assert!(parse_hex_color("#fff").is_some());
    }
}
