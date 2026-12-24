//! 折叠：折叠区间、折叠状态与隐藏行映射。
//!
//! 对应 rscode `editor/folding.rs`（Apache-2.0）：保留 `FoldingRegions` 的
//! `sanitize_and_merge` / `find_range` 语义与 `FoldingModel` 的隐藏行计算。
//! 行号在本 crate 统一为 0 基、`start..=end` 闭区间。

use std::ops::Range;

/// 折叠来源。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FoldSource {
    #[default]
    Provider,
    UserDefined,
    Recovered,
}

/// 一个折叠区间（0 基、闭区间）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoldRange {
    pub start: usize,
    pub end: usize,
    pub kind: Option<String>,
    pub collapsed: bool,
    pub source: FoldSource,
}

impl FoldRange {
    #[must_use]
    pub fn new(start: usize, end: usize) -> Self {
        Self {
            start,
            end,
            kind: None,
            collapsed: false,
            source: FoldSource::Provider,
        }
    }

    #[must_use]
    pub fn contained_by(&self, other: &Self) -> bool {
        other.start <= self.start && other.end >= self.end
    }

    fn contains_line(&self, line: usize) -> bool {
        self.start <= line && line <= self.end
    }
}

const MAX_FOLDING_REGIONS: usize = 0xFFFF;

/// 按 start 排序、带父区间索引的折叠区间集合。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FoldingRegions {
    ranges: Vec<FoldRange>,
    parents: Vec<Option<usize>>,
    pub limited: Option<usize>,
}

impl FoldingRegions {
    /// 构造区间集合；输入必须按 start 递增且嵌套合法。
    #[must_use]
    pub fn new(ranges: Vec<FoldRange>) -> Self {
        let ranges: Vec<FoldRange> = ranges.into_iter().take(MAX_FOLDING_REGIONS).collect();
        let mut parents = Vec::with_capacity(ranges.len());
        let mut stack: Vec<usize> = Vec::new();
        for (index, range) in ranges.iter().enumerate() {
            while stack
                .last()
                .is_some_and(|&last| !range.contained_by(&ranges[last]))
            {
                stack.pop();
            }
            parents.push(stack.last().copied());
            stack.push(index);
        }
        Self {
            ranges,
            parents,
            limited: None,
        }
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.ranges.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.ranges.is_empty()
    }

    #[must_use]
    pub fn ranges(&self) -> &[FoldRange] {
        &self.ranges
    }

    #[must_use]
    pub fn get(&self, index: usize) -> &FoldRange {
        &self.ranges[index]
    }

    #[must_use]
    pub fn is_collapsed(&self, index: usize) -> bool {
        self.ranges[index].collapsed
    }

    pub fn set_collapsed(&mut self, index: usize, collapsed: bool) {
        if let Some(range) = self.ranges.get_mut(index) {
            range.collapsed = collapsed;
        }
    }

    #[must_use]
    pub fn parent(&self, index: usize) -> Option<usize> {
        self.parents.get(index).copied().flatten()
    }

    /// 包含 `line` 的最内层区间。
    #[must_use]
    pub fn find_range(&self, line: usize) -> Option<usize> {
        let mut index = self
            .ranges
            .partition_point(|range| range.start <= line)
            .checked_sub(1)?;
        if self.ranges[index].end >= line {
            return Some(index);
        }
        while let Some(parent) = self.parents[index] {
            if self.ranges[parent].contains_line(line) {
                return Some(parent);
            }
            index = parent;
        }
        None
    }

