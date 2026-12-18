//! Linear 设计语言 → rune / rune-kit token（暗色 + 亮色两套，同一套排版与圆角）。
//!
//! 暗色为规范原始值：暖黑画布 `#0E0E10`、表面 `#161618/#1D1D20`、7% 白发丝线、
//! 三档 ink、indigo `#5E6AD2`。亮色为同一语言的白昼调校：冷中性纸白画布
//! `#F7F8FA`（不用纯白、不偏暖灰，避免 ink-3 在白底发脏）、白色数据面板
//! `#FFFFFF`、`#EFF0F3` 抬升面、7% 墨色发丝线、重调的 ink / accent-ink / 语义色。
//! 外观模式：跟随系统（System）/ 亮色（Daylight）/ 暗色（Obsidian）；旧持久化
//! 调色板值保留兼容，其余深色主题仍落到 Linear 暗色。

use rune::{Color, Shadow};
use rune_kit::{
    Elevation, Kit, Palette, PaletteFocus, PaletteSeed, Radius, StateColors, SwitchLook, Type,
};

/// 调色板 ID，与前端 `data-palette` 一致；Linear 下 System 跟随系统，
/// Daylight 为 Linear 亮色，其余深色值落到 Linear 暗色。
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

#[allow(dead_code)]
impl PaletteId {
    /// 设置页历史顺序；界面不再展示主题网格，仅保留给旧数据导入与测试。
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

    /// 从持久化值解析；未知值回退 daylight（保持既有 prefs 兼容）。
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

    /// System 按系统亮暗解析；Daylight 为 Linear 亮色，其余为 Linear 暗色。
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

/// 内联十六进制色（仅用于构建常量色板）。
fn hex_color(value: &str) -> Color {
    rune::theme::hex(value).unwrap_or(Color::TRANSPARENT)
}

/// 解析后的主题 token（应用层自绘用）。
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)]
pub struct Theme {
    /// 当前解析结果是否为亮色外观（System 跟随系统，Daylight 亮色，其余暗色）。
    pub light: bool,
    pub palette: PaletteId,
    /// 窗口使用系统材质（Mica）时仍保持不透明画布，保证规范色值精确。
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
    pub surface_2: Color,
    pub ink_2: Color,
    pub ink_3: Color,
    pub accent_ink: Color,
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
    /// 构建 Linear 主题：System 跟随系统，Daylight 亮色，其余值使用暗色。
    pub fn build(palette: PaletteId, system_dark: bool, _custom_accent: Option<Color>) -> Self {
        let resolved = palette.resolve(system_dark);
        let light = resolved == PaletteId::Daylight;

        let canvas = hex_color(if light { "#F7F8FA" } else { "#0E0E10" });
        let surface_1 = hex_color(if light { "#FFFFFF" } else { "#161618" });
        let surface_2 = hex_color(if light { "#EFF0F3" } else { "#1D1D20" });
        let hairline = hex_color(if light { "#0E0E1012" } else { "#FFFFFF12" });
        let ink = hex_color(if light { "#1C1C1F" } else { "#EDEDEF" });
        let ink_2 = hex_color(if light { "#5E5F67" } else { "#A0A0A8" });
        let ink_3 = hex_color(if light { "#73757F" } else { "#75757D" });
        let accent = hex_color("#5E6AD2");
        let accent_ink = hex_color(if light { "#4F5BC4" } else { "#8F98F5" });
        let urgent = hex_color(if light { "#D14A20" } else { "#F2784B" });
        let warn = hex_color(if light { "#B7791F" } else { "#F0BF4C" });
        let ok = hex_color(if light { "#178F5F" } else { "#4CB782" });
        let hover = hex_color(if light { "#0E0E100D" } else { "#FFFFFF0D" });
        let selected = hex_color(if light { "#0E0E1014" } else { "#FFFFFF14" });
        let scrollbar = hex_color(if light { "#0E0E1024" } else { "#FFFFFF24" });
        let primary_foreground = if light { hex_color("#FAFAFB") } else { ink };
        let diff_line = if light { 0.1 } else { 0.08 };
        let diff_emph = if light { 0.18 } else { 0.14 };

        Self {
            light,
            palette,
            translucent: false,
            background: canvas,
            foreground: ink,
            card: surface_1,
            popover: surface_1,
            sidebar: canvas,
            sidebar_foreground: ink,
            sidebar_accent: selected,
            sidebar_accent_foreground: ink,
            sidebar_primary: accent,
            sidebar_border: hairline,
            muted: surface_1,
            muted_foreground: ink_2,
            secondary: surface_2,
            surface_2,
            ink_2,
            ink_3,
            accent_ink,
            accent: hover,
            accent_foreground: ink,
            primary: accent,
            primary_foreground,
            border: hairline,
            input: hairline,
            ring: accent,
            destructive: urgent,
            success: ok,
            warning: warn,
            info: accent_ink,
            card_glow: Color::TRANSPARENT,
            diff_add_line: ok.alpha(diff_line),
            diff_add_emph: ok.alpha(diff_emph),
            diff_remove_line: urgent.alpha(diff_line),
            diff_remove_emph: urgent.alpha(diff_emph),
            editor_selection_bg: accent.alpha(if light { 0.18 } else { 0.24 }),
            editor_line_highlight_bg: if light {
                ink.alpha(0.04)
            } else {
                Color::WHITE.alpha(0.04)
            },
            scrollbar_slider: scrollbar,
            hero_from: canvas,
            hero_via: canvas,
            hero_to: canvas,
            hero_foreground: ink,
            logo_fg: ink,
            layer_base: 1.0,
            layer_content: 1.0,
        }
    }

