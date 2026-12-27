//! 折叠：折叠区间、折叠状态与隐藏行映射。
//!
//! 对应 rscode `editor/folding.rs`（Apache-2.0）：保留 `FoldingRegions` 的
//! `sanitize_and_merge` / `find_range` 语义与 `FoldingModel` 的隐藏行计算。
//! 行号在本 crate 统一为 0 基、`start..=end` 闭区间。

use std::cell::RefCell;
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use crate::selection::{Position, Selection};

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
#[derive(Clone, Debug, Default)]
pub struct FoldingModel {
    pub regions: FoldingRegions,
    line_count: usize,
    /// 合并后的隐藏行区间缓存；折叠状态/区间变化时失效。
    hidden_cache: RefCell<Option<Rc<[Range<usize>]>>>,
}

impl PartialEq for FoldingModel {
    fn eq(&self, other: &Self) -> bool {
        self.line_count == other.line_count && self.regions == other.regions
    }
}

impl Eq for FoldingModel {}

impl FoldingModel {
    /// 用新的区间集合替换现有区间，保留相同区间的折叠状态与手动来源。
    pub fn update(&mut self, ranges: Vec<FoldRange>, line_count: usize) {
        let previous: HashMap<(usize, usize), (bool, bool)> = self
            .regions
            .ranges()
            .iter()
            .map(|old| {
                (
                    (old.start, old.end),
                    (old.collapsed, old.source == FoldSource::UserDefined),
                )
            })
            .collect();
        let mut ranges = ranges;
        for range in &mut ranges {
            if let Some(&(collapsed, user_defined)) = previous.get(&(range.start, range.end)) {
                range.collapsed = collapsed;
                if user_defined {
                    range.source = FoldSource::UserDefined;
                }
            }
        }
        self.regions = FoldingRegions::new(ranges);
        self.line_count = line_count;
        self.invalidate_hidden();
    }

    fn invalidate_hidden(&self) {
        *self.hidden_cache.borrow_mut() = None;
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
        self.invalidate_hidden();
    }

    pub fn toggle(&mut self, index: usize) {
        if index < self.regions.len() {
            let collapsed = self.regions.is_collapsed(index);
            self.regions.set_collapsed(index, !collapsed);
            self.invalidate_hidden();
        }
    }

    pub fn collapse_all(&mut self) {
        for index in 0..self.regions.len() {
            self.regions.set_collapsed(index, true);
        }
        self.invalidate_hidden();
    }

    pub fn expand_all(&mut self) {
        for index in 0..self.regions.len() {
            self.regions.set_collapsed(index, false);
        }
        self.invalidate_hidden();
    }

