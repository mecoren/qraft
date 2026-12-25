//! 编辑器叠加层渲染：吸顶滚动、滚动条与 minimap。

use std::cell::RefCell;
use std::rc::Rc;

use gpui::component::ActiveTheme as _;
use gpui::{
    App, Bounds, Entity, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels,
    Point, Styled, div, px,
};

use super::CodeEditorState;

pub(crate) fn render_sticky_scroll(
    state_entity: &Entity<CodeEditorState>,
    cx: &mut App,
    theme: &gpui::component::Theme,
    gutter_width: Pixels,
    minimap_width: Pixels,
    line_height: Pixels,
    top_model_line: usize,
) -> Option<gpui::AnyElement> {
    let (headers, font_size) = {
        let state = state_entity.read(cx);
        let model = state.model.borrow();
        let lines = model.text.document().lines();
        let header_lines = qraft_editor::sticky_scope_headers(lines, top_model_line, 3);
        let tab_size = model.tab_size;
        let texts: Vec<String> = header_lines
            .into_iter()
            .filter_map(|line| {
                lines
                    .get(line)
                    .map(|text| qraft_editor::expand_tabs(text.trim_end(), tab_size))
            })
            .collect();
        (texts, f32::from(line_height) / 1.5)
    };
    if headers.is_empty() {
        return None;
    }
    let mut container = div()
        .id(gpui::SharedString::from(format!(
            "editor-sticky-{}",
            state_entity.entity_id()
        )))
        .absolute()
        .top_0()
        .left(gutter_width)
        .right(minimap_width)
        .flex()
        .flex_col()
        .overflow_hidden()
        .bg(theme.background)
        .border_b_1()
        .border_color(theme.border)
        .occlude();
    for text in headers {
        container = container.child(
            div()
                .h(line_height)
                .px(px(4.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_size(px(font_size))
                .line_height(line_height)
                .text_color(theme.muted_foreground)
                .child(text),
        );
    }
    Some(container.into_any_element())
}

pub(crate) fn render_scrollbar(
    state_entity: &Entity<CodeEditorState>,
    _cx: &mut App,
    theme: &gpui::component::Theme,
    minimap_width: Pixels,
    viewport_height: Pixels,
    line_height: Pixels,
) -> gpui::AnyElement {
    let state = state_entity.read(_cx);
    let scroll_top = f32::from(state.scroll_top);
    let view_lines = state.view_line_count().max(1) as f32;
    let content_height = view_lines * f32::from(line_height) + state.view_zones.total_height();
    let viewport_height_f = f32::from(viewport_height).max(1.0);
    let bar = qraft_editor::scrollbar(scroll_top, viewport_height_f, content_height, 0.06);
    if bar.thumb_len >= 1.0 || content_height <= viewport_height_f {
        return div().into_any_element();
    }
    let thumb_top = bar.thumb_start * viewport_height_f;
    let thumb_height = (bar.thumb_len * viewport_height_f).max(16.0);
    let max_scroll = (content_height - viewport_height_f).max(0.0);
    let bounds: Rc<RefCell<Option<Bounds<Pixels>>>> = Rc::new(RefCell::new(None));
    let bounds_setup = bounds.clone();
    let bounds_down = bounds.clone();
    let bounds_move = bounds.clone();
    let entity_down = state_entity.clone();
    let entity_move = state_entity.clone();
    let update_scroll = move |entity: &Entity<CodeEditorState>,
                              bounds: &Rc<RefCell<Option<Bounds<Pixels>>>>,
                              y: Pixels,
                              cx: &mut App| {
        let Some(track) = *bounds.borrow() else {
            return;
        };
        let fraction =
            (f32::from(y - track.top()) / f32::from(track.size.height).max(1.0)).clamp(0.0, 1.0);
        let target = (fraction * content_height - viewport_height_f * 0.5).clamp(0.0, max_scroll);
        entity.update(cx, |state, cx| {
            state.scroll_top = px(target);
            state.clamp_scroll();
            cx.notify();
        });
    };
    let down_handler = update_scroll;
    let move_handler = update_scroll;
    div()
        .id(gpui::SharedString::from(format!(
            "editor-scrollbar-{}",
            state_entity.entity_id()
        )))
        .absolute()
        .top_0()
        .bottom_0()
        .right(minimap_width)
        .w(px(10.))
        .occlude()
        .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
            cx.stop_propagation();
            down_handler(&entity_down, &bounds_down, event.position.y, cx);
        })
        .on_mouse_move(move |event, _window, cx| {
            if event.pressed_button != Some(MouseButton::Left) {
                return;
            }
            cx.stop_propagation();
            move_handler(&entity_move, &bounds_move, event.position.y, cx);
        })
        .child(
            gpui::canvas(
                move |bounds, _window, _cx| {
                    *bounds_setup.borrow_mut() = Some(bounds);
                },
                |_bounds, (), _window, _cx| {},
            )
            .absolute()
            .inset_0(),
        )
        .child(
            div()
                .absolute()
                .top(px(thumb_top))
                .right(px(2.))
                .w(px(6.))
                .h(px(thumb_height))
                .rounded(px(3.))
                .bg(theme.muted_foreground.opacity(0.45)),
        )
        .into_any_element()
}

