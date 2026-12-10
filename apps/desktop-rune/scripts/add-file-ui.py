import io

p = 'src/ui/tool_panel.rs'
s = io.open(p, encoding='utf-8').read()

# imports
s = s.replace(
    "use rune::{El, TextStyle, col, row};",
    "use rune::{El, FileDialogOptions, TextStyle, Tx, col, row};",
)
s = s.replace(
    "use crate::tools::{self, ToolState, fields, stats};",
    "use crate::tools::{self, Preview, ToolState, fields, stats};",
)

# height + config presence
s = s.replace(
    """    let specs = fields::fields(tool_id);
    let two_pane = fields::two_pane(tool_id);

    let config_height = if specs.is_empty() {
        0.0
    } else {
        (specs.len() as f32).mul_add(30.0, 46.0)
    };""",
    """    let specs = fields::fields(tool_id);
    let picker = fields::file_picker(tool_id);
    let two_pane = fields::two_pane(tool_id);

    let config_height = if specs.is_empty() && picker.is_none() {
        0.0
    } else {
        (specs.len() as f32).mul_add(30.0, 46.0) + if picker.is_some() { 32.0 } else { 0.0 }
    };""",
)
s = s.replace(
    """    if !specs.is_empty() {
        page = page.child(config_card(app, state, theme, kit, lang, tool_id, &specs, layers));
    }""",
    """    if !specs.is_empty() || picker.is_some() {
        page = page.child(config_card(
            app, state, theme, kit, lang, tool_id, &specs, picker, layers,
        ));
    }""",
)

# config_card signature and body: add picker row
s = s.replace(
    """fn config_card(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    tool_id: &'static str,
    fields: &[fields::FieldSpec],
    layers: &mut Vec<El>,
) -> El {
    let mut rows = col().w_full().gap(2.0);
    for field in fields {
        rows = rows.child(config_row(
            app, state, theme, kit, lang, tool_id, field, layers,
        ));
    }""",
    """fn config_card(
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
    }""",
)

# Insert file_row helper before config_row.
anchor = "#[allow(clippy::too_many_arguments)]\nfn config_row("
helper = '''fn file_row(
    state: &ToolState,
    theme: &Theme,
    lang: Lang,
    tool_id: &'static str,
    picker: fields::FilePicker,
) -> El {
    let label = if lang.is_zh() { picker.zh } else { picker.en };
    let current = state
        .file
        .as_ref()
        .map_or_else(|| bi(lang, "未选择", "No file"), |path| {
            path.display().to_string()
        });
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
        .on_press_tx(move |app: &mut QraftApp, tx: &mut Tx| {
            let mut options = FileDialogOptions::default().title(label.to_string());
            if !picker.extensions.is_empty() {
                options = options.filter("Supported files", picker.extensions);
            }
            let callback = move |app: &mut QraftApp,
                                 result: rune::FileDialogResult,
                                 _tx: &mut Tx| {
                if let Ok(Some(path)) = result {
                    app.tool_state(tool_id).file = Some(path);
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
            row()
                .w(96.0)
                .shrink()
                .child(rune::text(bi(lang, "文件", "File")).font(ui::SMALL).color(theme.muted_foreground)),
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

'''
if anchor not in s:
    print('config_row anchor missing')
else:
    s = s.replace(anchor, helper + anchor)

# Save button in output card for Preview::File
s = s.replace(
    """    actions = actions.child(if state.output_text.is_empty() {
        icon_action(
            &icons::Copy,
            bi(lang, "复制", "Copy"),
            theme,
            |_: &mut QraftApp| {},
        )
    } else {""",
    """    if let Preview::File {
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
                let options = FileDialogOptions {
                    title: bi(app.lang, "保存结果", "Save result").to_string(),
                    file_name: Some(name.clone()),
                    ..FileDialogOptions::default()
                }
                .filter(filter, extensions);
                let bytes = bytes.clone();
                tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
                    if let Ok(Some(path)) = result {
                        if let Err(error) = std::fs::write(&path, &bytes) {
                            app.notify(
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
    actions = actions.child(if state.output_text.is_empty() {
        icon_action(
            &icons::Copy,
            bi(lang, "复制", "Copy"),
            theme,
            |_: &mut QraftApp| {},
        )
    } else {""",
)

io.open(p, 'w', encoding='utf-8').write(s)
print('tool_panel patched')
