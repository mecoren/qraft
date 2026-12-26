//! 编辑器叠加层渲染：吸顶滚动、滚动条与 minimap。

use std::cell::RefCell;
use std::rc::Rc;

use gpui::component::ActiveTheme as _;
use gpui::{
    App, Bounds, Entity, Hsla, InteractiveElement, IntoElement, MouseButton, ParentElement, Pixels,
    Point, Styled, TestSupportExt as _, div, px,
};

use super::{CodeEditorState, DiagnosticSeverity};

/// minimap 字形横向 run（由 `MinimapImage` 逐像素扫描合并）。
#[derive(Clone, Copy)]
pub(crate) struct MinimapGlyphRun {
    pub(crate) x: u8,
    pub(crate) y: u8,
    pub(crate) len: u8,
    pub(crate) alpha: u8,
}

/// minimap 采样行（按文档版本缓存，避免每帧逐行拷贝文本）。
pub(crate) struct MinimapRow {
    pub(crate) row: usize,
    pub(crate) indent: usize,
    pub(crate) chars: usize,
    /// 0 普通、1 注释、2 字符串、3 关键字。
    pub(crate) kind: u8,
    pub(crate) glyph_runs: Vec<MinimapGlyphRun>,
}

/// 用 `CharRenderer` / `MinimapImage` 为一行生成缩略字形横向 run。
fn minimap_glyph_runs(
    renderer: &qraft_editor::minimap::CharRenderer,
    text: &str,
    width: usize,
) -> Vec<MinimapGlyphRun> {
    let height = renderer.char_height();
    if width == 0 || height == 0 || text.is_empty() {
        return Vec::new();
    }
    let mut image = qraft_editor::minimap::MinimapImage::new(width, height, [0, 0, 0, 255]);
    let style = qraft_editor::minimap::LineStyle {
        renderer,
        render_characters: true,
        background: [0, 0, 0],
        background_alpha: 255,
        foreground_alpha: 255,
        use_lighter_font: false,
        font_scale: 1,
        char_width: renderer.char_width(),
        minimap_line_height: height as f64,
        tab_size: 4,
    };
    qraft_editor::minimap::render_line(
        &mut image,
        &style,
        0,
        text,
        &[(text.len().saturating_add(1), [255, 255, 255])],
    );
    let mut runs = Vec::new();
    for y in 0..height {
        let mut x = 0usize;
        while x < width {
            let alpha = image.data[(y * width + x) * 4];
            if alpha <= 24 {
                x += 1;
                continue;
            }
            let start = x;
            let mut max_alpha = alpha;
            x += 1;
            while x < width {
                let next = image.data[(y * width + x) * 4];
                if next <= 24 {
                    break;
                }
                max_alpha = max_alpha.max(next);
                x += 1;
            }
            if let (Ok(x0), Ok(y0), Ok(len)) = (
                u8::try_from(start),
                u8::try_from(y),
                u8::try_from(x - start),
            ) {
                runs.push(MinimapGlyphRun {
                    x: x0,
                    y: y0,
                    len,
                    alpha: max_alpha,
                });
            }
        }
    }
    runs
}

fn minimap_row_indent(text: &str) -> usize {
    text.chars()
        .take_while(|ch| *ch == ' ' || *ch == '\t')
        .map(|ch| if ch == '\t' { 4 } else { 1 })
        .sum()
}

fn minimap_row_kind(trimmed: &str) -> u8 {
    if trimmed.starts_with("//")
        || trimmed.starts_with('#')
        || trimmed.starts_with("/*")
        || trimmed.starts_with('*')
    {
        return 1;
    }
    if trimmed.starts_with('"') || trimmed.starts_with('\'') || trimmed.starts_with('`') {
        return 2;
    }
    let first_word = trimmed
        .split(|ch: char| !ch.is_alphanumeric() && ch != '_')
        .next()
        .unwrap_or_default();
    if matches!(
        first_word,
        "fn" | "let"
            | "pub"
            | "struct"
            | "enum"
            | "impl"
            | "use"
            | "mod"
            | "const"
            | "static"
            | "if"
            | "else"
            | "for"
            | "while"
            | "match"
            | "return"
            | "class"
            | "def"
            | "import"
            | "function"
            | "var"
            | "async"
            | "await"
    ) {
        3
    } else {
        0
    }
}

