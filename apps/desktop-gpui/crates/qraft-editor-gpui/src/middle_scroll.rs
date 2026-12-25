//! 中键自动滚动（`editor.scrollOnMiddleClick` / `middleScrollController.ts`）。
//!
//! 移植自 rscode `workbench/middle_scroll.rs`（Apache-2.0）：按下中键后在
//! 5px 死区外按每 32ms 的帧速度持续滚动。

use std::time::Instant;

use gpui::{Pixels, Point};

pub(crate) struct MiddleScroll {
    origin: Point<Pixels>,
    mouse: Point<Pixels>,
    last_frame: Instant,
    did_scroll: bool,
}

impl MiddleScroll {
    pub(crate) fn new(origin: Point<Pixels>) -> Self {
        Self {
            origin,
            mouse: origin,
            last_frame: Instant::now(),
            did_scroll: false,
        }
    }

    pub(crate) const fn origin(&self) -> Point<Pixels> {
        self.origin
    }

    pub(crate) fn set_mouse(&mut self, position: Point<Pixels>) {
        self.mouse = position;
    }

    pub(crate) const fn did_scroll(&self) -> bool {
        self.did_scroll
    }

    /// 一帧的滚动增量；内部更新 `last_frame`，返回 `(dx, dy)` 原始像素。
    pub(crate) fn frame_delta(&mut self) -> (f32, f32) {
        let now = Instant::now();
        let factor = now.duration_since(self.last_frame).as_secs_f32() * 1000. / 32.;
        self.last_frame = now;
        let (dx, dy) = scroll_delta(self.mouse - self.origin, factor);
        if dx != 0. || dy != 0. {
            self.did_scroll = true;
        }
        (dx, dy)
    }
}

/// `mouseDelta.withThreshold(5).scale(frameDurationMs / 32)`。
fn scroll_delta(offset: Point<Pixels>, factor: f32) -> (f32, f32) {
    let threshold = |value: f32| match value {
        value if value > 5. => value - 5.,
        value if value < -5. => value + 5.,
        _ => 0.,
    };
    (
        threshold(f32::from(offset.x)) * factor,
        threshold(f32::from(offset.y)) * factor,
    )
}

#[cfg(test)]
mod tests {
    use gpui::{point, px};

    use super::scroll_delta;

    #[test]
    fn pointer_scrolls_past_dead_zone_every_32ms() {
        assert_eq!(scroll_delta(point(px(3.), px(-5.)), 1.), (0., 0.));
        assert_eq!(scroll_delta(point(px(12.), px(-25.)), 1.), (7., -20.));
        assert_eq!(scroll_delta(point(px(12.), px(-25.)), 0.5), (3.5, -10.));
    }
}
