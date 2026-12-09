//! Qraft 主题 token。
//!
//! 颜色真相源仍是 `src/styles/globals.css`；`scripts/gen-gpui-theme.mjs`
//! 把可静态解析的 token 生成到这里。`color-mix()`、阴影、字体栈在 M1
//! 的应用层派生，不进入生成物。
//!
//! 7 套调色板：default（`:root` fallback）、obsidian、deep-sea、twilight、
//! emerald-night、daylight、custom。每套自带固定明暗（daylight 亮，其余暗）。

// M1 才把 token 应用到 gpui Theme；M0 先生成并单测。
#![allow(dead_code)]

use gpui::Hsla;
use gpui::component::theme::oklch;

mod generated;

pub use generated::ColorSpec;

/// 调色板 ID，与前端 `data-palette` 一致。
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
            // `default` 是旧版 GPUI prefs 的 fallback 值，等价 daylight。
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
}

/// 查一个颜色 token；不存在返回 None。
pub fn token(palette: PaletteId, name: &str) -> Option<Hsla> {
    let table = palette.table();
    let index = table
        .binary_search_by(|(candidate, _)| candidate.cmp(&name))
        .ok()?;
    Some(resolve(table[index].1))
}

/// 查分层透明度（`--layer-base` / `--layer-content`）。
pub fn layer_alpha(palette: PaletteId, name: &str) -> Option<f32> {
    let table = palette.layers();
    let index = table
        .binary_search_by(|(candidate, _)| candidate.cmp(&name))
        .ok()?;
    Some(table[index].1)
}

/// 卡片投影：`--shadow-card` 的 GPUI 等价。
///
/// 亮色是两层（`0 1px 2px 4%` + `0 1px 3px 5%`），暗色单层 35%。
pub fn card_shadow(background: Hsla) -> Vec<gpui::BoxShadow> {
    if background.l < 0.5 {
        return vec![
            gpui::BoxShadow::new(gpui::px(0.), gpui::px(1.), gpui::black().opacity(0.35))
                .blur_radius(gpui::px(2.)),
        ];
    }
    vec![
        gpui::BoxShadow::new(gpui::px(0.), gpui::px(1.), gpui::black().opacity(0.04))
            .blur_radius(gpui::px(2.)),
        gpui::BoxShadow::new(gpui::px(0.), gpui::px(1.), gpui::black().opacity(0.05))
            .blur_radius(gpui::px(3.)),
    ]
}

/// 卡片悬停投影：`--shadow-card-hover`。
pub fn card_shadow_hover(background: Hsla) -> Vec<gpui::BoxShadow> {
    if background.l < 0.5 {
        return vec![
            gpui::BoxShadow::new(gpui::px(0.), gpui::px(4.), gpui::black().opacity(0.5))
                .blur_radius(gpui::px(14.)),
        ];
    }
    vec![
        gpui::BoxShadow::new(gpui::px(0.), gpui::px(4.), gpui::black().opacity(0.09))
            .blur_radius(gpui::px(12.)),
        gpui::BoxShadow::new(gpui::px(0.), gpui::px(1.), gpui::black().opacity(0.06))
            .blur_radius(gpui::px(3.)),
    ]
}

/// 浮层投影：`shadow-2xl` 的 GPUI 近似（设置 / 关于对话框）。
pub fn overlay_shadow() -> Vec<gpui::BoxShadow> {
    vec![
        gpui::BoxShadow::new(gpui::px(0.), gpui::px(24.), gpui::black().opacity(0.28))
            .blur_radius(gpui::px(48.))
            .spread_radius(gpui::px(-12.)),
    ]
}

/// 浮层投影：`shadow-lg` 的 GPUI 近似（命令面板 / 全局搜索）。
pub fn palette_shadow() -> Vec<gpui::BoxShadow> {
    vec![
        gpui::BoxShadow::new(gpui::px(0.), gpui::px(10.), gpui::black().opacity(0.12))
            .blur_radius(gpui::px(15.))
            .spread_radius(gpui::px(-3.)),
        gpui::BoxShadow::new(gpui::px(0.), gpui::px(4.), gpui::black().opacity(0.10))
            .blur_radius(gpui::px(6.))
            .spread_radius(gpui::px(-4.)),
    ]
}

/// 把生成物里的颜色规格转成 GPUI 颜色。
///
/// OKLCH 走 gpui-component 的换算（OKLab → linear sRGB → sRGB，逐通道裁剪），
/// 与浏览器 `getComputedStyle` 抽样核对；差异超过 1/255 时再切换为生成期
/// sRGB 常量（见 `00-master-plan.md` §4.6）。
pub fn resolve(spec: ColorSpec) -> Hsla {
    match spec {
        ColorSpec::Oklch(l, c, h, a) => {
            let mut color = oklch(l, c, h);
            color.a *= a;
            color
        }
        ColorSpec::Rgba(value) => gpui::rgba(value).into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_palette_has_a_full_token_set() {
        for palette in [
            PaletteId::System,
            PaletteId::Obsidian,
            PaletteId::DeepSea,
            PaletteId::Twilight,
            PaletteId::EmeraldNight,
            PaletteId::Daylight,
            PaletteId::Custom,
        ] {
            assert!(
                palette.table().len() >= 50,
                "{} has only {} tokens",
                palette.as_str(),
                palette.table().len()
            );
            for pair in palette.table().windows(2) {
                assert!(pair[0].0 < pair[1].0, "tokens must be sorted");
            }
        }
    }

    #[test]
    fn daylight_is_light() {
        assert!(!PaletteId::Daylight.is_dark());
        let color = token(PaletteId::Daylight, "background").expect("background");
        assert!(color.l > 0.9, "daylight background should be light");
    }

    #[test]
    fn obsidian_is_dark() {
        assert!(PaletteId::Obsidian.is_dark());
        let color = token(PaletteId::Obsidian, "background").expect("background");
        assert!(color.l < 0.3, "obsidian background should be dark");
    }

    #[test]
    fn alpha_tokens_keep_their_alpha() {
        let glow = token(PaletteId::Daylight, "card-glow").expect("card-glow");
        assert!((glow.a - 0.04).abs() < 0.001);
    }

    #[test]
    fn layer_tokens_are_percentages() {
        assert!((layer_alpha(PaletteId::Daylight, "layer-base").unwrap() - 0.85).abs() < 0.001);
        assert!((layer_alpha(PaletteId::Daylight, "layer-content").unwrap() - 1.0).abs() < 0.001);
        assert!(layer_alpha(PaletteId::Daylight, "missing").is_none());
    }

    #[test]
    fn palette_ids_roundtrip() {
        for palette in [
            PaletteId::System,
            PaletteId::Obsidian,
            PaletteId::DeepSea,
            PaletteId::Twilight,
            PaletteId::EmeraldNight,
            PaletteId::Daylight,
            PaletteId::Custom,
        ] {
            assert_eq!(PaletteId::from_str(palette.as_str()), palette);
        }
        assert_eq!(PaletteId::from_str("unknown"), PaletteId::Daylight);
    }

    #[test]
    fn unknown_token_is_none() {
        assert!(token(PaletteId::Daylight, "not-a-token").is_none());
    }
}
