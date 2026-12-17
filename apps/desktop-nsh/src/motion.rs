//! 动效与交互节拍（Argus / Qraft GPUI 同源）。
//!
//! 83 / 167 / 250 ms；ease-out (0.1,0.9,0.2,1)、ease-enter (0.33,1,0.68,1)、
//! ease-move (0.33,0,0.1,1)；工具卡 200 ms 悬停过渡。

#![allow(dead_code)]

use nsh_core::element::Rgba;

pub const INSTANT_MS: f32 = 83.;
pub const FAST_MS: f32 = 167.;
pub const BASE_MS: f32 = 167.;
pub const SLOW_MS: f32 = 250.;
pub const TOOL_CARD_HOVER_MS: f32 = 200.;
pub const SIDEBAR_COLLAPSE_MS: f32 = 167.;
pub const TOAST_ENTER_MS: f32 = 250.;
pub const TOAST_EXIT_MS: f32 = 167.;
pub const TOAST_LIFETIME_MS: u64 = 5_000;
pub const DIFF_DEBOUNCE_MS: u64 = 120;

/// 三次贝塞尔 `cubic-bezier(x1,y1,x2,y2)` 的 y(x) 求值（二分参数 t）。
pub fn cubic_bezier(x1: f32, y1: f32, x2: f32, y2: f32, x: f32) -> f32 {
    let x = x.clamp(0., 1.);
    if x <= 0. {
        return 0.;
    }
    if x >= 1. {
        return 1.;
    }
    let sample = |t: f32, p1: f32, p2: f32| {
        let u = 1. - t;
        3. * u * u * t * p1 + 3. * u * t * t * p2 + t * t * t
    };
    let (mut lo, mut hi) = (0_f32, 1_f32);
    for _ in 0..32 {
        let mid = (lo + hi) * 0.5;
        if sample(mid, x1, x2) < x {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    sample((lo + hi) * 0.5, y1, y2).clamp(0., 1.)
}

pub fn ease_out(t: f32) -> f32 {
    cubic_bezier(0.1, 0.9, 0.2, 1., t)
}

pub fn ease_enter(t: f32) -> f32 {
    cubic_bezier(0.33, 1., 0.68, 1., t)
}

pub fn ease_move(t: f32) -> f32 {
    cubic_bezier(0.33, 0., 0.1, 1., t)
}

pub fn ease_card(t: f32) -> f32 {
    cubic_bezier(0.4, 0., 0.2, 1., t)
}

/// 工具卡悬停进度下的上浮像素（0 → -2 px）。
pub fn card_lift(progress: f32) -> f32 {
    -2.0 * ease_card(progress)
}

/// 工具卡悬停进度下的图标缩放（1 → 1.05）。
pub fn card_icon_scale(progress: f32) -> f32 {
    0.05_f32.mul_add(ease_card(progress), 1.0)
}

/// 两个颜色按进度插值（用于阴影/描边过渡端点精确）。
pub fn mix_color(from: Rgba, to: Rgba, t: f32) -> Rgba {
    let t = t.clamp(0., 1.);
    Rgba {
        r: (to.r - from.r).mul_add(t, from.r),
        g: (to.g - from.g).mul_add(t, from.g),
        b: (to.b - from.b).mul_add(t, from.b),
        a: (to.a - from.a).mul_add(t, from.a),
    }
}

/// 按应用「减少动效」开关与系统设置返回实际过渡时长；关闭时立即到达终态。
pub fn duration(ms: f32) -> f32 {
    if !crate::state::shell().animations || nsh_core::element::reduce_motion() {
        0.0
    } else {
        ms
    }
}

/// 减少动效时把进度拍成终态。
pub fn reduce(progress: f32, reduced: bool) -> f32 {
    if reduced { 1.0 } else { progress }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bezier_endpoints_are_exact() {
        assert_eq!(ease_out(0.), 0.);
        assert_eq!(ease_out(1.), 1.);
        assert_eq!(ease_enter(0.), 0.);
        assert_eq!(ease_move(1.), 1.);
    }

    #[test]
    fn easing_is_monotonic() {
        let mut previous = 0.;
        for step in 0..=20 {
            let value = ease_enter(step as f32 / 20.);
            assert!(value >= previous);
            previous = value;
        }
    }

    #[test]
    fn card_lift_moves_up_by_two_pixels() {
        assert_eq!(card_lift(0.), 0.);
        assert!((card_lift(1.) + 2.).abs() < 1e-6);
        assert!((card_icon_scale(1.) - 1.05).abs() < 1e-6);
    }

    #[test]
    fn reduce_motion_pins_end_state() {
        assert_eq!(reduce(0.0, true), 1.0);
        assert_eq!(reduce(0.4, false), 0.4);
    }
}
