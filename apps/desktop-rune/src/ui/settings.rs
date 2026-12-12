//! 设置浮层：主题 / 字体 / 通用 / 工具 / 快捷键。

use rune::{Curve, Cx, Easing, El, ScrollSpec, TextStyle, Transition, col, row};
use rune_kit::{Kit, ScrollBar as _, SegmentedControl, Switch};

use crate::app::{QraftApp, SettingsSection};
use crate::catalog::{self, icons};
use crate::i18n::{Lang, bi};
use crate::prefs;
use crate::theme::{PaletteId, Theme};
use crate::ui::{self, glyph};

#[allow(clippy::too_many_lines)]
pub fn render(
    app: &QraftApp,
    theme: &Theme,
    kit: &Kit,
    cx: &Cx<QraftApp>,
    _layers: &mut Vec<El>,
) -> El {
    let lang = app.lang;
    let (window_width, window_height) = cx.window_size();
    let max_width = (window_width - 32.0).max(0.0);
    let max_height = (window_height - 32.0).max(0.0);
    let width = max_width.min(880.0).max(520.0_f32.min(max_width));
    let height = max_height.min(620.0).max(400.0_f32.min(max_height));

    let scrim = rune::el()
        .key("settings-scrim")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .fill(ui::scrim(theme))
        .transition(Transition::opacity())
        .transition_motion(
            Curve::tween(0.167, Easing::EASE_OUT),
            Curve::tween(0.167, Easing::EASE_IN),
        )
        .on_press(|app: &mut QraftApp| app.close_overlay());

    let mut nav = col()
        .w(208.0)
        .h_full()
        .gap(2.0)
        .padding(8.0)
        .fill(theme.muted.alpha(0.3));
    for (section, icon, zh, en) in [
        (SettingsSection::Theme, &icons::Palette, "主题", "Theme"),
        (SettingsSection::Font, &icons::Type, "字体", "Fonts"),
        (
            SettingsSection::General,
            &icons::Settings,
            "通用",
            "General",
        ),
        (
            SettingsSection::Tools,
            &icons::WandSparkles,
            "工具设置",
            "Tools",
        ),
        (
            SettingsSection::Shortcuts,
            &icons::Keyboard,
            "快捷键",
            "Shortcuts",
        ),
    ] {
        let active = app.settings_section == section;
        let mut item = row()
            .w_full()
            .h(36.0)
            .items_center()
            .gap(8.0)
            .px(12.0)
            .radius(6.0)
            .cursor(rune::Cursor::Pointer)
            .child(glyph(
                icon,
                16.0,
                if active {
                    theme.primary
                } else {
                    theme.muted_foreground
                },
            ))
            .child(
                rune::text(if lang.is_zh() { zh } else { en })
                    .font(TextStyle::new(14.0, 400.0))
                    .color(if active {
                        theme.primary
                    } else {
                        theme.foreground
                    }),
            );
        if active {
            item = item
                .fill(ui::active_fill(theme))
                .child(rune::el().grow(1.0))
                .child(glyph(&icons::Check, 14.0, theme.primary));
        }
        item = ui::interactive_row(item, theme, 6.0)
            .key(format!("settings-nav-{zh}"))
            .role("button")
            .label(bi(lang, zh, en).to_string())
            .focusable(true)
            .on_press(move |app: &mut QraftApp| app.settings_section = section);
        nav = nav.child(item);
    }

    let content = match app.settings_section {
        SettingsSection::Theme => theme_section(app, theme, lang),
        SettingsSection::Font => font_section(app, theme, kit, lang),
        SettingsSection::General => general_section(app, theme, kit, lang),
        SettingsSection::Tools => tools_section(app, theme, kit, lang),
        SettingsSection::Shortcuts => shortcuts_section(app, theme, lang),
    };

    let body = row()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .child(nav.border_sides([0.0, 1.0, 0.0, 0.0], theme.border))
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .child(
                    col().w_full().padding(24.0).child(
                        col()
                            .w_full()
                            .padding(24.0)
                            .radius(8.0)
                            .fill(theme.popover)
                            .border(1.0, theme.border)
                            .child(content),
                    ),
                )
                .scroll_bar_styled(ui::scroll_style(kit, theme)),
        );

    let header = row()
        .w_full()
        .h(48.0)
        .items_center()
        .justify_between()
        .px(16.0)
        .fill(theme.muted.alpha(0.3))
        .border_sides([0.0, 0.0, 1.0, 0.0], theme.border)
        .child(
            row()
                .items_center()
                .gap(8.0)
                .child(glyph(&icons::GripHorizontal, 16.0, theme.muted_foreground))
                .child(
                    rune::text(bi(lang, "设置", "Settings"))
                        .font(TextStyle::new(13.0, 600.0))
                        .color(theme.foreground),
                ),
        )
        .child(
            rune::el()
                .key("settings-close")
                .role("button")
                .label(bi(lang, "关闭", "Close"))
                .focusable(true)
                .size(26.0, 26.0)
                .center()
                .radius(4.0)
                .hover(theme.foreground.alpha(0.08))
                .on_press(|app: &mut QraftApp| app.close_overlay())
                .child(glyph(&icons::X, 14.0, theme.muted_foreground)),
        );

    let surface = col()
        .key("settings")
        .w(width)
        .h(height)
        .radius(12.0)
        .fill(theme.background)
        .border(1.0, theme.border)
        .box_shadow(Theme::overlay_shadow())
        .transition(Transition::scale(0.96).combined(Transition::opacity()))
        .transition_motion(
            Curve::tween(0.25, Easing::cubic(0.33, 1.0, 0.68, 1.0)),
            Curve::tween(0.167, Easing::cubic(0.7, 0.0, 1.0, 0.5)),
        )
        .on_press(|_: &mut QraftApp| {})
        .child(header)
        .child(body);

    col()
        .key("settings-overlay")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .center()
        .child(scrim)
        .child(surface)
}

