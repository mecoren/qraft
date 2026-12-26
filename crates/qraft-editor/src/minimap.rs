//! Minimap 布局、采样与视口换算。
//!
//! 基础采样（`sample_lines` / `viewport_window`）供 GPUI 简化 minimap 使用；
//! 布局与滑块部分移植自 rscode `editor/minimap.rs`（Apache-2.0，VS Code
//! `editorOptions.ts _computeMinimapLayout` 与 minimap.ts `MinimapLayout`）。

/// editorOptions.ts `MINIMAP_GUTTER_WIDTH`，CSS 像素。
pub const MINIMAP_GUTTER_WIDTH: f64 = 8.;

/// `editor.minimap.size`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinimapSize {
    Proportional,
    Fill,
    Fit,
}

/// `editor.minimap.side`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MinimapSide {
    Left,
    Right,
}

/// 布局读取的 `editor.minimap.*` 配置及默认值。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinimapOptions {
    pub size: MinimapSize,
    pub side: MinimapSide,
    pub render_characters: bool,
    pub max_column: f64,
    pub scale: f64,
}

impl Default for MinimapOptions {
    fn default() -> Self {
        Self {
            size: MinimapSize::Proportional,
            side: MinimapSide::Right,
            render_characters: true,
            max_column: 120.0,
            scale: 1.0,
        }
    }
}

/// `_computeMinimapLayout` 的输入；尺寸单位与 rscode 一致（CSS 像素）。
pub struct MinimapLayoutInput {
    pub outer_width: f64,
    pub outer_height: f64,
    pub line_height: f64,
    pub typical_halfwidth_character_width: f64,
    pub pixel_ratio: f64,
    pub scroll_beyond_last_line: bool,
    pub padding_top: f64,
    pub padding_bottom: f64,
    pub vertical_scrollbar_width: f64,
    pub view_line_count: usize,
    /// 行号槽右侧剩余的编辑器宽度。
    pub remaining_width: f64,
    pub options: MinimapOptions,
}

/// 启用 minimap 时的布局信息（`EditorMinimapLayoutInfo`）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinimapLayoutInfo {
    pub render_characters: bool,
    pub left: f64,
    pub width: f64,
    pub height_is_editor_height: bool,
    pub is_sampling: bool,
    pub scale: usize,
    pub line_height: f64,
    pub canvas_inner_width: f64,
    pub canvas_inner_height: f64,
    pub canvas_outer_width: f64,
    pub canvas_outer_height: f64,
}

impl MinimapLayoutInfo {
    /// minimap 在左侧（`left == 0`）时，行号槽/装饰/正文整体右移其宽度。
    #[must_use]
    pub fn margin_shift(&self) -> f64 {
        if self.left == 0.0 { self.width } else { 0.0 }
    }
}

/// `MinimapSamplingState`：`fill` / `fit` 且视图行数超过画布行时，每个 minimap 行
/// 采样一条 view line（1 基）。
#[derive(Clone, Debug, PartialEq)]
pub struct MinimapSampling {
    ratio: f64,
    /// 每个 minimap 行对应的 1 基 view line。
    pub lines: Vec<usize>,
}

impl MinimapSampling {
    /// `MinimapSamplingState.compute`：旧状态中仍落在对应 view line 区间的采样点保留。
    #[must_use]
    pub fn compute(view_line_count: usize, minimap_line_count: usize, old: Option<&Self>) -> Self {
        let ratio = view_line_count as f64 / minimap_line_count.max(1) as f64;
        let half_ratio = ratio / 2.0;
        let Some(old) = old.filter(|old| !old.lines.is_empty()) else {
            let mut lines = vec![1];
            if minimap_line_count > 1 {
                lines = (0..minimap_line_count - 1)
                    .map(|i| (i as f64).mul_add(ratio, half_ratio).round() as usize)
                    .collect();
                lines.push(view_line_count);
            }
            return Self { ratio, lines };
        };
        let mut lines = Vec::with_capacity(minimap_line_count);
        let (mut old_index, mut min_view_line) = (0, 1);
        for i in 0..minimap_line_count {
            let from = min_view_line.max((i as f64 * ratio).round() as usize);
            let to = from.max(((i + 1) as f64 * ratio).round() as usize);
            while old_index < old.lines.len() && old.lines[old_index] < from {
                old_index += 1;
            }
            let selected = if old_index < old.lines.len() && old.lines[old_index] <= to {
                old_index += 1;
                old.lines[old_index - 1]
            } else if i == 0 {
                1
            } else if i + 1 == minimap_line_count {
                view_line_count
            } else {
                (i as f64).mul_add(ratio, half_ratio).round() as usize
            };
            lines.push(selected);
            min_view_line = selected;
        }
        Self { ratio, lines }
    }

    /// `MinimapSamplingState.onLinesDeleted`：`from..=to` 内的采样点移到前一行，之后的整体上移。
    pub fn on_lines_deleted(&mut self, from: usize, to: usize) {
        for line in self.lines.iter_mut().rev() {
            if *line < from {
                break;
            }
            *line = if *line <= to {
                1.max(from - 1)
            } else {
                *line - (to - from + 1)
            };
        }
    }

    /// `MinimapSamplingState.onLinesInserted`：`from` 之后的采样点整体下移。
    pub fn on_lines_inserted(&mut self, from: usize, to: usize) {
        for line in self.lines.iter_mut().rev() {
            if *line < from {
                break;
            }
            *line += to - from + 1;
        }
    }

