import io

# file row uses QraftApp::set_file
p = 'src/ui/tool_panel.rs'
s = io.open(p, encoding='utf-8').read()
s = s.replace(
    '''                if let Ok(Some(path)) = result {
                    if tool_id == "text_editor" {
                        if let Ok(text) = std::fs::read_to_string(&path) {
                            let state = app.tool_state(tool_id);
                            state.input = rune::TextEdit::new(text);
                        }
                    }
                    app.tool_state(tool_id).file = Some(path);
                }''',
    '''                if let Ok(Some(path)) = result {
                    app.set_file(tool_id, path);
                }''',
)
io.open(p, 'w', encoding='utf-8').write(s)

# Settings: favorite every tool
p = 'src/ui/settings.rs'
s = io.open(p, encoding='utf-8').read()
old = '''    let mut recents = col().w_full().gap(2.0);'''
new = '''    let mut all_tools = col().w_full().gap(2.0);
    for entry in catalog::tools() {
        let favorite = app.prefs.is_favorite(entry.id);
        all_tools = all_tools.child(
            row()
                .w_full()
                .h(30.0)
                .items_center()
                .gap(8.0)
                .px(8.0)
                .radius(6.0)
                .hover(theme.foreground.alpha(0.03))
                .child(glyph(catalog::icon(entry), 14.0, theme.muted_foreground))
                .child(
                    rune::text(catalog::name(entry, lang).to_string())
                        .font(ui::SMALL)
                        .color(theme.foreground)
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    rune::el()
                        .key(format!("fav-{}", entry.id))
                        .role("button")
                        .label(bi(lang, "收藏", "Favorite").to_string())
                        .focusable(true)
                        .size(24.0, 24.0)
                        .center()
                        .radius(4.0)
                        .hover(theme.foreground.alpha(0.08))
                        .on_press(move |app: &mut QraftApp| app.toggle_favorite(entry.id))
                        .child(glyph(
                            &icons::Star,
                            13.0,
                            if favorite {
                                theme.primary
                            } else {
                                theme.muted_foreground
                            },
                        )),
                ),
        );
    }

    let mut recents = col().w_full().gap(2.0);'''
if old not in s:
    print('recents anchor missing')
else:
    s = s.replace(old, new)
old2 = '''        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    rune::text(bi(lang, "最近使用", "Recent"))
                        .font(ui::LABEL)
                        .color(theme.foreground),
                )
                .child(recents),
        )
}'''
new2 = '''        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    rune::text(bi(lang, "所有工具", "All tools"))
                        .font(ui::LABEL)
                        .color(theme.foreground),
                )
                .child(
                    col()
                        .w_full()
                        .max_h(260.0)
                        .scroll(ScrollSpec::default())
                        .scroll_bar(kit)
                        .child(all_tools),
                ),
        )
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    rune::text(bi(lang, "最近使用", "Recent"))
                        .font(ui::LABEL)
                        .color(theme.foreground),
                )
                .child(recents),
        )
}'''
if old2 not in s:
    print('tools section tail missing')
else:
    s = s.replace(old2, new2)
# tools_section needs kit
s = s.replace(
    'fn tools_section(app: &QraftApp, theme: &Theme, lang: Lang) -> El {',
    'fn tools_section(app: &QraftApp, theme: &Theme, kit: &Kit, lang: Lang) -> El {',
)
s = s.replace(
    'SettingsSection::Tools => tools_section(app, theme, lang),',
    'SettingsSection::Tools => tools_section(app, theme, kit, lang),',
)
io.open(p, 'w', encoding='utf-8').write(s)

# About: localize labels and theme name
p = 'src/ui/about.rs'
s = io.open(p, encoding='utf-8').read()
s = s.replace(
    '                .child(kv("UI 框架", "Rune 0.0.1 (rune-kit)", theme, lang))',
    '                .child(kv(bi(lang, "UI 框架", "UI framework"), "Rune 0.0.1 (rune-kit)", theme, lang))',
)
s = s.replace(
    '                .child(kv(\n                    bi(lang, "工具引擎", "Tool engine"),',
    '                .child(kv(\n                    bi(lang, "工具引擎", "Tool engine"),',
)
s = s.replace(
    '''        .child(
            rune::text(format!(
                "{} {}",
                bi(app.lang, "当前主题", "Current palette"),
                app.palette.as_str()
            ))
            .font(ui::SMALL)
            .color(theme.muted_foreground),
        )''',
    '''        .child(
            rune::text(format!(
                "{} {}",
                bi(app.lang, "当前主题", "Current palette"),
                match app.palette {
                    crate::theme::PaletteId::System => bi(app.lang, "跟随系统", "System"),
                    crate::theme::PaletteId::Obsidian => bi(app.lang, "黑曜石", "Obsidian"),
                    crate::theme::PaletteId::DeepSea => bi(app.lang, "深海", "Deep sea"),
                    crate::theme::PaletteId::Twilight => bi(app.lang, "暮光", "Twilight"),
                    crate::theme::PaletteId::EmeraldNight => bi(app.lang, "翡翠夜", "Emerald night"),
                    crate::theme::PaletteId::Daylight => bi(app.lang, "日光", "Daylight"),
                    crate::theme::PaletteId::Custom => bi(app.lang, "自定义", "Custom"),
                }
            ))
            .font(ui::SMALL)
            .color(theme.muted_foreground),
        )''',
)
io.open(p, 'w', encoding='utf-8').write(s)
print('done')
