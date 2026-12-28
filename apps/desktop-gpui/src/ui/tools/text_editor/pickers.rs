//! 编辑器浮层：语言/编码/EOL/缩进/跳转/重命名/文件树操作/历史/冲突/未保存确认。

#![allow(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    clippy::option_if_let_else,
    clippy::redundant_closure_for_method_calls,
    clippy::match_same_arms
)] // 浮层视图树与行组件参数较多，拆分由调用方传上下文


use gpui::component::button::{Button, ButtonVariants};
use gpui::component::{ActiveTheme, Icon, Sizable};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt as _, Window, div, px,
};

use crate::i18n::{self, Lang};
use crate::ui::tools::ToolView;

use super::{EncodingMode, PendingClose, Picker, TextEditorView, model};

/// 渲染当前打开的浮层。
pub(super) fn render_picker(
    view: &TextEditorView,
    lang: Lang,
    window: &Window,
    cx: &Context<ToolView>,
) -> Option<AnyElement> {
    let picker = view.picker.as_ref()?;
    Some(match picker {
        Picker::Language => language_picker(view, lang, cx),
        Picker::Encoding { mode } => encoding_picker(view, lang, *mode, cx),
        Picker::Eol => eol_picker(view, lang, cx),
        Picker::Indent => indent_picker(view, lang, cx),
        Picker::Goto | Picker::LargeGoto => goto_picker(view, lang, window, cx),
        Picker::RenameTab { .. }
        | Picker::RenameSymbol { .. }
        | Picker::CreateEntry { .. }
        | Picker::RenameEntry { .. } => name_picker(view, lang, cx),
        Picker::DeleteEntry { name, is_dir, .. } => {
            delete_picker(view, lang, name, *is_dir, cx)
        }
        Picker::ConfirmReopen { encoding } => {
            confirm_reopen_picker(view, lang, encoding, window, cx)
        }
        Picker::History => history_picker(view, lang, cx),
        Picker::Conflict { tab_id } => conflict_picker(view, lang, *tab_id, cx),
        Picker::ForceOpen { name, .. } => force_open_picker(view, lang, name, cx),
    })
}

fn overlay(content: AnyElement) -> AnyElement {
    div()
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(gpui::hsla(0., 0., 0., 0.35))
        .child(content)
        .into_any_element()
}

fn modal(
    id: &'static str,
    width: f32,
    max_height: Option<f32>,
    focus: &gpui::FocusHandle,
    content: AnyElement,
    cx: &Context<ToolView>,
) -> AnyElement {
    let theme = cx.theme();
    let mut panel = div()
        .id(id)
        .test_support()
        .track_focus(focus)
        .w(px(width))
        .flex()
        .flex_col()
        .gap(px(10.))
        .p(px(14.))
        .rounded(px(12.))
        .border_1()
        .border_color(theme.border)
        .bg(theme.popover)
        .text_color(theme.foreground);
    if let Some(max_height) = max_height {
        panel = panel.max_h(px(max_height));
    }
    overlay(panel.child(content).into_any_element())
}

fn title(text: impl Into<SharedString>, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let text: SharedString = text.into();
    div()
        .text_size(gpui::rems(14.0 / 15.0))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(theme.foreground)
        .child(text)
        .into_any_element()
}

fn caption(text: impl Into<SharedString>, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let text: SharedString = text.into();
    div()
        .text_size(gpui::rems(12.0 / 15.0))
        .text_color(theme.muted_foreground)
        .child(text)
        .into_any_element()
}

