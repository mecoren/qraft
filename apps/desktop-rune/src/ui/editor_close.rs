//! 关闭脏标签的确认模态：保存并关闭 / 不保存 / 取消。
//!
//! 状态在 `EditorWorkspace::pending_close`，本模块只渲染与转发。

use rune::{Curve, Easing, El, Transition, col, row};
use rune_kit::Kit;

use crate::app::QraftApp;
use crate::catalog::icons;
use crate::i18n::{Lang, bi};
use crate::theme::Theme;
use crate::ui::{self, glyph};

pub fn render(app: &QraftApp, theme: &Theme, _kit: &Kit, lang: Lang) -> Option<El> {
    if app.markdown_close_pending {
        return Some(markdown_close(app, theme, lang));
    }
    let index = app.editor.pending_close?;
    let tab = app.editor.tabs.get(index)?;
    let name = tab.name.clone();

    let cancel = row()
        .key("editor-close-cancel")
        .role("button")
        .label(bi(lang, "取消", "Cancel").to_string())
        .focusable(true)
        .autofocus()
        .press_on_return()
        .h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(theme.muted)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .cursor(rune::Cursor::Pointer)
        .child(
            rune::text(bi(lang, "取消", "Cancel"))
                .font(ui::small_medium())
                .color(theme.foreground),
        )
        .on_press(|app: &mut QraftApp| crate::tools::editor::cancel_close(app));
    let discard = row()
        .key("editor-close-discard")
        .role("button")
        .label(bi(lang, "不保存", "Don't save").to_string())
        .focusable(true)
        .press_on_return()
        .h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(theme.destructive.alpha(0.12))
        .hover(theme.destructive.alpha(0.2))
        .press(theme.destructive.alpha(0.28))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .cursor(rune::Cursor::Pointer)
        .child(
            rune::text(bi(lang, "不保存", "Don't save"))
                .font(ui::small_medium())
                .color(theme.destructive),
        )
        .on_press(|app: &mut QraftApp| crate::tools::editor::discard_close(app));
    let save = row()
        .key("editor-close-save")
        .role("button")
        .label(bi(lang, "保存并关闭", "Save and close").to_string())
        .focusable(true)
        .press_on_return()
        .h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(theme.primary)
        .hover(theme.primary.alpha(0.88))
        .press(theme.primary.alpha(0.78))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .cursor(rune::Cursor::Pointer)
        .child(
            rune::text(bi(lang, "保存并关闭", "Save and close"))
                .font(ui::small_medium())
                .color(theme.primary_foreground),
        )
        .on_press(|app: &mut QraftApp, tx: &mut rune::Tx| {
            crate::tools::editor::save_and_close(app, tx);
        });

    let body = col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .items_center()
                .gap(10.0)
                .child(ui::icon_box(
                    &icons::CircleAlert,
                    36.0,
                    17.0,
                    theme
                        .destructive
                        .alpha(if theme.light { 0.1 } else { 0.16 }),
                    theme.destructive,
                ))
                .child(
                    col()
                        .min_w(0.0)
                        .grow(1.0)
                        .gap(3.0)
                        .child(
                            rune::text(bi(
                                lang,
                                "关闭前是否保存更改？",
                                "Do you want to save your changes before closing?",
                            ))
                            .font(ui::body())
                            .color(theme.foreground)
                            .wrap(),
                        )
                        .child(
                            rune::text(name)
                                .font(ui::small())
                                .color(theme.muted_foreground)
                                .truncate(),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .justify_end()
                .gap(8.0)
                .child(cancel)
                .child(discard)
                .child(save),
        );

    let scrim = rune::el()
        .key("editor-close-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(ui::scrim(theme))
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.167, Easing::LINEAR),
            Curve::tween(0.167, Easing::LINEAR),
        )
        .on_press(|app: &mut QraftApp| crate::tools::editor::cancel_close(app));
    let surface = col()
        .key("editor-close-modal")
        .w(380.0)
        .radius(14.0)
        .fill(theme.background)
        .border(1.0, theme.border)
        .box_shadow(theme.overlay_shadow())
        .transition(Transition::scale(0.96).combined(Transition::opacity()))
        .transition_motion(
            Curve::tween(0.25, Easing::cubic(0.0, 0.0, 0.0, 1.0)),
            Curve::tween(0.167, Easing::cubic(0.0, 0.0, 0.0, 1.0)),
        )
        .transition_opacity_motion(
            Curve::tween(0.083, Easing::LINEAR),
            Curve::tween(0.1, Easing::LINEAR),
        )
        .on_press(|_: &mut QraftApp| {})
        .child(
            row()
                .w_full()
                .h(44.0)
                .items_center()
                .justify_between()
                .px(16.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(
                    rune::text(bi(lang, "未保存的更改", "Unsaved changes"))
                        .font(ui::body_medium())
                        .color(theme.foreground),
                )
                .child(
                    rune::el()
                        .key("editor-close-x")
                        .role("button")
                        .label(bi(lang, "取消", "Cancel"))
                        .focusable(true)
                        .press_on_return()
                        .help(bi(lang, "取消", "Cancel"))
                        .size(24.0, 24.0)
                        .center()
                        .radius(6.0)
                        .hover(theme.foreground.alpha(0.08))
                        .press(theme.foreground.alpha(0.14))
                        .on_press(|app: &mut QraftApp| crate::tools::editor::cancel_close(app))
                        .child(glyph(&icons::X, 13.0, theme.muted_foreground)),
                ),
        )
        .child(col().w_full().padding(16.0).child(body));
    Some(
        col()
            .key("editor-close-overlay")
            .role("dialog")
            .label(bi(lang, "未保存的更改", "Unsaved changes").to_string())
            .modal(false, |app: &mut QraftApp| {
                crate::tools::editor::cancel_close(app);
            })
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .center()
            .child(scrim)
            .child(surface),
    )
}

/// Markdown 草稿的关闭确认（保存并关闭 / 不保存 / 取消）。
fn markdown_close(app: &QraftApp, theme: &Theme, lang: Lang) -> El {
    let name = app.tools.get("markdown_editor").map_or_else(
        || bi(lang, "未命名.md", "Untitled.md").to_string(),
        |state| {
            let active = state
                .markdown_active_tab
                .min(state.markdown_tabs.len().saturating_sub(1));
            if state.markdown_tabs.is_empty() {
                state
                    .file
                    .as_ref()
                    .and_then(|path| path.file_name())
                    .map_or_else(
                        || bi(lang, "未命名.md", "Untitled.md").to_string(),
                        |name| name.to_string_lossy().into_owned(),
                    )
            } else {
                crate::tools::documents::markdown_tab_display_title(state, active)
            }
        },
    );
    let cancel = row()
        .key("markdown-close-cancel")
        .role("button")
        .label(bi(lang, "取消", "Cancel").to_string())
        .focusable(true)
        .autofocus()
        .press_on_return()
        .h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(theme.muted)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .cursor(rune::Cursor::Pointer)
        .child(
            rune::text(bi(lang, "取消", "Cancel"))
                .font(ui::small_medium())
                .color(theme.foreground),
        )
        .on_press(|app: &mut QraftApp| crate::tools::documents::cancel_markdown_close(app));
    let discard = row()
        .key("markdown-close-discard")
        .role("button")
        .label(bi(lang, "不保存", "Don't save").to_string())
        .focusable(true)
        .press_on_return()
        .h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(theme.destructive.alpha(0.12))
        .hover(theme.destructive.alpha(0.2))
        .press(theme.destructive.alpha(0.28))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .cursor(rune::Cursor::Pointer)
        .child(
            rune::text(bi(lang, "不保存", "Don't save"))
                .font(ui::small_medium())
                .color(theme.destructive),
        )
        .on_press(|app: &mut QraftApp| crate::tools::documents::discard_markdown_close(app));
    let save = row()
        .key("markdown-close-save")
        .role("button")
        .label(bi(lang, "保存并关闭", "Save and close").to_string())
        .focusable(true)
        .press_on_return()
        .h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(theme.primary)
        .hover(theme.primary.alpha(0.88))
        .press(theme.primary.alpha(0.78))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .cursor(rune::Cursor::Pointer)
        .child(
            rune::text(bi(lang, "保存并关闭", "Save and close"))
                .font(ui::small_medium())
                .color(theme.primary_foreground),
        )
        .on_press(|app: &mut QraftApp, tx: &mut rune::Tx| {
            crate::tools::documents::save_all_markdown_and_close(app, tx);
        });

    let body = col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .items_center()
                .gap(10.0)
                .child(ui::icon_box(
                    &icons::CircleAlert,
                    36.0,
                    17.0,
                    theme
                        .destructive
                        .alpha(if theme.light { 0.1 } else { 0.16 }),
                    theme.destructive,
                ))
                .child(
                    col()
                        .min_w(0.0)
                        .grow(1.0)
                        .gap(3.0)
                        .child(
                            rune::text(bi(
                                lang,
                                "关闭前是否保存 Markdown 更改？",
                                "Do you want to save your Markdown changes before closing?",
                            ))
                            .font(ui::body())
                            .color(theme.foreground)
                            .wrap(),
                        )
                        .child(
                            rune::text(name)
                                .font(ui::small())
                                .color(theme.muted_foreground)
                                .truncate(),
                        ),
                ),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .justify_end()
                .gap(8.0)
                .child(cancel)
                .child(discard)
                .child(save),
        );

    let scrim = rune::el()
        .key("markdown-close-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(ui::scrim(theme))
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.167, Easing::LINEAR),
            Curve::tween(0.167, Easing::LINEAR),
        )
        .on_press(|app: &mut QraftApp| crate::tools::documents::cancel_markdown_close(app));
    let surface = col()
        .key("markdown-close-modal")
        .w(400.0)
        .radius(14.0)
        .fill(theme.background)
        .border(1.0, theme.border)
        .box_shadow(theme.overlay_shadow())
        .transition(Transition::scale(0.96).combined(Transition::opacity()))
        .transition_motion(
            Curve::tween(0.25, Easing::cubic(0.0, 0.0, 0.0, 1.0)),
            Curve::tween(0.167, Easing::cubic(0.0, 0.0, 0.0, 1.0)),
        )
        .transition_opacity_motion(
            Curve::tween(0.083, Easing::LINEAR),
            Curve::tween(0.1, Easing::LINEAR),
        )
        .on_press(|_: &mut QraftApp| {})
        .child(
            row()
                .w_full()
                .h(44.0)
                .items_center()
                .justify_between()
                .px(16.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(
                    rune::text(bi(lang, "未保存的更改", "Unsaved changes"))
                        .font(ui::body_medium())
                        .color(theme.foreground),
                )
                .child(
                    rune::el()
                        .key("markdown-close-x")
                        .role("button")
                        .label(bi(lang, "取消", "Cancel"))
                        .focusable(true)
                        .press_on_return()
                        .help(bi(lang, "取消", "Cancel"))
                        .size(24.0, 24.0)
                        .center()
                        .radius(6.0)
                        .hover(theme.foreground.alpha(0.08))
                        .press(theme.foreground.alpha(0.14))
                        .on_press(|app: &mut QraftApp| {
                            crate::tools::documents::cancel_markdown_close(app);
                        })
                        .child(glyph(&icons::X, 13.0, theme.muted_foreground)),
                ),
        )
        .child(col().w_full().padding(16.0).child(body));
    col()
        .key("markdown-close-overlay")
        .role("dialog")
        .label(bi(lang, "未保存的更改", "Unsaved changes").to_string())
        .modal(false, |app: &mut QraftApp| {
            crate::tools::documents::cancel_markdown_close(app);
        })
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .child(scrim)
        .child(surface)
}
