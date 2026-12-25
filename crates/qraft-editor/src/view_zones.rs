//! 视图空白区（view zones）：在模型行之间插入固定高度的空白块。
//!
//! 移植自 rscode `editor/view_zones.rs`（Apache-2.0）的纯模型部分，高度计算
//! 与滚动偏移换算不依赖 GPUI。

use crate::Position;
use crate::folding::tracked;

/// 一个视图空白区。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewZone {
    pub id: u32,
    /// 空白区跟随的模型位置；`None` 表示第一行之上。
    pub anchor: Option<Position>,
    pub height: f32,
    /// 位于 anchor 行的上方而非下方。
    pub before: bool,
    /// 同位置排在默认序空白区之前。
    pub first: bool,
}

/// 文档的全部 view zones。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ViewZones {
    zones: Vec<ViewZone>,
    next_id: u32,
}

impl ViewZones {
    fn alloc(&mut self) -> u32 {
        self.next_id = self.next_id.wrapping_add(1).max(1);
        self.next_id
    }

    /// 在 `anchor` 行下方添加空白区；`None` 表示第一行上方。
    pub fn add(&mut self, anchor: Option<Position>, height: f32) -> u32 {
        let id = self.alloc();
        self.zones.push(ViewZone {
            id,
            anchor,
            height,
            before: false,
            first: false,
        });
        id
    }

    /// 在默认序空白区之前插入同位置的空白区（`ordinal: 0`）。
    pub fn add_first(&mut self, anchor: Option<Position>, height: f32) -> u32 {
        let id = self.alloc();
        let index = self
            .zones
            .iter()
            .position(|zone| !zone.first)
            .unwrap_or(self.zones.len());
        self.zones.insert(
            index,
            ViewZone {
                id,
                anchor,
                height,
                before: false,
                first: true,
            },
        );
        id
    }

    /// 在 `line` 行上方添加空白区。
    pub fn add_before(&mut self, line: usize, height: f32) -> u32 {
        let id = self.alloc();
        self.zones.push(ViewZone {
            id,
            anchor: Some(Position::new(line, 0)),
            height,
            before: true,
            first: false,
        });
        id
    }

    pub fn remove(&mut self, id: u32) {
        self.zones.retain(|zone| zone.id != id);
    }

    pub fn remove_many(&mut self, ids: impl IntoIterator<Item = u32>) {
        let ids: Vec<u32> = ids.into_iter().collect();
        self.zones.retain(|zone| !ids.contains(&zone.id));
    }

    #[must_use]
    pub fn zone(&self, id: u32) -> Option<&ViewZone> {
        self.zones.iter().find(|zone| zone.id == id)
    }

    #[must_use]
    pub fn zones(&self) -> &[ViewZone] {
        &self.zones
    }