fn row(
    id: SharedString,
    selected: bool,
    focused: bool,
    disabled: bool,
    leading: Option<&'static str>,
    label: String,
    trailing: Option<String>,
    cx: &Context<ToolView>,
    action: impl Fn(&mut TextEditorView, &mut Window, &mut Context<ToolView>) + 'static,
) -> AnyElement {
    let theme = cx.theme();
    let mut row = div()
        .id(id)
        .flex()
        .h(px(26.))
        .items_center()
        .gap(px(6.))
        .rounded(px(6.))
        .px(px(8.))
        .text_size(gpui::rems(12.0 / 15.0))
        .when(focused, |this| this.bg(theme.accent))
        .when(disabled, |this| this.opacity(0.4))
        .when(!disabled, |this| {
            this.hover(move |style| style.bg(theme.accent))
        });
    if !disabled {
        row = row.on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
            if let Some(view) = this.text_editor_mut() {
                action(view, window, cx);
                if view.picker.is_none() {
                    view.focus_active_editor(window, cx);
                }
            }
        }));
    }
    if let Some(icon) = leading {
        row = row.child(
            Icon::empty()
                .path(crate::ui::icon_path(icon))
                .size(px(13.))
                .text_color(theme.muted_foreground),
        );
    }
    row = row.child(div().flex_1().min_w_0().truncate().child(label));
    if let Some(trailing) = trailing {
        row = row.child(
            div()
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(trailing),
        );
    }
    if selected {
        row = row.child(
            Icon::empty()
                .path(crate::ui::icon_path("check"))
                .size(px(12.))
                .text_color(theme.primary),
        );
    }
    row.into_any_element()
}

fn footer(
    confirm: Option<(&'static str, &'static str)>,
    cx: &Context<ToolView>,
) -> AnyElement {
    let mut row = div().flex().items_center().justify_end().gap(px(8.)).child(
        Button::new("editor-picker-cancel")
            .small()
            .ghost()
            .label(i18n::t(i18n::current(), "tools.text_editor.cancel"))
            .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.close_picker(cx);
                    view.focus_active_editor(window, cx);
                }
            })),
    );
    if let Some((id, label)) = confirm {
        row = row.child(
            Button::new(id)
                .small()
                .primary()
                .label(label)
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.confirm_picker(window, cx);
                    }
                })),
        );
    }
    row.into_any_element()
}

fn picker_input(view: &TextEditorView) -> AnyElement {
    match view.picker_input.as_ref() {
        Some(input) => div()
            .child(gpui::component::input::Input::new(input).small().w_full())
            .into_any_element(),
        None => div().into_any_element(),
    }
}

fn language_picker(view: &TextEditorView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let query = view
        .picker_input
        .as_ref()
        .map(|input| input.read(cx).value().trim().to_lowercase())
        .unwrap_or_default();
    let current = view.active_tab().map(|tab| tab.language.clone()).unwrap_or_default();
    let auto = view.active_tab().is_some_and(|tab| tab.language_auto);
    let mut list = div().flex().flex_col().gap(px(1.));
    let mut item_index = 0usize;
    if query.is_empty() {
        list = list.child(row(
            "editor-lang-auto".into(),
            auto,
            view.picker_index == item_index,
            false,
            Some("file"),
            i18n::t(lang, "tools.text_editor.picker_auto_detect").to_string(),
            Some(format!("({})", model::language_label(&current))),
            cx,
            |view, _window, cx| view.set_language(None, cx),
        ));
        item_index += 1;
    }
    for spec in model::LANGUAGES {
        if spec.id == "plaintext" {
            // 纯文本始终可选，标签走 i18n。
        }
        if !model::language_matches(spec, &query) {
            continue;
        }
        let label = if spec.id == "plaintext" {
            i18n::t(lang, "tools.text_editor.lang_plaintext").to_string()
        } else {
            spec.label.to_string()
        };
        let selected = current == spec.id;
        let id = spec.id;
        list = list.child(row(
            SharedString::from(format!("editor-lang-{id}")),
            selected,
            view.picker_index == item_index,
            false,
            Some("file"),
            label,
            Some(format!("({id})")),
            cx,
            move |view, _window, cx| view.set_language(Some(id), cx),
        ));
        item_index += 1;
    }
    let content = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(title(
            i18n::t(lang, "tools.text_editor.select_language_mode"),
            cx,
        ))
        .child(picker_input(view))
        .child(
            div()
                .id("editor-language-list")
                .flex()
                .flex_col()
                .gap(px(1.))
                .max_h(px(360.))
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&view.picker_scroll)
                .child(list),
        )
        .into_any_element();
    modal(
        "editor-language-picker",
        480.,
        None,
        &view.picker_focus,
        content,
        cx,
    )
}

