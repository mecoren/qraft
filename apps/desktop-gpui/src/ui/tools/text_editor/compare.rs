//! 编辑器内文件对比视图（只读 diff，复用共享行级 diff 引擎）。
//!
//! 与 Tauri `FileCompareView` 的差异：不内嵌可编辑 Monaco，直接展示对齐后的
//! 差异行；需要编辑时切回各自 Tab。工具栏保留忽略空白/大小写/EOL、交换两侧、
//! 导出补丁。

use gpui::component::button::{Button, ButtonVariants};
use gpui::component::{ActiveTheme, Icon, Sizable};
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, Styled, div, px,
    uniform_list,
};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;
use crate::ui::tools::diff::{ROW_HEIGHT, RowPalette, render_row};

use super::TextEditorView;

pub(super) fn render(
    view: &TextEditorView,
    lang: Lang,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let Some(compare_id) = view.active_compare else {
        return div().into_any_element();
    };
    let (left_title, right_title) = view.compare_titles(compare_id);
    let Some((left_id, right_id)) = view.compare_ids(compare_id) else {
        return div().into_any_element();
    };
    let mut toolbar = div()
        .flex()
        .h(px(26.))
        .flex_shrink_0()
        .items_center()
        .gap(px(6.))
        .border_b_1()
        .border_color(theme.border)
        .px(px(8.))
        .text_size(gpui::rems(12.0 / 15.0))
        .child(
            Icon::empty()
                .path(crate::ui::icon_path("git-compare-arrows"))
                .size(px(13.))
                .text_color(theme.muted_foreground),
        )
        .child(
            Button::new("compare-open-left")
                .small()
                .ghost()
                .label(left_title)
                .tooltip(i18n::t(lang, "tools.text_compare.original_title"))
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.select_tab_id(left_id, window, cx);
                    }
                })),
        )
        .child(
            Icon::empty()
                .path(crate::ui::icon_path("chevron-right"))
                .size(px(10.))
                .text_color(theme.muted_foreground),
        )
        .child(
            Button::new("compare-open-right")
                .small()
                .ghost()
                .label(right_title)
                .tooltip(i18n::t(lang, "tools.text_compare.modified_title"))
                .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.select_tab_id(right_id, window, cx);
                    }
                })),
        );
    if let Some(diff) = view.compare_diff.as_ref() {
        toolbar = toolbar.child(
            div()
                .flex_shrink_0()
                .rounded(px(6.))
                .bg(theme.accent)
                .px(px(5.))
                .py(px(1.))
                .text_size(gpui::rems(12.0 / 15.0))
                .child(format!(
                    "+{} -{} ={}",
                    diff.stats.added, diff.stats.removed, diff.stats.unchanged
                )),
        );
    }
    toolbar = toolbar
        .child(div().flex_1())
        .child(compare_toggle(
            "compare-ignore-ws",
            "␣≠",
            view.compare_options.ignore_whitespace,
            i18n::t(lang, "tools.text_compare.ignore_whitespace"),
            cx,
            |view, cx| view.toggle_compare_option(0, cx),
        ))
        .child(compare_toggle(
            "compare-ignore-case",
            "Aa",
            view.compare_options.ignore_case,
            i18n::t(lang, "tools.text_compare.ignore_case"),
            cx,
            |view, cx| view.toggle_compare_option(1, cx),
        ))
        .child(compare_toggle(
            "compare-ignore-eol",
            "⇥≠",
            view.compare_options.ignore_eol,
            i18n::t(lang, "tools.text_compare.ignore_eol"),
            cx,
            |view, cx| view.toggle_compare_option(2, cx),
        ))
        .child(
            Button::new("compare-swap")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.text_compare.swap_sides"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.swap_compare(cx);
                    }
                })),
        )
        .child(
            Button::new("compare-export")
                .small()
                .ghost()
                .label(i18n::t(lang, "tools.text_compare.export_patch"))
                .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.export_compare_patch(cx);
                    }
                })),
        )
        .child(
            Button::new("compare-close")
                .small()
                .ghost()
                .label("×")
                .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.close_compare(compare_id, cx);
                    }
                })),
        );

    let body = match view.compare_diff.as_ref() {
        Some(diff) if !diff.rows.is_empty() => {
            let rows = std::sync::Arc::new(diff.rows.clone());
            let palette = RowPalette::new(cx);
            let palette = std::sync::Arc::new(palette);
            uniform_list("compare-rows", rows.len(), move |range, _window, _cx| {
                range
                    .filter_map(|index| rows.get(index).cloned())
                    .map(|row| render_row(&row, &palette))
                    .collect::<Vec<_>>()
            })
            .h_full()
            .w_full()
            .into_any_element()
        }
        _ => div()
            .flex()
            .h_full()
            .w_full()
            .items_center()
            .justify_center()
            .text_size(gpui::rems(12.0 / 15.0))
            .text_color(theme.muted_foreground)
            .child(i18n::t(lang, "tools.text_compare.diff_none"))
            .into_any_element(),
    };

    div()
        .id("editor-compare")
        .flex()
        .h_full()
        .w_full()
        .min_h_0()
        .flex_col()
        .child(toolbar)
        .child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .flex_col()
                .child(body),
        )
        .child(
            div()
                .flex_shrink_0()
                .border_t_1()
                .border_color(theme.input)
                .px(px(8.))
                .py(px(2.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "tools.text_editor.compare_readonly_note")),
        )
        .into_any_element()
}

#[allow(clippy::too_many_arguments)]
fn compare_toggle(
    id: &'static str,
    label: &'static str,
    active: bool,
    tooltip: &'static str,
    cx: &Context<ToolView>,
    action: fn(&mut TextEditorView, &mut Context<ToolView>),
) -> AnyElement {
    let mut button = Button::new(id).small();
    button = if active {
        button.primary()
    } else {
        button.ghost()
    };
    button
        .label(label)
        .tooltip(tooltip)
        .on_click(cx.listener(move |this: &mut ToolView, _, _, cx| {
            if let Some(view) = this.text_editor_mut() {
                action(view, cx);
            }
        }))
        .into_any_element()
}

// `ROW_HEIGHT` 由 diff 模块导出，供外部（大文件/对比）理解行高契约。
const _: f32 = ROW_HEIGHT;