/// 水平滚动条：内容宽于视口且未开启软换行时显示在底部。
pub(crate) fn render_horizontal_scrollbar(
    state_entity: &Entity<CodeEditorState>,
    _cx: &mut App,
    theme: &gpui::component::Theme,
    minimap_width: Pixels,
    char_width: Pixels,
) -> Option<gpui::AnyElement> {
    let state = state_entity.read(_cx);
    if state.soft_wrap {
        return None;
    }
    let frame = state.frame;
    let viewport_width = f32::from(frame.viewport.width).max(1.0);
    let content_width =
        (state.max_line_columns() as f32 * f32::from(char_width).max(1.0)).max(viewport_width);
    if content_width <= viewport_width + 0.5 {
        return None;
    }
    let scroll_left = f32::from(state.scroll_left);
    let bar = qraft_editor::scrollbar(scroll_left, viewport_width, content_width, 0.08);
    let thumb_left = bar.thumb_start * viewport_width;
    let thumb_width = (bar.thumb_len * viewport_width).max(16.0);
    let max_scroll = (content_width - viewport_width).max(0.0);
    let bounds: Rc<RefCell<Option<Bounds<Pixels>>>> = Rc::new(RefCell::new(None));
    let bounds_setup = bounds.clone();
    let bounds_down = bounds.clone();
    let bounds_move = bounds.clone();
    let entity_down = state_entity.clone();
    let entity_move = state_entity.clone();
    let update_scroll = move |entity: &Entity<CodeEditorState>,
                              bounds: &Rc<RefCell<Option<Bounds<Pixels>>>>,
                              x: Pixels,
                              cx: &mut App| {
        let Some(track) = *bounds.borrow() else {
            return;
        };
        let fraction =
            (f32::from(x - track.left()) / f32::from(track.size.width).max(1.0)).clamp(0.0, 1.0);
        let target = (fraction * content_width - viewport_width * 0.5).clamp(0.0, max_scroll);
        entity.update(cx, |state, cx| {
            state.scroll_left = px(target);
            state.clamp_scroll();
            cx.notify();
        });
    };
    let down_handler = update_scroll;
    let move_handler = update_scroll;
    Some(
        div()
            .id(gpui::SharedString::from(format!(
                "editor-hscroll-{}",
                state_entity.entity_id()
            )))
            .absolute()
            .left(px(f32::from(frame.gutter_width)))
            .right(minimap_width)
            .bottom_0()
            .h(px(10.))
            .occlude()
            .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
                cx.stop_propagation();
                down_handler(&entity_down, &bounds_down, event.position.x, cx);
            })
            .on_mouse_move(move |event, _window, cx| {
                if event.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                cx.stop_propagation();
                move_handler(&entity_move, &bounds_move, event.position.x, cx);
            })
            .child(
                gpui::canvas(
                    move |bounds, _window, _cx| {
                        *bounds_setup.borrow_mut() = Some(bounds);
                    },
                    |_bounds, (), _window, _cx| {},
                )
                .absolute()
                .inset_0(),
            )
            .child(
                div()
                    .absolute()
                    .left(px(thumb_left))
                    .bottom(px(2.))
                    .w(px(thumb_width))
                    .h(px(6.))
                    .rounded(px(3.))
                    .bg(theme.muted_foreground.opacity(0.45)),
            )
            .into_any_element(),
    )
}