fn encoding_picker(
    view: &TextEditorView,
    lang: Lang,
    mode: EncodingMode,
    cx: &Context<ToolView>,
) -> AnyElement {
    let current = view
        .active_tab()
        .map_or_else(|| "utf-8".to_string(), |tab| tab.encoding.clone());
    let has_path = view.active_tab().is_some_and(|tab| tab.path.is_some());
    let theme = cx.theme();
    let mut list = div().flex().flex_col().gap(px(1.));
    for (index, (id, label)) in model::ENCODINGS.iter().enumerate() {
        let selected = current == *id;
        let id = *id;
        list = list.child(row(
            SharedString::from(format!("editor-encoding-{id}")),
            selected,
            view.picker_index == index,
            false,
            None,
            (*label).to_string(),
            Some((*id).to_string()),
            cx,
            move |view, window, cx| match mode {
                EncodingMode::Change => view.set_encoding(id.to_string(), cx),
                EncodingMode::Reopen => {
                    view.reopen_with_encoding(id.to_string(), window, cx);
                }
                EncodingMode::Save => view.save_with_encoding(id.to_string(), window, cx),
            },
        ));
    }
    let mode_label = match mode {
        EncodingMode::Change => i18n::t(lang, "chrome.code_editor.encoding_pick_title").to_string(),
        EncodingMode::Reopen => i18n::t(lang, "chrome.code_editor.encoding_pick_reopen").to_string(),
        EncodingMode::Save => i18n::t(lang, "chrome.code_editor.encoding_pick_save").to_string(),
    };
    let content = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(title(mode_label, cx))
        .child(
            div()
                .flex()
                .gap(px(6.))
                .child(mode_button(
                    "editor-encoding-mode-change",
                    i18n::t(lang, "chrome.code_editor.encoding_pick_title").to_string(),
                    mode == EncodingMode::Change,
                    cx,
                    |view, _window, cx| {
                        view.set_picker_encoding_mode(EncodingMode::Change, cx);
                    },
                ))
                .child(mode_button(
                    "editor-encoding-mode-reopen",
                    i18n::t(lang, "chrome.code_editor.encoding_pick_reopen").to_string(),
                    mode == EncodingMode::Reopen,
                    cx,
                    |view, _window, cx| {
                        view.set_picker_encoding_mode(EncodingMode::Reopen, cx);
                    },
                ))
                .child(mode_button(
                    "editor-encoding-mode-save",
                    i18n::t(lang, "chrome.code_editor.encoding_pick_save").to_string(),
                    mode == EncodingMode::Save,
                    cx,
                    |view, _window, cx| {
                        view.set_picker_encoding_mode(EncodingMode::Save, cx);
                    },
                )),
        )
        .when(mode == EncodingMode::Reopen && !has_path, |this| {
            this.child(caption(
                i18n::t(lang, "chrome.code_editor.encoding_pick_reopen_unavailable"),
                cx,
            ))
        })
        .child(
            div()
                .id("editor-encoding-list")
                .flex()
                .flex_col()
                .gap(px(1.))
                .max_h(px(320.))
                .min_h_0()
                .overflow_y_scroll()
                .border_t_1()
                .border_color(theme.border)
                .pt(px(6.))
                .track_scroll(&view.picker_scroll)
                .child(list),
        )
        .into_any_element();
    modal(
        "editor-encoding-picker",
        440.,
        None,
        &view.picker_focus,
        content,
        cx,
    )
}

fn mode_button(
    id: &'static str,
    label: String,
    selected: bool,
    cx: &Context<ToolView>,
    action: impl Fn(&mut TextEditorView, &mut Window, &mut Context<ToolView>) + 'static,
) -> AnyElement {
    let mut button = Button::new(id).small();
    button = if selected {
        button.primary()
    } else {
        button.ghost()
    };
    button
        .label(label)
        .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
            if let Some(view) = this.text_editor_mut() {
                action(view, window, cx);
            }
        }))
        .into_any_element()
}