    /// `modelLineToMinimapLine`，均为 1 基。
    #[must_use]
    pub fn minimap_line(&self, view_line: usize) -> usize {
        ((view_line as f64 / self.ratio).round() as usize)
            .max(1)
            .min(self.lines.len())
    }

    /// `decorationLineRangeToMinimapLineRange`：跨多个 view line 的范围至少覆盖两个 minimap 行。
    #[must_use]
    pub fn decoration_lines(&self, start: usize, end: usize) -> (usize, usize) {
        let (mut minimap_start, mut minimap_end) =
            (self.minimap_line(start), self.minimap_line(end));
        if start != end && minimap_start == minimap_end {
            if minimap_end == self.lines.len() {
                if minimap_start > 1 {
                    minimap_start -= 1;
                }
            } else {
                minimap_end += 1;
            }
        }
        (minimap_start, minimap_end)
    }
}

/// `_computeMinimapScale`：像素比 ≥ 2 时倍率直接翻倍，避免在 2 附近跳变。
fn minimap_scale(configured: f64, pixel_ratio: f64) -> f64 {
    if pixel_ratio >= 2.0 {
        return (configured * 2.0).round();
    }
    configured.max(configured.mul_add(pixel_ratio, 0.125).floor())
}

/// `computeContainedMinimapLineCount` 的结果。
pub struct ContainedLineCount {
    typical_viewport_line_count: f64,
    extra_lines_before: f64,
    extra_lines_beyond: f64,
    desired_ratio: f64,
    pub minimap_line_count: f64,
}

/// `computeContainedMinimapLineCount`：计入上下留白与滚过末行的行数后，画布高度能容纳多少 minimap 行。
#[must_use]
pub fn contained_minimap_line_count(input: &MinimapLayoutInput) -> ContainedLineCount {
    let view_line_count = input.view_line_count as f64;
    let typical_viewport_line_count = input.outer_height / input.line_height;
    let extra_lines_before = (input.padding_top / input.line_height).floor();
    let mut extra_lines_beyond = (input.padding_bottom / input.line_height).floor();
    if input.scroll_beyond_last_line {
        extra_lines_beyond = extra_lines_beyond.max(typical_viewport_line_count - 1.0);
    }
    let desired_ratio = (extra_lines_before + view_line_count + extra_lines_beyond)
        / (input.pixel_ratio * input.outer_height);
    let minimap_line_count = (view_line_count / desired_ratio).floor();
    ContainedLineCount {
        typical_viewport_line_count,
        extra_lines_before,
        extra_lines_beyond,
        desired_ratio,
        minimap_line_count,
    }
}

/// `_computeMinimapLayout`（不折行版本）。
#[must_use]
pub fn compute_minimap_layout(input: &MinimapLayoutInput) -> MinimapLayoutInfo {
    let options = input.options;
    let pixel_ratio = input.pixel_ratio;
    let mut scale = minimap_scale(options.scale, pixel_ratio);
    let base_char_height = if options.render_characters { 2.0 } else { 3.0 };
    let mut canvas_inner_height = (pixel_ratio * input.outer_height).floor();
    let canvas_outer_height = canvas_inner_height / pixel_ratio;
    let mut height_is_editor_height = false;
    let mut is_sampling = false;
    let mut line_height = base_char_height * scale;
    let mut char_width = scale / pixel_ratio;
    let mut width_multiplier: f64 = 1.0;
    if options.size != MinimapSize::Proportional {
        let ContainedLineCount {
            typical_viewport_line_count,
            extra_lines_before,
            extra_lines_beyond,
            desired_ratio,
            minimap_line_count,
        } = contained_minimap_line_count(input);
        let view_line_count = input.view_line_count as f64;
        if view_line_count / minimap_line_count > 1.0 {
            height_is_editor_height = true;
            is_sampling = true;
            scale = 1.0;
            line_height = 1.0;
            char_width = scale / pixel_ratio;
        } else {
            let max_scale = scale + 1.0;
            let fit_becomes_fill = options.size == MinimapSize::Fit
                && ((extra_lines_before + view_line_count + extra_lines_beyond) * line_height)
                    .ceil()
                    > canvas_inner_height;
            if options.size == MinimapSize::Fill || fit_becomes_fill {
                height_is_editor_height = true;
                let configured_scale = scale;
                line_height =
                    (input.line_height * pixel_ratio).min((1.0 / desired_ratio).floor().max(1.0));
                scale = max_scale.min((line_height / base_char_height).floor().max(1.0));
                if scale > configured_scale {
                    width_multiplier = 2f64.min(scale / configured_scale);
                }
                char_width = scale / pixel_ratio / width_multiplier;
                canvas_inner_height = (typical_viewport_line_count
                    .max(extra_lines_before + view_line_count + extra_lines_beyond)
                    * line_height)
                    .ceil();
            }
        }
    }
    let max_width = (options.max_column * char_width).floor();
    let fitting_width = (((input.remaining_width - input.vertical_scrollbar_width - 2.0)
        * char_width)
        / (input.typical_halfwidth_character_width + char_width))
        .floor();
    let width = max_width.min(fitting_width.max(0.0) + MINIMAP_GUTTER_WIDTH);
    let canvas_inner_width = (pixel_ratio * width).floor();
    let canvas_outer_width = canvas_inner_width / pixel_ratio;
    let left = match options.side {
        MinimapSide::Left => 0.0,
        MinimapSide::Right => input.outer_width - width - input.vertical_scrollbar_width,
    };
    MinimapLayoutInfo {
        render_characters: options.render_characters,
        left,
        width,
        height_is_editor_height,
        is_sampling,
        scale: scale as usize,
        line_height,
        canvas_inner_width: (canvas_inner_width * width_multiplier).floor(),
        canvas_inner_height,
        canvas_outer_width,
        canvas_outer_height,
    }
}

