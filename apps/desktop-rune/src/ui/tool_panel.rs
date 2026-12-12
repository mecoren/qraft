//! 工具页：配置栏 + 双栏编辑器卡片 / 单栏结果。
//!
//! 布局契约与 Tauri/GPUI 版一致：配置区在顶部卡片，主区左右分栏可拖拽；
//! 编辑器卡片 = 26px 标题栏 + 文本区 + 状态栏。

use rune::{El, FileDialogOptions, ScrollSpec, TextStyle, Tx, col, row};
use rune_kit::shell::SplitPane;
use rune_kit::{
    Kit, NumberField, ScrollBar as _, SegmentedControl, Select, Switch, TextArea, TextInput,
};

use crate::app::QraftApp;
use crate::catalog::icons;
use crate::i18n::{Lang, bi};
use crate::theme::Theme;
use crate::tools::{self, Preview, ToolState, fields, stats};
use crate::ui::{self, glyph};

/// 工具页。
pub fn render(
    app: &QraftApp,
    theme: &Theme,
    kit: &Kit,
    width: f32,
    height: f32,
    layers: &mut Vec<El>,
) -> El {
    let Some(tool_id) = app.current_tool else {
        return empty_state(app, theme);
    };
    let Some(state) = app.tools.get(tool_id) else {
        return empty_state(app, theme);
    };
    let lang = app.lang;
    if crate::tools::documents::is_document_tool(tool_id) {
        return crate::ui::documents::render(app, state, theme, kit, lang, height);
    }
    let specs = fields::fields(tool_id);
    let picker = fields::file_picker(tool_id);
    let two_pane = fields::two_pane(tool_id);

    let config_height = if specs.is_empty() && picker.is_none() {
        0.0
    } else {
        (specs.len() as f32).mul_add(30.0, 46.0) + if picker.is_some() { 32.0 } else { 0.0 }
    };
    let error_height = if state.error.is_some() { 38.0 } else { 0.0 };
    let body_height = (height - 32.0 - 16.0 - 12.0 - config_height - error_height - 8.0).max(200.0);
    let two_specs = fields::second_input(tool_id).is_some();
    let editor_body = if two_specs && two_pane {
        (body_height - 4.0) / 2.0 - 46.0
    } else {
        body_height - 46.0
    };

    let page = col()
        .key("tool-page")
        .grow(1.0)
        .min_h(0.0)
        .min_w(0.0)
        .w_full()
        .px(12.0)
        .pt(8.0)
        .pb(12.0)
        .gap(8.0);

    let config = if specs.is_empty() && picker.is_none() {
        None
    } else {
        Some(config_card(
            app, state, theme, kit, lang, tool_id, &specs, picker, layers,
        ))
    };
    let error_el = state.error.as_ref().map(|error| {
        row()
            .w_full()
            .items_center()
            .gap(8.0)
            .px(10.0)
            .py(6.0)
            .radius(6.0)
            .fill(theme.destructive.alpha(0.1))
            .border(1.0, theme.destructive.alpha(0.4))
            .child(glyph(&icons::CircleAlert, 14.0, theme.destructive))
            .child(
                rune::text(error.clone())
                    .font(ui::BODY)
                    .color(theme.destructive)
                    .wrap(),
            )
    });

    if tool_id == "text_editor" {
        let mut text_page = page;
        if let Some(config) = config {
            text_page = text_page.child(config);
        }
        if let Some(error) = error_el {
            text_page = text_page.child(error);
        }
        return text_page.child(text_editor_panel(app, state, theme, kit, lang, body_height));
    }

    let run = ActionButton {
        label: bi(lang, "执行", "Run"),
        icon: &icons::Play,
    };

    let output = output_card(
        app,
        state,
        theme,
        kit,
        lang,
        tool_id,
        &run,
        editor_body,
        two_pane,
    );

    let body = if two_pane {
        let input = input_card(app, state, theme, kit, lang, tool_id, &run, editor_body);
        let left = if let Some((zh, en)) = fields::second_input(tool_id) {
            let second = second_card(app, state, theme, kit, lang, tool_id, zh, en, editor_body);
            col()
                .h_full()
                .min_h(0.0)
                .w_full()
                .gap(4.0)
                .child(input.grow(1.0).min_h(0.0))
                .child(second.grow(1.0).min_h(0.0))
        } else {
            input
        };
        SplitPane::horizontal(state.split_ratio, left, output)
            .key("tool-split")
            .min_sizes(180.0, 180.0)
            .divider_width(1.0)
            .divider_color(theme.border)
            .on_change(move |app: &mut QraftApp, ratio| {
                app.tool_state(tool_id).split_ratio = ratio;
            })
            .on_double_press(move |app: &mut QraftApp| {
                app.tool_state(tool_id).split_ratio = 0.5;
            })
            .build(kit)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
    } else {
        output.grow(1.0).min_h(0.0)
    };

    let _ = width;
    let mut card = ui::card(theme, 8.0)
        .key("tool-card")
        .w_full()
        .grow(1.0)
        .min_h(0.0);
    if let Some(config) = config {
        card = card.child(config);
    }
    if let Some(error) = error_el {
        card = card.child(error);
    }
    page.child(card.child(body))
}

