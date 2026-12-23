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

/// WCAG 2.x 相对对比度（两个不透明线性 sRGB 颜色）。
fn relative_contrast(a: Color, b: Color) -> f32 {
    let la = a.luminance();
    let lb = b.luminance();
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// 焦点环颜色：以 90% 不透明度叠在底色上时对比度不足 3:1 则逐步混入亮色，保证键盘焦点可见。
fn accessible_focus_ring(accent: Color, canvas: Color) -> Color {
    if relative_contrast(canvas.mix(accent, 0.9), canvas) >= 3.0 {
        return accent;
    }
    let light = hex_color("#FAFAFB");
    for step in 1..=10 {
        let candidate = accent.mix(light, step as f32 * 0.08);
        if relative_contrast(canvas.mix(candidate, 0.9), canvas) >= 3.0 {
            return candidate;
        }
    }
    light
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
    /// 构建主题：Obsidian / Daylight 保持 Linear 规范色值；Deep Sea / Twilight /
    /// Emerald Night 使用与 Tauri 色相一致的深色预设；Custom 在中性深色基底上
    /// 叠加用户强调色。System 先按系统亮暗解析。
    pub fn build(palette: PaletteId, system_dark: bool, custom_accent: Option<Color>) -> Self {
        let resolved = palette.resolve(system_dark);
        match resolved {
            PaletteId::Daylight => Self::linear_light(palette),
            PaletteId::Obsidian | PaletteId::System => Self::linear_dark(palette),
            other => Self::tinted_dark(palette, other, custom_accent),
        }
    }

    fn linear_dark(palette: PaletteId) -> Self {
        let canvas = hex_color("#0E0E10");
        let surface_1 = hex_color("#161618");
        let surface_2 = hex_color("#1D1D20");
        let hairline = hex_color("#FFFFFF12");
        let ink = hex_color("#EDEDEF");
        let ink_2 = hex_color("#A0A0A8");
        let ink_3 = hex_color("#75757D");
        let accent = hex_color("#5E6AD2");
        let accent_ink = hex_color("#8F98F5");
        let urgent = hex_color("#F2784B");
        let warn = hex_color("#F0BF4C");
        let ok = hex_color("#4CB782");
        let hover = hex_color("#FFFFFF0D");
        let selected = hex_color("#FFFFFF14");
        let scrollbar = hex_color("#FFFFFF24");

        Self {
            light: false,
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
            primary_foreground: hex_color("#FAFAFB"),
            border: hairline,
            input: hairline,
            ring: accent,
            destructive: urgent,
            success: ok,
            warning: warn,
            info: accent_ink,
            card_glow: Color::TRANSPARENT,
            diff_add_line: ok.alpha(0.08),
            diff_add_emph: ok.alpha(0.14),
            diff_remove_line: urgent.alpha(0.08),
            diff_remove_emph: urgent.alpha(0.14),
            editor_selection_bg: accent.alpha(0.24),
            editor_line_highlight_bg: Color::WHITE.alpha(0.04),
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

    fn linear_light(palette: PaletteId) -> Self {
        let canvas = hex_color("#F7F8FA");
        let surface_1 = hex_color("#FFFFFF");
        let surface_2 = hex_color("#EFF0F3");
        let hairline = hex_color("#0E0E1012");
        let ink = hex_color("#1C1C1F");
        let ink_2 = hex_color("#5E5F67");
        let ink_3 = hex_color("#73757F");
        let accent = hex_color("#5E6AD2");
        let accent_ink = hex_color("#4F5BC4");
        let urgent = hex_color("#D14A20");
        let warn = hex_color("#B7791F");
        let ok = hex_color("#178F5F");
        let hover = hex_color("#0E0E100D");
        let selected = hex_color("#0E0E1014");
        let scrollbar = hex_color("#0E0E1024");
        let primary_foreground = hex_color("#FAFAFB");

        Self {
            light: true,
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
            diff_add_line: ok.alpha(0.1),
            diff_add_emph: ok.alpha(0.18),
            diff_remove_line: urgent.alpha(0.1),
            diff_remove_emph: urgent.alpha(0.18),
            editor_selection_bg: accent.alpha(0.18),
            editor_line_highlight_bg: ink.alpha(0.04),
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

    /// 深色预设与 Custom：沿用 Linear 的排版/圆角/表面层级，背景色相与主色跟着
    /// Tauri 预设（Deep Sea 220° / Twilight 25° / Emerald Night 162°）。
    fn tinted_dark(palette: PaletteId, resolved: PaletteId, custom_accent: Option<Color>) -> Self {
        let (hue, chroma) = match resolved {
            PaletteId::DeepSea => (220.0_f32, 0.16_f32),
            PaletteId::Twilight => (25.0_f32, 0.2_f32),
            PaletteId::EmeraldNight => (162.0_f32, 0.16_f32),
            _ => (0.0_f32, 0.0_f32),
        };
        let neutral = resolved == PaletteId::Custom;
        let bg_c = if neutral { 0.0 } else { 0.01 };
        let canvas = rune::oklch(0.16, bg_c, hue);
        let surface_1 = rune::oklch(0.21, bg_c, hue);
        let surface_2 = rune::oklch(0.27, bg_c, hue);
        let ink = rune::oklch(0.96, bg_c, hue);
        let ink_2 = rune::oklch(0.68, bg_c * 2.0, hue);
        let ink_3 = rune::oklch(0.6, bg_c * 1.5, hue);
        let accent = if neutral {
            custom_accent.unwrap_or_else(|| hex_color("#3B82F6"))
        } else {
            rune::oklch(0.62, chroma, hue)
        };
        let accent_ink = accent.mix(Color::WHITE, 0.28);
        let urgent = rune::oklch(0.704, 0.191, 22.216);
        let warn = rune::oklch(0.8, 0.13, 75.0);
        let ok = rune::oklch(0.72, 0.15, 155.0);
        let hairline = Color::WHITE.alpha(0.10);
        let input_line = Color::WHITE.alpha(0.15);
        let hover = Color::WHITE.alpha(0.05);
        let selected = accent.alpha(0.18);
        // 高对比：在深/浅前景中取与主色对比度更高者，保证按钮文字达到 WCAG AA（≥4.5:1）。
        let dark_ink = hex_color("#0E0E10");
        let light_ink = hex_color("#FAFAFB");
        let primary_foreground =
            if relative_contrast(accent, dark_ink) >= relative_contrast(accent, light_ink) {
                dark_ink
            } else {
                light_ink
            };

        Self {
            light: false,
            palette,
            translucent: false,
            background: canvas,
            foreground: ink,
            card: surface_1,
            popover: surface_1,
            sidebar: rune::oklch(0.18, bg_c, hue),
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
            input: input_line,
            ring: accessible_focus_ring(accent, canvas),
            destructive: urgent,
            success: ok,
            warning: warn,
            info: accent_ink,
            card_glow: Color::TRANSPARENT,
            diff_add_line: ok.alpha(0.08),
            diff_add_emph: ok.alpha(0.14),
            diff_remove_line: urgent.alpha(0.08),
            diff_remove_emph: urgent.alpha(0.14),
            editor_selection_bg: accent.alpha(0.24),
            editor_line_highlight_bg: Color::WHITE.alpha(0.04),
            scrollbar_slider: Color::WHITE.alpha(0.14),
            hero_from: accent.mix(canvas, 0.45),
            hero_via: accent.mix(canvas, 0.72),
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

    /// 应用系统高对比 / 强制配色（Windows Contrast Themes / forced-colors）。
    ///
    /// 系统只给出有限语义色，这里覆盖应用自绘区域的主色与表面，避免 Continue/卡片仍使用
    /// 低对比的装饰色；控件级边框与焦点环由 `kit_accessible` 同步为系统高对比色。
    pub fn apply_system_contrast(&mut self, contrast: rune::SystemContrast) {
        self.light = contrast.window.luminance() > 0.5;
        self.translucent = false;
        self.background = contrast.window;
        self.foreground = contrast.text;
        self.card = contrast.button;
        self.popover = contrast.window;
        self.sidebar = contrast.window;
        self.sidebar_foreground = contrast.text;
        self.sidebar_accent = contrast.highlight;
        self.sidebar_accent_foreground = contrast.highlight_text;
        self.sidebar_primary = contrast.highlight;
        self.sidebar_border = contrast.text;
        self.muted = contrast.button;
        self.muted_foreground = contrast.text;
        self.secondary = contrast.button;
        self.surface_2 = contrast.button;
        self.ink_2 = contrast.text;
        self.ink_3 = contrast.disabled;
        self.accent_ink = contrast.link;
        self.accent = contrast.highlight;
        self.accent_foreground = contrast.highlight_text;
        self.primary = contrast.highlight;
        self.primary_foreground = contrast.highlight_text;
        self.border = contrast.text;
        self.input = contrast.text;
        self.ring = contrast.highlight;
        self.destructive = contrast.link;
        self.success = contrast.text;
        self.warning = contrast.text;
        self.info = contrast.link;
        self.card_glow = Color::TRANSPARENT;
        self.diff_add_line = contrast.highlight.alpha(0.24);
        self.diff_add_emph = contrast.highlight.alpha(0.45);
        self.diff_remove_line = contrast.link.alpha(0.24);
        self.diff_remove_emph = contrast.link.alpha(0.45);
        self.editor_selection_bg = contrast.highlight.alpha(0.35);
        self.editor_line_highlight_bg = contrast.button;
        self.scrollbar_slider = contrast.text;
        self.hero_from = contrast.window;
        self.hero_via = contrast.window;
        self.hero_to = contrast.window;
        self.hero_foreground = contrast.text;
        self.logo_fg = contrast.text;
        self.layer_base = 1.0;
        self.layer_content = 0.0;
    }

    /// 构造 rune-kit 语义 token，并接入系统增加对比度 / 强制配色开关。
    ///
    /// `increased_contrast` 走 rune-kit 的提升对比度 token；`forced` 存在时控件改用
    /// 2px 实线边框与系统高亮焦点环，匹配 Windows 高对比主题的可见性要求。
    pub fn kit_accessible(&self, increased_contrast: bool, forced: Option<Color>) -> Kit {
        let mut k = self.kit();
        if increased_contrast {
            k = k.increased_contrast();
        }
        if let Some(highlight) = forced {
            let text = self.foreground;
            k.forced = Some(highlight);
            k.c.text_base = text;
            k.c.text_strong = text;
            k.c.text_weak = text;
            k.c.text_muted = text;
            k.c.text_faint = text;
            k.c.icon_base = text;
            k.c.icon_muted = text;
            k.c.icon_faint = text;
            k.c.icon_weaker = text;
            k.c.border_muted = text;
            k.c.border_weak = text;
            k.c.border_base = text;
            k.c.border_strong = text;
            k.c.border_hover = highlight;
            k.c.border_active = highlight;
            k.c.border_disabled = text;
            k.c.border_focus = highlight;
            k.c.std_border = text;
            k.c.bg_base = self.background;
            k.c.bg_deep = self.background;
            k.c.page = self.background;
            k.c.layer_01 = self.card;
            k.c.layer_02 = self.card;
            k.c.layer_03 = self.card;
            k.c.layer_04 = self.card;
            k.c.surface_base = self.card;
            k.c.surface_raised = self.card;
            k.c.surface_float = self.background;
        }
        k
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

/// 规范化自定义强调色：接受 `#RRGGBB` 或 `RRGGBB`，返回小写 `#rrggbb`。
pub fn normalize_accent(value: &str) -> Option<String> {
    let trimmed = value.trim();
    let with_hash = if trimmed.starts_with('#') {
        trimmed.to_string()
    } else {
        format!("#{trimmed}")
    };
    if with_hash.len() != 7 || !with_hash[1..].chars().all(|ch| ch.is_ascii_hexdigit()) {
        return None;
    }
    let color = rune::theme::hex(&with_hash)?;
    let hex = color.hex();
    Some(hex[..7].to_string())
}

/// 自定义强调色解析：仅接受 6 位十六进制（`#RRGGBB` / `RRGGBB`）。
pub fn parse_accent(value: &str) -> Option<Color> {
    normalize_accent(value).and_then(|hex| rune::theme::hex(&hex))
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
    fn dark_presets_are_distinct_and_match_tauri_hues() {
        let obsidian = Theme::build(PaletteId::Obsidian, true, None);
        let deep_sea = Theme::build(PaletteId::DeepSea, true, None);
        let twilight = Theme::build(PaletteId::Twilight, true, None);
        let emerald = Theme::build(PaletteId::EmeraldNight, true, None);
        for (name, theme) in [
            ("deep-sea", deep_sea),
            ("twilight", twilight),
            ("emerald-night", emerald),
        ] {
            assert!(!theme.light, "{name} 应为深色");
            assert_ne!(
                theme.background.hex(),
                obsidian.background.hex(),
                "{name} 背景应与 Obsidian 不同"
            );
            assert_ne!(
                theme.primary.hex(),
                obsidian.primary.hex(),
                "{name} 主色应不同"
            );
        }
        assert_ne!(deep_sea.background.hex(), twilight.background.hex());
        assert_ne!(twilight.background.hex(), emerald.background.hex());
    }

    #[test]
    fn custom_palette_applies_accent_and_switches_foreground() {
        let accent = parse_accent("#10b981").expect("valid accent");
        let theme = Theme::build(PaletteId::Custom, true, Some(accent));
        assert!(!theme.light);
        assert_eq!(theme.primary.hex(), accent.hex());
        assert_eq!(theme.ring.hex(), accent.hex());
        assert_eq!(theme.sidebar_primary.hex(), accent.hex());
        assert_eq!(
            theme.primary_foreground.hex(),
            "#0e0e10ff",
            "中亮强调色应自动选深色前景以满足 ≥4.5:1 对比度"
        );

        let light_accent = parse_accent("#fde047").expect("valid light accent");
        let light_theme = Theme::build(PaletteId::Custom, true, Some(light_accent));
        assert_eq!(light_theme.primary.hex(), light_accent.hex());
        assert_eq!(light_theme.primary_foreground.hex(), "#0e0e10ff");

        let dark_accent = parse_accent("#1d4ed8").expect("valid dark accent");
        let dark_theme = Theme::build(PaletteId::Custom, true, Some(dark_accent));
        assert_eq!(dark_theme.primary_foreground.hex(), "#fafafbff");

        let fallback = Theme::build(PaletteId::Custom, true, None);
        assert_eq!(fallback.primary.hex(), "#3b82f6ff");
    }

    #[test]
    fn all_palettes_meet_wcag_contrast_and_focus_ring_thresholds() {
        let mut cases = vec![
            ("obsidian", Theme::build(PaletteId::Obsidian, true, None)),
            ("daylight", Theme::build(PaletteId::Daylight, false, None)),
            ("deep-sea", Theme::build(PaletteId::DeepSea, true, None)),
            ("twilight", Theme::build(PaletteId::Twilight, true, None)),
            (
                "emerald-night",
                Theme::build(PaletteId::EmeraldNight, true, None),
            ),
            ("custom", Theme::build(PaletteId::Custom, true, None)),
        ];
        for accent in ["#10b981", "#1d4ed8", "#fde047", "#e11d48"] {
            let parsed = parse_accent(accent).expect("valid accent");
            cases.push((
                "custom-accent",
                Theme::build(PaletteId::Custom, true, Some(parsed)),
            ));
        }
        for (name, theme) in cases {
            let fg = relative_contrast(theme.foreground, theme.background);
            assert!(fg >= 7.0, "{name}: 正文对比度 {fg:.2} 应 ≥7:1");
            let muted = relative_contrast(theme.muted_foreground, theme.background);
            assert!(muted >= 4.5, "{name}: 次文本对比度 {muted:.2} 应 ≥4.5:1");
            let primary = relative_contrast(theme.primary, theme.primary_foreground);
            assert!(
                primary >= 4.5,
                "{name}: 主按钮文字对比度 {primary:.2} 应 ≥4.5:1"
            );
            let ring = relative_contrast(theme.background.mix(theme.ring, 0.9), theme.background);
            assert!(ring >= 3.0, "{name}: 焦点环对比度 {ring:.2} 应 ≥3:1");
            for (label, color) in [
                ("destructive", theme.destructive),
                ("success", theme.success),
                ("warning", theme.warning),
            ] {
                let ratio = relative_contrast(color, theme.background);
                assert!(ratio >= 3.0, "{name}: {label} 对比度 {ratio:.2} 应 ≥3:1");
            }
        }
    }

    #[test]
    fn system_contrast_override_and_accessible_kit_are_high_contrast() {
        let contrast = rune::SystemContrast {
            window: hex_color("#000000"),
            text: hex_color("#FFFFFF"),
            highlight: hex_color("#FFFF00"),
            highlight_text: hex_color("#000000"),
            disabled: hex_color("#C0C0C0"),
            button: hex_color("#101010"),
            button_text: hex_color("#FFFFFF"),
            link: hex_color("#00FFFF"),
        };
        let mut theme = Theme::build(PaletteId::Obsidian, true, None);
        theme.apply_system_contrast(contrast);
        assert!(!theme.light);
        assert_eq!(theme.background.hex(), "#000000ff");
        assert_eq!(theme.foreground.hex(), "#ffffffff");
        assert_eq!(theme.border.hex(), "#ffffffff");
        assert_eq!(theme.primary.hex(), "#ffff00ff");
        assert_eq!(theme.primary_foreground.hex(), "#000000ff");
        assert!(relative_contrast(theme.foreground, theme.background) >= 7.0);

        let kit = theme.kit_accessible(true, Some(contrast.highlight));
        assert!(kit.is_increased_contrast());
        assert_eq!(kit.forced, Some(contrast.highlight));
        assert_eq!(kit.c.text_base.hex(), "#ffffffff");
        assert_eq!(kit.c.text_muted.hex(), "#ffffffff");
        assert_eq!(kit.c.border_base.hex(), "#ffffffff");
        assert_eq!(kit.c.bg_base.hex(), "#000000ff");
        assert_eq!(kit.c.bg_accent.hex(), "#ffff00ff");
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
    fn accent_parser_accepts_six_digit_hex_only() {
        assert_eq!(normalize_accent("#3B82F6").as_deref(), Some("#3b82f6"));
        assert_eq!(normalize_accent("3b82f6").as_deref(), Some("#3b82f6"));
        assert!(parse_accent("#3b82f6").is_some());
        assert!(parse_accent("blue").is_none());
        assert!(parse_accent("#xyz").is_none());
        assert!(parse_accent("#3b82f").is_none());
        assert!(parse_accent("#3b82f6ff").is_none());
    }
}
