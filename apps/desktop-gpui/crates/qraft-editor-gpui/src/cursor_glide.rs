//! 光标平滑移动：对应 rscode `workbench/editor_view/cursor_glide.rs` 的 80ms
//! `transition: all ease` 语义，简化为同一行内主光标的列插值；跨行/文档变更直接落位。

use std::time::{Duration, Instant};

use qraft_editor::Position;

/// CSS `transition: all 80ms`。
pub const DURATION: Duration = Duration::from_millis(80);

fn ease(progress: f32) -> f32 {
    progress * progress * (3.0 - 2.0 * progress)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Key {
    version: u32,
    line: usize,
    column: usize,
}

/// 编辑器视图持有的光标滑动状态。
#[derive(Default)]
pub struct CursorGlide {
    last: Option<Key>,
    from_column: Option<usize>,
    started: Option<Instant>,
}

impl CursorGlide {
    /// 记录一帧主光标；若发生同行移动，返回当前应显示的插值字符列。
    pub fn observe(
        &mut self,
        version: u32,
        head: Position,
        now: Instant,
        enabled: bool,
    ) -> Option<f32> {
        if !enabled {
            *self = Self::default();
            return None;
        }
        let current = Key {
            version,
            line: head.line,
            column: head.column,
        };
        if self.last == Some(current) {
            let column = self.active_column(now);
            if column.is_none() {
                self.started = None;
                self.from_column = None;
            }
            return column;
        }
        let previous = self.last.replace(current);
        self.started = None;
        self.from_column = None;
        let previous = previous?;
        if previous.version == version
            && previous.line == head.line
            && previous.column != head.column
        {
            self.from_column = Some(previous.column);
            self.started = Some(now);
            return Some(previous.column as f32);
        }
        None
    }

    fn active_column(&self, now: Instant) -> Option<f32> {
        let started = self.started?;
        let from = self.from_column?;
        let to = self.last?.column;
        let elapsed = now.saturating_duration_since(started);
        if elapsed >= DURATION {
            return None;
        }
        let progress = ease(elapsed.as_secs_f32() / DURATION.as_secs_f32());
        Some(from as f32 + (to as f32 - from as f32) * progress)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_line_move_interpolates_and_finishes_after_80ms() {
        let mut glide = CursorGlide::default();
        let start = Instant::now();
        assert_eq!(glide.observe(1, Position::new(0, 2), start, true), None);
        assert_eq!(
            glide.observe(1, Position::new(0, 10), start, true),
            Some(2.0)
        );
        let middle = glide
            .observe(
                1,
                Position::new(0, 10),
                start + Duration::from_millis(40),
                true,
            )
            .expect("mid animation");
        assert!(middle > 2.0 && middle < 10.0, "middle={middle}");
        assert_eq!(
            glide.observe(1, Position::new(0, 10), start + DURATION, true),
            None
        );
    }

    #[test]
    fn line_change_version_change_and_reduced_motion_snap() {
        let mut glide = CursorGlide::default();
        let start = Instant::now();
        let _ = glide.observe(1, Position::new(0, 2), start, true);
        assert_eq!(glide.observe(1, Position::new(1, 2), start, true), None);
        let _ = glide.observe(1, Position::new(1, 2), start, true);
        assert_eq!(
            glide.observe(
                2,
                Position::new(1, 8),
                start + Duration::from_millis(10),
                true
            ),
            None
        );
        let _ = glide.observe(2, Position::new(1, 8), start, true);
        assert_eq!(glide.observe(2, Position::new(1, 9), start, false), None);
    }
}
