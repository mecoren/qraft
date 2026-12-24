//! 文本缓冲抽象：内存文档与大文件窗口化缓冲。
//!
//! [`WindowedBuffer`] 只保留最近一窗行，按需通过加载回调从磁盘读取（大文件视图用它
//! 替代整文件读入内存）。行下标统一为 0 基。

use std::cell::RefCell;
use std::ops::Range;

/// 大文件窗口的一页。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BufferWindow {
    /// 本窗口首行的 0 基行号。
    pub start: usize,
    pub lines: Vec<String>,
    /// 最后一行是否因为超长被截断。
    pub truncated_last: bool,
}

impl BufferWindow {
    /// 窗口覆盖的 0 基半开行区间。
    #[must_use]
    pub fn range(&self) -> Range<usize> {
        self.start..self.start + self.lines.len()
    }

    /// 是否完整覆盖 `range`。
    #[must_use]
    pub fn covers(&self, range: &Range<usize>) -> bool {
        self.start <= range.start && range.end <= self.start + self.lines.len()
    }
}

/// 只读文本行来源。
pub trait TextBuffer {
    fn line_count(&self) -> usize;
    fn line(&self, index: usize) -> Option<String>;
}

impl TextBuffer for Vec<String> {
    fn line_count(&self) -> usize {
        self.len()
    }

    fn line(&self, index: usize) -> Option<String> {
        self.get(index).cloned()
    }
}

type WindowLoader = Box<dyn Fn(usize, usize) -> Option<BufferWindow>>;

/// 窗口化行缓冲：大文件只加载视口附近的行窗口。
pub struct WindowedBuffer {
    line_count: usize,
    window_lines: usize,
    loader: WindowLoader,
    cache: RefCell<Option<BufferWindow>>,
}

impl std::fmt::Debug for WindowedBuffer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WindowedBuffer")
            .field("line_count", &self.line_count)
            .field("window_lines", &self.window_lines)
            .field(
                "cached",
                &self.cache.borrow().as_ref().map(BufferWindow::range),
            )
            .finish_non_exhaustive()
    }
}

impl WindowedBuffer {
    /// 构造窗口化缓冲；`loader(start_line, max_lines)` 返回包含 `start_line` 的窗口。
    #[must_use]
    pub fn new(
        line_count: usize,
        window_lines: usize,
        loader: impl Fn(usize, usize) -> Option<BufferWindow> + 'static,
    ) -> Self {
        Self {
            line_count,
            window_lines: window_lines.max(1),
            loader: Box::new(loader),
            cache: RefCell::new(None),
        }
    }

    /// 确保 `range` 已进入缓存；返回该区间起点是否可用。
    pub fn ensure(&self, range: Range<usize>) -> bool {
        if self.line_count == 0 || range.start >= self.line_count {
            return false;
        }
        let range = range.start..range.end.min(self.line_count).max(range.start + 1);
        {
            let cache = self.cache.borrow();
            if cache.as_ref().is_some_and(|window| window.covers(&range)) {
                return true;
            }
        }
        let start = range.start.min(self.line_count.saturating_sub(1));
        if let Some(window) = (self.loader)(start, self.window_lines) {
            *self.cache.borrow_mut() = Some(window);
        }
        self.cache
            .borrow()
            .as_ref()
            .is_some_and(|window| window.range().contains(&range.start))
    }

    /// 读取一行；未命中窗口时自动加载。
    pub fn line(&self, index: usize) -> Option<String> {
        if index >= self.line_count {
            return None;
        }
        if !self.ensure(index..index + 1) {
            return None;
        }
        self.cache.borrow().as_ref().and_then(|window| {
            index
                .checked_sub(window.start)
                .and_then(|offset| window.lines.get(offset))
                .cloned()
        })
    }

    /// 读取一段连续行；未加载到的行用空串占位，行数始终与请求范围对齐。
    pub fn lines(&self, range: Range<usize>) -> Vec<String> {
        let end = range.end.min(self.line_count);
        if range.start >= end {
            return Vec::new();
        }
        self.ensure(range.clone());
        let cache = self.cache.borrow();
        (range.start..end)
            .map(|index| {
                cache
                    .as_ref()
                    .and_then(|window| {
                        index
                            .checked_sub(window.start)
                            .and_then(|offset| window.lines.get(offset))
                            .cloned()
                    })
                    .unwrap_or_default()
            })
            .collect()
    }

    /// 当前窗口范围（用于测试/调试）。
    #[must_use]
    pub fn cached_range(&self) -> Option<Range<usize>> {
        self.cache.borrow().as_ref().map(BufferWindow::range)
    }

    /// 指定行是否是被截断的最后一行。
    #[must_use]
    pub fn truncated_at(&self, index: usize) -> bool {
        self.cache.borrow().as_ref().is_some_and(|window| {
            window.truncated_last && window.range().contains(&index) && index + 1 == self.line_count
        })
    }

    /// 丢弃缓存。
    pub fn invalidate(&self) {
        *self.cache.borrow_mut() = None;
    }
}

impl TextBuffer for WindowedBuffer {
    fn line_count(&self) -> usize {
        self.line_count
    }

    fn line(&self, index: usize) -> Option<String> {
        Self::line(self, index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn loads_window_on_demand_and_reuses_covered_range() {
        let loads = Rc::new(Cell::new(0usize));
        let loads_for_loader = loads.clone();
        let buffer = WindowedBuffer::new(1000, 100, move |start, max_lines| {
            loads_for_loader.set(loads_for_loader.get() + 1);
            let start = start.min(950);
            let end = (start + max_lines).min(1000);
            Some(BufferWindow {
                start,
                lines: (start..end).map(|line| format!("line {line}")).collect(),
                truncated_last: false,
            })
        });
        assert_eq!(buffer.line(10).as_deref(), Some("line 10"));
        assert_eq!(loads.get(), 1);
        assert_eq!(buffer.line(90).as_deref(), Some("line 90"));
        assert_eq!(loads.get(), 1, "covered lines must not reload");
        assert_eq!(buffer.line(200).as_deref(), Some("line 200"));
        assert_eq!(loads.get(), 2);
        assert_eq!(buffer.lines(205..215).len(), 10);
        assert_eq!(loads.get(), 2);
        assert!(buffer.cached_range().is_some());
    }

    #[test]
    fn bytes_out_of_range_return_none() {
        let buffer = WindowedBuffer::new(3, 10, |_, _| {
            Some(BufferWindow {
                start: 0,
                lines: vec!["a".into(), "b".into(), "c".into()],
                truncated_last: false,
            })
        });
        assert_eq!(buffer.line(2).as_deref(), Some("c"));
        assert_eq!(buffer.line(3), None);
        assert_eq!(buffer.lines(2..10), vec!["c".to_string()]);
    }
}