/// `MinimapLayout.create` 读取的选项。
pub struct SliderOptions {
    pub pixel_ratio: f64,
    pub minimap_line_height: f64,
    pub canvas_inner_height: f64,
    pub line_height: f64,
    pub height_is_editor_height: bool,
    pub minimap_height: f64,
    pub padding_top: f64,
    pub padding_bottom: f64,
    pub scroll_beyond_last_line: bool,
}

/// minimap.ts `MinimapLayout`：给定滚动位置下绘制范围与滑块位置（行号为 1 基）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MinimapLayout {
    pub scroll_top: f64,
    pub scroll_height: f64,
    pub slider_needed: bool,
    computed_slider_ratio: f64,
    pub slider_top: f64,
    pub slider_height: f64,
    pub top_padding_line_count: usize,
    pub start_line_number: usize,
    pub end_line_number: usize,
}

impl MinimapLayout {
    /// 拖动滑块 `delta` 像素后的目标滚动位置。
    #[must_use]
    pub fn desired_scroll_top_from_delta(&self, delta: f64) -> f64 {
        (self.scroll_top + delta / self.computed_slider_ratio).round()
    }

    /// 与视口行范围求交。
    #[must_use]
    pub fn intersect_with_viewport(
        &self,
        start_line_number: usize,
        end_line_number: usize,
    ) -> Option<(usize, usize)> {
        let start = self.start_line_number.max(start_line_number);
        let end = self.end_line_number.min(end_line_number);
        (start <= end).then_some((start, end))
    }

    /// 行号在 minimap 画布中的 y 偏移。
    #[must_use]
    pub fn y_for_line_number(&self, line_number: usize, minimap_line_height: f64) -> f64 {
        (line_number as f64 - self.start_line_number as f64 + self.top_padding_line_count as f64)
            * minimap_line_height
    }

    /// minimap.ts `MinimapLayout.create`。
    #[must_use]
    pub fn create(
        options: &SliderOptions,
        viewport_start_line_number: usize,
        viewport_height: f64,
        line_count: usize,
        real_line_count: usize,
        scroll_top: f64,
        scroll_height: f64,
        previous: Option<&Self>,
    ) -> Self {
        let pixel_ratio = options.pixel_ratio;
        let minimap_line_height = options.minimap_line_height;
        let minimap_lines_fitting = (options.canvas_inner_height / minimap_line_height).floor();
        let line_height = options.line_height;
        let lines = line_count as f64;
        if options.height_is_editor_height {
            let mut logical_scroll_height = (real_line_count as f64)
                .mul_add(line_height, options.padding_top + options.padding_bottom);
            if options.scroll_beyond_last_line {
                logical_scroll_height +=
                    (viewport_height - line_height - options.padding_bottom).max(0.0);
            }
            let slider_height = (viewport_height * viewport_height / logical_scroll_height)
                .floor()
                .max(1.0);
            let max_slider_top = (options.minimap_height - slider_height).max(0.0);
            let computed_slider_ratio = max_slider_top / (scroll_height - viewport_height);
            let top_padding_line_count = (options.padding_top / line_height).floor() as usize;
            return Self {
                scroll_top,
                scroll_height,
                slider_needed: max_slider_top > 0.0,
                computed_slider_ratio,
                slider_top: scroll_top * computed_slider_ratio,
                slider_height,
                top_padding_line_count,
                start_line_number: 1,
                end_line_number: line_count.min(minimap_lines_fitting as usize),
            };
        }
        let expected_viewport_line_count = viewport_height / line_height;
        let slider_height =
            (expected_viewport_line_count * minimap_line_height / pixel_ratio).floor();
        let extra_lines_at_the_top = (options.padding_top / line_height).floor();
        let mut extra_lines_at_the_bottom = (options.padding_bottom / line_height).floor();
        if options.scroll_beyond_last_line {
            extra_lines_at_the_bottom =
                extra_lines_at_the_bottom.max(expected_viewport_line_count - 1.0);
        }
        let mut max_slider_top = if extra_lines_at_the_bottom > 0.0 {
            (extra_lines_at_the_top + lines + extra_lines_at_the_bottom
                - expected_viewport_line_count
                - 1.0)
                * minimap_line_height
                / pixel_ratio
        } else {
            ((extra_lines_at_the_top + lines) * minimap_line_height / pixel_ratio - slider_height)
                .max(0.0)
        };
        max_slider_top = max_slider_top.min(options.minimap_height - slider_height);
        let computed_slider_ratio = max_slider_top / (scroll_height - viewport_height);
        let slider_top = scroll_top * computed_slider_ratio;
        if minimap_lines_fitting >= extra_lines_at_the_top + lines + extra_lines_at_the_bottom {
            return Self {
                scroll_top,
                scroll_height,
                slider_needed: max_slider_top > 0.0,
                computed_slider_ratio,
                slider_top,
                slider_height,
                top_padding_line_count: extra_lines_at_the_top as usize,
                start_line_number: 1,
                end_line_number: line_count,
            };
        }
        let considering_start_line_number = if viewport_start_line_number > 1 {
            viewport_start_line_number as f64 + extra_lines_at_the_top
        } else {
            (scroll_top / line_height).max(1.0)
        };
        let mut start_line_number = (considering_start_line_number
            - slider_top * pixel_ratio / minimap_line_height)
            .floor()
            .max(1.0);
        let top_padding_line_count;
        if start_line_number < extra_lines_at_the_top {
            top_padding_line_count = extra_lines_at_the_top - start_line_number + 1.0;
            start_line_number = 1.0;
        } else {
            top_padding_line_count = 0.0;
            start_line_number = (start_line_number - extra_lines_at_the_top).max(1.0);
        }
        let mut top_padding_line_count = top_padding_line_count;
        if let Some(previous) =
            previous.filter(|previous| previous.scroll_height.to_bits() == scroll_height.to_bits())
        {
            if previous.scroll_top > scroll_top {
                start_line_number = start_line_number.min(previous.start_line_number as f64);
                top_padding_line_count =
                    top_padding_line_count.max(previous.top_padding_line_count as f64);
            }
            if previous.scroll_top < scroll_top {
                start_line_number = start_line_number.max(previous.start_line_number as f64);
                top_padding_line_count =
                    top_padding_line_count.min(previous.top_padding_line_count as f64);
            }
        }
        let end_line_number =
            lines.min(start_line_number - top_padding_line_count + minimap_lines_fitting - 1.0);
        let viewport_start_top =
            (viewport_start_line_number as f64 - 1.0).mul_add(line_height, options.padding_top);
        let partial_line =
            (scroll_top - viewport_start_top).max(0.0).min(line_height) / line_height;
        let slider_top_aligned = if scroll_top >= options.padding_top {
            (viewport_start_line_number as f64 - start_line_number
                + top_padding_line_count
                + partial_line)
                * minimap_line_height
                / pixel_ratio
        } else {
            (scroll_top / options.padding_top)
                * (top_padding_line_count + partial_line)
                * minimap_line_height
                / pixel_ratio
        };
        Self {
            scroll_top,
            scroll_height,
            slider_needed: true,
            computed_slider_ratio,
            slider_top: slider_top_aligned,
            slider_height,
            top_padding_line_count: top_padding_line_count as usize,
            start_line_number: start_line_number as usize,
            end_line_number: end_line_number as usize,
        }
    }
}

