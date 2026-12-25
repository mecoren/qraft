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

/// `TextEditorRevealType` 对应的纵向 reveal 模式（rscode `editor/view.rs`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerticalReveal {
    Simple,
    Center,
    CenterIfOutsideViewport,
    Top,
    Bottom,
    NearTop,
    NearTopIfOutsideViewport,
}

/// viewLines.ts `_computeScrollTopToRevealRange`（不折行、无行内 view zone 版本）。
///
/// `box_lines` 是目标范围首行顶与末行底的像素位置；返回值是新的 `scroll_top`，
/// `None` 表示保持当前滚动。`sticky_scroll_lines` 对应吸顶滚动占用的上下留白行数，
/// `ignore_scroll_off` 为鼠标触发时跳过该留白。
#[must_use]
pub fn scroll_top_to_reveal(
    viewport_top: f32,
    viewport: &Viewport,
    box_lines: (f32, f32),
    reveal: VerticalReveal,
    ignore_scroll_off: bool,
    sticky_scroll_lines: usize,
    single_range: bool,
) -> Option<f32> {
    let viewport_height = viewport.height;
    let viewport_end = viewport_top + viewport_height;
    let line_height = viewport.line_height;
    let (mut padding_top, mut padding_bottom) = (line_height, 0.0);
    if !ignore_scroll_off {
        let context = (viewport_height / line_height / 2.0).min(sticky_scroll_lines as f32);
        padding_top = context * line_height;
        padding_bottom = (context - 1.0).max(0.0) * line_height;
    }
    if matches!(reveal, VerticalReveal::Simple | VerticalReveal::Bottom) {
        padding_bottom += line_height;
    }
    let (box_start, box_end) = (box_lines.0 - padding_top, box_lines.1 + padding_bottom);
    let inside = viewport_top <= box_start && box_end <= viewport_end;
    if box_end - box_start > viewport_height {
        return single_range.then_some(box_start);
    }
    Some(match reveal {
        VerticalReveal::CenterIfOutsideViewport | VerticalReveal::NearTopIfOutsideViewport
            if inside =>
        {
            viewport_top
        }
        VerticalReveal::NearTop | VerticalReveal::NearTopIfOutsideViewport => (box_start
            - (5.0 * line_height).max(viewport_height * 0.2))
        .max(box_end - viewport_height),
        VerticalReveal::Center | VerticalReveal::CenterIfOutsideViewport => {
            (f32::midpoint(box_start, box_end) - viewport_height / 2.0).max(0.0)
        }
        VerticalReveal::Bottom => (box_end - viewport_height).max(0.0),
        VerticalReveal::Simple | VerticalReveal::Top => minimum_scrolling(
            viewport_top,
            viewport_end,
            box_start,
            box_end,
            reveal == VerticalReveal::Top,
        ),
    })
}

/// viewLines.ts `_computeMinimumScrolling`，保留整数截断。
fn minimum_scrolling(
    viewport_start: f32,
    viewport_end: f32,
    box_start: f32,
    box_end: f32,
    at_start: bool,
) -> f32 {
    let (viewport_start, viewport_end, box_start, box_end) = (
        viewport_start.trunc(),
        viewport_end.trunc(),
        box_start.trunc(),
        box_end.trunc(),
    );
    let viewport_length = viewport_end - viewport_start;
    if box_end - box_start >= viewport_length || at_start || box_start < viewport_start {
        return box_start;
    }
    if box_end > viewport_end {
        return (box_end - viewport_length).max(0.0);
    }
    viewport_start
}

/// scrollbarState.ts 中不带箭头的滚动条状态：滑块尺寸与位置。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollbarState {
    pub track: f32,
    pub needed: bool,
    pub slider_size: f32,
    pub slider_position: f32,
    ratio: f32,
}

/// scrollbarState.ts `MINIMUM_SLIDER_SIZE`。
const MINIMUM_SLIDER_SIZE: f32 = 20.0;

impl ScrollbarState {
    /// `_computeValues`（无箭头）。
    #[must_use]
    pub fn new(opposite_size: f32, visible: f32, scroll_size: f32, position: f32) -> Self {
        let track = (visible - opposite_size).max(0.0);
        if !(scroll_size > 0.0 && scroll_size > visible) {
            return Self {
                track: track.round(),
                needed: false,
                slider_size: track.round(),
                slider_position: 0.0,
                ratio: 0.0,
            };
        }
        let slider_size = MINIMUM_SLIDER_SIZE
            .max((visible * track / scroll_size).floor())
            .round();
        let ratio = (track - slider_size) / (scroll_size - visible);
        Self {
            track: track.round(),
            needed: true,
            slider_size,
            slider_position: (position * ratio).round(),
            ratio,
        }
    }

    /// `getDesiredScrollPositionFromOffset`：点击轨道时让滑块中心落在指针处。
    #[must_use]
    pub fn position_at(&self, offset: f32) -> f32 {
        if !self.needed {
            return 0.0;
        }
        ((offset - self.slider_size / 2.0) / self.ratio).round()
    }