    /// 每个空白区作为 `(其后/其上的行号, 高度)`；`after_line` 0 表示第一行之前。
    pub fn after_lines(&self) -> impl Iterator<Item = (usize, f32)> + '_ {
        self.zones.iter().map(|zone| {
            (
                zone.anchor
                    .map_or(0, |anchor| anchor.line + usize::from(!zone.before)),
                zone.height,
            )
        })
    }

    /// 可见空白区 `(视图行, 高度)`，按位置排序。
    #[must_use]
    pub fn shown_zones(&self) -> Vec<(usize, f32)> {
        let mut zones: Vec<(usize, f32)> = self.after_lines().collect();
        zones.sort_by_key(|zone| zone.0);
        zones
    }

    fn zones_before(&self, view_line: usize) -> f32 {
        self.shown_zones()
            .iter()
            .filter(|zone| zone.0 <= view_line)
            .map(|zone| zone.1)
            .sum()
    }

    /// 模型行 `line` 上方的所有空白区总高度。
    #[must_use]
    pub fn offset_before_line(&self, line: usize) -> f32 {
        self.zones_before(line)
    }

    /// 全部空白区总高度（用于滚动范围与滚动条）。
    #[must_use]
    pub fn total_height(&self) -> f32 {
        self.zones.iter().map(|zone| zone.height).sum()
    }

    /// 视图行 `view_line` 的顶部纵坐标（含其上方空白区）。
    #[must_use]
    pub fn line_top(&self, view_line: usize, line_height: f32) -> f32 {
        (view_line as f32).mul_add(line_height, self.zones_before(view_line))
    }

    /// 纵向偏移落在哪个视图行；落在空白区内时返回该空白区后方的行。
    #[must_use]
    pub fn view_line_at(&self, offset: f32, line_height: f32) -> usize {
        let offset = offset.max(0.0);
        let mut above = 0.0;
        for (position, height) in self.shown_zones() {
            let zone_top = (position as f32).mul_add(line_height, above);
            if offset < zone_top {
                break;
            }
            if offset < zone_top + height {
                return position;
            }
            above += height;
        }
        ((offset - above) / line_height.max(1.0)).floor().max(0.0) as usize
    }

    /// `lines` 范围内的空白区 `(视图行, 高度, id)`，用于只渲染可视区域的空白。
    #[must_use]
    pub fn zones_between(&self, lines: std::ops::Range<usize>) -> Vec<(usize, f32, u32)> {
        let mut zones: Vec<(usize, f32, u32)> = self
            .zones
            .iter()
            .map(|zone| {
                (
                    zone.anchor
                        .map_or(0, |anchor| anchor.line + usize::from(!zone.before)),
                    zone.height,
                    zone.id,
                )
            })
            .collect();
        zones.sort_by_key(|zone| zone.0);
        zones
            .into_iter()
            .filter(|zone| {
                (zone.0 > lines.start || zone.0 == lines.start && lines.start == 0)
                    && zone.0 < lines.end
            })
            .collect()
    }

    /// 空白区锚点随编辑移动（`NeverGrowsWhenTypingAtEdges`）。
    pub fn track_edit(&mut self, start: Position, end: Position, new_end: Position) {
        for zone in &mut self.zones {
            zone.anchor = zone
                .anchor
                .map(|anchor| tracked(anchor, start, end, new_end, false));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINE_HEIGHT: f32 = 20.0;

    #[test]
    fn zone_pushes_lines_below_it_down() {
        let mut zones = ViewZones::default();
        let id = zones.add(Some(Position::new(1, 0)), 50.);
        assert_eq!(zones.line_top(1, LINE_HEIGHT), 20.0);
        assert_eq!(zones.line_top(2, LINE_HEIGHT), 90.0);
        assert_eq!(zones.view_line_at(50.0, LINE_HEIGHT), 2);
        assert_eq!(zones.view_line_at(111.0, LINE_HEIGHT), 3);
        assert_eq!(zones.view_line_at(21.0, LINE_HEIGHT), 1);
        assert_eq!(zones.zones_between(0..4), vec![(2, 50., id)]);
        assert_eq!(zones.zones_between(2..4), Vec::<(usize, f32, u32)>::new());
    }

    #[test]
    fn zone_above_first_line_comes_before_it() {
        let mut zones = ViewZones::default();
        let id = zones.add(None, 50.);
        assert_eq!(zones.line_top(0, LINE_HEIGHT), 50.0);
        assert_eq!(zones.view_line_at(10.0, LINE_HEIGHT), 0);
        assert_eq!(zones.zones_between(0..2), vec![(0, 50., id)]);
        assert_eq!(zones.zones_between(1..2), Vec::<(usize, f32, u32)>::new());
    }

    #[test]
    fn zones_before_lines_and_between_many() {
        let mut zones = ViewZones::default();
        let id = zones.add_before(0, 20.);
        assert_eq!(zones.line_top(0, LINE_HEIGHT), 20.0);
        let below = zones.add_before(1, 10.);
        assert_eq!(zones.line_top(1, LINE_HEIGHT), 50.0);
        assert_eq!(
            zones.zones_between(0..2),
            vec![(0, 20., id), (1, 10., below)]
        );

        let mut zones = ViewZones::default();
        let ids: Vec<u32> = [(3, 7.), (1, 50.), (1, 5.), (4, 9.)]
            .into_iter()
            .map(|(line, height)| zones.add(Some(Position::new(line, 0)), height))
            .collect();
        zones.add(None, 20.);
        zones.remove_many(ids.into_iter().take(3));
        assert_eq!(
            zones
                .zones()
                .iter()
                .map(|zone| zone.height)
                .collect::<Vec<_>>(),
            [9., 20.]
        );
    }

    #[test]
    fn zone_follows_line_through_edits() {
        let mut zones = ViewZones::default();
        let id = zones.add(Some(Position::new(1, 0)), 50.);
        zones.track_edit(
            Position::new(0, 0),
            Position::new(0, 0),
            Position::new(2, 0),
        );
        assert_eq!(zones.zone(id).unwrap().anchor, Some(Position::new(3, 0)));
        zones.remove(id);
        assert!(zones.zone(id).is_none());
    }
}
