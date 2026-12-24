//! 独立编辑器渲染层：只渲染可视行、自绘选区/光标/装饰与语法高亮。
//!
//! 支持折叠与软换行后的可视行虚拟化；行内文本用 `StyledText` 绘制，选区、光标、
//! 范围装饰与匹配高亮使用绝对定位块。

use std::collections::HashMap;
use std::ops::Range;

use gpui::component::ActiveTheme as _;
use gpui::component::StyledExt as _;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, ElementInputHandler, Entity, HighlightStyle, Hsla, InteractiveElement,
    IntoElement, MouseButton, ParentElement, Pixels, Point, SharedString, Styled, StyledText,
    TextRun, Window, div, px,
};
use qraft_editor::{Position as ModelPosition, Selection, TokenKind};

use super::model::{expand_tabs, visible_column};
use super::types::RangeDecorationStyle;
use super::{CodeEditor, CodeEditorState, EditorFrame, WrapRow, input};

/// 渲染入口。
pub(crate) fn render_editor(
    editor: CodeEditor,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let (
        state_entity,
        style,
        readonly_override,
        font_size_override,
        theme_override,
        find_labels_override,
    ) = editor.into_parts();
    let mut theme = cx.theme().clone();
    if let Some(custom) = theme_override {
        if let Some(family) = custom.font_family {
            theme.mono_font_family = family;
        }
        if let Some(size) = custom.font_size {
            theme.mono_font_size = size;
        }
        if let Some(value) = custom.background {
            theme.background = value;
        }
        if let Some(value) = custom.foreground {
            theme.foreground = value;
        }
        if let Some(value) = custom.muted_foreground {
            theme.muted_foreground = value;
        }
        if let Some(value) = custom.border {
            theme.border = value;
        }
        if let Some(value) = custom.popover {
            theme.popover = value;
        }
        if let Some(value) = custom.primary {
            theme.primary = value;
        }
        if let Some(value) = custom.warning {
            theme.warning = value;
        }
        if let Some(value) = custom.danger {
            theme.danger = value;
        }
    }
    let font_size = font_size_override.unwrap_or(theme.mono_font_size);
    let line_height = px(f32::from(font_size) * 1.5);
    let char_width = measure_char_width(window, &theme, font_size);
    let focus_handle = state_entity.read(cx).focus_handle.clone();
    let (
        line_numbers,
        indent_guides,
        placeholder,
        disabled,
        frame_snapshot,
        show_minimap,
        sticky_scroll,
        show_scrollbars,
    ) = {
        let state = state_entity.read(cx);
        (
            state.line_numbers,
            state.indent_guides,
            state.placeholder.clone(),
            state.disabled,
            state.frame,
            state.show_minimap,
            state.sticky_scroll,
            state.show_scrollbars,
        )
    };
    let minimap_width = if show_minimap { px(64.) } else { px(0.) };
    let _ = readonly_override;
    let (line_count, is_empty_doc) = {
        let model = state_entity.read(cx).model.borrow();
        (
            model.text.document().line_count(),
            model.text.document().line_count() == 1 && model.text.document().line(0).is_empty(),
        )
    };
    let gutter_width = if line_numbers {
        let digits = line_count.max(1).to_string().len().max(2);
        char_width * digits as f32 + px(18.)
    } else {
        px(0.)
    };
    let viewport = gpui::Size {
        width: (frame_snapshot.viewport.width - minimap_width).max(px(0.)),
        height: frame_snapshot.viewport.height,
    };
    let scroll_top = state_entity.read(cx).scroll_top;
    let scroll_left = state_entity.read(cx).scroll_left;
    let width_cols = (f32::from(viewport.width) / f32::from(char_width).max(1.0))
        .floor()
        .max(1.0) as usize;

    let visible_rows_count =
        (f32::from(viewport.height) / f32::from(line_height)).ceil() as usize + 1;
    let first_row = (f32::from(scroll_top) / f32::from(line_height))
        .floor()
        .max(0.0) as usize;
    let row_specs = {
        let state = state_entity.read(cx);
        if state.soft_wrap {
            let rows = state.wrap_rows(width_cols);
            let end = (first_row + visible_rows_count).min(rows.len());
            if first_row < end {
                rows[first_row..end].to_vec()
            } else {
                Vec::new()
            }
        } else {
            let total = state.folding.view_line_count().max(1);
            let end = (first_row + visible_rows_count).min(total);
            (first_row..end)
                .map(|view_line| WrapRow {
                    model_line: state.folding.model_line(view_line),
                    start_col: 0,
                    end_col: usize::MAX,
                    first: true,
                })
                .collect()
        }
    };
    let bracket_pair = {
        let state = state_entity.read(cx);
        let head = state.primary_selection().head;
        let inner = state.model.borrow();
        let document = inner.text.document();
        qraft_editor::matching_bracket(document, head, &document.language.bracket_pairs)
    };
    let selection_highlights = state_entity.read(cx).selection_highlights();
    let (range_decorations, match_highlights) = prepare_overlays(&state_entity, cx, &row_specs);
    let no_prepared: &[PreparedRange] = &[];

    let focused = focus_handle.is_focused(window);
    let mut rows = Vec::with_capacity(row_specs.len());
    for (offset, row) in row_specs.iter().enumerate() {
        let view_line = first_row + offset;
        let y = px(view_line as f32 * f32::from(line_height) - f32::from(scroll_top));
        rows.push(render_row(
            &state_entity,
            cx,
            row,
            y,
            scroll_left,
            line_height,
            char_width,
            font_size,
            &theme,
            indent_guides,
            bracket_pair,
            selection_highlights.as_slice(),
            range_decorations
                .get(&row.model_line)
                .map_or(no_prepared, Vec::as_slice),
            match_highlights
                .get(&row.model_line)
                .map_or(no_prepared, Vec::as_slice),
            focused,
        ));
    }

    let placeholder_block = if is_empty_doc && !placeholder.is_empty() {
        Some(
            div()
                .absolute()
                .left(gutter_width + px(10.))
                .top(px(4.))
                .text_color(theme.muted_foreground)
                .child(placeholder.clone())
                .into_any_element(),
        )
    } else {
        None
    };

    let state_canvas = state_entity.clone();
    let state_mouse = state_entity.clone();
    let state_move = state_entity.clone();
    let state_up = state_entity.clone();
    let state_key = state_entity.clone();
    let state_scroll = state_entity.clone();
    let focus_for_canvas = focus_handle.clone();
    let prepaint_state = state_entity.clone();
    let font_family = theme.mono_font_family.clone();

    let mut root = div()
        .id(("code-editor", state_entity.entity_id()))
        .relative()
        .size_full()
        .min_h_0()
        .min_w_0()
        .overflow_hidden()
        .font_family(font_family)
        .text_size(font_size)
        .line_height(line_height)
        .text_color(theme.foreground)
        .track_focus(&focus_handle)
        .on_key_down(move |event, window, cx| {
            if disabled {
                return;
            }
            state_key.update(cx, |state, cx| {
                input::handle_key_down(state, event, window, cx);
            });
        })
        .on_mouse_down(MouseButton::Left, move |event, window, cx| {
            state_mouse.update(cx, |state, cx| {
                input::handle_mouse_down(state, event, window, cx);
            });
        })
        .on_mouse_move(move |event, _window, cx| {
            state_move.update(cx, |state, cx| {
                input::handle_mouse_move(state, event, cx);
            });
        })
        .on_mouse_up(MouseButton::Left, move |_event, _window, cx| {
            state_up.update(cx, |state, _cx| {
                state.drag_anchor = None;
                state.column_anchor = None;
            });
        })
        .on_scroll(move |event, _window, cx| {
            state_scroll.update(cx, |state, cx| {
                input::handle_scroll(state, event, cx);
            });
        })
        .child(
            gpui::canvas(
                move |bounds, _window, cx| {
                    let text_origin = Point::new(bounds.left() + gutter_width, bounds.top());
                    let viewport = gpui::size(
                        (bounds.size.width - gutter_width - minimap_width).max(px(0.)),
                        bounds.size.height,
                    );
                    let frame = EditorFrame {
                        text_origin,
                        viewport,
                        char_width,
                        line_height,
                        gutter_width,
                        bounds,
                    };
                    let changed = prepaint_state.update(cx, |state, _cx| state.set_frame(frame));
                    if changed {
                        prepaint_state.update(cx, |_, cx| cx.notify());
                    }
                },
                move |bounds, (), window, cx| {
                    window.handle_input(
                        &focus_for_canvas,
                        ElementInputHandler::new(bounds, state_canvas.clone()),
                        cx,
                    );
                },
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .absolute()
                .left(gutter_width)
                .right(minimap_width)
                .top_0()
                .bottom_0()
                .overflow_hidden()
                .children(rows),
        )
        .children(placeholder_block);

    if line_numbers {
        root = root.child(render_gutter(
            &state_entity,
            cx,
            &row_specs,
            first_row,
            gutter_width,
            theme.sidebar_accent.opacity(0.35),
            theme.muted_foreground,
            line_height,
            scroll_top,
            theme.foreground,
        ));
    }

    if sticky_scroll
        && !row_specs.is_empty()
        && first_row > 0
        && let Some(sticky) = super::overlays::render_sticky_scroll(
            &state_entity,
            cx,
            &theme,
            gutter_width,
            minimap_width,
            line_height,
            row_specs[0].model_line,
        )
    {
        root = root.child(sticky);
    }

    if show_scrollbars {
        root = root.child(super::overlays::render_scrollbar(
            &state_entity,
            cx,
            &theme,
            minimap_width,
            viewport.height,
            line_height,
        ));
    }

    if show_minimap {
        root = root.child(super::overlays::render_minimap(
            &state_entity,
            cx,
            &theme,
            minimap_width,
        ));
    }

    // 补全弹层。
    let completion_popup = render_completion(
        &state_entity,
        cx,
        &theme,
        gutter_width,
        scroll_left,
        line_height,
    );
    root = root.children(completion_popup);

    if let Some(find_bar) = super::find_view::render_find_bar(
        &state_entity,
        cx,
        &theme,
        minimap_width,
        find_labels_override.as_ref(),
    ) {
        root = root.child(find_bar);
    }

    root.refine_style(&style)
}

/// 把范围装饰与工具注入的匹配高亮预先换算成行位置，并按可视模型行分桶。
///
/// 渲染每帧只扫描一次全部装饰（此前每行都会遍历全部装饰并重新换算字节偏移），
/// 对长 diff / 大量正则命中时的滚动帧耗时显著降低。
fn prepare_overlays(
    state_entity: &Entity<CodeEditorState>,
    cx: &App,
    row_specs: &[WrapRow],
) -> (
    HashMap<usize, Vec<PreparedRange>>,
    HashMap<usize, Vec<PreparedRange>>,
) {
    let mut visible_lines: Vec<usize> = row_specs.iter().map(|row| row.model_line).collect();
    visible_lines.sort_unstable();
    visible_lines.dedup();
    if visible_lines.is_empty() {
        return (HashMap::new(), HashMap::new());
    }

    let state = state_entity.read(cx);
    let inner = state.model.borrow();
    let document = inner.text.document();
    let eol = inner.text.eol();

    let mut decorations: HashMap<usize, Vec<PreparedRange>> = HashMap::new();
    let mut highlights: HashMap<usize, Vec<PreparedRange>> = HashMap::new();
    let insert = |map: &mut HashMap<usize, Vec<PreparedRange>>,
                  range: &Range<usize>,
                  color: Hsla,
                  frame: bool| {
        if range.start > range.end {
            return;
        }
        let start = document.byte_offset_to_position_with_eol(range.start, eol);
        let end = document.byte_offset_to_position_with_eol(range.end, eol);
        if start.line == end.line {
            if visible_lines.binary_search(&start.line).is_ok() {
                map.entry(start.line).or_default().push(PreparedRange {
                    start,
                    end,
                    color,
                    frame,
                });
            }
            return;
        }
        for &line in &visible_lines {
            if line >= start.line && line <= end.line {
                map.entry(line).or_default().push(PreparedRange {
                    start,
                    end,
                    color,
                    frame,
                });
            }
        }
    };

    for decoration in state.range_decorations.values().flatten() {
        let Some(color) = decoration.color() else {
            continue;
        };
        insert(
            &mut decorations,
            decoration.range(),
            color,
            matches!(decoration.style(), RangeDecorationStyle::Frame),
        );
    }
    for (range, color) in &state.match_highlights {
        insert(&mut highlights, range, *color, false);
    }
    (decorations, highlights)
}

/// 每帧预处理的装饰/高亮：已是文档位置，绘制行内矩形时无需再次借模型换算。
#[derive(Clone, Copy)]
struct PreparedRange {
    start: ModelPosition,
    end: ModelPosition,
    color: Hsla,
    frame: bool,
}

fn measure_char_width(
    window: &mut Window,
    theme: &gpui::component::Theme,
    font_size: Pixels,
) -> Pixels {
    let font = gpui::font(theme.mono_font_family.clone());
    let run = TextRun {
        len: 1,
        font,
        color: theme.foreground,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let width = window
        .text_system()
        .shape_line(SharedString::new_static("M"), font_size, &[run], None)
        .width;
    if width > px(0.) {
        width
    } else {
        font_size * 0.6
    }
}

#[allow(clippy::too_many_arguments)]
fn render_gutter(
    state_entity: &Entity<CodeEditorState>,
    cx: &mut App,
    specs: &[WrapRow],
    first_row: usize,
    gutter_width: Pixels,
    background: Hsla,
    color: Hsla,
    line_height: Pixels,
    scroll_top: Pixels,
    active_color: Hsla,
) -> AnyElement {
    let state = state_entity.read(cx);
    let primary_line = state.primary_selection().head.line;
    let border = cx.theme().border;
    let mut rows = Vec::with_capacity(specs.len());
    for (offset, row) in specs.iter().enumerate() {
        let view_line = first_row + offset;
        let top = px(view_line as f32 * f32::from(line_height) - f32::from(scroll_top));
        let is_active = row.model_line == primary_line && row.first;
        let fold_index = row
            .first
            .then(|| state.folding.fold_starting_at(row.model_line))
            .flatten();
        let collapsed = fold_index.is_some_and(|index| state.folding.is_collapsed(index));
        let fold_marker = if fold_index.is_some() {
            if collapsed { "▸" } else { "▾" }
        } else {
            ""
        };
        let number = if row.first {
            (row.model_line + 1).to_string()
        } else {
            String::new()
        };
        let mut marker = div()
            .id(SharedString::from(format!(
                "editor-fold-{:?}-{view_line}",
                state_entity.entity_id()
            )))
            .w(px(12.))
            .text_center()
            .child(fold_marker.to_string());
        if fold_index.is_some() {
            let entity = state_entity.clone();
            let model_line = row.model_line;
            marker =
                marker
                    .cursor_pointer()
                    .on_mouse_down(MouseButton::Left, move |_, _window, cx| {
                        cx.stop_propagation();
                        entity.update(cx, |state, cx| {
                            state.set_folded(model_line, !collapsed, cx);
                        });
                    });
        }
        rows.push(
            div()
                .absolute()
                .left_0()
                .top(top)
                .w(gutter_width)
                .h(line_height)
                .flex()
                .items_center()
                .justify_end()
                .gap(px(4.))
                .pr(px(6.))
                .text_color(if is_active { active_color } else { color })
                .child(marker)
                .child(number)
                .into_any_element(),
        );
    }
    div()
        .absolute()
        .left_0()
        .top_0()
        .bottom_0()
        .w(gutter_width)
        .overflow_hidden()
        .bg(background)
        .border_r_1()
        .border_color(border)
        .children(rows)
        .into_any_element()
}

struct RowGeometry {
    raw_line: String,
    seg_start: usize,
    seg_end: usize,
    base_col: usize,
    seg_start_byte: usize,
    seg_end_byte: usize,
    expanded: String,
    tab_size: usize,
}

impl RowGeometry {
    fn x(&self, column: usize, char_width: Pixels, scroll_left: Pixels) -> Pixels {
        let visible = visible_column(&self.raw_line, column, self.tab_size);
        char_width * visible.saturating_sub(self.base_col) as f32 - scroll_left
    }

    fn width(&self, start: usize, end: usize, char_width: Pixels) -> Pixels {
        let start_vis = visible_column(&self.raw_line, start, self.tab_size);
        let end_vis = visible_column(&self.raw_line, end, self.tab_size);
        char_width * (end_vis.saturating_sub(start_vis)).max(1) as f32
    }
}

fn row_geometry(row: &WrapRow, raw_line: String, tab_size: usize) -> RowGeometry {
    let line_len = raw_line.chars().count();
    let seg_start = row.start_col.min(line_len);
    let seg_end = row.end_col.min(line_len).max(seg_start);
    let full_expanded = expand_tabs(&raw_line, tab_size);
    let seg_start_byte = char_to_expanded_byte(&raw_line, seg_start, tab_size);
    let seg_end_byte = char_to_expanded_byte(&raw_line, seg_end, tab_size);
    let expanded = full_expanded[seg_start_byte..seg_end_byte].to_string();
    RowGeometry {
        base_col: visible_column(&raw_line, seg_start, tab_size),
        raw_line,
        seg_start,
        seg_end,
        seg_start_byte,
        seg_end_byte,
        expanded,
        tab_size,
    }
}

#[allow(clippy::too_many_arguments)]
fn render_row(
    state_entity: &Entity<CodeEditorState>,
    cx: &mut App,
    row: &WrapRow,
    y: Pixels,
    scroll_left: Pixels,
    line_height: Pixels,
    char_width: Pixels,
    font_size: Pixels,
    theme: &gpui::component::Theme,
    indent_guides: bool,
    bracket_pair: Option<qraft_editor::BracketMatch>,
    selection_highlights: &[Range<usize>],
    range_decorations: &[PreparedRange],
    match_highlights: &[PreparedRange],
    focused: bool,
) -> AnyElement {
    let state = state_entity.read(cx);
    let model = state.model.clone();
    let tab_size = model.tab_size();
    let model_line = row.model_line;
    let raw_model_line = model.line(model_line);
    let raw_len = raw_model_line.chars().count();
    let injected_set = state
        .injected_by_line
        .get(&model_line)
        .filter(|set| !set.is_empty())
        .cloned();
    let (geometry, injected) = if let Some(set) = injected_set {
        let display = set.display_text(&raw_model_line);
        let expanded = expand_tabs(&display, tab_size);
        let display_len = display.chars().count();
        let geometry = RowGeometry {
            base_col: 0,
            raw_line: display,
            seg_start: 0,
            seg_end: display_len,
            seg_start_byte: 0,
            seg_end_byte: expanded.len(),
            expanded,
            tab_size,
        };
        (geometry, Some(set))
    } else {
        (row_geometry(row, raw_model_line, tab_size), None)
    };
    let raw_line = &geometry.raw_line;
    let raw_seg_start = row.start_col.min(raw_len);
    let raw_seg_end = row.end_col.min(raw_len).max(raw_seg_start);
    let map_col = |column: usize| -> usize {
        if let Some(set) = &injected {
            if column >= raw_len {
                geometry.seg_end
            } else {
                set.view_column(column, false)
            }
        } else {
            column
        }
    };
    let selection_color = theme.primary.opacity(0.24);
    let current_line_color = if focused {
        theme.accent.opacity(0.14)
    } else {
        theme.accent.opacity(0.06)
    };
    let caret_color = if focused {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    let mut children: Vec<AnyElement> = Vec::new();

    let state = state_entity.read(cx);
    let all_empty = state.selections.iter().all(Selection::is_empty);
    let primary_line = state.primary_selection().head.line;
    if all_empty && primary_line == model_line {
        children.push(
            div()
                .absolute()
                .left_0()
                .right_0()
                .top_0()
                .h(line_height)
                .bg(current_line_color)
                .into_any_element(),
        );
    }

    // 选区背景。
    for (index, selection) in state.selections.iter().enumerate() {
        let _ = index;
        if selection.is_empty() {
            continue;
        }
        let (start, end) = (selection.start(), selection.end());
        if model_line < start.line || model_line > end.line {
            continue;
        }
        let start_col = if model_line == start.line {
            start.column
        } else {
            0
        };
        let end_col = if model_line == end.line {
            end.column
        } else {
            raw_len
        };
        let clipped_start = start_col.max(raw_seg_start);
        let clipped_end = end_col.min(raw_seg_end);
        if clipped_start >= clipped_end {
            continue;
        }
        let (display_start, display_end) = (map_col(clipped_start), map_col(clipped_end));
        let left = geometry.x(display_start, char_width, scroll_left);
        let width = geometry.width(display_start, display_end, char_width);
        children.push(
            div()
                .absolute()
                .left(left)
                .top_0()
                .w(width)
                .h(line_height)
                .bg(selection_color)
                .into_any_element(),
        );
    }

    // 范围装饰与匹配高亮。
    for decoration in range_decorations {
        let (start, end) = (decoration.start, decoration.end);
        if model_line < start.line || model_line > end.line {
            continue;
        }
        let start_col = if model_line == start.line {
            start.column
        } else {
            0
        };
        let end_col = if model_line == end.line {
            end.column
        } else {
            raw_len
        };
        let clipped_start = start_col.max(raw_seg_start);
        let clipped_end = end_col.min(raw_seg_end);
        if clipped_start >= clipped_end {
            continue;
        }
        let (display_start, display_end) = (map_col(clipped_start), map_col(clipped_end));
        let left = geometry.x(display_start, char_width, scroll_left);
        let width = geometry.width(display_start, display_end, char_width);
        let block = div().absolute().left(left).top_0().w(width).h(line_height);
        children.push(if decoration.frame {
            block
                .border_1()
                .border_color(decoration.color)
                .into_any_element()
        } else {
            block.bg(decoration.color).into_any_element()
        });
    }
    for highlight in match_highlights {
        let (start, end) = (highlight.start, highlight.end);
        if model_line < start.line || model_line > end.line {
            continue;
        }
        let start_col = if model_line == start.line {
            start.column
        } else {
            0
        };
        let end_col = if model_line == end.line {
            end.column
        } else {
            raw_len
        };
        let clipped_start = start_col.max(raw_seg_start);
        let clipped_end = end_col.min(raw_seg_end);
        if clipped_start >= clipped_end {
            continue;
        }
        let (display_start, display_end) = (map_col(clipped_start), map_col(clipped_end));
        children.push(
            div()
                .absolute()
                .left(geometry.x(display_start, char_width, scroll_left))
                .top_0()
                .w(geometry.width(display_start, display_end, char_width))
                .h(line_height)
                .bg(highlight.color)
                .into_any_element(),
        );
    }

    // 当前选区相同文本的其余命中（Monaco selectionHighlight 语义）。
    if !selection_highlights.is_empty() {
        let (first, line_end) = {
            let inner = model.borrow();
            let document = inner.text.document();
            let eol = qraft_editor::Eol::Lf;
            let line_start =
                document.position_to_byte_with_eol(ModelPosition::new(model_line, 0), eol);
            let line_end =
                document.position_to_byte_with_eol(ModelPosition::new(model_line, raw_len), eol);
            (
                selection_highlights.partition_point(|range| range.end <= line_start),
                line_end,
            )
        };
        for range in &selection_highlights[first..] {
            if range.start >= line_end {
                break;
            }
            let (start, end) = {
                let inner = model.borrow();
                let document = inner.text.document();
                let eol = qraft_editor::Eol::Lf;
                (
                    document.byte_offset_to_position_with_eol(range.start, eol),
                    document.byte_offset_to_position_with_eol(range.end, eol),
                )
            };
            if model_line < start.line || model_line > end.line {
                continue;
            }
            let start_col = if model_line == start.line {
                start.column
            } else {
                0
            };
            let end_col = if model_line == end.line {
                end.column
            } else {
                raw_len
            };
            let clipped_start = start_col.max(raw_seg_start);
            let clipped_end = end_col.min(raw_seg_end);
            if clipped_start >= clipped_end {
                continue;
            }
            let (display_start, display_end) = (map_col(clipped_start), map_col(clipped_end));
            children.push(
                div()
                    .absolute()
                    .left(geometry.x(display_start, char_width, scroll_left))
                    .top_0()
                    .w(geometry.width(display_start, display_end, char_width))
                    .h(line_height)
                    .bg(theme.primary.opacity(0.16))
                    .into_any_element(),
            );
        }
    }

    // 内置查找/替换的高亮（当前项用主色，其余用弱高亮）。
    if state.find.open && !state.find.matches.is_empty() {
        let first = state
            .find
            .matches
            .partition_point(|matched| matched.end.line < model_line);
        for (offset, matched) in state.find.matches[first..].iter().enumerate() {
            if matched.start.line > model_line {
                break;
            }
            let index = first + offset;
            let start_col = if model_line == matched.start.line {
                matched.start.column
            } else {
                0
            };
            let end_col = if model_line == matched.end.line {
                matched.end.column
            } else {
                raw_len
            };
            let clipped_start = start_col.max(raw_seg_start);
            let clipped_end = end_col.min(raw_seg_end).max(clipped_start);
            if clipped_start > clipped_end
                || (clipped_start == clipped_end && clipped_start < raw_seg_start)
            {
                continue;
            }
            let (display_start, display_end) = (map_col(clipped_start), map_col(clipped_end));
            let left = geometry.x(clipped_start, char_width, scroll_left);
            let width = if clipped_end == clipped_start {
                char_width
            } else {
                geometry.width(clipped_start, clipped_end, char_width)
            };
            let _ = (display_start, display_end);
            let current = state.find.current == Some(index);
            let color = if current {
                theme.primary.opacity(0.32)
            } else {
                theme.primary.opacity(0.16)
            };
            let border = if current {
                theme.primary.opacity(0.85)
            } else {
                theme.primary.opacity(0.35)
            };
            children.push(
                div()
                    .absolute()
                    .left(left)
                    .top_0()
                    .w(width)
                    .h(line_height)
                    .bg(color)
                    .border_1()
                    .border_color(border)
                    .into_any_element(),
            );
        }
    }

    // 空白字符可视化。
    if state.render_whitespace {
        let marker = theme.muted_foreground.opacity(0.45);
        let start_col = raw_seg_start;
        let end_col = raw_seg_end;
        let mut drawn = 0usize;
        for (col, ch) in raw_line.chars().enumerate() {
            if col < start_col {
                continue;
            }
            if col >= end_col || drawn >= 400 {
                break;
            }
            match ch {
                ' ' => {
                    drawn += 1;
                    children.push(
                        div()
                            .absolute()
                            .left(
                                geometry.x(col, char_width, scroll_left) + char_width * 0.5
                                    - px(1.),
                            )
                            .top(line_height * 0.5 - px(1.))
                            .w(px(2.))
                            .h(px(2.))
                            .rounded(px(1.))
                            .bg(marker)
                            .into_any_element(),
                    );
                }
                '\t' => {
                    drawn += 1;
                    children.push(
                        div()
                            .absolute()
                            .left(geometry.x(col, char_width, scroll_left))
                            .top_0()
                            .h(line_height)
                            .text_size(font_size * 0.8)
                            .text_color(marker)
                            .child("→")
                            .into_any_element(),
                    );
                }
                _ => {}
            }
        }
    }

    // 缩进参考线。
    if indent_guides {
        let indent_size = model.borrow().text.indentation().indent_size().max(1);
        let leading = raw_line
            .chars()
            .take_while(|ch| *ch == ' ' || *ch == '\t')
            .count();
        let guide_cols = visible_column(raw_line, leading, geometry.tab_size);
        let seg_visual_end = geometry.base_col
            + (f32::from(geometry.width(geometry.seg_start, geometry.seg_end, char_width))
                / f32::from(char_width).max(1.0))
            .round() as usize;
        let mut level = indent_size;
        while level <= guide_cols {
            if level >= geometry.base_col && level < seg_visual_end {
                let left = char_width * (level - geometry.base_col) as f32 - scroll_left;
                children.push(
                    div()
                        .absolute()
                        .left(left)
                        .top_0()
                        .w(px(1.))
                        .h(line_height)
                        .bg(theme.border.opacity(0.6))
                        .into_any_element(),
                );
            }
            level += indent_size;
        }
    }

    // 括号匹配高亮。
    if let Some(pair) = bracket_pair {
        let mut columns = Vec::with_capacity(2);
        if pair.open.line == model_line {
            columns.push(pair.open.column);
        }
        if pair.close.line == model_line {
            columns.push(pair.close.column);
        }
        for column in columns {
            if column < raw_seg_start || column >= raw_seg_end {
                continue;
            }
            children.push(
                div()
                    .absolute()
                    .left(geometry.x(map_col(column), char_width, scroll_left))
                    .top_0()
                    .w(char_width)
                    .h(line_height)
                    .bg(theme.primary.opacity(0.25))
                    .into_any_element(),
            );
        }
    }

    // 语法高亮 run（裁剪到当前折行段）。
    let tokens = if injected.is_some() {
        super::syntax::tokenize_display_line(&geometry.expanded, &model.syntax())
    } else {
        model.line_tokens(model_line)
    };
    let mut runs: Vec<(Range<usize>, HighlightStyle)> = tokens
        .tokens
        .iter()
        .filter_map(|token| {
            let start = token.start.max(geometry.seg_start_byte);
            let end = token.end.min(geometry.seg_end_byte);
            (start < end).then(|| {
                (
                    start - geometry.seg_start_byte..end - geometry.seg_start_byte,
                    token_highlight(token.kind, theme),
                )
            })
        })
        .collect();
    if injected.is_some() {
        runs.sort_by_key(|(range, _)| range.start);
    } else {
        for decoration in state.text_decorations.values().flatten() {
            let range = decoration.range();
            let (start_pos, end_pos) = {
                let inner = model.borrow();
                let document = inner.text.document();
                let eol = inner.text.eol();
                (
                    document.byte_offset_to_position_with_eol(range.start, eol),
                    document.byte_offset_to_position_with_eol(range.end, eol),
                )
            };
            if model_line < start_pos.line || model_line > end_pos.line {
                continue;
            }
            let start_col = if model_line == start_pos.line {
                start_pos.column
            } else {
                0
            };
            let end_col = if model_line == end_pos.line {
                end_pos.column
            } else {
                raw_len
            };
            let clipped_start = start_col.max(geometry.seg_start);
            let clipped_end = end_col.min(geometry.seg_end);
            if clipped_start >= clipped_end {
                continue;
            }
            let start_byte = char_to_expanded_byte(raw_line, clipped_start, geometry.tab_size);
            let end_byte = char_to_expanded_byte(raw_line, clipped_end, geometry.tab_size);
            let start = start_byte.saturating_sub(geometry.seg_start_byte);
            let end = end_byte.saturating_sub(geometry.seg_start_byte);
            if start < end {
                runs.push((start..end, *decoration.style()));
            }
        }
        runs.sort_by_key(|(range, _)| range.start);
    }

    let mut text_el = div()
        .absolute()
        .left(-scroll_left)
        .top_0()
        .h(line_height)
        .whitespace_nowrap()
        .text_color(theme.foreground)
        .text_size(font_size)
        .line_height(line_height);
    if geometry.expanded.is_empty() {
        text_el = text_el.child(div().h(line_height));
    } else {
        text_el = text_el.child(StyledText::new(geometry.expanded.clone()).with_highlights(runs));
    }
    children.push(text_el.into_any_element());

    // IME 组合区间下划线。
    if injected.is_none()
        && let Some(marked) = &state.ime_marked
        && let Some((start_col, end_col)) =
            marked_columns_on_line(state, marked, model_line, raw_line)
    {
        let clipped_start = start_col.max(geometry.seg_start);
        let clipped_end = end_col.min(geometry.seg_end);
        if clipped_start < clipped_end {
            children.push(
                div()
                    .absolute()
                    .left(geometry.x(clipped_start, char_width, scroll_left))
                    .bottom_0()
                    .w(geometry.width(clipped_start, clipped_end, char_width))
                    .h(px(2.))
                    .bg(theme.primary)
                    .into_any_element(),
            );
        }
    }

    // 光标。
    for (index, selection) in state.selections.iter().enumerate() {
        let head = selection.head;
        if head.line != model_line {
            continue;
        }
        let owns = head.column >= raw_seg_start
            && (head.column < raw_seg_end
                || (head.column == raw_seg_end && raw_seg_end >= raw_len));
        if !owns {
            continue;
        }
        let color = if index == 0 {
            caret_color
        } else {
            theme.primary
        };
        children.push(
            div()
                .absolute()
                .left(geometry.x(map_col(head.column), char_width, scroll_left))
                .top_0()
                .w(px(2.))
                .h(line_height)
                .bg(color)
                .into_any_element(),
        );
    }

    let _ = &mut children;
    div()
        .absolute()
        .left(px(0.))
        .top(y)
        .right_0()
        .h(line_height)
        .overflow_hidden()
        .children(children)
        .into_any_element()
}

fn marked_columns_on_line(
    state: &CodeEditorState,
    marked: &Range<usize>,
    model_line: usize,
    raw_line: &str,
) -> Option<(usize, usize)> {
    let line_chars = raw_line.chars().count();
    let (line_start_utf16, line_end_utf16) = {
        let inner = state.model.borrow();
        let document = inner.text.document();
        let eol = inner.text.eol();
        let value = inner.text.text();
        let start = document.position_to_byte_with_eol(ModelPosition::new(model_line, 0), eol);
        let end =
            document.position_to_byte_with_eol(ModelPosition::new(model_line, line_chars), eol);
        (
            utf16_len(&value[..start.min(value.len())]),
            utf16_len(&value[..end.min(value.len())]),
        )
    };
    if marked.start >= line_end_utf16 || marked.end <= line_start_utf16 {
        return None;
    }
    let start = marked.start.max(line_start_utf16) - line_start_utf16;
    let end = marked.end.min(line_end_utf16) - line_start_utf16;
    Some((
        utf16_col_to_char(raw_line, start),
        utf16_col_to_char(raw_line, end),
    ))
}

fn render_completion(
    state_entity: &Entity<CodeEditorState>,
    cx: &mut App,
    theme: &gpui::component::Theme,
    gutter_width: Pixels,
    scroll_left: Pixels,
    line_height: Pixels,
) -> Option<AnyElement> {
    let state = state_entity.read(cx);
    let popup = state.completion.as_ref()?;
    if popup.items.is_empty() {
        return None;
    }
    let head = state.primary_selection().head;
    let view_line = state.view_line_for_position(head);
    let text = state.model.line(head.line);
    let vis = visible_column(&text, head.column, state.model.tab_size());
    let left = gutter_width + state.frame.char_width * vis as f32 - scroll_left;
    let top = line_height * view_line as f32 - state.scroll_top + line_height;
    let first = popup.selected.saturating_sub(3);
    let last = (first + 8).min(popup.items.len());
    let mut list = div().flex().flex_col();
    for index in first..last {
        let item = &popup.items[index];
        let selected = index == popup.selected;
        let detail = item.detail.clone().unwrap_or_default();
        let state_for_click = state_entity.clone();
        list = list.child(
            div()
                .id(SharedString::from(format!(
                    "editor-completion-item-{:?}-{index}",
                    state_entity.entity_id()
                )))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .h(px(22.))
                .px(px(8.))
                .rounded(px(4.))
                .when(selected, |this| this.bg(theme.primary.opacity(0.22)))
                .text_color(theme.foreground)
                .hover(|style| style.bg(theme.accent))
                .on_mouse_down(MouseButton::Left, move |_, _window, cx| {
                    state_for_click.update(cx, |state, cx| {
                        if let Some(popup) = state.completion.as_mut() {
                            popup.selected = index;
                        }
                        state.accept_completion(cx);
                    });
                    cx.stop_propagation();
                })
                .child(div().min_w_0().truncate().child(item.label.clone()))
                .when(!detail.is_empty(), |this| {
                    this.child(
                        div()
                            .flex_shrink_0()
                            .text_color(theme.muted_foreground.opacity(0.75))
                            .child(detail),
                    )
                }),
        );
    }
    Some(
        div()
            .absolute()
            .left(left)
            .top(top)
            .w(px(280.))
            .max_h(px(188.))
            .overflow_hidden()
            .rounded(px(6.))
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .py(px(4.))
            .text_size(px(12.))
            .child(list)
            .into_any_element(),
    )
}

fn char_to_expanded_byte(line: &str, column: usize, tab_size: usize) -> usize {
    let mut byte = 0usize;
    let mut visible = 0usize;
    for (index, ch) in line.chars().enumerate() {
        if index == column {
            return byte;
        }
        if ch == '\t' {
            let spaces = tab_size.max(1) - visible % tab_size.max(1);
            byte += spaces;
            visible += spaces;
        } else {
            byte += ch.len_utf8();
            visible += qraft_editor::display_char_width(ch, visible, tab_size.max(1));
        }
    }
    byte
}

fn byte_of_char(text: &str, char_index: usize) -> usize {
    text.char_indices()
        .nth(char_index)
        .map_or(text.len(), |(byte, _)| byte)
}

fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

fn utf16_col_to_char(line: &str, utf16_col: usize) -> usize {
    let mut units = 0usize;
    for (index, ch) in line.chars().enumerate() {
        if units >= utf16_col {
            return index;
        }
        units += ch.len_utf16();
    }
    line.chars().count()
}

fn token_highlight(kind: TokenKind, theme: &gpui::component::Theme) -> HighlightStyle {
    let color = match kind {
        TokenKind::Keyword => Some(theme.primary),
        TokenKind::String => Some(theme.success),
        TokenKind::Comment => Some(theme.muted_foreground),
        TokenKind::Number | TokenKind::Constant => Some(theme.warning),
        TokenKind::Type => Some(theme.primary.opacity(0.85)),
        TokenKind::Function => Some(theme.primary),
        TokenKind::Attribute => Some(theme.warning),
        TokenKind::Operator | TokenKind::Punctuation => Some(theme.muted_foreground),
        TokenKind::Variable | TokenKind::Plain | TokenKind::Invalid => None,
    };
    let mut style = HighlightStyle::default();
    if let Some(color) = color {
        style.color = Some(color);
    }
    if kind == TokenKind::Comment {
        style.font_style = Some(gpui::FontStyle::Italic);
    }
    style
}