    /// `getDesiredScrollPositionFromDelta`：从上帧滑块位置拖动 `delta` 后的滚动位置。
    #[must_use]
    pub fn position_dragged(&self, delta: f32) -> f32 {
        if !self.needed {
            return 0.0;
        }
        ((self.slider_position + delta) / self.ratio).round()
    }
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

    fn reveal_viewport() -> Viewport {
        Viewport {
            width: 400.0,
            height: 360.0,
            line_height: 18.0,
            content_width: 400.0,
            view_line_count: 100,
        }
    }

    fn reveal_box(line: usize) -> (f32, f32) {
        ((line as f32) * 18.0, (line as f32).mul_add(18.0, 18.0))
    }

    #[test]
    fn keyboard_reveal_keeps_sticky_scroll_lines_and_one_more_below() {
        let viewport = reveal_viewport();
        // 20 行可容纳：上方留白 min(20/2, 5)=5 行，下方 4+1 行。
        let at_20 = scroll_top_to_reveal(
            0.0,
            &viewport,
            reveal_box(20),
            VerticalReveal::Simple,
            false,
            5,
            true,
        );
        assert_eq!(at_20, Some(26.0f32.mul_add(18.0, -360.0)));
        let at_10 = scroll_top_to_reveal(
            at_20.expect("moves"),
            &viewport,
            reveal_box(10),
            VerticalReveal::Simple,
            false,
            5,
            true,
        );
        assert_eq!(at_10, Some(5.0 * 18.0));
        // 在留白范围内不滚动。
        let inside = scroll_top_to_reveal(
            5.0 * 18.0,
            &viewport,
            reveal_box(12),
            VerticalReveal::Simple,
            false,
            5,
            true,
        );
        assert_eq!(inside, Some(5.0 * 18.0));
        // 关闭吸顶：无上下文留白，仅光标下一行。
        let no_sticky = scroll_top_to_reveal(
            0.0,
            &viewport,
            reveal_box(20),
            VerticalReveal::Simple,
            false,
            0,
            true,
        );
        assert_eq!(no_sticky, Some(22.0f32.mul_add(18.0, -360.0)));
        // 鼠标触发跳过留白。
        let mouse = scroll_top_to_reveal(
            0.0,
            &viewport,
            reveal_box(30),
            VerticalReveal::Simple,
            true,
            5,
            true,
        );
        assert_eq!(mouse, Some(32.0f32.mul_add(18.0, -360.0)));
    }

    #[test]
    fn api_reveal_centers_or_tops_the_range() {
        let viewport = reveal_viewport();
        let center = scroll_top_to_reveal(
            0.0,
            &viewport,
            reveal_box(50),
            VerticalReveal::Center,
            false,
            5,
            true,
        );
        assert_eq!(center, Some(50.0f32.mul_add(18.0, -180.0)));
        let outside = scroll_top_to_reveal(
            center.expect("center"),
            &viewport,
            reveal_box(52),
            VerticalReveal::CenterIfOutsideViewport,
            false,
            5,
            true,
        );
        assert_eq!(outside, Some(50.0f32.mul_add(18.0, -180.0)));
        let top = scroll_top_to_reveal(
            center.expect("center"),
            &viewport,
            reveal_box(30),
            VerticalReveal::Top,
            false,
            5,
            true,
        );
        assert_eq!(top, Some(25.0 * 18.0));
        let odd_shape = Viewport {
            height: 361.0,
            ..viewport
        };
        let odd = scroll_top_to_reveal(
            25.0 * 18.0,
            &odd_shape,
            reveal_box(50),
            VerticalReveal::Center,
            false,
            5,
            true,
        );
        assert_eq!(odd, Some(50.0f32.mul_add(18.0, -180.5)));
        assert_eq!(odd.map(f32::trunc), Some(50.0f32.mul_add(18.0, -181.0)));
        // 高过视口的范围只在允许单范围时按上沿定位。
        let tall = scroll_top_to_reveal(
            0.0,
            &viewport,
            (0.0, 900.0),
            VerticalReveal::Center,
            false,
            5,
            true,
        );
        assert_eq!(tall, Some(-90.0));
        assert_eq!(
            scroll_top_to_reveal(
                0.0,
                &viewport,
                (0.0, 900.0),
                VerticalReveal::Center,
                false,
                5,
                false
            ),
            None
        );
    }

    #[test]
    fn scrollbar_state_slider_follows_scroll() {
        let bar = ScrollbarState::new(0.0, 360.0, 2142.0, 0.0);
        assert_eq!(
            (bar.needed, bar.track, bar.slider_size, bar.slider_position),
            (true, 360.0, 60.0, 0.0)
        );
        assert_eq!(bar.position_at(360.0), 1960.0);
        assert_eq!(bar.position_dragged(150.0), 891.0);
        let moved = ScrollbarState::new(0.0, 360.0, 2142.0, 891.0);
        assert_eq!(moved.slider_position, 150.0);
        assert!(!ScrollbarState::new(0.0, 360.0, 100.0, 0.0).needed);
        assert_eq!(
            ScrollbarState::new(0.0, 360.0, 414.0, 0.0).slider_size,
            313.0
        );
    }
}