fn eol_picker(view: &TextEditorView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let current = view
        .active_tab()
        .map_or(model::Eol::Lf, |tab| model::Eol::of(&tab.content(cx)));
    let content = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(title(i18n::t(lang, "chrome.code_editor.eol_pick_title"), cx))
        .child(row(
            "editor-eol-lf".into(),
            current == model::Eol::Lf,
            view.picker_index == 0,
            false,
            None,
            format!(
                "{} — {}",
                model::Eol::Lf.label(),
                i18n::t(lang, "chrome.code_editor.eol_lf_desc")
            ),
            None,
            cx,
            |view, window, cx| view.set_eol(model::Eol::Lf, window, cx),
        ))
        .child(row(
            "editor-eol-crlf".into(),
            current == model::Eol::Crlf,
            view.picker_index == 1,
            false,
            None,
            format!(
                "{} — {}",
                model::Eol::Crlf.label(),
                i18n::t(lang, "chrome.code_editor.eol_crlf_desc")
            ),
            None,
            cx,
            |view, window, cx| view.set_eol(model::Eol::Crlf, window, cx),
        ))
        .into_any_element();
    modal(
        "editor-eol-picker",
        380.,
        None,
        &view.picker_focus,
        content,
        cx,
    )
}

fn indent_picker(view: &TextEditorView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let override_style = view.active_tab().and_then(|tab| tab.indent_override);
    let current = override_style.unwrap_or(view.global_indent);
    let mut list = div().flex().flex_col().gap(px(1.));
    let mut item_index = 0usize;
    if override_style.is_some() {
        list = list.child(row(
            "editor-indent-follow".into(),
            false,
            view.picker_index == item_index,
            false,
            None,
            i18n::t(lang, "chrome.code_editor.indent_pick_follow").to_string(),
            None,
            cx,
            |view, window, cx| view.set_indent(None, window, cx),
        ));
        item_index += 1;
    }
    for width in [2usize, 4, 8] {
        let selected = current.insert_spaces && current.tab_size == width;
        list = list.child(row(
            SharedString::from(format!("editor-indent-spaces-{width}")),
            selected,
            view.picker_index == item_index,
            false,
            None,
            format!(
                "{} ({width})",
                i18n::t(lang, "chrome.code_editor.indent_pick_use_spaces")
            ),
            None,
            cx,
            move |view, window, cx| {
                view.set_indent(
                    Some(model::IndentStyle {
                        insert_spaces: true,
                        tab_size: width,
                    }),
                    window,
                    cx,
                );
            },
        ));
        item_index += 1;
    }
    list = list.child(row(
        "editor-indent-tabs".into(),
        !current.insert_spaces,
        view.picker_index == item_index,
        false,
        None,
        format!(
            "{} ({})",
            i18n::t(lang, "chrome.code_editor.indent_pick_use_tabs"),
            current.tab_size
        ),
        None,
        cx,
        move |view, window, cx| {
            view.set_indent(
                Some(model::IndentStyle {
                    insert_spaces: false,
                    tab_size: current.tab_size,
                }),
                window,
                cx,
            );
        },
    ));
    item_index += 1;
    list = list.child(row(
        "editor-indent-detect".into(),
        false,
        view.picker_index == item_index,
        false,
        None,
        i18n::t(lang, "chrome.code_editor.indent_pick_detect").to_string(),
        None,
        cx,
        |view, window, cx| view.detect_indent_action(window, cx),
    ));
    item_index += 1;
    list = list.child(row(
        "editor-indent-to-spaces".into(),
        false,
        view.picker_index == item_index,
        false,
        None,
        i18n::t(lang, "chrome.code_editor.indent_pick_convert_spaces").to_string(),
        None,
        cx,
        |view, window, cx| view.convert_indent(true, window, cx),
    ));
    item_index += 1;
    list = list.child(row(
        "editor-indent-to-tabs".into(),
        false,
        view.picker_index == item_index,
        false,
        None,
        i18n::t(lang, "chrome.code_editor.indent_pick_convert_tabs").to_string(),
        None,
        cx,
        |view, window, cx| view.convert_indent(false, window, cx),
    ));
    item_index += 1;
    list = list.child(row(
        "editor-indent-trim".into(),
        false,
        view.picker_index == item_index,
        false,
        None,
        i18n::t(lang, "chrome.code_editor.indent_pick_trim").to_string(),
        None,
        cx,
        |view, window, cx| view.trim_trailing(window, cx),
    ));
    let content = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(title(i18n::t(lang, "chrome.code_editor.indent_pick_title"), cx))
        .child(
            div()
                .id("editor-indent-list")
                .flex()
                .flex_col()
                .gap(px(1.))
                .max_h(px(340.))
                .min_h_0()
                .overflow_y_scroll()
                .track_scroll(&view.picker_scroll)
                .child(list),
        )
        .into_any_element();
    modal(
        "editor-indent-picker",
        440.,
        None,
        &view.picker_focus,
        content,
        cx,
    )
}

