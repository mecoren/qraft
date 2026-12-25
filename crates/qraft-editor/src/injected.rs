//! 注入文本（inlay hint / 幽灵文本 / 颜色块）模型。
//!
//! 注入文本显示在两个模型字符之间但不属于文档：它让该行后续显示列右移。
//! 本模块维护“模型列 ↔ 显示列”的换算，供渲染与鼠标命中使用。

/// 光标能否停在注入文本左侧/右侧。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorStops {
    Left,
    Right,
    #[default]
    Both,
}

impl CursorStops {
    #[must_use]
    pub const fn allows_left(self) -> bool {
        !matches!(self, Self::Right)
    }

    #[must_use]
    pub const fn allows_right(self) -> bool {
        !matches!(self, Self::Left)
    }
}

/// 一段注入文本：插在 `line` 行 `column` 列（模型字符列）之前。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InjectedText {
    pub line: usize,
    pub column: usize,
    pub text: String,
    /// 伪元素宽度占用的列数；默认等于文本字符数。
    pub width: usize,
    pub stops: CursorStops,
}

impl InjectedText {
    #[must_use]
    pub fn new(line: usize, column: usize, text: impl Into<String>) -> Self {
        let text = text.into();
        let width = text.chars().count();
        Self {
            line,
            column,
            text,
            width,
            stops: CursorStops::Both,
        }
    }

    #[must_use]
    pub fn with_width(mut self, width: usize) -> Self {
        self.width = width;
        self
    }

    #[must_use]
    pub fn with_stops(mut self, stops: CursorStops) -> Self {
        self.stops = stops;
        self
    }
}

/// 一行上的注入文本集合。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InjectedTextSet {
    entries: Vec<InjectedText>,
}

impl InjectedTextSet {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// 添加一段注入文本；同列保持添加顺序。
    pub fn push(&mut self, injected: InjectedText) {
        self.entries.push(injected);
        self.entries.sort_by_key(|entry| entry.column);
    }

    #[must_use]
    pub fn entries(&self) -> &[InjectedText] {
        &self.entries
    }

    pub fn at_column(&self, column: usize) -> impl Iterator<Item = &InjectedText> {
        self.entries
            .iter()
            .filter(move |entry| entry.column == column)
    }

    /// 模型列 → 显示列。`after` 为真时位于该列注入文本之后。
    #[must_use]
    pub fn view_column(&self, column: usize, after: bool) -> usize {
        let shift: usize = self
            .entries
            .iter()
            .filter(|entry| entry.column < column || (after && entry.column == column))
            .map(|entry| entry.width)
            .sum();
        column + shift
    }

    /// 显示列 → 模型列；落在注入文本内部时返回其左侧模型列，`true` 表示恰在注入文本右侧。
    #[must_use]
    pub fn model_column(&self, view_column: usize) -> (usize, bool) {
        let mut model = 0usize;
        let mut shown = 0usize;
        for entry in &self.entries {
            if model < entry.column {
                let available = entry.column - model;
                let needed = view_column.saturating_sub(shown);
                if needed < available {
                    return (model + needed, false);
                }
                model = entry.column;
                shown += available;
            }
            if view_column < shown + entry.width {
                return (model, false);
            }
            shown += entry.width;
            if view_column == shown {
                return (model, true);
            }
        }
        (model + view_column.saturating_sub(shown), false)
    }

    /// 生成该行的显示文本（把注入文本插入模型文本中）。
    #[must_use]
    pub fn display_text(&self, line: &str) -> String {
        if self.entries.is_empty() {
            return line.to_string();
        }
        let chars: Vec<char> = line.chars().collect();
        let mut out = String::new();
        let mut cursor = 0usize;
        for entry in &self.entries {
            let column = entry.column.min(chars.len());
            if column > cursor {
                out.extend(&chars[cursor..column]);
                cursor = column;
            } else if column < cursor {
                // 同列多段注入按添加顺序拼接，不移动模型光标。
                out.push_str(&entry.text);
                continue;
            }
            out.push_str(&entry.text);
        }
        out.extend(&chars[cursor..]);
        out
    }

    /// 可见列数（注入文本也算宽度）。
    #[must_use]
    pub fn visible_len(&self, line_len: usize) -> usize {
        line_len + self.entries.iter().map(|entry| entry.width).sum::<usize>()
    }
}

/// 一行的列坐标布局：模型字符的 x、注入文本宽度、grapheme 边界换算。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineLayout {
    text_x: Vec<f32>,
    injections: Vec<(usize, f32)>,
    grapheme_stops: Vec<usize>,
}

impl LineLayout {
    /// `injections` 为 (字符列, 宽度) 列表，宽度单位为典型半宽字符列。
    #[must_use]
    pub fn new(text: &str, tab_size: usize, injections: &[(usize, f32)]) -> Self {
        let tab_size = tab_size.max(1);
        let chars: Vec<char> = text.chars().collect();
        let mut text_x = Vec::with_capacity(chars.len() + 1);
        let mut visible = 0usize;
        let mut x = 0f32;
        text_x.push(0.0);
        for &ch in &chars {
            let width = crate::word_wrap::char_width(ch, visible, tab_size);
            visible += width;
            x += width as f32;
            text_x.push(x);
        }
        let mut grapheme_stops = Vec::new();
        let mut offset = 0;
        while offset < chars.len() {
            grapheme_stops.push(offset);
            offset += crate::graphemes::next_char_length(&chars, offset);
        }
        grapheme_stops.push(chars.len());
        let mut sorted_injections: Vec<(usize, f32)> = injections
            .iter()
            .copied()
            .filter(|(column, width)| *column <= chars.len() && *width > 0.0)
            .collect();
        sorted_injections.sort_by_key(|a| a.0);
        Self {
            text_x,
            injections: sorted_injections,
            grapheme_stops,
        }
    }