fn section_heading(title: &str, hint: &str, theme: &Theme) -> El {
    col()
        .w_full()
        .gap(2.0)
        .child(
            rune::text(title.to_string())
                .font(ui::H2)
                .color(theme.foreground),
        )
        .child(
            rune::text(hint.to_string())
                .font(ui::SMALL)
                .color(theme.muted_foreground),
        )
}

fn theme_section(app: &QraftApp, theme: &Theme, lang: Lang) -> El {
    let mut grid = col().w_full().equal_columns(3).gap(10.0);
    for palette in PaletteId::ALL {
        let resolved = palette.resolve(!theme.light);
        let palette_theme = Theme::build(resolved, !theme.light, None);
        let selected = app.palette == palette;
        let label = match palette {
            PaletteId::System => bi(lang, "跟随系统", "System"),
            PaletteId::Obsidian => bi(lang, "黑曜石", "Obsidian"),
            PaletteId::DeepSea => bi(lang, "深海", "Deep sea"),
            PaletteId::Twilight => bi(lang, "暮光", "Twilight"),
            PaletteId::EmeraldNight => bi(lang, "翡翠夜", "Emerald night"),
            PaletteId::Daylight => bi(lang, "日光", "Daylight"),
            PaletteId::Custom => bi(lang, "自定义", "Custom"),
        };
        let mut card = col()
            .w_full()
            .h(88.0)
            .items_center()
            .gap(6.0)
            .padding(8.0)
            .radius(8.0)
            .fill(theme.card)
            .border(
                if selected { 2.0 } else { 1.0 },
                if selected {
                    theme.primary
                } else {
                    theme.border
                },
            )
            .cursor(rune::Cursor::Pointer)
            .hover(theme.foreground.alpha(0.04))
            .on_press(move |app: &mut QraftApp| app.set_palette(palette))
            .child(
                row()
                    .w_full()
                    .h(44.0)
                    .radius(6.0)
                    .clip_rounded(6.0)
                    .child(
                        rune::el()
                            .grow(1.0)
                            .h_full()
                            .fill(palette_theme.primary)
                            .child(if selected {
                                rune::el().w_full().h_full().center().child(glyph(
                                    &icons::Check,
                                    14.0,
                                    palette_theme.primary_foreground,
                                ))
                            } else {
                                rune::el()
                            }),
                    )
                    .child(rune::el().grow(1.0).h_full().fill(palette_theme.background)),
            )
            .child(
                rune::text(label.to_string())
                    .font(ui::LABEL)
                    .color(theme.foreground),
            );
        if selected {
            card = card.box_shadow(rune::Shadow {
                x: 0.0,
                y: 0.0,
                blur: 0.0,
                spread: 0.0,
                color: theme.primary.alpha(0.18),
                inset: false,
            });
        }
        grid = grid.child(card);
    }

    let mut content = col()
        .w_full()
        .gap(16.0)
        .child(section_heading(
            bi(lang, "主题", "Theme"),
            bi(
                lang,
                "选择预设主题或自定义强调色，切换即时生效并自动缓存",
                "Pick a preset theme or a custom accent; changes apply live and persist",
            ),
            theme,
        ))
        .child(grid);

    if app.palette == PaletteId::Custom {
        let swatches = [
            ("#3b82f6", "蓝", "Blue"),
            ("#e5484d", "红", "Red"),
            ("#10b981", "绿", "Green"),
            ("#f59e0b", "琥珀", "Amber"),
            ("#8b5cf6", "紫", "Violet"),
            ("#ec4899", "粉", "Pink"),
            ("#14b8a6", "青", "Teal"),
            ("#f97316", "橙", "Orange"),
        ];
        let mut row_swatches = row().items_center().gap(8.0);
        for (hex, zh, en) in swatches {
            let color = rune::theme::hex(hex).unwrap_or(theme.primary);
            let selected = app.prefs.custom_accent.eq_ignore_ascii_case(hex);
            row_swatches = row_swatches.child(
                rune::el()
                    .key(format!("accent-{hex}"))
                    .role("button")
                    .label(format!("{} {}", bi(lang, zh, en), hex))
                    .focusable(true)
                    .size(28.0, 28.0)
                    .radius(14.0)
                    .fill(color)
                    .border(
                        if selected { 2.0 } else { 1.0 },
                        if selected {
                            theme.foreground
                        } else {
                            theme.border
                        },
                    )
                    .cursor(rune::Cursor::Pointer)
                    .on_press(move |app: &mut QraftApp| app.set_custom_accent(color)),
            );
        }
        content = content.child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    rune::text(bi(lang, "自定义强调色", "Custom accent"))
                        .font(ui::LABEL)
                        .color(theme.foreground),
                )
                .child(row_swatches)
                .child(
                    rune::text(app.prefs.custom_accent.clone())
                        .font(TextStyle::new(11.0, 500.0).mono())
                        .color(theme.muted_foreground),
                ),
        );
    }
    content
}