    /// 结构层填充：Linear 画布保持不透明，Mica 不再透出破坏精确色值。
    pub fn surface(&self, color: Color) -> Color {
        color.alpha(self.layer_base)
    }

    /// 构造 rune-kit 语义 token，逐项映射到 Linear 色板与字体/圆角尺度。
    pub fn kit(&self) -> Kit {
        let light = self.light;
        let canvas = self.background;
        let ink = self.foreground;
        let surface_1 = self.card;
        let surface_2 = self.secondary;
        let hairline = self.border;
        let accent = self.primary;
        let accent_ink = self.info;
        let urgent = self.destructive;
        let ok = self.success;
        let warn = self.warning;
        let hover = self.accent;
        let pressed = if light {
            ink.alpha(0.08)
        } else {
            Color::WHITE.alpha(0.08)
        };
        let border_strong = if light {
            ink.alpha(0.14)
        } else {
            Color::WHITE.alpha(0.14)
        };
        let contrast_hover = if light {
            ink.alpha(0.06)
        } else {
            Color::WHITE.alpha(0.1)
        };
        let contrast_pressed = if light {
            ink.alpha(0.1)
        } else {
            Color::WHITE.alpha(0.16)
        };
        let scrim = Color::BLACK.alpha(if light { 0.28 } else { 0.45 });
        let depth_top = if light {
            Color::WHITE.alpha(0.9)
        } else {
            Color::WHITE.alpha(0.08)
        };
        let depth_bottom = if light {
            Color::BLACK.alpha(0.08)
        } else {
            Color::BLACK.alpha(0.16)
        };
        let state = |color: Color| StateColors {
            bg: color.alpha(if light { 0.1 } else { 0.12 }),
            fg: color,
            border: color.alpha(0.35),
            icon: color,
        };

        let mut k = Kit::from_palette_focus(
            PaletteSeed {
                bg: canvas,
                fg: ink,
                accent,
            },
            PaletteFocus::Custom(accent),
        );

        k.radius = Radius {
            xs: 6.0,
            sm: 6.0,
            md: 6.0,
            lg: 7.0,
            xl: 14.0,
        };
        let ui = rune::TextStyle::new(15.0, 400.0).lh(20.0);
        k.ty = Type {
            ui,
            ui_medium: rune::TextStyle::new(15.0, 500.0).lh(20.0),
            ui_compact: rune::TextStyle::new(13.0, 400.0).lh(16.0),
            small: rune::TextStyle::new(12.0, 400.0).lh(16.0),
            small_medium: rune::TextStyle::new(12.0, 500.0).lh(16.0),
            body: rune::TextStyle::new(15.0, 400.0).lh(20.0),
            body_medium: rune::TextStyle::new(15.0, 500.0).lh(20.0),
            text_small: rune::TextStyle::new(13.0, 400.0).lh(18.0),
            text_small_medium: rune::TextStyle::new(13.0, 500.0).lh(18.0),
            text_xsmall: rune::TextStyle::new(12.0, 400.0).lh(16.0),
            text_xsmall_medium: rune::TextStyle::new(12.0, 500.0).lh(16.0),
            mono: rune::TextStyle::new(11.0, 400.0).mono().lh(16.0),
        };
        k.c = Palette {
            page: canvas,
            bg_base: canvas,
            bg_deep: canvas,
            layer_01: surface_1,
            layer_02: surface_1,
            layer_03: surface_2,
            layer_04: surface_2,
            bg_inverse: ink,
            bg_contrast: ink,
            bg_button_neutral: surface_1,
            bg_icon_button_contrast: ink,
            bg_accent: accent,
            submit_highlight: Color::WHITE.alpha(if light { 0.14 } else { 0.08 }),
            submit_hover: Color::WHITE.alpha(if light { 0.14 } else { 0.1 }),
            submit_fg: self.primary_foreground,
            submit_icon: ink,
            text_base: ink,
            text_muted: ink.alpha(0.73),
            text_faint: ink.alpha(0.52),
            text_inverse: canvas,
            text_contrast: canvas,
            text_accent: accent_ink,
            icon_base: ink,
            icon_muted: ink.alpha(0.73),
            icon_faint: ink.alpha(0.52),
            icon_inverse: canvas,
            icon_contrast: canvas,
            icon_accent: accent_ink,
            border_muted: hairline,
            border_base: hairline,
            border_strong,
            border_focus: accent,
            hover,
            pressed,
            contrast_hover,
            contrast_pressed,
            scrim,
            depth_top,
            depth_bottom,
            white: Color::WHITE,
            black: Color::BLACK,
            knob: if light { surface_1 } else { self.ink_3 },
            knob_on: if light { Color::WHITE } else { ink },
            success: state(ok),
            warning: state(warn),
            danger: state(urgent),
            info: state(accent_ink),
            surface_base: surface_1,
            surface_weak: surface_2,
            surface_hover: hover,
            surface_raised: surface_1,
            surface_raised_base: surface_1,
            surface_raised_hover: surface_2,
            surface_float: surface_1,
            surface_disabled: surface_2,
            border_weak: hairline,
            border_hover: border_strong,
            border_active: accent,
            border_disabled: hairline,
            text_strong: ink,
            text_weak: ink.alpha(0.73),
            text_invert_strong: canvas,
            icon_weaker: ink.alpha(0.52),
            std_border: hairline,
            std_icon: ink.alpha(0.73),
            std_icon_invert: canvas,
            std_icon_strong: ink,
            std_text: ink,
        };

        // 扁平表面：只有浮起玻璃（菜单/浮层）保留轻微投影。
        let mut elevation = Elevation::default();
        elevation.floating = vec![Shadow {
            x: 0.0,
            y: 8.0,
            blur: 24.0,
            spread: -8.0,
            color: Color::BLACK.alpha(if light { 0.14 } else { 0.35 }),
            inset: false,
        }];
        elevation.overlay = vec![Shadow {
            x: 0.0,
            y: 16.0,
            blur: 40.0,
            spread: -12.0,
            color: Color::BLACK.alpha(if light { 0.18 } else { 0.4 }),
            inset: false,
        }];
        k.elevation = elevation;
        let mut look = SwitchLook::flat(&k);
        look.track_border = 1.0;
        look.track_border_off = hairline;
        look.track_border_on = accent;
        k.metrics.switch_look = Some(look);
        k
    }

