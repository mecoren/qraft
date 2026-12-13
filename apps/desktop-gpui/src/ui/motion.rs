//! 全局动效时长与节奏常量。
//!
//! 时长取自 Windows 11 动效规格：遮罩 167ms、Toast 250ms 入场 / 4s 停留
//! （Tauri `showAlert` / sonner 默认）/ 167ms 退场、浮层面板 250ms 缩放入场
//! （前 83ms 淡入）/ 167ms 缩放 + 100ms 淡出、菜单 167ms、Tooltip 500ms
//! （gpui-base 默认值）。所有动画入口都必须先判 `cx.reduce_motion()`，减少
//! 动效时直接落在终态。
//!
//! 浮层缩放与页面切换都用 vendored gpui-pre 的 `LiveTransformValue` 绘制期
//! 变换，不触发布局回流；面板尺寸与命中区始终是终态。

use std::time::Duration;

/// 浮层遮罩淡入 / 淡出。
pub const SCRIM_FADE: Duration = Duration::from_millis(167);

/// 浮层面板入场淡入（WinUI 对话框先淡入、再在 250ms 内长到目标尺寸）。
pub const PANEL_ENTER_FADE: Duration = Duration::from_millis(83);

/// 浮层面板入场 96%→100% 缩放。
pub const PANEL_ENTER_SCALE: Duration = Duration::from_millis(250);

/// 浮层面板退场淡出。
pub const PANEL_EXIT_FADE: Duration = Duration::from_millis(100);

/// 浮层面板退场 100%→96% 缩放，也是退场槽位的保留时长。
pub const PANEL_EXIT_SCALE: Duration = Duration::from_millis(167);

/// Toast 入场滑入 + 淡入。
pub const TOAST_ENTER: Duration = Duration::from_millis(250);

/// Toast 自动消失前的停留时间（Tauri `showAlert` / sonner 默认 4s）。
pub const TOAST_DWELL: Duration = Duration::from_millis(4000);

/// Toast 退场滑出 + 淡出。
pub const TOAST_EXIT: Duration = Duration::from_millis(167);

/// 悬停 / 离开等交互态过渡（Tauri `--duration-base` 200ms）。
pub const HOVER: Duration = Duration::from_millis(200);

/// CSS `cubic-bezier(0.4, 0, 0.2, 1)`（Tauri `--ease-standard`）。
///
/// x 轴控制点固定，先用二分求出参数 t，再取 y 轴的三次贝塞尔值；端点严格
/// 返回 0 / 1，避免过渡结束仍停在 0.999 造成亚像素残影。
pub fn ease_standard(progress: f32) -> f32 {
    let x = progress.clamp(0., 1.);
    if x <= 0. {
        return 0.;
    }
    if x >= 1. {
        return 1.;
    }

    let mut low = 0.;
    let mut high = 1.;
    let mut t = x;
    for _ in 0..12 {
        let current = cubic_bezier(0.4, 0.2, t);
        if (current - x).abs() < 1e-5 {
            break;
        }
        if current < x {
            low = t;
        } else {
            high = t;
        }
        t = f32::midpoint(low, high);
    }

    cubic_bezier(0., 1., t)
}

fn cubic_bezier(p1: f32, p2: f32, t: f32) -> f32 {
    let inverse = 1. - t;
    (3. * inverse * inverse * t).mul_add(p1, (3. * inverse * t * t).mul_add(p2, t * t * t))
}

/// CSS `cubic-bezier(x1, y1, x2, y2)` 在 `t` 处的采样值（Argus `theme::bezier` 同构）。
///
/// 用二分求 x 轴参数再取 y 轴值；本文件与图标动效用到的曲线在 x 轴单调。
pub fn bezier(x1: f32, y1: f32, x2: f32, y2: f32, t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    let curve = |a: f32, b: f32, s: f32| {
        let inverse = 1. - s;
        (3. * inverse * inverse * s).mul_add(a, (3. * inverse * s * s).mul_add(b, s * s * s))
    };
    let (mut low, mut high) = (0f32, 1f32);
    for _ in 0..24 {
        let mid = f32::midpoint(low, high);
        if curve(x1, x2, mid) < t {
            low = mid;
        } else {
            high = mid;
        }
    }
    curve(y1, y2, f32::midpoint(low, high))
}

/// Fluent 减速入场曲线（Argus `ease_enter`，0.33, 1, 0.68, 1）。
pub fn ease_enter(t: f32) -> f32 {
    bezier(0.33, 1., 0.68, 1., t)
}

/// Fluent 位置移动曲线（Argus `ease_move`，0.33, 0, 0.1, 1）。
pub fn ease_move(t: f32) -> f32 {
    bezier(0.33, 0., 0.1, 1., t)
}

/// Fluent 减速曲线（Argus `ease_out`，0.1, 0.9, 0.2, 1）。
pub fn ease_out(t: f32) -> f32 {
    bezier(0.1, 0.9, 0.2, 1., t)
}