fn empty_state(app: &QraftApp, theme: &Theme) -> El {
    col().grow(1.0).min_h(0.0).w_full().center().child(
        rune::text(bi(
            app.lang,
            "从侧栏或搜索打开一个工具",
            "Open a tool from the sidebar or search",
        ))
        .font(ui::BODY)
        .color(theme.muted_foreground),
    )
}

#[allow(clippy::too_many_arguments)]
fn config_card(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    tool_id: &'static str,
    fields: &[fields::FieldSpec],
    picker: Option<fields::FilePicker>,
    layers: &mut Vec<El>,
) -> El {
    let mut rows = col().w_full().gap(2.0);
    if let Some(picker) = picker {
        rows = rows.child(file_row(state, theme, lang, tool_id, picker));
    }
    for field in fields {
        rows = rows.child(config_row(
            app, state, theme, kit, lang, tool_id, field, layers,
        ));
    }
    col()
        .w_full()
        .shrink()
        .child(
            row()
                .w_full()
                .h(26.0)
                .items_center()
                .justify_between()
                .px(12.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(
                    rune::text(bi(lang, "配置", "Configuration"))
                        .font(ui::SMALL_MEDIUM)
                        .color(theme.foreground),
                )
                .child(
                    rune::text(bi(
                        lang,
                        "方向、模式与输出格式选项",
                        "Direction, mode and output options",
                    ))
                    .font(ui::SMALL)
                    .color(theme.muted_foreground),
                ),
        )
        .child(
            col()
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(2.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(rows),
        )
}

fn file_row(
    state: &ToolState,
    theme: &Theme,
    lang: Lang,
    tool_id: &'static str,
    picker: fields::FilePicker,
) -> El {
    let label = if lang.is_zh() { picker.zh } else { picker.en };
    let current = state.file.as_ref().map_or_else(
        || bi(lang, "未选择", "No file").to_string(),
        |path| path.display().to_string(),
    );
    let choose = row()
        .key("choose-file")
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .h(24.0)
        .items_center()
        .gap(6.0)
        .px(8.0)
        .radius(6.0)
        .fill(theme.muted)
        .border(1.0, theme.border)
        .cursor(rune::Cursor::Pointer)
        .hover(theme.foreground.alpha(0.05))
        .on_press_tx(move |_app: &mut QraftApp, tx: &mut Tx| {
            let mut options = FileDialogOptions {
                title: label.to_string(),
                ..FileDialogOptions::default()
            };
            if !picker.extensions.is_empty() {
                options = options.filter("Supported files", picker.extensions);
            }
            let callback =
                move |app: &mut QraftApp, result: rune::FileDialogResult, _tx: &mut Tx| {
                    if let Ok(Some(path)) = result {
                        app.set_file(tool_id, path);
                    }
                };
            if picker.folder {
                tx.open_folder(options, callback);
            } else {
                tx.open_file(options, callback);
            }
        })
        .child(glyph(&icons::FolderOpen, 13.0, theme.muted_foreground))
        .child(
            rune::text(if picker.folder {
                bi(lang, "选择文件夹", "Choose folder")
            } else {
                bi(lang, "选择文件", "Choose file")
            })
            .font(ui::SMALL)
            .color(theme.foreground),
        );
    let mut row_el = row()
        .w_full()
        .min_h(28.0)
        .items_center()
        .gap(12.0)
        .child(
            row().w(96.0).shrink().child(
                rune::text(bi(lang, "文件", "File"))
                    .font(ui::SMALL)
                    .color(theme.muted_foreground),
            ),
        )
        .child(choose)
        .child(
            rune::text(current)
                .font(ui::SMALL)
                .color(theme.muted_foreground)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        );
    if state.file.is_some() {
        row_el = row_el.child(icon_action(
            &icons::X,
            bi(lang, "清除文件", "Clear file"),
            theme,
            move |app: &mut QraftApp| app.tool_state(tool_id).file = None,
        ));
    }
    row_el
}

#[allow(clippy::too_many_arguments)]
fn config_row(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    tool_id: &'static str,
    field: &fields::FieldSpec,
    layers: &mut Vec<El>,
) -> El {
    let label = if lang.is_zh() { field.zh } else { field.en };
    let field_key = field.key;
    let hint = if lang.is_zh() {
        field.hint_zh
    } else {
        field.hint_en
    };
    let mut caption = rune::text(label.to_string())
        .font(ui::SMALL)
        .color(theme.muted_foreground);
    if let Some(hint) = hint {
        caption = caption.help(hint.to_string());
    }

    let control = match field.kind {
        fields::FieldKind::Segmented(choices) => {
            let labels: Vec<&str> = choices
                .iter()
                .map(|choice| if lang.is_zh() { choice.zh } else { choice.en })
                .collect();
            let current = choices
                .iter()
                .position(|choice| choice.value == state.str_value(field_key))
                .unwrap_or(0);
            SegmentedControl::new(&labels, Some(current))
                .fit()
                .on_pick(move |app: &mut QraftApp, index, _tx| {
                    if let Some(choice) = choices.get(index) {
                        let state = app.tool_state(tool_id);
                        state.set_value(
                            field_key,
                            serde_json::Value::String(choice.value.to_string()),
                        );
                    }
                })
                .build(kit)
        }
        fields::FieldKind::Toggle => {
            let current = state.bool_value(field_key);
            Switch::new(current)
                .label(label.to_string())
                .hide_label()
                .on_toggle(move |app: &mut QraftApp| {
                    let state = app.tool_state(tool_id);
                    let next = !state.bool_value(field_key);
                    state.set_value(field_key, serde_json::Value::Bool(next));
                })
                .build(kit)
        }
        fields::FieldKind::Select(choices) => {
            let labels: Vec<String> = choices
                .iter()
                .map(|choice| if lang.is_zh() { choice.zh } else { choice.en }.to_string())
                .collect();
            let current_value = state.str_value(field_key).to_string();
            let current_label = choices
                .iter()
                .find(|choice| choice.value == current_value)
                .map(|choice| if lang.is_zh() { choice.zh } else { choice.en });
            let is_open = state.open_select == Some(field_key);
            Select::new(field_key, &labels)
                .current(current_label)
                .open(is_open)
                .on_toggle(move |app: &mut QraftApp| {
                    let state = app.tool_state(tool_id);
                    state.open_select = if state.open_select == Some(field_key) {
                        None
                    } else {
                        Some(field_key)
                    };
                })
                .on_close(move |app: &mut QraftApp| {
                    app.tool_state(tool_id).open_select = None;
                })
                .on_choose(move |app: &mut QraftApp, label: &str, _tx| {
                    if let Some(choice) = choices
                        .iter()
                        .find(|choice| choice.zh == label || choice.en == label)
                    {
                        let state = app.tool_state(tool_id);
                        state.set_value(
                            field_key,
                            serde_json::Value::String(choice.value.to_string()),
                        );
                        state.open_select = None;
                    }
                })
                .build(kit, layers)
        }
        fields::FieldKind::Text {
            placeholder_zh,
            placeholder_en,
            width,
        } => {
            let Some(model) = state.texts.get(field_key) else {
                return row();
            };
            let placeholder = if lang.is_zh() {
                placeholder_zh
            } else {
                placeholder_en
            };
            TextInput::new(model)
                .width(Some(width))
                .placeholder(placeholder.to_string())
                .on_edit(move |app: &mut QraftApp| app.tool_text_mut(tool_id, field_key))
                .build(kit)
        }
        fields::FieldKind::Secret {
            placeholder_zh,
            placeholder_en,
            width,
        } => {
            let Some(model) = state.texts.get(field_key) else {
                return row();
            };
            let placeholder = if lang.is_zh() {
                placeholder_zh
            } else {
                placeholder_en
            };
            TextInput::new(model)
                .width(Some(width))
                .placeholder(placeholder.to_string())
                .secure()
                .on_edit(move |app: &mut QraftApp| app.tool_text_mut(tool_id, field_key))
                .build(kit)
        }
        fields::FieldKind::Number { min, max, step } => {
            let Some(number_state) = state.numbers.get(field_key) else {
                return row();
            };
            NumberField::new(number_state)
                .width(Some(96.0))
                .range(min..=max)
                .step(step)
                .integer()
                .on_change(move |app: &mut QraftApp, value| {
                    let state = app.tool_state(tool_id);
                    if let Some(value) = value {
                        state.set_value(field_key, serde_json::json!(value));
                    }
                    if let Some(number) = state.numbers.get_mut(field_key) {
                        number.set_value(value);
                    }
                })
                .build(kit)
        }
    };

    let _ = app;
    row()
        .w_full()
        .min_h(28.0)
        .items_center()
        .gap(12.0)
        .child(row().w(96.0).child(caption))
        .child(control)
}

struct ActionButton {
    label: &'static str,
    icon: &'static rune::Icon,
}

/// 26px ghost 动作（与 GPUI `config.rs` header action 一致）：图标 + 12px 文字，
/// 透明底、hover 出 accent；运行中由调用方替换为只读状态。
fn action_button(
    action: &ActionButton,
    theme: &Theme,
    on_press: impl Fn(&mut QraftApp) + 'static,
) -> El {
    row()
        .key("run-action")
        .role("button")
        .label(action.label.to_string())
        .focusable(true)
        .press_on_return()
        .h(26.0)
        .items_center()
        .gap(4.0)
        .px(6.0)
        .radius(4.0)
        .cursor(rune::Cursor::Pointer)
        .hover(theme.accent)
        .press(theme.accent_foreground.alpha(0.12))
        .on_press(on_press)
        .child(glyph(action.icon, 14.0, theme.muted_foreground))
        .child(
            rune::text(action.label)
                .font(TextStyle::new(12.0, 500.0))
                .color(theme.muted_foreground),
        )
}

fn ghost_action(
    icon: &'static rune::Icon,
    label: &str,
    enabled: bool,
    theme: &Theme,
    on_press: impl Fn(&mut QraftApp) + 'static,
) -> El {
    let mut button = row()
        .key(format!("action-{label}"))
        .role("button")
        .label(label.to_string())
        .focusable(enabled)
        .press_on_return()
        .h(26.0)
        .items_center()
        .gap(4.0)
        .px(6.0)
        .radius(4.0)
        .child(glyph(icon, 14.0, theme.muted_foreground))
        .child(
            rune::text(label.to_string())
                .font(TextStyle::new(12.0, 500.0))
                .color(theme.muted_foreground),
        );
    if enabled {
        button = button
            .cursor(rune::Cursor::Pointer)
            .hover(theme.accent)
            .press(theme.accent_foreground.alpha(0.12))
            .on_press(on_press);
    } else {
        button = button.opacity(0.5);
    }
    button
}

fn ghost_action_tx(
    icon: &'static rune::Icon,
    label: &str,
    enabled: bool,
    theme: &Theme,
    on_press: impl Fn(&mut QraftApp, &mut Tx) + 'static,
) -> El {
    let mut button = row()
        .key(format!("action-{label}"))
        .role("button")
        .label(label.to_string())
        .focusable(enabled)
        .press_on_return()
        .h(26.0)
        .items_center()
        .gap(4.0)
        .px(6.0)
        .radius(4.0)
        .child(glyph(icon, 14.0, theme.muted_foreground))
        .child(
            rune::text(label.to_string())
                .font(TextStyle::new(12.0, 500.0))
                .color(theme.muted_foreground),
        );
    if enabled {
        button = button
            .cursor(rune::Cursor::Pointer)
            .hover(theme.accent)
            .press(theme.accent_foreground.alpha(0.12))
            .on_press_tx(on_press);
    } else {
        button = button.opacity(0.5);
    }
    button
}

fn icon_action(
    icon: &'static rune::Icon,
    label: &'static str,
    theme: &Theme,
    on_press: impl Fn(&mut QraftApp) + 'static,
) -> El {
    rune::el()
        .key(format!("action-{label}"))
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .size(22.0, 20.0)
        .center()
        .radius(4.0)
        .hover(theme.foreground.alpha(0.06))
        .on_press(on_press)
        .child(glyph(icon, 13.0, theme.muted_foreground))
}

fn icon_action_tx(
    icon: &'static rune::Icon,
    label: &'static str,
    theme: &Theme,
    on_press: impl Fn(&mut QraftApp, &mut rune::Tx) + 'static,
) -> El {
    rune::el()
        .key(format!("action-{label}"))
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .size(22.0, 20.0)
        .center()
        .radius(4.0)
        .hover(theme.foreground.alpha(0.06))
        .on_press_tx(on_press)
        .child(glyph(icon, 13.0, theme.muted_foreground))
}

fn card_header(title: String, theme: &Theme, actions: El) -> El {
    row()
        .w_full()
        .h(26.0)
        .items_center()
        .justify_between()
        .px(8.0)
        .fill(theme.popover)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(
            rune::text(title)
                .font(TextStyle::new(12.0, 500.0))
                .color(theme.foreground)
                .grow(1.0)
                .min_w(0.0)
                .pl(4.0)
                .truncate(),
        )
        .child(actions)
}

fn status_bar(stats: tools::EditorStats, theme: &Theme, lang: Lang) -> El {
    let text = if lang.is_zh() {
        format!(
            "{} 字符  行 {}, 列 {}  空格:{} {}",
            stats.chars,
            stats.line,
            stats.column,
            stats.spaces,
            if stats.crlf { "CRLF" } else { "LF" }
        )
    } else {
        format!(
            "{} chars  Ln {}, Col {}  Spaces:{} {}",
            stats.chars,
            stats.line,
            stats.column,
            stats.spaces,
            if stats.crlf { "CRLF" } else { "LF" }
        )
    };
    row()
        .w_full()
        .h(22.0)
        .items_center()
        .justify_end()
        .gap(10.0)
        .px(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.input)
        .child(
            rune::text(text)
                .font(TextStyle::new(12.0, 400.0))
                .color(theme.muted_foreground),
        )
}

#[allow(clippy::too_many_arguments)]
fn input_card(
    _app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    tool_id: &'static str,
    run: &ActionButton,
    _body_height: f32,
) -> El {
    let mut actions = row().items_center().gap(2.0);
    if state.running {
        actions = actions.child(
            row()
                .items_center()
                .gap(4.0)
                .px(6.0)
                .child(glyph(&icons::LoaderCircle, 12.0, theme.muted_foreground))
                .child(
                    rune::text(bi(lang, "执行中", "Running"))
                        .font(ui::SMALL)
                        .color(theme.muted_foreground),
                ),
        );
    } else {
        actions = actions.child(action_button(run, theme, |app: &mut QraftApp| {
            tools::execute_current(app);
        }));
    }
    actions = actions.child(ghost_action(
        &icons::Trash2,
        bi(lang, "清空", "Clear"),
        true,
        theme,
        |app: &mut QraftApp| tools::clear_current(app),
    ));
    let header = card_header(bi(lang, "输入", "Input").to_string(), theme, actions);

    let area = TextArea::new(&state.input)
        .plain()
        .label("Input")
        .width(None)
        .rows(200)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
        .on_edit(move |app: &mut QraftApp| app.tool_input_mut(tool_id))
        .build(kit);

    col()
        .key("input-card")
        .h_full()
        .min_h(0.0)
        .w_full()
        .child(header)
        .child(area.w_full().grow(1.0).min_h(0.0))
        .child(status_bar(stats(&state.input), theme, lang))
}

#[allow(clippy::too_many_arguments)]
fn second_card(
    _app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    tool_id: &'static str,
    label_zh: String,
    label_en: String,
    _body_height: f32,
) -> El {
    let label = if lang.is_zh() { label_zh } else { label_en };
    let header = card_header(label, theme, row());
    let area = TextArea::new(&state.second)
        .plain()
        .label("Input B")
        .width(None)
        .rows(200)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
        .on_edit(move |app: &mut QraftApp| app.tool_second_mut(tool_id))
        .build(kit);
    col()
        .key("second-card")
        .h_full()
        .min_h(0.0)
        .w_full()
        .child(header)
        .child(area.w_full().grow(1.0).min_h(0.0))
        .child(status_bar(stats(&state.second), theme, lang))
}

#[allow(clippy::too_many_arguments)]
fn output_card(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    tool_id: &'static str,
    run: &ActionButton,
    body_height: f32,
    two_pane: bool,
) -> El {
    let mut actions = row().items_center().gap(2.0);
    if !two_pane {
        if state.running {
            actions = actions.child(
                row()
                    .items_center()
                    .gap(4.0)
                    .px(6.0)
                    .child(glyph(&icons::LoaderCircle, 12.0, theme.muted_foreground))
                    .child(
                        rune::text(bi(lang, "执行中", "Running"))
                            .font(ui::SMALL)
                            .color(theme.muted_foreground),
                    ),
            );
        } else {
            actions = actions.child(action_button(run, theme, |app: &mut QraftApp| {
                tools::execute_current(app);
            }));
        }
    }
    if let Preview::File {
        bytes,
        name,
        filter,
        extensions,
    } = &state.preview
    {
        let bytes = bytes.clone();
        let name = name.clone();
        let filter = *filter;
        let extensions = *extensions;
        actions = actions.child(icon_action_tx(
            &icons::Download,
            bi(lang, "保存", "Save"),
            theme,
            move |app: &mut QraftApp, tx: &mut Tx| {
                let mut options = FileDialogOptions {
                    title: bi(app.lang, "保存结果", "Save result").to_string(),
                    file_name: Some(name.clone()),
                    ..FileDialogOptions::default()
                };
                if !extensions.is_empty() {
                    options = options.filter(filter, extensions);
                }
                let bytes = bytes.clone();
                tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
                    if let Ok(Some(path)) = result {
                        if let Err(error) = std::fs::write(&path, &bytes) {
                            app.notify_error(
                                bi(app.lang, "保存失败", "Save failed").to_string(),
                                error.to_string(),
                            );
                        } else {
                            app.notify(
                                bi(app.lang, "已保存", "Saved").to_string(),
                                path.display().to_string(),
                            );
                        }
                    }
                });
            },
        ));
    }
    if tool_id == "qrcode_tool" {
        actions = actions.child(icon_action_tx(
            &icons::Download,
            bi(lang, "保存 SVG", "Save SVG"),
            theme,
            |app: &mut QraftApp, tx: &mut Tx| {
                let Some(state) = app.tools.get("qrcode_tool") else {
                    return;
                };
                let input = state.input.text.clone();
                if input.trim().is_empty() {
                    return;
                }
                let values = state.snapshot_values();
                match crate::tools::run::qr_svg(&input, &values) {
                    Ok(svg) => {
                        let options = FileDialogOptions {
                            title: bi(app.lang, "保存 SVG", "Save SVG").to_string(),
                            file_name: Some("qrcode.svg".to_string()),
                            ..FileDialogOptions::default()
                        }
                        .filter("SVG", &["svg"]);
                        tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
                            if let Ok(Some(path)) = result {
                                if let Err(error) = std::fs::write(&path, &svg) {
                                    app.notify_error(
                                        bi(app.lang, "保存失败", "Save failed").to_string(),
                                        error.to_string(),
                                    );
                                } else {
                                    app.notify(
                                        bi(app.lang, "已保存", "Saved").to_string(),
                                        path.display().to_string(),
                                    );
                                }
                            }
                        });
                    }
                    Err(error) => app.notify_error(
                        bi(app.lang, "生成失败", "Generation failed").to_string(),
                        error,
                    ),
                }
            },
        ));
    }
    actions = actions.child(ghost_action_tx(
        &icons::Copy,
        bi(lang, "复制", "Copy"),
        !state.output_text.is_empty(),
        theme,
        |app: &mut QraftApp, tx| tools::copy_output(app, tx),
    ));
    if let Some(status) = &state.status {
        actions = actions.child(
            rune::text(status.clone())
                .font(TextStyle::new(11.5, 400.0))
                .color(theme.muted_foreground),
        );
    }
    let header = card_header(bi(lang, "输出", "Output").to_string(), theme, actions);

    if let Preview::Color(color) = &state.preview {
        let color = *color;
        let area = TextArea::new(&state.output)
            .plain()
            .label("Output")
            .width(None)
            .rows(40)
            .max_height((body_height - 120.0).max(80.0))
            .read_only(true)
            .scroll_bar_styled(ui::scroll_style(kit, theme))
            .on_edit(move |app: &mut QraftApp| app.tool_output_mut(tool_id))
            .build(kit);
        return col()
            .key("output-card")
            .h_full()
            .min_h(0.0)
            .w_full()
            .child(header)
            .child(
                col().w_full().padding(12.0).child(
                    rune::el()
                        .w_full()
                        .h(96.0)
                        .radius(8.0)
                        .fill(color)
                        .border(1.0, theme.border),
                ),
            )
            .child(area.w_full())
            .child(status_bar(stats(&state.output), theme, lang));
    }

    let image = if let Preview::File { bytes, name, .. } = &state.preview {
        if is_image_name(name) {
            app.image_cache
                .as_ref()
                .map(|cache| cache.load(bytes.clone()))
        } else {
            None
        }
    } else {
        None
    };
    if let Some(image) = image {
        return col()
            .key("output-card")
            .h_full()
            .min_h(0.0)
            .w_full()
            .child(header)
            .child(
                rune::el()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .padding(12.0)
                    .pixels_fit(image.pixels(), rune::SurfaceFit::Fit),
            )
            .child(status_bar(stats(&state.output), theme, lang));
    }

    let area = TextArea::new(&state.output)
        .plain()
        .label("Output")
        .width(None)
        .rows(200)
        .read_only(true)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
        .on_edit(move |app: &mut QraftApp| app.tool_output_mut(tool_id))
        .build(kit);

    col()
        .key("output-card")
        .h_full()
        .min_h(0.0)
        .w_full()
        .child(header)
        .child(area.w_full().grow(1.0).min_h(0.0))
        .child(status_bar(stats(&state.output), theme, lang))
}