pub(crate) fn render_sticky_scroll(
    state_entity: &Entity<CodeEditorState>,
    cx: &mut App,
    theme: &gpui::component::Theme,
    gutter_width: Pixels,
    minimap_width: Pixels,
    line_height: Pixels,
    top_model_line: usize,
) -> Option<gpui::AnyElement> {
    let (headers, model, font_size) = {
        let state = state_entity.read(cx);
        let model = state.model.clone();
        let inner = model.borrow();
        let document = inner.text.document();
        let lines = document.lines();
        let tab_size = inner.tab_size;
        let ranges: Vec<(usize, usize)> = state
            .folding
            .regions
            .ranges()
            .iter()
            .map(|range| (range.start, range.end))
            .collect();
        let section_headers = state.section_headers();
        let scoped = qraft_editor::enclosing_section_headers(
            &section_headers,
            |header| {
                ranges
                    .iter()
                    .filter(|(start, _)| *start == header.start.line)
                    .map(|(_, end)| *end)
                    .max()
                    .unwrap_or(header.end.line)
            },
            top_model_line,
            3,
        );
        let header_lines: Vec<usize> = if scoped.is_empty() {
            state.sticky_scope_headers(top_model_line)
        } else {
            scoped.into_iter().map(|header| header.start.line).collect()
        };
        let texts: Vec<(usize, String)> = header_lines
            .into_iter()
            .filter_map(|line| {
                lines
                    .get(line)
                    .map(|text| (line, qraft_editor::expand_tabs(text.trim_end(), tab_size)))
            })
            .collect();
        (texts, model.clone(), f32::from(line_height) / 1.5)
    };
    if headers.is_empty() {
        return None;
    }
    let mut container = div()
        .id("editor-sticky-scroll")
        .test_support()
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
        .shadow(vec![
            gpui::BoxShadow::new(px(0.), px(2.), theme.foreground.opacity(0.10))
                .blur_radius(px(3.)),
        ])
        .occlude();
    let last_index = headers.len().saturating_sub(1);
    for (index, (line, text)) in headers.into_iter().enumerate() {
        let tokens = model.line_tokens_shared(line);
        let runs: Vec<(std::ops::Range<usize>, gpui::HighlightStyle)> = tokens
            .tokens
            .iter()
            .filter_map(|token| {
                let start = token.start.min(text.len());
                let end = token.end.min(text.len());
                (start < end).then(|| {
                    (
                        start..end,
                        super::render::token_highlight(token.kind, theme),
                    )
                })
            })
            .collect();
        let row_state = state_entity.clone();
        container = container.child(
            div()
                .h(line_height)
                .px(px(4.))
                .overflow_hidden()
                .whitespace_nowrap()
                .text_size(px(font_size))
                .line_height(line_height)
                .text_color(if index == last_index {
                    theme.foreground
                } else {
                    theme.muted_foreground
                })
                .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                    cx.stop_propagation();
                    row_state.update(cx, |state, cx| state.scroll_to_line(line, cx));
                })
                .child(gpui::StyledText::new(text).with_highlights(runs)),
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
    let track_hover = theme.foreground.opacity(0.045);
    let thumb_color = theme.muted_foreground.opacity(0.45);
    let thumb_hover = theme.muted_foreground.opacity(0.72);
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
        .hover(move |style| style.bg(track_hover))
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
                .id(gpui::SharedString::from(format!(
                    "editor-vthumb-{}",
                    state_entity.entity_id()
                )))
                .absolute()
                .top(px(thumb_top))
                .right(px(2.))
                .w(px(6.))
                .h(px(thumb_height))
                .rounded(px(3.))
                .cursor_pointer()
                .bg(thumb_color)
                .hover(move |style| style.right(px(1.)).w(px(8.)).bg(thumb_hover)),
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
    let track_hover = theme.foreground.opacity(0.045);
    let thumb_color = theme.muted_foreground.opacity(0.45);
    let thumb_hover = theme.muted_foreground.opacity(0.72);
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
            .hover(move |style| style.bg(track_hover))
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
                    .id(gpui::SharedString::from(format!(
                        "editor-hthumb-{}",
                        state_entity.entity_id()
                    )))
                    .absolute()
                    .left(px(thumb_left))
                    .bottom(px(2.))
                    .w(px(thumb_width))
                    .h(px(6.))
                    .rounded(px(3.))
                    .cursor_pointer()
                    .bg(thumb_color)
                    .hover(move |style| style.bottom(px(1.)).h(px(8.)).bg(thumb_hover)),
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
                    for decoration in &state.marker_decorations {
                        let y = line_y(decoration.start.line);
                        let bottom = line_y((decoration.end.line + 1).min(line_count as usize));
                        let color = if decoration.marker.severity & qraft_editor::markers::ERROR
                            != 0
                        {
                            theme.danger
                        } else if decoration.marker.severity & qraft_editor::markers::WARNING != 0 {
                            theme.warning
                        } else if decoration.marker.severity & qraft_editor::markers::INFO != 0 {
                            theme.primary
                        } else {
                            theme.muted_foreground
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
        .id("editor-minimap")
        .test_support()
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
                    let (view_lines, scroll_top, frame, version, fold_signature) = {
                        let inner = state.model.borrow();
                        let mut fold_hasher = std::collections::hash_map::DefaultHasher::new();
                        for range in state.folding.regions.ranges() {
                            if range.collapsed {
                                std::hash::Hash::hash(&(range.start, range.end), &mut fold_hasher);
                            }
                        }
                        (
                            state.view_line_count().max(1),
                            f32::from(state.scroll_top),
                            state.frame,
                            inner.text.version(),
                            std::hash::Hasher::finish(&fold_hasher),
                        )
                    };
                    {
                        let mut cache = state.minimap_cache.borrow_mut();
                        let stale = !matches!(
                            &*cache,
                            Some((cached_version, cached_rows, cached_views, cached_folds, _))
                                if *cached_version == version
                                    && *cached_rows == rows
                                    && *cached_views == view_lines
                                    && *cached_folds == fold_signature
                        );
                        if stale {
                            let inner = state.model.borrow();
                            let document = inner.text.document();
                            let sampled = qraft_editor::minimap::sample_lines(view_lines, rows);
                            let wrap_rows =
                                state.soft_wrap.then(|| state.wrap_rows(state.width_cols()));
                            let renderer = qraft_editor::minimap::CharRenderer::create(1);
                            let glyph_width = (width.floor() as usize).max(8);
                            let data = sampled
                                .into_iter()
                                .enumerate()
                                .filter_map(|(row, view_line)| {
                                    let model_line = wrap_rows
                                        .as_ref()
                                        .and_then(|rows| {
                                            rows.get(view_line).map(|row| row.model_line)
                                        })
                                        .or_else(|| {
                                            (!state.soft_wrap)
                                                .then(|| state.folding.model_line(view_line))
                                        })?;
                                    let text = document.line(model_line);
                                    let trimmed = text.trim_start();
                                    if trimmed.is_empty() {
                                        return None;
                                    }
                                    let indent = minimap_row_indent(text);
                                    Some(MinimapRow {
                                        row,
                                        indent,
                                        chars: text.chars().count().saturating_sub(indent),
                                        kind: minimap_row_kind(trimmed),
                                        glyph_runs: minimap_glyph_runs(
                                            &renderer,
                                            text.trim_end(),
                                            glyph_width,
                                        ),
                                    })
                                })
                                .collect();
                            *cache = Some((version, rows, view_lines, fold_signature, data));
                        }
                    }
                    let bar_color = cx.theme().muted_foreground.opacity(0.38);
                    let comment_color = cx.theme().muted_foreground.opacity(0.22);
                    let string_color = cx.theme().warning.opacity(0.42);
                    let keyword_color = cx.theme().primary.opacity(0.55);
                    let max_bar_width = (width - 10.0).max(2.0);
                    let row_height = (height / rows as f32).max(1.0);
                    {
                        let cache = state.minimap_cache.borrow();
                        if let Some((_, _, _, _, data)) = &*cache {
                            for entry in data {
                                let color = match entry.kind {
                                    1 => comment_color,
                                    2 => string_color,
                                    3 => keyword_color,
                                    _ => bar_color,
                                };
                                let row_y = (entry.row as f32 * row_height).min(height - 1.0);
                                if entry.glyph_runs.is_empty() {
                                    let x = (6.0 + entry.indent as f32 * 1.1).min(width - 2.0);
                                    let bar_width = ((entry.chars as f32 / 80.0) * max_bar_width)
                                        .clamp(1.5, max_bar_width)
                                        .min(width - x);
                                    let rect = Bounds::new(
                                        Point::new(bounds.left() + px(x), bounds.top() + px(row_y)),
                                        gpui::size(px(bar_width), px(1.5)),
                                    );
                                    window.paint_quad(gpui::fill(rect, color));
                                    continue;
                                }
                                let step_y = (row_height / 6.0).max(0.5);
                                for run in &entry.glyph_runs {
                                    let x = f32::from(run.x).min(width - 1.0);
                                    let y = (row_y + f32::from(run.y) * step_y).min(height - 1.0);
                                    let rect = Bounds::new(
                                        Point::new(bounds.left() + px(x), bounds.top() + px(y)),
                                        gpui::size(
                                            px(f32::from(run.len).min(width - x).max(1.0)),
                                            px(1.0),
                                        ),
                                    );
                                    window.paint_quad(gpui::fill(
                                        rect,
                                        color.opacity(f32::from(run.alpha) / 255.0),
                                    ));
                                }
                            }
                        }
                    }
                    // 区块标题在缩略图上的刻线标记。
                    {
                        let total_views = view_lines.max(1) as f32;
                        let theme = cx.theme();
                        let headers = state.section_headers();
                        for header in headers.iter().take(200) {
                            let view_line = state.view_line_for_position(header.start);
                            let y = bounds.top() + px(view_line as f32 / total_views * height);
                            window.paint_quad(gpui::fill(
                                Bounds::new(
                                    Point::new(bounds.left(), y),
                                    gpui::size(px(6.), px(1.)),
                                ),
                                theme.muted_foreground.opacity(0.6),
                            ));
                        }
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
                    window.paint_quad(gpui::fill(rect, cx.theme().primary.opacity(0.14)));
                    let border = cx.theme().primary.opacity(0.55);
                    let edge = px(1.0);
                    window.paint_quad(gpui::fill(
                        Bounds::new(rect.origin, gpui::size(rect.size.width, edge)),
                        border,
                    ));
                    window.paint_quad(gpui::fill(
                        Bounds::new(
                            Point::new(rect.origin.x, rect.origin.y + rect.size.height - edge),
                            gpui::size(rect.size.width, edge),
                        ),
                        border,
                    ));
                    window.paint_quad(gpui::fill(
                        Bounds::new(rect.origin, gpui::size(edge, rect.size.height)),
                        border,
                    ));
                    window.paint_quad(gpui::fill(
                        Bounds::new(
                            Point::new(rect.origin.x + rect.size.width - edge, rect.origin.y),
                            gpui::size(edge, rect.size.height),
                        ),
                        border,
                    ));
                    let total_lines = view_lines.max(1) as f32;
                    if !state.diagnostics.is_empty() {
                        let positions: Vec<(usize, DiagnosticSeverity)> = {
                            let inner = state.model.borrow();
                            let document = inner.text.document();
                            let eol = inner.text.eol();
                            state
                                .diagnostics
                                .iter()
                                .map(|diagnostic| {
                                    (
                                        document
                                            .byte_offset_to_position_with_eol(
                                                diagnostic.range.start,
                                                eol,
                                            )
                                            .line,
                                        diagnostic.severity,
                                    )
                                })
                                .collect()
                        };
                        for (line, severity) in positions {
                            let view_line =
                                state.view_line_for_position(qraft_editor::Position::new(line, 0));
                            let y = bounds.top() + px(view_line as f32 / total_lines * height);
                            let color = match severity {
                                DiagnosticSeverity::Error => cx.theme().danger,
                                DiagnosticSeverity::Warning => cx.theme().warning,
                                DiagnosticSeverity::Information => cx.theme().primary,
                                DiagnosticSeverity::Hint => cx.theme().muted_foreground,
                            };
                            let mark = Bounds::new(
                                Point::new(bounds.left() + px(1.0), y),
                                gpui::size(px(3.0), px(2.0)),
                            );
                            window.paint_quad(gpui::fill(mark, color));
                        }
                    }
                    for decoration in &state.marker_decorations {
                        let y =
                            bounds.top() + px(decoration.start.line as f32 / total_lines * height);
                        let color = if decoration.marker.severity & qraft_editor::markers::ERROR
                            != 0
                        {
                            cx.theme().danger
                        } else if decoration.marker.severity & qraft_editor::markers::WARNING != 0 {
                            cx.theme().warning
                        } else if decoration.marker.severity & qraft_editor::markers::INFO != 0 {
                            cx.theme().primary
                        } else {
                            cx.theme().muted_foreground
                        };
                        let mark = Bounds::new(
                            Point::new(bounds.left() + px(1.0), y),
                            gpui::size(px(3.0), px(2.0)),
                        );
                        window.paint_quad(gpui::fill(mark, color));
                    }
                    for selection in &state.selections {
                        if selection.is_empty() {
                            continue;
                        }
                        let (start, end) = (selection.start(), selection.end());
                        let start_view = state.view_line_for_position(start);
                        let end_view = state.view_line_for_position(end).max(start_view);
                        let y = bounds.top() + px(start_view as f32 / total_lines * height);
                        let bottom =
                            bounds.top() + px((end_view + 1) as f32 / total_lines * height);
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
                            let view_line = state.view_line_for_position(matched.start);
                            let y = bounds.top() + px(view_line as f32 / total_lines * height);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimap_glyph_runs_render_visible_code_glyphs() {
        let renderer = qraft_editor::minimap::CharRenderer::create(1);
        let runs = minimap_glyph_runs(&renderer, "fn main()", 64);
        assert!(!runs.is_empty());
        assert!(
            runs.iter()
                .all(|run| run.alpha > 0 && usize::from(run.x) < 64)
        );
        assert!(runs.iter().any(|run| run.x >= 8));
    }

    #[test]
    #[ignore = "release 基准，手动运行"]
    #[allow(clippy::print_stdout)]
    fn minimap_glyph_runs_benchmark() {
        use std::hint::black_box;
        let renderer = qraft_editor::minimap::CharRenderer::create(1);
        let lines: Vec<String> = (0..120)
            .map(|index| format!("    let value_{index} = compute_value({index}, \"text\");"))
            .collect();
        let start = std::time::Instant::now();
        for _ in 0..100 {
            for line in &lines {
                black_box(minimap_glyph_runs(&renderer, line, 64));
            }
        }
        println!(
            "minimap_glyph_runs: 120 lines x100 = {:?}",
            start.elapsed()
        );
    }

    #[test]
    fn minimap_rows_classify_comments_strings_and_keywords() {
        assert_eq!(minimap_row_kind("// note"), 1);
        assert_eq!(minimap_row_kind("\"text\""), 2);
        assert_eq!(minimap_row_kind("fn main() {"), 3);
        assert_eq!(minimap_row_kind("value + 1"), 0);
        assert_eq!(minimap_row_indent("    x"), 4);
        assert_eq!(minimap_row_indent("\tx"), 4);
    }
}
