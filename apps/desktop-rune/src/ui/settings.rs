//! 设置浮层：主题 / 字体 / 通用 / 工具 / 快捷键。

use rune::{Curve, Cx, Easing, El, ScrollSpec, TextStyle, Transition, col, row};
use rune_kit::{
    Kit, ScrollBar as _, SegmentedControl, Select, ShortcutRecorder, ShortcutRecorderState, Switch,
    shortcut_error_message,
};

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
    layers: &mut Vec<El>,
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
            Curve::tween(0.167, Easing::LINEAR),
            Curve::tween(0.167, Easing::LINEAR),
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
            .press_on_return()
            .on_press(move |app: &mut QraftApp| app.settings_section = section);
        nav = nav.child(item);
    }

    let content = match app.settings_section {
        SettingsSection::Theme => theme_section(app, theme, lang),
        SettingsSection::Font => font_section(app, theme, kit, lang, layers),
        SettingsSection::General => general_section(app, theme, kit, lang),
        SettingsSection::Tools => tools_section(app, theme, kit, lang, layers),
        SettingsSection::Shortcuts => shortcuts_section(app, theme, kit, lang),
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
                .autofocus()
                .press_on_return()
                .size(26.0, 26.0)
                .center()
                .radius(4.0)
                .hover(theme.foreground.alpha(0.08))
                .press(theme.foreground.alpha(0.14))
                .help(bi(lang, "关闭", "Close"))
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
            Curve::tween(0.25, Easing::cubic(0.0, 0.0, 0.0, 1.0)),
            Curve::tween(0.167, Easing::cubic(0.0, 0.0, 0.0, 1.0)),
        )
        .transition_opacity_motion(
            Curve::tween(0.083, Easing::LINEAR),
            Curve::tween(0.1, Easing::LINEAR),
        )
        .on_press(|_: &mut QraftApp| {})
        .child(header)
        .child(body);

    col()
        .key("settings-overlay")
        .role("dialog")
        .label(bi(lang, "设置", "Settings").to_string())
        .modal(false, |app: &mut QraftApp| app.close_overlay())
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
                .font(ui::h2())
                .color(theme.foreground),
        )
        .child(
            rune::text(hint.to_string())
                .font(ui::small())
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
            .key(format!("palette-{label}"))
            .role("button")
            .label(label.to_string())
            .focusable(true)
            .press_on_return()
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
                    .font(ui::label())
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
                    .press_on_return()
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
                        .font(ui::label())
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

fn font_section(app: &QraftApp, theme: &Theme, kit: &Kit, lang: Lang, layers: &mut Vec<El>) -> El {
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

    let ui_fonts = [
        ("", "系统默认（Segoe UI）", "System default (Segoe UI)"),
        (
            "Segoe UI Variable Text",
            "Segoe UI Variable",
            "Segoe UI Variable",
        ),
        ("Segoe UI", "Segoe UI", "Segoe UI"),
        ("Microsoft YaHei UI", "微软雅黑 UI", "Microsoft YaHei UI"),
        ("Inter", "Inter", "Inter"),
    ];
    let code_fonts = [
        (
            "",
            "系统默认（Cascadia Code）",
            "System default (Cascadia Code)",
        ),
        ("Cascadia Code", "Cascadia Code", "Cascadia Code"),
        ("Consolas", "Consolas", "Consolas"),
        ("JetBrains Mono", "JetBrains Mono", "JetBrains Mono"),
        ("Fira Code", "Fira Code", "Fira Code"),
    ];
    let ui_labels: Vec<&str> = ui_fonts
        .iter()
        .map(|(_, zh, en)| bi(lang, zh, en))
        .collect();
    let code_labels: Vec<&str> = code_fonts
        .iter()
        .map(|(_, zh, en)| bi(lang, zh, en))
        .collect();
    let ui_current = ui_fonts
        .iter()
        .position(|(value, _, _)| *value == app.prefs.font_family)
        .unwrap_or(0);
    let code_current = code_fonts
        .iter()
        .position(|(value, _, _)| *value == app.prefs.code_font_family)
        .unwrap_or(0);

    let ui_select = Select::new("font-ui", &ui_labels)
        .label(bi(lang, "界面字体", "UI font").to_string())
        .current(Some(ui_labels[ui_current]))
        .width(240.0)
        .open(app.settings_select == Some("font-ui"))
        .on_toggle(|app: &mut QraftApp| {
            app.settings_select = if app.settings_select == Some("font-ui") {
                None
            } else {
                Some("font-ui")
            };
        })
        .on_close(|app: &mut QraftApp| app.settings_select = None)
        .on_choose(move |app: &mut QraftApp, label: &str, tx: &mut rune::Tx| {
            if let Some(index) = ui_labels.iter().position(|candidate| *candidate == label) {
                app.prefs.font_family = ui_fonts[index].0.to_string();
                app.apply_fonts(tx);
            }
            app.settings_select = None;
        })
        .build(kit, layers);

    let code_select = Select::new("font-code", &code_labels)
        .label(bi(lang, "代码字体", "Code font").to_string())
        .current(Some(code_labels[code_current]))
        .width(240.0)
        .open(app.settings_select == Some("font-code"))
        .on_toggle(|app: &mut QraftApp| {
            app.settings_select = if app.settings_select == Some("font-code") {
                None
            } else {
                Some("font-code")
            };
        })
        .on_close(|app: &mut QraftApp| app.settings_select = None)
        .on_choose(move |app: &mut QraftApp, label: &str, tx: &mut rune::Tx| {
            if let Some(index) = code_labels.iter().position(|candidate| *candidate == label) {
                app.prefs.code_font_family = code_fonts[index].0.to_string();
                app.apply_fonts(tx);
            }
            app.settings_select = None;
        })
        .build(kit, layers);

    let weights = ["light", "regular", "medium", "semibold", "bold"];
    let weight_labels = [
        bi(lang, "细", "Light"),
        bi(lang, "常规", "Regular"),
        bi(lang, "中粗", "Medium"),
        bi(lang, "半粗", "Semibold"),
        bi(lang, "粗", "Bold"),
    ];
    let weight_current = weights
        .iter()
        .position(|weight| *weight == app.prefs.font_weight)
        .unwrap_or(1);
    let weight_picker = SegmentedControl::new(&weight_labels, Some(weight_current))
        .fit()
        .on_pick(move |app: &mut QraftApp, index, _tx| {
            if let Some(weight) = weights.get(index) {
                app.prefs.font_weight = (*weight).to_string();
                app.apply_font_weight();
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
                "字族、字重与字号即时生效；未安装的字族按系统回退",
                "Family, weight and size apply live; missing families fall back to the system",
            ),
            theme,
        ))
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(font_control_row(
                    bi(lang, "字号", "Size"),
                    size_picker,
                    theme,
                ))
                .child(font_control_row(
                    bi(lang, "界面字体", "UI font"),
                    ui_select,
                    theme,
                ))
                .child(font_control_row(
                    bi(lang, "代码字体", "Code font"),
                    code_select,
                    theme,
                ))
                .child(font_control_row(
                    bi(lang, "字重", "Weight"),
                    weight_picker,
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
                        .font(ui::body_medium())
                        .color(theme.foreground),
                )
                .child(
                    rune::text(bi(
                        lang,
                        "本地优先的开发者工具箱：编码、格式化、生成与图像处理都在本机完成。",
                        "A local-first developer toolbox: encoding, formatting, generators and image work all run on this machine.",
                    ))
                    .font(ui::body())
                    .color(theme.muted_foreground)
                    .wrap(),
                )
                .child(
                    rune::text("let qraft = Toolbox::offline();")
                        .font(ui::body().mono())
                        .color(theme.primary),
                ),
        )
}

fn font_control_row(label: &str, control: El, theme: &Theme) -> El {
    row()
        .w_full()
        .items_center()
        .gap(12.0)
        .child(
            row().w(96.0).child(
                rune::text(label.to_string())
                    .font(ui::small())
                    .color(theme.muted_foreground),
            ),
        )
        .child(control)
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
                        .key("settings-clear-history")
                        .role("button")
                        .label(clear_label.to_string())
                        .focusable(true)
                        .press_on_return()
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
                        .hover(theme.foreground.alpha(0.05))
                        .press(theme.foreground.alpha(0.1))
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
                                .font(ui::small())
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
        .font(ui::body())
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
                    .font(ui::small())
                    .color(theme.muted_foreground),
            )
        })
}