/// 文本编辑器：多标签工作区（左侧打开列表 + 标签条 + 语法高亮 + 查找替换）。
fn text_editor_panel(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    body_height: f32,
) -> El {
    let open_list = open_editors_card(app, theme, kit);
    let card = editor_card(app, state, theme, kit, lang, body_height);
    row()
        .h_full()
        .min_h(0.0)
        .w_full()
        .child(open_list)
        .child(card.grow(1.0))
}

fn open_editors_card(app: &QraftApp, theme: &Theme, kit: &Kit) -> El {
    let lang = app.lang;
    let active_text = app
        .tools
        .get("text_editor")
        .map(|state| state.input.text.as_str());
    let mut list = col().w_full().gap(1.0).px(4.0);
    for (index, tab) in app.editor.tabs.iter().enumerate() {
        let active = index == app.editor.active;
        let dirty = tab.dirty(if active { active_text } else { None });
        let mut list_row = row()
            .key(format!("editor-tab-list-{index}"))
            .role("button")
            .label(tab.name.clone())
            .focusable(true)
            .w_full()
            .h(28.0)
            .min_w(0.0)
            .items_center()
            .gap(6.0)
            .px(6.0)
            .radius(4.0)
            .cursor(rune::Cursor::Pointer)
            .child(glyph(&icons::FileCode, 13.0, theme.muted_foreground))
            .child(
                rune::text(tab.name.clone())
                    .font(ui::SMALL)
                    .color(if active {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    })
                    .grow(1.0)
                    .truncate(),
            );
        if dirty {
            list_row = list_row.child(rune::el().size(6.0, 6.0).radius(3.0).fill(theme.primary));
        }
        if active {
            list_row = list_row.fill(ui::active_fill(theme));
        } else {
            list_row = ui::interactive_row(list_row, theme, 4.0);
        }
        list = list.child(list_row.on_press(move |app: &mut QraftApp| {
            crate::tools::editor::switch(app, index);
        }));
    }
    col()
        .w(180.0)
        .h_full()
        .min_h(0.0)
        .fill(theme.card)
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.border)
        .child(
            row()
                .w_full()
                .h(30.0)
                .items_center()
                .px(10.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
                .child(
                    rune::text(bi(lang, "打开的编辑器", "Open editors"))
                        .font(ui::SMALL_MEDIUM)
                        .color(theme.muted_foreground),
                ),
        )
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .py(4.0)
                .scroll(ScrollSpec::default())
                .child(list)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        )
}

