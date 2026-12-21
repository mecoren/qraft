//! 编辑器文件夹树的输入 / 删除确认模态。
//!
//! 新建文件、新建文件夹与重命名共用一个输入框；删除单独确认，不做递归删除。

use rune::{Curve, Easing, El, Key, Transition, col, row};
use rune_kit::{Kit, TextInput};

use crate::app::QraftApp;
use crate::catalog::icons;
use crate::i18n::{Lang, bi};
use crate::theme::Theme;
use crate::tools::editor::TreePromptKind;
use crate::ui::{self, glyph};

pub fn render(app: &QraftApp, theme: &Theme, kit: &Kit, lang: Lang) -> Option<El> {
    if app.tree_prompt.open {
        return Some(prompt_modal(app, theme, kit, lang));
    }
    app.tree_delete
        .as_ref()
        .map(|(path, _)| delete_modal(theme, path, lang))
}

fn prompt_modal(app: &QraftApp, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let title = match app.tree_prompt.kind {
        TreePromptKind::NewFile => bi(lang, "新建文件", "New file"),
        TreePromptKind::NewFolder => bi(lang, "新建文件夹", "New folder"),
        TreePromptKind::Rename => bi(lang, "重命名", "Rename"),
    };
    let confirm = bi(lang, "创建", "Create");
    let placeholder = match app.tree_prompt.kind {
        TreePromptKind::NewFile => bi(lang, "文件名", "File name"),
        TreePromptKind::NewFolder => bi(lang, "文件夹名", "Folder name"),
        TreePromptKind::Rename => bi(lang, "新名称", "New name"),
    };
    let parent = app.tree_prompt.parent.file_name().map_or_else(
        || app.tree_prompt.parent.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );

    let input = TextInput::new(&app.tree_prompt.input)
        .width(None)
        .label(title.to_string())
        .placeholder(placeholder.to_string())
        .on_edit(|app: &mut QraftApp| &mut app.tree_prompt.input)
        .on_key(
            |app: &mut QraftApp, event: &rune::KeyEvent, _tx: &mut rune::Tx| match &event.key {
                Key::Enter => {
                    crate::tools::editor::confirm_prompt(app);
                    true
                }
                Key::Escape => {
                    crate::tools::editor::cancel_prompt(app);
                    true
                }
                _ => false,
            },
        )
        .build(kit)
        .key("tree-prompt-input");

    let mut body = col()
        .w_full()
        .gap(10.0)
        .child(
            rune::text(format!("{parent} /"))
                .font(ui::small())
                .color(theme.muted_foreground)
                .truncate(),
        )
        .child(input);
    if let Some(error) = &app.tree_prompt.error {
        body = body.child(
            rune::text(error.clone())
                .font(ui::small())
                .color(theme.destructive)
                .wrap(),
        );
    }

    modal_surface(
        theme,
        title.to_string(),
        body.child(
            row()
                .w_full()
                .items_center()
                .justify_end()
                .gap(8.0)
                .child(button(
                    bi(lang, "取消", "Cancel"),
                    theme.muted,
                    theme.foreground,
                    ui::hover_fill(theme),
                    ui::press_fill(theme),
                    |app: &mut QraftApp| crate::tools::editor::cancel_prompt(app),
                ))
                .child(button(
                    confirm,
                    theme.primary,
                    theme.primary_foreground,
                    theme.primary.alpha(0.88),
                    theme.primary.alpha(0.78),
                    |app: &mut QraftApp| crate::tools::editor::confirm_prompt(app),
                )),
        ),
        lang,
    )
}

fn delete_modal(theme: &Theme, path: &std::path::Path, lang: Lang) -> El {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    );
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
                                "确定要删除吗？此操作不可撤销。",
                                "Delete this item? This cannot be undone.",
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
                .child(button(
                    bi(lang, "取消", "Cancel"),
                    theme.muted,
                    theme.foreground,
                    ui::hover_fill(theme),
                    ui::press_fill(theme),
                    |app: &mut QraftApp| crate::tools::editor::cancel_delete(app),
                ))
                .child(button(
                    bi(lang, "删除", "Delete"),
                    theme.destructive,
                    theme.primary_foreground,
                    theme.destructive.alpha(0.88),
                    theme.destructive.alpha(0.78),
                    |app: &mut QraftApp| crate::tools::editor::confirm_delete(app),
                )),
        );
    modal_surface(theme, bi(lang, "删除", "Delete").to_string(), body, lang)
}

fn button(
    label: &'static str,
    fill: rune::Color,
    foreground: rune::Color,
    hover: rune::Color,
    press: rune::Color,
    on_press: impl Fn(&mut QraftApp) + 'static,
) -> El {
    row()
        .key(format!("tree-dialog-{label}"))
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .h(28.0)
        .px(12.0)
        .center()
        .radius(6.0)
        .fill(fill)
        .cursor(rune::Cursor::Pointer)
        .hover(hover)
        .press(press)
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .child(
            rune::text(label.to_string())
                .font(ui::small_medium())
                .color(foreground),
        )
        .on_press(on_press)
}

fn modal_surface(theme: &Theme, title: String, body: El, lang: Lang) -> El {
    let label = title.clone();
    let scrim = rune::el()
        .key("tree-dialog-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(ui::scrim(theme))
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.167, Easing::LINEAR),
            Curve::tween(0.167, Easing::LINEAR),
        )
        .on_press(|app: &mut QraftApp| {
            crate::tools::editor::cancel_prompt(app);
            crate::tools::editor::cancel_delete(app);
        });
    let surface = col()
        .key("tree-dialog")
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
                    rune::text(title)
                        .font(ui::body_medium())
                        .color(theme.foreground),
                )
                .child(
                    rune::el()
                        .key("tree-dialog-x")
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
                            crate::tools::editor::cancel_prompt(app);
                            crate::tools::editor::cancel_delete(app);
                        })
                        .child(glyph(&icons::X, 13.0, theme.muted_foreground)),
                ),
        )
        .child(col().w_full().padding(16.0).child(body));
    col()
        .key("tree-dialog-overlay")
        .role("dialog")
        .label(label)
        .modal(false, |app: &mut QraftApp| {
            crate::tools::editor::cancel_prompt(app);
            crate::tools::editor::cancel_delete(app);
        })
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .child(scrim)
        .child(surface)
}
