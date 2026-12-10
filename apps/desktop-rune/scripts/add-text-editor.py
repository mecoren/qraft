import io

p = 'src/ui/tool_panel.rs'
s = io.open(p, encoding='utf-8').read()

s = s.replace(
    """    if tool_id == "text_editor" {
        return page.child(text_editor_placeholder(theme));
    }
""",
    """    if tool_id == "text_editor" {
        return page.child(text_editor_card(app, state, theme, kit, lang, body_height));
    }
""",
)

# file selection loads text for the text editor
s = s.replace(
    """                if let Ok(Some(path)) = result {
                    app.tool_state(tool_id).file = Some(path);
                }""",
    """                if let Ok(Some(path)) = result {
                    if tool_id == "text_editor" {
                        if let Ok(text) = std::fs::read_to_string(&path) {
                            let state = app.tool_state(tool_id);
                            state.input = rune::TextEdit::new(text);
                        }
                    }
                    app.tool_state(tool_id).file = Some(path);
                }""",
)

old = '''/// 文本编辑器工具入口（P3 批次接入完整工作区）。
fn text_editor_placeholder(theme: &Theme) -> El {
    col().grow(1.0).center().child(
        rune::text("Text editor")
            .font(ui::BODY)
            .color(theme.muted_foreground),
    )
}
'''
new = '''/// 文本编辑器：单文件编辑、打开与保存（工作区多标签在后续批次扩展）。
fn text_editor_card(
    app: &QraftApp,
    state: &ToolState,
    theme: &Theme,
    kit: &Kit,
    lang: Lang,
    body_height: f32,
) -> El {
    let title = state.file.as_ref().map_or_else(
        || bi(lang, "未命名", "Untitled").to_string(),
        |path| {
            path.file_name()
                .map_or_else(|| path.display().to_string(), |name| {
                    name.to_string_lossy().into_owned()
                })
        },
    );
    let save = icon_action_tx(
        &icons::Save,
        bi(lang, "保存", "Save"),
        theme,
        move |app: &mut QraftApp, tx: &mut rune::Tx| {
            let text = app.tool_state("text_editor").input.text.clone();
            if let Some(path) = app.tool_state("text_editor").file.clone() {
                if let Err(error) = std::fs::write(&path, &text) {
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
            } else {
                let options = rune::FileDialogOptions {
                    title: bi(app.lang, "保存文本文件", "Save text file").to_string(),
                    file_name: Some("untitled.txt".to_string()),
                    ..rune::FileDialogOptions::default()
                }
                .filter("Text", &["txt", "md", "json", "yaml", "toml", "xml", "rs"]);
                tx.save_file(options, move |app: &mut QraftApp, result, _tx| {
                    if let Ok(Some(path)) = result {
                        let text = app.tool_state("text_editor").input.text.clone();
                        if let Err(error) = std::fs::write(&path, text) {
                            app.notify(
                                bi(app.lang, "保存失败", "Save failed").to_string(),
                                error.to_string(),
                            );
                        } else {
                            app.tool_state("text_editor").file = Some(path.clone());
                            app.notify(
                                bi(app.lang, "已保存", "Saved").to_string(),
                                path.display().to_string(),
                            );
                        }
                    }
                });
            }
        },
    );
    let area = TextArea::new(&state.input)
        .plain()
        .label("Text")
        .width(None)
        .rows(400)
        .max_height((body_height - 46.0).max(160.0))
        .scroll_bar_styled(ScrollBarStyle::from_kit(kit))
        .on_edit(|app: &mut QraftApp| app.tool_input_mut("text_editor"))
        .build(kit);
    let _ = app;
    col()
        .key("text-editor-card")
        .h_full()
        .min_h(0.0)
        .w_full()
        .radius(8.0)
        .fill(theme.card)
        .border(1.0, theme.border)
        .child(card_header(title, theme, save))
        .child(area.w_full().h((body_height - 46.0).max(160.0)))
        .child(status_bar(stats(&state.input), theme))
}
'''
if old not in s:
    print('text editor block missing')
else:
    s = s.replace(old, new)

io.open(p, 'w', encoding='utf-8').write(s)
print('done')
