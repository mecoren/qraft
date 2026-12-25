//! 编辑器缩放（`editorZoom.ts`）：-5..20 级，每级字号与行高增加 10%。
//!
//! 移植自 rscode `editor/zoom.rs`（Apache-2.0）。触控板手势按 50ms 内累计的
//! 滚轮增量缩放，鼠标滚轮按住修饰键时每格缩放一级。

use std::time::{Duration, Instant};

#[derive(Default)]
pub(crate) struct EditorZoom {
    level: f32,
    gesture: Option<WheelGesture>,
}

/// 50ms 内的滚轮事件视为同一次触控板手势，从手势起点累计缩放。
struct WheelGesture {
    last_event: Instant,
    start_level: f32,
    has_zoom_modifiers: bool,
    accumulated_delta: f32,
}

impl EditorZoom {
    pub(crate) const fn level(&self) -> f32 {
        self.level
    }

    /// 设置缩放级别（夹到 -5..20）；返回是否变化。
    #[allow(clippy::float_cmp)]
    pub(crate) fn set_level(&mut self, level: f32) -> bool {
        let level = level.clamp(-5., 20.);
        let changed = level != self.level;
        self.level = level;
        changed
    }

    /// 触控板捏合：每个捏合 tick 缩放当前缩放因子的 1/5。
    pub(crate) fn pinch(&mut self, delta: f32, scale_factor: f32) -> bool {
        if delta == 0. || !delta.is_finite() {
            return false;
        }
        self.gesture = None;
        self.set_level(self.level + delta.signum() / scale_factor / 5.)
    }

    /// 滚轮缩放；`delta_y` 以 `StandardWheelEvent` 为单位（向上为正）。
    /// 返回是否执行了缩放，缩放时调用方不应再滚动文档。
    pub(crate) fn wheel(
        &mut self,
        delta_y: f32,
        physical_wheel: bool,
        has_zoom_modifiers: bool,
        now: Instant,
    ) -> bool {
        if physical_wheel {
            if !has_zoom_modifiers {
                return false;
            }
            self.set_level(self.level + if delta_y > 0. { 1. } else { -1. });
            return true;
        }
        let level = self.level;
        let gesture = match self.gesture.as_mut() {
            Some(gesture)
                if now.duration_since(gesture.last_event) <= Duration::from_millis(50) =>
            {
                gesture
            }
            _ => self.gesture.insert(WheelGesture {
                last_event: now,
                start_level: level,
                has_zoom_modifiers,
                accumulated_delta: 0.,
            }),
        };
        gesture.last_event = now;
        gesture.accumulated_delta += delta_y;
        if !gesture.has_zoom_modifiers {
            return false;
        }
        let level = gesture.start_level + gesture.accumulated_delta / 5.;
        self.set_level(level);
        true
    }

    /// 字号与行高的缩放因子。
    pub(crate) fn multiplier(&self) -> f32 {
        1. + self.level * 0.1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn level_is_clamped_and_multiplier_scales_by_ten_percent() {
        let mut zoom = EditorZoom::default();
        assert!(zoom.set_level(1.));
        assert_eq!(zoom.multiplier(), 1.1);
        assert!(!zoom.set_level(1.));
        zoom.set_level(-9.);
        assert_eq!(zoom.level(), -5.);
        zoom.set_level(30.);
        assert_eq!(zoom.level(), 20.);
    }

    #[test]
    fn mouse_notch_zooms_one_level_only_with_modifier() {
        let mut zoom = EditorZoom::default();
        let now = Instant::now();
        assert!(!zoom.wheel(1., true, false, now));
        assert!(zoom.wheel(1., true, true, now));
        assert!(zoom.wheel(3., true, true, now));
        assert!(zoom.wheel(-0.5, true, true, now));
        assert_eq!(zoom.level(), 1.);
    }

    #[test]
    fn pinch_is_scaled_and_independent_of_nearby_scrolls() {
        let mut zoom = EditorZoom::default();
        let now = Instant::now();
        assert!(zoom.wheel(5., false, true, now));
        assert!(zoom.pinch(0.1, 2.));
        assert_eq!(zoom.level(), 1.1);
        assert!(!zoom.wheel(2., false, false, now));
        assert!(zoom.pinch(-0.02, 2.));
        assert_eq!(zoom.level(), 1.);
        assert!(!zoom.pinch(0., 1.));
        assert!(!zoom.pinch(f32::NAN, 1.));
        zoom.set_level(20.);
        assert!(!zoom.pinch(0.1, 1.));
        assert_eq!(zoom.level(), 20.);
    }

    #[test]
    fn trackpad_gesture_zooms_from_its_start_and_keeps_modifier_decision() {
        let mut zoom = EditorZoom::default();
        let start = Instant::now();
        assert!(zoom.wheel(2., false, true, start));
        assert!(zoom.wheel(3., false, false, start + Duration::from_millis(40)));
        assert_eq!(zoom.level(), 1.);
        let later = start + Duration::from_millis(200);
        assert!(!zoom.wheel(5., false, false, later));
        assert!(!zoom.wheel(5., false, true, later + Duration::from_millis(10)));
    }
}