    fn len(&self) -> usize {
        self.text_x.len().saturating_sub(1)
    }

    fn injected_before(&self, column: usize, including_column: bool) -> f32 {
        self.injections
            .iter()
            .take_while(|(at, _)| *at < column || (including_column && *at == column))
            .map(|(_, width)| *width)
            .sum()
    }

    /// 模型文本字符列处的 x（不含注入文本）。
    #[must_use]
    pub fn text_x_at(&self, column: usize) -> f32 {
        self.text_x[column.min(self.len())]
    }

    /// 模型列 `column` 之前的 x（不含该列注入文本）。
    #[must_use]
    pub fn x(&self, column: usize) -> f32 {
        let column = column.min(self.len());
        self.text_x[column] + self.injected_before(column, false)
    }

    /// 光标在 `column` 且越过 `past` 个该列注入文本时的 x。
    #[must_use]
    pub fn cursor_x(&self, column: usize, past: usize) -> f32 {
        let column = column.min(self.len());
        let at_column: f32 = self
            .injections
            .iter()
            .filter(|(at, _)| *at == column)
            .take(past)
            .map(|(_, width)| *width)
            .sum();
        self.x(column) + at_column
    }

    /// 字符 `column` 起始 x（包含该列的注入文本）。
    #[must_use]
    pub fn char_x(&self, column: usize) -> f32 {
        let column = column.min(self.len());
        self.text_x[column] + self.injected_before(column, true)
    }

    /// 模型字符范围对应的 (start_x, end_x)；空范围位于注入文本之前。
    #[must_use]
    pub fn range(&self, start: usize, end: usize) -> (f32, f32) {
        if start == end {
            (self.x(start), self.x(start))
        } else {
            (self.char_x(start), self.x(end))
        }
    }

    /// 含行尾注入文本的行宽。
    #[must_use]
    pub fn width(&self) -> f32 {
        self.char_x(self.len())
    }

    /// 包含 `column` 的 grapheme 簇字符列范围。
    #[must_use]
    pub fn cluster_bounds(&self, column: usize) -> std::ops::Range<usize> {
        let len = self.len();
        if len == 0 {
            return 0..0;
        }
        let column = column.min(len);
        let index = self
            .grapheme_stops
            .partition_point(|&stop| stop <= column)
            .saturating_sub(1);
        let start = self
            .grapheme_stops
            .get(index)
            .copied()
            .unwrap_or(0)
            .min(len);
        let end = self
            .grapheme_stops
            .get(index + 1)
            .copied()
            .unwrap_or(len)
            .min(len);
        start..end.max(start)
    }

    /// 距离 x 最近的字符列（平局取左侧）。
    #[must_use]
    pub fn column_at(&self, x: f32) -> usize {
        let len = self.len();
        let mut best_column = 0;
        let mut best_distance = f32::MAX;
        for column in 0..=len {
            for past in 0..=self
                .injections
                .iter()
                .filter(|(at, _)| *at == column)
                .count()
            {
                let distance = (self.cursor_x(column, past) - x).abs();
                if distance + 1e-4 < best_distance {
                    best_distance = distance;
                    best_column = column;
                }
            }
        }
        best_column
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shifts_view_columns_and_round_trips() {
        let mut set = InjectedTextSet::default();
        set.push(InjectedText::new(0, 2, "hint"));
        assert_eq!(set.view_column(0, false), 0);
        assert_eq!(set.view_column(2, false), 2);
        assert_eq!(set.view_column(2, true), 6);
        assert_eq!(set.view_column(3, false), 7);
        assert_eq!(set.model_column(3), (2, false));
        assert_eq!(set.model_column(6), (2, true));
        assert_eq!(set.model_column(7), (3, false));
    }

    #[test]
    fn display_text_inserts_text_and_counts_width() {
        let mut set = InjectedTextSet::default();
        set.push(InjectedText::new(0, 1, "123").with_stops(CursorStops::Right));
        assert_eq!(set.display_text("abcd"), "a123bcd");
        assert_eq!(set.visible_len(4), 7);
        assert_eq!(set.entries()[0].stops, CursorStops::Right);
    }

    #[test]
    fn line_layout_counts_injections_clusters_and_ranges() {
        let layout = LineLayout::new("a\u{301}bc", 4, &[(2, 3.0)]);
        assert_eq!(layout.cluster_bounds(1), 0..2);
        assert_eq!(layout.text_x_at(2), 1.0);
        assert!((layout.x(2) - 1.0).abs() < 1e-6);
        assert!((layout.char_x(2) - 4.0).abs() < 1e-6);
        assert!((layout.cursor_x(2, 1) - 4.0).abs() < 1e-6);
        assert!((layout.width() - 6.0).abs() < 1e-6);
        let (start, end) = layout.range(1, 3);
        assert!((start - 1.0).abs() < 1e-6);
        assert!((end - 5.0).abs() < 1e-6);
        assert_eq!(layout.column_at(3.8), 2);
    }
}
