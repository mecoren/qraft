//! 工具页：配置栏 + 双栏编辑器卡片 / 单栏结果。
//!
//! 布局契约与 Tauri/GPUI 版一致：配置区在顶部卡片，主区左右分栏可拖拽；
//! 编辑器卡片 = 26px 标题栏 + 文本区 + 状态栏。

use rune::{El, FileDialogOptions, Key, KeyEvent, LineFill, ScrollSpec, Tx, col, row};
use rune_kit::shell::SplitPane;
use rune_kit::{
    HoverCard, Kit, Menu, MenuEntry, MenuItem, NumberField, Progress, ScrollBar as _,
    SegmentedControl, Select, Switch, TextArea, TextInput,
};

use crate::app::{EditorMenu, QraftApp};
use crate::catalog::icons;
use crate::i18n::{Lang, bi};
use crate::logic::text_ops;
use crate::theme::Theme;
use crate::tools::editor::{ENCODING_OPTIONS, Eol, IndentSettings, LANGUAGE_GROUPS};
use crate::tools::{self, Preview, ToolState, fields, stats};
use crate::ui::{self, glyph};

/// 工具页。
pub fn render(
    app: &QraftApp,
    theme: &Theme,
    kit: &Kit,
    width: f32,
    height: f32,
    cx: &rune::Cx<QraftApp>,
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
        return crate::ui::documents::render(
            app, state, theme, kit, lang, cx, width, height, layers,
        );
    }
    let specs: Vec<fields::FieldSpec> = fields::fields(tool_id)
        .into_iter()
        .filter(|spec| fields::shown(spec, state))
        .collect();
    let picker = if tool_id == "folder_analyzer" && state.str_value("mode") == "file" {
        Some(fields::FilePicker {
            zh: "选择文件",
            en: "Choose a file",
            extensions: &[],
            folder: false,
        })
    } else {
        fields::file_picker(tool_id)
    };
    let two_pane = fields::two_pane(tool_id);

    let (config_height, body_height) = tool_body_metrics(
        height,
        specs.len(),
        state.error.is_some(),
        app.config_collapsed,
    );
    let config_body_height = (config_height - CONFIG_HEADER_HEIGHT).max(0.0);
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

    let config = if specs.is_empty() {
        None
    } else {
        Some(config_card(
            app,
            state,
            theme,
            kit,
            lang,
            tool_id,
            &specs,
            config_body_height,
            app.config_collapsed,
            layers,
        ))
    };
    let error_el = state.error.as_ref().map(|error| {
        row()
            .role("alert")
            .live_region(rune::LiveRegion::Assertive)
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
                    .font(ui::body())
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
        return text_page.child(text_editor_panel(
            app,
            state,
            theme,
            kit,
            lang,
            body_height,
            cx,
            layers,
        ));
    }

    if tool_id == "json_minifier" {
        return text_processor_panel(app, state, theme, kit, lang, height, layers);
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
        layers,
    );

    let body = if two_pane {
        let input = input_card(app, state, theme, kit, lang, tool_id, &run, picker, layers);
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
    if fields::document_tabs(tool_id) {
        card = card.child(document_tabs_strip(state, theme, lang));
        if let Some(bar) = json_rename_bar(state, theme, kit, lang) {
            card = card.child(bar);
        }
        if let Some(bar) = json_close_bar(state, theme, lang) {
            card = card.child(bar);
        }
    }
    if tool_id == "text_compare" {
        card = card.child(compare_tabs_strip(state, theme, lang));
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
        .font(ui::body())
        .color(theme.muted_foreground),
    )
}

/// 配置栏标题行高度。
const CONFIG_HEADER_HEIGHT: f32 = 28.0;
/// 单条配置行估算高度（含 2px 行距）。
const CONFIG_ROW_HEIGHT: f32 = 30.0;

/// 计算配置区与主区高度：配置区上限为可用高度的 45%，超长配置在卡片内滚动，
/// 折叠时仅保留 28px 标题行；始终给主区留出至少 140px，避免最小窗口下溢出。
fn tool_body_metrics(
    height: f32,
    spec_count: usize,
    has_error: bool,
    collapsed: bool,
) -> (f32, f32) {
    let error_height = if has_error { 38.0 } else { 0.0 };
    let available = height - 32.0 - 16.0 - 12.0 - error_height - 8.0;
    if spec_count == 0 {
        return (0.0, available.max(140.0));
    }
    if collapsed {
        return (
            CONFIG_HEADER_HEIGHT,
            (available - CONFIG_HEADER_HEIGHT).max(140.0),
        );
    }
    let full = CONFIG_ROW_HEIGHT.mul_add(spec_count as f32, CONFIG_HEADER_HEIGHT + 16.0);
    let max_for_body = (available - 140.0).max(CONFIG_HEADER_HEIGHT + 16.0);
    let cap = max_for_body.min((height * 0.45).max(120.0));
    let config_height = full.min(cap);
    (config_height, (available - config_height).max(140.0))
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
    body_height: f32,
    collapsed: bool,
    layers: &mut Vec<El>,
) -> El {
    let has_segmented = fields
        .iter()
        .any(|field| matches!(&field.kind, crate::tools::fields::FieldKind::Segmented(_)));
    let hint = if collapsed {
        if lang.is_zh() {
            format!("已折叠 · {} 项参数", fields.len())
        } else {
            let noun = if fields.len() == 1 {
                "option"
            } else {
                "options"
            };
            format!("Collapsed · {} {noun}", fields.len())
        }
    } else if has_segmented {
        bi(
            lang,
            "方向、模式与输出格式选项",
            "Direction, mode and output options",
        )
        .to_string()
    } else {
        bi(lang, "工具参数与输出选项", "Tool options and output").to_string()
    };
    let toggle_label = bi(
        lang,
        if collapsed {
            "展开配置"
        } else {
            "折叠配置"
        },
        if collapsed {
            "Expand configuration"
        } else {
            "Collapse configuration"
        },
    );
    let toggle = icon_action(
        if collapsed {
            &icons::ChevronDown
        } else {
            &icons::ChevronUp
        },
        toggle_label,
        theme,
        |app: &mut QraftApp| app.config_collapsed = !app.config_collapsed,
    )
    .key("config-toggle");
    let mut card = col()
        .w_full()
        .shrink()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(
            row()
                .w_full()
                .h(CONFIG_HEADER_HEIGHT)
                .items_center()
                .justify_between()
                .gap(8.0)
                .px(12.0)
                .fill(theme.popover)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(
                    rune::row()
                        .items_center()
                        .gap(6.0)
                        .child(glyph(
                            &icons::SlidersHorizontal,
                            13.0,
                            theme.muted_foreground,
                        ))
                        .child(
                            rune::text(bi(lang, "配置", "Configuration"))
                                .font(ui::small_medium())
                                .color(theme.foreground),
                        ),
                )
                .child(
                    row()
                        .items_center()
                        .justify_end()
                        .gap(4.0)
                        .grow(1.0)
                        .min_w(0.0)
                        .child({
                            let hint_text = hint.clone();
                            rune::text(hint)
                                .font(ui::small())
                                .color(theme.muted_foreground)
                                .min_w(0.0)
                                .truncate()
                                .help_when_truncated(hint_text)
                        })
                        .child(toggle),
                ),
        );
    if collapsed || body_height <= 0.0 {
        return card;
    }
    let mut rows = col().w_full().gap(2.0);
    for field in fields {
        rows = rows.child(config_row(
            app, state, theme, kit, lang, tool_id, field, layers,
        ));
    }
    card = card.child(
        col()
            .w_full()
            .h(body_height)
            .scroll(ScrollSpec::default())
            .scroll_edge_fade(12.0)
            .scroll_bar_styled(ui::scroll_style(kit, theme))
            .child(col().w_full().px(12.0).py(8.0).gap(2.0).child(rows)),
    );
    card
}

/// 「选择文件 / 文件夹」按钮；点击后走系统文件对话框。
fn choose_file_button(
    picker: fields::FilePicker,
    theme: &Theme,
    lang: Lang,
    tool_id: &'static str,
) -> El {
    let label = if lang.is_zh() { picker.zh } else { picker.en };
    row()
        .key("choose-file")
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .h(26.0)
        .items_center()
        .gap(6.0)
        .px(10.0)
        .radius(6.0)
        .fill(theme.muted)
        .border(1.0, theme.border)
        .cursor(rune::Cursor::Pointer)
        .hover(theme.foreground.alpha(0.05))
        .on_press(move |_app: &mut QraftApp, tx: &mut Tx| {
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
        .child(glyph(
            if picker.folder {
                &icons::FolderOpen
            } else {
                &icons::FileText
            },
            13.0,
            theme.muted_foreground,
        ))
        .child(
            rune::text(if picker.folder {
                bi(lang, "选择文件夹", "Choose folder")
            } else {
                bi(lang, "选择文件", "Choose file")
            })
            .font(ui::small())
            .color(theme.foreground),
        )
}

/// 文件类工具的空态拖放区（也接受点击选择）。
fn dropzone(
    state: &ToolState,
    picker: fields::FilePicker,
    theme: &Theme,
    lang: Lang,
    tool_id: &'static str,
) -> El {
    let folder = picker.folder;
    let hint = if folder {
        bi(
            lang,
            "把文件夹拖到这里，或点击选择文件夹",
            "Drop a folder here, or click to choose one",
        )
    } else {
        bi(
            lang,
            "把文件拖到这里，或点击选择文件",
            "Drop a file here, or click to choose one",
        )
    };
    let current = state.file.as_ref().map(|path| path.display().to_string());
    let mut body = col()
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .items_center()
        .justify_center()
        .gap(8.0)
        .child(ui::icon_box(
            if folder {
                &icons::Folder
            } else {
                &icons::Upload
            },
            44.0,
            21.0,
            theme.primary.alpha(if theme.light { 0.08 } else { 0.14 }),
            theme.primary,
        ));
    if let Some(path) = &current {
        let path_text = path.clone();
        body = body
            .child(
                rune::text(path_text.clone())
                    .font(ui::body_medium())
                    .color(theme.foreground)
                    .max_w(520.0)
                    .truncate()
                    .help_when_truncated(path_text),
            )
            .child(
                rune::text(bi(lang, "拖入新文件可替换", "Drop another file to replace"))
                    .font(ui::small())
                    .color(theme.muted_foreground),
            );
    } else {
        body = body.child(
            rune::text(hint)
                .font(ui::body())
                .color(theme.muted_foreground)
                .wrap(),
        );
    }
    let mut actions = row()
        .items_center()
        .gap(8.0)
        .child(choose_file_button(picker, theme, lang, tool_id));
    actions = actions.child(if current.is_some() {
        icon_action(
            &icons::X,
            bi(lang, "清除文件", "Clear file"),
            theme,
            move |app: &mut QraftApp| {
                app.tool_state(tool_id).file = None;
                if tool_id == "hash_calculator" {
                    app.tool_state(tool_id)
                        .set_value("source", serde_json::Value::String("text".to_string()));
                }
            },
        )
    } else {
        rune::el()
    });
    body = body.child(actions);
    col()
        .key("dropzone")
        .grow(1.0)
        .min_h(0.0)
        .w_full()
        .items_center()
        .justify_center()
        .fill(theme.card)
        .border(1.0, theme.border)
        .border_dash(5.0, 4.0)
        .radius(14.0)
        .child(body)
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
    let hint = if lang.is_zh() {
        field.hint_zh
    } else {
        field.hint_en
    };
    let mut caption = rune::text(label.to_string())
        .font(ui::small())
        .color(theme.muted_foreground)
        .truncate();
    caption = if let Some(hint) = hint {
        caption.help(hint.to_string())
    } else {
        caption.help_when_truncated(label.to_string())
    };

    let _ = app;
    row()
        .key(format!("config-field-{}", field.key))
        .w_full()
        .min_h(28.0)
        .items_center()
        .gap(12.0)
        .child(row().w(96.0).child(caption))
        .child(
            field_control(state, theme, kit, lang, tool_id, field, false, layers)
                .unwrap_or_else(row),
        )
}

/// 渲染单个字段控件；复合行（`Group`）把可见子控件平铺在同一行。
#[allow(clippy::too_many_arguments)]
fn field_control(
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    tool_id: &'static str,
    field: &fields::FieldSpec,
    show_label: bool,
    layers: &mut Vec<El>,
) -> Option<El> {
    let label = if lang.is_zh() { field.zh } else { field.en };
    let field_key = field.key;
    match field.kind {
        fields::FieldKind::Segmented(choices) => {
            let labels: Vec<&str> = choices
                .iter()
                .map(|choice| if lang.is_zh() { choice.zh } else { choice.en })
                .collect();
            let current = choices
                .iter()
                .position(|choice| choice.value == state.str_value(field_key))
                .unwrap_or(0);
            Some(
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
                    .build(kit),
            )
        }
        fields::FieldKind::Toggle => {
            let current = state.bool_value(field_key);
            let switch = Switch::new(current)
                .label(label.to_string())
                .hide_label()
                .on_toggle(move |app: &mut QraftApp| {
                    let state = app.tool_state(tool_id);
                    let next = !state.bool_value(field_key);
                    state.set_value(field_key, serde_json::Value::Bool(next));
                })
                .build(kit);
            if show_label {
                Some(
                    row()
                        .items_center()
                        .gap(6.0)
                        .child(
                            rune::text(label.to_string())
                                .font(ui::small())
                                .color(theme.muted_foreground),
                        )
                        .child(switch),
                )
            } else {
                Some(switch)
            }
        }
        fields::FieldKind::Select(choices) => Some(select_control(
            state, kit, lang, tool_id, field_key, label, choices, layers,
        )),
        fields::FieldKind::SelectDynamic(choices) => Some(select_control(
            state,
            kit,
            lang,
            tool_id,
            field_key,
            label,
            choices(state),
            layers,
        )),
        fields::FieldKind::Group(_) => {
            let mut controls = row().items_center().flex_wrap().gap(10.0);
            let children = fields::visible_children(field, state);
            for (index, child) in children.iter().enumerate() {
                if index > 0 {
                    controls = controls.child(row().w(1.0).h(16.0).fill(theme.border));
                }
                if let Some(control) =
                    field_control(state, theme, kit, lang, tool_id, child, true, layers)
                {
                    controls = controls.child(control);
                }
            }
            Some(controls)
        }
        fields::FieldKind::Text {
            placeholder_zh,
            placeholder_en,
            width,
        } => {
            let model = state.texts.get(field_key)?;
            let placeholder = if lang.is_zh() {
                placeholder_zh
            } else {
                placeholder_en
            };
            Some(
                TextInput::new(model)
                    .width(Some(width))
                    .label(label.to_string())
                    .placeholder(placeholder.to_string())
                    .on_edit(move |app: &mut QraftApp| app.tool_text_mut(tool_id, field_key))
                    .build(kit),
            )
        }
        fields::FieldKind::Secret {
            placeholder_zh,
            placeholder_en,
            width,
        } => {
            let model = state.texts.get(field_key)?;
            let placeholder = if lang.is_zh() {
                placeholder_zh
            } else {
                placeholder_en
            };
            Some(
                TextInput::new(model)
                    .width(Some(width))
                    .label(label.to_string())
                    .placeholder(placeholder.to_string())
                    .secure()
                    .on_edit(move |app: &mut QraftApp| app.tool_text_mut(tool_id, field_key))
                    .build(kit),
            )
        }
        fields::FieldKind::Number { min, max, step } => {
            let number_state = state.numbers.get(field_key)?;
            Some(
                NumberField::new(number_state)
                    .width(Some(96.0))
                    .label(label.to_string())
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
                    .build(kit),
            )
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn select_control(
    state: &ToolState,
    kit: &Kit,
    lang: Lang,
    tool_id: &'static str,
    field_key: &'static str,
    label: &'static str,
    choices: &'static [fields::Choice],
    layers: &mut Vec<El>,
) -> El {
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
        .label(label.to_string())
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
        .radius(6.0)
        .cursor(rune::Cursor::Pointer)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .on_press(on_press)
        .child(glyph(action.icon, 14.0, theme.muted_foreground))
        .child(
            rune::text(action.label)
                .font(ui::small_medium())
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
        .radius(6.0)
        .child(glyph(icon, 14.0, theme.muted_foreground))
        .child(
            rune::text(label.to_string())
                .font(ui::small_medium())
                .color(theme.muted_foreground),
        );
    if enabled {
        button = button
            .cursor(rune::Cursor::Pointer)
            .hover(ui::hover_fill(theme))
            .press(ui::press_fill(theme))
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
        .radius(6.0)
        .child(glyph(icon, 14.0, theme.muted_foreground))
        .child(
            rune::text(label.to_string())
                .font(ui::small_medium())
                .color(theme.muted_foreground),
        );
    if enabled {
        button = button
            .cursor(rune::Cursor::Pointer)
            .hover(ui::hover_fill(theme))
            .press(ui::press_fill(theme))
            .on_press(on_press);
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
        .press_on_return()
        .help(label.to_string())
        .size(22.0, 20.0)
        .center()
        .radius(6.0)
        .hover(theme.foreground.alpha(0.06))
        .press(theme.foreground.alpha(0.12))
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
        .press_on_return()
        .help(label.to_string())
        .size(22.0, 20.0)
        .center()
        .radius(6.0)
        .hover(theme.foreground.alpha(0.06))
        .press(theme.foreground.alpha(0.12))
        .on_press(on_press)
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
                .font(ui::small_medium())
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
                .font(ui::small())
                .color(theme.muted_foreground),
        )
}

/// 关闭编辑器状态栏的全部菜单与子菜单。
fn close_editor_menus(app: &mut QraftApp) {
    app.editor_menu = None;
    app.editor_encoding_reopen_open = false;
    app.editor_encoding_save_open = false;
    app.editor_indent_width_open = false;
    app.editor_language_group = None;
}

/// 打开 / 收起指定状态栏菜单（同一时间只开一个）。
fn toggle_editor_menu(app: &mut QraftApp, menu: crate::app::EditorMenu) {
    let same = app.editor_menu == Some(menu);
    close_editor_menus(app);
    if !same {
        app.editor_menu = Some(menu);
    }
}

/// 状态栏文本徽标（Menu 触发器）；样式与 Monaco 状态栏条目一致。
fn status_badge(label: String, theme: &Theme) -> El {
    row()
        .role("button")
        .label(label.clone())
        .focusable(true)
        .press_on_return()
        .help(label.clone())
        .h(20.0)
        .px(6.0)
        .center()
        .radius(6.0)
        .hover(theme.foreground.alpha(0.06))
        .press(theme.foreground.alpha(0.12))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .cursor(rune::Cursor::Pointer)
        .child(
            rune::text(label)
                .font(ui::small())
                .color(theme.muted_foreground),
        )
}

/// 编码菜单条目（直接切换 / 重新打开 / 保存共用）。
fn encoding_entries(
    lang: Lang,
    current: &str,
    action: fn(&mut QraftApp, &'static str),
) -> Vec<MenuEntry> {
    ENCODING_OPTIONS
        .iter()
        .map(|(id, zh, en)| {
            let id = *id;
            MenuEntry::item(
                MenuItem::new(bi(lang, zh, en))
                    .checked(id == current)
                    .on_select(move |app: &mut QraftApp| {
                        action(app, id);
                        close_editor_menus(app);
                    }),
            )
        })
        .collect()
}

/// 「通过编码重新打开」的落地与错误提示。
fn reopen_encoding(app: &mut QraftApp, encoding: &'static str) {
    match crate::tools::editor::reopen_with_encoding(app, encoding) {
        Ok(()) => app.notify(
            bi(app.lang, "已重新打开", "Reopened").to_string(),
            bi(
                app.lang,
                "按所选编码重新读取文件",
                "File re-read with the selected encoding",
            )
            .to_string(),
        ),
        Err(message) => app.notify_error(
            bi(app.lang, "重新打开失败", "Reopen failed").to_string(),
            message,
        ),
    }
}

/// 「通过编码保存」的落地与错误提示。
fn save_encoding(app: &mut QraftApp, encoding: &'static str) {
    match crate::tools::editor::save_with_encoding(app, encoding) {
        Ok(()) => app.notify(
            bi(app.lang, "已保存", "Saved").to_string(),
            bi(
                app.lang,
                "已按所选编码写回",
                "Saved with the selected encoding",
            )
            .to_string(),
        ),
        Err(message) => {
            app.notify_error(bi(app.lang, "保存失败", "Save failed").to_string(), message);
        }
    }
}

/// 编辑器诊断摘要（缓存快照投影，避免状态栏直接扫描全文）。
struct EditorDiagnostics {
    count: usize,
    symbols: usize,
    first: Option<(usize, usize, String)>,
}

/// 编辑器状态栏：左侧编码 / 行尾 / 缩进 / 语言菜单，右侧光标与字符统计。
#[allow(clippy::too_many_arguments)]
fn editor_status_bar(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    diagnostics: Option<&EditorDiagnostics>,
    editor_stats: crate::tools::EditorStats,
    layers: &mut Vec<El>,
) -> El {
    let Some(tab) = app.editor.active_tab() else {
        return status_bar(stats(&state.input), theme, lang);
    };
    let encoding = tab.encoding.clone();
    let eol = tab.eol;
    let indent = tab.indent;
    let language = tab.language.clone();
    let has_path = tab.path.is_some();
    let encoding_label = ENCODING_OPTIONS
        .iter()
        .find(|(id, _, _)| *id == encoding.as_str())
        .map_or_else(
            || encoding.clone(),
            |(_, zh, en)| bi(lang, zh, en).to_string(),
        );

    let mut encoding_menu = Menu::new("editor-encoding-menu")
        .label(bi(lang, "文件编码", "File encoding"))
        .open(app.editor_menu == Some(crate::app::EditorMenu::Encoding))
        .min_width(220.0)
        .on_close(close_editor_menus);
    if has_path {
        encoding_menu = encoding_menu
            .item(
                MenuItem::new(bi(lang, "通过编码重新打开", "Reopen with encoding"))
                    .submenu(
                        encoding_entries(lang, &encoding, reopen_encoding),
                        app.editor_encoding_reopen_open,
                    )
                    .on_submenu(|app: &mut QraftApp, open| {
                        app.editor_encoding_reopen_open = open;
                    }),
            )
            .item(
                MenuItem::new(bi(lang, "通过编码保存", "Save with encoding"))
                    .submenu(
                        encoding_entries(lang, &encoding, save_encoding),
                        app.editor_encoding_save_open,
                    )
                    .on_submenu(|app: &mut QraftApp, open| {
                        app.editor_encoding_save_open = open;
                    }),
            )
            .separator();
    }
    for (id, zh, en) in ENCODING_OPTIONS {
        let id = *id;
        encoding_menu = encoding_menu.item(
            MenuItem::new(bi(lang, zh, en))
                .checked(id == encoding.as_str())
                .on_select(move |app: &mut QraftApp| {
                    crate::tools::editor::set_encoding(app, id);
                    close_editor_menus(app);
                }),
        );
    }
    let encoding_trigger = encoding_menu
        .trigger(
            status_badge(encoding_label, theme).on_press(|app: &mut QraftApp| {
                toggle_editor_menu(app, EditorMenu::Encoding);
            }),
        )
        .build(kit, layers);

    let mut eol_menu = Menu::new("editor-eol-menu")
        .label(bi(lang, "行尾序列", "Line ending"))
        .open(app.editor_menu == Some(crate::app::EditorMenu::Eol))
        .min_width(180.0)
        .on_close(close_editor_menus);
    for (value, label) in [(Eol::Lf, "LF"), (Eol::Crlf, "CRLF")] {
        eol_menu = eol_menu.item(MenuItem::new(label).checked(eol == value).on_select(
            move |app: &mut QraftApp| {
                crate::tools::editor::set_eol(app, value);
                close_editor_menus(app);
            },
        ));
    }
    let eol_trigger = eol_menu
        .trigger(
            status_badge(eol.id().to_uppercase(), theme).on_press(|app: &mut QraftApp| {
                toggle_editor_menu(app, EditorMenu::Eol);
            }),
        )
        .build(kit, layers);

    let indent_label = if indent.insert_spaces {
        format!("{}:{}", bi(lang, "空格", "Spaces"), indent.tab_size)
    } else {
        format!("Tab:{}", indent.tab_size)
    };
    let width_entries: Vec<MenuEntry> = [1u8, 2, 4, 8]
        .into_iter()
        .map(|width| {
            MenuEntry::item(
                MenuItem::new(width.to_string())
                    .checked(indent.tab_size == width)
                    .on_select(move |app: &mut QraftApp| {
                        crate::tools::editor::set_indent(
                            app,
                            IndentSettings {
                                tab_size: width,
                                ..indent
                            },
                        );
                        close_editor_menus(app);
                    }),
            )
        })
        .collect();
    let indent_menu = Menu::new("editor-indent-menu")
        .label(bi(lang, "缩进", "Indentation"))
        .open(app.editor_menu == Some(crate::app::EditorMenu::Indent))
        .min_width(220.0)
        .on_close(close_editor_menus)
        .item(
            MenuItem::new(bi(lang, "使用空格缩进", "Indent using spaces"))
                .checked(indent.insert_spaces)
                .on_select(move |app: &mut QraftApp| {
                    crate::tools::editor::set_indent(
                        app,
                        IndentSettings {
                            insert_spaces: true,
                            ..indent
                        },
                    );
                    close_editor_menus(app);
                }),
        )
        .item(
            MenuItem::new(bi(lang, "使用制表符缩进", "Indent using tabs"))
                .checked(!indent.insert_spaces)
                .on_select(move |app: &mut QraftApp| {
                    crate::tools::editor::set_indent(
                        app,
                        IndentSettings {
                            insert_spaces: false,
                            ..indent
                        },
                    );
                    close_editor_menus(app);
                }),
        )
        .item(
            MenuItem::new(bi(lang, "缩进宽度", "Indent width"))
                .submenu(width_entries, app.editor_indent_width_open)
                .on_submenu(|app: &mut QraftApp, open| {
                    app.editor_indent_width_open = open;
                }),
        )
        .separator()
        .item(
            MenuItem::new(bi(lang, "从内容检测", "Detect from content")).on_select(
                |app: &mut QraftApp| {
                    crate::tools::editor::detect_indent_from_content(app);
                    close_editor_menus(app);
                },
            ),
        )
        .item(
            MenuItem::new(bi(lang, "转换为空格", "Convert to spaces")).on_select(
                |app: &mut QraftApp| {
                    crate::tools::editor::convert_active_indent(app, true);
                    close_editor_menus(app);
                },
            ),
        )
        .item(
            MenuItem::new(bi(lang, "转换为制表符", "Convert to tabs")).on_select(
                |app: &mut QraftApp| {
                    crate::tools::editor::convert_active_indent(app, false);
                    close_editor_menus(app);
                },
            ),
        )
        .item(
            MenuItem::new(bi(lang, "裁剪行尾空白", "Trim trailing whitespace")).on_select(
                |app: &mut QraftApp| {
                    crate::tools::editor::trim_active_trailing(app);
                    close_editor_menus(app);
                },
            ),
        );
    let indent_trigger = indent_menu
        .trigger(
            status_badge(indent_label, theme).on_press(|app: &mut QraftApp| {
                toggle_editor_menu(app, EditorMenu::Indent);
            }),
        )
        .build(kit, layers);

    let mut language_menu = Menu::new("editor-language-menu")
        .label(bi(lang, "语言模式", "Language mode"))
        .open(app.editor_menu == Some(crate::app::EditorMenu::Language))
        .min_width(200.0)
        .on_close(close_editor_menus)
        .item(
            MenuItem::new(bi(lang, "跟随文件扩展名", "Follow file extension"))
                .checked(language.is_none())
                .on_select(|app: &mut QraftApp| {
                    crate::tools::editor::set_language(app, "auto");
                    close_editor_menus(app);
                }),
        )
        .separator();
    for (group_index, (zh, en, options)) in LANGUAGE_GROUPS.iter().enumerate() {
        let entries: Vec<MenuEntry> = options
            .iter()
            .map(|(id, zh, en)| {
                let id = *id;
                MenuEntry::item(
                    MenuItem::new(bi(lang, zh, en))
                        .checked(language.as_deref() == Some(id))
                        .on_select(move |app: &mut QraftApp| {
                            crate::tools::editor::set_language(app, id);
                            close_editor_menus(app);
                        }),
                )
            })
            .collect();
        language_menu = language_menu.item(
            MenuItem::new(bi(lang, zh, en))
                .submenu(entries, app.editor_language_group == Some(group_index))
                .on_submenu(move |app: &mut QraftApp, open| {
                    app.editor_language_group = if open { Some(group_index) } else { None };
                }),
        );
    }
    let language_trigger = language_menu
        .trigger(
            status_badge(
                crate::tools::editor::active_language_label(app, lang),
                theme,
            )
            .on_press(|app: &mut QraftApp| {
                toggle_editor_menu(app, EditorMenu::Language);
            }),
        )
        .build(kit, layers);

    let diagnostic_count = diagnostics.map_or(0, |summary| summary.count);
    let symbol_count = diagnostics.map_or(0, |summary| summary.symbols);
    let first_diagnostic = diagnostics.and_then(|summary| summary.first.as_ref());
    let first_line = first_diagnostic.map(|(line, _, _)| *line);
    let diagnostic_color = if diagnostic_count == 0 {
        theme.success
    } else {
        theme.destructive
    };
    let diagnostic_help = first_diagnostic.map_or_else(
        || {
            if lang.is_zh() {
                format!("语言服务：{symbol_count} 个符号，无诊断")
            } else {
                format!("Language service: {symbol_count} symbols, no diagnostics")
            }
        },
        |(line, column, message)| format!("{message} {line}:{column} · {diagnostic_count}"),
    );
    let mut diagnostic_badge = row()
        .key("editor-diagnostics-badge")
        .role(if first_line.is_some() {
            "button"
        } else {
            "status"
        })
        .label(diagnostic_help.clone())
        .help(diagnostic_help)
        .items_center()
        .gap(3.0)
        .child(glyph(
            if diagnostic_count == 0 {
                &icons::Check
            } else {
                &icons::TriangleAlert
            },
            12.0,
            diagnostic_color,
        ))
        .child(
            rune::text(diagnostic_count.to_string())
                .font(ui::small())
                .color(diagnostic_color),
        );
    if let Some(line) = first_line {
        diagnostic_badge = diagnostic_badge
            .focusable(true)
            .press_on_return()
            .cursor(rune::Cursor::Pointer)
            .hover(ui::hover_fill(theme))
            .press(ui::press_fill(theme))
            .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
            .on_press(move |app: &mut QraftApp| {
                crate::tools::editor::goto_line(app, line);
            });
    }

    let summary = if lang.is_zh() {
        format!(
            "{} 字符  行 {}, 列 {}",
            editor_stats.chars, editor_stats.line, editor_stats.column
        )
    } else {
        format!(
            "{} chars  Ln {}, Col {}",
            editor_stats.chars, editor_stats.line, editor_stats.column
        )
    };

    row()
        .w_full()
        .h(22.0)
        .items_center()
        .justify_between()
        .px(4.0)
        .gap(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.input)
        .child(
            row()
                .items_center()
                .gap(1.0)
                .child(encoding_trigger)
                .child(eol_trigger)
                .child(indent_trigger)
                .child(language_trigger),
        )
        .child(
            row().items_center().gap(8.0).child(diagnostic_badge).child(
                rune::text(summary)
                    .font(ui::small())
                    .color(theme.muted_foreground),
            ),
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
    picker: Option<fields::FilePicker>,
    layers: &mut Vec<El>,
) -> El {
    let mut actions = row().items_center().gap(2.0);
    let batch_tool = crate::tools::batch::is_batch_tool(tool_id);
    if state.running || state.batch_running {
        let percent = state.progress.load(std::sync::atomic::Ordering::Relaxed);
        actions = actions.child(
            row()
                .items_center()
                .gap(4.0)
                .px(6.0)
                .child(
                    rune_kit::Spinner::new()
                        .size(12.0)
                        .color(theme.muted_foreground)
                        .build(kit),
                )
                .child(
                    rune::text(if state.batch_running {
                        bi(lang, "批量执行中", "Batch running").to_string()
                    } else if percent > 0 {
                        format!("{percent}%")
                    } else {
                        bi(lang, "执行中", "Running").to_string()
                    })
                    .font(ui::small())
                    .color(theme.muted_foreground),
                ),
        );
        actions = actions.child(icon_action(
            &icons::X,
            bi(lang, "取消", "Cancel"),
            theme,
            move |app: &mut QraftApp| {
                if crate::tools::batch::is_batch_tool(tool_id) {
                    crate::tools::batch::cancel(app, tool_id);
                } else {
                    tools::cancel_current(app);
                }
            },
        ));
    } else {
        actions = actions.child(action_button(run, theme, move |app: &mut QraftApp| {
            if crate::tools::batch::is_batch_tool(tool_id) {
                crate::tools::batch::execute_or_single(app, tool_id);
            } else {
                tools::execute_current(app);
            }
        }));
    }
    if batch_tool && !state.batch.is_empty() {
        actions = actions.child(icon_action_tx(
            &icons::FileDown,
            bi(lang, "保存全部", "Save all"),
            theme,
            move |app: &mut QraftApp, tx: &mut Tx| {
                crate::tools::batch::save_all(app, tx, tool_id);
            },
        ));
    }
    if batch_tool && let Some(picker) = picker {
        actions = actions.child(icon_action_tx(
            &icons::ListFilter,
            bi(lang, "批量选择", "Add files"),
            theme,
            move |_app: &mut QraftApp, tx: &mut Tx| {
                let mut options = FileDialogOptions {
                    title: bi(lang, "选择多个文件", "Choose files").to_string(),
                    ..FileDialogOptions::default()
                };
                if !picker.extensions.is_empty() {
                    options = options.filter("Supported files", picker.extensions);
                }
                tx.open_files(options, move |app: &mut QraftApp, result, _tx| {
                    if let Ok(Some(paths)) = result {
                        crate::tools::batch::set_paths(app, tool_id, paths);
                    }
                });
            },
        ));
    }
    if let Some(picker) = picker {
        actions = actions.child(icon_action_tx(
            if picker.folder {
                &icons::Folder
            } else {
                &icons::FolderOpen
            },
            if lang.is_zh() { picker.zh } else { picker.en },
            theme,
            move |_app: &mut QraftApp, tx: &mut Tx| {
                let label = if picker.folder {
                    bi(lang, "选择文件夹", "Choose folder")
                } else {
                    bi(lang, "选择文件", "Choose file")
                };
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
            },
        ));
    }
    if tool_id == "json_formatter" {
        actions = actions.child(icon_action(
            &icons::Wrench,
            bi(lang, "修复", "Repair"),
            theme,
            |app: &mut QraftApp| tools::json_repair_current(app),
        ));
        actions = actions.child(icon_action(
            &icons::TextQuote,
            bi(lang, "转义", "Escape"),
            theme,
            |app: &mut QraftApp| tools::json_escape_current(app),
        ));
        actions = actions.child(icon_action(
            &icons::Code,
            bi(lang, "去除转义", "Unescape"),
            theme,
            |app: &mut QraftApp| tools::json_unescape_current(app),
        ));
        actions = actions.child(icon_action(
            &icons::Braces,
            bi(lang, "展开嵌套", "Expand nested"),
            theme,
            |app: &mut QraftApp| tools::json_expand_current(app),
        ));
        actions = actions.child(json_timestamp_menu(state, theme, kit, lang, layers));
    }
    if tool_id == "timestamp_converter" {
        actions = actions.child(icon_action(
            &icons::RotateCcwClock,
            bi(lang, "现在", "Now"),
            theme,
            |app: &mut QraftApp| {
                let millis = chrono::Utc::now().timestamp_millis();
                app.tool_state("timestamp_converter").input =
                    rune::TextEdit::new(millis.to_string());
                tools::execute_current(app);
            },
        ));
    }
    if tool_id == "cron_parser" {
        actions = actions.child(cron_presets_menu(state, theme, kit, lang, layers));
    }
    if tool_id == "regex_tester" && state.str_value("mode") != "reference" {
        actions = actions.child(regex_templates_menu(state, theme, kit, lang, layers));
    }
    if tool_id == "text_compare" {
        actions = actions.child(icon_action(
            &icons::ArrowLeftRight,
            bi(lang, "交换两侧", "Swap sides"),
            theme,
            |app: &mut QraftApp| crate::tools::compare::swap_sides(app),
        ));
    }
    actions = actions.child(ghost_action(
        &icons::Trash2,
        bi(lang, "清空", "Clear"),
        true,
        theme,
        |app: &mut QraftApp| tools::clear_current(app),
    ));
    let header = card_header(bi(lang, "输入", "Input").to_string(), theme, actions);

    let hash_file = tool_id == "hash_calculator" && state.str_value("source") == "file";
    let qr_scan = tool_id == "qrcode_tool" && state.str_value("mode") == "scan";
    let dropzone_picker = picker.filter(|_| fields::file_only(tool_id) || hash_file || qr_scan);

    let mut card = col().key("input-card").h_full().min_h(0.0).w_full();

    card = card.child(header);

    if let Some(picker) = picker {
        let extensions: Vec<String> = picker
            .extensions
            .iter()
            .map(|extension| (*extension).to_string())
            .collect();
        let folder = picker.folder;
        card = card
            .accepts_files(move |path| {
                folder
                    || extensions.is_empty()
                    || path
                        .extension()
                        .and_then(|extension| extension.to_str())
                        .is_some_and(|extension| {
                            extensions
                                .iter()
                                .any(|candidate| candidate.eq_ignore_ascii_case(extension))
                        })
            })
            .on_drop_files(move |app: &mut QraftApp, files, _tx| {
                if files.is_empty() {
                    return;
                }
                if files.len() > 1 && crate::tools::batch::is_batch_tool(tool_id) {
                    crate::tools::batch::set_paths(app, tool_id, files.to_vec());
                } else {
                    for path in files {
                        app.set_file(tool_id, path.clone());
                    }
                }
                app.tool_state(tool_id).drop_hover = false;
            })
            .on_drop_hover(move |app: &mut QraftApp, over, _tx| {
                app.tool_state(tool_id).drop_hover = over;
            });
    }

    if state.drop_hover {
        card = card.fill(theme.primary.alpha(if theme.light { 0.04 } else { 0.08 }));
    }

    if batch_tool && !state.batch.is_empty() {
        card = card.child(batch_list(state, theme, kit, lang, tool_id));
    } else if let Some(picker) = dropzone_picker {
        card = card.child(dropzone(state, picker, theme, lang, tool_id).padding(12.0));
    } else {
        let area = TextArea::new(&state.input)
            .plain()
            .label("Input")
            .width(None)
            .rows(200)
            .scroll_bar_styled(ui::scroll_style(kit, theme))
            .on_edit(move |app: &mut QraftApp| {
                // 用户再次输入即清掉上一次修复报告（程序性写回不走本回调）。
                if tool_id == "json_formatter" {
                    app.tool_state(tool_id).repair_report = None;
                }
                app.tool_input_mut(tool_id)
            })
            .build(kit);
        card = card.child(area.w_full().grow(1.0).min_h(0.0));
        if picker.is_some() {
            card = card.child(drop_hint(state, theme, lang, tool_id));
        }
    }
    if tool_id == "json_formatter"
        && let Some(report) = state.repair_report.as_deref()
    {
        card = card.child(repair_report_bar(report, theme, lang));
    }
    if batch_tool && !state.batch.is_empty() {
        card.child(batch_status(state, theme, lang))
    } else if dropzone_picker.is_some() {
        card
    } else {
        card.child(status_bar(stats(&state.input), theme, lang))
    }
}

/// 修复报告条：仅显式「修复」后出现，如实说明修了什么 / 修不动；用户输入即消失。
fn repair_report_bar(report: &str, theme: &Theme, lang: Lang) -> El {
    row()
        .key("json-repair-report")
        .w_full()
        .h(24.0)
        .items_center()
        .gap(6.0)
        .px(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.input)
        .fill(theme.muted)
        .child(glyph(&icons::Wrench, 13.0, theme.muted_foreground))
        .child(
            rune::text(report.to_string())
                .font(ui::small())
                .color(theme.muted_foreground)
                .grow(1.0)
                .min_w(0.0)
                .truncate()
                .help_when_truncated(report.to_string()),
        )
        .child(
            rune::el()
                .key("json-repair-close")
                .role("button")
                .label(bi(lang, "关闭修复报告", "Close repair report").to_string())
                .focusable(true)
                .press_on_return()
                .size(18.0, 18.0)
                .center()
                .radius(3.0)
                .hover(theme.foreground.alpha(0.08))
                .press(theme.foreground.alpha(0.12))
                .on_press(|app: &mut QraftApp| {
                    app.tool_state("json_formatter").repair_report = None;
                })
                .child(glyph(&icons::X, 12.0, theme.muted_foreground)),
        )
}

/// 批量队列列表（文件名 / 输入体积 / 产物体积 / 状态 / 单项保存）。
fn batch_list(
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    tool_id: &'static str,
) -> El {
    let mut list = col().w_full().gap(2.0).px(6.0).py(6.0);
    let count = state.batch.len();
    let done = crate::tools::batch::summary(state).0;
    list = list.child(
        row()
            .w_full()
            .h(22.0)
            .items_center()
            .gap(6.0)
            .px(4.0)
            .child(glyph(&icons::ListFilter, 12.0, theme.muted_foreground))
            .child(
                rune::text(format!(
                    "{} {count} · {} {done}",
                    bi(lang, "队列", "Queue"),
                    bi(lang, "完成", "done")
                ))
                .font(ui::small())
                .color(theme.muted_foreground),
            ),
    );
    for (index, item) in state.batch.iter().enumerate() {
        let mut line = row()
            .key(format!("batch-item-{index}"))
            .w_full()
            .h(26.0)
            .items_center()
            .gap(8.0)
            .px(6.0)
            .radius(6.0)
            .child(
                rune::text(item.name.clone())
                    .font(ui::small())
                    .color(theme.foreground)
                    .grow(1.0)
                    .min_w(0.0)
                    .truncate()
                    .help_when_truncated(item.name.clone()),
            )
            .child(
                rune::text(crate::tools::media::format_bytes(item.input_bytes))
                    .font(ui::small_medium().features("'tnum' 1"))
                    .color(theme.muted_foreground),
            );
        match item.status {
            crate::tools::batch::BatchStatus::Done => {
                line = line
                    .child(
                        rune::text(crate::tools::media::format_bytes(item.output_bytes))
                            .font(ui::small_medium().features("'tnum' 1"))
                            .color(theme.foreground),
                    )
                    .child(icon_action_tx(
                        &icons::Download,
                        bi(lang, "保存", "Save"),
                        theme,
                        move |app: &mut QraftApp, tx: &mut Tx| {
                            crate::tools::batch::save_item(app, tx, tool_id, index);
                        },
                    ));
            }
            crate::tools::batch::BatchStatus::Error => {
                line = line.child(
                    rune::text(bi(lang, "失败", "Failed"))
                        .font(ui::small())
                        .color(theme.destructive),
                );
            }
            crate::tools::batch::BatchStatus::Running => {
                line = line.child(glyph(&icons::LoaderCircle, 12.0, theme.muted_foreground));
            }
            crate::tools::batch::BatchStatus::Pending => {
                line = line.child(
                    rune::text(bi(lang, "待处理", "Pending"))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                );
            }
        }
        list = list.child(line);
    }
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(list)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
}

/// 批量队列状态栏（完成/失败/累计节省）。
fn batch_status(state: &ToolState, theme: &Theme, lang: Lang) -> El {
    let (done, errors, saved) = crate::tools::batch::summary(state);
    let saved_part = if saved > 0 {
        format!(
            " · {}{}",
            bi(lang, "节省 ", "saved "),
            crate::tools::media::format_bytes(saved.unsigned_abs())
        )
    } else {
        String::new()
    };
    let text = format!(
        "{} {done} · {} {errors}{saved_part}",
        bi(lang, "完成", "done"),
        bi(lang, "失败", "failed")
    );
    row()
        .w_full()
        .h(20.0)
        .items_center()
        .gap(6.0)
        .px(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.input)
        .child(
            rune::text(text)
                .font(ui::small())
                .color(theme.muted_foreground),
        )
}

/// 文本输入类文件工具底部的拖放提示条。
fn drop_hint(state: &ToolState, theme: &Theme, lang: Lang, tool_id: &'static str) -> El {
    let current = state.file.as_ref().map_or_else(
        || {
            bi(
                lang,
                "拖放文件到输入区，或点击标题栏的文件按钮",
                "Drop a file on the input pane, or use the file button in the header",
            )
            .to_string()
        },
        |path| path.display().to_string(),
    );
    let mut hint = row()
        .w_full()
        .h(24.0)
        .items_center()
        .gap(6.0)
        .px(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.input)
        .child(glyph(&icons::Upload, 12.0, theme.muted_foreground))
        .child(
            rune::text(current.clone())
                .font(ui::small())
                .color(theme.muted_foreground)
                .grow(1.0)
                .min_w(0.0)
                .truncate()
                .help_when_truncated(current),
        );
    if state.file.is_some() {
        hint = hint.child(icon_action(
            &icons::X,
            bi(lang, "清除文件", "Clear file"),
            theme,
            move |app: &mut QraftApp| {
                app.tool_state(tool_id).file = None;
                if tool_id == "hash_calculator" {
                    app.tool_state(tool_id)
                        .set_value("source", serde_json::Value::String("text".to_string()));
                }
            },
        ));
    }
    hint
}

/// 文本比较的多文档标签条（新建 / 切换 / 关闭）。
fn compare_tabs_strip(state: &ToolState, theme: &Theme, lang: Lang) -> El {
    let mut tabs = row().items_center().gap(2.0).px(4.0);
    for (index, tab) in state.compare_tabs.iter().enumerate() {
        let active = index == state.active_compare_tab;
        let title = tab.title.clone();
        let title_hint = title.clone();
        let mut row_el = row()
            .key(format!("compare-tab-{index}"))
            .role("tab")
            .label(title.clone())
            .checked(active)
            .focusable(true)
            .press_on_return()
            .h(24.0)
            .max_w(170.0)
            .min_w(60.0)
            .items_center()
            .gap(6.0)
            .px(8.0)
            .radius(6.0)
            .cursor(rune::Cursor::Pointer)
            .child(
                rune::text(title)
                    .font(ui::small())
                    .color(if active {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    })
                    .truncate()
                    .help_when_truncated(title_hint),
            );
        if state.compare_tabs.len() > 1 {
            row_el = row_el.child(
                rune::el()
                    .key(format!("compare-tab-close-{index}"))
                    .role("button")
                    .label(bi(lang, "关闭", "Close").to_string())
                    .focusable(true)
                    .press_on_return()
                    .size(16.0, 16.0)
                    .center()
                    .radius(3.0)
                    .hover(theme.foreground.alpha(0.08))
                    .press(theme.foreground.alpha(0.14))
                    .on_press(move |app: &mut QraftApp| {
                        crate::tools::compare::close_tab(app, index);
                    })
                    .child(glyph(&icons::X, 10.0, theme.muted_foreground)),
            );
        }
        if active {
            row_el = row_el
                .fill(theme.muted)
                .border_sides([0.0, 0.0, 2.0, 0.0], theme.primary);
        } else {
            row_el = ui::interactive_row(row_el, theme, 5.0);
        }
        tabs = tabs.child(row_el.on_press(move |app: &mut QraftApp| {
            crate::tools::compare::switch_tab(app, index);
        }));
    }
    tabs = tabs.child(icon_action(
        &icons::Plus,
        bi(lang, "新建比较", "New comparison"),
        theme,
        |app: &mut QraftApp| crate::tools::compare::new_tab(app),
    ));
    row()
        .key("compare-tabs")
        .role("tablist")
        .label(bi(lang, "文本比较标签", "Text comparison tabs").to_string())
        .w_full()
        .h(30.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
        .child(row().grow(1.0).min_w(0.0).scroll_x().child(tabs))
}

/// JSON 类工具的多文档标签条。
fn document_tabs_strip(state: &ToolState, theme: &Theme, lang: Lang) -> El {
    let mut tabs = row().items_center().gap(2.0).px(4.0);
    for (index, doc) in state.docs.iter().enumerate() {
        let active = index == state.active_doc;
        let title = doc.title.clone();
        let title_hint = title.clone();
        let pinned = doc.pinned;
        let mut tab = row()
            .key(format!("json-doc-{index}"))
            .role("tab")
            .label(title.clone())
            .checked(active)
            .focusable(true)
            .press_on_return()
            .h(24.0)
            .max_w(168.0)
            .min_w(56.0)
            .items_center()
            .gap(6.0)
            .px(8.0)
            .radius(6.0)
            .cursor(rune::Cursor::Pointer);
        if pinned {
            tab = tab.child(glyph(&icons::Pin, 10.0, theme.primary));
        }
        tab = tab.child(
            rune::text(title)
                .font(ui::small())
                .color(if active {
                    theme.foreground
                } else {
                    theme.muted_foreground
                })
                .truncate()
                .help_when_truncated(title_hint),
        );
        if state.docs.len() > 1 {
            tab = tab.child(
                rune::el()
                    .key(format!("json-doc-close-{index}"))
                    .role("button")
                    .label(bi(lang, "关闭", "Close"))
                    .focusable(true)
                    .press_on_return()
                    .size(16.0, 16.0)
                    .center()
                    .radius(3.0)
                    .hover(theme.foreground.alpha(0.08))
                    .press(theme.foreground.alpha(0.14))
                    .on_press(move |app: &mut QraftApp| {
                        if let Some(tool_id) = app.current_tool {
                            app.tool_state(tool_id).request_close_doc(index);
                        }
                    })
                    .child(glyph(&icons::X, 10.0, theme.muted_foreground)),
            );
        }
        if active {
            tab = tab
                .fill(theme.muted)
                .border_sides([0.0, 0.0, 2.0, 0.0], theme.primary);
        } else {
            tab = ui::interactive_row(tab, theme, 5.0);
        }
        tabs = tabs.child(
            tab.on_secondary_press(move |app: &mut QraftApp, press, _tx: &mut Tx| {
                app.json_tab_menu = Some((index, press));
            })
            .on_press(move |app: &mut QraftApp| {
                if let Some(tool_id) = app.current_tool {
                    app.tool_state(tool_id).switch_doc(index);
                }
            }),
        );
    }
    tabs = tabs.child(icon_action(
        &icons::Plus,
        bi(lang, "新建文档", "New document"),
        theme,
        |app: &mut QraftApp| {
            if let Some(tool_id) = app.current_tool {
                app.tool_state(tool_id).new_doc();
            }
        },
    ));
    row()
        .key("json-doc-tabs")
        .role("tablist")
        .label(bi(lang, "JSON 文档标签", "JSON document tabs").to_string())
        .w_full()
        .h(30.0)
        .items_center()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
        .child(row().grow(1.0).min_w(0.0).scroll_x().child(tabs))
}

fn json_bar_button(
    key: &'static str,
    label: &'static str,
    icon: &'static rune::Icon,
    primary: bool,
    theme: &Theme,
    on_press: impl Fn(&mut QraftApp) + 'static,
) -> El {
    rune::el()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .h(24.0)
        .items_center()
        .gap(4.0)
        .px(8.0)
        .radius(6.0)
        .cursor(rune::Cursor::Pointer)
        .fill(if primary {
            theme.primary
        } else {
            theme.secondary
        })
        .border(1.0, if primary { theme.primary } else { theme.border })
        .hover(if primary {
            theme.primary.alpha(0.88)
        } else {
            theme.foreground.alpha(0.06)
        })
        .press(theme.foreground.alpha(0.12))
        .on_press(on_press)
        .child(glyph(
            icon,
            12.0,
            if primary {
                theme.primary_foreground
            } else {
                theme.foreground
            },
        ))
        .child(
            rune::text(label)
                .font(ui::small_medium())
                .color(if primary {
                    theme.primary_foreground
                } else {
                    theme.foreground
                }),
        )
}

fn json_rename_bar(state: &ToolState, theme: &Theme, kit: &Kit, lang: Lang) -> Option<El> {
    let (index, edit) = state.json_rename.as_ref()?;
    if *index >= state.docs.len() {
        return None;
    }
    let input = TextInput::new(edit)
        .label(bi(lang, "标签名称", "Tab name").to_string())
        .width(Some(220.0))
        .height(24.0)
        .autofocus()
        .on_edit_opt(|app: &mut QraftApp| {
            let tool_id = app.current_tool?;
            app.tools
                .get_mut(tool_id)?
                .json_rename
                .as_mut()
                .map(|(_, edit)| edit)
        })
        .on_key(
            |app: &mut QraftApp, event: &KeyEvent, _tx: &mut Tx| match event.key {
                Key::Enter => {
                    if let Some(tool_id) = app.current_tool {
                        app.tool_state(tool_id).confirm_doc_rename();
                    }
                    true
                }
                Key::Escape => {
                    if let Some(tool_id) = app.current_tool {
                        app.tool_state(tool_id).cancel_doc_rename();
                    }
                    true
                }
                _ => false,
            },
        )
        .build(kit)
        .key("json-rename-input");
    Some(
        row()
            .key("json-rename-bar")
            .w_full()
            .h(34.0)
            .items_center()
            .gap(8.0)
            .px(10.0)
            .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
            .fill(theme.muted)
            .child(
                rune::text(bi(lang, "重命名标签", "Rename tab"))
                    .font(ui::small())
                    .color(theme.muted_foreground),
            )
            .child(input)
            .child(json_bar_button(
                "json-rename-confirm",
                bi(lang, "确定", "Confirm"),
                &icons::Check,
                true,
                theme,
                |app: &mut QraftApp| {
                    if let Some(tool_id) = app.current_tool {
                        app.tool_state(tool_id).confirm_doc_rename();
                    }
                },
            ))
            .child(json_bar_button(
                "json-rename-cancel",
                bi(lang, "取消", "Cancel"),
                &icons::X,
                false,
                theme,
                |app: &mut QraftApp| {
                    if let Some(tool_id) = app.current_tool {
                        app.tool_state(tool_id).cancel_doc_rename();
                    }
                },
            )),
    )
}

fn json_close_bar(state: &ToolState, theme: &Theme, lang: Lang) -> Option<El> {
    let index = state.json_close_confirm?;
    let doc = state.docs.get(index)?;
    let title = doc.title.clone();
    let pinned = doc.pinned;
    let message = if pinned {
        format!(
            "{}「{title}」",
            bi(lang, "关闭固定标签？", "Close pinned tab?")
        )
    } else {
        format!(
            "{}「{title}」",
            bi(
                lang,
                "关闭前确认：未保存内容将丢失",
                "Close tab? Unsaved content will be lost"
            )
        )
    };
    Some(
        row()
            .key("json-close-confirm")
            .w_full()
            .items_center()
            .gap(8.0)
            .px(10.0)
            .py(6.0)
            .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
            .fill(theme.muted)
            .child(
                rune::text(message)
                    .font(ui::small())
                    .color(theme.muted_foreground)
                    .grow(1.0)
                    .truncate(),
            )
            .child(json_bar_button(
                "json-close-cancel",
                bi(lang, "取消", "Cancel"),
                &icons::X,
                false,
                theme,
                |app: &mut QraftApp| {
                    if let Some(tool_id) = app.current_tool {
                        app.tool_state(tool_id).cancel_close_doc();
                    }
                },
            ))
            .child(json_bar_button(
                "json-close-discard",
                bi(lang, "不保存关闭", "Close without saving"),
                &icons::Trash2,
                true,
                theme,
                |app: &mut QraftApp| {
                    if let Some(tool_id) = app.current_tool {
                        app.tool_state(tool_id).confirm_close_doc();
                    }
                },
            )),
    )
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

/// 输出区「发送到…」下拉；目标与 GPUI/Tauri 的 send-to 清单一致。
fn send_to_select(
    state: &ToolState,
    _theme: &Theme,
    kit: &Kit,
    lang: Lang,
    tool_id: &'static str,
    layers: &mut Vec<El>,
) -> Option<El> {
    let mut entries: Vec<(String, &'static str, u8)> = Vec::new();
    for target in [
        "text_editor",
        "json_formatter",
        "json_minifier",
        "base64_codec",
        "hash_calculator",
    ] {
        if target == tool_id {
            continue;
        }
        let label = crate::catalog::by_id(target).map_or_else(
            || target.to_string(),
            |entry| crate::catalog::name(entry, lang).to_string(),
        );
        entries.push((label, target, 0));
    }
    if tool_id != "text_compare" {
        let label = crate::catalog::by_id("text_compare").map_or_else(
            || "text_compare".to_string(),
            |entry| crate::catalog::name(entry, lang).to_string(),
        );
        entries.push((
            format!("{label} · {}", bi(lang, "原文", "Original")),
            "text_compare",
            0,
        ));
        entries.push((
            format!("{label} · {}", bi(lang, "修改后", "Modified")),
            "text_compare",
            1,
        ));
    }
    if entries.is_empty() {
        return None;
    }
    let labels: Vec<String> = entries.iter().map(|(label, _, _)| label.clone()).collect();
    let open = state.send_open;
    Some(
        Select::new("send-to", &labels)
            .current(None)
            .placeholder(bi(lang, "发送到", "Send to"))
            .width(92.0)
            .menu_width(220.0)
            .open(open)
            .on_toggle(move |app: &mut QraftApp| {
                if let Some(tool_id) = app.current_tool {
                    let state = app.tool_state(tool_id);
                    state.send_open = !state.send_open;
                }
            })
            .on_close(move |app: &mut QraftApp| {
                if let Some(tool_id) = app.current_tool {
                    app.tool_state(tool_id).send_open = false;
                }
            })
            .on_choose(move |app: &mut QraftApp, label: &str, _tx| {
                let Some((_, target, side)) = entries
                    .iter()
                    .find(|(candidate, _, _)| candidate == label)
                    .cloned()
                else {
                    return;
                };
                let Some(tool_id) = app.current_tool else {
                    return;
                };
                let text = app
                    .tools
                    .get(tool_id)
                    .map_or_else(String::new, |state| state.output_text.clone());
                app.tool_state(tool_id).send_open = false;
                if text.is_empty() {
                    return;
                }
                app.send_to(target, text, side);
            })
            .build(kit, layers),
    )
}

/// JSON 历史下拉：固定条目在前，其余按最近使用；每条带载入 / 固定 / 删除子菜单，
/// 底部提供二段确认清空。
fn json_history_menu(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    layers: &mut Vec<El>,
) -> El {
    let mut menu = Menu::new("json-history")
        .label(bi(lang, "JSON 历史", "JSON history"))
        .open(state.json_history_open)
        .min_width(320.0)
        .on_close(|app: &mut QraftApp| {
            let state = app.tool_state("json_formatter");
            state.json_history_open = false;
            state.json_history_confirm = false;
        });
    for (index, entry) in app.prefs.ordered_json_history().into_iter().enumerate() {
        let pinned = app.prefs.json_history_pinned.contains(&entry);
        let summary = entry
            .lines()
            .find(|line| !line.trim().is_empty())
            .map_or_else(|| "{}".to_string(), |line| line.trim().to_string());
        let summary = if summary.chars().count() > 64 {
            summary.chars().take(64).collect::<String>() + "…"
        } else {
            summary
        };
        let label = if pinned {
            format!("★ {summary}")
        } else {
            summary
        };
        let load_text = entry.clone();
        let load = MenuItem::new(bi(lang, "载入", "Load"))
            .key(format!("json-history-load-{index}"))
            .icon(&icons::Clock)
            .on_select(move |app: &mut QraftApp| {
                let state = app.tool_state("json_formatter");
                state.input = rune::TextEdit::new(load_text.clone());
                state.json_history_open = false;
                tools::execute_current(app);
            });
        let pin_text = entry.clone();
        let pin = MenuItem::new(if pinned {
            bi(lang, "取消固定", "Unpin")
        } else {
            bi(lang, "固定置顶", "Pin to top")
        })
        .key(format!("json-history-pin-{index}"))
        .icon(if pinned { &icons::PinOff } else { &icons::Pin })
        .on_select(move |app: &mut QraftApp| {
            app.prefs.toggle_json_history_pin(&pin_text);
            app.prefs.save();
        });
        let delete_text = entry.clone();
        let delete = MenuItem::new(bi(lang, "删除", "Delete"))
            .key(format!("json-history-delete-{index}"))
            .icon(&icons::Trash2)
            .danger(true)
            .on_select(move |app: &mut QraftApp| {
                app.prefs.remove_json_history(&delete_text);
                app.prefs.save();
            });
        menu = menu.item(
            MenuItem::new(label)
                .key(format!("json-history-{index}"))
                .icon(if pinned { &icons::Star } else { &icons::Clock })
                .description(format!(
                    "{} {}",
                    entry.chars().count(),
                    bi(lang, "字符", "chars")
                ))
                .submenu(
                    vec![
                        MenuEntry::item(load),
                        MenuEntry::item(pin),
                        MenuEntry::item(delete),
                    ],
                    false,
                ),
        );
    }
    let clear_label = if state.json_history_confirm {
        bi(lang, "再次点击确认清空", "Click again to clear all")
    } else {
        bi(lang, "清空 JSON 历史", "Clear JSON history")
    };
    menu = menu.separator().item(
        MenuItem::new(clear_label)
            .key("json-history-clear")
            .icon(&icons::Trash2)
            .danger(true)
            .on_select(|app: &mut QraftApp| {
                if app.tool_state("json_formatter").json_history_confirm {
                    app.prefs.clear_json_history();
                    app.prefs.save();
                    app.tool_state("json_formatter").json_history_confirm = false;
                } else {
                    app.tool_state("json_formatter").json_history_confirm = true;
                }
            }),
    );
    let trigger = icon_action(&icons::Clock, bi(lang, "历史", "History"), theme, |app| {
        let state = app.tool_state("json_formatter");
        state.json_history_open = !state.json_history_open;
    });
    menu.trigger(trigger).build(kit, layers)
}

/// JSON 时间戳互转下拉：显式触发，结果写回输入并重新格式化。
fn json_timestamp_menu(
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    layers: &mut Vec<El>,
) -> El {
    let mut menu = Menu::new("json-timestamp")
        .label(bi(lang, "时间戳互转", "Timestamp conversion"))
        .open(state.json_timestamp_open)
        .min_width(220.0)
        .on_close(|app: &mut QraftApp| {
            app.tool_state("json_formatter").json_timestamp_open = false;
        });
    for (to_date, zh, en, key) in [
        (true, "时间戳 → 日期", "Timestamp → date", "json-ts-to-date"),
        (
            false,
            "日期 → 时间戳",
            "Date → timestamp",
            "json-ts-to-timestamp",
        ),
    ] {
        menu = menu.item(
            MenuItem::new(bi(lang, zh, en).to_string())
                .key(key)
                .on_select(move |app: &mut QraftApp| {
                    tools::json_timestamps_current(app, to_date);
                }),
        );
    }
    let trigger = icon_action(
        &icons::Clock,
        bi(lang, "时间戳互转", "Timestamps"),
        theme,
        |app| {
            let state = app.tool_state("json_formatter");
            state.json_timestamp_open = !state.json_timestamp_open;
        },
    );
    menu.trigger(trigger).build(kit, layers)
}

/// Cron 常用表达式下拉：选择后写入输入并执行。
fn cron_presets_menu(
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    layers: &mut Vec<El>,
) -> El {
    const PRESETS: [(&str, &str, &str); 8] = [
        ("* * * * *", "每分钟", "Every minute"),
        ("*/5 * * * *", "每 5 分钟", "Every 5 minutes"),
        ("0 * * * *", "每小时", "Hourly"),
        ("0 0 * * *", "每天零点", "Daily at midnight"),
        ("0 9 * * 1-5", "工作日 9 点", "Weekdays at 9:00"),
        ("0 0 * * 0", "每周日零点", "Sundays at midnight"),
        ("0 0 1 * *", "每月 1 号零点", "Monthly on the 1st"),
        ("0 0 1 1 *", "每年 1 月 1 日", "Yearly on Jan 1"),
    ];
    let mut menu = Menu::new("cron-presets")
        .label(bi(lang, "常用表达式", "Presets"))
        .open(state.cron_presets_open)
        .min_width(220.0)
        .on_close(|app: &mut QraftApp| {
            app.tool_state("cron_parser").cron_presets_open = false;
        });
    for (index, (expression, zh, en)) in PRESETS.iter().enumerate() {
        let expression = *expression;
        menu = menu.item(
            MenuItem::new(bi(lang, zh, en).to_string())
                .key(format!("cron-preset-{index}"))
                .description(expression.to_string())
                .on_select(move |app: &mut QraftApp| {
                    let state = app.tool_state("cron_parser");
                    state.cron_presets_open = false;
                    state.input = rune::TextEdit::new(expression.to_string());
                    tools::execute_current(app);
                }),
        );
    }
    let trigger = icon_action(
        &icons::Calendar,
        bi(lang, "常用表达式", "Presets"),
        theme,
        |app| {
            let state = app.tool_state("cron_parser");
            state.cron_presets_open = !state.cron_presets_open;
        },
    );
    menu.trigger(trigger).build(kit, layers)
}

/// 正则模板库下拉：按分类列出常用模板，选中后写入表达式/样例/标志并立即执行。
fn regex_templates_menu(
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    layers: &mut Vec<El>,
) -> El {
    let mut menu = Menu::new("regex-templates")
        .label(bi(lang, "正则模板", "Regex templates"))
        .open(state.regex_templates_open)
        .min_width(360.0)
        .on_close(|app: &mut QraftApp| {
            app.tool_state("regex_tester").regex_templates_open = false;
        });
    for (index, category) in crate::logic::regex_data::REGEX_TEMPLATES.iter().enumerate() {
        if index > 0 {
            menu = menu.separator();
        }
        let category_key = format!("tools.regex_tester.tplcat_{}", category.id);
        let category_label = crate::i18n::lookup(lang, &category_key).unwrap_or(category.id);
        menu = menu.item(
            MenuItem::new(category_label.to_string())
                .key(format!("regex-tpl-cat-{}", category.id))
                .disabled(true),
        );
        for template in category.templates {
            let key = format!("tools.regex_tester.tpl_{}", template.tpl_key);
            let label = crate::i18n::lookup(lang, &key).unwrap_or(template.tpl_key);
            let pattern = template.pattern.to_string();
            let sample = template.sample.to_string();
            let flags = template.flags.to_string();
            menu = menu.item(
                MenuItem::new(label.to_string())
                    .key(format!("regex-tpl-{}-{}", category.id, template.tpl_key))
                    .description(pattern.clone())
                    .on_select(move |app: &mut QraftApp| {
                        let state = app.tool_state("regex_tester");
                        state.regex_templates_open = false;
                        state.set_value("pattern", serde_json::Value::String(pattern.clone()));
                        state.input = rune::TextEdit::new(sample.clone());
                        apply_regex_flags(state, &flags);
                        tools::execute_current(app);
                    }),
            );
        }
    }
    let trigger = icon_action(
        &icons::BookOpen,
        bi(lang, "模板", "Templates"),
        theme,
        |app| {
            let state = app.tool_state("regex_tester");
            state.regex_templates_open = !state.regex_templates_open;
        },
    );
    menu.trigger(trigger).build(kit, layers)
}

/// 把模板 flags（`i/m/s/x/U/R`）写回正则配置开关。
fn apply_regex_flags(state: &mut ToolState, flags: &str) {
    for (key, flag) in [
        ("ignore_case", 'i'),
        ("multiline", 'm'),
        ("dotall", 's'),
        ("extended", 'x'),
        ("swap_greed", 'U'),
        ("crlf", 'R'),
    ] {
        state.set_value(key, serde_json::Value::Bool(flags.contains(flag)));
    }
}

/// JSON 树形视图：可折叠节点 + 类型/长度标注；超过 2000 个节点截断。
fn json_tree_card(
    state: &ToolState,
    value: &serde_json::Value,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    actions: El,
) -> El {
    let actions = row()
        .items_center()
        .gap(2.0)
        .child(icon_action(
            &icons::ChevronDown,
            bi(lang, "展开全部", "Expand all"),
            theme,
            |app: &mut QraftApp| {
                // 仅在点击时解析并遍历容器路径，避免每帧为按钮预收集整棵树。
                let expanded = {
                    let state = app.tool_state("json_formatter");
                    serde_json::from_str::<serde_json::Value>(&state.output_text)
                        .ok()
                        .map(|value| {
                            let mut paths = std::collections::BTreeSet::new();
                            collect_json_container_paths(&value, "$", &mut paths);
                            paths
                        })
                        .unwrap_or_default()
                };
                app.tool_state("json_formatter").json_tree_expanded = expanded;
            },
        ))
        .child(icon_action(
            &icons::ChevronRight,
            bi(lang, "折叠全部", "Collapse all"),
            theme,
            |app: &mut QraftApp| {
                app.tool_state("json_formatter").json_tree_expanded.clear();
            },
        ))
        .child(actions);
    let mut rows: Vec<El> = Vec::new();
    let mut count = 0usize;
    push_json_node(
        "$",
        "$",
        value,
        0,
        &state.json_tree_expanded,
        &mut rows,
        &mut count,
        theme,
        lang,
    );
    let header = card_header(bi(lang, "JSON 树", "JSON tree").to_string(), theme, actions);
    col()
        .key("output-card")
        .h_full()
        .min_h(0.0)
        .w_full()
        .child(header)
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .py(4.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(16.0)
                .child(col().w_full().children(rows))
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        )
        .child(status_bar(stats(&state.output), theme, lang))
}

/// 收集全部非空容器的 JSONPath，供「展开全部」一次展开到叶子。
fn collect_json_container_paths(
    value: &serde_json::Value,
    path: &str,
    out: &mut std::collections::BTreeSet<String>,
) {
    match value {
        serde_json::Value::Object(map) if !map.is_empty() => {
            out.insert(path.to_string());
            for (key, child) in map {
                collect_json_container_paths(child, &format!("{path}.{key}"), out);
            }
        }
        serde_json::Value::Array(items) if !items.is_empty() => {
            out.insert(path.to_string());
            for (index, child) in items.iter().enumerate() {
                collect_json_container_paths(child, &format!("{path}[{index}]"), out);
            }
        }
        _ => {}
    }
}

/// 递归压入一个 JSON 节点；容器按 `expanded` 展开，根节点始终展开。
#[allow(clippy::too_many_arguments)]
fn push_json_node(
    name: &str,
    path: &str,
    value: &serde_json::Value,
    depth: usize,
    expanded: &std::collections::BTreeSet<String>,
    rows: &mut Vec<El>,
    count: &mut usize,
    theme: &Theme,
    lang: Lang,
) {
    const LIMIT: usize = 2000;
    if *count >= LIMIT {
        return;
    }
    *count += 1;
    let row_key = format!("json-node-{}", *count - 1);
    let indent = (depth as f32).mul_add(14.0, 8.0);
    let container_len = match value {
        serde_json::Value::Object(map) => Some(map.len()),
        serde_json::Value::Array(items) => Some(items.len()),
        _ => None,
    };
    let is_container = container_len.is_some_and(|len| len > 0);
    let open = depth == 0 || expanded.contains(path);
    let mut row = rune::row()
        .key(row_key)
        .w_full()
        .min_w(0.0)
        .h(20.0)
        .items_center()
        .gap(2.0)
        .pl(indent);
    if is_container {
        let toggle_path = path.to_string();
        row = row
            .cursor(rune::Cursor::Pointer)
            .hover(theme.foreground.alpha(0.05))
            .on_press(move |app: &mut QraftApp| {
                let state = app.tool_state("json_formatter");
                if !state.json_tree_expanded.remove(&toggle_path) {
                    state.json_tree_expanded.insert(toggle_path.clone());
                }
            })
            .child(glyph(
                if open {
                    &icons::ChevronDown
                } else {
                    &icons::ChevronRight
                },
                10.0,
                theme.muted_foreground,
            ));
    } else {
        row = row.child(rune::el().size(10.0, 10.0));
    }
    row = row
        .child(
            rune::text(name.to_string())
                .font(ui::code())
                .color(theme.primary),
        )
        .child(
            rune::text(if is_container {
                match value {
                    serde_json::Value::Object(map) => format!("{{{}}}", map.len()),
                    serde_json::Value::Array(items) => format!("[{}]", items.len()),
                    _ => String::new(),
                }
            } else {
                json_scalar_preview(value, lang)
            })
            .font(ui::code())
            .color(match value {
                serde_json::Value::String(_) => theme.success,
                serde_json::Value::Number(_) => theme.warning,
                serde_json::Value::Bool(_) => theme.info,
                serde_json::Value::Null => theme.muted_foreground,
                _ => theme.foreground,
            })
            .grow(1.0)
            .truncate(),
        );
    let copy_path = path.to_string();
    let copy_label = bi(lang, "复制 JSONPath", "Copy JSONPath").to_string();
    if let Some(chip) = json_leaf_chip(value)
        && let Some(text) = value.as_str()
    {
        row = row.child(json_leaf_chip_el(path, text.trim(), chip, theme, lang));
    }
    row = row.child(
        rune::el()
            .key(format!("json-copy-{path}"))
            .role("button")
            .label(format!("{copy_label} {path}"))
            .focusable(true)
            .press_on_return()
            .help(copy_label)
            .size(20.0, 18.0)
            .center()
            .radius(4.0)
            .cursor(rune::Cursor::Pointer)
            .hover(theme.foreground.alpha(0.08))
            .on_press(move |app: &mut QraftApp, tx: &mut Tx| {
                app.copy_with_toast(tx, &copy_path, "JSONPath");
            })
            .child(glyph(&icons::Copy, 11.0, theme.muted_foreground)),
    );
    rows.push(row);

    if !is_container || !open {
        return;
    }
    match value {
        serde_json::Value::Object(map) => {
            for (key, child) in map {
                if *count >= LIMIT {
                    rows.push(
                        rune::text("…")
                            .font(ui::small())
                            .color(theme.muted_foreground),
                    );
                    return;
                }
                let child_path = format!("{path}.{key}");
                push_json_node(
                    &format!("\"{key}\""),
                    &child_path,
                    child,
                    depth + 1,
                    expanded,
                    rows,
                    count,
                    theme,
                    lang,
                );
            }
        }
        serde_json::Value::Array(items) => {
            for (index, child) in items.iter().enumerate() {
                if *count >= LIMIT {
                    rows.push(
                        rune::text("…")
                            .font(ui::small())
                            .color(theme.muted_foreground),
                    );
                    return;
                }
                let child_path = format!("{path}[{index}]");
                push_json_node(
                    &format!("[{index}]"),
                    &child_path,
                    child,
                    depth + 1,
                    expanded,
                    rows,
                    count,
                    theme,
                    lang,
                );
            }
        }
        _ => {}
    }
}

fn json_scalar_preview(value: &serde_json::Value, _lang: Lang) -> String {
    match value {
        serde_json::Value::String(text) => {
            let mut flat = text.replace('\n', "\\n");
            if flat.chars().count() > 80 {
                flat = flat.chars().take(80).collect::<String>() + "…";
            }
            format!("\"{flat}\"")
        }
        other => other.to_string(),
    }
}

/// JSON 叶子字符串的语义推断（对齐 Tauri `json-infer.ts`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JsonLeafChip {
    Url,
    Color,
    Date,
}

/// 推断字符串叶子值：http(s) URL / 十六进制颜色 / ISO 8601 日期时间；只认确凿形态。
fn json_leaf_chip(value: &serde_json::Value) -> Option<JsonLeafChip> {
    let text = value.as_str()?.trim();
    if text.is_empty() {
        return None;
    }
    let lower = text.to_ascii_lowercase();
    if let Some(rest) = lower
        .strip_prefix("http://")
        .or_else(|| lower.strip_prefix("https://"))
        && !rest.is_empty()
        && !rest.chars().any(char::is_whitespace)
    {
        return Some(JsonLeafChip::Url);
    }
    if parse_json_hex_color(text).is_some() {
        return Some(JsonLeafChip::Color);
    }
    if is_iso_datetime(text) {
        return Some(JsonLeafChip::Date);
    }
    None
}

/// 解析 `#RGB/#RGBA/#RRGGBB/#RRGGBBAA` 为展示色块；仅用于预览，不改写原值。
fn parse_json_hex_color(text: &str) -> Option<rune::Color> {
    let body = text.strip_prefix('#')?;
    if !matches!(body.len(), 3 | 4 | 6 | 8) || !body.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let expanded = match body.len() {
        3 | 4 => body.chars().flat_map(|ch| [ch, ch]).collect::<String>(),
        _ => body.to_string(),
    };
    rune::theme::hex(&format!("#{expanded}"))
}

/// ISO 8601 日期时间（要求带 `T` 时间部分；仅日期短横线串不推断，避免误报）。
fn is_iso_datetime(text: &str) -> bool {
    let bytes = text.as_bytes();
    if bytes.len() < 16
        || bytes[4] != b'-'
        || bytes[7] != b'-'
        || bytes[10] != b'T'
        || bytes[13] != b':'
    {
        return false;
    }
    let digits = |range: std::ops::Range<usize>| {
        bytes
            .get(range)
            .is_some_and(|slice| slice.iter().all(u8::is_ascii_digit))
    };
    if !digits(0..4) || !digits(5..7) || !digits(8..10) || !digits(11..13) || !digits(14..16) {
        return false;
    }
    let mut rest = &text[16..];
    if let Some(after) = rest.strip_prefix(':') {
        if after.len() < 2 || !after.as_bytes()[..2].iter().all(u8::is_ascii_digit) {
            return false;
        }
        rest = &after[2..];
    }
    if let Some(after) = rest.strip_prefix('.') {
        let count = after.bytes().take_while(u8::is_ascii_digit).count();
        if count == 0 || count > 9 {
            return false;
        }
        rest = &after[count..];
    }
    if rest.is_empty() || rest == "Z" {
        return true;
    }
    let tail = rest.as_bytes();
    tail.len() == 6
        && matches!(tail[0], b'+' | b'-')
        && tail[1..3].iter().all(u8::is_ascii_digit)
        && tail[3] == b':'
        && tail[4..6].iter().all(u8::is_ascii_digit)
}

/// 叶子行尾的内容推断 chip：点击复制原值（与 Tauri `JsonTreeView` 同语义）。
fn json_leaf_chip_el(path: &str, value: &str, chip: JsonLeafChip, theme: &Theme, lang: Lang) -> El {
    let (label, tip) = match chip {
        JsonLeafChip::Url => (bi(lang, "链接", "URL"), bi(lang, "复制链接", "Copy URL")),
        JsonLeafChip::Color => (
            bi(lang, "颜色", "Color"),
            bi(lang, "复制颜色", "Copy color"),
        ),
        JsonLeafChip::Date => (bi(lang, "日期", "Date"), bi(lang, "复制日期", "Copy date")),
    };
    let copied = value.to_string();
    let mut el = row()
        .key(format!("json-chip-{path}"))
        .role("button")
        .label(format!("{tip} {value}"))
        .focusable(true)
        .press_on_return()
        .help(tip.to_string())
        .h(16.0)
        .items_center()
        .gap(3.0)
        .px(4.0)
        .radius(4.0)
        .fill(theme.muted)
        .border_sides([1.0, 1.0, 1.0, 1.0], theme.border)
        .cursor(rune::Cursor::Pointer)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .on_press(move |app: &mut QraftApp, tx: &mut Tx| {
            app.copy_with_toast(tx, &copied, tip);
        });
    if chip == JsonLeafChip::Color
        && let Some(color) = parse_json_hex_color(value)
    {
        el = el.child(
            rune::el()
                .size(10.0, 10.0)
                .radius(2.0)
                .fill(color)
                .border_sides([1.0, 1.0, 1.0, 1.0], theme.border),
        );
    }
    el.child(
        rune::text(label)
            .font(ui::small())
            .color(theme.muted_foreground),
    )
}

/// 行内（统一 diff）视图的一行：旧/新行号、标记、文本、底色类型与行内差异高亮。
#[derive(Debug, Clone, PartialEq, Eq)]
struct InlineCompareRow {
    row_index: usize,
    old_no: Option<usize>,
    new_no: Option<usize>,
    marker: &'static str,
    text: String,
    kind: crate::tools::CompareKind,
    spans: SpanRanges,
    /// 占位行隐藏的未变更行数；0 表示普通行。
    folded: usize,
}

/// 把并排比较行展开成统一 diff 行（Replace 拆成删除行 + 新增行）；隐藏未变更与并排同口径。
fn compare_inline_rows(
    rows: &[crate::tools::CompareRow],
    hide_unchanged: bool,
) -> Vec<InlineCompareRow> {
    let mut out = Vec::new();
    for (row_index, row) in rows.iter().enumerate() {
        match row.kind {
            crate::tools::CompareKind::Equal => {
                if hide_unchanged {
                    continue;
                }
                out.push(InlineCompareRow {
                    row_index,
                    old_no: row.left_no,
                    new_no: row.right_no,
                    marker: " ",
                    text: row.left.clone(),
                    kind: row.kind,
                    spans: Vec::new(),
                    folded: 0,
                });
            }
            crate::tools::CompareKind::Delete => out.push(InlineCompareRow {
                row_index,
                old_no: row.left_no,
                new_no: None,
                marker: "-",
                text: row.left.clone(),
                kind: row.kind,
                spans: Vec::new(),
                folded: 0,
            }),
            crate::tools::CompareKind::Insert => out.push(InlineCompareRow {
                row_index,
                old_no: None,
                new_no: row.right_no,
                marker: "+",
                text: row.right.clone(),
                kind: row.kind,
                spans: Vec::new(),
                folded: 0,
            }),
            crate::tools::CompareKind::Replace => {
                let (left_spans, right_spans) = inline_change_spans(&row.left, &row.right);
                out.push(InlineCompareRow {
                    row_index,
                    old_no: row.left_no,
                    new_no: None,
                    marker: "-",
                    text: row.left.clone(),
                    kind: crate::tools::CompareKind::Delete,
                    spans: left_spans,
                    folded: 0,
                });
                out.push(InlineCompareRow {
                    row_index,
                    old_no: None,
                    new_no: row.right_no,
                    marker: "+",
                    text: row.right.clone(),
                    kind: crate::tools::CompareKind::Insert,
                    spans: right_spans,
                    folded: 0,
                });
            }
        }
    }
    out
}

/// 行内折叠时每个未变更段保留的上下上下文行数。
const INLINE_FOLD_CONTEXT: usize = 2;

/// 把行内视图中的长未变更段折叠成「上下文 + 占位行」；占位行 `folded` 为隐藏行数。
fn fold_inline_rows(lines: &[InlineCompareRow], context: usize) -> Vec<InlineCompareRow> {
    let mut out = Vec::with_capacity(lines.len());
    let mut index = 0;
    while index < lines.len() {
        if lines[index].kind != crate::tools::CompareKind::Equal {
            out.push(lines[index].clone());
            index += 1;
            continue;
        }
        let start = index;
        while index < lines.len() && lines[index].kind == crate::tools::CompareKind::Equal {
            index += 1;
        }
        let run = &lines[start..index];
        let min_fold = context.saturating_mul(2).saturating_add(2);
        if run.len() >= min_fold {
            out.extend_from_slice(&run[..context]);
            out.push(InlineCompareRow {
                row_index: run[0].row_index,
                old_no: None,
                new_no: None,
                marker: " ",
                text: String::new(),
                kind: crate::tools::CompareKind::Equal,
                spans: Vec::new(),
                folded: run.len() - context * 2,
            });
            out.extend_from_slice(&run[run.len() - context..]);
        } else {
            out.extend_from_slice(run);
        }
    }
    out
}

type SpanRanges = Vec<(usize, usize)>;

/// Replace 行的行内差异范围（字节）：去掉公共前后缀后的中间段；两侧都用于高亮。
fn inline_change_spans(left: &str, right: &str) -> (SpanRanges, SpanRanges) {
    let mut prefix = 0;
    for (a, b) in left.chars().zip(right.chars()) {
        if a == b {
            prefix += a.len_utf8();
        } else {
            break;
        }
    }
    let left_tail: Vec<char> = left[prefix..].chars().rev().collect();
    let right_tail: Vec<char> = right[prefix..].chars().rev().collect();
    let mut suffix = 0;
    for (a, b) in left_tail.iter().zip(right_tail.iter()) {
        if a == b {
            suffix += a.len_utf8();
        } else {
            break;
        }
    }
    let left_end = left.len().saturating_sub(suffix);
    let right_end = right.len().saturating_sub(suffix);
    let left_span = (prefix < left_end).then_some((prefix, left_end));
    let right_span = (prefix < right_end).then_some((prefix, right_end));
    (
        left_span.into_iter().collect(),
        right_span.into_iter().collect(),
    )
}

/// 复制差异块到对侧按钮：该侧无对应行时禁用（不触发写回）。
fn compare_block_action(
    key: &'static str,
    label: &'static str,
    icon: &'static rune::Icon,
    enabled: bool,
    theme: &Theme,
    from_original: bool,
) -> El {
    let mut button = rune::el()
        .key(key)
        .role("button")
        .label(label.to_string())
        .focusable(enabled)
        .press_on_return()
        .help(label.to_string())
        .size(22.0, 20.0)
        .center()
        .radius(6.0)
        .child(glyph(
            icon,
            13.0,
            if enabled {
                theme.muted_foreground
            } else {
                theme.muted_foreground.alpha(0.4)
            },
        ));
    if enabled {
        button = button
            .cursor(rune::Cursor::Pointer)
            .hover(theme.foreground.alpha(0.06))
            .press(theme.foreground.alpha(0.12))
            .on_press(move |app: &mut QraftApp| {
                let _ = crate::tools::compare::copy_compare_block(app, from_original);
            });
    }
    button
}

/// 文本比较输出：等宽双栏行对齐视图（行号 + 变化底色 + 差异块导航/补丁导出）。
fn compare_output_card(
    state: &ToolState,
    compare: &crate::tools::CompareOutput,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
) -> El {
    let block_count = compare.blocks.len();
    let current = compare.blocks.get(compare.current);
    let mut actions = row().items_center().gap(2.0);
    actions = actions
        .child(icon_action_tx(
            &icons::ChevronUp,
            bi(lang, "上一处差异", "Previous change"),
            theme,
            |app: &mut QraftApp, tx: &mut Tx| {
                if let Some(row) = crate::tools::run::compare_step(app, false) {
                    tx.scroll_into_view(format!("compare-row-{row}"));
                }
            },
        ))
        .child(icon_action_tx(
            &icons::ChevronDown,
            bi(lang, "下一处差异", "Next change"),
            theme,
            |app: &mut QraftApp, tx: &mut Tx| {
                if let Some(row) = crate::tools::run::compare_step(app, true) {
                    tx.scroll_into_view(format!("compare-row-{row}"));
                }
            },
        ))
        .child(compare_block_action(
            "compare-copy-to-right",
            bi(lang, "复制差异块到右侧", "Copy change to right"),
            &icons::ChevronRight,
            current.is_some_and(|block| block.orig_start.is_some()),
            theme,
            true,
        ))
        .child(compare_block_action(
            "compare-copy-to-left",
            bi(lang, "复制差异块到左侧", "Copy change to left"),
            &icons::ChevronLeft,
            current.is_some_and(|block| block.mod_start.is_some()),
            theme,
            false,
        ))
        .child(icon_action_tx(
            &icons::Download,
            bi(lang, "导出补丁", "Export patch"),
            theme,
            |app: &mut QraftApp, tx: &mut Tx| {
                let patch = crate::tools::run::compare_patch(app);
                if patch.is_empty() {
                    return;
                }
                let options = FileDialogOptions {
                    title: bi(app.lang, "导出补丁", "Export patch").to_string(),
                    file_name: Some("changes.patch".to_string()),
                    ..FileDialogOptions::default()
                }
                .filter("Patch", &["patch", "diff"]);
                tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
                    if let Ok(Some(path)) = result {
                        if let Err(error) = std::fs::write(&path, &patch) {
                            app.notify_error(
                                bi(app.lang, "导出失败", "Export failed").to_string(),
                                error.to_string(),
                            );
                        } else {
                            app.notify(
                                bi(app.lang, "已导出补丁", "Patch exported").to_string(),
                                path.display().to_string(),
                            );
                        }
                    }
                });
            },
        ))
        .child(icon_action_tx(
            &icons::Copy,
            bi(lang, "复制", "Copy"),
            theme,
            |app: &mut QraftApp, tx| tools::copy_output(app, tx),
        ));
    let inline = state.compare_inline;
    actions = actions.child(
        rune::el()
            .key("compare-inline-toggle")
            .role("button")
            .label(bi(lang, "行内视图", "Inline view").to_string())
            .checked(inline)
            .focusable(true)
            .press_on_return()
            .help(bi(lang, "切换并排 / 行内视图", "Toggle side-by-side / inline").to_string())
            .size(22.0, 20.0)
            .center()
            .radius(6.0)
            .fill(if inline {
                theme.primary.alpha(0.14)
            } else {
                rune::Color::TRANSPARENT
            })
            .hover(ui::hover_fill(theme))
            .press(ui::press_fill(theme))
            .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
            .cursor(rune::Cursor::Pointer)
            .on_press(|app: &mut QraftApp| {
                let state = app.tool_state("text_compare");
                state.compare_inline = !state.compare_inline;
            })
            .child(glyph(
                &icons::Columns2,
                13.0,
                if inline {
                    theme.primary
                } else {
                    theme.muted_foreground
                },
            )),
    );
    let hide_unchanged = state.compare_hide_unchanged;
    actions = actions.child(
        rune::el()
            .key("compare-hide-unchanged")
            .role("button")
            .label(bi(lang, "隐藏未变更", "Hide unchanged").to_string())
            .checked(hide_unchanged)
            .focusable(true)
            .press_on_return()
            .help(bi(lang, "隐藏未变更行", "Hide unchanged lines").to_string())
            .size(22.0, 20.0)
            .center()
            .radius(6.0)
            .fill(if hide_unchanged {
                theme.primary.alpha(0.14)
            } else {
                rune::Color::TRANSPARENT
            })
            .hover(ui::hover_fill(theme))
            .press(ui::press_fill(theme))
            .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
            .cursor(rune::Cursor::Pointer)
            .on_press(|app: &mut QraftApp| {
                let state = app.tool_state("text_compare");
                state.compare_hide_unchanged = !state.compare_hide_unchanged;
            })
            .child(glyph(
                &icons::EyeOff,
                13.0,
                if hide_unchanged {
                    theme.primary
                } else {
                    theme.muted_foreground
                },
            )),
    );
    if inline {
        let inline_fold = state.compare_inline_fold;
        actions = actions.child(
            rune::el()
                .key("compare-inline-fold")
                .role("button")
                .label(bi(lang, "折叠未变更", "Fold unchanged").to_string())
                .checked(inline_fold)
                .focusable(true)
                .press_on_return()
                .help(bi(lang, "折叠长段未变更行", "Fold long unchanged runs").to_string())
                .size(22.0, 20.0)
                .center()
                .radius(6.0)
                .fill(if inline_fold {
                    theme.primary.alpha(0.14)
                } else {
                    rune::Color::TRANSPARENT
                })
                .hover(ui::hover_fill(theme))
                .press(ui::press_fill(theme))
                .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                .cursor(rune::Cursor::Pointer)
                .on_press(|app: &mut QraftApp| {
                    let state = app.tool_state("text_compare");
                    state.compare_inline_fold = !state.compare_inline_fold;
                })
                .child(glyph(
                    &icons::ChevronDown,
                    13.0,
                    if inline_fold {
                        theme.primary
                    } else {
                        theme.muted_foreground
                    },
                )),
        );
    }
    if block_count > 0 {
        actions = actions.child(
            rune::text(format!("{}/{}", compare.current + 1, block_count))
                .font(ui::small())
                .color(theme.muted_foreground)
                .help(bi(lang, "差异位置", "Change position").to_string()),
        );
    }
    let header = card_header(
        if inline {
            bi(lang, "行内比较", "Inline")
        } else {
            bi(lang, "双栏比较", "Side-by-side")
        }
        .to_string(),
        theme,
        actions,
    );

    let mut list = col().w_full();
    if inline {
        let mut lines = compare_inline_rows(&compare.rows, hide_unchanged);
        if state.compare_inline_fold {
            lines = fold_inline_rows(&lines, INLINE_FOLD_CONTEXT);
        }
        for (index, line) in lines.into_iter().enumerate() {
            if line.folded > 0 {
                let label = format!(
                    "⋯ {} {}",
                    line.folded,
                    bi(lang, "行未变更", "unchanged lines")
                );
                list = list.child(
                    row()
                        .key(format!("compare-inline-fold-{index}"))
                        .w_full()
                        .min_w(0.0)
                        .h(18.0)
                        .items_center()
                        .justify_center()
                        .fill(theme.muted.alpha(0.3))
                        .child(
                            rune::text(label.clone())
                                .font(ui::small())
                                .color(theme.muted_foreground)
                                .help(label),
                        ),
                );
                continue;
            }
            let in_current = current
                .is_some_and(|block| line.row_index >= block.first && line.row_index <= block.last);
            let fill = match line.kind {
                crate::tools::CompareKind::Delete => {
                    if in_current {
                        theme.diff_remove_emph
                    } else {
                        theme.diff_remove_line
                    }
                }
                crate::tools::CompareKind::Insert => {
                    if in_current {
                        theme.diff_add_emph
                    } else {
                        theme.diff_add_line
                    }
                }
                _ => rune::Color::TRANSPARENT,
            };
            let marker_color = match line.kind {
                crate::tools::CompareKind::Delete => theme.destructive,
                crate::tools::CompareKind::Insert => theme.success,
                _ => theme.muted_foreground,
            };
            let mut content = rune::text(line.text)
                .font(ui::code())
                .color(theme.foreground)
                .grow(1.0)
                .truncate();
            if !line.spans.is_empty() {
                content = content.spans(
                    line.spans
                        .iter()
                        .map(|&(start, end)| {
                            rune::Span::new(start, end)
                                .bg(theme.warning.alpha(0.4), 1.0)
                                .color(theme.foreground)
                        })
                        .collect::<Vec<_>>(),
                );
            }
            list = list.child(
                row()
                    .key(format!("compare-inline-row-{index}"))
                    .w_full()
                    .min_w(0.0)
                    .h(18.0)
                    .items_center()
                    .fill(fill)
                    .pl(6.0)
                    .child(
                        rune::text(line.old_no.map_or_else(String::new, |no| no.to_string()))
                            .font(ui::code())
                            .color(theme.muted_foreground)
                            .w(34.0)
                            .pr(4.0),
                    )
                    .child(
                        rune::text(line.new_no.map_or_else(String::new, |no| no.to_string()))
                            .font(ui::code())
                            .color(theme.muted_foreground)
                            .w(34.0)
                            .pr(4.0),
                    )
                    .child(
                        rune::text(line.marker.to_string())
                            .font(ui::code())
                            .color(marker_color)
                            .w(14.0)
                            .center(),
                    )
                    .child(content),
            );
        }
    } else {
        for (index, line) in compare.rows.iter().enumerate() {
            if hide_unchanged && line.kind == crate::tools::CompareKind::Equal {
                continue;
            }
            let in_current =
                current.is_some_and(|block| index >= block.first && index <= block.last);
            let left_fill = match line.kind {
                crate::tools::CompareKind::Delete | crate::tools::CompareKind::Replace => {
                    if in_current {
                        theme.diff_remove_emph
                    } else {
                        theme.diff_remove_line
                    }
                }
                _ => rune::Color::TRANSPARENT,
            };
            let right_fill = match line.kind {
                crate::tools::CompareKind::Insert | crate::tools::CompareKind::Replace => {
                    if in_current {
                        theme.diff_add_emph
                    } else {
                        theme.diff_add_line
                    }
                }
                _ => rune::Color::TRANSPARENT,
            };
            let (left_spans, right_spans) = if line.kind == crate::tools::CompareKind::Replace {
                inline_change_spans(&line.left, &line.right)
            } else {
                (Vec::new(), Vec::new())
            };
            let cell = |no: Option<usize>,
                        text: &str,
                        fill: rune::Color,
                        border: bool,
                        spans: &[(usize, usize)]| {
                let mut item = row().h(18.0).min_w(0.0).grow(1.0).items_center().fill(fill);
                if border {
                    item = item.border_sides([0.0, 1.0, 0.0, 0.0], theme.border);
                }
                let mut content = rune::text(text.to_string())
                    .font(ui::code())
                    .color(theme.foreground)
                    .grow(1.0)
                    .truncate();
                if !spans.is_empty() {
                    content = content.spans(
                        spans
                            .iter()
                            .map(|&(start, end)| {
                                rune::Span::new(start, end)
                                    .bg(theme.warning.alpha(0.4), 1.0)
                                    .color(theme.foreground)
                            })
                            .collect::<Vec<_>>(),
                    );
                }
                item.child(
                    rune::text(no.map_or_else(String::new, |no| no.to_string()))
                        .font(ui::code())
                        .color(theme.muted_foreground)
                        .w(34.0)
                        .pr(6.0),
                )
                .child(content)
                .pl(6.0)
            };
            list = list.child(
                row()
                    .key(format!("compare-row-{index}"))
                    .w_full()
                    .min_w(0.0)
                    .items_center()
                    .child(cell(line.left_no, &line.left, left_fill, true, &left_spans))
                    .child(cell(
                        line.right_no,
                        &line.right,
                        right_fill,
                        false,
                        &right_spans,
                    )),
            );
        }
    }
    let body = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(list)
        .scroll_bar_styled(ui::scroll_style(kit, theme));
    let mut summary = format!(
        "{} {} · {} {} · {} {:.1}%",
        compare.rows.len(),
        bi(lang, "行", "rows"),
        compare.blocks.len(),
        bi(lang, "处差异", "changes"),
        bi(lang, "相似度", "similarity"),
        compare.similarity * 100.0
    );
    if let Some(status) = &state.status {
        summary.push_str(" · ");
        summary.push_str(status);
    }
    let stats_row = row()
        .w_full()
        .h(20.0)
        .items_center()
        .px(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.input)
        .child(
            rune::text(summary)
                .font(ui::small())
                .color(theme.muted_foreground),
        );
    col()
        .key("output-card")
        .h_full()
        .min_h(0.0)
        .w_full()
        .child(header)
        .child(body)
        .child(stats_row)
}

/// 文件夹分析输出：扫描报告（概览 + 扩展名/分类/文本指标/最大文件四页签）或按文件分组的搜索结果。
fn folder_report_card(
    state: &ToolState,
    report: &crate::tools::FolderReport,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
) -> El {
    let mut actions = row().items_center().gap(2.0);
    if report.mode == "scan" {
        let labels = [
            bi(lang, "扩展名", "Extensions"),
            bi(lang, "分类", "Categories"),
            bi(lang, "文本指标", "Text metrics"),
            bi(lang, "最大文件", "Largest"),
        ];
        let current = state.folder_tab.min(labels.len().saturating_sub(1));
        actions = actions.child(
            SegmentedControl::new(&labels, Some(current))
                .fit()
                .on_pick(|app: &mut QraftApp, index, _tx| {
                    app.tool_state("folder_analyzer").folder_tab = index;
                })
                .build(kit),
        );
    }
    actions = actions.child(ghost_action_tx(
        &icons::Copy,
        bi(lang, "复制", "Copy"),
        !state.output_text.is_empty(),
        theme,
        tools::copy_output,
    ));
    if let Some(status) = &state.status {
        actions = actions.child(
            rune::text(status.clone())
                .font(ui::small())
                .color(theme.muted_foreground),
        );
    }
    let title = if report.mode == "file" {
        bi(lang, "单文件解析", "File inspection")
    } else if report.mode == "search" {
        bi(lang, "搜索结果", "Search results")
    } else {
        bi(lang, "扫描报告", "Scan report")
    };
    let header = card_header(title.to_string(), theme, actions);

    let body = if report.mode == "file"
        && let Some(file) = report.file.as_ref()
    {
        folder_file_body(state, file, theme, kit, lang)
    } else {
        report.search.as_ref().map_or_else(
            || folder_scan_body(state, report, theme, kit, lang),
            |search| folder_search_body(search, theme, kit, lang),
        )
    };
    col()
        .key("folder-report-card")
        .h_full()
        .min_h(0.0)
        .w_full()
        .child(header)
        .child(body)
}

/// 单文件解析输出：键值详情 + SHA-256 复制 + 文本预览（只读 `CodeEditor`）。
fn folder_file_body(
    state: &ToolState,
    file: &crate::tools::FolderFileReport,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
) -> El {
    let category = match file.category.as_str() {
        "code" => bi(lang, "代码", "Code"),
        "document" => bi(lang, "文档", "Document"),
        "image" => bi(lang, "图像", "Image"),
        "video" => bi(lang, "视频", "Video"),
        "audio" => bi(lang, "音频", "Audio"),
        "archive" => bi(lang, "压缩包", "Archive"),
        "binary" => bi(lang, "二进制", "Binary"),
        _ => bi(lang, "其他", "Other"),
    };
    let type_value = file
        .magic
        .as_ref()
        .filter(|magic| !magic.is_empty())
        .map_or_else(
            || category.to_string(),
            |magic| format!("{category} (magic: {magic})"),
        );
    let size_value = if file.size_bytes >= 1024 {
        format!(
            "{} ({} B)",
            crate::tools::media::format_bytes(file.size_bytes),
            file.size_bytes
        )
    } else {
        format!("{} B", file.size_bytes)
    };
    let mut rows_spec: Vec<(String, String, Option<String>)> = vec![
        (
            bi(lang, "路径", "Path").to_string(),
            file.path.clone(),
            None,
        ),
        (bi(lang, "类型", "Type").to_string(), type_value, None),
        (bi(lang, "大小", "Size").to_string(), size_value, None),
    ];
    if file.is_text {
        rows_spec.push((
            bi(lang, "编码", "Encoding").to_string(),
            file.encoding.clone().unwrap_or_else(|| "-".to_string()),
            None,
        ));
        rows_spec.push((
            bi(lang, "行数 / 词数 / 字符", "Lines / words / chars").to_string(),
            format!(
                "{} / {} / {}",
                file.lines.unwrap_or(0),
                file.words.unwrap_or(0),
                file.chars.unwrap_or(0)
            ),
            None,
        ));
    }
    rows_spec.push((
        "SHA-256".to_string(),
        file.sha256.clone(),
        Some(file.sha256.clone()),
    ));
    let mut list = col().w_full().gap(4.0);
    for (index, (label, value, copy)) in rows_spec.into_iter().enumerate() {
        let value_el = rune::text(value.clone())
            .font(ui::code())
            .color(theme.foreground)
            .grow(1.0)
            .min_w(0.0);
        let value_el = if copy.is_some() {
            // 连续十六进制不可折行：截断展示并提供完整值悬浮提示，复制按钮固定在行尾。
            value_el.truncate().help_when_truncated(value)
        } else {
            value_el.wrap()
        };
        let mut row = row()
            .key(format!("folder-inspect-row-{index}"))
            .w_full()
            .items_center()
            .gap(12.0)
            .child(
                rune::text(label)
                    .font(ui::small_medium())
                    .color(theme.muted_foreground)
                    .w(128.0),
            )
            .child(value_el);
        if let Some(sha) = copy {
            let label = bi(lang, "复制 SHA-256", "Copy SHA-256").to_string();
            let hint = label.clone();
            row = row.child(
                rune::el()
                    .key("folder-inspect-copy-sha")
                    .role("button")
                    .label(label)
                    .focusable(true)
                    .press_on_return()
                    .help(hint)
                    .size(20.0, 18.0)
                    .center()
                    .radius(4.0)
                    .cursor(rune::Cursor::Pointer)
                    .hover(theme.foreground.alpha(0.08))
                    .press(theme.foreground.alpha(0.12))
                    .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                    .on_press(move |app: &mut QraftApp, tx: &mut Tx| {
                        app.copy_with_toast(tx, &sha, "SHA-256");
                    })
                    .child(glyph(&icons::Copy, 11.0, theme.muted_foreground)),
            );
        }
        list = list.child(row);
    }
    let preview = state.texts.get("folder_preview").map(|edit| {
        rune_kit::CodeEditor::new(edit)
            .plain()
            .key("folder-inspect-preview")
            .label(bi(lang, "内容预览", "Content preview").to_string())
            .language_opt(
                crate::tools::editor::language_for(Some(std::path::Path::new(&file.path)))
                    .map(str::to_string),
            )
            .syntax_theme(rune_kit::syntax::SyntaxTheme::from_kit(kit))
            .style(rune::TextStyle::new(13.0, 400.0).lh(20.0).mono())
            .width(None)
            .height(300.0)
            .read_only(true)
            .line_numbers(true)
            .highlight_active_line(false)
            .highlight_matching_brackets(false)
            .scroll_bar_styled(ui::scroll_style(kit, theme))
            .build(kit)
    });
    let mut body = col()
        .key("folder-file-body")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(10.0)
        .padding(12.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(list);
    if let Some(preview) = preview {
        body = body
            .child(rune::el().w_full().h(1.0).fill(theme.border))
            .child(
                rune::text(bi(lang, "内容预览", "Content preview"))
                    .font(ui::small_medium())
                    .color(theme.muted_foreground),
            )
            .child(
                rune::el()
                    .w_full()
                    .radius(10.0)
                    .border(1.0, theme.border)
                    .clip_rounded(10.0)
                    .child(preview),
            );
    }
    body.scroll_bar_styled(ui::scroll_style(kit, theme))
}

fn folder_scan_body(
    state: &ToolState,
    report: &crate::tools::FolderReport,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
) -> El {
    let stat = |key: &'static str, label: &'static str, value: String| {
        col()
            .key(key)
            .grow(1.0)
            .min_w(0.0)
            .gap(2.0)
            .px(10.0)
            .py(6.0)
            .radius(8.0)
            .fill(theme.muted.alpha(0.4))
            .child(
                rune::text(label.to_string())
                    .font(ui::small())
                    .color(theme.muted_foreground),
            )
            .child(
                rune::text(value)
                    .font(ui::body_medium())
                    .color(theme.foreground)
                    .truncate(),
            )
    };
    let summary_stats_row = row()
        .w_full()
        .gap(8.0)
        .px(8.0)
        .py(8.0)
        .child(stat(
            "folder-stat-files",
            bi(lang, "文件", "Files"),
            report.total_files.to_string(),
        ))
        .child(stat(
            "folder-stat-dirs",
            bi(lang, "目录", "Directories"),
            report.total_dirs.to_string(),
        ))
        .child(stat(
            "folder-stat-size",
            bi(lang, "总大小", "Total size"),
            crate::tools::media::format_bytes(report.total_bytes),
        ))
        .child(stat(
            "folder-stat-elapsed",
            bi(lang, "耗时", "Elapsed"),
            format!("{} ms", report.elapsed_ms),
        ));

    let header_cell = |text: &str, grow: bool| {
        let mut label = rune::text(text.to_string())
            .font(ui::small_medium())
            .color(theme.muted_foreground);
        if grow {
            label = label.grow(1.0).min_w(0.0);
        }
        label
    };
    let mut list = col().w_full();
    match state.folder_tab.min(3) {
        0 => {
            list = list.child(
                row()
                    .w_full()
                    .h(22.0)
                    .items_center()
                    .gap(8.0)
                    .px(8.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                    .child(header_cell(bi(lang, "扩展名", "Extension"), true))
                    .child(
                        row()
                            .w(64.0)
                            .justify_end()
                            .child(header_cell(bi(lang, "数量", "Count"), false)),
                    )
                    .child(
                        row()
                            .w(88.0)
                            .justify_end()
                            .child(header_cell(bi(lang, "大小", "Size"), false)),
                    ),
            );
            for (index, item) in report.by_extension.iter().enumerate() {
                let ext = if item.ext.is_empty() {
                    bi(lang, "（无扩展名）", "(no extension)").to_string()
                } else {
                    item.ext.clone()
                };
                list = list.child(
                    row()
                        .key(format!("folder-ext-row-{index}"))
                        .w_full()
                        .min_h(20.0)
                        .items_center()
                        .gap(8.0)
                        .px(8.0)
                        .child(
                            rune::text(ext)
                                .font(ui::code())
                                .color(theme.foreground)
                                .grow(1.0)
                                .min_w(0.0)
                                .truncate(),
                        )
                        .child(
                            rune::text(item.files.to_string())
                                .font(ui::code())
                                .color(theme.muted_foreground)
                                .w(64.0),
                        )
                        .child(
                            rune::text(crate::tools::media::format_bytes(item.bytes))
                                .font(ui::code())
                                .color(theme.muted_foreground)
                                .w(88.0),
                        ),
                );
            }
        }
        1 => {
            list = list.child(
                row()
                    .w_full()
                    .h(22.0)
                    .items_center()
                    .gap(8.0)
                    .px(8.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                    .child(header_cell(bi(lang, "分类", "Category"), true))
                    .child(
                        row()
                            .w(64.0)
                            .justify_end()
                            .child(header_cell(bi(lang, "数量", "Count"), false)),
                    )
                    .child(
                        row()
                            .w(88.0)
                            .justify_end()
                            .child(header_cell(bi(lang, "大小", "Size"), false)),
                    ),
            );
            for (index, item) in report.by_category.iter().enumerate() {
                list = list.child(
                    row()
                        .key(format!("folder-cat-row-{index}"))
                        .w_full()
                        .min_h(20.0)
                        .items_center()
                        .gap(8.0)
                        .px(8.0)
                        .child(
                            rune::text(folder_category_label(&item.category, lang))
                                .font(ui::small())
                                .color(theme.foreground)
                                .grow(1.0)
                                .min_w(0.0),
                        )
                        .child(
                            rune::text(item.files.to_string())
                                .font(ui::code())
                                .color(theme.muted_foreground)
                                .w(64.0),
                        )
                        .child(
                            rune::text(crate::tools::media::format_bytes(item.bytes))
                                .font(ui::code())
                                .color(theme.muted_foreground)
                                .w(88.0),
                        ),
                );
            }
        }
        2 => {
            let metrics = &report.text_metrics;
            list = list.child(
                col()
                    .w_full()
                    .px(8.0)
                    .py(6.0)
                    .gap(2.0)
                    .child(
                        rune::text(format!(
                            "{} {} · {} {} · {} {} · {} {}",
                            bi(lang, "分析", "Analyzed"),
                            metrics.files_analyzed,
                            bi(lang, "行", "lines"),
                            metrics.lines,
                            bi(lang, "词", "words"),
                            metrics.words,
                            bi(lang, "字符", "chars"),
                            metrics.chars,
                        ))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                    )
                    .child(
                        rune::text(format!(
                            "{} {} · {} {}",
                            bi(lang, "跳过大文件", "Skipped large"),
                            metrics.files_skipped_large,
                            bi(lang, "跳过二进制", "Skipped binary"),
                            metrics.files_skipped_binary
                        ))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                    ),
            );
            for (index, item) in metrics.by_extension.iter().enumerate() {
                list = list.child(
                    row()
                        .key(format!("folder-text-row-{index}"))
                        .w_full()
                        .min_h(20.0)
                        .items_center()
                        .gap(8.0)
                        .px(8.0)
                        .child(
                            rune::text(if item.ext.is_empty() {
                                bi(lang, "（无扩展名）", "(no extension)").to_string()
                            } else {
                                item.ext.clone()
                            })
                            .font(ui::code())
                            .color(theme.foreground)
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate(),
                        )
                        .child(
                            rune::text(format!("{} files", item.files))
                                .font(ui::code())
                                .color(theme.muted_foreground)
                                .w(88.0),
                        )
                        .child(
                            rune::text(format!("{} L", item.lines))
                                .font(ui::code())
                                .color(theme.muted_foreground)
                                .w(80.0),
                        )
                        .child(
                            rune::text(format!("{} W", item.words))
                                .font(ui::code())
                                .color(theme.muted_foreground)
                                .w(80.0),
                        ),
                );
            }
        }
        _ => {
            for (index, item) in report.largest_files.iter().enumerate() {
                list = list.child(
                    row()
                        .key(format!("folder-largest-row-{index}"))
                        .w_full()
                        .min_h(20.0)
                        .items_center()
                        .gap(8.0)
                        .px(8.0)
                        .child(
                            rune::text(item.path.clone())
                                .font(ui::code())
                                .color(theme.foreground)
                                .grow(1.0)
                                .min_w(0.0)
                                .truncate()
                                .help(item.path.clone()),
                        )
                        .child(
                            rune::text(crate::tools::media::format_bytes(item.bytes))
                                .font(ui::code())
                                .color(theme.muted_foreground)
                                .w(88.0),
                        ),
                );
            }
        }
    }
    let scroll = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .child(list)
        .scroll_bar_styled(ui::scroll_style(kit, theme));
    let root_row = row().w_full().px(10.0).pt(6.0).child(
        rune::text(report.root.clone())
            .font(ui::small())
            .color(theme.muted_foreground)
            .truncate()
            .help(report.root.clone()),
    );
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(root_row)
        .child(summary_stats_row)
        .child(scroll)
}

fn folder_search_body(
    search: &crate::tools::FolderSearchReport,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
) -> El {
    use std::fmt::Write as _;
    let mut summary = format!(
        "{} {} · {} {} · {} {}",
        bi(lang, "模式", "Pattern"),
        search.pattern,
        bi(lang, "命中", "Matches"),
        search.total_matches,
        bi(lang, "文件", "Files"),
        search.files_with_matches
    );
    let _ = write!(
        summary,
        " · {} {}",
        bi(lang, "已扫描", "Scanned"),
        search.files_scanned
    );
    if search.is_regex {
        let _ = write!(summary, " · {}", bi(lang, "正则", "Regex"));
    }
    if search.case_insensitive {
        let _ = write!(summary, " · {}", bi(lang, "忽略大小写", "Ignore case"));
    }
    if search.files_skipped_large > 0 {
        let _ = write!(
            summary,
            " · {} {}",
            bi(lang, "跳过大文件", "Skipped large"),
            search.files_skipped_large
        );
    }
    let summary_row = row().w_full().px(8.0).py(6.0).child(
        rune::text(summary)
            .font(ui::small())
            .color(theme.muted_foreground)
            .wrap(),
    );
    let body = if search.results.is_empty() {
        col().w_full().grow(1.0).min_h(0.0).center().child(
            rune::text(bi(lang, "没有找到匹配内容", "No matches found"))
                .font(ui::small())
                .color(theme.muted_foreground),
        )
    } else {
        let mut list = col().w_full();
        for (index, file) in search.results.iter().enumerate() {
            let mut group = col()
                .key(format!("folder-search-group-{index}"))
                .w_full()
                .gap(1.0)
                .px(8.0)
                .py(4.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border);
            group = group.child(
                row()
                    .w_full()
                    .items_center()
                    .gap(8.0)
                    .child(
                        rune::text(file.path.clone())
                            .font(ui::code())
                            .color(theme.foreground)
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate()
                            .help(file.path.clone()),
                    )
                    .child(
                        rune::text(file.match_count.to_string())
                            .font(ui::code())
                            .color(theme.muted_foreground)
                            .w(40.0),
                    ),
            );
            for mat in &file.matches {
                group = group.child(
                    row()
                        .w_full()
                        .min_h(18.0)
                        .items_center()
                        .gap(8.0)
                        .child(
                            rune::text(format!("L{}:C{}", mat.line, mat.column))
                                .font(ui::code())
                                .color(theme.muted_foreground)
                                .w(84.0),
                        )
                        .child(
                            rune::text(mat.preview.clone())
                                .font(ui::code())
                                .color(theme.foreground)
                                .grow(1.0)
                                .min_w(0.0)
                                .truncate()
                                .help(mat.preview.clone()),
                        ),
                );
            }
            list = list.child(group);
        }
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .scroll_edge_fade(16.0)
            .child(list)
            .scroll_bar_styled(ui::scroll_style(kit, theme))
    };
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(summary_row)
        .child(body)
}

fn folder_category_label(category: &str, lang: Lang) -> &'static str {
    match category {
        "Code" => bi(lang, "代码", "Code"),
        "Data" => bi(lang, "数据", "Data"),
        "Media" => bi(lang, "媒体", "Media"),
        "Docs" => bi(lang, "文档", "Documents"),
        _ => bi(lang, "其它", "Other"),
    }
}

/// 重复检测输出：值/数量表 + 总计/不重复/重复摘要 + 去重/复制/导出 TSV。
fn duplicates_output_card(
    state: &ToolState,
    table: &crate::tools::DuplicateTable,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
) -> El {
    let table_text = table.table_text();
    let copy_text = table_text.clone();
    let copy_label = bi(lang, "重复项表格", "duplicates table").to_string();
    let export_text = if table_text.is_empty() {
        String::new()
    } else {
        format!(
            "\u{feff}{}\t{}\n{table_text}",
            bi(lang, "值", "Value"),
            bi(lang, "数量", "Count")
        )
    };
    let mut actions = row().items_center().gap(2.0);
    actions = actions
        .child(ghost_action_tx(
            &icons::WandSparkles,
            bi(lang, "去重", "Dedupe"),
            !state.input.text.is_empty(),
            theme,
            |app, _tx| tools::apply_duplicate_dedupe(app),
        ))
        .child(ghost_action_tx(
            &icons::Copy,
            bi(lang, "复制表格", "Copy table"),
            !table_text.is_empty(),
            theme,
            move |app, tx| app.copy_with_toast(tx, &copy_text, &copy_label),
        ))
        .child(ghost_action_tx(
            &icons::Download,
            bi(lang, "导出 TSV", "Export TSV"),
            !export_text.is_empty(),
            theme,
            move |app, tx| {
                let options = FileDialogOptions {
                    title: bi(app.lang, "导出 TSV", "Export TSV").to_string(),
                    file_name: Some("duplicates.tsv".to_string()),
                    ..FileDialogOptions::default()
                }
                .filter("TSV", &["tsv"]);
                let payload = export_text.clone();
                tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
                    if let Ok(Some(path)) = result {
                        if let Err(error) = std::fs::write(&path, &payload) {
                            app.notify_error(
                                bi(app.lang, "导出失败", "Export failed").to_string(),
                                error.to_string(),
                            );
                        } else {
                            app.notify(
                                bi(app.lang, "已导出 TSV", "TSV exported").to_string(),
                                path.display().to_string(),
                            );
                        }
                    }
                });
            },
        ));
    if let Some(status) = &state.status {
        actions = actions.child(
            rune::text(status.clone())
                .font(ui::small())
                .color(theme.muted_foreground),
        );
    }
    let header = card_header(bi(lang, "重复项", "Duplicates").to_string(), theme, actions);

    let body = if table.rows.is_empty() {
        col().w_full().grow(1.0).min_h(0.0).center().child(
            rune::text(bi(lang, "暂无重复项", "No duplicates yet"))
                .font(ui::small())
                .color(theme.muted_foreground),
        )
    } else {
        let mut list = col().w_full();
        list = list.child(
            row()
                .w_full()
                .h(22.0)
                .items_center()
                .gap(8.0)
                .px(8.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(
                    rune::text(bi(lang, "值", "Value"))
                        .font(ui::small_medium())
                        .color(theme.muted_foreground)
                        .grow(1.0)
                        .min_w(0.0),
                )
                .child(
                    rune::text(bi(lang, "数量", "Count"))
                        .font(ui::small_medium())
                        .color(theme.muted_foreground)
                        .w(48.0),
                ),
        );
        for (index, item) in table.rows.iter().enumerate() {
            list = list.child(
                row()
                    .key(format!("duplicate-row-{index}"))
                    .w_full()
                    .min_h(20.0)
                    .items_center()
                    .gap(8.0)
                    .px(8.0)
                    .child(
                        rune::text(item.value.clone())
                            .font(ui::code())
                            .color(theme.foreground)
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate()
                            .help(item.value.clone()),
                    )
                    .child(
                        rune::text(item.count.to_string())
                            .font(ui::code())
                            .color(theme.muted_foreground)
                            .w(48.0),
                    ),
            );
        }
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .scroll_edge_fade(16.0)
            .child(list)
            .scroll_bar_styled(ui::scroll_style(kit, theme))
    };
    let mut summary = format!(
        "{} {} · {} {}",
        bi(lang, "总计", "Total"),
        table.total,
        bi(lang, "重复", "Duplicate"),
        table.duplicated
    );
    if table.include_unique {
        use std::fmt::Write as _;
        let _ = write!(
            summary,
            " · {} {}",
            bi(lang, "不重复", "Unique"),
            table.unique
        );
    }
    let stats_row = row()
        .w_full()
        .h(20.0)
        .items_center()
        .px(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.input)
        .child(
            rune::text(summary)
                .font(ui::small())
                .color(theme.muted_foreground),
        );
    col()
        .key("duplicates-card")
        .h_full()
        .min_h(0.0)
        .w_full()
        .child(header)
        .child(body)
        .child(stats_row)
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
    layers: &mut Vec<El>,
) -> El {
    let mut actions = row().items_center().gap(2.0);
    if state.running {
        let percent = state.progress.load(std::sync::atomic::Ordering::Relaxed);
        actions = actions.child(
            row()
                .items_center()
                .gap(4.0)
                .px(6.0)
                .child(
                    rune_kit::Spinner::new()
                        .size(12.0)
                        .color(theme.muted_foreground)
                        .build(kit),
                )
                .child(
                    rune::text(if percent > 0 {
                        format!("{percent}%")
                    } else {
                        bi(lang, "执行中", "Running").to_string()
                    })
                    .font(ui::small())
                    .color(theme.muted_foreground),
                ),
        );
        actions = actions.child(
            row().w(64.0).child(
                Progress::new(if percent > 0 {
                    Some(f32::from(percent) / 100.0)
                } else {
                    None
                })
                .build(kit),
            ),
        );
        actions = actions.child(icon_action(
            &icons::X,
            bi(lang, "取消", "Cancel"),
            theme,
            |app: &mut QraftApp| tools::cancel_current(app),
        ));
    } else if !two_pane {
        actions = actions.child(action_button(run, theme, |app: &mut QraftApp| {
            tools::execute_current(app);
        }));
    }
    if tool_id == "json_formatter" && !app.prefs.json_history.is_empty() {
        actions = actions.child(json_history_menu(app, state, theme, kit, lang, layers));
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
    if tool_id == "qrcode_tool" && state.str_value("mode") != "scan" {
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
    if !state.output_text.is_empty()
        && let Some(send) = send_to_select(state, theme, kit, lang, tool_id, layers)
    {
        actions = actions.child(send);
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
                .font(ui::small())
                .color(theme.muted_foreground),
        );
    }

    if tool_id == "folder_analyzer"
        && let Some(report) = state.folder_report.as_ref()
    {
        return folder_report_card(state, report, theme, kit, lang);
    }

    if tool_id == "duplicate_detector"
        && let Some(table) = state.duplicates.as_ref()
    {
        return duplicates_output_card(state, table, theme, kit, lang);
    }

    if tool_id == "text_compare"
        && let Some(compare) = &state.compare
        && !compare.degraded
    {
        return compare_output_card(state, compare, theme, kit, lang);
    }

    if tool_id == "json_formatter"
        && state.str_value("view") == "tree"
        && let Ok(value) = serde_json::from_str::<serde_json::Value>(&state.output_text)
    {
        return json_tree_card(state, &value, theme, kit, lang, actions);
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
                        .radius(14.0)
                        .fill(color)
                        .border(1.0, theme.border),
                ),
            )
            .child(area.w_full())
            .child(status_bar(stats(&state.output), theme, lang));
    }

    if tool_id == "image_metadata"
        && let Preview::File { bytes, name, .. } = &state.preview
        && is_image_name(name)
        && let Some(image) = app
            .image_cache
            .as_ref()
            .map(|cache| cache.load(bytes.clone()))
    {
        let area = TextArea::new(&state.output)
            .plain()
            .label("Output")
            .width(None)
            .rows(200)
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
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .padding(12.0)
                    .gap(10.0)
                    .child(
                        rune::el()
                            .w_full()
                            .h(140.0)
                            .radius(10.0)
                            .pixels_fit(image.pixels(), rune::SurfaceFit::Fit),
                    )
                    .child(area.w_full().grow(1.0).min_h(0.0)),
            )
            .child(status_bar(stats(&state.output), theme, lang));
    }

    if let Preview::File { name, .. } = &state.preview
        && name.to_ascii_lowercase().ends_with(".pdf")
        && let Some(png) = state.preview_pdf_png.as_ref()
        && let Some(image) = app
            .image_cache
            .as_ref()
            .map(|cache| cache.load(png.clone()))
    {
        let area = TextArea::new(&state.output)
            .plain()
            .label("Output")
            .width(None)
            .rows(200)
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
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .padding(12.0)
                    .gap(8.0)
                    .child(
                        rune::el()
                            .key("base64-pdf-preview")
                            .w_full()
                            .h(220.0)
                            .radius(10.0)
                            .border(1.0, theme.border)
                            .pixels_fit(image.pixels(), rune::SurfaceFit::Fit),
                    )
                    .child(area.w_full().grow(1.0).min_h(0.0)),
            )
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

    let precision = if tool_id == "json_formatter" {
        crate::logic::json_ops::find_json_precision_issues(&state.input.text)
    } else {
        Vec::new()
    };
    let mut card = col()
        .key("output-card")
        .h_full()
        .min_h(0.0)
        .w_full()
        .child(header);
    if !precision.is_empty() {
        card = card.child(json_precision_bar(&precision, theme, lang));
    }
    card.child(area.w_full().grow(1.0).min_h(0.0))
        .child(status_bar(stats(&state.output), theme, lang))
}

/// JSON 大整数/长小数精度告警条（基于源文本扫描，不依赖解析后的值）。
fn json_precision_bar(
    issues: &[crate::logic::json_ops::PrecisionIssue],
    theme: &Theme,
    lang: Lang,
) -> El {
    let sample = issues.first().map_or("", |issue| issue.raw.as_str());
    let message = if lang.is_zh() {
        format!(
            "检测到 {} 处大整数/长小数可能丢失精度：{}（以源文本为准）",
            issues.len(),
            sample
        )
    } else {
        format!(
            "{} number(s) may lose precision: {} (source text is authoritative)",
            issues.len(),
            sample
        )
    };
    row()
        .key("json-precision-warning")
        .w_full()
        .items_center()
        .gap(6.0)
        .px(8.0)
        .py(4.0)
        .fill(theme.warning.alpha(0.12))
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.warning)
        .child(glyph(&icons::TriangleAlert, 13.0, theme.warning))
        .child(
            rune::text(message)
                .font(ui::small())
                .color(theme.warning)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
}

/// 文本处理工具（legacy toolId `json_minifier`）：分组转换按钮 + 输入/输出双栏。
///
/// 转换按钮即时把结果写入输出框（输入保持不变），与 Tauri `TextProcessor`
/// 的交互一致；查找替换与提取走配置行，统计按同一语料口径显示在状态栏。
#[allow(clippy::too_many_lines)]
fn text_processor_panel(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    _height: f32,
    layers: &mut Vec<El>,
) -> El {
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
    let config = text_processor_config(app, state, theme, kit, lang, layers);
    let input = text_processor_input_card(state, theme, kit, lang);
    let output = text_processor_output_card(state, theme, kit, lang, layers);
    let body = SplitPane::horizontal(state.split_ratio, input, output)
        .key("textproc-split")
        .min_sizes(180.0, 180.0)
        .divider_width(1.0)
        .divider_color(theme.border)
        .on_change(move |app: &mut QraftApp, ratio| {
            app.tool_state("json_minifier").split_ratio = ratio;
        })
        .on_double_press(move |app: &mut QraftApp| {
            app.tool_state("json_minifier").split_ratio = 0.5;
        })
        .build(kit)
        .w_full()
        .grow(1.0)
        .min_h(0.0);
    page.child(
        ui::card(theme, 8.0)
            .key("tool-card")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(config)
            .child(body),
    )
}

/// 配置卡：三排转换按钮 + 查找替换 + 提取。
fn text_processor_config(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    layers: &mut Vec<El>,
) -> El {
    let _ = app;
    let mut transforms = col().w_full().gap(4.0);
    for groups in [
        &text_ops::FIRST_ROW_GROUPS[..],
        &text_ops::SECOND_ROW_GROUPS[..],
        &text_ops::THIRD_ROW_GROUPS[..],
    ] {
        let mut line = row().w_full().flex_wrap().items_center().gap(12.0);
        for group in groups {
            let mut chunk = row().items_center().gap(2.0);
            for transform in *group {
                chunk = chunk.child(text_transform_chip(*transform, theme, lang));
            }
            line = line.child(chunk);
        }
        transforms = transforms.child(line);
    }

    let mut find = row().items_center().flex_wrap().gap(8.0);
    if let Some(model) = state.texts.get("find") {
        find = find.child(
            TextInput::new(model)
                .width(Some(160.0))
                .label(bi(lang, "查找文本", "Find text").to_string())
                .placeholder(bi(lang, "查找文本", "Find text").to_string())
                .on_edit(move |app: &mut QraftApp| app.tool_text_mut("json_minifier", "find"))
                .build(kit),
        );
    }
    if let Some(model) = state.texts.get("replace") {
        find = find.child(
            TextInput::new(model)
                .width(Some(160.0))
                .label(bi(lang, "替换为", "Replace with").to_string())
                .placeholder(bi(lang, "替换为（支持 $1）", "Replace ($1 groups)").to_string())
                .on_edit(move |app: &mut QraftApp| app.tool_text_mut("json_minifier", "replace"))
                .build(kit),
        );
    }
    find = find.child(text_toggle(
        state,
        theme,
        kit,
        "regex",
        bi(lang, "正则", "Regex"),
    ));
    find = find.child(text_toggle(
        state,
        theme,
        kit,
        "case_sensitive",
        bi(lang, "区分大小写", "Case sensitive"),
    ));
    find = find.child(text_chip(bi(lang, "替换", "Replace"), theme, |app| {
        apply_text_find_replace(app);
    }));

    let mut extract = row().items_center().flex_wrap().gap(8.0);
    extract = extract.child(select_control(
        state,
        kit,
        lang,
        "json_minifier",
        "extract",
        bi(lang, "提取", "Extract"),
        fields::EXTRACT_PRESETS,
        layers,
    ));
    extract = extract.child(text_chip(bi(lang, "提取", "Extract"), theme, |app| {
        apply_text_extract(app);
    }));

    let mut extras = row().items_center().flex_wrap().gap(8.0);
    extras = extras.child(text_chip(
        bi(lang, "词频", "Word freq"),
        theme,
        apply_text_word_frequency,
    ));
    if let Some(model) = state.texts.get("keyword") {
        extras = extras.child(
            TextInput::new(model)
                .width(Some(150.0))
                .label(bi(lang, "删除包含关键字的行", "Remove lines containing").to_string())
                .placeholder(bi(lang, "删除包含关键字的行", "Remove lines containing").to_string())
                .on_edit(move |app: &mut QraftApp| app.tool_text_mut("json_minifier", "keyword"))
                .build(kit),
        );
    }
    extras = extras.child(text_chip(
        bi(lang, "删含字行", "Remove matching"),
        theme,
        apply_text_remove_lines,
    ));
    if let Some(model) = state.texts.get("prefix") {
        extras = extras.child(
            TextInput::new(model)
                .width(Some(110.0))
                .label(bi(lang, "行前缀", "Line prefix").to_string())
                .placeholder(bi(lang, "行前缀", "Line prefix").to_string())
                .on_edit(move |app: &mut QraftApp| app.tool_text_mut("json_minifier", "prefix"))
                .build(kit),
        );
    }
    extras = extras.child(text_chip(
        bi(lang, "加前缀", "Add prefix"),
        theme,
        apply_text_prefix,
    ));
    extras = extras.child(text_chip(
        bi(lang, "行编号", "Number lines"),
        theme,
        apply_text_number_lines,
    ));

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
                        .font(ui::small_medium())
                        .color(theme.foreground),
                )
                .child(
                    rune::text(bi(
                        lang,
                        "常用文本处理：转义、URL、Unicode、大小写、行操作、查找、提取与词频",
                        "Escape, URL, Unicode, case, line tools, find, extract and word frequency",
                    ))
                    .font(ui::small())
                    .color(theme.muted_foreground),
                ),
        )
        .child(
            col()
                .w_full()
                .px(12.0)
                .py(8.0)
                .gap(6.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
                .child(text_config_line(
                    bi(lang, "转换", "Transforms"),
                    transforms,
                    theme,
                ))
                .child(text_config_line(bi(lang, "查找", "Find"), find, theme))
                .child(text_config_line(
                    bi(lang, "提取", "Extract"),
                    extract,
                    theme,
                ))
                .child(text_config_line(bi(lang, "行/词", "Lines"), extras, theme)),
        )
}

fn text_config_line(caption: &str, control: El, theme: &Theme) -> El {
    row()
        .w_full()
        .items_start()
        .gap(8.0)
        .child(
            rune::text(caption.to_string())
                .font(ui::small())
                .color(theme.muted_foreground)
                .w(96.0),
        )
        .child(control.grow(1.0).min_w(0.0))
}

/// 22px 操作码片：与配置栏 h-7 控件同高，文字 11.5。
fn text_chip(label: &str, theme: &Theme, on_press: impl Fn(&mut QraftApp) + 'static) -> El {
    row()
        .key(format!("textop-{label}"))
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .h(22.0)
        .items_center()
        .px(6.0)
        .radius(6.0)
        .border(1.0, theme.input)
        .cursor(rune::Cursor::Pointer)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .on_press(on_press)
        .child(
            rune::text(label.to_string())
                .font(ui::small())
                .color(theme.foreground),
        )
}

fn text_transform_chip(transform: text_ops::Transform, theme: &Theme, lang: Lang) -> El {
    let (zh, en) = transform.label();
    text_chip(if lang.is_zh() { zh } else { en }, theme, move |app| {
        apply_text_transform(app, transform);
    })
}

fn text_toggle(
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    key: &'static str,
    label: &'static str,
) -> El {
    let current = state.bool_value(key);
    row()
        .items_center()
        .gap(6.0)
        .child(
            rune::text(label.to_string())
                .font(ui::small())
                .color(theme.muted_foreground),
        )
        .child(
            Switch::new(current)
                .label(label.to_string())
                .hide_label()
                .on_toggle(move |app: &mut QraftApp| {
                    let state = app.tool_state("json_minifier");
                    let next = !state.bool_value(key);
                    state.set_value(key, serde_json::Value::Bool(next));
                })
                .build(kit),
        )
}

/// 输入卡：可编辑输入 + 统计状态栏。
fn text_processor_input_card(state: &ToolState, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let header = card_header(
        bi(lang, "输入", "Input").to_string(),
        theme,
        ghost_action(
            &icons::Trash2,
            bi(lang, "清空", "Clear"),
            true,
            theme,
            |app: &mut QraftApp| tools::clear_current(app),
        ),
    );
    let area = TextArea::new(&state.input)
        .plain()
        .label("Input")
        .width(None)
        .rows(200)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
        .on_edit(move |app: &mut QraftApp| app.tool_input_mut("json_minifier"))
        .build(kit);
    col()
        .key("input-card")
        .h_full()
        .min_h(0.0)
        .w_full()
        .child(header)
        .child(area.w_full().grow(1.0).min_h(0.0))
        .child(text_processor_stats(
            &state.input,
            theme,
            lang,
            "text-input-stats-copy",
        ))
}

/// 输出卡：只读结果 + 「作为输入」/发送到/复制 + 统计状态栏。
fn text_processor_output_card(
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    layers: &mut Vec<El>,
) -> El {
    let mut actions = row().items_center().gap(2.0).child(ghost_action(
        &icons::ArrowUpFromLine,
        bi(lang, "作为输入", "Use as input"),
        !state.output_text.is_empty(),
        theme,
        |app: &mut QraftApp| {
            let state = app.tool_state("json_minifier");
            let text = state.output_text.clone();
            state.input = rune::TextEdit::new(text);
            state.output = rune::TextEdit::new(String::new());
            state.output_text.clear();
            state.status = None;
        },
    ));
    if let Some(send) = send_to_select(state, theme, kit, lang, "json_minifier", layers) {
        actions = actions.child(send);
    }
    actions = actions.child(ghost_action_tx(
        &icons::Copy,
        bi(lang, "复制", "Copy"),
        !state.output_text.is_empty(),
        theme,
        |app: &mut QraftApp, tx| tools::copy_output(app, tx),
    ));
    let header = card_header(bi(lang, "输出", "Output").to_string(), theme, actions);
    let area = TextArea::new(&state.output)
        .plain()
        .label("Output")
        .width(None)
        .rows(200)
        .read_only(true)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
        .on_edit(move |app: &mut QraftApp| app.tool_output_mut("json_minifier"))
        .build(kit);
    col()
        .key("output-card")
        .h_full()
        .min_h(0.0)
        .w_full()
        .child(header)
        .child(area.w_full().grow(1.0).min_h(0.0))
        .child(text_processor_stats(
            &state.output,
            theme,
            lang,
            "text-output-stats-copy",
        ))
}

/// 文本处理统计（字符 / 非空白 / 词 / 行 / 字节 / 句 / 段）+ 一键复制，与 Tauri `computeStats` 同口径。
fn text_processor_stats(
    edit: &rune::TextEdit,
    theme: &Theme,
    lang: Lang,
    copy_key: &'static str,
) -> El {
    let stats = text_ops::compute_stats(&edit.text);
    let text = if lang.is_zh() {
        format!(
            "{} 字符 · {} 非空白 · {} 词 · {} 行 · {} 字节 · {} 句 · {} 段",
            stats.chars,
            stats.chars_no_spaces,
            stats.words,
            stats.lines,
            stats.bytes,
            stats.sentences,
            stats.paragraphs
        )
    } else {
        format!(
            "{} chars · {} non-space · {} words · {} lines · {} bytes · {} sentences · {} paragraphs",
            stats.chars,
            stats.chars_no_spaces,
            stats.words,
            stats.lines,
            stats.bytes,
            stats.sentences,
            stats.paragraphs
        )
    };
    let copy_label = bi(lang, "复制统计", "Copy stats").to_string();
    row()
        .w_full()
        .h(22.0)
        .items_center()
        .justify_end()
        .gap(4.0)
        .px(8.0)
        .border_sides([1.0, 0.0, 0.0, 0.0], theme.input)
        .child(
            rune::text(text.clone())
                .font(ui::small())
                .color(theme.muted_foreground)
                .grow(1.0)
                .min_w(0.0)
                .truncate(),
        )
        .child(
            rune::el()
                .key(copy_key)
                .role("button")
                .label(copy_label.clone())
                .focusable(true)
                .press_on_return()
                .help(copy_label.clone())
                .size(20.0, 18.0)
                .center()
                .radius(4.0)
                .cursor(rune::Cursor::Pointer)
                .hover(theme.foreground.alpha(0.08))
                .on_press(move |app: &mut QraftApp, tx: &mut Tx| {
                    app.copy_with_toast(tx, &text, copy_label.clone());
                })
                .child(glyph(&icons::Copy, 11.0, theme.muted_foreground)),
        )
}

fn apply_text_transform(app: &mut QraftApp, transform: text_ops::Transform) {
    let state = app.tool_state("json_minifier");
    let input = state.input.text.clone();
    match transform.apply(&input) {
        Ok(output) => {
            let status = format!("{} B → {} B", input.len(), output.len());
            state.output_text.clone_from(&output);
            state.output = rune::TextEdit::new(output);
            state.status = Some(status);
            state.error = None;
        }
        Err(error) => state.error = Some(error),
    }
}

fn apply_text_find_replace(app: &mut QraftApp) {
    let lang = app.lang;
    let state = app.tool_state("json_minifier");
    let input = state.input.text.clone();
    let find = state.str_value("find").to_string();
    let replace = state.str_value("replace").to_string();
    if find.is_empty() {
        state.status = Some(bi(lang, "请先输入查找文本", "Enter text to find").to_string());
        return;
    }
    let result = text_ops::apply_find_replace(
        &input,
        &find,
        &replace,
        state.bool_value("regex"),
        state.bool_value("case_sensitive"),
    );
    match result {
        Ok(output) => {
            let status = format!("{} B → {} B", input.len(), output.len());
            state.output_text.clone_from(&output);
            state.output = rune::TextEdit::new(output);
            state.status = Some(status);
            state.error = None;
        }
        Err(error) => state.error = Some(error),
    }
}

fn apply_text_extract(app: &mut QraftApp) {
    let state = app.tool_state("json_minifier");
    let input = state.input.text.clone();
    let preset = match state.str_value("extract") {
        "email" => text_ops::ExtractPreset::Email,
        "ip" => text_ops::ExtractPreset::Ip,
        "date" => text_ops::ExtractPreset::Date,
        "quoted" => text_ops::ExtractPreset::Quoted,
        _ => text_ops::ExtractPreset::Url,
    };
    match text_ops::extract_pattern(&input, preset) {
        Ok(output) => {
            let count = if output.is_empty() {
                0
            } else {
                output.lines().count()
            };
            state.status = Some(format!("{count} items"));
            state.output_text.clone_from(&output);
            state.output = rune::TextEdit::new(output);
            state.error = None;
        }
        Err(error) => state.error = Some(error),
    }
}

/// 词频统计：`值\t次数` 逐行写入输出（与 Tauri `handleWordFrequency` 同口径）。
fn apply_text_word_frequency(app: &mut QraftApp) {
    let state = app.tool_state("json_minifier");
    let input = state.input.text.clone();
    let rows = text_ops::word_frequency(&input);
    let output = rows
        .iter()
        .map(|(value, count)| format!("{value}\t{count}"))
        .collect::<Vec<_>>()
        .join("\n");
    state.status = Some(format!("{} items", rows.len()));
    state.output_text.clone_from(&output);
    state.output = rune::TextEdit::new(output);
    state.error = None;
}

fn apply_text_remove_lines(app: &mut QraftApp) {
    let lang = app.lang;
    let state = app.tool_state("json_minifier");
    let input = state.input.text.clone();
    let keyword = state.str_value("keyword").to_string();
    if keyword.is_empty() {
        state.status = Some(bi(lang, "请先输入关键字", "Enter a keyword").to_string());
        return;
    }
    let output = text_ops::remove_lines_containing(&input, &keyword);
    state.status = Some(format!("{} B → {} B", input.len(), output.len()));
    state.output_text.clone_from(&output);
    state.output = rune::TextEdit::new(output);
    state.error = None;
}

fn apply_text_prefix(app: &mut QraftApp) {
    let lang = app.lang;
    let state = app.tool_state("json_minifier");
    let input = state.input.text.clone();
    let prefix = state.str_value("prefix").to_string();
    if prefix.is_empty() {
        state.status = Some(bi(lang, "请先输入前缀", "Enter a prefix").to_string());
        return;
    }
    let output = text_ops::add_prefix(&input, &prefix);
    state.status = Some(format!("{} B → {} B", input.len(), output.len()));
    state.output_text.clone_from(&output);
    state.output = rune::TextEdit::new(output);
    state.error = None;
}

fn apply_text_number_lines(app: &mut QraftApp) {
    let state = app.tool_state("json_minifier");
    let input = state.input.text.clone();
    let output = text_ops::number_lines(&input);
    state.status = Some(format!("{} B → {} B", input.len(), output.len()));
    state.output_text.clone_from(&output);
    state.output = rune::TextEdit::new(output);
    state.error = None;
}

/// 文本编辑器：多标签工作区（左侧打开列表 + 标签条 + 语法高亮 + 查找替换）。
#[allow(clippy::too_many_arguments)]
fn text_editor_panel(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    body_height: f32,
    cx: &rune::Cx<QraftApp>,
    layers: &mut Vec<El>,
) -> El {
    let open_list = open_editors_card(app, theme, kit, cx);
    let card = editor_card(app, state, theme, kit, lang, body_height, cx, layers);
    if app.editor.sidebar_visible {
        row()
            .h_full()
            .min_h(0.0)
            .w_full()
            .child(open_list)
            .child(card.grow(1.0).min_w(0.0))
    } else {
        row().h_full().min_h(0.0).w_full().child(card.min_w(0.0))
    }
}

fn open_editors_card(app: &QraftApp, theme: &Theme, kit: &Kit, cx: &rune::Cx<QraftApp>) -> El {
    let lang = app.lang;
    let active_text = app
        .tools
        .get("text_editor")
        .map(|state| state.input.text.as_str());
    // 上一帧各行列相对列表顶缘的矩形：纵向拖拽命中测试。
    let list_y = cx
        .window_layout("editor-open-list")
        .map_or(0.0, |rect| rect[1]);
    let row_rects: std::rc::Rc<Vec<(usize, [f32; 4])>> = std::rc::Rc::new(
        (0..app.editor.tabs.len())
            .filter_map(|index| {
                cx.window_layout(&format!("editor-tab-list-{index}"))
                    .map(|rect| (index, [rect[0], rect[1] - list_y, rect[2], rect[3]]))
            })
            .collect(),
    );
    let mut list = col()
        .key("editor-open-list")
        .w_full()
        .gap(1.0)
        .px(4.0)
        .claims_drag_axis(false)
        .on_drag({
            let rects = row_rects;
            move |app: &mut QraftApp, drag: &mut rune::Drag, tx: &mut Tx| match drag.phase {
                rune::Phase::Down => {
                    let source = crate::tools::editor::list_index_in(&rects, drag.start_y);
                    app.editor.tab_drag = Some(source);
                    app.editor.tab_drop = Some(source);
                }
                rune::Phase::Move => {
                    if app.editor.tab_drag.is_some() {
                        let target = crate::tools::editor::list_index_in(&rects, drag.y);
                        if app.editor.tab_drop != Some(target) {
                            app.editor.tab_drop = Some(target);
                            tx.animated();
                        }
                    }
                }
                rune::Phase::Up => {
                    let source = app.editor.tab_drag.take();
                    let target = app.editor.tab_drop.take();
                    if !drag.cancelled()
                        && let (Some(from), Some(to)) = (source, target)
                        && from != to
                    {
                        crate::tools::editor::reorder_tab(app, from, to);
                    }
                    tx.instant();
                }
            }
        });
    for (index, tab) in app.editor.tabs.iter().enumerate() {
        let active = index == app.editor.active;
        let dirty = tab.dirty(if active { active_text } else { None });
        let tab_id = tab.id;
        let dropping =
            app.editor.tab_drag.is_some() && app.editor.tab_drop == Some(index) && !active;
        let mut list_row = row()
            .key(format!("editor-tab-list-{index}"))
            .role("button")
            .label(tab.name.clone())
            .focusable(true)
            .press_on_return()
            .w_full()
            .h(28.0)
            .min_w(0.0)
            .items_center()
            .gap(6.0)
            .px(6.0)
            .radius(6.0)
            .cursor(rune::Cursor::Pointer)
            .on_secondary_press(move |app: &mut QraftApp, press, _tx: &mut Tx| {
                app.tab_menu = Some((tab_id, press));
            })
            .child(glyph(
                if tab.pinned {
                    &icons::Pin
                } else {
                    &icons::FileCode
                },
                13.0,
                if tab.pinned {
                    theme.primary
                } else {
                    theme.muted_foreground
                },
            ))
            .child(
                rune::text(tab.name.clone())
                    .font(ui::small())
                    .color(if active {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    })
                    .grow(1.0)
                    .truncate()
                    .help_when_truncated(tab.name.clone()),
            );
        if dirty {
            list_row = list_row.child(rune::el().size(6.0, 6.0).radius(3.0).fill(theme.primary));
        }
        if dropping {
            list_row = list_row.border_sides([0.0, 0.0, 0.0, 2.0], theme.accent);
        }
        if active {
            list_row = list_row
                .fill(ui::active_fill(theme))
                .border_sides([0.0, 0.0, 0.0, 2.0], theme.primary);
        } else {
            list_row = ui::interactive_row(list_row, theme, 4.0);
        }
        list = list.child(list_row.on_press(move |app: &mut QraftApp| {
            crate::tools::editor::switch(app, index);
        }));
    }

    let mut card = col()
        .w(180.0)
        .h_full()
        .min_h(0.0)
        .fill(theme.card)
        .border_sides([0.0, 1.0, 0.0, 0.0], theme.border)
        .child(
            row()
                .w_full()
                .h(26.0)
                .items_center()
                .gap(4.0)
                .px(10.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
                .child(
                    rune::text(bi(lang, "打开的编辑器", "Open editors"))
                        .font(ui::small_medium())
                        .color(theme.muted_foreground)
                        .grow(1.0),
                )
                .child(
                    rune::text(app.editor.tabs.len().to_string())
                        .font(ui::small())
                        .color(theme.ink_3),
                )
                .child(icon_action_tx(
                    &icons::FolderOpen,
                    bi(lang, "打开文件夹", "Open folder"),
                    theme,
                    |app: &mut QraftApp, tx: &mut Tx| {
                        crate::tools::editor::open_folder(app, tx);
                    },
                )),
        )
        .child(
            col()
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .py(4.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(12.0)
                .child(list)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        );

    if !app.editor.tree.roots().is_empty() {
        card = card.child(folder_section(app, theme, kit));
    }
    card
}

/// 左栏「文件夹」分区：根目录 + 已展开子树，根行可关闭。
fn folder_section(app: &QraftApp, theme: &Theme, kit: &Kit) -> El {
    let lang = app.lang;
    let rows = app.editor.tree.visible_rows();
    let active_path = app.editor.active_tab().and_then(|tab| tab.path.as_deref());
    let list_height = (rows.len() as f32).mul_add(22.0, 8.0).min(260.0);
    let mut list = col().w_full().gap(1.0).px(4.0).py(4.0);
    for (index, entry) in rows.iter().enumerate() {
        let path = entry.path.clone();
        let close_path = entry.path.clone();
        let menu_path = entry.path.clone();
        let is_dir = entry.is_dir;
        let is_root = entry.is_root;
        let expanded = entry.expanded;
        let indent = (entry.depth as f32).mul_add(12.0, 6.0);
        let active = active_path.is_some_and(|active| active == entry.path.as_path());
        let label = entry.name.clone();
        let icon: &'static rune::Icon = if entry.is_dir {
            if expanded {
                &icons::FolderOpen
            } else {
                &icons::Folder
            }
        } else {
            &icons::FileCode
        };
        let mut tree_row = row()
            .key(format!("editor-tree-{index}"))
            .role("button")
            .label(label.clone())
            .focusable(true)
            .press_on_return()
            .w_full()
            .h(22.0)
            .min_w(0.0)
            .items_center()
            .gap(4.0)
            .pl(indent)
            .pr(4.0)
            .radius(3.0)
            .cursor(rune::Cursor::Pointer)
            .on_secondary_press(move |app: &mut QraftApp, press, _tx: &mut Tx| {
                app.editor_tree_menu = Some((menu_path.clone(), is_dir, press));
            })
            .child(if entry.is_dir {
                glyph(
                    if expanded {
                        &icons::ChevronDown
                    } else {
                        &icons::ChevronRight
                    },
                    10.0,
                    theme.muted_foreground,
                )
            } else {
                rune::el().size(10.0, 10.0)
            })
            .child(glyph(icon, 12.0, theme.muted_foreground))
            .child(
                rune::text(label.clone())
                    .font(ui::small())
                    .color(if active {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    })
                    .grow(1.0)
                    .truncate()
                    .help_when_truncated(label),
            );
        if active {
            tree_row = tree_row.fill(ui::active_fill(theme));
        } else {
            tree_row = ui::interactive_row(tree_row, theme, 3.0);
        }
        if is_root {
            tree_row = tree_row.child(
                rune::el()
                    .key(format!("editor-tree-close-{index}"))
                    .role("button")
                    .label(bi(lang, "关闭文件夹", "Close folder").to_string())
                    .focusable(true)
                    .press_on_return()
                    .size(14.0, 14.0)
                    .center()
                    .radius(3.0)
                    .hover(theme.destructive.alpha(0.18))
                    .press(theme.destructive.alpha(0.24))
                    .on_press(move |app: &mut QraftApp| {
                        crate::tools::editor::close_root(app, &close_path);
                    })
                    .child(glyph(&icons::X, 9.0, theme.muted_foreground)),
            );
        }
        list = list.child(tree_row.on_press(move |app: &mut QraftApp| {
            crate::tools::editor::toggle_row(app, path.clone(), is_dir);
        }));
    }
    col()
        .w_full()
        .shrink()
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(
            row()
                .w_full()
                .h(26.0)
                .items_center()
                .gap(6.0)
                .px(10.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
                .child(
                    rune::text(bi(lang, "文件夹", "Folders"))
                        .font(ui::small_medium())
                        .color(theme.muted_foreground)
                        .grow(1.0),
                )
                .child(
                    rune::text(app.editor.tree.roots().len().to_string())
                        .font(ui::small())
                        .color(theme.muted_foreground),
                ),
        )
        .child(
            col()
                .w_full()
                .h(list_height)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .scroll_edge_fade(12.0)
                .child(list)
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        )
}

#[allow(clippy::too_many_arguments)]
fn editor_card(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    body_height: f32,
    cx: &rune::Cx<QraftApp>,
    layers: &mut Vec<El>,
) -> El {
    let active_text = current_editor_text(app);
    // 上一帧各标签相对标签条左缘的矩形：拖拽命中测试（水平滚动后仍然准确）。
    // `Drag::x` 是元素自身布局坐标，所以这里统一换算到标签条局部坐标。
    let strip_x = cx
        .window_layout("editor-tab-strip")
        .map_or(0.0, |rect| rect[0]);
    let tab_rects: std::rc::Rc<Vec<(usize, [f32; 4])>> = std::rc::Rc::new(
        (0..app.editor.tabs.len())
            .filter_map(|index| {
                cx.window_layout(&format!("editor-tab-{index}"))
                    .map(|rect| (index, [rect[0] - strip_x, rect[1], rect[2], rect[3]]))
            })
            .collect(),
    );
    let mut tab_strip = row()
        .key("editor-tab-strip")
        .items_center()
        .gap(2.0)
        .px(4.0)
        // 横向拖拽优先于标签点击：超过阈值后接管，标签的 on_press 不再触发。
        .claims_drag_axis(true)
        .on_drag({
            let rects = tab_rects;
            move |app: &mut QraftApp, drag: &mut rune::Drag, tx: &mut Tx| {
                match drag.phase {
                    rune::Phase::Down => {
                        let source = crate::tools::editor::tab_index_in(&rects, drag.start_x);
                        app.editor.tab_drag = Some(source);
                        app.editor.tab_drop = Some(source);
                    }
                    rune::Phase::Move => {
                        if app.editor.tab_drag.is_some() {
                            let target = crate::tools::editor::tab_index_in(&rects, drag.x);
                            if app.editor.tab_drop != Some(target) {
                                app.editor.tab_drop = Some(target);
                                tx.animated();
                            }
                        }
                    }
                    rune::Phase::Up => {
                        let source = app.editor.tab_drag.take();
                        let target = app.editor.tab_drop.take();
                        if !drag.cancelled()
                            && let (Some(from), Some(to)) = (source, target)
                            && from != to
                        {
                            crate::tools::editor::reorder_tab(app, from, to);
                        }
                        tx.instant();
                    }
                }
            }
        });
    for (index, tab) in app.editor.tabs.iter().enumerate() {
        let active = index == app.editor.active;
        let dirty = tab.dirty(if active { Some(&active_text) } else { None });
        let tab_id = tab.id;
        let dropping =
            app.editor.tab_drag.is_some() && app.editor.tab_drop == Some(index) && !active;
        let mut tab_row = row()
            .key(format!("editor-tab-{index}"))
            .role("button")
            .label(tab.name.clone())
            .focusable(true)
            .press_on_return()
            .h(24.0)
            .max_w(180.0)
            .min_w(64.0)
            .items_center()
            .gap(6.0)
            .px(8.0)
            .radius(6.0)
            .cursor(rune::Cursor::Pointer)
            .on_secondary_press(move |app: &mut QraftApp, press, _tx: &mut Tx| {
                app.tab_menu = Some((tab_id, press));
            })
            .child(if tab.pinned {
                glyph(&icons::Pin, 11.0, theme.primary)
            } else {
                rune::el().size(0.0, 0.0)
            })
            .child(
                rune::text(tab.name.clone())
                    .font(ui::small())
                    .color(if active {
                        theme.foreground
                    } else {
                        theme.muted_foreground
                    })
                    .truncate()
                    .help_when_truncated(tab.name.clone()),
            );
        if dirty {
            tab_row = tab_row.child(rune::el().size(6.0, 6.0).radius(3.0).fill(theme.primary));
        }
        if dropping {
            tab_row = tab_row.border_sides([0.0, 0.0, 0.0, 2.0], theme.accent);
        } else if app.editor.compare_selection == Some(tab_id) {
            tab_row = tab_row.border_sides([0.0, 0.0, 2.0, 0.0], theme.primary);
        }
        tab_row = tab_row.child(
            rune::el()
                .key(format!("editor-tab-close-{index}"))
                .role("button")
                .label(bi(lang, "关闭标签", "Close tab").to_string())
                .focusable(true)
                .press_on_return()
                .help(bi(lang, "关闭标签", "Close tab"))
                .size(16.0, 16.0)
                .center()
                .radius(3.0)
                .hover(theme.foreground.alpha(0.08))
                .press(theme.foreground.alpha(0.14))
                .on_press(move |app: &mut QraftApp| {
                    crate::tools::editor::request_close(app, index);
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

    // 标签数达到阈值时提供「全部标签」下拉。声明式布局读不到标签条实际宽度，
    // 用数量阈值保证入口确定出现；下拉不替代原有横向滚动。
    let mut actions = row().items_center().gap(1.0);
    if crate::tools::editor::tab_overflow_visible(app.editor.tabs.len()) {
        let mut menu = Menu::new("editor-tabs-menu")
            .label(format!(
                "{} ({})",
                bi(lang, "全部标签", "All tabs"),
                app.editor.tabs.len()
            ))
            .open(app.editor.tabs_menu_open)
            .min_width(220.0)
            .on_close(|app: &mut QraftApp| app.editor.tabs_menu_open = false);
        for (index, tab) in app.editor.tabs.iter().enumerate() {
            let dirty = tab.dirty(if index == app.editor.active {
                Some(&active_text)
            } else {
                None
            });
            let label = if dirty {
                format!("{} ●", tab.name)
            } else {
                tab.name.clone()
            };
            menu = menu.item(
                MenuItem::new(label)
                    .key(format!("editor-all-tabs-{index}"))
                    .on_select(move |app: &mut QraftApp| {
                        app.editor.tabs_menu_open = false;
                        crate::tools::editor::switch(app, index);
                    }),
            );
        }
        let active = app.editor.active;
        menu = menu.separator().item(
            MenuItem::new(bi(lang, "关闭当前标签", "Close current tab"))
                .key("editor-all-tabs-close")
                .danger(true)
                .on_select(move |app: &mut QraftApp| {
                    app.editor.tabs_menu_open = false;
                    crate::tools::editor::request_close(app, active);
                }),
        );
        let trigger = icon_action(
            &icons::List,
            bi(lang, "全部标签", "All tabs"),
            theme,
            |app: &mut QraftApp| app.editor.tabs_menu_open = !app.editor.tabs_menu_open,
        );
        actions = actions.child(menu.trigger(trigger).build(kit, layers));
    }
    let is_large = app
        .editor
        .active_tab()
        .is_some_and(|tab| tab.large.is_some());
    actions = actions
        .child(icon_action(
            &icons::Plus,
            bi(lang, "新建", "New"),
            theme,
            |app: &mut QraftApp| crate::tools::editor::new_tab(app),
        ))
        .child(icon_action_tx(
            &icons::Search,
            bi(lang, "查找", "Find"),
            theme,
            |app: &mut QraftApp, tx: &mut Tx| {
                if app
                    .editor
                    .active_tab()
                    .is_some_and(|tab| tab.large.is_some())
                {
                    let index = app.editor.active;
                    if let Some(state) = app.editor.tabs[index].large.as_mut() {
                        state.search_open = true;
                    }
                    tx.focus_when_shown("large-search-input", true);
                    return;
                }
                app.editor.find.open = true;
            },
        ));
    // 只读视图不提供补全 / 保存 / 全部保存 / 另存为 / 重开入口（Tauri 同口径）。
    if !is_large {
        actions = actions
            .child(editor_completion_action(theme, lang))
            .child(editor_definition_action(theme, lang))
            .child(icon_action_tx(
                &icons::Save,
                bi(lang, "保存", "Save"),
                theme,
                |app: &mut QraftApp, tx: &mut Tx| crate::tools::editor::save_active(app, tx),
            ))
            .child(icon_action_tx(
                &icons::SaveAll,
                bi(lang, "全部保存", "Save all"),
                theme,
                |app: &mut QraftApp, tx: &mut Tx| crate::tools::editor::save_all(app, tx),
            ))
            .child(icon_action_tx(
                &icons::Download,
                bi(lang, "另存为", "Save as"),
                theme,
                |app: &mut QraftApp, tx: &mut Tx| crate::tools::editor::save_as(app, tx),
            ))
            .child(icon_action(
                &icons::RotateCcwClock,
                bi(lang, "重开已关闭", "Reopen closed"),
                theme,
                |app: &mut QraftApp| {
                    crate::tools::editor::reopen_closed(app);
                },
            ));
    }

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
    if app.editor.external_change.is_some() {
        content_height = (content_height - 30.0).max(100.0);
    }
    // 大文件只读视图：正文不在内存，隐藏查找/保存/替换，改走行窗口 + 流式搜索。
    if let Some(large) = app.editor.active_tab().and_then(|tab| tab.large.as_ref()) {
        return col()
            .key("text-editor-card")
            .h_full()
            .min_h(0.0)
            .w_full()
            .min_w(0.0)
            .radius(14.0)
            .fill(theme.card)
            .border(1.0, theme.border)
            .child(tabs)
            .child(
                row()
                    .w_full()
                    .min_w(0.0)
                    .h(22.0)
                    .items_center()
                    .px(10.0)
                    .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
                    .child(
                        rune::text(breadcrumb.clone())
                            .key("editor-breadcrumb")
                            .font(ui::small())
                            .color(theme.muted_foreground)
                            .grow(1.0)
                            .min_w(0.0)
                            .truncate()
                            .help_when_truncated(breadcrumb),
                    ),
            )
            .child(crate::ui::editor_large::render(
                app,
                large,
                theme,
                kit,
                lang,
                content_height,
            ));
    }
    let mut goto_bar = None;
    if app.editor.goto.open {
        let line_total = crate::tools::editor::line_count(&state.input.text);
        let current_line =
            crate::tools::editor::line_of_offset(&state.input.text, state.input.focus) + 1;
        goto_bar = Some(
            row()
                .key("editor-goto-bar")
                .w_full()
                .items_center()
                .gap(6.0)
                .px(8.0)
                .py(5.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
                .child(
                    rune::text(bi(lang, "转到行", "Go to line"))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                )
                .child(
                    TextInput::new(&app.editor.goto.input)
                        .width(Some(120.0))
                        .label(bi(lang, "跳转到行号", "Go to line number").to_string())
                        .placeholder(format!("1–{line_total}"))
                        .autofocus()
                        .on_edit(|app: &mut QraftApp| &mut app.editor.goto.input)
                        .on_key_preview(|app: &mut QraftApp, event: &KeyEvent, tx: &mut Tx| {
                            if matches!(event.key, Key::Escape) {
                                crate::tools::editor::close_goto(app);
                                tx.focus("text-editor-code", true);
                                return true;
                            }
                            false
                        })
                        .on_submit(|app: &mut QraftApp, tx: &mut Tx| {
                            if crate::tools::editor::submit_goto(app) {
                                tx.focus("text-editor-code", true);
                            }
                        })
                        .build(kit)
                        .key("editor-goto-input"),
                )
                .child(
                    rune::text(format!("{current_line} / {line_total}"))
                        .font(ui::small())
                        .color(theme.muted_foreground),
                )
                .child(icon_action(
                    &icons::X,
                    bi(lang, "关闭跳转行", "Close go to line"),
                    theme,
                    |app: &mut QraftApp| crate::tools::editor::close_goto(app),
                )),
        );
        content_height = (content_height - 38.0).max(100.0);
    }
    let find_matches = app
        .editor
        .find
        .open
        .then(|| crate::tools::editor::matches(app));
    let empty_matches: Result<Vec<(usize, usize)>, String> = Ok(Vec::new());
    let mut find_area = None;
    if app.editor.find.open {
        let found = find_matches.as_ref().unwrap_or(&empty_matches);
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
        } else if count == 0 {
            "0 / 0".to_string()
        } else {
            let index = found
                .as_ref()
                .ok()
                .and_then(|ranges| {
                    crate::tools::editor::current_match_index(ranges, state.input.focus)
                })
                .map_or(1, |index| index + 1);
            format!("{index} / {count}")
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
                    .label(bi(lang, "查找", "Find").to_string())
                    .placeholder(bi(lang, "查找", "Find").to_string())
                    .on_edit(|app: &mut QraftApp| &mut app.editor.find.query)
                    .on_key_preview(|app: &mut QraftApp, event: &KeyEvent, _tx: &mut Tx| {
                        if matches!(event.key, Key::Enter) && event.mods.shift {
                            crate::tools::editor::find_step(app, false);
                            return true;
                        }
                        false
                    })
                    .on_submit(|app: &mut QraftApp, _tx: &mut Tx| {
                        crate::tools::editor::find_step(app, true);
                    })
                    .build(kit)
                    .key("editor-find-input")
                    .grow(1.0),
            )
            .child(options)
            .child(
                rune::text(status)
                    .key("editor-find-status")
                    .font(ui::small())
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
            ))
            .child(icon_action(
                &icons::ListChecks,
                bi(lang, "选择全部匹配", "Select all matches"),
                theme,
                |app: &mut QraftApp| {
                    app.editor.find.open = true;
                    crate::tools::editor::select_all_matches(app);
                },
            ));
        if app.editor.find.show_replace {
            find_row = find_row.child(
                TextInput::new(&app.editor.find.replace)
                    .width(None)
                    .label(bi(lang, "替换为", "Replace with").to_string())
                    .placeholder(bi(lang, "替换为", "Replace with").to_string())
                    .on_edit(|app: &mut QraftApp| &mut app.editor.find.replace)
                    .build(kit)
                    .grow(1.0),
            );
            find_row = find_row
                .child(
                    row()
                        .key("editor-find-replace")
                        .role("button")
                        .label(bi(lang, "替换", "Replace").to_string())
                        .focusable(true)
                        .press_on_return()
                        .h(24.0)
                        .px(8.0)
                        .center()
                        .radius(6.0)
                        .fill(theme.muted)
                        .cursor(rune::Cursor::Pointer)
                        .hover(ui::hover_fill(theme))
                        .press(ui::press_fill(theme))
                        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                        .child(
                            rune::text(bi(lang, "替换", "Replace"))
                                .font(ui::small())
                                .color(theme.foreground),
                        )
                        .on_press(|app: &mut QraftApp| {
                            crate::tools::editor::replace_current(app);
                        }),
                )
                .child(
                    row()
                        .key("editor-find-replace-all")
                        .role("button")
                        .label(bi(lang, "全部替换", "Replace all").to_string())
                        .focusable(true)
                        .press_on_return()
                        .h(24.0)
                        .px(8.0)
                        .center()
                        .radius(6.0)
                        .fill(theme.primary)
                        .cursor(rune::Cursor::Pointer)
                        .hover(theme.primary.alpha(0.88))
                        .press(theme.primary.alpha(0.78))
                        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                        .child(
                            rune::text(bi(lang, "全部替换", "Replace all"))
                                .font(ui::small())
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
    if app.editor.completion.open {
        content_height = (content_height - 34.0).max(100.0);
    }

    let text = &state.input.text;
    let language = crate::tools::editor::active_language(app);
    let active_tab = app.editor.active_tab();
    let active_tab_id = active_tab.map_or(0, |tab| tab.id);
    let markdown_tab = active_tab.is_some_and(crate::tools::editor::is_markdown_tab);
    let md_view = if markdown_tab {
        active_tab.map_or(crate::tools::editor::EditorMarkdownView::Edit, |tab| {
            tab.markdown_view
        })
    } else {
        crate::tools::editor::EditorMarkdownView::Edit
    };
    let anchor_line = app.editor.layout.read_anchor().map(|anchor| anchor.line);
    let folded = app
        .editor
        .active_tab()
        .map_or_else(std::collections::BTreeSet::new, |tab| tab.folded.clone());
    let indent = app.editor.active_tab().map_or_else(
        || crate::tools::editor::default_indent(app),
        |tab| tab.indent,
    );
    let (
        top_line,
        sticky_scope,
        line_count,
        folds,
        diagnostic_summary,
        diagnostic_fills,
        markers,
        minimap_buckets,
        editor_stats,
    ) = {
        let mut derived = app.editor.derived.borrow_mut();
        derived.sync(active_tab_id, &state.input, language);
        let top_line = anchor_line.unwrap_or_else(|| {
            derived
                .line_starts
                .partition_point(|&start| start <= state.input.focus.min(text.len()))
                .saturating_sub(1)
        });
        let sticky_scope = derived.sticky(top_line);
        let line_count = derived.line_count;
        let folds: Vec<rune_kit::FoldRange> = derived
            .fold_ranges
            .iter()
            .map(|&(header, last)| rune_kit::FoldRange::new(header, last, folded.contains(&header)))
            .collect();
        let diagnostic_summary = derived.snapshot.as_ref().map(|snapshot| EditorDiagnostics {
            count: snapshot.diagnostics.len(),
            symbols: snapshot.symbols.len(),
            first: snapshot.diagnostics.first().map(|diagnostic| {
                (
                    diagnostic.line,
                    diagnostic.column,
                    diagnostic.message.clone(),
                )
            }),
        });
        let mut diagnostic_fills = Vec::new();
        let mut markers: Vec<rune_kit::GutterMarker> = Vec::new();
        if let Some(snapshot) = &derived.snapshot
            && !snapshot.diagnostics.is_empty()
        {
            let mut per_line: std::collections::BTreeMap<usize, (bool, String)> =
                std::collections::BTreeMap::new();
            for diagnostic in &snapshot.diagnostics {
                let is_error =
                    diagnostic.severity == crate::logic::lang_service::DiagnosticSeverity::Error;
                per_line
                    .entry(diagnostic.line)
                    .and_modify(|(existing_error, message)| {
                        if is_error && !*existing_error {
                            *existing_error = true;
                            message.clone_from(&diagnostic.message);
                        }
                    })
                    .or_insert_with(|| (is_error, diagnostic.message.clone()));
            }
            for (line_number, (is_error, message)) in per_line {
                if line_number == 0 || line_number > derived.line_starts.len() {
                    continue;
                }
                let start = derived.line_starts[line_number - 1];
                let next = derived
                    .line_starts
                    .get(line_number)
                    .copied()
                    .unwrap_or(text.len());
                let raw = &text[start..next.min(text.len())];
                let content = raw.strip_suffix('\n').unwrap_or(raw);
                let content = content.strip_suffix('\r').unwrap_or(content);
                let end = (start + content.len()).max(start);
                let color = if is_error {
                    theme.destructive
                } else {
                    theme.warning
                };
                let alpha = if theme.light { 0.08 } else { 0.16 };
                diagnostic_fills.push(LineFill::new(start, end).bg(color.alpha(alpha)).radius(0.0));
                let (icon, tone) = if is_error {
                    (&icons::CircleAlert, rune_kit::MarkerTone::Danger)
                } else {
                    (&icons::TriangleAlert, rune_kit::MarkerTone::Warning)
                };
                markers.push(
                    rune_kit::GutterMarker::new(
                        format!("diag-{}", line_number - 1),
                        line_number - 1,
                        icon,
                    )
                    .tone(tone)
                    .label(message.clone())
                    .help(message.clone()),
                );
            }
        }
        let minimap_buckets = if app.prefs.editor_minimap
            && md_view == crate::tools::editor::EditorMarkdownView::Edit
            && line_count <= crate::tools::editor::MINIMAP_LINE_LIMIT
            && text.len() <= crate::tools::editor::MINIMAP_BYTE_LIMIT
        {
            derived.minimap_buckets.clone()
        } else {
            Vec::new()
        };
        let editor_stats = derived.editor_stats(&state.input);
        (
            top_line,
            sticky_scope,
            line_count,
            folds,
            diagnostic_summary,
            diagnostic_fills,
            markers,
            minimap_buckets,
            editor_stats,
        )
    };
    if sticky_scope.is_some() {
        content_height = (content_height - 24.0).max(100.0);
    }
    let editor_height = content_height.max(160.0);
    let spans = if app.editor.find.open
        && !app.editor.find.query.text.is_empty()
        && text.len() <= 1_500_000
        && let Some(Ok(ranges)) = &find_matches
    {
        let selection = crate::tools::editor::selection_range(&state.input);
        let normal = theme.primary.alpha(if theme.light { 0.18 } else { 0.3 });
        let active = theme.primary.alpha(if theme.light { 0.45 } else { 0.6 });
        crate::tools::editor::match_highlight_spans(ranges, selection, normal, active, 5_000)
    } else {
        Vec::new()
    };
    let (line_byte_start, line_byte_end) = current_line_range(&state.input);
    let mut fills = if app.prefs.editor_current_line {
        vec![
            LineFill::new(line_byte_start, line_byte_end)
                .bg(theme.editor_line_highlight_bg)
                .radius(0.0),
        ]
    } else {
        Vec::new()
    };
    fills.extend(diagnostic_fills);
    let mut code_editor = rune_kit::CodeEditor::new(&state.input)
        .plain()
        .key("text-editor-code")
        .label("Text")
        .style(rune::TextStyle::new(13.0, 400.0).lh(20.0).mono())
        .language_opt(if text.len() <= 1_500_000 {
            language.map(ToOwned::to_owned)
        } else {
            None
        })
        .syntax_theme(rune_kit::syntax::SyntaxTheme::from_kit(kit))
        .width(None)
        .height(editor_height)
        .line_numbers(app.prefs.editor_line_numbers && line_count <= 20_000)
        .highlight_active_line(false)
        .highlight_matching_brackets(true)
        .auto_indent(true)
        .auto_close_pairs(true)
        .reveal_caret_on_focus(true)
        .wrap(crate::tools::editor::effective_word_wrap(app))
        .tab_width(usize::from(indent.tab_size))
        .use_tabs(!indent.insert_spaces)
        .layout_handle(&app.editor.layout)
        .scroll_bar_styled(ui::scroll_style(kit, theme))
        .spans(spans)
        .line_fills(fills)
        .line_fills_include_gutter(app.prefs.editor_current_line)
        .folds(&folds)
        .on_fold_toggle(|app: &mut QraftApp, line: usize, tx: &mut Tx| {
            let active = app.editor.active;
            if let Some(tab) = app.editor.tabs.get_mut(active)
                && !tab.folded.insert(line)
            {
                tab.folded.remove(&line);
            }
            tx.instant();
        })
        .on_key(editor_key)
        .on_input_press(editor_press)
        .on_edit(|app: &mut QraftApp| &mut app.tool_state("text_editor").input)
        .on_change(|app: &mut QraftApp, _tx: &mut Tx| {
            crate::tools::editor::refresh_completion(app);
            crate::tools::editor::clear_hover(app);
        })
        .on_hover_offset(|app: &mut QraftApp, offset: Option<usize>, tx: &mut Tx| {
            crate::tools::editor::update_hover(app, offset, tx);
        })
        .field_menu(
            |app: &mut QraftApp, _ctx, menu| {
                let lang = app.lang;
                menu.separator()
                    .item(rune::PopupItem::new(
                        "editor-naming-case",
                        bi(lang, "切换字符命名风格", "Cycle naming case"),
                    ))
                    .item(rune::PopupItem::new(
                        "editor-toggle-case",
                        bi(lang, "切换大小写", "Toggle case"),
                    ))
            },
            |app: &mut QraftApp, id, ctx, tx| {
                let (start, end) = ctx.selection();
                let range = if start < end {
                    start..end
                } else {
                    let text = app.tool_state("text_editor").input.text.clone();
                    crate::tools::editor::word_range_at(&text, ctx.caret())
                };
                if range.start < range.end {
                    app.tool_state("text_editor")
                        .input
                        .set_selection(range.start, range.end);
                    if id == "editor-naming-case" {
                        crate::tools::editor::cycle_naming_case_selection(app);
                    } else if id == "editor-toggle-case" {
                        crate::tools::editor::toggle_case_selection(app);
                    }
                    tx.focus("text-editor-code", true);
                }
            },
        );
    if !markers.is_empty() {
        code_editor = code_editor.markers(markers).gutter_marker_lanes(1);
    }
    let area = code_editor.build(kit);

    let base_editor = area.w_full().h(editor_height);
    let preview_area = editor_markdown_preview(text, theme, kit, lang, editor_height);
    let editor_area = match md_view {
        crate::tools::editor::EditorMarkdownView::Preview => preview_area,
        crate::tools::editor::EditorMarkdownView::Split => {
            SplitPane::horizontal(0.5, base_editor, preview_area)
                .key("editor-md-split")
                .min_sizes(160.0, 160.0)
                .divider_width(1.0)
                .divider_color(theme.border)
                .build(kit)
                .w_full()
                .h(editor_height)
                .min_h(0.0)
        }
        crate::tools::editor::EditorMarkdownView::Edit => {
            if minimap_buckets.is_empty() {
                base_editor
            } else {
                row()
                    .key("editor-code-row")
                    .w_full()
                    .h(editor_height)
                    .min_h(0.0)
                    .min_w(0.0)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .min_h(0.0)
                            .h_full()
                            .child(base_editor),
                    )
                    .child(editor_minimap(
                        &minimap_buckets,
                        line_count,
                        top_line,
                        editor_height,
                        theme,
                        lang,
                    ))
            }
        }
    };

    let mut card = col()
        .key("text-editor-card")
        .h_full()
        .min_h(0.0)
        .w_full()
        .min_w(0.0)
        .radius(14.0)
        .fill(theme.card)
        .border(1.0, theme.border)
        .child(tabs)
        .child({
            let mut header_row = row()
                .w_full()
                .min_w(0.0)
                .h(22.0)
                .items_center()
                .gap(6.0)
                .px(10.0)
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
                .child(
                    rune::text(breadcrumb.clone())
                        .key("editor-breadcrumb")
                        .font(ui::small())
                        .color(theme.muted_foreground)
                        .grow(1.0)
                        .min_w(0.0)
                        .truncate()
                        .help_when_truncated(breadcrumb),
                );
            if markdown_tab {
                header_row = header_row.child(editor_md_mode_control(md_view, theme, lang));
            }
            header_row
        });
    if let Some(external) = app.editor.external_change.as_ref() {
        let name = external.file_name().map_or_else(
            || external.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        card = card.child(
            row()
                .key("editor-external-banner")
                .w_full()
                .h(30.0)
                .items_center()
                .gap(8.0)
                .px(10.0)
                .fill(theme.primary.alpha(0.08))
                .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
                .child(glyph(&icons::CircleAlert, 13.0, theme.primary))
                .child(
                    rune::text(format!(
                        "{} {name}",
                        bi(lang, "文件已在磁盘上修改：", "File changed on disk:")
                    ))
                    .font(ui::small())
                    .color(theme.foreground)
                    .grow(1.0)
                    .truncate(),
                )
                .child(
                    row()
                        .key("editor-external-reload")
                        .role("button")
                        .label(bi(lang, "重新加载", "Reload").to_string())
                        .focusable(true)
                        .press_on_return()
                        .h(22.0)
                        .px(8.0)
                        .center()
                        .radius(6.0)
                        .fill(theme.primary)
                        .cursor(rune::Cursor::Pointer)
                        .hover(theme.primary.alpha(0.88))
                        .press(theme.primary.alpha(0.78))
                        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                        .child(
                            rune::text(bi(lang, "重新加载", "Reload"))
                                .font(ui::small())
                                .color(theme.primary_foreground),
                        )
                        .on_press(|app: &mut QraftApp| crate::tools::editor::reload_external(app)),
                )
                .child(
                    row()
                        .key("editor-external-ignore")
                        .role("button")
                        .label(bi(lang, "忽略", "Ignore").to_string())
                        .focusable(true)
                        .press_on_return()
                        .h(22.0)
                        .px(8.0)
                        .center()
                        .radius(6.0)
                        .fill(theme.muted)
                        .cursor(rune::Cursor::Pointer)
                        .hover(ui::hover_fill(theme))
                        .press(ui::press_fill(theme))
                        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                        .child(
                            rune::text(bi(lang, "忽略", "Ignore"))
                                .font(ui::small())
                                .color(theme.foreground),
                        )
                        .on_press(|app: &mut QraftApp| crate::tools::editor::ignore_external(app)),
                ),
        );
    }
    if let Some(bar) = goto_bar {
        card = card.child(bar);
    }
    if let Some(finder) = find_area {
        card = card.child(finder);
    }
    if app.editor.completion.open {
        card = card.child(editor_completion_bar(app, theme, lang));
    }
    if let Some(scope) = sticky_scope.as_ref() {
        card = card.child(editor_sticky_scope(scope, theme, lang));
    }
    editor_hover_overlay(app, theme, kit, lang, layers);
    card.child(editor_area).child(editor_status_bar(
        app,
        state,
        theme,
        kit,
        lang,
        diagnostic_summary.as_ref(),
        editor_stats,
        layers,
    ))
}

/// 编辑器顶部粘性作用域条：显示已滚出视口的作用域头（函数 / 类型 / 标题）。
fn editor_sticky_scope(scope: &crate::tools::editor::ScopeHeader, theme: &Theme, lang: Lang) -> El {
    let kind = match scope.kind {
        crate::tools::editor::ScopeKind::Heading => bi(lang, "标题", "Heading"),
        crate::tools::editor::ScopeKind::Declaration => bi(lang, "声明", "Declaration"),
        crate::tools::editor::ScopeKind::Block => bi(lang, "代码块", "Block"),
    };
    let line = if lang.is_zh() {
        format!("第 {} 行", scope.line + 1)
    } else {
        format!("Line {}", scope.line + 1)
    };
    row()
        .key("editor-sticky-scope")
        .role("status")
        .label(format!("{kind} {line}"))
        .w_full()
        .h(24.0)
        .min_w(0.0)
        .items_center()
        .gap(6.0)
        .px(10.0)
        .fill(theme.card)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
        .child(glyph(&icons::ChevronRight, 12.0, theme.primary))
        .child(
            rune::text(scope.text.clone())
                .font(ui::code())
                .color(theme.muted_foreground)
                .grow(1.0)
                .min_w(0.0)
                .truncate()
                .help_when_truncated(scope.text.clone()),
        )
        .child(rune::text(line).font(ui::small()).color(theme.ink_3))
}

/// 悬停符号提示卡：按布局句柄定位到当前 token 的矩形并作为浮层挂载。
fn editor_hover_overlay(
    app: &QraftApp,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    layers: &mut Vec<El>,
) {
    let Some(info) = app.editor.hover.as_ref() else {
        return;
    };
    let Some(rect) = app.editor.layout.text_rect() else {
        return;
    };
    let (Some(start), Some(end)) = (
        app.editor.layout.position_for_byte(info.span_start),
        app.editor.layout.position_for_byte(info.span_end),
    ) else {
        return;
    };
    let x = rect[0] + start[0];
    let y = rect[1] + start[1];
    let width = if (start[1] - end[1]).abs() < 0.5 {
        (end[0] - start[0]).max(6.0)
    } else {
        6.0
    };
    let category = crate::tools::editor::hover_category_label(info.category, lang);
    let mut content = col().gap(4.0).child(
        row()
            .items_center()
            .gap(6.0)
            .child(
                rune::text(info.word.clone())
                    .font(ui::code())
                    .color(theme.foreground)
                    .max_w(320.0)
                    .truncate(),
            )
            .child(
                rune::text(category)
                    .font(ui::small())
                    .color(theme.accent_ink),
            ),
    );
    if let Some((zh, en)) = info.doc {
        content = content.child(
            rune::text(bi(lang, zh, en))
                .font(ui::small())
                .color(theme.muted_foreground),
        );
    }
    let line = if lang.is_zh() {
        format!("第 {} 行", info.line)
    } else {
        format!("Line {}", info.line)
    };
    let occurrences = if lang.is_zh() {
        format!("出现 {} 次", info.occurrences)
    } else if info.occurrences == 1 {
        "1 occurrence".to_string()
    } else {
        format!("{} occurrences", info.occurrences)
    };
    content = content.child(
        rune::text(format!("{line} · {occurrences}"))
            .font(ui::small())
            .color(theme.ink_3),
    );
    HoverCard::new("editor-hover")
        .anchor_rect([x, y, width.max(8.0), 20.0])
        .open(true)
        .placement(rune_kit::Placement::Top)
        .gutter(6.0)
        .min_width(180.0)
        .max_width(420.0)
        .role("tooltip")
        .label(info.word.clone())
        .surface_fill(theme.popover)
        .on_escape(|app: &mut QraftApp, tx: &mut Tx| {
            app.editor.hover = None;
            tx.local_only();
        })
        .child(content)
        .build_overlay(kit, layers);
}

/// 编辑器词级补全条：候选水平滚动列表 + 当前序号 + 关闭按钮。
fn editor_completion_bar(app: &QraftApp, theme: &Theme, lang: Lang) -> El {
    let completion = &app.editor.completion;
    let mut items = row().items_center().gap(2.0);
    for (index, item) in completion.items.iter().enumerate() {
        let selected = index == completion.selected;
        items = items.child(
            row()
                .key(format!("editor-completion-{index}"))
                .role("button")
                .label(item.clone())
                .focusable(true)
                .press_on_return()
                .h(22.0)
                .px(7.0)
                .center()
                .radius(5.0)
                .fill(if selected { theme.accent } else { theme.card })
                .cursor(rune::Cursor::Pointer)
                .hover(ui::hover_fill(theme))
                .press(ui::press_fill(theme))
                .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                .on_press(move |app: &mut QraftApp, tx: &mut Tx| {
                    crate::tools::editor::accept_completion_at(app, index);
                    tx.focus("text-editor-code", true);
                })
                .child(
                    rune::text(item.clone())
                        .font(ui::code())
                        .color(if selected {
                            theme.accent_foreground
                        } else {
                            theme.foreground
                        }),
                ),
        );
    }
    let count = format!("{}/{}", completion.selected + 1, completion.items.len());
    row()
        .key("editor-completion-bar")
        .role("listbox")
        .label(bi(lang, "补全候选", "Completion suggestions").to_string())
        .w_full()
        .h(32.0)
        .items_center()
        .gap(6.0)
        .px(8.0)
        .py(3.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.input)
        .fill(theme.muted)
        .child(glyph(&icons::Sparkles, 13.0, theme.primary))
        .child(
            rune::text(bi(lang, "补全", "Complete"))
                .font(ui::small_medium())
                .color(theme.foreground),
        )
        .child(
            row()
                .key("editor-completion-items")
                .grow(1.0)
                .min_w(0.0)
                .h(24.0)
                .items_center()
                .scroll_x()
                .child(items),
        )
        .child(
            rune::text(count)
                .font(ui::small())
                .color(theme.muted_foreground),
        )
        .child(
            rune::el()
                .key("editor-completion-close")
                .role("button")
                .label(bi(lang, "关闭补全", "Close completions").to_string())
                .focusable(true)
                .press_on_return()
                .size(20.0, 20.0)
                .center()
                .radius(5.0)
                .cursor(rune::Cursor::Pointer)
                .hover(ui::hover_fill(theme))
                .press(ui::press_fill(theme))
                .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
                .help(bi(lang, "关闭补全", "Close completions").to_string())
                .on_press(|app: &mut QraftApp, tx: &mut Tx| {
                    crate::tools::editor::close_completion(app);
                    tx.focus("text-editor-code", true);
                })
                .child(glyph(&icons::X, 12.0, theme.muted_foreground)),
        )
}

/// 文本编辑器 `.md` 标签的「编辑 / 分屏 / 预览」三态控件。
fn editor_md_mode_control(
    view: crate::tools::editor::EditorMarkdownView,
    theme: &Theme,
    lang: Lang,
) -> El {
    use crate::tools::editor::EditorMarkdownView;
    let mut buttons = row().items_center().gap(1.0);
    for (mode, zh, en) in [
        (EditorMarkdownView::Edit, "编辑", "Edit"),
        (EditorMarkdownView::Split, "分屏", "Split"),
        (EditorMarkdownView::Preview, "预览", "Preview"),
    ] {
        let active = view == mode;
        let label = bi(lang, zh, en);
        let text_color = if active {
            theme.accent_foreground
        } else {
            theme.muted_foreground
        };
        let mut button = row()
            .key(format!("editor-md-mode-{}", mode.id()))
            .role("button")
            .label(label.to_string())
            .checked(active)
            .focusable(true)
            .press_on_return()
            .h(20.0)
            .px(6.0)
            .items_center()
            .radius(4.0)
            .cursor(rune::Cursor::Pointer)
            .hover(ui::hover_fill(theme))
            .press(ui::press_fill(theme))
            .help(label.to_string())
            .on_press(move |app: &mut QraftApp| {
                crate::tools::editor::set_markdown_view(app, mode);
            })
            .child(rune::text(label).font(ui::small()).color(text_color));
        if active {
            button = button.fill(theme.accent);
        }
        buttons = buttons.child(button);
    }
    row()
        .key("editor-md-modes")
        .items_center()
        .radius(5.0)
        .fill(theme.muted)
        .padding(1.0)
        .child(buttons)
}

/// 文本编辑器 `.md` 预览区：与 Markdown 编辑器同一套 rune-kit 渲染。
fn editor_markdown_preview(text: &str, theme: &Theme, kit: &Kit, lang: Lang, height: f32) -> El {
    let (_, source) = crate::logic::markdown_ext::preview_markdown(text, lang);
    if text.trim().is_empty() {
        return col()
            .key("editor-md-preview")
            .w_full()
            .h(height)
            .min_h(0.0)
            .fill(theme.card)
            .items_center()
            .justify_center()
            .child(
                rune::text(bi(lang, "在左侧输入 Markdown", "Type Markdown on the left"))
                    .font(ui::body_medium())
                    .color(theme.muted_foreground),
            );
    }
    let doc = rune_kit::Markdown::new(source)
        .key("editor-md-preview-doc")
        .windowed(true)
        .selectable(true)
        .scroll_wide(true)
        .missing_image(rune_kit::MissingImage::AltText)
        .on_link_tx(|_app: &mut QraftApp, url: &str, tx: &mut Tx| {
            if !url.starts_with('#') {
                let _ = tx.open_url(url);
            }
        })
        .style(rune_kit::MarkdownStyle::from_kit(kit))
        .build(kit);
    col()
        .key("editor-md-preview")
        .w_full()
        .h(height)
        .min_h(0.0)
        .fill(theme.card)
        .scroll(ScrollSpec::default())
        .scroll_edge_fade(16.0)
        .padding(14.0)
        .child(doc)
}

/// 右侧文档缩略图：按缓存的 96 个采样桶渲染缩进/行宽条带，当前视口所在桶高亮，点击跳转到桶首行。
fn editor_minimap(
    buckets: &[crate::tools::editor::MinimapBucket],
    line_count: usize,
    top_line: usize,
    height: f32,
    theme: &Theme,
    lang: Lang,
) -> El {
    let line_count = line_count.max(1);
    let bucket_count = buckets.len().max(1);
    let current = (top_line * bucket_count / line_count).min(bucket_count.saturating_sub(1));
    let width = 72.0_f32;
    let max_bar = width - 18.0;
    let mut rows = col().key("editor-minimap-rows").w_full().h_full().gap(0.0);
    for (index, bucket) in buckets.iter().enumerate() {
        let line = (index * line_count / bucket_count).min(line_count.saturating_sub(1));
        let selected = index == current;
        let mut row_el = row()
            .key(format!("editor-minimap-bucket-{index}"))
            .w_full()
            .grow(1.0)
            .min_h(1.0)
            .items_center()
            .cursor(rune::Cursor::Pointer)
            .hover(theme.foreground.alpha(0.05))
            .on_press(move |app: &mut QraftApp, tx: &mut Tx| {
                if crate::tools::editor::goto_line(app, line + 1) {
                    tx.focus("text-editor-code", true);
                }
            });
        if selected {
            row_el = row_el.fill(theme.primary.alpha(0.16));
        }
        if bucket.width > 0.0 {
            let indent = bucket.indent * max_bar;
            let bar_width = (bucket.width * (max_bar - indent)).max(2.0);
            let color = if selected {
                theme.primary
            } else {
                theme.muted_foreground.alpha(0.55)
            };
            row_el = row_el.child(
                row()
                    .w_full()
                    .pl(8.0 + indent)
                    .child(rune::el().w(bar_width).h(1.2).radius(0.6).fill(color)),
            );
        }
        rows = rows.child(row_el);
    }
    col()
        .key("editor-minimap")
        .role("img")
        .label(bi(lang, "文档缩略图", "Document minimap").to_string())
        .help(bi(lang, "点击跳转到对应行", "Click to jump to the line").to_string())
        .w(width)
        .h(height)
        .min_h(0.0)
        .fill(theme.card)
        .border_sides([0.0, 0.0, 0.0, 1.0], theme.input)
        .child(rows)
}

/// 当前光标所在行的字节范围（用于行高亮）。
fn current_line_range(edit: &rune::TextEdit) -> (usize, usize) {
    let text = &edit.text;
    let focus = edit.focus.min(text.len());
    let start = text[..focus].rfind('\n').map_or(0, |index| index + 1);
    let end = text[focus..]
        .find('\n')
        .map_or(text.len(), |index| focus + index);
    (start, end)
}

/// Alt+点击：在指针落点追加一个光标（命中不到字符时放行普通点击）。
fn editor_press(app: &mut QraftApp, press: &rune::InputPress, tx: &mut Tx) -> bool {
    let Some(offset) = press.offset() else {
        return false;
    };
    if press.mods().alt {
        return app.tool_state("text_editor").input.add_caret(offset);
    }
    if press.mods().ctrl || press.mods().cmd {
        let text = app.tool_state("text_editor").input.text.clone();
        if let Some(url) = crate::tools::editor::link_at(&text, offset) {
            let _ = tx.open_url(&url);
            return true;
        }
    }
    false
}

/// 文本编辑器的 Zed 风格命令层（只处理组合键，普通输入与移动键放行）。
///
/// | 键位 | 动作 |
/// | --- | --- |
/// | `Ctrl+Alt+↑/↓` | 增加上 / 下光标 |
/// | `Ctrl+D` | 选中词 / 下一个匹配 |
/// | `Ctrl+Shift+L` | 选中全部出现 |
/// | `Ctrl+Shift+K` | 删除行 |
/// | `Ctrl+Shift+D` | 复制行 |
/// | `Alt+↑/↓` | 上移 / 下移行 |
/// | `Ctrl+/` | 切换行注释 |
fn editor_key(app: &mut QraftApp, event: &KeyEvent, _tx: &mut Tx) -> bool {
    let primary = event.mods.cmd || event.mods.ctrl;
    let shift = event.mods.shift;
    let alt = event.mods.alt;
    let language = crate::tools::editor::active_language(app)
        .unwrap_or("txt")
        .to_string();

    // F12 无修饰键，必须在“仅处理组合键”的分支之前接走。
    if event.key == Key::Function(12) && !alt && !shift {
        return crate::tools::editor::goto_definition(app);
    }
    if alt && !primary {
        return match event.key {
            Key::Up => {
                crate::tools::editor::move_line(&mut app.tool_state("text_editor").input, true)
            }
            Key::Down => {
                crate::tools::editor::move_line(&mut app.tool_state("text_editor").input, false)
            }
            _ => false,
        };
    }
    if !primary {
        return false;
    }
    if shift {
        match event.key {
            Key::Command('[') => return crate::tools::editor::fold_at_caret(app, true),
            Key::Command(']') => return crate::tools::editor::fold_at_caret(app, false),
            _ => {}
        }
    }

    let edit = &mut app.tool_state("text_editor").input;
    if alt && matches!(event.key, Key::Up | Key::Down) {
        return if matches!(event.key, Key::Up) {
            edit.add_caret_above(None)
        } else {
            edit.add_caret_below(None)
        };
    }
    match (&event.key, shift) {
        (Key::Command('d'), false) => edit.add_next_occurrence(),
        (Key::Command('d'), true) => crate::tools::editor::duplicate_line(edit),
        (Key::Command('l'), true) => crate::tools::editor::select_all_occurrences(edit),
        (Key::Command('k'), true) => crate::tools::editor::delete_line(edit),
        (Key::Command('/'), _) => crate::tools::editor::toggle_comment(edit, &language),
        _ => false,
    }
}

fn current_editor_text(app: &QraftApp) -> String {
    app.tools
        .get("text_editor")
        .map_or_else(String::new, |state| state.input.text.clone())
}

fn active_tab_path(app: &QraftApp) -> Option<&std::path::Path> {
    app.editor.active_tab().and_then(|tab| tab.path.as_deref())
}

fn editor_definition_action(theme: &Theme, lang: Lang) -> El {
    let label = bi(lang, "转到定义 (F12)", "Go to definition (F12)");
    rune::el()
        .key("editor-definition")
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .help(label.to_string())
        .size(22.0, 20.0)
        .center()
        .radius(6.0)
        .cursor(rune::Cursor::Pointer)
        .hover(theme.foreground.alpha(0.06))
        .press(theme.foreground.alpha(0.12))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .on_press(|app: &mut QraftApp, tx: &mut Tx| {
            if crate::tools::editor::goto_definition(app) {
                tx.focus("text-editor-code", true);
            }
        })
        .child(glyph(&icons::FileCode, 13.0, theme.muted_foreground))
}

fn editor_completion_action(theme: &Theme, lang: Lang) -> El {
    let label = bi(lang, "补全 (Ctrl+Space)", "Complete (Ctrl+Space)");
    rune::el()
        .key("editor-complete")
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .help(label.to_string())
        .size(22.0, 20.0)
        .center()
        .radius(6.0)
        .cursor(rune::Cursor::Pointer)
        .hover(theme.foreground.alpha(0.06))
        .press(theme.foreground.alpha(0.12))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .on_press(|app: &mut QraftApp| {
            let _ = crate::tools::editor::open_completion(app);
        })
        .child(glyph(&icons::Sparkles, 13.0, theme.muted_foreground))
}

fn find_toggle(
    label: &str,
    active: bool,
    theme: &Theme,
    action: impl Fn(&mut QraftApp) + 'static,
) -> El {
    row()
        .key(format!("editor-find-toggle-{label}"))
        .role("button")
        .label(label.to_string())
        .focusable(true)
        .press_on_return()
        .h(22.0)
        .px(6.0)
        .center()
        .radius(6.0)
        .fill(if active { theme.accent } else { theme.muted })
        .cursor(rune::Cursor::Pointer)
        .hover(ui::hover_fill(theme))
        .press(ui::press_fill(theme))
        .hover_motion(rune::Spring::new(0.12, 0.0), rune::Spring::new(0.16, 0.0))
        .child(
            rune::text(label.to_string())
                .font(ui::small_medium())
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

#[cfg(test)]
mod layout_tests {
    use super::{
        INLINE_FOLD_CONTEXT, JsonLeafChip, compare_inline_rows, fold_inline_rows,
        inline_change_spans, json_leaf_chip, parse_json_hex_color, tool_body_metrics,
    };

    #[test]
    fn json_leaf_chips_cover_url_color_and_iso_datetime() {
        for value in [
            "https://example.com/path?a=1",
            "HTTP://EXAMPLE.COM",
            "http://localhost:3000",
        ] {
            assert_eq!(
                json_leaf_chip(&serde_json::json!(value)),
                Some(JsonLeafChip::Url),
                "{value}"
            );
        }
        for value in ["#f80", "#F80A", "#ff8800", "#FF8800CC"] {
            assert_eq!(
                json_leaf_chip(&serde_json::json!(value)),
                Some(JsonLeafChip::Color),
                "{value}"
            );
            assert!(parse_json_hex_color(value).is_some(), "{value}");
        }
        for value in [
            "2026-12-22T01:02",
            "2026-12-22T01:02:03Z",
            "2026-12-22T01:02:03.123456+08:00",
            "2026-12-22T01:02:03-05:30",
        ] {
            assert_eq!(
                json_leaf_chip(&serde_json::json!(value)),
                Some(JsonLeafChip::Date),
                "{value}"
            );
        }
        for value in [
            "notepad.exe",
            "https://example.com/a b",
            "https://",
            "2026-12-22",
            "2026-12-22 01:02:03",
            "#gggggg",
            "12345",
        ] {
            assert_eq!(json_leaf_chip(&serde_json::json!(value)), None, "{value}");
        }
        assert_eq!(json_leaf_chip(&serde_json::json!(42)), None);
        assert_eq!(json_leaf_chip(&serde_json::json!(null)), None);
    }

    #[test]
    fn compare_inline_rows_expand_replace_and_hide_unchanged() {
        use crate::tools::{CompareKind, CompareRow};
        let rows = vec![
            CompareRow {
                left_no: Some(1),
                left: "same".to_string(),
                right_no: Some(1),
                right: "same".to_string(),
                kind: CompareKind::Equal,
            },
            CompareRow {
                left_no: Some(2),
                left: "old".to_string(),
                right_no: None,
                right: String::new(),
                kind: CompareKind::Delete,
            },
            CompareRow {
                left_no: None,
                left: String::new(),
                right_no: Some(2),
                right: "new".to_string(),
                kind: CompareKind::Insert,
            },
            CompareRow {
                left_no: Some(3),
                left: "abcXYZ".to_string(),
                right_no: Some(3),
                right: "abc123".to_string(),
                kind: CompareKind::Replace,
            },
        ];
        let all = compare_inline_rows(&rows, false);
        assert_eq!(all.len(), 5, "equal 1 + delete 1 + insert 1 + replace 2");
        assert_eq!(
            (
                all[0].marker,
                all[0].old_no,
                all[0].new_no,
                all[0].text.as_str()
            ),
            (" ", Some(1), Some(1), "same")
        );
        assert_eq!(
            (
                all[1].marker,
                all[1].old_no,
                all[1].text.as_str(),
                all[1].kind
            ),
            ("-", Some(2), "old", CompareKind::Delete)
        );
        assert_eq!(
            (
                all[2].marker,
                all[2].new_no,
                all[2].text.as_str(),
                all[2].kind
            ),
            ("+", Some(2), "new", CompareKind::Insert)
        );
        assert_eq!(all[3].spans, vec![(3, 6)], "removed segment highlighted");
        assert_eq!(all[4].spans, vec![(3, 6)], "added segment highlighted");
        assert_eq!(all[3].row_index, 3);
        assert_eq!(all[4].row_index, 3);

        let hidden = compare_inline_rows(&rows, true);
        assert_eq!(hidden.len(), 4);
        assert!(hidden.iter().all(|line| line.text != "same"));
    }

    #[test]
    fn fold_inline_rows_collapses_long_equal_runs_and_keeps_context() {
        use crate::tools::{CompareKind, CompareRow};
        let mut rows: Vec<CompareRow> = (1..=12)
            .map(|line| CompareRow {
                left_no: Some(line),
                left: format!("same-{line}"),
                right_no: Some(line),
                right: format!("same-{line}"),
                kind: CompareKind::Equal,
            })
            .collect();
        rows.push(CompareRow {
            left_no: Some(13),
            left: "old".to_string(),
            right_no: None,
            right: String::new(),
            kind: CompareKind::Delete,
        });
        let folded = fold_inline_rows(&compare_inline_rows(&rows, false), INLINE_FOLD_CONTEXT);
        assert_eq!(folded.len(), 6);
        assert_eq!(folded[0].old_no, Some(1));
        assert_eq!(folded[1].old_no, Some(2));
        assert_eq!(folded[2].folded, 8);
        assert_eq!(folded[3].old_no, Some(11));
        assert_eq!(folded[4].old_no, Some(12));
        assert_eq!(folded[5].marker, "-");
        let short = fold_inline_rows(&compare_inline_rows(&rows[..3], false), INLINE_FOLD_CONTEXT);
        assert_eq!(short.len(), 3);
        assert!(short.iter().all(|line| line.folded == 0));
    }

    #[test]
    fn narrow_window_caps_config_and_keeps_body_visible() {
        let (config, body) = tool_body_metrics(480.0, 9, false, false);
        assert!(config <= 216.0, "config height {config} should be capped");
        assert!(body >= 140.0, "body height {body} should stay usable");
        assert!(config + body + 68.0 <= 480.01);
    }

    #[test]
    fn regular_window_keeps_config_unclipped() {
        let (config, body) = tool_body_metrics(800.0, 3, false, false);
        assert!((config - 134.0).abs() < 0.01);
        assert!(config + body + 68.0 <= 800.01);
        assert!(body > 500.0);
    }

    #[test]
    fn inline_change_spans_highlight_middle_difference() {
        let (left, right) = inline_change_spans("abcXYZdef", "abc123def");
        assert_eq!(left, vec![(3, 6)]);
        assert_eq!(right, vec![(3, 6)]);
        let (left, right) = inline_change_spans("same", "same");
        assert_eq!(left.len(), 0);
        assert_eq!(right.len(), 0);
        let (left, right) = inline_change_spans("", "added");
        assert_eq!(left.len(), 0);
        assert_eq!(right, vec![(0, 5)]);
    }

    #[test]
    fn empty_and_collapsed_config_expand_body() {
        assert_eq!(tool_body_metrics(480.0, 0, false, false).0, 0.0);
        let (collapsed_config, collapsed_body) = tool_body_metrics(480.0, 9, false, true);
        let (expanded_config, expanded_body) = tool_body_metrics(480.0, 9, false, false);
        assert_eq!(collapsed_config, 28.0);
        assert!(collapsed_body > expanded_body);
        assert!(expanded_config > collapsed_config);
    }
}
