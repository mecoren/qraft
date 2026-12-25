//! 光标闪烁与平滑 / 相位 / 展开动画，对齐 viewCursors.css。
//!
//! 纯时间函数移植自 rscode `workbench/editor_view/cursor_blink.rs`（Apache-2.0）。

use std::time::Duration;

/// viewCursors.ts `BLINK_INTERVAL`。
pub(crate) const BLINK_INTERVAL: Duration = Duration::from_millis(500);
/// viewCursors.css：0.5s ease-in-out 0s 20 alternate。
const ANIMATION_ITERATIONS: u32 = 20;
/// 500ms 延迟 + 20 次 500ms 迭代后动画结束。
pub(crate) const ANIMATION_TOTAL: Duration = Duration::from_millis(10_500);

/// `editor.cursorBlinking` 的取值。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorBlinkStyle {
    /// 每 500ms 硬切显示/隐藏（默认）。
    #[default]
    Blink,
    Smooth,
    Phase,
    Expand,
    Solid,
}

impl CursorBlinkStyle {
    /// 从设置字符串解析。
    #[must_use]
    pub fn from_setting(value: Option<&str>) -> Self {
        match value {
            Some("smooth") => Self::Smooth,
            Some("phase") => Self::Phase,
            Some("expand") => Self::Expand,
            Some("solid") => Self::Solid,
            _ => Self::Blink,
        }
    }

    pub(crate) const fn is_animated(self) -> bool {
        matches!(self, Self::Smooth | Self::Phase | Self::Expand)
    }
}

/// 一帧光标的透明度与纵向缩放。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CursorLook {
    pub(crate) opacity: f32,
    pub(crate) scale_y: f32,
}

/// 光标动画任务是否应运行：仅聚焦、可编辑且非 solid 样式时运行，
/// 失焦后不再周期唤醒后台定时器与 `cx.notify()`。
pub(crate) const fn should_animate_cursor(
    style: CursorBlinkStyle,
    focused: bool,
    read_only: bool,
    disabled: bool,
) -> bool {
    focused && !read_only && !disabled && !matches!(style, CursorBlinkStyle::Solid)
}

pub(crate) const SOLID: CursorLook = CursorLook {
    opacity: 1.0,
    scale_y: 1.0,
};

/// 动画样式在光标变化后 `elapsed` 时的外观：先实心 500ms，再 20 次交替缓动，结束后保持实心。
pub(crate) fn animated_look(style: CursorBlinkStyle, elapsed: Duration) -> CursorLook {
    let Some(running) = elapsed.checked_sub(BLINK_INTERVAL) else {
        return SOLID;
    };
    let iterations = running.as_secs_f32() / BLINK_INTERVAL.as_secs_f32();
    if iterations >= ANIMATION_ITERATIONS as f32 {
        return SOLID;
    }
    let progress = iterations.fract();
    // `alternate`：奇数轮反向；ease-in-out 对称，反转时间函数结果不变。
    let progress = if iterations as u32 % 2 == 1 {
        1.0 - progress
    } else {
        progress
    };
    let (fade_start, fade_end) = match style {
        CursorBlinkStyle::Smooth => (0.2, 0.6),
        CursorBlinkStyle::Phase => (0.2, 0.9),
        CursorBlinkStyle::Expand => (0.2, 0.8),
        CursorBlinkStyle::Blink | CursorBlinkStyle::Solid => return SOLID,
    };
    let value = if progress <= fade_start {
        1.0
    } else if progress >= fade_end {
        0.0
    } else {
        1.0 - ease_in_out((progress - fade_start) / (fade_end - fade_start))
    };
    match style {
        CursorBlinkStyle::Expand => CursorLook {
            opacity: 1.0,
            scale_y: value,
        },
        _ => CursorLook {
            opacity: value,
            scale_y: 1.0,
        },
    }
}

/// CSS `ease-in-out`，cubic-bezier(0.42, 0, 0.58, 1)：二分求解 x，再求 y。
fn ease_in_out(x: f32) -> f32 {
    let bezier = |p1: f32, p2: f32, t: f32| {
        3.0 * p1 * t * (1.0 - t).powi(2) + 3.0 * p2 * t * t * (1.0 - t) + t.powi(3)
    };
    let (mut low, mut high) = (0.0, 1.0);
    for _ in 0..24 {
        let mid = f32::midpoint(low, high);
        if bezier(0.42, 0.58, mid) < x {
            low = mid;
        } else {
            high = mid;
        }
    }
    bezier(0.0, 1.0, f32::midpoint(low, high))
}

#[cfg(test)]
mod tests {
    use super::{CursorBlinkStyle as Style, CursorLook, SOLID, animated_look};
    use std::time::Duration;

    #[test]
    fn the_animations_follow_view_cursors_css() {
        let at = |style, millis| animated_look(style, Duration::from_millis(millis));
        // 500ms 延迟内保持实心。
        assert_eq!(at(Style::Smooth, 0), SOLID);
        assert_eq!(at(Style::Smooth, 600), SOLID);
        // smooth 的 20%..60% 淡出中点，然后隐藏到本轮反向。
        assert!((at(Style::Smooth, 700).opacity - 0.5).abs() < 0.01);
        assert_eq!(at(Style::Smooth, 850).opacity, 0.0);
        assert_eq!(at(Style::Smooth, 1150).opacity, 0.0);
        // 第二轮反向：末尾回到第一轮起点。
        assert_eq!(at(Style::Smooth, 1450), SOLID);
        // phase 淡出更晚，expand 缩放而非淡出。
        assert!(at(Style::Phase, 850).opacity > 0.0);
        assert_eq!(
            at(Style::Expand, 950),
            CursorLook {
                opacity: 1.0,
                scale_y: 0.0
            }
        );
        // 20 轮后动画结束，光标保持实心。
        assert_eq!(at(Style::Phase, 500 + 20 * 500 + 100), SOLID);
    }

    #[test]
    fn settings_parse_to_styles() {
        assert_eq!(Style::from_setting(Some("smooth")), Style::Smooth);
        assert_eq!(Style::from_setting(Some("phase")), Style::Phase);
        assert_eq!(Style::from_setting(Some("expand")), Style::Expand);
        assert_eq!(Style::from_setting(Some("solid")), Style::Solid);
        assert_eq!(Style::from_setting(None), Style::Blink);
    }

    #[test]
    fn animation_task_stops_when_unfocused_or_solid() {
        assert!(super::should_animate_cursor(
            Style::Blink,
            true,
            false,
            false
        ));
        assert!(!super::should_animate_cursor(
            Style::Blink,
            false,
            false,
            false
        ));
        assert!(!super::should_animate_cursor(
            Style::Solid,
            true,
            false,
            false
        ));
        assert!(!super::should_animate_cursor(
            Style::Smooth,
            true,
            true,
            false
        ));
        assert!(!super::should_animate_cursor(
            Style::Smooth,
            true,
            false,
            true
        ));
    }
}