fn font_section(app: &QraftApp, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let sizes = [
        ("small", "小", "Small"),
        ("standard", "标准", "Standard"),
        ("large", "大", "Large"),
        ("xlarge", "特大", "Extra large"),
        ("xxlarge", "超大", "XX large"),
    ];
    let labels: Vec<&str> = sizes.iter().map(|(_, zh, en)| bi(lang, zh, en)).collect();
    let current = sizes
        .iter()
        .position(|(key, _, _)| *key == app.prefs.font_scale)
        .unwrap_or(1);
    let size_picker = SegmentedControl::new(&labels, Some(current))
        .fit()
        .on_pick(move |app: &mut QraftApp, index, _tx| {
            if let Some((key, _, _)) = sizes.get(index) {
                app.prefs.font_scale = (*key).to_string();
                app.prefs.save();
            }
        })
        .build(kit);

    col()
        .w_full()
        .gap(16.0)
        .child(section_heading(
            bi(lang, "字体", "Fonts"),
            bi(
                lang,
                "界面与代码字体随系统可用字族自动回退；字号档位即时生效",
                "UI and code fonts fall back through installed families; size applies live",
            ),
            theme,
        ))
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    row()
                        .items_center()
                        .gap(12.0)
                        .child(
                            row()
                                .w(96.0)
                                .child(rune::text(bi(lang, "字号", "Size")).font(ui::SMALL).color(theme.muted_foreground)),
                        )
                        .child(size_picker),
                )
                .child(font_info_row(
                    bi(lang, "界面字体", "UI font"),
                    "Segoe UI / 系统回退",
                    "Segoe UI / system fallback",
                    lang,
                    theme,
                ))
                .child(font_info_row(
                    bi(lang, "代码字体", "Code font"),
                    "Cascadia Code / Consolas",
                    "Cascadia Code / Consolas",
                    lang,
                    theme,
                )),
        )
        .child(
            ui::card(theme, 8.0)
                .w_full()
                .padding(16.0)
                .gap(6.0)
                .child(
                    rune::text(bi(lang, "预览", "Preview"))
                        .font(ui::BODY_MEDIUM)
                        .color(theme.foreground),
                )
                .child(
                    rune::text(bi(
                        lang,
                        "本地优先的开发者工具箱：编码、格式化、生成与图像处理都在本机完成。",
                        "A local-first developer toolbox: encoding, formatting, generators and image work all run on this machine.",
                    ))
                    .font(ui::BODY)
                    .color(theme.muted_foreground)
                    .wrap(),
                )
                .child(
                    rune::text("let qraft = Toolbox::offline();")
                        .font(ui::BODY.mono())
                        .color(theme.primary),
                ),
        )
}