fn tools_section(app: &QraftApp, theme: &Theme, kit: &Kit, lang: Lang, layers: &mut Vec<El>) -> El {
    let mut favorites = col().w_full().gap(4.0);
    if app.prefs.favorites.is_empty() {
        favorites = favorites.child(
            rune::text(bi(
                lang,
                "还没有收藏。在工具页点击标题栏的星标即可收藏。",
                "No favorites yet. Use the star beside each tool below to add one.",
            ))
            .font(ui::small())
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
                        .font(ui::body())
                        .color(theme.foreground)
                        .grow(1.0),
                )
                .child(
                    rune::el()
                        .key(format!("remove-fav-{}", entry.id))
                        .role("button")
                        .label(bi(lang, "取消收藏", "Remove favorite").to_string())
                        .focusable(true)
                        .press_on_return()
                        .size(22.0, 22.0)
                        .center()
                        .radius(4.0)
                        .hover(theme.foreground.alpha(0.08))
                        .press(theme.foreground.alpha(0.14))
                        .help(bi(lang, "取消收藏", "Remove favorite"))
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
                        .font(ui::small())
                        .color(theme.foreground)
                        .grow(1.0)
                        .truncate(),
                )
                .child(
                    rune::el()
                        .key(format!("fav-{}", entry.id))
                        .role("button")
                        .label(
                            if favorite {
                                bi(lang, "取消收藏", "Remove favorite")
                            } else {
                                bi(lang, "收藏", "Favorite")
                            }
                            .to_string(),
                        )
                        .help(
                            if favorite {
                                bi(lang, "取消收藏", "Remove favorite")
                            } else {
                                bi(lang, "收藏", "Favorite")
                            }
                            .to_string(),
                        )
                        .focusable(true)
                        .press_on_return()
                        .size(24.0, 24.0)
                        .center()
                        .radius(4.0)
                        .hover(theme.foreground.alpha(0.08))
                        .press(theme.foreground.alpha(0.14))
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
        let label = catalog::name(entry, lang).to_string();
        recents = recents.child(
            row()
                .key(format!("settings-recent-{}", entry.id))
                .role("button")
                .label(label.clone())
                .focusable(true)
                .press_on_return()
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
                .child(rune::text(label).font(ui::small()).color(theme.foreground)),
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
                        .font(ui::label())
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
                        .font(ui::label())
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
                        .font(ui::label())
                        .color(theme.foreground),
                )
                .child(recents),
        )
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    rune::text(bi(lang, "跨壳导入", "Cross-shell import"))
                        .font(ui::label())
                        .color(theme.foreground),
                )
                .child(setting_row(
                    bi(lang, "从 Tauri/GPUI 导入", "Import from Tauri/GPUI"),
                    "只读旧数据，合并收藏、最近使用与主题；不改写 Tauri/GPUI 文件",
                    "Read-only import of favorites, recents and theme; never writes the old files",
                    lang,
                    theme,
                    row()
                        .key("settings-import-prefs")
                        .role("button")
                        .label(
                            if app.import_confirm {
                                bi(lang, "再次点击确认导入", "Click again to import")
                            } else {
                                bi(lang, "导入偏好", "Import preferences")
                            }
                            .to_string(),
                        )
                        .focusable(true)
                        .press_on_return()
                        .h(26.0)
                        .items_center()
                        .px(8.0)
                        .radius(6.0)
                        .fill(if app.import_confirm {
                            theme.primary.alpha(0.14)
                        } else {
                            theme.muted
                        })
                        .border(1.0, theme.border)
                        .hover(theme.foreground.alpha(0.05))
                        .press(theme.foreground.alpha(0.1))
                        .cursor(rune::Cursor::Pointer)
                        .on_press(|app: &mut QraftApp| {
                            if app.import_confirm {
                                app.import_shell_prefs();
                            } else {
                                app.import_confirm = true;
                            }
                        })
                        .child(
                            rune::text(if app.import_confirm {
                                bi(lang, "再次点击确认导入", "Click again to import")
                            } else {
                                bi(lang, "导入偏好", "Import preferences")
                            })
                            .font(ui::small())
                            .color(if app.import_confirm {
                                theme.primary
                            } else {
                                theme.foreground
                            }),
                        ),
                )),
        )
        .child(
            col()
                .w_full()
                .gap(8.0)
                .child(
                    rune::text(bi(lang, "文本编辑器", "Text editor"))
                        .font(ui::label())
                        .color(theme.foreground),
                )
                .child(setting_row(
                    bi(lang, "行号", "Line numbers"),
                    "在源码左侧显示行号槽",
                    "Show a line-number gutter beside the source",
                    lang,
                    theme,
                    Switch::new(app.prefs.editor_line_numbers)
                        .label(bi(lang, "行号", "Line numbers").to_string())
                        .hide_label()
                        .on_toggle(|app: &mut QraftApp| {
                            app.prefs.editor_line_numbers = !app.prefs.editor_line_numbers;
                            app.prefs.save();
                        })
                        .build(kit),
                ))
                .child(setting_row(
                    bi(lang, "高亮当前行", "Highlight current line"),
                    "用编辑器行底色标出光标所在行",
                    "Tint the line that holds the caret",
                    lang,
                    theme,
                    Switch::new(app.prefs.editor_current_line)
                        .label(bi(lang, "高亮当前行", "Highlight current line").to_string())
                        .hide_label()
                        .on_toggle(|app: &mut QraftApp| {
                            app.prefs.editor_current_line = !app.prefs.editor_current_line;
                            app.prefs.save();
                        })
                        .build(kit),
                ))
                .child(setting_row(
                    bi(lang, "自动换行", "Word wrap"),
                    "超长行折行显示，关闭后横向滚动",
                    "Wrap long lines; turn off to scroll horizontally",
                    lang,
                    theme,
                    Switch::new(app.prefs.editor_word_wrap)
                        .label(bi(lang, "自动换行", "Word wrap").to_string())
                        .hide_label()
                        .on_toggle(|app: &mut QraftApp| {
                            app.prefs.editor_word_wrap = !app.prefs.editor_word_wrap;
                            app.prefs.save();
                        })
                        .build(kit),
                ))
                .child(setting_row(
                    bi(lang, "空格缩进", "Indent using spaces"),
                    "新建标签用空格缩进；关闭后用制表符",
                    "New tabs indent with spaces; turn off for tabs",
                    lang,
                    theme,
                    Switch::new(app.prefs.editor_insert_spaces)
                        .label(bi(lang, "空格缩进", "Indent using spaces").to_string())
                        .hide_label()
                        .on_toggle(|app: &mut QraftApp| {
                            app.prefs.editor_insert_spaces = !app.prefs.editor_insert_spaces;
                            app.prefs.save();
                        })
                        .build(kit),
                ))
                .child(setting_row(
                    bi(lang, "缩进宽度", "Indent width"),
                    "新建标签的缩进列数（1/2/4/8）",
                    "Indent columns for new tabs (1/2/4/8)",
                    lang,
                    theme,
                    {
                        let widths = ["1", "2", "4", "8"];
                        let current = widths
                            .iter()
                            .position(|width| {
                                width
                                    .parse::<u8>()
                                    .is_ok_and(|size| size == app.prefs.editor_tab_size)
                            })
                            .unwrap_or(1);
                        Select::new("editor-tab-size", &widths)
                            .label(bi(lang, "缩进宽度", "Indent width").to_string())
                            .current(Some(widths[current]))
                            .width(120.0)
                            .open(app.settings_select == Some("editor-tab-size"))
                            .on_toggle(|app: &mut QraftApp| {
                                app.settings_select =
                                    if app.settings_select == Some("editor-tab-size") {
                                        None
                                    } else {
                                        Some("editor-tab-size")
                                    };
                            })
                            .on_close(|app: &mut QraftApp| app.settings_select = None)
                            .on_choose(|app: &mut QraftApp, label: &str, _tx: &mut rune::Tx| {
                                if let Ok(size) = label.parse::<u8>() {
                                    app.prefs.editor_tab_size = size.clamp(1, 8);
                                    app.prefs.save();
                                }
                                app.settings_select = None;
                            })
                            .build(kit, layers)
                    },
                )),
        )
}