/// 概览标尺（Overview Ruler）：在滚动条内侧绘制选区、查找命中与范围装饰标记。
pub(crate) fn render_overview_ruler(
    state_entity: &Entity<CodeEditorState>,
    _cx: &mut App,
    theme: &gpui::component::Theme,
    minimap_width: Pixels,
) -> gpui::AnyElement {
    let paint_state = state_entity.clone();
    let theme = theme.clone();
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .right(minimap_width + px(12.))
        .w(px(10.))
        .child(
            gpui::canvas(
                |_bounds, _window, _cx| {},
                move |bounds, (), window, cx| {
                    let state = paint_state.read(cx);
                    let height = f32::from(bounds.size.height);
                    let width = f32::from(bounds.size.width);
                    if height <= 1.0 || width <= 1.0 {
                        return;
                    }
                    let inner = state.model.borrow();
                    let document = inner.text.document();
                    let line_count = document.line_count().max(1) as f32;
                    let line_y = |line: usize| (line as f32 / line_count) * height;
                    let mut paint = |y: f32, h: f32, w: f32, x: f32, color: Hsla| {
                        let rect = Bounds::new(
                            Point::new(bounds.left() + px(x), bounds.top() + px(y)),
                            gpui::size(px(w), px(h.max(1.0))),
                        );
                        window.paint_quad(gpui::fill(rect, color));
                    };
                    for selection in &state.selections {
                        if selection.is_empty() {
                            continue;
                        }
                        let (start, end) = (selection.start(), selection.end());
                        let y = line_y(start.line);
                        let bottom = line_y((end.line + 1).min(line_count as usize));
                        paint(
                            y,
                            (bottom - y).max(2.0),
                            width - 4.0,
                            2.0,
                            theme.primary.opacity(0.38),
                        );
                    }
                    for diagnostic in &state.diagnostics {
                        let range = &diagnostic.range;
                        let start = document
                            .byte_offset_to_position_with_eol(range.start, inner.text.eol());
                        let end =
                            document.byte_offset_to_position_with_eol(range.end, inner.text.eol());
                        let y = line_y(start.line);
                        let bottom = line_y((end.line + 1).min(line_count as usize));
                        let color = match diagnostic.severity {
                            super::DiagnosticSeverity::Error => theme.danger,
                            super::DiagnosticSeverity::Warning => theme.warning,
                            super::DiagnosticSeverity::Information => theme.primary,
                            super::DiagnosticSeverity::Hint => theme.muted_foreground,
                        };
                        paint(y, (bottom - y).max(2.0), 4.0, 3.0, color);
                    }
                    for decoration in state.range_decorations.values().flatten() {
                        let Some(color) = decoration.color() else {
                            continue;
                        };
                        let range = decoration.range();
                        let start = document
                            .byte_offset_to_position_with_eol(range.start, inner.text.eol());
                        let end =
                            document.byte_offset_to_position_with_eol(range.end, inner.text.eol());
                        let y = line_y(start.line);
                        let bottom = line_y((end.line + 1).min(line_count as usize));
                        paint(y, (bottom - y).max(2.0), 4.0, 3.0, color);
                    }
                    if state.find.open {
                        for (index, matched) in state.find.matches.iter().take(2000).enumerate() {
                            let y = line_y(matched.start.line);
                            let current = state.find.current == Some(index);
                            paint(
                                y,
                                2.0,
                                if current { width - 2.0 } else { width - 5.0 },
                                if current { 1.0 } else { 2.5 },
                                theme.primary.opacity(if current { 0.95 } else { 0.45 }),
                            );
                        }
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
        .into_any_element()
}

pub(crate) fn render_minimap(
    state_entity: &Entity<CodeEditorState>,
    _cx: &mut App,
    theme: &gpui::component::Theme,
    minimap_width: Pixels,
) -> gpui::AnyElement {
    let theme = theme.clone();
    let bounds: Rc<RefCell<Option<Bounds<Pixels>>>> = Rc::new(RefCell::new(None));
    let bounds_setup = bounds.clone();
    let bounds_down = bounds.clone();
    let bounds_move = bounds.clone();
    let paint_state = state_entity.clone();
    let down_state = state_entity.clone();
    let move_state = state_entity.clone();
    div()
        .id(gpui::SharedString::from(format!(
            "editor-minimap-{}",
            state_entity.entity_id()
        )))
        .absolute()
        .top_0()
        .bottom_0()
        .right_0()
        .w(minimap_width)
        .overflow_hidden()
        .bg(theme.background)
        .border_l_1()
        .border_color(theme.border)
        .cursor_pointer()
        .occlude()
        .on_mouse_down(MouseButton::Left, move |event, _window, cx| {
            cx.stop_propagation();
            let Some(area) = *bounds_down.borrow() else {
                return;
            };
            let fraction = (f32::from(event.position.y - area.top())
                / f32::from(area.size.height).max(1.0))
            .clamp(0.0, 1.0);
            down_state.update(cx, |state, cx| state.scroll_minimap_to(fraction, cx));
        })
        .on_mouse_move(move |event, _window, cx| {
            if event.pressed_button != Some(MouseButton::Left) {
                return;
            }
            cx.stop_propagation();
            let Some(area) = *bounds_move.borrow() else {
                return;
            };
            let fraction = (f32::from(event.position.y - area.top())
                / f32::from(area.size.height).max(1.0))
            .clamp(0.0, 1.0);
            move_state.update(cx, |state, cx| state.scroll_minimap_to(fraction, cx));
        })
        .child(
            gpui::canvas(
                move |bounds, _window, _cx| {
                    *bounds_setup.borrow_mut() = Some(bounds);
                },
                move |bounds, (), window, cx| {
                    let state = paint_state.read(cx);
                    let height = f32::from(bounds.size.height);
                    let width = f32::from(bounds.size.width);
                    if height <= 1.0 || width <= 1.0 {
                        return;
                    }
                    let rows = ((height / 3.0).floor() as usize).max(1);
                    let (sampled, view_lines, scroll_top, frame, total_lines) = {
                        let inner = state.model.borrow();
                        let line_count = inner.text.document().line_count();
                        (
                            qraft_editor::minimap::sample_lines(line_count, rows),
                            state.folding.view_line_count().max(1),
                            f32::from(state.scroll_top),
                            state.frame,
                            line_count as f32,
                        )
                    };
                    let bar_color = cx.theme().muted_foreground.opacity(0.38);
                    let comment_color = cx.theme().muted_foreground.opacity(0.20);
                    let max_bar_width = (width - 10.0).max(2.0);
                    let row_height = (height / rows as f32).max(1.0);
                    for (row, line) in sampled.into_iter().enumerate() {
                        let text = {
                            let inner = state.model.borrow();
                            inner.text.document().line(line).to_string()
                        };
                        let trimmed = text.trim();
                        if trimmed.is_empty() {
                            continue;
                        }
                        let indent = text
                            .chars()
                            .take_while(|ch| *ch == ' ' || *ch == '\t')
                            .count();
                        let chars = text.chars().count().saturating_sub(indent);
                        let x = (6.0 + indent as f32 * 1.1).min(width - 2.0);
                        let bar_width = ((chars as f32 / 80.0) * max_bar_width)
                            .clamp(1.5, max_bar_width)
                            .min(width - x);
                        let y = bounds.top() + px((row as f32 * row_height).min(height - 1.0));
                        let color = if trimmed.starts_with("//") || trimmed.starts_with('#') {
                            comment_color
                        } else {
                            bar_color
                        };
                        let rect = Bounds::new(
                            Point::new(bounds.left() + px(x), y),
                            gpui::size(px(bar_width), px(1.5)),
                        );
                        window.paint_quad(gpui::fill(rect, color));
                    }
                    let line_height = f32::from(frame.line_height).max(1.0);
                    let viewport_height = f32::from(frame.viewport.height).max(1.0);
                    let window_rect = qraft_editor::minimap::viewport_window(
                        scroll_top,
                        line_height,
                        viewport_height,
                        view_lines,
                    );
                    let rect = Bounds::new(
                        Point::new(bounds.left(), bounds.top() + px(window_rect.top * height)),
                        gpui::size(
                            bounds.size.width,
                            px((window_rect.height * height).max(8.0)),
                        ),
                    );
                    window.paint_quad(gpui::fill(rect, cx.theme().primary.opacity(0.16)));
                    let total_lines = total_lines.max(1.0);
                    for selection in &state.selections {
                        if selection.is_empty() {
                            continue;
                        }
                        let (start, end) = (selection.start(), selection.end());
                        let y = bounds.top() + px(start.line as f32 / total_lines * height);
                        let bottom =
                            bounds.top() + px((end.line + 1) as f32 / total_lines * height);
                        let band = Bounds::new(
                            Point::new(bounds.left() + px(2.0), y),
                            gpui::size(
                                px((width - 4.0).max(2.0)),
                                px(f32::from(bottom - y).max(2.0)),
                            ),
                        );
                        window.paint_quad(gpui::fill(band, cx.theme().primary.opacity(0.20)));
                    }
                    if state.find.open {
                        for (index, matched) in state.find.matches.iter().take(2000).enumerate() {
                            let y =
                                bounds.top() + px(matched.start.line as f32 / total_lines * height);
                            let current = state.find.current == Some(index);
                            let mark = Bounds::new(
                                Point::new(bounds.left() + px(1.0), y),
                                gpui::size(
                                    px(if current { width - 2.0 } else { width - 6.0 }),
                                    px(2.0),
                                ),
                            );
                            window.paint_quad(gpui::fill(
                                mark,
                                cx.theme().primary.opacity(if current { 0.9 } else { 0.45 }),
                            ));
                        }
                    }
                },
            )
            .absolute()
            .inset_0(),
        )
        .into_any_element()
}
