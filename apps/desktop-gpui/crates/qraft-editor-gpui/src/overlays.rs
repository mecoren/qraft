//! 编辑器叠加层渲染：吸顶滚动、滚动条与 minimap。

use std::cell::RefCell;
use std::rc::Rc;

use gpui::component::ActiveTheme as _;
use gpui::{
    App, Bounds, Entity, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels,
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
    let content_height = view_lines * f32::from(line_height);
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
                    let (sampled, view_lines, scroll_top, frame) = {
                        let inner = state.model.borrow();
                        let line_count = inner.text.document().line_count();
                        (
                            qraft_editor::minimap::sample_lines(line_count, rows),
                            state.folding.view_line_count().max(1),
                            f32::from(state.scroll_top),
                            state.frame,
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
                },
            )
            .absolute()
            .inset_0(),
        )
        .into_any_element()
}