fn font_info_row(label: &str, zh: &str, en: &str, lang: Lang, theme: &Theme) -> El {
    row()
        .w_full()
        .items_center()
        .gap(12.0)
        .child(
            row().w(96.0).child(
                rune::text(label.to_string())
                    .font(ui::SMALL)
                    .color(theme.muted_foreground),
            ),
        )
        .child(
            rune::text(if lang.is_zh() { zh } else { en })
                .font(ui::BODY)
                .color(theme.foreground),
        )
}

fn general_section(app: &QraftApp, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let languages = [
        ("zh-CN", "简体中文", "简体中文"),
        ("en-US", "English", "English"),
    ];
    let labels: Vec<&str> = languages
        .iter()
        .map(|(_, zh, en)| bi(lang, zh, en))
        .collect();
    let current = languages
        .iter()
        .position(|(code, _, _)| *code == app.prefs.language)
        .unwrap_or(0);
    let picker = SegmentedControl::new(&labels, Some(current))
        .fit()
        .on_pick(move |app: &mut QraftApp, index, _tx| {
            if let Some((code, _, _)) = languages.get(index) {
                app.set_lang(crate::i18n::Lang::from_code(code));
            }
        })
        .build(kit);

    let smart = Switch::new(app.prefs.smart_detection)
        .label(bi(lang, "剪贴板智能检测", "Clipboard detection").to_string())
        .hide_label()
        .on_toggle(|app: &mut QraftApp| {
            app.prefs.smart_detection = !app.prefs.smart_detection;
            app.prefs.save();
        })
        .build(kit);

    let clear_label = if app.history_confirm {
        bi(lang, "确认清空", "Confirm clear")
    } else {
        bi(lang, "清空历史", "Clear history")
    };

    col()
        .w_full()
        .gap(16.0)
        .child(section_heading(
            bi(lang, "通用", "General"),
            bi(
                lang,
                "语言、剪贴板检测与历史存储",
                "Language, clipboard detection and history storage",
            ),
            theme,
        ))
        .child(
            col()
                .w_full()
                .gap(10.0)
                .child(setting_row(
                    bi(lang, "界面语言", "Language"),
                    "",
                    "",
                    lang,
                    theme,
                    picker,
                ))
                .child(setting_row(
                    bi(lang, "剪贴板智能检测", "Clipboard detection"),
                    "窗口激活时读取剪贴板并在顶栏建议合适的工具（默认关闭）",
                    "Reads the clipboard when the window activates and suggests a tool (off by default)",
                    lang,
                    theme,
                    smart,
                ))
                .child(setting_row(
                    bi(lang, "历史记录", "History"),
                    "每次执行写入 history.jsonl，最多保留最近 200 条展示",
                    "Each run appends to history.jsonl; the page shows the latest 200",
                    lang,
                    theme,
                    row()
                        .h(26.0)
                        .items_center()
                        .px(8.0)
                        .radius(6.0)
                        .fill(if app.history_confirm {
                            theme.destructive.alpha(0.12)
                        } else {
                            theme.muted
                        })
                        .border(1.0, theme.border)
                        .cursor(rune::Cursor::Pointer)
                        .on_press(|app: &mut QraftApp| {
                            if app.history_confirm {
                                prefs::clear_history();
                                app.history_confirm = false;
                                app.notify_info(
                                    bi(app.lang, "历史已清空", "History cleared").to_string(),
                                    bi(app.lang, "history.jsonl 已删除", "history.jsonl removed")
                                        .to_string(),
                                );
                            } else {
                                app.history_confirm = true;
                            }
                        })
                        .child(
                            rune::text(clear_label)
                                .font(ui::SMALL)
                                .color(if app.history_confirm {
                                    theme.destructive
                                } else {
                                    theme.foreground
                                }),
                        ),
                )),
        )
}

fn setting_row(
    label: &str,
    hint_zh: &str,
    hint_en: &str,
    lang: Lang,
    theme: &Theme,
    control: El,
) -> El {
    let hint = if lang.is_zh() { hint_zh } else { hint_en };
    let mut caption = rune::text(label.to_string())
        .font(ui::BODY)
        .color(theme.foreground);
    if !hint.is_empty() {
        caption = caption.help(hint.to_string());
    }
    col()
        .w_full()
        .gap(2.0)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(12.0)
                .child(row().w(180.0).child(caption))
                .child(control),
        )
        .child(if hint.is_empty() {
            rune::el()
        } else {
            rune::el().pl(192.0).child(
                rune::text(hint.to_string())
                    .font(ui::SMALL)
                    .color(theme.muted_foreground),
            )
        })
}