    /// 浮层投影（设置 / 关于 / 模态）：亮色用更轻的投影密度。
    pub fn overlay_shadow(&self) -> Shadow {
        Shadow {
            x: 0.0,
            y: 20.0,
            blur: 44.0,
            spread: -12.0,
            color: Color::BLACK.alpha(if self.light { 0.18 } else { 0.42 }),
            inset: false,
        }
    }

    /// 命令面板 / 全局搜索投影。
    pub fn palette_shadow(&self) -> Vec<Shadow> {
        vec![Shadow {
            x: 0.0,
            y: 12.0,
            blur: 28.0,
            spread: -10.0,
            color: Color::BLACK.alpha(if self.light { 0.16 } else { 0.38 }),
            inset: false,
        }]
    }
}

/// 自定义强调色的持久化格式（`#rrggbb`）；旧数据兼容解析，主题固定使用 Linear indigo。
pub fn parse_accent(value: &str) -> Option<Color> {
    rune::theme::hex(value.trim())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_dark_palette_matches_spec_exactly() {
        let theme = Theme::build(PaletteId::Obsidian, true, None);
        assert!(!theme.light, "Obsidian 应为 Linear 暗色");
        assert_eq!(theme.background.hex(), "#0e0e10ff");
        assert_eq!(theme.card.hex(), "#161618ff");
        assert_eq!(theme.secondary.hex(), "#1d1d20ff");
        assert_eq!(theme.border.hex(), "#ffffff12");
        assert_eq!(theme.foreground.hex(), "#ededefff");
        assert_eq!(theme.muted_foreground.hex(), "#a0a0a8ff");
        assert_eq!(theme.ink_3.hex(), "#75757dff");
        assert_eq!(theme.info.hex(), "#8f98f5ff");
        assert_eq!(theme.primary.hex(), "#5e6ad2ff");
        assert_eq!(theme.destructive.hex(), "#f2784bff");
        assert_eq!(theme.warning.hex(), "#f0bf4cff");
        assert_eq!(theme.success.hex(), "#4cb782ff");
    }

    #[test]
    fn linear_light_palette_is_retuned_for_paper() {
        let theme = Theme::build(PaletteId::Daylight, false, None);
        assert!(theme.light, "Daylight 应为 Linear 亮色");
        assert_eq!(theme.background.hex(), "#f7f8faff");
        assert_eq!(theme.card.hex(), "#ffffffff");
        assert_eq!(theme.secondary.hex(), "#eff0f3ff");
        assert_eq!(theme.border.hex(), "#0e0e1012");
        assert_eq!(theme.foreground.hex(), "#1c1c1fff");
        assert_eq!(theme.muted_foreground.hex(), "#5e5f67ff");
        assert_eq!(theme.ink_3.hex(), "#73757fff");
        assert_eq!(theme.info.hex(), "#4f5bc4ff");
        assert_eq!(theme.primary.hex(), "#5e6ad2ff");
        assert_eq!(theme.destructive.hex(), "#d14a20ff");
        assert_eq!(theme.warning.hex(), "#b7791fff");
        assert_eq!(theme.success.hex(), "#178f5fff");
        let kit = theme.kit();
        assert!(!kit.dark, "亮色主题应构建 light Kit");
        assert_eq!(kit.c.bg_base.hex(), "#f7f8faff");
        assert_eq!(kit.c.text_base.hex(), "#1c1c1fff");
    }

    #[test]
    fn system_resolves_to_linear_light_or_dark() {
        assert!(Theme::build(PaletteId::System, false, None).light);
        assert!(!Theme::build(PaletteId::System, true, None).light);
    }

    #[test]
    fn legacy_dark_palettes_stay_linear_dark() {
        for palette in [
            PaletteId::Obsidian,
            PaletteId::DeepSea,
            PaletteId::Twilight,
            PaletteId::EmeraldNight,
            PaletteId::Custom,
        ] {
            let theme = Theme::build(palette, false, None);
            assert!(!theme.light, "{} 应落到 Linear 暗色", palette.as_str());
            assert_eq!(theme.background.hex(), "#0e0e10ff");
        }
    }

    #[test]
    fn kit_uses_linear_radii_and_flat_switch_in_both_appearances() {
        for theme in [
            Theme::build(PaletteId::Daylight, false, None),
            Theme::build(PaletteId::Obsidian, true, None),
        ] {
            let kit = theme.kit();
            assert_eq!(kit.radius.xs, 6.0);
            assert_eq!(kit.radius.md, 6.0);
            assert_eq!(kit.radius.lg, 7.0);
            assert_eq!(kit.radius.xl, 14.0);
            assert_eq!(kit.ty.ui.size, 15.0);
            assert_eq!(kit.elevation.raised.len(), 0);
            let look = kit.metrics.switch_look.expect("flat switch look");
            assert!(!look.sheen && !look.knob_depth);
        }
    }

    #[test]
    fn accent_parser_accepts_hex_only() {
        assert!(parse_accent("#3b82f6").is_some());
        assert!(parse_accent("blue").is_none());
        assert!(parse_accent("#xyz").is_none());
    }
}