fn goto_picker(
    view: &TextEditorView,
    lang: Lang,
    _window: &Window,
    cx: &Context<ToolView>,
) -> AnyElement {
    let content = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(title(i18n::t(lang, "chrome.code_editor.goto_title"), cx))
        .child(picker_input(view))
        .child(caption(
            i18n::t(lang, "chrome.code_editor.quick_pick_goto_hint"),
            cx,
        ))
        .child(footer(
            Some((
                "editor-goto-confirm",
                i18n::t(lang, "chrome.code_editor.goto_title"),
            )),
            cx,
        ))
        .into_any_element();
    modal(
        "editor-goto-picker",
        380.,
        None,
        &view.picker_focus,
        content,
        cx,
    )
}

fn name_picker(view: &TextEditorView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let (heading, confirm_label) = match view.picker.as_ref() {
        Some(Picker::RenameTab { .. }) => (
            i18n::t(lang, "tools.text_editor.rename").to_string(),
            i18n::t(lang, "tools.text_editor.rename").to_string(),
        ),
        Some(Picker::CreateEntry { is_dir, .. }) => (
            i18n::t(
                lang,
                if *is_dir {
                    "tools.text_editor.tree_new_folder"
                } else {
                    "tools.text_editor.tree_new_file"
                },
            )
            .to_string(),
            i18n::t(lang, "tools.text_editor.save").to_string(),
        ),
        Some(Picker::RenameEntry { .. }) => (
            i18n::t(lang, "tools.text_editor.rename").to_string(),
            i18n::t(lang, "tools.text_editor.rename").to_string(),
        ),
        Some(Picker::RenameSymbol { .. }) => (
            i18n::t(lang, "tools.text_editor.rename_symbol").to_string(),
            i18n::t(lang, "tools.text_editor.rename").to_string(),
        ),
        _ => (
            i18n::t(lang, "tools.text_editor.rename").to_string(),
            i18n::t(lang, "tools.text_editor.save").to_string(),
        ),
    };
    let rename_count = match view.picker.as_ref() {
        Some(Picker::RenameSymbol { occurrences, .. }) => {
            let count = occurrences.len().to_string();
            Some(
                div()
                    .id("editor-rename-count")
                    .test_support()
                    .text_size(gpui::rems(12.0 / 15.0))
                    .text_color(cx.theme().muted_foreground)
                    .child(i18n::t_with(
                        lang,
                        "tools.text_editor.rename_symbol_count",
                        &[("count", &count)],
                    ))
                    .into_any_element(),
            )
        }
        _ => None,
    };
    let content = div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .child(title(heading, cx))
        .child(picker_input(view))
        .when_some(rename_count, ParentElement::child)
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    Button::new("editor-name-cancel")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.text_editor.cancel"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.close_picker(cx);
                                view.focus_active_editor(window, cx);
                            }
                        })),
                )
                .child(
                    Button::new("editor-name-confirm")
                        .small()
                        .primary()
                        .label(confirm_label)
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.confirm_picker(window, cx);
                            }
                        })),
                ),
        )
        .into_any_element();
    modal(
        "editor-name-picker",
        380.,
        None,
        &view.picker_focus,
        content,
        cx,
    )
}