    /// 折叠隐藏的模型行区间（合并相互覆盖的折叠）；结果按折叠状态缓存。
    pub fn hidden_ranges(&self) -> Rc<[Range<usize>]> {
        if let Some(cached) = self.hidden_cache.borrow().as_ref() {
            return Rc::clone(cached);
        }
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
        let cached: Rc<[Range<usize>]> = merged.into();
        *self.hidden_cache.borrow_mut() = Some(Rc::clone(&cached));
        cached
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
        let hidden = self.hidden_ranges();
        for range in hidden.iter() {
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
        let hidden = self.hidden_ranges();
        for range in hidden.iter() {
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

/// 持久化的折叠区间记忆（0 基行号）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineMemento {
    pub start: usize,
    pub end: usize,
    pub checksum: Option<u32>,
    pub collapsed: Option<bool>,
    pub source: Option<FoldSource>,
}

/// 折叠控件的三种显示状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoldDecoration {
    Expanded,
    Collapsed,
    Hidden,
}

fn lines_checksum(lines: &[String], start: usize, end: usize) -> u32 {
    let mut hash: u32 = 0;
    for line in lines.iter().take(end).skip(start) {
        for unit in line.encode_utf16() {
            hash = hash
                .wrapping_shl(5)
                .wrapping_sub(hash)
                .wrapping_add(u32::from(unit));
        }
    }
    hash
}

/// `intervalTree.ts nodeAcceptEdit`：位置 marker 在 start..end 被替换为结束于 new_end 的文本后的新位置。
#[must_use]
pub fn tracked(
    marker: Position,
    start: Position,
    end: Position,
    new_end: Position,
    stick_to_previous: bool,
) -> Position {
    if marker < start || (marker == start && (start != end || stick_to_previous)) {
        return marker;
    }
    if marker <= end {
        return new_end;
    }
    if marker.line == end.line {
        return Position::new(new_end.line, new_end.column + marker.column - end.column);
    }
    Position::new(marker.line + new_end.line - end.line, marker.column)
}

impl FoldingModel {
    /// `toggleCollapseState`：每个区间翻转一次。
    pub fn toggle_collapse_state(&mut self, mut regions: Vec<usize>) {
        regions.sort_unstable();
        regions.dedup();
        let mut changed = false;
        for index in regions {
            if index < self.regions.len() {
                let collapsed = self.regions.is_collapsed(index);
                self.regions.set_collapsed(index, !collapsed);
                changed = true;
            }
        }
        if changed {
            self.invalidate_hidden();
        }
    }

    /// `setHiddenAreas` 的折叠侧等价物（其它来源的隐藏区域暂不支持）。
    #[must_use]
    pub fn has_hidden(&self) -> bool {
        !self.hidden_ranges().is_empty()
    }

    /// `update` 的上游版本：保留已折叠与手动区间，并让选区所在的折叠区间展开。
    pub fn update_regions(
        &mut self,
        new_regions: FoldingRegions,
        line_count: usize,
        selection: Option<&[usize]>,
    ) {
        let current: Vec<FoldRange> = self
            .regions
            .ranges()
            .iter()
            .filter(|range| range.collapsed || range.source == FoldSource::UserDefined)
            .cloned()
            .collect();
        let merged = FoldingRegions::sanitize_and_merge(
            new_regions.ranges(),
            &current,
            line_count.saturating_sub(1),
            selection,
        );
        self.regions = FoldingRegions::new(merged);
        self.invalidate_hidden();
        self.line_count = line_count;
    }

    /// `removeManualRanges`：移除与选区相交的手动折叠区间。
    pub fn remove_manual_ranges(&mut self, selections: &[Selection]) {
        let keep = |range: &FoldRange| {
            range.source != FoldSource::UserDefined
                || !selections.iter().any(|selection| {
                    let start = selection.start().line;
                    let end = selection.end().line;
                    !(start > range.end || range.start > end)
                })
        };
        let kept: Vec<FoldRange> = self
            .regions
            .ranges()
            .iter()
            .filter(|range| keep(range))
            .cloned()
            .collect();
        self.regions = FoldingRegions::new(kept);
        self.invalidate_hidden();
    }

    /// `getMemento`：保存已折叠与手动区间。
    #[must_use]
    pub fn get_memento(&self, lines: &[String]) -> Option<Vec<LineMemento>> {
        let mut result = Vec::new();
        for range in self.regions.ranges() {
            if range.source == FoldSource::Provider && !range.collapsed {
                continue;
            }
            if range.start >= range.end || range.end >= lines.len() {
                continue;
            }
            result.push(LineMemento {
                start: range.start,
                end: range.end,
                checksum: Some(lines_checksum(lines, range.start, range.end + 1)),
                collapsed: Some(range.collapsed),
                source: Some(range.source),
            });
        }
        (!result.is_empty()).then_some(result)
    }

    /// `applyMemento`：恢复校验和仍匹配的折叠区间。
    pub fn apply_memento(&mut self, lines: &[String], state: &[LineMemento]) {
        let mut restore = Vec::new();
        for memento in state {
            if memento.start >= memento.end || memento.end >= lines.len() {
                continue;
            }
            if memento.checksum.is_none_or(|checksum| {
                checksum == lines_checksum(lines, memento.start, memento.end + 1)
            }) {
                restore.push(FoldRange {
                    start: memento.start,
                    end: memento.end,
                    kind: None,
                    collapsed: memento.collapsed.unwrap_or(true),
                    source: memento.source.unwrap_or_default(),
                });
            }
        }
        let merged = FoldingRegions::sanitize_and_merge(
            self.regions.ranges(),
            &restore,
            lines.len().saturating_sub(1),
            None,
        );
        self.regions = FoldingRegions::new(merged);
        self.invalidate_hidden();
    }

    #[must_use]
    pub fn region_at_line(&self, line: usize) -> Option<usize> {
        self.regions.find_range(line)
    }

    /// `getAllRegionsAtLine`：包含 `line` 的区间，按由内到外排列。
    pub fn all_regions_at_line(
        &self,
        line: usize,
        filter: impl Fn(&FoldRange, usize) -> bool,
    ) -> Vec<usize> {
        let mut result = Vec::new();
        let mut index = self.regions.find_range(line);
        let mut level = 1;
        while let Some(current) = index {
            if filter(self.regions.get(current), level) {
                result.push(current);
            }
            level += 1;
            index = self.regions.parent(current);
        }
        result
    }

    /// `getRegionsInside`：`region` 内部（`None` 为全部）满足过滤器的区间与层级。
    pub fn regions_inside(
        &self,
        region: Option<usize>,
        filter: impl Fn(&FoldRange, usize) -> bool,
    ) -> Vec<usize> {
        let first = region.map_or(0, |region| region + 1);
        let end = region.map_or(usize::MAX, |region| self.regions.get(region).end);
        let mut result = Vec::new();
        let mut stack: Vec<usize> = Vec::new();
        for index in first..self.regions.len() {
            let current = self.regions.get(index);
            if current.start >= end {
                break;
            }
            while stack
                .last()
                .is_some_and(|&last| !current.contained_by(self.regions.get(last)))
            {
                stack.pop();
            }
            stack.push(index);
            if filter(current, stack.len()) {
                result.push(index);
            }
        }
        result
    }

    /// 折叠控件点击（rscode `folding_controller::click_fold_control`）：点击 `line` 的
    /// 折叠图标，或折叠区间行尾；`surrounding`（Alt）切换外围区间，`recursive`
    /// （Shift）先切换内部同状态的区间。返回是否处理。
    pub fn click_fold_control(
        &mut self,
        line: usize,
        icon: bool,
        surrounding: bool,
        recursive: bool,
    ) -> bool {
        let Some(region) = self
            .region_at_line(line)
            .filter(|&region| self.regions.get(region).start == line)
        else {
            return false;
        };
        let collapsed = self.regions.is_collapsed(region);
        if !icon && !collapsed {
            return false;
        }
        let range = self.regions.get(region).clone();
        let mut to_toggle = Vec::new();
        if surrounding {
            let outside = self.regions_inside(None, |other, _| {
                !other.contained_by(&range) && !range.contained_by(other)
            });
            to_toggle = outside
                .iter()
                .copied()
                .filter(|&index| self.regions.is_collapsed(index))
                .collect();
            if to_toggle.is_empty() {
                to_toggle = outside;
            }
        } else {
            if recursive {
                to_toggle =
                    self.regions_inside(Some(region), |other, _| other.collapsed == collapsed);
            }
            if collapsed || !recursive || to_toggle.is_empty() {
                to_toggle.push(region);
            }
        }
        self.toggle_collapse_state(to_toggle);
        true
    }

    /// `FoldRangeFromSelectionAction`：跨多行的选区各生成一个折叠的手动区间，返回最后一个
    /// 选区起点作为新光标位置；没有多行选区时返回 `None`。
    pub fn fold_selection_ranges(&mut self, selections: &[Selection]) -> Option<Position> {
        let mut collapse = Vec::new();
        let mut caret = None;
        for selection in selections {
            let (start, end) = (selection.start(), selection.end());
            let end_line = if end.column == 0 {
                end.line.saturating_sub(1)
            } else {
                end.line
            };
            if selection.start().line < selection.end().line && end_line > start.line {
                collapse.push(FoldRange {
                    start: start.line,
                    end: end_line,
                    kind: None,
                    collapsed: true,
                    source: FoldSource::UserDefined,
                });
                caret = Some(Position::new(start.line, 0));
            }
        }
        let caret = caret?;
        collapse.sort_by_key(|range| range.start);
        let merged = FoldingRegions::sanitize_and_merge(
            self.regions.ranges(),
            &collapse,
            self.line_count,
            None,
        );
        self.regions = FoldingRegions::new(merged);
        self.invalidate_hidden();
        Some(caret)
    }

    /// 文档在视图中的末尾位置：最后一个未被折叠隐藏的行行尾。
    #[must_use]
    pub fn last_shown_position(&self, lines: &[String]) -> Position {
        let line = last_shown_line(lines.len(), &self.hidden_ranges());
        Position::new(line, lines.get(line).map_or(0, |line| line.chars().count()))
    }

    /// 每个区间的折叠控件状态（`decorations()`）。
    #[must_use]
    pub fn decorations(&self) -> Vec<FoldDecoration> {
        let mut last_hidden_line: Option<usize> = None;
        let mut result = Vec::with_capacity(self.regions.len());
        for range in self.regions.ranges() {
            let state = if last_hidden_line.is_some_and(|last| range.end <= last) {
                FoldDecoration::Hidden
            } else if range.collapsed {
                FoldDecoration::Collapsed
            } else {
                FoldDecoration::Expanded
            };
            result.push(state);
            if range.collapsed && last_hidden_line.is_none_or(|last| range.end > last) {
                last_hidden_line = Some(range.end);
            }
        }
        result
    }

    /// `adjustSelections`：落在隐藏行的选区终点移到折叠起始行行尾。
    pub fn adjust_selections(&self, lines: &[String], selections: &mut [Selection]) -> bool {
        let hidden = self.hidden_ranges();
        let mut changed = false;
        for selection in selections.iter_mut() {
            let (start, end) = (selection.start(), selection.end());
            let adjust = |position: Position| {
                hidden_range(&hidden, position.line).map(|range| {
                    let line = range.start.saturating_sub(1);
                    Position::new(line, lines.get(line).map_or(0, |line| line.chars().count()))
                })
            };
            let new_start = adjust(start).unwrap_or(start);
            let new_end = adjust(end).unwrap_or(end);
            if (new_start, new_end) != (start, end) {
                changed = true;
                *selection = if selection.anchor <= selection.head {
                    Selection {
                        anchor: new_start,
                        head: new_end,
                    }
                } else {
                    Selection {
                        anchor: new_end,
                        head: new_start,
                    }
                };
            }
        }
        changed
    }

    /// 编辑后移动各折叠区间（`accept_edit`，0 基行号）。
    pub fn accept_edit(
        &mut self,
        start: Position,
        end: Position,
        new_end: Position,
        start_line_len: usize,
    ) {
        if self.regions.is_empty() {
            return;
        }
        let line_end = |line: usize| {
            Position::new(
                line,
                if line == start.line {
                    start_line_len
                } else if line == end.line {
                    end.column
                } else {
                    0
                },
            )
        };
        let mut hidden_until: Option<usize> = None;
        let mut ranges = self.regions.ranges().to_vec();
        for range in &mut ranges {
            let is_hidden = hidden_until.is_some_and(|last| range.end <= last);
            if range.collapsed && hidden_until.is_none_or(|last| range.end > last) {
                hidden_until = Some(range.end);
            }
            let grows = !is_hidden && (range.collapsed || range.source != FoldSource::Provider);
            range.start = tracked(line_end(range.start), start, end, new_end, grows).line;
            range.end = tracked(line_end(range.end), start, end, new_end, !grows).line;
        }
        self.regions = FoldingRegions::new(ranges);
        self.invalidate_hidden();
    }
}

/// `toggleCollapseState(foldingModel, levels, lineNumbers)`。
pub fn toggle_collapse_state(model: &mut FoldingModel, levels: usize, lines: &[usize]) {
    let mut to_toggle = Vec::new();
    for &line in lines {
        let Some(region) = model.region_at_line(line) else {
            continue;
        };
        let collapse = !model.regions.is_collapsed(region);
        to_toggle.push(region);
        if levels > 1 {
            to_toggle.extend(model.regions_inside(Some(region), |range, level| {
                range.collapsed != collapse && level < levels
            }));
        }
    }
    model.toggle_collapse_state(to_toggle);
}

/// `setCollapseStateLevelsDown`：选区行所在区间及其内部最多 `levels` 层。
pub fn set_collapse_state_levels_down(
    model: &mut FoldingModel,
    collapse: bool,
    levels: usize,
    lines: Option<&[usize]>,
) {
    let mut to_toggle = Vec::new();
    match lines.filter(|lines| !lines.is_empty()) {
        Some(lines) => {
            for &line in lines {
                let Some(region) = model.region_at_line(line) else {
                    continue;
                };
                if model.regions.is_collapsed(region) != collapse {
                    to_toggle.push(region);
                }
                if levels > 1 {
                    to_toggle.extend(model.regions_inside(Some(region), |range, level| {
                        range.collapsed != collapse && level < levels
                    }));
                }
            }
        }
        None => to_toggle.extend(model.regions_inside(None, |range, level| {
            range.collapsed != collapse && level < levels
        })),
    }
    model.toggle_collapse_state(to_toggle);
}

/// `setCollapseStateLevelsUp`：选区行周围向外最多 `levels` 层。
pub fn set_collapse_state_levels_up(
    model: &mut FoldingModel,
    collapse: bool,
    levels: usize,
    lines: &[usize],
) {
    let mut to_toggle = Vec::new();
    for &line in lines {
        to_toggle.extend(model.all_regions_at_line(line, |range, level| {
            range.collapsed != collapse && level <= levels
        }));
    }
    model.toggle_collapse_state(to_toggle);
}

/// `setCollapseStateUp`：包含选区行的最内层区间。
pub fn set_collapse_state_up(model: &mut FoldingModel, collapse: bool, lines: &[usize]) {
    let mut to_toggle = Vec::new();
    for &line in lines {
        to_toggle.extend(
            model
                .all_regions_at_line(line, |range, _| range.collapsed != collapse)
                .first()
                .copied(),
        );
    }
    model.toggle_collapse_state(to_toggle);
}

/// `setCollapseStateAtLevel`。
pub fn set_collapse_state_at_level(
    model: &mut FoldingModel,
    fold_level: usize,
    collapse: bool,
    blocked_lines: &[usize],
) {
    let to_toggle = model.regions_inside(None, |range, level| {
        level == fold_level
            && range.collapsed != collapse
            && !blocked_lines
                .iter()
                .any(|&line| range.start <= line && line <= range.end)
    });
    model.toggle_collapse_state(to_toggle);
}

/// `setCollapseStateForRest`。
pub fn set_collapse_state_for_rest(
    model: &mut FoldingModel,
    collapse: bool,
    blocked_lines: &[usize],
) {
    let mut filtered: Vec<FoldRange> = Vec::new();
    for &line in blocked_lines {
        if let Some(&region) = model.all_regions_at_line(line, |_, _| true).first() {
            filtered.push(model.regions.get(region).clone());
        }
    }
    let to_toggle = model.regions_inside(None, |range, _| {
        range.collapsed != collapse
            && filtered
                .iter()
                .all(|blocked| !blocked.contained_by(range) && !range.contained_by(blocked))
    });
    model.toggle_collapse_state(to_toggle);
}

/// `setCollapseStateForType`。
pub fn set_collapse_state_for_type(model: &mut FoldingModel, kind: &str, collapse: bool) {
    let mut to_toggle = Vec::new();
    for (index, range) in model.regions.ranges().iter().enumerate().rev() {
        if range.collapsed != collapse && range.kind.as_deref() == Some(kind) {
            to_toggle.push(index);
        }
    }
    model.toggle_collapse_state(to_toggle);
}

/// `getParentFoldLine`。
#[must_use]
pub fn parent_fold_line(line: usize, model: &FoldingModel) -> Option<usize> {
    let region = model.regions.find_range(line)?;
    let start = model.regions.get(region).start;
    if line != start {
        return Some(start);
    }
    model
        .regions
        .parent(region)
        .map(|parent| model.regions.get(parent).start)
}

/// `getPreviousFoldLine`。
#[must_use]
pub fn previous_fold_line(line: usize, model: &FoldingModel) -> Option<usize> {
    let regions = &model.regions;
    match model
        .regions
        .find_range(line)
        .filter(|&region| regions.get(region).start == line)
    {
        Some(mut region) => {
            let expected_parent = regions.parent(region);
            while region > 0 {
                region -= 1;
                if let Some(parent) = expected_parent
                    && regions.get(region).start <= regions.get(parent).start
                {
                    return None;
                }
                if regions.parent(region) == expected_parent {
                    return Some(regions.get(region).start);
                }
            }
            None
        }
        None => regions
            .ranges()
            .iter()
            .rev()
            .map(|range| range.start)
            .find(|&start| start < line),
    }
}

/// `getNextFoldLine`。
#[must_use]
pub fn next_fold_line(line: usize, model: &FoldingModel) -> Option<usize> {
    let regions = &model.regions;
    match model
        .regions
        .find_range(line)
        .filter(|&region| regions.get(region).start == line)
    {
        Some(mut region) => {
            let expected_parent = regions.parent(region);
            let max_line = match expected_parent {
                Some(parent) => regions.get(parent).end,
                None => regions.get(regions.len().saturating_sub(1)).end,
            };
            while region + 1 < regions.len() {
                region += 1;
                if regions.get(region).start >= max_line {
                    return None;
                }
                if regions.parent(region) == expected_parent {
                    return Some(regions.get(region).start);
                }
            }
            None
        }
        None => regions
            .ranges()
            .iter()
            .map(|range| range.start)
            .find(|&start| start > line),
    }
}

/// 包含 0 基 `line` 的隐藏区间（`intervalTree` 查询）。
#[must_use]
pub fn hidden_range(hidden: &[Range<usize>], line: usize) -> Option<&Range<usize>> {
    let index = hidden
        .partition_point(|range| range.start <= line)
        .checked_sub(1)?;
    hidden.get(index).filter(|range| line < range.end)
}

/// 视图上 `line` 之后（`down`）或之前一行，跳过隐藏行；越过文档边界返回 `None`。
#[must_use]
pub fn shown_neighbour(
    line_count: usize,
    hidden: &[Range<usize>],
    line: usize,
    down: bool,
) -> Option<usize> {
    if down {
        let next = line + 1;
        let next = hidden_range(hidden, next).map_or(next, |range| range.end);
        return (next < line_count).then_some(next);
    }
    let previous = line.checked_sub(1)?;
    match hidden_range(hidden, previous) {
        Some(range) => range.start.checked_sub(1),
        None => Some(previous),
    }
}

/// 光标落在隐藏行时，移动到视图折叠处之前或之后的可见位置。
#[must_use]
pub fn shown_position(
    lines: &[String],
    hidden: &[Range<usize>],
    position: Position,
    forward: bool,
) -> Position {
    let Some(range) = hidden_range(hidden, position.line) else {
        return position;
    };
    if (forward || range.start == 0) && range.end < lines.len() {
        return Position::new(range.end, 0);
    }
    let line = range.start - 1;
    Position::new(line, lines[line].chars().count())
}

/// 文档最后一行可见行号。
#[must_use]
pub fn last_shown_line(line_count: usize, hidden: &[Range<usize>]) -> usize {
    let last = line_count.saturating_sub(1);
    hidden_range(hidden, last).map_or(last, |range| range.start.saturating_sub(1))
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

    #[test]
    fn memento_round_trip_restores_collapsed_regions() {
        let lines: Vec<String> = ["a", "b", "c", "d", "e"]
            .into_iter()
            .map(str::to_string)
            .collect();
        let mut model = FoldingModel::default();
        model.update(
            vec![FoldRange {
                collapsed: true,
                ..FoldRange::new(1, 3)
            }],
            5,
        );
        let memento = model.get_memento(&lines).expect("collapsed region saved");
        let mut restored = FoldingModel::default();
        restored.update(vec![FoldRange::new(1, 3)], 5);
        restored.apply_memento(&lines, &memento);
        assert!(restored.regions.is_collapsed(0));
        assert_eq!(restored.hidden_ranges().to_vec(), vec![2..4]);
    }

    #[test]
    fn collapse_commands_cover_levels_type_and_navigation() {
        let mut model = FoldingModel::default();
        model.update(
            vec![
                FoldRange {
                    kind: Some("region".to_string()),
                    ..FoldRange::new(0, 3)
                },
                FoldRange::new(1, 2),
                FoldRange::new(4, 5),
            ],
            6,
        );
        set_collapse_state_up(&mut model, true, &[1]);
        assert!(model.regions.is_collapsed(1));
        assert!(!model.regions.is_collapsed(0));
        set_collapse_state_levels_down(&mut model, true, usize::MAX, None);
        assert!(model.regions.is_collapsed(0));
        model.expand_all();
        set_collapse_state_for_type(&mut model, "region", true);
        assert!(model.regions.is_collapsed(0));
        assert!(!model.regions.is_collapsed(1));
        assert_eq!(parent_fold_line(1, &model), Some(0));
        assert_eq!(next_fold_line(0, &model), Some(4));
        assert_eq!(previous_fold_line(4, &model), Some(0));
        assert_eq!(model.decorations()[1], FoldDecoration::Hidden);
    }

    #[test]
    fn update_preserves_collapsed_state_and_accept_edit_moves_regions() {
        let mut model = FoldingModel::default();
        model.update(
            vec![FoldRange {
                collapsed: true,
                ..FoldRange::new(1, 3)
            }],
            5,
        );
        model.update(vec![FoldRange::new(1, 3), FoldRange::new(0, 4)], 5);
        assert!(model.regions.is_collapsed(0));
        model.accept_edit(
            Position::new(0, 0),
            Position::new(0, 0),
            Position::new(1, 0),
            1,
        );
        assert_eq!(model.regions.get(0).start, 2);
        assert_eq!(model.regions.get(0).end, 4);
    }

    #[test]
    fn click_fold_control_handles_icon_surrounding_and_recursive() {
        let mut model = FoldingModel::default();
        model.update(
            vec![
                FoldRange::new(0, 5),
                FoldRange::new(1, 3),
                FoldRange::new(6, 8),
            ],
            10,
        );
        assert!(!model.click_fold_control(4, true, false, false));
        assert!(!model.click_fold_control(1, false, false, false));
        assert!(model.click_fold_control(1, true, false, false));
        assert!(model.regions.is_collapsed(1));
        // Alt 外围：没有已折叠的同级区间时折叠全部同级区间（6..8），不动父区间。
        assert!(model.click_fold_control(1, true, true, false));
        assert!(!model.regions.is_collapsed(0));
        assert!(model.regions.is_collapsed(1));
        assert!(model.regions.is_collapsed(2));
        // Shift 递归：对已折叠的外层点击，展开内部同状态的区间与外层。
        model.set_collapsed(0, true);
        assert!(model.click_fold_control(0, true, false, true));
        assert!(!model.regions.is_collapsed(0));
        assert!(!model.regions.is_collapsed(1));
        assert!(model.regions.is_collapsed(2));
    }

    #[test]
    fn fold_selection_ranges_builds_collapsed_manual_region() {
        let mut model = FoldingModel::default();
        model.update(Vec::new(), 10);
        let selection = Selection {
            anchor: Position::new(0, 2),
            head: Position::new(2, 0),
        };
        assert_eq!(
            model.fold_selection_ranges(&[selection]),
            Some(Position::new(0, 0))
        );
        let range = model
            .regions
            .ranges()
            .iter()
            .find(|range| range.source == FoldSource::UserDefined)
            .expect("manual fold");
        assert_eq!((range.start, range.end, range.collapsed), (0, 1, true));
        assert!(model.regions.is_collapsed(0));
        let single = Selection::caret(Position::new(1, 0));
        assert_eq!(model.fold_selection_ranges(&[single]), None);
    }

    #[test]
    fn last_shown_position_is_the_end_of_the_last_visible_line() {
        let text = lines(&["one", "two", "three"]);
        let mut collapsed_tail = FoldingModel::default();
        collapsed_tail.update(
            vec![FoldRange {
                collapsed: true,
                ..FoldRange::new(0, 2)
            }],
            text.len(),
        );
        assert_eq!(
            collapsed_tail.last_shown_position(&text),
            Position::new(0, 3)
        );
        let mut open = FoldingModel::default();
        open.update(vec![FoldRange::new(0, 1)], text.len());
        assert_eq!(open.last_shown_position(&text), Position::new(2, 5));
    }

    #[test]
    fn hidden_ranges_cache_invalidates_on_fold_changes() {
        let mut model = FoldingModel::default();
        model.update(vec![FoldRange::new(0, 4), FoldRange::new(6, 9)], 12);
        let initial = model.hidden_ranges();
        assert!(initial.is_empty());
        assert!(Rc::ptr_eq(&initial, &model.hidden_ranges()));

        model.set_collapsed(0, true);
        let collapsed = model.hidden_ranges();
        assert!(!Rc::ptr_eq(&initial, &collapsed));
        assert_eq!(collapsed.to_vec(), vec![1..5]);
        assert!(Rc::ptr_eq(&collapsed, &model.hidden_ranges()));

        model.toggle_collapse_state(vec![1]);
        assert_eq!(model.hidden_ranges().to_vec(), vec![1..5, 7..10]);
        model.expand_all();
        assert!(model.hidden_ranges().is_empty());

        model.set_collapsed(0, true);
        model.update(vec![FoldRange::new(0, 4)], 12);
        assert_eq!(model.hidden_ranges().to_vec(), vec![1..5]);
        assert_eq!(model.view_line(5), 1);
        assert_eq!(model.model_line(1), 5);
    }
}