// ============================================================
// 简化采样（GPUI minimap 当前使用）
// ============================================================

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

/// minimap 字形图集的字符基准宽度（3×5 点阵，可缩放）。
pub const BASE_CHAR_WIDTH: usize = 3;
/// minimap 字形图集的字符基准高度。
pub const BASE_CHAR_HEIGHT: usize = 5;

/// RGBA 像素缓冲（rscode `MinimapImage`）。
pub struct MinimapImage {
    pub width: usize,
    pub height: usize,
    pub data: Vec<u8>,
}

impl MinimapImage {
    /// 以背景色填充的新画布。
    #[must_use]
    pub fn new(width: usize, height: usize, background: [u8; 4]) -> Self {
        Self {
            width,
            height,
            data: background.repeat(width.saturating_mul(height)),
        }
    }

    /// 读取某像素；越界返回 `None`。
    #[must_use]
    pub fn pixel(&self, x: usize, y: usize) -> Option<[u8; 4]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let offset = (y * self.width + x) * 4;
        self.data
            .get(offset..offset + 4)
            .and_then(|bytes| bytes.try_into().ok())
    }
}

fn clamped(value: f64) -> u8 {
    value.clamp(0.0, 255.0).round() as u8
}

/// 可打印 ASCII 的 3×5 点阵行（bit2..bit0 从左到右）；小写复用大写轮廓。
fn glyph_rows(code: u32) -> [u8; 5] {
    let code = char::from_u32(code).map_or(' ', |ch| ch.to_ascii_uppercase());
    match code {
        'A' => [0b010, 0b101, 0b111, 0b101, 0b101],
        'B' => [0b110, 0b101, 0b110, 0b101, 0b110],
        'C' => [0b011, 0b100, 0b100, 0b100, 0b011],
        'D' => [0b110, 0b101, 0b101, 0b101, 0b110],
        'E' => [0b111, 0b100, 0b110, 0b100, 0b111],
        'F' => [0b111, 0b100, 0b110, 0b100, 0b100],
        'G' => [0b011, 0b100, 0b101, 0b101, 0b011],
        'H' => [0b101, 0b101, 0b111, 0b101, 0b101],
        'I' => [0b111, 0b010, 0b010, 0b010, 0b111],
        'J' => [0b001, 0b001, 0b001, 0b101, 0b010],
        'K' => [0b101, 0b101, 0b110, 0b101, 0b101],
        'L' => [0b100, 0b100, 0b100, 0b100, 0b111],
        'M' => [0b101, 0b111, 0b111, 0b101, 0b101],
        'N' => [0b111, 0b101, 0b101, 0b101, 0b101],
        'O' => [0b010, 0b101, 0b101, 0b101, 0b010],
        'P' => [0b110, 0b101, 0b110, 0b100, 0b100],
        'Q' => [0b010, 0b101, 0b101, 0b111, 0b011],
        'R' => [0b110, 0b101, 0b110, 0b101, 0b101],
        'S' => [0b011, 0b100, 0b010, 0b001, 0b110],
        'T' => [0b111, 0b010, 0b010, 0b010, 0b010],
        'U' => [0b101, 0b101, 0b101, 0b101, 0b111],
        'V' => [0b101, 0b101, 0b101, 0b101, 0b010],
        'W' => [0b101, 0b101, 0b111, 0b111, 0b101],
        'X' => [0b101, 0b101, 0b010, 0b101, 0b101],
        'Y' => [0b101, 0b101, 0b010, 0b010, 0b010],
        'Z' => [0b111, 0b001, 0b010, 0b100, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b110, 0b001, 0b010, 0b100, 0b111],
        '3' => [0b110, 0b001, 0b010, 0b001, 0b110],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b110, 0b001, 0b110],
        '6' => [0b011, 0b100, 0b110, 0b101, 0b010],
        '7' => [0b111, 0b001, 0b010, 0b010, 0b010],
        '8' => [0b010, 0b101, 0b010, 0b101, 0b010],
        '9' => [0b010, 0b101, 0b011, 0b001, 0b110],
        ' ' => [0, 0, 0, 0, 0],
        '.' => [0, 0, 0, 0, 0b010],
        ',' => [0, 0, 0, 0b010, 0b100],
        ':' => [0, 0b010, 0, 0b010, 0],
        ';' => [0, 0b010, 0, 0b010, 0b100],
        '!' => [0b010, 0b010, 0b010, 0, 0b010],
        '?' => [0b110, 0b001, 0b010, 0, 0b010],
        '-' => [0, 0, 0b111, 0, 0],
        '_' | '|' => [0, 0, 0, 0, 0b111],
        '(' => [0b001, 0b010, 0b010, 0b010, 0b001],
        ')' => [0b100, 0b010, 0b010, 0b010, 0b100],
        '[' => [0b011, 0b010, 0b010, 0b010, 0b011],
        ']' => [0b110, 0b010, 0b010, 0b010, 0b110],
        '{' => [0b001, 0b010, 0b110, 0b010, 0b001],
        '}' => [0b100, 0b010, 0b011, 0b010, 0b100],
        '/' => [0b001, 0b001, 0b010, 0b100, 0b100],
        '\\' => [0b100, 0b100, 0b010, 0b001, 0b001],
        '\'' | '`' => [0b010, 0b010, 0, 0, 0],
        '"' => [0b101, 0b101, 0, 0, 0],
        '<' => [0b001, 0b010, 0b100, 0b010, 0b001],
        '>' => [0b100, 0b010, 0b001, 0b010, 0b100],
        '=' => [0, 0b111, 0, 0b111, 0],
        '+' => [0, 0b010, 0b111, 0b010, 0],
        '*' => [0b101, 0b010, 0b101, 0, 0],
        '#' => [0b101, 0b111, 0b101, 0b111, 0b101],
        '$' => [0b011, 0b110, 0b011, 0b110, 0b010],
        '%' => [0b101, 0b001, 0b010, 0b100, 0b101],
        '&' => [0b010, 0b101, 0b010, 0b101, 0b011],
        '@' => [0b111, 0b101, 0b111, 0b100, 0b011],
        '^' => [0b010, 0b101, 0, 0, 0],
        '~' => [0, 0, 0b101, 0b010, 0],
        _ => [0b111, 0b101, 0b101, 0b101, 0b111],
    }
}