fn shortcuts_section(app: &QraftApp, theme: &Theme, kit: &Kit, lang: Lang) -> El {
    let mut list = col().w_full().gap(4.0);
    for (action, zh, en) in prefs::Prefs::SHORTCUT_ACTIONS {
        let label = bi(lang, zh, en);
        let recorder_state = app
            .shortcut_recorders
            .get(action)
            .cloned()
            .unwrap_or_default();
        let current_default = prefs::Prefs::default_shortcut(action);
        let recorder = ShortcutRecorder::new(
            format!("shortcut-{action}"),
            &recorder_state,
            move |app: &mut QraftApp| app.shortcut_recorders.entry(action).or_default(),
        )
        .label(label.to_string())
        .on_change(move |app: &mut QraftApp, next, _tx| {
            let proposed = next.map(ToString::to_string);
            if let Some(chord) = &proposed
                && !chord.is_empty()
            {
                for (other, _, _) in prefs::Prefs::SHORTCUT_ACTIONS {
                    if other == action {
                        continue;
                    }
                    let binding = app.prefs.shortcut(other);
                    if !binding.is_empty()
                        && binding
                            .parse::<rune::Shortcut>()
                            .is_ok_and(|shortcut| shortcut.to_string() == *chord)
                    {
                        return Err(rune::ShortcutError::Conflict);
                    }
                }
            }
            app.prefs.set_shortcut(action, proposed.as_deref());
            app.prefs.save();
            Ok(())
        })
        .error_message(shortcut_error_message)
        .build(kit);

        let mut control = row()
            .w_full()
            .min_h(34.0)
            .items_center()
            .gap(12.0)
            .px(8.0)
            .radius(6.0)
            .child(
                row()
                    .w(180.0)
                    .child(rune::text(label).font(ui::body()).color(theme.foreground)),
            )
            .child(recorder.grow(1.0))
            .child(
                rune::el()
                    .key(format!("shortcut-reset-{action}"))
                    .role("button")
                    .label(bi(lang, "恢复默认", "Reset").to_string())
                    .focusable(true)
                    .press_on_return()
                    .h(24.0)
                    .px(8.0)
                    .center()
                    .radius(4.0)
                    .hover(theme.foreground.alpha(0.06))
                    .on_press(move |app: &mut QraftApp| {
                        app.prefs.reset_shortcut(action);
                        app.prefs.save();
                        let chord = app.prefs.shortcut(action);
                        app.shortcut_recorders
                            .insert(action, ShortcutRecorderState::new(chord.parse().ok()));
                    })
                    .child(
                        rune::text(bi(lang, "恢复默认", "Reset"))
                            .font(ui::small())
                            .color(theme.muted_foreground),
                    ),
            );
        if app.prefs.shortcut(action) == current_default {
            control = control.opacity(0.92);
        }
        list = list.child(control);
    }
    col()
        .w_full()
        .gap(16.0)
        .child(section_heading(
            bi(lang, "快捷键", "Shortcuts"),
            bi(
                lang,
                "点击键帽开始录制；Esc 取消，Backspace 清除，右侧可恢复默认",
                "Click the keys to record; Esc cancels, Backspace clears, Reset restores defaults",
            ),
            theme,
        ))
        .child(list)
}