fn tools_section(app: &QraftApp, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let mut favorites = col().w_full().gap(4.0);
    if app.prefs.favorites.is_empty() {
        favorites = favorites.child(
            rune::text(bi(
                lang,
                "还没有收藏。在工具页点击标题栏的星标即可收藏。",
                "No favorites yet. Use the star beside each tool below to add one.",
            ))
            .font(ui::SMALL)
            .color(theme.muted_foreground),
        );
    }
    for tool_id in &app.prefs.favorites {
        let Some(entry) = catalog::by_id(tool_id) else {
            continue;
        };
        favorites = favorites.child(
            row()
                .w_full()
                .h(32.0)
                .items_center()
                .gap(8.0)
                .px(8.0)
                .radius(6.0)
                .fill(theme.card)
                .border(1.0, theme.border)
                .child(glyph(&icons::Star, 13.0, theme.primary))
                .child(
                    rune::text(catalog::name(entry, lang).to_string())
                        .font(ui::BODY)
                        .color(theme.foreground)
                        .grow(1.0),
                )
                .child(
                    rune::el()
                        .key(format!("remove-fav-{}", entry.id))
                        .role("button")
                        .label(bi(lang, "取消收藏", "Remove favorite").to_string())
                        .focusable(true)
                        .size(22.0, 22.0)
                        .center()
                        .radius(4.0)
                        .hover(theme.foreground.alpha(0.08))
                        .on_press(move |app: &mut QraftApp| app.toggle_favorite(entry.id))
                        .child(glyph(&icons::X, 12.0, theme.muted_foreground)),
                ),
        );
    }

    let mut all_tools = col().w_full().gap(2.0);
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

    let mut recents = col().w_full().gap(2.0);
    for tool_id in app.prefs.recents.iter().take(10) {
        let Some(entry) = catalog::by_id(tool_id) else {
            continue;
        };
        recents = recents.child(
            row()
                .w_full()
                .h(28.0)
                .items_center()
                .gap(8.0)
                .px(8.0)
                .radius(6.0)
                .hover(theme.foreground.alpha(0.04))
                .cursor(rune::Cursor::Pointer)
                .on_press(move |app: &mut QraftApp| app.open_tool(entry.id))
                .child(glyph(&icons::Clock, 12.0, theme.muted_foreground))
                .child(
                    rune::text(catalog::name(entry, lang).to_string())
                        .font(ui::SMALL)
                        .color(theme.foreground),
                ),
        );
    }

    col()
        .w_full()
        .gap(16.0)
        .child(section_heading(
            bi(lang, "工具设置", "Tools"),
            bi(
                lang,
                "收藏与最近使用；数据写入 prefs.json",
                "Favorites and recents persist in prefs.json",
            ),
            theme,
        ))
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    rune::text(bi(lang, "收藏", "Favorites"))
                        .font(ui::LABEL)
                        .color(theme.foreground),
                )
                .child(favorites),
        )
        .child(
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
                        .h(260.0)
                        .scroll(ScrollSpec::default())
                        .child(all_tools)
                        .scroll_bar_styled(ui::scroll_style(kit, theme)),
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
}

fn shortcuts_section(_app: &QraftApp, theme: &Theme, lang: Lang) -> El {
    let shortcuts = [
        ("Ctrl+P", "命令面板", "Command palette"),
        ("Ctrl+Shift+F", "全局搜索", "Global search"),
        ("Ctrl+Shift+B", "折叠 / 展开侧栏", "Toggle sidebar"),
        ("Ctrl+Enter", "执行当前工具", "Run current tool"),
        ("Ctrl+,", "打开设置", "Open settings"),
        ("Esc", "关闭浮层", "Close overlay"),
    ];
    let mut list = col().w_full().gap(2.0);
    for (combo, zh, en) in shortcuts {
        list = list.child(
            row()
                .w_full()
                .h(32.0)
                .items_center()
                .justify_between()
                .px(8.0)
                .radius(6.0)
                .hover(theme.foreground.alpha(0.03))
                .child(
                    rune::text(if lang.is_zh() { zh } else { en })
                        .font(ui::BODY)
                        .color(theme.foreground),
                )
                .child(ui::keycap(combo, theme)),
        );
    }
    col()
        .w_full()
        .gap(16.0)
        .child(section_heading(
            bi(lang, "快捷键", "Shortcuts"),
            bi(
                lang,
                "全局快捷键在任意工具内生效；输入框内的按键优先归编辑器",
                "Global shortcuts work in every tool; focused fields keep their keys",
            ),
            theme,
        ))
        .child(list)
}