/// minimap 字符渲染器：3×5 点阵的预生成 alpha 掩码，按 `scale` 放大（rscode
/// `CharRenderer` / `minimapCharRenderer.ts` 的可移植替代实现）。
pub struct CharRenderer {
    width: usize,
    height: usize,
    glyphs: Vec<u8>,
}

impl CharRenderer {
    /// 创建指定缩放倍率的字符图集（1 倍为 3×5 像素）。
    #[must_use]
    pub fn create(scale: usize) -> Self {
        let scale = scale.max(1);
        let width = BASE_CHAR_WIDTH * scale;
        let height = BASE_CHAR_HEIGHT * scale;
        let count = (0x7e - 0x20 + 1) as usize;
        let mut glyphs = vec![0u8; count * width * height];
        for code in 0x20..=0x7e {
            let index = (code - 0x20) as usize;
            let rows = glyph_rows(code);
            for (row, bits) in rows.iter().enumerate() {
                for col in 0..BASE_CHAR_WIDTH {
                    if bits & (1 << (BASE_CHAR_WIDTH - 1 - col)) == 0 {
                        continue;
                    }
                    for sy in 0..scale {
                        for sx in 0..scale {
                            let x = col * scale + sx;
                            let y = row * scale + sy;
                            glyphs[index * width * height + y * width + x] = 255;
                        }
                    }
                }
            }
        }
        Self {
            width,
            height,
            glyphs,
        }
    }

    /// 字符单元宽度（像素）。
    #[must_use]
    pub const fn char_width(&self) -> usize {
        self.width
    }

    /// 字符单元高度（像素）。
    #[must_use]
    pub const fn char_height(&self) -> usize {
        self.height
    }

    fn glyph(&self, code: u32) -> &[u8] {
        let index = if (0x20..=0x7e).contains(&code) {
            (code - 0x20) as usize
        } else {
            (u8::try_from(code % 95).unwrap_or(0)) as usize
        };
        let offset = index * self.width * self.height;
        &self.glyphs[offset..offset + self.width * self.height]
    }

