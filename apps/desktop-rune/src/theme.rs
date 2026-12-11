//! Qraft 调色板 → rune / rune-kit token。
//!
//! 颜色真相源仍是 `apps/desktop/src/styles/globals.css`；`apps/desktop-gpui/src/theme/generated.rs`
//! 是脚本生成的静态表。这里通过 `#[path]` 复用同一份生成物，保证 GPUI 版与
//! rune 版颜色逐 token 一致，不再手工抄一份。
//!
//! 7 套调色板：system（跟随系统）、obsidian、deep-sea、twilight、emerald-night、
//! daylight、custom。system 解析为 obsidian/daylight；custom 支持自定义强调色。

use rune::theme::hex;
use rune::{Color, Shadow, oklcha};
use rune_kit::{Kit, Palette, PaletteFocus, PaletteSeed, Radius, StateColors};

#[path = "../../desktop-gpui/src/theme/generated.rs"]
#[allow(dead_code)]
mod generated;

pub use generated::ColorSpec;

/// 调色板 ID，与前端 `data-palette` 一致。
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
    /// 设置页展示顺序（与 Tauri 主题网格一致）。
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

    /// 从持久化值解析；未知值回退 daylight（与 GPUI 版一致）。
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

    /// system 解析为固定调色板；其余原样返回。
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

    fn table(self) -> &'static [(&'static str, ColorSpec)] {
        match self {
            Self::System | Self::Daylight => generated::DAYLIGHT,
            Self::Obsidian => generated::OBSIDIAN,
            Self::DeepSea => generated::DEEP_SEA,
            Self::Twilight => generated::TWILIGHT,
            Self::EmeraldNight => generated::EMERALD_NIGHT,
            Self::Custom => generated::CUSTOM,
        }
    }
}

/// 生成物的颜色规格转 rune 颜色。
fn resolve(spec: ColorSpec) -> Color {
    match spec {
        ColorSpec::Oklch(l, c, h, a) => oklcha(l, c, h, a),
        ColorSpec::Rgba(value) => Color {
            r: ((value >> 24) & 0xff) as f32 / 255.0,
            g: ((value >> 16) & 0xff) as f32 / 255.0,
            b: ((value >> 8) & 0xff) as f32 / 255.0,
            a: (value & 0xff) as f32 / 255.0,
        },
    }
}

/// 解析后的主题 token（应用层自绘用）。
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct Theme {
    pub light: bool,
    pub palette: PaletteId,
    /// 窗口使用系统材质（Mica）时，结构层按 `layer_base` 透明度叠加。
    pub translucent: bool,
    pub background: Color,
    pub foreground: Color,
    pub card: Color,
    pub popover: Color,
    pub sidebar: Color,
    pub sidebar_foreground: Color,
    pub sidebar_accent: Color,
    pub sidebar_accent_foreground: Color,
    pub sidebar_primary: Color,
    pub sidebar_border: Color,
    pub muted: Color,
    pub muted_foreground: Color,
    pub secondary: Color,
    pub accent: Color,
    pub accent_foreground: Color,
    pub primary: Color,
    pub primary_foreground: Color,
    pub border: Color,
    pub input: Color,
    pub ring: Color,
    pub destructive: Color,
    pub success: Color,
    pub warning: Color,
    pub info: Color,
    pub card_glow: Color,
    pub diff_add_line: Color,
    pub diff_add_emph: Color,
    pub diff_remove_line: Color,
    pub diff_remove_emph: Color,
    pub editor_selection_bg: Color,
    pub editor_line_highlight_bg: Color,
    pub scrollbar_slider: Color,
    pub hero_from: Color,
    pub hero_via: Color,
    pub hero_to: Color,
    pub hero_foreground: Color,
    pub logo_fg: Color,
    pub layer_base: f32,
    pub layer_content: f32,
}

