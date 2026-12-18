//! Linear 设计语言 token（iter3）：暗色为规范原始值，亮色为同一语言的白昼调校。
//!
//! 暗色：暖黑画布 `#0E0E10`、表面 `#161618/#1D1D20`、7% 白发丝线、三档 ink、
//! indigo `#5E6AD2`（仅选中态与唯一主按钮）。亮色：纸白画布 `#F7F8FA`、白色面板、
//! `#EFF0F3` 抬升面、7% 墨色发丝线。旧调色板 ID 保留用于持久化兼容，统一落到
//! Linear 暗色 / 亮色，不再维护第二份色表。

#![allow(dead_code)]

use gpui::Hsla;

/// 调色板 ID，与前端 `data-palette` 一致；Linear 下 System 跟随系统，
/// Daylight 为 Linear 亮色，其余深色值落到 Linear 暗色。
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

/// 查一个颜色 token；不存在返回 None。
pub fn token(palette: PaletteId, name: &str) -> Option<Hsla> {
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
        "primary" | "sidebar-primary" | "ring" => p.accent,
        "primary-foreground" | "sidebar-primary-foreground" => p.on_accent,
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

/// 按当前画布明暗取 Linear token（界面层只有 `cx.theme().background`，拿不到
/// System 解析后的真实调色板，用亮度还原）。
pub fn token_for(background: Hsla, name: &str) -> Option<Hsla> {
    let resolved = if background.l > 0.5 {
        PaletteId::Daylight
    } else {
        PaletteId::Obsidian
    };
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
    fn legacy_dark_palettes_stay_linear_dark() {
        for palette_id in [
            PaletteId::Obsidian,
            PaletteId::DeepSea,
            PaletteId::Twilight,
            PaletteId::EmeraldNight,
            PaletteId::Custom,
        ] {
            let color = token(palette_id, "background").expect("background");
            assert_eq!(color, rgb(0x0E_0E_10));
        }
        assert_eq!(
            token(PaletteId::Daylight, "background").expect("background"),
            rgb(0xF7_F8_FA)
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