    /// 把一个字符渲染到目标画布；越界静默裁掉。
    #[allow(clippy::too_many_arguments)]
    pub fn render_char(
        &self,
        target: &mut MinimapImage,
        dx: usize,
        dy: usize,
        code: u32,
        color: [u8; 3],
        foreground_alpha: u8,
        background: [u8; 3],
        background_alpha: u8,
        _font_scale: usize,
        use_lighter_font: bool,
        force_1px_height: bool,
    ) {
        let render_height = if force_1px_height { 1 } else { self.height };
        let glyph = self.glyph(code);
        let foreground_scale = if use_lighter_font { 0.82 } else { 1.0 };
        let dest_alpha = foreground_alpha.max(background_alpha);
        for y in 0..render_height {
            if dy + y >= target.height {
                break;
            }
            for x in 0..self.width {
                if dx + x >= target.width {
                    break;
                }
                let mask = f64::from(glyph[y * self.width + x]) / 255.0
                    * f64::from(foreground_alpha)
                    / 255.0
                    * foreground_scale;
                let offset = ((dy + y) * target.width + dx + x) * 4;
                for channel in 0..3 {
                    target.data[offset + channel] = clamped(
                        f64::from(color[channel])
                            .mul_add(mask, f64::from(background[channel]) * (1.0 - mask)),
                    );
                }
                target.data[offset + 3] = dest_alpha;
            }
        }
    }

    /// `renderCharacters=false`：以半透明实心块代替字形。
    #[allow(clippy::too_many_arguments)]
    pub fn block_render_char(
        &self,
        target: &mut MinimapImage,
        dx: usize,
        dy: usize,
        color: [u8; 3],
        foreground_alpha: u8,
        background: [u8; 3],
        background_alpha: u8,
        force_1px_height: bool,
    ) {
        let render_height = if force_1px_height { 1 } else { self.height };
        let blend = 0.5 * (f64::from(foreground_alpha) / 255.0);
        let pixel: [u8; 3] = std::array::from_fn(|channel| {
            clamped(
                f64::from(color[channel])
                    .mul_add(blend, f64::from(background[channel]) * (1.0 - blend)),
            )
        });
        let dest_alpha = foreground_alpha.max(background_alpha);
        for y in 0..render_height {
            if dy + y >= target.height {
                break;
            }
            for x in 0..self.width {
                if dx + x >= target.width {
                    break;
                }
                let offset = ((dy + y) * target.width + dx + x) * 4;
                target.data[offset..offset + 3].copy_from_slice(&pixel);
                target.data[offset + 3] = dest_alpha;
            }
        }
    }
}

/// 单行 minimap 渲染参数（rscode `LineStyle`）。
pub struct LineStyle<'a> {
    pub renderer: &'a CharRenderer,
    pub render_characters: bool,
    pub background: [u8; 3],
    pub background_alpha: u8,
    pub foreground_alpha: u8,
    pub use_lighter_font: bool,
    pub font_scale: usize,
    pub char_width: usize,
    pub minimap_line_height: f64,
    pub tab_size: usize,
}