impl Theme {
    /// 解析调色板（system 先按系统亮暗解析），custom 可覆盖强调色。
    pub fn build(palette: PaletteId, system_dark: bool, custom_accent: Option<Color>) -> Self {
        let resolved = palette.resolve(system_dark);
        let table = resolved.table();
        let find = |name: &str| {
            table
                .binary_search_by(|(candidate, _)| candidate.cmp(&name))
                .ok()
                .map(|index| resolve(table[index].1))
        };
        let token = |name: &str| find(name).unwrap_or(Color::TRANSPARENT);
        let layers = match resolved {
            PaletteId::Obsidian => generated::OBSIDIAN_LAYERS,
            PaletteId::DeepSea => generated::DEEP_SEA_LAYERS,
            PaletteId::Twilight => generated::TWILIGHT_LAYERS,
            PaletteId::EmeraldNight => generated::EMERALD_NIGHT_LAYERS,
            PaletteId::Daylight | PaletteId::System => generated::DAYLIGHT_LAYERS,
            PaletteId::Custom => generated::CUSTOM_LAYERS,
        };
        let layer = |name: &str| {
            layers
                .binary_search_by(|(candidate, _)| candidate.cmp(&name))
                .ok()
                .map_or(1.0, |index| layers[index].1)
        };

        let background = token("background");
        let foreground = token("foreground");
        let (primary, primary_foreground) = if resolved == PaletteId::Custom
            && let Some(accent) = custom_accent
        {
            (
                accent,
                if accent.luminance() > 0.55 {
                    Color::BLACK
                } else {
                    Color::WHITE
                },
            )
        } else {
            (token("primary"), token("primary-foreground"))
        };

        let light = background.luminance() > 0.5;
        Self {
            light,
            palette,
            translucent: false,
            background,
            foreground,
            card: token("card"),
            popover: token("popover"),
            sidebar: token("sidebar"),
            sidebar_foreground: token("sidebar-foreground"),
            sidebar_accent: token("sidebar-accent"),
            sidebar_accent_foreground: token("sidebar-accent-foreground"),
            sidebar_primary: token("sidebar-primary"),
            sidebar_border: token("sidebar-border"),
            muted: token("muted"),
            muted_foreground: token("muted-foreground"),
            secondary: token("secondary"),
            accent: token("accent"),
            accent_foreground: token("accent-foreground"),
            primary,
            primary_foreground,
            border: token("border"),
            input: token("input"),
            ring: primary,
            destructive: token("destructive"),
            success: token("success"),
            warning: token("warning"),
            info: token("info"),
            card_glow: token("card-glow"),
            diff_add_line: token("diff-add-line"),
            diff_add_emph: token("diff-add-emph"),
            diff_remove_line: token("diff-remove-line"),
            diff_remove_emph: token("diff-remove-emph"),
            editor_selection_bg: token("editor-selection-bg"),
            editor_line_highlight_bg: token("editor-line-highlight-bg"),
            scrollbar_slider: token("scrollbar-slider-bg"),
            hero_from: token("hero-from"),
            hero_via: token("hero-via"),
            hero_to: token("hero-to"),
            hero_foreground: token("hero-foreground"),
            logo_fg: token("logo-fg"),
            layer_base: layer("layer-base"),
            layer_content: layer("layer-content"),
        }
    }

    /// 结构层填充：Mica 生效时按 `layer_base` 透明，让系统材质透出。
    pub fn surface(&self, color: Color) -> Color {
        if self.translucent {
            color.alpha(self.layer_base)
        } else {
            color
        }
    }

    /// 构造 rune-kit 语义 token。
    ///
    /// 先由 `from_palette` 派生完整、可通过对比度检查的一套，再用 Qraft 的
    /// 精确 token 覆盖页面/卡片/边框/文本/强调色，避免组件继承陌生配色。
    pub fn kit(&self) -> Kit {
        let mut k = Kit::from_palette_focus(
            PaletteSeed {
                bg: self.background,
                fg: self.foreground,
                accent: self.primary,
            },
            PaletteFocus::Custom(self.ring),
        );
        let ink = self.foreground;
        let hover = ink.alpha(if self.light { 0.05 } else { 0.06 });
        let pressed = ink.alpha(if self.light { 0.09 } else { 0.1 });
        let state = |color: Color| StateColors {
            bg: color.alpha(0.12),
            fg: color,
            border: color.alpha(0.4),
            icon: color,
        };
        k.radius = Radius {
            xs: 3.0,
            sm: 4.0,
            md: 6.0,
            lg: 8.0,
            xl: 12.0,
        };
        k.c = Palette {
            page: self.background,
            bg_base: self.background,
            bg_deep: self.sidebar,
            layer_01: self.card,
            layer_02: self.popover,
            layer_03: self.secondary,
            layer_04: self.muted,
            bg_inverse: self.foreground,
            bg_contrast: self.foreground,
            bg_button_neutral: self.card,
            bg_icon_button_contrast: self.foreground,
            bg_accent: self.primary,
            submit_highlight: Color::WHITE.alpha(0.18),
            submit_hover: Color::WHITE.alpha(0.12),
            submit_fg: self.primary_foreground,
            submit_icon: self.primary_foreground,
            text_base: ink,
            text_muted: self.muted_foreground,
            text_faint: self.muted_foreground.alpha(0.72),
            text_inverse: self.background,
            text_contrast: self.background,
            text_accent: self.primary,
            icon_base: ink,
            icon_muted: self.muted_foreground,
            icon_faint: self.muted_foreground.alpha(0.72),
            icon_inverse: self.background,
            icon_contrast: self.background,
            icon_accent: self.primary,
            border_muted: self.border.alpha(0.65),
            border_base: self.border,
            border_strong: self.border,
            border_focus: self.ring,
            hover,
            pressed,
            contrast_hover: Color::WHITE.alpha(0.12),
            contrast_pressed: Color::WHITE.alpha(0.2),
            scrim: Color::BLACK.alpha(if self.light { 0.28 } else { 0.42 }),
            depth_top: Color::WHITE.alpha(if self.light { 0.5 } else { 0.12 }),
            depth_bottom: Color::BLACK.alpha(if self.light { 0.06 } else { 0.25 }),
            white: Color::WHITE,
            black: Color::BLACK,
            knob: Color::WHITE,
            knob_on: self.primary_foreground,
            success: state(self.success),
            warning: state(self.warning),
            danger: state(self.destructive),
            info: state(self.info),
            surface_base: self.card,
            surface_weak: self.muted,
            surface_hover: self.accent,
            surface_raised: self.popover,
            surface_raised_base: self.popover,
            surface_raised_hover: self.secondary,
            surface_float: self.popover,
            surface_disabled: self.muted,
            border_weak: self.border.alpha(0.6),
            border_hover: self.border,
            border_active: self.primary,
            border_disabled: self.border,
            text_strong: ink,
            text_weak: self.muted_foreground,
            text_invert_strong: self.background,
            icon_weaker: self.muted_foreground.alpha(0.7),
            std_border: self.border,
            std_icon: ink,
            std_icon_invert: self.background,
            std_icon_strong: ink,
            std_text: ink,
        };
        k
    }

