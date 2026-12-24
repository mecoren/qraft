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
}