    /// `sanitizeAndMerge`：把提供方区间 `a` 与折叠/手动区间 `b` 合并，
    /// 丢弃重叠、越界或跨父区间的非法区间。
    #[must_use]
    pub fn sanitize_and_merge(
        a: &[FoldRange],
        b: &[FoldRange],
        max_line: usize,
        selection: Option<&[usize]>,
    ) -> Vec<FoldRange> {
        let (mut index_a, mut index_b) = (0, 0);
        let mut stacked: Vec<FoldRange> = Vec::new();
        let mut top: Option<FoldRange> = None;
        let mut previous_line: Option<usize> = None;
        let mut result = Vec::new();
        while index_a < a.len() || index_b < b.len() {
            let (next_a, next_b) = (a.get(index_a), b.get(index_b));
            let mut use_range = None;
            if let Some(next_b) =
                next_b.filter(|next_b| next_a.is_none_or(|next_a| next_a.start >= next_b.start))
            {
                if let Some(next_a) = next_a.filter(|next_a| next_a.start == next_b.start) {
                    if next_b.source == FoldSource::UserDefined {
                        use_range = Some(next_b.clone());
                    } else {
                        let mut range = next_a.clone();
                        range.collapsed = next_b.collapsed
                            && (next_a.end == next_b.end
                                || !starts_inside(selection, next_a.start + 1, next_a.end));
                        range.source = FoldSource::Provider;
                        use_range = Some(range);
                    }
                    index_a += 1;
                } else {
                    let mut range = next_b.clone();
                    if next_b.collapsed && next_b.source == FoldSource::Provider {
                        range.source = FoldSource::Recovered;
                    }
                    use_range = Some(range);
                }
                index_b += 1;
            } else {
                let Some(next_a) = next_a else { break };
                let overridden = b[index_b..]
                    .iter()
                    .take_while(|prescan| prescan.start <= next_a.end)
                    .any(|prescan| {
                        prescan.source == FoldSource::UserDefined && prescan.end > next_a.end
                    });
                if !overridden {
                    use_range = Some(next_a.clone());
                }
                index_a += 1;
            }
            let Some(range) = use_range else { continue };
            while top.as_ref().is_some_and(|top| top.end < range.start) {
                top = stacked.pop();
            }
            if range.end > range.start
                && previous_line.is_none_or(|previous| range.start > previous)
                && range.end <= max_line
                && top.as_ref().is_none_or(|top| top.end > range.end)
            {
                previous_line = Some(range.start);
                if let Some(top) = top.take() {
                    stacked.push(top);
                }
                top = Some(range.clone());
                result.push(range);
            }
        }
        result
    }
}

fn starts_inside(selection: Option<&[usize]>, start: usize, end: usize) -> bool {
    selection.is_some_and(|lines| lines.iter().any(|line| (start..=end).contains(line)))
}

/// 折叠模型：维护区间与当前折叠后的可见行映射。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FoldingModel {
    pub regions: FoldingRegions,
    line_count: usize,
}

impl FoldingModel {
    /// 用新的区间集合替换现有区间，保留仍然存在的区间折叠状态。
    pub fn update(&mut self, ranges: Vec<FoldRange>, line_count: usize) {
        self.regions = FoldingRegions::new(ranges);
        self.line_count = line_count;
    }

    #[must_use]
    pub fn line_count(&self) -> usize {
        self.line_count
    }

    #[must_use]
    pub fn is_collapsed(&self, index: usize) -> bool {
        self.regions.is_collapsed(index)
    }

    pub fn set_collapsed(&mut self, index: usize, collapsed: bool) {
        self.regions.set_collapsed(index, collapsed);
    }

    pub fn toggle(&mut self, index: usize) {
        if index < self.regions.len() {
            let collapsed = self.regions.is_collapsed(index);
            self.regions.set_collapsed(index, !collapsed);
        }
    }

    pub fn collapse_all(&mut self) {
        for index in 0..self.regions.len() {
            self.regions.set_collapsed(index, true);
        }
    }

    pub fn expand_all(&mut self) {
        for index in 0..self.regions.len() {
            self.regions.set_collapsed(index, false);
        }
    }

    /// 折叠隐藏的模型行区间（合并相互覆盖的折叠）。
    fn hidden_ranges(&self) -> Vec<Range<usize>> {
        let mut ranges: Vec<Range<usize>> = Vec::new();
        for range in self.regions.ranges() {
            if range.collapsed && range.end > range.start {
                ranges.push(range.start + 1..range.end + 1);
            }
        }
        ranges.sort_by_key(|range| range.start);
        let mut merged: Vec<Range<usize>> = Vec::new();
        for range in ranges {
            match merged.last_mut() {
                Some(last) if range.start <= last.end => last.end = last.end.max(range.end),
                _ => merged.push(range),
            }
        }
        merged
    }