fn delete_picker(
    view: &TextEditorView,
    lang: Lang,
    name: &str,
    is_dir: bool,
    cx: &Context<ToolView>,
) -> AnyElement {
    let key = if is_dir {
        "tools.text_editor.tree_delete_confirm_dir"
    } else {
        "tools.text_editor.tree_delete_confirm_file"
    };
    let content = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(title(
            i18n::t(lang, "tools.text_editor.tree_delete_confirm_title"),
            cx,
        ))
        .child(caption(i18n::t_with(lang, key, &[("name", name)]), cx))
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    Button::new("editor-delete-cancel")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.text_editor.tree_delete_cancel"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.close_picker(cx);
                                view.focus_active_editor(window, cx);
                            }
                        })),
                )
                .child(
                    Button::new("editor-delete-confirm")
                        .small()
                        .primary()
                        .label(i18n::t(lang, "tools.text_editor.tree_delete_confirm"))
                        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.confirm_delete_entry(cx);
                            }
                        })),
                ),
        )
        .into_any_element();
    modal(
        "editor-delete-picker",
        420.,
        None,
        &view.picker_focus,
        content,
        cx,
    )
}

fn confirm_reopen_picker(
    view: &TextEditorView,
    lang: Lang,
    encoding: &str,
    _window: &Window,
    cx: &Context<ToolView>,
) -> AnyElement {
    let name = view
        .active_tab()
        .map_or_else(String::new, |tab| tab.title.clone());
    let content = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(title(
            i18n::t(lang, "chrome.code_editor.encoding_pick_reopen").to_string(),
            cx,
        ))
        .child(caption(
            i18n::t_with(
                lang,
                "tools.text_editor.reopen_discard_confirm",
                &[("title", &name), ("encoding", encoding)],
            ),
            cx,
        ))
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    Button::new("editor-reopen-cancel")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.text_editor.cancel"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.close_picker(cx);
                                view.focus_active_editor(window, cx);
                            }
                        })),
                )
                .child(
                    Button::new("editor-reopen-confirm")
                        .small()
                        .primary()
                        .label(i18n::t(lang, "chrome.code_editor.encoding_pick_reopen"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.confirm_picker(window, cx);
                            }
                        })),
                ),
        )
        .into_any_element();
    modal(
        "editor-reopen-confirm",
        440.,
        None,
        &view.picker_focus,
        content,
        cx,
    )
}

fn force_open_picker(
    view: &TextEditorView,
    lang: Lang,
    name: &str,
    cx: &Context<ToolView>,
) -> AnyElement {
    let content = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(title(
            i18n::t_with(lang, "tools.text_editor.err_open_named", &[("name", name), ("message", i18n::t(lang, "tools.text_editor.err_file_binary"))]),
            cx,
        ))
        .child(caption(
            i18n::t(lang, "tools.text_editor.err_file_binary"),
            cx,
        ))
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    Button::new("editor-force-cancel")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.text_editor.cancel"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.close_picker(cx);
                                view.focus_active_editor(window, cx);
                            }
                        })),
                )
                .child(
                    Button::new("editor-force-open")
                        .small()
                        .primary()
                        .label(i18n::t(lang, "tools.text_editor.open_anyway"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.confirm_picker(window, cx);
                            }
                        })),
                ),
        )
        .into_any_element();
    modal(
        "editor-force-open-picker",
        460.,
        None,
        &view.picker_focus,
        content,
        cx,
    )
}