/// 一张工具卡的悬停过渡：记录起点、终点与起始时间，渲染时按经过时间取值。
///
/// 用绝对时间而不是逐帧累加，多个刷新任务重叠时不会加速；中途反向时以
/// 当前值为新起点，过渡连续、不跳回。
#[derive(Clone, Copy, Debug)]
pub struct HoverTransition {
    from: f32,
    to: f32,
    started: std::time::Instant,
}

impl HoverTransition {
    pub const fn new(from: f32, to: f32, started: std::time::Instant) -> Self {
        Self { from, to, started }
    }

    pub const fn target(&self) -> f32 {
        self.to
    }

    /// 当前插值；`now` 早于起点时夹到起点（时钟回拨也稳定）。
    pub fn current(&self, now: std::time::Instant) -> f32 {
        if self.to.total_cmp(&self.from).is_eq() {
            return self.to;
        }
        let elapsed = now.saturating_duration_since(self.started).as_secs_f32();
        let progress = (elapsed / HOVER.as_secs_f32()).clamp(0., 1.);
        if progress >= 1. {
            return self.to;
        }
        (self.to - self.from).mul_add(ease_standard(progress), self.from)
    }

    pub fn settled(&self, now: std::time::Instant) -> bool {
        now.saturating_duration_since(self.started) >= HOVER
    }
}

/// 侧栏折叠 / 展开宽度过渡。
pub const SIDEBAR_COLLAPSE: Duration = Duration::from_millis(167);

/// 主内容区页面切换（欢迎 / 工具 / 历史 / 扩展）250ms、24px 水平绘制位移。
pub const PAGE_TRANSITION: Duration = Duration::from_millis(250);

#[cfg(test)]
mod tests {
    use super::{HOVER, HoverTransition, bezier, ease_enter, ease_move, ease_out, ease_standard};
    use std::time::{Duration, Instant};

    #[test]
    fn standard_easing_hits_both_endpoints() {
        assert!((ease_standard(0.) - 0.).abs() < f32::EPSILON);
        assert!((ease_standard(1.) - 1.).abs() < f32::EPSILON);
        assert!((ease_standard(-1.) - 0.).abs() < f32::EPSILON);
        assert!((ease_standard(2.) - 1.).abs() < f32::EPSILON);
    }

    #[test]
    fn standard_easing_is_monotonic_and_front_loaded() {
        let mut previous = 0.;
        for step in 0..=100_u16 {
            let value = ease_standard(f32::from(step) / 100.);
            assert!(value >= previous - 1e-6, "easing went backwards at {step}");
            previous = value;
        }
        let middle = ease_standard(0.5);
        assert!(
            (0.7..0.85).contains(&middle),
            "standard curve should be ahead at the midpoint, got {middle}"
        );
    }

    #[test]
    fn hover_transition_runs_for_the_base_duration() {
        let start = Instant::now();
        let transition = HoverTransition::new(0., 1., start);
        assert_eq!(transition.target(), 1.);
        assert!((transition.current(start) - 0.).abs() < 1e-6);

        let half = transition.current(start + HOVER / 2);
        assert!(half > 0.5);

        let end = transition.current(start + HOVER);
        assert!((end - 1.).abs() < f32::EPSILON);
        assert!(transition.settled(start + HOVER));
        assert!(!transition.settled(start + Duration::from_millis(199)));
    }

    #[test]
    fn hover_transition_can_reverse_from_the_current_value() {
        let start = Instant::now();
        let half = start + HOVER / 2;
        let outward = HoverTransition::new(0., 1., start);
        let current = outward.current(half);
        let inward = HoverTransition::new(current, 0., half);
        assert!((inward.current(half) - current).abs() < 1e-6);
        assert!((inward.current(half + HOVER) - 0.).abs() < f32::EPSILON);
    }

    #[test]
    fn argus_curves_hit_both_endpoints() {
        for curve in [ease_enter, ease_move, ease_out] {
            assert!(curve(0.).abs() < 1e-6, "curve must start at 0");
            assert!((curve(1.) - 1.).abs() < 1e-6, "curve must end at 1");
            assert!(curve(-1.).abs() < 1e-6);
            assert!((curve(2.) - 1.).abs() < 1e-6);
        }
    }

    #[test]
    fn argus_curves_are_monotonic_and_front_loaded() {
        for curve in [ease_enter, ease_move, ease_out] {
            let mut previous = 0.;
            for step in 0..=100_u16 {
                let value = curve(f32::from(step) / 100.);
                assert!(value >= previous - 1e-6, "curve went backwards at {step}");
                previous = value;
            }
            assert!(
                curve(0.5) > 0.5,
                "Fluent deceleration should be ahead at the midpoint"
            );
        }
    }

    #[test]
    fn bezier_sampling_matches_known_curve_points() {
        // 线性曲线的等价控制点必须还原为 t 本身。
        for step in 0..=10_u16 {
            let t = f32::from(step) / 10.;
            assert!((bezier(0., 0., 1., 1., t) - t).abs() < 1e-4, "t={t}");
        }
        assert!((bezier(0.33, 0., 0.1, 1., 0.5) - 0.8346).abs() < 1e-3);
    }
}