    #[must_use]
    pub fn is_hidden(&self, model_line: usize) -> bool {
        self.regions.find_range(model_line).is_some_and(|index| {
            let range = self.regions.get(index);
            range.collapsed && model_line > range.start
        })
    }

    /// 折叠后可见行数。
    #[must_use]
    pub fn view_line_count(&self) -> usize {
        let hidden: usize = self
            .hidden_ranges()
            .iter()
            .map(|range| range.end - range.start)
            .sum();
        self.line_count.saturating_sub(hidden)
    }

    /// 模型行 -> 视图行；被隐藏的行映射到折叠起始行。
    #[must_use]
    pub fn view_line(&self, model_line: usize) -> usize {
        let model_line = model_line.min(self.line_count.saturating_sub(1));
        let mut view = model_line;
        for range in self.hidden_ranges() {
            if range.start <= model_line && model_line < range.end {
                view = view.saturating_sub(model_line - (range.start - 1));
                break;
            }
            if range.end <= model_line {
                view = view.saturating_sub(range.end - range.start);
            }
        }
        view
    }

    /// 视图行 -> 模型行。
    #[must_use]
    pub fn model_line(&self, view_line: usize) -> usize {
        let mut model = view_line;
        for range in self.hidden_ranges() {
            if range.start <= model {
                model += range.end - range.start;
            } else {
                break;
            }
        }
        model.min(self.line_count.saturating_sub(1))
    }

    /// 在可视行范围内挑选需要绘制的模型行。
    #[must_use]
    pub fn visible_model_lines(&self, view_start: usize, view_end: usize) -> Vec<usize> {
        (view_start..view_end.min(self.view_line_count()))
            .map(|view| self.model_line(view))
            .collect()
    }

    /// 从某行开始的折叠区间（用于行号槽的折叠图标）。
    #[must_use]
    pub fn fold_starting_at(&self, line: usize) -> Option<usize> {
        self.regions
            .ranges()
            .iter()
            .position(|range| range.start == line)
    }
}

