//! 根表面插件：与 Argus `ProductSurface` 同构的全局文本基线。
//!
//! 一次注册后在每个窗口挂载，统一 rem 基准、CJK 字体回退、tabluar 数字
//! （`tnum`）、1.4 行高与用户字体权重。显式元素样式仍可覆盖这些默认值。

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use gpui::base::{Root, RootPlugin};
use gpui::{
    App, Context, Div, FontFallbacks, FontFeatures, FontWeight, IntoElement, Render, Stateful,
    Styled, Window, div, px, relative,
};

/// 全局字体权重；`0` 表示尚未设置（使用 GPUI 默认 NORMAL）。
static UI_FONT_WEIGHT: AtomicU32 = AtomicU32::new(0);

/// 设置全局 UI 字体权重（`apply_typography` 调用）。
pub fn set_ui_font_weight(weight: FontWeight) {
    UI_FONT_WEIGHT.store(weight.0.to_bits(), Ordering::Relaxed);
}

fn ui_font_weight() -> FontWeight {
    let bits = UI_FONT_WEIGHT.load(Ordering::Relaxed);
    if bits == 0 {
        FontWeight::NORMAL
    } else {
        FontWeight(f32::from_bits(bits))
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
        // 已是 16px 时不重复设置，避免首帧多一次布局失效。
        if window.rem_size() != px(16.) {
            window.set_rem_size(px(16.));
        }
    }

    fn style(&self, surface: &mut Stateful<Div>, _: &mut Window, _: &mut App) {
        let text_style = surface.text_style();
        // 界面族缺字时优先落到中文系统字体，避免 DirectWrite 选到日文字形。
        text_style.font_fallbacks = Some(FontFallbacks::from_fonts(vec![
            "Microsoft YaHei UI".into(),
            "Microsoft YaHei".into(),
            "Noto Sans CJK SC".into(),
            "Segoe UI".into(),
        ]));
        // 计数、耗时、端口等数字使用等宽数字，避免逐帧跳动。
        text_style.font_features = Some(FontFeatures(Arc::new(vec![("tnum".into(), 1)])));
        text_style.line_height = Some(relative(1.4));
        text_style.font_weight = Some(ui_font_weight());
    }
}