/// 把一行文本按语法颜色 run 渲染到 minimap 画布（rscode `render_line`）。
#[allow(clippy::too_many_arguments)]
pub fn render_line(
    target: &mut MinimapImage,
    style: &LineStyle<'_>,
    dy: usize,
    text: &str,
    colors: &[(usize, [u8; 3])],
) {
    let char_width = style.char_width.max(1);
    let max_dx = target.width.saturating_sub(char_width);
    let force_1px_height = (style.minimap_line_height - 1.0).abs() < f64::EPSILON;
    let mut dx = MINIMAP_GUTTER_WIDTH as usize;
    let mut run = 0usize;
    let mut column = 0usize;
    let mut tabs_char_delta = 0usize;
    for (offset, ch) in text.char_indices() {
        while run + 1 < colors.len() && colors[run].0 <= offset {
            run += 1;
        }
        let Some(&(_, color)) = colors.get(run) else {
            return;
        };
        let mut utf16 = [0u16; 2];
        for unit in ch.encode_utf16(&mut utf16).iter().copied() {
            if dx > max_dx {
                return;
            }
            if ch == '\t' {
                let tab_size = style.tab_size.max(1);
                let insert = tab_size - (column + tabs_char_delta) % tab_size;
                tabs_char_delta += insert - 1;
                dx += insert * char_width;
            } else if ch == ' ' {
                dx += char_width;
            } else {
                let width_units = if crate::word_wrap::is_full_width_character(u32::from(unit)) {
                    2
                } else {
                    1
                };
                for _ in 0..width_units {
                    if style.render_characters {
                        style.renderer.render_char(
                            target,
                            dx,
                            dy,
                            u32::from(unit),
                            color,
                            style.foreground_alpha,
                            style.background,
                            style.background_alpha,
                            style.font_scale,
                            style.use_lighter_font,
                            force_1px_height,
                        );
                    } else {
                        style.renderer.block_render_char(
                            target,
                            dx,
                            dy,
                            color,
                            style.foreground_alpha,
                            style.background,
                            style.background_alpha,
                            force_1px_height,
                        );
                    }
                    dx += char_width;
                    if dx > max_dx {
                        return;
                    }
                }
            }
            column += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimap_image_blends_and_clips_glyphs() {
        let renderer = CharRenderer::create(1);
        assert_eq!(renderer.char_width(), 3);
        assert_eq!(renderer.char_height(), 5);
        let mut image = MinimapImage::new(12, 7, [16, 16, 16, 255]);
        renderer.render_char(
            &mut image,
            0,
            0,
            u32::from('A'),
            [240, 240, 240],
            255,
            [16, 16, 16],
            255,
            1,
            false,
            false,
        );
        let lit = image
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[0] > 40)
            .count();
        assert!(lit > 0, "glyph should draw lit pixels");
        assert_eq!(image.pixel(11, 6), Some([16, 16, 16, 255]));

        let mut clipped = MinimapImage::new(2, 2, [0, 0, 0, 0]);
        renderer.render_char(
            &mut clipped,
            2,
            0,
            u32::from('A'),
            [255, 255, 255],
            255,
            [0, 0, 0],
            0,
            1,
            false,
            false,
        );
        assert!(clipped.data.iter().all(|byte| *byte == 0));
    }

    #[test]
    fn minimap_render_line_expands_tabs_and_respects_runs() {
        let renderer = CharRenderer::create(1);
        let style = LineStyle {
            renderer: &renderer,
            render_characters: true,
            background: [0, 0, 0],
            background_alpha: 255,
            foreground_alpha: 255,
            use_lighter_font: false,
            font_scale: 1,
            char_width: 3,
            minimap_line_height: 5.0,
            tab_size: 4,
        };
        let mut image = MinimapImage::new(40, 5, [0, 0, 0, 255]);
        render_line(
            &mut image,
            &style,
            0,
            "a\tb",
            &[(1, [255, 0, 0]), (3, [0, 255, 0])],
        );
        let red = image
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[0] > 60 && pixel[1] < 40);
        let green = image
            .data
            .as_chunks::<4>()
            .0
            .iter()
            .any(|pixel| pixel[1] > 60 && pixel[0] < 40);
        assert!(red && green, "both color runs should be rendered");
    }

    #[test]
    fn minimap_block_renderer_fills_character_cell() {
        let renderer = CharRenderer::create(1);
        let mut image = MinimapImage::new(8, 5, [0, 0, 0, 255]);
        renderer.block_render_char(&mut image, 0, 0, [200, 100, 50], 255, [0, 0, 0], 255, false);
        assert_eq!(image.pixel(0, 0), Some([100, 50, 25, 255]));
        assert_eq!(image.pixel(3, 0), Some([0, 0, 0, 255]));
    }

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

    fn layout(
        view_line_count: usize,
        pixel_ratio: f64,
        side: MinimapSide,
        kind: MinimapSize,
        scale: f64,
    ) -> MinimapLayoutInfo {
        compute_minimap_layout(&MinimapLayoutInput {
            outer_width: 1000.0,
            outer_height: 800.0,
            line_height: 16.0,
            typical_halfwidth_character_width: 10.0,
            pixel_ratio,
            scroll_beyond_last_line: false,
            padding_top: 0.0,
            padding_bottom: 0.0,
            vertical_scrollbar_width: 0.0,
            view_line_count,
            remaining_width: 990.0,
            options: MinimapOptions {
                size: kind,
                side,
                render_characters: true,
                max_column: 150.0,
                scale,
            },
        })
    }

    fn info(
        left: f64,
        width: f64,
        height_is_editor_height: bool,
        is_sampling: bool,
        scale: usize,
        line_height: f64,
        canvas_inner: (f64, f64),
    ) -> MinimapLayoutInfo {
        MinimapLayoutInfo {
            render_characters: true,
            left,
            width,
            height_is_editor_height,
            is_sampling,
            scale,
            line_height,
            canvas_inner_width: canvas_inner.0,
            canvas_inner_height: canvas_inner.1,
            canvas_outer_width: width,
            canvas_outer_height: 800.0,
        }
    }

    #[test]
    fn editor_layout_provider_minimap_cases() {
        use MinimapSide::{Left, Right};
        use MinimapSize::{Fill, Fit, Proportional};
        assert_eq!(
            layout(9, 1.0, Right, Proportional, 1.0),
            info(903.0, 97.0, false, false, 1, 2.0, (97.0, 800.0)),
            "9 - render minimap"
        );
        assert_eq!(
            layout(9, 2.0, Right, Proportional, 1.0),
            info(903.0, 97.0, false, false, 2, 4.0, (194.0, 1600.0)),
            "9 - pixelRatio = 2"
        );
        assert_eq!(
            layout(9, 4.0, Right, Proportional, 1.0),
            info(945.0, 55.0, false, false, 2, 4.0, (220.0, 3200.0)),
            "9 - pixelRatio = 4"
        );
        assert_eq!(
            layout(9, 4.0, Left, Proportional, 1.0),
            info(0.0, 55.0, false, false, 2, 4.0, (220.0, 3200.0)),
            "10 - minimap to left"
        );
        assert_eq!(
            layout(120, 2.0, Right, Fill, 1.0),
            info(903.0, 97.0, true, false, 3, 13.0, (291.0, 1560.0)),
            "11 - cover without sampling"
        );
        assert_eq!(
            layout(2500, 2.0, Right, Fill, 1.0),
            info(945.0, 55.0, true, true, 1, 1.0, (110.0, 1600.0)),
            "12 - cover with sampling"
        );
        assert_eq!(
            layout(120, 2.0, Right, Fit, 1.0),
            info(903.0, 97.0, false, false, 2, 4.0, (194.0, 1600.0)),
            "13 - contain without sampling"
        );
        assert_eq!(
            layout(2500, 2.0, Right, Fit, 1.0),
            info(945.0, 55.0, true, true, 1, 1.0, (110.0, 1600.0)),
            "14 - contain with sampling"
        );
        let content =
            |minimap: MinimapLayoutInfo| (10.0 + minimap.margin_shift(), 990.0 - minimap.width);
        assert_eq!(
            content(layout(9, 4.0, Right, Proportional, 1.0)),
            (10.0, 935.0),
            "9 - pixelRatio = 4"
        );
        assert_eq!(
            content(layout(9, 4.0, Left, Proportional, 1.0)),
            (65.0, 935.0),
            "10 - minimap to left"
        );
    }

    #[test]
    fn issue_31312_when_wrapping_leave_2px_for_the_cursor() {
        let minimap = compute_minimap_layout(&MinimapLayoutInput {
            outer_width: 1201.0,
            outer_height: 422.0,
            line_height: 30.0,
            typical_halfwidth_character_width: 12.042_968_75,
            pixel_ratio: 2.0,
            scroll_beyond_last_line: false,
            padding_top: 0.0,
            padding_bottom: 0.0,
            vertical_scrollbar_width: 14.0,
            view_line_count: 1,
            remaining_width: 1201.0 - 92.0,
            options: MinimapOptions {
                max_column: 120.0,
                ..MinimapOptions::default()
            },
        });
        let expected = MinimapLayoutInfo {
            canvas_outer_height: 422.0,
            ..info(1096.0, 91.0, false, false, 2, 4.0, (182.0, 844.0))
        };
        assert_eq!(minimap, expected);
        assert_eq!(1201.0 - 92.0 - minimap.width, 1018.0, "contentWidth");
    }

    #[test]
    fn sampling_maps_view_lines_to_minimap_lines() {
        let sampling = MinimapSampling::compute(10, 4, None);
        assert_eq!(sampling.lines, [1, 4, 6, 10]);
        assert_eq!(
            (1..=10)
                .map(|line| sampling.minimap_line(line))
                .collect::<Vec<_>>(),
            [1, 1, 1, 2, 2, 2, 3, 3, 4, 4]
        );
        assert_eq!(sampling.decoration_lines(1, 2), (1, 2));
        assert_eq!(sampling.decoration_lines(9, 10), (3, 4));
        assert_eq!(MinimapSampling::compute(5, 1, None).lines, [1]);
    }

    #[test]
    fn sampling_stays_on_the_same_lines_through_edits() {
        let mut sampling = MinimapSampling::compute(10, 4, None);
        sampling.on_lines_inserted(2, 2);
        assert_eq!(
            MinimapSampling::compute(11, 4, Some(&sampling)).lines,
            [1, 5, 7, 11]
        );
        assert_eq!(MinimapSampling::compute(11, 4, None).lines, [1, 4, 7, 11]);
        sampling.on_lines_deleted(4, 5);
        assert_eq!(sampling.lines, [1, 3, 5, 9]);
        assert_eq!(
            MinimapSampling::compute(9, 4, Some(&sampling)).lines,
            [1, 3, 5, 9]
        );
    }

    #[test]
    fn issue_236999_minimap_scale_does_not_jump_when_the_pixel_ratio_crosses_2() {
        let pixel_ratios = [1.0, 1.25, 1.5, 1.75, 1.96, 1.999_999_8, 2.0, 2.5];
        let actual: Vec<Vec<usize>> = [1.0, 2.0, 3.0]
            .iter()
            .map(|&scale| {
                pixel_ratios
                    .iter()
                    .map(|&ratio| {
                        layout(
                            9,
                            ratio,
                            MinimapSide::Right,
                            MinimapSize::Proportional,
                            scale,
                        )
                        .scale
                    })
                    .collect()
            })
            .collect();
        assert_eq!(
            actual,
            [
                [1, 1, 1, 1, 2, 2, 2, 2],
                [2, 2, 3, 3, 4, 4, 4, 4],
                [3, 3, 4, 5, 6, 6, 6, 6]
            ]
        );
    }

    #[test]
    fn slider_moves_only_forward_when_scrolling_down() {
        let (line_count, line_height, viewport_height, minimap_line_height) =
            (1000, 20.0, 400.0, 2.0);
        let options = SliderOptions {
            pixel_ratio: 1.0,
            minimap_line_height,
            canvas_inner_height: 400.0,
            line_height,
            height_is_editor_height: false,
            minimap_height: 400.0,
            padding_top: 0.0,
            padding_bottom: 0.0,
            scroll_beyond_last_line: false,
        };
        let scroll_height = line_count as f64 * line_height;
        let mut previous = None::<MinimapLayout>;
        let mut previous_slider_line = 0.0;
        let mut backward_moves = 0;
        let mut min_slider_top = f64::MAX;
        let mut max_slider_bottom = 0.0;
        let mut scroll_top = 0.0;
        #[allow(clippy::while_float)]
        while scroll_top <= scroll_height - viewport_height {
            let start_line = (scroll_top / line_height).floor() as usize + 1;
            let layout = MinimapLayout::create(
                &options,
                start_line,
                viewport_height,
                line_count,
                line_count,
                scroll_top,
                scroll_height,
                previous.as_ref(),
            );
            let slider_line = layout.start_line_number as f64
                - layout.top_padding_line_count as f64
                + layout.slider_top / minimap_line_height;
            if previous.is_some() && slider_line < previous_slider_line - 1e-9 {
                backward_moves += 1;
            }
            min_slider_top = min_slider_top.min(layout.slider_top);
            max_slider_bottom = f64::max(
                max_slider_bottom,
                (layout.slider_top + layout.slider_height).round(),
            );
            previous = Some(layout);
            previous_slider_line = slider_line;
            scroll_top += 10.0;
        }
        assert_eq!(
            (backward_moves, min_slider_top, max_slider_bottom),
            (0, 0.0, 401.0)
        );
    }
}