fn editor_card(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    body_height: f32,
) -> El {
    let active_text = current_editor_text(app);
    let mut tab_strip = row().items_center().gap(2.0).px(4.0);
    for (index, tab) in app.editor.tabs.iter().enumerate() {
        let active = index == app.editor.active;
        let dirty = tab.dirty(if active { Some(&active_text) } else { None });
        let mut tab_row = row()
            .key(format!("editor-tab-{index}"))
            .role("button")
            .label(tab.name.clone())
            .focusable(true)
            .h(24.0)
            .max_w(180.0)
            .min_w(64.0)
            .items_center()
            .gap(6.0)
            .px(8.0)
            .radius(5.0)
            .cursor(rune::Cursor::Pointer)
            .child(
                rune::text(tab.name.clone())
                    .font(ui::SMALL)
                    .color(if active {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    })
                    .truncate(),
            );
        if dirty {
            tab_row = tab_row.child(rune::el().size(6.0, 6.0).radius(3.0).fill(theme.primary));
        }
        tab_row = tab_row.child(
            rune::el()
                .key(format!("editor-tab-close-{index}"))
                .role("button")
                .label("close")
                .size(16.0, 16.0)
                .center()
                .radius(3.0)
                .hover(theme.foreground.alpha(0.08))
                .on_press(move |app: &mut QraftApp| {
                    crate::tools::editor::close_tab(app, index);
                })
                .child(glyph(&icons::X, 10.0, theme.muted_foreground)),
        );
        if active {
            tab_row = tab_row.fill(theme.muted);
        } else {
            tab_row = ui::interactive_row(tab_row, theme, 5.0);
        }
        tab_strip = tab_strip.child(tab_row.on_press(move |app: &mut QraftApp| {
            crate::tools::editor::switch(app, index);
        }));
    }

    let actions = row()
        .items_center()
        .gap(1.0)
        .child(icon_action(
            &icons::Plus,
            bi(lang, "新建", "New"),
            theme,
            |app: &mut QraftApp| crate::tools::editor::new_tab(app),
        ))
        .child(icon_action(
            &icons::Search,
            bi(lang, "查找", "Find"),
            theme,
            |app: &mut QraftApp| app.editor.find.open = true,
        ))
        .child(icon_action_tx(
            &icons::Save,
            bi(lang, "保存", "Save"),
            theme,
            |app: &mut QraftApp, tx: &mut Tx| crate::tools::editor::save_active(app, tx),
        ))
        .child(icon_action_tx(
            &icons::Download,
            bi(lang, "另存为", "Save as"),
            theme,
            |app: &mut QraftApp, tx: &mut Tx| crate::tools::editor::save_as(app, tx),
        ));

    let tabs = row()
        .w_full()
        .h(32.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
        .child(row().grow(1.0).min_w(0.0).scroll_x().child(tab_strip))
        .child(actions);

    let breadcrumb = active_tab_path(app).map_or_else(
        || bi(lang, "未命名", "Untitled").to_string(),
        |path| path.display().to_string(),
    );
    let mut content_height = (body_height - 32.0 - 22.0 - 20.0).max(120.0);
    let mut find_area = None;
    if app.editor.find.open {
        let found = crate::tools::editor::matches(app);
        let (count, invalid) = (found.as_ref().map_or(0, Vec::len), found.is_err());
        let options = row()
            .items_center()
            .gap(4.0)
            .child(find_toggle(
                "Aa",
                app.editor.find.case_sensitive,
                theme,
                |app: &mut QraftApp| {
                    app.editor.find.case_sensitive = !app.editor.find.case_sensitive;
                },
            ))
            .child(find_toggle(
                bi(lang, "整词", "Word"),
                app.editor.find.whole_word,
                theme,
                |app: &mut QraftApp| {
                    app.editor.find.whole_word = !app.editor.find.whole_word;
                },
            ))
            .child(find_toggle(
                ".*",
                app.editor.find.regex,
                theme,
                |app: &mut QraftApp| app.editor.find.regex = !app.editor.find.regex,
            ))
            .child(find_toggle(
                bi(lang, "替换", "Replace"),
                app.editor.find.show_replace,
                theme,
                |app: &mut QraftApp| {
                    app.editor.find.show_replace = !app.editor.find.show_replace;
                },
            ));
        let status = if invalid {
            bi(lang, "正则无效", "Invalid regex").to_string()
        } else {
            format!("{count}")
        };
        let mut find_row = row()
            .w_full()
            .items_center()
            .gap(6.0)
            .px(8.0)
            .py(5.0)
            .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
            .child(
                TextInput::new(&app.editor.find.query)
                    .width(None)
                    .placeholder(bi(lang, "查找", "Find").to_string())
                    .on_edit(|app: &mut QraftApp| &mut app.editor.find.query)
                    .build(kit)
                    .grow(1.0),
            )
            .child(options)
            .child(
                rune::text(status)
                    .font(ui::SMALL)
                    .color(theme.muted_foreground),
            )
            .child(icon_action(
                &icons::ChevronUp,
                bi(lang, "上一个", "Previous"),
                theme,
                |app: &mut QraftApp| crate::tools::editor::find_step(app, false),
            ))
            .child(icon_action(
                &icons::ChevronDown,
                bi(lang, "下一个", "Next"),
                theme,
                |app: &mut QraftApp| crate::tools::editor::find_step(app, true),
            ));
        if app.editor.find.show_replace {
            find_row = find_row.child(
                TextInput::new(&app.editor.find.replace)
                    .width(None)
                    .placeholder(bi(lang, "替换为", "Replace with").to_string())
                    .on_edit(|app: &mut QraftApp| &mut app.editor.find.replace)
                    .build(kit)
                    .grow(1.0),
            );
            find_row = find_row
                .child(
                    row()
                        .h(24.0)
                        .px(8.0)
                        .center()
                        .radius(4.0)
                        .fill(theme.muted)
                        .cursor(rune::Cursor::Pointer)
                        .child(
                            rune::text(bi(lang, "替换", "Replace"))
                                .font(ui::SMALL)
                                .color(theme.foreground),
                        )
                        .on_press(|app: &mut QraftApp| {
                            crate::tools::editor::replace_current(app);
                        }),
                )
                .child(
                    row()
                        .h(24.0)
                        .px(8.0)
                        .center()
                        .radius(4.0)
                        .fill(theme.primary)
                        .cursor(rune::Cursor::Pointer)
                        .child(
                            rune::text(bi(lang, "全部替换", "Replace all"))
                                .font(ui::SMALL)
                                .color(theme.primary_foreground),
                        )
                        .on_press(|app: &mut QraftApp| {
                            let count = crate::tools::editor::replace_all(app);
                            app.notify(
                                bi(app.lang, "已替换", "Replaced").to_string(),
                                format!("{count} {}", bi(app.lang, "处匹配", "occurrences")),
                            );
                        }),
                );
        }
        find_area = Some(find_row);
        content_height = (content_height - 38.0).max(100.0);
    }

    let text = &state.input.text;
    let language = crate::tools::editor::language_for(active_tab_path(app));
    let spans = if text.len() <= 1_500_000 {
        rune_kit::syntax::SyntaxTheme::from_kit(kit)
            .spans(&app.editor.highlighter.highlight(language, text), 0)
    } else {
        Vec::new()
    };
    let area = TextArea::new(&state.input)
        .plain()
        .label("Text")
        .width(None)
        .rows(400)
        .max_height(content_height.max(160.0))
        .scroll_bar_styled(ui::scroll_style(kit, theme))
        .spans(spans)
        .on_edit(|app: &mut QraftApp| &mut app.tool_state("text_editor").input)
        .build(kit);

    let mut card = col()
        .key("text-editor-card")
        .h_full()
        .min_h(0.0)
        .w_full()
        .radius(8.0)
        .fill(theme.card)
        .border(1.0, theme.border)
        .child(tabs)
        .child(
            row()
                .w_full()
                .h(22.0)
                .items_center()
                .px(10.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
                .child(
                    rune::text(breadcrumb)
                        .font(ui::SMALL.mono())
                        .color(theme.muted_foreground)
                        .truncate(),
                ),
        );
    if let Some(finder) = find_area {
        card = card.child(finder);
    }
    card.child(area.w_full().h(content_height.max(160.0)))
        .child(status_bar(stats(&state.input), theme, lang))
}

fn current_editor_text(app: &QraftApp) -> String {
    app.tools
        .get("text_editor")
        .map_or_else(String::new, |state| state.input.text.clone())
}

fn active_tab_path(app: &QraftApp) -> Option<&std::path::Path> {
    app.editor.active_tab().and_then(|tab| tab.path.as_deref())
}

fn find_toggle(
    label: &str,
    active: bool,
    theme: &Theme,
    action: impl Fn(&mut QraftApp) + 'static,
) -> El {
    row()
        .h(22.0)
        .px(6.0)
        .center()
        .radius(4.0)
        .fill(if active { theme.accent } else { theme.muted })
        .cursor(rune::Cursor::Pointer)
        .child(
            rune::text(label.to_string())
                .font(TextStyle::new(10.5, 500.0))
                .color(if active {
                    theme.accent_foreground
                } else {
                    theme.muted_foreground
                }),
        )
        .on_press(action)
}
fn is_image_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["png", "jpg", "jpeg", "webp", "gif", "bmp"]
        .iter()
        .any(|extension| lower.ends_with(extension))
}