/// 按缩进与 `#region` 标记计算折叠区间（0 基闭区间）。
///
/// 对齐 rscode `indentRangeProvider.ts` 的基本行为：忽略空行，把后续缩进更深的
/// 连续行折叠到当前行；同时识别最常见的 `#region` / `#endregion` 与
/// `// #region` / `// #endregion`。
#[must_use]
pub fn compute_fold_ranges(
    lines: &[String],
    tab_size: usize,
    max_regions: Option<usize>,
) -> Vec<FoldRange> {
    let limit = max_regions
        .unwrap_or(MAX_FOLDING_REGIONS)
        .min(MAX_FOLDING_REGIONS);
    let indent_of = |line: &str| -> Option<usize> {
        if line.trim().is_empty() {
            return None;
        }
        let mut indent = 0usize;
        for ch in line.chars() {
            match ch {
                ' ' => indent += 1,
                '\t' => indent = indent - indent % tab_size + tab_size,
                _ => break,
            }
        }
        Some(indent)
    };
    let nonempty: Vec<(usize, usize)> = lines
        .iter()
        .enumerate()
        .filter_map(|(index, line)| indent_of(line).map(|indent| (index, indent)))
        .collect();
    let mut next_break: Vec<Option<usize>> = vec![None; nonempty.len()];
    let mut stack: Vec<usize> = Vec::new();
    for index in 0..nonempty.len() {
        while let Some(&previous) = stack.last() {
            if nonempty[index].1 <= nonempty[previous].1 {
                stack.pop();
                next_break[previous] = Some(index);
            } else {
                break;
            }
        }
        stack.push(index);
    }
    let mut ranges: Vec<FoldRange> = Vec::new();

    // 1. 缩进折叠：每个非空行覆盖到下一个缩进不更深（或文末）之前的最后一个非空行。
    let last_line = nonempty.last().map_or(0, |entry| entry.0);
    for (index, &(start, _)) in nonempty.iter().enumerate() {
        if ranges.len() >= limit {
            break;
        }
        let end = next_break[index].map_or(last_line, |next| nonempty[next - 1].0);
        if end > start {
            ranges.push(FoldRange::new(start, end));
        }
    }

    // 2. 区域标记折叠。
    let mut stack: Vec<usize> = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let trimmed = line.trim_start();
        let is_start = trimmed.starts_with("#region")
            || trimmed.starts_with("// #region")
            || trimmed.starts_with("//#region")
            || trimmed.starts_with("/* #region");
        let is_end = trimmed.starts_with("#endregion")
            || trimmed.starts_with("// #endregion")
            || trimmed.starts_with("//#endregion")
            || trimmed.starts_with("/* #endregion");
        if is_start {
            stack.push(index);
        } else if is_end
            && let Some(start) = stack.pop()
            && index > start
            && ranges.len() < limit
        {
            ranges.push(FoldRange {
                kind: Some("region".to_string()),
                ..FoldRange::new(start, index)
            });
        }
    }

    ranges.sort_by_key(|range| (range.start, std::cmp::Reverse(range.end)));
    ranges.truncate(limit);
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &[&str]) -> Vec<String> {
        text.iter().map(|line| (*line).to_string()).collect()
    }

    #[test]
    fn blank_lines_do_not_extend_or_break_indent_folds() {
        let text = lines(&["root", "    a", "", "    b", "", "tail"]);
        let ranges: Vec<_> = compute_fold_ranges(&text, 4, None)
            .into_iter()
            .map(|range| (range.start, range.end))
            .collect();
        assert_eq!(ranges, vec![(0, 3)]);
    }

    #[test]
    fn compute_indentation_ranges() {
        let text = lines(&[
            "fn main() {",
            "    let a = 1;",
            "    if a {",
            "        run();",
            "    }",
            "}",
        ]);
        let ranges: Vec<_> = compute_fold_ranges(&text, 4, None)
            .into_iter()
            .map(|range| (range.start, range.end))
            .collect();
        assert!(ranges.contains(&(0, 4)));
        assert!(ranges.contains(&(2, 3)));
    }

    #[test]
    fn region_markers_fold() {
        let text = lines(&["#region a", "one", "two", "#endregion"]);
        let ranges = compute_fold_ranges(&text, 4, Some(10));
        assert!(
            ranges
                .iter()
                .any(|range| range.start == 0 && range.end == 3)
        );
    }

    #[test]
    fn hidden_lines_map_to_view() {
        let text = lines(&["a", "b", "c", "d", "e"]);
        let mut model = FoldingModel::default();
        model.update(compute_fold_ranges(&text, 4, None), text.len());
        let mut regions = FoldingRegions::new(vec![FoldRange {
            collapsed: true,
            ..FoldRange::new(1, 3)
        }]);
        regions.set_collapsed(0, true);
        model.regions = regions;
        assert_eq!(model.view_line_count(), 3);
        assert_eq!(model.view_line(1), 1);
        assert_eq!(model.view_line(2), 1);
        assert_eq!(model.view_line(4), 2);
        assert_eq!(model.model_line(2), 4);
        assert!(model.is_hidden(2));
        assert!(!model.is_hidden(1));
    }

    #[test]
    fn sanitize_and_merge_keeps_provider_ranges() {
        let provider = |start, end, kind: &str| FoldRange {
            kind: Some(kind.to_string()),
            ..FoldRange::new(start, end)
        };
        let a = [
            provider(0, 10, "A"),
            provider(1, 10, "Z"),
            provider(2, 8, "C"),
        ];
        let b = [FoldRange {
            collapsed: true,
            ..FoldRange::new(2, 8)
        }];
        let result = FoldingRegions::sanitize_and_merge(&a, &b, 10, None);
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].kind.as_deref(), Some("A"));
        assert_eq!(result[1].kind.as_deref(), Some("C"));
        assert!(result[1].collapsed);
    }
}