fn conflict_picker(
    view: &TextEditorView,
    lang: Lang,
    tab_id: u64,
    cx: &Context<ToolView>,
) -> AnyElement {
    let name = view
        .tab(tab_id)
        .map_or_else(String::new, |tab| tab.title.clone());
    let content = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(title(i18n::t(lang, "tools.text_editor.modified_title"), cx))
        .child(caption(
            i18n::t_with(lang, "tools.text_editor.modified_desc", &[("name", &name)]),
            cx,
        ))
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(8.))
                .child(
                    Button::new("editor-conflict-cancel")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.text_editor.cancel"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.close_picker(cx);
                                view.focus_active_editor(window, cx);
                            }
                        })),
                )
                .child(
                    Button::new("editor-conflict-reload")
                        .small()
                        .secondary()
                        .label(i18n::t(lang, "tools.text_editor.modified_reload"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.reload_active(window, cx);
                            }
                        })),
                )
                .child(
                    Button::new("editor-conflict-compare")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.text_editor.modified_compare"))
                        .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.compare_conflict(tab_id, window, cx);
                            }
                        })),
                )
                .child(
                    Button::new("editor-conflict-overwrite")
                        .small()
                        .primary()
                        .label(i18n::t(lang, "tools.text_editor.modified_overwrite"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.overwrite_active(window, cx);
                            }
                        })),
                ),
        )
        .into_any_element();
    modal(
        "editor-conflict-picker",
        480.,
        None,
        &view.picker_focus,
        content,
        cx,
    )
}

fn history_picker(view: &TextEditorView, lang: Lang, cx: &Context<ToolView>) -> AnyElement {
    let theme = cx.theme();
    let name = view
        .history_tab_id
        .and_then(|id| view.tab(id))
        .map_or_else(String::new, |tab| tab.title.clone());
    let mut list = div()
        .id("editor-history-list")
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .rounded(px(6.))
        .border_1()
        .border_color(theme.border);
    if view.history_items.is_empty() {
        list = list.child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .py(px(24.))
                .text_size(gpui::rems(12.0 / 15.0))
                .text_color(theme.muted_foreground)
                .child(i18n::t(lang, "tools.text_editor.history_empty")),
        );
    }
    for (index, (snapshot_id, saved_at_ms, bytes)) in view.history_items.iter().enumerate() {
        let id = snapshot_id.clone();
        list = list.child(
            div()
                .id(("editor-history-item", index))
                .flex()
                .items_center()
                .gap(px(8.))
                .px(px(10.))
                .py(px(6.))
                .border_b_1()
                .border_color(theme.border)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(1.))
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(gpui::rems(12.0 / 15.0))
                                .child(i18n::t_with(
                                    lang,
                                    "tools.text_editor.history_version_nth",
                                    &[("num", &(index + 1).to_string())],
                                )),
                        )
                        .child(
                            div()
                                .text_size(gpui::rems(12.0 / 15.0))
                                .text_color(theme.muted_foreground)
                                .child(format!(
                                    "{} · {}",
                                    model::timestamp_label(*saved_at_ms),
                                    i18n::t_with(
                                        lang,
                                        "tools.text_editor.history_version_size",
                                        &[("size", &model::format_bytes(*bytes))],
                                    )
                                )),
                        ),
                )
                .child(
                    Button::new(("editor-history-compare", index))
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.text_editor.history_compare"))
                        .on_click(cx.listener({
                            let id = id.clone();
                            let label = model::timestamp_label(*saved_at_ms);
                            move |this: &mut ToolView, _, window, cx| {
                                if let Some(view) = this.text_editor_mut() {
                                    view.compare_history_snapshot(&id, &label, window, cx);
                                }
                            }
                        })),
                )
                .child(
                    Button::new(("editor-history-restore", index))
                        .small()
                        .secondary()
                        .label(i18n::t(lang, "tools.text_editor.history_restore"))
                        .on_click(cx.listener(move |this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.restore_history(&id, window, cx);
                            }
                        })),
                ),
        );
    }
    let content = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .h(px(420.))
        .child(title(i18n::t(lang, "tools.text_editor.history_title"), cx))
        .child(caption(
            i18n::t_with(lang, "tools.text_editor.history_desc", &[("name", &name)]),
            cx,
        ))
        .child(list)
        .child(
            div()
                .flex()
                .justify_between()
                .gap(px(6.))
                .child(
                    Button::new("editor-history-clear")
                        .small()
                        .ghost()
                        .label(if view.history_clear_confirm {
                            i18n::t(lang, "tools.text_editor.history_clear_confirm")
                        } else {
                            i18n::t(lang, "tools.text_editor.history_clear")
                        })
                        .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                if view.history_clear_confirm {
                                    view.clear_history(cx);
                                } else {
                                    view.history_clear_confirm = true;
                                    cx.notify();
                                }
                            }
                        })),
                )
                .child(
                    Button::new("editor-history-close")
                        .small()
                        .ghost()
                        .label(i18n::t(lang, "tools.text_editor.cancel"))
                        .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                            if let Some(view) = this.text_editor_mut() {
                                view.close_picker(cx);
                                view.focus_active_editor(window, cx);
                            }
                        })),
                ),
        )
        .into_any_element();
    modal(
        "editor-history-dialog",
        560.,
        Some(520.),
        &view.picker_focus,
        content,
        cx,
    )
}

