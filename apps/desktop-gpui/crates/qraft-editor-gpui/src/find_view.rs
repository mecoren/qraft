//! 查找/替换浮层的渲染实现。

use gpui::{
    AnyElement, App, Context, Entity, Hsla, InteractiveElement, IntoElement, MouseButton,
    ParentElement, Pixels, SharedString, Styled, div, px,
};

use super::CodeEditorState;
use super::find::FindFocus;

pub(crate) fn render_find_bar(
    state_entity: &Entity<CodeEditorState>,
    cx: &mut App,
    theme: &gpui::component::Theme,
    minimap_width: Pixels,
) -> Option<AnyElement> {
    let (snapshot, focus, query, replacement) = {
        let state = state_entity.read(cx);
        if !state.find.open {
            return None;
        }
        (
            state.find_snapshot(),
            state.find.focus,
            state.find.query.clone(),
            state.find.replacement.clone(),
        )
    };
    let border = theme.border;
    let fg = theme.foreground;
    let muted = theme.muted_foreground;

    let mut query_row = div()
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(24.))
        .child(find_field(
            format!("editor-find-query-{}", state_entity.entity_id()),
            &query,
            focus == FindFocus::Query,
            fg,
            muted,
            border,
        ))
        .child(find_toggle(
            format!("editor-find-case-{}", state_entity.entity_id()),
            "Aa",
            0,
            snapshot.case_sensitive,
            state_entity,
            theme,
        ))
        .child(find_toggle(
            format!("editor-find-word-{}", state_entity.entity_id()),
            "W",
            1,
            snapshot.whole_word,
            state_entity,
            theme,
        ))
        .child(find_toggle(
            format!("editor-find-regex-{}", state_entity.entity_id()),
            ".*",
            2,
            snapshot.regex,
            state_entity,
            theme,
        ));

    if let Some(error) = &snapshot.error {
        query_row = query_row.child(
            div()
                .px(px(4.))
                .text_size(px(11.))
                .text_color(theme.danger)
                .child(error.clone()),
        );
    } else if !snapshot.query.is_empty() {
        let label = if snapshot.match_count == 0 {
            "0/0".to_string()
        } else {
            format!(
                "{}/{}",
                snapshot.current.unwrap_or(0).min(snapshot.match_count - 1) + 1,
                snapshot.match_count
            )
        };
        query_row = query_row.child(
            div()
                .px(px(4.))
                .text_size(px(11.))
                .text_color(muted)
                .child(label),
        );
    }

    query_row = query_row
        .child(find_action(
            format!("editor-find-prev-{}", state_entity.entity_id()),
            "↑",
            state_entity,
            muted,
            |state, cx| {
                state.find_step(false, cx);
            },
        ))
        .child(find_action(
            format!("editor-find-next-{}", state_entity.entity_id()),
            "↓",
            state_entity,
            muted,
            |state, cx| {
                state.find_step(true, cx);
            },
        ))
        .child(find_action(
            format!("editor-find-close-{}", state_entity.entity_id()),
            "×",
            state_entity,
            muted,
            |state, cx| {
                state.close_find(cx);
            },
        ));

    let mut bar = div()
        .id(SharedString::from(format!(
            "editor-find-bar-{}",
            state_entity.entity_id()
        )))
        .absolute()
        .top(px(6.))
        .right(minimap_width + px(16.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .p(px(6.))
        .rounded(px(6.))
        .border_1()
        .border_color(border)
        .bg(theme.popover)
        .text_size(px(12.))
        .text_color(fg)
        .occlude()
        .on_mouse_down(MouseButton::Left, |_event, _window, cx| {
            cx.stop_propagation();
        })
        .child(query_row);

    if snapshot.replace_mode {
        let replace_row = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .h(px(24.))
            .child(find_field(
                format!("editor-replace-field-{}", state_entity.entity_id()),
                &replacement,
                focus == FindFocus::Replacement,
                fg,
                muted,
                border,
            ))
            .child(find_action(
                format!("editor-replace-one-{}", state_entity.entity_id()),
                "Replace",
                state_entity,
                muted,
                |state, cx| {
                    state.replace_current_find(cx);
                },
            ))
            .child(find_action(
                format!("editor-replace-all-{}", state_entity.entity_id()),
                "All",
                state_entity,
                muted,
                |state, cx| {
                    state.replace_all_find(cx);
                },
            ));
        bar = bar.child(replace_row);
    }
    Some(bar.into_any_element())
}

fn find_field(
    id: String,
    text: &str,
    focused: bool,
    fg: Hsla,
    muted: Hsla,
    border: Hsla,
) -> AnyElement {
    let mut inner = div()
        .flex()
        .items_center()
        .text_color(if text.is_empty() { muted } else { fg })
        .whitespace_nowrap()
        .child(if text.is_empty() {
            "Search".to_string()
        } else {
            text.to_string()
        });
    if focused {
        inner = inner.child(div().w(px(1.)).h(px(14.)).bg(fg));
    }
    div()
        .id(SharedString::from(id))
        .min_w(px(150.))
        .max_w(px(260.))
        .h(px(22.))
        .flex()
        .items_center()
        .overflow_hidden()
        .px(px(5.))
        .rounded(px(4.))
        .border_1()
        .border_color(if focused { fg.opacity(0.5) } else { border })
        .child(inner)
        .into_any_element()
}

fn find_toggle(
    id: String,
    label: &'static str,
    which: u8,
    active: bool,
    state_entity: &Entity<CodeEditorState>,
    theme: &gpui::component::Theme,
) -> AnyElement {
    let entity = state_entity.clone();
    let mut chip = div()
        .id(SharedString::from(id))
        .h(px(22.))
        .px(px(5.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .cursor_pointer()
        .text_size(px(11.))
        .text_color(if active {
            theme.foreground
        } else {
            theme.muted_foreground
        });
    if active {
        chip = chip.bg(theme.primary.opacity(0.28));
    }
    chip.on_mouse_down(MouseButton::Left, move |_event, _window, cx| {
        cx.stop_propagation();
        entity.update(cx, |state, cx| state.toggle_find_option(which, cx));
    })
    .child(label)
    .into_any_element()
}

fn find_action(
    id: String,
    label: &'static str,
    state_entity: &Entity<CodeEditorState>,
    color: Hsla,
    action: fn(&mut CodeEditorState, &mut Context<CodeEditorState>),
) -> AnyElement {
    let entity = state_entity.clone();
    div()
        .id(SharedString::from(id))
        .h(px(22.))
        .px(px(5.))
        .flex()
        .items_center()
        .rounded(px(4.))
        .cursor_pointer()
        .text_size(px(11.))
        .text_color(color)
        .hover(|style| style.bg(color.opacity(0.12)))
        .on_mouse_down(MouseButton::Left, move |_event, _window, cx| {
            cx.stop_propagation();
            entity.update(cx, action);
        })
        .child(label)
        .into_any_element()
}
