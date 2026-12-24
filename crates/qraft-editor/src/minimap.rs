//! Minimap 采样与视口框换算。
//!
//! 参考 rscode `editor/minimap.rs` 的采样与布局概念；GPUI 侧只需知道每个缩略行
//! 对应哪些模型行，以及当前视口在缩略图里的位置。

/// 把 `line_count` 个模型行均匀采样到 `rows` 个缩略行，返回每行对应的模型行号。
/// 结果单调不减，最后一项为文档最后一行。
#[must_use]
pub fn sample_lines(line_count: usize, rows: usize) -> Vec<usize> {
    if line_count == 0 || rows == 0 {
        return Vec::new();
    }
    if rows >= line_count {
        return (0..line_count).collect();
    }
    let mut sampled = Vec::with_capacity(rows);
    for row in 0..rows {
        sampled.push(row * line_count / rows);
    }
    if let Some(last) = sampled.last_mut() {
        *last = line_count - 1;
    }
    sampled
}

/// 缩略图里的视口框（归一化 0..1 的起点与高度）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinimapWindow {
    pub top: f32,
    pub height: f32,
}

/// 由滚动位置计算缩略图视口框。
#[must_use]
pub fn viewport_window(
    scroll_top: f32,
    line_height: f32,
    viewport_height: f32,
    view_line_count: usize,
) -> MinimapWindow {
    let content = line_height * view_line_count.max(1) as f32;
    if content <= 0.0 || viewport_height <= 0.0 {
        return MinimapWindow {
            top: 0.0,
            height: 1.0,
        };
    }
    let height = (viewport_height / content).clamp(0.05, 1.0);
    let max_scroll = (content - viewport_height).max(0.0);
    let progress = if max_scroll <= 0.0 {
        0.0
    } else {
        (scroll_top / max_scroll).clamp(0.0, 1.0)
    };
    MinimapWindow {
        top: progress * (1.0 - height),
        height,
    }
}

/// 点击缩略图（`y` 为 0..1 比例）时目标 `scroll_top`。
#[must_use]
pub fn scroll_top_at(
    y: f32,
    line_height: f32,
    viewport_height: f32,
    view_line_count: usize,
    window: &MinimapWindow,
) -> f32 {
    let content = line_height * view_line_count.max(1) as f32;
    let max_scroll = (content - viewport_height).max(0.0);
    let usable = (1.0 - window.height).max(1e-4);
    let top = (y.clamp(0.0, 1.0) - window.height / 2.0).clamp(0.0, usable);
    top / usable * max_scroll
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampling_covers_document_edges() {
        let lines = sample_lines(100, 10);
        assert_eq!(lines.len(), 10);
        assert_eq!(lines[0], 0);
        assert_eq!(*lines.last().unwrap(), 99);
        assert!(lines.windows(2).all(|pair| pair[0] <= pair[1]));
    }

    #[test]
    fn window_tracks_scroll_progress() {
        let start = viewport_window(0.0, 20.0, 200.0, 100);
        assert_eq!(start.top, 0.0);
        assert!((start.height - 0.1).abs() < 1e-6);
        let end = viewport_window(1800.0, 20.0, 200.0, 100);
        assert!((end.top - 0.9).abs() < 1e-6);
        let target = scroll_top_at(0.95, 20.0, 200.0, 100, &end);
        assert!((target - 1800.0).abs() < 1.0);
    }
}