/// 未保存关闭确认（单个 / 批量）。
pub(super) fn render_unsaved(
    view: &TextEditorView,
    lang: Lang,
    cx: &Context<ToolView>,
) -> Option<AnyElement> {
    let pending = view.pending_close?;
    let theme = cx.theme();
    let (heading, desc, can_save, save_label) = match pending {
        PendingClose::Single { tab_id, pinned } => {
            let title = view
                .tab(tab_id)
                .map_or_else(String::new, |tab| tab.title.clone());
            if pinned && !view.tab(tab_id).is_some_and(|tab| tab.dirty) {
                (
                    i18n::t_with(
                        lang,
                        "tools.text_editor.unsaved_title_pinned",
                        &[("title", &title)],
                    ),
                    i18n::t(lang, "tools.text_editor.unsaved_desc_pinned").to_string(),
                    false,
                    i18n::t(lang, "tools.text_editor.save").to_string(),
                )
            } else {
                (
                    i18n::t_with(
                        lang,
                        "tools.text_editor.unsaved_title_single",
                        &[("title", &title)],
                    ),
                    i18n::t(lang, "tools.text_editor.unsaved_desc_loss").to_string(),
                    true,
                    i18n::t(lang, "tools.text_editor.save").to_string(),
                )
            }
        }
        PendingClose::Batch { .. } => {
            let dirty = view.tabs.iter().filter(|tab| tab.dirty).count();
            (
                i18n::t_with(
                    lang,
                    "tools.text_editor.unsaved_title_multi",
                    &[("num", &dirty.to_string())],
                ),
                i18n::t(lang, "tools.text_editor.unsaved_desc_loss").to_string(),
                false,
                i18n::t(lang, "tools.text_editor.save").to_string(),
            )
        }
    };

    let mut buttons = div().flex().justify_end().gap(px(8.)).child(
        Button::new("editor-unsaved-cancel")
            .small()
            .ghost()
            .label(i18n::t(lang, "tools.text_editor.cancel"))
            .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.cancel_pending_close(cx);
                }
            })),
    );
    buttons = buttons.child(
        Button::new("editor-unsaved-discard")
            .small()
            .secondary()
            .label(if matches!(pending, PendingClose::Batch { .. }) {
                i18n::t(lang, "tools.text_editor.unsaved_discard_all")
            } else {
                i18n::t(lang, "tools.text_editor.discard_changes")
            })
            .on_click(cx.listener(|this: &mut ToolView, _, _, cx| {
                if let Some(view) = this.text_editor_mut() {
                    view.confirm_pending_close(cx);
                }
            })),
    );
    if can_save {
        buttons = buttons.child(
            Button::new("editor-unsaved-save")
                .small()
                .primary()
                .label(save_label)
                .on_click(cx.listener(|this: &mut ToolView, _, window, cx| {
                    if let Some(view) = this.text_editor_mut() {
                        view.save_and_close_pending(window, cx);
                    }
                })),
        );
    }
    let content = div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .p(px(4.))
        .text_color(theme.foreground)
        .child(title(heading, cx))
        .child(caption(desc, cx))
        .child(buttons)
        .into_any_element();
    Some(modal(
        "editor-unsaved-dialog",
        440.,
        None,
        &view.picker_focus,
        content,
        cx,
    ))
}
