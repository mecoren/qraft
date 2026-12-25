//! 平滑滚动动画，对齐 `scrollable.ts` 的 `SmoothScrollingOperation`。
//!
//! 纯数据：调用方传入 `Instant` 并把 `tick` 返回的位置写回滚动偏移。
//! 移植自 rscode `editor/smooth_scroll.rs`（Apache-2.0）。

use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SmoothScroll {
    pub(crate) from: (f32, f32),
    pub(crate) to: (f32, f32),
    pub(crate) viewport: (f32, f32),
    pub(crate) start: Instant,
    pub(crate) duration: Duration,
}

/// `viewLayout.ts` `SMOOTH_SCROLLING_TIME`。
pub(crate) const SMOOTH_SCROLLING_TIME: Duration = Duration::from_millis(125);

impl SmoothScroll {
    /// 从当前位置开始动画：比标准时长多 10ms 并提前 10ms 起跑，响应更跟手。
    pub(crate) fn start(
        from: (f32, f32),
        to: (f32, f32),
        viewport: (f32, f32),
        now: Instant,
    ) -> Self {
        let pretend_started = Duration::from_millis(10);
        Self {
            from,
            to,
            viewport,
            start: now.checked_sub(pretend_started).unwrap_or(now),
            duration: SMOOTH_SCROLLING_TIME + pretend_started,
        }
    }

    /// 推进动画；返回 `(top, left, done)`。
    pub(crate) fn tick(&self, now: Instant) -> (f32, f32, bool) {
        let elapsed = now.saturating_duration_since(self.start);
        let completion = elapsed.as_secs_f32() / self.duration.as_secs_f32();
        if completion < 1.0 {
            let top = animate(self.from.0, self.to.0, self.viewport.0, completion);
            let left = animate(self.from.1, self.to.1, self.viewport.1, completion);
            return (top, left, false);
        }
        (self.to.0, self.to.1, true)
    }
}

/// 超过 2.5 个视口时跳过中间段，拆成两段缓动。
fn animate(from: f32, to: f32, viewport_size: f32, completion: f32) -> f32 {
    if (from - to).abs() <= 2.5 * viewport_size {
        return ease_out_cubic_between(from, to, completion);
    }
    let edge = 0.75 * viewport_size * (to - from).signum();
    composed(from, from + edge, to - edge, to, 0.33, completion)
}

fn composed(from: f32, stop1: f32, stop2: f32, to: f32, cut: f32, completion: f32) -> f32 {
    if completion < cut {
        return ease_out_cubic_between(from, stop1, completion / cut);
    }
    ease_out_cubic_between(stop2, to, (completion - cut) / (1.0 - cut))
}

fn ease_out_cubic_between(from: f32, to: f32, completion: f32) -> f32 {
    from + (to - from) * ease_out_cubic(completion)
}

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT_HEIGHT: f32 = 800.0;
    const LINE_HEIGHT: f32 = 20.0;

    fn simulate_smooth_scroll(from: f32, to: f32) -> Vec<(i32, i32)> {
        let now = Instant::now();
        let scroll = SmoothScroll::start((from, 0.), (to, 0.), (VIEWPORT_HEIGHT, 0.), now);
        let mut lines = Vec::new();
        for ms in [0, 25, 50, 75, 100, 125] {
            let (top, _, _) = scroll.tick(now + Duration::from_millis(ms));
            let start_line = (top / LINE_HEIGHT).floor() as i32;
            let end_line = ((top + VIEWPORT_HEIGHT) / LINE_HEIGHT).ceil() as i32;
            lines.push((start_line, end_line));
        }
        lines
    }

    #[test]
    fn scroll_25_lines_40_fit() {
        assert_eq!(
            simulate_smooth_scroll(0.0, 500.0),
            [(5, 46), (14, 55), (20, 61), (23, 64), (24, 65), (25, 65)]
        );
    }

    #[test]
    fn scroll_100_lines_40_fit() {
        assert_eq!(
            simulate_smooth_scroll(0.0, 2000.0),
            [
                (20, 61),
                (59, 100),
                (82, 123),
                (94, 135),
                (99, 140),
                (100, 140)
            ]
        );
    }

    #[test]
    fn long_jump_skips_the_middle_between_two_stops() {
        let before_cut = animate(0.0, 10000.0, VIEWPORT_HEIGHT, 0.33 - 1e-4);
        assert!((before_cut - 600.0).abs() < 0.1, "{before_cut}");
        assert_eq!(animate(0.0, 10000.0, VIEWPORT_HEIGHT, 0.33), 9400.0);
        assert_eq!(animate(10000.0, 0.0, VIEWPORT_HEIGHT, 0.33), 600.0);
    }

    #[test]
    fn short_jump_eases_straight_to_target() {
        assert_eq!(animate(0.0, 2000.0, VIEWPORT_HEIGHT, 0.5), 1750.0);
    }

    #[test]
    fn tick_returns_exact_target_once_duration_passes() {
        let now = Instant::now();
        let scroll = SmoothScroll::start((0., 0.), (1234.5, 67.25), (VIEWPORT_HEIGHT, 300.), now);
        assert!(!scroll.tick(now + Duration::from_millis(124)).2);
        assert_eq!(
            scroll.tick(now + Duration::from_millis(125)),
            (1234.5, 67.25, true)
        );
        assert_eq!(
            scroll.tick(now + Duration::from_secs(5)),
            (1234.5, 67.25, true)
        );
    }
}
