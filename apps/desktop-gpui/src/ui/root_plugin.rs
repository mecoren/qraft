//! 根表面插件：与 Argus `ProductSurface` 同构的全局文本基线。
//!
//! 一次注册后在每个窗口挂载，统一 rem 基准、CJK 字体回退、tabluar 数字
//! （`tnum`）、1.4 行高与用户字体权重。显式元素样式仍可覆盖这些默认值。

use std::sync::atomic::{AtomicU32, Ordering};

use gpui::base::{Root, RootPlugin};
use gpui::{
    App, Context, Div, FontFallbacks, FontFeatureTag, FontFeatures, FontWeight, IntoElement,
    Render, Stateful, Styled, Window, div, px, relative,
};

/// 全局字体权重；`0` 表示尚未设置（使用 GPUI 默认 NORMAL）。
static UI_FONT_WEIGHT: AtomicU32 = AtomicU32::new(0);

/// 全局 rem 基准（`16 × font_scale_factor`）；`0` 表示尚未设置（使用 16px）。
static UI_REM_SIZE: AtomicU32 = AtomicU32::new(0);

/// 设置全局 UI 字体权重（`apply_typography` 调用）。
pub fn set_ui_font_weight(weight: FontWeight) {
    UI_FONT_WEIGHT.store(weight.0.to_bits(), Ordering::Relaxed);
}

/// 设置全局 rem 基准；设置页字号档位变化时由 `apply_typography` 写入。
pub fn set_ui_rem_size(rem: f32) {
    UI_REM_SIZE.store(rem.to_bits(), Ordering::Relaxed);
}

pub fn ui_font_weight() -> FontWeight {
    let bits = UI_FONT_WEIGHT.load(Ordering::Relaxed);
    if bits == 0 {
        FontWeight::NORMAL
    } else {
        FontWeight(f32::from_bits(bits))
    }
}

fn ui_rem_size() -> gpui::Pixels {
    let bits = UI_REM_SIZE.load(Ordering::Relaxed);
    if bits == 0 {
        px(16.)
    } else {
        px(f32::from_bits(bits))
    }
}

/// 注册根表面插件；在打开窗口前调用一次。
pub fn install(cx: &mut App) {
    Root::register_plugin(cx, |_, _| ProductSurface);
}

struct ProductSurface;

impl Render for ProductSurface {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

impl RootPlugin for ProductSurface {
    fn prepare(&mut self, window: &mut Window, _: &mut Context<Self>) {
        // gpui-kit 1.0 去掉了 content zoom，字号档位改走 rem 基准；
        // 保持一致值时不重复设置，避免首帧多一次布局失效。
        let rem = ui_rem_size();
        if window.rem_size() != rem {
            window.set_rem_size(rem);
        }
    }

    fn style(&self, surface: &mut Stateful<Div>, _: &mut Window, cx: &mut App) {
        let font_family = gpui::component::Theme::global(cx).font_family.clone();
        let text_style = surface.text_style();
        // 界面字族来自设置（「默认」恢复启动默认族），代码/等宽元素另行覆盖。
        text_style.font_family = Some(font_family);
        // 界面族缺字时优先落到中文系统字体，避免 DirectWrite 选到日文字形。
        text_style.font_fallbacks = Some(FontFallbacks::from_fonts(vec![
            "Microsoft YaHei UI".into(),
            "Microsoft YaHei".into(),
            "Noto Sans CJK SC".into(),
            "Segoe UI".into(),
        ]));
        // 计数、耗时、端口等数字使用等宽数字，避免逐帧跳动。
        text_style.font_features = Some(FontFeatures::new([(
            FontFeatureTag::expect_valid(*b"tnum"),
            1,
        )]));
        // Linear body 15 / line-height +5 = 20px（4/3）。
        text_style.line_height = Some(relative(4.0 / 3.0));
        text_style.font_weight = Some(ui_font_weight());
    }
}
