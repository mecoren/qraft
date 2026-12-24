//! 视口与滚动计算：可见行、滚动夹取、光标 reveal 与滚动条滑块。
//!
//! 行为对齐 rscode `editor/view.rs` 的 `Viewport` / `Scrollbar`（按固定行高、
//! 无折行），像素单位由视图层传入；不依赖 GPUI。

use std::ops::Range;

/// 视图尺寸与行高。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Viewport {
    /// 文本区宽度（不含行号槽），像素。
    pub width: f32,
    /// 文本区高度，像素。
    pub height: f32,
    pub line_height: f32,
    /// 内容最大宽度（最长行），像素。
    pub content_width: f32,
    pub view_line_count: usize,
}

impl Viewport {
    /// 一页可移动的行数（保留两行上下文，对齐 rscode `page_size`）。
    #[must_use]
    pub fn page_size(&self) -> usize {
        if self.line_height <= 0.0 {
            return 1;
        }
        ((self.height / self.line_height).floor() as usize)
            .saturating_sub(2)
            .max(1)
    }

    /// 最大纵向滚动偏移。
    #[must_use]
    pub fn max_scroll_top(&self) -> f32 {
        let total = self.line_height * self.view_line_count as f32;
        (total - self.height).max(0.0)
    }

    /// 最大横向滚动偏移。
    #[must_use]
    pub fn max_scroll_left(&self) -> f32 {
        (self.content_width - self.width).max(0.0)
    }

    /// 当前可视的 view line 范围（半开）。
    #[must_use]
    pub fn visible_lines(&self, scroll_top: f32) -> Range<usize> {
        if self.line_height <= 0.0 {
            return 0..0;
        }
        let first = (scroll_top.max(0.0) / self.line_height).floor() as usize;
        let count = (self.height / self.line_height).ceil() as usize + 1;
        let first = first.min(self.view_line_count);
        let end = (first + count).min(self.view_line_count);
        first..end
    }
}

/// 把滚动偏移夹到合法范围；总内容小于视口时归零。
#[must_use]
pub fn clamp_scroll(scroll_top: f32, scroll_left: f32, viewport: &Viewport) -> (f32, f32) {
    (
        scroll_top.clamp(0.0, viewport.max_scroll_top()),
        scroll_left.clamp(0.0, viewport.max_scroll_left()),
    )
}

/// 让 `line`（view line）进入视口所需的新 `scroll_top`；已可见时返回 `None`。
#[must_use]
pub fn reveal_line(
    scroll_top: f32,
    line: usize,
    viewport: &Viewport,
    margin_lines: usize,
) -> Option<f32> {
    if viewport.line_height <= 0.0 {
        return None;
    }
    let margin = viewport.line_height * margin_lines as f32;
    let line_top = viewport.line_height * line as f32;
    let line_bottom = line_top + viewport.line_height;
    let visible_top = scroll_top + margin;
    let visible_bottom = scroll_top + viewport.height - margin;
    let target = if line_top < visible_top {
        line_top - margin
    } else if line_bottom > visible_bottom {
        line_bottom - viewport.height + margin
    } else {
        return None;
    };
    Some(target.clamp(0.0, viewport.max_scroll_top()))
}

/// 纵向滚动条滑块：轨道与滑块都按 0..1 比例表示。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scrollbar {
    pub thumb_start: f32,
    pub thumb_len: f32,
}

/// 计算滚动条滑块；内容不超出视口时滑块占满轨道。
#[must_use]
pub fn scrollbar(
    scroll_offset: f32,
    viewport_size: f32,
    content_size: f32,
    min_thumb: f32,
) -> Scrollbar {
    if viewport_size <= 0.0 || content_size <= viewport_size {
        return Scrollbar {
            thumb_start: 0.0,
            thumb_len: 1.0,
        };
    }
    let thumb_len = (viewport_size / content_size).clamp(min_thumb.min(1.0), 1.0);
    let max_scroll = content_size - viewport_size;
    let progress = (scroll_offset / max_scroll).clamp(0.0, 1.0);
    Scrollbar {
        thumb_start: progress * (1.0 - thumb_len),
        thumb_len,
    }
}

/// 拖动滚动条滑块后对应的滚动偏移（`position` 为 0..1 轨道位置）。
#[must_use]
pub fn scroll_for_thumb(
    bar: &Scrollbar,
    position: f32,
    content_size: f32,
    viewport_size: f32,
) -> f32 {
    let range = (content_size - viewport_size).max(0.0);
    if bar.thumb_len >= 1.0 {
        return 0.0;
    }
    let scaled = (position.clamp(0.0, 1.0) - bar.thumb_len / 2.0) / (1.0 - bar.thumb_len);
    scaled.clamp(0.0, 1.0) * range
}

#[cfg(test)]
mod tests {
    use super::*;

    fn viewport(height: f32) -> Viewport {
        Viewport {
            width: 400.0,
            height,
            line_height: 20.0,
            content_width: 800.0,
            view_line_count: 100,
        }
    }

    #[test]
    fn visible_lines_follow_scroll_top() {
        let viewport = viewport(100.0);
        assert_eq!(viewport.visible_lines(0.0), 0..6);
        assert_eq!(viewport.visible_lines(200.0), 10..16);
        assert_eq!(viewport.visible_lines(9000.0), 100..100);
    }

    #[test]
    fn reveal_moves_only_when_outside_view() {
        let viewport = viewport(100.0);
        assert_eq!(reveal_line(0.0, 2, &viewport, 0), None);
        assert_eq!(reveal_line(0.0, 10, &viewport, 0), Some(120.0));
        assert_eq!(reveal_line(300.0, 1, &viewport, 0), Some(20.0));
    }

    #[test]
    fn scrollbar_thumb_maps_position_and_drag() {
        let bar = scrollbar(0.0, 100.0, 400.0, 0.05);
        assert!((bar.thumb_len - 0.25).abs() < 1e-6);
        assert!((bar.thumb_start - 0.0).abs() < 1e-6);
        let mid = scrollbar(150.0, 100.0, 400.0, 0.05);
        assert!((mid.thumb_start - 0.375).abs() < 1e-6);
        let dragged = scroll_for_thumb(&mid, 0.5, 400.0, 100.0);
        assert!((dragged - 150.0).abs() < 1e-3);
    }

    #[test]
    fn short_content_fills_track() {
        let bar = scrollbar(30.0, 100.0, 50.0, 0.05);
        assert_eq!(bar.thumb_start, 0.0);
        assert_eq!(bar.thumb_len, 1.0);
    }
}
