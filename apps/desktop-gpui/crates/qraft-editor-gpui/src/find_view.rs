//! 查找/替换浮层的渲染实现。
//!
//! 视觉与布局对齐 rscode `workbench/find_widget.rs`（findWidget.css）：
//! 顶部右侧浮层、圆角边框与投影、左侧替换折叠箭头、输入框内嵌选项开关、
//! `3 of 7` 匹配计数、上下跳转/关闭与替换/全部替换按钮。

use gpui::component::Icon;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Entity, Hsla, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ParentElement, Pixels, SharedString, Styled, div, px, rems,
};

use super::CodeEditorState;
use super::find::{FindFocus, FindLabels, FindSnapshot};

const PANEL_WIDTH: f32 = 419.;
const MIN_PANEL_WIDTH: f32 = 312.;
const FIELD_HEIGHT: f32 = 25.;
const ROW_GAP: f32 = 4.;
const ACTION_SIZE: f32 = 22.;
const COUNT_WIDTH: f32 = 69.;
const FONT_SIZE: f32 = 13.;

#[derive(Clone, Copy)]
enum FindAction {
    Previous,
    Next,
    Close,
    ReplaceOne,
    ReplaceAll,
    ToggleOption(u8),
    ToggleReplace,
    ToggleInSelection,
    FocusQuery,
    FocusReplace,
}

struct FindViewState {
    snapshot: FindSnapshot,
    labels: FindLabels,
    focus: FindFocus,
    query_cursor: usize,
    replacement_cursor: usize,
    select_all: bool,
    editable: bool,
    has_selection: bool,
    input_focused: bool,
    width: f32,
    max_width: f32,
}