    /// 卡片投影：`--shadow-card`。
    pub fn card_shadow(&self) -> Vec<Shadow> {
        if !self.light {
            return vec![Shadow {
                x: 0.0,
                y: 1.0,
                blur: 2.0,
                spread: 0.0,
                color: Color::BLACK.alpha(0.35),
                inset: false,
            }];
        }
        vec![
            Shadow {
                x: 0.0,
                y: 1.0,
                blur: 2.0,
                spread: 0.0,
                color: Color::BLACK.alpha(0.04),
                inset: false,
            },
            Shadow {
                x: 0.0,
                y: 1.0,
                blur: 3.0,
                spread: 0.0,
                color: Color::BLACK.alpha(0.05),
                inset: false,
            },
        ]
    }

    /// 卡片悬停投影：`--shadow-card-hover`。
    #[allow(dead_code)]
    pub fn card_shadow_hover(&self) -> Shadow {
        if self.light {
            Shadow {
                x: 0.0,
                y: 4.0,
                blur: 12.0,
                spread: 0.0,
                color: Color::BLACK.alpha(0.09),
                inset: false,
            }
        } else {
            Shadow {
                x: 0.0,
                y: 4.0,
                blur: 14.0,
                spread: 0.0,
                color: Color::BLACK.alpha(0.5),
                inset: false,
            }
        }
    }

    /// 浮层投影（设置 / 关于，`shadow-2xl` 近似）。
    pub fn overlay_shadow() -> Shadow {
        Shadow {
            x: 0.0,
            y: 24.0,
            blur: 48.0,
            spread: -12.0,
            color: Color::BLACK.alpha(0.28),
            inset: false,
        }
    }

    /// 命令面板 / 全局搜索投影（`shadow-lg` 近似）。
    pub fn palette_shadow() -> Vec<Shadow> {
        vec![
            Shadow {
                x: 0.0,
                y: 10.0,
                blur: 15.0,
                spread: -3.0,
                color: Color::BLACK.alpha(0.12),
                inset: false,
            },
            Shadow {
                x: 0.0,
                y: 4.0,
                blur: 6.0,
                spread: -4.0,
                color: Color::BLACK.alpha(0.1),
                inset: false,
            },
        ]
    }
}

/// 自定义强调色的持久化格式（`#rrggbb`）；非法值回退默认蓝。
pub fn parse_accent(value: &str) -> Option<Color> {
    hex(value.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daylight_is_light_and_obsidian_dark() {
        let dark = Theme::build(PaletteId::Obsidian, true, None);
        assert!(!dark.light, "obsidian must be dark");
        let light = Theme::build(PaletteId::Daylight, false, None);
        assert!(light.light, "daylight must be light");
    }

    #[test]
    fn system_resolves_by_os_appearance() {
        let dark = Theme::build(PaletteId::System, true, None);
        let light = Theme::build(PaletteId::System, false, None);
        assert!(!dark.light);
        assert!(light.light);
    }

    #[test]
    fn custom_accent_replaces_primary() {
        let accent = hex("#e5484d").expect("hex");
        let theme = Theme::build(PaletteId::Custom, true, Some(accent));
        assert_eq!(theme.primary, accent);
        assert_eq!(theme.kit().c.bg_accent, accent);
    }

    #[test]
    fn every_palette_has_tokens_and_sorted_tables() {
        for palette in PaletteId::ALL {
            let theme = Theme::build(palette, true, None);
            for (name, value) in [
                ("background", theme.background),
                ("foreground", theme.foreground),
                ("card", theme.card),
                ("primary", theme.primary),
            ] {
                assert!(
                    value.a > 0.0 || name == "card",
                    "{} has no {}",
                    palette.as_str(),
                    name
                );
            }
            let resolved = palette.resolve(true);
            for pair in resolved.table().windows(2) {
                assert!(
                    pair[0].0 < pair[1].0,
                    "{} tokens must be sorted",
                    palette.as_str()
                );
            }
        }
    }

    #[test]
    fn accent_parser_accepts_hex_only() {
        assert!(parse_accent("#3b82f6").is_some());
        assert!(parse_accent("blue").is_none());
        assert!(parse_accent("#xyz").is_none());
    }
}