pub(crate) fn render_find_bar(
    state_entity: &Entity<CodeEditorState>,
    cx: &mut App,
    theme: &gpui::component::Theme,
    minimap_width: Pixels,
    labels_override: Option<&FindLabels>,
) -> Option<AnyElement> {
    let view = {
        let state = state_entity.read(cx);
        if !state.find.open {
            return None;
        }
        let available = f32::from(state.frame.viewport.width) + f32::from(state.frame.gutter_width);
        let max_width = (available - 28.).max(220.);
        let min_width = MIN_PANEL_WIDTH.min(max_width);
        let width = state
            .find
            .resized_width
            .unwrap_or(PANEL_WIDTH)
            .clamp(min_width, max_width);
        FindViewState {
            snapshot: state.find_snapshot(),
            labels: labels_override
                .cloned()
                .unwrap_or_else(|| state.find.labels.clone()),
            focus: state.find.focus,
            query_cursor: state.find.query_cursor,
            replacement_cursor: state.find.replacement_cursor,
            select_all: state.find.select_all,
            editable: state.editable(),
            has_selection: !state.primary_selection().is_empty(),
            input_focused: state.find.input_focused,
            width,
            max_width,
        }
    };

    let snapshot = &view.snapshot;
    let has_query = !snapshot.query.is_empty();
    let has_matches = snapshot.match_count > 0;
    let expanded = snapshot.replace_mode && view.editable;
    let field_width = (view.width - 26. - 4. - COUNT_WIDTH - ACTION_SIZE * 4. - 5.).max(120.);

    let query_focused = view.input_focused && view.focus == FindFocus::Query;
    let replace_focused = view.input_focused && view.focus == FindFocus::Replacement;

    let find_field = input_box(
        state_entity,
        theme,
        field_width,
        input_text(
            &snapshot.query,
            view.labels.search.as_ref(),
            query_focused,
            view.query_cursor,
            query_focused && view.select_all,
            theme,
        ),
        FindAction::FocusQuery,
        query_focused,
        vec![
            option_toggle(
                state_entity,
                theme,
                format!("editor-find-case-{}", state_entity.entity_id()),
                "icons/case-sensitive.svg",
                0,
                snapshot.case_sensitive,
            ),
            option_toggle(
                state_entity,
                theme,
                format!("editor-find-word-{}", state_entity.entity_id()),
                "icons/whole-word.svg",
                1,
                snapshot.whole_word,
            ),
            option_toggle(
                state_entity,
                theme,
                format!("editor-find-regex-{}", state_entity.entity_id()),
                "icons/regex.svg",
                2,
                snapshot.regex,
            ),
        ],
    );

    let count_color = if snapshot.error.is_some() || (has_query && !has_matches) {
        theme.danger
    } else {
        theme.foreground
    };
    let count_label = if snapshot.error.is_some() || !has_query {
        String::new()
    } else if has_matches {
        let current = snapshot.current.unwrap_or(0).min(snapshot.match_count - 1) + 1;
        view.labels
            .match_count
            .replace("{current}", &current.to_string())
            .replace("{total}", &snapshot.match_count.to_string())
    } else {
        view.labels.no_results.to_string()
    };
    let count = div()
        .flex_none()
        .w(px(COUNT_WIDTH))
        .h(px(FIELD_HEIGHT))
        .flex()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(rems(12.0 / 15.0))
        .text_color(count_color)
        .child(count_label);

    let find_row = div()
        .flex()
        .items_center()
        .h(px(FIELD_HEIGHT))
        .gap(px(1.))
        .child(find_field)
        .child(count)
        .child(icon_button(
            state_entity,
            theme,
            format!("editor-find-prev-{}", state_entity.entity_id()),
            "icons/arrow-up.svg",
            FindAction::Previous,
            has_matches,
            false,
        ))
        .child(icon_button(
            state_entity,
            theme,
            format!("editor-find-next-{}", state_entity.entity_id()),
            "icons/arrow-down.svg",
            FindAction::Next,
            has_matches,
            false,
        ))
        .child(icon_button(
            state_entity,
            theme,
            format!("editor-find-selection-{}", state_entity.entity_id()),
            "icons/scan-search.svg",
            FindAction::ToggleInSelection,
            snapshot.in_selection || view.has_selection,
            snapshot.in_selection,
        ))
        .child(icon_button(
            state_entity,
            theme,
            format!("editor-find-close-{}", state_entity.entity_id()),
            "icons/x.svg",
            FindAction::Close,
            true,
            false,
        ));

    let mut bar = div()
        .id(SharedString::from(format!(
            "editor-find-bar-{}",
            state_entity.entity_id()
        )))
        .absolute()
        .top(px(4.))
        .right(minimap_width + px(14.))
        .w(px(view.width))
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(px(8.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover)
        .font_family(theme.font_family.clone())
        .text_size(rems(FONT_SIZE / 15.0))
        .line_height(px(19.))
        .text_color(theme.foreground)
        .pl(px(26.))
        .pr(px(4.))
        .pt(px(3.))
        .pb(px(4.))
        .shadow(vec![
            gpui::BoxShadow::new(px(0.), px(2.), gpui::black().opacity(0.24)).blur_radius(px(6.)),
        ])
        .occlude()
        .on_mouse_down(MouseButton::Left, |_event, _window, cx| {
            cx.stop_propagation();
        });

    if view.editable {
        let icon = if expanded {
            "icons/chevron-down.svg"
        } else {
            "icons/chevron-right.svg"
        };
        bar = bar.child(
            div()
                .id(SharedString::from(format!(
                    "editor-find-replace-toggle-{}",
                    state_entity.entity_id()
                )))
                .absolute()
                .left(px(5.))
                .top(px(4.))
                .bottom(px(5.))
                .w(px(18.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .border_1()
                .border_color(if view.input_focused {
                    theme.primary.opacity(0.65)
                } else {
                    theme.border
                })
                .cursor_pointer()
                .hover(|style| style.bg(theme.foreground.opacity(0.08)))
                .on_mouse_down(MouseButton::Left, {
                    let entity = state_entity.clone();
                    move |_event, _window, cx| {
                        cx.stop_propagation();
                        entity.update(cx, |state, cx| state.toggle_replace_mode(cx));
                    }
                })
                .child(
                    Icon::empty()
                        .path(icon)
                        .size(px(15.))
                        .text_color(theme.foreground),
                ),
        );
    }

    if snapshot.replace_mode && !view.editable {
        // 只读编辑器仍展示查找栏，但不展开替换行（rscode `_isReplaceVisible`）。
    }

    let sash_dragging = {
        let state = state_entity.read(cx);
        state.find.sash_drag.is_some()
    };
    let sash_entity = state_entity.clone();
    let drag_entity = state_entity.clone();
    let release_entity = state_entity.clone();
    let sash_width = view.width;
    let max_sash_width = view.max_width;
    let min_sash_width = MIN_PANEL_WIDTH.min(max_sash_width);
    bar = bar.child(
        div()
            .id(SharedString::from(format!(
                "editor-find-sash-{}",
                state_entity.entity_id()
            )))
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .w(px(3.))
            .cursor_col_resize()
            .bg(if sash_dragging {
                theme.primary.opacity(0.7)
            } else {
                theme.border
            })
            .hover(move |style| style.bg(theme.primary.opacity(0.6)))
            .on_mouse_down(
                MouseButton::Left,
                move |event: &MouseDownEvent, _window, cx| {
                    cx.stop_propagation();
                    let click_count = event.click_count;
                    let pointer_x = f32::from(event.position.x);
                    sash_entity.update(cx, |state, cx| {
                        if click_count == 2 {
                            state.find.resized_width = None;
                            state.find.sash_drag = None;
                        } else {
                            state.find.sash_drag = Some((sash_width, pointer_x));
                        }
                        cx.notify();
                    });
                },
            )
            .when(sash_dragging, |sash| {
                sash.child(
                    gpui::canvas(
                        |_, _, _| (),
                        move |_, (), window, _| {
                            let moved = drag_entity.clone();
                            window.on_mouse_event(move |event: &MouseMoveEvent, _, _, cx| {
                                let pointer_x = f32::from(event.position.x);
                                moved.update(cx, |state, cx| {
                                    let Some((start_width, start_x)) = state.find.sash_drag else {
                                        return;
                                    };
                                    let width = (start_width + start_x - pointer_x)
                                        .clamp(min_sash_width, max_sash_width);
                                    state.find.resized_width = Some(width);
                                    cx.notify();
                                });
                            });
                            let released = release_entity.clone();
                            window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                                released.update(cx, |state, cx| {
                                    state.find.sash_drag = None;
                                    cx.notify();
                                });
                            });
                        },
                    )
                    .size_0(),
                )
            }),
    );

    bar = bar.child(find_row);

    if let Some(error) = snapshot.error.as_ref() {
        bar = bar.child(
            div()
                .mt(px(2.))
                .text_size(rems(12.0 / 15.0))
                .text_color(theme.danger)
                .child(error.clone()),
        );
    }

    if expanded {
        let replace_field = input_box(
            state_entity,
            theme,
            field_width,
            input_text(
                &snapshot.replacement,
                view.labels.replace.as_ref(),
                replace_focused,
                view.replacement_cursor,
                replace_focused && view.select_all,
                theme,
            ),
            FindAction::FocusReplace,
            replace_focused,
            vec![option_toggle(
                state_entity,
                theme,
                format!("editor-replace-case-{}", state_entity.entity_id()),
                "icons/case-upper.svg",
                3,
                snapshot.preserve_case,
            )],
        );
        let replace_row = div()
            .mt(px(ROW_GAP))
            .flex()
            .items_center()
            .h(px(FIELD_HEIGHT))
            .gap(px(1.))
            .child(replace_field)
            .child(icon_button(
                state_entity,
                theme,
                format!("editor-replace-one-{}", state_entity.entity_id()),
                "icons/replace.svg",
                FindAction::ReplaceOne,
                has_matches,
                false,
            ))
            .child(icon_button(
                state_entity,
                theme,
                format!("editor-replace-all-{}", state_entity.entity_id()),
                "icons/replace-all.svg",
                FindAction::ReplaceAll,
                has_matches,
                false,
            ));
        bar = bar.child(replace_row);
    }

    Some(bar.into_any_element())
}

fn input_box(
    state_entity: &Entity<CodeEditorState>,
    theme: &gpui::component::Theme,
    width: f32,
    content: AnyElement,
    focus_action: FindAction,
    focused: bool,
    controls: Vec<AnyElement>,
) -> AnyElement {
    let entity = state_entity.clone();
    div()
        .flex_none()
        .w(px(width))
        .h(px(FIELD_HEIGHT))
        .flex()
        .items_center()
        .overflow_hidden()
        .rounded(px(2.))
        .border_1()
        .border_color(if focused {
            theme.primary.opacity(0.75)
        } else {
            theme.border
        })
        .bg(theme.background)
        .on_mouse_down(MouseButton::Left, move |_event, _window, cx| {
            cx.stop_propagation();
            entity.update(cx, |state, cx| match focus_action {
                FindAction::FocusReplace => state.focus_find_field(true, cx),
                _ => state.focus_find_field(false, cx),
            });
        })
        .child(
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .overflow_hidden()
                .pl(px(6.))
                .pr(px(2.))
                .child(content),
        )
        .children(controls)
        .into_any_element()
}

fn input_text(
    text: &str,
    placeholder: &str,
    focused: bool,
    cursor: usize,
    select_all: bool,
    theme: &gpui::component::Theme,
) -> AnyElement {
    let mut row = div()
        .flex()
        .items_center()
        .min_w_0()
        .h_full()
        .whitespace_nowrap()
        .overflow_hidden();
    if text.is_empty() {
        if focused {
            row = row.child(caret(theme.foreground));
        }
        row = row.child(
            div()
                .text_color(theme.muted_foreground.opacity(0.8))
                .child(placeholder.to_string()),
        );
        return row.into_any_element();
    }
    if focused && select_all {
        return row
            .child(
                div()
                    .rounded(px(2.))
                    .bg(theme.primary.opacity(0.35))
                    .px(px(1.))
                    .child(text.to_string()),
            )
            .into_any_element();
    }
    let mut cursor = cursor.min(text.len());
    while cursor > 0 && !text.is_char_boundary(cursor) {
        cursor -= 1;
    }
    let (before, after) = text.split_at(cursor);
    if !before.is_empty() {
        row = row.child(before.to_string());
    }
    if focused {
        row = row.child(caret(theme.foreground));
    }
    if !after.is_empty() {
        row = row.child(after.to_string());
    }
    row.into_any_element()
}

fn caret(color: Hsla) -> AnyElement {
    div()
        .flex_none()
        .w(px(1.))
        .h(px(15.))
        .bg(color)
        .into_any_element()
}

fn option_toggle(
    state_entity: &Entity<CodeEditorState>,
    theme: &gpui::component::Theme,
    id: String,
    icon: &'static str,
    which: u8,
    active: bool,
) -> AnyElement {
    let entity = state_entity.clone();
    let color = if active {
        theme.foreground
    } else {
        theme.muted_foreground
    };
    let mut toggle = div()
        .id(SharedString::from(id))
        .flex_none()
        .ml(px(1.))
        .flex()
        .items_center()
        .justify_center()
        .w(px(20.))
        .h(px(20.))
        .rounded(px(3.))
        .border_1()
        .border_color(if active {
            theme.primary.opacity(0.65)
        } else {
            gpui::transparent_black()
        })
        .text_color(color)
        .cursor_pointer()
        .on_mouse_down(MouseButton::Left, move |_event, _window, cx| {
            cx.stop_propagation();
            entity.update(cx, |state, cx| state.toggle_find_option(which, cx));
        });
    if active {
        toggle = toggle.bg(theme.primary.opacity(0.22));
    } else {
        toggle = toggle.hover(|style| style.bg(theme.foreground.opacity(0.08)));
    }
    toggle
        .child(Icon::empty().path(icon).size(px(15.)).text_color(color))
        .into_any_element()
}

fn icon_button(
    state_entity: &Entity<CodeEditorState>,
    theme: &gpui::component::Theme,
    id: String,
    icon: &'static str,
    action: FindAction,
    enabled: bool,
    active: bool,
) -> AnyElement {
    let entity = state_entity.clone();
    let color = if enabled {
        theme.foreground
    } else {
        theme.muted_foreground.opacity(0.45)
    };
    let mut button = div()
        .id(SharedString::from(id))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .w(px(ACTION_SIZE))
        .h(px(ACTION_SIZE))
        .rounded(px(5.))
        .border_1()
        .border_color(gpui::transparent_black());
    if active {
        button = button.bg(theme.primary.opacity(0.22));
    }
    if enabled {
        button = button.cursor_pointer().hover(|style| {
            style
                .bg(theme.foreground.opacity(0.1))
                .border_color(theme.border)
        });
    }
    let mut button = button
        .on_mouse_down(MouseButton::Left, move |_event, _window, cx| {
            cx.stop_propagation();
            if !enabled {
                return;
            }
            entity.update(cx, |state, cx| {
                if !matches!(action, FindAction::Close) {
                    state.find.input_focused = true;
                }
                match action {
                    FindAction::Previous => state.find_step(false, cx),
                    FindAction::Next => state.find_step(true, cx),
                    FindAction::Close => state.close_find(cx),
                    FindAction::ReplaceOne => state.replace_current_find(cx),
                    FindAction::ReplaceAll => state.replace_all_find(cx),
                    FindAction::ToggleOption(which) => state.toggle_find_option(which, cx),
                    FindAction::ToggleReplace => state.toggle_replace_mode(cx),
                    FindAction::ToggleInSelection => state.toggle_find_in_selection(cx),
                    FindAction::FocusQuery => state.focus_find_field(false, cx),
                    FindAction::FocusReplace => state.focus_find_field(true, cx),
                }
            });
        })
        .child(Icon::empty().path(icon).size(px(15.)).text_color(color));
    if !enabled {
        button = button.opacity(0.55);
    }
    button.into_any_element()
}
